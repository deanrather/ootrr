use std::collections::{BTreeMap as BM, BTreeSet as BS};

use crate::bfevfl::{Case, Cont, Flow, Kind, Val};
use crate::flow_ops::{NONE, TRUE};

pub(super) const MOST_TALKS: u32 = 6;
pub(super) const START: &str = "EventTriggerSkipAcceptStart";
pub(super) const END: &str = "EventTriggerSkipEnd";
pub(super) const SKIPPED: &str = "EventQueryIsEventSkipedMostRecent";
pub(super) const MOVE: &str = "EventTransition";
const MAIN: &str = "EntryPoint0";
const TALKS: [&str; 3] = ["EventTalk", "EventPoeSpiritTalk", "EventPlayerTalk"];
const ITEMS: [&str; 3] = ["PouchContent", "IncreaseRupee", "GoronLargePot"];
const LOADS: [&str; 7] = [
    MOVE,
    "EventReserveBancChange",
    "EventWaitCloseLoadingFade",
    "EventTerrainWaitForLoading",
    "EventTriggerBancRequestBeforehandLoad",
    "EventWaitForActorPresence",
    "EventTraverseAroundAndWaitCreateActor",
];
const INPUTS: [&str; 3] = ["EventWaitForKeyInput", "EventPlayerPlayOcarinaFree", "EventOpenPerformanceImportantMenu"];
const SIGNAL: &str = "EventTriggerSetEventBool";
const FIXED: [&str; 14] = [
    "EventActorSendWindmillRotateInfo",
    "EventBombFlowerFruitForDeathMtTrailBrokenRock",
    "EventMiddleBossMeg",
    "EventMiniGameDivingThrowActor",
    "EventPlayerBackMoveForAnchor",
    "EventPlayerHorseGetOff",
    "EventPlayerSeparatedFromAnchor",
    "EventPoe",
    "EventScrubForestStage",
    "EventTriggerDeathSignal",
    "EventTriggerRelocateTwistCorridor",
    "EventTriggerRequestDeath",
    "EventTriggerRequestRideMe",
    "EventWarpToHomeMatrix",
];
const SCENERY: [&str; 2] = ["Obj_", "Land_"];
pub(super) const POSE: &str = "EventPlayAS";
const WALK: &str = "EventAISchedule";
const WARP: &str = "EventWarpToTarget";
const PLAYS: [&str; 6] = ["EventMoveCameraAnimationInstructionsForFlowchart", "EventPlayAS", "EventPlayASWithClothWarp", "EventPlayerPlayASForFlowchart", "EventEventFadeIn", "EventEventFadeOut"];
const PLAY_FRAMES: u32 = 30;
pub(super) const LENT: [(&str, &str); 4] = [("Dm_DeathMtTrail_0005", "FallingRock"), ("Dm_DeathMtTrail_0005", "hidden"), ("Dm_Goron_0040", "AfterDrop"), ("Dm_Goron_0040", "RoulettePot")];
pub(super) const CLEAN: [(&str, &str); 6] = [
    ("Common_Camera_Pln", "CameraDoF_Default"),
    ("Common_Camera_Pln", "CameraDoF_Default_FrameSettings"),
    ("Common_Camera_Pln", "CameraDoF_Event_Common"),
    ("Common", "AirStartUp"),
    ("NpcCommon", "NpcCommon_PlayerEvtTalking_NpcWait"),
    ("AllSage", "MeetSheik_And_Gone"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fade {
    Keep,
    Lit,
    Dark,
    Mixed,
}

impl Fade {
    pub(super) fn then(self, o: Fade) -> Fade {
        if o == Fade::Keep { self } else { o }
    }

    pub(super) fn or(self, o: Fade) -> Fade {
        if self == o { self } else { Fade::Mixed }
    }

    pub(super) fn with(self, o: Fade) -> Fade {
        match (self, o) {
            (Fade::Keep, x) | (x, Fade::Keep) => x,
            (a, b) => a.or(b),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Last {
    Kept,
    Moved,
    Event(u16),
}

pub(super) type Who = (u16, bool);
type Rest = BM<Who, BS<Last>>;

fn join(a: &Rest, b: &Rest, f: impl Fn(Option<&BS<Last>>, Option<&BS<Last>>) -> BS<Last>) -> Rest {
    a.keys().chain(b.keys()).map(|k| (*k, f(a.get(k), b.get(k)))).collect()
}

fn kept() -> BS<Last> {
    BS::from([Last::Kept])
}

#[derive(Clone, Debug)]
pub(super) struct Facts {
    pub talks: u32,
    pub hard: Option<&'static str>,
    pub frames: u32,
    pub fade: Fade,
    pub rest: Rest,
}

impl Facts {
    pub(super) const NOTHING: Facts = Facts { talks: 0, hard: None, frames: 0, fade: Fade::Keep, rest: BM::new() };

    pub(super) fn hard(why: &'static str) -> Facts {
        Facts { hard: Some(why), ..Facts::NOTHING }
    }

    pub(super) fn then(self, o: Facts) -> Facts {
        let rest: Rest = join(&self.rest, &o.rest, |a, b| {
            let was: BS<Last> = a.cloned().unwrap_or_else(kept);
            match b {
                Some(b) if b.contains(&Last::Kept) => b.iter().filter(|x| **x != Last::Kept).copied().chain(was).collect(),
                Some(b) => b.clone(),
                None => was,
            }
        });
        Facts { talks: self.talks + o.talks, hard: self.hard.or(o.hard), frames: self.frames.saturating_add(o.frames), fade: self.fade.then(o.fade), rest }
    }

    pub(super) fn or(self, o: Facts) -> Facts {
        let rest: Rest = join(&self.rest, &o.rest, |a, b| a.cloned().unwrap_or_else(kept).into_iter().chain(b.cloned().unwrap_or_else(kept)).collect());
        Facts { talks: self.talks.max(o.talks), hard: self.hard.or(o.hard), frames: self.frames.min(o.frames), fade: self.fade.or(o.fade), rest }
    }

    pub(super) fn with(self, o: Facts) -> Facts {
        let rest: Rest = join(&self.rest, &o.rest, |a, b| a.into_iter().chain(b).flatten().copied().collect());
        Facts { talks: self.talks + o.talks, hard: self.hard.or(o.hard), frames: self.frames.max(o.frames), fade: self.fade.with(o.fade), rest }
    }

    pub(super) fn settled(&self) -> Option<Vec<u16>> {
        let mut out: Vec<u16> = Vec::new();
        for s in self.rest.values() {
            match s.iter().collect::<Vec<_>>().as_slice() {
                [Last::Event(i)] => out.push(*i),
                all if all.iter().any(|x| matches!(x, Last::Event(_))) => return None,
                _ => {}
            }
        }
        Some(out)
    }
}

pub(super) fn action<'a>(f: &'a Flow, k: &Kind) -> &'a str {
    match k {
        Kind::Action { actor, act, .. } => f.actors.get(usize::from(*actor)).and_then(|a| a.actions.get(usize::from(*act))).map_or("", String::as_str),
        _ => "",
    }
}

pub(super) fn query<'a>(f: &'a Flow, k: &Kind) -> &'a str {
    match k {
        Kind::Switch { actor, query, .. } => f.actors.get(usize::from(*actor)).and_then(|a| a.queries.get(usize::from(*query))).map_or("", String::as_str),
        _ => "",
    }
}

fn whole(c: Option<&Cont>, k: &str) -> u32 {
    match c.and_then(|c| c.get(k)) {
        Some(Val::Int(n)) => u32::try_from(*n).unwrap_or(0),
        Some(Val::Float(x)) => x.max(0.0) as u32,
        _ => 0,
    }
}

fn chooses(c: Option<&Cont>) -> bool {
    match c.and_then(|c| c.get("ChoiceNumber")) {
        None | Some(Val::Int(0)) => false,
        Some(_) => true,
    }
}

fn frames(a: &str, c: Option<&Cont>) -> u32 {
    if c.and_then(|c| c.get("IsWaitEnd")) != Some(&Val::Bool(TRUE)) {
        return 0;
    }
    match a {
        "EventWait" | "EventPlayerWait" => whole(c, "Frames"),
        "EventMoveToTargetPosCamera" => whole(c, "MoveTime"),
        _ if PLAYS.contains(&a) => PLAY_FRAMES,
        _ => 0,
    }
}

fn who<'a>(f: &'a Flow, actor: u16) -> &'a str {
    f.actors.get(usize::from(actor)).map_or("", |a| a.name.as_str())
}

#[cfg(test)]
pub(super) fn told(f: &Flow, i: u16) -> String {
    match &f.events[usize::from(i)].kind {
        Kind::Action { actor, params, .. } => format!("{} {:?}", who(f, *actor), params.as_ref().and_then(|c| c.get("ASName"))),
        _ => String::new(),
    }
}

pub(super) fn leaves(f: &Flow, i: u16) -> Option<(Who, Last)> {
    let k: &Kind = &f.events.get(usize::from(i))?.kind;
    let Kind::Action { actor, act, params, .. } = k else {
        return None;
    };
    let a: &str = action(f, k);
    if a.starts_with(WARP) {
        return Some(((*actor, false), Last::Moved));
    }
    let bound = || f.events.iter().any(|e| matches!(&e.kind, Kind::Action { actor: x, .. } if x == actor) && action(f, &e.kind).contains("ModelBind"));
    let pose: bool = a.starts_with(POSE) && SCENERY.iter().any(|s| who(f, *actor).starts_with(s)) && !bound();
    if !pose && !a.starts_with(WALK) {
        return None;
    }
    let first: usize = f.events.iter().position(|e| matches!(&e.kind, Kind::Action { actor: x, act: y, params: p, .. } if (x, y, p) == (actor, act, params)))?;
    Some(((*actor, pose), Last::Event(u16::try_from(first).ok()?)))
}

fn of_action(who: &str, a: &str, c: Option<&Cont>) -> Facts {
    if TALKS.iter().any(|t| a.starts_with(t)) {
        return Facts { talks: 1, hard: chooses(c).then_some("a choice"), frames: PLAY_FRAMES, ..Facts::NOTHING };
    }
    let hard: Option<&'static str> = if ITEMS.iter().any(|t| a.contains(t)) {
        Some("an item")
    } else if LOADS.contains(&a) {
        Some("loading")
    } else if INPUTS.contains(&a) {
        Some("a wait for a button")
    } else if a.starts_with(SIGNAL) {
        Some("a signal to the scenery")
    } else if !who.starts_with("Dm_") && FIXED.iter().any(|t| a.starts_with(t)) {
        Some("a step that must play")
    } else if a == START || a == END {
        Some("another skip")
    } else {
        None
    };
    let fade: Fade = if a.contains("FadeOut") {
        Fade::Dark
    } else if a.contains("FadeIn") {
        Fade::Lit
    } else {
        Fade::Keep
    };
    Facts { hard, frames: frames(a, c), fade, ..Facts::NOTHING }
}

pub(super) fn own(f: &Flow, flow: &str) -> bool {
    flow.is_empty() || flow == f.name
}

pub(super) fn of(f: &Flow, i: u16) -> Facts {
    let k: &Kind = &f.events[usize::from(i)].kind;
    match k {
        Kind::Action { actor, params, .. } => Facts { rest: leaves(f, i).map(|(w, l)| (w, BS::from([l]))).into_iter().collect(), ..of_action(who(f, *actor), action(f, k), params.as_ref()) },
        Kind::Switch { .. } if query(f, k).contains("TalkChoice") => Facts::hard("a choice"),
        Kind::Switch { .. } if query(f, k) == SKIPPED => Facts::hard("another skip"),
        Kind::Sub { flow, entry, .. } if !own(f, flow) && !CLEAN.contains(&(flow.as_str(), entry.as_str())) => Facts::hard("a call to another flow"),
        Kind::SubSwitch { .. } | Kind::Label { .. } => Facts::hard("an unknown event"),
        _ => Facts::NOTHING,
    }
}

pub(crate) fn routes(cases: &[Case]) -> Vec<u16> {
    let mut vals: Vec<u32> = cases.iter().map(|c| c.val).collect();
    vals.sort_unstable();
    let full: bool = vals.len() > 1 && vals.iter().enumerate().all(|(i, v)| usize::try_from(*v) == Ok(i));
    cases.iter().map(|c| c.ev).chain((!full).then_some(NONE)).collect()
}

pub(super) fn onward(k: &Kind) -> Vec<u16> {
    match k {
        Kind::Action { next, .. } | Kind::Sub { next, .. } | Kind::Join { next } => vec![*next],
        Kind::Switch { cases, .. } | Kind::SubSwitch { cases, .. } => routes(cases),
        Kind::Fork { join, .. } => vec![*join],
        Kind::Label { .. } => Vec::new(),
    }
}

pub(crate) fn every(k: &Kind) -> Vec<u16> {
    match k {
        Kind::Fork { join, forks } => forks.iter().chain([join]).copied().collect(),
        _ => onward(k),
    }
}

pub(crate) fn reach(f: &Flow, from: &[u16], stop: u16, next: fn(&Kind) -> Vec<u16>) -> BS<u16> {
    let mut seen: BS<u16> = BS::new();
    let mut todo: Vec<u16> = from.to_vec();
    while let Some(i) = todo.pop() {
        if i == NONE || i == stop || seen.contains(&i) {
            continue;
        }
        if let Some(e) = f.events.get(usize::from(i)) {
            seen.insert(i);
            todo.extend(next(&e.kind));
        }
    }
    seen
}

pub(super) fn loops(f: &Flow) -> BS<u16> {
    let all: Vec<u16> = f.entries.iter().map(|e| e.main).collect();
    reach(f, &all, NONE, every).into_iter().filter(|i| reach(f, &every(&f.events[usize::from(*i)].kind), NONE, every).contains(i)).collect()
}

pub(super) fn calls(f: &Flow, name: &str) -> usize {
    f.events.iter().filter(|e| matches!(&e.kind, Kind::Sub { flow, entry, .. } | Kind::SubSwitch { flow, entry, .. } if own(f, flow) && entry == name)).count()
}

pub(super) fn roots(f: &Flow) -> Vec<usize> {
    (0..f.entries.len()).filter(|i| f.entries[*i].name == MAIN || calls(f, &f.entries[*i].name) == 0).collect()
}
