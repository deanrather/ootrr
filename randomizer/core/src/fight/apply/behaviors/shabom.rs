use super::combat::{attach_shooter_pack, derived_projectile_name, random_bool_node, switch_enter_only, Conversion};
use super::feints::{build_play, counter, run_of, timed, IDLE};
use super::miniboss::own_brain;
use super::projectile::{prepare_at, release, velocity_along, HAS_PREPARED, STATE};
use super::steer::{f32_le, s32_le, toward, U32_PTR, VEC3};
use super::*;
use crate::ainb::build::{Src, LINKED};
use crate::difficulty::spawn::{BB_BOOL, BB_HEAD, BB_PLAIN, BB_SIZES, BB_TYPES};

const MOVE: &str = "ExecuteShabomMove";
const DIE: &str = "Bokoblin.action.interruptdie.module";
const DEAD: &str = "QueryDeathIsDead";
const REQUEST_SLEEP: &str = "OneShotShooterRequestSleep";
const DISTANCE: &str = "SelectorMathLessOrEqualF32";
const SUCCESS: &str = "ExecuteGenericSetResultSuccess";
const WAITING: &str = "ExecuteGenericSetResultNone";
const PARAM_DIR: &str = "GameParameter/ShabomParam/";
const SPEED: &str = "Speed";
const JUMP: &str = "JumpHight";
const ANTIC: &str = "IsShabomAntic";
const HOLD: &str = "IsShabomHold";
const REBOUND: &str = "IsShabomRebound";
const BONE: &str = "Skl_Root";
const APPEAR: &str = "Appear";
const MOVING: &str = "Move";
const RESTING: &str = "Wait";
const SPIT_SLOT: &str = "BubbleSpit";
const DART_SLOT: &str = "PressureDart";
const SPIT_DONOR: (&str, &str) = ("Enemy_Octorok", "Octorok_Bullet");
const DART_DONOR: (&str, &str) = ("Enemy_SkullKid", "SkullKid_Bullet");
pub(crate) const DONORS: [&str; 4] = [SPIT_DONOR.0, SPIT_DONOR.1, DART_DONOR.0, DART_DONOR.1];
const BOOL_IN: usize = 1;
const F32_IN: usize = 2;
const CHILDREN: usize = 2;
const BB_F32: usize = 3;
const NAME_MASK: u32 = 0x3f_ffff;
const SHIELDED: i16 = 1;
const BOUNCED: i16 = 2;
const REPEL_FRAMES: f32 = 20.0;
const MIN_TELL: f32 = 22.0;

const fn frames(key: &'static str, title: &'static str, v: f32, note: &'static str) -> ParamDef {
    ParamDef { key, title, unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(v), tried: Tried::No, choices: &[], note }
}

const fn chance(key: &'static str, title: &'static str, v: i32, note: &'static str) -> ParamDef {
    ParamDef { key, title, unit: Unit::Percent, ty: Type::S32, default: ParamDefault::S32(v), tried: Tried::No, choices: &[], note }
}

const fn metres(key: &'static str, title: &'static str, v: f32, note: &'static str) -> ParamDef {
    ParamDef { key, title, unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(v), tried: Tried::No, choices: &[], note }
}

const fn speed(key: &'static str, title: &'static str, v: f32, note: &'static str) -> ParamDef {
    ParamDef { key, title, unit: Unit::MS, ty: Type::F32, default: ParamDefault::F32(v), tried: Tried::No, choices: &[], note }
}

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "shabom_antics",
    name: "Shabom Antics",
    summary: "Give a Shabom a swelling dash, two shots, a counter-shot after it bounces off a shield, and a faster rebound off walls and floors.",
    params: &[
        frames("base_frames", "Attack delay", 150.0, "30 to 1200 frames between attacks."),
        frames("random_frames", "Extra random delay", 90.0, "0 to 600 random frames added to each attack delay."),
        chance("surge_chance", "Surge chance", 40, "0 to 100 chance to dash when the delay ends. 0 turns it off. Up close, the chance of each shot that is out of range is added to it."),
        chance("spit_chance", "Spit chance", 35, "0 to 100 chance to shoot the slow pellet when the delay ends."),
        chance("dart_chance", "Dart chance", 25, "0 to 100 chance to shoot the fast dart when the delay ends. The three chances add up to 100 at most."),
        chance("rebound_chance", "Counter-shot chance", 75, "0 to 100 chance to shoot the pellet after bouncing off a shield."),
        metres("min_spit_distance", "Nearest spit", 4.0, "0 or more metres to the player."),
        metres("min_dart_distance", "Nearest dart", 4.5, "0 or more metres to the player."),
        metres("max_ranged_distance", "Farthest shot", 16.0, "More than both nearest distances, up to 60 metres."),
        frames("swell_frames", "Swell length", 36.0, "22 to 120 frames of swelling before the dash or a shot."),
        speed("swell_speed", "Swell speed", 0.5, "0 to 10 metres a second while swelling."),
        frames("surge_frames", "Surge length", 90.0, "1 to 300 frames of dashing."),
        speed("surge_speed", "Surge speed", 3.8, "0 to 10 metres a second while dashing."),
        metres("surge_jump", "Surge bounce height", 2.6, "0 to 6 metres."),
        frames("surge_recovery_frames", "Opening after the surge", 60.0, "1 to 240 frames."),
        speed("surge_recovery_speed", "Speed after the surge", 0.6, "0 to 10 metres a second."),
        frames("shot_recovery_frames", "Opening after a shot", 45.0, "1 to 240 frames."),
        speed("shot_recovery_speed", "Speed after a shot", 0.7, "0 to 10 metres a second."),
        speed("spit_speed", "Spit speed", 14.0, "1 to 40 metres a second."),
        speed("dart_speed", "Dart speed", 18.0, "1 to 40 metres a second."),
        ParamDef { key: "damage", title: "Shot damage", unit: Unit::None, ty: Type::S32, default: ParamDefault::S32(2), tried: Tried::No, choices: &[], note: "1 to 80. 4 is one heart." },
        metres("muzzle_y", "Muzzle height offset", 0.3, "0 to 1 metres above the middle of the bubble, so a shot clears the floor. A shot flies level with its own height above the player's feet."),
        frames("rebound_tell_frames", "Counter-shot swell length", 30.0, "22 to 120 frames of swelling before the counter-shot."),
        frames("rebound_recovery_frames", "Opening after the counter-shot", 36.0, "1 to 240 frames."),
        frames("ricochet_frames", "Ricochet length", 45.0, "0 to turn it off, or up to 300 frames of extra speed after a bounce."),
        speed("ricochet_speed", "Ricochet speed", 2.6, "0 to 10 metres a second."),
        metres("ricochet_jump", "Ricochet bounce height", 2.5, "0 to 6 metres."),
    ],
    heap_extra: 0x30000,
};

struct Flags {
    antic: u32,
    hold: u32,
    rebound: u32,
}

struct Brain {
    top: usize,
    mover: usize,
    dead: usize,
    death: usize,
    bounce: usize,
}

struct Pace {
    speed: f32,
    jump: f32,
}

struct Phase<'a> {
    frames: f32,
    play: &'a str,
    hold: bool,
    pace: Pace,
}

struct Shot<'a> {
    slot: &'a str,
    speed: f32,
    tell: f32,
    recovery: f32,
    rebound: bool,
}

struct Tune {
    base: Pace,
    swell: f32,
    swell_speed: f32,
    surge: f32,
    surge_pace: Pace,
    surge_rest: f32,
    surge_rest_speed: f32,
    shot_rest_speed: f32,
    lift: f32,
}

fn word(b: &[u8], o: usize) -> Res<u32> {
    b.get(o..o + 4).and_then(|x| x.try_into().ok()).map(u32::from_le_bytes).ok_or(E::Format("shabom_antics: short blackboard"))
}

fn half(b: &[u8], o: usize) -> Res<usize> {
    b.get(o..o + 2).and_then(|x| x.try_into().ok()).map(|x: [u8; 2]| u16::from_le_bytes(x) as usize).ok_or(E::Format("shabom_antics: short blackboard"))
}

fn add_half(b: &mut [u8], o: usize, by: usize) -> Res<()> {
    let v: usize = half(b, o)? + by;
    b[o..o + 2].copy_from_slice(&(v as u16).to_le_bytes());
    Ok(())
}

fn key_total(a: &Ainb) -> Res<usize> {
    (0..BB_TYPES).map(|t| half(&a.bb, t * 8)).sum()
}

fn own_f32(a: &mut Ainb, name: &str, v: f32) -> Res<()> {
    let values: usize = BB_HEAD + 8 * key_total(a)? + half(&a.bb, BB_F32 * 8 + 4)?;
    let first: usize = half(&a.bb, BB_F32 * 8 + 2)?;
    for j in 0..half(&a.bb, BB_F32 * 8)? {
        let row: usize = BB_HEAD + 8 * (first + j);
        let at: u32 = word(&a.bb, row)? & NAME_MASK;
        if a.s(at) == name {
            let slot: &mut [u8] = a.bb.get_mut(values + 4 * j..values + 4 * j + 4).ok_or(E::Format("shabom_antics: short blackboard"))?;
            slot.copy_from_slice(&v.to_le_bytes());
            a.bb[row..row + 4].copy_from_slice(&(at | BB_PLAIN).to_le_bytes());
            return Ok(());
        }
    }
    Err(E::Msg(format!("shabom_antics: the brain has no {name} key")))
}

fn add_flag(a: &mut Ainb, name: &str) -> Res<u32> {
    let count: usize = half(&a.bb, BB_BOOL * 8)?;
    let row: usize = BB_HEAD + 8 * (half(&a.bb, BB_BOOL * 8 + 2)? + count);
    let size: usize = BB_SIZES[BB_BOOL];
    let value: usize = BB_HEAD + 8 * key_total(a)? + half(&a.bb, BB_BOOL * 8 + 4)? + size * count;
    if count == 0 || value > a.bb.len() {
        return Err(E::Format("shabom_antics: the brain has no flags of its own"));
    }
    let mut entry: Vec<u8> = (a.pool.add(name) | BB_PLAIN).to_le_bytes().to_vec();
    entry.extend(a.pool.add("").to_le_bytes());
    a.bb.splice(value..value, vec![0u8; size]);
    a.bb.splice(row..row, entry);
    add_half(&mut a.bb, BB_BOOL * 8, 1)?;
    for t in BB_BOOL + 1..BB_TYPES {
        add_half(&mut a.bb, t * 8 + 2, 1)?;
        add_half(&mut a.bb, t * 8 + 4, size)?;
    }
    Ok(count as u32)
}

fn set_flag(a: &mut Ainb, seed: &str, name: &str, v: bool) -> Res<usize> {
    let key: Vec<u8> = a.pool.add(name).to_le_bytes().to_vec();
    a.add_node(
        &Spec::node("ExecuteBlackboardSetBool", seed)
            .prop(0, "BlackboardType", s32_le(0))
            .prop(1, "ExecuteOnce", hook::flag(false))
            .prop(1, "IsIgnoreNotExistsError", hook::flag(false))
            .prop(3, "BlackboardKey", key)
            .constant(BOOL_IN, "Bool", hook::flag(v)),
    )
}

fn set_f32(a: &mut Ainb, seed: &str, name: &str, v: f32) -> Res<usize> {
    let key: Vec<u8> = a.pool.add(name).to_le_bytes().to_vec();
    a.add_node(
        &Spec::node("ExecuteBlackboardSetF32", seed)
            .prop(0, "BlackboardType", s32_le(0))
            .prop(1, "ExecuteOnce", hook::flag(false))
            .prop(1, "IsIgnoreNotExistsError", hook::flag(false))
            .prop(3, "BlackboardKey", key)
            .constant(F32_IN, "F32", f32_le(v)),
    )
}

fn leaf(a: &mut Ainb, seed: &str, name: &str) -> Res<usize> {
    a.add_node(&Spec::node(name, seed))
}

fn all(a: &mut Ainb, seed: &str, kids: &[usize]) -> Res<usize> {
    let mut s: Spec = timed(seed, kids);
    for x in s.props.iter_mut().filter(|x| x.1 == "ResultPolicy") {
        x.2 = s32_le(0);
    }
    a.add_node(&s)
}

fn on_signal(a: &mut Ainb, seed: &str, from: (usize, i16), yes: usize, no: usize) -> Res<usize> {
    let mut s: Spec = hook::switch(seed, yes, yes, no);
    s.link_extra = 0;
    for x in &mut s.ins {
        x.src = Src::Const(hook::flag(false));
    }
    let sw: usize = a.add_node(&s)?;
    let out: String = a
        .out_word(from.0, BOOL_IN, from.1 as usize)
        .and_then(|w| a.pool.get(w & !LINKED))
        .ok_or(E::Format("shabom_antics: missing signal output"))?
        .to_string();
    a.feed(sw, BOOL_IN, "Input", from.0, &out)?;
    Ok(sw)
}

fn on_flag(a: &mut Ainb, seed: &str, flag: u32, yes: usize, no: usize) -> Res<usize> {
    let mut s: Spec = hook::switch(seed, yes, yes, no);
    s.link_extra = 0;
    for x in &mut s.ins {
        x.src = Src::Const(hook::flag(false));
    }
    let sw: usize = a.add_node(&s)?;
    let g: usize = a.find_in(sw, BOOL_IN, "Input").ok_or(E::Format("shabom_antics: a switch has no input"))?;
    a.set_in_flags(BOOL_IN, g, LINKED | flag)?;
    Ok(sw)
}

fn pace(a: &mut Ainb, seed: &str, p: &Pace) -> Res<Vec<usize>> {
    Ok(vec![set_f32(a, &format!("{seed} speed"), SPEED, p.speed)?, set_f32(a, &format!("{seed} jump"), JUMP, p.jump)?])
}

fn phase(a: &mut Ainb, seed: &str, p: &Phase, extra: &[usize]) -> Res<usize> {
    let cmd: u32 = a.pool.add(p.play);
    let empty: u32 = a.pool.add("");
    let mut kids: Vec<usize> = vec![
        a.add_node(&counter(&format!("{seed} timer"), p.frames))?,
        a.add_node(&build_play(&format!("{seed} anim"), cmd, empty, false))?,
        set_flag(a, &format!("{seed} hold"), HOLD, p.hold)?,
    ];
    kids.extend(pace(a, seed, &p.pace)?);
    kids.extend(extra);
    a.add_node(&timed(seed, &kids))
}

fn drop_held(a: &mut Ainb, seed: &str) -> Res<usize> {
    let held: usize = a.add_node(&Spec::query(HAS_PREPARED, &format!("{seed} held")).out(BOOL_IN, "HasPreparedActor").spare_ptr("ActorNameHash", U32_PTR))?;
    let mut sleeps: Vec<usize> = Vec::new();
    for slot in [SPIT_SLOT, DART_SLOT] {
        let name: Vec<u8> = a.pool.add(slot).to_le_bytes().to_vec();
        sleeps.push(a.add_node(
            &Spec::node(REQUEST_SLEEP, &format!("{seed} {slot}"))
                .prop(1, "ExecuteEveryFrame", hook::flag(false))
                .idle(0, "Index", s32_le(0))
                .constant(3, "ActorName", name)
                .idle_ptr("ActorNameHash", U32_PTR),
        )?);
    }
    let sleep: usize = all(a, &format!("{seed} sleep"), &sleeps)?;
    let none: usize = leaf(a, &format!("{seed} none"), IDLE)?;
    a.add_node(&hook::switch(seed, held, sleep, none))
}

fn attack(a: &mut Ainb, seed: &str, t: &Tune, steps: &[usize], shoots: bool, rebound: bool) -> Res<usize> {
    let flag: &str = if rebound { REBOUND } else { ANTIC };
    let enter: Vec<usize> = vec![set_flag(a, &format!("{seed} begin"), flag, true)?];
    let mut leave: Vec<usize> = vec![set_flag(a, &format!("{seed} end"), flag, false)?, set_flag(a, &format!("{seed} free"), HOLD, false)?];
    leave.extend(pace(a, &format!("{seed} restore"), &t.base)?);
    if shoots {
        leave.push(drop_held(a, &format!("{seed} drop"))?);
    }
    let on_enter: usize = all(a, &format!("{seed} enter"), &enter)?;
    let on_leave: usize = all(a, &format!("{seed} leave"), &leave)?;
    let update: usize = hook::sequence(a, &format!("{seed} steps"), steps)?;
    a.add_node(
        &Spec::composite(STATE, seed)
            .prop(0, "ChildStateSyncPolicy", s32_le(0))
            .kid(on_enter, "Enter")
            .kid(update, "Update")
            .kid(on_leave, "Leave"),
    )
}

fn surge(a: &mut Ainb, seed: &str, t: &Tune) -> Res<usize> {
    let phases: [(&str, Phase); 3] = [
        ("swell", Phase { frames: t.swell, play: APPEAR, hold: true, pace: Pace { speed: t.swell_speed, jump: t.base.jump } }),
        ("dash", Phase { frames: t.surge, play: MOVING, hold: false, pace: Pace { speed: t.surge_pace.speed, jump: t.surge_pace.jump } }),
        ("spent", Phase { frames: t.surge_rest, play: RESTING, hold: true, pace: Pace { speed: t.surge_rest_speed, jump: t.base.jump } }),
    ];
    let mut steps: Vec<usize> = Vec::new();
    for (name, p) in &phases {
        steps.push(phase(a, &format!("{seed} {name}"), p, &[])?);
    }
    attack(a, seed, t, &steps, false, false)
}

fn to_player(a: &mut Ainb, seed: &str) -> Res<usize> {
    let me: usize = a.add_node(&Spec::query("QueryActorGetPosition", &format!("{seed} position")).spare(VEC3, "Position"))?;
    let player: usize = a.add_node(&Spec::query("QueryShopGetPlayerPos", &format!("{seed} player")).spare(VEC3, "Position"))?;
    toward(a, &format!("{seed} direction"), false, (me, "Position"), (player, "Position"))
}

fn shoot(a: &mut Ainb, seed: &str, t: &Tune, s: &Shot) -> Res<usize> {
    let mut steps: Vec<usize> = Vec::new();
    if s.rebound {
        steps.push(a.add_node(&counter(&format!("{seed} repel"), REPEL_FRAMES))?);
    }
    let held: usize = prepare_at(a, &format!("{seed} prepare"), s.slot, BONE, [0.0, t.lift, 0.0], false)?;
    let swell: Phase = Phase { frames: s.tell, play: APPEAR, hold: true, pace: Pace { speed: t.swell_speed, jump: t.base.jump } };
    steps.push(phase(a, &format!("{seed} swell"), &swell, &[held])?);
    let dir: usize = to_player(a, &format!("{seed} aim"))?;
    let vel: usize = velocity_along(a, &format!("{seed} aim"), dir, s.speed)?;
    steps.push(release(a, &format!("{seed} shoot"), s.slot, vel)?);
    let rest: Phase = Phase { frames: s.recovery, play: RESTING, hold: true, pace: Pace { speed: t.shot_rest_speed, jump: t.base.jump } };
    steps.push(phase(a, &format!("{seed} spent"), &rest, &[])?);
    attack(a, seed, t, &steps, true, s.rebound)
}

fn roll(a: &mut Ainb, seed: &str, picks: &[(i32, usize)], none: usize) -> Res<usize> {
    let mut left: i32 = 100 - picks.iter().map(|p| p.0).sum::<i32>();
    let mut next: usize = none;
    for (i, &(weight, pick)) in picks.iter().enumerate().rev() {
        if weight <= 0 {
            continue;
        }
        if left <= 0 {
            next = pick;
        } else {
            let draw: usize = random_bool_node(a, &format!("{seed} draw {i}"), weight as f32, left as f32)?;
            next = switch_enter_only(a, &format!("{seed} pick {i}"), draw, pick, next)?;
        }
        left += weight;
    }
    Ok(next)
}

fn looped(a: &mut Ainb, seed: &str, steps: &[usize]) -> Res<usize> {
    let mut s: Spec = run_of(seed, steps, true);
    for x in s.props.iter_mut().filter(|x| x.1 == "IsUpdateNextInFrame") {
        x.2 = hook::flag(false);
    }
    a.add_node(&s)
}

fn when_bounced(a: &mut Ainb, seed: &str, mover: usize, shielded: bool) -> Res<usize> {
    let waiting: usize = leaf(a, &format!("{seed} waiting"), WAITING)?;
    let mut hit: usize = leaf(a, &format!("{seed} hit"), SUCCESS)?;
    if shielded {
        hit = on_signal(a, &format!("{seed} shielded"), (mover, SHIELDED), hit, waiting)?;
    }
    on_signal(a, seed, (mover, BOUNCED), hit, waiting)
}

struct Ranges {
    surge: (i32, usize),
    shots: [(i32, f32, usize); 2],
    far: f32,
}

fn choose(a: &mut Ainb, seed: &str, r: &Ranges) -> Res<usize> {
    let pass: usize = leaf(a, &format!("{seed} pass"), SUCCESS)?;
    let gap: usize = to_player(a, &format!("{seed} gap"))?;
    let zone = |a: &mut Ainb, from: f32| -> Res<usize> {
        let mut picks: Vec<(i32, usize)> = vec![r.surge];
        for &(weight, near, node) in &r.shots {
            if near <= from && from < r.far {
                picks.push((weight, node));
            } else if from < r.far && r.surge.0 > 0 {
                picks[0].0 += weight;
            }
        }
        roll(a, &format!("{seed} from {from}"), &picks, pass)
    };
    let (near, mid): (f32, f32) = (r.shots[0].1.min(r.shots[1].1), r.shots[0].1.max(r.shots[1].1));
    let mut next: usize = zone(a, r.far)?;
    for (from, to) in [(mid, r.far), (near, mid), (0.0, near)] {
        if from >= to {
            continue;
        }
        let inside: usize = zone(a, from)?;
        let gate: usize = a.add_node(
            &Spec::node(DISTANCE, &format!("{seed} within {to}"))
                .prop(1, "NoChangeWhenChildIsBusy", hook::flag(true))
                .prop(1, "SelectChildOnEnterOnly", hook::flag(true))
                .idle(F32_IN, "F32", f32_le(0.0))
                .constant(F32_IN, "F32Base", f32_le(to))
                .kid(inside, "if_true")
                .kid(next, "if_false"),
        )?;
        a.feed(gate, F32_IN, "F32", gap, "TargetDistance")?;
        next = gate;
    }
    Ok(next)
}

fn find_brain(a: &Ainb) -> Res<Brain> {
    let one = |name: &str| -> Res<usize> {
        match a.find_els(name).as_slice() {
            [i] => Ok(*i),
            v => Err(E::Msg(format!("shabom_antics: expected one {name}, found {}", v.len()))),
        }
    };
    let mover: usize = one(MOVE)?;
    let (top, _): (usize, usize) = a.parent_of(mover)?;
    let (death, _): (usize, usize) = a.parent_of(one(DIE)?)?;
    let shield: Vec<usize> = (0..a.els.len())
        .filter(|&i| a.el_type(i) == hook::SWITCH)
        .filter(|&i| a.find_in(i, BOOL_IN, "Input").and_then(|g| a.input(BOOL_IN, g)).is_some_and(|x| x.src == mover as i16 && x.plug == SHIELDED))
        .collect();
    let ([bounce], true) = (shield.as_slice(), a.el_type(top) == hook::PARALLEL && a.el_type(death) == hook::SWITCH) else {
        return Err(E::Format("shabom_antics: the brain is not laid out like the Shabom's"));
    };
    Ok(Brain { top, mover, dead: one(DEAD)?, death, bounce: *bounce })
}

fn child(a: &Ainb, i: usize, name: &str) -> Res<(usize, usize)> {
    let first: usize = a.params[i].pl[CHILDREN][1] as usize;
    a.params[i]
        .group(CHILDREN)
        .iter()
        .position(|p| a.pool.get(p.b) == Some(name))
        .map(|k| (first + k, a.params[i].plugs[first + k].a as usize))
        .ok_or(E::Format("shabom_antics: a switch has no such child"))
}

fn base_pace(es: &[Entry]) -> Res<Pace> {
    let e: &Entry = es.iter().find(|e| e.name.starts_with(PARAM_DIR)).ok_or(E::Format("shabom_antics: the enemy has no ShabomParam"))?;
    let y: By = By::parse(&e.data)?;
    let read = |key: &str| -> Res<f32> {
        match y.root.get(key) {
            Some(Nd::F32(v)) => Ok(*v),
            _ => Err(E::Msg(format!("shabom_antics: ShabomParam has no {key}"))),
        }
    };
    Ok(Pace { speed: read(SPEED)?, jump: read(JUMP)? })
}

pub(super) fn apply(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let refuse = |why: String| -> Fail { Refusal::new(Kind::BadValue, format!("{}: {why}", n.enemy)).at_change(at).at_card(CARD.id).into() };
    let num = |key: &str, lo: f32, hi: f32| -> Result<f32, Fail> {
        let v: f32 = param_f32(&CARD, values, key, at)?;
        if (lo..=hi).contains(&v) { Ok(v) } else { Err(refuse(format!("{key} must be {lo} to {hi}"))) }
    };
    let int = |key: &str, lo: i32, hi: i32| -> Result<i32, Fail> {
        let v: i32 = param_s32(&CARD, values, key, at)?;
        if (lo..=hi).contains(&v) { Ok(v) } else { Err(refuse(format!("{key} must be {lo} to {hi}"))) }
    };
    let delay: f32 = num("base_frames", 30.0, 1200.0)?;
    let jitter: f32 = num("random_frames", 0.0, 600.0)?;
    let [surge_w, spit_w, dart_w, rebound_w]: [i32; 4] =
        [int("surge_chance", 0, 100)?, int("spit_chance", 0, 100)?, int("dart_chance", 0, 100)?, int("rebound_chance", 0, 100)?];
    if surge_w + spit_w + dart_w > 100 {
        return Err(refuse("surge_chance, spit_chance and dart_chance add up to more than 100".to_string()));
    }
    let far: f32 = num("max_ranged_distance", 0.0, 60.0)?;
    let [spit_near, dart_near]: [f32; 2] = [num("min_spit_distance", 0.0, 60.0)?, num("min_dart_distance", 0.0, 60.0)?];
    if spit_near >= far || dart_near >= far {
        return Err(refuse("max_ranged_distance must be more than both nearest distances".to_string()));
    }
    let tune: Tune = Tune {
        base: base_pace(es)?,
        swell: num("swell_frames", MIN_TELL, 120.0)?,
        swell_speed: num("swell_speed", 0.0, 10.0)?,
        surge: num("surge_frames", 1.0, 300.0)?,
        surge_pace: Pace { speed: num("surge_speed", 0.0, 10.0)?, jump: num("surge_jump", 0.0, 6.0)? },
        surge_rest: num("surge_recovery_frames", 1.0, 240.0)?,
        surge_rest_speed: num("surge_recovery_speed", 0.0, 10.0)?,
        shot_rest_speed: num("shot_recovery_speed", 0.0, 10.0)?,
        lift: num("muzzle_y", 0.0, 1.0)?,
    };
    let shot_rest: f32 = num("shot_recovery_frames", 1.0, 240.0)?;
    let [spit_speed, dart_speed]: [f32; 2] = [num("spit_speed", 1.0, 40.0)?, num("dart_speed", 1.0, 40.0)?];
    let damage: i32 = int("damage", 1, 80)?;
    let counter_tell: f32 = num("rebound_tell_frames", MIN_TELL, 120.0)?;
    let counter_rest: f32 = num("rebound_recovery_frames", 1.0, 240.0)?;
    let kick: f32 = num("ricochet_frames", 0.0, 300.0)?;
    let kick_pace: Pace = Pace { speed: num("ricochet_speed", 0.0, 10.0)?, jump: num("ricochet_jump", 0.0, 6.0)? };

    let brain: String = own_brain(&CARD, es, n, st, at)?;
    for ((donor, projectile), slot, spare_enemies) in [(SPIT_DONOR, SPIT_SLOT, false), (DART_DONOR, DART_SLOT, true)] {
        let convert: Conversion = Conversion { damage, spare_enemies, ..Conversion::default() };
        let name: String = derived_projectile_name(projectile, &n.enemy, "");
        attach_shooter_pack(&CARD, es, rf, n, st, at, donor, projectile, &name, 1.0, 1.0, 1.0, 0, &convert, true, Some(slot))?;
    }

    let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&brain).ok_or(E::Format("shabom_antics: brain missing"))?;
    let b: Brain = find_brain(a)?;
    own_f32(a, SPEED, tune.base.speed)?;
    own_f32(a, JUMP, tune.base.jump)?;
    let flags: Flags = Flags { antic: add_flag(a, ANTIC)?, hold: add_flag(a, HOLD)?, rebound: add_flag(a, REBOUND)? };
    let seed: String = format!("{} antics", n.enemy);
    let idle: usize = leaf(a, &format!("{seed} idle"), IDLE)?;
    let mut live: Vec<usize> = Vec::new();

    if surge_w + spit_w + dart_w > 0 {
        let dash: usize = surge(a, &format!("{seed} surge"), &tune)?;
        let spit: usize = shoot(a, &format!("{seed} spit"), &tune, &Shot { slot: SPIT_SLOT, speed: spit_speed, tell: tune.swell, recovery: shot_rest, rebound: false })?;
        let dart: usize = shoot(a, &format!("{seed} dart"), &tune, &Shot { slot: DART_SLOT, speed: dart_speed, tell: tune.swell, recovery: shot_rest, rebound: false })?;
        let ranges: Ranges = Ranges { surge: (surge_w, dash), shots: [(spit_w, spit_near, spit), (dart_w, dart_near, dart)], far };
        let pick: usize = choose(a, &format!("{seed} choice"), &ranges)?;
        let timer_seed: String = format!("{seed} delay");
        let mut timer: Spec = counter(&timer_seed, delay);
        for x in timer.props.iter_mut().filter(|x| x.1 == "RandomTimeMax") {
            x.2 = f32_le(jitter);
        }
        let wait: usize = a.add_node(&timer)?;
        let cycle: usize = looped(a, &format!("{seed} cycle"), &[wait, pick])?;
        live.push(on_flag(a, &format!("{seed} unless countering"), flags.rebound, idle, cycle)?);
    }
    if rebound_w > 0 {
        let bounced: usize = when_bounced(a, &format!("{seed} blocked"), b.mover, true)?;
        let answer: usize =
            shoot(a, &format!("{seed} counter"), &tune, &Shot { slot: SPIT_SLOT, speed: spit_speed, tell: counter_tell, recovery: counter_rest, rebound: true })?;
        let calm: usize = a.add_node(&counter(&format!("{seed} calm"), REPEL_FRAMES))?;
        let drawn: usize = roll(a, &format!("{seed} answer"), &[(rebound_w, answer)], calm)?;
        live.push(looped(a, &format!("{seed} watch shield"), &[bounced, drawn])?);
    }
    if kick > 0.0 {
        let bounced: usize = when_bounced(a, &format!("{seed} bounced"), b.mover, false)?;
        let timer: usize = a.add_node(&counter(&format!("{seed} kick timer"), kick))?;
        let mut kids: Vec<usize> = vec![timer];
        kids.extend(pace(a, &format!("{seed} kick"), &kick_pace)?);
        let update: usize = a.add_node(&timed(&format!("{seed} kick"), &kids))?;
        let back: Vec<usize> = pace(a, &format!("{seed} kick over"), &tune.base)?;
        let leave: usize = all(a, &format!("{seed} kick over"), &back)?;
        let burst: usize = a.add_node(
            &Spec::composite(STATE, &format!("{seed} ricochet")).prop(0, "ChildStateSyncPolicy", s32_le(0)).kid(idle, "Enter").kid(update, "Update").kid(leave, "Leave"),
        )?;
        let watch: usize = looped(a, &format!("{seed} watch bounce"), &[bounced, burst])?;
        let not_antic: usize = on_flag(a, &format!("{seed} unless busy"), flags.antic, idle, watch)?;
        live.push(on_flag(a, &format!("{seed} unless rebounding"), flags.rebound, idle, not_antic)?);
    }
    if !live.is_empty() {
        let running: usize = all(a, &format!("{seed} running"), &live)?;
        let gate: usize = on_signal(a, &format!("{seed} while alive"), (b.dead, 0), idle, running)?;
        let end: usize = a.params[b.top].group(CHILDREN).len();
        let name: u32 = a.pool.add("");
        a.params[b.top].add_plug(CHILDREN, end, Plug { a: gate as u32, b: name, extra: Vec::new() })?;
    }

    let (squash_at, squash): (usize, usize) = child(a, b.bounce, "False")?;
    let calm: usize = a.params[squash].group(CHILDREN).first().map(|p| p.a as usize).ok_or(E::Format("shabom_antics: the bounce has no steps"))?;
    let quiet: usize = on_flag(a, &format!("{seed} keep the swell"), flags.hold, calm, squash)?;
    a.params[b.bounce].plugs[squash_at].a = quiet as u32;

    let (die_at, die): (usize, usize) = child(a, b.death, "True")?;
    let drop: usize = drop_held(a, &format!("{seed} popped"))?;
    let popped: usize = a.add_node(&timed(&format!("{seed} popping"), &[die, drop]))?;
    a.params[b.death].plugs[die_at].a = popped as u32;

    let faults: Vec<String> = audit(a);
    if !faults.is_empty() {
        return Err(E::Msg(format!("shabom_antics: {}", faults.join("; "))).into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::apply::{apply as apply_recipe, resolve_ref, Applied, ExtraPack};
    use crate::fight::recipe::{parse, Recipe};

    const KINDS: [&str; 2] = ["Enemy_Shabom", "Enemy_Shabom_AlwaysRespawn"];
    const BRAIN: &str = "AI/Enemy_Shabom.root.ainb";

    fn romfs() -> Option<Romfs> {
        let dir: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !dir.join("Pack").is_dir() {
            return None;
        }
        Romfs::open(&dir).ok()
    }

    fn pack(rf: &mut Romfs, enemy: &str) -> Vec<Entry> {
        sarc::parse(&rf.read_zs(&pk::pack_of(enemy)).unwrap()).unwrap()
    }

    fn shipped(enemy: &str, enhanced: bool) -> Recipe {
        let all: Vec<Recipe> = crate::custom_enemies::shipped_in_place().unwrap();
        all.iter().find(|r| r.enemy == enemy).unwrap().resolve_layers(None, enhanced, false, &[]).unwrap()
    }

    fn run(rf: &mut Romfs, enemy: &str, values: &str) -> Result<Applied, Fail> {
        let es: Vec<Entry> = pack(rf, enemy);
        let text: String = format!(r#"{{"format":2,"enemy":"{enemy}","base":"{enemy}","changes":[{{"op":"behavior","id":"antics","card":"shabom_antics","values":{{{values}}}}}]}}"#);
        apply_recipe(&es, &parse(&text).unwrap(), rf)
    }

    fn brain(ap: &Applied) -> Ainb {
        let path: &String = ap.own.iter().find(|p| p.ends_with(".root.ainb")).unwrap();
        Ainb::parse(&find_entry(&ap.entries, path).unwrap().data).unwrap()
    }

    fn slots(a: &Ainb, el: &str) -> Vec<String> {
        a.find_els(el).into_iter().map(|i| a.in_str(i, "ActorName").unwrap().to_string()).collect()
    }

    fn writes(a: &Ainb, key: &str) -> Vec<f32> {
        let mut v: Vec<f32> = a
            .find_els("ExecuteBlackboardSetF32")
            .into_iter()
            .filter(|&i| a.prop_str(i, "BlackboardKey") == Some(key))
            .map(|i| f32::from_le_bytes(a.input(F32_IN, a.find_in(i, F32_IN, "F32").unwrap()).unwrap().val.try_into().unwrap()))
            .collect();
        v.sort_by(f32::total_cmp);
        v.dedup();
        v
    }

    fn keys(a: &Ainb) -> Vec<(usize, String, u32)> {
        let mut out: Vec<(usize, String, u32)> = Vec::new();
        for t in 0..BB_TYPES {
            let first: usize = half(&a.bb, t * 8 + 2).unwrap();
            for j in 0..half(&a.bb, t * 8).unwrap() {
                let w: u32 = word(&a.bb, BB_HEAD + 8 * (first + j)).unwrap();
                out.push((t, a.s(w & NAME_MASK).to_string(), w & !NAME_MASK));
            }
        }
        out
    }

    fn under(a: &Ainb, top: usize, el: &str) -> usize {
        let mut seen: BS<usize> = BS::new();
        let mut todo: Vec<usize> = vec![top];
        while let Some(i) = todo.pop() {
            if seen.insert(i) {
                todo.extend(a.params[i].group(CHILDREN).iter().map(|p| p.a as usize));
            }
        }
        seen.into_iter().filter(|&i| a.el_type(i) == 0 && a.el_name(i) == el).count()
    }

    #[test]
    fn feat_shabom_antics_ships_both_kinds_with_clean_private_brains_a_reflectable_pellet_and_a_dart_that_spares_enemies() {
        let Some(mut rf) = romfs() else { return };
        let mut names: Vec<String> = Vec::new();
        for enemy in KINDS {
            let es: Vec<Entry> = pack(&mut rf, enemy);
            let ap: Applied = apply_recipe(&es, &shipped(enemy, true), &mut rf).unwrap();
            for e in ap.entries.iter().filter(|e| e.name.ends_with(".ainb")) {
                assert_eq!(audit(&Ainb::parse(&e.data).unwrap()), Vec::<String>::new(), "{enemy} {}", e.name);
            }
            let path: &String = ap.own.iter().find(|p| p.ends_with(".root.ainb")).unwrap();
            assert_ne!(path, BRAIN);
            names.push(path.clone());
            let a: Ainb = brain(&ap);
            assert_eq!(slots(&a, "OneShotShooterShoot"), [SPIT_SLOT, DART_SLOT, SPIT_SLOT]);
            assert_eq!(slots(&a, "ExecuteShooterPrepare"), [SPIT_SLOT, DART_SLOT, SPIT_SLOT]);
            assert_eq!(a.find_els(super::super::steer::LIVE_TARGET).len(), 0);
            assert_eq!(writes(&a, SPEED), [0.5, 0.6, 0.7, 1.5, 2.6, 3.8]);
            assert_eq!(writes(&a, JUMP), [2.0, 2.5, 2.6]);

            let shooter: String = refd_opt(&ap.entries, &pk::actor_file(enemy), "Components/ShooterRef").unwrap();
            let y: By = By::parse(&find_entry(&ap.entries, &shooter).unwrap().data).unwrap();
            let rows: Vec<(u32, String)> = y.root.get("ShootableActorSettings").and_then(Nd::as_arr).unwrap().iter().map(|r| {
                (super::super::combat::slot_hash(r).unwrap(), r.get("Actor").and_then(Nd::as_str).unwrap().to_string())
            }).collect();
            let want: Vec<(u32, String)> = [(SPIT_SLOT, SPIT_DONOR.1), (DART_SLOT, DART_DONOR.1)]
                .iter()
                .map(|(slot, p)| (murmur3_32(slot.as_bytes(), 0), pk::work(&pk::actor_file(&format!("{}_Ootrr", derived_projectile_name(p, enemy, ""))))))
                .collect();
            assert_eq!(rows, want);

            assert_eq!(ap.extra_packs.len(), 2);
            for p in &ap.extra_packs {
                let p: &ExtraPack = p;
                let table: String = refd_opt(&p.entries, &pk::actor_file(&p.actor), "Components/GameParameterTableRef").unwrap();
                let attack: String = refd_opt(&p.entries, &table, "Components/gamebalance_AttackParam").unwrap();
                let y: By = By::parse(&find_entry(&p.entries, &attack).unwrap().data).unwrap();
                assert!(matches!(y.root.get("BaseAttackPower"), Some(Nd::I32(2))), "{}", p.actor);
                let physics: String = refd_opt(&p.entries, &pk::actor_file(&p.actor), "Components/PhysicsRef").unwrap();
                let set: String = refd_opt(&p.entries, &physics, "ControllerSetPath").unwrap();
                let layers: Vec<String> = By::parse(&find_entry(&p.entries, &set).unwrap().data)
                    .unwrap()
                    .root
                    .get("RigidBodySensorNamePathAry")
                    .and_then(Nd::as_arr)
                    .unwrap()
                    .iter()
                    .map(|r| r.get("FilePath").and_then(Nd::as_str).and_then(resolve_ref).unwrap())
                    .map(|f| By::parse(&find_entry(&p.entries, &f).unwrap().data).unwrap().root.get("LayerSensor").and_then(Nd::as_str).unwrap().to_string())
                    .collect();
                let want: &[&str] = if p.actor.starts_with(DART_DONOR.1) { &["EnemyAttack"] } else { &["Object", "AttackAll"] };
                assert_eq!(layers, want, "{}", p.actor);
            }
        }
        assert_ne!(names[0], names[1]);
    }

    #[test]
    fn feat_shabom_antics_drops_a_prepared_shot_when_popped_and_when_an_attack_ends() {
        let Some(mut rf) = romfs() else { return };
        for enemy in KINDS {
            let a: Ainb = brain(&run(&mut rf, enemy, "").unwrap());
            let (_, popping): (usize, usize) = child(&a, a.parent_of(a.parent_of(a.find_els(DIE)[0]).unwrap().0).unwrap().0, "True").unwrap();
            assert_eq!((under(&a, popping, DIE), under(&a, popping, REQUEST_SLEEP)), (1, 2));
            let sleeps: Vec<String> = slots(&a, REQUEST_SLEEP);
            assert_eq!(sleeps.len(), 8);
            assert!(sleeps.chunks(2).all(|c| c == [SPIT_SLOT, DART_SLOT]));
        }
    }

    #[test]
    fn feat_shabom_antics_owns_the_speed_keys_it_writes_and_keeps_the_rest() {
        let Some(mut rf) = romfs() else { return };
        let es: Vec<Entry> = pack(&mut rf, KINDS[0]);
        let old: Vec<(usize, String, u32)> = keys(&Ainb::parse(&find_entry(&es, BRAIN).unwrap().data).unwrap());
        let a: Ainb = brain(&run(&mut rf, KINDS[0], "").unwrap());
        let new: Vec<(usize, String, u32)> = keys(&a);
        let mut want: Vec<(usize, String, u32)> = old.clone();
        for k in want.iter_mut().filter(|k| [SPEED, JUMP].contains(&k.1.as_str())) {
            assert_eq!(k.2, LINKED);
            k.2 = BB_PLAIN;
        }
        want.extend([ANTIC, HOLD, REBOUND].iter().map(|k| (BB_BOOL, k.to_string(), BB_PLAIN)));
        assert_eq!(new, want);
        let values: usize = BB_HEAD + 8 * new.len();
        let read = |j: usize| -> f32 { f32::from_bits(word(&a.bb, values + 4 * j).unwrap()) };
        assert_eq!((read(0), read(1)), (1.5, 2.0));
        let mover: usize = a.find_els(MOVE)[0];
        assert_eq!((a.in_key(mover, F32_IN, "FowardSpeed"), a.in_key(mover, F32_IN, "JumpHight")), (Some(0), Some(1)));
    }

    #[test]
    fn feat_shabom_antics_runs_one_move_alone_and_never_shoots_point_blank() {
        let Some(mut rf) = romfs() else { return };
        for (values, draws) in [
            (r#""surge_chance":100,"spit_chance":0,"dart_chance":0,"rebound_chance":0,"ricochet_frames":0"#, 0),
            (r#""surge_chance":0,"spit_chance":100,"dart_chance":0,"rebound_chance":0,"ricochet_frames":0"#, 0),
            (r#""surge_chance":0,"spit_chance":0,"dart_chance":100,"rebound_chance":0,"ricochet_frames":0"#, 0),
            (r#""surge_chance":0,"spit_chance":0,"dart_chance":0,"rebound_chance":100,"ricochet_frames":0"#, 0),
            (r#""surge_chance":0,"spit_chance":0,"dart_chance":0,"rebound_chance":0"#, 0),
            ("", 5),
        ] {
            let a: Ainb = brain(&run(&mut rf, KINDS[0], values).unwrap());
            assert_eq!(audit(&a), Vec::<String>::new());
            assert_eq!(a.find_els("QueryGenericGetRandomBool").len(), draws, "{values}");
        }
        let a: Ainb = brain(&run(&mut rf, KINDS[0], "").unwrap());
        let near: usize = a.find_els(DISTANCE).into_iter().find(|&i| a.find_in(i, F32_IN, "F32Base").and_then(|g| a.input(F32_IN, g)).is_some_and(|x| x.val == f32_le(4.0))).unwrap();
        let (_, close): (usize, usize) = child(&a, near, "if_true").unwrap();
        assert_eq!((under(&a, close, "OneShotShooterShoot"), under(&a, close, "ExecuteGenericCounter")), (0, 3));
    }

    #[test]
    fn feat_shabom_antics_refuses_bad_values_and_other_enemies() {
        let Some(mut rf) = romfs() else { return };
        for (values, why) in [
            (r#""surge_chance":41"#, "add up to more than 100"),
            (r#""swell_frames":21"#, "swell_frames must be"),
            (r#""max_ranged_distance":4.5"#, "more than both nearest"),
            (r#""damage":0"#, "damage must be"),
        ] {
            match run(&mut rf, KINDS[0], values) {
                Err(Fail::Refused(e)) => assert!(e.text.contains(why), "{values}: {}", e.text),
                Err(e) => panic!("{values}: {e}"),
                Ok(_) => panic!("{values} was accepted"),
            }
        }
        assert!(run(&mut rf, "Enemy_Keese", "").is_err());
    }

    #[test]
    fn feat_shabom_recipes_change_nothing_while_enhancements_are_off() {
        let Some(mut rf) = romfs() else { return };
        for enemy in KINDS {
            let off: Recipe = shipped(enemy, false);
            assert!(off.changes.is_empty());
            let es: Vec<Entry> = pack(&mut rf, enemy);
            let ap: Applied = apply_recipe(&es, &off, &mut rf).unwrap();
            assert!(ap.extra_packs.is_empty());
            assert_eq!(ap.entries.len(), es.len());
            assert!(ap.entries.iter().zip(&es).all(|(x, y)| x.name == y.name && x.data == y.data), "{enemy}");
        }
    }

    #[test]
    fn feat_shabom_antics_sources_list_every_donor_pack() {
        let sources: Vec<String> = crate::custom_enemies::donor_sources();
        assert!(DONORS.iter().all(|d| sources.contains(&pk::pack_of(d))));
    }
}
