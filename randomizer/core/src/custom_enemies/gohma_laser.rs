use crate::ainb::build::{Spec, QUERY};
use crate::ainb::graft::{root as graph_root, SEQUENTIAL};
use crate::ainb::{Ainb, Plug};
use crate::byml::{Byml, Node};
use crate::cow_clone::rows::heap;
use crate::custom_enemies::pack::{self, actor_file, pack_of, packed, read_z, rows_by, tags, work, Made, Tables};
use crate::custom_enemies::readback as rb;
use crate::difficulty::backup::feed;
use crate::difficulty::hook::{flag, PARALLEL};
use crate::error::{Error as E, Res};
use crate::flow_locations::dict_id;
use crate::modpack::Pack;
use crate::pickup_pack::rows::{self, ACTOR_INFO, HEAP};
use crate::pickup_pack::sizes::file_size;
use crate::pickup_pack::PACK_DICT;
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::sarc::{self, Entry};

pub const BASE: &str = "Enemy_DungeonBoss_Gohma";
pub const BEAM_BASE: &str = "BeamosBeam";
pub const BEAM_CLASS: &str = "BeamosBeam_C_Gohma";
pub const BEAMOS_BASE: &str = "Enemy_Beamos";
pub const HEAP_ROOM: i32 = 0x20000;
pub const SHOOTER_SRC: &str = "Component/ShooterParam/Enemy_Beamos.game__component__ShooterParam.bgyml";
pub const SHOOTER_CLONE: &str = "Component/ShooterParam/Enemy_C_GohmaLaser.game__component__ShooterParam.bgyml";
pub const BEAM_BB_TABLE_OWN: &str = "Component/Blackboard/BlackboardParamTable/BeamosBeam.engine__component__BlackboardParamTable.bgyml";
pub const BEAM_BB_TABLE_CLONE: &str = "Component/Blackboard/BlackboardParamTable/BeamosBeam_C_Gohma.engine__component__BlackboardParamTable.bgyml";
pub const BEAM_BB_INFO_OWN: &str = "Component/Blackboard/BlackboardInfo/BeamosBeam.engine__component__BlackboardInfo.bgyml";
pub const BEAM_BB_INFO_CLONE: &str = "Component/Blackboard/BlackboardInfo/BeamosBeam_C_Gohma.engine__component__BlackboardInfo.bgyml";
pub const UTILITY_OWN: &str = "AI/Enemy_DungeonBoss_Gohma.utility.root.ainb";
pub const BASIC_ATTACK_OWN: &str = "AI/DungeonBossGohma.action.basicattack.module.ainb";
pub const CIRCLE_SUMMON_OWN: &str = "AI/DungeonBossGohma_CircleMoveAndSummonLarva.actionseq.root.ainb";
pub const HOLDER_OWN: &str = "Component/ActorHolderParam/Enemy_DungeonBoss_Gohma.game__component__ActorHolderParam.bgyml";
pub const MOVEMENT_OWN: &str = "BSA/MovementParam/Enemy_DungeonBoss_Gohma.game__bsa__MovementParam.bgyml";
pub const EYE_BONE: &str = "Eyeball";
pub const BEAM_KEY: &str = "Beam";
pub const EGG_KEY: &str = "Egg";
pub const GROUND_EGG_KEY: &str = "GroundEgg";
pub const GROUND_EGG_MAX: i32 = 2;
pub const CEILING_WAIT_FRAMES: f32 = 360.0;
pub const WAIT_OPEN_FRAMES: f32 = 75.0;
pub const BURST_ONE_FRAMES: f32 = 75.0;
pub const WAIT_DOUBLE_FRAMES: f32 = 45.0;
pub const BURST_TWO_FRAMES: f32 = 60.0;
pub const WAIT_MELEE_FRAMES: f32 = 90.0;
pub const BEAM_RANGE: f32 = 50.0;
pub const BEAM_RADIUS_SCALE: f32 = 2.5;
pub const BEAM_DAMAGE: i32 = 8;
pub const LAND_BATTLE_VERB: i32 = 12;
pub const STUN_ATTR: i32 = 3;
pub const SEED: &str = "ootrr gohma dark souls";
pub const NOTE: &str = "Dark Souls Queen Gohma: upgrades Queen Gohma with sweeping eye lasers, ground egg tosses, and aggressive rush and claw tempo.";

const BOOL_SEL: u16 = 7;
const COUNTER: &str = "ExecuteGenericCounter";
const SET_BUSY: &str = "ExecuteGenericSetResultBusy";
const PREPARE: &str = "ExecuteShooterPrepare";
const SHOOT: &str = "OneShotShooterShoot";
const SLEEP: &str = "OneShotShooterRequestSleep";
const HOLDER_CREATE: &str = "OneShotActorHolderTryRequestCreateActor";
const HOLDER_WAKE: &str = "OneShotActorHolderTryCancelSleepActor";
const Q_BONE_MTX: &str = "QueryModelGetBoneMatrix34f";
const Q_MTX_SPLIT: &str = "QueryMathMtx34fToVec3fMat33f";
const Q_TARGET: &str = "QueryTargetGetTargetInfoActor";
const Q_CALC_ROT: &str = "QueryMathCalcRotTowardTarget";
const Q_BRAIN_VERB: &str = "QueryBSAIsBrainVerb";
const Q_ACT_ATTR: &str = "QueryBSAIsActionVerbAttribute";
const Q_INVERT: &str = "QueryInvertBool";
const Q_AND: &str = "QueryLogicalConjunction";
const ACTOR_ID: &str = "engine::actor::ActorId";
const OVER: &str = "bb::OverwriteParam";
const MAT33: &str = "const sead::Matrix33f";
const MAT34: &str = "const sead::Matrix34f";
const U32_PTR: &str = "const u32";

pub fn sources() -> Vec<String> {
    vec![pack_of(BASE), pack_of(BEAM_BASE), pack_of(BEAMOS_BASE)]
}

fn get<'a>(es: &'a [Entry], p: &str) -> Res<&'a Entry> {
    es.iter().find(|e| e.name == p).ok_or_else(|| E::Msg(format!("gohma laser: pack has no {p}")))
}

fn replace_or_push(es: &mut Vec<Entry>, name: &str, data: Vec<u8>) {
    if let Some(e) = es.iter_mut().find(|e| e.name == name) {
        e.data = data;
    } else {
        es.push(Entry { name: name.to_string(), data });
    }
}

fn xyz(x: f32, y: f32, z: f32) -> Vec<u8> {
    [x, y, z].iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn key(a: &mut Ainb, k: &str) -> Vec<u8> {
    a.pool.add(k).to_le_bytes().to_vec()
}

fn counter_node(a: &mut Ainb, seed: &str, frames: f32) -> Res<usize> {
    a.add_node(
        &Spec::node(COUNTER, seed)
            .prop(0, "ResultBeforeFinish", 1i32.to_le_bytes().to_vec())
            .prop(0, "ResultOnFinish", 2i32.to_le_bytes().to_vec())
            .prop(2, "BaseFrameTime", frames.to_le_bytes().to_vec())
            .prop(2, "RandomTimeMax", 0.0f32.to_le_bytes().to_vec())
            .spare(2, "ElapsedFrameTime")
            .spare(2, "PercentComplete")
            .spare(2, "RemainingFrameTime"),
    )
}

fn prepare_beam(a: &mut Ainb, seed: &str, beam_k: &[u8], empty_k: &[u8], q_split: usize, q_aim: usize) -> Res<usize> {
    let n: usize = a.add_node(
        &Spec::node(PREPARE, seed)
            .prop(1, "IsSuccessOnPrepare", flag(false))
            .idle(0, "ShootedIndex", (-1i32).to_le_bytes().to_vec())
            .idle(1, "IsEnabledAttention", flag(false))
            .constant(1, "IsSetParentChildDependency", flag(true))
            .idle(2, "PrepareScale", (-1.0f32).to_le_bytes().to_vec())
            .constant(3, "ActorName", beam_k.to_vec())
            .constant(3, "TrackBoneName", empty_k.to_vec())
            .linked(4, "PreparePos", q_split, 0)
            .idle_ptr("OverwriteParam", OVER)
            .linked_ptr("PrepareRot", MAT33, q_aim)
            .spare(0, "ShootableIndex"),
    )?;
    feed(a, q_split, n, "Translation")?;
    feed(a, q_aim, n, "Rotation")?;
    Ok(n)
}

fn shoot_beam(a: &mut Ainb, seed: &str, beam_k: &[u8]) -> Res<usize> {
    a.add_node(
        &Spec::node(SHOOT, seed)
            .prop(1, "ExecuteEveryFrame", flag(false))
            .idle(0, "ActorIndex", (-1i32).to_le_bytes().to_vec())
            .idle(0, "AddDamage", 0i32.to_le_bytes().to_vec())
            .idle(0, "AttackParamAttackType", 1i32.to_le_bytes().to_vec())
            .constant(0, "LayerSensor", 8i32.to_le_bytes().to_vec())
            .idle(1, "IsAddBaseAttack", flag(false))
            .idle(1, "IsSetLayerSensorFromAffiliation", flag(false))
            .idle(2, "DamageRate", 1.0f32.to_le_bytes().to_vec())
            .constant(3, "ActorName", beam_k.to_vec())
            .idle(4, "InitAngularVel", xyz(0.0, 0.0, 0.0))
            .idle(4, "InitVel", xyz(0.0, 0.0, 0.0))
            .idle_ptr("ActorNameHash", U32_PTR)
            .idle_ptr("OverwriteParam", OVER),
    )
}

fn sleep_beam(a: &mut Ainb, seed: &str, beam_k: &[u8], every_frame: bool) -> Res<usize> {
    a.add_node(
        &Spec::node(SLEEP, seed)
            .prop(1, "ExecuteEveryFrame", flag(every_frame))
            .constant(0, "Index", 0i32.to_le_bytes().to_vec())
            .constant(3, "ActorName", beam_k.to_vec())
            .idle_ptr("ActorNameHash", U32_PTR),
    )
}

fn wake_egg(a: &mut Ainb, seed: &str, index: i32, egg_k: &[u8], q_split: usize) -> Res<usize> {
    let n: usize = a.add_node(
        &Spec::node(HOLDER_WAKE, seed)
            .prop(1, "ExecuteEveryFrame", flag(false))
            .prop(1, "IsForeachActor", flag(false))
            .constant(0, "Index", index.to_le_bytes().to_vec())
            .constant(3, "Key", egg_k.to_vec())
            .linked(4, "Pos", q_split, 0)
            .constant(4, "Scale", xyz(1.0, 1.0, 1.0))
            .idle_ptr("OverwriteParam", OVER)
            .idle_ptr("Rot", MAT33),
    )?;
    feed(a, q_split, n, "Translation")?;
    Ok(n)
}

pub fn beam_bb_table(base: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(base)?;
    let arr: &mut Vec<Node> = y.root.get_mut("BlackboardParamF32Array").and_then(|v| match v { Node::Arr(a) => Some(a), _ => None }).ok_or(E::Format("gohma laser: beam table has no BlackboardParamF32Array"))?;
    let mut power: bool = false;
    let mut range: bool = false;
    let mut radius: bool = false;
    for row in arr.iter_mut() {
        match row.get("BBKey").and_then(|v| v.as_str()) {
            Some("BeamPowerRate") => {
                row.set("InitVal", Node::F32(1.0));
                power = true;
            }
            Some("BeamosBeamRange") => {
                row.set("InitVal", Node::F32(BEAM_RANGE));
                row.set("IsInstanceParam", Node::Bool(false));
                range = true;
            }
            Some("BeamRadiusScale") => {
                row.set("InitVal", Node::F32(BEAM_RADIUS_SCALE));
                radius = true;
            }
            _ => {}
        }
    }
    if !power || !range || !radius {
        return Err(E::Format("gohma laser: beam table missing BeamPowerRate, BeamosBeamRange, or BeamRadiusScale"));
    }
    if let Some(Node::Arr(s32s)) = y.root.get_mut("BlackboardParamS32Array") {
        for row in s32s.iter_mut() {
            if row.get("BBKey").and_then(|v| v.as_str()) == Some("BeamosBeamDamage") {
                row.set("InitVal", Node::I32(BEAM_DAMAGE));
            }
        }
    }
    y.write()
}

pub fn beam_bb_info(base: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(base)?;
    let arr: &mut Vec<Node> = y.root.get_mut("BlackboardParamTables").and_then(|v| match v { Node::Arr(a) => Some(a), _ => None }).ok_or(E::Format("gohma laser: beam info has no BlackboardParamTables"))?;
    if arr.is_empty() {
        return Err(E::Format("gohma laser: beam info has empty BlackboardParamTables"));
    }
    arr[0] = Node::Str(work(BEAM_BB_TABLE_CLONE));
    y.write()
}

pub fn shooter_param(base: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(base)?;
    let arr: &mut Vec<Node> = y.root.get_mut("ShootableActorSettings").and_then(|v| match v { Node::Arr(a) => Some(a), _ => None }).ok_or(E::Format("gohma laser: shooter has no ShootableActorSettings"))?;
    let first: &mut Node = arr.first_mut().ok_or(E::Format("gohma laser: shooter has empty ShootableActorSettings"))?;
    first.set("Actor", Node::Str(work(&actor_file(BEAM_CLASS))));
    y.write()
}

pub fn gohma_actor_param(base: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(base)?;
    let comps: &mut Node = y.root.get_mut("Components").ok_or(E::Format("gohma laser: Gohma ActorParam has no Components"))?;
    comps.set("ShooterRef", Node::Str(format!("?{SHOOTER_CLONE}")));
    y.write()
}

pub fn movement_param(base: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(base)?;
    let pairs: [(&str, f32); 11] = [
        ("RunSpeed", 12.5),
        ("RunRotateSpeed", 360.0),
        ("DashSpeed", 15.0),
        ("DashRotateSpeed", 360.0),
        ("JogSpeed", 8.5),
        ("JogRotateSpeed", 360.0),
        ("WalkSpeed", 6.0),
        ("WalkRotateSpeed", 140.0),
        ("EscapeSpeed", 13.5),
        ("WalkBackwardsSpeed", -9.0),
        ("RotateSpeed", 140.0),
    ];
    for (k, v) in pairs {
        y.root.set(k, Node::F32(v));
    }
    y.write()
}

pub fn actor_holder_param(base: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(base)?;
    let settings: &mut Node = y.root.get_mut("ActorHoldSettings").ok_or(E::Format("gohma laser: ActorHolderParam has no ActorHoldSettings"))?;
    let mut ground: Node = settings.get(EGG_KEY).ok_or(E::Format("gohma laser: ActorHoldSettings has no Egg"))?.clone();
    ground.set("MaxActors", Node::I32(GROUND_EGG_MAX));
    settings.set(GROUND_EGG_KEY, ground);
    y.write()
}

pub fn circle_summon(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let busy_ids: Vec<usize> = a.find_els(SET_BUSY);
    if busy_ids.len() != 1 {
        return Err(E::Msg(format!("gohma laser: expected 1 {SET_BUSY} in circle_summon, got {}", busy_ids.len())));
    }
    let busy: u32 = busy_ids[0] as u32;
    let limit: usize = counter_node(&mut a, &format!("{SEED} ceiling_limit"), CEILING_WAIT_FRAMES)?;
    let mut retargeted: usize = 0;
    for idx in 0..a.params.len() {
        if a.el_type(idx) == BOOL_SEL {
            let b: usize = a.params[idx].pl[2][1] as usize;
            let n: usize = a.params[idx].pl[2][0] as usize;
            if let Some(slice) = a.params[idx].plugs.get_mut(b..b + n) {
                for p in slice.iter_mut() {
                    if p.a == busy {
                        p.a = limit as u32;
                        retargeted += 1;
                    }
                }
            }
        }
    }
    if retargeted != 1 {
        return Err(E::Msg(format!("gohma laser: expected 1 ceiling busy plug, retargeted {retargeted}")));
    }
    rb::sound(&a, format_args!("gohma circle_summon: "), "; ")?;
    rb::graph(&a, rb::Keep::Links, E::Format("gohma laser: written circle_summon graph does not read back"))
}

pub fn basic_attack(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let mut waits: usize = 0;
    let mut chances: usize = 0;
    let mut turns: usize = 0;
    for idx in 0..a.params.len() {
        match a.el_name(idx) {
            "SelectorGenericFrameCounter" => {
                if a.prop_f32(idx, "CountFrames").is_some() {
                    a.set_prop_f32(idx, "CountFrames", 30.0)?;
                    if a.prop_f32(idx, "RandomAddCountFrames").is_some() {
                        a.set_prop_f32(idx, "RandomAddCountFrames", 15.0)?;
                    }
                    waits += 1;
                }
            }
            "ExecuteGenericCounter" => {
                if a.prop_f32(idx, "BaseFrameTime").is_some() {
                    a.set_prop_f32(idx, "BaseFrameTime", 45.0)?;
                    chances += 1;
                }
            }
            "QueryApproachDesiredRotation" => {
                if let Some(g) = a.find_in(idx, 2, "RotationSpeed") {
                    a.set_in_val(2, g, &120.0f32.to_le_bytes())?;
                    if let Some(ga) = a.find_in(idx, 2, "ApproachRate") {
                        a.set_in_val(2, ga, &0.35f32.to_le_bytes())?;
                    }
                    turns += 1;
                }
            }
            _ => {}
        }
    }
    if waits == 0 || chances == 0 || turns == 0 {
        return Err(E::Msg(format!("gohma laser: basicattack patch counts waits={waits} chances={chances} turns={turns}")));
    }
    rb::sound(&a, format_args!("gohma basicattack: "), "; ")?;
    rb::graph(&a, rb::Keep::Links, E::Format("gohma laser: written basicattack graph does not read back"))
}

pub fn utility_root(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let top: usize = graph_root(&a).ok_or(E::Format("gohma laser: Gohma utility root missing"))?;
    if a.el_type(top) != PARALLEL {
        return Err(E::Format("gohma laser: Gohma utility root is not Simultaneous"));
    }
    let s = |n: &str| -> String { format!("{SEED} {n}") };
    let beam_k: Vec<u8> = key(&mut a, BEAM_KEY);
    let bone_k: Vec<u8> = key(&mut a, EYE_BONE);
    let empty_k: Vec<u8> = key(&mut a, "");
    let egg_k: Vec<u8> = key(&mut a, GROUND_EGG_KEY);

    let bone_seed: String = s("eye_bone");
    let mut bone_spec: Spec = Spec::node(Q_BONE_MTX, &bone_seed)
        .prop(1, "IsIgnoreNotBoneExistsError", flag(false))
        .prop(1, "OutputOnlyOnEnter", flag(false))
        .prop(3, "BoneName", bone_k)
        .spare(1, "IsValid")
        .out_ptr("Mat34F", MAT34);
    bone_spec.role = QUERY;
    let q_bone: usize = a.add_node(&bone_spec)?;
    let q_split: usize = a.add_node(
        &Spec::query(Q_MTX_SPLIT, &s("eye_split"))
            .linked_ptr("Matrix34f", MAT34, q_bone)
            .out(4, "Translation")
            .spare_ptr("Rotation", MAT33),
    )?;
    feed(&mut a, q_bone, q_split, "Mat34F")?;
    let q_target: usize = a.add_node(
        &Spec::query(Q_TARGET, &s("target_info"))
            .idle(0, "TargetSlot", 0i32.to_le_bytes().to_vec())
            .spare(0, "Affinity")
            .spare(1, "isForbidAttackPermission")
            .spare(1, "IsTargetInfoUpToDate")
            .spare(1, "IsValidTargetInfo")
            .spare(2, "FrameTimeSinceLastUpdate")
            .spare(2, "FrameTimeSinceTargetSet")
            .out(4, "LastUpdatedAttackPos")
            .spare(4, "LastUpdatedLinearVelocity")
            .spare(4, "LastUpdatedLookAtPos")
            .spare(4, "LastUpdatedPos")
            .spare_ptr("ActorId", ACTOR_ID)
            .spare_ptr("LastUpdatedRot", MAT33)
            .spare_ptr("PerceptionEmitterID", U32_PTR)
            .spare_ptr("TransceiverID", U32_PTR),
    )?;
    let q_aim: usize = a.add_node(
        &Spec::query(Q_CALC_ROT, &s("aim_rot"))
            .linked(4, "FromPos", q_split, 0)
            .linked(4, "TargetPos", q_target, 0)
            .constant(4, "UpVec", xyz(0.0, 1.0, 0.0))
            .out_ptr("Rotation", MAT33),
    )?;
    feed(&mut a, q_split, q_aim, "Translation")?;
    feed(&mut a, q_target, q_aim, "LastUpdatedAttackPos")?;

    let create_eggs: usize = a.add_node(
        &Spec::node(HOLDER_CREATE, &s("create_eggs"))
            .prop(1, "ExecuteEveryFrame", flag(false))
            .prop(1, "IsForeachActor", flag(true))
            .constant(0, "Index", 0i32.to_le_bytes().to_vec())
            .constant(3, "Key", egg_k.clone()),
    )?;
    let wait_open: usize = counter_node(&mut a, &s("wait_open"), WAIT_OPEN_FRAMES)?;
    let prep_1: usize = prepare_beam(&mut a, &s("prep_1"), &beam_k, &empty_k, q_split, q_aim)?;
    let shoot_1: usize = shoot_beam(&mut a, &s("shoot_1"), &beam_k)?;
    let hold_1: usize = counter_node(&mut a, &s("hold_1"), BURST_ONE_FRAMES)?;
    let sleep_1: usize = sleep_beam(&mut a, &s("sleep_1"), &beam_k, false)?;
    let egg_0: usize = wake_egg(&mut a, &s("egg_0"), 0, &egg_k, q_split)?;
    let wait_double: usize = counter_node(&mut a, &s("wait_double"), WAIT_DOUBLE_FRAMES)?;
    let prep_2: usize = prepare_beam(&mut a, &s("prep_2"), &beam_k, &empty_k, q_split, q_aim)?;
    let shoot_2: usize = shoot_beam(&mut a, &s("shoot_2"), &beam_k)?;
    let hold_2: usize = counter_node(&mut a, &s("hold_2"), BURST_TWO_FRAMES)?;
    let sleep_2: usize = sleep_beam(&mut a, &s("sleep_2"), &beam_k, false)?;
    let wait_melee: usize = counter_node(&mut a, &s("wait_melee"), WAIT_MELEE_FRAMES)?;
    let egg_1: usize = wake_egg(&mut a, &s("egg_1"), 1, &egg_k, q_split)?;

    let seq: usize = a.add_node(
        &Spec::composite(SEQUENTIAL, &s("loop"))
            .prop(0, "BusyPolicy", 2i32.to_le_bytes().to_vec())
            .prop(0, "NumLoop", 0i32.to_le_bytes().to_vec())
            .prop(0, "PlayPolicy", 0i32.to_le_bytes().to_vec())
            .prop(0, "ResultPolicy", 0i32.to_le_bytes().to_vec())
            .prop(1, "IsDelayJudge", flag(false))
            .prop(1, "IsLoop", flag(true))
            .prop(1, "IsUpdateNextInFrame", flag(true))
            .kid(create_eggs, "")
            .kid(wait_open, "")
            .kid(prep_1, "")
            .kid(shoot_1, "")
            .kid(hold_1, "")
            .kid(sleep_1, "")
            .kid(egg_0, "")
            .kid(wait_double, "")
            .kid(prep_2, "")
            .kid(shoot_2, "")
            .kid(hold_2, "")
            .kid(sleep_2, "")
            .kid(wait_melee, "")
            .kid(egg_1, ""),
    )?;
    let stop: usize = sleep_beam(&mut a, &s("stop"), &beam_k, true)?;
    let q_land: usize = a.add_node(
        &Spec::query(Q_BRAIN_VERB, &s("is_land"))
            .constant(0, "BrainBerb", LAND_BATTLE_VERB.to_le_bytes().to_vec())
            .out(1, "Bool"),
    )?;
    let q_stun: usize = a.add_node(
        &Spec::query(Q_ACT_ATTR, &s("is_stun"))
            .constant(0, "Attribute", STUN_ATTR.to_le_bytes().to_vec())
            .out(1, "Bool"),
    )?;
    let q_not_stun: usize = a.add_node(
        &Spec::query(Q_INVERT, &s("not_stun"))
            .linked(1, "Bool", q_stun, 0)
            .out(1, "Bool"),
    )?;
    feed(&mut a, q_stun, q_not_stun, "Bool")?;
    let q_can: usize = a.add_node(
        &Spec::query(Q_AND, &s("can_fire"))
            .linked(1, "ValueA", q_land, 0)
            .linked(1, "ValueB", q_not_stun, 0)
            .out(1, "Result"),
    )?;
    feed(&mut a, q_land, q_can, "Bool")?;
    feed(&mut a, q_not_stun, q_can, "Bool")?;
    let gate: usize = a.add_node(
        &Spec::composite(BOOL_SEL, &s("gate"))
            .prop(0, "CalculateTiming", 0i32.to_le_bytes().to_vec())
            .prop(1, "ChildFrameSync", flag(false))
            .prop(1, "InputValue", flag(false))
            .prop(1, "IsNoSelectWhenChildBusy", flag(false))
            .linked(1, "Input", q_can, 0)
            .kid(seq, "True")
            .kid(stop, "False"),
    )?;
    feed(&mut a, q_can, gate, "Result")?;
    let empty: u32 = a.pool.add("");
    let at: usize = a.params[top].group(2).len();
    a.params[top].add_plug(2, at, Plug { a: gate as u32, b: empty, extra: Vec::new() })?;
    rb::sound(&a, format_args!("gohma laser: "), "; ")?;
    rb::graph(&a, rb::Keep::Links, E::Format("gohma laser: written utility graph does not read back"))
}

pub fn stage(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst) -> Res<Made> {
    let mut m: Made = Made::default();
    let mut t: Tables = Tables::load(rf, have)?;

    let beam_bz: Vec<u8> = read_z(rf, have, &pack_of(BEAM_BASE))?;
    let beam_braw: Vec<u8> = rf.zs.decompress(&beam_bz)?;
    let beam_base: Vec<Entry> = sarc::parse(&beam_braw)?;
    let beam_pid: u32 = dict_id(&beam_bz).unwrap_or(PACK_DICT);
    let beam_near: Vec<(String, usize)> = beam_base.iter().map(|e| (e.name.clone(), e.data.len())).collect();
    let bb_tab: Vec<u8> = beam_bb_table(&get(&beam_base, BEAM_BB_TABLE_OWN)?.data)?;
    let bb_inf: Vec<u8> = beam_bb_info(&get(&beam_base, BEAM_BB_INFO_OWN)?.data)?;
    let beam_ap: Vec<u8> = pack::actor_param_with(BEAM_BASE, &[("BlackboardRef", format!("?{BEAM_BB_INFO_CLONE}"))])?;
    let mut beam_es: Vec<Entry> = beam_base.clone();
    beam_es.push(Entry { name: BEAM_BB_TABLE_CLONE.to_string(), data: bb_tab.clone() });
    beam_es.push(Entry { name: BEAM_BB_INFO_CLONE.to_string(), data: bb_inf.clone() });
    beam_es.push(Entry { name: actor_file(BEAM_CLASS), data: beam_ap.clone() });
    let beam_raw: Vec<u8> = sarc::write(&beam_es)?;
    for (p, len) in [(BEAM_BB_TABLE_CLONE, bb_tab.len()), (BEAM_BB_INFO_CLONE, bb_inf.len())] {
        m.sizes.push((p.to_string(), file_size(rst, &beam_near, p, len)?));
    }
    let beam_own: String = actor_file(BEAM_CLASS);
    m.sizes.push((beam_own.clone(), file_size(rst, &beam_near, &beam_own, beam_ap.len())?));
    packed(&mut m, BEAM_CLASS, &beam_raw, beam_pid)?;
    rows_by("gohma laser", &mut t.info, &mut t.game, BEAM_BASE, BEAM_CLASS, |own| heap(own, beam_braw.len(), beam_raw.len()), &[])?;
    tags(&mut t.tag, BEAM_BASE, BEAM_CLASS)?;

    let beamos_bz: Vec<u8> = read_z(rf, have, &pack_of(BEAMOS_BASE))?;
    let beamos_braw: Vec<u8> = rf.zs.decompress(&beamos_bz)?;
    let beamos_es: Vec<Entry> = sarc::parse(&beamos_braw)?;
    let beamos_near: Vec<(String, usize)> = beamos_es.iter().map(|e| (e.name.clone(), e.data.len())).collect();
    let shooter_data: Vec<u8> = shooter_param(&get(&beamos_es, SHOOTER_SRC)?.data)?;

    let gohma_bz: Vec<u8> = read_z(rf, have, &pack_of(BASE))?;
    let gohma_braw: Vec<u8> = rf.zs.decompress(&gohma_bz)?;
    let gohma_base: Vec<Entry> = sarc::parse(&gohma_braw)?;
    let gohma_pid: u32 = dict_id(&gohma_bz).unwrap_or(PACK_DICT);
    let gohma_near: Vec<(String, usize)> = gohma_base.iter().map(|e| (e.name.clone(), e.data.len())).collect();
    let gohma_own: String = actor_file(BASE);
    let gohma_ap: Vec<u8> = gohma_actor_param(&get(&gohma_base, &gohma_own)?.data)?;
    let util_data: Vec<u8> = utility_root(&get(&gohma_base, UTILITY_OWN)?.data)?;
    let attack_data: Vec<u8> = basic_attack(&get(&gohma_base, BASIC_ATTACK_OWN)?.data)?;
    let circle_data: Vec<u8> = circle_summon(&get(&gohma_base, CIRCLE_SUMMON_OWN)?.data)?;
    let holder_data: Vec<u8> = actor_holder_param(&get(&gohma_base, HOLDER_OWN)?.data)?;
    let move_data: Vec<u8> = movement_param(&get(&gohma_base, MOVEMENT_OWN)?.data)?;
    let mut gohma_es: Vec<Entry> = gohma_base.clone();
    replace_or_push(&mut gohma_es, SHOOTER_CLONE, shooter_data.clone());
    replace_or_push(&mut gohma_es, &gohma_own, gohma_ap.clone());
    replace_or_push(&mut gohma_es, UTILITY_OWN, util_data.clone());
    replace_or_push(&mut gohma_es, BASIC_ATTACK_OWN, attack_data.clone());
    replace_or_push(&mut gohma_es, CIRCLE_SUMMON_OWN, circle_data.clone());
    replace_or_push(&mut gohma_es, HOLDER_OWN, holder_data.clone());
    replace_or_push(&mut gohma_es, MOVEMENT_OWN, move_data.clone());
    let gohma_raw: Vec<u8> = sarc::write(&gohma_es)?;
    m.sizes.push((SHOOTER_CLONE.to_string(), file_size(rst, &beamos_near, SHOOTER_CLONE, shooter_data.len())?));
    for (p, len) in [
        (gohma_own.as_str(), gohma_ap.len()),
        (UTILITY_OWN, util_data.len()),
        (BASIC_ATTACK_OWN, attack_data.len()),
        (CIRCLE_SUMMON_OWN, circle_data.len()),
        (HOLDER_OWN, holder_data.len()),
        (MOVEMENT_OWN, move_data.len()),
    ] {
        m.sizes.push((p.to_string(), file_size(rst, &gohma_near, p, len)?));
    }
    packed(&mut m, BASE, &gohma_raw, gohma_pid)?;
    let mut row: Node = rows::need(&t.info, BASE, ACTOR_INFO)?.clone();
    let new_heap: i32 = heap(rows::own_heap(&t.info, BASE)? + HEAP_ROOM, gohma_braw.len(), gohma_raw.len())?;
    pack::set_int(&mut row, HEAP, new_heap);
    rows::insert(&mut t.info, row)?;

    t.outs(&mut m.outs)?;
    Ok(m)
}

pub fn write(rf: &mut Romfs, pk: &Pack, rst: &mut Option<Rst>) -> Res<usize> {
    pack::write_staged(rf, pk, rst, "gohma laser: no size table", |rf, have, t| stage(rf, have, t))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::rsizetable;

    fn romfs() -> Option<Romfs> {
        let p: String = std::env::var("OOTRR_ROMFS").ok()?;
        Some(Romfs::open(&PB::from(p)).unwrap())
    }

    #[test]
    fn feat_gohma_laser_utility_graph_audits_and_stages() {
        let Some(mut rf): Option<Romfs> = romfs() else { return };
        let rst: Rst = rsizetable::load(&mut rf).unwrap();
        let m: Made = stage(&mut rf, &|_| None, &rst).unwrap();
        assert!(m.outs.iter().any(|o| o.path == pack_of(BEAM_CLASS)));
        assert!(m.outs.iter().any(|o| o.path == pack_of(BASE)));
        let g_out: &crate::staging::Out = m.outs.iter().find(|o| o.path == pack_of(BASE)).unwrap();
        let g_raw: Vec<u8> = rf.zs.decompress(&g_out.z).unwrap();
        let g_es: Vec<Entry> = sarc::parse(&g_raw).unwrap();
        let u_raw: &[u8] = &get(&g_es, UTILITY_OWN).unwrap().data;
        let a: Ainb = Ainb::parse(u_raw).unwrap();
        assert_eq!(crate::ainb::audit(&a).len(), 0);
        assert_eq!(a.find_els(PREPARE).len(), 2);
        assert_eq!(a.find_els(SHOOT).len(), 2);
        assert_eq!(a.find_els(SLEEP).len(), 3);
        assert_eq!(a.find_els(HOLDER_CREATE).len(), 1);
        assert_eq!(a.find_els(HOLDER_WAKE).len(), 2);
        assert_eq!(a.find_els(Q_BRAIN_VERB).len(), 1);
        let ba_raw: &[u8] = &get(&g_es, BASIC_ATTACK_OWN).unwrap().data;
        let ba: Ainb = Ainb::parse(ba_raw).unwrap();
        assert_eq!(crate::ainb::audit(&ba).len(), 0);
        let cs_raw: &[u8] = &get(&g_es, CIRCLE_SUMMON_OWN).unwrap().data;
        let cs: Ainb = Ainb::parse(cs_raw).unwrap();
        assert_eq!(crate::ainb::audit(&cs).len(), 0);
        assert_eq!(a.find_els(Q_CALC_ROT).len(), 1);
        assert_eq!(a.find_els(Q_TARGET).len(), 1);
    }
}
