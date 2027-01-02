use std::collections::BTreeMap as BM;

use super::super::{resolve_ref, stage_many, Applied, ExtraPack};
use super::steer::VEC3;
use super::*;
use crate::ainb::build::PTR;
use crate::fight::recipe::{parse, Change, Layers, Recipe};

const KINDS: [(&str, &str); 4] = [
    ("Enemy_Keese", "Enemy_Keese"),
    ("Enemy_Keese_Fire", "Enemy_Keese_Fire"),
    ("Enemy_Keese_Ice", "Enemy_Keese_Ice"),
    ("Enemy_C_KamikazeKeese", "Enemy_Keese"),
];
const CIRCLE: &str = "Keese.action.circlemove.module";
const FLY: &str = "Bokoblin.action.walk.module";
const COUNTER: &str = "ExecuteGenericCounter";
const CHILDREN: usize = 2;

type Shape = Vec<(usize, usize, String, String)>;

fn romfs() -> Option<Romfs> {
    let dir: std::path::PathBuf = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from)?;
    if dir.is_dir() { Romfs::open(&dir).ok() } else { None }
}

fn pack(rf: &mut Romfs, actor: &str) -> Vec<Entry> {
    sarc::parse(&rf.read_zs(&pk::pack_of(actor)).unwrap()).unwrap()
}

fn recipe(enemy: &str) -> Recipe {
    let file: std::path::PathBuf = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../data/behaviors/{enemy}.json"));
    Layers::enhanced(true).resolve(&parse(&std::fs::read_to_string(file).unwrap()).unwrap()).unwrap()
}

fn built(rf: &mut Romfs, enemy: &str, base: &str) -> (Vec<Entry>, Applied) {
    let es: Vec<Entry> = pack(rf, base);
    let ap: Applied = crate::fight::apply::apply(&es, &recipe(enemy), rf).unwrap();
    (es, ap)
}

fn graph(es: &[Entry], path: &str) -> Ainb {
    Ainb::parse(&find_entry(es, path).unwrap().data).unwrap()
}

fn action_root(ap: &Applied) -> Ainb {
    let path: &String = ap.own.iter().find(|p| p.ends_with(".action.root.ainb")).unwrap();
    graph(&ap.entries, path)
}

fn under(a: &Ainb, top: usize) -> Vec<usize> {
    let mut out: Vec<usize> = vec![top];
    let mut at: usize = 0;
    while at < out.len() {
        for p in a.params[out[at]].group(CHILDREN) {
            if !out.contains(&(p.a as usize)) {
                out.push(p.a as usize);
            }
        }
        at += 1;
    }
    out
}

fn kids(a: &Ainb, i: usize) -> Vec<usize> {
    a.params[i].group(CHILDREN).iter().map(|p| p.a as usize).collect()
}

fn only(a: &Ainb, within: &[usize], name: &str) -> usize {
    let hits: Vec<usize> = within.iter().copied().filter(|&i| a.el_name(i) == name).collect();
    assert_eq!(hits.len(), 1, "{name}");
    hits[0]
}

fn dives(a: &Ainb, step: usize, warded: bool) -> bool {
    let bare: usize = if warded { kids(a, step)[1] } else { step };
    a.el_name(bare) == "Keese.action.basicattack.module" && a.find_els("ExecuteInvincible").len() == usize::from(warded)
}

fn source(a: &Ainb, i: usize, k: usize, name: &str) -> usize {
    usize::try_from(a.input(k, a.find_in(i, k, name).unwrap()).unwrap().src).unwrap()
}

fn f32_in(a: &Ainb, i: usize, name: &str) -> f32 {
    let x: crate::ainb::Input = a.input(2, a.find_in(i, 2, name).unwrap()).unwrap();
    assert_eq!(x.src, -1, "{name}");
    f32::from_le_bytes(x.val.try_into().unwrap())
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
    for actor in ["Enemy_Keese_Fire", "Enemy_Poe_Hyrule", "Enemy_SkullKid", "Enemy_Beamos", "Enemy_Floormaster"] {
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

#[test]
fn feat_keese_enhanced_graphs_audit_clean_and_new_nodes_match_shipped_shapes() {
    let Some(mut rf) = romfs() else { return };
    let shipped: BM<String, Vec<Shape>> = shipped_shapes(&mut rf);
    for (enemy, base) in KINDS {
        let (es, ap): (Vec<Entry>, Applied) = built(&mut rf, enemy, base);
        for e in ap.entries.iter().filter(|e| e.name.ends_with(".ainb")) {
            let a: Ainb = Ainb::parse(&e.data).unwrap();
            assert!(audit(&a).is_empty(), "{enemy} {}: {:?}", e.name, audit(&a));
        }
        let orbit: &String = ap.own.iter().find(|p| p.contains("_Flank.action.circlemove")).unwrap();
        for (a, first) in [
            (action_root(&ap), graph(&es, "AI/Keese.action.root.ainb").els.len()),
            (graph(&ap.entries, orbit), graph(&es, &format!("{AI_DIR}{CIRCLE}.ainb")).els.len()),
        ] {
            assert!(a.els.len() > first, "{enemy}");
            for i in (first..a.els.len()).filter(|&i| !a.el_name(i).is_empty() && a.el_name(i) != stem(orbit)) {
                let known: &Vec<Shape> = shipped.get(a.el_name(i)).unwrap_or_else(|| panic!("{enemy} {} is not a shipped node", a.el_name(i)));
                assert!(known.contains(&shape(&a, i)), "{enemy} {} {:?}\nshipped {known:?}", a.el_name(i), shape(&a, i));
            }
        }
    }
}

#[test]
fn feat_keese_double_retreats_from_the_live_target_between_two_dives() {
    let Some(mut rf) = romfs() else { return };
    for (enemy, base) in KINDS {
        let (_, ap): (Vec<Entry>, Applied) = built(&mut rf, enemy, base);
        let a: Ainb = action_root(&ap);
        let steps: Vec<usize> = kids(&a, a.cmd_root("BasicAttack:Double").unwrap());
        let dive: usize = steps[0];
        assert!(dives(&a, dive, base == "Enemy_Keese"), "{enemy}");
        assert_eq!((steps.len(), steps[2]), (4, dive), "{enemy}");
        let retreat: Vec<usize> = under(&a, steps[1]);
        let fly: usize = only(&a, &retreat, FLY);
        assert_ne!(Some(fly), a.cmd_root("Walk:AfterAttack"), "{enemy}");
        assert_eq!((a.prop_f32(fly, "SpeedMps"), a.prop_str(fly, "ASCommand")), (Some(6.0), Some("Escape")), "{enemy}");
        let use_goal: crate::ainb::Input = a.input(BOOL, a.find_in(fly, BOOL, "IsUseOverrideTargetPos").unwrap()).unwrap();
        assert_eq!((use_goal.src, use_goal.val), (-1, vec![1, 0, 0, 0]), "{enemy}");
        let goal: usize = source(&a, fly, VEC3, "OverrideTargetPos");
        assert_eq!(a.el_name(goal), "QueryKeeseCalcTargetPosAfterAttack", "{enemy}");
        assert_eq!(f32_in(&a, goal, "CheckDistanceToTarget"), 7.0, "{enemy}");
        assert_eq!(a.el_name(source(&a, goal, VEC3, "BattleTargetPos")), super::steer::LIVE_TARGET, "{enemy}");
        assert_eq!(a.prop_f32(only(&a, &retreat, COUNTER), "BaseFrameTime"), Some(75.0), "{enemy}");
        let opening: Vec<usize> = under(&a, steps[3]);
        assert_eq!(a.prop_f32(only(&a, &opening, COUNTER), "BaseFrameTime"), Some(48.0), "{enemy}");
        assert_eq!(a.prop_str(only(&a, &opening, "ExecuteASPlay"), "ASCommand"), Some("Walk"), "{enemy}");
        let vanilla: usize = a.cmd_root("Walk:AfterAttack").unwrap();
        assert_eq!(a.prop_f32(vanilla, "SpeedMps"), Some(3.0), "{enemy}");
    }
}

#[test]
fn feat_keese_flank_flies_a_private_fast_banked_circle() {
    let Some(mut rf) = romfs() else { return };
    for (enemy, base) in KINDS {
        let (es, ap): (Vec<Entry>, Applied) = built(&mut rf, enemy, base);
        let a: Ainb = action_root(&ap);
        let steps: Vec<usize> = kids(&a, a.cmd_root("BasicAttack:Flank").unwrap());
        assert_eq!(steps.len(), 3, "{enemy}");
        let arc: Vec<usize> = under(&a, steps[0]);
        let orbit: &String = ap.own.iter().find(|p| p.contains("_Flank.action.circlemove")).unwrap();
        let circle: usize = only(&a, &arc, stem(orbit));
        assert_eq!(a.prop_str(circle, "ASCommand"), Some("Glide"), "{enemy}");
        assert_eq!(a.prop_f32(only(&a, &arc, COUNTER), "BaseFrameTime"), Some(95.0), "{enemy}");
        assert!(dives(&a, steps[1], base == "Enemy_Keese"), "{enemy}");
        assert_eq!(files(&a).iter().filter(|f| **f == file(orbit)).count(), 1, "{enemy}");
        assert_eq!(a.find_els(CIRCLE), graph(&es, "AI/Keese.action.root.ainb").find_els(CIRCLE), "{enemy}");
        let m: Ainb = graph(&ap.entries, orbit);
        assert_eq!(crate::ainb::title(&m), Some(stem(orbit)), "{enemy}");
        assert_eq!(f32_in(&m, m.find_els("QuerySelectF32ByBool")[0], "B"), 6.5, "{enemy}");
        let bank: usize = m.find_els("ExecuteBlackboardSetF32")[0];
        assert_eq!((m.prop_s32(bank, "BlackboardType"), m.prop_str(bank, "BlackboardKey")), (Some(3), Some("DirectionAngle")), "{enemy}");
        let (par, _): (usize, usize) = m.parent_of(bank).unwrap();
        assert!(kids(&m, par).iter().any(|&i| m.el_name(i) == "ExecutePhysicsCctSetForwardSpeedMps"), "{enemy}");
        let shared: String = format!("{AI_DIR}{CIRCLE}.ainb");
        assert_eq!(find_entry(&ap.entries, &shared).unwrap().data, find_entry(&es, &shared).unwrap().data, "{enemy}");
    }
}

#[test]
fn feat_only_fire_keese_spits_and_cleans_up_an_unfired_ball() {
    let Some(mut rf) = romfs() else { return };
    for (enemy, base) in KINDS {
        let (_, ap): (Vec<Entry>, Applied) = built(&mut rf, enemy, base);
        let actor: By = By::parse(&find_entry(&ap.entries, &pk::actor_file(enemy)).unwrap().data).unwrap();
        let shooter: Option<String> = actor.root.get("Components").and_then(|c| c.get("ShooterRef")).and_then(Nd::as_str).and_then(resolve_ref);
        let a: Ainb = action_root(&ap);
        if enemy != "Enemy_Keese_Fire" {
            assert!(shooter.is_none() && ap.extra_packs.is_empty() && a.cmd_root("BasicAttack:Spit").is_none(), "{enemy}");
            continue;
        }
        let [ball]: &[ExtraPack] = ap.extra_packs.as_slice() else { panic!("one projectile") };
        assert_eq!(ball.donor.as_deref(), Some("PoeHyrule_Bullet_FireBall"));
        let param: By = By::parse(&find_entry(&ap.entries, &shooter.unwrap()).unwrap().data).unwrap();
        let slot: &Nd = &param.root.get("ShootableActorSettings").and_then(Nd::as_arr).unwrap()[0];
        assert_eq!(slot.get("Actor").and_then(Nd::as_str), Some(pk::work(&pk::actor_file(&ball.actor)).as_str()));

        let phases: Vec<usize> = kids(&a, a.cmd_root("BasicAttack:Spit").unwrap());
        assert_eq!(a.el_name(phases[0]), "Cct.ResetForwardSpeed.module");
        assert!(files(&a).contains(&"Cct.ResetForwardSpeed.module.ainb"));
        let steps: Vec<usize> = kids(&a, phases[1]);
        assert_eq!(steps.len(), 4);
        let charge: Vec<usize> = under(&a, steps[0]);
        let hold: usize = only(&a, &charge, "ExecuteShooterPrepare");
        assert_eq!((a.in_str(hold, "ActorName"), a.in_str(hold, "TrackBoneName")), (Some("FireBall"), Some("Head")));
        assert!(a.prop_f32(only(&a, &charge, COUNTER), "BaseFrameTime").unwrap() >= 30.0);
        assert_eq!(a.prop_str(only(&a, &charge, "ExecuteASPlay"), "ASCommand"), Some("Walk"));
        only(&a, &charge, "ExecutePhysicsSetForwardDir");
        assert_eq!((a.el_name(steps[1]), a.in_str(steps[1], "ActorName")), ("OneShotShooterShoot", Some("FireBall")));
        let velocity: usize = source(&a, steps[1], VEC3, "InitVel");
        assert_eq!(f32_in(&a, velocity, "F32"), 10.0);
        let aim: usize = source(&a, velocity, VEC3, "Vector");
        assert_eq!(a.el_name(source(&a, aim, VEC3, "TargetPosition")), super::steer::LIVE_TARGET);
        let muzzle: usize = source(&a, aim, VEC3, "StartPosition");
        assert_eq!(a.prop_str(source(&a, muzzle, PTR, "Matrix34f"), "BoneName"), Some("Head"));
        assert_eq!(a.el_name(steps[2]), "OneShotBSAResetForm");
        assert_eq!(a.prop_f32(only(&a, &under(&a, steps[3]), COUNTER), "BaseFrameTime"), Some(48.0));
        assert_eq!(a.el_name(source(&a, phases[2], BOOL, "Input")), "QueryShooterHasPreparedActor");
        assert_eq!(a.el_name(kids(&a, phases[2])[0]), "OneShotPrapreShooterSleep");
    }
}

#[test]
fn feat_extinguished_fire_keese_is_never_told_to_spit() {
    let Some(mut rf) = romfs() else { return };
    for (enemy, base) in KINDS {
        let (_, ap): (Vec<Entry>, Applied) = built(&mut rf, enemy, base);
        let named = |a: &Ainb, variation: &str| -> Vec<usize> {
            let invokes: Vec<usize> = a.find_els("ExecuteBSAInvokeActionVerbWithArgs");
            invokes.into_iter().filter(|&i| a.in_str(i, "ActionVerbVariation") == Some(variation)).collect()
        };
        let mut fights: Vec<Ainb> = ap.own.iter().filter(|p| p.ends_with(".ainb")).map(|p| graph(&ap.entries, p)).collect();
        fights.retain(|a| !named(a, "Double").is_empty());
        let [a]: &[Ainb] = fights.as_slice() else { panic!("{enemy} has {} fight graphs", fights.len()) };
        assert!(audit(a).is_empty(), "{enemy} {:?}", audit(a));
        let spits: Vec<usize> = named(a, "Spit");
        let guards: Vec<usize> = a.find_els("QueryBlackboardGetBoolNoError").into_iter().filter(|&i| a.prop_str(i, "BlackboardKey") == Some("IsFireKeese")).collect();
        assert_eq!((spits.is_empty(), guards.len()), (enemy != "Enemy_Keese_Fire", spits.len()), "{enemy}");
        for spit in spits {
            let [(roll, _)]: [(usize, usize); 1] = a.parents_of(spit).try_into().unwrap();
            let conj: usize = source(a, roll, BOOL, "Input");
            assert_eq!(a.el_name(conj), "QueryLogicalConjunction");
            let far: usize = source(a, conj, BOOL, "ValueA");
            assert_eq!(a.el_name(far), "QueryInvertBool");
            let cmp: usize = source(a, far, BOOL, "Bool");
            assert_eq!(a.el_name(cmp), "QueryMathLessOrEqualF32");
            let base_in: usize = a.find_in(cmp, 2, "F32Base").unwrap();
            assert_eq!(a.input(2, base_in).unwrap().val, 3.5f32.to_le_bytes());
            assert_eq!(a.el_name(source(a, conj, BOOL, "ValueB")), "QueryGenericGetRandomBool");
            let [(gate, _)]: [(usize, usize); 1] = a.parents_of(roll).try_into().unwrap();
            let asks: usize = source(a, gate, BOOL, "Input");
            assert_eq!((a.prop_s32(asks, "BlackboardType"), a.prop_str(asks, "BlackboardKey")), (Some(1), Some("IsFireKeese")));
            let fallback: usize = kids(a, roll)[1];
            assert_eq!(kids(a, roll), [spit, fallback]);
            assert_eq!(kids(a, gate), [roll, fallback]);
            assert!(!under(a, fallback).contains(&spit));
            assert!(under(a, fallback).iter().any(|&i| named(a, "").contains(&i)));
        }
    }
}

#[test]
fn feat_projectile_attack_refuses_a_wrong_slot_name_and_a_second_shooter() {
    let Some(mut rf) = romfs() else { return };
    let es: Vec<Entry> = pack(&mut rf, "Enemy_Keese_Fire");
    let mut wrong: Recipe = recipe("Enemy_Keese_Fire");
    let mut twice: Recipe = wrong.clone();
    for c in &mut wrong.changes {
        if let Change::Behavior { card, values, .. } = c
            && card == "projectile_attack"
        {
            values.push(("slot".to_string(), J::from("IceBall")));
        }
    }
    let mut again: Change = twice
        .changes
        .iter()
        .find(|c| matches!(c, Change::Behavior { card, .. } if card == "projectile_attack"))
        .unwrap()
        .clone();
    if let Change::Behavior { id, values, .. } = &mut again {
        *id = "second".to_string();
        values.push(("variation".to_string(), J::from("Second")));
    }
    twice.changes.push(again);
    for (r, why) in [(wrong, "IceBall"), (twice, "already has a shooter slot")] {
        let e: String = crate::fight::apply::apply(&es, &r, &mut rf).err().unwrap().to_string();
        assert!(e.contains(why), "{e}");
    }
}

#[test]
fn feat_keese_new_files_and_projectile_get_size_table_entries() {
    let Some(mut rf) = romfs() else { return };
    let rst: crate::rsizetable::Rst = crate::rsizetable::load(&mut rf).unwrap();
    let recipes: Vec<Recipe> = KINDS.iter().map(|(enemy, _)| recipe(enemy)).collect();
    let refs: Vec<&Recipe> = recipes.iter().collect();
    let (made, _): (pk::Made, Vec<Note>) = stage_many(&mut rf, &|_| None, &rst, &refs).unwrap();
    for (enemy, base) in KINDS {
        let (_, ap): (Vec<Entry>, Applied) = built(&mut rf, enemy, base);
        for p in &ap.own {
            assert!(made.sizes.iter().any(|(k, _)| k == p), "{enemy} {p}");
        }
        for x in &ap.extra_packs {
            assert!(made.outs.iter().any(|o| o.path == pk::pack_of(&x.actor)), "{enemy} {}", x.actor);
            assert!(made.sizes.iter().any(|(k, _)| *k == pk::actor_file(&x.actor)), "{enemy} {}", x.actor);
        }
    }
}

#[test]
fn feat_keese_fire_relight_relaxes_candle_tag_and_speeds_approach() {
    let Some(mut rf) = romfs() else { return };
    let (_, ap): (Vec<Entry>, Applied) = built(&mut rf, "Enemy_Keese_Fire", "Enemy_Keese_Fire");
    let perc_path: &String = ap.own.iter().find(|p| p.contains("PerceptionSetTargetBurningCandleStick")).unwrap();
    let perc: Ainb = graph(&ap.entries, perc_path);
    assert!(audit(&perc).is_empty(), "{:?}", audit(&perc));
    for name in ["QueryKeesePerceptionFilterIsTargetPosSafeSurrounding", "QueryPerceptionFilterConditionUnderHeight"] {
        let idx: usize = perc.find_els(name)[0];
        let inp: crate::ainb::Input = perc.input(BOOL, perc.find_in(idx, BOOL, "IsActive").unwrap()).unwrap();
        assert_eq!((inp.src, inp.val), (-1, vec![0, 0, 0, 0]), "{name}");
    }
    let meta_path: &String = ap.own.iter().find(|p| p.contains("action.metamorphose")).unwrap();
    let meta: Ainb = graph(&ap.entries, meta_path);
    assert!(audit(&meta).is_empty(), "{:?}", audit(&meta));
    let mv: usize = meta.find_els("Common.action.movement.module")[0];
    assert_eq!(meta.prop_f32(mv, "SpeedMps"), Some(5.5));
    assert_eq!(meta.prop_f32(mv, "DistanceSuccess"), Some(1.2));
}

#[test]
fn feat_keese_keep_engaged_and_normal_swarm_synergy() {
    let Some(mut rf) = romfs() else { return };
    for (enemy, base) in [("Enemy_Keese", "Enemy_Keese"), ("Enemy_Keese_Fire", "Enemy_Keese_Fire"), ("Enemy_Keese_Ice", "Enemy_Keese_Ice")] {
        let (_, ap): (Vec<Entry>, Applied) = built(&mut rf, enemy, base);
        let brain_path: &String = ap.own.iter().find(|p| p.contains("brain.battle")).unwrap();
        let brain: Ainb = graph(&ap.entries, brain_path);
        assert!(audit(&brain).is_empty(), "{enemy}: {:?}", audit(&brain));
        let sel: usize = brain.find_els("SelectorRangeAntiChattering")[0];
        assert_eq!(f32_in(&brain, sel, "Range"), 35.0, "{enemy}");

        let seq_path: &String = ap.own.iter().find(|p| p.contains("TurnMoveAndAttack")).unwrap();
        let seq: Ainb = graph(&ap.entries, seq_path);
        assert!(audit(&seq).is_empty(), "{enemy}: {:?}", audit(&seq));
        let perm: usize = seq.find_els("SelectorGameBalanceAttackPermission")[0];
        let lim: crate::ainb::Input = seq.input(0, seq.find_in(perm, 0, "AttackPermissionLimit").unwrap()).unwrap();
        if enemy == "Enemy_Keese" {
            assert_eq!((lim.src, i32::from_le_bytes(lim.val.try_into().unwrap())), (-1, 20));
        } else {
            assert_eq!(i32::from_le_bytes(lim.val.try_into().unwrap()), 3);
        }
    }
}

#[test]
fn feat_invisible_keese_haunts_in_pairs_with_long_openings() {
    let Some(mut rf) = romfs() else { return };
    const TRUTH: &str = "Enemy_Keese_Truth";
    let shipped: BM<String, Vec<Shape>> = shipped_shapes(&mut rf);
    let (es, ap): (Vec<Entry>, Applied) = built(&mut rf, TRUTH, TRUTH);
    let mut graphs: usize = 0;
    for e in ap.entries.iter().filter(|e| e.name.ends_with(".ainb")) {
        let a: Ainb = Ainb::parse(&e.data).unwrap();
        assert!(audit(&a).is_empty(), "{}: {:?}", e.name, audit(&a));
        graphs += 1;
    }
    assert!(graphs > 20, "{graphs}");
    let a: Ainb = action_root(&ap);
    let orbit: &String = ap.own.iter().find(|p| p.contains("_PhantomCircle.action.circlemove")).unwrap();
    for i in (graph(&es, "AI/Keese.action.root.ainb").els.len()..a.els.len()).filter(|&i| !a.el_name(i).is_empty() && a.el_name(i) != stem(orbit)) {
        let known: &Vec<Shape> = shipped.get(a.el_name(i)).unwrap_or_else(|| panic!("{} is not a shipped node", a.el_name(i)));
        assert!(known.contains(&shape(&a, i)), "{} {:?}", a.el_name(i), shape(&a, i));
    }

    let back: Vec<usize> = kids(&a, a.cmd_root("BasicAttack:HauntingReturn").unwrap());
    assert_eq!((back.len(), back[2]), (4, back[0]));
    assert!(dives(&a, back[0], true));
    let retreat: Vec<usize> = under(&a, back[1]);
    assert_eq!(a.prop_f32(only(&a, &retreat, FLY), "SpeedMps"), Some(7.0));
    assert_eq!(a.prop_f32(only(&a, &retreat, COUNTER), "BaseFrameTime"), Some(110.0));
    let circle: Vec<usize> = kids(&a, a.cmd_root("BasicAttack:PhantomCircle").unwrap());
    assert_eq!(circle.len(), 3);
    assert_eq!(a.prop_f32(only(&a, &under(&a, circle[0]), COUNTER), "BaseFrameTime"), Some(150.0));
    assert!(dives(&a, circle[1], true));
    for opening in [back[3], circle[2]] {
        assert_eq!(a.prop_f32(only(&a, &under(&a, opening), COUNTER), "BaseFrameTime"), Some(60.0));
    }

    let brain: Ainb = graph(&ap.entries, ap.own.iter().find(|p| p.contains("brain.battle")).unwrap());
    assert_eq!(f32_in(&brain, brain.find_els("SelectorRangeAntiChattering")[0], "Range"), 24.0);
    let seq: Ainb = graph(&ap.entries, ap.own.iter().find(|p| p.contains("TurnMoveAndAttack")).unwrap());
    let perm: usize = seq.find_els("SelectorGameBalanceAttackPermission")[0];
    let lim: crate::ainb::Input = seq.input(0, seq.find_in(perm, 0, "AttackPermissionLimit").unwrap()).unwrap();
    assert_eq!((lim.src, lim.val), (-1, 2i32.to_le_bytes().to_vec()));

    let rst: crate::rsizetable::Rst = crate::rsizetable::load(&mut rf).unwrap();
    let recipes: [Recipe; 2] = [recipe("Enemy_Keese"), recipe(TRUTH)];
    let (made, _): (pk::Made, Vec<Note>) = stage_many(&mut rf, &|_| None, &rst, &[&recipes[0], &recipes[1]]).unwrap();
    for enemy in ["Enemy_Keese", TRUTH] {
        assert!(made.outs.iter().any(|o| o.path == pk::pack_of(enemy)), "{enemy}");
    }
    for p in &ap.own {
        assert!(made.sizes.iter().any(|(k, _)| k == p), "{p}");
    }
}
