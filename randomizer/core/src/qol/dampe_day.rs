use crate::byml::{Byml, Node};
use crate::error::{Error, Res};
use crate::qol::Have;
use crate::romfs::Romfs;
use crate::staging::Out;

pub const SETTING: &str = "dampe_tour_any_time";
pub const NUM: u16 = 765;
pub const LOGIC_KEY: &str = "dampe_tour_any_time";
pub const TOUR: &str = "Graveyard Dampe Gravedigging Tour";
pub const FILE: &str = "Component/AIScheduleParam/Npc_Hylia_Dampe_001.game__component__AIScheduleParam.bgyml";

const DEFAULT: &str = "DefaultSchedule";
const CONDS: &str = "ConditionalSchedule";
const ACTION: &str = "ActionSchedule";
const START: &str = "StartTime";
const MINUTES: &str = "StartTime_Minutes";
const DROP: [&str; 2] = [START, MINUTES];
const DIVISION: &str = "ActionTimeDivision";
const ALWAYS: &str = "Always";
const NIGHT: i64 = 20;
const MORNING: i64 = 6;
const BLOCKS: usize = 2;

pub const NOTE: &str = "Dampé's gravedigging tour at any time of day: Dampé keeps his night routine around the clock. In his schedule the default list and the workplace list each become one always-on entry, his 20:00 entry with no start time, the same shape as his tour list, so he has no morning switch and never goes home for the day. His talk asks which routine he is in and never the clock, so it follows the schedule with no edit of its own. The logic expects the tour as a child by day or by night. Untested in game.";

fn hour(n: &Node) -> Option<i64> {
    match n.get(START) {
        Some(Node::I32(v)) => Some(*v as i64),
        Some(Node::U32(v)) => Some(*v as i64),
        Some(Node::I64(v)) => Some(*v),
        Some(Node::U64(v)) => Some(*v as i64),
        _ => None,
    }
}

fn always() -> u32 {
    ootrr_game::murmur::murmur3_32(ALWAYS.as_bytes(), 0)
}

fn night_all_day(block: &mut Node) -> Res<bool> {
    let Some(list) = block.get_mut(ACTION).and_then(|a| a.as_arr_mut()) else {
        return Ok(false);
    };
    let night: Vec<usize> = (0..list.len()).filter(|&i| hour(&list[i]) == Some(NIGHT)).collect();
    let morning: Vec<usize> = (0..list.len()).filter(|&i| hour(&list[i]) == Some(MORNING)).collect();
    match (night.as_slice(), morning.as_slice()) {
        ([], []) => Ok(false),
        ([i], [_]) if list.len() == 2 => {
            let mut e: Node = list[*i].clone();
            for k in DROP {
                e.remove(k);
            }
            match e.get(DIVISION) {
                Some(Node::U32(_)) => {
                    e.set(DIVISION, Node::U32(always()));
                }
                _ => return Err(Error::Format("dampe any time: a schedule entry has no time division, the game files differ")),
            }
            *list = vec![e];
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

pub fn stage(rf: &Romfs, have: Have) -> Res<Out> {
    crate::qol::edit_plain(rf, have, FILE, patch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bfevfl::{Bf, Kind};

    const FLOWS: [&str; 2] = ["Npc_Hylia_Dampe_001", "Npc_Hylia_Dampe_001.110"];
    const ROUTINE: &str = "EventQueryAIScheduleCheckActorActionAll";
    const CLOCK: &str = "Time";

    fn entry(start: u32, minutes: Option<u32>, kind: u32, walk: &str) -> Node {
        let mut m: Vec<(String, Node)> = vec![("ActionTimeDivision".to_string(), Node::U32(kind + 1)), ("ActionType".to_string(), Node::U32(kind))];
        if let Some(x) = minutes {
            m.push((MINUTES.to_string(), Node::U32(x)));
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
    fn each_day_and_night_list_becomes_one_always_on_night_entry() {
        let before: Byml = schedule();
        let after: Byml = Byml::parse(&patch(&before.write().unwrap()).unwrap()).unwrap();
        let (b, a): (Vec<Node>, Vec<Node>) = (blocks(&before), blocks(&after));
        for k in [0, 1] {
            let (old, new): (Vec<Node>, Vec<Node>) = (acts(&b[k]), acts(&a[k]));
            assert_eq!(new.len(), 1, "{k}");
            assert_eq!(new[0].get(START), None);
            assert_eq!(new[0].get(MINUTES), None);
            assert_eq!(new[0].get(DIVISION), Some(&Node::U32(always())));
            for f in ["ActionType", "Setting"] {
                assert_eq!(new[0].get(f), old[0].get(f), "{k} {f}");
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

    #[test]
    fn the_game_talk_flows_take_the_edit() {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.is_dir() {
            eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", p.display());
            return;
        }
        let mut rf: Romfs = Romfs::open(&p).unwrap();
        for name in FLOWS {
            let b: Bf = Bf::parse(&rf.read_zs(&format!("Event/EventFlow/{name}.bfevfl.zs")).unwrap()).unwrap();
            let mut routine: usize = 0;
            for f in &b.flows {
                for a in &f.actors {
                    for q in &a.queries {
                        assert!(!q.contains(CLOCK), "{name} {} can ask {q}", f.name);
                    }
                }
                for e in &f.events {
                    let Kind::Switch { actor, query, .. } = &e.kind else {
                        continue;
                    };
                    if f.actors[*actor as usize].queries[*query as usize] == ROUTINE {
                        routine += 1;
                    }
                }
            }
            assert!(routine > 0, "{name} never asks which routine Dampé is in");
        }
    }

    #[test]
    fn the_game_schedule_takes_the_edit() {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.is_dir() {
            eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", p.display());
            return;
        }
        let rf: Romfs = Romfs::open(&p).unwrap();
        let raw: Vec<u8> = rf.read(FILE).unwrap();
        let before: Byml = Byml::parse(&raw).unwrap();
        let y: Byml = Byml::parse(&patch(&raw).unwrap()).unwrap();
        let (b, a): (Vec<Node>, Vec<Node>) = (blocks(&before), blocks(&y));
        let tour: Vec<Node> = acts(&b[2]);
        assert_eq!(tour.len(), 1);
        assert_eq!(tour[0].get(DIVISION), Some(&Node::U32(always())), "the tour entry is not tagged Always");
        assert_eq!(tour[0].get(START), None);
        for k in [0, 1] {
            let old: Vec<Node> = acts(&b[k]);
            let new: Vec<Node> = acts(&a[k]);
            let night: &Node = old.iter().find(|e| hour(e) == Some(NIGHT)).unwrap();
            assert_eq!(new.len(), 1);
            assert_eq!(new[0].get("ActionType"), night.get("ActionType"));
            assert_eq!(new[0].get(START), None);
            assert_eq!(new[0].get(DIVISION), Some(&Node::U32(always())));
        }
        assert_eq!(b[2], a[2]);
    }
}
