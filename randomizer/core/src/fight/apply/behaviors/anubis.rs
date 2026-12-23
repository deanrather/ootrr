use super::feints::{build_draw, counter, rate, run_of, timed};
use super::miniboss::own_brain;
use super::*;
use crate::ainb::graft::SIMULTANEOUS;
use crate::difficulty::hook::{self, flag};

const SHOOT: &str = "OneShotShooterShoot";
const PREPARE: &str = "ExecuteShooterPrepare";
const PLAY_ONCE: &str = "OneShotASPlay";
const SET_BOOL: &str = "ExecuteBlackboardSetBool";
const FORCE: &str = "ExecuteGenericBoolForceResult";
const TRIGGER_EVENT: &str = "QueryASGetTriggerEvent";
const HOLD_EVENT: &str = "QueryASGetHoldEvent";
const FINISHED: &str = "QueryASIsCurrentCommandFinished";
const IDLE: &str = "ExecuteGenericDummyAction";
const PASS: &str = "ExecuteGenericSetResultSuccess";
const FIRE: &str = "Fire";
const REMAIN: &str = "HasRemainAttack";
const REQUEST: &str = "IsRequestAttack";
const CHILDREN: usize = 2;
const BUSY: i32 = 1;
const RELEASE_FRAME: f32 = 5.0;
const RATE_LAG: f32 = 1.0;
const MIN_TELL: i32 = 22;

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "anubis_volley",
    name: "Anubis Volley",
    summary: "Let Anubis fire without waiting for a swing, sometimes hold the charged orb before releasing it, and sometimes follow with one re-aimed second orb and a fixed opening.",
    params: &[
        ParamDef { key: "proactive_base_frames", title: "Unprovoked shot delay", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(150.0), tried: Tried::No, choices: &[], note: "0 to disable, or 60 to 1200 frames between unprovoked shots. Swinging still provokes a shot." },
        ParamDef { key: "proactive_random_frames", title: "Extra random delay", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(90.0), tried: Tried::No, choices: &[], note: "0 to 600 random frames added to each unprovoked shot delay." },
        ParamDef { key: "feint_chance", title: "Held shot chance", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(40), tried: Tried::No, choices: &[], note: "0 to 100 chance to hold the charged orb before releasing it." },
        ParamDef { key: "at", title: "Hold start frame", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(1), tried: Tried::No, choices: &[], note: "1 to 3 frames into Fire. The orb leaves at frame 5." },
        ParamDef { key: "hold", title: "Hold length", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(45), tried: Tried::No, choices: &[], note: "22 to 90 frames of slow motion. The hold must end before the orb leaves at frame 5." },
        ParamDef { key: "slow_rate", title: "Slow rate", unit: Unit::Ratio, ty: Type::F32, default: ParamDefault::F32(0.05), tried: Tried::No, choices: &[], note: "0.01 to 0.9 playback rate during the hold." },
        ParamDef { key: "double_chance", title: "Second shot chance", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(45), tried: Tried::No, choices: &[], note: "0 to 100 chance to follow with exactly one more shot, aimed again at the target." },
        ParamDef { key: "double_gap", title: "Second shot delay", unit: Unit::Frames, ty: Type::S32, default: ParamDefault::S32(24), tried: Tried::No, choices: &[], note: "22 to 90 frames with the second orb already glowing before Fire plays again." },
        ParamDef { key: "recovery_frames", title: "Opening after the second shot", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(24.0), tried: Tried::No, choices: &[], note: "1 to 240 frames after the second Fire animation ends." },
    ],
    heap_extra: 0x18000,
};

struct Volley {
    seq: usize,
    shoot: usize,
    fire: usize,
    charge: usize,
    charge_slot: usize,
    prepare: usize,
    release: usize,
    arm: usize,
    clears: Vec<usize>,
    hold_end: usize,
    hold_slot: usize,
    finish: usize,
}

fn only(v: Vec<usize>, what: &str) -> Res<usize> {
    match v.as_slice() {
        [one] => Ok(*one),
        _ => Err(E::Msg(format!("anubis_volley: expected one {what}, found {}", v.len()))),
    }
}

fn kids(a: &Ainb, i: usize) -> Vec<usize> {
    a.params[i].group(CHILDREN).iter().map(|p| p.a as usize).collect()
}

fn in_bool(a: &Ainb, i: usize, name: &str) -> Option<bool> {
    let x: crate::ainb::Input = a.input(BOOL, a.find_in(i, BOOL, name)?)?;
    Some(x.val.iter().any(|b| *b != 0))
}

fn setters(a: &Ainb, key: &str, v: bool) -> Vec<usize> {
    a.find_els(SET_BOOL)
        .into_iter()
        .filter(|&i| a.prop_str(i, "BlackboardKey") == Some(key) && in_bool(a, i, "Bool") == Some(v))
        .collect()
}

fn waits_on(a: &Ainb, query: &str) -> Res<usize> {
    let hits: Vec<usize> = a
        .find_els(FORCE)
        .into_iter()
        .filter(|&i| {
            a.find_in(i, BOOL, "Bool")
                .and_then(|g| a.input(BOOL, g))
                .and_then(|x| usize::try_from(x.src).ok())
                .is_some_and(|s| a.el_name(s) == query)
        })
        .collect();
    only(hits, query)
}

fn find_volley(a: &Ainb) -> Res<Volley> {
    let shoot: usize = only(a.find_els(SHOOT), SHOOT)?;
    let (seq, _): (usize, usize) = a.parent_of(shoot)?;
    let steps: Vec<usize> = kids(a, seq);
    let prepare: usize = only(a.find_els(PREPARE), PREPARE)?;
    let (charge, _): (usize, usize) = a.parent_of(prepare)?;
    let (charge_seq, charge_slot): (usize, usize) = a.parent_of(charge)?;
    let hold_end: usize = waits_on(a, HOLD_EVENT)?;
    let (hold_seq, hold_slot): (usize, usize) = a.parent_of(hold_end)?;
    if a.el_type(seq) != crate::ainb::graft::SEQUENTIAL || a.el_type(charge) != SIMULTANEOUS || charge_seq != seq || hold_seq != seq {
        return Err(E::Format("anubis_volley: the brain has no charge, shoot and hold sequence"));
    }
    let fire: usize = only(
        steps.iter().copied().filter(|&i| a.el_name(i) == PLAY_ONCE && a.prop_str(i, "ASCommand") == Some(FIRE)).collect(),
        "Fire step",
    )?;
    let mut clears: Vec<usize> = Vec::new();
    for key in [REQUEST, REMAIN] {
        clears.push(only(setters(a, key, false).into_iter().filter(|i| steps.contains(i)).collect(), key)?);
    }
    Ok(Volley {
        seq,
        shoot,
        fire,
        charge,
        charge_slot,
        prepare,
        release: waits_on(a, TRIGGER_EVENT)?,
        arm: only(setters(a, REMAIN, true), REMAIN)?,
        clears,
        hold_end,
        hold_slot,
        finish: waits_on(a, FINISHED)?,
    })
}

fn busy_counter(seed: &str, frames: f32) -> Spec<'_> {
    let mut s: Spec = counter(seed, frames);
    for x in s.props.iter_mut().filter(|x| x.1 == "ResultBeforeFinish") {
        x.2 = BUSY.to_le_bytes().to_vec();
    }
    s
}

fn steps_of<'a>(seed: &'a str, steps: &[usize]) -> Spec<'a> {
    let mut s: Spec = run_of(seed, steps, false);
    for x in s.props.iter_mut().filter(|x| x.1 == "IsUpdateNextInFrame") {
        x.2 = flag(true);
    }
    s
}

fn drawn(a: &mut Ainb, seed: &str, chance: i32, yes: usize, no: usize) -> Res<usize> {
    let roll: usize = a.add_node(&build_draw(&format!("{seed} roll"), chance))?;
    let gate: String = format!("{seed} gate");
    let mut s: Spec = hook::switch(&gate, roll, yes, no);
    for x in s.props.iter_mut().filter(|x| x.1 == "IsNoSelectWhenChildBusy") {
        x.2 = flag(true);
    }
    a.add_node(&s)
}

fn add_proactive(a: &mut Ainb, seed: &str, v: &Volley, base: f32, random: f32) -> Res<()> {
    let (watch, _): (usize, usize) = a.parent_of(v.arm)?;
    let (gate, slot): (usize, usize) = a.parent_of(watch)?;
    let timer_seed: String = format!("{seed} timer");
    let mut spec: Spec = counter(&timer_seed, base);
    for x in spec.props.iter_mut().filter(|x| x.1 == "RandomTimeMax") {
        x.2 = random.to_le_bytes().to_vec();
    }
    let timer: usize = a.add_node(&spec)?;
    let arm: usize = a.twin(v.arm, &format!("{seed} arm"))?;
    let cycle: usize = a.add_node(&run_of(&format!("{seed} cycle"), &[timer, arm], true))?;
    let pair: usize = a.add_node(&hook::both(&format!("{seed} beside watch"), watch, cycle))?;
    a.params[gate].plugs[slot].a = pair as u32;
    Ok(())
}

fn add_feint(a: &mut Ainb, seed: &str, v: &Volley, chance: i32, at: i32, hold: i32, slow: f32) -> Res<()> {
    let wind: usize = a.add_node(&counter(&format!("{seed} wind"), at as f32))?;
    let timer: usize = a.add_node(&counter(&format!("{seed} hold timer"), hold as f32))?;
    let pose: usize = a.add_node(&rate(&format!("{seed} slow"), slow))?;
    let held: usize = a.add_node(&timed(&format!("{seed} hold"), &[timer, pose]))?;
    let after: usize = a.add_node(&Spec::node(IDLE, &format!("{seed} after")))?;
    let timing: usize = a.add_node(&run_of(&format!("{seed} timing"), &[wind, held, after], false))?;
    let plain: usize = a.add_node(&Spec::node(IDLE, &format!("{seed} plain")))?;
    let side: usize = drawn(a, seed, chance, timing, plain)?;
    let wrapped: usize = a.add_node(&timed(&format!("{seed} charge"), &[v.charge, side]))?;
    a.params[v.seq].plugs[v.charge_slot].a = wrapped as u32;
    Ok(())
}

fn add_second(a: &mut Ainb, seed: &str, v: &Volley, chance: i32, gap: i32, recovery: f32) -> Res<()> {
    let arm: usize = a.twin(v.arm, &format!("{seed} arm"))?;
    let wait: usize = a.add_node(&busy_counter(&format!("{seed} gap"), gap as f32))?;
    let fire: usize = a.twin(v.fire, &format!("{seed} fire"))?;
    let release: usize = a.twin(v.release, &format!("{seed} release"))?;
    a.set_prop_s32(release, "FalseResult", BUSY)?;
    let after: usize = a.add_node(&Spec::node(IDLE, &format!("{seed} released")))?;
    let cue: usize = a.add_node(&steps_of(&format!("{seed} cue"), &[wait, fire, release, after]))?;
    let prepare: usize = a.twin(v.prepare, &format!("{seed} prepare"))?;
    let charge: usize = a.add_node(&hook::both(&format!("{seed} charge"), prepare, cue))?;
    let shoot: usize = a.twin(v.shoot, &format!("{seed} shoot"))?;
    let mut steps: Vec<usize> = vec![arm, charge, shoot];
    for (i, &c) in v.clears.iter().enumerate() {
        steps.push(a.twin(c, &format!("{seed} clear {i}"))?);
    }
    steps.push(a.twin(v.hold_end, &format!("{seed} hold end"))?);
    steps.push(a.twin(v.finish, &format!("{seed} finish"))?);
    steps.push(a.add_node(&busy_counter(&format!("{seed} recovery"), recovery))?);
    let run: usize = a.add_node(&steps_of(&format!("{seed} run"), &steps))?;
    let pass: usize = a.add_node(&Spec::node(PASS, &format!("{seed} pass")))?;
    let gate: usize = drawn(a, seed, chance, run, pass)?;
    let first: usize = a.params[v.seq].pl[CHILDREN][1] as usize;
    let name: u32 = a.pool.add("");
    a.params[v.seq].add_plug(CHILDREN, v.hold_slot - first + 1, Plug { a: gate as u32, b: name, extra: Vec::new() })
}

pub(super) fn apply(es: &[Entry], n: &Names, st: &mut State, at_idx: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let refuse = |why: &str| Refusal::new(Kind::BadValue, format!("{}: {why}", n.enemy)).at_change(at_idx).at_card(CARD.id);
    let base: f32 = param_f32(&CARD, values, "proactive_base_frames", at_idx)?;
    let random: f32 = param_f32(&CARD, values, "proactive_random_frames", at_idx)?;
    let feint_chance: i32 = param_s32(&CARD, values, "feint_chance", at_idx)?;
    let wind_at: i32 = param_s32(&CARD, values, "at", at_idx)?;
    let hold: i32 = param_s32(&CARD, values, "hold", at_idx)?;
    let slow: f32 = param_f32(&CARD, values, "slow_rate", at_idx)?;
    let double_chance: i32 = param_s32(&CARD, values, "double_chance", at_idx)?;
    let gap: i32 = param_s32(&CARD, values, "double_gap", at_idx)?;
    let recovery: f32 = param_f32(&CARD, values, "recovery_frames", at_idx)?;
    if (base != 0.0 && !(60.0..=1200.0).contains(&base)) || !(0.0..=600.0).contains(&random) {
        return Err(refuse("Use 0 or 60 to 1200 frames between unprovoked shots and 0 to 600 random frames").into());
    }
    if !(0..=100).contains(&feint_chance) || !(0..=100).contains(&double_chance) {
        return Err(refuse("Use 0 to 100 percent for both chances").into());
    }
    if !(1..=3).contains(&wind_at) || !(MIN_TELL..=90).contains(&hold) || !(0.01..=0.9).contains(&slow) {
        return Err(refuse("Use hold start 1 to 3, hold length 22 to 90 and slow rate 0.01 to 0.9").into());
    }
    if wind_at as f32 + RATE_LAG + hold as f32 * slow > RELEASE_FRAME {
        return Err(refuse("The hold runs past frame 5 where the orb leaves: use a shorter hold or a lower slow rate").into());
    }
    if !(MIN_TELL..=90).contains(&gap) || !(1.0..=240.0).contains(&recovery) {
        return Err(refuse("Use 22 to 90 frames before the second shot and 1 to 240 recovery frames").into());
    }
    let brain: String = own_brain(&CARD, es, n, st, at_idx)?;
    let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&brain).ok_or(E::Format("anubis_volley: brain missing"))?;
    let v: Volley = find_volley(a)?;
    let seed: String = format!("{} volley", n.enemy);
    if base > 0.0 {
        add_proactive(a, &format!("{seed} proactive"), &v, base, random)?;
    }
    if feint_chance > 0 {
        add_feint(a, &format!("{seed} feint"), &v, feint_chance, wind_at, hold, slow)?;
    }
    if double_chance > 0 {
        add_second(a, &format!("{seed} second"), &v, double_chance, gap, recovery)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::apply::{apply as apply_recipe, Applied};
    use crate::fight::recipe::{parse, Change, Layers, Recipe};

    const PLACED: &str = include_str!("../../../../../../data/behaviors/Enemy_Anubis.json");
    const CLONE: &str = include_str!("../../../../../../data/behaviors/Enemy_C_Anubis.json");
    const BRAIN: &str = "AI/Enemy_Anubis.root.ainb";
    const EVENTS: &str = "AnimationEvent/AsNode/Enemy_Anubis.root.baev.zs";

    fn romfs() -> Option<Romfs> {
        let dir: std::path::PathBuf = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from)?;
        if dir.is_dir() { Romfs::open(&dir).ok() } else { None }
    }

    fn pack(rf: &mut Romfs) -> Vec<Entry> {
        sarc::parse(&rf.read_zs(&pk::pack_of("Enemy_Anubis")).unwrap()).unwrap()
    }

    fn vanilla(es: &[Entry]) -> Ainb {
        Ainb::parse(&find_entry(es, BRAIN).unwrap().data).unwrap()
    }

    fn built(es: &[Entry], rf: &mut Romfs, raw: &str, on: bool) -> Applied {
        let r: Recipe = Layers::enhanced(on).resolve(&parse(raw).unwrap()).unwrap();
        apply_recipe(es, &r, rf).unwrap()
    }

    fn brain_of(ap: &Applied) -> Ainb {
        let path: &String = ap.own.iter().find(|p| p.ends_with(".root.ainb")).unwrap();
        Ainb::parse(&find_entry(&ap.entries, path).unwrap().data).unwrap()
    }

    fn audit_all(ap: &Applied) {
        for e in ap.entries.iter().filter(|e| e.name.ends_with(".ainb")) {
            let found: Vec<String> = audit(&Ainb::parse(&e.data).unwrap());
            assert!(found.is_empty(), "{}: {found:?}", e.name);
        }
    }

    fn set_of(mut v: Vec<u16>) -> Vec<u16> {
        v.sort_unstable();
        v.dedup();
        v
    }

    fn check_moves(a: &Ainb, first_new: usize) {
        for i in first_new..a.els.len() {
            assert_eq!(set_of(a.queries_listed(i)), set_of(a.queries_read(i)), "element {i} query list");
            if a.query_pos(i).is_none() {
                assert!(a.parent_of(i).is_ok(), "element {i} {} is not placed once", a.el_name(i));
            }
        }
        for name in [SHOOT, PREPARE] {
            assert_eq!(a.find_els(name).len(), 2, "{name}");
        }
        let shoots: Vec<usize> = a.find_els(SHOOT);
        let read = |i: usize| -> Vec<(String, String, i16, u32, Vec<u8>)> {
            a.slots(i)[1].iter().map(|s| (s.name.to_string(), s.class.to_string(), s.src, s.flags, s.val.clone())).collect()
        };
        assert_eq!(read(shoots[0]), read(shoots[1]), "the second shot must aim and spawn like the first");
        let sources: Vec<usize> = a.slots(shoots[0])[1].iter().filter_map(|s| usize::try_from(s.src).ok()).collect();
        let names: Vec<&str> = sources.iter().map(|&s| a.el_name(s)).collect();
        assert_eq!(names, ["QueryMathCalcDirAndDistToTarget", "QueryBlackboardOverwriteParamAddBool"]);
        for src in sources {
            let readers: Vec<usize> = a.params[src].group(0).iter().map(|p| p.a as usize).collect();
            assert!(shoots.iter().all(|s| readers.contains(s)), "{} does not list both shots", a.el_name(src));
        }

        let rates: Vec<usize> = a.find_els("ExecuteSetASRate");
        assert_eq!(rates.len(), 1);
        assert_eq!(a.prop_bool(rates[0], "IsUndoOnLeave"), Some(true));
        assert_eq!(a.find_els("QueryGenericGetRandomBool").len(), 2);

        let arms: Vec<usize> = setters(a, REMAIN, true);
        assert_eq!(arms.len(), 3);
        let looped: usize = arms
            .iter()
            .filter(|&&i| {
                let (p, _): (usize, usize) = a.parent_of(i).unwrap();
                a.prop_bool(p, "IsLoop") == Some(true) && a.prop_f32(kids(a, p)[0], "RandomTimeMax") == Some(90.0)
            })
            .count();
        assert_eq!(looped, 1);

        let (volley, _): (usize, usize) = a.parent_of(shoots[0]).unwrap();
        let steps: Vec<usize> = kids(a, volley);
        assert_eq!(steps.len(), 9);
        assert_eq!(a.prop_bool(volley, "IsLoop"), Some(false));
        let (second, _): (usize, usize) = a.parent_of(shoots[1]).unwrap();
        assert_eq!(a.prop_bool(second, "IsLoop"), Some(false));
        assert_eq!(a.parent_of(second).unwrap().0, steps[7], "the second shot sits between the hold wait and the vanilla exit");
        let tail: Vec<usize> = kids(a, second);
        assert_eq!(tail.len(), 8);
        assert_eq!(in_bool(a, tail[3], "Bool"), Some(false));
        assert_eq!(in_bool(a, tail[4], "Bool"), Some(false));
        assert_eq!(a.prop_s32(tail[5], "TrueResult"), Some(BUSY));
        assert_eq!(a.prop_s32(tail[6], "FalseResult"), Some(BUSY));
        assert_eq!(a.prop_s32(tail[7], "ResultBeforeFinish"), Some(BUSY));
        assert_eq!(a.prop_f32(tail[7], "BaseFrameTime"), Some(24.0));
        let raw: Vec<u8> = a.write().unwrap();
        assert_eq!(Ainb::parse(&raw).unwrap().write().unwrap(), raw);
    }

    #[test]
    fn feat_anubis_in_place_moves_audit_clean_and_are_absent_when_enhanced_is_off() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack(&mut rf);
        let off: Applied = built(&es, &mut rf, PLACED, false);
        assert_eq!(off.heap_extra, 0);
        for e in &es {
            assert_eq!(find_entry(&off.entries, &e.name).unwrap().data, e.data, "{} changed with Enhanced off", e.name);
        }
        let on: Applied = built(&es, &mut rf, PLACED, true);
        assert_eq!(on.heap_extra, CARD.heap_extra);
        audit_all(&on);
        check_moves(&brain_of(&on), vanilla(&es).els.len());
    }

    #[test]
    fn feat_anubis_clone_inherits_the_moves_beside_home_symmetry() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack(&mut rf);
        let off: Ainb = brain_of(&built(&es, &mut rf, CLONE, false));
        assert_eq!(off.find_els(SHOOT).len(), 1);
        let on: Applied = built(&es, &mut rf, CLONE, true);
        audit_all(&on);
        let a: Ainb = brain_of(&on);
        check_moves(&a, off.els.len());
        let home: usize = a.find_els("QueryActorGetReferenceLinkDstActorInfo").into_iter().filter(|&i| a.in_str(i, "LinkName") == Some("HomePos")).count();
        assert_eq!(home, 1);
        for e in &es {
            assert_eq!(find_entry(&on.entries, &e.name).unwrap().data, e.data, "the clone changed vanilla {}", e.name);
        }
    }

    #[test]
    fn feat_anubis_volley_refuses_unfair_values_and_zero_turns_each_move_off() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack(&mut rf);
        let mk = |values: Vec<(&str, J)>| -> Recipe {
            let mut r: Recipe = parse(PLACED).unwrap();
            r.enhanced = Vec::new();
            r.changes = vec![Change::Behavior {
                id: "v".to_string(),
                card: CARD.id.to_string(),
                values: values.into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
            }];
            r
        };
        for bad in [
            vec![("proactive_base_frames", J::Int(30))],
            vec![("proactive_random_frames", J::Int(601))],
            vec![("feint_chance", J::Int(101))],
            vec![("double_chance", J::Int(-1))],
            vec![("at", J::Int(8))],
            vec![("hold", J::Int(21))],
            vec![("slow_rate", J::Num(0.15))],
            vec![("double_gap", J::Int(6))],
            vec![("recovery_frames", J::Int(0))],
        ] {
            assert!(matches!(apply_recipe(&es, &mk(bad.clone()), &mut rf), Err(Fail::Refused(_))), "{bad:?}");
        }
        let none: Vec<(&str, J)> = vec![("proactive_base_frames", J::Int(0)), ("feint_chance", J::Int(0)), ("double_chance", J::Int(0))];
        let a: Ainb = brain_of(&apply_recipe(&es, &mk(none), &mut rf).unwrap());
        assert_eq!(a.els.len(), vanilla(&es).els.len());
    }

    #[test]
    fn feat_anubis_release_frame_matches_the_fire_animation_event() {
        let Some(mut rf) = romfs() else { return };
        let b: Vec<u8> = rf.read_zs(EVENTS).unwrap();
        let word = |o: usize| -> usize { u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) as usize };
        let name: usize = b.windows(9).position(|w| w == b"ObjThrow\0").unwrap();
        let rows: Vec<usize> = (0..b.len() - 0x30).step_by(8).filter(|&o| word(o) == name && word(o + 0x2c) == 2).collect();
        assert_eq!(rows.len(), 1);
        let at: f32 = f32::from_bits(word(word(rows[0] + 8) + 0x10) as u32);
        assert_eq!(at, RELEASE_FRAME);
    }
}
