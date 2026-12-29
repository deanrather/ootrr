use std::collections::BTreeSet as Set;

use crate::bfevfl::flow::NONE;
use crate::bfevfl::{Bf, Case, Cont, Entry, Event, Flow, Kind, Val};
use crate::bottomless_bags::pool::{Tier, TIERS};
use crate::error::{Error as E, Res};
use crate::msbt::{self, Msbt};
use crate::pickup_tiers::{action_is, next_of, with_next, NAME, SETTLE};
use crate::sarc::{self, Entry as File};

pub const FLOW: &str = "GetPouchContent";
pub const ENTRY: &str = "OpenGetWindow";
pub const DEFAULT: &str = "DefaultGetMessage";
pub const PREFIX: &str = "OOTRRBottomless";
pub const MESSAGES: &str = "EventFlowMsg/Dm_SY_Get.msbt";
pub const SAY: &str = "EventFlowMsg/Dm_SY_Get";
const MESSAGE: &str = "MessageId";
const DATA: &str = "GameDataActor";
const ASK_TEXT: &str = "EventQueryIsGameDataString64";
const ASK_FLAG: &str = "EventQueryIsGameDataBool";
const SET_FLAG: &str = "EventTriggerSetGameDataBool";
const SYSTEM: &str = "GameSystemActor";
const CLOSE: &str = "EventCloseMessageDialog";
const TALKER: &str = "SystemTextNPC";
const TALK: &str = "EventTalk";
const WAITER: &str = "EventSystemActor";
const WAIT: &str = "EventWait";
pub const PARTS: [&str; 2] = ["GetMessage", "GetCaption"];

pub const TEXTS: [[&str; 2]; 6] = [
    ["You found a Bottomless Quiver!", "You can fire arrows without\never running out!"],
    ["You found a Bottomless Seed Bag!", "You can fire Deku Seeds without\never running out!"],
    ["You found a Bottomless Bomb Bag!", "You can use bombs without\never running out!"],
    ["You found a Bottomless Stick Bag!", "You can use Deku Sticks without\never running out!"],
    ["You found a Bottomless Nut Bag!", "You can throw Deku Nuts without\never running out!"],
    ["You found a Bottomless Bombchu Bag!", "You can use Bombchus without\never running out!"],
];

fn bad(m: String) -> E {
    E::Msg(format!("bottomless bags: {m}"))
}

pub fn label(t: &Tier, part: &str) -> String {
    format!("{}_{part}", t.flag)
}

pub fn names(t: &Tier) -> Res<Vec<String>> {
    let mut out: Set<String> = Set::new();
    match t.family {
        Some(f) => out.extend(crate::pickup_tiers::names(f, crate::progressive::tiers(f)?.len() - 1)?),
        None => {
            let p: crate::slice::key_spots::Pick = crate::bombchu_bag::pick();
            out.extend([crate::bombchu_bag::ACTOR.to_string(), p.kit(), p.hang(), p.pack]);
        }
    }
    Ok(out.into_iter().collect())
}

fn ask(f: &mut Flow, query: &str, name: &str, value: Option<&str>, yes: u16, no: u16) -> Res<u16> {
    let (a, q): (u16, u16) = crate::progressive::ensure(f, DATA, query)?;
    let mut items: Vec<(String, Val)> = vec![("GameDataName".to_string(), Val::Str(name.to_string())), ("Index".to_string(), Val::Int(-1))];
    items.extend(value.map(|v| ("Value".to_string(), Val::Str(v.to_string()))));
    f.push_as(PREFIX, Kind::Switch { actor: a, query: q, cases: vec![Case { val: 0, ev: yes }, Case { val: 1, ev: no }], params: Some(Cont { items }) })
}

fn set(f: &mut Flow, flag: &str, next: u16) -> Res<u16> {
    let (a, x): (u16, u16) = crate::start_state::slot(f, DATA, SET_FLAG)?;
    let c: Cont = Cont { items: vec![("Index".to_string(), Val::Int(-1)), ("Value".to_string(), Val::Bool(1)), ("GameDataName".to_string(), Val::Str(flag.to_string()))] };
    f.push_as(PREFIX, Kind::Action { next, actor: a, act: x, params: Some(c) })
}

fn settle(f: &mut Flow, next: u16) -> Res<u16> {
    let (a, x): (u16, u16) = crate::start_state::slot(f, WAITER, WAIT)?;
    let c: Cont = Cont { items: vec![("IsWaitEnd".to_string(), Val::Bool(1)), ("Frames".to_string(), Val::Int(SETTLE))] };
    f.push_as(PREFIX, Kind::Action { next, actor: a, act: x, params: Some(c) })
}

fn main_of(f: &Flow, name: &str) -> Res<u16> {
    f.entries.iter().find(|e| e.name == name).map(|e| e.main).ok_or_else(|| bad(format!("{FLOW} has no {name} entry, the game files differ")))
}

fn message(k: &Kind) -> Option<&str> {
    match k.params()?.get(MESSAGE) {
        Some(Val::Str(s)) => s.strip_prefix(SAY)?.strip_prefix(':'),
        _ => None,
    }
}

fn lines(f: &Flow) -> Res<Vec<(Kind, &'static str)>> {
    let mut out: Vec<(Kind, &'static str)> = Vec::new();
    let mut at: u16 = main_of(f, DEFAULT)?;
    while at != NONE {
        let i: usize = usize::from(at);
        let k: &Kind = f.events.get(i).map(|e| &e.kind).ok_or(E::Format("bottomless bags: the get message leads outside its flow"))?;
        let part: Option<&'static str> = PARTS.get(out.len()).copied().filter(|p| action_is(f, i, TALKER, TALK) && message(k) == Some(*p));
        let Some(part) = part else {
            return Err(bad(format!("the default get message of {FLOW} is not a message and a caption, the game files differ")));
        };
        at = next_of(k).unwrap_or(NONE);
        out.push((k.clone(), part));
    }
    Ok(out)
}

fn after_default(f: &Flow, picks: u16) -> Res<u16> {
    let Some(Kind::Switch { cases, .. }) = f.events.get(usize::from(picks)).map(|e| &e.kind) else {
        return Err(bad(format!("{ENTRY} no longer picks a message by the item, the game files differ")));
    };
    let first: Option<&Kind> = cases.iter().find(|c| c.val == 0).and_then(|c| f.events.get(usize::from(c.ev))).map(|e| &e.kind);
    match first {
        Some(Kind::Sub { next, flow, entry, .. }) if flow.is_empty() && entry == DEFAULT => Ok(*next),
        _ => Err(bad(format!("{ENTRY} no longer shows the default message, the game files differ"))),
    }
}

pub fn patch(f: &mut Flow, tiers: &[&Tier]) -> Res<bool> {
    if tiers.is_empty() || f.events.iter().any(|e: &Event| e.name.starts_with(PREFIX)) {
        return Ok(false);
    }
    let close: usize = usize::from(main_of(f, ENTRY)?);
    if !action_is(f, close, SYSTEM, CLOSE) {
        return Err(bad(format!("{ENTRY} no longer starts by closing the message, the game files differ")));
    }
    let picks: u16 = next_of(&f.events[close].kind).ok_or(E::Format("bottomless bags: the get window ends at once"))?;
    let then: u16 = after_default(f, picks)?;
    let says: Vec<(Kind, &'static str)> = lines(f)?;
    let mut head: u16 = picks;
    for t in tiers.iter().rev() {
        let mut next: u16 = then;
        for (k, part) in says.iter().rev() {
            let mut k: Kind = with_next(k, next);
            let slot: Option<&mut Val> = k.params_mut().and_then(|c| c.items.iter_mut().find(|(n, _)| n == MESSAGE)).map(|(_, v)| v);
            *slot.ok_or(E::Format("bottomless bags: a get message names no text"))? = Val::Str(format!("{SAY}:{}", label(t, part)));
            next = f.push_as(PREFIX, k)?;
        }
        let again: u16 = set(f, t.flag, next)?;
        let first: u16 = set(f, t.seen, picks)?;
        let which: u16 = ask(f, ASK_FLAG, t.seen, None, again, first)?;
        for n in names(t)?.iter().rev() {
            head = ask(f, ASK_TEXT, NAME, Some(n), which, head)?;
        }
    }
    let start: u16 = settle(f, head)?;
    let k: Kind = with_next(&f.events[close].kind, start);
    f.events[close].kind = k;
    Ok(true)
}

pub fn patch_file(b: &mut Bf, tiers: &[&Tier]) -> Res<()> {
    let f: &mut Flow = b.flows.iter_mut().find(|f| f.name == FLOW).ok_or_else(|| bad(format!("there is no {FLOW} flow")))?;
    let subs: Vec<Vec<u16>> = f.entries.iter().map(|e: &Entry| e.subs.clone()).collect();
    if !patch(f, tiers)? && !tiers.is_empty() {
        return Err(bad(format!("{FLOW} already has the bottomless texts")));
    }
    if f.entries.iter().map(|e: &Entry| &e.subs).ne(subs.iter()) {
        return Err(E::Format("bottomless bags: the get window calls another flow than before"));
    }
    Ok(())
}

pub fn texts(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<File> = sarc::parse(raw)?;
    let e: &File = sarc::get(&es, MESSAGES).ok_or_else(|| bad(format!("a message archive has no {MESSAGES}")))?;
    let mut m: Msbt = msbt::parse(&e.data)?;
    for (t, says) in TIERS.iter().zip(TEXTS) {
        for (part, s) in PARTS.iter().zip(says) {
            m.put_markup(&label(t, part), s)?;
        }
    }
    let b: Vec<u8> = m.write()?;
    msbt::parse(&b)?;
    sarc::set(&mut es, MESSAGES, b);
    sarc::write(&es)
}
