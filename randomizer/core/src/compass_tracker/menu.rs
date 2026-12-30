use std::collections::{BTreeMap as BM, HashMap as HM};

use crate::ainb::build::Spec;
use crate::ainb::{Ainb, Plug};
use crate::compass_tracker::layout::{CLEARED_ANIM, LOCKED_ANIM, READY_ANIM};
use crate::compass_tracker::plan::{CheckFlag as Cf, TrackedCheck as Tc};
use crate::error::{Error as E, Res};
use crate::flair::gameover::{check_and_write, str_val};
use crate::map_tracker::menu::{add_gate, add_visit_member, add_visit_struct, open_spot, EITHER_NODE, MEMBER_NODE, SCREEN, STOP_NODE, STRUCT_NODE, VISIT, WORLD_PART};
use crate::map_tracker::{visits_of, PINS};
use crate::progressive_compasses::{folder_group, tier2_flag, AREAS};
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sig {
    Is(bool),
    At(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Op {
    And,
    Or,
}

struct Net {
    a: Ainb,
    visits: Option<usize>,
    reads: HM<(&'static str, String), usize>,
    joins: HM<(Op, usize, usize), usize>,
    nots: HM<usize, usize>,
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
    fn new(a: Ainb) -> Net {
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
        Net { a, visits, reads, joins: HM::new(), nots: HM::new() }
    }

    fn seed(&self) -> String {
        format!("ootrr-compass#{}", self.a.els.len())
    }

    fn add(&mut self, s: &Spec) -> Res<usize> {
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

    fn flag(&mut self, name: &str) -> Res<Sig> {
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

    fn positive(&mut self, name: &str) -> Res<Sig> {
        if let Some(i) = self.reads.get(&(LESS_NODE, name.to_string())).copied() {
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
        let less: usize = self.add(&Spec::query(LESS_NODE, &seed).linked(S32, "S32", get, 0).constant(S32, "S32Base", 1i32.to_le_bytes().to_vec()).out(BOOL, "Bool"))?;
        regroup(&mut self.a, less, S32_LINKS)?;
        self.reads.insert((LESS_NODE, name.to_string()), less);
        self.not(Sig::At(less))
    }

    fn not(&mut self, x: Sig) -> Res<Sig> {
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
        Ok(Sig::At(i))
    }

    fn join(&mut self, op: Op, x: Sig, y: Sig) -> Res<Sig> {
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
        Ok(Sig::At(i))
    }

    fn fold(&mut self, op: Op, mut v: Vec<Sig>) -> Res<Sig> {
        while v.len() > 1 {
            let mut next: Vec<Sig> = Vec::with_capacity(v.len().div_ceil(2));
            for c in v.chunks(2) {
                next.push(match c {
                    [x, y] => self.join(op, *x, *y)?,
                    _ => c[0],
                });
            }
            v = next;
        }
        Ok(v.first().copied().unwrap_or(Sig::Is(op == Op::And)))
    }

    fn collected(&mut self, f: &Cf) -> Res<Sig> {
        match f {
            Cf::Bool(n) => self.flag(n),
            Cf::IntPositive(n) => self.positive(n),
            Cf::Any(v) => {
                let all: Vec<Sig> = v.iter().map(|x| self.collected(x)).collect::<Res<Vec<Sig>>>()?;
                self.fold(Op::Or, all)
            }
        }
    }

    fn shown(&mut self, pin: &str, checks: &[Tc]) -> Res<[Sig; 3]> {
        let own: Sig = self.flag(&compass_flag(pin)?)?;
        let seen: Vec<Sig> = visits_of(pin)?.iter().map(|m| self.visit(m)).collect::<Res<Vec<Sig>>>()?;
        let visited: Sig = self.fold(Op::Or, seen)?;
        let unlocked: Sig = self.join(Op::And, own, visited)?;
        let mut by_souls: BM<&[String], Vec<Sig>> = BM::new();
        for c in checks {
            let got: Sig = self.collected(&c.flag)?;
            by_souls.entry(&c.souls).or_default().push(got);
        }
        let mut done: Vec<Sig> = Vec::new();
        let mut ready: Vec<Sig> = Vec::new();
        for (souls, got) in by_souls {
            let all: Sig = self.fold(Op::And, got)?;
            let have: Vec<Sig> = souls.iter().map(|s| self.flag(s)).collect::<Res<Vec<Sig>>>()?;
            let have: Sig = self.fold(Op::And, have)?;
            let open: Sig = self.not(all)?;
            ready.push(self.join(Op::And, have, open)?);
            done.push(all);
        }
        let done: Sig = self.fold(Op::And, done)?;
        let ready: Sig = self.fold(Op::Or, ready)?;
        let (open, stuck): (Sig, Sig) = (self.not(done)?, self.not(ready)?);
        let locked: Sig = self.join(Op::And, open, stuck)?;
        Ok([self.join(Op::And, unlocked, ready)?, self.join(Op::And, unlocked, locked)?, self.join(Op::And, unlocked, done)?])
    }

    fn banc(&mut self) -> Res<usize> {
        let (seed, full): (String, Vec<u8>) = (self.seed(), str_val(&mut self.a, BANC));
        let get: usize = self.add(&Spec::query(TEXT_NODE, &seed).constant(S32, "GameDataIndex", none()).idle(BOOL, "IsDirect", on(false)).constant(STR, "GameDataFullName", full).out(STR, "Value"))?;
        let seed: String = self.seed();
        let hash: usize = self.add(&hash_spec(&seed).linked(STR, "String", get, 0).out_ptr("MurMur3Hash", HASH_CLASS))?;
        regroup(&mut self.a, hash, STR_LINKS)?;
        Ok(hash)
    }

    fn inside(&mut self, banc: usize, scene: &str) -> Res<Sig> {
        let (seed, name): (String, Vec<u8>) = (self.seed(), str_val(&mut self.a, scene));
        let want: usize = self.add(&hash_spec(&seed).constant(STR, "String", name).out_ptr("MurMur3Hash", HASH_CLASS))?;
        let seed: String = self.seed();
        let same: usize = self.add(&Spec::query(SAME_NODE, &seed).linked_ptr("ValueA", HASH_CLASS, banc).linked_ptr("ValueB", HASH_CLASS, want).out(BOOL, "IsEqual"))?;
        hand_back(&mut self.a, same, "MurMur3Hash")?;
        Ok(Sig::At(same))
    }

    fn stop(&mut self, anim: &str, shown: bool) -> Res<usize> {
        let (seed, anim, screen): (String, Vec<u8>, Vec<u8>) = (self.seed(), str_val(&mut self.a, anim), str_val(&mut self.a, SCREEN));
        let s: Spec = Spec::node(STOP_NODE, &seed).prop(BOOL, "ExecuteEveryFrame", on(false));
        let s: Spec = if shown { s.constant(F32, "Frame", 1.0f32.to_le_bytes().to_vec()) } else { s.idle(F32, "Frame", 0.0f32.to_le_bytes().to_vec()) };
        self.add(&s.constant(STR, "AnimationName", anim).constant(STR, "ScreenName", screen))
    }

    fn drive(&mut self, anim: &str, when: Sig) -> Res<usize> {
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

pub fn compass_flag(pin: &str) -> Res<String> {
    if let Some(d) = dungeon_of(pin)? {
        return Ok(tier2_flag(d));
    }
    let group: Option<&str> = folder_group(folder(pin)?);
    AREAS.iter().find(|a| Some(a.group) == group).map(|a| a.flag.to_string()).ok_or_else(|| E::Msg(format!("compass tracker: no Compass covers {pin}")))
}

pub fn anim_path(pin: &str, anim: &str) -> String {
    format!("{WORLD_PART}/{pin}/{anim}")
}

pub fn patch(raw: &[u8], areas: &BM<&'static str, Vec<Tc>>) -> Res<Vec<u8>> {
    let a: Ainb = Ainb::parse(raw)?;
    if a.find_els(STOP_NODE).into_iter().any(|i| a.in_str(i, "ScreenName") == Some(SCREEN) && a.in_str(i, "AnimationName") == Some(ANIMS[0])) {
        return Ok(raw.to_vec());
    }
    let (root, at): (usize, usize) = open_spot(&a)?;
    let mut n: Net = Net::new(a);
    let mut gates: Vec<usize> = Vec::new();
    let mut here: [Vec<Sig>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let banc: usize = n.banc()?;
    for (_, pin) in PINS {
        let checks: &Vec<Tc> = areas.get(pin).ok_or_else(|| E::Msg(format!("compass tracker: {pin} has no list of checks")))?;
        let shown: [Sig; 3] = n.shown(pin, checks)?;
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
    let mut a: Ainb = n.a;
    let b: u32 = a.pool.add("");
    for (i, gate) in gates.into_iter().enumerate() {
        a.params[root].add_plug(2, at + i, Plug { a: gate as u32, b, extra: Vec::new() })?;
    }
    check_and_write(&a, "compass badges")
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet as BS;
    use std::path::PathBuf as PB;

    use super::*;
    use crate::ainb::audit;
    use crate::ainb::build::Slot;
    use crate::compass_tracker::plan::tests::{made, wide, Made};
    use crate::compass_tracker::StampKind as Sk;
    use crate::map_tracker::menu::{BOOL_SELECTOR, MAP_AINB, OPEN_NODE};
    use crate::map_tracker::Badge;
    use crate::rng::Rng;
    use crate::romfs::Romfs;
    use crate::rsizetable::{self, Rst};
    use crate::settings::model::Value as V;
    use crate::staging::{grow_out, Out};

    type Areas = BM<&'static str, Vec<Tc>>;

    #[derive(Default)]
    struct State {
        flags: BS<String>,
        counts: BM<String, i32>,
        seen: BS<String>,
        scene: String,
    }

    fn romfs() -> Option<Romfs> {
        let p: PB = ootrr_game::test_romfs::path();
        if !p.join("Pack/ZsDic.pack.zs").is_file() {
            eprintln!("skipped: no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return None;
        }
        Some(Romfs::open(&p).unwrap())
    }

    fn busy() -> Areas {
        let mut sets: Vec<(&str, V)> = wide();
        sets.push(("shuffle_shops", V::s("deals_4")));
        sets.push((crate::difficulty::RANDOMIZER, V::s("random")));
        sets.push((crate::enemy_souls::SETTING, V::Bool(true)));
        sets.push((crate::boss_souls::SETTING, V::s("dungeons")));
        sets.push((crate::gold_souls::SETTING, V::s(crate::gold_souls::ONE)));
        let m: Made = made(&sets);
        m.plan(&BS::new())
    }

    fn check(loc: &str, flag: Cf, souls: &[&str]) -> Tc {
        Tc { loc: loc.to_string(), flag, souls: souls.iter().map(|s| s.to_string()).collect(), needs_stamp: Sk::Existing }
    }

    fn flag(n: &str) -> Cf {
        Cf::Bool(n.to_string())
    }

    fn count(n: &str) -> Cf {
        Cf::IntPositive(n.to_string())
    }

    fn small() -> Areas {
        let mut areas: Areas = PINS.iter().map(|(_, p)| (*p, Vec::new())).collect();
        areas.insert("Pa_Well_00", vec![check("a", flag("A"), &["Soul1"]), check("b", Cf::Any(vec![flag("B"), count("N")]), &["Soul1", "Soul2"])]);
        areas.insert("Pa_Market_00", vec![check("c", count("N"), &[]), check("d", flag("A"), &["Soul2"])]);
        areas
    }

    fn hinted(raw: &[u8]) -> Vec<u8> {
        let pins: BM<&'static str, Badge> = PINS.iter().enumerate().map(|(i, (_, p))| (*p, if i % 2 == 0 { Badge::Hero } else { Badge::Fool })).collect();
        crate::map_tracker::menu::patch(raw, &pins).unwrap()
    }

    fn slot<'a>(a: &'a Ainb, i: usize, name: &str) -> Slot<'a> {
        a.slots(i).into_iter().nth(1).unwrap().into_iter().find(|s| s.name == name).unwrap()
    }

    fn src(a: &Ainb, i: usize, name: &str) -> usize {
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

    fn value(a: &Ainb, i: usize, st: &State, memo: &mut BM<usize, bool>) -> bool {
        if let Some(v) = memo.get(&i) {
            return *v;
        }
        let v: bool = match a.el_name(i) {
            BOOL_NODE => st.flags.contains(a.in_str(i, "GameDataFullName").unwrap()),
            MEMBER_NODE => st.seen.contains(a.in_str(i, "GameDataName").unwrap()),
            LESS_NODE => {
                let n: &str = a.in_str(src(a, i, "S32"), "GameDataFullName").unwrap();
                st.counts.get(n).copied().unwrap_or(0) < a.in_s32(i, "S32Base").unwrap()
            }
            SAME_NODE => word(a, src(a, i, "ValueA"), st) == word(a, src(a, i, "ValueB"), st),
            NOT_NODE => !value(a, src(a, i, "Bool"), st, memo),
            BOTH_NODE => value(a, src(a, i, "ValueA"), st, memo) & value(a, src(a, i, "ValueB"), st, memo),
            EITHER_NODE => value(a, src(a, i, "ValueA"), st, memo) | value(a, src(a, i, "ValueB"), st, memo),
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

    fn got(f: &Cf, st: &State) -> bool {
        match f {
            Cf::Bool(n) => st.flags.contains(n),
            Cf::IntPositive(n) => st.counts.get(n).is_some_and(|c| *c > 0),
            Cf::Any(v) => v.iter().any(|x| got(x, st)),
        }
    }

    fn wanted(areas: &Areas, st: &State) -> (BM<String, f32>, BM<&'static str, usize>) {
        let mut out: BM<String, f32> = ANIMS.iter().map(|x| (x.to_string(), 0.0)).collect();
        let mut tally: BM<&'static str, usize> = BM::new();
        for (pin, checks) in areas {
            let unlocked: bool = st.flags.contains(&compass_flag(pin).unwrap()) && visits_of(pin).unwrap().iter().any(|m| st.seen.contains(*m));
            let open: Vec<&Tc> = checks.iter().filter(|c| !got(&c.flag, st)).collect();
            let ready: bool = open.iter().any(|c| c.souls.iter().all(|s| st.flags.contains(s)));
            let show: Option<usize> = match (unlocked, open.is_empty(), ready) {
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

    fn collect(f: &Cf, st: &mut State) {
        match f {
            Cf::Bool(n) => {
                st.flags.insert(n.clone());
            }
            Cf::IntPositive(n) => {
                st.counts.insert(n.clone(), 1);
            }
            Cf::Any(v) => collect(&v[0], st),
        }
    }

    fn roll(areas: &Areas, r: &mut Rng) -> State {
        let mut st: State = State { scene: "HyruleField".to_string(), ..State::default() };
        if r.below(4) > 0 {
            st.scene = MAP_DUNGEONS[r.below(10) as usize].to_string();
        }
        let owned: u64 = r.below(5);
        for s in areas.values().flatten().flat_map(|c| &c.souls).collect::<BS<&String>>() {
            if r.below(4) < owned {
                st.flags.insert(s.clone());
            }
        }
        for (pin, checks) in areas {
            if r.below(8) > 0 {
                st.flags.insert(compass_flag(pin).unwrap());
            }
            if r.below(8) > 0 {
                let ms: &[&str] = visits_of(pin).unwrap();
                st.seen.insert(ms[r.below(ms.len() as u64) as usize].to_string());
            }
            let mode: u64 = r.below(5);
            let last: usize = r.below(checks.len().max(1) as u64) as usize;
            for (i, c) in checks.iter().enumerate() {
                let take: bool = match mode {
                    0 => false,
                    1 => true,
                    2 => i != last,
                    3 => c.souls.is_empty(),
                    _ => r.below(2) == 0,
                };
                if take {
                    collect(&c.flag, &mut st);
                }
            }
        }
        st
    }

    fn agrees(a: &Ainb, areas: &Areas, seed: &str, rounds: usize) {
        let mut r: Rng = Rng::from_text(seed);
        let mut tally: BM<&'static str, usize> = BM::new();
        for _ in 0..rounds {
            let st: State = roll(areas, &mut r);
            let (want, seen): (BM<String, f32>, BM<&'static str, usize>) = wanted(areas, &st);
            assert_eq!(frames(a, &st), want, "in {}", st.scene);
            seen.into_iter().for_each(|(k, n)| *tally.entry(k).or_default() += n);
        }
        println!("COMPASS states compared {tally:?}");
        assert_eq!(tally.len(), 4, "{tally:?}");
    }

    fn no_flag_is_read_twice(a: &Ainb) {
        for (node, input) in [(BOOL_NODE, "GameDataFullName"), (INT_NODE, "GameDataFullName"), (TEXT_NODE, "GameDataFullName"), (STRUCT_NODE, "GameDataFullName"), (MEMBER_NODE, "GameDataName")] {
            let all: Vec<&str> = a.find_els(node).into_iter().map(|i| a.in_str(i, input).unwrap()).collect();
            assert_eq!(all.iter().collect::<BS<&&str>>().len(), all.len(), "{node}");
        }
    }

    #[test]
    fn every_pin_has_one_compass_and_the_sixteen_compasses_cover_them_all() {
        let flags: BS<String> = PINS.iter().map(|(_, p)| compass_flag(p).unwrap()).collect();
        assert_eq!(flags, crate::progressive_compasses::all_flags().into_iter().collect::<BS<String>>());
        let dungeons: BS<&str> = PINS.iter().filter_map(|(_, p)| dungeon_of(p).unwrap()).collect();
        assert_eq!(dungeons, MAP_DUNGEONS.into_iter().collect::<BS<&str>>());
        assert_eq!(compass_flag("Pa_LonLon_00").unwrap(), "Ootrr_AreaCompass_Castle");
        assert_eq!(compass_flag("Pa_Lake_00").unwrap(), "Ootrr_AreaCompass_Water");
    }

    #[test]
    fn feat_real_romfs_a_wide_seed_shows_the_right_badge_with_and_without_hint_badges() {
        let Some(rf) = romfs() else { return };
        let raw: Vec<u8> = rf.read(MAP_AINB).unwrap();
        let areas: Areas = busy();
        let n: usize = areas.values().map(Vec::len).sum();
        let bound: usize = areas.values().flatten().filter(|c| !c.souls.is_empty()).count();
        assert!(n > 1000 && bound > 50 && areas.values().flatten().any(|c| !matches!(c.flag, Cf::Bool(_))), "{n} {bound}");
        for (tag, base) in [("alone", raw.clone()), ("with hints", hinted(&raw))] {
            let was: Ainb = Ainb::parse(&base).unwrap();
            let out: Vec<u8> = patch(&base, &areas).unwrap();
            let a: Ainb = Ainb::parse(&out).unwrap();
            assert!(audit(&a).is_empty() && a.write().unwrap() == out);
            println!("COMPASS {tag}: {n} checks, {bound} with a soul, {} -> {} nodes, {} -> {} bytes, {} links", was.els.len(), a.els.len(), base.len(), out.len(), a.qids.len() / 4);
            assert!(patch(&out, &areas).unwrap() == out, "a second patch changed the graph");
            no_flag_is_read_twice(&a);
            assert!((0..was.els.len()).all(|i| was.el_name(i) == a.el_name(i)));
            let (root, _): (usize, usize) = a.parent_of(a.find_els(OPEN_NODE)[0]).unwrap();
            let kids = |g: &Ainb| -> Vec<u32> { g.params[root].group(2).iter().map(|k| k.a).collect() };
            assert_eq!(kids(&a).into_iter().filter(|k| (*k as usize) < was.els.len()).collect::<Vec<u32>>(), kids(&was));
            assert_eq!(kids(&a).len(), kids(&was).len() + 93);
            agrees(&a, &areas, tag, 40);
        }
    }

    #[test]
    fn feat_real_romfs_shops_split_flags_and_empty_areas_follow_the_same_rules() {
        let Some(rf) = romfs() else { return };
        let raw: Vec<u8> = rf.read(MAP_AINB).unwrap();
        let areas: Areas = small();
        let a: Ainb = Ainb::parse(&patch(&raw, &areas).unwrap()).unwrap();
        no_flag_is_read_twice(&a);
        agrees(&a, &areas, "small", 400);
        let shown = |st: &State| -> Vec<String> { frames(&a, st).into_iter().filter(|x| x.1 == 1.0).map(|x| x.0).collect() };
        let mut st: State = State { scene: "BottomOfTheWell".to_string(), ..State::default() };
        st.flags.insert("Ootrr_Compass2_BottomOfTheWell".to_string());
        assert!(shown(&st).is_empty(), "a badge shows before the area is visited");
        st.seen.insert("BottomOfTheWell".to_string());
        assert_eq!(shown(&st), ["IsSurfacing", "Pa_WorldMap_00/Pa_Well_00/IsSurfacing"]);
        st.flags.insert("Soul1".to_string());
        assert_eq!(shown(&st), ["IsGlassTruth", "Pa_WorldMap_00/Pa_Well_00/IsGlassTruth"]);
        st.flags.insert("A".to_string());
        assert_eq!(shown(&st), ["IsSurfacing", "Pa_WorldMap_00/Pa_Well_00/IsSurfacing"]);
        st.counts.insert("N".to_string(), 2);
        assert_eq!(shown(&st), ["IsBlinkOn", "Pa_WorldMap_00/Pa_Well_00/IsBlinkOn"]);
        st.scene = "HyruleField".to_string();
        assert_eq!(shown(&st), ["Pa_WorldMap_00/Pa_Well_00/IsBlinkOn"]);
        assert!(patch(&raw, &BM::new()).is_err(), "a missing area is not an empty one");
    }

    #[test]
    fn feat_real_romfs_the_added_queries_have_the_parts_of_the_games_own() {
        type Part = (usize, usize, String, bool, u32);
        let Some(rf) = romfs() else { return };
        let raw: Vec<u8> = rf.read(MAP_AINB).unwrap();
        let first: usize = Ainb::parse(&raw).unwrap().els.len();
        let a: Ainb = Ainb::parse(&patch(&raw, &small()).unwrap()).unwrap();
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
    fn feat_real_romfs_the_stage_edits_four_listed_files_and_leaves_room_for_the_graph() {
        let Some(mut rf) = romfs() else { return };
        let work: PB = PB::from("no work folder");
        let mut outs: Vec<Out> = Vec::new();
        crate::compass_tracker::stage(&mut rf, &work, &mut outs, &busy()).unwrap();
        let paths: BS<&str> = outs.iter().map(|o| o.path.as_str()).collect();
        assert_eq!(paths, BS::from([crate::flair::hud::BNTX_PATH, crate::flair::hud::BLARC_PATH, crate::compass_tracker::HEAP_DEF, MAP_AINB]));
        let listed: Vec<String> = crate::required::list(&crate::slice::data::Data::load().unwrap());
        let read: Vec<String> = paths.iter().map(|p| p.to_string()).chain(crate::compass_gold::sources()).collect();
        assert!(read.iter().all(|p| listed.contains(p)), "{read:?}");
        let mut t: Rst = rsizetable::load(&mut rf).unwrap();
        let was: u32 = t.get(MAP_AINB).unwrap();
        let o: &Out = outs.iter().find(|o| o.path == MAP_AINB).unwrap();
        grow_out(&mut rf, &mut t, o).unwrap();
        crate::compass_tracker::budget(&mut t).unwrap();
        let grown: u64 = rsizetable::align(o.new as u64) - rsizetable::align(o.old as u64);
        let now: u32 = t.get(MAP_AINB).unwrap();
        println!("COMPASS size entry {was} -> {now} for {} bytes", o.new);
        assert!(u64::from(now) >= u64::from(was) + grown + 65536);
    }
}
