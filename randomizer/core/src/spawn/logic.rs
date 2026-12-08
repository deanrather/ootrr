//! The logic side of a rolled start: the two spawn exits of the world lead to the rolled
//! regions, and a roll is only taken when the logic can count on it.
//!
//! The logic gives each age one way into the world, `Child Spawn` and `Adult Spawn`. Both are
//! Navi's trip home (crate::qol::navi_return), which the player can take at any time, and the
//! starting age's is also where a new save begins. Three rules pick a spot:
//!
//! - With every item of the seed in hand, the goal and every location stay in reach.
//! - The starting age, with nothing but the starting items, can walk out of its spot: a child
//!   to Kokiri Forest or Kakariko Village, so the first items are never out of reach of a fresh
//!   save; an adult to the Temple of Time, where he turns back into a child.
//! - The other age, with nothing but the starting items and the trip through time, can walk
//!   from the spot to the Temple of Time. He first appears in the temple, so taking Navi's
//!   trip can never strand him away from the pedestal.

use crate::entr::logic::{keeps, reach, Have};
use crate::error::{Error as E, Res};
use crate::logic_items::ItemId;
use crate::rng::Rng;
use crate::rules::Age;
use crate::search::Search;
use crate::spawn::pool::SPOTS;
use crate::spawn::Roll;
use crate::world::{ExitId, Placement, RegionId, World};

pub const CHILD: &str = "Child Spawn";
pub const ADULT: &str = "Adult Spawn";
pub const HUBS: [&str; 2] = ["Kokiri Forest", "Kakariko Village"];
pub const TEMPLE: &str = "Temple of Time";
pub const TIME: &str = "Time Travel";

#[derive(Debug, Clone)]
pub struct Wires {
    pub child: ExitId,
    pub adult: ExitId,
    pub at: Vec<RegionId>,
    pub hubs: Vec<RegionId>,
    pub temple: RegionId,
    pub time: ItemId,
}

fn region(w: &World, name: &str) -> Res<RegionId> {
    w.region(name).ok_or_else(|| E::Msg(format!("start location: the logic has no region {name}")))
}

/// The one exit that leaves the spawn region `from`.
fn exit(w: &World, from: &str) -> Res<ExitId> {
    let r: RegionId = region(w, from)?;
    match w.regions[r].exits.as_slice() {
        [e] => Ok(*e),
        v => Err(E::Msg(format!("start location: {from} has {} exits in the logic, expected one", v.len()))),
    }
}

pub fn wires(w: &World) -> Res<Wires> {
    let at: Vec<RegionId> = SPOTS.iter().map(|s| region(w, s.region)).collect::<Res<Vec<RegionId>>>()?;
    let hubs: Vec<RegionId> = HUBS.iter().map(|h| region(w, h)).collect::<Res<Vec<RegionId>>>()?;
    let time: ItemId = w.item(TIME).ok_or_else(|| E::Msg(format!("start location: the logic has no item {TIME}")))?;
    Ok(Wires { child: exit(w, CHILD)?, adult: exit(w, ADULT)?, at, hubs, temple: region(w, TEMPLE)?, time })
}

pub fn wire(w: &mut World, x: &Wires, r: &Roll) {
    w.exits[x.child].to = x.at[r.child];
    w.exits[x.adult].to = x.at[r.adult];
}

pub fn apply(w: &mut World, r: &Roll) -> Res<()> {
    r.check()?;
    let x: Wires = wires(w)?;
    wire(w, &x, r);
    Ok(())
}

/// A fresh child, holding the starting items and whatever `fixed` hands out on the way, can
/// walk to one of the hubs.
pub fn child_fits(w: &World, x: &Wires, fixed: &Placement) -> bool {
    let mut s: Search = Search::new(w);
    s.settle(fixed, true);
    x.hubs.iter().any(|h| s.region_reached(*h, Some(Age::Child)))
}

/// An adult who has only just travelled through time can walk to the Temple of Time.
pub fn adult_fits(w: &World, x: &Wires, fixed: &Placement) -> bool {
    returns(w, x, fixed, Age::Adult, true)
}

/// `age`, holding the starting items and whatever `fixed` hands out, plus the trip through
/// time when `travelled`, can walk to the Temple of Time.
fn returns(w: &World, x: &Wires, fixed: &Placement, age: Age, travelled: bool) -> bool {
    let mut s: Search = Search::new(w);
    if travelled {
        s.add(x.time, 1);
    }
    s.settle(fixed, true);
    s.region_reached(x.temple, Some(age))
}

/// The rule for one age's spot: `adult` names the age, `first` whether it is the starting age.
pub fn fits(w: &World, x: &Wires, fixed: &Placement, adult: bool, first: bool) -> bool {
    match (adult, first) {
        (false, true) => child_fits(w, x, fixed),
        (true, true) => returns(w, x, fixed, Age::Adult, false),
        (false, false) => returns(w, x, fixed, Age::Child, true),
        (true, false) => adult_fits(w, x, fixed),
    }
}

fn order(r: &mut Rng, adult: bool) -> Vec<usize> {
    let mut v: Vec<usize> = (0..SPOTS.len()).filter(|i| SPOTS[*i].leg(adult).is_some()).collect();
    r.shuffle(&mut v);
    v
}

/// Rolls both spots on `w` and leaves `w` wired to them. `fixed` is what the unshuffled
/// locations hold. `full`, when given, is the seed's whole pool: the roll must then keep the
/// goal and every location it reached before. `adult_start` says which age a new save begins
/// as; that age's spot is rolled first, so the other age is judged with it in place.
pub fn pick(w: &mut World, seed: &str, fixed: &Placement, full: Option<&Have>, adult_start: bool) -> Res<Roll> {
    let x: Wires = wires(w)?;
    let home: (RegionId, RegionId) = (w.exits[x.child].to, w.exits[x.adult].to);
    let base: Option<Vec<bool>> = match full {
        Some(h) => {
            let (won, got): (bool, Vec<bool>) = reach(w, h);
            if !won {
                return Err(E::Format("the logic cannot reach the goal with the shuffled items even before the start location moves"));
            }
            Some(got)
        }
        None => None,
    };
    let whole = |w: &World| -> bool {
        match (full, &base) {
            (Some(h), Some(b)) => {
                let (won, got): (bool, Vec<bool>) = reach(w, h);
                won && keeps(b, &got)
            }
            _ => true,
        }
    };
    let mut r: Rng = Rng::from_text(&format!("{seed}/spawns"));
    let mut got: [Option<usize>; 2] = [None, None];
    for adult in [adult_start, !adult_start] {
        let e: ExitId = if adult { x.adult } else { x.child };
        let first: bool = adult == adult_start;
        for i in order(&mut r, adult) {
            w.exits[e].to = x.at[i];
            if fits(w, &x, fixed, adult, first) && whole(w) {
                got[usize::from(adult)] = Some(i);
                break;
            }
        }
        if got[usize::from(adult)].is_none() {
            w.exits[x.child].to = home.0;
            w.exits[x.adult].to = home.1;
            return Err(E::Format(match (adult, first) {
                (false, true) => "no start location lets a new save reach Kokiri Forest or Kakariko Village under these settings",
                (true, true) => "no start location lets a new adult save reach the Temple of Time under these settings",
                (false, false) => "no child return point can reach the Temple of Time under these settings",
                (true, false) => "no adult return point can reach the Temple of Time under these settings",
            }));
        }
    }
    let [Some(child), Some(adult)] = got else {
        return Err(E::Format("start location: a roll left an age without a spot"));
    };
    Ok(Roll { child, adult })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::slice::data::Data;
    use crate::slice::fill::vanilla_place;
    use crate::slice::logic::world_with;
    use crate::spawn::pool::find;

    fn open(d: &Data) -> World {
        world_with(d, &[("open_forest", "open")]).unwrap()
    }

    fn roll(child: &str, adult: &str) -> Roll {
        Roll { child: find(child).unwrap(), adult: find(adult).unwrap() }
    }

    #[test]
    fn the_world_starts_at_links_house_and_the_temple_and_a_roll_moves_both() {
        let d: Data = Data::load().unwrap();
        let mut w: World = open(&d);
        let x: Wires = wires(&w).unwrap();
        assert_eq!(w.exits[x.child].name, "Child Spawn -> KF Links House");
        assert_eq!(w.exits[x.adult].name, "Adult Spawn -> Temple of Time");
        apply(&mut w, &roll("Zoras Domain", "Kakariko Village")).unwrap();
        assert_eq!(w.regions[w.exits[x.child].to].name, "Zoras Domain");
        assert_eq!(w.regions[w.exits[x.adult].to].name, "Kakariko Village");
        assert!(apply(&mut w, &roll("Gerudo Fortress", "Kakariko Village")).is_err());
        assert!(apply(&mut w, &roll("Kokiri Forest", "Hyrule Castle")).is_err());
    }

    #[test]
    fn a_child_must_reach_a_hub_and_an_adult_the_temple_with_nothing_in_hand() {
        let d: Data = Data::load().unwrap();
        let mut w: World = open(&d);
        let x: Wires = wires(&w).unwrap();
        let none: Placement = Placement::new(w.locs.len());
        let mut child = |id: &str| {
            w.exits[x.child].to = x.at[find(id).unwrap()];
            child_fits(&w, &x, &none)
        };
        for id in ["Kokiri Forest", "Hyrule Field", "Kakariko Village", "Zoras Domain", "Lake Hylia", "Graveyard", "Temple of Time"] {
            assert!(child(id), "{id}");
        }
        // The far side of the desert: the way back needs a trick or items.
        assert!(!child("Desert Colossus"));
        let mut w: World = open(&d);
        let mut adult = |id: &str| {
            w.exits[x.adult].to = x.at[find(id).unwrap()];
            adult_fits(&w, &x, &none)
        };
        for id in ["Temple of Time", "Kakariko Village", "Kokiri Forest", "Goron City", "Zoras Domain", "Market", "Lake Hylia"] {
            assert!(adult(id), "{id}");
        }
        assert!(!adult("Desert Colossus"));
    }

    #[test]
    fn without_the_trip_through_time_no_adult_spot_counts() {
        let d: Data = Data::load().unwrap();
        let w: World = open(&d);
        let x: Wires = wires(&w).unwrap();
        let mut s: Search = Search::new(&w);
        s.settle(&Placement::new(w.locs.len()), true);
        assert!(!s.region_reached(x.temple, Some(Age::Adult)));
    }

    #[test]
    fn picks_are_stable_per_seed_differ_between_seeds_and_keep_the_seed_whole() {
        let d: Data = Data::load().unwrap();
        let p: crate::slice::support::Plan = crate::slice::support::plan(&crate::settings::Settings::default()).unwrap();
        let w0: World = open(&d);
        let pk: crate::slice::pick::Pick = crate::slice::pick::pick(&d, &w0, &p);
        let h: Have = crate::entr::logic::have(&w0, &vanilla_place(&w0, &d).unwrap(), &pk.free);
        let (_, base): (bool, Vec<bool>) = reach(&w0, &h);
        let mut seen: std::collections::BTreeSet<(usize, usize)> = std::collections::BTreeSet::new();
        for n in 0..12 {
            let mut w: World = open(&d);
            let r: Roll = pick(&mut w, &format!("spot {n}"), &h.fixed, Some(&h), false).unwrap();
            let mut again: World = open(&d);
            assert_eq!(pick(&mut again, &format!("spot {n}"), &h.fixed, Some(&h), false).unwrap(), r);
            let x: Wires = wires(&w).unwrap();
            assert_eq!((w.exits[x.child].to, w.exits[x.adult].to), (x.at[r.child], x.at[r.adult]));
            assert!(child_fits(&w, &x, &h.fixed) && adult_fits(&w, &x, &h.fixed), "{n}");
            let (won, got): (bool, Vec<bool>) = reach(&w, &h);
            assert!(won && keeps(&base, &got), "{n}");
            seen.insert((r.child, r.adult));
        }
        assert!(seen.len() >= 6, "{seen:?}");
    }

    fn adult_open(d: &Data) -> World {
        world_with(d, &[("open_forest", "open"), ("starting_age", "adult"), ("open_door_of_time", "open")]).unwrap()
    }

    #[test]
    fn an_adult_start_walks_his_own_spot_to_the_temple_and_the_child_needs_the_trip_through_time() {
        let d: Data = Data::load().unwrap();
        let mut w: World = adult_open(&d);
        let x: Wires = wires(&w).unwrap();
        let none: Placement = Placement::new(w.locs.len());
        for (id, want) in [("Kakariko Village", true), ("Temple of Time", true), ("Market", true), ("Desert Colossus", false)] {
            w.exits[x.adult].to = x.at[find(id).unwrap()];
            assert_eq!(fits(&w, &x, &none, true, true), want, "{id}");
        }
        w.exits[x.adult].to = x.at[find("Temple of Time").unwrap()];
        for id in ["Kokiri Forest", "Kakariko Village", "Hyrule Field"] {
            w.exits[x.child].to = x.at[find(id).unwrap()];
            assert!(fits(&w, &x, &none, false, false), "{id}");
        }
        // Without the trip through time an adult start never sees the child.
        let mut s: Search = Search::new(&w);
        s.settle(&none, true);
        assert!(!s.region_reached(x.temple, Some(Age::Child)));
    }

    #[test]
    fn adult_start_picks_are_stable_keep_the_seed_whole_and_vary() {
        let d: Data = Data::load().unwrap();
        let mut s: crate::settings::Settings = crate::settings::Settings::default();
        s.set("starting_age", crate::settings::Value::s("adult")).unwrap();
        s.set("open_forest", crate::settings::Value::s("open")).unwrap();
        let p: crate::slice::support::Plan = crate::slice::support::plan(&s).unwrap();
        let w0: World = adult_open(&d);
        let pk: crate::slice::pick::Pick = crate::slice::pick::pick(&d, &w0, &p);
        let h: Have = crate::entr::logic::have(&w0, &vanilla_place(&w0, &d).unwrap(), &pk.free);
        let (_, base): (bool, Vec<bool>) = reach(&w0, &h);
        let mut seen: std::collections::BTreeSet<(usize, usize)> = std::collections::BTreeSet::new();
        for n in 0..12 {
            let mut w: World = adult_open(&d);
            let r: Roll = pick(&mut w, &format!("grown {n}"), &h.fixed, Some(&h), true).unwrap();
            let mut again: World = adult_open(&d);
            assert_eq!(pick(&mut again, &format!("grown {n}"), &h.fixed, Some(&h), true).unwrap(), r);
            let x: Wires = wires(&w).unwrap();
            assert_eq!((w.exits[x.child].to, w.exits[x.adult].to), (x.at[r.child], x.at[r.adult]));
            assert!(fits(&w, &x, &h.fixed, true, true) && fits(&w, &x, &h.fixed, false, false), "{n}");
            assert!(SPOTS[r.child].child.is_some() && SPOTS[r.adult].adult.is_some(), "{n}");
            let (won, got): (bool, Vec<bool>) = reach(&w, &h);
            assert!(won && keeps(&base, &got), "{n}");
            seen.insert((r.child, r.adult));
        }
        assert!(seen.iter().map(|(_, a)| a).collect::<std::collections::BTreeSet<_>>().len() >= 4, "{seen:?}");
        assert!(seen.iter().map(|(c, _)| c).collect::<std::collections::BTreeSet<_>>().len() >= 4, "{seen:?}");
    }
}
