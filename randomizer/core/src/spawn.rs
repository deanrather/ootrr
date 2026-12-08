//! Randomize Start Location: a new save begins somewhere in the overworld instead of in Link's
//! house, and Navi's trip home (crate::qol::navi_return) leads there too. Adult Link still
//! first appears in the Temple of Time, so only his trip home moves.
//!
//! The roll is made with the seed (logic), kept in the seed file and applied by the build:
//! pool is the list of places, logic wires and checks them, boot starts a new save there and
//! flow fits the opening event to it.

pub mod boot;
pub mod flow;
pub mod logic;
pub mod pool;

use std::collections::BTreeMap as BM;

use crate::entr::logic::Have;
use crate::error::{Error as E, Res};
use crate::qol::navi_return::Homes;
use crate::settings::Settings;
use crate::spawn::pool::{Leg, Spot, SPOTS};
use crate::world::{LocId, Placement, World};

pub const SETTING: &str = "random_start_location";
pub const NUM: u16 = 232;
pub const LABEL: &str = "Randomize Start Location";
pub const TIP: &str = "A new save starts at a random place in the overworld instead of Link's house, and the logic counts on it. Navi's trip home goes to that place as a child. As an adult you still wake up in the Temple of Time, and Navi's trip home goes to another random place that can always walk back to the temple.\n\nNeeds Kokiri Forest set to Open and Return with Navi set to Dungeons and overworld.\n\nUntested in game.";
pub const NOTE: &str = "Randomize Start Location: a new save boots at the rolled place, and Navi's trip home leads to the rolled place of each age. Untested in the game.";

pub const NEEDS_FOREST: &str = "random_start_location is on while open_forest is closed, which cannot go together: the story keeps a child in the forest until the Deku Tree is done. Set Kokiri Forest to Open or turn Randomize Start Location off";
pub const NEEDS_NAVI: &str = "random_start_location needs navi_return set to everywhere, because the logic counts on Navi's trip home to return to the start location";

pub const KEY_CHILD: &str = "child";
pub const KEY_ADULT: &str = "adult";

pub fn read(s: &Settings, bad: &mut Vec<String>) -> bool {
    s.flag(SETTING).unwrap_or_else(|e| {
        bad.push(e.to_string());
        false
    })
}

/// The rolled places, as indexes into [`SPOTS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Roll {
    pub child: usize,
    pub adult: usize,
}

impl Roll {
    pub fn check(&self) -> Res<()> {
        let ok = |i: usize, adult: bool| SPOTS.get(i).is_some_and(|s| s.leg(adult).is_some());
        if !ok(self.child, false) {
            return Err(E::Format("start location: the child's place is not one a child can start at"));
        }
        if !ok(self.adult, true) {
            return Err(E::Format("start location: the adult's place is not one an adult can return to"));
        }
        Ok(())
    }

    pub fn child_spot(&self) -> &'static Spot {
        &SPOTS[self.child]
    }

    pub fn adult_spot(&self) -> &'static Spot {
        &SPOTS[self.adult]
    }

    fn leg(&self, adult: bool) -> Res<Leg> {
        let s: &Spot = if adult { self.adult_spot() } else { self.child_spot() };
        s.leg(adult).ok_or(E::Format("start location: a rolled place does not serve its age"))
    }

    /// Where a new save is sent.
    pub fn start(&self) -> Res<Leg> {
        self.leg(false)
    }

    /// Navi's trips home for this roll.
    pub fn homes(&self) -> Res<Homes> {
        Ok(Homes { child: self.leg(false)?, adult: self.leg(true)?, child_place: Some(self.child_spot().place), adult_place: Some(self.adult_spot().place) })
    }

    pub fn to_map(&self) -> BM<String, String> {
        BM::from([(KEY_CHILD.to_string(), self.child_spot().id.to_string()), (KEY_ADULT.to_string(), self.adult_spot().id.to_string())])
    }

    /// The roll a seed file carries, or none when the seed has no rolled start.
    pub fn from_map(m: &BM<String, String>) -> Res<Option<Roll>> {
        if m.is_empty() {
            return Ok(None);
        }
        if let Some(k) = m.keys().find(|k| *k != KEY_CHILD && *k != KEY_ADULT) {
            return Err(E::Msg(format!("start location: the seed names a start for {k}, which is not child or adult")));
        }
        let spot = |k: &str| -> Res<usize> {
            let id: &String = m.get(k).ok_or_else(|| E::Msg(format!("start location: the seed has no start for {k}")))?;
            pool::find(id).ok_or_else(|| E::Msg(format!("start location: {id} is not a place this build knows, the seed was made by another version")))
        };
        let r: Roll = Roll { child: spot(KEY_CHILD)?, adult: spot(KEY_ADULT)? };
        r.check()?;
        Ok(Some(r))
    }
}

/// Rolls the start for a seed and wires `w` to it. `pool` is the placement before the fill and
/// `free` the shuffled locations, as for crate::entr::choose.
pub fn choose(on: bool, w: &mut World, seed: &str, pool: &Placement, free: &[LocId]) -> Res<Option<Roll>> {
    if !on {
        return Ok(None);
    }
    let h: Have = crate::entr::logic::have(w, pool, free);
    Ok(Some(logic::pick(w, seed, &h.fixed, Some(&h))?))
}

/// Rolls the start on `real`, the world under the real rules, for a seed filled without logic,
/// and wires both worlds to it. The No Logic world reaches everything from anywhere, so only
/// the real rules can tell which places a fresh save or an adult can walk out of.
pub fn choose_blind(on: bool, w: &mut World, real: &mut World, seed: &str) -> Res<Option<Roll>> {
    if !on {
        return Ok(None);
    }
    let none: Placement = Placement::new(real.locs.len());
    let r: Roll = logic::pick(real, seed, &none, None)?;
    logic::apply(w, &r)?;
    Ok(Some(r))
}

pub fn restore(w: &mut World, m: &BM<String, String>) -> Res<()> {
    match Roll::from_map(m)? {
        Some(r) => logic::apply(w, &r),
        None => Ok(()),
    }
}

pub fn spoiler(r: &Roll) -> String {
    format!("Start locations\n  Child start and Navi's trip home: {}\n  Adult Navi's trip home: {}\n\n", r.child_spot().id, r.adult_spot().id)
}

pub fn report(r: &Roll) -> String {
    format!("Start location: a new save begins at {}. As an adult, Navi's trip home leads to {}.\n", r.child_spot().place, r.adult_spot().place)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::seed::SeedFile;
    use crate::settings::Value;
    use crate::slice::data::Data;
    use crate::slice::generate::{generate_data, GenOpts, Generated};

    fn with(pairs: &[(&str, Value)]) -> Settings {
        let mut s: Settings = Settings::default();
        for (k, v) in pairs {
            s.set(k, v.clone()).unwrap();
        }
        s.finish().unwrap()
    }

    fn on() -> Settings {
        with(&[("open_forest", Value::s("open")), (SETTING, Value::Bool(true))])
    }

    #[test]
    fn a_roll_round_trips_through_the_seed_map_and_bad_maps_are_refused() {
        let r: Roll = Roll { child: pool::find("Zoras Domain").unwrap(), adult: pool::find("Kakariko Village").unwrap() };
        assert_eq!(Roll::from_map(&r.to_map()).unwrap(), Some(r));
        assert_eq!(Roll::from_map(&BM::new()).unwrap(), None);
        let mut m: BM<String, String> = r.to_map();
        m.insert(KEY_CHILD.to_string(), "Gerudo Fortress".to_string());
        assert!(Roll::from_map(&m).is_err());
        m.insert(KEY_CHILD.to_string(), "Nowhere".to_string());
        assert!(Roll::from_map(&m).is_err());
        let mut m: BM<String, String> = r.to_map();
        m.remove(KEY_ADULT);
        assert!(Roll::from_map(&m).is_err());
        let mut m: BM<String, String> = r.to_map();
        m.insert("horse".to_string(), "Kokiri Forest".to_string());
        assert!(Roll::from_map(&m).is_err());
        let h: Homes = r.homes().unwrap();
        assert_eq!(h.child, ("ZoraDomain_Child", "ZoraDomain_FromZoraRiver"));
        assert_eq!(h.adult, ("KakarikoVillage_Adult", "KakarikoVillage_Entrance"));
        assert_eq!((h.child_place, h.adult_place), (Some("Zora's Domain"), Some("Kakariko Village")));
    }

    #[test]
    fn the_setting_is_off_by_default_and_needs_the_open_forest_and_navis_trip_home() {
        let p: crate::slice::support::Plan = crate::slice::support::plan(&Settings::default()).unwrap();
        assert!(!p.spawn);
        assert!(crate::slice::support::plan(&on()).unwrap().spawn);
        // The schema greys the setting out under a closed forest or without Navi's trip home.
        let closed: Settings = with(&[(SETTING, Value::Bool(true))]);
        assert_eq!(closed.flag(SETTING).unwrap(), false);
        let quiet: Settings = with(&[("open_forest", Value::s("open")), (crate::qol::NAVI, Value::s("dungeons")), (SETTING, Value::Bool(true))]);
        assert_eq!(quiet.flag(SETTING).unwrap(), false);
        // A value set past the schema is refused by the plan.
        let mut raw: Settings = Settings::default();
        raw.set(SETTING, Value::Bool(true)).unwrap();
        let e: String = crate::slice::support::plan(&raw).err().unwrap().to_string();
        assert!(e.contains("open_forest is closed"), "{e}");
        let mut raw: Settings = Settings::default();
        raw.set("open_forest", Value::s("open")).unwrap();
        raw.set(crate::qol::NAVI, Value::s("off")).unwrap();
        raw.set(SETTING, Value::Bool(true)).unwrap();
        let e: String = crate::slice::support::plan(&raw).err().unwrap().to_string();
        assert!(e.contains("navi_return set to everywhere"), "{e}");
    }

    #[test]
    fn seeds_carry_their_start_are_beatable_from_it_and_rebuild_the_same_world() {
        let d: Data = Data::load().unwrap();
        let o: GenOpts = GenOpts { spoiler: true, ..GenOpts::default() };
        let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for k in 0..4 {
            let g: Generated = generate_data(&d, &on(), &format!("start {k}"), &o).unwrap();
            let back: SeedFile = SeedFile::parse(&g.seed_file.to_text()).unwrap();
            assert_eq!(back, g.seed_file);
            let r: Roll = Roll::from_map(&back.spawns).unwrap().unwrap();
            let (w, place): (World, Placement) = crate::slice::starts::rebuild(&d, &back).unwrap();
            let x: logic::Wires = logic::wires(&w).unwrap();
            assert_eq!(w.regions[w.exits[x.child].to].name, r.child_spot().region);
            assert_eq!(w.regions[w.exits[x.adult].to].name, r.adult_spot().region);
            assert!(crate::search::explore(&w, &place, &[]).won(), "{}", back.seed);
            let t: String = g.spoiler.unwrap();
            assert!(t.starts_with("Start locations\n"), "{t:.80}");
            assert!(g.report.contains("Start location: a new save begins at"));
            seen.insert(format!("{} / {}", r.child_spot().id, r.adult_spot().id));
        }
        assert!(seen.len() >= 2, "{seen:?}");
    }

    #[test]
    fn the_setting_off_leaves_the_seed_file_without_a_start() {
        let d: Data = Data::load().unwrap();
        let g: Generated = generate_data(&d, &Settings::default(), "plain", &GenOpts::default()).unwrap();
        assert!(g.seed_file.spawns.is_empty());
        assert!(!g.seed_file.to_text().contains("spawns"));
        assert!(!g.report.contains("Start location"));
    }

    #[test]
    fn a_no_logic_seed_still_rolls_a_start_the_real_rules_can_walk_out_of() {
        let d: Data = Data::load().unwrap();
        let s: Settings = with(&[("logic_rules", Value::s("no_logic")), ("open_forest", Value::s("open")), (SETTING, Value::Bool(true))]);
        let p: crate::slice::support::Plan = crate::slice::support::plan(&s).unwrap();
        for k in 0..3 {
            let g: Generated = generate_data(&d, &s, &format!("blind {k}"), &GenOpts::default()).unwrap();
            let r: Roll = Roll::from_map(&g.seed_file.spawns).unwrap().unwrap();
            let mut real: World = crate::slice::no_logic::real_world(&d, &p, None, &g.seed_file.seed, None, None).unwrap();
            logic::apply(&mut real, &r).unwrap();
            let x: logic::Wires = logic::wires(&real).unwrap();
            let none: Placement = Placement::new(real.locs.len());
            assert!(logic::child_fits(&real, &x, &none) && logic::adult_fits(&real, &x, &none), "{k}");
        }
    }
}
