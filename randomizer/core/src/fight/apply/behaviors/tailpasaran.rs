use super::anubis::{busy_counter, gated, steps_of};
use super::combat::{append_shooter_slot, clone_projectile, derived_projectile_name, Conversion};
use super::feints::{build_draw, timed};
use super::miniboss::own_brain;
use super::steer::{f32_le, live_target, s32_le, toward, VEC3};
use super::*;

const DONOR: &str = "Enemy_DungeonBoss_Barinade";
const BEAM: &str = "Enemy_DungeonBoss_Barinade_Beam";
const BEAM_NAME: &str = "Barinade_Beam";
const SLOT: &str = "LaserBeam";
const MUZZLE: &str = "Head";
const GLOW: &str = "Electric";
const SPEED: &str = "RunSpeed";
const RAY_AXIS: &str = "ToggleRayVector";
const RAY_Z: u32 = 883407282;
const KEEP_PARENT: &str = "IsKeepDependencyAfterShoot";
const POOL: &str = "MaxActors";
const ONCE: &str = "OutputOnlyOnEnter";
const PERMISSION: &str = "SelectorGameBalanceMeleeBattlePermission";
const FACE: &str = "ExecutePhysicsRigidBodyRotateToTargetForwardDir";
const TURN: &str = "ExecutePhysicsMainRigidBodyAngularVelocityMps";
const DIE: &str = "Bokoblin.action.interruptdie.module";
const CHILDREN: usize = 2;
const SEQUENCE: u16 = 2;
const STATE: u16 = 500;
const MIN_TELL: f32 = 22.0;
const DRIFT: f32 = 0.6;
const CRUISE: f32 = 2.0;

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "tailpasaran_laser",
    name: "Tailpasaran Laser",
    summary: "Let a Tailpasaran sometimes stop, glow and turn to the target, hold its aim still, then fire one straight electric beam from its head instead of its usual attack.",
    params: &[
        ParamDef { key: "chance", title: "Laser chance", unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(35), tried: Tried::No, choices: &[], note: "0 to 100 chance per attack. 0 turns the move off." },
        ParamDef { key: "min_dist", title: "Laser distance", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(4.0), tried: Tried::No, choices: &[], note: "0 to 11 metres. Any closer and the usual attack runs." },
        ParamDef { key: "charge_frames", title: "Laser charge", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(100.0), tried: Tried::No, choices: &[], note: "22 to 180 frames of glowing in place before the beam, including the locked aim." },
        ParamDef { key: "lock_frames", title: "Locked aim", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(40.0), tried: Tried::No, choices: &[], note: "22 frames up to the whole charge. The aim no longer follows the target during this last part." },
        ParamDef { key: "fire_frames", title: "Beam length in time", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(50.0), tried: Tried::No, choices: &[], note: "24 to 59 frames. The beam can hurt again after 60." },
        ParamDef { key: "recovery_frames", title: "Opening after the beam", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(60.0), tried: Tried::No, choices: &[], note: "12 to 180 frames of slow drifting." },
        ParamDef { key: "range", title: "Beam range", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(15.0), tried: Tried::No, choices: &[], note: "5 to 30 metres." },
        ParamDef { key: "damage", title: "Beam damage", unit: Unit::None, ty: Type::S32, default: ParamDefault::S32(4), tried: Tried::No, choices: &[], note: "1 to 8 base attack power." },
    ],
    heap_extra: 0x30000,
};

struct Laser {
    chance: i32,
    min_dist: f32,
    charge: f32,
    lock: f32,
    fire: f32,
    recovery: f32,
    range: f32,
    damage: i32,
}

fn read(values: &[(String, J)], at: usize) -> Result<Laser, Fail> {
    let l: Laser = Laser {
        chance: param_s32(&CARD, values, "chance", at)?,
        min_dist: param_f32(&CARD, values, "min_dist", at)?,
        charge: param_f32(&CARD, values, "charge_frames", at)?,
        lock: param_f32(&CARD, values, "lock_frames", at)?,
        fire: param_f32(&CARD, values, "fire_frames", at)?,
        recovery: param_f32(&CARD, values, "recovery_frames", at)?,
        range: param_f32(&CARD, values, "range", at)?,
        damage: param_s32(&CARD, values, "damage", at)?,
    };
    let rules: [(bool, &str); 8] = [
        ((0..=100).contains(&l.chance), "Use 0 to 100 percent for the laser chance"),
        ((0.0..=11.0).contains(&l.min_dist), "Use 0 to 11 metres for the laser distance"),
        ((MIN_TELL..=180.0).contains(&l.charge), "Use 22 to 180 frames for the laser charge"),
        (l.lock >= MIN_TELL && l.lock <= l.charge, "Use 22 frames up to the whole charge for the locked aim"),
        ((24.0..=59.0).contains(&l.fire), "Use 24 to 59 frames for the beam"),
        ((12.0..=180.0).contains(&l.recovery), "Use 12 to 180 frames for the opening after the beam"),
        ((5.0..=30.0).contains(&l.range), "Use 5 to 30 metres for the beam range"),
        ((1..=8).contains(&l.damage), "Use 1 to 8 for the beam damage"),
    ];
    match rules.iter().find(|(ok, _)| !ok) {
        Some((_, why)) => Err(Refusal::new(Kind::BadValue, (*why).to_string()).at_change(at).at_card(CARD.id).into()),
        None => Ok(l),
    }
}

fn turn_ray(st: &mut State, beam: &str) -> Result<(), Fail> {
    let pack: &mut super::super::ExtraPack = st.extra_packs.iter_mut().find(|p| p.actor == beam).ok_or(E::Format("tailpasaran_laser: the beam pack is missing"))?;
    let old: String = refd_opt(&pack.entries, &pk::actor_file(BEAM), "Components/ShootableRef").ok_or(E::Format("tailpasaran_laser: the beam has no ShootableRef"))?;
    let mut shot: By = By::parse(&find_entry(&pack.entries, &old)?.data)?;
    shot.root.set(RAY_AXIS, Nd::U32(RAY_Z));
    shot.root.set(KEEP_PARENT, Nd::Bool(true));
    let new: String = format!("Component/ShootableParam/{beam}.game__component__ShootableParam.bgyml");
    let own: String = pk::actor_file(beam);
    let actor: &mut Entry = pack.entries.iter_mut().find(|e| e.name == own).ok_or(E::Format("tailpasaran_laser: the beam has no actor file"))?;
    let mut param: By = By::parse(&actor.data)?;
    param.root.get_mut("Components").ok_or(E::Format("tailpasaran_laser: the beam has no Components"))?.set("ShootableRef", Nd::Str(format!("?{new}")));
    actor.data = param.write()?;
    pack.entries.push(Entry { name: new, data: shot.write()? });
    Ok(())
}

fn one_beam(st: &mut State, beam: &str) -> Result<(), Fail> {
    let wanted: String = pk::work(&pk::actor_file(beam));
    let slot: &mut Nd = st
        .bymls
        .values_mut()
        .filter_map(|(_, y)| y.root.get_mut("ShootableActorSettings").and_then(Nd::as_arr_mut))
        .flatten()
        .find(|s| s.get("Actor").and_then(Nd::as_str) == Some(wanted.as_str()))
        .ok_or(E::Format("tailpasaran_laser: the beam has no shooter slot"))?;
    slot.set(POOL, Nd::I32(1));
    Ok(())
}

fn still(a: &mut Ainb, seed: &str) -> Res<usize> {
    a.add_node(&Spec::node(TURN, seed).constant(1, "IsLocal", b_bytes(false)).constant(4, "AngularVelocity", v3_bytes([0.0; 3])))
}

fn quiet(a: &mut Ainb, seed: &str, slot: &[u8]) -> Res<[usize; 2]> {
    Ok([gohma::sleep_beam(a, &format!("{seed} sleep"), slot)?, fx::fade(a, &format!("{seed} dim"), GLOW)?])
}

fn find_turn(a: &Ainb) -> Res<usize> {
    a.find_els(FACE)
        .into_iter()
        .find(|&i| a.find_in(i, 2, "AngularVelocityScale").and_then(|g| a.input(2, g)).is_some_and(|x| x.val == f32_le(1.0)))
        .ok_or(E::Format("tailpasaran_laser: missing the full speed turn to the target"))
}

fn add_laser(a: &mut Ainb, seed: &str, l: &Laser, next: usize) -> Res<usize> {
    let s = |name: &str| -> String { format!("{seed} {name}") };
    let slot: Vec<u8> = gohma::key(a, SLOT);
    let world: Vec<u8> = gohma::key(a, "");
    let bone: Vec<u8> = gohma::key(a, MUZZLE);
    let me: usize = a.add_node(&Spec::query("QueryActorGetPosition", &s("position")).spare(VEC3, "Position"))?;
    let link: usize = live_target(a, &s("target"))?;
    let gap: usize = toward(a, &s("gap"), true, (me, "Position"), (link, "LastUpdatedPos"))?;
    let (origin, aim): (usize, usize) = gohma::aim_from_bone(a, seed, bone)?;
    a.set_prop_bool(aim, ONCE, true)?;

    let mut steps: Vec<usize> = Vec::new();
    if l.charge > l.lock {
        let wait: usize = a.add_node(&busy_counter(&s("track timer"), l.charge - l.lock))?;
        let glow: usize = fx::cue(a, &s("track glow"), GLOW)?;
        let vanilla: usize = find_turn(a)?;
        let face: usize = a.twin(vanilla, &s("track turn"))?;
        a.feed(face, VEC3, "TargetDir", gap, "TargetDirection")?;
        steps.push(a.add_node(&timed(&s("track"), &[wait, glow, face]))?);
    }

    let wait: usize = a.add_node(&busy_counter(&s("lock timer"), l.lock))?;
    let glow: usize = fx::cue(a, &s("lock glow"), GLOW)?;
    let halt: usize = still(a, &s("lock still"))?;
    let prepare: usize = gohma::prepare_beam(a, &s("prepare"), &slot, &world, origin, aim)?;
    let hold: usize = gohma::hold_start(a, &s("lock origin"), &slot, origin, "Translation")?;
    steps.push(a.add_node(&timed(&s("lock"), &[wait, glow, halt, prepare, hold]))?);

    let wait: usize = a.add_node(&busy_counter(&s("fire timer"), l.fire))?;
    let halt: usize = still(a, &s("fire still"))?;
    let shoot: usize = gohma::shoot_beam(a, &s("shoot"), &slot)?;
    let hold: usize = gohma::hold_start(a, &s("fire origin"), &slot, origin, "Translation")?;
    steps.push(a.add_node(&timed(&s("fire"), &[wait, halt, shoot, hold]))?);

    let wait: usize = a.add_node(&busy_counter(&s("recovery timer"), l.recovery))?;
    let [sleep, dim]: [usize; 2] = quiet(a, &s("end"), &slot)?;
    let halt: usize = still(a, &s("recovery still"))?;
    let drift: usize = add_bb_f32_set(a, &s("recovery speed"), SPEED, DRIFT)?;
    steps.push(a.add_node(&timed(&s("recovery"), &[wait, sleep, dim, halt, drift]))?);
    steps.push(add_bb_f32_set(a, &s("end speed"), SPEED, CRUISE)?);

    let enter: usize = add_bb_f32_set(a, &s("stop"), SPEED, 0.0)?;
    let update: usize = a.add_node(&steps_of(&s("steps"), &steps))?;
    let [sleep, dim]: [usize; 2] = quiet(a, &s("leave"), &slot)?;
    let cruise: usize = add_bb_f32_set(a, &s("leave speed"), SPEED, CRUISE)?;
    let leave: usize = a.add_node(&timed(&s("leave"), &[cruise, sleep, dim]))?;
    let state: usize = a.add_node(&Spec::composite(STATE, seed).prop(0, "ChildStateSyncPolicy", s32_le(0)).kid(enter, "Enter").kid(update, "Update").kid(leave, "Leave"))?;

    let far: usize = a.add_node(&Spec::query("QueryMathLessOrEqualF32", &s("far")).constant(2, "F32", f32_le(l.min_dist)).idle(2, "F32Base", f32_le(0.0)).out(1, "Bool"))?;
    a.feed(far, 2, "F32Base", gap, "TargetDistance")?;
    let roll: usize = a.add_node(&build_draw(&s("roll"), l.chance))?;
    let when: usize = a.add_node(&Spec::query("QueryLogicalConjunction", &s("when")).linked(1, "ValueA", roll, 0).linked(1, "ValueB", far, 0).out(1, "Result"))?;
    a.set_prop_bool(when, ONCE, true)?;
    gated(a, seed, when, state, next)
}

fn quiet_on_death(a: &mut Ainb, seed: &str) -> Res<()> {
    let [die] = a.find_els(DIE)[..] else { return Err(E::Format("tailpasaran_laser: expected one death action")) };
    let (death, _): (usize, usize) = a.parent_of(die)?;
    let first: usize = a.params[death].group(CHILDREN).first().map(|p| p.a as usize).ok_or(E::Format("tailpasaran_laser: the death sequence is empty"))?;
    if a.el_type(death) != SEQUENCE || first == die {
        return Err(E::Format("tailpasaran_laser: unexpected death sequence"));
    }
    let slot: Vec<u8> = gohma::key(a, SLOT);
    let [sleep, dim]: [usize; 2] = quiet(a, seed, &slot)?;
    let open: usize = a.add_node(&timed(seed, &[first, sleep, dim]))?;
    let at: usize = a.params[death].pl[CHILDREN][1] as usize;
    a.params[death].plugs[at].a = open as u32;
    Ok(())
}

pub(super) fn apply(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let l: Laser = read(values, at)?;
    if l.chance == 0 {
        return Ok(());
    }
    let beam: String = derived_projectile_name(BEAM_NAME, &n.enemy, "");
    let convert: Conversion = Conversion { damage: l.damage, spare_enemies: true, ..Conversion::default() };
    clone_projectile(&CARD, rf, st, at, BEAM, &beam, l.range, 1.0, 1.0, l.damage, &convert)?;
    turn_ray(st, &beam)?;
    append_shooter_slot(&CARD, es, rf, n, st, at, DONOR, BEAM, &beam, Some(SLOT))?;
    one_beam(st, &beam)?;
    let brain: String = own_brain(&CARD, es, n, st, at)?;
    let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&brain).ok_or(E::Format("tailpasaran_laser: brain missing"))?;
    let [permission] = a.find_els(PERMISSION)[..] else { return Err(E::Format("tailpasaran_laser: expected one attack permission").into()) };
    let usual: usize = a.params[permission].group(CHILDREN).first().map(|p| p.a as usize).ok_or(E::Format("tailpasaran_laser: the attack permission has no Execute"))?;
    let seed: String = format!("{} laser", n.enemy);
    let pick: usize = add_laser(a, &seed, &l, usual)?;
    let slot: usize = a.params[permission].pl[CHILDREN][1] as usize;
    a.params[permission].plugs[slot].a = pick as u32;
    quiet_on_death(a, &format!("{seed} death"))?;
    let errs: Vec<String> = audit(a);
    if !errs.is_empty() {
        return Err(E::Msg(format!("tailpasaran_laser: invalid AINB: {}", errs.join("; "))).into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::apply::{apply as apply_recipe, resolve_ref, Applied};
    use crate::fight::recipe::{parse, Layers, Recipe};

    const SHIPPED: &str = include_str!("../../../../../../data/behaviors/Enemy_C_Tailpasaran.json");
    const OWN_BEAM: &str = "Barinade_Beam_Enemy_C_Tailpasaran";
    const SLEEP: &str = "OneShotShooterRequestSleep";
    const SHOOT: &str = "OneShotShooterShoot";
    const PREPARE: &str = "ExecuteShooterPrepare";
    const HOLD: &str = "ExecuteShooterUpdateShootableActorDataOverrideStartPos";

    fn romfs() -> Option<Romfs> {
        let dir: std::path::PathBuf = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from)?;
        if dir.is_dir() { Romfs::open(&dir).ok() } else { None }
    }

    fn pack(rf: &mut Romfs, name: &str) -> Vec<Entry> {
        sarc::parse(&rf.read_zs(&pk::pack_of(name)).unwrap()).unwrap()
    }

    fn recipe(cards: &str) -> Recipe {
        parse(&format!(r#"{{"format": 2, "enemy": "Enemy_C_Tailpasaran", "base": "Enemy_Tailpasaran", "changes": [{cards}]}}"#)).unwrap()
    }

    fn laser(values: &str) -> String {
        format!(r#"{{"op": "behavior", "id": "laser", "card": "tailpasaran_laser", "values": {{{values}}}}}"#)
    }

    fn built(rf: &mut Romfs, r: &Recipe) -> Applied {
        let es: Vec<Entry> = pack(rf, "Enemy_Tailpasaran");
        apply_recipe(&es, r, rf).unwrap()
    }

    fn shipped(rf: &mut Romfs, on: bool) -> Applied {
        let r: Recipe = Layers::enhanced(on).resolve(&parse(SHIPPED).unwrap()).unwrap();
        built(rf, &r)
    }

    fn brain(ap: &Applied) -> Ainb {
        let a: Ainb = Ainb::parse(&find_entry(&ap.entries, "AI/Enemy_C_Tailpasaran.root.ainb").unwrap().data).unwrap();
        assert!(audit(&a).is_empty(), "{:?}", audit(&a));
        a
    }

    fn kids(a: &Ainb, i: usize) -> Vec<usize> {
        a.params[i].group(CHILDREN).iter().map(|p| p.a as usize).collect()
    }

    fn named(a: &Ainb, i: usize, child: &str) -> usize {
        a.params[i].group(CHILDREN).iter().find(|p| a.pool.get(p.b) == Some(child)).unwrap().a as usize
    }

    fn below(a: &Ainb, i: usize) -> Vec<usize> {
        let mut out: Vec<usize> = vec![i];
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

    fn source(a: &Ainb, i: usize, k: usize, name: &str) -> usize {
        usize::try_from(a.input(k, a.find_in(i, k, name).unwrap()).unwrap().src).unwrap()
    }

    fn speeds(a: &Ainb, i: usize) -> Vec<f32> {
        below(a, i)
            .into_iter()
            .filter(|&j| a.prop_str(j, "BlackboardKey") == Some(SPEED))
            .map(|j| f32::from_le_bytes(a.input(2, a.find_in(j, 2, "F32").unwrap()).unwrap().val[..4].try_into().unwrap()))
            .collect()
    }

    fn names(a: &Ainb, i: usize) -> Vec<&str> {
        kids(a, i).into_iter().map(|k| a.el_name(k)).collect()
    }

    fn frames(a: &Ainb, step: usize) -> f32 {
        let timer: usize = kids(a, step)[0];
        assert_eq!(a.prop_s32(timer, "ResultBeforeFinish"), Some(1));
        a.prop_f32(timer, "BaseFrameTime").unwrap()
    }

    fn pick(a: &Ainb) -> usize {
        kids(a, a.find_els(PERMISSION)[0])[0]
    }

    fn check_laser(a: &Ainb) {
        let gate: usize = pick(a);
        assert_eq!(a.prop_bool(gate, "IsNoSelectWhenChildBusy"), Some(true));
        let when: usize = source(a, gate, BOOL, "Input");
        assert_eq!(a.prop_bool(when, ONCE), Some(true));
        let far: usize = source(a, when, BOOL, "ValueB");
        assert_eq!(a.input(2, a.find_in(far, 2, "F32").unwrap()).unwrap().val, f32_le(4.0));
        let state: usize = named(a, gate, "True");
        assert_eq!(a.el_type(state), STATE);
        assert_eq!(speeds(a, named(a, state, "Enter")), [0.0]);
        let update: usize = named(a, state, "Update");
        let steps: Vec<usize> = kids(a, update);
        let [track, lock, fire, rest, end] = steps[..] else { panic!("{} steps", steps.len()) };
        assert_eq!([track, lock, fire, rest].map(|i| frames(a, i)), [60.0, 40.0, 50.0, 60.0]);
        assert!(frames(a, lock) >= MIN_TELL);
        assert!([track, lock, fire].iter().all(|&i| speeds(a, i).is_empty()));
        assert_eq!(speeds(a, rest), [DRIFT]);
        assert_eq!(speeds(a, end), [CRUISE]);

        assert_eq!(names(a, track)[1..], [fx::EMIT, FACE]);
        let face: usize = kids(a, track)[2];
        let dir: usize = source(a, face, VEC3, "TargetDir");
        assert_eq!(a.prop_bool(dir, ONCE), Some(false));
        assert_eq!(a.prop_bool(source(a, dir, VEC3, "TargetPosition"), ONCE), Some(false));
        assert_eq!(names(a, lock)[1..], [fx::EMIT, TURN, PREPARE, HOLD]);
        assert_eq!(names(a, fire)[1..], [TURN, SHOOT, HOLD]);
        for step in [lock, fire, rest] {
            let halt: usize = kids(a, step).into_iter().find(|&i| a.el_name(i) == TURN).unwrap();
            assert_eq!(a.input(VEC3, a.find_in(halt, VEC3, "AngularVelocity").unwrap()).unwrap().val, vec![0u8; 12]);
        }

        let [prepare] = a.find_els(PREPARE)[..] else { panic!("the beam is not prepared once") };
        assert_eq!(a.find_els(SHOOT).len(), 1);
        assert_eq!(a.in_str(prepare, "ActorName"), Some(SLOT));
        let split: usize = source(a, prepare, VEC3, "PreparePos");
        assert_eq!(a.prop_str(source(a, split, 5, "Matrix34f"), "BoneName"), Some(MUZZLE));
        assert_eq!(a.prop_bool(source(a, prepare, 5, "PrepareRot"), ONCE), Some(true));

        let leave: usize = named(a, state, "Leave");
        assert_eq!(speeds(a, leave), [CRUISE]);
        let death: usize = a.parent_of(a.find_els(DIE)[0]).unwrap().0;
        let opening: usize = kids(a, death)[0];
        assert_eq!(names(a, opening)[0], "OneShotAttentionSenderChangeValid");
        assert_eq!(kids(a, death).len(), 4);
        let sleeps: Vec<usize> = a.find_els(SLEEP);
        assert_eq!(sleeps.len(), 3);
        for branch in [rest, leave, opening] {
            let all: Vec<usize> = below(a, branch);
            assert_eq!(sleeps.iter().filter(|i| all.contains(i)).count(), 1);
            assert!(a.find_els(fx::FADE).iter().any(|&i| all.contains(&i) && a.in_str(i, "KeyName") == Some(GLOW)));
        }
    }

    fn bout_frames(a: &Ainb, i: usize) -> Vec<f32> {
        below(a, i).into_iter().filter_map(|j| a.prop_f32(j, "CountFrames")).collect()
    }

    #[test]
    fn feat_tailpasaran_laser_alone_wraps_the_usual_attack() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack(&mut rf, "Enemy_Tailpasaran");
        let vanilla: Ainb = Ainb::parse(&find_entry(&es, "AI/Enemy_Tailpasaran.root.ainb").unwrap().data).unwrap();
        let a: Ainb = brain(&built(&mut rf, &recipe(&laser(""))));
        check_laser(&a);
        assert_eq!(named(&a, pick(&a), "False"), pick(&vanilla));
        assert!(bout_frames(&a, pick(&a)).contains(&540.0));
    }

    #[test]
    fn feat_tailpasaran_laser_keeps_the_surge_and_its_bout_cap() {
        let Some(mut rf) = romfs() else { return };
        let a: Ainb = brain(&shipped(&mut rf, true));
        check_laser(&a);
        let surge: usize = named(&a, pick(&a), "False");
        assert_eq!(a.el_type(surge), SEQUENCE);
        assert_eq!(speeds(&a, surge), [0.6, 6.0, 0.6, 2.0]);
        let caps: Vec<f32> = bout_frames(&a, surge);
        assert!(caps.contains(&300.0) && !caps.contains(&540.0), "{caps:?}");
    }

    #[test]
    fn feat_tailpasaran_laser_is_absent_when_enhanced_is_off_or_the_chance_is_zero() {
        let Some(mut rf) = romfs() else { return };
        for ap in [shipped(&mut rf, false), built(&mut rf, &recipe(&laser(r#""chance": 0"#)))] {
            assert!(ap.extra_packs.is_empty());
            for e in ap.entries.iter().filter(|e| e.name.ends_with(".root.ainb")) {
                assert!(Ainb::parse(&e.data).unwrap().find_els(SHOOT).is_empty(), "{}", e.name);
            }
        }
    }

    #[test]
    fn feat_tailpasaran_laser_locks_for_the_whole_charge_when_asked() {
        let Some(mut rf) = romfs() else { return };
        let a: Ainb = brain(&built(&mut rf, &recipe(&laser(r#""charge_frames": 22, "lock_frames": 22"#))));
        let steps: Vec<usize> = kids(&a, named(&a, named(&a, pick(&a), "True"), "Update"));
        assert_eq!(steps.len(), 4);
        assert_eq!(frames(&a, steps[0]), 22.0);
    }

    #[test]
    fn feat_tailpasaran_laser_beam_has_its_own_damage_axis_range_and_sensors() {
        let Some(mut rf) = romfs() else { return };
        let ap: Applied = shipped(&mut rf, true);
        let [beam] = &ap.extra_packs[..] else { panic!("expected one beam pack") };
        assert_eq!((beam.actor.as_str(), beam.donor.as_deref()), (OWN_BEAM, Some(BEAM)));
        let vanilla: Vec<Entry> = pack(&mut rf, BEAM);
        for e in &vanilla {
            assert_eq!(find_entry(&beam.entries, &e.name).unwrap().data, e.data, "{}", e.name);
        }
        let own: Vec<&Entry> = beam.entries.iter().filter(|e| !vanilla.iter().any(|v| v.name == e.name)).collect();
        assert!(own.iter().all(|e| e.name.contains(OWN_BEAM) && e.name.len() <= 159));
        let read = |path: &str| -> By { By::parse(&find_entry(&beam.entries, path).unwrap().data).unwrap() };
        let actor: String = pk::actor_file(OWN_BEAM);

        let table: String = refd_opt(&beam.entries, &actor, "Components/GameParameterTableRef").unwrap();
        let attack: By = read(&refd_opt(&beam.entries, &table, "Components/gamebalance_AttackParam").unwrap());
        assert_eq!(attack.root.get("BaseAttackPower"), Some(&Nd::I32(4)));
        let elements = |y: &By| -> Vec<Nd> { y.root.get("AttackParams").and_then(Nd::as_arr).unwrap().iter().map(|r| r.get("DamageElements").unwrap().clone()).collect() };
        let was: By = read("GameBalance/AttackParam/Enemy_DungeonBoss_Barinade_Beam.game__gamebalance__AttackParam.bgyml");
        assert_eq!(elements(&attack), elements(&was));
        assert_eq!(elements(&attack), [Nd::Arr(vec![Nd::U32(murmur3_32(b"ElectricShock", 0))])]);

        let shot: By = read(&refd_opt(&beam.entries, &actor, "Components/ShootableRef").unwrap());
        assert_eq!(shot.root.get(RAY_AXIS), Some(&Nd::U32(RAY_Z)));
        assert_eq!(shot.root.get(KEEP_PARENT), Some(&Nd::Bool(true)));
        assert_eq!(shot.root.get("DamageInterval"), Some(&Nd::F32(60.0)));
        let beamos: Vec<Entry> = pack(&mut rf, "BeamosBeam");
        let beamos_shot: By = By::parse(&find_entry(&beamos, &refd_opt(&beamos, &pk::actor_file("BeamosBeam"), "Components/ShootableRef").unwrap()).unwrap().data).unwrap();
        assert_eq!(beamos_shot.root.get(RAY_AXIS), Some(&Nd::U32(RAY_Z)));

        let info: By = read(&refd_opt(&beam.entries, &actor, "Components/BlackboardRef").unwrap());
        let tables: &[Nd] = info.root.get("BlackboardParamTables").and_then(Nd::as_arr).unwrap();
        assert_eq!(tables.len(), 2);
        let values: By = read(&resolve_ref(tables[0].as_str().unwrap()).unwrap());
        let range: &Nd = values.root.get("BlackboardParamF32Array").and_then(Nd::as_arr).unwrap().iter().find(|r| r.get("BBKey").and_then(Nd::as_str) == Some("BeamosBeamRange")).unwrap();
        assert_eq!((range.get("InitVal"), range.get("IsInstanceParam")), (Some(&Nd::F32(15.0)), Some(&Nd::Bool(false))));

        let physics: String = refd_opt(&beam.entries, &actor, "Components/PhysicsRef").unwrap();
        let set: By = read(&refd_opt(&beam.entries, &physics, "ControllerSetPath").unwrap());
        for (list, field, want) in [("RigidBodySensorNamePathAry", "LayerSensor", "EnemyAttack"), ("CColSensorNamePathAry", "LayerHitMask", "EnemyAttackReceipt")] {
            let [row] = set.root.get(list).and_then(Nd::as_arr).unwrap() else { panic!("{list}") };
            let sensor: By = read(&resolve_ref(row.get("FilePath").and_then(Nd::as_str).unwrap()).unwrap());
            assert_eq!(sensor.root.get(field).and_then(Nd::as_str), Some(want));
        }
        assert_eq!(set.root.get("RigidBodyEntityNamePathAry"), Some(&Nd::Arr(Vec::new())));
    }

    #[test]
    fn feat_tailpasaran_laser_adds_one_shooter_slot_named_after_the_beam() {
        let Some(mut rf) = romfs() else { return };
        let ap: Applied = shipped(&mut rf, true);
        let shooter: String = refd_opt(&ap.entries, &pk::actor_file("Enemy_C_Tailpasaran"), "Components/ShooterRef").unwrap();
        let y: By = By::parse(&find_entry(&ap.entries, &shooter).unwrap().data).unwrap();
        let [slot] = y.root.get("ShootableActorSettings").and_then(Nd::as_arr).unwrap() else { panic!("expected one slot") };
        assert_eq!(slot.get("Actor").and_then(Nd::as_str), Some(pk::work(&pk::actor_file(OWN_BEAM)).as_str()));
        assert_eq!(super::super::combat::slot_hash(slot), Some(murmur3_32(SLOT.as_bytes(), 0)));
        assert!(!super::super::combat::waits_for_request(slot));
        assert!(ap.heap_extra >= CARD.heap_extra);
    }

    #[test]
    fn bug_tailpasaran_laser_always_sleeps_the_beam_it_fired() {
        let Some(mut rf) = romfs() else { return };
        let pool = |es: &[Entry], owner: &str, beam: &str| -> Option<Nd> {
            let shooter: String = refd_opt(es, &pk::actor_file(owner), "Components/ShooterRef").unwrap();
            let y: By = By::parse(&find_entry(es, &shooter).unwrap().data).unwrap();
            let rows: &[Nd] = y.root.get("ShootableActorSettings").and_then(Nd::as_arr).unwrap();
            let wanted: String = pk::work(&pk::actor_file(beam));
            rows.iter().find(|r| r.get("Actor").and_then(Nd::as_str) == Some(wanted.as_str())).unwrap().get("MaxActors").cloned()
        };
        assert_eq!(pool(&pack(&mut rf, DONOR), DONOR, BEAM), Some(Nd::I32(3)));
        assert_eq!(pool(&pack(&mut rf, "Enemy_Beamos"), "Enemy_Beamos", "BeamosBeam"), Some(Nd::I32(1)));
        let ap: Applied = shipped(&mut rf, true);
        assert_eq!(pool(&ap.entries, "Enemy_C_Tailpasaran", OWN_BEAM), Some(Nd::I32(1)));
        let a: Ainb = brain(&ap);
        for (node, index, name, count) in [(SLEEP, "Index", "ActorName", 3), (HOLD, "ShootableActorIndex", "ShootableActorName", 2)] {
            let nodes: Vec<usize> = a.find_els(node);
            assert_eq!(nodes.len(), count, "{node}");
            for i in nodes {
                assert_eq!(a.input(0, a.find_in(i, 0, index).unwrap()).unwrap().val, s32_le(0), "{node}");
                assert_eq!(a.in_str(i, name), Some(SLOT), "{node}");
            }
        }
    }

    #[test]
    fn feat_tailpasaran_laser_refuses_values_out_of_range() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack(&mut rf, "Enemy_Tailpasaran");
        for bad in [
            r#""chance": 101"#,
            r#""min_dist": 12"#,
            r#""charge_frames": 181"#,
            r#""lock_frames": 21"#,
            r#""charge_frames": 30, "lock_frames": 31"#,
            r#""fire_frames": 60"#,
            r#""fire_frames": 23"#,
            r#""recovery_frames": 11"#,
            r#""range": 31"#,
            r#""damage": 0"#,
            r#""damage": 9"#,
        ] {
            assert!(matches!(apply_recipe(&es, &recipe(&laser(bad)), &mut rf), Err(Fail::Refused(_))), "{bad}");
        }
    }
}
