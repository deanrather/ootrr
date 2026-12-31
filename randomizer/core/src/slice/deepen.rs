use crate::logic_items::ItemId;
use crate::progression_places::need::sphere_of;
use crate::rng::Rng;
use crate::search::explore;
use crate::world::{LocId, Placement, World};

pub const ROUNDS: usize = 160;
pub const TRIES: usize = 24;
pub const SHARE: f64 = 0.6;
pub const HALF: f64 = 0.5;
pub const LATE_SHARE: f64 = 0.4;
pub const LATE: [&str; 1] = ["Light Arrows"];

pub const SPREAD: [&str; 40] = [
    "Progressive Hookshot", "Bow", "Slingshot", "Bomb Bag", "Megaton Hammer", "Iron Boots", "Hover Boots",
    "Progressive Strength Upgrade", "Progressive Scale", "Magic Meter", "Lens of Truth", "Boomerang", "Ocarina",
    "Goron Tunic", "Zora Tunic", "Mirror Shield", "Light Arrows", "Fire Arrows", "Dins Fire", "Zeldas Lullaby",
    "Eponas Song", "Sarias Song", "Suns Song", "Song of Time", "Song of Storms", "Minuet of Forest", "Bolero of Fire",
    "Serenade of Water", "Requiem of Spirit", "Nocturne of Shadow", "Prelude of Light", "Kokiri Emerald", "Goron Ruby",
    "Zora Sapphire", "Forest Medallion", "Fire Medallion", "Water Medallion", "Spirit Medallion", "Shadow Medallion",
    "Light Medallion",
];

pub fn spreads(w: &World, i: ItemId) -> bool {
    w.items.adv[i] && SPREAD.contains(&w.items.names[i].as_str())
}

fn late(w: &World, i: ItemId) -> bool {
    LATE.contains(&w.items.names[i].as_str())
}

struct Shape {
    sph: Vec<usize>,
    share: Vec<f64>,
}

impl Shape {
    fn new(w: &World, g: &Placement, free: &[LocId]) -> Shape {
        let sph: Vec<usize> = sphere_of(w, g, free);
        let reach: Vec<usize> = free.iter().map(|l| sph[*l]).filter(|s| *s != usize::MAX).collect();
        let top: usize = reach.iter().copied().max().unwrap_or(0);
        let n: f64 = reach.len().max(1) as f64;
        let share: Vec<f64> = (0..=top).map(|k| reach.iter().filter(|s| **s <= k).count() as f64 / n).collect();
        Shape { sph, share }
    }

    fn at(&self, l: LocId) -> f64 {
        self.share.get(self.sph[l]).copied().unwrap_or(1.0)
    }
}

fn overloaded(w: &World, g: &Placement, free: &[LocId], s: &Shape) -> Option<usize> {
    let total: usize = free.iter().filter(|l| g.get(**l).is_some_and(|i| spreads(w, i))).count();
    for (k, sh) in s.share.iter().enumerate() {
        if *sh >= HALF {
            break;
        }
        let n: usize = free.iter().filter(|l| s.sph[**l] <= k && g.get(**l).is_some_and(|i| spreads(w, i))).count();
        let cap: usize = ((sh * total as f64 * SHARE).floor() as usize).max(1);
        if n > cap {
            return Some(k);
        }
    }
    None
}

fn reach(w: &World, g: &Placement, free: &[LocId]) -> usize {
    let s = explore(w, g, &[]);
    free.iter().filter(|l| s.loc_access(**l)).count()
}

pub fn deepen(
    w: &World,
    got: &Placement,
    free: &[LocId],
    held: &[LocId],
    ok: &dyn Fn(ItemId, LocId) -> bool,
    good: &dyn Fn(&Placement) -> bool,
    rng: &mut Rng,
) -> Placement {
    let mut g: Placement = got.clone();
    let mut stuck: Vec<LocId> = Vec::new();
    let base: usize = reach(w, &g, free);
    for _ in 0..ROUNDS {
        let s: Shape = Shape::new(w, &g, free);
        let early_late: Vec<LocId> = free
            .iter()
            .copied()
            .filter(|l| !held.contains(l) && !stuck.contains(l) && s.at(*l) < LATE_SHARE && g.get(*l).is_some_and(|i| late(w, i)))
            .collect();
        let (mut from, floor): (Vec<LocId>, f64) = if !early_late.is_empty() {
            (early_late, LATE_SHARE)
        } else if let Some(k) = overloaded(w, &g, free, &s) {
            let v: Vec<LocId> = free
                .iter()
                .copied()
                .filter(|l| s.sph[*l] <= k && !held.contains(l) && !stuck.contains(l) && g.get(*l).is_some_and(|i| spreads(w, i)))
                .collect();
            (v, s.share.get(k).copied().unwrap_or(1.0) + f64::EPSILON)
        } else {
            break;
        };
        if from.is_empty() {
            break;
        }
        rng.shuffle(&mut from);
        let a: LocId = from[0];
        let Some(it) = g.get(a) else {
            break;
        };
        let mut to: Vec<LocId> = free
            .iter()
            .copied()
            .filter(|l| s.sph[*l] != usize::MAX && s.at(*l) >= floor && !held.contains(l) && ok(it, *l) && g.get(*l).is_some_and(|j| !w.items.adv[j] && ok(j, a)))
            .collect();
        rng.shuffle(&mut to);
        let mut moved: bool = false;
        for b in to.into_iter().take(TRIES) {
            let j: Option<ItemId> = g.item[b];
            g.item[b] = Some(it);
            g.item[a] = j;
            if reach(w, &g, free) >= base && good(&g) {
                moved = true;
                break;
            }
            g.item[a] = Some(it);
            g.item[b] = j;
        }
        if !moved {
            stuck.push(a);
        }
    }
    g
}
