use crate::error::{Error as E, Res};
use crate::logic_items::ItemId;
use crate::progression_places::need::sphere_of;
use crate::search::{explore, Search};
use crate::shops::ammo::Kind;
use crate::shops::data::{is_loc, table, Table};
use crate::shops::layout::{Layout, Place};
use crate::shops::logic::needs;
use crate::world::{LocId, Placement, World};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reach {
    pub kind: Kind,
    pub shelf: Option<LocId>,
    pub at: usize,
    pub need: usize,
}

impl Reach {
    pub fn late(&self) -> bool {
        self.need != usize::MAX && self.at > self.need
    }
}

pub struct Rules<'a> {
    pub movable: &'a dyn Fn(LocId) -> bool,
    pub fits: &'a dyn Fn(ItemId, LocId) -> bool,
    pub good: &'a dyn Fn(&Placement) -> bool,
}

fn need_of(w: &World, got: &Placement, sph: &[usize], k: Kind, drops: bool) -> usize {
    let mut without: Placement = got.clone();
    for i in without.item.iter_mut() {
        let gone: bool = i.is_some_and(|x| {
            let name: &str = &w.items.names[x];
            Kind::of(name) == Some(k) || (drops && k.drop() == Some(name))
        });
        if gone {
            *i = None;
        }
    }
    let s: Search = explore(w, &without, &[]);
    w.real.iter().copied().filter(|l| !s.loc_access(*l)).map(|l| sph[l]).min().unwrap_or(usize::MAX)
}

pub fn reach(w: &World, got: &Placement, kinds: &[Kind], drops: bool) -> Vec<Reach> {
    let sph: Vec<usize> = sphere_of(w, got, &w.real);
    let sells = |l: LocId, k: Kind| is_loc(&w.locs[l].name) && got.get(l).is_some_and(|i| Kind::of(&w.items.names[i]) == Some(k));
    kinds
        .iter()
        .map(|k| {
            let shelf: Option<LocId> = w.real.iter().copied().filter(|l| sells(*l, *k)).min_by_key(|l| sph[*l]);
            Reach { kind: *k, shelf, at: shelf.map_or(usize::MAX, |l| sph[l]), need: need_of(w, got, &sph, *k, drops) }
        })
        .collect()
}

fn late(w: &World, got: &Placement, kinds: &[Kind], drops: bool) -> Vec<Reach> {
    reach(w, got, kinds, drops).into_iter().filter(Reach::late).collect()
}

fn trade(l: &mut Layout, a: usize, b: usize) {
    l.places.swap(a, b);
    let name: String = std::mem::take(&mut l.places[a].loc);
    l.places[a].loc = std::mem::replace(&mut l.places[b].loc, name);
}

fn can_trade(w: &World, t: &Table, a: (&Place, LocId), b: (&Place, LocId), got: &Placement, r: &Rules) -> bool {
    if needs(t, &w.settings, a.0) != needs(t, &w.settings, b.0) {
        return false;
    }
    if !b.0.deal {
        return Kind::of(&b.0.item).is_none() && !t.pin.iter().any(|(i, _)| i == &b.0.item);
    }
    let cap: Option<i32> = t.slot(&a.0.loc).and_then(|s| t.shop(&s.shop)).and_then(|s| s.cap);
    let price: bool = cap.is_none_or(|c| b.0.price <= c);
    price && (r.movable)(b.1) && got.get(b.1).is_some_and(|i| !w.items.adv[i] && (r.fits)(i, a.1))
}

pub fn settle(w: &World, l: &mut Layout, got: &mut Placement, kinds: &[Kind], r: &Rules) -> Res<Vec<(LocId, LocId)>> {
    let t: &Table = table()?;
    let mut out: Vec<(LocId, LocId)> = Vec::new();
    let mut left: Vec<Reach> = late(w, got, kinds, true);
    for k in kinds {
        let Some((x, a)) = left.iter().find(|x| x.kind == *k).and_then(|x| Some((*x, x.shelf?))) else {
            continue;
        };
        let sph: Vec<usize> = sphere_of(w, got, &w.real);
        let Some(ai) = l.places.iter().position(|p| p.loc == w.locs[a].name) else {
            continue;
        };
        let mut to: Vec<(usize, usize, LocId)> = Vec::new();
        for (i, p) in l.places.iter().enumerate() {
            if let Some(b) = w.loc(&p.loc).filter(|b| sph[*b] <= x.need && can_trade(w, t, (&l.places[ai], a), (p, *b), got, r)) {
                to.push((sph[b], i, b));
            }
        }
        to.sort_unstable();
        for (_, bi, b) in to {
            let mut next: Placement = got.clone();
            next.item.swap(a, b);
            let now: Vec<Reach> = late(w, &next, kinds, true);
            if now.iter().all(|n| n.kind != *k && left.iter().any(|o| o.kind == n.kind)) && (r.good)(&next) {
                trade(l, ai, bi);
                *got = next;
                left = now;
                out.push((a, b));
                break;
            }
        }
    }
    let bad: Vec<String> = late(w, got, kinds, false).iter().map(|x| format!("{:?}", x.kind)).collect();
    if !bad.is_empty() {
        return Err(E::Msg(format!("shops: no shelf sells {} before the logic needs it", bad.join(", "))));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::seed::SeedFile;
    use crate::settings::{Settings, Value};
    use crate::shops::ammo::kinds;
    use crate::shops::layout::home;
    use crate::shops::logic::{data_with, world};
    use crate::slice::data::Data;
    use crate::slice::fill::vanilla_place;
    use crate::slice::generate::{generate_data, GenOpts};
    use crate::slice::starts::rebuild;

    const LEVELS: [&str; 5] = ["off", "shuffle", "deals_4", "deals_8", "random"];

    fn check(s: &Settings, seed: &str, chus: bool) {
        let d: Data = Data::load().unwrap();
        let t: &Table = table().unwrap();
        let text: String = generate_data(&d, s, seed, &GenOpts::default()).unwrap_or_else(|e| panic!("{seed}: {e}")).seed_file.to_text();
        let back: SeedFile = SeedFile::parse(&text).unwrap();
        let (w, got): (World, Placement) = rebuild(&d, &back).unwrap();
        assert!(explore(&w, &got, &[]).won(), "{seed}");
        let l: Layout = crate::shops::seed::layout(&back).unwrap().unwrap_or(home().unwrap());
        for x in reach(&w, &got, &kinds(chus), false) {
            let shelf: &str = &w.locs[x.shelf.unwrap_or_else(|| panic!("{seed}: no shelf sells {:?}", x.kind))].name;
            assert!(x.at != usize::MAX, "{seed}: {shelf} is out of reach");
            assert!(!x.late(), "{seed}: {shelf} opens in sphere {} but {:?} are needed in sphere {}", x.at, x.kind, x.need);
            let p: &Place = l.get(shelf).unwrap();
            assert!(!p.deal && t.slots.iter().any(|s| s.item == p.item && s.price == p.price), "{seed}: {p:?}");
        }
    }

    fn every_mix(k: usize) {
        let (level, gates, chus): (&str, bool, bool) = (LEVELS[k / 4], k % 4 >= 2, k % 2 == 1);
        let mut s: Settings = Settings::default();
        s.set(crate::shops::plan::SETTING, Value::s(level)).unwrap();
        s.set("shuffle_chests", Value::s("all")).unwrap();
        s.set(crate::difficulty::GATES, Value::Bool(gates)).unwrap();
        s.set(crate::slice::bombchus::SETTING, Value::Bool(chus)).unwrap();
        for n in 0..2 {
            check(&s, &format!("ammo reach {level} {gates} {chus} {n}"), chus);
        }
    }

    parts!(
        every_mix,
        feat_off_reaches_ammo_in_time = 0,
        feat_off_with_bombchus_reaches_ammo_in_time = 1,
        feat_off_with_gates_reaches_ammo_in_time = 2,
        feat_off_with_gates_and_bombchus_reaches_ammo_in_time = 3,
        feat_shuffle_reaches_ammo_in_time = 4,
        feat_shuffle_with_bombchus_reaches_ammo_in_time = 5,
        feat_shuffle_with_gates_reaches_ammo_in_time = 6,
        feat_shuffle_with_gates_and_bombchus_reaches_ammo_in_time = 7,
        feat_deals_4_reaches_ammo_in_time = 8,
        feat_deals_4_with_bombchus_reaches_ammo_in_time = 9,
        feat_deals_4_with_gates_reaches_ammo_in_time = 10,
        feat_deals_4_with_gates_and_bombchus_reaches_ammo_in_time = 11,
        feat_deals_8_reaches_ammo_in_time = 12,
        feat_deals_8_with_bombchus_reaches_ammo_in_time = 13,
        feat_deals_8_with_gates_reaches_ammo_in_time = 14,
        feat_deals_8_with_gates_and_bombchus_reaches_ammo_in_time = 15,
        feat_random_reaches_ammo_in_time = 16,
        feat_random_with_bombchus_reaches_ammo_in_time = 17,
        feat_random_with_gates_reaches_ammo_in_time = 18,
        feat_random_with_gates_and_bombchus_reaches_ammo_in_time = 19,
    );

    #[test]
    fn feat_the_child_wallet_and_an_adult_start_reach_ammo_in_time() {
        for (k, v) in [(crate::child_wallet::SETTING, Value::Bool(true)), (crate::start_age::SETTING, Value::s("adult"))] {
            let mut s: Settings = Settings::default();
            s.set(crate::shops::plan::SETTING, Value::s("deals_8")).unwrap();
            s.set("shuffle_chests", Value::s("all")).unwrap();
            s.set(k, v).unwrap();
            check(&s, &format!("ammo reach {k}"), false);
        }
    }

    fn short_pool(k: usize) {
        let mode: &str = ["scarce", "minimal"][k / 2];
        let mut s: Settings = Settings::default();
        for (id, v) in [(crate::shops::plan::SETTING, "random"), ("shuffle_chests", "all"), ("open_forest", "closed"), (crate::item_pool::SETTING, mode)] {
            s.set(id, Value::s(v)).unwrap();
        }
        for id in [crate::child_wallet::SETTING, crate::difficulty::GATES] {
            s.set(id, Value::Bool(true)).unwrap();
        }
        let seeds: [&str; 2] = [["BEANTEST1", "short pool 1"], ["short pool 2", "short pool 3"]][k % 2];
        for seed in seeds {
            check(&s, seed, false);
        }
    }

    parts!(
        short_pool,
        bug_scarce_with_random_shops_leaves_the_closed_forest_0 = 0,
        bug_scarce_with_random_shops_leaves_the_closed_forest_1 = 1,
        bug_minimal_with_random_shops_leaves_the_closed_forest_0 = 2,
        bug_minimal_with_random_shops_leaves_the_closed_forest_1 = 3,
    );

    fn late_sticks(deals: bool) {
        let d: Data = Data::load().unwrap();
        let mut l: Layout = home().unwrap();
        let heart: Place = l.get("KF Shop Left Side Top Left").unwrap().clone();
        for p in l.places.iter_mut() {
            if Kind::of(&p.item) == Some(Kind::Sticks) && !p.loc.starts_with("Kak Bazaar") {
                *p = Place { loc: p.loc.clone(), ..heart.clone() };
            }
            if deals && Kind::of(&p.item).is_none() && p.item != "Buy Deku Shield" {
                *p = Place { loc: p.loc.clone(), item: String::new(), actor: String::new(), price: 10, deal: true, pool: "Rupees (5)".to_string() };
            }
        }
        let sd: Data = data_with(&d, &l).unwrap();
        let w: World = world(&sd, &[], &l).unwrap();
        let mut got: Placement = vanilla_place(&w, &sd).unwrap();
        let won = |g: &Placement| explore(&w, g, &[]).won();
        assert!(won(&got));
        let sticks = |g: &Placement| reach(&w, g, &[Kind::Sticks], true)[0];
        let old: Reach = sticks(&got);
        assert!(old.late(), "{old:?}");
        let r: Rules = Rules { movable: &|_| true, fits: &|_, _| true, good: &won };
        let moved: Vec<(LocId, LocId)> = settle(&w, &mut l, &mut got, &kinds(false), &r).unwrap();
        assert_eq!(moved.len(), 1);
        let (a, b): (&str, &str) = (&w.locs[moved[0].0].name, &w.locs[moved[0].1].name);
        assert!(a.starts_with("Kak Bazaar"), "{a}");
        assert_eq!(l.get(b).map(|p| (p.item.as_str(), p.price, p.deal)), Some(("Buy Deku Stick (1)", 10, false)));
        assert_eq!(l.get(a).map(|p| p.deal), Some(deals));
        assert!(!sticks(&got).late() && won(&got));
    }

    #[test]
    fn feat_a_late_shelf_trades_places_with_an_earlier_shop_good() {
        late_sticks(false);
    }

    #[test]
    fn feat_a_late_shelf_trades_places_with_an_earlier_junk_deal() {
        late_sticks(true);
    }
}
