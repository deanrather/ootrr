use super::chains::{find_bb_bool_table, pose, tuned_copy};
use super::combat::{attach_shooter_pack, derived_projectile_name, Conversion, CONVERSION_ELEMENTS};
use super::feints::{build_play, counter, patch_dispatch, timed, IDLE};
use super::poe::add_modc;
use super::steer::{f32_le, face_target, live_target, query, s32_le, toward, MAT33, U32_PTR, VEC3};
use super::*;
use crate::ainb::graft::{add_command, valid_command_name};
use crate::difficulty::elink::{self, Link};

const STATE: u16 = 500;
const MODULE_CALL: u8 = 2;
const MAT34: &str = "const sead::Matrix34f";
const OVERWRITE: &str = "bb::OverwriteParam";
const RESET_SPEED: &str = "Cct.ResetForwardSpeed.module";
const PREPARE: &str = "ExecuteShooterPrepare";
const SHOOT: &str = "OneShotShooterShoot";
const SLEEP_PREPARED: &str = "OneShotPrapreShooterSleep";
const HAS_PREPARED: &str = "QueryShooterHasPreparedActor";

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "projectile_attack",
    name: "Projectile Attack",
    summary: "Give an enemy without a shooter a new ranged attack: stop and face the target, show a borrowed projectile on a bone, shoot it at the target, then leave an opening.",
    params: &[
        ParamDef { key: "trigger", title: "Trigger action", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("BasicAttack"), tried: Tried::No, choices: &[], note: "Action command whose pool the shot joins." },
        ParamDef { key: "variation", title: "Variation name", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Shot"), tried: Tried::No, choices: &[], note: "Variation suffix of the new command (<verb>:<variation>)." },
        ParamDef { key: "chance", title: "Shot chance", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(25), tried: Tried::No, choices: &[], note: "0 to 100 chance to shoot instead of the trigger action." },
        ParamDef { key: "donor_actor", title: "Shooter donor actor", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Enemy_Poe_Hyrule"), tried: Tried::No, choices: &[], note: "Actor whose ShooterParam is copied onto this enemy." },
        ParamDef { key: "donor_projectile", title: "Donor projectile actor", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("PoeHyrule_Bullet_FireBall"), tried: Tried::No, choices: &[], note: "Projectile actor cloned for this enemy. Its own flight and range are kept." },
        ParamDef { key: "projectile_name", title: "Projectile name override", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Leave empty to derive a unique projectile name from the enemy id." },
        ParamDef { key: "slot", title: "Shooter slot name", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("FireBall"), tried: Tried::No, choices: &[], note: "Name whose hash is the KeyHash of the donor's first shooter setting." },
        ParamDef { key: "bone", title: "Muzzle bone", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Head"), tried: Tried::No, choices: &[], note: "Bone of this enemy that holds the projectile until the shot." },
        ParamDef { key: "lead_step", title: "Lead action", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Optional action command of this enemy played in full before the charge (for example BackFlip, to gain distance). Leave empty to charge at once." },
        ParamDef { key: "charge", title: "Charge length", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(36), tried: Tried::No, choices: &[], note: "12 to 120 frames of standing still with the projectile in view." },
        ParamDef { key: "charge_as", title: "Charge AS command", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Wait"), tried: Tried::No, choices: &[], note: "ASCommand played during the charge." },
        ParamDef { key: "charge_fx", title: "Charge effect key", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Optional effect key of this enemy's own effect user, started with the charge and faded out after the shot or when the attack is interrupted." },
        ParamDef { key: "speed", title: "Shot speed", unit: Unit::MS, ty: Type::F32, default: ParamDefault::F32(10.0), tried: Tried::No, choices: &[], note: "1 to 40 metres a second towards the target." },
        ParamDef { key: "recovery", title: "Opening", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(48), tried: Tried::No, choices: &[], note: "12 to 120 frames after the shot." },
        ParamDef { key: "recover_as", title: "Opening AS command", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Wait"), tried: Tried::No, choices: &[], note: "ASCommand played during the opening." },
        ParamDef { key: "require_bool", title: "Require blackboard bool", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Optional BlackboardParamTable bool key. The shot is never picked while it differs from Required bool value. Needs a fight graph that invokes the trigger itself." },
        ParamDef { key: "require_value", title: "Required bool value", unit: Unit::None, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::No, choices: &[], note: "Required bool value when Require blackboard bool is set." },
        ParamDef { key: "element", title: "Projectile element", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: CONVERSION_ELEMENTS, note: "Leave empty to keep the donor's element. Ice also puts out a burning donor projectile." },
        ParamDef { key: "damage", title: "Projectile damage", unit: Unit::None, ty: Type::S32, default: ParamDefault::S32(0), tried: Tried::No, choices: &[], note: "0 to keep the donor's damage, or 1 to 80. 4 is one heart." },
        ParamDef { key: "elink_user", title: "Projectile effect user", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Leave empty to keep the donor's look, or name an effect user of the game (for example Twinrova_Bullet_IceBullet). Sound and flight stay the donor's." },
    ],
    heap_extra: 0x28000,
};

struct Shot<'a> {
    slot: &'a str,
    bone: &'a str,
    lead: Option<usize>,
    charge: i32,
    charge_as: &'a str,
    charge_fx: &'a str,
    speed: f32,
    recovery: i32,
    recover_as: &'a str,
}

fn key(a: &mut Ainb, s: &str) -> Vec<u8> {
    a.pool.add(s).to_le_bytes().to_vec()
}

fn prepare(a: &mut Ainb, seed: &str, shot: &Shot) -> Res<usize> {
    let slot: Vec<u8> = key(a, shot.slot);
    let bone: Vec<u8> = key(a, shot.bone);
    a.add_node(
        &Spec::node(PREPARE, seed)
            .prop(1, "IsSuccessOnPrepare", hook::flag(false))
            .idle(0, "ShootedIndex", s32_le(-1))
            .idle(1, "IsEnabledAttention", hook::flag(false))
            .constant(1, "IsSetParentChildDependency", hook::flag(true))
            .idle(2, "PrepareScale", f32_le(-1.0))
            .constant(3, "ActorName", slot)
            .constant(3, "TrackBoneName", bone)
            .constant(VEC3, "PreparePos", vec![0; 12])
            .idle_ptr("OverwriteParam", OVERWRITE)
            .idle_ptr("PrepareRot", MAT33)
            .spare(0, "ShootableIndex"),
    )
}

fn velocity(a: &mut Ainb, seed: &str, shot: &Shot) -> Res<usize> {
    let bone: Vec<u8> = key(a, shot.bone);
    let matrix: usize = a.add_node(
        &query("QueryModelGetBoneMatrix34f", &format!("{seed} bone"))
            .prop(1, "IsIgnoreNotBoneExistsError", hook::flag(false))
            .prop(1, "OutputOnlyOnEnter", hook::flag(false))
            .prop(3, "BoneName", bone)
            .spare(1, "IsValid")
            .out_ptr("Mat34F", MAT34),
    )?;
    let muzzle: usize = a.add_node(
        &Spec::query("QueryMathMtx34fToVec3fMat33f", &format!("{seed} muzzle"))
            .linked_ptr("Matrix34f", MAT34, matrix)
            .spare(VEC3, "Translation")
            .spare_ptr("Rotation", MAT33),
    )?;
    backup::feed(a, matrix, muzzle, "Mat34F")?;
    let target: usize = live_target(a, &format!("{seed} target"))?;
    let dir: usize = toward(a, &format!("{seed} direction"), false, (muzzle, "Translation"), (target, "LastUpdatedAttackPos"))?;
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

fn build(a: &mut Ainb, seed: &str, shot: &Shot) -> Res<usize> {
    let reset_file: String = format!("{RESET_SPEED}.ainb");
    if !files(a).contains(&reset_file.as_str()) {
        add_modc(a, &reset_file)?;
    }
    let reset_seed: String = format!("{seed} stop");
    let mut stop: Spec = Spec::node(RESET_SPEED, &reset_seed);
    stop.role = MODULE_CALL;
    let enter: usize = a.add_node(&stop)?;
    let timer: usize = a.add_node(&counter(&format!("{seed} charge timer"), shot.charge as f32))?;
    let cmd: u32 = a.pool.add(shot.charge_as);
    let empty: u32 = a.pool.add("");
    let play: usize = a.add_node(&build_play(&format!("{seed} charge anim"), cmd, empty, false))?;
    let face: usize = face_target(a, &format!("{seed} charge"))?;
    let hold: usize = prepare(a, &format!("{seed} prepare"), shot)?;
    let mut parts: Vec<usize> = vec![timer, play, face, hold];
    if !shot.charge_fx.is_empty() {
        parts.push(fx::cue(a, &format!("{seed} charge glow"), shot.charge_fx)?);
    }
    let charge: usize = a.add_node(&timed(&format!("{seed} charge"), &parts))?;
    let fire: usize = shoot(a, &format!("{seed} shoot"), shot)?;
    let mut open: usize = pose(a, &format!("{seed} opening"), shot.recovery, shot.recover_as)?;
    let mut leave: usize = sleep_unfired(a, &format!("{seed} leave"))?;
    if !shot.charge_fx.is_empty() {
        let after: usize = fx::fade(a, &format!("{seed} glow end"), shot.charge_fx)?;
        open = a.add_node(&timed(&format!("{seed} opening and glow end"), &[open, after]))?;
        let cut: usize = fx::fade(a, &format!("{seed} glow cut"), shot.charge_fx)?;
        leave = a.add_node(&hook::both(&format!("{seed} leave and glow cut"), leave, cut))?;
    }
    let steps: Vec<usize> = shot.lead.into_iter().chain([charge, fire, open]).collect();
    let update: usize = hook::sequence(a, &format!("{seed} steps"), &steps)?;
    a.add_node(
        &Spec::composite(STATE, seed)
            .prop(0, "ChildStateSyncPolicy", s32_le(0))
            .kid(enter, "Enter")
            .kid(update, "Update")
            .kid(leave, "Leave"),
    )
}

fn first_slot(st: &State) -> Option<u32> {
    let path: &str = st.actor_refs.get("ShooterRef")?.strip_prefix('?')?;
    let (_, y): &(String, By) = st.bymls.values().find(|(p, _)| p == path)?;
    match y.root.get("ShootableActorSettings").and_then(Nd::as_arr)?.first()?.get("KeyHash")? {
        Nd::U32(v) => Some(*v),
        Nd::I32(v) => Some(*v as u32),
        _ => None,
    }
}

fn has_effect(es: &[Entry], rf: &mut Romfs, base: &str, key: &str) -> Result<bool, Fail> {
    let Some(path) = refd_opt(es, &pk::actor_file(base), "Components/ELinkRef") else {
        return Ok(false);
    };
    let file: By = By::parse(&find_entry(es, &path)?.data)?;
    let Some(user) = file.root.get("UserName").and_then(Nd::as_str) else {
        return Ok(false);
    };
    let link: Link = Link::parse(&rf.read_zs(elink::FILE)?)?;
    Ok(link.user(user).and_then(|u| link.find_key(u, key)).is_some())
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
    let lead_step: String = param_str(&CARD, values, "lead_step", at)?;
    let charge: i32 = param_s32(&CARD, values, "charge", at)?;
    let charge_as: String = param_str(&CARD, values, "charge_as", at)?;
    let charge_fx: String = param_str(&CARD, values, "charge_fx", at)?;
    let speed: f32 = param_f32(&CARD, values, "speed", at)?;
    let recovery: i32 = param_s32(&CARD, values, "recovery", at)?;
    let recover_as: String = param_str(&CARD, values, "recover_as", at)?;
    let require_bool: String = param_str(&CARD, values, "require_bool", at)?;
    let require_value: bool = param_bool(&CARD, values, "require_value", at)?;
    let element: String = param_str(&CARD, values, "element", at)?;
    let damage: i32 = param_s32(&CARD, values, "damage", at)?;
    let elink_user: String = param_str(&CARD, values, "elink_user", at)?;
    if !(12..=120).contains(&charge) || !(12..=120).contains(&recovery) || !(0..=100).contains(&chance) || !(1.0..=40.0).contains(&speed) {
        return Err(refuse("Use 12 to 120 frames for charge and recovery, 0 to 100 for chance and 1 to 40 for speed".into()).into());
    }
    for (name, v) in [("slot", &slot), ("bone", &bone), ("charge_as", &charge_as), ("recover_as", &recover_as)] {
        if v.is_empty() || v.len() > 64 || !v.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(refuse(format!("Invalid {name} {v:?}")).into());
        }
    }
    let verb: &str = trigger.split_once(':').map_or(trigger.as_str(), |(v, _)| v);
    let command: String = format!("{verb}:{variation}");
    if variation.is_empty() || variation.contains(':') || !valid_command_name(&command) {
        return Err(refuse(format!("Invalid variation name {variation:?}")).into());
    }
    if !require_bool.is_empty() && find_bb_bool_table(es, st, &require_bool).is_none() {
        return Err(refuse(format!("no BlackboardParamTable bool {require_bool}")).into());
    }
    if st.actor_refs.contains_key("ShooterRef") || refd_opt(es, &pk::actor_file(&n.base), "Components/ShooterRef").is_some() {
        return Err(refuse("the enemy already has a shooter".into()).into());
    }
    if !charge_fx.is_empty() && !has_effect(es, rf, &n.base, &charge_fx)? {
        return Err(refuse(format!("the enemy's effect user has no key {charge_fx:?}")).into());
    }
    let projectile: String = derived_projectile_name(&donor_projectile, &n.enemy, &raw_name);
    let convert: Conversion = Conversion { element: &element, damage, elink_user: &elink_user };
    attach_shooter_pack(&CARD, rf, n, st, at, &donor_actor, &donor_projectile, &projectile, 1.0, 1.0, 1.0, 1, &convert)?;
    if first_slot(st) != Some(murmur3_32(slot.as_bytes(), 0)) {
        return Err(refuse(format!("the first shooter setting of {donor_actor} is not named {slot}")).into());
    }
    let (path, _): (String, String) = ensure_bsa_slot_ainb(es, rf, n, st, "ActionSlotMainAin", at, CARD.id)?;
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
    let shot: Shot = Shot { slot: &slot, bone: &bone, lead, charge, charge_as: &charge_as, charge_fx: &charge_fx, speed, recovery, recover_as: &recover_as };
    let state: usize = build(a, &seed, &shot)?;
    add_command(a, &command, state, &format!("{seed} cmd"))?;
    let specs: Vec<(String, i32, f32)> = vec![(variation.clone(), 0, 1.0)];
    let guard: Option<(&str, bool)> = (!require_bool.is_empty()).then_some((require_bool.as_str(), require_value));
    if !patch_dispatch(es, rf, n, st, &trigger, &variation, &specs, chance, None, false, guard)? {
        return Err(refuse(format!("LandBattle has no {trigger} invoke or ActionVerbContainerSelector entry")).into());
    }
    Ok(())
}
