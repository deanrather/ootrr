use std::collections::BTreeSet as BS;

use crate::ainb::build::{Spec, QUERY};
use crate::ainb::{audit, Ainb};
use crate::byml::{Byml, Node};
use crate::custom_enemies::dead_hand::{HAND_CLASS, MOB_CLASS, MOB_HAND_CLASS};
use crate::custom_enemies::pack::{self as pk, Made, Tables};
use crate::difficulty::ambush::{actor, euler, floats, fresh, link, Frame};
use crate::difficulty::darkness::{clear_sky, DarknessPlan, MapPlan, Tier, STORM};
use crate::difficulty::encounters::{APPEAR, RING};
use crate::difficulty::enemy_presence;
use crate::difficulty::gates::{
    id_for, map_file, BOOL, CREATE, DELETE, DELAY_NODE, F32, GRAPH, INT, NAME, NODE, RESPAWN,
    SHARED, STR,
};
use crate::difficulty::saved_flags;
use crate::enemy_rando::data::{self as ed, Age, Anchor, Data, Placement, Scope};
use crate::error::{Error as E, Res};
use crate::flow_locations::dict_id;
use crate::gerudo_card::{bool_node, multi_node, AND, OR};
use crate::modpack::Pack;
use crate::murmur::murmur3_32;
use crate::pickup_pack::sizes::file_size;
use crate::pickup_pack::PACK_DICT;
use crate::placement::hash_of;
use crate::qol::Have;
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::sarc::{self, Entry};
use crate::staging::{Out, BANC_DICT};
use crate::zs;

pub const BGM_BASE: &str = "BGM_Common_Dungeon";
pub const BGM_PREFIX: &str = "BGM_OotrrDark_";
pub const LOGIC_PREFIX: &str = "Ootrr_Darkness_";
pub const MAX_MAP_JOINTS: u32 = 3_000;
pub const MOB_JOINTS: u32 = 117;
pub const HAND_JOINTS: u32 = 18;
const BGM_SCALE: [f32; 3] = [2000.0, 2000.0, 2000.0];
const DEFAULT_BGM_POS: [f32; 3] = [0.0, -200.0, 0.0];
const MIN_SPOT_DIST_SQ: f64 = 36.0;
const GROTTO_DIST_SQ: f64 = 15.0 * 15.0;
const OPEN_SKY_HEADROOM: f32 = 12.0;
const ROOM_BONUS_SQ: f64 = 1_000_000.0;
const SEED: &str = "ootrr extra darkness";
const SETTLE_FRAMES: f32 = 60.0;
const CLEAR_SKY_DELAY_FRAMES: f32 = 12.0;
const HAND_SINK: f32 = 0.35;
const MOB_HAND_SINK: f32 = 0.25;
const ENV_HOLD: &str = "HoldWmSetEnvPalette";
const INDOOR_ENV_HOLD: &str = "HoldWmSetIndoorFixedEnvPalette";
const ENV_CHANGE_SPEED: i32 = 1;
const ENV_PRIORITY: i32 = 2;
const WEATHER_HOLD: &str = "HoldWmSetWeather";
const WEATHER_DEFAULT: &str = "HoldWmSetWeatherDefault";
const RIDDLE: &str = "TriggerGeneralStartReadRiddle";
const AUTO_SAVE: &str = "TriggerRequestAutoSave";
const RIDDLE_FINAL: i32 = 0;
const RIDDLE_PARTIAL: i32 = 1;
const ROOM_KEY: &str = "DefaultDungeonRoomIndex";

#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub pos: [f32; 3],
    pub rot_deg: f32,
    pub room: Option<i32>,
    pub clear_radius: f32,
}

pub fn bgm_actor_name(track: &str) -> String {
    format!("{BGM_PREFIX}{track}")
}

pub fn logic_paths(map: &str) -> (String, String) {
    let tag: u32 = murmur3_32(format!("{SEED} {map} module").as_bytes(), 0) & 0xffff;
    let name: String = format!("{LOGIC_PREFIX}{map}_{tag:04x}");
    (
        format!("Logic/Module/{LOGIC_PREFIX}{map}/{name}.logic.module.ain"),
        format!("Logic/{name}.logic.module.ainb"),
    )
}

pub fn sources() -> Vec<String> {
    vec![GRAPH.to_string(), pk::pack_of(BGM_BASE)]
}

fn read_src(rf: &mut Romfs, have: Have, p: &str) -> Res<Vec<u8>> {
    match have(p) {
        Some(b) => Ok(b),
        None => rf.read(p),
    }
}

fn ensure_list<'a>(y: &'a mut Byml, k: &'static str) -> Res<&'a mut Vec<Node>> {
    if y.root.get(k).is_none() {
        y.root.set(k, Node::Arr(Vec::new()));
    }
    y.root
        .get_mut(k)
        .and_then(|a| a.as_arr_mut())
        .ok_or_else(|| E::Msg(format!("extra darkness: map has non-array {k}")))
}

fn next_hash(raws: &[&[u8]], taken: &mut Vec<u64>, seed: &str) -> u64 {
    let mut n: u32 = 0;
    loop {
        let h: u64 = fresh(raws, &format!("{seed} {n}"));
        if !taken.contains(&h) {
            taken.push(h);
            return h;
        }
        n += 1;
    }
}

fn ref_link(src: u64, dst: u64) -> Node {
    let mut l: Node = Node::Map(Vec::new());
    l.set("Dst", Node::U64(dst));
    l.set("Gyaml", Node::Str("Reference".to_string()));
    l.set("Name", Node::Str("Reference".to_string()));
    l.set("Src", Node::U64(src));
    l
}

fn actor_joints(d: &Data, y: &Byml) -> u32 {
    let Some(acts) = y.root.get("Actors").and_then(Node::as_arr) else {
        return 0;
    };
    let mut total: u32 = 0;
    for a in acts {
        let Some(g) = a.get("Gyaml").and_then(Node::as_str) else {
            continue;
        };
        if let Some(k) = d.kind(g) {
            total += k.joint_count;
        }
    }
    total
}

pub fn map_joint_count(d: &Data, ys: &Byml, yd: &Byml) -> u32 {
    actor_joints(d, ys) + actor_joints(d, yd)
}

fn split_map_age(map: &str) -> (&str, Option<Age>) {
    if let Some(base) = map.strip_suffix("_Child") {
        (base, Some(Age::Child))
    } else if let Some(base) = map.strip_suffix("_Adult") {
        (base, Some(Age::Adult))
    } else {
        (map, None)
    }
}

fn floor_metrics(p: &Placement) -> Option<(f32, f32)> {
    let sp: &ed::Spot = p.spot.as_ref()?;
    let mut best_r: f32 = -1.0;
    let mut best_h: f32 = 0.0;
    for o in &sp.offers {
        if o.anchor == Anchor::Floor {
            let r: f32 = o.space.clear_radius.unwrap_or(0.0) as f32;
            let h: f32 = o.space.headroom.unwrap_or(100.0) as f32;
            if r > best_r {
                best_r = r;
                best_h = h;
            }
        }
    }
    if best_r >= 0.0 {
        Some((best_r, best_h))
    } else {
        None
    }
}

fn is_grotto_region(reg: Option<&str>) -> bool {
    reg.is_some_and(|r| {
        let low: String = r.to_ascii_lowercase();
        low.contains("grotto") || low.contains("hidinghole") || low.contains("hiddenhole")
    })
}

fn point_of(p: &Placement) -> [f32; 3] {
    [p.pos[0] as f32, p.pos[1] as f32, p.pos[2] as f32]
}

fn is_grotto_spot(p: &Placement, indoor: bool, grotto_pts: &[[f32; 3]]) -> bool {
    if is_grotto_region(p.region.as_deref()) {
        return true;
    }
    if indoor {
        return false;
    }
    let headroom: Option<f32> = floor_metrics(p).map(|(_, h)| h);
    if p.source != ed::Source::Extra {
        return headroom.is_some_and(|h| h < 25.0);
    }
    headroom.is_some_and(|h| (h - OPEN_SKY_HEADROOM).abs() > 0.01)
        || grotto_pts.iter().any(|&g| dist_sq(point_of(p), g) < GROTTO_DIST_SQ)
}

fn age_matches(p_age: Age, want: Option<Age>) -> bool {
    match want {
        None => true,
        Some(a) => p_age == Age::Both || p_age == a,
    }
}

fn spot_from(p: &Placement) -> Spot {
    let clear_radius: f32 = floor_metrics(p).map_or(0.0, |(r, _)| r);
    Spot {
        pos: point_of(p),
        rot_deg: p.rot_y as f32,
        room: p.room.map(|r| r as i32),
        clear_radius,
    }
}

fn dist_sq(a: [f32; 3], b: [f32; 3]) -> f64 {
    let dx: f64 = f64::from(a[0] - b[0]);
    let dy: f64 = f64::from(a[1] - b[1]);
    let dz: f64 = f64::from(a[2] - b[2]);
    dx * dx + dy * dy + dz * dz
}

fn valid_floor_candidate(p: &Placement, base: &str, indoor: bool, grotto_pts: &[[f32; 3]]) -> bool {
    p.map == base
        && p.scope == Scope::Enemy
        && p.kind != "Enemy_DeadHand"
        && p.kind != "Enemy_DeadHand_Hand"
        && !is_grotto_spot(p, indoor, grotto_pts)
        && floor_metrics(p).is_some()
}

fn is_open_mob_spot(p: &Placement, min_clear: f32, strict_surface: bool) -> bool {
    let Some(sp) = p.spot.as_ref() else {
        return false;
    };
    let Some((clear_r, _)) = floor_metrics(p) else {
        return false;
    };
    if clear_r < min_clear {
        return false;
    }
    if strict_surface {
        if sp.water_depth.is_some() || sp.has_voids == Some(true) {
            return false;
        }
        if sp.floor_drop.is_some_and(|d| d > 1.5) {
            return false;
        }
    }
    true
}

fn gather_raw_placements(d: &Data, map: &str, open_sky: bool, min_want: usize) -> Res<Vec<Placement>> {
    let (base, want_age): (&str, Option<Age>) = split_map_age(map);
    let indoor: bool = !open_sky;
    let grotto_pts: Vec<[f32; 3]> = if indoor {
        Vec::new()
    } else {
        d.placements
            .iter()
            .filter(|p| p.map == base && is_grotto_region(p.region.as_deref()))
            .map(point_of)
            .collect()
    };
    let mut out: Vec<Placement> = Vec::new();
    let extras: Vec<Placement> = ed::extra_fill(0)?;
    for p in &extras {
        if valid_floor_candidate(p, base, indoor, &grotto_pts) && age_matches(p.age, want_age) {
            out.push(p.clone());
        }
    }
    if want_age.is_some() && out.len() < min_want {
        for p in &extras {
            if valid_floor_candidate(p, base, indoor, &grotto_pts) && !age_matches(p.age, want_age) {
                out.push(p.clone());
            }
        }
    }
    if out.len() < min_want {
        for p in &d.placements {
            if valid_floor_candidate(p, base, indoor, &grotto_pts) && age_matches(p.age, want_age) {
                out.push(p.clone());
            }
        }
    }
    if want_age.is_some() && out.len() < min_want {
        for p in &d.placements {
            if valid_floor_candidate(p, base, indoor, &grotto_pts) && !age_matches(p.age, want_age) {
                out.push(p.clone());
            }
        }
    }
    Ok(out)
}

fn hand_candidates(raw: &[Placement]) -> Vec<Spot> {
    let mut out: Vec<Spot> = raw
        .iter()
        .filter(|p| is_open_mob_spot(p, 0.5, true))
        .map(spot_from)
        .collect();
    if out.is_empty() {
        out = raw.iter().map(spot_from).collect();
    }
    out
}

fn pick_farthest(cands: &[Spot], chosen: &[Spot], prefer_distinct_room: bool, min_dist_sq: f64) -> Option<Spot> {
    if cands.is_empty() {
        return None;
    }
    if chosen.is_empty() {
        return Some(cands[0]);
    }
    let mut best: Option<(f64, Spot)> = None;
    for &c in cands {
        let mut min_d: f64 = f64::INFINITY;
        let mut same_room: bool = false;
        for &prev in chosen {
            let d2: f64 = dist_sq(c.pos, prev.pos);
            if d2 < min_d {
                min_d = d2;
            }
            if c.room.is_some() && c.room == prev.room {
                same_room = true;
            }
        }
        if min_d < min_dist_sq {
            continue;
        }
        let score: f64 = if prefer_distinct_room && c.room.is_some() && !same_room {
            min_d + ROOM_BONUS_SQ
        } else {
            min_d
        };
        if best.is_none_or(|(bs, _)| score > bs) {
            best = Some((score, c));
        }
    }
    best.map(|(_, s)| s)
}

fn pick_from_cands(cands: &[Spot], mob_count: usize) -> Vec<Spot> {
    let mut mobs: Vec<Spot> = Vec::with_capacity(mob_count);
    for _ in 0..mob_count {
        if let Some(s) = pick_farthest(cands, &mobs, true, MIN_SPOT_DIST_SQ) {
            mobs.push(s);
        } else if let Some(s) = pick_farthest(cands, &mobs, true, 1.0) {
            mobs.push(s);
        } else {
            break;
        }
    }
    mobs
}

fn pick_spots(d: &Data, map: &str, open_sky: bool, mob_count: usize, max_hands: usize) -> Res<(Vec<Spot>, Vec<Spot>)> {
    let mut raw: Vec<Placement> = gather_raw_placements(d, map, open_sky, mob_count)?;
    if raw.len() < mob_count && open_sky {
        raw = gather_raw_placements(d, map, false, mob_count)?;
    }
    let mut mobs: Vec<Spot> = Vec::new();
    for &(min_clear, strict) in &[(4.5_f32, true), (3.5_f32, true), (2.5_f32, true), (2.0_f32, false), (0.0_f32, false)] {
        let mut cands: Vec<Spot> = raw
            .iter()
            .filter(|p| is_open_mob_spot(p, min_clear, strict))
            .map(spot_from)
            .collect();
        cands.sort_by(|a, b| b.clear_radius.total_cmp(&a.clear_radius));
        let picked: Vec<Spot> = pick_from_cands(&cands, mob_count);
        if picked.len() == mob_count {
            mobs = picked;
            break;
        }
    }
    if mobs.len() < mob_count && open_sky {
        raw = gather_raw_placements(d, map, false, mob_count)?;
        let mut cands: Vec<Spot> = raw.iter().map(spot_from).collect();
        cands.sort_by(|a, b| b.clear_radius.total_cmp(&a.clear_radius));
        mobs = pick_from_cands(&cands, mob_count);
    }
    if mobs.len() < mob_count {
        return Err(E::Msg(format!(
            "extra darkness: not enough floor spots for {map} (needed {mob_count}, found {})",
            mobs.len()
        )));
    }
    let hand_cands: Vec<Spot> = hand_candidates(&raw);
    let mut all_chosen: Vec<Spot> = mobs.clone();
    let mut hands: Vec<Spot> = Vec::with_capacity(max_hands);
    for _ in 0..max_hands {
        if let Some(s) = pick_farthest(&hand_cands, &all_chosen, true, MIN_SPOT_DIST_SQ) {
            all_chosen.push(s);
            hands.push(s);
        } else {
            break;
        }
    }
    Ok((mobs, hands))
}

fn mob_nodes(spot: &Spot, raws: &[&[u8]], taken: &mut Vec<u64>, seed: &str) -> (Node, Vec<Node>) {
    let yaw: f32 = spot.rot_deg.to_radians();
    let body_h: u64 = next_hash(raws, taken, &format!("{seed} body"));
    let ring: Frame = Frame { at: spot.pos, yaw };
    let offsets: [([f32; 3], f32, (&str, Node)); 4] = [
        ([0.0, -MOB_HAND_SINK, -RING], 0.0, ("DeadHandHand_IsEnableAppearDelay", Node::Bool(false))),
        ([0.0, -MOB_HAND_SINK, RING], std::f32::consts::PI, ("DeadHandHand_AppearOrderNum", Node::I32(2))),
        ([-RING, -MOB_HAND_SINK, 0.0], std::f32::consts::FRAC_PI_2, ("DeadHandHand_AppearOrderNum", Node::I32(3))),
        ([RING, -MOB_HAND_SINK, 0.0], -std::f32::consts::FRAC_PI_2, ("DeadHandHand_AppearOrderNum", Node::I32(3))),
    ];
    let mut hands: Vec<Node> = Vec::with_capacity(4);
    let mut ids: Vec<u64> = Vec::with_capacity(4);
    for (i, (off, face, (k, v))) in offsets.into_iter().enumerate() {
        let hh: u64 = next_hash(raws, taken, &format!("{seed} hand {i}"));
        let mut h: Node = actor(MOB_HAND_CLASS, hh, ring.point(off), euler(0.0, ring.turn(face)));
        let mut dyn_map: Vec<(String, Node)> = vec![(k.to_string(), v)];
        if let Some(rm) = spot.room {
            dyn_map.push((ROOM_KEY.to_string(), Node::I32(rm)));
        }
        dyn_map.sort_by(|a, b| a.0.cmp(&b.0));
        h.set("Dynamic", Node::Map(dyn_map));
        hands.push(h);
        ids.push(hh);
    }
    let mut body: Node = actor(MOB_CLASS, body_h, spot.pos, euler(0.0, yaw));
    let mut dyn_map: Vec<(String, Node)> = vec![
        ("DeadHand_HoldActorCancelSleepFrame".to_string(), Node::F32(1800.0)),
        ("DeadHand_IsManageHandNumByLife".to_string(), Node::Bool(true)),
        ("DeadHand_RangeOfAppearArea".to_string(), Node::F32(APPEAR)),
        ("Drop__DropTable".to_string(), Node::Str("None".to_string())),
    ];
    if let Some(rm) = spot.room {
        dyn_map.push((ROOM_KEY.to_string(), Node::I32(rm)));
    }
    dyn_map.sort_by(|a, b| a.0.cmp(&b.0));
    body.set("Dynamic", Node::Map(dyn_map));
    body.set("Links", Node::Arr(ids.iter().map(|i| ref_link(body_h, *i)).collect()));
    body.set("Name", Node::Str("DeadHand".to_string()));
    (body, hands)
}

fn roam_hand_node(spot: &Spot, raws: &[&[u8]], taken: &mut Vec<u64>, seed: &str) -> Node {
    let yaw: f32 = spot.rot_deg.to_radians();
    let hh: u64 = next_hash(raws, taken, seed);
    let pos: [f32; 3] = [spot.pos[0], spot.pos[1] - HAND_SINK, spot.pos[2]];
    let mut h: Node = actor(HAND_CLASS, hh, pos, euler(0.0, yaw));
    let mut dyn_map: Vec<(String, Node)> = vec![
        ("DeadHandHand_IsEnableAppearDelay".to_string(), Node::Bool(false)),
        ("Drop__DropTable".to_string(), Node::Str("None".to_string())),
    ];
    if let Some(rm) = spot.room {
        dyn_map.push((ROOM_KEY.to_string(), Node::I32(rm)));
    }
    dyn_map.sort_by(|a, b| a.0.cmp(&b.0));
    h.set("Dynamic", Node::Map(dyn_map));
    h
}

fn delay_node(a: &mut Ainb, seed: &str, from: usize, plug: i16, frames: f32) -> Res<usize> {
    let mut s: Spec = Spec::node(DELAY_NODE, seed)
        .prop(BOOL, "NoEventPause", 0u32.to_le_bytes().to_vec())
        .idle(INT, "DelayBoolValue", 1u32.to_le_bytes().to_vec())
        .linked(BOOL, "Bool", from, plug)
        .constant(F32, "Frame", frames.to_le_bytes().to_vec())
        .out(BOOL, "Bool");
    s.role = QUERY;
    a.add_node(&s)
}

fn simple_actor_node(
    a: &mut Ainb,
    id: &str,
    seed: &str,
    create: (usize, i16),
    delete: Option<(usize, i16)>,
    read_dead: bool,
) -> Res<usize> {
    let name_bytes: Vec<u8> = a.pool.add(id).to_le_bytes().to_vec();
    let zero: Vec<u8> = 0u32.to_le_bytes().to_vec();
    let mut s: Spec = Spec::node(NODE, seed)
        .prop(STR, NAME, name_bytes)
        .linked(BOOL, CREATE, create.0, create.1);
    s = match delete {
        Some((el, pl)) => s.linked(BOOL, DELETE, el, pl),
        None => s.idle(BOOL, DELETE, zero.clone()),
    };
    s = s.idle(BOOL, RESPAWN, zero);
    s = if read_dead { s.out(BOOL, "Dead") } else { s.spare(BOOL, "Dead") };
    s = s.spare(BOOL, "Logic_Alive");
    s.role = QUERY;
    a.add_node(&s)
}

fn hold_env_palette(a: &mut Ainb, seed: &str, pal_name: &str, speed: i32, from: usize, plug: i16) -> Res<usize> {
    let pal_res: String = format!("Work/WorldMgr/ResEnvPalette/{pal_name}.game__wm__ResEnvPalette.gyml");
    let pal_bytes: Vec<u8> = a.pool.add(&pal_res).to_le_bytes().to_vec();
    let empty_bytes: Vec<u8> = a.pool.add("").to_le_bytes().to_vec();
    let mut s: Spec = Spec::node(ENV_HOLD, seed)
        .constant(INT, "ChangeSpeed", speed.to_le_bytes().to_vec())
        .constant(INT, "Priority", ENV_PRIORITY.to_le_bytes().to_vec())
        .linked(BOOL, "BootUp", from, plug)
        .constant(STR, "EnvPaletteResName", pal_bytes)
        .idle(STR, "EnvTimeTableResName", empty_bytes);
    s.role = QUERY;
    a.add_node(&s)
}

fn hold_indoor_fixed_env_palette(a: &mut Ainb, seed: &str, pal_name: &str, from: usize, plug: i16) -> Res<usize> {
    let pal_res: String = format!("Work/WorldMgr/ResFixedEnvPalette/{pal_name}.game__wm__ResFixedEnvPaletteParam.gyml");
    let pal_bytes: Vec<u8> = a.pool.add(&pal_res).to_le_bytes().to_vec();
    let mut s: Spec = Spec::node(INDOOR_ENV_HOLD, seed)
        .linked(BOOL, "BootUp", from, plug)
        .constant(STR, "FiexdEnvPaletteResName", pal_bytes);
    s.role = QUERY;
    a.add_node(&s)
}

fn hold_weather(a: &mut Ainb, seed: &str, res_name: &str, speed: i32, from: usize, plug: i16) -> Res<usize> {
    let res_bytes: Vec<u8> = a.pool.add(res_name).to_le_bytes().to_vec();
    let mut s: Spec = Spec::node(WEATHER_HOLD, seed)
        .constant(INT, "ChangeSpeed", speed.to_le_bytes().to_vec())
        .linked(BOOL, "BootUp", from, plug)
        .constant(STR, "WeatherResName", res_bytes);
    s.role = QUERY;
    a.add_node(&s)
}

fn hold_weather_default(a: &mut Ainb, seed: &str, speed: i32, from: usize, plug: i16) -> Res<usize> {
    let mut s: Spec = Spec::node(WEATHER_DEFAULT, seed)
        .constant(INT, "ChangeSpeed", speed.to_le_bytes().to_vec())
        .linked(BOOL, "BootUp", from, plug);
    s.role = QUERY;
    a.add_node(&s)
}

fn trigger_riddle(a: &mut Ainb, seed: &str, riddle_type: i32, from: usize, plug: i16) -> Res<usize> {
    let mut s: Spec = Spec::node(RIDDLE, seed);
    s = if riddle_type == 0 {
        s.idle(INT, "BgmReadRiddleType", riddle_type.to_le_bytes().to_vec())
    } else {
        s.constant(INT, "BgmReadRiddleType", riddle_type.to_le_bytes().to_vec())
    };
    s = s.linked(BOOL, "IsDrive", from, plug);
    s.role = QUERY;
    a.add_node(&s)
}

fn trigger_autosave(a: &mut Ainb, seed: &str, from: usize, plug: i16) -> Res<usize> {
    let mut s: Spec = Spec::node(AUTO_SAVE, seed).linked(BOOL, "IsDrive", from, plug);
    s.role = QUERY;
    a.add_node(&s)
}

struct WiredIds {
    mobs: Vec<(String, Vec<String>)>,
    clear_reqs: Vec<String>,
    extra_hands: Vec<String>,
    bgms: Vec<String>,
}

fn event_request_node(
    a: &mut Ainb,
    id: &str,
    seed: &str,
    trigger: (usize, i16),
) -> Res<usize> {
    let name_bytes: Vec<u8> = a.pool.add(id).to_le_bytes().to_vec();
    let one: Vec<u8> = 1u32.to_le_bytes().to_vec();
    let zero: Vec<u8> = 0u32.to_le_bytes().to_vec();
    let mut s: Spec = Spec::node(clear_sky::REQ_NODE, seed)
        .prop(STR, NAME, name_bytes)
        .linked(BOOL, "EventRequestTrigger", trigger.0, trigger.1)
        .idle(BOOL, CREATE, one)
        .idle(BOOL, DELETE, zero.clone())
        .idle(BOOL, RESPAWN, zero)
        .spare(BOOL, "Dead")
        .spare(BOOL, "EventBool")
        .spare(BOOL, "EventBoolEX1")
        .spare(BOOL, "EventBoolEX2")
        .spare(BOOL, "EventFinish")
        .spare(BOOL, "Logic_Alive");
    s.role = QUERY;
    a.add_node(&s)
}

fn soul_flag_for(map: &str, mode: crate::enemy_souls::Mode) -> Option<String> {
    match mode {
        crate::enemy_souls::Mode::Off => None,
        crate::enemy_souls::Mode::Enemies => Some(enemy_presence::flag("Dead_Hand")),
        crate::enemy_souls::Mode::Regional => crate::enemy_souls::souls::region_for_map(map).map(|b| b.flag.to_string()),
    }
}

fn wire_logic(a: &mut Ainb, mp: &MapPlan, ids: &WiredIds, soul_flag: Option<&str>) -> Res<()> {
    let map: &str = &mp.map;
    if mp.flags.is_empty() || mp.flags.len() > 3 {
        return Err(E::Msg(format!("extra darkness: unsupported flag count {} for {map}", mp.flags.len())));
    }
    let has_soul: Option<usize> = match soul_flag {
        Some(sf) => Some(bool_node(a, sf, &format!("{SEED} {map} has soul"))?),
        None => None,
    };
    let mut gets: Vec<usize> = Vec::with_capacity(mp.flags.len());
    let mut nots: Vec<usize> = Vec::with_capacity(mp.flags.len());
    for (i, fl) in mp.flags.iter().enumerate() {
        let g: usize = saved_flags::logic_get(a, fl, &format!("{SEED} {map} get {i}"))?;
        let n: usize = multi_node(a, OR, &format!("{SEED} {map} not {i}"), &[(g, 0)])?;
        gets.push(g);
        nots.push(n);
    }
    let mut mob_els: Vec<usize> = Vec::with_capacity(ids.mobs.len());
    let mut newly_dead: Vec<usize> = Vec::with_capacity(ids.mobs.len());
    for (i, (mob_id, hand_ids)) in ids.mobs.iter().enumerate() {
        let not_i: usize = nots[i];
        let spawn_sig: (usize, i16) = match has_soul {
            Some(hs) => (
                multi_node(a, AND, &format!("{SEED} {map} mob {i} soul"), &[(not_i, 0), (hs, 0)])?,
                1,
            ),
            None => (not_i, 0),
        };
        let mob_el: usize = simple_actor_node(
            a,
            mob_id,
            &format!("{SEED} {map} mob {i}"),
            spawn_sig,
            None,
            true,
        )?;
        mob_els.push(mob_el);
        for (j, hid) in hand_ids.iter().enumerate() {
            simple_actor_node(
                a,
                hid,
                &format!("{SEED} {map} mob {i} hand {j}"),
                spawn_sig,
                None,
                false,
            )?;
        }
        let settled: usize = delay_node(a, &format!("{SEED} {map} settled {i}"), spawn_sig.0, spawn_sig.1, SETTLE_FRAMES)?;
        let dead_now: usize = multi_node(
            a,
            AND,
            &format!("{SEED} {map} dead {i}"),
            &[(mob_el, 0), (spawn_sig.0, spawn_sig.1 as u16), (settled, 0)],
        )?;
        saved_flags::logic_set(a, &mp.flags[i], &format!("{SEED} {map} set {i}"), dead_now, 1)?;
        let saved_now: usize = multi_node(
            a,
            AND,
            &format!("{SEED} {map} saved {i}"),
            &[(mob_el, 0), (gets[i], 0)],
        )?;
        trigger_autosave(a, &format!("{SEED} {map} autosave {i}"), saved_now, 1)?;
        newly_dead.push(dead_now);
    }
    let (cursed, cleared): ((usize, i16), (usize, i16)) = match mp.flags.len() {
        1 => {
            let n0: usize = nots[0];
            let super_pal: &str = mp
                .palettes
                .get(&Tier::Super)
                .ok_or_else(|| E::Msg(format!("extra darkness: missing Super palette for {map}")))?;
            hold_env_palette(a, &format!("{SEED} {map} env super"), super_pal, ENV_CHANGE_SPEED, n0, 0)?;
            if let Some(&d0) = newly_dead.first() {
                if let Some(req_id) = ids.clear_reqs.first() {
                    let clear_latched: usize = multi_node(
                        a,
                        AND,
                        &format!("{SEED} {map} clear latched"),
                        &[(mob_els[0], 0), (gets[0], 0)],
                    )?;
                    let req_delay: usize = delay_node(
                        a,
                        &format!("{SEED} {map} clear req delay 0"),
                        clear_latched,
                        1,
                        CLEAR_SKY_DELAY_FRAMES,
                    )?;
                    event_request_node(a, req_id, &format!("{SEED} {map} clear req 0"), (req_delay, 0))?;
                } else {
                    trigger_riddle(a, &format!("{SEED} {map} riddle final"), RIDDLE_FINAL, d0, 1)?;
                }
            }
            ((n0, 0), (n0, 1))
        }
        2 => {
            let both_alive: usize = multi_node(
                a,
                AND,
                &format!("{SEED} {map} both alive"),
                &[(nots[0], 0), (nots[1], 0)],
            )?;
            let all_cleared: usize = multi_node(
                a,
                AND,
                &format!("{SEED} {map} all cleared"),
                &[(gets[0], 0), (gets[1], 0)],
            )?;
            let one_cleared: usize = multi_node(
                a,
                AND,
                &format!("{SEED} {map} one cleared"),
                &[(both_alive, 0), (all_cleared, 0)],
            )?;
            let super_pal: &str = mp
                .palettes
                .get(&Tier::Super)
                .ok_or_else(|| E::Msg(format!("extra darkness: missing Super palette for {map}")))?;
            let med_pal: &str = mp
                .palettes
                .get(&Tier::Medium)
                .ok_or_else(|| E::Msg(format!("extra darkness: missing Medium palette for {map}")))?;
            hold_env_palette(a, &format!("{SEED} {map} env super"), super_pal, ENV_CHANGE_SPEED, both_alive, 1)?;
            hold_env_palette(a, &format!("{SEED} {map} env med"), med_pal, ENV_CHANGE_SPEED, one_cleared, 1)?;
            if newly_dead.len() == 2 {
                let p0: usize = multi_node(a, AND, &format!("{SEED} {map} partial 0"), &[(newly_dead[0], 1), (nots[1], 0)])?;
                let p1: usize = multi_node(a, AND, &format!("{SEED} {map} partial 1"), &[(newly_dead[1], 1), (nots[0], 0)])?;
                let any_p: usize = multi_node(a, OR, &format!("{SEED} {map} any partial"), &[(p0, 1), (p1, 1)])?;
                trigger_riddle(a, &format!("{SEED} {map} riddle partial"), RIDDLE_PARTIAL, any_p, 1)?;
                let f0: usize = multi_node(a, AND, &format!("{SEED} {map} final 0"), &[(newly_dead[0], 1), (gets[1], 0)])?;
                let f1: usize = multi_node(a, AND, &format!("{SEED} {map} final 1"), &[(newly_dead[1], 1), (gets[0], 0)])?;
                let any_f: usize = multi_node(a, OR, &format!("{SEED} {map} any final"), &[(f0, 1), (f1, 1)])?;
                if let Some(req_id) = ids.clear_reqs.first() {
                    let any_mob_dead: usize = multi_node(
                        a,
                        OR,
                        &format!("{SEED} {map} any mob dead"),
                        &[(mob_els[0], 0), (mob_els[1], 0)],
                    )?;
                    let clear_latched: usize = multi_node(
                        a,
                        AND,
                        &format!("{SEED} {map} clear latched"),
                        &[(any_mob_dead, 1), (all_cleared, 1)],
                    )?;
                    let req_delay: usize = delay_node(
                        a,
                        &format!("{SEED} {map} clear req delay 0"),
                        clear_latched,
                        1,
                        CLEAR_SKY_DELAY_FRAMES,
                    )?;
                    event_request_node(a, req_id, &format!("{SEED} {map} clear req 0"), (req_delay, 0))?;
                } else {
                    trigger_riddle(a, &format!("{SEED} {map} riddle final"), RIDDLE_FINAL, any_f, 1)?;
                }
            }
            ((all_cleared, 0), (all_cleared, 1))
        }
        _ => {
            let all_alive: usize = multi_node(
                a,
                AND,
                &format!("{SEED} {map} all alive"),
                &[(nots[0], 0), (nots[1], 0), (nots[2], 0)],
            )?;
            let all_cleared: usize = multi_node(
                a,
                AND,
                &format!("{SEED} {map} all cleared"),
                &[(gets[0], 0), (gets[1], 0), (gets[2], 0)],
            )?;
            let k1_0: usize = multi_node(
                a,
                AND,
                &format!("{SEED} {map} k1 0"),
                &[(gets[0], 0), (nots[1], 0), (nots[2], 0)],
            )?;
            let k1_1: usize = multi_node(
                a,
                AND,
                &format!("{SEED} {map} k1 1"),
                &[(nots[0], 0), (gets[1], 0), (nots[2], 0)],
            )?;
            let k1_2: usize = multi_node(
                a,
                AND,
                &format!("{SEED} {map} k1 2"),
                &[(nots[0], 0), (nots[1], 0), (gets[2], 0)],
            )?;
            let one_cleared: usize = multi_node(
                a,
                OR,
                &format!("{SEED} {map} one cleared"),
                &[(k1_0, 1), (k1_1, 1), (k1_2, 1)],
            )?;
            let k2_0: usize = multi_node(
                a,
                AND,
                &format!("{SEED} {map} k2 0"),
                &[(nots[0], 0), (gets[1], 0), (gets[2], 0)],
            )?;
            let k2_1: usize = multi_node(
                a,
                AND,
                &format!("{SEED} {map} k2 1"),
                &[(gets[0], 0), (nots[1], 0), (gets[2], 0)],
            )?;
            let k2_2: usize = multi_node(
                a,
                AND,
                &format!("{SEED} {map} k2 2"),
                &[(gets[0], 0), (gets[1], 0), (nots[2], 0)],
            )?;
            let two_cleared: usize = multi_node(
                a,
                OR,
                &format!("{SEED} {map} two cleared"),
                &[(k2_0, 1), (k2_1, 1), (k2_2, 1)],
            )?;
            let super_pal: &str = mp
                .palettes
                .get(&Tier::Super)
                .ok_or_else(|| E::Msg(format!("extra darkness: missing Super palette for {map}")))?;
            let med_pal: &str = mp
                .palettes
                .get(&Tier::Medium)
                .ok_or_else(|| E::Msg(format!("extra darkness: missing Medium palette for {map}")))?;
            let lit_pal: &str = mp
                .palettes
                .get(&Tier::Little)
                .ok_or_else(|| E::Msg(format!("extra darkness: missing Little palette for {map}")))?;
            hold_env_palette(a, &format!("{SEED} {map} env super"), super_pal, ENV_CHANGE_SPEED, all_alive, 1)?;
            hold_env_palette(a, &format!("{SEED} {map} env med"), med_pal, ENV_CHANGE_SPEED, one_cleared, 1)?;
            hold_env_palette(a, &format!("{SEED} {map} env lit"), lit_pal, ENV_CHANGE_SPEED, two_cleared, 1)?;
            if newly_dead.len() == 3 {
                let f0: usize = multi_node(
                    a,
                    AND,
                    &format!("{SEED} {map} final 0"),
                    &[(newly_dead[0], 1), (gets[1], 0), (gets[2], 0)],
                )?;
                let f1: usize = multi_node(
                    a,
                    AND,
                    &format!("{SEED} {map} final 1"),
                    &[(newly_dead[1], 1), (gets[0], 0), (gets[2], 0)],
                )?;
                let f2: usize = multi_node(
                    a,
                    AND,
                    &format!("{SEED} {map} final 2"),
                    &[(newly_dead[2], 1), (gets[0], 0), (gets[1], 0)],
                )?;
                let any_f: usize = multi_node(
                    a,
                    OR,
                    &format!("{SEED} {map} any final"),
                    &[(f0, 1), (f1, 1), (f2, 1)],
                )?;
                if let Some(req_id) = ids.clear_reqs.first() {
                    let any_mob_dead: usize = multi_node(
                        a,
                        OR,
                        &format!("{SEED} {map} any mob dead"),
                        &[(mob_els[0], 0), (mob_els[1], 0), (mob_els[2], 0)],
                    )?;
                    let clear_latched: usize = multi_node(
                        a,
                        AND,
                        &format!("{SEED} {map} clear latched"),
                        &[(any_mob_dead, 1), (all_cleared, 1)],
                    )?;
                    let req_delay: usize = delay_node(
                        a,
                        &format!("{SEED} {map} clear req delay 0"),
                        clear_latched,
                        1,
                        CLEAR_SKY_DELAY_FRAMES,
                    )?;
                    event_request_node(a, req_id, &format!("{SEED} {map} clear req 0"), (req_delay, 0))?;
                } else {
                    trigger_riddle(a, &format!("{SEED} {map} riddle final"), RIDDLE_FINAL, any_f, 1)?;
                }
                let any_d: usize = multi_node(
                    a,
                    OR,
                    &format!("{SEED} {map} any dead"),
                    &[(newly_dead[0], 1), (newly_dead[1], 1), (newly_dead[2], 1)],
                )?;
                let any_p: usize = multi_node(
                    a,
                    AND,
                    &format!("{SEED} {map} any partial"),
                    &[(any_d, 1), (any_f, 0)],
                )?;
                trigger_riddle(a, &format!("{SEED} {map} riddle partial"), RIDDLE_PARTIAL, any_p, 1)?;
            }
            ((all_cleared, 0), (all_cleared, 1))
        }
    };
    if let Some(indoor_pal) = crate::difficulty::darkness::indoor_palette_name(map) {
        hold_indoor_fixed_env_palette(a, &format!("{SEED} {map} env indoor"), &indoor_pal, cursed.0, cursed.1)?;
    }
    if mp.storm {
        hold_weather(a, &format!("{SEED} {map} storm"), STORM, 1, cursed.0, cursed.1)?;
        hold_weather_default(a, &format!("{SEED} {map} weather def"), 1, cleared.0, cleared.1)?;
    }
    let roam_sig: (usize, i16) = if !ids.extra_hands.is_empty()
        && let Some(hs) = has_soul
    {
        (
            multi_node(a, AND, &format!("{SEED} {map} roam soul"), &[(cursed.0, cursed.1 as u16), (hs, 0)])?,
            1,
        )
    } else {
        cursed
    };
    for (i, hid) in ids.extra_hands.iter().enumerate() {
        simple_actor_node(
            a,
            hid,
            &format!("{SEED} {map} roam {i}"),
            roam_sig,
            Some(cleared),
            false,
        )?;
    }
    for (i, bgm_id) in ids.bgms.iter().enumerate() {
        simple_actor_node(
            a,
            bgm_id,
            &format!("{SEED} {map} bgm {i}"),
            cursed,
            Some(cleared),
            false,
        )?;
    }
    let bad: Vec<String> = audit(a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("extra darkness: logic graph for {map} failed audit: {}", bad.join(", "))));
    }
    Ok(())
}

fn map_stem_and_age(map: &str) -> (String, Age) {
    if let Some(s) = map.strip_suffix("_Child") {
        (s.to_string(), Age::Child)
    } else if let Some(s) = map.strip_suffix("_Adult") {
        (s.to_string(), Age::Adult)
    } else {
        (map.to_string(), Age::Both)
    }
}

pub fn stage_all(rf: &mut Romfs, have: Have, plan: &DarknessPlan, soul_mode: crate::enemy_souls::Mode) -> Res<Vec<Out>> {
    let mut ignored: Vec<(String, Age, [f64; 3], u32)> = Vec::new();
    stage_all_with_joints(rf, have, plan, soul_mode, &mut ignored)
}

pub fn stage_all_with_joints(
    rf: &mut Romfs,
    have: Have,
    plan: &DarknessPlan,
    soul_mode: crate::enemy_souls::Mode,
    joints_out: &mut Vec<(String, Age, [f64; 3], u32)>,
) -> Res<Vec<Out>> {
    let base_graph: Vec<u8> = read_src(rf, have, GRAPH)?;
    let ed: &Data = ed::data()?;
    let mut outs: Vec<Out> = Vec::new();
    for mp in plan.maps.values() {
        let map: &str = &mp.map;
        let path_s: String = map_file(map, "Static");
        let path_d: String = map_file(map, "Dynamic");
        let zs_s: Vec<u8> = read_src(rf, have, &path_s)?;
        let zs_d: Vec<u8> = read_src(rf, have, &path_d)?;
        let dict_s: u32 = dict_id(&zs_s).unwrap_or(BANC_DICT);
        let raw_s: Vec<u8> = rf.zs.decompress(&zs_s)?;
        let raw_d: Vec<u8> = rf.zs.decompress(&zs_d)?;
        let raws: [&[u8]; 2] = [&raw_s, &raw_d];
        let mut ys: Byml = Byml::parse(&raw_s)?;
        let yd: Byml = Byml::parse(&raw_d)?;
        let existing_joints: u32 = map_joint_count(ed, &ys, &yd);

        let mut taken_h: Vec<u64> = Vec::new();
        let mut taken_id: Vec<String> = Vec::new();
        let mut refs: Vec<Node> = Vec::new();
        let mut mob_ids: Vec<(String, Vec<String>)> = Vec::new();
        let mut clear_req_ids: Vec<String> = Vec::new();
        let mut extra_hand_ids: Vec<String> = Vec::new();
        let bgm_pos: [f32; 3] = DEFAULT_BGM_POS;

        let soul_flag: Option<String> = soul_flag_for(map, soul_mode);
        if mp.is_host {
            let mob_n: usize = mp.dead_hands as usize;
            let mob_joints: u32 = mob_n as u32 * (MOB_JOINTS + 4 * HAND_JOINTS);
            let budget_left: u32 = MAX_MAP_JOINTS.saturating_sub(existing_joints + mob_joints + 1);
            let max_by_budget: usize = (budget_left / HAND_JOINTS) as usize;
            let want_hands: usize = (mp.hands.max_active as usize).min(max_by_budget);
            let (stem, age): (String, Age) = map_stem_and_age(map);
            let (mob_spots, hand_spots): (Vec<Spot>, Vec<Spot>) = pick_spots(ed, map, clear_sky::has_open_sky(map), mob_n, want_hands)?;
            for (i, spot) in mob_spots.iter().enumerate() {
                joints_out.push((
                    stem.clone(),
                    age,
                    [f64::from(spot.pos[0]), f64::from(spot.pos[1]), f64::from(spot.pos[2])],
                    MOB_JOINTS + 4 * HAND_JOINTS,
                ));
                let (mut body, mut hands): (Node, Vec<Node>) =
                    mob_nodes(spot, &raws, &mut taken_h, &format!("{SEED} {map} mob {i}"));
                if let Some(sf) = soul_flag.as_deref() {
                    body.set(enemy_presence::KEY, enemy_presence::presence(sf));
                    for h in &mut hands {
                        h.set(enemy_presence::KEY, enemy_presence::presence(sf));
                    }
                }
                let bh: u64 = hash_of(&body).ok_or(E::Format("extra darkness: mob missing hash"))?;
                let bid: String = id_for(MOB_CLASS, &format!("{SEED} {map} mob {i} id"), &taken_id);
                taken_id.push(bid.clone());
                refs.push(link(&bid, bh));
                let mut hids: Vec<String> = Vec::with_capacity(hands.len());
                let mut group_hs: Vec<u64> = vec![bh];
                for (j, h) in hands.iter().enumerate() {
                    let hh: u64 = hash_of(h).ok_or(E::Format("extra darkness: mob hand missing hash"))?;
                    let hid: String = id_for(MOB_HAND_CLASS, &format!("{SEED} {map} mob {i} hand {j} id"), &taken_id);
                    taken_id.push(hid.clone());
                    refs.push(link(&hid, hh));
                    hids.push(hid);
                    group_hs.push(hh);
                }
                group_hs.sort();
                let acts: &mut Vec<Node> = ensure_list(&mut ys, "Actors")?;
                acts.push(body);
                acts.extend(hands);
                for shared_name in SHARED {
                    if ys.root.get(shared_name).is_some() {
                        ensure_list(&mut ys, shared_name)?
                            .push(Node::Arr(group_hs.iter().map(|h| Node::U64(*h)).collect()));
                    }
                }
                mob_ids.push((bid, hids));
                if i == 0 && clear_sky::has_open_sky(map) {
                    let req_h: u64 = next_hash(&raws, &mut taken_h, &format!("{SEED} {map} mob {i} clear req"));
                    let req_id: String = id_for(clear_sky::REQ_ACTOR, &format!("{SEED} {map} mob {i} clear req id"), &taken_id);
                    taken_id.push(req_id.clone());
                    let mut req_node: Node = actor(clear_sky::REQ_ACTOR, req_h, spot.pos, [0.0; 3]);
                    let mut req_dyn: Vec<(String, Node)> = vec![
                        ("RequestEventName".to_string(), Node::Str(clear_sky::EVENT_NAME.to_string())),
                    ];
                    if let Some(rm) = spot.room {
                        req_dyn.push((ROOM_KEY.to_string(), Node::I32(rm)));
                    }
                    req_dyn.sort_by(|a, b| a.0.cmp(&b.0));
                    req_node.set("Dynamic", Node::Map(req_dyn));
                    ensure_list(&mut ys, "Actors")?.push(req_node);
                    refs.push(link(&req_id, req_h));
                    clear_req_ids.push(req_id);
                }
            }
            for (i, spot) in hand_spots.iter().enumerate() {
                joints_out.push((
                    stem.clone(),
                    age,
                    [f64::from(spot.pos[0]), f64::from(spot.pos[1]), f64::from(spot.pos[2])],
                    HAND_JOINTS,
                ));
                let mut h: Node = roam_hand_node(spot, &raws, &mut taken_h, &format!("{SEED} {map} roam {i}"));
                if let Some(sf) = soul_flag.as_deref() {
                    h.set(enemy_presence::KEY, enemy_presence::presence(sf));
                }
                let hh: u64 = hash_of(&h).ok_or(E::Format("extra darkness: roam hand missing hash"))?;
                let hid: String = id_for(HAND_CLASS, &format!("{SEED} {map} roam {i} id"), &taken_id);
                taken_id.push(hid.clone());
                refs.push(link(&hid, hh));
                ensure_list(&mut ys, "Actors")?.push(h);
                extra_hand_ids.push(hid);
            }
        }

        let bgm_gyaml: String = bgm_actor_name(&mp.bgm);
        let bgm_spots: Vec<[f32; 3]> = if map.starts_with("HyruleField") {
            vec![
                bgm_pos,
                [-250.0, -200.0, 400.0],
                [0.0, -200.0, 350.0],
                [0.0, -200.0, -300.0],
            ]
        } else {
            vec![bgm_pos]
        };
        let mut bgm_ids: Vec<String> = Vec::with_capacity(bgm_spots.len());
        let acts: &mut Vec<Node> = ensure_list(&mut ys, "Actors")?;
        for (idx, pos) in bgm_spots.iter().enumerate() {
            let area_h: u64 = next_hash(&raws, &mut taken_h, &format!("{SEED} {map} bgm area {idx}"));
            let mut area_node: Node = actor("Area", area_h, *pos, [0.0; 3]);
            area_node.set("Scale", floats(BGM_SCALE));
            let bgm_h: u64 = next_hash(&raws, &mut taken_h, &format!("{SEED} {map} bgm {idx}"));
            let bgm_id: String = id_for(&bgm_gyaml, &format!("{SEED} {map} bgm id {idx}"), &taken_id);
            taken_id.push(bgm_id.clone());
            let mut bgm_node: Node = actor(&bgm_gyaml, bgm_h, *pos, [0.0; 3]);
            bgm_node.set("Links", Node::Arr(vec![ref_link(bgm_h, area_h)]));
            acts.push(area_node);
            acts.push(bgm_node);
            refs.push(link(&bgm_id, bgm_h));
            bgm_ids.push(bgm_id);
        }

        let (module_path, graph_path): (String, String) = logic_paths(map);
        let grp_h: u64 = next_hash(&raws, &mut taken_h, &format!("{SEED} {map} group"));
        let mut grp: Node = Node::Map(Vec::new());
        grp.set("Hash", Node::U64(grp_h));
        grp.set("Logic", Node::Str(module_path));
        grp.set("References", Node::Arr(refs));
        let gs: &mut Vec<Node> = ensure_list(&mut ys, "AiGroups")?;
        let pos: usize = gs.iter().position(|x| hash_of(x).is_some_and(|v| v > grp_h)).unwrap_or(gs.len());
        gs.insert(pos, grp);

        let bs: Vec<u8> = ys.write()?;
        outs.push(Out {
            path: path_s,
            old: raw_s.len(),
            new: bs.len(),
            z: zs::compress_raw(&bs, Some(dict_s))?,
        });

        let mut a: Ainb = Ainb::parse(&base_graph)?;
        let ids: WiredIds = WiredIds {
            mobs: mob_ids,
            clear_reqs: clear_req_ids,
            extra_hands: extra_hand_ids,
            bgms: bgm_ids,
        };
        wire_logic(&mut a, mp, &ids, soul_flag.as_deref())?;
        let graph_bytes: Vec<u8> = a.write()?;
        outs.push(Out { path: graph_path, old: 0, new: graph_bytes.len(), z: graph_bytes });
    }
    Ok(outs)
}

pub(crate) fn build_bgm_pack(base: &[Entry], class: &str, track: &str) -> Res<Vec<Entry>> {
    let mut es: Vec<Entry> = Vec::with_capacity(base.len());
    let bgm_param_path: String =
        format!("Sound/Bgm/Game/AreaBgmParam/{class}.game__sound__AreaBgmParam.bgyml");
    let slink_path: String =
        format!("Component/SLink/{class}.engine__component__SLinkParam.bgyml");
    let gpt_path: String = pk::table_file(class);
    let actor_path: String = pk::actor_file(class);
    for e in base {
        if e.name.contains(BGM_BASE) {
            continue;
        }
        es.push(e.clone());
    }
    let player: String = crate::difficulty::darkness::area_bgm_player_name(track);
    let bgm_param: Vec<u8> = Byml {
        root: Node::Map(vec![
            ("AreaBgmName".to_string(), Node::Str(player.clone())),
            ("AreaBgmNameHash".to_string(), Node::U32(murmur3_32(player.as_bytes(), 0))),
            ("IsIgnoreEffectiveDistance".to_string(), Node::Bool(true)),
            ("IsIndoorBgm".to_string(), Node::Bool(false)),
            ("Priority".to_string(), Node::F32(10.0)),
        ]),
        version: 7,
        big: false,
    }
    .write()?;
    let slink: Vec<u8> = Byml {
        root: Node::Map(vec![
            ("IsNotifyErrorIfNotFoundXLink".to_string(), Node::Bool(false)),
            ("UserName".to_string(), Node::Str(track.to_string())),
        ]),
        version: 7,
        big: false,
    }
    .write()?;
    let gpt: Vec<u8> = Byml {
        root: Node::Map(vec![
            (
                "$parent".to_string(),
                Node::Str("Work/GameParameter/GameParameterTable/AreaBgmBase.engine__actor__GameParameterTable.gyml".to_string()),
            ),
            (
                "Components".to_string(),
                Node::Map(vec![("AreaBgmParam".to_string(), Node::Str(format!("?{bgm_param_path}")))]),
            ),
        ]),
        version: 7,
        big: false,
    }
    .write()?;
    let ap: Vec<u8> = Byml {
        root: Node::Map(vec![
            ("$parent".to_string(), Node::Str("Work/Actor/AreaBgmBase.engine__actor__ActorParam.gyml".to_string())),
            (
                "Components".to_string(),
                Node::Map(vec![
                    (
                        "ActorGameDataSetting".to_string(),
                        Node::Str("?Component/ActorGameDataSetting/AlwaysRespawn.game__component__ActorGameDataSetting.bgyml".to_string()),
                    ),
                    (
                        "ActorLogicNodeRef".to_string(),
                        Node::Str("Work/Logic/NodeDefinition/Node/ActorLogicSimpleActor.aidefn".to_string()),
                    ),
                    ("GameParameterTableRef".to_string(), Node::Str(format!("?{gpt_path}"))),
                    (
                        "PreActorSettingRef".to_string(),
                        Node::Str("?ActorSystem/PreActorSetting/ActorOnly.game__actor__PreActorSetting.bgyml".to_string()),
                    ),
                    ("SLinkRef".to_string(), Node::Str(format!("?{slink_path}"))),
                ]),
            ),
        ]),
        version: 7,
        big: false,
    }
    .write()?;
    es.push(Entry { name: bgm_param_path, data: bgm_param });
    es.push(Entry { name: slink_path, data: slink });
    es.push(Entry { name: gpt_path, data: gpt });
    es.push(Entry { name: actor_path, data: ap });
    Ok(es)
}

fn stage_bgm_actor(
    rf: &mut Romfs,
    have: &dyn Fn(&str) -> Option<Vec<u8>>,
    rst: &Rst,
    m: &mut Made,
    tables: &mut Tables,
    track: &str,
) -> Res<()> {
    let class: String = bgm_actor_name(track);
    if rf.has(&pk::pack_of(&class))? {
        return Err(E::Msg(format!("extra darkness: game already ships {class}")));
    }
    let bz: Vec<u8> = pk::read_z(rf, have, &pk::pack_of(BGM_BASE))?;
    let braw: Vec<u8> = rf.zs.decompress(&bz)?;
    let base: Vec<Entry> = sarc::parse(&braw)?;
    let pid: u32 = dict_id(&bz).unwrap_or(PACK_DICT);
    let near: Vec<(String, usize)> = base.iter().map(|e| (e.name.clone(), e.data.len())).collect();
    let es: Vec<Entry> = build_bgm_pack(&base, &class, track)?;
    let raw: Vec<u8> = sarc::write(&es)?;
    for e in es.iter().filter(|e| !base.iter().any(|b| b.name == e.name)) {
        match file_size(rst, &near, &e.name, e.data.len()) {
            Ok(sz) => m.sizes.push((e.name.clone(), sz)),
            Err(_) if rst.get(&e.name).is_some_and(|sz| sz as usize >= e.data.len()) => {}
            Err(err) => return Err(err),
        }
    }
    pk::grown(m, rst, &es, &[&base]);
    pk::packed(m, &class, &raw, pid)?;
    pk::rows_as("extra darkness", &mut tables.info, &mut tables.game, BGM_BASE, &class, braw.len(), raw.len())?;
    if !tables.tag.tags_of(BGM_BASE).is_empty() {
        pk::tags_as("extra darkness", &mut tables.tag, BGM_BASE, &class)?;
    }
    Ok(())
}

pub fn write_packs(rf: &mut Romfs, pack: &Pack, rst: &mut Option<Rst>, plan: &DarknessPlan) -> Res<usize> {
    let mut tracks: BS<String> = BS::new();
    for mp in plan.maps.values() {
        if !mp.bgm.is_empty() {
            tracks.insert(mp.bgm.clone());
        }
    }
    if tracks.is_empty() {
        return Ok(0);
    }
    pk::write_staged(rf, pack, rst, "extra darkness: no size table", |rf, have, t| {
        let mut m: Made = Made::default();
        let mut tables: Tables = Tables::load(rf, have)?;
        for track in &tracks {
            stage_bgm_actor(rf, have, t, &mut m, &mut tables, track)?;
        }
        tables.outs(&mut m.outs)?;
        Ok(m)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::darkness::{config, plan, Config};

    fn open_sky_plan() -> DarknessPlan {
        let cfg: &Config = config().unwrap();
        let mut p: DarknessPlan = plan("dark-grotto-test", 10, cfg);
        p.maps.retain(|m, mp| mp.is_host && clear_sky::has_open_sky(m));
        p
    }

    fn picks(d: &Data, mp: &MapPlan) -> (Vec<Spot>, Vec<Spot>) {
        pick_spots(d, &mp.map, clear_sky::has_open_sky(&mp.map), mp.dead_hands as usize, mp.hands.max_active as usize)
            .unwrap_or_else(|e| panic!("{}: {e}", mp.map))
    }

    fn surface_floor(map: &str) -> Option<f32> {
        match split_map_age(map).0 {
            "SacredForestMeadow" | "ZoraRiver" => Some(95.0),
            "DeathMountainTrail" => Some(90.0),
            _ => None,
        }
    }

    #[test]
    fn bug_sfm_extra_darkness_no_grotto_spawns() {
        let d: &Data = ed::data().unwrap();
        let p: DarknessPlan = open_sky_plan();
        let mut low: Vec<String> = Vec::new();
        for map in ["SacredForestMeadow_Child", "SacredForestMeadow_Adult"] {
            let mp: &MapPlan = &p.maps[map];
            let (mobs, hands): (Vec<Spot>, Vec<Spot>) = picks(d, mp);
            assert_eq!(mobs.len(), mp.dead_hands as usize, "{map}");
            assert!(!hands.is_empty(), "{map} lost its roaming hands");
            for s in mobs.iter().chain(&hands).filter(|s| s.pos[1] < 95.0) {
                low.push(format!("{map} {:?}", s.pos));
            }
        }
        assert!(low.is_empty(), "{} spots in SFM grottos: {low:?}", low.len());
    }

    #[test]
    fn bug_outdoor_extra_darkness_no_grotto_spawns() {
        let d: &Data = ed::data().unwrap();
        let p: DarknessPlan = open_sky_plan();
        assert!(p.maps.len() >= 20, "only {} outdoor host maps", p.maps.len());
        let mut wrong: Vec<String> = Vec::new();
        for mp in p.maps.values() {
            let map: &str = &mp.map;
            let base: &str = split_map_age(map).0;
            let known: Vec<(&str, [f32; 3])> = d
                .placements
                .iter()
                .filter(|x| x.map == base)
                .filter_map(|x| x.region.as_deref().filter(|r| r.contains("Grotto")).map(|r| (r, point_of(x))))
                .collect();
            let (mobs, hands): (Vec<Spot>, Vec<Spot>) = picks(d, mp);
            assert_eq!(mobs.len(), mp.dead_hands as usize, "{map}");
            for s in mobs.iter().chain(&hands) {
                if let Some((r, _)) = known.iter().find(|(_, g)| dist_sq(s.pos, *g) < 225.0) {
                    wrong.push(format!("{map} {:?} beside {r}", s.pos));
                }
                if surface_floor(map).is_some_and(|y| s.pos[1] < y) {
                    wrong.push(format!("{map} {:?} below the surface", s.pos));
                }
            }
        }
        assert!(wrong.is_empty(), "{} spots in grottos: {wrong:#?}", wrong.len());
    }

    #[test]
    fn bug_outdoor_maps_without_a_storm_are_staged_as_open_sky() {
        let dir: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !dir.is_dir() {
            return;
        }
        let d: &Data = ed::data().unwrap();
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let mut p: DarknessPlan = open_sky_plan();
        p.maps.retain(|_, mp| !mp.storm);
        assert!(!p.maps.is_empty());
        let outs: Vec<Out> = stage_all(&mut rf, &|_| None, &p, crate::enemy_souls::Mode::Off).unwrap();
        for mp in p.maps.values() {
            let path: String = map_file(&mp.map, "Static");
            let o: &Out = outs.iter().find(|o| o.path == path).unwrap();
            let y: Byml = Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            let acts: &[Node] = y.root.get("Actors").and_then(Node::as_arr).unwrap();
            let staged = |class: &str| -> Vec<Node> {
                acts.iter()
                    .filter(|a| a.get("Gyaml").and_then(Node::as_str) == Some(class))
                    .filter_map(|a| a.get("Translate").cloned())
                    .collect()
            };
            let (mobs, hands): (Vec<Spot>, Vec<Spot>) = picks(d, mp);
            let want_mobs: Vec<Node> = mobs.iter().map(|s| floats(s.pos)).collect();
            assert_eq!(staged(MOB_CLASS), want_mobs, "{} Mob spots", mp.map);
            let want_hands: Vec<Node> = hands.iter().map(|s| floats([s.pos[0], s.pos[1] - HAND_SINK, s.pos[2]])).collect();
            let got_hands: Vec<Node> = staged(HAND_CLASS);
            assert!(!got_hands.is_empty(), "{} has no roaming hands", mp.map);
            assert_eq!(got_hands, want_hands[..got_hands.len()], "{} roaming hand spots", mp.map);
        }
    }

    #[test]
    fn host_maps_wire_trigger_request_autosave_per_dead_hand() {
        let dir: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !dir.is_dir() {
            return;
        }
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let cfg: &Config = config().unwrap();
        let mut p: DarknessPlan = plan("dark-autosave-test", 10, cfg);
        p.maps.retain(|m, _| {
            matches!(
                m.as_str(),
                "Graveyard_Child" | "HyruleField_Child" | "BottomOfTheWell" | "KakarikoVillage_Child"
            )
        });
        let outs: Vec<Out> = stage_all(&mut rf, &|_| None, &p, crate::enemy_souls::Mode::Off).unwrap();
        let check = |map: &str, want: usize| {
            let (_, gp): (String, String) = logic_paths(map);
            let o: &Out = outs.iter().find(|x| x.path == gp).unwrap();
            let a: Ainb = Ainb::parse(&o.z).unwrap();
            assert!(audit(&a).is_empty(), "{map} logic graph failed audit");
            let count: usize = (0..a.els.len()).filter(|&i| a.el_name(i) == AUTO_SAVE).count();
            assert_eq!(count, want, "{map} autosave trigger count");
        };
        check("Graveyard_Child", 1);
        check("HyruleField_Child", 2);
        check("BottomOfTheWell", 1);
        check("KakarikoVillage_Child", 0);
    }
}
