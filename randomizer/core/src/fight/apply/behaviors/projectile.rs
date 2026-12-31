use super::chains::{find_bb_bool_table, original_graph, parse_tune, pose, tuned_copy};
use super::combat::{attach_shooter_pack, derived_projectile_name, Conversion, CONVERSION_ELEMENTS};
use super::feints::{build_play, counter, dispatch_in_root, patch_dispatch, run_of, timed, Guard, IDLE};
use super::poe::add_modc;
use super::steer::{aim_bone, bone_matrix, f32_le, face_target, hold_bone, live_target, s32_le, toward, MAT33, MAT34, U32_PTR, VEC3};
use super::*;
use crate::ainb::graft::{add_command, valid_command_name};
use crate::difficulty::elink::{self, Link};

const STATE: u16 = 500;
const MODULE_CALL: u8 = 2;
const OVERWRITE: &str = "bb::OverwriteParam";
const RESET_SPEED: &str = "Cct.ResetForwardSpeed.module";
const PREPARE: &str = "ExecuteShooterPrepare";
const SHOOT: &str = "OneShotShooterShoot";
const SLEEP_PREPARED: &str = "OneShotPrapreShooterSleep";
const HAS_PREPARED: &str = "QueryShooterHasPreparedActor";
const MIN_PULSE: i32 = 12;

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "projectile_attack",
    name: "Projectile Attack",
    summary: "Give an enemy a new ranged attack, next to any projectile it already has: stop and face the target, show a borrowed projectile on a bone, shoot it at the target, then leave an opening.",
    params: &[
        ParamDef { key: "trigger", title: "Trigger action", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("BasicAttack"), tried: Tried::No, choices: &[], note: "Action command whose pool the shot joins." },
        ParamDef { key: "variation", title: "Variation name", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Shot"), tried: Tried::No, choices: &[], note: "Variation suffix of the new command (<verb>:<variation>)." },
        ParamDef { key: "chance", title: "Shot chance", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(25), tried: Tried::No, choices: &[], note: "0 to 100 chance to shoot instead of the trigger action." },
        ParamDef { key: "donor_actor", title: "Shooter donor actor", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Enemy_Poe_Hyrule"), tried: Tried::No, choices: &[], note: "Actor whose ShooterParam is copied onto this enemy." },
        ParamDef { key: "donor_projectile", title: "Donor projectile actor", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("PoeHyrule_Bullet_FireBall"), tried: Tried::No, choices: &[], note: "Projectile actor cloned for this enemy. Its own flight and range are kept." },
        ParamDef { key: "projectile_name", title: "Projectile name override", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Leave empty to derive a unique projectile name from the enemy id." },
        ParamDef { key: "slot", title: "Shooter slot name", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("FireBall"), tried: Tried::No, choices: &[], note: "Name whose hash is the KeyHash of the donor's first shooter setting." },
        ParamDef { key: "bone", title: "Muzzle bone", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Head"), tried: Tried::No, choices: &[], note: "Bone of this enemy that holds the projectile until the shot." },
        ParamDef { key: "muzzle_y", title: "Muzzle height offset", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(0.0), tried: Tried::No, choices: &[], note: "-5 to 5 metres up from Muzzle bone, so a low enemy's shot clears the ground and its own body. The aim is corrected for it." },
        ParamDef { key: "muzzle_z", title: "Muzzle forward offset", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(0.0), tried: Tried::No, choices: &[], note: "-5 to 5 metres forward from Muzzle bone." },
        ParamDef { key: "lead_step",title: "Lead action", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Optional action command of this enemy played in full before the charge (for example BackFlip, to gain distance). Leave empty to charge at once." },
        ParamDef { key: "charge", title: "Charge length", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(36), tried: Tried::No, choices: &[], note: "12 to 120 frames of standing still with the projectile in view." },
        ParamDef { key: "charge_as", title: "Charge AS command", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Wait"), tried: Tried::No, choices: &[], note: "ASCommand played during the charge." },
        ParamDef { key: "charge_pulses", title: "Charge repeats", unit: Unit::None, ty: Type::S32, default: ParamDefault::S32(1), tried: Tried::No, choices: &[], note: "1 to 8 times Charge AS command starts over within Charge length, at least 12 frames each. Leave 1 with Hop action." },
        ParamDef { key: "charge_fx", title: "Charge effect key", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Optional effect key of this enemy's own effect user, started with the charge and faded out after the shot or when the attack is interrupted." },
        ParamDef { key: "charge_fx_asset", title: "Charge effect asset", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Optional effect that Projectile effect user plays (for example Enm_Twinrova_IceBullet_Wait_01). It is added to this enemy under Charge effect key, which must be new, and shown where the projectile is held. Leave empty to use a key the enemy already has." },
        ParamDef { key: "face_frames",title: "Turn length", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(0), tried: Tried::No, choices: &[], note: "0 to 120. The enemy stops turning after this many frames of the charge. 0, or the charge length or more, turns for the whole charge." },
        ParamDef { key: "face_bone", title: "Turning bone", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Leave empty to turn the whole enemy. For a rooted enemy that never turns its body (Deku Baba), name the bone to aim at the target with ExecutePhysicsBoneMatrixControl (for example Body_Root). The bone then holds its heading until the opening ends." },
        ParamDef { key: "speed", title: "Shot speed", unit: Unit::MS, ty: Type::F32, default: ParamDefault::F32(10.0), tried: Tried::No, choices: &[], note: "1 to 40 metres a second towards the target." },
        ParamDef { key: "follow", title: "Follow-through", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(0), tried: Tried::No, choices: &[], note: "0 to 120 frames to keep the charge animation after the shot, before the opening. 0 goes straight to the opening." },
        ParamDef { key: "follow_pulses", title: "Follow-through repeats", unit: Unit::None, ty: Type::S32, default: ParamDefault::S32(1), tried: Tried::No, choices: &[], note: "1 to 8. Above 1, Charge AS command starts over this many times within Follow-through, at least 12 frames each. 1 keeps the charge animation running." },
        ParamDef { key: "recovery", title: "Opening", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(48), tried: Tried::No, choices: &[], note: "12 to 120 frames after the shot." },
        ParamDef { key: "recover_as", title: "Opening AS command", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Wait"), tried: Tried::No, choices: &[], note: "ASCommand played during the opening." },
        ParamDef { key: "require_bool", title: "Require blackboard bool", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Optional BlackboardParamTable bool key. The shot is never picked while it differs from Required bool value. Needs a fight graph that invokes the trigger itself." },
        ParamDef { key: "require_value", title: "Required bool value", unit: Unit::None, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::No, choices: &[], note: "Required bool value when Require blackboard bool is set." },
        ParamDef { key: "min_distance", title: "Minimum distance", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(0.0), tried: Tried::No, choices: &[], note: "0 to 50 metres, measured along the ground. The shot is never picked while the target is this close or closer. 0 shoots at any distance. Needs a fight graph that invokes the trigger itself." },
        ParamDef { key: "in_action_root", title: "Dispatch in ActionRoot", unit: Unit::None, ty: Type::Bool, default: ParamDefault::Bool(false), tried: Tried::No, choices: &[], note: "Pick the shot inside ActionRoot instead of editing LandBattle. Cannot be used with Require blackboard bool or Minimum distance." },
        ParamDef { key: "hop_step", title: "Hop action", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Optional ActionRoot command (for example BasicAttack) to run instead of the standing charge. The enemy never turns by itself, and Charge length and Charge AS command are unused." },
        ParamDef { key: "hop_tune", title: "Hop action tuning", unit: Unit::Text, ty: Type::StrList, default: ParamDefault::StrList(&[]), tried: Tried::No, choices: &[], note: "Optional list of <property>=<0 to 300> values set on the private copy of Hop action (for example CurvePlayFrame=34)." },
        ParamDef { key: "fire_at", title: "Hop fire frame", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(0), tried: Tried::No, choices: &[], note: "1 to 180 frames into Hop action before the shot. Nothing is shot if the action ends first. Leave 0 without Hop action." },
        ParamDef { key: "prepare_on_fire", title: "Prepare at fire frame", unit: Unit::None, ty: Type::Bool, default: ParamDefault::Bool(false), tried: Tried::No, choices: &[], note: "Wait until Hop fire frame before preparing the projectile so ground-slam shockwaves do not appear mid-air." },
        ParamDef { key: "element", title: "Projectile element", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: CONVERSION_ELEMENTS, note: "Leave empty to keep the donor's element. Ice also puts out a burning donor projectile." },
        ParamDef { key: "damage", title: "Projectile damage", unit: Unit::None, ty: Type::S32, default: ParamDefault::S32(0), tried: Tried::No, choices: &[], note: "0 to keep the donor's damage, or 1 to 80. 4 is one heart." },
        ParamDef { key: "elink_user", title: "Projectile effect user", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Leave empty to keep the donor's look, or name an effect user of the game (for example Twinrova_Bullet_IceBullet). Sound and flight stay the donor's." },
    ],
    heap_extra: 0x28000,
};

struct Shot<'a> {
    slot: &'a str,
    bone: &'a str,
    muzzle_y: f32,
    muzzle_z: f32,
    lead: Option<usize>,
    charge: i32,
    charge_as: &'a str,
    charge_pulses: i32,
    charge_fx: &'a str,
    face_frames: i32,
    face_bone: &'a str,
    speed: f32,
    follow: i32,
    follow_pulses: i32,
    recovery: i32,
    recover_as: &'a str,
    hop: Option<Hop>,
}

struct Hop {
    node: usize,
    fire_at: i32,
    prepare_on_fire: bool,
}

fn key(a: &mut Ainb, s: &str) -> Vec<u8> {
    a.pool.add(s).to_le_bytes().to_vec()
}

fn vec3_le(x: f32, y: f32, z: f32) -> Vec<u8> {
    [x, y, z].iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn prepare(a: &mut Ainb,seed: &str, shot: &Shot, instant: bool) -> Res<usize> {
    let slot: Vec<u8> = key(a, shot.slot);
    let bone: Vec<u8> = key(a, shot.bone);
    a.add_node(
        &Spec::node(PREPARE, seed)
            .prop(1, "IsSuccessOnPrepare", hook::flag(instant))
            .idle(0, "ShootedIndex", s32_le(-1))
            .idle(1, "IsEnabledAttention", hook::flag(false))
            .constant(1, "IsSetParentChildDependency", hook::flag(true))
            .idle(2, "PrepareScale", f32_le(-1.0))
            .constant(3, "ActorName", slot)
            .constant(3, "TrackBoneName", bone)
            .constant(VEC3, "PreparePos", vec3_le(0.0, shot.muzzle_y, shot.muzzle_z))
            .idle_ptr("OverwriteParam", OVERWRITE)
            .idle_ptr("PrepareRot", MAT33)
            .spare(0, "ShootableIndex"),
    )
}

fn velocity(a: &mut Ainb, seed: &str, shot: &Shot) -> Res<usize> {
    let bone: Vec<u8> = key(a, shot.bone);
    let matrix: usize = bone_matrix(a, &format!("{seed} bone"), bone)?;
    let muzzle: usize = a.add_node(
        &Spec::query("QueryMathMtx34fToVec3fMat33f", &format!("{seed} muzzle"))
            .linked_ptr("Matrix34f", MAT34, matrix)
            .spare(VEC3, "Translation")
            .spare_ptr("Rotation", MAT33),
    )?;
    backup::feed(a, matrix, muzzle, "Mat34F")?;
    let origin: (usize, &str) = if shot.muzzle_y == 0.0 {
        (muzzle, "Translation")
    } else {
        let raised: usize = a.add_node(
            &Spec::query("QueryMathAddVector3f", &format!("{seed} raised muzzle"))
                .idle(VEC3, "InputA", vec![0; 12])
                .constant(VEC3, "InputB", vec3_le(0.0, shot.muzzle_y, 0.0))
                .out(VEC3, "Result"),
        )?;
        a.feed(raised, VEC3, "InputA", muzzle, "Translation")?;
        (raised, "Result")
    };
    let target: usize = live_target(a, &format!("{seed} target"))?;
    let dir: usize = toward(a, &format!("{seed} direction"), false, origin, (target, "LastUpdatedAttackPos"))?;
    let vel: usize = a.add_node(
        &Spec::query("QueryMathMulF32AndVector3f", &format!("{seed} velocity"))
            .constant(2, "F32", f32_le(shot.speed))
            .idle(VEC3, "Vector", vec![0; 12])
            .spare(VEC3, "Vector"),
    )?;
    a.feed(vel, VEC3, "Vector", dir, "TargetDirection")?;
    Ok(vel)
}

fn shoot(a: &mut Ainb, seed: &str, shot: &Shot) -> Res<usize> {
    let vel: usize = velocity(a, &format!("{seed} aim"), shot)?;
    let slot: Vec<u8> = key(a, shot.slot);
    let fire: usize = a.add_node(
        &Spec::node(SHOOT, seed)
            .prop(1, "ExecuteEveryFrame", hook::flag(false))
            .idle(0, "ActorIndex", s32_le(-1))
            .idle(0, "AddDamage", s32_le(0))
            .idle(0, "AttackParamAttackType", s32_le(1))
            .idle(0, "LayerSensor", s32_le(8))
            .idle(1, "IsAddBaseAttack", hook::flag(false))
            .constant(1, "IsSetLayerSensorFromAffiliation", hook::flag(true))
            .idle(2, "DamageRate", f32_le(1.0))
            .constant(3, "ActorName", slot)
            .idle(VEC3, "InitAngularVel", vec![0; 12])
            .idle(VEC3, "InitVel", vec![0; 12])
            .idle_ptr("ActorNameHash", U32_PTR)
            .idle_ptr("OverwriteParam", OVERWRITE),
    )?;
    a.feed(fire, VEC3, "InitVel", vel, "Vector")?;
    Ok(fire)
}

fn sleep_unfired(a: &mut Ainb, seed: &str) -> Res<usize> {
    let held: usize = a.add_node(&Spec::query(HAS_PREPARED, &format!("{seed} held")).out(1, "HasPreparedActor").spare_ptr("ActorNameHash", U32_PTR))?;
    let sleep: usize = a.add_node(&Spec::node(SLEEP_PREPARED, &format!("{seed} sleep")).prop(1, "ExecuteEveryFrame", hook::flag(false)))?;
    let none: usize = a.add_node(&Spec::node(IDLE, &format!("{seed} none")))?;
    a.add_node(&hook::switch(seed, held, sleep, none))
}

fn face_during(a: &mut Ainb, seed: &str, shot: &Shot) -> Res<usize> {
    let face: usize = face_target(a, seed)?;
    if shot.face_frames <= 0 || shot.face_frames >= shot.charge {
        return Ok(face);
    }
    let t: usize = a.add_node(&counter(&format!("{seed} turn timer"), shot.face_frames as f32))?;
    let turn: usize = a.add_node(&timed(&format!("{seed} turn window"), &[t, face]))?;
    let still: usize = a.add_node(&Spec::node(IDLE, &format!("{seed} turn done")))?;
    a.add_node(&run_of(&format!("{seed} turn then hold"), &[turn, still], false))
}

fn aim_then_hold(a: &mut Ainb, seed: &str, shot: &Shot) -> Res<usize> {
    let frames: i32 = if (1..shot.charge).contains(&shot.face_frames) { shot.face_frames } else { shot.charge };
    let t: usize = a.add_node(&counter(&format!("{seed} timer"), frames as f32))?;
    let aim: usize = aim_bone(a, &format!("{seed} aim"), shot.face_bone)?;
    let turn: usize = a.add_node(&timed(&format!("{seed} window"), &[t, aim]))?;
    let keep: usize = hold_bone(a, &format!("{seed} keep"), shot.face_bone)?;
    let run_seed: String = format!("{seed} aim then hold");
    let mut run: Spec = run_of(&run_seed, &[turn, keep], false);
    for x in run.props.iter_mut().filter(|x| x.1 == "IsUpdateNextInFrame") {
        x.2 = hook::flag(true);
    }
    a.add_node(&run)
}

fn pulses(a: &mut Ainb, seed: &str, total_frames: i32, count: i32, as_cmd: &str) -> Res<usize> {
    let mut steps: Vec<usize> = Vec::new();
    for i in 0..count {
        let frames: i32 = total_frames * (i + 1) / count - total_frames * i / count;
        steps.push(pose(a, &format!("{seed} {i}"), frames, as_cmd)?);
    }
    a.add_node(&run_of(seed, &steps, false))
}

fn play_or_pulse(a: &mut Ainb, seed: &str, total_frames: i32, count: i32, as_cmd: &str, keep: bool) -> Res<usize> {
    if count > 1 {
        return pulses(a, &format!("{seed} pulses"), total_frames, count, as_cmd);
    }
    let cmd: u32 = a.pool.add(as_cmd);
    let empty: u32 = a.pool.add("");
    a.add_node(&build_play(&format!("{seed} anim"), cmd, empty, keep))
}

fn follow_through(a: &mut Ainb, seed: &str, shot: &Shot) -> Res<usize> {
    let t: usize = a.add_node(&counter(&format!("{seed} timer"), shot.follow as f32))?;
    let keep: bool = shot.charge_pulses == 1;
    let play: usize = play_or_pulse(a, seed, shot.follow, shot.follow_pulses, shot.charge_as, keep)?;
    let mut parts: Vec<usize> = vec![t, play];
    if !shot.charge_fx.is_empty() {
        parts.push(fx::fade(a, &format!("{seed} glow end"), shot.charge_fx)?);
    }
    a.add_node(&timed(seed, &parts))
}

fn standing_shot(a: &mut Ainb, seed: &str, shot: &Shot) -> Res<Vec<usize>> {
    let timer: usize = a.add_node(&counter(&format!("{seed} charge timer"), shot.charge as f32))?;
    let play: usize = play_or_pulse(a, &format!("{seed} charge"), shot.charge, shot.charge_pulses, shot.charge_as, false)?;
    let mut parts: Vec<usize> = vec![timer, play];
    if shot.face_bone.is_empty() {
        parts.push(face_during(a, &format!("{seed} charge"), shot)?);
    }
    parts.push(prepare(a, &format!("{seed} prepare"), shot, false)?);
    if !shot.charge_fx.is_empty() {
        parts.push(fx::cue(a, &format!("{seed} charge glow"), shot.charge_fx)?);
    }
    let charge: usize = a.add_node(&timed(&format!("{seed} charge"), &parts))?;
    let fire: usize = shoot(a, &format!("{seed} shoot"), shot)?;
    let mut steps: Vec<usize> = shot.lead.into_iter().chain([charge, fire]).collect();
    if shot.follow > 0 {
        steps.push(follow_through(a, &format!("{seed} follow"), shot)?);
    }
    Ok(steps)
}

fn hop_shot(a: &mut Ainb, seed: &str, shot: &Shot, hop: &Hop) -> Res<usize> {
    let timer: usize = a.add_node(&counter(&format!("{seed} fire timer"), hop.fire_at as f32))?;
    let fire: usize = shoot(a, &format!("{seed} shoot"), shot)?;
    let rest: usize = a.add_node(&Spec::node(IDLE, &format!("{seed} fire done")))?;
    let branch: usize = if hop.prepare_on_fire {
        let prep: usize = prepare(a, &format!("{seed} prepare"), shot, true)?;
        a.add_node(&run_of(&format!("{seed} fire branch"), &[timer, prep, fire, rest], false))?
    } else {
        let hold: usize = prepare(a, &format!("{seed} prepare"), shot, false)?;
        let wait: usize = a.add_node(&timed(&format!("{seed} fire wait"), &[timer, hold]))?;
        a.add_node(&run_of(&format!("{seed} fire branch"), &[wait, fire, rest], false))?
    };
    a.add_node(&timed(&format!("{seed} hop"), &[hop.node, branch]))
}

fn build(a: &mut Ainb, seed: &str, shot: &Shot) -> Res<usize> {
    let reset_file: String = format!("{RESET_SPEED}.ainb");
    if !files(a).contains(&reset_file.as_str()) {
        add_modc(a, &reset_file)?;
    }
    let reset_seed: String = format!("{seed} stop");
    let mut stop: Spec = Spec::node(RESET_SPEED, &reset_seed);
    stop.role = MODULE_CALL;
    let enter: usize = a.add_node(&stop)?;
    let mut steps: Vec<usize> = match shot.hop.as_ref() {
        Some(hop) => shot.lead.into_iter().chain([hop_shot(a, seed, shot, hop)?]).collect(),
        None => standing_shot(a, seed, shot)?,
    };
    let mut open: usize = pose(a, &format!("{seed} opening"), shot.recovery, shot.recover_as)?;
    let mut leave: usize = sleep_unfired(a, &format!("{seed} leave"))?;
    if !shot.charge_fx.is_empty() {
        if shot.follow <= 0 {
            let after: usize = fx::fade(a, &format!("{seed} glow end"), shot.charge_fx)?;
            open = a.add_node(&timed(&format!("{seed} opening and glow end"), &[open, after]))?;
        }
        let cut: usize = fx::fade(a, &format!("{seed} glow cut"), shot.charge_fx)?;
        leave = a.add_node(&hook::both(&format!("{seed} leave and glow cut"), leave, cut))?;
    }
    steps.push(open);
    let mut update: usize = hook::sequence(a, &format!("{seed} steps"), &steps)?;
    if !shot.face_bone.is_empty() {
        let heading: usize = aim_then_hold(a, &format!("{seed} heading"), shot)?;
        update = a.add_node(&timed(&format!("{seed} aimed steps"), &[update, heading]))?;
    }
    a.add_node(
        &Spec::composite(STATE, seed)
            .prop(0, "ChildStateSyncPolicy", s32_le(0))
            .kid(enter, "Enter")
            .kid(update, "Update")
            .kid(leave, "Leave"),
    )
}

fn effect_user(es: &[Entry], base: &str) -> Result<Option<String>, Fail> {
    let Some(path) = refd_opt(es, &pk::actor_file(base), "Components/ELinkRef") else {
        return Ok(None);
    };
    let file: By = By::parse(&find_entry(es, &path)?.data)?;
    Ok(file.root.get("UserName").and_then(Nd::as_str).map(str::to_string))
}

pub(super) fn apply(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let refuse = |why: String| Refusal::new(Kind::BadValue, format!("{}: {why}", n.enemy)).at_change(at).at_card(CARD.id);
    let trigger: String = param_str(&CARD, values, "trigger", at)?;
    let variation: String = param_str(&CARD, values, "variation", at)?;
    let chance: i32 = param_s32(&CARD, values, "chance", at)?;
    let donor_actor: String = param_str(&CARD, values, "donor_actor", at)?;
    let donor_projectile: String = param_str(&CARD, values, "donor_projectile", at)?;
    let raw_name: String = param_str(&CARD, values, "projectile_name", at)?;
    let slot: String = param_str(&CARD, values, "slot", at)?;
    let bone: String = param_str(&CARD, values, "bone", at)?;
    let muzzle_y: f32 = param_f32(&CARD, values, "muzzle_y", at)?;
    let muzzle_z: f32 = param_f32(&CARD, values, "muzzle_z", at)?;
    let lead_step: String = param_str(&CARD, values, "lead_step", at)?;
    let charge: i32 = param_s32(&CARD, values, "charge", at)?;
    let charge_as: String = param_str(&CARD, values, "charge_as", at)?;
    let charge_pulses: i32 = param_s32(&CARD, values, "charge_pulses", at)?;
    let charge_fx: String = param_str(&CARD, values, "charge_fx", at)?;
    let charge_fx_asset: String = param_str(&CARD, values, "charge_fx_asset", at)?;
    let face_frames: i32 = param_s32(&CARD, values, "face_frames", at)?;
    let face_bone: String = param_str(&CARD, values, "face_bone", at)?;
    let speed: f32 = param_f32(&CARD, values, "speed", at)?;
    let follow: i32 = param_s32(&CARD, values, "follow", at)?;
    let follow_pulses: i32 = param_s32(&CARD, values, "follow_pulses", at)?;
    let recovery: i32 = param_s32(&CARD, values, "recovery", at)?;
    let recover_as: String = param_str(&CARD, values, "recover_as", at)?;
    let require_bool: String = param_str(&CARD, values, "require_bool", at)?;
    let require_value: bool = param_bool(&CARD, values, "require_value", at)?;
    let min_distance: f32 = param_f32(&CARD, values, "min_distance", at)?;
    let element: String = param_str(&CARD, values, "element", at)?;
    let damage: i32 = param_s32(&CARD, values, "damage", at)?;
    let elink_user: String = param_str(&CARD, values, "elink_user", at)?;
    if !(12..=120).contains(&charge) || !(12..=120).contains(&recovery) || !(0..=100).contains(&chance) || !(1.0..=40.0).contains(&speed) {
        return Err(refuse("Use 12 to 120 frames for charge and recovery, 0 to 100 for chance and 1 to 40 for speed".into()).into());
    }
    if !(-5.0..=5.0).contains(&muzzle_y) || !(-5.0..=5.0).contains(&muzzle_z) {
        return Err(refuse("Use -5 to 5 metres for muzzle_y and muzzle_z".into()).into());
    }
    if !(0..=120).contains(&follow) ||!(0..=120).contains(&face_frames) {
        return Err(refuse("Use 0 to 120 frames for follow and face_frames".into()).into());
    }
    let in_action_root: bool = param_bool(&CARD, values, "in_action_root", at)?;
    let hop_step: String = param_str(&CARD, values, "hop_step", at)?;
    let hop_tune: Vec<String> = param_str_list(&CARD, values, "hop_tune", at)?;
    let fire_at: i32 = param_s32(&CARD, values, "fire_at", at)?;
    let prepare_on_fire: bool = param_bool(&CARD, values, "prepare_on_fire", at)?;
    if in_action_root && !require_bool.is_empty() {
        return Err(refuse("in_action_root cannot be combined with require_bool".into()).into());
    }
    if !(0.0..=50.0).contains(&min_distance) {
        return Err(refuse("Use 0 to 50 metres for min_distance".into()).into());
    }
    if in_action_root && min_distance > 0.0 {
        return Err(refuse("in_action_root cannot be combined with min_distance".into()).into());
    }
    if !(1..=8).contains(&charge_pulses) || !(1..=8).contains(&follow_pulses) {
        return Err(refuse("Use 1 to 8 for charge_pulses and follow_pulses".into()).into());
    }
    if !hop_step.is_empty() && (charge_pulses > 1 || follow_pulses > 1) {
        return Err(refuse("hop_step cannot be combined with charge_pulses or follow_pulses".into()).into());
    }
    if charge_pulses > 1 && charge / charge_pulses < MIN_PULSE {
        return Err(refuse(format!("charge_pulses needs at least {MIN_PULSE} charge frames for each pulse")).into());
    }
    if follow_pulses > 1 && follow / follow_pulses < MIN_PULSE {
        return Err(refuse(format!("follow_pulses needs at least {MIN_PULSE} follow frames for each pulse")).into());
    }
    if hop_step.is_empty() {
        if fire_at != 0 || !hop_tune.is_empty() || prepare_on_fire {
            return Err(refuse("fire_at, hop_tune and prepare_on_fire need a hop_step".into()).into());
        }
    } else {
        if !(1..=180).contains(&fire_at) {
            return Err(refuse("Use 1 to 180 frames for fire_at with hop_step".into()).into());
        }
        if follow > 0 || face_frames > 0 {
            return Err(refuse("hop_step cannot be combined with follow or face_frames".into()).into());
        }
        if !charge_fx.is_empty() {
            return Err(refuse("hop_step cannot be combined with charge_fx".into()).into());
        }
        if !face_bone.is_empty() {
            return Err(refuse("hop_step cannot be combined with face_bone".into()).into());
        }
    }
    let mut tune: Vec<(&str, f32)> = Vec::new();
    for s in &hop_tune {
        tune.push(parse_tune(s).ok_or_else(|| refuse(format!("Invalid hop_tune entry {s:?}: use <property>=<0 to 300>")))?);
    }
    for (name, v) in [("slot", &slot), ("bone", &bone), ("charge_as", &charge_as), ("recover_as", &recover_as)] {
        if v.is_empty() || v.len() > 64 || !v.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(refuse(format!("Invalid {name} {v:?}")).into());
        }
    }
    if face_bone.len() > 64 || !face_bone.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(refuse(format!("Invalid face_bone {face_bone:?}")).into());
    }
    let verb: &str = trigger.split_once(':').map_or(trigger.as_str(), |(v, _)| v);
    let command: String = format!("{verb}:{variation}");
    if variation.is_empty() || variation.contains(':') || !valid_command_name(&command) {
        return Err(refuse(format!("Invalid variation name {variation:?}")).into());
    }
    if !require_bool.is_empty() && find_bb_bool_table(es, st, &require_bool).is_none() {
        return Err(refuse(format!("no BlackboardParamTable bool {require_bool}")).into());
    }
    if !charge_fx_asset.is_empty() && (charge_fx.is_empty() || elink_user.is_empty()) {
        return Err(refuse("charge_fx_asset needs charge_fx and elink_user".into()).into());
    }
    if !charge_fx.is_empty() {
        let user: String = effect_user(es, &n.base)?.ok_or_else(|| refuse("the enemy has no effect user for charge_fx".into()))?;
        let link: Link = Link::parse(&rf.read_zs(elink::FILE)?)?;
        let known: bool = link.user(&user).and_then(|u| link.find_key(u, &charge_fx)).is_some() || st.borrowed_fx.iter().any(|x| x.key == charge_fx);
        if charge_fx_asset.is_empty() {
            if !known {
                return Err(refuse(format!("the enemy's effect user has no key {charge_fx:?}")).into());
            }
        } else {
            if known || !charge_fx.bytes().all(|b| b.is_ascii_graphic()) {
                return Err(refuse(format!("charge_fx_asset needs a new charge_fx key, not {charge_fx:?}")).into());
            }
            if fx::donor_param(&link, &elink_user, &charge_fx_asset).is_none() {
                return Err(refuse(format!("{elink_user} plays no effect named {charge_fx_asset:?}")).into());
            }
            st.borrowed_fx.push(fx::BorrowedFx { user, donor: elink_user.clone(), effect: charge_fx_asset, key: charge_fx.clone(), bone: bone.clone(), up: muzzle_y, ahead: muzzle_z });
        }
    }
    let projectile: String = derived_projectile_name(&donor_projectile, &n.enemy, &raw_name);
    let convert: Conversion = Conversion { element: &element, damage, elink_user: &elink_user, spare_enemies: false };
    let donor_slot: Option<u32> = attach_shooter_pack(&CARD, es, rf, n, st, at, &donor_actor, &donor_projectile, &projectile, 1.0, 1.0, 1.0, 1, &convert, true)?;
    if donor_slot != Some(murmur3_32(slot.as_bytes(), 0)) {
        return Err(refuse(format!("the first shooter setting of {donor_actor} is not named {slot}")).into());
    }
    let (path, _): (String, String) = ensure_bsa_slot_ainb(es, rf, n, st, "ActionSlotMainAin", at, CARD.id)?;
    let hop_root: Option<usize> = if hop_step.is_empty() {
        None
    } else {
        let original: Ainb = original_graph(es, rf, st, &path)?;
        Some(original.cmd_root(&hop_step).ok_or_else(|| refuse(format!("no {hop_step} action")))?)
    };
    let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&path).ok_or(E::Format("Missing action root graph"))?;
    if a.cmd_root(&trigger).is_none() {
        return Err(refuse(format!("no {trigger} action")).into());
    }
    if a.cmd_root(&command).is_some() {
        return Err(refuse(format!("{command} already exists in ActionRoot")).into());
    }
    let seed: String = format!("{} shot {command}", n.enemy);
    let lead: Option<usize> = if lead_step.is_empty() {
        None
    } else {
        let step: usize = a.cmd_root(&lead_step).ok_or_else(|| refuse(format!("no {lead_step} action to lead with")))?;
        tuned_copy(a, step, &[], &format!("{seed} lead"))?
    };
    let hop: Option<Hop> = match hop_root {
        Some(el) => {
            let node: usize = tuned_copy(a, el, &tune, &format!("{seed} hop step"))?
                .ok_or_else(|| refuse(format!("{hop_step} lacks a property named in hop_tune {hop_tune:?}")))?;
            Some(Hop { node, fire_at, prepare_on_fire })
        }
        None => None,
    };
    let shot: Shot = Shot { slot: &slot, bone: &bone, muzzle_y, muzzle_z, lead, charge, charge_as: &charge_as, charge_pulses, charge_fx: &charge_fx, face_frames, face_bone: &face_bone, speed, follow, follow_pulses, recovery, recover_as: &recover_as, hop };
    let state: usize = build(a, &seed, &shot)?;
    add_command(a, &command, state, &format!("{seed} cmd"))?;
    if in_action_root {
        dispatch_in_root(a, &trigger, &format!("{seed} root"), &[state], chance)?;
        return Ok(());
    }
    let specs: Vec<(String, i32, f32)> = vec![(variation.clone(), 0, 1.0)];
    let mut guards: Vec<Guard> = Vec::new();
    if !require_bool.is_empty() {
        guards.push(Guard::Bool(&require_bool, require_value));
    }
    if min_distance > 0.0 {
        guards.push(Guard::Beyond(min_distance));
    }
    if !patch_dispatch(es, rf, n, st, &trigger, &variation, &specs, chance, None, false, &guards)? {
        return Err(refuse(format!("LandBattle has no {trigger} invoke or ActionVerbContainerSelector entry")).into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::super::combat::waits_for_request;
    use super::*;
    use crate::ainb::audit;
    use crate::fight::apply::{apply as apply_recipe, Applied};
    use crate::fight::recipe::{Change, Recipe, FORMAT_V2};
    use crate::sarc;

    fn romfs() -> Option<Romfs> {
        let dir: PB = ootrr_game::test_romfs::path();
        if !dir.join("Pack").is_dir() {
            return None;
        }
        Romfs::open(&dir).ok()
    }

    fn pack_of(rf: &mut Romfs, actor: &str) -> Vec<Entry> {
        sarc::parse(&rf.read_zs(&pk::pack_of(actor)).unwrap()).unwrap()
    }

    fn recipe_v2(enemy: &str, base: &str, changes: Vec<Change>) -> Recipe {
        Recipe {
            format: FORMAT_V2,
            enemy: enemy.to_string(),
            base: base.to_string(),
            changes,
            enhanced: Vec::new(),
            multiplayer: Vec::new(),
            inherit_base_layers: true,
            layout: None,
        }
    }

    #[test]
    fn feat_projectile_attack_builds_audited_shot_with_bool_guard() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack_of(&mut rf, "Enemy_Keese_Fire");
        let ch: Change = Change::Behavior {
            id: "spit".to_string(),
            card: "projectile_attack".to_string(),
            values: vec![
                ("trigger".to_string(), J::from("BasicAttack")),
                ("variation".to_string(), J::from("Spit")),
                ("chance".to_string(), J::Int(30)),
                ("bone".to_string(), J::from("Head")),
                ("charge_as".to_string(), J::from("Wait")),
                ("recover_as".to_string(), J::from("Wait")),
                ("require_bool".to_string(), J::from("IsFireKeese")),
                ("require_value".to_string(), J::Bool(true)),
            ],
        };
        let r: Recipe = recipe_v2("Enemy_Keese_Fire", "Enemy_Keese_Fire", vec![ch]);
        let ap: Applied = apply_recipe(&es, &r, &mut rf).unwrap();
        assert!(ap.notes.is_empty(), "{:?}", ap.notes);
        assert_eq!(ap.extra_packs.len(), 1);
        assert_eq!(ap.heap_extra, CARD.heap_extra);
        let mut saw_cmd: bool = false;
        for e in &ap.entries {
            if !e.name.ends_with(".ainb") {
                continue;
            }
            let a: Ainb = Ainb::parse(&e.data).unwrap();
            let errs: Vec<String> = audit(&a);
            assert!(errs.is_empty(), "{}: {:?}", e.name, errs);
            if a.cmd_root("BasicAttack:Spit").is_some() {
                saw_cmd = true;
            }
        }
        assert!(saw_cmd, "BasicAttack:Spit missing from ActionRoot");
    }

    fn dinolfos_breath(rf: &mut Romfs, extra: &[(&str, i64)]) -> Result<Applied, Fail> {
        let extra: Vec<(&str, J)> = extra.iter().map(|(k, v)| (*k, J::Int(*v))).collect();
        dinolfos_shot(rf, &extra)
    }

    fn dinolfos_shot(rf: &mut Romfs, extra: &[(&str, J)]) -> Result<Applied, Fail> {
        let es: Vec<Entry> = pack_of(rf, "Enemy_Dinolfos");
        let mut values: Vec<(String, J)> = vec![
            ("trigger".to_string(), J::from("RushAttack")),
            ("variation".to_string(), J::from("Breath")),
            ("bone".to_string(), J::from("Chin")),
            ("charge".to_string(), J::Int(40)),
            ("charge_as".to_string(), J::from("Uproar")),
        ];
        values.extend(extra.iter().map(|(k, v)| (k.to_string(), v.clone())));
        let ch: Change = Change::Behavior { id: "breath".to_string(), card: CARD.id.to_string(), values };
        apply_recipe(&es, &recipe_v2("Enemy_Dinolfos", "Enemy_Dinolfos", vec![ch]), rf)
    }

    fn kids(a: &Ainb, i: usize) -> Vec<usize> {
        a.params[i].group(2).iter().map(|p| p.a as usize).collect()
    }

    fn breath_steps(ap: &Applied) -> (Ainb, Vec<usize>) {
        for e in ap.entries.iter().filter(|e| ap.own.contains(&e.name) && e.name.ends_with(".ainb")) {
            let a: Ainb = Ainb::parse(&e.data).unwrap();
            let errs: Vec<String> = audit(&a);
            assert!(errs.is_empty(), "{}: {errs:?}", e.name);
            if a.cmd_root("RushAttack:Breath").is_some() {
                let shots: Vec<usize> = a.find_els(SHOOT);
                assert_eq!(shots.len(), 1);
                let (seq, _): (usize, usize) = a.parent_of(shots[0]).unwrap();
                let steps: Vec<usize> = kids(&a, seq);
                return (a, steps);
            }
        }
        panic!("RushAttack:Breath missing from ActionRoot")
    }

    #[test]
    fn feat_projectile_follow_and_face_frames_bound_the_turn_and_hold_the_pose() {
        let Some(mut rf) = romfs() else { return };
        let ap: Applied = dinolfos_breath(&mut rf, &[("follow", 18), ("face_frames", 28)]).unwrap();
        let (a, steps): (Ainb, Vec<usize>) = breath_steps(&ap);
        assert_eq!(steps.len(), 4);
        assert_eq!(a.el_name(steps[1]), SHOOT);
        let charge: Vec<usize> = kids(&a, steps[0]);
        assert_eq!(charge.len(), 4);
        assert_eq!(a.prop_f32(charge[0], "BaseFrameTime"), Some(40.0));
        assert_eq!(a.prop_str(charge[1], "ASCommand"), Some("Uproar"));
        assert_eq!(a.prop_bool(charge[1], "IsIgnoreSameCommand"), Some(false));
        let turn: Vec<usize> = kids(&a, charge[2]);
        assert_eq!(turn.len(), 2);
        let window: Vec<usize> = kids(&a, turn[0]);
        assert_eq!(a.prop_f32(window[0], "BaseFrameTime"), Some(28.0));
        assert_eq!(a.el_name(window[1]), "ExecutePhysicsSetForwardDir");
        assert_eq!(a.el_name(turn[1]), IDLE, "the turn branch must stay busy or it ends the charge early");
        assert_eq!(a.el_name(charge[3]), PREPARE);
        let follow: Vec<usize> = kids(&a, steps[2]);
        assert_eq!(a.prop_f32(follow[0], "BaseFrameTime"), Some(18.0));
        assert_eq!(a.prop_str(follow[1], "ASCommand"), Some("Uproar"));
        assert_eq!(a.prop_bool(follow[1], "IsIgnoreSameCommand"), Some(true));
        assert_eq!(a.prop_str(kids(&a, steps[3])[1], "ASCommand"), Some("Wait"));
    }

    #[test]
    fn feat_projectile_follow_and_face_frames_default_to_the_plain_shot() {
        let Some(mut rf) = romfs() else { return };
        let plain: Applied = dinolfos_breath(&mut rf, &[]).unwrap();
        let (a, steps): (Ainb, Vec<usize>) = breath_steps(&plain);
        assert_eq!(steps.len(), 3);
        assert_eq!(a.el_name(kids(&a, steps[0])[2]), "ExecutePhysicsSetForwardDir");
        for face in [0, 40, 120] {
            let same: Applied = dinolfos_breath(&mut rf, &[("follow", 0), ("face_frames", face)]).unwrap();
            assert_eq!(same.entries.len(), plain.entries.len());
            for (x, y) in same.entries.iter().zip(&plain.entries) {
                assert_eq!((&x.name, &x.data), (&y.name, &y.data), "face_frames {face}");
            }
        }
        for bad in [("follow", -1), ("follow", 121), ("face_frames", -1), ("face_frames", 121)] {
            assert!(dinolfos_breath(&mut rf, &[bad]).is_err(), "{bad:?}");
        }
    }

    const RAISE: &str = "QueryMathAddVector3f";

    fn assert_same(x: &Applied, y: &Applied) {
        assert_eq!((x.entries.len(), x.heap_extra), (y.entries.len(), y.heap_extra));
        for (a, b) in x.entries.iter().zip(&y.entries) {
            assert_eq!((&a.name, &a.data), (&b.name, &b.data));
        }
    }

    fn check_muzzle(a: &Ainb, shot: usize, up: f32, ahead: f32) {
        let (seq, _): (usize, usize) = a.parent_of(shot).unwrap();
        let prep: usize = kids(a, kids(a, seq)[0]).into_iter().find(|i| a.el_name(*i) == PREPARE).unwrap();
        assert_eq!(input_of(a, prep, VEC3, "PreparePos").val, vec3_le(0.0, up, ahead));
        let vel: usize = input_of(a, shot, VEC3, "InitVel").src as usize;
        let dir: usize = input_of(a, vel, VEC3, "Vector").src as usize;
        let from: usize = input_of(a, dir, VEC3, "StartPosition").src as usize;
        let split: usize = if up == 0.0 {
            from
        } else {
            assert_eq!(a.el_name(from), RAISE);
            assert_eq!(input_of(a, from, VEC3, "InputB").val, vec3_le(0.0, up, 0.0));
            input_of(a, from, VEC3, "InputA").src as usize
        };
        assert_eq!(a.el_name(split), "QueryMathMtx34fToVec3fMat33f");
    }

    #[test]
    fn feat_projectile_muzzle_offsets_move_the_orb_and_raise_the_aim() {
        let Some(mut rf) = romfs() else { return };
        let plain: Applied = dinolfos_shot(&mut rf, &[]).unwrap();
        let zero: Applied = dinolfos_shot(&mut rf, &[("muzzle_y", J::Num(0.0)), ("muzzle_z", J::Num(0.0))]).unwrap();
        assert_same(&zero, &plain);
        for (up, ahead) in [(0.0f32, 0.0f32), (0.0, 0.5), (0.75, 0.5), (-0.25, 0.0)] {
            let ap: Applied = dinolfos_shot(&mut rf, &[("muzzle_y", J::Num(f64::from(up))), ("muzzle_z", J::Num(f64::from(ahead)))]).unwrap();
            let (a, steps): (Ainb, Vec<usize>) = breath_steps(&ap);
            check_muzzle(&a, steps[1], up, ahead);
        }
        for bad in [("muzzle_y", 5.5), ("muzzle_y", -5.5), ("muzzle_z", 5.5), ("muzzle_z", -5.5)] {
            match dinolfos_shot(&mut rf, &[(bad.0, J::Num(bad.1))]) {
                Err(Fail::Refused(e)) => assert!(e.text.contains("-5 to 5 metres"), "{}", e.text),
                _ => panic!("{bad:?} was not refused"),
            }
        }
    }

    #[test]
    fn feat_projectile_charge_effect_asset_refuses_what_it_cannot_show() {
        let Some(mut rf) = romfs() else { return };
        let ice: &str = "Twinrova_Bullet_IceBullet";
        let orb: &str = "Enm_Twinrova_IceBullet_Wait_01";
        for (key, user, asset, why) in [
            ("", ice, orb, "needs charge_fx and elink_user"),
            ("OotrrTest", "", orb, "needs charge_fx and elink_user"),
            ("OotrrTest", ice, "Enm_Twinrova_FireBullet_Wait_01", "plays no effect named"),
            (fx::KEY, ice, orb, "needs a new charge_fx key"),
            ("OotrrTest", ice, "", "has no key"),
        ] {
            match dinolfos_shot(&mut rf, &[("charge_fx", J::from(key)), ("elink_user", J::from(user)), ("charge_fx_asset", J::from(asset))]) {
                Err(Fail::Refused(e)) => assert!(e.text.contains(why), "{why}: {}", e.text),
                _ => panic!("{why} was not refused"),
            }
        }
        let own: Applied = dinolfos_shot(&mut rf, &[("charge_fx", J::from(fx::KEY))]).unwrap();
        assert!(own.borrowed_fx.is_empty(), "a key the enemy has borrows nothing");
        let (a, steps): (Ainb, Vec<usize>) = breath_steps(&own);
        assert!(kids(&a, *steps.last().unwrap()).iter().any(|i| a.el_name(*i) == fx::FADE), "without a follow-through the opening fades the glow");
    }

    #[test]
    fn feat_projectile_attack_refuses_wrong_slot_and_second_shooter() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack_of(&mut rf, "Enemy_Keese_Fire");
        let bad_slot: Change = Change::Behavior {
            id: "bad_slot".to_string(),
            card: "projectile_attack".to_string(),
            values: vec![
                ("variation".to_string(), J::from("Spit")),
                ("slot".to_string(), J::from("WrongSlot")),
            ],
        };
        assert!(apply_recipe(&es, &recipe_v2("Enemy_Keese_Fire", "Enemy_Keese_Fire", vec![bad_slot]), &mut rf).is_err());

        let first: Change = Change::Behavior {
            id: "s1".to_string(),
            card: "projectile_attack".to_string(),
            values: vec![("variation".to_string(), J::from("Spit1"))],
        };
        let second: Change = Change::Behavior {
            id: "s2".to_string(),
            card: "projectile_attack".to_string(),
            values: vec![("variation".to_string(), J::from("Spit2"))],
        };
        assert!(apply_recipe(&es, &recipe_v2("Enemy_Keese_Fire", "Enemy_Keese_Fire", vec![first, second]), &mut rf).is_err());
    }

    fn armos_card(rf: &mut Romfs, card: &str, extra: &[(&str, J)]) -> Result<Applied, Fail> {
        let es: Vec<Entry> = pack_of(rf, "Enemy_Amos");
        let mut values: Vec<(String, J)> = vec![("trigger".to_string(), J::from("BasicAttack")), ("variation".to_string(), J::from("Test"))];
        values.extend(extra.iter().map(|(k, v)| (k.to_string(), v.clone())));
        let ch: Change = Change::Behavior { id: "test".to_string(), card: card.to_string(), values };
        apply_recipe(&es, &recipe_v2("Enemy_Amos", "Enemy_Amos", vec![ch]), rf)
    }

    fn module_call(a: &Ainb, step: usize) -> usize {
        let calls: Vec<usize> = kids(a, step).into_iter().filter(|&i| a.el_name(i).ends_with(".module")).collect();
        assert_eq!(calls.len(), 1);
        calls[0]
    }

    fn move_distances(a: &Ainb) -> Vec<f32> {
        (0..a.els.len()).filter_map(|i| a.prop_f32(i, "MoveDistance")).collect()
    }

    #[test]
    fn feat_hop_shot_and_back_hop_build_audited_graphs_without_face_target() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack_of(&mut rf, "Enemy_Amos");
        let quake: Change = Change::Behavior {
            id: "quake".to_string(),
            card: CARD.id.to_string(),
            values: vec![
                ("trigger".to_string(), J::from("BasicAttack")),
                ("variation".to_string(), J::from("Quake")),
                ("chance".to_string(), J::Int(30)),
                ("bone".to_string(), J::from("Skl_Root")),
                ("hop_step".to_string(), J::from("BasicAttack")),
                ("hop_tune".to_string(), J::Arr(vec![J::from("CurvePlayFrame=34"), J::from("JumpBaseHeight=1.7")])),
                ("fire_at".to_string(), J::Int(40)),
                ("in_action_root".to_string(), J::Bool(true)),
            ],
        };
        let recoil: Change = Change::Behavior {
            id: "recoil".to_string(),
            card: "attack_chain".to_string(),
            values: vec![
                ("trigger".to_string(), J::from("BasicAttack")),
                ("variation".to_string(), J::from("Recoil")),
                ("chance".to_string(), J::Int(30)),
                ("steps".to_string(), J::Arr(vec![J::from("BasicAttack"), J::from("BasicAttack")])),
                ("back_hop".to_string(), J::Num(1.5)),
                ("in_action_root".to_string(), J::Bool(true)),
            ],
        };
        let ap: Applied = apply_recipe(&es, &recipe_v2("Enemy_Amos", "Enemy_Amos", vec![recoil, quake]), &mut rf).unwrap();
        assert!(ap.notes.is_empty(), "{:?}", ap.notes);
        let mut root: Option<Ainb> = None;
        for e in ap.entries.iter().filter(|e| e.name.ends_with(".ainb")) {
            let a: Ainb = Ainb::parse(&e.data).unwrap();
            let errs: Vec<String> = audit(&a);
            assert!(errs.is_empty(), "{}: {errs:?}", e.name);
            if a.cmd_root("BasicAttack:Quake").is_some() {
                root = Some(a);
            }
        }
        let a: Ainb = root.unwrap();
        assert!(a.find_els("ExecutePhysicsSetForwardDir").is_empty());
        let state: usize = a.cmd_root("BasicAttack:Quake").unwrap();
        let steps: Vec<usize> = kids(&a, kids(&a, state)[1]);
        assert_eq!(steps.len(), 2);
        let hop: Vec<usize> = kids(&a, steps[0]);
        let slam: usize = module_call(&a, hop[0]);
        assert_eq!(a.el_name(slam), "Amos.action.walk.module");
        assert_eq!(a.prop_f32(slam, "CurvePlayFrame"), Some(34.0));
        assert_eq!(a.prop_f32(slam, "JumpBaseHeight"), Some(1.7));
        let fire: Vec<usize> = kids(&a, hop[1]);
        assert_eq!(a.prop_f32(kids(&a, fire[0])[0], "BaseFrameTime"), Some(40.0));
        assert_eq!(a.el_name(fire[1]), SHOOT);
        assert_eq!(a.el_name(fire[2]), IDLE);
        let rec: Vec<usize> = kids(&a, a.cmd_root("BasicAttack:Recoil").unwrap());
        let clone: String = format!("{AI_DIR}{}.ainb", a.el_name(module_call(&a, rec[0])));
        assert_ne!(clone, "AI/Amos.action.walk.module.ainb");
        let reversed: &Entry = ap.entries.iter().find(|e| e.name == clone).unwrap();
        assert_eq!(move_distances(&Ainb::parse(&reversed.data).unwrap()), vec![-1.5]);
        let vanilla: &Entry = es.iter().find(|e| e.name == "AI/Amos.action.walk.module.ainb").unwrap();
        let kept: &Entry = ap.entries.iter().find(|e| e.name == "AI/Amos.action.walk.module.ainb").unwrap();
        assert_eq!(kept.data, vanilla.data);
    }

    #[test]
    fn feat_hop_shot_refuses_bad_or_mixed_values() {
        let Some(mut rf) = romfs() else { return };
        let hop: Vec<(&str, J)> = vec![
            ("bone", J::from("Skl_Root")),
            ("hop_step", J::from("BasicAttack")),
            ("fire_at", J::Int(40)),
            ("in_action_root", J::Bool(true)),
        ];
        armos_card(&mut rf, CARD.id, &hop).unwrap();
        for (key, v, why) in [
            ("fire_at", J::Int(0), "1 to 180"),
            ("fire_at", J::Int(181), "1 to 180"),
            ("follow", J::Int(10), "follow or face_frames"),
            ("face_frames", J::Int(10), "follow or face_frames"),
            ("require_bool", J::from("Any"), "require_bool"),
            ("hop_step", J::from("Missing"), "no Missing action"),
            ("hop_step", J::from(""), "need a hop_step"),
            ("hop_tune", J::Arr(vec![J::from("CurvePlayFrame")]), "Invalid hop_tune"),
            ("hop_tune", J::Arr(vec![J::from("Missing=3")]), "lacks a property"),
        ] {
            let mut values: Vec<(&str, J)> = hop.clone();
            values.push((key, v));
            match armos_card(&mut rf, CARD.id, &values) {
                Err(Fail::Refused(e)) => assert!(e.text.contains(why), "{key}: {}", e.text),
                Err(_) => panic!("{key} failed without a refusal"),
                Ok(_) => panic!("{key} was accepted"),
            }
        }
    }

    #[test]
    fn feat_back_hop_defaults_to_the_plain_chain_and_refuses_steps_without_a_hop() {
        let Some(mut rf) = romfs() else { return };
        let chain = |step: &str| -> (&'static str, J) { ("steps", J::Arr(vec![J::from(step), J::from("BasicAttack")])) };
        let plain: Applied = armos_card(&mut rf, "attack_chain", &[chain("BasicAttack"), ("in_action_root", J::Bool(true))]).unwrap();
        let zero: Applied = armos_card(&mut rf, "attack_chain", &[chain("BasicAttack"), ("in_action_root", J::Bool(true)), ("back_hop", J::Num(0.0))]).unwrap();
        assert_eq!((plain.entries.len(), plain.heap_extra), (zero.entries.len(), zero.heap_extra));
        for (x, y) in plain.entries.iter().zip(&zero.entries) {
            assert_eq!((&x.name, &x.data), (&y.name, &y.data));
        }
        let back: Applied = armos_card(&mut rf, "attack_chain", &[chain("BasicAttack"), ("in_action_root", J::Bool(true)), ("back_hop", J::Num(1.5))]).unwrap();
        assert!(back.heap_extra > plain.heap_extra);
        assert_eq!(back.entries.len(), plain.entries.len() + 1);
        match armos_card(&mut rf, "attack_chain", &[chain("Wait"), ("in_action_root", J::Bool(true)), ("back_hop", J::Num(1.5))]) {
            Err(Fail::Refused(e)) => assert!(e.text.contains("MoveDistance"), "{}", e.text),
            Err(_) => panic!("a step without a hop failed without a refusal"),
            Ok(_) => panic!("a step without a hop was accepted"),
        }
    }

    const CONTROL: &str = "ExecutePhysicsBoneMatrixControl";

    fn text(a: &Ainb, v: &[u8]) -> String {
        a.pool.get(u32::from_le_bytes([v[0], v[1], v[2], v[3]])).unwrap().to_string()
    }

    fn wiring(a: &Ainb, root: usize) -> BS<String> {
        let mut todo: Vec<usize> = vec![root];
        let mut out: BS<String> = BS::new();
        while let Some(i) = todo.pop() {
            let me: &str = a.el_name(i);
            for p in &a.slots(i)[0] {
                let v: String = if p.k == 3 { text(a, &p.val) } else { format!("{:?}", p.val) };
                out.insert(format!("{me} prop {} = {v}", p.name));
            }
            for k in 0..6 {
                for g in a.input_ids(i, k) {
                    let x: crate::ainb::Input = a.input(k, g).unwrap();
                    let name: &str = a.pool.get(x.name).unwrap();
                    let Ok(from) = usize::try_from(x.src) else {
                        let v: String = if k == 3 { text(a, &x.val) } else { format!("{:?}", x.val) };
                        out.insert(format!("{me} in {name} = {v}"));
                        continue;
                    };
                    let word: u32 = a.out_word(from, k, x.plug as usize).unwrap();
                    out.insert(format!("{me} in {name} <- {}.{}", a.el_name(from), a.pool.get(word & !crate::ainb::build::LINKED).unwrap()));
                    todo.push(from);
                }
            }
        }
        out
    }

    #[test]
    fn feat_projectile_face_bone_aims_like_vanilla_dekubaba_turn() {
        let Some(mut rf) = romfs() else { return };
        let enemy: &str = "Enemy_Dekubaba";
        let es: Vec<Entry> = pack_of(&mut rf, enemy);
        let ch: Change = Change::Behavior {
            id: "spit".to_string(),
            card: CARD.id.to_string(),
            values: vec![
                ("trigger".to_string(), J::from("BasicAttack")),
                ("variation".to_string(), J::from("Spit")),
                ("chance".to_string(), J::Int(30)),
                ("donor_actor".to_string(), J::from("Enemy_Poe_Hyrule")),
                ("donor_projectile".to_string(), J::from("ScrubDeku_DekuNut")),
                ("bone".to_string(), J::from("Tongue_A_1")),
                ("charge".to_string(), J::Int(34)),
                ("charge_as".to_string(), J::from("Attack")),
                ("face_bone".to_string(), J::from("Body_Root")),
                ("recovery".to_string(), J::Int(60)),
                ("recover_as".to_string(), J::from("Miss")),
            ],
        };
        let ap: Applied = apply_recipe(&es, &recipe_v2(enemy, enemy, vec![ch]), &mut rf).unwrap();
        assert!(ap.notes.is_empty(), "{:?}", ap.notes);
        for e in ap.entries.iter().filter(|e| ap.own.contains(&e.name) && e.name.ends_with(".ainb")) {
            let errs: Vec<String> = audit(&Ainb::parse(&e.data).unwrap());
            assert!(errs.is_empty(), "{}: {errs:?}", e.name);
        }

        let shooter: String = format!("Component/ShooterParam/{enemy}_Ootrr.game__component__ShooterParam.bgyml");
        let by: By = By::parse(&find_entry(&ap.entries, &shooter).unwrap().data).unwrap();
        let first: &Nd = by.root.get("ShootableActorSettings").and_then(Nd::as_arr).unwrap().first().unwrap();
        assert!(!waits_for_request(first));

        let a: Ainb = Ainb::parse(&find_entry(&ap.entries, "AI/Enemy_Dekubaba_Ootrr.action.root.ainb").unwrap().data).unwrap();
        assert!(a.cmd_root("BasicAttack:Spit").is_some());
        assert!(a.find_els("ExecutePhysicsSetForwardDir").is_empty());
        let fire: usize = a.find_els(SHOOT)[0];
        let (steps, _): (usize, usize) = a.parent_of(fire).unwrap();
        let stages: Vec<usize> = kids(&a, steps);
        assert_eq!(stages.len(), 3);
        let (whole, _): (usize, usize) = a.parent_of(steps).unwrap();
        let sides: Vec<usize> = kids(&a, whole);
        assert_eq!(sides.len(), 2);
        assert_eq!(sides[0], steps);
        let heading: Vec<usize> = kids(&a, sides[1]);
        assert_eq!(heading.len(), 2);
        let window: Vec<usize> = kids(&a, heading[0]);
        assert_eq!(a.prop_f32(window[0], "BaseFrameTime"), Some(34.0));
        assert_eq!(a.el_type(window[1]), hook::SWITCH);
        let branches: Vec<usize> = kids(&a, window[1]);

        let global: Vec<Entry> = sarc::parse(&rf.read_zs(GLOBAL).unwrap()).unwrap();
        let turn: Ainb = Ainb::parse(&find_entry(&global, "AI/Dekubaba.action.turn.module.ainb").unwrap().data).unwrap();
        let vanilla: Vec<usize> = turn.find_els(CONTROL);
        assert_eq!(vanilla.len(), 2);
        let live: &str = "QueryMathSubVector3f in InputA <- QueryTargetGetTargetInfoActor.LastUpdatedPos";
        let own: &str = "QueryTargetGetTargetInfoActor";
        let aimed: BS<String> = wiring(&a, branches[0]);
        assert!(aimed.contains(live), "{aimed:?}");
        let strip = |s: BS<String>| -> BS<String> {
            s.into_iter().filter(|x| !x.starts_with("QueryMathSubVector3f in InputA") && !x.starts_with(own) && !x.starts_with("QueryBSAGetActionVerbArgs")).collect()
        };
        assert_eq!(strip(aimed), strip(wiring(&turn, vanilla[0])));
        for keep in [branches[1], heading[1]] {
            assert_eq!(a.el_name(keep), CONTROL);
            assert_eq!(wiring(&a, keep), wiring(&turn, vanilla[1]));
        }
    }

    #[test]
    fn feat_projectile_face_frames_shorten_the_bone_turn_and_bad_bones_are_refused() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack_of(&mut rf, "Enemy_Dekubaba");
        let mut spit = |bone: &str, frames: i64| -> Result<Applied, Fail> {
            let values: Vec<(String, J)> = vec![
                ("variation".to_string(), J::from("Spit")),
                ("charge_as".to_string(), J::from("Attack")),
                ("recover_as".to_string(), J::from("Miss")),
                ("face_bone".to_string(), J::from(bone)),
                ("face_frames".to_string(), J::Int(frames)),
            ];
            let ch: Change = Change::Behavior { id: "spit".to_string(), card: CARD.id.to_string(), values };
            apply_recipe(&es, &recipe_v2("Enemy_Dekubaba", "Enemy_Dekubaba", vec![ch]), &mut rf)
        };
        let ap: Applied = spit("Body_Root", 20).unwrap();
        let a: Ainb = Ainb::parse(&find_entry(&ap.entries, "AI/Enemy_Dekubaba_Ootrr.action.root.ainb").unwrap().data).unwrap();
        assert_eq!(a.find_els(CONTROL).len(), 3);
        let times: Vec<f32> = (0..a.els.len()).filter_map(|i| a.prop_f32(i, "BaseFrameTime")).collect();
        assert_eq!(times.iter().filter(|&&t| t == 20.0).count(), 1, "{times:?}");
        let plain: Applied = spit("", 0).unwrap();
        let b: Ainb = Ainb::parse(&find_entry(&plain.entries, "AI/Enemy_Dekubaba_Ootrr.action.root.ainb").unwrap().data).unwrap();
        assert!(b.find_els(CONTROL).is_empty());
        assert_eq!(b.find_els("ExecutePhysicsSetForwardDir").len(), 1);
        assert!(spit("Body Root", 0).is_err());
    }

    #[test]
    fn feat_projectile_attack_refuses_donors_that_only_create_on_request() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack_of(&mut rf, "Enemy_Keese_Fire");
        for donor in ["Enemy_Scrub_Deku", "Enemy_Scrub_Mad"] {
            let ch: Change = Change::Behavior {
                id: "dead".to_string(),
                card: CARD.id.to_string(),
                values: vec![
                    ("variation".to_string(), J::from("Spit")),
                    ("donor_actor".to_string(), J::from(donor)),
                    ("donor_projectile".to_string(), J::from("ScrubDeku_DekuNut")),
                ],
            };
            let Err(e) = apply_recipe(&es, &recipe_v2("Enemy_Keese_Fire", "Enemy_Keese_Fire", vec![ch]), &mut rf) else {
                panic!("{donor} was accepted");
            };
            let why: String = format!("{e:?}");
            assert!(why.contains(donor) && why.contains("on request"), "{why}");
        }
    }

    #[test]
    fn feat_flight_retreat_and_orbit_chain_steps_audit_clean() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack_of(&mut rf, "Enemy_Keese");
        let double: Change = Change::Behavior {
            id: "dbl".to_string(),
            card: "attack_chain".to_string(),
            values: vec![
                ("trigger".to_string(), J::from("BasicAttack")),
                ("variation".to_string(), J::from("Double")),
                ("chance".to_string(), J::Int(30)),
                ("steps".to_string(), J::Arr(vec![J::from("BasicAttack"), J::from("Walk:AfterAttack"), J::from("BasicAttack")])),
                ("retreat_step".to_string(), J::from("Walk:AfterAttack")),
                ("retreat_speed".to_string(), J::Num(6.0)),
                ("retreat_distance".to_string(), J::Num(7.0)),
                ("retreat_frames".to_string(), J::Int(60)),
                ("gap".to_string(), J::Int(0)),
                ("recovery".to_string(), J::Int(24)),
                ("recover_as".to_string(), J::from("Wait")),
            ],
        };
        let flank: Change = Change::Behavior {
            id: "flank".to_string(),
            card: "attack_chain".to_string(),
            values: vec![
                ("trigger".to_string(), J::from("BasicAttack")),
                ("variation".to_string(), J::from("Flank")),
                ("chance".to_string(), J::Int(25)),
                ("steps".to_string(), J::Arr(vec![J::from("CircleMove:AfterAttack"), J::from("BasicAttack")])),
                ("orbit_step".to_string(), J::from("CircleMove:AfterAttack")),
                ("orbit_speed".to_string(), J::Num(7.0)),
                ("orbit_frames".to_string(), J::Int(90)),
                ("orbit_as".to_string(), J::from("Wait")),
                ("gap".to_string(), J::Int(0)),
                ("recovery".to_string(), J::Int(24)),
                ("recover_as".to_string(), J::from("Wait")),
            ],
        };
        let r: Recipe = recipe_v2("Enemy_Keese", "Enemy_Keese", vec![double, flank]);
        let ap: Applied = apply_recipe(&es, &r, &mut rf).unwrap();
        assert!(ap.notes.is_empty(), "{:?}", ap.notes);
        assert!(ap.heap_extra > 0);
        for e in &ap.entries {
            if !e.name.ends_with(".ainb") {
                continue;
            }
            let a: Ainb = Ainb::parse(&e.data).unwrap();
            let errs: Vec<String> = audit(&a);
            assert!(errs.is_empty(), "{}: {:?}", e.name, errs);
        }
    }

    #[test]
    fn feat_projectile_conversion_and_lead_step_audit_clean() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack_of(&mut rf, "Enemy_Dinolfos");
        let ch: Change = Change::Behavior {
            id: "frost".to_string(),
            card: CARD.id.to_string(),
            values: vec![
                ("trigger".to_string(), J::from("RushAttack")),
                ("variation".to_string(), J::from("Frost")),
                ("chance".to_string(), J::Int(30)),
                ("bone".to_string(), J::from("Chin")),
                ("lead_step".to_string(), J::from("BackStep")),
                ("charge_as".to_string(), J::from("Uproar")),
                ("recover_as".to_string(), J::from("Wait")),
                ("element".to_string(), J::from("ice")),
                ("damage".to_string(), J::Int(4)),
                ("elink_user".to_string(), J::from("Twinrova_Bullet_IceBullet")),
            ],
        };
        let ap: Applied = apply_recipe(&es, &recipe_v2("Enemy_Dinolfos", "Enemy_Dinolfos", vec![ch]), &mut rf).unwrap();
        assert!(ap.notes.is_empty(), "{:?}", ap.notes);
        assert_eq!(ap.extra_packs.len(), 1);
        let proj: &crate::fight::apply::ExtraPack = &ap.extra_packs[0];
        let elink_entry: &Entry = proj.entries.iter().find(|e| e.name.ends_with(".engine__component__ELinkParam.bgyml") && e.name.contains(&proj.actor)).unwrap();
        let elink_by: By = By::parse(&elink_entry.data).unwrap();
        assert_eq!(elink_by.root.get("UserName").and_then(Nd::as_str), Some("Twinrova_Bullet_IceBullet"));
        for e in &ap.entries {
            if !e.name.ends_with(".ainb") {
                continue;
            }
            let a: Ainb = Ainb::parse(&e.data).unwrap();
            let errs: Vec<String> = audit(&a);
            assert!(errs.is_empty(), "{}: {:?}", e.name, errs);
        }
    }

    #[test]
    fn feat_projectile_attack_refuses_a_slot_name_the_enemy_already_has() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack_of(&mut rf, "Enemy_Dodongo");
        for (donor, bullet, why) in [
            ("Enemy_Dodongo", "Dodongo_Bullet_Fire", "already has a shooter slot"),
            ("Enemy_Poe_Hyrule", "PoeHyrule_Bullet_FireBall", "is not named Dodongo_Bullet_Fire"),
        ] {
            let ch: Change = Change::Behavior {
                id: "spit".to_string(),
                card: CARD.id.to_string(),
                values: vec![
                    ("variation".to_string(), J::from("Spit")),
                    ("donor_actor".to_string(), J::from(donor)),
                    ("donor_projectile".to_string(), J::from(bullet)),
                    ("slot".to_string(), J::from("Dodongo_Bullet_Fire")),
                ],
            };
            match apply_recipe(&es, &recipe_v2("Enemy_Dodongo", "Enemy_Dodongo", vec![ch]), &mut rf) {
                Err(Fail::Refused(e)) => assert!(e.text.contains(why), "{donor}: {}", e.text),
                Err(_) => panic!("{donor} failed without a refusal"),
                Ok(_) => panic!("{donor} was accepted"),
            }
        }
    }

    const NEAR: &str = "QueryMathLessOrEqualF32";

    fn input_of(a: &Ainb, i: usize, k: usize, name: &str) -> crate::ainb::Input {
        a.input(k, a.find_in(i, k, name).unwrap()).unwrap()
    }

    fn variation_of(a: &Ainb, i: usize) -> String {
        text(a, &input_of(a, i, 3, "ActionVerbVariation").val)
    }

    fn distance_gates(a: &Ainb, metres: f32) -> Vec<usize> {
        let near: Vec<usize> = a.find_els(NEAR).into_iter().filter(|&i| input_of(a, i, 2, "F32Base").val == f32_le(metres)).collect();
        (0..a.els.len())
            .filter(|&i| a.el_type(i) == hook::SWITCH)
            .filter(|&i| a.find_in(i, 1, "Input").and_then(|g| a.input(1, g)).and_then(|x| usize::try_from(x.src).ok()).is_some_and(|s| near.contains(&s)))
            .collect()
    }

    fn check_pulses(a: &Ainb, run: usize, as_cmd: &str, want: &[f32]) {
        let turns: Vec<usize> = kids(a, run);
        assert_eq!(turns.len(), want.len());
        for (&turn, &frames) in turns.iter().zip(want) {
            let parts: Vec<usize> = kids(a, turn);
            assert_eq!(a.prop_f32(parts[0], "BaseFrameTime"), Some(frames));
            assert_eq!(a.prop_str(parts[1], "ASCommand"), Some(as_cmd));
            assert_eq!(a.prop_bool(parts[1], "IsIgnoreSameCommand"), Some(false), "each turn must restart the clip");
        }
    }

    #[test]
    fn feat_tektite_spits_only_from_afar_and_jiggles_two_turns_before_and_after() {
        let Some(mut rf) = romfs() else { return };
        for (enemy, raw, variation) in [
            ("Enemy_Tektite_Red", include_str!("../../../../../../data/behaviors/Enemy_Tektite_Red.json"), "FireSpit"),
            ("Enemy_Tektite_Blue", include_str!("../../../../../../data/behaviors/Enemy_Tektite_Blue.json"), "FrostSpit"),
        ] {
            let r: Recipe = crate::fight::recipe::parse(raw).unwrap().resolve_layers(None, true, false, &[]).unwrap();
            let es: Vec<Entry> = pack_of(&mut rf, enemy);
            let ap: Applied = apply_recipe(&es, &r, &mut rf).unwrap();
            let command: String = format!("Run:{variation}");
            let (mut gated, mut shots): (BS<usize>, usize) = (BS::new(), 0);
            for e in ap.entries.iter().filter(|e| ap.own.contains(&e.name) && e.name.ends_with(".ainb")) {
                let a: Ainb = Ainb::parse(&e.data).unwrap();
                let errs: Vec<String> = audit(&a);
                assert!(errs.is_empty(), "{enemy} {}: {errs:?}", e.name);
                for gate in distance_gates(&a, 6.0) {
                    assert_eq!(a.prop_bool(gate, "IsNoSelectWhenChildBusy"), Some(true), "{enemy}");
                    let near: usize = input_of(&a, gate, 1, "Input").src as usize;
                    let gap: usize = input_of(&a, near, 2, "F32").src as usize;
                    assert_eq!(a.el_name(gap), "QueryMathCalcDirAndDistToTarget");
                    assert_eq!(a.prop_bool(gap, "CalcOnXZPlane"), Some(true));
                    let sides: Vec<usize> = kids(&a, gate);
                    let picks: Vec<usize> = kids(&a, sides[1]);
                    assert_eq!(picks[1], sides[0], "{enemy}: both misses must run the vanilla trigger");
                    assert_ne!(variation_of(&a, sides[0]), variation, "{enemy}");
                    assert_eq!(variation_of(&a, picks[0]), variation, "{enemy}");
                    assert_eq!(a.parents_of(picks[0]).len(), 1, "{enemy}: a shot bypasses the gate");
                    assert_eq!(a.parents_of(sides[0]).len(), 2, "{enemy}: a trigger bypasses the gate");
                    gated.insert(sides[0]);
                }
                let Some(state) = a.cmd_root(&command) else { continue };
                shots += 1;
                let steps: Vec<usize> = kids(&a, kids(&a, state)[1]);
                assert_eq!(steps.len(), 4);
                let charge: Vec<usize> = kids(&a, steps[0]);
                assert_eq!(a.prop_f32(charge[0], "BaseFrameTime"), Some(100.0));
                check_pulses(&a, charge[1], "Finding", &[50.0, 50.0]);
                assert!(charge.iter().any(|&i| a.el_name(i) == PREPARE));
                assert_eq!(a.el_name(steps[1]), SHOOT);
                check_muzzle(&a, steps[1], 0.85, 0.8);
                let follow: Vec<usize> = kids(&a, steps[2]);
                let key: &str = if enemy == "Enemy_Tektite_Red" { "OotrrChargeFire" } else { "OotrrChargeIce" };
                let lit: Vec<usize> = a.find_els(fx::EMIT).into_iter().filter(|i| a.in_str(*i, "XLinkKeyName") == Some(key)).collect();
                let fades: Vec<usize> = a.find_els(fx::FADE).into_iter().filter(|i| a.in_str(*i, "KeyName") == Some(key)).collect();
                assert_eq!((lit.len(), fades.len()), (1, 2), "{enemy}");
                assert!(charge.contains(&lit[0]), "{enemy}: the glow starts with the charge");
                assert!(fades.iter().any(|i| follow.contains(i)), "{enemy}: the glow ends with the shot");
                let leave: Vec<usize> = kids(&a, kids(&a, state)[2]);
                assert!(fades.iter().any(|i| leave.contains(i)), "{enemy}: an interrupt ends the glow");
                assert_eq!(a.prop_f32(follow[0], "BaseFrameTime"), Some(50.0));
                assert_eq!(a.prop_str(follow[1], "ASCommand"), Some("Finding"));
                assert_eq!(a.prop_bool(follow[1], "IsIgnoreSameCommand"), Some(false));
                assert_eq!(a.prop_f32(kids(&a, steps[3])[0], "BaseFrameTime"), Some(24.0));
            }
            assert_eq!((gated.len(), shots), (3, 1), "{enemy}");
        }
    }

    #[test]
    fn feat_tektite_charge_glow_is_added_to_its_own_effect_user_and_kept_loaded() {
        use crate::custom_enemies::tektites;
        use crate::difficulty::elink::Param;
        use crate::fight::recipe::Layers;
        use crate::rsizetable::Rst;
        use crate::staging::Out;
        let Some(mut rf) = romfs() else { return };
        let rst: Rst = crate::rsizetable::load(&mut rf).unwrap();
        let red: Recipe = crate::fight::recipe::parse(include_str!("../../../../../../data/behaviors/Enemy_Tektite_Red.json")).unwrap().resolve_layers(None, true, false, &[]).unwrap();
        let blue: Recipe = crate::fight::recipe::parse(include_str!("../../../../../../data/behaviors/Enemy_Tektite_Blue.json")).unwrap().resolve_layers(None, true, false, &[]).unwrap();
        let made: pk::Made = crate::fight::apply::stage_many(&mut rf, &|_| None, &rst, &[&red, &blue]).unwrap().0;
        let staged = |m: &pk::Made, p: &str| -> Vec<u8> {
            let found: Vec<&Out> = m.outs.iter().filter(|o| o.path == p).collect();
            assert_eq!(found.len(), 1, "{p}");
            found[0].z.clone()
        };
        let (link_z, info_z): (Vec<u8>, Vec<u8>) = (staged(&made, elink::FILE), staged(&made, fx::EFFECT_INFO));
        let was: Link = Link::parse(&rf.read_zs(elink::FILE).unwrap()).unwrap();
        let link_raw: Vec<u8> = rf.zs.decompress(&link_z).unwrap();
        let now: Link = Link::parse(&link_raw).unwrap();
        let mut touched: Vec<usize> = Vec::new();
        for (user, donor, key, effect) in [
            ("Enemy_Tektite_Red", "Twinrova_Bullet_FireBullet", "OotrrChargeFire", "Enm_Twinrova_FireBullet_Wait_01"),
            ("Enemy_Tektite_Blue", "Twinrova_Bullet_IceBullet", "OotrrChargeIce", "Enm_Twinrova_IceBullet_Wait_01"),
        ] {
            let u: usize = now.user(user).unwrap();
            assert_eq!(now.users[u].calls.len(), was.users[u].calls.len() + 1, "{user}");
            let p: &Param = now.param_at(now.users[u].calls[now.find_key(u, key).unwrap()].param_pos()).unwrap();
            let text = |bit: u32| -> Option<&str> { p.get(bit).and_then(|v| now.text(v)) };
            let number = |bit: u32| -> Option<f32> { p.get(bit).and_then(|v| now.direct(v as usize)).map(f32::from_bits) };
            assert_eq!((text(fx::ASSET_NAME), text(fx::RUNTIME_NAME), text(fx::BONE)), (Some(key), Some(effect), Some("Skl_Root")));
            assert_eq!((number(fx::POSITION_X), number(fx::POSITION_Y), number(fx::POSITION_Z)), (None, Some(0.85), Some(0.8)));
            assert!(fx::donor_param(&was, donor, effect).is_some());
            touched.push(u);
        }
        assert!((0..was.users.len()).filter(|i| !touched.contains(i)).all(|i| now.users[i] == was.users[i]), "another effect user changed");
        let info_raw: Vec<u8> = rf.zs.decompress(&info_z).unwrap();
        let (old, new): (By, By) = (rf.read_byml(fx::EFFECT_INFO).unwrap(), By::parse(&info_raw).unwrap());
        let names = |y: &By, list: &str| -> Vec<String> { y.root.get(list).and_then(Nd::as_arr).unwrap().iter().filter_map(Nd::as_str).map(str::to_string).collect() };
        assert_eq!(names(&new, "StaticEsetb"), ["static", "Twinrova_Bullet_FireBullet", "Twinrova_Bullet_IceBullet"]);
        let (before, after): (Vec<String>, Vec<String>) = (names(&old, "StaticTexture"), names(&new, "StaticTexture"));
        assert_eq!(after[..before.len()], before[..]);
        assert_eq!(after[before.len()..], ["Fire_Burst_SingleShot_L_04_Dst", "Fire_Burst_SingleShot_L_04_Fia", "Noise_Scratches_00_Roughness_Fi", "Noise_Color_00_Fc", "Noise_Ice_Glitter_00_Fi"]);
        let have = |p: &str| -> Option<Vec<u8>> { made.outs.iter().find(|o| o.path == p && [elink::FILE, fx::EFFECT_INFO].contains(&p)).map(|o| o.z.clone()) };
        let clones: pk::Made = tektites::stage_layered(&mut rf, &have, &rst, &[tektites::RED_CLONE, tektites::BLUE_CLONE], &Layers::enhanced(true)).unwrap();
        assert_eq!(rf.zs.decompress(&staged(&clones, elink::FILE)).unwrap(), link_raw, "the clones share the base effect users");
        assert_eq!(rf.zs.decompress(&staged(&clones, fx::EFFECT_INFO)).unwrap(), info_raw);
        let sources: Vec<String> = crate::custom_enemies::donor_sources();
        for p in [elink::FILE, fx::EFFECT_INFO, &fx::bundle_of("Twinrova_Bullet_FireBullet"), &fx::bundle_of("Twinrova_Bullet_IceBullet")] {
            assert!(sources.iter().any(|s| s == p), "{p} is not a required file");
        }
    }

    #[test]
    fn feat_projectile_pulses_and_min_distance_default_to_the_plain_shot() {
        let Some(mut rf) = romfs() else { return };
        for follow in [0, 18] {
            let plain: Applied = dinolfos_breath(&mut rf, &[("follow", follow)]).unwrap();
            let same: Applied = dinolfos_breath(&mut rf, &[("follow", follow), ("charge_pulses", 1), ("follow_pulses", 1), ("min_distance", 0)]).unwrap();
            assert_eq!((same.entries.len(), same.heap_extra), (plain.entries.len(), plain.heap_extra));
            for (x, y) in same.entries.iter().zip(&plain.entries) {
                assert_eq!((&x.name, &x.data), (&y.name, &y.data), "follow {follow}");
            }
        }
        let uneven: Applied = dinolfos_breath(&mut rf, &[("charge_pulses", 3), ("follow", 37), ("follow_pulses", 3)]).unwrap();
        let (a, steps): (Ainb, Vec<usize>) = breath_steps(&uneven);
        check_pulses(&a, kids(&a, steps[0])[1], "Uproar", &[13.0, 13.0, 14.0]);
        check_pulses(&a, kids(&a, steps[2])[1], "Uproar", &[12.0, 12.0, 13.0]);
    }

    #[test]
    fn feat_projectile_pulses_and_min_distance_refuse_bad_or_mixed_values() {
        let Some(mut rf) = romfs() else { return };
        let hop: [(&str, J); 2] = [("hop_step", J::from("BasicAttack")), ("fire_at", J::Int(40))];
        let cases: Vec<(Vec<(&str, J)>, &str)> = vec![
            (vec![("min_distance", J::Num(-0.5))], "0 to 50"),
            (vec![("min_distance", J::Num(50.5))], "0 to 50"),
            (vec![("min_distance", J::Num(6.0)), ("in_action_root", J::Bool(true))], "combined with min_distance"),
            (vec![("charge_pulses", J::Int(0))], "1 to 8"),
            (vec![("charge_pulses", J::Int(9))], "1 to 8"),
            (vec![("follow_pulses", J::Int(0))], "1 to 8"),
            (vec![("follow_pulses", J::Int(9))], "1 to 8"),
            (vec![("charge", J::Int(23)), ("charge_pulses", J::Int(2))], "charge_pulses needs at least 12"),
            (vec![("follow", J::Int(23)), ("follow_pulses", J::Int(2))], "follow_pulses needs at least 12"),
            (vec![("follow_pulses", J::Int(2))], "follow_pulses needs at least 12"),
            ([&hop[..], &[("charge_pulses", J::Int(2))]].concat(), "hop_step cannot be combined with charge_pulses"),
            ([&hop[..], &[("follow_pulses", J::Int(2))]].concat(), "hop_step cannot be combined with charge_pulses or follow_pulses"),
        ];
        for (values, why) in cases {
            match armos_card(&mut rf, CARD.id, &values) {
                Err(Fail::Refused(e)) => assert!(e.text.contains(why), "{why}: {}", e.text),
                Err(_) => panic!("{why} failed without a refusal"),
                Ok(_) => panic!("{why} was accepted"),
            }
        }
    }

    #[test]
    fn feat_projectile_guards_name_their_own_setting_when_a_selector_picks_the_trigger() {
        let Some(mut rf) = romfs() else { return };
        let enemy: &str = "Enemy_IronKnuckle_Silver";
        let es: Vec<Entry> = pack_of(&mut rf, enemy);
        for (key, v) in [("min_distance", J::Num(6.0)), ("require_bool", J::from("HasArmor"))] {
            let values: Vec<(String, J)> = vec![("variation".to_string(), J::from("Spit")), (key.to_string(), v)];
            let ch: Change = Change::Behavior { id: "spit".to_string(), card: CARD.id.to_string(), values };
            match apply_recipe(&es, &recipe_v2(enemy, enemy, vec![ch]), &mut rf) {
                Err(Fail::Refused(e)) => assert!(e.text.contains(&format!("{key} needs a fight graph")), "{key}: {}", e.text),
                Err(_) => panic!("{key} failed without a refusal"),
                Ok(_) => panic!("{key} was accepted"),
            }
        }
    }

    #[test]
    fn feat_projectile_min_distance_wraps_the_bool_guard() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack_of(&mut rf, "Enemy_Keese_Fire");
        let ch: Change = Change::Behavior {
            id: "spit".to_string(),
            card: CARD.id.to_string(),
            values: vec![
                ("variation".to_string(), J::from("Spit")),
                ("require_bool".to_string(), J::from("IsFireKeese")),
                ("min_distance".to_string(), J::Num(4.0)),
            ],
        };
        let ap: Applied = apply_recipe(&es, &recipe_v2("Enemy_Keese_Fire", "Enemy_Keese_Fire", vec![ch]), &mut rf).unwrap();
        let mut seen: usize = 0;
        for e in ap.entries.iter().filter(|e| ap.own.contains(&e.name) && e.name.ends_with(".ainb")) {
            let a: Ainb = Ainb::parse(&e.data).unwrap();
            let errs: Vec<String> = audit(&a);
            assert!(errs.is_empty(), "{}: {errs:?}", e.name);
            for gate in distance_gates(&a, 4.0) {
                let sides: Vec<usize> = kids(&a, gate);
                let inner: Vec<usize> = kids(&a, sides[1]);
                let bool_src: usize = input_of(&a, sides[1], 1, "Input").src as usize;
                assert_eq!(a.prop_str(bool_src, "BlackboardKey"), Some("IsFireKeese"));
                assert_eq!(inner[1], sides[0]);
                assert_eq!(variation_of(&a, kids(&a, inner[0])[0]), "Spit");
                seen += 1;
            }
        }
        assert!(seen > 0);
    }

    #[test]
    fn feat_projectile_attack_stacks_two_distinct_slots_on_tektites() {
        let Some(mut rf) = romfs() else { return };
        for (enemy, raw, want_slots) in [
            ("Enemy_Tektite_Red", include_str!("../../../../../../data/behaviors/Enemy_Tektite_Red.json"), 2usize),
            ("Enemy_Tektite_Blue", include_str!("../../../../../../data/behaviors/Enemy_Tektite_Blue.json"), 1usize),
        ] {
            let parsed: Recipe = crate::fight::recipe::parse(raw).unwrap();
            let resolved: Recipe = parsed.resolve_layers(None, true, false, &[]).unwrap();
            let es: Vec<Entry> = pack_of(&mut rf, enemy);
            let ap: Applied = apply_recipe(&es, &resolved, &mut rf).unwrap();
            assert!(ap.notes.is_empty(), "{enemy}: {:?}", ap.notes);
            assert_eq!(ap.extra_packs.len(), want_slots, "{enemy}");
            let shooter_entry: &Entry = ap.entries.iter().find(|e| e.name.ends_with(".game__component__ShooterParam.bgyml")).unwrap();
            let shooter_by: By = By::parse(&shooter_entry.data).unwrap();
            let rows: &[Nd] = shooter_by.root.get("ShootableActorSettings").and_then(Nd::as_arr).unwrap();
            assert_eq!(rows.len(), want_slots, "{enemy}");
            for e in &ap.entries {
                if !e.name.ends_with(".ainb") {
                    continue;
                }
                let a: Ainb = Ainb::parse(&e.data).unwrap();
                let errs: Vec<String> = audit(&a);
                assert!(errs.is_empty(), "{enemy} {}: {:?}", e.name, errs);
            }
        }
    }
}
