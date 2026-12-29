//! Single green rupees in the item pool become Blue Rupees, all but one.
//!
//! After the pool is built (crate::slice::generate::pooled), every shuffled location whose pool
//! item is a Rupee (1) hands that copy over as a Rupees (5) instead, except one location the seed
//! picks, which keeps its single green rupee. Locations that are not shuffled keep their vanilla
//! green rupee: they hand out what the game files hold.
//!
//! The build pairs each placed item with the game actors its vanilla copies came from
//! (crate::slice::chest_targets), and those still count green rupees, so [`fit_actors`] gives the
//! extra Blue Rupees the canonical blue actor and drops the green actors no copy needs, the way the
//! start item pool does for its junk.

use crate::error::{Error as E, Res};
use crate::rng::Rng;
use crate::slice::data::Data;
use crate::world::{LocId, Placement, World};

pub const FROM: &str = "Rupee (1)";
pub const TO: &str = "Rupees (5)";
pub const HEART: &str = "Recovery Heart";
const HEART_SHARE: usize = 4;

fn hearts_note(n: usize) -> String {
    format!("No Heart Drops is on, so green rupees in the item pool are Recovery Hearts instead: {n}.")
}

pub fn note(n: usize) -> String {
    format!("{n} single green rupees in the item pool are Blue Rupees; one green rupee is left.")
}

/// Turns every shuffled Rupee (1) but one into Rupees (5). Returns the note when any changed.
pub fn pool(w: &World, free: &[LocId], base: &mut Placement, seed: &str) -> Res<Option<String>> {
    let (Some(green), Some(blue)) = (w.item(FROM), w.item(TO)) else {
        return Err(E::Msg(format!("{FROM} or {TO} is not in the logic item list")));
    };
    let mut at: Vec<LocId> = free.iter().copied().filter(|l| base.get(*l) == Some(green)).collect();
    if at.len() < 2 {
        return Ok(None);
    }
    at.sort_unstable();
    let keep: usize = Rng::from_text(&format!("{seed} green rupee")).below(at.len() as u64) as usize;
    let gone: LocId = at.remove(keep);
    debug_assert!(base.get(gone) == Some(green));
    for l in &at {
        base.put(*l, blue);
    }
    Ok(Some(note(at.len())))
}

pub fn extra_hearts(w: &World, free: &[LocId], base: &mut Placement, seed: &str) -> Res<Option<String>> {
    let (Some(green), Some(heart)) = (w.item(FROM), w.item(HEART)) else {
        return Err(E::Msg(format!("{FROM} or {HEART} is not in the logic item list")));
    };
    let mut at: Vec<LocId> = free.iter().copied().filter(|l| base.get(*l) == Some(green)).collect();
    let n: usize = at.len().div_ceil(HEART_SHARE);
    if n == 0 {
        return Ok(None);
    }
    at.sort_unstable();
    let mut r: Rng = Rng::from_text(&format!("{seed} no heart drops extra hearts"));
    for _ in 0..n {
        let l: LocId = at.swap_remove(r.below(at.len() as u64) as usize);
        base.put(l, heart);
    }
    Ok(Some(hearts_note(n)))
}

/// Copies missing from the pool per item (vanilla pool count less placed count): the Blue Rupees
/// placed beyond the vanilla pool are the green rupees [`pool`] turned blue, so they settle each
/// other.
pub fn settle(left: &mut std::collections::BTreeMap<String, isize>) {
    settle_with(left, TO);
}

pub fn settle_extra_hearts(left: &mut std::collections::BTreeMap<String, isize>) {
    settle_with(left, HEART);
}

fn settle_with(left: &mut std::collections::BTreeMap<String, isize>, to: &str) {
    let green: isize = left.get(FROM).copied().unwrap_or(0);
    let over: isize = left.get(to).copied().unwrap_or(0);
    let m: isize = green.min(-over);
    if m > 0 {
        left.insert(FROM.to_string(), green - m);
        left.insert(to.to_string(), over + m);
    }
}

/// Pads the Blue Rupee actors up to the placed copies with the canonical blue rupee, and cuts the
/// green rupee actors down to the placed copies.
pub fn fit_actors(d: &Data, item: &str, want: usize, acts: &mut Vec<String>) {
    if item == TO {
        pad(d, item, want, acts);
    }
    if item == FROM && acts.len() > want {
        acts.truncate(want);
    }
}

pub fn fit_extra_hearts(d: &Data, item: &str, want: usize, acts: &mut Vec<String>) {
    if item == HEART {
        pad(d, item, want, acts);
    }
}

fn pad(d: &Data, item: &str, want: usize, acts: &mut Vec<String>) {
    if let Some(a) = d.item(item).and_then(|i| i.actor.clone()) {
        while acts.len() < want {
            acts.push(a.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Settings, Value};
    use crate::slice::generate::{generate_data, GenOpts, Generated};

    #[test]
    fn all_shuffled_green_rupees_but_one_turn_blue_and_the_seed_still_balances() {
        let d: Data = Data::load().unwrap();
        let mut s: Settings = Settings::default();
        for (k, v) in [("shuffle_freestanding_items", "all"), ("shuffle_grass", "all"), ("shuffle_pots", "all")] {
            if s.set(k, Value::s(v)).is_err() {
                eprintln!("no {k} setting with {v}");
            }
        }
        let g: Generated = generate_data(&d, &s, "green rupees", &GenOpts::default()).unwrap();
        let shuffled_green: usize = g.seed_file.placements.iter().filter(|(l, _)| d.vanilla_of(l) == Some(FROM)).count();
        let placed_green: usize = g.seed_file.placements.values().filter(|i| *i == FROM).count();
        if shuffled_green >= 2 {
            assert_eq!(placed_green, 1, "{shuffled_green} shuffled green rupee spots");
            assert!(g.report.contains("single green rupees in the item pool are Blue Rupees"), "{}", g.report);
        }
        // The build pairs every placed copy with a game actor; it errors on a count mismatch.
        crate::slice::chest_targets::actors_for(&d, &g.seed_file).unwrap();
    }

    const WIDE: [(&str, &str); 3] = [("shuffle_freestanding_items", "all"), ("shuffle_grass", "all"), ("shuffle_pots", "all")];

    fn made(d: &Data, sets: &[(&str, &str)], no_hearts: Option<bool>, traps: bool, seed: &str) -> Generated {
        let mut s: Settings = Settings::default();
        for (k, v) in sets {
            s.set(k, Value::s(v)).unwrap();
        }
        if let Some(b) = no_hearts {
            s.set(crate::difficulty::NO_HEARTS, Value::Bool(b)).unwrap();
        }
        if traps {
            s.set(crate::frost::SETTING, Value::Bool(true)).unwrap();
            s.set(crate::frost::COUNT, Value::Int(crate::frost::MAX)).unwrap();
        }
        generate_data(d, &s, seed, &GenOpts { extras: true, ..GenOpts::default() }).unwrap()
    }

    fn placed(g: &Generated, item: &str) -> usize {
        g.seed_file.placements.values().filter(|i| *i == item).count()
    }

    fn builds(d: &Data, g: &Generated) {
        let f: crate::settings::seed::SeedFile = crate::frost::prepare(&g.seed_file).unwrap().0;
        crate::slice::chest_targets::actors_for(d, &f).unwrap();
    }

    #[test]
    fn feat_a_seed_without_no_heart_drops_gets_no_extra_hearts() {
        let d: Data = Data::load().unwrap();
        for sets in [&[][..], &WIDE[..]] {
            let a: Generated = made(&d, sets, None, false, "hearts off");
            let b: Generated = made(&d, sets, Some(false), false, "hearts off");
            assert_eq!(a.seed_file.to_text(), b.seed_file.to_text());
            assert_eq!(a.report, b.report);
            assert_eq!(a.spoiler, b.spoiler);
            assert!(!a.report.contains("are Recovery Hearts instead"));
            let own: usize = a.seed_file.placements.keys().filter(|l| d.pool_item(l) == Some(HEART)).count();
            assert_eq!(placed(&a, HEART), own);
        }
    }

    #[test]
    fn feat_no_heart_drops_turns_a_quarter_of_green_rupees_into_hearts_in_a_default_seed() {
        let d: Data = Data::load().unwrap();
        for n in 0..4 {
            let seed: String = format!("hearts default {n}");
            let off: Generated = made(&d, &[], None, false, &seed);
            let on: Generated = made(&d, &[], Some(true), false, &seed);
            let extra: usize = placed(&on, HEART) - placed(&off, HEART);
            let blue_diff: usize = placed(&off, TO) - placed(&on, TO);
            let green_pool: usize = placed(&off, FROM) + blue_diff + (extra - blue_diff);
            assert!(extra >= 1, "{extra}");
            assert!(placed(&on, FROM) <= 1);
            assert_eq!(placed(&on, HEART) + placed(&on, FROM) + placed(&on, TO), placed(&off, HEART) + placed(&off, FROM) + placed(&off, TO));
            assert!(extra <= green_pool, "{extra} > {green_pool}");
            assert!(on.report.contains(&hearts_note(extra)), "{}", on.report);
            builds(&d, &on);
        }
    }

    #[test]
    fn feat_no_heart_drops_turns_a_quarter_of_green_rupees_into_hearts_in_a_wide_seed() {
        let d: Data = Data::load().unwrap();
        for n in 0..2 {
            let seed: String = format!("hearts wide {n}");
            let off: Generated = made(&d, &WIDE, None, false, &seed);
            let on: Generated = made(&d, &WIDE, Some(true), false, &seed);
            let off_turned_blue: usize = off
                .report
                .lines()
                .find_map(|l| l.strip_suffix(" single green rupees in the item pool are Blue Rupees; one green rupee is left."))
                .and_then(|s| s.trim().parse::<usize>().ok())
                .unwrap();
            let green_pool: usize = off_turned_blue + 1;
            let own: usize = on.seed_file.placements.keys().filter(|l| d.pool_item(l) == Some(HEART)).count();
            assert_eq!(placed(&on, HEART), own + green_pool.div_ceil(HEART_SHARE));
            assert_eq!(placed(&on, FROM), 1);
            builds(&d, &on);
        }
    }

    #[test]
    fn feat_a_seed_with_extra_hearts_is_the_same_every_time() {
        let d: Data = Data::load().unwrap();
        for sets in [&[][..], &WIDE[..]] {
            let a: Generated = made(&d, sets, Some(true), true, "hearts twice");
            let b: Generated = made(&d, sets, Some(true), true, "hearts twice");
            assert_eq!(a.seed_file.to_text(), b.seed_file.to_text());
            assert_eq!(a.spoiler, b.spoiler);
        }
    }

    #[test]
    fn feat_extra_hearts_build_with_ice_traps_shops_and_every_breakable() {
        let d: Data = Data::load().unwrap();
        let all: [(&str, &str); 6] = [WIDE[0], WIDE[1], WIDE[2], ("shuffle_crates", "all"), ("shuffle_rocks", "all"), ("shuffle_skulltulas", "all")];
        for sets in [&[][..], &WIDE[..1], &WIDE[1..2], &WIDE[2..], &[("shuffle_shops", "deals_4")][..], &all[..]] {
            for n in 0..2 {
                let g: Generated = made(&d, sets, Some(true), true, &format!("hearts traps {n}"));
                assert_eq!(placed(&g, crate::frost::TRAP), crate::frost::MAX as usize, "{sets:?}");
                builds(&d, &g);
            }
        }
    }
}
