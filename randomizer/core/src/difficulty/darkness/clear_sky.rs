use crate::bfevfl::flow::{Entry, Event, NONE};
use crate::bfevfl::{Actor, Bf, Cont, Flow, Kind, Val};
use crate::byml::{Byml, Node};
use crate::error::{Error as E, Res};
use crate::flow_locations::dict_id;
use crate::progressive::ANALYZED_TABLE;
use crate::qol::{edit_zs, Have};
use crate::romfs::Romfs;
use crate::staging::Out;
use crate::zs;

pub const EVENT_NAME: &str = "Ootrr_Darkness_ClearSky";
pub const REQ_ACTOR: &str = "EventRequestActor";
pub const REQ_NODE: &str = "ActorLogicEventRequestActor";
pub const TEMPLATE_FLOW: &str = "Event/EventFlow/TreasureBoxAppear.bfevfl.zs";
pub const EVENT_TABLE: &str = "RSDB/EventSetting.Product.111.rstbl.byml.zs";
const SETTING_TEMPLATE: &str = "Field_TunnelTooSmall";
const UNUSED_ANIME: &str = "使用しない";
const PAN_FRAMES: i32 = 90;
const HOLD_FRAMES: i32 = 150;
const TRUE: u32 = 0x8000_0001;
const FALSE: u32 = 0;

pub fn has_open_sky(map: &str) -> bool {
    !matches!(
        map,
        "InsideTheDekuTree"
            | "DodongoCavern"
            | "InsideJabuJabuBelly"
            | "ForestTemple"
            | "FireTemple"
            | "WaterTemple"
            | "ShadowTemple"
            | "SpiritTemple"
            | "BottomOfTheWell"
            | "IceCavern"
            | "GerudoTrainingGround"
            | "InsideGanonCastle"
            | "GoronCity_Child"
            | "GoronCity_Adult"
            | "ZoraDomain_Child"
            | "ZoraDomain_Adult"
            | "TempleOfTime"
    )
}

pub fn sources() -> Vec<String> {
    vec![
        TEMPLATE_FLOW.to_string(),
        EVENT_TABLE.to_string(),
        ANALYZED_TABLE.to_string(),
    ]
}

fn read_src(rf: &mut Romfs, have: Have, p: &str) -> Res<Vec<u8>> {
    match have(p) {
        Some(b) => Ok(b),
        None => rf.read(p),
    }
}

fn set_item(c: &mut Cont, key: &str, val: Val) {
    if let Some((_, slot)) = c.items.iter_mut().find(|(k, _)| k == key) {
        *slot = val;
    } else {
        c.items.push((key.to_string(), val));
    }
}

fn find_actor(f: &Flow, name: &str) -> Res<Actor> {
    f.actors
        .iter()
        .find(|a| a.name == name && a.sub.is_empty())
        .cloned()
        .ok_or_else(|| E::Msg(format!("extra darkness: {TEMPLATE_FLOW} lacks actor {name}")))
}

fn find_action_params(f: &Flow, actor_name: &str, act_name: &str) -> Res<Option<Cont>> {
    for ev in &f.events {
        if let Kind::Action { actor, act, params, .. } = &ev.kind
            && let Some(a) = f.actors.get(usize::from(*actor))
            && a.name == actor_name
            && a.sub.is_empty()
            && a.actions.get(usize::from(*act)).is_some_and(|x| x == act_name)
        {
            return Ok(params.clone());
        }
    }
    Err(E::Msg(format!("extra darkness: {TEMPLATE_FLOW} lacks {actor_name}.{act_name}")))
}

pub fn build_flow(tpl_raw: &[u8]) -> Res<Vec<u8>> {
    let mut bf: Bf = Bf::parse(tpl_raw)?;
    bf.name = EVENT_NAME.to_string();
    let f: &mut Flow = bf.flows.first_mut().ok_or(E::Format("extra darkness: clear sky template flow is empty"))?;
    let mut sys: Actor = find_actor(f, "GameSystemActor")?;
    sys.actions = vec!["EventWait".to_string()];
    sys.queries.clear();
    sys.ep = 0;

    let mut snd: Actor = find_actor(f, "SoundSystemActor")?;
    snd.actions = vec!["EventTriggerSoundReadRiddle".to_string()];
    snd.queries.clear();
    snd.ep = 0;

    let mut cam: Actor = find_actor(f, "EventCamera")?;
    cam.actions = vec![
        "EventMoveToTargetPosCamera".to_string(),
        "EventTriggerSendReserveCameraResetMessageToPlayerCamera".to_string(),
    ];
    cam.queries.clear();
    cam.ep = 0;
    if let Some(c) = cam.params.as_mut() {
        set_item(c, "UseEventModelAnime", Val::Str(UNUSED_ANIME.to_string()));
    }

    let mut player: Actor = find_actor(f, "Player_Event")?;
    player.actions = vec!["EventTriggerParticipateEvent".to_string()];
    player.queries.clear();
    player.ep = 0;

    let part_params: Option<Cont> = find_action_params(f, "Player_Event", "EventTriggerParticipateEvent")?;
    let mut riddle_params: Cont = find_action_params(f, "SoundSystemActor", "EventTriggerSoundReadRiddle")?
        .ok_or(E::Format("extra darkness: clear sky riddle action has no params"))?;
    set_item(&mut riddle_params, "BgmReadRiddleType", Val::Int(0));
    set_item(&mut riddle_params, "IsWaitEnd", Val::Bool(TRUE));

    let mut cam_params: Cont = find_action_params(f, "EventCamera", "EventMoveToTargetPosCamera")?
        .ok_or(E::Format("extra darkness: clear sky camera action has no params"))?;
    set_item(&mut cam_params, "MoveTime", Val::Int(PAN_FRAMES));
    set_item(&mut cam_params, "PosVectorSetType", Val::Int(3));
    set_item(&mut cam_params, "AtVectorSetType", Val::Int(3));
    set_item(&mut cam_params, "Actor1ActorName", Val::Str("Player_Event".to_string()));
    set_item(&mut cam_params, "Actor1InstanceName", Val::Str(String::new()));
    set_item(&mut cam_params, "PosVector", Val::Floats(vec![0.0, 1.5, -3.5]));
    set_item(&mut cam_params, "AtVector", Val::Floats(vec![0.0, 9.5, 6.0]));
    set_item(&mut cam_params, "TargetFovy", Val::Float(52.0));
    set_item(&mut cam_params, "CameraCollisionMode", Val::Int(1));
    set_item(&mut cam_params, "IsIgnorePosVectorReferenceActorRot", Val::Bool(FALSE));
    set_item(&mut cam_params, "IsIgnoreAtVectorReferenceActorRot", Val::Bool(FALSE));
    set_item(&mut cam_params, "IsPosVectorReferenceActorPosOnce", Val::Bool(TRUE));
    set_item(&mut cam_params, "IsAtVectorReferenceActorPosOnce", Val::Bool(TRUE));
    set_item(&mut cam_params, "IsWaitEnd", Val::Bool(TRUE));

    let mut wait_params: Cont = find_action_params(f, "GameSystemActor", "EventWait")?
        .ok_or(E::Format("extra darkness: clear sky wait action has no params"))?;
    set_item(&mut wait_params, "Frames", Val::Int(HOLD_FRAMES));
    set_item(&mut wait_params, "IsWaitEnd", Val::Bool(TRUE));

    let reset_params: Option<Cont> = find_action_params(
        f,
        "EventCamera",
        "EventTriggerSendReserveCameraResetMessageToPlayerCamera",
    )?;

    f.name = EVENT_NAME.to_string();
    f.actors = vec![sys, cam, player, snd];
    f.events = vec![
        Event {
            name: "Event0".to_string(),
            kind: Kind::Action { next: 1, actor: 2, act: 0, params: part_params },
        },
        Event {
            name: "Event1".to_string(),
            kind: Kind::Action { next: 2, actor: 3, act: 0, params: Some(riddle_params) },
        },
        Event {
            name: "Event2".to_string(),
            kind: Kind::Action { next: 3, actor: 1, act: 0, params: Some(cam_params) },
        },
        Event {
            name: "Event3".to_string(),
            kind: Kind::Action { next: 4, actor: 0, act: 0, params: Some(wait_params) },
        },
        Event {
            name: "Event4".to_string(),
            kind: Kind::Action { next: NONE, actor: 1, act: 1, params: reset_params },
        },
    ];
    f.entries = vec![Entry {
        name: "EntryPoint0".to_string(),
        subs: Vec::new(),
        vars: Vec::new(),
        main: 0,
        pad: 0,
    }];

    let bad: Vec<String> = crate::dungeon_credit::sound(f);
    if !bad.is_empty() {
        return Err(E::Msg(format!("extra darkness: {EVENT_NAME} flow broken: {}", bad.join(", "))));
    }
    let out: Vec<u8> = bf.write()?;
    let back: Bf = Bf::parse(&out)?;
    if back != bf {
        return Err(E::Format("extra darkness: clear sky flow did not round-trip"));
    }
    Ok(out)
}

pub fn add_event_row(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let arr: &mut Vec<Node> = y.root.as_arr_mut().ok_or(E::Format("extra darkness: EventSetting root is not an array"))?;
    if arr.iter().any(|r| r.get("__RowId").and_then(Node::as_str) == Some(EVENT_NAME)) {
        return Ok(raw.to_vec());
    }
    let mut r: Node = arr
        .iter()
        .find(|x| x.get("__RowId").and_then(Node::as_str) == Some(SETTING_TEMPLATE))
        .cloned()
        .ok_or(E::Format("extra darkness: EventSetting lacks Field_TunnelTooSmall"))?;
    r.set("__RowId", Node::Str(EVENT_NAME.to_string()));
    r.set("FlowchartFileName", Node::Str(format!("Work/Event/EventFlow/{EVENT_NAME}.evfc")));
    r.set("EntryPointName", Node::Str("EntryPoint0".to_string()));
    let at: usize = arr.partition_point(|x| x.get("__RowId").and_then(Node::as_str).unwrap_or("") < EVENT_NAME);
    arr.insert(at, r);
    y.write()
}

pub fn add_analyzed_row(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let arr: &mut Vec<Node> = y.root.as_arr_mut().ok_or(E::Format("extra darkness: AnalyzedEventInfo root is not an array"))?;
    if arr.iter().any(|r| r.get("__RowId").and_then(Node::as_str) == Some(EVENT_NAME)) {
        return Ok(raw.to_vec());
    }
    let mut r: Node = arr
        .iter()
        .find(|x| x.get("__RowId").and_then(Node::as_str) == Some(SETTING_TEMPLATE))
        .cloned()
        .ok_or(E::Format("extra darkness: AnalyzedEventInfo lacks Field_TunnelTooSmall"))?;
    r.set("__RowId", Node::Str(EVENT_NAME.to_string()));
    let at: usize = arr.partition_point(|x| x.get("__RowId").and_then(Node::as_str).unwrap_or("") < EVENT_NAME);
    arr.insert(at, r);
    y.write()
}

pub fn stage(rf: &mut Romfs, have: Have) -> Res<Vec<Out>> {
    let tpl_zs: Vec<u8> = read_src(rf, have, TEMPLATE_FLOW)?;
    let tpl_dict: Option<u32> = dict_id(&tpl_zs);
    let tpl_raw: Vec<u8> = rf.zs.decompress(&tpl_zs)?;
    let flow_raw: Vec<u8> = build_flow(&tpl_raw)?;
    let flow_len: usize = flow_raw.len();
    let flow_z: Vec<u8> = zs::compress_raw(&flow_raw, tpl_dict)?;
    let outs: Vec<Out> = vec![
        Out {
            path: format!("Event/EventFlow/{EVENT_NAME}.bfevfl.zs"),
            old: 0,
            new: flow_len,
            z: flow_z,
        },
        edit_zs(rf, have, EVENT_TABLE, add_event_row)?,
        edit_zs(rf, have, ANALYZED_TABLE, add_analyzed_row)?,
    ];
    Ok(outs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn death_mountain_crater_is_open_sky() {
        assert!(has_open_sky("DeathMountainCrater_Child"));
        assert!(has_open_sky("DeathMountainCrater_Adult"));
    }

    #[test]
    fn clear_sky_flow_and_tables_stage_cleanly_on_romfs() {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            return;
        };
        let mut rf: Romfs = Romfs::open(std::path::Path::new(&root)).unwrap();
        let outs: Vec<Out> = stage(&mut rf, &|_| None).unwrap();
        assert_eq!(outs.len(), 3);
        assert_eq!(outs[0].path, format!("Event/EventFlow/{EVENT_NAME}.bfevfl.zs"));
        let raw: Vec<u8> = rf.zs.decompress(&outs[0].z).unwrap();
        let bf: Bf = Bf::parse(&raw).unwrap();
        assert_eq!(bf.name, EVENT_NAME);
        assert_eq!(bf.flows[0].actors.len(), 4);
        assert_eq!(bf.flows[0].events.len(), 5);
        assert!(has_open_sky("ZoraFountain_Child"));
        assert!(has_open_sky("HyruleField_Child"));
        assert!(!has_open_sky("BottomOfTheWell"));
        assert!(!has_open_sky("InsideTheDekuTree"));
        assert!(!has_open_sky("ZoraDomain_Child"));
        assert!(crate::dungeon_credit::sound(&bf.flows[0]).is_empty());
        let ev_raw: Vec<u8> = rf.zs.decompress(&outs[1].z).unwrap();
        let ev_byml: Byml = Byml::parse(&ev_raw).unwrap();
        assert!(ev_byml.root.as_arr().unwrap().iter().any(|r| r.get("__RowId").and_then(Node::as_str) == Some(EVENT_NAME)));
        let an_raw: Vec<u8> = rf.zs.decompress(&outs[2].z).unwrap();
        let an_byml: Byml = Byml::parse(&an_raw).unwrap();
        assert!(an_byml.root.as_arr().unwrap().iter().any(|r| r.get("__RowId").and_then(Node::as_str) == Some(EVENT_NAME)));
    }
}
