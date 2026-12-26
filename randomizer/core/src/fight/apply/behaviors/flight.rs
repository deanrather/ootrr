use super::chains::unbusy;
use super::feints::{counter, timed};
use super::poe::add_modc;
use super::steer::{bank_to_target, f32_le, live_target, private_leaf, VEC3};
use super::*;

const CALC_RETREAT: &str = "QueryKeeseCalcTargetPosAfterAttack";
const RETREAT_HEIGHT: f32 = 3.0;
const RETREAT_WALL_MARGIN: f32 = 1.0;
const PICK_SPEED: &str = "QuerySelectF32ByBool";
const SET_SPEED: &str = "ExecutePhysicsCctSetForwardSpeedMps";

pub(super) struct Retreat {
    pub speed: f32,
    pub distance: f32,
    pub frames: i32,
}

pub(super) struct Orbit {
    pub module: String,
    pub pose: String,
    pub frames: i32,
}

fn capped(a: &mut Ainb, seed: &str, frames: i32, step: usize) -> Res<usize> {
    let cap: usize = a.add_node(&counter(&format!("{seed} timer"), frames as f32))?;
    let free: usize = a.add_node(&unbusy(&format!("{seed} unbusy"), step))?;
    a.add_node(&timed(&format!("{seed} timed"), &[cap, free]))
}

pub(super) fn can_retreat(a: &Ainb, step: usize) -> bool {
    a.params[step].group(2).is_empty()
        && a.prop_f32(step, "SpeedMps").is_some()
        && a.find_in(step, BOOL, "IsUseOverrideTargetPos").is_some()
        && a.find_in(step, VEC3, "OverrideTargetPos").is_some()
}

pub(super) fn retreat_step(a: &mut Ainb, step: usize, seed: &str, r: &Retreat) -> Res<usize> {
    let target: usize = live_target(a, &format!("{seed} target"))?;
    let away: usize = a.add_node(
        &super::steer::query(CALC_RETREAT, &format!("{seed} destination"))
            .prop(1, "IsEnableCeilingCheck ", hook::flag(true))
            .prop(1, "IsOverwriteHeight", hook::flag(true))
            .prop(1, "OutputOnlyOnEnter", hook::flag(true))
            .prop(2, "OverwriteHeight", f32_le(RETREAT_HEIGHT))
            .constant(2, "CheckDistanceToTarget", f32_le(r.distance))
            .constant(2, "PermissionDistanceToTarget", f32_le(r.distance))
            .constant(2, "WallMargin", f32_le(RETREAT_WALL_MARGIN))
            .idle(VEC3, "BattleTargetPos", vec![0; 12])
            .spare(VEC3, "TargetPos"),
    )?;
    a.feed(away, VEC3, "BattleTargetPos", target, "LastUpdatedPos")?;
    let fly: usize = private_leaf(a, step, &format!("{seed} flight"))?;
    a.pin_prop_f32(fly, "SpeedMps", r.speed)?;
    a.force_bool(fly, "IsUseOverrideTargetPos", true)?;
    a.feed(fly, VEC3, "OverrideTargetPos", away, "TargetPos")?;
    capped(a, seed, r.frames, fly)
}

fn patch_orbit(a: &mut Ainb, seed: &str, speed: f32) -> Res<bool> {
    let picks: Vec<usize> = a.find_els(PICK_SPEED);
    let drives: Vec<usize> = a.find_els(SET_SPEED);
    let (&[pick], &[drive]) = (picks.as_slice(), drives.as_slice()) else {
        return Ok(false);
    };
    let (par, _): (usize, usize) = a.parent_of(drive)?;
    if a.el_type(par) != hook::PARALLEL {
        return Ok(false);
    }
    a.force_f32(pick, "B", speed)?;
    let bank: usize = bank_to_target(a, seed)?;
    let first: Plug = a.params[par].group(2).first().cloned().ok_or(E::Format("The orbit module has an empty movement node"))?;
    let end: usize = a.params[par].group(2).len();
    a.params[par].add_plug(2, end, Plug { a: bank as u32, b: first.b, extra: vec![0; first.extra.len()] })?;
    Ok(true)
}

pub(super) fn orbit_module(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, module: &str, tag: &str, speed: f32) -> Result<Option<String>, Fail> {
    copy_module(es, rf, n, st, module, tag, |a| patch_orbit(a, &format!("{} orbit {tag}", n.enemy), speed))
}

pub(super) fn copy_module(
    es: &[Entry],
    rf: &mut Romfs,
    n: &Names,
    st: &mut State,
    module: &str,
    tag: &str,
    patch: impl FnOnce(&mut Ainb) -> Res<bool>,
) -> Result<Option<String>, Fail> {
    let old: String = format!("{AI_DIR}{module}.ainb");
    let mut a: Ainb = match st.ainbs.get(&old) {
        Some((_, a)) => a.clone(),
        None => match es.iter().find(|e| e.name == old) {
            Some(e) => Ainb::parse(&e.data)?,
            None => {
                let global: Vec<Entry> = read_global(rf, st)?;
                let Some(e) = global.iter().find(|e| e.name == old) else {
                    return Ok(None);
                };
                st.add_peer(e.name.clone(), e.data.len());
                Ainb::parse(&e.data)?
            }
        },
    };
    if !patch(&mut a)? {
        return Ok(None);
    }
    let own: String = n.ainb_new(&old);
    let (head, rest): (&str, &str) = file(&own).split_once('.').ok_or(E::Format("The copied module has no file ending"))?;
    let path: String = format!("{AI_DIR}{head}_{tag}.{rest}");
    if st.ainbs.contains_key(&path) || es.iter().any(|e| e.name == path) {
        return Ok(None);
    }
    st.ainbs.insert(path.clone(), (path.clone(), a));
    Ok(Some(path))
}

pub(super) fn orbit_step(a: &mut Ainb, step: usize, seed: &str, o: &Orbit) -> Res<usize> {
    let circle: usize = private_leaf(a, step, &format!("{seed} flight"))?;
    rename(a, circle, stem(&o.module));
    a.set_prop_str(circle, "ASCommand", &o.pose)?;
    if !files(a).contains(&file(&o.module)) {
        add_modc(a, file(&o.module))?;
    }
    capped(a, seed, o.frames, circle)
}

const RELIGHT_PERC: &str = "AI/Keese.PerceptionSetTargetBurningCandleStick.module.ainb";
const KEESE_BRAIN_BATTLE: &str = "AI/Keese.brain.battle.module.ainb";
const KEESE_METAMORPHOSE: &str = "AI/Keese.action.metamorphose.module.ainb";
const KEESE_TURN_ATTACK: &str = "AI/Enemy_Keese_TurnMoveAndAttack.actionseq.root.ainb";
const CANDLE_FILTER: &str = "QueryKeesePerceptionFilterIsTargetPosSafeSurrounding";
const HEIGHT_FILTER: &str = "QueryPerceptionFilterConditionUnderHeight";
const COMMON_MOVE: &str = "Common.action.movement.module";
const RANGE_ANTI_CHATTER: &str = "SelectorRangeAntiChattering";
const ATK_PERMISSION: &str = "SelectorGameBalanceAttackPermission";
const SET_BB_F32: &str = "ExecuteBlackboardSetF32";
const FRAME_COUNTER_SEL: &str = "SelectorGenericFrameCounter";

pub(super) const RELIGHT_CARD: BehaviorCardDef = BehaviorCardDef {
    id: "keese_relight_from_fire",
    name: "Relight From Any Fire Source",
    summary: "Allow an extinguished Fire Keese to target any burning actor (including lit Fire Keese allies and torches) to relight via Metamorphose.",
    params: &[
        ParamDef { key: "approach_speed", title: "Approach speed", unit: Unit::MS, ty: Type::F32, default: ParamDefault::F32(5.5), tried: Tried::No, choices: &[], note: "Flight speed in m/s when flying toward a burning ally or torch to relight." },
        ParamDef { key: "reach_distance", title: "Relight distance", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(1.2), tried: Tried::No, choices: &[], note: "Distance in metres to trigger relight on reaching the burning target." },
        ParamDef { key: "rescan_frames", title: "Rescan interval", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(30.0), tried: Tried::No, choices: &[], note: "Frames between re-scanning for a burning ally or fire source while unlit." },
    ],
    heap_extra: 0,
};

pub(super) const KEEP_ENGAGED_CARD: BehaviorCardDef = BehaviorCardDef {
    id: "keep_engaged",
    name: "Keep Engaged (Anti-Flee)",
    summary: "Widen battle leash, home-return distance, and brain battle disengage range so flying enemies circle and re-engage instead of fleeing the fight.",
    params: &[
        ParamDef { key: "keep_battle_distance", title: "Keep battle distance", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(45.0), tried: Tried::No, choices: &[], note: "EnemyCommonParam.KeepBattleDistance in metres." },
        ParamDef { key: "return_to_home_distance", title: "Return to home distance", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(35.0), tried: Tried::No, choices: &[], note: "KeeseParam.ReturnToHomeDistance in metres." },
        ParamDef { key: "battle_range", title: "Battle disengage range", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(35.0), tried: Tried::No, choices: &[], note: "SelectorRangeAntiChattering Range in Keese.brain.battle.module." },
    ],
    heap_extra: 0,
};

pub(super) const SWARM_CARD: BehaviorCardDef = BehaviorCardDef {
    id: "swarm_attack",
    name: "Swarm Simultaneous Attack",
    summary: "Raise AttackPermissionLimit and shorten post-attack air wander cooldowns so packs of flying enemies swoop at once.",
    params: &[
        ParamDef { key: "attack_permission_limit", title: "Attack permission limit", unit: Unit::None, ty: Type::S32, default: ParamDefault::S32(20), tried: Tried::No, choices: &[], note: "Max simultaneous attackers granted permission." },
        ParamDef { key: "attack_interval_ratio", title: "Attack interval ratio", unit: Unit::None, ty: Type::F32, default: ParamDefault::F32(0.25), tried: Tried::No, choices: &[], note: "Multiplier on AttackInterval in SelectorGameBalanceAttackPermission." },
        ParamDef { key: "after_attack_wander_frames", title: "After-attack wander", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(60.0), tried: Tried::No, choices: &[], note: "IsForceTurnMoveTime frames after an attack (vanilla 300)." },
        ParamDef { key: "default_wander_frames", title: "Default wander", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(30.0), tried: Tried::No, choices: &[], note: "Default IsForceTurnMoveTime frames (vanilla 120)." },
    ],
    heap_extra: 0,
};

pub(super) fn apply_relight_from_fire(
    es: &[Entry],
    n: &Names,
    st: &mut State,
    at: usize,
    values: &[(String, J)],
) -> Result<(), Fail> {
    let speed: f32 = param_f32(&RELIGHT_CARD, values, "approach_speed", at)?;
    let reach: f32 = param_f32(&RELIGHT_CARD, values, "reach_distance", at)?;
    let rescan: f32 = param_f32(&RELIGHT_CARD, values, "rescan_frames", at)?;
    let refuse = |why: String| Refusal::new(Kind::Graph, format!("{}: {why}", n.enemy)).at_change(at).at_card(RELIGHT_CARD.id);
    if !es.iter().any(|e| e.name == RELIGHT_PERC) {
        return Err(refuse(format!("missing {RELIGHT_PERC}")).into());
    }
    let perc_new: String = st.ensure_ainb(es, n, RELIGHT_PERC)?;
    {
        let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(RELIGHT_PERC).ok_or(E::Format("Missing relight perception graph"))?;
        for idx in a.find_els(CANDLE_FILTER) {
            a.force_bool(idx, "IsActive", false)?;
        }
        for idx in a.find_els(HEIGHT_FILTER) {
            a.force_bool(idx, "IsActive", false)?;
        }
    }
    st.repoint_ainb(es, n, RELIGHT_PERC, &perc_new, &mut BS::new())?;

    if es.iter().any(|e| e.name == KEESE_BRAIN_BATTLE) {
        let brain_new: String = st.ensure_ainb(es, n, KEESE_BRAIN_BATTLE)?;
        {
            let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(KEESE_BRAIN_BATTLE).ok_or(E::Format("Missing brain battle graph"))?;
            for idx in a.find_els(FRAME_COUNTER_SEL) {
                if let Some(cur) = a.prop_f32(idx, "CountFrames")
                    && (cur - 180.0).abs() < 0.5
                {
                    a.set_prop_f32(idx, "CountFrames", rescan)?;
                }
            }
        }
        st.repoint_ainb(es, n, KEESE_BRAIN_BATTLE, &brain_new, &mut BS::new())?;
    }

    if es.iter().any(|e| e.name == KEESE_METAMORPHOSE) {
        let meta_new: String = st.ensure_ainb(es, n, KEESE_METAMORPHOSE)?;
        {
            let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(KEESE_METAMORPHOSE).ok_or(E::Format("Missing metamorphose graph"))?;
            if let Some(&mv) = a.find_els(COMMON_MOVE).first() {
                a.pin_prop_f32(mv, "SpeedMps", speed)?;
                a.pin_prop_f32(mv, "DistanceSuccess", reach)?;
            }
        }
        st.repoint_ainb(es, n, KEESE_METAMORPHOSE, &meta_new, &mut BS::new())?;
    }
    Ok(())
}

fn find_gpt_member(es: &[Entry], n: &Names, key: &str) -> Option<String> {
    let actor: String = pk::actor_file(&n.base);
    let gpt: String = refd_opt(es, &actor, "Components/GameParameterTableRef")?;
    let path: String = format!("Components/{key}");
    if let Some(found) = refd_opt(es, &gpt, &path) {
        return Some(found);
    }
    let parent: String = refd_opt(es, &gpt, "$parent")?;
    refd_opt(es, &parent, &path)
}

pub(super) fn apply_keep_engaged(
    es: &[Entry],
    n: &Names,
    st: &mut State,
    at: usize,
    values: &[(String, J)],
) -> Result<(), Fail> {
    let keep_dist: f32 = param_f32(&KEEP_ENGAGED_CARD, values, "keep_battle_distance", at)?;
    let home_dist: f32 = param_f32(&KEEP_ENGAGED_CARD, values, "return_to_home_distance", at)?;
    let battle_range: f32 = param_f32(&KEEP_ENGAGED_CARD, values, "battle_range", at)?;

    if let Some(ecp_old) = find_gpt_member(es, n, "EnemyCommonParam")
        && es.iter().any(|e| e.name == ecp_old)
    {
        let ecp_new: String = st.ensure_byml(es, &ecp_old, n.new(&ecp_old))?;
        if let Some((_, by)) = st.bymls.get_mut(&ecp_old) {
            by.root.set("KeepBattleDistance", Nd::F32(keep_dist));
        }
        st.repoint_bgyml(es, n, &ecp_old, &ecp_new)?;
    }

    if let Some(kp_old) = find_gpt_member(es, n, "KeeseParam")
        && es.iter().any(|e| e.name == kp_old)
    {
        let kp_new: String = st.ensure_byml(es, &kp_old, n.new(&kp_old))?;
        if let Some((_, by)) = st.bymls.get_mut(&kp_old) {
            by.root.set("ReturnToHomeDistance", Nd::F32(home_dist));
        }
        st.repoint_bgyml(es, n, &kp_old, &kp_new)?;
    }

    if es.iter().any(|e| e.name == KEESE_BRAIN_BATTLE) {
        let brain_new: String = st.ensure_ainb(es, n, KEESE_BRAIN_BATTLE)?;
        {
            let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(KEESE_BRAIN_BATTLE).ok_or(E::Format("Missing brain battle graph"))?;
            for idx in a.find_els(RANGE_ANTI_CHATTER) {
                a.force_f32(idx, "Range", battle_range)?;
            }
        }
        st.repoint_ainb(es, n, KEESE_BRAIN_BATTLE, &brain_new, &mut BS::new())?;
    }
    Ok(())
}

pub(super) fn apply_swarm_attack(
    es: &[Entry],
    rf: &mut Romfs,
    n: &Names,
    st: &mut State,
    at: usize,
    values: &[(String, J)],
) -> Result<(), Fail> {
    let limit: i32 = param_s32(&SWARM_CARD, values, "attack_permission_limit", at)?;
    let ratio: f32 = param_f32(&SWARM_CARD, values, "attack_interval_ratio", at)?;
    let after_frames: f32 = param_f32(&SWARM_CARD, values, "after_attack_wander_frames", at)?;
    let default_frames: f32 = param_f32(&SWARM_CARD, values, "default_wander_frames", at)?;
    let refuse = |why: String| Refusal::new(Kind::Graph, format!("{}: {why}", n.enemy)).at_change(at).at_card(SWARM_CARD.id);

    let seq_new: String = if st.ainbs.contains_key(KEESE_TURN_ATTACK) {
        st.ainbs.get(KEESE_TURN_ATTACK).map(|(p, _)| p.clone()).ok_or(E::Format("Missing swarm seq"))?
    } else if es.iter().any(|e| e.name == KEESE_TURN_ATTACK) {
        let np: String = st.ensure_ainb(es, n, KEESE_TURN_ATTACK)?;
        st.repoint_ainb(es, n, KEESE_TURN_ATTACK, &np, &mut BS::new())?;
        np
    } else {
        let global: Vec<Entry> = read_global(rf, st)?;
        let Some(e) = global.iter().find(|e| e.name == KEESE_TURN_ATTACK) else {
            return Err(refuse(format!("missing {KEESE_TURN_ATTACK}")).into());
        };
        st.add_peer(e.name.clone(), e.data.len());
        let a: Ainb = Ainb::parse(&e.data)?;
        let np: String = n.ainb_new(KEESE_TURN_ATTACK);
        st.ainbs.insert(KEESE_TURN_ATTACK.to_string(), (np.clone(), a));
        st.repoint_ainb(es, n, KEESE_TURN_ATTACK, &np, &mut BS::new())?;
        np
    };
    let _: String = seq_new;
    let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(KEESE_TURN_ATTACK).ok_or(E::Format("Missing swarm attack graph"))?;
    let perms: Vec<usize> = a.find_els(ATK_PERMISSION);
    if perms.is_empty() {
        return Err(refuse(format!("no {ATK_PERMISSION} in {KEESE_TURN_ATTACK}")).into());
    }
    for idx in perms {
        a.force_s32(idx, "AttackPermissionLimit", limit)?;
        a.force_f32(idx, "AttackIntervalRatio", ratio)?;
    }
    for idx in a.find_els(SET_BB_F32) {
        if a.prop_str(idx, "BlackboardKey") != Some("IsForceTurnMoveTime") {
            continue;
        }
        let Some(slot) = a.find_in(idx, 2, "F32") else {
            continue;
        };
        let Some(inp) = a.input(2, slot) else {
            continue;
        };
        let cur: f32 = f32::from_le_bytes(inp.val.try_into().unwrap_or([0; 4]));
        let next: f32 = if cur > 200.0 { after_frames } else { default_frames };
        a.force_f32(idx, "F32", next)?;
    }
    Ok(())
}
