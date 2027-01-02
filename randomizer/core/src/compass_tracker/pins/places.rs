use std::collections::{BTreeMap as BM, BTreeSet as BS};

use crate::boss_shuffle::BOSSES as ROOMS;
use crate::byml::{Byml, Node};
use crate::compass_tracker::plan::CheckFlag as Cf;
use crate::enemy_insanity::give as eg;
use crate::enemy_rando::data::{data as enemy_data, Data as Ed};
use crate::error::Res;
use crate::hints::area as ha;
use crate::map_tracker::{pin_of, visits_of};
use crate::placement::{banc_files, hash_of};
use crate::romfs::Romfs;
use crate::slice::data::Data;
use crate::slice::{silver, skull_names};
use crate::world::World;

pub type At = [f32; 3];

const EXT: &str = ".bcett.byml.zs";
pub const FIELD: &str = "HyruleField";
pub const IN_FIELD:[&str; 2] = ["LakeHylia", "LonLonRanch"];
const AGES: [&str; 2] = ["_Child", "_Adult"];
const PERSON: &str = "Npc_";
const BOSS_SPOT: &str = " Boss Room ";

pub const STANDS: [(&str, &str); 49] = [
    ("KF Links House Cow", "Animal_Cow_LinkHouse"),
    ("GV Cow", "Animal_Cow_GerudoValley"),
    ("GF Cow", "Animal_Cow_GerudoFortress"),
    ("ZR Frogs Zeldas Lullaby", "Animal_Frog_Blue"),
    ("ZR Frogs Eponas Song", "Animal_Frog_Blue"),
    ("ZR Frogs Sarias Song", "Animal_Frog_Blue"),
    ("ZR Frogs Suns Song", "Animal_Frog_Blue"),
    ("ZR Frogs Song of Time", "Animal_Frog_Blue"),
    ("ZR Frogs Bug Game", "Animal_Frog_Blue"),
    ("ZR Frogs Ocarina Game", "Animal_Frog_Blue"),
    ("ZR Magic Bean Salesman", "Npc_Hylia_047_Child"),
    ("Deku Theater Skull Mask", "Enemy_Scrub_ForestStage_Elder"),
    ("Deku Theater Mask of Truth", "Enemy_Scrub_ForestStage_Elder"),
    ("Market Shooting Gallery Reward", "Npc_Hylia_019_Shop_Child"),
    ("Market Bombchu Bowling First Prize", "Npc_Hylia_067_Shop_Child"),
    ("Market Bombchu Bowling Second Prize", "Npc_Hylia_067_Shop_Child"),
    ("Market Bombchu Bowling Bombchus", "Npc_Hylia_067_Shop_Child"),
    ("DMT Great Fairy Reward", "Land_GreatFairyFountain_Base_A_03"),
    ("DMC Great Fairy Reward", "Land_GreatFairyFountain_Base_A_03"),
    ("HC Great Fairy Reward", "Land_GreatFairyFountain_Base_A_03"),
    ("ZF Great Fairy Reward", "Land_GreatFairyFountain_Base_A_03"),
    ("Colossus Great Fairy Reward", "Land_GreatFairyFountain_Base_A_03"),
    ("HC Malon Egg", "Npc_Hylia_Malon_Child"),
    ("HC Zeldas Letter", "Npc_Hylia_Zelda_Child"),
    ("Song from Impa", "Npc_Hylia_Impa_Child"),
    ("Song from Malon", "Npc_Hylia_Malon_Child"),
    ("Song from Saria", "Npc_Kokiri_Saria_Child_SacredForestMeadow"),
    ("Song from Windmill", "Npc_Hylia_009_Adult"),
    ("Song from Royal Familys Tomb", "Land_RoyalFamilyTomb_Monument_A_01"),
    ("Song from Ocarina of Time", "Obj_Ocarina_Time_A_01"),
    ("HF Ocarina of Time Item", "Obj_Ocarina_Time_A_01"),
    ("LLR Talons Chickens", "Npc_Hylia_Talon_Child"),
    ("Kak Anju as Child", "Npc_Hylia_049_Child"),
    ("Kak Shooting Gallery Reward", "Npc_Hylia_019_Shop_Child"),
    ("Kak 10 Gold Skulltula Reward", "Npc_SkullDad"),
    ("Kak 20 Gold Skulltula Reward", "Npc_SkullDad"),
    ("Kak 30 Gold Skulltula Reward", "Npc_SkullDad"),
    ("Kak 40 Gold Skulltula Reward", "Npc_SkullDad"),
    ("Kak 50 Gold Skulltula Reward", "Npc_SkullDad"),
    ("Kak 100 Gold Skulltula Reward", "Npc_SkullDad"),
    ("DMT Trade Eyedrops", "Npc_Goron_Biggoron_Adult"),
    ("GC Darunias Joy", "Npc_Goron_Darunia_Child"),
    ("GC Rolling Goron as Adult", "Npc_Goron_DaruniaJr_Adult"),
    ("ZD Diving Minigame", "Npc_Zora_001"),
    ("ZD King Zora Thawed", "Npc_Zora_KingZora_adult"),
    ("LH Child Fishing", "Npc_Hylia_Fishman_001_Child"),
    ("LH Adult Fishing", "Npc_Hylia_Fishman_001_Adult"),
    ("GF HBA 1000 Points", "Npc_Gerudo_008"),
    ("GF HBA 1500 Points", "Npc_Gerudo_008"),
];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Want {
    pub hashes: BS<u64>,
    pub kinds: BS<String>,
    pub flags: BS<String>,
    pub home: String,
}

#[derive(Clone, Debug, PartialEq)]
struct Actor {
    hash: u64,
    kind: String,
    at: At,
}

pub struct Actors {
    by_base: BM<String, Vec<Actor>>,
}

pub fn vec3(n: Option<&Node>) -> Option<At> {
    let v: &[Node] = n?.as_arr()?;
    let at = |i: usize| match v.get(i)? {
        Node::F32(x) => Some(*x),
        _ => None,
    };
    Some([at(0)?, at(1)?, at(2)?])
}

fn flag_names(f: &Cf, out: &mut BS<String>) {
    match f {
        Cf::Bool(n) | Cf::IntPositive(n) => {
            out.insert(n.clone());
        }
        Cf::Any(v) => v.iter().for_each(|x| flag_names(x, out)),
    }
}

fn hashes(d: &Data, ed: &Ed, loc: &str) -> Res<BS<u64>> {
    if let Some(s) = crate::scrubs_b::book()?.by_location(loc) {
        return Ok(s.spots.iter().map(|x| x.hash).collect());
    }
    if let Some(c) = crate::cow_clone::by_location(loc) {
        return Ok(c.spots.iter().map(|x| x.hash).collect());
    }
    if crate::enemy_insanity::check::is_check(loc) {
        return Ok(eg::members(ed, loc).iter().filter_map(|p| p.hash).collect());
    }
    if let Some(l) = d.pots.get(loc) {
        return Ok(l.refs.iter().map(|r| r.hash).collect());
    }
    if crate::slice::skulls::is_skull(d, loc) {
        return Ok(skull_names::hashes(d, loc).into_iter().collect());
    }
    if ROOMS.iter().any(|b| b.name == loc) {
        let heart: String = format!(" {loc} Heart");
        return Ok(d.cat.locs.iter().filter(|l| l.name.ends_with(&heart)).flat_map(|l| l.refs.iter().map(|r| r.hash)).collect());
    }
    let hung: &[u64] = silver::spot(loc).map_or(&[], |s| s.1);
    Ok(d.cat.by_name(loc).into_iter().flat_map(|l| l.refs.iter().map(|r| r.hash)).chain(hung.iter().copied()).collect())
}

fn kinds(d: &Data, loc: &str) -> Res<BS<String>> {
    if let Some((_, k)) = STANDS.iter().find(|x| x.0 == loc) {
        return Ok(BS::from([k.to_string()]));
    }
    let t: &crate::shops::Table = crate::shops::table()?;
    if let Some(s) = t.slot(loc) {
        return Ok(t.shops.iter().filter(|x| x.shop == s.shop).flat_map(|x| x.keepers.iter().cloned()).collect());
    }
    let Some(l) = d.flow.by_name(loc) else { return Ok(BS::new()) };
    Ok(l.edits.iter().filter_map(|e| e.file.split('.').next()).filter(|s| s.starts_with(PERSON)).map(str::to_string).collect())
}

pub fn in_boss_room(w: &World, loc: &str) -> bool {
    loc.contains(BOSS_SPOT) || w.loc(loc).is_some_and(|l| ROOMS.iter().any(|b| b.room == w.regions[w.locs[l].region].name))
}

pub fn want(d: &Data, loc: &str, flag: &Cf, pin: &str) -> Res<Option<Want>> {
    let own: Option<&'static str> = ha::area_of(d, loc).and_then(|a| pin_of(&a));
    if own.is_some_and(|o| o != pin) {
        return Ok(None);
    }
    let mut flags: BS<String> = BS::new();
    flag_names(flag, &mut flags);
    flags.extend(d.flow.by_name(loc).into_iter().flat_map(|l| l.grant_flags.iter().cloned()));
    let home: String = visits_of(pin)?.first().map(|s| s.to_string()).unwrap_or_default();
    Ok(Some(Want { hashes: hashes(d, enemy_data()?, loc)?, kinds: kinds(d, loc)?, flags, home }))
}

pub fn folder(base: &str) -> &str {
    AGES.iter().find_map(|a| base.split_once(a)).map_or(base, |x| x.0)
}

pub fn base_of(map: &str) -> String {
    match IN_FIELD.iter().find(|f| folder(map) == **f) {
        Some(f) => map.replacen(f, FIELD, 1),
        None => map.to_string(),
    }
}

pub fn map_of(base: &str, home: &str) -> String {
    if folder(base) == FIELD && IN_FIELD.contains(&home) { base.replacen(FIELD, home, 1) } else { base.to_string() }
}

fn base_name(file: &str) -> Option<&str> {
    let stem: &str = file.rsplit('/').next()?.strip_suffix(EXT)?;
    stem.strip_suffix("_Static").or_else(|| stem.strip_suffix("_Dynamic"))
}

impl Actors {
    pub fn read(rf: &mut Romfs, maps: &[String], wants: &[&Want]) -> Res<Actors> {
        let bases: BS<String> = maps.iter().map(|m| base_of(m)).collect();
        let hs: BS<u64> = wants.iter().flat_map(|w| w.hashes.iter().copied()).collect();
        let ks: BS<&str> = wants.iter().flat_map(|w| w.kinds.iter().map(String::as_str)).collect();
        let mut by_base: BM<String, Vec<Actor>> = BM::new();
        for f in banc_files(rf)? {
            let Some(base) = base_name(&f).filter(|b| bases.contains(*b)) else { continue };
            let y: Byml = rf.read_byml(&f)?;
            let all: &[Node] = y.root.get("Actors").and_then(Node::as_arr).unwrap_or(&[]);
            let row: &mut Vec<Actor> = by_base.entry(base.to_string()).or_default();
            for a in all {
                let (Some(hash), Some(at)) = (hash_of(a), vec3(a.get("Translate"))) else { continue };
                let kind: &str = a.get("Gyaml").and_then(Node::as_str).unwrap_or("");
                if hs.contains(&hash) || ks.contains(kind) {
                    row.push(Actor { hash, kind: kind.to_string(), at });
                }
            }
        }
        by_base.values_mut().for_each(|v| v.sort_by_key(|a| a.hash));
        Ok(Actors { by_base })
    }

    pub fn spots(&self, w: &Want) -> Vec<(String, At)> {
        let home: String = base_of(&w.home);
        let mut out: Vec<(String, At)> = Vec::new();
        for (base, all) in &self.by_base {
            let near: bool = folder(base) == home;
            let hit: Option<&Actor> = all.iter().find(|a| w.hashes.contains(&a.hash)).or_else(|| all.iter().find(|a| near && w.kinds.contains(&a.kind)));
            if let Some(a) = hit {
                out.push((map_of(base, &w.home), a.at));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feat_lake_hylia_and_the_ranch_lie_in_the_field_files() {
        assert_eq!(base_of("LakeHylia_Child"), "HyruleField_Child");
        assert_eq!(base_of("LonLonRanch_Adult"), "HyruleField_Adult");
        assert_eq!(base_of("KakarikoVillage_Adult_Alternative"), "KakarikoVillage_Adult_Alternative");
        assert_eq!(map_of("HyruleField_Child", "LakeHylia"), "LakeHylia_Child");
        assert_eq!(map_of("HyruleField_Child", "HyruleField"), "HyruleField_Child");
        assert_eq!(map_of("KokiriForest_Child", "LostWood"), "KokiriForest_Child");
        assert_eq!(base_name("Banc/Market/Market_Child_Dynamic.bcett.byml.zs"), Some("Market_Child"));
    }

    #[test]
    fn feat_real_romfs_every_named_actor_stands_on_the_map_of_its_location() {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.join("Pack/ZsDic.pack.zs").is_file() {
            eprintln!("skipped: no game files, set OOTRR_ROMFS");
            return;
        }
        let mut rf: Romfs = Romfs::open(&p).unwrap();
        let d: Data = Data::load().unwrap();
        let none: Cf = Cf::Any(Vec::new());
        let wants: Vec<(&str, Want)> = STANDS
            .iter()
            .map(|(l, _)| {
                let pin: &str = ha::area_of(&d, l).and_then(|a| pin_of(&a)).unwrap_or_else(|| panic!("{l} has no area"));
                (*l, want(&d, l, &none, pin).unwrap().unwrap())
            })
            .collect();
        let maps: Vec<String> = match rf.read_byml(crate::entr::map_labels::PARAM).unwrap().root {
            Node::Map(m) => m.into_iter().map(|x| x.0).collect(),
            _ => panic!("no maps"),
        };
        let all: Actors = Actors::read(&mut rf, &maps, &wants.iter().map(|w| &w.1).collect::<Vec<&Want>>()).unwrap();
        for (l, w) in &wants {
            assert!(!all.spots(w).is_empty(), "{l}: {w:?}");
        }
    }
}
