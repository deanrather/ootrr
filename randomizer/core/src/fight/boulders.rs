use std::collections::{BTreeMap as BM, BTreeSet as BS};

use crate::byml::{Byml, Node};
use crate::custom_enemies::pack::{self as pk, Made, Tables};
use crate::error::{Error as E, Res};
use crate::fight::apply::behaviors::NEUTRAL_AFFILIATION;
use crate::fight::manifest::ManifestActor;
use crate::modpack::Pack;
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::sarc::Entry;

pub const ACTORS: [&str; 14] = [
    "Obj_RollingRock_A_01",
    "Obj_RollingRock_A_02",
    "Obj_RollingRock_A_03",
    "Obj_RollingRock_A_05",
    "Obj_Firetemple_RollingRock_A_01",
    "Obj_GerudoTrainingGround_RollingRock_A_01",
    "Obj_Kokiri_RollingRock_A_01",
    "Obj_SpiritTemple_RollingRock_A_01",
    "Obj_FallingRock_A_01",
    "Obj_FallingRock_A_02",
    "Obj_FallingRock_A_04",
    "Obj_FallingRock_A_05",
    "Obj_FallingRock_A_06",
    "Obj_FallingRock_Fire_A_01",
];

const BODY_DIR: &str = "Phive/RigidBodySensorParam/";
const SET_DIR: &str = "Phive/ControllerSetParam/";
const ATTACK_DIR: &str = "GameBalance/AttackParam/";
const ENEMY_RECEIPT: &str = "Phive/ContactCollectionSensorParam/EnemyAttackReceipt.phive__ContactCollectionSensorParam.bgyml";
const ALL_RECEIPT: &str = "Phive/ContactCollectionSensorParam/Obj_RollingRock_AttackAllReceipt.phive__ContactCollectionSensorParam.bgyml";

pub fn sources() -> Vec<String> {
    ACTORS.iter().map(|a| pk::pack_of(a)).collect()
}

fn swap(n: &mut Node, key: &str, from: &str, to: &str) -> bool {
    let hit: bool = n.get(key).and_then(Node::as_str) == Some(from);
    if hit {
        n.set(key, Node::Str(to.to_string()));
    }
    hit
}

fn rows<'a>(n: &'a mut Node, key: &str) -> &'a mut [Node] {
    n.get_mut(key).and_then(Node::as_arr_mut).map(Vec::as_mut_slice).unwrap_or_default()
}

pub fn patch(base: &[Entry], actor: &str) -> Res<Vec<Entry>> {
    let mut es: Vec<Entry> = base.to_vec();
    let mut attacks: usize = 0;
    for e in &mut es {
        let receipt: bool = e.name == ENEMY_RECEIPT;
        if !receipt && ![BODY_DIR, SET_DIR, ATTACK_DIR].iter().any(|d| e.name.starts_with(d)) {
            continue;
        }
        let mut y: Byml = Byml::parse(&e.data)?;
        let mut changed: usize = 0;
        if receipt {
            changed += usize::from(swap(&mut y.root, "LayerHitMask", "EnemyAttackReceipt", "AttackAllReceipt"));
            e.name = ALL_RECEIPT.to_string();
        } else if e.name.starts_with(BODY_DIR) {
            changed += usize::from(swap(&mut y.root, "LayerSensor", "EnemyAttack", "AttackAll"));
        } else if e.name.starts_with(SET_DIR) {
            for row in rows(&mut y.root, "CColSensorNamePathAry") {
                changed += usize::from(swap(row, "FilePath", &pk::work(ENEMY_RECEIPT), &pk::work(ALL_RECEIPT)));
            }
        } else {
            for row in rows(&mut y.root, "AttackParams") {
                row.set("ForceOverwriteAffiliation", Node::U32(NEUTRAL_AFFILIATION));
                changed += 1;
            }
            attacks += changed;
        }
        if changed > 0 {
            e.data = y.write()?;
        }
    }
    if attacks == 0 {
        return Err(E::Msg(format!("boulders: the pack of {actor} has no attack to change")));
    }
    Ok(es)
}

pub fn stage(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst, actors: &[&str]) -> Res<Made> {
    let mut m: Made = Made::default();
    let mut tables: Tables = Tables::load(rf, have)?;
    for actor in actors {
        pk::stage_in_place_with_peers_heap(rf, have, rst, &mut m, &mut tables, actor, &[], 0, patch)?;
    }
    m.sizes.sort();
    m.sizes.dedup();
    m.grown.sort();
    m.grown.dedup();
    tables.outs(&mut m.outs)?;
    Ok(m)
}

pub fn write(rf: &mut Romfs, pack: &Pack, rst: &mut Option<Rst>, only: Option<&BS<String>>, actors: &mut BM<String, ManifestActor>) -> Res<usize> {
    let picked: Vec<&str> = ACTORS.into_iter().filter(|a| only.is_none_or(|set| set.contains(*a))).collect();
    if picked.is_empty() {
        return Ok(0);
    }
    let n: usize = pk::write_staged(rf, pack, rst, "boulders: no size table", |rf, have, t| stage(rf, have, t, &picked))?;
    for a in picked {
        actors.insert(a.to_string(), ManifestActor { base: a.to_string(), in_place: true, layers: vec!["base".to_string()] });
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path as P, PathBuf as PB};

    use super::*;
    use crate::fight::apply::{ref_str_opt, refd_opt, resolve_ref};
    use crate::fight::standalone::{build_enemies, BuildEnemiesOpts, BuiltEnemies};
    use crate::modpack::Host;
    use crate::rsizetable;
    use crate::sarc;

    const ENEMY_MASKS: [&str; 2] = ["EnemyAttack", "EnemyAttackReceipt"];

    fn romfs_dir() -> Option<PB> {
        let p: PB = ootrr_game::test_romfs::path();
        if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped: set OOTRR_ROMFS");
            return None;
        }
        Some(p)
    }

    fn game() -> Option<Romfs> {
        romfs_dir().map(|p| Romfs::open(&p).unwrap())
    }

    fn none(_p: &str) -> Option<Vec<u8>> {
        None
    }

    fn root(es: &[Entry], path: &str) -> Node {
        Byml::parse(&es.iter().find(|e| e.name == path).unwrap_or_else(|| panic!("no {path}")).data).unwrap().root
    }

    fn list(es: &[Entry], set: &str, key: &str) -> Vec<Node> {
        let y: Node = root(es, set);
        match y.get(key).and_then(Node::as_arr) {
            Some(a) => a.to_vec(),
            None => list(es, &resolve_ref(y.get("$parent").and_then(Node::as_str).unwrap()).unwrap(), key),
        }
    }

    fn faults(es: &[Entry], actor: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for e in es {
            if e.name.starts_with(BODY_DIR) {
                let y: Node = root(es, &e.name);
                let attack: bool = y.get("ShapeName").and_then(Node::as_str).is_some_and(|s| s.ends_with("Atk"));
                if attack && y.get("LayerSensor").and_then(Node::as_str) != Some("AttackAll") {
                    out.push(format!("sensor {}", e.name));
                }
            } else if e.name.starts_with(ATTACK_DIR) {
                for r in root(es, &e.name).get("AttackParams").and_then(Node::as_arr).unwrap() {
                    if r.get("ForceOverwriteAffiliation") != Some(&Node::U32(3_418_411_509)) {
                        out.push(format!("affiliation {}", e.name));
                    }
                }
            } else if e.name.starts_with(SET_DIR) && e.data.windows(18).any(|w| w == b"EnemyAttackReceipt") {
                out.push(format!("receipt {}", e.name));
            }
        }
        let own: String = pk::actor_file(actor);
        let physics: String = refd_opt(es, &own, "Components/PhysicsRef").unwrap();
        let set: String = refd_opt(es, &physics, "ControllerSetPath").unwrap();
        for (key, field) in [("RigidBodySensorNamePathAry", "LayerSensor"), ("CColSensorNamePathAry", "LayerHitMask")] {
            for r in list(es, &set, key) {
                let file: String = r.get("FilePath").and_then(Node::as_str).and_then(resolve_ref).unwrap();
                if es.iter().any(|e| e.name == file) && ref_str_opt(es, &file, field).is_some_and(|v| ENEMY_MASKS.contains(&v.as_str())) {
                    out.push(format!("active {file}"));
                }
            }
        }
        out
    }

    fn built_pack(rf: &mut Romfs, root: &P, actor: &str) -> Vec<Entry> {
        sarc::parse(&rf.zs.decompress(&fs::read(root.join("romfs").join(pk::pack_of(actor))).unwrap()).unwrap()).unwrap()
    }

    #[test]
    fn feat_all_boulder_packs_hit_enemies_after_the_patch() {
        let Some(mut rf) = game() else { return };
        for actor in ACTORS {
            let base: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(actor)).unwrap()).unwrap();
            assert!(!faults(&base, actor).is_empty(), "{actor} already hits enemies");
            let es: Vec<Entry> = patch(&base, actor).unwrap();
            assert_eq!(faults(&es, actor), Vec::<String>::new(), "{actor}");
            assert_eq!(es.len(), base.len(), "{actor}");
            let rolling: bool = actor.contains("RollingRock");
            assert_eq!(es.iter().any(|e| e.name == ALL_RECEIPT), rolling, "{actor}");
            if rolling {
                assert_eq!(ref_str_opt(&es, ALL_RECEIPT, "LayerHitMask").as_deref(), Some("AttackAllReceipt"), "{actor}");
            }
            for (a, b) in base.iter().zip(&es).filter(|(a, _)| ![BODY_DIR, SET_DIR, ATTACK_DIR].iter().any(|d| a.name.starts_with(d)) && a.name != ENEMY_RECEIPT) {
                assert!(a.name == b.name && a.data == b.data, "{actor} changed {}", a.name);
            }
        }
    }

    #[test]
    fn feat_boulder_packs_agree_on_shared_files_and_sizes_cover_them() {
        let Some(mut rf) = game() else { return };
        let old: Rst = rsizetable::load(&mut rf).unwrap();
        let mut new: Rst = rsizetable::load(&mut rf).unwrap();
        let m: Made = stage(&mut rf, &none, &old, &ACTORS).unwrap();
        pk::sized(&mut rf, &mut new, &m).unwrap();
        assert!(new.get(ALL_RECEIPT).is_some());
        let mut seen: BM<String, Vec<u8>> = BM::new();
        for actor in ACTORS {
            let path: String = pk::pack_of(actor);
            let z: &[u8] = &m.outs.iter().find(|o| o.path == path).unwrap().z;
            let raw: Vec<u8> = rf.zs.decompress(z).unwrap();
            let size: u32 = new.get(&path).unwrap();
            assert!(size as usize >= raw.len() && size >= old.get(&path).unwrap_or(0), "{actor}");
            for e in sarc::parse(&raw).unwrap() {
                if let Some(was) = old.get(&e.name) {
                    assert!(new.get(&e.name).unwrap() >= was, "{}", e.name);
                }
                let first: &Vec<u8> = seen.entry(e.name.clone()).or_insert_with(|| e.data.clone());
                assert!(*first == e.data, "{actor} disagrees on {}", e.name);
            }
        }
    }

    #[test]
    fn feat_build_enemies_patches_boulders_with_enhanced_enemies_off_and_on() {
        let Some(romfs) = romfs_dir() else { return };
        let mut rf: Romfs = Romfs::open(&romfs).unwrap();
        for enhanced in [false, true] {
            let load: PB = std::env::temp_dir().join(format!("ootrr-boulders-{enhanced}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&load);
            fs::create_dir_all(&load).unwrap();
            let only: Vec<String> = ACTORS.iter().map(|a| a.to_string()).collect();
            let opts: BuildEnemiesOpts = BuildEnemiesOpts { enhanced, only, host: Host::Longshot, ..BuildEnemiesOpts::default() };
            let built: BuiltEnemies = build_enemies(&romfs, &load, "boulders", &opts).unwrap();
            for actor in ACTORS {
                let es: Vec<Entry> = built_pack(&mut rf, &built.root, actor);
                assert_eq!(faults(&es, actor), Vec::<String>::new(), "{actor} with enhanced enemies {enhanced}");
                assert!(built.manifest.actors.contains_key(actor), "{actor}");
            }
            let _ = fs::remove_dir_all(&load);
        }
    }
}
