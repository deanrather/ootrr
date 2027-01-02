use super::combat::{attach_shooter_pack, derived_projectile_name, Conversion};
use super::feints::{build_draw, counter, rate, run_of, sticky_switch, timed, IDLE, SUCCESS};
use super::miniboss::own_brain;
use super::projectile::{HAS_PREPARED, OVERWRITE, SLEEP_PREPARED, STATE};
use super::steer::{f32_le, live_target, s32_le, toward, MAT33, U32_PTR, VEC3};
use super::*;
use crate::difficulty::hook::{self, flag};

const PERMISSION: &str = "SelectorGameBalanceAttackPermission";
const STACK: &str = "SelectorStackNode";
const COUNTER: &str = "ExecuteGenericCounter";
const PREPARE: &str = "ExecuteShooterPrepare";
const SHOOT: &str = "OneShotShooterShoot";
const PLAY_ONCE: &str = "OneShotASPlay";
const PLAY: &str = "ExecuteASPlay";
const SET_VEL: &str = "ExecutePhysicsRigidBodySetVelocityMps";
const ZERO_LIN: &str = "OneShotPhysicsSetLinearVelocity";
const ACTIVATE_RB: &str = "OneShotPhysicsMainRigidBodyForceActivate";
const SET_BOOL: &str = "ExecuteBlackboardSetBool";
const XLINK_EMIT: &str = "OneShotXLinkSearchAndEmit";
const GET_POS: &str = "QueryActorGetPosition";
const GET_VEL: &str = "QueryPhysicsGetActorVelocity";
const VEC_ELEMS: &str = "QueryMathVector3fGetElements";
const MAKE_VEC: &str = "QueryMathMakeVector3fFromXYZ";
const MUL_VEC: &str = "QueryMathMulF32AndVector3f";
const ROT_Y: &str = "QueryMathRotateVector3fAxisY";
const CROSS: &str = "QueryMathCrossVector";
const AT_MOST: &str = "QueryMathLessOrEqualF32";
const CHILDREN: usize = 2;
const VANILLA_COOLDOWN: f32 = 180.0;
const SPIKE_RADIUS: f32 = 0.5;
const BAIT_BRAKE_FRAMES: f32 = 8.0;
const PULSE_FRAMES: f32 = 5.0;
const PULSE_RATE: f32 = 0.35;
const PULSE_REST_FRAMES: f32 = 20.0;
const SECOND_PULSE_CHANCE: i32 = 50;
const SNAP_FRAMES: f32 = 2.0;
const LUNGE_FRAMES: f32 = 24.0;
const LUNGE_SPEED: f32 = 7.5;

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "spike_arsenal",
    name: "Spike Arsenal",
    summary: "Upgrade Enemy_Spike's monolithic brain with feint-deploy surge, hop-pounce, spine volley, zigzag re-aim dash, bait-pulse trap, and snappier vulnerable recovery.",
    params: &[
        ParamDef { key: "donor_actor", title: "Shooter donor actor", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Enemy_SkullKid"), tried: Tried::No, choices: &[], note: "Actor whose ShooterParam is copied onto Spike." },
        ParamDef { key: "donor_projectile", title: "Donor projectile actor", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("SkullKid_Bullet"), tried: Tried::No, choices: &[], note: "Projectile actor cloned for Spine Volley." },
        ParamDef { key: "slot", title: "Shooter slot name", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("SpineDart"), tried: Tried::No, choices: &[], note: "Named shooter slot bound to Spine Volley." },
        ParamDef { key: "bone", title: "Muzzle bone", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Spine_1"), tried: Tried::No, choices: &[], note: "Bone that holds prepared darts before shooting." },
        ParamDef { key: "cooldown_frames", title: "Vulnerable recovery frames", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(90.0), tried: Tried::No, choices: &[], note: "45 to 180 frames of vulnerable stone recovery between attacks." },
        ParamDef { key: "feint_weight", title: "Feint-Deploy Surge weight", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(18), tried: Tried::No, choices: &[], note: "0 to 100 share for Feint-Deploy Surge." },
        ParamDef { key: "feint_hold_frames", title: "Feint hold frames", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(35), tried: Tried::No, choices: &[], note: "22 to 75 frames of slow-mo Anticipation_St hold before spiking out." },
        ParamDef { key: "surge_speed", title: "Feint surge speed", unit: Unit::MS, ty: Type::F32, default: ParamDefault::F32(6.0), tried: Tried::No, choices: &[], note: "3.0 to 12.0 m/s rolling surge speed after the feint." },
        ParamDef { key: "hop_weight", title: "Urchin Hop-Pounce weight", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(18), tried: Tried::No, choices: &[], note: "0 to 100 share for Urchin Hop-Pounce." },
        ParamDef { key: "hop_up_speed", title: "Hop vertical speed", unit: Unit::MS, ty: Type::F32, default: ParamDefault::F32(6.5), tried: Tried::No, choices: &[], note: "2.0 to 12.0 m/s upward launch velocity." },
        ParamDef { key: "hop_fwd_speed", title: "Hop forward speed", unit: Unit::MS, ty: Type::F32, default: ParamDefault::F32(7.5), tried: Tried::No, choices: &[], note: "2.0 to 14.0 m/s horizontal pounce velocity." },
        ParamDef { key: "volley_weight", title: "Spine Volley weight", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(18), tried: Tried::No, choices: &[], note: "0 to 100 share for Spine Volley." },
        ParamDef { key: "volley_gap_frames", title: "Volley shot gap", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(18), tried: Tried::No, choices: &[], note: "10 to 60 frames between dart 1 and dart 2." },
        ParamDef { key: "dart_speed", title: "Dart speed", unit: Unit::MS, ty: Type::F32, default: ParamDefault::F32(14.0), tried: Tried::No, choices: &[], note: "4.0 to 30.0 m/s dart velocity." },
        ParamDef { key: "dart_damage", title: "Dart damage", unit: Unit::None, ty: Type::S32, default: ParamDefault::S32(4), tried: Tried::No, choices: &[], note: "1 to 20 raw damage per dart (4 = 1 heart)." },
        ParamDef { key: "zigzag_weight", title: "Zigzag Re-Aim Dash weight", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(18), tried: Tried::No, choices: &[], note: "0 to 100 share for Zigzag Re-Aim Dash." },
        ParamDef { key: "zigzag_brake_frames", title: "Zigzag brake frames", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(24), tried: Tried::No, choices: &[], note: "22 to 60 frames of skid-brake and re-aim between dash 1 and dash 2." },
        ParamDef { key: "zigzag_speed", title: "Zigzag second dash speed", unit: Unit::MS, ty: Type::F32, default: ParamDefault::F32(6.5), tried: Tried::No, choices: &[], note: "3.0 to 12.0 m/s speed on the second dash." },
        ParamDef { key: "bait_weight", title: "Bait-Pulse Trap weight", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(18), tried: Tried::No, choices: &[], note: "0 to 100 share for Bait-Pulse Trap." },
        ParamDef { key: "bait_retreat_frames", title: "Bait retreat frames", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(28), tried: Tried::No, choices: &[], note: "12 to 60 frames of rolling away from Link as a small ball." },
        ParamDef { key: "bait_retreat_speed", title: "Bait retreat speed", unit: Unit::MS, ty: Type::F32, default: ParamDefault::F32(5.5), tried: Tried::No, choices: &[], note: "2.0 to 12.0 m/s speed while rolling away." },
        ParamDef { key: "bait_trigger_dist", title: "Bait trigger distance", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(3.8), tried: Tried::No, choices: &[], note: "1.5 to 8.0 meters. Link this close during the pulses springs the trap." },
    ],
    heap_extra: 0x30000,
};

struct SpikeNodes {
    attack_state: usize,
    stack: usize,
    vanilla_roll: usize,
    step_ant_st: usize,
    lock_body: usize,
    step_ant_ed: usize,
    step_attack: usize,
    chase_enter: usize,
    chase_leave: usize,
    roll_leave: usize,
    atk_hitbox: usize,
    rotate_to_target: usize,
}

fn kids(a: &Ainb, i: usize) -> Vec<usize> {
    a.params[i].group(CHILDREN).iter().map(|p| p.a as usize).collect()
}

fn vec3_bytes(x: f32, y: f32, z: f32) -> Vec<u8> {
    let mut b: Vec<u8> = Vec::with_capacity(12);
    b.extend_from_slice(&x.to_le_bytes());
    b.extend_from_slice(&y.to_le_bytes());
    b.extend_from_slice(&z.to_le_bytes());
    b
}

fn key_bytes(a: &mut Ainb, s: &str) -> Vec<u8> {
    a.pool.add(s).to_le_bytes().to_vec()
}

fn find_nodes(a: &Ainb) -> Res<SpikeNodes> {
    let perms: Vec<usize> = a.find_els(PERMISSION);
    let [perm] = perms.as_slice() else {
        return Err(E::Format("spike_arsenal: expected one SelectorGameBalanceAttackPermission"));
    };
    let perm_kids: Vec<usize> = kids(a, *perm);
    let attack_state: usize = *perm_kids.first().ok_or(E::Format("spike_arsenal: missing attack state"))?;
    let atk_kids: Vec<usize> = kids(a, attack_state);
    if atk_kids.len() < 3 {
        return Err(E::Format("spike_arsenal: attack state missing Enter/Update/Leave"));
    }
    let atk_seq: usize = atk_kids[1];
    let seq_kids: Vec<usize> = kids(a, atk_seq);
    let stack: usize = *seq_kids.first().ok_or(E::Format("spike_arsenal: missing SelectorStackNode"))?;
    if a.el_name(stack) != STACK {
        return Err(E::Format("spike_arsenal: attack sequence child 0 is not SelectorStackNode"));
    }
    let stack_kids: Vec<usize> = kids(a, stack);
    let vanilla_roll: usize = *stack_kids.first().ok_or(E::Format("spike_arsenal: missing vanilla roll state"))?;
    let roll_kids: Vec<usize> = kids(a, vanilla_roll);
    if roll_kids.len() < 3 {
        return Err(E::Format("spike_arsenal: vanilla roll missing Enter/Update/Leave"));
    }
    let roll_seq: usize = roll_kids[1];
    let roll_leave: usize = roll_kids[2];
    let steps: Vec<usize> = kids(a, roll_seq);
    if steps.len() < 4 {
        return Err(E::Format("spike_arsenal: expected 4 roll steps"));
    }
    let lock_body: usize = *kids(a, steps[0]).first().ok_or(E::Format("spike_arsenal: wind-up state missing Enter"))?;
    let chase_kids: Vec<usize> = kids(a, steps[3]);
    if chase_kids.len() < 3 {
        return Err(E::Format("spike_arsenal: chase state missing Enter/Update/Leave"));
    }
    let atk_hits: Vec<usize> = a.find_els("ExecuteSensorHitSetupAttack");
    let [atk_hitbox] = atk_hits.as_slice() else {
        return Err(E::Format("spike_arsenal: expected one ExecuteSensorHitSetupAttack"));
    };
    let rots: Vec<usize> = a.find_els("ExecutePhysicsRigidBodyRotateToTargetForwardDir");
    let [rotate_to_target] = rots.as_slice() else {
        return Err(E::Format("spike_arsenal: expected one ExecutePhysicsRigidBodyRotateToTargetForwardDir"));
    };
    Ok(SpikeNodes {
        attack_state,
        stack,
        vanilla_roll,
        step_ant_st: steps[0],
        lock_body,
        step_ant_ed: steps[1],
        step_attack: steps[2],
        chase_enter: chase_kids[0],
        chase_leave: chase_kids[2],
        roll_leave,
        atk_hitbox: *atk_hitbox,
        rotate_to_target: *rotate_to_target,
    })
}

fn state_node(a: &mut Ainb, seed: &str, enter: usize, update: usize, leave: usize) -> Res<usize> {
    a.add_node(
        &Spec::composite(STATE, seed)
            .prop(0, "ChildStateSyncPolicy", s32_le(0))
            .kid(enter, "Enter")
            .kid(update, "Update")
            .kid(leave, "Leave"),
    )
}

fn all_of<'a>(seed: &'a str, items: &[usize]) -> Spec<'a> {
    let mut s: Spec = Spec::composite(hook::PARALLEL, seed)
        .prop(0, "EndPolicy", vec![0; 4])
        .prop(0, "ResultPolicy", vec![0; 4]);
    for &k in items {
        s = s.kid(k, "");
    }
    s
}

fn drawn(a: &mut Ainb, seed: &str, chance: i32, yes: usize, no: usize) -> Res<usize> {
    if chance <= 0 {
        return Ok(no);
    }
    if chance >= 100 {
        return Ok(yes);
    }
    let roll: usize = a.add_node(&build_draw(&format!("{seed} roll"), chance))?;
    let gate: String = format!("{seed} gate");
    let mut s: Spec = hook::switch(&gate, roll, yes, no);
    for x in s.props.iter_mut().filter(|x| x.1 == "IsNoSelectWhenChildBusy") {
        x.2 = flag(true);
    }
    a.add_node(&s)
}

fn emit_contact_fx(a: &mut Ainb, seed: &str) -> Res<usize> {
    let key: Vec<u8> = key_bytes(a, "Contact_Ground");
    a.add_node(
        &Spec::node(XLINK_EMIT, seed)
            .prop(1, "ExecuteEveryFrame", flag(false))
            .idle(1, "ELinkCall", flag(true))
            .idle(1, "SLinkCall", flag(true))
            .constant(3, "XLinkKeyName", key)
            .spare_ptr("HandleSet", "xlink2::HandleSet"),
    )
}

fn sleep_unfired(a: &mut Ainb, seed: &str) -> Res<usize> {
    let held: usize = a.add_node(&Spec::query(HAS_PREPARED, &format!("{seed} held")).out(1, "HasPreparedActor").spare_ptr("ActorNameHash", U32_PTR))?;
    let sleep: usize = a.add_node(&Spec::node(SLEEP_PREPARED, &format!("{seed} sleep")).prop(1, "ExecuteEveryFrame", flag(false)))?;
    let none: usize = a.add_node(&Spec::node(IDLE, &format!("{seed} none")))?;
    a.add_node(&hook::switch(seed, held, sleep, none))
}

fn rolling_chase_vel_angled(a: &mut Ainb, seed: &str, speed: f32, side_rad: f32) -> Res<usize> {
    let me: usize = a.add_node(&Spec::query(GET_POS, &format!("{seed} me")).spare(VEC3, "Position"))?;
    let target: usize = live_target(a, &format!("{seed} target"))?;
    let raw_dir: usize = toward(a, &format!("{seed} dir"), true, (me, "Position"), (target, "LastUpdatedPos"))?;
    let dir: usize = if side_rad.abs() > 0.01 {
        let rot: usize = a.add_node(
            &Spec::query(ROT_Y, &format!("{seed} zig rot"))
                .constant(2, "Rad", f32_le(side_rad))
                .idle(VEC3, "Vector3f", vec![0; 12])
                .spare(VEC3, "Vector3f"),
        )?;
        a.feed(rot, VEC3, "Vector3f", raw_dir, "TargetDirection")?;
        rot
    } else {
        raw_dir
    };
    let dir_out: &str = if side_rad.abs() > 0.01 { "Vector3f" } else { "TargetDirection" };
    let xz_vel: usize = a.add_node(
        &Spec::query(MUL_VEC, &format!("{seed} xz vel"))
            .constant(2, "F32", f32_le(speed))
            .idle(VEC3, "Vector", vec![0; 12])
            .spare(VEC3, "Vector"),
    )?;
    a.feed(xz_vel, VEC3, "Vector", dir, dir_out)?;
    let elems: usize = a.add_node(
        &Spec::query(VEC_ELEMS, &format!("{seed} elems"))
            .idle(VEC3, "Vector", vec![0; 12])
            .spare(2, "f32_X")
            .spare(2, "f32_Y")
            .spare(2, "f32_Z"),
    )?;
    a.feed(elems, VEC3, "Vector", xz_vel, "Vector")?;
    let cur_vel: usize = a.add_node(
        &Spec::query(GET_VEL, &format!("{seed} cur vel"))
            .spare(VEC3, "AngularVelocity")
            .spare(VEC3, "LinearVelocity"),
    )?;
    let cur_elems: usize = a.add_node(
        &Spec::query(VEC_ELEMS, &format!("{seed} cur elems"))
            .idle(VEC3, "Vector", vec![0; 12])
            .spare(2, "f32_X")
            .spare(2, "f32_Y")
            .spare(2, "f32_Z"),
    )?;
    a.feed(cur_elems, VEC3, "Vector", cur_vel, "LinearVelocity")?;
    let lin: usize = a.add_node(
        &Spec::query(MAKE_VEC, &format!("{seed} lin"))
            .idle(2, "X", f32_le(0.0))
            .idle(2, "Y", f32_le(0.0))
            .idle(2, "Z", f32_le(0.0))
            .spare(VEC3, "Vector3f"),
    )?;
    a.feed(lin, 2, "X", elems, "f32_X")?;
    a.feed(lin, 2, "Y", cur_elems, "f32_Y")?;
    a.feed(lin, 2, "Z", elems, "f32_Z")?;
    let axis: usize = a.add_node(
        &Spec::query(CROSS, &format!("{seed} axis"))
            .constant(VEC3, "FromVector", vec3_bytes(0.0, 1.0, 0.0))
            .idle(VEC3, "ToVector", vec![0; 12])
            .spare(VEC3, "Vector"),
    )?;
    a.feed(axis, VEC3, "ToVector", dir, dir_out)?;
    let ang: usize = a.add_node(
        &Spec::query(MUL_VEC, &format!("{seed} ang"))
            .constant(2, "F32", f32_le(speed / SPIKE_RADIUS))
            .idle(VEC3, "Vector", vec![0; 12])
            .spare(VEC3, "Vector"),
    )?;
    a.feed(ang, VEC3, "Vector", axis, "Vector")?;
    let set: usize = a.add_node(
        &Spec::node(SET_VEL, &format!("{seed} set vel"))
            .idle(VEC3, "AngularVelocity", vec![0; 12])
            .idle(VEC3, "LinearVelocity", vec![0; 12]),
    )?;
    a.feed(set, VEC3, "AngularVelocity", ang, "Vector")?;
    a.feed(set, VEC3, "LinearVelocity", lin, "Vector3f")?;
    Ok(set)
}

fn roll_segment_angled(a: &mut Ainb, seed: &str, nodes: &SpikeNodes, frames: f32, speed: f32, side_weight: f32) -> Res<usize> {
    let t: usize = a.add_node(&counter(&format!("{seed} timer"), frames))?;
    let vel: usize = rolling_chase_vel_angled(a, &format!("{seed} move"), speed, side_weight)?;
    let upd: usize = a.add_node(&timed(&format!("{seed} update"), &[t, vel, nodes.atk_hitbox]))?;
    state_node(a, &format!("{seed} state"), nodes.chase_enter, upd, nodes.chase_leave)
}

fn roll_segment(a: &mut Ainb, seed: &str, nodes: &SpikeNodes, frames: f32, speed: f32) -> Res<usize> {
    roll_segment_angled(a, seed, nodes, frames, speed, 0.0)
}

fn build_feint_branch(a: &mut Ainb, seed: &str, nodes: &SpikeNodes, hold_frames: i32, surge_speed: f32) -> Res<usize> {
    let wind: usize = a.add_node(&counter(&format!("{seed} wind"), 10.0))?;
    let hold_t: usize = a.add_node(&counter(&format!("{seed} hold t"), hold_frames as f32))?;
    let slow: usize = a.add_node(&rate(&format!("{seed} slow"), 0.15))?;
    let fx: usize = emit_contact_fx(a, &format!("{seed} fx"))?;
    let held: usize = a.add_node(&timed(&format!("{seed} held"), &[hold_t, slow, fx]))?;
    let after: usize = a.add_node(&Spec::node(IDLE, &format!("{seed} after")))?;
    let timing: usize = a.add_node(&run_of(&format!("{seed} timing"), &[wind, held, after], false))?;
    let feint_ant: usize = a.add_node(&timed(&format!("{seed} ant"), &[nodes.step_ant_st, timing]))?;
    let burst_fx: usize = emit_contact_fx(a, &format!("{seed} burst fx"))?;
    let surge: usize = roll_segment(a, &format!("{seed} surge"), nodes, 75.0, surge_speed)?;
    let seq: usize = a.add_node(&run_of(&format!("{seed} seq"), &[feint_ant, burst_fx, nodes.step_ant_ed, nodes.step_attack, surge], false))?;
    let dummy: usize = a.add_node(&Spec::node(IDLE, &format!("{seed} enter")))?;
    state_node(a, &format!("{seed} state"), dummy, seq, nodes.roll_leave)
}

fn build_hop_branch(a: &mut Ainb, seed: &str, nodes: &SpikeNodes, up_speed: f32, fwd_speed: f32) -> Res<usize> {
    let wind_t: usize = a.add_node(&counter(&format!("{seed} wind t"), 26.0))?;
    let wind_fx: usize = emit_contact_fx(a, &format!("{seed} wind fx"))?;
    let wind: usize = a.add_node(&timed(&format!("{seed} wind"), &[wind_t, nodes.step_ant_st, wind_fx]))?;
    let me: usize = a.add_node(&Spec::query(GET_POS, &format!("{seed} me")).spare(VEC3, "Position"))?;
    let target: usize = live_target(a, &format!("{seed} target"))?;
    let dir: usize = toward(a, &format!("{seed} dir"), true, (me, "Position"), (target, "LastUpdatedPos"))?;
    let xz_vel: usize = a.add_node(
        &Spec::query(MUL_VEC, &format!("{seed} xz"))
            .constant(2, "F32", f32_le(fwd_speed))
            .idle(VEC3, "Vector", vec![0; 12])
            .spare(VEC3, "Vector"),
    )?;
    a.feed(xz_vel, VEC3, "Vector", dir, "TargetDirection")?;
    let elems: usize = a.add_node(
        &Spec::query(VEC_ELEMS, &format!("{seed} elems"))
            .idle(VEC3, "Vector", vec![0; 12])
            .spare(2, "f32_X")
            .spare(2, "f32_Y")
            .spare(2, "f32_Z"),
    )?;
    a.feed(elems, VEC3, "Vector", xz_vel, "Vector")?;
    let launch_lin: usize = a.add_node(
        &Spec::query(MAKE_VEC, &format!("{seed} launch lin"))
            .idle(2, "X", f32_le(0.0))
            .constant(2, "Y", f32_le(up_speed))
            .idle(2, "Z", f32_le(0.0))
            .spare(VEC3, "Vector3f"),
    )?;
    a.feed(launch_lin, 2, "X", elems, "f32_X")?;
    a.feed(launch_lin, 2, "Z", elems, "f32_Z")?;
    let axis: usize = a.add_node(
        &Spec::query(CROSS, &format!("{seed} axis"))
            .constant(VEC3, "FromVector", vec3_bytes(0.0, 1.0, 0.0))
            .idle(VEC3, "ToVector", vec![0; 12])
            .spare(VEC3, "Vector"),
    )?;
    a.feed(axis, VEC3, "ToVector", dir, "TargetDirection")?;
    let launch_ang: usize = a.add_node(
        &Spec::query(MUL_VEC, &format!("{seed} ang"))
            .constant(2, "F32", f32_le(14.0))
            .idle(VEC3, "Vector", vec![0; 12])
            .spare(VEC3, "Vector"),
    )?;
    a.feed(launch_ang, VEC3, "Vector", axis, "Vector")?;
    let launch_vel: usize = a.add_node(
        &Spec::node(SET_VEL, &format!("{seed} launch"))
            .idle(VEC3, "AngularVelocity", vec![0; 12])
            .idle(VEC3, "LinearVelocity", vec![0; 12]),
    )?;
    a.feed(launch_vel, VEC3, "AngularVelocity", launch_ang, "Vector")?;
    a.feed(launch_vel, VEC3, "LinearVelocity", launch_lin, "Vector3f")?;
    let launch_t: usize = a.add_node(&counter(&format!("{seed} launch t"), 5.0))?;
    let launch_fx: usize = emit_contact_fx(a, &format!("{seed} launch fx"))?;
    let launch_phase: usize = a.add_node(&timed(&format!("{seed} launch phase"), &[launch_t, launch_vel, launch_fx, nodes.atk_hitbox]))?;
    let air_t: usize = a.add_node(&counter(&format!("{seed} air t"), 52.0))?;
    let wake: usize = a.add_node(&Spec::node(ACTIVATE_RB, &format!("{seed} wake")).prop(1, "ExecuteEveryFrame", flag(true)))?;
    let air_phase: usize = a.add_node(&timed(&format!("{seed} air phase"), &[air_t, nodes.atk_hitbox, wake]))?;
    let hop_upd: usize = a.add_node(&run_of(&format!("{seed} upd"), &[launch_phase, air_phase], false))?;
    let land_fx: usize = emit_contact_fx(a, &format!("{seed} land fx"))?;
    let hop_leave: usize = a.add_node(&all_of(&format!("{seed} leave"), &[nodes.chase_leave, land_fx]))?;
    let hop_state: usize = state_node(a, &format!("{seed} arc"), nodes.chase_enter, hop_upd, hop_leave)?;
    let seq: usize = a.add_node(&run_of(&format!("{seed} seq"), &[wind, nodes.step_ant_ed, nodes.step_attack, hop_state], false))?;
    let dummy: usize = a.add_node(&Spec::node(IDLE, &format!("{seed} s enter")))?;
    state_node(a, &format!("{seed} state"), dummy, seq, nodes.roll_leave)
}

fn prepare_dart(a: &mut Ainb, seed: &str, slot: &str, bone: &str) -> Res<usize> {
    let slot_k: Vec<u8> = key_bytes(a, slot);
    let bone_k: Vec<u8> = key_bytes(a, bone);
    a.add_node(
        &Spec::node(PREPARE, seed)
            .prop(1, "IsSuccessOnPrepare", flag(false))
            .idle(0, "ShootedIndex", s32_le(-1))
            .idle(1, "IsEnabledAttention", flag(false))
            .constant(1, "IsSetParentChildDependency", flag(true))
            .idle(2, "PrepareScale", f32_le(-1.0))
            .constant(3, "ActorName", slot_k)
            .constant(3, "TrackBoneName", bone_k)
            .constant(VEC3, "PreparePos", vec3_bytes(0.0, 0.35, 0.55))
            .idle_ptr("OverwriteParam", OVERWRITE)
            .idle_ptr("PrepareRot", MAT33)
            .spare(0, "ShootableIndex"),
    )
}

fn shoot_dart(a: &mut Ainb, seed: &str, slot: &str, speed: f32) -> Res<usize> {
    let me: usize = a.add_node(&Spec::query(GET_POS, &format!("{seed} me")).spare(VEC3, "Position"))?;
    let target: usize = live_target(a, &format!("{seed} target"))?;
    let dir: usize = toward(a, &format!("{seed} dir"), true, (me, "Position"), (target, "LastUpdatedPos"))?;
    let vel: usize = a.add_node(
        &Spec::query(MUL_VEC, &format!("{seed} vel"))
            .constant(2, "F32", f32_le(speed))
            .idle(VEC3, "Vector", vec![0; 12])
            .spare(VEC3, "Vector"),
    )?;
    a.feed(vel, VEC3, "Vector", dir, "TargetDirection")?;
    let slot_k: Vec<u8> = key_bytes(a, slot);
    let fire: usize = a.add_node(
        &Spec::node(SHOOT, seed)
            .prop(1, "ExecuteEveryFrame", flag(false))
            .idle(0, "ActorIndex", s32_le(-1))
            .idle(0, "AddDamage", s32_le(0))
            .idle(0, "AttackParamAttackType", s32_le(1))
            .idle(0, "LayerSensor", s32_le(8))
            .idle(1, "IsAddBaseAttack", flag(false))
            .constant(1, "IsSetLayerSensorFromAffiliation", flag(true))
            .idle(2, "DamageRate", f32_le(1.0))
            .constant(3, "ActorName", slot_k)
            .idle(VEC3, "InitAngularVel", vec![0; 12])
            .idle(VEC3, "InitVel", vec![0; 12])
            .idle_ptr("ActorNameHash", U32_PTR)
            .idle_ptr("OverwriteParam", OVERWRITE),
    )?;
    a.feed(fire, VEC3, "InitVel", vel, "Vector")?;
    Ok(fire)
}

fn build_volley_branch(a: &mut Ainb, seed: &str, nodes: &SpikeNodes, slot: &str, bone: &str, gap_frames: i32, dart_speed: f32) -> Res<usize> {
    let wind_t: usize = a.add_node(&counter(&format!("{seed} wind t"), 26.0))?;
    let wind: usize = a.add_node(&timed(&format!("{seed} wind"), &[wind_t, nodes.step_ant_st]))?;
    let prep1_t: usize = a.add_node(&counter(&format!("{seed} prep1 t"), 8.0))?;
    let prep1: usize = prepare_dart(a, &format!("{seed} prep1"), slot, bone)?;
    let charge1: usize = a.add_node(&timed(&format!("{seed} charge1"), &[prep1_t, prep1, nodes.rotate_to_target]))?;
    let shot1: usize = shoot_dart(a, &format!("{seed} shot1"), slot, dart_speed)?;
    let gap_t: usize = a.add_node(&counter(&format!("{seed} gap t"), gap_frames as f32))?;
    let prep2: usize = prepare_dart(a, &format!("{seed} prep2"), slot, bone)?;
    let charge2: usize = a.add_node(&timed(&format!("{seed} charge2"), &[gap_t, prep2, nodes.rotate_to_target]))?;
    let shot2: usize = shoot_dart(a, &format!("{seed} shot2"), slot, dart_speed)?;
    let dis_k: Vec<u8> = key_bytes(a, "SpikeDisappear");
    let empty_k: Vec<u8> = key_bytes(a, "");
    let retract_as: usize = a.add_node(
        &Spec::node(PLAY_ONCE, &format!("{seed} retract as"))
            .prop(1, "ExecuteEveryFrame", flag(false))
            .prop(1, "IsIgnoreSameCommand", flag(false))
            .prop(2, "PlayRate", f32_le(1.0))
            .prop(3, "ASCommand", dis_k)
            .prop(3, "Partial", empty_k),
    )?;
    let appear_k: Vec<u8> = key_bytes(a, "IsSpikeAppear");
    let clear_appear: usize = a.add_node(
        &Spec::node(SET_BOOL, &format!("{seed} clear appear"))
            .prop(0, "BlackboardType", s32_le(1))
            .prop(1, "ExecuteOnce", flag(true))
            .prop(1, "IsIgnoreNotExistsError", flag(false))
            .prop(3, "BlackboardKey", appear_k)
            .idle(1, "Bool", flag(false)),
    )?;
    let post_shot_t: usize = a.add_node(&counter(&format!("{seed} post shot t"), 18.0))?;
    let rec_t: usize = a.add_node(&counter(&format!("{seed} rec t"), 27.0))?;
    let seq: usize = a.add_node(&run_of(&format!("{seed} seq"), &[wind, nodes.step_ant_ed, nodes.step_attack, charge1, shot1, charge2, shot2, post_shot_t, retract_as, clear_appear, rec_t], false))?;
    let dummy: usize = a.add_node(&Spec::node(IDLE, &format!("{seed} enter")))?;
    let sleep: usize = sleep_unfired(a, &format!("{seed} leave sleep"))?;
    let leave: usize = a.add_node(&all_of(&format!("{seed} leave"), &[nodes.roll_leave, sleep]))?;
    state_node(a, &format!("{seed} state"), dummy, seq, leave)
}

fn build_zigzag_branch(a: &mut Ainb, seed: &str, nodes: &SpikeNodes, brake_frames: i32, speed2: f32) -> Res<usize> {
    let dash1: usize = roll_segment_angled(a, &format!("{seed} dash1"), nodes, 22.0, 7.0, 0.70)?;
    let brake_t: usize = a.add_node(&counter(&format!("{seed} brake t"), brake_frames as f32))?;
    let stop_v: usize = a.add_node(
        &Spec::node(ZERO_LIN, &format!("{seed} stop"))
            .prop(1, "ExecuteEveryFrame", flag(true))
            .idle(VEC3, "Velocity", vec![0; 12]),
    )?;
    let ant_k: Vec<u8> = key_bytes(a, "Anticipation_St");
    let empty_k: Vec<u8> = key_bytes(a, "");
    let anim: usize = a.add_node(
        &Spec::node(PLAY, &format!("{seed} brake as"))
            .prop(1, "BusyUntilFinished", flag(false))
            .prop(1, "IsIgnoreSameCommand", flag(false))
            .prop(2, "PlayRate", f32_le(1.0))
            .prop(3, "ASCommand", ant_k)
            .prop(3, "Partial", empty_k),
    )?;
    let skid_fx: usize = emit_contact_fx(a, &format!("{seed} skid fx"))?;
    let brake: usize = a.add_node(&timed(&format!("{seed} brake"), &[brake_t, stop_v, anim, nodes.rotate_to_target, skid_fx]))?;
    let atk_k: Vec<u8> = key_bytes(a, "Attack");
    let empty_k2: Vec<u8> = key_bytes(a, "");
    let atk2: usize = a.add_node(
        &Spec::node(PLAY_ONCE, &format!("{seed} atk2 as"))
            .prop(1, "ExecuteEveryFrame", flag(false))
            .prop(1, "IsIgnoreSameCommand", flag(false))
            .prop(2, "PlayRate", f32_le(1.0))
            .prop(3, "ASCommand", atk_k)
            .prop(3, "Partial", empty_k2),
    )?;
    let dash2: usize = roll_segment(a, &format!("{seed} dash2"), nodes, 48.0, speed2)?;
    let seq: usize = a.add_node(&run_of(&format!("{seed} seq"), &[nodes.step_ant_st, nodes.step_ant_ed, nodes.step_attack, dash1, brake, atk2, dash2], false))?;
    let dummy: usize = a.add_node(&Spec::node(IDLE, &format!("{seed} enter")))?;
    state_node(a, &format!("{seed} state"), dummy, seq, nodes.roll_leave)
}

fn start_spines(a: &mut Ainb, seed: &str, play_rate: f32) -> Res<usize> {
    let cmd: Vec<u8> = key_bytes(a, "Anticipation_St");
    let empty: Vec<u8> = key_bytes(a, "");
    a.add_node(
        &Spec::node(PLAY, seed)
            .prop(1, "BusyUntilFinished", flag(false))
            .prop(1, "IsIgnoreSameCommand", flag(false))
            .prop(2, "PlayRate", f32_le(play_rate))
            .prop(3, "ASCommand", cmd)
            .prop(3, "Partial", empty),
    )
}

fn bait_pulse(a: &mut Ainb, seed: &str) -> Res<usize> {
    let out_t: usize = a.add_node(&counter(&format!("{seed} out t"), PULSE_FRAMES))?;
    let spines: usize = start_spines(a, &format!("{seed} spines"), PULSE_RATE)?;
    let fx: usize = emit_contact_fx(a, &format!("{seed} fx"))?;
    let out: usize = a.add_node(&timed(&format!("{seed} out"), &[out_t, spines, fx]))?;
    let hide_k: Vec<u8> = key_bytes(a, "SpikeDisappear");
    let empty_k: Vec<u8> = key_bytes(a, "");
    let hide: usize = a.add_node(
        &Spec::node(PLAY_ONCE, &format!("{seed} hide"))
            .prop(1, "ExecuteEveryFrame", flag(false))
            .prop(1, "IsIgnoreSameCommand", flag(false))
            .prop(2, "PlayRate", f32_le(1.0))
            .prop(3, "ASCommand", hide_k)
            .prop(3, "Partial", empty_k),
    )?;
    let rest_t: usize = a.add_node(&counter(&format!("{seed} rest t"), PULSE_REST_FRAMES))?;
    a.add_node(&run_of(seed, &[out, hide, rest_t], false))
}

fn link_within(a: &mut Ainb, seed: &str, dist: f32) -> Res<usize> {
    let me: usize = a.add_node(&Spec::query(GET_POS, &format!("{seed} me")).spare(VEC3, "Position"))?;
    let target: usize = live_target(a, &format!("{seed} target"))?;
    let gap: usize = toward(a, &format!("{seed} gap"), false, (me, "Position"), (target, "LastUpdatedPos"))?;
    let near: usize = a.add_node(&Spec::query(AT_MOST, seed).idle(2, "F32", f32_le(0.0)).constant(2, "F32Base", f32_le(dist)).out(1, "Bool"))?;
    a.feed(near, 2, "F32", gap, "TargetDistance")?;
    Ok(near)
}

fn build_bait_branch(a: &mut Ainb, seed: &str, nodes: &SpikeNodes, retreat_frames: i32, retreat_speed: f32, trigger_dist: f32) -> Res<usize> {
    let back_t: usize = a.add_node(&counter(&format!("{seed} back t"), retreat_frames as f32))?;
    let back_v: usize = rolling_chase_vel_angled(a, &format!("{seed} back"), retreat_speed, std::f32::consts::PI)?;
    let back_upd: usize = a.add_node(&timed(&format!("{seed} back update"), &[back_t, back_v]))?;
    let retreat: usize = state_node(a, &format!("{seed} back state"), nodes.chase_enter, back_upd, nodes.chase_leave)?;
    let brake_t: usize = a.add_node(&counter(&format!("{seed} brake t"), BAIT_BRAKE_FRAMES))?;
    let stop_v: usize = a.add_node(
        &Spec::node(ZERO_LIN, &format!("{seed} stop"))
            .prop(1, "ExecuteEveryFrame", flag(true))
            .idle(VEC3, "Velocity", vec![0; 12]),
    )?;
    let brake: usize = a.add_node(&timed(&format!("{seed} brake"), &[brake_t, stop_v]))?;

    let pulse1: usize = bait_pulse(a, &format!("{seed} pulse1"))?;
    let pulse2: usize = bait_pulse(a, &format!("{seed} pulse2"))?;
    let one_only: usize = a.add_node(&Spec::node(SUCCESS, &format!("{seed} one only")))?;
    let second: usize = drawn(a, &format!("{seed} second"), SECOND_PULSE_CHANCE, pulse2, one_only)?;
    let pulses: usize = a.add_node(&run_of(&format!("{seed} pulses"), &[pulse1, second], false))?;
    let still: usize = rolling_chase_vel_angled(a, &format!("{seed} still"), 0.0, 0.0)?;
    let lure: usize = a.add_node(&timed(&format!("{seed} lure"), &[pulses, still]))?;

    let near: usize = link_within(a, &format!("{seed} near"), trigger_dist)?;
    let sprung: usize = a.add_node(&Spec::node(SUCCESS, &format!("{seed} sprung")))?;
    let watch: usize = a.add_node(&hook::switch(&format!("{seed} watch"), near, sprung, lure))?;

    let snap_t: usize = a.add_node(&counter(&format!("{seed} snap t"), SNAP_FRAMES))?;
    let snap_spines: usize = start_spines(a, &format!("{seed} snap spines"), 1.0)?;
    let snap_fx: usize = emit_contact_fx(a, &format!("{seed} snap fx"))?;
    let snap: usize = a.add_node(&timed(&format!("{seed} snap"), &[snap_t, nodes.lock_body, snap_spines, snap_fx]))?;
    let lunge: usize = roll_segment(a, &format!("{seed} lunge"), nodes, LUNGE_FRAMES, LUNGE_SPEED)?;
    let strike: usize = a.add_node(&run_of(&format!("{seed} strike"), &[snap, nodes.step_ant_ed, nodes.step_attack, lunge], false))?;
    let no_bite: usize = a.add_node(&Spec::node(SUCCESS, &format!("{seed} no bite")))?;
    let trap: usize = sticky_switch(a, &format!("{seed} trap"), near, strike, no_bite)?;
    let watch_seed: String = format!("{seed} watch then trap");
    let mut watch_run: Spec = run_of(&watch_seed, &[watch, trap], false);
    for x in watch_run.props.iter_mut().filter(|x| x.1 == "IsUpdateNextInFrame") {
        x.2 = flag(true);
    }
    let watch_trap: usize = a.add_node(&watch_run)?;

    let seq: usize = a.add_node(&run_of(&format!("{seed} seq"), &[retreat, brake, watch_trap], false))?;
    let dummy: usize = a.add_node(&Spec::node(IDLE, &format!("{seed} enter")))?;
    state_node(a, &format!("{seed} state"), dummy, seq, nodes.roll_leave)
}

fn trim_cooldowns(a: &mut Ainb, cooldown: f32) {
    for el in a.find_els(COUNTER) {
        if a.prop_f32(el, "BaseFrameTime").is_some_and(|v| (v - VANILLA_COOLDOWN).abs() < 0.5) {
            let _ = a.set_prop_f32(el, "BaseFrameTime", cooldown);
        }
    }
}

pub(super) fn apply(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at_idx: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let refuse = |why: &str| Refusal::new(Kind::BadValue, format!("{}: {why}", n.enemy)).at_change(at_idx).at_card(CARD.id);
    let donor_actor: String = param_str(&CARD, values, "donor_actor", at_idx)?;
    let donor_projectile: String = param_str(&CARD, values, "donor_projectile", at_idx)?;
    let slot: String = param_str(&CARD, values, "slot", at_idx)?;
    let bone: String = param_str(&CARD, values, "bone", at_idx)?;
    let cooldown: f32 = param_f32(&CARD, values, "cooldown_frames", at_idx)?;
    let w_feint: i32 = param_s32(&CARD, values, "feint_weight", at_idx)?;
    let feint_hold: i32 = param_s32(&CARD, values, "feint_hold_frames", at_idx)?;
    let surge_speed: f32 = param_f32(&CARD, values, "surge_speed", at_idx)?;
    let w_hop: i32 = param_s32(&CARD, values, "hop_weight", at_idx)?;
    let hop_up: f32 = param_f32(&CARD, values, "hop_up_speed", at_idx)?;
    let hop_fwd: f32 = param_f32(&CARD, values, "hop_fwd_speed", at_idx)?;
    let w_volley: i32 = param_s32(&CARD, values, "volley_weight", at_idx)?;
    let volley_gap: i32 = param_s32(&CARD, values, "volley_gap_frames", at_idx)?;
    let dart_speed: f32 = param_f32(&CARD, values, "dart_speed", at_idx)?;
    let dart_damage: i32 = param_s32(&CARD, values, "dart_damage", at_idx)?;
    let w_zigzag: i32 = param_s32(&CARD, values, "zigzag_weight", at_idx)?;
    let zigzag_brake: i32 = param_s32(&CARD, values, "zigzag_brake_frames", at_idx)?;
    let zigzag_speed: f32 = param_f32(&CARD, values, "zigzag_speed", at_idx)?;
    let w_bait: i32 = param_s32(&CARD, values, "bait_weight", at_idx)?;
    let bait_frames: i32 = param_s32(&CARD, values, "bait_retreat_frames", at_idx)?;
    let bait_speed: f32 = param_f32(&CARD, values, "bait_retreat_speed", at_idx)?;
    let bait_dist: f32 = param_f32(&CARD, values, "bait_trigger_dist", at_idx)?;

    if !(45.0..=180.0).contains(&cooldown) {
        return Err(refuse("cooldown_frames must be between 45 and 180").into());
    }
    for w in [w_feint, w_hop, w_volley, w_zigzag, w_bait] {
        if !(0..=100).contains(&w) {
            return Err(refuse("move weights must be between 0 and 100").into());
        }
    }
    if w_feint + w_hop + w_volley + w_zigzag + w_bait > 100 {
        return Err(refuse("sum of move weights must not exceed 100").into());
    }
    if !(22..=75).contains(&feint_hold) || !(3.0..=12.0).contains(&surge_speed) {
        return Err(refuse("feint_hold_frames must be 22..=75 and surge_speed 3.0..=12.0").into());
    }
    if !(2.0..=12.0).contains(&hop_up) || !(2.0..=14.0).contains(&hop_fwd) {
        return Err(refuse("hop speeds out of range").into());
    }
    if !(10..=60).contains(&volley_gap) || !(4.0..=30.0).contains(&dart_speed) || !(1..=20).contains(&dart_damage) {
        return Err(refuse("volley parameters out of range").into());
    }
    if !(22..=60).contains(&zigzag_brake) || !(3.0..=12.0).contains(&zigzag_speed) {
        return Err(refuse("zigzag parameters out of range").into());
    }
    if !(12..=60).contains(&bait_frames) || !(2.0..=12.0).contains(&bait_speed) || !(1.5..=8.0).contains(&bait_dist) {
        return Err(refuse("bait_retreat_frames must be 12..=60, bait_retreat_speed 2.0..=12.0 and bait_trigger_dist 1.5..=8.0").into());
    }

    let proj_name: String = derived_projectile_name(&donor_projectile, &n.enemy, "");
    let conv: Conversion = Conversion {
        damage: dart_damage,
        spare_enemies: true,
        ignore_water: true,
        survive_water: true,
        ..Conversion::default()
    };
    attach_shooter_pack(&CARD, es, rf, n, st, at_idx, &donor_actor, &donor_projectile, &proj_name, 30.0, 1.0, 1.0, 0, &conv, true, Some(&slot))?;

    let brain: String = own_brain(&CARD, es, n, st, at_idx)?;
    let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&brain).ok_or(E::Format("spike_arsenal: brain missing"))?;
    let nodes: SpikeNodes = find_nodes(a)?;
    trim_cooldowns(a, cooldown);

    let seed: String = format!("{} spike", n.enemy);
    let mut next: usize = nodes.vanilla_roll;
    let mut rem: i32 = 100 - (w_feint + w_hop + w_volley + w_zigzag + w_bait);

    if w_bait > 0 {
        let br: usize = build_bait_branch(a, &format!("{seed} bait"), &nodes, bait_frames, bait_speed, bait_dist)?;
        rem += w_bait;
        let pct: i32 = (w_bait * 100 + rem / 2) / rem;
        next = drawn(a, &format!("{seed} pick bait"), pct, br, next)?;
    }
    if w_zigzag > 0 {
        let br: usize = build_zigzag_branch(a, &format!("{seed} zigzag"), &nodes, zigzag_brake, zigzag_speed)?;
        rem += w_zigzag;
        let pct: i32 = (w_zigzag * 100 + rem / 2) / rem;
        next = drawn(a, &format!("{seed} pick zigzag"), pct, br, next)?;
    }
    if w_volley > 0 {
        let br: usize = build_volley_branch(a, &format!("{seed} volley"), &nodes, &slot, &bone, volley_gap, dart_speed)?;
        rem += w_volley;
        let pct: i32 = (w_volley * 100 + rem / 2) / rem;
        next = drawn(a, &format!("{seed} pick volley"), pct, br, next)?;
    }
    if w_hop > 0 {
        let br: usize = build_hop_branch(a, &format!("{seed} hop"), &nodes, hop_up, hop_fwd)?;
        rem += w_hop;
        let pct: i32 = (w_hop * 100 + rem / 2) / rem;
        next = drawn(a, &format!("{seed} pick hop"), pct, br, next)?;
    }
    if w_feint > 0 {
        let br: usize = build_feint_branch(a, &format!("{seed} feint"), &nodes, feint_hold, surge_speed)?;
        rem += w_feint;
        let pct: i32 = (w_feint * 100 + rem / 2) / rem;
        next = drawn(a, &format!("{seed} pick feint"), pct, br, next)?;
    }

    let first: usize = a.params[nodes.stack].pl[CHILDREN][1] as usize;
    a.params[nodes.stack].plugs[first].a = next as u32;

    let atk_first: usize = a.params[nodes.attack_state].pl[CHILDREN][1] as usize;
    let atk_leave: usize = a.params[nodes.attack_state].plugs[atk_first + 2].a as usize;
    let leave_sleep: usize = sleep_unfired(a, &format!("{seed} atk leave sleep"))?;
    let wrapped_leave: usize = a.add_node(&all_of(&format!("{seed} atk leave"), &[atk_leave, leave_sleep]))?;
    a.params[nodes.attack_state].plugs[atk_first + 2].a = wrapped_leave as u32;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::apply::{apply as apply_recipe, Applied};
    use crate::fight::recipe::{parse, Change, Layers, Recipe};

    fn romfs() -> Option<Romfs> {
        let dir: std::path::PathBuf = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from)?;
        if dir.is_dir() { Romfs::open(&dir).ok() } else { None }
    }

    fn pack(rf: &mut Romfs) -> Vec<Entry> {
        sarc::parse(&rf.read_zs(&pk::pack_of("Enemy_Spike")).unwrap()).unwrap()
    }

    #[test]
    fn feat_spike_arsenal_applies_cleanly_and_audits_zero_findings() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack(&mut rf);
        let raw: &str = include_str!("../../../../../../data/behaviors/Enemy_Spike.json");
        let base_recipe: Recipe = parse(raw).unwrap();
        let normal: Recipe = Layers::enhanced(false).resolve(&base_recipe).unwrap();
        assert!(normal.changes.is_empty());

        let enhanced: Recipe = Layers::enhanced(true).resolve(&base_recipe).unwrap();
        let ap: Applied = apply_recipe(&es, &enhanced, &mut rf).unwrap();
        assert!(!ap.extra_packs.is_empty(), "expected cloned SkullKid_Bullet pack");
        let brain_path: &String = ap.own.iter().find(|p| p.ends_with(".root.ainb")).unwrap();
        let brain: Ainb = Ainb::parse(&find_entry(&ap.entries, brain_path).unwrap().data).unwrap();
        let findings: Vec<String> = audit(&brain).into_iter().map(|f| format!("{f:?}")).collect();
        assert!(findings.is_empty(), "AINB audit findings: {findings:?}");
        assert!(brain.els.len() > 240);
        let trimmed: usize = brain
            .find_els(COUNTER)
            .into_iter()
            .filter(|&el| brain.prop_f32(el, "BaseFrameTime").is_some_and(|v| (v - 90.0).abs() < 0.5))
            .count();
        assert_eq!(trimmed, 2);
    }

    fn reach(a: &Ainb, top: usize) -> Vec<usize> {
        let mut out: Vec<usize> = vec![top];
        let mut at: usize = 0;
        while at < out.len() {
            for k in kids(a, out[at]) {
                if !out.contains(&k) {
                    out.push(k);
                }
            }
            at += 1;
        }
        out
    }

    fn number(a: &Ainb, i: usize, name: &str) -> Option<f32> {
        let val: Vec<u8> = a.input(2, a.find_in(i, 2, name)?)?.val;
        Some(f32::from_le_bytes(val.get(..4)?.try_into().ok()?))
    }

    fn plays(a: &Ainb, ids: &[usize], cmd: &str) -> Vec<f32> {
        ids.iter().filter(|&&i| a.prop_str(i, "ASCommand") == Some(cmd)).filter_map(|&i| a.prop_f32(i, "PlayRate")).collect()
    }

    #[test]
    fn feat_spike_arsenal_bait_lures_unarmed_and_strikes_only_when_link_is_near() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack(&mut rf);
        let base_recipe: Recipe = parse(include_str!("../../../../../../data/behaviors/Enemy_Spike.json")).unwrap();
        let enhanced: Recipe = Layers::enhanced(true).resolve(&base_recipe).unwrap();
        let ap: Applied = apply_recipe(&es, &enhanced, &mut rf).unwrap();
        let brain_path: &String = ap.own.iter().find(|p| p.ends_with(".root.ainb")).unwrap();
        let a: Ainb = Ainb::parse(&find_entry(&ap.entries, brain_path).unwrap().data).unwrap();
        let near: usize = a.find_els(AT_MOST).into_iter().find(|&i| number(&a, i, "F32Base") == Some(3.8)).unwrap();
        let gap: usize = a.input(2, a.find_in(near, 2, "F32").unwrap()).unwrap().src as usize;
        assert_eq!(a.el_name(gap), "QueryMathCalcDirAndDistToTarget");
        let gates: Vec<usize> = (0..a.els.len())
            .filter(|&i| a.find_in(i, 1, "Input").and_then(|g| a.input(1, g)).is_some_and(|x| x.src == near as i16))
            .collect();
        let [watch, trap] = gates.as_slice() else { panic!("expected the watch and trap gates, got {gates:?}") };
        let hitbox: usize = a.find_els("ExecuteSensorHitSetupAttack")[0];
        let watch_kids: Vec<usize> = kids(&a, *watch);
        let trap_kids: Vec<usize> = kids(&a, *trap);
        assert_eq!(a.el_name(watch_kids[0]), SUCCESS);
        assert_eq!(a.el_name(trap_kids[1]), SUCCESS);

        let lure: Vec<usize> = reach(&a, watch_kids[1]);
        assert!(!lure.contains(&hitbox));
        assert!(!lure.iter().any(|&i| a.prop_str(i, "BlackboardKey") == Some("IsSpikeAppear")));
        assert_eq!(plays(&a, &lure, "Anticipation_St"), [PULSE_RATE; 2]);
        assert_eq!(plays(&a, &lure, "SpikeDisappear"), [1.0; 2]);

        let strike: Vec<usize> = reach(&a, trap_kids[0]);
        assert!(strike.contains(&hitbox));
        assert!(strike.iter().any(|&i| a.prop_str(i, "BlackboardKey") == Some("IsSpikeAppear")));
        let steps: Vec<usize> = kids(&a, trap_kids[0]);
        assert_eq!(steps.len(), 4);
        assert_eq!(plays(&a, &reach(&a, steps[0]), "Anticipation_St"), [1.0]);

        let run: usize = a.parents_of(*trap)[0].0;
        assert_eq!(kids(&a, run), [*watch, *trap]);
        let seq: usize = a.parents_of(run)[0].0;
        let before: Vec<usize> = kids(&a, seq);
        assert_eq!(before.len(), 3);
        assert!(before[..2].iter().all(|&i| !reach(&a, i).contains(&hitbox)));
        let state: usize = a.parents_of(seq)[0].0;
        let stack: usize = a.find_els(STACK).into_iter().find(|&i| reach(&a, i).contains(&state)).unwrap();
        assert_eq!(kids(&a, stack).len(), 2);
        let leave: Vec<usize> = reach(&a, kids(&a, state)[2]);
        assert!(leave.iter().any(|&i| a.prop_str(i, "BlackboardKey") == Some("IsSpikeAppear")));
    }

    #[test]
    fn feat_spike_arsenal_refuses_bad_values() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack(&mut rf);
        let mk = |values: Vec<(&str, J)>| -> Recipe {
            let mut r: Recipe = parse(r#"{"format":2,"enemy":"Enemy_Spike","base":"Enemy_Spike","changes":[]}"#).unwrap();
            r.changes = vec![Change::Behavior {
                id: "s".to_string(),
                card: CARD.id.to_string(),
                values: values.into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
            }];
            r
        };
        for good in [
            vec![],
            vec![("bait_weight", J::Int(0))],
            vec![("bait_weight", J::Int(28))],
            vec![("bait_retreat_frames", J::Int(12)), ("bait_retreat_speed", J::Num(2.0)), ("bait_trigger_dist", J::Num(1.5))],
            vec![("bait_retreat_frames", J::Int(60)), ("bait_retreat_speed", J::Num(12.0)), ("bait_trigger_dist", J::Num(8.0))],
        ] {
            assert!(apply_recipe(&es, &mk(good.clone()), &mut rf).is_ok(), "{good:?}");
        }
        for bad in [
            vec![("bait_weight", J::Int(-1))],
            vec![("bait_weight", J::Int(29))],
            vec![("bait_retreat_frames", J::Int(11))],
            vec![("bait_retreat_frames", J::Int(61))],
            vec![("bait_retreat_speed", J::Num(1.9))],
            vec![("bait_retreat_speed", J::Num(12.1))],
            vec![("bait_trigger_dist", J::Num(1.4))],
            vec![("bait_trigger_dist", J::Num(8.1))],
            vec![("cooldown_frames", J::Num(10.0))],
            vec![("feint_hold_frames", J::Int(10))],
            vec![("feint_weight", J::Int(60)), ("hop_weight", J::Int(60))],
            vec![("dart_damage", J::Int(0))],
            vec![("zigzag_brake_frames", J::Int(15))],
        ] {
            assert!(matches!(apply_recipe(&es, &mk(bad.clone()), &mut rf), Err(Fail::Refused(_))), "{bad:?}");
        }
    }
}
