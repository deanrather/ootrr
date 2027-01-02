use std::collections::{BTreeMap as BM, BTreeSet as BS};

use crate::bfevfl::{Flow, Kind};
use crate::cutscene_skips::facts::{every, reach, routes};
use crate::flow_ops::NONE;

pub type Ends = BS<(u8, bool)>;

fn then(a: &Ends, b: &Ends) -> Ends {
    a.iter().flat_map(|x| b.iter().map(move |y| ((x.0 + y.0).min(2), x.1 || y.1))).collect()
}

fn local<'a>(f: &'a Flow, k: &'a Kind) -> Option<&'a str> {
    match k {
        Kind::Sub { flow, entry, .. } | Kind::SubSwitch { flow, entry, .. } if flow.is_empty() || *flow == f.name => Some(entry.as_str()),
        _ => None,
    }
}

pub fn ends(f: &Flow, said: &BS<u16>, gives: &BS<u16>) -> Ends {
    let stop: Ends = BS::from([(0, false)]);
    let mut all: BM<u16, Ends> = BM::new();
    let called: BS<&str> = f.events.iter().filter_map(|e| local(f, &e.kind)).collect();
    loop {
        let mut grew: bool = false;
        for i in (0..u16::try_from(f.events.len()).unwrap()).rev() {
            let at = |n: u16| -> Ends { if n == NONE { stop.clone() } else { all.get(&n).cloned().unwrap_or_default() } };
            let inner = |k: &Kind| -> Ends { local(f, k).map_or_else(|| stop.clone(), |n| at(f.entries.iter().find(|e| e.name == n).unwrap().main)) };
            let k: &Kind = &f.events[usize::from(i)].kind;
            let own: Ends = BS::from([(u8::from(said.contains(&i)), gives.contains(&i))]);
            let rest: Ends = match k {
                Kind::Action { next, .. } | Kind::Join { next } => at(*next),
                Kind::Sub { next, .. } => then(&inner(k), &at(*next)),
                Kind::Fork { join, forks } => forks.iter().chain([join]).fold(stop.clone(), |a, b| then(&a, &at(*b))),
                Kind::Switch { cases, .. } => routes(cases).into_iter().flat_map(at).collect(),
                Kind::SubSwitch { cases, .. } => then(&inner(k), &routes(cases).into_iter().flat_map(at).collect()),
                Kind::Label { .. } => stop.clone(),
            };
            let new: Ends = then(&own, &rest);
            let was: &mut Ends = all.entry(i).or_default();
            let n: usize = was.len();
            was.extend(new);
            grew |= was.len() > n;
        }
        if !grew {
            break;
        }
    }
    f.entries.iter().filter(|e| !called.contains(e.name.as_str())).flat_map(|e| if e.main == NONE { stop.clone() } else { all[&e.main].clone() }).collect()
}

fn holds(f: &Flow, i: u16) -> bool {
    match &f.events[usize::from(i)].kind {
        Kind::Sub { .. } | Kind::SubSwitch { .. } => true,
        k @ Kind::Action { params, .. } => {
            let a: String = crate::flow_ops::action_of(f, k).unwrap();
            let waits: bool = params.as_ref().and_then(|c| c.get("IsWaitEnd")) == Some(&crate::flow_ops::flag(true));
            let none: bool = params.as_ref().and_then(|c| c.get("Frames")) == Some(&crate::bfevfl::Val::Int(0));
            a.contains("Talk") || (waits && !none)
        }
        _ => false,
    }
}

pub fn spins(f: &Flow) -> BS<u16> {
    let all: BS<u16> = reach(f, &f.entries.iter().map(|e| e.main).collect::<Vec<u16>>(), NONE, every);
    let calm: BS<u16> = all.into_iter().filter(|i| !holds(f, *i)).collect();
    let mut out: BS<u16> = BS::new();
    for i in &calm {
        let mut seen: BS<u16> = BS::new();
        let mut todo: Vec<u16> = every(&f.events[usize::from(*i)].kind);
        while let Some(n) = todo.pop() {
            if calm.contains(&n) && seen.insert(n) {
                todo.extend(every(&f.events[usize::from(n)].kind));
            }
        }
        if seen.contains(i) {
            out.insert(*i);
        }
    }
    out
}
