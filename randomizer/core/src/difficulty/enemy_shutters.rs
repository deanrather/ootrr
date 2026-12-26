use std::collections::{BTreeSet as Set, HashMap as Map};

use crate::ainb::{audit, Ainb};
use crate::byml::{Byml as By, Node as Nd};
use crate::difficulty::enemy_bound::Row;
use crate::difficulty::extras::EXT;
use crate::enemy_rando::data as ed;
use crate::enemy_souls::souls::FLAG_PREFIX as FP;
use crate::error::{Error as E, Res};
use crate::gates as gs;
use crate::gerudo_card::{bool_node, multi_node};
use crate::placement::hash_of as hof;
use crate::qol::Have;
use crate::romfs::Romfs;
use crate::staging::Out;

pub const AND_NODE: &str = "OperateAND";
pub const SEED: &str = "ootrr enemy shutters";
const BOOL: usize = 1;
const LOCKS: [&str; 2] = ["LockMinusZ", "LockPlusZ"];

#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub gate: &'static str,
    pub module: &'static str,
    pub entry_inst: Option<&'static str>,
}

pub fn doors() -> Res<Vec<Entry>> {
    Ok(gs::all()?
        .iter()
        .flat_map(|(id, g)| {
            g.souls.iter().filter_map(move |s| match s {
                ed::Souls::Entry { module, instance } => Some(Entry { gate: id.as_str(), module: module.as_str(), entry_inst: instance.as_deref() }),
                ed::Souls::Exit { .. } => None,
            })
        })
        .collect())
}

pub fn souls_of(d: &ed::Data, rows: &[Row], gate: &str) -> Vec<String> {
    let Some(g) = d.gates.get(gate) else {
        return Vec::new();
    };
    let by_id: Map<&str, &Row> = rows.iter().map(|r| (r.id.as_str(), r)).collect();
    let mut out: Set<String> = Set::new();
    for w in &g.watches {
        if let Some(r) = by_id.get(w.placement.as_str()) {
            out.extend(r.souls(d));
        }
    }
    out.into_iter().collect()
}

fn find_shutter(a: &Ainb, e: &Entry) -> Res<usize> {
    match e.entry_inst {
        Some(inst) => {
            let hits: Vec<usize> = (0..a.els.len())
                .filter(|&i| a.prop_str(i, "InstanceName") == Some(inst))
                .collect();
            if hits.len() != 1 {
                return Err(E::Msg(format!("enemy shutters: {} has {} elements named {inst}", e.module, hits.len())));
            }
            Ok(hits[0])
        }
        None => {
            let hits: Vec<usize> = (0..a.els.len())
                .filter(|&i| a.el_name(i).contains("SwitchShutter"))
                .collect();
            if hits.len() != 1 {
                return Err(E::Msg(format!("enemy shutters: {} has {} SwitchShutter elements", e.module, hits.len())));
            }
            Ok(hits[0])
        }
    }
}

fn gate_lock(a: &mut Ainb, el: usize, name: &str, soul: (usize, u16), seed: &str) -> Res<bool> {
    let Some(g) = a.find_in(el, BOOL, name) else {
        return Ok(false);
    };
    let inp: crate::ainb::Input = a.input(BOOL, g).ok_or(E::Format("enemy shutters: lock input out of range"))?;
    if inp.src >= 0 {
        let old: (usize, u16) = (inp.src as usize, u16::try_from(inp.plug).map_err(|_| E::Format("enemy shutters: negative lock plug"))?);
        let and_at: usize = multi_node(a, AND_NODE, seed, &[old, soul])?;
        a.force_bool(el, name, false)?;
        a.link_bool(el, name, and_at as i16, 1)?;
        return Ok(true);
    }
    let val: u32 = if inp.val.len() >= 4 {
        u32::from_le_bytes([inp.val[0], inp.val[1], inp.val[2], inp.val[3]])
    } else {
        0
    };
    if val != 0 {
        a.link_bool(el, name, soul.0 as i16, soul.1 as i16)?;
        return Ok(true);
    }
    Ok(false)
}

pub fn wire(a: &mut Ainb, e: &Entry, souls: &[String]) -> Res<usize> {
    if souls.is_empty() {
        return Ok(0);
    }
    let el: usize = find_shutter(a, e)?;
    let mut nodes: Vec<(usize, u16)> = Vec::new();
    for s in souls {
        let flag: String = format!("{FP}{s}");
        let n: usize = bool_node(a, &flag, &format!("{SEED} {} {s}", e.module))?;
        nodes.push((n, 0));
    }
    let all: (usize, u16) = if nodes.len() == 1 {
        nodes[0]
    } else {
        let n: usize = multi_node(a, AND_NODE, &format!("{SEED} {} all", e.module), &nodes)?;
        (n, 1)
    };
    let mut touched: usize = 0;
    for lock in LOCKS {
        if gate_lock(a, el, lock, all, &format!("{SEED} {} {lock}", e.module))? {
            touched += 1;
        }
    }
    let bad: Vec<String> = audit(a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("enemy shutters: {} failed audit: {}", e.module, bad.join(", "))));
    }
    Ok(touched)
}

pub fn current_logic(rf: &mut Romfs, have: Have, map: &str, module: &str) -> Res<String> {
    let default: String = format!("Logic/{module}.logic.module.ainb");
    let dir: String = format!("Banc/{map}");
    let suffix: String = format!("_Static{EXT}");
    let want: String = format!("/{module}.logic.module.ain");
    let files: Vec<String> = rf.list(&dir)?;
    for bp in files.into_iter().filter(|f| f.ends_with(&suffix)) {
        let Some(staged_z) = have(&bp) else {
            continue;
        };
        let van_raw: Vec<u8> = rf.read_zs(&bp)?;
        let van: By = By::parse(&van_raw)?;
        let van_groups: &[Nd] = van.root.get("AiGroups").and_then(|v| v.as_arr()).unwrap_or(&[]);
        let Some(ag_hash) = van_groups.iter().find_map(|ag| {
            let logic: &str = ag.get("Logic").and_then(|v| v.as_str())?;
            logic.ends_with(&want).then(|| hof(ag)).flatten()
        }) else {
            continue;
        };
        let st_raw: Vec<u8> = rf.zs.decompress(&staged_z)?;
        let st: By = By::parse(&st_raw)?;
        let st_groups: &[Nd] = st.root.get("AiGroups").and_then(|v| v.as_arr()).unwrap_or(&[]);
        if let Some(stem) = st_groups.iter().find_map(|ag| {
            (hof(ag) == Some(ag_hash))
                .then(|| ag.get("Logic").and_then(|v| v.as_str()).and_then(|l| l.rsplit('/').next()))
                .flatten()
        }) {
            return Ok(format!("Logic/{stem}b"));
        }
    }
    Ok(default)
}

pub fn stage(rf: &mut Romfs, have: Have, d: &ed::Data, rows: &[Row]) -> Res<(Vec<Out>, usize)> {
    let mut outs: Vec<Out> = Vec::new();
    let mut doors: usize = 0;
    for e in &self::doors()? {
        let souls: Vec<String> = souls_of(d, rows, e.gate);
        if souls.is_empty() {
            continue;
        }
        let orig: String = format!("Logic/{}.logic.module.ainb", e.module);
        let path: String = match d.gates.get(e.gate) {
            Some(g) => current_logic(rf, have, &g.map, e.module)?,
            None => orig.clone(),
        };
        let raw: Vec<u8> = match have(&path) {
            Some(b) => b,
            None => rf.read(&path)?,
        };
        let mut a: Ainb = Ainb::parse(&raw)?;
        let n: usize = wire(&mut a, e, &souls)?;
        if n == 0 {
            continue;
        }
        let out: Vec<u8> = a.write()?;
        let old: usize = if path == orig { raw.len() } else { 0 };
        outs.push(Out { path, old, new: out.len(), z: out });
        doors += 1;
    }
    Ok((outs, doors))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::enemy_bound;

    fn dump() -> Option<std::path::PathBuf> {
        let w: String = std::env::var("OOTRR_TESTS").ok()?;
        if !w.split(',').any(|x| matches!(x.trim(), "difficulty" | "all")) {
            return None;
        }
        std::env::var_os("OOTRR_ROMFS").map(std::path::PathBuf::from)
    }

    #[test]
    fn the_gate_rows_name_32_entry_doors_one_per_gate_and_module() {
        let all: Vec<Entry> = super::doors().unwrap();
        let gates: Set<&str> = all.iter().map(|e| e.gate).collect();
        let modules: Set<&str> = all.iter().map(|e| e.module).collect();
        let named: usize = all.iter().filter(|e| e.entry_inst.is_some()).count();
        assert_eq!((all.len(), gates.len(), modules.len(), named), (32, 32, 32, 17));
        let moved: Vec<(&str, &str)> = all.iter().filter(|e| !e.gate.ends_with(&format!("/{}", e.module))).map(|e| (e.gate, e.module)).collect();
        assert_eq!(moved, vec![("DodongoCavern/DodongoCavern_Level_Room_16_Prefab_e9f3", "Gimmick_DodongoCavern_MiddleBoss02_6dee")]);
        assert!(all.iter().all(|e| ed::data().unwrap().gates.get(e.gate).is_some_and(|g| g.by_enemies())));
    }

    #[test]
    fn all_32_entry_shutters_wire_and_pass_audit() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_TESTS=difficulty and OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let d: &ed::Data = ed::data().unwrap();
        let rows: Vec<Row> = enemy_bound::bound(d, true, &[], &[]);
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let (outs, doors): (Vec<Out>, usize) = stage(&mut rf, &none, d, &rows).unwrap();
        let expected: usize = super::doors().unwrap().iter().filter(|e| !souls_of(d, &rows, e.gate).is_empty()).count();
        assert!(expected >= 29, "expected at least 29 bound entry shutters, got {expected}");
        assert_eq!(doors, expected);
        assert_eq!(outs.len(), expected);
        for o in &outs {
            let a: Ainb = Ainb::parse(&o.z).unwrap();
            assert!(audit(&a).is_empty(), "{}: {:?}", o.path, audit(&a));
            let s: String = String::from_utf8_lossy(&o.z).into_owned();
            assert!(s.contains(FP), "{} lacks soul flag", o.path);
        }
    }

    #[test]
    fn dead_hand_guard_repointed_shutter_graph_receives_soul_lock() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_TESTS=difficulty and OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let d: &ed::Data = ed::data().unwrap();
        let gate_id: &str = "ForestTemple/ForestTemple_Level_Room_06_Prefab_6b8c";
        let g: &ed::Gate = d.gates.get(gate_id).unwrap();
        let guard_id: &str = &g.watches[0].placement;
        let pl: &ed::Placement = d.placement(guard_id).unwrap();
        let pick: crate::enemy_rando::plan::Pick = crate::enemy_rando::plan::Pick {
            id: pl.id.clone(),
            hash: pl.hash.unwrap(),
            map: pl.map.clone(),
            from: pl.kind.clone(),
            to: crate::custom_enemies::dead_hand::MOB_CLASS.to_string(),
        };
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let written: crate::enemy_rando::write::Written = crate::enemy_rando::write::write(&mut rf, &none, &[pick.clone()]).unwrap();
        let cloned: &Out = written.outs.iter().find(|o| o.path.starts_with("Logic/Ootrr_DeadHand_")).unwrap();
        let cloned_path: String = cloned.path.clone();
        let rows: Vec<Row> = enemy_bound::bound(d, true, &[pick], &[]);
        let have = |p: &str| -> Option<Vec<u8>> { written.outs.iter().rev().find(|o| o.path == p).map(|o| o.z.clone()) };
        let (outs, _): (Vec<Out>, usize) = stage(&mut rf, &have, d, &rows).unwrap();
        let hit: &Out = outs.iter().find(|o| o.path == cloned_path).expect("expected soul lock on repointed Dead Hand graph");
        assert!(outs.iter().all(|o| o.path != "Logic/ForestTemple_Level_Room_06_Prefab_6b8c.logic.module.ainb"));
        let a: Ainb = Ainb::parse(&hit.z).unwrap();
        assert!(audit(&a).is_empty(), "{:?}", audit(&a));
        let txt: String = String::from_utf8_lossy(&hit.z).into_owned();
        let soul_name: &str = d.kind(crate::custom_enemies::dead_hand::MOB_CLASS).unwrap().soul.as_deref().unwrap();
        assert!(txt.contains(&format!("{FP}{soul_name}")), "missing {FP}{soul_name}");
    }
}
