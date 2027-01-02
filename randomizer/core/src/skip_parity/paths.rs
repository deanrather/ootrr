use std::cell::RefCell;
use std::collections::{BTreeMap as BM, BTreeSet as BS, HashMap as HM};
use std::path::Path as P;
use std::rc::Rc;

use super::writes::{is_quiet, mains, reach, Root, Write};
use crate::bfevfl::Flow;
use crate::error::Res;
use crate::flags::hash_name;
use crate::flow_extra::sim::Over;
use crate::flow_sim::db::{Db, Def};
use crate::flow_sim::expr::truth;
use crate::flow_sim::load::{Disk, Src};
use crate::flow_sim::report::end_text;
use crate::flow_sim::run::{End, Env, Fin, Mach, Opts, Sim};
use crate::flow_sim::state::{State, V};
use crate::romfs::Romfs;
use crate::start_state::Ops;

pub type Set = [(&'static str, &'static str)];

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Loss {
    pub case: String,
    pub name: String,
    pub value: String,
}

#[derive(Default)]
pub struct Found {
    pub losses: BM<Loss, BS<String>>,
    pub unproven: BS<String>,
    pub runs: usize,
}

struct Deck(Rc<RefCell<Over>>);

impl Src for Deck {
    fn flow(&mut self, name: &str) -> Res<Option<Flow>> {
        self.0.borrow_mut().flow(name)
    }

    fn event(&mut self, name: &str) -> Res<Option<(String, String)>> {
        self.0.borrow_mut().event(name)
    }

    fn cuts(&mut self, name: &str) -> Vec<String> {
        self.0.borrow_mut().cuts(name)
    }
}

pub struct World {
    pub rf: Romfs,
    pub old: Sim,
    pub new: Sim,
    deck: Rc<RefCell<Over>>,
}

fn opts() -> Opts {
    Opts { follow: true, ..Opts::default() }
}

impl World {
    pub fn open(root: &P) -> Res<World> {
        let mut rf: Romfs = Romfs::open(root)?;
        let db: Db = Db::load(&mut rf)?;
        let over = || -> Res<Over> { Ok(Over { disk: Disk::new(Romfs::open(root)?, None, Vec::new()), flows: HM::new() }) };
        let deck: Rc<RefCell<Over>> = Rc::new(RefCell::new(over()?));
        let old: Sim = Sim::new(db.clone(), Box::new(over()?), opts());
        let new: Sim = Sim::new(db, Box::new(Deck(deck.clone())), opts());
        Ok(World { rf, old, new, deck })
    }

    pub fn put(&mut self, flows: HM<String, Flow>) {
        self.deck.borrow_mut().flows = flows;
        self.new.fid.clear();
        self.new.flows.clear();
        self.new.names.clear();
        self.new.envs.clear();
    }

    pub fn event(&mut self, name: &str) -> Res<Option<Root>> {
        let Some(r) = self.old.src.event(name)? else {
            return Ok(None);
        };
        Ok(Some(r).filter(|r| !r.0.is_empty()))
    }

    pub fn holds(&mut self, o: &Ops, flag: &str) -> Res<bool> {
        let st: State = state(&mut self.new, &[], o)?;
        Ok(truth(&self.new.db, &st, hash_name(flag), 0) == Some(true))
    }
}

fn given(o: &Ops) -> Vec<Write> {
    let steps = o.steps.iter().map(|(c, s)| (format!("Step_{c}"), s.clone()));
    let ints = o.ints.iter().map(|(n, v)| (n.clone(), v.to_string()));
    let flags = o.flags.iter().map(|(n, v)| (n.clone(), v.to_string()));
    steps.chain(o.enums.iter().cloned()).chain(ints).chain(flags).chain(o.strs.iter().cloned()).collect()
}

fn rank(db: &Db, name: &str, value: &str) -> Option<usize> {
    let d: &Def = db.defs.get(&hash_name(name))?;
    d.vals.iter().position(|v| v == value)
}

pub fn covered(db: &Db, o: &Ops, w: &Write) -> bool {
    if w.0.strip_prefix("item ").is_some_and(|a| w.1 == "+1" && o.items.iter().any(|i| i == a)) {
        return true;
    }
    let Some((_, v)) = given(o).into_iter().rfind(|(n, _)| *n == w.0) else {
        return false;
    };
    v == w.1 || (w.0.starts_with("Step_") && rank(db, &w.0, &v).zip(rank(db, &w.0, &w.1)).is_some_and(|(a, b)| a > b))
}

fn state(s: &mut Sim, set: &Set, o: &Ops) -> Res<State> {
    let mut st: State = State::new();
    for (n, v) in set.iter().map(|(n, v)| (n.to_string(), v.to_string())).chain(given(o)) {
        let h: u32 = s.db.reg(&n);
        let x: V = s.db.parse(h, &v)?;
        st.v.insert(h, x);
    }
    for i in &o.items {
        s.own(&mut st, i, 1);
    }
    s.settle(&mut st);
    Ok(st)
}

fn ends(s: &mut Sim, roots: &[Root], st: &State, bad: &mut BS<String>) -> Res<Vec<Fin>> {
    let mut out: Vec<Fin> = Vec::new();
    for (flow, entry) in roots {
        if entry.is_empty() || mains(s, &(flow.clone(), entry.clone()))?.is_empty() {
            continue;
        }
        let m: Mach = s.start(flow, entry, st.clone(), Env::new())?;
        for f in s.explore(m) {
            match &f.end {
                End::Done => out.push(f),
                End::Menu(_) => {}
                e => {
                    bad.insert(format!("{flow}:{entry} {}", end_text(e)));
                }
            }
        }
    }
    Ok(out)
}

fn finals(f: &Fin) -> BS<Write> {
    let flags = f.m.writes.iter().filter(|(n, _)| !is_quiet(n)).map(|(n, v)| (n.clone(), v.clone()));
    flags.chain(f.m.gr.iter().map(|(a, n)| (format!("item {a}"), format!("{n:+}")))).collect()
}

fn keeps(db: &Db, f: &Fin, w: &Write) -> bool {
    match w.0.strip_prefix("item ") {
        Some(a) => f.m.gr.get(a).is_some_and(|n| format!("{n:+}") == w.1),
        None => {
            let h: u32 = hash_name(&w.0);
            db.get(&f.m.st, h).is_some_and(|v| db.show(h, &v) == w.1)
        }
    }
}

pub struct Job<'a> {
    pub case: &'a str,
    pub old: Vec<Root>,
    pub new: Vec<Root>,
    pub sets: &'a [&'a Set],
    pub ops: &'a Ops,
}

impl World {
    pub fn compare(&mut self, j: &Job, out: &mut Found) -> Res<()> {
        let at: String = j.old.iter().map(|(f, e)| format!("{f}:{e}")).collect::<Vec<String>>().join(" ");
        let mut lose = |w: &Write, how: &str| {
            let l: Loss = Loss { case: j.case.to_string(), name: w.0.clone(), value: w.1.clone() };
            out.losses.entry(l).or_default().insert(format!("{how} {at}"));
        };
        let want: BS<Write> = reach(&mut self.old, &j.old)?;
        let have: BS<Write> = reach(&mut self.new, &j.new)?;
        for w in want.difference(&have).filter(|w| !covered(&self.old.db, j.ops, w)) {
            lose(w, "graph");
        }
        for set in std::iter::once(&(&[] as &Set)).chain(j.sets) {
            out.runs += 1;
            let st: State = state(&mut self.old, set, &Ops::default())?;
            let a: Vec<Fin> = ends(&mut self.old, &j.old, &st, &mut out.unproven)?;
            let st: State = state(&mut self.new, set, j.ops)?;
            let b: Vec<Fin> = ends(&mut self.new, &j.new, &st, &mut out.unproven)?;
            if b.is_empty() {
                if !a.is_empty() && j.new.iter().any(|r| !r.1.is_empty()) {
                    out.unproven.insert(format!("{}: no path of the skip ends, {at}", j.case));
                }
                continue;
            }
            let each: Vec<BS<Write>> = a.iter().map(finals).collect();
            let any: BS<Write> = each.iter().flatten().cloned().collect();
            for w in any.iter().filter(|w| !covered(&self.old.db, j.ops, w)) {
                let kept: usize = b.iter().filter(|f| keeps(&self.new.db, f, w)).count();
                let always: bool = each.iter().all(|e| e.contains(w));
                if kept == 0 || (always && kept < b.len()) {
                    lose(w, "path");
                }
            }
        }
        Ok(())
    }
}
