use super::feints::own_container;
use super::*;
use crate::fight::apply::resolve_ref;

const EXTRA: &str = "AddActionVerbContSelectorPaths";
const CONTAINERS: &str = "Game/BSA/ActionSeqContainer/";

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "donor_selector",
    name: "Donor Action Selector",
    summary: "Give the LandBattle action sequence a named ActionVerbContainerSelector its shared graph asks for, copied from a donor enemy that runs the same graph.",
    params: &[
        ParamDef { key: "donor_actor", title: "Donor enemy", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Required. Enemy whose fight runs the same graph and has the selector, for example Enemy_Stalfos." },
        ParamDef { key: "key", title: "Selector key", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str(""), tried: Tried::No, choices: &[], note: "Required. Name the graph looks the selector up by, for example CoopAlly. An enemy that already has it is left alone." },
    ],
    heap_extra: 0,
};

fn rows(es: &[Entry], asc: &str) -> Vec<Nd> {
    find_entry(es, asc)
        .ok()
        .and_then(|e| By::parse(&e.data).ok())
        .and_then(|y| y.root.get("ActionSeqs").and_then(Nd::as_arr).map(<[Nd]>::to_vec))
        .unwrap_or_default()
}

fn selector_of(row: &Nd, key: &str) -> Option<String> {
    row.get(EXTRA)?.get(key)?.as_str().and_then(resolve_ref)
}

pub(super) fn apply(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let refuse = |why: String| -> Refusal { Refusal::new(Kind::BadValue, format!("{}: {why}", n.enemy)).at_change(at).at_card(CARD.id) };
    let donor_actor: String = param_str(&CARD, values, "donor_actor", at)?;
    let key: String = param_str(&CARD, values, "key", at)?;
    if donor_actor.is_empty() || key.is_empty() {
        return Err(refuse("donor_actor and key are both required".into()).into());
    }
    let asc: &str = n.asc.as_deref().ok_or_else(|| refuse("no LandBattle action sequences".into()))?;
    let donor: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(&donor_actor))?)?;
    let offers: Vec<(Nd, String)> = donor
        .iter()
        .filter(|e| e.name.starts_with(CONTAINERS))
        .flat_map(|e| rows(&donor, &e.name))
        .filter_map(|row| Some((row.get("AinPath")?.clone(), selector_of(&row, &key)?)))
        .collect();
    let picks: Vec<(usize, bool, String)> = rows(es, asc)
        .iter()
        .enumerate()
        .filter_map(|(i, row)| {
            let (_, path): &(Nd, String) = offers.iter().find(|(graph, _)| row.get("AinPath") == Some(graph))?;
            Some((i, selector_of(row, &key).is_some(), path.clone()))
        })
        .collect();
    if picks.is_empty() {
        return Err(refuse(format!("{donor_actor} has no {key:?} selector for a graph this fight runs")).into());
    }
    for (i, _, path) in picks.into_iter().filter(|(_, has, _)| !has) {
        let mut next: Option<String> = Some(path.clone());
        while let Some(p) = next.filter(|p| !es.iter().any(|e| e.name == *p)) {
            let data: &[u8] = &find_entry(&donor, &p)?.data;
            next = By::parse(data)?.root.get("$parent").and_then(Nd::as_str).and_then(resolve_ref);
            st.add_raw(p, data.to_vec());
        }
        own_container(es, n, st, asc)?;
        let extra: &mut Nd = st
            .bymls
            .get_mut(asc)
            .and_then(|(_, y)| y.root.get_mut("ActionSeqs"))
            .and_then(Nd::as_arr_mut)
            .and_then(|seqs| seqs.get_mut(i))
            .and_then(|row| row.get_mut(EXTRA))
            .ok_or(E::Format("LandBattle action sequence has no selector map"))?;
        extra.set(&key, Nd::Str(pk::work(&path)));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap as BM;
    use std::path::PathBuf as PB;

    use super::*;
    use crate::fight::apply::{apply as apply_recipe, battle_asc, Applied};
    use crate::fight::recipe::{Change, Recipe, FORMAT_V2};
    use crate::fight::standalone::{build_enemies, BuildEnemiesOpts, BuiltEnemies};

    const VARIANTS: [&str; 4] = ["Enemy_Stalfos", "Enemy_Stalfos_ForChild", "Enemy_Stalfos_Weak", "Enemy_Stalfos_AlwaysRespawn"];
    const COOP: &str = "CoopAlly";

    fn game() -> Option<PB> {
        let dir: PB = ootrr_game::test_romfs::path();
        dir.join("Pack").is_dir().then_some(dir)
    }

    fn pack(rf: &mut Romfs, enemy: &str) -> Vec<Entry> {
        sarc::parse(&rf.read_zs(&pk::pack_of(enemy)).unwrap()).unwrap()
    }

    fn fight_selectors(es: &[Entry], enemy: &str) -> BM<String, String> {
        let bsa: String = refd_opt(es, &pk::actor_file(enemy), "Components/BSARef").unwrap();
        let sched: String = refd_opt(es, &bsa, "SchedulerParamPath").unwrap();
        let asc: String = battle_asc(es, &sched).unwrap();
        let fights: Vec<Nd> = rows(es, &asc).into_iter().filter(|r| r.get(EXTRA).is_some_and(|x| matches!(x, Nd::Map(m) if !m.is_empty()))).collect();
        assert_eq!(fights.len(), 1, "{enemy}: {asc}");
        let Some(Nd::Map(extra)) = fights[0].get(EXTRA) else { panic!("{enemy}: {asc}") };
        extra.iter().map(|(k, v)| (k.clone(), resolve_ref(v.as_str().unwrap()).unwrap())).collect()
    }

    fn recipe(enemy: &str, donor: &str, key: &str) -> Recipe {
        let values: Vec<(String, J)> = vec![("donor_actor".to_string(), J::from(donor)), ("key".to_string(), J::from(key))];
        Recipe {
            format: FORMAT_V2,
            enemy: enemy.to_string(),
            base: enemy.to_string(),
            changes: vec![Change::Behavior { id: CARD.id.to_string(), card: CARD.id.to_string(), values }],
            enhanced: Vec::new(),
            multiplayer: Vec::new(),
            inherit_base_layers: true,
            layout: None,
        }
    }

    #[test]
    fn bug_stalfos_fighting_beside_an_ally_crashes_on_a_missing_coop_selector() {
        let Some(dir) = game() else { return };
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        for enhanced in [false, true] {
            let load: PB = std::env::temp_dir().join(format!("ootrr-stalfos-coop-{}-{enhanced}", std::process::id()));
            std::fs::create_dir_all(&load).unwrap();
            let opts: BuildEnemiesOpts = BuildEnemiesOpts { enhanced, strict_behaviors: true, only: VARIANTS.map(str::to_string).to_vec(), ..Default::default() };
            let built: BuiltEnemies = build_enemies(&dir, &load, "stalfos-coop", &opts).unwrap();
            for enemy in VARIANTS {
                let z: Vec<u8> = std::fs::read(built.root.join("romfs").join(pk::pack_of(enemy))).unwrap();
                let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&z).unwrap()).unwrap();
                let selectors: BM<String, String> = fight_selectors(&es, enemy);
                assert!(selectors.contains_key(COOP), "{enemy} enhanced={enhanced}: {selectors:?}");
                assert_eq!(selectors.len(), 4, "{enemy} enhanced={enhanced}: {selectors:?}");
                for (key, path) in &selectors {
                    let mut next: Option<String> = Some(path.clone());
                    while let Some(p) = next {
                        let e: &Entry = es.iter().find(|e| e.name == p).unwrap_or_else(|| panic!("{enemy} enhanced={enhanced}: {key} names missing {p}"));
                        next = By::parse(&e.data).unwrap().root.get("$parent").and_then(Nd::as_str).and_then(resolve_ref);
                    }
                }
                let mut graphs: usize = 0;
                for e in es.iter().filter(|e| e.name.ends_with(".ainb")) {
                    let a: Ainb = Ainb::parse(&e.data).unwrap();
                    assert!(audit(&a).is_empty(), "{enemy} enhanced={enhanced} {}: {:?}", e.name, audit(&a));
                    graphs += 1;
                }
                assert!(graphs > 0, "{enemy} enhanced={enhanced}");
            }
            std::fs::remove_dir_all(&load).unwrap();
        }
    }

    #[test]
    fn feat_donor_selector_adds_only_the_missing_key_and_leaves_a_complete_enemy_alone() {
        let Some(dir) = game() else { return };
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let donor: Vec<Entry> = pack(&mut rf, "Enemy_Stalfos");
        let es: Vec<Entry> = pack(&mut rf, "Enemy_Stalfos_ForChild");
        let was: BM<String, String> = fight_selectors(&es, "Enemy_Stalfos_ForChild");
        assert!(!was.contains_key(COOP), "the game's own pack now has the selector");
        let ap: Applied = apply_recipe(&es, &recipe("Enemy_Stalfos_ForChild", "Enemy_Stalfos", COOP), &mut rf).unwrap();
        let mut now: BM<String, String> = fight_selectors(&ap.entries, "Enemy_Stalfos_ForChild");
        let path: String = now.remove(COOP).unwrap();
        assert_eq!(now, was);
        assert_eq!(path, fight_selectors(&donor, "Enemy_Stalfos")[COOP]);
        assert_eq!(find_entry(&ap.entries, &path).unwrap().data, find_entry(&donor, &path).unwrap().data);
        assert!(!ap.own.contains(&path));

        let whole: Applied = apply_recipe(&donor, &recipe("Enemy_Stalfos", "Enemy_Stalfos", COOP), &mut rf).unwrap();
        assert!(whole.own.is_empty(), "{:?}", whole.own);
    }

    #[test]
    fn feat_donor_selector_refuses_a_donor_without_the_key_or_the_graph() {
        let Some(dir) = game() else { return };
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let es: Vec<Entry> = pack(&mut rf, "Enemy_Stalfos_ForChild");
        for (donor, key) in [("", COOP), ("Enemy_Stalfos", ""), ("Enemy_Stalfos", "NoSuchKey"), ("Enemy_Dinolfos", COOP)] {
            let out: Result<Applied, Fail> = apply_recipe(&es, &recipe("Enemy_Stalfos_ForChild", donor, key), &mut rf);
            assert!(matches!(out, Err(Fail::Refused(ref x)) if x.kind == Kind::BadValue), "{donor:?} {key:?} was not refused");
        }
    }

    #[test]
    fn feat_a_donor_named_in_a_recipes_standard_changes_is_a_required_game_file() {
        assert!(crate::custom_enemies::donor_sources().contains(&pk::pack_of("Enemy_Stalfos")));
    }
}
