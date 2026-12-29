use super::chains::{get_bool, read_s32_or};
use super::feints::{draw_ratio, verb_id as known_verb, SPLIT_TIMING, SUCCESS};
use super::miniboss::{counter, get_f32, sequence, set_bool, ADD_VEC, BB_KEY, BOOL_ARR, BOOL_SELECTOR, CALC_CIRCLE, FRONT_DOT, INVOKE_ACTION, LESS_EQUAL, MOVE_RADIUS_KEY, RESULT_NONE, RUN, SET_ACTION, SET_FORWARD, SUB_VEC};
use super::steer::{f32_le, live_target, query, s32_le, toward, unit_vector, VEC3};
use super::*;
use crate::ainb::graft::{add_command, valid_command_name, SIMULTANEOUS};
use crate::difficulty::hook::flag;
use crate::fight::apply::FIGHT;

const REALIGN: &str = "Realign";
const POSITION: &str = "QueryActorGetPosition";
const HOME: &str = "QueryActorGetHomePosition";
const FORWARD: &str = "QueryActorGetForwardDir";
const CROSS: &str = "QueryMathCrossVector";
const ELEMENTS: &str = "QueryMathVector3fGetElements";
const TURN_TO: &str = "QueryPhysicsCctCalcDirRotateToTarget";
const BRAKE: &str = "ExecutePhysicsCctReduceVelocityByPlug";
const HOLD_SWEEP: &str = "ExecuteSweepOutHoldNoHitAndLeaveSweepOut";
const BODY_SWEEP: &str = "BlockBody";
const S32: usize = 0;
const F32: usize = 2;
const Y_OUT: i16 = 1;
const ANY_ENDS: i32 = 0;
const ALL_END: i32 = 1;
const ACTOR_BOARD: i32 = 1;
const DEFAULT_MIN: i32 = 150;
const DEFAULT_RANDOM: i32 = 120;
const DEFAULT_REALIGN: i32 = 0;
const DEFAULT_MOVE: &str = "Walk";
const MAX_WAIT: i32 = 1800;
const MAX_REALIGN: i32 = 120;
const MAX_RANGE: f32 = 100.0;
const MAX_WEIGHT: f32 = 1000.0;

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "timed_action",
    name: "Timed action",
    summary: "Break up a move that never ends: after a random time, run one of several actions picked by weight and distance to the target, then go back to the move.",
    params: &[
        ParamDef { key: "move", title: "Endless move", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(DEFAULT_MOVE), tried: Tried::No, choices: &[], note: "Action the LandBattle graph runs in a loop (for example Walk). Its time restarts whenever the enemy leaves it." },
        ParamDef { key: "min_frames", title: "Shortest wait", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(DEFAULT_MIN), tried: Tried::No, choices: &[], note: "1 to 1800 frames of the move before an action can start." },
        ParamDef { key: "random_frames", title: "Random extra wait", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(DEFAULT_RANDOM), tried: Tried::No, choices: &[], note: "0 to 1800. Longest random time added to the shortest wait." },
        ParamDef { key: "realign_frames", title: "Turn back time", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(DEFAULT_REALIGN), tried: Tried::No, choices: &[], note: "0 to 120. Longest time to turn smoothly back to the circle after an action. Only for enemies that walk in a circle (Big Octo). 0 skips the turn." },
        ParamDef { key: "actions", title: "Actions", unit: Unit::Text, ty: Type::StrList, default: ParamDefault::StrList(&[]), tried: Tried::No, choices: &[], note: "List of <command>|<nearest m>|<farthest m>|<weight>[|<max angle deg>], for example Walk:Spit|4.5|12|75|50. With nobody in range of any action, the move goes on until somebody is." },
    ],
    heap_extra: 0x10000,
};

struct Pick {
    command: String,
    near: f32,
    far: f32,
    weight: f32,
    max_angle: Option<f32>,
}

struct Timed {
    mover: String,
    wait: i32,
    random: i32,
    realign: i32,
    picks: Vec<Pick>,
}

fn verb_number(command: &str) -> Option<i32> {
    match split(command).0 {
        "SpinAttack" => Some(117),
        "TurnAround" => Some(21),
        other => known_verb(other),
    }
}

fn split(command: &str) -> (&str, &str) {
    command.split_once(':').unwrap_or((command, ""))
}

fn parse_pick(s: &str) -> Option<Pick> {
    let parts: Vec<&str> = s.split('|').collect();
    let (command, near, far, weight, angle): (&str, &str, &str, &str, Option<&str>) = match parts.as_slice() {
        &[command, near, far, weight] => (command, near, far, weight, None),
        &[command, near, far, weight, angle] => (command, near, far, weight, Some(angle)),
        _ => return None,
    };
    let near: f32 = near.parse().ok()?;
    let far: f32 = far.parse().ok()?;
    let weight: f32 = weight.parse().ok()?;
    let max_angle: Option<f32> = match angle {
        Some(raw) => {
            let deg: f32 = raw.parse().ok()?;
            Some((deg > 0.0 && deg < 180.0).then_some(deg)?)
        }
        None => None,
    };
    let fits: bool = near >= 0.0 && far > near && far <= MAX_RANGE && weight > 0.0 && weight <= MAX_WEIGHT;
    (fits && valid_command_name(command)).then(|| Pick { command: command.to_string(), near, far, weight, max_angle })
}

fn read(values: &[(String, J)]) -> Result<Timed, Refusal> {
    let refuse = |why: String| Refusal::new(Kind::BadValue, why).at_card(CARD.id);
    let mover: String = raw_val(values, "move").and_then(J::as_str).unwrap_or(DEFAULT_MOVE).to_string();
    let wait: i32 = read_s32_or(values, "min_frames", DEFAULT_MIN);
    let random: i32 = read_s32_or(values, "random_frames", DEFAULT_RANDOM);
    let realign: i32 = read_s32_or(values, "realign_frames", DEFAULT_REALIGN);
    if !(1..=MAX_WAIT).contains(&wait) || !(0..=MAX_WAIT).contains(&random) || !(0..=MAX_REALIGN).contains(&realign) {
        return Err(refuse("Use 1 to 1800 for min_frames, 0 to 1800 for random_frames and 0 to 120 for realign_frames".into()));
    }
    let mut picks: Vec<Pick> = Vec::new();
    for s in raw_val(values, "actions").and_then(J::as_arr).into_iter().flatten().filter_map(J::as_str) {
        picks.push(parse_pick(s).ok_or_else(|| refuse(format!("Invalid action {s:?}: use <command>|<nearest m>|<farthest m>|<weight>[|<max angle deg>]")))?);
    }
    if picks.is_empty() {
        return Err(refuse("Name at least one action".into()));
    }
    for command in picks.iter().map(|p| p.command.as_str()).chain([mover.as_str()]) {
        if verb_number(command).is_none() {
            return Err(refuse(format!("The action number of {command} is not known")));
        }
    }
    if picks.iter().any(|p| p.command == mover) {
        return Err(refuse(format!("{mover} cannot interrupt itself")));
    }
    Ok(Timed { mover, wait, random, realign, picks })
}

pub(super) fn check_values(values: &[(String, J)]) -> Result<(), Refusal> {
    read(values).map(|_| ())
}

fn parallel(a: &mut Ainb, seed: &str, ends: i32, kids: &[usize]) -> Res<usize> {
    let mut spec: Spec = Spec::composite(SIMULTANEOUS, seed).prop(0, "EndPolicy", s32_le(ends)).prop(0, "ResultPolicy", s32_le(0));
    for &kid in kids {
        spec = spec.kid(kid, "");
    }
    a.add_node(&spec)
}

fn at_most(seed: &str, on_enter: bool) -> Spec<'_> {
    Spec::node(LESS_EQUAL, seed).prop(1, "NoChangeWhenChildIsBusy", flag(false)).prop(1, "SelectChildOnEnterOnly", flag(on_enter))
}

fn turn_to_circle(a: &mut Ainb, seed: &str, reverse: bool, here: usize, home: usize, radius: usize) -> Res<usize> {
    let circle: usize = a.add_node(
        &Spec::query(CALC_CIRCLE, &format!("{seed} circle"))
            .constant(BOOL, "IsReverseMoveDir", flag(reverse))
            .linked(F32, "Radius", radius, 0)
            .linked(VEC3, "CenterPos", home, 0)
            .out(VEC3, "Dir"),
    )?;
    let goal: usize = a.add_node(&Spec::query(ADD_VEC, &format!("{seed} goal")).linked(VEC3, "InputA", here, 0).linked(VEC3, "InputB", circle, 0).out(VEC3, "Result"))?;
    let turn: usize = a.add_node(
        &Spec::query(TURN_TO, &format!("{seed} turn"))
            .idle(F32, "MinRotateRate", f32_le(0.1))
            .idle(F32, "ReachingThreshold", f32_le(0.0875))
            .idle(F32, "RotateAngularSpeed", f32_le(2.5))
            .idle(F32, "RotateBaseLerpRate", f32_le(0.08))
            .idle(VEC3, "ForceTurnDir", vec![0; 12])
            .linked(VEC3, "TargetPos", goal, 0)
            .out(BOOL, "ReachedToTarget")
            .out(VEC3, "RotateDirToTarget"),
    )?;
    let face: usize = a.add_node(&Spec::node(SET_FORWARD, &format!("{seed} face")).prop(1, "IsDirZeroWhenLeave", flag(false)).linked(VEC3, "Vector", turn, 0))?;
    let done: usize = a.add_node(&Spec::node(SUCCESS, &format!("{seed} done")))?;
    let busy: usize = a.add_node(&Spec::node(RESULT_NONE, &format!("{seed} turning")))?;
    let reached: usize = a.add_node(&hook::switch(&format!("{seed} reached"), turn, done, busy))?;
    parallel(a, seed, ANY_ENDS, &[face, reached])
}

fn build_realign(a: &mut Ainb, seed: &str, frames: i32) -> Res<usize> {
    let here: usize = a.add_node(&Spec::query(POSITION, &format!("{seed} position")).out(VEC3, "Position"))?;
    let home: usize = a.add_node(&Spec::query(HOME, &format!("{seed} home")).out(VEC3, "HomePosition"))?;
    let ahead: usize = a.add_node(&Spec::query(FORWARD, &format!("{seed} ahead")).out(VEC3, "Forward"))?;
    let offset: usize = a.add_node(&Spec::query(SUB_VEC, &format!("{seed} offset")).linked(VEC3, "InputA", here, 0).linked(VEC3, "InputB", home, 0).out(VEC3, "Result"))?;
    let outward: usize = unit_vector(a, &format!("{seed} outward"), offset, "Result")?;
    let heading: usize = unit_vector(a, &format!("{seed} heading"), ahead, "Forward")?;
    let outward_out: i16 = a.read_out(outward, VEC3, "Vector3f")?;
    let heading_out: i16 = a.read_out(heading, VEC3, "Vector3f")?;
    let cross: usize = a.add_node(
        &Spec::query(CROSS, &format!("{seed} cross")).linked(VEC3, "FromVector", heading, heading_out).linked(VEC3, "ToVector", outward, outward_out).out(VEC3, "Vector"),
    )?;
    let side: usize = a.add_node(&Spec::query(ELEMENTS, &format!("{seed} side")).linked(VEC3, "Vector", cross, 0).spare(F32, "f32_X").out(F32, "f32_Y").spare(F32, "f32_Z"))?;
    let radius: usize = get_f32(a, &format!("{seed} radius"), MOVE_RADIUS_KEY)?;
    let back: usize = turn_to_circle(a, &format!("{seed} reverse"), true, here, home, radius)?;
    let on: usize = turn_to_circle(a, &format!("{seed} onward"), false, here, home, radius)?;
    let turn: usize = a.add_node(&at_most(&format!("{seed} way"), true).constant(F32, "F32", f32_le(0.0)).linked(F32, "F32Base", side, Y_OUT).kid(back, "if_true").kid(on, "if_false"))?;
    let limit: usize = counter(a, &format!("{seed} limit"), frames as f32, 0.0)?;
    let brake: usize = a.add_node(&Spec::node(BRAKE, &format!("{seed} brake")).constant(F32, "AngularVelocityReduceRatio", f32_le(0.0)).idle(F32, "LinearVelocityReduceRatio", f32_le(0.7)))?;
    let body: Vec<u8> = a.pool.add(BODY_SWEEP).to_le_bytes().to_vec();
    let hold: usize = a.add_node(&Spec::node(HOLD_SWEEP, &format!("{seed} sweep")).constant(STR_KIND, "SweepOutKeyName", body))?;
    parallel(a, seed, ANY_ENDS, &[limit, turn, brake, hold])
}

fn move_gate(a: &Ainb, mover: &str) -> Option<(usize, usize)> {
    let (_, variation): (&str, &str) = split(mover);
    let verb: Option<i32> = verb_number(mover);
    let mut hits: Vec<(usize, usize)> = Vec::new();
    for el in [INVOKE_ACTION, SET_ACTION].into_iter().flat_map(|name| a.find_els(name)) {
        if a.in_s32(el, "ActionVerb") != verb || a.in_str(el, "ActionVerbVariation") != Some(variation) {
            continue;
        }
        let mut cur: usize = el;
        while let &[(parent, plug)] = a.parents_of(cur).as_slice() {
            if a.el_type(parent) == BOOL_SELECTOR && a.pool.get(a.params[parent].plugs[plug].b) == Some("False") {
                hits.push((parent, plug));
            }
            if a.el_type(parent) != SIMULTANEOUS {
                break;
            }
            cur = parent;
        }
    }
    let &[hit] = hits.as_slice() else {
        return None;
    };
    Some(hit)
}

fn weighted(a: &mut Ainb, seed: &str, rows: &[(usize, f32)], none: usize) -> Res<usize> {
    let Some((&(last, share), others)) = rows.split_last() else {
        return Ok(none);
    };
    let mut pick: usize = last;
    let mut total: f32 = share;
    for (i, &(el, weight)) in others.iter().enumerate().rev() {
        total += weight;
        let roll: usize = a.add_node(&draw_ratio(&format!("{seed} roll {i}"), weight / total))?;
        pick = a.add_node(&hook::switch(&format!("{seed} pick {i}"), roll, el, pick))?;
    }
    Ok(pick)
}

fn build_watch(a: &mut Ainb, seed: &str, t: &Timed, keys: &[(&str, String)]) -> Res<usize> {
    let target: usize = live_target(a, &format!("{seed} target"))?;
    let here: usize = a.add_node(&Spec::query(POSITION, &format!("{seed} position")).out(VEC3, "Position"))?;
    let range: usize = toward(a, &format!("{seed} range"), true, (here, "Position"), (target, "LastUpdatedPos"))?;
    let range_out: i16 = a.read_out(range, F32, "TargetDistance")?;
    let front: Option<(usize, i16)> = if t.picks.iter().any(|p| p.max_angle.is_some()) {
        let target_out: i16 = a.read_out(target, VEC3, "LastUpdatedPos")?;
        let dot: usize = a.add_node(
            &query(FRONT_DOT, &format!("{seed} front"))
                .prop(1, "CalcOnXZPlane", flag(true))
                .prop(1, "OutputOnlyOnEnter", flag(false))
                .linked(VEC3, "TargetPos", target, target_out)
                .spare(F32, "DistanceToTarget")
                .out(F32, "Dot"),
        )?;
        let dot_out: i16 = a.read_out(dot, F32, "Dot")?;
        Some((dot, dot_out))
    } else {
        None
    };
    let mut starts: Vec<usize> = Vec::with_capacity(keys.len());
    for (command, key) in keys {
        starts.push(set_bool(a, &format!("{seed} start {command}"), ACTOR_BOARD, key, true)?);
    }
    let none: usize = a.add_node(&Spec::node(RESULT_NONE, &format!("{seed} out of range")))?;
    let mut edges: Vec<f32> = t.picks.iter().flat_map(|p| [p.near, p.far]).filter(|&d| d > 0.0).collect();
    edges.sort_by(f32::total_cmp);
    edges.dedup();
    let mut pick: usize = none;
    for (i, &far) in edges.iter().enumerate().rev() {
        let near: f32 = if i == 0 { 0.0 } else { edges[i - 1] };
        let mut rows: Vec<(usize, f32)> = Vec::new();
        for (j, p) in t.picks.iter().enumerate() {
            if p.near <= near && p.far >= far {
                let Some(pos) = keys.iter().position(|(c, _)| *c == p.command) else {
                    continue;
                };
                let mut el: usize = starts[pos];
                if let (Some(deg), Some((dot, dot_out))) = (p.max_angle, front) {
                    el = a.add_node(
                        &at_most(&format!("{seed} cone {i} {j}"), false)
                            .constant(F32, "F32", f32_le(deg.to_radians().cos()))
                            .linked(F32, "F32Base", dot, dot_out)
                            .kid(el, "if_true")
                            .kid(none, "if_false"),
                    )?;
                }
                rows.push((el, p.weight));
            }
        }
        let inside: usize = weighted(a, &format!("{seed} band {i}"), &rows, none)?;
        pick = a.add_node(&at_most(&format!("{seed} within {i}"), false).linked(F32, "F32", range, range_out).constant(F32, "F32Base", f32_le(far)).kid(inside, "if_true").kid(pick, "if_false"))?;
    }
    let wait: usize = counter(a, &format!("{seed} wait"), t.wait as f32, t.random as f32)?;
    sequence(a, &format!("{seed} watch"), false, true, &[wait, pick])
}

fn start_action(a: &mut Ainb, seed: &str, command: &str) -> Res<usize> {
    let verb: i32 = verb_number(command).ok_or(E::Format("timed_action: unknown action number"))?;
    let variation: Vec<u8> = a.pool.add(split(command).1).to_le_bytes().to_vec();
    a.add_node(
        &Spec::node(SET_ACTION, seed)
            .prop(0, "ActionSlot", s32_le(0))
            .prop(0, "ResultPolicy", s32_le(0))
            .constant(S32, "ActionVerb", s32_le(verb))
            .constant(STR_KIND, "ActionVerbVariation", variation),
    )
}

fn run_action(a: &mut Ainb, seed: &str, command: &str, realign: Option<&str>, key: &str) -> Res<usize> {
    let mut steps: Vec<usize> = vec![start_action(a, &format!("{seed} act"), command)?];
    if let Some(back) = realign {
        steps.push(start_action(a, &format!("{seed} realign"), back)?);
    }
    steps.push(set_bool(a, &format!("{seed} done"), ACTOR_BOARD, key, false)?);
    let run: usize = sequence(a, &format!("{seed} steps"), false, true, &steps)?;
    let left: usize = set_bool(a, &format!("{seed} left"), ACTOR_BOARD, key, false)?;
    a.add_node(
        &Spec::composite(SPLIT_TIMING, &format!("{seed} state"))
            .prop(0, "ChildStateSyncPolicy", s32_le(0))
            .kid(run, "Enter")
            .kid(run, "Update")
            .kid(left, "Leave"),
    )
}

fn walks_a_circle(es: &[Entry], n: &Names) -> bool {
    resolve_graph(es, n, &Graph::Action(RUN.to_string()))
        .ok()
        .and_then(|path| Ainb::parse(&find_entry(es, &path).ok()?.data).ok())
        .is_some_and(|a| !a.find_els(CALC_CIRCLE).is_empty())
}

pub(super) fn apply(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let refuse = |why: String| Refusal::new(Kind::BadValue, format!("{}: {why}", n.enemy)).at_change(at).at_card(CARD.id);
    let t: Timed = read(values).map_err(|e| e.at_change(at))?;
    let seed: String = format!("{} timed {}", n.enemy, t.mover);
    let mut keys: Vec<(&str, String)> = Vec::new();
    for p in &t.picks {
        if !keys.iter().any(|(c, _)| *c == p.command) {
            keys.push((p.command.as_str(), format!("{}_Timed_{}", n.enemy, p.command.replace(':', "_"))));
        }
    }

    let (path, _): (String, String) = ensure_bsa_slot_ainb(es, rf, n, st, "ActionSlotMainAin", at, CARD.id)?;
    let (_, acts): &mut (String, Ainb) = st.ainbs.get_mut(&path).ok_or(E::Format("timed_action: action root missing"))?;
    for (command, _) in &keys {
        if acts.cmd_root(command).is_none() {
            return Err(refuse(format!("no {command} action")).into());
        }
    }
    let realign: Option<String> = if t.realign > 0 {
        if !walks_a_circle(es, n) {
            return Err(refuse("realign_frames needs an enemy that walks in a circle".into()).into());
        }
        let command: String = format!("{}:{REALIGN}", split(&t.mover).0);
        if acts.cmd_root(&command).is_some() {
            return Err(refuse(format!("{command} already exists in ActionRoot")).into());
        }
        let el: usize = build_realign(acts, &format!("{seed} realign"), t.realign)?;
        add_command(acts, &command, el, &format!("{seed} realign cmd"))?;
        Some(command)
    } else {
        None
    };

    let table: String = st.resolve_and_wire_data(es, n, BB_TABLE, at)?;
    let (_, by): &mut (String, By) = st.bymls.get_mut(&table).ok_or(E::Format("timed_action: blackboard table missing"))?;
    let bools: &mut Vec<Nd> = by.root.get_mut(BOOL_ARR).and_then(Nd::as_arr_mut).ok_or(E::Format("timed_action: blackboard lacks bool array"))?;
    for (command, key) in &keys {
        if bools.iter().any(|r| r.get(BB_KEY).and_then(Nd::as_str) == Some(key.as_str())) {
            return Err(refuse(format!("{command} already has a timer")).into());
        }
        bools.push(bb_bool_row(key, false));
    }

    let fight_old: String = resolve_graph(es, n, &Graph::Fight(FIGHT.to_string()))?;
    let fight_new: String = st.ensure_ainb(es, n, &fight_old)?;
    st.repoint_ainb(es, n, &fight_old, &fight_new, &mut BS::new())?;
    let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&fight_old).ok_or(E::Format("timed_action: fight graph missing"))?;
    let (gate, plug): (usize, usize) = move_gate(a, &t.mover).ok_or_else(|| refuse(format!("LandBattle has no single {} loop to interrupt", t.mover)))?;
    let above: Vec<(usize, usize)> = a.parents_of(gate);
    if above.is_empty() {
        return Err(refuse(format!("nothing leads to the {} loop", t.mover)).into());
    }
    let looped: usize = a.params[gate].plugs[plug].a as usize;
    let watch: usize = build_watch(a, &seed, &t, &keys)?;
    let beside: usize = parallel(a, &format!("{seed} beside"), ALL_END, &[looped, watch])?;
    a.params[gate].plugs[plug].a = beside as u32;
    let mut top: usize = gate;
    for (command, key) in &keys {
        let step: String = format!("{seed} {command}");
        let state: usize = run_action(a, &step, command, realign.as_deref(), key)?;
        let on: usize = get_bool(a, &format!("{step} on"), key)?;
        top = a.add_node(&hook::switch(&format!("{step} gate"), on, state, top))?;
    }
    for (parent, slot) in above {
        a.params[parent].plugs[slot].a = top as u32;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::Input;
    use crate::fight::apply::{apply as apply_recipe, Applied};
    use crate::fight::recipe::{parse, Change, Layers, Recipe, FORMAT_V2};

    const BOSS: &str = include_str!("../../../../../../data/behaviors/Enemy_MiddleBoss_BigOcto.json");
    const COPY: &str = include_str!("../../../../../../data/behaviors/Enemy_C_BigOcto.json");
    const GET_BOOL: &str = "QueryBlackboardGetBoolNoError";

    fn romfs() -> Option<Romfs> {
        let dir: std::path::PathBuf = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from)?;
        if dir.is_dir() { Romfs::open(&dir).ok() } else { None }
    }

    fn enhanced_graph(rf: &mut Romfs, raw: &str, ending: &str) -> Ainb {
        let r: Recipe = Layers::enhanced(true).resolve(&parse(raw).unwrap()).unwrap();
        let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(&r.base)).unwrap()).unwrap();
        let ap: Applied = apply_recipe(&es, &r, rf).unwrap();
        assert!(ap.notes.is_empty(), "{:?}", ap.notes);
        let hits: Vec<&String> = ap.own.iter().filter(|p| p.ends_with(".ainb") && p.contains(ending)).collect();
        let &[path] = hits.as_slice() else { panic!("{ending}: {hits:?}") };
        let a: Ainb = Ainb::parse(&find_entry(&ap.entries, path).unwrap().data).unwrap();
        assert!(audit(&a).is_empty(), "{:?}", audit(&a));
        a
    }

    fn kid(a: &Ainb, el: usize, label: &str) -> usize {
        a.params[el].group(2).iter().find(|p| a.pool.get(p.b) == Some(label)).unwrap().a as usize
    }

    fn kids(a: &Ainb, el: usize) -> Vec<usize> {
        a.params[el].group(2).iter().map(|p| p.a as usize).collect()
    }

    fn fixed(a: &Ainb, el: usize, name: &str) -> f32 {
        let x: Input = a.input(F32, a.find_in(el, F32, name).unwrap()).unwrap();
        assert_eq!(x.src, -1, "{name}");
        f32::from_le_bytes([x.val[0], x.val[1], x.val[2], x.val[3]])
    }

    fn reader(a: &Ainb, q: usize) -> usize {
        (0..a.els.len()).find(|&i| a.el_type(i) == BOOL_SELECTOR && a.input(BOOL, a.find_in(i, BOOL, "Input").unwrap()).unwrap().src == q as i16).unwrap()
    }

    fn verb(a: &Ainb, el: usize) -> (i32, &str) {
        (a.in_s32(el, "ActionVerb").unwrap(), a.in_str(el, "ActionVerbVariation").unwrap())
    }

    #[test]
    fn feat_timed_action_gates_sit_between_the_dive_and_the_walk() {
        let Some(mut rf) = romfs() else { return };
        for raw in [BOSS, COPY] {
            let a: Ainb = enhanced_graph(&mut rf, raw, "LandBattle");
            let mut acts: Vec<(i32, String)> = Vec::new();
            let gates: Vec<usize> = a.find_els(GET_BOOL).into_iter().filter(|&q| a.prop_str(q, "BlackboardKey").is_some_and(|k| k.contains("_Timed_"))).map(|q| reader(&a, q)).collect();
            assert_eq!(gates.len(), 3);
            for &gate in &gates {
                assert_eq!(a.prop_bool(gate, "IsNoSelectWhenChildBusy"), Some(false));
                let state: usize = kid(&a, gate, "True");
                assert_eq!(a.el_type(state), SPLIT_TIMING);
                let run: usize = kid(&a, state, "Update");
                assert_eq!(kid(&a, state, "Enter"), run);
                let steps: Vec<usize> = kids(&a, run);
                assert_eq!(steps.len(), 3);
                acts.push((verb(&a, steps[0]).0, verb(&a, steps[0]).1.to_string()));
                assert_eq!(verb(&a, steps[1]), (1, REALIGN));
                for clear in [steps[2], kid(&a, state, "Leave")] {
                    assert_eq!(a.input(BOOL, a.find_in(clear, BOOL, "Bool").unwrap()).unwrap().val, flag(false));
                    assert_eq!(a.prop_s32(clear, "BlackboardType"), Some(ACTOR_BOARD));
                }
            }
            acts.sort();
            assert_eq!(acts, vec![(1, "Spit".to_string()), (21, "Juke".to_string()), (117, "Sweep".to_string())]);

            let top: usize = *gates.iter().find(|&&g| a.parents_of(g).iter().all(|(p, _)| !gates.contains(p))).unwrap();
            let &[(dive, _)] = a.parents_of(top).as_slice() else { panic!("the first gate needs one parent") };
            assert_eq!(kid(&a, dive, "False"), top);
            assert_eq!(verb(&a, kid(&a, dive, "True")), (23, ""));

            let mut turn: usize = top;
            while gates.contains(&turn) {
                turn = kid(&a, turn, "False");
            }
            assert_eq!(a.el_type(turn), BOOL_SELECTOR);
            let beside: usize = kid(&a, turn, "False");
            assert_eq!((a.el_type(beside), a.prop_s32(beside, "EndPolicy")), (SIMULTANEOUS, Some(ALL_END)));
            let &[walk, watch] = kids(&a, beside).as_slice() else { panic!("the walk runs beside one timer") };
            let walk: usize = if a.el_type(walk) == SIMULTANEOUS { kids(&a, walk)[0] } else { walk };
            assert_eq!((a.el_name(walk), verb(&a, walk)), (INVOKE_ACTION, (1, "")));
            let wait: usize = kids(&a, watch)[0];
            assert_eq!((a.prop_f32(wait, "BaseFrameTime"), a.prop_f32(wait, "RandomTimeMax")), (Some(150.0), Some(120.0)));
        }
    }

    #[test]
    fn feat_timed_action_picks_by_distance_and_weight() {
        let Some(mut rf) = romfs() else { return };
        for raw in [BOSS, COPY] {
            let a: Ainb = enhanced_graph(&mut rf, raw, "LandBattle");
            let waits: Vec<usize> = a.find_els("ExecuteGenericCounter").into_iter().filter(|&i| a.prop_f32(i, "RandomTimeMax") == Some(120.0)).collect();
            let &[wait] = waits.as_slice() else { panic!("{waits:?}") };
            let (watch, _): (usize, usize) = a.parent_of(wait).unwrap();
            let near: usize = kids(&a, watch)[1];
            let mid: usize = kid(&a, near, "if_false");
            let far: usize = kid(&a, mid, "if_false");
            assert_eq!((fixed(&a, near, "F32Base"), fixed(&a, mid, "F32Base"), fixed(&a, far, "F32Base")), (4.5, 12.0, 16.0));
            assert_eq!(a.el_name(kid(&a, far, "if_false")), RESULT_NONE);
            assert!(a.prop_str(kid(&a, far, "if_true"), "BlackboardKey").unwrap().ends_with("Juke"));
            let near_pick: usize = kid(&a, near, "if_true");
            let near_roll: usize = a.input(BOOL, a.find_in(near_pick, BOOL, "Input").unwrap()).unwrap().src as usize;
            assert!((fixed(&a, near_roll, "TrueProbability") - 0.4).abs() < 1e-5);
            assert!((fixed(&a, near_roll, "FalseProbability") - 0.6).abs() < 1e-5);
            assert_eq!(a.prop_bool(near_roll, "OutputOnlyOnEnter"), Some(true));
            assert!(a.prop_str(kid(&a, near_pick, "True"), "BlackboardKey").unwrap().ends_with("Sweep"));
            assert!(a.prop_str(kid(&a, near_pick, "False"), "BlackboardKey").unwrap().ends_with("Juke"));
            let mid_pick: usize = kid(&a, mid, "if_true");
            let mid_roll: usize = a.input(BOOL, a.find_in(mid_pick, BOOL, "Input").unwrap()).unwrap().src as usize;
            assert!((fixed(&a, mid_roll, "TrueProbability") - 0.75).abs() < 1e-5);
            assert!((fixed(&a, mid_roll, "FalseProbability") - 0.25).abs() < 1e-5);
            let cone: usize = kid(&a, mid_pick, "True");
            assert_eq!(a.el_name(cone), LESS_EQUAL);
            assert!((fixed(&a, cone, "F32") - 50.0_f32.to_radians().cos()).abs() < 1e-5);
            let dot: usize = a.input(F32, a.find_in(cone, F32, "F32Base").unwrap()).unwrap().src as usize;
            assert_eq!(a.el_name(dot), FRONT_DOT);
            assert!(a.prop_str(kid(&a, cone, "if_true"), "BlackboardKey").unwrap().ends_with("Spit"));
            assert_eq!(a.el_name(kid(&a, cone, "if_false")), RESULT_NONE);
            assert!(a.prop_str(kid(&a, mid_pick, "False"), "BlackboardKey").unwrap().ends_with("Juke"));
            for i in 0..a.els.len() {
                let (mut listed, mut read): (Vec<u16>, Vec<u16>) = (a.queries_listed(i), a.queries_read(i));
                listed.sort_unstable();
                read.sort_unstable();
                assert_eq!(listed, read, "element {i}");
            }
        }
    }

    #[test]
    fn feat_big_octo_turns_smoothly_back_to_his_circle() {
        let Some(mut rf) = romfs() else { return };
        for raw in [BOSS, COPY] {
            let a: Ainb = enhanced_graph(&mut rf, raw, ".action.root.ainb");
            let top: usize = a.cmd_root("Walk:Realign").unwrap();
            assert_eq!((a.el_type(top), a.prop_s32(top, "EndPolicy")), (SIMULTANEOUS, Some(ANY_ENDS)));
            let &[limit, way, _, _] = kids(&a, top).as_slice() else { panic!("{:?}", kids(&a, top)) };
            assert_eq!(a.prop_f32(limit, "BaseFrameTime"), Some(24.0));
            assert_eq!(a.prop_bool(way, "SelectChildOnEnterOnly"), Some(true));
            for (label, reverse) in [("if_true", true), ("if_false", false)] {
                let face: usize = kids(&a, kid(&a, way, label))[0];
                assert_eq!(a.el_name(face), SET_FORWARD);
                let turn: usize = a.input(VEC3, a.find_in(face, VEC3, "Vector").unwrap()).unwrap().src as usize;
                assert_eq!(a.el_name(turn), TURN_TO);
                assert_eq!((fixed(&a, turn, "RotateAngularSpeed"), fixed(&a, turn, "RotateBaseLerpRate")), (2.5, 0.08));
                let goal: usize = a.input(VEC3, a.find_in(turn, VEC3, "TargetPos").unwrap()).unwrap().src as usize;
                let circle: usize = a.input(VEC3, a.find_in(goal, VEC3, "InputB").unwrap()).unwrap().src as usize;
                assert_eq!(a.el_name(circle), CALC_CIRCLE);
                assert_eq!(a.input(BOOL, a.find_in(circle, BOOL, "IsReverseMoveDir").unwrap()).unwrap().val, flag(reverse));
            }
        }
    }

    fn values(rows: &[&str], extra: &[(&str, J)]) -> Vec<(String, J)> {
        let list: J = J::Arr(rows.iter().map(|s| J::from(*s)).collect());
        std::iter::once(("actions".to_string(), list)).chain(extra.iter().map(|(k, v)| ((*k).to_string(), v.clone()))).collect()
    }

    #[test]
    fn feat_timed_action_refuses_bad_values() {
        assert!(check_card(CARD.id, &values(&["SpinAttack:Sweep|0|4.5|40"], &[])).is_ok());
        assert!(check_card(CARD.id, &values(&["Walk:Spit|4.5|12|75|50"], &[])).is_ok());
        for bad in [
            "SpinAttack:Sweep",
            "SpinAttack:Sweep|0|4.5",
            "SpinAttack:Sweep|0|4.5|40|0",
            "SpinAttack:Sweep|0|4.5|40|180",
            "SpinAttack:Sweep|0|4.5|40|-5",
            "SpinAttack:Sweep|0|4.5|40|50|1",
            "SpinAttack:Sweep|5|4.5|40",
            "SpinAttack:Sweep|-1|4.5|40",
            "SpinAttack:Sweep|0|101|40",
            "SpinAttack:Sweep|0|4.5|0",
            "SpinAttack:Sweep|0|NaN|40",
            "SpinAttack:Sweep|0|4.5|inf",
            "|0|4.5|40",
            "NoSuchVerb|0|4.5|40",
            "Walk|0|4.5|40",
        ] {
            assert_eq!(check_card(CARD.id, &values(&[bad], &[])).unwrap_err().kind, Kind::BadValue, "{bad}");
        }
        assert_eq!(check_card(CARD.id, &[]).unwrap_err().kind, Kind::BadValue);
        for (key, v) in [("min_frames", 0), ("min_frames", 1801), ("random_frames", -1), ("realign_frames", 121)] {
            assert_eq!(check_card(CARD.id, &values(&["Jump|0|4.5|1"], &[(key, J::Int(v))])).unwrap_err().kind, Kind::BadValue, "{key} {v}");
        }
        assert!(check_card(CARD.id, &values(&["Jump|0|4.5|1"], &[("move", J::from("NoSuchVerb"))])).is_err());
    }

    #[test]
    fn feat_timed_action_refuses_what_the_enemy_cannot_do() {
        let Some(mut rf) = romfs() else { return };
        for (base, rows, realign) in [("Enemy_MiddleBoss_BigOcto", "SpinAttack:Missing|0|4.5|1", 0), ("Enemy_Moblin_Club", "BasicAttack|0|4.5|1", 24)] {
            let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(base)).unwrap()).unwrap();
            let change: Change = Change::Behavior { id: "t".to_string(), card: CARD.id.to_string(), values: values(&[rows], &[("realign_frames", J::Int(realign))]) };
            let r: Recipe = Recipe { format: FORMAT_V2, enemy: base.to_string(), base: base.to_string(), changes: vec![change], enhanced: Vec::new(), multiplayer: Vec::new(), inherit_base_layers: true, layout: None };
            assert!(matches!(apply_recipe(&es, &r, &mut rf), Err(Fail::Refused(_))), "{base}");
        }
    }
}
