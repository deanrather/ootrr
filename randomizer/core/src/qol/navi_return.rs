//! Navi offers a trip back when called with the D-pad, an itemless stand-in for the N64
//! rule that a saved game restarts at the dungeon entrance, in Kokiri Forest or in the
//! Temple of Time. Navi's actor names `NaviHint:NaviHint_Field` as its common field hint
//! event, which the game ships as a single do-nothing event. This fills that entry with a
//! check of `Sequence_CurrentBanc`, a yes or no question and a map change. The global hint
//! sequence only listens for the D-pad while an area hint is registered, so it is rerouted
//! to listen always.

use crate::bfevfl::idx;
use crate::ainb::Ainb;
use crate::bfevfl::{Actor, Bf, Case, Cont, Event, Flow, Kind, Val};
use crate::bfevfl::flow::NONE;
use crate::byml::{Byml as By, Node as Nd};
use crate::cow_clone::rows::{chart, FLOWCHART as CHART};
use crate::difficulty::flows::TRUE;
use crate::door_fix::retarget;
use crate::error::{Error, Res};
use crate::flow_extra::analyzed::KIDS;
use crate::flow_locations::path_of;
use crate::key_log::BOOT_FLOW;
use crate::msbt::{self, Msbt};
use crate::progressive::{add_children, add_rows, ANALYZED_TABLE as ANALYZED, SETTING_TABLE as SETTINGS};
use crate::qol::{edit_plain, edit_zs, Have};
use crate::romfs::Romfs;
use crate::sarc;
use crate::staging::Out;

pub const FILE: &str = "Event/EventFlow/NaviHint.bfevfl.zs";
pub const FLOW: &str = "NaviHint";
pub const ENTRY: &str = "NaviHint_Field";
pub const MSG: &str = "EventFlowMsg/NaviHint.msbt";
pub const MSG_ID: &str = "EventFlowMsg/NaviHint";
pub const CHOICES_FROM: &str = "EventFlowMsg/Get_StoneOfForest.msbt";
pub const YES: &str = "9998";
pub const NO: &str = "9999";
pub const CURRENT: &str = "Sequence_CurrentBanc";
pub const PREFIX: &str = "OOTRRNavi";

pub const ASK_DUNGEON: &str = "OOTRR_Return_Dungeon";
pub const ASK_CHILD: &str = "OOTRR_Return_Child";
pub const ASK_ADULT: &str = "OOTRR_Return_Adult";

const VOICE: &str = "{3.0:0f0100}{4.0:0800526573706f6e736500}";

pub const NOTE_DUNGEONS: &str = "Calling Navi with the D-pad inside a dungeon offers a trip back to the dungeon entrance. Boss and miniboss rooms never offer it, nor does a running minigame timer such as the one in Dampe's race. Room tutorial hints from Navi are replaced by the question; enemy hints while targeting stay. Experimental and untested in the game.";
pub const NOTE_EVERYWHERE: &str = "Calling Navi with the D-pad offers a trip back: to the entrance inside a dungeon, otherwise to Kokiri Forest as a child or the Temple of Time as an adult. Boss and miniboss rooms never offer it, nor does a running minigame timer such as the one in Dampe's race. Room tutorial hints from Navi are replaced by the question, enemy hints while targeting stay, and the question is in English in every language. Experimental and untested in the game.";

/// Where Navi can send you from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Off,
    Dungeons,
    Everywhere,
}

/// Dungeon maps, with the dungeon map and start position of the entrance.
pub const DUNGEONS: [(&str, &str, &str); 12] = [
    ("InsideTheDekuTree", "InsideTheDekuTree", "Entrance"),
    ("DodongoCavern", "DodongoCavern", "DodongoCavern_MountainTrailSide"),
    ("InsideJabuJabuBelly", "InsideJabuJabuBelly", "InsideJabuJabuBelly_FromZoraFountain"),
    ("ForestTemple", "ForestTemple", "ForestTemple"),
    ("FireTemple", "FireTemple", "FireTemple"),
    ("WaterTemple", "WaterTemple", "WaterTemple_FromLakeHylia"),
    ("ShadowTemple", "ShadowTemple", "Entrance"),
    ("SpiritTemple", "SpiritTemple", "SpiritTemple_Entrance"),
    ("BottomOfTheWell", "BottomOfTheWell", "Well_KakarikoSide"),
    ("IceCavern", "IceCavern", "IceCavern_FromZoraFountain"),
    ("GerudoTrainingGround", "GerudoTrainingGround", "GerudoTrainingGround_FromGerudoFortress"),
    ("InsideGanonCastle", "InsideGanonCastle", "Entrance"),
];

/// Maps where Navi never offers a trip: the boss rooms, the final battle, the boss rush, the
/// Chamber of Sages, demo maps and the miniboss arenas. Leaving a boss or miniboss fight with a
/// map change kept the game in its fight state: the save button stayed disabled and the room
/// could stay locked. Every trip now also leaves the game's safety section and stops and hides
/// the minigame timer before the map change, the calls the game's own exits make.
pub const STAY: [&str; 30] = [
    "GohmaStage",
    "DodongoStage",
    "BarinadeStage",
    "PhantomGanonStage",
    "VolvagiaStage",
    "MorphaStage",
    "BongoBongoStage",
    "TwinrovaStage",
    "GanondorfStage",
    "GanonStage",
    "CrumblingGanonCastle",
    "FinalBattleField",
    "BossRushIntervalRoom",
    "EnemyMuseum",
    "SageRoom",
    "Demo_ShootingLocation_Tapestry_ED",
    "BigOctoStage",
    "DarkLinkStage",
    "DeadHandStage",
    "DinolfosStage",
    "FlareDancerStage",
    "GerudoThiefStage",
    "IronKnuckleBlackStage",
    "IronKnuckleWhiteStage",
    "LizalfosStage",
    "MegStage",
    "NaboruStage",
    "StalfosStage",
    "StalfosWeakStage",
    "WolfosStage",
];

pub const HOME_CHILD: (&str, &str) = ("KokiriForest_Child", "EntrancePos");
pub const HOME_ADULT: (&str, &str) = ("Market_Adult", "LightPrelude");

/// Where the trip home leads for each age, as map and start point. The places are named in
/// Navi's question when the trip does not lead to the usual forest or temple
/// (crate::spawn rolls them).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Homes {
    pub child: (&'static str, &'static str),
    pub adult: (&'static str, &'static str),
    pub child_place: Option<&'static str>,
    pub adult_place: Option<&'static str>,
}

impl Default for Homes {
    fn default() -> Homes {
        Homes { child: HOME_CHILD, adult: HOME_ADULT, child_place: None, adult_place: None }
    }
}

pub const TIMER_ACTOR: &str = "ChallengeSystemActor";
pub const TIMER: &str = "EventQueryMiniGameTimerIsCounting";
const SYSTEM: &str = "GameSystemActor";
const EVENTS: &str = "EventSystemActor";

pub(crate) const DEPART: &str = "OOTRR_NaviWarp";
pub(crate) const ARRIVE: &str = "OOTRR_NaviWarpArrive";
const LAND: &str = "OOTRR_NaviWarpArrive_Ed";
const DEPART_FROM: &str = "Dm_SY_Ocarina_move";
const LAND_FROM: &str = "Dm_SY_Ocarina_move_Ed";
const ARRIVE_FROM: &str = "OcarinaWarp_Arrive";
const BOOT_FROM: &str = "ShieldHylianNaviHintBootEvent";
const ROWS: [(&str, &str); 3] = [(DEPART_FROM, DEPART), (LAND_FROM, LAND), (ARRIVE_FROM, ARRIVE)];
const EFFECTS: &str = "Effect/EffectFileInfo.Product.110.Nin_Ounce_NVN2.byml.zs";
const MELODY: &str = "EventQueryMelodyTypeForNormal";
const SERENADE: u32 = 8;
const MELODY_HANDLE: &str = "EventTriggerWarpInFadeOcarinaMelodyHandle";
const EPONA: &str = "CareEponaBranch";
const SARIA: &str = "Npc_Kokiri_Saria_Child_SacredForestMeadow";
const SCENE_WAIT: (i32, i32) = (120, 1);
const VANISH_WAIT: (i32, i32) = (135, 16);

pub(crate) fn system_actor(f: &mut Flow, name: &str) -> Res<()> {
    if f.actors.iter().any(|a| a.name == name && a.sub.is_empty()) {
        return Ok(());
    }
    let base: Actor = f.actors.iter().find(|a| a.name == SYSTEM && a.sub.is_empty()).cloned().ok_or(Error::Format("navi return: the flow has no GameSystemActor"))?;
    f.actors.push(Actor { name: name.to_string(), sub: String::new(), arg: String::new(), actions: Vec::new(), queries: Vec::new(), params: base.params, ep: base.ep, cut: base.cut });
    Ok(())
}

/// The actor and action or query indexes for `name` on `actor`, adding either when the flow
/// lacks it. A new actor copies the member settings of the flow's first actor.
fn member(f: &mut Flow, actor: &str, name: &str, query: bool) -> Res<(u16, u16)> {
    if let Some(i) = f.actors.iter().position(|a| a.name == actor && a.sub.is_empty()) {
        let a: &mut Actor = &mut f.actors[i];
        let l: &mut Vec<String> = if query { &mut a.queries } else { &mut a.actions };
        let j: usize = match l.iter().position(|s| s == name) {
            Some(j) => j,
            None => {
                l.push(name.to_string());
                l.len() - 1
            }
        };
        return Ok((idx(i)?, idx(j)?));
    }
    let base: Actor = f.actors.first().cloned().ok_or(Error::Format("navi return: the flow has no actors"))?;
    let one: Vec<String> = vec![name.to_string()];
    f.actors.push(Actor {
        name: actor.to_string(),
        sub: String::new(),
        arg: String::new(),
        actions: if query { Vec::new() } else { one.clone() },
        queries: if query { one } else { Vec::new() },
        params: base.params,
        ep: base.ep,
        cut: base.cut,
    });
    Ok((idx(f.actors.len() - 1)?, 0))
}

fn slot(f: &mut Flow, actor: &str, action: &str) -> Res<(u16, u16)> {
    member(f, actor, action, false)
}

fn query_slot(f: &mut Flow, actor: &str, query: &str) -> Res<(u16, u16)> {
    member(f, actor, query, true)
}

pub fn message_id(label: &str) -> String {
    format!("{MSG_ID}:{label}")
}

fn cont(items: Vec<(&str, Val)>) -> Cont {
    Cont { items: items.into_iter().map(|(k, v)| (k.to_string(), v)).collect() }
}

pub fn talk(label: &str) -> Cont {
    let no: Val = Val::Bool(0);
    cont(vec![
        ("IsWaitEnd", Val::Bool(1)),
        ("IsCloseDialog", Val::Bool(1)),
        ("EndDialogOption", Val::Int(0)),
        ("IsAnimeDriven", no.clone()),
        ("IsPlayASAllSlot", no.clone()),
        ("ChoiceLabel3", Val::Int(0)),
        ("ChoiceLabel4", Val::Int(0)),
        ("ChoiceDefaultNo", Val::Int(0)),
        ("ChoiceCancelNo", Val::Int(1)),
        ("IsNotBecomeSpeaker", no.clone()),
        ("ChangeMstxtForActor", no.clone()),
        ("IsAnonymous", no.clone()),
        ("NotPlayLipSyncAnim", no.clone()),
        ("IsOverrideStyle", no.clone()),
        ("IsNotOpenIfSkipedMostRecent", no),
        ("OverrideStyle", Val::Int(1)),
        ("ChoiceNumber", Val::Int(2)),
        ("ChoiceLabel1", Val::Int(YES.parse().unwrap_or(9998))),
        ("ChoiceLabel2", Val::Int(NO.parse().unwrap_or(9999))),
        ("ASName", Val::Str(String::new())),
        ("MessageId", Val::Str(message_id(label))),
        ("MaintainPerformanceState", Val::Int(0)),
    ])
}

pub fn warp(banc: &str, start: &str) -> Cont {
    cont(vec![
        ("FadePattern", Val::Int(2)),
        ("IsWaitEnd", Val::Bool(1)),
        ("NextPosition", Val::Floats(vec![0.0, 0.0, 0.0])),
        ("NextStartRot", Val::Floats(vec![0.0, 0.0, 0.0])),
        ("BootEventName", Val::Str(ARRIVE.to_string())),
        ("IsStartOnEvent", Val::Bool(0)),
        ("NextBanc", Val::Str(banc.to_string())),
        ("NextStartPos", Val::Str(start.to_string())),
        ("EventStarterName", Val::Str(String::new())),
        ("IsItemWarp", Val::Bool(0)),
    ])
}

fn two(yes: u16, no: u16) -> Vec<Case> {
    vec![Case { val: 0, ev: yes }, Case { val: 1, ev: no }]
}

struct Slots {
    talk: (u16, u16),
    choice: (u16, u16),
    warp: (u16, u16),
    map: (u16, u16),
    child: (u16, u16),
    timer: (u16, u16),
    leave: (u16, u16),
    stop: (u16, u16),
    hide: (u16, u16),
}

fn push_scene(f: &mut Flow, scene: &str, fade: i32, next: u16) -> Res<u16> {
    let s: (u16, u16) = slot(f, EVENTS, "EventTransition")?;
    let c: Cont = cont(vec![
        ("IsWaitEnd", Val::Bool(TRUE)),
        ("SpecialEventActionType", Val::Int(1)),
        ("EventName", Val::Str(scene.to_string())),
        ("FadeInTypeEventEnd", Val::Int(fade)),
    ]);
    f.push_as(PREFIX, Kind::Action { next, actor: s.0, act: s.1, params: Some(c) })
}

pub(crate) fn push_departure(f: &mut Flow, next: u16) -> Res<u16> {
    system_actor(f, EVENTS)?;
    push_scene(f, DEPART, 2, next)
}

fn offer(f: &mut Flow, s: &Slots, label: &str, to: (&str, &str), stay: u16) -> Res<u16> {
    let go: u16 = f.push_as(PREFIX, Kind::Action { next: NONE, actor: s.warp.0, act: s.warp.1, params: Some(warp(to.0, to.1)) })?;
    let hide: u16 = f.push_as(PREFIX, Kind::Action { next: go, actor: s.hide.0, act: s.hide.1, params: None })?;
    let stop: u16 = f.push_as(PREFIX, Kind::Action { next: hide, actor: s.stop.0, act: s.stop.1, params: None })?;
    let leave: u16 = f.push_as(PREFIX, Kind::Action { next: stop, actor: s.leave.0, act: s.leave.1, params: None })?;
    let depart: u16 = push_departure(f, leave)?;
    let pick: u16 = f.push_as(PREFIX, Kind::Switch { actor: s.choice.0, query: s.choice.1, cases: two(depart, stay), params: None })?;
    f.push_as(PREFIX, Kind::Action { next: pick, actor: s.talk.0, act: s.talk.1, params: Some(talk(label)) })
}

fn is_map(f: &mut Flow, s: &Slots, map: &str, yes: u16, no: u16) -> Res<u16> {
    let c: Cont = cont(vec![("Index", Val::Int(-1)), ("GameDataName", Val::Str(CURRENT.to_string())), ("Value", Val::Str(map.to_string()))]);
    f.push_as(PREFIX, Kind::Switch { actor: s.map.0, query: s.map.1, cases: two(yes, no), params: Some(c) })
}

pub fn is_nothing(f: &Flow, i: usize) -> bool {
    let Some(Kind::Action { next, actor, act, .. }) = f.events.get(i).map(|e| &e.kind) else {
        return false;
    };
    let a = f.actors.get(*actor as usize);
    *next == NONE && a.is_some_and(|a| a.name == "Npc_Navi" && a.actions.get(*act as usize).is_some_and(|x| x == "EventDoNothing"))
}

const WARP_SAFETY: [(&str, &str); 2] = [
    ("Dm_SY_Ocarina", "EventReserveBancChange"),
    ("WarpEvent", "EventReserveBancChangeForFaroreWind"),
];
const LEAVE_SAFETY: &str = "EventTriggerLeaveGameSafetySection";

fn patch_warp_safety(b: &mut Bf, flow: &str, act: &str) -> Res<usize> {
    let f: &mut Flow = b.flows.iter_mut().find(|f| f.name == flow).ok_or(Error::Format("warp safety: flow is missing"))?;
    let is_act = |f: &Flow, i: usize, target: &str| -> bool {
        matches!(&f.events[i].kind, Kind::Action { actor, act: a, .. }
            if f.actors.get(*actor as usize).is_some_and(|ac| ac.name == SYSTEM && ac.actions.get(*a as usize).is_some_and(|x| x == target)))
    };
    let at: Vec<usize> = (0..f.events.len()).filter(|&i| is_act(f, i, act)).collect();
    if at.is_empty() {
        return Err(Error::Format("warp safety: no warp action found"));
    }
    if at.iter().any(|&t| {
        let Ok(ti) = idx(t) else { return false };
        (0..f.events.len()).any(|i| is_act(f, i, LEAVE_SAFETY) && matches!(&f.events[i].kind, Kind::Action { next, .. } if *next == ti))
    }) {
        return Err(Error::Format("warp safety: already patched"));
    }
    let leave: (u16, u16) = slot(f, SYSTEM, LEAVE_SAFETY)?;
    for &i in &at {
        crate::debug_names::before(f, i, Kind::Action { next: idx(i)?, actor: leave.0, act: leave.1, params: None })?;
    }
    Ok(at.len())
}

pub(crate) fn stage_warp_safety(rf: &mut Romfs, late: &mut Vec<Out>, work: &std::path::Path) -> Res<()> {
    for (flow, act) in WARP_SAFETY {
        crate::story_skip::stage_late(rf, late, work, flow, |b: &mut Bf| {
            patch_warp_safety(b, flow, act)?;
            Ok(())
        })?;
    }
    Ok(())
}

fn effect_of(name: &str) -> String {
    format!("Effect/{name}.Nin_Ounce_NVN2.vsetb.byml.zs")
}

fn flow_path(name: &str) -> String {
    path_of(&format!("{name}.bfevfl"))
}

pub(crate) fn sources() -> [String; 6] {
    [flow_path(DEPART_FROM), flow_path(LAND_FROM), flow_path(BOOT_FROM), effect_of(DEPART_FROM), effect_of(LAND_FROM), EFFECTS.to_string()]
}

fn both_ages(f: &mut Flow, act: &str, was: (&str, Val), edit: impl Fn(&mut Cont)) -> Res<()> {
    let hit = |e: &Event| -> bool {
        matches!(&e.kind, Kind::Action { actor, act: a, params: Some(c), .. }
            if f.actors.get(usize::from(*actor)).and_then(|x| x.actions.get(usize::from(*a))).is_some_and(|x| x == act) && c.get(was.0) == Some(&was.1))
    };
    let at: Vec<usize> = (0..f.events.len()).filter(|&i| hit(&f.events[i])).collect();
    if at.len() != 2 {
        return Err(Error::Msg(format!("navi return: expected {act} once for each age in {}, found {}", f.name, at.len())));
    }
    for i in at {
        if let Some(c) = f.events[i].kind.params_mut() {
            edit(c);
        }
    }
    Ok(())
}

fn put(c: &mut Cont, k: &str, v: Val) {
    if let Some(x) = c.items.iter_mut().find(|x| x.0 == k) {
        x.1 = v;
    }
}

fn call_of(f: &Flow, i: usize) -> Option<(&str, &str)> {
    let (a, name): (&Actor, &String) = match &f.events.get(i)?.kind {
        Kind::Action { actor, act, .. } => {
            let a: &Actor = f.actors.get(usize::from(*actor))?;
            (a, a.actions.get(usize::from(*act))?)
        }
        Kind::Switch { actor, query, .. } => {
            let a: &Actor = f.actors.get(usize::from(*actor))?;
            (a, a.queries.get(usize::from(*query))?)
        }
        _ => return None,
    };
    Some((a.name.as_str(), name.as_str()))
}

fn only(f: &Flow, what: &str, hit: impl Fn(usize) -> bool) -> Res<usize> {
    let at: Vec<usize> = (0..f.events.len()).filter(|&i| hit(i)).collect();
    match at.as_slice() {
        [i] => Ok(*i),
        _ => Err(Error::Msg(format!("navi return: expected one {what} in {}, found {}", f.name, at.len()))),
    }
}

fn skip(f: &mut Flow, i: usize) -> Res<()> {
    let (Kind::Action { next, .. } | Kind::Sub { next, .. }) = f.events[i].kind else {
        return Err(Error::Msg(format!("navi return: event {i} of {} cannot be skipped", f.name)));
    };
    retarget(f, idx(i)?, next);
    Ok(())
}

fn fix_melody(f: &mut Flow, n: usize) -> Res<()> {
    let at: Vec<usize> = (0..f.events.len()).filter(|&i| call_of(f, i).is_some_and(|c| c.1 == MELODY)).collect();
    if at.len() != n {
        return Err(Error::Msg(format!("navi return: expected {n} song checks in {}, found {}", f.name, at.len())));
    }
    for i in at {
        let to: Option<u16> = match &f.events[i].kind {
            Kind::Switch { cases, .. } => cases.iter().find(|c| c.val == SERENADE).map(|c| c.ev),
            _ => None,
        };
        retarget(f, idx(i)?, to.ok_or(Error::Format("navi return: a song check has no Serenade of Water case"))?);
    }
    Ok(())
}

fn prune(f: &mut Flow) -> Res<()> {
    let live: Vec<u16> = f.reach(f.entries.iter().map(|e| e.main).collect::<Vec<u16>>()).into_iter().collect();
    let at = |i: u16| -> u16 { live.binary_search(&i).ok().and_then(|n| idx(n).ok()).unwrap_or(NONE) };
    let mut used: Vec<u16> = Vec::new();
    let mut events: Vec<Event> = Vec::new();
    for i in &live {
        let mut e: Event = f.events[usize::from(*i)].clone();
        match &mut e.kind {
            Kind::Action { next, .. } | Kind::Sub { next, .. } | Kind::Join { next } => *next = at(*next),
            Kind::Switch { cases, .. } | Kind::SubSwitch { cases, .. } => cases.iter_mut().for_each(|c| c.ev = at(c.ev)),
            Kind::Fork { join, forks } => {
                *join = at(*join);
                forks.iter_mut().for_each(|x| *x = at(*x));
            }
            Kind::Label { .. } => {}
        }
        if let Kind::Action { actor, .. } | Kind::Switch { actor, .. } = &mut e.kind {
            let k: usize = used.iter().position(|a| a == actor).unwrap_or(used.len());
            if k == used.len() {
                used.push(*actor);
            }
            *actor = idx(k)?;
        }
        events.push(e);
    }
    for e in f.entries.iter_mut() {
        e.main = at(e.main);
        e.subs = e.subs.iter().map(|s| at(*s)).filter(|s| *s != NONE).collect();
    }
    f.actors = used.iter().map(|a| f.actors[usize::from(*a)].clone()).collect();
    f.events = events;
    Ok(())
}

fn copy_flow(raw: &[u8], from: &str, to: &str, edit: impl FnOnce(&mut Flow) -> Res<()>) -> Res<Vec<u8>> {
    let mut b: Bf = Bf::parse(raw)?;
    b.name = to.to_string();
    let f: &mut Flow = b.flows.iter_mut().find(|f| f.name == from).ok_or_else(|| Error::Msg(format!("navi return: the {from} flow is missing")))?;
    edit(f)?;
    f.name = to.to_string();
    prune(f)?;
    b.write_checked()
}

fn departure_flow(raw: &[u8]) -> Res<Vec<u8>> {
    copy_flow(raw, DEPART_FROM, DEPART, |f| {
        fix_melody(f, 2)?;
        for (was, now) in [SCENE_WAIT, VANISH_WAIT] {
            both_ages(f, "EventWait", ("Frames", Val::Int(was)), |c| put(c, "Frames", Val::Int(now)))?;
        }
        Ok(())
    })
}

fn landing_flow(raw: &[u8]) -> Res<Vec<u8>> {
    copy_flow(raw, LAND_FROM, LAND, |f| {
        fix_melody(f, 6)?;
        let handle: usize = only(f, MELODY_HANDLE, |i| call_of(f, i).is_some_and(|c| c.1 == MELODY_HANDLE))?;
        skip(f, handle)?;
        let epona: usize = only(f, EPONA, |i| matches!(&f.events[i].kind, Kind::Sub { entry, .. } if entry == EPONA))?;
        skip(f, epona)?;
        f.entries.retain(|e| e.name != EPONA);
        let saria: u16 = idx(only(f, SARIA, |i| call_of(f, i).is_some_and(|c| c.0 == SARIA))?)?;
        for e in f.events.iter_mut() {
            if let Kind::Fork { forks, .. } = &mut e.kind {
                forks.retain(|x| *x != saria);
            }
        }
        Ok(())
    })
}

fn arrival_flow(raw: &[u8]) -> Res<Vec<u8>> {
    copy_flow(raw, BOOT_FROM, ARRIVE, |f| {
        f.events.clear();
        f.actors.iter_mut().for_each(|a| a.queries.clear());
        let boot: u16 = push_scene(f, BOOT_FLOW, 0, NONE)?;
        let land: u16 = push_scene(f, LAND, 0, boot)?;
        let join: (u16, u16) = slot(f, "Player_Event", "EventTriggerParticipateEvent")?;
        let main: u16 = f.push_as(PREFIX, Kind::Action { next: land, actor: join.0, act: join.1, params: None })?;
        let [e] = f.entries.as_mut_slice() else {
            return Err(Error::Format("navi return: the boot event has more than one entry"));
        };
        e.name = ARRIVE_FROM.to_string();
        e.main = main;
        Ok(())
    })
}

fn table(raw: &[u8], edit: impl FnOnce(&mut By) -> Res<()>) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    edit(&mut y)?;
    y.write()
}

fn row_mut<'a>(y: &'a mut By, id: &str) -> Res<&'a mut Nd> {
    y.root
        .as_arr_mut()
        .and_then(|a| a.iter_mut().find(|r| r.get("__RowId").and_then(Nd::as_str) == Some(id)))
        .ok_or_else(|| Error::Msg(format!("navi return: the event table has no {id} row")))
}

fn setting_rows(y: &mut By) -> Res<()> {
    for (from, to) in ROWS {
        add_rows(y, from, &[(to.to_string(), None)])?;
        row_mut(y, to)?.set(CHART, Nd::Str(chart(to)));
    }
    Ok(())
}

fn analyzed_rows(y: &mut By) -> Res<()> {
    for (from, to) in ROWS {
        add_rows(y, from, &[(to.to_string(), None)])?;
    }
    row_mut(y, ARRIVE)?.set(KIDS, Nd::Arr([LAND, BOOT_FLOW].map(|k| Nd::Str(k.to_string())).to_vec()));
    let r: &mut Nd = row_mut(y, ENTRY)?;
    if r.get(KIDS).is_none() {
        r.set(KIDS, Nd::Arr(Vec::new()));
    }
    add_children(y, &[(ENTRY.to_string(), DEPART.to_string())]);
    Ok(())
}

fn effect_rows(y: &mut By) -> Res<()> {
    for name in [DEPART, LAND] {
        let gone: Error = Error::Format("navi return: the effect list differs");
        let Some(d) = y.root.get_mut("BinaryDict") else {
            return Err(gone);
        };
        d.set(name, Nd::Str(name.to_string()));
        let Some(l) = y.root.get_mut("EsetbList").and_then(Nd::as_arr_mut) else {
            return Err(gone);
        };
        if l.iter().any(|n| n.as_str() == Some(name)) {
            continue;
        }
        let low: String = name.to_lowercase();
        let at: usize = l.iter().position(|n| n.as_str().is_some_and(|s| s.to_lowercase() > low)).unwrap_or(l.len());
        l.insert(at, Nd::Str(name.to_string()));
    }
    Ok(())
}

fn stage_scenes(rf: &mut Romfs, have: Have) -> Res<[Out; 6]> {
    let [depart, land, boot, depart_fx, land_fx, list]: [String; 6] = sources();
    let game = |_: &str| -> Option<Vec<u8>> { None };
    let same = |raw: &[u8]| -> Res<Vec<u8>> { Ok(raw.to_vec()) };
    Ok([
        Out { path: flow_path(DEPART), old: 0, ..edit_zs(rf, &game, &depart, departure_flow)? },
        Out { path: flow_path(LAND), old: 0, ..edit_zs(rf, &game, &land, landing_flow)? },
        Out { path: flow_path(ARRIVE), old: 0, ..edit_zs(rf, &game, &boot, arrival_flow)? },
        Out { path: effect_of(DEPART), old: 0, ..edit_zs(rf, &game, &depart_fx, same)? },
        Out { path: effect_of(LAND), old: 0, ..edit_zs(rf, &game, &land_fx, same)? },
        edit_zs(rf, have, &list, |raw| table(raw, effect_rows))?,
    ])
}

pub(crate) fn patch_settings(raw: &[u8]) -> Res<Vec<u8>> {
    table(raw, setting_rows)
}

pub(crate) fn patch_analyzed(raw: &[u8]) -> Res<Vec<u8>> {
    table(raw, analyzed_rows)
}

pub fn patch_flow(b: &mut Bf, mode: Mode) -> Res<usize> {
    patch_flow_to(b, mode, &Homes::default())
}

pub fn patch_flow_to(b: &mut Bf, mode: Mode, homes: &Homes) -> Res<usize> {
    if mode == Mode::Off {
        return Err(Error::Format("navi return: the option is off"));
    }
    let f: &mut Flow = b.flows.iter_mut().find(|f| f.name == FLOW).ok_or(Error::Format("navi return: the NaviHint flow is not in the file"))?;
    let e: usize = f.entries.iter().position(|e| e.name == ENTRY).ok_or(Error::Format("navi return: the flow has no NaviHint_Field entry"))?;
    let stay: u16 = f.entries[e].main;
    if !is_nothing(f, stay as usize) {
        return Err(Error::Format("navi return: NaviHint_Field is not the do-nothing event, the flow is already edited or differs"));
    }
    let before: usize = f.events.len();
    system_actor(f, TIMER_ACTOR)?;
    let s: Slots = Slots {
        talk: slot(f, "Npc_Navi", "EventTalk")?,
        choice: query_slot(f, "GameSystemActor", "EventQueryTalkChoice2")?,
        warp: slot(f, "GameSystemActor", "EventReserveBancChange")?,
        map: query_slot(f, "GameDataActor", "EventQueryIsGameDataString64")?,
        child: query_slot(f, "Player_Event", "EventQueryPlayerIsChild")?,
        timer: query_slot(f, TIMER_ACTOR, TIMER)?,
        leave: slot(f, SYSTEM, "EventTriggerLeaveGameSafetySection")?,
        stop: slot(f, TIMER_ACTOR, "EventTriggerMiniGameTimerStop")?,
        hide: slot(f, TIMER_ACTOR, "EventTriggerUnshowTimerUI")?,
    };
    let mut tail: u16 = stay;
    if mode == Mode::Everywhere {
        let kid: u16 = offer(f, &s, ASK_CHILD, homes.child, stay)?;
        let adult: u16 = offer(f, &s, ASK_ADULT, homes.adult, stay)?;
        tail = f.push_as(PREFIX, Kind::Switch { actor: s.child.0, query: s.child.1, cases: two(kid, adult), params: None })?;
        for m in STAY.iter().rev() {
            tail = is_map(f, &s, m, stay, tail)?;
        }
    }
    let mut asked: Vec<(&str, u16)> = Vec::new();
    for (_, banc, start) in DUNGEONS {
        if !asked.iter().any(|(b, _)| *b == banc) {
            let q: u16 = offer(f, &s, ASK_DUNGEON, (banc, start), stay)?;
            asked.push((banc, q));
        }
    }
    for (map, banc, _) in DUNGEONS.iter().rev() {
        let q: u16 = asked.iter().find(|(b, _)| b == banc).map(|x| x.1).ok_or(Error::Format("navi return: a dungeon lost its question"))?;
        tail = is_map(f, &s, map, q, tail)?;
    }
    tail = f.push_as(PREFIX, Kind::Switch { actor: s.timer.0, query: s.timer.1, cases: two(stay, tail), params: None })?;
    f.entries[e].main = tail;
    Ok(f.events.len() - before)
}

pub fn patch(raw: &[u8], mode: Mode) -> Res<Vec<u8>> {
    patch_to(raw, mode, &Homes::default())
}

pub fn patch_to(raw: &[u8], mode: Mode, homes: &Homes) -> Res<Vec<u8>> {
    let mut b: Bf = Bf::parse(raw)?;
    patch_flow_to(&mut b, mode, homes)?;
    let out: Vec<u8> = b.write_checked()?;
    Ok(out)
}

fn ask(label: &str, homes: &Homes) -> String {
    let place: Option<&str> = match label {
        ASK_CHILD => homes.child_place,
        ASK_ADULT => homes.adult_place,
        _ => None,
    };
    match (label, place) {
        (_, Some(p)) => format!("Should we head back to {p}?"),
        (ASK_DUNGEON, _) => "Should we head back to the entrance?".to_string(),
        (ASK_CHILD, _) => "Should we head back home to the forest?".to_string(),
        _ => "Should we head back to the Temple of Time?".to_string(),
    }
}

/// Adds the questions in English and copies the localized "Let's go!" and "Not yet..."
/// answers that the Deku Tree warp uses into the NaviHint texts of one language archive.
pub fn apply_text(raw: &[u8], mode: Mode) -> Res<Vec<u8>> {
    apply_text_to(raw, mode, &Homes::default())
}

pub fn apply_text_to(raw: &[u8], mode: Mode, homes: &Homes) -> Res<Vec<u8>> {
    let mut es: Vec<sarc::Entry> = sarc::parse(raw)?;
    let from: Msbt = msbt::parse(&sarc::get(&es, CHOICES_FROM).ok_or(Error::Format("navi return: the language archive has no Get_StoneOfForest texts"))?.data)?;
    let mut m: Msbt = msbt::parse(&sarc::get(&es, MSG).ok_or(Error::Format("navi return: the language archive has no NaviHint texts"))?.data)?;
    let mut labels: Vec<&str> = vec![ASK_DUNGEON];
    if mode == Mode::Everywhere {
        labels.extend([ASK_CHILD, ASK_ADULT]);
    }
    for l in labels {
        m.put_markup(l, &format!("{VOICE}{}", ask(l, homes)))?;
    }
    for c in [YES, NO] {
        let v: Vec<u8> = from.raw(c).ok_or(Error::Format("navi return: the Deku Tree warp has no answer texts"))?.to_vec();
        if m.find(c).is_some() {
            m.set_raw(c, v)?;
        } else {
            m.add_raw(c, v)?;
        }
    }
    sarc::set(&mut es, MSG, m.write()?);
    sarc::write(&es)
}

/// The global sequence that turns a D-pad press into a Navi hint event.
pub const SEQ: &str = "Sequence/NaviHintEvent.module.ainb";
const AREA_QUERY: &str = "SeqQueryIsNaviAreaHint";
const END: &str = "SeqOneShotEnd";
const BOOL: usize = 1;

fn branch(a: &Ainb, i: usize, name: &str) -> Option<usize> {
    let p = a.params.get(i)?;
    p.plugs.iter().position(|x| a.s(x.b) == name)
}

/// The selector that asks whether an area hint is registered, with the plug index of its
/// False branch and the element its True branch leads to.
fn area_selector(a: &Ainb) -> Res<(usize, usize, usize)> {
    let q: Vec<usize> = a.find_els(AREA_QUERY);
    let [q] = q.as_slice() else {
        return Err(Error::Msg(format!("navi return: expected one {AREA_QUERY} in the hint sequence, found {}", q.len())));
    };
    let reads = |i: usize| a.find_in(i, BOOL, "Input").and_then(|g| a.input(BOOL, g)).is_some_and(|x| x.src as i64 == *q as i64);
    let s: Vec<usize> = (0..a.params.len()).filter(|&i| a.el_type(i) == 7 && reads(i)).collect();
    let [s] = s.as_slice() else {
        return Err(Error::Format("navi return: the area hint selector of the hint sequence was not found"));
    };
    let f: usize = branch(a, *s, "False").ok_or(Error::Format("navi return: the area hint selector has no False branch"))?;
    let t: usize = branch(a, *s, "True").ok_or(Error::Format("navi return: the area hint selector has no True branch"))?;
    Ok((*s, f, a.params[*s].plugs[t].a as usize))
}

/// Sends the "no area hint" case into the same D-pad check the area hint case uses, and makes
/// that check request `NaviHint_Field` instead of the area hint name. The area hint name is
/// not cleared once a hint is played, so a bare reroute replays the last tutorial hint (the
/// Deku Tree's `NaviHint_Trial`) on every press. Area tutorial hints are replaced by the
/// question; lock-on enemy hints are untouched.
pub fn patch_seq(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let (s, f, t): (usize, usize, usize) = area_selector(&a)?;
    let now: usize = a.params[s].plugs[f].a as usize;
    if a.el_name(now) != END {
        return Err(Error::Format("navi return: the no area hint branch does not end, the sequence is already edited or differs"));
    }
    let tf: usize = branch(&a, t, "False").ok_or(Error::Format("navi return: the area hint path has no False branch"))?;
    let press: u32 = a.params[t].plugs[tf].a;
    if a.el_type(press as usize) != 7 {
        return Err(Error::Format("navi return: the area hint path does not lead to the button check"));
    }
    a.params[s].plugs[f].a = press;
    let (r, g): (usize, usize) = area_request(&a)?;
    force_str(&mut a, r, g, ENTRY)?;
    let out: Vec<u8> = a.write()?;
    let b: Ainb = Ainb::parse(&out)?;
    let (s2, f2, _) = area_selector(&b)?;
    if b.params[s2].plugs[f2].a != press || b.in_str(r, "EventName") != Some(ENTRY) || !crate::ainb::audit(&b).is_empty() {
        return Err(Error::Format("navi return: the written hint sequence does not read back"));
    }
    Ok(out)
}

const STR: usize = 3;
const REQUEST: &str = "SeqOneShotRequestEvent";
const FILE_NAME: &str = "SeqQueryExtractFileName";
const AREA_NAME: &str = "SeqQueryGetNaviAreaHintName";

fn src_of(a: &Ainb, i: usize, name: &str) -> Option<usize> {
    let g: usize = a.find_in(i, STR, name)?;
    let x = a.input(STR, g)?;
    usize::try_from(x.src).ok()
}

/// The request that plays the registered area hint, found as the request whose event name
/// is the file name of the area hint name, with the index of its EventName input.
fn area_request(a: &Ainb) -> Res<(usize, usize)> {
    let hits: Vec<usize> = a
        .find_els(REQUEST)
        .into_iter()
        .filter(|&i| src_of(a, i, "EventName").is_some_and(|e| a.el_name(e) == FILE_NAME && src_of(a, e, "Path").is_some_and(|p| a.el_name(p) == AREA_NAME)))
        .collect();
    let [r] = hits.as_slice() else {
        return Err(Error::Msg(format!("navi return: expected one area hint request in the hint sequence, found {}", hits.len())));
    };
    let g: usize = a.find_in(*r, STR, "EventName").ok_or(Error::Format("navi return: the area hint request has no EventName"))?;
    Ok((*r, g))
}

/// Turns string input `g` of element `i` into the constant `v`, cutting the link that fed it
/// from both the input record and the element's plug list.
fn force_str(a: &mut Ainb, i: usize, g: usize, v: &str) -> Res<()> {
    let x = a.input(STR, g).ok_or(Error::Format("navi return: input out of range"))?;
    let src: u32 = u32::try_from(x.src).map_err(|_| Error::Format("navi return: the input is already a constant"))?;
    let name: String = a.s(x.name).to_string();
    let mut hit: Option<(usize, usize)> = None;
    for k in 0..10 {
        if let Some(pos) = a.params[i].group(k).iter().position(|p| p.a == src && a.s(p.b) == name) {
            hit = Some((k, pos));
            break;
        }
    }
    let (k, pos): (usize, usize) = hit.ok_or(Error::Format("navi return: the link into the input has no plug"))?;
    let p = &mut a.params[i];
    p.plugs.remove(p.pl[k][1] as usize + pos);
    p.pl[k][0] -= 1;
    for j in k + 1..p.pl.len() {
        p.pl[j][1] -= 1;
    }
    let off: u32 = a.pool.add(v);
    let o: usize = g * 16;
    let rec: &mut [u8] = a.ins[STR].get_mut(o..o + 16).ok_or(Error::Format("navi return: input out of range"))?;
    rec[4..6].copy_from_slice(&(-1i16).to_le_bytes());
    rec[6..8].copy_from_slice(&0i16.to_le_bytes());
    rec[8..12].copy_from_slice(&0x80_0000u32.to_le_bytes());
    rec[12..16].copy_from_slice(&off.to_le_bytes());
    Ok(())
}

pub const LIST: &str = crate::chest_slot::LIST;

/// New game values that mark Navi's monster lesson in the Deku Tree's first room as done.
/// Until it has played, the hint sequence ignores the D-pad, so the question could not be
/// asked before the Deku Tree. Marking it played also keeps that lesson from showing.
pub const EARLY: [&str; 4] = ["HavePlayedEvent.NaviHint_Trial", "HaveTalked.Npc_Navi", "ActionGuide_IsEnd.Navi", "ActionGuide_IsNew.Navi"];

fn early_navi(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: crate::byml::Byml = crate::byml::Byml::parse(raw)?;
    let edits: Vec<crate::start_defaults::Edit> = EARLY.iter().map(|n| crate::start_defaults::Edit::Bool(n.to_string(), true)).collect();
    crate::start_defaults::apply(&mut y, &edits)?;
    y.write()
}

pub fn stage(rf: &mut Romfs, mode: Mode, have: Have) -> Res<Vec<Out>> {
    stage_to(rf, mode, &Homes::default(), have)
}

pub fn stage_to(rf: &mut Romfs, mode: Mode, homes: &Homes, have: Have) -> Res<Vec<Out>> {
    if mode == Mode::Off {
        return Ok(Vec::new());
    }
    let mut outs: Vec<Out> = vec![edit_zs(rf, have, FILE, |raw| patch_to(raw, mode, homes))?, edit_plain(rf, have, SEQ, patch_seq)?, edit_zs(rf, have, LIST, early_navi)?];
    for l in crate::hints::languages(rf)? {
        outs.push(edit_zs(rf, have, &l, |raw| apply_text_to(raw, mode, homes))?);
    }
    outs.extend(stage_scenes(rf, have)?);
    Ok(outs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bfevfl::Event;
    use crate::bfevfl::Actor;
    use crate::bfevfl::flow::Entry;

    fn actor(n: &str, acts: &[&str]) -> Actor {
        Actor {
            name: n.to_string(),
            sub: String::new(),
            arg: String::new(),
            actions: acts.iter().map(|s| s.to_string()).collect(),
            queries: Vec::new(),
            params: Some(Cont { items: vec![("EventMemberCreateMethod".to_string(), Val::Int(0))] }),
            ep: 0xFFFF,
            cut: 1,
        }
    }

    fn sample() -> Bf {
        let f: Flow = Flow {
            name: FLOW.to_string(),
            actors: vec![actor("Npc_Navi", &["EventTalk", "EventDoNothing"]), actor("GameDataActor", &[]), actor("Player_Event", &[]), actor("GameSystemActor", &["EventWait"])],
            events: vec![
                Event { name: "Event0".to_string(), kind: Kind::Action { next: NONE, actor: 0, act: 0, params: None } },
                Event { name: "Event5".to_string(), kind: Kind::Action { next: NONE, actor: 0, act: 1, params: None } },
            ],
            entries: vec![Entry { name: ENTRY.to_string(), subs: Vec::new(), vars: Vec::new(), main: 1, pad: 0 }],
        };
        Bf { ver: [0, 4, 0, 0], bom: 0xFEFF, shift: 3, pad: 0, name: FLOW.to_string(), flows: vec![f], tls: Vec::new() }
    }

    fn query_name(f: &Flow, actor: u16, q: u16) -> String {
        format!("{}.{}", f.actors[actor as usize].name, f.actors[actor as usize].queries[q as usize])
    }

    /// Walks the patched entry for one map and age, answering the question with `yes`.
    fn walk(f: &Flow, map: &str, child: bool, yes: bool) -> Option<(String, String)> {
        walk_timed(f, map, child, yes, false)
    }

    fn walk_timed(f: &Flow, map: &str, child: bool, yes: bool, counting: bool) -> Option<(String, String)> {
        let mut i: u16 = f.entries[0].main;
        let mut seen: Vec<String> = Vec::new();
        for _ in 0..500 {
            match &f.events[i as usize].kind {
                Kind::Switch { actor, query, cases, params } => {
                    let q: String = query_name(f, *actor, *query);
                    let truth: bool = match q.as_str() {
                        "GameDataActor.EventQueryIsGameDataString64" => {
                            let c: &Cont = params.as_ref().unwrap();
                            assert_eq!(c.get("GameDataName"), Some(&Val::Str(CURRENT.to_string())));
                            c.get("Value") == Some(&Val::Str(map.to_string()))
                        }
                        "Player_Event.EventQueryPlayerIsChild" => child,
                        "GameSystemActor.EventQueryTalkChoice2" => yes,
                        "ChallengeSystemActor.EventQueryMiniGameTimerIsCounting" => counting,
                        x => panic!("unexpected query {x}"),
                    };
                    i = cases.iter().find(|c| c.val == if truth { 0 } else { 1 }).unwrap().ev;
                }
                Kind::Action { next, actor, act, params } => {
                    let a: &str = &f.actors[*actor as usize].actions[*act as usize];
                    seen.push(format!("{}.{a}", f.actors[*actor as usize].name));
                    if a == "EventReserveBancChange" {
                        let n: usize = seen.len();
                        assert_eq!(&seen[n - 5..], ["EventSystemActor.EventTransition", "GameSystemActor.EventTriggerLeaveGameSafetySection", "ChallengeSystemActor.EventTriggerMiniGameTimerStop", "ChallengeSystemActor.EventTriggerUnshowTimerUI", "GameSystemActor.EventReserveBancChange"]);
                        let c: &Cont = params.as_ref().unwrap();
                        assert_eq!(c.get("FadePattern"), Some(&Val::Int(2)));
                        let s = |k: &str| match c.get(k) {
                            Some(Val::Str(x)) => x.clone(),
                            _ => panic!("no {k}"),
                        };
                        assert_eq!(*next, NONE);
                        return Some((s("NextBanc"), s("NextStartPos")));
                    }
                    if *next == NONE {
                        return None;
                    }
                    i = *next;
                }
                k => panic!("unexpected event {k:?}"),
            }
        }
        panic!("the walk does not end");
    }

    #[test]
    fn every_dungeon_map_returns_to_its_entrance_after_a_yes() {
        for mode in [Mode::Dungeons, Mode::Everywhere] {
            let mut b: Bf = sample();
            patch_flow(&mut b, mode).unwrap();
            let f: &Flow = &b.flows[0];
            for (map, banc, start) in DUNGEONS {
                for child in [true, false] {
                    assert_eq!(walk(f, map, child, true), Some((banc.to_string(), start.to_string())), "{map}");
                    assert_eq!(walk(f, map, child, false), None, "{map}");
                }
            }
        }
    }

    #[test]
    fn the_overworld_goes_home_by_age_only_when_everywhere() {
        let mut b: Bf = sample();
        patch_flow(&mut b, Mode::Dungeons).unwrap();
        assert_eq!(walk(&b.flows[0], "HyruleField_Child", true, true), None);
        let mut b: Bf = sample();
        patch_flow(&mut b, Mode::Everywhere).unwrap();
        let f: &Flow = &b.flows[0];
        let home = |p: (&str, &str)| Some((p.0.to_string(), p.1.to_string()));
        assert_eq!(walk(f, "HyruleField_Child", true, true), home(HOME_CHILD));
        assert_eq!(walk(f, "GoronCity_Adult", false, true), home(HOME_ADULT));
        assert_eq!(walk(f, "Market_Adult", false, false), None);
        for m in STAY {
            assert_eq!(walk(f, m, true, true), None, "{m}");
            assert_eq!(walk(f, m, false, true), None, "{m}");
        }
    }

    #[test]
    fn rolled_homes_replace_both_overworld_trips_and_name_their_places() {
        let homes: Homes = Homes { child: ("ZoraDomain_Child", "ZoraDomain_FromZoraRiver"), adult: ("KakarikoVillage_Adult", "KakarikoVillage_Entrance"), child_place: Some("Zora's Domain"), adult_place: Some("Kakariko Village") };
        let mut b: Bf = sample();
        patch_flow_to(&mut b, Mode::Everywhere, &homes).unwrap();
        let f: &Flow = &b.flows[0];
        let home = |p: (&str, &str)| Some((p.0.to_string(), p.1.to_string()));
        assert_eq!(walk(f, "HyruleField_Child", true, true), home(homes.child));
        assert_eq!(walk(f, "GoronCity_Adult", false, true), home(homes.adult));
        assert_eq!(walk(f, "HyruleField_Child", true, false), None);
        for (map, banc, start) in DUNGEONS {
            assert_eq!(walk(f, map, true, true), Some((banc.to_string(), start.to_string())), "{map}");
        }
        for m in STAY {
            assert_eq!(walk(f, m, false, true), None, "{m}");
        }
        assert_eq!(ask(ASK_CHILD, &homes), "Should we head back to Zora's Domain?");
        assert_eq!(ask(ASK_ADULT, &homes), "Should we head back to Kakariko Village?");
        assert_eq!(ask(ASK_DUNGEON, &homes), "Should we head back to the entrance?");
        let plain: Homes = Homes::default();
        assert_eq!((plain.child, plain.adult), (HOME_CHILD, HOME_ADULT));
        assert_eq!(ask(ASK_CHILD, &plain), "Should we head back home to the forest?");
        assert_eq!(ask(ASK_ADULT, &plain), "Should we head back to the Temple of Time?");
        // The dungeon-only mode has no trip home to move.
        let mut b: Bf = sample();
        patch_flow_to(&mut b, Mode::Dungeons, &homes).unwrap();
        assert_eq!(walk(&b.flows[0], "HyruleField_Child", true, true), None);
    }

    #[test]
    fn boss_rooms_never_offer_a_trip_in_either_mode() {
        for mode in [Mode::Dungeons, Mode::Everywhere] {
            let mut b: Bf = sample();
            patch_flow(&mut b, mode).unwrap();
            for m in ["GohmaStage", "DodongoStage", "BarinadeStage", "PhantomGanonStage", "VolvagiaStage", "MorphaStage", "BongoBongoStage", "TwinrovaStage", "LizalfosStage", "BigOctoStage"] {
                for child in [true, false] {
                    assert_eq!(walk(&b.flows[0], m, child, true), None, "{m} {mode:?}");
                }
            }
        }
    }

    #[test]
    fn every_map_change_the_patch_adds_is_reached_only_after_the_leave_and_the_timer_calls() {
        for mode in [Mode::Dungeons, Mode::Everywhere] {
            let mut b: Bf = sample();
            let before: Vec<Event> = b.flows[0].events.clone();
            patch_flow(&mut b, mode).unwrap();
            let f: &Flow = &b.flows[0];
            assert_eq!(&f.events[..before.len()], &before[..]);
            let name = |i: u16| -> String {
                match &f.events[i as usize].kind {
                    Kind::Action { actor, act, .. } => format!("{}.{}", f.actors[*actor as usize].name, f.actors[*actor as usize].actions[*act as usize]),
                    _ => String::new(),
                }
            };
            let mut changes: usize = 0;
            for (i, e) in f.events.iter().enumerate().skip(before.len()) {
                if name(i as u16) != "GameSystemActor.EventReserveBancChange" {
                    continue;
                }
                changes += 1;
                let from: Vec<&Event> = f.events.iter().filter(|x| matches!(&x.kind, Kind::Action { next, .. } if *next as usize == i)).collect();
                assert_eq!(from.len(), 1, "{}", e.name);
                let Kind::Action { actor, act, .. } = &from[0].kind else {
                    panic!("not an action");
                };
                assert_eq!(format!("{}.{}", f.actors[*actor as usize].name, f.actors[*actor as usize].actions[*act as usize]), "ChallengeSystemActor.EventTriggerUnshowTimerUI");
                assert!(!f.events.iter().any(|x| matches!(&x.kind, Kind::Switch { cases, .. } if cases.iter().any(|c| c.ev as usize == i))));
            }
            assert_eq!(changes, if mode == Mode::Dungeons { 12 } else { 14 });
        }
    }

    #[test]
    fn the_patch_refuses_a_second_run_and_the_off_mode() {
        let mut b: Bf = sample();
        assert!(patch_flow(&mut b, Mode::Off).is_err());
        patch_flow(&mut b, Mode::Dungeons).unwrap();
        assert!(patch_flow(&mut b, Mode::Dungeons).is_err());
    }

    #[test]
    fn bug_warp_songs_and_farores_wind_leave_safety_section() {
        let r: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !r.join("Pack").join("ZsDic.pack.zs").is_file() {
            return;
        }
        let mut rf: Romfs = Romfs::open(&r).unwrap();
        for (flow, act) in WARP_SAFETY {
            let mut b: Bf = Bf::parse(&rf.read_zs(&format!("Event/EventFlow/{flow}.bfevfl.zs")).unwrap()).unwrap();
            let n: usize = patch_warp_safety(&mut b, flow, act).unwrap();
            assert!(n >= 2, "{flow}: expected >=2 warp sites, got {n}");
            assert!(patch_warp_safety(&mut b, flow, act).is_err(), "{flow}: second patch must be refused");
            let out: Vec<u8> = b.write().unwrap();
            let back: Bf = Bf::parse(&out).unwrap();
            let f: &Flow = back.flows.iter().find(|f| f.name == flow).unwrap();
            let act_of = |i: u16| -> Option<(&str, &str)> {
                match &f.events.get(usize::from(i))?.kind {
                    Kind::Action { actor, act: a, .. } => {
                        let ac: &Actor = f.actors.get(usize::from(*actor))?;
                        Some((ac.name.as_str(), ac.actions.get(usize::from(*a))?.as_str()))
                    }
                    _ => None,
                }
            };
            let warps: Vec<u16> = (0..f.events.len()).filter_map(|i| idx(i).ok()).filter(|&i| act_of(i) == Some((SYSTEM, act))).collect();
            assert_eq!(warps.len(), n, "{flow}");
            for w in warps {
                let preds: Vec<u16> = (0..f.events.len())
                    .filter_map(|i| idx(i).ok())
                    .filter(|&i| matches!(&f.events[usize::from(i)].kind, Kind::Action { next, .. } if *next == w))
                    .collect();
                assert!(!preds.is_empty(), "{flow}: warp {w} has no predecessor");
                assert!(preds.iter().all(|&p| act_of(p) == Some((SYSTEM, "EventTriggerLeaveGameSafetySection"))), "{flow}: warp {w} predecessor is not leave");
            }
        }
        let mut ocarina: Bf = Bf::parse(&rf.read_zs("Event/EventFlow/Dm_SY_Ocarina.bfevfl.zs").unwrap()).unwrap();
        patch_warp_safety(&mut ocarina, "Dm_SY_Ocarina", "EventReserveBancChange").unwrap();
        crate::sot_swap::patch_flow(&mut ocarina, &[], "OOTRR_Test").unwrap();
        assert!(patch_warp_safety(&mut ocarina, "Dm_SY_Ocarina", "EventReserveBancChange").is_err());
    }

    #[test]
    fn the_map_lists_do_not_overlap_and_dungeon_questions_are_shared() {
        for (m, _, _) in DUNGEONS {
            assert!(!STAY.contains(&m), "{m}");
        }
        let mut b: Bf = sample();
        let n: usize = patch_flow(&mut b, Mode::Dungeons).unwrap();
        assert_eq!(n, DUNGEONS.len() + 12 * 7 + 1);
    }

    #[test]
    fn feat_every_yes_plays_the_departure_and_waits_for_it_before_the_trip() {
        for (mode, trips) in [(Mode::Dungeons, 12), (Mode::Everywhere, 14)] {
            let mut b: Bf = sample();
            patch_flow(&mut b, mode).unwrap();
            let f: &Flow = &b.flows[0];
            assert_eq!(f.actors.iter().filter(|a| a.name == EVENTS).count(), 1);
            let plays: Vec<usize> = (0..f.events.len()).filter(|&i| f.events[i].kind.params().and_then(|c| c.get("EventName")) == Some(&Val::Str(DEPART.to_string()))).collect();
            assert_eq!(plays.len(), trips);
            for i in plays {
                let c: &Cont = f.events[i].kind.params().unwrap();
                assert_eq!(c.get("IsWaitEnd"), Some(&Val::Bool(TRUE)));
                assert_eq!(c.get("SpecialEventActionType"), Some(&Val::Int(1)));
                assert_eq!(c.get("FadeInTypeEventEnd"), Some(&Val::Int(2)));
                let yes: usize = f.events.iter().filter(|e| matches!(&e.kind, Kind::Switch { cases, .. } if cases.iter().any(|c| c.val == 0 && usize::from(c.ev) == i) && !cases.iter().any(|c| c.val == 1 && usize::from(c.ev) == i))).count();
                assert_eq!(yes, 1);
            }
        }
    }

    fn text<'a>(rf: &mut Romfs, outs: &'a [Out], path: &str) -> (&'a Out, Vec<u8>) {
        let hits: Vec<&Out> = outs.iter().filter(|o| o.path == path).collect();
        assert_eq!(hits.len(), 1, "{path}");
        (hits[0], rf.zs.decompress(&hits[0].z).unwrap())
    }

    fn event_row(y: &By, id: &str) -> Nd {
        let a: Vec<&Nd> = y.root.as_arr().unwrap().iter().filter(|r| r.get("__RowId").and_then(Nd::as_str) == Some(id)).collect();
        assert_eq!(a.len(), 1, "{id}");
        a[0].clone()
    }

    fn sorted(y: &By) -> bool {
        let ids: Vec<&str> = y.root.as_arr().unwrap().iter().map(|r| r.get("__RowId").and_then(Nd::as_str).unwrap()).collect();
        ids.windows(2).all(|w| w[0] < w[1])
    }

    fn made(raw: &[u8], edit: fn(&[u8]) -> Res<Vec<u8>>, name: &str) -> Flow {
        let out: Vec<u8> = edit(raw).unwrap();
        assert!(edit(&out).is_err(), "{name}");
        let mut b: Bf = Bf::parse(&out).unwrap();
        assert_eq!(b.write().unwrap(), out, "{name}");
        assert_eq!((b.name.as_str(), b.flows.len(), b.flows[0].name.as_str()), (name, 1, name));
        let f: Flow = b.flows.remove(0);
        assert_eq!(f.reach(f.entries.iter().map(|e| e.main).collect::<Vec<u16>>()).len(), f.events.len(), "{name}");
        let calls: Vec<(&str, &str)> = f.events.iter().filter_map(|e| match &e.kind {
            Kind::Sub { flow, entry, .. } => Some((flow.as_str(), entry.as_str())),
            _ => None,
        }).collect();
        assert!(calls.iter().all(|(flow, entry)| flow.is_empty() && f.entries.iter().any(|e| e.name == *entry)), "{name}: {calls:?}");
        for e in &f.entries {
            assert!(e.subs.iter().all(|s| matches!(f.events[usize::from(*s)].kind, Kind::Sub { .. })), "{name} {}", e.name);
        }
        for bad in [MELODY, MELODY_HANDLE, "EventWarpToTargetPosAndRot", "EventQueryIsDistanceBetweenActorsClose"] {
            assert!(!f.actors.iter().any(|a| a.actions.iter().chain(&a.queries).any(|x| x == bad)), "{name} {bad}");
        }
        f
    }

    fn uses<'a>(f: &'a Flow, name: &str) -> Vec<&'a Cont> {
        (0..f.events.len()).filter(|&i| call_of(f, i).is_some_and(|c| c.1 == name)).filter_map(|i| f.events[i].kind.params()).collect()
    }

    fn every<'a>(f: &'a Flow, act: &str, key: &str) -> Vec<&'a Val> {
        uses(f, act).into_iter().filter_map(|c| c.get(key)).collect()
    }

    fn keys(f: &Flow, key: &str) -> Vec<String> {
        let mut out: Vec<String> = every(f, "EventTriggerEmitXLink", key).into_iter().filter_map(|v| match v {
            Val::Str(s) if !s.is_empty() => Some(s.clone()),
            _ => None,
        }).collect();
        out.sort();
        out
    }

    fn start(f: &Flow, entry: &str) -> u16 {
        f.entries.iter().find(|e| e.name == entry).unwrap().main
    }

    fn open_route(f: &Flow, at: u16, now: i32, blocked: bool, out: &mut Vec<(String, i32)>) -> i32 {
        if at == NONE {
            return now;
        }
        let i: usize = usize::from(at);
        match &f.events[i].kind {
            Kind::Action { next, params, .. } => {
                let (_, act): (&str, &str) = call_of(f, i).unwrap();
                let key: String = match params.as_ref().and_then(|c| c.get("ELinkKey")) {
                    Some(Val::Str(s)) if !s.is_empty() => s.clone(),
                    _ => act.to_string(),
                };
                out.push((key, now));
                let wait: i32 = match params.as_ref().and_then(|c| c.get("Frames")) {
                    Some(Val::Int(n)) if act == "EventWait" => *n,
                    _ => 0,
                };
                open_route(f, *next, now + wait, blocked, out)
            }
            Kind::Switch { cases, .. } => {
                let val: u32 = if call_of(f, i).unwrap().1 == "EventQueryCameraCheckOcclusionToTarget" { u32::from(!blocked) } else { 0 };
                open_route(f, cases.iter().find(|c| c.val == val).unwrap().ev, now, blocked, out)
            }
            Kind::Fork { join, forks } => {
                let end: i32 = forks.iter().map(|x| open_route(f, *x, now, blocked, out)).max().unwrap();
                let Kind::Join { next } = &f.events[usize::from(*join)].kind else {
                    panic!("{join} is not a join");
                };
                open_route(f, *next, end, blocked, out)
            }
            Kind::Sub { next, entry, .. } => {
                let end: i32 = open_route(f, start(f, entry), now, blocked, out);
                open_route(f, *next, end, blocked, out)
            }
            k => panic!("unexpected event {k:?}"),
        }
    }

    #[test]
    fn feat_link_leaves_in_the_serenade_swirl_without_the_two_seconds_of_song() {
        let Some(root) = dump() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let game: Flow = flow_of(&mut rf, DEPART_FROM);
        let f: Flow = made(&rf.read_zs(&sources()[0]).unwrap(), departure_flow, DEPART);
        assert_eq!(f.entries.iter().map(|e| &e.name).collect::<Vec<&String>>(), game.entries.iter().map(|e| &e.name).collect::<Vec<&String>>());
        assert_eq!(keys(&f, "ELinkKey"), ["Dm_SY_Ocarina_move_Child_Particle_Start_Water_00", "Dm_SY_Ocarina_move_Child_Particle_Water_00", "Dm_SY_Ocarina_move_Particle_Start_Water_00", "Dm_SY_Ocarina_move_Particle_Water_00"]);
        assert_eq!(keys(&f, "SLinkKey"), ["Dm_SY_Ocarina_move", "Dm_SY_Ocarina_move", "Dm_SY_Ocarina_move_Particle", "Dm_SY_Ocarina_move_Particle"]);
        for act in ["EventMoveToTargetPosCamera", "EventQueryCameraCheckOcclusionToTarget", "EventPlayerWarpVanish", "EventEventFadeOut", "EventNaviFollowPlayer", "EventWarpToTargetActor"] {
            let sorted = |f: &Flow| -> Vec<String> {
                let mut v: Vec<String> = uses(f, act).iter().map(|c| format!("{c:?}")).collect();
                v.sort();
                v
            };
            assert_eq!(sorted(&f), sorted(&game), "{act}");
        }
        assert_eq!(uses(&f, "EventQueryCameraCheckOcclusionToTarget").len(), 4);
        for (entry, swirl) in [("ChildStart", "Dm_SY_Ocarina_move_Child_Particle_Water_00"), ("AdultStart", "Dm_SY_Ocarina_move_Particle_Water_00")] {
            for (blocked, fade) in [(false, 126), (true, 101)] {
                let mut seen: Vec<(String, i32)> = Vec::new();
                open_route(&f, start(&f, entry), 0, blocked, &mut seen);
                let at = |n: &str| -> i32 { seen.iter().find(|x| x.0 == n).unwrap().1 };
                assert_eq!([at(swirl), at("EventMoveToTargetPosCamera"), at("EventPlayerWarpVanish"), at("EventEventFadeOut")], [1, 1, 16, fade], "{entry} {blocked}");
            }
        }
    }

    #[test]
    fn feat_link_lands_in_the_serenade_swirl_with_the_game_timing_and_no_epona_or_saria() {
        let Some(root) = dump() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let game: Flow = flow_of(&mut rf, LAND_FROM);
        let f: Flow = made(&rf.read_zs(&sources()[1]).unwrap(), landing_flow, LAND);
        assert_eq!(f.entries.iter().map(|e| e.name.as_str()).collect::<Vec<&str>>(), ["ocarina_move_end", "ParticleEffects", "PlayerEffects"]);
        assert_eq!(keys(&f, "ELinkKey"), ["Dm_SY_Ocarina_move_Ed_Child_Particle_End_Water_00", "Dm_SY_Ocarina_move_Ed_Child_Particle_Water_00", "Dm_SY_Ocarina_move_Ed_Particle_End_Water_00", "Dm_SY_Ocarina_move_Ed_Particle_Water_00"]);
        for gone in [SARIA, "LastRiddenAnimal_ForEvent"] {
            assert!(game.actors.iter().any(|a| a.name == gone), "{gone}");
            assert!(!f.actors.iter().any(|a| a.name == gone), "{gone}");
        }
        assert!(every(&f, "EventTriggerSoundStartSceneBgm", "BgmName").is_empty());
        for (act, key) in [("EventWait", "Frames"), ("EventMoveToTargetPosCamera", "MoveTime"), ("EventPlayerWarpVanish", "Frame"), ("EventPlayerPlayASForFlowchart", "ASCommand"), ("EventEventFadeIn", "Length")] {
            assert!(!every(&game, act, key).is_empty(), "{act}");
            assert_eq!(every(&f, act, key).len(), every(&game, act, key).len(), "{act}");
            assert!(every(&game, act, key).iter().all(|v| every(&f, act, key).contains(v)), "{act}");
        }
        assert_eq!(f.events.iter().filter(|e| matches!(e.kind, Kind::Fork { .. })).count(), game.events.iter().filter(|e| matches!(e.kind, Kind::Fork { .. })).count());
    }

    #[test]
    fn feat_the_boot_event_plays_the_landing_and_then_the_usual_boot_event() {
        let Some(root) = dump() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let f: Flow = made(&rf.read_zs(&sources()[2]).unwrap(), arrival_flow, ARRIVE);
        let mut i: u16 = start(&f, ARRIVE_FROM);
        let mut seen: Vec<(String, Option<Val>, Option<Val>)> = Vec::new();
        while i != NONE {
            let Kind::Action { next, params, .. } = &f.events[usize::from(i)].kind else {
                panic!("{i} is not an action");
            };
            let get = |k: &str| -> Option<Val> { params.as_ref().and_then(|c| c.get(k)).cloned() };
            let (who, act): (&str, &str) = call_of(&f, usize::from(i)).unwrap();
            seen.push((format!("{who}.{act}"), get("EventName"), get("IsWaitEnd")));
            i = *next;
        }
        let go = |n: &str| -> (String, Option<Val>, Option<Val>) { ("EventSystemActor.EventTransition".to_string(), Some(Val::Str(n.to_string())), Some(Val::Bool(TRUE))) };
        assert_eq!(seen, [("Player_Event.EventTriggerParticipateEvent".to_string(), None, None), go(LAND), go(BOOT_FLOW)]);
        let theirs: Flow = flow_of(&mut rf, "Dm_SY_Ocarina");
        let vanilla: &Cont = uses(&theirs, "EventTransition").into_iter().find(|c| c.get("EventName") == Some(&Val::Str(LAND_FROM.to_string()))).unwrap();
        for (k, v) in vanilla.items.iter().filter(|x| x.0 != "EventName") {
            assert!(every(&f, "EventTransition", k).iter().all(|x| *x == v), "{k}");
        }
    }

    #[test]
    fn feat_every_navi_trip_boots_into_the_landing_with_the_white_fade() {
        let c: Cont = warp("KokiriForest_Child", "EntrancePos");
        assert_eq!([c.get("BootEventName"), c.get("FadePattern"), c.get("IsItemWarp")], [Some(&Val::Str(ARRIVE.to_string())), Some(&Val::Int(2)), Some(&Val::Bool(0))]);
        for (mode, trips) in [(Mode::Dungeons, 12), (Mode::Everywhere, 14)] {
            let mut b: Bf = sample();
            patch_flow(&mut b, mode).unwrap();
            let boots: Vec<&Val> = every(&b.flows[0], "EventReserveBancChange", "BootEventName");
            assert_eq!(boots, vec![&Val::Str(ARRIVE.to_string()); trips]);
        }
    }

    #[test]
    fn bug_the_option_built_by_itself_has_no_event_rows_for_the_animation() {
        rows_are_staged(Mode::Dungeons, false);
        rows_are_staged(Mode::Everywhere, false);
        let Some(root) = dump() else {
            return;
        };
        let load: std::path::PathBuf = std::env::temp_dir().join("ootrr_navi_warp_alone");
        let o: crate::qol::Opts = crate::qol::Opts { navi: Mode::Everywhere, ..crate::qol::Opts::default() };
        crate::qol::build(&root, &load, "OOTRR Navi Alone Test", &o).unwrap();
        let out: std::path::PathBuf = crate::teleport_merge::mod_root(&load, "OOTRR Navi Alone Test").join("romfs");
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        for t in [SETTINGS, ANALYZED] {
            let y: By = By::parse(&rf.zs.decompress(&std::fs::read(out.join(t)).unwrap()).unwrap()).unwrap();
            for (_, to) in ROWS {
                event_row(&y, to);
            }
        }
        assert!(crate::flow_extra::analyzed::worked(&mut rf, &out).unwrap().is_none());
    }

    #[test]
    fn feat_the_animation_is_registered_on_top_of_the_faster_chest_rows() {
        rows_are_staged(Mode::Everywhere, true);
    }

    fn rows_are_staged(navi: Mode, big_chests: bool) {
        let Some(root) = dump() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let late: Vec<Out> = crate::qol::stage(&mut rf, &crate::qol::Opts { navi, big_chests, ..crate::qol::Opts::default() }, &none).unwrap();
        let chests: Vec<Out> = crate::qol::chest_anim::stage(&mut rf, &none).unwrap();
        crate::staging::once("late", late.iter().map(|o| o.path.as_str())).unwrap();
        for t in [SETTINGS, ANALYZED] {
            let now: By = By::parse(&text(&mut rf, &late, t).1).unwrap();
            let game: By = rf.read_byml(t).unwrap();
            assert_eq!(text(&mut rf, &late, t).0.old, rf.read_zs(t).unwrap().len(), "{t}");
            let before: By = if big_chests { By::parse(&text(&mut rf, &chests, t).1).unwrap() } else { game.clone() };
            assert!(sorted(&now), "{t}");
            assert_eq!(before.root != game.root, big_chests, "{t}");
            let ours: [&str; 4] = [DEPART, LAND, ARRIVE, ENTRY];
            let rest: Vec<&Nd> = now.root.as_arr().unwrap().iter().filter(|r| !ours.contains(&r.get("__RowId").and_then(Nd::as_str).unwrap())).collect();
            let kept: Vec<&Nd> = before.root.as_arr().unwrap().iter().filter(|r| r.get("__RowId").and_then(Nd::as_str) != Some(ENTRY)).collect();
            assert_eq!(rest, kept, "{t}");
            let kids = |v: &[&str]| -> Nd { Nd::Arr(v.iter().map(|k| Nd::Str(k.to_string())).collect()) };
            for (from, to) in ROWS {
                let mut want: Nd = event_row(&game, from);
                assert!(want.get("MovieFileName").is_none(), "{from}");
                want.set("__RowId", Nd::Str(to.to_string()));
                if t == SETTINGS {
                    want.set("FlowchartFileName", Nd::Str(format!("Work/Event/EventFlow/{to}.evfc")));
                } else if to == ARRIVE {
                    want.set(KIDS, kids(&[LAND, "DefaultBootEvent"]));
                }
                assert_eq!(event_row(&now, to), want, "{t}");
            }
            if t == SETTINGS {
                assert_eq!(event_row(&now, ENTRY), event_row(&game, ENTRY));
                for (_, to) in ROWS {
                    let row: Nd = event_row(&now, to);
                    let b: Bf = Bf::parse(&text(&mut rf, &late, &flow_path(to)).1).unwrap();
                    assert!(b.flows[0].entries.iter().any(|e| Some(e.name.as_str()) == row.get("EntryPointName").and_then(Nd::as_str)), "{to}");
                }
            } else {
                assert_eq!(event_row(&now, ENTRY).get(KIDS), Some(&kids(&[DEPART])));
            }
        }
    }

    #[test]
    fn feat_the_swirl_sounds_belong_to_link_so_the_copied_scenes_need_no_sound_of_their_own() {
        let Some(root) = dump() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let outs: Vec<Out> = stage(&mut rf, Mode::Everywhere, &none).unwrap();
        let raw: Vec<u8> = rf.read_zs(crate::slink::SLINK).unwrap();
        let link: crate::slink::Link = crate::slink::Link::read(&raw).unwrap();
        for (name, from) in [(DEPART, DEPART_FROM), (LAND, LAND_FROM)] {
            assert!(link.calls_of(&format!("Event_{from}")).is_empty(), "{from}");
            let b: Bf = Bf::parse(&text(&mut rf, &outs, &flow_path(name)).1).unwrap();
            let f: &Flow = &b.flows[0];
            for i in 0..f.events.len() {
                let Some(Val::Str(k)) = f.events[i].kind.params().and_then(|c| c.get("SLinkKey")) else { continue };
                if k.is_empty() {
                    continue;
                }
                assert_eq!(call_of(f, i), Some(("Player_Event", "EventTriggerEmitXLink")), "{k}");
                assert!(link.calls_of("Player").iter().any(|c| c.key == *k), "Link has no sound {k}");
            }
        }
        assert!(!outs.iter().any(|o| o.path.starts_with("Sound/") || o.path.starts_with("SLink2/")));
    }

    #[test]
    fn feat_both_swirl_effects_are_copied_listed_and_given_room_in_the_size_table() {
        let Some(root) = dump() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let outs: Vec<Out> = stage(&mut rf, Mode::Dungeons, &none).unwrap();
        let list: Vec<u8> = text(&mut rf, &outs, EFFECTS).1;
        assert_eq!(table(&list, effect_rows).unwrap(), list);
        let y: By = By::parse(&list).unwrap();
        let game: By = rf.read_byml(EFFECTS).unwrap();
        let names = |y: &By| -> Vec<Nd> { y.root.get("EsetbList").and_then(Nd::as_arr).unwrap().to_vec() };
        let (now, was): (Vec<Nd>, Vec<Nd>) = (names(&y), names(&game));
        for (name, from) in [(DEPART, DEPART_FROM), (LAND, LAND_FROM)] {
            let (_, copy): (&Out, Vec<u8>) = text(&mut rf, &outs, &effect_of(name));
            assert_eq!(copy, rf.read_zs(&effect_of(from)).unwrap(), "{name}");
            assert_eq!(y.root.get("BinaryDict").unwrap().get(name), Some(&Nd::Str(name.to_string())));
            let at: usize = now.iter().position(|n| n.as_str() == Some(name)).unwrap();
            assert!(now[at - 1].as_str().unwrap().to_lowercase() < name.to_lowercase() && name.to_lowercase() < now[at + 1].as_str().unwrap().to_lowercase());
        }
        assert_eq!(now.len(), was.len() + 2);
        assert_eq!(now.into_iter().filter(|n| ![Some(DEPART), Some(LAND)].contains(&n.as_str())).collect::<Vec<Nd>>(), was);
        let mut t: crate::rsizetable::Rst = crate::rsizetable::load(&mut rf).unwrap();
        let news: [String; 5] = [flow_path(DEPART), flow_path(LAND), flow_path(ARRIVE), effect_of(DEPART), effect_of(LAND)];
        for (new, old) in news.iter().zip(sources()) {
            let (o, b): (&Out, Vec<u8>) = text(&mut rf, &outs, new);
            assert_eq!((o.old, t.get(new)), (0, None));
            crate::staging::grow_out(&mut rf, &mut t, o).unwrap();
            let spare: usize = t.get(&old).unwrap() as usize - rf.read_zs(&old).unwrap().len();
            assert!(t.get(new).unwrap() as usize >= b.len() + spare, "{new}");
        }
    }

    #[test]
    fn feat_no_animation_file_or_row_is_staged_with_return_with_navi_off() {
        let Some(root) = dump() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let work: std::path::PathBuf = std::env::temp_dir().join("ootrr_navi_warp_no_work");
        let mut late: Vec<Out> = crate::qol::stage(&mut rf, &crate::qol::Opts::default(), &none).unwrap();
        assert!(late.is_empty());
        stage_warp_safety(&mut rf, &mut late, &work).unwrap();
        let paths: Vec<String> = late.iter().map(|o| o.path.clone()).collect();
        assert_eq!(paths, WARP_SAFETY.map(|(f, _)| path_of(&format!("{f}.bfevfl"))).to_vec());
    }

    #[test]
    fn feat_a_whole_build_with_faster_chests_loads_the_animation_from_navis_question() {
        let Some(root) = dump() else {
            return;
        };
        let mut s: crate::settings::Settings = crate::settings::Settings::default();
        s.set(crate::qol::chest_anim::SETTING, crate::settings::Value::Bool(true)).unwrap();
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let g: crate::slice::generate::Generated = crate::slice::generate::generate_data(&d, &s, "navi warp", &crate::slice::generate::GenOpts::default()).unwrap();
        let load: std::path::PathBuf = std::env::temp_dir().join("ootrr_navi_warp_mods");
        let out: std::path::PathBuf = crate::slice::edit::build(&g.seed_file, &root, &load, "OOTRR Navi Warp Test").unwrap().root.join("romfs");
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        for p in [flow_path(DEPART), flow_path(LAND), flow_path(ARRIVE), effect_of(DEPART), effect_of(LAND), EFFECTS.to_string()] {
            assert!(out.join(&p).is_file(), "{p}");
        }
        for t in [SETTINGS, ANALYZED] {
            let y: By = By::parse(&rf.zs.decompress(&std::fs::read(out.join(t)).unwrap()).unwrap()).unwrap();
            assert!(sorted(&y), "{t}");
            for (_, to) in ROWS {
                event_row(&y, to);
            }
        }
        assert!(crate::flow_extra::analyzed::worked(&mut rf, &out).unwrap().is_none());
    }

    #[test]
    fn a_running_minigame_timer_keeps_navi_quiet_in_either_mode() {
        for mode in [Mode::Dungeons, Mode::Everywhere] {
            let mut b: Bf = sample();
            patch_flow(&mut b, mode).unwrap();
            let f: &Flow = &b.flows[0];
            let Kind::Switch { actor, query, cases, params } = &f.events[f.entries[0].main as usize].kind else {
                panic!("the entry does not start with a switch");
            };
            assert_eq!(query_name(f, *actor, *query), format!("{TIMER_ACTOR}.{TIMER}"));
            assert!(params.is_none());
            assert_eq!(cases.iter().find(|c| c.val == 0).map(|c| c.ev), Some(1));
            let a: &Actor = &f.actors[*actor as usize];
            let sys: &Actor = f.actors.iter().find(|a| a.name == "GameSystemActor").unwrap();
            assert_eq!((&a.params, a.ep, a.cut), (&sys.params, sys.ep, sys.cut));
            let mut maps: Vec<&str> = DUNGEONS.iter().map(|d| d.0).collect();
            maps.extend(["Graveyard_Adult", "ZoraDomain_Child", "HyruleField_Adult", "HyruleField_Child", "GerudoValley_Adult", "Market_Child", "GohmaStage"]);
            for m in maps {
                for child in [true, false] {
                    assert_eq!(walk_timed(f, m, child, true, true), None, "{m} {mode:?}");
                }
            }
            assert!(walk_timed(f, "InsideTheDekuTree", true, true, false).is_some());
        }
    }

    fn dump() -> Option<std::path::PathBuf> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if p.is_dir() {
            Some(p)
        } else {
            eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", p.display());
            None
        }
    }

    fn flow_of(rf: &mut Romfs, name: &str) -> Flow {
        let b: Bf = Bf::parse(&rf.read_zs(&format!("Event/EventFlow/{name}.bfevfl.zs")).unwrap()).unwrap();
        b.flows.into_iter().find(|f| f.name == name).unwrap()
    }

    fn timer_switches(f: &Flow) -> Vec<Vec<Case>> {
        f.events
            .iter()
            .filter_map(|e| match &e.kind {
                Kind::Switch { actor, query, cases, .. } if query_name(f, *actor, *query) == format!("{TIMER_ACTOR}.{TIMER}") => Some(cases.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_timer_check_reads_the_game_query_the_way_the_pedestal_does() {
        let Some(root) = dump() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let sword: Flow = flow_of(&mut rf, "Market_Adult_Field_AdultToChild");
        let used: Vec<Vec<Case>> = timer_switches(&sword);
        assert_eq!(used.len(), 1);
        assert_eq!(used[0].iter().map(|c| c.val).collect::<Vec<u32>>(), vec![1]);
        let race: Flow = flow_of(&mut rf, "MiniGame_DampeRace");
        let starts = |f: &Flow| f.actors.iter().any(|a| a.name == TIMER_ACTOR && a.actions.iter().any(|x| x == "EventTriggerMiniGameTimerStart"));
        assert!(starts(&race));
        for m in ["MiniGame_Diving", "MiniGame_HorseRace", "Minigame_FindOutCucco", "Npc_Hylia_RunningMan_Adult", "SubEvent_GetSwordBigGoron", "DreamBossStage", "SageOfForest", "Get_StoneOfFire"] {
            assert!(starts(&flow_of(&mut rf, m)), "{m}");
        }
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let outs: Vec<Out> = stage(&mut rf, Mode::Everywhere, &none).unwrap();
        let b: Bf = Bf::parse(&rf.zs.decompress(&outs[0].z).unwrap()).unwrap();
        let f: &Flow = b.flows.iter().find(|f| f.name == FLOW).unwrap();
        let e: &Entry = f.entries.iter().find(|e| e.name == ENTRY).unwrap();
        let Kind::Switch { actor, query, cases, params: None } = &f.events[e.main as usize].kind else {
            panic!("the Navi question does not start with the timer check");
        };
        assert_eq!(query_name(f, *actor, *query), format!("{TIMER_ACTOR}.{TIMER}"));
        assert!(is_nothing(f, cases.iter().find(|c| c.val == 0).unwrap().ev as usize));
        let mine: &Actor = &f.actors[*actor as usize];
        let theirs: &Actor = sword.actors.iter().find(|a| a.name == TIMER_ACTOR).unwrap();
        assert_eq!((&mine.params, mine.ep, mine.cut), (&theirs.params, theirs.ep, theirs.cut));
    }

    #[test]
    fn the_game_flows_still_hold_the_leave_and_the_timer_calls_the_trip_copies() {
        let Some(root) = dump() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let has = |f: &Flow, actor: &str, act: &str| f.actors.iter().any(|a| a.name == actor && a.actions.iter().any(|x| x == act));
        let go: Flow = flow_of(&mut rf, "Dm_SY_BancChangeGo");
        assert!(has(&go, SYSTEM, "EventTriggerLeaveGameSafetySection"));
        let goron: Flow = flow_of(&mut rf, "SubEvent_GetSwordBigGoron");
        assert!(has(&goron, TIMER_ACTOR, "EventTriggerMiniGameTimerStop"));
        assert!(has(&goron, TIMER_ACTOR, "EventTriggerUnshowTimerUI"));
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let outs: Vec<Out> = stage(&mut rf, Mode::Everywhere, &none).unwrap();
        let b: Bf = Bf::parse(&rf.zs.decompress(&outs[0].z).unwrap()).unwrap();
        let f: &Flow = b.flows.iter().find(|f| f.name == FLOW).unwrap();
        assert!(has(f, SYSTEM, "EventTriggerLeaveGameSafetySection"));
        assert!(has(f, TIMER_ACTOR, "EventTriggerMiniGameTimerStop"));
        assert!(has(f, TIMER_ACTOR, "EventTriggerUnshowTimerUI"));
    }

    #[test]
    fn the_dump_flow_and_every_language_take_the_edit() {
        let Some(root) = dump() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let outs: Vec<Out> = stage(&mut rf, Mode::Everywhere, &none).unwrap();
        assert!(outs.len() > 1);
        assert_eq!(outs[1].path, SEQ);
        let raw: Vec<u8> = rf.read(SEQ).unwrap();
        let a: Ainb = Ainb::parse(&raw).unwrap();
        assert_eq!(a.write().unwrap(), raw);
        let (s, f, t) = area_selector(&a).unwrap();
        assert_eq!((s, a.params[s].plugs[f].a, t), (9, 0, 21));
        let e: Ainb = Ainb::parse(&outs[1].z).unwrap();
        assert_eq!(e.params[9].plugs[f].a, 17);
        assert_eq!(area_request(&a).unwrap().0, 19);
        assert_eq!(e.in_str(19, "EventName"), Some(ENTRY));
        assert_eq!(e.in_str(7, "EventName"), a.in_str(7, "EventName"));
        assert!(crate::ainb::audit(&e).is_empty());
        assert_eq!(e.params[19].plugs.len() + 1, a.params[19].plugs.len());
        assert!(patch_seq(&outs[1].z).is_err());
        let b: Bf = Bf::parse(&rf.zs.decompress(&outs[0].z).unwrap()).unwrap();
        let f: &Flow = b.flows.iter().find(|f| f.name == FLOW).unwrap();
        let e: &Entry = f.entries.iter().find(|e| e.name == ENTRY).unwrap();
        assert!(!is_nothing(f, e.main as usize));
        assert_eq!(outs[2].path, LIST);
        let y: crate::byml::Byml = crate::byml::Byml::parse(&rf.zs.decompress(&outs[2].z).unwrap()).unwrap();
        let mut again: crate::byml::Byml = y.clone();
        let edits: Vec<crate::start_defaults::Edit> = EARLY.iter().map(|n| crate::start_defaults::Edit::Bool(n.to_string(), true)).collect();
        assert_eq!(crate::start_defaults::apply(&mut again, &edits).unwrap(), 0);
        let texts: Vec<&Out> = outs.iter().filter(|o| o.path.starts_with("Mals/")).collect();
        assert_eq!(texts.len(), crate::hints::languages(&rf).unwrap().len());
        for o in texts {
            let es: Vec<sarc::Entry> = sarc::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            let m: Msbt = msbt::parse(&sarc::get(&es, MSG).unwrap().data).unwrap();
            for l in [ASK_DUNGEON, ASK_CHILD, ASK_ADULT, YES, NO] {
                assert!(m.find(l).is_some(), "{} {l}", o.path);
            }
        }
    }
}
