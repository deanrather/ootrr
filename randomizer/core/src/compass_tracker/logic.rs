use std::collections::{BTreeMap as BM, BTreeSet as BS, HashMap as HM};
use std::rc::Rc;

use crate::compass_tracker::atoms::{age as age_atom, atom, Atom};
use crate::compass_tracker::events::shown_by;
use crate::compass_tracker::plan::{CheckFlag, TrackedCheck};
use crate::error::{Error as E, Res};
use crate::logic_items::ItemId;
use crate::logic_val::Val;
use crate::rule_ast::Cmp;
use crate::rules::{value, Age, Ctx, Node, Rule};
use crate::settings::seed::SeedFile as Sf;
use crate::settings::{Settings as St, Value as V};
use crate::slice::data::Data;
use crate::slice::{no_logic, starts};
use crate::world::{ExitId, LocId, Placement, RegionId, World};

const GLITCHLESS: &str = "glitchless";
const ROOT_EXITS: &str = "Root Exits";

pub type ExprId = usize;
pub const FALSE: ExprId = 0;
pub const TRUE: ExprId = 1;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Leaf {
    Flag(CheckFlag),
    BoolFlag(String),
    IntAtLeast(String, i32),
    Unknown(usize),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Expr {
    Const(bool),
    Leaf(Leaf),
    Not(ExprId),
    And(Vec<ExprId>),
    Or(Vec<ExprId>),
}

type Vars = Rc<Vec<usize>>;

pub struct Dag {
    nodes: Vec<Expr>,
    vars: Vec<Vars>,
    ids: BM<Expr, ExprId>,
    fresh: usize,
    levels: Vec<usize>,
}

impl Default for Dag {
    fn default() -> Dag {
        Dag::new()
    }
}

impl Dag {
    pub fn new() -> Dag {
        let mut g: Dag = Dag { nodes: Vec::new(), vars: Vec::new(), ids: BM::new(), fresh: 0, levels: Vec::new() };
        g.intern(Expr::Const(false));
        g.intern(Expr::Const(true));
        g
    }

    pub fn nodes(&self) -> &[Expr] {
        &self.nodes
    }

    fn free(&self, e: &Expr) -> Vars {
        match e {
            Expr::Leaf(Leaf::Unknown(v)) => Rc::new(vec![*v]),
            Expr::And(kids) | Expr::Or(kids) => {
                let open: Vec<&Vars> = kids.iter().map(|k| &self.vars[*k]).filter(|v| !v.is_empty()).collect();
                match open.as_slice() {
                    [] => Rc::default(),
                    [one] => Rc::clone(one),
                    many => Rc::new(many.iter().flat_map(|v| v.iter().copied()).collect::<BS<usize>>().into_iter().collect()),
                }
            }
            _ => Rc::default(),
        }
    }

    fn level(&self, e: &Expr) -> usize {
        match e {
            Expr::And(kids) | Expr::Or(kids) => 1 + kids.iter().map(|k| self.levels[*k]).max().unwrap_or(0),
            Expr::Not(k) => 1 + self.levels[*k],
            _ => 0,
        }
    }

    fn intern(&mut self, e: Expr) -> ExprId {
        if let Some(i) = self.ids.get(&e) {
            return *i;
        }
        let i: ExprId = self.nodes.len();
        let (v, level): (Vars, usize) = (self.free(&e), self.level(&e));
        self.vars.push(v);
        self.levels.push(level);
        self.nodes.push(e.clone());
        self.ids.insert(e, i);
        i
    }

    pub fn leaf(&mut self, l: Leaf) -> ExprId {
        self.intern(Expr::Leaf(l))
    }

    pub fn truth(b: bool) -> ExprId {
        if b { TRUE } else { FALSE }
    }

    pub fn not(&mut self, x: ExprId) -> Res<ExprId> {
        if !self.vars[x].is_empty() {
            return Err(E::Format("compass tracker: a logic rule asks for a place or an event not to be reached"));
        }
        Ok(match &self.nodes[x] {
            Expr::Const(b) => Dag::truth(!b),
            Expr::Not(y) => *y,
            _ => self.intern(Expr::Not(x)),
        })
    }

    fn join(&mut self, all: bool, mut v: Vec<ExprId>) -> ExprId {
        let (unit, dead): (ExprId, ExprId) = (Dag::truth(all), Dag::truth(!all));
        v.retain(|x| *x != unit);
        v.sort_unstable();
        v.dedup();
        let has = |x: &ExprId| v.binary_search(x).is_ok();
        let mut gone: BS<ExprId> = BS::new();
        for x in &v {
            match &self.nodes[*x] {
                Expr::Const(_) => return dead,
                Expr::Not(y) if has(y) => return dead,
                Expr::And(kids) | Expr::Or(kids) => {
                    if matches!(self.nodes[*x], Expr::And(_)) == all {
                        gone.extend(kids.iter().filter(|k| has(k)));
                    } else if kids.iter().any(has) {
                        gone.insert(*x);
                    }
                }
                _ => {}
            }
        }
        v.retain(|x| !gone.contains(x));
        match v.as_slice() {
            [] => unit,
            [one] => *one,
            _ => self.intern(if all { Expr::And(v) } else { Expr::Or(v) }),
        }
    }

    pub fn and(&mut self, v: Vec<ExprId>) -> ExprId {
        self.join(true, v)
    }

    pub fn or(&mut self, v: Vec<ExprId>) -> ExprId {
        self.join(false, v)
    }

    fn at_least(&mut self, need: usize, v: &[ExprId]) -> ExprId {
        if need <= 1 || need >= v.len() {
            return match need {
                0 => TRUE,
                _ if need > v.len() => FALSE,
                1 => self.or(v.to_vec()),
                _ => self.and(v.to_vec()),
            };
        }
        let mut row: Vec<ExprId> = vec![FALSE; need + 1];
        row[0] = TRUE;
        for x in v {
            for k in (1..=need).rev() {
                let one: ExprId = self.and(vec![*x, row[k - 1]]);
                row[k] = self.or(vec![row[k], one]);
            }
        }
        row[need]
    }

    fn unknown(&mut self) -> (usize, ExprId) {
        let v: usize = self.fresh;
        self.fresh += 1;
        (v, self.leaf(Leaf::Unknown(v)))
    }

    fn put(&mut self, root: ExprId, with: &HM<usize, ExprId>) -> ExprId {
        let hit = |g: &Dag, x: ExprId| g.vars[x].iter().any(|v| with.contains_key(v));
        if !hit(self, root) {
            return root;
        }
        let (mut seen, mut todo): (BS<ExprId>, Vec<ExprId>) = (BS::from([root]), vec![root]);
        while let Some(x) = todo.pop() {
            if let Expr::And(kids) | Expr::Or(kids) = &self.nodes[x] {
                todo.extend(kids.iter().copied().filter(|k| hit(self, *k) && seen.insert(*k)));
            }
        }
        let mut now: HM<ExprId, ExprId> = HM::new();
        for x in seen {
            let e: Expr = self.nodes[x].clone();
            let moved = |kids: Vec<ExprId>| kids.into_iter().map(|k| now.get(&k).copied().unwrap_or(k)).collect::<Vec<ExprId>>();
            let y: ExprId = match e {
                Expr::And(kids) => self.and(moved(kids)),
                Expr::Or(kids) => self.or(moved(kids)),
                Expr::Leaf(Leaf::Unknown(v)) => with.get(&v).copied().unwrap_or(x),
                _ => x,
            };
            now.insert(x, y);
        }
        now.get(&root).copied().unwrap_or(root)
    }

    fn solve(&mut self, mut eqs: BM<usize, ExprId>) -> HM<usize, ExprId> {
        let mut done: Vec<(usize, ExprId)> = Vec::new();
        while !eqs.is_empty() {
            let mut used: HM<usize, usize> = HM::new();
            for e in eqs.values() {
                for v in self.vars[*e].iter() {
                    *used.entry(*v).or_default() += 1;
                }
            }
            let cheap = eqs.iter().min_by_key(|(v, e)| (used.get(*v).copied().unwrap_or(0) * self.vars[**e].len() + self.levels[**e], **v)).map(|(v, e)| (*v, *e));
            let Some((v, e)) = cheap else { break };
            eqs.remove(&v);
            let own: ExprId = self.put(e, &HM::from([(v, FALSE)]));
            let with: HM<usize, ExprId> = HM::from([(v, own)]);
            for x in eqs.values_mut() {
                *x = self.put(*x, &with);
            }
            done.push((v, own));
        }
        let mut out: HM<usize, ExprId> = HM::new();
        for (v, e) in done.into_iter().rev() {
            let x: ExprId = self.put(e, &out);
            out.insert(v, x);
        }
        out
    }

    fn compact(&self, roots: &mut [&mut ExprId]) -> Res<Dag> {
        let mut seen: BS<ExprId> = roots.iter().map(|r| **r).collect();
        let mut todo: Vec<ExprId> = seen.iter().copied().collect();
        while let Some(x) = todo.pop() {
            match &self.nodes[x] {
                Expr::And(kids) | Expr::Or(kids) => todo.extend(kids.iter().copied().filter(|k| seen.insert(*k))),
                Expr::Not(k) if seen.insert(*k) => todo.push(*k),
                Expr::Leaf(Leaf::Unknown(_)) => return Err(E::Format("compass tracker: a place of the logic was left unsolved")),
                _ => {}
            }
        }
        let mut out: Dag = Dag::new();
        let mut now: BM<ExprId, ExprId> = BM::new();
        for x in seen {
            let y: ExprId = match &self.nodes[x] {
                Expr::Const(b) => Dag::truth(*b),
                Expr::Leaf(l) => out.leaf(l.clone()),
                Expr::Not(k) => out.not(now[k])?,
                Expr::And(kids) => out.and(kids.iter().map(|k| now[k]).collect()),
                Expr::Or(kids) => out.or(kids.iter().map(|k| now[k]).collect()),
            };
            now.insert(x, y);
        }
        for r in roots {
            **r = now[&**r];
        }
        Ok(out)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Region(RegionId),
    Time(RegionId, u8),
    Got(ItemId, u32),
}

struct Facts<'a> {
    d: &'a Data,
    w: &'a World,
    start: Vec<u32>,
    into: Vec<Vec<ExitId>>,
    from: HM<ItemId, Vec<LocId>>,
}

impl<'a> Facts<'a> {
    fn new(d: &'a Data, w: &'a World, place: &Placement) -> Facts<'a> {
        let mut start: Vec<u32> = vec![0; w.items.len()];
        for (i, n) in &w.start {
            start[*i] += n;
            if let Some((to, k)) = w.counts_as[*i] {
                start[to] += n * k;
            }
        }
        let mut into: Vec<Vec<ExitId>> = vec![Vec::new(); w.regions.len()];
        for (i, x) in w.exits.iter().enumerate() {
            into[x.to].push(i);
        }
        let mut from: HM<ItemId, Vec<LocId>> = HM::new();
        for (l, x) in w.locs.iter().enumerate() {
            if let Some(i) = x.event.or_else(|| place.get(l)) {
                from.entry(i).or_default().push(l);
            }
        }
        Facts { d, w, start, into, from }
    }
}

struct Build<'a> {
    f: &'a Facts<'a>,
    g: &'a mut Dag,
    age: Age,
    keys: BM<Key, ExprId>,
    todo: Vec<(Key, usize)>,
}

impl Build<'_> {
    fn key(&mut self, k: Key) -> ExprId {
        if let Some(e) = self.keys.get(&k) {
            return *e;
        }
        let (v, e): (usize, ExprId) = self.g.unknown();
        self.keys.insert(k, e);
        self.todo.push((k, v));
        e
    }

    fn atom(&mut self, a: &Atom) -> Res<ExprId> {
        Ok(match a {
            Atom::BoolFlag(n) => self.g.leaf(Leaf::BoolFlag(n.clone())),
            Atom::IntAtLeast(_, n) if *n <= 0 => TRUE,
            Atom::IntAtLeast(s, n) => self.g.leaf(Leaf::IntAtLeast(s.clone(), *n)),
            Atom::FixedSource(n, k) | Atom::LogicEvent(n, k) => {
                let i: ItemId = self.f.w.item(n).ok_or_else(|| E::Msg(format!("compass tracker: the logic does not know the item {n}")))?;
                self.key(Key::Got(i, *k))
            }
            Atom::Not(x) => {
                let y: ExprId = self.atom(x)?;
                self.g.not(y)?
            }
            Atom::AtLeast(n, v) => {
                let kids: Vec<ExprId> = v.iter().map(|x| self.atom(x)).collect::<Res<Vec<ExprId>>>()?;
                self.g.at_least(*n, &kids)
            }
        })
    }

    fn has(&mut self, i: ItemId, need: u32) -> Res<ExprId> {
        if self.f.start[i] >= need {
            return Ok(TRUE);
        }
        let a: Atom = atom(self.f.d, self.f.w, i, need)?;
        self.atom(&a)
    }

    fn each(&mut self, v: &[ItemId]) -> Res<Vec<ExprId>> {
        v.iter().map(|i| self.has(*i, 1)).collect()
    }

    fn every(&mut self, v: &[Node], r: RegionId, tod: u8) -> Res<Vec<ExprId>> {
        v.iter().map(|x| self.node(x, r, tod)).collect()
    }

    fn fixed(&self, n: &Node, r: RegionId, tod: u8) -> Option<Val> {
        let x: Rule = Rule::new(n.clone());
        (x.deps.is_empty() && !x.tod).then(|| value(n, &Ctx { cnt: &[], age: Some(self.age), tod, region: r, q: None }))
    }

    fn count(&mut self, op: Cmp, v: &[ItemId], n: i64) -> Res<ExprId> {
        let kids: Vec<ExprId> = self.each(v)?;
        let least = |g: &mut Dag, k: i64| g.at_least(usize::try_from(k).unwrap_or(0), &kids);
        let (low, high): (ExprId, ExprId) = (least(self.g, n), least(self.g, n.saturating_add(1)));
        match op {
            Cmp::Ge => Ok(low),
            Cmp::Gt => Ok(high),
            Cmp::Lt => self.g.not(low),
            Cmp::Le => self.g.not(high),
            Cmp::Eq | Cmp::Ne => {
                let under: ExprId = self.g.not(high)?;
                let same: ExprId = self.g.and(vec![low, under]);
                if op == Cmp::Eq { Ok(same) } else { self.g.not(same) }
            }
            Cmp::In | Cmp::NotIn => Err(E::Format("compass tracker: a logic rule looks for a count in a list")),
        }
    }

    fn node(&mut self, n: &Node, r: RegionId, tod: u8) -> Res<ExprId> {
        Ok(match n {
            Node::Const(v) => Dag::truth(v.truthy()),
            Node::AgeIs(a) => Dag::truth(*a == self.age),
            Node::Has(i, k) => self.has(*i, *k)?,
            Node::Any(v) => {
                let kids: Vec<ExprId> = self.each(v)?;
                self.g.or(kids)
            }
            Node::All(v) => {
                let kids: Vec<ExprId> = self.each(v)?;
                self.g.and(kids)
            }
            Node::Tod(f, _) if tod != 0 => Dag::truth(tod & f != 0),
            Node::Tod(f, skip) => {
                let kids: Vec<ExprId> = vec![self.node(skip, r, tod)?, self.key(Key::Time(r, *f))];
                self.g.or(kids)
            }
            Node::Not(x) => {
                let y: ExprId = self.node(x, r, tod)?;
                self.g.not(y)?
            }
            Node::And(v) => {
                let kids: Vec<ExprId> = self.every(v, r, tod)?;
                self.g.and(kids)
            }
            Node::Or(v) => {
                let kids: Vec<ExprId> = self.every(v, r, tod)?;
                self.g.or(kids)
            }
            _ => match self.fixed(n, r, tod) {
                Some(v) => Dag::truth(v.truthy()),
                None => self.mixed(n, r, tod)?,
            },
        })
    }

    fn mixed(&mut self, n: &Node, r: RegionId, tod: u8) -> Res<ExprId> {
        match n {
            Node::Distinct(v) => {
                let kids: Vec<ExprId> = self.each(v)?;
                Ok(self.g.or(kids))
            }
            Node::Cmp(op, a, b) => match (a.as_ref(), self.fixed(b, r, tod)) {
                (Node::Distinct(v), Some(Val::Int(k))) => self.count(*op, v, k),
                _ => Err(E::Msg(format!("compass tracker: a logic rule compares {a:?} with {b:?}"))),
            },
            Node::If(k, yes, no) => {
                let k: ExprId = self.node(k, r, tod)?;
                if k == TRUE || k == FALSE {
                    return self.node(if k == TRUE { yes } else { no }, r, tod);
                }
                let (a, b): (ExprId, ExprId) = (self.node(yes, r, tod)?, self.node(no, r, tod)?);
                let not: ExprId = self.g.not(k)?;
                let both: Vec<ExprId> = vec![self.g.and(vec![k, a]), self.g.and(vec![not, b])];
                Ok(self.g.or(both))
            }
            _ => Err(E::Msg(format!("compass tracker: the map cannot ask {n:?}"))),
        }
    }

    fn arrive(&mut self, r: RegionId, tod: u8) -> Res<ExprId> {
        let (f, w): (&Facts, &World) = (self.f, self.f.w);
        let mut ways: Vec<ExprId> = Vec::new();
        for x in f.into[r].iter().map(|x| &w.exits[*x]) {
            let forced: bool = x.from == w.root && w.regions[r].name == ROOT_EXITS;
            let rule: ExprId = if forced { TRUE } else { self.node(&x.rule.node, x.from, tod)? };
            if rule != FALSE {
                let here: ExprId = self.key(if tod == 0 { Key::Region(x.from) } else { Key::Time(x.from, tod) });
                ways.push(self.g.and(vec![here, rule]));
            }
        }
        Ok(self.g.or(ways))
    }

    fn take(&mut self, l: LocId) -> Res<ExprId> {
        let w: &World = self.f.w;
        let rule: ExprId = self.node(&w.locs[l].rule.node, w.locs[l].region, 0)?;
        if rule == FALSE {
            return Ok(FALSE);
        }
        let here: ExprId = self.key(Key::Region(w.locs[l].region));
        Ok(self.g.and(vec![here, rule]))
    }

    fn equation(&mut self, k: Key) -> Res<ExprId> {
        let (f, w): (&Facts, &World) = (self.f, self.f.w);
        match k {
            Key::Region(r) if r == w.root => Ok(TRUE),
            Key::Region(r) => self.arrive(r, 0),
            Key::Time(r, t) => {
                let here: ExprId = self.key(Key::Region(r));
                if w.regions[r].provides_time & t != 0 {
                    return Ok(here);
                }
                let way: ExprId = self.arrive(r, t)?;
                Ok(self.g.and(vec![here, way]))
            }
            Key::Got(i, need) => {
                let mut kids: Vec<ExprId> = Vec::new();
                for l in f.from.get(&i).into_iter().flatten() {
                    let can: ExprId = self.take(*l)?;
                    let did: ExprId = match shown_by(&w.items.names[i], &w.regions[w.locs[*l].region].name) {
                        Some(a) => self.atom(&a)?,
                        None => FALSE,
                    };
                    kids.push(self.g.or(vec![can, did]));
                }
                let left: u32 = need.saturating_sub(f.start[i]);
                Ok(self.g.at_least(left as usize, &kids))
            }
        }
    }

    fn ready(&mut self, checks: &[(LocId, ExprId)]) -> Res<ExprId> {
        let w: &World = self.f.w;
        let mut by: BM<RegionId, Vec<ExprId>> = BM::new();
        for (l, left) in checks {
            let r: RegionId = w.locs[*l].region;
            let rule: ExprId = self.node(&w.locs[*l].rule.node, r, 0)?;
            let one: ExprId = self.g.and(vec![*left, rule]);
            by.entry(r).or_default().push(one);
        }
        let mut out: Vec<ExprId> = Vec::new();
        for (r, v) in by {
            let any: ExprId = self.g.or(v);
            if any != FALSE {
                let here: ExprId = self.key(Key::Region(r));
                out.push(self.g.and(vec![here, any]));
            }
        }
        Ok(self.g.or(out))
    }
}

type Checks = BM<&'static str, Vec<(LocId, ExprId)>>;

fn ready_as(f: &Facts, g: &mut Dag, age: Age, checks: &Checks) -> Res<BM<&'static str, ExprId>> {
    let mut b: Build = Build { f, g, age, keys: BM::new(), todo: Vec::new() };
    let mut out: BM<&'static str, ExprId> = BM::new();
    for (pin, v) in checks {
        out.insert(*pin, b.ready(v)?);
    }
    let mut eqs: BM<usize, ExprId> = BM::new();
    while let Some((k, v)) = b.todo.pop() {
        eqs.insert(v, b.equation(k)?);
    }
    let known: HM<usize, ExprId> = g.solve(eqs);
    for e in out.values_mut() {
        *e = g.put(*e, &known);
    }
    Ok(out)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PinLogic {
    pub any_open: ExprId,
    pub any_ready: ExprId,
}

pub struct CompiledLogic {
    pub dag: Dag,
    pub pins: BM<&'static str, PinLogic>,
}

fn world(d: &Data, seed: &Sf) -> Res<(World, Placement)> {
    let mut s: St = seed.settings()?.settings;
    if s.text(no_logic::SETTING)? != no_logic::ON {
        return starts::rebuild(d, seed);
    }
    s.set(no_logic::SETTING, V::s(GLITCHLESS))?;
    let mut real: Sf = seed.clone();
    real.settings_string = s.encode()?;
    starts::rebuild(d, &real)
}

pub fn compile(data: &Data, owned: &Data, seed: &Sf, areas: &BM<&'static str, Vec<TrackedCheck>>) -> Res<CompiledLogic> {
    let (w, place): (World, Placement) = world(data, seed)?;
    let f: Facts = Facts::new(owned, &w, &place);
    let mut g: Dag = Dag::new();
    let mut checks: Checks = BM::new();
    for (pin, v) in areas {
        let mut row: Vec<(LocId, ExprId)> = Vec::with_capacity(v.len());
        for c in v {
            let l: LocId = w.loc(&c.loc).ok_or_else(|| E::Msg(format!("compass tracker: the logic does not know {}", c.loc)))?;
            let got: ExprId = g.leaf(Leaf::Flag(c.flag.clone()));
            row.push((l, g.not(got)?));
        }
        checks.insert(*pin, row);
    }
    let child: BM<&'static str, ExprId> = ready_as(&f, &mut g, Age::Child, &checks)?;
    let adult: BM<&'static str, ExprId> = ready_as(&f, &mut g, Age::Adult, &checks)?;
    let is_child: ExprId = match age_atom(Age::Child) {
        Atom::BoolFlag(n) => g.leaf(Leaf::BoolFlag(n)),
        a => return Err(E::Msg(format!("compass tracker: {a:?} does not show Link's age"))),
    };
    let is_adult: ExprId = g.not(is_child)?;
    let mut pins: BM<&'static str, PinLogic> = BM::new();
    for (pin, v) in &checks {
        let any_open: ExprId = g.or(v.iter().map(|x| x.1).collect());
        let now: Vec<ExprId> = vec![g.and(vec![is_child, child[pin]]), g.and(vec![is_adult, adult[pin]])];
        pins.insert(*pin, PinLogic { any_open, any_ready: g.or(now) });
    }
    let mut roots: Vec<&mut ExprId> = pins.values_mut().flat_map(|p| [&mut p.any_open, &mut p.any_ready]).collect();
    let dag: Dag = g.compact(&mut roots)?;
    Ok(CompiledLogic { dag, pins })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::compass_tracker::atoms::needs;
    use crate::compass_tracker::plan::tests::wide;
    use crate::compass_tracker::plan::{plan_areas, Input};
    use crate::enemy_rando::plan::Pick as Pk;
    use crate::rules::eval;
    use crate::search::Search;
    use crate::slice::generate::{generate, plan_picks, prepare, Prep};

    pub(crate) const CHILD: &str = "Sequence_IsChildhood";
    const STATES: usize = 400;

    #[derive(Clone, Default)]
    pub(crate) struct Save {
        pub(crate) on: BS<String>,
        pub(crate) num: BM<String, i32>,
    }

    impl Save {
        pub(crate) fn shows(&self, f: &CheckFlag) -> bool {
            match f {
                CheckFlag::Bool(n) => self.on.contains(n),
                CheckFlag::IntPositive(n) => self.num.get(n).is_some_and(|x| *x > 0),
                CheckFlag::Any(v) => v.iter().any(|x| self.shows(x)),
            }
        }

        fn atom(&self, a: &Atom) -> bool {
            match a {
                Atom::BoolFlag(n) => self.on.contains(n),
                Atom::IntAtLeast(n, k) => self.num.get(n).copied().unwrap_or(0) >= *k,
                Atom::Not(x) => !self.atom(x),
                Atom::AtLeast(n, v) => v.iter().filter(|x| self.atom(x)).count() >= *n,
                Atom::FixedSource(..) | Atom::LogicEvent(..) => panic!("{a:?}"),
            }
        }

        pub(crate) fn dag(&self, g: &Dag) -> Vec<bool> {
            let mut v: Vec<bool> = Vec::with_capacity(g.nodes.len());
            for e in &g.nodes {
                let b: bool = match e {
                    Expr::Const(b) => *b,
                    Expr::Leaf(Leaf::Flag(f)) => self.shows(f),
                    Expr::Leaf(Leaf::BoolFlag(n)) => self.on.contains(n),
                    Expr::Leaf(Leaf::IntAtLeast(n, k)) => self.num.get(n).copied().unwrap_or(0) >= *k,
                    Expr::Leaf(Leaf::Unknown(x)) => panic!("unknown {x}"),
                    Expr::Not(x) => !v[*x],
                    Expr::And(k) => k.iter().all(|x| v[*x]),
                    Expr::Or(k) => k.iter().any(|x| v[*x]),
                };
                v.push(b);
            }
            v
        }
    }

    struct Dice(u64);

    impl Dice {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }

        fn under(&mut self, percent: u64) -> bool {
            self.next() % 100 < percent
        }
    }

    pub(crate) struct Real {
        pub(crate) d: Data,
        pub(crate) seed: Sf,
        pub(crate) pr: Prep,
        w: World,
        place: Placement,
        pub(crate) areas: BM<&'static str, Vec<TrackedCheck>>,
        pub(crate) out: CompiledLogic,
    }

    pub(crate) fn real(sets: &[(&str, V)], seed: &str) -> Real {
        let d: Data = Data::load().unwrap();
        let mut s: St = St::default();
        for (k, v) in sets {
            s.set(k, v.clone()).unwrap();
        }
        let sf: Sf = generate(&s, seed).unwrap().seed_file;
        let pr: Prep = prepare(&d, &s, seed, &[]).unwrap();
        let picks: Vec<Pk> = plan_picks(&pr.p, seed, &[]).unwrap();
        let (w, place): (World, Placement) = world(&d, &sf).unwrap();
        let none: BS<String> = BS::new();
        let areas: BM<&'static str, Vec<TrackedCheck>> = plan_areas(&Input { d: pr.owned.as_ref().unwrap_or(&d), p: &pr.p, w: &w, seed: &sf, picks: &picks, untwinned: &none }).unwrap();
        let out: CompiledLogic = compile(&d, pr.owned.as_ref().unwrap_or(&d), &sf, &areas).unwrap();
        Real { d, seed: sf, pr, w, place, areas, out }
    }

    fn names(a: &Atom, on: &mut BS<String>, num: &mut BM<String, i32>) {
        match a {
            Atom::BoolFlag(n) => {
                on.insert(n.clone());
            }
            Atom::IntAtLeast(n, k) => {
                let x: &mut i32 = num.entry(n.clone()).or_default();
                *x = (*x).max(*k);
            }
            Atom::Not(x) => names(x, on, num),
            Atom::AtLeast(_, v) => v.iter().for_each(|x| names(x, on, num)),
            Atom::FixedSource(..) | Atom::LogicEvent(..) => {}
        }
    }

    pub(crate) fn spread(f:&CheckFlag, on: &mut BS<String>, num: &mut BM<String, i32>) {
        match f {
            CheckFlag::Bool(n) => {
                on.insert(n.clone());
            }
            CheckFlag::IntPositive(n) => {
                num.entry(n.clone()).or_insert(1);
            }
            CheckFlag::Any(v) => v.iter().for_each(|x| spread(x, on, num)),
        }
    }

    impl Real {
        fn atoms(&self) -> Vec<(ItemId, u32, Atom)> {
            let d: &Data = self.pr.owned.as_ref().unwrap_or(&self.d);
            needs(&self.w).unwrap().into_iter().map(|(i, k)| (i, k, atom(d, &self.w, i, k).unwrap())).collect()
        }

        fn sourced(&self) -> BS<ItemId> {
            self.atoms().into_iter().filter(|x| matches!(x.2, Atom::FixedSource(..) | Atom::LogicEvent(..))).map(|x| x.0).collect()
        }

        fn alone(&self, age: Age) -> World {
            let mut w: World = self.w.clone();
            let root: RegionId = w.root;
            let only = |r: &Rule, free: bool| Rule::new(Node::And(vec![Node::AgeIs(age), if free { Node::Const(Val::Bool(true)) } else { r.node.clone() }]));
            for x in w.exits.iter_mut().filter(|x| x.from == root) {
                x.rule = only(&x.rule, w.regions[x.to].name == ROOT_EXITS);
            }
            for l in w.locs.iter_mut().filter(|l| l.region == root) {
                l.rule = only(&l.rule, false);
            }
            w.reindex();
            w
        }

        fn searched<'a>(&self, w: &'a World, atoms: &[(ItemId, u32, Atom)], fixed: &Placement, save: &Save) -> Search<'a> {
            let mut s: Search<'a> = Search::new(w);
            let mut have: BM<ItemId, u32> = BM::new();
            for (i, k, a) in atoms {
                if !matches!(a, Atom::FixedSource(..) | Atom::LogicEvent(..)) && save.atom(a) {
                    let n: &mut u32 = have.entry(*i).or_default();
                    *n = (*n).max(*k);
                }
            }
            for (i, k) in have {
                let more: u32 = k.saturating_sub(s.cnt[i]);
                if more > 0 {
                    s.add(i, more);
                }
            }
            for (l, x) in w.locs.iter().enumerate() {
                let Some(i) = x.event.or_else(|| fixed.get(l)) else { continue };
                if shown_by(&w.items.names[i], &w.regions[x.region].name).is_some_and(|a| save.atom(&a)) {
                    s.visited[l] = true;
                    s.add(i, 1);
                }
            }
            s.settle(fixed, true);
            s
        }

        fn compare(&self, tag: &str) {
            let atoms: Vec<(ItemId, u32, Atom)> = self.atoms();
            let sourced: BS<ItemId> = self.sourced();
            let mut fixed: Placement = Placement::new(self.w.locs.len());
            for l in 0..self.w.locs.len() {
                if let Some(i) = self.place.get(l).filter(|i| sourced.contains(i)) {
                    fixed.put(l, i);
                }
            }
            let (mut on, mut num): (BS<String>, BM<String, i32>) = (BS::new(), BM::new());
            atoms.iter().for_each(|x| names(&x.2, &mut on, &mut num));
            for l in &self.w.locs {
                let shown: Option<Atom> = l.event.and_then(|i| shown_by(&self.w.items.names[i], &self.w.regions[l.region].name));
                shown.iter().for_each(|a| names(a, &mut on, &mut num));
            }
            let (mut got, mut got_num): (BS<String>, BM<String, i32>) = (BS::new(), BM::new());
            self.areas.values().flatten().for_each(|c| spread(&c.flag, &mut got, &mut got_num));
            let mut dice: Dice = Dice(0x9e37_79b9_7f4a_7c15);
            let (mut seen, mut gold, mut grey, mut clear): (usize, usize, usize, usize) = (0, 0, 0, 0);
            let mut bad: Vec<String> = Vec::new();
            for age in Age::BOTH {
                let w: World = self.alone(age);
                for n in 0..STATES {
                    let items: u64 = [0, 10, 30, 50, 70, 85, 95, 100][n % 8];
                    let taken: u64 = [0, 40, 90, 98, 100][n % 5];
                    let mut save: Save = Save::default();
                    for f in &on {
                        if dice.under(items) {
                            save.on.insert(f.clone());
                        }
                    }
                    for (f, top) in &num {
                        let v: i32 = if dice.under(items) { *top } else { (dice.next() % (*top as u64 + 1)) as i32 };
                        save.num.insert(f.clone(), v);
                    }
                    for f in &got {
                        if dice.under(taken) {
                            save.on.insert(f.clone());
                        }
                    }
                    for f in got_num.keys() {
                        save.num.insert(f.clone(), i32::from(dice.under(taken)));
                    }
                    save.on.remove(CHILD);
                    if age == Age::Child {
                        save.on.insert(CHILD.to_string());
                    }
                    let bits: Vec<bool> = save.dag(&self.out.dag);
                    let s: Search = self.searched(&w, &atoms, &fixed, &save);
                    for (pin, v) in &self.areas {
                        let left: Vec<LocId> = v.iter().filter(|c| !save.shows(&c.flag)).map(|c| w.loc(&c.loc).unwrap()).collect();
                        let can = |l: &LocId| {
                            let r: RegionId = w.locs[*l].region;
                            s.region_reached(r, Some(age)) && eval(&w.locs[*l].rule.node, &Ctx { cnt: &s.cnt, age: Some(age), tod: 0, region: r, q: Some(&s) })
                        };
                        let want: (bool, bool) = (!left.is_empty(), left.iter().any(can));
                        let p: PinLogic = self.out.pins[pin];
                        let is: (bool, bool) = (bits[p.any_open], bits[p.any_ready]);
                        seen += 1;
                        gold += usize::from(want.1);
                        grey += usize::from(want.0 && !want.1);
                        clear += usize::from(!want.0);
                        if is != want {
                            bad.push(format!("{} state {n} {pin}: {is:?}, not {want:?}", age.name()));
                        }
                    }
                }
            }
            let checks: usize = self.areas.values().map(Vec::len).sum();
            let links: usize = self.out.dag.nodes.iter().map(|e| if let Expr::And(k) | Expr::Or(k) = e { k.len() } else { usize::from(matches!(e, Expr::Not(_))) }).sum();
            println!("DAG {tag}: {} nodes, {links} links, {checks} checks, {} mismatches in {seen} (gold {gold}, grey {grey}, clear {clear})", self.out.dag.nodes.len(), bad.len());
            assert_eq!(self.out.pins.len(), 30);
            assert!(gold > 100 && grey > 100 && clear > 100, "{tag}: gold {gold}, grey {grey}, clear {clear}");
            assert!(bad.is_empty(), "{tag}: {} of {seen}: {:#?}", bad.len(), &bad[..bad.len().min(12)]);
        }

        fn look(&self, save: &Save, pin: &str) -> (bool, bool) {
            let bits: Vec<bool> = save.dag(&self.out.dag);
            let p: PinLogic = self.out.pins[pin];
            (bits[p.any_open], bits[p.any_ready])
        }

        pub(crate) fn rich(&self,child: bool, only: &str) -> (&'static str, Save) {
            let mut save: Save = Save::default();
            for e in &self.out.dag.nodes {
                match e {
                    Expr::Leaf(Leaf::BoolFlag(n)) => {
                        save.on.insert(n.clone());
                    }
                    Expr::Leaf(Leaf::IntAtLeast(n, k)) => {
                        let x: &mut i32 = save.num.entry(n.clone()).or_default();
                        *x = (*x).max(*k);
                    }
                    _ => {}
                }
            }
            save.on.remove(CHILD);
            if child {
                save.on.insert(CHILD.to_string());
            }
            let mut at: Option<&'static str> = None;
            for (pin, v) in &self.areas {
                for c in v {
                    if c.loc == only {
                        at = Some(pin);
                    } else {
                        spread(&c.flag, &mut save.on, &mut save.num);
                    }
                }
            }
            let pin: &'static str = at.unwrap_or_else(|| panic!("{only} is not tracked"));
            let own: &TrackedCheck = self.areas[pin].iter().find(|c| c.loc == only).unwrap();
            let (mut off, mut zero): (BS<String>, BM<String, i32>) = (BS::new(), BM::new());
            spread(&own.flag, &mut off, &mut zero);
            save.on.retain(|f| !off.contains(f));
            save.num.retain(|f, _| !zero.contains_key(f));
            (pin, save)
        }
    }

    pub(crate) fn l1() -> Vec<(&'static str, V)> {
        vec![(crate::enemy_insanity::plan::SETTING, V::s("all")), (crate::enemy_souls::SETTING, V::Bool(true)), ("shuffle_mapcompass", V::s("keysanity"))]
    }

    pub(crate) fn widest() -> Vec<(&'static str, V)> {
        let mut sets: Vec<(&str, V)> = wide();
        sets.push(("shuffle_shops", V::s("deals_8")));
        sets.push(("shuffle_chests", V::s("all")));
        sets
    }

    #[test]
    fn feat_l1_logic_matches_a_search_as_either_age() {
        real(&l1(), "COMPASSL1").compare("L1");
    }

    #[test]
    fn feat_grotto_shuffle_logic_matches_a_search_as_either_age() {
        let r: Real = real(&[(crate::grotto_shuffle::SETTING, V::Bool(true))], "COMPASSGROTTO");
        assert!(r.pr.grottos.is_some());
        r.compare("grotto");
    }

    #[test]
    fn feat_no_logic_seeds_show_the_real_logic_as_either_age() {
        let r: Real = real(&[(no_logic::SETTING, V::s(no_logic::ON))], "COMPASSNOLOGIC");
        assert!(r.w.locs.iter().filter(|l| !l.rule.always).count() > 100, "the rules are still open");
        let twin: World = no_logic::real_world(&r.d, &r.pr.p, r.pr.lay.as_ref(), "COMPASSNOLOGIC", &[], r.pr.gates.as_ref(), r.pr.spawn.as_ref()).unwrap();
        let rules = |w: &World| -> BM<String, String> {
            let exits = w.exits.iter().map(|x| (format!("{} > {}", w.regions[x.from].name, w.regions[x.to].name), format!("{:?}", x.rule.node)));
            w.locs.iter().map(|l| (format!("{} @ {}", l.name, w.regions[l.region].name), format!("{:?}", l.rule.node))).chain(exits).collect()
        };
        assert!(rules(&twin) == rules(&r.w), "not the world the lockout guard judges by");
        r.compare("no logic");
    }

    #[test]
    fn feat_no_logic_seeds_still_ask_for_enemy_souls() {
        let mut sets: Vec<(&str, V)> = l1();
        sets.push((no_logic::SETTING, V::s(no_logic::ON)));
        let r: Real = real(&sets, "COMPASSNOLOGIC");
        let souls: usize = r.out.dag.nodes.iter().filter(|e| matches!(e, Expr::Leaf(Leaf::BoolFlag(n)) if n.starts_with(crate::enemy_souls::souls::FLAG_PREFIX))).count();
        println!("COMPASS {souls} souls asked for with no logic");
        assert!(souls > 10, "{souls}");
        r.compare("no logic with souls");
    }

    #[test]
    fn feat_wide_sanity_logic_matches_a_search_as_either_age() {
        real(&widest(), "COMPASSWIDE").compare("wide");
    }

    #[test]
    fn feat_a_bomb_check_turns_gold_with_bombs_and_an_adult_check_only_as_an_adult() {
        let r: Real = real(&[("shuffle_chests", V::s("all"))], "COMPASSPLAIN");
        let (pin, mut save): (&str, Save) = r.rich(true, "Dodongos Cavern Lobby Bombable Chest");
        assert_eq!(r.look(&save, pin), (true, true), "with bombs");
        let bombs: Vec<String> = save.on.iter().filter(|f| f.starts_with("IsGet.") && (f.contains("Bomb") || f.contains("Hammer"))).cloned().collect();
        println!("COMPASS blast flags {bombs:?}");
        assert!(bombs.iter().any(|f| f.contains("BombBag")), "{bombs:?}");
        save.on.retain(|f| !bombs.contains(f));
        assert_eq!(r.look(&save, pin), (true, false), "without bombs");
        save.on.insert(bombs.iter().find(|f| f.contains("BombBag")).unwrap().clone());
        assert_eq!(r.look(&save, pin), (true, true), "with a bomb bag");
        let (pin, mut save): (&str, Save) = r.rich(false, "Forest Temple First Room Chest");
        assert_eq!(r.look(&save, pin), (true, true), "as an adult");
        save.on.insert(CHILD.to_string());
        assert_eq!(r.look(&save, pin), (true, false), "as a child");
        for c in r.areas.values().flatten() {
            spread(&c.flag, &mut save.on, &mut save.num);
        }
        for child in [true, false] {
            save.on.remove(CHILD);
            if child {
                save.on.insert(CHILD.to_string());
            }
            for pin in r.out.pins.keys() {
                assert_eq!(r.look(&save, pin), (false, false), "{pin}");
            }
        }
    }

    #[test]
    fn feat_loops_solve_to_the_smallest_answer_and_a_not_over_a_place_is_refused() {
        let mut g: Dag = Dag::new();
        let [a, b]: [ExprId; 2] = ["a", "b"].map(|n| g.leaf(Leaf::BoolFlag(n.to_string())));
        let ((x, ex), (y, ey)): ((usize, ExprId), (usize, ExprId)) = (g.unknown(), g.unknown());
        let left: ExprId = g.and(vec![ey, b]);
        let fx: ExprId = g.or(vec![a, left]);
        let known: HM<usize, ExprId> = g.solve(BM::from([(x, fx), (y, ex)]));
        assert_eq!((known[&x], known[&y]), (a, a));
        let idle: HM<usize, ExprId> = g.solve(BM::from([(x, ey), (y, ex)]));
        assert_eq!((idle[&x], idle[&y]), (FALSE, FALSE));
        assert!(g.not(ex).is_err());
    }

    #[test]
    fn feat_equal_and_redundant_parts_fold_into_one_node() {
        let mut g: Dag = Dag::new();
        let [a, b, c]: [ExprId; 3] = ["a", "b", "c"].map(|n| g.leaf(Leaf::BoolFlag(n.to_string())));
        let ab: ExprId = g.and(vec![a, b]);
        assert_eq!(g.and(vec![b, a, TRUE, a]), ab);
        assert_eq!(g.or(vec![a, ab]), a);
        let any: ExprId = g.or(vec![a, b]);
        assert_eq!(g.and(vec![a, any]), a);
        assert_eq!(g.and(vec![a, ab]), ab);
        assert_eq!((g.and(vec![a, FALSE]), g.or(vec![a, TRUE])), (FALSE, TRUE));
        let no: ExprId = g.not(a).unwrap();
        assert_eq!((g.not(no).unwrap(), g.and(vec![a, no]), g.or(vec![a, no])), (a, FALSE, TRUE));
        let two: ExprId = g.at_least(2, &[a, b, c]);
        for bits in 0..8usize {
            let on: BS<String> = ["a", "b", "c"].iter().enumerate().filter(|(i, _)| bits >> i & 1 == 1).map(|(_, n)| n.to_string()).collect();
            let save: Save = Save { on, num: BM::new() };
            assert_eq!(save.dag(&g)[two], bits.count_ones() >= 2, "{bits}");
        }
    }
}
