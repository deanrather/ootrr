use std::collections::BTreeMap as BM;

use super::super::{resolve_ref, stage_many, Applied, ExtraPack};
use super::steer::VEC3;
use super::*;
use crate::ainb::build::PTR;
use crate::fight::recipe::{parse, Change, Layers, Recipe};
use crate::pickup_pack::rows;

const GREY: &str = "Enemy_Wolfos";
const WHITE: &str = "Enemy_Wolfos_White";
const DONOR: &str = "PoeHyrule_Bullet_FireBall";
const FIELD_DONOR: &str = "Twinrova_Bullet_IceField";
const ICE_USER: &str = "Twinrova_Bullet_IceBullet";
const COUNTER: &str = "ExecuteGenericCounter";
const PLAY: &str = "ExecuteASPlay";
const FIRE: u32 = 1_305_706_849;
const ICE: u32 = 2_817_341_698;
const CHILDREN: usize = 2;

type Shape = Vec<(usize, usize, String, String)>;

fn romfs() -> Option<Romfs> {
    let dir: std::path::PathBuf = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from)?;
    if dir.is_dir() { Romfs::open(&dir).ok() } else { None }
}

fn pack(rf: &mut Romfs, actor: &str) -> Vec<Entry> {
    sarc::parse(&rf.read_zs(&pk::pack_of(actor)).unwrap()).unwrap()
}

fn recipe(enemy: &str, enhanced: bool) -> Recipe {
    let file: std::path::PathBuf = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../data/behaviors/{enemy}.json"));
    Layers::enhanced(enhanced).resolve(&parse(&std::fs::read_to_string(file).unwrap()).unwrap()).unwrap()
}

fn built(rf: &mut Romfs, enemy: &str) -> (Vec<Entry>, Applied) {
    let es: Vec<Entry> = pack(rf, enemy);
    let ap: Applied = crate::fight::apply::apply(&es, &recipe(enemy, true), rf).unwrap();
    (es, ap)
}

fn graph(es: &[Entry], path: &str) -> Ainb {
    Ainb::parse(&find_entry(es, path).unwrap().data).unwrap()
}

fn action_root(ap: &Applied) -> Ainb {
    let path: &String = ap.own.iter().find(|p| p.ends_with(".action.root.ainb")).unwrap();
    graph(&ap.entries, path)
}

fn fight_path(ap: &Applied) -> &String {
    ap.own.iter().find(|p| p.ends_with(".ainb") && p.contains("LandBattle")).unwrap()
}

fn fight_graph(ap: &Applied) -> Ainb {
    graph(&ap.entries, fight_path(ap))
}

fn shipped_fight(rf: &mut Romfs, enemy: &str) -> Ainb {
    let mut es: Vec<Entry> = pack(rf, enemy);
    let n: Names = Names::of(&es, &recipe(enemy, true)).unwrap();
    let st: State = State::new(None);
    let path: String = super::feints::fight_graphs(&es, &n, &st).into_iter().next().unwrap();
    es.extend(sarc::parse(&rf.read_zs(GLOBAL).unwrap()).unwrap());
    graph(&es, &path)
}

fn kids(a: &Ainb, i: usize) -> Vec<usize> {
    a.params[i].group(CHILDREN).iter().map(|p| p.a as usize).collect()
}

fn under(a: &Ainb, top: usize) -> Vec<usize> {
    let mut out: Vec<usize> = vec![top];
    let mut at: usize = 0;
    while at < out.len() {
        for i in kids(a, out[at]) {
            if !out.contains(&i) {
                out.push(i);
            }
        }
        at += 1;
    }
    out
}

fn only(a: &Ainb, within: &[usize], name: &str) -> usize {
    let hits: Vec<usize> = within.iter().copied().filter(|&i| a.el_name(i) == name).collect();
    assert_eq!(hits.len(), 1, "{name}");
    hits[0]
}

fn posed(a: &Ainb, step: usize) -> (Option<f32>, Option<&str>) {
    let direct: Vec<usize> = kids(a, step);
    let parts: Vec<usize> = under(a, step);
    let timer: usize = if direct.iter().any(|&i| a.el_name(i) == COUNTER) {
        only(a, &direct, COUNTER)
    } else {
        only(a, &parts, COUNTER)
    };
    (a.prop_f32(timer, "BaseFrameTime"), a.prop_str(only(a, &parts, PLAY), "ASCommand"))
}

fn steps(a: &Ainb, command: &str) -> Vec<usize> {
    kids(a, a.cmd_root(command).unwrap())
}

fn source(a: &Ainb, i: usize, k: usize, name: &str) -> usize {
    usize::try_from(a.input(k, a.find_in(i, k, name).unwrap()).unwrap().src).unwrap()
}

fn shape(a: &Ainb, i: usize) -> Shape {
    a.slots(i)
        .iter()
        .enumerate()
        .flat_map(|(part, xs)| xs.iter().map(move |x| (part, x.k, x.name.to_string(), x.class.to_string())))
        .collect()
}

fn shipped_shapes(rf: &mut Romfs) -> BM<String, Vec<Shape>> {
    let mut out: BM<String, Vec<Shape>> = BM::new();
    let mut packs: Vec<Vec<Entry>> = vec![sarc::parse(&rf.read_zs(GLOBAL).unwrap()).unwrap()];
    for actor in [WHITE, "Enemy_Keese_Fire", "Enemy_Poe_Hyrule", "Enemy_SkullKid", "Enemy_Beamos"] {
        packs.push(pack(rf, actor));
    }
    for e in packs.iter().flatten().filter(|e| e.name.ends_with(".ainb")) {
        let a: Ainb = Ainb::parse(&e.data).unwrap();
        for i in 0..a.els.len() {
            let have: &mut Vec<Shape> = out.entry(a.el_name(i).to_string()).or_default();
            let s: Shape = shape(&a, i);
            if !have.contains(&s) {
                have.push(s);
            }
        }
    }
    out
}

fn comp(actor: &By, key: &str) -> Option<String> {
    actor.root.get("Components").and_then(|c| c.get(key)).and_then(Nd::as_str).and_then(resolve_ref)
}

fn own_refs(actor: &By) -> Vec<&str> {
    let Some(Nd::Map(v)) = actor.root.get("Components") else { panic!("no components") };
    let mut out: Vec<&str> = v.iter().map(|(k, _)| k.as_str()).collect();
    out.sort_unstable();
    out
}

fn file_of(es: &[Entry], path: &str) -> By {
    By::parse(&find_entry(es, path).unwrap().data).unwrap()
}

fn user_of(es: &[Entry], path: &str) -> String {
    file_of(es, path).root.get("UserName").and_then(Nd::as_str).unwrap().to_string()
}

fn attack_of(es: &[Entry], actor: &By) -> By {
    let table: By = file_of(es, &comp(actor, "GameParameterTableRef").unwrap());
    file_of(es, &comp(&table, "gamebalance_AttackParam").unwrap())
}

fn elements(attack: &By) -> Vec<Nd> {
    let rows: &[Nd] = attack.root.get("AttackParams").and_then(Nd::as_arr).unwrap();
    assert_eq!(rows.len(), 1);
    rows[0].get("DamageElements").and_then(Nd::as_arr).unwrap().to_vec()
}

fn burning(chem: &By) -> Vec<Nd> {
    chem.root.get("Object").and_then(Nd::as_arr).unwrap().iter().map(|o| o.get("InitialBurn").unwrap().clone()).collect()
}

fn bolt_with(changes: &[(&str, J)]) -> Recipe {
    let mut r: Recipe = recipe(WHITE, true);
    r.changes.retain(|c| matches!(c, Change::Behavior { card, .. } if card == "projectile_attack"));
    r.changes.truncate(1);
    let Change::Behavior { values, .. } = &mut r.changes[0] else { panic!("the bolt is a card") };
    values.retain(|(k, _)| !changes.iter().any(|(c, _)| c == k));
    values.extend(changes.iter().map(|(k, v)| (k.to_string(), v.clone())));
    r
}

fn poe_bolt_with(changes: &[(&str, J)]) -> Recipe {
    let mut base: Vec<(&str, J)> = vec![
        ("donor_actor", J::from("Enemy_Poe_Hyrule")),
        ("donor_projectile", J::from(DONOR)),
        ("slot", J::from("FireBall")),
        ("bone", J::from("Head")),
        ("element", J::from("ice")),
        ("damage", J::Int(4)),
        ("elink_user", J::from(ICE_USER)),
        ("charge_as_seq", J::Arr(Vec::new())),
        ("charge_fx_pulse", J::Int(0)),
    ];
    base.retain(|(k, _)| !changes.iter().any(|(c, _)| c == k));
    base.extend(changes.iter().cloned());
    bolt_with(&base)
}

#[test]
fn feat_wolfos_enhanced_graphs_audit_clean_and_new_nodes_match_shipped_shapes() {
    let Some(mut rf) = romfs() else { return };
    let shipped: BM<String, Vec<Shape>> = shipped_shapes(&mut rf);
    for enemy in [GREY, WHITE] {
        let (es, ap): (Vec<Entry>, Applied) = built(&mut rf, enemy);
        assert!(ap.notes.is_empty(), "{enemy} {:?}", ap.notes);
        for e in ap.entries.iter().filter(|e| e.name.ends_with(".ainb")) {
            let a: Ainb = Ainb::parse(&e.data).unwrap();
            assert!(audit(&a).is_empty(), "{enemy} {}: {:?}", e.name, audit(&a));
        }
        let a: Ainb = action_root(&ap);
        let first: usize = graph(&es, &format!("AI/{enemy}.action.root.ainb")).els.len();
        assert!(a.els.len() > first, "{enemy}");
        for i in (first..a.els.len()).filter(|&i| !a.el_name(i).is_empty()) {
            let origin: String = a.el_name(i).replace(&format!("_{}_Ootrr_TauntLure", enemy.trim_start_matches("Enemy_")), "");
            let known: &Vec<Shape> = shipped.get(&origin).unwrap_or_else(|| panic!("{enemy} {} is not a shipped node", a.el_name(i)));
            assert!(known.contains(&shape(&a, i)), "{enemy} {} {:?}\nshipped {known:?}", a.el_name(i), shape(&a, i));
        }
        let fight: Ainb = fight_graph(&ap);
        let before: usize = shipped_fight(&mut rf, enemy).els.len();
        assert!(fight.els.len() > before, "{enemy}");
        for i in before..fight.els.len() {
            let known: &Vec<Shape> = shipped.get(fight.el_name(i)).unwrap_or_else(|| panic!("{enemy} {} is not a shipped node", fight.el_name(i)));
            assert!(known.contains(&shape(&fight, i)), "{enemy} {} {:?}\nshipped {known:?}", fight.el_name(i), shape(&fight, i));
        }
    }
}

#[test]
fn feat_wolfos_recipes_change_only_perception_while_enhanced_enemies_is_off() {
    let Some(mut rf) = romfs() else { return };
    for enemy in [GREY, WHITE] {
        let off: Recipe = recipe(enemy, false);
        assert_eq!(off.changes.len(), 1, "{enemy}");
        let es: Vec<Entry> = pack(&mut rf, enemy);
        let ap: Applied = crate::fight::apply::apply(&es, &off, &mut rf).unwrap();
        let actor: String = pk::actor_file(enemy);
        assert!(ap.own.iter().all(|p| p.contains(SIGHT) || *p == actor) && ap.extra_packs.is_empty(), "{enemy} {:?}", ap.own);
        assert!(ap.entries.iter().all(|x| ap.own.contains(&x.name) || es.iter().any(|e| e.name == x.name)), "{enemy}");
        for e in es.iter().filter(|e| !e.name.starts_with("Actor/")) {
            assert!(find_entry(&ap.entries, &e.name).unwrap().data == e.data, "{enemy} {}", e.name);
        }
    }
}

#[test]
fn feat_howl_pounce_howls_before_one_capped_pounce() {
    let Some(mut rf) = romfs() else { return };
    let (_, ap): (Vec<Entry>, Applied) = built(&mut rf, GREY);
    let a: Ainb = action_root(&ap);
    let run: Vec<usize> = steps(&a, "BasicAttack:HowlPounce");
    assert_eq!(run.len(), 3);
    assert_eq!(posed(&a, run[0]), (Some(66.0), Some("Intimidation")));
    assert_eq!(a.prop_f32(kids(&a, run[1])[0], "BaseFrameTime"), Some(185.0));
    assert!(under(&a, run[1]).contains(&a.cmd_root("BasicAttack").unwrap()));
    assert_eq!(posed(&a, run[2]), (Some(72.0), Some("Wait")));
}

#[test]
fn feat_white_wolfos_may_answer_from_its_guard_with_a_frost_bolt() {
    let Some(mut rf) = romfs() else { return };
    let (es, ap): (Vec<Entry>, Applied) = built(&mut rf, WHITE);
    let own: &String = ap.own.iter().find(|p| p.contains("ReturnFromGuard")).unwrap();
    let old: &Entry = es.iter().find(|e| e.name.contains("ReturnFromGuard") && e.name.contains("ActionVerbContainerSelector")).unwrap();
    let rows = |y: &By| -> Vec<Nd> { y.root.get("ActionVerbContainers").and_then(Nd::as_arr).unwrap().to_vec() };
    let made: Vec<Nd> = rows(&file_of(&ap.entries, own));
    let is_bolt = |r: &&Nd| r.get("ActionList").and_then(Nd::as_arr).unwrap()[0].get("ActionVerbVariation").and_then(Nd::as_str) == Some("FrostField");
    assert!(made.len() > rows(&By::parse(&old.data).unwrap()).len());
    let row: &Nd = made.last().unwrap();
    assert!(is_bolt(&row));
    assert_eq!((row.get("RandomWeight"), row.get("AddWeightOnNotPicked")), (Some(&Nd::F32(0.6)), Some(&Nd::F32(0.2))));
    assert_eq!(row.get("PickConditions").and_then(Nd::as_arr).unwrap().len(), 2);
    let reads: usize = ap
        .entries
        .iter()
        .filter(|e| ap.own.contains(&e.name) && e.name.contains("ActionSeqContainer/"))
        .filter(|e| format!("{:?}", By::parse(&e.data).unwrap().root).contains(&pk::work(own)))
        .count();
    assert_eq!(reads, 1);
}

#[test]
fn feat_arrow_dodge_waits_for_the_players_aim_only_between_attacks() {
    let Some(mut rf) = romfs() else { return };
    for (enemy, verb, in_place) in [(GREY, 31, true), (WHITE, 10, false)] {
        let (es, ap): (Vec<Entry>, Applied) = built(&mut rf, enemy);
        let a: Ainb = fight_graph(&ap);
        let all: Vec<usize> = (0..a.els.len()).collect();
        let aimed: usize = only(&a, &all, arrow_dodge::AIMED_AT);
        assert_eq!((a.in_str(aimed, "SensorControllerName"), a.in_str(aimed, "SensorBodyName")), (Some("Tgt"), Some("Upper")), "{enemy}");
        assert_eq!(arrow_dodge::hurt_sensor(&es, enemy), Some(("Tgt".to_string(), "Upper".to_string())));

        let gates: Vec<usize> = a.find_els(arrow_dodge::TRIGGER).into_iter().filter(|&i| super::feints::input_closure(&a, source(&a, i, BOOL, "Input")).contains(&aimed)).collect();
        assert_eq!(gates.len(), 1, "{enemy}");
        let gate: usize = gates[0];
        assert_eq!(a.el_name(source(&a, gate, BOOL, "Input")), "QueryLogicalConjunction");
        let neutral: Vec<usize> = arrow_dodge::waiting_branches(&shipped_fight(&mut rf, enemy)).into_iter().collect();
        assert_eq!(neutral.len(), 1, "{enemy}");
        assert_eq!(a.parents_of(neutral[0]), [(gate, a.params[gate].plugs.iter().position(|p| a.s(p.b) == "NotTriggered").unwrap())]);
        assert_eq!(arrow_dodge::waiting_branches(&a).into_iter().collect::<Vec<usize>>(), [gate]);

        let answer: Vec<usize> = under(&a, a.params[gate].group(CHILDREN).iter().find(|p| a.s(p.b) == "Triggered").unwrap().a as usize);
        let act: usize = only(&a, &answer, "ExecuteBSAInvokeActionVerbWithArgs");
        assert_eq!(a.in_s32(act, "ActionVerb"), Some(verb), "{enemy}");
        assert_eq!(a.input(BOOL, a.find_in(act, BOOL, "NotUseMoveControlSequence").unwrap()).unwrap().val[0] != 0, in_place, "{enemy}");
        let waits: Vec<usize> = answer.iter().copied().filter(|&i| a.el_name(i) == "SetGeneralCounter").collect();
        assert_eq!(waits.len(), 2, "{enemy}");
        assert!(waits.iter().all(|&i| a.in_str(i, "CounterKey") == Some(arrow_dodge::WAIT_KEY)), "{enemy}");
    }
}

#[test]
fn feat_arrow_dodge_keeps_its_graph_and_cooldown_private_to_the_enemy() {
    let Some(mut rf) = romfs() else { return };
    for (enemy, want_cd) in [(GREY, 300), (WHITE, 180)] {
        let (es, ap): (Vec<Entry>, Applied) = built(&mut rf, enemy);
        let own: &String = fight_path(&ap);
        assert!(own.contains(enemy.trim_start_matches("Enemy_")) && !es.iter().any(|e| e.name == *own), "{own}");
        let shared: Vec<Entry> = sarc::parse(&rf.read_zs(GLOBAL).unwrap()).unwrap();
        assert!(!shared.iter().any(|e| e.name == *own), "{own}");
        let name: &str = own.rsplit('/').next().unwrap().strip_suffix(".ainb").unwrap();
        let readers: Vec<&Entry> = ap.entries.iter().filter(|e| ap.own.contains(&e.name) && e.name.ends_with(".bgyml")).filter(|e| format!("{:?}", By::parse(&e.data).unwrap().root).contains(&format!("/{name}.ain\""))).collect();
        assert!(!readers.is_empty() && readers.iter().all(|e| e.name.contains("ActionSeqContainer/")), "{enemy}");
        let counters: By = file_of(&ap.entries, &comp(&file_of(&ap.entries, &pk::actor_file(enemy)), "GeneralCounterRef").unwrap());
        let wait: &Nd = counters.root.get("CounterDefine").and_then(|c| c.get(arrow_dodge::WAIT_KEY)).unwrap();
        assert_eq!(wait.get("Setting").and_then(|s| s.get("Default")).and_then(|d| d.get("Counter")), Some(&Nd::I32(want_cd)), "{enemy}");
    }
}

#[test]
fn feat_arrow_dodge_refuses_values_the_game_cannot_use() {
    let Some(mut rf) = romfs() else { return };
    let es: Vec<Entry> = pack(&mut rf, GREY);
    let mut base: Recipe = recipe(GREY, true);
    base.changes.retain(|c| matches!(c, Change::Behavior { id, .. } if id == "arrow_dodge"));
    let with = |key: &str, v: J| -> Recipe {
        let mut r: Recipe = base.clone();
        let Change::Behavior { values, .. } = &mut r.changes[0] else { panic!("the dodge is a card") };
        values.push((key.to_string(), v));
        r
    };
    for (key, v, why) in [
        ("command", J::from("Teleport"), "Teleport"),
        ("chance", J::Int(0), "1 to 100"),
        ("chance", J::Int(101), "1 to 100"),
        ("cooldown", J::Int(-1), "0 to 600"),
        ("cooldown", J::Int(601), "0 to 600"),
    ] {
        let Err(Fail::Refused(r)) = crate::fight::apply::apply(&es, &with(key, v), &mut rf) else { panic!("{key} was not refused") };
        assert!(r.text.contains(why), "{key}: {}", r.text);
        assert_eq!((r.kind, r.change, r.card.as_deref()), (Kind::BadValue, Some(0), Some("arrow_dodge")), "{key}");
    }
    for (asked, want) in [(0, arrow_dodge::MIN_WAIT), (600, 600)] {
        let ap: Applied = crate::fight::apply::apply(&es, &with("cooldown", J::Int(asked)), &mut rf).unwrap();
        let counters: By = file_of(&ap.entries, ap.own.iter().find(|p| p.contains("GeneralCounter")).unwrap());
        let set: &Nd = counters.root.get("CounterDefine").and_then(|c| c.get(arrow_dodge::WAIT_KEY)).and_then(|c| c.get("Setting")).unwrap();
        assert_eq!(set.get("Default").and_then(|d| d.get("Counter")), Some(&Nd::I32(want)));
    }
    let mut twice: Recipe = base.clone();
    twice.changes.push(base.changes[0].clone());
    if let Change::Behavior { id, .. } = &mut twice.changes[1] {
        *id = "second".to_string();
    }
    let e: String = crate::fight::apply::apply(&es, &twice, &mut rf).err().unwrap().to_string();
    assert!(e.contains("already has an arrow dodge"), "{e}");
}

#[test]
fn feat_arrow_dodge_fits_other_enemies_or_says_why_not() {
    let Some(mut rf) = romfs() else { return };
    let mut fits: Vec<String> = Vec::new();
    for enemy in ["Enemy_Dinolfos", "Enemy_Lizalfos", "Enemy_Stalfos", "Enemy_Gerudo_Fighter", "Enemy_Moblin", "Enemy_SkullKid", "Enemy_Keese", "Enemy_Dekubaba"] {
        if !rf.has(&pk::pack_of(enemy)).unwrap_or(false) {
            continue;
        }
        let es: Vec<Entry> = pack(&mut rf, enemy);
        for command in ["StepJump", "BackFlip", "BackStep"] {
            let mut r: Recipe = recipe(GREY, true);
            r.enemy = enemy.to_string();
            r.base = enemy.to_string();
            r.changes = vec![Change::Behavior { id: "dodge".to_string(), card: "arrow_dodge".to_string(), values: vec![("command".to_string(), J::from(command))] }];
            match crate::fight::apply::apply(&es, &r, &mut rf) {
                Ok(ap) => {
                    for e in ap.entries.iter().filter(|e| ap.own.contains(&e.name) && e.name.ends_with(".ainb")) {
                        let a: Ainb = Ainb::parse(&e.data).unwrap();
                        assert!(audit(&a).is_empty(), "{enemy} {}: {:?}", e.name, audit(&a));
                    }
                    fits.push(format!("{enemy} {command}"));
                }
                Err(Fail::Refused(r)) => eprintln!("{enemy} {command}: {}", r.text),
                Err(e) => panic!("{enemy} {command}: {e}"),
            }
        }
    }
    eprintln!("{fits:?}");
    assert!(!fits.is_empty());
}

#[test]
fn feat_wolfos_chains_play_their_steps_with_the_shipped_cuts() {
    let Some(mut rf) = romfs() else { return };
    let chains: [(&str, &str, [(&str, Option<f32>); 2], f32, &str); 2] = [
        (GREY, "BasicAttack:Flurry", [("BasicAttack", Some(125.0)), ("BasicAttack", Some(165.0))], 78.0, "Miss"),
        (WHITE, "BasicAttack:VaultLunge", [("BackFlip", None), ("BasicAttack", Some(185.0))], 28.0, "Wait"),
    ];
    for (enemy, command, want, recovery, recover_as) in chains {
        let (_, ap): (Vec<Entry>, Applied) = built(&mut rf, enemy);
        let a: Ainb = action_root(&ap);
        let run: Vec<usize> = steps(&a, command);
        assert_eq!(run.len(), 3, "{command}");
        for (step, (action, cut)) in run.iter().zip(want) {
            let root: usize = a.cmd_root(action).unwrap();
            if cut.is_some() {
                assert_eq!(a.prop_f32(kids(&a, *step)[0], "BaseFrameTime"), cut, "{command}");
                assert!(under(&a, *step).contains(&root), "{command}");
            } else {
                assert_eq!(*step, root, "{command}");
            }
        }
        assert_eq!(posed(&a, run[2]), (Some(recovery), Some(recover_as)), "{command}");
    }
}

#[test]
fn feat_wolfos_never_leap_straight_up_and_each_has_five_moves() {
    let moves: [(&str, &[&str]); 2] = [
        (GREY, &["perception", "feint", "feral_flurry", "howl_pounce", "arrow_dodge", "taunt_lure"]),
        (WHITE, &["perception", "frost_field", "vault_lunge", "feint", "guard_frost_field", "arrow_dodge", "taunt_lure"]),
    ];
    for (enemy, want) in moves {
        let r: Recipe = recipe(enemy, true);
        let mut ids: Vec<&str> = Vec::new();
        for c in &r.changes {
            let Change::Behavior { id, values, .. } = c else { panic!("{enemy} has a move that is not a card") };
            assert!(!values.iter().any(|(_, v)| v.to_string().contains("ToBehind")), "{enemy} {values:?}");
            ids.push(id);
        }
        assert_eq!(ids, want, "{enemy}");
    }
}

#[test]
fn feat_attack_chain_plays_a_fixed_lead_pose_before_the_first_step() {
    let Some(mut rf) = romfs() else { return };
    let es: Vec<Entry> = pack(&mut rf, WHITE);
    let mut led: Recipe = recipe(WHITE, true);
    led.changes.retain(|c| matches!(c, Change::Behavior { id, .. } if id == "vault_lunge"));
    let plain: Applied = crate::fight::apply::apply(&es, &led, &mut rf).unwrap();
    assert_eq!(steps(&action_root(&plain), "BasicAttack:VaultLunge").len(), 3);
    let Change::Behavior { values, .. } = &mut led.changes[0] else { panic!("the lunge is a card") };
    values.push(("lead_as".to_string(), J::from("GuardShock")));
    values.push(("lead_frames".to_string(), J::Int(46)));
    let ap: Applied = crate::fight::apply::apply(&es, &led, &mut rf).unwrap();
    let a: Ainb = action_root(&ap);
    let run: Vec<usize> = steps(&a, "BasicAttack:VaultLunge");
    assert_eq!(run.len(), 4);
    assert_eq!(posed(&a, run[0]), (Some(46.0), Some("GuardShock")));
    assert_eq!(Some(run[1]), a.cmd_root("BackFlip"));
}

#[test]
fn feat_projectile_lead_step_and_charge_effect_are_optional() {
    let Some(mut rf) = romfs() else { return };
    let es: Vec<Entry> = pack(&mut rf, WHITE);
    for (lead, glow, pulse) in [("", "", 0), ("BackFlip", "", 0), ("", "OmenAttackIce_1st", 0), ("", "OmenAttackIce_2nd", 22)] {
        let r: Recipe = bolt_with(&[("lead_step", J::from(lead)), ("charge_fx", J::from(glow)), ("charge_fx_pulse", J::Int(pulse)), ("charge_as_seq", J::Arr(Vec::new()))]);
        let a: Ainb = action_root(&crate::fight::apply::apply(&es, &r, &mut rf).unwrap());
        assert!(audit(&a).is_empty(), "{lead:?} {glow:?} {pulse} {:?}", audit(&a));
        let phases: Vec<usize> = steps(&a, "BasicAttack:FrostField");
        assert_eq!(kids(&a, phases[1]).len(), if lead.is_empty() { 3 } else { 4 }, "{lead:?} {glow:?} {pulse}");
        let made: Vec<usize> = under(&a, a.cmd_root("BasicAttack:FrostField").unwrap());
        let want_fades: usize = if glow.is_empty() { 0 } else if pulse > 0 { 3 } else { 2 };
        for (node, count) in [(fx::EMIT, if glow.is_empty() { 0 } else { 1 }), (fx::FADE, want_fades)] {
            assert_eq!(made.iter().filter(|&&i| a.el_name(i) == node).count(), count, "{node} {glow:?} {pulse}");
        }
        if pulse > 0 {
            let run: Vec<usize> = kids(&a, phases[1]);
            let charge_parts: Vec<usize> = kids(&a, run[0]);
            let loop_node: usize = *charge_parts.last().unwrap();
            let loop_steps: Vec<usize> = kids(&a, loop_node);
            assert_eq!(loop_steps.len(), 3);
            assert_eq!((a.el_name(loop_steps[0]), a.el_name(loop_steps[1]), a.el_name(loop_steps[2])), (fx::FADE, fx::EMIT, COUNTER));
        }
    }
}

#[test]
fn feat_only_white_wolfos_shoots_and_aims_at_the_live_target() {
    let Some(mut rf) = romfs() else { return };
    let (_, grey): (Vec<Entry>, Applied) = built(&mut rf, GREY);
    let grey_actor: By = file_of(&grey.entries, &pk::actor_file(GREY));
    assert!(comp(&grey_actor, "ShooterRef").is_none() && grey.extra_packs.is_empty());
    assert!(!grey.entries.iter().any(|e| e.name.contains("ShooterParam")));

    let (_, ap): (Vec<Entry>, Applied) = built(&mut rf, WHITE);
    let [ball]: &[ExtraPack] = ap.extra_packs.as_slice() else { panic!("one projectile") };
    assert_eq!((ball.actor.as_str(), ball.donor.as_deref()), ("Twinrova_Bullet_IceField_Enemy_Wolfos_White_Ootrr", Some(FIELD_DONOR)));
    let shooter: String = comp(&file_of(&ap.entries, &pk::actor_file(WHITE)), "ShooterRef").unwrap();
    let param: By = file_of(&ap.entries, &shooter);
    let slot: &Nd = &param.root.get("ShootableActorSettings").and_then(Nd::as_arr).unwrap()[0];
    assert_eq!(slot.get("Actor").and_then(Nd::as_str), Some(pk::work(&pk::actor_file(&ball.actor)).as_str()));

    let a: Ainb = action_root(&ap);
    let phases: Vec<usize> = steps(&a, "BasicAttack:FrostField");
    assert_eq!(phases.len(), 3);
    assert_eq!(a.el_name(phases[0]), "Cct.ResetForwardSpeed.module");
    let run: Vec<usize> = kids(&a, phases[1]);
    assert_eq!(run.len(), 3);
    let charge_direct: Vec<usize> = kids(&a, run[0]);
    assert_eq!(a.prop_f32(only(&a, &charge_direct, COUNTER), "BaseFrameTime"), Some(110.0));
    let charge: Vec<usize> = under(&a, run[0]);
    let seq_plays: Vec<Option<&str>> = charge.iter().copied().filter(|&i| a.el_name(i) == PLAY).map(|i| a.prop_str(i, "ASCommand")).collect();
    assert_eq!(seq_plays, [Some("Appear"), Some("AfterAttack"), Some("Appear"), Some("AfterAttack"), Some("Appear")]);
    let all_frost: Vec<usize> = under(&a, a.cmd_root("BasicAttack:FrostField").unwrap());
    assert_eq!(all_frost.iter().filter(|&&i| a.el_name(i) == fx::EMIT).count(), 0);
    assert_eq!(all_frost.iter().filter(|&&i| a.el_name(i) == fx::FADE).count(), 0);
    only(&a, &charge, "ExecutePhysicsSetForwardDir");
    let hold: usize = only(&a, &charge, "ExecuteShooterPrepare");
    assert_eq!((a.in_str(hold, "ActorName"), a.in_str(hold, "TrackBoneName")), (Some("FrostField"), Some("Root")));
    assert_eq!((a.el_name(run[1]), a.in_str(run[1], "ActorName")), ("OneShotShooterShoot", Some("FrostField")));
    assert_eq!(posed(&a, run[2]), (Some(48.0), Some("AfterAttack")));
    let velocity: usize = source(&a, run[1], VEC3, "InitVel");
    let speed: crate::ainb::Input = a.input(2, a.find_in(velocity, 2, "F32").unwrap()).unwrap();
    assert_eq!((speed.src, f32::from_le_bytes(speed.val.try_into().unwrap())), (-1, 1.0));
    let aim: usize = source(&a, velocity, VEC3, "Vector");
    assert_eq!(a.el_name(source(&a, aim, VEC3, "TargetPosition")), super::steer::LIVE_TARGET);
    let muzzle: usize = source(&a, aim, VEC3, "StartPosition");
    assert_eq!(a.prop_str(source(&a, muzzle, PTR, "Matrix34f"), "BoneName"), Some("Root"));
    let unfired: usize = phases[2];
    assert_eq!(a.el_name(source(&a, unfired, BOOL, "Input")), "QueryShooterHasPreparedActor");
    assert_eq!(a.el_name(kids(&a, unfired)[0]), "OneShotPrapreShooterSleep");
}

#[test]
fn feat_a_converted_projectile_deals_ice_looks_like_ice_and_flies_like_its_donor() {
    let Some(mut rf) = romfs() else { return };
    let es: Vec<Entry> = pack(&mut rf, WHITE);
    let ap: Applied = crate::fight::apply::apply(&es, &poe_bolt_with(&[]), &mut rf).unwrap();
    let ball: &ExtraPack = &ap.extra_packs[0];
    let donor: By = file_of(&ball.base, &pk::actor_file(DONOR));
    let clone: By = file_of(&ball.entries, &pk::actor_file(&ball.actor));
    let (hot, cold): (By, By) = (attack_of(&ball.base, &donor), attack_of(&ball.entries, &clone));
    assert_eq!((elements(&hot), elements(&cold)), (vec![Nd::U32(FIRE)], vec![Nd::U32(ICE)]));
    assert_eq!((hot.root.get("BaseAttackPower"), cold.root.get("BaseAttackPower")), (Some(&Nd::I32(2)), Some(&Nd::I32(4))));
    let (lit, out): (By, By) = (file_of(&ball.base, &comp(&donor, "ChemicalRef").unwrap()), file_of(&ball.entries, &comp(&clone, "ChemicalRef").unwrap()));
    assert_eq!((burning(&lit), burning(&out)), (vec![Nd::Bool(true)], vec![Nd::Bool(false)]));
    assert_eq!(user_of(&ball.entries, &comp(&clone, "ELinkRef").unwrap()), ICE_USER);
    assert_eq!(clone.root.get("$parent").and_then(Nd::as_str), Some(pk::work(&pk::actor_file(DONOR)).as_str()));
    assert_eq!(own_refs(&clone), ["ChemicalRef", "ELinkRef", "GameParameterTableRef"]);
    for e in &ball.base {
        assert_eq!(find_entry(&ball.entries, &e.name).unwrap().data, e.data, "{}", e.name);
    }
    for e in ball.entries.iter().filter(|e| e.name.ends_with(".ainb")) {
        assert!(audit(&Ainb::parse(&e.data).unwrap()).is_empty(), "{}", e.name);
    }
}

#[test]
fn feat_projectile_conversion_is_optional_and_each_part_stands_alone() {
    let Some(mut rf) = romfs() else { return };
    let es: Vec<Entry> = pack(&mut rf, WHITE);
    let plain: [(&str, J); 3] = [("element", J::from("")), ("damage", J::Int(0)), ("elink_user", J::from(""))];
    let cases: [(&str, J, &[&str]); 5] = [
        ("damage", J::Int(0), &[]),
        ("damage", J::Int(6), &["GameParameterTableRef"]),
        ("element", J::from("fire"), &["GameParameterTableRef"]),
        ("element", J::from("fire_ice"), &["GameParameterTableRef"]),
        ("elink_user", J::from(ICE_USER), &["ELinkRef"]),
    ];
    for (key, v, want) in cases {
        let mut set: Vec<(&str, J)> = plain.iter().filter(|(k, _)| *k != key).cloned().collect();
        set.push((key, v.clone()));
        let ap: Applied = crate::fight::apply::apply(&es, &poe_bolt_with(&set), &mut rf).unwrap();
        let ball: &ExtraPack = &ap.extra_packs[0];
        let clone: By = file_of(&ball.entries, &pk::actor_file(&ball.actor));
        let own: Vec<&str> = own_refs(&clone);
        assert_eq!(own, want, "{key} {v}");
        if own.contains(&"GameParameterTableRef") {
            let attack: By = attack_of(&ball.entries, &clone);
            let both: Vec<Nd> = if v == J::from("fire_ice") { vec![Nd::U32(FIRE), Nd::U32(ICE)] } else { vec![Nd::U32(FIRE)] };
            assert_eq!(elements(&attack), both, "{key} {v}");
            let power: i32 = if key == "damage" { 6 } else { 2 };
            assert_eq!(attack.root.get("BaseAttackPower"), Some(&Nd::I32(power)), "{key} {v}");
        }
    }
}

#[test]
fn feat_projectile_attack_refuses_values_the_game_cannot_use() {
    let Some(mut rf) = romfs() else { return };
    let es: Vec<Entry> = pack(&mut rf, WHITE);
    for (key, v, why) in [
        ("element", J::from("wind"), "wind"),
        ("damage", J::Int(-1), "0 to 80"),
        ("damage", J::Int(81), "0 to 80"),
        ("elink_user", J::from("No_Such_User"), "No_Such_User"),
        ("slot", J::from("IceBall"), "IceBall"),
        ("require_bool", J::from("NoSuchKey"), "NoSuchKey"),
        ("charge", J::Int(11), "12 to 120"),
        ("lead_step", J::from("NoSuchMove"), "NoSuchMove"),
        ("charge_fx", J::from("NoSuchGlow"), "NoSuchGlow"),
        ("charge_fx_pulse", J::Int(-1), "0 to 120"),
        ("charge_fx_pulse", J::Int(121), "0 to 120"),
        ("charge_as_seq", J::Arr(vec![J::from("Appear")]), "<ASCommand>:<1 to 120>"),
        ("charge_as_seq", J::Arr(vec![J::from("Appear:0")]), "<ASCommand>:<1 to 120>"),
        ("charge_as_seq", J::Arr(vec![J::from("Appear:121")]), "<ASCommand>:<1 to 120>"),
    ] {
        let Err(Fail::Refused(r)) = crate::fight::apply::apply(&es, &bolt_with(&[(key, v)]), &mut rf) else { panic!("{key} was not refused") };
        assert!(r.text.contains(why), "{key}: {}", r.text);
        assert_eq!((r.kind, r.change, r.card.as_deref()), (Kind::BadValue, Some(0), Some("projectile_attack")), "{key}");
    }
    let mut twice: Recipe = bolt_with(&[]);
    let mut again: Change = twice.changes[0].clone();
    if let Change::Behavior { id, values, .. } = &mut again {
        *id = "second".to_string();
        values.push(("variation".to_string(), J::from("Second")));
    }
    twice.changes.push(again);
    let e: String = crate::fight::apply::apply(&es, &twice, &mut rf).err().unwrap().to_string();
    assert!(e.contains("give this one its own projectile name"), "{e}");
}

#[test]
fn feat_white_wolfos_projectile_gets_ice_effect_rows_and_size_entries() {
    let Some(mut rf) = romfs() else { return };
    let rst: crate::rsizetable::Rst = crate::rsizetable::load(&mut rf).unwrap();
    let recipes: Vec<Recipe> = [GREY, WHITE].iter().map(|e| recipe(e, true)).collect();
    let refs: Vec<&Recipe> = recipes.iter().collect();
    let (made, _): (pk::Made, Vec<Note>) = stage_many(&mut rf, &|_| None, &rst, &refs).unwrap();
    let (_, ap): (Vec<Entry>, Applied) = built(&mut rf, WHITE);
    let ball: &ExtraPack = &ap.extra_packs[0];
    assert!(made.outs.iter().any(|o| o.path == pk::pack_of(&ball.actor)));
    let fresh: Vec<&String> = ball.entries.iter().map(|e| &e.name).filter(|n| !ball.base.iter().any(|b| b.name == **n)).collect();
    assert!(!fresh.is_empty(), "{fresh:?}");
    for p in fresh.into_iter().chain(&ap.own) {
        assert!(made.sizes.iter().any(|(k, n)| k == p && *n > 0), "{p}");
    }
    let info: &crate::staging::Out = made.outs.iter().find(|o| o.path == rows::ACTOR_INFO).unwrap();
    let table: By = By::parse(&rf.zs.decompress(&info.z).unwrap()).unwrap();
    let user = |actor: &str, key: &str| -> Option<String> { rows::find(&table, actor).unwrap().get(key).and_then(Nd::as_str).map(str::to_string) };
    assert_eq!(user(&ball.actor, "ELinkUserName").as_deref(), Some(FIELD_DONOR));
    assert_eq!(user(&ball.actor, "SLinkUserName").as_deref(), Some(FIELD_DONOR));
    assert_eq!(user(FIELD_DONOR, "ELinkUserName").as_deref(), Some(FIELD_DONOR));
}
