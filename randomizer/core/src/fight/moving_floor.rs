use std::collections::BTreeMap as BM;

use crate::byml::{Byml as By, Node as Nd};
use crate::difficulty::size_data::sized_names;
use crate::enemy_rando::data::data;
use crate::error::Res;
use crate::fight::recipe::Change;
use crate::json::Json as J;
use crate::romfs::Romfs;
use crate::staging::Out;

pub type Riding = BM<String, Vec<Change>>;

const BANC: &str = "Banc/";
const EXT: &str = ".bcett.byml.zs";
const RIDE: &str = "ride_moving_floor";
const HOME: &str = "free_roam_home";
const GUARD: &str = "void_jump_guard";
const JUMPERS: [&str; 2] = ["Enemy_Dinolfos", "Enemy_Lizalfos"];
const PATCHES: &[(&str, &[&str])] = &[
    ("Enemy_Dinolfos", &[RIDE]),
    ("Enemy_Lizalfos", &[RIDE, HOME]),
    ("Enemy_TorchSlug", &[RIDE, HOME]),
    ("Enemy_Gohma_Larva", &[RIDE, HOME]),
    ("Enemy_ReDead", &[HOME]),
    ("Enemy_Gibdo", &[HOME]),
    ("Enemy_C_Dodongo", &[HOME]),
    ("Enemy_LikeLike", &[HOME]),
    ("Enemy_C_MoblinClub", &[HOME]),
    ("Enemy_C_FloormasterMini", &[HOME]),
];

fn change(card: &str) -> Change {
    let values: Vec<(String, J)> = if card == HOME {
        ["return_to_home", "enable_out_room_home_pos"].iter().map(|k| (k.to_string(), J::Bool(false))).collect()
    } else {
        Vec::new()
    };
    let id: String = if card == GUARD { "void_guard".to_string() } else { format!("moving_floor_{card}") };
    Change::Behavior { id, card: card.to_string(), values }
}

#[cfg(test)]
pub fn patched() -> Vec<&'static str> {
    PATCHES.iter().map(|(k, _)| *k).collect()
}

pub fn changes_for(kind: &str) -> Vec<Change> {
    PATCHES.iter().find(|(k, _)| *k == kind).map(|(_, cards)| cards.iter().map(|c| change(c)).collect()).unwrap_or_default()
}

fn patched_kind(gyaml: &str) -> Option<&'static str> {
    PATCHES.iter().map(|(k, _)| *k).find(|k| *k == gyaml || sized_names(k).iter().any(|s| s == gyaml))
}

#[derive(Default)]
struct Spots {
    decks: Vec<u64>,
    voids: Vec<u64>,
}

fn standing(root: &Nd, spots: &Spots, out: &mut Riding) {
    for a in root.get("Actors").and_then(Nd::as_arr).unwrap_or(&[]) {
        let (Some(Nd::U64(h)), Some(k)) = (a.get("Hash"), a.get("Gyaml").and_then(Nd::as_str).and_then(patched_kind)) else {
            continue;
        };
        let mut more: Vec<Change> = if spots.decks.contains(h) { changes_for(k) } else { Vec::new() };
        if spots.voids.contains(h) && JUMPERS.contains(&k) {
            more.push(change(GUARD));
        }
        for c in more {
            let have: &mut Vec<Change> = out.entry(k.to_string()).or_default();
            if !have.contains(&c) {
                have.push(c);
            }
        }
    }
}

pub fn scan(rf: &mut Romfs, late: &[Out]) -> Res<Riding> {
    let mut maps: BM<&str, Spots> = BM::new();
    for p in &data()?.placements {
        if p.moving_floor {
            maps.entry(p.map.as_str()).or_default().decks.extend(p.hash);
        }
        if p.spot.as_ref().is_some_and(|s| s.has_voids == Some(true)) {
            maps.entry(p.map.as_str()).or_default().voids.extend(p.hash);
        }
    }
    let mut out: Riding = BM::new();
    for (map, spots) in maps {
        let stem: String = format!("/{map}");
        for o in late.iter().filter(|o| o.path.starts_with(BANC) && o.path.contains(&stem) && o.path.ends_with(EXT)) {
            standing(&By::parse(&rf.zs.decompress(&o.z)?)?.root, &spots, &mut out);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enemy_rando::data::Kind;

    const BOAT: u64 = 0x333a_59b4_6b74_422f;

    fn banc(gyaml: &str, hash: u64) -> Nd {
        let a: Nd = Nd::Map(vec![("Gyaml".to_string(), Nd::Str(gyaml.to_string())), ("Hash".to_string(), Nd::U64(hash))]);
        Nd::Map(vec![("Actors".to_string(), Nd::Arr(vec![a]))])
    }

    fn found_at(gyaml: &str, hash: u64, spots: &Spots) -> Vec<(String, Vec<String>)> {
        let mut out: Riding = BM::new();
        standing(&banc(gyaml, hash), spots, &mut out);
        standing(&banc(gyaml, hash), spots, &mut out);
        out.into_iter().map(|(k, cs)| (k, cs.iter().filter_map(|c| if let Change::Behavior { card, .. } = c { Some(card.clone()) } else { None }).collect())).collect()
    }

    fn found(gyaml: &str, hash: u64) -> Vec<String> {
        found_at(gyaml, hash, &Spots { decks: vec![BOAT], voids: Vec::new() }).into_iter().map(|(k, _)| k).collect()
    }

    #[test]
    fn feat_a_lizalfos_or_dinolfos_put_by_a_void_is_guarded_in_any_size_and_keeps_its_deck_cards() {
        let pit: Spots = Spots { decks: Vec::new(), voids: vec![BOAT] };
        let both: Spots = Spots { decks: vec![BOAT], voids: vec![BOAT] };
        let cards = |k: &str, cs: &[&str]| -> Vec<(String, Vec<String>)> { vec![(k.to_string(), cs.iter().map(|c| c.to_string()).collect())] };
        assert_eq!(found_at("Enemy_Lizalfos", BOAT, &pit), cards("Enemy_Lizalfos", &[GUARD]));
        assert_eq!(found_at("Enemy_C_XL_Dinolfos", BOAT, &pit), cards("Enemy_Dinolfos", &[GUARD]));
        assert_eq!(found_at("Enemy_Lizalfos", BOAT, &both), cards("Enemy_Lizalfos", &[RIDE, HOME, GUARD]));
        assert_eq!(found_at("Enemy_Dinolfos", BOAT, &both), cards("Enemy_Dinolfos", &[RIDE, GUARD]));
        assert!(found_at("Enemy_Lizalfos", BOAT + 1, &both).is_empty());
        assert!(found_at("Enemy_TorchSlug", BOAT, &pit).is_empty());
    }

    #[test]
    fn feat_only_a_changed_map_that_puts_a_lizalfos_by_a_void_guards_it() {
        const MAP: &str = "Banc/SpiritTemple/SpiritTemple_Static.bcett.byml.zs";
        const PIT: u64 = 0xd182_cfa4_dd55_9382;
        let Some(dir) = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from).filter(|d| d.is_dir()) else { return };
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        assert!(scan(&mut rf, &[]).unwrap().is_empty());
        let z: Vec<u8> = rf.read(MAP).unwrap();
        let mut y: By = By::parse(&rf.zs.decompress(&z).unwrap()).unwrap();
        let Some(Nd::Arr(actors)) = y.root.get_mut("Actors") else { panic!("no actors") };
        let spot: &mut Nd = actors.iter_mut().find(|a| a.get("Hash") == Some(&Nd::U64(PIT))).unwrap();
        spot.set("Gyaml", Nd::Str("Enemy_Lizalfos".to_string()));
        let new: Vec<u8> = y.write().unwrap();
        let out: Out = Out { path: MAP.to_string(), old: new.len(), new: new.len(), z: crate::zs::compress_raw(&new, crate::zs::dict_of(&z)).unwrap() };
        let got: Riding = scan(&mut rf, &[out]).unwrap();
        assert_eq!(got.get("Enemy_Lizalfos"), Some(&vec![change(GUARD)]));
    }

    #[test]
    fn feat_guarded_kinds_fit_spots_by_a_void_and_unguarded_void_kinds_do_not() {
        let d: &crate::enemy_rando::data::Data = data().unwrap();
        let holed: Vec<&crate::enemy_rando::data::Spot> = d.placements.iter().filter_map(|p| p.spot.as_ref()).filter(|s| s.has_voids == Some(true)).collect();
        let fits = |k: &str| -> usize { holed.iter().filter(|s| crate::enemy_rando::data::fit_why(d.kind(k).unwrap(), Some(s), 1.0).is_ok()).count() };
        for k in ["Enemy_C_TektiteRed", "Enemy_C_TektiteBlue", "Enemy_C_MiddleBossLizalfos", "Enemy_C_Gerudo", "Enemy_Lizalfos", "Enemy_Dinolfos"] {
            assert_eq!(d.kind(k).unwrap().enters_voids, Some(false), "{k}");
            assert!(fits(k) > 0, "{k}");
        }
        for k in ["Enemy_C_Leever", "Enemy_C_LeeverGiant", "Enemy_C_DarkLink", "Enemy_Spike"] {
            assert_eq!(d.kind(k).unwrap().enters_voids, Some(true), "{k}");
            assert_eq!(fits(k), 0, "{k}");
        }
    }

    #[test]
    fn feat_only_a_patched_kind_on_a_deck_spot_is_found_in_any_size() {
        assert_eq!(found("Enemy_Dinolfos", BOAT), vec!["Enemy_Dinolfos"]);
        assert_eq!(found("Enemy_C_XL_Dinolfos", BOAT), vec!["Enemy_Dinolfos"]);
        assert!(found("Enemy_Dinolfos", BOAT + 1).is_empty());
        assert!(found("Enemy_Stalfos", BOAT).is_empty());
        assert!(found("Enemy_C_Gerudo", BOAT).is_empty());
    }

    #[test]
    fn feat_every_patched_kind_may_ride_and_two_spots_move() {
        let d: &crate::enemy_rando::data::Data = data().unwrap();
        for k in patched() {
            assert_eq!(d.kind(k).unwrap().rides_moving_floor, Some(true), "{k}");
        }
        let riders: Vec<&Kind> = d.kinds.values().filter(|k| k.rides_moving_floor == Some(true)).collect();
        assert_eq!(riders.len(), 19);
        let spots: Vec<&str> = d.placements.iter().filter(|p| p.moving_floor).map(|p| p.id.as_str()).collect();
        assert_eq!(spots, vec!["333a59b46b74422f", "74d22224d4c1f770"]);
    }
}
