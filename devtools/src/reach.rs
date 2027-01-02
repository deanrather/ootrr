use std::collections::{HashMap as Map, VecDeque as Queue};

use crate::air::Wall;
use crate::body::{HIDDEN, MOVES, VOID};
use crate::mat::{V3, len, sub};
use crate::solid::{Hit, Solid, burns, stops, unit};
use crate::water::Pool;

pub const CELL: f64 = 0.5;
pub const WIDE_CELL: f64 = 1.0;
pub const WIDE_FROM: usize = 150_000;
pub const UP: f64 = 1.3;
pub const WAIST: f64 = 0.6;
pub const CHEST: f64 = 1.0;
pub const ROOM: f64 = 0.9;
pub const LAYER: f64 = 0.3;
pub const SLOPE: f64 = 0.5;
pub const SWIM_DEEP: f64 = 0.8;
pub const SWIM_SINK: f64 = 0.4;
pub const SEED_UP: f64 = 1.5;
pub const SEED_DOWN: f64 = 12.0;
pub const NEAR: f64 = 0.75;
pub const LOOK: f64 = 10.0;
pub const EYE: f64 = 1.0;
pub const MOST: usize = 12_000_000;
pub const MARGIN: f64 = 60.0;
pub const LAYERS: usize = 8;
const LANES: [f64; 5] = [0.0, 0.5, -0.5, 1.0, -1.0];
pub const AROUND: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Col {
    n: u8,
    swim: u8,
    got: u8,
    y: [f32; LAYERS],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    pub at: V3,
    pub swim: bool,
    pub tag: Option<i32>,
}

#[derive(Default)]
pub struct Reach {
    pub cell: f64,
    radius: f64,
    cols: Map<(i32, i32), Col>,
    pub seeds: usize,
    pub nodes: usize,
    pub capped: bool,
}

pub fn clear(s: &Solid, from: V3, to: V3) -> bool {
    let d: V3 = sub(to, from);
    let l: f64 = len(d);
    l < 1e-9 || s.ray_but(from, unit(d), l, MOVES).is_none()
}

fn heights(s: &Solid, pool: Option<&Pool>, x: f64, z: f64) -> Col {
    let all: Vec<Hit> = s.line(x, z);
    let mut ys: Vec<(f64, bool)> = Vec::new();
    for h in all.iter().filter(|h| stops(h.flags) && h.flags & (HIDDEN | VOID) == 0 && h.normal[1] >= SLOPE) {
        let y: f64 = h.at[1];
        if burns(&all, y) || all.iter().any(|c| stops(c.flags) && c.flags & MOVES == 0 && c.at[1] > y + LAYER && c.at[1] < y + ROOM) {
            continue;
        }
        match ys.last_mut() {
            Some(l) if y - l.0 < LAYER => l.0 = y,
            _ => ys.push((y, false)),
        }
    }
    for w in pool.map(|p| p.surfaces(x, z)).unwrap_or_default() {
        let bed: Option<f64> = ys.iter().filter(|h| !h.1 && h.0 < w.surface).map(|h| h.0).reduce(f64::max);
        if bed.is_some_and(|b| w.surface - b > SWIM_DEEP) && !ys.iter().any(|h| (h.0 - (w.surface - SWIM_SINK)).abs() < LAYER) {
            ys.push((w.surface - SWIM_SINK, true));
        }
    }
    ys.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut c: Col = Col::default();
    let skip: usize = ys.len().saturating_sub(LAYERS);
    for (y, swim) in ys.into_iter().skip(skip) {
        c.y[c.n as usize] = y as f32;
        if swim {
            c.swim |= 1 << c.n;
        }
        c.n += 1;
    }
    c
}

impl Reach {
    pub fn cell_for(s: &Solid) -> f64 {
        if s.len() > WIDE_FROM { WIDE_CELL } else { CELL }
    }

    fn key(&self, x: f64, z: f64) -> (i32, i32) {
        ((x / self.cell).floor() as i32, (z / self.cell).floor() as i32)
    }

    fn mid(&self, k: (i32, i32)) -> (f64, f64) {
        ((k.0 as f64 + 0.5) * self.cell, (k.1 as f64 + 0.5) * self.cell)
    }

    fn col(&mut self, s: &Solid, pool: Option<&Pool>, k: (i32, i32)) -> Col {
        if let Some(c) = self.cols.get(&k) {
            return *c;
        }
        let (x, z): (f64, f64) = self.mid(k);
        let c: Col = heights(s, pool, x, z);
        self.cols.insert(k, c);
        c
    }

    fn mark(&mut self, k: (i32, i32), i: usize) -> bool {
        let Some(c) = self.cols.get_mut(&k) else {
            return false;
        };
        if c.got & (1 << i) != 0 {
            return false;
        }
        c.got |= 1 << i;
        self.nodes += 1;
        true
    }

    fn step(&self, s: &Solid, a: (i32, i32), ya: f64, b: (i32, i32), yb: f64) -> bool {
        let (ax, az): (f64, f64) = self.mid(a);
        let (bx, bz): (f64, f64) = self.mid(b);
        let hi: f64 = ya.max(yb);
        let top: f64 = hi + WAIST;
        let far: f64 = (bx - ax).hypot(bz - az);
        let (sx, sz): (f64, f64) = ((az - bz) / far * self.radius, (bx - ax) / far * self.radius);
        let open = |k: f64| [top, hi + CHEST].iter().all(|y| clear(s, [ax + k * sx, *y, az + k * sz], [bx + k * sx, *y, bz + k * sz]));
        if !open(0.0) || self.radius > 0.0 && !LANES.iter().any(|k| open(k - 1.0) && open(k + 1.0)) {
            return false;
        }
        if yb > ya + LAYER && !clear(s, [ax, ya + LAYER, az], [ax, top, az]) {
            return false;
        }
        ya - yb <= UP || clear(s, [bx, top, bz], [bx, yb + LAYER, bz])
    }

    #[cfg(test)]
    pub fn of(s: &Solid, pool: Option<&Pool>, seeds: &[V3], cell: f64) -> Reach {
        Reach::boxed(s, pool, seeds, &[], cell, f64::MAX, 0.0)
    }

    pub fn boxed(s: &Solid, pool: Option<&Pool>, seeds: &[V3], exits: &[Wall], cell: f64, margin: f64, radius: f64) -> Reach {
        let leaves = |x: f64, y: f32, z: f64| exits.iter().any(|e| e.holds([x, y as f64 + WAIST, z]));
        let meets = |a: V3, b: V3| exits.iter().any(|e| e.meets(a, b));
        let lo: [f64; 2] = seeds.iter().fold([f64::MAX; 2], |a, p| [a[0].min(p[0]), a[1].min(p[2])]);
        let hi: [f64; 2] = seeds.iter().fold([f64::MIN; 2], |a, p| [a[0].max(p[0]), a[1].max(p[2])]);
        let mut r: Reach = Reach { cell, radius, ..Reach::default() };
        let mut q: Queue<((i32, i32), usize)> = Queue::new();
        for p in seeds {
            let k: (i32, i32) = r.key(p[0], p[2]);
            let c: Col = r.col(s, pool, k);
            let best: Option<usize> = (0..c.n as usize).filter(|i| (c.y[*i] as f64) <= p[1] + SEED_UP && p[1] - c.y[*i] as f64 <= SEED_DOWN).max_by(|a, b| c.y[*a].total_cmp(&c.y[*b]));
            if let Some(i) = best
                && !leaves(p[0], c.y[i], p[2])
                && r.mark(k, i)
            {
                r.seeds += 1;
                q.push_back((k, i));
            }
        }
        while let Some((k, i)) = q.pop_front() {
            if r.nodes >= MOST {
                r.capped = true;
                break;
            }
            let here: Col = r.col(s, pool, k);
            let y: f64 = here.y[i] as f64;
            let (ax, az): (f64, f64) = r.mid(k);
            if here.swim & (1 << i) != 0 && i > 0 && r.mark(k, i - 1) {
                q.push_back((k, i - 1));
            }
            for (dx, dz) in AROUND {
                let n: (i32, i32) = (k.0 + dx, k.1 + dz);
                let (mx, mz): (f64, f64) = r.mid(n);
                if mx < lo[0] - margin || mz < lo[1] - margin || mx > hi[0] + margin || mz > hi[1] + margin {
                    continue;
                }
                let c: Col = r.col(s, pool, n);
                let Some(j) = (0..c.n as usize).filter(|j| (c.y[*j] as f64) <= y + UP).max_by(|a, b| c.y[*a].total_cmp(&c.y[*b])) else {
                    continue;
                };
                let eye: f64 = y.max(c.y[j] as f64) + WAIST;
                if c.got & (1 << j) != 0 || leaves(mx, c.y[j], mz) || meets([ax, eye, az], [mx, eye, mz]) || !r.step(s, k, y, n, c.y[j] as f64) {
                    continue;
                }
                if r.mark(n, j) {
                    q.push_back((n, j));
                }
            }
        }
        r
    }

    fn layer_at(&self, p: V3) -> Option<((i32, i32), usize)> {
        let k: (i32, i32) = self.key(p[0], p[2]);
        let c: &Col = self.cols.get(&k)?;
        (0..c.n as usize).filter(|i| c.got & (1 << i) != 0 && (c.y[*i] as f64) <= p[1] + SEED_UP && p[1] - c.y[*i] as f64 <= SEED_DOWN).max_by(|a, b| c.y[*a].total_cmp(&c.y[*b])).map(|i| (k, i))
    }

    fn tags(&self, s: &Solid, tagged: &[(V3, i32)]) -> Map<((i32, i32), usize), i32> {
        let mut out: Map<((i32, i32), usize), i32> = Map::new();
        let mut q: Queue<((i32, i32), usize)> = Queue::new();
        for (p, tag) in tagged {
            if let Some(n) = self.layer_at(*p)
                && !out.contains_key(&n)
            {
                out.insert(n, *tag);
                q.push_back(n);
            }
        }
        while let Some((k, i)) = q.pop_front() {
            let Some(here) = self.cols.get(&k).copied() else {
                continue;
            };
            let tag: i32 = out[&(k, i)];
            let y: f64 = here.y[i] as f64;
            if here.swim & (1 << i) != 0 && i > 0 && !out.contains_key(&(k, i - 1)) {
                out.insert((k, i - 1), tag);
                q.push_back((k, i - 1));
            }
            for (dx, dz) in AROUND {
                let n: (i32, i32) = (k.0 + dx, k.1 + dz);
                let Some(c) = self.cols.get(&n).copied() else {
                    continue;
                };
                let Some(j) = (0..c.n as usize).filter(|j| (c.y[*j] as f64) <= y + UP).max_by(|a, b| c.y[*a].total_cmp(&c.y[*b])) else {
                    continue;
                };
                if c.got & (1 << j) == 0 || out.contains_key(&(n, j)) || !self.step(s, k, y, n, c.y[j] as f64) {
                    continue;
                }
                out.insert((n, j), tag);
                q.push_back((n, j));
            }
        }
        out
    }

    pub fn spots(&self, s: &Solid, tagged: &[(V3, i32)]) -> Vec<Node> {
        let tags: Map<((i32, i32), usize), i32> = self.tags(s, tagged);
        let mut keys: Vec<(i32, i32)> = self.cols.keys().copied().collect();
        keys.sort();
        let mut out: Vec<Node> = Vec::new();
        for k in keys {
            let c: &Col = &self.cols[&k];
            let (x, z): (f64, f64) = self.mid(k);
            for i in 0..c.n as usize {
                if c.got & (1 << i) != 0 {
                    out.push(Node { at: [x, c.y[i] as f64, z], swim: c.swim & (1 << i) != 0, tag: tags.get(&(k, i)).copied() });
                }
            }
        }
        out
    }

    fn reached(&self, k: (i32, i32)) -> Vec<f64> {
        self.cols.get(&k).map(|c| (0..c.n as usize).filter(|i| c.got & (1 << i) != 0).map(|i| c.y[i] as f64).collect()).unwrap_or_default()
    }

    pub fn holds(&self, s: &Solid, p: V3) -> bool {
        let k: (i32, i32) = self.key(p[0], p[2]);
        if self.reached(k).iter().any(|y| (y - p[1]).abs() <= NEAR) {
            return true;
        }
        AROUND.iter().any(|(dx, dz)| {
            let n: (i32, i32) = (k.0 + dx, k.1 + dz);
            let (x, z): (f64, f64) = self.mid(n);
            self.reached(n).iter().any(|y| (y - p[1]).abs() <= NEAR && clear(s, [x, y.max(p[1]) + WAIST, z], [p[0], y.max(p[1]) + WAIST, p[2]]))
        })
    }

    pub fn sees(&self, s: &Solid, p: V3, within: f64) -> bool {
        let k: (i32, i32) = self.key(p[0], p[2]);
        let span: i32 = (within / self.cell).ceil() as i32;
        let mut near: Vec<(f64, V3)> = Vec::new();
        for dx in -span..=span {
            for dz in -span..=span {
                let n: (i32, i32) = (k.0 + dx, k.1 + dz);
                let (x, z): (f64, f64) = self.mid(n);
                for y in self.reached(n) {
                    let eye: V3 = [x, y + EYE, z];
                    let far: f64 = len(sub(eye, p));
                    if far <= within {
                        near.push((far, eye));
                    }
                }
            }
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.iter().any(|(_, eye)| clear(s, *eye, p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::{LAVA, Place, YES};
    use crate::rules::made::{floor, quad};

    fn wall(s: &mut Solid, x: f32) {
        quad(s, [[x, -1.0, -30.0], [x, -1.0, 30.0], [x, 9.0, 30.0], [x, 9.0, -30.0]], YES, 7);
    }

    #[test]
    fn reach_walks_the_floor_from_a_seed_and_stops_at_a_wall() {
        let mut s: Solid = Solid::default();
        floor(&mut s, 20.0, 0.0, YES);
        wall(&mut s, 5.0);
        let r: Reach = Reach::of(&s, None, &[[0.0, 0.0, 0.0]], CELL);
        assert!(r.seeds == 1 && r.nodes > 100);
        assert!(r.holds(&s, [-8.0, 0.0, 3.0]));
        assert!(r.holds(&s, [4.6, 0.0, 0.0]));
        assert!(!r.holds(&s, [5.6, 0.0, 0.0]));
        assert!(!r.holds(&s, [12.0, 0.0, -4.0]));
    }

    #[test]
    fn reach_sees_a_point_in_the_air_of_the_room_and_none_behind_the_wall() {
        let mut s: Solid = Solid::default();
        floor(&mut s, 20.0, 0.0, YES);
        wall(&mut s, 5.0);
        let r: Reach = Reach::of(&s, None, &[[0.0, 0.0, 0.0]], CELL);
        assert!(r.sees(&s, [3.0, 4.0, 0.0], LOOK));
        assert!(!r.sees(&s, [5.2, 1.0, 0.0], LOOK));
    }

    #[test]
    fn reach_drops_off_a_ledge_and_climbs_no_higher_than_a_step() {
        let mut s: Solid = Solid::default();
        quad(&mut s, [[-10.0, 0.0, -10.0], [-10.0, 0.0, 10.0], [0.0, 0.0, 10.0], [0.0, 0.0, -10.0]], YES, 1);
        quad(&mut s, [[0.0, -4.0, -10.0], [0.0, -4.0, 10.0], [10.0, -4.0, 10.0], [10.0, -4.0, -10.0]], YES, 1);
        let top: Reach = Reach::of(&s, None, &[[-5.0, 0.0, 0.0]], CELL);
        assert!(top.holds(&s, [5.0, -4.0, 0.0]));
        let low: Reach = Reach::of(&s, None, &[[5.0, -4.0, 0.0]], CELL);
        assert!(low.holds(&s, [8.0, -4.0, 2.0]) && !low.holds(&s, [-5.0, 0.0, 0.0]));
    }

    #[test]
    fn bug_reach_stops_at_an_exit_and_takes_no_seed_inside_it() {
        let mut s: Solid = Solid::default();
        floor(&mut s, 20.0, 0.0, YES);
        let area: Place = Place { actor: "Area".to_string(), at: [5.0, 0.0, 0.0], rotate: [0.0; 3], scale: [1.0, 3.0, 30.0] };
        let exit: Wall = Wall::of(1, &area, &[[-1.0; 3], [1.0; 3]]);
        let r: Reach = Reach::boxed(&s, None, &[[0.0, 0.0, 0.0], [5.0, 0.0, 0.0]], &[exit], CELL, f64::MAX, 0.0);
        assert_eq!(r.seeds, 1);
        assert!(r.holds(&s, [3.0, 0.0, 0.0]) && !r.holds(&s, [5.0, 0.0, 0.0]) && !r.holds(&s, [9.0, 0.0, 0.0]));
    }

    #[test]
    fn a_diagonal_step_cannot_cut_across_an_exit_box_corner() {
        let mut s: Solid = Solid::default();
        quad(&mut s, [[0.1, 0.0, 0.1], [0.1, 0.0, 0.9], [0.9, 0.0, 0.9], [0.9, 0.0, 0.1]], YES, 1);
        quad(&mut s, [[1.1, 0.0, 1.1], [1.1, 0.0, 1.9], [1.9, 0.0, 1.9], [1.9, 0.0, 1.1]], YES, 1);
        let area: Place = Place { actor: "Area".to_string(), at: [1.9, 0.0, 0.1], rotate: [0.0; 3], scale: [1.0; 3] };
        let exit: Wall = Wall::of(1, &area, &[[-1.0; 3], [1.0; 3]]);
        assert!(!exit.holds([0.5, WAIST, 0.5]) && !exit.holds([1.5, WAIST, 1.5]));
        let nodes = |exits: &[Wall]| Reach::boxed(&s, None, &[[0.5, 0.0, 0.5]], exits, WIDE_CELL, f64::MAX, 0.0).nodes;
        assert_eq!((nodes(&[]), nodes(&[exit])), (2, 1));
    }

    #[test]
    fn a_gap_narrower_than_links_body_stops_the_flood() {
        let passes_at = |mid: f32, gap: f32, radius: f64| {
            let mut s: Solid = Solid::default();
            floor(&mut s, 20.0, 0.0, YES);
            for (a, b) in [(-20.0, mid - gap / 2.0), (mid + gap / 2.0, 20.0)] {
                quad(&mut s, [[5.0, -1.0, a], [5.0, -1.0, b], [5.0, 9.0, b], [5.0, 9.0, a]], YES, 7);
            }
            Reach::boxed(&s, None, &[[0.0, 0.0, 0.0]], &[], WIDE_CELL, f64::MAX, radius).holds(&s, [8.5, 0.0, 0.5])
        };
        for mid in [0.5, 0.6, 0.35] {
            assert!(!passes_at(mid, 0.5, 0.35) && !passes_at(mid, 0.3, 0.35) && !passes_at(mid, 0.3, 0.23), "{mid}");
        }
        assert!(passes_at(0.5, 0.5, 0.23));
        for mid in [0.5, 0.75, 0.2] {
            assert!(passes_at(mid, 0.9, 0.35) && passes_at(mid, 0.9, 0.23), "{mid}");
        }
    }

    #[test]
    fn bug_reach_walks_on_no_lava_nor_on_a_floor_sunk_in_it() {
        let mut s: Solid = Solid::default();
        quad(&mut s, [[-10.0, 2.0, -10.0], [-10.0, 2.0, 10.0], [0.0, 2.0, 10.0], [0.0, 2.0, -10.0]], YES, 1);
        quad(&mut s, [[0.0, 0.0, -10.0], [0.0, 0.0, 10.0], [10.0, 0.0, 10.0], [10.0, 0.0, -10.0]], YES | LAVA, 2);
        quad(&mut s, [[0.0, -1.0, -10.0], [0.0, -1.0, 10.0], [10.0, -1.0, 10.0], [10.0, -1.0, -10.0]], YES, 3);
        quad(&mut s, [[4.0, 0.5, -2.0], [4.0, 0.5, 2.0], [6.0, 0.5, 2.0], [6.0, 0.5, -2.0]], YES, 4);
        let r: Reach = Reach::of(&s, None, &[[-5.0, 2.0, 0.0], [5.0, 0.0, 0.0]], CELL);
        assert!(r.seeds == 1 && r.holds(&s, [-2.0, 2.0, 3.0]));
        assert!(!r.holds(&s, [3.0, 0.0, 0.0]) && !r.holds(&s, [3.0, -1.0, 0.0]) && !r.holds(&s, [5.0, 0.5, 0.0]));
    }

    #[test]
    fn bug_a_wall_hanging_above_waist_still_stops_the_flood() {
        let mut s: Solid = Solid::default();
        floor(&mut s, 20.0, 0.0, YES);
        quad(&mut s, [[5.0, 0.85, -20.0], [5.0, 0.85, 20.0], [5.0, 6.0, 20.0], [5.0, 6.0, -20.0]], YES, 2);
        let r: Reach = Reach::of(&s, None, &[[0.0, 0.0, 0.0]], WIDE_CELL);
        assert!(r.holds(&s, [3.0, 0.0, 0.0]) && !r.holds(&s, [7.0, 0.0, 0.0]));
    }

    #[test]
    fn reach_has_no_node_where_there_is_no_floor() {
        let mut s: Solid = Solid::default();
        floor(&mut s, 10.0, 0.0, YES);
        let r: Reach = Reach::of(&s, None, &[[0.0, 0.0, 0.0]], CELL);
        assert!(!r.holds(&s, [14.0, 0.0, 0.0]));
        assert!(r.holds(&s, [9.0, 0.0, 9.0]));
    }
}
