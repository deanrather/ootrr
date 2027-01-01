use std::collections::{BTreeMap as BM, BTreeSet as BS};
use std::path::Path as P;

use crate::bfevfl::flow::NONE;
use crate::bfevfl::{idx, Bf, Case, Cont, Entry, Flow, Kind, Val};
use crate::bombchu_bag::guard::{is_window, pack_of, refuse};
use crate::error::{Error as E, Res};
use crate::flags::hash_name;
use crate::flow_locations::{dict_id, path_of, StagedFile};
use crate::item_pool::need::{for_check, stock_flag, AmmoBound, AmmoKind, NeedRule, Owned, PairSpec};
use crate::pickup_tiers::{action_is, next_of, reach, with_next, GETS, NAME, SETTLE};
use crate::progressive::{ensure, entry_name, give, set_next, with_item, BIG_FLOW, ROOT_ENTRY, SMALL_FLOW};
use crate::romfs::Romfs;
use crate::settings::seed::SeedFile;
use crate::slice::chest_targets::Target;
use crate::slice::data::{Data, Ev, Item};
use crate::slice::skull_edit::Drop as Skull;
use crate::slice::support::Plan;
use crate::staging::Out;
use crate::start_state::slot;

pub const PREFIX: &str = "OOTRRPair";
const KEY: &str = "Pair";
const DATA: &str = "GameDataActor";
const POUCH: &str = "PouchSystemActor";
const GUEST: &str = "PouchContentGuestPerformer";
const WAITER: &str = "EventSystemActor";
const GOT: &str = "EventQueryCheckIsGet";
const IS_BOOL: &str = "EventQueryIsGameDataBool";
const IS_INT: &str = "EventQueryIsGameDataInt";
const IS_TEXT: &str = "EventQueryIsGameDataString64";
const COMPARE: &str = "EventQueryCompareGameDataInt";
const LESS: i32 = 4;
const EXISTS: &str = "EventQueryIsExistInPouch";
const EMPTY: &str = "EventQueryIsAnyBottleEmpty";
const ADD: &str = "EventTriggerAddOrRemovePouchContent";
const SET_TEXT: &str = "EventTriggerSetGameDataString64";
const SET_NAME: &str = "EventTriggerSetOwnNameToMessage";
const WAIT: &str = "EventWait";
const HEAL_FLOW: &str = "Dm_SY_Get";
const HEAL: &str = "CheckHeart";
pub(crate) const LIFE: &str = "PlayerStatus.Life";
pub(crate) const MAX_LIFE: &str = "PlayerStatus.MaxLife";
pub(crate) const MP: &str = "PlayerStatus.MP";
pub(crate) const MAX_MP: &str = "PlayerStatus.MPMax";
const METER: i32 = 240;
const HEART: i32 = 4;
const HEARTS: i32 = 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pair {
    pub primary: String,
    pub fallback: String,
    pub rule: NeedRule,
    pub refill: Option<AmmoKind>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Site {
    pub location: String,
    pub file: String,
    pub index: usize,
    pub event: String,
    pub param: String,
    pub pair: Pair,
    pub sold: Option<&'static str>,
    pub shown: bool,
    pub held: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cow {
    pub flag: String,
    pub main: usize,
    pub pair: Pair,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loot {
    pub actor: String,
    pub pair: Pair,
    pub tiers: Option<(String, String)>,
}

impl Pair {
    pub fn of(d: &Data, s: &PairSpec) -> Res<Pair> {
        let actor = |n: &str| d.item(n).and_then(|i| i.actor.clone());
        let fallback: String = actor(&s.fallback).ok_or_else(|| E::Msg(format!("item pool: the fallback {} has no item actor", s.fallback)))?;
        Ok(Pair { primary: actor(&s.primary).unwrap_or_default(), fallback, rule: s.rule.clone(), refill: s.refill_ammo })
    }

    pub fn with_actor(&self, actor: &str) -> Pair {
        Pair { primary: actor.to_string(), ..self.clone() }
    }

    pub fn key(&self) -> String {
        format!("{KEY}{:08x}", hash_name(&format!("{self:?}")))
    }
}

fn credited(i: &Item) -> bool {
    matches!(i.kind.as_str(), "BossKey" | "GanonBossKey" | "BossSoul" | "EnemySoul")
}

pub fn all(d: &Data, p: &Plan, seed: &SeedFile) -> Res<BM<String, Pair>> {
    let mut out: BM<String, Pair> = BM::new();
    for (loc, item) in &seed.placements {
        if let Some(s) = for_check(d, p, seed, loc, item) {
            out.insert(loc.clone(), Pair::of(d, &s)?);
        }
    }
    Ok(out)
}

pub fn chests(d: &Data, seed: &SeedFile, pairs: &BM<String, Pair>) -> BM<String, Pair> {
    pairs.iter().filter(|(l, _)| seed.placements.get(*l).and_then(|i| d.item(i)).is_some_and(|i| !credited(i))).map(|(l, x)| (l.clone(), x.clone())).collect()
}

pub fn asks(hash: u64, ev: Option<Ev>) -> bool {
    hash == crate::slice::treasure::FIRST || ev != Some(Ev::Keep) || crate::special::sized(hash).is_some()
}

pub fn routes(d: &Data, ts: &[Target], chests: &BM<String, Pair>) -> BM<u64, Pair> {
    let ground = |t: &Target| d.cat.by_name(&t.name).is_none_or(|l| crate::slice::pickups::is_world(l) || (l.kind == "bossheart" && !t.heart_chest));
    ts.iter().filter(|t| t.family.is_none() && t.key.is_none() && asks(t.hash, t.ev) && !ground(t)).filter_map(|t| chests.get(&t.name).map(|x| (t.hash, x.with_actor(&t.new_actor)))).collect()
}

pub fn entries(d: &Data, seed: &SeedFile, pairs: &BM<String, Pair>) -> BM<String, Pair> {
    let mut out: BM<String, Pair> = BM::new();
    for (loc, x) in pairs {
        let Some(i) = seed.placements.get(loc).and_then(|i| d.item(i)) else {
            continue;
        };
        let name: Option<String> = match i.kind.as_str() {
            "BossSoul" | "EnemySoul" => crate::boss_souls::of_item(&i.name).map(|b| crate::boss_souls::chest::entry_name(b.tag)),
            "BossKey" | "GanonBossKey" => i.dungeon.as_deref().and_then(crate::dungeon_grant::struct_of).map(|k| crate::dungeon_grant::entry_name(crate::dungeon_grant::Kind::Boss, k)),
            _ => d.family(&i.name).map(entry_name),
        };
        if let Some(n) = name {
            out.insert(n, x.clone());
        }
    }
    out
}

pub fn sites(d: &Data, seed: &SeedFile, pairs: &BM<String, Pair>) -> Vec<Site> {
    use crate::flow_extra::{cows, frogs, scripted, MEDIGORON, MEDIGORON_SELLS, MEDIGORON_SOLD};
    let mut out: Vec<Site> = Vec::new();
    for (loc, pair) in pairs {
        let (Some(l), Some(item)) = (d.flow.by_name(loc), seed.placements.get(loc)) else {
            continue;
        };
        if !crate::slice::edit::is_sale(d, loc) || (!l.supported && !l.gated) || loc == crate::slice::tcg_keys::SALESMAN || cows::is(loc) || scripted(loc) || crate::scrubs_b::is_b(l) || crate::scrubs_a::home(d, loc, item) {
            continue;
        }
        let priced: bool = crate::slice::flow_rules::priced_loc(l);
        let held: bool = crate::gift_keys::spot(d, loc) && d.item(item).is_some_and(credited);
        for e in l.edits.iter().filter(|e| !crate::scrubs_b::flow::is_sale(e.index, &e.event)) {
            let (param, sold): (&str, Option<&'static str>) = if loc == MEDIGORON { (MEDIGORON_SELLS, Some(MEDIGORON_SOLD)) } else { (&e.param, priced.then_some(crate::scrubs_b::flow::BOUGHT)) };
            for file in std::iter::once(&e.file).chain(e.also.iter()) {
                out.push(Site {
                    location: loc.clone(),
                    file: file.clone(),
                    index: e.index,
                    event: e.event.clone(),
                    param: param.to_string(),
                    pair: pair.clone(),
                    sold,
                    shown: e.role == "display" || frogs::is(loc),
                    held,
                });
            }
        }
    }
    out
}

pub fn cows(pairs: &BM<String, Pair>) -> Res<BM<String, Vec<Cow>>> {
    let mut out: BM<String, Vec<Cow>> = BM::new();
    for (loc, pair) in pairs.iter().filter(|(l, _)| crate::flow_extra::cows::is(l)) {
        let (file, flag, main): (String, String, usize) = crate::flow_extra::cows::gate_of(loc).ok_or_else(|| E::Msg(format!("{loc} has no once grant edit")))?;
        out.entry(file).or_default().push(Cow { flag, main, pair: pair.clone() });
    }
    Ok(out)
}

fn strict(r: &NeedRule) -> u8 {
    match r {
        NeedRule::AmmoBelow { bound: AmmoBound::AtMostQuarter | AmmoBound::Below(_), .. } => 3,
        NeedRule::AmmoBelow { bound: AmmoBound::AtMostHalf, .. } => 2,
        NeedRule::AmmoBelow { bound: AmmoBound::AtMostThreeQuarters, .. } => 1,
        _ => 0,
    }
}

pub fn loot(d: &Data, pairs: &BM<String, Pair>, drops: &[Skull], fixed: &BM<String, String>) -> Res<Vec<Loot>> {
    let mut out: BM<String, Loot> = BM::new();
    for s in drops {
        let Some(pair) = pairs.get(&s.name) else {
            continue;
        };
        let tiers: Option<(String, String)> = match d.family(&s.item) {
            Some(f) => {
                let base: String = match fixed.get(&s.name) {
                    Some(a) => a.clone(),
                    None => crate::pickup_tiers::base(f)?.to_string(),
                };
                let top: &str = crate::progressive::tiers(f)?.last().copied().ok_or_else(|| E::Msg(format!("{f} has no tier")))?;
                Some((base, top.to_string()))
            }
            None => None,
        };
        let new: Loot = Loot { actor: s.actor.clone(), pair: pair.clone(), tiers };
        match out.get(&s.actor) {
            Some(old) if strict(&old.pair.rule) <= strict(&new.pair.rule) => {}
            _ => {
                out.insert(s.actor.clone(), new);
            }
        }
    }
    Ok(out.into_values().collect())
}

fn put(f: &mut Flow, kind: Kind) -> Res<u16> {
    match f.events.iter().position(|e| e.name.starts_with(PREFIX) && e.kind == kind) {
        Some(i) => idx(i),
        None => f.push_as(PREFIX, kind),
    }
}

fn ask(f: &mut Flow, actor: &str, query: &str, items: Vec<(&str, Val)>, cases: &[(u32, u16)]) -> Res<u16> {
    let (a, q): (u16, u16) = ensure(f, actor, query)?;
    let cases: Vec<Case> = cases.iter().filter(|c| c.1 != NONE).map(|c| Case { val: c.0, ev: c.1 }).collect();
    let params: Option<Cont> = (!items.is_empty()).then(|| Cont { items: items.into_iter().map(|(k, v)| (k.to_string(), v)).collect() });
    put(f, Kind::Switch { actor: a, query: q, cases, params })
}

fn text(s: &str) -> Val {
    Val::Str(s.to_string())
}

fn got(f: &mut Flow, actor: &str, yes: u16, no: u16) -> Res<u16> {
    ask(f, DATA, GOT, vec![("ActorName", text(actor))], &[(0, yes), (1, no)])
}

fn flagged(f: &mut Flow, name: &str, yes: u16, no: u16) -> Res<u16> {
    match name.strip_prefix("IsGet.") {
        Some(actor) => got(f, actor, yes, no),
        None => ask(f, DATA, IS_BOOL, vec![("Index", Val::Int(-1)), ("GameDataName", text(name))], &[(0, yes), (1, no)]),
    }
}

fn stocked(f: &mut Flow, actor: &str, yes: u16, no: u16) -> Res<u16> {
    ask(f, POUCH, EXISTS, vec![("Num", Val::Int(1)), ("Actor", text(actor))], &[(0, yes), (1, no)])
}

fn number(f: &mut Flow, name: &str, value: i32, less: u16, equal: u16, more: u16) -> Res<u16> {
    ask(f, DATA, IS_INT, vec![("Index", Val::Int(-1)), ("GameDataName", text(name)), ("Value", Val::Int(value))], &[(0, less), (1, equal), (2, more)])
}

fn at_most(f: &mut Flow, name: &str, value: i32, yes: u16, no: u16) -> Res<u16> {
    number(f, name, value, yes, yes, no)
}

fn below(f: &mut Flow, a: &str, b: &str, yes: u16, no: u16) -> Res<u16> {
    ask(f, DATA, COMPARE, vec![("GameDataA", text(a)), ("Operator", Val::Int(LESS)), ("GameDataB", text(b))], &[(0, yes), (1, no)])
}

fn named(f: &mut Flow, value: &str, hit: u16, miss: u16) -> Res<u16> {
    ask(f, DATA, IS_TEXT, vec![("GameDataName", text(NAME)), ("Index", Val::Int(-1)), ("Value", text(value))], &[(0, hit), (1, miss)])
}

fn search(f: &mut Flow, name: &str, steps: &[(i32, u16)]) -> Res<u16> {
    match steps {
        [] => Err(E::Format("item pool: a search needs a step")),
        [one] => Ok(one.1),
        _ => {
            let mid: usize = steps.len() / 2;
            let low: u16 = search(f, name, &steps[..mid])?;
            let high: u16 = search(f, name, &steps[mid..])?;
            number(f, name, steps[mid].0, low, high, high)
        }
    }
}

fn half_life(f: &mut Flow, yes: u16, no: u16) -> Res<u16> {
    let mut steps: Vec<(i32, u16)> = Vec::new();
    for max in (1..=HEARTS).map(|h| h * HEART) {
        steps.push((max, at_most(f, LIFE, max / 2, yes, no)?));
    }
    search(f, MAX_LIFE, &steps)
}

fn half_magic(f: &mut Flow, yes: u16, no: u16) -> Res<u16> {
    let one: u16 = at_most(f, MP, METER / 2, yes, no)?;
    let two: u16 = at_most(f, MP, METER, yes, no)?;
    search(f, MAX_MP, &[(0, no), (METER, one), (METER * 2, two)])
}

pub fn need(f: &mut Flow, rule: &NeedRule, yes: u16, no: u16) -> Res<u16> {
    match rule {
        NeedRule::HasEmptyBottle { require_magic } => {
            let bottle: u16 = ask(f, POUCH, EMPTY, Vec::new(), &[(0, yes), (1, no)])?;
            if *require_magic { number(f, MAX_MP, 1, no, bottle, bottle) } else { Ok(bottle) }
        }
        NeedRule::LifeAtMostHalf => half_life(f, yes, no),
        NeedRule::MagicAtMostHalf => half_magic(f, yes, no),
        NeedRule::LifeOrMagicAtMostHalf => {
            let magic: u16 = half_magic(f, yes, no)?;
            half_life(f, yes, magic)
        }
        NeedRule::LifeBelowMax => below(f, LIFE, MAX_LIFE, yes, no),
        NeedRule::MagicBelowMax => below(f, MP, MAX_MP, yes, no),
        NeedRule::MissingShield(actor) => stocked(f, actor, no, yes),
        NeedRule::MissingSingleton { owned: Owned::Flag(name) } | NeedRule::UpgradeNotMaxed { top: name } => flagged(f, name, no, yes),
        NeedRule::MissingSingleton { owned: Owned::Stock(name) } => {
            let actor: &str = name.strip_prefix("PouchData.").and_then(|n| n.strip_suffix(".StockNum")).filter(|a| stock_flag(a) == *name).ok_or_else(|| E::Msg(format!("item pool: {name} is not a pouch count")))?;
            stocked(f, actor, no, yes)
        }
        NeedRule::AmmoBelow { kind, bound } => {
            let stock: String = kind.stock();
            if let Some(cap) = kind.bagless() {
                return at_most(f, &stock, bound.most(cap), yes, no);
            }
            let mut at: u16 = no;
            for (flag, cap) in kind.tiers() {
                let room: u16 = at_most(f, &stock, bound.most(cap), yes, no)?;
                at = flagged(f, &flag, room, at)?;
            }
            Ok(at)
        }
    }
}

fn pouch(f: &mut Flow, actor: &str, num: i32, names: bool, next: u16) -> Res<u16> {
    let (a, x): (u16, u16) = slot(f, POUCH, ADD)?;
    let c: Cont = Cont {
        items: vec![
            ("Num".to_string(), Val::Int(num)),
            ("IsEquipDIrect".to_string(), Val::Bool(0)),
            ("IsSetMessageTargetActorName".to_string(), Val::Bool(u32::from(names))),
            ("Actor".to_string(), text(actor)),
            ("IsGetEvent".to_string(), Val::Bool(0)),
        ],
    };
    f.push_as(PREFIX, Kind::Action { next, actor: a, act: x, params: Some(c) })
}

fn settle(f: &mut Flow, next: u16) -> Res<u16> {
    let (a, x): (u16, u16) = slot(f, WAITER, WAIT)?;
    let c: Cont = Cont { items: vec![("IsWaitEnd".to_string(), Val::Bool(1)), ("Frames".to_string(), Val::Int(SETTLE))] };
    f.push_as(PREFIX, Kind::Action { next, actor: a, act: x, params: Some(c) })
}

fn top_up(f: &mut Flow, refill: Option<AmmoKind>, next: u16) -> Res<u16> {
    match refill.and_then(|k| k.tiers().last().map(|t| (k, t.1))) {
        Some((k, cap)) => pouch(f, k.actor(), cap, false, next),
        None => Ok(next),
    }
}

fn list_calls(f: &mut Flow, from: usize, gone: Option<u16>) -> Res<()> {
    let mut calls: Vec<u16> = Vec::new();
    for i in from..f.events.len() {
        if matches!(f.events[i].kind, Kind::Sub { .. }) {
            calls.push(idx(i)?);
        }
    }
    for k in 0..f.entries.len() {
        let r: BS<u16> = reach(&f.events, f.entries[k].main);
        if let Some(g) = gone {
            f.entries[k].subs.retain(|s| *s != g);
        }
        for c in calls.iter().filter(|c| r.contains(c)) {
            if !f.entries[k].subs.contains(c) {
                f.entries[k].subs.push(*c);
            }
        }
    }
    Ok(())
}

fn swap(k: &mut Kind, from: u16, to: u16) {
    let one = |x: &mut u16| {
        if *x == from {
            *x = to;
        }
    };
    match k {
        Kind::Action { next, .. } | Kind::Sub { next, .. } | Kind::Join { next } => one(next),
        Kind::Switch { cases, .. } | Kind::SubSwitch { cases, .. } => cases.iter_mut().for_each(|c| one(&mut c.ev)),
        Kind::Fork { join, forks } => {
            one(join);
            forks.iter_mut().for_each(one);
        }
        Kind::Label { .. } => {}
    }
}

pub struct Spot<'a> {
    pub index: usize,
    pub param: &'a str,
    pub sold: Option<&'a str>,
    pub shown: bool,
    pub held: bool,
}

pub fn place(f: &mut Flow, at: &Spot, base: &Kind, x: &Pair) -> Res<()> {
    let old: usize = f.events.len();
    let here: u16 = idx(at.index)?;
    let items: &[(String, Val)] = base.params().map(|c| c.items.as_slice()).unwrap_or_default();
    let named: Vec<&str> = items.iter().filter(|(k, _)| k == "ActorName" || k == "DisplayItemActor").filter_map(|(_, v)| if let Val::Str(s) = v { Some(s.as_str()) } else { None }).collect();
    let mut other: Kind = with_item(base, at.param, &x.fallback, &named)?;
    if let (false, Some(kind), Some(then)) = (at.shown, x.refill, next_of(&other)) {
        let mut more: u16 = top_up(f, Some(kind), then)?;
        if let Some(flag) = at.sold {
            more = flagged(f, flag, more, then)?;
        }
        set_next(&mut other, more)?;
    }
    let no: u16 = f.push_as(PREFIX, other)?;
    if at.held {
        let root: u16 = need(f, &x.rule, here, no)?;
        for e in f.events.iter_mut().take(old) {
            swap(&mut e.kind, here, root);
        }
        for e in f.entries.iter_mut().filter(|e| e.main == here) {
            e.main = root;
        }
        return list_calls(f, old, None);
    }
    let kept: Kind = f.events.get(at.index).ok_or_else(|| E::Msg(format!("event index {} is out of range", at.index)))?.kind.clone();
    let keep: u16 = f.push_as(PREFIX, kept)?;
    let root: u16 = need(f, &x.rule, keep, no)?;
    f.events[at.index].kind = f.events[usize::from(root)].kind.clone();
    if usize::from(root) + 1 == f.events.len() {
        f.events.pop();
    }
    list_calls(f, old, Some(here))
}

pub fn base_of(f: &Flow, s: &Site) -> Res<Kind> {
    let e: &crate::bfevfl::Event = f.events.get(s.index).ok_or_else(|| E::Msg(format!("event index {} is out of range", s.index)))?;
    if e.name != s.event {
        return Err(E::Msg(format!("event {} is named {} and not {}, the game files differ", s.index, e.name, s.event)));
    }
    Ok(e.kind.clone())
}

pub fn place_site(f: &mut Flow, s: &Site, base: &Kind) -> Res<()> {
    place(f, &Spot { index: s.index, param: &s.param, sold: s.sold, shown: s.shown, held: s.held }, base, &s.pair)
}

#[derive(Clone, Debug, Default)]
pub struct Pairs {
    pub sites: Vec<Site>,
    pub cows: BM<String, Vec<Cow>>,
}

impl Pairs {
    pub fn files(&self) -> BS<&String> {
        self.sites.iter().map(|s| &s.file).chain(self.cows.keys()).collect()
    }

    pub fn bases(&self, f: &Flow, file: &str) -> Res<Vec<(&Site, Kind)>> {
        self.sites.iter().filter(|s| s.file == file).map(|s| base_of(f, s).map(|k| (s, k)).map_err(|e| E::Msg(format!("{}: {e}", s.location)))).collect()
    }

    pub fn place(&self, f: &mut Flow, file: &str, bases: &[(&Site, Kind)]) -> Res<()> {
        for (s, base) in bases {
            place_site(f, s, base).map_err(|e| E::Msg(format!("{}: {e}", s.location)))?;
        }
        for c in self.cows.get(file).into_iter().flatten() {
            place_cow(f, c)?;
        }
        Ok(())
    }
}

pub fn stage_shared(rf: &mut Romfs, files: &mut Vec<StagedFile>, d: &Data, pairs: &BM<String, Pair>) -> Res<()> {
    use crate::scrubs_b::flow::{is_sale, BOUGHT, FILE, ROWS, SALE};
    let Some((loc, x)) = pairs.iter().find(|(l, _)| d.flow.by_name(l).is_some_and(|l| !crate::scrubs_b::is_b(l) && l.edits.iter().any(|e| is_sale(e.index, &e.event)))) else {
        return Ok(());
    };
    let edit = |raw: &[u8]| -> Res<Vec<u8>> {
        let mut b: Bf = Bf::parse(raw)?;
        let f: &mut Flow = b.flows.first_mut().ok_or(E::Format("item pool: the scrub flow file holds no flow"))?;
        let own: bool = f.events.get(SALE.0).and_then(|e| e.kind.params()).is_some_and(|c| matches!(c.get("ActorName"), Some(Val::Str(_))));
        let ((index, event), param): ((usize, &str), &str) = if own { (SALE, "ActorName") } else { (ROWS[0], "SaleActor") };
        let s: Site = Site { location: loc.clone(), file: FILE.to_string(), index, event: event.to_string(), param: param.to_string(), pair: x.clone(), sold: Some(BOUGHT), shown: false, held: false };
        let base: Kind = base_of(f, &s)?;
        place_site(f, &s, &base)?;
        b.write_checked()
    };
    let path: String = path_of(FILE);
    match files.iter_mut().find(|s| s.path == path) {
        Some(s) => {
            let out: Vec<u8> = edit(&rf.zs.decompress(&s.z)?)?;
            s.z = crate::zs::compress_raw(&out, dict_id(&s.z))?;
            s.new = out.len();
        }
        None => {
            let o: Out = crate::staging::rewrite(rf, &path, edit)?;
            files.push(StagedFile { path: o.path, z: o.z, old: o.old, new: o.new });
        }
    }
    Ok(())
}

fn first_give(f: &Flow, from: u16, param: &str) -> Option<Kind> {
    reach(&f.events, from).into_iter().map(|i| &f.events[usize::from(i)].kind).find(|k| matches!(k, Kind::Sub { .. }) && k.params().is_some_and(|c| c.get(param).is_some())).cloned()
}

pub fn place_cow(f: &mut Flow, c: &Cow) -> Res<()> {
    const PARAM: &str = "ActorName";
    let bad = || E::Msg(format!("item pool: {} sets no {} before a give", f.name, c.flag));
    let set: Kind = f
        .events
        .iter()
        .map(|e| &e.kind)
        .find(|k| matches!(k, Kind::Action { .. }) && k.params().is_some_and(|p| p.get("GameDataName") == Some(&text(&c.flag)) && p.get("Value").is_some()))
        .cloned()
        .ok_or_else(bad)?;
    let grant: u16 = next_of(&set).ok_or_else(bad)?;
    let base: Kind = match f.events.get(usize::from(grant)).map(|e| &e.kind) {
        Some(k @ Kind::Sub { .. }) => k.clone(),
        Some(Kind::Switch { cases, .. }) => cases.iter().find_map(|x| first_give(f, x.ev, PARAM)).ok_or_else(bad)?,
        _ => return Err(bad()),
    };
    let base: Kind = with_next(&base, idx(c.main)?);
    place(f, &Spot { index: usize::from(grant), param: PARAM, sold: None, shown: false, held: false }, &base, &c.pair)
}

fn rupee(f: &mut Flow, x: &Pair) -> Res<u16> {
    let at: u16 = give(f, &x.fallback)?;
    let more: u16 = top_up(f, x.refill, NONE)?;
    set_next(&mut f.events[usize::from(at)].kind, more)?;
    Ok(at)
}

pub fn chest(f: &mut Flow, key: &str, x: &Pair) -> Res<()> {
    let name: String = entry_name(key);
    if f.entries.iter().any(|e| e.name == name) {
        return Ok(());
    }
    let pad: u16 = f.entries.iter().find(|e| e.name == ROOT_ENTRY).map(|e| e.pad).ok_or(E::Format("item pool: the chest flow has no Success_ entry"))?;
    let keep: u16 = give(f, &x.primary)?;
    let no: u16 = rupee(f, x)?;
    let main: u16 = need(f, &x.rule, keep, no)?;
    f.entries.push(Entry { name, subs: vec![keep, no], vars: Vec::new(), main, pad });
    Ok(())
}

pub fn prefix(f: &mut Flow, entry: &str, x: &Pair) -> Res<bool> {
    let Some(k) = f.entries.iter().position(|e| e.name == entry) else {
        return Ok(false);
    };
    let old: u16 = f.entries[k].main;
    if f.events.get(usize::from(old)).is_some_and(|e| e.name.starts_with(PREFIX)) {
        return Ok(false);
    }
    let no: u16 = rupee(f, x)?;
    let main: u16 = need(f, &x.rule, old, no)?;
    f.entries[k].main = main;
    f.entries[k].subs.push(no);
    Ok(true)
}

pub fn wrapped(f: &mut Flow, name: &str, inner: &str, x: &Pair) -> Res<()> {
    if f.entries.iter().any(|e| e.name == name) {
        return Ok(());
    }
    let pad: u16 = f.entries.iter().find(|e| e.name == inner).map(|e| e.pad).ok_or_else(|| E::Msg(format!("item pool: the flow has no {inner} entry")))?;
    let call = |content: Val| Kind::Sub { next: NONE, params: Some(Cont { items: vec![("ContentName".to_string(), content)] }), flow: String::new(), entry: inner.to_string() };
    let keep: u16 = f.push_as(PREFIX, call(Val::Arg("ContentName".to_string())))?;
    let more: u16 = top_up(f, x.refill, NONE)?;
    let no: u16 = f.push_as(PREFIX, with_next(&call(text(&x.fallback)), more))?;
    let main: u16 = need(f, &x.rule, keep, no)?;
    f.entries.push(Entry { name: name.to_string(), subs: vec![keep, no], vars: Vec::new(), main, pad });
    Ok(())
}

pub fn stage_entries(rf: &mut Romfs, outs: &mut Vec<Out>, want: &BM<String, Pair>) -> Res<()> {
    if want.is_empty() {
        return Ok(());
    }
    for path in [SMALL_FLOW, BIG_FLOW] {
        if !outs.iter().any(|o| o.path == path) {
            continue;
        }
        crate::dungeon_grant::merge(rf, outs, path, |raw: &[u8]| {
            let mut b: Bf = Bf::parse(raw)?;
            let f: &mut Flow = b.flows.first_mut().ok_or(E::Format("item pool: the chest flow file has no flow"))?;
            for (name, x) in want {
                prefix(f, name, x)?;
            }
            b.write_checked()
        })?;
    }
    Ok(())
}

fn refused(f: &mut Flow, window: &Kind, own: &Kind, x: &Loot, then: u16) -> Res<u16> {
    let mut next: u16 = top_up(f, x.pair.refill, then)?;
    if let Some((base, top)) = x.tiers.as_ref().filter(|(base, top)| base != top) {
        next = pouch(f, top, 1, false, next)?;
        next = pouch(f, base, -1, false, next)?;
        next = settle(f, next)?;
    }
    next = f.push_as(PREFIX, with_next(own, next))?;
    next = f.push_as(PREFIX, with_next(window, next))?;
    pouch(f, &x.pair.fallback, 1, true, next)
}

pub fn patch_get(f: &mut Flow, at: usize, name: &str, loot: &[Loot]) -> Res<bool> {
    if loot.is_empty() || f.events.iter().any(|e| e.name.starts_with(PREFIX)) {
        return Ok(false);
    }
    if f.events.get(at).map(|e| e.name.as_str()) != Some(name) || !action_is(f, at, GUEST, "EventTriggerAddOwnToPouch") {
        return Err(E::Msg(format!("item pool: event {at} of {} is not the pouch add {name}, the game files differ", f.name)));
    }
    let set: usize = (0..f.events.len()).find(|&i| action_is(f, i, GUEST, SET_NAME)).ok_or_else(|| E::Msg(format!("item pool: {} never names the picked item", f.name)))?;
    let after: u16 = next_of(&f.events[set].kind).ok_or(E::Format("item pool: the name event has no next"))?;
    let window: Kind = f.events.iter().map(|e| &e.kind).find(|k| is_window(k)).cloned().ok_or_else(|| E::Msg(format!("item pool: {} opens no get window", f.name)))?;
    let own: Kind = f.events[at].kind.clone();
    let then: u16 = next_of(&own).ok_or(E::Format("item pool: the pouch add has no next"))?;
    let old: usize = f.events.len();
    let rename: u16 = f.push_as(PREFIX, with_next(&f.events[set].kind.clone(), after))?;
    let mut hits: Vec<(String, u16)> = Vec::new();
    for x in loot {
        let mut no: u16 = refused(f, &window, &own, x, then)?;
        if let (NeedRule::AmmoBelow { kind, .. }, Some((n, ammo))) = (&x.pair.rule, pack_of(&x.pair.primary)) {
            let bare: u16 = refuse(f, &window, &own, n, ammo, then, Some(&x.pair.fallback))?;
            let mut owns: u16 = bare;
            for (flag, _) in kind.tiers() {
                owns = flagged(f, &flag, no, owns)?;
            }
            no = owns;
        }
        hits.push((x.actor.clone(), need(f, &x.pair.rule, rename, no)?));
    }
    let mut miss: u16 = rename;
    for (actor, hit) in hits.iter().rev() {
        miss = named(f, actor, *hit, miss)?;
    }
    let (a, s): (u16, u16) = slot(f, DATA, SET_TEXT)?;
    let copy: Cont = Cont { items: vec![("GameDataName".to_string(), text(NAME)), ("Value".to_string(), Val::Arg("ActorName".to_string())), ("Index".to_string(), Val::Int(-1))] };
    let waited: u16 = settle(f, miss)?;
    miss = f.push_as(PREFIX, Kind::Action { next: waited, actor: a, act: s, params: Some(copy) })?;
    for (actor, hit) in hits.iter().rev() {
        miss = named(f, actor, *hit, miss)?;
    }
    let first: u16 = settle(f, miss)?;
    set_next(&mut f.events[set].kind, first)?;
    list_calls(f, old, None)?;
    Ok(true)
}

pub fn patch_heal(f: &mut Flow, loot: &[Loot]) -> Res<bool> {
    let heals = |r: &NeedRule| matches!(r, NeedRule::LifeAtMostHalf | NeedRule::MagicAtMostHalf | NeedRule::LifeOrMagicAtMostHalf);
    let names: BS<&str> = loot.iter().filter(|x| heals(&x.pair.rule)).map(|x| x.pair.fallback.as_str()).collect();
    if names.is_empty() {
        return Ok(false);
    }
    let k: usize = f.entries.iter().position(|e| e.name == HEAL).ok_or_else(|| E::Msg(format!("item pool: {} has no {HEAL}", f.name)))?;
    let mut at: u16 = f.entries[k].main;
    for n in names {
        at = named(f, n, NONE, at)?;
    }
    f.entries[k].main = at;
    Ok(true)
}

pub fn stage_loot(rf: &mut Romfs, late: &mut Vec<Out>, work: &P, loot: &[Loot]) -> Res<()> {
    if loot.is_empty() {
        return Ok(());
    }
    for (flow, i, name) in GETS {
        crate::story_skip::stage_late(rf, late, work, flow, |b| {
            let f: &mut Flow = b.flows.iter_mut().find(|f| f.name == flow).ok_or_else(|| E::Msg(format!("item pool: no {flow} flow")))?;
            if patch_get(f, i, name, loot)? && flow == HEAL_FLOW {
                patch_heal(f, loot)?;
            }
            Ok(())
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap as HM;
    use std::path::PathBuf as PB;

    use super::*;
    use crate::flow_extra::sim::{broken, granted, run, run_args, sim, Scene};
    use crate::flow_locations::{stage_paired, Choice, Opts, Stage};
    use crate::flow_sim::run::{lines, End, Fin, Sim};

    const CHEST: &str = "Dm_SY_TreasureboxSmall";
    const PRIMARY: &str = "Item_Boomerang";
    const RUPEE: &str = "TBox_Rupee_Gold";
    const PURPLE: &str = "TBox_Rupee_Purple";
    const MONEY: &str = "PlayerStatus.CurrentRupee";
    const HALF: AmmoBound = AmmoBound::AtMostHalf;
    const MOST: AmmoBound = AmmoBound::AtMostThreeQuarters;
    const ANY: AmmoBound = AmmoBound::BelowMax;
    const BOUNDS: [AmmoBound; 5] = [HALF, MOST, ANY, AmmoBound::AtMostQuarter, AmmoBound::Below(5)];

    type Look = (Vec<(String, String)>, Vec<(String, i64)>);

    fn root() -> Option<PB> {
        let p: PB = ootrr_game::test_romfs::path();
        if p.join("Pack").join("ZsDic.pack.zs").is_file() {
            return Some(p);
        }
        eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
        None
    }

    fn vanilla(rf: &mut Romfs, name: &str) -> Bf {
        Bf::parse(&rf.read_zs(&path_of(&format!("{name}.bfevfl"))).unwrap()).unwrap()
    }

    fn back(b: &Bf) -> Flow {
        let mut out: Bf = Bf::parse(&b.write_checked().unwrap()).unwrap();
        let f: Flow = out.flows.remove(0);
        assert_eq!(crate::dungeon_credit::sound(&f), Vec::<String>::new(), "{}", f.name);
        f
    }

    fn pair(rule: NeedRule, refill: Option<AmmoKind>) -> Pair {
        Pair { primary: PRIMARY.to_string(), fallback: if refill.is_some() { PURPLE } else { RUPEE }.to_string(), rule, refill }
    }

    fn single() -> Pair {
        pair(NeedRule::MissingSingleton { owned: Owned::Flag(format!("IsGet.{PRIMARY}")) }, None)
    }

    fn body(life: i32, max: i32, mp: i32, meter: i32) -> Look {
        ([(LIFE, life), (MAX_LIFE, max), (MP, mp), (MAX_MP, meter)].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), Vec::new())
    }

    fn bottles(held: &[&str], meter: i32) -> Look {
        let mut out: Look = body(12, 12, 0, meter);
        for (k, x) in ["A", "B", "C", "D", "E"].iter().enumerate() {
            let at: String = format!("PlayerStatus.AssignableItem.BottleInfo.Bottle{x}");
            out.0.push((format!("{at}.IsValid"), (k < held.len()).to_string()));
            out.0.push((format!("{at}.BottleItem"), held.get(k).unwrap_or(&"Empty").to_string()));
        }
        out
    }

    fn has(own: &[(&str, i64)]) -> Look {
        (Vec::new(), own.iter().map(|(k, n)| (k.to_string(), *n)).collect())
    }

    fn flags(set: &[(&str, &str)]) -> Look {
        (set.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), Vec::new())
    }

    struct Row {
        rule: NeedRule,
        refill: Option<AmmoKind>,
        yes: Vec<Look>,
        no: Vec<Look>,
    }

    fn row(rule: NeedRule, yes: Vec<Look>, no: Vec<Look>) -> Row {
        Row { rule, refill: None, yes, no }
    }

    fn ammo_rows() -> Vec<Row> {
        let mut out: Vec<Row> = Vec::new();
        let kinds: [AmmoKind; 7] = [AmmoKind::Bomb, AmmoKind::Arrow, AmmoKind::Bombchu { own_bag: false }, AmmoKind::Bombchu { own_bag: true }, AmmoKind::DekuStick, AmmoKind::DekuNut, AmmoKind::DekuSeed];
        for kind in kinds {
            let bags: Vec<(String, i32)> = kind.tiers().into_iter().map(|(f, c)| (f.strip_prefix("IsGet.").unwrap().to_string(), c)).collect();
            for bound in BOUNDS {
                let mut yes: Vec<Look> = Vec::new();
                let mut no: Vec<Look> = Vec::new();
                if !matches!(kind, AmmoKind::Bombchu { own_bag: true }) {
                    no.push(has(&[(kind.actor(), 0)]));
                }
                for (k, (_, cap)) in bags.iter().enumerate() {
                    let most: i64 = i64::from(bound.most(*cap));
                    for (n, low) in [(0, true), (most, true), (most + 1, false), (i64::from(*cap), false)] {
                        let mut own: Vec<(&str, i64)> = bags[..=k].iter().map(|b| (b.0.as_str(), 1)).collect();
                        own.push((kind.actor(), n));
                        let mut look: Look = has(&own);
                        if own[0].0 == kind.actor() {
                            look.1.remove(0);
                            if n == 0 {
                                look = flags(&[("IsGet.Item_Bombchu", "true"), ("PouchData.Item_Bombchu.StockNum", "0")]);
                            }
                        }
                        if low { yes.push(look) } else { no.push(look) }
                    }
                }
                out.push(row(NeedRule::AmmoBelow { kind, bound }, yes, no));
            }
        }
        for bound in BOUNDS {
            let most: i64 = i64::from(bound.most(30));
            let seed: &str = AmmoKind::ScrubSeed.actor();
            out.push(row(NeedRule::AmmoBelow { kind: AmmoKind::ScrubSeed, bound }, vec![has(&[]), has(&[(seed, most)])], vec![has(&[(seed, most + 1)]), has(&[(seed, 30)])]));
        }
        out
    }

    fn rows() -> Vec<Row> {
        let mut out: Vec<Row> = ammo_rows();
        for require_magic in [false, true] {
            let mut yes: Vec<Look> = vec![bottles(&["Empty"], 240), bottles(&["Fairy", "Empty"], 480)];
            let mut no: Vec<Look> = vec![bottles(&[], 240), bottles(&["Fairy", "BigPoe"], 240)];
            if require_magic { no.push(bottles(&["Empty"], 0)) } else { yes.push(bottles(&["Empty"], 0)) }
            out.push(row(NeedRule::HasEmptyBottle { require_magic }, yes, no));
        }
        let mut hurt: Vec<Look> = Vec::new();
        let mut well: Vec<Look> = Vec::new();
        for max in (3..=HEARTS).map(|h| h * HEART) {
            hurt.push(body(max / 2, max, 240, 240));
            well.push(body(max / 2 + 1, max, 240, 240));
        }
        out.push(row(NeedRule::LifeAtMostHalf, hurt.clone(), well.clone()));
        well.push(body(80, 80, 0, 0));
        hurt.extend([body(80, 80, 120, 240), body(80, 80, 240, 480), body(1, 12, 0, 0)]);
        out.push(row(NeedRule::LifeOrMagicAtMostHalf, hurt, well));
        out.push(row(NeedRule::MagicAtMostHalf, vec![body(12, 12, 0, 240), body(12, 12, 120, 240), body(12, 12, 240, 480)], vec![body(12, 12, 0, 0), body(12, 12, 121, 240), body(12, 12, 241, 480), body(12, 12, 480, 480)]));
        out.push(row(NeedRule::LifeBelowMax, vec![body(1, 12, 0, 0), body(79, 80, 0, 0)], vec![body(12, 12, 0, 0), body(80, 80, 0, 0)]));
        out.push(row(NeedRule::MagicBelowMax, vec![body(12, 12, 239, 240), body(12, 12, 0, 480)], vec![body(12, 12, 0, 0), body(12, 12, 240, 240), body(12, 12, 480, 480)]));
        for s in ["Weapon_Shield_Deku", "Weapon_Shield_Hylian", "Weapon_Shield_Mirror"] {
            out.push(row(NeedRule::MissingShield(s), vec![has(&[(s, 0)])], vec![has(&[(s, 1)])]));
        }
        out.push(row(single().rule, vec![has(&[])], vec![has(&[(PRIMARY, 1)])]));
        for f in ["DungeonInfo.ForestTemple.IsGetBossKey", "IsGet.Item_Medal_Light"] {
            out.push(row(NeedRule::MissingSingleton { owned: Owned::Flag(f.to_string()) }, vec![flags(&[(f, "false")])], vec![flags(&[(f, "true")])]));
        }
        out.push(row(NeedRule::MissingSingleton { owned: Owned::Stock(stock_flag("Armor_Adult_Goron")) }, vec![has(&[])], vec![has(&[("Armor_Adult_Goron", 1)])]));
        out.push(row(NeedRule::UpgradeNotMaxed { top: "IsGet.Item_Longshot".to_string() }, vec![has(&[]), has(&[("Item_Hookshot", 1)])], vec![has(&[("Item_Hookshot", 1), ("Item_Longshot", 1)])]));
        for (top, kind) in [("Item_BombBag_Large", AmmoKind::Bomb), ("Item_Quiver_Large", AmmoKind::Arrow), ("Item_BulletBag_Large", AmmoKind::DekuSeed)] {
            let rule: NeedRule = NeedRule::UpgradeNotMaxed { top: format!("IsGet.{top}") };
            out.push(Row { rule, refill: Some(kind), yes: vec![has(&[])], no: vec![has(&[(top, 1)])] });
        }
        out
    }

    fn scene(flow: &str, entry: &str, look: &Look) -> Scene {
        Scene { flow: flow.to_string(), entry: entry.to_string(), set: look.0.clone(), own: look.1.clone() }
    }

    fn chest_sim(r: &P, f: Flow) -> Sim {
        let mut s: Sim = sim(r, HM::from([(f.name.clone(), f)])).unwrap();
        s.opts.answers.insert(crate::qol::chest_anim::KIND_QUERY.to_string(), 4);
        s.opts.answers.insert("EventQueryCanAddToPorch".to_string(), 1);
        s
    }

    fn gained(f: &Fin) -> Vec<(String, i64)> {
        let mut out: Vec<(String, i64)> = f.m.gr.iter().filter(|g| *g.1 != 0).map(|(k, n)| (k.clone(), *n)).collect();
        out.sort();
        out
    }

    fn list(v: &[(&str, i64)]) -> Vec<(String, i64)> {
        let mut out: Vec<(String, i64)> = v.iter().map(|(k, n)| (k.to_string(), *n)).collect();
        out.sort();
        out
    }

    #[test]
    fn feat_a_chest_gives_the_item_when_needed_and_only_the_rupee_when_not() {
        let Some(r) = root() else { return };
        let mut b: Bf = vanilla(&mut Romfs::open(&r).unwrap(), CHEST);
        let old: usize = b.flows[0].events.len();
        let rows: Vec<Row> = rows();
        for x in &rows {
            let p: Pair = pair(x.rule.clone(), x.refill);
            chest(&mut b.flows[0], &p.key(), &p).unwrap();
        }
        eprintln!("{} rules add {} events to {old}", rows.len(), b.flows[0].events.len() - old);
        let mut s: Sim = chest_sim(&r, back(&b));
        let mut n: usize = 0;
        for x in &rows {
            let p: Pair = pair(x.rule.clone(), x.refill);
            let mut paid: Vec<(&str, i64)> = vec![(p.fallback.as_str(), 1)];
            if let Some(k) = x.refill {
                paid.push((k.actor(), i64::from(k.tiers().last().unwrap().1)));
            }
            for (looks, want) in [(&x.yes, list(&[(PRIMARY, 1)])), (&x.no, list(&paid))] {
                for look in looks {
                    let fins: Vec<Fin> = run(&mut s, &scene(CHEST, &entry_name(&p.key()), look)).unwrap();
                    assert!(!fins.is_empty() && broken(&fins) == 0, "{:?} {look:?}", x.rule);
                    for f in &fins {
                        assert_eq!(f.end, End::Done, "{:?} {look:?}", x.rule);
                        assert_eq!(gained(f), want, "{:?} {look:?}", x.rule);
                        assert!(!f.m.writes.contains_key(MONEY), "{:?}", x.rule);
                    }
                    n += 1;
                }
            }
        }
        eprintln!("{n} states");
    }

    #[test]
    fn feat_a_progressive_chest_keeps_its_tiers_and_pays_only_past_the_last() {
        let Some(r) = root() else { return };
        for (fam, ammo) in [("Hookshot", None), ("BombBag", Some(AmmoKind::Bomb)), ("Bow", Some(AmmoKind::Arrow)), ("Wallet", None)] {
            let tiers: &[&str] = crate::progressive::tiers(fam).unwrap();
            let owners: &[&str] = crate::progressive::owners(fam).unwrap();
            let mut b: Bf = vanilla(&mut Romfs::open(&r).unwrap(), CHEST);
            crate::progressive::wrap(&mut b.flows[0], fam).unwrap();
            let x: Pair = pair(NeedRule::UpgradeNotMaxed { top: format!("IsGet.{}", owners[owners.len() - 1]) }, ammo);
            assert!(prefix(&mut b.flows[0], &entry_name(fam), &x).unwrap());
            assert!(!prefix(&mut b.flows[0], &entry_name(fam), &x).unwrap());
            assert!(!prefix(&mut b.flows[0], &entry_name("Scale"), &x).unwrap());
            let mut s: Sim = chest_sim(&r, back(&b));
            for held in 0..=tiers.len() {
                let own: Vec<(&str, i64)> = owners[..held].iter().map(|o| (*o, 1)).collect();
                let fins: Vec<Fin> = run(&mut s, &scene(CHEST, &entry_name(fam), &has(&own))).unwrap();
                assert!(!fins.is_empty());
                for f in &fins {
                    match tiers.get(held) {
                        Some(t) => assert_eq!((granted(f, t), granted(f, &x.fallback)), (1, 0), "{fam} {held}"),
                        None => {
                            assert!(tiers.iter().all(|t| granted(f, t) == 0), "{fam}");
                            assert_eq!(granted(f, &x.fallback), 1, "{fam}");
                            assert_eq!(ammo.map(|k| granted(f, k.actor())), ammo.map(|k| i64::from(k.tiers().last().unwrap().1)), "{fam}");
                        }
                    }
                }
            }
        }
    }

    fn staged(r: &P, d: &Data, locs: &[&str], x: &Pair, choose: bool) -> Res<HM<String, Flow>> {
        let settings: crate::settings::Settings = crate::settings::Settings::default();
        let mut seed: SeedFile = SeedFile::new("pair", &settings, "g", Default::default())?;
        let mut pairs: BM<String, Pair> = BM::new();
        for l in locs {
            seed.placements.insert(l.to_string(), "Boomerang".to_string());
            pairs.insert(l.to_string(), x.clone());
        }
        let cs: Vec<Choice> = locs.iter().filter(|_| choose).map(|l| Choice { location: l.to_string(), item: PRIMARY.to_string() }).collect();
        let mut rf: Romfs = Romfs::open(r)?;
        let ps: Pairs = Pairs { sites: sites(d, &seed, &pairs), cows: cows(&pairs)? };
        let mut st: Stage = stage_paired(&mut rf, &d.flow, &cs, &[], &[], &BM::new(), &Opts { untested: true, songs: true, ..Opts::default() }, &ps)?;
        stage_shared(&mut rf, &mut st.files, d, &pairs)?;
        let mut out: HM<String, Flow> = HM::new();
        for f in &st.files {
            let b: Bf = Bf::parse(&rf.zs.decompress(&f.z)?)?;
            let flow: Flow = back(&b);
            out.insert(f.path.rsplit('/').next().and_then(|n| n.split('.').next()).unwrap_or_default().to_string(), flow);
        }
        Ok(out)
    }

    #[test]
    fn feat_every_gift_cow_and_sale_takes_its_question_and_stays_whole() {
        let Some(r) = root() else { return };
        let d: Data = Data::load().unwrap();
        let locs: Vec<&str> = d.flow.locs.iter().filter(|l| d.flow_ok(&l.name) && !crate::scrubs_b::is_b(l) && !crate::flow_extra::scripted(&l.name)).map(|l| l.name.as_str()).collect();
        assert!(locs.len() > 60, "{}", locs.len());
        let life: Pair = pair(NeedRule::LifeOrMagicAtMostHalf, None);
        let all: HM<String, Flow> = staged(&r, &d, &locs, &life, true).unwrap();
        let mut asked: usize = 0;
        for f in all.values() {
            asked += f.events.iter().filter(|e| e.kind.params().and_then(|c| c.get("ActorName")) == Some(&text(RUPEE))).count();
        }
        eprintln!("{} locations, {} flows, {asked} rupee gives", locs.len(), all.len());
        assert!(asked > 60, "{asked}");
        let mut bad: Vec<String> = Vec::new();
        for l in locs.iter().filter(|l| !crate::flow_extra::cows::is(l) && !crate::flow_extra::frogs::is_song(l)) {
            if let Err(e) = staged(&r, &d, &[l], &single(), false) {
                bad.push(format!("{l}: {e}"));
            }
        }
        assert_eq!(bad, Vec::<String>::new());
    }

    #[test]
    fn feat_a_gift_and_a_cow_pay_the_rupee_to_an_owner_and_still_set_their_flag() {
        let Some(r) = root() else { return };
        let d: Data = Data::load().unwrap();
        let cow: &str = "KF Links House Cow";
        let (file, flag, _): (String, String, usize) = crate::flow_extra::cows::gate_of(cow).unwrap();
        let cow_flow: &str = file.strip_suffix(".bfevfl").unwrap();
        let mut cases: Vec<(&str, String, String, Vec<(&str, &str)>, Vec<(&str, i64)>, String)> = Vec::new();
        cases.push(("GC Rolling Goron as Child", "Npc_Goron_006_Child".to_string(), "Talk".to_string(), vec![("GoronCity_StopGoron006", "true"), ("GoronCity_GetBombBag_fromGoron006", "false")], Vec::new(), "GoronCity_GetBombBag_fromGoron006".to_string()));
        cases.push(("Kak 20 Gold Skulltula Reward", "GatheringTokenGold".to_string(), "Reward20".to_string(), vec![("KakarikoVillage_GatheringTokenGold_GetReward10", "true"), ("KakarikoVillage_GatheringTokenGold_GetReward20", "false")], vec![("Item_Token_Gold", 20)], "KakarikoVillage_GatheringTokenGold_GetReward20".to_string()));
        let made: HM<String, Flow> = staged(&r, &d, &[cow], &single(), true).unwrap();
        let f: &Flow = &made[cow_flow];
        let writes = |i: u16| f.events[usize::from(i)].kind.params().is_some_and(|c| c.get("GameDataName") == Some(&text(&flag)) && c.get("Value").is_some());
        let entry: String = f.entries.iter().find(|e| reach(&f.events, e.main).into_iter().any(writes)).unwrap().name.clone();
        cases.push((cow, cow_flow.to_string(), entry, vec![(flag.as_str(), "false")], Vec::new(), flag.clone()));
        for (loc, flow, entry, set, own, done) in &cases {
            let mut s: Sim = sim(&r, staged(&r, &d, &[loc], &single(), true).unwrap()).unwrap();
            for owned in [false, true] {
                let mut look: Look = flags(set);
                look.1 = has(own).1;
                if owned {
                    look.1.push((PRIMARY.to_string(), 1));
                }
                let fins: Vec<Fin> = run(&mut s, &scene(flow, entry, &look)).unwrap();
                let (want, not): (&str, &str) = if owned { (RUPEE, PRIMARY) } else { (PRIMARY, RUPEE) };
                let gave: Vec<&Fin> = fins.iter().filter(|f| granted(f, want) > 0).collect();
                assert!(!gave.is_empty(), "{loc} {owned}");
                assert!(fins.iter().all(|f| granted(f, not) == 0 && granted(f, want) <= 1), "{loc} {owned}");
                assert!(gave.iter().all(|f| f.m.writes.get(done).map(String::as_str) == Some("true")), "{loc} {owned}");
            }
        }
    }

    #[test]
    fn feat_a_sale_sells_the_rupee_to_an_owner_and_a_refused_sale_gives_nothing() {
        let Some(r) = root() else { return };
        let d: Data = Data::load().unwrap();
        let common: &str = "Enemy_Scrub_Business_Common";
        let menu: &crate::scrubs_b::Scrub = crate::scrubs_b::book().unwrap().by_key("Jabu").unwrap();
        let bag: Pair = pair(NeedRule::UpgradeNotMaxed { top: "IsGet.Item_BombBag_Large".to_string() }, Some(AmmoKind::Bomb));
        let cases: [(&str, &str, String, &str, i64); 3] = [
            (crate::flow_extra::MEDIGORON, "Npc_Goron_Medigoron_Adult", "Talk".to_string(), crate::flow_extra::MEDIGORON_SOLD, 200),
            ("DMC Deku Scrub", common, "Enemy_Scrub_Business_Heart_02".to_string(), "DeathMountain_Enemy_Scrub_Business_HeartPiece_01", 100),
            (menu.location.as_str(), common, menu.entry(), menu.flag.as_str(), i64::from(menu.price)),
        ];
        for x in [single(), bag] {
            let top: &str = if x.refill.is_some() { "Item_BombBag_Large" } else { PRIMARY };
            for (loc, flow, entry, sold, price) in &cases {
                let flows: HM<String, Flow> = if *loc == menu.location {
                    let mut b: Bf = vanilla(&mut Romfs::open(&r).unwrap(), common);
                    let s: crate::scrubs_b::Sale = crate::scrubs_b::Sale { entry: menu.entry(), flag: menu.flag.clone(), actor: PRIMARY.to_string(), price: menu.price, msg: crate::scrub_prices::msg_id(&menu.location), family: None, forms: Vec::new(), bag: crate::bombchu_bag::Bag::One, pair: Some(x.clone()) };
                    crate::scrubs_b::edit(&mut b.flows[0], &[s]).unwrap();
                    HM::from([(common.to_string(), back(&b))])
                } else {
                    staged(&r, &d, &[loc], &x, true).unwrap()
                };
                let mut s: Sim = sim(&r, flows).unwrap();
                for owned in [false, true] {
                    let mut look: Look = flags(&[(MONEY, "300"), (sold, "false"), ("Enemy_Scrub_Business_Secret_Success", "true"), ("Scrub_Business_TempItemName_00", crate::scrubs_b::SHOWN)]);
                    if owned {
                        look.1.push((top.to_string(), 1));
                    }
                    let fins: Vec<Fin> = run(&mut s, &scene(flow, entry, &look)).unwrap();
                    let (bought, refused): (Vec<&Fin>, Vec<&Fin>) = fins.iter().filter(|f| f.end == End::Done).partition(|f| f.m.writes.get(*sold).map(String::as_str) == Some("true"));
                    assert!(!bought.is_empty() && !refused.is_empty(), "{loc} {owned}");
                    let mut want: Vec<(&str, i64)> = vec![(if owned { x.fallback.as_str() } else { PRIMARY }, 1)];
                    if let Some(k) = x.refill.filter(|_| owned) {
                        want.push((k.actor(), 40));
                    }
                    for f in bought {
                        assert_eq!(gained(f), list(&want), "{loc} {owned}");
                        assert_eq!(f.m.writes.get(MONEY), Some(&(300 - price).to_string()), "{loc} {owned}");
                    }
                    for f in refused {
                        assert_eq!(gained(f), Vec::new(), "{loc} {owned}");
                        assert_eq!(f.m.writes.get(MONEY), None, "{loc} {owned}");
                    }
                }
            }
        }
    }

    fn picked(f: &Fin) -> usize {
        lines(&f.m.log).iter().filter(|(_, t)| t.contains("EventTriggerAddOwnToPouch")).count()
    }

    #[test]
    fn feat_a_skulltula_drop_pays_the_rupee_when_it_is_not_needed_and_still_counts_as_picked_up() {
        let Some(r) = root() else { return };
        let bombs: NeedRule = NeedRule::AmmoBelow { kind: AmmoKind::Bomb, bound: HALF };
        let loot: Vec<Loot> = vec![
            Loot { actor: "Obj_Boomerang_GH".to_string(), pair: single(), tiers: None },
            Loot { actor: "Item_BombBundle_Small".to_string(), pair: Pair { primary: "Item_BombBundle_Small".to_string(), ..pair(bombs, None) }, tiers: None },
            Loot { actor: "Obj_BombBag_GH".to_string(), pair: pair(NeedRule::UpgradeNotMaxed { top: "IsGet.Item_BombBag_Large".to_string() }, Some(AmmoKind::Bomb)), tiers: Some(("Item_BombBag_Small".to_string(), "Item_BombBag_Large".to_string())) },
            Loot { actor: "Obj_Cure_GH".to_string(), pair: pair(NeedRule::LifeAtMostHalf, None), tiers: None },
        ];
        let full: Look = has(&[("Item_BombBag_Small", 1), ("Item_Bomb", 20)]);
        let low: Look = has(&[("Item_BombBag_Small", 1), ("Item_Bomb", 10)]);
        let cases: Vec<(&str, Look, Vec<(&str, i64)>)> = vec![
            ("Obj_Boomerang_GH", has(&[]), vec![]),
            ("Obj_Boomerang_GH", has(&[(PRIMARY, 1)]), vec![(RUPEE, 1)]),
            ("Item_BombBundle_Small", low, vec![]),
            ("Item_BombBundle_Small", full, vec![(RUPEE, 1)]),
            ("Item_BombBundle_Small", has(&[]), vec![(RUPEE, 1), ("Item_Bomb", -5)]),
            ("Obj_BombBag_GH", has(&[]), vec![]),
            ("Obj_BombBag_GH", has(&[("Item_BombBag_Large", 1)]), vec![(PURPLE, 1), ("Item_Bomb", 40), ("Item_BombBag_Small", -1), ("Item_BombBag_Large", 1)]),
            ("Obj_Cure_GH", body(6, 12, 0, 0), vec![]),
            ("Obj_Cure_GH", body(7, 12, 0, 0), vec![(RUPEE, 1)]),
            ("Obj_Rupee_Red", has(&[(PRIMARY, 1), ("Item_BombBag_Large", 1)]), vec![]),
        ];
        let mut made: HM<String, Flow> = HM::new();
        for (flow, i, name) in GETS {
            let mut b: Bf = vanilla(&mut Romfs::open(&r).unwrap(), flow);
            assert!(patch_get(&mut b.flows[0], i, name, &loot).unwrap());
            assert!(!patch_get(&mut b.flows[0], i, name, &loot).unwrap());
            if flow == HEAL_FLOW {
                assert!(patch_heal(&mut b.flows[0], &loot).unwrap());
            }
            made.insert(flow.to_string(), back(&b));
        }
        for (flow, _, _) in GETS {
            let mut s: Sim = sim(&r, made.clone()).unwrap();
            s.opts.verbose = true;
            for (actor, look, want) in &cases {
                let mut look: Look = look.clone();
                look.0.push((NAME.to_string(), actor.to_string()));
                let fins: Vec<Fin> = run_args(&mut s, &scene(flow, flow, &look), &[("ActorName", actor)]).unwrap();
                let done: Vec<&Fin> = fins.iter().filter(|f| f.end == End::Done).collect();
                assert!(!done.is_empty() && broken(&fins) == 0, "{flow} {actor}");
                if *actor == "Obj_Cure_GH" {
                    let healed: bool = done.iter().any(|f| lines(&f.m.log).iter().any(|(_, t)| t.contains("RecoverByCureItem")));
                    assert_eq!(healed, want.is_empty(), "{flow} {look:?}");
                }
                for f in done {
                    assert_eq!(gained(f), list(want), "{flow} {actor} {look:?}");
                    assert_eq!(picked(f), 1, "{flow} {actor} {look:?}");
                }
            }
        }
    }

    #[test]
    fn feat_drops_that_share_an_item_keep_the_easiest_need() {
        let d: Data = Data::load().unwrap();
        let drop = |name: &str, item: &str| Skull { name: name.to_string(), item: item.to_string(), hash: 1, actor: "Item_BombBundle_Small".to_string() };
        let at = |bound: AmmoBound| pair(NeedRule::AmmoBelow { kind: AmmoKind::Bomb, bound }, None);
        let pairs: BM<String, Pair> = BM::from([("A".to_string(), at(HALF)), ("B".to_string(), at(ANY)), ("C".to_string(), at(MOST))]);
        let got: Vec<Loot> = loot(&d, &pairs, &[drop("A", "Bombs (20)"), drop("B", "Bombs (5)"), drop("C", "Bombs (10)"), drop("D", "Bombs (5)")], &BM::new()).unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].pair, at(ANY));
    }

    #[test]
    fn feat_every_pair_key_makes_a_short_event_name() {
        let a: Pair = single();
        assert_eq!(a.key(), a.clone().key());
        assert_ne!(a.key(), a.with_actor("Item_Hookshot").key());
        assert_ne!(a.key(), pair(NeedRule::LifeBelowMax, None).key());
        assert!(crate::progressive::event_name(&a.key(), crate::progressive::Size::Small).len() < 32);
    }
}
