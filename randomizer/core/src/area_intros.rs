use crate::bfevfl::{Bf, Cont, Entry, Event, Flow, Kind, Val};
use crate::error::{Error, Res};
use crate::flow_ops::{act, action_of, ask, chain, item, next_of, set_bool, set_next, text, NONE};
use crate::start_state::CRATER_FIRST;
use crate::story_skip::find_action;

pub const SETTING: &str = "skip_area_intros";
pub const NUM: u16 = 149;
pub const NOTE: &str = "The short scene that shows off an area the first time you enter it is skipped, for the overworld areas and the dungeon entrances that only show the place. Scenes that start or advance a quest keep playing, except the Market, Zora's Domain, Lon Lon Ranch, Death Mountain Trail, Goron City, Deku Tree, Jabu-Jabu's Belly, Forest Temple and Desert Colossus intros: on the first visit those write the scene's played flag and go straight to the quest step or flags the visit writes.";

pub const PLAYED: &str = "HavePlayedEvent.";
pub const VISIT: &str = "IsVisitLocation.";

pub const INTROS: [(&str, Option<&str>); 22] = [
    ("Dm_DeathMtCrater_0000", Some("DeathMountainCrater")),
    ("Dm_DeathMtCrater_0000_FromTop", None),
    ("Dm_DodongoCave_0000", Some("DodongoCavern")),
    ("Dm_FireTemple_0000", None),
    ("Dm_GanonCastle_0000", Some("GanonCastle")),
    ("Dm_GerudoValley_0000", Some("GerudoValley")),
    ("Dm_Gerudo_0000", Some("GerudoFortress")),
    ("Dm_Graveyard_0000", Some("Graveyard")),
    ("Dm_HrlCastle_0000", Some("HyruleCastle")),
    ("Dm_Kakariko_0000", Some("KakarikoVillage")),
    ("Dm_LakeHrl_0000", Some("LakeHylia")),
    ("Dm_SacredForest_0000", None),
    ("Dm_ZoraFountain_0000", Some("ZoraFountain")),
    ("Goto_FireTemple", Some("FireTemple")),
    ("Goto_GerudoTrainingGround", Some("GerudoTrainingGround")),
    ("Goto_IceCave", Some("IceCavern")),
    ("Goto_KakarikoWells", Some("BottomOfTheWell")),
    ("Goto_SacredForest", Some("SacredForestMeadow")),
    ("Goto_ShadowTemple", Some("ShadowTemple")),
    ("Goto_SpritTemple", Some("SpiritTemple")),
    ("Goto_WaterTemple", Some("WaterTemple")),
    ("Goto_ZoraRiver", Some("ZoraRiver")),
];

pub struct Cut {
    pub flow: &'static str,
    /// The entry whose start becomes the new chain, or None to replace the scene in place.
    pub entry: Option<&'static str>,
    pub scene: &'static str,
    pub location: &'static str,
    /// The flags the scene itself writes.
    pub writes: &'static [&'static str],
    pub arrive: Arrive,
}

pub enum Arrive {
    Fade,
    /// The field event goes on where it stands: no loading, no arrival.
    None,
    /// A copy of the sub call that starts this entry of the same flow (the later visit's event).
    CopyOf(&'static str),
    /// A call to this entry of the same flow.
    Call(&'static str),
}

pub const PREFIX: &str = "OOTRRIntro";
const TRANSITION: &str = "EventSystemActor.EventTransition";
const BANNER: (&str, &str) = ("UISystemActor", "EventTriggerOpenLocationUI");

pub const OPENING: [&str; 2] = ["Dm_DeathMtTrail_0000", "Dm_Goron_0000"];

pub const CUTS: [Cut; 8] = [
    Cut {
        flow: ARRIVE_FLOW,
        entry: None,
        scene: "Dm_Deku_0000",
        location: "InsideTheDekuTree",
        writes: &[],
        arrive: Arrive::Call("Dm_SY_BancChangeArrive_InsideTheDekuTree_01"),
    },
    Cut {
        flow: ARRIVE_FLOW,
        entry: Some("FromWasteland_ArriveColossus"),
        scene: "Dm_DesertColossus_0000",
        location: "DesertColossus",
        writes: &[],
        arrive: Arrive::Call("Dm_SY_BancChangeArrive_DesertColossus_01"),
    },
    Cut { flow: JABU_FLOW, entry: None, scene: "Dm_InsideJabu_Jabu_0000", location: "InsideJabuJabuBelly", writes: &[], arrive: Arrive::Fade },
    // The Market entrance: InitEventFlag HavePlayedEvent.Dm_HrlCastle_0005, later visits run
    // Dm_SY_BancChangeArrive_Market_02 (a camera set-up call).
    Cut { flow: "Dm_SY_BancChangeArrive", entry: Some("Dm_SY_BancChangeArrive_Market"), scene: "Dm_HrlCastle_0005", location: "Market", writes: &[], arrive: Arrive::CopyOf("Dm_SY_BancChangeArrive_Market_02") },
    // The Zora's River door: InitEventFlag HavePlayedEvent.Dm_Zora_0000, later visits run the
    // flow's EntryPoint0 (row Dm_SY_BancChangeArrive names no entry).
    Cut { flow: "Dm_SY_BancChangeArrive", entry: Some("Goto_ZoraDomain"), scene: "Dm_Zora_0000", location: "ZoraDomain", writes: &[], arrive: Arrive::Call("EntryPoint0") },
    // The ranch gate in Hyrule Field: requested by HyruleField_Common_5e73 while
    // Dm_LonLon_0010 has not played, which also keeps four air walls around the gate.
    Cut { flow: "Entry_LonLonRanch", entry: None, scene: "Dm_LonLon_0010", location: "LonLonRanch", writes: &["LonLonRanch_IsVisited_Child"], arrive: Arrive::None },
    Cut {
        flow: "Dm_SY_BancChangeArrive",
        entry: Some("DeathMountainTrail_Arrive"),
        scene: OPENING[0],
        location: "DeathMountainTrail",
        writes: &[],
        arrive: Arrive::Call("Dm_SY_BancChangeArrive_DeathMountainTrail_01"),
    },
    Cut {
        flow: "Dm_SY_BancChangeArrive",
        entry: Some("GoronCity_InitDemo_Arrive"),
        scene: OPENING[1],
        location: "GoronCity",
        writes: &[],
        arrive: Arrive::Call("Dm_SY_BancChangeArrive_GoronCity_01"),
    },
];

fn location_file(l: &str) -> String {
    format!("Work/Location/{l}.game__location__Location.gyml")
}

fn idx(n: usize) -> Res<u16> {
    u16::try_from(n).ok().filter(|v| *v != NONE).ok_or(Error::Format("area intros: too many events in the flow"))
}

fn scene_of(k: &Kind) -> Option<&str> {
    match k.params()?.get("EventName")? {
        Val::Str(s) => Some(s.as_str()),
        _ => None,
    }
}

/// Cuts one intro out of its flow (see `Cut`). Returns the index of the first new event.
pub fn patch(b: &mut Bf, c: &Cut) -> Res<u16> {
    let f: &mut Flow = b.flows.iter_mut().find(|f| f.name == c.flow).ok_or_else(|| Error::Msg(format!("area intros: no flow {}", c.flow)))?;
    let tag: String = format!("{PREFIX}{}", c.scene);
    if f.events.iter().any(|e| e.name.starts_with(&tag)) {
        return Err(Error::Msg(format!("area intros: {} already skips {}", c.flow, c.scene)));
    }
    let hits: Vec<usize> = (0..f.events.len()).filter(|&i| action_of(f, &f.events[i].kind).as_deref() == Some(TRANSITION) && scene_of(&f.events[i].kind) == Some(c.scene)).collect();
    let [at] = hits.as_slice() else {
        return Err(Error::Msg(format!("area intros: {} plays {} {} times, expected once, the game files differ", c.flow, c.scene, hits.len())));
    };
    let at: usize = *at;
    let Kind::Action { next: then, .. } = f.events[at].kind else {
        return Err(Error::Format("area intros: the scene transition is not an action"));
    };
    let mut kinds: Vec<Kind> = vec![set_bool(f, &format!("{PLAYED}{}", c.scene), true)?];
    for w in c.writes {
        kinds.push(set_bool(f, w, true)?);
    }
    kinds.push(set_bool(f, &format!("{VISIT}{}", c.location), true)?);
    let call: Option<Kind> = match c.arrive {
        Arrive::None => None,
        Arrive::Fade => {
            kinds.push(crate::story_skip::loading_wait(f)?);
            kinds.push(crate::story_skip::fade_in(f)?);
            None
        }
        Arrive::Call(entry) => {
            if !f.entries.iter().any(|e| e.name == entry) {
                return Err(Error::Msg(format!("area intros: {} has no {entry} entry, the game files differ", c.flow)));
            }
            Some(Kind::Sub { next: NONE, params: None, flow: String::new(), entry: entry.to_string() })
        }
        Arrive::CopyOf(entry) => {
            let e = f.entries.iter().find(|e| e.name == entry).ok_or_else(|| Error::Msg(format!("area intros: {} has no {entry} entry, the game files differ", c.flow)))?;
            let k: Kind = f.events[e.main as usize].kind.clone();
            if !matches!(&k, Kind::Sub { flow, .. } if flow.is_empty()) {
                return Err(Error::Msg(format!("area intros: {entry} of {} does not start with a call in its own flow, the game files differ", c.flow)));
            }
            Some(k)
        }
    };
    let call_at: Option<usize> = call.as_ref().map(|_| f.events.len() + kinds.len());
    kinds.extend(call);
    let (a, x) = crate::start_state::slot(f, BANNER.0, BANNER.1)?;
    kinds.push(Kind::Action { next: NONE, actor: a, act: x, params: Some(Cont { items: vec![("LocationName".to_string(), Val::Str(location_file(c.location)))] }) });
    let base: usize = f.events.len();
    idx(base + kinds.len())?;
    let n: usize = kinds.len();
    for (i, mut k) in kinds.into_iter().enumerate() {
        set_next(&mut k, if i + 1 < n { idx(base + i + 1)? } else { then })?;
        f.events.push(Event { name: format!("{tag}_{i}"), kind: k });
    }
    let start: u16 = idx(base)?;
    match c.entry {
        Some(name) => {
            let e = f.entries.iter_mut().find(|e| e.name == name).ok_or_else(|| Error::Msg(format!("area intros: {} has no {name} entry, the game files differ", c.flow)))?;
            e.main = start;
            if let Some(s) = call_at {
                e.subs.push(idx(s)?);
            }
        }
        None => {
            // The scene event itself becomes a jump into the chain: the participation, the wait
            // and the walk-in start before it stay as they are.
            let first: Kind = f.events[base].kind.clone();
            f.events[at].kind = first;
            set_next(&mut f.events[at].kind, if n > 1 { idx(base + 1)? } else { then })?;
            f.events[at].name = format!("{tag}_at");
            if let Some(s) = call_at {
                let (from, sub): (u16, u16) = (idx(at)?, idx(s)?);
                let starts: Vec<usize> = (0..f.entries.len()).filter(|&i| f.reach([f.entries[i].main]).contains(&from)).collect();
                for i in starts {
                    f.entries[i].subs.push(sub);
                }
            }
        }
    }
    Ok(start)
}

const ARRIVE_FLOW: &str = "Dm_SY_BancChangeArrive";
const JABU_FLOW: &str = "Get_StoneOfWater";
pub const FOREST: &str = "Dm_ForestTemple_0000";
pub const FLOWS: [&str; 4] = [ARRIVE_FLOW, "Entry_LonLonRanch", JABU_FLOW, FOREST];
const TRAINING: &str = "Goto_GerudoTrainingGround";
const ICE_PREFIX: &str = "OOTRRIntroIceArrow";
const ICE_ASKED: &str = "SubEvent_GetIceArrow_IsAfter_Step00_Exp";

fn patch_training(b: &mut Bf) -> Res<()> {
    let f: &mut Flow = b.flows.iter_mut().find(|f| f.name == ARRIVE_FLOW).ok_or(Error::Format("area intros: the arrival flow is gone"))?;
    if f.events.iter().any(|e| e.name.starts_with(ICE_PREFIX)) {
        return Err(Error::Format("area intros: the Training Ground arrival is already patched"));
    }
    let asks: Vec<(u16, u16)> = f
        .events
        .iter()
        .filter(|e| scene_of(&e.kind) == Some(TRAINING))
        .filter_map(|e| match &e.kind {
            Kind::Switch { cases, .. } => cases.iter().find(|c| c.val == 0).zip(cases.iter().find(|c| c.val == 1)).map(|(a, b)| (a.ev, b.ev)),
            _ => None,
        })
        .collect();
    let [(later, first)] = asks[..] else {
        return Err(Error::Msg(format!("area intros: {ARRIVE_FLOW} asks {} times whether {TRAINING} has played, expected once", asks.len())));
    };
    let after = |i: u16| f.events.get(usize::from(i)).and_then(|e| next_of(&e.kind)).filter(|n| *n != NONE);
    let (Some(step), Some(end)) = (after(first), after(later)) else {
        return Err(Error::Format("area intros: the Training Ground arrival ends early, the game files differ"));
    };
    let asked: bool = f.events.get(usize::from(step)).is_some_and(|e| text(e, "ChallengeName") == Some("SubEvent_GetIceArrow") && text(e, "StepName") == Some("Step01"));
    if !asked || after(step) != Some(end) {
        return Err(Error::Format("area intros: the Training Ground arrival no longer asks for the Ice Arrow step, the game files differ"));
    }
    let guard: u16 = ask(f, ICE_PREFIX, ICE_ASKED, end, step)?;
    set_next(&mut f.events[usize::from(later)].kind, guard)
}

pub fn patch_forest(b: &mut Bf) -> Res<()> {
    let f: &mut Flow = b.flows.iter_mut().find(|f| f.name == FOREST).ok_or(Error::Format("area intros: the Forest Temple arrival is gone"))?;
    if crate::scene_bypass::bypassed(f) {
        return Err(Error::Format("area intros: the Forest Temple arrival is already patched"));
    }
    let step: usize = find_action(f, ("Event10", "ChallengeSystemActor.EventExecuteProgressChallengeStep"))?;
    if text(&f.events[step], "ChallengeName") != Some("SageOfForest") || text(&f.events[step], "StepName") != Some("Step05") {
        return Err(Error::Format("area intros: the Forest Temple arrival no longer asks for its step, the game files differ"));
    }
    let navi: usize = find_action(f, ("Event8", "Npc_Navi.EventNaviRequestBallonMessage"))?;
    if next_of(&f.events[step].kind) != Some(idx(navi)?) {
        return Err(Error::Format("area intros: Navi no longer speaks after the Forest Temple step, the game files differ"));
    }
    set_next(&mut f.events[navi].kind, NONE)?;
    let kinds: Vec<Kind> = vec![
        set_bool(f, &format!("{PLAYED}{FOREST}"), true)?,
        set_bool(f, &format!("{VISIT}ForestTemple"), true)?,
        Kind::Sub { next: NONE, params: None, flow: ARRIVE_FLOW.to_string(), entry: "EntryPoint0".to_string() },
        act(f, BANNER.0, BANNER.1, vec![item("LocationName", Val::Str(location_file("ForestTemple")))])?,
    ];
    let start: u16 = chain(f, crate::scene_bypass::PREFIX, kinds, idx(step)?)?;
    let e: &mut Entry = f.entries.iter_mut().find(|e| e.name == "EntryPoint0").ok_or(Error::Format("area intros: the Forest Temple arrival has no start"))?;
    e.main = start;
    Ok(())
}

pub fn patch_flow(b: &mut Bf, flow: &str, every: bool) -> Res<()> {
    if every && flow == FOREST {
        return patch_forest(b);
    }
    for c in CUTS.iter().filter(|c| c.flow == flow && (every || OPENING.contains(&c.scene))) {
        patch(b, c)?;
    }
    if every && flow == ARRIVE_FLOW {
        patch_training(b)?;
    }
    Ok(())
}

pub fn stage_flows(rf: &mut crate::romfs::Romfs, late: &mut Vec<crate::staging::Out>, work: &std::path::Path, every: bool) -> Res<()> {
    let flows: &[&str] = if every { &FLOWS } else { &[ARRIVE_FLOW] };
    for flow in flows {
        crate::story_skip::stage_late(rf, late, work, flow, |b| patch_flow(b, flow, every))?;
    }
    Ok(())
}

pub fn start_flags() -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    for (scene, area) in INTROS {
        out.push((format!("{PLAYED}{scene}"), true));
        if let Some(a) = area {
            let n: String = format!("{VISIT}{a}");
            if !out.iter().any(|(f, _)| *f == n) {
                out.push((n, true));
            }
        }
    }
    out.push((CRATER_FIRST.0.to_string(), CRATER_FIRST.1));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows() -> String {
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/flags.json")).unwrap()
    }

    #[test]
    fn the_flag_list_is_every_intro_and_each_area_once() {
        let f: Vec<(String, bool)> = start_flags();
        let cleared: Vec<&str> = f.iter().filter(|(_, v)| !*v).map(|(n, _)| n.as_str()).collect();
        assert_eq!(cleared, ["DeathMtCrater_IsFirstEntry"]);
        let played: usize = f.iter().filter(|(n, _)| n.starts_with(PLAYED)).count();
        let seen: usize = f.iter().filter(|(n, _)| n.starts_with(VISIT)).count();
        assert_eq!(played, INTROS.len());
        assert_eq!(seen, 19);
        assert_eq!(f.len(), 42);
        let mut names: Vec<&String> = f.iter().map(|(n, _)| n).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), f.len());
        assert!(f.contains(&("HavePlayedEvent.Dm_Kakariko_0000".to_string(), true)));
        assert!(f.contains(&("IsVisitLocation.IceCavern".to_string(), true)));
        assert!(f.contains(&("HavePlayedEvent.Goto_SpritTemple".to_string(), true)));
    }

    #[test]
    fn every_flag_is_a_game_save_bool() {
        let r: String = rows();
        for (n, _) in start_flags() {
            let row: &str = r.split('\n').find(|l| l.contains(&format!("\"name\":\"{n}\""))).unwrap_or_else(|| panic!("{n} is not a game flag"));
            assert!(row.contains("\"type\":\"Bool\"") && row.contains("\"save\":0"), "{n}: {row}");
        }
    }

    #[test]
    fn no_flag_is_one_the_story_skip_sets_or_clears() {
        let mut theirs: Vec<String> = Vec::new();
        theirs.extend(crate::story_skip::DEKU_FLAGS.iter().map(|n| n.to_string()));
        theirs.extend(crate::story_skip::TEMPLE_FLAGS.iter().map(|n| n.to_string()));
        theirs.extend(crate::story_skip::OWL_FLAGS.iter().map(|n| n.to_string()));
        theirs.extend(crate::start_state::KAKARIKO_FLAGS.iter().map(|(n, _)| n.to_string()));
        for (n, _) in start_flags() {
            assert!(!theirs.contains(&n), "{n}");
        }
        for keep in ["Dm_TimeTemple_0000", "Dm_ZoraRiver_0000", "Dm_HrlField_0000", "Dm_Kokiri_0045", "Dm_Deku_0000", "Dm_Zora_0000", "Dm_DesertColossus_0000", "Dm_ForestTemple_0000", "Dm_LonLon_0010", "Dm_WaterTemple_0000"] {
            assert!(!INTROS.iter().any(|(s, _)| *s == keep), "{keep}");
        }
        for c in &CUTS {
            let marked: bool = INTROS.iter().any(|(s, _)| *s == c.scene) || crate::start_state::FIRST_VISIT.contains(&c.scene);
            assert!(!marked, "{} is cut, so a new game must not mark it as played", c.scene);
        }
    }

    #[test]
    fn every_scene_the_intro_skip_marks_is_here_unless_the_story_skip_owns_it() {
        for n in crate::start_state::FIRST_VISIT {
            let theirs: bool = crate::story_skip::TEMPLE_FLAGS.contains(&format!("{PLAYED}{n}").as_str());
            assert!(theirs || INTROS.iter().any(|(s, _)| *s == n), "{n}");
        }
    }

    #[test]
    fn every_dungeon_entrance_intro_is_a_real_event_flow() {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.is_dir() {
            eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", p.display());
            return;
        }
        let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(&p).unwrap();
        for (scene, _) in INTROS {
            if scene.starts_with("Goto_") {
                let flow: &str = if scene == "Goto_SpritTemple" { "Goto_SpiritTemple" } else { scene };
                rf.read_zs(&format!("Event/EventFlow/{flow}.bfevfl.zs")).unwrap_or_else(|e| panic!("{flow}: {e}"));
            }
        }
    }

    /// Every event a walk from `start` reaches, following nexts, cases, forks and joins (sub calls
    /// are not entered).
    fn reach(f: &Flow, start: u16) -> Vec<usize> {
        let mut seen: Vec<usize> = Vec::new();
        let mut todo: Vec<u16> = vec![start];
        while let Some(i) = todo.pop() {
            if i == NONE || seen.contains(&(i as usize)) {
                continue;
            }
            seen.push(i as usize);
            match &f.events[i as usize].kind {
                Kind::Action { next, .. } | Kind::Sub { next, .. } | Kind::Join { next } => todo.push(*next),
                Kind::Switch { cases, .. } | Kind::SubSwitch { cases, .. } => todo.extend(cases.iter().map(|c| c.ev)),
                Kind::Fork { join, forks } => {
                    todo.push(*join);
                    todo.extend(forks.iter().copied());
                }
                Kind::Label { .. } => {}
            }
        }
        seen
    }

    fn param(k: &Kind, key: &str) -> Option<String> {
        match k.params()?.get(key)? {
            Val::Str(s) => Some(s.clone()),
            _ => None,
        }
    }

    fn walk(b: &Bf, flow: &str, entry: &str) -> (Vec<String>, Vec<String>, Vec<String>, Vec<String>) {
        let f: &Flow = b.flows.iter().find(|f| f.name == flow).unwrap();
        let e = f.entries.iter().find(|e| e.name == entry).unwrap();
        let (mut flags, mut steps, mut calls, mut scenes) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for i in reach(f, e.main) {
            let k: &Kind = &f.events[i].kind;
            match action_of(f, k).as_deref() {
                Some("GameDataActor.EventTriggerSetGameDataBool") => flags.push(param(k, "GameDataName").unwrap()),
                Some("ChallengeSystemActor.EventExecuteProgressChallengeStep") => steps.push(format!("{}:{}", param(k, "ChallengeName").unwrap(), param(k, "StepName").unwrap())),
                Some(TRANSITION) => scenes.push(param(k, "EventName").unwrap()),
                _ => {}
            }
            if let Kind::Sub { flow, entry, .. } = k {
                calls.push(format!("{flow}:{entry}"));
                if flow.is_empty() {
                    assert!(e.subs.contains(&(i as u16)), "{entry}: call {i} is not in the entry's sub list");
                }
            }
        }
        (flags, steps, calls, scenes)
    }

    #[test]
    fn the_cut_first_visits_skip_their_scene_and_keep_their_writes() {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return;
        }
        let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(&p).unwrap();
        let mut arrive: Bf = Bf::parse(&rf.read_zs("Event/EventFlow/Dm_SY_BancChangeArrive.bfevfl.zs").unwrap()).unwrap();
        let mut ranch: Bf = Bf::parse(&rf.read_zs("Event/EventFlow/Entry_LonLonRanch.bfevfl.zs").unwrap()).unwrap();
        let before = walk(&ranch, "Entry_LonLonRanch", "EntryPoint0");
        let mut jabu: Bf = Bf::parse(&rf.read_zs("Event/EventFlow/Get_StoneOfWater.bfevfl.zs").unwrap()).unwrap();
        for c in &CUTS {
            let b: &mut Bf = match c.flow {
                ARRIVE_FLOW => &mut arrive,
                JABU_FLOW => &mut jabu,
                _ => &mut ranch,
            };
            patch(b, c).unwrap();
            assert!(patch(b, c).is_err(), "{}: a second patch must be refused", c.scene);
        }
        for b in [&arrive, &ranch, &jabu] {
            assert_eq!(Bf::parse(&b.write().unwrap()).unwrap(), *b);
        }

        for (b, flow, entry, scene, area, step, want) in [
            (&arrive, ARRIVE_FLOW, "InsideTheDekuTree_Arrive", "Dm_Deku_0000", "InsideTheDekuTree", "Get_StoneOfForest:MeetBoss", &[":Dm_SY_BancChangeArrive_InsideTheDekuTree_01", "NaviHint:Hint_Dungeon_Tutorial_Event"] as &[&str]),
            (&arrive, ARRIVE_FLOW, "FromWasteland_ArriveColossus", "Dm_DesertColossus_0000", "DesertColossus", "SageOfSpirit:Step04", &[":Dm_SY_BancChangeArrive_DesertColossus_01"]),
            (&jabu, JABU_FLOW, "StoneOfWater_ArriveJabuJabuBelly", "Dm_InsideJabu_Jabu_0000", "InsideJabuJabuBelly", "Get_StoneOfWater:Step09", &[]),
        ] {
            let (flags, steps, calls, scenes): (Vec<String>, Vec<String>, Vec<String>, Vec<String>) = walk(b, flow, entry);
            assert!(scenes.is_empty(), "{entry}: {scenes:?}");
            assert!([format!("{PLAYED}{scene}"), format!("{VISIT}{area}")].iter().all(|n| flags.contains(n)), "{entry}: {flags:?}");
            assert_eq!(steps, [step], "{entry}");
            assert_eq!(calls, want, "{entry}");
            let f: &Flow = b.flows.iter().find(|f| f.name == flow).unwrap();
            let main: u16 = f.entries.iter().find(|e| e.name == entry).unwrap().main;
            let banner: String = location_file(area);
            assert!(reach(f, main).into_iter().any(|i| text(&f.events[i], "LocationName") == Some(&banner)), "{entry} shows no area name");
        }

        let (flags, steps, calls, scenes) = walk(&arrive, "Dm_SY_BancChangeArrive", "Dm_SY_BancChangeArrive_Market");
        assert!(scenes.is_empty(), "{scenes:?}");
        assert_eq!(flags, ["HavePlayedEvent.Dm_HrlCastle_0005", "IsVisitLocation.Market"]);
        assert!(steps.is_empty());
        assert!(calls.contains(&":SubFlow_CustomMoveCamera".to_string()) && calls.contains(&"Goto_HyruleCastle:Goto_HyruleCastle_EntryMarket".to_string()), "{calls:?}");

        let (flags, mut steps, calls, scenes) = walk(&arrive, "Dm_SY_BancChangeArrive", "Goto_ZoraDomain");
        assert!(scenes.is_empty(), "{scenes:?}");
        assert_eq!(flags, ["HavePlayedEvent.Dm_Zora_0000", "IsVisitLocation.ZoraDomain"]);
        steps.sort();
        assert_eq!(steps, ["Get_StoneOfWater:Step03", "Get_StoneOfWater:Step03_Impa"]);
        assert_eq!(calls, [":EntryPoint0"]);

        for (entry, scene, area, next, step) in [
            ("DeathMountainTrail_Arrive", OPENING[0], "DeathMountainTrail", "Dm_SY_BancChangeArrive_DeathMountainTrail_01", "Get_StoneOfFire:Get_StoneOfFire_DeathMtTrailIn"),
            ("GoronCity_InitDemo_Arrive", OPENING[1], "GoronCity", "Dm_SY_BancChangeArrive_GoronCity_01", "Get_StoneOfFire:Get_StoneOfFire_ArriveCity"),
        ] {
            let (flags, steps, calls, scenes) = walk(&arrive, "Dm_SY_BancChangeArrive", entry);
            assert!(scenes.is_empty() && steps.is_empty(), "{entry}: {scenes:?} {steps:?}");
            assert_eq!(flags, [format!("{PLAYED}{scene}"), format!("{VISIT}{area}")]);
            assert_eq!(calls, [format!(":{next}"), step.to_string()]);
        }

        let (mut flags, steps, calls, scenes) = walk(&ranch, "Entry_LonLonRanch", "EntryPoint0");
        assert!(scenes.is_empty(), "{scenes:?}");
        assert!(steps.is_empty());
        assert_eq!(calls, before.2);
        for w in ["HavePlayedEvent.Dm_LonLon_0010", "LonLonRanch_IsVisited_Child", "IsVisitLocation.LonLonRanch"] {
            assert!(flags.contains(&w.to_string()), "{w}: {flags:?}");
        }
        // Malon's flags the event writes after the scene are all still reached.
        flags.retain(|n| !n.starts_with(PLAYED) && !n.starts_with(VISIT) && n != "LonLonRanch_IsVisited_Child");
        let mut was: Vec<String> = before.0.clone();
        flags.sort();
        was.sort();
        assert_eq!(flags, was);
        assert_eq!(before.3, ["Dm_LonLon_0010"]);
    }

    #[test]
    fn fix_a_skipped_training_ground_intro_asks_for_the_ice_arrow_step_once() {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return;
        }
        let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(&p).unwrap();
        let mut b: Bf = Bf::parse(&rf.read_zs("Event/EventFlow/Dm_SY_BancChangeArrive.bfevfl.zs").unwrap()).unwrap();
        patch_training(&mut b).unwrap();
        assert!(patch_training(&mut b).is_err(), "a second patch must be refused");
        let f: &Flow = b.flows.iter().find(|f| f.name == ARRIVE_FLOW).unwrap();
        let guards: Vec<&Event> = f.events.iter().filter(|e| e.name.starts_with(ICE_PREFIX)).collect();
        assert_eq!(guards.len(), 1);
        assert_eq!(text(guards[0], "GameDataName"), Some("SubEvent_GetIceArrow_IsAfter_Step00_Exp"));
        let Kind::Switch { cases, .. } = &guards[0].kind else { panic!("the guard is no switch") };
        let to = |v: u32| cases.iter().find(|c| c.val == v).unwrap().ev;
        let has = |start: u16| reach(f, start).into_iter().any(|i| text(&f.events[i], "StepName").is_some());
        assert!(!has(to(0)), "a quest at Step01 or later keeps its step");
        assert!(has(to(1)));
        assert!(reach(f, to(1)).contains(&usize::from(to(0))));
        assert_eq!(Bf::parse(&b.write().unwrap()).unwrap(), b);
    }

    #[test]
    fn feat_the_forest_temple_arrives_like_a_later_visit_and_keeps_its_step() {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return;
        }
        let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(&p).unwrap();
        let scan: crate::entrances::Scan = crate::entrances::scan(&mut rf).unwrap();
        let nexts: Vec<&str> = scan.ents.iter().filter(|e| e.init_ev == FOREST).map(|e| e.next.as_str()).collect();
        assert!(!nexts.is_empty() && nexts.iter().all(|n| *n == ARRIVE_FLOW), "{nexts:?}");
        let mut b: Bf = Bf::parse(&rf.read_zs(&format!("Event/EventFlow/{FOREST}.bfevfl.zs")).unwrap()).unwrap();
        patch_flow(&mut b, FOREST, true).unwrap();
        assert!(patch_forest(&mut b).is_err(), "a second patch must be refused");
        assert_eq!(Bf::parse(&b.write().unwrap()).unwrap(), b);
        let (flags, steps, calls, scenes): (Vec<String>, Vec<String>, Vec<String>, Vec<String>) = walk(&b, FOREST, "EntryPoint0");
        assert_eq!(flags, ["HavePlayedEvent.Dm_ForestTemple_0000", "IsVisitLocation.ForestTemple"]);
        assert_eq!(steps, ["SageOfForest:Step05"]);
        assert_eq!(calls, ["Dm_SY_BancChangeArrive:EntryPoint0"]);
        assert!(scenes.is_empty(), "{scenes:?}");
        let f: &Flow = &b.flows[0];
        let all: Vec<usize> = reach(f, f.entries.iter().find(|e| e.name == "EntryPoint0").unwrap().main);
        assert_eq!(all.len(), 6);
        assert!(all.iter().any(|i| text(&f.events[*i], "LocationName") == Some(&location_file("ForestTemple"))));
    }

    #[test]
    fn a_build_with_either_setting_stages_the_cuts() {
        let src: &str = include_str!("slice/edit.rs");
        let at: usize = src.find("crate::area_intros::stage_flows(").expect("edit.rs no longer stages the area intro cuts");
        assert!(src[..at].rfind("if p.area_intros || p.intro {").is_some_and(|i| at - i < 200));
    }

    #[test]
    fn fix_the_opening_skip_alone_cuts_only_the_trail_and_goron_city() {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return;
        }
        let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(&p).unwrap();
        let mut b: Bf = Bf::parse(&rf.read_zs("Event/EventFlow/Dm_SY_BancChangeArrive.bfevfl.zs").unwrap()).unwrap();
        patch_flow(&mut b, ARRIVE_FLOW, false).unwrap();
        for (entry, want) in [
            ("DeathMountainTrail_Arrive", None),
            ("GoronCity_InitDemo_Arrive", None),
            ("Goto_ZoraDomain", Some("Dm_Zora_0000")),
            ("Dm_SY_BancChangeArrive_Market", Some("Dm_HrlCastle_0005")),
        ] {
            let scenes: Vec<String> = walk(&b, ARRIVE_FLOW, entry).3;
            assert_eq!(scenes.first().map(String::as_str), want, "{entry}");
        }
        assert!(!b.flows[0].events.iter().any(|e| e.name.starts_with(ICE_PREFIX)));
    }

    #[test]
    fn fix_each_entrance_cut_runs_the_arrival_its_entrances_use_later() {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return;
        }
        let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(&p).unwrap();
        let scan: crate::entrances::Scan = crate::entrances::scan(&mut rf).unwrap();
        for c in CUTS.iter().filter(|c| OPENING.contains(&c.scene) || c.scene == "Dm_DesertColossus_0000") {
            let Arrive::Call(call) = c.arrive else { panic!("{} calls no arrival", c.scene) };
            let nexts: Vec<&str> = scan.ents.iter().filter(|e| Some(e.init_ev.as_str()) == c.entry).map(|e| e.next.as_str()).collect();
            assert!(!nexts.is_empty() && nexts.iter().all(|n| *n == call), "{}: {nexts:?}", c.scene);
        }
    }
}
