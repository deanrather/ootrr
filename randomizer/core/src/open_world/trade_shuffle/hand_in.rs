use super::{action, cont, removes, s, ADULT, DATA};
use crate::ap::saved;
use crate::bfevfl::{idx, Bf, Event, Flow, Kind, Val};
use crate::byml::Byml;
use crate::error::{Error as E, Res};
use crate::open_world::{guard, trade};
use crate::romfs::Romfs;
use crate::staging::Out;

const NAME: &str = "OOTRRTradeHandIn";
const SET: &str = "EventTriggerSetGameDataBool";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Take,
    Sets(&'static str),
}

pub const HAND_INS: [(&str, &str, Spot); 11] = [
    ("PocketCucco", trade::TALON, Spot::Sets(trade::CROWED)),
    ("CojiroCucco", "Npc_Hylia_017_Adult", Spot::Take),
    ("OddMushroom", "Npc_Hylia_053_Adult", Spot::Take),
    ("OddPowder", "Npc_Kokiri_Fado_Adult", Spot::Take),
    ("PoacherSaw", "Npc_Hylia_012_Adult", Spot::Take),
    ("BrokenSword", trade::BIGGORON, Spot::Take),
    ("Prescription", "Npc_Zora_KingZora_adult", Spot::Take),
    ("EyeballFrog", "Npc_Hylia_045_Adult", Spot::Take),
    ("EyeDrop", "Dm_DeathMtTrail_0050", Spot::Take),
    ("ClaimCheck", trade::BIGGORON, Spot::Sets(trade::GIVEN)),
    ("PocketCucco", trade::ANJU, Spot::Take),
];

pub fn flag(item: &str) -> String {
    format!("OOTRR_TradeGiven_{item}")
}

pub fn flags() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for h in &HAND_INS {
        let f: String = flag(h.0);
        if !out.contains(&f) {
            out.push(f);
        }
    }
    out
}

fn sets(f: &Flow, e: &Event, name: &str) -> bool {
    let Kind::Action { actor, act, params: Some(p), .. } = &e.kind else { return false };
    let a: Option<&String> = f.actors.get(usize::from(*actor)).and_then(|x| x.actions.get(usize::from(*act)));
    a.is_some_and(|a| a == SET) && guard::text(&e.kind, "GameDataName") == Some(name) && matches!(p.get("Value"), Some(Val::Bool(v)) if *v != 0)
}

fn takes(f: &Flow, e: &Event, item: &str) -> bool {
    removes(f, e, &ADULT).is_some_and(|k| ADULT.items[k].slot == item)
}

pub fn mark(f: &mut Flow) -> Res<usize> {
    if f.events.iter().any(|e| e.name.starts_with(NAME)) {
        return Err(E::Msg(format!("trade hand ins: {} is already patched", f.name)));
    }
    let mut n: usize = 0;
    let own: Vec<&(&str, &str, Spot)> = HAND_INS.iter().filter(|h| h.1 == f.name).collect();
    for (item, _, spot) in own {
        let at: Vec<usize> = (0..f.events.len())
            .filter(|&i| match spot {
                Spot::Take => takes(f, &f.events[i], item),
                Spot::Sets(name) => sets(f, &f.events[i], name),
            })
            .collect();
        if at.is_empty() {
            return Err(E::Msg(format!("trade hand ins: {} has no hand in of {item}, the game files differ", f.name)));
        }
        let (a, x): (u16, u16) = action(f, DATA, SET)?;
        for i in at {
            let new: u16 = idx(f.events.len())?;
            let Kind::Action { next, .. } = &mut f.events[i].kind else { continue };
            let then: u16 = std::mem::replace(next, new);
            let p: Vec<(&str, Val)> = vec![("Index", Val::Int(-1)), ("GameDataName", s(&flag(item))), ("Value", Val::Bool(1))];
            f.push_as(NAME, Kind::Action { next: then, actor: a, act: x, params: cont(p) })?;
            n += 1;
        }
    }
    Ok(n)
}

pub fn mark_bf(b: &mut Bf, flow: &str) -> Res<usize> {
    mark(guard::flow_mut(b, flow)?)
}

pub fn flows() -> Vec<&'static str> {
    let mut out: Vec<&str> = HAND_INS.iter().map(|h| h.1).collect();
    out.sort_unstable();
    out.dedup();
    out
}

pub fn stage(rf: &mut Romfs, late: &mut Vec<Out>, work: &std::path::Path) -> Res<()> {
    for flow in flows() {
        crate::story_skip::stage_late(rf, late, work, flow, |b| mark_bf(b, flow).map(|_| ()))?;
    }
    Ok(())
}

pub fn stage_flags(rf: &mut Romfs, more: &mut Vec<Out>, checks: bool) -> Res<()> {
    if !checks {
        return Ok(());
    }
    crate::dungeon_grant::merge(rf, more, crate::chest_slot::LIST, |raw| {
        let mut y: Byml = Byml::parse(raw)?;
        saved::add_bools(&mut y, &flags())?;
        y.write()
    })
}
