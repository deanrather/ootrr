use crate::bfevfl::{Bf, Case, Kind, Val};
use crate::byml::{Byml, Node};
use crate::error::{Error, Res};
use crate::qol::Have;
use crate::romfs::Romfs;
use crate::staging::Out;

pub const SETTING: &str = "dampe_tour_any_time";
pub const NUM: u16 = 212;
pub const LOGIC_KEY: &str = "dampe_tour_any_time";
pub const TOUR: &str = "Graveyard Dampe Gravedigging Tour";
pub const FILE: &str = "Component/AIScheduleParam/Npc_Hylia_Dampe_001.game__component__AIScheduleParam.bgyml";

pub const FLOWS: [&str; 2] = ["Npc_Hylia_Dampe_001", "Npc_Hylia_Dampe_001.110"];

const RANGE: &str = "EventQueryIsCurrentTimeInSpecifiedTimeRange";
const RANGE_START: &str = "StartTime";
const RANGE_END: [&str; 2] = ["EndTime", "EndTme"];
const OTHER_TIME: [&str; 4] = ["EventQueryTimeDivision", "EventQueryCheckTime", "EventQueryGreetingTimeDivision", "EventQueryIsSunSongMakesMiddleTimeFromCurrentBanc"];
const MIDNIGHT: i64 = 0;
const DEFAULT: &str = "DefaultSchedule";
const CONDS: &str = "ConditionalSchedule";
const ACTION: &str = "ActionSchedule";
const START: &str = "StartTime";
const KEEP: [&str; 2] = [START, "Minutes"];
const NIGHT: i64 = 20;
const MORNING: i64 = 6;
const BLOCKS: usize = 2;

pub const NOTE: &str = "Dampé's gravedigging tour at any time of day: Dampé keeps his night routine around the clock. In his schedule the 06:00 entry of the default list and of the workplace list becomes a copy of the 20:00 entry, so he no longer goes home for the day, and every time-of-day check in his talk flows answers as at midnight. The logic expects the tour as a child by day or by night. Untested in game.";

fn hour(n: &Node) -> Option<i64> {
    match n.get(START) {
        Some(Node::I32(v)) => Some(*v as i64),
        Some(Node::U32(v)) => Some(*v as i64),
        Some(Node::I64(v)) => Some(*v),
        Some(Node::U64(v)) => Some(*v as i64),
        _ => None,
    }
}

fn night_all_day(block: &mut Node) -> Res<bool> {
    let Some(list) = block.get_mut(ACTION).and_then(|a| a.as_arr_mut()) else {
        return Ok(false);
    };
    let night: Vec<usize> = (0..list.len()).filter(|&i| hour(&list[i]) == Some(NIGHT)).collect();
    let morning: Vec<usize> = (0..list.len()).filter(|&i| hour(&list[i]) == Some(MORNING)).collect();
    match (night.as_slice(), morning.as_slice()) {
        ([], []) => Ok(false),
        ([i], [j]) if list.len() == 2 => {
            let mut e: Node = list[*i].clone();
            for k in KEEP {
                match list[*j].get(k) {
                    Some(v) => {
                        e.set(k, v.clone());
                    }
                    None => {
                        e.remove(k);
                    }
                }
            }
            list[*j] = e;
            Ok(true)
        }
        _ => Err(Error::Format("dampe any time: a schedule list is not one 20:00 entry and one 06:00 entry, the game files differ")),
    }
}

pub fn patch(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let mut n: usize = 0;
    let d: &mut Node = y.root.get_mut(DEFAULT).ok_or(Error::Format("dampe any time: Dampé's schedule has no default, the game files differ"))?;
    if night_all_day(d)? {
        n += 1;
    }
    if let Some(conds) = y.root.get_mut(CONDS).and_then(|c| c.as_arr_mut()) {
        for c in conds.iter_mut() {
            if night_all_day(c)? {
                n += 1;
            }
        }
    }
    if n != BLOCKS {
        return Err(Error::Msg(format!("dampe any time: expected {BLOCKS} day and night lists in Dampé's schedule, found {n}, the game files differ")));
    }
    y.write()
}

fn int(v: Option<&Val>) -> Option<i64> {
    match v? {
        Val::Int(x) => Some(*x as i64),
        _ => None,
    }
}

fn in_range(start: i64, end: i64, t: i64) -> bool {
    if start <= end {
        t >= start && t < end
    } else {
        t >= start || t < end
    }
}

pub fn patch_flow(b: &mut Bf) -> Res<usize> {
    let mut n: usize = 0;
    for f in b.flows.iter_mut() {
        let queries: Vec<Vec<String>> = f.actors.iter().map(|a| a.queries.clone()).collect();
        for e in f.events.iter_mut() {
            let Kind::Switch { actor, query, cases, params } = &mut e.kind else {
                continue;
            };
            let q: &str = queries.get(*actor as usize).and_then(|qs| qs.get(*query as usize)).map(|q| q.as_str()).unwrap_or("");
            if OTHER_TIME.contains(&q) {
                return Err(Error::Msg(format!("dampe any time: {} asks {q} in {}, which this edit does not answer yet", f.name, e.name)));
            }
            if q != RANGE {
                continue;
            }
            let c = params.as_ref();
            let start: Option<i64> = int(c.and_then(|c| c.get(RANGE_START)));
            let end: Option<i64> = RANGE_END.iter().find_map(|k| int(c.and_then(|c| c.get(k))));
            let (Some(start), Some(end)) = (start, end) else {
                return Err(Error::Msg(format!("dampe any time: the time range in {} {} is not fixed hours", f.name, e.name)));
            };
            let pick: u32 = if in_range(start, end, MIDNIGHT) { 0 } else { 1 };
            let to: u16 = cases.iter().find(|c| c.val == pick).map(|c| c.ev).ok_or_else(|| Error::Msg(format!("dampe any time: {} {} has no case {pick}", f.name, e.name)))?;
            *cases = cases.iter().map(|c| Case { val: c.val, ev: to }).collect();
            n += 1;
        }
    }
    Ok(n)
}

pub fn stage(rf: &Romfs, have: Have) -> Res<Out> {
    crate::qol::edit_plain(rf, have, FILE, patch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bfevfl::flow::NONE;
    use crate::bfevfl::{Actor, Cont, Event, Flow};

    fn entry(start: u32, minutes: Option<u32>, kind: u32, walk: &str) -> Node {
        let mut m: Vec<(String, Node)> = vec![("ActionTimeDivision".to_string(), Node::U32(kind + 1)), ("ActionType".to_string(), Node::U32(kind))];
        if let Some(x) = minutes {
            m.push(("Minutes".to_string(), Node::U32(x)));
        }
        m.push(("Setting".to_string(), Node::Map(vec![("MovingAS".to_string(), Node::Str(walk.to_string()))])));
        m.push((START.to_string(), Node::U32(start)));
        Node::Map(m)
    }

    fn block(flag: Option<&str>, acts: Vec<Node>) -> Node {
        let mut m: Vec<(String, Node)> = vec![(ACTION.to_string(), Node::Arr(acts))];
        if let Some(f) = flag {
            m.push(("ConditionFlag".to_string(), Node::Str(f.to_string())));
        }
        m.push(("EventEntry".to_string(), Node::Map(vec![("OnPlayerTalk".to_string(), Node::Str("talk".to_string()))])));
        Node::Map(m)
    }

    fn schedule() -> Byml {
        let d: Node = block(None, vec![entry(20, None, 10, "Walk_Slowly"), entry(6, Some(0), 20, "Act_Care")]);
        let work: Node = block(Some("Flag_Work"), vec![entry(20, None, 30, "Dig"), entry(6, Some(0), 20, "Home")]);
        let tour: Node = block(Some("Flag_Tour"), vec![Node::Map(vec![("ActionTimeDivision".to_string(), Node::U32(7))])]);
        Byml { root: Node::Map(vec![(CONDS.to_string(), Node::Arr(vec![work, tour])), (DEFAULT.to_string(), d)]), version: 7, big: false }
    }

    fn blocks(y: &Byml) -> Vec<Node> {
        let mut v: Vec<Node> = vec![y.root.get(DEFAULT).unwrap().clone()];
        v.extend(y.root.get(CONDS).unwrap().as_arr().unwrap().iter().cloned());
        v
    }

    fn acts(n: &Node) -> Vec<Node> {
        n.get(ACTION).and_then(|a| a.as_arr()).unwrap().to_vec()
    }

    #[test]
    fn the_morning_entries_become_the_night_entries_at_six() {
        let before: Byml = schedule();
        let after: Byml = Byml::parse(&patch(&before.write().unwrap()).unwrap()).unwrap();
        let (b, a): (Vec<Node>, Vec<Node>) = (blocks(&before), blocks(&after));
        for k in [0, 1] {
            let (old, new): (Vec<Node>, Vec<Node>) = (acts(&b[k]), acts(&a[k]));
            assert_eq!(new[0], old[0]);
            assert_eq!(hour(&new[1]), Some(MORNING));
            assert_eq!(new[1].get("Minutes"), Some(&Node::U32(0)));
            for f in ["ActionTimeDivision", "ActionType", "Setting"] {
                assert_eq!(new[1].get(f), old[0].get(f), "{k} {f}");
            }
            assert_eq!(b[k].get("EventEntry"), a[k].get("EventEntry"));
            assert_eq!(b[k].get("ConditionFlag"), a[k].get("ConditionFlag"));
        }
        assert_eq!(b[2], a[2]);
    }

    #[test]
    fn a_schedule_that_differs_from_the_game_is_refused() {
        let mut y: Byml = schedule();
        y.root.get_mut(CONDS).unwrap().as_arr_mut().unwrap().remove(0);
        assert!(patch(&y.write().unwrap()).is_err());
        let mut z: Byml = schedule();
        z.root.get_mut(DEFAULT).unwrap().get_mut(ACTION).unwrap().as_arr_mut().unwrap().push(entry(12, None, 40, "Nap"));
        assert!(patch(&z.write().unwrap()).is_err());
        let mut w: Byml = schedule();
        w.root.get_mut(DEFAULT).unwrap().set(ACTION, Node::Arr(vec![entry(20, None, 10, "Walk_Slowly")]));
        assert!(patch(&w.write().unwrap()).is_err());
    }

    fn talk(q: &str, params: Option<Cont>) -> Bf {
        let a: Actor = Actor { name: "Npc_Hylia_Dampe_001".to_string(), sub: String::new(), arg: String::new(), actions: vec!["Say".to_string()], queries: vec!["EventQueryIsOnRecentTalkFlag".to_string(), q.to_string()], params: None, ep: 0, cut: 0 };
        let say = |n: &str| Event { name: n.to_string(), kind: Kind::Action { next: NONE, actor: 0, act: 0, params: None } };
        let ask: Event = Event { name: "Ask".to_string(), kind: Kind::Switch { actor: 0, query: 1, cases: vec![Case { val: 0, ev: 1 }, Case { val: 1, ev: 2 }], params } };
        let other: Event = Event { name: "Other".to_string(), kind: Kind::Switch { actor: 0, query: 0, cases: vec![Case { val: 0, ev: 1 }, Case { val: 1, ev: 2 }], params: None } };
        let f: Flow = Flow { name: "Npc_Hylia_Dampe_001".to_string(), actors: vec![a], events: vec![ask, say("Tour"), say("Home"), other], entries: Vec::new() };
        Bf { ver: [0, 4, 0, 0], bom: 0xFEFF, shift: 3, pad: 0, name: "Npc_Hylia_Dampe_001".to_string(), flows: vec![f], tls: Vec::new() }
    }

    fn hours(s: i32, e: &str, end: i32) -> Option<Cont> {
        Some(Cont { items: vec![(e.to_string(), Val::Int(end)), (RANGE_START.to_string(), Val::Int(s))] })
    }

    fn targets(b: &Bf, at: usize) -> Vec<u16> {
        match &b.flows[0].events[at].kind {
            Kind::Switch { cases, .. } => cases.iter().map(|c| c.ev).collect(),
            _ => Vec::new(),
        }
    }

    #[test]
    fn every_time_range_answers_as_at_midnight() {
        for (s, e, end, to) in [(6, "EndTime", 20, 2u16), (20, "EndTime", 6, 1), (18, "EndTme", 24, 2), (0, "EndTime", 6, 1)] {
            let mut b: Bf = talk(RANGE, hours(s, e, end));
            assert_eq!(patch_flow(&mut b).unwrap(), 1);
            assert_eq!(targets(&b, 0), vec![to, to], "{s}..{end}");
            assert_eq!(targets(&b, 3), vec![1, 2]);
        }
    }

    #[test]
    fn a_time_check_the_edit_cannot_answer_is_refused() {
        assert!(patch_flow(&mut talk("EventQueryTimeDivision", None)).is_err());
        assert!(patch_flow(&mut talk(RANGE, None)).is_err());
        let mut b: Bf = talk(RANGE, Some(Cont { items: vec![("EndTime".to_string(), Val::Arg("x".to_string())), (RANGE_START.to_string(), Val::Int(6))] }));
        assert!(patch_flow(&mut b).is_err());
        let mut c: Bf = talk("EventQueryIsOnRecentTalkFlag", None);
        assert_eq!(patch_flow(&mut c).unwrap(), 0);
    }

    #[test]
    fn the_game_talk_flows_take_the_edit() {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.is_dir() {
            eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", p.display());
            return;
        }
        let mut rf: Romfs = Romfs::open(&p).unwrap();
        let mut n: usize = 0;
        for f in FLOWS {
            let mut b: Bf = Bf::parse(&rf.read_zs(&format!("Event/EventFlow/{f}.bfevfl.zs")).unwrap()).unwrap();
            n += patch_flow(&mut b).unwrap();
        }
        assert!(n > 0);
    }

    #[test]
    fn the_game_schedule_takes_the_edit() {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.is_dir() {
            eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", p.display());
            return;
        }
        let rf: Romfs = Romfs::open(&p).unwrap();
        let out: Vec<u8> = patch(&rf.read(FILE).unwrap()).unwrap();
        let y: Byml = Byml::parse(&out).unwrap();
        for k in [0, 1] {
            let a: Vec<Node> = acts(&blocks(&y)[k]);
            assert_eq!(a[0].get("ActionType"), a[1].get("ActionType"));
        }
    }
}
