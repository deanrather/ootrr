use super::combat::{random_bool_node, switch_enter_only};
use super::*;
use crate::ainb::build::{Slot, PTR};
use crate::ainb::graft::{set_root, ENTRY};
use crate::custom_enemies::skull_kid::EXIT_DONOR;

const HOME_VERB: i32 = 16;
const WARP_VERB: i32 = 39;
const RETURN_HOME: &str = "AI/Bokoblin.brain.returntohomeposition.module.ainb";
const VANISH: &str = "AI/SkullKid.action.disappear.module.ainb";
const EXIT_GRAPH: &str = "AI/BabyDodongo.brain.BreakingUp.module.ainb";
const BREAKING_UP_SUFFIX: &str = "_BreakingUp.game__bsa__ActionSeqContainer.bgyml";
const NO_RESULT: &str = "ExecuteGenericSetResultNone";
const MODULE: u8 = 2;
const TERRITORY: &str = "EnemyCommon.SelectorCheckTerritory.module.module";
const LOST_SIGHT: &str = "SelectorBSACurrentActionSeqStatus";
const TIMED_OUT: &str = "SelectorTimeOutForceReturn";
const UPDATER: &str = "SelectorBSABrainVerbUpdater";
const DEATH: &str = "OneShotDeathRequestDeath";
const WARP_HOME: &str = "OneShotWarpToHomeMatrix";
const FADE_IN: &str = "OneShotStartModelAlphaFadeIn";
const BODY: &str = "QueryPhysicsGetMainRigidBody";
const BODY_LAYER: &str = "OneShotPhysicsRigidBodyChangeEnableLayerMask";
const HIT_SENSOR: &str = "OneShotSensorHitToggleTgSensor";
const PLAY_AS: &str = "Wait";
const EVERY_FRAME: &str = "ExecuteEveryFrame";
const STATE: u16 = 500;
const ROLE_AT: usize = 6;
const MAX_WEIGHT: f32 = 100.0;
const MAX_FADE: i32 = 300;

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "skull_kid_leash",
    name: "Skull Kid Leash",
    summary: "When a Skull Kid leaves his territory or loses sight of Link, pick once between walking back and vanishing to his spawn point. He also vanishes there when his way back is blocked.",
    params: &[
        ParamDef { key: "walk_weight", title: "Walk back weight", unit: Unit::None, ty: Type::F32, default: ParamDefault::F32(3.0), tried: Tried::No, choices: &[], note: "Above 0 and up to 100. Chance to walk back, weighed against the vanish weight." },
        ParamDef { key: "warp_weight", title: "Vanish weight", unit: Unit::None, ty: Type::F32, default: ParamDefault::F32(1.0), tried: Tried::No, choices: &[], note: "Above 0 and up to 100. Chance to vanish and appear at the spawn point." },
        ParamDef { key: "fade_in_frames", title: "Fade in", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(15), tried: Tried::No, choices: &[], note: "1 to 300 frames to appear again at the spawn point." },
    ],
    heap_extra: 0x8000,
};

fn only(a: &Ainb, name: &str) -> Res<usize> {
    let hits: Vec<usize> = a.find_els(name);
    let [one] = hits.as_slice() else {
        return Err(E::Msg(format!("skull_kid_leash: expected one {name}, found {}", hits.len())));
    };
    Ok(*one)
}

fn kid(a: &Ainb, el: usize, name: &str) -> Res<usize> {
    a.params[el].group(2).iter().find(|p| a.s(p.b) == name).map(|p| p.a as usize).ok_or_else(|| E::Msg(format!("skull_kid_leash: node {el} has no {name} branch")))
}

fn aim(a: &mut Ainb, el: usize, at: usize, to: usize) -> Res<()> {
    let first: usize = a.params[el].pl[2][1] as usize;
    let plug: &mut Plug = a.params[el].plugs.get_mut(first + at).ok_or(E::Format("skull_kid_leash: branch out of range"))?;
    let old: usize = plug.a as usize;
    plug.a = to as u32;
    a.els[to][ROLE_AT] |= a.els[old][ROLE_AT] & ENTRY;
    Ok(())
}

fn verb_setter(a: &mut Ainb, seed: &str, verb: i32, force: bool) -> Res<usize> {
    let node: Spec<'_> = Spec::node(SK_VERB_SETTER, seed).prop(0, "BrainVerb", verb.to_le_bytes().to_vec()).prop(1, EVERY_FRAME, hook::flag(false));
    let input: &str = "ForceActionSequenceChange";
    a.add_node(&if force { node.constant(1, input, hook::flag(true)) } else { node.idle(1, input, hook::flag(false)) })
}

fn roll(a: &mut Ainb, seed: &str, walk: f32, warp: f32, force: bool) -> Res<usize> {
    let back: usize = verb_setter(a, &format!("{seed} walk"), HOME_VERB, force)?;
    let vanish: usize = verb_setter(a, &format!("{seed} warp"), WARP_VERB, force)?;
    let draw: usize = random_bool_node(a, &format!("{seed} draw"), warp, walk)?;
    switch_enter_only(a, &format!("{seed} pick"), draw, vanish, back)
}

fn leash_battle(a: &mut Ainb, walk: f32, warp: f32) -> Res<()> {
    if a.find_els(SK_VERB_SETTER).into_iter().any(|i| a.prop_s32(i, "BrainVerb") == Some(WARP_VERB)) {
        return Err(E::Format("skull_kid_leash: skull_kid_stay_in_fight has to come first"));
    }
    for (name, branches, force) in [(TERRITORY, &["IsOutOfTerritory"][..], false), (LOST_SIGHT, &["None", "Success", "Failure"][..], true)] {
        let from: usize = only(a, name)?;
        let picked: usize = roll(a, &format!("ootrr-skull-leash#{name}"), walk, warp, force)?;
        for branch in branches {
            kid(a, from, branch)?;
            let at: usize = a.params[from].group(2).iter().position(|p| a.s(p.b) == *branch).ok_or(E::Format("skull_kid_leash: battle branch missing"))?;
            aim(a, from, at, picked)?;
        }
    }
    Ok(())
}

fn warp_when_stuck(a: &mut Ainb) -> Res<()> {
    let timer: usize = only(a, TIMED_OUT)?;
    let give_up: usize = kid(a, timer, "TimeOut")?;
    for branch in ["True", "False"] {
        let setter: usize = kid(a, give_up, branch)?;
        if a.el_name(setter) != SK_VERB_SETTER {
            return Err(E::Format("skull_kid_leash: the blocked way home does not set a brain verb"));
        }
        a.set_prop_s32(setter, "BrainVerb", WARP_VERB)?;
    }
    Ok(())
}

fn restore(a: &mut Ainb, seed: &str, body: usize, class: &str, fade: i32) -> Res<[usize; 3]> {
    let layer: usize = a.add_node(
        &Spec::node(BODY_LAYER, &format!("{seed} layer"))
            .prop(1, EVERY_FRAME, hook::flag(false))
            .constant(0, "LayerEntity", 3i32.to_le_bytes().to_vec())
            .constant(1, "Bool", hook::flag(true))
            .linked_ptr("RigidBodyEntitiy", class, body),
    )?;
    let sensor: usize = a.add_node(&Spec::node(HIT_SENSOR, &format!("{seed} sensor")).prop(1, EVERY_FRAME, hook::flag(false)).constant(1, "IsEnable", hook::flag(true)))?;
    let shown: usize = a.add_node(&Spec::node(FADE_IN, &format!("{seed} fade")).prop(1, EVERY_FRAME, hook::flag(false)).constant(0, "FadeFrame", fade.to_le_bytes().to_vec()))?;
    Ok([layer, sensor, shown])
}

fn vanish_home(a: &mut Ainb, fade: i32) -> Res<()> {
    let body: usize = only(a, BODY)?;
    let off: usize = only(a, BODY_LAYER)?;
    let class: String = a.slots(off)[1].iter().find(|s: &&Slot<'_>| s.k == PTR).map(|s| s.class.to_string()).ok_or(E::Format("skull_kid_leash: the body layer node reads no body"))?;
    let death: usize = only(a, DEATH)?;
    let (steps, last): (usize, usize) = a.parent_of(death)?;
    if a.el_type(steps) != SEQ_TY || a.params[steps].group(2).len() != 3 || last != 2 {
        return Err(E::Format("skull_kid_leash: the vanish does not end in play, message, death"));
    }
    let old: usize = crate::ainb::graft::root(a).ok_or(E::Format("skull_kid_leash: the vanish has no root"))?;
    let play: usize = a.params[steps].group(2)[0].a as usize;
    let mut vanish_kids: Vec<usize> = vec![play];
    vanish_kids.extend(a.params[old].group(2).iter().map(|p| p.a as usize).filter(|&i| i != steps));
    let vanish: usize = a.add_node(&super::feints::timed("ootrr-skull-leash#vanish", &vanish_kids))?;
    let home: usize = a.add_node(&Spec::node(WARP_HOME, "ootrr-skull-leash#home").prop(1, EVERY_FRAME, hook::flag(false)))?;
    let [layer, sensor, shown]: [usize; 3] = restore(a, "ootrr-skull-leash#back", body, &class, fade)?;
    let appear: usize = super::chains::pose(a, "ootrr-skull-leash#appear", fade, PLAY_AS)?;
    aim(a, steps, 0, vanish)?;
    aim(a, steps, 1, home)?;
    aim(a, steps, 2, layer)?;
    let unnamed: u32 = a.pool.add("");
    for (at, step) in [(3, sensor), (4, shown), (5, appear)] {
        a.params[steps].add_plug(2, at, Plug { a: step as u32, b: unnamed, extra: Vec::new() })?;
    }

    let enter: usize = ll_idle(a, "ootrr-skull-leash#enter")?;
    let [layer, sensor, shown]: [usize; 3] = restore(a, "ootrr-skull-leash#leave", body, &class, fade)?;
    let leave: usize = a.add_node(&hook::both("ootrr-skull-leash#restore", layer, sensor).kid(shown, ""))?;
    let state: usize = a.add_node(
        &Spec::composite(STATE, "ootrr-skull-leash#state").prop(0, "ChildStateSyncPolicy", vec![0; 4]).kid(enter, "Enter").kid(steps, "Update").kid(leave, "Leave"),
    )?;
    set_root(a, state)
}

fn finish_on_vanish(es: &[Entry], n: &Names, st: &mut State) -> Result<(), Fail> {
    let old: String = es
        .iter()
        .find(|e| e.name.starts_with("Game/BSA/ActionSeqContainer/") && e.name.ends_with(BREAKING_UP_SUFFIX))
        .map(|e| e.name.clone())
        .ok_or(E::Format("skull_kid_leash: missing BreakingUp ActionSeqContainer"))?;
    let new_path: String = format!("Game/BSA/ActionSeqContainer/{}{BREAKING_UP_SUFFIX}", n.enemy);
    let new: String = st.ensure_byml(es, &old, new_path)?;
    let (_, by): &mut (String, By) = st.bymls.get_mut(&old).ok_or(E::Format("skull_kid_leash: BreakingUp container missing"))?;
    let seqs: &mut Vec<Nd> = by.root.get_mut("ActionSeqs").and_then(Nd::as_arr_mut).ok_or(E::Format("skull_kid_leash: BreakingUp has no ActionSeqs"))?;
    let first: &mut Nd = seqs.first_mut().ok_or(E::Format("skull_kid_leash: BreakingUp ActionSeqs is empty"))?;
    first.set("ContainerSuccessOnSuccess", Nd::Bool(true));
    if let Some(sched) = st.ensure_sched(es, n)?
        && let Some((_, sby)) = st.bymls.get_mut(&sched)
        && let Some(Nd::Arr(verbs)) = sby.root.get_mut("BrainVerbs")
    {
        let old_work: String = pk::work(&old);
        let new_work: String = pk::work(&new);
        for v in verbs {
            if v.get("ActionSeqContainer").and_then(Nd::as_str) == Some(old_work.as_str()) {
                v.set("ActionSeqContainer", Nd::Str(new_work.clone()));
            }
        }
    }
    Ok(())
}

fn leave_when_done(a: &mut Ainb, module: &str) -> Res<()> {
    let updater: usize = only(a, UPDATER)?;
    let verb: [u8; 4] = WARP_VERB.to_le_bytes();
    let idle: usize = a.params[updater].group(2).iter().find(|p| p.extra.get(4..8) == Some(&verb[..])).map(|p| p.a as usize).ok_or(E::Format("skull_kid_leash: the brain has no vanish branch"))?;
    if a.el_name(idle) != NO_RESULT || a.parents_of(idle).len() != 1 {
        return Err(E::Format("skull_kid_leash: the vanish branch is not a lone empty node"));
    }
    rename(a, idle, stem(module));
    a.els[idle][ROLE_AT] |= MODULE | ENTRY;
    super::poe::add_modc(a, file(module))
}

pub(super) fn apply(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let refuse = |why: String| -> Refusal { Refusal::new(Kind::BadValue, format!("{}: {why}", n.enemy)).at_change(at).at_card(CARD.id) };
    let walk: f32 = param_f32(&CARD, values, "walk_weight", at)?;
    let warp: f32 = param_f32(&CARD, values, "warp_weight", at)?;
    let fade: i32 = param_s32(&CARD, values, "fade_in_frames", at)?;
    for (key, v) in [("walk_weight", walk), ("warp_weight", warp)] {
        if v <= 0.0 || v > MAX_WEIGHT {
            return Err(refuse(format!("{key} needs to be above 0 and up to {MAX_WEIGHT}, not {v}")).into());
        }
    }
    if !(1..=MAX_FADE).contains(&fade) {
        return Err(refuse(format!("fade_in_frames needs to be 1 to {MAX_FADE}, not {fade}")).into());
    }
    let brain: String = resolve_graph(es, n, &Graph::Brain(None)).map_err(|f| match f {
        Fail::Refused(r) => Fail::Refused(r.at_change(at).at_card(CARD.id)),
        other => other,
    })?;
    let donor_pack: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(EXIT_DONOR))?)?;
    let donor: &Entry = find_entry(&donor_pack, EXIT_GRAPH)?;
    let exit: String = n.ainb_new(EXIT_GRAPH);
    st.add_peer(donor.name.clone(), donor.data.len());
    st.ainbs.insert(EXIT_GRAPH.to_string(), (exit.clone(), Ainb::parse(&donor.data)?));
    finish_on_vanish(es, n, st)?;
    for path in [brain.as_str(), SK_BRAIN_BATTLE, RETURN_HOME, VANISH] {
        let new: String = ensure_global_or_pack_ainb(es, rf, n, st, path, CARD.id)?;
        let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(path).ok_or(E::Format("skull_kid_leash: graph missing"))?;
        match path {
            SK_BRAIN_BATTLE => leash_battle(a, walk, warp)?,
            RETURN_HOME => warp_when_stuck(a)?,
            VANISH => vanish_home(a, fade)?,
            _ => leave_when_done(a, &exit)?,
        }
        st.repoint_ainb(es, n, path, &new, &mut BS::new())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::custom_enemies::skull_kid;
    use crate::fight::apply::{apply as apply_recipe, Applied};
    use crate::fight::recipe::{parse, Layers};
    use crate::rsizetable::{self, Rst};
    use crate::staging::Out;

    const DRAW: &str = "QueryGenericGetRandomBool";
    const PLAY: &str = "Common.ExecuteStopAndPlayAS.module";
    const DISAPPEAR: &str = "Disappear";

    fn romfs() -> Option<Romfs> {
        let dir: PB = ootrr_game::test_romfs::path();
        if !dir.join("Pack").is_dir() {
            return None;
        }
        Romfs::open(&dir).ok()
    }

    fn pack(rf: &mut Romfs, actor: &str) -> Vec<Entry> {
        sarc::parse(&rf.read_zs(&pk::pack_of(actor)).unwrap()).unwrap()
    }

    fn graph(es: &[Entry], path: &str) -> Ainb {
        Ainb::parse(&find_entry(es, path).unwrap().data).unwrap()
    }

    fn slot(es: &[Entry], key: &str) -> String {
        let bsa: String = refd_opt(es, &pk::actor_file(skull_kid::CLASS), "Components/BSARef").unwrap();
        let y: By = By::parse(&find_entry(es, &bsa).unwrap().data).unwrap();
        let ain: String = y.root.get(key).and_then(Nd::as_str).unwrap().to_string();
        format!("AI/{}b", ain.rsplit('/').next().unwrap())
    }

    fn child_file(parent: &Ainb, ending: &str) -> String {
        let hits: Vec<&str> = files(parent).into_iter().filter(|f| f.ends_with(ending)).collect();
        assert_eq!(hits.len(), 1, "{ending}: {hits:?}");
        assert!(hits[0].contains("C_SkullKid"), "{} is not his own copy", hits[0]);
        assert_eq!(parent.find_els(hits[0].strip_suffix(".ainb").unwrap()).len(), 1, "{}", hits[0]);
        format!("AI/{}", hits[0])
    }

    fn enum_kid(a: &Ainb, el: usize, value: i32) -> usize {
        a.params[el].group(2).iter().find(|p| p.extra[4..8] == value.to_le_bytes()).unwrap().a as usize
    }

    fn assert_same_shape(a: &Ainb, i: usize, v: &Ainb, j: usize) {
        let row = |s: &Slot<'_>| -> (usize, String, String) { (s.k, s.name.to_string(), s.class.to_string()) };
        assert_eq!(a.el_type(i), v.el_type(j));
        assert_eq!(a.el_name(i), v.el_name(j));
        assert_eq!(a.role(i) & !ENTRY, v.role(j) & !ENTRY);
        for part in 0..3 {
            let ours: Vec<(usize, String, String)> = a.slots(i)[part].iter().map(row).collect();
            let game: Vec<(usize, String, String)> = v.slots(j)[part].iter().map(row).collect();
            assert_eq!(ours, game, "{} part {part}", a.el_name(i));
        }
    }

    fn assert_queries(a: &Ainb) {
        for i in 0..a.els.len() {
            let mut read: Vec<u16> = a.queries_read(i);
            let mut listed: Vec<u16> = a.queries_listed(i);
            read.sort_unstable();
            read.dedup();
            listed.sort_unstable();
            listed.dedup();
            assert_eq!(read, listed, "node {i} {}", a.el_name(i));
        }
    }

    fn assert_roll(a: &Ainb, pick: usize, force: bool, leever: &Ainb) {
        assert_eq!(a.el_type(pick), BOOL_SEL_TY);
        assert_eq!(a.prop_s32(pick, "CalculateTiming"), Some(1));
        let g: usize = a.find_in(pick, 1, "Input").unwrap();
        let draw: usize = a.input(1, g).unwrap().src as usize;
        assert_same_shape(a, draw, leever, leever.find_els(DRAW)[0]);
        for (key, want) in [("FalseProbability", 3.0f32), ("TrueProbability", 1.0f32)] {
            let g: usize = a.find_in(draw, 2, key).unwrap();
            assert_eq!(a.input(2, g).unwrap().val, want.to_le_bytes().to_vec(), "{key}");
        }
        for (branch, verb) in [("False", HOME_VERB), ("True", WARP_VERB)] {
            let setter: usize = kid(a, pick, branch).unwrap();
            assert_eq!(a.el_name(setter), SK_VERB_SETTER);
            assert_eq!(a.prop_s32(setter, "BrainVerb"), Some(verb), "{branch}");
            let g: usize = a.find_in(setter, 1, "ForceActionSequenceChange").unwrap();
            assert_eq!(a.input(1, g).unwrap().val, hook::flag(force));
        }
    }

    fn assert_battle(a: &Ainb, leever: &Ainb) {
        assert_roll(a, kid(a, only(a, TERRITORY).unwrap(), "IsOutOfTerritory").unwrap(), false, leever);
        let lost: usize = only(a, LOST_SIGHT).unwrap();
        let pick: usize = kid(a, lost, "None").unwrap();
        assert_roll(a, pick, true, leever);
        assert_eq!(kid(a, lost, "Success").unwrap(), pick);
        assert_eq!(kid(a, lost, "Failure").unwrap(), pick);
        assert_eq!(a.el_name(kid(a, lost, "Busy").unwrap()), "ExecuteGenericSetResultBusy");
        let warps: usize = a.find_els(SK_VERB_SETTER).into_iter().filter(|&i| a.prop_s32(i, "BrainVerb") == Some(WARP_VERB)).count();
        assert_eq!(warps, 2);
        for i in [22, 30] {
            assert_eq!(a.el_name(i), SK_VERB_SETTER);
            assert!(!live(a).contains(&i), "node {i} still runs");
            assert_ne!(a.role(i) & ENTRY, 0);
        }
        for i in [kid(a, only(a, TERRITORY).unwrap(), "IsOutOfTerritory").unwrap(), pick] {
            assert_ne!(a.role(i) & ENTRY, 0);
        }
        for i in [4, 10] {
            assert_eq!(a.el_name(i), SK_VERB_SETTER);
            assert_eq!(a.prop_s32(i, "BrainVerb"), Some(12), "node {i}");
        }
    }

    fn assert_stuck(a: &Ainb) {
        let give_up: usize = kid(a, only(a, TIMED_OUT).unwrap(), "TimeOut").unwrap();
        for i in [kid(a, give_up, "True").unwrap(), kid(a, give_up, "False").unwrap()] {
            assert_eq!(a.prop_s32(i, "BrainVerb"), Some(WARP_VERB));
            let flags: Vec<u32> = a.slots(i)[0].iter().map(|s| s.flags).collect();
            assert!(flags.iter().all(|&f| f == 0), "{flags:?}");
        }
        assert_eq!(a.parents_of(give_up).len(), 3);
        let status: usize = a.params[kid(a, only(a, TIMED_OUT).unwrap(), "Normal").unwrap()].group(2).iter().find(|p| p.extra[4..8] == 3i32.to_le_bytes()).unwrap().a as usize;
        assert_eq!(status, give_up);
    }

    fn assert_vanish(a: &Ainb, vanilla: &Ainb, dodongo: &Ainb, stinger: &Ainb) {
        assert!(a.find_els("OneShotNaviRequestBallonMessage").into_iter().all(|i| !live(a).contains(&i)));
        assert!(!live(a).contains(&only(a, DEATH).unwrap()));
        let root: usize = crate::ainb::graft::root(a).unwrap();
        assert_eq!(a.el_type(root), STATE);
        let steps: usize = a.parent_of(only(a, WARP_HOME).unwrap()).unwrap().0;
        assert_eq!(kid(a, root, "Update").unwrap(), steps);
        assert_eq!(a.el_type(steps), SEQ_TY);
        let run: Vec<usize> = a.params[steps].group(2).iter().map(|p| p.a as usize).collect();
        assert_eq!(run.len(), 6);
        let vanish: usize = run[0];
        assert_eq!(a.prop_s32(vanish, "EndPolicy"), Some(0));
        assert_eq!(a.prop_s32(vanish, "ResultPolicy"), Some(1));
        let vkids: Vec<usize> = a.params[vanish].group(2).iter().map(|p| p.a as usize).collect();
        assert_eq!(vkids.len(), 4);
        assert_eq!(a.el_name(vkids[0]), PLAY);
        assert_eq!(a.prop_str(vkids[0], "ASCommand"), Some(DISAPPEAR));
        assert_eq!(a.prop_bool(vkids[0], "BusyUntilFinish"), Some(true));
        let names: Vec<&str> = run[1..5].iter().map(|&i| a.el_name(i)).collect();
        assert_eq!(names, [WARP_HOME, BODY_LAYER, HIT_SENSOR, FADE_IN]);
        let appear: usize = run[5];
        assert_eq!(a.prop_s32(appear, "ResultPolicy"), Some(1));
        let akids: Vec<&str> = a.params[appear].group(2).iter().map(|p| a.el_name(p.a as usize)).collect();
        assert_eq!(akids, ["ExecuteGenericCounter", "ExecuteASPlay"]);
        assert_same_shape(a, run[1], dodongo, only(dodongo, WARP_HOME).unwrap());
        assert_same_shape(a, run[4], stinger, only(stinger, FADE_IN).unwrap());
        let leave: Vec<usize> = a.params[kid(a, root, "Leave").unwrap()].group(2).iter().map(|p| p.a as usize).collect();
        assert_eq!(leave.len(), 3);
        for back in [&run[2..5], &leave[..]] {
            assert_same_shape(a, back[0], vanilla, only(vanilla, BODY_LAYER).unwrap());
            assert_same_shape(a, back[1], vanilla, only(vanilla, HIT_SENSOR).unwrap());
            assert_eq!(a.in_s32(back[0], "LayerEntity"), vanilla.in_s32(only(vanilla, BODY_LAYER).unwrap(), "LayerEntity"));
            for (i, key) in [(back[0], "Bool"), (back[1], "IsEnable")] {
                assert_eq!(a.input(1, a.find_in(i, 1, key).unwrap()).unwrap().val, hook::flag(true));
            }
            let body: usize = a.input_ids(back[0], PTR)[0];
            assert_eq!(a.input(PTR, body).unwrap().src as usize, only(a, BODY).unwrap());
            assert_eq!(a.in_s32(back[2], "FadeFrame"), Some(15));
        }
    }

    fn live(a: &Ainb) -> BS<usize> {
        let mut seen: BS<usize> = BS::new();
        let mut todo: Vec<usize> = vec![crate::ainb::graft::root(a).unwrap()];
        while let Some(i) = todo.pop() {
            if seen.insert(i) {
                todo.extend(a.params[i].group(2).iter().map(|p| p.a as usize));
            }
        }
        seen
    }

    fn assert_exit(a: &Ainb, vanilla: &Ainb, dodongo: &Ainb) {
        let plugs = |x: &Ainb, i: usize| -> Vec<(u32, Vec<u8>)> { x.params[i].plugs.iter().map(|p| (p.a, p.extra.clone())).collect() };
        assert_eq!(a.els.len(), vanilla.els.len());
        for i in 0..a.els.len() {
            assert_eq!(plugs(a, i), plugs(vanilla, i), "node {i}");
        }
        let exit: usize = enum_kid(a, only(a, UPDATER).unwrap(), WARP_VERB);
        assert_eq!(vanilla.el_name(exit), NO_RESULT);
        assert!(live(a).contains(&exit));
        let game: usize = enum_kid(dodongo, only(dodongo, UPDATER).unwrap(), WARP_VERB);
        assert_eq!(dodongo.el_name(game), stem(EXIT_GRAPH));
        assert_eq!(a.role(exit), dodongo.role(game));
        assert_eq!(a.el_type(exit), dodongo.el_type(game));
        for (ours, theirs) in a.slots(exit).iter().zip(dodongo.slots(game).iter()) {
            assert!(ours.is_empty() && theirs.is_empty());
        }
        for i in (0..a.els.len()).filter(|&i| i != exit) {
            assert_eq!(a.role(i), vanilla.role(i), "node {i}");
        }
        assert_eq!(files(a).len(), files(vanilla).len() + 1);
        assert!(a.find_els(LL_SET_TEXT).is_empty());
    }

    fn assert_exit_module(a: &Ainb, donor: &Ainb) {
        assert_eq!(a.els.len(), donor.els.len());
        for i in 0..a.els.len() {
            assert_same_shape(a, i, donor, i);
            assert_eq!(a.role(i), donor.role(i));
        }
        let pick: usize = crate::ainb::graft::root(a).unwrap();
        for done in [2, 3] {
            assert_eq!(a.el_name(enum_kid(a, pick, done)), "EnemyCommon.SelectIdleBrainVerb.module");
        }
        assert_eq!(a.el_name(enum_kid(a, pick, 0)), LL_IDLE);
        assert_eq!(files(a), files(donor));
    }

    #[test]
    fn feat_custom_skull_kid_walks_back_or_vanishes_home_and_then_fights_on() {
        let Some(mut rf) = romfs() else { return };
        let mut rst: Rst = rsizetable::load(&mut rf).unwrap();
        let vanilla: Vec<Entry> = pack(&mut rf, skull_kid::BASE);
        let dodongo: Vec<Entry> = pack(&mut rf, EXIT_DONOR);
        let leever: Ainb = graph(&pack(&mut rf, "Enemy_Leever_Big"), "AI/Leever_Big.action.Run.module.ainb");
        let stinger: Ainb = graph(&pack(&mut rf, "Enemy_Stinger"), "AI/Enemy_Stinger.action.appear.module.ainb");
        for enhanced in [false, true] {
            let made: pk::Made = skull_kid::stage_with(&mut rf, &|_| None, &rst, &Layers::enhanced(enhanced)).unwrap();
            assert!(made.grown.is_empty(), "{:?}", made.grown);
            let out: &Out = made.outs.iter().find(|o| o.path == pk::pack_of(skull_kid::CLASS)).unwrap();
            let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&out.z).unwrap()).unwrap();
            let brain: Ainb = graph(&es, &slot(&es, "BrainAinPath"));
            let action: Ainb = graph(&es, &slot(&es, "ActionSlotMainAin"));
            let battle: Ainb = graph(&es, &child_file(&brain, ".brain.landbattle.module.ainb"));
            let home: Ainb = graph(&es, &child_file(&brain, ".brain.returntohomeposition.module.ainb"));
            let vanish: Ainb = graph(&es, &child_file(&action, ".action.disappear.module.ainb"));
            assert_battle(&battle, &leever);
            assert_stuck(&home);
            assert_vanish(&vanish, &graph(&vanilla, VANISH), &graph(&dodongo, "AI/BabyDodongo.action.dive.module.ainb"), &stinger);
            let exit: Ainb = graph(&es, &child_file(&brain, ".brain.BreakingUp.module.ainb"));
            assert_exit(&brain, &graph(&vanilla, "AI/Enemy_SkullKid.brain.root.ainb"), &graph(&dodongo, "AI/Enemy_BabyDodongo.brain.root.ainb"));
            assert_exit_module(&exit, &graph(&dodongo, EXIT_GRAPH));
            let bu_path: String = format!("Game/BSA/ActionSeqContainer/{}{BREAKING_UP_SUFFIX}", skull_kid::CLASS);
            let bu: By = By::parse(&find_entry(&es, &bu_path).unwrap().data).unwrap();
            let seqs: &[Nd] = bu.root.get("ActionSeqs").and_then(Nd::as_arr).unwrap();
            assert_eq!(seqs[0].get("ContainerSuccessOnSuccess"), Some(&Nd::Bool(true)));
            for a in [&brain, &battle, &home, &vanish, &exit] {
                assert_queries(a);
            }
            for e in &es {
                assert!(e.name.len() <= 159, "{}", e.name);
                if e.name.ends_with(".ainb") {
                    let a: Ainb = Ainb::parse(&e.data).unwrap();
                    assert!(audit(&a).is_empty(), "{}: {:?}", e.name, audit(&a));
                }
                match vanilla.iter().find(|v| v.name == e.name) {
                    Some(v) => assert_eq!(v.data, e.data, "{}", e.name),
                    None => assert!(made.sizes.iter().any(|(p, _)| *p == e.name), "{} has no size", e.name),
                }
            }
            pk::sized(&mut rf, &mut rst, &made).unwrap();
            for (path, size) in &made.sizes {
                assert_eq!(rst.get(path), Some(*size), "{path}");
            }
        }
    }

    #[test]
    fn feat_vanish_exit_matches_a_vanilla_enemy_with_the_same_container_mode() {
        let Some(mut rf) = romfs() else { return };
        let modes: Vec<Nd> = [skull_kid::BASE, EXIT_DONOR]
            .into_iter()
            .map(|who| {
                let es: Vec<Entry> = pack(&mut rf, who);
                let y: By = By::parse(&find_entry(&es, &format!("Game/BSA/ActionSeqContainer/{who}_BreakingUp.game__bsa__ActionSeqContainer.bgyml")).unwrap().data).unwrap();
                y.root.get("ExecuteMode").cloned().unwrap()
            })
            .collect();
        assert_eq!(modes[0], modes[1]);
    }

    #[test]
    fn feat_skull_kid_leash_refuses_bad_values_and_the_wrong_order() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack(&mut rf, skull_kid::BASE);
        for values in [r#"{"walk_weight":0}"#, r#"{"warp_weight":100.5}"#, r#"{"fade_in_frames":0}"#, "{}"] {
            let raw: String =
                format!(r#"{{"format":2,"enemy":"{}","base":"{}","changes":[{{"op":"behavior","id":"x","card":"skull_kid_leash","values":{values}}}]}}"#, skull_kid::CLASS, skull_kid::BASE);
            let out: Result<Applied, Fail> = apply_recipe(&es, &parse(&raw).unwrap(), &mut rf);
            match values {
                "{}" => assert!(out.is_err(), "the wrong order was accepted"),
                _ => assert!(matches!(out, Err(Fail::Refused(ref x)) if x.kind == Kind::BadValue), "{values} was not refused"),
            }
        }
    }
}
