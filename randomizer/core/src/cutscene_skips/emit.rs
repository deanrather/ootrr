use super::check;
use super::facts::{action, END, POSE, SKIPPED, START};
use super::plan::{self, Edge, Window};
use super::scenes::{Cut, How, Script, Spot, Step, To};
use crate::bfevfl::{Actor, Bf, Case, Cont, Flow, Kind, Val};
use crate::error::{Error, Res};
use crate::flow_ops::{act, chain, flag, item, next_of, set_next, NONE};
use crate::start_state::{query_slot, slot};

const TAG: &str = "OOTRRSkip";
const SYSTEM: &str = "EventSystemActor";
const SETTLE: Step = Step::Wait(10);

struct Hole {
    open: Edge,
    close: Edge,
    steps: Vec<Step>,
}

pub(super) fn patch(b: &mut Bf, how: How) -> Res<usize> {
    let f: &mut Flow = b.flows.first_mut().ok_or(Error::Format("cutscene skips: the file holds no flow"))?;
    if f.events.iter().any(|e| e.name.starts_with(TAG)) {
        return Err(wrong(f, "already has its skips"));
    }
    let holes: Vec<Hole> = match how {
        How::Auto | How::Windows | How::Land => plan::windows(f).iter().map(planned).collect(),
        How::Script(s) => scripted(f, s)?,
        How::Off(x) => return Err(wrong(f, &format!("is left alone ({x:?})"))),
    };
    for h in &holes {
        let to: u16 = target(f, h.open)?;
        let start: Kind = act(f, SYSTEM, START, vec![item("SpecialEventActionType", Val::Int(3))])?;
        let at: u16 = chain(f, TAG, vec![start], to)?;
        aim(f, h.open, at)?;
    }
    for h in &holes {
        close(f, h)?;
    }
    check::check(f)
}

fn wrong(f: &Flow, why: &str) -> Error {
    Error::Msg(format!("cutscene skips: {} {why}", f.name))
}

fn planned(w: &Window) -> Hole {
    let mut steps: Vec<Step> = vec![SETTLE];
    steps.extend((w.talks > 0).then_some(Step::Close));
    steps.extend(w.rest.iter().map(|i| Step::Again(*i)));
    steps.extend((!w.rest.is_empty()).then_some(SETTLE));
    steps.extend((!w.dark).then_some(Step::FadeIn));
    Hole { open: w.open, close: w.close, steps }
}

fn again(f: &Flow, i: u16) -> Res<Kind> {
    let k: &Kind = &f.events[usize::from(i)].kind;
    let Kind::Action { actor, act, params, .. } = k else {
        return Err(wrong(f, &format!("has nothing to play again at {i}")));
    };
    let calm: Option<Cont> = if action(f, k).starts_with(POSE) { with(params, "IsWaitEnd", flag(false)) } else { None };
    Ok(Kind::Action { next: NONE, actor: *actor, act: *act, params: calm.or_else(|| params.clone()) })
}

fn find(f: &Flow, name: &str) -> Res<u16> {
    let hits: Vec<usize> = (0..f.events.len()).filter(|i| f.events[*i].name == name).collect();
    match hits.as_slice() {
        [i] => crate::bfevfl::idx(*i),
        _ => Err(wrong(f, &format!("has {} events called {name}, the game files differ", hits.len()))),
    }
}

fn expect(f: &Flow, e: Edge, to: To) -> Res<Edge> {
    let want: u16 = to.map_or(Ok(NONE), |n| find(f, n))?;
    if target(f, e)? != want {
        return Err(wrong(f, &format!("no longer goes from {e:?} to {to:?}, the game files differ")));
    }
    Ok(e)
}

fn spot(f: &Flow, (s, to): (Spot, To)) -> Res<Edge> {
    let e: Edge = match s {
        Spot::Entry(n) => Edge::Entry(f.entries.iter().position(|e| e.name == n).ok_or_else(|| wrong(f, &format!("has no {n}, the game files differ")))?),
        Spot::After(n) => Edge::Next(find(f, n)?),
    };
    expect(f, e, to)
}

fn scripted(f: &mut Flow, s: &Script) -> Res<Vec<Hole>> {
    for Cut { after, was, to } in s.cuts {
        let e: Edge = spot(f, (Spot::After(after), *was))?;
        let to: u16 = find(f, to)?;
        aim(f, e, to)?;
    }
    s.spans.iter().map(|x| Ok(Hole { open: spot(f, x.open)?, close: spot(f, x.close)?, steps: x.steps.to_vec() })).collect()
}

fn target(f: &Flow, e: Edge) -> Res<u16> {
    match e {
        Edge::Entry(i) => Some(f.entries[i].main),
        Edge::Next(i) => next_of(&f.events[usize::from(i)].kind),
        Edge::Case(i, n) => match &f.events[usize::from(i)].kind {
            Kind::Switch { cases, .. } => cases.get(n).map(|c| c.ev),
            _ => None,
        },
    }
    .ok_or_else(|| wrong(f, &format!("has no way on at {e:?}")))
}

fn aim(f: &mut Flow, e: Edge, to: u16) -> Res<()> {
    match e {
        Edge::Entry(i) => f.entries[i].main = to,
        Edge::Next(i) => set_next(&mut f.events[usize::from(i)].kind, to)?,
        Edge::Case(i, n) => {
            if let Kind::Switch { cases, .. } = &mut f.events[usize::from(i)].kind {
                cases[n].ev = to;
            }
        }
    }
    Ok(())
}

fn with(c: &Option<Cont>, k: &str, v: Val) -> Option<Cont> {
    let mut c: Cont = c.clone()?;
    c.items.iter_mut().find(|(n, _)| n == k)?.1 = v;
    Some(c)
}

fn copy(f: &mut Flow, like: &str, k: &str, v: Val, on: Option<(&str, &str)>) -> Res<Kind> {
    let (mut actor, mut act, params): (u16, u16, Option<Cont>) = match &f.events[usize::from(find(f, like)?)].kind {
        Kind::Action { actor, act, params, .. } => (*actor, *act, with(params, k, v)),
        _ => return Err(wrong(f, &format!("has no action {like}, the game files differ"))),
    };
    if params.is_none() {
        return Err(wrong(f, &format!("has no {k} in {like}, the game files differ")));
    }
    if let Some((who, action)) = on {
        let Kind::Action { actor: a, .. } = f.events[usize::from(find(f, who)?)].kind else {
            return Err(wrong(f, &format!("has no action {who}, the game files differ")));
        };
        let name: Actor = f.actors[usize::from(a)].clone();
        if !name.sub.is_empty() {
            return Err(wrong(f, &format!("names a second {} in {who}, the game files differ", name.name)));
        }
        (actor, act) = slot(f, &name.name, action)?;
    }
    Ok(Kind::Action { next: NONE, actor, act, params })
}

fn step(f: &mut Flow, s: Step) -> Res<Kind> {
    match s {
        Step::Wait(n) => act(f, SYSTEM, "EventWait", vec![item("IsWaitEnd", flag(true)), item("Frames", Val::Int(n))]),
        Step::Close => act(f, "GameSystemActor", "EventCloseMessageDialog", vec![item("IsWaitEnd", flag(true))]),
        Step::FadeIn => act(f, "UISystemActor", "EventEventFadeIn", vec![item("IsNoPlayAnime", flag(false)), item("Color", Val::Int(0)), item("Length", Val::Int(1)), item("IsWaitEnd", flag(false))]),
        Step::Again(i) => again(f, i),
        Step::Pose { like, name } => copy(f, like, "ASName", Val::Str(name.to_string()), None),
        Step::Anchor { like, on, kind } => copy(f, like, "AnchorType", Val::Int(kind), Some((on, "EventAIScheduleWarpToAnchor"))),
    }
}

fn close(f: &mut Flow, h: &Hole) -> Res<()> {
    let then: u16 = target(f, h.close)?;
    let mut steps: Vec<Kind> = Vec::new();
    for s in &h.steps {
        steps.push(step(f, *s)?);
    }
    let land: u16 = if steps.is_empty() { then } else { chain(f, TAG, steps, then)? };
    let (actor, query): (u16, u16) = query_slot(f, SYSTEM, SKIPPED)?;
    let cases: Vec<Case> = [Case { val: 0, ev: land }, Case { val: 1, ev: then }].into_iter().filter(|c| c.ev != NONE).collect();
    let asked: u16 = f.push(format!("{TAG}{}", f.events.len()), Kind::Switch { actor, query, cases, params: None })?;
    let end: Kind = act(f, SYSTEM, END, vec![item("SpecialEventActionType", Val::Int(4)), item("FadeInType", Val::Int(2))])?;
    let at: u16 = chain(f, TAG, vec![end], asked)?;
    aim(f, h.close, at)
}
