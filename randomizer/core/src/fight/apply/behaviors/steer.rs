use super::*;
use crate::ainb::build::ROLE;
use crate::ainb::graft::{clone_leaf, ENTRY};

pub(super) const LIVE_TARGET: &str = "QueryTargetGetTargetInfoActor";
pub(super) const MAT33: &str = "const sead::Matrix33f";
pub(super) const U32_PTR: &str = "const u32";
pub(super) const VEC3: usize = 4;
const ACTOR_ID: &str = "engine::actor::ActorId";
const FACE_RATE: f32 = 15.0;
const AS_BLACKBOARD: i32 = 3;
const DIRECTION_ANGLE: &str = "DirectionAngle";

pub(super) fn f32_le(v: f32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

pub(super) fn s32_le(v: i32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

pub(super) fn query<'a>(name: &'a str, seed: &'a str) -> Spec<'a> {
    let mut s: Spec = Spec::node(name, seed);
    s.role = QUERY;
    s
}

pub(super) fn private_leaf(a: &mut Ainb, el: usize, seed: &str) -> Res<usize> {
    let copy: usize = clone_leaf(a, el, seed)?;
    a.els[copy][ROLE] &= !ENTRY;
    Ok(copy)
}

pub(super) fn live_target(a: &mut Ainb, seed: &str) -> Res<usize> {
    a.add_node(
        &Spec::query(LIVE_TARGET, seed)
            .idle(0, "TargetSlot", s32_le(0))
            .spare(0, "Affinity")
            .spare(1, "isForbidAttackPermission")
            .spare(1, "IsTargetInfoUpToDate")
            .spare(1, "IsValidTargetInfo")
            .spare(2, "FrameTimeSinceLastUpdate")
            .spare(2, "FrameTimeSinceTargetSet")
            .spare(VEC3, "LastUpdatedAttackPos")
            .spare(VEC3, "LastUpdatedLinearVelocity")
            .spare(VEC3, "LastUpdatedLookAtPos")
            .spare(VEC3, "LastUpdatedPos")
            .spare_ptr("ActorId", ACTOR_ID)
            .spare_ptr("LastUpdatedRot", MAT33)
            .spare_ptr("PerceptionEmitterID", U32_PTR)
            .spare_ptr("TransceiverID", U32_PTR),
    )
}

pub(super) fn toward(a: &mut Ainb, seed: &str, flat: bool, from: (usize, &str), to: (usize, &str)) -> Res<usize> {
    let dir: usize = a.add_node(
        &query("QueryMathCalcDirAndDistToTarget", seed)
            .prop(1, "CalcOnXZPlane", hook::flag(flat))
            .prop(1, "OutputOnlyOnEnter", hook::flag(false))
            .idle(VEC3, "StartPosition", vec![0; 12])
            .idle(VEC3, "TargetPosition", vec![0; 12])
            .spare(2, "TargetDistance")
            .spare(2, "TargetWorldYDistance")
            .spare(VEC3, "TargetDirection"),
    )?;
    a.feed(dir, VEC3, "StartPosition", from.0, from.1)?;
    a.feed(dir, VEC3, "TargetPosition", to.0, to.1)?;
    Ok(dir)
}

fn headings(a: &mut Ainb, seed: &str) -> Res<(usize, usize)> {
    let target: usize = live_target(a, &format!("{seed} target"))?;
    let me: usize = a.add_node(&Spec::query("QueryActorGetPosition", &format!("{seed} position")).spare(VEC3, "Position"))?;
    let dir: usize = toward(a, &format!("{seed} direction"), true, (me, "Position"), (target, "LastUpdatedPos"))?;
    let ahead: usize = a.add_node(&Spec::query("QueryPhysicsCctGetForwardDir", &format!("{seed} ahead")).spare(VEC3, "Vector"))?;
    Ok((ahead, dir))
}

pub(super) fn face_target(a: &mut Ainb, seed: &str) -> Res<usize> {
    let (ahead, dir): (usize, usize) = headings(a, seed)?;
    let turn: usize = a.add_node(
        &Spec::query("QueryApproachDesiredRotation", &format!("{seed} turn"))
            .idle(2, "ApproachedAngleThreshold", f32_le(0.0875))
            .idle(2, "ApproachRate", f32_le(0.14))
            .idle(2, "MinRotateRate", f32_le(0.1))
            .constant(2, "RotationSpeed", f32_le(FACE_RATE))
            .idle(VEC3, "Current", vec![0; 12])
            .idle(VEC3, "Desired", vec![0; 12])
            .spare(1, "IsReached")
            .spare(VEC3, "Result"),
    )?;
    a.feed(turn, VEC3, "Current", ahead, "Vector")?;
    a.feed(turn, VEC3, "Desired", dir, "TargetDirection")?;
    let set: usize = a.add_node(
        &Spec::node("ExecutePhysicsSetForwardDir", &format!("{seed} face")).prop(1, "IsDirZeroWhenLeave", hook::flag(false)).idle(VEC3, "Vector", vec![0; 12]),
    )?;
    a.feed(set, VEC3, "Vector", turn, "Result")?;
    Ok(set)
}

pub(super) fn bank_to_target(a: &mut Ainb, seed: &str) -> Res<usize> {
    let (ahead, dir): (usize, usize) = headings(a, seed)?;
    let angle: usize = a.add_node(
        &Spec::query("QueryCalcSubsTwoVecAngleXZ", &format!("{seed} angle"))
            .idle(VEC3, "FromVector", vec![0; 12])
            .idle(VEC3, "ToVector", vec![0; 12])
            .spare(0, "Dir")
            .spare(2, "SubsAngle")
            .out(2, "SubsAngleSigned"),
    )?;
    a.feed(angle, VEC3, "FromVector", ahead, "Vector")?;
    a.feed(angle, VEC3, "ToVector", dir, "TargetDirection")?;
    let degrees: usize = a.add_node(&Spec::query("QueryMathrad2deg", &format!("{seed} degrees")).linked(2, "F32", angle, 1).out(2, "F32"))?;
    let key: Vec<u8> = a.pool.add(DIRECTION_ANGLE).to_le_bytes().to_vec();
    a.add_node(
        &Spec::node("ExecuteBlackboardSetF32", &format!("{seed} bank"))
            .prop(0, "BlackboardType", s32_le(AS_BLACKBOARD))
            .prop(1, "ExecuteOnce", hook::flag(false))
            .prop(1, "IsIgnoreNotExistsError", hook::flag(true))
            .prop(3, "BlackboardKey", key)
            .linked(2, "F32", degrees, 0),
    )
}
