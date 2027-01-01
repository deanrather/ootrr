use super::super::Applied;
use super::*;
use crate::fight::recipe::{Change, Layers, Recipe};
use crate::fight::standalone::friendly_fire_op;

const LARVA: &str = "Enemy_Gohma_Larva";
const POUNCE: &str = "GohmaLarva.action.basicattack.module";
const INVINCIBLE: &str = "ExecuteInvincible";
const SHOOT: &str = "OneShotShooterShoot";
const PREPARE: &str = "ExecuteShooterPrepare";
const COUNTER: &str = "ExecuteGenericCounter";
const MOVE_ATTACK: &str = "game__bsa__ActionSeq_MoveToAndAttack";
const CHILDREN: usize = 2;
const VARIATIONS: [&str; 4] = ["DelayedPounceShort", "DelayedPounceLong", "DoublePounce", "VenomGlob"];

fn romfs() -> Option<Romfs> {
    let dir: std::path::PathBuf = ootrr_game::test_romfs::path();
    if !dir.join("Pack").is_dir() {
        return None;
    }
    Romfs::open(&dir).ok()
}

fn shipped() -> Recipe {
    crate::custom_enemies::shipped_in_place().unwrap().into_iter().find(|r| r.enemy == LARVA).unwrap()
}

fn built(rf: &mut Romfs, r: &Recipe) -> (Vec<Entry>, Applied) {
    let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(LARVA)).unwrap()).unwrap();
    let ap: Applied = crate::fight::apply::apply(&es, r, rf).unwrap();
    (es, ap)
}

fn enhanced(rf: &mut Romfs) -> (Vec<Entry>, Applied) {
    let r: Recipe = Layers::enhanced(true).resolve(&shipped()).unwrap();
    built(rf, &r)
}

fn action_root(ap: &Applied) -> Ainb {
    let path: &String = ap.own.iter().find(|p| p.ends_with(".action.root.ainb")).unwrap();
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

fn count(a: &Ainb, top: usize, name: &str) -> usize {
    under(a, top).into_iter().filter(|&i| a.el_name(i) == name).count()
}

fn fight_sequences(es: &[Entry]) -> Vec<Nd> {
    let bsa: String = refd_opt(es, &pk::actor_file(LARVA), "Components/BSARef").unwrap();
    let sched: String = refd_opt(es, &bsa, "SchedulerParamPath").unwrap();
    let by: By = By::parse(&find_entry(es, &sched).unwrap().data).unwrap();
    let paths: Vec<String> = by
        .root
        .get("BrainVerbs")
        .and_then(Nd::as_arr)
        .unwrap()
        .iter()
        .filter_map(|v| v.get("ActionSeqContainer").and_then(Nd::as_str).and_then(crate::fight::apply::resolve_ref))
        .filter(|p| p.contains("LandBattle"))
        .collect();
    assert_eq!(paths.len(), 1, "{paths:?}");
    let asc: By = By::parse(&find_entry(es, &paths[0]).unwrap().data).unwrap();
    asc.root.get("ActionSeqs").and_then(Nd::as_arr).unwrap().to_vec()
}

#[test]
fn feat_gohma_larva_adds_only_the_default_friendly_fire_when_enhanced_is_off() {
    let off: Recipe = Layers::enhanced(false).resolve(&shipped()).unwrap();
    assert_eq!(off.changes, [friendly_fire_op()]);
    let Some(mut rf) = romfs() else { return };
    let (es, ap): (Vec<Entry>, Applied) = built(&mut rf, &off);
    assert!(ap.extra_packs.is_empty() && ap.wards.is_empty());
    for p in &ap.own {
        assert!(!p.ends_with(".ainb") && !p.contains("/BSA/") && !p.contains("ShooterParam"), "{p}");
    }
    for e in es.iter().filter(|e| !e.name.starts_with("Actor/")) {
        assert!(find_entry(&ap.entries, &e.name).unwrap().data == e.data, "{}", e.name);
    }
    let mut bare: Recipe = off;
    bare.changes.clear();
    let (es, ap): (Vec<Entry>, Applied) = built(&mut rf, &bare);
    assert!(ap.own.is_empty());
    assert_eq!(ap.entries.len(), es.len());
    for e in &es {
        assert!(find_entry(&ap.entries, &e.name).unwrap().data == e.data, "{}", e.name);
    }
}

#[test]
fn feat_gohma_larva_enhanced_graphs_audit_clean_and_reach_every_move() {
    let Some(mut rf) = romfs() else { return };
    let (_, ap): (Vec<Entry>, Applied) = enhanced(&mut rf);
    assert!(ap.notes.is_empty(), "{:?}", ap.notes);
    let all: Vec<&Entry> = ap.entries.iter().chain(ap.extra_packs.iter().flat_map(|p| &p.entries)).collect();
    for e in all.into_iter().filter(|e| e.name.ends_with(".ainb")) {
        let a: Ainb = Ainb::parse(&e.data).unwrap();
        assert!(audit(&a).is_empty(), "{}: {:?}", e.name, audit(&a));
    }
    let a: Ainb = action_root(&ap);
    let live: Vec<usize> = under(&a, a.cmd_root("BasicAttack").unwrap());
    for variation in VARIATIONS {
        let command: String = format!("BasicAttack:{variation}");
        let root: usize = a.cmd_root(&command).unwrap_or_else(|| panic!("missing {command}"));
        assert!(live.contains(&root), "BasicAttack never reaches {command}");
    }
}

#[test]
fn feat_gohma_larva_ward_covers_single_pounces_but_not_the_chain_or_the_glob() {
    let Some(mut rf) = romfs() else { return };
    let (_, ap): (Vec<Entry>, Applied) = enhanced(&mut rf);
    assert_eq!(ap.wards.len(), 1);
    assert_eq!((ap.wards[0].user.as_str(), ap.wards[0].scale), (LARVA, 0.55));
    let a: Ainb = action_root(&ap);
    let pounces: Vec<usize> = a.find_els(POUNCE);
    assert_eq!(pounces.len(), 1);
    let warded = |variation: &str| -> usize { count(&a, a.cmd_root(&format!("BasicAttack:{variation}")).unwrap(), INVINCIBLE) };
    assert_eq!(VARIATIONS.map(warded), [1, 1, 0, 0]);
    let chain: Vec<usize> = kids(&a, a.cmd_root("BasicAttack:DoublePounce").unwrap());
    assert_eq!(chain.iter().filter(|&&i| i == pounces[0]).count(), 2);
    let glob: usize = a.cmd_root("BasicAttack:VenomGlob").unwrap();
    assert!(!under(&a, glob).contains(&pounces[0]));
}

#[test]
fn feat_gohma_larva_glob_has_its_slot_tell_and_range_gate() {
    let Some(mut rf) = romfs() else { return };
    let (_, ap): (Vec<Entry>, Applied) = enhanced(&mut rf);
    assert_eq!(ap.extra_packs.len(), 1);
    let shooter: String = refd_opt(&ap.entries, &pk::actor_file(LARVA), "Components/ShooterRef").unwrap();
    let by: By = By::parse(&find_entry(&ap.entries, &shooter).unwrap().data).unwrap();
    let rows: &[Nd] = by.root.get("ShootableActorSettings").and_then(Nd::as_arr).unwrap();
    assert_eq!(rows.len(), 1);
    let key: Option<u32> = match rows[0].get("KeyHash") {
        Some(Nd::U32(v)) => Some(*v),
        Some(Nd::I32(v)) => Some(*v as u32),
        _ => None,
    };
    assert_eq!(key, Some(murmur3_32(b"Octorok_Bullet", 0)));

    let a: Ainb = action_root(&ap);
    let glob: Vec<usize> = under(&a, a.cmd_root("BasicAttack:VenomGlob").unwrap());
    let named = |name: &str| -> Vec<usize> { glob.iter().copied().filter(|&i| a.el_name(i) == name).collect() };
    let shots: Vec<usize> = named(SHOOT);
    assert_eq!(shots.len(), 1);
    assert_eq!(a.in_str(shots[0], "ActorName"), Some("Octorok_Bullet"));
    let prepares: Vec<usize> = named(PREPARE);
    assert_eq!(prepares.len(), 1);
    assert_eq!(a.in_str(prepares[0], "TrackBoneName"), Some("Eyeball"));
    assert!(named(fx::EMIT).iter().any(|&i| a.in_str(i, "XLinkKeyName") == Some("Attack_PointLight")));
    assert!(named(fx::FADE).iter().any(|&i| a.in_str(i, "KeyName") == Some("Attack_PointLight")));
    let frames: Vec<f32> = named(COUNTER).into_iter().filter_map(|i| a.prop_f32(i, "BaseFrameTime")).collect();
    for want in [100.0, 30.0, 45.0, 25.0, 15.0, 55.0] {
        assert!(frames.contains(&want), "{want} missing from {frames:?}");
    }
    let plays: Vec<&str> = glob.iter().filter_map(|&i| a.prop_str(i, "ASCommand")).collect();
    for want in ["PreAttack_Start", "PreAttack_Wait", "Attack_Hit_Anticipation"] {
        assert!(plays.contains(&want), "{want} missing from {plays:?}");
    }
    let limits: Vec<Vec<u8>> = a.find_els("QueryMathLessOrEqualF32").into_iter().map(|i| a.input(2, a.find_in(i, 2, "F32Base").unwrap()).unwrap().val.to_vec()).collect();
    assert_eq!(limits, [3.0f32.to_le_bytes().to_vec()]);
}

#[test]
fn feat_gohma_larva_raises_both_attack_permission_limits_and_nothing_else() {
    let Some(mut rf) = romfs() else { return };
    let (es, ap): (Vec<Entry>, Applied) = enhanced(&mut rf);
    let mut was: Vec<Nd> = fight_sequences(&es);
    let now: Vec<Nd> = fight_sequences(&ap.entries);
    let limits = |seqs: &[Nd]| -> Vec<Option<Nd>> {
        seqs.iter().filter(|s| s.get("$type").and_then(Nd::as_str) == Some(MOVE_ATTACK)).map(|s| s.get("AttackPermissionLimit").cloned()).collect()
    };
    assert_eq!(limits(&was), vec![Some(Nd::I32(2)); 2]);
    assert_eq!(limits(&now), vec![Some(Nd::I32(4)); 2]);
    for s in was.iter_mut().filter(|s| s.get("$type").and_then(Nd::as_str) == Some(MOVE_ATTACK)) {
        s.set("AttackPermissionLimit", Nd::I32(4));
    }
    assert_eq!(was, now);
}

#[test]
fn feat_attack_permission_limit_refuses_a_circle_distance_without_range_keep_move() {
    let Some(mut rf) = romfs() else { return };
    let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(LARVA)).unwrap()).unwrap();
    let mut r: Recipe = Layers::enhanced(false).resolve(&shipped()).unwrap();
    r.changes = vec![Change::Behavior {
        id: "swarm".to_string(),
        card: "attack_permission_limit".to_string(),
        values: vec![("limit".to_string(), J::Int(4)), ("back_layer_distance".to_string(), J::Num(2.4))],
    }];
    let why: String = crate::fight::apply::apply(&es, &r, &mut rf).err().unwrap().to_string();
    assert!(why.contains("back_layer_distance needs a RangeKeepMove entry"), "{why}");
}
