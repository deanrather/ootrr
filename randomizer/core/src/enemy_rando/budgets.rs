use std::collections::{BTreeMap as Tree, BTreeSet as Set, HashMap as Map};

use crate::enemy_rando::data::{self as ed, Age, Data, Kind, Placement};
use crate::enemy_rando::heap_budget::{Heap, HEAP_BUDGET};
use crate::enemy_rando::joint_budget::{Joints, JOINT_BUDGET};
use crate::enemy_rando::plan::{ages, near_sq, present, Pick};
use crate::error::{Error as E, Res};

pub const RADIUS: f64 = 130.0;

type Pt = ([f64; 3], u32, u32);

#[derive(Default)]
pub struct Circles<'a, const CAP: u32> {
    pts: Tree<(&'a str, u8), Vec<Pt>>,
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    near_sq(a, b) <= RADIUS * RADIUS
}

fn kind_at<'a>(d: &'a Data, kind: &str, at: &str) -> Res<&'a Kind> {
    d.kind(kind).ok_or_else(|| E::Msg(format!("enemy budgets: {kind} at {at} is not in {}", ed::KINDS_FILE)))
}

impl<'a, const CAP: u32> Circles<'a, CAP> {
    pub(crate) fn filled(d: &'a Data, picks: &[Pick], cost: impl Fn(&Kind) -> u32) -> Res<Circles<'a, CAP>> {
        let to: Map<&str, &str> = picks.iter().map(|k| (k.id.as_str(), k.to.as_str())).collect();
        let mut out: Circles<'a, CAP> = Circles::default();
        for (_, p) in present(d) {
            let k: &str = to.get(p.id.as_str()).copied().unwrap_or(p.kind.as_str());
            out.put(p.map.as_str(), p.age, p.pos, cost(kind_at(d, k, &p.id)?));
        }
        Ok(out)
    }

    pub(crate) fn spare(&self, map: &'a str, age: Age, pos: [f64; 3]) -> u32 {
        let mut most: u32 = 0;
        for g in ages(age) {
            let mut sum: u32 = 0;
            for &(q, c, t) in self.pts.get(&(map, *g)).map_or(&[][..], |v| v.as_slice()) {
                if near(q, pos) {
                    sum += c;
                    most = most.max(t);
                }
            }
            most = most.max(sum);
        }
        CAP.saturating_sub(most)
    }

    pub fn fits(&self, map: &'a str, age: Age, pos: [f64; 3], cost: u32) -> bool {
        cost == 0 || cost <= self.spare(map, age, pos)
    }

    pub fn put(&mut self, map: &'a str, age: Age, pos: [f64; 3], cost: u32) {
        for g in ages(age) {
            let v: &mut Vec<Pt> = self.pts.entry((map, *g)).or_default();
            let mut n: u32 = cost;
            for (q, c, t) in v.iter_mut() {
                if near(*q, pos) {
                    *t += cost;
                    n += *c;
                }
            }
            v.push((pos, cost, n));
        }
    }

    pub(crate) fn swap(&mut self, map: &'a str, age: Age, pos: [f64; 3], old_cost: u32, new_cost: u32) -> Res<()> {
        for g in ages(age) {
            let v: &mut Vec<Pt> = self.pts.get_mut(&(map, *g)).ok_or_else(|| E::Msg(format!("enemy budgets: no enemy reserved on {map} age {g} to swap")))?;
            let i: usize = v
                .iter()
                .position(|&(q, c, _)| q == pos && c == old_cost)
                .ok_or_else(|| E::Msg(format!("enemy budgets: no enemy of cost {old_cost} reserved at {pos:?} on {map} age {g} to swap")))?;
            v[i].1 = new_cost;
            for (q, _, t) in v.iter_mut() {
                if near(*q, pos) {
                    *t = *t + new_cost - old_cost;
                }
            }
        }
        Ok(())
    }

    pub(crate) fn over(&self) -> Vec<(&'a str, u8, [f64; 3], u32)> {
        let mut out: Vec<(&'a str, u8, [f64; 3], u32)> = Vec::new();
        for (&(m, g), v) in &self.pts {
            for &(q, _, t) in v {
                if t > CAP {
                    out.push((m, g, q, t));
                }
            }
        }
        out
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Cost {
    joints: u32,
    heap: u32,
}

impl Cost {
    pub(crate) fn above(self, old: Cost) -> Cost {
        Cost { joints: self.joints.saturating_sub(old.joints), heap: self.heap.saturating_sub(old.heap) }
    }

    pub(crate) fn within(self, spare: Cost) -> bool {
        self.joints <= spare.joints && self.heap <= spare.heap
    }
}

pub(crate) struct Budgets<'a> {
    d: &'a Data,
    enhanced: bool,
    joints: Joints<'a>,
    heap: Heap<'a>,
}

impl<'a> Budgets<'a> {
    pub(crate) fn after(d: &'a Data, enhanced: bool, picks: &[Pick]) -> Res<Budgets<'a>> {
        Ok(Budgets { d, enhanced, joints: Joints::after(d, picks)?, heap: Heap::after(d, enhanced, picks)? })
    }

    pub(crate) fn of(&self, k: &Kind) -> Cost {
        Cost { joints: k.joint_count, heap: k.heap(self.enhanced) }
    }

    pub(crate) fn cost(&self, kind: &str, at: &str) -> Res<Cost> {
        Ok(self.of(kind_at(self.d, kind, at)?))
    }

    pub(crate) fn spare(&self, p: &'a Placement) -> Cost {
        Cost { joints: self.joints.spare(&p.map, p.age, p.pos), heap: self.heap.spare(&p.map, p.age, p.pos) }
    }

    pub(crate) fn put(&mut self, p: &'a Placement, pos: [f64; 3], cost: Cost) {
        self.joints.put(&p.map, p.age, pos, cost.joints);
        self.heap.put(&p.map, p.age, pos, cost.heap);
    }

    pub(crate) fn put_joints(&mut self, map: &'a str, age: Age, pos: [f64; 3], joints: u32) {
        self.joints.put(map, age, pos, joints);
    }

    pub(crate) fn swap(&mut self, p: &'a Placement, old: Cost, new: Cost) -> Res<()> {
        self.joints.swap(&p.map, p.age, p.pos, old.joints, new.joints)?;
        self.heap.swap(&p.map, p.age, p.pos, old.heap, new.heap)
    }

    fn worst(&self) -> Tree<(&'static str, &'a str, u8), ([f64; 3], u32)> {
        let mut out: Tree<(&'static str, &'a str, u8), ([f64; 3], u32)> = Tree::new();
        for (what, rows, cap) in [("joint budget", self.joints.over(), JOINT_BUDGET), ("memory budget", self.heap.over(), HEAP_BUDGET)] {
            for (m, g, q, t) in rows {
                let e: &mut ([f64; 3], u32) = out.entry((what, m, g)).or_insert((q, t - cap));
                if t - cap > e.1 {
                    *e = (q, t - cap);
                }
            }
        }
        out
    }

    pub(crate) fn over_maps(&self) -> Set<(&'static str, &'a str, u8)> {
        self.worst().into_keys().collect()
    }

    pub(crate) fn overrun(&self, skip: &Set<(&'static str, &'a str, u8)>, why: &str, warn: &mut Vec<String>) {
        for (at, (q, by)) in self.worst().into_iter().filter(|(at, _)| !skip.contains(at)) {
            warn.push(format!("{}: {} {} over by {by} at {:.0},{:.0} ({why})", at.0, at.1, if at.2 == 0 { "child" } else { "adult" }, q[0], q[2]));
        }
    }
}
