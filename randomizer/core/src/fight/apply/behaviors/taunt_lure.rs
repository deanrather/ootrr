use super::chains::{module_calls, private_module_step};
use super::feints::{build_draw, counter, distance_condition, fight_graphs, matching_invokes, run_of, sticky_switch, timed, verb_id};
use super::flight::copy_module;
use super::selector_row::{action, append_row, row, sight_condition};
use super::skulltula::target_distance;
use super::*;
use crate::ainb::graft::{add_command, copy_sharing_sources, valid_command_name};

const LURE: &str = "TauntLure";
const HOLD_VERB: &str = "Wait";
const RUN_VERB: &str = "Run";
const RUN_VARIATION: &str = "Straight";
const TWO_RANGE: &str = "SelectorTwoRange";
const OUTSIDE: &str = "OutsideRange";
const IDLE_LEAD: &str = "SelectorGenericFrameCounter";
const AT_MOST: &str = "QueryMathLessOrEqualF32";
const AND: &str = "QueryLogicalConjunction";
const SUCCESS: &str = "ExecuteGenericSetResultSuccess";
const MAX_WEIGHT: f32 = 100.0;

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "taunt_lure",
    name: "Taunt Lure",
    summary: "Stop at mid range and taunt the target for a bounded time instead of always chasing, so the target has to come to the enemy.",
    params: &[
        ParamDef { key: "route", title: "Route", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("selector"), tried: Tried::No, choices: &[ParamDefault::Str("selector"), ParamDefault::Str("chase")], note: "selector adds a weighted action to an ActionVerbContainerSelector. chase puts the taunt before the far-range Run:Straight in LandBattle." },
        ParamDef { key: "selector", title: "Selector", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Required on the selector route. End of the selector's file name, for example LandBattle or RangeKeepMove." },
        ParamDef { key: "command", title: "Taunt command", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Required. ActionRoot command that plays the taunt, for example Uproar or Provoke." },
        ParamDef { key: "min_dist", title: "Minimum distance", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(5.0), tried: Tried::No, choices: &[], note: "The taunt starts beyond this distance and breaks off inside it. 0 for no minimum." },
        ParamDef { key: "max_dist", title: "Maximum distance", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(18.0), tried: Tried::No, choices: &[], note: "Above the minimum distance." },
        ParamDef { key: "chance", title: "Taunt chance", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(35), tried: Tried::No, choices: &[], note: "1 to 100, rolled once per chase on the chase route." },
        ParamDef { key: "weight", title: "Weight", unit: Unit::None, ty: Type::F32, default: ParamDefault::F32(2.0), tried: Tried::No, choices: &[], note: "Above 0 and up to 100, against the other rows on the selector route." },
        ParamDef { key: "taunt_frames", title: "Taunt length", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(90), tried: Tried::No, choices: &[], note: "Above 0. The taunt always ends after this many frames." },
        ParamDef { key: "hold_frames", title: "Hold after taunt", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(45), tried: Tried::No, choices: &[], note: "0 to skip. Frames to stand and wait after the taunt on the selector route." },
    ],
    heap_extra: 0x8000,
};

struct Lure {
    command: String,
    min_dist: f32,
    max_dist: f32,
    chance: i32,
    frames: i32,
}

fn capped_command(a: &mut Ainb, name: &str, root: usize, frames: i32, seed: &str) -> Res<()> {
    let timer: usize = a.add_node(&counter(&format!("{seed} {name} timer"), frames as f32))?;
    let wrapped: usize = a.add_node(&timed(&format!("{seed} {name} cap"), &[timer, root]))?;
    add_command(a, name, wrapped, &format!("{seed} {name} command"))?;
    Ok(())
}

fn drop_idle_lead(a: &mut Ainb) -> Res<bool> {
    let leads: Vec<usize> = a.find_els(IDLE_LEAD);
    let &[lead] = leads.as_slice() else {
        return Ok(false);
    };
    a.pin_prop_f32(lead, "CountFrames", 1.0)?;
    a.pin_prop_f32(lead, "RandomAddCountFrames", 0.0)?;
    Ok(true)
}

fn far_runs(a: &Ainb, verb: i32) -> Vec<usize> {
    let mut open: Vec<usize> = a
        .find_els(TWO_RANGE)
        .into_iter()
        .flat_map(|i| a.params[i].group(2).iter().filter(|p| a.s(p.b) == OUTSIDE).map(|p| p.a as usize))
        .collect();
    let mut seen: BS<usize> = BS::new();
    while let Some(i) = open.pop() {
        if i < a.els.len() && seen.insert(i) {
            open.extend(a.params[i].group(2).iter().map(|p| p.a as usize));
        }
    }
    let mut runs: Vec<usize> = matching_invokes(a, verb, RUN_VARIATION);
    runs.retain(|i| seen.contains(i));
    runs
}

fn both_true(a: &mut Ainb, seed: &str, first: usize, second: usize) -> Res<usize> {
    a.add_node(&Spec::query(AND, seed).linked(1, "ValueA", first, 0).linked(1, "ValueB", second, 0).out(1, "Result"))
}

fn taunt_before_run(a: &mut Ainb, run: usize, verb: i32, lure: &Lure, seed: &str) -> Res<()> {
    let parents: Vec<(usize, usize)> = a.parents_of(run);
    let taunt: usize = copy_sharing_sources(a, run, &format!("{seed} taunt"))?;
    a.force_s32(taunt, "ActionVerb", verb)?;
    a.force_str_const(taunt, "ActionVerbVariation", LURE)?;
    let (_, dist): (usize, usize) = target_distance(a, seed)?;
    let far: usize = a.add_node(
        &Spec::query(AT_MOST, &format!("{seed} beyond minimum"))
            .constant(2, "F32", lure.min_dist.to_le_bytes().to_vec())
            .linked(2, "F32Base", dist, 0)
            .out(1, "Bool"),
    )?;
    let near: usize = a.add_node(
        &Spec::query(AT_MOST, &format!("{seed} within maximum"))
            .linked(2, "F32", dist, 0)
            .constant(2, "F32Base", lure.max_dist.to_le_bytes().to_vec())
            .out(1, "Bool"),
    )?;
    let ranged: usize = both_true(a, &format!("{seed} in range"), far, near)?;
    let roll: usize = a.add_node(&build_draw(&format!("{seed} roll"), lure.chance))?;
    let start: usize = both_true(a, &format!("{seed} start"), ranged, roll)?;
    let broken: usize = a.add_node(&Spec::node(SUCCESS, &format!("{seed} break off")))?;
    let live: usize = a.add_node(&hook::switch(&format!("{seed} live range"), ranged, taunt, broken))?;
    let skip: usize = a.add_node(&Spec::node(SUCCESS, &format!("{seed} skip")))?;
    let gate: usize = sticky_switch(a, &format!("{seed} gate"), start, live, skip)?;
    let steps_seed: String = format!("{seed} taunt then run");
    let mut steps: Spec = run_of(&steps_seed, &[gate, run], false);
    for x in steps.props.iter_mut().filter(|x| x.1 == "IsUpdateNextInFrame") {
        x.2 = hook::flag(true);
    }
    let steps: usize = a.add_node(&steps)?;
    for (parent, plug) in parents {
        a.params[parent].plugs[plug].a = steps as u32;
    }
    Ok(())
}

fn chase(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, verb: i32, lure: &Lure, seed: &str) -> Result<usize, Fail> {
    let run_verb: i32 = verb_id(RUN_VERB).ok_or(E::Format("taunt_lure: no run verb"))?;
    let mut hits: usize = 0;
    for path in fight_graphs(es, n, st) {
        let dst: String = ensure_global_or_pack_ainb(es, rf, n, st, &path, CARD.id)?;
        let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&path).ok_or(E::Format("taunt_lure: missing LandBattle graph"))?;
        let runs: Vec<usize> = far_runs(a, run_verb);
        for (i, run) in runs.iter().enumerate() {
            taunt_before_run(a, *run, verb, lure, &format!("{seed} chase {i}"))?;
        }
        if !runs.is_empty() {
            st.repoint_ainb(es, n, &path, &dst, &mut BS::new())?;
            hits += runs.len();
        }
    }
    Ok(hits)
}

pub(super) fn apply(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let refuse = |why: String| -> Refusal { Refusal::new(Kind::BadValue, format!("{}: {why}", n.enemy)).at_change(at).at_card(CARD.id) };
    let route: String = param_str(&CARD, values, "route", at)?;
    let selector: String = param_str(&CARD, values, "selector", at)?;
    let weight: f32 = param_f32(&CARD, values, "weight", at)?;
    let hold: i32 = param_s32(&CARD, values, "hold_frames", at)?;
    let lure: Lure = Lure {
        command: param_str(&CARD, values, "command", at)?,
        min_dist: param_f32(&CARD, values, "min_dist", at)?,
        max_dist: param_f32(&CARD, values, "max_dist", at)?,
        chance: param_s32(&CARD, values, "chance", at)?,
        frames: param_s32(&CARD, values, "taunt_frames", at)?,
    };
    let chases: bool = match route.as_str() {
        "chase" => true,
        "selector" => false,
        _ => return Err(refuse(format!("unknown route {route:?}: use selector or chase")).into()),
    };
    if !chases && selector.is_empty() {
        return Err(refuse("the selector route needs a selector".into()).into());
    }
    if lure.min_dist < 0.0 || lure.min_dist >= lure.max_dist {
        return Err(refuse(format!("min_dist {} needs to be 0 or more and below max_dist {}", lure.min_dist, lure.max_dist)).into());
    }
    if !(1..=100).contains(&lure.chance) {
        return Err(refuse(format!("chance needs 1 to 100, not {}", lure.chance)).into());
    }
    if weight <= 0.0 || weight > MAX_WEIGHT {
        return Err(refuse(format!("weight needs to be above 0 and up to {MAX_WEIGHT}, not {weight}")).into());
    }
    if lure.frames <= 0 || hold < 0 {
        return Err(refuse(format!("taunt_frames {} needs to be above 0 and hold_frames {hold} 0 or more", lure.frames)).into());
    }
    let verb: &str = lure.command.split(':').next().unwrap_or_default();
    let taunt: String = format!("{verb}:{LURE}");
    let wait: String = if verb == HOLD_VERB { format!("{taunt}Hold") } else { format!("{HOLD_VERB}:{LURE}") };
    if !valid_command_name(&taunt) {
        return Err(refuse(format!("invalid command {:?}", lure.command)).into());
    }
    let seed: String = format!("{} taunt_lure {at}", n.enemy);
    let (path, _): (String, String) = ensure_bsa_slot_ainb(es, rf, n, st, "ActionSlotMainAin", at, CARD.id)?;
    let (_, a): &(String, Ainb) = st.ainbs.get(&path).ok_or(E::Format("Missing action root graph"))?;
    let root: usize = a.cmd_root(&lure.command).ok_or_else(|| refuse(format!("no {:?} action", lure.command)))?;
    if a.cmd_root(&taunt).is_some() {
        return Err(refuse(format!("{taunt} already exists in ActionRoot")).into());
    }
    let called: Option<String> = match module_calls(a, root).as_slice() {
        [call] => Some(a.el_name(*call).to_string()),
        _ => None,
    };
    let prompt: Option<String> = match called {
        Some(module) => copy_module(es, rf, n, st, &module, LURE, drop_idle_lead)?,
        None => None,
    };
    let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&path).ok_or(E::Format("Missing action root graph"))?;
    let body: usize = match prompt {
        Some(module) => private_module_step(a, root, &[], &format!("{seed} prompt"), &module)?,
        None => root,
    };
    capped_command(a, &taunt, body, lure.frames, &seed)?;
    if chases {
        let number: i32 = verb_id(verb).ok_or_else(|| refuse(format!("the chase route does not know the verb {verb}")))?;
        if chase(es, rf, n, st, number, &lure, &seed)? == 0 {
            return Err(refuse(format!("LandBattle has no far-range {RUN_VERB}:{RUN_VARIATION}")).into());
        }
        return Ok(());
    }
    let ends: Vec<Nd> = if lure.min_dist > 0.0 { vec![distance_condition(lure.min_dist, false)] } else { Vec::new() };
    let mut actions: Vec<Nd> = vec![action(&taunt, ends.clone())];
    if hold > 0 {
        let still: usize = a.cmd_root(HOLD_VERB).ok_or_else(|| refuse(format!("no {HOLD_VERB} action for hold_frames")))?;
        capped_command(a, &wait, still, hold, &seed)?;
        actions.push(action(&wait, ends));
    }
    let mut picks: Vec<Nd> = Vec::new();
    if lure.min_dist > 0.0 {
        picks.push(distance_condition(lure.min_dist, true));
    }
    picks.push(distance_condition(lure.max_dist, false));
    picks.push(sight_condition());
    if append_row(es, n, st, &selector, &row(weight, 0.0, false, true, picks, actions))? == 0 {
        return Err(refuse(format!("no selector ends with {selector:?}")).into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::ainb::graft::SIMULTANEOUS;
    use crate::fight::apply::{apply as apply_recipe, Applied};
    use crate::fight::recipe::{parse, Change, Layers, Recipe};

    const CHASERS: [&str; 2] = ["Enemy_Wolfos", "Enemy_Wolfos_White"];
    const PICKERS: [(&str, &str); 3] = [
        ("Enemy_Lizalfos", "Lizalfos_LandBattle"),
        ("Enemy_MiddleBoss_Lizalfos", "Lizalfos_LandBattle"),
        ("Enemy_Dinolfos", "Dinolfos_LandBattle_RangeKeepMove"),
    ];
    const SELECTOR_END: &str = ".game__bsa__ActionVerbContainerSelector.bgyml";

    fn romfs() -> Option<Romfs> {
        let dir: PB = ootrr_game::test_romfs::path();
        if !dir.join("Pack").is_dir() {
            return None;
        }
        Romfs::open(&dir).ok()
    }

    fn shipped(enemy: &str) -> Recipe {
        let path: PB = PB::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../data/behaviors/{enemy}.json"));
        let mut r: Recipe = parse(&std::fs::read_to_string(path).unwrap()).unwrap();
        let values: String = match PICKERS.iter().find(|(e, _)| *e == enemy) {
            Some((_, selector)) => {
                let part: &str = selector.rsplit('_').next().unwrap();
                format!(r#""route":"selector","selector":"{part}","command":"Uproar","min_dist":5.0,"max_dist":18.0,"weight":10.0,"taunt_frames":90,"hold_frames":45"#)
            }
            None => r#""route":"chase","command":"Provoke","min_dist":5.0,"max_dist":18.0,"chance":35,"taunt_frames":126"#.to_string(),
        };
        r.enhanced = vec![crate::json::parse(&format!(r#"{{"op":"behavior","id":"taunt_lure","card":"taunt_lure","values":{{{values}}}}}"#)).unwrap()];
        r
    }

    fn pack_entries(rf: &mut Romfs, base: &str) -> Vec<Entry> {
        sarc::parse(&rf.read_zs(&pk::pack_of(base)).unwrap()).unwrap()
    }

    fn built(rf: &mut Romfs, enemy: &str, base: &str, on: bool) -> (Vec<Entry>, Applied) {
        let es: Vec<Entry> = pack_entries(rf, base);
        let r: Recipe = Layers::enhanced(on).resolve(&shipped(enemy)).unwrap();
        assert_eq!(r.changes.iter().any(|c| matches!(c, Change::Behavior { card, .. } if card == CARD.id)), on, "{enemy}");
        let ap: Applied = apply_recipe(&es, &r, rf).unwrap();
        (es, ap)
    }

    fn own_graph(ap: &Applied, part: &str) -> Ainb {
        let hits: Vec<&Entry> = ap.entries.iter().filter(|e| ap.own.contains(&e.name) && e.name.contains(part) && e.name.ends_with(".ainb")).collect();
        assert_eq!(hits.len(), 1, "{part}");
        Ainb::parse(&hits[0].data).unwrap()
    }

    fn assert_audits_clean(ap: &Applied, enemy: &str) {
        let mut seen: usize = 0;
        for e in ap.entries.iter().filter(|e| ap.own.contains(&e.name) && e.name.ends_with(".ainb")) {
            let found: Vec<String> = audit(&Ainb::parse(&e.data).unwrap()).into_iter().map(|x| format!("{x:?}")).collect();
            assert!(found.is_empty(), "{enemy} {}: {found:?}", e.name);
            seen += 1;
        }
        assert!(seen > 0, "{enemy}");
    }

    fn assert_capped(a: &Ainb, name: &str, frames: f32) -> usize {
        let cap: usize = a.cmd_root(name).unwrap();
        assert_eq!(a.el_type(cap), SIMULTANEOUS, "{name}");
        assert_eq!(a.prop_s32(cap, "ResultPolicy"), Some(1), "{name}");
        let kids: Vec<usize> = a.params[cap].group(2).iter().map(|p| p.a as usize).collect();
        assert_eq!(a.prop_f32(kids[0], "BaseFrameTime"), Some(frames), "{name}");
        kids[1]
    }

    fn rows(es: &[Entry], path: &str) -> Vec<Nd> {
        By::parse(&find_entry(es, path).unwrap().data).unwrap().root.get("ActionVerbContainers").and_then(Nd::as_arr).unwrap().to_vec()
    }

    #[test]
    fn feat_taunt_lure_puts_a_capped_howl_before_the_far_run_of_both_wolfos() {
        let Some(mut rf) = romfs() else { return };
        for enemy in CHASERS {
            let (_, ap): (Vec<Entry>, Applied) = built(&mut rf, enemy, enemy, true);
            assert_audits_clean(&ap, enemy);
            let root: Ainb = own_graph(&ap, ".action.root.");
            let howl: usize = assert_capped(&root, "Provoke:TauntLure", 126.0);
            assert!(root.el_name(howl).contains(LURE), "{enemy} {}", root.el_name(howl));
            assert!(!root.el_name(root.cmd_root("Provoke").unwrap()).contains(LURE), "{enemy}");
            let module: Ainb = own_graph(&ap, "_TauntLure.");
            let lead: usize = module.find_els(IDLE_LEAD)[0];
            assert_eq!(module.prop_f32(lead, "CountFrames"), Some(1.0), "{enemy}");
            assert_eq!(module.prop_f32(lead, "RandomAddCountFrames"), Some(0.0), "{enemy}");

            let lb: Ainb = own_graph(&ap, ".actionseq.root.");
            let path: &String = ap.own.iter().find(|p| p.ends_with(".actionseq.root.ainb")).unwrap();
            let used: Vec<u8> = file(path).trim_end_matches('b').as_bytes().to_vec();
            let wired: bool = ap.entries.iter().any(|e| {
                ap.own.contains(&e.name) && e.name.starts_with("Game/BSA/ActionSeqContainer/") && e.data.windows(used.len()).any(|w| w == used.as_slice())
            });
            assert!(wired, "{enemy} does not run {path}");
            let runs: Vec<usize> = far_runs(&lb, 4);
            assert_eq!(runs.len(), 1, "{enemy}");
            let (steps, _): (usize, usize) = lb.parent_of(runs[0]).unwrap();
            assert_eq!(lb.prop_bool(steps, "IsLoop"), Some(false), "{enemy}");
            let kids: Vec<usize> = lb.params[steps].group(2).iter().map(|p| p.a as usize).collect();
            assert_eq!(kids.last(), Some(&runs[0]), "{enemy}");
            let above: BS<usize> = lb.parents_of(steps).into_iter().map(|(p, _)| p).collect();
            assert_eq!((above.len(), lb.parents_of(steps).len()), (1, 2), "{enemy}");
            let taunts: Vec<usize> = matching_invokes(&lb, 80, LURE);
            assert_eq!(taunts.len(), 1, "{enemy}");
            let (live, _): (usize, usize) = lb.parent_of(taunts[0]).unwrap();
            assert_eq!(lb.prop_bool(live, "IsNoSelectWhenChildBusy"), Some(false), "{enemy}");
            assert_eq!(lb.parent_of(live).unwrap().0, kids[0], "{enemy}");
        }
    }

    #[test]
    fn feat_taunt_lure_appends_one_capped_row_and_keeps_every_vanilla_row() {
        let Some(mut rf) = romfs() else { return };
        for (enemy, selector) in PICKERS {
            let (es, ap): (Vec<Entry>, Applied) = built(&mut rf, enemy, enemy, true);
            assert_audits_clean(&ap, enemy);
            let root: Ainb = own_graph(&ap, ".action.root.");
            assert_capped(&root, "Uproar:TauntLure", 90.0);
            assert_capped(&root, "Wait:TauntLure", 45.0);
            let was: Vec<Nd> = rows(&es, &format!("Game/BSA/ActionVerbContainerSelector/Enemy_{selector}{SELECTOR_END}"));
            let lures = |path: &str| -> usize {
                let taunt: Nd = Nd::U32(murmur3_32(b"Uproar", 0));
                By::parse(&find_entry(&ap.entries, path).unwrap().data).unwrap().root.get("ActionVerbContainers").and_then(Nd::as_arr).into_iter().flatten()
                    .filter(|r| r.get("ActionList").and_then(Nd::as_arr).is_some_and(|l| l[0].get("ActionVerb") == Some(&taunt) && l[0].get("ActionVerbVariation").and_then(Nd::as_str) == Some(LURE)))
                    .count()
            };
            let own: Vec<&String> = ap.own.iter().filter(|p| p.ends_with(SELECTOR_END) && lures(p) > 0).collect();
            assert_eq!(own.len(), 1, "{enemy}");
            assert_eq!(lures(own[0]), 1, "{enemy}");
            let now: Vec<Nd> = rows(&ap.entries, own[0]);
            assert_eq!(now.len(), was.len() + 1, "{enemy}");
            assert_eq!(now[..was.len()], was[..], "{enemy}");
            let row: &Nd = now.last().unwrap();
            assert_eq!(row.get("IsNoChain"), Some(&Nd::Bool(true)), "{enemy}");
            assert_eq!(row.get("AddWeightOnNotPicked"), Some(&Nd::F32(0.0)), "{enemy}");
            let near: Nd = distance_condition(5.0, false);
            for item in row.get("ActionList").and_then(Nd::as_arr).unwrap() {
                assert_eq!(item.get("EndCondition").and_then(Nd::as_arr).unwrap(), [near.clone()].as_slice(), "{enemy}");
            }
            assert_eq!(row.get("PickConditions").and_then(Nd::as_arr).unwrap(), [distance_condition(5.0, true), distance_condition(18.0, false), sight_condition()].as_slice(), "{enemy}");
        }
    }

    #[test]
    fn feat_taunt_lure_ships_in_five_recipes_and_their_clones() {
        let Some(mut rf) = romfs() else { return };
        for (enemy, base, taunt) in [
            ("Enemy_Wolfos", "Enemy_Wolfos", "Provoke:TauntLure"),
            ("Enemy_Wolfos_White", "Enemy_Wolfos_White", "Provoke:TauntLure"),
            ("Enemy_Lizalfos", "Enemy_Lizalfos", "Uproar:TauntLure"),
            ("Enemy_MiddleBoss_Lizalfos", "Enemy_MiddleBoss_Lizalfos", "Uproar:TauntLure"),
            ("Enemy_Dinolfos", "Enemy_Dinolfos", "Uproar:TauntLure"),
            ("Enemy_C_Dinolfos", "Enemy_Dinolfos", "Uproar:TauntLure"),
            ("Enemy_C_MiddleBossLizalfos", "Enemy_MiddleBoss_Lizalfos", "Uproar:TauntLure"),
        ] {
            let path: PB = PB::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../data/behaviors/{enemy}.json"));
            let r: Recipe = Layers::enhanced(true).resolve(&parse(&std::fs::read_to_string(path).unwrap()).unwrap()).unwrap();
            let ap: Applied = apply_recipe(&pack_entries(&mut rf, base), &r, &mut rf).unwrap();
            assert_audits_clean(&ap, enemy);
            assert!(own_graph(&ap, ".action.root.").cmd_root(taunt).is_some(), "{enemy} has no {taunt}");
        }
    }

    #[test]
    fn feat_taunt_lure_changes_only_perception_when_enhanced_is_off() {
        let Some(mut rf) = romfs() else { return };
        for enemy in CHASERS.into_iter().chain(PICKERS.map(|(e, _)| e)) {
            assert!(matches!(shipped(enemy).changes.as_slice(), [Change::Behavior { card, .. }] if card == "perception_tuning"), "{enemy}");
            let (es, ap): (Vec<Entry>, Applied) = built(&mut rf, enemy, enemy, false);
            let actor: String = pk::actor_file(enemy);
            assert!(ap.own.iter().all(|p| p.contains(SIGHT) || *p == actor) && ap.extra_packs.is_empty(), "{enemy} {:?}", ap.own);
            assert!(ap.entries.iter().all(|x| ap.own.contains(&x.name) || es.iter().any(|e| e.name == x.name)), "{enemy}");
            for e in es.iter().filter(|e| !e.name.starts_with("Actor/")) {
                assert_eq!(find_entry(&ap.entries, &e.name).unwrap().data, e.data, "{enemy} {}", e.name);
            }
        }
    }

    #[test]
    fn feat_taunt_lure_refuses_bad_values_and_missing_targets() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack_entries(&mut rf, "Enemy_Dinolfos");
        let good: &str = r#""route":"selector","selector":"RangeKeepMove","command":"Uproar""#;
        let mut refused = |values: &str| -> bool {
            let text: String = format!(r#"{{"format":2,"enemy":"Enemy_Dinolfos","base":"Enemy_Dinolfos","changes":[{{"op":"behavior","id":"t","card":"taunt_lure","values":{{{values}}}}}]}}"#);
            matches!(apply_recipe(&es, &parse(&text).unwrap(), &mut rf), Err(Fail::Refused(ref x)) if x.kind == Kind::BadValue)
        };
        assert!(!refused(good));
        for bad in [
            r#""route":"sideways""#,
            r#""selector":"""#,
            r#""selector":"NoSuchSelector""#,
            r#""command":"""#,
            r#""command":"NoSuchTaunt""#,
            r#""min_dist":-1.0"#,
            r#""min_dist":18.0"#,
            r#""taunt_frames":0"#,
            r#""hold_frames":-1"#,
            r#""chance":0"#,
            r#""chance":101"#,
            r#""weight":0.0"#,
            r#""weight":100.5"#,
            r#""route":"chase""#,
        ] {
            let key: &str = bad.split(':').next().unwrap();
            let kept: Vec<&str> = good.split(',').filter(|kv| !kv.starts_with(key)).collect();
            assert!(refused(&format!("{},{bad}", kept.join(","))), "{bad} was not refused");
        }
    }
}
