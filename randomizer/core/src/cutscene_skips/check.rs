use std::collections::BTreeSet as BS;

use super::facts::{self, Facts, Last, Who, END, MOST_TALKS, MOVE, SKIPPED, START};
use crate::bfevfl::{Flow, Kind, Val};
use crate::error::{Error, Res};
use crate::flow_ops::NONE;

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct At {
    open: bool,
    talks: u32,
    waited: bool,
    closed: bool,
    fresh: bool,
    due: BS<Who>,
}

struct Walk<'a> {
    f: &'a Flow,
    loops: BS<u16>,
    within: Vec<String>,
    marks: BS<u16>,
}

pub(super) fn check(f: &Flow) -> Res<usize> {
    let mut w: Walk = Walk { f, loops: facts::loops(f), within: Vec::new(), marks: BS::new() };
    for r in facts::roots(f) {
        let e: &crate::bfevfl::Entry = &f.entries[r];
        for s in w.run(e.main, NONE, At::default(), false)? {
            if s.open {
                return Err(w.fault(&e.name, "a skip that starts never ends"));
            }
            w.landed(&e.name, &s)?;
        }
    }
    let marks: usize = f.events.iter().filter(|e| [START, END].contains(&facts::action(f, &e.kind))).count();
    if marks != w.marks.len() {
        return Err(w.fault("", "a skip marker is never reached"));
    }
    Ok(w.marks.iter().filter(|i| facts::action(f, &f.events[usize::from(**i)].kind) == START).count())
}

impl Walk<'_> {
    fn fault(&self, at: &str, why: &str) -> Error {
        Error::Msg(format!("cutscene skips: {} {at}: {why}", self.f.name))
    }

    fn landed(&self, at: &str, s: &At) -> Res<()> {
        match s.due.first() {
            Some((a, _)) => Err(self.fault(at, &format!("a skip leaves {} where it was", self.f.actors[usize::from(*a)].name))),
            None => Ok(()),
        }
    }

    fn run(&mut self, start: u16, stop: u16, from: At, side: bool) -> Res<BS<At>> {
        let f: &Flow = self.f;
        let mut out: BS<At> = BS::new();
        let mut seen: BS<(u16, At)> = BS::new();
        let mut todo: Vec<(u16, At)> = vec![(start, from)];
        while let Some((i, s)) = todo.pop() {
            if i == NONE || i == stop {
                out.insert(s);
                continue;
            }
            if !seen.insert((i, s.clone())) {
                continue;
            }
            let Some(e): Option<&crate::bfevfl::Event> = f.events.get(usize::from(i)) else {
                return Err(self.fault("", "a missing event"));
            };
            let act: &str = facts::action(f, &e.kind);
            let now: BS<At> = if act == START || act == END {
                self.marks.insert(i);
                BS::from([self.mark(&e.name, act, s, side)?])
            } else if let (Kind::Switch { cases, .. }, true) = (&e.kind, s.fresh && facts::query(f, &e.kind) == SKIPPED) {
                let whole: At = At { fresh: false, due: BS::new(), ..s.clone() };
                todo.extend(cases.iter().map(|c| (c.ev, if c.val == 0 { At { fresh: false, ..s.clone() } } else { whole.clone() })));
                todo.extend([0, 1].iter().filter(|v| cases.iter().all(|c| c.val != **v)).map(|v| (NONE, if *v == 0 { s.clone() } else { whole.clone() })));
                continue;
            } else {
                self.pass(i, &e.name, &e.kind, s, side)?
            };
            for n in facts::onward(&e.kind) {
                todo.extend(now.iter().map(|a| (n, a.clone())));
            }
        }
        Ok(out)
    }

    fn mark(&self, name: &str, act: &str, s: At, side: bool) -> Res<At> {
        let why: &str = match (act == START, s.open) {
            _ if side => "a skip marker inside a parallel section",
            (true, true) => "a skip starts inside another",
            (false, false) => "a skip ends that never started",
            (false, true) if !s.waited => "a skip starts and ends on the same frame",
            (true, false) => {
                self.landed(name, &s)?;
                return Ok(At { open: true, talks: 0, waited: false, fresh: false, ..s });
            }
            (false, true) => return Ok(At { open: false, closed: true, fresh: true, ..s }),
        };
        Err(self.fault(name, why))
    }

    fn pass(&mut self, i: u16, name: &str, k: &Kind, s: At, side: bool) -> Res<BS<At>> {
        let f: &Flow = self.f;
        if facts::query(f, k) == SKIPPED && s.closed {
            return Err(self.fault(name, "the scene asks about a skip that is ours"));
        }
        let own: Facts = facts::of(f, i);
        if let (true, Some(why)) = (s.open, own.hard) {
            return Err(self.fault(name, &format!("{why} inside a skip")));
        }
        if s.open && self.loops.contains(&i) {
            return Err(self.fault(name, "a loop inside a skip"));
        }
        let mut due: BS<Who> = s.due;
        if let Some((w, l)) = facts::leaves(f, i) {
            if s.open && l != Last::Moved && !facts::action(f, k).contains("Warp") {
                due.insert(w);
            } else {
                due.remove(&w);
            }
        }
        let s: At = At { talks: if s.open { s.talks + own.talks } else { 0 }, waited: s.waited || own.frames > 0, fresh: false, due, ..s };
        let out: BS<At> = match k {
            Kind::Fork { join, forks } => BS::from([self.fork(*join, forks, s)?]),
            Kind::Sub { flow, entry, .. } if facts::own(f, flow) => {
                let Some(e) = f.entries.iter().find(|e| e.name == *entry).filter(|_| !self.within.contains(entry)) else {
                    return Err(self.fault(name, "a call that can't be followed"));
                };
                self.within.push(entry.clone());
                let r: BS<At> = self.run(e.main, NONE, s, side)?;
                self.within.pop();
                r
            }
            _ => BS::from([s]),
        };
        if out.iter().any(|a| a.open && a.talks > MOST_TALKS) {
            return Err(self.fault(name, &format!("more than {MOST_TALKS} messages in one skip")));
        }
        Ok(out)
    }

    fn fork(&mut self, join: u16, forks: &[u16], s: At) -> Res<At> {
        let mut talks: u32 = s.talks;
        let mut waited: bool = s.waited;
        let mut due: BS<Who> = s.due.clone();
        for b in forks {
            let ends: BS<At> = self.run(*b, join, At { waited: false, ..s.clone() }, true)?;
            talks += ends.iter().map(|a| a.talks.saturating_sub(s.talks)).max().unwrap_or(0);
            waited |= !ends.is_empty() && ends.iter().all(|a| a.waited);
            due.retain(|w| !s.due.contains(w) || ends.iter().any(|a| a.due.contains(w)));
            due.extend(ends.iter().flat_map(|a| a.due.difference(&s.due)).copied());
        }
        Ok(At { talks, waited, due, ..s })
    }
}

pub(super) fn asks_after(f: &Flow, scene: &str) -> bool {
    let enters = |k: &Kind| -> bool {
        match k {
            Kind::Sub { flow, .. } => flow == scene && f.name != scene,
            _ => facts::action(f, k) == MOVE && matches!(k.params().and_then(|c| c.get("EventName")), Some(Val::Str(s)) if s.starts_with(scene)),
        }
    };
    f.events.iter().filter(|e| enters(&e.kind)).any(|e| {
        let mut seen: BS<u16> = BS::new();
        let mut todo: Vec<u16> = facts::onward(&e.kind);
        while let Some(i) = todo.pop() {
            let Some(x) = f.events.get(usize::from(i)).filter(|_| seen.insert(i)) else {
                continue;
            };
            if facts::query(f, &x.kind) == SKIPPED {
                return true;
            }
            if ![MOVE, END].contains(&facts::action(f, &x.kind)) {
                todo.extend(facts::every(&x.kind));
            }
        }
        false
    })
}
