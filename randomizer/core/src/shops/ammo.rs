use std::collections::BTreeSet as BS;

use crate::rng::Rng;
use crate::shops::data::{Slot, Table};
use crate::shops::layout::{group, own_pool, Place};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Bombs,
    Arrows,
    Seeds,
    Sticks,
    Nuts,
    Bombchus,
}

pub const STANDARD: [Kind; 5] = [Kind::Bombs, Kind::Arrows, Kind::Seeds, Kind::Sticks, Kind::Nuts];
pub const EARLY: [&str; 3] = ["KF Shop", "Market Bazaar", "Kak Bazaar"];
const LATE: [&str; 5] = ["ZD Shop", "GC Shop", "Kak Potion Shop", "Market Bombchu Shop", "Market Potion Shop"];
const CHILD: [&str; 8] = ["KF Shop", "Market Bazaar", "Market Potion Shop", "Market Bombchu Shop", "GC Shop", "ZD Shop", "Kak Bazaar", "Kak Potion Shop"];
const ADULT: [&str; 8] = ["Kak Bazaar", "KF Shop", "Market Bazaar", "Kak Potion Shop", "GC Shop", "ZD Shop", "Market Potion Shop", "Market Bombchu Shop"];
const FILL: [Kind; 6] = [Kind::Bombs, Kind::Seeds, Kind::Sticks, Kind::Nuts, Kind::Arrows, Kind::Bombchus];
const FOREST: [Kind; 2] = [Kind::Nuts, Kind::Sticks];

impl Kind {
    pub fn of(item: &str) -> Option<Kind> {
        let all: [(&str, Kind); 6] = [
            ("Buy Bombs (", Kind::Bombs),
            ("Buy Arrows (", Kind::Arrows),
            ("Buy Deku Seeds (", Kind::Seeds),
            ("Buy Deku Stick (", Kind::Sticks),
            ("Buy Deku Nut (", Kind::Nuts),
            ("Buy Bombchu (", Kind::Bombchus),
        ];
        all.into_iter().find(|(p, _)| item.starts_with(p)).map(|(_, k)| k)
    }

    pub fn drop(self) -> Option<&'static str> {
        match self {
            Kind::Sticks => Some("Deku Stick Drop"),
            Kind::Nuts => Some("Deku Nut Drop"),
            Kind::Bombchus => Some("Bombchu Drop"),
            _ => None,
        }
    }

    fn shops(self) -> (&'static [&'static str], usize) {
        match self {
            Kind::Arrows | Kind::Bombchus => (&ADULT, 3),
            _ => (&CHILD, 2),
        }
    }
}

pub fn kinds(chus: bool) -> Vec<Kind> {
    STANDARD.into_iter().chain(chus.then_some(Kind::Bombchus)).collect()
}

fn rank(order: &[&str], shop: &str) -> usize {
    order.iter().position(|s| *s == shop).unwrap_or(order.len())
}

fn undeal(t: &Table, shop: &str, deals: &mut BS<String>, forced: &[String]) -> bool {
    let last: Option<String> = t.shop(shop).and_then(|sh| sh.deal_order.iter().rev().filter_map(|i| t.at(shop, *i)).map(|s| &s.name).find(|n| deals.contains(*n) && !forced.contains(n)).cloned());
    last.is_some_and(|n| deals.remove(&n))
}

pub(super) fn open_shelves(t: &Table, want: &[Kind], forest: bool, deals: &mut BS<String>, forced: &[String]) {
    let more: usize = if forest { FOREST.len() } else { 0 };
    for (_, shop) in &t.pin {
        while t.slots.iter().filter(|s| &s.shop == shop && !deals.contains(&s.name)).count() <= more && undeal(t, shop, deals, forced) {}
    }
    let mut turn: usize = 0;
    while t.slots.len() - deals.len() < want.len() + t.pin.len() {
        if !(0..EARLY.len()).map(|k| EARLY[(turn + k) % EARLY.len()]).chain(LATE).any(|shop| undeal(t, shop, deals, forced)) {
            break;
        }
        turn += 1;
    }
}

fn home_of(t: &Table, k: Kind) -> Option<&Slot> {
    t.keep.iter().filter(|i| Kind::of(i) == Some(k)).find_map(|i| t.slots.iter().find(|s| &s.item == i))
}

struct Stock<'a> {
    t: &'a Table,
    want: &'a [Kind],
    places: &'a mut [Place],
    held: BS<usize>,
}

impl Stock<'_> {
    fn slot(&self, i: usize) -> &Slot {
        &self.t.slots[i]
    }

    fn open(&self) -> Vec<usize> {
        (0..self.places.len()).filter(|i| !self.places[*i].deal && !self.held.contains(i)).collect()
    }

    fn worth(&self, i: usize) -> usize {
        let item: &str = &self.places[i].item;
        let kind: Option<Kind> = Kind::of(item).filter(|k| self.want.contains(k));
        let same = |f: &dyn Fn(&str) -> bool| self.places.iter().filter(|p| !p.deal && f(&p.item)).count() == 1;
        if kind.is_some() && same(&|x| Kind::of(x) == kind) {
            2
        } else {
            usize::from(self.t.keep.iter().any(|k| k == item) && same(&|x| x == item))
        }
    }

    fn spare(&mut self, from: usize) {
        if self.worth(from) == 0 {
            return;
        }
        let far = |i: &usize| rank(&LATE, &self.slot(*i).shop);
        let to: Option<usize> = self.open().into_iter().filter(|i| far(i) < LATE.len() && self.worth(*i) == 0).min_by_key(far);
        if let Some(i) = to {
            let old: Place = self.places[from].clone();
            self.places[i] = Place { loc: self.places[i].loc.clone(), ..old };
        }
    }

    fn put(&mut self, to: usize, from: Option<usize>, home: &Slot) {
        let (item, actor, price): (String, String, i32) = match from {
            Some(f) => {
                let old: Place = self.places[to].clone();
                let new: &mut Place = &mut self.places[f];
                (std::mem::replace(&mut new.item, old.item), std::mem::replace(&mut new.actor, old.actor), std::mem::replace(&mut new.price, old.price))
            }
            None => {
                self.spare(to);
                (home.item.clone(), home.actor.clone(), home.price)
            }
        };
        let p: &mut Place = &mut self.places[to];
        p.item = item;
        p.actor = actor;
        p.price = price;
        self.held.insert(to);
    }

    fn reserve(&mut self, home: &Slot, sells: &dyn Fn(&str) -> bool, (order, first): (&[&str], usize), rng: &mut Rng) {
        let near = |shop: &str| rank(order, shop) < first;
        let mut open: Vec<usize> = self.open();
        let have: Option<usize> = open.iter().copied().filter(|i| sells(&self.places[*i].item)).min_by_key(|i| rank(order, &self.slot(*i).shop));
        if let Some(i) = have.filter(|i| near(&self.slot(*i).shop)) {
            self.held.insert(i);
            return;
        }
        rng.shuffle(&mut open);
        let side: usize = group(self.t, have.map_or(home, |i| self.slot(i)));
        let key = |i: &usize| {
            let s: &Slot = self.slot(*i);
            let (off, worth): (usize, usize) = (usize::from(group(self.t, s) != side), self.worth(*i));
            let (a, b): (usize, usize) = if have.is_some() { (off, worth) } else { (worth, off) };
            (rank(order, &s.shop), a, b)
        };
        let best: Option<usize> = open.iter().copied().min_by_key(key);
        let gain = |to: usize| have.is_none_or(|i| rank(order, &self.slot(to).shop) < rank(order, &self.slot(i).shop));
        match (best, have) {
            (Some(to), _) if gain(to) => self.put(to, have, home),
            (_, Some(i)) => {
                self.held.insert(i);
            }
            _ => {}
        }
    }
}

pub(super) fn reserve(t: &Table, want: &[Kind], forest: bool, places: &mut [Place], rng: &mut Rng) {
    let mut st: Stock = Stock { t, want, places, held: BS::new() };
    for (item, shop) in &t.pin {
        if let Some(home) = t.slots.iter().find(|s| &s.item == item) {
            st.reserve(home, &|x| x == item, (&[shop.as_str()], 1), rng);
        }
    }
    let near = |k: &Kind| forest && FOREST.contains(k);
    let order: Vec<Kind> = FOREST.into_iter().filter(near).chain(FILL.into_iter().filter(|k| !near(k))).filter(|k| want.contains(k)).collect();
    for k in order {
        if let Some(home) = home_of(t, k) {
            let shops: (&[&str], usize) = if near(&k) { (&CHILD, 1) } else { k.shops() };
            st.reserve(home, &|x| Kind::of(x) == Some(k), shops, rng);
        }
    }
}

pub(super) fn repool(t: &Table, places: &mut [Place]) {
    let mut used: BS<usize> = BS::new();
    for item in t.keep.iter().filter(|i| Kind::of(i).is_none()) {
        let Some(own) = own_pool(item) else {
            continue;
        };
        if places.iter().any(|p| if p.deal { p.pool == own } else { &p.item == item }) {
            continue;
        }
        let spare = |i: &usize| {
            let from: &str = &t.slots[*i].item;
            places[*i].deal && !used.contains(i) && (Kind::of(from).is_some() || own_pool(from).is_none())
        };
        let to: Option<usize> = (0..places.len()).filter(spare).min_by_key(|i| Kind::of(&t.slots[*i].item).is_none());
        if let Some(i) = to {
            places[i].pool = own.to_string();
            used.insert(i);
        }
    }
}

#[cfg(test)]
pub(crate) fn stock(w: &crate::world::World, cnt: &mut [u32]) {
    for (gear, good) in [("Bow", "Buy Arrows (10)"), ("Slingshot", "Buy Deku Seeds (30)"), ("Bomb Bag", "Buy Bombs (10)")] {
        if let Some((_, b)) = w.item(gear).zip(w.item(good)).filter(|(g, _)| cnt[*g] > 0) {
            cnt[b] = cnt[b].max(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shops::data::table;
    use crate::shops::layout::{home, make, make_with, Layout, Room};
    use crate::shops::plan::{Level, Opts, Prices};

    fn levels() -> Vec<Level> {
        [Level::Shuffle, Level::Random].into_iter().chain((1..=8).map(Level::Deals)).collect()
    }

    fn opts(level: Level, chus: bool) -> Opts {
        Opts { level, prices: Prices::Weighted, min: 10, max: 995, chus, ..Opts::default() }
    }

    fn sells(l: &Layout, k: Kind) -> Vec<&Place> {
        l.places.iter().filter(|p| !p.deal && Kind::of(&p.item) == Some(k)).collect()
    }

    #[test]
    fn feat_every_level_keeps_a_vanilla_priced_shelf_of_each_ammo_and_the_kokiri_deku_shield() {
        let t: &Table = table().unwrap();
        for level in levels() {
            for chus in [false, true] {
                for n in 0..60 {
                    let l: Layout = make(&opts(level, chus), &format!("ammo {n}"), Room::any(64)).unwrap();
                    for k in kinds(chus) {
                        let on: Vec<&Place> = sells(&l, k);
                        assert!(!on.is_empty(), "{level:?} {chus} {n}: no shelf sells {k:?}");
                        for p in on {
                            assert!(t.slots.iter().any(|s| s.item == p.item && s.price == p.price && s.actor == p.actor), "{level:?} {n}: {p:?}");
                        }
                    }
                    let shield: bool = l.places.iter().any(|p| !p.deal && p.item == "Buy Deku Shield" && p.loc.starts_with("KF Shop"));
                    assert!(shield, "{level:?} {chus} {n}: the Kokiri Shop sells no Deku Shield");
                }
            }
        }
    }

    #[test]
    fn bug_a_closed_forest_without_ammo_drops_keeps_nuts_and_sticks_in_the_kokiri_shop() {
        let mut bare: usize = 0;
        for level in levels() {
            for chus in [false, true] {
                for n in 0..60 {
                    let here = |forest: bool| {
                        let l: Layout = make(&Opts { forest, ..opts(level, chus) }, &format!("forest {n}"), Room::any(64)).unwrap();
                        assert!(kinds(chus).into_iter().all(|k| !sells(&l, k).is_empty()), "{level:?} {chus} {n}");
                        assert!(l.places.iter().any(|p| !p.deal && p.item == "Buy Deku Shield" && p.loc.starts_with("KF Shop")), "{level:?} {chus} {n}");
                        l
                    };
                    let has = |l: &Layout, k: Kind| sells(l, k).iter().any(|p| p.loc.starts_with("KF Shop"));
                    let old: Layout = here(false);
                    bare += usize::from(!has(&old, Kind::Nuts) && !has(&old, Kind::Seeds));
                    let new: Layout = here(true);
                    assert!(FOREST.into_iter().all(|k| has(&new, k)), "{level:?} {chus} {n}");
                }
            }
        }
        println!("{bare} of 1200 layouts sold neither nuts nor seeds in the Kokiri Shop");
        assert!(bare > 0);
    }

    #[test]
    fn feat_up_to_five_deals_a_shop_every_reserved_shelf_stands_in_an_early_shop() {
        let t: &Table = table().unwrap();
        for level in [Level::Shuffle, Level::Deals(1), Level::Deals(4), Level::Deals(5), Level::Deals(8)] {
            for n in 0..40 {
                let l: Layout = make(&opts(level, true), &format!("early {n}"), Room::any(64)).unwrap();
                for k in kinds(true) {
                    let near: bool = sells(&l, k).iter().any(|p| EARLY.contains(&t.slot(&p.loc).unwrap().shop.as_str()));
                    assert!(near, "{level:?} {n}: no early shop sells {k:?}");
                }
            }
        }
    }

    #[test]
    fn feat_bombs_seeds_sticks_and_nuts_always_stand_in_a_shop_a_child_can_enter() {
        for level in levels() {
            for n in 0..60 {
                let l: Layout = make(&opts(level, true), &format!("child {n}"), Room::any(64)).unwrap();
                for k in [Kind::Bombs, Kind::Seeds, Kind::Sticks, Kind::Nuts] {
                    assert!(sells(&l, k).iter().any(|p| !p.loc.starts_with("Kak ")), "{level:?} {n}: {k:?} only sold to an adult");
                }
            }
        }
    }

    #[test]
    fn feat_eight_deals_leave_58_deals_or_57_with_bombchus_in_logic() {
        for n in 0..20 {
            let seed: String = format!("eight {n}");
            assert_eq!(make(&opts(Level::Deals(8), false), &seed, Room::any(64)).unwrap().deal_count(), 58);
            assert_eq!(make(&opts(Level::Deals(8), true), &seed, Room::any(64)).unwrap().deal_count(), 57);
        }
    }

    #[test]
    fn a_shelf_fixed_by_the_plandomizer_stays_a_deal() {
        let t: &Table = table().unwrap();
        let forced: Vec<String> = t.slots.iter().filter(|s| s.shop == "KF Shop").map(|s| s.name.clone()).collect();
        let l: Layout = make_with(&opts(Level::Deals(8), true), "forced", Room::any(64), &forced).unwrap();
        assert!(forced.iter().all(|f| l.get(f).unwrap().deal));
        assert!(kinds(true).into_iter().all(|k| !sells(&l, k).is_empty()));
    }

    #[test]
    fn the_unshuffled_shops_sell_every_ammo_in_an_early_shop_but_bombchus() {
        let l: Layout = home().unwrap();
        for k in STANDARD {
            assert!(sells(&l, k).iter().any(|p| EARLY.iter().any(|s| p.loc.starts_with(s))), "{k:?}");
        }
        assert_eq!(sells(&l, Kind::Bombchus).len(), 8);
    }
}
