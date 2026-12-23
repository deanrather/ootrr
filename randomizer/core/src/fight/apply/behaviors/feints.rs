use std::collections::BTreeMap as BM;

use super::super::resolve_ref;
use super::*;
use crate::ainb::build::Spec;
use crate::ainb::graft::{add_command, graft, valid_command_name};
use crate::difficulty::hook::{self, flag, PARALLEL};
use crate::error::Res;

const SEQUENCE: u16 = 2;
const INVOKE: &str = "ExecuteBSAInvokeActionVerbWithArgs";
const LAND_BATTLE: &str = "LandBattle";
const SET_S32: &str = "ExecuteBlackboardSetS32";
const SAME_S32: &str = "QueryMathEqualS32";
const TARGET_POS: &str = "QueryTargetGetTargetInfoPosition";
const S32_KIND: usize = 0;
const VEC3_KIND: usize = 4;
const ASC_PREFIX: &str = "Game/BSA/ActionSeqContainer/";
const ASC_SUFFIX: &str = ".bgyml";
const DRAW: &str = "QueryGenericGetRandomBool";
const COUNTER: &str = "ExecuteGenericCounter";
const RATE: &str = "ExecuteSetASRate";
const IDLE: &str = "ExecuteGenericDummyAction";
const PLAY: &str = "ExecuteASPlay";
const TRIGGER: &str = "QueryTargetIsInAttackMotionLastFrame";
const DAMAGED: &str = "QueryLifeIsExternalDamaged";
const AND: &str = "QueryLogicalConjunction";
const OR: &str = "QueryLogicalDisjunction";
const UNTIL: &str = "ExecuteGenericBoolForceResult";
const PLAYING: &str = "QueryASIsPlayingSame";
const NOT: &str = "QueryInvertBool";
const ON_FINISH: i32 = 2;
const FIRST_CHILD: i32 = 1;
const MAIN_SLOT: i32 = 0;
const HOLD_RATE: f32 = 0.0;
const SWAY_RATE: f32 = 0.5;
const MAX_SWAY_REWIND: f32 = 8.0;
const MIN_SWAY_RATE: f32 = 0.05;
const DEFAULT_CHANCE: i32 = 30;
const DEFAULT_AT: i32 = 17;
const DEFAULT_HOLD: i32 = 24;
const DEFAULT_HOLD_LONG: i32 = 0;
const DEFAULT_REACT_FRAMES: i32 = 45;
const DEFAULT_SLOW_RATE: f32 = 0.2;
const SLOW_EASE_RATE: f32 = 0.6;
const SLOW_EASE_IN: f32 = 6.0;
const SLOW_EASE_OUT: f32 = 4.0;
const MIN_SLOW_HOLD: i32 = 12;
const MAX_WIND_AT: i32 = 120;
const MAX_HOLD: i32 = 90;
const MIN_SLOW_RATE: f32 = 0.1;
const MAX_SLOW_RATE: f32 = 0.9;

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "feint",
    name: "Attack feint",
    summary: "Split an attack into a normal swing and one or two fixed-hold feint variations with optional mid-hold counter-reaction, chosen before invoking the action verb.",
    params: &[
        ParamDef { key: "command", title: "Attack command", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("BasicAttack"), tried: Tried::No, choices: &[], note: "ActionRoot command to feint (for example BasicAttack or LargeAttack)." },
        ParamDef { key: "variation", title: "Variation name", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Feint"), tried: Tried::No, choices: &[], note: "Variation suffix appended as <command>:<variation> (<= 32 printable ASCII chars)." },
        ParamDef { key: "chance", title: "Feint chance", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(DEFAULT_CHANCE), tried: Tried::No, choices: &[], note: "0 to 100 chance to pick a feint variation before invoking the action." },
        ParamDef { key: "at", title: "Wind-up frame", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(DEFAULT_AT), tried: Tried::No, choices: &[], note: "1 to 120 frames into the attack before the hold begins (leave >= 22 frames of tell before hit)." },
        ParamDef { key: "hold", title: "Hold length", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(DEFAULT_HOLD), tried: Tried::No, choices: &[], note: "1 to 90 fixed hold frames (or short hold when Long hold length is set)." },
        ParamDef { key: "hold_long", title: "Long hold length", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(DEFAULT_HOLD_LONG), tried: Tried::No, choices: &[], note: "0 to disable, or 1 to 90 frames for a second long-hold variation (<variation>Short and <variation>Long)." },
        ParamDef { key: "mode", title: "Hold style", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("sway"), tried: Tried::No, choices: &[ParamDefault::Str("sway"), ParamDefault::Str("freeze"), ParamDefault::Str("slow")], note: "Use sway for in-place swings, freeze for static holds, or slow for forward root-safe holds." },
        ParamDef { key: "slow_rate", title: "Slow rate", unit: Unit::Ratio, ty: Type::F32, default: ParamDefault::F32(DEFAULT_SLOW_RATE), tried: Tried::No, choices: &[], note: "0.1 to 0.9 playback rate during the core of a slow-mode hold." },
        ParamDef { key: "react_as", title: "Counter AS command", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Optional ASCommand played when triggered during the feint hold (for example GuardShock or SmallDamageFront)." },
        ParamDef { key: "react_frames", title: "Counter length", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(DEFAULT_REACT_FRAMES), tried: Tried::No, choices: &[], note: "1 to 120 frames to hold the counter animation when Counter AS command is set." },
        ParamDef { key: "react_on", title: "Counter trigger", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("swing_or_hit"), tried: Tried::No, choices: &[ParamDefault::Str("swing_or_hit"), ParamDefault::Str("hit")], note: "Trigger counter on player swing or damage (swing_or_hit) or damage only (hit)." },
    ],
    heap_extra: 0x18000,
};

fn verb_id(command: &str) -> Option<i32> {
    match command {
        "BasicAttack" => Some(112),
        "DodgeAttack" => Some(118),
        _ => None,
    }
}

pub(super) fn counter<'a>(seed: &'a str, frames: f32) -> Spec<'a> {
    Spec::node(COUNTER, seed)
        .prop(0, "ResultBeforeFinish", 0i32.to_le_bytes().to_vec())
        .prop(0, "ResultOnFinish", ON_FINISH.to_le_bytes().to_vec())
        .prop(2, "BaseFrameTime", frames.to_le_bytes().to_vec())
        .prop(2, "RandomTimeMax", 0.0f32.to_le_bytes().to_vec())
        .spare(2, "ElapsedFrameTime")
        .spare(2, "PercentComplete")
        .spare(2, "RemainingFrameTime")
}

pub(super) fn rate(seed: &str, v: f32) -> Spec<'_> {
    Spec::node(RATE, seed)
        .prop(1, "IsUndoOnLeave", flag(true))
        .idle(0, "ASSlot", MAIN_SLOT.to_le_bytes().to_vec())
        .constant(2, "ASRate", v.to_le_bytes().to_vec())
}

pub(super) fn timed<'a>(seed: &'a str, kids: &[usize]) -> Spec<'a> {
    let mut s: Spec = Spec::composite(PARALLEL, seed)
        .prop(0, "EndPolicy", vec![0; 4])
        .prop(0, "ResultPolicy", FIRST_CHILD.to_le_bytes().to_vec());
    for &k in kids {
        s = s.kid(k, "");
    }
    s
}

pub(super) fn run_of<'a>(seed: &'a str, kids: &[usize], looped: bool) -> Spec<'a> {
    let mut s: Spec = Spec::composite(SEQUENCE, seed)
        .prop(0, "BusyPolicy", vec![0; 4])
        .prop(0, "NumLoop", vec![0; 4])
        .prop(0, "PlayPolicy", vec![0; 4])
        .prop(0, "ResultPolicy", vec![0; 4])
        .prop(1, "IsDelayJudge", flag(false))
        .prop(1, "IsLoop", flag(looped))
        .prop(1, "IsUpdateNextInFrame", flag(looped));
    for &k in kids {
        s = s.kid(k, "");
    }
    s
}

fn sway_step(a: &mut Ainb, seed: &str, frames: f32, v: f32) -> Res<usize> {
    let t: usize = a.add_node(&counter(&format!("{seed} timer"), frames))?;
    let r: usize = a.add_node(&rate(&format!("{seed} rate"), v))?;
    a.add_node(&timed(seed, &[t, r]))
}

fn build_pose(a: &mut Ainb, seed: &str, mode: &str, at: i32, hold: i32, slow_rate: f32) -> Res<usize> {
    if mode == "freeze" {
        return a.add_node(&rate(&format!("{seed} freeze"), HOLD_RATE));
    }
    if mode == "slow" {
        let core: f32 = (hold as f32 - (SLOW_EASE_IN + SLOW_EASE_OUT)).max(1.0);
        let ease_in: usize = sway_step(a, &format!("{seed} ease in"), SLOW_EASE_IN, SLOW_EASE_RATE)?;
        let slow: usize = sway_step(a, &format!("{seed} slow"), core, slow_rate)?;
        let ease_out: usize = sway_step(a, &format!("{seed} ease out"), SLOW_EASE_OUT, SLOW_EASE_RATE)?;
        let end: usize = a.add_node(&Spec::node(IDLE, &format!("{seed} slow end")))?;
        return a.add_node(&run_of(&format!("{seed} slow run"), &[ease_in, slow, ease_out, end], false));
    }
    let half: f32 = (hold as f32 * 0.5).max(1.0);
    let max_rewind: f32 = ((at - 2).max(1) as f32).min(MAX_SWAY_REWIND);
    let excursion: f32 = (half * SWAY_RATE).min(max_rewind);
    let speed: f32 = (excursion / half).max(MIN_SWAY_RATE);
    let back: usize = sway_step(a, &format!("{seed} sway back"), half, -speed)?;
    let on: usize = sway_step(a, &format!("{seed} sway on"), half, speed)?;
    let end: usize = a.add_node(&Spec::node(IDLE, &format!("{seed} sway end")))?;
    a.add_node(&run_of(&format!("{seed} sway"), &[back, on, end], false))
}

pub(super) fn build_play<'a>(seed: &'a str, cmd: u32, empty: u32, keep: bool) -> Spec<'a> {
    Spec::node(PLAY, seed)
        .prop(1, "BusyUntilFinished", flag(false))
        .prop(1, "IsIgnoreSameCommand", flag(keep))
        .prop(2, "PlayRate", 1.0f32.to_le_bytes().to_vec())
        .prop(3, "ASCommand", cmd.to_le_bytes().to_vec())
        .prop(3, "Partial", empty.to_le_bytes().to_vec())
}

fn build_playing<'a>(seed: &'a str, cmd: u32, on_enter: bool) -> Spec<'a> {
    let mut s: Spec = Spec::query(PLAYING, seed)
        .constant(0, "Slot", MAIN_SLOT.to_le_bytes().to_vec())
        .constant(3, "ASCommand", cmd.to_le_bytes().to_vec())
        .out(1, "IsPlayingSame");
    for x in s.props.iter_mut().filter(|x| x.1 == "OutputOnlyOnEnter") {
        x.2 = flag(on_enter);
    }
    s
}

fn build_watch(a: &mut Ainb, seed: &str, still: usize, react_as: &str, react_on: &str) -> Res<usize> {
    let hit: usize = a.add_node(&Spec::query(DAMAGED, &format!("{seed} hit during hold")).out(1, "Bool"))?;
    let tripped: usize = if react_on == "hit" {
        hit
    } else {
        let swing: usize = a.add_node(
            &Spec::query(TRIGGER, &format!("{seed} player swings"))
                .idle(0, "TargetSlot", MAIN_SLOT.to_le_bytes().to_vec())
                .out(1, "Bool"),
        )?;
        a.add_node(
            &Spec::query(OR, &format!("{seed} swing or hit"))
                .linked(1, "ValueA", swing, 0)
                .linked(1, "ValueB", hit, 0)
                .out(1, "Result"),
        )?
    };
    let until: usize = a.add_node(
        &Spec::node(UNTIL, &format!("{seed} hold until swing"))
            .prop(0, "FalseResult", 0i32.to_le_bytes().to_vec())
            .prop(0, "TrueResult", ON_FINISH.to_le_bytes().to_vec())
            .linked(1, "Bool", tripped, 0),
    )?;
    let wait: usize = a.add_node(&timed(&format!("{seed} watch"), &[until, still]))?;
    let cmd: u32 = a.pool.add(react_as);
    let empty: u32 = a.pool.add("");
    let mv: usize = a.add_node(&build_play(&format!("{seed} react move"), cmd, empty, false))?;
    let after: usize = a.add_node(&Spec::node(IDLE, &format!("{seed} reacted")))?;
    a.add_node(&run_of(&format!("{seed} hold or react"), &[wait, mv, after], false))
}

fn build_latch(a: &mut Ainb, seed: &str, react_as: &str, react_frames: i32, attack: usize) -> Res<usize> {
    let cmd: u32 = a.pool.add(react_as);
    let empty: u32 = a.pool.add("");
    let now: usize = a.add_node(&build_playing(&format!("{seed} react playing"), cmd, false))?;
    let was: usize = a.add_node(&build_playing(&format!("{seed} react on entry"), cmd, true))?;
    let fresh: usize = a.add_node(&Spec::query(NOT, &format!("{seed} not on entry")).linked(1, "Bool", was, 0).out(1, "Bool"))?;
    let on: usize = a.add_node(
        &Spec::query(AND, &format!("{seed} reacted now"))
            .linked(1, "ValueA", now, 0)
            .linked(1, "ValueB", fresh, 0)
            .out(1, "Result"),
    )?;
    let t: usize = a.add_node(&counter(&format!("{seed} react timer"), react_frames as f32))?;
    let mv: usize = a.add_node(&build_play(&format!("{seed} react keep"), cmd, empty, true))?;
    let tail: usize = a.add_node(&timed(&format!("{seed} react then end"), &[t, mv]))?;
    a.add_node(&hook::switch(&format!("{seed} react latch"), on, tail, attack))
}

fn build_hold(
    a: &mut Ainb,
    seed: &str,
    base_root: usize,
    at: i32,
    hold: i32,
    mode: &str,
    slow_rate: f32,
    react: Option<(&str, i32, &str)>,
) -> Res<usize> {
    let wind: usize = a.add_node(&counter(&format!("{seed} wind"), at as f32))?;
    let timer: usize = a.add_node(&counter(&format!("{seed} hold timer"), hold as f32))?;
    let mut pose: usize = build_pose(a, seed, mode, at, hold, slow_rate)?;
    if let Some((react_as, _, react_on)) = react {
        pose = build_watch(a, seed, pose, react_as, react_on)?;
    }
    let hold_par: usize = a.add_node(&timed(&format!("{seed} hold"), &[timer, pose]))?;
    let after: usize = a.add_node(&Spec::node(IDLE, &format!("{seed} after")))?;
    let side: usize = a.add_node(&run_of(&format!("{seed} timing"), &[wind, hold_par, after], false))?;
    let attack: usize = a.add_node(&timed(&format!("{seed} attack"), &[base_root, side]))?;
    match react {
        Some((react_as, react_frames, _)) => build_latch(a, seed, react_as, react_frames, attack),
        None => Ok(attack),
    }
}

fn build_draw(seed: &str, chance: i32) -> Spec<'_> {
    let p: f32 = chance as f32 / 100.0;
    let mut s: Spec = Spec::query(DRAW, seed)
        .constant(2, "FalseProbability", (1.0 - p).to_le_bytes().to_vec())
        .constant(2, "TrueProbability", p.to_le_bytes().to_vec())
        .out(1, "Bool");
    for x in s.props.iter_mut().filter(|x| x.1 == "OutputOnlyOnEnter") {
        x.2 = flag(true);
    }
    s
}

pub(super) fn input_closure(a: &Ainb, root: usize) -> Vec<usize> {
    let mut out: Vec<usize> = vec![root];
    let mut at: usize = 0;
    while at < out.len() {
        let cur: usize = out[at];
        at += 1;
        for k in 0..6 {
            for g in a.input_ids(cur, k) {
                if let Some(inp) = a.input(k, g)
                    && inp.src >= 0
                {
                    let src: usize = inp.src as usize;
                    if !out.contains(&src) {
                        out.push(src);
                    }
                }
            }
        }
        for p in &a.params[cur].plugs {
            let dst: usize = p.a as usize;
            if dst < a.els.len() && !out.contains(&dst) {
                out.push(dst);
            }
        }
    }
    out
}

fn is_matching_action(item: &Nd, verb_hash: u32) -> bool {
    let verb_ok: bool = match item.get("ActionVerb") {
        Some(Nd::U32(v)) => *v == verb_hash,
        Some(Nd::I32(v)) => (*v as u32) == verb_hash,
        _ => false,
    };
    verb_ok && item.get("ActionVerbVariation").and_then(Nd::as_str) == Some("")
}

fn container_matches(c: &Nd, verb_hash: u32) -> bool {
    c.get("ActionList")
        .and_then(Nd::as_arr)
        .is_some_and(|list| list.iter().any(|item| is_matching_action(item, verb_hash)))
}

fn selector_matches(y: &By, verb_hash: u32) -> bool {
    y.root
        .get("ActionVerbContainers")
        .and_then(Nd::as_arr)
        .is_some_and(|arr| arr.iter().any(|c| container_matches(c, verb_hash)))
}

fn scale_f32_field(node: &mut Nd, key: &str, factor: f32) {
    if let Some(Nd::F32(v)) = node.get(key) {
        let scaled: f32 = *v * factor;
        node.set(key, Nd::F32(scaled));
    }
}

fn set_container_variation(c: &mut Nd, verb_hash: u32, variation: &str) {
    if let Some(Nd::Arr(list)) = c.get_mut("ActionList") {
        for item in list.iter_mut() {
            if is_matching_action(item, verb_hash) {
                item.set("ActionVerbVariation", Nd::Str(variation.to_string()));
            }
        }
    }
}

fn patch_selector(y: &mut By, verb_hash: u32, specs: &[(String, i32, f32)], chance: i32, cond: Option<&Nd>) -> bool {
    let Some(Nd::Arr(arr)) = y.root.get_mut("ActionVerbContainers") else {
        return false;
    };
    let mut matched: bool = false;
    let mut added: Vec<Nd> = Vec::new();
    let keep: f32 = (100 - chance) as f32 / 100.0;
    let take: f32 = chance as f32 / 100.0;
    for c in arr.iter_mut() {
        if !container_matches(c, verb_hash) {
            continue;
        }
        matched = true;
        if chance == 0 {
            continue;
        }
        let orig: Nd = c.clone();
        if let Some(pick_cond) = cond {
            for (var, _, share) in specs {
                let mut dup: Nd = orig.clone();
                set_container_variation(&mut dup, verb_hash, var);
                let factor: f32 = take * *share;
                scale_f32_field(&mut dup, "RandomWeight", factor);
                dup.set("AddWeightOnNotPicked", Nd::F32(0.0));
                match dup.get_mut("PickConditions") {
                    Some(Nd::Arr(pcs)) => pcs.push(pick_cond.clone()),
                    _ => {
                        dup.set("PickConditions", Nd::Arr(vec![pick_cond.clone()]));
                    }
                }
                added.push(dup);
            }
            continue;
        }
        if chance == 100 {
            let (first_var, _, first_share): &(String, i32, f32) = &specs[0];
            set_container_variation(c, verb_hash, first_var);
            if *first_share < 1.0 {
                scale_f32_field(c, "RandomWeight", *first_share);
                scale_f32_field(c, "AddWeightOnNotPicked", *first_share);
            }
            for (var, _, share) in &specs[1..] {
                let mut dup: Nd = orig.clone();
                set_container_variation(&mut dup, verb_hash, var);
                scale_f32_field(&mut dup, "RandomWeight", *share);
                scale_f32_field(&mut dup, "AddWeightOnNotPicked", *share);
                added.push(dup);
            }
            continue;
        }
        scale_f32_field(c, "RandomWeight", keep);
        scale_f32_field(c, "AddWeightOnNotPicked", keep);
        for (var, _, share) in specs {
            let mut dup: Nd = orig.clone();
            set_container_variation(&mut dup, verb_hash, var);
            let factor: f32 = take * *share;
            scale_f32_field(&mut dup, "RandomWeight", factor);
            scale_f32_field(&mut dup, "AddWeightOnNotPicked", factor);
            added.push(dup);
        }
    }
    arr.extend(added);
    matched
}

fn asc_selector_paths(y: &By) -> Vec<String> {
    let mut paths: Vec<String> = Vec::new();
    let Some(seqs) = y.root.get("ActionSeqs").and_then(Nd::as_arr) else {
        return paths;
    };
    for seq in seqs {
        if let Some(p) = seq.get("ActionVerbContainerSelectorPath").and_then(Nd::as_str).and_then(resolve_ref)
            && !paths.contains(&p)
        {
            paths.push(p);
        }
        if let Some(Nd::Map(extra)) = seq.get("AddActionVerbContSelectorPaths") {
            for (_, v) in extra {
                if let Some(p) = v.as_str().and_then(resolve_ref)
                    && !paths.contains(&p)
                {
                    paths.push(p);
                }
            }
        }
    }
    paths
}

fn has_matching_selector(es: &[Entry], verb_hash: u32) -> bool {
    es.iter()
        .filter(|e| e.name.starts_with(ASC_PREFIX) && e.name.ends_with(ASC_SUFFIX))
        .any(|asc_entry| {
            By::parse(&asc_entry.data).ok().is_some_and(|asc_by| {
                asc_selector_paths(&asc_by).into_iter().any(|avcs_path| {
                    es.iter()
                        .find(|e| e.name == avcs_path)
                        .and_then(|e| By::parse(&e.data).ok())
                        .is_some_and(|y| selector_matches(&y, verb_hash))
                })
            })
        })
}

fn apply_selectors(
    es: &[Entry],
    n: &Names,
    st: &mut State,
    verb_hash: u32,
    specs: &[(String, i32, f32)],
    chance: i32,
    cond: Option<&Nd>,
) -> Result<bool, Fail> {
    let mut patched: BM<String, String> = BM::new();
    let mut matched_any: bool = false;
    let asc_paths: Vec<String> = es
        .iter()
        .filter(|e| e.name.starts_with(ASC_PREFIX) && e.name.ends_with(ASC_SUFFIX))
        .map(|e| e.name.clone())
        .collect();
    for asc in asc_paths {
        let asc_by: By = match By::parse(&find_entry(es, &asc)?.data) {
            Ok(y) => y,
            Err(_) => continue,
        };
        let refs: Vec<String> = asc_selector_paths(&asc_by);
        let mut asc_hits: Vec<String> = Vec::new();
        for avcs_path in refs {
            if patched.contains_key(&avcs_path) {
                asc_hits.push(avcs_path);
                continue;
            }
            let Some(avcs_entry) = es.iter().find(|e| e.name == avcs_path) else {
                continue;
            };
            let Ok(avcs_by) = By::parse(&avcs_entry.data) else {
                continue;
            };
            if !selector_matches(&avcs_by, verb_hash) {
                continue;
            }
            let avcs_new: String = st.ensure_byml(es, &avcs_path, n.new(&avcs_path))?;
            if let Some((_, y)) = st.bymls.get_mut(&avcs_path) {
                patch_selector(y, verb_hash, specs, chance, cond);
            }
            patched.insert(avcs_path.clone(), avcs_new);
            asc_hits.push(avcs_path);
        }
        if asc_hits.is_empty() {
            continue;
        }
        matched_any = true;
        let asc_new: String = if n.asc.as_deref() == Some(asc.as_str()) {
            n.asc_new.clone().unwrap_or_else(|| n.new(&asc))
        } else {
            n.new(&asc)
        };
        let asc_np: String = st.ensure_byml(es, &asc, asc_new)?;
        if let Some((_, by)) = st.bymls.get_mut(&asc)
            && let Some(Nd::Arr(seqs)) = by.root.get_mut("ActionSeqs")
        {
            for seq in seqs.iter_mut() {
                if let Some(p) = seq.get("ActionVerbContainerSelectorPath").and_then(Nd::as_str).and_then(resolve_ref)
                    && let Some(avcs_new) = patched.get(&p)
                {
                    seq.set("ActionVerbContainerSelectorPath", Nd::Str(pk::work(avcs_new)));
                }
                if let Some(Nd::Map(extra)) = seq.get_mut("AddActionVerbContSelectorPaths") {
                    for (_, v) in extra.iter_mut() {
                        if let Some(p) = v.as_str().and_then(resolve_ref)
                            && let Some(avcs_new) = patched.get(&p)
                        {
                            *v = Nd::Str(pk::work(avcs_new));
                        }
                    }
                }
            }
        }
        if let Some(sched) = st.ensure_sched(es, n)?
            && let Some((_, sby)) = st.bymls.get_mut(&sched)
            && let Some(Nd::Arr(verbs)) = sby.root.get_mut("BrainVerbs")
        {
            let old_work: String = pk::work(&asc);
            let new_work: String = pk::work(&asc_np);
            for v in verbs.iter_mut() {
                if v.get("ActionSeqContainer").and_then(Nd::as_str) == Some(old_work.as_str()) {
                    v.set("ActionSeqContainer", Nd::Str(new_work.clone()));
                }
            }
        }
    }
    Ok(matched_any)
}

pub(crate) fn can_feint_pack(es: &[Entry]) -> bool {
    let has_root: bool = es.iter().any(|e| {
        e.name.ends_with(".action.root.ainb")
            && Ainb::parse(&e.data).ok().is_some_and(|a| a.cmd_root("BasicAttack").is_some())
    });
    let has_seq: bool = es.iter().any(|e| {
        e.name.ends_with("_LandBattle.actionseq.root.ainb")
            && Ainb::parse(&e.data).ok().is_some_and(|a| {
                a.find_els(INVOKE)
                    .into_iter()
                    .any(|i| a.in_s32(i, "ActionVerb") == Some(112) && a.in_str(i, "ActionVerbVariation") == Some(""))
            })
    });
    let has_sel: bool = has_matching_selector(es, murmur3_32(b"BasicAttack", 0));
    has_root && (has_seq || has_sel)
}

fn fed_verb_key(a: &Ainb, i: usize, verb_num: i32) -> Option<u32> {
    let key: u32 = a.in_key(i, S32_KIND, "ActionVerb")?;
    let name: &str = a.s32_key_name(key)?;
    a.find_els(SET_S32)
        .into_iter()
        .any(|s| {
            a.prop_s32(s, "BlackboardType") == Some(0)
                && a.prop_str(s, "BlackboardKey") == Some(name)
                && a.in_key(s, S32_KIND, "S32").is_none()
                && a.in_s32(s, "S32") == Some(verb_num)
        })
        .then_some(key)
}

fn matching_invokes(a: &Ainb, verb_num: i32) -> Vec<(usize, Option<u32>)> {
    a.find_els(INVOKE)
        .into_iter()
        .filter(|&i| a.in_str(i, "ActionVerbVariation") == Some("") && !a.parents_of(i).is_empty())
        .filter_map(|i| {
            let key: Option<u32> = fed_verb_key(a, i, verb_num);
            (key.is_some() || a.in_s32(i, "ActionVerb") == Some(verb_num)).then_some((i, key))
        })
        .collect()
}

fn seq_graph_paths(es: &[Entry]) -> Vec<String> {
    let mut paths: Vec<String> = Vec::new();
    for e in es {
        if !e.name.starts_with(ASC_PREFIX) || !e.name.contains(LAND_BATTLE) || !e.name.ends_with(ASC_SUFFIX) {
            continue;
        }
        let Ok(y): Res<By> = By::parse(&e.data) else {
            continue;
        };
        for seq in y.root.get("ActionSeqs").and_then(Nd::as_arr).into_iter().flatten() {
            let name: Option<&str> = seq
                .get("AinPath")
                .and_then(Nd::as_str)
                .and_then(|p| p.rsplit('/').next())
                .and_then(|f| f.strip_suffix(".ain"));
            if let Some(name) = name {
                let path: String = format!("{AI_DIR}{name}.ainb");
                if !paths.contains(&path) {
                    paths.push(path);
                }
            }
        }
    }
    paths
}

fn fight_invokes(es: &[Entry], rf: &mut Romfs, st: &State, path: &str, verb_num: i32) -> Result<Vec<(usize, Option<u32>)>, Fail> {
    if let Some((_, a)) = st.ainbs.get(path) {
        return Ok(matching_invokes(a, verb_num));
    }
    if let Some(e) = es.iter().find(|e| e.name == path) {
        return Ok(matching_invokes(&Ainb::parse(&e.data)?, verb_num));
    }
    let global: Vec<Entry> = read_global(rf, st)?;
    match global.iter().find(|e| e.name == path) {
        Some(e) => Ok(matching_invokes(&Ainb::parse(&e.data)?, verb_num)),
        None => Ok(Vec::new()),
    }
}

fn sticky_switch(a: &mut Ainb, seed: &str, input: usize, yes: usize, no: usize) -> Res<usize> {
    let mut sw: Spec = hook::switch(seed, input, yes, no);
    for x in sw.props.iter_mut().filter(|x| x.1 == "IsNoSelectWhenChildBusy") {
        x.2 = flag(true);
    }
    a.add_node(&sw)
}

fn build_roll(a: &mut Ainb, seed: &str, chance: i32, verb_num: i32, key: Option<u32>) -> Res<usize> {
    let roll: usize = a.add_node(&build_draw(&format!("{seed} roll"), chance))?;
    let Some(key) = key else {
        return Ok(roll);
    };
    let same: usize = a.add_node(
        &Spec::query(SAME_S32, &format!("{seed} verb check"))
            .idle(S32_KIND, "S32", vec![0; 4])
            .constant(S32_KIND, "S32Base", verb_num.to_le_bytes().to_vec())
            .out(1, "Bool"),
    )?;
    a.force_s32_key(same, "S32", key)?;
    a.add_node(
        &Spec::query(AND, &format!("{seed} roll and verb"))
            .linked(1, "ValueA", roll, 0)
            .linked(1, "ValueB", same, 0)
            .out(1, "Result"),
    )
}

fn gate_invokes(
    a: &mut Ainb,
    invokes: Vec<(usize, Option<u32>)>,
    label: &str,
    verb_num: i32,
    specs: &[(String, i32, f32)],
    chance: i32,
    track: bool,
) -> Res<()> {
    let snap: Ainb = a.clone();
    for (idx, (orig_inv, key)) in invokes.into_iter().enumerate() {
        let parents: Vec<(usize, usize)> = a.parents_of(orig_inv);
        let seed: String = format!("{label} {idx}");
        let ids: Vec<usize> = input_closure(&snap, orig_inv);
        let mut invs: Vec<usize> = Vec::with_capacity(specs.len());
        for (var_idx, (var_name, _, _)) in specs.iter().enumerate() {
            let copied: Vec<usize> = graft(a, &snap, &ids, &format!("{seed} invoke {var_idx}"))?;
            let feint_inv: usize = copied[0];
            a.force_str_const(feint_inv, "ActionVerbVariation", var_name)?;
            if track {
                let live: usize = snap.find_els(TARGET_POS).first().copied().ok_or(E::Format("The fight graph has no live target position"))?;
                a.feed(feint_inv, VEC3_KIND, "TargetPos", live, "TargetPos")?;
            }
            invs.push(feint_inv);
        }
        let feint_branch: usize = if invs.len() == 1 {
            invs[0]
        } else {
            let split_roll: usize = a.add_node(&build_draw(&format!("{seed} split roll"), 50))?;
            sticky_switch(a, &format!("{seed} split gate"), split_roll, invs[0], invs[1])?
        };
        let roll: usize = build_roll(a, &seed, chance, verb_num, key)?;
        let sel: usize = sticky_switch(a, &format!("{seed} gate"), roll, feint_branch, orig_inv)?;
        for (parent, plug_idx) in parents {
            a.params[parent].plugs[plug_idx].a = sel as u32;
        }
    }
    Ok(())
}

pub(super) fn patch_dispatch(
    es: &[Entry],
    rf: &mut Romfs,
    n: &Names,
    st: &mut State,
    command: &str,
    variation: &str,
    specs: &[(String, i32, f32)],
    chance: i32,
    cond: Option<&Nd>,
    track: bool,
) -> Result<bool, Fail> {
    let verb_hash: u32 = murmur3_32(command.as_bytes(), 0);
    let matched_sel: bool = apply_selectors(es, n, st, verb_hash, specs, chance, cond)?;
    if track && matched_sel {
        return Err(Refusal::new(Kind::BadValue, format!("{}: track needs a fight graph that invokes {command} itself", n.enemy)).into());
    }
    let mut matched_seq: bool = false;
    let (verb_num, seq_paths): (i32, Vec<String>) = match verb_id(command) {
        Some(v) if cond.is_none() => (
            v,
            match resolve_graph(es, n, &Graph::Fight(LAND_BATTLE.to_string())) {
                Ok(path) => vec![path],
                Err(_) => seq_graph_paths(es),
            },
        ),
        _ => (0, Vec::new()),
    };
    for seq_path in seq_paths {
        let invokes: Vec<(usize, Option<u32>)> = fight_invokes(es, rf, st, &seq_path, verb_num)?;
        if invokes.is_empty() {
            continue;
        }
        matched_seq = true;
        let seq_dst: String = ensure_global_or_pack_ainb(es, rf, n, st, &seq_path, CARD.id)?;
        let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&seq_path).ok_or(E::Format("Missing LandBattle graph"))?;
        gate_invokes(a, invokes, &format!("{} dispatch {command}:{variation}", n.enemy), verb_num, specs, chance, track)?;
        st.repoint_ainb(es, n, &seq_path, &seq_dst, &mut BS::new())?;
    }
    Ok(matched_sel || matched_seq)
}

pub(super) fn apply(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at_idx: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let refuse = |why: String| Refusal::new(Kind::BadValue, format!("{}: {why}", n.enemy)).at_change(at_idx).at_card(CARD.id);
    let command: String = param_str(&CARD, values, "command", at_idx)?;
    let variation: String = param_str(&CARD, values, "variation", at_idx)?;
    let chance: i32 = param_s32(&CARD, values, "chance", at_idx)?;
    let wind_at: i32 = param_s32(&CARD, values, "at", at_idx)?;
    let hold: i32 = param_s32(&CARD, values, "hold", at_idx)?;
    let hold_long: i32 = param_s32(&CARD, values, "hold_long", at_idx)?;
    let mode: String = param_str(&CARD, values, "mode", at_idx)?;
    let slow_rate: f32 = param_f32(&CARD, values, "slow_rate", at_idx)?;
    let react_as: String = param_str(&CARD, values, "react_as", at_idx)?;
    let react_frames: i32 = param_s32(&CARD, values, "react_frames", at_idx)?;
    let react_on: String = param_str(&CARD, values, "react_on", at_idx)?;
    if !(0..=100).contains(&chance) || !(1..=MAX_WIND_AT).contains(&wind_at) || !(1..=MAX_HOLD).contains(&hold) {
        return Err(refuse("Use 0 to 100 percent, 1 to 120 wind-up frames and 1 to 90 hold frames".into()).into());
    }
    if !(0..=90).contains(&hold_long) {
        return Err(refuse("Use 0 to disable or 1 to 90 long hold frames".into()).into());
    }
    if hold_long > 0 && hold_long == hold {
        return Err(refuse("Long hold length must differ from hold length when enabled".into()).into());
    }
    if !(1..=120).contains(&react_frames) {
        return Err(refuse("Use 1 to 120 counter frames".into()).into());
    }
    if !react_as.is_empty() && (react_as.len() > 64 || !react_as.bytes().all(|b| b.is_ascii_graphic())) {
        return Err(refuse(format!("Invalid counter AS command {react_as:?}")).into());
    }
    if react_on != "swing_or_hit" && react_on != "hit" {
        return Err(refuse(format!("Unknown react_on {react_on}: use swing_or_hit or hit")).into());
    }
    if mode != "sway" && mode != "freeze" && mode != "slow" {
        return Err(refuse(format!("Unknown feint mode {mode}: use sway, freeze, or slow")).into());
    }
    if !(MIN_SLOW_RATE..=MAX_SLOW_RATE).contains(&slow_rate) {
        return Err(refuse("Use 0.1 to 0.9 for slow_rate".into()).into());
    }
    if mode == "slow" && (hold < MIN_SLOW_HOLD || (hold_long > 0 && hold_long < MIN_SLOW_HOLD)) {
        return Err(refuse("Slow mode requires hold length of at least 12 frames".into()).into());
    }
    if !valid_command_name(&variation) || variation.contains(':') {
        return Err(refuse(format!("Invalid feint variation name {variation:?}")).into());
    }
    let specs: Vec<(String, i32, f32)> = if hold_long > 0 {
        vec![
            (format!("{variation}Short"), hold, 0.5),
            (format!("{variation}Long"), hold_long, 0.5),
        ]
    } else {
        vec![(variation.clone(), hold, 1.0)]
    };
    for (var_name, _, _) in &specs {
        let full_cmd: String = format!("{command}:{var_name}");
        if !valid_command_name(&full_cmd) {
            return Err(refuse(format!("Feint command name {full_cmd:?} must be 1 to 32 printable ASCII chars")).into());
        }
    }
    let react: Option<(&str, i32, &str)> = if react_as.is_empty() {
        None
    } else {
        Some((react_as.as_str(), react_frames, react_on.as_str()))
    };

    let action_path: String = resolve_graph(es, n, &Graph::ActionRoot)?;
    let original_action: Ainb = Ainb::parse(&find_entry(es, &action_path)?.data)?;
    let base_root: usize = original_action
        .cmd_root(&command)
        .ok_or_else(|| refuse(format!("{} has no {command} action", n.base)))?;
    let action_dst: String = st.ensure_ainb(es, n, &action_path)?;
    {
        let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&action_path).ok_or(E::Format("Missing action root graph"))?;
        for (var_name, hold_f, _) in &specs {
            let full_cmd: String = format!("{command}:{var_name}");
            if a.cmd_root(&full_cmd).is_some() {
                return Err(refuse(format!("{full_cmd} already exists in ActionRoot")).into());
            }
            let seed: String = format!("{} feint {}", n.enemy, full_cmd);
            let feint_root: usize = build_hold(a, &seed, base_root, wind_at, *hold_f, &mode, slow_rate, react)?;
            add_command(a, &full_cmd, feint_root, &format!("{seed} cmd"))?;
        }
    }
    st.repoint_ainb(es, n, &action_path, &action_dst, &mut BS::new())?;

    if !patch_dispatch(es, rf, n, st, &command, &variation, &specs, chance, None, false)? {
        return Err(refuse(format!("LandBattle has no {command} invoke or ActionVerbContainerSelector entry")).into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::{audit, EXB_COUNT};
    use crate::fight::apply::{apply as apply_recipe, Applied};
    use crate::fight::recipe::{Change, Recipe};

    fn romfs() -> Option<Romfs> {
        let dir: std::path::PathBuf = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from)?;
        if dir.is_dir() { Romfs::open(&dir).ok() } else { None }
    }

    fn make_feint_recipe(enemy: &str, base: &str, values: Vec<(&str, J)>) -> Recipe {
        Recipe {
            format: crate::fight::recipe::FORMAT_V2,
            enemy: enemy.to_string(),
            base: base.to_string(),
            changes: vec![Change::Behavior {
                id: "feint".to_string(),
                card: "feint".to_string(),
                values: values.into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
            }],
            enhanced: Vec::new(),
            multiplayer: Vec::new(),
            inherit_base_layers: true,
            layout: None,
        }
    }

    fn find_selector_weights(y: &By, verb_hash: u32, variation: &str) -> Vec<(f32, f32)> {
        let mut out: Vec<(f32, f32)> = Vec::new();
        let Some(arr) = y.root.get("ActionVerbContainers").and_then(Nd::as_arr) else {
            return out;
        };
        for c in arr {
            let hit: bool = c.get("ActionList").and_then(Nd::as_arr).is_some_and(|list| {
                list.iter().any(|item| {
                    let v_ok: bool = match item.get("ActionVerb") {
                        Some(Nd::U32(v)) => *v == verb_hash,
                        Some(Nd::I32(v)) => (*v as u32) == verb_hash,
                        _ => false,
                    };
                    v_ok && item.get("ActionVerbVariation").and_then(Nd::as_str) == Some(variation)
                })
            });
            if hit {
                let rw: f32 = match c.get("RandomWeight") {
                    Some(Nd::F32(v)) => *v,
                    _ => -1.0,
                };
                let aw: f32 = match c.get("AddWeightOnNotPicked") {
                    Some(Nd::F32(v)) => *v,
                    _ => -1.0,
                };
                out.push((rw, aw));
            }
        }
        out
    }

    #[test]
    fn feat_feint_selector_weight_splitting_handles_zero_partial_and_full_chance() {
        let h: u32 = murmur3_32(b"BasicAttack", 0);
        let mk = |verb_node: Nd| -> By {
            By {
                version: 7,
                big: false,
                root: Nd::Map(vec![(
                    "ActionVerbContainers".to_string(),
                    Nd::Arr(vec![Nd::Map(vec![
                        (
                            "ActionList".to_string(),
                            Nd::Arr(vec![Nd::Map(vec![
                                ("ActionVerb".to_string(), verb_node),
                                ("ActionVerbVariation".to_string(), Nd::Str(String::new())),
                            ])]),
                        ),
                        ("AddWeightOnNotPicked".to_string(), Nd::F32(0.5)),
                        ("RandomWeight".to_string(), Nd::F32(1.0)),
                    ])]),
                )]),
            }
        };

        let single: Vec<(String, i32, f32)> = vec![("Feint".to_string(), 24, 1.0)];
        let dual: Vec<(String, i32, f32)> = vec![
            ("FeintShort".to_string(), 18, 0.5),
            ("FeintLong".to_string(), 44, 0.5),
        ];

        let mut y30: By = mk(Nd::U32(h));
        assert!(patch_selector(&mut y30, h, &single, 30, None));
        let orig30: Vec<(f32, f32)> = find_selector_weights(&y30, h, "");
        let feint30: Vec<(f32, f32)> = find_selector_weights(&y30, h, "Feint");
        assert_eq!(orig30.len(), 1);
        assert_eq!(feint30.len(), 1);
        assert!((orig30[0].0 - 0.7).abs() < 1e-5);
        assert!((orig30[0].1 - 0.35).abs() < 1e-5);
        assert!((feint30[0].0 - 0.3).abs() < 1e-5);
        assert!((feint30[0].1 - 0.15).abs() < 1e-5);

        let mut y100: By = mk(Nd::I32(h as i32));
        assert!(patch_selector(&mut y100, h, &single, 100, None));
        assert!(find_selector_weights(&y100, h, "").is_empty());
        assert_eq!(find_selector_weights(&y100, h, "Feint"), vec![(1.0, 0.5)]);

        let mut y0: By = mk(Nd::U32(h));
        assert!(patch_selector(&mut y0, h, &single, 0, None));
        assert_eq!(find_selector_weights(&y0, h, ""), vec![(1.0, 0.5)]);
        assert!(find_selector_weights(&y0, h, "Feint").is_empty());

        let mut yd30: By = mk(Nd::U32(h));
        assert!(patch_selector(&mut yd30, h, &dual, 30, None));
        let od30: Vec<(f32, f32)> = find_selector_weights(&yd30, h, "");
        let sd30: Vec<(f32, f32)> = find_selector_weights(&yd30, h, "FeintShort");
        let ld30: Vec<(f32, f32)> = find_selector_weights(&yd30, h, "FeintLong");
        assert!((od30[0].0 - 0.7).abs() < 1e-5);
        assert!((sd30[0].0 - 0.15).abs() < 1e-5);
        assert!((ld30[0].0 - 0.15).abs() < 1e-5);

        let mut yd100: By = mk(Nd::U32(h));
        assert!(patch_selector(&mut yd100, h, &dual, 100, None));
        assert!(find_selector_weights(&yd100, h, "").is_empty());
        assert_eq!(find_selector_weights(&yd100, h, "FeintShort"), vec![(0.5, 0.25)]);
        assert_eq!(find_selector_weights(&yd100, h, "FeintLong"), vec![(0.5, 0.25)]);
    }

    #[test]
    fn feat_two_move_feint_iron_knuckle_in_place_and_moblin_club() {
        let Some(mut rf) = romfs() else { return };
        let basic_hash: u32 = murmur3_32(b"BasicAttack", 0);
        for (enemy, at, hold, mode, expected_invokes, expect_selectors) in [
            ("Enemy_IronKnuckle_White", 17i64, 24i64, "sway", 2usize, true),
            ("Enemy_Moblin_Club", 20i64, 24i64, "sway", 1usize, false),
        ] {
            let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(enemy)).unwrap()).unwrap();
            assert!(can_feint_pack(&es), "{enemy}");
            let r: Recipe = make_feint_recipe(
                enemy,
                enemy,
                vec![
                    ("command", J::from("BasicAttack")),
                    ("variation", J::from("Feint")),
                    ("chance", J::Int(30)),
                    ("at", J::Int(at)),
                    ("hold", J::Int(hold)),
                    ("mode", J::from(mode)),
                ],
            );
            let ap: Applied = apply_recipe(&es, &r, &mut rf).unwrap();
            let action_path: &String = ap.own.iter().find(|p| p.ends_with(".action.root.ainb")).unwrap();
            let action_a: Ainb = Ainb::parse(&find_entry(&ap.entries, action_path).unwrap().data).unwrap();
            assert!(audit(&action_a).is_empty(), "{enemy} action audit: {:?}", audit(&action_a));
            assert!(action_a.cmd_root("BasicAttack").is_some());
            assert!(action_a.cmd_root("BasicAttack:Feint").is_some());
            assert!(action_a.find_els(RATE).len() >= 1);
            assert!(action_a.find_els(COUNTER).iter().any(|&i| action_a.prop_f32(i, "BaseFrameTime") == Some(hold as f32)));
            let action_raw: Vec<u8> = action_a.write().unwrap();
            assert_eq!(Ainb::parse(&action_raw).unwrap().write().unwrap(), action_raw);

            let seq_path: &String = ap.own.iter().find(|p| p.contains("LandBattle") && p.ends_with(".actionseq.root.ainb")).unwrap();
            let seq_a: Ainb = Ainb::parse(&find_entry(&ap.entries, seq_path).unwrap().data).unwrap();
            assert!(audit(&seq_a).is_empty(), "{enemy} seq audit: {:?}", audit(&seq_a));
            let feint_invokes: usize = seq_a
                .find_els(INVOKE)
                .into_iter()
                .filter(|&i| seq_a.in_s32(i, "ActionVerb") == Some(112) && seq_a.in_str(i, "ActionVerbVariation") == Some("Feint"))
                .count();
            let normal_invokes: usize = seq_a
                .find_els(INVOKE)
                .into_iter()
                .filter(|&i| seq_a.in_s32(i, "ActionVerb") == Some(112) && seq_a.in_str(i, "ActionVerbVariation") == Some(""))
                .count();
            assert_eq!(feint_invokes, expected_invokes, "{enemy}");
            assert_eq!(normal_invokes, expected_invokes, "{enemy}");
            assert_eq!(seq_a.find_els(DRAW).len(), expected_invokes, "{enemy}");
            let seq_raw: Vec<u8> = seq_a.write().unwrap();
            assert_eq!(Ainb::parse(&seq_raw).unwrap().write().unwrap(), seq_raw);

            if expect_selectors {
                let actor_by: By = By::parse(&find_entry(&ap.entries, &pk::actor_file(enemy)).unwrap().data).unwrap();
                let bsa_ref: &str = actor_by.root.get("Components").and_then(|c| c.get("BSARef")).and_then(Nd::as_str).unwrap();
                let bsa_path: String = resolve_ref(bsa_ref).unwrap();
                assert!(ap.own.contains(&bsa_path), "{enemy} BSAParam not privatized: {bsa_path}");
                let bsa_by: By = By::parse(&find_entry(&ap.entries, &bsa_path).unwrap().data).unwrap();
                let sched_ref: &str = bsa_by.root.get("SchedulerParamPath").and_then(Nd::as_str).unwrap();
                let sched_path: String = resolve_ref(sched_ref).unwrap();
                assert!(ap.own.contains(&sched_path), "{enemy} SchedulerParam not privatized: {sched_path}");
                let sched_by: By = By::parse(&find_entry(&ap.entries, &sched_path).unwrap().data).unwrap();
                let asc_path: String = sched_by
                    .root
                    .get("BrainVerbs")
                    .and_then(Nd::as_arr)
                    .unwrap()
                    .iter()
                    .filter_map(|v| v.get("ActionSeqContainer").and_then(Nd::as_str).and_then(resolve_ref))
                    .find(|p| p.contains("LandBattle"))
                    .unwrap();
                assert!(ap.own.contains(&asc_path), "{enemy} ActionSeqContainer not privatized: {asc_path}");
                let asc_by: By = By::parse(&find_entry(&ap.entries, &asc_path).unwrap().data).unwrap();
                let avcs_paths: Vec<String> = asc_selector_paths(&asc_by);
                assert_eq!(avcs_paths.len(), 2, "{enemy} expected 2 selectors: {avcs_paths:?}");
                for avcs_path in &avcs_paths {
                    assert!(ap.own.contains(avcs_path), "{enemy} selector not privatized: {avcs_path}");
                    let avcs_by: By = By::parse(&find_entry(&ap.entries, avcs_path).unwrap().data).unwrap();
                    let orig_w: Vec<(f32, f32)> = find_selector_weights(&avcs_by, basic_hash, "");
                    let feint_w: Vec<(f32, f32)> = find_selector_weights(&avcs_by, basic_hash, "Feint");
                    assert!(!orig_w.is_empty(), "{enemy} {avcs_path} missing normal BasicAttack");
                    assert_eq!(orig_w.len(), feint_w.len(), "{enemy} {avcs_path} mismatched feint count");
                    for ((ow, _), (fw, _)) in orig_w.iter().zip(feint_w.iter()) {
                        assert!((ow - 0.7).abs() < 1e-5, "{enemy} {avcs_path} normal weight {ow}");
                        assert!((fw - 0.3).abs() < 1e-5, "{enemy} {avcs_path} feint weight {fw}");
                    }
                }
            }
        }
    }

    #[test]
    fn feat_two_move_feint_refuses_bad_variation_and_out_of_range_params() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of("Enemy_IronKnuckle_White")).unwrap()).unwrap();
        let long_var: String = "F".repeat(25);
        for bad in [
            vec![("chance", J::Int(101))],
            vec![("hold", J::Int(0))],
            vec![("at", J::Int(121))],
            vec![("mode", J::from("teleport"))],
            vec![("mode", J::from("slow")), ("hold", J::Int(11))],
            vec![("slow_rate", J::Num(0.05))],
            vec![("slow_rate", J::Num(0.95))],
            vec![("react_on", J::from("bogus"))],
            vec![("variation", J::from(long_var.as_str()))],
            vec![("variation", J::from("Bad\x7f"))],
            vec![("hold_long", J::Int(91))],
            vec![("hold", J::Int(24)), ("hold_long", J::Int(24))],
            vec![("react_frames", J::Int(0))],
            vec![("react_as", J::from("Bad Space"))],
        ] {
            let r: Recipe = make_feint_recipe("Enemy_IronKnuckle_White", "Enemy_IronKnuckle_White", bad);
            assert!(matches!(apply_recipe(&es, &r, &mut rf), Err(Fail::Refused(_))));
        }
    }

    #[test]
    fn feat_pass2_feint_short_long_holds_and_counter_reaction() {
        let Some(mut rf) = romfs() else { return };
        let basic_hash: u32 = murmur3_32(b"BasicAttack", 0);
        for (enemy, at, expected_invokes, expect_selectors) in [
            ("Enemy_IronKnuckle_White", 17i64, 2usize, true),
            ("Enemy_Moblin_Club", 20i64, 1usize, false),
        ] {
            let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(enemy)).unwrap()).unwrap();
            let r: Recipe = make_feint_recipe(
                enemy,
                enemy,
                vec![
                    ("command", J::from("BasicAttack")),
                    ("variation", J::from("Feint")),
                    ("chance", J::Int(30)),
                    ("at", J::Int(at)),
                    ("hold", J::Int(18)),
                    ("hold_long", J::Int(44)),
                    ("mode", J::from("sway")),
                    ("react_as", J::from("GuardShock")),
                    ("react_frames", J::Int(45)),
                ],
            );
            let ap: Applied = apply_recipe(&es, &r, &mut rf).unwrap();
            let action_path: &String = ap.own.iter().find(|p| p.ends_with(".action.root.ainb")).unwrap();
            let action_a: Ainb = Ainb::parse(&find_entry(&ap.entries, action_path).unwrap().data).unwrap();
            assert!(audit(&action_a).is_empty(), "{enemy} action audit: {:?}", audit(&action_a));
            assert!(action_a.cmd_root("BasicAttack:FeintShort").is_some());
            assert!(action_a.cmd_root("BasicAttack:FeintLong").is_some());
            assert!(action_a.cmd_root("BasicAttack:Feint").is_none());
            assert!(action_a.find_els(COUNTER).iter().any(|&i| action_a.prop_f32(i, "BaseFrameTime") == Some(18.0)));
            assert!(action_a.find_els(COUNTER).iter().any(|&i| action_a.prop_f32(i, "BaseFrameTime") == Some(44.0)));
            assert!(action_a.find_els(COUNTER).iter().any(|&i| action_a.prop_f32(i, "BaseFrameTime") == Some(9.0)));
            assert!(action_a.find_els(COUNTER).iter().any(|&i| action_a.prop_f32(i, "BaseFrameTime") == Some(22.0)));
            assert!(action_a.find_els(COUNTER).iter().any(|&i| action_a.prop_f32(i, "BaseFrameTime") == Some(45.0)));
            assert!(
                (0..action_a.els.len())
                    .all(|i| action_a.el_type(i) != SEQUENCE || action_a.prop_bool(i, "IsLoop") != Some(true)),
                "{enemy} sway must be a single non-looping boomerang"
            );
            assert_eq!(action_a.find_els(TRIGGER).len(), 2, "{enemy}");
            assert_eq!(action_a.find_els(DAMAGED).len(), 2, "{enemy}");
            assert_eq!(action_a.find_els(OR).len(), 2, "{enemy}");
            assert_eq!(action_a.find_els(PLAYING).len(), 4, "{enemy}");
            assert!(action_a.find_els(DRAW).is_empty(), "{enemy} must have zero inner RNG");
            let action_raw: Vec<u8> = action_a.write().unwrap();
            assert_eq!(Ainb::parse(&action_raw).unwrap().write().unwrap(), action_raw);

            let seq_path: &String = ap.own.iter().find(|p| p.contains("LandBattle") && p.ends_with(".actionseq.root.ainb")).unwrap();
            let seq_a: Ainb = Ainb::parse(&find_entry(&ap.entries, seq_path).unwrap().data).unwrap();
            assert!(audit(&seq_a).is_empty(), "{enemy} seq audit: {:?}", audit(&seq_a));
            let short_inv: usize = seq_a
                .find_els(INVOKE)
                .into_iter()
                .filter(|&i| seq_a.in_s32(i, "ActionVerb") == Some(112) && seq_a.in_str(i, "ActionVerbVariation") == Some("FeintShort"))
                .count();
            let long_inv: usize = seq_a
                .find_els(INVOKE)
                .into_iter()
                .filter(|&i| seq_a.in_s32(i, "ActionVerb") == Some(112) && seq_a.in_str(i, "ActionVerbVariation") == Some("FeintLong"))
                .count();
            assert_eq!(short_inv, expected_invokes, "{enemy}");
            assert_eq!(long_inv, expected_invokes, "{enemy}");
            assert_eq!(seq_a.find_els(DRAW).len(), expected_invokes * 2, "{enemy}");

            if expect_selectors {
                let avcs_entries: Vec<&Entry> = ap
                    .entries
                    .iter()
                    .filter(|e| ap.own.contains(&e.name) && e.name.starts_with("Game/BSA/ActionVerbContainerSelector/"))
                    .collect();
                assert_eq!(avcs_entries.len(), 2, "{enemy}");
                for avcs_e in avcs_entries {
                    let avcs_by: By = By::parse(&avcs_e.data).unwrap();
                    let ow: Vec<(f32, f32)> = find_selector_weights(&avcs_by, basic_hash, "");
                    let sw: Vec<(f32, f32)> = find_selector_weights(&avcs_by, basic_hash, "FeintShort");
                    let lw: Vec<(f32, f32)> = find_selector_weights(&avcs_by, basic_hash, "FeintLong");
                    assert_eq!(ow.len(), sw.len());
                    assert_eq!(ow.len(), lw.len());
                    assert!((ow[0].0 - 0.7).abs() < 1e-5);
                    assert!((sw[0].0 - 0.15).abs() < 1e-5);
                    assert!((lw[0].0 - 0.15).abs() < 1e-5);
                }
            }
        }
    }

    #[test]
    fn feat_two_move_feint_builds_and_passes_flow_loads_and_inherits() {
        let Some(dir) = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from).filter(|p| p.is_dir()) else {
            return;
        };
        let load: std::path::PathBuf = std::env::temp_dir().join("ootrr-t08-feint-build");
        let _ = std::fs::remove_dir_all(&load);
        std::fs::create_dir_all(&load).unwrap();
        let opts: crate::fight::standalone::BuildEnemiesOpts = crate::fight::standalone::BuildEnemiesOpts {
            enhanced: true,
            extra_behaviors: None,
            strict_behaviors: true,
            actors: vec!["Enemy_C_KnuckleWhite".to_string()],
            host: crate::modpack::Host::Eden,
        };
        let built: crate::fight::standalone::BuiltEnemies =
            crate::fight::standalone::build_enemies(&dir, &load, "t08-feint", &opts).unwrap();
        assert!(built.manifest.actors.contains_key("Enemy_IronKnuckle_White"));
        assert!(built.manifest.actors.contains_key("Enemy_C_KnuckleWhite"));
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let romfs_out: std::path::PathBuf = built.root.join("romfs");
        let basic_hash: u32 = murmur3_32(b"BasicAttack", 0);
        for (actor, tag) in [
            ("Enemy_IronKnuckle_White", "_Ootrr"),
            ("Enemy_C_KnuckleWhite", "KnuckleWhite"),
        ] {
            let z: Vec<u8> = std::fs::read(romfs_out.join(pk::pack_of(actor))).unwrap();
            let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&z).unwrap()).unwrap();
            let ae: &Entry = es.iter().find(|e| e.name.contains(tag) && e.name.ends_with(".action.root.ainb")).unwrap();
            let aa: Ainb = Ainb::parse(&ae.data).unwrap();
            assert!(audit(&aa).is_empty(), "{actor} action audit: {:?}", audit(&aa));
            assert!(aa.cmd_root("BasicAttack:FeintShort").is_some(), "{actor} missing BasicAttack:FeintShort");
            assert!(aa.cmd_root("BasicAttack:FeintLong").is_some(), "{actor} missing BasicAttack:FeintLong");
            let se: &Entry = es.iter().find(|e| e.name.contains(tag) && e.name.contains("LandBattle") && e.name.ends_with(".actionseq.root.ainb")).unwrap();
            let sa: Ainb = Ainb::parse(&se.data).unwrap();
            assert!(audit(&sa).is_empty(), "{actor} seq audit: {:?}", audit(&sa));
            let short_inv: usize = sa
                .find_els(INVOKE)
                .into_iter()
                .filter(|&i| sa.in_s32(i, "ActionVerb") == Some(112) && sa.in_str(i, "ActionVerbVariation") == Some("FeintShort"))
                .count();
            let long_inv: usize = sa
                .find_els(INVOKE)
                .into_iter()
                .filter(|&i| sa.in_s32(i, "ActionVerb") == Some(112) && sa.in_str(i, "ActionVerbVariation") == Some("FeintLong"))
                .count();
            assert_eq!(short_inv, 2, "{actor}");
            assert_eq!(long_inv, 2, "{actor}");
            let avcs_entries: Vec<&Entry> = es
                .iter()
                .filter(|e| e.name.contains(tag) && e.name.starts_with("Game/BSA/ActionVerbContainerSelector/"))
                .collect();
            assert_eq!(avcs_entries.len(), 2, "{actor} expected 2 privatized selectors");
            for avcs_e in avcs_entries {
                let avcs_by: By = By::parse(&avcs_e.data).unwrap();
                assert!(!find_selector_weights(&avcs_by, basic_hash, "FeintShort").is_empty(), "{actor} {} missing FeintShort", avcs_e.name);
                assert!(!find_selector_weights(&avcs_by, basic_hash, "FeintLong").is_empty(), "{actor} {} missing FeintLong", avcs_e.name);
            }
        }
        let flow_res: Option<(crate::staging::Out, crate::flow_extra::analyzed::Added)> =
            crate::flow_extra::analyzed::worked(&mut rf, &romfs_out).unwrap();
        assert!(flow_res.is_none());
        let _ = std::fs::remove_dir_all(&load);
    }

    #[test]
    fn feat_slow_mode_emits_only_positive_rates_and_hit_only_react_omits_swing() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of("Enemy_IronKnuckle_White")).unwrap()).unwrap();
        let r: Recipe = make_feint_recipe(
            "Enemy_IronKnuckle_White",
            "Enemy_IronKnuckle_White",
            vec![
                ("command", J::from("LargeAttack")),
                ("variation", J::from("Feint")),
                ("chance", J::Int(30)),
                ("at", J::Int(20)),
                ("hold", J::Int(36)),
                ("hold_long", J::Int(0)),
                ("mode", J::from("slow")),
                ("slow_rate", J::Num(0.2)),
                ("react_as", J::from("SmallDamageFront")),
                ("react_frames", J::Int(45)),
                ("react_on", J::from("hit")),
            ],
        );
        let ap: Applied = apply_recipe(&es, &r, &mut rf).unwrap();
        let action_path: &String = ap.own.iter().find(|p| p.ends_with(".action.root.ainb")).unwrap();
        let aa: Ainb = Ainb::parse(&find_entry(&ap.entries, action_path).unwrap().data).unwrap();
        assert!(audit(&aa).is_empty(), "action audit: {:?}", audit(&aa));
        assert!(aa.cmd_root("LargeAttack:Feint").is_some());
        let rates: Vec<f32> = aa
            .find_els(RATE)
            .into_iter()
            .filter_map(|i| {
                let x: crate::ainb::Input = aa.input(2, aa.find_in(i, 2, "ASRate")?)?;
                Some(f32::from_le_bytes([x.val[0], x.val[1], x.val[2], x.val[3]]))
            })
            .collect();
        assert_eq!(rates.len(), 3);
        assert!(rates.iter().all(|&v| v > 0.0), "slow mode emitted non-positive rates: {rates:?}");
        assert!(rates.iter().any(|&v| (v - 0.6).abs() < 1e-5));
        assert!(rates.iter().any(|&v| (v - 0.2).abs() < 1e-5));
        assert_eq!(aa.find_els(TRIGGER).len(), 0);
        assert_eq!(aa.find_els(OR).len(), 0);
        assert_eq!(aa.find_els(DAMAGED).len(), 1);
    }

    fn below(a: &Ainb, top: usize) -> BS<usize> {
        input_closure(a, top).into_iter().collect()
    }

    fn move_odds(a: &Ainb, at: usize, p: f32, out: &mut BM<String, f32>) {
        if a.el_name(at) == INVOKE {
            *out.entry(a.in_str(at, "ActionVerbVariation").unwrap().to_string()).or_insert(0.0) += p;
            return;
        }
        let input: usize = usize::try_from(a.input(1, a.find_in(at, 1, "Input").unwrap()).unwrap().src).unwrap();
        let draws: Vec<usize> = below(a, input).into_iter().filter(|&i| a.el_name(i) == DRAW).collect();
        assert_eq!(draws.len(), 1);
        let raw: Vec<u8> = a.input(2, a.find_in(draws[0], 2, "TrueProbability").unwrap()).unwrap().val;
        let yes: f32 = f32::from_le_bytes(raw.try_into().unwrap());
        for g in a.params[at].group(2) {
            let share: f32 = if a.s(g.b) == "True" { yes } else { 1.0 - yes };
            move_odds(a, g.a as usize, p * share, out);
        }
    }

    fn pinned(a: &Ainb, i: usize, name: &str) -> bool {
        let first: usize = a.params[i].pe[2][0] as usize;
        let n: usize = a.params[i].pe[2][1] as usize;
        let word = |g: usize, o: usize| -> u32 { u32::from_le_bytes(a.props[2][g * 12 + o..g * 12 + o + 4].try_into().unwrap()) };
        (first..first + n).any(|g| a.s(word(g, 0)) == name && word(g, 4) == 0)
    }

    #[test]
    fn feat_armos_moveset_gates_the_blackboard_fed_attack_of_its_global_fight_graph() {
        let Some(mut rf) = romfs() else { return };
        const SEQ: &str = "AI/AmosMoveToTarget.actionseq.root.ainb";
        const JUMP_FRAME: f32 = 7.0;
        let global: Vec<Entry> = sarc::parse(&rf.read_zs("Pack/AI.Global.Product.111.pack.zs").unwrap()).unwrap();
        for enemy in ["Enemy_Amos", "Enemy_Amos_AlwaysRespawn"] {
            let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(enemy)).unwrap()).unwrap();
            assert!(!es.iter().any(|e| e.name == SEQ), "{enemy}");
            assert_eq!(seq_graph_paths(&es), vec![SEQ.to_string()], "{enemy}");
            let parsed: Recipe = crate::custom_enemies::shipped_in_place().unwrap().into_iter().find(|r| r.enemy == enemy).unwrap();
            let off: Recipe = crate::fight::recipe::Layers::enhanced(false).resolve(&parsed).unwrap();
            let plain: Applied = apply_recipe(&es, &off, &mut rf).unwrap();
            assert!(!plain.own.iter().any(|p| p.contains("AmosMoveToTarget") || p.contains(".action.root.")), "{enemy} {:?}", plain.own);
            let r: Recipe = crate::fight::recipe::Layers::enhanced(true).resolve(&parsed).unwrap();
            let ap: Applied = apply_recipe(&es, &r, &mut rf).unwrap();

            let actor_by: By = By::parse(&find_entry(&ap.entries, &pk::actor_file(enemy)).unwrap().data).unwrap();
            let bsa: String = actor_by.root.get("Components").and_then(|c| c.get("BSARef")).and_then(Nd::as_str).and_then(resolve_ref).unwrap();
            let sched: String = refd_opt(&ap.entries, &bsa, "SchedulerParamPath").unwrap();
            let sched_by: By = By::parse(&find_entry(&ap.entries, &sched).unwrap().data).unwrap();
            let land: String = sched_by
                .root
                .get("BrainVerbs")
                .and_then(Nd::as_arr)
                .unwrap()
                .iter()
                .filter_map(|v| v.get("ActionSeqContainer").and_then(Nd::as_str).and_then(resolve_ref))
                .find(|p| p.contains(LAND_BATTLE))
                .unwrap();
            assert!(ap.own.contains(&land), "{enemy} {land}");
            let seqs: Vec<String> = seq_graph_paths(std::slice::from_ref(find_entry(&ap.entries, &land).unwrap()));
            assert_eq!(seqs.len(), 1, "{enemy} {seqs:?}");
            assert!(ap.own.contains(&seqs[0]) && seqs[0] != SEQ, "{enemy} {seqs:?}");

            let seq: Ainb = Ainb::parse(&find_entry(&ap.entries, &seqs[0]).unwrap().data).unwrap();
            assert!(audit(&seq).is_empty(), "{enemy} seq audit: {:?}", audit(&seq));
            let vanilla: usize = Ainb::parse(&find_entry(&global, SEQ).unwrap().data).unwrap().expressions();
            assert_eq!(seq.expressions(), vanilla + 4, "{enemy}");
            assert_eq!(seq.exb.as_ref().unwrap()[EXB_COUNT..EXB_COUNT + 4], (seq.expressions() as u32).to_le_bytes(), "{enemy}");
            let live: BS<usize> = below(&seq, seq.cmd_root("Root").unwrap());
            let named: Vec<usize> = live
                .iter()
                .copied()
                .filter(|&i| seq.el_name(i) == INVOKE && seq.in_str(i, "ActionVerbVariation") != Some(""))
                .collect();
            assert_eq!(named.len(), 4, "{enemy}");
            for &i in &named {
                assert_eq!(seq.in_key(i, S32_KIND, "ActionVerb").and_then(|k| seq.s32_key_name(k)), Some("ActionVerb"), "{enemy}");
                let x: crate::ainb::Input = seq.input(STR_KIND, seq.find_in(i, STR_KIND, "ActionVerbVariation").unwrap()).unwrap();
                assert_eq!(x.flags, crate::ainb::build::CONST, "{enemy}");
                let tracked: bool = seq.input(VEC3_KIND, seq.find_in(i, VEC3_KIND, "TargetPos").unwrap()).unwrap().src >= 0;
                assert_eq!(tracked, seq.in_str(i, "ActionVerbVariation") == Some("DoubleSlam"), "{enemy}");
            }
            let checks: Vec<usize> = live
                .iter()
                .copied()
                .filter(|&i| seq.el_name(i) == SAME_S32 && seq.in_s32(i, "S32Base") == Some(112))
                .collect();
            assert_eq!(checks.len(), 3, "{enemy}");
            for i in checks {
                assert_eq!(seq.in_key(i, S32_KIND, "S32").and_then(|k| seq.s32_key_name(k)), Some("ActionVerb"), "{enemy}");
            }
            let mut top: usize = named[0];
            while seq.el_name(seq.parents_of(top)[0].0).is_empty() && seq.el_type(seq.parents_of(top)[0].0) == seq.el_type(seq.parents_of(named[0])[0].0) {
                top = seq.parents_of(top)[0].0;
            }
            let mut odds: BM<String, f32> = BM::new();
            move_odds(&seq, top, 1.0, &mut odds);
            for (var, want) in [("CoilShort", 0.175), ("CoilLong", 0.175), ("DoubleSlam", 0.26), ("SkySlam", 0.195), ("", 0.195)] {
                assert!((odds[var] - want).abs() < 1e-4, "{enemy} {var:?} {odds:?}");
            }

            let action_path: &String = ap.own.iter().find(|p| p.ends_with(".action.root.ainb")).unwrap();
            let act: Ainb = Ainb::parse(&find_entry(&ap.entries, action_path).unwrap().data).unwrap();
            assert!(audit(&act).is_empty(), "{enemy} action audit: {:?}", audit(&act));
            let modules = |cmd: &str| -> Vec<usize> {
                below(&act, act.cmd_root(cmd).unwrap()).into_iter().filter(|&i| act.prop_f32(i, "JumpBaseHeight").is_some()).collect()
            };
            for cmd in ["BasicAttack", "BasicAttack:CoilShort", "BasicAttack:CoilLong", "BasicAttack:DoubleSlam"] {
                assert!(modules(cmd).iter().all(|&i| !pinned(&act, i, "JumpBaseHeight")), "{enemy} {cmd}");
            }
            assert_eq!(modules("BasicAttack:DoubleSlam"), modules("BasicAttack"), "{enemy}");
            let sky: Vec<usize> = modules("BasicAttack:SkySlam");
            assert_eq!(sky.len(), 1, "{enemy}");
            assert_ne!(sky, modules("BasicAttack"), "{enemy}");
            assert_eq!((act.prop_f32(sky[0], "JumpBaseHeight"), act.prop_f32(sky[0], "CurvePlayFrame")), (Some(1.7), Some(34.0)), "{enemy}");
            assert!(pinned(&act, sky[0], "JumpBaseHeight") && pinned(&act, sky[0], "CurvePlayFrame"), "{enemy}");
            for (cmd, hold) in [("BasicAttack:CoilShort", 24.0), ("BasicAttack:CoilLong", 48.0)] {
                let ids: BS<usize> = below(&act, act.cmd_root(cmd).unwrap());
                let times: Vec<f32> = ids.iter().filter(|&&i| act.el_name(i) == COUNTER).map(|&i| act.prop_f32(i, "BaseFrameTime").unwrap()).collect();
                assert!(times.contains(&4.0) && times.contains(&hold) && times.iter().filter(|&&t| t == hold / 2.0).count() == 2, "{enemy} {cmd} {times:?}");
                let rates: Vec<f32> = ids
                    .iter()
                    .filter(|&&i| act.el_name(i) == RATE)
                    .map(|&i| f32::from_le_bytes(act.input(2, act.find_in(i, 2, "ASRate").unwrap()).unwrap().val.try_into().unwrap()))
                    .collect();
                assert_eq!(rates.len(), 2, "{enemy} {cmd}");
                assert_eq!(rates.iter().sum::<f32>(), 0.0, "{enemy} {cmd} {rates:?}");
                assert!(4.0 + rates[0].abs() * hold / 2.0 < JUMP_FRAME, "{enemy} {cmd} {rates:?}");
            }
        }
    }

    #[test]
    fn bug_verb_118_maps_to_dodge_attack_and_armor_rage_uses_has_armor_only_on_rage_row() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of("Enemy_IronKnuckle_White")).unwrap()).unwrap();
        let raw: String = std::fs::read_to_string(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/behaviors/Enemy_IronKnuckle_White.json"),
        )
        .unwrap();
        let parsed: Recipe = crate::fight::recipe::parse(&raw).unwrap();
        let r: Recipe = crate::fight::recipe::Layers::enhanced(true).resolve(&parsed).unwrap();
        let ap: Applied = apply_recipe(&es, &r, &mut rf).unwrap();
        let action_path: &String = ap.own.iter().find(|p| p.ends_with(".action.root.ainb")).unwrap();
        let aa: Ainb = Ainb::parse(&find_entry(&ap.entries, action_path).unwrap().data).unwrap();
        assert!(audit(&aa).is_empty(), "action audit: {:?}", audit(&aa));
        for cmd in [
            "BasicAttack:FeintShort",
            "BasicAttack:FeintLong",
            "LargeAttack:Feint",
            "LargeAttack:Double",
            "LargeAttack:Buried",
            "DodgeAttack:Cleave",
            "BasicAttack:Rage",
        ] {
            assert!(aa.cmd_root(cmd).is_some(), "missing ActionRoot command {cmd}");
        }
        let seq_path: &String = ap
            .own
            .iter()
            .find(|p| p.contains("LandBattle") && p.ends_with(".actionseq.root.ainb"))
            .unwrap();
        let sa: Ainb = Ainb::parse(&find_entry(&ap.entries, seq_path).unwrap().data).unwrap();
        assert!(audit(&sa).is_empty(), "seq audit: {:?}", audit(&sa));
        let mut cleave_118: usize = 0;
        for i in sa.find_els(INVOKE) {
            let v: Option<i32> = sa.in_s32(i, "ActionVerb");
            let var: &str = sa.in_str(i, "ActionVerbVariation").unwrap_or("");
            if v == Some(118) {
                let full: String = if var.is_empty() {
                    "DodgeAttack".to_string()
                } else {
                    format!("DodgeAttack:{var}")
                };
                assert!(aa.cmd_root(&full).is_some(), "118 invoke names missing command {full}");
                if var == "Cleave" {
                    cleave_118 += 1;
                }
            }
            if v == Some(112) {
                assert_ne!(var, "Rage", "conditional Rage must not patch 112 graph invokes");
            }
        }
        assert_eq!(cleave_118, 1);

        let basic_hash: u32 = murmur3_32(b"BasicAttack", 0);
        let avcs_entries: Vec<&Entry> = ap
            .entries
            .iter()
            .filter(|e| ap.own.contains(&e.name) && e.name.starts_with("Game/BSA/ActionVerbContainerSelector/"))
            .collect();
        assert_eq!(avcs_entries.len(), 2);
        for avcs_e in avcs_entries {
            let avcs_by: By = By::parse(&avcs_e.data).unwrap();
            let orig_w: Vec<(f32, f32)> = find_selector_weights(&avcs_by, basic_hash, "");
            let rage_w: Vec<(f32, f32)> = find_selector_weights(&avcs_by, basic_hash, "Rage");
            assert_eq!(orig_w.len(), 1);
            assert_eq!(rage_w.len(), 1);
            assert!(orig_w[0].0 > 0.0);
            assert!(rage_w[0].0 > orig_w[0].0);
            assert_eq!(rage_w[0].1, 0.0);
            let arr: &[Nd] = avcs_by.root.get("ActionVerbContainers").and_then(Nd::as_arr).unwrap();
            for c in arr {
                let is_rage: bool = c.get("ActionList").and_then(Nd::as_arr).is_some_and(|list| {
                    list.iter()
                        .any(|item| item.get("ActionVerbVariation").and_then(Nd::as_str) == Some("Rage"))
                });
                let has_armor_cond: bool = c.get("PickConditions").and_then(Nd::as_arr).is_some_and(|pcs| {
                    pcs.iter().any(|pc| {
                        pc.get("$type").and_then(Nd::as_str) == Some("game__bsa__ActionVerbPickConditionBBBool")
                            && pc.get("BBName").and_then(Nd::as_str) == Some("HasArmor")
                            && matches!(pc.get("BBCondition"), Some(Nd::Bool(false)))
                            && matches!(pc.get("DefineNameHash"), Some(Nd::U32(2_007_522_863)))
                    })
                });
                assert_eq!(has_armor_cond, is_rage, "HasArmor condition mismatch in {}", avcs_e.name);
            }
        }
    }
}
