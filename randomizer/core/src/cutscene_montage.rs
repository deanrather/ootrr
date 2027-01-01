use std::collections::BTreeSet as BS;
use std::path::Path as P;

use crate::bfevfl::flow::NONE;
use crate::bfevfl::{idx, Actor, Bf, Cont, Flow, Kind, Val};
use crate::error::{Error as E, Res};
use crate::romfs::Romfs as Rf;
use crate::staging::Out as Ot;

pub const MARK: &str = "OOTRRMontage";
pub const ROOT: &str = "EntryPoint0";

const UI: &str = "UISystemActor";
const FADE_OUT: &str = "EventEventFadeOut";
const FADE_IN: &str = "EventEventFadeIn";
const DATA: &str = "GameDataActor";
const SET_BOOL: &str = "EventTriggerSetGameDataBool";
const AIM: &str = "ActorName";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fade {
    pub out: i32,
    pub into: i32,
    pub color: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Set {
    Int(i32),
    Bool(bool),
}

#[derive(Clone, Copy, Debug)]
pub struct Tweak<'a> {
    pub event: &'a str,
    pub param: &'a str,
    pub old: Set,
    pub new: Set,
}

#[derive(Clone, Copy, Debug)]
pub struct Link<'a> {
    pub event: &'a str,
    pub old: &'a str,
    pub new: Option<&'a str>,
}

#[derive(Clone, Copy, Debug)]
pub struct Replay<'a> {
    pub before: &'a str,
    pub bools: &'a [(&'a str, bool)],
    pub events: &'a [&'a str],
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MontageSpec<'a> {
    pub keep_cuts: &'a [&'a str],
    pub fade_between: Option<Fade>,
    pub replays: &'a [Replay<'a>],
    pub tweaks: &'a [Tweak<'a>],
    pub links: &'a [Link<'a>],
    pub strip_actors: &'a [&'a str],
    pub strip_actions: &'a [(&'a str, &'a str)],
}

pub fn paths(scene: &str) -> [String; 2] {
    [format!("Event/EventFlow/{scene}.bfevfl.zs"), format!("Event/EventFlow/{scene}.110.bfevfl.zs")]
}

pub fn files(rf: &Rf, scene: &str) -> Res<Vec<String>> {
    let [base, late]: [String; 2] = paths(scene);
    let mut out: Vec<String> = vec![base];
    if rf.has(&late)? {
        out.push(late);
    }
    Ok(out)
}

fn at(f: &Flow, n: &str) -> Res<usize> {
    let hits: Vec<usize> = (0..f.events.len()).filter(|&i| f.events[i].name == n).collect();
    match hits.as_slice() {
        [i] => Ok(*i),
        _ => Err(E::Format("cutscene montage: a named event is missing or repeated")),
    }
}

fn yes(f: &Flow) -> u32 {
    f.events
        .iter()
        .filter_map(|e| e.kind.params())
        .flat_map(|c| c.items.iter())
        .find_map(|(_, v)| match v {
            Val::Bool(r) if *r != 0 => Some(*r),
            _ => None,
        })
        .unwrap_or(1)
}

fn holds(v: &Val, s: Set) -> bool {
    match (v, s) {
        (Val::Int(a), Set::Int(b)) => *a == b,
        (Val::Bool(a), Set::Bool(b)) => (*a != 0) == b,
        _ => false,
    }
}

fn tweak(f: &mut Flow, ts: &[Tweak]) -> Res<()> {
    let on: u32 = yes(f);
    for t in ts {
        let i: usize = at(f, t.event)?;
        let Kind::Action { params: Some(c), .. } = &mut f.events[i].kind else {
            return Err(E::Format("cutscene montage: a tweaked event is not an action with values"));
        };
        let v: &mut Val = c.items.iter_mut().find(|(k, _)| k == t.param).map(|(_, v)| v).ok_or(E::Format("cutscene montage: a tweaked event lacks the named value"))?;
        if !holds(v, t.old) {
            return Err(E::Format("cutscene montage: a tweaked value is not the game's own, the flow is already edited"));
        }
        *v = match t.new {
            Set::Int(x) => Val::Int(x),
            Set::Bool(x) => Val::Bool(if x { on } else { 0 }),
        };
    }
    Ok(())
}

fn next_mut(k: &mut Kind) -> Option<&mut u16> {
    match k {
        Kind::Action { next, .. } | Kind::Join { next } | Kind::Sub { next, .. } => Some(next),
        _ => None,
    }
}

fn link(f: &mut Flow, ls: &[Link]) -> Res<()> {
    for l in ls {
        let i: usize = at(f, l.event)?;
        let old: u16 = idx(at(f, l.old)?)?;
        let new: u16 = match l.new {
            Some(n) => idx(at(f, n)?)?,
            None => NONE,
        };
        let next: &mut u16 = next_mut(&mut f.events[i].kind).ok_or(E::Format("cutscene montage: a relinked event has no single next event"))?;
        if *next != old {
            return Err(E::Format("cutscene montage: a relinked event does not lead where the game's does, the flow is already edited"));
        }
        *next = new;
    }
    Ok(())
}

fn member(f: &mut Flow, actor: &str, action: &str, add: bool) -> Res<(u16, u16)> {
    let i: usize = f.actors.iter().position(|a| a.name == actor && a.sub.is_empty()).ok_or(E::Format("cutscene montage: the flow lacks an actor the montage needs"))?;
    let a: &mut Actor = &mut f.actors[i];
    let j: usize = match a.actions.iter().position(|s| s == action) {
        Some(j) => j,
        None if add => {
            a.actions.push(action.to_string());
            a.actions.len() - 1
        }
        None => return Err(E::Format("cutscene montage: an actor lacks an action the montage needs")),
    };
    Ok((idx(i)?, idx(j)?))
}

fn fade(f: &mut Flow, action: &str, length: i32, color: i32) -> Res<u16> {
    let on: u32 = yes(f);
    let (actor, act): (u16, u16) = member(f, UI, action, true)?;
    let items: Vec<(String, Val)> = vec![
        ("IsWaitEnd".to_string(), Val::Bool(on)),
        ("IsNoPlayAnime".to_string(), Val::Bool(0)),
        ("Color".to_string(), Val::Int(color)),
        ("Length".to_string(), Val::Int(length)),
    ];
    f.push_as(MARK, Kind::Action { next: NONE, actor, act, params: Some(Cont { items }) })
}

fn write_bool(f: &mut Flow, name: &str, v: bool) -> Res<u16> {
    let on: u32 = yes(f);
    let (actor, act): (u16, u16) = member(f, DATA, SET_BOOL, false)?;
    let items: Vec<(String, Val)> = vec![
        ("GameDataName".to_string(), Val::Str(name.to_string())),
        ("Value".to_string(), Val::Bool(if v { on } else { 0 })),
        ("Index".to_string(), Val::Int(-1)),
    ];
    f.push_as(MARK, Kind::Action { next: NONE, actor, act, params: Some(Cont { items }) })
}

fn copy(f: &mut Flow, name: &str) -> Res<u16> {
    let i: usize = at(f, name)?;
    let Kind::Action { actor, act, params, .. } = f.events[i].kind.clone() else {
        return Err(E::Format("cutscene montage: a replayed event is not an action"));
    };
    f.push_as(MARK, Kind::Action { next: NONE, actor, act, params })
}

fn first_fork(f: &Flow, main: u16) -> Res<usize> {
    let mut i: u16 = main;
    for _ in 0..f.events.len() {
        match f.events.get(usize::from(i)).map(|e| &e.kind) {
            Some(Kind::Fork { .. }) => return Ok(usize::from(i)),
            Some(Kind::Action { next, .. }) => i = *next,
            _ => break,
        }
    }
    Err(E::Format("cutscene montage: a cut that follows a fade does not open with a fork"))
}

fn chain(f: &mut Flow, s: &MontageSpec) -> Res<()> {
    let root: usize = f.entries.iter().position(|e| e.name == ROOT).ok_or(E::Format("cutscene montage: the flow has no EntryPoint0"))?;
    let mut cuts: Vec<(String, u16)> = Vec::new();
    let mut i: u16 = f.entries[root].main;
    while let Some(Kind::Sub { next, flow, entry, .. }) = f.events.get(usize::from(i)).map(|e| &e.kind) {
        if !flow.is_empty() || cuts.len() > f.events.len() {
            break;
        }
        cuts.push((entry.clone(), i));
        i = *next;
    }
    let tail: u16 = i;
    let subs: Vec<u16> = cuts.iter().map(|c| c.1).collect();
    if cuts.is_empty() || f.entries[root].subs != subs {
        return Err(E::Format("cutscene montage: EntryPoint0 is not a plain chain of its cuts, the flow is already edited"));
    }
    let mut spots: Vec<usize> = Vec::new();
    for k in s.keep_cuts {
        let hits: Vec<usize> = (0..cuts.len()).filter(|&j| cuts[j].0 == *k).collect();
        let [j] = hits.as_slice() else {
            return Err(E::Format("cutscene montage: a kept cut is not in EntryPoint0 exactly once"));
        };
        spots.push(*j);
    }
    if !spots.windows(2).all(|w| w[0] < w[1]) {
        return Err(E::Format("cutscene montage: the kept cuts are not in the scene's own order"));
    }
    if s.replays.iter().any(|r| s.keep_cuts.iter().skip(1).filter(|k| **k == r.before).count() != 1) {
        return Err(E::Format("cutscene montage: a replay names a cut that is not kept after the first"));
    }
    let mut seq: Vec<u16> = Vec::new();
    for (n, j) in spots.iter().enumerate() {
        let jump: bool = n > 0 && spots[n - 1] + 1 != *j;
        let fades: Option<Fade> = s.fade_between.filter(|_| jump);
        if let Some(d) = fades {
            seq.push(fade(f, FADE_OUT, d.out, d.color)?);
        }
        for r in s.replays.iter().filter(|r| r.before == cuts[*j].0) {
            for (name, v) in r.bools {
                seq.push(write_bool(f, name, *v)?);
            }
            for e in r.events {
                seq.push(copy(f, e)?);
            }
        }
        if let Some(d) = fades {
            let main: u16 = f.entries.iter().find(|e| e.name == cuts[*j].0).map(|e| e.main).ok_or(E::Format("cutscene montage: a kept cut has no entry"))?;
            let fork: usize = first_fork(f, main)?;
            let lit: u16 = fade(f, FADE_IN, d.into, d.color)?;
            if let Kind::Fork { forks, .. } = &mut f.events[fork].kind {
                forks.push(lit);
            }
        }
        seq.push(cuts[*j].1);
    }
    for w in seq.windows(2) {
        if let Some(next) = next_mut(&mut f.events[usize::from(w[0])].kind) {
            *next = w[1];
        }
    }
    let (Some(first), Some(last)): (Option<&u16>, Option<&u16>) = (seq.first(), seq.last()) else {
        return Err(E::Format("cutscene montage: no cut is kept"));
    };
    if let Some(next) = next_mut(&mut f.events[usize::from(*last)].kind) {
        *next = tail;
    }
    f.entries[root].main = *first;
    f.entries[root].subs = spots.iter().map(|j| cuts[*j].1).collect();
    Ok(())
}

fn gone_events(f: &Flow, s: &MontageSpec) -> Res<Vec<bool>> {
    if s.strip_actors.iter().any(|n| !f.actors.iter().any(|a| a.name == *n)) {
        return Err(E::Format("cutscene montage: a stripped actor is not in the flow, the flow is already edited"));
    }
    let mut hits: Vec<usize> = vec![0; s.strip_actions.len()];
    let mut gone: Vec<bool> = vec![false; f.events.len()];
    for (i, e) in f.events.iter().enumerate() {
        match &e.kind {
            Kind::Action { actor, act, params, .. } => {
                let a: &Actor = f.actors.get(usize::from(*actor)).ok_or(E::Format("cutscene montage: an action names no actor"))?;
                let name: &str = a.actions.get(usize::from(*act)).map(String::as_str).ok_or(E::Format("cutscene montage: an action names no action"))?;
                let call: Option<usize> = s.strip_actions.iter().position(|(x, y)| a.name == *x && name == *y);
                if let Some(k) = call {
                    hits[k] += 1;
                }
                let aims: bool = params.as_ref().and_then(|c| c.get(AIM)).is_some_and(|v| matches!(v, Val::Str(t) if s.strip_actors.contains(&t.as_str())));
                gone[i] = s.strip_actors.contains(&a.name.as_str()) || call.is_some() || aims;
            }
            Kind::Switch { actor, .. } => {
                let a: &Actor = f.actors.get(usize::from(*actor)).ok_or(E::Format("cutscene montage: a switch names no actor"))?;
                if s.strip_actors.contains(&a.name.as_str()) {
                    return Err(E::Format("cutscene montage: a switch asks a stripped actor"));
                }
            }
            _ => {}
        }
    }
    if hits.contains(&0) {
        return Err(E::Format("cutscene montage: a stripped action is not in the flow, the flow is already edited"));
    }
    Ok(gone)
}

fn past(f: &Flow, gone: &[bool], from: u16) -> u16 {
    let mut i: u16 = from;
    for _ in 0..f.events.len() {
        if i == NONE || !gone.get(usize::from(i)).copied().unwrap_or(false) {
            return i;
        }
        i = match &f.events[usize::from(i)].kind {
            Kind::Action { next, .. } => *next,
            _ => NONE,
        };
    }
    NONE
}

fn strip(f: &mut Flow, s: &MontageSpec) -> Res<()> {
    if s.strip_actors.is_empty() && s.strip_actions.is_empty() {
        return Ok(());
    }
    let gone: Vec<bool> = gone_events(f, s)?;
    let mut to: Vec<u16> = Vec::new();
    let mut n: usize = 0;
    for g in &gone {
        to.push(if *g { NONE } else { idx(n)? });
        n += usize::from(!*g);
    }
    let old: Flow = f.clone();
    let hop = |i: u16| -> u16 {
        let j: u16 = past(&old, &gone, i);
        if j == NONE {
            NONE
        } else {
            to.get(usize::from(j)).copied().unwrap_or(NONE)
        }
    };
    for e in &mut f.events {
        match &mut e.kind {
            Kind::Action { next, .. } | Kind::Join { next } | Kind::Sub { next, .. } => *next = hop(*next),
            Kind::Switch { cases, .. } | Kind::SubSwitch { cases, .. } => cases.iter_mut().for_each(|c| c.ev = hop(c.ev)),
            Kind::Fork { join, forks } => {
                *join = hop(*join);
                *forks = forks.iter().map(|x| hop(*x)).filter(|x| *x != NONE).collect();
                if forks.is_empty() {
                    return Err(E::Format("cutscene montage: stripping leaves a fork with no branch"));
                }
            }
            Kind::Label { .. } => {}
        }
    }
    for e in &mut f.entries {
        e.main = hop(e.main);
        if e.main == NONE {
            return Err(E::Format("cutscene montage: stripping leaves an entry with no event"));
        }
        e.subs = e.subs.iter().map(|x| hop(*x)).filter(|x| *x != NONE).collect();
    }
    let mut keep = gone.iter().map(|g| !*g);
    f.events.retain(|_| keep.next().unwrap_or(true));
    let mut rows: Vec<u16> = Vec::new();
    let mut m: usize = 0;
    for a in &f.actors {
        let out: bool = s.strip_actors.contains(&a.name.as_str());
        rows.push(if out { NONE } else { idx(m)? });
        m += usize::from(!out);
    }
    for e in &mut f.events {
        if let Kind::Action { actor, .. } | Kind::Switch { actor, .. } = &mut e.kind {
            *actor = rows.get(usize::from(*actor)).copied().filter(|r| *r != NONE).ok_or(E::Format("cutscene montage: an event still names a stripped actor"))?;
        }
    }
    f.actors.retain(|a| !s.strip_actors.contains(&a.name.as_str()));
    Ok(())
}

pub fn own(f: &Flow, main: u16) -> BS<u16> {
    f.reach([main])
}

fn check(f: &Flow) -> Res<()> {
    let n: usize = f.events.len();
    let ok = |i: u16| -> bool { i == NONE || usize::from(i) < n };
    for e in &f.events {
        if !e.kind.nexts().into_iter().all(ok) {
            return Err(E::Format("cutscene montage: an event leads past the end of the flow"));
        }
        match &e.kind {
            Kind::Fork { join, forks } => {
                let joins: bool = matches!(f.events.get(usize::from(*join)).map(|x| &x.kind), Some(Kind::Join { .. }));
                if forks.is_empty() || forks.contains(&NONE) || !joins {
                    return Err(E::Format("cutscene montage: a fork lost its branches or its join"));
                }
            }
            Kind::Action { actor, act, .. } => {
                if f.actors.get(usize::from(*actor)).and_then(|a| a.actions.get(usize::from(*act))).is_none() {
                    return Err(E::Format("cutscene montage: an action lost its actor"));
                }
            }
            Kind::Switch { actor, query, .. } => {
                if f.actors.get(usize::from(*actor)).and_then(|a| a.queries.get(usize::from(*query))).is_none() {
                    return Err(E::Format("cutscene montage: a switch lost its actor"));
                }
            }
            Kind::Sub { flow, entry, .. } | Kind::SubSwitch { flow, entry, .. } => {
                if flow.is_empty() && !f.entries.iter().any(|x| x.name == *entry) {
                    return Err(E::Format("cutscene montage: a cut calls an entry the flow lacks"));
                }
            }
            _ => {}
        }
    }
    for e in &f.entries {
        if e.main == NONE || !ok(e.main) {
            return Err(E::Format("cutscene montage: an entry has no event"));
        }
        let calls: Vec<u16> = own(f, e.main).into_iter().filter(|i| matches!(f.events[usize::from(*i)].kind, Kind::Sub { .. } | Kind::SubSwitch { .. })).collect();
        if calls.iter().any(|i| !e.subs.contains(i)) || e.subs.iter().any(|i| !calls.contains(i)) {
            return Err(E::Format("cutscene montage: an entry's list of calls does not match the calls it makes"));
        }
    }
    Ok(())
}

pub fn apply(f: &mut Flow, s: &MontageSpec) -> Res<()> {
    if f.events.iter().any(|e| e.name.starts_with(MARK)) {
        return Err(E::Format("cutscene montage: the flow is already a montage"));
    }
    check(f)?;
    let mut g: Flow = f.clone();
    tweak(&mut g, s.tweaks)?;
    link(&mut g, s.links)?;
    if s.keep_cuts.is_empty() {
        if s.fade_between.is_some() || !s.replays.is_empty() {
            return Err(E::Format("cutscene montage: fades and replays need kept cuts"));
        }
    } else {
        chain(&mut g, s)?;
    }
    strip(&mut g, s)?;
    check(&g)?;
    if g == *f {
        return Err(E::Format("cutscene montage: the montage changes nothing"));
    }
    *f = g;
    Ok(())
}

pub fn edit(raw: &[u8], s: &MontageSpec) -> Res<Vec<u8>> {
    let mut b: Bf = Bf::parse(raw)?;
    let [f] = b.flows.as_mut_slice() else {
        return Err(E::Format("cutscene montage: the scene file does not hold one flow"));
    };
    apply(f, s)?;
    b.write_checked()
}

pub fn stage(rf: &mut Rf, late: &mut Vec<Ot>, work: &P, scene: &str, s: &MontageSpec) -> Res<()> {
    for p in files(rf, scene)? {
        crate::story_skip::stage_late_file(rf, late, work, &p, |raw| edit(raw, s))?;
    }
    Ok(())
}

pub fn cut_events(f: &Flow, entry: &str) -> BS<u16> {
    let mut seen: BS<u16> = BS::new();
    let mut todo: Vec<String> = vec![entry.to_string()];
    let mut done: BS<String> = BS::new();
    while let Some(n) = todo.pop() {
        if !done.insert(n.clone()) {
            continue;
        }
        let Some(e) = f.entries.iter().find(|e| e.name == n) else {
            continue;
        };
        for i in own(f, e.main) {
            if let Kind::Sub { flow, entry, .. } | Kind::SubSwitch { flow, entry, .. } = &f.events[usize::from(i)].kind {
                if flow.is_empty() {
                    todo.push(entry.clone());
                }
            }
            seen.insert(i);
        }
    }
    seen
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bfevfl::{Case, Entry, Event};

    fn actor(n: &str, acts: &[&str], queries: &[&str]) -> Actor {
        Actor { name: n.to_string(), sub: String::new(), arg: String::new(), actions: acts.iter().map(|s| s.to_string()).collect(), queries: queries.iter().map(|s| s.to_string()).collect(), params: None, ep: 0xFFFF, cut: 0 }
    }

    fn act(next: u16, actor: u16, act: u16, items: Vec<(&str, Val)>) -> Kind {
        let items: Vec<(String, Val)> = items.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        Kind::Action { next, actor, act, params: if items.is_empty() { None } else { Some(Cont { items }) } }
    }

    fn sub(next: u16, entry: &str) -> Kind {
        Kind::Sub { next, params: None, flow: String::new(), entry: entry.to_string() }
    }

    fn scene() -> Flow {
        let kinds: Vec<Kind> = vec![
            sub(1, "Ready"),
            sub(2, "C01"),
            sub(3, "C02"),
            sub(4, "C03"),
            act(NONE, 0, 0, vec![("Frames", Val::Int(1))]),
            act(NONE, 0, 0, vec![("Frames", Val::Int(2))]),
            Kind::Fork { join: 7, forks: vec![8, 9] },
            Kind::Join { next: NONE },
            act(NONE, 0, 0, vec![("Frames", Val::Int(90)), ("IsWaitEnd", Val::Bool(0x8000_0001))]),
            act(10, 1, 0, vec![]),
            act(NONE, 0, 0, vec![("Frames", Val::Int(5))]),
            act(12, 2, 0, vec![("GameDataName", Val::Str("Door".to_string())), ("Value", Val::Bool(0x8000_0001)), ("Index", Val::Int(-1))]),
            act(NONE, 3, 0, vec![("BgmName", Val::Str("Boss".to_string()))]),
            act(6, 0, 0, vec![("Frames", Val::Int(3))]),
            Kind::Fork { join: 15, forks: vec![16, 17, 19] },
            Kind::Join { next: NONE },
            act(NONE, 1, 1, vec![]),
            act(18, 0, 0, vec![("Frames", Val::Int(7))]),
            act(NONE, 4, 0, vec![("ActorName", Val::Str("Octo".to_string()))]),
            act(20, 3, 0, vec![("BgmName", Val::Str("Boss".to_string()))]),
            act(NONE, 1, 0, vec![]),
        ];
        let events: Vec<Event> = kinds.into_iter().enumerate().map(|(i, kind)| Event { name: format!("Event{i}"), kind }).collect();
        let entry = |n: &str, main: u16, subs: Vec<u16>| -> Entry { Entry { name: n.to_string(), subs, vars: Vec::new(), main, pad: 0 } };
        Flow {
            name: "Dm_Test".to_string(),
            actors: vec![actor("EventSystemActor", &["EventWait"], &[]), actor("Octo", &["EventPlayAS", "EventWarp"], &["EventQueryAlive"]), actor(DATA, &[SET_BOOL], &[]), actor("SoundSystemActor", &["EventBgm"], &[]), actor("EventEffectEmitter", &["EventNodeEffectEmit"], &[]), actor(UI, &[FADE_IN], &[])],
            events,
            entries: vec![entry(ROOT, 0, vec![0, 1, 2, 3]), entry("Ready", 5, Vec::new()), entry("C01", 13, Vec::new()), entry("C02", 11, Vec::new()), entry("C03", 14, Vec::new())],
        }
    }

    fn strips() -> MontageSpec<'static> {
        MontageSpec { strip_actors: &["Octo"], strip_actions: &[("SoundSystemActor", "EventBgm")], ..MontageSpec::default() }
    }

    fn montage() -> MontageSpec<'static> {
        MontageSpec {
            keep_cuts: &["Ready", "C01", "C03"],
            fade_between: Some(Fade { out: 1, into: 2, color: 0 }),
            replays: &[Replay { before: "C03", bools: &[("Lit", false)], events: &["Event11"] }],
            tweaks: &[Tweak { event: "Event8", param: "Frames", old: Set::Int(90), new: Set::Int(30) }, Tweak { event: "Event8", param: "IsWaitEnd", old: Set::Bool(true), new: Set::Bool(false) }],
            links: &[Link { event: "Event17", old: "Event18", new: None }],
            ..MontageSpec::default()
        }
    }

    fn names(f: &Flow, entry: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut i: u16 = f.entries.iter().find(|e| e.name == entry).unwrap().main;
        while i != NONE {
            let e: &Event = &f.events[usize::from(i)];
            let Kind::Action { actor, act, next, .. } = &e.kind else {
                let Kind::Sub { next, entry, .. } = &e.kind else {
                    break;
                };
                out.push(format!("sub {entry}"));
                i = *next;
                continue;
            };
            let a: &Actor = &f.actors[usize::from(*actor)];
            out.push(format!("{}.{}", a.name, a.actions[usize::from(*act)]));
            i = *next;
        }
        out
    }

    #[test]
    fn stripping_an_actor_removes_its_row_its_events_and_what_aims_at_it() {
        let before: Flow = scene();
        let mut f: Flow = before.clone();
        apply(&mut f, &strips()).unwrap();
        assert!(f.actors.iter().all(|a| a.name != "Octo"));
        assert_eq!(f.actors.len(), before.actors.len() - 1);
        assert_eq!(f.events.len(), before.events.len() - 6);
        for gone in ["Event9", "Event12", "Event16", "Event18", "Event19", "Event20"] {
            assert!(f.events.iter().all(|e| e.name != gone), "{gone} stays");
        }
        for e in &f.events {
            if let Kind::Action { actor, act, .. } = &e.kind {
                let old: &Event = before.events.iter().find(|x| x.name == e.name).unwrap();
                let Kind::Action { actor: a0, act: x0, .. } = &old.kind else { panic!() };
                assert_eq!(f.actors[usize::from(*actor)].name, before.actors[usize::from(*a0)].name, "{}", e.name);
                assert_eq!(act, x0);
            }
        }
        let fork = |n: &str| -> Vec<String> {
            let Kind::Fork { forks, .. } = &f.events[at(&f, n).unwrap()].kind else { panic!() };
            forks.iter().map(|i| f.events[usize::from(*i)].name.clone()).collect()
        };
        assert_eq!(fork("Event6"), ["Event8", "Event10"], "a branch that opened with the actor goes on with what followed");
        assert_eq!(fork("Event14"), ["Event17"], "a branch of nothing but the actor is pruned");
        assert_eq!(names(&f, "C02"), ["GameDataActor.EventTriggerSetGameDataBool"]);
        let Kind::Action { next, .. } = &f.events[at(&f, "Event17").unwrap()].kind else { panic!() };
        assert_eq!(*next, NONE, "the effect aimed at the actor is gone");
        assert_eq!(f.entries[0].subs.iter().map(|i| f.events[usize::from(*i)].name.as_str()).collect::<Vec<&str>>(), ["Event0", "Event1", "Event2", "Event3"]);
        let b: Bf = Bf { ver: [0, 4, 0, 0], bom: 0xFEFF, shift: 3, pad: 0, name: f.name.clone(), flows: vec![f.clone()], tls: Vec::new() };
        b.write_checked().unwrap();
        assert!(apply(&mut f, &strips()).is_err(), "a second strip is refused");
    }

    #[test]
    fn stripping_refuses_what_it_cannot_do_cleanly() {
        let mut f: Flow = scene();
        f.events[10].kind = Kind::Switch { actor: 1, query: 0, cases: vec![Case { val: 0, ev: NONE }], params: None };
        assert!(apply(&mut f, &strips()).is_err(), "a switch on the actor");
        let mut f: Flow = scene();
        f.events[17].kind = act(NONE, 1, 0, vec![]);
        assert!(apply(&mut f, &strips()).is_err(), "a fork left with no branch");
        let mut f: Flow = scene();
        f.entries[3].main = 12;
        assert!(apply(&mut f, &strips()).is_err(), "an entry left with no event");
        let mut f: Flow = scene();
        let keep: Flow = f.clone();
        assert!(apply(&mut f, &MontageSpec { strip_actors: &["Nobody"], ..MontageSpec::default() }).is_err());
        assert!(apply(&mut f, &MontageSpec { strip_actions: &[("Octo", "EventSing")], ..MontageSpec::default() }).is_err());
        assert!(apply(&mut f, &MontageSpec::default()).is_err(), "an empty montage changes nothing");
        assert!(f == keep, "a refused edit leaves the flow alone");
    }

    #[test]
    fn a_montage_chains_the_kept_cuts_with_fades_and_replays() {
        let before: Flow = scene();
        let mut f: Flow = before.clone();
        apply(&mut f, &montage()).unwrap();
        assert_eq!(names(&f, ROOT), ["sub Ready", "sub C01", "UISystemActor.EventEventFadeOut", "GameDataActor.EventTriggerSetGameDataBool", "GameDataActor.EventTriggerSetGameDataBool", "sub C03", "EventSystemActor.EventWait"]);
        assert_eq!(f.entries[0].subs, [0, 1, 3]);
        assert_eq!(f.actors[5].actions, [FADE_IN, FADE_OUT]);
        let added: Vec<&Event> = f.events.iter().filter(|e| e.name.starts_with(MARK)).collect();
        assert_eq!(added.len(), 4);
        let value = |e: &Event, k: &str| -> Val { e.kind.params().unwrap().get(k).unwrap().clone() };
        assert_eq!(value(added[0], "Length"), Val::Int(1));
        assert_eq!(value(added[0], "IsWaitEnd"), Val::Bool(0x8000_0001));
        assert_eq!(value(added[1], "GameDataName"), Val::Str("Lit".to_string()));
        assert_eq!(value(added[1], "Value"), Val::Bool(0));
        assert_eq!(value(added[2], "GameDataName"), Val::Str("Door".to_string()));
        assert_eq!(value(added[3], "Length"), Val::Int(2));
        let Kind::Fork { forks, .. } = &f.events[14].kind else { panic!() };
        assert_eq!(forks.last().copied(), Some(idx(at(&f, &added[3].name).unwrap()).unwrap()), "the cut after the fade opens with the fade in");
        let Kind::Fork { forks, .. } = &f.events[6].kind else { panic!() };
        assert_eq!(forks.len(), 2, "a cut that follows its neighbour gets no fade");
        assert_eq!(value(&f.events[8], "Frames"), Val::Int(30));
        assert_eq!(value(&f.events[8], "IsWaitEnd"), Val::Bool(0));
        let Kind::Action { next, .. } = &f.events[17].kind else { panic!() };
        assert_eq!(*next, NONE);
        assert!(before.events[11] == f.events[11], "the replayed event itself stays as it was");
        assert!(!cut_events(&f, ROOT).contains(&2) && cut_events(&f, ROOT).contains(&14));
        assert!(apply(&mut f, &montage()).is_err(), "a second montage is refused");
    }

    #[test]
    fn a_montage_and_a_strip_compose_in_one_pass() {
        let mut f: Flow = scene();
        let s: MontageSpec = MontageSpec { strip_actors: strips().strip_actors, strip_actions: strips().strip_actions, links: &[], ..montage() };
        apply(&mut f, &s).unwrap();
        assert_eq!(names(&f, ROOT), ["sub Ready", "sub C01", "UISystemActor.EventEventFadeOut", "GameDataActor.EventTriggerSetGameDataBool", "GameDataActor.EventTriggerSetGameDataBool", "sub C03", "EventSystemActor.EventWait"]);
        let Kind::Fork { forks, .. } = &f.events[at(&f, "Event14").unwrap()].kind else { panic!() };
        let kinds: Vec<String> = forks.iter().map(|i| f.events[usize::from(*i)].name.clone()).collect();
        assert_eq!(kinds.len(), 2);
        assert_eq!(kinds[0], "Event17");
        assert!(kinds[1].starts_with(MARK));
        assert!(f.actors.iter().all(|a| a.name != "Octo"));
    }

    #[test]
    fn a_montage_refuses_a_chain_it_does_not_know() {
        let bad = |s: MontageSpec| -> bool { apply(&mut scene(), &s).is_err() };
        assert!(bad(MontageSpec { keep_cuts: &["Ready", "C09"], ..MontageSpec::default() }), "a cut the scene lacks");
        assert!(bad(MontageSpec { keep_cuts: &["C03", "C01"], ..MontageSpec::default() }), "cuts out of order");
        assert!(bad(MontageSpec { fade_between: Some(Fade { out: 1, into: 1, color: 0 }), ..MontageSpec::default() }), "fades with no cuts");
        assert!(bad(MontageSpec { replays: &[Replay { before: "Ready", bools: &[], events: &[] }], ..montage() }), "a replay before the first cut");
        assert!(bad(MontageSpec { tweaks: &[Tweak { event: "Event8", param: "Frames", old: Set::Int(91), new: Set::Int(30) }], ..montage() }), "a value that is not the game's");
        assert!(bad(MontageSpec { links: &[Link { event: "Event17", old: "Event16", new: None }], ..montage() }), "a link that is not the game's");
        assert!(!bad(MontageSpec { keep_cuts: &["Ready", "C02", "C03"], fade_between: None, replays: &[], ..montage() }), "kept neighbours need no fade");
        let mut f: Flow = scene();
        f.entries[0].subs = vec![0, 1, 2];
        assert!(apply(&mut f, &montage()).is_err(), "a call list that is not the chain");
        let mut f: Flow = scene();
        f.events[14].kind = Kind::Join { next: NONE };
        assert!(apply(&mut f, &montage()).is_err(), "a cut after a fade with no fork");
        let mut f: Flow = scene();
        f.actors.retain(|a| a.name != UI);
        assert!(apply(&mut f, &montage()).is_err(), "no actor to fade with");
    }

    #[test]
    fn scene_paths_name_both_versions() {
        assert_eq!(paths("Dm_X"), ["Event/EventFlow/Dm_X.bfevfl.zs".to_string(), "Event/EventFlow/Dm_X.110.bfevfl.zs".to_string()]);
    }
}
