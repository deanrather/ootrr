use std::path::Path as P;

use crate::bfevfl::{Bf, Flow, Kind, Val};
use crate::error::{Error as E, Res};
use crate::flow_ops::{act, chain, flag, item, next_of};
use crate::romfs::Romfs;
use crate::staging::Out;
use crate::story_skip::{find_action, stage_late, transition_to_flag};

pub const PREFIX: &str = "OOTRRBypass";
const PLAY: &str = "EventSystemActor.EventTransition";

pub struct Bypass {
    pub flow: &'static str,
    pub event: &'static str,
    pub scene: &'static str,
    pub darken: bool,
}

pub const BRIDGE: Bypass = Bypass { flow: "Defeat_Ganon", event: "Event0", scene: "Dm_InsideGanonCastle_0000", darken: true };
pub const TIME_DOOR: Bypass = Bypass { flow: "DoorOfTime", event: "Event17", scene: "Dm_TimeTemple_0010", darken: false };
pub const SWALLOW: Bypass = Bypass { flow: "Get_StoneOfWater", event: "Event0", scene: "Dm_ZoraFountain_0010", darken: false };
pub const SCENES: [&Bypass; 3] = [&BRIDGE, &TIME_DOOR, &SWALLOW];

fn fade_out(f: &mut Flow) -> Res<Kind> {
    act(f, "UISystemActor", "EventEventFadeOut", vec![item("IsWaitEnd", flag(true)), item("IsNoPlayAnime", flag(false)), item("Color", Val::Int(0)), item("Length", Val::Int(1))])
}

pub fn patch(b: &mut Bf, s: &Bypass) -> Res<()> {
    let f: &mut Flow = b.flows.iter_mut().find(|f| f.name == s.flow).ok_or_else(|| E::Msg(format!("scene bypass: no flow {}", s.flow)))?;
    let at: usize = find_action(f, (s.event, PLAY))?;
    let next: u16 = next_of(&f.events[at].kind).ok_or(E::Format("scene bypass: the scene has no next"))?;
    let to: u16 = if s.darken {
        let k: Kind = fade_out(f)?;
        chain(f, PREFIX, vec![k], next)?
    } else {
        next
    };
    transition_to_flag(f, PREFIX, s.event, s.scene, Some(to))?;
    Ok(())
}

pub fn stage(rf: &mut Romfs, late: &mut Vec<Out>, work: &P) -> Res<()> {
    for s in SCENES {
        stage_late(rf, late, work, s.flow, |b| patch(b, s))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entr::story::{self, Dest};
    use crate::flow_ops::{action_of, text};
    use std::path::PathBuf as PB;

    fn real(s: &Bypass) -> Option<Bf> {
        let p: PB = ootrr_game::test_romfs::path();
        if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return None;
        }
        let mut rf: Romfs = Romfs::open(&p).unwrap();
        Some(Bf::parse(&rf.read_zs(&format!("Event/EventFlow/{}.bfevfl.zs", s.flow)).unwrap()).unwrap())
    }

    fn after(b: &Bf, s: &Bypass, entry: &str) -> Vec<(String, String)> {
        let f: &Flow = b.flows.iter().find(|f| f.name == s.flow).unwrap();
        let mut at: u16 = f.events.iter().position(|e| text(e, "GameDataName") == Some(&format!("HavePlayedEvent.{}", s.scene))).unwrap().try_into().unwrap();
        let main: u16 = f.entries.iter().find(|e| e.name == entry).unwrap().main;
        assert!(f.reach([main]).contains(&at), "{entry} no longer reaches {}", s.scene);
        assert!(!f.events.iter().any(|e| text(e, "EventName") == Some(s.scene) && action_of(f, &e.kind).as_deref() == Some(PLAY)));
        let mut out: Vec<(String, String)> = Vec::new();
        while let Some(e) = f.events.get(usize::from(at)) {
            let what: &str = ["GameDataName", "StepName", "NextBanc"].into_iter().find_map(|k| text(e, k)).unwrap_or("");
            out.push((action_of(f, &e.kind).unwrap_or_default(), what.to_string()));
            let Some(n) = next_of(&e.kind) else { break };
            at = n;
        }
        out
    }

    fn done(s: &Bypass) -> Option<Bf> {
        let mut b: Bf = real(s)?;
        patch(&mut b, s).unwrap();
        assert!(patch(&mut b, s).is_err(), "a second patch must be refused");
        assert_eq!(Bf::parse(&b.write().unwrap()).unwrap(), b);
        Some(b)
    }

    fn place(w: &[(String, String)], act: &str, what: &str) -> usize {
        w.iter().position(|x| x.0.ends_with(act) && x.1 == what).unwrap_or_else(|| panic!("{act} {what}: {w:?}"))
    }

    #[test]
    fn feat_the_rainbow_bridge_signal_and_step_follow_a_dark_screen() {
        let Some(b) = done(&BRIDGE) else { return };
        let w: Vec<(String, String)> = after(&b, &BRIDGE, "GanonCastle_Adult_Field_Rainbow");
        let order: [usize; 4] = [place(&w, "EventEventFadeOut", ""), place(&w, "EventTriggerSetEventBoolEX1", ""), place(&w, "EventExecuteProgressChallengeStep", "Step02"), place(&w, "EventPlayerWarpToStarterLinkAnchor", "")];
        assert!(order.is_sorted(), "{w:?}");
    }

    #[test]
    fn feat_the_door_of_time_opens_and_stays_open_without_its_scene() {
        let Some(b) = done(&TIME_DOOR) else { return };
        let w: Vec<(String, String)> = after(&b, &TIME_DOOR, "DoorOfTime_OpenDoor");
        let order: [usize; 4] = [
            place(&w, "EventTriggerSetEventBool", ""),
            place(&w, "EventTriggerSetGameDataBool", "Market_Child_TimeTempleDoor_Opened"),
            place(&w, "EventEventFadeIn", ""),
            place(&w, "EventExecuteProgressChallengeStep", "Step06"),
        ];
        assert!(order.is_sorted(), "{w:?}");
    }

    #[test]
    fn feat_the_swallow_feeds_jabu_then_loads_his_belly_or_the_shuffled_dungeon() {
        let Some(mut b) = done(&SWALLOW) else { return };
        let w: Vec<(String, String)> = after(&b, &SWALLOW, story::EAT);
        assert!(place(&w, "EventTriggerSetGameDataBool", story::FED) < place(&w, "EventReserveBancChange", story::JABU_MAP), "{w:?}");
        let d: Dest = Dest { banc: "DodongoCavern".to_string(), start: "Entrance".to_string(), boot: "Dm_SY_BancChangeArrive".to_string(), first: None };
        story::patch(&mut b, &d).unwrap();
        let w: Vec<(String, String)> = after(&b, &SWALLOW, story::EAT);
        let order: [usize; 3] = [place(&w, "EventTriggerSetGameDataBool", story::FED), place(&w, "EventExecuteProgressChallengeStep", story::ARRIVED), place(&w, "EventReserveBancChange", "DodongoCavern")];
        assert!(order.is_sorted(), "{w:?}");
    }
}
