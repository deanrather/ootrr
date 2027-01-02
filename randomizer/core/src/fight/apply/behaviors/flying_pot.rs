use super::anubis::{busy_counter, gated, sleep_unfired, steps_of};
use super::beamos::{prepare_on_bone, shoot_from_bone};
use super::combat::{attach_shooter_pack, derived_projectile_name, Conversion};
use super::feints::{build_play, counter, draw_ratio, rate, timed};
use super::steer::{f32_le, live_target, s32_le, toward, VEC3};
use super::*;
use crate::ainb::build::CONST;

const BRAIN: &str = "AI/Enemy_FlyingPot_root.module.ainb";
const SEED: &str = "flying pot";
const SLOT: &str = "ClayShard";
const MUZZLE: &str = "Skl_Root";
const ONCE: &str = "OutputOnlyOnEnter";
const SET_VELOCITY: &str = "OneShotPhysicsSetLinearVelocity";
const SET_VEC: &str = "ExecuteBlackboardSetVec3fToBlackBoard";
const DEATH: &str = "OneShotDeathRequestDeath";
const SCALE: &str = "QueryMathMulF32AndVector3f";
const IDLE_NODE: &str = "ExecuteGenericDummyAction";
const RATTLE: &str = "WaitMove";
const SPIN: &str = "AttackSt";
const CHILDREN: usize = 2;
const STATE: u16 = 500;

const PHASES: usize = 0;
const FLY: usize = 5;
const HOMING_SPEED: usize = 6;
const BUMPED: usize = 11;
const TIMEOUT: usize = 15;
const WAKE: usize = 37;
const HOMING: usize = 39;
const CHARGE: usize = 40;
const TARGET_POS: usize = 55;
const AIMED: usize = 57;
const HEADING: usize = 58;
const AIM: usize = 59;
const AIM_SET: usize = 60;
const FLY_POSE: usize = 65;
const WIND: usize = 70;
const NO_SPIN: usize = 71;
const WIND_END: usize = 95;
const FACE: usize = 97;
const HURT: usize = 106;
const CONNECTED: usize = 110;
const TILE_HURT: usize = 116;
const FALL: usize = 144;
const TOUCHED: usize = 170;
const GRACE: usize = 188;

const WIND_FRAMES: f32 = 48.0;
const FEINT_AT: f32 = 16.0;
const FEINT_TELL: f32 = 24.0;
const MIN_TELL: f32 = 22.0;
const SPIN_FRAMES: f32 = 36.0;

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "flying_pot_antics",
    name: "Flying Pot Antics",
    summary: "Give a Flying Pot five ways to attack after it lifts off: a hesitating snap launch, a curving chase, a dive from above, a second pass after a miss, and a clay shard it spits before charging.",
    params: &[
        ParamDef { key: "donor_actor", title: "Shard donor actor", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Enemy_Octorok"), tried: Tried::No, choices: &[], note: "Actor whose first shooter slot the pot borrows." },
        ParamDef { key: "donor_projectile", title: "Shard donor projectile", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Octorok_Bullet"), tried: Tried::No, choices: &[], note: "Projectile actor copied for the shard." },
        ParamDef { key: "feint_weight", title: "Hover feint weight", unit: Unit::None, ty: Type::S32, default: ParamDefault::S32(22), tried: Tried::No, choices: &[], note: "0 to 100. 0 turns the move off. Weights are compared with each other." },
        ParamDef { key: "feint_hold_frames", title: "Feint hold", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(45.0), tried: Tried::No, choices: &[], note: "22 to 90 frames of slow motion in the wind-up." },
        ParamDef { key: "feint_as_rate", title: "Feint animation speed", unit: Unit::None, ty: Type::F32, default: ParamDefault::F32(0.15), tried: Tried::No, choices: &[], note: "0.05 to 0.5. At least 24 frames of wind-up must be left after the hold." },
        ParamDef { key: "feint_speed_mult", title: "Feint launch speed", unit: Unit::None, ty: Type::F32, default: ParamDefault::F32(1.35), tried: Tried::No, choices: &[], note: "1 to 2 times the usual flight speed, without slowing down near the target." },
        ParamDef { key: "homing_weight", title: "Homing curve weight", unit: Unit::None, ty: Type::S32, default: ParamDefault::S32(22), tried: Tried::No, choices: &[], note: "0 to 100. 0 turns the move off." },
        ParamDef { key: "homing_pre_rattle", title: "Rattle before the curve", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(36.0), tried: Tried::No, choices: &[], note: "22 to 90 frames of rattling in the air before the wind-up." },
        ParamDef { key: "homing_frames", title: "Curving time", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(24.0), tried: Tried::No, choices: &[], note: "10 to 120 frames of following the target. It flies straight after that." },
        ParamDef { key: "homing_speed", title: "Curving speed", unit: Unit::MS, ty: Type::F32, default: ParamDefault::F32(8.0), tried: Tried::No, choices: &[], note: "4 to 12 metres per second." },
        ParamDef { key: "high_arc_weight", title: "Dive weight", unit: Unit::None, ty: Type::S32, default: ParamDefault::S32(18), tried: Tried::No, choices: &[], note: "0 to 100. 0 turns the move off." },
        ParamDef { key: "arc_rise_frames", title: "Rise time", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(28.0), tried: Tried::No, choices: &[], note: "10 to 60 frames." },
        ParamDef { key: "arc_rise_speed", title: "Rise speed", unit: Unit::MS, ty: Type::F32, default: ParamDefault::F32(4.0), tried: Tried::No, choices: &[], note: "1 to 8 metres per second." },
        ParamDef { key: "arc_hover_frames", title: "Hover before the dive", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(36.0), tried: Tried::No, choices: &[], note: "22 to 90 frames." },
        ParamDef { key: "arc_dive_speed", title: "Dive speed", unit: Unit::MS, ty: Type::F32, default: ParamDefault::F32(10.0), tried: Tried::No, choices: &[], note: "6 to 14 metres per second, without slowing down near the target." },
        ParamDef { key: "second_pass_weight", title: "Second pass weight", unit: Unit::None, ty: Type::S32, default: ParamDefault::S32(18), tried: Tried::No, choices: &[], note: "0 to 100. 0 turns the move off. The pot only ever comes back once." },
        ParamDef { key: "pass_brake_frames", title: "First pass time", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(40.0), tried: Tried::No, choices: &[], note: "20 to 120 frames of flight before the pot stops in the air." },
        ParamDef { key: "reaim_hover_frames", title: "Hover before the second pass", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(45.0), tried: Tried::No, choices: &[], note: "22 to 90 frames." },
        ParamDef { key: "shard_weight", title: "Shard weight", unit: Unit::None, ty: Type::S32, default: ParamDefault::S32(20), tried: Tried::No, choices: &[], note: "0 to 100. 0 turns the move off." },
        ParamDef { key: "shard_min_distance", title: "Shard distance", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(3.0), tried: Tried::No, choices: &[], note: "0 to 10 metres. Any closer and the pot feints or curves instead." },
        ParamDef { key: "shard_telegraph_frames", title: "Shard wind-up", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(60.0), tried: Tried::No, choices: &[], note: "45 to 120 frames of rattling before the shot." },
        ParamDef { key: "shard_recovery_frames", title: "Opening after the shard", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(35.0), tried: Tried::No, choices: &[], note: "22 to 120 frames of hovering before the pot charges." },
        ParamDef { key: "shard_speed", title: "Shard speed", unit: Unit::MS, ty: Type::F32, default: ParamDefault::F32(15.0), tried: Tried::No, choices: &[], note: "6 to 20 metres per second." },
        ParamDef { key: "shard_damage", title: "Shard damage", unit: Unit::None, ty: Type::S32, default: ParamDefault::S32(2), tried: Tried::No, choices: &[], note: "1 to 8 base attack power." },
    ],
    heap_extra: 0x30000,
};

struct Antics {
    feint: i32,
    feint_hold: f32,
    feint_rate: f32,
    feint_mult: f32,
    homing: i32,
    homing_rattle: f32,
    homing_frames: f32,
    homing_speed: f32,
    arc: i32,
    rise_frames: f32,
    rise_speed: f32,
    arc_hover: f32,
    dive_speed: f32,
    pass: i32,
    pass_frames: f32,
    reaim: f32,
    shard: i32,
    shard_dist: f32,
    shard_tell: f32,
    shard_rest: f32,
    shard_speed: f32,
    shard_damage: i32,
}

fn read(values: &[(String, J)], at: usize) -> Result<Antics, Fail> {
    let whole = |key: &str| param_s32(&CARD, values, key, at);
    let real = |key: &str| param_f32(&CARD, values, key, at);
    let c: Antics = Antics {
        feint: whole("feint_weight")?,
        feint_hold: real("feint_hold_frames")?,
        feint_rate: real("feint_as_rate")?,
        feint_mult: real("feint_speed_mult")?,
        homing: whole("homing_weight")?,
        homing_rattle: real("homing_pre_rattle")?,
        homing_frames: real("homing_frames")?,
        homing_speed: real("homing_speed")?,
        arc: whole("high_arc_weight")?,
        rise_frames: real("arc_rise_frames")?,
        rise_speed: real("arc_rise_speed")?,
        arc_hover: real("arc_hover_frames")?,
        dive_speed: real("arc_dive_speed")?,
        pass: whole("second_pass_weight")?,
        pass_frames: real("pass_brake_frames")?,
        reaim: real("reaim_hover_frames")?,
        shard: whole("shard_weight")?,
        shard_dist: real("shard_min_distance")?,
        shard_tell: real("shard_telegraph_frames")?,
        shard_rest: real("shard_recovery_frames")?,
        shard_speed: real("shard_speed")?,
        shard_damage: whole("shard_damage")?,
    };
    let weights: [i32; 5] = [c.feint, c.homing, c.arc, c.pass, c.shard];
    let hover: std::ops::RangeInclusive<f32> = MIN_TELL..=90.0;
    let rules: [(bool, &str); 17] = [
        (weights.iter().all(|w| (0..=100).contains(w)), "Use 0 to 100 for every move weight"),
        (hover.contains(&c.feint_hold), "Use 22 to 90 frames for the feint hold"),
        ((0.05..=0.5).contains(&c.feint_rate), "Use 0.05 to 0.5 for the feint animation speed"),
        (WIND_FRAMES - FEINT_AT - c.feint_hold * c.feint_rate >= FEINT_TELL, "Leave at least 24 frames of wind-up after the feint hold"),
        ((1.0..=2.0).contains(&c.feint_mult), "Use 1 to 2 for the feint launch speed"),
        (hover.contains(&c.homing_rattle), "Use 22 to 90 frames for the rattle before the curve"),
        ((10.0..=120.0).contains(&c.homing_frames), "Use 10 to 120 frames for the curving time"),
        ((4.0..=12.0).contains(&c.homing_speed), "Use 4 to 12 metres per second for the curving speed"),
        ((10.0..=60.0).contains(&c.rise_frames) && (1.0..=8.0).contains(&c.rise_speed), "Use 10 to 60 frames and 1 to 8 metres per second for the rise"),
        (hover.contains(&c.arc_hover), "Use 22 to 90 frames for the hover before the dive"),
        ((6.0..=14.0).contains(&c.dive_speed), "Use 6 to 14 metres per second for the dive"),
        ((20.0..=120.0).contains(&c.pass_frames), "Use 20 to 120 frames for the first pass"),
        (hover.contains(&c.reaim), "Use 22 to 90 frames for the hover before the second pass"),
        ((0.0..=10.0).contains(&c.shard_dist), "Use 0 to 10 metres for the shard distance"),
        ((45.0..=120.0).contains(&c.shard_tell), "Use 45 to 120 frames for the shard wind-up"),
        ((MIN_TELL..=120.0).contains(&c.shard_rest), "Use 22 to 120 frames for the opening after the shard"),
        ((6.0..=20.0).contains(&c.shard_speed) && (1..=8).contains(&c.shard_damage), "Use 6 to 20 metres per second and 1 to 8 damage for the shard"),
    ];
    match rules.iter().find(|(ok, _)| !ok) {
        Some((_, why)) => Err(Refusal::new(Kind::BadValue, (*why).to_string()).at_change(at).at_card(CARD.id).into()),
        None => Ok(c),
    }
}

fn check_graph(a: &Ainb) -> Res<()> {
    let known: [(usize, &str); 9] = [
        (FLY, SET_VELOCITY),
        (HOMING_SPEED, SCALE),
        (HOMING, SET_VEC),
        (TARGET_POS, "ExecuteFlyngPotTargetPos"),
        (AIMED, SCALE),
        (HEADING, "QueryMathNormalizeVector"),
        (AIM_SET, SET_VEC),
        (NO_SPIN, "ExecutePhysicsMainRigidBodyAngularVelocityMps"),
        (FACE, "ExecutePhysicsRigidBodySetAngularVelocityToMoveTo"),
    ];
    let named: bool = a.els.len() > GRACE && known.iter().all(|&(i, name)| a.el_name(i) == name);
    if !named || kids_of(a, WAKE).get(4..) != Some(&[WIND, WIND_END][..]) || kids_of(a, PHASES).get(9) != Some(&CHARGE) {
        return Err(E::Format("flying_pot_antics: unexpected Flying Pot graph"));
    }
    Ok(())
}

fn kids_of(a: &Ainb, i: usize) -> Vec<usize> {
    a.params[i].group(CHILDREN).iter().map(|p| p.a as usize).collect()
}

fn drift(a: &mut Ainb, seed: &str, up: f32) -> Res<usize> {
    let n: usize = a.twin(FLY, seed)?;
    let g: usize = a.find_in(n, VEC3, "Velocity").ok_or(E::Format("flying_pot_antics: the flight node has no Velocity"))?;
    a.set_in_val(VEC3, g, &gohma::xyz(0.0, up, 0.0))?;
    a.set_in_flags(VEC3, g, CONST)?;
    Ok(n)
}

fn aim_at(a: &mut Ainb, seed: &str, scale: f32, from: (usize, &str)) -> Res<usize> {
    let vel: usize = a.add_node(&Spec::query(SCALE, &format!("{seed} speed")).constant(2, "F32", f32_le(scale)).idle(VEC3, "Vector", vec![0; 12]).spare(VEC3, "Vector"))?;
    a.feed(vel, VEC3, "Vector", from.0, from.1)?;
    let set: usize = a.twin(AIM_SET, &format!("{seed} set"))?;
    a.feed(set, VEC3, "Vector", vel, "Vector")?;
    a.add_node(&hook::both(seed, TARGET_POS, set))
}

fn hover(a: &mut Ainb, seed: &str, pose: &str, frames: f32, up: f32, extra: &[usize]) -> Res<usize> {
    let cmd: u32 = a.pool.add(pose);
    let empty: u32 = a.pool.add("");
    let wait: usize = a.add_node(&busy_counter(&format!("{seed} timer"), frames))?;
    let hold: usize = drift(a, &format!("{seed} hold"), up)?;
    let play: usize = a.add_node(&build_play(&format!("{seed} pose"), cmd, empty, false))?;
    let mut kids: Vec<usize> = vec![wait, hold, play, NO_SPIN, FACE, TOUCHED, TILE_HURT];
    kids.extend_from_slice(extra);
    a.add_node(&timed(seed, &kids))
}

fn wind_up(a: &mut Ainb, seed: &str, wind: usize, aim: usize) -> Res<usize> {
    let run: usize = a.add_node(&steps_of(&format!("{seed} steps"), &[wind, WIND_END]))?;
    a.add_node(&timed(seed, &[run, TOUCHED, TILE_HURT, aim]))
}

fn flight(a: &mut Ainb, seed: &str, extra: &[usize]) -> Res<usize> {
    let mut kids: Vec<usize> = vec![FLY, FACE, BUMPED, CONNECTED, FALL, TIMEOUT, HURT];
    kids.extend_from_slice(extra);
    a.add_node(&timed(seed, &kids))
}

fn add_plain(a: &mut Ainb, seed: &str) -> Res<usize> {
    let wind: usize = wind_up(a, &format!("{seed} wind"), WIND, AIM)?;
    a.add_node(&steps_of(seed, &[wind, CHARGE]))
}

fn add_feint(a: &mut Ainb, seed: &str, c: &Antics) -> Res<usize> {
    let lead: usize = a.add_node(&counter(&format!("{seed} lead"), FEINT_AT))?;
    let hold: usize = a.add_node(&counter(&format!("{seed} hold timer"), c.feint_hold))?;
    let slow: usize = a.add_node(&rate(&format!("{seed} slow"), c.feint_rate))?;
    let held: usize = a.add_node(&timed(&format!("{seed} hold"), &[hold, slow]))?;
    let after: usize = a.add_node(&Spec::node(IDLE_NODE, &format!("{seed} after")))?;
    let pace: usize = a.add_node(&super::feints::run_of(&format!("{seed} pace"), &[lead, held, after], false))?;
    let wind: usize = a.add_node(&timed(&format!("{seed} slow wind"), &[WIND, pace]))?;
    let aim: usize = aim_at(a, &format!("{seed} aim"), c.feint_mult, (AIMED, "Vector"))?;
    let tell: usize = wind_up(a, &format!("{seed} wind"), wind, aim)?;
    let fly: usize = flight(a, &format!("{seed} flight"), &[])?;
    a.add_node(&steps_of(seed, &[tell, FLY_POSE, fly]))
}

fn add_homing(a: &mut Ainb, seed: &str, c: &Antics) -> Res<usize> {
    let g: usize = a.find_in(HOMING_SPEED, 2, "F32").ok_or(E::Format("flying_pot_antics: the homing speed has no F32"))?;
    a.set_in_val(2, g, &f32_le(c.homing_speed))?;
    a.set_in_flags(2, g, CONST)?;
    let rattle: usize = hover(a, &format!("{seed} rattle"), RATTLE, c.homing_rattle, 0.0, &[AIM])?;
    let tell: usize = wind_up(a, &format!("{seed} wind"), WIND, AIM)?;
    let wait: usize = a.add_node(&busy_counter(&format!("{seed} curve timer"), c.homing_frames))?;
    let curve: usize = a.add_node(&timed(&format!("{seed} curve"), &[wait, HOMING]))?;
    let locked: usize = a.add_node(&Spec::node(IDLE_NODE, &format!("{seed} locked")))?;
    let steer: usize = a.add_node(&steps_of(&format!("{seed} steer"), &[curve, locked]))?;
    let fly: usize = flight(a, &format!("{seed} flight"), &[GRACE, steer])?;
    a.add_node(&steps_of(seed, &[rattle, tell, FLY_POSE, fly]))
}

fn add_arc(a: &mut Ainb, seed: &str, c: &Antics) -> Res<usize> {
    let aim: usize = aim_at(a, &format!("{seed} aim"), c.dive_speed, (HEADING, "Vector3f"))?;
    let rise: usize = hover(a, &format!("{seed} rise"), SPIN, c.rise_frames, c.rise_speed, &[aim, BUMPED])?;
    let apex: usize = hover(a, &format!("{seed} apex"), SPIN, c.arc_hover, 0.0, &[aim, BUMPED])?;
    let fly: usize = flight(a, &format!("{seed} dive"), &[])?;
    a.add_node(&steps_of(seed, &[WIND_END, rise, apex, FLY_POSE, fly]))
}

fn add_pass(a: &mut Ainb, seed: &str, c: &Antics) -> Res<usize> {
    let tell: usize = wind_up(a, &format!("{seed} wind"), WIND, AIM)?;
    let wait: usize = a.add_node(&busy_counter(&format!("{seed} first timer"), c.pass_frames))?;
    let first: usize = a.add_node(&timed(&format!("{seed} first"), &[wait, FLY, FACE, BUMPED, CONNECTED, HURT, GRACE]))?;
    let brake: usize = hover(a, &format!("{seed} brake"), SPIN, c.reaim, 0.0, &[AIM, BUMPED])?;
    a.add_node(&steps_of(seed, &[tell, FLY_POSE, first, brake, CHARGE]))
}

fn add_shard(a: &mut Ainb, seed: &str, c: &Antics) -> Res<usize> {
    let slot: Vec<u8> = gohma::key(a, SLOT);
    let rattle: usize = hover(a, &format!("{seed} rattle"), RATTLE, c.shard_tell - SPIN_FRAMES.min(c.shard_tell / 2.0), 0.0, &[AIM])?;
    let load: usize = prepare_on_bone(a, &format!("{seed} load"), SLOT, MUZZLE, [0.0; 3])?;
    let charge: usize = hover(a, &format!("{seed} charge"), SPIN, SPIN_FRAMES.min(c.shard_tell / 2.0), 0.0, &[AIM, load])?;
    let spit: usize = shoot_from_bone(a, &format!("{seed} spit"), SLOT, MUZZLE, c.shard_speed, false)?;
    let rest: usize = hover(a, &format!("{seed} rest"), SPIN, c.shard_rest, 0.0, &[AIM])?;
    let steps: usize = a.add_node(&steps_of(&format!("{seed} steps"), &[WIND_END, rattle, charge, spit, rest, CHARGE]))?;
    let enter: usize = a.add_node(&Spec::node(IDLE_NODE, &format!("{seed} enter")))?;
    let leave: usize = sleep_unfired(a, &format!("{seed} leave"), &slot)?;
    a.add_node(&Spec::composite(STATE, seed).prop(0, "ChildStateSyncPolicy", s32_le(0)).kid(enter, "Enter").kid(steps, "Update").kid(leave, "Leave"))
}

fn far_enough(a: &mut Ainb, seed: &str, min: f32) -> Res<usize> {
    let me: usize = a.add_node(&Spec::query("QueryActorGetPosition", &format!("{seed} position")).spare(VEC3, "Position"))?;
    let link: usize = live_target(a, &format!("{seed} target"))?;
    let gap: usize = toward(a, &format!("{seed} gap"), true, (me, "Position"), (link, "LastUpdatedPos"))?;
    let far: usize = a.add_node(&Spec::query("QueryMathLessOrEqualF32", seed).constant(2, "F32", f32_le(min)).idle(2, "F32Base", f32_le(0.0)).out(1, "Bool"))?;
    a.feed(far, 2, "F32Base", gap, "TargetDistance")?;
    a.set_prop_bool(far, ONCE, true)?;
    Ok(far)
}

fn pick(a: &mut Ainb, seed: &str, moves: &[(i32, usize)]) -> Res<Option<usize>> {
    let mut next: Option<usize> = None;
    let mut total: i32 = 0;
    for (at, &(weight, branch)) in moves.iter().enumerate().filter(|(_, m)| m.0 > 0) {
        total += weight;
        next = Some(match next {
            None => branch,
            Some(rest) => {
                let name: String = format!("{seed} {at}");
                let roll: usize = a.add_node(&draw_ratio(&format!("{name} roll"), weight as f32 / total as f32))?;
                gated(a, &name, roll, branch, rest)?
            }
        });
    }
    Ok(next)
}

fn sleep_on_death(a: &mut Ainb) -> Res<()> {
    let slot: Vec<u8> = gohma::key(a, SLOT);
    for die in a.find_els(DEATH) {
        let (parent, plug): (usize, usize) = a.parent_of(die)?;
        let sleep: usize = gohma::sleep_beam(a, &format!("{SEED} death {die} sleep"), &slot)?;
        let end: usize = a.add_node(&hook::both(&format!("{SEED} death {die}"), sleep, die))?;
        a.params[parent].plugs[plug].a = end as u32;
    }
    Ok(())
}

fn add_moves(a: &mut Ainb, c: &Antics) -> Res<()> {
    check_graph(a)?;
    let mut close: Vec<(i32, usize)> = Vec::new();
    if c.feint > 0 {
        close.push((c.feint, add_feint(a, &format!("{SEED} feint"), c)?));
    }
    if c.homing > 0 {
        close.push((c.homing, add_homing(a, &format!("{SEED} homing"), c)?));
    }
    let mut moves: Vec<(i32, usize)> = close.clone();
    if c.arc > 0 {
        moves.push((c.arc, add_arc(a, &format!("{SEED} arc"), c)?));
    }
    if c.pass > 0 {
        moves.push((c.pass, add_pass(a, &format!("{SEED} pass"), c)?));
    }
    if c.shard > 0 {
        let shard: usize = add_shard(a, &format!("{SEED} shard"), c)?;
        let near: usize = match pick(a, &format!("{SEED} near"), &close)? {
            Some(n) => n,
            None => add_plain(a, &format!("{SEED} plain"))?,
        };
        let far: usize = far_enough(a, &format!("{SEED} far"), c.shard_dist)?;
        moves.push((c.shard, gated(a, &format!("{SEED} range"), far, shard, near)?));
        sleep_on_death(a)?;
    }
    let chosen: usize = pick(a, &format!("{SEED} pick"), &moves)?.ok_or(E::Format("flying_pot_antics: no move has a weight"))?;
    a.params[WAKE].remove_plug(CHILDREN, 5)?;
    a.params[WAKE].remove_plug(CHILDREN, 4)?;
    let slot: usize = a.params[PHASES].pl[CHILDREN][1] as usize + 9;
    a.params[PHASES].plugs[slot].a = chosen as u32;
    Ok(())
}

pub(super) fn apply(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let c: Antics = read(values, at)?;
    if [c.feint, c.homing, c.arc, c.pass, c.shard].iter().all(|&w| w == 0) {
        return Ok(());
    }
    if c.shard > 0 {
        let donor: String = param_str(&CARD, values, "donor_actor", at)?;
        let bullet: String = param_str(&CARD, values, "donor_projectile", at)?;
        let shard: String = derived_projectile_name(&bullet, &n.enemy, "");
        let convert: Conversion = Conversion { damage: c.shard_damage, ..Conversion::default() };
        attach_shooter_pack(&CARD, es, rf, n, st, at, &donor, &bullet, &shard, 30.0, 1.0, 1.0, 0, &convert, true, Some(SLOT))?;
    }
    let own: String = st.ensure_ainb(es, n, BRAIN)?;
    st.repoint_ainb(es, n, BRAIN, &own, &mut BS::new())?;
    let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(BRAIN).ok_or(E::Format("flying_pot_antics: brain missing"))?;
    add_moves(a, &c)?;
    let errs: Vec<String> = audit(a);
    if !errs.is_empty() {
        return Err(E::Msg(format!("flying_pot_antics: invalid AINB: {}", errs.join("; "))).into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::apply::parity::differences;
    use crate::fight::apply::{apply as apply_recipe, stage_many, Applied, Note, IN_PLACE_SUFFIX};
    use crate::fight::recipe::{parse, Layers, Recipe};
    use crate::rsizetable::{self, Rst};

    const POTS: [(&str, &str); 4] = [
        ("Enemy_FlyingPot", include_str!("../../../../../../data/behaviors/Enemy_FlyingPot.json")),
        ("Enemy_FlyingPot_IceCavern", include_str!("../../../../../../data/behaviors/Enemy_FlyingPot_IceCavern.json")),
        ("Enemy_FlyingPot_ShadowTemple", include_str!("../../../../../../data/behaviors/Enemy_FlyingPot_ShadowTemple.json")),
        ("Enemy_FlyingPot_SpiritTemple", include_str!("../../../../../../data/behaviors/Enemy_FlyingPot_SpiritTemple.json")),
    ];
    const WEIGHTS: [&str; 5] = ["feint_weight", "homing_weight", "high_arc_weight", "second_pass_weight", "shard_weight"];
    const SHOOT: &str = "OneShotShooterShoot";
    const SLEEP: &str = "OneShotShooterRequestSleep";
    const FLIGHT: usize = 8;

    fn romfs() -> Option<Romfs> {
        let dir: std::path::PathBuf = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from)?;
        if dir.is_dir() { Romfs::open(&dir).ok() } else { None }
    }

    fn pack(rf: &mut Romfs, name: &str) -> Vec<Entry> {
        sarc::parse(&rf.read_zs(&pk::pack_of(name)).unwrap()).unwrap()
    }

    fn recipe(values: &str) -> Recipe {
        parse(&format!(r#"{{"format": 2, "enemy": "Enemy_FlyingPot", "base": "Enemy_FlyingPot", "changes": [{{"op": "behavior", "id": "antics", "card": "flying_pot_antics", "values": {{{values}}}}}]}}"#)).unwrap()
    }

    fn only(keep: &str) -> String {
        WEIGHTS.map(|w| format!(r#""{w}": {}"#, if w == keep { 100 } else { 0 })).join(", ")
    }

    fn built(rf: &mut Romfs, values: &str) -> Applied {
        let es: Vec<Entry> = pack(rf, "Enemy_FlyingPot");
        apply_recipe(&es, &recipe(values), rf).unwrap()
    }

    fn shipped(rf: &mut Romfs, pot: &str, raw: &str, on: bool) -> Applied {
        let es: Vec<Entry> = pack(rf, pot);
        let r: Recipe = Layers::enhanced(on).resolve(&parse(raw).unwrap()).unwrap();
        apply_recipe(&es, &r, rf).unwrap()
    }

    fn is_own(name: &str) -> bool {
        name.contains(IN_PLACE_SUFFIX)
    }

    fn brain(ap: &Applied) -> Ainb {
        let [own] = ap.entries.iter().filter(|e| is_own(&e.name) && e.name.ends_with(".module.ainb")).collect::<Vec<&Entry>>()[..] else { panic!("one own module") };
        let root: &Entry = ap.entries.iter().find(|e| is_own(&e.name) && e.name.ends_with(".root.ainb")).unwrap();
        assert!(files(&Ainb::parse(&root.data).unwrap()).contains(&file(&own.name)), "{}", own.name);
        let a: Ainb = Ainb::parse(&own.data).unwrap();
        assert!(audit(&a).is_empty(), "{:?}", audit(&a));
        a
    }

    fn below(a: &Ainb, i: usize) -> Vec<usize> {
        let mut out: Vec<usize> = vec![i];
        let mut at: usize = 0;
        while at < out.len() {
            for k in kids_of(a, out[at]) {
                if !out.contains(&k) {
                    out.push(k);
                }
            }
            at += 1;
        }
        out
    }

    fn chosen(a: &Ainb) -> usize {
        kids_of(a, PHASES)[9]
    }

    fn frames(a: &Ainb, step: usize) -> f32 {
        a.prop_f32(kids_of(a, step)[0], "BaseFrameTime").unwrap()
    }

    fn f32_in(a: &Ainb, i: usize, name: &str) -> f32 {
        f32::from_le_bytes(a.input(2, a.find_in(i, 2, name).unwrap()).unwrap().val[..4].try_into().unwrap())
    }

    fn velocity(a: &Ainb, step: usize) -> Vec<u8> {
        let [hold] = kids_of(a, step).into_iter().filter(|&i| a.el_name(i) == SET_VELOCITY).collect::<Vec<usize>>()[..] else { panic!("one velocity writer") };
        let g: usize = a.find_in(hold, VEC3, "Velocity").unwrap();
        assert_eq!(a.input(VEC3, g).unwrap().flags, CONST);
        a.input(VEC3, g).unwrap().val
    }

    fn commands(a: &Ainb, step: usize) -> Vec<&str> {
        kids_of(a, step).into_iter().filter_map(|i| a.prop_str(i, "ASCommand")).collect()
    }

    #[test]
    fn feat_flying_pot_antics_builds_one_identical_brain_for_all_four_pots() {
        let Some(mut rf) = romfs() else { return };
        let brains: Vec<Ainb> = POTS
            .iter()
            .map(|(pot, raw)| {
                let ap: Applied = shipped(&mut rf, pot, raw, true);
                assert!(ap.heap_extra >= CARD.heap_extra);
                brain(&ap)
            })
            .collect();
        for b in &brains[1..] {
            assert_eq!(b.els.len(), brains[0].els.len());
            let found: Vec<String> = differences(&brains[0], b).diffs;
            assert!(found.is_empty(), "{found:?}");
        }
    }

    #[test]
    fn feat_flying_pot_antics_leaves_every_file_shared_with_the_floor_tile_alone() {
        let Some(mut rf) = romfs() else { return };
        let tile: Vec<Entry> = pack(&mut rf, "Enemy_CrazyFloorTile");
        assert!(find_entry(&tile, BRAIN).is_ok());
        for (pot, raw) in POTS {
            let vanilla: Vec<Entry> = pack(&mut rf, pot);
            let ap: Applied = shipped(&mut rf, pot, raw, true);
            for e in &ap.entries {
                match vanilla.iter().find(|v| v.name == e.name) {
                    Some(v) => assert!(v.data == e.data || e.name == pk::actor_file(pot), "{pot}: {} changed", e.name),
                    None => assert!(is_own(&e.name), "{pot}: {} is not private", e.name),
                }
                if let Some(t) = tile.iter().find(|t| t.name == e.name && t.name != pk::actor_file(pot)) {
                    assert!(t.data == e.data, "{pot}: {} differs from the floor tile", e.name);
                }
            }
        }
    }

    #[test]
    fn feat_flying_pot_antics_leaves_no_old_pot_actor_file_in_another_pack() {
        let Some(mut rf) = romfs() else { return };
        let rst: Rst = rsizetable::load(&mut rf).unwrap();
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let recipes: Vec<Recipe> = POTS.iter().map(|(_, raw)| Layers::enhanced(true).resolve(&parse(raw).unwrap()).unwrap()).collect();
        let (made, _): (pk::Made, Vec<Note>) = stage_many(&mut rf, &none, &rst, &recipes.iter().collect::<Vec<&Recipe>>()).unwrap();
        let shared: String = pk::actor_file("Enemy_FlyingPot");
        let holders: Vec<String> = rf.actor_parents().unwrap()[&shared].clone();
        assert!(holders.iter().any(|h| h == "Enemy_CrazyFloorTile"), "{holders:?}");
        for holder in &holders {
            let out: &crate::staging::Out = made.outs.iter().find(|o| o.path == pk::pack_of(holder)).unwrap_or_else(|| panic!("{holder}: not staged"));
            let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&out.z).unwrap()).unwrap();
            assert!(!es.iter().any(|e| e.name == shared), "{holder} keeps {shared}");
            assert_eq!(es.iter().any(|e| is_own(&e.name)), POTS.iter().any(|(pot, _)| pot == holder), "{holder}");
        }
    }

    #[test]
    fn feat_flying_pot_antics_changes_nothing_when_enhanced_is_off() {
        let Some(mut rf) = romfs() else { return };
        for (pot, raw) in POTS {
            let vanilla: Vec<Entry> = pack(&mut rf, pot);
            let ap: Applied = shipped(&mut rf, pot, raw, false);
            assert!(ap.extra_packs.is_empty());
            assert_eq!(ap.entries.len(), vanilla.len());
            for e in &vanilla {
                assert_eq!(find_entry(&ap.entries, &e.name).unwrap().data, e.data, "{}", e.name);
            }
        }
        let none: Applied = built(&mut rf, &only(""));
        let vanilla: Vec<Entry> = pack(&mut rf, "Enemy_FlyingPot");
        assert_eq!(find_entry(&none.entries, BRAIN).unwrap().data, find_entry(&vanilla, BRAIN).unwrap().data);
    }

    #[test]
    fn feat_flying_pot_antics_runs_a_lone_move_without_a_roll() {
        let Some(mut rf) = romfs() else { return };
        for w in WEIGHTS {
            let ap: Applied = built(&mut rf, &only(w));
            let a: Ainb = brain(&ap);
            let rolls: usize = below(&a, chosen(&a)).into_iter().filter(|&i| a.el_type(i) == 7 && a.prop_bool(i, "IsNoSelectWhenChildBusy") == Some(true)).count();
            let shard: bool = w == "shard_weight";
            assert_eq!(rolls, usize::from(shard), "{w}");
            assert_eq!(a.find_els(SHOOT).len(), usize::from(shard), "{w}");
            assert_eq!(ap.extra_packs.len(), usize::from(shard), "{w}");
        }
    }

    #[test]
    fn feat_flying_pot_antics_keeps_shatter_and_wake_rules() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack(&mut rf, "Enemy_FlyingPot");
        let old: Ainb = Ainb::parse(&find_entry(&es, BRAIN).unwrap().data).unwrap();
        let a: Ainb = brain(&built(&mut rf, ""));
        assert_eq!(kids_of(&a, PHASES)[..9], kids_of(&old, PHASES)[..9]);
        assert_eq!(kids_of(&a, WAKE), kids_of(&old, WAKE)[..4]);
        for i in [FLIGHT, BUMPED, CONNECTED, TOUCHED, 134, 137, 138] {
            assert_eq!(kids_of(&a, i), kids_of(&old, i), "{i}");
        }
        let all: Vec<usize> = below(&a, chosen(&a));
        let fliers: Vec<usize> = all.iter().copied().filter(|&i| kids_of(&a, i).contains(&FLY)).collect();
        assert_eq!(fliers.len(), 5);
        for i in fliers {
            let kids: Vec<usize> = kids_of(&a, i);
            assert!(kids.contains(&BUMPED) && kids.contains(&CONNECTED) && kids.contains(&HURT), "{i}");
        }
    }

    #[test]
    fn feat_flying_pot_feint_slows_then_snaps() {
        let Some(mut rf) = romfs() else { return };
        let a: Ainb = brain(&built(&mut rf, &only("feint_weight")));
        let steps: Vec<usize> = kids_of(&a, chosen(&a));
        let wind: Vec<usize> = below(&a, steps[0]);
        let [slow] = wind.iter().copied().filter(|&i| a.el_name(i) == "ExecuteSetASRate").collect::<Vec<usize>>()[..] else { panic!("one slow node") };
        assert_eq!(f32_in(&a, slow, "ASRate"), 0.15);
        let (held, _): (usize, usize) = a.parent_of(slow).unwrap();
        assert_eq!(frames(&a, held), 45.0);
        assert!(WIND_FRAMES - FEINT_AT - 45.0 * 0.15 >= FEINT_TELL);
        assert!(!kids_of(&a, steps[2]).contains(&GRACE));
        assert!(a.find_els(SCALE).iter().any(|&i| f32_in(&a, i, "F32") == 1.35));
    }

    #[test]
    fn feat_flying_pot_homing_runs_the_dormant_node_then_locks() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack(&mut rf, "Enemy_FlyingPot");
        let old: Ainb = Ainb::parse(&find_entry(&es, BRAIN).unwrap().data).unwrap();
        assert!(old.parents_of(HOMING).is_empty());
        let a: Ainb = brain(&built(&mut rf, &only("homing_weight")));
        let steps: Vec<usize> = kids_of(&a, chosen(&a));
        assert_eq!((frames(&a, steps[0]), commands(&a, steps[0])), (36.0, vec![RATTLE]));
        let (curve, _): (usize, usize) = a.parent_of(HOMING).unwrap();
        assert_eq!(frames(&a, curve), 24.0);
        assert_eq!(f32_in(&a, HOMING_SPEED, "F32"), 8.0);
        let (steer, _): (usize, usize) = a.parent_of(curve).unwrap();
        assert_eq!(a.el_name(kids_of(&a, steer)[1]), IDLE_NODE);
        assert!(kids_of(&a, steps[3]).contains(&steer));
    }

    #[test]
    fn feat_flying_pot_dive_rises_hovers_and_dives() {
        let Some(mut rf) = romfs() else { return };
        let a: Ainb = brain(&built(&mut rf, &only("high_arc_weight")));
        let steps: Vec<usize> = kids_of(&a, chosen(&a));
        assert_eq!((steps[0], steps[3]), (WIND_END, FLY_POSE));
        assert_eq!((frames(&a, steps[1]), velocity(&a, steps[1])), (28.0, gohma::xyz(0.0, 4.0, 0.0)));
        assert_eq!((frames(&a, steps[2]), velocity(&a, steps[2])), (36.0, vec![0; 12]));
        assert!([steps[1], steps[2]].iter().all(|&i| kids_of(&a, i).contains(&BUMPED)));
        assert!(a.find_els(SCALE).iter().any(|&i| f32_in(&a, i, "F32") == 10.0 && i > GRACE));
    }

    #[test]
    fn feat_flying_pot_second_pass_returns_once() {
        let Some(mut rf) = romfs() else { return };
        let a: Ainb = brain(&built(&mut rf, &only("second_pass_weight")));
        let steps: Vec<usize> = kids_of(&a, chosen(&a));
        assert_eq!(steps.len(), 5);
        assert_eq!(a.prop_bool(chosen(&a), "IsLoop"), Some(false));
        assert_eq!(frames(&a, steps[2]), 40.0);
        assert_eq!((frames(&a, steps[3]), velocity(&a, steps[3])), (45.0, vec![0; 12]));
        assert!(kids_of(&a, steps[3]).contains(&AIM));
        assert_eq!(steps[4], CHARGE);
    }

    #[test]
    fn feat_flying_pot_shard_has_a_long_tell_and_sleeps_on_every_death() {
        let Some(mut rf) = romfs() else { return };
        let ap: Applied = built(&mut rf, &only("shard_weight"));
        let a: Ainb = brain(&ap);
        let state: usize = kids_of(&a, chosen(&a))[0];
        let [enter, update, leave] = kids_of(&a, state)[..] else { panic!("three states") };
        assert_eq!(a.el_name(enter), IDLE_NODE);
        let steps: Vec<usize> = kids_of(&a, update);
        assert_eq!(frames(&a, steps[1]) + frames(&a, steps[2]), 60.0);
        assert_eq!([commands(&a, steps[1]), commands(&a, steps[2])], [vec![RATTLE], vec![SPIN]]);
        assert_eq!(a.el_name(steps[3]), SHOOT);
        assert_eq!(a.in_str(steps[3], "ActorName"), Some(SLOT));
        assert_eq!((frames(&a, steps[4]), steps[5]), (35.0, CHARGE));
        let deaths: Vec<usize> = a.find_els(DEATH);
        assert_eq!(deaths.len(), 3);
        for die in deaths {
            let (end, _): (usize, usize) = a.parent_of(die).unwrap();
            assert_eq!(a.el_name(kids_of(&a, end)[0]), SLEEP);
        }
        assert!(below(&a, leave).iter().any(|&i| a.el_name(i) == SLEEP));
        let [shard] = &ap.extra_packs[..] else { panic!("one shard pack") };
        assert_eq!(shard.donor.as_deref(), Some("Octorok_Bullet"));
        let table: String = refd_opt(&shard.entries, &pk::actor_file(&shard.actor), "Components/GameParameterTableRef").unwrap();
        let attack: By = By::parse(&find_entry(&shard.entries, &refd_opt(&shard.entries, &table, "Components/gamebalance_AttackParam").unwrap()).unwrap().data).unwrap();
        assert_eq!(attack.root.get("BaseAttackPower"), Some(&Nd::I32(2)));
    }

    #[test]
    fn feat_flying_pot_shard_falls_back_to_the_close_moves() {
        let Some(mut rf) = romfs() else { return };
        let a: Ainb = brain(&built(&mut rf, ""));
        let [shoot] = a.find_els(SHOOT)[..] else { panic!("one shot") };
        let gate: usize = below(&a, chosen(&a)).into_iter().find(|&i| a.el_type(i) == 7 && kids_of(&a, i).first().is_some_and(|&k| a.el_type(k) == STATE)).unwrap();
        let [far, near] = kids_of(&a, gate)[..] else { panic!("two exits") };
        assert!(below(&a, far).contains(&shoot));
        let close: Vec<usize> = below(&a, near);
        assert!(close.contains(&HOMING) && !close.contains(&shoot));
        assert!(close.iter().any(|&i| a.el_name(i) == "ExecuteSetASRate"));
        assert!(close.iter().all(|&i| a.el_name(i) != SET_VELOCITY || i == FLY || velocity(&a, a.parent_of(i).unwrap().0) == vec![0; 12]));
    }

    #[test]
    fn feat_flying_pot_antics_refuses_values_out_of_range() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack(&mut rf, "Enemy_FlyingPot");
        for bad in [
            r#""feint_weight": 101"#,
            r#""feint_as_rate": 0.3"#,
            r#""feint_speed_mult": 2.5"#,
            r#""homing_pre_rattle": 21"#,
            r#""homing_speed": 13"#,
            r#""arc_hover_frames": 21"#,
            r#""arc_dive_speed": 15"#,
            r#""reaim_hover_frames": 21"#,
            r#""shard_telegraph_frames": 44"#,
            r#""shard_damage": 0"#,
        ] {
            assert!(matches!(apply_recipe(&es, &recipe(bad), &mut rf), Err(Fail::Refused(_))), "{bad}");
        }
    }
}
