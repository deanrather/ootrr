use std::collections::BTreeSet as BS;

use super::{
    ensure_bsa_slot_ainb, ensure_global_or_pack_ainb, find_entry, param_bool, param_f32, param_s32, param_str, BehaviorCardDef, ParamDef, ParamDefault,
};
use crate::ainb::build::Spec;
use crate::ainb::{Ainb, Input, Plug};
use crate::byml::{Byml as By, Node as Nd};
use crate::custom_enemies::floormaster_mini::{file, files, rename, repoint, stem};
use crate::custom_enemies::kit;
use crate::custom_enemies::pack as pk;
use crate::difficulty::hook::SWITCH;
use crate::error::{Error as E, Res};
use crate::fight::apply::{refd_opt, resolve_ref, Fail, Names, Note, State, DEATH_PARAM};
use crate::fight::cards::{Tried, Type, Unit};
use crate::fight::recipe::{Kind, Refusal};
use crate::json::Json as J;
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};

const BOOL: usize = 1;
const F32_IN: usize = 2;
const VEC3F: usize = 4;
const SEQ_TY: u16 = 2;
const SIM_TY: u16 = 3;
const BOOL_SEL_TY: u16 = 7;
const STATE_TY: u16 = 500;
const CMD_BYTES: usize = 0x18;

const CMP_LE: &str = "QueryMathLessOrEqualF32";
const MUL_F32: &str = "QueryMathMulF32";
const F32_BASE: &str = "F32Base";

const LEEVER_FIXED: &str = "Enemy_Leever_Fixed";
const SAND_QUERY: &str = "QueryPhysicsIsMaterialContactToSphere";
const FORBID_QUERY: &str = "QuerySensorHitIsContactForbidAutoPlacementArea";
const SET_VERB: &str = "ExecuteBSASetActionVerb";
const TARGET_SEARCH: &str = "EnemyCommmon.PerceptionTargetSearchAndSet.module";
const LEEVER_LAND: &str = "AI/Enemy_Leever_LandBattle.actionseq.root.ainb";
const LEEVER_SEQ: &str = "Game/BSA/ActionSeqContainer/Enemy_Leever_LandBattle.game__bsa__ActionSeqContainer.bgyml";
const LEEVER_COND_APPEAR: &str = "BSA/ConditionContainer/Enemy_Leever_LandBattle_Appear.game__bsa__ConditionContainer.bgyml";
const LEEVER_COND_BATTLE: &str = "BSA/ConditionContainer/Enemy_Leever_LandBattle_LandBattle.game__bsa__ConditionContainer.bgyml";
const LEEVER_RUN: &str = "AI/Leever.action.Run.module.ainb";
const LEEVER_DISAPPEAR: &str = "AI/Leever.action.Disappear.module.ainb";
const LEEVER_BIG_DISAPPEAR: &str = "AI/Leever_Big.action.Disappear.module.ainb";

const GERUDO_SET_BOOL: &str = "ExecuteBlackboardSetBool";
const SHOCKWAVE_ACTOR: &str = "Enemy_MoblinClub_ShockWave";
const SHOCKWAVE_ATK_SHAPE: &str = "Phive/ShapeParam/Enemy_MoblinClub_ShockWave_Atk.phive__ShapeParam.bgyml";
const SHOCKWAVE_SENSOR_HIT: &str = "Component/SensorHitParam/Enemy_MoblinClub_ShockWave.game__component__SensorHitParam.bgyml";
const SHOCKWAVE_ATK_RB: &str = "Phive/RigidBodySensorParam/Enemy_MoblinClub_ShockWave_AtkBody.phive__RigidBodySensorParam.bgyml";
const SHOCKWAVE_CTRL_SET: &str = "Phive/ControllerSetParam/Enemy_MoblinClub_ShockWave.phive__ControllerSetParam.bgyml";
const SHOCKWAVE_CC_VANILLA: &str = "Phive/ContactCollectionSensorParam/EnemyAttackReceipt.phive__ContactCollectionSensorParam.bgyml";
const SHOCKWAVE_CC_ALL: &str = "Phive/ContactCollectionSensorParam/Enemy_MoblinClub_ShockWave_AttackAllReceipt.phive__ContactCollectionSensorParam.bgyml";
const SHOCKWAVE_CC_ALL_REF: &str = "Work/Phive/ContactCollectionSensorParam/Enemy_MoblinClub_ShockWave_AttackAllReceipt.phive__ContactCollectionSensorParam.gyml";
const SHOCKWAVE_ATK_PARAM: &str = "GameBalance/AttackParam/Enemy_MoblinClub_ShockWave.game__gamebalance__AttackParam.bgyml";
const SHOCKWAVE_ATK_ID: &str = "MoblinClubShockWave";
const SPHERE_CAST_QUERY: &str = "QueryPhysicsCastShapeEntitySphereWithLayerHitMask";

pub const SHOCKWAVE_HITBOX_PARAMS: &[ParamDef] = &[
    ParamDef { key: "top_y", title: "Top Height", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(3.5), tried: Tried::Yes, choices: &[], note: "" },
    ParamDef { key: "bottom_y", title: "Bottom Depth", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(-2.5), tried: Tried::Yes, choices: &[], note: "" },
    ParamDef { key: "radius", title: "Radius", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(1.0), tried: Tried::Yes, choices: &[], note: "" },
    ParamDef { key: "ignore_occlusion", title: "Ignore Terrain Occlusion", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::Yes, choices: &[], note: "" },
    ParamDef { key: "hits_enemies", title: "Can Hurt Other Enemies", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(false), tried: Tried::No, choices: &[], note: "Switches shockwave sensor layer to AttackAll and disables IsThroughSameAffiliation so it can hit other enemies" },
];

pub const FIRE_BREATH_CLEARANCE_PARAMS: &[ParamDef] = &[
    ParamDef { key: "radius", title: "Wall Check Sphere Radius", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(0.35), tried: Tried::Yes, choices: &[], note: "" },
    ParamDef { key: "ignore_terrain", title: "Ignore Slope Obstruction", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::Yes, choices: &[], note: "" },
];

pub const ATTACH_SHOOTER_PROJECTILE_PARAMS: &[ParamDef] = &[
    ParamDef { key: "donor_actor", title: "Shooter Donor Actor", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Enemy_Beamos"), tried: Tried::Yes, choices: &[], note: "Actor whose ShooterParam component is copied onto this enemy." },
    ParamDef { key: "donor_projectile", title: "Donor Projectile Actor", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("BeamosBeam"), tried: Tried::Yes, choices: &[], note: "Vanilla projectile actor pack cloned to create the custom projectile." },
    ParamDef { key: "projectile_name", title: "Custom Projectile Name", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("BeamosBeam_C_Custom"), tried: Tried::Yes, choices: &[], note: "Actor id for the cloned projectile staged in extra_packs." },
    ParamDef { key: "range", title: "Projectile Range", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(30.0), tried: Tried::Yes, choices: &[], note: "Overrides BeamosBeamRange (disables IsInstanceParam) when present." },
    ParamDef { key: "radius_scale", title: "Radius Scale", unit: Unit::Ratio, ty: Type::F32, default: ParamDefault::F32(1.0), tried: Tried::Yes, choices: &[], note: "Overrides BeamRadiusScale when present." },
    ParamDef { key: "power_rate", title: "Power Rate", unit: Unit::Ratio, ty: Type::F32, default: ParamDefault::F32(1.0), tried: Tried::Yes, choices: &[], note: "Overrides BeamPowerRate when present." },
    ParamDef { key: "damage", title: "Damage", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(1), tried: Tried::Yes, choices: &[], note: "Overrides BeamosBeamDamage when present." },
];
const GERUDO_IDLE: &str = "ExecuteGenericDummyAction";
const GERUDO_EVENTS: &str = "EventStartParameters";
const GERUDO_EVENT_NAME: &str = "EventName";
const GERUDO_DREAM_NAME: &str = "EventNameInDreamWorld";
const DROP_KEY: &str = "DropRef";
const DROP_TABLE_NONE: &str = "Drop/DropTable/DropTable_None.game__drop__DropTable.bgyml";
const DROP_SUB_NONE: &str = "Drop/DropSubTable/DropTable_None.game__drop__DropSubTable.bgyml";
const DROP_SUB_DONOR: &str = "Enemy_Floormaster";

pub const CHARGE_STOP_DISTANCE_PARAMS: &[ParamDef] = &[
    ParamDef { key: "module", title: "Rush Action Module", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("AI/Moblin.action.RushAttack.module.ainb"), tried: Tried::Yes, choices: &[], note: "" },
    ParamDef { key: "stop_distance", title: "Stop Distance", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(2.5), tried: Tried::Yes, choices: &[], note: "" },
];

pub const IGNORE_SAND_SURFACE_CHECK_PARAMS: &[ParamDef] = &[
    ParamDef { key: "enabled", title: "Ignore Sand Surface Check", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::Yes, choices: &[], note: "" },
    ParamDef { key: "use_fixed_land_battle", title: "Use Fixed Leever LandBattle", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(false), tried: Tried::Yes, choices: &[], note: "" },
];

pub const LEEVER_CHASE_FIX_PARAMS: &[ParamDef] = &[
    ParamDef { key: "disappear_verb", title: "Disappear Action Verb", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(96), tried: Tried::Yes, choices: &[], note: "" },
    ParamDef { key: "wait_verb", title: "Idle Wait Action Verb", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(40), tried: Tried::Yes, choices: &[], note: "" },
    ParamDef { key: "wait_result_policy", title: "Wait Result Policy", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(0), tried: Tried::Yes, choices: &[ParamDefault::S32(0), ParamDefault::S32(1), ParamDefault::S32(2)], note: "0 = Wait until action finishes, 1 = Success immediately, 2 = Busy continuously." },
    ParamDef { key: "selector_calc_timing", title: "Selector CalculateTiming", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(1), tried: Tried::Yes, choices: &[ParamDefault::S32(0), ParamDefault::S32(1)], note: "0 = Every frame, 1 = On enter only." },
    ParamDef { key: "target_slot", title: "Target Slot", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(0), tried: Tried::Yes, choices: &[], note: "" },
    ParamDef { key: "brain_sense_type", title: "Brain Search SenseType", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(0), tried: Tried::Yes, choices: &[], note: "" },
    ParamDef { key: "disable_forbid_area", title: "Ignore Forbid Auto-Placement", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::Yes, choices: &[], note: "" },
    ParamDef { key: "enable_hit_bounce", title: "Enable Bounce On Hit", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::Yes, choices: &[], note: "" },
    ParamDef { key: "remap_run_to_rush", title: "Remap Run Command To RushAttack", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(false), tried: Tried::Yes, choices: &[], note: "" },
];

pub const GERUDO_OPEN_BATTLE_PARAMS: &[ParamDef] = &[
    ParamDef { key: "disable_arrest_spin", title: "Disable Spin-Attack Arrest", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::Yes, choices: &[], note: "" },
    ParamDef { key: "arrest_bb_key", title: "Arrest Blackboard Key", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("IsRequestArrestEvent"), tried: Tried::Yes, choices: &[], note: "" },
    ParamDef { key: "blank_boss_events", title: "Boss Events To Blank", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Arrest,Death"), tried: Tried::Yes, choices: &[], note: "" },
    ParamDef { key: "battle_presentation_ref", title: "Battle Presentation Ref", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Component/BattlePresentationParam/EnemyCommon.game__component__BattlePresentationParam.bgyml"), tried: Tried::Yes, choices: &[], note: "" },
    ParamDef { key: "use_private_death_table", title: "Use Private Death Table", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::Yes, choices: &[], note: "" },
];

pub const SKULLWALLTULA_FLOOR_MODE_PARAMS: &[ParamDef] = &[
    ParamDef { key: "crawl_speed", title: "Crawl Speed", unit: Unit::MS, ty: Type::F32, default: ParamDefault::F32(3.2), tried: Tried::Yes, choices: &[], note: "Floor crawl speed while chasing Link." },
    ParamDef { key: "attack_range", title: "Attack Range", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(4.5), tried: Tried::Yes, choices: &[], note: "Distance at which the Skullwalltula launches its dash lunge attack." },
    ParamDef { key: "attack_cooldown_frames", title: "Attack Cooldown", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(30.0), tried: Tried::Yes, choices: &[], note: "Frames spent crawling between dash attacks." },
    ParamDef { key: "ground_physics", title: "Ground Physics", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::Yes, choices: &[], note: "Removes MoveStateFree and switches MatterRigidBody SubLayerEntity from ClimbingPlayer to Enemy." },
];

pub const CUSTOM_GROUND_DROP_PARAMS: &[ParamDef] = &[
    ParamDef { key: "drop_actor", title: "Drop Actor Name", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Obj_Rupee_Red"), tried: Tried::Yes, choices: &[], note: "" },
    ParamDef { key: "drop_count", title: "Drop Count", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(1), tried: Tried::Yes, choices: &[], note: "" },
    ParamDef { key: "drop_probability", title: "Drop Probability", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(100), tried: Tried::Yes, choices: &[], note: "" },
    ParamDef { key: "bad_luck_rate", title: "Bad Luck Value Rate", unit: Unit::Ratio, ty: Type::F32, default: ParamDefault::F32(1.0), tried: Tried::Yes, choices: &[], note: "" },
    ParamDef { key: "drop_type_hash", title: "Drop Type Hash", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(995_674_644), tried: Tried::Yes, choices: &[], note: "" },
];

fn cut_query_bools(a: &mut Ainb, query_cls: &str, wrong_count: &'static str, unused: &'static str) -> Res<usize> {
    let queries: Vec<usize> = a.find_els(query_cls);
    if queries.len() != 1 {
        return Err(E::Format(wrong_count));
    }
    let q: i16 = queries[0] as i16;
    let mut cut: Vec<(usize, String)> = Vec::new();
    for i in 0..a.els.len() {
        for g in a.input_ids(i, BOOL) {
            let Some(x) = a.input(BOOL, g) else {
                continue;
            };
            if x.src == q {
                cut.push((i, a.s(x.name).to_string()));
            }
        }
    }
    if cut.is_empty() {
        return Err(E::Format(unused));
    }
    let n: usize = cut.len();
    for (i, name) in &cut {
        a.force_bool(*i, name, false)?;
    }
    Ok(n)
}

pub(super) fn apply_charge_stop_distance(
    def: &BehaviorCardDef,
    base_pack: &[Entry],
    n: &Names,
    st: &mut State,
    at: usize,
    values: &[(String, J)],
) -> Result<(), Fail> {
    let module: String = param_str(def, values, "module", at)?;
    let stop_dist: f32 = param_f32(def, values, "stop_distance", at)?;
    let new_path: String = st.ensure_ainb(base_pack, n, &module)?;
    st.repoint_ainb(base_pack, n, &module, &new_path, &mut BS::new())?;
    let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&module).ok_or(E::Format("charge_stop_distance: module missing"))?;
    let hits: Vec<usize> = a
        .find_els(CMP_LE)
        .into_iter()
        .filter(|&i| {
            a.find_in(i, F32_IN, F32_BASE)
                .and_then(|g| a.input(F32_IN, g))
                .and_then(|x| usize::try_from(x.src).ok())
                .is_some_and(|s| a.el_name(s) == MUL_F32)
        })
        .collect();
    let cmp: usize = match hits.as_slice() {
        [one] => *one,
        _ => {
            let forced: Vec<usize> = a
                .find_els(CMP_LE)
                .into_iter()
                .filter(|&i| a.find_in(i, F32_IN, F32_BASE).and_then(|g| a.input(F32_IN, g)).is_some_and(|x| x.src < 0))
                .collect();
            match forced.as_slice() {
                [one] => *one,
                _ => return Err(E::Format("charge_stop_distance: module does not hold the charge distance check once").into()),
            }
        }
    };
    a.force_f32(cmp, F32_BASE, stop_dist)?;
    Ok(())
}

fn repoint_action_root_mod(base_pack: &[Entry], n: &Names, st: &mut State, old_mod: &str, new_mod: &str) -> Result<(), Fail> {
    let Some(ref root_old) = n.root else {
        return Ok(());
    };
    let root_new: String = st.ensure_ainb(base_pack, n, root_old)?;
    st.repoint_ainb(base_pack, n, root_old, &root_new, &mut BS::new())?;
    let target_file: &str = file(old_mod);
    if let Some((_, pa)) = st.ainbs.get_mut(root_old) {
        let at_els: Vec<usize> = pa.find_els(stem(old_mod));
        for i in at_els {
            rename(pa, i, stem(new_mod));
        }
        if files(pa).contains(&target_file) {
            repoint(pa, target_file, file(new_mod))?;
        }
    }
    Ok(())
}

pub(super) fn apply_ignore_sand_surface_check(
    def: &BehaviorCardDef,
    base_pack: &[Entry],
    rf: &mut Romfs,
    n: &Names,
    st: &mut State,
    at: usize,
    values: &[(String, J)],
    notes: &mut Vec<Note>,
) -> Result<(), Fail> {
    let enabled: bool = param_bool(def, values, "enabled", at)?;
    let use_fixed_land: bool = param_bool(def, values, "use_fixed_land_battle", at)?;
    if !enabled {
        notes.push(Note { change: at, text: "ignore_sand_surface_check is disabled, nothing changed".to_string() });
        return Ok(());
    }
    if use_fixed_land {
        let fixed_pack: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(LEEVER_FIXED))?)?;
        for c in [LEEVER_COND_APPEAR, LEEVER_COND_BATTLE] {
            if !base_pack.iter().any(|e| e.name == c) {
                let ce: &Entry = find_entry(&fixed_pack, c)?;
                st.add_peer(ce.name.clone(), ce.data.len());
                st.add_raw(ce.name.clone(), ce.data.clone());
            }
        }
        let land_new: String = if let Some((np, _)) = st.ainbs.get(LEEVER_LAND) {
            np.clone()
        } else {
            let le: &Entry = find_entry(&fixed_pack, LEEVER_LAND)?;
            st.add_peer(le.name.clone(), le.data.len());
            let a: Ainb = Ainb::parse(&le.data)?;
            let np: String = format!("AI/{}_LandBattle.actionseq.root.ainb", n.enemy);
            st.ainbs.insert(LEEVER_LAND.to_string(), (np.clone(), a));
            np
        };
        let seq_new: String = format!("Game/BSA/ActionSeqContainer/{}_LandBattle.game__bsa__ActionSeqContainer.bgyml", n.enemy);
        if !st.bymls.contains_key(LEEVER_SEQ) {
            let se: &Entry = find_entry(&fixed_pack, LEEVER_SEQ)?;
            st.add_peer(se.name.clone(), se.data.len());
            let mut sy: By = By::parse(&se.data)?;
            let seqs: &mut Vec<Nd> = sy.root.get_mut("ActionSeqs").and_then(Nd::as_arr_mut).ok_or(E::Format("ignore_sand_surface_check: ActionSeqContainer has no ActionSeqs"))?;
            let battle: &mut Nd = seqs.get_mut(1).ok_or(E::Format("ignore_sand_surface_check: ActionSeqContainer lacks LandBattle entry"))?;
            battle.set("AinPath", Nd::Str(format!("Work/AI/Root/{}.ain", stem(&land_new))));
            st.bymls.insert(LEEVER_SEQ.to_string(), (seq_new.clone(), sy));
        }
        if let Some(sched) = st.ensure_sched(base_pack, n)?
            && let Some((_, sby)) = st.bymls.get_mut(&sched)
            && let Some(Nd::Arr(verbs)) = sby.root.get_mut("BrainVerbs")
            && let Some(first) = verbs.first_mut()
        {
            first.set("ActionSeqContainer", Nd::Str(pk::work(&seq_new)));
        }
    } else if base_pack.iter().any(|e| e.name == LEEVER_LAND) {
        let land_new: String = st.ensure_ainb(base_pack, n, LEEVER_LAND)?;
        st.repoint_ainb(base_pack, n, LEEVER_LAND, &land_new, &mut BS::new())?;
    }
    if let Some((_, a)) = st.ainbs.get_mut(LEEVER_LAND)
        && !a.find_els(SAND_QUERY).is_empty()
    {
        cut_query_bools(a, SAND_QUERY, "ignore_sand_surface_check: LandBattle does not have one sand test", "ignore_sand_surface_check: nothing reads LandBattle sand test")?;
    }
    let mod_paths: Vec<String> = if let Some(ref root_old) = n.root {
        let root_a: Ainb = if let Some((_, a)) = st.ainbs.get(root_old) {
            a.clone()
        } else {
            Ainb::parse(&find_entry(base_pack, root_old)?.data)?
        };
        files(&root_a).into_iter().map(|f| format!("AI/{f}")).collect()
    } else {
        Vec::new()
    };
    let global: Vec<Entry> = sarc::parse(&rf.read_zs(crate::custom_enemies::leevers::GLOBAL)?)?;
    for old_mod in mod_paths {
        let raw_opt: Option<&[u8]> = base_pack
            .iter()
            .find(|e| e.name == old_mod)
            .or_else(|| global.iter().find(|e| e.name == old_mod))
            .map(|e| e.data.as_slice());
        let Some(raw) = raw_opt else {
            continue;
        };
        if !raw.windows(SAND_QUERY.len()).any(|w| w == SAND_QUERY.as_bytes()) {
            continue;
        }
        let new_mod: String = ensure_global_or_pack_ainb(base_pack, rf, n, st, &old_mod, def.id)?;
        if let Some((_, ma)) = st.ainbs.get_mut(&old_mod) {
            cut_query_bools(ma, SAND_QUERY, "ignore_sand_surface_check: module does not have one sand test", "ignore_sand_surface_check: nothing reads module sand test")?;
        }
        repoint_action_root_mod(base_pack, n, st, &old_mod, &new_mod)?;
    }
    Ok(())
}

pub(super) fn apply_leever_chase_fix(
    def: &BehaviorCardDef,
    base_pack: &[Entry],
    rf: &mut Romfs,
    n: &Names,
    st: &mut State,
    at: usize,
    values: &[(String, J)],
) -> Result<(), Fail> {
    let disappear_verb: i32 = param_s32(def, values, "disappear_verb", at)?;
    let wait_verb: i32 = param_s32(def, values, "wait_verb", at)?;
    let wait_rp: i32 = param_s32(def, values, "wait_result_policy", at)?;
    let calc_timing: i32 = param_s32(def, values, "selector_calc_timing", at)?;
    let target_slot: i32 = param_s32(def, values, "target_slot", at)?;
    let sense_type: i32 = param_s32(def, values, "brain_sense_type", at)?;
    let disable_forbid: bool = param_bool(def, values, "disable_forbid_area", at)?;
    let hit_bounce: bool = param_bool(def, values, "enable_hit_bounce", at)?;
    let remap_run: bool = param_bool(def, values, "remap_run_to_rush", at)?;

    if !st.ainbs.contains_key(LEEVER_LAND) && base_pack.iter().any(|e| e.name == LEEVER_LAND) {
        let land_new: String = st.ensure_ainb(base_pack, n, LEEVER_LAND)?;
        st.repoint_ainb(base_pack, n, LEEVER_LAND, &land_new, &mut BS::new())?;
    }
    if let Some((_, a)) = st.ainbs.get_mut(LEEVER_LAND) {
        let verbs: Vec<usize> = a.find_els(SET_VERB).into_iter().filter(|i| a.in_s32(*i, "ActionVerb") == Some(disappear_verb)).collect();
        if verbs.len() != 1 {
            return Err(E::Format("leever_chase_fix: LandBattle does not have exactly one disappear verb").into());
        }
        let mut cut: usize = 0;
        for i in 0..a.els.len() {
            if a.el_type(i) != SEQ_TY {
                continue;
            }
            for j in (0..a.params[i].group(2).len()).rev() {
                if a.params[i].group(2)[j].a as usize == verbs[0] {
                    a.params[i].remove_plug(2, j)?;
                    cut += 1;
                }
            }
        }
        if cut != 1 {
            return Err(E::Format("leever_chase_fix: disappear verb is not in exactly one sequence").into());
        }
        let forces: Vec<usize> = a.find_els("SelectorGenericBoolForceResult");
        if forces.is_empty() {
            return Err(E::Format("leever_chase_fix: LandBattle has no SelectorGenericBoolForceResult").into());
        }
        for i in forces {
            a.force_bool(i, "IsForce", false)?;
        }
        let target_el: usize = a
            .find_els("QueryTargetGetTargetInfoActor")
            .into_iter()
            .find(|&i| a.in_s32(i, "TargetSlot") == Some(target_slot))
            .ok_or(E::Format("leever_chase_fix: LandBattle has no matching TargetSlot query"))?;
        let valid_out: i16 = a
            .find_els("QueryLogicalConjunction")
            .into_iter()
            .find_map(|i| {
                let g: usize = a.find_in(i, BOOL, "ValueA")?;
                let inp: Input = a.input(BOOL, g)?;
                (inp.src >= 0 && a.el_name(inp.src as usize) == "QueryTargetGetTargetInfoActor").then_some(inp.plug)
            })
            .ok_or(E::Format("leever_chase_fix: LandBattle cannot locate IsValidTargetInfo output index"))?;
        let all_verbs: Vec<usize> = a.find_els(SET_VERB);
        if all_verbs.len() != 1 {
            return Err(E::Format("leever_chase_fix: LandBattle does not have exactly one SetActionVerb").into());
        }
        let verb_el: usize = all_verbs[0];
        a.force_s32(verb_el, "ActionVerb", wait_verb)?;
        a.set_prop_s32(verb_el, "ResultPolicy", wait_rp)?;
        let seqs: Vec<usize> = (0..a.els.len()).filter(|&i| a.el_type(i) == SEQ_TY).collect();
        if seqs.len() != 1 {
            return Err(E::Format("leever_chase_fix: LandBattle does not have exactly one Sequential").into());
        }
        let seq_el: usize = seqs[0];
        let sel_el: usize = (0..a.els.len())
            .find(|&i| {
                a.el_type(i) == BOOL_SEL_TY
                    && a.params[i].group(2).iter().any(|p| p.a as usize == verb_el)
                    && a.params[i].group(2).iter().any(|p| p.a as usize == seq_el)
            })
            .ok_or(E::Format("leever_chase_fix: LandBattle has no Wait/Run BoolSelector"))?;
        a.set_prop_s32(sel_el, "CalculateTiming", calc_timing)?;
        let mut swapped: usize = 0;
        let g2_b: usize = a.params[sel_el].pl[2][1] as usize;
        let g2_n: usize = a.params[sel_el].pl[2][0] as usize;
        for j in g2_b..g2_b + g2_n {
            let name: Option<&str> = a.pool.get(a.params[sel_el].plugs[j].b);
            if name == Some("True") {
                a.params[sel_el].plugs[j].a = seq_el as u32;
                swapped += 1;
            } else if name == Some("False") {
                a.params[sel_el].plugs[j].a = verb_el as u32;
                swapped += 1;
            }
        }
        if swapped != 2 {
            return Err(E::Format("leever_chase_fix: LandBattle BoolSelector lacks True/False plugs").into());
        }
        a.link_bool(sel_el, "Input", target_el as i16, valid_out)?;
    } else {
        return Err(E::Format("leever_chase_fix: LandBattle graph missing").into());
    }

    let run_new: String = ensure_global_or_pack_ainb(base_pack, rf, n, st, LEEVER_RUN, def.id)?;
    repoint_action_root_mod(base_pack, n, st, LEEVER_RUN, &run_new)?;
    if let Some((_, a)) = st.ainbs.get_mut(LEEVER_RUN) {
        if disable_forbid {
            cut_query_bools(a, FORBID_QUERY, "leever_chase_fix: Run does not have one forbid test", "leever_chase_fix: nothing reads Run forbid test")?;
        }
        let cancel_el: usize = (0..a.els.len())
            .find(|&i| {
                a.el_type(i) == BOOL_SEL_TY
                    && a.params[i].group(2).iter().any(|p| a.pool.get(p.b) == Some("True") && a.el_name(p.a as usize) == "ExecuteGenericBoolForceResult")
                    && a.params[i].group(2).iter().any(|p| a.pool.get(p.b) == Some("False") && a.el_name(p.a as usize) == "ExecuteGenericSetResultNone")
            })
            .ok_or(E::Format("leever_chase_fix: Run has no IsCancelMoveInSquadMode selector"))?;
        a.force_bool(cancel_el, "Input", false)?;
        let timer_q: usize = a
            .find_els("QueryVFRCounterF32Input")
            .into_iter()
            .next()
            .ok_or(E::Format("leever_chase_fix: Run has no VFR timer"))?;
        let timer_sel: usize = (0..a.els.len())
            .find(|&i| a.el_type(i) == BOOL_SEL_TY && a.input_ids(i, BOOL).into_iter().any(|g| a.input(BOOL, g).is_some_and(|x| x.src == timer_q as i16)))
            .ok_or(E::Format("leever_chase_fix: Run has no timer selector"))?;
        a.force_bool(timer_sel, "Input", false)?;
        let fwd_sel: usize = (0..a.els.len())
            .find(|&i| {
                a.el_type(i) == BOOL_SEL_TY
                    && a.input_ids(i, BOOL).into_iter().any(|g| a.input(BOOL, g).is_some_and(|x| x.src >= 0 && a.el_name(x.src as usize) == "QueryBSAGetActionVerbArgs"))
                    && a.params[i].group(2).iter().any(|p| {
                        a.pool.get(p.b) == Some("True")
                            && a.el_name(p.a as usize) == "ExecuteBlackboardSetVec3fToBlackBoard"
                            && a.prop_str(p.a as usize, "BlackboardKey") == Some("MoveDir")
                    })
            })
            .ok_or(E::Format("leever_chase_fix: Run has no Actor.Forward fallback selector"))?;
        a.force_bool(fwd_sel, "Input", false)?;
        let update_el: usize = a
            .find_els("ExecuteBlackboardSetVec3fToBlackBoard")
            .into_iter()
            .find(|&i| {
                if a.prop_str(i, "BlackboardKey") != Some("MoveDir") {
                    return false;
                }
                let Some(g) = a.find_in(i, VEC3F, "Vector") else {
                    return false;
                };
                let Some(inp) = a.input(VEC3F, g) else {
                    return false;
                };
                inp.src >= 0
                    && a.el_name(inp.src as usize) == "QueryMathCalcDirAndDistToTarget"
                    && a.prop_bool(inp.src as usize, "CalcOnXZPlane") == Some(true)
                    && a.prop_bool(inp.src as usize, "OutputOnlyOnEnter") == Some(false)
                    && a.find_in(inp.src as usize, VEC3F, "StartPosition")
                        .and_then(|sg| a.input(VEC3F, sg))
                        .is_some_and(|x| x.src >= 0 && a.el_name(x.src as usize) == "QueryActorGetPosition")
            })
            .ok_or(E::Format("leever_chase_fix: Run has no live TargetDirection MoveDir setter"))?;
        a.set_prop_bool(update_el, "ExecuteOnce", false)?;
        let repel_sel: usize = (0..a.els.len())
            .find(|&i| a.el_type(i) == BOOL_SEL_TY && a.input_ids(i, BOOL).into_iter().any(|g| a.input(BOOL, g).is_some_and(|x| x.src >= 0 && a.el_name(x.src as usize) == "QueryPhysicsIsRepeledByOtherLeever")))
            .ok_or(E::Format("leever_chase_fix: Run has no repel selector"))?;
        let chase_sim: usize = a.params[repel_sel]
            .group(2)
            .iter()
            .find(|p| a.pool.get(p.b) == Some("False") && a.el_type(p.a as usize) == SIM_TY)
            .map(|p| p.a as usize)
            .ok_or(E::Format("leever_chase_fix: Run has no chase Simultaneous node"))?;
        let b: u32 = a.params[chase_sim].group(2).first().ok_or(E::Format("leever_chase_fix: Run chase Simultaneous has no children"))?.b;
        a.params[chase_sim].add_plug(2, 0, Plug { a: update_el as u32, b, extra: Vec::new() })?;
        if hit_bounce {
            let hit_qs: Vec<usize> = a.find_els("QuerySensorHitGetAtHitInfo");
            let [hit_q] = hit_qs.as_slice() else {
                return Err(E::Format("leever_chase_fix: Run does not have one QuerySensorHitGetAtHitInfo").into());
            };
            let hit_q: usize = *hit_q;
            let (hit_sel, hit_out): (usize, i16) = (0..a.els.len())
                .filter(|&i| a.el_type(i) == BOOL_SEL_TY)
                .find_map(|i| {
                    let g: usize = a.find_in(i, BOOL, "Input")?;
                    let inp: Input = a.input(BOOL, g)?;
                    (inp.src == hit_q as i16).then_some((i, inp.plug))
                })
                .ok_or(E::Format("leever_chase_fix: Run has no AtHitInfo selector"))?;
            a.force_bool(hit_sel, "Input", false)?;
            let bounce_sel: usize = (0..a.els.len())
                .find(|&i| a.el_type(i) == BOOL_SEL_TY && a.params[i].group(2).iter().any(|p| a.pool.get(p.b) == Some("False") && p.a as usize == repel_sel))
                .ok_or(E::Format("leever_chase_fix: Run has no hit bounce selector"))?;
            let bounce_seq: usize = a.params[bounce_sel]
                .group(2)
                .iter()
                .find(|p| a.pool.get(p.b) == Some("True") && a.el_type(p.a as usize) == SEQ_TY)
                .map(|p| p.a as usize)
                .ok_or(E::Format("leever_chase_fix: Run bounce selector has no Sequential True branch"))?;
            let bounce_state: usize = a.params[bounce_seq]
                .group(2)
                .iter()
                .find(|p| a.el_type(p.a as usize) == STATE_TY)
                .map(|p| p.a as usize)
                .ok_or(E::Format("leever_chase_fix: Run bounce Sequential has no State child"))?;
            let bounce_sim: usize = a.params[bounce_state]
                .group(2)
                .iter()
                .find(|p| a.pool.get(p.b) == Some("Update") && a.el_type(p.a as usize) == SIM_TY)
                .map(|p| p.a as usize)
                .ok_or(E::Format("leever_chase_fix: Run bounce State has no Update Simultaneous"))?;
            let invert_el: usize = a
                .find_els("ExecuteBlackboardSetVec3fToBlackBoard")
                .into_iter()
                .find(|&i| {
                    a.prop_str(i, "BlackboardKey") == Some("MoveDir")
                        && a.find_in(i, VEC3F, "Vector")
                            .and_then(|g| a.input(VEC3F, g))
                            .is_some_and(|x| x.src >= 0 && a.el_name(x.src as usize) == "QueryMathInvertVecotr3f")
                })
                .ok_or(E::Format("leever_chase_fix: Run has no inverted MoveDir setter"))?;
            a.link_bool(bounce_sel, "Input", hit_q as i16, hit_out)?;
            let bsel_b: usize = a.params[bounce_sel].pl[2][1] as usize;
            let bsel_n: usize = a.params[bounce_sel].pl[2][0] as usize;
            let mut rerouted_sel: usize = 0;
            for j in bsel_b..bsel_b + bsel_n {
                if a.pool.get(a.params[bounce_sel].plugs[j].b) == Some("True") {
                    a.params[bounce_sel].plugs[j].a = bounce_state as u32;
                    rerouted_sel += 1;
                }
            }
            if rerouted_sel != 1 {
                return Err(E::Format("leever_chase_fix: Run bounce selector lacks True plug").into());
            }
            let bst_b: usize = a.params[bounce_state].pl[2][1] as usize;
            let bst_n: usize = a.params[bounce_state].pl[2][0] as usize;
            let mut rerouted_enter: usize = 0;
            for j in bst_b..bst_b + bst_n {
                if a.pool.get(a.params[bounce_state].plugs[j].b) == Some("Enter") {
                    a.params[bounce_state].plugs[j].a = invert_el as u32;
                    rerouted_enter += 1;
                }
            }
            if rerouted_enter != 1 {
                return Err(E::Format("leever_chase_fix: Run bounce State lacks Enter plug").into());
            }
            for j in (0..a.params[bounce_sim].group(2).len()).rev() {
                let kid: usize = a.params[bounce_sim].group(2)[j].a as usize;
                let is_repel_cnt: bool = a.el_name(kid) == "ExecuteBlackboardSetS32" && a.prop_str(kid, "BlackboardKey") == Some("RepelledCount");
                let is_sand_sel: bool = a.el_type(kid) == BOOL_SEL_TY;
                if is_repel_cnt || is_sand_sel {
                    a.params[bounce_sim].remove_plug(2, j)?;
                }
            }
            let pause_at: usize = a.add_node(&Spec::node("ExecuteSensorHitPauseAlwaysEntityAt", "leever:hit_bounce_pause_at"))?;
            let sim_b: u32 = a.params[bounce_sim].group(2).first().ok_or(E::Format("leever_chase_fix: Run bounce Simultaneous has no children"))?.b;
            a.params[bounce_sim].add_plug(2, 0, Plug { a: pause_at as u32, b: sim_b, extra: Vec::new() })?;
        }
    }

    if disable_forbid {
        let dis_old: &str = if base_pack.iter().any(|e| e.name == LEEVER_BIG_DISAPPEAR) { LEEVER_BIG_DISAPPEAR } else { LEEVER_DISAPPEAR };
        let dis_new: String = ensure_global_or_pack_ainb(base_pack, rf, n, st, dis_old, def.id)?;
        repoint_action_root_mod(base_pack, n, st, dis_old, &dis_new)?;
        if let Some((_, da)) = st.ainbs.get_mut(dis_old) {
            cut_query_bools(da, FORBID_QUERY, "leever_chase_fix: Disappear does not have one forbid test", "leever_chase_fix: nothing reads Disappear forbid test")?;
        }
    }

    let (brain_key, _): (String, String) = ensure_bsa_slot_ainb(base_pack, rf, n, st, "BrainAinPath", at, def.id)?;
    if let Some((_, ba)) = st.ainbs.get_mut(&brain_key) {
        let searches: Vec<usize> = ba.find_els(TARGET_SEARCH);
        let [search] = searches.as_slice() else {
            return Err(E::Format("leever_chase_fix: brain root does not have one PerceptionTargetSearchAndSet").into());
        };
        ba.force_s32(*search, "SenseType", sense_type)?;
    }

    if remap_run
        && let Some(ref root_old) = n.root
    {
        let root_new: String = st.ensure_ainb(base_pack, n, root_old)?;
        st.repoint_ainb(base_pack, n, root_old, &root_new, &mut BS::new())?;
        if let Some((_, ra)) = st.ainbs.get_mut(root_old) {
            let mut rush_idx: Option<usize> = None;
            let mut run_idx: Option<usize> = None;
            let ncmd: usize = ra.cmds.len() / CMD_BYTES;
            for c in 0..ncmd {
                let off: usize = c * CMD_BYTES;
                let name_off: u32 = u32::from_le_bytes([ra.cmds[off], ra.cmds[off + 1], ra.cmds[off + 2], ra.cmds[off + 3]]);
                match ra.pool.get(name_off) {
                    Some("RushAttack") => rush_idx = Some(off),
                    Some("Run") => run_idx = Some(off),
                    _ => {}
                }
            }
            let (Some(rush_off), Some(run_off)) = (rush_idx, run_idx) else {
                return Err(E::Format("leever_chase_fix: action root lacks RushAttack or Run command").into());
            };
            let target: [u8; 4] = [ra.cmds[rush_off + 0x14], ra.cmds[rush_off + 0x15], ra.cmds[rush_off + 0x16], ra.cmds[rush_off + 0x17]];
            ra.cmds[run_off + 0x14..run_off + 0x18].copy_from_slice(&target);
        }
    }
    Ok(())
}

pub(super) fn apply_gerudo_open_battle(
    def: &BehaviorCardDef,
    base_pack: &[Entry],
    n: &Names,
    st: &mut State,
    at: usize,
    values: &[(String, J)],
) -> Result<(), Fail> {
    let disable_spin: bool = param_bool(def, values, "disable_arrest_spin", at)?;
    let arrest_key: String = param_str(def, values, "arrest_bb_key", at)?;
    let blank_events: String = param_str(def, values, "blank_boss_events", at)?;
    let battle_pres: String = param_str(def, values, "battle_presentation_ref", at)?;
    let use_death: bool = param_bool(def, values, "use_private_death_table", at)?;

    if disable_spin {
        let spin_old: String = base_pack
            .iter()
            .find(|e| e.name.ends_with(".action.LargeAttack.module.ainb"))
            .map(|e| e.name.clone())
            .ok_or(E::Format("gerudo_open_battle: pack has no LargeAttack module"))?;
        let spin_new: String = st.ensure_ainb(base_pack, n, &spin_old)?;
        st.repoint_ainb(base_pack, n, &spin_old, &spin_new, &mut BS::new())?;
        let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&spin_old).ok_or(E::Format("gerudo_open_battle: LargeAttack module missing"))?;
        let sets: Vec<usize> = a.find_els(GERUDO_SET_BOOL).into_iter().filter(|i| a.prop_str(*i, "BlackboardKey") == Some(arrest_key.as_str())).collect();
        let [set] = sets.as_slice() else {
            return Err(E::Format("gerudo_open_battle: spin attack does not set the arrest request once").into());
        };
        if let Ok((p, pos)) = a.parent_of(*set) {
            let kids: Vec<usize> = a.params[p].group(2).iter().map(|k| k.a as usize).collect();
            let [x, y] = kids.as_slice() else {
                return Err(E::Format("gerudo_open_battle: node above arrest request is not a two-way switch").into());
            };
            let other: usize = if *x == *set { *y } else { *x };
            if a.el_type(p) != SWITCH || a.el_name(other) != GERUDO_IDLE {
                return Err(E::Format("gerudo_open_battle: arrest request is not behind a switch with an idle other side").into());
            }
            a.params[p].plugs[pos].a = other as u32;
        }
    }

    if !blank_events.is_empty() {
        let gpt_key: String = st.ensure_gpt(base_pack, n)?.ok_or(E::Format("gerudo_open_battle: actor has no GameParameterTableRef"))?;
        let boss_old: String = refd_opt(base_pack, &gpt_key, "Components/DungeonBossCommonParam")
            .ok_or(E::Format("gerudo_open_battle: GameParameterTable has no DungeonBossCommonParam"))?;
        let boss_new: String = format!("Game/DungeonBossCommonParam/{}_01.game__enemy__DungeonBossCommonParam.bgyml", n.enemy);
        st.ensure_byml(base_pack, &boss_old, boss_new.clone())?;
        if let Some((_, gby)) = st.bymls.get_mut(&gpt_key)
            && let Some(c) = gby.root.get_mut("Components")
        {
            c.set("DungeonBossCommonParam", Nd::Str(format!("?{boss_new}")));
        }
        let (_, bby): &mut (String, By) = st.bymls.get_mut(&boss_old).ok_or(E::Format("gerudo_open_battle: DungeonBossCommonParam missing"))?;
        let ev: &mut Nd = bby.root.get_mut(GERUDO_EVENTS).ok_or(E::Format("gerudo_open_battle: boss parameters have no EventStartParameters"))?;
        for k in blank_events.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let e: &mut Nd = ev.get_mut(k).ok_or_else(|| E::Msg(format!("gerudo_open_battle: boss parameters have no {k} event")))?;
            if e.get("EventStartConditionType").is_none() || !e.set(GERUDO_EVENT_NAME, Nd::Str(String::new())) {
                return Err(E::Msg(format!("gerudo_open_battle: {k} event has no start condition")).into());
            }
            if let Nd::Map(m) = e {
                m.retain(|(name, _)| name != GERUDO_DREAM_NAME);
            }
        }
    }

    if !battle_pres.is_empty() {
        find_entry(base_pack, &battle_pres)?;
        st.set_actor_ref("BattlePresentationRef", &battle_pres);
    }

    if use_death {
        let death_old: String = st.resolve_and_wire_data(base_pack, n, DEATH_PARAM, at)?;
        let proc_path: String = format!("System/CombinationDataTableData/{}_game__death__DeathReasonProcedures.pp__CombinationDataTableData.bgyml", n.enemy);
        if let Some((_, dby)) = st.bymls.get_mut(&death_old) {
            dby.root.set("DeathProcedures", Nd::Str(pk::work(&proc_path)));
        }
    }

    Ok(())
}

pub(super) fn apply_custom_ground_drop(
    def: &BehaviorCardDef,
    base_pack: &[Entry],
    rf: &mut Romfs,
    n: &Names,
    st: &mut State,
    at: usize,
    values: &[(String, J)],
) -> Result<(), Fail> {
    let drop_actor: String = param_str(def, values, "drop_actor", at)?;
    let drop_count: i32 = param_s32(def, values, "drop_count", at)?;
    let drop_prob: i32 = param_s32(def, values, "drop_probability", at)?;
    let bad_luck: f32 = param_f32(def, values, "bad_luck_rate", at)?;
    let type_hash: i32 = param_s32(def, values, "drop_type_hash", at)?;

    let actor_path: String = pk::actor_file(&n.base);
    let dp_old: String = refd_opt(base_pack, &actor_path, &format!("Components/{DROP_KEY}"))
        .ok_or(E::Format("custom_ground_drop: actor has no DropRef"))?;
    let dp_new: String = format!("Component/DropParam/{}.game__component__DropParam.bgyml", n.enemy);
    let dt_new: String = format!("Drop/DropTable/{}.game__drop__DropTable.bgyml", n.enemy);
    let ds_new: String = format!("Drop/DropSubTable/{}.game__drop__DropSubTable.bgyml", n.enemy);

    let dp_np: String = st.ensure_byml(base_pack, &dp_old, dp_new)?;
    if let Some((_, dpy)) = st.bymls.get_mut(&dp_old) {
        if !matches!(dpy.root.get("DropTableResourceList"), Some(Nd::Arr(_))) {
            return Err(E::Format("custom_ground_drop: DropParam has no DropTableResourceList").into());
        }
        dpy.root.set("DropTableResourceList", Nd::Arr(vec![Nd::Str(pk::work(&dt_new))]));
    }
    st.set_actor_ref(DROP_KEY, &dp_np);

    st.ensure_byml(base_pack, DROP_TABLE_NONE, dt_new)?;
    if let Some((_, dty)) = st.bymls.get_mut(DROP_TABLE_NONE) {
        if !matches!(dty.root.get("SubTableList"), Some(Nd::Arr(_))) {
            return Err(E::Format("custom_ground_drop: DropTable has no SubTableList").into());
        }
        dty.root.set("SubTableList", Nd::Arr(vec![Nd::Str(pk::work(&ds_new))]));
        dty.root.remove("DropTableName");
    }

    let sub_raw: Vec<u8> = if let Some(e) = base_pack.iter().find(|e| e.name == DROP_SUB_NONE) {
        e.data.clone()
    } else {
        let donor: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(DROP_SUB_DONOR))?)?;
        let se: &Entry = find_entry(&donor, DROP_SUB_NONE)?;
        st.add_peer(se.name.clone(), se.data.len());
        se.data.clone()
    };
    let mut sy: By = By::parse(&sub_raw)?;
    let item: Nd = Nd::Map(vec![
        ("BadLuckValueRate".to_string(), Nd::F32(bad_luck)),
        ("DropActorName".to_string(), Nd::Str(format!("Work/Actor/{drop_actor}.engine__actor__ActorParam.gyml"))),
        ("DropCreateCount".to_string(), Nd::U32(drop_count.max(0) as u32)),
        ("DropProbability".to_string(), Nd::I32(drop_prob)),
        ("IsReplace".to_string(), Nd::Bool(true)),
        ("MostDepletedResource".to_string(), Nd::Arr(Vec::new())),
        ("Type".to_string(), Nd::U32(type_hash as u32)),
    ]);
    sy.root.set("Items", Nd::Arr(vec![item]));
    st.bymls.insert(DROP_SUB_NONE.to_string(), (ds_new, sy));
    Ok(())
}

fn vec3_node(x: f32, y: f32, z: f32) -> Nd {
    Nd::Map(vec![("X".to_string(), Nd::F32(x)), ("Y".to_string(), Nd::F32(y)), ("Z".to_string(), Nd::F32(z))])
}

pub(super) fn apply_shockwave_hitbox(
    def: &BehaviorCardDef,
    rf: &mut Romfs,
    n: &Names,
    st: &mut State,
    at: usize,
    values: &[(String, J)],
) -> Result<(), Fail> {
    let top_y: f32 = param_f32(def, values, "top_y", at)?;
    let bottom_y: f32 = param_f32(def, values, "bottom_y", at)?;
    let radius: f32 = param_f32(def, values, "radius", at)?.max(0.1);
    let ignore_occlusion: bool = param_bool(def, values, "ignore_occlusion", at)?;
    let hits_enemies: bool = param_bool(def, values, "hits_enemies", at)?;
    let hi: f32 = top_y.max(bottom_y);
    let lo: f32 = top_y.min(bottom_y);
    let base_es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(SHOCKWAVE_ACTOR))?)?;
    let mut new_es: Vec<Entry> = base_es.clone();
    let idx: usize = new_es
        .iter()
        .position(|e| e.name == SHOCKWAVE_ATK_SHAPE)
        .ok_or_else(|| E::Msg(format!("shockwave_hitbox: {SHOCKWAVE_ACTOR} has no {SHOCKWAVE_ATK_SHAPE}")))?;
    let mut y: By = By::parse(&new_es[idx].data)?;
    let center_y: f32 = (hi + lo) * 0.5;
    let h: f32 = hi - lo;
    let vol: f32 = std::f32::consts::PI * radius * radius * (h + (4.0 / 3.0) * radius);
    let auto_calc: Nd = Nd::Map(vec![
        ("Axis".to_string(), vec3_node(0.0, 0.0, 0.0)),
        ("Center".to_string(), vec3_node(0.0, center_y, 0.0)),
        ("Max".to_string(), vec3_node(radius, hi + radius, radius)),
        ("Min".to_string(), vec3_node(-radius, lo - radius, -radius)),
        ("Tensor".to_string(), vec3_node(0.4, 0.4, 0.4)),
        ("Volume".to_string(), Nd::F32(vol)),
    ]);
    let capsule: Nd = Nd::Map(vec![
        ("CenterA".to_string(), vec3_node(0.0, hi, 0.0)),
        ("CenterB".to_string(), vec3_node(0.0, lo, 0.0)),
        ("MaterialPresets".to_string(), Nd::Arr(vec![Nd::Str("Material_Character".to_string())])),
        ("Radius".to_string(), Nd::F32(radius)),
    ]);
    y.root = Nd::Map(vec![("AutoCalc".to_string(), auto_calc), ("Capsule".to_string(), Nd::Arr(vec![capsule]))]);
    new_es[idx].data = y.write()?;
    if (ignore_occlusion || hits_enemies)
        && let Some(sidx) = new_es.iter().position(|e| e.name == SHOCKWAVE_SENSOR_HIT)
    {
        let mut sy: By = By::parse(&new_es[sidx].data)?;
        if ignore_occlusion {
            sy.root.set("IsIgnoreOcclusionCheckAtHit", Nd::Bool(true));
        }
        if hits_enemies {
            sy.root.set("IsThroughSameAffiliation", Nd::Bool(false));
        }
        new_es[sidx].data = sy.write()?;
    }
    if hits_enemies {
        if let Some(ridx) = new_es.iter().position(|e| e.name == SHOCKWAVE_ATK_RB) {
            let mut ry: By = By::parse(&new_es[ridx].data)?;
            ry.root.set("LayerSensor", Nd::Str("AttackAll".to_string()));
            new_es[ridx].data = ry.write()?;
        }
        if let Some(cidx) = new_es.iter().position(|e| e.name == SHOCKWAVE_CC_VANILLA) {
            let mut cy: By = By::parse(&new_es[cidx].data)?;
            cy.root.set("LayerHitMask", Nd::Str("AttackAllReceipt".to_string()));
            let cc_data: Vec<u8> = cy.write()?;
            new_es.push(Entry { name: SHOCKWAVE_CC_ALL.to_string(), data: cc_data });
        }
        if let Some(csidx) = new_es.iter().position(|e| e.name == SHOCKWAVE_CTRL_SET) {
            let mut csy: By = By::parse(&new_es[csidx].data)?;
            if let Some(arr) = csy.root.get_mut("CColSensorNamePathAry").and_then(Nd::as_arr_mut) {
                for item in arr.iter_mut() {
                    if item.get("Name").and_then(Nd::as_str) == Some("AtkBody") {
                        item.set("FilePath", Nd::Str(SHOCKWAVE_CC_ALL_REF.to_string()));
                    }
                }
            }
            new_es[csidx].data = csy.write()?;
        }
        let atk_hash: u32 = crate::murmur::murmur3_32(SHOCKWAVE_ATK_ID.as_bytes(), 0);
        if let Some(aidx) = new_es.iter().position(|e| e.name == SHOCKWAVE_ATK_PARAM) {
            let mut ay: By = By::parse(&new_es[aidx].data)?;
            if let Some(arr) = ay.root.get_mut("AttackParams").and_then(Nd::as_arr_mut) {
                for item in arr.iter_mut() {
                    item.set("AttackIdentifier", Nd::Str(SHOCKWAVE_ATK_ID.to_string()));
                    item.set("AttackIdentifierHash", Nd::U32(atk_hash));
                }
            }
            new_es[aidx].data = ay.write()?;
        }
        if let Some(sidx) = base_es.iter().position(|e| e.name == SHOCKWAVE_SENSOR_HIT) {
            let mut own_sh: By = By::parse(&base_es[sidx].data)?;
            own_sh.root.set("IsForceUseDynamicObjOccluCheck", Nd::Bool(false));
            own_sh.root.set("IsThroughSameAffiliation", Nd::Bool(true));
            own_sh.root.set("IsUseAlwaysEntityAt", Nd::Bool(false));
            let bl_entry: Nd = Nd::Map(vec![
                ("AttackIdentifier".to_string(), Nd::Arr(vec![Nd::Str(SHOCKWAVE_ATK_ID.to_string())])),
                ("AttackIdentifierHash".to_string(), Nd::Arr(vec![Nd::U32(atk_hash)])),
                ("ExternalDamageAttributes".to_string(), Nd::Arr(Vec::new())),
                ("ExternalDamageElements".to_string(), Nd::Arr(Vec::new())),
                ("ExternalDamageTypes".to_string(), Nd::Arr(Vec::new())),
            ]);
            own_sh.root.set("DamageBlackList", Nd::Arr(vec![bl_entry]));
            let own_sh_path: String = format!("Component/SensorHitParam/{}.game__component__SensorHitParam.bgyml", n.enemy);
            let own_sh_data: Vec<u8> = own_sh.write()?;
            st.add_peer(SHOCKWAVE_SENSOR_HIT.to_string(), base_es[sidx].data.len());
            st.add_own_raw(own_sh_path.clone(), own_sh_data);
            st.set_actor_ref("SensorHitRef", &own_sh_path);
        }
    }
    st.add_extra_pack(SHOCKWAVE_ACTOR.to_string(), None, base_es, new_es);
    Ok(())
}

pub(super) fn apply_fire_breath_clearance(
    def: &BehaviorCardDef,
    base_pack: &[Entry],
    n: &Names,
    st: &mut State,
    at: usize,
    values: &[(String, J)],
) -> Result<(), Fail> {
    let radius: f32 = param_f32(def, values, "radius", at)?.max(0.05);
    let ignore_terrain: bool = param_bool(def, values, "ignore_terrain", at)?;
    let Some(ref module_path) = n.module else {
        return Err(E::Format("fire_breath_clearance: base pack has no basicattack module").into());
    };
    let new_path: String = st.ensure_ainb(base_pack, n, module_path)?;
    st.repoint_ainb(base_pack, n, module_path, &new_path, &mut BS::new())?;
    let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(module_path).ok_or(E::Format("fire_breath_clearance: missing basicattack ainb"))?;
    let mut touched: usize = 0;
    for i in a.find_els(SPHERE_CAST_QUERY) {
        if a.find_in(i, F32_IN, "Radius").is_some() {
            a.force_f32(i, "Radius", radius)?;
            touched += 1;
        }
        if ignore_terrain && a.find_in(i, 0, "LayerHitMaskEntity").is_some() {
            a.force_s32(i, "LayerHitMaskEntity", 0)?;
        }
    }
    if touched == 0 {
        return Err(E::Format("fire_breath_clearance: basicattack has no sphere cast Radius input").into());
    }
    Ok(())
}

fn check_actor_token(def: &BehaviorCardDef, at: usize, name: &str, val: &str) -> Result<(), Fail> {
    if val.is_empty() || val.contains('/') || val.contains('\\') || val.contains("..") {
        return Err(Refusal::new(Kind::BadValue, format!("{}: invalid {name} '{val}'", def.id)).at_change(at).at_card(def.id).into());
    }
    Ok(())
}

pub(super) fn apply_attach_shooter_projectile(
    def: &BehaviorCardDef,
    rf: &mut Romfs,
    n: &Names,
    st: &mut State,
    at: usize,
    values: &[(String, J)],
) -> Result<(), Fail> {
    let donor_actor: String = param_str(def, values, "donor_actor", at)?;
    let donor_projectile: String = param_str(def, values, "donor_projectile", at)?;
    let projectile_name: String = param_str(def, values, "projectile_name", at)?;
    let range: f32 = param_f32(def, values, "range", at)?;
    let radius_scale: f32 = param_f32(def, values, "radius_scale", at)?;
    let power_rate: f32 = param_f32(def, values, "power_rate", at)?;
    let damage: i32 = param_s32(def, values, "damage", at)?;

    check_actor_token(def, at, "donor_actor", &donor_actor)?;
    check_actor_token(def, at, "donor_projectile", &donor_projectile)?;
    check_actor_token(def, at, "projectile_name", &projectile_name)?;
    for (nm, v) in [("range", range), ("radius_scale", radius_scale), ("power_rate", power_rate)] {
        if !v.is_finite() || v <= 0.0 {
            return Err(Refusal::new(Kind::BadValue, format!("attach_shooter_projectile: {nm} must be positive and finite")).at_change(at).at_card(def.id).into());
        }
    }
    if damage < 0 {
        return Err(Refusal::new(Kind::BadValue, "attach_shooter_projectile: damage must be non-negative".to_string()).at_change(at).at_card(def.id).into());
    }

    let proj_base: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(&donor_projectile))?)?;
    let mut proj_new: Vec<Entry> = proj_base.clone();
    let proj_actor_path: String = pk::actor_file(&donor_projectile);
    let mut proj_refs: Vec<(&str, String)> = Vec::new();
    if let Some(bb_info_old) = refd_opt(&proj_base, &proj_actor_path, "Components/BlackboardRef") {
        let mut info_by: By = By::parse(&find_entry(&proj_base, &bb_info_old)?.data)?;
        let bb_table_new: String = format!("Component/Blackboard/BlackboardParamTable/{projectile_name}.engine__component__BlackboardParamTable.bgyml");
        let bb_info_new: String = format!("Component/Blackboard/BlackboardInfo/{projectile_name}.engine__component__BlackboardInfo.bgyml");
        if let Some(Nd::Arr(tables)) = info_by.root.get_mut("BlackboardParamTables")
            && let Some(first_str) = tables.first().and_then(Nd::as_str).map(str::to_string)
            && let Some(tbl_old) = resolve_ref(&first_str)
            && let Some(tbl_entry) = proj_base.iter().find(|e| e.name == tbl_old)
        {
            let mut tbl_by: By = By::parse(&tbl_entry.data)?;
            if let Some(Nd::Arr(f32s)) = tbl_by.root.get_mut("BlackboardParamF32Array") {
                for row in f32s.iter_mut() {
                    match row.get("BBKey").and_then(Nd::as_str) {
                        Some("BeamPowerRate") => {
                            row.set("InitVal", Nd::F32(power_rate));
                        }
                        Some("BeamosBeamRange") => {
                            row.set("InitVal", Nd::F32(range));
                            row.set("IsInstanceParam", Nd::Bool(false));
                        }
                        Some("BeamRadiusScale") => {
                            row.set("InitVal", Nd::F32(radius_scale));
                        }
                        _ => {}
                    }
                }
            }
            if let Some(Nd::Arr(s32s)) = tbl_by.root.get_mut("BlackboardParamS32Array") {
                for row in s32s.iter_mut() {
                    if row.get("BBKey").and_then(Nd::as_str) == Some("BeamosBeamDamage") {
                        row.set("InitVal", Nd::I32(damage));
                    }
                }
            }
            tables[0] = Nd::Str(pk::work(&bb_table_new));
            proj_new.push(Entry { name: bb_table_new, data: tbl_by.write()? });
        }
        proj_new.push(Entry { name: bb_info_new.clone(), data: info_by.write()? });
        proj_refs.push(("BlackboardRef", format!("?{bb_info_new}")));
    }
    let proj_ap: Vec<u8> = pk::actor_param_with(&donor_projectile, &proj_refs)?;
    proj_new.push(Entry { name: pk::actor_file(&projectile_name), data: proj_ap });
    st.add_extra_pack(projectile_name.clone(), Some(donor_projectile.clone()), proj_base, proj_new);

    let donor_es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(&donor_actor))?)?;
    let shooter_src: String = refd_opt(&donor_es, &pk::actor_file(&donor_actor), "Components/ShooterRef")
        .ok_or_else(|| E::Msg(format!("attach_shooter_projectile: {donor_actor} has no ShooterRef")))?;
    let shooter_entry: &Entry = find_entry(&donor_es, &shooter_src)?;
    let mut shooter_by: By = By::parse(&shooter_entry.data)?;
    let settings: &mut Vec<Nd> = shooter_by
        .root
        .get_mut("ShootableActorSettings")
        .and_then(Nd::as_arr_mut)
        .ok_or(E::Format("attach_shooter_projectile: ShooterParam has no ShootableActorSettings"))?;
    let first: &mut Nd = settings.first_mut().ok_or(E::Format("attach_shooter_projectile: ShootableActorSettings is empty"))?;
    first.set("Actor", Nd::Str(pk::work(&pk::actor_file(&projectile_name))));
    let shooter_new: String = format!("Component/ShooterParam/{}.game__component__ShooterParam.bgyml", n.enemy);
    st.add_peer(shooter_src.clone(), shooter_entry.data.len());
    st.bymls.insert(shooter_src, (shooter_new.clone(), shooter_by));
    st.set_actor_ref("ShooterRef", &shooter_new);
    Ok(())
}

const SW_LAND_AINB: &str = "AI/Enemy_Skullwalltula_LandBattle.actionseq.root.ainb";
const SW_BACK_HOME_AINB: &str = "AI/SkullwalltulaBackHome.module.ainb";
const SW_WAIT_AINB: &str = "AI/SkullwalltulaWait.module.ainb";
const SW_MOVE_FREE: &str = "ExecutePhysicsSetCharacterMoveStateFree";
const SW_HOME_POS: &str = "QueryActorGetHomePosition";
const SW_ACTOR_POS: &str = "QueryActorGetPosition";
const SW_DIST_Q: &str = "QueryMathCalcVectorDistance";
const SW_LEQ_F32: &str = "SelectorMathLessOrEqualF32";
const SW_APPROACH_SPEED: &str = "QueryApproachSpeed";
const SW_DIV_F32: &str = "QueryMathDivF32";
const SW_FORCE_RESULT: &str = "SelectorGenericForceResult";
const SW_PHYSICS_REF: &str = "PhysicsRef";

fn sw_home_readers(a: &Ainb) -> Res<Vec<(usize, String)>> {
    let home_els: Vec<usize> = a.find_els(SW_HOME_POS);
    if home_els.is_empty() {
        return Err(E::Msg(format!("skullwalltula_floor_mode: {SW_BACK_HOME_AINB} lacks {SW_HOME_POS}")));
    }
    let mut readers: Vec<(usize, String)> = Vec::new();
    for i in 0..a.els.len() {
        for g in a.input_ids(i, VEC3F) {
            let Some(x) = a.input(VEC3F, g) else {
                continue;
            };
            if home_els.iter().any(|&h| x.src == h as i16) {
                readers.push((i, a.s(x.name).to_string()));
            }
        }
    }
    if readers.is_empty() {
        return Err(E::Msg(format!("skullwalltula_floor_mode: {SW_BACK_HOME_AINB} has no {SW_HOME_POS} readers")));
    }
    Ok(readers)
}

fn sw_set_dist_stop(a: &mut Ainb, stop_dist: f32) -> Res<()> {
    let dist_els: Vec<usize> = a.find_els(SW_DIST_Q);
    let mut touched: usize = 0;
    for i in a.find_els(SW_LEQ_F32) {
        let reads_dist: bool = a
            .find_in(i, F32_IN, "F32")
            .and_then(|g| a.input(F32_IN, g))
            .is_some_and(|x| dist_els.iter().any(|&d| x.src == d as i16));
        if reads_dist {
            a.force_f32(i, "F32Base", stop_dist)?;
            touched += 1;
        }
    }
    if touched == 0 {
        return Err(E::Msg(format!("skullwalltula_floor_mode: {SW_BACK_HOME_AINB} has no distance stop selector")));
    }
    Ok(())
}

fn replace_exact_str(node: &mut Nd, from: &str, to: &str) -> usize {
    match node {
        Nd::Str(s) if s == from => {
            *s = to.to_string();
            1
        }
        Nd::Arr(items) => items.iter_mut().map(|x| replace_exact_str(x, from, to)).sum(),
        Nd::Map(pairs) => pairs.iter_mut().map(|(_, v)| replace_exact_str(v, from, to)).sum(),
        _ => 0,
    }
}

pub(super) fn apply_skullwalltula_floor_mode(
    def: &BehaviorCardDef,
    base_pack: &[Entry],
    rf: &mut Romfs,
    n: &Names,
    st: &mut State,
    at: usize,
    values: &[(String, J)],
) -> Result<(), Fail> {
    let crawl_speed: f32 = param_f32(def, values, "crawl_speed", at)?;
    let attack_range: f32 = param_f32(def, values, "attack_range", at)?;
    let attack_cooldown: f32 = param_f32(def, values, "attack_cooldown_frames", at)?;
    let ground_physics: bool = param_bool(def, values, "ground_physics", at)?;
    if crawl_speed <= 0.0 || attack_range <= 0.0 || attack_cooldown < 1.0 {
        return Err(Refusal::new(Kind::BadValue, "skullwalltula_floor_mode: speed, range, and cooldown must be positive").at_change(at).at_card(def.id).into());
    }

    if ground_physics {
        let (brain_key, _): (String, String) = ensure_bsa_slot_ainb(base_pack, rf, n, st, "BrainAinPath", at, def.id)?;
        if let Some((_, br)) = st.ainbs.get_mut(&brain_key) {
            let free_els: Vec<usize> = br.find_els(SW_MOVE_FREE);
            let free_el: usize = *free_els.first().ok_or_else(|| E::Msg(format!("{}: {brain_key} lacks {SW_MOVE_FREE}", def.id)))?;
            let (sim_el, pos): (usize, usize) = (0..br.els.len())
                .filter(|&i| br.el_type(i) == SIM_TY)
                .find_map(|i| br.params.get(i).and_then(|p| p.group(2).iter().position(|pl| pl.a as usize == free_el)).map(|pos| (i, pos)))
                .ok_or_else(|| E::Msg(format!("{}: {SW_MOVE_FREE} not under Simultaneous in {brain_key}", def.id)))?;
            br.params[sim_el].remove_plug(2, pos)?;
        }

        let actor: String = pk::actor_file(&n.base);
        let phys_old: String = refd_opt(base_pack, &actor, &format!("Components/{SW_PHYSICS_REF}"))
            .ok_or_else(|| Refusal::new(Kind::DataFile, format!("{} has no {SW_PHYSICS_REF}", n.base)).at_change(at).at_card(def.id))?;
        let ctrl_old: String = refd_opt(base_pack, &phys_old, "ControllerSetPath")
            .ok_or_else(|| Refusal::new(Kind::DataFile, format!("{} PhysicsParam has no ControllerSetPath", n.base)).at_change(at).at_card(def.id))?;
        let ctrl_by: By = By::parse(&find_entry(base_pack, &ctrl_old)?.data)?;
        let Nd::Arr(mrbs) = ctrl_by
            .root
            .get("MatterRigidBodyNamePathAry")
            .ok_or_else(|| Refusal::new(Kind::DataFile, format!("{ctrl_old} lacks MatterRigidBodyNamePathAry")).at_change(at).at_card(def.id))?
        else {
            return Err(E::Format("skullwalltula_floor_mode: MatterRigidBodyNamePathAry is not an array").into());
        };
        let mrb_ref: &str = mrbs
            .first()
            .and_then(|m| m.get("FilePath"))
            .and_then(Nd::as_str)
            .ok_or(E::Format("skullwalltula_floor_mode: MatterRigidBodyNamePathAry[0] lacks FilePath"))?;
        let mrb_old: String = resolve_ref(mrb_ref).ok_or_else(|| E::Msg(format!("skullwalltula_floor_mode: bad FilePath {mrb_ref}")))?;
        let mrb_new: String = st.ensure_byml(base_pack, &mrb_old, n.new(&mrb_old))?;
        if let Some((_, mby)) = st.bymls.get_mut(&mrb_old) {
            mby.root.set("SubLayerEntity", Nd::Str("Enemy".to_string()));
            mby.root.set("ContactMassScalePushedCharacter", Nd::F32(1.0));
        }
        let ctrl_new: String = st.ensure_byml(base_pack, &ctrl_old, n.new(&ctrl_old))?;
        if let Some((_, cby)) = st.bymls.get_mut(&ctrl_old) {
            let hits: usize = replace_exact_str(&mut cby.root, &pk::work(&mrb_old), &pk::work(&mrb_new));
            if hits == 0 {
                return Err(E::Msg(format!("skullwalltula_floor_mode: {ctrl_old} does not reference {mrb_old}")).into());
            }
        }
        let phys_new: String = st.ensure_byml(base_pack, &phys_old, n.new(&phys_old))?;
        if let Some((_, pby)) = st.bymls.get_mut(&phys_old) {
            pby.root.set("ControllerSetPath", Nd::Str(pk::work(&ctrl_new)));
        }
        st.set_actor_ref(SW_PHYSICS_REF, &phys_new);
    }

    let back_new: String = st.ensure_ainb(base_pack, n, SW_BACK_HOME_AINB)?;
    let (back_path, back_a): (String, Ainb) = st
        .ainbs
        .remove(SW_BACK_HOME_AINB)
        .ok_or_else(|| E::Msg(format!("{}: missing staged {SW_BACK_HOME_AINB}", def.id)))?;
    let back_raw: Ainb = back_a.clone();
    let readers: Vec<(usize, String)> = sw_home_readers(&back_a)?;
    let mut bg: kit::Graph = kit::Graph::from_ainb(back_a);
    let player_el: usize = bg.player_pos("sw crawl player")?;
    let mut patched_back: Ainb = bg.into_ainb();
    for (el, name) in &readers {
        patched_back.feed(*el, VEC3F, name, player_el, "Position")?;
    }
    sw_set_dist_stop(&mut patched_back, attack_range)?;
    for i in patched_back.find_els(SW_APPROACH_SPEED) {
        patched_back.force_f32(i, "DesiredSpeed", crawl_speed)?;
    }
    for i in patched_back.find_els(SW_DIV_F32) {
        patched_back.force_f32(i, "InputB", crawl_speed)?;
    }
    st.ainbs.insert(SW_BACK_HOME_AINB.to_string(), (back_path, patched_back));
    st.repoint_ainb(base_pack, n, SW_BACK_HOME_AINB, &back_new, &mut BS::new())?;

    let scuttle_new: String = st.ensure_ainb(base_pack, n, SW_WAIT_AINB)?;
    let scuttle_readers: Vec<(usize, String)> = sw_home_readers(&back_raw)?;
    let pos_el: usize = *back_raw
        .find_els(SW_ACTOR_POS)
        .first()
        .ok_or_else(|| E::Msg(format!("{}: {SW_BACK_HOME_AINB} lacks {SW_ACTOR_POS}", def.id)))?;
    let mut sg: kit::Graph = kit::Graph::from_ainb(back_raw);
    let s_player: usize = sg.player_pos("sw scuttle player")?;
    let mut scuttle_a: Ainb = sg.into_ainb();
    let diff_el: usize = scuttle_a.add_node(
        &Spec::query("QueryMathSubVector3f", "sw scuttle diff")
            .linked(VEC3F, "InputA", pos_el, 0)
            .linked(VEC3F, "InputB", s_player, 0)
            .out(VEC3F, "Result"),
    )?;
    let scaled_el: usize = scuttle_a.add_node(
        &Spec::query("QueryMathMulF32AndVector3f", "sw scuttle scale")
            .constant(F32_IN, "F32", 5.0f32.to_le_bytes().to_vec())
            .linked(VEC3F, "Vector", diff_el, 0)
            .out(VEC3F, "Vector"),
    )?;
    let away_el: usize = scuttle_a.add_node(
        &Spec::query("QueryMathAddVector3f", "sw scuttle away")
            .linked(VEC3F, "InputA", pos_el, 0)
            .linked(VEC3F, "InputB", scaled_el, 0)
            .out(VEC3F, "Result"),
    )?;
    for (el, name) in &scuttle_readers {
        scuttle_a.feed(*el, VEC3F, name, away_el, "Result")?;
    }
    sw_set_dist_stop(&mut scuttle_a, 0.0)?;
    for i in scuttle_a.find_els(SW_APPROACH_SPEED) {
        scuttle_a.force_f32(i, "DesiredSpeed", crawl_speed)?;
    }
    for i in scuttle_a.find_els(SW_DIV_F32) {
        scuttle_a.force_f32(i, "InputB", crawl_speed)?;
    }
    st.ainbs.insert(SW_WAIT_AINB.to_string(), (scuttle_new.clone(), scuttle_a));
    st.repoint_ainb(base_pack, n, SW_WAIT_AINB, &scuttle_new, &mut BS::new())?;

    let land_new: String = st.ensure_ainb(base_pack, n, SW_LAND_AINB)?;
    let (land_path, land_a): (String, Ainb) = st
        .ainbs
        .remove(SW_LAND_AINB)
        .ok_or_else(|| E::Msg(format!("{}: missing staged {SW_LAND_AINB}", def.id)))?;
    let scuttle_el: usize = land_a
        .find_els(SET_VERB)
        .into_iter()
        .find(|&i| land_a.in_s32(i, "ActionVerb") == Some(40))
        .ok_or_else(|| E::Msg(format!("{}: {SW_LAND_AINB} lacks ActionVerb 40", def.id)))?;
    let atk_el: usize = land_a
        .find_els(SET_VERB)
        .into_iter()
        .find(|&i| land_a.in_s32(i, "ActionVerb") == Some(112))
        .ok_or_else(|| E::Msg(format!("{}: {SW_LAND_AINB} lacks ActionVerb 112", def.id)))?;
    let root_el: usize = *land_a
        .find_els(SW_FORCE_RESULT)
        .first()
        .ok_or_else(|| E::Msg(format!("{}: {SW_LAND_AINB} lacks {SW_FORCE_RESULT}", def.id)))?;

    let mut g: kit::Graph = kit::Graph::from_ainb(land_a);
    let crawl_el: usize = g.set_action_verb("sw floor crawl", 11, 0)?;
    let cd_done: usize = g.set_success("sw floor cd done")?;
    let cd_scuttle: usize = g.frame_counter("sw floor scuttle", attack_cooldown, false, scuttle_el, cd_done)?;
    let atk_seq: usize = g.sequential("sw floor atk", false, &[atk_el, cd_scuttle])?;
    let range_sel: usize = g.when_within("sw floor range", attack_range, atk_seq, crawl_el)?;
    let mut patched: Ainb = g.into_ainb();
    let count: usize = patched.params[root_el].pl[2][0] as usize;
    let base: usize = patched.params[root_el].pl[2][1] as usize;
    if count == 0 {
        return Err(E::Msg(format!("{}: {SW_FORCE_RESULT} lacks Execute child", def.id)).into());
    }
    patched.params[root_el].plugs[base].a = range_sel as u32;
    st.ainbs.insert(SW_LAND_AINB.to_string(), (land_path, patched));
    st.repoint_ainb(base_pack, n, SW_LAND_AINB, &land_new, &mut BS::new())?;
    Ok(())
}
