//! The places a rolled start can be. Each is an arrival the game already has: a row of the
//! arrival table (crate::start_table) under the map the age loads, named by map and start
//! point the way crate::qol::navi_return names its trips. `region` is the logic region Link
//! stands in there. The warp pads stand in for their areas where the logic already has a
//! region for them (the meadow, the lake, the temple).

/// One age's arrival: the map to load and the start point in it.
pub type Leg = (&'static str, &'static str);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spot {
    /// The name kept in the seed file and shown in the spoiler.
    pub id: &'static str,
    /// The name as Navi says it: "Should we head back to {place}?".
    pub place: &'static str,
    pub region: &'static str,
    pub child: Option<Leg>,
    pub adult: Option<Leg>,
}

impl Spot {
    pub fn leg(&self, adult: bool) -> Option<Leg> {
        if adult { self.adult } else { self.child }
    }
}

const fn both(id: &'static str, place: &'static str, region: &'static str, child: &'static str, adult: &'static str, start: &'static str) -> Spot {
    Spot { id, place, region, child: Some((child, start)), adult: Some((adult, start)) }
}

pub const SPOTS: [Spot; 21] = [
    both("Kokiri Forest", "Kokiri Forest", "Kokiri Forest", "KokiriForest_Child", "KokiriForest_Adult", "KokiriForest_FrontOfLostWood"),
    both("Lost Woods", "the Lost Woods", "Lost Woods", "LostWood_Child", "LostWood_Adult", "LostWood_Entrance"),
    both("Sacred Forest Meadow", "the Sacred Forest Meadow", "Sacred Forest Meadow", "SacredForestMeadow_Child", "SacredForestMeadow_Adult", "ForestMinuet"),
    both("Hyrule Field", "Hyrule Field", "Hyrule Field", "HyruleField_Child", "HyruleField_Adult", "HyruleField_FrontOfMarket"),
    both("Lake Hylia", "Lake Hylia", "Lake Hylia", "HyruleField_Child", "HyruleField_Adult", "WaterSerenade"),
    both("Gerudo Valley", "Gerudo Valley", "Gerudo Valley", "GerudoValley_Child", "GerudoValley_Adult", "GerudoValley_Entrance"),
    Spot { id: "Gerudo Fortress", place: "Gerudo's Fortress", region: "Gerudo Fortress", child: None, adult: Some(("GerudoFortress_Adult", "GerudoFortress_FromGerudoValley")) },
    both("Desert Colossus", "the Desert Colossus", "Desert Colossus", "DesertColossus_Child", "DesertColossus_Adult", "SpiritRequiem"),
    both("Market", "the Market", "Market Entrance", "Market_Child", "Market_Adult", "Market_Entrance"),
    both("Temple of Time", "the Temple of Time", "Temple of Time", "Market_Child", "Market_Adult", "LightPrelude"),
    Spot { id: "Hyrule Castle", place: "Hyrule Castle", region: "Castle Grounds", child: Some(("HyruleCastle", "HyruleCastle_Entrance")), adult: None },
    Spot { id: "Outside Ganons Castle", place: "Ganon's Castle", region: "Castle Grounds", child: None, adult: Some(("GanonCastle", "GanonCastleEntrance")) },
    both("Kakariko Village", "Kakariko Village", "Kakariko Village", "KakarikoVillage_Child", "KakarikoVillage_Adult", "KakarikoVillage_Entrance"),
    both("Graveyard", "the Graveyard", "Graveyard", "Graveyard_Child", "Graveyard_Adult", "GraveYard_KakarikoSide"),
    both("Death Mountain Trail", "Death Mountain Trail", "Death Mountain", "DeathMountainTrail_Child", "DeathMountainTrail_Adult", "MountainTrail_KakarikoSide"),
    both("Goron City", "Goron City", "Goron City", "GoronCity_Child", "GoronCity_Adult", "GoronCity_MountainTrailSide"),
    both("Death Mountain Crater", "Death Mountain Crater", "DMC Upper Local", "DeathMountainCrater_Child", "DeathMountainCrater_Adult", "Crater_MountainTrailSide"),
    both("Zora River", "Zora's River", "ZR Front", "ZoraRiver_Child", "ZoraRiver_Adult", "ZoraRiver_Entrance"),
    both("Zoras Domain", "Zora's Domain", "Zoras Domain", "ZoraDomain_Child", "ZoraDomain_Adult", "ZoraDomain_FromZoraRiver"),
    both("Zoras Fountain", "Zora's Fountain", "Zoras Fountain", "ZoraFountain_Child", "ZoraFountain_Adult", "ZoraFountain_FromZoraDomain"),
    both("Graveyard Warp Pad", "the Graveyard", "Graveyard Warp Pad Region", "Graveyard_Child", "Graveyard_Adult", "ShadowNocturne"),
];

pub fn find(id: &str) -> Option<usize> {
    SPOTS.iter().position(|s| s.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::slice::data::Data;
    use crate::slice::logic::world;
    use crate::world::World;

    #[test]
    fn spot_names_are_unique_plain_text_and_every_spot_serves_an_age() {
        for (i, s) in SPOTS.iter().enumerate() {
            assert_eq!(find(s.id), Some(i), "{}", s.id);
            assert!(s.id.chars().all(|c| c.is_ascii_alphanumeric() || c == ' '), "{}", s.id);
            assert!(s.child.is_some() || s.adult.is_some(), "{}", s.id);
            assert!(!s.place.contains('{') && !s.place.contains('}'), "{}", s.id);
        }
        assert!(SPOTS.iter().filter(|s| s.child.is_some()).count() >= 15);
        assert!(SPOTS.iter().filter(|s| s.adult.is_some()).count() >= 15);
    }

    #[test]
    fn every_spot_stands_in_a_region_of_the_logic() {
        let w: World = world(&Data::load().unwrap()).unwrap();
        for s in SPOTS {
            assert!(w.region(s.region).is_some(), "{}: {}", s.id, s.region);
        }
    }

    /// The entrance catalog lists the arrivals the game's own doors use, with the age each
    /// can start at. Every leg taken from a door must be one of them.
    #[test]
    fn door_arrivals_are_in_the_entrance_catalog_for_their_age() {
        let cat: crate::entr::data::Cat = crate::entr::data::load().unwrap();
        let pads: [&str; 4] = ["ForestMinuet", "WaterSerenade", "LightPrelude", "ShadowNocturne"];
        let mut seen: usize = 0;
        for s in SPOTS {
            for (age, leg) in [("child", s.child), ("adult", s.adult)] {
                let Some((banc, start)) = leg else {
                    continue;
                };
                if pads.contains(&start) || start == "SpiritRequiem" {
                    continue;
                }
                let hit: bool = cat.doors.values().any(|d| d.start == start && d.ok_for(age) && (if age == "adult" { &d.adult } else { &d.child }) == banc);
                assert!(hit, "{} {age}: {banc}/{start}", s.id);
                seen += 1;
            }
        }
        assert!(seen >= 25, "{seen}");
    }

    #[test]
    fn every_leg_is_a_row_of_the_arrival_table() {
        let root: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !root.is_dir() {
            eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", root.display());
            return;
        }
        let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(&root).unwrap();
        let y: crate::byml::Byml = crate::byml::Byml::parse(&rf.read_zs(crate::start_table::FILE).unwrap()).unwrap();
        for s in SPOTS {
            for (banc, start) in [s.child, s.adult].into_iter().flatten() {
                assert!(crate::start_table::trans(&y, banc, start).is_some(), "{}: {banc}/{start}", s.id);
            }
        }
    }
}
