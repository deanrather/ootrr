use std::collections::{BTreeMap as Map, BTreeSet as Set};

use crate::ainb::{audit, Ainb};
use crate::bfevfl::{Bf, Case, Cont, Event, Flow, Kind, Val};
use crate::difficulty::enemy_bound::Row;
use crate::difficulty::gates;
use crate::enemy_rando::data as ed;
use crate::enemy_souls::souls::FLAG_PREFIX as FP;
use crate::error::{Error as E, Res};
use crate::gerudo_card::{bool_node, multi_node};
use crate::open_world::guard::{flow_mut, query_slot, retarget};
use crate::qol::Have;
use crate::romfs::Romfs;
use crate::staging::Out;
use crate::zs;

pub const AND_NODE: &str = "OperateAND";
pub const SEED: &str = "ootrr enemy shutters";
const BOOL: usize = 1;
const LOCKS: [&str; 2] = ["LockMinusZ", "LockPlusZ"];
const STEP_NODE: &str = "TriggerChallengeSetStep";
const CARPENTER_FLOW: &str = "SageOfSpirit_RescueCarpenter";
pub const CARPENTER_FILE: &str = "Event/EventFlow/SageOfSpirit_RescueCarpenter.bfevfl.zs";
const ENTER_SAFETY: &str = "EventEnterGameSafetySection";
const QUERY_BOOL: &str = "EventQueryIsGameDataBool";
const CARPENTER_THIEVES: [&str; 4] = [
    "2e80b41e9ebe9343",
    "2cdf6faa5bb18cd9",
    "ffd23a4fb97172e3",
    "be8cc954382545d3",
];

#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub gate: &'static str,
    pub module: &'static str,
    pub entry_inst: Option<&'static str>,
    pub lock: Option<&'static str>,
}

#[derive(Clone, Copy, Debug)]
pub enum SafetyTarget {
    Step(&'static str),
    Inst(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub struct SafetyTrigger {
    pub gate: &'static str,
    pub module: &'static str,
    pub target: SafetyTarget,
    pub input: &'static str,
}

const fn entry(gate: &'static str, module: &'static str, entry_inst: Option<&'static str>) -> Entry {
    Entry { gate, module, entry_inst, lock: None }
}

pub const DOORS: &[Entry] = &[
    entry("FireTemple/FireTemple_Level_Room_15_Prefab_e334", "FireTemple_Level_Room_15_Prefab_e334", None),
    entry("ForestTemple/ForestTemple_Level_Room_06_Prefab_61dc", "ForestTemple_Level_Room_06_Prefab_61dc", None),
    entry("ForestTemple/ForestTemple_Level_Room_06_Prefab_6b8c", "ForestTemple_Level_Room_06_Prefab_6b8c", None),
    entry("ForestTemple/ForestTemple_Level_Room_13_Prefab_48cb", "ForestTemple_Level_Room_13_Prefab_48cb", None),
    entry("ForestTemple/ForestTemple_Level_Room_16_Prefab_90d8", "ForestTemple_Level_Room_16_Prefab_90d8", None),
    entry("ForestTemple/ForestTemple_Level_Room_18_Prefab_d8e6", "ForestTemple_Level_Room_18_Prefab_d8e6", None),
    entry("IceCavern/IceCavern_Level_Room_04_Prefab_2b51", "IceCavern_Level_Room_04_Prefab_2b51", None),
    entry("InsideJabuJabuBelly/InsideJabuJabuBelly_Level_Room_09_Prefab_32ab", "InsideJabuJabuBelly_Level_Room_09_Prefab_32ab", None),
    entry("InsideJabuJabuBelly/InsideJabuJabuBelly_Level_Room_12_Prefab_1d03", "InsideJabuJabuBelly_Level_Room_12_Prefab_1d03", None),
    entry("ShadowTemple/ShadowTemple_Level_Room_B1F_C_Prefab_95d1", "ShadowTemple_Level_Room_B1F_C_Prefab_95d1", None),
    entry("ShadowTemple/ShadowTemple_Level_Room_B1F_D_Prefab_8ce8", "ShadowTemple_Level_Room_B1F_D_Prefab_8ce8", None),
    entry("ShadowTemple/ShadowTemple_Level_Room_B2F_B_Prefab_3238", "ShadowTemple_Level_Room_B2F_B_Prefab_3238", None),
    entry("ShadowTemple/ShadowTemple_Level_Room_B3FB4F_L_Prefab_96ae", "ShadowTemple_Level_Room_B3FB4F_L_Prefab_96ae", None),
    entry("SpiritTemple/SpiritTemple_Level_Room_23_Prefab_b55c", "SpiritTemple_Level_Room_23_Prefab_b55c", None),
    entry("SpiritTemple/SpiritTemple_Level_Room_34_Prefab_90de", "SpiritTemple_Level_Room_34_Prefab_90de", None),
    entry("BottomOfTheWell/BottomOfTheWell_Level_Room_06_Prefab_9f8c", "BottomOfTheWell_Level_Room_06_Prefab_def5", Some("DungeonSwitchShutterWithLockSet_3b94_d49e")),
    entry("DodongoCavern/DodongoCavern_Level_Room_16_Prefab_e9f3", "Gimmick_DodongoCavern_MiddleBoss02_6dee", Some("DungeonSwitchShutterLargeWithLockSet_5539_4b8b")),
    entry("DodongoCavern/Gimmick_DodongoCavern_MiddleBoss01_2807", "Gimmick_DodongoCavern_MiddleBoss01_2807", Some("DungeonSwitchShutterLargeWithLockSet_5539_d7f7")),
    entry("FireTemple/FireTemple_Level_Room_03_Prefab_df07", "FireTemple_Level_Room_03_Prefab_df07", Some("DungeonSwitchShutterWithLockSet_3b94_c262")),
    entry("GerudoTrainingGround/GerudoTrainingGround_Level_Room_01_Prefab_dd8b", "GerudoTrainingGround_Level_Room_01_Prefab_dd8b", Some("DungeonSwitchShutterWithLockSet_3b94_98a7")),
    entry("GerudoTrainingGround/GerudoTrainingGround_Level_Room_05_Prefab_0136", "GerudoTrainingGround_Level_Room_05_Prefab_0136", Some("DungeonSwitchShutterWithLockSet_3b94_9009")),
    entry("GerudoTrainingGround/GerudoTrainingGround_Level_Room_07_Prefab_13f4", "GerudoTrainingGround_Level_Room_07_Prefab_13f4", Some("DungeonSwitchShutterWithLockSet_3b94_9d29")),
    entry("Graveyard_Child/RoyalFamilyTomb_Common_eea8", "RoyalFamilyTomb_Common_eea8", Some("DungeonSwitchShutterWithLockSet_3b94_f9fd")),
    entry("InsideGanonCastle/InsideGanonCastle_Level_Room_12_Prefab_6f15", "InsideGanonCastle_Level_Room_12_Prefab_6f15", Some("DungeonSwitchShutterWithLockSet_3b94_51d5")),
    entry("InsideGanonCastle/InsideGanonCastle_Level_Room_20_Prefab_d2ed", "InsideGanonCastle_Level_Room_20_Prefab_d2ed", Some("DungeonSwitchShutterWithLockSet_3b94_7b13")),
    entry("InsideGanonCastle/InsideGanonCastle_Level_Room_22_Prefab_f5f8", "InsideGanonCastle_Level_Room_22_Prefab_f5f8", Some("DungeonSwitchShutterWithLockSet_3b94_81d8")),
    entry("InsideGanonCastle/InsideGanonCastle_Level_Room_24_Prefab_6066", "InsideGanonCastle_Level_Room_24_Prefab_6066", Some("DungeonSwitchShutterWithLockSet_3b94_fec5")),
    entry("InsideJabuJabuBelly/InsideJabuJabuBelly_Level_Room_06_Prefab_336b", "Enemy_MiddleBoss_BigOcto_Prefab_076e", Some("DungeonSwitchShutterWithLockSet_3b94_47d3")),
    entry("SpiritTemple/SpiritTemple_Level_Room_02_Prefab_7258", "SpiritTemple_Level_Room_02_Prefab_7258", Some("DungeonSwitchShutterLargeWithLockSet_5539_7907")),
    entry("SpiritTemple/SpiritTemple_Level_Room_12_Prefab_036c", "SpiritTemple_Level_Room_12_Prefab_036c", Some("DungeonSwitchShutterLargeWithChainLockSet_WithLockSet_3b76_739b")),
    entry("SpiritTemple/SpiritTemple_Level_Room_22_01_Prefab_7277", "SpiritTemple_Level_Room_22_01_Prefab_7277", Some("DungeonSwitchShutterLargeWithLockSet_5539_3f39")),
    entry("SpiritTemple/SpiritTemple_Level_Room_25_Prefab_1804", "SpiritTemple_Level_Room_25_Prefab_1804", Some("DungeonSwitchShutterLargeWithLockSet_5539_bff2")),
    entry("SpiritTemple/SpiritTemple_Level_Room_33_Prefab_b8ec", "SpiritTemple_Level_Room_33_Prefab_b8ec", Some("DungeonSwitchShutterBossWithChainLockSet_15e6_a5ae")),
    Entry { gate: "WaterTemple/WaterTemple_Level_Room_18_Prefab_944d", module: "WaterTemple_Level_Room_17_Prefab_8d7f", entry_inst: Some("DungeonSwitchShutterWithLockSet_3b94_790a"), lock: Some("LockMinusZ") },
    entry("WaterTemple/WaterTemple_Level_Room_22_Prefab_84cd", "WaterTemple_Level_Room_22_Prefab_84cd", Some("DungeonSwitchShutterWithLockSet_3b94_eb26")),
];

pub const SAFETY_TRIGGERS: &[SafetyTrigger] = &[
    SafetyTrigger { gate: "BottomOfTheWell/BottomOfTheWell_Level_Room_06_Prefab_9f8c", module: "BottomOfTheWell_Level_Room_06_Prefab_def5", target: SafetyTarget::Step("BeforeBossRoom"), input: "IsDrive" },
    SafetyTrigger { gate: "BottomOfTheWell/BottomOfTheWell_Level_Room_06_Prefab_9f8c", module: "BottomOfTheWell_Level_Room_06_Prefab_9f8c", target: SafetyTarget::Step("step04"), input: "IsDrive" },
    SafetyTrigger { gate: "InsideJabuJabuBelly/InsideJabuJabuBelly_Level_Room_06_Prefab_336b", module: "InsideJabuJabuBelly_Level_Room_06_Prefab_336b", target: SafetyTarget::Inst("EventRequestActor_c17c"), input: "EventRequestTrigger" },
    SafetyTrigger { gate: "WaterTemple/WaterTemple_Level_Room_22_Prefab_84cd", module: "WaterTemple_Level_Room_22_Prefab_84cd", target: SafetyTarget::Step("Step07_00"), input: "IsDrive" },
    SafetyTrigger { gate: "ShadowTemple/ShadowTemple_Level_Room_B3FB4F_J_Prefab_0d87", module: "ShadowTemple_Level_Room_B3FB4F_J_Prefab_0d87", target: SafetyTarget::Step("BattleOnShip"), input: "IsDrive" },
];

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

fn all_souls_node(a: &mut Ainb, souls: &[String], seed: &str) -> Res<(usize, u16)> {
    let mut nodes: Vec<(usize, u16)> = Vec::new();
    for s in souls {
        let flag: String = format!("{FP}{s}");
        let n: usize = bool_node(a, &flag, &format!("{seed} {s}"))?;
        nodes.push((n, 0));
    }
    if nodes.len() == 1 {
        Ok(nodes[0])
    } else {
        let n: usize = multi_node(a, AND_NODE, &format!("{seed} all"), &nodes)?;
        Ok((n, 1))
    }
}

pub fn wire(a: &mut Ainb, e: &Entry, souls: &[String]) -> Res<usize> {
    if souls.is_empty() {
        return Ok(0);
    }
    let el: usize = find_shutter(a, e)?;
    let all: (usize, u16) = all_souls_node(a, souls, &format!("{SEED} {}", e.module))?;
    let mut touched: usize = 0;
    let locks: &[&str] = match e.lock {
        Some(ref l) => std::slice::from_ref(l),
        None => &LOCKS,
    };
    for &lock in locks {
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

fn find_safety_target(a: &Ainb, s: &SafetyTrigger) -> Res<usize> {
    let hits: Vec<usize> = match s.target {
        SafetyTarget::Step(step) => (0..a.els.len())
            .filter(|&i| a.el_name(i) == STEP_NODE && a.in_str(i, "StepName") == Some(step))
            .collect(),
        SafetyTarget::Inst(inst) => (0..a.els.len())
            .filter(|&i| a.prop_str(i, "InstanceName") == Some(inst))
            .collect(),
    };
    if hits.len() != 1 {
        return Err(E::Msg(format!("enemy shutters: {} has {} elements matching {:?}", s.module, hits.len(), s.target)));
    }
    Ok(hits[0])
}

fn wire_safety(a: &mut Ainb, s: &SafetyTrigger, souls: &[String]) -> Res<bool> {
    if souls.is_empty() {
        return Ok(false);
    }
    let el: usize = find_safety_target(a, s)?;
    let tag: &str = match s.target {
        SafetyTarget::Step(n) | SafetyTarget::Inst(n) => n,
    };
    let all: (usize, u16) = all_souls_node(a, souls, &format!("{SEED} safety {} {tag}", s.module))?;
    let ok: bool = gate_lock(a, el, s.input, all, &format!("{SEED} safety {} {tag} {}", s.module, s.input))?;
    if !ok {
        return Err(E::Msg(format!("enemy shutters: {} {} has no linked {}", s.module, tag, s.input)));
    }
    let bad: Vec<String> = audit(a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("enemy shutters: {} safety failed audit: {}", s.module, bad.join(", "))));
    }
    Ok(true)
}

fn thief_souls(d: &ed::Data, rows: &[Row]) -> Vec<String> {
    let mut out: Set<String> = Set::new();
    for r in rows {
        if CARPENTER_THIEVES.contains(&r.id.as_str()) {
            out.extend(r.souls(d));
        }
    }
    out.into_iter().collect()
}

fn gate_carpenter_flow(b: &mut Bf, souls: &[String]) -> Res<usize> {
    if souls.is_empty() {
        return Ok(0);
    }
    let f: &mut Flow = flow_mut(b, CARPENTER_FLOW)?;
    let targets: Vec<(usize, u16)> = (0..f.events.len())
        .filter_map(|i| match &f.events[i].kind {
            Kind::Action { next, actor, act, .. }
                if f.actors.get(usize::from(*actor)).is_some_and(|a| a.name == "GameSystemActor" && a.actions.get(usize::from(*act)).is_some_and(|x| x == ENTER_SAFETY)) =>
            {
                Some((i, *next))
            }
            _ => None,
        })
        .collect();
    if targets.is_empty() {
        return Err(E::Msg(format!("enemy shutters: {CARPENTER_FLOW} has no {ENTER_SAFETY} action")));
    }
    let slot: (u16, u16) = query_slot(f, QUERY_BOOL)?;
    for (k, (i, skip)) in targets.iter().enumerate() {
        let mut yes: u16 = crate::bfevfl::idx(*i)?;
        for (j, s) in souls.iter().enumerate().rev() {
            let sw: u16 = crate::bfevfl::idx(f.events.len())?;
            let params: Cont = Cont { items: vec![("GameDataName".to_string(), Val::Str(format!("{FP}{s}")))] };
            f.events.push(Event {
                name: format!("OotrrSoulSafety_{k}_{j}"),
                kind: Kind::Switch {
                    actor: slot.0,
                    query: slot.1,
                    cases: vec![Case { val: 0, ev: yes }, Case { val: 1, ev: *skip }],
                    params: Some(params),
                },
            });
            yes = sw;
        }
        retarget(f, crate::bfevfl::idx(*i)?, yes);
    }
    Ok(targets.len())
}

pub fn stage(rf: &mut Romfs, have: Have, d: &ed::Data, rows: &[Row]) -> Res<(Vec<Out>, usize)> {
    let mut staged: Map<String, (usize, Vec<u8>)> = Map::new();
    let mut doors: usize = 0;
    for e in DOORS {
        let souls: Vec<String> = souls_of(d, rows, e.gate);
        if souls.is_empty() {
            continue;
        }
        let path: String = format!("Logic/{}.logic.module.ainb", e.module);
        let (old, cur): (usize, Vec<u8>) = match staged.remove(&path) {
            Some(pair) => pair,
            None => {
                let raw: Vec<u8> = match have(&path) {
                    Some(b) => b,
                    None => rf.read(&path)?,
                };
                (raw.len(), raw)
            }
        };
        let mut a: Ainb = Ainb::parse(&cur)?;
        let n: usize = wire(&mut a, e, &souls)?;
        if n == 0 {
            staged.insert(path, (old, cur));
            continue;
        }
        staged.insert(path, (old, a.write()?));
        doors += 1;
    }
    for s in SAFETY_TRIGGERS {
        let souls: Vec<String> = souls_of(d, rows, s.gate);
        if souls.is_empty() {
            continue;
        }
        let path: String = format!("Logic/{}.logic.module.ainb", s.module);
        let (old, cur): (usize, Vec<u8>) = match staged.remove(&path) {
            Some(pair) => pair,
            None => {
                let raw: Vec<u8> = match have(&path) {
                    Some(b) => b,
                    None => rf.read(&path)?,
                };
                (raw.len(), raw)
            }
        };
        let mut a: Ainb = Ainb::parse(&cur)?;
        if wire_safety(&mut a, s, &souls)? {
            staged.insert(path, (old, a.write()?));
        } else {
            staged.insert(path, (old, cur));
        }
    }
    let mut outs: Vec<Out> = staged
        .into_iter()
        .map(|(path, (old, z))| Out { path, old, new: z.len(), z })
        .collect();
    let thieves: Vec<String> = thief_souls(d, rows);
    if !thieves.is_empty() {
        let (raw, dict): (Vec<u8>, Option<u32>) = gates::read_zs(rf, have, CARPENTER_FILE)?;
        let mut b: Bf = Bf::parse(&raw)?;
        if gate_carpenter_flow(&mut b, &thieves)? > 0 {
            let new: Vec<u8> = b.write_checked()?;
            let z: Vec<u8> = zs::compress_raw(&new, dict)?;
            outs.push(Out { path: CARPENTER_FILE.to_string(), old: raw.len(), new: new.len(), z });
        }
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
    fn all_35_entry_shutters_and_miniboss_safety_triggers_wire_and_pass_audit() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_TESTS=difficulty and OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let d: &ed::Data = ed::data().unwrap();
        let rows: Vec<Row> = enemy_bound::bound(d, true, &[], &[]);
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let (outs, doors): (Vec<Out>, usize) = stage(&mut rf, &none, d, &rows).unwrap();
        let expected: usize = DOORS.iter().filter(|e| !souls_of(d, &rows, e.gate).is_empty()).count();
        assert!(expected >= 32, "expected at least 32 bound entry shutters, got {expected}");
        assert_eq!(doors, expected);
        let mut ainb_count: usize = 0;
        let mut has_carpenter: bool = false;
        for o in &outs {
            if o.path.ends_with(".ainb") {
                let a: Ainb = Ainb::parse(&o.z).unwrap();
                assert!(audit(&a).is_empty(), "{}: {:?}", o.path, audit(&a));
                let s: String = String::from_utf8_lossy(&o.z).into_owned();
                assert!(s.contains(FP), "{} lacks soul flag", o.path);
                ainb_count += 1;
            } else if o.path == CARPENTER_FILE {
                let raw: Vec<u8> = rf.zs.decompress(&o.z).unwrap();
                let b: Bf = Bf::parse(&raw).unwrap();
                let f: &Flow = b.flows.iter().find(|x| x.name == CARPENTER_FLOW).unwrap();
                assert!(crate::dungeon_credit::sound(f).is_empty());
                has_carpenter = true;
            }
        }
        assert!(ainb_count >= expected + 3, "expected shutter + safety modules, got {ainb_count}");
        assert!(has_carpenter, "expected patched {CARPENTER_FILE}");
    }

    #[test]
    fn bug_miniboss_safety_steps_and_entry_shutters_require_enemy_souls() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_TESTS=difficulty and OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let d: &ed::Data = ed::data().unwrap();
        let rows: Vec<Row> = enemy_bound::bound(d, true, &[], &[]);
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let (outs, _): (Vec<Out>, usize) = stage(&mut rf, &none, d, &rows).unwrap();
        let by_path: Map<&str, &[u8]> = outs.iter().map(|o| (o.path.as_str(), o.z.as_slice())).collect();

        for s in SAFETY_TRIGGERS {
            let path: String = format!("Logic/{}.logic.module.ainb", s.module);
            let old: Ainb = Ainb::parse(&rf.read(&path).unwrap()).unwrap();
            let new: Ainb = Ainb::parse(by_path.get(path.as_str()).unwrap_or_else(|| panic!("missing {path}"))).unwrap();
            assert!(audit(&new).is_empty(), "{path}");
            let el: usize = find_safety_target(&old, s).unwrap();
            let g_old: usize = old.find_in(el, BOOL, s.input).unwrap();
            let g_new: usize = new.find_in(el, BOOL, s.input).unwrap();
            let was: crate::ainb::Input = old.input(BOOL, g_old).unwrap();
            let now: crate::ainb::Input = new.input(BOOL, g_new).unwrap();
            assert_ne!(was.src, now.src, "{path} {:?} {} was not gated", s.target, s.input);
            assert_eq!(new.el_name(now.src as usize), AND_NODE, "{path}");
        }

        let wt_path: &str = "Logic/WaterTemple_Level_Room_17_Prefab_8d7f.logic.module.ainb";
        let wt_old: Ainb = Ainb::parse(&rf.read(wt_path).unwrap()).unwrap();
        let wt_new: Ainb = Ainb::parse(by_path[wt_path]).unwrap();
        let wt_el: usize = find_shutter(&wt_old, &Entry { gate: "", module: "WaterTemple_Level_Room_17_Prefab_8d7f", entry_inst: Some("DungeonSwitchShutterWithLockSet_3b94_790a"), lock: Some("LockMinusZ") }).unwrap();
        let minus_old: i16 = wt_old.input(BOOL, wt_old.find_in(wt_el, BOOL, "LockMinusZ").unwrap()).unwrap().src;
        let minus_new: i16 = wt_new.input(BOOL, wt_new.find_in(wt_el, BOOL, "LockMinusZ").unwrap()).unwrap().src;
        let plus_old: i16 = wt_old.input(BOOL, wt_old.find_in(wt_el, BOOL, "LockPlusZ").unwrap()).unwrap().src;
        let plus_new: i16 = wt_new.input(BOOL, wt_new.find_in(wt_el, BOOL, "LockPlusZ").unwrap()).unwrap().src;
        assert_ne!(minus_old, minus_new, "WT17 LockMinusZ must be soul-gated");
        assert_eq!(plus_old, plus_new, "WT17 LockPlusZ puzzle lock must stay untouched");

        let raw_c: Vec<u8> = rf.zs.decompress(by_path[CARPENTER_FILE]).unwrap();
        let b_c: Bf = Bf::parse(&raw_c).unwrap();
        let f_c: &Flow = b_c.flows.iter().find(|x| x.name == CARPENTER_FLOW).unwrap();
        let switches: Vec<usize> = (0..f_c.events.len()).filter(|&i| f_c.events[i].name.starts_with("OotrrSoulSafety_")).collect();
        assert_eq!(switches.len(), 2, "expected 2 guarded EventEnterGameSafetySection sites in {CARPENTER_FLOW}");
    }
}
