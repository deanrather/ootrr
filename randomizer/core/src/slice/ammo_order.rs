use std::cmp::Reverse;

use crate::bombchu_bag::{Bag, ITEM};
use crate::item_pool::junk_fill::{fallback, tier_of, TO};
use crate::logic_items::ItemId;
use crate::progression_places::need::sphere_of;
use crate::progressive::bags_of;
use crate::rng::Rng;
use crate::search::{explore, Search};
use crate::slice::data::Data;
use crate::slice::support::Plan;
use crate::world::{LocId, Placement, World};

const LOCKED: usize = 0;
const LATER: usize = 1;
const EARLY: usize = 2;
const METER: &str = "Magic Meter";

pub(crate) struct Gate {
    ammo: Vec<ItemId>,
    rank: Vec<usize>,
}

impl Gate {
    pub(crate) fn early(&self, i: ItemId, l: LocId) -> bool {
        self.rank[l] == EARLY && self.ammo.contains(&i)
    }
}

fn ammo(d: &Data, w: &World, bag: Bag) -> Vec<(ItemId, &'static [&'static str])> {
    (0..w.items.len())
        .filter(|i| !w.items.adv[*i] || w.users[*i].is_empty())
        .filter_map(|i| Some((i, bags_of(d.item(&w.items.names[i])?.actor.as_deref()?, bag)?)))
        .collect()
}

pub(crate) fn gates(d: &Data, w: &World, bag: Bag, got: &Placement) -> Vec<Gate> {
    let all: Vec<(ItemId, &[&str])> = ammo(d, w, bag);
    let sph: Vec<usize> = sphere_of(w, got, &w.real);
    let mut out: Vec<Gate> = Vec::new();
    for (b, name) in w.items.names.iter().enumerate() {
        let Some(x) = d.item(name) else {
            continue;
        };
        let gives = |bags: &[&str]| x.actor.iter().chain(&x.tiers).any(|a| bags.contains(&a.as_str())) || (name == ITEM && bags == Bag::One.bags());
        let ammo: Vec<ItemId> = all.iter().filter(|(_, bags)| gives(bags)).map(|(i, _)| *i).collect();
        if ammo.is_empty() {
            continue;
        }
        out.extend(gate(w, got, &sph, b, ammo));
    }
    out
}

fn gate(w: &World, got: &Placement, sph: &[usize], key: ItemId, ammo: Vec<ItemId>) -> Option<Gate> {
    if w.start.iter().any(|(i, n)| *i == key && *n > 0) {
        return None;
    }
    let at: Vec<LocId> = w.real.iter().copied().filter(|l| got.get(*l) == Some(key)).collect();
    let first: usize = at.iter().map(|l| sph[*l]).min()?;
    let mut without: Placement = got.clone();
    for l in at {
        without.item[l] = None;
    }
    let s: Search = explore(w, &without, &[]);
    let mut rank: Vec<usize> = vec![LOCKED; w.locs.len()];
    for l in w.real.iter().copied().filter(|l| s.loc_access(*l)) {
        rank[l] = if sph[l] != usize::MAX && sph[l] > first { LATER } else { EARLY };
    }
    Some(Gate { ammo, rank })
}

pub(crate) fn magic(w: &World, got: &Placement, jars: Vec<ItemId>) -> Option<Gate> {
    gate(w, got, &sphere_of(w, got, &w.real), w.item(METER)?, jars)
}

pub(super) fn settle(d: &Data, w: &World, p: &Plan, got: &mut Placement, open: &[LocId], ok: &dyn Fn(ItemId, LocId) -> bool, rng: &mut Rng) {
    let gs: Vec<Gate> = gates(d, w, p.bag, got);
    let rank = |i: ItemId, l: LocId| gs.iter().filter(|g| g.ammo.contains(&i)).map(|g| g.rank[l]).max().unwrap_or(LOCKED);
    let mut moved: bool = true;
    while moved {
        moved = false;
        let mut from: Vec<LocId> = open.iter().copied().filter(|l| got.get(*l).is_some_and(|i| rank(i, *l) != LOCKED)).collect();
        rng.shuffle(&mut from);
        from.sort_by_key(|l| Reverse(got.get(*l).map(|i| rank(i, *l))));
        for a in from {
            let Some(it) = got.get(a) else {
                continue;
            };
            let now: usize = rank(it, a);
            let fits = |j: ItemId, b: LocId| !w.items.adv[j] && d.family(&w.items.names[j]).is_none() && rank(j, a) == LOCKED && ok(it, b) && ok(j, a);
            let mut to: Vec<LocId> = open.iter().copied().filter(|b| rank(it, *b) < now && got.get(*b).is_some_and(|j| fits(j, *b))).collect();
            rng.shuffle(&mut to);
            let tier = |i: Option<ItemId>| i.and_then(|i| tier_of(&w.items.names[i]));
            if let Some(b) = to.into_iter().min_by_key(|b| (rank(it, *b), tier(got.get(*b)) != tier(Some(it)))) {
                got.item.swap(a, b);
                moved = true;
            }
        }
    }
    for a in open.iter().copied() {
        let Some(i) = got.get(a).filter(|i| rank(*i, a) == EARLY) else {
            continue;
        };
        let name: &str = &w.items.names[i];
        let same: &str = tier_of(name).map_or(TO, |t| fallback(t, name));
        if let Some(j) = [same, TO].into_iter().filter_map(|n| w.item(n)).find(|j| ok(*j, a)) {
            got.put(a, j);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Settings, Value};
    use crate::slice::generate::{allowed, generate_data, GenOpts, Generated};
    use crate::slice::support::plan;

    const FAMILIES: [(&str, &[&str]); 4] = [
        ("Bow", &["Arrows (5)", "Arrows (10)", "Arrows (30)"]),
        ("Bomb Bag", &["Bomb (1)", "Bombs (5)", "Bombs (10)", "Bombs (20)"]),
        ("Slingshot", &["Deku Seeds (30)", "Deku Seeds (5)"]),
        ("Bombchu Bag", &["Bombchus (5)", "Bombchus (10)", "Bombchus (20)", "Bombchus"]),
    ];

    fn with(v: &[(&str, Value)]) -> Settings {
        let mut s: Settings = Settings::default();
        for (k, x) in v {
            s.set(k, x.clone()).unwrap();
        }
        s.finish().unwrap()
    }

    fn all(k: &'static str) -> (&'static str, Value) {
        (k, Value::s("all"))
    }

    fn many() -> Vec<(&'static str, Value)> {
        vec![all("shuffle_rocks"), all("shuffle_pots"), all("shuffle_freestanding_items"), all("shuffle_skulltulas")]
    }

    fn roll(d: &Data, s: &Settings, seed: &str, plando: &[String]) -> Generated {
        let plando: Vec<crate::slice::plando::Entry> = plando.iter().map(|e| crate::slice::plando::parse(e).unwrap()).collect();
        generate_data(d, s, seed, &GenOpts { plando, ..GenOpts::default() }).unwrap()
    }

    fn reached_without(w: &World, got: &Placement, bag: &str) -> Vec<bool> {
        let b: ItemId = w.item(bag).unwrap();
        let mut without: Placement = got.clone();
        without.item.iter_mut().filter(|i| **i == Some(b)).for_each(|i| *i = None);
        let mut w: World = w.clone();
        w.start.retain(|x| x.0 != b);
        let s: Search = explore(&w, &without, &[]);
        (0..w.locs.len()).map(|l| s.loc_access(l)).collect()
    }

    fn ammo_for(bag: &str, chus_on_bomb: bool) -> Vec<&'static str> {
        let mut out: Vec<&'static str> = FAMILIES.iter().find(|f| f.0 == bag).unwrap().1.to_vec();
        if chus_on_bomb && bag == "Bomb Bag" {
            out.extend_from_slice(FAMILIES[3].1);
        }
        out
    }

    fn early(d: &Data, g: &Generated, bag: &str, chus_on_bomb: bool) -> Vec<String> {
        let (w, got): (World, Placement) = crate::slice::starts::rebuild(d, &g.seed_file).unwrap();
        let near: Vec<bool> = reached_without(&w, &got, bag);
        let ammo: Vec<&str> = ammo_for(bag, chus_on_bomb);
        g.seed_file.placements.iter().filter(|(l, i)| ammo.contains(&i.as_str()) && near[w.loc(l).unwrap()]).map(|(l, _)| l.clone()).collect()
    }

    fn missed(d: &Data, s: &Settings, g: &Generated, bag: &str) -> Vec<String> {
        let (w, got): (World, Placement) = crate::slice::starts::rebuild(d, &g.seed_file).unwrap();
        let p: Plan = plan(s).unwrap();
        let near: Vec<bool> = reached_without(&w, &got, bag);
        let junk = |i: &str| d.item(i).is_some_and(|x| !x.adv && x.tiers.is_empty()) && !FAMILIES.iter().any(|f| f.1.contains(&i));
        let late: Vec<(LocId, ItemId)> = g
            .seed_file
            .placements
            .iter()
            .filter(|(l, i)| junk(i) && !near[w.loc(l).unwrap()])
            .map(|(l, i)| (w.loc(l).unwrap(), w.item(i).unwrap()))
            .collect();
        early(d, g, bag, !p.bag.on())
            .into_iter()
            .filter(|n| {
                let a: LocId = w.loc(n).unwrap();
                let it: ItemId = got.get(a).unwrap();
                late.iter().any(|(b, j)| allowed(d, &w, &p, it, *b) && allowed(d, &w, &p, *j, a))
            })
            .collect()
    }

    fn sweep(name: &str, v: &[(&str, Value)], bags: &[&str]) {
        let d: Data = Data::load().unwrap();
        let s: Settings = with(v);
        let chus_on_bomb: bool = !plan(&s).unwrap().bag.on();
        let mut bad: Vec<String> = Vec::new();
        for n in 0..4 {
            let g: Generated = roll(&d, &s, &format!("ammo {n}"), &[]);
            for bag in bags {
                let m: Vec<String> = missed(&d, &s, &g, bag);
                println!("{name}, seed ammo {n}, {bag}: {} ammo checks in reach without it, {} of them could move", early(&d, &g, bag, chus_on_bomb).len(), m.len());
                bad.extend(m);
            }
        }
        assert!(bad.is_empty(), "{name}: {} ammo checks in reach before their bag, such as {}", bad.len(), bad[0]);
    }

    #[test]
    fn bug_bag_gated_ammo_moves_after_its_bag() {
        sweep("default", &[], &["Bow", "Bomb Bag", "Slingshot"]);
    }

    #[test]
    fn bug_bag_gated_ammo_moves_after_its_bag_with_many_checks() {
        sweep("many checks", &many(), &["Bow", "Bomb Bag", "Slingshot"]);
    }

    #[test]
    fn bug_bombchus_move_after_the_bombchu_bag() {
        let mut v: Vec<(&str, Value)> = many();
        v.push((crate::bombchu_bag::SETTING, Value::s("one")));
        sweep("bombchu bag", &v, &["Bow", "Bomb Bag", "Slingshot", "Bombchu Bag"]);
    }

    #[test]
    fn bug_excluded_checks_hold_no_ammo_before_its_bag() {
        let d: Data = Data::load().unwrap();
        let names: Vec<String> = roll(&d, &with(&many()), "ammo 0", &[]).seed_file.placements.keys().filter(|l| l.starts_with("KF ")).cloned().collect();
        let list: Vec<&str> = names.iter().map(|l| l.as_str()).collect();
        let mut v: Vec<(&str, Value)> = many();
        v.push(("disabled_locations", Value::set(&list)));
        let s: Settings = with(&v);
        for n in 0..4 {
            let g: Generated = roll(&d, &s, &format!("ammo {n}"), &[]);
            assert!(names.iter().all(|l| crate::slice::place_rules::junk(&d, &g.seed_file.placements[l])));
            for bag in ["Bow", "Bomb Bag", "Slingshot"] {
                let left: Vec<String> = missed(&d, &s, &g, bag);
                assert!(left.is_empty(), "{bag}: {left:?}");
            }
        }
    }

    #[test]
    fn bug_no_ammo_is_left_in_reach_before_its_bag() {
        let d: Data = Data::load().unwrap();
        let mut chus: Vec<(&str, Value)> = many();
        chus.push((crate::bombchu_bag::SETTING, Value::s("one")));
        for v in [Vec::new(), many(), chus, vec![(crate::item_pool::SETTING, Value::s("scarce"))]] {
            let s: Settings = with(&v);
            let p: Plan = plan(&s).unwrap();
            for n in 0..6 {
                let g: Generated = roll(&d, &s, &format!("ammo {n}"), &[]);
                crate::slice::chest_targets::actors_for(&d, &g.seed_file).unwrap();
                let (w, got): (World, Placement) = crate::slice::starts::rebuild(&d, &g.seed_file).unwrap();
                let sph: Vec<usize> = sphere_of(&w, &got, &w.real);
                let blue: ItemId = w.item("Rupees (5)").unwrap();
                for bag in ["Bow", "Bomb Bag", "Slingshot", "Bombchu Bag"] {
                    let b: ItemId = w.item(bag).unwrap();
                    let Some(first) = w.real.iter().filter(|l| got.get(**l) == Some(b)).map(|l| sph[*l]).min() else {
                        continue;
                    };
                    let left: Vec<String> = early(&d, &g, bag, !p.bag.on())
                        .into_iter()
                        .filter(|l| w.loc(l).is_some_and(|l| sph[l] <= first && allowed(&d, &w, &p, blue, l)))
                        .collect();
                    assert!(left.is_empty(), "seed ammo {n}, {bag}: {left:?}");
                }
            }
        }
    }

    #[test]
    fn feat_plando_ammo_stays_where_it_was_put() {
        let d: Data = Data::load().unwrap();
        let s: Settings = with(&many());
        let g: Generated = roll(&d, &s, "ammo plando", &[]);
        let (w, _): (World, Placement) = crate::slice::starts::rebuild(&d, &g.seed_file).unwrap();
        let p: Plan = plan(&s).unwrap();
        let start: Search = explore(&w, &Placement::new(w.locs.len()), &[]);
        let arrows: ItemId = w.item("Arrows (10)").unwrap();
        let at: &String = g.seed_file.placements.keys().find(|l| l.contains("Rock") && w.loc(l).is_some_and(|x| start.loc_access(x) && allowed(&d, &w, &p, arrows, x))).unwrap();
        for n in 0..4 {
            let g: Generated = roll(&d, &s, &format!("ammo plando {n}"), &[format!("{at}=Arrows (10)")]);
            assert_eq!(g.seed_file.placements[at], "Arrows (10)", "{at}");
        }
    }

    #[test]
    fn feat_a_starting_bow_leaves_arrows_where_they_fell() {
        let d: Data = Data::load().unwrap();
        let mut v: Vec<(&str, Value)> = many();
        v.push(("starting_items", Value::set(&["bow"])));
        let s: Settings = with(&v);
        let n: usize = (0..4).map(|n| missed(&d, &s, &roll(&d, &s, &format!("ammo {n}"), &[]), "Bow").len()).sum();
        println!("starting with the Bow: {n} arrow checks in reach that could have moved");
        assert!(n > 0);
    }

    #[test]
    fn feat_a_seed_text_gives_the_same_ammo_checks_every_time() {
        let d: Data = Data::load().unwrap();
        let s: Settings = with(&many());
        let [a, b]: [Generated; 2] = [0, 1].map(|_| roll(&d, &s, "ammo same", &[]));
        assert_eq!(a.seed_file.placements, b.seed_file.placements);
    }
}
