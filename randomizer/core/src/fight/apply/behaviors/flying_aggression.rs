use super::feints::{fight_graphs, seq_graph_paths};
use super::*;

const PERMISSION: &str = "SelectorGameBalanceAttackPermission";
const LIMIT: &str = "AttackPermissionLimit";
const INVOKE: &str = "ExecuteBSAInvokeActionVerbWithArgs";
const RETURN_HOME: i32 = 208;
const SEQUENCE: u16 = 2;
const CHILDREN: usize = 2;
const KEEP_DISTANCE: &str = "KeepBattleDistance";

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "flying_aggression",
    name: "Flying Aggression",
    summary: "Let more of a flock attack at once, keep a flier in the fight after its attack instead of flying home, and make it follow the target further.",
    params: &[
        ParamDef { key: "attack_permission_limit", title: "Attackers at once", unit: Unit::None, ty: Type::S32, default: ParamDefault::S32(4), tried: Tried::No, choices: &[], note: "1 to 20 enemies that may attack the same target at once." },
        ParamDef { key: "skip_return_home", title: "Skip the flight home", unit: Unit::None, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::No, choices: &[], note: "Drop the forced flight home (ForceReturnHome) that ends the attack sequence. Leaving the territory or the room still sends the enemy home. Turn it off for an enemy without that step." },
        ParamDef { key: "keep_battle_distance", title: "Battle distance", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(40.0), tried: Tried::No, choices: &[], note: "0 to 100 metres from the target before the enemy gives up the fight. 0 keeps the enemy's own distance." },
    ],
    heap_extra: 0,
};

fn set_limit(a: &mut Ainb, limit: i32) -> Res<usize> {
    let gates: Vec<usize> = a.find_els(PERMISSION);
    for &i in &gates {
        a.force_s32(i, LIMIT, limit)?;
    }
    Ok(gates.len())
}

fn drop_return_home(a: &mut Ainb) -> Res<usize> {
    let mut dropped: usize = 0;
    for home in a.find_els(INVOKE) {
        if a.in_s32(home, "ActionVerb") != Some(RETURN_HOME) {
            continue;
        }
        for (parent, _) in a.parents_of(home) {
            let kids: &[Plug] = a.params[parent].group(CHILDREN);
            let last: usize = kids.len().saturating_sub(1);
            if a.el_type(parent) != SEQUENCE || last == 0 || kids[last].a as usize != home {
                continue;
            }
            a.params[parent].remove_plug(CHILDREN, last)?;
            dropped += 1;
        }
    }
    Ok(dropped)
}

pub(super) fn apply(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let refuse = |why: String| Refusal::new(Kind::BadValue, format!("{}: {why}", n.enemy)).at_change(at).at_card(CARD.id);
    let limit: i32 = param_s32(&CARD, values, "attack_permission_limit", at)?;
    let skip_home: bool = param_bool(&CARD, values, "skip_return_home", at)?;
    let distance: f32 = param_f32(&CARD, values, "keep_battle_distance", at)?;
    if !(1..=20).contains(&limit) {
        return Err(refuse("use 1 to 20 for attack_permission_limit".into()).into());
    }
    if !(0.0..=100.0).contains(&distance) {
        return Err(refuse("use 0 to 100 for keep_battle_distance".into()).into());
    }
    let mut gates: usize = 0;
    let mut dropped: usize = 0;
    let global: Vec<Entry> = read_global(rf, st)?;
    let mut paths: Vec<String> = fight_graphs(es, n, st);
    for p in seq_graph_paths(es) {
        if !paths.contains(&p) {
            paths.push(p);
        }
    }
    for path in paths {
        let known: Option<Ainb> = match st.ainbs.get(&path) {
            Some((_, a)) => Some(a.clone()),
            None => es.iter().chain(&global).find(|e| e.name == path).map(|e| Ainb::parse(&e.data)).transpose()?,
        };
        let Some(mut patched): Option<Ainb> = known else {
            continue;
        };
        let found: usize = set_limit(&mut patched, limit)?;
        if found == 0 {
            continue;
        }
        gates += found;
        if skip_home {
            dropped += drop_return_home(&mut patched)?;
        }
        let own: String = ensure_global_or_pack_ainb(es, rf, n, st, &path, CARD.id)?;
        let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&path).ok_or(E::Format("Missing fight graph"))?;
        *a = patched;
        st.repoint_ainb(es, n, &path, &own, &mut BS::new())?;
    }
    if gates == 0 {
        return Err(refuse(format!("no fight graph has a {PERMISSION}")).into());
    }
    if skip_home && dropped == 0 {
        return Err(refuse("no attack sequence ends with a flight home, so turn skip_return_home off".into()).into());
    }
    if distance > 0.0 {
        let param: String = st.resolve_and_wire_data(es, n, ENEMY_COMMON, at)?;
        let (_, y): &mut (String, By) = st.bymls.get_mut(&param).ok_or(E::Format("flying_aggression: EnemyCommonParam missing"))?;
        y.root.set(KEEP_DISTANCE, Nd::F32(distance));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::apply::{apply as apply_recipe, Applied};
    use crate::fight::recipe::{parse, Recipe};

    const GUAY: &str = "Enemy_Guay";

    fn romfs() -> Option<Romfs> {
        let dir: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !dir.join("Pack").is_dir() {
            return None;
        }
        Romfs::open(&dir).ok()
    }

    fn run(rf: &mut Romfs, enemy: &str, values: &str) -> Result<Applied, Fail> {
        let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(enemy)).unwrap()).unwrap();
        let text: String = format!(r#"{{"format":2,"enemy":"{enemy}","base":"{enemy}","changes":[{{"op":"behavior","id":"flock","card":"flying_aggression","values":{{{values}}}}}]}}"#);
        let r: Recipe = parse(&text).unwrap();
        apply_recipe(&es, &r, rf)
    }

    fn fight(ap: &Applied) -> Ainb {
        let e: &Entry = ap.entries.iter().find(|e| ap.own.contains(&e.name) && e.name.ends_with(".actionseq.root.ainb")).unwrap();
        Ainb::parse(&e.data).unwrap()
    }

    fn homes(a: &Ainb) -> usize {
        a.find_els(INVOKE).into_iter().filter(|&i| a.in_s32(i, "ActionVerb") == Some(RETURN_HOME)).map(|i| a.parents_of(i).len()).sum()
    }

    fn limits(a: &Ainb) -> Vec<Option<i32>> {
        a.find_els(PERMISSION).into_iter().map(|i| a.in_s32(i, LIMIT)).collect()
    }

    #[test]
    fn feat_flying_aggression_leaves_the_granted_sequence_shaped_like_the_keese_one() {
        let Some(mut rf) = romfs() else { return };
        let ours: Ainb = fight(&run(&mut rf, GUAY, "").unwrap());
        assert!(audit(&ours).is_empty(), "{:?}", audit(&ours));
        assert_eq!((limits(&ours), homes(&ours)), (vec![Some(4)], 0));
        let global: Vec<Entry> = sarc::parse(&rf.read_zs(GLOBAL).unwrap()).unwrap();
        let mut packs: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of("Enemy_Keese")).unwrap()).unwrap();
        packs.extend(global);
        let keese: Ainb = Ainb::parse(&find_entry(&packs, "AI/Enemy_Keese_TurnMoveAndAttack.actionseq.root.ainb").unwrap().data).unwrap();
        let shape = |a: &Ainb| -> (Vec<Option<i32>>, Vec<(String, Option<i32>, Option<i32>)>) {
            let gate: usize = a.find_els(PERMISSION)[0];
            let seq: usize = a.params[gate].group(CHILDREN).iter().find(|p| a.pool.get(p.b) == Some("AttackPermissionGranted")).unwrap().a as usize;
            let policies: Vec<Option<i32>> = ["BusyPolicy", "PlayPolicy", "ResultPolicy"].iter().map(|k| a.prop_s32(seq, k)).collect();
            let steps: Vec<(String, Option<i32>, Option<i32>)> = a.params[seq]
                .group(CHILDREN)
                .iter()
                .map(|p| (a.el_name(p.a as usize).to_string(), a.in_s32(p.a as usize, "ActionVerb"), a.prop_s32(p.a as usize, "ResultPolicy")))
                .collect();
            (policies, steps)
        };
        assert_eq!(shape(&ours), shape(&keese));
    }

    #[test]
    fn feat_flying_aggression_keeps_the_flight_home_and_distance_when_told_to() {
        let Some(mut rf) = romfs() else { return };
        let ap: Applied = run(&mut rf, GUAY, r#""attack_permission_limit":2,"skip_return_home":false,"keep_battle_distance":0"#).unwrap();
        let a: Ainb = fight(&ap);
        assert_eq!((limits(&a), homes(&a)), (vec![Some(2)], 1));
        assert!(!ap.own.iter().any(|p| p.contains("EnemyCommonParam")), "{:?}", ap.own);
    }

    #[test]
    fn feat_flying_aggression_refuses_bad_values_and_enemies_it_cannot_change() {
        let Some(mut rf) = romfs() else { return };
        for (enemy, values, why) in [
            (GUAY, r#""attack_permission_limit":0"#, "1 to 20"),
            (GUAY, r#""attack_permission_limit":21"#, "1 to 20"),
            (GUAY, r#""keep_battle_distance":-1"#, "0 to 100"),
            (GUAY, r#""keep_battle_distance":101"#, "0 to 100"),
            ("Enemy_Keese", "", "turn skip_return_home off"),
            ("Enemy_ShellBlade", "", "no fight graph has a SelectorGameBalanceAttackPermission"),
        ] {
            match run(&mut rf, enemy, values) {
                Err(Fail::Refused(e)) => assert!(e.text.contains(why), "{enemy} {values}: {}", e.text),
                Err(e) => panic!("{enemy} {values}: {e}"),
                Ok(_) => panic!("{enemy} {values} was accepted"),
            }
        }
        assert_eq!(limits(&fight(&run(&mut rf, "Enemy_Keese", r#""skip_return_home":false"#).unwrap())), vec![Some(4)]);
    }
}
