use std::collections::BTreeMap as BM;

use crate::enemy_insanity::check::is_check;
use crate::error::Res;
use crate::item_pool::pair_logic::Alt;
use crate::pot_slice::pickup;
use crate::settings::seed::SeedFile;
use crate::slice::data::Data;
use crate::world::{LocId, World};

pub const POOL: &str = "Rupees (5)";

pub fn is_loc(name: &str) -> bool {
    is_check(name)
}

pub fn vanilla(name: &str) -> Option<&'static str> {
    is_loc(name).then_some(POOL)
}

pub fn add(w: &World, free: &mut Vec<LocId>) -> usize {
    let mut n: usize = 0;
    for l in &w.real {
        if is_loc(&w.locs[*l].name) {
            free.push(*l);
            n += 1;
        }
    }
    n
}

pub fn at(d: &Data, name: &str, item: &str) -> Option<bool> {
    is_loc(name).then(|| item != crate::slice::skulls::TOKEN && pickup::known(d, item))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub loc: String,
    pub item: String,
    pub actor: String,
    pub tell: bool,
    pub alt: Option<Alt>,
}

pub fn items(d: &Data, seed: &SeedFile, fixed: &BM<String, String>) -> Res<Vec<Item>> {
    let mut out: Vec<Item> = Vec::new();
    for (loc, item) in seed.placements.iter().filter(|(l, _)| is_loc(l)) {
        let actor: String = match seed.drops.get(loc) {
            Some(a) => a.clone(),
            None => crate::pot_slice::targets::actor_of(d, loc, item, fixed)?,
        };
        out.push(Item { loc: loc.clone(), item: item.clone(), actor, tell: !seed.junk.contains_key(loc), alt: None });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::pickup_persist::Extra as Ex;
    use crate::romfs::Romfs;
    use crate::settings::Settings;

    #[test]
    fn an_enemy_check_has_a_blue_rupee_and_takes_only_items_with_a_world_pickup() {
        let d: Data = Data::load().unwrap();
        let name: &str = "Hyrule Field Enemy 4";
        assert_eq!(vanilla(name), Some(POOL));
        assert_eq!(d.vanilla_of(name), Some(POOL));
        assert_eq!(d.vanilla_of("KF Midos Top Left Chest"), Some("Rupees (5)"));
        assert_eq!(vanilla("KF Outside House of Twins Pot 1"), None);
        assert!(crate::pot_slice::targets::is_loc(&d, name) && crate::pot_slice::targets::is_loc(&d, "KF Outside House of Twins Pot 1"));
        assert!(!crate::pot_slice::targets::is_loc(&d, "KF Midos Top Left Chest"));
        assert_eq!(at(&d, name, "Rupees (20)"), Some(true));
        assert_eq!(at(&d, name, "Megaton Hammer"), crate::pot_slice::rules::at(&d, "KF Outside House of Twins Pot 1", "Megaton Hammer"));
        assert_eq!(at(&d, "KF Midos Top Left Chest", "Rupees (20)"), None);
        assert_eq!(at(&d, name, crate::slice::skulls::TOKEN), Some(false), "the build refuses a token on an enemy");
        let m: BM<String, String> = [(name.to_string(), "Rupees (20)".to_string()), ("KF Midos Top Left Chest".to_string(), "Boomerang".to_string())].into_iter().collect();
        let s: SeedFile = SeedFile::new("s", &Settings::default(), "g", m).unwrap();
        let got: Vec<Item> = items(&d, &s, &BM::new()).unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!((got[0].loc.as_str(), got[0].actor.as_str()), (name, crate::pickup_pack::fall::dropped("Obj_Rupee_Red").as_str()));
    }

    #[test]
    fn feat_a_junk_fill_enemy_has_no_butterfly_and_an_extra_major_copy_has_one() {
        use crate::item_pool::junk_fill::{JunkMark, Tier};
        let d: Data = Data::load().unwrap();
        let hold: [(&str, &str); 4] = [("Hyrule Field Enemy 1", "Deku Shield"), ("Hyrule Field Enemy 2", "Hylian Shield"), ("Hyrule Field Enemy 3", "Boomerang"), ("Hyrule Field Enemy 4", "Boomerang")];
        let m: BM<String, String> = hold.iter().map(|(l, i)| (l.to_string(), i.to_string())).collect();
        let mut s: SeedFile = SeedFile::new("s", &Settings::default(), "g", m).unwrap();
        for (l, _) in &hold[..2] {
            s.junk.insert(l.to_string(), JunkMark { tier: Tier::S, fallback: "Rupees (200)".to_string() });
        }
        let got: Vec<Item> = items(&d, &s, &BM::new()).unwrap();
        assert_eq!(got.iter().map(|i| i.tell).collect::<Vec<bool>>(), [false, false, true, true]);
    }

    #[test]
    fn feat_every_pickup_an_enemy_may_hold_is_one_the_enemy_build_accepts() {
        let p: PB = ootrr_game::test_romfs::path();
        if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return;
        }
        let d: Data = Data::load().unwrap();
        let mut rf: Romfs = Romfs::open(&p).unwrap();
        let name: &str = "Hyrule Field Enemy 4";
        let held: Vec<&str> = pickup::PICKUPS.iter().map(|(i, _)| *i).filter(|i| at(&d, name, i) == Some(true)).collect();
        let mut refused: Vec<String> = Vec::new();
        for item in &held {
            let m: BM<String, String> = [(name.to_string(), item.to_string())].into_iter().collect();
            let s: SeedFile = SeedFile::new("s", &Settings::default(), "g", m).unwrap();
            let got: Vec<Item> = items(&d, &s, &BM::new()).unwrap();
            if let Err(e) = crate::pickup_persist::check_swaps_with(&mut rf, &[got[0].actor.as_str()], &Ex::default()) {
                refused.push(format!("{item} ({}): {e}", got[0].actor));
            }
        }
        println!("{} pickups an enemy may hold, {} refused", held.len(), refused.len());
        assert_eq!(held.len(), pickup::PICKUPS.len() - 1);
        assert_eq!(refused, Vec::<String>::new());
    }
}
