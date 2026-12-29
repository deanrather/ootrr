use std::f64::consts::{PI, TAU};

use crate::error::{Error as E, Res};
use crate::fres::scene::{Flight, Pose, View};
use crate::fres::space::euler;

type Rot = [[f64; 3]; 3];

const PARTS: usize = 400;
const LEAN: f64 = -46.8;
const LEAN_MAX: f64 = 0.64;
const SOFT: usize = 20;
const EASE_IN: f64 = 120.0;
const EASE_OUT: f64 = 250.0;

fn add(a: [f64; 3], b: [f64; 3], k: f64) -> [f64; 3] {
    [0, 1, 2].map(|i| a[i] + k * b[i])
}

pub fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    [0, 1, 2].map(|i| (a[i] - b[i]).powi(2)).iter().sum::<f64>().sqrt()
}

fn apply(m: &Rot, v: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| (0..3).map(|k| m[i][k] * v[k]).sum())
}

fn mul(a: &Rot, b: &Rot) -> Rot {
    [0, 1, 2].map(|i| [0, 1, 2].map(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
}

fn turned(m: &Rot) -> Rot {
    [0, 1, 2].map(|i| [0, 1, 2].map(|j| m[j][i]))
}

fn smooth(x: f64) -> f64 {
    let t: f64 = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn near(v: f64, by: f64) -> f64 {
    v - TAU * ((v - by) / TAU).round()
}

pub fn facing(yaw: f64, pitch: f64, bank: f64) -> [[f64; 3]; 3] {
    mul(&mul(&euler([0.0, yaw, 0.0]), &euler([pitch, 0.0, 0.0])), &euler([0.0, 0.0, bank]))
}

pub fn heading(m: &[[f64; 3]; 3]) -> [f64; 3] {
    [m[0][2].atan2(m[2][2]), (-m[1][2]).clamp(-1.0, 1.0).asin(), m[1][0].atan2(m[1][1])]
}

fn angles(m: &Rot, by: [f64; 3]) -> [f64; 3] {
    let y: f64 = (-m[2][0]).clamp(-1.0, 1.0).asin();
    let one: [f64; 3] = [m[2][1].atan2(m[2][2]), y, m[1][0].atan2(m[0][0])];
    let two: [f64; 3] = [one[0] + PI, PI - y, one[2] + PI];
    let [a, b]: [[f64; 3]; 2] = [one, two].map(|r| [0, 1, 2].map(|i| near(r[i], by[i])));
    if distance(a, by) <= distance(b, by) { a } else { b }
}

pub fn spline(way: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let n: usize = way.len();
    if n < 2 {
        return way.to_vec();
    }
    let mut p: Vec<[f64; 3]> = Vec::with_capacity(n + 2);
    p.push(add(add(way[0], way[0], 1.0), way[1], -1.0));
    p.extend_from_slice(way);
    p.push(add(add(way[n - 1], way[n - 1], 1.0), way[n - 2], -1.0));
    let mut out: Vec<[f64; 3]> = Vec::with_capacity((n - 1) * PARTS + 1);
    for w in p.windows(4) {
        for i in 0..PARTS {
            let t: f64 = i as f64 / PARTS as f64;
            out.push([0, 1, 2].map(|k| {
                let [a, b, c, d]: [f64; 4] = [w[0][k], w[1][k], w[2][k], w[3][k]];
                0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t)
            }));
        }
    }
    out.push(way[n - 1]);
    out
}

fn pace(len: f64, first: f64, last: f64, n: usize) -> Vec<f64> {
    let (up, down): (f64, f64) = (EASE_IN.min(n as f64 / 3.0), EASE_OUT.min(n as f64 / 3.0));
    let parts: Vec<(f64, f64)> = (0..n)
        .map(|i| {
            let t: f64 = i as f64 + 0.5;
            let (a, b): (f64, f64) = (smooth(t / up), smooth((n as f64 - t) / down));
            (first * (1.0 - a) + last * (1.0 - b), a * b)
        })
        .collect();
    let cruise: f64 = (len - parts.iter().map(|p| p.0).sum::<f64>()) / parts.iter().map(|p| p.1).sum::<f64>();
    let mut out: Vec<f64> = vec![0.0];
    let mut s: f64 = 0.0;
    for p in &parts {
        s += p.0 + cruise * p.1;
        out.push(s);
    }
    out
}

fn along(line: &[[f64; 3]], s: &[f64]) -> Vec<[f64; 3]> {
    let mut run: Vec<f64> = vec![0.0];
    for w in line.windows(2) {
        run.push(run[run.len() - 1] + distance(w[0], w[1]));
    }
    s.iter()
        .map(|x| {
            let i: usize = run.partition_point(|r| r <= x).clamp(1, line.len() - 1);
            let d: f64 = run[i] - run[i - 1];
            let t: f64 = if d > 0.0 { ((x - run[i - 1]) / d).clamp(0.0, 1.0) } else { 0.0 };
            add(line[i - 1], add(line[i], line[i - 1], -1.0), t)
        })
        .collect()
}

fn soften(v: &[f64]) -> Vec<f64> {
    (0..v.len())
        .map(|i| {
            let r: usize = SOFT.min(i).min(v.len() - 1 - i);
            v[i - r..=i + r].iter().sum::<f64>() / (2 * r + 1) as f64
        })
        .collect()
}

fn rate(v: &[f64]) -> Vec<f64> {
    let n: usize = v.len();
    (0..n)
        .map(|i| {
            let (a, b): (usize, usize) = (i.saturating_sub(1), (i + 1).min(n - 1));
            (v[b] - v[a]) / (b - a).max(1) as f64
        })
        .collect()
}

pub fn headings(pos: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let axis = |k: usize| rate(&pos.iter().map(|p| p[k]).collect::<Vec<f64>>());
    let (x, y, z): (Vec<f64>, Vec<f64>, Vec<f64>) = (axis(0), axis(1), axis(2));
    let mut yaw: Vec<f64> = Vec::with_capacity(pos.len());
    let mut pitch: Vec<f64> = Vec::with_capacity(pos.len());
    for i in 0..pos.len() {
        let was: f64 = yaw.last().copied().unwrap_or(0.0);
        let flat: f64 = x[i].hypot(z[i]);
        yaw.push(if flat > 1e-6 { near(x[i].atan2(z[i]), was) } else { was });
        pitch.push(if flat > 1e-6 { -y[i].atan2(flat) } else { 0.0 });
    }
    let (yaw, pitch): (Vec<f64>, Vec<f64>) = (soften(&yaw), soften(&pitch));
    let bank: Vec<f64> = soften(&soften(&rate(&yaw))).iter().map(|r| (r * LEAN).clamp(-LEAN_MAX, LEAN_MAX)).collect();
    (0..pos.len()).map(|i| [yaw[i], pitch[i], bank[i]]).collect()
}

pub fn fly(old: &Flight, way: &[[f64; 3]], hold: usize, blend: usize) -> Res<Flight> {
    let n: usize = old.owl.len();
    if way.len() < 2 || n < 4 || hold + 3 > n || old.link.len() != n || old.camera.len() != n {
        return Err(E::Format("fres path: too few points or frames for a flight"));
    }
    if way.iter().flatten().any(|v| !v.is_finite()) || way.windows(2).any(|w| distance(w[0], w[1]) < 1e-3) {
        return Err(E::Format("fres path: two points in a row are the same place"));
    }
    let line: Vec<[f64; 3]> = spline(way);
    let len: f64 = line.windows(2).map(|w| distance(w[0], w[1])).sum();
    let speed = |i: usize| distance(old.owl[i].pos, old.owl[i + 1].pos);
    let s: Vec<f64> = pace(len, speed(hold), speed(n - 2), n - 1 - hold);
    if s.windows(2).any(|w| w[1] < w[0]) {
        return Err(E::Format("fres path: the path is too short for its time"));
    }
    let share = |i: usize| if blend == 0 { f64::from(u8::from(i > hold)) } else { smooth((i as f64 - hold as f64) / blend as f64) };
    let track: Vec<[f64; 3]> = along(&line, &s);
    let pos: Vec<[f64; 3]> = (0..n)
        .map(|i| {
            let p: [f64; 3] = old.owl[i].pos;
            if i <= hold { p } else { add(p, add(track[i - hold], p, -1.0), share(i)) }
        })
        .collect();
    let aim: Vec<[f64; 3]> = headings(&pos);
    let mut out: Flight = Flight { owl: Vec::with_capacity(n), link: Vec::with_capacity(n), camera: Vec::with_capacity(n) };
    for i in 0..n {
        if i <= hold {
            out.owl.push(old.owl[i]);
            out.link.push(old.link[i]);
            out.camera.push(old.camera[i]);
            continue;
        }
        let was: Rot = euler(old.owl[i].rot);
        let from: [f64; 3] = heading(&was);
        let w: f64 = share(i);
        let h: [f64; 3] = [0, 1, 2].map(|k| from[k] + w * (near(aim[i][k], from[k]) - from[k]));
        let now: Rot = facing(h[0], h[1], h[2]);
        let turn: Rot = mul(&now, &turned(&was));
        let level: Rot = euler([0.0, h[0] - from[0], 0.0]);
        let o: [f64; 3] = old.owl[i].pos;
        out.owl.push(Pose { pos: pos[i], rot: angles(&now, out.owl[i - 1].rot) });
        let l: Pose = old.link[i];
        out.link.push(Pose { pos: add(pos[i], apply(&turn, add(l.pos, o, -1.0)), 1.0), rot: angles(&mul(&turn, &euler(l.rot)), out.link[i - 1].rot) });
        let c: View = old.camera[i];
        let put = |p: [f64; 3]| add(pos[i], apply(&level, add(p, o, -1.0)), 1.0);
        out.camera.push(View { pos: put(c.pos), look: put(c.look), ..c });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn old() -> Flight {
        let owl: Vec<Pose> = (0..400).map(|i| Pose { pos: [0.0, 100.0, f64::from(i) * 0.3], rot: [0.0; 3] }).collect();
        let link: Vec<Pose> = owl.iter().map(|p| Pose { pos: add(p.pos, [0.1, -1.0, -0.5], 1.0), rot: [0.1, 0.0, 0.0] }).collect();
        let camera: Vec<View> = owl.iter().map(|p| View { pos: add(p.pos, [0.0, 2.0, -5.0], 1.0), look: p.pos, fov: 0.6, twist: 0.0 }).collect();
        Flight { owl, link, camera }
    }

    #[test]
    fn angles_come_back_from_the_turn_they_made() {
        for r in [[0.4, -0.9, 0.3], [3.3, 0.2, -3.0], [0.1, 2.0, 0.1], [-0.6, -6.0, 0.2]] {
            let got: [f64; 3] = angles(&euler(r), r);
            assert!(distance(got, r) < 1e-9, "{r:?} {got:?}");
        }
        let h: [f64; 3] = heading(&facing(0.7, 0.3, -0.4));
        assert!(distance(h, [0.7, 0.3, -0.4]) < 1e-9, "{h:?}");
    }

    #[test]
    fn the_spline_passes_every_point() {
        let way: [[f64; 3]; 4] = [[0.0, 0.0, 0.0], [5.0, 3.0, 9.0], [2.0, 8.0, 20.0], [0.0, 0.0, 30.0]];
        let s: Vec<[f64; 3]> = spline(&way);
        for p in way {
            assert!(s.iter().any(|q| distance(*q, p) < 1e-9), "{p:?}");
        }
    }

    #[test]
    fn a_flight_keeps_its_start_and_what_hangs_from_the_owl() {
        let o: Flight = old();
        let way: [[f64; 3]; 3] = [o.owl[40].pos, [40.0, 110.0, 50.0], [80.0, 100.0, 60.0]];
        let v: Flight = fly(&o, &way, 40, 60).unwrap();
        assert_eq!(v.owl[..=40], o.owl[..=40]);
        assert!(distance(v.owl[399].pos, way[2]) < 1e-6);
        for i in 0..400 {
            let (a, b): (f64, f64) = (distance(v.owl[i].pos, v.link[i].pos), distance(o.owl[i].pos, o.link[i].pos));
            let (c, d): (f64, f64) = (distance(v.owl[i].pos, v.camera[i].pos), distance(o.owl[i].pos, o.camera[i].pos));
            assert!((a - b).abs() < 1e-9 && (c - d).abs() < 1e-9, "{i}");
            let h: [f64; 3] = apply(&turned(&euler(v.owl[i].rot)), add(v.link[i].pos, v.owl[i].pos, -1.0));
            assert!(distance(h, [0.1, -1.0, -0.5]) < 1e-9, "{i} {h:?}");
        }
        let ahead: [f64; 3] = apply(&euler(v.owl[300].rot), [0.0, 0.0, 1.0]);
        let moved: [f64; 3] = add(v.owl[301].pos, v.owl[299].pos, -1.0);
        let cos: f64 = (0..3).map(|k| ahead[k] * moved[k]).sum::<f64>() / distance(moved, [0.0; 3]);
        assert!(cos > 0.99, "{cos}");
        assert!((1..400).all(|i| distance(v.owl[i].rot, v.owl[i - 1].rot) < 0.1));
    }

    #[test]
    fn a_path_that_cannot_be_flown_is_refused() {
        let o: Flight = old();
        assert!(fly(&o, &[[0.0; 3]], 10, 10).is_err());
        assert!(fly(&o, &[[0.0; 3], [0.0; 3]], 10, 10).is_err());
        assert!(fly(&o, &[[0.0; 3], [f64::NAN; 3]], 10, 10).is_err());
        assert!(fly(&o, &[[0.0; 3], [9.0; 3]], 399, 10).is_err());
    }
}
