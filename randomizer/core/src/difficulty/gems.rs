use std::fs;
use std::path::PathBuf as PB;

use crate::ainb::build::{Spec, QUERY};
use crate::ainb::{audit, Ainb};
use crate::bfevfl::flow::NONE;
use crate::bfevfl::{Bf, Case, Cont, Entry as FlowEntry, Flow, Kind as Ev, Val};
use crate::byml::{Byml, Node};
use crate::cow_clone::rows::heap;
use crate::difficulty::ambush::{actor, euler, floats, fresh, link, list, text, vec3};
use crate::difficulty::gates::{id_for, kept, Shuffle, BOOL, CREATE, DELETE, GRAPH, INT, NAME, NODE, RESPAWN, STR};
pub use crate::difficulty::gems_door::{Door, Lock};
use crate::custom_enemies::leevers::{current, sized, Made};
use crate::difficulty::respawn;
use crate::difficulty::saved_flags;
use crate::bfevfl::idx16;
use crate::dungeon_credit::{action_slot, push, sound, unlisted_subs};
use crate::error::{Error as E, Res};
use crate::flow_locations::dict_id;
use crate::gerudo_card::{multi_node, rewire};
use crate::modpack::Pack;
use crate::murmur::murmur3_32;
use crate::pickup_pack::rows::{self, ACTOR_INFO, GAME_ACTOR_INFO, HEAP, ROW_ID};
use crate::pickup_pack::sizes::{file_size, pack_size, FILE_MARGIN};
use crate::pickup_pack::tag::{Table, TAG};
use crate::pickup_pack::PACK_DICT;
use crate::placement::hash_of;
use crate::progressive::{add_rows, ANALYZED_TABLE, SETTING_TABLE};
use crate::qol::Have;
use crate::romfs::Romfs;
use crate::rsizetable::{self, Rst};
use crate::sarc::{self, Entry};
use crate::silver_rooms::{self, ActiveRoom, CounterSpot, Mode, SilverRoom, SwitchSpot, Switches, Target};
use crate::staging::{Out, BANC_DICT};
use crate::start_state::query_slot;
use crate::zs;

pub const SETTING: &str = "timed_gem_rooms";
pub const NUM: u16 = 720;
pub const NOTE: &str = "Timed silver rupees: in each listed place a timed floor switch starts the puzzle. Stepping on it makes the silver rupees appear and shows a countdown. Collect them all before it runs out and the hidden chest appears and the switch stays down. If time runs out, the switch pops up, the rupees vanish and the countdown goes. Step on the switch again and all of them come back. A won room stays won: the mod adds a saved flag per room, set when the chest appears, so after a map change, a reload or a restart the switch is down and the chest is there (or open). Leaving the area by an exit or a warp song ends the attempt and its countdown. In the Bottom of the Well the reward is a door instead of a chest: the door from the Beamos room to the Like Like room stays locked from the Beamos room side until that room is won, then stays open. The Beamos room's other door is never locked. The Well room is left out when entrances are shuffled. The rupees are a copy of the silver rupee that respawns. Experimental.";
pub const SEED: &str = "ootrr timed gems 2";
pub const PREFIX: &str = "Gimmick_TimedGems_";
pub const TOKEN_BASE: &str = "Obj_RupeeToken_Silver";
pub const TOKEN: &str = "Obj_RupeeToken_Silver_Retry";
pub const NO_RESPAWN: &str = "?Component/ActorGameDataSetting/NoRespawn.game__component__ActorGameDataSetting.bgyml";
pub const ALWAYS_RESPAWN: &str = "?Component/ActorGameDataSetting/AlwaysRespawn.game__component__ActorGameDataSetting.bgyml";
pub const COUNTER_BASE: &str = "Obj_silverRupeeCounter";
pub const COUNTER: &str = "Obj_silverRupeeCounter_Quick";
pub const COUNTER_TABLE: &str = "GameParameter/GameParameterTable";
pub const COUNTER_TABLE_KIND: &str = "engine__actor__GameParameterTable";
pub const COUNTER_TABLE_KEY: &str = "GameParameterTableRef";
pub const PACE: &str = "TokenCounter";
pub const PACE_KIND: &str = "game__object__TokenCounter";
pub const PACE_FRAMES: [(&str, f32); 4] = [("FirstTimeOffsetFrame", 0.0), ("FirstTimeStartOffsetFrame", 1.0), ("StartOffsetFrame", 1.0), ("TokenOffsetFrame", 2.0)];
pub const COUNTER_HOLDS: usize = 5;
pub const COUNTER_NODE: &str = "ActorLogicRupeeCounter";
pub const SWITCH: &str = "Obj_StepSwitch_A_02";
pub const SWITCH_NODE: &str = "ActorLogicBootUpAndForceTrunOffControlActor";
pub const CHEST_NODE: &str = "ActorLogicTreasureBox";
pub const NO_BAKE: &str = "_NoBake";
pub const REQUEST: &str = "EventRequestActor";
pub const REQUEST_NODE: &str = "ActorLogicEventRequestActor";
pub const REQUEST_KEY: &str = "RequestEventName";
pub const ANCHOR: &str = "DestinationAnchor";
pub const APPEAR_EVENT: &str = "TreasureBoxAppear_Magic";
pub const APPEAR_SPOT: &str = "TBox";
pub const APPEAR_VIEW: &str = "Point1";
pub const VIEW_AHEAD: f32 = 2.75;
pub const VIEW_UP: f32 = 0.5;
pub const VIEW_PITCH: f32 = -0.1745;
pub const TIMER_FLOW: &str = "Event/EventFlow/ShadowTemple_SilverToken.bfevfl.zs";
pub const TIMER_CHART: &str = "Work/Event/EventFlow/ShadowTemple_SilverToken.evfc";
pub const TIMER_TEMPLATE: &str = "Dm_SY_BancChangeArrive_HyruleField";
pub const STOP_ROW: &str = "OOTRR_TimedGems_Stop";
pub const ANALYZED_TEMPLATE: &str = "Dm_SY_BancChangeArrive";
pub const CHALLENGE: &str = "ChallengeSystemActor";
pub const TIMER_SET: &str = "EventTriggerMiniGameTimerSetting";
pub const TIMER_SHOW: &str = "EventTriggerShowTimerUI";
pub const TIMER_START: &str = "EventTriggerMiniGameTimerStart";
pub const TIMER_STOP: &str = "EventTriggerMiniGameTimerStop";
pub const TIMER_HIDE: &str = "EventTriggerUnshowTimerUI";
pub const PANEL: &str = "Obj_WireMesh_A_01";
pub const CLEAR_FRAMES: f32 = 300.0;
pub const LATCH: &str = "OperateORFixInputTrue";
pub const AND: &str = "OperateAND";
pub const PULSE: &str = "OperateANDPulse";
pub const OR: &str = "OperateOR";
pub const CLOCK_KEY: &str = "CountTime";
pub const PANEL_WIDTH: f32 = 2.2;
pub const PANEL_HALF: f32 = 1.1;
pub const ROWS: usize = 2;
pub const FPS: f32 = 60.0;
pub const F32: usize = 2;
pub const DELAY: &str = "HoldGeneralDelayBool";
pub const REVEAL: f32 = 1.0;
pub const SETTLE: f32 = 30.0;
pub const REVIVE: f32 = 6.0;
pub const FEWEST: usize = 1;
pub const LEAST: f32 = 10.0;
pub const MOST: f32 = 300.0;
pub const ROOM_KEY: &str = "DefaultDungeonRoomIndex";
pub const ON: i16 = 3;
pub const OFF: u16 = 2;
pub const EVENT_BOOL: i16 = 1;
pub const KOKIRI_SWORD_CHEST: u64 = 16757992849254467386;
pub const DEATH_KEY: &str = "DeathRef";
pub const DEATH_BASE: &str = "Component/DeathParam/DropItem.game__component__DeathParam.bgyml";
pub const DEATH_OWN: &str = "Component/DeathParam/Obj_RupeeToken_Silver_Retry.game__component__DeathParam.bgyml";
pub const DEATH_TABLE_BASE: &str = "DropItem";
pub const PROCEDURES: &str = "DeathProcedures";
pub const RETRY_CELLS: [&str; 2] = ["PickedUp", "LifeDepleted"];
pub const CELL_COST: u64 = 256;
pub const OPENED: &str = "IsTreasureBoxOpen.";
pub const MADE: f32 = 2.0;
pub const COUNT_FROM: f32 = 3.0;
pub const GAME_BOOL: &str = "HoldGameDataGetBoolSimple";
pub const HIDE_DEPTH: f32 = 4.0;
pub const LEDGE_DEPTH: f32 = 0.3;
pub const HIDDEN_SCALE: f32 = 0.05;
pub const FAR_DEPTH: f32 = 50.0;
pub const SAVED_KIND: &str = "Gems";
pub const CLEAR_ROW: &str = "OOTRR_TimedGems_Clear";
pub const LEAVE_ROW: &str = "OOTRR_TimedGems_Leave";
pub const COUNTING: &str = "EventQueryMiniGameTimerIsCounting";
pub const TIME_OVER: &str = "EventQueryMiniGameTimeOver";
pub const BOOT: f32 = 60.0;
pub const TIDY: f32 = 120.0;
pub const EXIT_ACTOR: &str = "FieldAndDungeonEntranceEventRequestActor";
pub const EXIT_KEY: &str = "FirstEventName";
pub const EXIT_EVENT: &str = "Dm_SY_BancChangeGo";
pub const EXIT_FLOW: &str = "Dm_SY_BancChangeGo";
pub const EXIT_ENTRY: &str = "EntryPoint0";
pub const EXIT_ARGS: [&str; 5] = ["NextBanc", "NextStartPos", "BootEventName", "IsCheckAir", "NextStartPosAir"];
pub const LEAVE_ANALYZED: &str = "Dm_SY_BancChangeGo_RunningRace_02";
pub const SUB_LIST: &str = "SubFlowList";
pub const WARP_FLOW: &str = "Event/EventFlow/SubEvent_GetSwordBigGoron.bfevfl.zs";
pub const WARP_ENTRY: &str = "SubEvent_TimerCheck_Warp";
pub const RACE_STEP: &str = "SubEvent_RunningRace_IsTimerCountingStep";
pub const BOOL_EXP: &str = "EventQueryIsGameDataBoolExp";
pub const DATA_ACTOR: &str = "GameDataActor";
pub const TIMER_FREE: [&str; 1] = ["KokiriForest_Child"];
pub const WELL: &str = "BottomOfTheWell";
pub const CHILD_ONLY: [&str; 1] = [WELL];
pub const WELL_DOOR: u64 = 7911116756657126665;
pub const MODULE_END: &str = ".logic.module.ain";
pub const EXITS: [(&str, &str); 2] = [(EXIT_EVENT, EXIT_ENTRY), ("Dm_SY_BancChangeGo_KakarikoVillage", "Dm_SY_BancChangeGo_KakarikoVillage")];
pub const BARRIER: &str = "Obj_EnemyCounter_Gems";
pub const BARRIER_BASE: &str = crate::difficulty::gates::BARRIER;
pub const BARRIER_INFO_BASE: &str = "Obj_EnemyCounter_A_01";
pub const BARRIER_AI_BASE: &str = "AI/AIInfo/Obj_EnemyCounter_A_01.engine__actor__AIInfo.bgyml";
pub const BARRIER_AI_OWN: &str = "AI/AIInfo/Obj_EnemyCounter_Gems.engine__actor__AIInfo.bgyml";
pub const BARRIER_ROOT_BASE: &str = "AI/Obj_EnemyCounter_A_01.root.ainb";
pub const BARRIER_ROOT_OWN: &str = "AI/Obj_EnemyCounter_Gems.root.ainb";
pub const BARRIER_AIN_DIR: &str = "Work/AI/Root/";
pub const BARRIER_DELETE_CHILD: &str = "OneShotGenericDeleteThisActor";
pub const BARRIER_DEBUG_QUERY: &str = "QueryActorIsDebugCreate";
pub const BARRIER_BOOL_TYPE: u16 = 7;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Guard {
    None,
    Cage { at: [f32; 3], half: f32 },
    Wall { a: [f32; 3], b: [f32; 3] },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Reward {
    Chest,
    Door(Door),
    Barrier(Vec<([f32; 3], f32)>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    pub id: u64,
    pub name: String,
    pub map: String,
    pub switch: [f32; 3],
    pub switch_rotate: [f32; 3],
    pub gems: Vec<[f32; 3]>,
    pub spare: Vec<[f32; 3]>,
    pub counter: [f32; 3],
    pub seconds: f32,
    pub guard: Guard,
    pub chest: Option<u64>,
    pub room: Option<i32>,
    pub reward: Reward,
    pub hide: f32,
    pub shrink: f32,
    pub unshuffled: bool,
    pub timed: bool,
}

pub const SHIPPED: Switches = Switches { shuffle: false, timed: true, untimed: false };

pub fn rooms(sw: Switches) -> Res<Vec<ActiveRoom>> {
    let all: Vec<SilverRoom> = silver_rooms::load_rooms()?;
    Ok(silver_rooms::rooms_for(sw, &all).into_iter().filter(|a| a.mode == Mode::Timed || a.mode == Mode::Untimed).collect())
}

pub fn wanted(rooms: &[ActiveRoom], entrances: Shuffle) -> Vec<&SilverRoom> {
    rooms.iter().filter(|a| a.mode == Mode::Timed && (!a.room.needs_unshuffled_entrances || entrances == Shuffle::Off)).map(|a| &a.room).collect()
}

pub fn untimed(rooms: &[ActiveRoom]) -> Vec<&SilverRoom> {
    rooms.iter().filter(|a| a.mode == Mode::Untimed).map(|a| &a.room).collect()
}

fn actors_of(y: &Byml) -> &[Node] {
    y.root.get("Actors").and_then(|a| a.as_arr()).unwrap_or(&[])
}

fn spot_of(ys: &Byml, yd: &Byml, h: u64, what: &str) -> Res<([f32; 3], f32)> {
    let n: &Node = actors_of(ys).iter().chain(actors_of(yd).iter()).find(|a| hash_of(a) == Some(h)).ok_or_else(|| E::Msg(format!("timed gems: the {what} {h} is in neither map file")))?;
    let at: [f32; 3] = vec3(n, "Translate").ok_or_else(|| E::Msg(format!("timed gems: the {what} {h} has no position")))?;
    let rot: [f32; 3] = vec3(n, "Rotate").unwrap_or([0.0; 3]);
    Ok((at, rot[1]))
}

fn refs_of(g: &Node) -> Vec<(String, u64)> {
    g.get("References").and_then(|r| r.as_arr()).unwrap_or(&[]).iter().filter_map(|x| match x.get("Reference") {
        Some(Node::U64(v)) => Some((text(x, "Id").to_string(), *v)),
        _ => None,
    }).collect()
}

pub fn module_of(ys: &Byml, gate_id: &str, shutter: u64) -> Res<(String, String)> {
    let stem: &str = gate_id.rsplit('/').next().unwrap_or(gate_id);
    let end: String = format!("/{stem}{MODULE_END}");
    let groups: &[Node] = ys.root.get("AiGroups").and_then(|a| a.as_arr()).unwrap_or(&[]);
    let hits: Vec<(String, String)> = groups.iter().filter(|g| text(g, "Logic").ends_with(&end)).filter_map(|g| refs_of(g).into_iter().find(|(_, h)| *h == shutter).map(|(id, _)| (text(g, "Logic").to_string(), id))).collect();
    match hits.as_slice() {
        [one] => Ok(one.clone()),
        _ => Err(E::Msg(format!("timed gems: gate {gate_id}: {} room modules named {stem} hold the shutter {shutter}, not 1", hits.len()))),
    }
}

fn centroid(ps: &[[f32; 3]]) -> [f32; 3] {
    let n: f32 = ps.len().max(1) as f32;
    let s: [f32; 3] = ps.iter().fold([0.0; 3], |a, p| [a[0] + p[0], a[1] + p[1], a[2] + p[2]]);
    [s[0] / n, s[1] / n, s[2] / n]
}

pub fn room_of(r: &SilverRoom, ys: &Byml, yd: &Byml, graph: &mut dyn FnMut(&str) -> Res<Vec<u8>>) -> Res<Room> {
    let gems: Vec<[f32; 3]> = r.spots.to_vec();
    let (chest, reward, hide, at, facing, counter): (Option<u64>, Reward, f32, [f32; 3], f32, CounterSpot) = match &r.target {
        Target::Chest { chest_hash } => {
            let (at, yaw): ([f32; 3], f32) = spot_of(ys, yd, *chest_hash, "chest")?;
            (Some(*chest_hash), Reward::Chest, LEDGE_DEPTH, at, yaw, r.counter.unwrap_or(CounterSpot { pos: at, scale: HIDDEN_SCALE }))
        }
        Target::Gate { gate_id, shutter_hash: Some(h), lock: Some(l) } => {
            let lock: Lock = Lock::from_input(l).ok_or_else(|| E::Msg(format!("timed gems: room {} names the lock {l}", r.key)))?;
            let (at, yaw): ([f32; 3], f32) = spot_of(ys, yd, *h, "shutter")?;
            let (module, reference): (String, String) = module_of(ys, gate_id, *h)?;
            let path: String = crate::difficulty::gems_door::graph_of(&module).ok_or_else(|| E::Msg(format!("timed gems: {module} is not a room module")))?;
            let a: Ainb = Ainb::parse(&graph(&path)?)?;
            let instance: String = crate::difficulty::gems_door::instance_in(&a, &reference)?;
            let door: Door = Door { shutter: *h, module, instance, lock, yaw: lock.facing(yaw) };
            (None, Reward::Door(door), HIDE_DEPTH, at, lock.facing(yaw), r.counter.unwrap_or(CounterSpot { pos: centroid(&gems), scale: 1.0 }))
        }
        Target::Gate { gate_id, shutter_hash: Some(_), lock: None } | Target::Gate { gate_id, shutter_hash: None, lock: Some(_) } => {
            return Err(E::Msg(format!("timed gems: room {} mixes a shutter_hash and a missing lock on gate {gate_id}", r.key)));
        }
        Target::Gate { gate_id, shutter_hash: None, lock: None } => {
            let ed: &crate::enemy_rando::data::Data = crate::enemy_rando::data::data()?;
            let dg: &crate::enemy_rando::data::Gate = ed.gates.get(gate_id).ok_or_else(|| E::Msg(format!("timed gems: room {} names unknown gate {gate_id}", r.key)))?;
            if !silver_rooms::gate_matches_map(gate_id, &dg.map, dg.barrier.as_ref().map(|b| b.map.as_str()), &r.map) {
                return Err(E::Msg(format!("timed gems: room {} in {} cannot target gate {gate_id} on {}", r.key, r.map, dg.map)));
            }
            let b: &crate::enemy_rando::data::Barrier = dg.barrier.as_ref().ok_or_else(|| E::Msg(format!("timed gems: room {} gate {gate_id} has no barrier", r.key)))?;
            if b.walls.is_empty() {
                return Err(E::Msg(format!("timed gems: room {} gate {gate_id} has no barrier walls", r.key)));
            }
            let f3 = |p: [f64; 3]| -> [f32; 3] { [p[0] as f32, p[1] as f32, p[2] as f32] };
            let guard_spot: Option<[f32; 3]> = gate_id
                .strip_prefix("extra/gate_")
                .and_then(|s| s.parse::<u8>().ok())
                .and_then(|n| ed.placement(&format!("extra/gate/{n:02}/0")))
                .map(|p| f3(p.pos));
            let ref_spot: [f32; 3] = b
                .spot
                .or(guard_spot)
                .or_else(|| b.zone.as_ref().map(|z| f3(z.center)))
                .unwrap_or(gems[0]);
            let sink: f32 = b.sink as f32;
            let mut pieces: Vec<([f32; 3], f32)> = Vec::new();
            for (wa, wb) in &b.walls {
                let (pa, pb): ([f32; 3], [f32; 3]) = (f3(*wa), f3(*wb));
                let yaw: f32 = crate::difficulty::gates::wall_yaw(pa, pb, ref_spot);
                for pos in crate::difficulty::gates::wall_pieces(pa, pb, sink) {
                    pieces.push((pos, yaw));
                }
            }
            let (fa, fb): ([f32; 3], [f32; 3]) = (f3(b.walls[0].0), f3(b.walls[0].1));
            let at: [f32; 3] = [(fa[0] + fb[0]) * 0.5, (fa[1] + fb[1]) * 0.5, (fa[2] + fb[2]) * 0.5];
            let facing: f32 = crate::difficulty::gates::wall_yaw(fa, fb, ref_spot);
            let counter: CounterSpot = r.counter.unwrap_or(CounterSpot { pos: centroid(&gems), scale: 1.0 });
            (None, Reward::Barrier(pieces), HIDE_DEPTH, at, facing, counter)
        }
    };
    let sw: SwitchSpot = silver_rooms::switch_for(r, at, facing).unwrap_or_else(|| silver_rooms::default_switch(at, facing));
    Ok(Room {
        id: r.id,
        name: r.label.clone(),
        map: r.map.clone(),
        switch: sw.pos,
        switch_rotate: [0.0, sw.yaw, 0.0],
        gems,
        spare: Vec::new(),
        counter: counter.pos,
        seconds: r.seconds,
        guard: Guard::None,
        chest,
        room: r.room,
        reward,
        hide,
        shrink: counter.scale,
        unshuffled: r.needs_unshuffled_entrances,
        timed: r.timed,
    })
}

pub fn resolve(rf: &mut Romfs, have: Have, rooms: &[&SilverRoom]) -> Res<Vec<Room>> {
    let mut out: Vec<Room> = Vec::new();
    for r in rooms {
        let s: Loaded = load(rf, have, &file_of(&r.map, "Static"))?;
        let d: Loaded = load(rf, have, &file_of(&r.map, "Dynamic"))?;
        let mut graph = |p: &str| -> Res<Vec<u8>> { source(rf, have, p) };
        out.push(room_of(r, &s.y, &d.y, &mut graph)?);
    }
    Ok(out)
}

pub fn shipped(rf: &mut Romfs, have: Have) -> Res<Vec<Room>> {
    let all: Vec<ActiveRoom> = rooms(SHIPPED)?;
    resolve(rf, have, &wanted(&all, Shuffle::Off))
}

pub fn marks(r: &Room, all: bool) -> Vec<[f32; 3]> {
    let mut v: Vec<[f32; 3]> = r.gems.clone();
    if all {
        v.extend_from_slice(&r.spare);
    }
    v
}

pub fn file_of(map: &str, kind: &str) -> String {
    let dir: &str = map.split('_').next().unwrap_or(map);
    format!("Banc/{dir}/{map}_{kind}.bcett.byml.zs")
}

pub fn file(r: &Room, kind: &str) -> String {
    file_of(&r.map, kind)
}

pub fn seconds(r: &Room) -> f32 {
    r.seconds.clamp(LEAST, MOST)
}

pub fn frames(r: &Room) -> i32 {
    (seconds(r) * FPS).round() as i32
}

pub fn start_row(r: &Room) -> String {
    format!("OOTRR_TimedGems_Start_{}", frames(r))
}

pub fn no_bake(g: &str) -> String {
    if g.ends_with(NO_BAKE) { g.to_string() } else { format!("{g}{NO_BAKE}") }
}

pub fn yaw_of(a: [f32; 3], b: [f32; 3]) -> f32 {
    (-(b[2] - a[2])).atan2(b[0] - a[0])
}

pub fn wall_panels(a: [f32; 3], b: [f32; 3]) -> Vec<([f32; 3], f32)> {
    let len: f32 = ((b[0] - a[0]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
    let n: usize = ((len / PANEL_WIDTH).ceil() as usize).max(1);
    let yaw: f32 = yaw_of(a, b);
    let floor: f32 = a[1].min(b[1]);
    let mut out: Vec<([f32; 3], f32)> = Vec::new();
    for row in 0..ROWS {
        let y: f32 = floor + PANEL_HALF + row as f32 * 2.0 * PANEL_HALF;
        for i in 0..n {
            let t: f32 = (i as f32 + 0.5) / n as f32;
            out.push(([a[0] + (b[0] - a[0]) * t, y, a[2] + (b[2] - a[2]) * t], yaw));
        }
    }
    out
}

pub fn corners(at: [f32; 3], half: f32) -> [[f32; 3]; 4] {
    [[at[0] - half, at[1], at[2] - half], [at[0] + half, at[1], at[2] - half], [at[0] + half, at[1], at[2] + half], [at[0] - half, at[1], at[2] + half]]
}

pub fn panels(g: &Guard) -> Vec<([f32; 3], f32)> {
    match g {
        Guard::None => Vec::new(),
        Guard::Wall { a, b } => wall_panels(*a, *b),
        Guard::Cage { at, half } => {
            let c: [[f32; 3]; 4] = corners(*at, *half);
            (0..4).flat_map(|i| wall_panels(c[i], c[(i + 1) % 4])).collect()
        }
    }
}

pub fn depth(r: &Room) -> f32 {
    r.hide
}

pub fn shrink(r: &Room) -> f32 {
    r.shrink
}

pub fn hidden(r: &Room, chest_at: Option<[f32; 3]>, d: f32) -> [f32; 3] {
    match chest_at {
        Some(c) => [c[0], c[1] - d, c[2]],
        None => {
            let low: f32 = r.gems.iter().chain(r.spare.iter()).map(|g| g[1]).fold(r.switch[1].min(r.counter[1]), f32::min);
            [r.counter[0], low - FAR_DEPTH.max(d), r.counter[2]]
        }
    }
}

pub fn gate_of(r: &Room, chest_at: Option<[f32; 3]>, d: f32) -> ([f32; 3], f32) {
    match &r.reward {
        Reward::Door(g) => (r.counter, g.yaw),
        Reward::Barrier(pieces) => (r.counter, pieces.first().map_or(0.0, |p| p.1)),
        Reward::Chest => {
            let at: [f32; 3] = hidden(r, chest_at, d);
            (at, yaw_of(at, r.switch) + std::f32::consts::FRAC_PI_2)
        }
    }
}

pub fn view_of(at: [f32; 3], yaw: f32) -> [f32; 3] {
    let (s, c): (f32, f32) = yaw.sin_cos();
    [at[0] + VIEW_AHEAD * s, at[1] + VIEW_UP, at[2] + VIEW_AHEAD * c]
}

pub fn active(r: &Room, entrances: Shuffle) -> bool {
    !r.unshuffled || entrances == Shuffle::Off
}

pub fn shuffle_note(sw: Switches, entrances: Shuffle) -> Res<Option<String>> {
    let all: Vec<ActiveRoom> = rooms(sw)?;
    let kept: Vec<&SilverRoom> = wanted(&all, entrances);
    let off: Vec<&str> = all.iter().filter(|a| a.mode == Mode::Timed && !kept.contains(&&a.room)).map(|a| a.room.label.as_str()).collect();
    if off.is_empty() {
        return Ok(None);
    }
    Ok(Some(format!("Timed silver rupees: with shuffled entrances an adult can reach a child-only dungeon with a trade countdown running, so these rooms are left out: {}.", off.join(", "))))
}

pub fn check(rooms: &[Room]) -> Res<()> {
    let mut seen: Vec<u64> = Vec::new();
    for r in rooms {
        if seen.contains(&r.id) {
            return Err(E::Msg(format!("timed gems: room {} is listed twice", r.id)));
        }
        seen.push(r.id);
        if r.timed && !(LEAST..=MOST).contains(&r.seconds) {
            return Err(E::Msg(format!("timed gems: room {} gives {} s, outside {LEAST} to {MOST}", r.id, r.seconds)));
        }
        if !(FEWEST..=COUNTER_HOLDS).contains(&r.gems.len()) {
            return Err(E::Msg(format!("timed gems: room {} has {} silver rupees, outside {FEWEST} to {COUNTER_HOLDS}, the most a counter holds", r.id, r.gems.len())));
        }
        if let Guard::Cage { half, .. } = r.guard {
            if half <= 0.0 {
                return Err(E::Msg(format!("timed gems: room {} has an empty cage", r.id)));
            }
        }
        if r.timed && !TIMER_FREE.contains(&r.map.as_str()) && !CHILD_ONLY.contains(&r.map.as_str()) {
            return Err(E::Msg(format!("timed gems: room {} is in {}, where the game's one minigame timer may already be running (a trade or race countdown). Only maps in TIMER_FREE or CHILD_ONLY take a room", r.id, r.map)));
        }
        if r.timed && CHILD_ONLY.contains(&r.map.as_str()) && !r.unshuffled {
            return Err(E::Msg(format!("timed gems: room {} is in the child-only {}, so it needs needs_unshuffled_entrances: with shuffled entrances an adult with a trade countdown can walk in", r.id, r.map)));
        }
        if let Reward::Door(d) = &r.reward {
            if r.chest.is_some() {
                return Err(E::Msg(format!("timed gems: room {} opens a door and also hides a chest. A room gates one or the other", r.id)));
            }
            if r.room.is_none() || crate::difficulty::gems_door::graph_of(&d.module).is_none() {
                return Err(E::Msg(format!("timed gems: door room {} needs its dungeon room and the door's room module", r.id)));
            }
        }
        if let Reward::Barrier(pieces) = &r.reward {
            if r.chest.is_some() {
                return Err(E::Msg(format!("timed gems: room {} opens a barrier and also hides a chest. A room gates one or the other", r.id)));
            }
            if pieces.is_empty() {
                return Err(E::Msg(format!("timed gems: room {} barrier has no wall pieces", r.id)));
            }
            let near = |p: &[f32; 3]| -> bool { pieces.iter().all(|(wp, yaw)| (p[0] - wp[0]) * yaw.sin() + (p[2] - wp[2]) * yaw.cos() > 0.0) };
            if !r.gems.iter().all(near) || (r.timed && !near(&r.switch)) {
                return Err(E::Msg(format!("timed gems: room {} places a spot or switch on the far side of its barrier", r.id)));
            }
        }
        if r.guard == Guard::None && r.chest.is_none() && r.reward == Reward::Chest {
            return Err(E::Msg(format!("timed gems: room {} guards nothing", r.id)));
        }
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub module: String,
    pub graph: String,
    pub switch: String,
    pub counter: String,
    pub gems: Vec<String>,
    pub panels: Vec<String>,
    pub barriers: Vec<String>,
    pub start: String,
    pub stop: String,
    pub chest: Option<(String, String, String, String)>,
    pub opened: Option<String>,
    pub saved: String,
    pub clear: String,
    pub timed: bool,
}

pub fn token_of(r: &Room) -> &'static str {
    if r.timed { TOKEN } else { TOKEN_BASE }
}

pub fn counter_of(r: &Room) -> &'static str {
    if r.timed { COUNTER } else { COUNTER_BASE }
}

pub fn names(r: &Room, chest_kind: Option<&str>, n: usize) -> Plan {
    let mut taken: Vec<String> = Vec::new();
    let mut take = |kind: &str, what: String| -> String {
        let id: String = id_for(kind, &format!("{SEED} room {} {what}", r.id), &taken);
        taken.push(id.clone());
        id
    };
    let switch: String = take(SWITCH, "switch".to_string());
    let counter: String = take(counter_of(r), "counter".to_string());
    let gems: Vec<String> = (0..n).map(|i| take(token_of(r), format!("gem {i}"))).collect();
    let panels: Vec<String> = (0..panels(&r.guard).len()).map(|i| take(PANEL, format!("panel {i}"))).collect();
    let barriers: Vec<String> = match &r.reward {
        Reward::Barrier(pieces) => (0..pieces.len()).map(|i| take(BARRIER, format!("barrier {i}"))).collect(),
        _ => Vec::new(),
    };
    let start: String = take(REQUEST, "timer start".to_string());
    let stop: String = take(REQUEST, "timer stop".to_string());
    let chest: Option<(String, String, String, String)> = chest_kind.map(|k| (take(k, "chest".to_string()), take(REQUEST, "appear".to_string()), take(ANCHOR, "appear spot".to_string()), take(ANCHOR, "appear view".to_string())));
    let clear: String = take(REQUEST, "timer clear".to_string());
    let tag: u32 = murmur3_32(format!("{SEED} room {} module", r.id).as_bytes(), 0) & 0xffff;
    let name: String = format!("{PREFIX}{:02}_{tag:04x}", r.id);
    let opened: Option<String> = r.chest.filter(|_| chest.is_some()).map(|h| format!("{OPENED}{h}"));
    let saved: String = saved_flags::name(SAVED_KIND, &r.map, r.id);
    Plan { module: format!("Logic/Module/{PREFIX}{:02}/{name}.logic.module.ain", r.id), graph: format!("Logic/{name}.logic.module.ainb"), switch, counter, gems, panels, barriers, start, stop, chest, opened, saved, clear, timed: r.timed }
}

fn reference(src: u64, dst: u64) -> Node {
    let mut l: Node = Node::Map(Vec::new());
    l.set("Dst", Node::U64(dst));
    l.set("Gyaml", Node::Str("Reference".to_string()));
    l.set("Name", Node::Str("Reference".to_string()));
    l.set("Src", Node::U64(src));
    l
}

fn dynamic(r: &Room, extra: Vec<(String, Node)>) -> Option<Node> {
    let mut d: Vec<(String, Node)> = extra;
    if let Some(i) = r.room {
        d.push((ROOM_KEY.to_string(), Node::I32(i)));
    }
    if d.is_empty() { None } else { Some(Node::Map(d)) }
}

fn in_room(n: &mut Node, r: &Room) {
    if let Some(d) = dynamic(r, Vec::new()) {
        n.set("Dynamic", d);
    }
}

fn request(h: u64, at: [f32; 3], event: &str, r: &Room) -> Node {
    let mut n: Node = actor(REQUEST, h, at, euler(0.0, 0.0));
    if let Some(d) = dynamic(r, vec![(REQUEST_KEY.to_string(), Node::Str(event.to_string()))]) {
        n.set("Dynamic", d);
    }
    n
}

fn anchor(h: u64, at: [f32; 3], rot: [f32; 3], name: &str) -> Node {
    let mut n: Node = actor(ANCHOR, h, at, rot);
    n.set("Name", Node::Str(name.to_string()));
    n
}

pub fn take_chest(ys: &mut Byml, yd: &mut Byml, h: u64) -> Res<bool> {
    let moved: bool = match list(ys, "Actors")?.iter().position(|a| hash_of(a) == Some(h)) {
        Some(_) => false,
        None => {
            let acts: &mut Vec<Node> = list(yd, "Actors")?;
            let i: usize = acts.iter().position(|a| hash_of(a) == Some(h)).ok_or_else(|| E::Msg(format!("timed gems: chest {h} is in neither map file")))?;
            let n: Node = acts.remove(i);
            list(ys, "Actors")?.push(n);
            true
        }
    };
    let n: &mut Node = list(ys, "Actors")?.iter_mut().find(|a| hash_of(a) == Some(h)).ok_or(E::Format("timed gems: the chest vanished"))?;
    let g: String = no_bake(text(n, "Gyaml"));
    n.set("Gyaml", Node::Str(g));
    Ok(moved)
}

pub fn place(ys: &mut Byml, yd: &mut Byml, raws: &[&[u8]], r: &Room, linked: bool, all: bool) -> Res<(Plan, bool)> {
    let gs: Vec<[f32; 3]> = marks(r, all);
    let moved: bool = match r.chest {
        Some(h) => take_chest(ys, yd, h)?,
        None => false,
    };
    let chest: Option<Node> = r.chest.and_then(|h| list(ys, "Actors").ok()?.iter().find(|a| hash_of(a) == Some(h)).cloned());
    let chest_kind: Option<String> = chest.as_ref().map(|n| text(n, "Gyaml").to_string());
    let plan: Plan = names(r, chest_kind.as_deref(), gs.len());
    let mut used: Vec<u64> = list(ys, "Actors")?.iter().filter_map(hash_of).collect();
    used.extend(list(yd, "Actors")?.iter().filter_map(hash_of));
    let mut next = |what: String| -> u64 {
        let mut h: u64 = fresh(raws, &format!("{SEED} room {} {what} hash", r.id));
        while used.contains(&h) {
            h = h.wrapping_add(1);
        }
        used.push(h);
        h
    };
    let switch_h: Option<u64> = if r.timed { Some(next("switch".to_string())) } else { None };
    let counter_h: u64 = next("counter".to_string());
    let gem_hs: Vec<u64> = (0..gs.len()).map(|i| next(format!("gem {i}"))).collect();
    let spots: Vec<([f32; 3], f32)> = panels(&r.guard);
    let panel_hs: Vec<u64> = (0..spots.len()).map(|i| next(format!("panel {i}"))).collect();
    let barrier_spots: &[([f32; 3], f32)] = match &r.reward {
        Reward::Barrier(pieces) => pieces.as_slice(),
        _ => &[],
    };
    let barrier_hs: Vec<u64> = (0..barrier_spots.len()).map(|i| next(format!("barrier {i}"))).collect();
    let timer_hs: Option<(u64, u64)> = if r.timed { Some((next("timer start".to_string()), next("timer stop".to_string()))) } else { None };
    let mut acts: Vec<Node> = Vec::new();
    if let Some(h) = switch_h {
        let mut sw: Node = actor(SWITCH, h, r.switch, r.switch_rotate);
        if let Some(d) = dynamic(r, vec![(CLOCK_KEY.to_string(), Node::F32(seconds(r)))]) {
            sw.set("Dynamic", d);
        }
        acts.push(sw);
    }
    let chest_at: Option<[f32; 3]> = chest.as_ref().and_then(|c| vec3(c, "Translate"));
    let (gate_at, towards): ([f32; 3], f32) = gate_of(r, chest_at, depth(r));
    let mut counter: Node = actor(counter_of(r), counter_h, gate_at, euler(0.0, towards));
    in_room(&mut counter, r);
    if r.reward == Reward::Chest && shrink(r) < 1.0 {
        counter.set("Scale", floats([shrink(r); 3]));
    }
    if linked {
        counter.set("Links", Node::Arr(gem_hs.iter().map(|h| reference(counter_h, *h)).collect()));
    }
    acts.push(counter);
    for (i, h) in gem_hs.iter().enumerate() {
        let mut g: Node = actor(token_of(r), *h, gs[i], euler(0.0, 0.0));
        in_room(&mut g, r);
        acts.push(g);
    }
    for (i, h) in panel_hs.iter().enumerate() {
        let (at, turned): ([f32; 3], f32) = spots[i];
        let mut p: Node = actor(PANEL, *h, at, euler(0.0, turned));
        in_room(&mut p, r);
        acts.push(p);
    }
    for (i, h) in barrier_hs.iter().enumerate() {
        let (at, turned): ([f32; 3], f32) = barrier_spots[i];
        let mut b: Node = actor(BARRIER, *h, at, euler(0.0, turned));
        in_room(&mut b, r);
        acts.push(b);
    }
    if let Some((start_h, stop_h)) = timer_hs {
        acts.push(request(start_h, r.switch, &start_row(r), r));
        acts.push(request(stop_h, r.switch, STOP_ROW, r));
    }
    let mut refs: Vec<Node> = Vec::new();
    if let Some(h) = switch_h {
        refs.push(link(&plan.switch, h));
    }
    refs.push(link(&plan.counter, counter_h));
    refs.extend(plan.gems.iter().zip(gem_hs.iter()).map(|(id, h)| link(id, *h)));
    refs.extend(plan.panels.iter().zip(panel_hs.iter()).map(|(id, h)| link(id, *h)));
    refs.extend(plan.barriers.iter().zip(barrier_hs.iter()).map(|(id, h)| link(id, *h)));
    let mut all: Vec<u64> = switch_h.into_iter().chain([counter_h]).collect();
    if let Some((start_h, stop_h)) = timer_hs {
        refs.push(link(&plan.start, start_h));
        refs.push(link(&plan.stop, stop_h));
        all.extend([start_h, stop_h]);
    }
    all.extend(gem_hs.iter().copied());
    all.extend(panel_hs.iter().copied());
    all.extend(barrier_hs.iter().copied());
    if let (Some((chest_id, appear_id, spot_id, view_id)), Some(h), Some(c)) = (&plan.chest, r.chest, &chest) {
        let at: [f32; 3] = vec3(c, "Translate").ok_or(E::Format("timed gems: the chest has no position"))?;
        let rot: [f32; 3] = vec3(c, "Rotate").unwrap_or([0.0; 3]);
        let appear_h: u64 = next("appear".to_string());
        let spot_h: u64 = next("appear spot".to_string());
        let view_h: u64 = next("appear view".to_string());
        let mut req: Node = request(appear_h, at, APPEAR_EVENT, r);
        req.set("Links", Node::Arr(vec![reference(appear_h, view_h), reference(appear_h, h), reference(appear_h, spot_h)]));
        acts.push(req);
        acts.push(anchor(spot_h, at, rot, APPEAR_SPOT));
        acts.push(anchor(view_h, view_of(at, rot[1]), [VIEW_PITCH, rot[1], 0.0], APPEAR_VIEW));
        refs.push(link(chest_id, h));
        refs.push(link(appear_id, appear_h));
        refs.push(link(spot_id, spot_h));
        refs.push(link(view_id, view_h));
        all.extend([h, appear_h, spot_h, view_h]);
    }
    if r.timed {
        let clear_h: u64 = next("timer clear".to_string());
        acts.push(request(clear_h, r.switch, CLEAR_ROW, r));
        refs.push(link(&plan.clear, clear_h));
        all.push(clear_h);
    }
    list(ys, "Actors")?.extend(acts);
    all.sort();
    for name in crate::difficulty::gates::SHARED {
        if ys.root.get(name).is_some() {
            list(ys, name)?.push(Node::Arr(all.iter().map(|h| Node::U64(*h)).collect()));
        }
    }
    let group: u64 = fresh(raws, &format!("{SEED} room {} group", r.id));
    let mut n: Node = Node::Map(Vec::new());
    n.set("Hash", Node::U64(group));
    n.set("Logic", Node::Str(plan.module.clone()));
    n.set("References", Node::Arr(refs));
    let gs: &mut Vec<Node> = list(ys, "AiGroups")?;
    let i: usize = gs.iter().position(|x| hash_of(x).is_some_and(|v| v > group)).unwrap_or(gs.len());
    gs.insert(i, n);
    Ok((plan, moved))
}

pub fn place_shuffled(ys: &mut Byml, yd: &mut Byml, raws: &[&[u8]], r: &Room) -> Res<(Plan, bool)> {
    let mut used: Vec<u64> = list(ys, "Actors")?.iter().filter_map(hash_of).collect();
    used.extend(list(yd, "Actors")?.iter().filter_map(hash_of));
    let mut next = |what: &str| -> u64 {
        let mut x: u64 = fresh(raws, &format!("{SEED} room {} {what} hash", r.id));
        while used.contains(&x) {
            x = x.wrapping_add(1);
        }
        used.push(x);
        x
    };
    let (plan, moved, refs, mut all): (Plan, bool, Vec<Node>, Vec<u64>) = match &r.reward {
        Reward::Door(_) => return Err(E::Msg(format!("silver rupees: shuffled room {} opens a door, only chests or barriers are shuffled", r.id))),
        Reward::Chest => {
            let h: u64 = r.chest.ok_or_else(|| E::Msg(format!("silver rupees: shuffled room {} opens no chest", r.id)))?;
            let moved: bool = take_chest(ys, yd, h)?;
            let c: Node = list(ys, "Actors")?.iter().find(|a| hash_of(a) == Some(h)).cloned().ok_or(E::Format("silver rupees: the chest vanished"))?;
            let kind: String = text(&c, "Gyaml").to_string();
            let plan: Plan = names(r, Some(&kind), 0);
            let (chest_id, appear_id, spot_id, view_id): (String, String, String, String) = plan.chest.clone().ok_or(E::Format("silver rupees: the plan has no chest"))?;
            let at: [f32; 3] = vec3(&c, "Translate").ok_or(E::Format("silver rupees: the chest has no position"))?;
            let rot: [f32; 3] = vec3(&c, "Rotate").unwrap_or([0.0; 3]);
            let appear_h: u64 = next("appear");
            let spot_h: u64 = next("appear spot");
            let view_h: u64 = next("appear view");
            let mut req: Node = request(appear_h, at, APPEAR_EVENT, r);
            req.set("Links", Node::Arr(vec![reference(appear_h, view_h), reference(appear_h, h), reference(appear_h, spot_h)]));
            let acts: Vec<Node> = vec![req, anchor(spot_h, at, rot, APPEAR_SPOT), anchor(view_h, view_of(at, rot[1]), [VIEW_PITCH, rot[1], 0.0], APPEAR_VIEW)];
            list(ys, "Actors")?.extend(acts);
            let refs: Vec<Node> = vec![link(&chest_id, h), link(&appear_id, appear_h), link(&spot_id, spot_h), link(&view_id, view_h)];
            (plan, moved, refs, vec![h, appear_h, spot_h, view_h])
        }
        Reward::Barrier(pieces) => {
            if pieces.is_empty() {
                return Err(E::Msg(format!("silver rupees: shuffled room {} barrier has no wall pieces", r.id)));
            }
            let plan: Plan = names(r, None, 0);
            let hs: Vec<u64> = (0..pieces.len()).map(|i| next(&format!("barrier {i}"))).collect();
            let mut acts: Vec<Node> = Vec::with_capacity(pieces.len());
            for (i, h) in hs.iter().enumerate() {
                let (pos, yaw): ([f32; 3], f32) = pieces[i];
                let mut b: Node = actor(BARRIER, *h, pos, euler(0.0, yaw));
                in_room(&mut b, r);
                acts.push(b);
            }
            list(ys, "Actors")?.extend(acts);
            let refs: Vec<Node> = plan.barriers.iter().zip(hs.iter()).map(|(id, h)| link(id, *h)).collect();
            (plan, false, refs, hs)
        }
    };
    all.sort();
    for name in crate::difficulty::gates::SHARED {
        if ys.root.get(name).is_some() {
            list(ys, name)?.push(Node::Arr(all.iter().map(|x| Node::U64(*x)).collect()));
        }
    }
    let group: u64 = fresh(raws, &format!("{SEED} room {} group", r.id));
    let mut n: Node = Node::Map(Vec::new());
    n.set("Hash", Node::U64(group));
    n.set("Logic", Node::Str(plan.module.clone()));
    n.set("References", Node::Arr(refs));
    let gs: &mut Vec<Node> = list(ys, "AiGroups")?;
    let i: usize = gs.iter().position(|x| hash_of(x).is_some_and(|v| v > group)).unwrap_or(gs.len());
    gs.insert(i, n);
    Ok((plan, moved))
}

fn bytes(v: u32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

fn src<'a>(s: Spec<'a>, name: &'a str, from: Option<(usize, i16)>, idle: u32) -> Spec<'a> {
    match from {
        Some((at, out)) => s.linked(BOOL, name, at, out),
        None => s.idle(BOOL, name, bytes(idle)),
    }
}

fn simple(a: &mut Ainb, id: &str, create: Option<(usize, i16)>, delete: Option<(usize, i16)>, respawn: Option<(usize, i16)>) -> Res<usize> {
    let n: Vec<u8> = bytes(a.pool.add(id));
    let seed: String = format!("{SEED} {id}");
    let mut s: Spec = Spec::node(NODE, &seed).prop(STR, NAME, n);
    s = src(s, CREATE, create, 1);
    s = src(s, DELETE, delete, 0);
    s = src(s, RESPAWN, respawn, 0);
    s = if delete.is_some() { s.out(BOOL, "Dead") } else { s.spare(BOOL, "Dead") };
    s = s.spare(BOOL, "Logic_Alive");
    s.role = QUERY;
    a.add_node(&s)
}

fn requester(a: &mut Ainb, id: &str, trigger: (usize, i16), read: bool) -> Res<usize> {
    let n: Vec<u8> = bytes(a.pool.add(id));
    let seed: String = format!("{SEED} {id} request");
    let mut s: Spec = Spec::node(REQUEST_NODE, &seed)
        .prop(STR, NAME, n)
        .linked(BOOL, "EventRequestTrigger", trigger.0, trigger.1)
        .idle(BOOL, CREATE, bytes(1))
        .idle(BOOL, DELETE, bytes(0))
        .idle(BOOL, RESPAWN, bytes(0))
        .spare(BOOL, "Dead");
    s = if read { s.out(BOOL, "EventBool") } else { s.spare(BOOL, "EventBool") };
    s = s.spare(BOOL, "EventBoolEX1").spare(BOOL, "EventBoolEX2").spare(BOOL, "EventFinish").spare(BOOL, "Logic_Alive");
    s.role = QUERY;
    a.add_node(&s)
}

fn delay(a: &mut Ainb, seed: &str, from: usize, at: i16, frames: f32) -> Res<usize> {
    let mut s: Spec = Spec::node(DELAY, seed)
        .prop(BOOL, "NoEventPause", bytes(0))
        .idle(INT, "DelayBoolValue", bytes(1))
        .linked(BOOL, "Bool", from, at)
        .constant(F32, "Frame", frames.to_le_bytes().to_vec())
        .out(BOOL, "Bool");
    s.role = QUERY;
    a.add_node(&s)
}

pub fn flag(a: &mut Ainb, name: &str) -> Res<usize> {
    let mut s: Spec = Spec::node(GAME_BOOL, name).idle(INT, "GameDataArrayIndex", (-1i32).to_le_bytes().to_vec()).constant(STR, "GameDataNameBool", bytes(a.pool.add(name))).out(BOOL, "Bool");
    s.role = QUERY;
    a.add_node(&s)
}

pub fn one_input(a: &mut Ainb, name: &str, seed: &str, from: usize, at: i16) -> Res<usize> {
    let mut s: Spec = Spec::node(name, seed).linked(BOOL, "BoolMulti", from, at).idle(BOOL, "UpdateOnce", bytes(0)).out(BOOL, "False").out(BOOL, "True");
    s.role = QUERY;
    a.add_node(&s)
}

fn gone(a: &mut Ainb, area: &str, beaten: usize) -> Res<usize> {
    let (fresh, before): (usize, usize) = kept(a, area, beaten)?;
    let now: usize = multi_node(a, AND, &format!("{SEED} {area} beaten now"), &[(beaten, 0), (fresh, 1)])?;
    let late: usize = delay(a, &format!("{SEED} {area} cleared"), now, 1, CLEAR_FRAMES)?;
    multi_node(a, OR, &format!("{SEED} {area} gone"), &[(before, 1), (late, 0)])
}

fn wire_barriers(a: &mut Ainb, counter: &str, ids: &[String], before: usize, saved: (usize, u16), now: (usize, i16)) -> Res<()> {
    if saved.1 != 0 {
        return Err(E::Format("timed gems: a barrier room cannot share a chest flag"));
    }
    let gone: usize = gone(a, counter, saved.0)?;
    let zero: Vec<u8> = 0u32.to_le_bytes().to_vec();
    for id in ids {
        let n: Vec<u8> = a.pool.add(id).to_le_bytes().to_vec();
        let seed: String = format!("{SEED} {id}");
        let mut s: Spec = Spec::node(crate::difficulty::gates::COUNTER_NODE, &seed)
            .prop(STR, NAME, n)
            .constant(INT, "MaxNum", zero.clone())
            .linked(BOOL, crate::difficulty::gates::FINISH, now.0, now.1)
            .linked(BOOL, CREATE, before, 0)
            .linked(BOOL, DELETE, gone, 1)
            .idle(BOOL, RESPAWN, zero.clone())
            .spare(INT, "EnemyRemain")
            .spare(BOOL, "AllDestroyed")
            .spare(BOOL, "Dead")
            .spare(BOOL, "Logic_Alive");
        s.role = QUERY;
        a.add_node(&s)?;
    }
    Ok(())
}

pub fn wire(a: &mut Ainb, p: &Plan) -> Res<usize> {
    let mut ids: Vec<&String> = vec![&p.switch, &p.counter, &p.start, &p.stop, &p.clear];
    ids.extend(p.gems.iter());
    ids.extend(p.panels.iter());
    ids.extend(p.barriers.iter());
    if let Some((c, q, s, v)) = &p.chest {
        ids.extend([c, q, s, v]);
    }
    for id in ids {
        if (0..a.els.len()).any(|i| a.prop_str(i, NAME) == Some(id.as_str())) {
            return Err(E::Msg(format!("timed gems: the graph already has a node named {id}")));
        }
    }
    let before: usize = a.els.len();
    let prior: (usize, u16) = prior_of(a, p)?;
    let sw_name: Vec<u8> = bytes(a.pool.add(&p.switch));
    let seed_s: String = format!("{SEED} {} node", p.switch);
    let mut sw: Spec = Spec::node(SWITCH_NODE, &seed_s).prop(STR, NAME, sw_name);
    sw = sw.linked(BOOL, "BootUp", prior.0, prior.1 as i16);
    sw = sw
        .idle(BOOL, "ForceTrunOff", bytes(0))
        .idle(BOOL, CREATE, bytes(1))
        .idle(BOOL, DELETE, bytes(0))
        .idle(BOOL, RESPAWN, bytes(0))
        .spare(BOOL, "Dead")
        .spare(BOOL, "Logic_Alive")
        .out(BOOL, "OffState")
        .out(BOOL, "OnState");
    sw.role = QUERY;
    let sw_at: usize = a.add_node(&sw)?;
    let ever: usize = one_input(a, LATCH, &format!("{SEED} {} ever", p.switch), sw_at, ON)?;
    let made: usize = delay(a, &format!("{SEED} {} made", p.counter), sw_at, ON, MADE)?;
    let fresh: usize = one_input(a, PULSE, &format!("{SEED} {} fresh", p.counter), made, 0)?;
    let counting: usize = delay(a, &format!("{SEED} {} counting", p.counter), sw_at, ON, COUNT_FROM)?;
    let started: usize = delay(a, &format!("{SEED} {} reveal", p.counter), sw_at, ON, COUNT_FROM + REVEAL)?;
    let reveal: usize = one_input(a, OR, &format!("{SEED} {} unrevealed", p.counter), started, 0)?;
    let popped: usize = multi_node(a, AND, &format!("{SEED} {} popped", p.counter), &[(sw_at, OFF), (ever, 1)])?;
    let counter_name: Vec<u8> = bytes(a.pool.add(&p.counter));
    let seed_c: String = format!("{SEED} {} counter", p.counter);
    let mut c: Spec = Spec::node(COUNTER_NODE, &seed_c).prop(STR, NAME, counter_name).constant(BOOL, "Effect", bytes(0)).constant(BOOL, "FirstTime", bytes(0));
    c = c.linked(BOOL, CREATE, made, 0).linked(BOOL, DELETE, popped, 1).linked(BOOL, RESPAWN, fresh, 1);
    c = c.linked(BOOL, "Start", counting, 0).linked(BOOL, "TokenVisible", reveal, 0).idle(BOOL, "Vanish", bytes(0));
    c = c.spare(INT, "RupeeRemain").spare(BOOL, "AllGet").spare(BOOL, "Dead").spare(BOOL, "FirstGet").spare(BOOL, "Logic_Alive");
    c.role = QUERY;
    let counter_at: usize = a.add_node(&c)?;
    let revive: usize = delay(a, &format!("{SEED} {} revive", p.counter), sw_at, ON, REVIVE)?;
    let again: usize = one_input(a, PULSE, &format!("{SEED} {} again", p.counter), revive, 0)?;
    let settled: usize = delay(a, &format!("{SEED} {} settled", p.counter), sw_at, ON, SETTLE)?;
    let mut gem_at: Vec<usize> = Vec::new();
    for id in &p.gems {
        gem_at.push(simple(a, id, Some((sw_at, ON)), Some((popped, 1)), Some((again, 1)))?);
    }
    let mut all: Vec<(usize, u16)> = vec![(settled, 0)];
    all.extend(gem_at.iter().map(|&g| (g, 0)));
    let taken: usize = multi_node(a, AND, &format!("{SEED} {} taken", p.counter), &all)?;
    let won: usize = one_input(a, LATCH, &format!("{SEED} {} won", p.counter), taken, 1)?;
    let ends: Vec<(usize, u16)> = vec![(won, 1), prior];
    let finished: usize = multi_node(a, OR, &format!("{SEED} {} finished", p.counter), &ends)?;
    let live: usize = multi_node(a, AND, &format!("{SEED} {} live", p.counter), &[(sw_at, ON as u16), (finished, 0)])?;
    let reset: usize = multi_node(a, AND, &format!("{SEED} {} reset", p.counter), &[(sw_at, OFF), (finished, 0), (ever, 1)])?;
    let done: usize = multi_node(a, OR, &format!("{SEED} {} done", p.counter), &[(won, 1), (reset, 1)])?;
    let renew: usize = multi_node(a, AND, &format!("{SEED} {} renew", p.counter), &[(again, 1), (finished, 0)])?;
    let shown_gems: usize = multi_node(a, AND, &format!("{SEED} {} shown gems", p.counter), &[(sw_at, ON as u16), (finished, 0)])?;
    let create_name: u32 = a.pool.add(CREATE);
    let respawn_name: u32 = a.pool.add(RESPAWN);
    let born: usize = multi_node(a, AND, &format!("{SEED} {} born", p.counter), &[(made, 0), (finished, 0)])?;
    let cc: usize = a.find_in(counter_at, BOOL, CREATE).ok_or(E::Format("timed gems: the counter has no create input"))?;
    rewire(a, counter_at, cc, made as i16, create_name, born, 1)?;
    for &g in &gem_at {
        let gc: usize = a.find_in(g, BOOL, CREATE).ok_or(E::Format("timed gems: a rupee has no create input"))?;
        rewire(a, g, gc, sw_at as i16, create_name, shown_gems, 1)?;
        let gr: usize = a.find_in(g, BOOL, RESPAWN).ok_or(E::Format("timed gems: a rupee has no respawn input"))?;
        rewire(a, g, gr, again as i16, respawn_name, renew, 1)?;
    }
    let delete_name: u32 = a.pool.add(DELETE);
    let tidy: usize = delay(a, &format!("{SEED} {} tidy", p.counter), won, 1, TIDY)?;
    let gone: usize = multi_node(a, OR, &format!("{SEED} {} gone", p.counter), &[(popped, 1), (tidy, 0)])?;
    for &g in &gem_at {
        let gd: usize = a.find_in(g, BOOL, DELETE).ok_or(E::Format("timed gems: a rupee has no delete input"))?;
        rewire(a, g, gd, popped as i16, delete_name, gone, 1)?;
    }
    let g: usize = a.find_in(sw_at, BOOL, "BootUp").ok_or(E::Format("timed gems: the switch has no BootUp input"))?;
    let boot: u32 = a.pool.add("BootUp");
    rewire(a, sw_at, g, prior.0 as i16, boot, finished, 1)?;
    requester(a, &p.start, (live, 1), false)?;
    requester(a, &p.stop, (done, 1), false)?;
    let alive: usize = multi_node(a, OR, &format!("{SEED} {} alive", p.counter), &[(sw_at, OFF), (sw_at, ON as u16)])?;
    let boot: usize = delay(a, &format!("{SEED} {} boot", p.counter), alive, 1, BOOT)?;
    requester(a, &p.clear, (boot, 0), false)?;
    for id in &p.panels {
        simple(a, id, None, Some((finished, 1)), None)?;
    }
    let keep: (usize, i16) = reveal_chest(a, p, won, prior)?;
    saved_flags::logic_set(a, &p.saved, &format!("{SEED} {} save", p.counter), keep.0, keep.1)?;
    if !p.barriers.is_empty() {
        let unwon: usize = one_input(a, OR, &format!("{SEED} {} before", p.counter), prior.0, prior.1 as i16)?;
        wire_barriers(a, &p.counter, &p.barriers, unwon, prior, keep)?;
    }
    let bad: Vec<String> = audit(a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("the timed gem graph no longer checks out: {}", bad.join(", "))));
    }
    Ok(a.els.len() - before)
}

fn taken_ids<'a>(a: &Ainb, p: &'a Plan) -> Res<()> {
    let mut ids: Vec<&'a String> = vec![&p.counter];
    ids.extend(p.gems.iter());
    ids.extend(p.barriers.iter());
    if let Some((c, q, s, v)) = &p.chest {
        ids.extend([c, q, s, v]);
    }
    for id in ids {
        if (0..a.els.len()).any(|i| a.prop_str(i, NAME) == Some(id.as_str())) {
            return Err(E::Msg(format!("silver rupees: the graph already has a node named {id}")));
        }
    }
    Ok(())
}

fn prior_of(a: &mut Ainb, p: &Plan) -> Res<(usize, u16)> {
    let opened: Option<usize> = match &p.opened {
        Some(f) => Some(flag(a, f)?),
        None => None,
    };
    let saved: usize = saved_flags::logic_get(a, &p.saved, &format!("{SEED} {} saved", p.counter))?;
    Ok(match opened {
        Some(o) => (multi_node(a, OR, &format!("{SEED} {} prior", p.counter), &[(o, 0), (saved, 0)])?, 1),
        None => (saved, 0),
    })
}

pub fn wire_untimed(a: &mut Ainb, p: &Plan) -> Res<usize> {
    taken_ids(a, p)?;
    let before: usize = a.els.len();
    let prior: (usize, u16) = prior_of(a, p)?;
    let open: usize = one_input(a, OR, &format!("{SEED} {} unwon", p.counter), prior.0, prior.1 as i16)?;
    let alive: usize = multi_node(a, OR, &format!("{SEED} {} alive", p.counter), &[(open, 0), (open, 1)])?;
    let settled: usize = delay(a, &format!("{SEED} {} settled", p.counter), alive, 1, SETTLE)?;
    let counter_name: Vec<u8> = bytes(a.pool.add(&p.counter));
    let seed_c: String = format!("{SEED} {} counter", p.counter);
    let mut c: Spec = Spec::node(COUNTER_NODE, &seed_c).prop(STR, NAME, counter_name).constant(BOOL, "Effect", bytes(0)).constant(BOOL, "FirstTime", bytes(0));
    c = c.linked(BOOL, CREATE, open, 0).linked(BOOL, DELETE, open, 1).idle(BOOL, RESPAWN, bytes(0));
    c = c.idle(BOOL, "Start", bytes(1)).idle(BOOL, "TokenVisible", bytes(1)).idle(BOOL, "Vanish", bytes(0));
    c = c.spare(INT, "RupeeRemain").spare(BOOL, "AllGet").spare(BOOL, "Dead").spare(BOOL, "FirstGet").spare(BOOL, "Logic_Alive");
    c.role = QUERY;
    a.add_node(&c)?;
    let mut all: Vec<(usize, u16)> = vec![(settled, 0), (open, 0)];
    for id in &p.gems {
        all.push((simple(a, id, Some((open, 0)), Some((open, 1)), None)?, 0));
    }
    let taken: usize = multi_node(a, AND, &format!("{SEED} {} taken", p.counter), &all)?;
    let won: usize = one_input(a, LATCH, &format!("{SEED} {} won", p.counter), taken, 1)?;
    let keep: (usize, i16) = reveal_chest(a, p, won, prior)?;
    saved_flags::logic_set(a, &p.saved, &format!("{SEED} {} save", p.counter), keep.0, keep.1)?;
    if !p.barriers.is_empty() {
        wire_barriers(a, &p.counter, &p.barriers, open, prior, keep)?;
    }
    let bad: Vec<String> = audit(a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("the untimed silver rupee graph no longer checks out: {}", bad.join(", "))));
    }
    Ok(a.els.len() - before)
}

pub fn wire_shuffled(a: &mut Ainb, p: &Plan) -> Res<usize> {
    taken_ids(a, p)?;
    if p.opened.is_none() && p.barriers.is_empty() {
        return Err(E::Format("silver rupees: a shuffled room has no chest or barrier"));
    }
    let before: usize = a.els.len();
    let won: usize = saved_flags::logic_get(a, &p.saved, &format!("{SEED} {} saved", p.counter))?;
    let held: usize = one_input(a, OR, &format!("{SEED} {} held", p.counter), won, 0)?;
    let alive: usize = multi_node(a, OR, &format!("{SEED} {} alive", p.counter), &[(held, 0), (held, 1)])?;
    let settled: usize = delay(a, &format!("{SEED} {} settled", p.counter), alive, 1, SETTLE)?;
    let calm: usize = one_input(a, OR, &format!("{SEED} {} calm", p.counter), settled, 0)?;
    let early: usize = multi_node(a, AND, &format!("{SEED} {} early", p.counter), &[(won, 0), (calm, 0)])?;
    let at_load: usize = one_input(a, LATCH, &format!("{SEED} {} at load", p.counter), early, 1)?;
    let fire: usize = multi_node(a, AND, &format!("{SEED} {} fire", p.counter), &[(won, 0), (settled, 0), (at_load, 0)])?;
    if let Some(opened) = p.opened.as_deref() {
        let o: usize = flag(a, opened)?;
        let prior: usize = multi_node(a, OR, &format!("{SEED} {} prior", p.counter), &[(o, 0), (at_load, 1)])?;
        reveal_chest(a, p, fire, (prior, 1))?;
    }
    if !p.barriers.is_empty() {
        wire_barriers(a, &p.counter, &p.barriers, held, (won, 0), (fire, 1))?;
    }
    let bad: Vec<String> = audit(a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("the shuffled silver rupee graph no longer checks out: {}", bad.join(", "))));
    }
    Ok(a.els.len() - before)
}

pub fn stage_shuffled(rf: &mut Romfs, have: Have, rooms: &[SilverRoom]) -> Res<Vec<Out>> {
    if rooms.is_empty() {
        return Ok(Vec::new());
    }
    let picked: Vec<&SilverRoom> = rooms.iter().collect();
    let all: Vec<Room> = resolve(rf, have, &picked)?;
    let mut outs: Vec<Out> = Vec::new();
    let mut plans: Vec<Plan> = Vec::new();
    for map in maps_of(&all) {
        let mine: Vec<&Room> = all.iter().filter(|r| r.map == map).collect();
        let mut s: Loaded = load(rf, have, &file(mine[0], "Static"))?;
        let mut d: Loaded = load(rf, have, &file(mine[0], "Dynamic"))?;
        let raw_s: Vec<u8> = s.raw.clone();
        let raw_d: Vec<u8> = d.raw.clone();
        let raws: [&[u8]; 2] = [&raw_s, &raw_d];
        let mut moved: bool = false;
        for r in mine {
            if !matches!(r.reward, Reward::Chest | Reward::Barrier(_)) {
                return Err(E::Msg(format!("silver rupees: shuffled room {} opens a door, only chests or barriers are shuffled", r.id)));
            }
            let (p, m): (Plan, bool) = place_shuffled(&mut s.y, &mut d.y, &raws, r)?;
            if let Some((c, ..)) = &p.chest {
                let kind: &str = c.rsplit_once('_').map(|x| x.0).unwrap_or(c);
                if !rf.has(&format!("Pack/Actor/{kind}.pack.zs"))? {
                    return Err(E::Msg(format!("silver rupees: the game has no {kind} to hide the chest of room {}", r.id)));
                }
            }
            moved |= m;
            plans.push(p);
        }
        outs.push(out_of(&s)?);
        if moved {
            outs.push(out_of(&d)?);
        }
    }
    let mut flags: Vec<String> = Vec::new();
    for r in rooms {
        flags.extend(silver_rooms::got_flags(r));
        flags.push(silver_rooms::won_flag(r));
    }
    let names: Vec<&str> = flags.iter().map(|f| f.as_str()).collect();
    outs.push(crate::qol::edit_zs(rf, have, crate::chest_slot::LIST, |raw| saved_flags::register_list(raw, &names))?);
    let was: Vec<u8> = source(rf, have, GRAPH)?;
    for p in &plans {
        let mut a: Ainb = Ainb::parse(&was)?;
        wire_shuffled(&mut a, p)?;
        let g: Vec<u8> = a.write()?;
        outs.push(Out { path: p.graph.clone(), old: 0, new: g.len(), z: g });
    }
    Ok(outs)
}

fn reveal_chest(a: &mut Ainb, p: &Plan, won: usize, prior: (usize, u16)) -> Res<(usize, i16)> {
    let mut keep: (usize, i16) = (won, 1);
    if let Some((chest, appear, spot, view)) = &p.chest {
        let q: usize = requester(a, appear, (won, 1), true)?;
        let shown: usize = one_input(a, LATCH, &format!("{SEED} {chest} shown"), q, EVENT_BOOL)?;
        keep = (shown, 1);
        let here: Vec<(usize, u16)> = vec![(shown, 1), prior];
        let present: usize = multi_node(a, OR, &format!("{SEED} {chest} present"), &here)?;
        let n: Vec<u8> = bytes(a.pool.add(chest));
        let seed_t: String = format!("{SEED} {chest} chest");
        let mut t: Spec = Spec::node(CHEST_NODE, &seed_t)
            .prop(STR, NAME, n)
            .idle(BOOL, "isRepeatContents", bytes(0))
            .linked(BOOL, "isSpawnAct", q, EVENT_BOOL)
            .linked(BOOL, CREATE, present, 1)
            .idle(BOOL, DELETE, bytes(0))
            .idle(BOOL, RESPAWN, bytes(0))
            .idle(BOOL, "SealAttentionSender", bytes(0))
            .idle(BOOL, "Unlock", bytes(1))
            .spare(BOOL, "CloseState")
            .spare(BOOL, "Dead")
            .spare(BOOL, "Logic_Alive")
            .spare(BOOL, "OpenState");
        t.role = QUERY;
        a.add_node(&t)?;
        simple(a, spot, None, None, None)?;
        simple(a, view, None, None, None)?;
    }
    Ok(keep)
}

fn pad_of(f: &Flow) -> Res<u16> {
    f.entries.first().map(|e| e.pad).ok_or(E::Format("timed gems: the timer flow has no entries"))
}

fn timer_params(frames: i32) -> Cont {
    Cont { items: vec![("IsCountDown".to_string(), Val::Bool(1)), ("TimerLimit".to_string(), Val::Int(frames))] }
}

fn cases(shown: u16, not: u16) -> Vec<Case> {
    let mut v: Vec<Case> = vec![Case { val: 0, ev: shown }];
    if not != NONE {
        v.push(Case { val: 1, ev: not });
    }
    v
}

pub fn when_shown(f: &mut Flow, shown: u16, not: u16) -> Res<u16> {
    let (a, over): (u16, u16) = query_slot(f, CHALLENGE, TIME_OVER)?;
    let late: u16 = push(f, Ev::Switch { actor: a, query: over, cases: cases(shown, not), params: None })?;
    let (b, on): (u16, u16) = query_slot(f, CHALLENGE, COUNTING)?;
    push(f, Ev::Switch { actor: b, query: on, cases: cases(shown, late), params: None })
}

pub fn leave_row(exit: &str) -> String {
    match exit.strip_prefix(EXIT_EVENT).and_then(|x| x.strip_prefix('_')) {
        Some(tail) => format!("{LEAVE_ROW}_{tail}"),
        None => LEAVE_ROW.to_string(),
    }
}

pub fn exit_of(event: &str) -> Option<(&'static str, &'static str)> {
    EXITS.iter().find(|(e, _)| *e == event).copied()
}

pub fn exits_in(y: &Byml) -> Vec<(&'static str, &'static str)> {
    let l: &[Node] = y.root.get("Actors").and_then(|a| a.as_arr()).unwrap_or(&[]);
    let mut out: Vec<(&'static str, &'static str)> = Vec::new();
    for a in l.iter().filter(|a| text(a, "Gyaml") == EXIT_ACTOR) {
        if let Some(x) = a.get("Dynamic").and_then(|d| d.get(EXIT_KEY)).and_then(|v| v.as_str()).and_then(exit_of) {
            if !out.contains(&x) {
                out.push(x);
            }
        }
    }
    out
}

pub fn timer_entries(f: &mut Flow, starts: &[(String, i32)], exits: &[(&str, &str)]) -> Res<usize> {
    let pad: u16 = pad_of(f)?;
    let loose: Vec<String> = unlisted_subs(f);
    let mut n: usize = 0;
    for (name, frames) in starts {
        if f.entries.iter().any(|e| &e.name == name) {
            continue;
        }
        let (a, set): (u16, u16) = action_slot(f, CHALLENGE, TIMER_SET)?;
        let (_, show): (u16, u16) = action_slot(f, CHALLENGE, TIMER_SHOW)?;
        let (_, go): (u16, u16) = action_slot(f, CHALLENGE, TIMER_START)?;
        let at: u16 = idx16(f.events.len())?;
        push(f, Ev::Action { next: at + 1, actor: a, act: set, params: Some(timer_params(*frames)) })?;
        push(f, Ev::Action { next: at + 2, actor: a, act: show, params: None })?;
        push(f, Ev::Action { next: NONE, actor: a, act: go, params: None })?;
        f.entries.push(FlowEntry { name: name.clone(), subs: Vec::new(), vars: Vec::new(), main: at, pad });
        n += 1;
    }
    if !f.entries.iter().any(|e| e.name == STOP_ROW) {
        let (a, stop): (u16, u16) = action_slot(f, CHALLENGE, TIMER_STOP)?;
        let (_, hide): (u16, u16) = action_slot(f, CHALLENGE, TIMER_HIDE)?;
        let at: u16 = idx16(f.events.len())?;
        push(f, Ev::Action { next: at + 1, actor: a, act: stop, params: None })?;
        push(f, Ev::Action { next: NONE, actor: a, act: hide, params: None })?;
        f.entries.push(FlowEntry { name: STOP_ROW.to_string(), subs: Vec::new(), vars: Vec::new(), main: at, pad });
        n += 1;
    }
    if !f.entries.iter().any(|e| e.name == CLEAR_ROW) {
        let stop: u16 = f.entries.iter().find(|e| e.name == STOP_ROW).map(|e| e.main).ok_or(E::Format("timed gems: the timer flow lost its stop entry"))?;
        let at: u16 = when_shown(f, stop, NONE)?;
        f.entries.push(FlowEntry { name: CLEAR_ROW.to_string(), subs: Vec::new(), vars: Vec::new(), main: at, pad });
        n += 1;
    }
    for (exit, entry) in exits {
        let row: String = leave_row(exit);
        if f.entries.iter().any(|e| e.name == row) {
            continue;
        }
        let args: Cont = Cont { items: EXIT_ARGS.iter().map(|k| (k.to_string(), Val::Arg(k.to_string()))).collect() };
        let go: u16 = push(f, Ev::Sub { next: NONE, params: Some(args), flow: EXIT_FLOW.to_string(), entry: entry.to_string() })?;
        let (a, stop): (u16, u16) = action_slot(f, CHALLENGE, TIMER_STOP)?;
        let (_, hide): (u16, u16) = action_slot(f, CHALLENGE, TIMER_HIDE)?;
        let h: u16 = push(f, Ev::Action { next: go, actor: a, act: hide, params: None })?;
        let s: u16 = push(f, Ev::Action { next: h, actor: a, act: stop, params: None })?;
        let at: u16 = when_shown(f, s, go)?;
        f.entries.push(FlowEntry { name: row, subs: vec![go], vars: Vec::new(), main: at, pad });
        n += 1;
    }
    if let Some(m) = sound(f).first() {
        return Err(E::Msg(format!("timed gems: the timer flow is broken after the new entries, {m}")));
    }
    if let Some(m) = unlisted_subs(f).iter().find(|m| !loose.contains(m)) {
        return Err(E::Msg(format!("timed gems: {m}. The game stops in such an entry")));
    }
    Ok(n)
}

pub fn leave_exits(y: &mut Byml) -> Res<usize> {
    let mut n: usize = 0;
    for a in list(y, "Actors")?.iter_mut().filter(|a| text(a, "Gyaml") == EXIT_ACTOR) {
        let d: &mut Node = match a.get_mut("Dynamic") {
            Some(d) => d,
            None => continue,
        };
        if let Some((exit, _)) = d.get(EXIT_KEY).and_then(|v| v.as_str()).and_then(exit_of) {
            d.set(EXIT_KEY, Node::Str(leave_row(exit)));
            n += 1;
        }
    }
    Ok(n)
}

pub fn unstopped(y: &Byml) -> Vec<String> {
    let l: &[Node] = y.root.get("Actors").and_then(|a| a.as_arr()).unwrap_or(&[]);
    let ours: Vec<String> = EXITS.iter().map(|(e, _)| leave_row(e)).collect();
    l.iter().filter(|a| text(a, "Gyaml") == EXIT_ACTOR).map(|a| a.get("Dynamic").and_then(|d| d.get(EXIT_KEY)).and_then(|v| v.as_str()).unwrap_or("").to_string()).filter(|e| !ours.contains(e)).collect()
}

fn label_after(f: &Flow, at: u16, val: u32) -> Option<u16> {
    match &f.events.get(at as usize)?.kind {
        Ev::Switch { cases, .. } => cases.iter().find(|c| c.val == val).map(|c| c.ev),
        _ => None,
    }
}

fn reads_exp(f: &Flow, at: u16, name: &str) -> bool {
    match &f.events.get(at as usize).map(|e| &e.kind) {
        Some(Ev::Switch { actor, query, params: Some(p), .. }) => {
            let who: Option<&crate::bfevfl::Actor> = f.actors.get(*actor as usize);
            who.is_some_and(|w| w.name == DATA_ACTOR && w.queries.get(*query as usize).map(|q| q.as_str()) == Some(BOOL_EXP)) && p.items.iter().any(|(k, v)| k == "GameDataName" && *v == Val::Str(name.to_string()))
        }
        _ => false,
    }
}

pub fn warp_check(f: &mut Flow) -> Res<usize> {
    let loose: Vec<String> = unlisted_subs(f);
    let main: u16 = f.entries.iter().find(|e| e.name == WARP_ENTRY).map(|e| e.main).ok_or(E::Format("timed gems: the warp check has no entry"))?;
    let race: u16 = label_after(f, main, 1).ok_or(E::Format("timed gems: the warp check does not branch on the trade timer"))?;
    if !reads_exp(f, race, RACE_STEP) {
        return Err(E::Format("timed gems: the warp check's second test is not the running race, the game files differ"));
    }
    let end: u16 = label_after(f, race, 1).ok_or(E::Format("timed gems: the warp check has no way on without a race"))?;
    match f.events.get(end as usize).map(|e| &e.kind) {
        Some(Ev::Label { .. }) => {}
        Some(Ev::Switch { .. }) => return Ok(0),
        _ => return Err(E::Format("timed gems: the warp check does not end in a label without a race")),
    }
    let (a, stop): (u16, u16) = action_slot(f, CHALLENGE, TIMER_STOP)?;
    let (_, hide): (u16, u16) = action_slot(f, CHALLENGE, TIMER_HIDE)?;
    let h: u16 = push(f, Ev::Action { next: end, actor: a, act: hide, params: None })?;
    let s: u16 = push(f, Ev::Action { next: h, actor: a, act: stop, params: None })?;
    let (b, on): (u16, u16) = query_slot(f, CHALLENGE, COUNTING)?;
    let gate: u16 = push(f, Ev::Switch { actor: b, query: on, cases: cases(s, end), params: None })?;
    if let Some(Ev::Switch { cases, .. }) = f.events.get_mut(race as usize).map(|e| &mut e.kind) {
        for c in cases.iter_mut().filter(|c| c.val == 1) {
            c.ev = gate;
        }
    }
    if let Some(m) = sound(f).first() {
        return Err(E::Msg(format!("timed gems: the warp check is broken after the timer stop, {m}")));
    }
    if let Some(m) = unlisted_subs(f).iter().find(|m| !loose.contains(m)) {
        return Err(E::Msg(format!("timed gems: {m}. The game stops in such an entry")));
    }
    Ok(1)
}

pub fn leave_rows(t: &mut Byml, g: &mut Byml, exits: &[(&str, &str)]) -> Res<usize> {
    let have = |y: &Byml, row: &str| -> bool { y.root.as_arr().is_some_and(|l| l.iter().any(|r| text(r, ROW_ID) == row)) };
    let mut n: usize = 0;
    for (exit, _) in exits {
        let row: String = leave_row(exit);
        if !have(t, &row) {
            n += add_rows(t, exit, &[(row.clone(), Some(row.clone()))])?;
            let l: &mut Vec<Node> = t.root.as_arr_mut().ok_or(E::Format("timed gems: the event table is not a list"))?;
            for r in l.iter_mut().filter(|r| text(r, ROW_ID) == row) {
                r.set("FlowchartFileName", Node::Str(TIMER_CHART.to_string()));
            }
        }
        if !have(g, &row) {
            n += add_rows(g, LEAVE_ANALYZED, &[(row.clone(), None)])?;
            let l: &mut Vec<Node> = g.root.as_arr_mut().ok_or(E::Format("timed gems: the analyzed table is not a list"))?;
            for r in l.iter_mut().filter(|r| text(r, ROW_ID) == row) {
                r.set(SUB_LIST, Node::Arr(vec![Node::Str(EXIT_FLOW.to_string())]));
            }
        }
    }
    Ok(n)
}

pub fn analyzed_rows(y: &mut Byml, names: &[String]) -> Res<usize> {
    let have: Vec<String> = y.root.as_arr().map(|l| l.iter().map(|r| text(r, ROW_ID).to_string()).collect()).unwrap_or_default();
    let rows: Vec<(String, Option<String>)> = names.iter().filter(|n| !have.contains(n)).map(|n| (n.clone(), None)).collect();
    if rows.is_empty() {
        return Ok(0);
    }
    add_rows(y, ANALYZED_TEMPLATE, &rows)
}

pub fn timer_rows(y: &mut Byml, names: &[String]) -> Res<usize> {
    let have: Vec<String> = y.root.as_arr().map(|l| l.iter().map(|r| text(r, ROW_ID).to_string()).collect()).unwrap_or_default();
    let rows: Vec<(String, Option<String>)> = names.iter().filter(|n| !have.contains(n)).map(|n| (n.clone(), Some(n.clone()))).collect();
    if rows.is_empty() {
        return Ok(0);
    }
    let n: usize = add_rows(y, TIMER_TEMPLATE, &rows)?;
    let l: &mut Vec<Node> = y.root.as_arr_mut().ok_or(E::Format("timed gems: the event table is not a list"))?;
    for r in l.iter_mut().filter(|r| rows.iter().any(|(id, _)| text(r, ROW_ID) == id)) {
        r.set("FlowchartFileName", Node::Str(TIMER_CHART.to_string()));
    }
    Ok(n)
}

fn source(rf: &mut Romfs, have: Have, p: &str) -> Res<Vec<u8>> {
    match have(p) {
        Some(b) => Ok(b),
        None => rf.read(p),
    }
}

struct Loaded {
    path: String,
    z: Vec<u8>,
    raw: Vec<u8>,
    y: Byml,
}

fn load(rf: &mut Romfs, have: Have, path: &str) -> Res<Loaded> {
    let z: Vec<u8> = source(rf, have, path)?;
    let raw: Vec<u8> = rf.zs.decompress(&z)?;
    let y: Byml = Byml::parse(&raw)?;
    Ok(Loaded { path: path.to_string(), z, raw, y })
}

fn out_of(l: &Loaded) -> Res<Out> {
    let b: Vec<u8> = l.y.write()?;
    Ok(Out { path: l.path.clone(), old: l.raw.len(), new: b.len(), z: zs::compress_raw(&b, Some(dict_id(&l.z).unwrap_or(BANC_DICT)))? })
}

pub fn maps_of(rooms: &[Room]) -> Vec<&str> {
    let mut maps: Vec<&str> = Vec::new();
    for r in rooms {
        if !maps.contains(&r.map.as_str()) {
            maps.push(r.map.as_str());
        }
    }
    maps
}

fn stop_on_exits(s: &mut Byml, d: &mut Byml, map: &str, used: &mut Vec<(&'static str, &'static str)>) -> Res<usize> {
    for x in exits_in(s).into_iter().chain(exits_in(d)) {
        if !used.contains(&x) {
            used.push(x);
        }
    }
    let exits: usize = leave_exits(s)?;
    let more: usize = leave_exits(d)?;
    if exits + more == 0 {
        return Err(E::Msg(format!("timed gems: {map} has no exit to end the countdown on")));
    }
    let open: Vec<String> = unstopped(s).into_iter().chain(unstopped(d)).collect();
    if let Some(e) = open.first() {
        return Err(E::Msg(format!("timed gems: an exit of {map} runs {e}, which would carry the countdown into the next map. Only maps whose exits all run an event of EXITS take a room")));
    }
    Ok(more)
}

pub fn stage(rf: &mut Romfs, have: Have, table: &[ActiveRoom], entrances: Shuffle) -> Res<Vec<Out>> {
    let picked: Vec<&SilverRoom> = wanted(table, entrances);
    let loose: Vec<&SilverRoom> = untimed(table);
    if picked.is_empty() && loose.is_empty() {
        return Ok(Vec::new());
    }
    let mut all: Vec<Room> = resolve(rf, have, &picked)?;
    for mut r in resolve(rf, have, &loose)? {
        r.timed = false;
        all.push(r);
    }
    check(&all)?;
    let kept: Vec<Room> = all.into_iter().filter(|r| !r.timed || active(r, entrances)).collect();
    let rooms: &[Room] = &kept;
    let mut outs: Vec<Out> = Vec::new();
    let mut plans: Vec<Plan> = Vec::new();
    let mut used: Vec<(&str, &str)> = Vec::new();
    let mut doors: Vec<(u64, Door, String)> = Vec::new();
    for map in maps_of(rooms) {
        let mine: Vec<&Room> = rooms.iter().filter(|r| r.map == map).collect();
        let mut s: Loaded = load(rf, have, &file(mine[0], "Static"))?;
        let mut d: Loaded = load(rf, have, &file(mine[0], "Dynamic"))?;
        let raw_s: Vec<u8> = s.raw.clone();
        let raw_d: Vec<u8> = d.raw.clone();
        let raws: [&[u8]; 2] = [&raw_s, &raw_d];
        let mut moved: bool = false;
        let clocked: bool = mine.iter().any(|r| r.timed);
        for r in mine {
            let (p, m): (Plan, bool) = place(&mut s.y, &mut d.y, &raws, r, true, false)?;
            if let Some((c, ..)) = &p.chest {
                let kind: &str = c.rsplit_once('_').map(|x| x.0).unwrap_or(c);
                if !rf.has(&format!("Pack/Actor/{kind}.pack.zs"))? {
                    return Err(E::Msg(format!("timed gems: the game has no {kind} to hide the chest of room {}", r.id)));
                }
            }
            moved |= m;
            if let Reward::Door(g) = &r.reward {
                doors.push((r.id, g.clone(), p.saved.clone()));
            }
            plans.push(p);
        }
        let more: usize = if clocked { stop_on_exits(&mut s.y, &mut d.y, map, &mut used)? } else { 0 };
        outs.push(out_of(&s)?);
        if moved || more > 0 {
            outs.push(out_of(&d)?);
        }
    }
    for (id, d, flag) in &doors {
        let path: String = crate::difficulty::gems_door::graph_of(&d.module).ok_or(E::Format("timed gems: a door room names no room module"))?;
        let seed: String = format!("{SEED} room {id} door");
        outs.push(crate::qol::edit_plain(rf, have, &path, |raw| crate::difficulty::gems_door::lock(raw, d, flag, &seed))?);
    }
    let flags: Vec<&str> = plans.iter().map(|p| p.saved.as_str()).collect();
    outs.push(crate::qol::edit_zs(rf, have, crate::chest_slot::LIST, |raw| saved_flags::register_list(raw, &flags))?);
    let was: Vec<u8> = source(rf, have, GRAPH)?;
    for p in &plans {
        let mut a: Ainb = Ainb::parse(&was)?;
        if p.timed {
            wire(&mut a, p)?;
        } else {
            wire_untimed(&mut a, p)?;
        }
        let g: Vec<u8> = a.write()?;
        outs.push(Out { path: p.graph.clone(), old: 0, new: g.len(), z: g });
    }
    if !rooms.iter().any(|r| r.timed) {
        return Ok(outs);
    }
    let mut starts: Vec<(String, i32)> = rooms.iter().filter(|r| r.timed).map(|r| (start_row(r), frames(r))).collect();
    starts.sort();
    starts.dedup();
    let fz: Vec<u8> = source(rf, have, TIMER_FLOW)?;
    let fraw: Vec<u8> = rf.zs.decompress(&fz)?;
    let mut b: Bf = Bf::parse(&fraw)?;
    let f: &mut Flow = b.flows.first_mut().ok_or(E::Format("timed gems: the timer flow file has no flow"))?;
    timer_entries(f, &starts, &used)?;
    let fout: Vec<u8> = b.write()?;
    if Bf::parse(&fout)? != b {
        return Err(E::Format("timed gems: the written timer flow does not parse back"));
    }
    outs.push(Out { path: TIMER_FLOW.to_string(), old: fraw.len(), new: fout.len(), z: zs::compress_raw(&fout, dict_id(&fz))? });
    let mut names: Vec<String> = starts.iter().map(|s| s.0.clone()).collect();
    names.push(STOP_ROW.to_string());
    names.push(CLEAR_ROW.to_string());
    let mut t: Loaded = load(rf, have, SETTING_TABLE)?;
    timer_rows(&mut t.y, &names)?;
    let mut g: Loaded = load(rf, have, ANALYZED_TABLE)?;
    analyzed_rows(&mut g.y, &names)?;
    leave_rows(&mut t.y, &mut g.y, &used)?;
    outs.push(out_of(&t)?);
    outs.push(out_of(&g)?);
    let wz: Vec<u8> = source(rf, have, WARP_FLOW)?;
    let wraw: Vec<u8> = rf.zs.decompress(&wz)?;
    let mut wb: Bf = Bf::parse(&wraw)?;
    let wf: &mut Flow = wb.flows.first_mut().ok_or(E::Format("timed gems: the warp check file has no flow"))?;
    if warp_check(wf)? > 0 {
        let wout: Vec<u8> = wb.write()?;
        if Bf::parse(&wout)? != wb {
            return Err(E::Format("timed gems: the written warp check does not parse back"));
        }
        outs.push(Out { path: WARP_FLOW.to_string(), old: wraw.len(), new: wout.len(), z: zs::compress_raw(&wout, dict_id(&wz))? });
    }
    Ok(outs)
}

pub fn pack_of(name: &str) -> String {
    format!("Pack/Actor/{name}.pack.zs")
}

pub fn actor_file(name: &str) -> String {
    format!("Actor/{name}.engine__actor__ActorParam.bgyml")
}

fn work(p: &str) -> String {
    match p.strip_suffix(".bgyml") {
        Some(s) => format!("Work/{s}.gyml"),
        None => format!("Work/{p}"),
    }
}

pub fn token_param(base: &[u8]) -> Res<Vec<u8>> {
    let y: Byml = Byml::parse(base)?;
    let c: Option<&Node> = y.root.get("Components");
    if c.and_then(|c| c.get("ActorGameDataSetting")).and_then(|v| v.as_str()) != Some(NO_RESPAWN) {
        return Err(E::Msg(format!("timed gems: {TOKEN_BASE} does not use {NO_RESPAWN}, the game files differ")));
    }
    if c.and_then(|c| c.get(DEATH_KEY)).and_then(|v| v.as_str()) != Some(format!("?{DEATH_BASE}").as_str()) {
        return Err(E::Msg(format!("timed gems: {TOKEN_BASE} does not use {DEATH_BASE}, the game files differ")));
    }
    let inner: Node = Node::Map(vec![("ActorGameDataSetting".to_string(), Node::Str(ALWAYS_RESPAWN.to_string())), (DEATH_KEY.to_string(), Node::Str(format!("?{DEATH_OWN}")))]);
    let out: Byml = Byml { root: Node::Map(vec![("$parent".to_string(), Node::Str(work(&actor_file(TOKEN_BASE)))), ("Components".to_string(), inner)]), version: 7, big: false };
    out.write()
}

pub fn token_death(base: &[u8]) -> Res<Vec<u8>> {
    let want: String = work(&respawn::file(DEATH_TABLE_BASE));
    if !base.windows(want.len()).any(|w| w == want.as_bytes()) {
        return Err(E::Msg(format!("timed gems: the {TOKEN_BASE} death file does not name {want}, the game files differ")));
    }
    let root: Node = Node::Map(vec![("$parent".to_string(), Node::Str(work(DEATH_BASE))), (PROCEDURES.to_string(), Node::Str(work(&respawn::file(TOKEN))))]);
    Byml { root, version: 7, big: false }.write()
}

pub fn token_table(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let cells: &mut Node = y.root.get_mut(respawn::CELLS).ok_or(E::Format("timed gems: the silver rupee death table has no cell list"))?;
    for r in RETRY_CELLS {
        let k: String = format!("{r}___Data");
        if cells.get(&k).is_none() && !cells.set(&k, Node::Map(vec![("$type".to_string(), Node::Str(respawn::CELL_TYPE.to_string()))])) {
            return Err(E::Format("timed gems: the cell list of the silver rupee death table is not a map"));
        }
        let c: &mut Node = cells.get_mut(&k).ok_or(E::Format("timed gems: a cell of the silver rupee death table is missing"))?;
        if !c.set(respawn::KEPT, Node::Bool(false)) || !c.set(respawn::SAVED, Node::Bool(false)) {
            return Err(E::Format("timed gems: a cell of the silver rupee death table is not a map"));
        }
    }
    y.write()
}

pub fn cells(raw: &[u8]) -> Res<usize> {
    match Byml::parse(raw)?.root.get(respawn::CELLS) {
        Some(Node::Map(c)) => Ok(c.len()),
        _ => Err(E::Format("timed gems: a death table has no cell list")),
    }
}

pub fn table_size(rst: &Rst, peer: &str, peer_raw: &[u8], out: &[u8]) -> Res<u32> {
    let have: u64 = rst.get(peer).ok_or_else(|| E::Msg(format!("timed gems: {peer} has no size table entry")))? as u64;
    let more: u64 = cells(out)?.saturating_sub(cells(peer_raw)?) as u64;
    let grow: u64 = rsizetable::align(out.len().saturating_sub(peer_raw.len()) as u64) + CELL_COST * more;
    u32::try_from(have + grow + FILE_MARGIN).map_err(|_| E::Format("timed gems: the death table size does not fit in 32 bits"))
}

pub fn token_pack(base: &[Entry]) -> Res<Vec<Entry>> {
    if base.iter().any(|e| e.name.contains(TOKEN)) {
        return Err(E::Msg(format!("timed gems: the {TOKEN_BASE} pack already holds files named {TOKEN}")));
    }
    let src: &Entry = base.iter().find(|e| e.name == actor_file(TOKEN_BASE)).ok_or_else(|| E::Msg(format!("timed gems: the {TOKEN_BASE} pack has no actor file")))?;
    let death: &Entry = base.iter().find(|e| e.name == DEATH_BASE).ok_or_else(|| E::Msg(format!("timed gems: the {TOKEN_BASE} pack has no {DEATH_BASE}")))?;
    let mut out: Vec<Entry> = base.to_vec();
    out.push(Entry { name: actor_file(TOKEN), data: token_param(&src.data)? });
    out.push(Entry { name: DEATH_OWN.to_string(), data: token_death(&death.data)? });
    Ok(out)
}

pub fn token_rows(info: &mut Byml, game: &mut Byml, base_len: usize, len: usize) -> Res<usize> {
    clone_rows(info, game, TOKEN_BASE, TOKEN, base_len, len)
}

pub fn clone_rows(info: &mut Byml, game: &mut Byml, from: &str, name: &str, base_len: usize, len: usize) -> Res<usize> {
    let mut a: Node = rows::need(info, from, ACTOR_INFO)?.clone();
    let h: i32 = heap(rows::own_heap(info, from)?, base_len, len)?;
    let v: Node = match a.get(HEAP) {
        Some(Node::U32(_)) => Node::U32(h.max(0) as u32),
        _ => Node::I32(h),
    };
    a.set(HEAP, v);
    a.set(ROW_ID, Node::Str(name.to_string()));
    let mut g: Node = rows::need(game, from, GAME_ACTOR_INFO)?.clone();
    g.set(ROW_ID, Node::Str(name.to_string()));
    if rows::find(info, name).is_some() || rows::find(game, name).is_some() {
        return Err(E::Msg(format!("timed gems: the actor tables already hold {name}")));
    }
    let i: usize = rows::insert(info, a)?;
    let j: usize = rows::insert(game, g)?;
    if i != j {
        return Err(E::Msg(format!("timed gems: {name} sits at {i} in the actor table and at {j} in the game actor table")));
    }
    Ok(i)
}

pub fn token_tags(t: &mut Table) -> Res<()> {
    clone_tags(t, TOKEN_BASE, TOKEN)
}

pub fn clone_tags(t: &mut Table, from: &str, name: &str) -> Res<()> {
    let own: Vec<String> = t.tags_of(from);
    if own.is_empty() {
        return Err(E::Msg(format!("timed gems: {from} has no tag row, the game files differ")));
    }
    if t.find(name).is_some() {
        return Err(E::Msg(format!("timed gems: the tag table already holds {name}")));
    }
    t.insert(name, &own)?;
    Ok(())
}

fn tables(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, m: &mut Made, from: &str, name: &str, base_len: usize, len: usize) -> Res<()> {
    let (iraw, iid): (Vec<u8>, u32) = current(rf, have, ACTOR_INFO)?;
    let (graw, gid): (Vec<u8>, u32) = current(rf, have, GAME_ACTOR_INFO)?;
    let mut info: Byml = Byml::parse(&iraw)?;
    let mut game: Byml = Byml::parse(&graw)?;
    clone_rows(&mut info, &mut game, from, name, base_len, len)?;
    for (p, y, old, id) in [(ACTOR_INFO, &info, iraw.len(), iid), (GAME_ACTOR_INFO, &game, graw.len(), gid)] {
        let out: Vec<u8> = y.write()?;
        m.outs.push(Out { path: p.to_string(), z: zs::compress_raw(&out, Some(id))?, old, new: out.len() });
    }
    let (traw, tid): (Vec<u8>, u32) = current(rf, have, TAG)?;
    let mut t: Table = Table::parse(&traw)?;
    clone_tags(&mut t, from, name)?;
    let tout: Vec<u8> = t.write()?;
    m.outs.push(Out { path: TAG.to_string(), z: zs::compress_raw(&tout, Some(tid))?, old: traw.len(), new: tout.len() });
    Ok(())
}

pub fn counter_file(dir: &str, name: &str, kind: &str) -> String {
    format!("{dir}/{name}.{kind}.bgyml")
}

fn pace_dir() -> String {
    format!("GameParameter/{PACE}")
}

pub fn counter_param(base: &[u8]) -> Res<Vec<u8>> {
    let want: String = format!("?{}", counter_file(COUNTER_TABLE, COUNTER_BASE, COUNTER_TABLE_KIND));
    let y: Byml = Byml::parse(base)?;
    if y.root.get("Components").and_then(|c| c.get(COUNTER_TABLE_KEY)).and_then(|v| v.as_str()) != Some(want.as_str()) {
        return Err(E::Msg(format!("timed gems: {COUNTER_BASE} does not use {want}, the game files differ")));
    }
    let inner: Node = Node::Map(vec![(COUNTER_TABLE_KEY.to_string(), Node::Str(format!("?{}", counter_file(COUNTER_TABLE, COUNTER, COUNTER_TABLE_KIND))))]);
    Byml { root: Node::Map(vec![("$parent".to_string(), Node::Str(work(&actor_file(COUNTER_BASE)))), ("Components".to_string(), inner)]), version: 7, big: false }.write()
}

pub fn counter_table(base: &[u8]) -> Res<Vec<u8>> {
    let want: String = format!("?{}", counter_file(&pace_dir(), COUNTER_BASE, PACE_KIND));
    if Byml::parse(base)?.root.get("Components").and_then(|c| c.get(PACE)).and_then(|v| v.as_str()) != Some(want.as_str()) {
        return Err(E::Msg(format!("timed gems: the {COUNTER_BASE} parameter table does not name {want}, the game files differ")));
    }
    let inner: Node = Node::Map(vec![(PACE.to_string(), Node::Str(format!("?{}", counter_file(&pace_dir(), COUNTER, PACE_KIND))))]);
    Byml { root: Node::Map(vec![("$parent".to_string(), Node::Str(work(&counter_file(COUNTER_TABLE, COUNTER_BASE, COUNTER_TABLE_KIND)))), ("Components".to_string(), inner)]), version: 7, big: false }.write()
}

pub fn counter_pace(base: &[u8]) -> Res<Vec<u8>> {
    let y: Byml = Byml::parse(base)?;
    let mut root: Vec<(String, Node)> = vec![("$parent".to_string(), Node::Str(work(&counter_file(&pace_dir(), COUNTER_BASE, PACE_KIND))))];
    for (k, v) in PACE_FRAMES {
        if !matches!(y.root.get(k), Some(Node::F32(_))) {
            return Err(E::Msg(format!("timed gems: the {COUNTER_BASE} pace has no {k}, the game files differ")));
        }
        root.push((k.to_string(), Node::F32(v)));
    }
    Byml { root: Node::Map(root), version: 7, big: false }.write()
}

pub fn counter_pack(base: &[Entry]) -> Res<Vec<Entry>> {
    if base.iter().any(|e| e.name.contains(COUNTER)) {
        return Err(E::Msg(format!("timed gems: the {COUNTER_BASE} pack already holds files named {COUNTER}")));
    }
    let find = |n: &str| -> Res<Entry> { base.iter().find(|e| e.name == n).cloned().ok_or_else(|| E::Msg(format!("timed gems: the {COUNTER_BASE} pack has no {n}"))) };
    let a: Entry = find(&actor_file(COUNTER_BASE))?;
    let t: Entry = find(&counter_file(COUNTER_TABLE, COUNTER_BASE, COUNTER_TABLE_KIND))?;
    let p: Entry = find(&counter_file(&pace_dir(), COUNTER_BASE, PACE_KIND))?;
    let mut out: Vec<Entry> = base.to_vec();
    out.push(Entry { name: actor_file(COUNTER), data: counter_param(&a.data)? });
    out.push(Entry { name: counter_file(COUNTER_TABLE, COUNTER, COUNTER_TABLE_KIND), data: counter_table(&t.data)? });
    out.push(Entry { name: counter_file(&pace_dir(), COUNTER, PACE_KIND), data: counter_pace(&p.data)? });
    Ok(out)
}

pub fn counter_class(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst) -> Res<Made> {
    let mut m: Made = Made::default();
    if rf.has(&pack_of(COUNTER))? {
        return Err(E::Msg(format!("timed gems: the game already ships {COUNTER}")));
    }
    let bz: Vec<u8> = match have(&pack_of(COUNTER_BASE)) {
        Some(z) => z,
        None => rf.read(&pack_of(COUNTER_BASE))?,
    };
    let braw: Vec<u8> = rf.zs.decompress(&bz)?;
    let base: Vec<Entry> = sarc::parse(&braw)?;
    let pid: u32 = dict_id(&bz).unwrap_or(PACK_DICT);
    let es: Vec<Entry> = counter_pack(&base)?;
    let raw: Vec<u8> = sarc::write(&es)?;
    let near: Vec<(String, usize)> = base.iter().map(|e| (e.name.clone(), e.data.len())).collect();
    for e in es.iter().filter(|e| e.name.contains(COUNTER)) {
        m.sizes.push((e.name.clone(), file_size(rst, &near, &e.name, e.data.len())?));
    }
    m.sizes.push((pack_of(COUNTER), pack_size(raw.len())?));
    m.outs.push(Out { path: pack_of(COUNTER), z: zs::compress_raw(&raw, Some(pid))?, old: 0, new: raw.len() });
    tables(rf, have, &mut m, COUNTER_BASE, COUNTER, braw.len(), raw.len())?;
    Ok(m)
}

pub fn token_class(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst) -> Res<Made> {
    let mut m: Made = Made::default();
    if rf.has(&pack_of(TOKEN))? {
        return Err(E::Msg(format!("timed gems: the game already ships {TOKEN}")));
    }
    let bz: Vec<u8> = match have(&pack_of(TOKEN_BASE)) {
        Some(z) => z,
        None => rf.read(&pack_of(TOKEN_BASE))?,
    };
    let braw: Vec<u8> = rf.zs.decompress(&bz)?;
    let base: Vec<Entry> = sarc::parse(&braw)?;
    let pid: u32 = dict_id(&bz).unwrap_or(PACK_DICT);
    let es: Vec<Entry> = token_pack(&base)?;
    let raw: Vec<u8> = sarc::write(&es)?;
    let near: Vec<(String, usize)> = base.iter().map(|e| (e.name.clone(), e.data.len())).collect();
    for own in [actor_file(TOKEN), DEATH_OWN.to_string()] {
        let len: usize = es.iter().find(|e| e.name == own).map(|e| e.data.len()).unwrap_or(0);
        m.sizes.push((own.clone(), file_size(rst, &near, &own, len)?));
    }
    m.sizes.push((pack_of(TOKEN), pack_size(raw.len())?));
    m.outs.push(Out { path: pack_of(TOKEN), z: zs::compress_raw(&raw, Some(pid))?, old: 0, new: raw.len() });
    let tp: String = respawn::file(DEATH_TABLE_BASE);
    let peer: Vec<u8> = match have(&tp) {
        Some(b) => b,
        None => rf.read(&tp)?,
    };
    let dt: Vec<u8> = token_table(&peer)?;
    m.sizes.push((respawn::file(TOKEN), table_size(rst, &tp, &rf.read(&tp)?, &dt)?));
    m.outs.push(Out { path: respawn::file(TOKEN), old: 0, new: dt.len(), z: dt });
    tables(rf, have, &mut m, TOKEN_BASE, TOKEN, braw.len(), raw.len())?;
    Ok(m)
}

pub fn barrier_param() -> Res<Vec<u8>> {
    crate::custom_enemies::pack::actor_param_with(BARRIER_BASE, &[("AIInfoRef", format!("?{BARRIER_AI_OWN}"))])
}

pub fn barrier_ai_info(base: &[u8]) -> Res<Vec<u8>> {
    let want: String = format!("{BARRIER_AIN_DIR}{BARRIER_INFO_BASE}.root.ain");
    let mut y: Byml = Byml::parse(base)?;
    if y.root.get("RootAIRef").and_then(|v| v.as_str()) != Some(want.as_str()) {
        return Err(E::Msg(format!("timed gems: {BARRIER_AI_BASE} does not name {want}, the game files differ")));
    }
    y.root.set("RootAIRef", Node::Str(format!("{BARRIER_AIN_DIR}{BARRIER}.root.ain")));
    y.write()
}

pub fn barrier_ainb(base: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(base)?;
    let debug_read = |g: &Ainb, i: usize| -> bool {
        g.find_in(i, BOOL, "Input")
            .and_then(|idx| g.input(BOOL, idx))
            .is_some_and(|x| x.src >= 0 && g.el_name(x.src as usize) == BARRIER_DEBUG_QUERY)
    };
    let hits: Vec<usize> = (0..a.els.len())
        .filter(|&i| {
            a.el_type(i) == BARRIER_BOOL_TYPE
                && debug_read(&a, i)
                && a.params[i].group(2).iter().any(|p| a.pool.get(p.b) == Some("False") && a.el_name(p.a as usize) == BARRIER_DELETE_CHILD)
        })
        .collect();
    if hits.len() != 1 {
        return Err(E::Msg(format!("timed gems: {BARRIER_ROOT_BASE} has {} spawn delete selectors, not 1", hits.len())));
    }
    let other: usize = (0..a.els.len()).filter(|&i| i != hits[0] && a.el_type(i) == BARRIER_BOOL_TYPE && debug_read(&a, i)).count();
    if other != 1 {
        return Err(E::Msg(format!("timed gems: {BARRIER_ROOT_BASE} has {other} update debug selectors, not 1")));
    }
    a.force_bool(hits[0], "Input", true)?;
    crate::ainb::retitle(&mut a, &format!("{BARRIER}.root"));
    let bad: Vec<String> = audit(&a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("timed gems: {BARRIER_ROOT_OWN} failed audit: {}", bad.join(", "))));
    }
    a.write()
}

pub fn barrier_pack(base: &[Entry]) -> Res<Vec<Entry>> {
    if base.iter().any(|e| e.name.contains(BARRIER)) {
        return Err(E::Msg(format!("timed gems: the {BARRIER_BASE} pack already holds files named {BARRIER}")));
    }
    let find = |n: &str| -> Res<Entry> { base.iter().find(|e| e.name == n).cloned().ok_or_else(|| E::Msg(format!("timed gems: the {BARRIER_BASE} pack has no {n}"))) };
    find(&actor_file(BARRIER_BASE))?;
    let info: Entry = find(BARRIER_AI_BASE)?;
    let root: Entry = find(BARRIER_ROOT_BASE)?;
    let mut out: Vec<Entry> = base.to_vec();
    out.push(Entry { name: actor_file(BARRIER), data: barrier_param()? });
    out.push(Entry { name: BARRIER_AI_OWN.to_string(), data: barrier_ai_info(&info.data)? });
    out.push(Entry { name: BARRIER_ROOT_OWN.to_string(), data: barrier_ainb(&root.data)? });
    Ok(out)
}

pub fn barrier_class(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst) -> Res<Made> {
    let mut m: Made = Made::default();
    if rf.has(&pack_of(BARRIER))? {
        return Err(E::Msg(format!("timed gems: the game already ships {BARRIER}")));
    }
    let bz: Vec<u8> = match have(&pack_of(BARRIER_BASE)) {
        Some(z) => z,
        None => rf.read(&pack_of(BARRIER_BASE))?,
    };
    let braw: Vec<u8> = rf.zs.decompress(&bz)?;
    let base: Vec<Entry> = sarc::parse(&braw)?;
    let pid: u32 = dict_id(&bz).unwrap_or(PACK_DICT);
    let es: Vec<Entry> = barrier_pack(&base)?;
    let raw: Vec<u8> = sarc::write(&es)?;
    let near: Vec<(String, usize)> = base.iter().map(|e| (e.name.clone(), e.data.len())).collect();
    for e in es.iter().filter(|e| e.name.contains(BARRIER)) {
        m.sizes.push((e.name.clone(), file_size(rst, &near, &e.name, e.data.len())?));
    }
    m.sizes.push((pack_of(BARRIER), pack_size(raw.len())?));
    m.outs.push(Out { path: pack_of(BARRIER), z: zs::compress_raw(&raw, Some(pid))?, old: 0, new: raw.len() });
    tables(rf, have, &mut m, BARRIER_BASE, BARRIER, braw.len(), raw.len())?;
    Ok(m)
}

fn needs_barrier(gems: bool, sw: Switches, entrances: Shuffle, custom: &[SilverRoom]) -> Res<bool> {
    let is_barrier = |r: &SilverRoom| matches!(r.target, Target::Gate { shutter_hash: None, lock: None, .. });
    if custom.iter().any(is_barrier) {
        return Ok(true);
    }
    if !gems {
        return Ok(false);
    }
    let active: Vec<ActiveRoom> = rooms(sw)?;
    Ok(wanted(&active, entrances).into_iter().chain(untimed(&active)).any(is_barrier))
}

fn write_makers(rf: &mut Romfs, pk: &Pack, rst: &mut Option<Rst>, makers: &[fn(&mut Romfs, &dyn Fn(&str) -> Option<Vec<u8>>, &Rst) -> Res<Made>]) -> Res<usize> {
    if makers.is_empty() {
        return Ok(0);
    }
    let root: PB = pk.work.join("romfs");
    if rst.is_none() {
        *rst = Some(rsizetable::load(rf)?);
    }
    let t: &mut Rst = rst.as_mut().ok_or(E::Format("timed gems: no size table"))?;
    let have = |p: &str| -> Option<Vec<u8>> { fs::read(p.split('/').fold(root.clone(), |a, s| a.join(s))).ok() };
    let mut n: usize = 0;
    for make in makers {
        let m: Made = make(rf, &have, t)?;
        for o in &m.outs {
            pk.write_romfs(&o.path, &o.z)?;
        }
        sized(rf, t, &m)?;
        n += m.outs.len();
    }
    Ok(n)
}

pub fn write_for(rf: &mut Romfs, pk: &Pack, rst: &mut Option<Rst>, gems: bool, sw: Switches, entrances: Shuffle, custom: &[SilverRoom]) -> Res<usize> {
    let mut makers: Vec<fn(&mut Romfs, &dyn Fn(&str) -> Option<Vec<u8>>, &Rst) -> Res<Made>> = Vec::new();
    if gems {
        makers.push(token_class);
        makers.push(counter_class);
    }
    if needs_barrier(gems, sw, entrances, custom)? {
        makers.push(barrier_class);
    }
    write_makers(rf, pk, rst, &makers)
}

pub fn write(rf: &mut Romfs, pk: &Pack, rst: &mut Option<Rst>) -> Res<usize> {
    write_makers(rf, pk, rst, &[token_class, counter_class])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    fn table() -> Res<Vec<ActiveRoom>> {
        rooms(SHIPPED)
    }

    const CHEST: u64 = 77;

    fn t() -> Room {
        Room {
            id: 7,
            name: "t".to_string(),
            map: "KokiriForest_Child".to_string(),
            switch: [0.0, 100.0, 0.0],
            switch_rotate: [0.0, 0.0, 0.0],
            gems: vec![[1.0, 100.0, 1.0], [2.0, 100.0, 1.0], [3.0, 100.0, 1.0], [4.0, 100.0, 1.0], [5.0, 100.0, 1.0]],
            spare: vec![[6.0, 100.0, 1.0], [7.0, 100.0, 1.0]],
            counter: [0.0, 100.0, 5.0],
            seconds: 20.0,
            guard: Guard::None,
            chest: Some(CHEST),
            room: Some(3),
            reward: Reward::Chest,
            hide: HIDE_DEPTH,
            shrink: 1.0,
            unshuffled: false,
            timed: true,
        }
    }

    fn well_gate() -> Door {
        Door { shutter: WELL_DOOR, module: "Logic/Module/BottomOfTheWell_Level_Room_02_Prefab/BottomOfTheWell_Level_Room_02_Prefab_7ec0.logic.module.ain".to_string(), instance: "DungeonSwitchShutterWithLockSet_3b94_42d5".to_string(), lock: Lock::MinusZ, yaw: std::f32::consts::PI }
    }

    fn map(acts: Vec<Node>) -> Byml {
        let mut root: Node = Node::Map(Vec::new());
        root.set("Actors", Node::Arr(acts));
        root.set("AiGroups", Node::Arr(vec![Node::Map(vec![("Hash".to_string(), Node::U64(u64::MAX))])]));
        root.set("FarDeleteGroups", Node::Arr(Vec::new()));
        root.set("SimultaneousGroups", Node::Arr(Vec::new()));
        Byml { root, version: 7, big: false }
    }

    fn pair() -> (Byml, Byml) {
        let mut chest: Node = actor("Obj_TBox_A_02", CHEST, [3.0, 100.0, 12.0], [0.0, 0.7, 0.0]);
        chest.set("Dynamic", Node::Map(vec![("Drop__DropActor".to_string(), Node::Str("Item_Sword_Kokiri".to_string()))]));
        (map(vec![actor("Old", 42, [0.0; 3], [0.0; 3])]), map(vec![chest, actor("Other", 43, [0.0; 3], [0.0; 3])]))
    }

    fn actors(y: &Byml) -> &[Node] {
        y.root.get("Actors").and_then(|a| a.as_arr()).unwrap()
    }

    #[test]
    fn a_wall_is_covered_by_two_rows_of_panels_along_its_line() {
        let ps: Vec<([f32; 3], f32)> = wall_panels([0.0, 100.0, 0.0], [5.0, 100.5, 0.0]);
        assert_eq!(ps.len(), 3 * ROWS);
        assert!(ps.iter().all(|(at, yaw)| at[2] == 0.0 && yaw.abs() < 1e-6));
        assert!((ps[0].0[1] - (100.0 + PANEL_HALF)).abs() < 1e-4);
        let short: Vec<([f32; 3], f32)> = wall_panels([0.0, 0.0, 0.0], [0.5, 0.0, 0.0]);
        assert_eq!(short.len(), ROWS);
        assert!(panels(&Guard::None).is_empty());
        assert_eq!(panels(&Guard::Cage { at: [10.0, 50.0, 10.0], half: 1.6 }).len(), 4 * 2 * ROWS);
    }

    fn counts_before_rupees(t: &str) -> Vec<usize> {
        let w: Vec<&str> = t.split_whitespace().collect();
        let mut out: Vec<usize> = Vec::new();
        for i in 1..w.len() {
            if w[i].starts_with("rupees") {
                if let Ok(n) = w[i - 1].trim_start_matches('(').parse::<usize>() {
                    out.push(n);
                }
            }
        }
        out
    }

    #[test]
    fn the_numbers_in_the_tooltip_and_the_note_are_the_room_tables() {
        let sc: crate::settings::model::Schema = crate::settings::list::build();
        let tip: String = sc.get(SETTING).unwrap().tip.clone();
        let all: Vec<ActiveRoom> = table().unwrap();
        for r in all.iter().map(|a| &a.room) {
            assert!(tip.contains(&format!("({} rupees, {} s)", r.spots.len(), r.seconds as i32)), "the tip must give the room table's rupees and seconds: {tip}");
        }
        for t in [tip.as_str(), NOTE] {
            for n in counts_before_rupees(t) {
                assert!(all.iter().any(|a| a.room.spots.len() == n), "a rupee count of {n} in the text is in no room: {t}");
            }
        }
    }

    #[test]
    fn the_clock_and_the_room_are_checked() {
        assert_eq!(seconds(&t()), 20.0);
        assert_eq!(frames(&t()), 1200);
        assert_eq!(start_row(&t()), "OOTRR_TimedGems_Start_1200");
        assert_eq!(seconds(&Room { seconds: 2.0, ..t() }), LEAST);
        assert!(check(&[t()]).is_ok());
        assert!(check(&[Room { seconds: 2.0, ..t() }]).is_err());
        assert!(check(&[t(), t()]).is_err());
        assert!(check(&[Room { gems: Vec::new(), ..t() }]).is_err());
        assert!(check(&[Room { gems: vec![[0.0; 3]; 6], ..t() }]).is_err(), "a counter holds five, as every one of the game's 17 counters links five");
        assert!(check(&[Room { guard: Guard::None, chest: None, ..t() }]).is_err());
        for map in ["KokiriForest_Adult", "HyruleField_Adult", "HyruleField_Child", "FireTemple"] {
            let e: String = format!("{:?}", check(&[Room { map: map.to_string(), ..t() }]).unwrap_err());
            assert!(e.contains("minigame timer") && e.contains(map), "{e}");
        }
        let well: Room = Room { id: 2, map: WELL.to_string(), chest: None, room: Some(6), reward: Reward::Door(well_gate()), unshuffled: true, ..t() };
        assert!(check(&[well.clone()]).is_ok());
        assert!(format!("{:?}", check(&[Room { unshuffled: false, ..well.clone() }]).unwrap_err()).contains("needs_unshuffled_entrances"), "a child-only room must stay out of shuffled entrances");
        assert!(check(&[Room { map: "BottomOfTheWell_Child".to_string(), ..well }]).is_err());
        let apart: [Room; 3] = [t(), Room { id: 8, map: "Other_Child".to_string(), ..t() }, Room { id: 9, ..t() }];
        assert_eq!(maps_of(&apart), vec!["KokiriForest_Child", "Other_Child"], "a map listed apart is loaded and written once");
        let shipped: Vec<(u64, String)> = table().unwrap().iter().map(|a| (a.room.id, a.room.map.clone())).collect();
        assert_eq!(shipped, vec![(1, "KokiriForest_Child".to_string()), (2, WELL.to_string())], "a shipped room keeps its id and its map for ever: the saved flag is named after both, so renumbering forgets every solved room");
        assert_eq!(marks(&t(), true).len(), 7);
        assert_eq!(marks(&t(), false), t().gems);
        assert_eq!(no_bake("Obj_TBox_A_02"), "Obj_TBox_A_02_NoBake");
        assert_eq!(no_bake("Obj_TBox_A_01_NoBake"), "Obj_TBox_A_01_NoBake");
    }

    #[test]
    fn the_counter_sits_under_the_chest_in_chest_mode_and_stands_at_the_door_in_door_mode() {
        let counter_of = |r: &Room| -> ([f32; 3], f32) {
            let (mut ys, mut yd): (Byml, Byml) = pair();
            place(&mut ys, &mut yd, &[], r, true, false).unwrap();
            let c: &Node = actors(&ys).iter().find(|a| text(a, "Gyaml") == COUNTER).unwrap();
            (vec3(c, "Translate").unwrap(), vec3(c, "Rotate").unwrap()[1])
        };
        let (at, _): ([f32; 3], f32) = counter_of(&t());
        assert_eq!(at, [3.0, 100.0 - HIDE_DEPTH, 12.0], "chest mode: the gate sits just under the chest, so the pickup sparkles run to the chest");
        let far: [f32; 3] = hidden(&t(), None, HIDE_DEPTH);
        assert_eq!((far[0], far[2]), (t().counter[0], t().counter[2]));
        assert!(far[1] <= 100.0 - FAR_DEPTH, "without a chest the gate goes far below the lowest mark");
        assert_eq!(hidden(&t(), Some([1.0, 10.0, 2.0]), FAR_DEPTH), [1.0, 10.0 - FAR_DEPTH, 2.0]);
        let d: Room = Room { chest: None, counter: [9.0, 101.5, -4.0], reward: Reward::Door(Door { yaw: 1.25, ..well_gate() }), ..t() };
        let (at, yaw): ([f32; 3], f32) = counter_of(&d);
        assert_eq!(at, [9.0, 101.5, -4.0]);
        assert!((yaw - 1.25).abs() < 1e-4, "door mode: the counter stands where the room says, with the door's turn");
        assert!(check(&[d.clone()]).is_ok());
        let both: String = format!("{:?}", check(&[Room { chest: Some(CHEST), ..d.clone() }]).unwrap_err());
        assert!(both.contains("room 7") && both.contains("one or the other"), "a door room hides no chest: {both}");
        assert!(check(&[Room { room: None, ..d.clone() }]).is_err(), "a door room names its dungeon room");
        assert!(check(&[Room { reward: Reward::Door(Door { module: "Logic/x.ainb".to_string(), ..well_gate() }), ..d.clone() }]).is_err(), "and the door's room module");
        assert_eq!(table().unwrap().iter().filter(|a| matches!(a.room.target, Target::Gate { .. })).count(), 1, "one shipped door room, the prototype");
    }

    #[test]
    fn the_counter_in_a_chest_room_is_shrunk_and_a_door_counter_is_not() {
        let scale_of = |r: &Room| -> Option<[f32; 3]> {
            let (mut ys, mut yd): (Byml, Byml) = pair();
            place(&mut ys, &mut yd, &[], r, true, false).unwrap();
            actors(&ys).iter().find(|a| text(a, "Gyaml") == COUNTER).and_then(|c| vec3(c, "Scale"))
        };
        assert_eq!(scale_of(&t()), None, "a room with shrink 1 leaves the counter alone");
        assert_eq!(scale_of(&Room { shrink: HIDDEN_SCALE, ..t() }), Some([HIDDEN_SCALE; 3]));
        let d: Room = Room { shrink: HIDDEN_SCALE, chest: None, reward: Reward::Door(well_gate()), ..t() };
        assert_eq!(scale_of(&d), None, "a door counter stays full size");
    }

    #[test]
    fn names_are_unique_and_the_same_every_build() {
        let p: Plan = names(&t(), Some("Obj_TBox_A_02_NoBake"), 5);
        assert_eq!(p, names(&t(), Some("Obj_TBox_A_02_NoBake"), 5));
        let (c, q, s, v): (String, String, String, String) = p.chest.clone().unwrap();
        let mut all: Vec<String> = vec![p.switch.clone(), p.counter.clone(), p.start.clone(), p.stop.clone(), p.clear.clone(), c, q, s, v];
        all.extend(p.gems.iter().cloned());
        let n: usize = all.len();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), n);
        assert!(p.gems.iter().all(|g| g.starts_with(TOKEN)));
        assert!(names(&t(), None, 5).chest.is_none());
        assert!(p.counter.starts_with(COUNTER));
    }

    #[test]
    fn an_untimed_room_places_saved_silver_rupees_and_the_games_counter_with_no_switch_and_no_countdown() {
        let (mut ys, mut yd): (Byml, Byml) = pair();
        let r: Room = Room { timed: false, seconds: 0.0, ..t() };
        let (p, moved): (Plan, bool) = place(&mut ys, &mut yd, &[], &r, true, false).unwrap();
        assert!(moved && !p.timed);
        assert!(check(&[r.clone()]).is_ok(), "an untimed room has no clock to check");
        assert!(check(&[Room { map: "HyruleField".to_string(), ..r.clone() }]).is_ok(), "nor a minigame timer to share");
        let acts: &[Node] = actors(&ys);
        let of = |k: &str| acts.iter().filter(|a| text(a, "Gyaml") == k).collect::<Vec<&Node>>();
        assert!(of(SWITCH).is_empty());
        assert_eq!((of(TOKEN_BASE).len(), of(TOKEN).len()), (5, 0), "the game's own silver rupee, which stays picked up");
        assert_eq!((of(COUNTER_BASE).len(), of(COUNTER).len()), (1, 0), "the game's own counter");
        let events: Vec<&str> = of(REQUEST).iter().filter_map(|r| r.get("Dynamic").and_then(|d| d.get(REQUEST_KEY)).and_then(|v| v.as_str())).collect();
        assert_eq!(events, vec![APPEAR_EVENT], "no countdown start, stop or clear");
        let counter: &Node = of(COUNTER_BASE)[0];
        let ls: Vec<u64> = counter.get("Links").unwrap().as_arr().unwrap().iter().filter_map(|l| match l.get("Dst") { Some(Node::U64(h)) => Some(*h), _ => None }).collect();
        assert_eq!(ls, of(TOKEN_BASE).iter().filter_map(|a| hash_of(a)).collect::<Vec<u64>>());
        let gs: &[Node] = ys.root.get("AiGroups").unwrap().as_arr().unwrap();
        let mine: &Node = gs.iter().find(|g| text(g, "Logic") == p.module).unwrap();
        assert_eq!(mine.get("References").unwrap().as_arr().unwrap().len(), 1 + 5 + 4);
        assert!(p.gems.iter().all(|g| g.starts_with(TOKEN_BASE) && !g.starts_with(TOKEN)) && p.counter.starts_with(COUNTER_BASE) && !p.counter.starts_with(COUNTER));
        assert_eq!(p.saved, silver_rooms::won_flag(&silver_rooms::load_rooms().unwrap().into_iter().find(|x| x.map == r.map).map(|x| SilverRoom { id: r.id, ..x }).unwrap()));
        let back: Byml = Byml::parse(&ys.write().unwrap()).unwrap();
        assert_eq!(back.root, ys.root);
    }

    #[test]
    fn the_chest_becomes_a_no_bake_chest_with_the_games_appear_event_and_the_switch_has_the_clock() {
        let (mut ys, mut yd): (Byml, Byml) = pair();
        let (p, moved): (Plan, bool) = place(&mut ys, &mut yd, &[], &t(), true, false).unwrap();
        assert!(moved);
        assert!(actors(&yd).iter().all(|a| hash_of(a) != Some(CHEST)));
        let acts: &[Node] = actors(&ys);
        let of = |k: &str| acts.iter().filter(|a| text(a, "Gyaml") == k).collect::<Vec<&Node>>();
        let chest: &Node = acts.iter().find(|a| hash_of(a) == Some(CHEST)).unwrap();
        assert_eq!(text(chest, "Gyaml"), "Obj_TBox_A_02_NoBake");
        assert_eq!(chest.get("Dynamic").and_then(|d| d.get("Drop__DropActor")), Some(&Node::Str("Item_Sword_Kokiri".to_string())));
        let sw: &Node = of(SWITCH)[0];
        assert_eq!(sw.get("Dynamic").and_then(|d| d.get(CLOCK_KEY)), Some(&Node::F32(20.0)));
        assert_eq!(of(TOKEN).len(), 5);
        assert_eq!(of(COUNTER).len(), 1);
        assert!(of(COUNTER_BASE).is_empty(), "the counter is the quick clone");
        assert!(of(TOKEN_BASE).is_empty(), "no saved silver rupees");
        assert!(of(PANEL).is_empty(), "no wall when the chest is hidden");
        let reqs: Vec<&Node> = of(REQUEST);
        let events: Vec<&str> = reqs.iter().filter_map(|r| r.get("Dynamic").and_then(|d| d.get(REQUEST_KEY)).and_then(|v| v.as_str())).collect();
        assert!(events.contains(&"OOTRR_TimedGems_Start_1200") && events.contains(&STOP_ROW) && events.contains(&APPEAR_EVENT) && events.contains(&CLEAR_ROW));
        assert_eq!(events.iter().filter(|e| **e == CLEAR_ROW).count(), 1, "one request clears a countdown left over from an earlier visit");
        let appear: &Node = reqs.iter().find(|r| r.get("Dynamic").and_then(|d| d.get(REQUEST_KEY)).and_then(|v| v.as_str()) == Some(APPEAR_EVENT)).unwrap();
        let ls: Vec<u64> = appear.get("Links").unwrap().as_arr().unwrap().iter().filter_map(|l| match l.get("Dst") { Some(Node::U64(h)) => Some(*h), _ => None }).collect();
        assert!(ls.contains(&CHEST));
        let anchors: Vec<&Node> = of(ANCHOR);
        let spot: &Node = anchors.iter().find(|a| text(a, "Name") == APPEAR_SPOT).unwrap();
        assert_eq!(vec3(spot, "Translate"), Some([3.0, 100.0, 12.0]));
        assert!(anchors.iter().any(|a| text(a, "Name") == APPEAR_VIEW));
        assert!(anchors.iter().all(|a| ls.contains(&hash_of(a).unwrap())));
        let hs: Vec<u64> = acts.iter().filter_map(hash_of).collect();
        let mut u: Vec<u64> = hs.clone();
        u.sort();
        u.dedup();
        assert_eq!(u.len(), hs.len());
        let gs: &[Node] = ys.root.get("AiGroups").unwrap().as_arr().unwrap();
        let mine: &Node = gs.iter().find(|g| text(g, "Logic") == p.module).unwrap();
        assert_eq!(mine.get("References").unwrap().as_arr().unwrap().len(), 2 + 5 + 2 + 4 + 1);
        let back: Byml = Byml::parse(&ys.write().unwrap()).unwrap();
        assert_eq!(back.root, ys.root);
        let (mut ys3, mut yd3): (Byml, Byml) = pair();
        assert!(place(&mut ys3, &mut yd3, &[], &Room { chest: Some(999), ..t() }, true, false).is_err());
        let counter: &Node = of(COUNTER)[0];
        let ls: Vec<u64> = counter.get("Links").unwrap().as_arr().unwrap().iter().filter_map(|l| match l.get("Dst") { Some(Node::U64(h)) => Some(*h), _ => None }).collect();
        let gems: Vec<u64> = of(TOKEN).iter().filter_map(|a| hash_of(a)).collect();
        assert_eq!(ls, gems, "the counter links its rupees as in every vanilla group, so it counts them and the chime rises");
        let (mut ys4, mut yd4): (Byml, Byml) = pair();
        place(&mut ys4, &mut yd4, &[], &t(), false, false).unwrap();
        let (mut ys5, mut yd5): (Byml, Byml) = pair();
        place(&mut ys5, &mut yd5, &[], &t(), true, true).unwrap();
        assert_eq!(actors(&ys5).iter().filter(|a| text(a, "Gyaml") == TOKEN).count(), 7, "the test switch adds the spare marks");
        assert!(actors(&ys4).iter().filter(|a| text(a, "Gyaml") == COUNTER).all(|c| c.get("Links").is_none()));
        assert_eq!(p.opened, Some(format!("{OPENED}{CHEST}")));
    }

    #[test]
    fn a_child_only_dungeon_takes_a_room_only_with_its_entrances_where_they_are() {
        let k: Room = t();
        let w: Room = Room { unshuffled: true, ..t() };
        assert!(active(&k, Shuffle::Off) && active(&k, Shuffle::Dungeons) && active(&k, Shuffle::Wide));
        assert!(active(&w, Shuffle::Off) && !active(&w, Shuffle::Dungeons) && !active(&w, Shuffle::Wide), "with shuffled entrances an adult with a trade countdown can walk in");
        let all: Vec<ActiveRoom> = table().unwrap();
        let ids = |e: Shuffle| -> Vec<u64> { wanted(&all, e).iter().map(|r| r.id).collect() };
        assert_eq!((ids(Shuffle::Off), ids(Shuffle::Dungeons), ids(Shuffle::Wide)), (vec![1, 2], vec![1], vec![1]));
        assert!(shuffle_note(SHIPPED, Shuffle::Off).unwrap().is_none());
        let n: String = shuffle_note(SHIPPED, Shuffle::Dungeons).unwrap().unwrap();
        assert!(n.contains(&all[1].room.label), "{n}");
        assert!(shuffle_note(Switches::default(), Shuffle::Dungeons).unwrap().is_none(), "no room on: no note");
    }

    fn mode_of(id: u64, mode: Mode) -> ActiveRoom {
        let mut room: SilverRoom = silver_rooms::load_rooms().unwrap().into_iter().find(|r| r.id == id).unwrap();
        room.shuffle = mode == Mode::Shuffled;
        ActiveRoom { room, mode }
    }

    #[test]
    fn only_timed_and_untimed_rooms_are_staged_and_none_means_no_edit() {
        let rooms: Vec<ActiveRoom> = vec![mode_of(1, Mode::Shuffled), mode_of(2, Mode::Off), mode_of(1, Mode::Untimed)];
        assert!(wanted(&rooms, Shuffle::Off).is_empty());
        assert_eq!(untimed(&rooms).iter().map(|r| r.id).collect::<Vec<u64>>(), vec![1]);
        assert_eq!(wanted(&[mode_of(2, Mode::Timed), mode_of(1, Mode::Shuffled)], Shuffle::Off).iter().map(|r| r.id).collect::<Vec<u64>>(), vec![2]);
        if let Some(root) = dump() {
            let mut rf: Romfs = Romfs::open(&root).unwrap();
            assert!(stage(&mut rf, &none, &rooms[..2], Shuffle::Off).unwrap().is_empty(), "no timed or untimed room: not one file is written");
            assert!(stage(&mut rf, &none, &[], Shuffle::Off).unwrap().is_empty());
            assert!(stage(&mut rf, &none, &[mode_of(2, Mode::Timed)], Shuffle::Dungeons).unwrap().is_empty(), "the Well alone with shuffled entrances: nothing");
        }
        use crate::settings::Value;
        let set = |silver: bool, timed: bool| -> Vec<(u64, Mode)> {
            let mut s: Settings = Settings::default();
            s.set(crate::slice::silver::SETTING, Value::Bool(silver)).unwrap();
            s.set(SETTING, Value::Bool(timed)).unwrap();
            let mut bad: Vec<String> = Vec::new();
            let o: crate::difficulty::Opts = crate::difficulty::read(&s, &mut bad);
            assert!(bad.is_empty(), "{bad:?}");
            super::rooms(o.rooms).unwrap().iter().map(|a| (a.room.id, a.mode)).collect()
        };
        assert_eq!(set(false, false), Vec::new(), "both settings off: no room");
        assert_eq!(set(true, true), Vec::new(), "the shuffle times no room");
        assert_eq!(set(true, false), Vec::new());
        assert_eq!(set(false, true), table().unwrap().iter().map(|a| (a.room.id, a.mode)).collect::<Vec<(u64, Mode)>>());
        assert_eq!(set(false, true), vec![(1, Mode::Timed), (2, Mode::Timed)]);
        let mut bad: Vec<String> = Vec::new();
        let mut s: Settings = Settings::default();
        s.set(SETTING, Value::Bool(true)).unwrap();
        s.set(crate::slice::silver::SETTING, Value::Bool(true)).unwrap();
        assert!(!crate::difficulty::read(&s, &mut bad).gems && bad.is_empty(), "with the shuffle on the timed rooms are off");
    }

    #[test]
    fn a_room_is_built_from_its_table_row_and_the_map() {
        let k: SilverRoom = silver_rooms::load_rooms().unwrap().remove(0);
        let (ys, yd): (Byml, Byml) = pair();
        let mut no_graph = |_: &str| -> Res<Vec<u8>> { Err(E::Format("no graph")) };
        let own: SilverRoom = SilverRoom { target: Target::Chest { chest_hash: CHEST }, ..k.clone() };
        let r: Room = room_of(&own, &ys, &yd, &mut no_graph).unwrap();
        assert_eq!((r.id, r.map.as_str(), r.chest, r.reward.clone(), r.hide, r.shrink), (1, "KokiriForest_Child", Some(CHEST), Reward::Chest, LEDGE_DEPTH, HIDDEN_SCALE));
        assert_eq!((r.switch, r.switch_rotate, r.counter, r.gems.clone()), ([-81.44, 118.74, 19.26], [0.0, -0.787, 0.0], [-80.45, 121.82, 35.5], k.spots.to_vec()));
        let bare: Room = room_of(&SilverRoom { switch: None, counter: None, ..own.clone() }, &ys, &yd, &mut no_graph).unwrap();
        let sw: SwitchSpot = silver_rooms::default_switch([3.0, 100.0, 12.0], 0.7);
        assert_eq!((bare.switch, bare.switch_rotate[1], bare.counter, bare.shrink), (sw.pos, 0.7, [3.0, 100.0, 12.0], HIDDEN_SCALE), "no switch or counter given: the switch stands before the chest and the counter sits at it");
        assert!(room_of(&SilverRoom { target: Target::Chest { chest_hash: 999 }, ..k.clone() }, &ys, &yd, &mut no_graph).is_err());
        let unknown: String = format!("{:?}", room_of(&SilverRoom { target: Target::Gate { gate_id: "M/g".to_string(), shutter_hash: None, lock: None }, ..k.clone() }, &ys, &yd, &mut no_graph).unwrap_err());
        assert!(unknown.contains("unknown gate M/g"), "{unknown}");
        let mixed: String = format!("{:?}", room_of(&SilverRoom { target: Target::Gate { gate_id: "extra/gate_06".to_string(), shutter_hash: Some(1), lock: None }, ..k.clone() }, &ys, &yd, &mut no_graph).unwrap_err());
        assert!(mixed.contains("mixes a shutter_hash and a missing lock"), "{mixed}");
        let barrier: Room = room_of(&SilverRoom { target: Target::Gate { gate_id: "extra/gate_06".to_string(), shutter_hash: None, lock: None }, ..k }, &ys, &yd, &mut no_graph).unwrap();
        assert!(matches!(barrier.reward, Reward::Barrier(ref ps) if !ps.is_empty()), "{:?}", barrier.reward);
        assert_eq!(centroid(&[[0.0, 1.0, 2.0], [2.0, 3.0, 4.0]]), [1.0, 2.0, 3.0]);
    }

    #[test]
    fn the_kakariko_exit_variant_gets_its_own_leave_event_and_the_race_variant_none() {
        assert_eq!(leave_row(EXIT_EVENT), LEAVE_ROW);
        assert_eq!(leave_row("Dm_SY_BancChangeGo_KakarikoVillage"), "OOTRR_TimedGems_Leave_KakarikoVillage");
        assert_eq!(exit_of("Dm_SY_BancChangeGo_RunningRace_02"), None);
        let mut y: Byml = map(vec![exit(1, "Dm_SY_BancChangeGo_KakarikoVillage"), exit(2, EXIT_EVENT), exit(3, "Dm_SY_BancChangeGo_KakarikoVillage")]);
        assert_eq!(exits_in(&y), vec![EXITS[1], EXITS[0]], "each exit kind once, in map order");
        assert_eq!(leave_exits(&mut y).unwrap(), 3);
        assert!(unstopped(&y).is_empty());
        assert!(exits_in(&y).is_empty(), "after the pass no exit runs a game exit event");
    }

    fn exit(h: u64, event: &str) -> Node {
        let mut n: Node = actor(EXIT_ACTOR, h, [0.0; 3], [0.0; 3]);
        n.set("Dynamic", Node::Map(vec![(EXIT_KEY.to_string(), Node::Str(event.to_string())), ("NextBancParamNameChild".to_string(), Node::Str("LostWood_Child".to_string()))]));
        n
    }

    #[test]
    fn an_exit_that_would_not_stop_the_countdown_is_reported() {
        let mut y: Byml = map(vec![exit(1, EXIT_EVENT), exit(2, "Dm_SY_BancChangeGo_RunningRace_02"), exit(3, EXIT_EVENT)]);
        assert_eq!(unstopped(&y).len(), 3);
        leave_exits(&mut y).unwrap();
        assert_eq!(unstopped(&y), vec!["Dm_SY_BancChangeGo_RunningRace_02".to_string()], "a variant exit is left alone, so the stage refuses its map");
        let mut all: Byml = map(vec![exit(1, EXIT_EVENT), exit(2, EXIT_EVENT)]);
        leave_exits(&mut all).unwrap();
        assert!(unstopped(&all).is_empty());
    }

    #[test]
    fn plain_exits_of_a_room_map_stop_the_countdown_and_variants_are_left_alone() {
        let mut y: Byml = map(vec![exit(1, EXIT_EVENT), exit(2, "Dm_SY_BancChangeGo_RunningRace_02"), actor("Other", 3, [0.0; 3], [0.0; 3]), exit(4, EXIT_EVENT)]);
        let before: Node = y.root.clone();
        assert_eq!(leave_exits(&mut y).unwrap(), 2);
        let ev = |h: u64| -> String { actors(&y).iter().find(|a| hash_of(a) == Some(h)).and_then(|a| a.get("Dynamic")).and_then(|d| d.get(EXIT_KEY)).and_then(|v| v.as_str()).unwrap_or("").to_string() };
        assert_eq!((ev(1), ev(2), ev(4)), (LEAVE_ROW.to_string(), "Dm_SY_BancChangeGo_RunningRace_02".to_string(), LEAVE_ROW.to_string()));
        for (a, b) in actors(&y).iter().zip(before.get("Actors").unwrap().as_arr().unwrap()) {
            assert_eq!(a.get("Translate"), b.get("Translate"));
            assert_eq!(a.get("Dynamic").and_then(|d| d.get("NextBancParamNameChild")), b.get("Dynamic").and_then(|d| d.get("NextBancParamNameChild")), "only the exit event changes, the destination stays");
        }
        assert_eq!(actors(&y)[2], before.get("Actors").unwrap().as_arr().unwrap()[2]);
        assert_eq!(leave_exits(&mut y).unwrap(), 0, "a second pass changes nothing");
    }

    #[test]
    fn the_respawning_rupee_changes_only_its_data_setting_and_its_death_file() {
        let mut base: Node = Node::Map(Vec::new());
        base.set("Components", Node::Map(vec![("ActorGameDataSetting".to_string(), Node::Str(NO_RESPAWN.to_string())), (DEATH_KEY.to_string(), Node::Str(format!("?{DEATH_BASE}")))]));
        let raw: Vec<u8> = Byml { root: base, version: 7, big: false }.write().unwrap();
        let y: Byml = Byml::parse(&token_param(&raw).unwrap()).unwrap();
        assert_eq!(y.root.get("$parent").and_then(|v| v.as_str()), Some("Work/Actor/Obj_RupeeToken_Silver.engine__actor__ActorParam.gyml"));
        let c: &Node = y.root.get("Components").unwrap();
        assert_eq!(c.get("ActorGameDataSetting").and_then(|v| v.as_str()), Some(ALWAYS_RESPAWN));
        assert_eq!(c.get(DEATH_KEY).and_then(|v| v.as_str()), Some(format!("?{DEATH_OWN}").as_str()));
        if let Node::Map(m) = c {
            assert_eq!(m.len(), 2);
        }
        let mut other: Node = Node::Map(Vec::new());
        other.set("Components", Node::Map(Vec::new()));
        assert!(token_param(&Byml { root: other, version: 7, big: false }.write().unwrap()).is_err());
    }

    #[test]
    fn the_rupee_death_table_keeps_a_picked_up_rupee_respawnable_as_the_fountain_fairy() {
        let mut cell: Node = Node::Map(Vec::new());
        cell.set("$type", Node::Str(respawn::CELL_TYPE.to_string()));
        cell.set("IsEmitDeathEffect", Node::Bool(true));
        let mut root: Node = Node::Map(Vec::new());
        root.set("$parent", Node::Str("Work/Default".to_string()));
        root.set(respawn::CELLS, Node::Map(vec![("PickedUp___Data".to_string(), cell)]));
        let raw: Vec<u8> = Byml { root, version: 7, big: false }.write().unwrap();
        let out: Vec<u8> = token_table(&raw).unwrap();
        let y: Byml = Byml::parse(&out).unwrap();
        let p: &Node = y.root.get(respawn::CELLS).and_then(|c| c.get("PickedUp___Data")).unwrap();
        assert_eq!(p.get("IsEmitDeathEffect"), Some(&Node::Bool(true)));
        assert_eq!(p.get(respawn::KEPT), Some(&Node::Bool(false)));
        assert_eq!(y.root.get(respawn::CELLS).and_then(|c| c.get("LifeDepleted___Data")).and_then(|c| c.get(respawn::SAVED)), Some(&Node::Bool(false)));
        assert_eq!((cells(&raw).unwrap(), cells(&out).unwrap()), (1, 2));
        let mut t: Rst = Rst { version: 1, name_len: 160, crc: Vec::new(), names: Vec::new() };
        t.set_size("System/T.bgyml", 6000).unwrap();
        let sz: u32 = table_size(&t, "System/T.bgyml", &raw, &out).unwrap();
        assert!(sz as u64 >= 6000 + CELL_COST + FILE_MARGIN + (out.len() - raw.len()) as u64);
        assert!(token_death(&raw).is_err());
        let d: Byml = Byml::parse(&token_death(work(&respawn::file(DEATH_TABLE_BASE)).as_bytes()).unwrap()).unwrap();
        assert_eq!(d.root.get("$parent").and_then(|v| v.as_str()), Some(work(DEATH_BASE).as_str()));
        assert_eq!(d.root.get(PROCEDURES).and_then(|v| v.as_str()), Some(work(&respawn::file(TOKEN)).as_str()));
    }

    #[test]
    fn the_setting_number_is_its_own_and_the_setting_follows_enhanced_enemies() {
        let sc: crate::settings::model::Schema = crate::settings::list::build();
        let same: Vec<&str> = sc.settings.iter().filter(|x| x.num == NUM).map(|x| x.id.as_str()).collect();
        assert_eq!(same, vec![SETTING], "setting number {NUM} is used once");
        assert!(crate::settings::list::retired_num(NUM).is_none());
        assert!(sc.problems().is_empty(), "{:?}", sc.problems());
        let at = |id: &str| -> usize { sc.settings.iter().position(|x| x.id == id).unwrap() };
        assert!(at(SETTING) > at(crate::difficulty::enhance_enemies::SETTING));
    }

    #[test]
    fn the_setting_is_off_by_default_and_reads_back() {
        use crate::settings::{Settings, Value};
        let mut bad: Vec<String> = Vec::new();
        let o: crate::difficulty::Opts = crate::difficulty::read(&Settings::default(), &mut bad);
        assert!(!o.gems && !o.any());
        let mut s: Settings = Settings::default();
        s.set(SETTING, Value::Bool(true)).unwrap();
        let back: Settings = Settings::decode(&s.encode().unwrap()).unwrap().settings;
        let o: crate::difficulty::Opts = crate::difficulty::read(&back, &mut bad);
        assert!(bad.is_empty() && o.gems && o.any() && !o.packs());
        assert!(o.notes().contains(&NOTE.to_string()));
    }

    fn dump() -> Option<PB> {
        let p: PB = std::env::var_os("OOTRR_ROMFS").map(PB::from)?;
        if p.is_dir() { Some(p) } else { None }
    }

    fn none(_p: &str) -> Option<Vec<u8>> {
        None
    }

    fn input_of(a: &Ainb, i: usize, name: &str) -> crate::ainb::Input {
        a.input(BOOL, a.find_in(i, BOOL, name).unwrap()).unwrap()
    }

    fn raw(rf: &mut Romfs, p: &str) -> Vec<u8> {
        let z: Vec<u8> = rf.read(p).unwrap();
        rf.zs.decompress(&z).unwrap()
    }

    fn walk(f: &Flow, from: u16) -> Vec<(String, bool)> {
        let mut out: Vec<(String, bool)> = Vec::new();
        let mut todo: Vec<(u16, bool, Vec<u16>)> = vec![(from, false, Vec::new())];
        while let Some((at, stopped, seen)) = todo.pop() {
            if at == NONE {
                out.push(("end".to_string(), stopped));
                continue;
            }
            if seen.contains(&at) || seen.len() > 400 {
                out.push(("loop".to_string(), stopped));
                continue;
            }
            let mut seen: Vec<u16> = seen;
            seen.push(at);
            match &f.events[at as usize].kind {
                Ev::Action { next, actor, act, .. } => {
                    let s: bool = stopped || f.actors[*actor as usize].actions[*act as usize] == TIMER_STOP;
                    todo.push((*next, s, seen));
                }
                Ev::Switch { cases, .. } => {
                    for c in cases {
                        todo.push((c.ev, stopped, seen.clone()));
                    }
                    if !cases.iter().any(|c| c.val == 1) || !cases.iter().any(|c| c.val == 0) {
                        out.push(("end".to_string(), stopped));
                    }
                }
                Ev::Fork { join, .. } => todo.push((*join, stopped, seen)),
                Ev::Join { next } => todo.push((*next, stopped, seen)),
                Ev::Sub { next, flow, entry, .. } => {
                    if *next == NONE {
                        out.push((format!("sub {flow}:{entry}"), stopped));
                    } else {
                        todo.push((*next, stopped, seen));
                    }
                }
                Ev::SubSwitch { cases, .. } => {
                    for c in cases {
                        todo.push((c.ev, stopped, seen.clone()));
                    }
                }
                Ev::Label { hash } => out.push((format!("label {hash:x}"), stopped)),
            }
        }
        out
    }

    #[test]
    fn the_game_files_take_the_room_the_timer_and_the_respawning_rupee() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        for k in [TOKEN_BASE, COUNTER_BASE, SWITCH, "Obj_TBox_A_02_NoBake", REQUEST, ANCHOR] {
            assert!(rf.has(&pack_of(k)).unwrap(), "{k} has a pack");
        }
        let outs: Vec<Out> = stage(&mut rf, &none, &table().unwrap(), Shuffle::Off).unwrap();
        let rooms: Vec<Room> = shipped(&mut rf, &none).unwrap();
        let r: &Room = &rooms[0];
        assert!(check(&rooms).is_ok());
        assert_eq!((r.gems.len(), r.seconds, r.chest, r.guard, r.hide, r.shrink), (COUNTER_HOLDS, 20.0, Some(KOKIRI_SWORD_CHEST), Guard::None, LEDGE_DEPTH, HIDDEN_SCALE));
        assert_eq!((r.switch, r.switch_rotate, r.counter), ([-81.44, 118.74, 19.26], [0.0, -0.787, 0.0], [-80.45, 121.82, 35.5]));
        assert_eq!(names(r, None, 0).saved, "Ootrr_Gems_KokiriForest_Child_0000000000000001");
        let w: &Room = &rooms[1];
        assert_eq!((w.gems.len(), w.seconds, w.chest, w.room, w.hide, w.shrink, w.unshuffled), (COUNTER_HOLDS, 20.0, None, Some(6), HIDE_DEPTH, 1.0, true));
        assert_eq!((w.switch, w.switch_rotate, w.counter), ([28.6, 100.0, -36.1], [0.0; 3], [26.3, 100.0, -23.5]));
        assert_eq!(names(w, None, 0).saved, "Ootrr_Gems_BottomOfTheWell_0000000000000002");
        let paths: Vec<&str> = outs.iter().map(|o| o.path.as_str()).collect();
        assert!(paths.contains(&file(r, "Static").as_str()) && paths.contains(&file(r, "Dynamic").as_str()) && paths.contains(&TIMER_FLOW) && paths.contains(&SETTING_TABLE));
        let read = |rf: &mut Romfs, path: &str| -> (Byml, Byml) {
            let o: &Out = outs.iter().find(|o| o.path == path).unwrap();
            (rf.read_byml(path).unwrap(), Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap())
        };
        let (was_s, now_s): (Byml, Byml) = read(&mut rf, &file(r, "Static"));
        let (was_d, now_d): (Byml, Byml) = read(&mut rf, &file(r, "Dynamic"));
        let old: &Node = actors(&was_d).iter().find(|a| hash_of(a) == Some(KOKIRI_SWORD_CHEST)).unwrap();
        let moved: &Node = actors(&now_s).iter().find(|a| hash_of(a) == Some(KOKIRI_SWORD_CHEST)).unwrap();
        assert_eq!(text(moved, "Gyaml"), "Obj_TBox_A_02_NoBake");
        assert_eq!(moved.get("Dynamic"), old.get("Dynamic"));
        assert_eq!(moved.get("Translate"), old.get("Translate"));
        assert_eq!(actors(&now_d).len(), actors(&was_d).len() - 1);
        let mut kept: Vec<Node> = actors(&now_s)[..actors(&was_s).len()].to_vec();
        for k in kept.iter_mut().filter(|a| text(a, "Gyaml") == EXIT_ACTOR) {
            if let Some(d) = k.get_mut("Dynamic") {
                if d.get(EXIT_KEY).and_then(|v| v.as_str()) == Some(LEAVE_ROW) {
                    d.set(EXIT_KEY, Node::Str(EXIT_EVENT.to_string()));
                }
            }
        }
        assert_eq!(kept.as_slice(), actors(&was_s), "old actors untouched but for the exits' event");
        let g: &Out = outs.iter().find(|o| o.path.starts_with("Logic/Gimmick_TimedGems_01_")).unwrap();
        let a: Ainb = Ainb::parse(&g.z).unwrap();
        assert!(audit(&a).is_empty());
        let sw: usize = a.find_els(SWITCH_NODE).into_iter().find(|&i| a.prop_str(i, NAME).is_some_and(|n| n.starts_with(SWITCH))).unwrap();
        let gems: Vec<usize> = (0..a.els.len()).filter(|&i| a.el_name(i) == NODE && a.prop_str(i, NAME).is_some_and(|n| n.starts_with(TOKEN))).collect();
        assert_eq!(gems.len(), COUNTER_HOLDS);
        let counter: usize = a.find_els(COUNTER_NODE)[0];
        let shown: crate::ainb::Input = input_of(&a, counter, "TokenVisible");
        assert_eq!((a.el_name(shown.src as usize), shown.plug), (OR, 0));
        let wait: usize = input_of(&a, shown.src as usize, "BoolMulti").src as usize;
        assert_eq!(a.el_name(wait), DELAY);
        assert_eq!(input_of(&a, wait, "Bool").src as usize, sw);
        let reads = |a: &Ainb, i: usize| -> Vec<(usize, i16)> {
            let x: crate::ainb::Input = input_of(a, i, "BoolMulti");
            if x.src >= 0 {
                return vec![(x.src as usize, x.plug)];
            }
            let start: usize = (-100 - x.src as i32) as usize;
            (start..start + x.plug as usize).map(|j| (u16::from_le_bytes([a.multi[8 * j], a.multi[8 * j + 1]]) as usize, i16::from_le_bytes([a.multi[8 * j + 2], a.multi[8 * j + 3]]))).collect()
        };
        for &i in &gems {
            let c: crate::ainb::Input = input_of(&a, i, CREATE);
            assert_eq!(a.el_name(c.src as usize), AND, "a rupee is created while the switch is down and the puzzle is not finished");
            assert!(reads(&a, c.src as usize).iter().any(|(s, _)| *s == sw));
            let r: crate::ainb::Input = input_of(&a, i, RESPAWN);
            assert_eq!(a.el_name(r.src as usize), AND);
            assert!(reads(&a, r.src as usize).iter().any(|(s, _)| a.el_name(*s) == PULSE), "the respawn is a pulse, as the fairy fountain's");
            let del: crate::ainb::Input = input_of(&a, i, DELETE);
            assert_eq!((a.el_name(del.src as usize), del.plug), (OR, 1), "a rupee is deleted on a time-out or after a win");
            let why: Vec<(usize, i16)> = reads(&a, del.src as usize);
            assert_eq!((a.el_name(why[0].0), why[0].1), (AND, 1), "the switch popped up unsolved");
            assert_eq!((a.el_name(why[1].0), why[1].1), (DELAY, 0), "or the win, two seconds on, so no collected rupee stays listed");
            let after: crate::ainb::Input = input_of(&a, why[1].0, "Bool");
            assert_eq!((a.el_name(after.src as usize), after.plug), (LATCH, 1), "the delay follows the win latch");
        }
        let boot: crate::ainb::Input = input_of(&a, sw, "BootUp");
        assert_eq!((a.el_name(boot.src as usize), boot.plug), (OR, 1), "the switch is held down once the puzzle is finished");
        let held: Vec<usize> = reads(&a, boot.src as usize).iter().map(|x| x.0).collect();
        let saved: String = saved_flags::name(SAVED_KIND, &r.map, r.id);
        let prior: usize = held.iter().copied().find(|&h| a.el_name(h) == OR).unwrap();
        let before: Vec<usize> = reads(&a, prior).iter().map(|x| x.0).collect();
        assert!(before.iter().any(|&h| a.el_name(h) == GAME_BOOL && a.in_str(h, "GameDataNameBool") == Some(format!("{OPENED}{KOKIRI_SWORD_CHEST}").as_str())), "an opened chest still counts as finished");
        assert!(before.iter().any(|&h| a.el_name(h) == GAME_BOOL && a.in_str(h, "GameDataNameBool") == Some(saved.as_str())), "a saved win counts as finished");
        let sets: Vec<usize> = a.find_els(saved_flags::LOGIC_SET).into_iter().filter(|&i| a.in_str(i, saved_flags::LOGIC_NAME) == Some(saved.as_str())).collect();
        assert_eq!(sets.len(), 1);
        let drive: crate::ainb::Input = a.input(BOOL, a.find_in(sets[0], BOOL, saved_flags::DRIVE).unwrap()).unwrap();
        assert_eq!((a.el_name(drive.src as usize), drive.plug), (LATCH, 1), "saved once the chest has appeared");
        assert_eq!(a.el_name(input_of(&a, drive.src as usize, "BoolMulti").src as usize), REQUEST_NODE);
        let lo: &Out = outs.iter().find(|o| o.path == crate::chest_slot::LIST).unwrap();
        let list: Byml = Byml::parse(&rf.zs.decompress(&lo.z).unwrap()).unwrap();
        assert!(saved_flags::has(&list, &saved));
        assert!(!saved_flags::has(&rf.read_byml(crate::chest_slot::LIST).unwrap(), &saved));
        assert!(held.iter().any(|&h| a.el_name(h) == LATCH));
        let cc: crate::ainb::Input = input_of(&a, counter, CREATE);
        assert_eq!(a.el_name(cc.src as usize), AND, "the counter is created only while the room is not finished");
        let born: Vec<(usize, i16)> = reads(&a, cc.src as usize);
        assert!(born.iter().any(|&(s, _)| a.el_name(s) == DELAY && input_of(&a, s, "Bool").src as usize == sw), "the counter comes just after its rupees");
        assert!(born.iter().any(|&(s, p)| p == 0 && a.el_name(s) == OR && reads(&a, s).iter().any(|x| x.0 == prior)), "a finished room, saved or won, never creates the counter");
        assert_eq!(a.find_els(REQUEST_NODE).len(), 4, "start, stop, appear and the clear on load");
        let t: usize = a.find_els(CHEST_NODE)[0];
        let spawn: crate::ainb::Input = input_of(&a, t, "isSpawnAct");
        assert_eq!(a.el_name(spawn.src as usize), REQUEST_NODE);
        assert_eq!(spawn.plug, EVENT_BOOL);
        let fo: &Out = outs.iter().find(|o| o.path == TIMER_FLOW).unwrap();
        let fb: Bf = Bf::parse(&rf.zs.decompress(&fo.z).unwrap()).unwrap();
        let f: &Flow = &fb.flows[0];
        let start: &FlowEntry = f.entries.iter().find(|e| e.name == start_row(r)).unwrap();
        match &f.events[start.main as usize].kind {
            Ev::Action { params: Some(p), .. } => assert!(p.items.iter().any(|(k, v)| k == "TimerLimit" && *v == Val::Int(1200))),
            other => panic!("{other:?}"),
        }
        assert!(f.entries.iter().any(|e| e.name == STOP_ROW));
        let entry = |f: &Flow, n: &str| -> u16 { f.entries.iter().find(|e| e.name == n).unwrap().main };
        let stop_main: u16 = entry(f, STOP_ROW);
        let clear: Vec<(String, bool)> = walk(f, entry(f, CLEAR_ROW));
        assert!(clear.iter().any(|(end, stopped)| end == "end" && *stopped), "a shown countdown is stopped and hidden");
        assert!(clear.iter().any(|(end, stopped)| end == "end" && !*stopped), "no countdown, nothing to do");
        assert!(clear.iter().all(|(end, _)| end == "end"));
        match &f.events[entry(f, CLEAR_ROW) as usize].kind {
            Ev::Switch { cases, actor, query, .. } => {
                assert_eq!(f.actors[*actor as usize].queries[*query as usize], COUNTING);
                assert_eq!(cases.iter().find(|c| c.val == 0).map(|c| c.ev), Some(stop_main), "case 0 is true");
            }
            other => panic!("{other:?}"),
        }
        let leave: Vec<(String, bool)> = walk(f, entry(f, LEAVE_ROW));
        let go: String = format!("sub {EXIT_FLOW}:{EXIT_ENTRY}");
        assert!(leave.iter().all(|(end, _)| *end == go), "every way out goes on with the game's own exit: {leave:?}");
        assert!(leave.iter().any(|(_, s)| *s) && leave.iter().any(|(_, s)| !*s));
        let sub: &Ev = f.events.iter().map(|e| &e.kind).find(|k| matches!(k, Ev::Sub { flow, .. } if flow == EXIT_FLOW)).unwrap();
        if let Ev::Sub { params: Some(p), .. } = sub {
            for k in EXIT_ARGS {
                assert!(p.items.iter().any(|(n, v)| n == k && *v == Val::Arg(k.to_string())), "{k} is passed on as the exit gave it");
            }
        }
        let vanilla_exit: Bf = Bf::parse(&raw(&mut rf, &format!("Event/EventFlow/{EXIT_FLOW}.bfevfl.zs"))).unwrap();
        assert!(vanilla_exit.flows[0].entries.iter().any(|e| e.name == EXIT_ENTRY));
        for (i, e) in f.events.iter().enumerate().filter(|(_, e)| matches!(&e.kind, Ev::Sub { flow, .. } if flow == EXIT_FLOW)) {
            assert!(i > 0 && matches!(&e.kind, Ev::Sub { next, .. } if *next == NONE));
        }
        let ex: Vec<&Node> = actors(&now_s).iter().chain(actors(&now_d).iter()).filter(|a| text(a, "Gyaml") == EXIT_ACTOR).collect();
        let was_ex: usize = actors(&was_s).iter().chain(actors(&was_d).iter()).filter(|a| text(a, "Gyaml") == EXIT_ACTOR && a.get("Dynamic").and_then(|d| d.get(EXIT_KEY)).and_then(|v| v.as_str()) == Some(EXIT_EVENT)).count();
        assert_eq!(was_ex, 3, "Kokiri Forest has three exits: the Deku Tree, the Lost Woods and the bridge to the field");
        assert_eq!(ex.iter().filter(|a| a.get("Dynamic").and_then(|d| d.get(EXIT_KEY)).and_then(|v| v.as_str()) == Some(LEAVE_ROW)).count(), was_ex);
        assert!(ex.iter().all(|a| a.get("Dynamic").and_then(|d| d.get(EXIT_KEY)).and_then(|v| v.as_str()) != Some(EXIT_EVENT)));
        let cl: usize = a.find_els(REQUEST_NODE).into_iter().find(|&i| a.prop_str(i, NAME).is_some_and(|n| n == names(r, Some("Obj_TBox_A_02_NoBake"), COUNTER_HOLDS).clear)).unwrap();
        let trig: crate::ainb::Input = input_of(&a, cl, "EventRequestTrigger");
        assert_eq!(a.el_name(trig.src as usize), DELAY, "the clear waits a second after the room loads");
        assert_eq!(a.el_name(input_of(&a, trig.src as usize, "Bool").src as usize), OR);
        let wo: &Out = outs.iter().find(|o| o.path == WARP_FLOW).unwrap();
        let wb: Bf = Bf::parse(&rf.zs.decompress(&wo.z).unwrap()).unwrap();
        let wv: Bf = Bf::parse(&raw(&mut rf, WARP_FLOW)).unwrap();
        let (w, v): (&Flow, &Flow) = (&wb.flows[0], &wv.flows[0]);
        let ends = |f: &Flow| -> Vec<String> {
            let mut x: Vec<String> = walk(f, entry(f, WARP_ENTRY)).into_iter().map(|e| e.0).collect();
            x.sort();
            x.dedup();
            x
        };
        assert_eq!(ends(w), ends(v), "the warp check still ends where the game's does");
        let wp: Vec<(String, bool)> = walk(w, entry(w, WARP_ENTRY));
        assert!(wp.iter().any(|(_, s)| *s), "a warp now stops a countdown that is not the trade's or the race's");
        let changed: Vec<usize> = (0..v.events.len()).filter(|&i| v.events[i] != w.events[i]).collect();
        assert_eq!(changed.len(), 1, "only the race test's no-race case moves");
        for (i, e) in w.entries.iter().enumerate() {
            assert_eq!(e, &v.entries[i]);
        }
        let mut again: Flow = w.clone();
        assert_eq!(warp_check(&mut again).unwrap(), 0, "a second patch is refused");
        assert_eq!(&again, w);
        let mut twice: Flow = f.clone();
        assert_eq!(timer_entries(&mut twice, &[(start_row(r), frames(r))], &EXITS).unwrap(), 0);
        let (_, now_a): (Byml, Byml) = read(&mut rf, ANALYZED_TABLE);
        let lr: &Node = now_a.root.as_arr().unwrap().iter().find(|x| text(x, ROW_ID) == LEAVE_ROW).unwrap();
        assert_eq!(lr.get(SUB_LIST), Some(&Node::Arr(vec![Node::Str(EXIT_FLOW.to_string())])), "the exit flow is loaded with the leave event");
        let (was_t, now_t0): (Byml, Byml) = read(&mut rf, SETTING_TABLE);
        let row_of = |y: &Byml, id: &str| -> Node { y.root.as_arr().unwrap().iter().find(|x| text(x, ROW_ID) == id).unwrap().clone() };
        let mut lt: Node = row_of(&now_t0, LEAVE_ROW);
        assert_eq!((text(&lt, "FlowchartFileName"), text(&lt, "EntryPointName")), (TIMER_CHART, LEAVE_ROW));
        lt.set("FlowchartFileName", Node::Str(format!("Work/Event/EventFlow/{EXIT_FLOW}.evfc")));
        lt.set(ROW_ID, Node::Str(EXIT_EVENT.to_string()));
        let mut base: Node = row_of(&was_t, EXIT_EVENT);
        base.set("EntryPointName", Node::Str(LEAVE_ROW.to_string()));
        assert_eq!(lt, base, "the leave row is the game's exit row with our flow and entry");
        for id in [start_row(r), STOP_ROW.to_string(), CLEAR_ROW.to_string()] {
            assert!(now_a.root.as_arr().unwrap().iter().any(|x| text(x, ROW_ID) == id), "{id} has an analyzed row, as every game event does");
        }
        let (_, now_t): (Byml, Byml) = read(&mut rf, SETTING_TABLE);
        for id in [start_row(r), STOP_ROW.to_string(), CLEAR_ROW.to_string()] {
            let row: &Node = now_t.root.as_arr().unwrap().iter().find(|x| text(x, ROW_ID) == id).unwrap();
            assert_eq!(text(row, "EntryPointName"), id);
            assert!(text(row, "EventSettingComponentList").contains("NoPauseEvent"));
            assert_eq!(text(row, "FlowchartFileName"), TIMER_CHART);
        }
        let mut table: Rst = rsizetable::load(&mut rf).unwrap();
        let m: Made = token_class(&mut rf, &none, &table).unwrap();
        let pk: &Out = m.outs.iter().find(|o| o.path == pack_of(TOKEN)).unwrap();
        let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&pk.z).unwrap()).unwrap();
        assert!(es.iter().any(|e| e.name == actor_file(TOKEN)));
        let dp: Byml = Byml::parse(&es.iter().find(|e| e.name == DEATH_OWN).unwrap().data).unwrap();
        assert_eq!(dp.root.get(PROCEDURES).and_then(|v| v.as_str()), Some(work(&respawn::file(TOKEN)).as_str()));
        let dt: &Out = m.outs.iter().find(|o| o.path == respawn::file(TOKEN)).unwrap();
        let ty: Byml = Byml::parse(&dt.z).unwrap();
        for r in RETRY_CELLS {
            let c: &Node = ty.root.get(respawn::CELLS).and_then(|c| c.get(&format!("{r}___Data"))).unwrap();
            assert_eq!((c.get(respawn::KEPT), c.get(respawn::SAVED)), (Some(&Node::Bool(false)), Some(&Node::Bool(false))));
        }
        let peer: Vec<u8> = rf.read(&respawn::file(DEATH_TABLE_BASE)).unwrap();
        assert_eq!(cells(&dt.z).unwrap(), cells(&peer).unwrap() + 1);
        let want: u32 = m.sizes.iter().find(|x| x.0 == respawn::file(TOKEN)).unwrap().1;
        assert!(want as u64 >= table.get(&respawn::file(DEATH_TABLE_BASE)).unwrap() as u64 + CELL_COST + FILE_MARGIN);
        assert!(m.sizes.iter().any(|x| x.0 == DEATH_OWN));
        assert!(m.outs.iter().any(|o| o.path == ACTOR_INFO) && m.outs.iter().any(|o| o.path == TAG));
        assert!(sized(&mut rf, &mut table, &m).unwrap() >= 2);
        let c: Made = counter_class(&mut rf, &none, &table).unwrap();
        let cp: &Out = c.outs.iter().find(|o| o.path == pack_of(COUNTER)).unwrap();
        let ces: Vec<Entry> = sarc::parse(&rf.zs.decompress(&cp.z).unwrap()).unwrap();
        let own: Vec<&Entry> = ces.iter().filter(|e| e.name.contains(COUNTER)).collect();
        assert_eq!(own.len(), 3, "actor file, parameter table and pace");
        let ca: Byml = Byml::parse(&ces.iter().find(|e| e.name == actor_file(COUNTER)).unwrap().data).unwrap();
        assert_eq!(ca.root.get("$parent").and_then(|v| v.as_str()), Some(work(&actor_file(COUNTER_BASE)).as_str()));
        let ct: Byml = Byml::parse(&ces.iter().find(|e| e.name == counter_file(COUNTER_TABLE, COUNTER, COUNTER_TABLE_KIND)).unwrap().data).unwrap();
        assert_eq!(ct.root.get("Components").and_then(|c| c.get(PACE)).and_then(|v| v.as_str()), Some(format!("?{}", counter_file(&pace_dir(), COUNTER, PACE_KIND)).as_str()));
        let cv: Byml = Byml::parse(&ces.iter().find(|e| e.name == counter_file(&pace_dir(), COUNTER, PACE_KIND)).unwrap().data).unwrap();
        assert_eq!(cv.root.get("FirstTimeStartOffsetFrame"), Some(&Node::F32(1.0)), "the game waits 120 frames before a first reveal");
        assert_eq!(cv.root.get("TokenOffsetFrame"), Some(&Node::F32(2.0)));
        for e in own {
            assert!(c.sizes.iter().any(|x| x.0 == e.name && x.1 as usize > e.data.len()));
        }
        assert!(c.sizes.iter().any(|x| x.0 == pack_of(COUNTER)));
        assert!(c.outs.iter().any(|o| o.path == ACTOR_INFO) && c.outs.iter().any(|o| o.path == GAME_ACTOR_INFO) && c.outs.iter().any(|o| o.path == TAG));
        let again: Vec<Out> = stage(&mut rf, &none, &super::rooms(super::SHIPPED).unwrap(), Shuffle::Off).unwrap();
        assert!(outs.iter().zip(again.iter()).all(|(x, y)| x.path == y.path && x.z == y.z));
    }

    fn sources(a: &Ainb, i: usize) -> Vec<(usize, i16)> {
        let x: crate::ainb::Input = input_of(a, i, "BoolMulti");
        if x.src >= 0 {
            return vec![(x.src as usize, x.plug)];
        }
        let start: usize = (-100 - x.src as i32) as usize;
        (start..start + x.plug as usize).map(|j| (u16::from_le_bytes([a.multi[8 * j], a.multi[8 * j + 1]]) as usize, i16::from_le_bytes([a.multi[8 * j + 2], a.multi[8 * j + 3]]))).collect()
    }

    fn named(a: &Ainb, k: &str) -> Vec<usize> {
        (0..a.els.len()).filter(|&i| a.el_name(i) == NODE && a.prop_str(i, NAME).is_some_and(|n| n.starts_with(k))).collect()
    }

    #[test]
    fn untimed_rooms_take_no_switch_no_countdown_and_a_won_room_spawns_no_rupee() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let table: Vec<ActiveRoom> = vec![mode_of(1, Mode::Untimed), mode_of(2, Mode::Untimed)];
        let outs: Vec<Out> = stage(&mut rf, &none, &table, Shuffle::Dungeons).unwrap();
        let paths: Vec<&str> = outs.iter().map(|o| o.path.as_str()).collect();
        for p in [TIMER_FLOW, WARP_FLOW, SETTING_TABLE, ANALYZED_TABLE] {
            assert!(!paths.contains(&p), "{p} is not edited without a timed room");
        }
        let rooms: Vec<Room> = resolve(&mut rf, &none, &untimed(&table)).unwrap();
        assert_eq!(rooms.len(), 2, "the Well stays in with shuffled entrances: no countdown to carry out");
        let lo: &Out = outs.iter().find(|o| o.path == crate::chest_slot::LIST).unwrap();
        let list: Byml = Byml::parse(&rf.zs.decompress(&lo.z).unwrap()).unwrap();
        let count = |y: &Byml, k: &str| -> usize { actors(y).iter().filter(|a| text(a, "Gyaml") == k).count() };
        for (r, act) in rooms.iter().zip(table.iter()) {
            let won: String = silver_rooms::won_flag(&act.room);
            assert!(saved_flags::has(&list, &won), "{won} is a saved flag");
            assert!(paths.contains(&file(r, "Static").as_str()));
            for kind in ["Static", "Dynamic"] {
                let Some(o) = outs.iter().find(|o| o.path == file(r, kind)) else {
                    continue;
                };
                let was: Byml = rf.read_byml(&o.path).unwrap();
                let now: Byml = Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
                assert_eq!(count(&now, SWITCH), count(&was, SWITCH), "no floor switch in {}", r.map);
                assert_eq!((count(&now, TOKEN), count(&now, COUNTER)), (0, 0));
                let leaves: usize = actors(&now).iter().filter(|a| text(a, "Gyaml") == EXIT_ACTOR && a.get("Dynamic").and_then(|d| d.get(EXIT_KEY)).and_then(|v| v.as_str()).is_some_and(|e| e.starts_with(LEAVE_ROW))).count();
                assert_eq!(leaves, 0, "the exits of {} run the game's events", r.map);
                let timers: usize = actors(&now).iter().filter(|a| a.get("Dynamic").and_then(|d| d.get(REQUEST_KEY)).and_then(|v| v.as_str()).is_some_and(|e| e.starts_with("OOTRR_TimedGems"))).count();
                assert_eq!(timers, 0);
                if kind == "Static" {
                    assert_eq!(count(&now, TOKEN_BASE) - count(&was, TOKEN_BASE), COUNTER_HOLDS);
                    assert_eq!(count(&now, COUNTER_BASE) - count(&was, COUNTER_BASE), 1);
                }
            }
            let tag: String = format!("Logic/{PREFIX}{:02}_", r.id);
            let g: &Out = outs.iter().find(|o| o.path.starts_with(&tag)).unwrap();
            let a: Ainb = Ainb::parse(&g.z).unwrap();
            assert!(audit(&a).is_empty(), "{:?}", audit(&a));
            assert!(named(&a, SWITCH).is_empty() && named(&a, TOKEN).is_empty());
            let gems: Vec<usize> = named(&a, TOKEN_BASE);
            assert_eq!(gems.len(), COUNTER_HOLDS);
            assert_eq!(a.find_els(COUNTER_NODE).len(), 1);
            let counter: usize = a.find_els(COUNTER_NODE)[0];
            let open: usize = input_of(&a, counter, CREATE).src as usize;
            let pin: crate::ainb::Input = input_of(&a, open, "BoolMulti");
            let prior: (usize, i16) = (pin.src as usize, pin.plug);
            for &i in gems.iter().chain([counter].iter()) {
                let c: crate::ainb::Input = input_of(&a, i, CREATE);
                assert_eq!((c.src as usize, c.plug, a.el_name(open)), (open, 0, OR), "created only while the room is not won");
                let d: crate::ainb::Input = input_of(&a, i, DELETE);
                assert_eq!((d.src as usize, d.plug), (open, 1), "and gone once it is");
            }
            let reads_won = |i: usize| -> bool { a.el_name(i) == GAME_BOOL && a.in_str(i, "GameDataNameBool") == Some(won.as_str()) };
            let sets: Vec<usize> = a.find_els(saved_flags::LOGIC_SET).into_iter().filter(|&i| a.in_str(i, saved_flags::LOGIC_NAME) == Some(won.as_str())).collect();
            assert_eq!(sets.len(), 1);
            let drive: crate::ainb::Input = a.input(BOOL, a.find_in(sets[0], BOOL, saved_flags::DRIVE).unwrap()).unwrap();
            assert_eq!((a.el_name(drive.src as usize), drive.plug), (LATCH, 1));
            let latched: usize = input_of(&a, drive.src as usize, "BoolMulti").src as usize;
            match &r.reward {
                Reward::Chest => {
                    assert_eq!(a.el_name(prior.0), OR);
                    let before: Vec<(usize, i16)> = sources(&a, prior.0);
                    assert!(before.iter().any(|&(s, _)| reads_won(s)), "a saved win counts as won");
                    assert!(before.iter().any(|&(s, _)| a.el_name(s) == GAME_BOOL && a.in_str(s, "GameDataNameBool") == Some(format!("{OPENED}{KOKIRI_SWORD_CHEST}").as_str())), "an opened chest too");
                    assert_eq!(a.el_name(latched), REQUEST_NODE, "saved once the chest has appeared");
                    assert_eq!(a.find_els(REQUEST_NODE).len(), 1, "the appear event only");
                    let trig: crate::ainb::Input = input_of(&a, latched, "EventRequestTrigger");
                    assert_eq!((a.el_name(trig.src as usize), trig.plug), (LATCH, 1));
                    let taken: usize = input_of(&a, trig.src as usize, "BoolMulti").src as usize;
                    assert!(sources(&a, taken).contains(&(open, 0)), "a room won before never plays the appear event again");
                    let t: usize = a.find_els(CHEST_NODE)[0];
                    let shown: crate::ainb::Input = input_of(&a, t, CREATE);
                    assert_eq!((a.el_name(shown.src as usize), shown.plug), (OR, 1));
                    assert!(sources(&a, shown.src as usize).contains(&prior), "the chest stays once won or opened");
                }
                Reward::Door(d) => {
                    assert!(reads_won(prior.0));
                    assert_eq!(a.el_name(latched), AND, "saved as the last rupee is taken");
                    let all: Vec<(usize, i16)> = sources(&a, latched);
                    assert!(all.contains(&(open, 0)));
                    assert_eq!(all.iter().filter(|(s, p)| gems.contains(s) && *p == 0).count(), COUNTER_HOLDS);
                    assert!(a.find_els(REQUEST_NODE).is_empty() && a.find_els(CHEST_NODE).is_empty());
                    let path: String = crate::difficulty::gems_door::graph_of(&d.module).unwrap();
                    let m: Ainb = Ainb::parse(&outs.iter().find(|o| o.path == path).unwrap().z).unwrap();
                    assert!(audit(&m).is_empty());
                    assert!((0..m.els.len()).any(|i| m.el_name(i) == GAME_BOOL && m.in_str(i, "GameDataNameBool") == Some(won.as_str())), "the door reads the won flag");
                }
                Reward::Barrier(_) => {}
            }
        }
        let again: Vec<Out> = stage(&mut rf, &none, &table, Shuffle::Dungeons).unwrap();
        assert!(outs.len() == again.len() && outs.iter().zip(again.iter()).all(|(x, y)| x.path == y.path && x.z == y.z));
        let alone: Vec<Out> = stage(&mut rf, &none, &[mode_of(1, Mode::Timed)], Shuffle::Off).unwrap();
        let mixed: Vec<Out> = stage(&mut rf, &none, &[mode_of(1, Mode::Timed), mode_of(2, Mode::Untimed)], Shuffle::Off).unwrap();
        for p in [file(&rooms[0], "Static"), file(&rooms[0], "Dynamic"), TIMER_FLOW.to_string(), WARP_FLOW.to_string(), SETTING_TABLE.to_string(), ANALYZED_TABLE.to_string()] {
            let x: &Out = alone.iter().find(|o| o.path == p).unwrap();
            let y: &Out = mixed.iter().find(|o| o.path == p).unwrap();
            assert!(x.z == y.z, "{p}: an untimed room elsewhere leaves the timed room as it was");
        }
        let tag: String = format!("Logic/{PREFIX}01_");
        assert!(alone.iter().find(|o| o.path.starts_with(&tag)).unwrap().z == mixed.iter().find(|o| o.path.starts_with(&tag)).unwrap().z);
        let well: &Out = mixed.iter().find(|o| o.path == file(&rooms[1], "Static")).unwrap();
        let wy: Byml = Byml::parse(&rf.zs.decompress(&well.z).unwrap()).unwrap();
        assert_eq!(count(&wy, SWITCH), count(&rf.read_byml(&well.path).unwrap(), SWITCH), "the untimed Well room beside a timed room gets no switch");
    }

    fn warp_entry(f: &Flow) -> u16 {
        f.entries.iter().find(|e| e.name == WARP_ENTRY).map(|e| e.main).unwrap()
    }

    fn stops_on_a_warp(f: &Flow) -> usize {
        walk(f, warp_entry(f)).iter().filter(|(_, s)| *s).count()
    }

    #[test]
    fn the_warp_check_takes_the_stop_with_the_trade_settings_edits_of_the_same_flow_in_either_order() {
        use crate::open_world::{trade, trade_shuffle};
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let game: Bf = Bf::parse(&raw(&mut rf, WARP_FLOW)).unwrap();
        let ends = |f: &Flow| -> Vec<String> {
            let mut x: Vec<String> = walk(f, warp_entry(f)).into_iter().map(|e| e.0).collect();
            x.sort();
            x.dedup();
            x
        };
        let want: Vec<String> = ends(&game.flows[0]);
        let mut theirs: Bf = game.clone();
        trade::edit(trade::QUEST, &mut theirs).unwrap();
        trade_shuffle::egg(&mut theirs, true).unwrap();
        assert_ne!(theirs, game, "the trade settings do edit this flow");
        assert_eq!(ends(&theirs.flows[0]), want, "the trade settings leave the warp check's ends alone");
        let mut after: Bf = theirs.clone();
        assert_eq!(warp_check(&mut after.flows[0]).unwrap(), 1, "our stop goes in after the trade edits");
        let mut before: Bf = game.clone();
        assert_eq!(warp_check(&mut before.flows[0]).unwrap(), 1);
        trade::edit(trade::QUEST, &mut before).unwrap();
        trade_shuffle::egg(&mut before, true).unwrap();
        for (b, order) in [(&after, "trade first"), (&before, "ours first")] {
            let f: &Flow = &b.flows[0];
            assert_eq!(ends(f), want, "{order}: the warp check ends where the game's does");
            assert_eq!(stops_on_a_warp(f), stops_on_a_warp(&theirs.flows[0]) + 1, "{order}: one more way through the warp check stops a countdown, ours");
            assert!(sound(f).is_empty(), "{order}: {:?}", sound(f));
            let out: Vec<u8> = b.write().unwrap();
            assert_eq!(&Bf::parse(&out).unwrap(), b, "{order}: the flow writes and reads back");
            let mut again: Flow = f.clone();
            assert_eq!(warp_check(&mut again).unwrap(), 0, "{order}: a second patch changes nothing");
        }
        assert_eq!(stops_on_a_warp(&theirs.flows[0]), stops_on_a_warp(&game.flows[0]), "the trade settings add no stop of their own");
    }

    #[test]
    fn every_exit_of_every_room_map_runs_the_stop_before_the_map_change() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let outs: Vec<Out> = stage(&mut rf, &none, &table().unwrap(), Shuffle::Off).unwrap();
        let rooms: Vec<Room> = shipped(&mut rf, &none).unwrap();
        let fo: &Out = outs.iter().find(|o| o.path == TIMER_FLOW).unwrap();
        let b: Bf = Bf::parse(&rf.zs.decompress(&fo.z).unwrap()).unwrap();
        let f: &Flow = &b.flows[0];
        let vanilla_exit: Bf = Bf::parse(&raw(&mut rf, &format!("Event/EventFlow/{EXIT_FLOW}.bfevfl.zs"))).unwrap();
        let now_a: Byml = Byml::parse(&rf.zs.decompress(&outs.iter().find(|o| o.path == ANALYZED_TABLE).unwrap().z).unwrap()).unwrap();
        let now_t: Byml = Byml::parse(&rf.zs.decompress(&outs.iter().find(|o| o.path == SETTING_TABLE).unwrap().z).unwrap()).unwrap();
        for (exit, entry) in EXITS {
            assert!(vanilla_exit.flows[0].entries.iter().any(|e| e.name == entry), "{entry} is an entry of the game's exit flow");
            let row: String = leave_row(exit);
            let leave: u16 = f.entries.iter().find(|e| e.name == row).map(|e| e.main).unwrap();
            let ways: Vec<(String, bool)> = walk(f, leave);
            assert!(ways.iter().all(|(end, _)| *end == format!("sub {EXIT_FLOW}:{entry}")), "every way through {row} goes on to the game's exit: {ways:?}");
            assert!(ways.iter().any(|(_, stopped)| *stopped), "a way through {row} stops the countdown");
            let le: &FlowEntry = f.entries.iter().find(|e| e.name == row).unwrap();
            assert_eq!(le.subs.len(), 1, "{row} lists its one sub-flow call: with an empty list every walk out of the map crashed or froze the game");
            assert!(matches!(&f.events[le.subs[0] as usize].kind, Ev::Sub { flow, entry: e, .. } if flow == EXIT_FLOW && e == entry));
            let st: &Node = now_t.root.as_arr().unwrap().iter().find(|x| text(x, ROW_ID) == row).unwrap();
            assert_eq!((text(st, "FlowchartFileName"), text(st, "EntryPointName")), (TIMER_CHART, row.as_str()));
            let an: &Node = now_a.root.as_arr().unwrap().iter().find(|x| text(x, ROW_ID) == row).unwrap();
            assert_eq!(an.get(SUB_LIST), Some(&Node::Arr(vec![Node::Str(EXIT_FLOW.to_string())])));
        }
        let game_flow: Bf = Bf::parse(&raw(&mut rf, TIMER_FLOW)).unwrap();
        assert!(unlisted_subs(&game_flow.flows[0]).is_empty() && unlisted_subs(f).is_empty(), "{:?}", unlisted_subs(f));
        let wo: &Out = outs.iter().find(|o| o.path == WARP_FLOW).unwrap();
        let wb: Bf = Bf::parse(&rf.zs.decompress(&wo.z).unwrap()).unwrap();
        let wg: Bf = Bf::parse(&raw(&mut rf, WARP_FLOW)).unwrap();
        assert_eq!(unlisted_subs(&wb.flows[0]), unlisted_subs(&wg.flows[0]), "the warp check gains no unlisted sub-flow call");
        let mut broken: Flow = f.clone();
        broken.entries.iter_mut().find(|e| e.name == LEAVE_ROW).unwrap().subs.clear();
        let said: Vec<String> = unlisted_subs(&broken);
        assert_eq!(said.len(), 1, "the check catches the defect that shipped: {said:?}");
        assert!(said[0].contains(LEAVE_ROW));
        let mut n: usize = 0;
        for map in maps_of(&rooms) {
            let r: &Room = rooms.iter().find(|r| r.map == map).unwrap();
            for kind in ["Static", "Dynamic"] {
                let was: Byml = rf.read_byml(&file(r, kind)).unwrap();
                let now: Byml = match outs.iter().find(|o| o.path == file(r, kind)) {
                    Some(o) => Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap(),
                    None => was.clone(),
                };
                let exits: Vec<&Node> = actors(&now).iter().filter(|a| text(a, "Gyaml") == EXIT_ACTOR).collect();
                assert_eq!(exits.len(), actors(&was).iter().filter(|a| text(a, "Gyaml") == EXIT_ACTOR).count(), "{map} {kind}: no exit added or lost");
                assert!(unstopped(&now).is_empty(), "{map} {kind}: every exit names the leave event, not {:?}", unstopped(&now));
                n += exits.len();
            }
        }
        assert_eq!(n, 4, "Kokiri Forest has three exits (the Deku Tree, the Lost Woods and the bridge), the Well one (to Kakariko)");
        let lock: String = crate::difficulty::gems_door::graph_of(&well_gate().module).unwrap();
        let lo: &Out = outs.iter().find(|o| o.path == lock).unwrap();
        assert_eq!(lo.old, rf.read(&lock).unwrap().len());
        assert!(Ainb::parse(&lo.z).unwrap().find_els(saved_flags::LOGIC_GET).len() == 1, "the Well door reads its room's saved flag");
        let well: Byml = Byml::parse(&rf.zs.decompress(&outs.iter().find(|o| o.path == file(&rooms[1], "Static")).unwrap().z).unwrap()).unwrap();
        let ours: Vec<&Node> = actors(&well).iter().filter(|a| text(a, "Gyaml") == SWITCH || text(a, "Gyaml") == TOKEN || text(a, "Gyaml") == COUNTER).collect();
        assert_eq!(ours.len(), 2 + COUNTER_HOLDS);
        assert!(ours.iter().all(|a| a.get("Dynamic").and_then(|d| d.get(ROOM_KEY)) == Some(&Node::I32(6))), "every actor of the Well room belongs to room 6");
        let none_off: Vec<Out> = stage(&mut rf, &none, &table().unwrap(), Shuffle::Dungeons).unwrap();
        assert!(none_off.iter().all(|o| o.path != lock && o.path != file(&rooms[1], "Static")), "with shuffled dungeon entrances the Well is left alone");
        eprintln!("timed gems: {n} exits in {} room map(s), all run {LEAVE_ROW}", maps_of(&rooms).len());
    }

    const TIMER_STARTERS: [&str; 16] = [
        "Defeat_Ganon",
        "Dm_SY_BancChangeArrive",
        "DreamBossStage",
        "Get_StoneOfFire",
        "Get_StoneOfForest",
        "MiniGame_DampeRace",
        "MiniGame_Diving",
        "MiniGame_HorseRace",
        "Minigame_FindOutCucco",
        "Npc_Hylia_RunningMan_Adult",
        "SageOfFire",
        "SageOfForest",
        "SageOfShadow",
        "SageOfSpirit",
        "SageOfWater",
        "SubEvent_GetSwordBigGoron",
    ];

    fn starters(part: usize) -> Vec<String> {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return Vec::new();
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let mut files: Vec<String> = rf.list("Event/EventFlow").unwrap().into_iter().filter(|p| p.ends_with(".bfevfl.zs")).collect();
        files.sort();
        let mut out: Vec<String> = Vec::new();
        for (i, p) in files.iter().enumerate() {
            if i % STARTER_PARTS != part {
                continue;
            }
            let b: Bf = Bf::parse(&raw(&mut rf, p)).unwrap();
            for f in &b.flows {
                let starts: bool = f.events.iter().any(|e| matches!(&e.kind, Ev::Action { actor, act, .. } if f.actors[*actor as usize].name == CHALLENGE && f.actors[*actor as usize].actions[*act as usize] == TIMER_START));
                if starts {
                    out.push(f.name.clone());
                }
            }
        }
        out
    }

    const STARTER_PARTS: usize = 4;

    fn starters_are_pinned(part: usize) {
        let found: Vec<String> = starters(part);
        for f in &found {
            assert!(TIMER_STARTERS.contains(&f.as_str()), "{f} starts the minigame timer and is not in the pinned list: check every TIMER_FREE map against it");
        }
    }

    parts!(starters_are_pinned, the_minigame_timer_is_started_by_these_flows_only_0 = 0, the_minigame_timer_is_started_by_these_flows_only_1 = 1, the_minigame_timer_is_started_by_these_flows_only_2 = 2, the_minigame_timer_is_started_by_these_flows_only_3 = 3);

    fn temp_pack(tag: &str) -> (PB, Pack) {
        let dir: PB = std::env::temp_dir().join(format!("ootrr_{tag}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let pk: Pack = Pack { root: dir.clone(), work: dir.clone() };
        (dir, pk)
    }

    #[test]
    fn barrier_class_clones_and_audits_without_deleting_on_zero_links() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let mut rst: Option<Rst> = Some(rsizetable::load(&mut rf).unwrap());
        let (dir_off, pk_off): (PB, Pack) = temp_pack("gems_off");
        assert_eq!(write_for(&mut rf, &pk_off, &mut rst, false, SHIPPED, Shuffle::Off, &[]).unwrap(), 0);
        assert!(!dir_off.join("romfs").exists());
        let _ = fs::remove_dir_all(&dir_off);
        let (dir_shipped, pk_shipped): (PB, Pack) = temp_pack("gems_shipped");
        let n_shipped: usize = write_for(&mut rf, &pk_shipped, &mut rst, true, SHIPPED, Shuffle::Off, &[]).unwrap();
        assert!(n_shipped > 0);
        assert!(!dir_shipped.join("romfs").join("Pack").join("Actor").join(format!("{BARRIER}.pack.zs")).exists());
        let _ = fs::remove_dir_all(&dir_shipped);
        let t: Rst = rsizetable::load(&mut rf).unwrap();
        let made: Made = barrier_class(&mut rf, &none, &t).unwrap();
        let pack_out: &Out = made.outs.iter().find(|o| o.path == pack_of(BARRIER)).unwrap();
        let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&pack_out.z).unwrap()).unwrap();
        let actor_y: Byml = Byml::parse(&es.iter().find(|e| e.name == actor_file(BARRIER)).unwrap().data).unwrap();
        assert_eq!(actor_y.root.get("$parent").and_then(|v| v.as_str()), Some(work(&actor_file(BARRIER_BASE)).as_str()));
        assert_eq!(actor_y.root.get("Components").and_then(|c| c.get("AIInfoRef")).and_then(|v| v.as_str()), Some(format!("?{BARRIER_AI_OWN}").as_str()));
        let info_y: Byml = Byml::parse(&es.iter().find(|e| e.name == BARRIER_AI_OWN).unwrap().data).unwrap();
        assert_eq!(info_y.root.get("RootAIRef").and_then(|v| v.as_str()), Some(format!("{BARRIER_AIN_DIR}{BARRIER}.root.ain").as_str()));
        let root_raw: &[u8] = &es.iter().find(|e| e.name == BARRIER_ROOT_OWN).unwrap().data;
        let a: Ainb = Ainb::parse(root_raw).unwrap();
        assert!(audit(&a).is_empty(), "{:?}", audit(&a));
        let back: Ainb = Ainb::parse(&a.write().unwrap()).unwrap();
        assert!(audit(&back).is_empty());
        let sels: Vec<usize> = (0..a.els.len()).filter(|&i| a.el_type(i) == BARRIER_BOOL_TYPE).collect();
        let spawn_sel: usize = sels.iter().copied().find(|&i| a.params[i].group(2).iter().any(|p| a.pool.get(p.b) == Some("False") && a.el_name(p.a as usize) == BARRIER_DELETE_CHILD)).unwrap();
        let inp: crate::ainb::Input = input_of(&a, spawn_sel, "Input");
        assert_eq!((inp.src, inp.val), (-1, 1u32.to_le_bytes().to_vec()));
        let update_sel: usize = sels.iter().copied().find(|&i| i != spawn_sel && input_of(&a, i, "Input").src >= 0 && a.el_name(input_of(&a, i, "Input").src as usize) == BARRIER_DEBUG_QUERY).unwrap();
        assert_ne!(update_sel, spawn_sel);
        for table_path in [ACTOR_INFO, GAME_ACTOR_INFO, TAG] {
            let out: &Out = made.outs.iter().find(|o| o.path == table_path).unwrap();
            assert!(rf.zs.decompress(&out.z).unwrap().windows(BARRIER.len()).any(|w| w == BARRIER.as_bytes()), "{table_path}");
        }
        assert!(made.sizes.iter().any(|(p, _)| p == &pack_of(BARRIER)));
        assert!(made.sizes.iter().any(|(p, _)| p == &actor_file(BARRIER)));
        assert!(made.sizes.iter().any(|(p, _)| p == BARRIER_AI_OWN));
        assert!(made.sizes.iter().any(|(p, _)| p == BARRIER_ROOT_OWN));
        let (dir_custom, pk_custom): (PB, Pack) = temp_pack("gems_custom");
        let bar_room: SilverRoom = SilverRoom {
            key: "KokiriForest_Child/kf_bar".to_string(),
            id: 19,
            map: "KokiriForest_Child".to_string(),
            room: None,
            label: "KF Barrier".to_string(),
            target: Target::Gate { gate_id: "extra/gate_06".to_string(), shutter_hash: None, lock: None },
            spots: [[30.0, 113.0, -15.0], [32.0, 113.0, -15.0], [34.0, 113.0, -15.0], [36.0, 113.0, -15.0], [38.0, 113.0, -15.0]],
            timed: true,
            seconds: 30.0,
            switch: None,
            counter: None,
            needs_unshuffled_entrances: false,
            shuffle: true,
            enabled: true,
        };
        let n_custom: usize = write_for(&mut rf, &pk_custom, &mut rst, false, SHIPPED, Shuffle::Off, &[bar_room]).unwrap();
        assert!(n_custom > 0);
        assert!(dir_custom.join("romfs").join("Pack").join("Actor").join(format!("{BARRIER}.pack.zs")).is_file());
        assert!(!dir_custom.join("romfs").join("Pack").join("Actor").join(format!("{TOKEN}.pack.zs")).is_file());
        let _ = fs::remove_dir_all(&dir_custom);
    }

    #[test]
    fn placed_barrier_room_stages_for_timed_untimed_and_shuffled() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let doc: &str = r#"{
  "KokiriForest_Child/kf_barrier": {
    "id": 11, "map": "KokiriForest_Child", "room": null, "label": "KF Gate Barrier",
    "target": {"kind": "gate", "gate_id": "extra/gate_06"},
    "spots": [[30.0, 113.0, -15.0], [32.0, 113.0, -15.0], [34.0, 113.0, -15.0], [36.0, 113.0, -15.0], [38.0, 113.0, -15.0]],
    "timed": true, "seconds": 30.0, "switch": null, "counter": null,
    "needs_unshuffled_entrances": false, "shuffle": true, "enabled": true, "notes": {}
  },
  "SacredForestMeadow_Child/sfm_barrier": {
    "id": 12, "map": "SacredForestMeadow_Child", "room": null, "label": "SFM Gate Barrier",
    "target": {"kind": "gate", "gate_id": "extra/gate_01"},
    "spots": [[-6.0, 104.0, -55.0], [-7.0, 104.0, -56.0], [-5.0, 104.0, -57.0], [-8.0, 104.0, -58.0], [-6.5, 104.0, -59.0]],
    "timed": false, "seconds": 30.0, "switch": null, "counter": null,
    "needs_unshuffled_entrances": false, "shuffle": true, "enabled": true, "notes": {}
  }
}"#;
        let parsed: Vec<SilverRoom> = silver_rooms::parse_rooms(doc).unwrap();
        let timed_outs: Vec<Out> = stage(&mut rf, &none, &[ActiveRoom { room: parsed[0].clone(), mode: Mode::Timed }, ActiveRoom { room: parsed[1].clone(), mode: Mode::Untimed }], Shuffle::Off).unwrap();
        for (idx, r) in parsed.iter().enumerate() {
            let sp: String = file_of(&r.map, "Static");
            let sy: Byml = Byml::parse(&rf.zs.decompress(&timed_outs.iter().find(|o| o.path == sp).unwrap().z).unwrap()).unwrap();
            assert!(actors(&sy).iter().any(|a| text(a, "Gyaml") == BARRIER), "{idx} places {BARRIER}");
            let mod_tag: String = format!("Logic/{PREFIX}{:02}_", r.id);
            let go: &Out = timed_outs.iter().find(|o| o.path.starts_with(&mod_tag)).unwrap();
            let ma: Ainb = Ainb::parse(&go.z).unwrap();
            assert!(audit(&ma).is_empty(), "{:?}", audit(&ma));
            let cns: Vec<usize> = ma.find_els(crate::difficulty::gates::COUNTER_NODE);
            assert!(!cns.is_empty());
            for c in cns {
                assert_eq!(ma.in_s32(c, "MaxNum"), Some(0));
                assert_eq!(input_of(&ma, c, CREATE).plug, 0);
                assert_eq!(input_of(&ma, c, DELETE).plug, 1);
                assert_eq!(input_of(&ma, c, crate::difficulty::gates::FINISH).plug, 1);
            }
        }
        let shuf_outs: Vec<Out> = stage_shuffled(&mut rf, &none, &parsed).unwrap();
        for r in &parsed {
            let sp: String = file_of(&r.map, "Static");
            let sy: Byml = Byml::parse(&rf.zs.decompress(&shuf_outs.iter().find(|o| o.path == sp).unwrap().z).unwrap()).unwrap();
            assert!(actors(&sy).iter().any(|a| text(a, "Gyaml") == BARRIER));
            let mod_tag: String = format!("Logic/{PREFIX}{:02}_", r.id);
            let ma: Ainb = Ainb::parse(&shuf_outs.iter().find(|o| o.path.starts_with(&mod_tag)).unwrap().z).unwrap();
            assert!(audit(&ma).is_empty(), "{:?}", audit(&ma));
            assert!(ma.find_els(REQUEST_NODE).is_empty() && ma.find_els(CHEST_NODE).is_empty());
            let cns: Vec<usize> = ma.find_els(crate::difficulty::gates::COUNTER_NODE);
            assert!(!cns.is_empty());
            for c in cns {
                assert_eq!(ma.in_s32(c, "MaxNum"), Some(0));
                assert_eq!(input_of(&ma, c, CREATE).plug, 0);
                assert_eq!(input_of(&ma, c, DELETE).plug, 1);
                assert_eq!(input_of(&ma, c, crate::difficulty::gates::FINISH).plug, 1);
            }
        }
        let wrong_map: SilverRoom = SilverRoom { key: "KokiriForest_Adult/bad".to_string(), map: "KokiriForest_Adult".to_string(), ..parsed[0].clone() };
        assert!(stage_shuffled(&mut rf, &none, &[wrong_map]).is_err());
        let bad_gate: SilverRoom = SilverRoom { target: Target::Gate { gate_id: "extra/gate_99".to_string(), shutter_hash: None, lock: None }, ..parsed[0].clone() };
        assert!(stage_shuffled(&mut rf, &none, &[bad_gate]).is_err());
        let half_shutter: SilverRoom = SilverRoom { target: Target::Gate { gate_id: "extra/gate_06".to_string(), shutter_hash: Some(1), lock: None }, ..parsed[0].clone() };
        assert!(stage_shuffled(&mut rf, &none, &[half_shutter]).is_err());
        let far_gem: SilverRoom = SilverRoom {
            id: 13,
            spots: [[55.0, 113.0, -15.0], [32.0, 113.0, -15.0], [34.0, 113.0, -15.0], [36.0, 113.0, -15.0], [38.0, 113.0, -15.0]],
            ..parsed[0].clone()
        };
        let far_err: String = stage(&mut rf, &none, &[ActiveRoom { room: far_gem, mode: Mode::Timed }], Shuffle::Off).unwrap_err().to_string();
        assert!(far_err.contains("far side of its barrier"), "{far_err}");
        let mut bad_a: Ainb = Ainb::parse(&rf.read(GRAPH).unwrap()).unwrap();
        let bad_p: Plan = Plan { barriers: vec!["barrier_0".to_string()], ..names(&resolve(&mut rf, &none, &[&parsed[0]]).unwrap()[0], None, 5) };
        let flag_err: String = wire_barriers(&mut bad_a, &bad_p.counter, &bad_p.barriers, 0, (0, 1), (0, 1)).unwrap_err().to_string();
        assert!(flag_err.contains("cannot share a chest flag"), "{flag_err}");
    }
}
