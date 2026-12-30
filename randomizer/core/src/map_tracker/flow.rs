use std::collections::BTreeMap as BM;

use crate::bfevfl::{Bf, Case, Flow, Kind, Val};
use crate::difficulty::flows::DATA;
use crate::error::{Error as E, Res};
use crate::flair::gameover::{act_slot, cont, push, qry_slot};
use crate::hints::STONES;
use crate::map_tracker::{flag_name, Mark};

pub const FLOW_NAME: &str = "GossipStone";
pub const TALK_ACTOR: &str = "Npc_EventStarter";
pub const TALK: &str = "EventTalkWithInstanceNameLabel";
pub const STONE_QUERY: &str = "EventQueryGossipStoneCheckInstanceName";
pub const SET_FLOAT: &str = "EventTriggerSetGameDataFloat";
pub const SWITCH_NAME: &str = "Ootrr_MapHint_Switch";
const SHOWN: f32 = 1.0;

fn talk_event(f: &Flow) -> Res<usize> {
    let is_talk = |k: &Kind| -> bool {
        matches!(k, Kind::Action { actor, act, .. }
            if f.actors.get(*actor as usize).is_some_and(|a| a.name == TALK_ACTOR && a.actions.get(*act as usize).map(String::as_str) == Some(TALK)))
    };
    let hits: Vec<usize> = (0..f.events.len()).filter(|&i| is_talk(&f.events[i].kind)).collect();
    match hits.as_slice() {
        [one] => Ok(*one),
        _ => Err(E::Msg(format!("map tracker: expected one {TALK} event, found {}", hits.len()))),
    }
}

pub fn patch(raw: &[u8], marks: &[Mark]) -> Res<Vec<u8>> {
    let mut b: Bf = Bf::parse(raw)?;
    let f: &mut Flow = b.flows.iter_mut().find(|f| f.name == FLOW_NAME).ok_or(E::Format("map tracker: the gossip stone flow is missing"))?;
    if f.events.iter().any(|e| e.name == SWITCH_NAME) {
        return Err(E::Format("map tracker: the gossip stone flow is already patched"));
    }
    let talk: usize = talk_event(f)?;
    let after: u16 = match &f.events[talk].kind {
        Kind::Action { next, .. } => *next,
        _ => return Err(E::Format("map tracker: the gossip stone talk is not an action")),
    };
    let (sa, set): (u16, u16) = act_slot(f, DATA, SET_FLOAT)?;
    let mut by_pin: BM<&str, u16> = BM::new();
    let mut by_stone: BM<u32, u16> = BM::new();
    for m in marks {
        let ev: u16 = match by_pin.get(m.pin) {
            Some(ev) => *ev,
            None => {
                let flag: String = flag_name(m.pin);
                let params: Vec<(&str, Val)> = vec![("GameDataName", Val::Str(flag.clone())), ("Index", Val::Int(-1)), ("Value", Val::Float(SHOWN))];
                let ev: u16 = push(f, &flag, Kind::Action { next: after, actor: sa, act: set, params: cont(params) })?;
                by_pin.insert(m.pin, ev);
                ev
            }
        };
        by_stone.insert(m.stone, ev);
    }
    let last: u32 = u32::try_from(STONES).map_err(|_| E::Format("map tracker: too many gossip stones"))?;
    let cases: Vec<Case> = (0..=last).map(|val| Case { val, ev: by_stone.get(&val).copied().unwrap_or(after) }).collect();
    let (qa, query): (u16, u16) = qry_slot(f, TALK_ACTOR, STONE_QUERY)?;
    let switch: u16 = push(f, SWITCH_NAME, Kind::Switch { actor: qa, query, cases, params: None })?;
    if let Kind::Action { next, .. } = &mut f.events[talk].kind {
        *next = switch;
    }
    b.write_checked()
}
