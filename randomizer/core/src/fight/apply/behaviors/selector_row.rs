use super::feints::{distance_condition, edit_selectors};
use super::*;

pub(super) const SELECTOR_FILE: &str = ".game__bsa__ActionVerbContainerSelector.bgyml";
pub(super) const ROWS: &str = "ActionVerbContainers";
const NO_VERB: u32 = 3_069_107_721;
const RESULT_POLICY: u32 = 192_803_401;
const START_FAILED: u32 = 1_735_033_987;
const LOS_HASH: u32 = 3_782_455_223;
const LOS_SLOT: u32 = 460_120_899;
const TARGET_HASH: u32 = 3_302_911_485;
const TARGET_SLOT: u32 = 2_100_190_989;
const TARGET_ATTENTION: u32 = 1_217_591_945;
pub(super) const MAX_WEIGHT: f32 = 100.0;

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "selector_row",
    name: "Action Selector Row",
    summary: "Add one weighted action to an enemy's ActionVerbContainerSelector, picked by distance, line of sight and what the target is doing.",
    params: &[
        ParamDef { key: "selector", title: "Selector", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Required. End of the selector's file name, for example LandBattle, RangeKeepMove or RangeKeepMoveBackLayer." },
        ParamDef { key: "command", title: "Action command", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Required. ActionRoot command to run, as Verb or Verb:Variation. List this card after the card that adds the command." },
        ParamDef { key: "weight", title: "Weight", unit: Unit::None, ty: Type::F32, default: ParamDefault::F32(1.0), tried: Tried::No, choices: &[], note: "Above 0 and up to 100, against the other rows of the selector." },
        ParamDef { key: "add_weight", title: "Weight added when not picked", unit: Unit::None, ty: Type::F32, default: ParamDefault::F32(0.25), tried: Tried::No, choices: &[], note: "0 to 100, added each time another row is picked." },
        ParamDef { key: "first", title: "Allowed as first pick", unit: Unit::None, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::No, choices: &[], note: "" },
        ParamDef { key: "min_dist", title: "Minimum distance", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(0.0), tried: Tried::No, choices: &[], note: "0 for no minimum." },
        ParamDef { key: "max_dist", title: "Maximum distance", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(0.0), tried: Tried::No, choices: &[], note: "0 for no maximum." },
        ParamDef { key: "los", title: "Needs line of sight", unit: Unit::None, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::No, choices: &[], note: "" },
        ParamDef { key: "target_attr", title: "Target action attribute", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Optional decimal attribute hash the target's current action must carry." },
    ],
    heap_extra: 0,
};

fn map(pairs: Vec<(&str, Nd)>) -> Nd {
    Nd::Map(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

pub(super) fn sight_condition() -> Nd {
    map(vec![
        ("$type", Nd::Str("game__bsa__ActionVerbPickConditionTargetLOS".to_string())),
        ("Angle", Nd::F32(0.0)),
        ("CharactorType", Nd::Str(String::new())),
        ("DefineNameHash", Nd::U32(LOS_HASH)),
        ("Dist", Nd::F32(-1.0)),
        ("IsCalcTargetDist", Nd::Bool(true)),
        ("IsOK", Nd::Bool(true)),
        ("IsOverrideCharactorType", Nd::Bool(false)),
        ("TargetSlot", Nd::U32(LOS_SLOT)),
    ])
}

fn target_condition(attr: u32) -> Nd {
    map(vec![
        ("$type", Nd::Str("game__bsa__ActionVerbPickConditionTarget".to_string())),
        ("ActionVerbAttributes", Nd::U32(attr)),
        ("AttentionDoActionType", Nd::U32(TARGET_ATTENTION)),
        ("CheckActionVerbAttributes", Nd::Bool(true)),
        ("CheckAttentionDoActionType", Nd::Bool(false)),
        ("CheckIsForbidAttackPermission", Nd::Bool(false)),
        ("DefineNameHash", Nd::U32(TARGET_HASH)),
        ("IsInvalidTargetSlot", Nd::Bool(false)),
        ("IsNegativeActionVerbAttributes", Nd::Bool(false)),
        ("IsNegativeForbidAttack", Nd::Bool(false)),
        ("TargetSlot", Nd::U32(TARGET_SLOT)),
    ])
}

pub(super) fn action(command: &str, end_conditions: Vec<Nd>) -> Nd {
    let (verb, variation): (&str, &str) = command.split_once(':').unwrap_or((command, ""));
    map(vec![
        ("ActionVerb", Nd::U32(murmur3_32(verb.as_bytes(), 0))),
        ("ActionVerbVariation", Nd::Str(variation.to_string())),
        ("AltActionVerb", Nd::U32(NO_VERB)),
        ("AltActionVerbVariation", Nd::Str(String::new())),
        ("AltResultPolicy", Nd::U32(RESULT_POLICY)),
        ("EndCondition", Nd::Arr(end_conditions)),
        ("ExecModeOnStartFailed", Nd::U32(START_FAILED)),
        ("IsDoNextActionOnTimeout", Nd::Bool(false)),
        ("IsInvertEndCondition", Nd::Bool(false)),
        ("IsInvertStartCondition", Nd::Bool(false)),
        ("IsNotUseMoveCtrlSeq", Nd::Bool(false)),
        ("IsNotUseMoveCtrlSeqAlt", Nd::Bool(false)),
        ("IsUseNavMeshCharacterAvoidAlt", Nd::Bool(false)),
        ("IsUseNavMeshCharacterAvoidance", Nd::Bool(false)),
        ("IsUsePathFinding", Nd::Bool(false)),
        ("IsUsePathFindingAlt", Nd::Bool(false)),
        ("ResultPolicy", Nd::U32(RESULT_POLICY)),
        ("StartCondition", Nd::Arr(Vec::new())),
        ("TimeoutTime", Nd::F32(-1.0)),
        ("UsePerceptionAvoidance", Nd::Bool(false)),
        ("UsePerceptionAvoidanceAlt", Nd::Bool(false)),
    ])
}

pub(super) fn row(weight: f32, add_weight: f32, first: bool, no_chain: bool, picks: Vec<Nd>, actions: Vec<Nd>) -> Nd {
    map(vec![
        ("ActionList", Nd::Arr(actions)),
        ("AddWeightOnNotPicked", Nd::F32(add_weight)),
        ("ChainPermissionNum", Nd::I32(1)),
        ("IsFirstPick", Nd::Bool(first)),
        ("IsNoChain", Nd::Bool(no_chain)),
        ("PickConditions", Nd::Arr(picks)),
        ("RandomWeight", Nd::F32(weight)),
    ])
}

pub(super) fn append_row(es: &[Entry], n: &Names, st: &mut State, selector: &str, row: &Nd) -> Result<usize, Fail> {
    let ending: String = format!("{selector}{SELECTOR_FILE}");
    edit_selectors(
        es,
        n,
        st,
        &|path: &str, y: &By| path.ends_with(&ending) && y.root.get(ROWS).and_then(Nd::as_arr).is_some(),
        &|y: &mut By| {
            if let Some(rows) = y.root.get_mut(ROWS).and_then(Nd::as_arr_mut) {
                rows.push(row.clone());
            }
        },
    )
}

pub(super) fn apply(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let refuse = |why: String| -> Refusal { Refusal::new(Kind::BadValue, format!("{}: {why}", n.enemy)).at_change(at).at_card(CARD.id) };
    let selector: String = param_str(&CARD, values, "selector", at)?;
    let command: String = param_str(&CARD, values, "command", at)?;
    let weight: f32 = param_f32(&CARD, values, "weight", at)?;
    let add_weight: f32 = param_f32(&CARD, values, "add_weight", at)?;
    let first: bool = param_bool(&CARD, values, "first", at)?;
    let min_dist: f32 = param_f32(&CARD, values, "min_dist", at)?;
    let max_dist: f32 = param_f32(&CARD, values, "max_dist", at)?;
    let los: bool = param_bool(&CARD, values, "los", at)?;
    let target_attr: String = param_str(&CARD, values, "target_attr", at)?;
    if selector.is_empty() {
        return Err(refuse("selector is empty".into()).into());
    }
    if weight <= 0.0 || weight > MAX_WEIGHT {
        return Err(refuse(format!("weight needs to be above 0 and up to {MAX_WEIGHT}, not {weight}")).into());
    }
    if !(0.0..=MAX_WEIGHT).contains(&add_weight) {
        return Err(refuse(format!("add_weight needs 0 to {MAX_WEIGHT}, not {add_weight}")).into());
    }
    if min_dist < 0.0 || max_dist < 0.0 {
        return Err(refuse(format!("min_dist {min_dist} and max_dist {max_dist} cannot be negative")).into());
    }
    if max_dist > 0.0 && min_dist >= max_dist {
        return Err(refuse(format!("min_dist {min_dist} must be below max_dist {max_dist}")).into());
    }
    let attr: Option<u32> = if target_attr.is_empty() {
        None
    } else {
        Some(target_attr.parse::<u32>().map_err(|_| refuse(format!("target_attr needs an unsigned 32-bit decimal number, not {target_attr:?}")))?)
    };
    let (root_path, _): (String, String) = ensure_bsa_slot_ainb(es, rf, n, st, "ActionSlotMainAin", at, CARD.id)?;
    let (_, a): &(String, Ainb) = st.ainbs.get(&root_path).ok_or(E::Format("Missing action root graph"))?;
    if a.cmd_root(&command).is_none() {
        return Err(refuse(format!("no {command:?} action")).into());
    }

    let mut picks: Vec<Nd> = Vec::new();
    if min_dist > 0.0 {
        picks.push(distance_condition(min_dist, true));
    }
    if max_dist > 0.0 {
        picks.push(distance_condition(max_dist, false));
    }
    if los {
        picks.push(sight_condition());
    }
    if let Some(attr) = attr {
        picks.push(target_condition(attr));
    }
    let added: Nd = row(weight, add_weight, first, false, picks, vec![action(&command, Vec::new())]);
    let edited: usize = append_row(es, n, st, &selector, &added)?;
    if edited == 0 {
        return Err(refuse(format!("no selector ends with {selector:?}")).into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::fight::apply::{apply as apply_recipe, resolve_ref, Applied};
    use crate::fight::recipe::{Change, Recipe, FORMAT_V2};
    use crate::sarc;

    const ENEMY: &str = "Enemy_Dinolfos";
    const CHARGE_ATTR: u32 = 2_287_746_642;

    fn romfs() -> Option<Romfs> {
        let dir: PB = ootrr_game::test_romfs::path();
        if !dir.join("Pack").is_dir() {
            return None;
        }
        Romfs::open(&dir).ok()
    }

    fn pack_entries(rf: &mut Romfs) -> Vec<Entry> {
        sarc::parse(&rf.read_zs(&pk::pack_of(ENEMY)).unwrap()).unwrap()
    }

    fn recipe(cards: &[Vec<(&str, J)>]) -> Recipe {
        Recipe {
            format: FORMAT_V2,
            enemy: ENEMY.to_string(),
            base: ENEMY.to_string(),
            changes: cards
                .iter()
                .enumerate()
                .map(|(i, values)| Change::Behavior {
                    id: format!("row_{i}"),
                    card: CARD.id.to_string(),
                    values: values.iter().map(|(k, v)| ((*k).to_string(), v.clone())).collect(),
                })
                .collect(),
            enhanced: Vec::new(),
            multiplayer: Vec::new(),
            inherit_base_layers: true,
            layout: None,
        }
    }

    fn vanilla_path(name: &str) -> String {
        format!("Game/BSA/ActionVerbContainerSelector/{ENEMY}_{name}{SELECTOR_FILE}")
    }

    fn rows_at(es: &[Entry], path: &str) -> Vec<Nd> {
        let y: By = By::parse(&find_entry(es, path).unwrap().data).unwrap();
        y.root.get(ROWS).and_then(Nd::as_arr).unwrap().to_vec()
    }

    fn own_selectors(ap: &Applied) -> Vec<String> {
        ap.own.iter().filter(|p| p.ends_with(SELECTOR_FILE)).cloned().collect()
    }

    fn own_path(ap: &Applied, vanilla: &str) -> String {
        own_selectors(ap).into_iter().find(|p| p.replace("_Ootrr", "") == vanilla).unwrap()
    }

    #[test]
    fn feat_selector_row_appends_one_row_to_each_named_selector_and_rewires_it() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack_entries(&mut rf);
        let names: [(&str, &str); 3] = [
            ("LandBattle", "LandBattle"),
            ("RangeKeepMove", "LandBattle_RangeKeepMove"),
            ("RangeKeepMoveBackLayer", "LandBattle_RangeKeepMoveBackLayer"),
        ];
        let cards: Vec<Vec<(&str, J)>> = names
            .iter()
            .map(|(selector, _)| {
                vec![
                    ("selector", J::from(*selector)),
                    ("command", J::from("Jump")),
                    ("weight", J::Num(0.5)),
                    ("first", J::Bool(false)),
                    ("min_dist", J::Num(4.0)),
                    ("max_dist", J::Num(8.0)),
                ]
            })
            .collect();
        let ap: Applied = apply_recipe(&es, &recipe(&cards), &mut rf).unwrap();
        assert_eq!(own_selectors(&ap).len(), 3);
        let land: Vec<Nd> = rows_at(&es, &vanilla_path("LandBattle"));
        let sight: Nd = land[1].get("PickConditions").and_then(Nd::as_arr).unwrap()[2].clone();
        let mut wired: Vec<String> = Vec::new();
        for asc in ap.own.iter().filter(|p| p.starts_with("Game/BSA/ActionSeqContainer/")) {
            let y: By = By::parse(&find_entry(&ap.entries, asc).unwrap().data).unwrap();
            for seq in y.root.get("ActionSeqs").and_then(Nd::as_arr).unwrap() {
                wired.extend(seq.get("ActionVerbContainerSelectorPath").and_then(Nd::as_str).and_then(resolve_ref));
                if let Some(Nd::Map(extra)) = seq.get("AddActionVerbContSelectorPaths") {
                    wired.extend(extra.iter().filter_map(|(_, v)| v.as_str().and_then(resolve_ref)));
                }
            }
        }
        for (_, name) in names {
            let vanilla: String = vanilla_path(name);
            let own: String = own_path(&ap, &vanilla);
            let was: Vec<Nd> = rows_at(&es, &vanilla);
            let now: Vec<Nd> = rows_at(&ap.entries, &own);
            assert_eq!(now.len(), was.len() + 1, "{name}");
            assert_eq!(now[..was.len()], was[..], "{name}");
            let row: &Nd = now.last().unwrap();
            assert_eq!(row.get("ActionList"), land[4].get("ActionList"), "{name}");
            assert_eq!(row.get("ChainPermissionNum"), land[4].get("ChainPermissionNum"), "{name}");
            assert_eq!(row.get("RandomWeight"), Some(&Nd::F32(0.5)), "{name}");
            assert_eq!(row.get("AddWeightOnNotPicked"), Some(&Nd::F32(0.25)), "{name}");
            assert_eq!(row.get("IsFirstPick"), Some(&Nd::Bool(false)), "{name}");
            let picks: &[Nd] = row.get("PickConditions").and_then(Nd::as_arr).unwrap();
            assert_eq!(picks, [distance_condition(4.0, true), distance_condition(8.0, false), sight.clone()].as_slice(), "{name}");
            assert_eq!(find_entry(&ap.entries, &vanilla).unwrap().data, find_entry(&es, &vanilla).unwrap().data, "{name}");
            assert!(wired.contains(&own), "{own} is not used by the fight");
            assert!(!wired.contains(&vanilla), "{vanilla} is still used by the fight");
        }
    }

    #[test]
    fn feat_selector_row_target_attribute_round_trips_in_the_vanilla_shape() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack_entries(&mut rf);
        let attr: String = CHARGE_ATTR.to_string();
        let r: Recipe = recipe(&[vec![
            ("selector", J::from("LandBattle")),
            ("command", J::from("RushAttack")),
            ("los", J::Bool(false)),
            ("target_attr", J::from(attr.as_str())),
        ]]);
        let ap: Applied = apply_recipe(&es, &r, &mut rf).unwrap();
        let vanilla: String = vanilla_path("LandBattle");
        let mut want: Nd = rows_at(&es, &vanilla)[5].get("PickConditions").and_then(Nd::as_arr).unwrap().last().unwrap().clone();
        want.set("ActionVerbAttributes", Nd::U32(CHARGE_ATTR));
        want.set("IsNegativeActionVerbAttributes", Nd::Bool(false));
        let now: Vec<Nd> = rows_at(&ap.entries, &own_path(&ap, &vanilla));
        let picks: &[Nd] = now.last().unwrap().get("PickConditions").and_then(Nd::as_arr).unwrap();
        assert_eq!(picks, [want].as_slice());
    }

    #[test]
    fn feat_selector_row_refuses_bad_selectors_commands_and_values() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack_entries(&mut rf);
        let bad: [(&str, J); 10] = [
            ("selector", J::from("")),
            ("selector", J::from("NoSuchSelector")),
            ("command", J::from("")),
            ("command", J::from("RushAttack:NoSuchVariation")),
            ("weight", J::Num(0.0)),
            ("weight", J::Num(100.5)),
            ("add_weight", J::Num(-0.5)),
            ("min_dist", J::Num(-1.0)),
            ("min_dist", J::Num(9.0)),
            ("target_attr", J::from("4294967296")),
        ];
        for (key, value) in bad {
            let mut values: Vec<(&str, J)> = vec![("selector", J::from("LandBattle")), ("command", J::from("Jump")), ("max_dist", J::Num(8.0))];
            values.retain(|(k, _)| *k != key);
            values.push((key, value.clone()));
            let out: Result<Applied, Fail> = apply_recipe(&es, &recipe(&[values]), &mut rf);
            assert!(matches!(out, Err(Fail::Refused(ref x)) if x.kind == Kind::BadValue), "{key} {value:?} was not refused");
        }
    }
}
