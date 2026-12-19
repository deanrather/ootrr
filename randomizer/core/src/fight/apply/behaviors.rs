use std::collections::BTreeSet as BS;

use super::{find as find_entry, refd_opt, ENEMY_COMMON, Fail, Names, Note, PERIMETER, SIGHT, SLOPE_REF, State};
use crate::ainb::Ainb;
use crate::byml::{Byml as By, Node as Nd};
use crate::custom_enemies::floormaster_mini::{file, rename, repoint, stem};
use crate::custom_enemies::leevers::GLOBAL;
use crate::custom_enemies::pack::{self as pk, verb_id};
use crate::error::Error as E;
use crate::fight::cards::{Tried, Type, Unit};
use crate::fight::recipe::{Kind, Refusal};
use crate::json::Json as J;
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};

const BOOL: usize = 1;
const STR_KIND: usize = 3;
const INDOOR_QUERY: &str = "QueryTargetIsIndoor";
const SLOPE_DONOR: &str = "Enemy_Tektite_Red";
const SLOPE_DONOR_FILE: &str = "Game/FittingModelToSlopeParam/Enemy_Tektite_Red.game__component__FittingModelToSlopeParam.bgyml";
const SLOPE_EXT: &str = ".game__component__FittingModelToSlopeParam.bgyml";
const SRC_BASE_BUBBLE: &str = "Game/Bubble/Enemy_BubbleBase.game__enemy__Bubble.bgyml";
const WHITE_BASE: &str = "Enemy_Bubble_White";
const BLUE_BASE: &str = "Enemy_Bubble_Blue";
const SRC_VOL_STATS: &str = "Component/VolumeStatsUserParam/Enemy.game__component__VolumeStatsUserParam.bgyml";
const VOL_STATS_REF: &str = "VolumeStatsUserRef";
const PHYSICS_REF: &str = "PhysicsRef";
const SRC_WHITE_MOV: &str = "BSA/MovementParam/Enemy_Bubble_White.game__bsa__MovementParam.bgyml";
const SRC_WHITE_WANDER_ASC: &str = "Game/BSA/ActionSeqContainer/Enemy_Bubble_White_Wander.game__bsa__ActionSeqContainer.bgyml";
const SRC_WHITE_LAND_ASC: &str = "Game/BSA/ActionSeqContainer/Enemy_Bubble_White_LandBattle.game__bsa__ActionSeqContainer.bgyml";
const WHITE_WANDER_AIN: &str = "AI/Enemy_Bubble_White_Wander.actionseq.root.ainb";
const BLUE_BOMB_COND: &str = "BSA/ConditionContainer/Enemy_Bubble_LandBattle_MoveToBombAndAction.game__bsa__ConditionContainer.bgyml";
const SRC_BLUE_LAND_AIN: &str = "Work/AI/Root/Enemy/Enemy_Bubble_Blue_LandBattle.actionseq.root.ain";
const SRC_BLUE_LAND_AINB: &str = "AI/Enemy_Bubble_Blue_LandBattle.actionseq.root.ainb";
const SRC_BUBBLE_ACTION_AINB: &str = "AI/Enemy_BubbleBase.action.root.ainb";
const BASIC_ATTACK_MOD: &str = "AI/Bubble.action.basicattack.module.ainb";
const FLY_MOD: &str = "AI/Bubble.action.fly.module.ainb";
const HOP_MOVE_MOD: &str = "AI/Bubble.action.HopMove.module.ainb";
const HOVER_WAIT_MOD: &str = "AI/Bubble.action.hoverwait.module.ainb";
const REPELLED_MOD: &str = "AI/Bubble.action.interruptrepelled.module.ainb";
const SMALL_DMG_MOD: &str = "AI/BubbleBase.action.interrutptsmalldamage.module.ainb";
const AS_QUERY: &str = "QueryASIsPlayingSame";
const AS_PLAY: &str = "ExecuteASPlay";
const STOP_PLAY_AS: &str = "Common.ExecuteStopAndPlayAS.module";
const ONE_SHOT_AS: &str = "OneShotASPlay";
const AS_CMD: &str = "ASCommand";
const SRC_PHYSICS: &str = "Component/Physics/Enemy_Bubble_Green_Big.engine__component__PhysicsParam.bgyml";
const SRC_CTRL_SET: &str = "Phive/ControllerSetParam/Enemy_Bubble_Green_Big.phive__ControllerSetParam.bgyml";
const SRC_BLUE_CCT: &str = "Phive/CharacterControllerParam/Enemy_Bubble.phive__CharacterControllerParam.bgyml";
const WANDER_VERB: i64 = 696_969_026;
const BATTLE_VERB: i64 = 860_217_336;
const PATROL_VERB: i64 = 318_599_566;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ParamDefault {
    F32(f32),
    S32(i32),
    Bool(bool),
    Str(&'static str),
}

impl ParamDefault {
    pub fn to_json(self) -> J {
        match self {
            ParamDefault::F32(v) => J::Num(f64::from(v)),
            ParamDefault::S32(v) => J::Int(i64::from(v)),
            ParamDefault::Bool(v) => J::Bool(v),
            ParamDefault::Str(v) => J::from(v),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParamDef {
    pub key: &'static str,
    pub title: &'static str,
    pub unit: Unit,
    pub ty: Type,
    pub default: ParamDefault,
    pub tried: Tried,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BehaviorCardDef {
    pub id: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
    pub params: &'static [ParamDef],
}

const SLOPE_PARAMS: &[ParamDef] = &[
    ParamDef { key: "max_pitch_deg", title: "Max Pitch", unit: Unit::Deg, ty: Type::F32, default: ParamDefault::F32(40.0), tried: Tried::Yes },
    ParamDef { key: "max_roll_deg", title: "Max Roll", unit: Unit::Deg, ty: Type::F32, default: ParamDefault::F32(40.0), tried: Tried::Yes },
    ParamDef { key: "lerp_ratio", title: "Fit Lerp Ratio", unit: Unit::Ratio, ty: Type::F32, default: ParamDefault::F32(0.15), tried: Tried::Yes },
    ParamDef { key: "ray_len", title: "Ray Length", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(3.0), tried: Tried::Yes },
    ParamDef { key: "ray_y_offset", title: "Ray Start Y Offset", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(1.0), tried: Tried::Yes },
    ParamDef { key: "bone_name", title: "Ray Cast Bone", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Root"), tried: Tried::Yes },
    ParamDef { key: "allow_stranding", title: "Allow Stranding", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::Yes },
];

const INDOOR_PARAMS: &[ParamDef] = &[
    ParamDef { key: "enabled", title: "Ignore Indoor Check", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::Yes },
];

const OMNI_PERCEPTION_PARAMS: &[ParamDef] = &[
    ParamDef { key: "discover_angle", title: "Discover Angle", unit: Unit::Deg, ty: Type::F32, default: ParamDefault::F32(180.0), tried: Tried::Yes },
    ParamDef { key: "discover_range", title: "Discover Range", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(12.0), tried: Tried::Yes },
    ParamDef { key: "sub_discover_range", title: "Sub Discover Range", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(18.0), tried: Tried::Yes },
    ParamDef { key: "track_range", title: "Track Range", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(20.0), tried: Tried::Yes },
    ParamDef { key: "vert_close_min", title: "Vertical Close Min", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(-15.0), tried: Tried::Yes },
    ParamDef { key: "vert_min", title: "Vertical Min", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(-20.0), tried: Tried::Yes },
    ParamDef { key: "intuition_range", title: "Intuition Range", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(4.0), tried: Tried::Yes },
    ParamDef { key: "use_intuition", title: "Use Intuition", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::Yes },
    ParamDef { key: "ignore_forbid_area", title: "Ignore Forbid Area", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::Yes },
    ParamDef { key: "default_filter", title: "Default Filter", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("PerceptionFilterEnemy"), tried: Tried::Yes },
];

const GROUND_RAY_PARAMS: &[ParamDef] = &[
    ParamDef { key: "length", title: "Ground Ray Length", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(30.0), tried: Tried::Yes },
];

const BUBBLE_FLIGHT_PARAMS: &[ParamDef] = &[
    ParamDef { key: "float_height", title: "Float Height", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(1.0), tried: Tried::Yes },
    ParamDef { key: "wander_approach_dist", title: "Wander Approach Distance", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(12.0), tried: Tried::Yes },
    ParamDef { key: "escape_time", title: "Escape Time", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(60.0), tried: Tried::Yes },
    ParamDef { key: "with_move_circle", title: "Enable Move Circle", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(false), tried: Tried::Yes },
    ParamDef { key: "floating_chase_speed", title: "Floating Chase Speed", unit: Unit::MS, ty: Type::F32, default: ParamDefault::F32(2.75), tried: Tried::Yes },
    ParamDef { key: "move_circle_radius", title: "Move Circle Radius", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(3.5), tried: Tried::Yes },
    ParamDef { key: "move_rot_angle", title: "Move Rotation Angle", unit: Unit::Deg, ty: Type::F32, default: ParamDefault::F32(80.0), tried: Tried::Yes },
];

const IDLE_WANDER_ROAM_PARAMS: &[ParamDef] = &[
    ParamDef { key: "idle_brain_verb", title: "Idle Brain Verb", unit: Unit::Text, ty: Type::S32, default: ParamDefault::S32(WANDER_VERB as i32), tried: Tried::Yes },
    ParamDef { key: "direction_angle_attack", title: "Direction Angle Attack", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(false), tried: Tried::Yes },
    ParamDef { key: "enable_out_room_home_pos", title: "Enable Out-Room Home Pos", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::Yes },
    ParamDef { key: "return_home_too_far_dist", title: "Return Home Too Far Distance", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(28.0), tried: Tried::Yes },
];

const BUBBLE_FREE_FLIGHT_AI_PARAMS: &[ParamDef] = &[
    ParamDef { key: "chance_time", title: "Attack Chance Time", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(60.0), tried: Tried::Yes },
    ParamDef { key: "success_forbid_frames", title: "Success Forbid Frames", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(0.0), tried: Tried::Yes },
    ParamDef { key: "failure_forbid_frames", title: "Failure Forbid Frames", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(0.0), tried: Tried::Yes },
    ParamDef { key: "walk_cmd", title: "Walk AS Command", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Walk"), tried: Tried::Yes },
    ParamDef { key: "run_cmd", title: "Run AS Command", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Run"), tried: Tried::Yes },
    ParamDef { key: "swap_physics_cct", title: "Swap Bubble Physics CCT", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::Yes },
    ParamDef { key: "add_volume_stats", title: "Add Volume Stats Component", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::Yes },
];

pub const CARDS: &[BehaviorCardDef] = &[
    BehaviorCardDef {
        id: "slope_alignment",
        name: "Slope Alignment",
        summary: "Tilt the enemy model to match sloped terrain using FittingModelToSlopeParam.",
        params: SLOPE_PARAMS,
    },
    BehaviorCardDef {
        id: "ignore_indoor_check",
        name: "Ignore Indoor Check",
        summary: "Force all QueryTargetIsIndoor readers to false so the enemy acts normally indoors.",
        params: INDOOR_PARAMS,
    },
    BehaviorCardDef {
        id: "omni_perception",
        name: "Omni Perception",
        summary: "Configure 360-degree sight, vertical range, intuition, and forbid-area bypass in PerceptionReceiverParam.",
        params: OMNI_PERCEPTION_PARAMS,
    },
    BehaviorCardDef {
        id: "ground_ray_length",
        name: "Ground Ray Length",
        summary: "Extend the PerimeterAnalyserParam ground raycast length so floating enemies detect the floor from higher up.",
        params: GROUND_RAY_PARAMS,
    },
    BehaviorCardDef {
        id: "bubble_flight",
        name: "Bubble Flight Tuning",
        summary: "Tune float height, wander approach distance, escape time, and optional circling flight in BubbleBaseParam.",
        params: BUBBLE_FLIGHT_PARAMS,
    },
    BehaviorCardDef {
        id: "idle_wander_roam",
        name: "Idle Wander & Roam",
        summary: "Set default idle verb, out-of-room home position, and return-home distance in EnemyCommonParam.",
        params: IDLE_WANDER_ROAM_PARAMS,
    },
    BehaviorCardDef {
        id: "bubble_free_flight_ai",
        name: "Bubble Free-Flight AI",
        summary: "Grant a stationary Bubble full free-roaming combat AI, animation command remaps, and Bubble character controller.",
        params: BUBBLE_FREE_FLIGHT_AI_PARAMS,
    },
];

pub fn catalog() -> &'static [BehaviorCardDef] {
    CARDS
}

pub fn find(id: &str) -> Option<&'static BehaviorCardDef> {
    CARDS.iter().find(|c| c.id == id)
}

fn value_fits(ty: Type, v: &J) -> bool {
    match (ty, v) {
        (Type::F32, J::Int(_)) => true,
        (Type::F32, J::Num(f)) => f.is_finite(),
        (Type::S32, J::Int(i)) => i32::try_from(*i).is_ok(),
        (Type::S32, J::Num(f)) => f.fract() == 0.0 && f.abs() < 2e9,
        (Type::Bool, J::Bool(_)) => true,
        (Type::Str, J::Str(_)) => true,
        _ => false,
    }
}

pub fn check_card(card: &str, values: &[(String, J)]) -> Result<(), Refusal> {
    let Some(def) = find(card) else {
        return Err(Refusal::new(Kind::NoCard, format!("unknown behavior card {card}")).at_card(card));
    };
    for (k, v) in values {
        let Some(p) = def.params.iter().find(|p| p.key == k.as_str()) else {
            return Err(Refusal::new(Kind::NoInput, format!("behavior {card} has no parameter named {k}")).at_card(card));
        };
        if !value_fits(p.ty, v) {
            return Err(Refusal::new(Kind::BadValue, format!("behavior {card}.{k} does not accept {v}")).at_card(card));
        }
    }
    Ok(())
}

fn raw_val<'a>(values: &'a [(String, J)], key: &str) -> Option<&'a J> {
    values.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v)
}

fn param_def(def: &BehaviorCardDef, key: &str) -> Result<&'static ParamDef, Fail> {
    def.params
        .iter()
        .find(|p| p.key == key)
        .ok_or_else(|| E::Msg(format!("behavior {}: missing param def {key}", def.id)).into())
}

fn param_f32(def: &BehaviorCardDef, values: &[(String, J)], key: &str, at: usize) -> Result<f32, Fail> {
    if let Some(v) = raw_val(values, key) {
        return match v {
            J::Int(i) => Ok(*i as f32),
            J::Num(f) if f.is_finite() => Ok(*f as f32),
            _ => Err(Refusal::new(Kind::BadValue, format!("behavior {}.{key} expects a number", def.id)).at_change(at).at_card(def.id).into()),
        };
    }
    match param_def(def, key)?.default {
        ParamDefault::F32(f) => Ok(f),
        _ => Err(E::Msg(format!("behavior {}: default for {key} is not f32", def.id)).into()),
    }
}

fn param_s32(def: &BehaviorCardDef, values: &[(String, J)], key: &str, at: usize) -> Result<i32, Fail> {
    if let Some(v) = raw_val(values, key) {
        return match v {
            J::Int(i) => i32::try_from(*i).map_err(|_| Refusal::new(Kind::BadValue, format!("behavior {}.{key} expects a 32-bit integer", def.id)).at_change(at).at_card(def.id).into()),
            J::Num(f) if f.fract() == 0.0 && f.abs() < 2e9 => Ok(*f as i32),
            _ => Err(Refusal::new(Kind::BadValue, format!("behavior {}.{key} expects an integer", def.id)).at_change(at).at_card(def.id).into()),
        };
    }
    match param_def(def, key)?.default {
        ParamDefault::S32(v) => Ok(v),
        _ => Err(E::Msg(format!("behavior {}: default for {key} is not s32", def.id)).into()),
    }
}

fn param_bool(def: &BehaviorCardDef, values: &[(String, J)], key: &str, at: usize) -> Result<bool, Fail> {
    if let Some(v) = raw_val(values, key) {
        return match v {
            J::Bool(b) => Ok(*b),
            _ => Err(Refusal::new(Kind::BadValue, format!("behavior {}.{key} expects a boolean", def.id)).at_change(at).at_card(def.id).into()),
        };
    }
    match param_def(def, key)?.default {
        ParamDefault::Bool(b) => Ok(b),
        _ => Err(E::Msg(format!("behavior {}: default for {key} is not bool", def.id)).into()),
    }
}

fn param_str(def: &BehaviorCardDef, values: &[(String, J)], key: &str, at: usize) -> Result<String, Fail> {
    if let Some(v) = raw_val(values, key) {
        return match v {
            J::Str(s) => Ok(s.clone()),
            _ => Err(Refusal::new(Kind::BadValue, format!("behavior {}.{key} expects a string", def.id)).at_change(at).at_card(def.id).into()),
        };
    }
    match param_def(def, key)?.default {
        ParamDefault::Str(s) => Ok(s.to_string()),
        _ => Err(E::Msg(format!("behavior {}: default for {key} is not str", def.id)).into()),
    }
}

pub(super) fn apply(
    base_pack: &[Entry],
    rf: &mut Romfs,
    n: &Names,
    st: &mut State,
    at: usize,
    card: &str,
    values: &[(String, J)],
    notes: &mut Vec<Note>,
) -> Result<(), Fail> {
    check_card(card, values).map_err(|e| e.at_change(at))?;
    let def: &BehaviorCardDef = find(card).ok_or_else(|| Refusal::new(Kind::NoCard, format!("unknown behavior card {card}")).at_change(at).at_card(card))?;
    match def.id {
        "slope_alignment" => apply_slope_alignment(def, base_pack, rf, n, st, at, values),
        "ignore_indoor_check" => apply_ignore_indoor_check(def, base_pack, n, st, at, values, notes),
        "omni_perception" => apply_omni_perception(def, base_pack, n, st, at, values),
        "ground_ray_length" => apply_ground_ray_length(def, base_pack, n, st, at, values),
        "bubble_flight" => apply_bubble_flight(def, base_pack, n, st, at, values),
        "idle_wander_roam" => apply_idle_wander_roam(def, base_pack, n, st, at, values),
        "bubble_free_flight_ai" => apply_bubble_free_flight_ai(def, base_pack, rf, n, st, at, values),
        other => Err(Refusal::new(Kind::NoCard, format!("unknown behavior card {other}")).at_change(at).at_card(other).into()),
    }
}

fn slope_file(enemy: &str) -> String {
    format!("Game/FittingModelToSlopeParam/{enemy}.game__component__FittingModelToSlopeParam.bgyml")
}

fn apply_slope_alignment(def: &BehaviorCardDef, base_pack: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let max_pitch_deg: f32 = param_f32(def, values, "max_pitch_deg", at)?;
    let max_roll_deg: f32 = param_f32(def, values, "max_roll_deg", at)?;
    let lerp_ratio: f32 = param_f32(def, values, "lerp_ratio", at)?;
    let ray_len: f32 = param_f32(def, values, "ray_len", at)?;
    let ray_y_offset: f32 = param_f32(def, values, "ray_y_offset", at)?;
    let bone_name: String = param_str(def, values, "bone_name", at)?;
    let allow_stranding: bool = param_bool(def, values, "allow_stranding", at)?;
    if !base_pack.iter().any(|e| e.name.ends_with(SLOPE_EXT)) {
        let donor: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(SLOPE_DONOR))?)?;
        let dlen: usize = donor
            .iter()
            .find(|e| e.name == SLOPE_DONOR_FILE)
            .ok_or_else(|| E::Msg(format!("slope_alignment: {SLOPE_DONOR} has no {SLOPE_DONOR_FILE}")))?
            .data
            .len();
        st.add_peer(SLOPE_DONOR_FILE.to_string(), dlen);
    }
    let y: By = By {
        root: Nd::Map(vec![
            ("ApplyToPitch".to_string(), Nd::Bool(true)),
            ("ApplyToRoll".to_string(), Nd::Bool(true)),
            ("IsAllowStranding".to_string(), Nd::Bool(allow_stranding)),
            ("IsDefaultEnable".to_string(), Nd::Bool(true)),
            ("IsDisableInEvent".to_string(), Nd::Bool(true)),
            ("LerpRatioUntilFit".to_string(), Nd::F32(lerp_ratio)),
            ("MaxPitchDegree".to_string(), Nd::F32(max_pitch_deg)),
            ("MaxRollDegree".to_string(), Nd::F32(max_roll_deg)),
            ("RayCastBoneName".to_string(), Nd::Str(bone_name)),
            ("RayCastLength".to_string(), Nd::F32(ray_len)),
            ("RayCastStartPosYOffset".to_string(), Nd::F32(ray_y_offset)),
        ]),
        version: 7,
        big: false,
    };
    let sf: String = slope_file(&n.enemy);
    st.bymls.insert(sf.clone(), (sf.clone(), y));
    st.set_actor_ref(SLOPE_REF, &sf);
    Ok(())
}

fn indoor_readers(a: &Ainb) -> Vec<(usize, String)> {
    let queries: Vec<usize> = a.find_els(INDOOR_QUERY);
    if queries.is_empty() {
        return Vec::new();
    }
    let mut cut: Vec<(usize, String)> = Vec::new();
    for i in 0..a.els.len() {
        for g in a.input_ids(i, BOOL) {
            let Some(x) = a.input(BOOL, g) else {
                continue;
            };
            if queries.iter().any(|&q| x.src == q as i16) {
                cut.push((i, a.s(x.name).to_string()));
            }
        }
    }
    cut
}

fn apply_ignore_indoor_check(
    def: &BehaviorCardDef,
    base_pack: &[Entry],
    n: &Names,
    st: &mut State,
    at: usize,
    values: &[(String, J)],
    notes: &mut Vec<Note>,
) -> Result<(), Fail> {
    let enabled: bool = param_bool(def, values, "enabled", at)?;
    if !enabled {
        notes.push(Note { change: at, text: "ignore_indoor_check is disabled, nothing changed".to_string() });
        return Ok(());
    }
    let hits: Vec<String> = base_pack
        .iter()
        .filter(|e| e.name.ends_with(".ainb"))
        .filter(|e| e.data.windows(INDOOR_QUERY.len()).any(|w| w == INDOOR_QUERY.as_bytes()))
        .map(|e| e.name.clone())
        .collect();
    let mut touched: usize = 0;
    for old_path in hits {
        let has_readers: bool = if let Some((_, a)) = st.ainbs.get(&old_path) {
            !indoor_readers(a).is_empty()
        } else {
            let Some(e) = base_pack.iter().find(|e| e.name == old_path) else {
                continue;
            };
            let a: Ainb = Ainb::parse(&e.data)?;
            !indoor_readers(&a).is_empty()
        };
        if !has_readers {
            continue;
        }
        let new_path: String = st.ensure_ainb(base_pack, n, &old_path)?;
        if let Some((_, a)) = st.ainbs.get_mut(&old_path) {
            let cut: Vec<(usize, String)> = indoor_readers(a);
            for (el, name) in &cut {
                a.force_bool(*el, name, false)?;
            }
        }
        st.repoint_ainb(base_pack, n, &old_path, &new_path, &mut BS::new())?;
        touched += 1;
    }
    if touched == 0 {
        notes.push(Note { change: at, text: format!("ignore_indoor_check: {} has no QueryTargetIsIndoor readers, nothing changed", n.base) });
    }
    Ok(())
}

fn patch_sight_node(sight: &mut Nd, angle: f32, range: f32, track: f32, vert_close_min: f32, vert_min: f32) {
    sight.set("DiscoverAngle", Nd::F32(angle));
    sight.set("DiscoverHorizontalRange", Nd::F32(range));
    sight.set("DiscoverVerticalCloseRangeMin", Nd::F32(vert_close_min));
    sight.set("DiscoverVerticalRangeMin", Nd::F32(vert_min));
    sight.set("TrackHorizontalRange", Nd::F32(track));
}

fn apply_omni_perception(def: &BehaviorCardDef, base_pack: &[Entry], n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let discover_angle: f32 = param_f32(def, values, "discover_angle", at)?;
    let discover_range: f32 = param_f32(def, values, "discover_range", at)?;
    let sub_discover_range: f32 = param_f32(def, values, "sub_discover_range", at)?;
    let track_range: f32 = param_f32(def, values, "track_range", at)?;
    let vert_close_min: f32 = param_f32(def, values, "vert_close_min", at)?;
    let vert_min: f32 = param_f32(def, values, "vert_min", at)?;
    let intuition_range: f32 = param_f32(def, values, "intuition_range", at)?;
    let use_intuition: bool = param_bool(def, values, "use_intuition", at)?;
    let ignore_forbid_area: bool = param_bool(def, values, "ignore_forbid_area", at)?;
    let default_filter: String = param_str(def, values, "default_filter", at)?;
    let old: String = st.resolve_and_wire_data(base_pack, n, SIGHT, at)?;
    let (_, by): &mut (String, By) = st.bymls.get_mut(&old).ok_or(E::Format("omni_perception: perception file missing"))?;
    let Nd::Map(ref mut root) = by.root else {
        return Err(E::Format("omni_perception: perception root is not a map").into());
    };
    let sight: &mut Nd = root
        .iter_mut()
        .find(|e| e.0 == "SightParam")
        .map(|e| &mut e.1)
        .ok_or(E::Format("omni_perception: perception has no SightParam"))?;
    patch_sight_node(sight, discover_angle, discover_range, track_range, vert_close_min, vert_min);
    let mut sub_sight: Nd = sight.clone();
    patch_sight_node(&mut sub_sight, discover_angle, sub_discover_range, track_range, vert_close_min, vert_min);
    if let Some(custom) = root.iter_mut().find(|e| e.0 == "CustomSightParam").map(|e| &mut e.1) {
        match custom.get_mut("Sub") {
            Some(existing) => patch_sight_node(existing, discover_angle, sub_discover_range, track_range, vert_close_min, vert_min),
            None => {
                custom.set("Sub", sub_sight);
            }
        }
    }
    if let Some(intui) = root.iter_mut().find(|e| e.0 == "IntuitionParam").map(|e| &mut e.1) {
        intui.set("Range", Nd::F32(intuition_range));
        intui.set("TrackRange", Nd::F32(intuition_range));
    }
    if !default_filter.is_empty() {
        by.root.set("DefaultFilter", Nd::Str(default_filter));
    }
    if ignore_forbid_area {
        by.root.set("DisableIfInsideEnemyForbidArea", Nd::Bool(false));
        by.root.set("NoReceiveEmitInEnemyForbidArea", Nd::Bool(false));
    }
    by.root.set("UseIntuition", Nd::Bool(use_intuition));
    Ok(())
}

fn apply_ground_ray_length(def: &BehaviorCardDef, base_pack: &[Entry], n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let length: f32 = param_f32(def, values, "length", at)?;
    let old: String = st.resolve_and_wire_data(base_pack, n, PERIMETER, at)?;
    let (_, by): &mut (String, By) = st.bymls.get_mut(&old).ok_or(E::Format("ground_ray_length: perimeter file missing"))?;
    let det: &mut Nd = by.root.get_mut("DetectorList").ok_or(E::Format("ground_ray_length: perimeter has no DetectorList"))?;
    let ground: &mut Nd = det.get_mut("game__pa__DetectorParamGround").ok_or(E::Format("ground_ray_length: perimeter has no ground detector"))?;
    let Nd::Arr(checks) = ground.get_mut("GroundCheckParams").ok_or(E::Format("ground_ray_length: ground detector has no GroundCheckParams"))? else {
        return Err(E::Format("ground_ray_length: GroundCheckParams is not an array").into());
    };
    let ray: &mut Nd = checks
        .iter_mut()
        .find(|c| c.get("$type") == Some(&Nd::Str("game__pa__DetectorCheckParamGroundRayCast".to_string())))
        .ok_or(E::Format("ground_ray_length: perimeter has no GroundRayCast check"))?;
    ray.set("GroundCheckLength", Nd::F32(length));
    let ofs: &mut Nd = ray.get_mut("RayCastEndOffset").ok_or(E::Format("ground_ray_length: GroundRayCast has no RayCastEndOffset"))?;
    ofs.set("Y", Nd::F32(-length));
    Ok(())
}

fn bubble_file(enemy: &str) -> String {
    format!("Game/Bubble/{enemy}.game__enemy__Bubble.bgyml")
}

fn apply_bubble_flight(def: &BehaviorCardDef, base_pack: &[Entry], n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let float_height: f32 = param_f32(def, values, "float_height", at)?;
    let wander_approach_dist: f32 = param_f32(def, values, "wander_approach_dist", at)?;
    let escape_time: f32 = param_f32(def, values, "escape_time", at)?;
    let with_move_circle: bool = param_bool(def, values, "with_move_circle", at)?;
    let floating_chase_speed: f32 = param_f32(def, values, "floating_chase_speed", at)?;
    let move_circle_radius: f32 = param_f32(def, values, "move_circle_radius", at)?;
    let move_rot_angle: f32 = param_f32(def, values, "move_rot_angle", at)?;
    let gpt: String = st
        .ensure_gpt(base_pack, n)?
        .ok_or_else(|| Refusal::new(Kind::DataFile, format!("{} has no GameParameterTable for bubble_flight", n.base)).at_change(at).at_card(def.id))?;
    let old: String = refd_opt(base_pack, &gpt, "Components/BubbleBaseParam")
        .or_else(|| base_pack.iter().any(|e| e.name == SRC_BASE_BUBBLE).then(|| SRC_BASE_BUBBLE.to_string()))
        .ok_or_else(|| Refusal::new(Kind::DataFile, format!("{} has no BubbleBaseParam", n.base)).at_change(at).at_card(def.id))?;
    let dst: String = bubble_file(&n.enemy);
    let np: String = st.ensure_byml(base_pack, &old, dst)?;
    if let Some((_, by)) = st.bymls.get_mut(&old) {
        by.root.set("$parent", Nd::Str(pk::work(SRC_BASE_BUBBLE)));
        by.root.set("FloatHeight", Nd::F32(float_height));
        by.root.set("WanderApproachDistance", Nd::F32(wander_approach_dist));
        by.root.set("EscapeTime", Nd::F32(escape_time));
        if with_move_circle {
            by.root.set("FloatingMoveTargetPosChaseSpeed", Nd::F32(floating_chase_speed));
            by.root.set("MoveCircleRadius", Nd::F32(move_circle_radius));
            by.root.set("MoveTargetDirRotMaxAngle", Nd::F32(move_rot_angle));
            by.root.set("MoveTargetDirRotMinAngle", Nd::F32(move_rot_angle));
        }
    }
    if let Some((_, gby)) = st.bymls.get_mut(&gpt) {
        if gby.root.get("Components").is_none() {
            gby.root.set("Components", Nd::Map(Vec::new()));
        }
        if let Some(comps) = gby.root.get_mut("Components") {
            comps.set("BubbleBaseParam", Nd::Str(format!("?{np}")));
        }
    }
    Ok(())
}

fn apply_idle_wander_roam(def: &BehaviorCardDef, base_pack: &[Entry], n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let idle_brain_verb: i32 = param_s32(def, values, "idle_brain_verb", at)?;
    let direction_angle_attack: bool = param_bool(def, values, "direction_angle_attack", at)?;
    let enable_out_room_home_pos: bool = param_bool(def, values, "enable_out_room_home_pos", at)?;
    let return_home_too_far_dist: f32 = param_f32(def, values, "return_home_too_far_dist", at)?;
    let old: String = st.resolve_and_wire_data(base_pack, n, ENEMY_COMMON, at)?;
    let (_, by): &mut (String, By) = st.bymls.get_mut(&old).ok_or(E::Format("idle_wander_roam: EnemyCommonParam missing"))?;
    by.root.set("SelectIdleBrainVerbDefault", Nd::U32(idle_brain_verb as u32));
    by.root.set("IsDirectionAngleAttackDirection", Nd::Bool(direction_angle_attack));
    by.root.set("IsEnableOutRoomHomePos", Nd::Bool(enable_out_room_home_pos));
    by.root.set("ReturnToHomeTooFarDistance", Nd::F32(return_home_too_far_dist));
    Ok(())
}

fn rewrite_prop_cmd(a: &mut Ainb, el_name: &str, from_cmd: &str, to_cmd: &str, what: &str) -> Result<(), Fail> {
    let mut hit: usize = 0;
    for i in a.find_els(el_name) {
        if a.prop_str(i, AS_CMD) == Some(from_cmd) {
            a.set_prop_str(i, AS_CMD, to_cmd)?;
            if el_name == AS_PLAY && (to_cmd == "Walk" || to_cmd == "Run") {
                a.set_prop_bool(i, "BusyUntilFinished", false)?;
            }
            hit += 1;
        }
    }
    if hit == 0 {
        return Err(E::Msg(format!("bubble_free_flight_ai: {what} lacks {el_name} {from_cmd}")).into());
    }
    Ok(())
}

fn rewrite_in_cmd(a: &mut Ainb, el_name: &str, from_cmd: &str, to_cmd: &str, what: &str) -> Result<(), Fail> {
    let mut hit: usize = 0;
    for i in a.find_els(el_name) {
        if a.in_str(i, AS_CMD) == Some(from_cmd) {
            let g: usize = a.find_in(i, STR_KIND, AS_CMD).ok_or_else(|| E::Msg(format!("bubble_free_flight_ai: {what} {el_name} lacks {AS_CMD} input")))?;
            let off: u32 = a.pool.add(to_cmd);
            a.set_in_val(STR_KIND, g, &off.to_le_bytes())?;
            hit += 1;
        }
    }
    if hit == 0 {
        return Err(E::Msg(format!("bubble_free_flight_ai: {what} lacks {el_name} {from_cmd}")).into());
    }
    Ok(())
}

fn repoint_mod_ref(a: &mut Ainb, old: &str, new: &str, what: &str) -> Result<Vec<usize>, Fail> {
    let at: Vec<usize> = a.find_els(stem(old));
    if at.is_empty() {
        return Err(E::Msg(format!("bubble_free_flight_ai: {what} lacks {}", stem(old))).into());
    }
    for i in &at {
        rename(a, *i, stem(new));
    }
    repoint(a, file(old), file(new))?;
    Ok(at)
}

fn set_forbid_frames(by: &mut By, succ: f32, fail: f32, what: &str) -> Result<(), Fail> {
    let Nd::Arr(seqs) = by.root.get_mut("ActionSeqs").ok_or_else(|| E::Msg(format!("bubble_free_flight_ai: {what} has no ActionSeqs")))? else {
        return Err(E::Msg(format!("bubble_free_flight_ai: {what} ActionSeqs is not an array")).into());
    };
    for s in seqs.iter_mut() {
        s.set("SuccessForbidFrames", Nd::F32(succ));
        s.set("FailureForbidFrames", Nd::F32(fail));
    }
    Ok(())
}

fn apply_bubble_free_flight_ai(
    def: &BehaviorCardDef,
    base_pack: &[Entry],
    rf: &mut Romfs,
    n: &Names,
    st: &mut State,
    at: usize,
    values: &[(String, J)],
) -> Result<(), Fail> {
    let chance_time: f32 = param_f32(def, values, "chance_time", at)?;
    let success_forbid: f32 = param_f32(def, values, "success_forbid_frames", at)?;
    let failure_forbid: f32 = param_f32(def, values, "failure_forbid_frames", at)?;
    let walk_cmd: String = param_str(def, values, "walk_cmd", at)?;
    let run_cmd: String = param_str(def, values, "run_cmd", at)?;
    let swap_physics_cct: bool = param_bool(def, values, "swap_physics_cct", at)?;
    let add_volume_stats: bool = param_bool(def, values, "add_volume_stats", at)?;

    let mut extra: Vec<Entry> = Vec::new();
    for src in [WHITE_BASE, BLUE_BASE] {
        for e in sarc::parse(&rf.read_zs(&pk::pack_of(src))?)? {
            if !extra.iter().any(|x| x.name == e.name) {
                extra.push(e);
            }
        }
    }
    let global: Vec<Entry> = sarc::parse(&rf.read_zs(GLOBAL)?)?;
    for e in extra.iter().chain(global.iter()) {
        st.add_peer(e.name.clone(), e.data.len());
    }

    for p in [WHITE_WANDER_AIN, BLUE_BOMB_COND] {
        let e: &Entry = find_entry(&extra, p)?;
        st.add_raw(e.name.clone(), e.data.clone());
    }
    if add_volume_stats {
        let e: &Entry = find_entry(&extra, SRC_VOL_STATS)?;
        st.add_raw(e.name.clone(), e.data.clone());
        st.set_actor_ref(VOL_STATS_REF, SRC_VOL_STATS);
    }

    let short: &str = n.enemy.strip_prefix("Enemy_C_").unwrap_or(&n.enemy);
    let basic_dst: String = format!("AI/{short}.action.basicattack.module.ainb");
    let fly_dst: String = format!("AI/{short}.action.fly.module.ainb");
    let hop_dst: String = format!("AI/{short}.action.HopMove.module.ainb");
    let hover_dst: String = format!("AI/{short}.action.hoverwait.module.ainb");
    let repelled_dst: String = format!("AI/{short}.action.interruptrepelled.module.ainb");
    let smdmg_dst: String = format!("AI/{short}.action.interrutptsmalldamage.module.ainb");
    let land_dst: String = format!("AI/{}_LandBattle.actionseq.root.ainb", n.enemy);
    let action_dst: String = format!("AI/{}.action.root.ainb", n.enemy);
    let land_ain: String = format!("Work/AI/Root/Enemy/{}_LandBattle.actionseq.root.ain", n.enemy);
    let action_ain: String = format!("Work/AI/Root/Enemy/{}.action.root.ain", n.enemy);

    let mut basic_a: Ainb = Ainb::parse(&find_entry(base_pack, BASIC_ATTACK_MOD)?.data)?;
    rewrite_prop_cmd(&mut basic_a, AS_PLAY, "Attack_St", &run_cmd, &basic_dst)?;
    rewrite_prop_cmd(&mut basic_a, ONE_SHOT_AS, "Attack", &run_cmd, &basic_dst)?;
    repoint_mod_ref(&mut basic_a, REPELLED_MOD, &repelled_dst, &basic_dst)?;
    st.ainbs.insert(BASIC_ATTACK_MOD.to_string(), (basic_dst.clone(), basic_a));

    let mut fly_a: Ainb = Ainb::parse(&find_entry(base_pack, FLY_MOD)?.data)?;
    rewrite_prop_cmd(&mut fly_a, AS_PLAY, "AppearOneTime", &walk_cmd, &fly_dst)?;
    for i in fly_a.find_els(AS_PLAY) {
        if fly_a.prop_str(i, AS_CMD) == Some(walk_cmd.as_str()) {
            fly_a.set_prop_bool(i, "BusyUntilFinished", false)?;
        }
    }
    rewrite_in_cmd(&mut fly_a, AS_QUERY, "Attack", &run_cmd, &fly_dst)?;
    st.ainbs.insert(FLY_MOD.to_string(), (fly_dst.clone(), fly_a));

    let mut hop_a: Ainb = Ainb::parse(&find_entry(base_pack, HOP_MOVE_MOD)?.data)?;
    rewrite_prop_cmd(&mut hop_a, ONE_SHOT_AS, "Escape", &walk_cmd, &hop_dst)?;
    rewrite_prop_cmd(&mut hop_a, AS_PLAY, "Escape_Ed", &walk_cmd, &hop_dst)?;
    st.ainbs.insert(HOP_MOVE_MOD.to_string(), (hop_dst.clone(), hop_a));

    let mut hover_a: Ainb = Ainb::parse(&find_entry(base_pack, HOVER_WAIT_MOD)?.data)?;
    rewrite_prop_cmd(&mut hover_a, ONE_SHOT_AS, "Move", &walk_cmd, &hover_dst)?;
    st.ainbs.insert(HOVER_WAIT_MOD.to_string(), (hover_dst.clone(), hover_a));

    let mut rep_a: Ainb = Ainb::parse(&find_entry(&global, REPELLED_MOD)?.data)?;
    rewrite_prop_cmd(&mut rep_a, ONE_SHOT_AS, "Escape", &walk_cmd, &repelled_dst)?;
    rewrite_prop_cmd(&mut rep_a, AS_PLAY, "Escape_Ed", &walk_cmd, &repelled_dst)?;
    rewrite_prop_cmd(&mut rep_a, AS_PLAY, "Miss_St", &walk_cmd, &repelled_dst)?;
    rewrite_prop_cmd(&mut rep_a, ONE_SHOT_AS, "Miss_Lp", &walk_cmd, &repelled_dst)?;
    st.ainbs.insert(REPELLED_MOD.to_string(), (repelled_dst.clone(), rep_a));

    let mut smd_a: Ainb = Ainb::parse(&find_entry(base_pack, SMALL_DMG_MOD)?.data)?;
    repoint_mod_ref(&mut smd_a, REPELLED_MOD, &repelled_dst, &smdmg_dst)?;
    st.ainbs.insert(SMALL_DMG_MOD.to_string(), (smdmg_dst.clone(), smd_a));

    let mut land_a: Ainb = Ainb::parse(&find_entry(&global, SRC_BLUE_LAND_AINB)?.data)?;
    rewrite_in_cmd(&mut land_a, AS_QUERY, "AppearOneTime", &walk_cmd, &land_dst)?;
    rewrite_in_cmd(&mut land_a, AS_QUERY, "Attack", &run_cmd, &land_dst)?;
    st.ainbs.insert(SRC_BLUE_LAND_AINB.to_string(), (land_dst.clone(), land_a));

    let mut act_a: Ainb = Ainb::parse(&find_entry(&global, SRC_BUBBLE_ACTION_AINB)?.data)?;
    rewrite_prop_cmd(&mut act_a, AS_PLAY, "Find", &walk_cmd, &action_dst)?;
    rewrite_prop_cmd(&mut act_a, STOP_PLAY_AS, "AppearOneTime", &walk_cmd, &action_dst)?;
    for i in act_a.find_els(STOP_PLAY_AS) {
        if act_a.prop_str(i, AS_CMD) == Some(walk_cmd.as_str()) {
            act_a.set_prop_bool(i, "BusyUntilFinish", false)?;
        }
    }
    rewrite_prop_cmd(&mut act_a, ONE_SHOT_AS, "Appear", &walk_cmd, &action_dst)?;
    for (old_m, new_m) in [
        (BASIC_ATTACK_MOD, basic_dst.as_str()),
        (FLY_MOD, fly_dst.as_str()),
        (HOP_MOVE_MOD, hop_dst.as_str()),
        (HOVER_WAIT_MOD, hover_dst.as_str()),
        (REPELLED_MOD, repelled_dst.as_str()),
        (SMALL_DMG_MOD, smdmg_dst.as_str()),
    ] {
        let hits: Vec<usize> = repoint_mod_ref(&mut act_a, old_m, new_m, &action_dst)?;
        if old_m == BASIC_ATTACK_MOD {
            for i in hits {
                act_a.set_prop_f32(i, "ChanceTime", chance_time)?;
            }
        }
    }
    st.ainbs.insert(SRC_BUBBLE_ACTION_AINB.to_string(), (action_dst, act_a));

    let mov_dst: String = format!("BSA/MovementParam/{}.game__bsa__MovementParam.bgyml", n.enemy);
    let mov_by: By = By::parse(&find_entry(&extra, SRC_WHITE_MOV)?.data)?;
    st.bymls.insert(SRC_WHITE_MOV.to_string(), (mov_dst.clone(), mov_by));
    if let Some(gpt) = st.ensure_gpt(base_pack, n)?
        && let Some((_, gby)) = st.bymls.get_mut(&gpt)
    {
        if gby.root.get("Components").is_none() {
            gby.root.set("Components", Nd::Map(Vec::new()));
        }
        if let Some(comps) = gby.root.get_mut("Components") {
            comps.set("MovementParam", Nd::Str(format!("?{mov_dst}")));
        }
    }

    let wander_asc_dst: String = format!("Game/BSA/ActionSeqContainer/{}_Wander.game__bsa__ActionSeqContainer.bgyml", n.enemy);
    let mut wander_by: By = By::parse(&find_entry(&extra, SRC_WHITE_WANDER_ASC)?.data)?;
    set_forbid_frames(&mut wander_by, success_forbid, failure_forbid, "Wander ActionSeqContainer")?;
    st.bymls.insert(SRC_WHITE_WANDER_ASC.to_string(), (wander_asc_dst.clone(), wander_by));

    let land_asc_dst: String = pk::land_asc_file(&n.enemy);
    let mut land_by: By = By::parse(&find_entry(&extra, SRC_WHITE_LAND_ASC)?.data)?;
    let Nd::Arr(seqs) = land_by.root.get_mut("ActionSeqs").ok_or(E::Format("bubble_free_flight_ai: LandBattle ActionSeqContainer has no ActionSeqs"))? else {
        return Err(E::Format("bubble_free_flight_ai: LandBattle ActionSeqs is not an array").into());
    };
    let mut hit: usize = 0;
    for s in seqs.iter_mut() {
        if s.get("AinPath").and_then(Nd::as_str) == Some(SRC_BLUE_LAND_AIN) {
            s.set("AinPath", Nd::Str(land_ain.clone()));
            hit += 1;
        }
    }
    if hit == 0 {
        return Err(E::Format("bubble_free_flight_ai: LandBattle ActionSeqs has no Blue LandBattle entry").into());
    }
    set_forbid_frames(&mut land_by, success_forbid, failure_forbid, "LandBattle ActionSeqContainer")?;
    st.bymls.insert(SRC_WHITE_LAND_ASC.to_string(), (land_asc_dst.clone(), land_by));

    let sched_key: String = st
        .ensure_sched(base_pack, n)?
        .ok_or_else(|| Refusal::new(Kind::DataFile, format!("{} has no SchedulerParam", n.base)).at_change(at).at_card(def.id))?;
    if let Some((_, sby)) = st.bymls.get_mut(&sched_key) {
        let Nd::Arr(verbs) = sby.root.get_mut("BrainVerbs").ok_or(E::Format("bubble_free_flight_ai: SchedulerParam has no BrainVerbs"))? else {
            return Err(E::Format("bubble_free_flight_ai: BrainVerbs is not an array").into());
        };
        let wander_work: String = pk::work(&wander_asc_dst);
        let wander: &mut Nd = verbs
            .iter_mut()
            .find(|v| verb_id(v) == Some(WANDER_VERB))
            .ok_or(E::Format("bubble_free_flight_ai: SchedulerParam has no Wander verb"))?;
        wander.set("ActionSeqContainer", Nd::Str(wander_work.clone()));
        let battle: &mut Nd = verbs
            .iter_mut()
            .find(|v| verb_id(v) == Some(BATTLE_VERB))
            .ok_or(E::Format("bubble_free_flight_ai: SchedulerParam has no LandBattle verb"))?;
        battle.set("ActionSeqContainer", Nd::Str(pk::work(&land_asc_dst)));
        let patrol: &mut Nd = verbs
            .iter_mut()
            .find(|v| verb_id(v) == Some(PATROL_VERB))
            .ok_or(E::Format("bubble_free_flight_ai: SchedulerParam has no Patrol verb"))?;
        patrol.set("ActionSeqContainer", Nd::Str(wander_work));
    }

    if let Some(bsa_key) = st.ensure_bsa(base_pack, n)?
        && let Some((_, bby)) = st.bymls.get_mut(&bsa_key)
    {
        bby.root.set("ActionSlotMainAin", Nd::Str(action_ain));
    }

    if swap_physics_cct {
        let cct_dst: String = format!("Phive/CharacterControllerParam/{}.phive__CharacterControllerParam.bgyml", n.enemy);
        let cct_by: By = By::parse(&find_entry(&extra, SRC_BLUE_CCT)?.data)?;
        st.bymls.insert(SRC_BLUE_CCT.to_string(), (cct_dst.clone(), cct_by));

        let ctrl_dst: String = format!("Phive/ControllerSetParam/{}.phive__ControllerSetParam.bgyml", n.enemy);
        let mut ctrl_by: By = By::parse(&find_entry(base_pack, SRC_CTRL_SET)?.data)?;
        ctrl_by.root.set("PathCharacterController", Nd::Str(pk::work(&cct_dst)));
        st.bymls.insert(SRC_CTRL_SET.to_string(), (ctrl_dst.clone(), ctrl_by));

        let phys_dst: String = format!("Component/Physics/{}.engine__component__PhysicsParam.bgyml", n.enemy);
        let mut phys_by: By = By::parse(&find_entry(base_pack, SRC_PHYSICS)?.data)?;
        phys_by.root.set("ControllerSetPath", Nd::Str(pk::work(&ctrl_dst)));
        st.bymls.insert(SRC_PHYSICS.to_string(), (phys_dst.clone(), phys_by));
        st.set_actor_ref(PHYSICS_REF, &phys_dst);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::ainb::audit;
    use crate::custom_enemies::{dodongo, pack as pk, tektites};
    use crate::fight::apply::{apply as apply_recipe, Applied};
    use crate::fight::recipe::{Change, Recipe, FORMAT_V2};
    use crate::romfs::Romfs;
    use crate::sarc;

    fn game() -> Option<Romfs> {
        let p: PB = ootrr_game::test_romfs::path();
        if !p.join("Pack").is_dir() {
            eprintln!("skipped: no game folder at {}, set OOTRR_ROMFS and OOTRR_TESTS=all", p.display());
            return None;
        }
        Some(Romfs::open(&p).unwrap())
    }

    fn pack_of(rf: &mut Romfs, name: &str) -> Vec<Entry> {
        sarc::parse(&rf.read_zs(&pk::pack_of(name)).unwrap()).unwrap()
    }

    fn recipe_v2(enemy: &str, base: &str, changes: Vec<Change>) -> Recipe {
        Recipe { format: FORMAT_V2, enemy: enemy.to_string(), base: base.to_string(), changes, layout: None }
    }

    #[test]
    fn feat_behavior_catalog_lists_cards_and_defaults() {
        let all: &[BehaviorCardDef] = catalog();
        assert_eq!(all.len(), 7);
        let slope: &BehaviorCardDef = find("slope_alignment").unwrap();
        assert_eq!(slope.params.len(), 7);
        assert_eq!(slope.params[0].default.to_json(), J::Num(40.0));
        let indoor: &BehaviorCardDef = find("ignore_indoor_check").unwrap();
        assert_eq!(indoor.params.len(), 1);
        assert_eq!(indoor.params[0].default.to_json(), J::Bool(true));
        let omni: &BehaviorCardDef = find("omni_perception").unwrap();
        assert_eq!(omni.params.len(), 10);
        let ray: &BehaviorCardDef = find("ground_ray_length").unwrap();
        assert_eq!(ray.params.len(), 1);
        let flight: &BehaviorCardDef = find("bubble_flight").unwrap();
        assert_eq!(flight.params.len(), 7);
        let roam: &BehaviorCardDef = find("idle_wander_roam").unwrap();
        assert_eq!(roam.params.len(), 4);
        let green: &BehaviorCardDef = find("bubble_free_flight_ai").unwrap();
        assert_eq!(green.params.len(), 7);
        assert!(find("no_such_card").is_none());
    }

    #[test]
    fn feat_slope_alignment_matches_dodongo_and_accepts_param_tweaks() {
        let Some(mut rf) = game() else { return };
        let es: Vec<Entry> = pack_of(&mut rf, dodongo::BASE);
        let r_default: Recipe = recipe_v2(
            dodongo::CLASS,
            dodongo::BASE,
            vec![Change::Behavior { id: "slope".to_string(), card: "slope_alignment".to_string(), values: Vec::new() }],
        );
        let ap: Applied = apply_recipe(&es, &r_default, &mut rf).unwrap();
        assert!(ap.notes.is_empty(), "{:?}", ap.notes);
        let expected_sf: String = dodongo::slope_file(dodongo::CLASS);
        assert!(ap.own.contains(&expected_sf), "missing {expected_sf} in {:?}", ap.own);
        let sf_entry: &Entry = ap.entries.iter().find(|e| e.name == expected_sf).unwrap();
        assert_eq!(sf_entry.data, dodongo::slope_param().unwrap());
        let actor_entry: &Entry = ap.entries.iter().find(|e| e.name == pk::actor_file(dodongo::CLASS)).unwrap();
        let ay: By = By::parse(&actor_entry.data).unwrap();
        let expected_ref: String = format!("?{expected_sf}");
        assert_eq!(ay.root.get("Components").and_then(|c| c.get(dodongo::SLOPE_KEY)).and_then(Nd::as_str), Some(expected_ref.as_str()));

        let r_tweaked: Recipe = recipe_v2(
            dodongo::CLASS,
            dodongo::BASE,
            vec![Change::Behavior {
                id: "slope".to_string(),
                card: "slope_alignment".to_string(),
                values: vec![
                    ("max_pitch_deg".to_string(), J::Num(55.0)),
                    ("lerp_ratio".to_string(), J::Num(0.35)),
                    ("allow_stranding".to_string(), J::Bool(false)),
                    ("bone_name".to_string(), J::from("Hip")),
                ],
            }],
        );
        let ap2: Applied = apply_recipe(&es, &r_tweaked, &mut rf).unwrap();
        let sf2: &Entry = ap2.entries.iter().find(|e| e.name == expected_sf).unwrap();
        let sy2: By = By::parse(&sf2.data).unwrap();
        assert_eq!(sy2.root.get("MaxPitchDegree"), Some(&Nd::F32(55.0)));
        assert_eq!(sy2.root.get("MaxRollDegree"), Some(&Nd::F32(40.0)));
        assert_eq!(sy2.root.get("LerpRatioUntilFit"), Some(&Nd::F32(0.35)));
        assert_eq!(sy2.root.get("IsAllowStranding"), Some(&Nd::Bool(false)));
        assert_eq!(sy2.root.get("RayCastBoneName").and_then(Nd::as_str), Some("Hip"));
    }

    #[test]
    fn feat_ignore_indoor_check_removes_readers_and_audits_clean_on_tektite_red() {
        let Some(mut rf) = game() else { return };
        let es: Vec<Entry> = pack_of(&mut rf, tektites::RED);
        let r: Recipe = recipe_v2(
            tektites::RED_CLONE,
            tektites::RED,
            vec![Change::Behavior { id: "indoor".to_string(), card: "ignore_indoor_check".to_string(), values: Vec::new() }],
        );
        let ap: Applied = apply_recipe(&es, &r, &mut rf).unwrap();
        assert!(ap.notes.is_empty(), "{:?}", ap.notes);
        let mut cloned_ainbs: usize = 0;
        for p in &ap.own {
            assert!(ap.entries.iter().any(|e| e.name == *p), "missing {p}");
            if p.ends_with(".ainb") {
                let g: Ainb = Ainb::parse(&ap.entries.iter().find(|e| e.name == *p).unwrap().data).unwrap();
                assert!(audit(&g).is_empty(), "audit failed for {p}: {:?}", audit(&g));
                assert_eq!(tektites::readers(&g), 0, "{p} still reads QueryTargetIsIndoor");
                cloned_ainbs += 1;
            }
        }
        assert!(cloned_ainbs >= 4, "expected at least 4 cloned graphs, got {cloned_ainbs}: {:?}", ap.own);
        assert!(ap.own.iter().any(|p| p.contains("ActionSeqContainer")), "{:?}", ap.own);
        assert!(ap.own.iter().any(|p| p.contains("SchedulerParam")), "{:?}", ap.own);
        assert!(ap.own.iter().any(|p| p.contains("BSAParam")), "{:?}", ap.own);
        let actor_entry: &Entry = ap.entries.iter().find(|e| e.name == pk::actor_file(tektites::RED_CLONE)).unwrap();
        let ay: By = By::parse(&actor_entry.data).unwrap();
        let bsa_ref: &str = ay.root.get("Components").and_then(|c| c.get("BSARef")).and_then(Nd::as_str).unwrap();
        assert!(bsa_ref.contains(tektites::RED_CLONE), "{bsa_ref}");

        let r_off: Recipe = recipe_v2(
            tektites::RED_CLONE,
            tektites::RED,
            vec![Change::Behavior {
                id: "indoor".to_string(),
                card: "ignore_indoor_check".to_string(),
                values: vec![("enabled".to_string(), J::Bool(false))],
            }],
        );
        let ap_off: Applied = apply_recipe(&es, &r_off, &mut rf).unwrap();
        assert_eq!(ap_off.notes.len(), 1);
        assert!(ap_off.notes[0].text.contains("nothing changed"));
    }

    #[test]
    fn feat_unknown_behavior_card_and_bad_params_return_refusal() {
        let e: Refusal = check_card("does_not_exist", &[]).unwrap_err();
        assert_eq!((e.kind, e.card.as_deref()), (Kind::NoCard, Some("does_not_exist")));
        let bad_key: Refusal = check_card("slope_alignment", &[("bogus".to_string(), J::Int(1))]).unwrap_err();
        assert_eq!(bad_key.kind, Kind::NoInput);
        let bad_val: Refusal = check_card("slope_alignment", &[("max_pitch_deg".to_string(), J::from("high"))]).unwrap_err();
        assert_eq!(bad_val.kind, Kind::BadValue);
        let Some(mut rf) = game() else { return };
        let es: Vec<Entry> = pack_of(&mut rf, dodongo::BASE);
        let r: Recipe = recipe_v2(
            dodongo::CLASS,
            dodongo::BASE,
            vec![Change::Behavior { id: "x".to_string(), card: "not_a_real_card".to_string(), values: Vec::new() }],
        );
        let err: Refusal = match apply_recipe(&es, &r, &mut rf) {
            Err(Fail::Refused(x)) => x,
            other => panic!("expected refusal, got {other:?}"),
        };
        assert_eq!((err.kind, err.change, err.card.as_deref()), (Kind::NoCard, Some(0), Some("not_a_real_card")));
    }
}
