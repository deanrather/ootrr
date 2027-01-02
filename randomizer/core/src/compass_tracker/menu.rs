use std::collections::{BTreeSet as BS, HashMap as HM};

use crate::ainb::build::Spec;
use crate::ainb::graft::SIMULTANEOUS;
use crate::ainb::start::SET_FLAG;
use crate::ainb::{Ainb, Plug};
use crate::compass_tracker::layout::{CLEARED_ANIM, LOCKED_ANIM, READY_ANIM};
use crate::compass_tracker::logic::{CompiledLogic as Cl, Expr, ExprId, Leaf, PinLogic};
use crate::compass_tracker::pins::Job;
use crate::compass_tracker::plan::CheckFlag as Cf;
use crate::dungeon_grant::Kind as Dk;
use crate::error::{Error as E, Res};
use crate::flair::gameover::{check_and_write, str_val};
use crate::map_tracker::menu::{add_gate, add_visit_member, add_visit_struct, open_spot, EITHER_NODE, MEMBER_NODE, SCREEN, STOP_NODE, STRUCT_NODE, VISIT, WORLD_PART};
use crate::map_tracker::{visits_of, PINS};
use crate::progressive_compasses::{folder_group, of_group};
use crate::slice::dungeon_items::MAP_DUNGEONS;

pub const BOOL_NODE: &str = "SeqQueryGetNonStructGameDataBool";
pub const INT_NODE: &str = "SeqQueryGetNonStructGameDataInt";
pub const TEXT_NODE: &str = "SeqQueryGetNonStructGameDataString64";
pub const HASH_NODE: &str = "SeqQueryCalcStringHashMurMur3";
pub const SAME_NODE: &str = "SeqQueryIsEqualU32";
pub const LESS_NODE: &str = "SeqQueryMathLessS32";
pub const BOTH_NODE: &str = "SeqQueryLogicalConjunction";
pub const NOT_NODE: &str = "SeqQueryInvertBool";
pub const BANC: &str = "Sequence_CurrentBanc";
pub const ANIMS: [&str; 3] = [READY_ANIM.0, LOCKED_ANIM.0, CLEARED_ANIM.0];
const HASH_CLASS: &str = "const u32";
const S32: usize = 0;
const BOOL: usize = 1;
const F32: usize = 2;
const STR: usize = 3;
const STR_LINKS: usize = 4;
const S32_LINKS: usize = 5;
const JOBS_PER_NODE: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sig {
    Is(bool),
    At(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Op {
    And,
    Or,
}

pub(super) struct Net {
    pub(super) a: Ainb,
    visits: Option<usize>,
    reads: HM<(&'static str, String), usize>,
    less: HM<(String, i32), usize>,
    joins: HM<(Op, usize, usize), usize>,
    nots: HM<usize, usize>,
    levels: HM<usize, usize>,
}

fn none() -> Vec<u8> {
    (-1i32).to_le_bytes().to_vec()
}

fn on(v: bool) -> Vec<u8> {
    u32::from(v).to_le_bytes().to_vec()
}

fn regroup(a: &mut Ainb, el: usize, to: usize) -> Res<()> {
    let link: Plug = a.params[el].remove_plug(0, 0)?;
    a.params[el].add_plug(to, 0, link)
}

fn hand_back(a: &mut Ainb, reader: usize, out: &str) -> Res<()> {
    let b: u32 = a.pool.add(out);
    while !a.params[reader].group(0).is_empty() {
        let from: usize = a.params[reader].remove_plug(0, 0)?.a as usize;
        let at: usize = a.params[from].group(0).len();
        a.params[from].add_plug(0, at, Plug { a: reader as u32, b, extra: Vec::new() })?;
    }
    Ok(())
}

impl Net {
    pub(super) fn new(a: Ainb) -> Net {
        let live = |i: usize| a.prop_bool(i, "OutputOnlyOnEnter") == Some(false);
        let visits: Option<usize> = a.find_els(STRUCT_NODE).into_iter().find(|&i| live(i) && a.in_str(i, "GameDataFullName") == Some(VISIT));
        let mut reads: HM<(&'static str, String), usize> = HM::new();
        for (node, input) in [(BOOL_NODE, "GameDataFullName"), (INT_NODE, "GameDataFullName"), (MEMBER_NODE, "GameDataName")] {
            for i in a.find_els(node).into_iter().filter(|&i| live(i)) {
                let own: bool = node != MEMBER_NODE || visits.is_some_and(|v| a.slots(i)[1].iter().any(|s| s.name == "ParentStruct" && s.src == v as i16));
                if let Some(n) = a.in_str(i, input).filter(|_| own) {
                    reads.entry((node, n.to_string())).or_insert(i);
                }
            }
        }
        Net { a, visits, reads, less: HM::new(), joins: HM::new(), nots: HM::new(), levels: HM::new() }
    }

    pub(super) fn seed(&self) -> String {
        format!("ootrr-compass#{}", self.a.els.len())
    }

    pub(super) fn add(&mut self, s: &Spec) -> Res<usize> {
        if self.a.els.len() >= i16::MAX as usize {
            return Err(E::Format("compass tracker: the map graph has too many nodes to link"));
        }
        self.a.add_node(s)
    }

    fn known(&mut self, node: &'static str, name: &str) -> Res<Option<usize>> {
        let Some(i): Option<usize> = self.reads.get(&(node, name.to_string())).copied() else { return Ok(None) };
        self.a.read_out(i, if node == INT_NODE { S32 } else { BOOL }, "Value")?;
        Ok(Some(i))
    }

    pub(super) fn flag(&mut self, name: &str) -> Res<Sig> {
        if let Some(i) = self.known(BOOL_NODE, name)? {
            return Ok(Sig::At(i));
        }
        let (seed, full): (String, Vec<u8>) = (self.seed(), str_val(&mut self.a, name));
        let i: usize = self.add(&Spec::query(BOOL_NODE, &seed).idle(S32, "GameDataIndex", none()).idle(BOOL, "IsDirect", on(false)).constant(STR, "GameDataFullName", full).out(BOOL, "Value"))?;
        self.reads.insert((BOOL_NODE, name.to_string()), i);
        Ok(Sig::At(i))
    }

    fn visit(&mut self, member: &str) -> Res<Sig> {
        if let Some(i) = self.known(MEMBER_NODE, member)? {
            return Ok(Sig::At(i));
        }
        let visits: usize = match self.visits {
            Some(i) => i,
            None => add_visit_struct(&mut self.a)?,
        };
        self.visits = Some(visits);
        let seed: String = self.seed();
        let i: usize = add_visit_member(&mut self.a, visits, member, &seed)?;
        self.reads.insert((MEMBER_NODE, member.to_string()), i);
        Ok(Sig::At(i))
    }

    fn at_least(&mut self, name: &str, n: i32) -> Res<Sig> {
        if let Some(i) = self.less.get(&(name.to_string(), n)).copied() {
            return self.not(Sig::At(i));
        }
        let get: usize = match self.known(INT_NODE, name)? {
            Some(i) => i,
            None => {
                let (seed, full): (String, Vec<u8>) = (self.seed(), str_val(&mut self.a, name));
                self.add(&Spec::query(INT_NODE, &seed).idle(S32, "GameDataIndex", none()).constant(BOOL, "IsDirect", on(true)).constant(STR, "GameDataFullName", full).out(S32, "Value"))?
            }
        };
        self.reads.insert((INT_NODE, name.to_string()), get);
        let seed: String = self.seed();
        let less: usize = self.add(&Spec::query(LESS_NODE, &seed).linked(S32, "S32", get, 0).constant(S32, "S32Base", n.to_le_bytes().to_vec()).out(BOOL, "Bool"))?;
        regroup(&mut self.a, less, S32_LINKS)?;
        self.less.insert((name.to_string(), n), less);
        self.not(Sig::At(less))
    }

    pub(super) fn not(&mut self, x: Sig) -> Res<Sig> {
        let from: usize = match x {
            Sig::Is(v) => return Ok(Sig::Is(!v)),
            Sig::At(i) => i,
        };
        if let Some(i) = self.nots.get(&from) {
            return Ok(Sig::At(*i));
        }
        let seed: String = self.seed();
        let i: usize = self.add(&Spec::query(NOT_NODE, &seed).linked(BOOL, "Bool", from, 0).out(BOOL, "Bool"))?;
        self.nots.insert(from, i);
        self.nots.insert(i, from);
        self.levels.insert(i, 1 + self.level(from));
        Ok(Sig::At(i))
    }

    pub(super) fn join(&mut self, op: Op, x: Sig, y: Sig) -> Res<Sig> {
        let neutral: bool = op == Op::And;
        let (p, q): (usize, usize) = match (x, y) {
            (Sig::Is(v), o) | (o, Sig::Is(v)) => return Ok(if v == neutral { o } else { Sig::Is(!neutral) }),
            (Sig::At(p), Sig::At(q)) => (p.min(q), p.max(q)),
        };
        if p == q {
            return Ok(x);
        }
        if self.nots.get(&p) == Some(&q) {
            return Ok(Sig::Is(!neutral));
        }
        if let Some(i) = self.joins.get(&(op, p, q)) {
            return Ok(Sig::At(*i));
        }
        let (seed, node): (String, &str) = (self.seed(), if neutral { BOTH_NODE } else { EITHER_NODE });
        let i: usize = self.add(&Spec::query(node, &seed).linked(BOOL, "ValueA", p, 0).linked(BOOL, "ValueB", q, 0).out(BOOL, "Result"))?;
        self.joins.insert((op, p, q), i);
        self.levels.insert(i, 1 + self.level(p).max(self.level(q)));
        Ok(Sig::At(i))
    }

    fn level(&self, i: usize) -> usize {
        self.levels.get(&i).copied().unwrap_or(0)
    }

    pub(super) fn fold(&mut self, op: Op, v: Vec<Sig>) -> Res<Sig> {
        let mut known: Sig = Sig::Is(op == Op::And);
        let mut left: BS<(usize, usize)> = BS::new();
        for s in v {
            match s {
                Sig::Is(_) => known = self.join(op, known, s)?,
                Sig::At(i) => {
                    left.insert((self.level(i), i));
                }
            }
        }
        while let Some((_, x)) = left.pop_first() {
            let Some((_, y)) = left.pop_first() else { return self.join(op, known, Sig::At(x)) };
            match self.join(op, Sig::At(x), Sig::At(y))? {
                Sig::At(i) => {
                    left.insert((self.level(i), i));
                }
                s => return Ok(s),
            }
        }
        Ok(known)
    }

    fn collected(&mut self, f: &Cf) -> Res<Sig> {
        match f {
            Cf::Bool(n) => self.flag(n),
            Cf::IntPositive(n) => self.at_least(n, 1),
            Cf::Any(v) => {
                let all: Vec<Sig> = v.iter().map(|x| self.collected(x)).collect::<Res<Vec<Sig>>>()?;
                self.fold(Op::Or, all)
            }
        }
    }

    fn emit(&mut self, l: &Cl) -> Res<Vec<Sig>> {
        let nodes: &[Expr] = l.dag.nodes();
        let mut used: Vec<bool> = vec![false; nodes.len()];
        l.pins.values().flat_map(|p| [p.any_open, p.any_ready]).for_each(|x| used[x] = true);
        for (i, e) in nodes.iter().enumerate().rev() {
            match e {
                Expr::Not(k) if used[i] => used[*k] = true,
                Expr::And(v) | Expr::Or(v) if used[i] => v.iter().for_each(|k| used[*k] = true),
                _ => {}
            }
        }
        let mut out: Vec<Sig> = vec![Sig::Is(false); nodes.len()];
        for (i, e) in nodes.iter().enumerate().filter(|(i, _)| used[*i]) {
            let kids = |v: &[ExprId]| v.iter().map(|k| out[*k]).collect::<Vec<Sig>>();
            out[i] = match e {
                Expr::Const(b) => Sig::Is(*b),
                Expr::Leaf(Leaf::Flag(f)) => self.collected(f)?,
                Expr::Leaf(Leaf::BoolFlag(n)) => self.flag(n)?,
                Expr::Leaf(Leaf::IntAtLeast(n, k)) => self.at_least(n, *k)?,
                Expr::Leaf(Leaf::Unknown(_)) => return Err(E::Format("compass tracker: a place of the logic was left unsolved")),
                Expr::Not(k) => self.not(out[*k])?,
                Expr::And(v) => self.fold(Op::And, kids(v))?,
                Expr::Or(v) => self.fold(Op::Or, kids(v))?,
            };
        }
        Ok(out)
    }

    fn shown(&mut self, pin: &str, open: Sig, ready: Sig) -> Res<[Sig; 3]> {
        let own: Sig = self.flag(&compass_flag(pin)?)?;
        let seen: Vec<Sig> = visits_of(pin)?.iter().map(|m| self.visit(m)).collect::<Res<Vec<Sig>>>()?;
        let visited: Sig = self.fold(Op::Or, seen)?;
        let unlocked: Sig = self.join(Op::And, own, visited)?;
        let (done, stuck): (Sig, Sig) = (self.not(open)?, self.not(ready)?);
        let locked: Sig = self.join(Op::And, open, stuck)?;
        Ok([self.join(Op::And, unlocked, ready)?, self.join(Op::And, unlocked, locked)?, self.join(Op::And, unlocked, done)?])
    }

    pub(super) fn banc(&mut self) -> Res<usize> {
        let (seed, full): (String, Vec<u8>) = (self.seed(), str_val(&mut self.a, BANC));
        let get: usize = self.add(&Spec::query(TEXT_NODE, &seed).constant(S32, "GameDataIndex", none()).idle(BOOL, "IsDirect", on(false)).constant(STR, "GameDataFullName", full).out(STR, "Value"))?;
        let seed: String = self.seed();
        let hash: usize = self.add(&hash_spec(&seed).linked(STR, "String", get, 0).out_ptr("MurMur3Hash", HASH_CLASS))?;
        regroup(&mut self.a, hash, STR_LINKS)?;
        Ok(hash)
    }

    pub(super) fn inside(&mut self, banc: usize, scene: &str) -> Res<Sig> {
        let (seed, name): (String, Vec<u8>) = (self.seed(), str_val(&mut self.a, scene));
        let want: usize = self.add(&hash_spec(&seed).constant(STR, "String", name).out_ptr("MurMur3Hash", HASH_CLASS))?;
        let seed: String = self.seed();
        let same: usize = self.add(&Spec::query(SAME_NODE, &seed).linked_ptr("ValueA", HASH_CLASS, banc).linked_ptr("ValueB", HASH_CLASS, want).out(BOOL, "IsEqual"))?;
        hand_back(&mut self.a, same, "MurMur3Hash")?;
        Ok(Sig::At(same))
    }

    pub(super) fn stop(&mut self, anim: &str, shown: bool) -> Res<usize> {
        let (seed, anim, screen): (String, Vec<u8>, Vec<u8>) = (self.seed(), str_val(&mut self.a, anim), str_val(&mut self.a, SCREEN));
        let s: Spec = Spec::node(STOP_NODE, &seed).prop(BOOL, "ExecuteEveryFrame", on(false));
        let s: Spec = if shown { s.constant(F32, "Frame", 1.0f32.to_le_bytes().to_vec()) } else { s.idle(F32, "Frame", 0.0f32.to_le_bytes().to_vec()) };
        self.add(&s.constant(STR, "AnimationName", anim).constant(STR, "ScreenName", screen))
    }

    fn write(&mut self, name: &str, v: bool) -> Res<usize> {
        let (seed, full): (String, Vec<u8>) = (self.seed(), str_val(&mut self.a, name));
        self.add(&Spec::node(SET_FLAG, &seed).prop(BOOL, "ExecuteEveryFrame", on(false)).idle(S32, "GameDataIndex", none()).constant(BOOL, "Value", on(v)).constant(STR, "GameDataFullName", full))
    }

    pub(super) fn job(&mut self, job: Job) -> Res<usize> {
        let got: Sig = self.collected(&job.pin().flag)?;
        let mut need: Vec<Sig> = vec![self.not(got)?];
        for f in job.needs() {
            need.push(self.flag(f)?);
        }
        let (open, name, set): (Sig, String, bool) = (self.fold(Op::And, need)?, job.name(), job.when_open());
        let input: usize = match open {
            Sig::Is(v) => return self.write(&name, v == set),
            Sig::At(i) => i,
        };
        let (yes, no): (usize, usize) = (self.write(&name, set)?, self.write(&name, !set)?);
        let seed: String = self.seed();
        add_gate(&mut self.a, &seed, input, yes, no)
    }

    pub(super) fn together(&mut self, kids: &[usize]) -> Res<usize> {
        let seed: String = self.seed();
        let all: Spec = Spec::composite(SIMULTANEOUS, &seed).prop(S32, "EndPolicy", vec![0; 4]).prop(S32, "ResultPolicy", vec![0; 4]);
        self.add(&kids.iter().fold(all, |s, k| s.kid(*k, "")))
    }

    pub(super) fn drive(&mut self, anim: &str, when: Sig) -> Res<usize> {
        let input: usize = match when {
            Sig::Is(v) => return self.stop(anim, v),
            Sig::At(i) => i,
        };
        let (yes, no): (usize, usize) = (self.stop(anim, true)?, self.stop(anim, false)?);
        let seed: String = self.seed();
        add_gate(&mut self.a, &seed, input, yes, no)
    }
}

fn hash_spec(seed: &str) -> Spec<'_> {
    let mut s: Spec = Spec::query(HASH_NODE, seed);
    s.props.insert(0, (BOOL, "IsCalcHashOnInit", on(false)));
    s
}

fn folder(pin: &str) -> Res<&'static str> {
    visits_of(pin)?.first().copied().ok_or(E::Format("compass tracker: a pin has no visited flag"))
}

pub fn dungeon_of(pin: &str) -> Res<Option<&'static str>> {
    let at: &str = folder(pin)?;
    Ok(MAP_DUNGEONS.iter().find(|d| **d == at).copied())
}

pub fn area_flag(folder: &str, map: bool) -> Res<String> {
    let kind: Dk = if map { Dk::Map } else { Dk::Compass };
    if MAP_DUNGEONS.contains(&folder) {
        return Ok(crate::dungeon_credit::flag(folder, kind.member()));
    }
    folder_group(folder).and_then(|g| of_group(g, map)).map(|a| a.flag.to_string()).ok_or_else(|| E::Msg(format!("compass tracker: no {kind:?} covers {folder}")))
}

pub fn compass_flag(pin: &str) -> Res<String> {
    area_flag(folder(pin)?, false)
}

pub fn map_flag(pin: &str) -> Res<String> {
    area_flag(folder(pin)?, true)
}

pub fn anim_path(pin: &str, anim: &str) -> String {
    format!("{WORLD_PART}/{pin}/{anim}")
}

pub fn patch(raw: &[u8], logic: &Cl, jobs: &[Job]) -> Res<Vec<u8>> {
    let a: Ainb = Ainb::parse(raw)?;
    if a.find_els(STOP_NODE).into_iter().any(|i| a.in_str(i, "ScreenName") == Some(SCREEN) && a.in_str(i, "AnimationName") == Some(ANIMS[0])) {
        return Ok(raw.to_vec());
    }
    let (root, at): (usize, usize) = open_spot(&a)?;
    let mut n: Net = Net::new(a);
    let mut gates: Vec<usize> = Vec::new();
    let mut here: [Vec<Sig>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let banc: usize = n.banc()?;
    let sigs: Vec<Sig> = n.emit(logic)?;
    for (_, pin) in PINS {
        let own: &PinLogic = logic.pins.get(pin).ok_or_else(|| E::Msg(format!("compass tracker: {pin} has no compiled logic")))?;
        let shown: [Sig; 3] = n.shown(pin, sigs[own.any_open], sigs[own.any_ready])?;
        for (anim, when) in ANIMS.into_iter().zip(shown) {
            gates.push(n.drive(&anim_path(pin, anim), when)?);
        }
        if let Some(d) = dungeon_of(pin)? {
            let inside: Sig = n.inside(banc, d)?;
            for (all, when) in here.iter_mut().zip(shown) {
                all.push(n.join(Op::And, inside, when)?);
            }
        }
    }
    for (anim, all) in ANIMS.into_iter().zip(here) {
        let when: Sig = n.fold(Op::Or, all)?;
        gates.push(n.drive(anim, when)?);
    }
    for some in jobs.chunks(JOBS_PER_NODE) {
        let kids: Vec<usize> = some.iter().map(|j| n.job(*j)).collect::<Res<Vec<usize>>>()?;
        gates.push(n.together(&kids)?);
    }
    let mut a: Ainb = n.a;
    let b: u32 = a.pool.add("");
    for (i, gate) in gates.into_iter().enumerate() {
        a.params[root].add_plug(2, at + i, Plug { a: gate as u32, b, extra: Vec::new() })?;
    }
    check_and_write(&a, "compass badges")
}

#[cfg(test)]
pub(super) mod tests {
    use std::collections::BTreeMap as BM;
    use std::path::PathBuf as PB;

    use super::*;
    use crate::ainb::audit;
    use crate::ainb::build::Slot;
    use crate::ap::watch::MAIN;
    use crate::byml::{Byml, Node};
    use crate::compass_tracker::logic::tests::{l1, real, spread, widest, Real, Save, CHILD};
    use crate::compass_tracker::logic::Dag;
    use crate::compass_tracker::minimap::{menu_show, HUDS, PRO_NODE};
    use crate::compass_tracker::pins::tests::opens;
    use crate::flair::gameover::MASTER_NODE;
    use crate::map_tracker::menu::{BOOL_SELECTOR, MAP_AINB, OPEN_NODE};
    use crate::map_tracker::Badge;
    use crate::rng::Rng;
    use crate::romfs::Romfs;
    use crate::rsizetable::{self, Rst};
    use crate::settings::model::Value as V;
    use crate::staging::{grow_out, Out};

    #[derive(Default)]
    pub(crate) struct State {
        pub(crate) save: Save,
        seen: BS<String>,
        pub(crate) scene: String,
        pub(crate) modes: BS<&'static str>,
    }

    pub(crate) fn romfs() -> Option<Romfs> {
        let p: PB = ootrr_game::test_romfs::path();
        if !p.join("Pack/ZsDic.pack.zs").is_file() {
            eprintln!("skipped: no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return None;
        }
        Some(Romfs::open(&p).unwrap())
    }

    fn heaviest() -> Vec<(&'static str, V)> {
        let mut sets: Vec<(&str, V)> = widest();
        sets.push((crate::difficulty::RANDOMIZER, V::s("random")));
        sets.push((crate::enemy_souls::SETTING, V::Bool(true)));
        sets.push((crate::boss_souls::SETTING, V::s("dungeons")));
        sets.push((crate::gold_souls::SETTING, V::s(crate::gold_souls::ONE)));
        sets.push((crate::grotto_shuffle::SETTING, V::Bool(true)));
        sets
    }

    fn small() -> Cl {
        let mut g: Dag = Dag::new();
        let flag = |n: &str| Cf::Bool(n.to_string());
        let count = |n: &str| Cf::IntPositive(n.to_string());
        let left = |g: &mut Dag, f: Cf| -> ExprId {
            let got: ExprId = g.leaf(Leaf::Flag(f));
            g.not(got).unwrap()
        };
        let [a, b, c]: [ExprId; 3] = [flag("A"), Cf::Any(vec![flag("B"), count("N")]), count("N")].map(|f| left(&mut g, f));
        let [one, two]: [ExprId; 2] = ["Soul1", "Soul2"].map(|n| g.leaf(Leaf::BoolFlag(n.to_string())));
        let [keys, more]: [ExprId; 2] = [2, 3].map(|n| g.leaf(Leaf::IntAtLeast("K".to_string(), n)));
        let both: ExprId = g.and(vec![b, one, two]);
        let first: ExprId = g.and(vec![a, one]);
        let second: ExprId = g.and(vec![a, two, keys]);
        let third: ExprId = g.and(vec![c, more]);
        let mut pins: BM<&'static str, PinLogic> = PINS.iter().map(|(_, p)| (*p, PinLogic { any_open: Dag::truth(false), any_ready: Dag::truth(false) })).collect();
        pins.insert("Pa_Well_00", PinLogic { any_open: g.or(vec![a, b]), any_ready: g.or(vec![first, both]) });
        pins.insert("Pa_Market_00", PinLogic { any_open: g.or(vec![a, c]), any_ready: g.or(vec![second, third]) });
        Cl { dag: g, pins }
    }

    fn hinted(raw: &[u8]) -> Vec<u8> {
        let pins: BM<&'static str, Badge> = PINS.iter().enumerate().map(|(i, (_, p))| (*p, if i % 2 == 0 { Badge::Hero } else { Badge::Fool })).collect();
        crate::map_tracker::menu::patch(raw, &pins).unwrap()
    }

    pub(crate) fn slot<'a>(a: &'a Ainb, i: usize, name: &str) -> Slot<'a> {
        a.slots(i).into_iter().nth(1).unwrap().into_iter().find(|s| s.name == name).unwrap()
    }

    pub(crate) fn src(a: &Ainb, i: usize, name: &str) -> usize {
        usize::try_from(slot(a, i, name).src).unwrap()
    }

    fn word(a: &Ainb, i: usize, st: &State) -> String {
        let from: i16 = slot(a, i, "String").src;
        if from >= 0 {
            assert_eq!(a.in_str(from as usize, "GameDataFullName"), Some(BANC));
            return st.scene.clone();
        }
        a.in_str(i, "String").unwrap().to_string()
    }

    pub(crate) fn value(a: &Ainb, i: usize, st: &State, memo: &mut BM<usize, bool>) -> bool {
        if let Some(v) = memo.get(&i) {
            return *v;
        }
        let v: bool = match a.el_name(i) {
            BOOL_NODE => st.save.on.contains(a.in_str(i, "GameDataFullName").unwrap()),
            MEMBER_NODE => st.seen.contains(a.in_str(i, "GameDataName").unwrap()),
            LESS_NODE => {
                let n: &str = a.in_str(src(a, i, "S32"), "GameDataFullName").unwrap();
                st.save.num.get(n).copied().unwrap_or(0) < a.in_s32(i, "S32Base").unwrap()
            }
            SAME_NODE => word(a, src(a, i, "ValueA"), st) == word(a, src(a, i, "ValueB"), st),
            NOT_NODE => !value(a, src(a, i, "Bool"), st, memo),
            BOTH_NODE => value(a, src(a, i, "ValueA"), st, memo) & value(a, src(a, i, "ValueB"), st, memo),
            EITHER_NODE => value(a, src(a, i, "ValueA"), st, memo) | value(a, src(a, i, "ValueB"), st, memo),
            PRO_NODE | MASTER_NODE => st.modes.contains(a.el_name(i)),
            n => panic!("{n} does not answer yes or no"),
        };
        memo.insert(i, v);
        v
    }

    fn frames(a: &Ainb, st: &State) -> BM<String, f32> {
        let root: usize = a.parent_of(a.find_els(OPEN_NODE)[0]).unwrap().0;
        let mut memo: BM<usize, bool> = BM::new();
        let mut out: BM<String, f32> = BM::new();
        for g in a.params[root].group(2) {
            let mut at: usize = g.a as usize;
            if a.el_type(at) == BOOL_SELECTOR {
                let kids: Vec<(&str, usize)> = a.params[at].group(2).iter().map(|k| (a.s(k.b), k.a as usize)).collect();
                let [("True", yes), ("False", no)] = kids[..] else { panic!("{kids:?}") };
                if a.el_name(yes) != STOP_NODE || a.el_name(no) != STOP_NODE || !a.in_str(yes, "AnimationName").is_some_and(ours) {
                    continue;
                }
                assert_eq!(a.in_str(yes, "AnimationName"), a.in_str(no, "AnimationName"));
                at = if value(a, src(a, at, "Input"), st, &mut memo) { yes } else { no };
            }
            let Some(anim) = a.in_str(at, "AnimationName").filter(|n| ours(n)) else { continue };
            assert_eq!((a.el_name(at), a.in_str(at, "ScreenName")), (STOP_NODE, Some("MapMenu_00")));
            let f: Slot = slot(a, at, "Frame");
            assert_eq!(f.src, -1);
            assert!(out.insert(anim.to_string(), f32::from_le_bytes(f.val.try_into().unwrap())).is_none(), "{anim} is set twice");
        }
        out
    }

    fn ours(anim: &str) -> bool {
        ANIMS.iter().any(|x| anim.ends_with(x))
    }

    fn wanted(l: &Cl, st: &State) -> (BM<String, f32>, BM<&'static str, usize>) {
        let mut out: BM<String, f32> = ANIMS.iter().map(|x| (x.to_string(), 0.0)).collect();
        let mut tally: BM<&'static str, usize> = BM::new();
        let bits: Vec<bool> = st.save.dag(&l.dag);
        for (pin, p) in &l.pins {
            let unlocked: bool = st.save.on.contains(&compass_flag(pin).unwrap()) && visits_of(pin).unwrap().iter().any(|m| st.seen.contains(*m));
            let show: Option<usize> = match (unlocked, !bits[p.any_open], bits[p.any_ready]) {
                (false, _, _) => None,
                (_, true, _) => Some(2),
                (_, _, true) => Some(0),
                _ => Some(1),
            };
            *tally.entry(show.map_or("hidden", |i| ANIMS[i])).or_default() += 1;
            for (i, x) in ANIMS.iter().enumerate() {
                let f: f32 = if show == Some(i) { 1.0 } else { 0.0 };
                out.insert(format!("Pa_WorldMap_00/{pin}/{x}"), f);
                if dungeon_of(pin).unwrap() == Some(st.scene.as_str()) {
                    out.insert(x.to_string(), f);
                }
            }
        }
        (out, tally)
    }

    pub(crate) fn roll(l: &Cl, r: &mut Rng) -> State {
        let mut st: State = State { scene: "HyruleField".to_string(), ..State::default() };
        if r.below(4) > 0 {
            st.scene = MAP_DUNGEONS[r.below(10) as usize].to_string();
        }
        let (items, taken): (u64, u64) = ([0, 30, 60, 90, 100][r.below(5) as usize], [0, 50, 95, 99, 100][r.below(5) as usize]);
        for e in l.dag.nodes() {
            match e {
                Expr::Leaf(Leaf::Flag(f)) if r.below(100) < taken => spread(f, &mut st.save.on, &mut st.save.num),
                Expr::Leaf(Leaf::BoolFlag(n)) if r.below(100) < items => {
                    st.save.on.insert(n.clone());
                }
                Expr::Leaf(Leaf::IntAtLeast(n, k)) if r.below(100) < items => {
                    let v: i32 = (*k - 1 + r.below(2) as i32).max(st.save.num.get(n).copied().unwrap_or(0));
                    st.save.num.insert(n.clone(), v);
                }
                _ => {}
            }
        }
        st.save.on.remove(CHILD);
        if r.below(2) == 0 {
            st.save.on.insert(CHILD.to_string());
        }
        for pin in l.pins.keys() {
            if r.below(8) > 0 {
                st.save.on.insert(compass_flag(pin).unwrap());
            }
            if r.below(8) > 0 {
                let ms: &[&str] = visits_of(pin).unwrap();
                st.seen.insert(ms[r.below(ms.len() as u64) as usize].to_string());
            }
        }
        st
    }

    fn agrees(a: &Ainb, l: &Cl, seed: &str, rounds: usize) {
        let mut r: Rng = Rng::from_text(seed);
        let mut tally: BM<&'static str, usize> = BM::new();
        for _ in 0..rounds {
            let st: State = roll(l, &mut r);
            let (want, seen): (BM<String, f32>, BM<&'static str, usize>) = wanted(l, &st);
            assert_eq!(frames(a, &st), want, "in {}", st.scene);
            seen.into_iter().for_each(|(k, n)| *tally.entry(k).or_default() += n);
        }
        println!("COMPASS states compared {tally:?}");
        assert_eq!(tally.len(), 4, "{tally:?}");
    }

    fn no_query_is_asked_twice(a: &Ainb, first: usize) {
        for (node, input) in [(BOOL_NODE, "GameDataFullName"), (INT_NODE, "GameDataFullName"), (TEXT_NODE, "GameDataFullName"), (STRUCT_NODE, "GameDataFullName"), (MEMBER_NODE, "GameDataName")] {
            let all: Vec<&str> = a.find_els(node).into_iter().map(|i| a.in_str(i, input).unwrap()).collect();
            assert_eq!(all.iter().collect::<BS<&&str>>().len(), all.len(), "{node}");
        }
        for (node, inputs) in [(BOTH_NODE, ["ValueA", "ValueB"]), (EITHER_NODE, ["ValueA", "ValueB"]), (NOT_NODE, ["Bool", "Bool"])] {
            let own: Vec<usize> = a.find_els(node).into_iter().filter(|i| *i >= first).collect();
            let all: BS<[usize; 2]> = own.iter().map(|i| inputs.map(|n| src(a, *i, n))).collect();
            assert_eq!(all.len(), own.len(), "{node}");
        }
        let less: Vec<usize> = a.find_els(LESS_NODE);
        let all: BS<(usize, i32)> = less.iter().map(|i| (src(a, *i, "S32"), a.in_s32(*i, "S32Base").unwrap())).collect();
        assert_eq!(all.len(), less.len());
    }

    fn deepest(a: &Ainb, first: usize) -> usize {
        let mut depth: Vec<usize> = vec![0; a.els.len()];
        for i in first..a.els.len() {
            depth[i] = a.slots(i)[1].iter().filter_map(|s| usize::try_from(s.src).ok()).map(|s| 1 + depth[s]).max().unwrap_or(0);
        }
        depth.into_iter().max().unwrap()
    }

    fn fits(tag: &str, l: &Cl) -> Option<Ainb> {
        let rf: Romfs = romfs()?;
        let raw: Vec<u8> = rf.read(MAP_AINB).unwrap();
        let checks: usize = l.dag.nodes().iter().filter(|e| matches!(e, Expr::Leaf(Leaf::Flag(_)))).count();
        let mut last: Option<Ainb> = None;
        for (kind, base) in [("with hints", hinted(&raw)), ("alone", raw)] {
            let was: Ainb = Ainb::parse(&base).unwrap();
            let out: Vec<u8> = patch(&base, l, &[]).unwrap();
            let a: Ainb = Ainb::parse(&out).unwrap();
            assert!(audit(&a).is_empty() && a.write().unwrap() == out);
            let deep: usize = deepest(&a, was.els.len());
            println!("COMPASS {tag} {kind}: {checks} checks, {} -> {} nodes, {} -> {} bytes, {} links, {deep} levels deep, heaps +{} KB", was.els.len(), a.els.len(), base.len(), out.len(), a.qids.len() / 4, crate::compass_tracker::heap_growth_kb(out.len()).unwrap());
            assert!(deep < 500, "the game asks one query inside another {deep} times");
            assert!(patch(&out, l, &[]).unwrap() == out, "a second patch changed the graph");
            no_query_is_asked_twice(&a, was.els.len());
            assert!((0..was.els.len()).all(|i| was.el_name(i) == a.el_name(i)));
            let (root, _): (usize, usize) = a.parent_of(a.find_els(OPEN_NODE)[0]).unwrap();
            let kids = |g: &Ainb| -> Vec<u32> { g.params[root].group(2).iter().map(|k| k.a).collect() };
            assert_eq!(kids(&a).into_iter().filter(|k| (*k as usize) < was.els.len()).collect::<Vec<u32>>(), kids(&was));
            assert_eq!(kids(&a).len(), kids(&was).len() + 93);
            agrees(&a, l, kind, 40);
            last = Some(a);
        }
        last
    }

    fn badge(a: &Ainb, st: &State, pin: &str) -> &'static str {
        let all: BM<String, f32> = frames(a, st);
        let on = |path: &dyn Fn(&str) -> String| -> Vec<usize> { (0..3).filter(|i| all[&path(ANIMS[*i])] == 1.0).collect() };
        let shown: Vec<usize> = on(&|x| anim_path(pin, x));
        if dungeon_of(pin).unwrap() == Some(st.scene.as_str()) {
            assert_eq!(on(&|x| x.to_string()), shown, "the dungeon map differs from the world map");
        }
        match shown[..] {
            [] => "hidden",
            [0] => "gold",
            [1] => "grey",
            [2] => "cleared",
            _ => panic!("{pin} shows {shown:?}"),
        }
    }

    fn at(pin: &str, save: Save) -> State {
        let mut st: State = State { save, scene: dungeon_of(pin).unwrap().unwrap_or("HyruleField").to_string(), ..State::default() };
        st.save.on.insert(compass_flag(pin).unwrap());
        st.seen.insert(visits_of(pin).unwrap()[0].to_string());
        st
    }

    #[test]
    fn every_pin_has_one_compass_and_the_sixteen_compasses_cover_them_all() {
        let flags: BS<String> = PINS.iter().map(|(_, p)| compass_flag(p).unwrap()).collect();
        let regions = crate::progressive_compasses::AREAS.iter().filter(|a| !a.map).map(|a| a.flag.to_string());
        assert_eq!(flags, MAP_DUNGEONS.iter().map(|d| format!("DungeonInfo.{d}.IsGetCompass")).chain(regions).collect::<BS<String>>());
        assert_eq!(flags.len(), 16);
        let dungeons: BS<&str> = PINS.iter().filter_map(|(_, p)| dungeon_of(p).unwrap()).collect();
        assert_eq!(dungeons, MAP_DUNGEONS.into_iter().collect::<BS<&str>>());
        assert_eq!(compass_flag("Pa_LonLon_00").unwrap(), "Ootrr_AreaCompass_Castle");
        assert_eq!(compass_flag("Pa_Lake_00").unwrap(), "Ootrr_AreaCompass_Water");
    }

    #[test]
    fn feat_real_romfs_a_wide_seed_shows_the_badge_its_logic_asks_for() {
        let r: Real = real(&widest(), "COMPASSWIDE");
        let n: usize = r.areas.values().map(Vec::len).sum();
        assert!(n > 1400 && r.areas.values().flatten().any(|c| !matches!(c.flag, Cf::Bool(_))), "{n}");
        fits("wide", &r.out);
    }

    #[test]
    fn feat_real_romfs_a_pin_hides_without_its_compass_or_souls_and_once_its_check_is_done() {
        let Some(mut rf) = romfs() else { return };
        let r: Real = real(&crate::compass_tracker::pins::tests::full(), "PINSFULL");
        let plan: crate::compass_tracker::pins::Plan = crate::compass_tracker::pins::Plan::new(&mut rf, &r.d, &r.seed, &r.pr.p, &r.areas).unwrap();
        let jobs: Vec<Job> = plan.jobs();
        let raw: Vec<u8> = rf.read(MAP_AINB).unwrap();
        let (bare, out): (Vec<u8>, Vec<u8>) = (patch(&raw, &r.out, &[]).unwrap(), patch(&raw, &r.out, &jobs).unwrap());
        let a: Ainb = Ainb::parse(&out).unwrap();
        assert!(audit(&a).is_empty() && a.write().unwrap() == out);
        no_query_is_asked_twice(&a, Ainb::parse(&raw).unwrap().els.len());
        let kb = |b: &[u8]| crate::compass_tracker::heap_growth_kb(b.len()).unwrap();
        let count = |fits: fn(&Job) -> bool| -> usize { jobs.iter().filter(|j| fits(j)).count() };
        println!("PINS graph {} -> {} bytes, {} nodes, {} hide flags, {} count flags, {} with souls, heaps +{} -> +{} KB", bare.len(), out.len(), a.els.len(), count(|j| !j.when_open()), count(|j| j.when_open()), count(|j| !j.pin().souls.is_empty()), kb(&bare), kb(&out));
        assert!(kb(&out) > kb(&bare) && jobs.iter().any(|j| !j.pin().souls.is_empty()));
        let root: usize = a.parent_of(a.find_els(OPEN_NODE)[0]).unwrap().0;
        let mut gates: BM<String, (usize, usize, usize)> = BM::new();
        let first: usize = Ainb::parse(&raw).unwrap().els.len();
        let kids_of = |i: usize| a.params[i].group(2).iter().map(|k| k.a as usize).collect::<Vec<usize>>();
        let groups: Vec<usize> = kids_of(root).into_iter().filter(|g| *g >= first && a.el_type(*g) == SIMULTANEOUS).collect();
        assert_eq!(groups.len(), jobs.len().div_ceil(JOBS_PER_NODE));
        for g in groups.into_iter().flat_map(kids_of) {
            let kids: Vec<(&str, usize)> = a.params[g].group(2).iter().map(|k| (a.s(k.b), k.a as usize)).collect();
            let [("True", yes), ("False", no)] = kids[..] else { panic!("{kids:?}") };
            let name: &str = a.in_str(yes, "GameDataFullName").unwrap();
            assert_eq!((a.el_type(g), a.el_name(yes), a.el_name(no), a.in_str(no, "GameDataFullName")), (BOOL_SELECTOR, SET_FLAG, SET_FLAG, Some(name)));
            assert!(gates.insert(name.to_string(), (src(&a, g, "Input"), yes, no)).is_none(), "{name} is set twice");
        }
        assert_eq!(gates.len(), jobs.len());
        let maps: BS<&str> = jobs.iter().map(|j| j.pin().map_flag.as_str()).collect();
        let mut rng: Rng = Rng::from_text("pins");
        let mut seen: [usize; 2] = [0, 0];
        for _ in 0..40 {
            let mut st: State = roll(&r.out, &mut rng);
            st.save.on.extend(maps.iter().filter(|_| rng.below(4) > 0).map(|m| m.to_string()));
            let mut memo: BM<usize, bool> = BM::new();
            for j in &jobs {
                let (input, yes, no): (usize, usize, usize) = gates[&j.name()];
                let set: usize = if value(&a, input, &st, &mut memo) { yes } else { no };
                let open: bool = opens(*j, &st.save);
                assert_eq!(slot(&a, set, "Value").val[0] == 1, open == j.when_open(), "{}", j.pin().loc);
                seen[usize::from(!open)] += 1;
            }
        }
        println!("PINS states compared: {} shown, {} hidden", seen[0], seen[1]);
        assert!(seen.iter().all(|n| *n > 1000), "{seen:?}");
    }

    #[test]
    fn feat_real_romfs_the_heaviest_seed_still_fits() {
        fits("heaviest", &real(&heaviest(), "COMPASSHEAVY").out);
    }

    #[test]
    fn feat_real_romfs_l1_badges_follow_bombs_age_visits_and_the_last_check() {
        let r: Real = real(&l1(), "COMPASSL1");
        let Some(a) = fits("L1", &r.out) else { return };
        let (pin, save): (&str, Save) = r.rich(true, "Dodongos Cavern Lobby Bombable Chest");
        let mut st: State = at(pin, save);
        assert_eq!(badge(&a, &st, pin), "gold", "with bombs");
        let blast: Vec<String> = st.save.on.iter().filter(|f| f.starts_with("IsGet.") && (f.contains("Bomb") || f.contains("Hammer"))).cloned().collect();
        st.save.on.retain(|f| !blast.contains(f));
        assert_eq!(badge(&a, &st, pin), "grey", "without bombs");
        st.save.on.insert(blast.iter().find(|f| f.contains("BombBag")).unwrap().clone());
        assert_eq!(badge(&a, &st, pin), "gold", "with a bomb bag");
        st.seen.clear();
        assert_eq!(badge(&a, &st, pin), "hidden", "before the visit");
        let (pin, save): (&str, Save) = r.rich(true, "Forest Temple First Room Chest");
        let mut st: State = at(pin, save);
        assert_eq!(badge(&a, &st, pin), "grey", "as a child");
        st.save.on.remove(CHILD);
        assert_eq!(badge(&a, &st, pin), "gold", "as an adult");
        r.areas.values().flatten().for_each(|c| spread(&c.flag, &mut st.save.on, &mut st.save.num));
        assert_eq!(badge(&a, &st, pin), "cleared", "with every check taken");
        st.save.on.remove(&compass_flag(pin).unwrap());
        assert_eq!(badge(&a, &st, pin), "hidden", "without the Compass");
    }

    #[test]
    fn feat_real_romfs_a_graph_past_the_link_limit_is_refused_and_does_not_wrap() {
        let Some(rf) = romfs() else { return };
        let mut n: Net = Net::new(Ainb::parse(&rf.read(MAP_AINB).unwrap()).unwrap());
        let e: [u8; crate::ainb::EL] = n.a.els[0];
        n.a.els.resize(i16::MAX as usize, e);
        assert!(n.flag("A").is_err());
        let mut n: Net = Net::new(Ainb::parse(&rf.read(MAP_AINB).unwrap()).unwrap());
        let (x, y): (Sig, Sig) = (n.flag("A").unwrap(), n.flag("B").unwrap());
        n.a.qids.resize(4 * 0x1_0000, 0);
        assert!(n.join(Op::And, x, y).is_err());
    }

    #[test]
    fn feat_real_romfs_split_flags_counters_and_empty_areas_follow_the_same_rules() {
        let Some(rf) = romfs() else { return };
        let raw: Vec<u8> = rf.read(MAP_AINB).unwrap();
        let logic: Cl = small();
        let a: Ainb = Ainb::parse(&patch(&raw, &logic, &[]).unwrap()).unwrap();
        no_query_is_asked_twice(&a, Ainb::parse(&raw).unwrap().els.len());
        agrees(&a, &logic, "small", 400);
        let shown = |st: &State| -> Vec<String> { frames(&a, st).into_iter().filter(|x| x.1 == 1.0).map(|x| x.0).collect() };
        let mut st: State = State { scene: "BottomOfTheWell".to_string(), ..State::default() };
        st.save.on.insert("DungeonInfo.BottomOfTheWell.IsGetCompass".to_string());
        assert!(shown(&st).is_empty(), "a badge shows before the area is visited");
        st.seen.insert("BottomOfTheWell".to_string());
        assert_eq!(shown(&st), ["IsSurfacing", "Pa_WorldMap_00/Pa_Well_00/IsSurfacing"]);
        st.save.on.insert("Soul1".to_string());
        assert_eq!(shown(&st), ["IsGlassTruth", "Pa_WorldMap_00/Pa_Well_00/IsGlassTruth"]);
        st.save.on.insert("A".to_string());
        assert_eq!(shown(&st), ["IsSurfacing", "Pa_WorldMap_00/Pa_Well_00/IsSurfacing"]);
        st.save.num.insert("N".to_string(), 2);
        assert_eq!(shown(&st), ["IsBlinkOn", "Pa_WorldMap_00/Pa_Well_00/IsBlinkOn"]);
        st.scene = "HyruleField".to_string();
        assert_eq!(shown(&st), ["Pa_WorldMap_00/Pa_Well_00/IsBlinkOn"]);
        assert!(patch(&raw, &Cl { dag: Dag::new(), pins: BM::new() }, &[]).is_err(), "a missing area is not an empty one");
    }

    #[test]
    fn feat_real_romfs_the_added_queries_have_the_parts_of_the_games_own() {
        type Part = (usize, usize, String, bool, u32);
        let Some(rf) = romfs() else { return };
        let raw: Vec<u8> = rf.read(MAP_AINB).unwrap();
        let first: usize = Ainb::parse(&raw).unwrap().els.len();
        let a: Ainb = Ainb::parse(&patch(&raw, &small(), &[]).unwrap()).unwrap();
        let parts = |g: &Ainb, i: usize| -> (u8, Vec<Part>) { (g.role(i), g.slots(i).iter().enumerate().flat_map(|(k, v)| v.iter().map(move |x| (k, x.k, x.name.to_string(), x.src >= 0, x.flags))).collect()) };
        let links = |g: &Ainb, i: usize| -> Vec<usize> { (0..g.params[i].pl.len()).filter(|k| !g.params[i].group(*k).is_empty()).collect() };
        for (node, file) in [(BOOL_NODE, "ChangeBanc"), (INT_NODE, "ChangeGamePause"), (TEXT_NODE, "Retry"), (HASH_NODE, "Map"), (SAME_NODE, "Map"), (LESS_NODE, "Retry"), (BOTH_NODE, "CloseHUD"), (NOT_NODE, "CloseHUD")] {
            let game: Ainb = Ainb::parse(&rf.read(&format!("Sequence/{file}.module.ainb")).unwrap()).unwrap();
            let like: Vec<usize> = game.find_els(node);
            let own: Vec<usize> = a.find_els(node).into_iter().filter(|i| *i >= first).collect();
            assert!(!own.is_empty(), "{node}");
            for i in own {
                let from_scene: bool = node == HASH_NODE && slot(&a, i, "String").src >= 0;
                assert!(from_scene || like.iter().any(|g| parts(&game, *g) == parts(&a, i)), "{node} {:?}", parts(&a, i));
                if [LESS_NODE, SAME_NODE, BOTH_NODE, NOT_NODE].contains(&node) {
                    assert!(like.iter().any(|g| links(&game, *g) == links(&a, i)), "{node} {:?}", links(&a, i));
                }
                assert_eq!(a.queries_listed(i), a.queries_read(i), "{node}");
            }
        }
    }

    #[test]
    fn feat_real_romfs_the_stage_edits_eleven_listed_files_and_leaves_room_for_every_graph() {
        let Some(mut rf) = romfs() else { return };
        let work: PB = PB::from("no work folder");
        let mut outs: Vec<Out> = Vec::new();
        let r: Real = real(&widest(), "COMPASSWIDE");
        let pins: crate::compass_tracker::pins::Plan = crate::compass_tracker::pins::Plan::new(&mut rf, &r.d, &r.seed, &r.pr.p, &r.areas).unwrap();
        crate::compass_tracker::stage(&mut rf, &work, &mut outs, &r.d, &r.seed, &r.pr.p, &r.areas).unwrap();
        let paths: BS<&str> = outs.iter().map(|o| o.path.as_str()).collect();
        let others: [&str; 7] = [crate::flair::hud::BNTX_PATH, crate::flair::hud::BLARC_PATH, crate::compass_tracker::HEAP_DEF, MAP_AINB, MAIN, crate::compass_tracker::pins::MAP_PARAM, crate::chest_slot::LIST];
        assert_eq!(paths, others.into_iter().chain(HUDS).collect::<BS<&str>>());
        let listed: Vec<String> = crate::required::list(&crate::slice::data::Data::load().unwrap());
        let read: Vec<String> = paths.iter().map(|p| p.to_string()).chain(crate::compass_gold::sources()).collect();
        assert!(read.iter().all(|p| listed.contains(p)), "{read:?}");
        let mut t: Rst = rsizetable::load(&mut rf).unwrap();
        let graphs: Vec<&Out> = [MAP_AINB, MAIN].into_iter().chain(HUDS).map(|p| outs.iter().find(|o| o.path == p).unwrap()).collect();
        let o: &Out = graphs[0];
        let was: Vec<u32> = graphs.iter().map(|x| t.get(&x.path).unwrap()).collect();
        for x in &graphs {
            grow_out(&mut rf, &mut t, x).unwrap();
        }
        crate::compass_tracker::budget(&mut t).unwrap();
        for (x, was) in graphs.iter().zip(was) {
            let grown: u64 = rsizetable::align(x.new as u64) - rsizetable::align(x.old as u64);
            let now: u32 = t.get(&x.path).unwrap();
            println!("COMPASS size entry of {} {was} -> {now} for {} bytes", x.path, x.new);
            assert!(u64::from(now) >= u64::from(was) + grown + 65536);
        }
        assert!(o.z == menu_show(&patch(&rf.read(MAP_AINB).unwrap(), &r.out, &pins.jobs()).unwrap()).unwrap(), "the build reads other logic than the seed was made with");
        let heap: &Out = outs.iter().find(|o| o.path == crate::compass_tracker::HEAP_DEF).unwrap();
        let sizes = |raw: &[u8]| -> Vec<i64> {
            let y: Byml = Byml::parse(raw).unwrap();
            crate::compass_tracker::HEAPS_KB.iter().map(|(n, _)| y.root.get("Heaps").and_then(|h| h.get(n)).and_then(|h| h.get("Size")).and_then(|s| if let Node::I32(v) = s { Some(i64::from(*v)) } else { None }).unwrap()).collect()
        };
        let (own, new): (Vec<i64>, Vec<i64>) = (sizes(&rf.read_zs(crate::compass_tracker::HEAP_DEF).unwrap()), sizes(&rf.zs.decompress(&heap.z).unwrap()));
        println!("COMPASS heaps {own:?} -> {new:?} KB");
        assert!(own.iter().zip(&new).all(|(x, y)| (y - x) * 1024 >= 4 * graphs.iter().map(|g| g.new).sum::<usize>() as i64 + (8 << 20)));
    }

    #[test]
    fn feat_real_romfs_the_size_entry_keeps_more_room_than_any_sequence_graph_of_the_game() {
        let Some(mut rf) = romfs() else { return };
        let t: Rst = rsizetable::load(&mut rf).unwrap();
        let mut most: (u64, String, usize) = (0, String::new(), 0);
        for p in rf.list("Sequence").unwrap().into_iter().filter(|p| p.ends_with(".ainb")) {
            let (len, size): (usize, u64) = (rf.read(&p).unwrap().len(), u64::from(t.get(&p).unwrap()));
            most = most.max((size.saturating_sub(rsizetable::align(len as u64)), p, len));
        }
        println!("COMPASS most room over a file {most:?}");
        assert!(most.0 > 0 && most.0 < u64::from(crate::compass_tracker::MAP_ROOM));
    }
}
