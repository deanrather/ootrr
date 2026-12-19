use std::collections::BTreeSet as BS;

use super::{
    param_bool, param_f32, param_s32, param_str, BehaviorCardDef, ParamDef, ParamDefault,
};
use crate::ainb::build::Spec;
use crate::ainb::graft::{root as graph_root, SEQUENTIAL};
use crate::ainb::{Ainb, Plug};
use crate::byml::{Byml as By, Node as Nd};
use crate::custom_enemies::kit::{self, Graph as KitGraph};
use crate::custom_enemies::pack as pk;
use crate::custom_enemies::volvagia as vv;
use crate::custom_enemies::volvagia_die as vd;
use crate::difficulty::backup::{feed, mark, IDLE, LIFT, MAKE, MAT33, MAT34, PLACE, SPLIT, WAKE};
use crate::difficulty::hook::{both, flag, PARALLEL};
use crate::difficulty::respawn;
use crate::difficulty::spawn::OVER;
use crate::error::{Error as E, Res};
use crate::fight::apply::{
    find as find_entry, refd_opt, resolve_graph, Fail, Names, State, ACTOR_HOLDER, DEATH_PARAM,
};
use crate::fight::cards::{Tried, Type, Unit};
use crate::fight::recipe::{Graph, Kind, Refusal};
use crate::json::Json as J;
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};

pub const BOSS_CLONE_ROAM_PARAMS: &[ParamDef] = &[
    ParamDef {
        key: "battle_presentation",
        title: "Battle Presentation Param",
        unit: Unit::Text,
        ty: Type::Str,
        default: ParamDefault::Str("Component/BattlePresentationParam/EnemyCommon.game__component__BattlePresentationParam.bgyml"),
        tried: Tried::Yes,
    },
    ParamDef { key: "death_procedures_class", title: "Death Procedures Class", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::Yes },
    ParamDef { key: "blank_boss_events", title: "Blank Boss Cutscene Events", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::Yes },
    ParamDef { key: "arena_scale", title: "Arena Distance Scale", unit: Unit::Ratio, ty: Type::F32, default: ParamDefault::F32(1.0), tried: Tried::Yes },
];

pub const CUSTOM_DEATH_FLEE_DROP_PARAMS: &[ParamDef] = &[
    ParamDef { key: "flee_as", title: "Flee AS Command", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Dive"), tried: Tried::Yes },
    ParamDef { key: "flee_frames", title: "Flee Duration", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(60.0), tried: Tried::Yes },
    ParamDef { key: "hide_model", title: "Hide Model Before Death Signal", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::Yes },
    ParamDef { key: "drop_actor", title: "Sleeping Drop Actor", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Obj_Rupee_Purple"), tried: Tried::Yes },
    ParamDef { key: "holder_key", title: "Actor Holder Key", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("RupeePurple"), tried: Tried::Yes },
    ParamDef { key: "drop_rise", title: "Drop Spawn Height Offset", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(1.5), tried: Tried::Yes },
    ParamDef { key: "force_up_drop", title: "Force Upward Drop", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::Yes },
];

pub const HP_TIER_GROWTH_PARAMS: &[ParamDef] = &[
    ParamDef { key: "spawn_hp_delta", title: "Spawn HP Delta", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(-40), tried: Tried::Yes },
    ParamDef { key: "grow_heal", title: "Growth Heal Amount", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(10), tried: Tried::Yes },
    ParamDef { key: "tier_1", title: "Tier 1 Max HP", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(10), tried: Tried::Yes },
    ParamDef { key: "tier_2", title: "Tier 2 Max HP", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(20), tried: Tried::Yes },
    ParamDef { key: "tier_3", title: "Tier 3 Max HP", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(30), tried: Tried::Yes },
    ParamDef { key: "tier_4", title: "Tier 4 Max HP", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(40), tried: Tried::Yes },
    ParamDef { key: "scale_1", title: "Tier 1 Scale", unit: Unit::Ratio, ty: Type::F32, default: ParamDefault::F32(0.7), tried: Tried::Yes },
    ParamDef { key: "scale_2", title: "Tier 2 Scale", unit: Unit::Ratio, ty: Type::F32, default: ParamDefault::F32(1.2), tried: Tried::Yes },
    ParamDef { key: "scale_3", title: "Tier 3 Scale", unit: Unit::Ratio, ty: Type::F32, default: ParamDefault::F32(2.0), tried: Tried::Yes },
    ParamDef { key: "scale_4", title: "Tier 4 Scale", unit: Unit::Ratio, ty: Type::F32, default: ParamDefault::F32(3.2), tried: Tried::Yes },
    ParamDef { key: "scale_5", title: "Tier 5 Scale", unit: Unit::Ratio, ty: Type::F32, default: ParamDefault::F32(4.5), tried: Tried::Yes },
    ParamDef { key: "dmg_rate_1", title: "Tier 1 Damage Rate", unit: Unit::Ratio, ty: Type::F32, default: ParamDefault::F32(1.0), tried: Tried::Yes },
    ParamDef { key: "dmg_rate_2", title: "Tier 2 Damage Rate", unit: Unit::Ratio, ty: Type::F32, default: ParamDefault::F32(1.0), tried: Tried::Yes },
    ParamDef { key: "dmg_rate_3", title: "Tier 3 Damage Rate", unit: Unit::Ratio, ty: Type::F32, default: ParamDefault::F32(1.5), tried: Tried::Yes },
    ParamDef { key: "dmg_rate_4", title: "Tier 4 Damage Rate", unit: Unit::Ratio, ty: Type::F32, default: ParamDefault::F32(1.5), tried: Tried::Yes },
    ParamDef { key: "dmg_rate_5", title: "Tier 5 Damage Rate", unit: Unit::Ratio, ty: Type::F32, default: ParamDefault::F32(2.0), tried: Tried::Yes },
    ParamDef { key: "bulge_half_frames", title: "Bulge Half Duration", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(24.0), tried: Tried::Yes },
    ParamDef { key: "bulge_up_overshoot", title: "Bulge-Up Overshoot Ratio", unit: Unit::Ratio, ty: Type::F32, default: ParamDefault::F32(1.3), tried: Tried::Yes },
    ParamDef { key: "bulge_down_undershoot", title: "Bulge-Down Undershoot Ratio", unit: Unit::Ratio, ty: Type::F32, default: ParamDefault::F32(0.9), tried: Tried::Yes },
    ParamDef { key: "grow_cooldown_frames", title: "Growth Cooldown", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(180.0), tried: Tried::Yes },
    ParamDef { key: "grow_windup_frames", title: "Growth Windup", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(30.0), tried: Tried::Yes },
    ParamDef { key: "grow_windup_as", title: "Growth Windup AS Command", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Finding"), tried: Tried::Yes },
    ParamDef { key: "grow_true_prob", title: "Growth Roll True Weight", unit: Unit::Ratio, ty: Type::F32, default: ParamDefault::F32(0.65), tried: Tried::Yes },
    ParamDef { key: "grow_false_prob", title: "Growth Roll False Weight", unit: Unit::Ratio, ty: Type::F32, default: ParamDefault::F32(0.35), tried: Tried::Yes },
    ParamDef { key: "target_node_idx", title: "Target Query Node Index", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(11), tried: Tried::Yes },
    ParamDef { key: "target_node_out", title: "Target Query Output Index", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(2), tried: Tried::Yes },
];

pub const DISCOVER_INTRO_HEAL_PARAMS: &[ParamDef] = &[
    ParamDef { key: "seq_node_idx", title: "Discover Sequential Node Index", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(1), tried: Tried::Yes },
    ParamDef { key: "hp_threshold", title: "Max HP Threshold", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(10), tried: Tried::Yes },
    ParamDef { key: "heal_amount", title: "Intro Heal Amount", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(10), tried: Tried::Yes },
];

pub const HP_TIER_JUMP_SCALING_PARAMS: &[ParamDef] = &[
    ParamDef { key: "tier_1", title: "Tier 1 Max HP", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(10), tried: Tried::Yes },
    ParamDef { key: "tier_2", title: "Tier 2 Max HP", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(20), tried: Tried::Yes },
    ParamDef { key: "tier_3", title: "Tier 3 Max HP", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(30), tried: Tried::Yes },
    ParamDef { key: "tier_4", title: "Tier 4 Max HP", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(40), tried: Tried::Yes },
    ParamDef { key: "jump_1", title: "Tier 1 Jump Value", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(2.4), tried: Tried::Yes },
    ParamDef { key: "jump_2", title: "Tier 2 Jump Value", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(2.9), tried: Tried::Yes },
    ParamDef { key: "jump_3", title: "Tier 3 Jump Value", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(3.8), tried: Tried::Yes },
    ParamDef { key: "jump_4", title: "Tier 4 Jump Value", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(4.6), tried: Tried::Yes },
    ParamDef { key: "jump_5", title: "Tier 5 Jump Value", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(5.5), tried: Tried::Yes },
    ParamDef { key: "jump_speed_node", title: "Jump Speed Node Index", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(2), tried: Tried::Yes },
    ParamDef { key: "jump_height_node", title: "Jump Height Node Index", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(37), tried: Tried::Yes },
    ParamDef { key: "jump_atk_speed_node", title: "JumpAttack Speed Node Index", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(1), tried: Tried::Yes },
    ParamDef { key: "jump_atk_height_node", title: "JumpAttack Height Node Index", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(55), tried: Tried::Yes },
];

pub const KAMIKAZE_DETONATE_PARAMS: &[ParamDef] = &[
    ParamDef { key: "arm_distance_m", title: "Arm Distance", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(3.0), tried: Tried::Yes },
    ParamDef { key: "fuse_frames", title: "Fuse Duration", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(25.0), tried: Tried::Yes },
    ParamDef { key: "strobe_period_frames", title: "Strobe Period", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(6.0), tried: Tried::Yes },
    ParamDef { key: "poll_frames", title: "Proximity Poll Interval", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(3.0), tried: Tried::Yes },
    ParamDef { key: "bomb_donor", title: "Bomb Chemistry Donor", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(kit::BOMB_DONOR), tried: Tried::Yes },
];

fn bad_val(def: &BehaviorCardDef, at: usize, msg: impl Into<String>) -> Fail {
    Refusal::new(Kind::BadValue, msg.into()).at_change(at).at_card(def.id).into()
}

fn event_condition(n: &Nd) -> Option<Nd> {
    match n.get(vv::CONDITION)? {
        Nd::U32(v) => Some(Nd::U32(*v)),
        Nd::I32(v) => Some(Nd::I32(*v)),
        _ => None,
    }
}

pub(super) fn apply_boss_clone_roam(
    def: &BehaviorCardDef,
    base_pack: &[Entry],
    n: &Names,
    st: &mut State,
    at: usize,
    values: &[(String, J)],
) -> Result<(), Fail> {
    let battle_pres: String = param_str(def, values, "battle_presentation", at)?;
    let death_cls: String = param_str(def, values, "death_procedures_class", at)?;
    let blank_events: bool = param_bool(def, values, "blank_boss_events", at)?;
    let arena_scale: f32 = param_f32(def, values, "arena_scale", at)?;
    if !arena_scale.is_finite() || arena_scale <= 0.0 {
        return Err(bad_val(def, at, "boss_clone_roam: arena_scale must be positive and finite"));
    }

    if !battle_pres.is_empty() {
        find_entry(base_pack, &battle_pres)?;
        st.set_actor_ref("BattlePresentationRef", &battle_pres);
    }

    let death_old: String = st.resolve_and_wire_data(base_pack, n, DEATH_PARAM, at)?;
    let target_cls: &str = if death_cls.is_empty() { n.enemy.as_str() } else { death_cls.as_str() };
    let (_, dby): &mut (String, By) = st.bymls.get_mut(&death_old).ok_or(E::Format("boss_clone_roam: DeathParam missing"))?;
    dby.root.set(vv::PROCEDURES, Nd::Str(pk::work(&respawn::file(target_cls))));

    if let Some(gpt_old) = st.ensure_gpt(base_pack, n)? {
        if blank_events
            && let Some(boss_old) = refd_opt(base_pack, &gpt_old, "Components/DungeonBossCommonParam")
        {
            let boss_new: String = st.ensure_byml(base_pack, &boss_old, n.new(&boss_old))?;
            if let Some((_, gby)) = st.bymls.get_mut(&gpt_old)
                && let Some(c) = gby.root.get_mut("Components")
            {
                c.set("DungeonBossCommonParam", Nd::Str(format!("?{boss_new}")));
            }
            let (_, bby): &mut (String, By) = st.bymls.get_mut(&boss_old).ok_or(E::Format("boss_clone_roam: DungeonBossCommonParam missing"))?;
            let ev: &Nd = bby.root.get(vv::EVENTS).ok_or(E::Format("boss_clone_roam: boss parameters have no EventStartParameters"))?;
            let appear: &Nd = ev.get(vv::APPEAR).ok_or(E::Format("boss_clone_roam: boss parameters have no Appear event"))?;
            let die: &Nd = ev.get(vv::DIE).ok_or(E::Format("boss_clone_roam: boss parameters have no Die event"))?;
            let quiet: Nd = event_condition(appear).ok_or(E::Format("boss_clone_roam: Appear event has no start condition"))?;
            let loud: Nd = event_condition(die).ok_or(E::Format("boss_clone_roam: Die event has no start condition"))?;
            if quiet == loud {
                return Err(E::Format("boss_clone_roam: Appear and Die events start the same way").into());
            }
            let mut d: Nd = Nd::Map(Vec::new());
            d.set(vv::EVENT_NAME, Nd::Str(String::new()));
            d.set(vv::CONDITION, quiet);
            bby.root.set(vv::EVENTS, Nd::Map(vec![(vv::DIE.to_string(), d)]));
        }

        if let Some(volv_old) = refd_opt(base_pack, &gpt_old, "Components/DungeonBossVolvagiaParam") {
            let volv_new: String = st.ensure_byml(base_pack, &volv_old, n.new(&volv_old))?;
            if let Some((_, gby)) = st.bymls.get_mut(&gpt_old)
                && let Some(c) = gby.root.get_mut("Components")
            {
                c.set("DungeonBossVolvagiaParam", Nd::Str(format!("?{volv_new}")));
            }
            let (_, vby): &mut (String, By) = st.bymls.get_mut(&volv_old).ok_or(E::Format("boss_clone_roam: DungeonBossVolvagiaParam missing"))?;
            for k in vv::WIDE {
                let v: f32 = match vby.root.get(k) {
                    Some(Nd::F32(v)) => *v,
                    _ => return Err(E::Msg(format!("boss_clone_roam: Volvagia parameters have no {k}")).into()),
                };
                vby.root.set(k, Nd::F32(v * arena_scale));
            }
        }
    }

    Ok(())
}

fn xyz(x: f32, y: f32, z: f32) -> Vec<u8> {
    [x, y, z].iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn pool_key(a: &mut Ainb, k: &str) -> Vec<u8> {
    a.pool.add(k).to_le_bytes().to_vec()
}

fn build_flee_seq(a: &mut Ainb, as_idx: usize, flee_frames: f32, hide_model: bool) -> Res<usize> {
    let s = |n: &str| -> String { format!("{} flee {n}", vd::SEED) };
    let wait: usize = a.add_node(
        &Spec::node(vd::COUNTER, &s("wait"))
            .prop(0, "ResultBeforeFinish", 0i32.to_le_bytes().to_vec())
            .prop(0, "ResultOnFinish", 2i32.to_le_bytes().to_vec())
            .prop(2, "BaseFrameTime", flee_frames.to_le_bytes().to_vec())
            .prop(2, "RandomTimeMax", 0.0f32.to_le_bytes().to_vec())
            .spare(2, "ElapsedFrameTime")
            .spare(2, "PercentComplete")
            .spare(2, "RemainingFrameTime"),
    )?;
    let hide: Option<usize> = if hide_model {
        Some(a.add_node(
            &Spec::node(vd::VISIBLE, &s("hide"))
                .prop(1, "ExecuteEveryFrame", flag(false))
                .idle(1, "IsVisible", flag(false)),
        )?)
    } else {
        None
    };
    let signal: usize = a.add_node(&Spec::node(vd::SIGNAL, &s("signal")))?;
    let done: usize = a.add_node(&Spec::node(IDLE, &s("done")))?;
    let seq_seed: String = s("seq");
    let mut seq: Spec = Spec::composite(SEQUENTIAL, &seq_seed)
        .prop(0, "BusyPolicy", 2i32.to_le_bytes().to_vec())
        .prop(0, "NumLoop", 0i32.to_le_bytes().to_vec())
        .prop(0, "PlayPolicy", 0i32.to_le_bytes().to_vec())
        .prop(0, "ResultPolicy", 0i32.to_le_bytes().to_vec())
        .prop(1, "IsDelayJudge", flag(false))
        .prop(1, "IsLoop", flag(false))
        .prop(1, "IsUpdateNextInFrame", flag(true))
        .kid(as_idx, "")
        .kid(wait, "");
    if let Some(h) = hide {
        seq = seq.kid(h, "");
    }
    seq = seq.kid(signal, "").kid(done, "");
    a.add_node(&seq)
}

fn build_wake_drop_nodes(a: &mut Ainb, holder_key: &str, drop_rise: f32, force_up_drop: bool) -> Res<usize> {
    let s = |n: &str| -> String { format!("{} rupee {n}", vd::SEED) };
    let k: Vec<u8> = pool_key(a, holder_key);
    let place: usize = a.add_node(&Spec::query(PLACE, &s("place")).out_ptr("Mat34F", MAT34))?;
    let split: usize = a.add_node(&Spec::query(SPLIT, &s("split")).linked_ptr("Matrix34f", MAT34, place).out(4, "Translation").spare_ptr("Rotation", MAT33))?;
    feed(a, place, split, "Mat34F")?;
    let lift: usize = a.add_node(&Spec::query(LIFT, &s("lift")).linked(4, "InputA", split, 0).constant(4, "InputB", xyz(0.0, drop_rise, 0.0)).out(4, "Result"))?;
    feed(a, split, lift, "Translation")?;
    let make: usize = a.add_node(&Spec::query(MAKE, &s("make")).out_ptr("OverwriteParam", OVER))?;
    let up_key: Vec<u8> = pool_key(a, vd::UP_DROP);
    let up: usize = a.add_node(&mark(&s("up"), up_key, force_up_drop, make))?;
    feed(a, make, up, "OverwriteParam")?;
    let wake: usize = a.add_node(
        &Spec::node(WAKE, &s("wake"))
            .prop(1, "ExecuteEveryFrame", flag(false))
            .prop(1, "IsForeachActor", flag(false))
            .idle(0, "Index", vec![0; 4])
            .constant(3, "Key", k.clone())
            .linked(4, "Pos", lift, 0)
            .idle(4, "Scale", xyz(1.0, 1.0, 1.0))
            .linked_ptr("OverwriteParam", OVER, up)
            .idle_ptr("Rot", MAT33),
    )?;
    feed(a, lift, wake, "Result")?;
    feed(a, up, wake, "OverwriteParam")?;
    let cut: usize = a.add_node(
        &Spec::node(vd::DISCONNECT, &s("let go"))
            .prop(1, "ExecuteEveryFrame", flag(false))
            .prop(1, "IsForeachActor", flag(false))
            .idle(0, "Index", vec![0; 4])
            .constant(3, "Key", k),
    )?;
    a.add_node(&both(&s("drop"), wake, cut))
}

pub(super) fn apply_custom_death_flee_drop(
    def: &BehaviorCardDef,
    base_pack: &[Entry],
    n: &Names,
    st: &mut State,
    at: usize,
    values: &[(String, J)],
) -> Result<(), Fail> {
    let flee_as: String = param_str(def, values, "flee_as", at)?;
    let flee_frames: f32 = param_f32(def, values, "flee_frames", at)?;
    let hide_model: bool = param_bool(def, values, "hide_model", at)?;
    let drop_actor: String = param_str(def, values, "drop_actor", at)?;
    let holder_key: String = param_str(def, values, "holder_key", at)?;
    let drop_rise: f32 = param_f32(def, values, "drop_rise", at)?;
    let force_up_drop: bool = param_bool(def, values, "force_up_drop", at)?;
    if !flee_frames.is_finite() || flee_frames < 0.0 {
        return Err(bad_val(def, at, "custom_death_flee_drop: flee_frames must be non-negative and finite"));
    }
    if !drop_rise.is_finite() {
        return Err(bad_val(def, at, "custom_death_flee_drop: drop_rise must be finite"));
    }

    let with_drop: bool = !drop_actor.is_empty() && !holder_key.is_empty();
    if with_drop {
        let holder_old: String = st.resolve_and_wire_data(base_pack, n, ACTOR_HOLDER, at)?;
        let (_, hby): &mut (String, By) = st.bymls.get_mut(&holder_old).ok_or(E::Format("custom_death_flee_drop: ActorHolderParam missing"))?;
        let held: &mut Nd = hby.root.get_mut(vd::HELD).ok_or(E::Format("custom_death_flee_drop: ActorHolderParam has no ActorHoldSettings"))?;
        if held.get(&holder_key).is_some() {
            return Err(E::Msg(format!("custom_death_flee_drop: holder already holds {holder_key}")).into());
        }
        let entry: Nd = Nd::Map(vec![
            ("Actor".to_string(), Nd::Str(format!("Work/Actor/{drop_actor}.engine__actor__ActorParam.gyml"))),
            ("AvoidFarDeleteType".to_string(), Nd::U32(vd::FAR_KEEP)),
            ("DependencyWithHolder".to_string(), Nd::U32(vd::WITH_HOLDER)),
            (vd::RECREATE.to_string(), Nd::Bool(false)),
            ("IsEnableSleepDeleteWithHolder".to_string(), Nd::Bool(true)),
        ]);
        held.set(&holder_key, entry);
    }

    let die_old: String = resolve_graph(base_pack, n, &Graph::Interrupt("die".to_string()))?;
    let die_new: String = st.ensure_ainb(base_pack, n, &die_old)?;
    st.repoint_ainb(base_pack, n, &die_old, &die_new, &mut BS::new())?;

    let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&die_old).ok_or(E::Format("custom_death_flee_drop: interruptdie graph missing"))?;
    let top: usize = graph_root(a).ok_or(E::Format("custom_death_flee_drop: interruptdie graph has no root"))?;
    let ours: usize = [vd::DISCONNECT, WAKE, vd::VISIBLE, vd::SIGNAL].iter().map(|nm| a.find_els(nm).len()).sum();
    if a.el_type(top) != PARALLEL || ours > 0 {
        return Err(E::Format("custom_death_flee_drop: interruptdie graph is not a plain parallel").into());
    }
    let as_idx: usize = a.params[top]
        .group(2)
        .first()
        .map(|p| p.a as usize)
        .ok_or(E::Format("custom_death_flee_drop: interruptdie graph has no first child"))?;
    if as_idx >= a.els.len() || a.el_name(as_idx) != vd::AS_STOP {
        return Err(E::Format("custom_death_flee_drop: interruptdie graph does not open with ExecuteStopAndPlayAS").into());
    }
    a.set_prop_str(as_idx, "ASCommand", &flee_as)?;
    a.set_prop_bool(as_idx, "BusyUntilFinish", false)?;
    let seq: usize = build_flee_seq(a, as_idx, flee_frames, hide_model)?;
    let empty: u32 = a.pool.add("");
    a.params[top].remove_plug(2, 0)?;
    a.params[top].add_plug(2, 0, Plug { a: seq as u32, b: empty, extra: Vec::new() })?;
    if with_drop {
        let pair: usize = build_wake_drop_nodes(a, &holder_key, drop_rise, force_up_drop)?;
        let idx: usize = a.params[top].group(2).len();
        a.params[top].add_plug(2, idx, Plug { a: pair as u32, b: empty, extra: Vec::new() })?;
    }
    Ok(())
}

pub(super) fn apply_hp_tier_growth(
    def: &BehaviorCardDef,
    base_pack: &[Entry],
    n: &Names,
    st: &mut State,
    at: usize,
    values: &[(String, J)],
) -> Result<(), Fail> {
    let spawn_hp_delta: i32 = param_s32(def, values, "spawn_hp_delta", at)?;
    let grow_heal: i32 = param_s32(def, values, "grow_heal", at)?;
    let tiers: [i32; 4] = [
        param_s32(def, values, "tier_1", at)?,
        param_s32(def, values, "tier_2", at)?,
        param_s32(def, values, "tier_3", at)?,
        param_s32(def, values, "tier_4", at)?,
    ];
    let scales: [f32; 5] = [
        param_f32(def, values, "scale_1", at)?,
        param_f32(def, values, "scale_2", at)?,
        param_f32(def, values, "scale_3", at)?,
        param_f32(def, values, "scale_4", at)?,
        param_f32(def, values, "scale_5", at)?,
    ];
    let dmg_rates: [f32; 5] = [
        param_f32(def, values, "dmg_rate_1", at)?,
        param_f32(def, values, "dmg_rate_2", at)?,
        param_f32(def, values, "dmg_rate_3", at)?,
        param_f32(def, values, "dmg_rate_4", at)?,
        param_f32(def, values, "dmg_rate_5", at)?,
    ];
    let bulge_half: f32 = param_f32(def, values, "bulge_half_frames", at)?;
    let up_over: f32 = param_f32(def, values, "bulge_up_overshoot", at)?;
    let down_under: f32 = param_f32(def, values, "bulge_down_undershoot", at)?;
    let cooldown_f: f32 = param_f32(def, values, "grow_cooldown_frames", at)?;
    let windup_f: f32 = param_f32(def, values, "grow_windup_frames", at)?;
    let windup_as: String = param_str(def, values, "grow_windup_as", at)?;
    let true_prob: f32 = param_f32(def, values, "grow_true_prob", at)?;
    let false_prob: f32 = param_f32(def, values, "grow_false_prob", at)?;
    let target_idx: i32 = param_s32(def, values, "target_node_idx", at)?;
    let target_out: i32 = param_s32(def, values, "target_node_out", at)?;

    if grow_heal <= 0 {
        return Err(bad_val(def, at, "hp_tier_growth: grow_heal must be positive"));
    }
    if tiers[0] <= 0 || tiers.windows(2).any(|w| w[0] >= w[1]) {
        return Err(bad_val(def, at, "hp_tier_growth: tiers must be positive and strictly increasing"));
    }
    if scales.iter().chain(dmg_rates.iter()).any(|x| !x.is_finite() || *x <= 0.0) {
        return Err(bad_val(def, at, "hp_tier_growth: scales and dmg_rates must be positive and finite"));
    }
    for (nm, v) in [
        ("bulge_half_frames", bulge_half),
        ("bulge_up_overshoot", up_over),
        ("bulge_down_undershoot", down_under),
        ("grow_cooldown_frames", cooldown_f),
        ("grow_windup_frames", windup_f),
    ] {
        if !v.is_finite() || v <= 0.0 {
            return Err(bad_val(def, at, format!("hp_tier_growth: {nm} must be positive and finite")));
        }
    }
    if !true_prob.is_finite() || !false_prob.is_finite() || true_prob < 0.0 || false_prob < 0.0 || true_prob + false_prob <= 0.0 {
        return Err(bad_val(def, at, "hp_tier_growth: grow probabilities must be non-negative with positive sum"));
    }
    let t_idx: usize = usize::try_from(target_idx).map_err(|_| bad_val(def, at, "hp_tier_growth: target_node_idx must be non-negative"))?;
    let t_out: i16 = i16::try_from(target_out).map_err(|_| bad_val(def, at, "hp_tier_growth: target_node_out out of i16 range"))?;

    let util_old: String = resolve_graph(base_pack, n, &Graph::Utility)?;
    let util_new: String = st.ensure_ainb(base_pack, n, &util_old)?;
    st.repoint_ainb(base_pack, n, &util_old, &util_new, &mut BS::new())?;

    let (np, ainb): (String, Ainb) = st.ainbs.remove(&util_old).ok_or(E::Format("hp_tier_growth: utility graph missing"))?;
    let patched: Ainb = kit::attach_parallel_ainb(ainb, "tt root", |g: &mut KitGraph| {
        g.assert_el_name(t_idx, "QueryTargetGetTargetInfoActor")?;
        let life: usize = g.query_life("tt u life")?;
        let dmg: usize = g.is_damaged("tt u dmg")?;
        let clamp: usize = g.heal_life("tt spawn clamp", spawn_hp_delta)?;

        let t1_steady: usize = g.change_scale("tt t1 steady", scales[0])?;
        let t1_down: usize = g.bulge_scale("tt t1 down", scales[1], scales[0] * down_under, scales[0], bulge_half)?;
        let t1_sc: usize = g.bool_switch("tt t1 dir", 1, dmg, t1_down, t1_steady)?;
        let t1_atk: usize = g.setup_attack("tt t1 atk", 0, 0, dmg_rates[0])?;
        let t1: usize = g.parallel("tt t1", 0, 0, &[t1_sc, t1_atk])?;

        let mut tier_nodes: Vec<usize> = vec![t1];
        for idx in 1..4 {
            let up_sc: usize = g.bulge_scale(&format!("tt t{idx} up"), scales[idx - 1], scales[idx] * up_over, scales[idx], bulge_half)?;
            let flash_gl: usize = g.glow(&format!("tt t{idx} fl"), true, false)?;
            let flash_done: usize = g.dummy(&format!("tt t{idx} fl done"))?;
            let flash: usize = g.frame_counter(&format!("tt t{idx} fl fc"), bulge_half * 2.0, false, flash_gl, flash_done)?;
            let up: usize = g.parallel(&format!("tt t{idx} up par"), 0, 0, &[up_sc, flash])?;
            let down: usize = g.bulge_scale(&format!("tt t{idx} dn"), scales[idx + 1], scales[idx] * down_under, scales[idx], bulge_half)?;
            let sc: usize = g.bool_switch(&format!("tt t{idx} dir"), 1, dmg, down, up)?;
            let atk: usize = g.setup_attack(&format!("tt t{idx} atk"), 0, 0, dmg_rates[idx])?;
            tier_nodes.push(g.parallel(&format!("tt t{idx}"), 0, 0, &[sc, atk])?);
        }

        let t5_sc: usize = g.bulge_scale("tt t5 up", scales[3], scales[4] * up_over, scales[4], bulge_half)?;
        let t5_gl: usize = g.glow("tt t5 rage", true, false)?;
        let t5_atk: usize = g.setup_attack("tt t5 atk", 0, 0, dmg_rates[4])?;
        let t5: usize = g.parallel("tt t5", 0, 0, &[t5_sc, t5_gl, t5_atk])?;
        tier_nodes.push(t5);

        let dispatch: usize = g.life_tier("tt tier", life, &tiers, &tier_nodes)?;

        let cooldown: usize = g.wait_frames("tt grow cd", cooldown_f)?;
        let windup_as_node: usize = g.as_play("tt grow windup", &windup_as)?;
        let windup_gl: usize = g.glow("tt grow gl", true, false)?;
        let windup_t: usize = g.wait_frames("tt grow wt", windup_f)?;
        let windup: usize = g.parallel("tt grow wu par", 1, 0, &[windup_as_node, windup_gl, windup_t])?;
        let heal: usize = g.heal_life("tt grow heal", grow_heal)?;
        let grow_seq: usize = g.sequential("tt grow seq", false, &[windup, heal])?;
        let cancel: usize = g.set_success("tt grow cancel")?;
        let grow_move: usize = g.bool_switch("tt grow int", 0, dmg, cancel, grow_seq)?;
        let no_grow: usize = g.set_success("tt grow skip")?;
        let roll: usize = g.random_branch("tt grow roll", true_prob, false_prob, grow_move, no_grow)?;
        let max_skip: usize = g.set_success("tt grow max")?;
        let gated: usize = g.less_or_equal_s32("tt grow cap", life, 1, tiers[3], roll, max_skip)?;
        let grow_loop: usize = g.sequential("tt grow loop", true, &[cooldown, gated])?;
        let calm_idle: usize = g.dummy("tt grow calm")?;
        let engaged_grow: usize = g.bool_switch_out("tt grow seen", 0, t_idx, t_out, grow_loop, calm_idle)?;

        let live: usize = g.parallel("tt util live", 0, 0, &[dispatch, engaged_grow])?;
        g.sequential("tt util seq", false, &[clamp, live])
    })?;
    st.ainbs.insert(util_old, (np, patched));
    Ok(())
}

pub(super) fn apply_discover_intro_heal(
    def: &BehaviorCardDef,
    base_pack: &[Entry],
    n: &Names,
    st: &mut State,
    at: usize,
    values: &[(String, J)],
) -> Result<(), Fail> {
    let seq_idx_i: i32 = param_s32(def, values, "seq_node_idx", at)?;
    let hp_threshold: i32 = param_s32(def, values, "hp_threshold", at)?;
    let heal_amount: i32 = param_s32(def, values, "heal_amount", at)?;
    if heal_amount <= 0 {
        return Err(bad_val(def, at, "discover_intro_heal: heal_amount must be positive"));
    }
    let seq_idx: usize = usize::try_from(seq_idx_i).map_err(|_| bad_val(def, at, "discover_intro_heal: seq_node_idx must be non-negative"))?;

    let disc_old: String = resolve_graph(base_pack, n, &Graph::Fight("Discover".to_string()))?;
    let disc_new: String = st.ensure_ainb(base_pack, n, &disc_old)?;
    st.repoint_ainb(base_pack, n, &disc_old, &disc_new, &mut BS::new())?;

    let (np, ainb): (String, Ainb) = st.ainbs.remove(&disc_old).ok_or(E::Format("discover_intro_heal: discover graph missing"))?;
    let mut g: KitGraph = KitGraph::from_ainb(ainb);
    g.assert_el_type(seq_idx, SEQUENTIAL)?;
    let life: usize = g.query_life("tt disc life")?;
    let heal: usize = g.heal_life("tt disc intro", heal_amount)?;
    let skip: usize = g.dummy("tt disc skip")?;
    let intro: usize = g.less_or_equal_s32("tt disc check", life, 1, hp_threshold, heal, skip)?;
    g.append_kid(seq_idx, intro, "")?;
    st.ainbs.insert(disc_old, (np, g.into_ainb()));
    Ok(())
}

fn patch_jump_ainb(ainb: Ainb, tag: &str, speed_node: usize, height_node: usize, tiers: &[i32; 4], jump_vals: &[f32; 5]) -> Res<Ainb> {
    let mut g: KitGraph = KitGraph::from_ainb(ainb);
    g.assert_el_name(speed_node, "QueryApproachSpeed")?;
    g.assert_el_name(height_node, "QueryTektiteGetJumpHight")?;
    let life: usize = g.query_life(&format!("{tag} life"))?;
    let val: usize = g.tier_f32_query(&format!("{tag} val"), life, tiers, jump_vals)?;
    g.relink_f32_input(speed_node, "DesiredSpeed", val, 0)?;
    g.relink_f32_input(height_node, "JumpHight", val, 0)?;
    g.relink_f32_input(height_node, "Speed", val, 0)?;
    Ok(g.into_ainb())
}

pub(super) fn apply_hp_tier_jump_scaling(
    def: &BehaviorCardDef,
    base_pack: &[Entry],
    n: &Names,
    st: &mut State,
    at: usize,
    values: &[(String, J)],
) -> Result<(), Fail> {
    let tiers: [i32; 4] = [
        param_s32(def, values, "tier_1", at)?,
        param_s32(def, values, "tier_2", at)?,
        param_s32(def, values, "tier_3", at)?,
        param_s32(def, values, "tier_4", at)?,
    ];
    let jump_vals: [f32; 5] = [
        param_f32(def, values, "jump_1", at)?,
        param_f32(def, values, "jump_2", at)?,
        param_f32(def, values, "jump_3", at)?,
        param_f32(def, values, "jump_4", at)?,
        param_f32(def, values, "jump_5", at)?,
    ];
    if tiers[0] <= 0 || tiers.windows(2).any(|w| w[0] >= w[1]) {
        return Err(bad_val(def, at, "hp_tier_jump_scaling: tiers must be positive and strictly increasing"));
    }
    if jump_vals.iter().any(|x| !x.is_finite() || *x <= 0.0) {
        return Err(bad_val(def, at, "hp_tier_jump_scaling: jump values must be positive and finite"));
    }
    let j_spd: usize = usize::try_from(param_s32(def, values, "jump_speed_node", at)?).map_err(|_| bad_val(def, at, "hp_tier_jump_scaling: invalid jump_speed_node"))?;
    let j_hgt: usize = usize::try_from(param_s32(def, values, "jump_height_node", at)?).map_err(|_| bad_val(def, at, "hp_tier_jump_scaling: invalid jump_height_node"))?;
    let ja_spd: usize = usize::try_from(param_s32(def, values, "jump_atk_speed_node", at)?).map_err(|_| bad_val(def, at, "hp_tier_jump_scaling: invalid jump_atk_speed_node"))?;
    let ja_hgt: usize = usize::try_from(param_s32(def, values, "jump_atk_height_node", at)?).map_err(|_| bad_val(def, at, "hp_tier_jump_scaling: invalid jump_atk_height_node"))?;

    for (name, tag, spd, hgt) in [("Jump", "tt jmp", j_spd, j_hgt), ("JumpAttack", "tt jatk", ja_spd, ja_hgt)] {
        let old: String = resolve_graph(base_pack, n, &Graph::Action(name.to_string()))?;
        let new_p: String = st.ensure_ainb(base_pack, n, &old)?;
        st.repoint_ainb(base_pack, n, &old, &new_p, &mut BS::new())?;
        let (np, ainb): (String, Ainb) = st.ainbs.remove(&old).ok_or(E::Format("hp_tier_jump_scaling: jump graph missing"))?;
        let patched: Ainb = patch_jump_ainb(ainb, tag, spd, hgt, &tiers, &jump_vals)?;
        st.ainbs.insert(old, (np, patched));
    }
    Ok(())
}

fn u32_of(n: &Nd, key: &str) -> Option<u32> {
    match n.get(key) {
        Some(Nd::U32(v)) => Some(*v),
        Some(Nd::I32(v)) => u32::try_from(*v).ok(),
        _ => None,
    }
}

pub(super) fn apply_kamikaze_detonate(
    def: &BehaviorCardDef,
    base_pack: &[Entry],
    rf: &mut Romfs,
    n: &Names,
    st: &mut State,
    at: usize,
    values: &[(String, J)],
) -> Result<(), Fail> {
    let arm_dist: f32 = param_f32(def, values, "arm_distance_m", at)?;
    let fuse_f: f32 = param_f32(def, values, "fuse_frames", at)?;
    let strobe_f: f32 = param_f32(def, values, "strobe_period_frames", at)?;
    let poll_f: f32 = param_f32(def, values, "poll_frames", at)?;
    let donor_name: String = param_str(def, values, "bomb_donor", at)?;

    if !arm_dist.is_finite() || arm_dist <= 0.0 {
        return Err(bad_val(def, at, "kamikaze_detonate: arm_distance_m must be positive and finite"));
    }
    for (nm, v) in [("fuse_frames", fuse_f), ("strobe_period_frames", strobe_f), ("poll_frames", poll_f)] {
        if !v.is_finite() || v < 1.0 {
            return Err(bad_val(def, at, format!("kamikaze_detonate: {nm} must be at least 1 frame")));
        }
    }

    let util_old: String = resolve_graph(base_pack, n, &Graph::Utility)?;
    let util_new: String = st.ensure_ainb(base_pack, n, &util_old)?;
    st.repoint_ainb(base_pack, n, &util_old, &util_new, &mut BS::new())?;

    let (np, ainb): (String, Ainb) = st.ainbs.remove(&util_old).ok_or(E::Format("kamikaze_detonate: utility graph missing"))?;
    let patched: Ainb = kit::attach_parallel_ainb(ainb, "kk root", |g: &mut KitGraph| {
        let det: usize = g.detonate_and_die("kk det", fuse_f, strobe_f)?;
        let poll: usize = g.wait_frames("kk poll", poll_f)?;
        let arm: usize = g.when_within("kk arm", arm_dist, det, poll)?;
        g.sequential("kk watch", true, &[arm])
    })?;
    st.ainbs.insert(util_old, (np, patched));

    let donor: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(&donor_name))?)?;
    let donor_actor: String = pk::actor_file(&donor_name);
    let donor_chem_path: String = refd_opt(&donor, &donor_actor, "Components/ChemicalRef")
        .ok_or_else(|| E::Msg(format!("kamikaze_detonate: {donor_name} has no ChemicalRef")))?;
    let donor_chem: By = By::parse(&find_entry(&donor, &donor_chem_path)?.data)?;
    let bomb_obj: Nd = donor_chem
        .root
        .get("Object")
        .and_then(Nd::as_arr)
        .and_then(|objs| objs.iter().find(|o| o.get("Name").and_then(Nd::as_str) == Some(kit::BOMB_OBJECT)))
        .cloned()
        .ok_or_else(|| E::Msg(format!("kamikaze_detonate: {donor_name} ChemicalParam has no {}", kit::BOMB_OBJECT)))?;

    let base_actor: String = pk::actor_file(&n.base);
    let chem_old: String = refd_opt(base_pack, &base_actor, "Components/ChemicalRef")
        .ok_or_else(|| E::Msg(format!("kamikaze_detonate: {} has no ChemicalRef", n.base)))?;
    let chem_new: String = st.ensure_byml(base_pack, &chem_old, kit::chem_file(&n.enemy))?;
    st.set_actor_ref("ChemicalRef", &chem_new);
    let (_, chem_by): &mut (String, By) = st.bymls.get_mut(&chem_old).ok_or(E::Format("kamikaze_detonate: ChemicalParam missing"))?;
    let Nd::Arr(objs) = chem_by.root.get_mut("Object").ok_or(E::Format("kamikaze_detonate: ChemicalParam has no Object array"))? else {
        return Err(E::Format("kamikaze_detonate: ChemicalParam Object is not an array").into());
    };
    if objs.iter().any(|o| o.get("Name").and_then(Nd::as_str) == Some(kit::BOMB_OBJECT)) {
        return Err(E::Msg(format!("kamikaze_detonate: {chem_old} already has a {} object", kit::BOMB_OBJECT)).into());
    }
    objs.push(bomb_obj);

    for f in kit::BOMB_FILES {
        let e: &Entry = find_entry(&donor, f)?;
        st.add_raw(f.to_string(), e.data.clone());
    }

    let donor_gpt: String = refd_opt(&donor, &donor_actor, "Components/GameParameterTableRef")
        .ok_or_else(|| E::Msg(format!("kamikaze_detonate: {donor_name} has no GameParameterTableRef")))?;
    let donor_atk_path: String = refd_opt(&donor, &donor_gpt, "Components/gamebalance_AttackParam")
        .ok_or_else(|| E::Msg(format!("kamikaze_detonate: {donor_name} has no gamebalance_AttackParam")))?;
    let donor_atk_entry: &Entry = find_entry(&donor, &donor_atk_path)?;
    let donor_atk: By = By::parse(&donor_atk_entry.data)?;
    let blast: Nd = donor_atk
        .root
        .get("AttackParams")
        .and_then(Nd::as_arr)
        .and_then(|ps| {
            ps.iter()
                .find(|p| u32_of(p, "AttackType") == Some(kit::BOMB_ATTACK_TYPE) && u32_of(p, "DamageType") == Some(kit::BOMB_DAMAGE_TYPE))
        })
        .cloned()
        .ok_or_else(|| E::Msg(format!("kamikaze_detonate: {donor_name} AttackParam has no bomb blast entry")))?;

    let gpt_old: String = refd_opt(base_pack, &base_actor, "Components/GameParameterTableRef")
        .ok_or_else(|| E::Msg(format!("kamikaze_detonate: {} has no GameParameterTableRef", n.base)))?;
    let gpt_new: String = st.ensure_byml(base_pack, &gpt_old, kit::table_file(&n.enemy))?;
    st.set_actor_ref("GameParameterTableRef", &gpt_new);
    let atk_dst: String = match refd_opt(base_pack, &gpt_old, "Components/gamebalance_AttackParam") {
        Some(atk_old) => {
            let dst: String = st.ensure_byml(base_pack, &atk_old, kit::attack_file(&n.enemy))?;
            let (_, aby): &mut (String, By) = st.bymls.get_mut(&atk_old).ok_or(E::Format("kamikaze_detonate: AttackParam missing"))?;
            let Nd::Arr(ps) = aby.root.get_mut("AttackParams").ok_or(E::Format("kamikaze_detonate: AttackParam has no AttackParams"))? else {
                return Err(E::Format("kamikaze_detonate: AttackParams is not an array").into());
            };
            ps.push(blast);
            dst
        }
        None => {
            st.add_raw(donor_atk_path.clone(), donor_atk_entry.data.clone());
            donor_atk_path
        }
    };
    if let Some((_, gby)) = st.bymls.get_mut(&gpt_old)
        && let Some(c) = gby.root.get_mut("Components")
    {
        c.set("gamebalance_AttackParam", Nd::Str(format!("?{atk_dst}")));
    }

    Ok(())
}
