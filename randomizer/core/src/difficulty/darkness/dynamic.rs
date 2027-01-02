use std::collections::{BTreeMap as BM, BTreeSet as BS, HashMap as HM};

use crate::ainb::build::{Spec, QUERY};
use crate::ainb::{audit, Ainb};
use crate::byml::{Byml, Node};
use crate::custom_enemies::dead_hand::{HAND_CLASS, MOB_CLASS, MOB_HAND_CLASS};
use crate::custom_enemies::pack::{self as pk, Made, Tables};
use crate::difficulty::ambush::{actor, euler, floats, fresh, link};
use crate::agony_stone::area::LIT;
use crate::difficulty::darkness::navi_light::{Lamp, COOL, OFF_INTENSITY, WARM};
use crate::difficulty::darkness::{clear_sky, roam, DarknessPlan, MapPlan, Tier, STORM};
use crate::difficulty::encounters::{dead_hand_nodes, HANDS};
use crate::difficulty::ground::{self, Ground as Gr};
use crate::difficulty::pools::Pools;
use crate::difficulty::{enemy_presence, hook};
use crate::difficulty::gates::{
    id_for, map_file, BOOL, CREATE, DELETE, DELAY_NODE, F32, GRAPH, INT, NAME, NODE, RESPAWN,
    SHARED, STR,
};
use crate::difficulty::saved_flags;
use crate::enemy_rando::data::{self as ed, Age, Anchor, Data, Placement, Scope};
use crate::enemy_rando::joint_budget::Reserved;
use crate::enemy_rando::plan::always;
use crate::error::{Error as E, Res};
use crate::flow_locations::dict_id;
use crate::gerudo_card::{bool_node, multi_node, AND, OR};
use crate::modpack::Pack;
use crate::murmur::murmur3_32;
use crate::pickup_pack::rows::{self, ACTOR_INFO};
use crate::pickup_pack::sizes::file_size;
use crate::pickup_pack::PACK_DICT;
use crate::placement::hash_of;
use crate::qol::Have;
use crate::rng::Rng;
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::sarc::{self, Entry};
use crate::staging::{Out, BANC_DICT};
use crate::zs;

pub const BGM_BASE: &str = "BGM_Common_Dungeon";
pub const BGM_PREFIX: &str = "BGM_OotrrDark_";
pub const LOGIC_PREFIX: &str = "Ootrr_Darkness_";
const FOUNTAIN_PACK: &str = "Pack/Actor/BGM_GreatFairyFountain.pack.zs";
const FOUNTAIN_PARAM: &str = "Sound/Bgm/Game/AreaBgmParam/BGM_GreatFairyFountain.game__sound__AreaBgmParam.bgyml";
const CURSE_PRIORITY: f32 = 10.0;
const FOUNTAIN_PRIORITY: f32 = 11.0;
pub const MAX_MAP_JOINTS: u32 = 3_000;
const MOB_BODY_JOINTS: u32 = 45;
pub const HAND_JOINTS: u32 = 18;
pub const MOB_JOINTS: u32 = MOB_BODY_JOINTS + HANDS as u32 * HAND_JOINTS;
const BGM_SCALE: [f32; 3] = [2000.0, 2000.0, 2000.0];
const DEFAULT_BGM_POS: [f32; 3] = [0.0, -200.0, 0.0];
const MIN_SPOT_DIST_SQ: f64 = 36.0;
const SEEDED_DIST_SQ: f64 = 100.0 * 100.0;
pub(super) const OPEN_SKY_HEADROOM: f32 = 12.0;
const COLOSSUS_MAX_Y: f64 = 110.0;
const MINIBOSS_STEMS: [&str; 8] = [
    "DarkLink",
    "IronKnuckle",
    "FlareDancer",
    "BigOcto",
    "Poe_",
    "DeadHand",
    "Stalfos",
    "Lizalfos",
];
const ROOM_BONUS_SQ: f64 = 1_000_000.0;
const SEED: &str = "ootrr extra darkness";
const SETTLE_FRAMES: f32 = 60.0;
const CLEAR_SKY_DELAY_FRAMES: f32 = 12.0;
const HAND_SINK: f32 = 0.35;
const ENV_HOLD: &str = "HoldWmSetEnvPalette";
const INDOOR_ENV_HOLD: &str = "HoldWmSetIndoorFixedEnvPalette";
const ENV_CHANGE_SPEED: i32 = 3;
const ENV_PRIORITY: i32 = 2;
const WEATHER_HOLD: &str = "HoldWmSetWeather";
const WEATHER_DEFAULT: &str = "HoldWmSetWeatherDefault";
const RIDDLE: &str = "TriggerGeneralStartReadRiddle";
const RIDDLE_FINAL: i32 = 0;
const RIDDLE_PARTIAL: i32 = 1;
pub const RIG_LIGHT: &str = "TriggerRequestSetLocationalLightRigParam";
pub const NAVI_ON_FRAMES: i32 = 0;
pub const NAVI_OFF_FRAMES: i32 = 30;
pub const GEM_ON_FRAMES: i32 = 15;
pub const GEM_OFF_FRAMES: i32 = 0;
pub const GEM_SETTLE_FRAMES: f32 = 15.0;
pub const GEM_WORN: &str = "PlayerStatus.IsEquipAgonyStone";
const VEC3: usize = 4;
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
    vec![GRAPH.to_string(), pk::pack_of(BGM_BASE), FOUNTAIN_PACK.to_string()]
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
        if let Some(k) = d.kind(g).filter(|_| g != MOB_HAND_CLASS) {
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

pub(super) fn floor_metrics(p: &Placement) -> Option<(f32, f32)> {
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

fn is_grotto_spot(p: &Placement, indoor: bool) -> bool {
    if let Some(reg) = p.region.as_deref() {
        let low: String = reg.to_ascii_lowercase();
        if low.contains("grotto") || low.contains("hidinghole") || low.contains("hiddenhole") {
            return true;
        }
    }
    if !indoor
        && p.source != ed::Source::Extra
        && let Some((_, headroom)) = floor_metrics(p)
        && headroom < 25.0
    {
        return true;
    }
    false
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
        pos: [p.pos[0] as f32, p.pos[1] as f32, p.pos[2] as f32],
        rot_deg: p.rot_y as f32,
        room: p.room.map(|r| r as i32),
        clear_radius,
    }
}

pub(super) fn dist_sq(a: [f32; 3], b: [f32; 3]) -> f64 {
    let dx: f64 = f64::from(a[0] - b[0]);
    let dy: f64 = f64::from(a[1] - b[1]);
    let dz: f64 = f64::from(a[2] - b[2]);
    dx * dx + dy * dy + dz * dz
}

fn valid_floor_candidate(p: &Placement, base: &str, indoor: bool) -> bool {
    p.map == base
        && p.scope == Scope::Enemy
        && p.kind != "Enemy_DeadHand"
        && p.kind != "Enemy_DeadHand_Hand"
        && !is_grotto_spot(p, indoor)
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
    if sp.water_depth.is_some() || sp.has_voids == Some(true) {
        return false;
    }
    if strict_surface && sp.floor_drop.is_some_and(|d| d > 1.5) {
        return false;
    }
    true
}

pub(super) fn gather_raw_placements(d: &Data, map: &str, open_sky: bool, min_want: usize) -> Res<Vec<Placement>> {
    let (base, want_age): (&str, Option<Age>) = split_map_age(map);
    let indoor: bool = !open_sky;
    let mut out: Vec<Placement> = Vec::new();
    let extras: Vec<Placement> = ed::extra_fill(0)?;
    for p in &extras {
        if valid_floor_candidate(p, base, indoor) && age_matches(p.age, want_age) {
            out.push(p.clone());
        }
    }
    if want_age.is_some() && out.len() < min_want {
        for p in &extras {
            if valid_floor_candidate(p, base, indoor) && !age_matches(p.age, want_age) {
                out.push(p.clone());
            }
        }
    }
    if out.len() < min_want {
        for p in &d.placements {
            if valid_floor_candidate(p, base, indoor) && age_matches(p.age, want_age) {
                out.push(p.clone());
            }
        }
    }
    if want_age.is_some() && out.len() < min_want {
        for p in &d.placements {
            if valid_floor_candidate(p, base, indoor) && !age_matches(p.age, want_age) {
                out.push(p.clone());
            }
        }
    }
    Ok(out)
}

pub(super) fn hand_candidates(raw: &[Placement]) -> Vec<Spot> {
    raw.iter().filter(|p| is_open_mob_spot(p, roam::WALL_CLEAR, true)).map(spot_from).collect()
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

pub(super) fn is_seeded_map(map: &str) -> bool {
    matches!(split_map_age(map).0, "HyruleField" | "DesertColossus")
}

pub(super) fn is_seeded_spot(p: &Placement) -> bool {
    let open: bool = floor_metrics(p).is_some_and(|(_, h)| h >= OPEN_SKY_HEADROOM);
    let dry: bool = p.spot.as_ref().is_some_and(|s| s.water_near != Some(true));
    let low: bool = p.map != "DesertColossus" || p.pos[1] <= COLOSSUS_MAX_Y;
    open && dry && low
}

fn is_miniboss(kind: &str) -> bool {
    let bare: &str = kind.strip_prefix("Enemy_").unwrap_or(kind);
    let stem: &str = bare.strip_prefix("MiddleBoss_").unwrap_or(bare);
    MINIBOSS_STEMS.iter().any(|s| stem.starts_with(s))
}

fn miniboss_rooms(d: &Data, map: &str) -> BS<i32> {
    if clear_sky::has_open_sky(map) {
        return BS::new();
    }
    let base: &str = split_map_age(map).0;
    d.placements
        .iter()
        .filter(|p| p.map == base && p.source == ed::Source::Vanilla && is_miniboss(&p.kind))
        .filter_map(|p| p.room.map(|r| r as i32))
        .collect()
}

fn pick_seeded(cands: &[Spot], mob_count: usize, r: &mut Rng) -> Vec<Spot> {
    let mut order: Vec<Spot> = cands.to_vec();
    r.shuffle(&mut order);
    let mut mobs: Vec<Spot> = Vec::with_capacity(mob_count);
    for s in order {
        if mobs.len() < mob_count && mobs.iter().all(|m| dist_sq(m.pos, s.pos) >= SEEDED_DIST_SQ) {
            mobs.push(s);
        }
    }
    mobs
}

fn pick_mobs(raw: &[Placement], mob_count: usize, avoid: &BS<i32>, mut rng: Option<Rng>) -> Vec<Spot> {
    for skip_rooms in [true, false] {
        for &(min_clear, strict) in &[(4.5_f32, true), (3.5_f32, true), (2.5_f32, true), (2.0_f32, false), (0.0_f32, false)] {
            if skip_rooms && !strict {
                continue;
            }
            let mut cands: Vec<Spot> = raw
                .iter()
                .filter(|p| is_open_mob_spot(p, min_clear, strict))
                .map(spot_from)
                .filter(|s| !skip_rooms || s.room.is_none_or(|x| !avoid.contains(&x)))
                .collect();
            cands.sort_by(|a, b| b.clear_radius.total_cmp(&a.clear_radius));
            let picked: Vec<Spot> = match rng.as_mut() {
                Some(r) => pick_seeded(&cands, mob_count, r),
                None => pick_from_cands(&cands, mob_count),
            };
            if picked.len() == mob_count {
                return picked;
            }
        }
    }
    Vec::new()
}

pub(super) fn mob_spots(d: &Data, mp:&MapPlan, seed: &str) -> Res<Vec<Spot>> {
    let map: &str = &mp.map;
    let mob_count: usize = mp.dead_hands as usize;
    let seeded: bool = is_seeded_map(map);
    let mut raw: Vec<Placement> = gather_raw_placements(d, map, mp.storm, mob_count)?;
    if seeded {
        raw.retain(is_seeded_spot);
    } else if raw.len() < mob_count && mp.storm {
        raw = gather_raw_placements(d, map, false, mob_count)?;
    }
    let mut mobs: Vec<Spot> = Vec::new();
    if let Some(pos) = mp.fixed_pos
        && mob_count == 1
    {
        mobs.push(Spot { pos, rot_deg: 0.0, room: None, clear_radius: 5.0 });
    } else {
        let avoid: BS<i32> = miniboss_rooms(d, map);
        let rng: Option<Rng> = seeded.then(|| Rng::from_text(&format!("{seed} extra_darkness spot {map}")));
        mobs.extend(pick_mobs(&raw, mob_count, &avoid, rng));
        if mobs.len() < mob_count && mp.storm && !seeded {
            raw = gather_raw_placements(d, map, false, mob_count)?;
            mobs = pick_mobs(&raw, mob_count, &avoid, None);
        }
    }
    if mobs.len() < mob_count {
        return Err(E::Msg(format!(
            "extra darkness: not enough floor spots for {map} (needed {mob_count}, found {})",
            mobs.len()
        )));
    }
    Ok(mobs)
}

fn set_room(n: &mut Node, room: i32) {
    let mut dyn_map: Vec<(String, Node)> = match n.get("Dynamic") {
        Some(Node::Map(m)) => m.clone(),
        _ => Vec::new(),
    };
    dyn_map.push((ROOM_KEY.to_string(), Node::I32(room)));
    dyn_map.sort_by(|a, b| a.0.cmp(&b.0));
    n.set("Dynamic", Node::Map(dyn_map));
}

fn mob_nodes(spot: &Spot, raws: &[&[u8]], taken: &mut Vec<u64>, seed: &str, ground: Option<&Gr>) -> (Node, Vec<Node>) {
    let yaw: f32 = spot.rot_deg.to_radians();
    let (mut body, mut hands): (Node, Vec<Node>) = dead_hand_nodes(spot.pos, yaw, raws, seed, ground);
    body.set("Rotate", floats(euler(0.0, yaw)));
    for n in std::iter::once(&mut body).chain(hands.iter_mut()) {
        taken.extend(hash_of(n));
        if let Some(rm) = spot.room {
            set_room(n, rm);
        }
    }
    (body, hands)
}

fn roam_hand_node(spot: &Spot, raws: &[&[u8]], taken: &mut Vec<u64>, seed: &str, open_sky: bool) -> Node {
    let yaw: f32 = spot.rot_deg.to_radians();
    let hh: u64 = next_hash(raws, taken, seed);
    let sink: f32 = if open_sky { HAND_SINK } else { 0.0 };
    let pos: [f32; 3] = [spot.pos[0], spot.pos[1] - sink, spot.pos[2]];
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

fn set_rig_light(a: &mut Ainb, seed: &str, lamp: &Lamp, intensity: f32, frames: i32, from: usize, plug: i16) -> Res<usize> {
    let name: Vec<u8> = a.pool.add(lamp.name).to_le_bytes().to_vec();
    let color: Vec<u8> = lamp.color.iter().flat_map(|c| c.to_le_bytes()).collect();
    let mut s: Spec = Spec::node(RIG_LIGHT, seed)
        .constant(INT, "TransitionFrameNum", frames.to_le_bytes().to_vec())
        .linked(BOOL, "IsDrive", from, plug)
        .constant(F32, "Intensity", intensity.to_le_bytes().to_vec())
        .constant(STR, "LocationalLightRigName", name)
        .constant(VEC3, "Color", color);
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

fn wire_gem_light(a: &mut Ainb, map: &str, cursed: (usize, i16)) -> Res<()> {
    let lit: usize = saved_flags::logic_get(a, LIT, &format!("{SEED} {map} gem lit"))?;
    let worn: usize = saved_flags::logic_get(a, GEM_WORN, &format!("{SEED} {map} gem worn"))?;
    let glowing: usize = multi_node(a, AND, &format!("{SEED} {map} gem glowing"), &[(lit, 0), (worn, 0), (cursed.0, cursed.1 as u16)])?;
    let settled: usize = delay_node(a, &format!("{SEED} {map} gem settled"), glowing, 1, GEM_SETTLE_FRAMES)?;
    let ready: usize = multi_node(a, AND, &format!("{SEED} {map} gem ready"), &[(glowing, 1), (settled, 0)])?;
    set_rig_light(a, &format!("{SEED} {map} gem on"), &COOL, COOL.on, GEM_ON_FRAMES, ready, 1)?;
    set_rig_light(a, &format!("{SEED} {map} gem off"), &COOL, OFF_INTENSITY, GEM_OFF_FRAMES, glowing, 0)?;
    Ok(())
}

fn wire_logic(a: &mut Ainb, mp: &MapPlan, ids: &WiredIds, soul_flag: Option<&str>, gem: bool) -> Res<()> {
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
    set_rig_light(a, &format!("{SEED} {map} navi on"), &WARM, WARM.on, NAVI_ON_FRAMES, cursed.0, cursed.1)?;
    set_rig_light(a, &format!("{SEED} {map} navi off"), &WARM, OFF_INTENSITY, NAVI_OFF_FRAMES, cleared.0, cleared.1)?;
    if gem {
        wire_gem_light(a, map, cursed)?;
    }
    if let Some(indoor_pal) = crate::difficulty::darkness::indoor_palette_name(map) {
        hold_indoor_fixed_env_palette(a, &format!("{SEED} {map} env indoor"), &indoor_pal, cursed.0, cursed.1)?;
    }
    if mp.storm {
        hold_weather(a, &format!("{SEED} {map} storm"), STORM, ENV_CHANGE_SPEED, cursed.0, cursed.1)?;
        hold_weather_default(a, &format!("{SEED} {map} weather def"), ENV_CHANGE_SPEED, cleared.0, cleared.1)?;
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

pub struct Layout {
    pub mobs: Vec<Spot>,
    pub hands: Vec<Spot>,
    pub(super) ground: Option<Gr>,
    pub(super) left: u32,
}

pub type Layouts = BM<String, Layout>;

fn encounter_joints(d: &Data, map: &str) -> u32 {
    let (stem, age): (&str, Option<Age>) = split_map_age(map);
    always(d).filter(|p| p.map == stem && age_matches(p.age, age)).filter_map(|p| d.kind(&p.kind)).map(|k| k.joint_count).sum()
}

pub fn lay_out(rf: &mut Romfs, have: Have, seed: &str, plan: &DarknessPlan, encounters: bool) -> Res<Layouts> {
    let d: &Data = ed::data()?;
    let mut out: Layouts = BM::new();
    if plan.maps.is_empty() {
        return Ok(out);
    }
    let table: Byml = rf.read_byml(ACTOR_INFO)?;
    let info: HM<&str, &Node> = rows::index(&table);
    for mp in plan.maps.values().filter(|m| m.is_host) {
        let mut files: Vec<Byml> = Vec::with_capacity(2);
        for part in ["Static", "Dynamic"] {
            let z: Vec<u8> = read_src(rf, have, &map_file(&mp.map, part))?;
            files.push(Byml::parse(&rf.zs.decompress(&z)?)?);
        }
        let existing: u32 = map_joint_count(d, &files[0], &files[1]);
        let mobs: Vec<Spot> = mob_spots(d, mp, seed)?;
        let ground: Option<Gr> = ground::load(rf, &mp.map)?;
        let budget_left: u32 = MAX_MAP_JOINTS.saturating_sub(existing + mobs.len() as u32 * MOB_JOINTS + 1);
        let pools: Pools = Pools::read(rf, &info, &files)?;
        let mut hands: Vec<Spot> = roam::hands(d, mp, seed, &mobs, ground.as_ref(), &pools, &files)?;
        let held: u32 = if encounters { encounter_joints(d, &mp.map) } else { 0 };
        hands.truncate((budget_left.saturating_sub(held) / HAND_JOINTS) as usize);
        let left: u32 = budget_left - hands.len() as u32 * HAND_JOINTS;
        out.insert(mp.map.clone(), Layout { mobs, hands, ground, left });
    }
    Ok(out)
}

pub(crate) fn planned_joints(layouts: &Layouts) -> Reserved {
    let mut out: Reserved = Reserved::default();
    for (map, l) in layouts {
        let (stem, age): (&str, Option<Age>) = split_map_age(map);
        let age: Age = age.unwrap_or(Age::Both);
        out.joints.extend(l.mobs.iter().map(|s| (stem.to_string(), age, s.pos.map(f64::from), MOB_JOINTS)));
        out.joints.extend(l.hands.iter().map(|s| (stem.to_string(), age, s.pos.map(f64::from), HAND_JOINTS)));
        out.left.push((stem.to_string(), age, l.left));
    }
    out
}

pub fn stage_all(rf: &mut Romfs, have: Have, plan: &DarknessPlan, layouts: &Layouts, soul_mode: crate::enemy_souls::Mode, gem: bool) -> Res<Vec<Out>> {
    let base_graph: Vec<u8> = rf.read(GRAPH)?;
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

        let mut taken_h: Vec<u64> = Vec::new();
        let mut taken_id: Vec<String> = Vec::new();
        let mut refs: Vec<Node> = Vec::new();
        let mut mob_ids: Vec<(String, Vec<String>)> = Vec::new();
        let mut clear_req_ids: Vec<String> = Vec::new();
        let mut extra_hand_ids: Vec<String> = Vec::new();
        let bgm_pos: [f32; 3] = DEFAULT_BGM_POS;

        let soul_flag: Option<String> = soul_flag_for(map, soul_mode);
        if mp.is_host {
            let layout: &Layout = layouts.get(map).ok_or_else(|| E::Msg(format!("extra darkness: {map} has no Dead Hand layout")))?;
            for (i, spot) in layout.mobs.iter().enumerate() {
                let (mut body, mut hands): (Node, Vec<Node>) =
                    mob_nodes(spot, &raws, &mut taken_h, &format!("{SEED} {map} mob {i}"), layout.ground.as_ref());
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
            for (i, spot) in layout.hands.iter().enumerate() {
                let mut h: Node = roam_hand_node(
                    spot,
                    &raws,
                    &mut taken_h,
                    &format!("{SEED} {map} roam {i}"),
                    clear_sky::has_open_sky(map),
                );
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
        wire_logic(&mut a, mp, &ids, soul_flag.as_deref(), gem)?;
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
            ("Priority".to_string(), Node::F32(CURSE_PRIORITY)),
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

fn stage_fountain(rf: &mut Romfs, have: Have) -> Res<Out> {
    let (z, old, mut es): (Vec<u8>, usize, Vec<Entry>) = hook::opened(rf, have, FOUNTAIN_PACK)?;
    let e: &mut Entry = es
        .iter_mut()
        .find(|e| e.name == FOUNTAIN_PARAM)
        .ok_or_else(|| E::Msg(format!("extra darkness: {FOUNTAIN_PACK} has no {FOUNTAIN_PARAM}")))?;
    let mut y: Byml = Byml::parse(&e.data)?;
    if !y.root.set("Priority", Node::F32(FOUNTAIN_PRIORITY)) {
        return Err(E::Msg(format!("extra darkness: {FOUNTAIN_PARAM} is not a map")));
    }
    e.data = y.write()?;
    let raw: Vec<u8> = sarc::write(&es)?;
    Ok(Out {
        path: FOUNTAIN_PACK.to_string(),
        old,
        new: raw.len(),
        z: zs::compress_raw(&raw, Some(dict_id(&z).unwrap_or(PACK_DICT)))?,
    })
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
        m.outs.push(stage_fountain(rf, have)?);
        Ok(m)
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::difficulty::darkness::{config, plan};

    fn picks(p: &DarknessPlan, map: &str, seed: &str) -> Vec<Spot> {
        mob_spots(ed::data().unwrap(), &p.maps[map], seed).unwrap()
    }

    fn full_plan() -> DarknessPlan {
        plan("spots", 10, config().unwrap())
    }

    #[test]
    fn fixed_hosts_use_the_curated_spot() {
        let p: DarknessPlan = full_plan();
        let mut seen: usize = 0;
        for mp in p.maps.values().filter(|mp| mp.fixed_pos.is_some()) {
            let mobs: Vec<Spot> = picks(&p, &mp.map, "a");
            assert_eq!(mobs.len(), 1, "{}", mp.map);
            assert_eq!(Some(mobs[0].pos), mp.fixed_pos, "{}", mp.map);
            seen += 1;
        }
        assert_eq!(seen, 6);
    }

    #[test]
    fn seeded_hosts_pick_safe_spots_that_follow_the_seed() {
        let p: DarknessPlan = full_plan();
        let extras: Vec<Placement> = ed::extra_fill(0).unwrap();
        for map in ["HyruleField_Child", "HyruleField_Adult", "DesertColossus_Child", "DesertColossus_Adult"] {
            let (base, age): (&str, Option<Age>) = split_map_age(map);
            let mut distinct: BS<String> = BS::new();
            for i in 0..40 {
                let seed: String = format!("seed-{i}");
                let mobs: Vec<Spot> = picks(&p, map, &seed);
                let again: Vec<Spot> = picks(&p, map, &seed);
                assert_eq!(mobs.len(), 1, "{map}");
                assert_eq!(format!("{mobs:?}"), format!("{again:?}"), "{map}");
                for m in &mobs {
                    let src: &Placement = extras
                        .iter()
                        .find(|x| x.map == base && age_matches(x.age, age) && spot_from(x).pos == m.pos)
                        .unwrap();
                    assert!(is_open_mob_spot(src, 4.5, true) && is_seeded_spot(src), "{map} {:?}", m.pos);
                }
                distinct.insert(format!("{mobs:?}"));
            }
            assert!(distinct.len() >= 4, "{map} only used {} layouts", distinct.len());
        }
    }

    #[test]
    fn dungeon_mobs_avoid_rooms_with_a_vanilla_miniboss() {
        let d: &Data = ed::data().unwrap();
        let p: DarknessPlan = full_plan();
        let mut dungeons: usize = 0;
        for mp in p.maps.values().filter(|mp| mp.is_host && !clear_sky::has_open_sky(&mp.map)) {
            let rooms: BS<i32> = miniboss_rooms(d, &mp.map);
            let mobs: Vec<Spot> = picks(&p, &mp.map, "a");
            assert_eq!(mobs.len(), 1, "{}", mp.map);
            assert!(mobs[0].room.is_none_or(|r| !rooms.contains(&r)), "{} room {:?}", mp.map, mobs[0].room);
            dungeons += 1;
        }
        assert_eq!(dungeons, 11);
        assert_eq!(miniboss_rooms(d, "WaterTemple"), BS::from([22]));
        assert_eq!(miniboss_rooms(d, "FireTemple"), BS::from([3, 24]));
        assert!(miniboss_rooms(d, "HyruleField_Child").is_empty());
    }

    #[test]
    fn mobs_fall_back_to_a_miniboss_room_when_no_other_room_fits() {
        let d: &Data = ed::data().unwrap();
        let raw: Vec<Placement> = gather_raw_placements(d, "WaterTemple", false, 1).unwrap();
        let every: BS<i32> = raw.iter().filter_map(|x| x.room.map(|r| r as i32)).collect();
        assert_eq!(pick_mobs(&raw, 1, &every, None).len(), 1);
    }

    #[test]
    fn bug_fairy_fountain_music_outranks_the_curse_only_when_extra_darkness_is_on() {
        let dir: PB = ootrr_game::test_romfs::path();
        if !dir.is_dir() {
            return;
        }
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let tmp: PB = std::env::temp_dir().join(format!("ootrr_dark_fountain_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let pack: Pack = Pack { root: tmp.join("root"), work: tmp.join("work") };
        let staged: PB = pack.work.join("romfs");
        std::fs::create_dir_all(&staged).unwrap();
        let old_raw: Vec<u8> = rf.read_zs(FOUNTAIN_PACK).unwrap();
        let old_es: Vec<Entry> = sarc::parse(&old_raw).unwrap();
        let old_param: &Entry = sarc::get(&old_es, FOUNTAIN_PARAM).unwrap();
        let mut want: Byml = Byml::parse(&old_param.data).unwrap();
        assert!(want.root.get("Priority").is_none());
        assert!(want.root.get("IsEnabledRailVolumeControl").is_some());
        assert!(want.root.get("RailVolumeCurve").is_some());

        let mut rst: Option<Rst> = Some(crate::rsizetable::load(&mut rf).unwrap());
        let before: Vec<u8> = rst.as_ref().unwrap().write().unwrap();
        assert_eq!(crate::difficulty::darkness::write(&mut rf, &pack, &mut rst, "fountain", 0).unwrap(), 0);
        assert_eq!(write_packs(&mut rf, &pack, &mut rst, &plan("fountain", 0, config().unwrap())).unwrap(), 0);
        assert!(!staged.join(FOUNTAIN_PACK).exists());
        assert_eq!(rst.as_ref().unwrap().write().unwrap(), before);

        let inner_was: u32 = rst.as_ref().unwrap().get(FOUNTAIN_PARAM).unwrap();
        let outer_was: u32 = rst.as_ref().unwrap().get(FOUNTAIN_PACK).unwrap();
        assert!(write_packs(&mut rf, &pack, &mut rst, &plan("fountain", 1, config().unwrap())).unwrap() > 0);
        let new_z: Vec<u8> = std::fs::read(staged.join(FOUNTAIN_PACK)).unwrap();
        let new_raw: Vec<u8> = rf.zs.decompress(&new_z).unwrap();
        let new_es: Vec<Entry> = sarc::parse(&new_raw).unwrap();
        let new_param: &Entry = sarc::get(&new_es, FOUNTAIN_PARAM).unwrap();
        let got: Byml = Byml::parse(&new_param.data).unwrap();
        assert_eq!(got.root.get("Priority"), Some(&Node::F32(11.0)));
        assert!(want.root.set("Priority", Node::F32(FOUNTAIN_PRIORITY)));
        assert_eq!(got.root, want.root);
        assert_eq!(new_es.len(), old_es.len());
        for e in old_es.iter().filter(|e| e.name != FOUNTAIN_PARAM) {
            assert_eq!(sarc::get(&new_es, &e.name).unwrap().data, e.data, "{}", e.name);
        }
        let t: &Rst = rst.as_ref().unwrap();
        assert!(t.get(FOUNTAIN_PARAM).unwrap() as usize >= inner_was as usize + new_param.data.len() - old_param.data.len());
        assert!(t.get(FOUNTAIN_PACK).unwrap() as usize >= outer_was as usize + new_raw.len() - old_raw.len());
        assert!(sources().contains(&FOUNTAIN_PACK.to_string()));

        let curse: Vec<Entry> = build_bgm_pack(&[], "BGM_OotrrDark_BGM_ShadowTemple", "BGM_ShadowTemple").unwrap();
        let curse_param: &Entry = curse.iter().find(|e| e.name.contains("AreaBgmParam/")).unwrap();
        let Some(Node::F32(curse_priority)) = Byml::parse(&curse_param.data).unwrap().root.get("Priority").cloned() else {
            panic!("the curse music has no priority");
        };
        assert!(FOUNTAIN_PRIORITY > curse_priority);

        let mut edited: Vec<Entry> = old_es.clone();
        edited.push(Entry { name: "Test/Kept.bin".to_string(), data: vec![7; 16] });
        let edited_z: Vec<u8> = zs::compress_raw(&sarc::write(&edited).unwrap(), dict_id(&new_z)).unwrap();
        let out: Out = stage_fountain(&mut rf, &|p| (p == FOUNTAIN_PACK).then(|| edited_z.clone())).unwrap();
        let kept: Vec<Entry> = sarc::parse(&rf.zs.decompress(&out.z).unwrap()).unwrap();
        assert_eq!(sarc::get(&kept, "Test/Kept.bin").unwrap().data, vec![7; 16]);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn indoor_roam_hands_do_not_sink_and_require_wider_clearance() {
        let spot: Spot = Spot {
            pos: [0.14, 92.15, -121.187],
            rot_deg: 0.0,
            room: Some(2),
            clear_radius: 1.042,
        };
        let mut taken: Vec<u64> = Vec::new();
        let indoor: Node = roam_hand_node(&spot, &[], &mut taken, "test indoor", false);
        let outdoor: Node = roam_hand_node(&spot, &[], &mut taken, "test outdoor", true);
        let y_of = |n: &Node| -> f32 {
            match n.get("Translate").and_then(Node::as_arr).unwrap()[1] {
                Node::F32(v) => v,
                _ => panic!("expected f32 Translate.y"),
            }
        };
        assert_eq!(y_of(&indoor), 92.15);
        assert!((y_of(&outdoor) - (92.15 - HAND_SINK)).abs() < 1e-4);
        let d: &Data = ed::data().unwrap();
        let raw: Vec<Placement> = gather_raw_placements(d, "InsideJabuJabuBelly", false, 1).unwrap();
        let hands: Vec<Spot> = hand_candidates(&raw);
        assert!(!hands.is_empty());
        assert!(hands.iter().all(|h| h.clear_radius >= 1.5));
    }

    #[test]
    fn bug_clear_sky_uses_fast_env_and_weather_change_speed() {
        assert_eq!(ENV_CHANGE_SPEED, 3, "ChangeSpeed 0 is 20s slowest, 3 is 1.5s, 5 is instant");
        let dir: PB = ootrr_game::test_romfs::path();
        if !dir.is_dir() {
            return;
        }
        let rf: Romfs = Romfs::open(&dir).unwrap();
        let p: DarknessPlan = plan("speed", 10, config().unwrap());
        let mp: &MapPlan = p.maps.values().find(|m| m.storm).unwrap();
        let mut a: Ainb = Ainb::parse(&rf.read(GRAPH).unwrap()).unwrap();
        let ids: WiredIds = WiredIds {
            mobs: vec![("mob0".to_string(), Vec::new())],
            clear_reqs: Vec::new(),
            extra_hands: Vec::new(),
            bgms: Vec::new(),
        };
        wire_logic(&mut a, mp, &ids, None, false).unwrap();
        let want: Vec<u8> = 3i32.to_le_bytes().to_vec();
        for kind in [ENV_HOLD, WEATHER_HOLD, WEATHER_DEFAULT] {
            let els: Vec<usize> = a.find_els(kind);
            assert!(!els.is_empty(), "missing {kind}");
            for i in els {
                let x: crate::ainb::Input = a.input(INT, a.find_in(i, INT, "ChangeSpeed").unwrap()).unwrap();
                assert_eq!(x.val, want, "{kind} must use ChangeSpeed=3 (0=20s slowest, 5=instant)");
            }
        }
    }
}
