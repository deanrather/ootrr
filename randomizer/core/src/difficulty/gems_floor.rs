use crate::difficulty::gems::{Reward, Room};

pub const VERTEX: usize = 16;
pub const EDGE: usize = 24;
pub const FACE: usize = 12;
pub const PADS: [usize; 4] = [0, 4, 8, 12];
pub const FEWEST_SIDES: i16 = 3;
pub const MOST_SIDES: i16 = 64;
pub const FAR: f32 = 5000.0;
pub const BELOW: f32 = 1.5;
pub const ABOVE: f32 = 0.3;

pub type Poly = Vec<[f32; 3]>;

pub fn path(map: &str) -> String {
    format!("Phive/NavMesh/{map}.Nin_Ounce_NVN2.bphnm.zs")
}

fn word(b: &[u8], o: usize) -> Option<[u8; 4]> {
    b.get(o..o + 4)?.try_into().ok()
}

fn f32_at(b: &[u8], o: usize) -> Option<f32> {
    word(b, o).map(f32::from_le_bytes)
}

fn i32_at(b: &[u8], o: usize) -> Option<i32> {
    word(b, o).map(i32::from_le_bytes)
}

fn i16_at(b: &[u8], o: usize) -> Option<i16> {
    let w: [u8; 2] = b.get(o..o + 2)?.try_into().ok()?;
    Some(i16::from_le_bytes(w))
}

fn vertex(b: &[u8], o: usize) -> Option<[f32; 3]> {
    let p: [f32; 3] = [f32_at(b, o)?, f32_at(b, o + 4)?, f32_at(b, o + 8)?];
    (f32_at(b, o + 12)? == 1.0 && p.iter().all(|v| v.abs() < FAR)).then_some(p)
}

fn runs(b: &[u8]) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut o: usize = 0;
    while o + VERTEX <= b.len() {
        if vertex(b, o).is_none() {
            o += 4;
            continue;
        }
        let s: usize = o;
        while o + VERTEX <= b.len() && vertex(b, o).is_some() {
            o += VERTEX;
        }
        let n: usize = (o - s) / VERTEX;
        if n >= FEWEST_SIDES as usize {
            out.push((s, n));
        }
    }
    out
}

fn is_edge(b: &[u8], o: usize, nv: usize) -> bool {
    match (i32_at(b, o), i32_at(b, o + 4)) {
        (Some(a), Some(c)) => a >= 0 && c >= 0 && (a as usize) < nv && (c as usize) < nv,
        _ => false,
    }
}

fn is_face(b: &[u8], o: usize, ne: usize) -> Option<(usize, usize)> {
    let s: i32 = i32_at(b, o)?;
    let n: i16 = i16_at(b, o + 8)?;
    if s < 0 || !(FEWEST_SIDES..=MOST_SIDES).contains(&n) || s as usize + n as usize > ne {
        return None;
    }
    Some((s as usize, n as usize))
}

fn blank(b: &[u8], from: usize, to: usize) -> bool {
    b.get(from..to).is_some_and(|w| w.iter().all(|&x| x == 0))
}

fn mesh(b: &[u8], v0: usize, nv: usize) -> Vec<Poly> {
    let verts: Vec<[f32; 3]> = (0..nv).filter_map(|i| vertex(b, v0 + i * VERTEX)).collect();
    let top: usize = match PADS.iter().map(|p| v0.saturating_sub(*p)).find(|&t| t >= EDGE && blank(b, t, v0) && is_edge(b, t - EDGE, nv)) {
        Some(t) => t,
        None => return Vec::new(),
    };
    let mut e0: usize = top;
    while e0 >= EDGE && is_edge(b, e0 - EDGE, nv) {
        e0 -= EDGE;
    }
    let ne: usize = (top - e0) / EDGE;
    let end: usize = match PADS.iter().map(|p| e0.saturating_sub(*p)).find(|&t| t >= FACE && blank(b, t, e0) && is_face(b, t - FACE, ne).is_some()) {
        Some(t) => t,
        None => return Vec::new(),
    };
    let mut f0: usize = end;
    while f0 >= FACE && is_face(b, f0 - FACE, ne).is_some() {
        f0 -= FACE;
    }
    (f0..end).step_by(FACE).filter_map(|o| is_face(b, o, ne)).map(|(s, n)| {
        (s..s + n).filter_map(|k| i32_at(b, e0 + k * EDGE)).filter_map(|i| verts.get(i as usize).copied()).collect()
    }).collect()
}

pub fn polys(b: &[u8]) -> Vec<Poly> {
    runs(b).into_iter().flat_map(|(s, n)| mesh(b, s, n)).collect()
}

fn inside(p: &Poly, x: f32, z: f32) -> bool {
    let mut c: bool = false;
    for i in 0..p.len() {
        let a: [f32; 3] = p[i];
        let d: [f32; 3] = p[(i + 1) % p.len()];
        if (a[2] > z) != (d[2] > z) && x < (d[0] - a[0]) * (z - a[2]) / (d[2] - a[2]) + a[0] {
            c = !c;
        }
    }
    c
}

fn height(p: &Poly, x: f32, z: f32) -> f32 {
    let (a, b, c): ([f32; 3], [f32; 3], [f32; 3]) = (p[0], p[1], p[2]);
    let u: [f32; 3] = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v: [f32; 3] = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let n: [f32; 3] = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    if n[1].abs() < 1e-6 {
        return a[1];
    }
    a[1] - (n[0] * (x - a[0]) + n[2] * (z - a[2])) / n[1]
}

pub fn floors(ps: &[Poly], x: f32, z: f32) -> Vec<f32> {
    ps.iter().filter(|p| p.len() >= FEWEST_SIDES as usize && inside(p, x, z)).map(|p| height(p, x, z)).collect()
}

pub fn stands(ps: &[Poly], at: [f32; 3]) -> bool {
    floors(ps, at[0], at[2]).iter().any(|h| *h >= at[1] - BELOW && *h <= at[1] + ABOVE)
}

pub fn marks_of(r: &Room) -> Vec<(String, [f32; 3])> {
    let mut v: Vec<(String, [f32; 3])> = vec![("switch".to_string(), r.switch)];
    v.extend(r.gems.iter().enumerate().map(|(i, g)| (format!("rupee {}", i + 1), *g)));
    if let Reward::Door(_) = r.reward {
        v.push(("counter".to_string(), r.counter));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::gems::shipped;
    use crate::romfs::Romfs;
    use std::path::PathBuf as PB;

    fn dump() -> Option<PB> {
        let p: PB = ootrr_game::test_romfs::path();
        if p.is_dir() {
            Some(p)
        } else {
            eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", p.display());
            None
        }
    }

    fn square(at: [f32; 3]) -> Poly {
        vec![[at[0] - 1.0, at[1], at[2] - 1.0], [at[0] + 1.0, at[1], at[2] - 1.0], [at[0] + 1.0, at[1], at[2] + 1.0], [at[0] - 1.0, at[1], at[2] + 1.0]]
    }

    #[test]
    fn a_mark_stands_on_a_face_at_its_height_only() {
        let ps: Vec<Poly> = vec![square([0.0, 100.0, 0.0]), square([0.0, 87.0, 5.0])];
        assert!(stands(&ps, [0.5, 100.6, 0.5]));
        assert!(stands(&ps, [0.0, 100.0, 0.0]));
        assert!(!stands(&ps, [3.0, 100.0, 0.0]), "off the face");
        assert!(!stands(&ps, [0.0, 100.0, 5.0]), "only the floor far below");
        assert_eq!(floors(&ps, 0.0, 5.0), vec![87.0]);
        assert_eq!(path("BottomOfTheWell"), "Phive/NavMesh/BottomOfTheWell.Nin_Ounce_NVN2.bphnm.zs");
    }

    #[test]
    fn every_timed_room_mark_stands_on_the_maps_walkable_floor() {
        let Some(root) = dump() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let mut off: Vec<String> = Vec::new();
        for r in shipped(&mut rf, &|_| None).unwrap().iter() {
            let raw: Vec<u8> = rf.read_zs(&path(&r.map)).unwrap();
            let ps: Vec<Poly> = polys(&raw);
            assert!(ps.len() > 100, "{}: the walk mesh reads ({} faces)", r.map, ps.len());
            for (what, at) in marks_of(r) {
                let hs: Vec<f32> = floors(&ps, at[0], at[2]);
                println!("room {} {what} at {:?}: walkable floor at {:?}", r.id, at, hs);
                if !stands(&ps, at) {
                    off.push(format!("room {} {what} at {:?}: floor at {:?}", r.id, at, hs));
                }
            }
        }
        assert!(off.is_empty(), "marks off the walkable floor: {off:?}");
    }

    #[test]
    fn the_first_well_switch_was_off_the_floor() {
        let Some(root) = dump() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let raw: Vec<u8> = rf.read_zs(&path(crate::difficulty::gems::WELL)).unwrap();
        let ps: Vec<Poly> = polys(&raw);
        let old: [[f32; 3]; 2] = [[25.2, 100.0, -34.6], [26.6, 100.0, -22.3]];
        let hits: usize = old.iter().filter(|p| stands(&ps, **p)).count();
        println!("first Well switch and counter marks on the walkable floor: {hits} of {}", old.len());
        assert_eq!(hits, 0, "the round 17 switch and counter marks are off the floor, the cause of the press that gave no rupees");
        assert!(stands(&ps, [23.2, 100.1, -35.8]), "the spot save stands on the floor");
    }
}
