use super::knuckle_roam::{beyond_leash, kid, manual_bgm, parallel, set_kid};
use super::*;

const BRAIN: &str = "AI/Enemy_DeadHand.brain.root.ainb";
const HIDE: &str = "AI/DeadHand.brain.hide.module.ainb";
const BATTLE: &str = "AI/DeadHand.brain.landbattle.module.ainb";
const STATE_TY: u16 = 500;
const VERB_ESCAPE: i32 = 20;
const SENSE_SIGHT: i32 = 1;
const MAIN_SLOT: i32 = 0;
const ROOT_GETUP: usize = 0;
const ROOT_BATTLE: usize = 3;
const ROOT_WAIT: usize = 7;
const ROOT_VERB_SEL: usize = 10;
const ROOT_WAIT_KIDS: [usize; 2] = [0, 1];
const ROOT_BATTLE_KID: usize = 2;
const ROOT_GETUP_KID: usize = 6;
const HIDE_STATE: usize = 11;
const HIDE_UPDATE: usize = 10;
const HIDE_IDLE: usize = 5;
const BATTLE_STAY: usize = 1;
const BATTLE_ESCAPE: usize = 2;
const BATTLE_STATE: usize = 3;
const BATTLE_PAR: usize = 11;
const STATE_UPDATE_KID: usize = 1;
const RESULT_NONE: &str = "ExecuteGenericSetResultNone";
const VERB_SEL: &str = "SelectorBSABrainVerbUpdater";
const VERB_SETTER: &str = "OneShotBSABrainVerbSetter";
const DROP_TARGET: &str = "OneShotClearSlotInfoAndResetTracked";

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "dead_hand_disengage",
    name: "Dead Hand Disengage",
    summary: "Send Dead Hand back underground and make it forget Link past a leash distance, with manual battle music on only while it fights.",
    params: &[
        ParamDef { key: "enabled", title: "Disengage Past The Leash", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::No, choices: &[], note: "Pair with battle_bgm manual." },
        ParamDef { key: "leash_distance", title: "Disengage Distance", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(18.0), tried: Tried::No, choices: &[], note: "Keep this above the perception range." },
    ],
    heap_extra: 0x4000,
};

fn moved(graph: &str) -> E {
    E::Msg(format!("dead_hand_disengage: {graph} nodes moved"))
}

fn check_root(a: &Ainb) -> Res<()> {
    if a.els.len() <= ROOT_VERB_SEL
        || a.el_name(ROOT_GETUP) != "DeadHand.brain.getup.module"
        || !a.el_name(ROOT_BATTLE).contains(".brain.landbattle")
        || a.el_name(ROOT_WAIT) != "Bokoblin.brain.wait.module"
        || a.el_name(ROOT_VERB_SEL) != VERB_SEL
        || ROOT_WAIT_KIDS.iter().any(|&at| kid(a, ROOT_VERB_SEL, at) != Some(ROOT_WAIT))
        || kid(a, ROOT_VERB_SEL, ROOT_BATTLE_KID) != Some(ROOT_BATTLE)
        || kid(a, ROOT_VERB_SEL, ROOT_GETUP_KID) != Some(ROOT_GETUP)
    {
        return Err(moved("brain.root"));
    }
    Ok(())
}

fn patch_root(a: &mut Ainb) -> Res<()> {
    check_root(a)?;
    let quiet: usize = manual_bgm(a, "dead_hand_disengage#wait_bgm_off", false)?;
    let wait: usize = a.add_node(&parallel("dead_hand_disengage#wait").kid(ROOT_WAIT, "").kid(quiet, ""))?;
    for at in ROOT_WAIT_KIDS {
        set_kid(a, ROOT_VERB_SEL, at, wait);
    }
    let loud: usize = manual_bgm(a, "dead_hand_disengage#getup_bgm_on", true)?;
    let getup: usize = a.add_node(&parallel("dead_hand_disengage#getup").kid(ROOT_GETUP, "").kid(loud, ""))?;
    set_kid(a, ROOT_VERB_SEL, ROOT_GETUP_KID, getup);
    check_graph(a, CARD.id)
}

fn patch_hide(a: &mut Ainb, leash: f32) -> Res<()> {
    if a.els.len() <= HIDE_STATE
        || a.el_type(HIDE_STATE) != STATE_TY
        || a.el_type(HIDE_UPDATE) != SEQ_TY
        || a.el_name(HIDE_IDLE) != RESULT_NONE
        || kid(a, HIDE_STATE, STATE_UPDATE_KID) != Some(HIDE_UPDATE)
    {
        return Err(moved("brain.hide"));
    }
    let far: usize = beyond_leash(a, "dead_hand_disengage#hide", leash)?;
    let forget: usize = a.add_node(
        &Spec::node(DROP_TARGET, "dead_hand_disengage#forget")
            .prop(1, "ExecuteEveryFrame", b_bytes(false))
            .constant(0, "PerceptionSenseType", i_bytes(SENSE_SIGHT))
            .constant(0, "TargetSlot", i_bytes(MAIN_SLOT)),
    )?;
    let quiet: usize = manual_bgm(a, "dead_hand_disengage#hide_bgm_off", false)?;
    let lost: usize = a.add_node(&parallel("dead_hand_disengage#lost").kid(forget, "").kid(quiet, "").kid(HIDE_IDLE, ""))?;
    let gate: usize = room_bool_switch(a, "dead_hand_disengage#hide_gate", far, lost, HIDE_UPDATE)?;
    set_kid(a, HIDE_STATE, STATE_UPDATE_KID, gate);
    check_graph(a, CARD.id)
}

fn patch_battle(a: &mut Ainb, leash: f32) -> Res<()> {
    if a.els.len() <= BATTLE_PAR
        || a.el_type(BATTLE_STATE) != STATE_TY
        || a.el_type(BATTLE_PAR) != SIM_TY
        || a.el_name(BATTLE_STAY) != RESULT_NONE
        || a.el_name(BATTLE_ESCAPE) != VERB_SETTER
        || a.prop_s32(BATTLE_ESCAPE, "BrainVerb") != Some(VERB_ESCAPE)
        || kid(a, BATTLE_STATE, STATE_UPDATE_KID) != Some(BATTLE_PAR)
    {
        return Err(moved("brain.landbattle"));
    }
    let far: usize = beyond_leash(a, "dead_hand_disengage#battle", leash)?;
    let quiet: usize = manual_bgm(a, "dead_hand_disengage#battle_bgm_off", false)?;
    let leave: usize = a.add_node(&parallel("dead_hand_disengage#leave").kid(quiet, "").kid(BATTLE_ESCAPE, ""))?;
    let gate: usize = room_bool_switch(a, "dead_hand_disengage#battle_gate", far, leave, BATTLE_STAY)?;
    let loud: usize = manual_bgm(a, "dead_hand_disengage#battle_bgm_on", true)?;
    let empty_name: u32 = a.pool.add("");
    for el in [loud, gate] {
        let len: usize = a.params[BATTLE_PAR].group(2).len();
        a.params[BATTLE_PAR].add_plug(2, len, Plug { a: el as u32, b: empty_name, extra: Vec::new() })?;
    }
    check_graph(a, CARD.id)
}

pub(super) fn apply(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    if !param_bool(&CARD, values, "enabled", at)? {
        return Ok(());
    }
    let leash: f32 = param_f32(&CARD, values, "leash_distance", at)?;
    if leash <= 0.0 {
        return Err(Refusal::new(Kind::BadValue, "dead_hand_disengage: leash_distance must be above 0".to_string()).at_change(at).at_card(CARD.id).into());
    }
    let (brain_key, _): (String, String) = ensure_bsa_slot_ainb(es, rf, n, st, "BrainAinPath", at, CARD.id)?;
    if brain_key != BRAIN {
        return Err(Refusal::new(Kind::Graph, format!("{} does not use Dead Hand's brain", n.base)).at_change(at).at_card(CARD.id).into());
    }
    for path in [HIDE, BATTLE] {
        let new_path: String = st.ensure_ainb(es, n, path)?;
        st.repoint_ainb(es, n, path, &new_path, &mut BS::new())?;
        let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(path).ok_or(E::Format("dead_hand_disengage: brain module missing"))?;
        if path == HIDE {
            patch_hide(a, leash)?;
        } else {
            patch_battle(a, leash)?;
        }
    }
    let (_, root): &mut (String, Ainb) = st.ainbs.get_mut(BRAIN).ok_or(E::Format("dead_hand_disengage: brain graph missing"))?;
    patch_root(root)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::PathBuf as PB;

    use super::*;
    use crate::fight::apply::{apply as apply_recipe, Applied};
    use crate::fight::recipe::{parse, Change, Layers, Recipe};

    const RECIPES: [&str; 2] = [
        include_str!("../../../../../../data/behaviors/Enemy_C_DeadHandMob.json"),
        include_str!("../../../../../../data/behaviors/Enemy_C_DeadHandSolo.json"),
    ];
    const VANILLA: &str = include_str!("../../../../../../data/behaviors/Enemy_DeadHand.json");
    const IDLE_VERB: u32 = 1347621197;
    const MANUAL_BGM: &str = "OneShotManualSetBattlePresentation";

    fn game() -> Option<Romfs> {
        let p: PB = ootrr_game::test_romfs::path();
        if !p.join("Pack").is_dir() {
            eprintln!("skipped: no game folder at {}", p.display());
            return None;
        }
        Some(Romfs::open(&p).unwrap())
    }

    fn pack_of(rf: &mut Romfs, name: &str) -> Vec<Entry> {
        sarc::parse(&rf.read_zs(&pk::pack_of(name)).unwrap()).unwrap()
    }

    fn graph(es: &[Entry], stem: &str) -> Ainb {
        Ainb::parse(&find_entry(es, &format!("AI/{stem}.ainb")).unwrap().data).unwrap()
    }

    fn file_of(es: &[Entry], p: &str) -> By {
        By::parse(&find_entry(es, &p.trim_start_matches('?').trim_start_matches("Work/").replace(".gyml", ".bgyml")).unwrap().data).unwrap()
    }

    fn component(es: &[Entry], enemy: &str, key: &str) -> By {
        let actor: By = file_of(es, &pk::actor_file(enemy));
        file_of(es, actor.root.get("Components").and_then(|c| c.get(key)).and_then(Nd::as_str).unwrap())
    }

    fn brain_of(es: &[Entry], enemy: &str) -> Ainb {
        let bsa: By = component(es, enemy, "BSARef");
        graph(es, bsa.root.get("BrainAinPath").and_then(Nd::as_str).unwrap().rsplit('/').next().unwrap().trim_end_matches(".ain"))
    }

    fn reached(a: &Ainb, from: usize) -> BTreeSet<usize> {
        let mut seen: BTreeSet<usize> = BTreeSet::new();
        let mut todo: Vec<usize> = vec![from];
        while let Some(i) = todo.pop() {
            if seen.insert(i) {
                todo.extend(a.params[i].group(2).iter().map(|p| p.a as usize));
            }
        }
        seen
    }

    fn music(a: &Ainb, els: &BTreeSet<usize>) -> Vec<bool> {
        els.iter()
            .filter(|&&i| a.el_name(i) == MANUAL_BGM)
            .map(|&i| a.input(BOOL, a.find_in(i, BOOL, "Bool").unwrap()).unwrap().val != vec![0; 4])
            .collect()
    }

    fn leash_of(a: &Ainb, gate: usize) -> Vec<u8> {
        assert_eq!(a.el_type(gate), BOOL_SEL_TY);
        let far: usize = a.input(BOOL, a.find_in(gate, BOOL, "Input").unwrap()).unwrap().src as usize;
        assert_eq!(a.el_name(far), "QueryMathLessF32");
        a.input(2, a.find_in(far, 2, "F32").unwrap()).unwrap().val
    }

    #[test]
    fn bug_dead_hand_copies_forget_link_and_stop_music_past_the_leash() {
        let Some(mut rf) = game() else { return };
        for raw in RECIPES {
            let r: Recipe = parse(raw).unwrap();
            let name: &str = &r.enemy;
            let base: Vec<Entry> = pack_of(&mut rf, &r.base);
            for enhanced in [false, true] {
                let ap: Applied = apply_recipe(&base, &Layers::enhanced(enhanced).resolve(&r).unwrap(), &mut rf).unwrap();
                let root: Ainb = brain_of(&ap.entries, name);
                let hide: Ainb = graph(&ap.entries, root.el_name(2));
                let battle: Ainb = graph(&ap.entries, root.el_name(ROOT_BATTLE));
                for a in [&root, &hide, &battle] {
                    assert!(audit(a).is_empty(), "{name}: {:?}", audit(a));
                    assert_eq!(a.repl[4..6], (-1i16).to_le_bytes(), "{name}: appended nodes would be skipped");
                }
                assert_ne!(root.el_name(2), "DeadHand.brain.hide.module", "{name}: hide graph still shared with vanilla");
                assert_ne!(root.el_name(ROOT_BATTLE), "DeadHand.brain.landbattle.module", "{name}: battle graph still shared with vanilla");

                let gate: usize = kid(&hide, HIDE_STATE, STATE_UPDATE_KID).unwrap();
                assert_eq!(leash_of(&hide, gate), f_bytes(18.0), "{name}: hide leash");
                assert_eq!(kid(&hide, gate, 1), Some(HIDE_UPDATE), "{name}: hide inside the leash");
                let lost: BTreeSet<usize> = reached(&hide, kid(&hide, gate, 0).unwrap());
                assert_eq!(music(&hide, &lost), vec![false], "{name}: music while disengaged");
                assert!(lost.iter().all(|&i| hide.el_name(i) != VERB_SETTER), "{name}: disengaging leaves the underground idle");
                let forget: usize = *lost.iter().find(|&&i| hide.el_name(i) == DROP_TARGET).unwrap();
                assert_eq!(hide.in_s32(forget, "PerceptionSenseType"), Some(SENSE_SIGHT), "{name}");
                assert_eq!(hide.in_s32(forget, "TargetSlot"), Some(MAIN_SLOT), "{name}");

                let kids: Vec<usize> = battle.params[BATTLE_PAR].group(2).iter().map(|p| p.a as usize).collect();
                let leave: usize = *kids.iter().find(|&&i| battle.el_type(i) == BOOL_SEL_TY && i > BATTLE_PAR + 4).unwrap();
                assert_eq!(leash_of(&battle, leave), f_bytes(18.0), "{name}: battle leash");
                let away: BTreeSet<usize> = reached(&battle, kid(&battle, leave, 0).unwrap());
                assert!(away.contains(&BATTLE_ESCAPE), "{name}: battle does not dive past the leash");
                assert_eq!(music(&battle, &away), vec![false], "{name}: music while leaving");
                assert_eq!(kid(&battle, leave, 1), Some(BATTLE_STAY), "{name}");
                assert!(kids.iter().any(|&i| battle.el_name(i) == MANUAL_BGM && music(&battle, &BTreeSet::from([i])) == vec![true]), "{name}: battle music on");

                for at in ROOT_WAIT_KIDS {
                    let wait: BTreeSet<usize> = reached(&root, kid(&root, ROOT_VERB_SEL, at).unwrap());
                    assert!(wait.contains(&ROOT_WAIT), "{name}");
                    assert_eq!(music(&root, &wait), vec![false], "{name}: Wait music");
                }
                let getup: BTreeSet<usize> = reached(&root, kid(&root, ROOT_VERB_SEL, ROOT_GETUP_KID).unwrap());
                assert!(getup.contains(&ROOT_GETUP), "{name}");
                assert_eq!(music(&root, &getup), vec![true], "{name}: GetUp music");

                let pres: By = component(&ap.entries, name, bgm::REF);
                assert_eq!(pres.root.get(bgm::BGM), Some(&Nd::Str("BGM_MiddleBoss".to_string())), "{name}");
                let conds: &[Nd] = pres.root.get("BattlePresentationConditionList").and_then(Nd::as_arr).unwrap();
                assert_eq!(conds.iter().filter(|c| c.get("Type") == Some(&Nd::U32(BGM_START_MANUAL))).count(), 1, "{name}: Manual start");
                assert!(conds.iter().all(|c| c.get("Type") != Some(&Nd::U32(BGM_START_COMMON))), "{name}: vanilla start left");
                for c in conds {
                    let rc: &Nd = c.get("RangeCondition").unwrap();
                    assert_eq!(rc.get("RangeRadius"), Some(&Nd::F32(16.0)), "{name}");
                    assert_eq!(rc.get("FinishRangeRadiusOffset"), Some(&Nd::F32(10.0)), "{name}");
                }
            }
        }
    }

    #[test]
    fn feat_dead_hands_placed_idle_is_the_hiding_verb() {
        let Some(mut rf) = game() else { return };
        let es: Vec<Entry> = pack_of(&mut rf, "Enemy_DeadHand");
        let common: By = file_of(&es, "GameParameter/EnemyCommonParam/Enemy_DeadHand.game__enemy__EnemyCommonParam.bgyml");
        assert_eq!(common.root.get("SelectIdleBrainVerbDefault"), Some(&Nd::U32(IDLE_VERB)));
        let sched: By = file_of(&es, &pk::sched_file("Enemy_DeadHand"));
        let rows: &[Nd] = sched.root.get("BrainVerbs").and_then(Nd::as_arr).unwrap();
        let idle: &Nd = rows.iter().find(|v| verb_id(v) == Some(i64::from(IDLE_VERB))).unwrap();
        assert!(idle.get("ActionSeqContainer").and_then(Nd::as_str).unwrap().contains("Enemy_DeadHand_Hiding"));
    }

    #[test]
    fn bug_vanilla_dead_hand_recipe_keeps_its_own_brain_and_music() {
        let Some(mut rf) = game() else { return };
        let r: Recipe = parse(VANILLA).unwrap();
        for c in &r.changes {
            assert!(!matches!(c, Change::Behavior { card, .. } if card == CARD.id || card == "battle_bgm"));
        }
        let base: Vec<Entry> = pack_of(&mut rf, &r.base);
        let ap: Applied = apply_recipe(&base, &Layers::default().resolve(&r).unwrap(), &mut rf).unwrap();
        for path in [BRAIN, HIDE, BATTLE] {
            assert_eq!(find_entry(&ap.entries, path).unwrap().data, find_entry(&base, path).unwrap().data, "{path}");
        }
        for e in ap.entries.iter().filter(|e| e.name.ends_with(".ainb")) {
            assert!(Ainb::parse(&e.data).unwrap().find_els(MANUAL_BGM).is_empty(), "{}", e.name);
        }
    }

    #[test]
    fn feat_dead_hand_disengage_refuses_other_brains_and_a_zero_leash() {
        let Some(mut rf) = game() else { return };
        let mut r: Recipe = Layers::default().resolve(&parse(RECIPES[1]).unwrap()).unwrap();
        let dead_hand: Vec<Entry> = pack_of(&mut rf, &r.base);
        r.changes.retain(|c| matches!(c, Change::Behavior { card, .. } if card == CARD.id));
        assert_eq!(r.changes.len(), 1);
        assert!(apply_recipe(&dead_hand, &r, &mut rf).is_ok());
        r.base = "Enemy_IronKnuckle_Silver".to_string();
        let knuckle: Vec<Entry> = pack_of(&mut rf, &r.base);
        assert!(apply_recipe(&knuckle, &r, &mut rf).is_err());
        r.base = "Enemy_DeadHand".to_string();
        if let Change::Behavior { values, .. } = &mut r.changes[0] {
            *values = vec![("leash_distance".to_string(), J::Num(0.0))];
        }
        assert!(apply_recipe(&dead_hand, &r, &mut rf).is_err());
    }
}
