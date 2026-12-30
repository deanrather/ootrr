use std::collections::BTreeMap as BM;

use crate::byml::{Byml as By, Node as Nd};
use crate::difficulty::size_data::sized_names;
use crate::enemy_rando::data::{data, Placement as Pl};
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
    Change::Behavior { id: format!("moving_floor_{card}"), card: card.to_string(), values }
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

fn on_deck(root: &Nd, hashes: &[u64], out: &mut Riding) {
    for a in root.get("Actors").and_then(Nd::as_arr).unwrap_or(&[]) {
        let Some(Nd::U64(h)) = a.get("Hash") else {
            continue;
        };
        if !hashes.contains(h) {
            continue;
        }
        if let Some(k) = a.get("Gyaml").and_then(Nd::as_str).and_then(patched_kind) {
            out.insert(k.to_string(), changes_for(k));
        }
    }
}

pub fn scan(rf: &mut Romfs, late: &[Out]) -> Res<Riding> {
    let mut spots: BM<&str, Vec<u64>> = BM::new();
    for p in data()?.placements.iter().filter(|p: &&Pl| p.moving_floor) {
        spots.entry(p.map.as_str()).or_default().extend(p.hash);
    }
    let mut out: Riding = BM::new();
    for (map, hashes) in spots {
        let stem: String = format!("/{map}");
        for o in late.iter().filter(|o| o.path.starts_with(BANC) && o.path.contains(&stem) && o.path.ends_with(EXT)) {
            on_deck(&By::parse(&rf.zs.decompress(&o.z)?)?.root, &hashes, &mut out);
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

    fn found(gyaml: &str, hash: u64) -> Vec<String> {
        let mut out: Riding = BM::new();
        on_deck(&banc(gyaml, hash), &[BOAT], &mut out);
        out.into_keys().collect()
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
