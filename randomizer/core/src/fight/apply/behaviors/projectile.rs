use std::f32::consts::TAU;

use super::chains::{cue_fault, find_bb_bool_table, lead_cue, original_graph, parse_tune, partial_play, pose, tuned_copy, CUE_SLOT};
use super::combat::{attach_shooter_pack, derived_projectile_name, Conversion, CONVERSION_ELEMENTS};
use super::feints::{build_play, build_playing, counter, dispatch_in_root, patch_dispatch, run_of, timed, IDLE, ON_FINISH, UNTIL};
use super::poe::add_modc;
use super::spin::{const_spin, valid_ascii_cmd};
use super::steer::{aim_bone, bone_matrix, f32_le, face_along_surface, face_target, hold_bone, live_target, s32_le, toward, MAT33, MAT34, U32_PTR, VEC3};
use super::*;
use crate::ainb::graft::{add_command, valid_command_name};
use crate::difficulty::elink::{self, Link};

pub(super) const STATE: u16 = 500;
const MODULE_CALL: u8 = 2;
pub(super) const OVERWRITE: &str = "bb::OverwriteParam";
const RESET_SPEED: &str = "Cct.ResetForwardSpeed.module";
const PREPARE: &str = "ExecuteShooterPrepare";
const SHOOT: &str = "OneShotShooterShoot";
pub(super) const SLEEP_PREPARED: &str = "OneShotPrapreShooterSleep";
pub(super) const HAS_PREPARED: &str = "QueryShooterHasPreparedActor";
const SET_VELOCITY: &str = "OneShotPhysicsSetLinearVelocity";
const RESET_FORM: &str = "OneShotBSAResetForm";
const LANDING_GUARD: i32 = 10;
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
        ParamDef { key: "slot", title: "Shooter slot name", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("FireBall"), tried: Tried::No, choices: &[], note: "Name whose hash is the KeyHash of the donor's first shooter setting, or the Variation name to give the shot a slot of its own." },
        ParamDef { key: "bone", title: "Muzzle bone", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Head"), tried: Tried::No, choices: &[], note: "Bone of this enemy that holds the projectile until the shot." },
        ParamDef { key: "muzzle_y", title: "Muzzle height offset", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(0.0), tried: Tried::No, choices: &[], note: "Vertical PreparePos offset in metres from Muzzle bone, so low floor-crawlers clear the ground and their own body. The aim is corrected for it." },
        ParamDef { key: "muzzle_z", title: "Muzzle forward offset", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(0.0), tried: Tried::No, choices: &[], note: "Forward PreparePos offset in metres from Muzzle bone." },
        ParamDef { key: "lead_step", title: "Lead action", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Optional action command of this enemy played in full before the charge (for example BackFlip, to gain distance). Leave empty to charge at once." },
        ParamDef { key: "lead_partial_as", title: "Lead cue AS command", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Optional ASCommand started once on Lead cue slot before anything else, while the body waits for Lead cue length (for example MaterialAnim_Awake)." },
        ParamDef { key: "lead_partial", title: "Lead cue slot", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(CUE_SLOT), tried: Tried::No, choices: &[], note: "Partial animation slot that plays Lead cue AS command." },
        ParamDef { key: "lead_frames", title: "Lead cue length", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(0), tried: Tried::No, choices: &[], note: "0 to 60 frames of waiting while the lead cue plays. 0 starts the cue and goes straight on." },
        ParamDef { key: "charge", title: "Charge length", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(36), tried: Tried::No, choices: &[], note: "12 to 120 frames of standing still with the projectile in view." },
        ParamDef { key: "charge_as", title: "Charge AS command", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Wait"), tried: Tried::No, choices: &[], note: "ASCommand played during the charge." },
        ParamDef { key: "charge_pulses", title: "Charge repeats", unit: Unit::None, ty: Type::S32, default: ParamDefault::S32(1), tried: Tried::No, choices: &[], note: "1 to 8 times Charge AS command starts over within Charge length, at least 12 frames each. Leave 1 with Hop action or Charge AS sequence." },
        ParamDef { key: "charge_as_seq", title: "Charge AS sequence", unit: Unit::Text, ty: Type::StrList, default: ParamDefault::StrList(&[]), tried: Tried::No, choices: &[], note: "Optional list of <ASCommand>:<1 to 120> beats played in order during the charge instead of Charge AS command (for example Appear:22, then AfterAttack:22). The last beat is held until Charge length ends, and beats past Charge length are cut." },
        ParamDef { key: "charge_fx", title: "Charge effect key", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Optional effect key of this enemy's own effect user, started with the charge and faded out after the shot or when the attack is interrupted." },
        ParamDef { key: "charge_fx_asset", title: "Charge effect asset", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Optional effect that Projectile effect user plays (for example Enm_Twinrova_IceBullet_Wait_01). It is added to this enemy under Charge effect key, which must be new, and shown where the projectile is held. Leave empty to use a key the enemy already has." },
        ParamDef { key: "charge_fx_pulse", title: "Charge effect pulse", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(0), tried: Tried::No, choices: &[], note: "0 to emit Charge effect key once, or 1 to 120 frames between repeated pulses while charging." },
        ParamDef { key: "face_frames", title: "Turn length", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(0), tried: Tried::No, choices: &[], note: "0 to 120. The enemy stops turning after this many frames of the charge. 0, or the charge length or more, turns for the whole charge." },
        ParamDef { key: "face_bone", title: "Turning bone", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Leave empty to turn the whole enemy. For a rooted enemy that never turns its body (Deku Baba), name the bone to aim at the target with ExecutePhysicsBoneMatrixControl (for example Body_Root). The bone then holds its heading until the opening ends." },
        ParamDef { key: "spin_revolutions", title: "Spin turns", unit: Unit::None, ty: Type::F32, default: ParamDefault::F32(0.0), tried: Tried::No, choices: &[], note: "0 to face target normally, or 0.25 to 4.0 full 360-degree spins in place during the charge." },
        ParamDef { key: "spin_as", title: "Spin AS command", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Optional partial ASCommand played at Spin AS rate during the spin charge and at rate 1.0 during the opening (for example RootsRotate), unless Spin end AS command is set." },
        ParamDef { key: "spin_end_as", title: "Spin end AS command", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Optional partial ASCommand played on Spin AS slot at rate 1.0 when the spin charge ends or is interrupted. Leave empty to reuse Spin AS command." },
        ParamDef { key: "spin_partial", title: "Spin AS slot", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Leaf"), tried: Tried::No, choices: &[], note: "Partial animation slot for Spin AS command." },
        ParamDef { key: "spin_as_rate", title: "Spin AS rate", unit: Unit::None, ty: Type::F32, default: ParamDefault::F32(1.0), tried: Tried::No, choices: &[], note: "0.25 to 4.0 playback rate for Spin AS command during the spin charge." },
        ParamDef { key: "speed", title: "Shot speed", unit: Unit::MS, ty: Type::F32, default: ParamDefault::F32(10.0), tried: Tried::No, choices: &[], note: "1 to 40 metres a second towards the target." },
        ParamDef { key: "follow", title: "Follow-through", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(0), tried: Tried::No, choices: &[], note: "0 to 120 frames to keep the charge animation after the shot, before the opening. 0 goes straight to the opening." },
        ParamDef { key: "recovery", title: "Opening", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(48), tried: Tried::No, choices: &[], note: "12 to 120 frames after the shot." },
        ParamDef { key: "recover_as", title: "Opening AS command", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Wait"), tried: Tried::No, choices: &[], note: "ASCommand played during the opening." },
        ParamDef { key: "recover_verb", title: "Opening action verb", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Optional separate ActionVerb for the opening (for example Wait) so verb-driven effects stop cleanly after firing." },
        ParamDef { key: "require_bool", title: "Require blackboard bool", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Optional BlackboardParamTable bool key. The shot is never picked while it differs from Required bool value. Needs a fight graph that invokes the trigger itself." },
        ParamDef { key: "require_value", title: "Required bool value", unit: Unit::None, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::No, choices: &[], note: "Required bool value when Require blackboard bool is set." },
        ParamDef { key: "in_action_root", title: "Dispatch in ActionRoot", unit: Unit::None, ty: Type::Bool, default: ParamDefault::Bool(false), tried: Tried::No, choices: &[], note: "Pick the shot inside ActionRoot instead of editing LandBattle. Cannot be used with Require blackboard bool." },
        ParamDef { key: "hop_step", title: "Hop action", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Optional ActionRoot command (for example BasicAttack) to run instead of the standing charge. The enemy never turns by itself, and Charge length and Charge AS command are unused." },
        ParamDef { key: "hop_tune", title: "Hop action tuning", unit: Unit::Text, ty: Type::StrList, default: ParamDefault::StrList(&[]), tried: Tried::No, choices: &[], note: "Optional list of <property>=<0 to 300> values set on the private copy of Hop action (for example CurvePlayFrame=34)." },
        ParamDef { key: "fire_at", title: "Hop fire frame", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(0), tried: Tried::No, choices: &[], note: "1 to 180 frames into Hop action before the shot. Nothing is shot if the action ends first. Leave 0 without Hop action. With Fire on AS command, the frames before it is looked for, or 0 for 10." },
        ParamDef { key: "fire_on_as", title: "Fire on AS command", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Optional ASCommand of Hop action that starts the shot when it plays (for example BasicAttack_End, the landing), instead of a fixed frame. Nothing is shot if it never plays." },
        ParamDef { key: "prepare_on_fire", title: "Prepare at fire frame", unit: Unit::None, ty: Type::Bool, default: ParamDefault::Bool(false), tried: Tried::No, choices: &[], note: "Wait until Hop fire frame before preparing the projectile so ground-slam shockwaves do not appear mid-air." },
        ParamDef { key: "aim_from_actor", title: "Aim from actor position", unit: Unit::None, ty: Type::Bool, default: ParamDefault::Bool(false), tried: Tried::No, choices: &[], note: "Aim using actor world position to target feet instead of QueryModelGetBoneMatrix34f, for actors whose bone matrix query returns zero." },
        ParamDef { key: "element", title: "Projectile element", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: CONVERSION_ELEMENTS, note: "Leave empty to keep the donor's element. Ice also puts out a burning donor projectile." },
        ParamDef { key: "damage", title: "Projectile damage", unit: Unit::None, ty: Type::S32, default: ParamDefault::S32(0), tried: Tried::No, choices: &[], note: "0 to keep the donor's damage, or 1 to 80. 4 is one heart." },
        ParamDef { key: "elink_user", title: "Projectile effect user", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Leave empty to keep the donor's look, or name an effect user of the game (for example Twinrova_Bullet_IceBullet). Sound and flight stay the donor's." },
        ParamDef { key: "reset_form_on_shoot", title: "Reset form on shoot", unit: Unit::None, ty: Type::Bool, default: ParamDefault::Bool(false), tried: Tried::No, choices: &[], note: "Call OneShotBSAResetForm right after shooting (for example to extinguish Fire Keese when it tosses its flame)." },
        ParamDef { key: "survive_water", title: "Survive water", unit: Unit::None, ty: Type::Bool, default: ParamDefault::Bool(false), tried: Tried::No, choices: &[], note: "Keep the projectile flying straight when it touches water, even if the donor's own dies there (for example PoeHyrule_Bullet_FireBall)." },
        ParamDef { key: "min_distance", title: "Minimum trigger distance", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(0.0), tried: Tried::No, choices: &[], note: "0 for any range, or 0.5 to 30.0 metres so the enemy only shoots when the target is farther away than this distance." },
        ParamDef { key: "face_on_surface", title: "Turn along its surface", unit: Unit::None, ty: Type::Bool, default: ParamDefault::Bool(false), tried: Tried::No, choices: &[], note: "Turn around the up direction of the wall or floor the enemy clings to, for an enemy that lives on walls. Cannot be combined with hop_step, face_bone or spin_revolutions." },
    ],
    heap_extra: 0x28000,
};

struct Shot<'a> {
    slot: &'a str,
    bone: &'a str,
    muzzle_y: f32,
    muzzle_z: f32,
    lead: Vec<usize>,
    charge: i32,
    charge_as: &'a str,
    charge_pulses: i32,
    charge_as_seq: &'a [(&'a str, i32)],
    charge_fx: &'a str,
    charge_fx_pulse: i32,
    face_frames: i32,
    face_bone: &'a str,
    face_on_surface: bool,
    speed: f32,
    follow: i32,
    recovery: i32,
    recover_as: &'a str,
    split_recover: bool,
    aim_from_actor: bool,
    reset_form: bool,
    hop: Option<Hop<'a>>,
    spin: Option<Spin<'a>>,
}

struct Spin<'a> {
    revolutions: f32,
    command: &'a str,
    end_command: &'a str,
    partial: &'a str,
    rate: f32,
}

struct Hop<'a> {
    node: usize,
    fire_at: i32,
    fire_on_as: &'a str,
    prepare_on_fire: bool,
}

fn key(a: &mut Ainb, s: &str) -> Vec<u8> {
    a.pool.add(s).to_le_bytes().to_vec()
}

fn prepare(a: &mut Ainb, seed: &str, shot: &Shot, instant: bool) -> Res<usize> {
    prepare_at(a, seed, shot.slot, shot.bone, [0.0, shot.muzzle_y, shot.muzzle_z], instant)
}

pub(super) fn prepare_at(a: &mut Ainb, seed: &str, slot: &str, bone: &str, at: [f32; 3], instant: bool) -> Res<usize> {
    let slot: Vec<u8> = key(a, slot);
    let bone: Vec<u8> = key(a, bone);
    let pos: Vec<u8> = at.iter().flat_map(|v| v.to_le_bytes()).collect();
    a.add_node(
        &Spec::node(PREPARE, seed)
            .prop(1, "IsSuccessOnPrepare", hook::flag(instant))
            .idle(0, "ShootedIndex", s32_le(-1))
            .idle(1, "IsEnabledAttention", hook::flag(false))
            .constant(1, "IsSetParentChildDependency", hook::flag(true))
            .idle(2, "PrepareScale", f32_le(-1.0))
            .constant(3, "ActorName", slot)
            .constant(3, "TrackBoneName", bone)
            .constant(VEC3, "PreparePos", pos)
            .idle_ptr("OverwriteParam", OVERWRITE)
            .idle_ptr("PrepareRot", MAT33)
            .spare(0, "ShootableIndex"),
    )
}

fn velocity(a: &mut Ainb, seed: &str, shot: &Shot) -> Res<usize> {
    let target: usize = live_target(a, &format!("{seed} target"))?;
    let dir: usize = if shot.aim_from_actor {
        let me: usize = a.add_node(&Spec::query("QueryActorGetPosition", &format!("{seed} actor pos")).spare(VEC3, "Position"))?;
        toward(a, &format!("{seed} direction"), false, (me, "Position"), (target, "LastUpdatedPos"))?
    } else {
        let bone: Vec<u8> = key(a, shot.bone);
        let matrix: usize = bone_matrix(a, &format!("{seed} bone"), bone)?;
        let muzzle: usize = a.add_node(
            &Spec::query("QueryMathMtx34fToVec3fMat33f", &format!("{seed} muzzle"))
                .linked_ptr("Matrix34f", MAT34, matrix)
                .spare(VEC3, "Translation")
                .spare_ptr("Rotation", MAT33),
        )?;
        backup::feed(a, matrix, muzzle, "Mat34F")?;
        let mut origin: (usize, &str) = (muzzle, "Translation");
        if shot.muzzle_y != 0.0 {
            let up: Vec<u8> = [0.0, shot.muzzle_y, 0.0].iter().flat_map(|v: &f32| v.to_le_bytes()).collect();
            let raised: usize = a.add_node(
                &Spec::query("QueryMathAddVector3f", &format!("{seed} raised muzzle"))
                    .idle(VEC3, "InputA", vec![0; 12])
                    .constant(VEC3, "InputB", up)
                    .out(VEC3, "Result"),
            )?;
            a.feed(raised, VEC3, "InputA", muzzle, "Translation")?;
            origin = (raised, "Result");
        }
        toward(a, &format!("{seed} direction"), false, origin, (target, "LastUpdatedAttackPos"))?
    };
    velocity_along(a, seed, dir, shot.speed)
}

pub(super) fn velocity_along(a: &mut Ainb, seed: &str, dir: usize, speed: f32) -> Res<usize> {
    let vel: usize = a.add_node(
        &Spec::query("QueryMathMulF32AndVector3f", &format!("{seed} velocity"))
            .constant(2, "F32", f32_le(speed))
            .idle(VEC3, "Vector", vec![0; 12])
            .spare(VEC3, "Vector"),
    )?;
    a.feed(vel, VEC3, "Vector", dir, "TargetDirection")?;
    Ok(vel)
}

fn shoot(a: &mut Ainb, seed: &str, shot: &Shot) -> Res<usize> {
    let vel: usize = velocity(a, &format!("{seed} aim"), shot)?;
    release(a, seed, shot.slot, vel)
}

pub(super) fn release(a: &mut Ainb, seed: &str, slot: &str, vel: usize) -> Res<usize> {
    let slot: Vec<u8> = key(a, slot);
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
    let face: usize = if shot.face_on_surface { face_along_surface(a, seed)? } else { face_target(a, seed)? };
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

fn follow_through(a: &mut Ainb, seed: &str, shot: &Shot) -> Res<usize> {
    let t: usize = a.add_node(&counter(&format!("{seed} timer"), shot.follow as f32))?;
    let cmd: u32 = a.pool.add(shot.charge_as);
    let empty: u32 = a.pool.add("");
    let play: usize = a.add_node(&build_play(&format!("{seed} anim"), cmd, empty, shot.charge_pulses == 1))?;
    let mut parts: Vec<usize> = vec![t, play];
    if !shot.charge_fx.is_empty() {
        parts.push(fx::fade(a, &format!("{seed} glow end"), shot.charge_fx)?);
    }
    a.add_node(&timed(seed, &parts))
}

fn charge_beats(a: &mut Ainb, seed: &str, shot: &Shot) -> Res<usize> {
    let mut beats: Vec<usize> = Vec::new();
    for i in 0..shot.charge_pulses {
        let frames: i32 = shot.charge * (i + 1) / shot.charge_pulses - shot.charge * i / shot.charge_pulses;
        beats.push(pose(a, &format!("{seed} {i}"), frames, shot.charge_as)?);
    }
    a.add_node(&run_of(seed, &beats, false))
}

fn reset_form(a: &mut Ainb, seed: &str) -> Res<usize> {
    a.add_node(&Spec::node(RESET_FORM, &format!("{seed} reset form")).prop(1, "ExecuteEveryFrame", hook::flag(false)))
}

fn parse_charge_beat(s: &str) -> Option<(&str, i32)> {
    let (name, raw): (&str, &str) = s.split_once(':')?;
    if !valid_ascii_cmd(name) {
        return None;
    }
    let frames: i32 = raw.parse().ok()?;
    (1..=120).contains(&frames).then_some((name, frames))
}

fn charge_anim(a: &mut Ainb, seed: &str, shot: &Shot) -> Res<usize> {
    if shot.charge_pulses > 1 {
        return charge_beats(a, &format!("{seed} charge pulses"), shot);
    }
    if shot.charge_as_seq.is_empty() {
        let cmd: u32 = a.pool.add(shot.charge_as);
        let empty: u32 = a.pool.add("");
        return a.add_node(&build_play(&format!("{seed} charge anim"), cmd, empty, false));
    }
    let mut beats: Vec<usize> = Vec::with_capacity(shot.charge_as_seq.len() + 1);
    for (i, (name, frames)) in shot.charge_as_seq.iter().enumerate() {
        beats.push(pose(a, &format!("{seed} charge beat {i}"), *frames, name)?);
    }
    beats.push(a.add_node(&Spec::node(IDLE, &format!("{seed} charge beats done")))?);
    a.add_node(&run_of(&format!("{seed} charge anim seq"), &beats, false))
}

fn charge_glow(a: &mut Ainb, seed: &str, shot: &Shot) -> Res<usize> {
    if shot.charge_fx_pulse <= 0 {
        return fx::cue(a, &format!("{seed} charge glow"), shot.charge_fx);
    }
    let clear: usize = fx::fade(a, &format!("{seed} charge glow clear"), shot.charge_fx)?;
    let emit: usize = fx::cue(a, &format!("{seed} charge glow"), shot.charge_fx)?;
    let beat: usize = a.add_node(&counter(&format!("{seed} charge glow pulse"), shot.charge_fx_pulse as f32))?;
    a.add_node(&run_of(&format!("{seed} charge glow loop"), &[clear, emit, beat], true))
}

fn standing_shot(a: &mut Ainb, seed: &str, shot: &Shot) -> Res<Vec<usize>> {
    let timer: usize = a.add_node(&counter(&format!("{seed} charge timer"), shot.charge as f32))?;
    let play: usize = charge_anim(a, seed, shot)?;
    let mut parts: Vec<usize> = vec![timer, play];
    if let Some(spin) = shot.spin.as_ref() {
        let secs: f32 = shot.charge as f32 / 60.0;
        parts.extend(spin_parts(a, &format!("{seed} charge spin"), (spin.command, spin.partial), TAU * spin.revolutions / secs, spin.rate)?);
    } else if shot.face_bone.is_empty() {
        parts.push(face_during(a, &format!("{seed} charge"), shot)?);
    }
    parts.push(prepare(a, &format!("{seed} prepare"), shot, false)?);
    if !shot.charge_fx.is_empty() {
        parts.push(charge_glow(a, seed, shot)?);
    }
    let charge: usize = a.add_node(&timed(&format!("{seed} charge"), &parts))?;
    let fire: usize = shoot(a, &format!("{seed} shoot"), shot)?;
    let mut steps: Vec<usize> = shot.lead.iter().copied().chain([charge, fire]).collect();
    if shot.reset_form {
        steps.push(reset_form(a, seed)?);
    }
    if shot.follow > 0 {
        steps.push(follow_through(a, &format!("{seed} follow"), shot)?);
    }
    Ok(steps)
}

fn fire_moment(a: &mut Ainb, seed: &str, hop: &Hop) -> Res<usize> {
    if hop.fire_on_as.is_empty() {
        return a.add_node(&counter(&format!("{seed} fire timer"), hop.fire_at as f32));
    }
    let guard: i32 = if hop.fire_at == 0 { LANDING_GUARD } else { hop.fire_at };
    let timer: usize = a.add_node(&counter(&format!("{seed} fire guard"), guard as f32))?;
    let cmd: u32 = a.pool.add(hop.fire_on_as);
    let playing: usize = a.add_node(&build_playing(&format!("{seed} fire cue playing"), cmd, false))?;
    let until: usize = a.add_node(
        &Spec::node(UNTIL, &format!("{seed} fire cue"))
            .prop(0, "FalseResult", s32_le(0))
            .prop(0, "TrueResult", s32_le(ON_FINISH))
            .linked(BOOL, "Bool", playing, 0),
    )?;
    a.add_node(&run_of(&format!("{seed} fire moment"), &[timer, until], false))
}

fn hop_shot(a: &mut Ainb, seed: &str, shot: &Shot, hop: &Hop) -> Res<usize> {
    let timer: usize = fire_moment(a, seed, hop)?;
    let fire: usize = shoot(a, &format!("{seed} shoot"), shot)?;
    let rest: usize = a.add_node(&Spec::node(IDLE, &format!("{seed} fire done")))?;
    let mut seq: Vec<usize> = if hop.prepare_on_fire {
        let prep: usize = prepare(a, &format!("{seed} prepare"), shot, true)?;
        vec![timer, prep, fire]
    } else {
        let hold: usize = prepare(a, &format!("{seed} prepare"), shot, false)?;
        vec![a.add_node(&timed(&format!("{seed} fire wait"), &[timer, hold]))?, fire]
    };
    if shot.reset_form {
        seq.push(reset_form(a, seed)?);
    }
    seq.push(rest);
    let branch: usize = a.add_node(&run_of(&format!("{seed} fire branch"), &seq, false))?;
    a.add_node(&timed(&format!("{seed} hop"), &[hop.node, branch]))
}

pub(super) fn halt(a: &mut Ainb, seed: &str) -> Res<usize> {
    let reset_file: String = format!("{RESET_SPEED}.ainb");
    if !files(a).contains(&reset_file.as_str()) {
        add_modc(a, &reset_file)?;
    }
    let reset_seed: String = format!("{seed} stop");
    let mut stop: Spec = Spec::node(RESET_SPEED, &reset_seed);
    stop.role = MODULE_CALL;
    a.add_node(&stop)
}

fn spin_parts(a: &mut Ainb, seed: &str, (cmd, partial): (&str, &str), rad_per_sec: f32, rate: f32) -> Res<Vec<usize>> {
    let mut out: Vec<usize> = vec![const_spin(a, seed, rad_per_sec)?];
    if !cmd.is_empty() {
        out.push(partial_play(a, &format!("{seed} anim"), cmd, partial, rate)?);
    }
    Ok(out)
}

pub(super) fn stand_still(a: &mut Ainb, seed: &str) -> Res<usize> {
    a.add_node(&Spec::node(SET_VELOCITY, seed).prop(1, "ExecuteEveryFrame", hook::flag(false)).constant(VEC3, "Velocity", vec![0; 12]))
}

fn build(a: &mut Ainb, seed: &str, shot: &Shot) -> Res<usize> {
    let mut enter: usize = halt(a, seed)?;
    if shot.spin.is_some() {
        let still: usize = stand_still(a, &format!("{seed} still"))?;
        enter = a.add_node(&hook::both(&format!("{seed} stop and still"), enter, still))?;
    }
    let mut steps: Vec<usize> = match shot.hop.as_ref() {
        Some(hop) => shot.lead.iter().copied().chain([hop_shot(a, seed, shot, hop)?]).collect(),
        None => standing_shot(a, seed, shot)?,
    };
    let mut leave: usize = sleep_unfired(a, &format!("{seed} leave"))?;
    if let Some(spin) = shot.spin.as_ref() {
        for (i, part) in spin_parts(a, &format!("{seed} spin cut"), (spin.end_command, spin.partial), 0.0, 1.0)?.into_iter().enumerate() {
            leave = a.add_node(&hook::both(&format!("{seed} leave and spin cut {i}"), leave, part))?;
        }
    }
    if !shot.split_recover {
        let mut open: usize = pose(a, &format!("{seed} opening"), shot.recovery, shot.recover_as)?;
        if let Some(spin) = shot.spin.as_ref() {
            let mut parts: Vec<usize> = vec![open];
            parts.extend(spin_parts(a, &format!("{seed} opening spin end"), (spin.end_command, spin.partial), 0.0, 1.0)?);
            open = a.add_node(&timed(&format!("{seed} opening and spin end"), &parts))?;
        }
        if !shot.charge_fx.is_empty() && shot.follow == 0 {
            let after: usize = fx::fade(a, &format!("{seed} glow end"), shot.charge_fx)?;
            open = a.add_node(&timed(&format!("{seed} opening and glow end"), &[open, after]))?;
        }
        steps.push(open);
    } else if !shot.charge_fx.is_empty() && shot.follow == 0 {
        let after: usize = fx::fade(a, &format!("{seed} glow end"), shot.charge_fx)?;
        steps.push(after);
    }
    if !shot.charge_fx.is_empty() {
        let cut: usize = fx::fade(a, &format!("{seed} glow cut"), shot.charge_fx)?;
        leave = a.add_node(&hook::both(&format!("{seed} leave and glow cut"), leave, cut))?;
    }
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

pub(super) fn effect_user(es: &[Entry], base: &str) -> Result<Option<String>, Fail> {
    let Some(path) = refd_opt(es, &pk::actor_file(base), "Components/ELinkRef") else {
        return Ok(None);
    };
    let file: By = By::parse(&find_entry(es, &path)?.data)?;
    Ok(file.root.get("UserName").and_then(Nd::as_str).map(str::to_string))
}

pub(super) fn has_effect(es: &[Entry], rf: &mut Romfs, base: &str, key: &str) -> Result<bool, Fail> {
    let Some(user) = effect_user(es, base)? else {
        return Ok(false);
    };
    let link: Link = Link::parse(&rf.read_zs(elink::FILE)?)?;
    Ok(link.user(&user).and_then(|u| link.find_key(u, key)).is_some())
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
    if !muzzle_y.is_finite() || !muzzle_z.is_finite() || !(-5.0..=5.0).contains(&muzzle_y) || !(-5.0..=5.0).contains(&muzzle_z) {
        return Err(refuse("Use -5.0 to 5.0 m for muzzle_y and muzzle_z".into()).into());
    }
    let lead_step: String = param_str(&CARD, values, "lead_step", at)?;
    let charge: i32 = param_s32(&CARD, values, "charge", at)?;
    let charge_as: String = param_str(&CARD, values, "charge_as", at)?;
    let charge_as_seq_raw: Vec<String> = param_str_list(&CARD, values, "charge_as_seq", at)?;
    let charge_fx: String = param_str(&CARD, values, "charge_fx", at)?;
    let charge_fx_pulse: i32 = param_s32(&CARD, values, "charge_fx_pulse", at)?;
    let charge_fx_asset: String = param_str(&CARD, values, "charge_fx_asset", at)?;
    let charge_pulses: i32 = param_s32(&CARD, values, "charge_pulses", at)?;
    let face_frames: i32 = param_s32(&CARD, values, "face_frames", at)?;
    let face_bone: String = param_str(&CARD, values, "face_bone", at)?;
    let speed: f32 = param_f32(&CARD, values, "speed", at)?;
    let follow: i32 = param_s32(&CARD, values, "follow", at)?;
    let recovery: i32 = param_s32(&CARD, values, "recovery", at)?;
    let recover_as: String = param_str(&CARD, values, "recover_as", at)?;
    let recover_verb: String = param_str(&CARD, values, "recover_verb", at)?;
    let require_bool: String = param_str(&CARD, values, "require_bool", at)?;
    let require_value: bool = param_bool(&CARD, values, "require_value", at)?;
    let element: String = param_str(&CARD, values, "element", at)?;
    let damage: i32 = param_s32(&CARD, values, "damage", at)?;
    let elink_user: String = param_str(&CARD, values, "elink_user", at)?;
    let reset_form: bool = param_bool(&CARD, values, "reset_form_on_shoot", at)?;
    let survive_water: bool = param_bool(&CARD, values, "survive_water", at)?;
    let min_distance: f32 = param_f32(&CARD, values, "min_distance", at)?;
    if !min_distance.is_finite() || (min_distance != 0.0 && !(0.5..=30.0).contains(&min_distance)) {
        return Err(refuse("Use 0 to disable or 0.5 to 30.0 m for min_distance".into()).into());
    }
    let min_dist: Option<f32> = (min_distance > 0.0).then_some(min_distance);
    if !(12..=120).contains(&charge) || !(12..=120).contains(&recovery) || !(0..=100).contains(&chance) || !(1.0..=40.0).contains(&speed) {
        return Err(refuse("Use 12 to 120 frames for charge and recovery, 0 to 100 for chance and 1 to 40 for speed".into()).into());
    }
    if !(0..=120).contains(&follow) || !(0..=120).contains(&face_frames) || !(0..=120).contains(&charge_fx_pulse) {
        return Err(refuse("Use 0 to 120 frames for follow, face_frames and charge_fx_pulse".into()).into());
    }
    if charge_fx_pulse > 0 && charge_fx.is_empty() {
        return Err(refuse("charge_fx_pulse needs a charge_fx".into()).into());
    }
    if !charge_fx_asset.is_empty() && (charge_fx.is_empty() || elink_user.is_empty()) {
        return Err(refuse("charge_fx_asset needs charge_fx and elink_user".into()).into());
    }
    if !(1..=8).contains(&charge_pulses) || (charge_pulses > 1 && charge / charge_pulses < MIN_PULSE) {
        return Err(refuse(format!("Use 1 to 8 for charge_pulses, with at least {MIN_PULSE} charge frames for each")).into());
    }
    if charge_pulses > 1 && !charge_as_seq_raw.is_empty() {
        return Err(refuse("charge_pulses cannot be combined with charge_as_seq".into()).into());
    }
    let in_action_root: bool = param_bool(&CARD, values, "in_action_root", at)?;
    let hop_step: String = param_str(&CARD, values, "hop_step", at)?;
    let hop_tune: Vec<String> = param_str_list(&CARD, values, "hop_tune", at)?;
    let fire_at: i32 = param_s32(&CARD, values, "fire_at", at)?;
    let prepare_on_fire: bool = param_bool(&CARD, values, "prepare_on_fire", at)?;
    let aim_from_actor: bool = param_bool(&CARD, values, "aim_from_actor", at)?;
    let fire_on_as: String = param_str(&CARD, values, "fire_on_as", at)?;
    let cue: String = param_str(&CARD, values, "lead_partial_as", at)?;
    let cue_slot: String = param_str(&CARD, values, "lead_partial", at)?;
    let cue_frames: i32 = param_s32(&CARD, values, "lead_frames", at)?;
    if let Some(why) = cue_fault(&cue, &cue_slot, cue_frames) {
        return Err(refuse(why).into());
    }
    if cue.is_empty() && cue_frames != 0 {
        return Err(refuse("lead_frames needs a lead_partial_as".into()).into());
    }
    if in_action_root && !require_bool.is_empty() {
        return Err(refuse("in_action_root cannot be combined with require_bool".into()).into());
    }
    if !recover_verb.is_empty() {
        if in_action_root {
            return Err(refuse("recover_verb cannot be combined with in_action_root".into()).into());
        }
        if super::feints::verb_id(&recover_verb).is_none() {
            return Err(refuse(format!("Unsupported recover_verb {recover_verb:?}")).into());
        }
    }
    if hop_step.is_empty() {
        if fire_at != 0 || !hop_tune.is_empty() || prepare_on_fire || !fire_on_as.is_empty() {
            return Err(refuse("fire_at, fire_on_as, hop_tune and prepare_on_fire need a hop_step".into()).into());
        }
    } else {
        if fire_on_as.is_empty() && !(1..=180).contains(&fire_at) {
            return Err(refuse("Use 1 to 180 frames for fire_at with hop_step".into()).into());
        }
        if !(0..=180).contains(&fire_at) {
            return Err(refuse("Use 0 to 180 frames for fire_at with fire_on_as".into()).into());
        }
        if fire_on_as.len() > 64 || !fire_on_as.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(refuse(format!("Invalid fire_on_as {fire_on_as:?}")).into());
        }
        if follow > 0 || face_frames > 0 {
            return Err(refuse("hop_step cannot be combined with follow or face_frames".into()).into());
        }
        if !charge_fx.is_empty() {
            return Err(refuse("hop_step cannot be combined with charge_fx".into()).into());
        }
        if !charge_as_seq_raw.is_empty() || charge_pulses > 1 {
            return Err(refuse("hop_step cannot be combined with charge_as_seq or charge_pulses".into()).into());
        }
        if !face_bone.is_empty() {
            return Err(refuse("hop_step cannot be combined with face_bone".into()).into());
        }
    }
    let mut charge_as_seq: Vec<(&str, i32)> = Vec::new();
    for s in &charge_as_seq_raw {
        charge_as_seq.push(parse_charge_beat(s).ok_or_else(|| refuse(format!("Invalid charge_as_seq entry {s:?}: use <ASCommand>:<1 to 120>")))?);
    }
    let spin_revolutions: f32 = param_f32(&CARD, values, "spin_revolutions", at)?;
    let spin_as: String = param_str(&CARD, values, "spin_as", at)?;
    let spin_end_as: String = param_str(&CARD, values, "spin_end_as", at)?;
    let spin_partial: String = param_str(&CARD, values, "spin_partial", at)?;
    let spin_as_rate: f32 = param_f32(&CARD, values, "spin_as_rate", at)?;
    if !(0.0..=4.0).contains(&spin_revolutions) || (spin_revolutions > 0.0 && spin_revolutions < 0.25) || !(0.25..=4.0).contains(&spin_as_rate) {
        return Err(refuse("Use 0, or 0.25 to 4.0, for spin_revolutions and 0.25 to 4.0 for spin_as_rate".into()).into());
    }
    if spin_as.len() > 64 || !spin_as.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(refuse(format!("Invalid spin_as {spin_as:?}")).into());
    }
    if !spin_end_as.is_empty() && (!valid_command_name(&spin_end_as) || spin_end_as.contains(' ')) {
        return Err(refuse(format!("Invalid spin_end_as {spin_end_as:?}")).into());
    }
    if spin_partial.is_empty() || spin_partial.len() > 64 || !spin_partial.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(refuse(format!("Invalid spin_partial {spin_partial:?}")).into());
    }
    if spin_revolutions > 0.0 {
        if !hop_step.is_empty() || !face_bone.is_empty() || face_frames > 0 || follow > 0 || !recover_verb.is_empty() {
            return Err(refuse("spin_revolutions cannot be combined with hop_step, face_bone, face_frames, follow or recover_verb".into()).into());
        }
    } else if !spin_as.is_empty() || !spin_end_as.is_empty() || (spin_as_rate - 1.0).abs() > 1e-4 {
        return Err(refuse("spin_as, spin_end_as and spin_as_rate need spin_revolutions".into()).into());
    }
    let face_on_surface: bool = param_bool(&CARD, values, "face_on_surface", at)?;
    if face_on_surface && (!hop_step.is_empty() || !face_bone.is_empty() || spin_revolutions > 0.0) {
        return Err(refuse("face_on_surface cannot be combined with hop_step, face_bone or spin_revolutions".into()).into());
    }
    let end_command: &str = if spin_end_as.is_empty() { &spin_as } else { &spin_end_as };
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
    if !charge_fx.is_empty() {
        let known: bool = has_effect(es, rf, &n.base, &charge_fx)? || st.borrowed_fx.iter().any(|x| x.key == charge_fx);
        if charge_fx_asset.is_empty() {
            if !known {
                return Err(refuse(format!("the enemy's effect user has no key {charge_fx:?}")).into());
            }
        } else {
            if known || !charge_fx.bytes().all(|b| b.is_ascii_graphic()) {
                return Err(refuse(format!("charge_fx_asset needs a new charge_fx key, not {charge_fx:?}")).into());
            }
            let user: String = effect_user(es, &n.base)?.ok_or_else(|| refuse("the enemy has no effect user for charge_fx".into()))?;
            let link: Link = Link::parse(&rf.read_zs(elink::FILE)?)?;
            if fx::donor_param(&link, &elink_user, &charge_fx_asset).is_none() {
                return Err(refuse(format!("{elink_user} plays no effect named {charge_fx_asset:?}")).into());
            }
            st.borrowed_fx.push(fx::BorrowedFx { user, donor: elink_user.clone(), effect: charge_fx_asset, key: charge_fx.clone(), bone: bone.clone(), up: muzzle_y, ahead: muzzle_z });
        }
    }
    let projectile: String = derived_projectile_name(&donor_projectile, &n.enemy, &raw_name);
    let convert: Conversion = Conversion { element: &element, damage, elink_user: &elink_user, ignore_water: survive_water, survive_water, ..Conversion::default() };
    let own_slot: Option<&str> = (slot == variation).then_some(slot.as_str());
    let donor_slot: Option<u32> = attach_shooter_pack(&CARD, es, rf, n, st, at, &donor_actor, &donor_projectile, &projectile, 1.0, 1.0, 1.0, 1, &convert, true, own_slot)?;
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
    let mut lead: Vec<usize> = Vec::new();
    if !cue.is_empty() {
        lead.push(lead_cue(a, &format!("{seed} lead cue"), &cue, &cue_slot, cue_frames)?);
    }
    if !lead_step.is_empty() {
        let step: usize = a.cmd_root(&lead_step).ok_or_else(|| refuse(format!("no {lead_step} action to lead with")))?;
        lead.extend(tuned_copy(a, step, &[], &format!("{seed} lead"))?);
    }
    let hop: Option<Hop> = match hop_root {
        Some(el) => {
            let node: usize = tuned_copy(a, el, &tune, &format!("{seed} hop step"))?
                .ok_or_else(|| refuse(format!("{hop_step} lacks a property named in hop_tune {hop_tune:?}")))?;
            Some(Hop { node, fire_at, fire_on_as: &fire_on_as, prepare_on_fire })
        }
        None => None,
    };
    let spin: Option<Spin> = (spin_revolutions > 0.0).then_some(Spin { revolutions: spin_revolutions, command: &spin_as, end_command, partial: &spin_partial, rate: spin_as_rate });
    let shot: Shot = Shot { slot: &slot, bone: &bone, muzzle_y, muzzle_z, lead, charge, charge_as: &charge_as, charge_pulses, charge_as_seq: &charge_as_seq, charge_fx: &charge_fx, charge_fx_pulse, face_frames, face_bone: &face_bone, face_on_surface, speed, follow, recovery, recover_as: &recover_as, split_recover: !recover_verb.is_empty(), aim_from_actor, reset_form, hop, spin };
    let state: usize = build(a, &seed, &shot)?;
    add_command(a, &command, state, &format!("{seed} cmd"))?;
    let cool_info: Option<(i32, String)> = if !recover_verb.is_empty() {
        let vid: i32 = super::feints::verb_id(&recover_verb).ok_or_else(|| refuse(format!("Unsupported recover_verb {recover_verb:?}")))?;
        let rvar: String = format!("{variation}Cool");
        let rcmd: String = format!("{recover_verb}:{rvar}");
        if a.cmd_root(&rcmd).is_some() {
            return Err(refuse(format!("{rcmd} already exists in ActionRoot")).into());
        }
        let open: usize = pose(a, &format!("{seed} opening"), recovery, &recover_as)?;
        let rentry: usize = hook::sequence(a, &format!("{seed} cool seq"), &[open])?;
        add_command(a, &rcmd, rentry, &format!("{seed} cool cmd"))?;
        Some((vid, rvar))
    } else {
        None
    };
    if in_action_root {
        dispatch_in_root(a, &trigger, &format!("{seed} root"), &[state], chance, min_dist)?;
        return Ok(());
    }
    let specs: Vec<(String, i32, f32)> = vec![(variation.clone(), 0, 1.0)];
    let guard: Option<(&str, bool)> = (!require_bool.is_empty()).then_some((require_bool.as_str(), require_value));
    if !patch_dispatch(es, rf, n, st, &trigger, &variation, &specs, chance, None, false, guard, min_dist)? {
        return Err(refuse(format!("LandBattle has no {trigger} invoke or ActionVerbContainerSelector entry")).into());
    }
    if let Some((vid, ref rvar)) = cool_info
        && !super::spin::chain_land_battle_verbs(st, &path, &variation, &seed, &[], &[(vid, rvar.as_str())])?
    {
        return Err(refuse(format!("Could not wire {recover_verb}:{rvar} after {command} in LandBattle")).into());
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
        let es: Vec<Entry> = pack_of(rf, "Enemy_Dinolfos");
        let mut values: Vec<(String, J)> = vec![
            ("trigger".to_string(), J::from("RushAttack")),
            ("variation".to_string(), J::from("Breath")),
            ("bone".to_string(), J::from("Chin")),
            ("charge".to_string(), J::Int(40)),
            ("charge_as".to_string(), J::from("Uproar")),
        ];
        values.extend(extra.iter().map(|(k, v)| (k.to_string(), J::Int(*v))));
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

    fn vec3_of(x: f32, y: f32, z: f32) -> Vec<u8> {
        [x, y, z].iter().flat_map(|v| v.to_le_bytes()).collect()
    }

    fn input_at(a: &Ainb, i: usize, k: usize, name: &str) -> crate::ainb::Input {
        a.input(k, a.find_in(i, k, name).unwrap()).unwrap()
    }

    fn check_muzzle(a: &Ainb, shot: usize, up: f32, ahead: f32) {
        let prep: usize = a.find_els(PREPARE).into_iter().find(|i| input_at(a, *i, VEC3, "PreparePos").val == vec3_of(0.0, up, ahead)).unwrap();
        let (seq, _): (usize, usize) = a.parent_of(shot).unwrap();
        assert!(kids(a, seq).into_iter().any(|step| kids(a, step).contains(&prep)));
        let vel: usize = input_at(a, shot, VEC3, "InitVel").src as usize;
        let dir: usize = input_at(a, vel, VEC3, "Vector").src as usize;
        let raised: usize = input_at(a, dir, VEC3, "StartPosition").src as usize;
        assert_eq!(a.el_name(raised), "QueryMathAddVector3f", "the aim starts where the shot does");
        assert_eq!(input_at(a, raised, VEC3, "InputB").val, vec3_of(0.0, up, 0.0));
        let split: usize = input_at(a, raised, VEC3, "InputA").src as usize;
        assert_eq!(a.el_name(split), "QueryMathMtx34fToVec3fMat33f");
    }

    fn enhanced_tektite(enemy: &str) -> Recipe {
        let r: Recipe = crate::custom_enemies::shipped_in_place().unwrap().into_iter().find(|r| r.enemy == enemy).unwrap();
        r.resolve_layers(None, true, false, &[]).unwrap()
    }

    #[test]
    fn feat_tektite_spits_with_a_glow_and_two_charge_turns() {
        let Some(mut rf) = romfs() else { return };
        for (enemy, command, key, slots) in [("Enemy_Tektite_Red", "Run:FireSpit", "OotrrChargeFire", 2usize), ("Enemy_Tektite_Blue", "Run:FrostSpit", "OotrrChargeIce", 1)] {
            let es: Vec<Entry> = pack_of(&mut rf, enemy);
            let ap: Applied = apply_recipe(&es, &enhanced_tektite(enemy), &mut rf).unwrap();
            assert!(ap.notes.is_empty(), "{enemy}: {:?}", ap.notes);
            assert_eq!(ap.extra_packs.len(), slots, "{enemy}");
            let mut shots: usize = 0;
            for e in ap.entries.iter().filter(|e| ap.own.contains(&e.name) && e.name.ends_with(".ainb")) {
                let a: Ainb = Ainb::parse(&e.data).unwrap();
                let errs: Vec<String> = audit(&a);
                assert!(errs.is_empty(), "{enemy} {}: {errs:?}", e.name);
                let Some(state) = a.cmd_root(command) else { continue };
                shots += 1;
                let steps: Vec<usize> = kids(&a, kids(&a, state)[1]);
                assert_eq!(steps.len(), 4);
                let charge: Vec<usize> = kids(&a, steps[0]);
                assert_eq!(a.prop_f32(charge[0], "BaseFrameTime"), Some(100.0));
                let turns: Vec<usize> = kids(&a, charge[1]);
                assert_eq!(turns.len(), 2);
                for turn in turns {
                    let parts: Vec<usize> = kids(&a, turn);
                    assert_eq!(a.prop_f32(parts[0], "BaseFrameTime"), Some(50.0));
                    assert_eq!(a.prop_str(parts[1], "ASCommand"), Some("Finding"));
                    assert_eq!(a.prop_bool(parts[1], "IsIgnoreSameCommand"), Some(false), "each turn must restart the clip");
                }
                check_muzzle(&a, steps[1], 0.85, 0.8);
                let follow: Vec<usize> = kids(&a, steps[2]);
                assert_eq!(a.prop_f32(follow[0], "BaseFrameTime"), Some(50.0));
                let lit: Vec<usize> = a.find_els(fx::EMIT).into_iter().filter(|i| a.in_str(*i, "XLinkKeyName") == Some(key)).collect();
                let fades: Vec<usize> = a.find_els(fx::FADE).into_iter().filter(|i| a.in_str(*i, "KeyName") == Some(key)).collect();
                assert_eq!((lit.len(), fades.len()), (1, 2), "{enemy}");
                assert!(charge.contains(&lit[0]), "{enemy}: the glow starts with the charge");
                assert!(fades.iter().any(|i| follow.contains(i)), "{enemy}: the glow ends with the shot");
                let leave: Vec<usize> = kids(&a, kids(&a, state)[2]);
                assert!(fades.iter().any(|i| leave.contains(i)), "{enemy}: an interrupt ends the glow");
            }
            assert_eq!(shots, 1, "{enemy}");
        }
    }

    #[test]
    fn feat_tektite_glow_and_keese_ward_share_one_effect_file() {
        use crate::rsizetable::Rst;
        use crate::staging::Out;
        let Some(mut rf) = romfs() else { return };
        let rst: Rst = crate::rsizetable::load(&mut rf).unwrap();
        let recipes: Vec<Recipe> = ["Enemy_Tektite_Red", "Enemy_Keese", "Enemy_Tektite_Blue"].map(enhanced_tektite).to_vec();
        let made: pk::Made = crate::fight::apply::stage_many(&mut rf, &|_| None, &rst, &recipes.iter().collect::<Vec<&Recipe>>()).unwrap().0;
        let raw_of = |rf: &mut Romfs, p: &str| -> Vec<u8> {
            let found: Vec<&Out> = made.outs.iter().filter(|o| o.path == p).collect();
            assert_eq!(found.len(), 1, "{p}");
            rf.zs.decompress(&found[0].z).unwrap()
        };
        let link: Link = Link::parse(&raw_of(&mut rf, elink::FILE)).unwrap();
        for (user, key) in [("Enemy_Tektite_Red", "OotrrChargeFire"), ("Enemy_Tektite_Blue", "OotrrChargeIce"), ("Enemy_Keese", fx::WARD_GLOW_KEY)] {
            assert!(link.find_key(link.user(user).unwrap(), key).is_some(), "{user} lost {key}");
        }
        let info: By = By::parse(&raw_of(&mut rf, fx::EFFECT_INFO)).unwrap();
        let loaded: Vec<&str> = info.root.get("StaticEsetb").and_then(Nd::as_arr).unwrap().iter().filter_map(Nd::as_str).collect();
        for bundle in ["Twinrova_Bullet_FireBullet", "Twinrova_Bullet_IceBullet", fx::WHITE_FLAME.bundle] {
            assert!(loaded.contains(&bundle), "{bundle} is not kept loaded");
        }
        let sources: Vec<String> = crate::custom_enemies::donor_sources();
        for p in [elink::FILE, fx::EFFECT_INFO, &fx::bundle_of("Twinrova_Bullet_FireBullet"), &fx::bundle_of("Twinrova_Bullet_IceBullet")] {
            assert!(sources.iter().any(|s| s == p), "{p} is not a required file");
        }
    }

    #[test]
    fn feat_projectile_charge_glow_and_repeats_refuse_what_they_cannot_show() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack_of(&mut rf, "Enemy_Dinolfos");
        let ice: &str = "Twinrova_Bullet_IceBullet";
        let orb: &str = "Enm_Twinrova_IceBullet_Wait_01";
        let cases: Vec<(Vec<(&str, J)>, &str)> = vec![
            (vec![("elink_user", J::from(ice)), ("charge_fx_asset", J::from(orb))], "needs charge_fx and elink_user"),
            (vec![("charge_fx", J::from("OotrrTest")), ("charge_fx_asset", J::from(orb))], "needs charge_fx and elink_user"),
            (vec![("charge_fx", J::from("OotrrTest")), ("elink_user", J::from(ice)), ("charge_fx_asset", J::from("Enm_Twinrova_FireBullet_Wait_01"))], "plays no effect named"),
            (vec![("charge_fx", J::from(fx::KEY)), ("elink_user", J::from(ice)), ("charge_fx_asset", J::from(orb))], "needs a new charge_fx key"),
            (vec![("charge_fx", J::from("OotrrTest"))], "has no key"),
            (vec![("charge_pulses", J::Int(9))], "Use 1 to 8 for charge_pulses"),
            (vec![("charge_pulses", J::Int(4))], "Use 1 to 8 for charge_pulses"),
            (vec![("charge_pulses", J::Int(2)), ("charge_as_seq", J::Arr(vec![J::from("Uproar:20")]))], "cannot be combined with charge_as_seq"),
        ];
        for (extra, why) in cases {
            let mut values: Vec<(String, J)> = vec![
                ("trigger".to_string(), J::from("RushAttack")),
                ("variation".to_string(), J::from("Breath")),
                ("bone".to_string(), J::from("Chin")),
                ("charge".to_string(), J::Int(40)),
                ("charge_as".to_string(), J::from("Uproar")),
            ];
            values.extend(extra.into_iter().map(|(k, v)| (k.to_string(), v)));
            let ch: Change = Change::Behavior { id: "breath".to_string(), card: CARD.id.to_string(), values };
            match apply_recipe(&es, &recipe_v2("Enemy_Dinolfos", "Enemy_Dinolfos", vec![ch]), &mut rf) {
                Err(Fail::Refused(e)) => assert!(e.text.contains(why), "{why}: {}", e.text),
                _ => panic!("{why} was not refused"),
            }
        }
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

    const GLOW: &str = fx::KEY;

    fn dinolfos_charge(rf: &mut Romfs, extra: &[(&str, J)]) -> Result<Applied, Fail> {
        let es: Vec<Entry> = pack_of(rf, "Enemy_Dinolfos");
        let mut values: Vec<(String, J)> = vec![
            ("trigger".to_string(), J::from("RushAttack")),
            ("variation".to_string(), J::from("Breath")),
            ("bone".to_string(), J::from("Chin")),
            ("charge".to_string(), J::Int(60)),
            ("charge_as".to_string(), J::from("Uproar")),
        ];
        values.retain(|(k, _)| !extra.iter().any(|(e, _)| e == k));
        values.extend(extra.iter().map(|(k, v)| (k.to_string(), v.clone())));
        let ch: Change = Change::Behavior { id: "breath".to_string(), card: CARD.id.to_string(), values };
        apply_recipe(&es, &recipe_v2("Enemy_Dinolfos", "Enemy_Dinolfos", vec![ch]), rf)
    }

    fn beats(list: &[&str]) -> J {
        J::Arr(list.iter().map(|s| J::from(*s)).collect())
    }

    #[test]
    fn feat_projectile_charge_as_seq_plays_each_beat_and_holds_the_last() {
        let Some(mut rf) = romfs() else { return };
        let ap: Applied = dinolfos_charge(&mut rf, &[("charge_as_seq", beats(&["Uproar:22", "BackStep:18"])), ("follow", J::Int(12))]).unwrap();
        let (a, steps): (Ainb, Vec<usize>) = breath_steps(&ap);
        let charge: Vec<usize> = kids(&a, steps[0]);
        assert_eq!(a.prop_f32(charge[0], "BaseFrameTime"), Some(60.0));
        let run: Vec<usize> = kids(&a, charge[1]);
        assert_eq!(run.len(), 3);
        for (beat, frames, name) in [(run[0], 22.0, "Uproar"), (run[1], 18.0, "BackStep")] {
            let parts: Vec<usize> = kids(&a, beat);
            assert_eq!((a.prop_f32(parts[0], "BaseFrameTime"), a.prop_str(parts[1], "ASCommand")), (Some(frames), Some(name)));
        }
        assert_eq!(a.el_name(run[2]), IDLE, "beats shorter than the charge must not end it early");
        assert_eq!(a.prop_str(kids(&a, steps[2])[1], "ASCommand"), Some("Uproar"), "the follow-through plays Charge AS command");
    }

    #[test]
    fn feat_projectile_charge_fx_pulse_repeats_the_glow_until_the_shot() {
        let Some(mut rf) = romfs() else { return };
        let ap: Applied = dinolfos_charge(&mut rf, &[("charge_fx", J::from(GLOW)), ("charge_fx_pulse", J::Int(14))]).unwrap();
        let (a, steps): (Ainb, Vec<usize>) = breath_steps(&ap);
        let glow: usize = *kids(&a, steps[0]).last().unwrap();
        assert_eq!(a.prop_bool(glow, "IsLoop"), Some(true));
        let parts: Vec<usize> = kids(&a, glow);
        assert_eq!((a.el_name(parts[0]), a.in_str(parts[0], "KeyName")), (fx::FADE, Some(GLOW)));
        assert_eq!((a.el_name(parts[1]), a.in_str(parts[1], "XLinkKeyName")), (fx::EMIT, Some(GLOW)));
        assert_eq!(a.prop_f32(parts[2], "BaseFrameTime"), Some(14.0));
        assert_eq!(a.find_els(fx::FADE).into_iter().filter(|&i| a.in_str(i, "KeyName") == Some(GLOW)).count(), 3);

        let once: Applied = dinolfos_charge(&mut rf, &[("charge_fx", J::from(GLOW)), ("charge_fx_pulse", J::Int(0))]).unwrap();
        let (a, steps): (Ainb, Vec<usize>) = breath_steps(&once);
        assert_eq!(a.el_name(*kids(&a, steps[0]).last().unwrap()), fx::EMIT);
    }

    #[test]
    fn feat_projectile_charge_visuals_default_to_the_plain_charge_and_refuse_bad_values() {
        let Some(mut rf) = romfs() else { return };
        let plain: Applied = dinolfos_charge(&mut rf, &[]).unwrap();
        let spelled: Applied = dinolfos_charge(&mut rf, &[("charge_as_seq", beats(&[])), ("charge_fx_pulse", J::Int(0))]).unwrap();
        assert_eq!(plain.entries.len(), spelled.entries.len());
        for (x, y) in plain.entries.iter().zip(&spelled.entries) {
            assert_eq!((&x.name, &x.data), (&y.name, &y.data));
        }
        let hop: [(&str, J); 2] = [("hop_step", J::from("BasicAttack")), ("fire_at", J::Int(20))];
        let cases: Vec<(Vec<(&str, J)>, &str)> = vec![
            (vec![("charge_as_seq", beats(&["Uproar"]))], "<ASCommand>:<1 to 120>"),
            (vec![("charge_as_seq", beats(&[":20"]))], "<ASCommand>:<1 to 120>"),
            (vec![("charge_as_seq", beats(&["Uproar:0"]))], "<ASCommand>:<1 to 120>"),
            (vec![("charge_as_seq", beats(&["Uproar:121"]))], "<ASCommand>:<1 to 120>"),
            (vec![("charge_fx", J::from(GLOW)), ("charge_fx_pulse", J::Int(-1))], "0 to 120"),
            (vec![("charge_fx", J::from(GLOW)), ("charge_fx_pulse", J::Int(121))], "0 to 120"),
            (vec![("charge_fx_pulse", J::Int(10))], "needs a charge_fx"),
            (hop.iter().cloned().chain([("charge_as_seq", beats(&["Uproar:20"]))]).collect(), "cannot be combined with charge_as_seq"),
        ];
        for (extra, why) in cases {
            let Err(Fail::Refused(r)) = dinolfos_charge(&mut rf, &extra) else { panic!("{extra:?} was not refused") };
            assert!(r.text.contains(why), "{extra:?}: {}", r.text);
        }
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

    const WALK: &str = "AI/Amos.action.walk.module.ainb";
    const JUMP: &str = "Amos.action.walk.module";
    const FACE: &str = "ExecutePhysicsSetForwardDir";
    const ARMOS: &[(&str, &str)] = &[
        ("Enemy_Amos", include_str!("../../../../../../data/behaviors/Enemy_Amos.json")),
        ("Enemy_Amos_AlwaysRespawn", include_str!("../../../../../../data/behaviors/Enemy_Amos_AlwaysRespawn.json")),
    ];

    fn armos_root(ap: &Applied) -> Ainb {
        let mut found: Option<Ainb> = None;
        for e in ap.entries.iter().filter(|e| e.name.ends_with(".ainb")) {
            let a: Ainb = Ainb::parse(&e.data).unwrap();
            let errs: Vec<String> = audit(&a);
            assert!(errs.is_empty(), "{}: {errs:?}", e.name);
            if a.cmd_root("BasicAttack:QuakeSlam").is_some() {
                assert!(found.is_none(), "{}", e.name);
                found = Some(a);
            }
        }
        found.unwrap()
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
    fn feat_armos_recipes_build_quake_recoil_and_sky_moves_without_a_slide() {
        let Some(mut rf) = romfs() else { return };
        for &(enemy, text) in ARMOS {
            let raw: Recipe = crate::fight::recipe::parse(text).unwrap();
            assert_eq!((raw.enemy.as_str(), raw.base.as_str()), (enemy, enemy));
            let r: Recipe = raw.resolve_layers(None, true, false, &[]).unwrap();
            let es: Vec<Entry> = pack_of(&mut rf, enemy);
            let ap: Applied = apply_recipe(&es, &r, &mut rf).unwrap();
            assert!(ap.notes.is_empty(), "{enemy}: {:?}", ap.notes);
            let packs: Vec<&str> = ap.extra_packs.iter().map(|p| p.actor.as_str()).collect();
            assert_eq!(packs, vec![format!("Enemy_MoblinClub_ShockWave_{enemy}_Ootrr")]);
            let a: Ainb = armos_root(&ap);
            for cmd in ["SkyCombo", "RecoilSlam", "QuakeSlam"] {
                assert!(a.cmd_root(&format!("BasicAttack:{cmd}")).is_some(), "{enemy} {cmd}");
            }
            assert!(a.find_els(FACE).is_empty(), "{enemy}");

            let state: usize = a.cmd_root("BasicAttack:QuakeSlam").unwrap();
            let steps: Vec<usize> = kids(&a, kids(&a, state)[1]);
            assert_eq!(steps.len(), 3, "{enemy}");
            assert_wake_cue(&a, steps[0]);
            let hop: Vec<usize> = kids(&a, steps[1]);
            assert_eq!(hop.len(), 2, "{enemy}");
            let slam: usize = module_call(&a, hop[0]);
            assert_eq!(a.el_name(slam), JUMP, "the hop must be the plain slam and not the dispatch gate");
            assert_eq!(a.prop_f32(slam, "CurvePlayFrame"), Some(42.0));
            assert_eq!(a.prop_f32(slam, "JumpBaseHeight"), Some(1.7));
            let fire: Vec<usize> = kids(&a, hop[1]);
            assert_eq!(fire.len(), 4, "{enemy}");
            assert_landing(&a, fire[0], 10.0);
            assert_eq!(a.el_name(fire[1]), PREPARE);
            assert_eq!(a.prop_bool(fire[1], "IsSuccessOnPrepare"), Some(true));
            assert_eq!(a.el_name(fire[2]), SHOOT);
            assert_eq!(a.find_els(SHOOT), vec![fire[2]]);
            assert_eq!(a.el_name(fire[3]), IDLE, "the fire branch must stay busy or it ends the hop early");

            let sky: Vec<usize> = kids(&a, a.cmd_root("BasicAttack:SkyCombo").unwrap());
            assert_eq!(sky.len(), 5, "{enemy}");
            assert_wake_cue(&a, sky[0]);
            let recoil: Vec<usize> = kids(&a, a.cmd_root("BasicAttack:RecoilSlam").unwrap());
            assert_eq!(recoil.len(), 5, "{enemy}");
            assert_wake_cue(&a, recoil[0]);
            assert_eq!(a.find_els("OneShotASPlay").into_iter().filter(|&i| a.prop_str(i, "ASCommand") == Some("MaterialAnim_Awake")).count(), 4, "{enemy}");
            let clone: String = format!("{AI_DIR}{}.ainb", a.el_name(module_call(&a, recoil[1])));
            assert_ne!(clone, WALK);
            assert!(files(&a).contains(&file(&clone)), "{enemy}");
            let reversed: &Entry = ap.entries.iter().find(|e| e.name == clone).unwrap();
            assert_eq!(move_distances(&Ainb::parse(&reversed.data).unwrap()), vec![-0.7]);
            assert_eq!(a.el_name(module_call(&a, recoil[3])), JUMP);
            let vanilla: &Entry = es.iter().find(|e| e.name == WALK).unwrap();
            let kept: &Entry = ap.entries.iter().find(|e| e.name == WALK).unwrap();
            assert_eq!(kept.data, vanilla.data, "{enemy}");
            let flee: String = format!("{AI_DIR}{}.ainb", a.el_name(module_call(&a, kids(&a, a.cmd_root("BasicAttack:BombFlee").unwrap())[0])));
            for e in ap.entries.iter().filter(|e| e.name != clone && e.name != flee && e.name.ends_with(".ainb")) {
                assert!(move_distances(&Ainb::parse(&e.data).unwrap()).iter().all(|d| *d >= 0.0), "{}", e.name);
            }
        }
    }

    fn assert_wake_cue(a: &Ainb, step: usize) {
        let parts: Vec<usize> = kids(a, step);
        assert_eq!(parts.len(), 2);
        let body: Vec<usize> = kids(a, parts[0]);
        assert_eq!(a.prop_f32(body[0], "BaseFrameTime"), Some(14.0));
        assert_eq!(a.prop_str(body[1], "ASCommand"), Some("Wait"));
        assert_cue_play(a, parts[1]);
    }

    fn source(a: &Ainb, el: usize, k: usize, name: &str) -> usize {
        usize::try_from(a.input(k, a.find_in(el, k, name).unwrap()).unwrap().src).unwrap()
    }

    fn number(a: &Ainb, el: usize, name: &str) -> f32 {
        let v: Vec<u8> = a.input(2, a.find_in(el, 2, name).unwrap()).unwrap().val;
        f32::from_le_bytes([v[0], v[1], v[2], v[3]])
    }

    fn gate(a: &Ainb, el: usize) -> (usize, usize, usize) {
        assert_eq!(a.el_type(el), hook::SWITCH);
        assert_eq!(a.prop_bool(el, "IsNoSelectWhenChildBusy"), Some(true), "a gate must not change its mind during a move");
        let branches: Vec<usize> = kids(a, el);
        assert_eq!(branches.len(), 2);
        (source(a, el, BOOL, "Input"), branches[0], branches[1])
    }

    #[test]
    fn feat_armos_tactics_gates_bomb_flee_then_long_jump_then_the_random_pool() {
        let Some(mut rf) = romfs() else { return };
        for &(enemy, text) in ARMOS {
            let r: Recipe = crate::fight::recipe::parse(text).unwrap().resolve_layers(None, true, false, &[]).unwrap();
            let es: Vec<Entry> = pack_of(&mut rf, enemy);
            let ap: Applied = apply_recipe(&es, &r, &mut rf).unwrap();
            let a: Ainb = armos_root(&ap);
            let root = |cmd: &str| -> usize { a.cmd_root(&format!("BasicAttack:{cmd}")).unwrap() };
            let own = |call: usize| -> Ainb {
                let path: String = format!("{AI_DIR}{}.ainb", a.el_name(call));
                assert!(files(&a).contains(&file(&path)), "{path}");
                assert!(ap.own.contains(&path), "{path}");
                Ainb::parse(&find_entry(&ap.entries, &path).unwrap().data).unwrap()
            };

            let (scared, flee, rest): (usize, usize, usize) = gate(&a, a.cmd_root("BasicAttack").unwrap());
            assert_eq!(flee, root("BombFlee"), "{enemy}: the bomb check comes first");
            let (far, jump, mut pool): (usize, usize, usize) = gate(&a, rest);
            assert_eq!(jump, root("LongJump"), "{enemy}: the distance check comes second");
            for (cmd, chance) in [("QuakeSlam", 0.3), ("RecoilSlam", 0.3), ("SkyCombo", 0.4)] {
                let (roll, hit, miss): (usize, usize, usize) = gate(&a, pool);
                assert_eq!(hit, root(cmd), "{enemy} {cmd}");
                assert!((number(&a, roll, "TrueProbability") - chance).abs() < 1e-6, "{enemy} {cmd}");
                pool = miss;
            }
            let vanilla: Ainb = Ainb::parse(&find_entry(&es, "AI/Enemy_Amos.action.root.ainb").unwrap().data).unwrap();
            assert_eq!(pool, vanilla.cmd_root("BasicAttack").unwrap(), "{enemy}: the plain hop is what is left");

            let bomb: usize = source(&a, scared, BOOL, "ValueA");
            let roll: usize = source(&a, scared, BOOL, "ValueB");
            assert_eq!(a.prop_bool(roll, "OutputOnlyOnEnter"), Some(true));
            assert_eq!(number(&a, roll, "TrueProbability"), 0.5);
            let sight: Ainb = own(bomb);
            let angle: usize = sight.find_els("QueryPerceptionFilterConditionAngle")[0];
            assert_eq!(number(&sight, angle, "AngleDeg"), 180.0);
            assert_eq!(sight.in_s32(sight.find_els("QueryPerceptionMakePerceiveDataList")[0], "PerceptionSenseType"), Some(1));
            assert_eq!(sight.in_str(sight.find_els("QueryPerceptionFilterConditionIActorTag")[0], "Tag"), Some("Bomb"));
            let report: usize = (0..sight.els.len()).find(|&i| sight.prop_str(i, "Name") == Some("IsPercepted")).unwrap();
            let threat: usize = source(&sight, report, BOOL, "IsValid");
            assert_eq!(sight.el_name(source(&sight, threat, BOOL, "ValueA")), "QueryPerceptionFilter");
            let near: usize = source(&sight, threat, BOOL, "ValueB");
            assert_eq!(number(&sight, near, "F32Base"), 4.5);
            let range: usize = source(&sight, near, 2, "F32");
            assert_eq!(sight.el_name(source(&sight, range, VEC3, "TargetPosition")), "QueryGetPositionFromPerceptionData");
            let output: usize = (0..sight.els.len()).find(|&i| sight.prop_str(i, "Name") == Some("BombDirection")).unwrap();
            let pick: usize = source(&sight, output, VEC3, "Vector");
            assert_eq!(source(&sight, pick, VEC3, "A"), range);

            assert_eq!(number(&a, far, "F32"), 3.5);
            let reach: usize = source(&a, far, 2, "F32Base");
            assert_eq!(a.el_name(source(&a, reach, VEC3, "TargetPosition")), "QueryTargetGetTargetInfoActor");

            let steps: Vec<usize> = kids(&a, jump);
            assert_eq!(steps.len(), 3, "{enemy}");
            assert_wake_cue(&a, steps[0]);
            let leap: usize = module_call(&a, steps[1]);
            assert_eq!((a.prop_f32(leap, "CurvePlayFrame"), a.prop_f32(leap, "JumpBaseHeight")), (Some(34.0), Some(1.1)));
            assert_eq!(move_distances(&own(leap)), vec![4.0]);
            assert_eq!(a.prop_f32(kids(&a, steps[2])[0], "BaseFrameTime"), Some(48.0));

            let steps: Vec<usize> = kids(&a, flee);
            assert_eq!(steps.len(), 2, "{enemy}");
            let back: usize = module_call(&a, steps[0]);
            assert_eq!((a.prop_f32(back, "CurvePlayFrame"), a.prop_f32(back, "JumpBaseHeight")), (Some(24.0), Some(0.7)));
            assert_eq!(a.prop_f32(kids(&a, steps[1])[0], "BaseFrameTime"), Some(12.0));
            let hop: Ainb = own(back);
            assert_eq!(move_distances(&hop), vec![-2.2]);
            let drive: usize = hop.find_els("ExecuteAmosJumpAction.module")[0];
            assert_eq!(hop.input(BOOL, hop.find_in(drive, BOOL, "IsOverwriteTargetDir").unwrap()).unwrap().val, hook::flag(true));
            let steer: usize = source(&hop, drive, VEC3, "OverwriteTargetDir");
            assert_eq!(hop.el_name(steer), a.el_name(bomb), "the hop and the gate must watch the same bomb");
            assert!(files(&hop).contains(&format!("{}.ainb", a.el_name(bomb)).as_str()));
        }
        assert!(crate::custom_enemies::donor_sources().contains(&pk::pack_of("Enemy_MiddleBoss_DarkLink")));
    }

    #[test]
    fn feat_armos_tactics_refuses_bad_values_and_a_second_card() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack_of(&mut rf, "Enemy_Amos");
        let named = |id: &str, values: Vec<(String, J)>| -> Change { Change::Behavior { id: id.to_string(), card: "armos_tactics".to_string(), values } };
        let card = |values: Vec<(String, J)>| -> Change { named("tactics", values) };
        for (key, v, why) in [
            ("long_jump_dist", J::Num(0.5), "long_jump_dist"),
            ("long_jump_frames", J::Int(91), "long_jump_frames"),
            ("bomb_flee_chance", J::Int(101), "bomb_flee_chance"),
            ("bomb_flee_dist", J::Num(-2.2), "bomb_flee_dist"),
            ("lead_frames", J::Int(61), "0 to 60"),
            ("trigger", J::from("Missing"), "no Missing action"),
            ("trigger", J::from("Wait"), "hop"),
        ] {
            match apply_recipe(&es, &recipe_v2("Enemy_Amos", "Enemy_Amos", vec![card(vec![(key.to_string(), v)])]), &mut rf) {
                Err(Fail::Refused(e)) => assert!(e.text.contains(why), "{key}: {}", e.text),
                Err(_) => panic!("{key} failed without a refusal"),
                Ok(_) => panic!("{key} was accepted"),
            }
        }
        let twice: String = apply_recipe(&es, &recipe_v2("Enemy_Amos", "Enemy_Amos", vec![card(Vec::new()), named("again", Vec::new())]), &mut rf).err().unwrap().to_string();
        assert!(twice.contains("already exists"), "{twice}");
    }

    #[test]
    fn feat_both_armos_recipes_hold_the_same_values() {
        let plain: String = ARMOS[1].1.replace("Enemy_Amos_AlwaysRespawn", "Enemy_Amos");
        assert_eq!(ARMOS[0].1, plain);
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

    const OCTOROK: &str = "Enemy_Octorok";
    const ICE: &str = "Twinrova_Bullet_IceBullet";
    const FIREBALL: &str = "PoeHyrule_Bullet_FireBall";
    const IN_WATER: &str = "QueryPhysicsMainRigidBodyIsInWater";
    const REQUEST_DEATH: &str = "OneShotDeathRequestDeath";

    fn octorok_frost(rf: &mut Romfs, survive: Option<bool>) -> Applied {
        let es: Vec<Entry> = pack_of(rf, OCTOROK);
        let mut values: Vec<(String, J)> = vec![
            ("variation".to_string(), J::from("FrostSpit")),
            ("slot".to_string(), J::from("FrostSpit")),
            ("donor_projectile".to_string(), J::from(FIREBALL)),
            ("bone".to_string(), J::from("Lip")),
            ("charge_as".to_string(), J::from("Attack")),
            ("element".to_string(), J::from("ice")),
            ("elink_user".to_string(), J::from(ICE)),
        ];
        values.extend(survive.map(|v| ("survive_water".to_string(), J::Bool(v))));
        let ch: Change = Change::Behavior { id: "frost".to_string(), card: CARD.id.to_string(), values };
        apply_recipe(&es, &recipe_v2(OCTOROK, OCTOROK, vec![ch]), rf).unwrap()
    }

    fn assert_audited(entries: &[Entry]) {
        for e in entries.iter().filter(|e| e.name.ends_with(".ainb")) {
            let a: Ainb = Ainb::parse(&e.data).unwrap();
            assert!(audit(&a).is_empty(), "{}: {:?}", e.name, audit(&a));
            assert_eq!(a.write().unwrap(), e.data, "{}", e.name);
        }
    }

    fn projectile_brain(p: &crate::fight::apply::ExtraPack) -> (String, Ainb) {
        let info: String = refd_opt(&p.entries, &pk::actor_file(&p.actor), "Components/AIInfoRef").unwrap();
        let path: String = crate::fight::apply::ain_ref_opt(&p.entries, &info, "RootAIRef").unwrap();
        let a: Ainb = Ainb::parse(&find_entry(&p.entries, &path).unwrap().data).unwrap();
        (path, a)
    }

    fn death_switch(a: &Ainb) -> usize {
        let &[death] = a.find_els(REQUEST_DEATH).as_slice() else { panic!("expected one death request") };
        let &[(gate, _)] = a.parents_of(death).as_slice() else { panic!("expected one way to the death request") };
        gate
    }

    #[test]
    fn feat_survive_water_cuts_the_water_death_and_the_buoyancy_of_the_clone() {
        let Some(mut rf) = romfs() else { return };
        let ap: Applied = octorok_frost(&mut rf, Some(true));
        assert_audited(&ap.entries);
        let [ball]: &[crate::fight::apply::ExtraPack] = ap.extra_packs.as_slice() else { panic!("expected one projectile") };
        assert_audited(&ball.entries);
        for e in &ball.base {
            assert_eq!(find_entry(&ball.entries, &e.name).unwrap().data, e.data, "{} changed", e.name);
        }
        let (path, a): (String, Ainb) = projectile_brain(ball);
        assert_eq!(path, format!("AI/{}.root.ainb", ball.actor));
        assert_eq!(crate::ainb::title(&a), Some(format!("{}.root", ball.actor).as_str()));
        let gate: usize = death_switch(&a);
        let input: crate::ainb::Input = a.input(BOOL, a.find_in(gate, BOOL, "Input").unwrap()).unwrap();
        assert_eq!((input.src, input.val), (-1, vec![0; 4]));
        assert!(a.queries_listed(gate).is_empty());
        for w in a.find_els(IN_WATER) {
            assert!(a.parents_of(w).is_empty(), "the water check still feeds a node");
        }
        let physics: String = refd_opt(&ball.entries, &pk::actor_file(&ball.actor), "Components/PhysicsRef").unwrap();
        let set: String = refd_opt(&ball.entries, &physics, "ControllerSetPath").unwrap();
        let set: By = By::parse(&find_entry(&ball.entries, &set).unwrap().data).unwrap();
        let rows: &[Nd] = set.root.get("RigidBodyEntityNamePathAry").and_then(Nd::as_arr).unwrap();
        assert!(!rows.is_empty());
        for row in rows {
            let file: String = row.get("FilePath").and_then(Nd::as_str).and_then(crate::fight::apply::resolve_ref).unwrap();
            let body: By = By::parse(&find_entry(&ball.entries, &file).unwrap().data).unwrap();
            assert_eq!(body.root.get("BuoyancySettingMethod"), Some(&Nd::U32(murmur3_32(b"Disable", 0))), "{file}");
            assert_eq!(body.root.get("WaterFlowScale"), Some(&Nd::F32(0.0)), "{file}");
            assert_eq!(body.root.get("WaterResistanceScale"), Some(&Nd::F32(0.0)), "{file}");
        }
        let link: String = refd_opt(&ball.entries, &pk::actor_file(&ball.actor), "Components/ELinkRef").unwrap();
        let link: By = By::parse(&find_entry(&ball.entries, &link).unwrap().data).unwrap();
        assert_eq!(link.root.get("UserName").and_then(Nd::as_str), Some(ICE));
        let shoot: String = refd_opt(&ball.entries, &pk::actor_file(&ball.actor), "Components/ShootableRef").unwrap();
        assert_eq!(shoot, format!("Component/ShootableParam/{}.game__component__ShootableParam.bgyml", ball.actor));
        let shoot: By = By::parse(&find_entry(&ball.entries, &shoot).unwrap().data).unwrap();
        assert_eq!(shoot.root.get("StraightIsCheckWaterContact"), Some(&Nd::Bool(false)));
    }

    #[test]
    fn feat_survive_water_off_leaves_the_clone_as_it_was() {
        let Some(mut rf) = romfs() else { return };
        let plain: Applied = octorok_frost(&mut rf, None);
        let off: Applied = octorok_frost(&mut rf, Some(false));
        let on: Applied = octorok_frost(&mut rf, Some(true));
        let same = |x: &[Entry], y: &[Entry]| x.len() == y.len() && x.iter().zip(y).all(|(p, q)| p.name == q.name && p.data == q.data);
        assert!(same(&plain.entries, &off.entries));
        assert!(same(&plain.entries, &on.entries), "survive_water only touches the projectile");
        assert!(same(&plain.extra_packs[0].entries, &off.extra_packs[0].entries));
        let ball: &crate::fight::apply::ExtraPack = &plain.extra_packs[0];
        let (path, a): (String, Ainb) = projectile_brain(ball);
        assert_eq!(path, format!("AI/{FIREBALL}.root.ainb"));
        assert_eq!(a.queries_read(death_switch(&a)).len(), 1);
        let added: Vec<&str> = ball.entries.iter().map(|e| e.name.as_str()).filter(|n| !ball.base.iter().any(|b| b.name == *n)).collect();
        assert!(added.iter().all(|n| !n.starts_with("AI/") && !n.starts_with("Phive/") && !n.starts_with("Component/Physics/") && !n.starts_with("Component/ShootableParam/")), "{added:?}");
    }

    #[test]
    fn feat_aim_from_actor_uses_actor_position_instead_of_bone_matrix() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack_of(&mut rf, "Enemy_Scrub_Mad");
        let values: Vec<(String, J)> = vec![
            ("variation".to_string(), J::from("EmberSeed")),
            ("slot".to_string(), J::from("EmberSeed")),
            ("donor_projectile".to_string(), J::from(FIREBALL)),
            ("bone".to_string(), J::from("Skl_Root")),
            ("charge_as".to_string(), J::from("Attack")),
            ("in_action_root".to_string(), J::Bool(true)),
            ("aim_from_actor".to_string(), J::Bool(true)),
        ];
        let ch: Change = Change::Behavior { id: "ember".to_string(), card: CARD.id.to_string(), values };
        let ap: Applied = apply_recipe(&es, &recipe_v2("Enemy_Scrub_Mad", "Enemy_Scrub_Mad", vec![ch]), &mut rf).unwrap();
        assert_audited(&ap.entries);
        let root_p: &String = ap.own.iter().find(|p| p.ends_with(".action.root.ainb")).unwrap();
        let root: Ainb = Ainb::parse(&find_entry(&ap.entries, root_p).unwrap().data).unwrap();
        assert!(root.cmd_root("BasicAttack:EmberSeed").is_some());
        assert!(!root.find_els("QueryActorGetPosition").is_empty());
        assert!(root.find_els("QueryModelGetBoneMatrix34f").is_empty());
    }

    #[test]
    fn feat_muzzle_y_and_muzzle_z_write_prepare_pos_and_reject_out_of_range() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack_of(&mut rf, "Enemy_Scrub_Mad");
        let make = |my: f64, mz: f64| -> Recipe {
            let values: Vec<(String, J)> = vec![
                ("variation".to_string(), J::from("CinderSpit")),
                ("slot".to_string(), J::from("CinderSpit")),
                ("donor_projectile".to_string(), J::from(FIREBALL)),
                ("bone".to_string(), J::from("Skl_Root")),
                ("muzzle_y".to_string(), J::Num(my)),
                ("muzzle_z".to_string(), J::Num(mz)),
                ("charge_as".to_string(), J::from("Attack")),
                ("in_action_root".to_string(), J::Bool(true)),
            ];
            let ch: Change = Change::Behavior { id: "cinder".to_string(), card: CARD.id.to_string(), values };
            recipe_v2("Enemy_Scrub_Mad", "Enemy_Scrub_Mad", vec![ch])
        };
        let ap: Applied = apply_recipe(&es, &make(0.75, 0.5), &mut rf).unwrap();
        assert_audited(&ap.entries);
        let root_p: &String = ap.own.iter().find(|p| p.ends_with(".action.root.ainb")).unwrap();
        let root: Ainb = Ainb::parse(&find_entry(&ap.entries, root_p).unwrap().data).unwrap();
        let prep: usize = root.find_els(PREPARE)[0];
        let pos_in: usize = root.find_in(prep, VEC3, "PreparePos").unwrap();
        let mut want: Vec<u8> = Vec::with_capacity(12);
        want.extend_from_slice(&0f32.to_le_bytes());
        want.extend_from_slice(&0.75f32.to_le_bytes());
        want.extend_from_slice(&0.5f32.to_le_bytes());
        assert_eq!(root.input(VEC3, pos_in).unwrap().val, want);
        assert!(matches!(apply_recipe(&es, &make(6.0, 0.0), &mut rf), Err(Fail::Refused(_))));
    }

    fn shipped_octorok() -> Recipe {
        crate::custom_enemies::shipped_in_place().unwrap().into_iter().find(|r| r.enemy == OCTOROK).unwrap()
    }

    #[test]
    fn feat_octorok_moveset_changes_only_perception_when_enhanced_is_off() {
        let shipped: Recipe = shipped_octorok();
        assert_eq!(shipped.enhanced.len(), 5);
        let off: Recipe = crate::fight::recipe::Layers::enhanced(false).resolve(&shipped).unwrap();
        assert!(matches!(off.changes.as_slice(), [Change::Behavior { card, .. }] if card == "perception_tuning"));
    }

    fn beat(a: &Ainb, step: usize, attack: usize) -> String {
        if step == attack {
            return "attack".to_string();
        }
        if let Some(frames) = a.prop_f32(step, "BaseFrameTime") {
            return format!("wait {frames}");
        }
        let parts: Vec<usize> = kids(a, step);
        format!("{} {}", a.prop_str(parts[1], "ASCommand").unwrap(), a.prop_f32(parts[0], "BaseFrameTime").unwrap())
    }

    fn assert_odds(a: &Ainb, top: usize, want: &[(usize, f32)], plain: usize) {
        let mut cur: usize = top;
        let mut left: f32 = 1.0;
        for &(target, chance) in want {
            let (roll, hit, miss): (usize, usize, usize) = gate(a, cur);
            assert_eq!(hit, target);
            assert!((number(a, roll, "TrueProbability") - chance).abs() < 1e-6, "{target}");
            assert!(left * chance > 0.03, "{target} almost never comes up");
            left *= 1.0 - chance;
            cur = miss;
        }
        assert_eq!(cur, plain);
        assert!(left > 0.1, "the plain attack almost never comes up");
    }

    #[test]
    fn feat_octorok_moveset_reaches_every_move_from_its_fight_graph() {
        let Some(mut rf) = romfs() else { return };
        let r: Recipe = crate::fight::recipe::Layers::enhanced(true).resolve(&shipped_octorok()).unwrap();
        assert_eq!(r.changes.len(), 6);
        let es: Vec<Entry> = pack_of(&mut rf, OCTOROK);
        let ap: Applied = apply_recipe(&es, &r, &mut rf).unwrap();
        assert!(ap.notes.is_empty(), "{:?}", ap.notes);
        assert_audited(&ap.entries);
        for p in &ap.extra_packs {
            assert_audited(&p.entries);
        }
        let own = |tail: &str| -> Ainb {
            let e: &Entry = ap.entries.iter().find(|e| ap.own.contains(&e.name) && e.name.ends_with(tail)).unwrap();
            Ainb::parse(&e.data).unwrap()
        };
        let root: Ainb = own(".action.root.ainb");
        let fight: Ainb = own(".actionseq.root.ainb");
        let invokes: Vec<usize> = fight.find_els("ExecuteBSAInvokeActionVerbWithArgs");
        let mut found: Vec<usize> = Vec::new();
        for variation in ["", "DoubleSpit", "PumpFake", "DivePop", "DiveTwinSpit", "SlowCheekBluff"] {
            let command: String = if variation.is_empty() { "BasicAttack".to_string() } else { format!("BasicAttack:{variation}") };
            assert!(root.cmd_root(&command).is_some(), "{command}");
            let hits: Vec<usize> = invokes
                .iter()
                .copied()
                .filter(|&i| fight.in_s32(i, "ActionVerb") == Some(112) && fight.in_str(i, "ActionVerbVariation") == Some(variation))
                .collect();
            assert_eq!(hits.len(), 1, "{command}");
            assert!(!fight.parents_of(hits[0]).is_empty(), "{command} is unreachable");
            assert_eq!(fight.queries_listed(hits[0]), fight.queries_read(hits[0]), "{command}");
            found.push(hits[0]);
        }
        let top: usize = fight.parent_of(found[1]).unwrap().0;
        let odds: Vec<(usize, f32)> = found[1..].iter().copied().zip([0.28, 0.35, 0.45, 0.36, 0.38]).collect();
        assert_odds(&fight, top, &odds, found[0]);
        assert!(!fight.parents_of(top).is_empty());
        let plain: usize = root.cmd_root("BasicAttack").unwrap();
        let twin: Vec<String> = kids(&root, root.cmd_root("BasicAttack:DiveTwinSpit").unwrap()).into_iter().map(|i| beat(&root, i, plain)).collect();
        assert_eq!(twin, ["Down 67", "attack", "wait 10", "attack", "wait 54"]);
        let bluff: Vec<usize> = kids(&root, root.cmd_root("BasicAttack:SlowCheekBluff").unwrap());
        assert_eq!(bluff[0], plain);
        let timing: Vec<usize> = kids(&root, bluff[1]);
        assert_eq!(root.prop_f32(timing[0], "BaseFrameTime"), Some(6.0));
        let hold: Vec<usize> = kids(&root, timing[1]);
        assert_eq!(root.prop_f32(hold[0], "BaseFrameTime"), Some(54.0));
        assert_eq!(number(&root, hold[1], "ASRate"), 0.0);
        let commands: Vec<&str> = r
            .changes
            .iter()
            .filter_map(|c| match c {
                Change::Behavior { values, .. } => Some(values),
                _ => None,
            })
            .flatten()
            .flat_map(|(k, v)| match (k.as_str(), v) {
                ("tell_step", J::Str(s)) => vec![s.as_str()],
                ("steps", J::Arr(xs)) => xs.iter().filter_map(J::as_str).collect(),
                _ => Vec::new(),
            })
            .collect();
        assert_eq!(commands, ["BasicAttack"; 5], "GetUp and Sleep travel to the height of the attack target when an attack plays them");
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

    #[test]
    fn feat_projectile_attack_stacks_two_distinct_slots_and_delays_prepare_on_fire() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack_of(&mut rf, "Enemy_Tektite_Red");
        let bad: Change = Change::Behavior {
            id: "bad_prep".to_string(),
            card: CARD.id.to_string(),
            values: vec![
                ("variation".to_string(), J::from("BadPrep")),
                ("donor_actor".to_string(), J::from("Enemy_Poe_Hyrule")),
                ("donor_projectile".to_string(), J::from("PoeHyrule_Bullet_FireBall")),
                ("slot".to_string(), J::from("FireBall")),
                ("prepare_on_fire".to_string(), J::Bool(true)),
            ],
        };
        let bad_err: String = apply_recipe(&es, &recipe_v2("Enemy_Tektite_Red", "Enemy_Tektite_Red", vec![bad]), &mut rf).err().unwrap().to_string();
        assert!(bad_err.contains("prepare_on_fire need a hop_step"), "{bad_err}");

        let spit: Change = Change::Behavior {
            id: "spit".to_string(),
            card: CARD.id.to_string(),
            values: vec![
                ("trigger".to_string(), J::from("Run")),
                ("variation".to_string(), J::from("FireSpit")),
                ("donor_actor".to_string(), J::from("Enemy_Poe_Hyrule")),
                ("donor_projectile".to_string(), J::from("PoeHyrule_Bullet_FireBall")),
                ("slot".to_string(), J::from("FireBall")),
            ],
        };
        let slam: Change = Change::Behavior {
            id: "slam".to_string(),
            card: CARD.id.to_string(),
            values: vec![
                ("trigger".to_string(), J::from("Walk")),
                ("variation".to_string(), J::from("QuakeSlam")),
                ("donor_actor".to_string(), J::from("Enemy_Moblin_Club")),
                ("donor_projectile".to_string(), J::from("Enemy_MoblinClub_ShockWave")),
                ("slot".to_string(), J::from("ShockWave")),
                ("hop_step".to_string(), J::from("Run")),
                ("fire_at".to_string(), J::from(54)),
                ("prepare_on_fire".to_string(), J::Bool(true)),
            ],
        };
        let ap: Applied = apply_recipe(&es, &recipe_v2("Enemy_Tektite_Red", "Enemy_Tektite_Red", vec![spit, slam]), &mut rf).unwrap();
        assert!(ap.notes.is_empty(), "{:?}", ap.notes);
        assert_eq!(ap.extra_packs.len(), 2);
        let shooter_entry: &Entry = ap.entries.iter().find(|e| e.name.ends_with(".game__component__ShooterParam.bgyml")).unwrap();
        let shooter_by: By = By::parse(&shooter_entry.data).unwrap();
        let rows: &[Nd] = shooter_by.root.get("ShootableActorSettings").and_then(Nd::as_arr).unwrap();
        assert_eq!(rows.len(), 2);
        let mut saw_instant_prepare: bool = false;
        for e in &ap.entries {
            if !e.name.ends_with(".ainb") {
                continue;
            }
            let a: Ainb = Ainb::parse(&e.data).unwrap();
            let errs: Vec<String> = audit(&a);
            assert!(errs.is_empty(), "{}: {:?}", e.name, errs);
            for p in a.find_els(PREPARE) {
                if a.prop_bool(p, "IsSuccessOnPrepare") == Some(true) {
                    saw_instant_prepare = true;
                }
            }
        }
        assert!(saw_instant_prepare, "expected IsSuccessOnPrepare=true for prepare_on_fire");
    }

    fn assert_cue_play(a: &Ainb, play: usize) {
        assert_eq!(a.el_name(play), "OneShotASPlay");
        assert_eq!((a.prop_str(play, "ASCommand"), a.prop_str(play, "Partial")), (Some("MaterialAnim_Awake"), Some("MaterialAnim")));
        assert_eq!((a.prop_bool(play, "IsIgnoreSameCommand"), a.prop_bool(play, "ExecuteEveryFrame")), (Some(false), Some(false)));
        let shape = |i: usize| -> Vec<(usize, String)> { a.slots(i)[0].iter().map(|p| (p.k, p.name.to_string())).collect() };
        let vanilla: usize = a.find_els("OneShotASPlay").into_iter().find(|&i| a.prop_str(i, "ASCommand") == Some("MaterialAnim_Eye_Find_Lp")).unwrap();
        assert_eq!(shape(play), shape(vanilla), "the cue must have the fields of the game's own node");
    }

    fn assert_landing(a: &Ainb, moment: usize, guard: f32) {
        let parts: Vec<usize> = kids(a, moment);
        assert_eq!(parts.len(), 2);
        assert_eq!(a.prop_f32(parts[0], "BaseFrameTime"), Some(guard));
        assert_eq!(a.el_name(parts[1]), UNTIL);
        assert_eq!((a.prop_s32(parts[1], "FalseResult"), a.prop_s32(parts[1], "TrueResult")), (Some(0), Some(2)));
        let playing: usize = usize::try_from(a.input(BOOL, a.find_in(parts[1], BOOL, "Bool").unwrap()).unwrap().src).unwrap();
        assert_eq!(a.el_name(playing), "QueryASIsPlayingSame");
        assert_eq!((a.in_str(playing, "ASCommand"), a.in_s32(playing, "Slot")), (Some("BasicAttack_End"), Some(0)));
    }

    #[test]
    fn feat_empty_cue_and_fire_on_as_add_nothing() {
        let Some(mut rf) = romfs() else { return };
        let hop: Vec<(&str, J)> = vec![("bone", J::from("Skl_Root")), ("hop_step", J::from("BasicAttack")), ("fire_at", J::Int(20)), ("in_action_root", J::Bool(true))];
        let mut spelled: Vec<(&str, J)> = hop.clone();
        spelled.extend([("fire_on_as", J::from("")), ("lead_partial_as", J::from("")), ("lead_frames", J::Int(0))]);
        let chain: Vec<(&str, J)> = vec![("steps", J::Arr(vec![J::from("BasicAttack"), J::from("BasicAttack")])), ("lead_partial_as", J::from(""))];
        for (card, short, long) in [(CARD.id, hop, spelled), ("attack_chain", chain[..1].to_vec(), chain.clone())] {
            let before: Applied = armos_card(&mut rf, card, &short).unwrap();
            let after: Applied = armos_card(&mut rf, card, &long).unwrap();
            assert_eq!(before.entries.len(), after.entries.len(), "{card}");
            for (x, y) in before.entries.iter().zip(&after.entries) {
                assert_eq!((&x.name, &x.data), (&y.name, &y.data), "{card}");
            }
            let mut seen: usize = 0;
            for e in before.entries.iter().filter(|e| e.name.ends_with(".ainb")) {
                let a: Ainb = Ainb::parse(&e.data).unwrap();
                if a.cmd_root("BasicAttack:Test").is_none() {
                    continue;
                }
                seen += 1;
                assert!(!a.find_els("OneShotASPlay").into_iter().any(|i| a.prop_str(i, "ASCommand") == Some("MaterialAnim_Awake")), "{card}");
                assert!(!a.find_els("QueryASIsPlayingSame").into_iter().any(|i| a.in_str(i, "ASCommand") == Some("BasicAttack_End")), "{card}");
            }
            assert_eq!(seen, 1, "{card}");
        }
    }

    #[test]
    fn feat_spin_charge_defaults_to_the_plain_shot_and_refuses_bad_or_mixed_values() {
        let Some(mut rf) = romfs() else { return };
        let base: Vec<(&str, J)> = vec![("bone", J::from("Skl_Root")), ("charge", J::Int(60))];
        let with = |rf: &mut Romfs, extra: &[(&str, J)]| -> Result<Applied, Fail> {
            let mut values: Vec<(&str, J)> = base.clone();
            values.extend_from_slice(extra);
            armos_card(rf, CARD.id, &values)
        };
        let plain: Applied = with(&mut rf, &[]).unwrap();
        let spelled: [(&str, J); 5] = [("spin_revolutions", J::Num(0.0)), ("spin_as", J::from("")), ("spin_end_as", J::from("")), ("spin_partial", J::from("Leaf")), ("spin_as_rate", J::Num(1.0))];
        let same: Applied = with(&mut rf, &spelled).unwrap();
        assert_eq!(plain.entries.len(), same.entries.len());
        for (x, y) in plain.entries.iter().zip(&same.entries) {
            assert_eq!((&x.name, &x.data), (&y.name, &y.data));
        }

        let spun: Applied = with(&mut rf, &[("spin_revolutions", J::Num(2.0))]).unwrap();
        assert_audited(&spun.entries);
        let root: Ainb = spun
            .entries
            .iter()
            .filter(|e| e.name.ends_with(".ainb"))
            .map(|e| Ainb::parse(&e.data).unwrap())
            .find(|a| a.cmd_root("BasicAttack:Test").is_some())
            .unwrap();
        let state: Vec<usize> = kids(&root, root.cmd_root("BasicAttack:Test").unwrap());
        assert_eq!(root.el_name(kids(&root, state[0])[1]), SET_VELOCITY);
        let steps: Vec<usize> = kids(&root, state[1]);
        for spin in [kids(&root, steps[0])[2], kids(&root, steps[2])[1], kids(&root, state[2])[1]] {
            assert_eq!(root.el_name(spin), "ExecutePhysicsCctSetAngularVelocityMps");
        }

        let turning: [(&str, J); 3] = [("spin_revolutions", J::Num(2.0)), ("spin_as", J::from("Hit")), ("spin_as_rate", J::Num(2.0))];
        for (end, want) in [("", "Hit"), ("RootsRotate", "RootsRotate")] {
            let mut extra: Vec<(&str, J)> = turning.to_vec();
            extra.push(("spin_end_as", J::from(end)));
            let ended: Applied = with(&mut rf, &extra).unwrap();
            assert_audited(&ended.entries);
            let g: Ainb = ended
                .entries
                .iter()
                .filter(|e| e.name.ends_with(".ainb"))
                .map(|e| Ainb::parse(&e.data).unwrap())
                .find(|a| a.cmd_root("BasicAttack:Test").is_some())
                .unwrap();
            let state: Vec<usize> = kids(&g, g.cmd_root("BasicAttack:Test").unwrap());
            let steps: Vec<usize> = kids(&g, state[1]);
            let plays: [(usize, &str, f32); 3] = [(kids(&g, steps[0])[3], "Hit", 2.0), (kids(&g, steps[2])[2], want, 1.0), (kids(&g, state[2])[1], want, 1.0)];
            for (i, cmd, rate) in plays {
                assert_eq!((g.prop_str(i, "ASCommand"), g.prop_str(i, "Partial"), g.prop_f32(i, "PlayRate")), (Some(cmd), Some("Leaf"), Some(rate)), "{end:?}");
            }
        }

        for bad in [-0.5, 0.1, 4.5, f64::NAN, f64::INFINITY] {
            assert_bad_value(with(&mut rf, &[("spin_revolutions", J::Num(bad))]), "spin_revolutions");
        }
        for bad in [0.0, 0.2, 4.5, f64::NAN, f64::INFINITY] {
            assert_bad_value(with(&mut rf, &[("spin_revolutions", J::Num(1.0)), ("spin_as_rate", J::Num(bad))]), "spin_as_rate");
        }
        for (key, v) in [
            ("spin_as", J::from("Bad Space")),
            ("spin_end_as", J::from("Bad Space")),
            ("spin_partial", J::from("")),
            ("hop_step", J::from("BasicAttack")),
            ("face_bone", J::from("Skl_Root")),
            ("face_frames", J::Int(10)),
            ("follow", J::Int(10)),
            ("recover_verb", J::from("Wait")),
        ] {
            let mut extra: Vec<(&str, J)> = vec![("spin_revolutions", J::Num(1.0)), (key, v)];
            if key == "hop_step" {
                extra.push(("fire_at", J::Int(20)));
            }
            assert_bad_value(with(&mut rf, &extra), key);
        }
        assert_bad_value(with(&mut rf, &[("spin_as", J::from("RootsRotate"))]), "need spin_revolutions");
        assert_bad_value(with(&mut rf, &[("spin_end_as", J::from("RootsRotate"))]), "need spin_revolutions");
        assert_bad_value(with(&mut rf, &[("spin_as_rate", J::Num(2.0))]), "need spin_revolutions");
    }

    fn assert_bad_value(r: Result<Applied, Fail>, why: &str) {
        match r {
            Err(Fail::Refused(e)) => {
                assert!(matches!(e.kind, Kind::BadValue), "{why}: {}", e.text);
                assert!(e.text.contains(why), "{why}: {}", e.text);
            }
            Err(_) => panic!("{why} failed without a refusal"),
            Ok(_) => panic!("{why} was accepted"),
        }
    }

    #[test]
    fn feat_fire_on_as_and_lead_cue_build_for_both_prepare_modes() {
        let Some(mut rf) = romfs() else { return };
        let hop: Vec<(&str, J)> = vec![
            ("bone", J::from("Skl_Root")),
            ("hop_step", J::from("BasicAttack")),
            ("fire_on_as", J::from("BasicAttack_End")),
            ("in_action_root", J::Bool(true)),
            ("lead_partial_as", J::from("MaterialAnim_Awake")),
        ];
        for (early, guard) in [(false, 0), (true, 20)] {
            let mut values: Vec<(&str, J)> = hop.clone();
            values.push(("prepare_on_fire", J::Bool(early)));
            values.push(("fire_at", J::Int(guard)));
            let ap: Applied = armos_card(&mut rf, CARD.id, &values).unwrap();
            let mut seen: usize = 0;
            for e in ap.entries.iter().filter(|e| e.name.ends_with(".ainb")) {
                let a: Ainb = Ainb::parse(&e.data).unwrap();
                assert!(audit(&a).is_empty(), "{}: {:?}", e.name, audit(&a));
                let Some(state) = a.cmd_root("BasicAttack:Test") else { continue };
                seen += 1;
                let steps: Vec<usize> = kids(&a, kids(&a, state)[1]);
                assert_eq!(steps.len(), 3);
                assert_cue_play(&a, steps[0]);
                let fire: Vec<usize> = kids(&a, kids(&a, steps[1])[1]);
                if early {
                    assert_landing(&a, fire[0], 20.0);
                } else {
                    let held: Vec<usize> = kids(&a, fire[0]);
                    assert_landing(&a, held[0], 10.0);
                    assert_eq!(a.el_name(held[1]), PREPARE);
                }
            }
            assert_eq!(seen, 1);
        }
        for (key, v, why) in [
            ("fire_at", J::Int(181), "0 to 180"),
            ("fire_at", J::Int(-1), "0 to 180"),
            ("fire_on_as", J::from("Bad Space"), "Invalid fire_on_as"),
            ("hop_step", J::from(""), "need a hop_step"),
            ("lead_frames", J::Int(61), "0 to 60"),
            ("lead_partial", J::from(""), "lead_partial"),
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

    fn min_dist_thresholds(a: &Ainb) -> Vec<f32> {
        let mut out: Vec<f32> = Vec::new();
        for i in a.find_els("QueryMathLessOrEqualF32") {
            let Some(g) = a.find_in(i, 2, "F32Base") else { continue };
            let Some(inp) = a.input(2, g) else { continue };
            if inp.val.len() == 4 {
                out.push(f32::from_le_bytes(inp.val[..4].try_into().unwrap()));
            }
        }
        out
    }

    #[test]
    fn feat_projectile_min_distance_gates_fight_graph_selector_and_action_root() {
        let Some(mut rf) = romfs() else { return };
        let liz_es: Vec<Entry> = pack_of(&mut rf, "Enemy_Lizalfos");
        let liz_ch: Change = Change::Behavior {
            id: "magma".to_string(),
            card: CARD.id.to_string(),
            values: vec![
                ("trigger".to_string(), J::from("BasicAttack")),
                ("variation".to_string(), J::from("MagmaSpit")),
                ("chance".to_string(), J::Int(50)),
                ("bone".to_string(), J::from("Chin")),
                ("charge_as".to_string(), J::from("Uproar")),
                ("min_distance".to_string(), J::Num(3.5)),
            ],
        };
        let liz_ap: Applied = apply_recipe(&liz_es, &recipe_v2("Enemy_Lizalfos", "Enemy_Lizalfos", vec![liz_ch]), &mut rf).unwrap();
        assert_audited(&liz_ap.entries);
        let mut saw_fight_gate: bool = false;
        for e in liz_ap.entries.iter().filter(|e| e.name.contains("LandBattle") && e.name.ends_with(".ainb")) {
            let a: Ainb = Ainb::parse(&e.data).unwrap();
            let dists: Vec<usize> = a.find_els("QueryMathCalcVectorDistance");
            if !dists.is_empty() && min_dist_thresholds(&a).contains(&3.5) {
                assert_eq!(a.prop_bool(dists[0], "IsCalcXZDistance"), Some(true));
                assert_eq!(a.prop_bool(dists[0], "IsCalcSquareDistance"), Some(false));
                assert_eq!(a.prop_bool(dists[0], "OutputOnlyOnEnter"), Some(true));
                saw_fight_gate = true;
            }
        }
        assert!(saw_fight_gate, "Lizalfos LandBattle missing 3.5 m min_distance gate");

        let baba_es: Vec<Entry> = pack_of(&mut rf, "Enemy_Dekubaba");
        let baba_ch: Change = Change::Behavior {
            id: "seed".to_string(),
            card: CARD.id.to_string(),
            values: vec![
                ("trigger".to_string(), J::from("BasicAttack")),
                ("variation".to_string(), J::from("Spit")),
                ("chance".to_string(), J::Int(40)),
                ("bone".to_string(), J::from("Head")),
                ("charge_as".to_string(), J::from("Wait")),
                ("in_action_root".to_string(), J::Bool(true)),
                ("min_distance".to_string(), J::Num(4.0)),
            ],
        };
        let baba_ap: Applied = apply_recipe(&baba_es, &recipe_v2("Enemy_Dekubaba", "Enemy_Dekubaba", vec![baba_ch]), &mut rf).unwrap();
        assert_audited(&baba_ap.entries);
        let mut saw_root_gate: bool = false;
        for e in baba_ap.entries.iter().filter(|e| e.name.ends_with(".action.root.ainb")) {
            let a: Ainb = Ainb::parse(&e.data).unwrap();
            if min_dist_thresholds(&a).contains(&4.0) {
                saw_root_gate = true;
            }
        }
        assert!(saw_root_gate, "Deku Baba ActionRoot missing 4.0 m min_distance gate");

        for chance in [50, 100] {
            let din_es: Vec<Entry> = pack_of(&mut rf, "Enemy_Dinolfos");
            let din_ch: Change = Change::Behavior {
                id: "breath".to_string(),
                card: CARD.id.to_string(),
                values: vec![
                    ("trigger".to_string(), J::from("RushAttack")),
                    ("variation".to_string(), J::from("Breath")),
                    ("chance".to_string(), J::Int(chance)),
                    ("bone".to_string(), J::from("Chin")),
                    ("charge_as".to_string(), J::from("Uproar")),
                    ("min_distance".to_string(), J::Num(4.5)),
                ],
            };
            let din_ap: Applied = apply_recipe(&din_es, &recipe_v2("Enemy_Dinolfos", "Enemy_Dinolfos", vec![din_ch]), &mut rf).unwrap();
            assert_audited(&din_ap.entries);
            let mut saw_far: bool = false;
            let mut saw_close_melee: bool = false;
            for e in din_ap.entries.iter().filter(|e| e.name.contains("ActionVerbContainerSelector")) {
                let y: By = By::parse(&e.data).unwrap();
                let Some(rows) = y.root.get("ActionVerbContainers").and_then(Nd::as_arr) else { continue };
                for row in rows {
                    let is_breath: bool = row
                        .get("ActionList")
                        .and_then(Nd::as_arr)
                        .is_some_and(|l| l.iter().any(|x| x.get("ActionVerbVariation").and_then(Nd::as_str) == Some("Breath")));
                    let pcs: &[Nd] = row.get("PickConditions").and_then(Nd::as_arr).unwrap_or(&[]);
                    let has_far: bool = pcs.iter().any(|p| {
                        p.get("$type").and_then(Nd::as_str) == Some("game__bsa__ActionVerbPickConditionDistance")
                            && matches!(p.get("Distance"), Some(Nd::F32(v)) if *v == 4.5)
                            && matches!(p.get("IsUseFarDistance"), Some(Nd::Bool(true)))
                    });
                    let has_near: bool = pcs.iter().any(|p| {
                        p.get("$type").and_then(Nd::as_str) == Some("game__bsa__ActionVerbPickConditionDistance")
                            && matches!(p.get("Distance"), Some(Nd::F32(v)) if *v == 4.5)
                            && matches!(p.get("IsUseFarDistance"), Some(Nd::Bool(false)))
                    });
                    if is_breath && has_far {
                        saw_far = true;
                    }
                    if !is_breath && has_near {
                        saw_close_melee = true;
                    }
                }
            }
            assert!(saw_far, "Dinolfos selector (chance={chance}) missing far distance condition");
            assert_eq!(saw_close_melee, chance == 100, "Dinolfos selector (chance={chance}) melee close condition mismatch");
        }
    }

    #[test]
    fn feat_projectile_min_distance_defaults_to_none_and_refuses_bad_values() {
        let Some(mut rf) = romfs() else { return };
        let liz_es: Vec<Entry> = pack_of(&mut rf, "Enemy_Lizalfos");
        let build_with = |rf: &mut Romfs, md: Option<f64>| -> Result<Applied, Fail> {
            let mut values: Vec<(String, J)> = vec![
                ("trigger".to_string(), J::from("BasicAttack")),
                ("variation".to_string(), J::from("MagmaSpit")),
                ("bone".to_string(), J::from("Chin")),
                ("charge_as".to_string(), J::from("Uproar")),
            ];
            if let Some(d) = md {
                values.push(("min_distance".to_string(), J::Num(d)));
            }
            let ch: Change = Change::Behavior { id: "magma".to_string(), card: CARD.id.to_string(), values };
            apply_recipe(&liz_es, &recipe_v2("Enemy_Lizalfos", "Enemy_Lizalfos", vec![ch]), rf)
        };
        let plain: Applied = build_with(&mut rf, None).unwrap();
        let zero: Applied = build_with(&mut rf, Some(0.0)).unwrap();
        assert_eq!(plain.entries.len(), zero.entries.len());
        for bad in [-1.0, 0.25, 30.5] {
            match build_with(&mut rf, Some(bad)) {
                Err(Fail::Refused(e)) => assert!(e.text.contains("min_distance"), "{bad}: {}", e.text),
                Err(_) => panic!("{bad} failed without a refusal"),
                Ok(_) => panic!("{bad} was accepted"),
            }
        }
    }

    #[test]
    fn feat_mad_scrub_moveset_applies_and_audits_cleanly() {
        use std::fs as fs;
        use std::path::{Path, PathBuf};
        use crate::custom_enemies::IN_PLACE_RECIPES;
        use crate::fight::recipe::{Layers, parse};
        let Some(mut rf) = romfs() else { return };
        let p: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../data/behaviors/Enemy_Scrub_Mad.json");
        let shipped: Recipe = parse(&fs::read_to_string(p).unwrap()).unwrap();
        assert!(IN_PLACE_RECIPES.iter().any(|(e, _)| *e == "Enemy_Scrub_Mad"));
        let off: Layers = Layers::enhanced(false);
        assert!(matches!(off.resolve(&shipped).unwrap().changes.as_slice(), [Change::Behavior { card, .. }] if card == "perception_tuning"));
        let on: Layers = Layers::enhanced(true);
        let r: Recipe = on.resolve(&shipped).unwrap();
        assert_eq!(r.changes.len(), 6);
        let es: Vec<Entry> = pack_of(&mut rf, "Enemy_Scrub_Mad");
        let ap: Applied = apply_recipe(&es, &r, &mut rf).unwrap();
        assert!(ap.notes.is_empty(), "{:?}", ap.notes);
        for p in ap.own.iter().filter(|p| p.ends_with(".ainb")) {
            let a: Ainb = Ainb::parse(&find_entry(&ap.entries, p).unwrap().data).unwrap();
            assert!(audit(&a).is_empty(), "{p}: {:?}", audit(&a));
        }
        let root_p: &String = ap.own.iter().find(|p| p.ends_with(".action.root.ainb")).unwrap();
        let root_e: &Entry = find_entry(&ap.entries, root_p).unwrap();
        let root: Ainb = Ainb::parse(&root_e.data).unwrap();
        let own = |name: &str| -> usize { root.cmd_root(&format!("BasicAttack:{name}")).unwrap() };
        let vanilla: Ainb = Ainb::parse(&find_entry(&es, "AI/Enemy_Scrub_Mad.action.root.ainb").unwrap().data).unwrap();
        let plain: usize = vanilla.cmd_root("BasicAttack").unwrap();
        let odds: Vec<(usize, f32)> =
            [("TripleNutVolley", 0.18), ("RootQuakeLong", 0.16), ("RootQuake", 0.15), ("ThornDart", 0.18), ("NutBarrage", 0.4)].map(|(name, chance)| (own(name), chance)).to_vec();
        assert_odds(&root, root.cmd_root("BasicAttack").unwrap(), &odds, plain);

        let volley: Vec<usize> = kids(&root, own("TripleNutVolley"));
        assert_eq!(volley[0], root.cmd_root("PreLaunch").unwrap());
        let volley: Vec<String> = volley[1..].iter().map(|&i| beat(&root, i, plain)).collect();
        assert_eq!(volley, ["wait 10", "attack", "wait 10", "attack", "wait 10", "attack", "Wait 42"]);

        let quake: Vec<usize> = kids(&root, kids(&root, own("RootQuakeLong"))[1]);
        assert_eq!(quake.len(), 3);
        assert_eq!(beat(&root, quake[0], plain), "Loading_St 84");
        let prepare: usize = kids(&root, quake[0]).into_iter().find(|&i| root.el_name(i) == PREPARE).unwrap();
        assert_eq!(root.in_str(prepare, "ActorName"), Some("RootQuakeLong"));
        assert_eq!(root.in_str(prepare, "TrackBoneName"), Some("Skl_Root"));
        assert_eq!((root.el_name(quake[1]), root.in_str(quake[1], "ActorName")), (SHOOT, Some("RootQuakeLong")));
        assert_eq!(beat(&root, quake[2], plain), "Wait 52");

        assert_eq!(ap.extra_packs.len(), 3);
        for p in &ap.extra_packs {
            assert_audited(&p.entries);
        }
        let shooter: &Entry = ap.entries.iter().find(|e| ap.own.contains(&e.name) && e.name.ends_with(".game__component__ShooterParam.bgyml")).unwrap();
        let shooter: By = By::parse(&shooter.data).unwrap();
        let rows: &[Nd] = shooter.root.get("ShootableActorSettings").and_then(Nd::as_arr).unwrap();
        let actors: std::collections::BTreeSet<&str> = rows.iter().filter_map(|x| x.get("Actor").and_then(Nd::as_str)).collect();
        assert_eq!((rows.len(), actors.len()), (4, 4));
    }
}
