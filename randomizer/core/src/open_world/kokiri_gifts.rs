//! The two Kokiri chores that pay a Blue Rupee, kept open for the whole childhood.
//!
//! Kokiri 005 weeds Saria's yard and thanks Link once the three yard weeds are cut (the logic module
//! KokiriForest_Common_Level_All_01_b11a holds `KokiriForest_Npc_Kokiri_005_Child_Talk_01` true
//! while all three are gone). Kokiri 008 trains by the practice rocks and pays once all eight are
//! broken (KokiriForest_Common_Level_All_01_6aaf, `..._LiftRock_AllBroken`). Neither module reads
//! the story, but the game only offers the reward from the talk the NPC has before the Deku Tree
//! (the `GameStarted` branch of its Talk entry). After the Forest Stone, after the castle, and with
//! the Open Forest (crate::open_world::kokiri pins the Forest Stone as done) the talk never reaches
//! it again.
//!
//! Each post-Deku branch of the Talk entry now first asks whether the chore is done and not yet
//! paid, and if so runs the game's own reward part: the plain Kokiri talk opening, then the reward
//! entry (its hand over is the location "KF Kokiri Weeding Reward" or "KF Kokiri Rock Lifting
//! Reward", so the location patcher's shuffled item is inside it). The reward part sets the paid
//! flag itself (a saved flag), so the gift runs once. The pre-Deku branch keeps the game's own
//! offer. Both flows are the child NPCs', so an adult never gets either.

use crate::bfevfl::flow::NONE;
use crate::bfevfl::{Bf, Event, Flow, Kind, Val};
use crate::error::{Error, Res};
use crate::romfs::Romfs;
use crate::staging::Out;

use super::guard;
use super::quest_order::{ask, BOOL_QUERY};

pub const WEEDING_LOC: &str = "KF Kokiri Weeding Reward";
pub const ROCKS_LOC: &str = "KF Kokiri Rock Lifting Reward";

/// A chore whose reward stays open: the switches of the Talk entry whose true case leaves the
/// pre-Deku talk, the chore's done and paid flags, and the events whose calls are copied (the talk
/// opening and the reward entry).
#[derive(Clone, Copy, Debug)]
pub struct Chore {
    pub loc: &'static str,
    pub flow: &'static str,
    /// (event name, flag it reads): the Talk entry's story switches, case 0 (true) leaves the
    /// pre-Deku talk.
    pub branches: [(&'static str, &'static str); 2],
    pub done: &'static str,
    pub paid: &'static str,
    /// The game's own talk opening before its reward call (InitTalk:InitTalk_KokiriOnly).
    pub opening: &'static str,
    /// The game's own call of the reward entry.
    pub reward: (&'static str, &'static str),
    /// The hand over inside the reward entry (the location's edit): (event index, event name).
    pub give: (usize, &'static str),
    pub prefix: &'static str,
}

pub const GOTO: &str = "Goto_HyruleCastle_IsCompleted_Exp";
pub const STONE: &str = "Get_StoneOfForest_IsCompleted_Exp";
pub const TALK: &str = "Talk";
const INIT: (&str, &str) = ("InitTalk", "InitTalk_KokiriOnly");

pub const CHORES: [Chore; 2] = [
    Chore {
        loc: WEEDING_LOC,
        flow: "Npc_Kokiri_005_Child",
        branches: [("Event10", GOTO), ("Event11", STONE)],
        done: "KokiriForest_Npc_Kokiri_005_Child_Talk_01",
        paid: "HaveTalked_Special.Npc_Kokiri_005_Child_Talk_Event35",
        opening: "Event34",
        reward: ("Event8", "WeedingCompleted"),
        give: (122, "Event92"),
        prefix: "OOTRRChoreWeeds",
    },
    Chore {
        loc: ROCKS_LOC,
        flow: "Npc_Kokiri_008_Child",
        branches: [("Event8", GOTO), ("Event15", STONE)],
        done: "KokiriForest_Npc_Kokiri_008_Child_LiftRock_AllBroken",
        paid: "KokiriForest_Npc_Kokiri_008_Child_AlreadyPaid",
        opening: "Event0",
        reward: ("Event27", "LiftRock_AllBroken_Talk"),
        give: (218, "Event224"),
        prefix: "OOTRRChoreRocks",
    },
];

pub const NOTE: &str = "The Kokiri weeding and rock lifting chores pay their reward once at any point of the childhood, also after the Deku Tree and with the Open Forest.";

fn named(f: &Flow, name: &str) -> Res<usize> {
    let hits: Vec<usize> = (0..f.events.len()).filter(|&i| f.events[i].name == name).collect();
    match hits.as_slice() {
        [i] => Ok(*i),
        _ => Err(Error::Msg(format!("kokiri gifts: expected one {name} in {}, found {}, the game files differ", f.name, hits.len()))),
    }
}

fn push(f: &mut Flow, name: String, kind: Kind) -> Res<u16> {
    let at: u16 = guard::idx(f.events.len())?;
    f.events.push(Event { name, kind });
    Ok(at)
}

/// A copy of the sub call at event `name` (which must call `flow:entry`) that goes on to `next`.
fn call_copy(f: &Flow, name: &str, want: (&str, &str), next: u16) -> Res<Kind> {
    let i: usize = named(f, name)?;
    match &f.events[i].kind {
        Kind::Sub { params, flow, entry, .. } if flow == want.0 && entry == want.1 => Ok(Kind::Sub { next, params: params.clone(), flow: flow.clone(), entry: entry.clone() }),
        _ => Err(Error::Msg(format!("kokiri gifts: {} {name} no longer calls {}:{}, the game files differ", f.name, want.0, want.1))),
    }
}

fn flag_of(k: &Kind) -> Option<&str> {
    match k.params()?.get("GameDataName")? {
        Val::Str(s) => Some(s.as_str()),
        _ => None,
    }
}

/// Adds the chore's reward branch in front of both post-Deku branches of its Talk entry. Returns
/// how many switch cases now lead to it.
pub fn hook(b: &mut Bf, c: &Chore) -> Res<usize> {
    let f: &mut Flow = guard::flow_mut(b, c.flow)?;
    if f.events.iter().any(|e| e.name.starts_with(c.prefix)) {
        return Err(Error::Msg(format!("kokiri gifts: {} already has its chore reward branch", c.flow)));
    }
    if f.events.get(c.give.0).map(|e| e.name.as_str()) != Some(c.give.1) {
        return Err(Error::Msg(format!("kokiri gifts: {} event {} is not {}, the game files differ", c.flow, c.give.0, c.give.1)));
    }
    let talk: usize = f.entries.iter().position(|e| e.name == TALK).ok_or_else(|| Error::Msg(format!("kokiri gifts: {} has no {TALK} entry, the game files differ", c.flow)))?;
    let reward: Kind = call_copy(f, c.reward.0, ("", c.reward.1), NONE)?;
    let reward: u16 = push(f, format!("{}Reward", c.prefix), reward)?;
    let opening: Kind = call_copy(f, c.opening, INIT, reward)?;
    let opening: u16 = push(f, format!("{}Opening", c.prefix), opening)?;
    let mut n: usize = 0;
    for (k, (name, flag)) in c.branches.iter().enumerate() {
        let sw: usize = named(f, name)?;
        if flag_of(&f.events[sw].kind) != Some(*flag) {
            return Err(Error::Msg(format!("kokiri gifts: {} {name} no longer reads {flag}, the game files differ", c.flow)));
        }
        let old: u16 = match &f.events[sw].kind {
            Kind::Switch { cases, .. } => cases.iter().find(|x| x.val == 0).map(|x| x.ev).ok_or_else(|| Error::Msg(format!("kokiri gifts: {} {name} has no true case", c.flow)))?,
            _ => return Err(Error::Msg(format!("kokiri gifts: {} {name} is not a switch", c.flow))),
        };
        let owed: u16 = ask(f, BOOL_QUERY, c.paid, old, opening, format!("{}{k}Paid", c.prefix))?;
        let top: u16 = ask(f, BOOL_QUERY, c.done, owed, old, format!("{}{k}Done", c.prefix))?;
        if let Kind::Switch { cases, .. } = &mut f.events[sw].kind {
            for x in cases.iter_mut().filter(|x| x.ev == old) {
                x.ev = top;
                n += 1;
            }
        }
    }
    let e = &mut f.entries[talk];
    for s in [opening, reward] {
        if !e.subs.contains(&s) {
            e.subs.push(s);
        }
    }
    Ok(n)
}

/// Stages both chores as late files, on top of the location edits and the Open Forest pins.
pub fn stage_late(rf: &mut Romfs, late: &mut Vec<Out>, work: &std::path::Path) -> Res<()> {
    for c in &CHORES {
        crate::story_skip::stage_late(rf, late, work, c.flow, |b| hook(b, c).map(|_| ()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap as BM;
    use std::path::PathBuf as PB;

    fn real() -> Option<PB> {
        let p: PB = ootrr_game::test_romfs::path();
        if p.join("Pack").join("ZsDic.pack.zs").is_file() {
            Some(p)
        } else {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            None
        }
    }

    fn load(rf: &mut Romfs, c: &Chore) -> Bf {
        Bf::parse(&rf.read_zs(&format!("Event/EventFlow/{}.bfevfl.zs", c.flow)).unwrap()).unwrap()
    }

    /// Every event the Talk entry can reach (local sub calls followed), with the bool switches on
    /// the named flags taking their given case and every other switch taking all of its cases.
    fn reach(f: &Flow, flags: &BM<&str, bool>) -> Vec<bool> {
        let mut seen: Vec<bool> = vec![false; f.events.len()];
        let mut todo: Vec<u16> = vec![f.entries.iter().find(|e| e.name == TALK).unwrap().main];
        while let Some(at) = todo.pop() {
            if at == NONE || seen[at as usize] {
                continue;
            }
            seen[at as usize] = true;
            let k: &Kind = &f.events[at as usize].kind;
            match k {
                Kind::Action { next, .. } | Kind::Join { next } => todo.push(*next),
                Kind::Sub { next, flow, entry, .. } => {
                    todo.push(*next);
                    if flow.is_empty() {
                        todo.push(f.entries.iter().find(|e| e.name == *entry).unwrap().main);
                    }
                }
                Kind::Switch { cases, .. } => match flag_of(k).and_then(|n| flags.get(n)) {
                    Some(v) => todo.extend(cases.iter().filter(|c| c.val == if *v { 0 } else { 1 }).map(|c| c.ev)),
                    None => todo.extend(cases.iter().map(|c| c.ev)),
                },
                Kind::SubSwitch { cases, flow, entry, .. } => {
                    todo.extend(cases.iter().map(|c| c.ev));
                    if flow.is_empty() {
                        todo.push(f.entries.iter().find(|e| e.name == *entry).unwrap().main);
                    }
                }
                Kind::Fork { join, forks } => {
                    todo.push(*join);
                    todo.extend(forks.iter().copied());
                }
                Kind::Label { .. } => {}
            }
        }
        seen
    }

    fn state(c: &Chore, stone: bool, goto: bool, done: bool, paid: bool) -> BM<&'static str, bool> {
        [(STONE, stone), (GOTO, goto), (c.done, done), (c.paid, paid)].into_iter().collect()
    }

    #[test]
    fn the_game_offers_the_rewards_only_before_the_deku_tree() {
        let Some(root) = real() else { return };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        for c in &CHORES {
            let b: Bf = load(&mut rf, c);
            let f: &Flow = b.flows.iter().find(|f| f.name == c.flow).unwrap();
            assert!(reach(f, &state(c, false, false, true, false))[c.give.0], "{}", c.flow);
            assert!(!reach(f, &state(c, true, false, true, false))[c.give.0], "{}", c.flow);
            assert!(!reach(f, &state(c, true, true, true, false))[c.give.0], "{}", c.flow);
        }
    }

    #[test]
    fn the_rewards_stay_open_after_the_deku_tree_and_run_once() {
        let Some(root) = real() else { return };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        for c in &CHORES {
            let mut b: Bf = load(&mut rf, c);
            assert_eq!(hook(&mut b, c).unwrap(), 2, "{}", c.flow);
            assert!(hook(&mut b, c).is_err(), "{} took the hook twice", c.flow);
            let back: Bf = Bf::parse(&b.write().unwrap()).unwrap();
            assert_eq!(back, b);
            // The Open Forest pins stack on top and keep the branch.
            crate::open_world::kokiri::pin_flow(&mut b, c.flow).unwrap();
            for pinned in [false, true] {
                let f: &Flow = if pinned { b.flows.iter().find(|f| f.name == c.flow).unwrap() } else { back.flows.iter().find(|f| f.name == c.flow).unwrap() };
                for (stone, goto) in [(false, false), (true, false), (true, true), (false, true)] {
                    if pinned && !stone {
                        continue;
                    }
                    assert!(reach(f, &state(c, stone, goto, true, false))[c.give.0], "{} stone {stone} castle {goto}", c.flow);
                    if stone || goto {
                        assert!(!reach(f, &state(c, stone, goto, true, true))[c.give.0], "{} pays twice", c.flow);
                        assert!(!reach(f, &state(c, stone, goto, false, false))[c.give.0], "{} pays for an unfinished chore", c.flow);
                    }
                }
            }
        }
    }

    #[test]
    fn the_reward_parts_set_the_paid_flag() {
        let Some(root) = real() else { return };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        for c in &CHORES {
            let b: Bf = load(&mut rf, c);
            let f: &Flow = b.flows.iter().find(|f| f.name == c.flow).unwrap();
            let main: u16 = f.entries.iter().find(|e| e.name == c.reward.1).unwrap().main;
            let mut seen: Vec<bool> = vec![false; f.events.len()];
            let mut todo: Vec<u16> = vec![main];
            let mut sets: bool = false;
            while let Some(at) = todo.pop() {
                if at == NONE || seen[at as usize] {
                    continue;
                }
                seen[at as usize] = true;
                let k: &Kind = &f.events[at as usize].kind;
                if matches!(k, Kind::Action { .. }) && flag_of(k) == Some(c.paid) && k.params().and_then(|p| p.get("Value")).is_some_and(|v| matches!(v, Val::Bool(x) if *x != 0)) {
                    sets = true;
                }
                match k {
                    Kind::Action { next, .. } | Kind::Join { next } => todo.push(*next),
                    Kind::Sub { next, flow, entry, .. } => {
                        todo.push(*next);
                        if flow.is_empty() {
                            todo.push(f.entries.iter().find(|e| e.name == *entry).unwrap().main);
                        }
                    }
                    Kind::Switch { cases, .. } | Kind::SubSwitch { cases, .. } => todo.extend(cases.iter().map(|c| c.ev)),
                    Kind::Fork { join, forks } => {
                        todo.push(*join);
                        todo.extend(forks.iter().copied());
                    }
                    Kind::Label { .. } => {}
                }
            }
            assert!(sets, "{} never sets {}", c.flow, c.paid);
            assert!(seen[c.give.0], "{} reward entry does not reach the hand over", c.flow);
        }
    }
}
