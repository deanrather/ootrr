use std::collections::{BTreeSet as BS, HashMap as HM};

use crate::logic_items::ItemId;
use crate::rng::Rng;
use crate::search::{explore, Search};
use crate::slice::data::Data;
use crate::slice::support::Plan;
use crate::world::{LocId, Placement, World};

use super::{pinned, pinned_item, reserved};

pub const ROUNDS: usize = 8;
pub const TRIES: usize = 40;

pub fn needed(w: &World, place: &Placement) -> Option<BS<LocId>> {
    let mut s: Search = Search::new(w);
    let mut spheres: Vec<Vec<LocId>> = Vec::new();
    let mut found: Vec<LocId> = s.settle(place, false);
    while !s.won() && !found.is_empty() {
        found.sort_unstable();
        for l in &found {
            if let Some(i) = place.get(*l) {
                s.add(i, 1);
            }
        }
        spheres.push(found);
        if s.won() {
            break;
        }
        found = s.settle(place, false);
    }
    if !s.won() {
        return None;
    }
    let mut keep: Placement = place.clone();
    let mut out: BS<LocId> = BS::new();
    for l in spheres.iter().rev().flat_map(|x| x.iter().rev()) {
        let Some(it) = keep.item[*l] else {
            continue;
        };
        if !w.items.adv[it] {
            continue;
        }
        keep.item[*l] = None;
        if !explore(w, &keep, &[]).won() {
            keep.item[*l] = Some(it);
            out.insert(*l);
        }
    }
    Some(out)
}

pub fn estimate(w: &World, place: &Placement, free: &[LocId]) -> Option<BS<LocId>> {
    if let Some(n) = needed(w, place) {
        return Some(n);
    }
    let mut keep: Placement = place.clone();
    let mut held: Vec<(LocId, Option<ItemId>)> = Vec::with_capacity(free.len());
    for l in free {
        held.push((*l, keep.item[*l].take()));
    }
    let give = |h: &[(LocId, Option<ItemId>)]| -> Vec<ItemId> { h.iter().filter_map(|x| x.1).collect() };
    if !explore(w, &keep, &give(&held)).won() {
        return None;
    }
    let mut out: BS<LocId> = BS::new();
    for k in (0..held.len()).rev() {
        let Some(it) = held[k].1 else {
            continue;
        };
        if !w.items.adv[it] {
            continue;
        }
        held[k].1 = None;
        if !explore(w, &keep, &give(&held)).won() {
            held[k].1 = Some(it);
            out.insert(held[k].0);
        }
    }
    Some(out)
}

pub struct Ctx<'a> {
    pub d: &'a Data,
    pub w: &'a World,
    pub p: &'a Plan,
    pub free: &'a [LocId],
    pub fixed: &'a [LocId],
    pub ok: &'a dyn Fn(ItemId, LocId) -> bool,
}

impl Ctx<'_> {
    fn name(&self, l: LocId) -> &str {
        &self.w.locs[l].name
    }

    pub fn shut(&self, l: LocId, i: ItemId) -> bool {
        let name: &str = self.name(l);
        self.p.places.is_off(self.d, name) && !pinned(self.d, self.p, name, &self.w.items.names[i])
    }

    pub fn open(&self, l: LocId) -> bool {
        let name: &str = self.name(l);
        !self.p.places.is_off(self.d, name) && !reserved(self.d, self.p, name) && !self.p.excluded.iter().any(|e| e == name)
    }

    pub fn stays(&self, base: &Placement, taken: &[(LocId, ItemId)]) -> Vec<(LocId, ItemId)> {
        let mut fits: HM<ItemId, bool> = HM::new();
        let mut out: Vec<(LocId, ItemId)> = Vec::new();
        for l in self.free {
            let Some(i) = base.get(*l) else {
                continue;
            };
            let name: &str = self.name(*l);
            if !self.w.items.adv[i] || pinned_item(self.d, self.p, &self.w.items.names[i]) || self.p.excluded.iter().any(|e| e == name) {
                continue;
            }
            if taken.iter().any(|(x, y)| x == l || *y == i) || !(self.ok)(i, *l) {
                continue;
            }
            let has: bool = *fits.entry(i).or_insert_with(|| self.free.iter().any(|b| self.open(*b) && (self.ok)(i, *b)));
            if !has {
                out.push((*l, i));
            }
        }
        out
    }

    pub fn wrong(&self, got: &Placement, need: &BS<LocId>, stay: &[LocId]) -> Vec<LocId> {
        self.free
            .iter()
            .copied()
            .filter(|l| need.contains(l) && !self.fixed.contains(l) && !stay.contains(l))
            .filter(|l| got.get(*l).is_some_and(|i| self.shut(*l, i)))
            .collect()
    }

    pub fn spread(&self, got: &mut Placement, stay: &[LocId], keep: &dyn Fn(&Placement) -> bool, rng: &mut Rng) -> Option<BS<LocId>> {
        for _ in 0..ROUNDS {
            let need: BS<LocId> = needed(self.w, got)?;
            let bad: Vec<LocId> = self.wrong(got, &need, stay);
            if bad.is_empty() {
                return Some(need);
            }
            let mut took: Vec<LocId> = Vec::new();
            let mut moved: bool = false;
            for a in bad {
                let Some(i) = got.get(a) else {
                    continue;
                };
                let mut light: Vec<LocId> = Vec::new();
                let mut heavy: Vec<LocId> = Vec::new();
                for b in self.free.iter().copied() {
                    if need.contains(&b) || took.contains(&b) || self.fixed.contains(&b) || !self.open(b) || !(self.ok)(i, b) {
                        continue;
                    }
                    let Some(j) = got.get(b) else {
                        continue;
                    };
                    if !(self.ok)(j, a) {
                        continue;
                    }
                    if self.w.items.adv[j] { heavy.push(b) } else { light.push(b) }
                }
                rng.shuffle(&mut light);
                rng.shuffle(&mut heavy);
                for b in light.into_iter().chain(heavy).take(TRIES) {
                    let j: Option<ItemId> = got.item[b];
                    got.item[b] = Some(i);
                    got.item[a] = j;
                    if keep(got) {
                        took.push(b);
                        moved = true;
                        break;
                    }
                    got.item[a] = Some(i);
                    got.item[b] = j;
                }
            }
            if !moved {
                return Some(need);
            }
        }
        needed(self.w, got)
    }
}
