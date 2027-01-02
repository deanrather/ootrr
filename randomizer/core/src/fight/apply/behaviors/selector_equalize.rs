use super::feints::{container_matches, edit_selectors};
use super::selector_row::{MAX_WEIGHT, ROWS, SELECTOR_FILE};
use super::*;

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "selector_equalize",
    name: "Equal Action Selector Rows",
    summary: "Clear the pick conditions of chosen rows in an enemy's ActionVerbContainerSelector and give them all the same weight.",
    params: &[
        ParamDef { key: "selector", title: "Selector", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Required. End of the selector's file name, for example LandBattle." },
        ParamDef { key: "commands", title: "Action commands", unit: Unit::Text, ty: Type::StrList, default: ParamDefault::StrList(&[]), tried: Tried::No, choices: &[], note: "Required. Rows to change, each named by an action it runs as Verb or Verb:Variation." },
        ParamDef { key: "weight", title: "Weight", unit: Unit::None, ty: Type::F32, default: ParamDefault::F32(1.0), tried: Tried::No, choices: &[], note: "Above 0 and up to 100, given to every named row." },
    ],
    heap_extra: 0,
};

fn runs(row: &Nd, command: &str) -> bool {
    let (verb, variation): (&str, &str) = command.split_once(':').unwrap_or((command, ""));
    container_matches(row, murmur3_32(verb.as_bytes(), 0), variation)
}

pub(super) fn apply(es: &[Entry], n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let refuse = |why: String| -> Refusal { Refusal::new(Kind::BadValue, format!("{}: {why}", n.enemy)).at_change(at).at_card(CARD.id) };
    let selector: String = param_str(&CARD, values, "selector", at)?;
    let commands: Vec<String> = param_str_list(&CARD, values, "commands", at)?;
    let weight: f32 = param_f32(&CARD, values, "weight", at)?;
    if selector.is_empty() {
        return Err(refuse("selector is empty".into()).into());
    }
    if commands.is_empty() {
        return Err(refuse("commands is empty".into()).into());
    }
    if weight <= 0.0 || weight > MAX_WEIGHT {
        return Err(refuse(format!("weight needs to be above 0 and up to {MAX_WEIGHT}, not {weight}")).into());
    }
    let ending: String = format!("{selector}{SELECTOR_FILE}");
    let edited: usize = edit_selectors(
        es,
        n,
        st,
        &|path: &str, y: &By| {
            path.ends_with(&ending) && y.root.get(ROWS).and_then(Nd::as_arr).is_some_and(|rows| commands.iter().all(|c| rows.iter().any(|r| runs(r, c))))
        },
        &|y: &mut By| {
            if let Some(rows) = y.root.get_mut(ROWS).and_then(Nd::as_arr_mut) {
                for row in rows.iter_mut().filter(|r| commands.iter().any(|c| runs(r, c))) {
                    row.set("PickConditions", Nd::Arr(Vec::new()));
                    row.set("RandomWeight", Nd::F32(weight));
                }
            }
        },
    )?;
    if edited == 0 {
        return Err(refuse(format!("no selector ending with {selector:?} has a row for each of {}", commands.join(", "))).into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::fight::apply::{apply as apply_recipe, Applied};
    use crate::fight::recipe::parse;

    const ENEMY: &str = "Enemy_SkullKid";
    const VANILLA: &str = "Game/BSA/ActionVerbContainerSelector/Enemy_SkullKid_LandBattle.game__bsa__ActionVerbContainerSelector.bgyml";
    const DARTS: [&str; 3] = ["BasicAttack:once", "BasicAttack:twice", "BasicAttack:thrice"];

    fn romfs() -> Option<Romfs> {
        let dir: PB = ootrr_game::test_romfs::path();
        if !dir.join("Pack").is_dir() {
            return None;
        }
        Romfs::open(&dir).ok()
    }

    fn rows_at(es: &[Entry], path: &str) -> Vec<Nd> {
        let y: By = By::parse(&find_entry(es, path).unwrap().data).unwrap();
        y.root.get(ROWS).and_then(Nd::as_arr).unwrap().to_vec()
    }

    fn built(rf: &mut Romfs, es: &[Entry], values: &str) -> Result<Applied, Fail> {
        let raw: String = format!(r#"{{"format":2,"enemy":"{ENEMY}","base":"{ENEMY}","changes":[{{"op":"behavior","id":"x","card":"selector_equalize","values":{values}}}]}}"#);
        apply_recipe(es, &parse(&raw).unwrap(), rf)
    }

    #[test]
    fn feat_selector_equalize_clears_conditions_and_evens_weights_of_named_rows_only() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(ENEMY)).unwrap()).unwrap();
        let was: Vec<Nd> = rows_at(&es, VANILLA);
        let ap: Applied = built(&mut rf, &es, r#"{"selector":"LandBattle","commands":["BasicAttack:once","BasicAttack:twice","BasicAttack:thrice"],"weight":2.5}"#).unwrap();
        let own: Vec<&String> = ap.own.iter().filter(|p| p.ends_with(SELECTOR_FILE)).collect();
        assert_eq!(own.len(), 1);
        let now: Vec<Nd> = rows_at(&ap.entries, own[0]);
        assert_eq!(now.len(), was.len());
        let mut changed: usize = 0;
        for (new, old) in now.iter().zip(&was) {
            if !DARTS.iter().any(|c| runs(old, c)) {
                assert_eq!(new, old);
                continue;
            }
            assert!(old.get("PickConditions").and_then(Nd::as_arr).is_some_and(|x| !x.is_empty()));
            let mut want: Nd = old.clone();
            want.set("PickConditions", Nd::Arr(Vec::new()));
            want.set("RandomWeight", Nd::F32(2.5));
            assert_eq!(new, &want);
            changed += 1;
        }
        assert_eq!(changed, DARTS.len());
        assert_eq!(find_entry(&ap.entries, VANILLA).unwrap().data, find_entry(&es, VANILLA).unwrap().data);
        let used: String = pk::work(own[0]);
        let wired: bool = ap.own.iter().filter(|p| p.starts_with("Game/BSA/ActionSeqContainer/")).any(|p| {
            let y: By = By::parse(&find_entry(&ap.entries, p).unwrap().data).unwrap();
            y.root
                .get("ActionSeqs")
                .and_then(Nd::as_arr)
                .is_some_and(|xs| xs.iter().any(|x| x.get("ActionVerbContainerSelectorPath").and_then(Nd::as_str) == Some(used.as_str())))
        });
        assert!(wired, "{used} is not used by the fight");
    }

    #[test]
    fn feat_selector_equalize_refuses_missing_rows_and_bad_values() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(ENEMY)).unwrap()).unwrap();
        for values in [
            r#"{"commands":["BasicAttack:once"]}"#,
            r#"{"selector":"LandBattle"}"#,
            r#"{"selector":"LandBattle","commands":[]}"#,
            r#"{"selector":"NoSuchSelector","commands":["BasicAttack:once"]}"#,
            r#"{"selector":"LandBattle","commands":["BasicAttack:once","BasicAttack:never"]}"#,
            r#"{"selector":"LandBattle","commands":["BasicAttack:once"],"weight":0}"#,
            r#"{"selector":"LandBattle","commands":["BasicAttack:once"],"weight":100.5}"#,
        ] {
            let out: Result<Applied, Fail> = built(&mut rf, &es, values);
            assert!(matches!(out, Err(Fail::Refused(ref x)) if x.kind == Kind::BadValue), "{values} was not refused");
        }
    }

    #[test]
    fn feat_selector_equalize_names_rows_by_verb_and_exact_variation() {
        let row: Nd = Nd::Map(vec![(
            "ActionList".to_string(),
            Nd::Arr(vec![Nd::Map(vec![
                ("ActionVerb".to_string(), Nd::U32(murmur3_32(b"BasicAttack", 0))),
                ("ActionVerbVariation".to_string(), Nd::Str("once".to_string())),
            ])]),
        )]);
        assert!(runs(&row, "BasicAttack:once"));
        assert!(!runs(&row, "BasicAttack"));
        assert!(!runs(&row, "BasicAttack:firstonce"));
        assert!(!runs(&row, "Wait:once"));
    }
}
