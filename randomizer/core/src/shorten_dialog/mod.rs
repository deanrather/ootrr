mod rows;

#[cfg(test)]
mod game_tests;
#[cfg(test)]
mod routes;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet as BS;
use std::path::Path as P;

use crate::bfevfl::{idx, Bf, Event, Flow, Kind, Val};
use crate::cutscene_skips::facts::{every, reach};
use crate::error::{Error, Res};
use crate::flow_extra::potion_line::put_line;
use crate::flow_ops::{act, action_of, chain, flag, item, next_of, NONE};
use crate::prize_text::ammo::EVENT;
use crate::romfs::Romfs;
use crate::shelf::hook::retarget;
use crate::staging::Out;
use crate::story_skip::{Village, NOCTURNE, NOCTURNE_LINE};
use rows::{rows, Row, TWINS};

const TAG: &str = "OOTRRShort";
const FILE: &str = "EventFlowMsg/Dm_MelodyGet_Shadow";
const LABEL: &str = "OOTRR_ShortLine";

fn id() -> String {
    format!("{FILE}:{LABEL}")
}

fn files(r: &Row) -> Vec<String> {
    let twin: bool = TWINS.contains(&r.flow);
    std::iter::once(r.flow.to_string()).chain(twin.then(|| format!("{}.110", r.flow))).collect()
}

pub(crate) fn sources() -> Vec<String> {
    rows().flat_map(files).map(|f| format!("Event/EventFlow/{f}.bfevfl.zs")).collect()
}

pub(crate) fn stage(rf: &mut Romfs, outs: &mut Vec<Out>, work: &P, village: Village) -> Res<()> {
    for r in rows().filter(|r| village == Village::Bypassed || r.flow != NOCTURNE) {
        for f in files(r) {
            crate::story_skip::stage_late(rf, outs, work, &f, |b| patch(b, r).map(|_| ()))?;
        }
    }
    Ok(())
}

pub(crate) fn stage_text(rf: &mut Romfs, more: &mut Vec<Out>) -> Res<()> {
    for l in crate::hints::languages(rf)? {
        crate::dungeon_grant::merge(rf, more, &l, |raw: &[u8]| put_line(raw, FILE, LABEL, NOCTURNE_LINE))?;
    }
    Ok(())
}

fn wrong(f: &Flow, why: &str) -> Error {
    Error::Msg(format!("shorten dialog: {} {why}", f.name))
}

fn plain(f: &Flow, e: &Event) -> bool {
    let asks: bool = !matches!(e.kind.params().and_then(|c| c.get("ChoiceNumber")), None | Some(Val::Int(0)));
    !asks && action_of(f, &e.kind).is_some_and(|a| a.ends_with(".EventTalk"))
}

fn named(f: &Flow, n: &str) -> Res<u16> {
    idx(f.events.iter().position(|e| e.name == n).ok_or_else(|| wrong(f, &format!("has no {n}, the game files differ")))?)
}

fn unasked(f: &mut Flow, n: &str) -> Res<()> {
    let at: usize = usize::from(named(f, n)?);
    let mut k: Kind = f.events[at].kind.clone();
    while let Kind::Switch { cases, .. } = &k {
        let Some(e) = cases.first().and_then(|c| f.events.get(usize::from(c.ev))).filter(|e| e.name.starts_with(EVENT)) else {
            break;
        };
        k = e.kind.clone();
    }
    f.events[at].kind = k;
    Ok(())
}

fn spoken(f: &Flow, n: &str) -> Res<u16> {
    let i: u16 = named(f, n)?;
    if plain(f, &f.events[usize::from(i)]) {
        return Ok(i);
    }
    Err(wrong(f, &format!("has no plain talk in {n}, the game files differ")))
}

fn talks(f: &Flow, r: &Row) -> Res<BS<u16>> {
    if let Some(cut) = r.cut {
        return cut.iter().copied().chain(r.lines()).map(|n| spoken(f, n)).collect();
    }
    let mut from: Vec<u16> = Vec::new();
    for n in r.within {
        from.push(f.entries.iter().find(|e| e.name == *n).ok_or_else(|| wrong(f, &format!("has no {n}, the game files differ")))?.main);
    }
    let held: BS<u16> = reach(f, &from, NONE, every);
    let mut out: BS<u16> = BS::new();
    for (i, e) in f.events.iter().enumerate() {
        let i: u16 = idx(i)?;
        if plain(f, e) && (r.within.is_empty() || held.contains(&i)) {
            out.insert(i);
        }
    }
    Ok(out)
}

fn patch(b: &mut Bf, r: &Row) -> Res<usize> {
    let f: &mut Flow = b.flows.first_mut().ok_or(Error::Format("shorten dialog: the file holds no flow"))?;
    if f.events.iter().any(|e| e.name.starts_with(TAG)) {
        return Err(wrong(f, "is already shortened"));
    }
    for n in r.named() {
        unasked(f, n)?;
    }
    let mut gone: BS<u16> = talks(f, r)?;
    let mut lines: Vec<u16> = Vec::new();
    for n in r.lines() {
        let line: u16 = spoken(f, n)?;
        if !gone.remove(&line) {
            return Err(wrong(f, &format!("keeps no line in {n}, the table differs")));
        }
        lines.push(line);
    }
    for i in 0..f.events.len() {
        let mut k: Kind = f.events[i].kind.clone();
        match &mut k {
            Kind::Action { next, .. } | Kind::Sub { next, .. } | Kind::Join { next } => *next = past(f, &gone, *next)?,
            Kind::Fork { forks, .. } => {
                for x in forks.iter_mut() {
                    *x = filled(f, &gone, *x)?;
                }
            }
            Kind::Switch { cases, .. } | Kind::SubSwitch { cases, .. } => {
                for c in cases.iter_mut() {
                    c.ev = filled(f, &gone, c.ev)?;
                }
            }
            Kind::Label { .. } => {}
        }
        f.events[i].kind = k;
    }
    for i in 0..f.entries.len() {
        let main: u16 = f.entries[i].main;
        f.entries[i].main = filled(f, &gone, main)?;
    }
    if let Some(give) = r.after {
        for line in &mut lines {
            *line = copied(f, give, *line)?;
        }
    }
    for line in lines {
        say(f, usize::from(line))?;
    }
    Ok(gone.len())
}

fn copied(f: &mut Flow, give: &str, line: u16) -> Res<u16> {
    let from: BS<u16> = reach(f, &[named(f, give)?], line, every);
    let k: Kind = f.events[usize::from(line)].kind.clone();
    let then: u16 = next_of(&k).unwrap_or(NONE);
    let own: u16 = chain(f, TAG, vec![k], then)?;
    let turned: usize = from.into_iter().map(|i| retarget(&mut f.events[usize::from(i)].kind, line, own)).sum();
    if turned == 0 {
        return Err(wrong(f, &format!("does not go from {give} to its line, the game files differ")));
    }
    Ok(own)
}

fn past(f: &Flow, gone: &BS<u16>, from: u16) -> Res<u16> {
    let mut at: u16 = from;
    for _ in 0..=gone.len() {
        if !gone.contains(&at) {
            return Ok(at);
        }
        at = next_of(&f.events[usize::from(at)].kind).unwrap_or(NONE);
    }
    Err(wrong(f, "holds a ring of nothing but talk"))
}

fn filled(f: &mut Flow, gone: &BS<u16>, from: u16) -> Res<u16> {
    let to: u16 = past(f, gone, from)?;
    if to != NONE || from == NONE {
        return Ok(to);
    }
    let wait: Kind = act(f, "EventSystemActor", "EventWait", vec![item("IsWaitEnd", flag(true)), item("Frames", Val::Int(0))])?;
    chain(f, TAG, vec![wait], NONE)
}

fn say(f: &mut Flow, line: usize) -> Res<()> {
    let set: [(&str, Val); 3] = [("MessageId", Val::Str(id())), ("IsCloseDialog", flag(true)), ("EndDialogOption", Val::Int(0))];
    let Kind::Action { params: Some(c), .. } = &mut f.events[line].kind else {
        return Err(Error::Format("shorten dialog: the kept line has no settings"));
    };
    for (k, v) in set {
        c.items.iter_mut().find(|(n, _)| n == k).ok_or_else(|| Error::Msg(format!("shorten dialog: the kept line has no {k}, the game files differ")))?.1 = v;
    }
    f.events[line].name = format!("{TAG}{line}");
    Ok(())
}
