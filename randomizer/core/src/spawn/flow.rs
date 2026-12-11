//! The opening event at a rolled start. The game boots a new save straight at the start
//! (crate::spawn::boot) and then runs the opening there (Event/EventFlow/OpeningEvent, entry
//! Opening_Introduction). Some of its steps only make sense in Link's house: the terrain it
//! pins, the two fixed camera shots, the camera hand-over and the spot Navi is put at. Those
//! steps are taken out of the entry's path; the rest runs as shipped: the hour, the fades, the
//! quest step, the story writes of a new game (crate::start_state), the music and the autosave.
//!
//! The scene of Navi waking Link (crate::intro_skip) cannot play anywhere else, so a rolled
//! start always skips it.

use crate::bfevfl::flow::{Event, NONE};
use crate::bfevfl::{Actor, Flow, Kind};
use crate::error::{Error, Res};

pub const ENTRY: &str = "Opening_Introduction";
pub const SYSTEM: &str = "GameSystemActor";
pub const SAVE: &str = "EventTriggerRequestAutoSave";
pub const SCENE: (&str, &str) = ("EventSystemActor", "EventTransition");

/// The steps that are about Link's house, as actor and action.
pub const HOUSE: [(&str, &str); 5] = [
    ("TerrainSystemActor", "EventTerrainPinResource"),
    ("EventCamera", "EventMoveToTargetPosCamera"),
    ("EventCamera", "EventTriggerSendKeepStateMessageToPlayerCamera"),
    ("Npc_Navi", "EventWarpToTargetPosAndRot"),
    ("Npc_Navi", "EventTriggerNaviWarpToTargetPosAndRot"),
];

fn act<'a>(f: &'a Flow, e: &Event) -> Option<(&'a str, &'a str)> {
    let Kind::Action { actor, act, .. } = &e.kind else {
        return None;
    };
    let a: &Actor = f.actors.get(*actor as usize)?;
    Some((a.name.as_str(), a.actions.get(*act as usize)?.as_str()))
}

fn house(f: &Flow, i: usize) -> bool {
    act(f, &f.events[i]).is_some_and(|x| HOUSE.contains(&x))
}

/// Every event that can run from `main`, following next links, switch cases and forks.
fn chain(f: &Flow, main: u16) -> Vec<usize> {
    let mut seen: Vec<bool> = vec![false; f.events.len()];
    let mut todo: Vec<u16> = vec![main];
    let mut out: Vec<usize> = Vec::new();
    while let Some(i) = todo.pop() {
        let Some(e) = f.events.get(i as usize) else {
            continue;
        };
        if std::mem::replace(&mut seen[i as usize], true) {
            continue;
        }
        out.push(i as usize);
        match &e.kind {
            Kind::Action { next, .. } => todo.push(*next),
            Kind::Switch { cases, .. } => todo.extend(cases.iter().map(|c| c.ev)),
            Kind::Fork { join, forks } => {
                todo.push(*join);
                todo.extend(forks.iter().copied());
            }
            Kind::Join { next } => todo.push(*next),
            Kind::Sub { next, .. } => todo.push(*next),
            Kind::SubSwitch { cases, .. } => todo.extend(cases.iter().map(|c| c.ev)),
            Kind::Label { .. } => {}
        }
    }
    out.sort_unstable();
    out
}

fn entry(f: &Flow) -> Res<usize> {
    f.entries.iter().position(|e| e.name == ENTRY).ok_or(Error::Format("start location: the opening flow has no Opening_Introduction entry"))
}

/// The next house step on the entry's path and the event that takes its place: a house step
/// gives way to the step after it, and a fork with a house step in a branch to the step after
/// its join.
fn next_cut(f: &Flow, main: u16) -> Res<Option<(usize, u16)>> {
    let run: Vec<usize> = chain(f, main);
    for &i in &run {
        let Kind::Fork { join, forks } = &f.events[i].kind else {
            continue;
        };
        if !forks.iter().any(|b| chain(f, *b).into_iter().any(|j| house(f, j))) {
            continue;
        }
        let Some(Kind::Join { next }) = f.events.get(*join as usize).map(|e| &e.kind) else {
            return Err(Error::Format("start location: a fork of the opening does not end in a join"));
        };
        return Ok(Some((i, *next)));
    }
    for &i in &run {
        if !house(f, i) {
            continue;
        }
        let Kind::Action { next, .. } = &f.events[i].kind else {
            continue;
        };
        return Ok(Some((i, *next)));
    }
    Ok(None)
}

/// Sends everything that led to event `from` on to `to`.
fn redirect(f: &mut Flow, at: usize, from: usize, to: u16) {
    let hit = |x: &mut u16| {
        if *x as usize == from {
            *x = to;
        }
    };
    for e in f.events.iter_mut() {
        match &mut e.kind {
            Kind::Action { next, .. } | Kind::Join { next } | Kind::Sub { next, .. } => hit(next),
            Kind::Switch { cases, .. } | Kind::SubSwitch { cases, .. } => cases.iter_mut().for_each(|c| hit(&mut c.ev)),
            Kind::Fork { forks, .. } => forks.iter_mut().for_each(hit),
            Kind::Label { .. } => {}
        }
    }
    hit(&mut f.entries[at].main);
}

/// Every step the entry can run, as "Actor.Action", in the order the flow lists them.
pub fn steps(f: &Flow) -> Res<Vec<String>> {
    let at: usize = entry(f)?;
    Ok(chain(f, f.entries[at].main).into_iter().filter_map(|i| act(f, &f.events[i]).map(|(a, n)| format!("{a}.{n}"))).collect())
}

pub fn patch(f: &mut Flow) -> Res<()> {
    let at: usize = entry(f)?;
    let mut cut: usize = 0;
    while let Some((from, to)) = next_cut(f, f.entries[at].main)? {
        if to == NONE {
            return Err(Error::Format("start location: a step of the opening that belongs to Link's house ends the event, so it cannot be left out"));
        }
        redirect(f, at, from, to);
        cut += 1;
        if cut > f.events.len() {
            return Err(Error::Format("start location: the opening flow loops"));
        }
    }
    if cut == 0 {
        return Err(Error::Format("start location: the opening has no step that belongs to Link's house, it was already changed"));
    }
    let run: Vec<usize> = chain(f, f.entries[at].main);
    if run.iter().any(|&i| act(f, &f.events[i]) == Some(SCENE)) {
        return Err(Error::Format("start location: the opening still plays a scene, which only works in Link's house"));
    }
    let saves: usize = run.iter().filter(|&&i| act(f, &f.events[i]) == Some((SYSTEM, SAVE)) && matches!(&f.events[i].kind, Kind::Action { next, .. } if *next == NONE)).count();
    if saves != 1 {
        return Err(Error::Msg(format!("start location: expected the opening to end with one autosave, found {saves}")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bfevfl::flow::Entry;
    use crate::bfevfl::Bf;

    fn actor(n: &str, acts: &[&str]) -> Actor {
        Actor { name: n.to_string(), sub: String::new(), arg: String::new(), actions: acts.iter().map(|s| s.to_string()).collect(), queries: Vec::new(), params: None, ep: 0xFFFF, cut: 1 }
    }

    fn ev(name: &str, next: u16, actor: u16, act: u16) -> Event {
        Event { name: name.to_string(), kind: Kind::Action { next, actor, act, params: None } }
    }

    /// The shape of the game's entry once the wake-up scene is skipped: a fade, the terrain
    /// pin, a camera shot, Navi's spot, a fork with the bed shot, the camera hand-over and the
    /// closing autosave. Another entry holds a camera shot of its own.
    fn sample() -> Flow {
        Flow {
            name: crate::intro_skip::FLOW.to_string(),
            actors: vec![
                actor("UISystemActor", &["EventEventFadeOut", "EventEventFadeIn"]),
                actor("TerrainSystemActor", &["EventTerrainPinResource"]),
                actor("EventCamera", &["EventMoveToTargetPosCamera", "EventTriggerSendKeepStateMessageToPlayerCamera"]),
                actor("Npc_Navi", &["EventWarpToTargetPosAndRot", "EventTriggerSetHaveTalked"]),
                actor(SYSTEM, &[SAVE]),
            ],
            events: vec![
                ev("FadeOut", 1, 0, 0),
                ev("Pin", 2, 1, 0),
                ev("Shot", 3, 2, 0),
                ev("NaviSpot", 4, 3, 0),
                Event { name: "Fork".to_string(), kind: Kind::Fork { join: 7, forks: vec![5, 6] } },
                ev("BedShot", NONE, 2, 0),
                Event { name: "Blur".to_string(), kind: Kind::Sub { next: NONE, params: None, flow: "Common_Camera_Pln".to_string(), entry: "CameraDoF_Default".to_string() } },
                Event { name: "Join".to_string(), kind: Kind::Join { next: 8 } },
                ev("FadeIn", 9, 0, 1),
                ev("Talked", 10, 3, 1),
                ev("HandOver", 11, 2, 1),
                ev("Save", NONE, 4, 0),
                ev("OtherShot", NONE, 2, 0),
            ],
            entries: vec![Entry { name: "Opening_LoadingKokiriForest".to_string(), subs: Vec::new(), vars: Vec::new(), main: 12, pad: 0 }, Entry { name: ENTRY.to_string(), subs: Vec::new(), vars: Vec::new(), main: 0, pad: 0 }],
        }
    }

    #[test]
    fn the_house_steps_leave_the_path_and_everything_else_stays() {
        let mut f: Flow = sample();
        let before: Flow = f.clone();
        patch(&mut f).unwrap();
        assert_eq!(steps(&f).unwrap(), ["UISystemActor.EventEventFadeOut", "UISystemActor.EventEventFadeIn", "Npc_Navi.EventTriggerSetHaveTalked", "GameSystemActor.EventTriggerRequestAutoSave"]);
        // No event is added or dropped, and the other entry still starts at its own shot.
        assert_eq!(f.events.len(), before.events.len());
        assert_eq!(f.entries[0], before.entries[0]);
        assert_eq!(f.events[12], before.events[12]);
        assert!(patch(&mut f).is_err(), "a second run finds nothing to cut");
    }

    #[test]
    fn an_entry_that_starts_on_a_house_step_starts_on_the_next_one() {
        let mut f: Flow = sample();
        f.entries[1].main = 1;
        patch(&mut f).unwrap();
        assert_eq!(f.entries[1].main, 8);
    }

    #[test]
    fn flows_that_cannot_be_cut_cleanly_are_refused() {
        let mut f: Flow = sample();
        f.entries.retain(|e| e.name != ENTRY);
        assert!(patch(&mut f).is_err());
        // A house step that ends the event.
        let mut f: Flow = sample();
        f.events[10].kind = Kind::Action { next: NONE, actor: 2, act: 1, params: None };
        assert!(patch(&mut f).is_err());
        // The wake-up scene is still on the path.
        let mut f: Flow = sample();
        f.actors.push(actor(SCENE.0, &[SCENE.1]));
        f.events[8].kind = Kind::Action { next: 9, actor: 5, act: 0, params: None };
        assert!(patch(&mut f).is_err());
    }

    #[test]
    fn the_game_opening_keeps_its_fades_story_writes_and_autosave() {
        let root: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !root.is_dir() {
            eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", root.display());
            return;
        }
        let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(&root).unwrap();
        let state: crate::start_state::Ops = crate::start_state::first_visit();
        // A rolled start skips the wake-up scene even when the intro skip is off.
        for o in [crate::intro_skip::Opts::FULL, crate::intro_skip::Opts::default()] {
            let (outs, _) = crate::intro_skip::stage_all(&mut rf, o, &state, true).unwrap();
            let b: Bf = Bf::parse(&rf.zs.decompress(&outs[0].z).unwrap()).unwrap();
            let f: &Flow = b.flows.iter().find(|f| f.name == crate::intro_skip::FLOW).unwrap();
            let seen: Vec<String> = steps(f).unwrap();
            for (a, n) in HOUSE {
                assert!(!seen.contains(&format!("{a}.{n}")), "{a}.{n} still runs: {seen:?}");
            }
            assert!(!seen.contains(&format!("{}.{}", SCENE.0, SCENE.1)), "{seen:?}");
            for want in ["Player_Event.EventTriggerParticipateEvent", "EventWorldManagerController.EventTrigger_SetTime", "UISystemActor.EventEventFadeOut", "UISystemActor.EventEventFadeIn", "ChallengeSystemActor.EventExecuteProgressChallengeStep", "SoundSystemActor.EventTriggerStartInGameBgm", "Npc_Navi.EventTriggerSetHaveTalked", "GameSystemActor.EventTriggerRequestAutoSave"] {
                assert!(seen.iter().any(|s| s == want), "{want} is gone: {seen:?}");
            }
            assert!(!seen.iter().any(|s| s.ends_with("EventReserveBancChange")), "no second load: {seen:?}");
            // The path has no branch left: every event on it has one way on, down to the save.
            let e: &Entry = f.entries.iter().find(|e| e.name == ENTRY).unwrap();
            let mut i: u16 = e.main;
            let mut last: Option<(&str, &str)> = None;
            for _ in 0..400 {
                match &f.events[i as usize].kind {
                    Kind::Action { next, .. } => {
                        last = act(f, &f.events[i as usize]);
                        if *next == NONE {
                            break;
                        }
                        i = *next;
                    }
                    Kind::Switch { cases, .. } => {
                        assert!(cases.iter().all(|c| c.ev == cases[0].ev), "a real branch is left at event {i}");
                        i = cases[0].ev;
                    }
                    other => panic!("unexpected event on the path: {other:?}"),
                }
            }
            assert_eq!(last, Some((SYSTEM, SAVE)));
        }
        // Without a rolled start the opening is the one the game ships with the same skips.
        let (plain, _) = crate::intro_skip::stage_all(&mut rf, crate::intro_skip::Opts::FULL, &state, false).unwrap();
        let (old, _) = crate::intro_skip::stage_with(&mut rf, crate::intro_skip::Opts::FULL, &state).unwrap();
        assert_eq!(plain[0].z, old[0].z);
    }
}
