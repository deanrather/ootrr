use super::chains::{cue_fault, private_module_step, lead_cue, module_calls, original_graph, pose, set_hop_distance, CUE_SLOT};
use super::feints::{build_draw, sticky_switch};
use super::flight::copy_module;
use super::poe::add_modc;
use super::steer::{f32_le, live_target, toward, VEC3};
use super::*;
use crate::ainb::build::{NIn, Src, CONST, PTR};
use crate::ainb::graft::{add_command, set_command};

const F32: usize = 2;
const VEC3_OUTPUT: u16 = 202;
const QUERY_MODULE: u8 = 3;
const SIGHT_DONOR: &str = "Enemy_MiddleBoss_DarkLink";
const SIGHT_MODULE: &str = "QueryDarkLinkIsPerceptedBomb.module";
const SEEN: &str = "IsPercepted";
const DIRECTION: &str = "BombDirection";
const FILTER: &str = "QueryPerceptionFilter";
const ANGLE: &str = "QueryPerceptionFilterConditionAngle";
const LESS: &str = "QueryMathLessF32";
const BOTH: &str = "QueryLogicalConjunction";
const LONG_JUMP: &str = "LongJump";
const BOMB_FLEE: &str = "BombFlee";
const ANY_ANGLE: f32 = 180.0;
const FLEE_HEIGHT: f32 = 0.7;
const FLEE_FRAMES: f32 = 24.0;
const FLEE_REST: i32 = 12;

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "armos_tactics",
    name: "Armos Tactics",
    summary: "Make a hopping enemy jump far at a distant target and sometimes hop away from a bomb it sees. Put this card after every other card that adds a move to the same attack, so that both checks come before the random pick.",
    params: &[
        ParamDef { key: "trigger", title: "Trigger action", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("BasicAttack"), tried: Tried::No, choices: &[], note: "ActionRoot command that hops through one module with a MoveDistance." },
        ParamDef { key: "long_jump_dist", title: "Long jump from", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(3.5), tried: Tried::No, choices: &[], note: "1 to 20 metres. The enemy always does the long jump when the target is farther away than this." },
        ParamDef { key: "long_jump_move", title: "Long jump length", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(4.0), tried: Tried::No, choices: &[], note: "0.5 to 8 metres, never past the target." },
        ParamDef { key: "long_jump_height", title: "Long jump height", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(1.1), tried: Tried::No, choices: &[], note: "0.1 to 4 metres." },
        ParamDef { key: "long_jump_frames", title: "Long jump air time", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(34), tried: Tried::No, choices: &[], note: "10 to 90 frames of the jump curve. Armos lands about 8 frames later." },
        ParamDef { key: "long_jump_recovery", title: "Long jump opening", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(48), tried: Tried::No, choices: &[], note: "12 to 120 frames after the landing." },
        ParamDef { key: "bomb_flee_chance", title: "Bomb flee chance", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(50), tried: Tried::No, choices: &[], note: "0 to 100 chance to hop away, rolled at the start of each attack while a bomb is in sight. Keep it below 100 when bombs are needed for the kill." },
        ParamDef { key: "bomb_range", title: "Bomb flee range", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(4.5), tried: Tried::No, choices: &[], note: "0.5 to 20 metres to the nearest bomb in sight." },
        ParamDef { key: "bomb_flee_dist", title: "Bomb flee length", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(2.2), tried: Tried::No, choices: &[], note: "0.2 to 5 metres hopped away from the bomb." },
        ParamDef { key: "lead_partial_as", title: "Lead cue AS command", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("MaterialAnim_Awake"), tried: Tried::No, choices: &[], note: "ASCommand started once on Lead cue slot before the long jump. Leave empty for no cue." },
        ParamDef { key: "lead_partial", title: "Lead cue slot", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(CUE_SLOT), tried: Tried::No, choices: &[], note: "Partial animation slot that plays Lead cue AS command." },
        ParamDef { key: "lead_frames", title: "Lead cue length", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(14), tried: Tried::No, choices: &[], note: "0 to 60 frames of waiting before the long jump while the cue plays." },
    ],
    heap_extra: 0x18000,
};

pub(super) fn donor_pack() -> String {
    pk::pack_of(SIGHT_DONOR)
}

fn only(a: &Ainb, name: &str) -> Option<usize> {
    match a.find_els(name).as_slice() {
        &[el] => Some(el),
        _ => None,
    }
}

fn own_position(a: &mut Ainb, seed: &str) -> Res<usize> {
    a.add_node(&Spec::query("QueryActorGetPosition", seed).spare(VEC3, "Position"))
}

fn both(a: &mut Ainb, seed: &str, first: (usize, &str), second: (usize, &str)) -> Res<usize> {
    let and: usize = a.add_node(&Spec::query(BOTH, seed).idle(BOOL, "ValueA", hook::flag(false)).idle(BOOL, "ValueB", hook::flag(false)).out(BOOL, "Result"))?;
    a.feed(and, BOOL, "ValueA", first.0, first.1)?;
    a.feed(and, BOOL, "ValueB", second.0, second.1)?;
    Ok(and)
}

fn patch_sight(a: &mut Ainb, seed: &str, range: f32) -> Res<bool> {
    let (Some(filter), Some(angle)) = (only(a, FILTER), only(a, ANGLE)) else {
        return Ok(false);
    };
    let (Some(limit), Some(report)) = (
        a.find_in(angle, F32, "AngleDeg"),
        (0..a.els.len()).find(|&i| a.prop_str(i, "Name") == Some(SEEN) && a.find_in(i, BOOL, "IsValid").is_some()),
    ) else {
        return Ok(false);
    };
    a.set_in_val(F32, limit, &f32_le(ANY_ANGLE))?;
    let data: i16 = a.read_out(filter, PTR, "PerceiveData")?;
    let bomb_seed: String = format!("{seed} bomb");
    let mut place: Spec = Spec::query("QueryGetPositionFromPerceptionData", &bomb_seed).spare(BOOL, "IsValid").spare(VEC3, "Position");
    place.ins.push(NIn { k: PTR, name: "PerceiveData", class: "const game::perception::PerceiveData", src: Src::Link(filter, data) });
    let bomb: usize = a.add_node(&place)?;
    backup::feed(a, filter, bomb, "PerceiveData")?;
    let me: usize = own_position(a, &format!("{seed} self"))?;
    let dir: usize = toward(a, &format!("{seed} direction"), true, (me, "Position"), (bomb, "Position"))?;
    let near: usize = a.add_node(&Spec::query(LESS, &format!("{seed} near")).idle(F32, "F32", f32_le(0.0)).constant(F32, "F32Base", f32_le(range)).out(BOOL, "Bool"))?;
    a.feed(near, F32, "F32", dir, "TargetDistance")?;
    let threat: usize = both(a, &format!("{seed} threat"), (filter, "IsValid"), (near, "Bool"))?;
    a.feed(report, BOOL, "IsValid", threat, "Result")?;
    let ahead: usize = a.add_node(&Spec::query("QueryPhysicsCctGetForwardDir", &format!("{seed} ahead")).spare(VEC3, "Vector"))?;
    let pick: usize = a.add_node(
        &Spec::query("QuerySelectVector3fByBool", &format!("{seed} bomb or ahead"))
            .idle(BOOL, "Bool", hook::flag(false))
            .idle(VEC3, "A", vec![0; 12])
            .idle(VEC3, "B", vec![0; 12])
            .spare(VEC3, "Vector"),
    )?;
    a.feed(pick, BOOL, "Bool", filter, "IsValid")?;
    a.feed(pick, VEC3, "A", dir, "TargetDirection")?;
    a.feed(pick, VEC3, "B", ahead, "Vector")?;
    let label: Vec<u8> = a.pool.add(DIRECTION).to_le_bytes().to_vec();
    let out_seed: String = format!("{seed} output");
    let mut out: Spec = Spec::composite(VEC3_OUTPUT, &out_seed).prop(STR_KIND, "Name", label).idle(VEC3, "Vector", vec![0; 12]);
    out.role = QUERY;
    let output: usize = a.add_node(&out)?;
    a.feed(output, VEC3, "Vector", pick, "Vector")?;
    Ok(true)
}

fn call_sight(a: &mut Ainb, seed: &str, sight: &str) -> Res<usize> {
    if !files(a).contains(&file(sight)) {
        add_modc(a, file(sight))?;
    }
    let mut call: Spec = Spec::node(stem(sight), seed).spare(BOOL, SEEN).spare(VEC3, DIRECTION);
    call.role = QUERY_MODULE;
    a.add_node(&call)
}

fn patch_flee(a: &mut Ainb, seed: &str, distance: f32, sight: &str) -> Res<bool> {
    let Some(hop) = set_hop_distance(a, -distance)? else {
        return Ok(false);
    };
    let (Some(steer), Some(_)) = (a.find_in(hop, BOOL, "IsOverwriteTargetDir"), a.find_in(hop, VEC3, "OverwriteTargetDir")) else {
        return Ok(false);
    };
    a.set_in_val(BOOL, steer, &hook::flag(true))?;
    a.set_in_flags(BOOL, steer, CONST)?;
    let bomb: usize = call_sight(a, seed, sight)?;
    a.feed(hop, VEC3, "OverwriteTargetDir", bomb, DIRECTION)?;
    Ok(true)
}

fn far_from_target(a: &mut Ainb, seed: &str, distance: f32) -> Res<usize> {
    let target: usize = live_target(a, &format!("{seed} target"))?;
    let me: usize = own_position(a, &format!("{seed} self"))?;
    let dir: usize = toward(a, &format!("{seed} direction"), true, (me, "Position"), (target, "LastUpdatedPos"))?;
    let far: usize = a.add_node(&Spec::query(LESS, &format!("{seed} far")).constant(F32, "F32", f32_le(distance)).idle(F32, "F32Base", f32_le(0.0)).out(BOOL, "Bool"))?;
    a.feed(far, F32, "F32Base", dir, "TargetDistance")?;
    Ok(far)
}

pub(super) fn apply(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let refuse = |why: String| Refusal::new(Kind::BadValue, format!("{}: {why}", n.enemy)).at_change(at).at_card(CARD.id);
    let ranged = |key: &str, lo: f32, hi: f32| -> Result<f32, Fail> {
        let v: f32 = param_f32(&CARD, values, key, at)?;
        if (lo..=hi).contains(&v) { Ok(v) } else { Err(refuse(format!("Use {lo} to {hi} for {key}")).into()) }
    };
    let counted = |key: &str, lo: i32, hi: i32| -> Result<i32, Fail> {
        let v: i32 = param_s32(&CARD, values, key, at)?;
        if (lo..=hi).contains(&v) { Ok(v) } else { Err(refuse(format!("Use {lo} to {hi} for {key}")).into()) }
    };
    let trigger: String = param_str(&CARD, values, "trigger", at)?;
    let jump_from: f32 = ranged("long_jump_dist", 1.0, 20.0)?;
    let jump_move: f32 = ranged("long_jump_move", 0.5, 8.0)?;
    let jump_height: f32 = ranged("long_jump_height", 0.1, 4.0)?;
    let jump_frames: i32 = counted("long_jump_frames", 10, 90)?;
    let jump_rest: i32 = counted("long_jump_recovery", 12, 120)?;
    let flee_chance: i32 = counted("bomb_flee_chance", 0, 100)?;
    let bomb_range: f32 = ranged("bomb_range", 0.5, 20.0)?;
    let flee_move: f32 = ranged("bomb_flee_dist", 0.2, 5.0)?;
    let cue: String = param_str(&CARD, values, "lead_partial_as", at)?;
    let cue_slot: String = param_str(&CARD, values, "lead_partial", at)?;
    let cue_frames: i32 = param_s32(&CARD, values, "lead_frames", at)?;
    if let Some(why) = cue_fault(&cue, &cue_slot, cue_frames) {
        return Err(refuse(why).into());
    }
    let verb: &str = trigger.split_once(':').map_or(trigger.as_str(), |(v, _)| v);
    let (jump_cmd, flee_cmd): (String, String) = (format!("{verb}:{LONG_JUMP}"), format!("{verb}:{BOMB_FLEE}"));
    let (path, _): (String, String) = ensure_bsa_slot_ainb(es, rf, n, st, "ActionSlotMainAin", at, CARD.id)?;
    let original: Ainb = original_graph(es, rf, st, &path)?;
    let step: usize = original.cmd_root(&trigger).ok_or_else(|| refuse(format!("no {trigger} action")))?;
    let calls: Vec<usize> = module_calls(&original, step);
    let &[call] = calls.as_slice() else {
        return Err(refuse(format!("{trigger} must call one hop module")).into());
    };
    let hop: &str = original.el_name(call);
    if ["CurvePlayFrame", "JumpBaseHeight"].iter().any(|k| original.prop_f32(call, k).is_none()) {
        return Err(refuse(format!("{trigger} calls {hop}, which is not a hop that can be tuned")).into());
    }
    if st.ainbs.get(&path).is_some_and(|(_, a)| [&jump_cmd, &flee_cmd].iter().any(|c| a.cmd_root(c).is_some())) {
        return Err(refuse(format!("{jump_cmd} or {flee_cmd} already exists in ActionRoot")).into());
    }
    let seed: String = format!("{} tactics {trigger}", n.enemy);
    let donor: Vec<Entry> = sarc::parse(&rf.read_zs(&donor_pack())?)?;
    let source: &Entry = find_entry(&donor, &format!("{AI_DIR}{SIGHT_MODULE}.ainb"))?;
    st.add_peer(source.name.clone(), source.data.len());
    let sight: String = copy_module(&donor, rf, n, st, SIGHT_MODULE, BOMB_FLEE, |m| patch_sight(m, &format!("{seed} sight"), bomb_range))?
        .ok_or_else(|| refuse(format!("{SIGHT_MODULE} of {SIGHT_DONOR} cannot be copied")))?;
    let flee_module: String = copy_module(es, rf, n, st, hop, BOMB_FLEE, |m| patch_flee(m, &format!("{seed} flee sight"), flee_move, &sight))?
        .ok_or_else(|| refuse(format!("{hop} cannot hop in a given direction")))?;
    let jump_module: String = copy_module(es, rf, n, st, hop, LONG_JUMP, |m| Ok(set_hop_distance(m, jump_move)?.is_some()))?
        .ok_or_else(|| refuse(format!("{hop} has no single MoveDistance")))?;

    let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&path).ok_or(E::Format("Missing action root graph"))?;
    let jump_tune: [(&str, f32); 2] = [("CurvePlayFrame", jump_frames as f32), ("JumpBaseHeight", jump_height)];
    let mut jump_steps: Vec<usize> = Vec::new();
    if !cue.is_empty() {
        jump_steps.push(lead_cue(a, &format!("{seed} jump cue"), &cue, &cue_slot, cue_frames)?);
    }
    jump_steps.push(private_module_step(a, step, &jump_tune, &format!("{seed} jump hop"), &jump_module)?);
    jump_steps.push(pose(a, &format!("{seed} jump opening"), jump_rest, "Wait")?);
    let jump: usize = hook::sequence(a, &format!("{seed} jump"), &jump_steps)?;
    add_command(a, &jump_cmd, jump, &format!("{seed} jump cmd"))?;

    let flee_tune: [(&str, f32); 2] = [("CurvePlayFrame", FLEE_FRAMES), ("JumpBaseHeight", FLEE_HEIGHT)];
    let flee_hop: usize = private_module_step(a, step, &flee_tune, &format!("{seed} flee hop"), &flee_module)?;
    let flee_rest: usize = pose(a, &format!("{seed} flee rest"), FLEE_REST, "Wait")?;
    let flee: usize = hook::sequence(a, &format!("{seed} flee"), &[flee_hop, flee_rest])?;
    add_command(a, &flee_cmd, flee, &format!("{seed} flee cmd"))?;

    let pool: usize = a.cmd_root(&trigger).ok_or(E::Format("Missing command root"))?;
    let far: usize = far_from_target(a, &format!("{seed} range"), jump_from)?;
    let by_range: usize = sticky_switch(a, &format!("{seed} range gate"), far, jump, pool)?;
    let bomb: usize = call_sight(a, &format!("{seed} bomb"), &sight)?;
    let roll: usize = a.add_node(&build_draw(&format!("{seed} flee roll"), flee_chance))?;
    let scared: usize = both(a, &format!("{seed} scared"), (bomb, SEEN), (roll, "Bool"))?;
    let by_bomb: usize = sticky_switch(a, &format!("{seed} bomb gate"), scared, flee, by_range)?;
    set_command(a, &trigger, by_bomb)?;
    Ok(())
}
