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

/// Copies missing from the pool per item (vanilla pool count less placed count): the Blue Rupees
/// placed beyond the vanilla pool are the green rupees [`pool`] turned blue, so they settle each
/// other.
pub fn settle(left: &mut std::collections::BTreeMap<String, isize>) {
    let green: isize = left.get(FROM).copied().unwrap_or(0);
    let blue: isize = left.get(TO).copied().unwrap_or(0);
    let m: isize = green.min(-blue);
    if m > 0 {
        left.insert(FROM.to_string(), green - m);
        left.insert(TO.to_string(), blue + m);
    }
}

/// Pads the Blue Rupee actors up to the placed copies with the canonical blue rupee, and cuts the
/// green rupee actors down to the placed copies.
pub fn fit_actors(d: &Data, item: &str, want: usize, acts: &mut Vec<String>) {
    if item == TO
        && let Some(a) = d.item(TO).and_then(|i| i.actor.clone())
    {
        while acts.len() < want {
            acts.push(a.clone());
        }
    }
    if item == FROM && acts.len() > want {
        acts.truncate(want);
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
}
