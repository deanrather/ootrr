use super::super::{stage_many, Applied};
use super::combat::slot_hash;
use super::*;
use crate::fight::recipe::{parse, Layers, Recipe};

const KINDS: [&str; 2] = ["Enemy_Guay", "Enemy_Guay_Fixed"];
const MOVES: [&str; 4] = ["Double", "Plunge", "FireSpit", "Storm"];
const INVOKE: &str = "ExecuteBSAInvokeActionVerbWithArgs";
const COUNTER: &str = "ExecuteGenericCounter";
const RETURN_HOME: i32 = 208;
const CHILDREN: usize = 2;

fn romfs() -> Option<Romfs> {
    let dir: std::path::PathBuf = ootrr_game::test_romfs::path();
    if !dir.join("Pack").is_dir() {
        return None;
    }
    Romfs::open(&dir).ok()
}

fn shipped(enemy: &str) -> Recipe {
    let file: std::path::PathBuf = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../data/behaviors/{enemy}.json"));
    parse(&std::fs::read_to_string(file).unwrap()).unwrap()
}

fn pack(rf: &mut Romfs, enemy: &str) -> Vec<Entry> {
    sarc::parse(&rf.read_zs(&pk::pack_of(enemy)).unwrap()).unwrap()
}

fn built(rf: &mut Romfs, enemy: &str, on: bool) -> (Vec<Entry>, Applied) {
    let es: Vec<Entry> = pack(rf, enemy);
    let r: Recipe = Layers::enhanced(on).resolve(&shipped(enemy)).unwrap();
    let ap: Applied = crate::fight::apply::apply(&es, &r, rf).unwrap();
    (es, ap)
}

fn own_graph(ap: &Applied, suffix: &str) -> Ainb {
    let paths: Vec<&String> = ap.own.iter().filter(|p| p.ends_with(suffix)).collect();
    let &[path] = paths.as_slice() else { panic!("{suffix}: {paths:?}") };
    Ainb::parse(&find_entry(&ap.entries, path).unwrap().data).unwrap()
}

fn kids(a: &Ainb, i: usize) -> Vec<usize> {
    a.params[i].group(CHILDREN).iter().map(|p| p.a as usize).collect()
}

fn under(a: &Ainb, top: usize) -> Vec<usize> {
    let mut out: Vec<usize> = vec![top];
    let mut at: usize = 0;
    while at < out.len() {
        for k in kids(a, out[at]) {
            if !out.contains(&k) {
                out.push(k);
            }
        }
        at += 1;
    }
    out
}

fn reached(a: &Ainb) -> Vec<usize> {
    under(a, a.cmd_root("Root").unwrap())
}

fn named(a: &Ainb, within: &[usize], name: &str) -> Vec<usize> {
    within.iter().copied().filter(|&i| a.el_name(i) == name).collect()
}

fn component(es: &[Entry], from: &str, key: &str) -> By {
    let path: String = refd_opt(es, from, &format!("Components/{key}")).unwrap();
    By::parse(&find_entry(es, &path).unwrap().data).unwrap()
}

#[test]
fn feat_guay_recipes_are_registered_and_share_one_moveset() {
    let [guay, fixed]: [Recipe; 2] = KINDS.map(shipped);
    assert_eq!(guay.enhanced, fixed.enhanced);
    assert_eq!(guay.enhanced.len(), 5);
    for enemy in KINDS {
        assert!(crate::custom_enemies::IN_PLACE_RECIPES.iter().any(|(e, _)| *e == enemy), "{enemy}");
    }
}

#[test]
fn feat_guay_movesets_change_only_perception_when_enhanced_is_off() {
    for enemy in KINDS {
        assert_eq!(Layers::enhanced(false).resolve(&shipped(enemy)).unwrap().changes.len(), 1, "{enemy}");
    }
    let Some(mut rf) = romfs() else { return };
    for enemy in KINDS {
        let (es, ap): (Vec<Entry>, Applied) = built(&mut rf, enemy, false);
        let actor: String = pk::actor_file(enemy);
        assert!(ap.own.iter().all(|p| p.contains(SIGHT) || *p == actor) && ap.extra_packs.is_empty(), "{enemy} {:?}", ap.own);
        assert_eq!(ap.entries.len(), es.len() + 1, "{enemy}");
        for e in es.iter().filter(|e| e.name != actor) {
            assert!(find_entry(&ap.entries, &e.name).unwrap().data == e.data, "{enemy} {}", e.name);
        }
    }
}

#[test]
fn feat_guay_enhanced_graphs_audit_clean_in_every_pack_and_keep_the_vanilla_files() {
    let Some(mut rf) = romfs() else { return };
    for enemy in KINDS {
        let (es, ap): (Vec<Entry>, Applied) = built(&mut rf, enemy, true);
        assert!(ap.notes.is_empty(), "{enemy} {:?}", ap.notes);
        assert!(ap.extra_packs.len() >= 2, "{enemy}");
        let mut seen: usize = 0;
        for e in ap.entries.iter().chain(ap.extra_packs.iter().flat_map(|p| &p.entries)).filter(|e| e.name.ends_with(".ainb")) {
            let a: Ainb = Ainb::parse(&e.data).unwrap();
            assert!(audit(&a).is_empty(), "{enemy} {}: {:?}", e.name, audit(&a));
            seen += 1;
        }
        assert!(seen > 0, "{enemy}");
        for e in es.iter().filter(|e| e.name != pk::actor_file(enemy)) {
            assert!(find_entry(&ap.entries, &e.name).unwrap().data == e.data, "{enemy} {}", e.name);
        }
    }
}

#[test]
fn feat_guay_fight_dispatches_every_move_without_the_flight_home() {
    let Some(mut rf) = romfs() else { return };
    for enemy in KINDS {
        let (_, ap): (Vec<Entry>, Applied) = built(&mut rf, enemy, true);
        let root: Ainb = own_graph(&ap, ".action.root.ainb");
        let fight: Ainb = own_graph(&ap, ".actionseq.root.ainb");
        let live: Vec<usize> = reached(&fight);
        let invokes: Vec<usize> = named(&fight, &live, INVOKE);
        for name in MOVES {
            assert!(root.cmd_root(&format!("BasicAttack:{name}")).is_some(), "{enemy} {name}");
            let hits: Vec<usize> = invokes.iter().copied().filter(|&i| fight.in_str(i, "ActionVerbVariation") == Some(name)).collect();
            assert_eq!(hits.len(), 1, "{enemy} {name}");
            assert_eq!(fight.in_s32(hits[0], "ActionVerb"), Some(112), "{enemy} {name}");
        }
        assert!(invokes.iter().any(|&i| fight.in_s32(i, "ActionVerb") == Some(112) && fight.in_str(i, "ActionVerbVariation") == Some("")), "{enemy}");
        assert!(invokes.iter().all(|&i| fight.in_s32(i, "ActionVerb") != Some(RETURN_HOME)), "{enemy}");
        let gates: Vec<usize> = named(&fight, &live, "SelectorGameBalanceAttackPermission");
        assert_eq!(gates.iter().map(|&i| fight.in_s32(i, "AttackPermissionLimit")).collect::<Vec<_>>(), [Some(4)], "{enemy}");
    }
}

#[test]
fn feat_guay_params_hold_both_shooter_slots_and_the_longer_battle_distance() {
    let Some(mut rf) = romfs() else { return };
    for enemy in KINDS {
        let (es, ap): (Vec<Entry>, Applied) = built(&mut rf, enemy, true);
        let actor: String = pk::actor_file(enemy);
        let shooter: By = component(&ap.entries, &actor, "ShooterRef");
        let slots: Vec<Option<u32>> = shooter.root.get("ShootableActorSettings").and_then(Nd::as_arr).unwrap().iter().map(slot_hash).collect();
        assert_eq!(slots, ["FireBall", "Thunder"].map(|s| Some(murmur3_32(s.as_bytes(), 0))), "{enemy}");
        let table = |es: &[Entry]| -> Option<Nd> {
            let gpt: String = refd_opt(es, &actor, "Components/GameParameterTableRef").unwrap();
            component(es, &gpt, "EnemyCommonParam").root.get("KeepBattleDistance").cloned()
        };
        assert_eq!((table(&es), table(&ap.entries)), (Some(Nd::F32(18.0)), Some(Nd::F32(40.0))), "{enemy}");
    }
}

#[test]
fn feat_guay_dives_climb_away_between_passes_and_end_in_an_opening() {
    let Some(mut rf) = romfs() else { return };
    for enemy in KINDS {
        let (_, ap): (Vec<Entry>, Applied) = built(&mut rf, enemy, true);
        let a: Ainb = own_graph(&ap, ".action.root.ainb");
        for (name, climb, frames, steps) in [("Double", 1, 65.0, 4), ("Plunge", 0, 55.0, 3)] {
            let row: Vec<usize> = kids(&a, a.cmd_root(&format!("BasicAttack:{name}")).unwrap());
            assert_eq!(row.len(), steps, "{enemy} {name}");
            let retreat: Vec<usize> = under(&a, row[climb]);
            assert!(retreat.iter().any(|&i| a.prop_f32(i, "SpeedMps") == Some(6.5)), "{enemy} {name}");
            let timers = |ids: &[usize]| -> Vec<Option<f32>> { named(&a, ids, COUNTER).into_iter().map(|i| a.prop_f32(i, "BaseFrameTime")).collect() };
            assert_eq!(timers(&retreat), [Some(frames)], "{enemy} {name}");
            assert_eq!(timers(&under(&a, row[steps - 1])), [Some(48.0)], "{enemy} {name}");
        }
    }
}

#[test]
fn feat_guay_packs_and_projectiles_get_size_table_entries() {
    let Some(mut rf) = romfs() else { return };
    let rst: crate::rsizetable::Rst = crate::rsizetable::load(&mut rf).unwrap();
    let recipes: Vec<Recipe> = KINDS.iter().map(|k| Layers::enhanced(true).resolve(&shipped(k)).unwrap()).collect();
    let refs: Vec<&Recipe> = recipes.iter().collect();
    let (made, _): (pk::Made, Vec<Note>) = stage_many(&mut rf, &|_| None, &rst, &refs).unwrap();
    for enemy in KINDS {
        let (_, ap): (Vec<Entry>, Applied) = built(&mut rf, enemy, true);
        for p in &ap.own {
            assert!(made.sizes.iter().any(|(k, _)| k == p), "{enemy} {p}");
        }
        for x in &ap.extra_packs {
            assert!(made.outs.iter().any(|o| o.path == pk::pack_of(&x.actor)), "{enemy} {}", x.actor);
        }
    }
}
