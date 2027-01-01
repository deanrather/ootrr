use super::chains::{original_graph, pose, tuned_copy};
use super::combat::{append_shooter_slot, clone_projectile, derived_projectile_name, free_spawned_from_water, spawned_by, Conversion};
use super::feints::{counter, dispatch_in_root, patch_dispatch, run_of, timed, IDLE};
use super::projectile::{halt, has_effect, HAS_PREPARED, OVERWRITE, SLEEP_PREPARED, STATE};
use super::steer::{f32_le, face_target, live_target, query, s32_le, toward, MAT33, U32_PTR, VEC3};
use super::*;
use crate::ainb::build::CONST;
use crate::ainb::graft::{add_command, valid_command_name};

const PREPARE: &str = "ExecuteShooterPrepareWithTarget";
const MIN_TELL: i32 = 22;
const MIN_PULSE: i32 = 12;
const GROUND: &str = "QueryPhysicsRayCastDistanceToGround";
const GROUND_REACH: f32 = 10.0;
const HOVER: f32 = 1.5;
const WAVE_PAUSE: f32 = 20.0;
const WAVE_SPEED: f32 = 7.2;
const WAVE_MARGIN: i32 = 20;
const LINGER: f32 = 15.0;
const LAND_SLACK: f32 = 45.0;
const ANCHORS: &[ParamDefault] = &[ParamDefault::Str("target"), ParamDefault::Str("self")];

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "overhead_strike",
    name: "Overhead Strike",
    summary: "Give an enemy an attack that drops a borrowed projectile from above the target or itself, next to any projectile it already has, while it plays one of its own actions or animations as the warning.",
    params: &[
        ParamDef { key: "trigger", title: "Trigger action", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Required. Action command whose pool the strike joins (for example BasicAttack)." },
        ParamDef { key: "variation", title: "Variation name", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Required. Variation suffix of the new command (<verb>:<variation>)." },
        ParamDef { key: "chance", title: "Strike chance", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(25), tried: Tried::No, choices: &[], note: "1 to 100 chance to strike instead of the trigger action." },
        ParamDef { key: "donor_actor", title: "Shooter donor actor", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Enemy_DungeonBoss_PhantomGanon"), tried: Tried::No, choices: &[], note: "Actor whose shooter setting for the donor projectile is copied onto this enemy." },
        ParamDef { key: "donor_projectile", title: "Donor projectile actor", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("PhantomGanon_Bullet_Thunder"), tried: Tried::No, choices: &[], note: "Projectile actor cloned for this enemy. Anything it spawns on landing keeps its own damage." },
        ParamDef { key: "projectile_name", title: "Projectile name override", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Leave empty to derive a unique projectile name from the enemy id." },
        ParamDef { key: "slot", title: "Shooter slot name", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Thunder"), tried: Tried::No, choices: &[], note: "Name of the new shooter slot. It must differ from every slot the enemy already has." },
        ParamDef { key: "tell_step", title: "Warning action", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "ActionRoot command of this enemy played in full as the warning (for example GetAngry). Set this or Warning AS command, not both." },
        ParamDef { key: "tell_as", title: "Warning AS command", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "ASCommand played in place as the warning while the enemy faces the target (for example Walk_Attacker), for an enemy with no action that ends by itself. Set this or Warning action, not both." },
        ParamDef { key: "tell_frames", title: "Warning length", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(0), tried: Tried::No, choices: &[], note: "22 to 180 frames of Warning AS command, not less than Strike frame. Leave a few frames after Strike frame so the drop is never cut off. Leave 0 with Warning action." },
        ParamDef { key: "tell_pulses", title: "Warning repeats", unit: Unit::None, ty: Type::S32, default: ParamDefault::S32(1), tried: Tried::No, choices: &[], note: "1 to 8 times Warning AS command and Warning effect key start over within Warning length, at least 12 frames each. Leave 1 with Warning action." },
        ParamDef { key: "charge_fx", title: "Warning effect key", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Optional effect key of this enemy's own effect user, started with the warning and faded out after it or when the attack is interrupted." },
        ParamDef { key: "fire_at", title: "Strike frame", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(50), tried: Tried::No, choices: &[], note: "22 to 180 frames into the warning before the drop. The projectile hovers above the anchor until then. Nothing drops if the warning ends first." },
        ParamDef { key: "height", title: "Drop height", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(3.0), tried: Tried::No, choices: &[], note: "1 to 10 metres above the anchor. Keep it below the ceiling of the rooms the enemy fights in." },
        ParamDef { key: "drop_speed", title: "Drop speed", unit: Unit::MS, ty: Type::F32, default: ParamDefault::F32(8.0), tried: Tried::No, choices: &[], note: "1 to 30 metres a second straight down." },
        ParamDef { key: "damage", title: "Strike damage", unit: Unit::None, ty: Type::S32, default: ParamDefault::S32(4), tried: Tried::No, choices: &[], note: "0 to keep the donor's damage, or 1 to 16. 4 is one heart." },
        ParamDef { key: "recovery", title: "Opening", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(30), tried: Tried::No, choices: &[], note: "12 to 120 frames after the warning ends." },
        ParamDef { key: "recover_as", title: "Opening AS command", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Wait"), tried: Tried::No, choices: &[], note: "ASCommand played during the opening." },
        ParamDef { key: "spare_enemies", title: "Spare other enemies", unit: Unit::None, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::No, choices: &[], note: "Stop the projectile from hitting other enemies. A donor that never hits them stays that way when this is off." },
        ParamDef { key: "anchor", title: "Drop anchor", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("target"), tried: Tried::No, choices: ANCHORS, note: "Drop above the target or above the enemy itself. Above itself, the projectile only collides with the ground, so it falls through the enemy's own body, and the enemy sends one of the shots it would spawn on landing along the ground to the target. Warning length must leave time for that." },
        ParamDef { key: "in_action_root", title: "Dispatch in ActionRoot", unit: Unit::None, ty: Type::Bool, default: ParamDefault::Bool(false), tried: Tried::No, choices: &[], note: "Pick the strike inside ActionRoot instead of editing LandBattle." },
        ParamDef { key: "min_distance", title: "Minimum trigger distance", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(0.0), tried: Tried::No, choices: &[], note: "0 for any range, or 0.5 to 30.0 metres so the enemy only strikes when the target is farther away than this distance." },
    ],
    heap_extra: 0x28000,
};

struct Strike {
    trigger: String,
    variation: String,
    command: String,
    chance: i32,
    donor_actor: String,
    donor_projectile: String,
    projectile_name: String,
    slot: String,
    tell_step: String,
    tell_as: String,
    tell_frames: i32,
    tell_pulses: i32,
    charge_fx: String,
    fire_at: i32,
    height: f32,
    drop_speed: f32,
    damage: i32,
    recovery: i32,
    recover_as: String,
    spare_enemies: bool,
    on_self: bool,
    in_action_root: bool,
    min_distance: f32,
}

fn read(values: &[(String, J)], at: usize) -> Result<Strike, Fail> {
    let refuse = |why: String| Refusal::new(Kind::BadValue, format!("{}: {why}", CARD.id)).at_change(at).at_card(CARD.id);
    let trigger: String = param_str(&CARD, values, "trigger", at)?;
    let variation: String = param_str(&CARD, values, "variation", at)?;
    let anchor: String = param_str(&CARD, values, "anchor", at)?;
    let verb: &str = trigger.split_once(':').map_or(trigger.as_str(), |(v, _)| v);
    let command: String = format!("{verb}:{variation}");
    let s: Strike = Strike {
        command,
        chance: param_s32(&CARD, values, "chance", at)?,
        donor_actor: param_str(&CARD, values, "donor_actor", at)?,
        donor_projectile: param_str(&CARD, values, "donor_projectile", at)?,
        projectile_name: param_str(&CARD, values, "projectile_name", at)?,
        slot: param_str(&CARD, values, "slot", at)?,
        tell_step: param_str(&CARD, values, "tell_step", at)?,
        tell_as: param_str(&CARD, values, "tell_as", at)?,
        tell_frames: param_s32(&CARD, values, "tell_frames", at)?,
        tell_pulses: param_s32(&CARD, values, "tell_pulses", at)?,
        charge_fx: param_str(&CARD, values, "charge_fx", at)?,
        fire_at: param_s32(&CARD, values, "fire_at", at)?,
        height: param_f32(&CARD, values, "height", at)?,
        drop_speed: param_f32(&CARD, values, "drop_speed", at)?,
        damage: param_s32(&CARD, values, "damage", at)?,
        recovery: param_s32(&CARD, values, "recovery", at)?,
        recover_as: param_str(&CARD, values, "recover_as", at)?,
        spare_enemies: param_bool(&CARD, values, "spare_enemies", at)?,
        on_self: anchor == "self",
        in_action_root: param_bool(&CARD, values, "in_action_root", at)?,
        min_distance: param_f32(&CARD, values, "min_distance", at)?,
        trigger,
        variation,
    };
    if s.tell_step.is_empty() == s.tell_as.is_empty() {
        return Err(refuse("set exactly one of tell_step and tell_as".into()).into());
    }
    let tell: (&str, &String) = if s.tell_as.is_empty() { ("tell_step", &s.tell_step) } else { ("tell_as", &s.tell_as) };
    for (name, v) in [("trigger", &s.trigger), ("variation", &s.variation), tell, ("slot", &s.slot), ("recover_as", &s.recover_as)] {
        if v.is_empty() || v.len() > 64 || !v.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(refuse(format!("invalid or missing {name} {v:?}")).into());
        }
    }
    if s.variation.contains(':') || !valid_command_name(&s.command) {
        return Err(refuse(format!("invalid variation {:?}", s.variation)).into());
    }
    if !ANCHORS.iter().any(|c| matches!(c, ParamDefault::Str(k) if *k == anchor)) {
        return Err(refuse(format!("anchor must be target or self, not {anchor:?}")).into());
    }
    if !(1..=100).contains(&s.chance) {
        return Err(refuse("use 1 to 100 for chance".into()).into());
    }
    if !(MIN_TELL..=180).contains(&s.fire_at) || !(12..=120).contains(&s.recovery) {
        return Err(refuse(format!("use {MIN_TELL} to 180 frames for fire_at and 12 to 120 for recovery")).into());
    }
    if s.tell_as.is_empty() {
        if s.tell_frames != 0 {
            return Err(refuse("tell_frames needs a tell_as".into()).into());
        }
    } else if !(MIN_TELL..=180).contains(&s.tell_frames) || s.tell_frames < s.fire_at {
        return Err(refuse(format!("use {MIN_TELL} to 180 frames for tell_frames, and not less than fire_at")).into());
    }
    if !(1..=8).contains(&s.tell_pulses) {
        return Err(refuse("use 1 to 8 for tell_pulses".into()).into());
    }
    if s.tell_pulses > 1 && (s.tell_as.is_empty() || s.tell_frames / s.tell_pulses < MIN_PULSE) {
        return Err(refuse(format!("tell_pulses needs a tell_as and at least {MIN_PULSE} tell_frames for each pulse")).into());
    }
    if !(1.0..=10.0).contains(&s.height) || !(1.0..=30.0).contains(&s.drop_speed) {
        return Err(refuse("use 1 to 10 for height and 1 to 30 for drop_speed".into()).into());
    }
    if !(0..=16).contains(&s.damage) {
        return Err(refuse("use 0 to 16 for damage".into()).into());
    }
    if !s.min_distance.is_finite() || (s.min_distance != 0.0 && !(0.5..=30.0).contains(&s.min_distance)) {
        return Err(refuse("use 0 to disable or 0.5 to 30.0 for min_distance".into()).into());
    }
    Ok(s)
}

fn above(a: &mut Ainb, seed: &str, s: &Strike) -> Res<usize> {
    let (from, out): (usize, &str) = if s.on_self {
        (a.add_node(&Spec::query("QueryActorGetPosition", &format!("{seed} self")).spare(VEC3, "Position"))?, "Position")
    } else {
        let link: usize = live_target(a, &format!("{seed} target"))?;
        a.set_prop_bool(link, "OutputOnlyOnEnter", true)?;
        (link, "LastUpdatedPos")
    };
    let spot: usize = a.add_node(
        &Spec::query("QueryMathAddVector3f", seed)
            .idle(VEC3, "InputA", vec![0; 12])
            .constant(VEC3, "InputB", gohma::xyz(0.0, s.height, 0.0))
            .out(VEC3, "Result"),
    )?;
    a.feed(spot, VEC3, "InputA", from, out)?;
    Ok(spot)
}

fn prepare(a: &mut Ainb, seed: &str, slot: &[u8], spot: usize, out: &str) -> Res<usize> {
    let world: Vec<u8> = gohma::key(a, "");
    let n: usize = a.add_node(
        &Spec::node(PREPARE, seed)
            .prop(1, "IsSuccessOnPrepare", hook::flag(true))
            .idle(0, "ShootedIndex", s32_le(-1))
            .idle(0, "TargetSlot", s32_le(0))
            .idle(1, "IsEnabledAttention", hook::flag(false))
            .idle(1, "IsSetParentChildDependency", hook::flag(true))
            .idle(2, "PrepareScale", f32_le(-1.0))
            .constant(3, "ActorName", slot.to_vec())
            .constant(3, "TrackBoneName", world)
            .idle(VEC3, "PreparePos", vec![0; 12])
            .idle_ptr("OverwriteParam", OVERWRITE)
            .idle_ptr("PrepareRot", MAT33)
            .spare(0, "ShootableIndex"),
    )?;
    a.feed(n, VEC3, "PreparePos", spot, out)?;
    Ok(n)
}

fn fall_frames(s: &Strike) -> f32 {
    (s.height + HOVER) / s.drop_speed * 60.0
}

fn wave_delay(s: &Strike) -> i32 {
    (fall_frames(s) + WAVE_PAUSE).ceil() as i32
}

fn wave_steps(a: &mut Ainb, seed: &str, name: &str, s: &Strike) -> Res<[usize; 3]> {
    let slot: Vec<u8> = gohma::key(a, name);
    let wait: usize = a.add_node(&counter(&format!("{seed} wait"), wave_delay(s) as f32))?;
    let floor: usize = a.add_node(
        &query(GROUND, &format!("{seed} floor"))
            .prop(1, "CalcOnce", hook::flag(true))
            .prop(1, "OutputOnlyOnEnter", hook::flag(false))
            .idle(1, "IsIncludeWater", hook::flag(false))
            .idle(1, "IsNoHitGroundObject", hook::flag(false))
            .idle(1, "IsOnlyGroundAndObjectAndWater", hook::flag(false))
            .constant(2, "RayLength", f32_le(GROUND_REACH))
            .spare(0, "HitMaterial")
            .spare(1, "IsLastMotionStatic")
            .spare(1, "IsRayHitGround")
            .spare(2, "DistanceToGround")
            .spare(2, "GroundHeight")
            .spare(VEC3, "GroundHitNormal")
            .spare(VEC3, "GroundHitPos"),
    )?;
    let ready: usize = prepare(a, &format!("{seed} prepare"), &slot, floor, "GroundHitPos")?;
    let me: usize = a.add_node(&Spec::query("QueryActorGetPosition", &format!("{seed} self")).spare(VEC3, "Position"))?;
    let target: usize = live_target(a, &format!("{seed} target"))?;
    let dir: usize = toward(a, &format!("{seed} direction"), true, (me, "Position"), (target, "LastUpdatedPos"))?;
    let vel: usize = a.add_node(
        &Spec::query("QueryMathMulF32AndVector3f", &format!("{seed} velocity"))
            .constant(2, "F32", f32_le(WAVE_SPEED))
            .idle(VEC3, "Vector", vec![0; 12])
            .spare(VEC3, "Vector"),
    )?;
    a.feed(vel, VEC3, "Vector", dir, "TargetDirection")?;
    let fire: usize = gohma::shoot_beam(a, &format!("{seed} fire"), &slot)?;
    a.feed(fire, VEC3, "InitVel", vel, "Vector")?;
    Ok([wait, ready, fire])
}

fn drop_down(a: &mut Ainb, seed: &str, slot: &[u8], speed: f32) -> Res<usize> {
    let n: usize = gohma::shoot_beam(a, seed, slot)?;
    let g: usize = a.find_in(n, VEC3, "InitVel").ok_or(E::Format("overhead_strike: the shot has no InitVel"))?;
    a.set_in_val(VEC3, g, &gohma::xyz(0.0, -speed, 0.0))?;
    a.set_in_flags(VEC3, g, CONST)?;
    Ok(n)
}

fn sleep_unfired(a: &mut Ainb, seed: &str, slot: &[u8], fired_too: bool) -> Res<usize> {
    let held: usize = a.add_node(&Spec::query(HAS_PREPARED, &format!("{seed} held")).out(1, "HasPreparedActor").spare_ptr("ActorNameHash", U32_PTR))?;
    let named: usize = gohma::sleep_beam(a, &format!("{seed} named"), slot)?;
    let rest: usize = a.add_node(&Spec::node(SLEEP_PREPARED, &format!("{seed} prepared")).prop(1, "ExecuteEveryFrame", hook::flag(false)))?;
    let sleep: usize = a.add_node(&hook::both(&format!("{seed} sleep"), named, rest))?;
    let other: usize = if fired_too {
        gohma::sleep_beam(a, &format!("{seed} fired"), slot)?
    } else {
        a.add_node(&Spec::node(IDLE, &format!("{seed} none")))?
    };
    a.add_node(&hook::switch(seed, held, sleep, other))
}

fn pulse(a: &mut Ainb, seed: &str, frames: i32, first: bool, s: &Strike) -> Res<usize> {
    let play: usize = pose(a, &format!("{seed} pose"), frames, &s.tell_as)?;
    if s.charge_fx.is_empty() {
        return Ok(play);
    }
    let mut glow: usize = fx::cue(a, &format!("{seed} glow"), &s.charge_fx)?;
    if !first {
        let end: usize = fx::fade(a, &format!("{seed} last glow end"), &s.charge_fx)?;
        glow = a.add_node(&run_of(&format!("{seed} glow again"), &[end, glow], false))?;
    }
    a.add_node(&timed(seed, &[play, glow]))
}

fn pulses(a: &mut Ainb, seed: &str, s: &Strike) -> Res<usize> {
    let mut steps: Vec<usize> = Vec::new();
    for i in 0..s.tell_pulses {
        let frames: i32 = s.tell_frames * (i + 1) / s.tell_pulses - s.tell_frames * i / s.tell_pulses;
        steps.push(pulse(a, &format!("{seed} {i}"), frames, i == 0, s)?);
    }
    a.add_node(&run_of(seed, &steps, false))
}

fn posed_tell(a: &mut Ainb, seed: &str, s: &Strike) -> Res<usize> {
    let play: usize = if s.tell_pulses > 1 {
        pulses(a, &format!("{seed} pulses"), s)?
    } else {
        pose(a, &format!("{seed} pose"), s.tell_frames, &s.tell_as)?
    };
    let face: usize = face_target(a, &format!("{seed} face"))?;
    a.add_node(&timed(seed, &[play, face]))
}

fn build(a: &mut Ainb, seed: &str, tell: usize, s: &Strike, wave: Option<&str>) -> Res<usize> {
    let slot: Vec<u8> = gohma::key(a, &s.slot);
    let enter: usize = halt(a, seed)?;
    let (pre_wait, hover_frames): (Option<usize>, i32) = if s.fire_at > 50 {
        (Some(a.add_node(&counter(&format!("{seed} wait"), (s.fire_at - 45) as f32))?), 45)
    } else {
        (None, s.fire_at)
    };
    let timer: usize = a.add_node(&counter(&format!("{seed} timer"), hover_frames as f32))?;
    let spot: usize = above(a, &format!("{seed} spot"), s)?;
    let ready: usize = prepare(a, &format!("{seed} prepare"), &slot, spot, "Result")?;
    let hold: usize = gohma::hold_start(a, &format!("{seed} hold"), &slot, spot, "Result")?;
    let hover: usize = a.add_node(&timed(&format!("{seed} hover"), &[timer, ready, hold]))?;
    let fire: usize = drop_down(a, &format!("{seed} drop"), &slot, s.drop_speed)?;
    let rest: usize = a.add_node(&Spec::node(IDLE, &format!("{seed} dropped")))?;
    let mut seq: Vec<usize> = pre_wait.into_iter().chain([hover, fire]).collect();
    if let Some(name) = wave {
        seq.extend(wave_steps(a, &format!("{seed} wave"), name, s)?);
        seq.push(a.add_node(&counter(&format!("{seed} linger"), LINGER))?);
        seq.push(gohma::sleep_beam(a, &format!("{seed} landed"), &slot)?);
    }
    seq.push(rest);
    let branch: usize = a.add_node(&run_of(&format!("{seed} branch"), &seq, false))?;
    let mut parts: Vec<usize> = vec![tell, branch];
    if !s.charge_fx.is_empty() && s.tell_pulses == 1 {
        parts.push(fx::cue(a, &format!("{seed} glow"), &s.charge_fx)?);
    }
    let warn: usize = a.add_node(&timed(&format!("{seed} warning"), &parts))?;
    let mut open: usize = pose(a, &format!("{seed} opening"), s.recovery, &s.recover_as)?;
    if !s.charge_fx.is_empty() {
        let after: usize = fx::fade(a, &format!("{seed} glow end"), &s.charge_fx)?;
        open = a.add_node(&timed(&format!("{seed} opening and glow end"), &[open, after]))?;
    }
    let update: usize = hook::sequence(a, &format!("{seed} steps"), &[warn, open])?;
    let mut leave: usize = sleep_unfired(a, &format!("{seed} leave"), &slot, wave.is_some())?;
    if !s.charge_fx.is_empty() {
        let cut: usize = fx::fade(a, &format!("{seed} glow cut"), &s.charge_fx)?;
        leave = a.add_node(&hook::both(&format!("{seed} leave and glow cut"), leave, cut))?;
    }
    a.add_node(
        &Spec::composite(STATE, seed)
            .prop(0, "ChildStateSyncPolicy", s32_le(0))
            .kid(enter, "Enter")
            .kid(update, "Update")
            .kid(leave, "Leave"),
    )
}

pub(super) fn apply(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let refuse = |why: String| Refusal::new(Kind::BadValue, format!("{}: {why}", n.enemy)).at_change(at).at_card(CARD.id);
    let s: Strike = read(values, at)?;
    if !s.charge_fx.is_empty() && !has_effect(es, rf, &n.base, &s.charge_fx)? {
        return Err(refuse(format!("the enemy's effect user has no key {:?}", s.charge_fx)).into());
    }
    let lands: Option<String> = spawned_by(rf, &s.donor_projectile)?;
    let lifetime: f32 = if lands.is_some() { fall_frames(&s) + LAND_SLACK } else { 0.0 };
    let stop_on_ground: bool = lands.is_some();
    let spawned: Option<String> = lands.filter(|_| s.on_self);
    if spawned.is_some() && !s.tell_as.is_empty() && s.tell_frames < s.fire_at + wave_delay(&s) + WAVE_MARGIN {
        return Err(refuse(format!("with anchor self, use at least {} for tell_frames so the ground shot is not cut off", s.fire_at + wave_delay(&s) + WAVE_MARGIN)).into());
    }
    let wave_slot: String = format!("{}Wave", s.slot);
    let (path, _): (String, String) = ensure_bsa_slot_ainb(es, rf, n, st, "ActionSlotMainAin", at, CARD.id)?;
    let original: Ainb = original_graph(es, rf, st, &path)?;
    let tell_root: Option<usize> = if s.tell_as.is_empty() {
        Some(original.cmd_root(&s.tell_step).ok_or_else(|| refuse(format!("no {} action to warn with", s.tell_step)))?)
    } else {
        None
    };
    let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&path).ok_or(E::Format("Missing action root graph"))?;
    if a.cmd_root(&s.trigger).is_none() {
        return Err(refuse(format!("no {} action", s.trigger)).into());
    }
    if a.cmd_root(&s.command).is_some() {
        return Err(refuse(format!("{} already exists in ActionRoot", s.command)).into());
    }
    let seed: String = format!("{} overhead {}", n.enemy, s.command);
    let tell_seed: String = format!("{seed} tell");
    let tell: usize = match tell_root {
        Some(el) => tuned_copy(a, el, &[], &tell_seed)?.ok_or(E::Format("overhead_strike: the warning action is empty"))?,
        None => posed_tell(a, &tell_seed, &s)?,
    };
    let state: usize = build(a, &seed, tell, &s, spawned.as_ref().map(|_| wave_slot.as_str()))?;
    add_command(a, &s.command, state, &format!("{seed} cmd"))?;
    let min_dist: Option<f32> = (s.min_distance > 0.0).then_some(s.min_distance);
    if s.in_action_root {
        dispatch_in_root(a, &s.trigger, &format!("{seed} root"), &[state], s.chance, min_dist)?;
    }
    let projectile: String = derived_projectile_name(&s.donor_projectile, &n.enemy, &s.projectile_name);
    let convert: Conversion = Conversion { damage: s.damage, spare_enemies: s.spare_enemies, ignore_water: true, ground_only: s.on_self, lifetime, stop_on_ground, spawn_nothing: spawned.is_some(), ..Conversion::default() };
    clone_projectile(&CARD, rf, st, at, &s.donor_projectile, &projectile, 1.0, 1.0, 1.0, 1, &convert)?;
    free_spawned_from_water(&CARD, rf, st, at, &s.donor_projectile, &projectile)?;
    append_shooter_slot(&CARD, es, rf, n, st, at, &s.donor_actor, &s.donor_projectile, &projectile, Some(&s.slot))?;
    if let Some(wave) = &spawned {
        append_shooter_slot(&CARD, es, rf, n, st, at, &s.donor_projectile, wave, &format!("{projectile}_0"), Some(&wave_slot))?;
    }
    if s.in_action_root {
        return Ok(());
    }
    let specs: Vec<(String, i32, f32)> = vec![(s.variation.clone(), 0, 1.0)];
    if !patch_dispatch(es, rf, n, st, &s.trigger, &s.variation, &specs, s.chance, None, false, None, min_dist)? {
        return Err(refuse(format!("LandBattle has no {} invoke or ActionVerbContainerSelector entry", s.trigger)).into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::super::combat::slot_hash;
    use super::*;
    use crate::fight::apply::{ain_ref_opt, apply as apply_recipe, resolve_ref, Applied};
    use crate::fight::recipe::{parse, Recipe};

    const SHELL: &str = "Enemy_ShellBlade";
    const THUNDER: &str = "PhantomGanon_Bullet_Thunder";
    const SHOOT: &str = "OneShotShooterShoot";
    const SLEEP: &str = "OneShotShooterRequestSleep";
    const HOLD: &str = "ExecuteShooterUpdateShootableActorDataOverrideStartPos";
    const PEARL: &str = r#"{"op":"behavior","id":"pearl","card":"projectile_attack","values":{"trigger":"BasicAttack","variation":"Pearl","donor_actor":"Enemy_Octorok","donor_projectile":"Octorok_Bullet","slot":"Octorok_Bullet","bone":"Scallop_Base","hop_step":"GetAngry","fire_at":60,"prepare_on_fire":true}}"#;

    fn romfs() -> Option<Romfs> {
        let dir: PB = ootrr_game::test_romfs::path();
        if !dir.join("Pack").is_dir() {
            return None;
        }
        Romfs::open(&dir).ok()
    }

    fn values(extra: &[(&str, J)]) -> Vec<(String, J)> {
        let base: [(&str, J); 3] = [("trigger", J::from("BasicAttack")), ("variation", J::from("Bolt")), ("tell_step", J::from("GetAngry"))];
        base.iter().chain(extra).map(|(k, v)| ((*k).to_string(), v.clone())).collect()
    }

    fn strike(tell: &str, more: &str) -> String {
        format!(r#"{{"op":"behavior","id":"bolt","card":"overhead_strike","values":{{"trigger":"BasicAttack","variation":"Bolt","tell_step":"{tell}"{more}}}}}"#)
    }

    fn run(rf: &mut Romfs, enemy: &str, cards: &[&str]) -> Result<Applied, Fail> {
        let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(enemy)).unwrap()).unwrap();
        let text: String = format!(r#"{{"format":2,"enemy":"{enemy}","base":"{enemy}","changes":[{}]}}"#, cards.join(","));
        let r: Recipe = parse(&text).unwrap();
        apply_recipe(&es, &r, rf)
    }

    fn refusal(r: Result<Applied, Fail>) -> String {
        match r {
            Err(Fail::Refused(e)) => e.text,
            Err(_) => panic!("expected a refusal"),
            Ok(_) => panic!("the recipe was accepted"),
        }
    }

    fn shooter(ap: &Applied) -> Nd {
        let e: &Entry = ap.entries.iter().find(|e| ap.own.contains(&e.name) && e.name.starts_with("Component/ShooterParam/")).unwrap();
        By::parse(&e.data).unwrap().root
    }

    fn rows(ap: &Applied) -> Vec<(u32, String)> {
        let root: Nd = shooter(ap);
        let list: &[Nd] = root.get("ShootableActorSettings").and_then(Nd::as_arr).unwrap();
        list.iter().map(|s| (slot_hash(s).unwrap(), s.get("Actor").and_then(Nd::as_str).unwrap().to_string())).collect()
    }

    fn row(slot: &str, actor: &str) -> (u32, String) {
        (murmur3_32(slot.as_bytes(), 0), pk::work(&pk::actor_file(actor)))
    }

    fn action_root(ap: &Applied) -> Ainb {
        for e in ap.entries.iter().filter(|e| ap.own.contains(&e.name) && e.name.ends_with(".ainb")) {
            let a: Ainb = Ainb::parse(&e.data).unwrap();
            assert!(audit(&a).is_empty(), "{}: {:?}", e.name, audit(&a));
            assert_eq!(a.write().unwrap(), e.data, "{}", e.name);
        }
        let e: &Entry = ap.entries.iter().find(|e| ap.own.contains(&e.name) && e.name.ends_with(".action.root.ainb")).unwrap();
        Ainb::parse(&e.data).unwrap()
    }

    fn vector(a: &Ainb, el: usize, name: &str) -> Vec<u8> {
        a.input(VEC3, a.find_in(el, VEC3, name).unwrap()).unwrap().val.to_vec()
    }

    fn source(a: &Ainb, el: usize, name: &str) -> usize {
        usize::try_from(a.input(VEC3, a.find_in(el, VEC3, name).unwrap()).unwrap().src).unwrap()
    }

    #[test]
    fn feat_overhead_strike_refuses_missing_and_out_of_range_values() {
        assert!(read(&values(&[]), 0).is_ok());
        for good in [("fire_at", J::Int(22)), ("fire_at", J::Int(180)), ("damage", J::Int(0)), ("anchor", J::from("self")), ("height", J::Num(1.0))] {
            assert!(read(&values(std::slice::from_ref(&good)), 0).is_ok(), "{good:?}");
        }
        for bad in [
            ("trigger", J::from("")),
            ("variation", J::from("")),
            ("variation", J::from("A:B")),
            ("tell_step", J::from("")),
            ("slot", J::from("")),
            ("recover_as", J::from("")),
            ("chance", J::Int(0)),
            ("chance", J::Int(101)),
            ("fire_at", J::Int(21)),
            ("fire_at", J::Int(181)),
            ("height", J::Num(0.5)),
            ("height", J::Num(10.5)),
            ("drop_speed", J::Int(0)),
            ("drop_speed", J::Int(31)),
            ("damage", J::Int(-1)),
            ("damage", J::Int(17)),
            ("recovery", J::Int(11)),
            ("recovery", J::Int(121)),
            ("anchor", J::from("ceiling")),
        ] {
            assert!(matches!(read(&values(std::slice::from_ref(&bad)), 0), Err(Fail::Refused(_))), "{bad:?}");
        }
    }

    fn posed(extra: &[(&str, J)]) -> Vec<(String, J)> {
        let base: [(&str, J); 5] = [
            ("trigger", J::from("BasicAttack")),
            ("variation", J::from("Bolt")),
            ("tell_as", J::from("Walk_Attacker")),
            ("tell_frames", J::Int(55)),
            ("fire_at", J::Int(36)),
        ];
        base.iter().chain(extra).map(|(k, v)| ((*k).to_string(), v.clone())).collect()
    }

    #[test]
    fn feat_overhead_strike_takes_exactly_one_kind_of_warning() {
        for good in [("tell_frames", J::Int(36)), ("tell_frames", J::Int(180)), ("charge_fx", J::from("Attack"))] {
            assert!(read(&posed(std::slice::from_ref(&good)), 0).is_ok(), "{good:?}");
        }
        for bad in [
            ("tell_step", J::from("GetAngry")),
            ("tell_as", J::from("")),
            ("tell_as", J::from("Walk Attacker")),
            ("tell_as", J::from("A".repeat(65).as_str())),
            ("tell_frames", J::Int(0)),
            ("tell_frames", J::Int(21)),
            ("tell_frames", J::Int(35)),
            ("tell_frames", J::Int(181)),
        ] {
            assert!(matches!(read(&posed(std::slice::from_ref(&bad)), 0), Err(Fail::Refused(_))), "{bad:?}");
        }
        assert!(matches!(read(&values(&[("tell_frames", J::Int(55))]), 0), Err(Fail::Refused(_))));
    }

    #[test]
    fn feat_overhead_strike_warns_with_a_pose_and_an_effect_that_always_fades() {
        let Some(mut rf) = romfs() else { return };
        let card = |fx: &str| -> String {
            format!(r#"{{"op":"behavior","id":"bolt","card":"overhead_strike","values":{{"trigger":"BasicAttack","variation":"Bolt","tell_as":"Walk_Attacker","tell_frames":55,"fire_at":36,"recover_as":"Walk","charge_fx":"{fx}"}}}}"#)
        };
        let wrong: String = refusal(run(&mut rf, "Enemy_Guay", &[&card("NoSuchKey")]));
        assert!(wrong.contains("no key \"NoSuchKey\""), "{wrong}");
        for (fx_key, cues, fades) in [("", 0, 0), ("Attack", 1, 2)] {
            let a: Ainb = action_root(&run(&mut rf, "Enemy_Guay", &[&card(fx_key)]).unwrap());
            let kids = |i: usize| -> Vec<usize> { a.params[i].group(2).iter().map(|p| p.a as usize).collect() };
            let under = |top: usize| -> Vec<usize> {
                let mut out: Vec<usize> = vec![top];
                let mut at: usize = 0;
                while at < out.len() {
                    out.extend(kids(out[at]));
                    at += 1;
                }
                out
            };
            let count = |top: usize, name: &str| -> usize { under(top).into_iter().filter(|&i| a.el_name(i) == name).count() };
            let phases: Vec<usize> = kids(a.cmd_root("BasicAttack:Bolt").unwrap());
            let &[enter, update, leave] = phases.as_slice() else { panic!("expected three phases") };
            assert_eq!(a.el_name(enter), "Cct.ResetForwardSpeed.module");
            let &[warn, open] = kids(update).as_slice() else { panic!("expected a warning and an opening") };
            let parts: Vec<usize> = kids(warn);
            assert_eq!(parts.len(), 2 + cues);
            assert_eq!(a.prop_s32(warn, "ResultPolicy"), Some(1));
            assert_eq!(a.prop_s32(parts[0], "ResultPolicy"), Some(1));
            let &[pose, _] = kids(parts[0]).as_slice() else { panic!("expected a pose and a turn") };
            let &[timer, play] = kids(pose).as_slice() else { panic!("expected a timer and an animation") };
            assert_eq!(a.prop_f32(timer, "BaseFrameTime"), Some(55.0));
            assert_eq!(a.prop_str(play, "ASCommand"), Some("Walk_Attacker"));
            assert_eq!(count(parts[0], "ExecutePhysicsSetForwardDir"), 1);
            assert_eq!(count(parts[1], SHOOT), 1);
            assert_eq!(a.prop_f32(kids(kids(parts[1])[0])[0], "BaseFrameTime"), Some(36.0));
            assert_eq!((count(warn, fx::EMIT), count(open, fx::FADE), count(leave, fx::FADE)), (cues, fades / 2, fades / 2));
            assert_eq!(count(leave, SLEEP), 1);
            for i in a.find_els(fx::EMIT).into_iter().filter(|&i| under(warn).contains(&i)) {
                assert_eq!(a.in_str(i, "XLinkKeyName"), Some(fx_key));
            }
        }
    }

    #[test]
    fn feat_overhead_strike_drops_one_named_slot_above_the_anchor() {
        let Some(mut rf) = romfs() else { return };
        let actor: String = format!("{THUNDER}_{SHELL}_Ootrr");
        for (more, query, in_root) in [
            (r#","height":2.5,"drop_speed":6.0,"damage":7"#, "QueryTargetGetTargetInfoActor", false),
            (r#","height":2.5,"drop_speed":6.0,"damage":7,"anchor":"self","in_action_root":true"#, "QueryActorGetPosition", true),
        ] {
            let ap: Applied = run(&mut rf, SHELL, &[&strike("GetAngry", more)]).unwrap();
            assert!(ap.notes.is_empty(), "{:?}", ap.notes);
            let mut slots: Vec<(u32, String)> = vec![row("Thunder", &actor)];
            if in_root {
                slots.push(row("ThunderWave", &format!("{actor}_0")));
            }
            assert_eq!(rows(&ap), slots);
            assert!(shooter(&ap).get("$parent").is_none());
            let a: Ainb = action_root(&ap);
            assert!(a.cmd_root("BasicAttack:Bolt").is_some());
            assert_eq!(ap.own.iter().any(|p| p.ends_with(".actionseq.root.ainb")), !in_root);
            let named = |name: &str| -> Vec<usize> { a.find_els(name).into_iter().filter(|&i| a.in_str(i, "ActorName") == Some("Thunder")).collect() };
            let &[ready] = named(PREPARE).as_slice() else { panic!("expected one prepare") };
            let &[fire] = named(SHOOT).as_slice() else { panic!("expected one shot") };
            let sleeps: Vec<usize> = a.find_els(SLEEP);
            assert_eq!(sleeps.len(), if in_root { 3 } else { 1 });
            for el in sleeps.into_iter().chain([ready, fire]) {
                assert_eq!(a.in_str(el, "ActorName"), Some("Thunder"));
            }
            assert_eq!(vector(&a, fire, "InitVel"), gohma::xyz(0.0, -6.0, 0.0));
            let spot: usize = source(&a, ready, "PreparePos");
            assert_eq!(vector(&a, spot, "InputB"), gohma::xyz(0.0, 2.5, 0.0));
            let from: usize = source(&a, spot, "InputA");
            assert_eq!(a.el_name(from), query);
            if !in_root {
                assert_eq!(a.prop_bool(from, "OutputOnlyOnEnter"), Some(true));
            }
            let &[hold] = a.find_els(HOLD).as_slice() else { panic!("expected one hold") };
            assert_eq!(a.in_str(hold, "ShootableActorName"), Some("Thunder"));
            assert_eq!(source(&a, hold, "StartPos"), spot);
            let kids = |i: usize| -> Vec<usize> { a.params[i].group(2).iter().map(|p| p.a as usize).collect() };
            let hover: usize = a.parent_of(hold).unwrap().0;
            let parts: Vec<usize> = kids(hover);
            assert_eq!(parts[1..], [ready, hold]);
            assert_eq!(a.prop_f32(parts[0], "BaseFrameTime"), Some(50.0));
            let (branch, _): (usize, usize) = a.parent_of(hover).unwrap();
            assert_eq!(kids(branch)[..2], [hover, fire], "the bolt must hover for the whole warning and then drop");
            assert_eq!(ap.extra_packs.len(), 2);
            assert_eq!(ap.extra_packs[0].actor, actor);
            let attack: String = format!("GameBalance/AttackParam/{actor}.game__gamebalance__AttackParam.bgyml");
            let power: By = By::parse(&find_entry(&ap.extra_packs[0].entries, &attack).unwrap().data).unwrap();
            assert_eq!(power.root.get("BaseAttackPower"), Some(&Nd::I32(7)));
        }
    }

    fn bodies(pack: &crate::fight::apply::ExtraPack) -> Vec<Nd> {
        let physics: String = refd_opt(&pack.entries, &pk::actor_file(&pack.actor), "Components/PhysicsRef").unwrap();
        let set: String = refd_opt(&pack.entries, &physics, "ControllerSetPath").unwrap();
        let y: By = By::parse(&find_entry(&pack.entries, &set).unwrap().data).unwrap();
        let rows: &[Nd] = y.root.get("RigidBodyEntityNamePathAry").and_then(Nd::as_arr).unwrap();
        rows.iter()
            .map(|r| {
                let path: String = resolve_ref(r.get("FilePath").and_then(Nd::as_str).unwrap()).unwrap();
                By::parse(&find_entry(&pack.entries, &path).unwrap().data).unwrap().root
            })
            .collect()
    }

    #[test]
    fn feat_overhead_strike_bolt_and_shockwaves_ignore_water_like_the_octorok_rock() {
        let Some(mut rf) = romfs() else { return };
        let rock: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of("Octorok_Bullet")).unwrap()).unwrap();
        let native: By = By::parse(&find_entry(&rock, "Phive/RigidBodyEntityParam/Octorok_Bullet.phive__RigidBodyEntityParam.bgyml").unwrap().data).unwrap();
        let ap: Applied = run(&mut rf, SHELL, &[&strike("GetAngry", "")]).unwrap();
        let bolt: String = format!("{THUNDER}_{SHELL}_Ootrr");
        let wave: String = format!("{bolt}_0");
        for (name, mask) in [(&bolt, "InvertHitOnlyPlayer"), (&wave, "HitOnlyGround")] {
            let pack: &crate::fight::apply::ExtraPack = ap.extra_packs.iter().find(|p| p.actor == *name).unwrap();
            let all: Vec<Nd> = bodies(pack);
            assert_eq!(all.len(), 1, "{name}");
            assert_eq!(all[0].get("EnableLayerHitMask").and_then(Nd::as_str), Some(mask));
            for key in ["BuoyancySettingMethod", "WaterFlowScale", "WaterResistanceScale"] {
                assert_eq!(all[0].get(key), native.root.get(key), "{name} {key}");
            }
            for e in &pack.base {
                assert_eq!(find_entry(&pack.entries, &e.name).unwrap().data, e.data, "{} changed", e.name);
            }
        }
        let pack: &crate::fight::apply::ExtraPack = ap.extra_packs.iter().find(|p| p.actor == bolt).unwrap();
        let path: String = refd_opt(&pack.entries, &pk::actor_file(&bolt), "Components/ShooterRef").unwrap();
        let shooter: By = By::parse(&find_entry(&pack.entries, &path).unwrap().data).unwrap();
        let [row] = shooter.root.get("ShootableActorSettings").and_then(Nd::as_arr).unwrap() else { panic!("expected one shockwave setting") };
        assert_eq!(slot_hash(row), Some(murmur3_32(b"Shockwave", 0)));
        assert_eq!(row.get("MaxActors"), Some(&Nd::I32(6)));
        assert_eq!(row.get("Actor").and_then(Nd::as_str), Some(pk::work(&pk::actor_file(&wave)).as_str()));
    }

    #[test]
    fn feat_overhead_strike_above_itself_falls_through_bodies_to_the_ground() {
        let Some(mut rf) = romfs() else { return };
        let bolt: String = format!("{THUNDER}_{SHELL}_Ootrr");
        for (more, mask) in [("", "InvertHitOnlyPlayer"), (r#","anchor":"self""#, "HitOnlyGround")] {
            let ap: Applied = run(&mut rf, SHELL, &[&strike("GetAngry", more)]).unwrap();
            let pack: &crate::fight::apply::ExtraPack = ap.extra_packs.iter().find(|p| p.actor == bolt).unwrap();
            let all: Vec<Nd> = bodies(pack);
            let [body] = all.as_slice() else { panic!("expected one body") };
            assert_eq!(body.get("EnableLayerHitMask").and_then(Nd::as_str), Some(mask));
            assert_eq!(body.get("LayerEntity").and_then(Nd::as_str), Some("Object"));
            assert_eq!(body.get("SubLayerEntity").and_then(Nd::as_str), Some("AttackHitEnemy"));
        }
    }

    #[test]
    fn bug_spawned_shockwaves_without_a_time_limit_keep_the_next_bolt_from_dropping() {
        let Some(mut rf) = romfs() else { return };
        let bolt: String = format!("{THUNDER}_{SHELL}_Ootrr");
        let wave: String = format!("{bolt}_0");
        let limits = |es: &[Entry], actor: &str| -> (Option<bool>, Option<f32>, Option<f32>) {
            let path: String = refd_opt(es, &pk::actor_file(actor), "Components/ShootableRef").unwrap();
            let y: By = By::parse(&find_entry(es, &path).unwrap().data).unwrap();
            let on: Option<bool> = match y.root.get("StraightShootStateTimeOut") {
                Some(Nd::Bool(b)) => Some(*b),
                _ => None,
            };
            let num = |key: &str| -> Option<f32> {
                match y.root.get(key) {
                    Some(Nd::F32(v)) => Some(*v),
                    _ => None,
                }
            };
            (on, num("StraightShootStateTimeOutTime"), num("StraightSleepRange"))
        };
        let vanilla: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of("PhantomGanon_Bullet_Thunder_Shockwave")).unwrap()).unwrap();
        assert_eq!(limits(&vanilla, "PhantomGanon_Bullet_Thunder_Shockwave"), (Some(false), Some(60.0), Some(-1.0)));
        for (more, spawning) in [("", 2), (r#","anchor":"self""#, 0)] {
            let ap: Applied = run(&mut rf, SHELL, &[&strike("GetAngry", more)]).unwrap();
            let pack = |name: &str| -> &crate::fight::apply::ExtraPack { ap.extra_packs.iter().find(|p| p.actor == name).unwrap() };
            assert_eq!(limits(&pack(&wave).entries, &wave), (Some(true), Some(120.0), Some(-1.0)));
            let es: &[Entry] = &pack(&bolt).entries;
            let info: String = refd_opt(es, &pk::actor_file(&bolt), "Components/AIInfoRef").unwrap();
            let brain: Ainb = Ainb::parse(&find_entry(es, &ain_ref_opt(es, &info, "RootAIRef").unwrap()).unwrap().data).unwrap();
            assert!(audit(&brain).is_empty(), "{:?}", audit(&brain));
            let sleep: usize = brain.find_els("OneShotShootableRequestSleep")[0];
            let (steps, _): (usize, usize) = brain.parent_of(sleep).unwrap();
            let kids = |i: usize| -> Vec<usize> { brain.params[i].group(2).iter().map(|p| p.a as usize).collect() };
            assert_eq!(kids(steps).last(), Some(&sleep));
            assert_eq!(kids(steps).len(), 3 + spawning);
        }
    }

    #[test]
    fn bug_a_landed_bolt_that_never_sleeps_keeps_the_next_one_from_dropping() {
        let Some(mut rf) = romfs() else { return };
        let bolt: String = format!("{THUNDER}_{SHELL}_Ootrr");
        let shootable = |es: &[Entry], actor: &str| -> Nd {
            let path: String = refd_opt(es, &pk::actor_file(actor), "Components/ShootableRef").unwrap();
            By::parse(&find_entry(es, &path).unwrap().data).unwrap().root
        };
        let vanilla: Nd = shootable(&sarc::parse(&rf.read_zs(&pk::pack_of(THUNDER)).unwrap()).unwrap(), THUNDER);
        for key in ["IsStationaryByGroundContact", "StraightShootStateTimeOut", "StraightShootStateTimeOutTime", "StraightSleepRange"] {
            assert!(vanilla.get(key).is_none(), "{key}");
        }
        for more in ["", r#","anchor":"self""#] {
            let ap: Applied = run(&mut rf, SHELL, &[&strike("GetAngry", &format!(r#","height":3.5,"drop_speed":10.0{more}"#))]).unwrap();
            let es: &[Entry] = &ap.extra_packs.iter().find(|p| p.actor == bolt).unwrap().entries;
            let ours: Nd = shootable(es, &bolt);
            assert_eq!(ours.get("IsStationaryByGroundContact"), Some(&Nd::Bool(true)));
            assert_eq!(ours.get("StraightShootStateTimeOut"), Some(&Nd::Bool(true)));
            assert_eq!(ours.get("StraightShootStateTimeOutTime"), Some(&Nd::F32(75.0)));
            if more.is_empty() {
                continue;
            }
            let info: String = refd_opt(es, &pk::actor_file(&bolt), "Components/AIInfoRef").unwrap();
            let brain: Ainb = Ainb::parse(&find_entry(es, &ain_ref_opt(es, &info, "RootAIRef").unwrap()).unwrap().data).unwrap();
            let kids = |i: usize| -> Vec<usize> { brain.params[i].group(2).iter().map(|p| p.a as usize).collect() };
            let (landing, _): (usize, usize) = brain.parent_of(brain.find_els("OneShotPhysicsSetLinearVelocity")[0]).unwrap();
            let (guard, _): (usize, usize) = brain.parent_of(landing).unwrap();
            let (states, _): (usize, usize) = brain.parent_of(guard).unwrap();
            for (state, frames) in [(2u32, 75.0), (3u32, 32.0)] {
                let plug: usize = brain.params[states].group(2).iter().position(|p| p.extra[4..8] == state.to_le_bytes()).unwrap();
                let &[_, end] = kids(kids(states)[plug]).as_slice() else { panic!("expected the old step and a timer") };
                let &[wait, sleep] = kids(end).as_slice() else { panic!("expected a wait and a sleep") };
                assert_eq!(brain.prop_f32(wait, "BaseFrameTime"), Some(frames));
                assert_eq!(brain.el_name(sleep), "OneShotShootableRequestSleep");
            }
            let a: Ainb = action_root(&ap);
            let wave: usize = a.find_els(SHOOT).into_iter().find(|&i| a.in_str(i, "ActorName") == Some("ThunderWave")).unwrap();
            let steps: Vec<usize> = a.params[a.parent_of(wave).unwrap().0].group(2).iter().map(|p| p.a as usize).collect();
            let at: usize = steps.iter().position(|&k| k == wave).unwrap();
            assert_eq!(a.prop_f32(steps[at + 1], "BaseFrameTime"), Some(15.0));
            assert_eq!((a.el_name(steps[at + 2]), a.in_str(steps[at + 2], "ActorName")), (SLEEP, Some("Thunder")));
        }
    }

    #[test]
    fn bug_the_ground_shot_of_a_strike_above_itself_runs_straight_at_the_target() {
        let Some(mut rf) = romfs() else { return };
        let card = |frames: i32| -> String {
            format!(r#"{{"op":"behavior","id":"bolt","card":"overhead_strike","values":{{"trigger":"BasicAttack","variation":"Bolt","tell_as":"AttackAfter","tell_frames":{frames},"fire_at":80,"height":3.5,"drop_speed":10.0,"anchor":"self","in_action_root":true}}}}"#)
        };
        let short: String = refusal(run(&mut rf, "Enemy_Bari", &[&card(149)]));
        assert!(short.contains("use at least 150 for tell_frames"), "{short}");
        let a: Ainb = action_root(&run(&mut rf, "Enemy_Bari", &[&card(150)]).unwrap());
        let named = |name: &str| -> usize { a.find_els(name).into_iter().find(|&i| a.in_str(i, "ActorName") == Some("ThunderWave")).unwrap() };
        let (ready, fire): (usize, usize) = (named(PREPARE), named(SHOOT));
        let kids = |i: usize| -> Vec<usize> { a.params[i].group(2).iter().map(|p| p.a as usize).collect() };
        let steps: Vec<usize> = kids(a.parent_of(fire).unwrap().0);
        let at: usize = steps.iter().position(|&k| k == fire).unwrap();
        assert_eq!(steps[at - 1], ready);
        assert_eq!(a.prop_f32(steps[at - 2], "BaseFrameTime"), Some(50.0));
        assert_eq!(a.el_name(steps[at - 3]), SHOOT);
        let floor: usize = source(&a, ready, "PreparePos");
        assert_eq!(a.el_name(floor), GROUND);
        let vel: usize = source(&a, fire, "InitVel");
        assert_eq!(a.el_name(vel), "QueryMathMulF32AndVector3f");
        let dir: usize = source(&a, vel, "Vector");
        assert_eq!(a.prop_bool(dir, "CalcOnXZPlane"), Some(true));
        assert_eq!(a.el_name(source(&a, dir, "StartPosition")), "QueryActorGetPosition");
        assert_eq!(a.el_name(source(&a, dir, "TargetPosition")), "QueryTargetGetTargetInfoActor");
        let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of("Enemy_Bari")).unwrap()).unwrap();
        let vanilla: Ainb = Ainb::parse(&find_entry(&es, "AI/Bari.action.interruptlightshock.module.ainb").unwrap().data).unwrap();
        let pins = |g: &Ainb, el: usize| -> Vec<Vec<String>> { g.slots(el).iter().map(|k| k.iter().map(|s| s.name.to_string()).collect()).collect() };
        assert_eq!(pins(&a, floor), pins(&vanilla, vanilla.find_els(GROUND)[0]));
    }

    #[test]
    fn feat_overhead_strike_pulses_replay_the_warning_while_the_bolt_drops() {
        let Some(mut rf) = romfs() else { return };
        for bad in [("tell_pulses", J::Int(0)), ("tell_pulses", J::Int(9)), ("tell_pulses", J::Int(5))] {
            assert!(matches!(read(&posed(std::slice::from_ref(&bad)), 0), Err(Fail::Refused(_))), "{bad:?}");
        }
        assert!(matches!(read(&values(&[("tell_pulses", J::Int(2))]), 0), Err(Fail::Refused(_))));
        let card = |more: &str| -> String {
            format!(r#"{{"op":"behavior","id":"bolt","card":"overhead_strike","values":{{"trigger":"BasicAttack","variation":"Bolt","tell_as":"AttackAfter","tell_frames":160,"fire_at":80,"charge_fx":"CounterAttack","anchor":"self","in_action_root":true{more}}}}}"#)
        };
        let plain: Vec<u8> = action_root(&run(&mut rf, "Enemy_Bari", &[&card("")]).unwrap()).write().unwrap();
        let once: Vec<u8> = action_root(&run(&mut rf, "Enemy_Bari", &[&card(r#","tell_pulses":1"#)]).unwrap()).write().unwrap();
        assert_eq!(plain, once);
        for (more, lengths) in [(r#","tell_pulses":4"#, vec![40.0, 40.0, 40.0, 40.0]), (r#","tell_pulses":3"#, vec![53.0, 53.0, 54.0])] {
            let a: Ainb = action_root(&run(&mut rf, "Enemy_Bari", &[&card(more)]).unwrap());
            let kids = |i: usize| -> Vec<usize> { a.params[i].group(2).iter().map(|p| p.a as usize).collect() };
            let &[_, update, _] = kids(a.cmd_root("BasicAttack:Bolt").unwrap()).as_slice() else { panic!("expected three phases") };
            let warn: usize = kids(update)[0];
            let &[tell, branch] = kids(warn).as_slice() else { panic!("expected the warning and the drop side by side") };
            let &[wait, hover, fire, ..] = kids(branch).as_slice() else { panic!("expected a wait, a hover and a drop") };
            let before: f32 = a.prop_f32(wait, "BaseFrameTime").unwrap() + a.prop_f32(kids(hover)[0], "BaseFrameTime").unwrap();
            assert_eq!(before, 80.0);
            assert_eq!(a.el_name(fire), SHOOT);
            let steps: Vec<usize> = kids(kids(tell)[0]);
            assert_eq!(steps.len(), lengths.len());
            for (i, (&step, frames)) in steps.iter().zip(&lengths).enumerate() {
                let &[pose, glow] = kids(step).as_slice() else { panic!("expected a pose and a glow") };
                let &[timer, play] = kids(pose).as_slice() else { panic!("expected a timer and an animation") };
                assert_eq!(a.prop_f32(timer, "BaseFrameTime"), Some(*frames));
                assert_eq!(a.prop_str(play, "ASCommand"), Some("AttackAfter"));
                assert_eq!(a.prop_bool(play, "IsIgnoreSameCommand"), Some(false));
                let glows: Vec<usize> = if i == 0 { vec![glow] } else { kids(glow) };
                let names: Vec<&str> = glows.iter().map(|&g| a.el_name(g)).collect();
                assert_eq!(names, if i == 0 { vec![fx::EMIT] } else { vec![fx::FADE, fx::EMIT] });
            }
        }
    }

    #[test]
    fn feat_overhead_strike_bolt_hits_for_its_damage_without_multipliers() {
        let Some(mut rf) = romfs() else { return };
        let ap: Applied = run(&mut rf, SHELL, &[&strike("GetAngry", r#","damage":4"#)]).unwrap();
        let bolt: String = format!("{THUNDER}_{SHELL}_Ootrr");
        let pack: &crate::fight::apply::ExtraPack = ap.extra_packs.iter().find(|p| p.actor == bolt).unwrap();
        let file: String = format!("GameBalance/AttackParam/{bolt}.game__gamebalance__AttackParam.bgyml");
        let power: By = By::parse(&find_entry(&pack.entries, &file).unwrap().data).unwrap();
        assert_eq!(power.root.get("BaseAttackPower"), Some(&Nd::I32(4)));
        for row in power.root.get("AttackParams").and_then(Nd::as_arr).unwrap() {
            assert_eq!(row.get("DamageMultiplier"), Some(&Nd::F32(1.0)));
        }
        let brain: Ainb = Ainb::parse(&find_entry(&pack.entries, "AI/PhantomGanon_Bullet_Thunder.root.ainb").unwrap().data).unwrap();
        let &[attack] = brain.find_els("ExecuteSensorHitSetupAttack").as_slice() else { panic!("expected one attack setup") };
        let shots: Ainb = action_root(&ap);
        let &[fire] = shots.find_els(SHOOT).as_slice() else { panic!("expected one shot") };
        for (a, el, add) in [(&brain, attack, "ExtraDamage"), (&shots, fire, "AddDamage")] {
            assert_eq!(a.input(0, a.find_in(el, 0, add).unwrap()).unwrap().val, 0i32.to_le_bytes());
            assert_eq!(a.input(2, a.find_in(el, 2, "DamageRate").unwrap()).unwrap().val, 1.0f32.to_le_bytes());
        }
    }

    #[test]
    fn feat_overhead_strike_pins_match_the_vanilla_thunder_nodes() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of("Enemy_DungeonBoss_PhantomGanon")).unwrap()).unwrap();
        let vanilla: Ainb = Ainb::parse(&find_entry(&es, "AI/PhantomGanon.action.ridejumpattack.module.ainb").unwrap().data).unwrap();
        let ours: Ainb = action_root(&run(&mut rf, SHELL, &[&strike("GetAngry", "")]).unwrap());
        let pins = |a: &Ainb, name: &str| -> Vec<Vec<String>> {
            let el: usize = a.find_els(name)[0];
            a.slots(el).iter().map(|g| g.iter().map(|s| s.name.to_string()).collect()).collect()
        };
        for name in [PREPARE, SHOOT, HAS_PREPARED, SLEEP_PREPARED] {
            assert_eq!(pins(&ours, name), pins(&vanilla, name), "{name}");
        }
    }

    #[test]
    fn feat_overhead_strike_and_projectile_attack_keep_separate_slots_in_both_orders() {
        let Some(mut rf) = romfs() else { return };
        let bolt: String = strike("GetAngry", "");
        let thunder: (u32, String) = row("Thunder", &format!("{THUNDER}_{SHELL}_Ootrr"));
        let pearl: (u32, String) = row("Octorok_Bullet", &format!("Octorok_Bullet_{SHELL}_Ootrr"));
        for (cards, want) in [([bolt.as_str(), PEARL], [&thunder, &pearl]), ([PEARL, bolt.as_str()], [&pearl, &thunder])] {
            let ap: Applied = run(&mut rf, SHELL, &cards).unwrap();
            assert_eq!(rows(&ap).iter().collect::<Vec<_>>(), want);
            assert_eq!(ap.extra_packs.len(), 3);
            let a: Ainb = action_root(&ap);
            assert!(a.cmd_root("BasicAttack:Bolt").is_some() && a.cmd_root("BasicAttack:Pearl").is_some());
        }
    }

    #[test]
    fn feat_overhead_strike_projectile_name_allows_stacking_two_strikes() {
        let Some(mut rf) = romfs() else { return };
        let first: String = strike("GetAngry", r#","projectile_name":"First""#);
        let second: String = r#"{"op":"behavior","id":"bolt2","card":"overhead_strike","values":{"trigger":"BasicAttack","variation":"BoltTwo","slot":"ThunderTwo","projectile_name":"Second","chance":30,"tell_step":"GetAngry","fire_at":24,"height":9.0}}"#.to_string();
        let ap: Applied = run(&mut rf, SHELL, &[first.as_str(), second.as_str()]).unwrap();
        let a: Ainb = action_root(&ap);
        assert!(audit(&a).is_empty(), "{:?}", audit(&a));
        assert!(a.cmd_root("BasicAttack:Bolt").is_some());
        assert!(a.cmd_root("BasicAttack:BoltTwo").is_some());
        assert_eq!(ap.extra_packs.len(), 4);
        assert!(ap.extra_packs.iter().any(|p| p.actor.contains("First")));
        assert!(ap.extra_packs.iter().any(|p| p.actor.contains("Second")));
    }

    #[test]
    fn feat_overhead_strike_narrows_only_donors_that_hit_other_enemies() {
        let Some(mut rf) = romfs() else { return };
        let beam: &str = r#","donor_actor":"Enemy_Beamos","donor_projectile":"BeamosBeam","slot":"Beam""#;
        for (donor, spare, narrowed) in [("", true, false), ("", false, false), (beam, true, true), (beam, false, false)] {
            let ap: Applied = run(&mut rf, SHELL, &[&strike("GetAngry", &format!(r#"{donor},"spare_enemies":{spare}"#))]).unwrap();
            let own: bool = ap.extra_packs[0].entries.iter().any(|e| e.name.contains("_Ootrr_EnemyAttack_"));
            assert_eq!(own, narrowed, "{donor:?} {spare}");
        }
    }

    #[test]
    fn feat_overhead_strike_keeps_vanilla_slots_and_refuses_bad_actions_and_names() {
        let Some(mut rf) = romfs() else { return };
        let ap: Applied = run(&mut rf, "Enemy_Dodongo", &[&strike("Discover", "")]).unwrap();
        let got: Vec<(u32, String)> = rows(&ap);
        assert!(got.len() > 1, "{got:?}");
        assert_eq!(got.last(), Some(&row("Thunder", &format!("{THUNDER}_Enemy_Dodongo_Ootrr"))));
        action_root(&ap);
        let missing: String = refusal(run(&mut rf, SHELL, &[&strike("NoSuchAction", "")]));
        assert!(missing.contains("no NoSuchAction action to warn with"), "{missing}");
        let twice: String = refusal(run(&mut rf, SHELL, &[&strike("GetAngry", ""), &strike("GetAngry", "").replace(r#""id":"bolt""#, r#""id":"again""#).replace("Bolt", "Again")]));
        assert!(twice.contains("already has a shooter slot named Thunder"), "{twice}");
        let wrong: String = refusal(run(&mut rf, SHELL, &[&strike("GetAngry", r#","donor_projectile":"BeamosBeam""#)]));
        assert!(wrong.contains("does not shoot BeamosBeam"), "{wrong}");
    }

    #[test]
    fn feat_overhead_strike_min_distance_gates_dispatch_and_refuses_bad_values() {
        let Some(mut rf) = romfs() else { return };
        let ap: Applied = run(&mut rf, SHELL, &[&strike("GetAngry", r#","min_distance":5.0"#)]).unwrap();
        let mut saw_gate: bool = false;
        for e in ap.entries.iter().filter(|e| e.name.ends_with(".ainb")) {
            let a: Ainb = Ainb::parse(&e.data).unwrap();
            assert!(crate::ainb::audit(&a).is_empty(), "{}: {:?}", e.name, crate::ainb::audit(&a));
            if a.find_els("QueryMathLessOrEqualF32").into_iter().any(|i| {
                a.find_in(i, 2, "F32Base")
                    .and_then(|g| a.input(2, g))
                    .is_some_and(|x| x.val == 5.0f32.to_le_bytes())
            }) {
                saw_gate = true;
            }
        }
        assert!(saw_gate, "overhead_strike missing 5.0 m min_distance gate");
        let bad: String = refusal(run(&mut rf, SHELL, &[&strike("GetAngry", r#","min_distance":0.2"#)]));
        assert!(bad.contains("min_distance"), "{bad}");
    }
}
