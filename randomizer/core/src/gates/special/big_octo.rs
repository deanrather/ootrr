use std::path::Path as P;

use crate::ainb::Ainb;
use crate::bfevfl::flow::NONE;
use crate::bfevfl::{idx, Bf};
use crate::cutscene_montage::{Fade, Link, MontageSpec as Ms, Replay, Set, Tweak};
use crate::error::{Error as E, Res};
use crate::flow_extra::{edit_bytes, How, Op};
use crate::gates::special::{Provenance, Rule};
use crate::open_world::{WATER_FILE, WATER_FLOW};
use crate::romfs::Romfs as Rf;
use crate::staging::Out as Ot;

pub const NAME: &str = "big_octo";

const OCTO_LOGIC: &str = "Logic/Enemy_MiddleBoss_BigOcto_Prefab_076e.logic.module.ainb";
const OCTO_NODE: &str = "ActorLogicEnemyMiddleBossBigOcto";
const OCTO_CUTS: [(&str, &str, &str); 3] = [("Event395", "Event93", "Event388"), ("Event398", "Event79", "Event390"), ("Event390", "Event70", "Event391")];
const ENTER_CUTS: [(&str, &str, Option<&str>); 3] = [("Event47", "Event131", Some("Event446")), ("Event77", "Event58", Some("Event131")), ("Event131", "Event41", None)];

pub const SCENE: &str = "Dm_InsideJabu_Jabu_0030";
pub const LIFT_FRAMES: i32 = 350;
pub const LAND_FRAMES: i32 = 440;

const DOOR: &str = "InsideJabuJabuBelly_gimic_midboss_doorlock";
const GONE_ACTORS: &[&str] = &["Enemy_MiddleBoss_BigOcto"];
const GONE_ACTIONS: &[(&str, &str)] = &[("SoundSystemActor", "EventTriggerSoundStartBossBgm")];
const BEATS: &[&str] = &["Ready", "C01", "C10", "C14"];
const FLASH: Fade = Fade { out: 1, into: 1, color: 0 };
const EMPTY_REPLAYS: &[Replay] = &[Replay { before: "C10", bools: &[], events: &["Event214"] }, Replay { before: "C14", bools: &[(DOOR, true)], events: &["Event100", "Event98", "Event55"] }];
const OCTO_REPLAYS: &[Replay] = &[Replay { before: "C10", bools: &[], events: &["Event214"] }, Replay { before: "C14", bools: &[(DOOR, true)], events: &["Event100", "Event98", "Event55", "Event236"] }];
const EMPTY_TWEAKS: &[Tweak] = &[Tweak { event: "Event256", param: "Frames", old: Set::Int(500), new: Set::Int(LIFT_FRAMES) }, Tweak { event: "Event240", param: "IsWaitEnd", old: Set::Bool(true), new: Set::Bool(false) }];
const OCTO_TWEAKS: &[Tweak] = &[
    Tweak { event: "Event256", param: "Frames", old: Set::Int(500), new: Set::Int(LAND_FRAMES) },
    Tweak { event: "Event240", param: "IsWaitEnd", old: Set::Bool(true), new: Set::Bool(false) },
    Tweak { event: "Event242", param: "IsWaitEnd", old: Set::Bool(true), new: Set::Bool(false) },
];
const EMPTY_LINKS: &[Link] = &[
    Link { event: "Event240", old: "Event231", new: None },
    Link { event: "Event178", old: "Event179", new: Some("Event207") },
    Link { event: "Event48", old: "Event65", new: None },
    Link { event: "Event34", old: "Event43", new: None },
];
const OCTO_LINKS: &[Link] = &[Link { event: "Event240", old: "Event231", new: None }, Link { event: "Event178", old: "Event179", new: Some("Event207") }, Link { event: "Event242", old: "Event87", new: None }];

pub const RULE: Rule = Rule {
    ainb: OCTO_LOGIC,
    node: OCTO_NODE,
    orig: "Enemy_MiddleBoss_BigOcto",
    hashes: &[0xe86c_b93b_c02d_b550],
    ports: &[(2, 0)],
    cut: &[5, 6],
};

pub const PROVENANCE: Provenance = Provenance {
    fails: "With another enemy in Big Octo's place, Jabu-Jabu room 6 logic still reads Big Octo's IsDeathEventPlay and Rotate ports and the clear scene looks for Big Octo, so the clear scene soft-locks or glitches.",
    seen: "Inside Jabu-Jabu's Belly room 6 (InsideJabuJabuBelly_Level_Room_06_Prefab_336b), placement e86cb93bc02db550.",
    confirmed: "Step 2 T08 playtest, 18 Dec 2026.",
};

fn skip_octo(raw: &[u8]) -> Res<Vec<u8>> {
    let b: Bf = Bf::parse(raw)?;
    let at = |n: &str| -> Res<u16> {
        let i: Option<usize> = b.flows.first().and_then(|f| f.events.iter().position(|e| e.name == n));
        idx(i.ok_or_else(|| E::Msg(format!("gates special big_octo: {WATER_FLOW} has no event {n}")))?)
    };
    let mut ops: Vec<Op> = Vec::new();
    for (e, old, new) in OCTO_CUTS {
        ops.push(Op { file: WATER_FLOW.to_string(), index: at(e)?.into(), event: e.to_string(), how: How::Next { old: at(old)?, new: at(new)? } });
    }
    for (e, old, new) in ENTER_CUTS {
        let to: u16 = match new {
            Some(n) => at(n)?,
            None => NONE,
        };
        ops.push(Op { file: WATER_FLOW.to_string(), index: at(e)?.into(), event: e.to_string(), how: How::Next { old: at(old)?, new: to } });
    }
    edit_bytes(raw, &[], &ops)
}

fn swapped(late: &[Ot]) -> Res<bool> {
    let Some(o) = late.iter().find(|o| o.path == OCTO_LOGIC) else {
        return Ok(false);
    };
    Ok(Ainb::parse(&o.z)?.find_els(OCTO_NODE).is_empty())
}

pub fn scene_spec(swap: bool, cuts: bool) -> Option<Ms<'static>> {
    let strip: Ms = Ms { strip_actors: if swap { GONE_ACTORS } else { &[] }, strip_actions: if swap { GONE_ACTIONS } else { &[] }, ..Ms::default() };
    match (swap, cuts) {
        (false, false) => None,
        (true, false) => Some(strip),
        (true, true) => Some(Ms { keep_cuts: BEATS, fade_between: Some(FLASH), replays: EMPTY_REPLAYS, tweaks: EMPTY_TWEAKS, links: EMPTY_LINKS, ..strip }),
        (false, true) => Some(Ms { keep_cuts: BEATS, fade_between: Some(FLASH), replays: OCTO_REPLAYS, tweaks: OCTO_TWEAKS, links: OCTO_LINKS, ..strip }),
    }
}

pub(crate) fn stage_flow(rf: &mut Rf, late: &mut Vec<Ot>, work: &P, cuts: bool) -> Res<()> {
    let swap: bool = swapped(late)?;
    if swap {
        crate::story_skip::stage_late_file(rf, late, work, WATER_FILE, skip_octo)?;
    }
    match scene_spec(swap, cuts) {
        Some(s) => crate::cutscene_montage::stage(rf, late, work, SCENE, &s),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap as HM;
    use std::path::PathBuf as PB;

    use super::*;
    use crate::bfevfl::{Flow, Kind, Val};
    use crate::cutscene_montage::{cut_events, paths, ROOT};
    use crate::enemy_rando::data as ed;
    use crate::enemy_rando::plan::Pick as Pk;
    use crate::flow_extra::sim::{broken, run, sim, Scene};
    use crate::flow_sim::run::{Fin, Sim};
    use crate::gates::special::fix;
    use crate::gates::special::tests::{romfs, rule_rewrites_and_passes_audit};
    use crate::romfs::Romfs;

    const NAVI_ENTRY: &str = "StoneOfWater_ElevatedFloor_NaviTalk";
    const RUTO_ENTRY: &str = "StoneOfWater_RutoGetStone";

    fn octo_pick(to: &str) -> Pk {
        let p: &ed::Placement = ed::data().unwrap().placement("e86cb93bc02db550").unwrap();
        Pk { id: p.id.clone(), map: p.map.clone(), hash: p.hash.unwrap(), from: p.kind.clone(), to: to.to_string() }
    }

    fn flow_of(rf: &mut Romfs, late: &[Ot]) -> Flow {
        let o: &Ot = late.iter().find(|o| o.path == WATER_FILE).unwrap();
        Bf::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap().flows.remove(0)
    }

    fn names_octo(f: &Flow, e: &Kind) -> bool {
        let who: bool = matches!(e, Kind::Action { actor, .. } | Kind::Switch { actor, .. } if f.actors[usize::from(*actor)].name.contains("BigOcto"));
        who || e.params().is_some_and(|c| c.items.iter().any(|(_, v)| matches!(v, Val::Str(s) if s.contains("BigOcto"))))
    }

    #[test]
    fn big_octos_room_logic_rewrites_to_a_simple_actor_and_passes_audit() {
        let Some(rf) = romfs() else {
            return;
        };
        rule_rewrites_and_passes_audit(&rf, &RULE);
    }

    #[test]
    fn bug_the_clear_scene_after_big_octos_stand_in_dies_looks_for_big_octo() {
        let root: PB = ootrr_game::test_romfs::path();
        let Ok(mut rf) = Romfs::open(&root) else {
            return;
        };
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let work: PB = PB::from("no-such-folder");
        let mut late: Vec<Ot> = Vec::new();
        crate::story_skip::stage_late(&mut rf, &mut late, &work, WATER_FLOW, crate::story_skip::patch_river_owl).unwrap();
        let before: Flow = flow_of(&mut rf, &late);
        let same: Vec<Ot> = fix(&mut rf, &none, &[octo_pick("Enemy_MiddleBoss_BigOcto")]).unwrap();
        late.extend(same);
        stage_flow(&mut rf, &mut late, &work, false).unwrap();
        assert!(flow_of(&mut rf, &late) == before, "Big Octo in his own place keeps his scene");
        let raw: Vec<u8> = rf.read(OCTO_LOGIC).unwrap();
        late.push(Ot { path: OCTO_LOGIC.to_string(), old: raw.len(), new: raw.len(), z: raw });
        stage_flow(&mut rf, &mut late, &work, false).unwrap();
        assert!(flow_of(&mut rf, &late) == before, "his logic node still stands, so he does too");
        late.pop();
        assert_eq!(late.len(), 1, "with Big Octo in place and the scenes unskipped no other file is staged");

        late.extend(fix(&mut rf, &none, &[octo_pick("Enemy_Wolfos")]).unwrap());
        stage_flow(&mut rf, &mut late, &work, false).unwrap();
        let f: Flow = flow_of(&mut rf, &late);
        let main: u16 = f.entries.iter().find(|e| e.name == NAVI_ENTRY).unwrap().main;
        let seen: Vec<&str> = f.reach([main]).into_iter().map(|i| f.events[usize::from(i)].name.as_str()).collect();
        let octo: Vec<&str> = f.events.iter().filter(|e| seen.contains(&e.name.as_str()) && names_octo(&f, &e.kind)).map(|e| e.name.as_str()).collect();
        assert!(octo.is_empty(), "the scene still uses Big Octo in {octo:?}");
        for n in ["Event139", "Event392", "Event396", "Event389"] {
            assert!(seen.contains(&n), "{n} is cut");
        }
        let moved: Vec<&str> = before.events.iter().zip(&f.events).filter(|(a, b)| a != b).map(|(a, _)| a.name.as_str()).collect();
        let mut want: Vec<&str> = OCTO_CUTS.iter().map(|c| c.0).chain(ENTER_CUTS.iter().map(|c| c.0)).collect();
        want.sort_by_key(|n| f.events.iter().position(|e| e.name == *n));
        assert_eq!(moved, want);
        let mut back: Flow = f.clone();
        back.events = before.events.clone();
        assert!(back == before, "only events change");
        assert!(stage_flow(&mut rf, &mut late, &work, false).is_err(), "a second patch is refused");

        let mut s: Sim = sim(&root, [(WATER_FLOW.to_string(), f)].into()).unwrap();
        let fins: Vec<Fin> = run(&mut s, &Scene { flow: WATER_FLOW.to_string(), entry: NAVI_ENTRY.to_string(), ..Scene::default() }).unwrap();
        assert!(!fins.is_empty() && broken(&fins) == 0);
        let req: Vec<String> = crate::required::list(&crate::slice::data::Data::load().unwrap());
        assert!(req.iter().any(|x| x == WATER_FILE), "missing {WATER_FILE}");
    }

    fn built(rf: &mut Romfs, to: Option<&str>, cuts: bool) -> Vec<Ot> {
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let work: PB = PB::from("no-such-folder");
        let mut late: Vec<Ot> = Vec::new();
        if let Some(k) = to {
            late.extend(fix(rf, &none, &[octo_pick(k)]).unwrap());
        }
        stage_flow(rf, &mut late, &work, cuts).unwrap();
        if !late.is_empty() {
            assert!(stage_flow(rf, &mut late.clone(), &work, cuts).is_err(), "a second patch is refused");
        }
        late
    }

    fn staged(rf: &mut Romfs, late: &[Ot], path: &str) -> Flow {
        let o: &Ot = late.iter().find(|o| o.path == path).unwrap_or_else(|| panic!("{path} is not staged"));
        Bf::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap().flows.remove(0)
    }

    fn says(f: &Flow, i: u16) -> String {
        match &f.events[usize::from(i)].kind {
            Kind::Action { actor, act, .. } => {
                let a: &crate::bfevfl::Actor = &f.actors[usize::from(*actor)];
                format!("{}.{}", a.name, a.actions[usize::from(*act)])
            }
            Kind::Sub { flow, entry, .. } => format!("sub {flow}:{entry}"),
            _ => "other".to_string(),
        }
    }

    fn line(f: &Flow, entry: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut i: u16 = f.entries.iter().find(|e| e.name == entry).unwrap().main;
        while i != NONE {
            out.push(says(f, i));
            i = f.events[usize::from(i)].kind.nexts().first().copied().unwrap_or(NONE);
        }
        out
    }

    fn frames(f: &Flow, i: u16) -> i64 {
        if i == NONE {
            return 0;
        }
        match &f.events[usize::from(i)].kind {
            Kind::Action { next, params, .. } => {
                let own: i64 = match params.as_ref().and_then(|c| c.get("Frames")) {
                    Some(Val::Int(n)) if says(f, i).ends_with(".EventWait") => i64::from(*n),
                    _ => 0,
                };
                own + frames(f, *next)
            }
            Kind::Fork { join, forks } => forks.iter().map(|x| frames(f, *x)).max().unwrap_or(0) + frames(f, *join),
            Kind::Join { next } | Kind::Sub { next, .. } => frames(f, *next),
            _ => 0,
        }
    }

    fn cut_frames(f: &Flow, cut: &str) -> i64 {
        frames(f, f.entries.iter().find(|e| e.name == cut).unwrap().main)
    }

    const GONE: [&str; 9] = ["Event235", "Event243", "Event236", "Event242", "Event87", "Event217", "Event74", "Event63", "Event29"];
    const BGM: &str = "SoundSystemActor.EventTriggerSoundStartBossBgm";
    const OCTO: &str = "Enemy_MiddleBoss_BigOcto";

    fn scene_holds(root: &PB, rf: &mut Romfs, late: &[Ot], swap: bool, cuts: bool) {
        let [base, newer]: [String; 2] = paths(SCENE);
        let vanilla: Flow = Bf::parse(&rf.read_zs(&base).unwrap()).unwrap().flows.remove(0);
        let f: Flow = staged(rf, late, &base);
        assert!(f == staged(rf, late, &newer), "both versions of the scene get the same edit");
        let all: Vec<u16> = (0..f.events.len()).map(|i| i as u16).collect();
        let lost: Vec<&str> = vanilla.events.iter().map(|e| e.name.as_str()).filter(|n| f.events.iter().all(|e| e.name != *n)).collect();
        if swap {
            assert!(f.actors.iter().all(|a| a.name != OCTO), "Big Octo keeps his row");
            assert_eq!(f.actors.len(), vanilla.actors.len() - 1);
            let octo: Vec<&str> = f.events.iter().filter(|e| names_octo(&f, &e.kind)).map(|e| e.name.as_str()).collect();
            assert!(octo.is_empty(), "the scene still uses Big Octo in {octo:?}");
            assert!(all.iter().all(|i| says(&f, *i) != BGM), "the boss music still starts");
            let mut want: Vec<&str> = GONE.to_vec();
            want.sort_by_key(|n| vanilla.events.iter().position(|e| e.name == *n));
            assert_eq!(lost, want);
        } else {
            assert!(lost.is_empty(), "{lost:?}");
            assert_eq!(f.actors.len(), vanilla.actors.len());
            assert!(all.iter().any(|i| says(&f, *i) == BGM));
        }
        for e in &f.events {
            let Some(old) = vanilla.events.iter().find(|x| x.name == e.name) else {
                continue;
            };
            if let (Kind::Action { actor, act, .. }, Kind::Action { actor: a0, act: x0, .. }) = (&e.kind, &old.kind) {
                assert_eq!(f.actors[usize::from(*actor)].name, vanilla.actors[usize::from(*a0)].name, "{}", e.name);
                assert_eq!(f.actors[usize::from(*actor)].sub, vanilla.actors[usize::from(*a0)].sub, "{}", e.name);
                assert_eq!(act, x0, "{}", e.name);
            }
        }
        let seen: Vec<u16> = cut_events(&f, ROOT).into_iter().collect();
        let acts: Vec<String> = seen.iter().map(|i| says(&f, *i)).collect();
        let count = |n: &str| -> usize { acts.iter().filter(|a| a.as_str() == n).count() };
        let mut flags: Vec<String> = seen.iter().filter(|i| says(&f, **i) == "GameDataActor.EventTriggerSetGameDataBool").map(|i| f.events[usize::from(*i)].kind.params().unwrap()).filter(|c| matches!(c.get("Value"), Some(Val::Bool(v)) if *v != 0)).filter_map(|c| c.get("GameDataName").and_then(|v| v.strings().first().map(|s| s.to_string()))).collect();
        flags.sort();
        assert_eq!(flags, ["InsideJabuJabuBelly_gimic_midboss_doorlock", "Insidejaubjabu_Room06_OffRigLight"]);
        for held in ["Obj_InsideJabu_Jabu_ElevatorLift_A_01", "Obj_InsideJabu_Jabu_Stone_Water_A_01"] {
            assert_eq!(count(&format!("{held}.EventTriggerModelBind")), 1, "{held}");
            assert_eq!(count(&format!("{held}.EventTriggerModelUnbind")), 1, "{held}");
        }
        let c14: &crate::bfevfl::Entry = f.entries.iter().find(|e| e.name == "C14").unwrap();
        let Kind::Action { next: open, .. } = &f.events[usize::from(c14.main)].kind else { panic!("C14 opens with its label") };
        let Kind::Fork { join, .. } = &f.events[usize::from(*open)].kind else { panic!("C14 is a fork") };
        let tail: Vec<String> = f.reach([*join]).into_iter().map(|i| says(&f, i)).filter(|s| s.ends_with("Unbind")).collect();
        assert_eq!(tail.len(), 2, "the lift and the stone are let go after every track of C14 has ended");
        let chain: Vec<String> = line(&f, ROOT);
        if cuts {
            let mut want: Vec<&str> = vec![
                "sub :Ready",
                "sub :C01",
                "UISystemActor.EventEventFadeOut",
                "EventWorldManagerController.EventTriggerResetDemoPaletteForFlowchart",
                "sub :C10",
                "UISystemActor.EventEventFadeOut",
                "GameDataActor.EventTriggerSetGameDataBool",
                "Obj_InsideJabu_Jabu_Stone_Water_A_01.EventTriggerXLinkFadeByKey",
                "Obj_InsideJabu_Jabu_Stone_Water_A_01.EventGoOffstageForUser",
                "Npc_Zora_Ruto_Child_001.EventGoOffstageForUser",
            ];
            if !swap {
                want.push("Enemy_MiddleBoss_BigOcto.EventWarpToTargetPosAndRot");
            }
            want.extend(["sub :C14", "EventCamera.EventTriggerSendReserveCameraResetMessageToPlayerCamera"]);
            assert_eq!(chain, want);
            assert_eq!(count("UISystemActor.EventEventFadeIn"), 3);
            assert!(acts.iter().all(|a| !a.ends_with(".EventTalk") && !a.starts_with("sub GetPouchContent")), "the montage opens a text box");
            assert_eq!(cut_frames(&f, "C14"), i64::from(if swap { LIFT_FRAMES } else { LAND_FRAMES }));
        } else {
            assert_eq!(chain, line(&vanilla, ROOT));
            assert_eq!(count("UISystemActor.EventEventFadeOut"), 0);
            assert_eq!(cut_frames(&f, "C14"), 500);
        }
        assert_eq!([cut_frames(&f, "Ready"), cut_frames(&f, "C01"), cut_frames(&f, "C10")], [0, 205, 115]);
        println!("scene swap={swap} cuts={cuts}: waits Ready {} C01 {} C10 {} C14 {}, chain {chain:?}", cut_frames(&f, "Ready"), cut_frames(&f, "C01"), cut_frames(&f, "C10"), cut_frames(&f, "C14"));
        let mut s: Sim = sim(root, [(SCENE.to_string(), f)].into()).unwrap();
        let fins: Vec<Fin> = run(&mut s, &Scene { flow: SCENE.to_string(), entry: ROOT.to_string(), ..Scene::default() }).unwrap();
        assert!(!fins.is_empty() && broken(&fins) == 0);
    }

    #[test]
    fn default_off_big_octo_in_place_and_scenes_unskipped_stage_nothing() {
        let root: PB = ootrr_game::test_romfs::path();
        let Ok(mut rf) = Romfs::open(&root) else {
            return;
        };
        assert!(scene_spec(false, false).is_none());
        assert!(built(&mut rf, None, false).is_empty());
        let same: Vec<Ot> = built(&mut rf, Some(OCTO), false);
        let touched: Vec<&str> = same.iter().map(|o| o.path.as_str()).filter(|p| *p == WATER_FILE || paths(SCENE).iter().any(|x| x == p)).collect();
        assert!(touched.is_empty(), "{touched:?}");
        let vanilla: Vec<u8> = rf.read_zs(&paths(SCENE)[0]).unwrap();
        assert_eq!(vanilla, rf.read_zs(&paths(SCENE)[1]).unwrap(), "the two versions of the scene differ in the game");
        assert_eq!(Bf::parse(&vanilla).unwrap().write().unwrap(), vanilla, "the scene does not rewrite byte for byte");
    }

    #[test]
    fn bug_a_stand_in_for_big_octo_shares_the_entrance_scene_with_a_scene_only_big_octo() {
        let root: PB = ootrr_game::test_romfs::path();
        let Ok(mut rf) = Romfs::open(&root) else {
            return;
        };
        let vanilla: Flow = Bf::parse(&rf.read_zs(WATER_FILE).unwrap()).unwrap().flows.remove(0);
        let was: Vec<String> = line(&vanilla, RUTO_ENTRY);
        let appear = |l: &[String], f: &Flow| -> (usize, usize) {
            let mut i: u16 = f.entries.iter().find(|e| e.name == RUTO_ENTRY).unwrap().main;
            let mut at: usize = 0;
            let mut hit: usize = usize::MAX;
            while i != NONE {
                if f.events[usize::from(i)].name == "Event131" {
                    hit = at;
                }
                at += 1;
                i = f.events[usize::from(i)].kind.nexts().first().copied().unwrap_or(NONE);
            }
            (hit, l.iter().position(|s| s == "EventSystemActor.EventTransition").unwrap())
        };
        let (set, scene): (usize, usize) = appear(&was, &vanilla);
        assert!(set < scene, "the game sets the flag before the scene");
        assert_eq!(was.iter().filter(|s| s.starts_with(OCTO)).count(), 3);
        let late: Vec<Ot> = built(&mut rf, Some("Enemy_Stalfos"), false);
        let f: Flow = staged(&mut rf, &late, WATER_FILE);
        let now: Vec<String> = line(&f, RUTO_ENTRY);
        let (set, scene): (usize, usize) = appear(&now, &f);
        assert_eq!(set, now.len() - 1, "the stand-in appears as the last step");
        assert_eq!(now[set - 1], "ChallengeSystemActor.EventExecuteProgressChallengeStep");
        assert_eq!(scene, set - 2);
        assert!(now.iter().all(|s| !s.starts_with(OCTO) && !s.ends_with(".EventWait")), "{now:?}");
        assert_eq!(now.len(), was.len() - 4);
        scene_holds(&root, &mut rf, &late, true, false);
        let both: HM<String, Flow> = [(WATER_FLOW.to_string(), f), (SCENE.to_string(), staged(&mut rf, &late, &paths(SCENE)[0]))].into();
        let mut s: Sim = sim(&root, both).unwrap();
        let fins: Vec<Fin> = run(&mut s, &Scene { flow: WATER_FLOW.to_string(), entry: RUTO_ENTRY.to_string(), ..Scene::default() }).unwrap();
        assert!(!fins.is_empty() && broken(&fins) == 0);
    }

    #[test]
    fn skipped_scenes_turn_big_octos_entrance_into_three_beats() {
        let root: PB = ootrr_game::test_romfs::path();
        let Ok(mut rf) = Romfs::open(&root) else {
            return;
        };
        let late: Vec<Ot> = built(&mut rf, None, true);
        assert_eq!(late.iter().map(|o| o.path.clone()).collect::<Vec<String>>(), paths(SCENE).to_vec(), "only the scene is staged");
        scene_holds(&root, &mut rf, &late, false, true);
    }

    #[test]
    fn skipped_scenes_and_a_stand_in_compose_in_one_pass() {
        let root: PB = ootrr_game::test_romfs::path();
        let Ok(mut rf) = Romfs::open(&root) else {
            return;
        };
        let late: Vec<Ot> = built(&mut rf, Some("Enemy_Stalfos"), true);
        scene_holds(&root, &mut rf, &late, true, true);
        let plain: Vec<Ot> = built(&mut rf, Some("Enemy_Stalfos"), false);
        assert!(staged(&mut rf, &late, WATER_FILE) == staged(&mut rf, &plain, WATER_FILE), "the caller flow does not depend on the skip");
    }

    #[test]
    fn the_entrance_scene_is_in_the_list_of_files_a_build_reads() {
        let req: Vec<String> = crate::required::list(&crate::slice::data::Data::load().unwrap());
        for p in paths(SCENE) {
            assert!(req.iter().any(|x| *x == p), "missing {p}");
        }
        assert!(req.windows(2).all(|w| w[0] < w[1]));
    }
}
