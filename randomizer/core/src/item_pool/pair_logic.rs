use std::collections::{BTreeMap as BM, BTreeSet as BS};

use crate::ainb::build::{Spec, QUERY};
use crate::ainb::{audit, retitle, Ainb, Plug};
use crate::enemy_insanity::give::{stem, tag_of};
use crate::enemy_insanity::scene::{one_input, DELAY, LATCH};
use crate::error::{Error as E, Res};
use crate::gerudo_card::{bool_node, multi_node, AND, OR, TRUE_OUT};
use crate::item_pool::need::{for_check, stock_flag, AmmoBound, AmmoKind, Cap, NeedRule, Owned, EMPTY_BOTTLE};
use crate::item_pool::pair_flow::{LIFE, MAX_LIFE, MAX_MP, MP};
use crate::pot_slice::pickup;
use crate::pot_slice::twin::logic::{actor, setter, BOOL, CHUNK, STR};
use crate::settings::seed::SeedFile;
use crate::slice::data::Data;
use crate::slice::silver_rooms::mark_read;
use crate::slice::support::Plan;

pub const BASE: &str = "Gimmick_FreePair";
pub const SEED: &str = "ootrr free pair";
const GET_INT: &str = "HoldGameDataGetIntSimple";
const GET_EXP: &str = "HoldGameDataGetBoolExpSimple";
const ADD: &str = "OperateAddInt";
const COMPARE: &str = "OperateCompareInt";
const NOT: &str = "OperateInvertBool";
const INT: usize = 0;
const F32: usize = 2;
const BOOL_LINKS: usize = 0;
const INT_LINKS: usize = 5;
const BIGGER: i16 = 0;
const SMALLER: i16 = 1;
const EQUAL: i16 = 2;
const SETTLE: f32 = 1.0;
const SAMPLE: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoolOut {
    pub el: usize,
    pub out: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pair {
    pub primary: usize,
    pub fallback: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub primary: String,
    pub fallback: String,
    pub rule: NeedRule,
    pub flag: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Module {
    pub module: String,
    pub path: String,
    pub graph: Vec<u8>,
}

#[derive(Clone, Copy)]
enum Int {
    Node(usize),
    Const(i32),
}

pub struct Builder<'a> {
    a: &'a mut Ainb,
    seed: String,
    made: BM<String, usize>,
}

fn word(v: u32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

fn query(a: &mut Ainb, mut s: Spec) -> Res<usize> {
    s.role = QUERY;
    a.add_node(&s)
}

fn int_query(a: &mut Ainb, s: Spec) -> Res<usize> {
    let i: usize = query(a, s)?;
    for at in 0..a.params[i].group(BOOL_LINKS).len() {
        let p: Plug = a.params[i].remove_plug(BOOL_LINKS, 0)?;
        a.params[i].add_plug(INT_LINKS, at, p)?;
    }
    Ok(i)
}

impl<'a> Builder<'a> {
    pub fn new(a: &'a mut Ainb, seed: &str) -> Builder<'a> {
        let seed: String = format!("{seed} {}", a.els.len());
        Builder { a, seed, made: BM::new() }
    }

    fn once(&mut self, key: String, make: impl FnOnce(&mut Ainb, &str) -> Res<usize>) -> Res<usize> {
        if let Some(i) = self.made.get(&key) {
            return Ok(*i);
        }
        let i: usize = make(self.a, &format!("{} {key}", self.seed))?;
        self.made.insert(key, i);
        Ok(i)
    }

    pub fn flag(&mut self, name: &str) -> Res<BoolOut> {
        let el: usize = self.once(format!("bool {name}"), |a, seed| bool_node(a, name, seed))?;
        Ok(BoolOut { el, out: 0 })
    }

    fn formula(&mut self, name: &str) -> Res<BoolOut> {
        let el: usize = self.once(format!("formula {name}"), |a, seed| {
            let v: Vec<u8> = word(a.pool.add(name));
            query(a, Spec::node(GET_EXP, seed).constant(STR, "GameDataNameBoolExp", v).out(BOOL, "Bool"))
        })?;
        Ok(BoolOut { el, out: 0 })
    }

    fn int(&mut self, name: &str) -> Res<usize> {
        self.once(format!("int {name}"), |a, seed| {
            let v: Vec<u8> = word(a.pool.add(name));
            let s: Spec = Spec::node(GET_INT, seed).idle(INT, "GameDataArrayIndex", (-1i32).to_le_bytes().to_vec()).constant(STR, "GameDataNameInt", v).out(INT, "Int");
            query(a, s)
        })
    }

    fn add(&mut self, x: usize, y: usize) -> Res<usize> {
        self.once(format!("add {x} {y}"), |a, seed| int_query(a, Spec::node(ADD, seed).linked(INT, "Int_A", x, 0).linked(INT, "Int_B", y, 0).out(INT, "Int")))
    }

    fn compare(&mut self, x: usize, y: Int) -> Res<usize> {
        let key: String = match y {
            Int::Node(i) => format!("compare {x} node {i}"),
            Int::Const(n) => format!("compare {x} const {n}"),
        };
        self.once(key, |a, seed| {
            let mut s: Spec = Spec::node(COMPARE, seed).linked(INT, "Int_A", x, 0);
            s = match y {
                Int::Node(i) => s.linked(INT, "Int_B", i, 0),
                Int::Const(n) => s.constant(INT, "Int_B", n.to_le_bytes().to_vec()),
            };
            int_query(a, s.spare(BOOL, "A_Bigger").spare(BOOL, "A_Smaller").spare(BOOL, "Equal"))
        })
    }

    fn holds(&mut self, x: usize, y: Int, out: i16) -> Res<BoolOut> {
        Ok(BoolOut { el: self.compare(x, y)?, out })
    }

    fn at_most(&mut self, x: usize, y: Int) -> Res<BoolOut> {
        let el: usize = self.compare(x, y)?;
        self.any(&[BoolOut { el, out: SMALLER }, BoolOut { el, out: EQUAL }])
    }

    fn join(&mut self, name: &str, srcs: &[BoolOut]) -> Res<BoolOut> {
        if let [one] = srcs {
            return Ok(*one);
        }
        let mut from: Vec<(usize, u16)> = Vec::new();
        for s in srcs {
            mark_read(self.a, s.el, s.out)?;
            from.push((s.el, u16::try_from(s.out).map_err(|_| E::Format("free pairs: output out of range"))?));
        }
        let el: usize = self.once(format!("{name} {from:?}"), |a, seed| multi_node(a, name, seed, &from))?;
        Ok(BoolOut { el, out: TRUE_OUT })
    }

    pub fn all(&mut self, srcs: &[BoolOut]) -> Res<BoolOut> {
        self.join(AND, srcs)
    }

    pub fn any(&mut self, srcs: &[BoolOut]) -> Res<BoolOut> {
        self.join(OR, srcs)
    }

    pub fn not(&mut self, x: BoolOut) -> Res<BoolOut> {
        mark_read(self.a, x.el, x.out)?;
        let el: usize = self.once(format!("not {x:?}"), |a, seed| query(a, Spec::node(NOT, seed).linked(BOOL, "Bool", x.el, x.out).out(BOOL, "Bool")))?;
        Ok(BoolOut { el, out: 0 })
    }

    pub fn latch(&mut self, x: BoolOut) -> Res<BoolOut> {
        mark_read(self.a, x.el, x.out)?;
        let el: usize = self.once(format!("latch {x:?}"), |a, seed| one_input(a, LATCH, seed, x.el, x.out))?;
        Ok(BoolOut { el, out: TRUE_OUT })
    }

    pub fn delay(&mut self, x: BoolOut, frames: f32) -> Res<BoolOut> {
        mark_read(self.a, x.el, x.out)?;
        let el: usize = self.once(format!("delay {x:?} {frames}"), |a, seed| {
            let s: Spec = Spec::node(DELAY, seed)
                .prop(BOOL, "NoEventPause", word(1))
                .idle(INT, "DelayBoolValue", word(1))
                .linked(BOOL, "Bool", x.el, x.out)
                .constant(F32, "Frame", frames.to_le_bytes().to_vec())
                .out(BOOL, "Bool");
            query(a, s)
        })?;
        Ok(BoolOut { el, out: 0 })
    }

    fn actor(&mut self, id: &str, create: BoolOut) -> Res<usize> {
        mark_read(self.a, create.el, create.out)?;
        actor(self.a, id, &format!("{} {id}", self.seed), Some((create.el, create.out)))
    }
}

fn life_half(g: &mut Builder) -> Res<BoolOut> {
    let now: usize = g.int(LIFE)?;
    let twice: usize = g.add(now, now)?;
    let max: usize = g.int(MAX_LIFE)?;
    g.at_most(twice, Int::Node(max))
}

fn has_magic(g: &mut Builder) -> Res<BoolOut> {
    let max: usize = g.int(MAX_MP)?;
    g.holds(max, Int::Const(0), BIGGER)
}

fn magic_half(g: &mut Builder) -> Res<BoolOut> {
    let has: BoolOut = has_magic(g)?;
    let now: usize = g.int(MP)?;
    let twice: usize = g.add(now, now)?;
    let max: usize = g.int(MAX_MP)?;
    let low: BoolOut = g.at_most(twice, Int::Node(max))?;
    g.all(&[has, low])
}

fn none_held(g: &mut Builder, flag: &str) -> Res<BoolOut> {
    let held: usize = g.int(flag)?;
    g.holds(held, Int::Const(0), EQUAL)
}

fn not_set(g: &mut Builder, flag: &str) -> Res<BoolOut> {
    let set: BoolOut = g.flag(flag)?;
    g.not(set)
}

fn ammo_below(g: &mut Builder, kind: AmmoKind, bound: AmmoBound) -> Res<BoolOut> {
    let mut bags: Vec<BoolOut> = Vec::new();
    for b in kind.bags() {
        bags.push(g.flag(&b)?);
    }
    let stock: usize = g.int(&kind.stock())?;
    let cap: Int = match kind.cap() {
        Cap::Fixed(n) => Int::Const(n),
        Cap::Flag(f) => Int::Node(g.int(&f)?),
    };
    let low: BoolOut = match bound {
        AmmoBound::BelowMax => g.holds(stock, cap, SMALLER)?,
        AmmoBound::Below(n) => g.holds(stock, Int::Const(n), SMALLER)?,
        AmmoBound::AtMostHalf => {
            let twice: usize = g.add(stock, stock)?;
            g.at_most(twice, cap)?
        }
        AmmoBound::AtMostQuarter => {
            let twice: usize = g.add(stock, stock)?;
            let four: usize = g.add(twice, twice)?;
            g.at_most(four, cap)?
        }
        AmmoBound::AtMostThreeQuarters => {
            let twice: usize = g.add(stock, stock)?;
            let four: usize = g.add(twice, twice)?;
            let three: Int = match cap {
                Int::Const(n) => Int::Const(3 * n),
                Int::Node(c) => {
                    let two: usize = g.add(c, c)?;
                    Int::Node(g.add(two, c)?)
                }
            };
            g.at_most(four, three)?
        }
    };
    if bags.is_empty() {
        return Ok(low);
    }
    let bag: BoolOut = g.any(&bags)?;
    g.all(&[bag, low])
}

pub fn emit_need(g: &mut Builder, rule: &NeedRule) -> Res<BoolOut> {
    match rule {
        NeedRule::HasEmptyBottle { require_magic } => {
            let bottle: BoolOut = g.formula(EMPTY_BOTTLE)?;
            if !require_magic {
                return Ok(bottle);
            }
            let magic: BoolOut = has_magic(g)?;
            g.all(&[bottle, magic])
        }
        NeedRule::LifeAtMostHalf => life_half(g),
        NeedRule::MagicAtMostHalf => magic_half(g),
        NeedRule::LifeOrMagicAtMostHalf => {
            let life: BoolOut = life_half(g)?;
            let magic: BoolOut = magic_half(g)?;
            g.any(&[life, magic])
        }
        NeedRule::LifeBelowMax => {
            let now: usize = g.int(LIFE)?;
            let max: usize = g.int(MAX_LIFE)?;
            g.holds(now, Int::Node(max), SMALLER)
        }
        NeedRule::MagicBelowMax => {
            let has: BoolOut = has_magic(g)?;
            let now: usize = g.int(MP)?;
            let max: usize = g.int(MAX_MP)?;
            let low: BoolOut = g.holds(now, Int::Node(max), SMALLER)?;
            g.all(&[has, low])
        }
        NeedRule::MissingShield(actor) => none_held(g, &stock_flag(actor)),
        NeedRule::AmmoBelow { kind, bound } => ammo_below(g, *kind, *bound),
        NeedRule::MissingSingleton { owned: Owned::Stock(f) } => none_held(g, f),
        NeedRule::MissingSingleton { owned: Owned::Flag(f) } => not_set(g, f),
        NeedRule::UpgradeNotMaxed { top } => not_set(g, top),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alt {
    pub pick: String,
    pub rule: NeedRule,
}

impl Alt {
    pub fn named(&self, id: &str) -> Alt {
        Alt { pick: id.to_string(), rule: self.rule.clone() }
    }
}

pub fn alts(d: &Data, p: &Plan, seed: &SeedFile) -> Res<BM<String, Alt>> {
    let mut out: BM<String, Alt> = BM::new();
    for (loc, item) in &seed.placements {
        let Some(s) = for_check(d, p, seed, loc, item) else { continue };
        let pick: &str = pickup::of(&s.fallback).ok_or_else(|| E::Msg(format!("free pairs: {} at {loc} has no world pickup", s.fallback)))?;
        out.insert(loc.clone(), Alt { pick: pick.to_string(), rule: s.rule });
    }
    Ok(out)
}

pub fn settle(g: &mut Builder, start: BoolOut) -> Res<BoolOut> {
    let on: BoolOut = g.latch(start)?;
    g.delay(on, SETTLE)
}

pub fn choose(g: &mut Builder, trigger_pulse: BoolOut, need: BoolOut) -> Res<(BoolOut, BoolOut)> {
    let started: BoolOut = g.latch(trigger_pulse)?;
    let closed: BoolOut = g.delay(started, SAMPLE)?;
    let open: BoolOut = g.not(closed)?;
    let hit: BoolOut = g.all(&[started, open, need])?;
    let take: BoolOut = g.latch(hit)?;
    let refuse: BoolOut = g.not(take)?;
    let other: BoolOut = g.all(&[closed, refuse])?;
    Ok((take, other))
}

pub fn reveal(a: &mut Ainb, seed: &str, create: (usize, i16), primary: &str, alt: &Alt, flag: &str) -> Res<()> {
    let mut g: Builder = Builder::new(a, seed);
    emit_pair_dispatch(&mut g, BoolOut { el: create.0, out: create.1 }, &alt.rule, primary, &alt.pick, Some(flag))?;
    Ok(())
}

pub fn emit_pair_dispatch(g: &mut Builder, trigger_pulse: BoolOut, rule: &NeedRule, primary_ref: &str, fallback_ref: &str, done_flag: Option<&str>) -> Res<Pair> {
    let need: BoolOut = emit_need(g, rule)?;
    let (take, other): (BoolOut, BoolOut) = choose(g, trigger_pulse, need)?;
    let primary: usize = g.actor(primary_ref, take)?;
    let fallback: usize = g.actor(fallback_ref, other)?;
    if let Some(flag) = done_flag {
        let taken: BoolOut = g.any(&[BoolOut { el: primary, out: 0 }, BoolOut { el: fallback, out: 0 }])?;
        setter(g.a, &format!("{} {primary_ref} set", g.seed), flag, (taken.el, taken.out))?;
    }
    Ok(Pair { primary, fallback })
}

pub fn names(tag: u16) -> (String, String) {
    let n: String = format!("{BASE}_{tag:04x}");
    (format!("Logic/Module/{BASE}/{n}.logic.module.ain"), format!("Logic/{n}.logic.module.ainb"))
}

pub fn build(template: &[u8], ms: &[Member], path: &str) -> Res<Vec<u8>> {
    if ms.is_empty() || ms.len() > CHUNK {
        return Err(E::Msg(format!("free pairs: {path} would hold {} spots, a graph holds 1 to {CHUNK}", ms.len())));
    }
    let mut a: Ainb = Ainb::parse(template)?;
    retitle(&mut a, stem(path));
    let mut g: Builder = Builder::new(&mut a, &format!("{SEED} {path}"));
    for m in ms {
        let left: BoolOut = not_set(&mut g, &m.flag)?;
        let ready: BoolOut = settle(&mut g, left)?;
        emit_pair_dispatch(&mut g, ready, &m.rule, &m.primary, &m.fallback, Some(&m.flag))?;
    }
    let bad: Vec<String> = audit(&a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("free pairs: {path} does not check out: {}", bad.join(", "))));
    }
    let out: Vec<u8> = a.write()?;
    if Ainb::parse(&out)?.write()? != out {
        return Err(E::Msg(format!("free pairs: {path} does not read back")));
    }
    Ok(out)
}

pub fn module(template: &[u8], seed: &str, ms: &[Member], tags: &mut BS<u16>) -> Res<Module> {
    let (module, path): (String, String) = names(tag_of(&format!("{SEED} {seed}"), tags));
    let graph: Vec<u8> = build(template, ms, &path)?;
    Ok(Module { module, path, graph })
}

#[cfg(test)]
pub(crate) fn paired(a: &Ainb) -> Vec<(String, String, String)> {
    use crate::pot_slice::twin::logic::{DRIVE, FLAG, NAME, SET};
    let mut out: Vec<(String, String, String)> = Vec::new();
    for i in a.find_els(SET) {
        let Some(x) = a.find_in(i, BOOL, DRIVE).and_then(|g| a.input(BOOL, g)) else { continue };
        let Some(flag) = a.in_str(i, FLAG) else { continue };
        let Ok(or) = usize::try_from(x.src) else { continue };
        if a.el_name(or) != OR {
            continue;
        }
        let ids: Vec<&str> = crate::gerudo_card::multi_of(a, or).into_iter().filter_map(|m| a.prop_str(m.0 as usize, NAME)).collect();
        if let [p, f] = ids.as_slice() {
            out.push((p.to_string(), f.to_string(), flag.to_string()));
        }
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::ainb::build::LINKED;
    use crate::ainb::{title, Input};
    use crate::byml::{Byml, Node};
    use crate::gerudo_card::multi_of;
    use crate::pot_slice::twin::logic::{ACTOR, CREATE, DRIVE, FLAG, GRAPH, NAME, SET};
    use crate::pot_slice::twin::steer::GOLD;
    use crate::romfs::Romfs;

    const DEFS: &str = "Logic/NodeDefinition/Node.Product.111.aidefn.byml.zs";
    const TRIGGER: &str = "TestTrigger";
    const FRAMES: usize = 12;

    fn real() -> Option<Romfs> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return None;
        }
        Some(Romfs::open(&p).unwrap())
    }

    fn rules() -> Vec<NeedRule> {
        let mut v: Vec<NeedRule> = vec![
            NeedRule::HasEmptyBottle { require_magic: false },
            NeedRule::HasEmptyBottle { require_magic: true },
            NeedRule::LifeAtMostHalf,
            NeedRule::MagicAtMostHalf,
            NeedRule::LifeOrMagicAtMostHalf,
            NeedRule::LifeBelowMax,
            NeedRule::MagicBelowMax,
            NeedRule::MissingShield("Weapon_Shield_Hylian"),
            NeedRule::MissingSingleton { owned: Owned::Flag("IsGet.Item_Boomerang".to_string()) },
            NeedRule::MissingSingleton { owned: Owned::Stock("PouchData.Armor_Goron.StockNum".to_string()) },
            NeedRule::UpgradeNotMaxed { top: "IsGet.Item_BombBag_03".to_string() },
        ];
        let kinds: [AmmoKind; 8] = [
            AmmoKind::Bomb,
            AmmoKind::Arrow,
            AmmoKind::Bombchu { own_bag: false },
            AmmoKind::Bombchu { own_bag: true },
            AmmoKind::DekuStick,
            AmmoKind::DekuNut,
            AmmoKind::DekuSeed,
            AmmoKind::ScrubSeed,
        ];
        for kind in kinds {
            for bound in [AmmoBound::BelowMax, AmmoBound::AtMostHalf, AmmoBound::AtMostThreeQuarters, AmmoBound::AtMostQuarter, AmmoBound::Below(5)] {
                v.push(NeedRule::AmmoBelow { kind, bound });
            }
        }
        v
    }

    fn members() -> Vec<Member> {
        let all: Vec<NeedRule> = rules();
        all.into_iter().enumerate().map(|(i, rule)| Member { primary: format!("Obj_Primary_{i:04x}"), fallback: format!("Obj_Fallback_{i:04x}"), rule, flag: format!("RandoTest.{i:016x}") }).collect()
    }

    #[derive(Clone, Default)]
    pub(crate) struct World {
        ints: BM<String, i32>,
        pub bools: BM<String, bool>,
        pub dead: BS<String>,
    }

    impl World {
        fn int(mut self, k: &str, v: i32) -> World {
            self.ints.insert(k.to_string(), v);
            self
        }

        pub fn bool(mut self, k: &str, v: bool) -> World {
            self.bools.insert(k.to_string(), v);
            self
        }
    }

    pub(crate) struct Sim<'a> {
        a: &'a Ainb,
        base: usize,
        held: BM<usize, u32>,
        pub bools: BM<(usize, usize), bool>,
        ints: BM<usize, i32>,
        pub made: BS<String>,
        pub spiders: bool,
    }

    impl<'a> Sim<'a> {
        pub fn new(a: &'a Ainb, base: usize) -> Sim<'a> {
            Sim { a, base, held: BM::new(), bools: BM::new(), ints: BM::new(), made: BS::new(), spiders: false }
        }

        fn input(&self, i: usize, k: usize, name: &str) -> Input {
            self.a.input(k, self.a.find_in(i, k, name).unwrap()).unwrap()
        }

        fn bool_in(&self, i: usize, name: &str) -> Vec<bool> {
            let x: Input = self.input(i, BOOL, name);
            if x.src <= -100 {
                return multi_of(self.a, i).iter().map(|(e, o)| self.seen(*e as usize, *o as usize)).collect();
            }
            if x.src < 0 {
                return vec![x.val != vec![0; 4]];
            }
            vec![self.seen(x.src as usize, x.plug as usize)]
        }

        fn seen(&self, el: usize, out: usize) -> bool {
            self.bools.get(&(el, out)).copied().unwrap_or(false)
        }

        fn int_in(&self, i: usize, name: &str) -> i32 {
            let x: Input = self.input(i, INT, name);
            if x.src < 0 { i32::from_le_bytes(x.val.try_into().unwrap()) } else { self.ints[&(x.src as usize)] }
        }

        pub fn frame(&mut self, w: &mut World) {
            for i in 0..self.a.els.len() {
                let kind: &str = self.a.el_name(i);
                if i < self.base && !(self.spiders && kind == GOLD) {
                    continue;
                }
                let outs: Vec<bool> = match kind {
                    crate::gerudo_card::GET_BOOL => vec![w.bools.get(self.a.in_str(i, FLAG).unwrap()).copied().unwrap_or(false)],
                    GET_EXP => vec![w.bools.get(self.a.in_str(i, "GameDataNameBoolExp").unwrap()).copied().unwrap_or(false)],
                    GET_INT => {
                        self.ints.insert(i, w.ints.get(self.a.in_str(i, "GameDataNameInt").unwrap()).copied().unwrap_or(0));
                        Vec::new()
                    }
                    ADD => {
                        self.ints.insert(i, self.int_in(i, "Int_A") + self.int_in(i, "Int_B"));
                        Vec::new()
                    }
                    COMPARE => {
                        let (x, y): (i32, i32) = (self.int_in(i, "Int_A"), self.int_in(i, "Int_B"));
                        vec![x > y, x < y, x == y]
                    }
                    NOT => vec![!self.bool_in(i, "Bool")[0]],
                    AND => {
                        let v: bool = self.bool_in(i, "BoolMulti").iter().all(|x| *x);
                        vec![!v, v]
                    }
                    OR => {
                        let v: bool = self.bool_in(i, "BoolMulti").iter().any(|x| *x);
                        vec![!v, v]
                    }
                    LATCH => {
                        let v: bool = self.held.contains_key(&i) || self.bool_in(i, "BoolMulti")[0];
                        if v {
                            self.held.insert(i, 1);
                        }
                        vec![!v, v]
                    }
                    DELAY => {
                        let x: Vec<u8> = self.input(i, F32, "Frame").val;
                        let wait: u32 = f32::from_le_bytes(x.try_into().unwrap()) as u32;
                        let n: u32 = if self.bool_in(i, "Bool")[0] { self.held.get(&i).copied().unwrap_or(0) + 1 } else { 0 };
                        self.held.insert(i, n);
                        vec![n > wait]
                    }
                    ACTOR | GOLD => {
                        let id: &str = self.a.prop_str(i, NAME).unwrap();
                        if self.bool_in(i, CREATE)[0] {
                            self.made.insert(id.to_string());
                        }
                        let here: bool = self.made.contains(id);
                        if kind == GOLD { vec![w.dead.contains(id), false, !here, false, here] } else { vec![w.dead.contains(id), false] }
                    }
                    SET => {
                        if self.bool_in(i, DRIVE)[0] {
                            w.bools.insert(self.a.in_str(i, FLAG).unwrap().to_string(), true);
                        }
                        Vec::new()
                    }
                    n => panic!("unexpected node {n}"),
                };
                for (o, v) in outs.into_iter().enumerate() {
                    self.bools.insert((i, o), v);
                }
            }
        }
    }

    fn check_wiring(a: &Ainb, base: usize) {
        for i in base..a.els.len() {
            let mut links: [usize; 2] = [0, 0];
            let mut from: Vec<(usize, usize, usize)> = Vec::new();
            for (n, k) in [BOOL, INT].into_iter().enumerate() {
                for g in a.input_ids(i, k) {
                    let x: Input = a.input(k, g).unwrap();
                    if x.src <= -100 {
                        links[n] += 1;
                        from.extend(multi_of(a, i).iter().map(|(e, o)| (k, *e as usize, *o as usize)));
                    } else if x.src >= 0 {
                        links[n] += 1;
                        from.push((k, x.src as usize, x.plug as usize));
                    }
                }
            }
            let name: &str = a.el_name(i);
            assert_eq!([a.params[i].group(BOOL_LINKS).len(), a.params[i].group(INT_LINKS).len()], links, "plugs of {i} {name}");
            assert_eq!(a.params[i].plugs.len(), links[0] + links[1], "{i} {name}");
            for (k, el, out) in from {
                assert!(el < i, "{name} reads a later node");
                assert!(a.out_word(el, k, out).unwrap() & LINKED != 0, "output {out} of {} is read without its read bit", a.el_name(el));
            }
        }
    }

    fn check_defs(a: &Ainb, base: usize, defs: &Byml) {
        for i in base..a.els.len() {
            let name: &str = a.el_name(i);
            let Some(Node::Map(kinds)) = defs.root.get(name).and_then(|d| d.get("Inputs")) else { panic!("{name} is not a logic node of the game") };
            for k in 0..6 {
                for g in a.input_ids(i, k) {
                    let x: Input = a.input(k, g).unwrap();
                    assert!(kinds.iter().any(|(_, v)| v.get(a.s(x.name)).is_some()), "{name} has no input {}", a.s(x.name));
                }
            }
        }
    }

    #[test]
    fn feat_every_need_rule_builds_into_clean_chunked_modules() {
        let Some(mut rf) = real() else { return };
        let was: Vec<u8> = rf.read(GRAPH).unwrap();
        let base: usize = Ainb::parse(&was).unwrap().els.len();
        let defs: Byml = rf.read_byml(DEFS).unwrap();
        let ms: Vec<Member> = members();
        assert!(ms.len() > 2 * CHUNK);
        let mut tags: BS<u16> = BS::new();
        let mods: Vec<(Module, &[Member])> = ms.chunks(CHUNK).map(|part| (module(&was, "test", part, &mut tags).unwrap(), part)).collect();
        assert_eq!(mods.iter().map(|m| &m.0.path).collect::<BS<&String>>().len(), mods.len(), "the same seed never names two graphs alike");
        for (m, part) in &mods {
            let a: Ainb = Ainb::parse(&m.graph).unwrap();
            assert_eq!(audit(&a), Vec::<String>::new());
            assert_eq!(a.write().unwrap(), m.graph);
            assert_eq!(title(&a), Some(stem(&m.path)));
            assert_eq!(a.find_els(SET).len(), part.len() +Ainb::parse(&was).unwrap().find_els(SET).len());
            check_wiring(&a, base);
            check_defs(&a, base, &defs);
            let guids: BS<&[u8]> = a.els.iter().map(|e| &e[0x2c..0x3c]).collect();
            assert_eq!(guids.len(), a.els.len());
        }
        let twice: Vec<Member> = vec![ms[0].clone(), ms[0].clone()];
        assert!(build(&was, &twice, "Logic/x.logic.module.ainb").is_err());
        assert!(build(&was, &[], "Logic/x.logic.module.ainb").is_err());
        assert!(build(&was, &ms[..CHUNK + 1], "Logic/x.logic.module.ainb").is_err());
    }

    #[test]
    fn feat_an_int_sum_is_wired_like_the_one_the_game_ships() {
        let Some(rf) = real() else { return };
        let game: Ainb = Ainb::parse(&rf.read("Logic/MiniGame_HitTarget_e499.logic.module.ainb").unwrap()).unwrap();
        let theirs: usize = game.find_els(ADD)[0];
        let mut a: Ainb = Ainb::parse(&rf.read(GRAPH).unwrap()).unwrap();
        emit_need(&mut Builder::new(&mut a, "test"), &NeedRule::LifeAtMostHalf).unwrap();
        let ours: usize = a.find_els(ADD)[0];
        let plugs = |a: &Ainb, i: usize| -> Vec<(String, usize)> { a.params[i].group(INT_LINKS).iter().map(|p| (a.s(p.b).to_string(), p.extra.len())).collect() };
        assert_eq!(a.params[ours].pl, game.params[theirs].pl);
        assert_eq!(plugs(&a, ours), plugs(&game, theirs));
        assert_eq!(a.role(ours), game.role(theirs));
        assert_eq!(a.els[ours][0x26..0x28], game.els[theirs][0x26..0x28]);
        assert_eq!(a.out_word(ours, INT, 0).unwrap() & LINKED, game.out_word(theirs, INT, 0).unwrap() & LINKED);
    }

    fn cases() -> Vec<(NeedRule, World, bool)> {
        let w: fn() -> World = World::default;
        let mut v: Vec<(NeedRule, World, bool)> = Vec::new();
        for (magic, bottle, max, want) in [(false, true, 0, true), (false, false, 240, false), (true, true, 0, false), (true, true, 240, true), (true, false, 240, false)] {
            v.push((NeedRule::HasEmptyBottle { require_magic: magic }, w().bool(EMPTY_BOTTLE, bottle).int(MAX_MP, max), want));
        }
        for (now, half, below) in [(0, true, true), (6, true, true), (7, false, true), (11, false, true), (12, false, false)] {
            let at: World = w().int(LIFE, now).int(MAX_LIFE, 12);
            v.push((NeedRule::LifeAtMostHalf, at.clone(), half));
            v.push((NeedRule::LifeBelowMax, at.clone(), below));
            v.push((NeedRule::LifeOrMagicAtMostHalf, at.clone(), half));
            v.push((NeedRule::LifeOrMagicAtMostHalf, at.int(MP, 120).int(MAX_MP, 240), true));
        }
        for (now, max, half, below) in [(0, 0, false, false), (120, 240, true, true), (121, 240, false, true), (240, 240, false, false), (240, 480, true, true)] {
            let at: World = w().int(MP, now).int(MAX_MP, max).int(LIFE, 12).int(MAX_LIFE, 12);
            v.push((NeedRule::MagicAtMostHalf, at.clone(), half));
            v.push((NeedRule::MagicBelowMax, at.clone(), below));
            v.push((NeedRule::LifeOrMagicAtMostHalf, at, half));
        }
        for n in [0, 1] {
            v.push((NeedRule::MissingShield("Weapon_Shield_Deku"), w().int("PouchData.Weapon_Shield_Deku.StockNum", n), n == 0));
            v.push((NeedRule::MissingSingleton { owned: Owned::Stock("Test.Stock".to_string()) }, w().int("Test.Stock", n), n == 0));
            v.push((NeedRule::MissingSingleton { owned: Owned::Flag("Test.Flag".to_string()) }, w().bool("Test.Flag", n == 1), n == 0));
            v.push((NeedRule::UpgradeNotMaxed { top: "Test.Top".to_string() }, w().bool("Test.Top", n == 1), n == 0));
        }
        for r in rules() {
            let NeedRule::AmmoBelow { kind, bound } = r else { continue };
            let sizes: Vec<(Option<String>, i32)> = match kind.bagless() {
                Some(n) => vec![(None, n)],
                None => kind.tiers().into_iter().map(|(f, n)| (Some(f), n)).collect(),
            };
            for (bag, cap) in sizes {
                for stock in 0..=cap {
                    let mut at: World = w().int(&kind.stock(), stock);
                    if let Cap::Flag(f) = kind.cap() {
                        at = at.int(&f, cap);
                    }
                    if let Some(b) = &bag {
                        v.push((NeedRule::AmmoBelow { kind, bound }, at.clone(), false));
                        at = at.bool(b, true);
                    }
                    v.push((NeedRule::AmmoBelow { kind, bound }, at, stock <= bound.most(cap)));
                }
            }
        }
        v
    }

    #[test]
    fn feat_every_need_rule_reads_true_at_exactly_its_threshold() {
        let Some(rf) = real() else { return };
        let was: Ainb = Ainb::parse(&rf.read(GRAPH).unwrap()).unwrap();
        for (rule, mut w, want) in cases() {
            let mut a: Ainb = was.clone();
            let out: BoolOut = emit_need(&mut Builder::new(&mut a, "test"), &rule).unwrap();
            let mut s: Sim = Sim::new(&a, was.els.len());
            s.frame(&mut w);
            assert_eq!(s.bools[&(out.el, out.out as usize)], want, "{rule:?} {:?} {:?}", w.ints, w.bools);
        }
    }

    #[test]
    fn feat_one_actor_appears_and_the_choice_never_changes() {
        let Some(rf) = real() else { return };
        let was: Ainb = Ainb::parse(&rf.read(GRAPH).unwrap()).unwrap();
        let mut a: Ainb = was.clone();
        let mut g: Builder = Builder::new(&mut a, "test");
        let pulse: BoolOut = g.flag(TRIGGER).unwrap();
        emit_pair_dispatch(&mut g, pulse, &NeedRule::LifeBelowMax, "Obj_P", "Obj_F", Some("Test.Done")).unwrap();
        assert_eq!(audit(&a), Vec::<String>::new());
        check_wiring(&a, was.els.len());
        for need in [true, false] {
            for held in [1, FRAMES] {
                for flip in 0..FRAMES {
                    let mut w: World = World::default().int(MAX_LIFE, 12);
                    let mut s: Sim = Sim::new(&a, was.els.len());
                    w.ints.insert(LIFE.to_string(), if need { 4 } else { 12 });
                    s.frame(&mut w);
                    assert!(s.made.is_empty(), "nothing appears before the trigger");
                    for f in 0..FRAMES {
                        w.bools.insert(TRIGGER.to_string(), f < held);
                        if f == flip {
                            w.ints.insert(LIFE.to_string(), if need { 12 } else { 4 });
                        }
                        s.frame(&mut w);
                        assert!(s.made.len() < 2, "both actors appeared");
                    }
                    assert_eq!(s.made.len(), 1);
                    if flip > SAMPLE as usize {
                        assert_eq!(s.made.contains("Obj_P"), need, "a change at frame {flip} came after the choice");
                    }
                    assert!(!w.bools.contains_key("Test.Done"));
                    w.dead.insert(s.made.iter().next().unwrap().clone());
                    s.frame(&mut w);
                    assert_eq!(w.bools.get("Test.Done"), Some(&true));
                    assert_eq!(s.made.len(), 1);
                }
            }
        }
    }

    #[test]
    fn feat_a_free_pair_settles_on_load_and_stays_gone_once_taken() {
        let Some(rf) = real() else { return };
        let was: Vec<u8> = rf.read(GRAPH).unwrap();
        let base: usize = Ainb::parse(&was).unwrap().els.len();
        let m: Member = Member { primary: "Obj_P".to_string(), fallback: "Obj_F".to_string(), rule: NeedRule::LifeBelowMax, flag: "Test.Done".to_string() };
        let a: Ainb = Ainb::parse(&build(&was, &[m], "Logic/x.logic.module.ainb").unwrap()).unwrap();
        for (life, done, want) in [(4, false, Some("Obj_P")), (12, false, Some("Obj_F")), (4, true, None), (12, true, None)] {
            let mut w: World = World::default().int(LIFE, life).int(MAX_LIFE, 12).bool("Test.Done", done);
            let mut s: Sim = Sim::new(&a, base);
            for _ in 0..FRAMES {
                s.frame(&mut w);
            }
            assert_eq!(s.made.iter().map(String::as_str).collect::<Vec<&str>>(), want.into_iter().collect::<Vec<&str>>());
        }
    }
}
