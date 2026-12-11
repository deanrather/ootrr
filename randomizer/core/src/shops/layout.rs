use std::collections::{BTreeMap as BM, BTreeSet as BS};

use crate::error::{Error as E, Res};
use crate::rng::Rng;
use crate::shops::data::{table, Slot, Table};
use crate::shops::plan::{Kinds, Level, Opts, MOST};
use crate::shops::price;
use crate::world::{LocId, World};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub loc: String,
    pub item: String,
    pub actor: String,
    pub price: i32,
    pub deal: bool,
    pub pool: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Room {
    pub any: usize,
    pub once: usize,
}

impl Room {
    pub fn any(n: usize) -> Room {
        Room { any: n, once: 0 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Layout {
    pub places: Vec<Place>,
    pub cut: usize,
}

#[derive(Debug, Clone)]
struct Goods {
    item: String,
    actor: String,
    price: i32,
}

impl Layout {
    pub fn get(&self, loc: &str) -> Option<&Place> {
        self.places.iter().find(|p| p.loc == loc)
    }

    pub fn deals(&self) -> impl Iterator<Item = &Place> {
        self.places.iter().filter(|p| p.deal)
    }

    pub fn deal_count(&self) -> usize {
        self.deals().count()
    }

    pub fn logic_item(&self, loc: &str) -> Option<&str> {
        self.get(loc).map(|p| if p.deal { p.pool.as_str() } else { p.item.as_str() })
    }

    pub fn add_free(&self, w: &World, free: &mut Vec<LocId>) -> Res<()> {
        for p in self.deals() {
            let l: LocId = w.loc(&p.loc).ok_or_else(|| E::Msg(format!("{} is not in the logic world", p.loc)))?;
            free.push(l);
        }
        free.sort_unstable();
        free.dedup();
        Ok(())
    }
}

fn units(t: &Table) -> Vec<(String, Vec<&Slot>)> {
    let mut out: Vec<(String, Vec<&Slot>)> = Vec::new();
    for s in &t.slots {
        let k: String = t.unit(s);
        match out.iter_mut().find(|u| u.0 == k) {
            Some(u) => u.1.push(s),
            None => out.push((k, vec![s])),
        }
    }
    out
}

/// The shelf groups whose goods trade places: each left side position on its own, and one group
/// for the whole right side, so the right side shelves a deal leaves mix across all positions.
const GROUPS: usize = 5;
const RIGHT: usize = 4;

/// Whether `s` stands on the right side of its shop, the four shelves deals take first.
pub fn right_side(t: &Table, s: &Slot) -> bool {
    t.shop(&s.shop).is_some_and(|sh| sh.deal_order.iter().take(4).any(|i| *i == s.slot))
}

fn group(t: &Table, s: &Slot) -> usize {
    if right_side(t, s) {
        RIGHT
    } else {
        s.slot.min(RIGHT - 1)
    }
}

fn deal_slots(t: &Table, o: &Opts, room: Room, rng: &mut Rng, forced: &[String]) -> (BS<String>, usize) {
    let mut all: Vec<(usize, usize, String)> = Vec::new();
    for (si, sh) in t.shops.iter().enumerate().filter(|(_, s)| s.deals) {
        let top: u64 = u64::from(MOST) - u64::from(sh.shop == CHU_SHOP);
        let n: usize = match o.level {
            Level::Deals(n) => n as usize,
            Level::Random if si == 0 => 1 + rng.below(top) as usize,
            Level::Random => rng.below(top + 1) as usize,
            _ => 0,
        };
        for (k, i) in sh.deal_order.iter().take(n.min(top as usize)).enumerate() {
            if let Some(s) = t.at(&sh.shop, *i) {
                all.push((k, si, s.name.clone()));
            }
        }
    }
    all.sort();
    let (mut any, mut once): (usize, usize) = (room.any, room.once);
    let mut out: BS<String> = BS::new();
    let mut cut: usize = 0;
    for (_, si, name) in all {
        if t.shops[si].once && once > 0 {
            once -= 1;
        } else if any > 0 {
            any -= 1;
        } else {
            cut += 1;
            continue;
        }
        out.insert(name);
    }
    for f in forced.iter().filter(|f| t.slots.iter().any(|s| &s.name == *f)) {
        out.insert(f.clone());
    }
    (out, cut)
}

fn rupee(t: &Table, rng: &mut Rng) -> String {
    let total: u64 = t.rupees.iter().map(|r| r.1).sum();
    let mut x: u64 = rng.below(total);
    for (n, w) in &t.rupees {
        if x < *w {
            return n.clone();
        }
        x -= w;
    }
    t.rupees[0].0.clone()
}

const CHU_SHOP: &str = "Market Bombchu Shop";
const CHU_REFILLS: [&str; 3] = ["Buy Bombchu (5)", "Buy Bombchu (10)", "Buy Bombchu (20)"];

pub fn own_pool(item: &str) -> Option<&'static str> {
    Some(match item {
        "Buy Deku Shield" => "Deku Shield",
        "Buy Hylian Shield" => "Hylian Shield",
        "Buy Goron Tunic" => "Goron Tunic",
        "Buy Zora Tunic" => "Zora Tunic",
        "Buy Arrows (10)" => "Arrows (10)",
        "Buy Arrows (30)" | "Buy Arrows (50)" => "Arrows (30)",
        "Buy Bombs (5) for 25 Rupees" | "Buy Bombs (5) for 35 Rupees" => "Bombs (5)",
        "Buy Bombs (10)" => "Bombs (10)",
        "Buy Bombs (20)" | "Buy Bombs (30)" => "Bombs (20)",
        "Buy Deku Nut (5)" => "Deku Nuts (5)",
        "Buy Deku Nut (10)" => "Deku Nuts (10)",
        "Buy Deku Stick (1)" | "Buy Deku Stick (5)" => "Deku Stick (1)",
        "Buy Deku Seeds (10)" | "Buy Deku Seeds (30)" => "Deku Seeds (30)",
        "Buy Heart" => "Recovery Heart",
        "Buy Bombchu (1)" | "Buy Bombchu (3)" | "Buy Bombchu (5)" => "Bombchus (5)",
        "Buy Bombchu (8)" | "Buy Bombchu (10)" => "Bombchus (10)",
        "Buy Bombchu (15)" | "Buy Bombchu (20)" | "Buy Bombchu (30)" => "Bombchus (20)",
        _ => return None,
    })
}

pub const TUNICS: [&str; 2] = ["Buy Goron Tunic", "Buy Zora Tunic"];

/// Whether `item` is a tunic standing in a shop other than its own.
pub fn moved_tunic(t: &Table, item: &str, shop: &str) -> bool {
    TUNICS.contains(&item) && !t.slots.iter().any(|x| x.item == item && x.shop == shop)
}

pub fn make(o: &Opts, seed: &str, room: Room) -> Res<Layout> {
    make_with(o, seed, room, &[])
}

pub fn make_with(o: &Opts, seed: &str, room: Room, forced: &[String]) -> Res<Layout> {
    let t: &Table = table()?;
    let mut rng: Rng = Rng::from_text(&format!("{seed}/shops"));
    let (deals, cut): (BS<String>, usize) = deal_slots(t, o, room, &mut rng, forced);
    let us: Vec<(String, Vec<&Slot>)> = units(t);
    let open: Vec<&(String, Vec<&Slot>)> = us.iter().filter(|(_, ss)| !ss.iter().any(|s| deals.contains(&s.name))).collect();
    let mut given: BM<String, Goods> = BM::new();
    let goods_of = |ss: &[&Slot]| Goods { item: ss[0].item.clone(), actor: ss[0].actor.clone(), price: ss[0].price };
    let mut at_pos: Vec<Vec<Goods>> = Vec::new();
    for at in 0..GROUPS {
        let mut goods: Vec<Goods> = open.iter().filter(|(_, ss)| group(t, ss[0]) == at).map(|(_, ss)| goods_of(ss)).collect();
        rng.shuffle(&mut goods);
        at_pos.push(goods);
    }
    let needed = |item: &str| t.keep.iter().any(|k| k == item) || t.pin.iter().any(|(p, _)| p == item);
    let refill = |item: &str| CHU_REFILLS.contains(&item);
    let mut dealt: Vec<&(String, Vec<&Slot>)> = us.iter().filter(|(_, ss)| ss.iter().any(|s| deals.contains(&s.name))).collect();
    dealt.sort_by_key(|(_, ss)| !refill(&ss[0].item));
    for (_, ss) in dealt {
        let g: Goods = goods_of(ss);
        if !needed(&g.item) || at_pos.iter().flatten().any(|x| x.item == g.item) {
            continue;
        }
        if own_pool(&g.item).is_some() && !(refill(&g.item) && !at_pos.iter().flatten().any(|x| refill(&x.item))) {
            continue;
        }
        let at: usize = group(t, ss[0]);
        let spot: Option<(usize, usize)> = std::iter::once(at).chain((0..GROUPS).filter(|p| *p != at)).find_map(|p| at_pos[p].iter().rposition(|x| !needed(&x.item)).map(|i| (p, i)));
        if let Some((p, i)) = spot {
            at_pos[p][i] = g;
        }
    }
    for (at, mut goods) in at_pos.into_iter().enumerate() {
        let here: Vec<&(String, Vec<&Slot>)> = open.iter().copied().filter(|(_, ss)| group(t, ss[0]) == at).collect();
        let mut keys: Vec<String> = here.iter().map(|(k, _)| k.clone()).collect();
        for (item, shop) in &t.pin {
            let Some(i) = goods.iter().position(|g| &g.item == item) else {
                continue;
            };
            if let Some((k, _)) = here.iter().find(|(k, ss)| ss[0].shop == *shop && keys.contains(k)) {
                keys.retain(|x| x != k);
                given.insert(k.clone(), goods.remove(i));
            }
        }
        for (k, g) in keys.into_iter().zip(goods) {
            given.insert(k, g);
        }
    }
    let mut places: Vec<Place> = Vec::new();
    for s in &t.slots {
        if deals.contains(&s.name) {
            let cap: Option<i32> = t.shop(&s.shop).and_then(|x| x.cap);
            let p: i32 = price::draw(o, &mut rng, cap);
            let pool: String = match own_pool(&s.item) {
                Some(own) => own.to_string(),
                None if o.kinds != Kinds::default() && !t.flex.is_empty() => t.flex[rng.below(t.flex.len() as u64) as usize].clone(),
                None => rupee(t, &mut rng),
            };
            places.push(Place { loc: s.name.clone(), item: String::new(), actor: String::new(), price: p, deal: true, pool });
            continue;
        }
        let g: &Goods = given.get(&t.unit(s)).ok_or_else(|| E::Msg(format!("shops: {} got no goods", s.name)))?;
        places.push(Place { loc: s.name.clone(), item: g.item.clone(), actor: g.actor.clone(), price: g.price, deal: false, pool: String::new() });
    }
    Ok(Layout { places, cut })
}

pub fn home() -> Res<Layout> {
    let t: &Table = table()?;
    let places: Vec<Place> = t.slots.iter().map(|s| Place { loc: s.name.clone(), item: s.item.clone(), actor: s.actor.clone(), price: s.price, deal: false, pool: String::new() }).collect();
    Ok(Layout { places, cut: 0 })
}

pub fn of(o: &Opts, seed: &str, room: Room) -> Res<Option<Layout>> {
    of_with(o, seed, room, &[])
}

pub fn of_with(o: &Opts, seed: &str, room: Room, forced: &[String]) -> Res<Option<Layout>> {
    if !o.on() {
        return Ok(None);
    }
    make_with(o, seed, room, forced).map(Some)
}

pub fn fill_deals(l: &mut Layout, got: &BM<String, String>) -> Res<()> {
    for p in l.places.iter_mut().filter(|p| p.deal) {
        p.item = got.get(&p.loc).cloned().ok_or_else(|| E::Msg(format!("the shop deal {} was not filled", p.loc)))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shops::plan::Prices;

    fn opts(l: Level) -> Opts {
        Opts { level: l, prices: Prices::Weighted, min: 10, max: 300, kinds: crate::shops::plan::Kinds::default() }
    }

    fn count(l: &Layout, item: &str) -> usize {
        l.places.iter().filter(|p| !p.deal && p.item == item).count()
    }

    const CHU: &str = "Market Bombchu Shop";
    const REFILLS: [&str; 3] = ["Buy Bombchu (5)", "Buy Bombchu (10)", "Buy Bombchu (20)"];

    fn chu_refills(l: &Layout) -> Vec<&Place> {
        l.places.iter().filter(|p| !p.deal && REFILLS.contains(&p.item.as_str())).collect()
    }

    fn top(shop: &str, n: u8) -> usize {
        (n as usize).min(if shop == CHU { 7 } else { 8 })
    }

    #[test]
    fn shuffle_keeps_every_goods_unit_and_moves_them() {
        let t: &Table = table().unwrap();
        let a: Layout = make(&opts(Level::Shuffle), "s1", Room::any(64)).unwrap();
        assert_eq!(a, make(&opts(Level::Shuffle), "s1", Room::any(64)).unwrap());
        assert_ne!(a, make(&opts(Level::Shuffle), "s2", Room::any(64)).unwrap());
        assert_eq!(a.places.len(), 64);
        assert_eq!(a.deal_count(), 0);
        let mut moved: usize = 0;
        for p in &a.places {
            let s: &Slot = t.slot(&p.loc).unwrap();
            if p.actor != s.actor {
                moved += 1;
            }
        }
        assert!(moved > 30, "{moved}");
        for p in &a.places {
            let s: &Slot = t.slot(&p.loc).unwrap();
            let _ = s;
            assert!(t.slots.iter().any(|x| x.item == p.item && x.price == p.price), "{} keeps the price of {}", p.loc, p.item);
        }
        let differ: bool = (0..20).any(|n| {
            let l: Layout = make(&opts(Level::Shuffle), &format!("p{n}"), Room::any(64)).unwrap();
            (0..8).any(|i| l.get(&t.at("Market Potion Shop", i).unwrap().name).unwrap().item != l.get(&t.at("Kak Potion Shop", i).unwrap().name).unwrap().item)
        });
        assert!(differ, "the two Potion Shops stock their shelves apart");
    }

    #[test]
    fn right_side_goods_mix_across_positions_and_the_left_side_keeps_them() {
        let t: &Table = table().unwrap();
        for l in [Level::Shuffle, Level::Deals(1), Level::Deals(2), Level::Deals(3)] {
            let mut crossed: bool = false;
            for n in 0..20 {
                let lay: Layout = make(&opts(l), &format!("mix{n}"), Room::any(64)).unwrap();
                for p in lay.places.iter().filter(|p| !p.deal) {
                    let s: &Slot = t.slot(&p.loc).unwrap();
                    let from: Vec<&Slot> = t.slots.iter().filter(|x| x.item == p.item).collect();
                    if right_side(t, s) {
                        crossed |= from.iter().all(|x| x.slot != s.slot);
                    } else if l == Level::Shuffle {
                        assert!(from.iter().any(|x| x.slot == s.slot && !right_side(t, x)), "{l:?}: {} sells {} from another position", p.loc, p.item);
                    }
                }
            }
            assert!(crossed, "{l:?}: right side goods never left their shelf position");
        }
    }

    #[test]
    fn a_tunic_out_of_its_own_shop_keeps_its_price() {
        let t: &Table = table().unwrap();
        assert!(!moved_tunic(t, "Buy Goron Tunic", "GC Shop"));
        assert!(moved_tunic(t, "Buy Goron Tunic", "KF Shop"));
        assert!(moved_tunic(t, "Buy Zora Tunic", "GC Shop"));
        assert!(!moved_tunic(t, "Buy Deku Shield", "GC Shop"));
        let mut seen: usize = 0;
        for n in 0..40 {
            let l: Layout = make(&Opts { max: 500, ..opts(Level::Deals(2)) }, &format!("t{n}"), Room::any(64)).unwrap();
            for p in l.places.iter().filter(|p| !p.deal && TUNICS.contains(&p.item.as_str())) {
                let shop: &str = &t.slot(&p.loc).unwrap().shop;
                if moved_tunic(t, &p.item, shop) {
                    seen += 1;
                    assert_eq!(p.price, 600, "{}", p.loc);
                }
            }
        }
        assert!(seen > 10, "{seen}");
    }

    #[test]
    fn deals_take_the_first_slots_of_each_shop_at_most_7_in_the_bombchu_shop_and_keep_the_needed_goods() {
        let t: &Table = table().unwrap();
        for n in 1..=8u8 {
            for s in 0..6 {
                let l: Layout = make(&opts(Level::Deals(n)), &format!("d{n} {s}"), Room::any(64)).unwrap();
                assert_eq!(l.places.len(), 64);
                let want: usize = t.shops.iter().filter(|sh| sh.deals).map(|sh| top(&sh.shop, n)).sum();
                assert_eq!(l.deal_count(), want, "deals {n}");
                assert!(!chu_refills(&l).is_empty(), "deals {n} {s}: no open shelf sells a Bombchu refill");
                for sh in t.shops.iter() {
                    for (k, i) in sh.deal_order.iter().enumerate() {
                        let slot = t.at(&sh.shop, *i).unwrap();
                        let p: &Place = l.get(&slot.name).unwrap();
                        assert_eq!(p.deal, sh.deals && k < top(&sh.shop, n), "{} {i}", sh.shop);
                        if p.deal {
                            match own_pool(&slot.item) {
                                Some(own) => assert_eq!(p.pool, own, "{}", slot.name),
                                None => assert!(t.rupees.iter().any(|r| r.0 == p.pool), "{}", slot.name),
                            }
                            assert!((10..=300).contains(&p.price) && p.price % 5 == 0);
                        }
                    }
                }
                for k in t.keep.iter().filter(|k| n <= 4 || own_pool(k).is_some()) {
                    let pooled: bool = l.places.iter().any(|p| p.deal && own_pool(k) == Some(p.pool.as_str()));
                    assert!(count(&l, k) >= 1 || pooled, "{k} lost at deals {n}");
                }
                for (item, shop) in t.pin.iter().filter(|(i, _)| n <= 4 || own_pool(i).is_some()) {
                    let kept: bool = l.places.iter().any(|p| &p.item == item && t.slot(&p.loc).unwrap().shop == *shop);
                    let pooled: bool = l.places.iter().any(|p| p.deal && own_pool(item) == Some(p.pool.as_str()) && t.slot(&p.loc).unwrap().shop == *shop);
                    assert!(kept || pooled, "{item} left {shop}");
                }
            }
        }
        let r: Layout = make(&opts(Level::Random), "r", Room::any(64)).unwrap();
        assert!(r.deal_count() <= 64);
        let few: Layout = make(&opts(Level::Deals(4)), "few", Room::any(3)).unwrap();
        assert_eq!((few.deal_count(), few.cut), (3, 29));
        for sh in t.shops.iter().filter(|s| s.deals).take(3) {
            assert!(few.get(&t.at(&sh.shop, sh.deal_order[0]).unwrap().name).unwrap().deal, "{}", sh.shop);
        }
    }

    fn wallet(w: [u8; 4], affordable: bool) -> Opts {
        Opts { prices: Prices::Wallet(crate::wallet_prices::Weights { w, affordable }), ..opts(Level::Deals(4)) }
    }

    fn deal_prices(o: &Opts, n: usize, tag: &str) -> Vec<(String, i32)> {
        let t: &Table = table().unwrap();
        let mut out: Vec<(String, i32)> = Vec::new();
        for i in 0..n {
            let l: Layout = make(o, &format!("{tag}{i}"), Room::any(64)).unwrap();
            assert_eq!(l.deal_count(), 32);
            for p in l.deals() {
                out.push((t.slot(&p.loc).unwrap().shop.clone(), p.price));
            }
        }
        out
    }

    fn fingerprint(o: &Opts, seeds: &[&str]) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for s in seeds {
            let l: Layout = make(o, s, Room::any(64)).unwrap();
            for p in &l.places {
                let line: String = format!("{}|{}|{}|{}|{}|{};", p.loc, p.item, p.actor, p.price, p.deal, p.pool);
                for b in line.bytes() {
                    h ^= u64::from(b);
                    h = h.wrapping_mul(0x0100_0000_01b3);
                }
            }
        }
        h
    }

    #[test]
    fn wallet_deal_prices_are_steps_of_five_cover_every_tier_and_keep_the_kokiri_cap() {
        let o: Opts = wallet([25, 25, 25, 25], false);
        let all: Vec<(String, i32)> = deal_prices(&o, 50, "wallet ");
        let mut tiers: [usize; 4] = [0; 4];
        for (shop, p) in &all {
            assert!((0..=995).contains(p) && p % 5 == 0, "{shop} {p}");
            if shop == "KF Shop" {
                assert!(*p <= 200, "a Kokiri Shop deal costs {p}");
            }
            let k: usize = match *p {
                0 => 0,
                5..=200 => 1,
                205..=500 => 2,
                _ => 3,
            };
            tiers[k] += 1;
        }
        assert!(tiers.iter().all(|n| *n > 0), "{tiers:?}");
        assert!(all.iter().any(|(s, _)| s == "KF Shop"));
        for i in 0..5 {
            let seed: String = format!("again {i}");
            assert_eq!(make(&o, &seed, Room::any(64)).unwrap(), make(&o, &seed, Room::any(64)).unwrap());
        }
    }

    #[test]
    fn wallet_weights_on_no_wallet_only_make_every_deal_free() {
        let all: Vec<(String, i32)> = deal_prices(&wallet([100, 0, 0, 0], false), 20, "free ");
        let paid: Vec<&(String, i32)> = all.iter().filter(|(_, p)| *p != 0).collect();
        assert!(paid.is_empty(), "{} of {} deals cost rupees, first {:?}", paid.len(), all.len(), paid.first());
    }

    #[test]
    fn affordable_wallet_prices_are_the_lowest_price_of_each_wallet() {
        let all: Vec<(String, i32)> = deal_prices(&wallet([25, 25, 25, 25], true), 30, "cheap ");
        for (shop, p) in &all {
            assert!([0, 5, 205, 505].contains(p), "{shop} {p}");
        }
        let mut seen: Vec<i32> = all.iter().map(|(_, p)| *p).collect();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen, vec![0, 5, 205, 505]);
    }

    #[test]
    fn affordable_and_weighted_prices_give_the_base_branch_layouts() {
        let seeds: [&str; 3] = ["pin a", "pin b", "pin c"];
        let cases: [(Opts, u64); 5] = [
            (Opts { prices: Prices::Affordable, min: 10, max: 10, ..opts(Level::Deals(4)) }, 0x2cc1_b903_8b46_d35a),
            (Opts { prices: Prices::Affordable, min: 10, max: 10, ..opts(Level::Deals(2)) }, 0xd079_176a_4383_7e6f),
            (Opts { min: 0, max: 95, ..opts(Level::Deals(4)) }, 0xdf6c_4291_49c0_1704),
            (Opts { min: 10, max: 500, ..opts(Level::Deals(2)) }, 0x00e9_6aa5_208f_0f40),
            (Opts { min: 10, max: 995, kinds: crate::shops::plan::Kinds::ALL, ..opts(Level::Deals(4)) }, 0x45c4_fb73_3fd0_470c),
        ];
        for (o, want) in cases {
            assert_eq!(fingerprint(&o, &seeds), want, "{o:?}");
        }
    }

    #[test]
    fn shuffle_and_1_to_4_deals_give_the_base_branch_layouts() {
        let seeds: [&str; 3] = ["base a", "base b", "base c"];
        let cases: [(Level, u64); 5] = [
            (Level::Shuffle, 0xac12_a32a_fbc5_759b),
            (Level::Deals(1), 0x1339_8ee1_195f_11ba),
            (Level::Deals(2), 0x58cc_3dd3_3adb_3fb6),
            (Level::Deals(3), 0x6072_7e50_7640_836a),
            (Level::Deals(4), 0x7a58_b221_59c8_1786),
        ];
        let got: Vec<(Level, u64)> = cases.iter().map(|(l, _)| (*l, fingerprint(&opts(*l), &seeds))).collect();
        assert_eq!(got, cases.to_vec());
    }

    #[test]
    fn eight_deals_fill_every_place_but_one_bombchu_shop_shelf_that_sells_a_bombchu_refill_and_five_deals_take_slot_0_of_every_shop() {
        let t: &Table = table().unwrap();
        for s in 0..6 {
            let all: Layout = make(&opts(Level::Deals(8)), &format!("eight {s}"), Room::any(64)).unwrap();
            assert_eq!(all.places.len(), 64);
            assert_eq!(all.deal_count(), 63);
            let open: Vec<&Place> = all.places.iter().filter(|p| !p.deal).collect();
            assert_eq!(open.len(), 1, "{s}");
            assert_eq!(t.slot(&open[0].loc).unwrap().shop, CHU, "{s}: {}", open[0].loc);
            assert!(REFILLS.contains(&open[0].item.as_str()), "{s}: the open shelf sells {}", open[0].item);
            let goods: Vec<&Place> = all.deals().filter(|p| !p.item.is_empty() || !p.actor.is_empty()).collect();
            assert!(goods.is_empty(), "{s}: {:?}", goods.first());
            let seven: Layout = make(&opts(Level::Deals(7)), &format!("seven {s}"), Room::any(64)).unwrap();
            assert_eq!(seven.deals().filter(|p| t.slot(&p.loc).unwrap().shop == CHU).count(), 7, "{s}");
            assert!(!chu_refills(&seven).is_empty(), "{s}: 7 deals leave no Bombchu refill on an open shelf");
            let five: Layout = make(&opts(Level::Deals(5)), &format!("five {s}"), Room::any(64)).unwrap();
            for sh in t.shops.iter() {
                let slot: &Slot = t.at(&sh.shop, 0).unwrap();
                assert!(five.get(&slot.name).unwrap().deal, "{s}: {} slot 0", sh.shop);
            }
        }
    }

    #[test]
    fn random_rolls_0_to_8_deals_per_shop_1_to_8_in_the_kokiri_shop_0_to_7_in_the_bombchu_shop_and_keeps_a_bombchu_refill() {
        let t: &Table = table().unwrap();
        let mut most: usize = 0;
        for i in 0..200 {
            let l: Layout = make(&opts(Level::Random), &format!("roll {i}"), Room::any(64)).unwrap();
            assert!(!chu_refills(&l).is_empty(), "{i}: no open shelf sells a Bombchu refill");
            for sh in t.shops.iter() {
                let n: usize = l.deals().filter(|p| t.slot(&p.loc).unwrap().shop == sh.shop).count();
                assert!(n <= 8, "{i}: {} has {n}", sh.shop);
                if sh.shop == CHU {
                    assert!(n <= 7, "{i}: the Bombchu Shop has {n}");
                }
                if sh.shop == "KF Shop" {
                    assert!(n >= 1, "{i}: the Kokiri Shop has no deal");
                }
                most = most.max(n);
            }
        }
        assert!(most > 4, "no shop rolled more than 4 deals in 200 seeds, most {most}");
    }
}
