use std::collections::{BTreeMap as BM, BTreeSet as BS};

use super::facts::{self, Facts, Fade, MOST_TALKS};
use crate::bfevfl::{Flow, Kind};
use crate::flow_ops::NONE;

const LEAST_FRAMES: u32 = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Edge {
    Entry(usize),
    Next(u16),
    Case(u16, usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Window {
    pub open: Edge,
    pub close: Edge,
    pub talks: u32,
    pub dark: bool,
    pub rest: Vec<u16>,
}

struct Block {
    at: u16,
    before: Option<Edge>,
    after: Option<Edge>,
    merge: Option<u16>,
    load: Facts,
}

struct Plan<'a> {
    f: &'a Flow,
    loops: BS<u16>,
    shared: BS<u16>,
    known: BM<(u16, u16), Facts>,
    out: Vec<Window>,
}

pub(super) fn windows(f: &Flow) -> Vec<Window> {
    let mut seen: BS<u16> = BS::new();
    let mut shared: BS<u16> = BS::new();
    for e in &f.entries {
        for i in facts::reach(f, &[e.main], NONE, facts::every) {
            if !seen.insert(i) {
                shared.insert(i);
            }
        }
    }
    let mut p: Plan = Plan { f, loops: facts::loops(f), shared, known: BM::new(), out: Vec::new() };
    for r in facts::roots(f) {
        p.walk(Edge::Entry(r), f.entries[r].main, NONE, Fade::Lit);
    }
    p.out
}

impl Plan<'_> {
    fn load(&mut self, at: u16, stop: u16, within: &mut Vec<String>) -> Facts {
        if at == NONE || at == stop {
            return Facts::NOTHING;
        }
        if self.loops.contains(&at) {
            return Facts::hard("a loop");
        }
        if let Some(l) = self.known.get(&(at, stop)) {
            return l.clone();
        }
        let f: &Flow = self.f;
        let Some(k): Option<&Kind> = f.events.get(usize::from(at)).map(|e| &e.kind) else {
            return Facts::hard("a missing event");
        };
        let l: Facts = self.alone(at, k, within).then(match k {
            Kind::Switch { cases, .. } => self.any(&facts::routes(cases), stop, within),
            _ => facts::onward(k).first().map_or(Facts::NOTHING, |n| self.load(*n, stop, within)),
        });
        self.known.insert((at, stop), l.clone());
        l
    }

    fn any(&mut self, routes: &[u16], stop: u16, within: &mut Vec<String>) -> Facts {
        routes.iter().map(|r| self.load(*r, stop, within)).reduce(Facts::or).unwrap_or(Facts::NOTHING)
    }

    fn alone(&mut self, at: u16, k: &Kind, within: &mut Vec<String>) -> Facts {
        let f: &Flow = self.f;
        match k {
            Kind::Fork { join, forks } => forks.iter().map(|b| self.load(*b, *join, within)).fold(Facts::NOTHING, Facts::with),
            Kind::Sub { flow, entry, .. } if facts::own(f, flow) => {
                let Some(e) = f.entries.iter().find(|e| e.name == *entry).filter(|_| !within.contains(entry)) else {
                    return Facts::hard("a call that can't be followed");
                };
                within.push(entry.clone());
                let l: Facts = self.load(e.main, NONE, within);
                within.pop();
                l
            }
            _ => facts::of(f, at),
        }
    }

    fn merge(&self, routes: &[u16], stop: u16) -> Option<u16> {
        let mut at: u16 = *routes.first()?;
        let mut seen: BS<u16> = BS::new();
        while at != NONE && seen.insert(at) {
            let short: BS<u16> = facts::reach(self.f, routes, at, facts::onward);
            let around: bool = short.iter().flat_map(|i| facts::onward(&self.f.events[usize::from(*i)].kind)).chain(routes.iter().copied()).any(|x| x != at && (x == NONE || x == stop));
            if !around {
                return Some(at);
            }
            if at == stop {
                return None;
            }
            at = *facts::onward(&self.f.events.get(usize::from(at))?.kind).first()?;
        }
        None
    }

    fn free(&self, e: Edge) -> Option<Edge> {
        let at: u16 = match e {
            Edge::Entry(_) => return Some(e),
            Edge::Next(i) | Edge::Case(i, _) => i,
        };
        (!self.shared.contains(&at) && !self.loops.contains(&at)).then_some(e)
    }

    fn blocks(&mut self, first: Edge, start: u16, stop: u16) -> Vec<Block> {
        let f: &Flow = self.f;
        let mut out: Vec<Block> = Vec::new();
        let mut seen: BS<u16> = BS::new();
        let mut at: u16 = start;
        let mut before: Option<Edge> = Some(first);
        while at != NONE && at != stop && seen.insert(at) {
            let Some(k): Option<&Kind> = f.events.get(usize::from(at)).map(|e| &e.kind) else {
                break;
            };
            let mut load: Facts = self.alone(at, k, &mut Vec::new());
            let mut merge: Option<u16> = None;
            let (after, next): (Option<Edge>, u16) = match k {
                Kind::Action { next, .. } | Kind::Sub { next, .. } | Kind::Join { next } => (Some(Edge::Next(at)), *next),
                Kind::Fork { join, .. } => match f.events.get(usize::from(*join)).map(|e| &e.kind) {
                    Some(Kind::Join { next }) => (Some(Edge::Next(*join)), *next),
                    _ => (None, NONE),
                },
                Kind::Switch { cases, .. } => {
                    let routes: Vec<u16> = facts::routes(cases);
                    merge = self.merge(&routes, stop);
                    load = load.then(self.any(&routes, merge.unwrap_or(stop), &mut Vec::new()));
                    (None, merge.unwrap_or(NONE))
                }
                Kind::SubSwitch { .. } | Kind::Label { .. } => (None, NONE),
            };
            if self.loops.contains(&at) {
                load = Facts::hard("a loop");
            }
            let after: Option<Edge> = after.and_then(|e| self.free(e));
            out.push(Block { at, before, after, merge, load });
            before = after;
            at = next;
        }
        out
    }

    fn walk(&mut self, first: Edge, start: u16, stop: u16, from: Fade) -> Fade {
        let blocks: Vec<Block> = self.blocks(first, start, stop);
        let mut fade: Fade = from;
        let mut i: usize = 0;
        while let Some(b) = blocks.get(i) {
            if let Some((j, w, end)) = b.before.and_then(|open| longest(&blocks, i, open, fade)) {
                self.out.push(w);
                fade = end;
                i = j + 1;
                continue;
            }
            fade = self.inside(b, stop, fade);
            i += 1;
        }
        fade
    }

    fn inside(&mut self, b: &Block, stop: u16, from: Fade) -> Fade {
        let f: &Flow = self.f;
        match &f.events[usize::from(b.at)].kind {
            Kind::Sub { flow, entry, .. } if facts::own(f, flow) && facts::calls(f, entry) == 1 && !facts::LENT.contains(&(f.name.as_str(), entry.as_str())) && self.free(Edge::Next(b.at)).is_some() => match f.entries.iter().position(|e| e.name == *entry) {
                Some(e) if !facts::roots(f).contains(&e) && !self.loops.contains(&b.at) => self.walk(Edge::Entry(e), f.entries[e].main, NONE, from),
                _ => from.then(b.load.fade),
            },
            Kind::Switch { cases, .. } if self.free(Edge::Next(b.at)).is_some() => {
                let stop: u16 = b.merge.unwrap_or(stop);
                let mut seen: BS<u16> = BS::new();
                for i in cases.iter().flat_map(|c| facts::reach(f, &[c.ev], stop, facts::every)) {
                    if !seen.insert(i) {
                        self.shared.insert(i);
                    }
                }
                let full: bool = facts::routes(cases).len() == cases.len();
                let ends: Vec<Fade> = cases.iter().enumerate().map(|(n, c)| self.walk(Edge::Case(b.at, n), c.ev, stop, from)).collect();
                ends.into_iter().chain((!full).then_some(from)).reduce(Fade::or).unwrap_or(from)
            }
            _ => from.then(b.load.fade),
        }
    }
}

fn longest(blocks: &[Block], i: usize, open: Edge, from: Fade) -> Option<(usize, Window, Fade)> {
    let mut sum: Facts = Facts::NOTHING;
    let mut best: Option<(usize, Window, Fade)> = None;
    for (j, b) in blocks.iter().enumerate().skip(i) {
        sum = sum.then(b.load.clone());
        if sum.hard.is_some() || sum.talks > MOST_TALKS {
            break;
        }
        let end: Fade = from.then(sum.fade);
        if let (Some(close), Some(rest), true, true) = (b.after, sum.settled(), sum.frames >= LEAST_FRAMES, end != Fade::Mixed) {
            best = Some((j, Window { open, close, talks: sum.talks, dark: end == Fade::Dark, rest }, end));
        }
    }
    best
}
