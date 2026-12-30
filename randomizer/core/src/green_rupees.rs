use std::collections::BTreeMap as BM;

use crate::bombchu_bag::Bag;
use crate::error::{Error as E, Res};
use crate::item_pool::Mode as IM;
use crate::logic_items::ItemId;
use crate::rng::Rng;
use crate::settings::Settings;
use crate::slice::data::Data;
use crate::slice::generate::allowed;
use crate::slice::place_rules::junk;
use crate::slice::support::Plan;
use crate::world::{LocId, Placement, World};

pub const FROM: &str = "Rupee (1)";
pub const TO: &str = "Rupees (5)";
const CHUS: &str = "Bombchus (5)";
const SUPPLIES: [(&str, u64); 8] = [
    (TO, 20),
    ("Deku Stick (1)", 15),
    ("Deku Nuts (5)", 15),
    ("Deku Seeds (30)", 12),
    ("Arrows (5)", 8),
    ("Arrows (10)", 5),
    ("Bombs (5)", 15),
    (CHUS, 10),
];
const RUPEES: [(&str, u64); 2] = [(FROM, 1), (TO, 1)];

pub(crate) fn low(no_ammo: bool) -> &'static [(&'static str, u64)] {
    if no_ammo { &RUPEES } else { &SUPPLIES }
}

fn note(n: usize) -> String {
    format!("{n} single green rupees in the item pool are Blue Rupees; one green rupee is left.")
}

fn supply_note(n: usize) -> String {
    format!("{n} green and Blue Rupees in the item pool are rolled again as Deku Sticks, Deku Nuts, ammo or Blue Rupees, leaving at most one green rupee.")
}

pub fn pool(d: &Data, s: &Settings, w: &World, p: &Plan, free: &[LocId], base: &mut Placement, seed: &str) -> Res<Option<String>> {
    let (Some(green), Some(blue)) = (w.item(FROM), w.item(TO)) else {
        return Err(E::Msg(format!("{FROM} or {TO} is not in the logic item list")));
    };
    let mut at: Vec<LocId> = free.iter().copied().filter(|l| base.get(*l) == Some(green)).collect();
    at.sort_unstable();
    if !at.is_empty() {
        let keep: usize = Rng::from_text(&format!("{seed} green rupee")).below(at.len() as u64) as usize;
        at.remove(keep);
    }
    if p.difficulty.no_ammo {
        for l in &at {
            base.put(*l, blue);
        }
        return Ok((!at.is_empty()).then(|| note(at.len())));
    }
    at.extend(free.iter().copied().filter(|l| base.get(*l) == Some(blue)));
    at.sort_unstable();
    let mut rng: Rng = Rng::from_text(&format!("{seed} supplies"));
    rng.shuffle(&mut at);
    let floor: usize = if p.silver { free.iter().filter(|l| crate::slice::silver::is_spot(&w.locs[**l].name)).count() } else { 0 };
    let shut: usize = free.iter().filter(|l| p.excluded.contains(&w.locs[**l].name)).count();
    let plain: usize = free.iter().filter_map(|l| base.get(*l)).filter(|i| junk(d, &w.items.names[*i])).count();
    let mut chus: usize = match p.item_pool {
        IM::Scarce | IM::Minimal if p.chus => 0,
        IM::Plentiful | IM::Ludicrous => {
            let open: Vec<&str> = free.iter().map(|l| w.locs[*l].name.as_str()).filter(|n| !p.excluded.iter().any(|e| e == n)).collect();
            plain.saturating_sub(shut + floor + crate::frost::reserve(d, s, &open))
        }
        _ => plain.saturating_sub(shut),
    };
    for (n, l) in at.iter().enumerate() {
        base.put(*l, blue);
        if n < floor {
            continue;
        }
        let fits = |name: &str, i: ItemId| (name != CHUS || chus > 0) && allowed(d, w, p, i, *l) && !crate::progression_places::refuses(d, p, &w.locs[*l].name, name);
        let kinds: Vec<(ItemId, u64)> = SUPPLIES.iter().filter_map(|(name, wt)| w.item(name).filter(|i| fits(name, *i)).map(|i| (i, *wt))).collect();
        let total: u64 = kinds.iter().map(|k| k.1).sum();
        if total == 0 {
            continue;
        }
        let mut r: u64 = rng.below(total);
        for (i, wt) in kinds {
            if r < wt {
                base.put(*l, i);
                chus -= usize::from(w.items.names[i] == CHUS);
                break;
            }
            r -= wt;
        }
    }
    Ok((!at.is_empty()).then(|| supply_note(at.len())))
}

fn swaps(d: &Data, item: &str) -> bool {
    item == FROM || SUPPLIES.iter().any(|s| s.0 == item) || d.item(item).and_then(|i| i.actor.as_deref()).is_some_and(|a| crate::progressive::bags_of(a, Bag::One).is_some())
}

pub(crate) fn names(d: &Data) -> impl Iterator<Item = &str> {
    d.items.iter().map(|i| i.name.as_str()).filter(|n| swaps(d, n))
}

pub fn settle(d: &Data, left: &mut BM<String, isize>) {
    let mut over: isize = 0;
    for n in names(d) {
        if let Some(v) = left.get_mut(n).filter(|v| **v < 0) {
            over -= *v;
            *v = 0;
        }
    }
    for n in [FROM, TO].into_iter().chain(names(d)) {
        if let Some(v) = left.get_mut(n).filter(|v| **v > 0) {
            let m: isize = over.min(*v);
            *v -= m;
            over -= m;
        }
    }
}

pub fn fit_actors(d: &Data, item: &str, want: usize, acts: &mut Vec<String>) {
    if swaps(d, item) {
        crate::slice::chest_targets::adjust(d, item, want as isize - acts.len() as isize, acts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Value;
    use crate::slice::generate::{generate_data, GenOpts, Generated};

    fn many(more: &[(&str, Value)]) -> Settings {
        let mut s: Settings = Settings::default();
        for k in ["shuffle_freestanding_items", "shuffle_grass", "shuffle_pots"] {
            s.set(k, Value::s("all")).unwrap();
        }
        for (k, v) in more {
            s.set(k, v.clone()).unwrap();
        }
        s.finish().unwrap()
    }

    fn roll(d: &Data, s: &Settings, seed: &str) -> Generated {
        let g: Generated = generate_data(d, s, seed, &GenOpts::default()).unwrap();
        crate::slice::chest_targets::actors_for(d, &g.seed_file).unwrap();
        g
    }

    fn placed(g: &Generated, item: &str) -> usize {
        g.seed_file.placements.values().filter(|i| *i == item).count()
    }

    fn vanilla(d: &Data, g: &Generated, item: &str) -> usize {
        g.seed_file.placements.keys().filter(|l| d.vanilla_of(l) == Some(item)).count()
    }

    #[test]
    fn feat_the_junk_pool_holds_more_of_every_supply_than_the_game() {
        let d: Data = Data::load().unwrap();
        let g: Generated = roll(&d, &many(&[]), "green rupees");
        let slots: usize = vanilla(&d, &g, FROM) + vanilla(&d, &g, TO);
        assert!(slots > 100, "{slots}");
        assert!(placed(&g, FROM) <= 1);
        assert!(placed(&g, TO) * 5 < slots * 2, "{} Blue Rupees for {slots} rupee spots", placed(&g, TO));
        for (item, _) in SUPPLIES.iter().filter(|s| s.0 != TO) {
            let (now, was): (usize, usize) = (placed(&g, item), vanilla(&d, &g, item));
            println!("{item}: {now} placed, {was} in the game");
            assert!(now > was, "{item}: {now} placed, {was} in the game");
        }
        assert!(g.report.contains("are rolled again as Deku Sticks"), "{}", g.report);
    }

    #[test]
    fn feat_no_ammo_drops_adds_no_ammo_to_the_junk_pool() {
        let d: Data = Data::load().unwrap();
        let g: Generated = roll(&d, &many(&[(crate::difficulty::NO_AMMO, Value::Bool(true))]), "green rupees");
        assert_eq!(placed(&g, FROM), 1);
        for (item, _) in SUPPLIES.iter().filter(|s| s.0 != TO && !s.0.starts_with("Deku Nuts") && !s.0.starts_with("Deku Stick")) {
            assert!(placed(&g, item) <= vanilla(&d, &g, item), "{item}");
        }
        assert!(g.report.contains("single green rupees in the item pool are Blue Rupees"), "{}", g.report);
    }

    #[test]
    fn feat_every_silver_rupee_spot_finds_a_rupee_beside_the_supplies() {
        let d: Data = Data::load().unwrap();
        let g: Generated = roll(&d, &many(&[(crate::slice::silver::SETTING, Value::Bool(true)), ("shuffle_chests", Value::s("all")), ("navi_return", Value::s("dungeons"))]), "green rupees");
        let at: Vec<&String> = g.seed_file.placements.iter().filter(|(l, _)| crate::slice::silver::is_spot(l)).map(|(_, i)| i).collect();
        assert!(!at.is_empty());
        assert!(at.iter().all(|i| crate::slice::silver::junk(i).is_some()), "{at:?}");
    }

    #[test]
    fn feat_added_bombchus_leave_enough_junk_for_the_excluded_checks() {
        let d: Data = Data::load().unwrap();
        let s: Settings = many(&[]);
        let names: Vec<String> = roll(&d, &s, "green rupees").seed_file.placements.keys().filter(|l| l.starts_with("KF ") || l.starts_with("LW ") || l.starts_with("Hyrule Field ")).cloned().collect();
        let list: Vec<&str> = names.iter().map(|l| l.as_str()).collect();
        let g: Generated = roll(&d, &many(&[("disabled_locations", Value::set(&list))]), "green rupees");
        assert!(names.iter().all(|l| junk(&d, &g.seed_file.placements[l])));
        assert!(placed(&g, CHUS) > vanilla(&d, &g, CHUS));
    }

    #[test]
    fn feat_excluded_checks_hold_rupees_with_no_ammo_drops() {
        let d: Data = Data::load().unwrap();
        let v: [(&str, Value); 1] = [(crate::difficulty::NO_AMMO, Value::Bool(true))];
        let names: Vec<String> = roll(&d, &many(&v), "green rupees").seed_file.placements.keys().filter(|l| l.starts_with("KF ")).cloned().collect();
        let list: Vec<&str> = names.iter().map(|l| l.as_str()).collect();
        let g: Generated = roll(&d, &many(&[v[0].clone(), ("disabled_locations", Value::set(&list))]), "green rupees");
        let other: Vec<&String> = names.iter().filter(|l| ![FROM, TO].contains(&g.seed_file.placements[*l].as_str())).collect();
        assert!(!names.is_empty() && other.is_empty(), "{other:?}");
    }

    #[test]
    fn feat_added_supplies_settle_against_the_missing_rupees() {
        let d: Data = Data::load().unwrap();
        let of = |v: &[(&str, isize)]| v.iter().map(|(k, n)| (k.to_string(), *n)).collect::<BM<String, isize>>();
        let mut left: BM<String, isize> = of(&[(FROM, 6), (TO, 3), ("Bombs (5)", -4), (CHUS, -2), ("Deku Nuts (5)", -1), ("Piece of Heart", 1)]);
        settle(&d, &mut left);
        assert_eq!(left, of(&[(FROM, 0), (TO, 2), ("Bombs (5)", 0), (CHUS, 0), ("Deku Nuts (5)", 0), ("Piece of Heart", 1)]));
    }
}
