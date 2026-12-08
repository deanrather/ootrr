//! With Zora's Fountain open, Ruto's Letter becomes an empty Bottle in the item pool.
//!
//! King Zora has already moved, so the letter opens nothing; like the N64 randomizer, its copy in
//! the shuffled locations is an empty Bottle instead. Locations that are not shuffled keep what
//! the game files hold.
//!
//! The build pairs each placed item with the game actors its vanilla copies came from
//! (crate::slice::chest_targets), which count the letter, so [`fit_actors`] gives the extra Bottle
//! the canonical empty bottle actor, and [`settle`] pairs the missing letter with the extra Bottle
//! for the trap stand-ins (crate::frost).

use crate::error::{Error as E, Res};
use crate::slice::data::Data;
use crate::world::{LocId, Placement, World};

pub const LETTER: &str = "Rutos Letter";
pub const BOTTLE: &str = "Bottle";

/// Turns every shuffled Ruto's Letter into a Bottle (the Zora's Fountain note says so). Returns
/// how many changed.
pub fn pool(w: &World, free: &[LocId], base: &mut Placement) -> Res<usize> {
    let (Some(letter), Some(bottle)) = (w.item(LETTER), w.item(BOTTLE)) else {
        return Err(E::Msg(format!("{LETTER} or {BOTTLE} is not in the logic item list")));
    };
    let mut n: usize = 0;
    for l in free {
        if base.get(*l) == Some(letter) {
            base.put(*l, bottle);
            n += 1;
        }
    }
    Ok(n)
}

/// Copies missing from the pool per item: the Bottles placed beyond the vanilla pool are the
/// letters [`pool`] swapped, so they settle each other.
pub fn settle(left: &mut std::collections::BTreeMap<String, isize>) {
    let letter: isize = left.get(LETTER).copied().unwrap_or(0);
    let bottle: isize = left.get(BOTTLE).copied().unwrap_or(0);
    let m: isize = letter.min(-bottle);
    if m > 0 {
        left.insert(LETTER.to_string(), letter - m);
        left.insert(BOTTLE.to_string(), bottle + m);
    }
}

/// Pads the Bottle actors up to the placed copies with the canonical empty bottle.
pub fn fit_actors(d: &Data, item: &str, want: usize, acts: &mut Vec<String>) {
    if item == BOTTLE
        && let Some(a) = d.item(BOTTLE).and_then(|i| i.actor.clone())
    {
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
    fn an_open_fountain_swaps_the_letter_for_a_bottle_and_the_seed_still_balances() {
        let d: Data = Data::load().unwrap();
        let mut s: Settings = Settings::default();
        s.set(crate::open_world::ZORA, Value::s("open")).unwrap();
        let g: Generated = generate_data(&d, &s, "ruto bottle", &GenOpts::default()).unwrap();
        assert!(!g.seed_file.placements.values().any(|i| i == LETTER), "the letter is still placed");
        let vanilla: usize = g.seed_file.placements.keys().filter(|l| d.vanilla_of(l) == Some(BOTTLE)).count();
        let placed: usize = g.seed_file.placements.values().filter(|i| *i == BOTTLE).count();
        assert_eq!(placed, vanilla + 1);
        crate::slice::chest_targets::actors_for(&d, &g.seed_file).unwrap();
        // Closed: the letter stays.
        let shut: Generated = generate_data(&d, &Settings::default(), "ruto bottle", &GenOpts::default()).unwrap();
        assert!(shut.seed_file.placements.values().any(|i| i == LETTER));
    }
}
