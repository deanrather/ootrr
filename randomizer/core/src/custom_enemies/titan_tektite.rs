use super::floormaster_mini::{file, rename, repoint, stem};
use crate::ainb::graft::SEQUENTIAL;
use crate::ainb::{audit, retitle, Ainb};
use crate::byml::{Byml, Node};
use crate::custom_enemies::kit::{self, Graph};
use crate::custom_enemies::pack as pk;
use crate::error::{Error as E, Res};
use crate::modpack::Pack;
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::sarc::Entry;
use crate::staging::Out;

pub const BASE: &str = "Enemy_Tektite_Red";
pub const CLASS: &str = "Enemy_C_TitanTektite";
pub const UTILITY_SRC: &str = "AI/Enemy_Tektite_Red.utility.root.ainb";
pub const UTILITY_DST: &str = "AI/Enemy_C_TitanTektite.utility.root.ainb";
pub const DISCOVER_SRC: &str = "AI/Enemy_Tektite_Red_Discover.actionseq.root.ainb";
pub const DISCOVER_DST: &str = "AI/Enemy_C_TitanTektite_Discover.actionseq.root.ainb";
pub const ACTIONSEQ_SRC: &str = "AI/Enemy_Tektite_Red.actionseq.root.ainb";
pub const ACTIONSEQ_DST: &str = "AI/Enemy_C_TitanTektite.actionseq.root.ainb";
pub const ACTION_ROOT_SRC: &str = "AI/Enemy_Tektite_Red.action.root.ainb";
pub const ACTION_ROOT_DST: &str = "AI/Enemy_C_TitanTektite.action.root.ainb";
pub const JUMP_SRC: &str = "AI/Enemy_Tektite.action.Jump.module.ainb";
pub const JUMP_DST: &str = "AI/Enemy_C_TitanTektite.action.Jump.module.ainb";
pub const JUMP_ATK_SRC: &str = "AI/Enemy_Tektite.action.JumpAttack.module.ainb";
pub const JUMP_ATK_DST: &str = "AI/Enemy_C_TitanTektite.action.JumpAttack.module.ainb";
pub const ACTION_ASC_SRC: &str = "Game/BSA/ActionSeqContainer/Enemy_Tektite_Red.game__bsa__ActionSeqContainer.bgyml";
pub const ACTION_ASC_DST: &str = "Game/BSA/ActionSeqContainer/Enemy_C_TitanTektite.game__bsa__ActionSeqContainer.bgyml";
pub const SCHED_SRC: &str = "BSA/SchedulerParam/Enemy_Tektite_Red.game__bsa__SchedulerParam.bgyml";
pub const SCHED_DST: &str = "BSA/SchedulerParam/Enemy_C_TitanTektite.game__bsa__SchedulerParam.bgyml";

const MAX_HP: i32 = 50;
const SPAWN_HP_DELTA: i32 = -40;
const GROW_HEAL: i32 = 10;
const TIERS: [i32; 4] = [10, 20, 30, 40];
const SCALES: [f32; 5] = [0.7, 1.2, 2.0, 3.2, 4.5];
const JUMP_VALS: [f32; 5] = [1.7, 2.3, 3.1, 4.0, 5.0];
const DMG_RATES: [f32; 5] = [1.0, 1.0, 1.5, 1.5, 2.0];
const TRACK_RANGE: f32 = 45.0;
const BULGE_HALF_FRAMES: f32 = 12.0;
const GROW_COOLDOWN_FRAMES: f32 = 420.0;
const GROW_WINDUP_FRAMES: f32 = 30.0;
const GROW_TRUE_PROB: f32 = 0.28;
const GROW_FALSE_PROB: f32 = 0.72;

pub fn base_of(g: &str) -> Option<&'static str> {
    (g == CLASS).then_some(BASE)
}

pub fn placed(rf: &mut Romfs, outs: &[Out]) -> Res<Vec<&'static str>> {
    pk::placed_of(rf, outs, &[CLASS])
}

fn find<'a>(base: &'a [Entry], path: &str) -> Res<&'a Entry> {
    base.iter()
        .find(|e| e.name == path)
        .ok_or_else(|| E::Msg(format!("titan tektite: pack has no {path}")))
}

fn ain_work(path: &str) -> String {
    format!("Work/AI/Root/Enemy/{}.ain", stem(path))
}

fn build_utility(raw: &[u8]) -> Res<Vec<u8>> {
    kit::attach_parallel(raw, stem(UTILITY_DST), "tt root", |g: &mut Graph| {
        let life: usize = g.query_life("tt u life")?;
        let dmg: usize = g.is_damaged("tt u dmg")?;
        let clamp: usize = g.heal_life("tt spawn clamp", SPAWN_HP_DELTA)?;

        let t1_steady: usize = g.change_scale("tt t1 steady", SCALES[0])?;
        let t1_down: usize = g.bulge_scale("tt t1 down", SCALES[1], SCALES[0] * 0.9, SCALES[0], BULGE_HALF_FRAMES)?;
        let t1_sc: usize = g.bool_switch("tt t1 dir", 1, dmg, t1_down, t1_steady)?;
        let t1_atk: usize = g.setup_attack("tt t1 atk", DMG_RATES[0])?;
        let t1: usize = g.parallel("tt t1", 0, 0, &[t1_sc, t1_atk])?;

        let mut tiers: Vec<usize> = vec![t1];
        for idx in 1..4 {
            let up_sc: usize = g.bulge_scale(&format!("tt t{idx} up"), SCALES[idx - 1], SCALES[idx] * 1.15, SCALES[idx], BULGE_HALF_FRAMES)?;
            let flash_gl: usize = g.glow(&format!("tt t{idx} fl"), true, false)?;
            let flash_done: usize = g.dummy(&format!("tt t{idx} fl done"))?;
            let flash: usize = g.frame_counter(&format!("tt t{idx} fl fc"), BULGE_HALF_FRAMES * 2.0, false, flash_gl, flash_done)?;
            let up: usize = g.parallel(&format!("tt t{idx} up par"), 0, 0, &[up_sc, flash])?;
            let down: usize = g.bulge_scale(&format!("tt t{idx} dn"), SCALES[idx + 1], SCALES[idx] * 0.9, SCALES[idx], BULGE_HALF_FRAMES)?;
            let sc: usize = g.bool_switch(&format!("tt t{idx} dir"), 1, dmg, down, up)?;
            let atk: usize = g.setup_attack(&format!("tt t{idx} atk"), DMG_RATES[idx])?;
            tiers.push(g.parallel(&format!("tt t{idx}"), 0, 0, &[sc, atk])?);
        }

        let t5_sc: usize = g.bulge_scale("tt t5 up", SCALES[3], SCALES[4] * 1.15, SCALES[4], BULGE_HALF_FRAMES)?;
        let t5_gl: usize = g.glow("tt t5 rage", true, false)?;
        let t5_atk: usize = g.setup_attack("tt t5 atk", DMG_RATES[4])?;
        let t5: usize = g.parallel("tt t5", 0, 0, &[t5_sc, t5_gl, t5_atk])?;
        tiers.push(t5);

        let dispatch: usize = g.life_tier("tt tier", life, &TIERS, &tiers)?;
        g.sequential("tt util seq", false, &[clamp, dispatch])
    })
}

fn build_discover(raw: &[u8]) -> Res<Vec<u8>> {
    let mut g: Graph = Graph::from_base(raw)?;
    g.assert_el_type(1, SEQUENTIAL)?;
    let life: usize = g.query_life("tt disc life")?;
    let heal: usize = g.heal_life("tt disc intro", GROW_HEAL)?;
    let skip: usize = g.dummy("tt disc skip")?;
    let intro: usize = g.less_or_equal_s32("tt disc check", life, 1, TIERS[0], heal, skip)?;
    g.append_kid(1, intro, "")?;
    g.finish_retitle(stem(DISCOVER_DST))
}

fn build_actionseq(raw: &[u8]) -> Res<Vec<u8>> {
    kit::attach_parallel(raw, stem(ACTIONSEQ_DST), "tt act root", |g: &mut Graph| {
        let life: usize = g.query_life("tt act life")?;
        let dmg: usize = g.is_damaged("tt act dmg")?;
        let cooldown: usize = g.wait_frames("tt grow cd", GROW_COOLDOWN_FRAMES)?;
        let windup_as: usize = g.as_play("tt grow windup", "Finding")?;
        let windup_t: usize = g.wait_frames("tt grow wt", GROW_WINDUP_FRAMES)?;
        let windup: usize = g.parallel("tt grow wu par", 1, 0, &[windup_as, windup_t])?;
        let heal: usize = g.heal_life("tt grow heal", GROW_HEAL)?;
        let grow_seq: usize = g.sequential("tt grow seq", false, &[windup, heal])?;
        let cancel: usize = g.set_success("tt grow cancel")?;
        let grow_move: usize = g.bool_switch("tt grow int", 0, dmg, cancel, grow_seq)?;
        let no_grow: usize = g.set_success("tt grow skip")?;
        let roll: usize = g.random_branch("tt grow roll", GROW_TRUE_PROB, GROW_FALSE_PROB, grow_move, no_grow)?;
        let max_skip: usize = g.set_success("tt grow max")?;
        let gated: usize = g.less_or_equal_s32("tt grow cap", life, 1, TIERS[3], roll, max_skip)?;
        g.sequential("tt grow loop", true, &[cooldown, gated])
    })
}

fn build_jump_module(raw: &[u8], dst: &str, tag: &str, speed_node: usize, height_node: usize) -> Res<Vec<u8>> {
    let mut g: Graph = Graph::from_base(raw)?;
    g.assert_el_name(speed_node, "QueryApproachSpeed")?;
    g.assert_el_name(height_node, "QueryTektiteGetJumpHight")?;
    let life: usize = g.query_life(&format!("{tag} life"))?;
    let val: usize = g.tier_f32_query(&format!("{tag} val"), life, &TIERS, &JUMP_VALS)?;
    g.relink_f32_input(speed_node, "DesiredSpeed", val, 0)?;
    g.relink_f32_input(height_node, "JumpHight", val, 0)?;
    g.relink_f32_input(height_node, "Speed", val, 0)?;
    g.finish_retitle(stem(dst))
}

fn build_action_root(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    for (old_p, new_p) in [(JUMP_SRC, JUMP_DST), (JUMP_ATK_SRC, JUMP_ATK_DST)] {
        let ids: Vec<usize> = a.find_els(stem(old_p));
        if ids.is_empty() {
            return Err(E::Msg(format!("titan tektite: action root lacks {}", stem(old_p))));
        }
        for i in ids {
            rename(&mut a, i, stem(new_p));
        }
        repoint(&mut a, file(old_p), file(new_p))?;
    }
    retitle(&mut a, stem(ACTION_ROOT_DST));
    let bad: Vec<String> = audit(&a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("titan tektite: action root: {}", bad.join("; "))));
    }
    let out: Vec<u8> = a.write()?;
    let back: Ainb = Ainb::parse(&out)?;
    if back.write()? != out || back.params != a.params || back.ins != a.ins {
        return Err(E::Format("titan tektite: action root does not read back"));
    }
    Ok(out)
}

fn patch_action_asc(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let Node::Arr(seqs) = y.root.get_mut("ActionSeqs").ok_or(E::Format("titan tektite: ActionSeqContainer has no ActionSeqs"))? else {
        return Err(E::Format("titan tektite: ActionSeqs is not an array"));
    };
    let mut hits: usize = 0;
    for (old_p, new_p) in [(DISCOVER_SRC, DISCOVER_DST), (ACTIONSEQ_SRC, ACTIONSEQ_DST)] {
        let old_ain: String = ain_work(old_p);
        let new_ain: String = ain_work(new_p);
        for s in seqs.iter_mut() {
            if s.get("AinPath").and_then(Node::as_str) == Some(old_ain.as_str()) {
                s.set("AinPath", Node::Str(new_ain.clone()));
                hits += 1;
            }
        }
    }
    if hits < 2 {
        return Err(E::Format("titan tektite: ActionSeqContainer missing Discover or main actionseq"));
    }
    y.write()
}

fn patch_sched(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let Node::Arr(verbs) = y.root.get_mut("BrainVerbs").ok_or(E::Format("titan tektite: SchedulerParam has no BrainVerbs"))? else {
        return Err(E::Format("titan tektite: BrainVerbs is not an array"));
    };
    let old_asc: String = pk::work(ACTION_ASC_SRC);
    let new_asc: String = pk::work(ACTION_ASC_DST);
    let mut hits: usize = 0;
    for v in verbs.iter_mut() {
        if v.get("ActionSeqContainer").and_then(Node::as_str) == Some(old_asc.as_str()) {
            v.set("ActionSeqContainer", Node::Str(new_asc.clone()));
            hits += 1;
        }
    }
    if hits == 0 {
        return Err(E::Format("titan tektite: SchedulerParam missing ActionSeqContainer"));
    }
    y.write()
}

pub fn build(base: &[Entry], from: &str, class: &str) -> Res<Vec<Entry>> {
    let mut out: Vec<Entry> = base.to_vec();
    out.push(Entry { name: UTILITY_DST.to_string(), data: build_utility(&find(base, UTILITY_SRC)?.data)? });
    out.push(Entry { name: DISCOVER_DST.to_string(), data: build_discover(&find(base, DISCOVER_SRC)?.data)? });
    out.push(Entry { name: ACTIONSEQ_DST.to_string(), data: build_actionseq(&find(base, ACTIONSEQ_SRC)?.data)? });
    out.push(Entry { name: JUMP_DST.to_string(), data: build_jump_module(&find(base, JUMP_SRC)?.data, JUMP_DST, "tt jmp", 2, 37)? });
    out.push(Entry { name: JUMP_ATK_DST.to_string(), data: build_jump_module(&find(base, JUMP_ATK_SRC)?.data, JUMP_ATK_DST, "tt jatk", 1, 55)? });
    out.push(Entry { name: ACTION_ROOT_DST.to_string(), data: build_action_root(&find(base, ACTION_ROOT_SRC)?.data)? });
    out.push(Entry { name: ACTION_ASC_DST.to_string(), data: patch_action_asc(&find(base, ACTION_ASC_SRC)?.data)? });
    out.push(Entry { name: SCHED_DST.to_string(), data: patch_sched(&find(base, SCHED_SRC)?.data)? });

    let bsa_ref: (&str, String) = kit::override_bsa(&mut out, base, class, BASE, |by: &mut Byml| {
        by.root.set("UtilityAinPath", Node::Str(ain_work(UTILITY_DST)));
        by.root.set("ActionSlotMainAin", Node::Str(ain_work(ACTION_ROOT_DST)));
        by.root.set("SchedulerParamPath", Node::Str(pk::work(SCHED_DST)));
        Ok(())
    })?;
    let life_ref: (&str, String) = kit::override_life(&mut out, base, class, BASE, MAX_HP)?;
    let perc_ref: (&str, String) = kit::override_perception(&mut out, base, class, BASE, |py: &mut Byml| {
        let sight: &mut Node = py.root.get_mut("SightParam").ok_or(E::Format("titan tektite: PerceptionReceiverParam has no SightParam"))?;
        sight.set("TrackHorizontalRange", Node::F32(TRACK_RANGE));
        Ok(())
    })?;
    out.push(Entry { name: pk::actor_file(class), data: pk::actor_param_with(from, &[bsa_ref, life_ref, perc_ref])? });
    Ok(out)
}

pub fn write(rf: &mut Romfs, pk: &Pack, rst: &mut Option<Rst>, classes: &[&str]) -> Res<usize> {
    pk::write_with(rf, pk, rst, classes, base_of, build)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::show::show;
    use std::path::PathBuf as PB;

    #[test]
    fn titan_tektite_is_hand_only_and_excluded_from_random_pool() {
        let d: &crate::enemy_rando::data::Data = crate::enemy_rando::data::data().unwrap();
        assert!(!d.can_be_randomly_placed(CLASS));
        assert!(d.can_be_hand_placed(CLASS));
        assert!(!d.placeable().iter().any(|k| k.id == CLASS));
        assert!(!crate::enemy_rando::plan::eligible_kinds(d, None).iter().any(|k| k.id == CLASS));
    }

    #[test]
    fn titan_tektite_stages_and_audits_cleanly() {
        let Some(dir) = ootrr_game::test_romfs::env_os().map(PB::from) else { return };
        if !dir.is_dir() {
            return;
        }
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let rst: Rst = crate::rsizetable::load(&mut rf).unwrap();
        let m: pk::Made = pk::stage_with(&mut rf, &|_| None, &rst, &[CLASS], base_of, build).unwrap();
        let out: &Out = m.outs.iter().find(|o| o.path == pk::pack_of(CLASS)).unwrap();
        let raw: Vec<u8> = rf.zs.decompress(&out.z).unwrap();
        let es: Vec<Entry> = crate::sarc::parse(&raw).unwrap();

        for path in [UTILITY_DST, DISCOVER_DST, ACTIONSEQ_DST, JUMP_DST, JUMP_ATK_DST, ACTION_ROOT_DST] {
            let e: &Entry = es.iter().find(|e| e.name == path).unwrap();
            let a: Ainb = Ainb::parse(&e.data).unwrap();
            assert!(audit(&a).is_empty(), "{path}: {:?}", audit(&a));
        }

        let u: Ainb = Ainb::parse(&es.iter().find(|e| e.name == UTILITY_DST).unwrap().data).unwrap();
        assert_eq!(u.find_els("QueryActorLife").len(), 1);
        assert_eq!(u.find_els("OneShotLifeSetOwnLife").len(), 1);
        assert_eq!(u.find_els("ExecuteSensorHitSetupAttack").len(), 5);
        assert!(show(&u).contains("in s32 SetValue = -40"));

        let d_ain: Ainb = Ainb::parse(&es.iter().find(|e| e.name == DISCOVER_DST).unwrap().data).unwrap();
        assert_eq!(d_ain.find_els("OneShotLifeSetOwnLife").len(), 1);

        let a_ain: Ainb = Ainb::parse(&es.iter().find(|e| e.name == ACTIONSEQ_DST).unwrap().data).unwrap();
        assert_eq!(a_ain.find_els("QueryGenericGetRandomBool").len(), 1);
        assert_eq!(a_ain.find_els("QueryLifeIsExternalDamaged").len(), 1);

        let lp: Byml = Byml::parse(&es.iter().find(|e| e.name == format!("Life/LifeParameters/{CLASS}.game__life__LifeParameters.bgyml")).unwrap().data).unwrap();
        assert_eq!(lp.root.get("MaxLife"), Some(&Node::I32(MAX_HP)));

        let perc: Byml = Byml::parse(&es.iter().find(|e| e.name == format!("Component/PerceptionReceiverParam/{CLASS}.game__component__PerceptionReceiverParam.bgyml")).unwrap().data).unwrap();
        assert_eq!(perc.root.get("SightParam").and_then(|s| s.get("TrackHorizontalRange")), Some(&Node::F32(TRACK_RANGE)));
    }
}
