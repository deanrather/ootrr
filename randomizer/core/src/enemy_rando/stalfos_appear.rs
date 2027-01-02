use crate::byml::{Byml as By, Node as Nd};
use crate::custom_enemies::pack::pack_of;
use crate::difficulty::backup::flag_row;
use crate::error::{Error as E, Res};
use crate::qol::Have as Hv;
use crate::romfs::Romfs as Rf;
use crate::sarc::{self, Entry as En};
use crate::staging::Out as Ot;
use crate::zs as zp;

pub const PACK: &str = "Pack/Actor/Enemy_Stalfos.pack.zs";
pub const PACKS: [&str; 4] = [
    PACK,
    "Pack/Actor/Enemy_Stalfos_AlwaysRespawn.pack.zs",
    "Pack/Actor/Enemy_Stalfos_ForChild.pack.zs",
    "Pack/Actor/Enemy_Stalfos_Weak.pack.zs",
];
pub const TABLE: &str = "Component/Blackboard/BlackboardParamTable/Enemy_Stalfos.engine__component__BlackboardParamTable.bgyml";
pub const COND: &str = "BSA/ConditionContainer/Enemy_Stalfos_LandBattle_Appear.game__bsa__ConditionContainer.bgyml";
pub const BOOLS: &str = "BlackboardParamBoolArray";
pub const CONDS: &str = "Conditions";
pub const EVENT_KEY: &str = "WasAppearInEvent";
pub const KEY: &str = "OotrrStalfosSkipAppear";

pub fn is_kind(kind: &str) -> bool {
    PACKS.contains(&pack_of(kind).as_str())
}

pub fn patch_table(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    let list: &mut Vec<Nd> = y.root.get_mut(BOOLS).and_then(Nd::as_arr_mut).ok_or(E::Format("stalfos appear: the blackboard has no bool list"))?;
    if list.iter().any(|r| r.get("BBKey").and_then(Nd::as_str) == Some(KEY)) {
        return Err(E::Format("stalfos appear: the blackboard already has the skip-appear key"));
    }
    list.push(flag_row(KEY, false));
    let out: Vec<u8> = y.write()?;
    if By::parse(&out)?.root != y.root {
        return Err(E::Format("stalfos appear: the blackboard did not read back"));
    }
    Ok(out)
}

pub fn patch_cond(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    let list: &mut Vec<Nd> = y.root.get_mut(CONDS).and_then(Nd::as_arr_mut).ok_or(E::Format("stalfos appear: the condition container has no Conditions list"))?;
    if list.iter().any(|r| r.get("Key").and_then(Nd::as_str) == Some(KEY)) {
        return Err(E::Format("stalfos appear: the condition container already has the skip-appear check"));
    }
    let template: Nd = list
        .iter()
        .find(|r| r.get("Key").and_then(Nd::as_str) == Some(EVENT_KEY))
        .cloned()
        .ok_or(E::Format("stalfos appear: the condition container is missing WasAppearInEvent"))?;
    let mut check: Nd = template;
    if !check.set("Key", Nd::Str(KEY.to_string())) {
        return Err(E::Format("stalfos appear: the WasAppearInEvent condition is not a map"));
    }
    list.push(check);
    let out: Vec<u8> = y.write()?;
    if By::parse(&out)?.root != y.root {
        return Err(E::Format("stalfos appear: the condition container did not read back"));
    }
    Ok(out)
}

pub fn patch_entries(es: &mut [En]) -> Res<()> {
    let mut done: usize = 0;
    for e in es.iter_mut() {
        if e.name == TABLE {
            e.data = patch_table(&e.data)?;
            done += 1;
        } else if e.name == COND {
            e.data = patch_cond(&e.data)?;
            done += 1;
        }
    }
    if done != 2 {
        return Err(E::Format("stalfos appear: the stalfos pack is missing its blackboard or appear condition"));
    }
    Ok(())
}

pub fn done(rf: &mut Rf, have: Hv) -> Res<bool> {
    let z: Vec<u8> = match have(PACK) {
        Some(b) => b,
        None => return Ok(false),
    };
    let es: Vec<En> = sarc::parse(&rf.zs.decompress(&z)?)?;
    let t: &En = es.iter().find(|e| e.name == TABLE).ok_or(E::Format("stalfos appear: the stalfos pack is missing its blackboard"))?;
    let y: By = By::parse(&t.data)?;
    Ok(y.root.get(BOOLS).and_then(Nd::as_arr).is_some_and(|l| l.iter().any(|r| r.get("BBKey").and_then(Nd::as_str) == Some(KEY))))
}

pub fn stage_one(rf: &mut Rf, have: Hv, p: &str) -> Res<Ot> {
    let z: Vec<u8> = match have(p) {
        Some(b) => b,
        None => rf.read(p)?,
    };
    let raw: Vec<u8> = rf.zs.decompress(&z)?;
    let mut es: Vec<En> = sarc::parse(&raw)?;
    patch_entries(&mut es)?;
    let out: Vec<u8> = sarc::write(&es)?;
    Ok(Ot { path: p.to_string(), old: raw.len(), new: out.len(), z: zp::compress_raw(&out, zp::dict_of(&z))? })
}

pub fn stage(rf: &mut Rf, have: Hv) -> Res<Vec<Ot>> {
    let mut outs: Vec<Ot> = Vec::new();
    for p in PACKS {
        outs.push(stage_one(rf, have, p)?);
    }
    Ok(outs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enemy_rando::data as ed;
    use std::collections::BTreeSet;

    fn dump() -> Option<std::path::PathBuf> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from)?;
        if p.is_dir() { Some(p) } else { None }
    }

    fn none(_p: &str) -> Option<Vec<u8>> {
        None
    }

    #[test]
    fn is_kind_matches_only_the_four_stalfos_variants() {
        let d: &ed::Data = ed::data().unwrap();
        let fighters: BTreeSet<String> = d
            .kinds
            .values()
            .filter(|k| k.family == "Stalfos" && k.kind_type != ed::KindType::Other && !k.id.ends_with("_Dictionary"))
            .map(|k| pack_of(&k.id))
            .collect();
        assert_eq!(fighters, PACKS.iter().map(|p| p.to_string()).collect::<BTreeSet<String>>());
        for k in d.kinds.keys() {
            assert_eq!(is_kind(k), fighters.contains(&pack_of(k)), "{k}");
        }
        for k in ["Enemy_Stalfos_Dictionary", "Enemy_Stalfos_Haribote", "Enemy_Dinolfos", "Enemy_Keese"] {
            assert!(!is_kind(k), "{k}");
        }
    }

    #[test]
    fn staging_patches_all_four_stalfos_packs_identically_and_refuses_double_patch() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Rf = Rf::open(&root).unwrap();
        let outs: Vec<Ot> = stage(&mut rf, &none).unwrap();
        assert_eq!(outs.iter().map(|o| o.path.as_str()).collect::<Vec<&str>>(), PACKS.to_vec());
        let mut first_table: Option<Vec<u8>> = None;
        let mut first_cond: Option<Vec<u8>> = None;
        for o in &outs {
            let was: Vec<En> = sarc::parse(&rf.read_zs(&o.path).unwrap()).unwrap();
            let now: Vec<En> = sarc::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            let changed: Vec<&str> = now.iter().filter(|e| sarc::get(&was, &e.name).is_none_or(|w| w.data != e.data)).map(|e| e.name.as_str()).collect();
            assert_eq!(changed.len(), 2, "{}", o.path);
            assert!(changed.contains(&TABLE) && changed.contains(&COND), "{}", o.path);
            let t_bytes: &Vec<u8> = &sarc::get(&now, TABLE).unwrap().data;
            let c_bytes: &Vec<u8> = &sarc::get(&now, COND).unwrap().data;
            match &first_table {
                None => first_table = Some(t_bytes.clone()),
                Some(prev) => assert_eq!(prev, t_bytes, "table differs in {}", o.path),
            }
            match &first_cond {
                None => first_cond = Some(c_bytes.clone()),
                Some(prev) => assert_eq!(prev, c_bytes, "cond differs in {}", o.path),
            }
            let t: By = By::parse(t_bytes).unwrap();
            let rows: &[Nd] = t.root.get(BOOLS).unwrap().as_arr().unwrap();
            assert_eq!(rows.last(), Some(&flag_row(KEY, false)));
            let c: By = By::parse(c_bytes).unwrap();
            let conds: &[Nd] = c.root.get(CONDS).unwrap().as_arr().unwrap();
            assert_eq!(conds.len(), 3);
            let ev: &Nd = conds.iter().find(|r| r.get("Key").and_then(Nd::as_str) == Some(EVENT_KEY)).unwrap();
            let skip: &Nd = conds.iter().find(|r| r.get("Key").and_then(Nd::as_str) == Some(KEY)).unwrap();
            assert_eq!(skip.get("$type"), ev.get("$type"));
            assert_eq!(skip.get("DefineNameHash"), ev.get("DefineNameHash"));
            assert_eq!(skip.get("Logic"), ev.get("Logic"));
            assert_eq!(skip.get("LogicSuffix"), ev.get("LogicSuffix"));
            assert_eq!(skip.get("Value"), ev.get("Value"));
        }
        let patched_pack: Vec<u8> = outs[0].z.clone();
        assert!(done(&mut rf, &|p| (p == PACK).then(|| patched_pack.clone())).unwrap());
        assert!(!done(&mut rf, &none).unwrap());
        let mut again: Vec<En> = sarc::parse(&rf.zs.decompress(&patched_pack).unwrap()).unwrap();
        assert!(patch_entries(&mut again).is_err());
        let mut other: Vec<En> = sarc::parse(&rf.read_zs("Pack/Actor/Enemy_Keese.pack.zs").unwrap()).unwrap();
        assert!(patch_entries(&mut other).is_err());
    }
}
