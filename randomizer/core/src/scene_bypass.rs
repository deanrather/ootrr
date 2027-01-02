use std::path::Path as P;

use crate::bfevfl::{idx, Bf, Entry, Flow, Kind, Val};
use crate::error::{Error as E, Res};
use crate::flow_ops::{act, chain, flag, item, next_of, set_bool, set_next, text, NONE};
use crate::romfs::Romfs;
use crate::staging::Out;
use crate::story_skip::{find, find_action, stage_late, transition_to_flag};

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

pub struct Land {
    pub scene: &'static str,
    pub first: &'static str,
    pub links: &'static [(&'static str, &'static str)],
    pub last: &'static str,
    pub writes: &'static [(&'static str, &'static str)],
    pub poses: &'static [(&'static str, &'static str)],
}

pub const WATERFALL: Land = Land {
    scene: "Dm_ZoraRiver_0010",
    first: "Event36",
    links: &[],
    last: "Event36",
    writes: &[("Event36", "Zorariver_TheWaterfallsplits")],
    poses: &[("Event19", "Open"), ("Event12", "Open")],
};
pub const WATER_GATE: Land = Land {
    scene: "Dm_WaterTemple_0000",
    first: "Event37",
    links: &[("Event35", "Event16")],
    last: "Event16",
    writes: &[("Event16", "WaterTemple_EmitGatePillar")],
    poses: &[],
};
pub const SHADOW_GATE: Land = Land {
    scene: "Dm_ShadowTemple_0000",
    first: "Event0",
    links: &[("Event0", "Event25"), ("Event27", "Event1")],
    last: "Event1",
    writes: &[
        ("Event0", "GraveYard_Field_ShadowTemple_ShutterOpen"),
        ("Event26", "ShadowTemple_Gimmick_Open_MainGate_Child"),
        ("Event27", "ShadowTemple_Gimmick_Open_MainGate_Adult"),
        ("Event1", "ShadowTemple_Level_Room_00_WindON"),
    ],
    poses: &[],
};
pub const LANDS: [&Land; 3] = [&WATERFALL, &WATER_GATE, &SHADOW_GATE];

fn wait(f: &mut Flow, frames: i32) -> Res<Kind> {
    act(f, "EventSystemActor", "EventWait", vec![item("IsWaitEnd", flag(true)), item("Frames", Val::Int(frames))])
}

fn pose(f: &Flow, like: &str, name: &str) -> Res<Kind> {
    let mut k: Kind = f.events[find(f, like)?].kind.clone();
    let Kind::Action { params: Some(p), .. } = &mut k else {
        return Err(E::Msg(format!("scene bypass: {like} in {} is not an action, the game files differ", f.name)));
    };
    let (_, v): &mut (String, Val) = p.items.iter_mut().find(|(n, _)| n == "ASName").ok_or_else(|| E::Msg(format!("scene bypass: {like} in {} plays no animation, the game files differ", f.name)))?;
    *v = Val::Str(name.to_string());
    Ok(k)
}

pub fn patch_land(b: &mut Bf, l: &Land) -> Res<()> {
    let f: &mut Flow = b.flows.iter_mut().find(|f| f.name == l.scene).ok_or_else(|| E::Msg(format!("scene bypass: no flow {}", l.scene)))?;
    if bypassed(f) {
        return Err(E::Msg(format!("scene bypass: {} is already bypassed", l.scene)));
    }
    for (event, name) in l.writes {
        let at: usize = find_action(f, (event, WRITE))?;
        if text(&f.events[at], "GameDataName") != Some(name) {
            return Err(E::Msg(format!("scene bypass: {event} in {} does not write {name}, the game files differ", l.scene)));
        }
    }
    for (from, to) in l.links {
        let (from, to): (usize, u16) = (find(f, from)?, idx(find(f, to)?)?);
        set_next(&mut f.events[from].kind, to)?;
    }
    let mut kinds: Vec<Kind> = vec![set_bool(f, &format!("HavePlayedEvent.{}", l.scene), true)?];
    if !l.poses.is_empty() {
        kinds.push(wait(f, 2)?);
        for (like, name) in l.poses {
            kinds.push(pose(f, like, name)?);
        }
        kinds.push(wait(f, 10)?);
    }
    let end: u16 = chain(f, PREFIX, kinds, NONE)?;
    let (first, last): (u16, usize) = (idx(find(f, l.first)?)?, find(f, l.last)?);
    set_next(&mut f.events[last].kind, end)?;
    let e: &mut Entry = f.entries.iter_mut().find(|e| e.name == "EntryPoint0").ok_or_else(|| E::Msg(format!("scene bypass: {} has no start", l.scene)))?;
    e.main = first;
    Ok(())
}

pub fn bypassed(f: &Flow) -> bool {
    f.events.iter().any(|e| e.name.starts_with(PREFIX))
}

const WRITE: &str = "GameDataActor.EventTriggerSetGameDataBool";
pub const KING: Bypass = Bypass { flow: "Get_StoneOfWater", event: "Event66", scene: "Dm_Zora_0010", darken: false };
const KING_STEP: (&str, &str) = ("Event65", "ChallengeSystemActor.EventExecuteProgressChallengeStep");
const KING_CLOTH: &str = "Npc_Zora_KingZora_child_EnableClothCollidable";

pub fn patch_king(b: &mut Bf) -> Res<()> {
    patch(b, &KING)?;
    let f: &mut Flow = b.flows.iter_mut().find(|f| f.name == KING.flow).ok_or(E::Format("scene bypass: King Zora's flow is gone"))?;
    let step: usize = find_action(f, KING_STEP)?;
    if text(&f.events[step], "StepName") != Some("Step07") {
        return Err(E::Format("scene bypass: King Zora no longer asks for Step07, the game files differ"));
    }
    let next: u16 = next_of(&f.events[step].kind).ok_or(E::Format("scene bypass: King Zora's step has no next"))?;
    let aside: Vec<(String, Val)> = vec![
        item("AnchorType", Val::Int(2)),
        item("ArrivalState", Val::Int(1)),
        item("ClothWarpMode", Val::Int(-1)),
        item("ForceGetUpDuringSleep", flag(true)),
        item("InstanceName", Val::Str(String::new())),
        item("IsWaitEnd", flag(true)),
    ];
    let kinds: Vec<Kind> = vec![set_bool(f, KING_CLOTH, true)?, wait(f, 1)?, act(f, "Npc_Zora_KingZora_child", "EventAIScheduleWarpToAnchor", aside)?];
    let to: u16 = chain(f, PREFIX, kinds, next)?;
    set_next(&mut f.events[step].kind, to)
}

pub fn stage(rf: &mut Romfs, late: &mut Vec<Out>, work: &P) -> Res<()> {
    for s in SCENES {
        stage_late(rf, late, work, s.flow, |b| patch(b, s))?;
    }
    stage_late(rf, late, work, KING.flow, patch_king)?;
    for l in LANDS {
        stage_late(rf, late, work, l.scene, |b| patch_land(b, l))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entr::story::{self, Dest};
    use crate::flow_ops::action_of;
    use std::path::PathBuf as PB;

    fn real(flow: &str) -> Option<Bf> {
        let p: PB = ootrr_game::test_romfs::path();
        if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return None;
        }
        let mut rf: Romfs = Romfs::open(&p).unwrap();
        Some(Bf::parse(&rf.read_zs(&format!("Event/EventFlow/{flow}.bfevfl.zs")).unwrap()).unwrap())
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
        let mut b: Bf = real(s.flow)?;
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

    #[test]
    fn feat_king_zora_keeps_his_cloth_flag_and_step_then_moves_aside() {
        let Some(mut b) = real(KING.flow) else { return };
        patch_king(&mut b).unwrap();
        assert!(patch_king(&mut b).is_err(), "a second patch must be refused");
        assert_eq!(Bf::parse(&b.write().unwrap()).unwrap(), b);
        let w: Vec<(String, String)> = after(&b, &KING, "StoneOfWater_ShowLetter");
        let order: [usize; 5] = [
            place(&w, "EventDeleteShowItem", ""),
            place(&w, "EventTriggerRemoveFromSpecificBottle", ""),
            place(&w, "EventExecuteProgressChallengeStep", "Step07"),
            place(&w, "EventTriggerSetGameDataBool", KING_CLOTH),
            place(&w, "Npc_Zora_KingZora_child.EventAIScheduleWarpToAnchor", ""),
        ];
        assert!(order.is_sorted(), "{w:?}");
        let f: &Flow = b.flows.iter().find(|f| f.name == KING.flow).unwrap();
        let warps: Vec<&Val> = f.events.iter().filter(|e| e.name.starts_with(PREFIX)).filter_map(|e| e.kind.params()?.get("AnchorType")).collect();
        assert_eq!(warps, [&Val::Int(2)]);
    }

    fn land(l: &Land) -> Option<Bf> {
        let mut b: Bf = real(l.scene)?;
        patch_land(&mut b, l).unwrap();
        assert!(patch_land(&mut b, l).is_err(), "a second patch must be refused");
        assert_eq!(Bf::parse(&b.write().unwrap()).unwrap(), b);
        Some(b)
    }

    fn runs(b: &Bf, child: bool) -> Vec<(String, String)> {
        let f: &Flow = &b.flows[0];
        let mut at: u16 = f.entries.iter().find(|e| e.name == "EntryPoint0").unwrap().main;
        let mut out: Vec<(String, String)> = Vec::new();
        while let Some(e) = f.events.get(usize::from(at)) {
            at = match &e.kind {
                Kind::Switch { cases, .. } => cases.iter().find(|c| c.val == u32::from(!child)).unwrap().ev,
                k => next_of(k).unwrap(),
            };
            let what: &str = ["GameDataName", "ASName"].into_iter().find_map(|k| text(e, k)).unwrap_or("");
            out.push((action_of(f, &e.kind).unwrap_or_default(), what.to_string()));
        }
        out
    }

    fn flags(w: &[(String, String)]) -> Vec<&str> {
        w.iter().filter(|x| x.0 == WRITE).map(|x| x.1.as_str()).collect()
    }

    #[test]
    fn feat_the_waterfall_is_left_open_with_its_stone() {
        let Some(b) = land(&WATERFALL) else { return };
        let w: Vec<(String, String)> = runs(&b, true);
        let want: [(&str, &str); 6] = [
            (WRITE, "Zorariver_TheWaterfallsplits"),
            (WRITE, "HavePlayedEvent.Dm_ZoraRiver_0010"),
            ("EventSystemActor.EventWait", ""),
            ("Land_ZoraRiver_WaterFall_Big_A_02.EventPlayAS", "Open"),
            ("Obj_ZoraRiver_ProtrudeFloor_A_01.EventPlayAS", "Open"),
            ("EventSystemActor.EventWait", ""),
        ];
        assert_eq!(w.iter().map(|(a, x)| (a.as_str(), x.as_str())).collect::<Vec<(&str, &str)>>(), want);
    }

    #[test]
    fn feat_the_water_temple_gate_keeps_its_signal_and_flag() {
        let Some(b) = land(&WATER_GATE) else { return };
        let w: Vec<(String, String)> = runs(&b, false);
        assert_eq!(w[0].0, "EventRequestActor.EventTriggerSetEventBool");
        assert_eq!(flags(&w), ["WaterTemple_EmitGatePillar", "HavePlayedEvent.Dm_WaterTemple_0000"]);
        assert_eq!(w.len(), 4, "{w:?}");
    }

    #[test]
    fn feat_the_shadow_temple_gate_keeps_its_flags_for_each_age() {
        let Some(b) = land(&SHADOW_GATE) else { return };
        let adult: [&str; 4] = ["GraveYard_Field_ShadowTemple_ShutterOpen", "ShadowTemple_Gimmick_Open_MainGate_Adult", "ShadowTemple_Level_Room_00_WindON", "HavePlayedEvent.Dm_ShadowTemple_0000"];
        assert_eq!(flags(&runs(&b, false)), adult);
        let child: Vec<&str> = [adult[0], "ShadowTemple_Gimmick_Open_MainGate_Child"].into_iter().chain(adult[1..].iter().copied()).collect();
        assert_eq!(flags(&runs(&b, true)), child);
    }

    #[test]
    fn feat_the_bypasses_stage_once_each_and_take_no_skip_or_short_talk() {
        let p: PB = ootrr_game::test_romfs::path();
        if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return;
        }
        let mut rf: Romfs = Romfs::open(&p).unwrap();
        let empty: PB = std::env::temp_dir().join(format!("ootrr_scene_bypass_{}", std::process::id()));
        let mut outs: Vec<Out> = Vec::new();
        stage(&mut rf, &mut outs, &empty).unwrap();
        crate::area_intros::stage_flows(&mut rf, &mut outs, &empty, true).unwrap();
        crate::shorten_dialog::stage(&mut rf, &mut outs, &empty, crate::story_skip::Village::Played).unwrap();
        let held = |outs: &[Out], scene: &str| -> Vec<u8> {
            let path: String = format!("Event/EventFlow/{scene}.bfevfl.zs");
            let hits: Vec<&Out> = outs.iter().filter(|o| o.path == path).collect();
            assert_eq!(hits.len(), 1, "{path}");
            hits[0].z.clone()
        };
        let scenes: Vec<&str> = LANDS.iter().map(|l| l.scene).chain([crate::area_intros::FOREST]).collect();
        let before: Vec<Vec<u8>> = scenes.iter().map(|s| held(&outs, s)).collect();
        crate::cutscene_skips::stage(&mut rf, &mut outs, &empty).unwrap();
        crate::staging::once("late", outs.iter().map(|o| o.path.as_str())).unwrap();
        for (s, was) in scenes.iter().zip(before) {
            let (was, now): (Vec<u8>, Vec<u8>) = (rf.zs.decompress(&was).unwrap(), rf.zs.decompress(&held(&outs, s)).unwrap());
            assert!(was == now, "{s} changed after its bypass");
        }
    }
}
