use std::collections::BTreeSet as BS;
use std::rc::Rc;

use crate::bfevfl::flow::NONE;
use crate::bfevfl::{Cont, Flow, Kind};
use crate::error::{Error as E, Res};
use crate::flow_sim::ask::Pr;
use crate::flow_sim::run::{Env, Sim};
use crate::flow_sim::vocab::{self, Class};

pub type Root = (String, String);
pub type Write = (String, String);

const FREE_PLAY: &str = "Dm_SY_Ocarina";

pub fn is_quiet(name: &str) -> bool {
    name.starts_with("UI_")
}

fn shown(p: &Pr) -> String {
    let Some(c) = p.c else {
        return String::new();
    };
    c.items.iter().map(|(k, v)| format!("{k}={:?}", p.val(k).unwrap_or_else(|| v.clone()))).collect::<Vec<String>>().join(" ")
}

fn write_of(actor: &str, act: &str, p: &Pr) -> Option<Write> {
    let name: Option<String> = p.s("GameDataName");
    let known: Option<Write> = match act {
        "EventTriggerSetGameDataBool" if p.i("Index").unwrap_or(-1) == -1 => name.zip(p.b("Value").map(|v| v.to_string())),
        "EventTriggerSetGameDataInt" => name.zip(p.i("Value").map(|v| v.to_string())),
        "EventTriggerSetGameDataEnum" | "EventTriggerSetGameDataString64" => name.zip(p.s("Value")),
        "EventTriggerAddOrSubGameDataInt" => name.zip(p.i("Value").map(|v| format!("{v:+}"))),
        "EventTriggerCopyGameDataInt" | "EventTriggerCopyGameDataString64" => p.s("DstGameDataName").zip(p.s("SrcGameDataName").map(|s| format!("copy of {s}"))),
        "EventTriggerAddOrRemovePouchContent" => p.s("Actor").map(|a| (format!("item {a}"), format!("{:+}", p.i("Num").unwrap_or(1)))),
        "EventExecuteProgressChallengeStep" | "EventTriggerProgressChallengeStep" => p.s("ChallengeName").map(|c| format!("Step_{c}")).zip(p.s("StepName")),
        "EventExecuteRollbackChallengeStep" => p.s("ChallengeName").map(|c| format!("Step_{c}")).zip(p.s("ChallengeStep").or(p.s("StepName"))),
        _ => None,
    };
    if known.is_some() {
        return known;
    }
    match vocab::action(act) {
        Class::DataSet | Class::Grant | Class::Bottle | Class::Challenge | Class::TimeSet | Class::WorldBool => Some((act.to_string(), shown(p))),
        Class::NpcFlag => Some((format!("{actor} {act}"), shown(p))),
        _ => None,
    }
}

pub fn mains(s: &mut Sim, root: &Root) -> Res<Vec<(usize, u16)>> {
    let Some(at) = s.flow_id(&root.0)? else {
        return Ok(Vec::new());
    };
    let f: Rc<Flow> = s.flows[at].clone();
    let names: Vec<String> = if root.1.is_empty() { std::iter::once("EntryPoint0".to_string()).chain(s.src.cuts(&root.0)).collect() } else { vec![root.1.clone()] };
    let out: Vec<(usize, u16)> = names.iter().filter_map(|n| f.entries.iter().find(|e| e.name == *n)).map(|e| (at, e.main)).collect();
    if out.is_empty() && !root.1.is_empty() {
        return Err(E::Msg(format!("{} has no entry {}", root.0, root.1)));
    }
    Ok(out)
}

fn target(k: &Kind, actor: &str, act: &str, p: &Pr) -> Option<String> {
    let Kind::Action { .. } = k else {
        return None;
    };
    match act {
        "EventTransition" if actor == "EventSystemActor" => p.s("EventName"),
        a if a.starts_with("EventReserveBancChange") => p.s("BootEventName"),
        _ => None,
    }
    .filter(|n| !n.is_empty())
}

pub fn reach(s: &mut Sim, roots: &[Root]) -> Res<BS<Write>> {
    let mut out: BS<Write> = BS::new();
    let mut seen: BS<(usize, u16, u32)> = BS::new();
    let mut todo: Vec<(usize, u16, Rc<(u32, Env)>)> = Vec::new();
    let empty: Rc<(u32, Env)> = s.intern(Env::new());
    for r in roots {
        todo.extend(mains(s, r)?.into_iter().map(|(f, e)| (f, e, empty.clone())));
    }
    while let Some((at, ev, env)) = todo.pop() {
        if ev == NONE || !seen.insert((at, ev, env.0)) {
            continue;
        }
        let f: Rc<Flow> = s.flows[at].clone();
        let kind: &Kind = &f.events[usize::from(ev)].kind;
        let mut go = |to: u16| todo.push((at, to, env.clone()));
        match kind {
            Kind::Action { next, .. } | Kind::Join { next } | Kind::Sub { next, .. } => go(*next),
            Kind::Switch { cases, .. } | Kind::SubSwitch { cases, .. } => cases.iter().for_each(|c| go(c.ev)),
            Kind::Fork { join, forks } => forks.iter().chain(std::iter::once(join)).for_each(|e| go(*e)),
            Kind::Label { .. } => {}
        }
        if let Kind::Sub { flow, entry, params, .. } | Kind::SubSwitch { flow, entry, params, .. } = kind {
            let to: Root = (if flow.is_empty() { s.names[at].clone() } else { flow.clone() }, entry.clone());
            let inner: Env = s.resolve(params, &env.1);
            let inner: Rc<(u32, Env)> = s.intern(inner);
            let called: Vec<(usize, u16)> = mains(s, &to)?;
            if called.is_empty() {
                return Err(E::Msg(format!("{} calls {}:{}, which the game does not have", s.names[at], to.0, to.1)));
            }
            todo.extend(called.into_iter().map(|(x, e)| (x, e, inner.clone())));
        }
        let Kind::Action { actor, act, params, .. } = kind else {
            continue;
        };
        let who: &str = &f.actors[usize::from(*actor)].name;
        let act: &str = &f.actors[usize::from(*actor)].actions[usize::from(*act)];
        let params: &Option<Cont> = params;
        let p: Pr = Pr { env: &env.1, c: params };
        out.extend(write_of(who, act, &p).filter(|w| !is_quiet(&w.0)));
        if let Some(e) = target(kind, who, act, &p) {
            out.insert((format!("HavePlayedEvent.{e}"), "true".to_string()));
            if let Some((stem, entry)) = s.src.event(&e)?.filter(|_| e != FREE_PLAY) {
                todo.extend(mains(s, &(stem, entry))?.into_iter().map(|(x, m)| (x, m, empty.clone())));
            }
        }
    }
    Ok(out)
}

fn local(f: &Flow, entry: &str) -> (BS<u16>, BS<String>) {
    let mut evs: BS<u16> = BS::new();
    let mut ins: BS<String> = BS::new();
    let mut calls: Vec<String> = vec![entry.to_string()];
    let mut todo: Vec<u16> = Vec::new();
    loop {
        if let Some(n) = calls.pop() {
            if ins.insert(n.clone()) {
                todo.extend(f.entries.iter().filter(|e| e.name == n).map(|e| e.main));
            }
            continue;
        }
        let Some(ev) = todo.pop() else {
            break;
        };
        if ev == NONE || !evs.insert(ev) {
            continue;
        }
        match &f.events[usize::from(ev)].kind {
            Kind::Action { next, .. } | Kind::Join { next } | Kind::Sub { next, .. } => todo.push(*next),
            Kind::Switch { cases, .. } | Kind::SubSwitch { cases, .. } => todo.extend(cases.iter().map(|c| c.ev)),
            Kind::Fork { join, forks } => todo.extend(forks.iter().chain(std::iter::once(join))),
            Kind::Label { .. } => {}
        }
        if let Kind::Sub { flow, entry, .. } | Kind::SubSwitch { flow, entry, .. } = &f.events[usize::from(ev)].kind {
            if flow.is_empty() || *flow == f.name {
                calls.push(entry.clone());
            }
        }
    }
    (evs, ins)
}

pub fn touched(old: &Flow, new: &Flow) -> Vec<String> {
    let moved = |n: &String| old.entries.iter().find(|e| e.name == *n).map(|e| e.main) != new.entries.iter().find(|e| e.name == *n).map(|e| e.main);
    let edited = |i: &u16| new.events.get(usize::from(*i)).map(|e| &e.kind) != Some(&old.events[usize::from(*i)].kind);
    old.entries
        .iter()
        .filter(|e| {
            let (evs, ins): (BS<u16>, BS<String>) = local(old, &e.name);
            evs.iter().any(edited) || ins.iter().any(moved)
        })
        .map(|e| e.name.clone())
        .collect()
}
