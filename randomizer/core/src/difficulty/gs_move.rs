use std::f32::consts::{FRAC_PI_2, PI};

use crate::byml::{Byml, Node};
use crate::difficulty::ambush::{actor, euler, floats, fresh, text, vec3, wrap};
use crate::difficulty::extras::{room, ROOM};
use crate::difficulty::ground::{self, Ground};
use crate::difficulty::horde::{map_of, ROOM_BAND, ROOM_REACH};
use crate::error::{Error as E, Res};
use crate::flow_locations::dict_id;
use crate::json::{self, Json};
use crate::placement::{banc_files, hash_of};
use crate::qol::Have;
use crate::romfs::Romfs;
use crate::staging::{Out, BANC_DICT};
use crate::zs;

pub const SETTING: &str = "moved_gold_skulltulas";
pub const NUM: u16 = 701;
pub const DATA: &str = include_str!("../../../../data/gs_positions.json");
pub const SKULL: &str = "Enemy_Skulltula_Gold";
pub const DECOY: &str = "Enemy_Skullwalltula";
pub const NOCTURNAL: &str = "Enemy_Skulltula_Gold_Nocturnal";
pub const SEED: &str = "ootrr moved gold skulltulas";
pub const WALL_PITCH: f32 = FRAC_PI_2;
pub const ACTORS: &str = "Actors";
pub const GROUPS: [&str; 2] = ["FarDeleteGroups", "SimultaneousGroups"];
pub const LABEL: &str = "Randomize Gold Skulltula Locations";
pub const NOTE: &str = "Move Gold Skulltulas to another spot in the same scene, or into a crate or tree. Each moved Skulltula picks from its vanilla spot and its alternative spots for the seed.";
pub const UNMET_NOTE: &str = "Alternative Skulltula locations: these new spots need a tool only by their height above the walkable floor, which is not yet seen in the game:";
pub const CLASSES: [&str; 17] = ["none", "night", "hookshot", "boomerang", "longshot", "ranged", "bombable", "hammer", "soil-and-bugs", "song", "scarecrow", "fire", "bean", "keys", "lens", "tree", "crate"];
pub const BOMBABLE: &str = "bombable";
pub const HAMMER: &str = "hammer";
pub const NIGHT: &str = "night";
pub const UNMET: [&str; 4] = ["hookshot", "boomerang", "longshot", "ranged"];
pub const STAY: [&str; 7] = ["soil-and-bugs", "song", "scarecrow", "fire", "bean", "keys", "lens"];
pub const WITH_GIMMICK: [&str; 2] = ["tree", "crate"];
pub const STAY_REACH: f32 = 5.0;
pub const BOMB_ROCK: &str = "Obj_BrokenRock_A_01";
pub const HAMMER_ROCK: &str = "Obj_BrokenRock_A_02";
pub const LOCK_REACH: f32 = 1.4;
pub const WEB: &str = "Land_SkulltulaGold_SpiderWeb_A_01";
pub const WEB_REACH: f32 = 2.0;
pub const BAKEABLE: &str = "Bakeable";
pub const BOX_LOGIC: &str = "Logic/Module/Gimmick_BoxBroken_Skulltula/Gimmick_BoxBroken_Skulltula_ed23.logic.module.ain";
pub const BOX_PREFIX: &str = "Logic/Module/Gimmick_BoxBroken_Skulltula/";
pub const BOX_BIG: &str = "Obj_BrokenBox_A_01";
pub const BOX_SMALL: &str = "Obj_BrokenBox_A_06";
pub const TREE_LOGIC: &str = "Logic/Module/Gimmick_SwayingTree_Skulltula_Gold_00/Gimmick_SwayingTree_Skulltula_Gold_00_8dca.logic.module.ain";
pub const TREE_PREFIX: &str = "Logic/Module/Gimmick_SwayingTree_Skulltula_Gold_";
pub const TREE_ACTOR: &str = "Obj_Tree_A_01";
pub const TREE_DROP_Y: f32 = 7.683744;
pub const GS_POP: &str = "Enemy_Skulltula_Gold_AppearPopOut";
pub const GS_CHECK: &str = "Enemy_Skulltula_Gold_AppearPlayerCheck";
pub const GS_HIGHT: &str = "Enemy_Skulltula_Gold_AppearJumpHight";
pub const GS_SPEED: &str = "Enemy_Skulltula_Gold_AppearJumpSpeed";
pub const GS_WARP_ROT: &str = "Enemy_Skulltula_Gold_AppearWarpRotOffset";

pub const OBSTACLES: [(&str, &str); 4] = [("boulder", "Obj_BrokenRock_A_01"), ("hammer_rock", "Obj_BrokenRock_A_02"), ("rock", "Obj_LiftRock_A_01"), ("silver", "Obj_LiftRock_B_01")];
pub const LITERAL: [&str; 2] = ["Obj_", "Land_"];
pub const EDGE: f32 = 1.0;
pub const FLOOR_UP: f32 = 1.5;
pub const FLOOR_DOWN: f32 = 3.0;
pub const WALL_NEAR: f32 = 2.0;
pub const WALL_DROP: f32 = 30.0;
pub const WAY_GAP: f32 = 5.0;
pub const APPROACH_GAP: f32 = 3.0;
pub const WAYS: [&str; 11] = ["Door", "Shutter", "Gate", "CrackWall", "StartPos", "DestinationAnchor", "ChangeBancBeforehandAnchor", "AbilityChangeAreaForSceneChange", "FieldAndDungeonEntranceEventRequestActor", "MapIconEntranceAnchor", "Warp"];

#[derive(Clone, Debug, PartialEq)]
pub struct Obstacle {
    pub kind: String,
    pub at: [f32; 3],
    pub facing: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub at: [f32; 3],
    pub facing: Option<f32>,
    pub rot: Option<[f32; 3]>,
    pub surface: Option<String>,
    pub container: Option<String>,
    pub attach_hash: Option<u64>,
    pub obstacles: Vec<Obstacle>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub hash: u64,
    pub name: String,
    pub file: String,
    pub spots: Vec<Spot>,
    pub needs: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    pub entries: Vec<Entry>,
    pub skipped: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub file: String,
    pub hash: u64,
    pub at: [f32; 3],
    pub rot: [f32; 3],
    pub scale: Option<[f32; 3]>,
    pub dynamic: Vec<(String, Json)>,
    pub groups: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub file: String,
    pub gyaml: String,
    pub hash: u64,
    pub at: [f32; 3],
    pub rot: [f32; 3],
    pub scale: Option<[f32; 3]>,
    pub dynamic: String,
}

pub fn actor_for(kind: &str) -> Option<&str> {
    match OBSTACLES.iter().find(|(k, _)| *k == kind) {
        Some((_, a)) => Some(a),
        None if LITERAL.iter().any(|p| kind.starts_with(p)) && kind.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') => Some(kind),
        None => None,
    }
}

pub fn active() -> bool {
    table().is_ok_and(|t| !t.entries.is_empty())
}

pub fn pack_of(actor: &str) -> String {
    format!("Pack/Actor/{actor}.pack.zs")
}

fn num(j: &Json) -> Res<f32> {
    j.as_f64().map(|v| v as f32).ok_or(E::Format("gold skulltula positions: a number is expected"))
}

fn triple(j: Option<&Json>, what: &'static str) -> Res<[f32; 3]> {
    match j.and_then(|v| v.as_arr()) {
        Some([x, y, z]) => Ok([num(x)?, num(y)?, num(z)?]),
        _ => Err(E::Format(what)),
    }
}

fn finite(v: [f32; 3]) -> bool {
    v.iter().all(|x| x.is_finite())
}

fn parse_spot(v: &Json, name: &str) -> Res<Spot> {
    let at: [f32; 3] = triple(v.get("to"), "gold skulltula positions: an entry has no new position")?;
    let facing: Option<f32> = match v.get("facing") {
        Some(f) => Some(num(f)?.to_radians()),
        None => None,
    };
    let rot: Option<[f32; 3]> = match v.get("rotate") {
        Some(r) => Some(triple(Some(r), "gold skulltula positions: rotate needs three numbers")?),
        None => None,
    };
    let surface: Option<String> = match v.get("surface") {
        Some(s) => Some(s.as_str().ok_or(E::Format("gold skulltula positions: surface must be text"))?.to_string()),
        None => None,
    };
    let container: Option<String> = match v.get("container") {
        Some(c) => {
            let k: &str = c.as_str().ok_or(E::Format("gold skulltula positions: container must be text"))?;
            if k != "crate" && k != "tree" {
                return Err(E::Msg(format!("gold skulltula positions: {name} has unknown container {k}")));
            }
            Some(k.to_string())
        }
        None => None,
    };
    let attach_hash: Option<u64> = match v.get("attach_hash") {
        Some(h) => Some(h.as_str().and_then(|s| s.parse::<u64>().ok()).ok_or(E::Format("gold skulltula positions: attach_hash must be numeric text"))?),
        None => None,
    };
    if attach_hash.is_some() && container.is_none() {
        return Err(E::Msg(format!("gold skulltula positions: {name} sets attach_hash without container")));
    }
    let mut obstacles: Vec<Obstacle> = Vec::new();
    for o in v.get("obstacles").and_then(|x| x.as_arr()).unwrap_or(&[]) {
        let kind: String = o.get("kind").and_then(|x| x.as_str()).unwrap_or("").to_string();
        if actor_for(&kind).is_none() {
            return Err(E::Msg(format!("gold skulltula positions: {name} has an obstacle of unknown kind {kind}")));
        }
        let turn: f32 = match o.get("facing") {
            Some(f) => num(f)?.to_radians(),
            None => 0.0,
        };
        obstacles.push(Obstacle { kind, at: triple(o.get("at"), "gold skulltula positions: an obstacle has no position")?, facing: turn });
    }
    if !finite(at) || obstacles.iter().any(|o| !finite(o.at)) || rot.is_some_and(|r| !finite(r)) {
        return Err(E::Msg(format!("gold skulltula positions: {name} has a position that is not a number")));
    }
    Ok(Spot { at, facing, rot, surface, container, attach_hash, obstacles })
}

fn entry(v: &Json) -> Res<Entry> {
    let hash: u64 = v.get("hash").and_then(|x| x.as_str()).and_then(|s| s.parse::<u64>().ok()).ok_or(E::Format("gold skulltula positions: an entry has no numeric hash text"))?;
    let name: String = v.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let file: String = v.get("file").and_then(|x| x.as_str()).ok_or(E::Format("gold skulltula positions: an entry has no map file"))?.to_string();
    if !file.starts_with("Banc/") || !file.ends_with(".bcett.byml.zs") {
        return Err(E::Msg(format!("gold skulltula positions: {file} is not a map file")));
    }
    let spots: Vec<Spot> = match v.get("spots") {
        Some(arr) => {
            let list: &[Json] = arr.as_arr().ok_or(E::Format("gold skulltula positions: spots must be a list"))?;
            if list.is_empty() {
                return Err(E::Msg(format!("gold skulltula positions: {name} has an empty spots list")));
            }
            let mut out: Vec<Spot> = Vec::with_capacity(list.len());
            for item in list {
                out.push(parse_spot(item, &name)?);
            }
            out
        }
        None => vec![parse_spot(v, &name)?],
    };
    let needs: Vec<String> = v.get("needs").and_then(|x| x.as_arr()).ok_or_else(|| E::Msg(format!("gold skulltula positions: {name} does not say what the old spot needs (needs: one or more of {})", CLASSES.join(", "))))?.iter().filter_map(|x| x.as_str()).map(|x| x.to_string()).collect();
    if needs.is_empty() || needs.iter().any(|n| !CLASSES.contains(&n.as_str())) || (needs.len() > 1 && needs.iter().any(|n| n == CLASSES[0])) {
        return Err(E::Msg(format!("gold skulltula positions: {name} has needs {needs:?}: give one or more of {}, and none only alone", CLASSES.join(", "))));
    }
    Ok(Entry { hash, name, file, spots, needs })
}

pub fn pick<'a>(e: &'a Entry, seed: &str) -> Option<&'a Spot> {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in seed.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    for b in e.hash.to_le_bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h ^= h >> 30;
    h = h.wrapping_mul(0xbf58476d1ce4e5b9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94d049bb133111eb);
    h ^= h >> 31;
    let idx: usize = (h as usize) % (e.spots.len() + 1);
    if idx == 0 { None } else { Some(&e.spots[idx - 1]) }
}

pub fn parse(t: &str) -> Res<Table> {
    let j: Json = json::parse(t)?;
    if j.get("format").and_then(|v| v.as_i64()) != Some(1) {
        return Err(E::Format("gold skulltula positions: unsupported format"));
    }
    let mut out: Table = Table::default();
    for v in j.get("entries").and_then(|v| v.as_arr()).ok_or(E::Format("gold skulltula positions: no entries list"))? {
        let e: Entry = entry(v)?;
        if out.entries.iter().any(|x| x.hash == e.hash && x.file == e.file) {
            return Err(E::Msg(format!("gold skulltula positions: {} is listed twice for {}", e.name, e.file)));
        }
        out.entries.push(e);
    }
    for v in j.get("skipped").and_then(|v| v.as_arr()).unwrap_or(&[]) {
        out.skipped.push(v.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string());
    }
    Ok(out)
}

pub fn table() -> Res<Table> {
    parse(DATA)
}

pub fn wall_rot(facing: f32) -> [f32; 3] {
    euler(WALL_PITCH, wrap(facing + PI))
}

fn locate(y: &Byml, hash: u64) -> Option<usize> {
    y.root.get(ACTORS)?.as_arr()?.iter().position(|a| hash_of(a) == Some(hash) && text(a, "Gyaml") == SKULL)
}

pub fn nocturnal(a: &Node) -> bool {
    a.get("Dynamic").and_then(|d| d.get(NOCTURNAL)) == Some(&Node::Bool(true))
}

pub fn decoy_here(file: &str) -> bool {
    map_of(file).is_some_and(|m| crate::difficulty::horde::wanted(&m))
}

pub fn rocks<'a>(s: &'a Spot, actor: &str) -> Vec<&'a Obstacle> {
    s.obstacles.iter().filter(|o| actor_for(&o.kind) == Some(actor)).collect()
}

pub fn locks(o: &Obstacle) -> bool {
    actor_for(&o.kind).is_some_and(|a| a == BOMB_ROCK || a == HAMMER_ROCK)
}

pub fn unmet(e: &Entry) -> Vec<&str> {
    e.needs.iter().map(|n| n.as_str()).filter(|n| UNMET.contains(n)).collect()
}

pub fn unmet_note(t: &Table) -> Option<String> {
    let rows: Vec<String> = t.entries.iter().filter(|e| !unmet(e).is_empty()).map(|e| format!("{} ({})", e.name, unmet(e).join(", "))).collect();
    if rows.is_empty() {
        return None;
    }
    Some(format!("{UNMET_NOTE} {}.", rows.join(", ")))
}

pub fn notes() -> Vec<String> {
    let mut out: Vec<String> = vec![NOTE.to_string()];
    if let Some(n) = table().ok().and_then(|t| unmet_note(&t)) {
        out.push(n);
    }
    out
}

pub struct Site {
    pub lo: [f32; 3],
    pub hi: [f32; 3],
    pub rooms: Vec<([f32; 3], i32)>,
    pub ways: Vec<[f32; 3]>,
}

pub fn rooms_of(acts: &[Node]) -> Vec<([f32; 3], i32)> {
    acts.iter().filter_map(|a| Some((vec3(a, "Translate")?, room(a)?))).collect()
}

pub fn room_at(rooms: &[([f32; 3], i32)], p: [f32; 3]) -> Option<i32> {
    rooms.iter().filter(|r| (r.0[1] - p[1]).abs() < ROOM_BAND).map(|r| ((r.0[0] - p[0]).hypot(r.0[2] - p[2]), r.1)).filter(|r| r.0 < ROOM_REACH).min_by(|a, b| a.0.total_cmp(&b.0)).map(|r| r.1)
}

pub fn site(g: &Ground, acts: &[Node]) -> Site {
    let pts: Vec<[f32; 3]> = g.faces.iter().flat_map(|f| f.pts.iter().copied()).collect();
    let lo: [f32; 3] = [0, 1, 2].map(|i| pts.iter().map(|p| p[i]).fold(f32::MAX, f32::min));
    let hi: [f32; 3] = [0, 1, 2].map(|i| pts.iter().map(|p| p[i]).fold(f32::MIN, f32::max));
    let ways: Vec<[f32; 3]> = acts.iter().filter(|a| WAYS.iter().any(|w| text(a, "Gyaml").contains(w))).filter_map(|a| vec3(a, "Translate")).filter(|p| p[0].abs() >= 0.01 || p[2].abs() >= 0.01).collect();
    Site { lo, hi, rooms: rooms_of(acts), ways }
}

pub fn inside(s: &Site, p: [f32; 3]) -> bool {
    (0..3).all(|i| p[i] >= s.lo[i] - EDGE && p[i] <= s.hi[i] + if i == 1 { WALL_DROP } else { EDGE })
}

fn edge_gap(p: [f32; 3], a: [f32; 3], b: [f32; 3]) -> f32 {
    let (dx, dz): (f32, f32) = (b[0] - a[0], b[2] - a[2]);
    let l: f32 = dx * dx + dz * dz;
    let t: f32 = if l > 0.0 { (((p[0] - a[0]) * dx + (p[2] - a[2]) * dz) / l).clamp(0.0, 1.0) } else { 0.0 };
    (p[0] - a[0] - t * dx).hypot(p[2] - a[2] - t * dz)
}

pub fn surface(g: &Ground, p: [f32; 3]) -> Option<&'static str> {
    if g.floor_near(p[0], p[1], p[2], FLOOR_UP, FLOOR_DOWN).is_some() {
        return Some("ground");
    }
    if g.floor_near(p[0], p[1], p[2], FLOOR_UP, WALL_DROP).is_some() {
        return Some("above a floor");
    }
    let level = |w: &[[f32; 3]; 2]| -> bool { w[0][1].min(w[1][1]) <= p[1] + FLOOR_UP && p[1] - w[0][1].max(w[1][1]) <= WALL_DROP };
    if g.walls.iter().any(|w| level(w) && edge_gap(p, w[0], w[1]) <= WALL_NEAR) {
        return Some("wall");
    }
    None
}

fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
    if (a[1] - b[1]).abs() >= ROOM_BAND {
        return f32::MAX;
    }
    (a[0] - b[0]).hypot(a[2] - b[2])
}

fn is_container_logic(logic: &str) -> bool {
    logic.starts_with(BOX_PREFIX) || logic.starts_with(TREE_PREFIX)
}

fn group_has(g: &Node, h: u64) -> bool {
    g.get("References").and_then(|r| r.as_arr()).unwrap_or(&[]).iter().any(|r| r.get("Reference") == Some(&Node::U64(h)))
}

fn claimed_elsewhere(groups: &[Node], target: u64, gs_hash: u64) -> bool {
    groups.iter().any(|g| group_has(g, target) && !group_has(g, gs_hash))
}

fn valid_attach_gyaml(container: &str, gyaml: &str) -> bool {
    match container {
        "crate" => gyaml.starts_with("Obj_BrokenBox_A_"),
        "tree" => gyaml.starts_with("Obj_Tree_"),
        _ => false,
    }
}

pub fn check_spot(g: &Ground, s: &Site, e: &Entry, spot: &Spot, acts: &[Node], groups: &[Node], gs: &Node) -> Res<()> {
    let anchor: [f32; 3] = if let Some(ah) = spot.attach_hash {
        let c: &str = spot.container.as_deref().ok_or_else(|| E::Msg(format!("gold skulltula positions: {} sets attach_hash without container", e.name)))?;
        let Some(target) = acts.iter().find(|a| hash_of(a) == Some(ah)) else {
            return Err(E::Msg(format!("gold skulltula positions: {} attaches to missing {c} actor {ah}", e.name)));
        };
        let gy: &str = target.get("Gyaml").and_then(|v| v.as_str()).unwrap_or("");
        if !valid_attach_gyaml(c, gy) {
            return Err(E::Msg(format!("gold skulltula positions: {} attach_hash {ah} is {gy}, not a {c}", e.name)));
        }
        if claimed_elsewhere(groups, ah, e.hash) {
            return Err(E::Msg(format!("gold skulltula positions: {} attach_hash {ah} is already bound to another AiGroup", e.name)));
        }
        let at: [f32; 3] = vec3(target, "Translate").ok_or_else(|| E::Msg(format!("gold skulltula positions: {} attaches to {c} actor {ah}, which has no position", e.name)))?;
        if let Some(want) = room(gs) {
            let got: Option<i32> = room_at(&s.rooms, at);
            if got != Some(want) {
                return Err(E::Msg(format!("gold skulltula positions: {} belongs to dungeon room {want}, but its attached {c} is in {}", e.name, got.map_or("no room".to_string(), |r| format!("room {r}")))));
            }
        }
        at
    } else if spot.container.is_some() {
        if !inside(s, spot.at) {
            return Err(E::Msg(format!("gold skulltula positions: the new container spot of {} is outside its map", e.name)));
        }
        if g.floor_near(spot.at[0], spot.at[1], spot.at[2], FLOOR_UP, FLOOR_DOWN).is_none() {
            return Err(E::Msg(format!("gold skulltula positions: the new container spot of {} is not on a floor", e.name)));
        }
        if let Some(want) = room(gs) {
            let got: Option<i32> = room_at(&s.rooms, spot.at);
            if got != Some(want) {
                return Err(E::Msg(format!("gold skulltula positions: {} belongs to dungeon room {want}, but its new spot is in {}", e.name, got.map_or("no room".to_string(), |r| format!("room {r}")))));
            }
        }
        spot.at
    } else {
        if !inside(s, spot.at) {
            return Err(E::Msg(format!("gold skulltula positions: the new spot of {} is outside its map", e.name)));
        }
        if surface(g, spot.at).is_none() {
            return Err(E::Msg(format!("gold skulltula positions: the new spot of {} is not near a floor or a wall", e.name)));
        }
        if let Some(want) = room(gs) {
            let got: Option<i32> = room_at(&s.rooms, spot.at);
            if got != Some(want) {
                return Err(E::Msg(format!("gold skulltula positions: {} belongs to dungeon room {want}, but its new spot is in {}", e.name, got.map_or("no room".to_string(), |r| format!("room {r}")))));
            }
        }
        spot.at
    };
    if nocturnal(gs) != e.needs.iter().any(|n| n == NIGHT) {
        return Err(E::Msg(format!("gold skulltula positions: {} {} only at night in the game, but its needs {} night", e.name, if nocturnal(gs) { "comes out" } else { "does not come out" }, if nocturnal(gs) { "do not list" } else { "list" })));
    }
    for (class, actor, what) in [(BOMBABLE, BOMB_ROCK, "bombable block"), (HAMMER, HAMMER_ROCK, "hammer rock")] {
        let locked: bool = e.needs.iter().any(|n| n == class);
        let here: Vec<&Obstacle> = rocks(spot, actor);
        if locked && here.is_empty() {
            return Err(E::Msg(format!("gold skulltula positions: {} needs a {what} at its new spot (the old spot was behind one) and has none", e.name)));
        }
        if !locked && !here.is_empty() {
            return Err(E::Msg(format!("gold skulltula positions: {} has a {what}, but its needs do not list {class}: a new spot may not ask for more than the old one", e.name)));
        }
        if locked && !here.iter().any(|o| flat(o.at, anchor) <= LOCK_REACH) {
            return Err(E::Msg(format!("gold skulltula positions: {} must sit inside its {what}, within {LOCK_REACH} m of the rock's centre: a rock standing in front of it in the open locks nothing", e.name)));
        }
    }
    if let Some(n) = e.needs.iter().find(|n| STAY.contains(&n.as_str())) {
        let from: [f32; 3] = vec3(gs, "Translate").unwrap_or(spot.at);
        let d: f32 = ((from[0] - spot.at[0]).powi(2) + (from[1] - spot.at[1]).powi(2) + (from[2] - spot.at[2]).powi(2)).sqrt();
        if d > STAY_REACH {
            return Err(E::Msg(format!("gold skulltula positions: {} needs {n}, which nothing placed can rebuild elsewhere, so it must stay within {STAY_REACH} m of its old spot (it is {d:.1} m away)", e.name)));
        }
    }
    for o in &spot.obstacles {
        if !inside(s, o.at) || g.floor_near(o.at[0], o.at[1], o.at[2], FLOOR_UP, FLOOR_DOWN).is_none() {
            return Err(E::Msg(format!("gold skulltula positions: an obstacle of {} is not on a floor inside its map", e.name)));
        }
        if !locks(o) && flat(o.at, anchor) < APPROACH_GAP {
            return Err(E::Msg(format!("gold skulltula positions: an obstacle of {} stands within {APPROACH_GAP} m of the Skulltula's new spot", e.name)));
        }
        if s.ways.iter().any(|w| flat(*w, o.at) < WAY_GAP) {
            return Err(E::Msg(format!("gold skulltula positions: an obstacle of {} stands within {WAY_GAP} m of a door, a loading zone or an arrival point", e.name)));
        }
    }
    Ok(())
}

pub fn check_entry(g: &Ground, s: &Site, e: &Entry, acts: &[Node], groups: &[Node], gs: &Node) -> Res<()> {
    for spot in &e.spots {
        check_spot(g, s, e, spot, acts, groups, gs)?;
    }
    Ok(())
}

fn close(a: [f32; 3], b: [f32; 3], r: f32) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() <= r)
}

pub fn move_web(acts: &mut [Node], from: [f32; 3], was_rot: [f32; 3], to: [f32; 3], rot: [f32; 3]) -> usize {
    let mut best: Option<(f32, usize)> = None;
    for (i, a) in acts.iter().enumerate() {
        if text(a, "Gyaml") != WEB {
            continue;
        }
        let Some(p) = vec3(a, "Translate") else {
            continue;
        };
        let d: f32 = dist(p, from);
        if d <= WEB_REACH && best.is_none_or(|b| d < b.0) {
            best = Some((d, i));
        }
    }
    let Some((_, i)) = best else {
        return 0;
    };
    let p: [f32; 3] = vec3(&acts[i], "Translate").unwrap_or(from);
    acts[i].set("Translate", floats([p[0] + to[0] - from[0], p[1] + to[1] - from[1], p[2] + to[2] - from[2]]));
    if vec3(&acts[i], "Rotate").is_some_and(|r| close(r, was_rot, 0.01)) {
        acts[i].set("Rotate", floats(rot));
    }
    1
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

pub fn drop_web(y: &mut Byml, from: [f32; 3]) -> usize {
    let bound: Vec<u64> = {
        let mut out: Vec<u64> = Vec::new();
        for g in y.root.get("AiGroups").and_then(|a| a.as_arr()).unwrap_or(&[]) {
            for r in g.get("References").and_then(|a| a.as_arr()).unwrap_or(&[]) {
                if let Some(Node::U64(h)) = r.get("Path") {
                    out.push(*h);
                }
            }
        }
        for a in y.root.get(ACTORS).and_then(|a| a.as_arr()).unwrap_or(&[]) {
            for l in a.get("Links").and_then(|x| x.as_arr()).unwrap_or(&[]) {
                if let Some(Node::U64(h)) = l.get("Dst") {
                    out.push(*h);
                }
                if let Some(Node::U64(h)) = l.get("Src") {
                    out.push(*h);
                }
            }
        }
        out
    };
    let Some(acts) = y.root.get_mut(ACTORS).and_then(|a| a.as_arr_mut()) else {
        return 0;
    };
    let mut gone: Vec<u64> = Vec::new();
    let mut hidden: usize = 0;
    for a in acts.iter_mut() {
        if text(a, "Gyaml") != WEB {
            continue;
        }
        let Some(p) = vec3(a, "Translate") else {
            continue;
        };
        if dist(p, from) > WEB_REACH {
            continue;
        }
        if let Some(h) = hash_of(a) {
            if bound.contains(&h) {
                a.set("Translate", floats([p[0], p[1] - 1000.0, p[2]]));
                hidden += 1;
            } else {
                gone.push(h);
            }
        } else {
            a.set("Translate", floats([p[0], p[1] - 1000.0, p[2]]));
            hidden += 1;
        }
    }
    let before: usize = acts.len();
    acts.retain(|a| !hash_of(a).is_some_and(|h| gone.contains(&h)));
    let removed: usize = before - acts.len();
    for k in GROUPS {
        for g in y.root.get_mut(k).and_then(|a| a.as_arr_mut()).map(|a| a.as_mut_slice()).unwrap_or(&mut []) {
            if let Some(hs) = g.as_arr_mut() {
                hs.retain(|h| !matches!(h, Node::U64(x) if gone.contains(x)));
            }
        }
    }
    removed + hidden
}

fn with_room(mut a: Node, r: Option<i32>) -> Node {
    if let Some(r) = r {
        a.set("Dynamic", Node::Map(vec![(ROOM.to_string(), Node::I32(r))]));
    }
    a
}

fn set_dyn(a: &mut Node, k: &str, v: Node) {
    let mut m: Vec<(String, Node)> = match a.get("Dynamic") {
        Some(Node::Map(xs)) => xs.clone(),
        _ => Vec::new(),
    };
    if let Some((_, val)) = m.iter_mut().find(|(key, _)| key == k) {
        *val = v;
    } else {
        m.push((k.to_string(), v));
    }
    a.set("Dynamic", Node::Map(m));
}

fn rm_dyn(a: &mut Node, keys: &[&str]) {
    let Some(Node::Map(m)) = a.get_mut("Dynamic") else {
        return;
    };
    m.retain(|(k, _)| !keys.contains(&k.as_str()));
    if m.is_empty() {
        a.remove("Dynamic");
    }
}

fn link_ref(id: &str, h: u64) -> Node {
    let mut r: Node = Node::Map(Vec::new());
    r.set("Id", Node::Str(id.to_string()));
    r.set("Path", Node::Str(id.to_string()));
    r.set("Reference", Node::U64(h));
    r
}

fn fresh_hash(acts: &[Node], groups: &[Node], raw: &[u8], tag: &str) -> u64 {
    let held: [&[u8]; 1] = [raw];
    let mut h: u64 = fresh(&held, tag);
    while acts.iter().any(|a| hash_of(a) == Some(h)) || groups.iter().any(|g| hash_of(g) == Some(h)) {
        h = h.wrapping_add(1);
    }
    h
}

fn insert_group(y: &mut Byml, g: Node) -> Res<()> {
    let h: u64 = hash_of(&g).unwrap_or(0);
    if y.root.get("AiGroups").is_none() {
        y.root.set("AiGroups", Node::Arr(Vec::new()));
    }
    let gs: &mut Vec<Node> = y.root.get_mut("AiGroups").and_then(|a| a.as_arr_mut()).ok_or(E::Format("gold skulltula positions: AiGroups is not a list"))?;
    let pos: usize = gs.iter().position(|x| hash_of(x).is_some_and(|v| v > h)).unwrap_or(gs.len());
    gs.insert(pos, g);
    Ok(())
}

fn detach_container(y: &mut Byml, gs_hash: u64) -> bool {
    let mut drop_actors: Vec<u64> = Vec::new();
    let mut detached: bool = false;
    if let Some(groups) = y.root.get_mut("AiGroups").and_then(|a| a.as_arr_mut()) {
        groups.retain(|g| {
            let logic: &str = g.get("Logic").and_then(|v| v.as_str()).unwrap_or("");
            if is_container_logic(logic) && group_has(g, gs_hash) {
                detached = true;
                for r in g.get("References").and_then(|x| x.as_arr()).unwrap_or(&[]) {
                    if let (Some(id), Some(Node::U64(h))) = (r.get("Id").and_then(|v| v.as_str()), r.get("Reference")) {
                        if id.starts_with(BOX_SMALL) {
                            drop_actors.push(*h);
                        }
                    }
                }
                false
            } else {
                true
            }
        });
    }
    if !drop_actors.is_empty() {
        if let Some(acts) = y.root.get_mut(ACTORS).and_then(|a| a.as_arr_mut()) {
            acts.retain(|a| hash_of(a).is_none_or(|h| !drop_actors.contains(&h)));
        }
    }
    detached
}

pub fn apply(y: &mut Byml, e: &Entry, spot: &Spot, raw: &[u8]) -> Res<usize> {
    let Some(i0) = locate(y, e.hash) else {
        return Ok(0);
    };
    let (was, was_rot, own, rooms): ([f32; 3], [f32; 3], Option<i32>, Vec<([f32; 3], i32)>) = {
        let acts: &[Node] = y.root.get(ACTORS).and_then(|a| a.as_arr()).ok_or(E::Format("gold skulltula positions: the map has no actor list"))?;
        let was: [f32; 3] = vec3(&acts[i0], "Translate").ok_or(E::Format("gold skulltula positions: the skulltula has no position"))?;
        let was_rot: [f32; 3] = vec3(&acts[i0], "Rotate").unwrap_or([0.0; 3]);
        let own: Option<i32> = room(&acts[i0]);
        let rooms: Vec<([f32; 3], i32)> = rooms_of(acts);
        (was, was_rot, own, rooms)
    };
    let was_in_container: bool = detach_container(y, e.hash);
    let i: usize = locate(y, e.hash).ok_or(E::Format("gold skulltula positions: the skulltula vanished while detaching"))?;
    let mut n: usize = 1;
    let mut new_group: Option<Node> = None;
    {
        let groups: Vec<Node> = y.root.get("AiGroups").and_then(|a| a.as_arr()).map(|a| a.to_vec()).unwrap_or_default();
        let acts: &mut Vec<Node> = y.root.get_mut(ACTORS).and_then(|a| a.as_arr_mut()).ok_or(E::Format("gold skulltula positions: the map has no actor list"))?;
        rm_dyn(&mut acts[i], &[GS_POP, GS_CHECK, GS_HIGHT, GS_SPEED, GS_WARP_ROT]);
        match spot.container.as_deref() {
            Some("crate") => {
                let (box01_hash, box_at, box_rot): (u64, [f32; 3], [f32; 3]) = match spot.attach_hash {
                    Some(ah) => {
                        let bi: usize = acts.iter().position(|a| hash_of(a) == Some(ah)).ok_or_else(|| E::Msg(format!("gold skulltula positions: missing crate actor {ah}")))?;
                        let at: [f32; 3] = vec3(&acts[bi], "Translate").ok_or(E::Format("gold skulltula positions: attached crate has no position"))?;
                        let rot: [f32; 3] = vec3(&acts[bi], "Rotate").unwrap_or([0.0; 3]);
                        (ah, at, rot)
                    }
                    None => {
                        let bh: u64 = fresh_hash(acts, &groups, raw, &format!("{SEED} {} {} box01", e.hash, e.file));
                        let rot: [f32; 3] = euler(0.0, wrap(spot.facing.unwrap_or(0.0)));
                        acts.push(with_room(actor(BOX_BIG, bh, spot.at, rot), own));
                        n += 1;
                        (bh, spot.at, rot)
                    }
                };
                let b6h: u64 = fresh_hash(acts, &groups, raw, &format!("{SEED} {} {} box06", e.hash, e.file));
                let mut b6: Node = with_room(actor(BOX_SMALL, b6h, box_at, box_rot), own);
                set_dyn(&mut b6, "CuccoCrowDistance", Node::F32(8.0));
                set_dyn(&mut b6, "GameModelController_GeneralInstanceParam0", Node::F32(0.7));
                set_dyn(&mut b6, "GameModelController_GeneralInstanceParam1", Node::F32(0.7));
                set_dyn(&mut b6, "GameModelController_GeneralInstanceParam2", Node::F32(0.7));
                let mut sync: Node = Node::Map(Vec::new());
                sync.set("Dst", Node::U64(box01_hash));
                sync.set("Gyaml", Node::Str("RespawnFlagSyncLink".to_string()));
                sync.set("Name", Node::Str("RespawnFlagSyncLink".to_string()));
                sync.set("Src", Node::U64(b6h));
                b6.set("Links", Node::Arr(vec![sync]));
                acts.push(b6);
                n += 1;
                acts[i].set("Translate", floats(box_at));
                acts[i].set("Rotate", floats(box_rot));
                set_dyn(&mut acts[i], GS_CHECK, Node::Bool(true));
                set_dyn(&mut acts[i], GS_POP, Node::Bool(true));
                let gh: u64 = fresh_hash(acts, &groups, raw, &format!("{SEED} {} {} boxgrp", e.hash, e.file));
                let mut g: Node = Node::Map(Vec::new());
                g.set("Hash", Node::U64(gh));
                g.set("Logic", Node::Str(BOX_LOGIC.to_string()));
                g.set("References", Node::Arr(vec![link_ref("Enemy_Skulltula_Gold_1316", e.hash), link_ref("Obj_BrokenBox_A_06_0009", b6h), link_ref("Obj_BrokenBox_A_01_dc28", box01_hash)]));
                new_group = Some(g);
            }
            Some("tree") => {
                let (tree_hash, tree_at): (u64, [f32; 3]) = match spot.attach_hash {
                    Some(ah) => {
                        let ti: usize = acts.iter().position(|a| hash_of(a) == Some(ah)).ok_or_else(|| E::Msg(format!("gold skulltula positions: missing tree actor {ah}")))?;
                        let at: [f32; 3] = vec3(&acts[ti], "Translate").ok_or(E::Format("gold skulltula positions: attached tree has no position"))?;
                        (ah, at)
                    }
                    None => {
                        let th: u64 = fresh_hash(acts, &groups, raw, &format!("{SEED} {} {} tree", e.hash, e.file));
                        let rot: [f32; 3] = euler(0.0, wrap(spot.facing.unwrap_or(0.0)));
                        let mut tree: Node = with_room(actor(TREE_ACTOR, th, spot.at, rot), own);
                        set_dyn(&mut tree, "Drop__DropTable", Node::Str("None".to_string()));
                        acts.push(tree);
                        n += 1;
                        (th, spot.at)
                    }
                };
                let gs_at: [f32; 3] = [tree_at[0], tree_at[1] + TREE_DROP_Y, tree_at[2]];
                let gs_rot: [f32; 3] = [std::f32::consts::PI, spot.facing.unwrap_or(1.3962647), std::f32::consts::PI];
                acts[i].set("Translate", floats(gs_at));
                acts[i].set("Rotate", floats(gs_rot));
                set_dyn(&mut acts[i], GS_HIGHT, Node::F32(0.1));
                set_dyn(&mut acts[i], GS_SPEED, Node::F32(2.8));
                set_dyn(&mut acts[i], GS_CHECK, Node::Bool(true));
                set_dyn(&mut acts[i], GS_POP, Node::Bool(true));
                set_dyn(&mut acts[i], GS_WARP_ROT, Node::F32(45.0));
                let gh: u64 = fresh_hash(acts, &groups, raw, &format!("{SEED} {} {} treegrp", e.hash, e.file));
                let mut g: Node = Node::Map(Vec::new());
                g.set("Hash", Node::U64(gh));
                g.set("Logic", Node::Str(TREE_LOGIC.to_string()));
                g.set("References", Node::Arr(vec![link_ref("Enemy_Skulltula_Gold_c079", e.hash), link_ref("Obj_Tree_A_01_b0e7", tree_hash)]));
                new_group = Some(g);
            }
            _ => {
                let new_rot: [f32; 3] = match (spot.rot, spot.facing) {
                    (Some(r), _) => r,
                    (None, Some(f)) => wall_rot(f),
                    (None, None) => was_rot,
                };
                acts[i].set("Translate", floats(spot.at));
                acts[i].set("Rotate", floats(new_rot));
                if !was_in_container {
                    move_web(acts, was, was_rot, spot.at, new_rot);
                }
            }
        }
        let decoy: bool = !was_in_container && decoy_here(&e.file);
        let mut added: Vec<(&str, [f32; 3], [f32; 3], Option<i32>)> = if decoy { vec![(DECOY, was, was_rot, own)] } else { Vec::new() };
        for o in &spot.obstacles {
            let name: &str = actor_for(&o.kind).ok_or_else(|| E::Msg(format!("gold skulltula positions: unknown obstacle kind {}", o.kind)))?;
            let r: Option<i32> = own.and_then(|own| room_at(&rooms, o.at).or(Some(own)));
            added.push((name, o.at, euler(0.0, wrap(o.facing)), r));
        }
        for (k, (name, at, rot, r)) in added.into_iter().enumerate() {
            let h: u64 = fresh_hash(acts, &groups, raw, &format!("{SEED} {} {} {k}", e.hash, e.file));
            let mut a: Node = with_room(actor(name, h, at, rot), r);
            if name != DECOY {
                a.set(BAKEABLE, Node::Bool(true));
            }
            acts.push(a);
            n += 1;
        }
    }
    if !was_in_container && spot.container.is_some() {
        drop_web(y, was);
    }
    if let Some(g) = new_group {
        insert_group(y, g)?;
    }
    Ok(n)
}

pub fn check_identities(t: &Table) -> Res<()> {
    if t.entries.is_empty() {
        return Ok(());
    }
    let d: crate::slice::data::Data = crate::slice::data::Data::load()?;
    for e in &t.entries {
        let want: Vec<u64> = crate::slice::skull_names::hashes(&d, &e.name);
        if want.is_empty() {
            return Err(E::Msg(format!("gold skulltula positions: {} has no hashes in the randomizer tables", e.name)));
        }
        if !want.contains(&e.hash) {
            return Err(E::Msg(format!("gold skulltula positions: hash {} does not match {} (expected {want:?})", e.hash, e.name)));
        }
    }
    Ok(())
}

pub fn stage_for(rf: &mut Romfs, have: Have, strict: bool, seed: &str) -> Res<Vec<Out>> {
    let t: Table = table()?;
    check_identities(&t)?;
    for e in &t.entries {
        crate::difficulty::gs_logic::check_mode(&e.name, &e.needs, strict)?;
    }
    stage_with(rf, have, &t, seed)
}

pub fn stage(rf: &mut Romfs, have: Have, seed: &str) -> Res<Vec<Out>> {
    stage_for(rf, have, false, seed)
}

pub fn logic_graph(logic: &str) -> String {
    format!("Logic/{}b", logic.rsplit('/').next().unwrap_or(logic))
}

pub fn reach_needs(e: &Entry, spot: &Spot) -> Option<Vec<String>> {
    if spot.container.is_some() {
        return None;
    }
    let out: Vec<String> = e.needs.iter().filter(|n| !WITH_GIMMICK.contains(&n.as_str())).cloned().collect();
    if out.is_empty() { Some(vec![CLASSES[0].to_string()]) } else { Some(out) }
}

pub fn check_files(e: &Entry, present: &dyn Fn(&str) -> Res<bool>) -> Res<()> {
    for s in &e.spots {
        let (actors, logic): (&[&str], Option<&str>) = match s.container.as_deref() {
            Some("crate") => (&[BOX_BIG, BOX_SMALL], Some(BOX_LOGIC)),
            Some("tree") => (&[TREE_ACTOR], Some(TREE_LOGIC)),
            _ => (&[], None),
        };
        let c: &str = s.container.as_deref().unwrap_or("");
        for name in actors {
            if !present(&pack_of(name))? {
                return Err(E::Msg(format!("gold skulltula positions: the game has no actor {name} for the {c} of {}", e.name)));
            }
        }
        if let Some(l) = logic {
            let p: String = logic_graph(l);
            if !present(&p)? {
                return Err(E::Msg(format!("gold skulltula positions: the game has no logic graph {p} for the {c} of {}", e.name)));
            }
        }
        for o in &s.obstacles {
            let name: &str = actor_for(&o.kind).ok_or_else(|| E::Msg(format!("gold skulltula positions: unknown obstacle kind {}", o.kind)))?;
            if !present(&pack_of(name))? {
                return Err(E::Msg(format!("gold skulltula positions: the game has no actor {name} for the obstacle of {}", e.name)));
            }
        }
    }
    Ok(())
}

pub fn stage_with(rf: &mut Romfs, have: Have, t: &Table, seed: &str) -> Res<Vec<Out>> {
    let mut files: Vec<&str> = t.entries.iter().map(|e| e.file.as_str()).collect();
    files.sort();
    files.dedup();
    let mut outs: Vec<Out> = Vec::new();
    {
        let held: &Romfs = rf;
        let present = |p: &str| -> Res<bool> { Ok(have(p).is_some() || held.has(p)?) };
        for e in &t.entries {
            check_files(e, &present)?;
        }
    }
    for f in files {
        let z: Vec<u8> = match have(f) {
            Some(b) => b,
            None => rf.read(f)?,
        };
        let dict: u32 = dict_id(&z).unwrap_or(BANC_DICT);
        let raw: Vec<u8> = rf.zs.decompress(&z)?;
        let mut y: Byml = Byml::parse(&raw)?;
        let map: String = map_of(f).ok_or_else(|| E::Msg(format!("gold skulltula positions: {f} names no map")))?;
        let g: Ground = ground::load(rf, &map)?.ok_or_else(|| E::Msg(format!("gold skulltula positions: {map} has no navmesh in the game files, so its new spots can't be checked")))?;
        let acts: Vec<Node> = y.root.get(ACTORS).and_then(|a| a.as_arr()).map(|a| a.to_vec()).unwrap_or_default();
        let groups: Vec<Node> = y.root.get("AiGroups").and_then(|a| a.as_arr()).map(|a| a.to_vec()).unwrap_or_default();
        let s: Site = site(&g, &acts);
        let mut changed: usize = 0;
        for e in t.entries.iter().filter(|e| e.file == f) {
            let Some(i) = locate(&y, e.hash) else {
                return Err(E::Msg(format!("gold skulltula positions: {} is not a Gold Skulltula in {f}, the game files differ", e.name)));
            };
            let gs: &Node = &acts[i];
            for spot in &e.spots {
                check_spot(&g, &s, e, spot, &acts, &groups, gs)?;
                if let Some(needs) = reach_needs(e, spot) {
                    crate::difficulty::gs_reach::check(&g, &e.name, &needs, vec3(gs, "Translate").unwrap_or(spot.at), spot.at)?;
                }
            }
            if let Some(spot) = pick(e, seed) {
                if apply(&mut y, e, spot, &raw)? == 0 {
                    return Err(E::Msg(format!("gold skulltula positions: {} is not a Gold Skulltula in {f}, the game files differ", e.name)));
                }
                changed += 1;
            }
        }
        if changed > 0 {
            let bytes: Vec<u8> = y.write()?;
            outs.push(Out { path: f.to_string(), old: raw.len(), new: bytes.len(), z: zs::compress_raw(&bytes, Some(dict))? });
        }
    }
    Ok(outs)
}

fn json_of(n: &Node) -> Json {
    match n {
        Node::Null => Json::Null,
        Node::Bool(b) => Json::Bool(*b),
        Node::I32(v) => Json::Int(i64::from(*v)),
        Node::U32(v) => Json::Int(i64::from(*v)),
        Node::I64(v) => Json::Int(*v),
        Node::U64(v) => Json::Str(v.to_string()),
        Node::F32(v) => Json::Num(f64::from(*v)),
        Node::F64(v) => Json::Num(*v),
        Node::Str(s) => Json::Str(s.clone()),
        Node::Bin(b) => Json::Str(format!("{} bytes", b.len())),
        Node::Arr(v) => Json::Arr(v.iter().map(json_of).collect()),
        Node::Map(m) => Json::Obj(m.iter().map(|(k, v)| (k.clone(), json_of(v))).collect()),
    }
}

fn group_names(y: &Byml, hash: u64) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for g in y.root.get("AiGroups").and_then(|a| a.as_arr()).unwrap_or(&[]) {
        let hit: bool = g.get("References").and_then(|r| r.as_arr()).unwrap_or(&[]).iter().any(|r| matches!(r.get("Reference"), Some(Node::U64(h)) if *h == hash));
        if hit {
            out.push(format!("AiGroup {}", text(g, "Logic")));
        }
    }
    for k in GROUPS {
        for g in y.root.get(k).and_then(|a| a.as_arr()).unwrap_or(&[]) {
            if g.as_arr().unwrap_or(&[]).iter().any(|h| matches!(h, Node::U64(x) if *x == hash)) {
                out.push(k.to_string());
            }
        }
    }
    out
}

fn dynamic_of(a: &Node) -> Vec<(String, Json)> {
    match a.get("Dynamic") {
        Some(Node::Map(m)) => m.iter().map(|(k, v)| (k.clone(), json_of(v))).collect(),
        _ => Vec::new(),
    }
}

pub fn scan(rf: &mut Romfs) -> Res<Vec<Found>> {
    let mut out: Vec<Found> = Vec::new();
    for f in banc_files(rf)? {
        let y: Byml = rf.read_byml(&f)?;
        for a in y.root.get(ACTORS).and_then(|a| a.as_arr()).unwrap_or(&[]) {
            let Some(hash) = hash_of(a).filter(|_| text(a, "Gyaml") == SKULL) else {
                continue;
            };
            out.push(Found { file: f.clone(), hash, at: vec3(a, "Translate").unwrap_or([0.0; 3]), rot: vec3(a, "Rotate").unwrap_or([0.0; 3]), scale: vec3(a, "Scale"), dynamic: dynamic_of(a), groups: group_names(&y, hash) });
        }
    }
    Ok(out)
}

pub fn census(rf: &mut Romfs, part: &str) -> Res<Vec<Seen>> {
    let mut out: Vec<Seen> = Vec::new();
    for f in banc_files(rf)? {
        let y: Byml = rf.read_byml(&f)?;
        for a in y.root.get(ACTORS).and_then(|a| a.as_arr()).unwrap_or(&[]) {
            let g: &str = text(a, "Gyaml");
            if !g.contains(part) {
                continue;
            }
            let dynamic: String = Json::Obj(dynamic_of(a)).pretty().replace('\n', " ");
            out.push(Seen { file: f.clone(), gyaml: g.to_string(), hash: hash_of(a).unwrap_or(0), at: vec3(a, "Translate").unwrap_or([0.0; 3]), rot: vec3(a, "Rotate").unwrap_or([0.0; 3]), scale: vec3(a, "Scale"), dynamic });
        }
    }
    Ok(out)
}

pub fn found_json(f: &Found) -> Json {
    let v3 = |v: [f32; 3]| Json::Arr(v.iter().map(|x| Json::Num(f64::from(*x))).collect());
    let mut j: Json = Json::obj().with("file", Json::Str(f.file.clone())).with("hash", Json::Str(f.hash.to_string())).with("at", v3(f.at)).with("rot", v3(f.rot));
    if let Some(s) = f.scale {
        j.put("scale", v3(s));
    }
    j.put("dynamic", Json::Obj(f.dynamic.clone()));
    j.put("groups", Json::strs(f.groups.iter().map(|s| s.as_str())));
    j
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setting_takes_a_fork_number() {
        assert!(NUM >= 700);
    }

    fn game() -> Option<Romfs> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from)?;
        Romfs::open(&p).ok()
    }

    fn none(_p: &str) -> Option<Vec<u8>> {
        None
    }

    fn sample(hash: u64, at: [f32; 3]) -> Entry {
        Entry { hash, name: "Test GS".to_string(), file: "Banc/Test/Test_Static.bcett.byml.zs".to_string(), spots: vec![Spot { at, facing: Some(0.0), rot: None, surface: None, container: None, attach_hash: None, obstacles: Vec::new() }], needs: vec!["none".to_string()] }
    }

    fn apply1(y: &mut Byml, e: &Entry, raw: &[u8]) -> Res<usize> {
        apply(y, e, &e.spots[0], raw)
    }

    fn check1(g: &Ground, s: &Site, e: &Entry, gs: &Node) -> Res<()> {
        check_entry(g, s, e, &[], &[], gs)
    }

    fn move_seed(e: &Entry) -> String {
        for k in 0..1000u32 {
            let s: String = format!("seed-{k}");
            if pick(e, &s).is_some() {
                return s;
            }
        }
        "seed-0".to_string()
    }

    fn map() -> Byml {
        let mut gs: Node = actor(SKULL, 77, [1.0, 2.0, 3.0], [FRAC_PI_2, 0.0, 0.0]);
        gs.set("Dynamic", Node::Map(vec![("Drop__DropActor".to_string(), Node::Str("Obj_Heart".to_string()))]));
        let other: Node = actor("Enemy_Keese", 88, [9.0, 9.0, 9.0], [0.0; 3]);
        let mut root: Node = Node::Map(Vec::new());
        root.set(ACTORS, Node::Arr(vec![gs, other]));
        Byml { root, version: 7, big: false }
    }

    fn acts(y: &Byml) -> &[Node] {
        y.root.get(ACTORS).unwrap().as_arr().unwrap()
    }

    const ONE: &str = r#"{"format":1,"entries":[{"hash":"5","name":"A","file":"Banc/A/A_Static.bcett.byml.zs","needs":["none"],"to":[1,2,3]}]}"#;

    #[test]
    fn the_shipped_list_parses_and_the_setting_is_off_by_default() {
        let t: Table = table().unwrap();
        for e in &t.entries {
            assert!(e.file.starts_with("Banc/"), "{}", e.name);
        }
        assert!(!crate::difficulty::Opts::default().gs_move);
        let mut bad: Vec<String> = Vec::new();
        let o: crate::difficulty::Opts = crate::difficulty::read(&crate::settings::Settings::default(), &mut bad);
        assert!(bad.is_empty() && !o.gs_move && !o.any());
    }

    #[test]
    fn bad_lists_are_refused() {
        assert!(parse(r#"{"format":2,"entries":[]}"#).is_err());
        assert!(parse(r#"{"format":1}"#).is_err());
        let t: Table = parse(ONE).unwrap();
        assert_eq!(t.entries.len(), 1);
        assert_eq!(t.entries[0].spots[0].at, [1.0, 2.0, 3.0]);
        assert!(parse(&ONE.replace(r#""5""#, r#""five""#)).is_err());
        assert!(parse(&ONE.replace("Banc/A/A_Static.bcett.byml.zs", "Pack/x")).is_err());
        assert!(parse(&ONE.replace("[1,2,3]", "[1,2]")).is_err());
        let two: String = ONE.replace("]}]}", r#"]},{"hash":"5","name":"B","file":"Banc/A/A_Static.bcett.byml.zs","needs":["none"],"to":[1,2,3]}]}"#);
        assert!(parse(&two).is_err());
        assert!(parse(&ONE.replace(r#""needs":["none"],"#, "")).unwrap_err().to_string().contains("does not say what the old spot needs"));
        assert!(parse(&ONE.replace(r#"["none"]"#, "[]")).is_err());
        assert!(parse(&ONE.replace(r#"["none"]"#, r#"["magic"]"#)).is_err());
        assert!(parse(&ONE.replace(r#"["none"]"#, r#"["none","night"]"#)).is_err());
        assert_eq!(parse(&ONE.replace(r#"["none"]"#, r#"["night","hookshot"]"#)).unwrap().entries[0].needs, vec!["night".to_string(), "hookshot".to_string()]);
        assert!(parse(&ONE.replace(r#""to""#, r#""obstacles":[{"kind":"lava","at":[0,0,0]}],"to""#)).is_err());
        assert!(parse(&ONE.replace(r#""to""#, r#""obstacles":[{"kind":"boulder","at":[0,0,0]}],"to""#)).is_ok());
        assert!(parse(&ONE.replace(r#""to""#, r#""obstacles":[{"kind":"Obj_LiftRock_C_01","at":[0,0,0]}],"to""#)).is_ok());
    }

    #[test]
    fn the_converter_output_parses() {
        let t: Table = parse(r#"{"format":1,"entries":[{"hash":"17067594426901953848","name":"KF GS Know It All House","file":"Banc/KokiriForest/KokiriForest_Child_Static.bcett.byml.zs","to":[-77.99,116.854,-17.619],"needs":["night","bombable"],"facing":90.0,"obstacles":[{"kind":"boulder","at":[-84.79,115.854,-16.119],"facing":0.0}],"step":1}],"skipped":[{"name":"KF GS Bean Patch","hash":"9623998892552467148","step":2}]}"#).unwrap();
        assert_eq!(t.entries.len(), 1);
        assert_eq!(t.entries[0].hash, 17067594426901953848);
        assert_eq!(t.entries[0].spots[0].obstacles.len(), 1);
        assert_eq!(t.skipped, vec!["KF GS Bean Patch".to_string()]);
    }

    #[test]
    fn an_entry_moves_the_actor_and_leaves_a_wall_skulltula_behind() {
        let mut y: Byml = map();
        let n: usize = apply1(&mut y, &Entry { file: "Banc/DodongoCavern/DodongoCavern_Static.bcett.byml.zs".to_string(), ..sample(77, [10.0, 20.0, 30.0]) }, b"raw").unwrap();
        assert_eq!(n, 2);
        let a: &[Node] = acts(&y);
        assert_eq!(a.len(), 3);
        assert_eq!(vec3(&a[0], "Translate"), Some([10.0, 20.0, 30.0]));
        assert_eq!(text(&a[0], "Gyaml"), SKULL);
        assert_eq!(hash_of(&a[0]), Some(77));
        assert_eq!(a[0].get("Dynamic").and_then(|d| d.get("Drop__DropActor")), Some(&Node::Str("Obj_Heart".to_string())));
        assert_eq!(text(&a[2], "Gyaml"), DECOY);
        assert_eq!(vec3(&a[2], "Translate"), Some([1.0, 2.0, 3.0]));
        assert_eq!(vec3(&a[2], "Rotate"), Some([FRAC_PI_2, 0.0, 0.0]));
        assert!(hash_of(&a[2]).is_some_and(|h| h != 77 && h != 88));
        assert_eq!(vec3(&a[1], "Translate"), Some([9.0, 9.0, 9.0]));
    }

    #[test]
    fn a_decoy_everywhere_but_in_a_peaceful_place_night_only_ones_included() {
        let mut y: Byml = map();
        let gs: &mut Node = &mut y.root.get_mut(ACTORS).unwrap().as_arr_mut().unwrap()[0];
        gs.set("Dynamic", Node::Map(vec![(NOCTURNAL.to_string(), Node::Bool(true))]));
        let e: Entry = Entry { file: "Banc/DodongoCavern/DodongoCavern_Static.bcett.byml.zs".to_string(), ..sample(77, [10.0, 20.0, 30.0]) };
        assert_eq!(apply1(&mut y, &e, b"raw").unwrap(), 2, "a night-only Gold Skulltula outside a peaceful place leaves a wall Skulltula too");
        assert_eq!(acts(&y).iter().filter(|a| text(a, "Gyaml") == DECOY).count(), 1);
        assert!(!decoy_here("Banc/Test/Test_Static.bcett.byml.zs") || crate::difficulty::horde::wanted("Test"));
        assert!(decoy_here("Banc/DodongoCavern/DodongoCavern_Static.bcett.byml.zs") && decoy_here("Banc/HyruleField/HyruleField_Child_Static.bcett.byml.zs"));
        assert!(!decoy_here("Banc/KokiriForest/KokiriForest_Child_Static.bcett.byml.zs") && !decoy_here("Banc/Market/Market_Child_Static.bcett.byml.zs"));
        for f in ["Banc/KokiriForest/KokiriForest_Child_Static.bcett.byml.zs", "Banc/KakarikoVillage/KakarikoVillage_Child_Static.bcett.byml.zs"] {
            let mut y: Byml = map();
            let e: Entry = Entry { file: f.to_string(), ..sample(77, [10.0, 20.0, 30.0]) };
            assert_eq!(apply1(&mut y, &e, b"raw").unwrap(), 1, "{f}");
            assert_eq!(acts(&y).iter().filter(|a| text(a, "Gyaml") == DECOY).count(), 0, "{f}");
        }
        let mut y: Byml = map();
        let e: Entry = Entry { file: "Banc/DodongoCavern/DodongoCavern_Static.bcett.byml.zs".to_string(), ..sample(77, [10.0, 20.0, 30.0]) };
        assert_eq!(apply1(&mut y, &e, b"raw").unwrap(), 2);
    }

    #[test]
    fn the_facing_or_an_explicit_rotation_sets_the_turn() {
        let r: [f32; 3] = wall_rot(0.0);
        assert!(r.iter().all(|x| x.is_finite()));
        let mut e: Entry = sample(77, [0.0; 3]);
        e.spots[0].facing = None;
        let mut y: Byml = map();
        apply1(&mut y, &e, b"raw").unwrap();
        assert_eq!(vec3(&acts(&y)[0], "Rotate"), Some([FRAC_PI_2, 0.0, 0.0]));
        e.spots[0].rot = Some([0.0, 1.0, 0.0]);
        let mut y: Byml = map();
        apply1(&mut y, &e, b"raw").unwrap();
        assert_eq!(vec3(&acts(&y)[0], "Rotate"), Some([0.0, 1.0, 0.0]));
        e.spots[0].rot = None;
        e.spots[0].facing = Some(0.0);
        let mut y: Byml = map();
        apply1(&mut y, &e, b"raw").unwrap();
        assert_eq!(vec3(&acts(&y)[0], "Rotate"), Some(r));
    }

    #[test]
    fn obstacles_are_added_with_their_own_hashes() {
        let mut y: Byml = map();
        let mut e: Entry = sample(77, [10.0, 20.0, 30.0]);
        e.file = "Banc/DodongoCavern/DodongoCavern_Static.bcett.byml.zs".to_string();
        e.spots[0].obstacles = vec![Obstacle { kind: "boulder".to_string(), at: [1.0, 2.0, 4.0], facing: 0.5 }, Obstacle { kind: "silver".to_string(), at: [1.0, 2.0, 5.0], facing: 0.0 }];
        assert_eq!(apply1(&mut y, &e, b"raw").unwrap(), 4);
        let a: &[Node] = acts(&y);
        assert_eq!(text(&a[3], "Gyaml"), "Obj_BrokenRock_A_01");
        assert_eq!(text(&a[4], "Gyaml"), "Obj_LiftRock_B_01");
        let mut hs: Vec<u64> = a.iter().filter_map(hash_of).collect();
        hs.sort();
        hs.dedup();
        assert_eq!(hs.len(), 5);
        assert_eq!((rocks(&e.spots[0], BOMB_ROCK).len(), rocks(&e.spots[0], HAMMER_ROCK).len()), (1, 0), "the liftable rock is not a bombable block");
        for r in [&a[3], &a[4]] {
            assert_eq!(r.get(BAKEABLE), Some(&Node::Bool(true)), "a placed rock carries the game's own keys");
            assert_eq!(r.get("Phive").and_then(|p| p.get("Placement")).and_then(|p| p.get("ID")), r.get("Hash"));
        }
        assert_eq!(a[2].get(BAKEABLE), None, "the wall Skulltula is an enemy, not a baked prop");
    }

    fn floor(at: [f32; 3], s: f32) -> Ground {
        let verts: Vec<[f32; 3]> = vec![at, [at[0] + s, at[1], at[2]], [at[0] + s, at[1], at[2] + s], [at[0], at[1], at[2] + s]];
        Ground::build(&[ground::Mesh { verts, faces: vec![vec![0, 1, 2, 3]], open: vec![vec![true; 4]], next: vec![vec![-1; 4]] }])
    }

    fn with_night(mut a: Node) -> Node {
        let mut d: Vec<(String, Node)> = match a.get("Dynamic") {
            Some(Node::Map(m)) => m.clone(),
            _ => Vec::new(),
        };
        d.push((NOCTURNAL.to_string(), Node::Bool(true)));
        a.set("Dynamic", Node::Map(d));
        a
    }

    #[test]
    fn the_web_behind_a_gold_skulltula_moves_with_it() {
        let mut y: Byml = map();
        let acts: &mut Vec<Node> = y.root.get_mut(ACTORS).unwrap().as_arr_mut().unwrap();
        acts.push(actor(WEB, 90, [1.0, 2.1, 3.1], [FRAC_PI_2, 0.0, 0.0]));
        acts.push(actor(WEB, 91, [30.0, 2.0, 3.0], [0.0, 0.3, 0.0]));
        apply1(&mut y, &sample(77, [10.0, 20.0, 30.0]), b"raw").unwrap();
        let a: &[Node] = acts_of(&y);
        let near: &Node = a.iter().find(|n| hash_of(n) == Some(90)).unwrap();
        let got: [f32; 3] = vec3(near, "Translate").unwrap();
        assert!(close(got, [10.0, 20.1, 30.1], 0.001), "{got:?}: moved by the Skulltula's own offset");
        assert_eq!(vec3(near, "Rotate"), vec3(&a[0], "Rotate"), "it had the Skulltula's turn, so it takes the new one");
        let far: &Node = a.iter().find(|n| hash_of(n) == Some(91)).unwrap();
        assert_eq!((vec3(far, "Translate"), vec3(far, "Rotate")), (Some([30.0, 2.0, 3.0]), Some([0.0, 0.3, 0.0])), "another Skulltula's web is left alone");
        let mut none_near: Vec<Node> = vec![actor(WEB, 92, [50.0, 0.0, 0.0], [0.0; 3])];
        assert_eq!(move_web(&mut none_near, [0.0; 3], [0.0; 3], [1.0; 3], [0.0; 3]), 0);
    }

    #[test]
    fn spots_whose_old_need_is_not_reproduced_are_named_in_the_build_note() {
        let t: Table = table().unwrap();
        for e in &t.entries {
            assert!(!e.needs.is_empty(), "{}", e.name);
        }
        let dc: &Entry = t.entries.iter().find(|e| e.name == "Dodongos Cavern GS Back Room").unwrap();
        assert_eq!(dc.needs, vec![BOMBABLE.to_string()]);
        assert!(unmet(dc).is_empty());
        assert_eq!(rocks(&dc.spots[0], BOMB_ROCK).len(), 1);
        assert!(flat(rocks(&dc.spots[0], BOMB_ROCK)[0].at, dc.spots[0].at) <= LOCK_REACH);
        let kf: &Entry = t.entries.iter().find(|e| e.name == "KF GS Know It All House").unwrap();
        assert_eq!(kf.needs, vec![NIGHT.to_string()]);
        assert!(unmet(kf).is_empty());
        assert!(unmet_note(&t).is_none());
        assert_eq!(notes(), vec![NOTE.to_string()]);
        let reach_spot: Spot = Spot { obstacles: Vec::new(), ..dc.spots[0].clone() };
        let reach: Table = Table { entries: vec![Entry { needs: vec!["hookshot".to_string(), "boomerang".to_string()], spots: vec![reach_spot], ..dc.clone() }], skipped: Vec::new() };
        let n: String = unmet_note(&reach).unwrap();
        assert!(n.starts_with(UNMET_NOTE) && n.contains("Dodongos Cavern GS Back Room (hookshot, boomerang)"), "{n}");
        assert!(unmet_note(&Table::default()).is_none());
        assert!(UNMET.iter().all(|u| CLASSES.contains(u)) && CLASSES.contains(&BOMBABLE) && CLASSES.contains(&NIGHT));
        let o: crate::difficulty::Opts = crate::difficulty::Opts { gs_move: true, ..crate::difficulty::Opts::default() };
        assert_eq!(o.notes(), notes());
        assert_eq!(LABEL, "Randomize Gold Skulltula Locations");
    }

    fn roomed(g: &str, h: u64, at: [f32; 3], r: i32) -> Node {
        with_room(actor(g, h, at, [0.0; 3]), Some(r))
    }

    #[test]
    fn a_new_spot_must_be_inside_the_map_near_a_surface_and_in_the_same_room() {
        let g: Ground = floor([0.0, 10.0, 0.0], 40.0);
        let gs: Node = roomed(SKULL, 77, [5.0, 12.0, 5.0], 3);
        let acts: Vec<Node> = vec![gs.clone(), roomed("Obj_Torch", 1, [6.0, 10.0, 6.0], 3), roomed("Obj_Torch", 2, [34.0, 10.0, 34.0], 4), actor("Obj_Door_A_01", 3, [20.0, 10.0, 39.0], [0.0; 3]), actor("StartPos", 4, [0.0, 0.0, 0.0], [0.0; 3])];
        let s: Site = site(&g, &acts);
        assert_eq!((s.lo, s.hi), ([0.0, 10.0, 0.0], [40.0, 10.0, 40.0]));
        assert_eq!(s.ways, vec![[20.0, 10.0, 39.0]], "the origin anchor is not a way");
        assert_eq!(room_at(&s.rooms, [8.0, 10.0, 8.0]), Some(3));
        assert_eq!(room_at(&s.rooms, [30.0, 10.0, 30.0]), Some(4));
        assert_eq!(room_at(&s.rooms, [8.0, 13.0 + ROOM_BAND, 8.0]), None);
        assert_eq!(surface(&g, [8.0, 10.5, 8.0]), Some("ground"));
        assert_eq!(surface(&g, [20.0, 18.0, 20.0]), Some("above a floor"));
        assert_eq!(surface(&g, [-1.0, 18.0, 8.0]), Some("wall"), "just past the floor's edge, on the wall");
        assert_eq!(surface(&g, [20.0, 10.0 + WALL_DROP + 5.0, 20.0]), None, "far above any floor");
        assert_eq!(surface(&g, [80.0, 10.0, 8.0]), None);
        let with_obs = |mut base: Entry, obs: Vec<Obstacle>| -> Entry {
            base.spots[0].obstacles = obs;
            base
        };
        let e: Entry = sample(77, [8.0, 10.5, 8.0]);
        assert!(check1(&g, &s, &e, &gs).is_ok());
        let out: String = check1(&g, &s, &sample(77, [80.0, 10.5, 8.0]), &gs).unwrap_err().to_string();
        assert!(out.contains("outside its map"), "{out}");
        let air: String = check1(&g, &s, &sample(77, [45.0, 10.5, 20.0]), &gs).unwrap_err().to_string();
        assert!(air.contains("not near a floor or a wall") || air.contains("outside its map"), "{air}");
        let night: Node = with_night(gs.clone());
        assert!(check1(&g, &s, &e, &night).unwrap_err().to_string().contains("only at night"));
        assert!(check1(&g, &s, &Entry { needs: vec![NIGHT.to_string()], ..e.clone() }, &night).is_ok());
        assert!(check1(&g, &s, &Entry { needs: vec![NIGHT.to_string()], ..e.clone() }, &gs).unwrap_err().to_string().contains("does not come out"));
        let locked: Entry = Entry { needs: vec![BOMBABLE.to_string()], ..e.clone() };
        assert!(check1(&g, &s, &locked, &gs).unwrap_err().to_string().contains("needs a bombable block"));
        let rock = |k: &str, at: [f32; 3]| -> Vec<Obstacle> { vec![Obstacle { kind: k.to_string(), at, facing: 0.0 }] };
        let inside_it: [f32; 3] = [8.0 + LOCK_REACH - 0.2, 10.0, 8.0];
        assert!(check1(&g, &s, &with_obs(locked.clone(), rock("boulder", inside_it)), &gs).is_ok(), "a locking rock may stand on the new spot");
        let open: String = check1(&g, &s, &with_obs(locked.clone(), rock("boulder", [15.0, 10.0, 15.0])), &gs).unwrap_err().to_string();
        assert!(open.contains("must sit inside its bombable block"), "{open}");
        assert!(check1(&g, &s, &with_obs(e.clone(), rock("boulder", inside_it)), &gs).unwrap_err().to_string().contains("do not list bombable"));
        assert!(check1(&g, &s, &with_obs(locked.clone(), rock("rock", inside_it)), &gs).is_err(), "a liftable rock does not stand in for a bombable block");
        assert!(check1(&g, &s, &with_obs(locked, rock("hammer_rock", inside_it)), &gs).is_err(), "the hammer rock is not a bombable block");
        let hammer: Entry = Entry { needs: vec![HAMMER.to_string()], ..e.clone() };
        assert!(check1(&g, &s, &hammer, &gs).unwrap_err().to_string().contains("needs a hammer rock"));
        assert!(check1(&g, &s, &with_obs(hammer.clone(), rock("hammer_rock", inside_it)), &gs).is_ok());
        assert!(check1(&g, &s, &with_obs(hammer, rock("boulder", inside_it)), &gs).is_err());
        assert_eq!((actor_for("boulder"), actor_for("hammer_rock"), actor_for("boulder_small")), (Some(BOMB_ROCK), Some(HAMMER_ROCK), None));
        for n in WITH_GIMMICK {
            assert!(check1(&g, &s, &Entry { needs: vec![n.to_string()], ..e.clone() }, &gs).is_ok(), "{n}");
        }
        for n in STAY {
            assert!(check1(&g, &s, &Entry { needs: vec![n.to_string()], ..sample(77, [5.0 + STAY_REACH - 1.0, 10.5, 5.0]) }, &gs).is_ok(), "{n}");
            assert!(check1(&g, &s, &Entry { needs: vec![n.to_string()], ..sample(77, [5.0 + STAY_REACH + 3.0, 10.5, 5.0]) }, &gs).unwrap_err().to_string().contains("must stay within"), "{n}");
        }
        for n in CLASSES {
            assert_eq!(usize::from(UNMET.contains(&n)) + usize::from(STAY.contains(&n)) + usize::from(WITH_GIMMICK.contains(&n)) + usize::from([CLASSES[0], NIGHT, BOMBABLE, HAMMER].contains(&n)), 1, "{n} is handled exactly one way");
        }
        let other: String = check1(&g, &s, &sample(77, [30.0, 10.5, 30.0]), &gs).unwrap_err().to_string();
        assert!(other.contains("belongs to dungeon room 3") && other.contains("room 4"), "{other}");
        let plain: Node = actor(SKULL, 77, [5.0, 12.0, 5.0], [0.0; 3]);
        assert!(check1(&g, &s, &sample(77, [30.0, 10.5, 30.0]), &plain).is_ok(), "outside a dungeon no room is asked for");
    }

    #[test]
    fn an_obstacle_is_refused_near_a_door_an_arrival_or_the_new_spot_or_off_the_floor() {
        let g: Ground = floor([0.0, 10.0, 0.0], 40.0);
        let gs: Node = actor(SKULL, 77, [5.0, 12.0, 5.0], [0.0; 3]);
        let acts: Vec<Node> = vec![gs.clone(), actor("Obj_Door_A_01", 3, [20.0, 10.0, 39.0], [0.0; 3]), actor("StartPos", 4, [30.0, 10.0, 5.0], [0.0; 3]), actor("AbilityChangeAreaForSceneChange", 5, [2.0, 10.0, 30.0], [0.0; 3])];
        let s: Site = site(&g, &acts);
        let with = |at: [f32; 3]| -> Entry {
            let mut e: Entry = sample(77, [8.0, 10.5, 8.0]);
            e.spots[0].obstacles = vec![Obstacle { kind: "rock".to_string(), at, facing: 0.0 }];
            e
        };
        assert!(check1(&g, &s, &with([15.0, 10.0, 15.0]), &gs).is_ok());
        for (at, why) in [([20.0, 10.0, 39.0 - WAY_GAP + 0.5], "door"), ([30.0 - WAY_GAP + 0.5, 10.0, 5.0], "arrival"), ([2.0, 10.0, 30.0 - WAY_GAP + 0.5], "loading zone"), ([8.0 + APPROACH_GAP - 0.5, 10.0, 8.0], "new spot"), ([15.0, 16.0, 15.0], "floor"), ([60.0, 10.0, 15.0], "floor")] {
            let err: String = check1(&g, &s, &with(at), &gs).unwrap_err().to_string();
            assert!(err.contains(why), "{at:?}: {err}");
        }
        assert!(check1(&g, &s, &with([20.0, 10.0, 39.0 - WAY_GAP - 0.5]), &gs).is_ok());
    }

    #[test]
    fn the_decoy_and_the_obstacles_take_a_room_in_a_dungeon_and_none_outside() {
        let mut y: Byml = map();
        let acts: &mut Vec<Node> = y.root.get_mut(ACTORS).unwrap().as_arr_mut().unwrap();
        acts[0].set("Dynamic", Node::Map(vec![(ROOM.to_string(), Node::I32(20))]));
        acts.push(roomed("Obj_Torch", 5, [40.0, 2.0, 40.0], 21));
        let mut e: Entry = Entry { file: "Banc/DodongoCavern/DodongoCavern_Static.bcett.byml.zs".to_string(), ..sample(77, [10.0, 2.0, 30.0]) };
        e.spots[0].obstacles = vec![Obstacle { kind: "boulder".to_string(), at: [39.0, 2.0, 39.0], facing: 0.0 }, Obstacle { kind: "rock".to_string(), at: [300.0, 2.0, 300.0], facing: 0.0 }];
        assert_eq!(apply1(&mut y, &e, b"raw").unwrap(), 4);
        let a: &[Node] = acts_of(&y);
        let by = |g: &str| -> &Node { a.iter().find(|n| text(n, "Gyaml") == g).unwrap() };
        assert_eq!(room(by(SKULL)), Some(20), "the Skulltula keeps its own room");
        assert_eq!(room(by(DECOY)), Some(20), "the decoy stands at the old spot, in the Skulltula's room");
        assert_eq!(room(by("Obj_BrokenRock_A_01")), Some(21), "an obstacle takes the room of the nearest room actor");
        assert_eq!(room(by("Obj_LiftRock_A_01")), Some(20), "an obstacle far from any room actor falls back to the Skulltula's room");
        let mut y: Byml = map();
        let mut e: Entry = Entry { file: "Banc/DodongoCavern/DodongoCavern_Static.bcett.byml.zs".to_string(), ..sample(77, [10.0, 2.0, 30.0]) };
        e.spots[0].obstacles = vec![Obstacle { kind: "boulder".to_string(), at: [39.0, 2.0, 39.0], facing: 0.0 }];
        apply1(&mut y, &e, b"raw").unwrap();
        assert!(acts_of(&y).iter().filter(|n| text(n, "Gyaml") != SKULL).all(|n| room(n).is_none()), "no room outside a dungeon");
    }

    fn acts_of(y: &Byml) -> &[Node] {
        y.root.get(ACTORS).unwrap().as_arr().unwrap()
    }

    #[test]
    fn every_shipped_spot_passes_the_build_check_in_the_game_files() {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let t: Table = table().unwrap();
        let found: Vec<Found> = scan(&mut rf).unwrap();
        for e in &t.entries {
            let map: String = map_of(&e.file).unwrap();
            let g: Ground = ground::load(&mut rf, &map).unwrap().unwrap();
            let y: Byml = rf.read_byml(&e.file).unwrap();
            let s: Site = site(&g, acts_of(&y));
            let gs: &Node = acts_of(&y).iter().find(|a| hash_of(a) == Some(e.hash)).unwrap();
            let from: [f32; 3] = vec3(gs, "Translate").unwrap();
            let sp: &Spot = &e.spots[0];
            eprintln!("{}: {from:?} -> {:?}, surface {:?}, own room {:?}, room at the new spot {:?}, {} obstacles", e.name, sp.at, surface(&g, sp.at), room(gs), room_at(&s.rooms, sp.at), sp.obstacles.len());
            check1(&g, &s, e, gs).unwrap();
            for k in 0..8 {
                let t: f32 = k as f32 * std::f32::consts::FRAC_PI_4;
                let (x, z): (f32, f32) = (sp.at[0] + 2.5 * t.sin(), sp.at[2] + 2.5 * t.cos());
                eprintln!("  2.5 m toward {} degrees: {x:.2}, {z:.2}: floor {:?}, wall edge {:.1} m away", k * 45, g.floor_near(x, sp.at[1], z, 1.0, 1.5).map(|f| f.0), g.clear([x, sp.at[1], z]));
            }
            let mut far: Entry = e.clone();
            far.spots[0].at = [sp.at[0] + 5000.0, sp.at[1], sp.at[2]];
            assert!(check1(&g, &s, &far, gs).is_err());
            let mut air: Entry = e.clone();
            air.spots[0].at = [sp.at[0], s.hi[1] + WALL_DROP + 50.0, sp.at[2]];
            assert!(check1(&g, &s, &air, gs).is_err());
        }
        let mut grounds: std::collections::BTreeMap<String, Option<Ground>> = std::collections::BTreeMap::new();
        let mut near: usize = 0;
        let mut webs: usize = 0;
        let mut heights: Vec<(i32, String)> = Vec::new();
        for f in &found {
            let m: String = map_of(&f.file).unwrap();
            if !grounds.contains_key(&m) {
                let g: Option<Ground> = ground::load(&mut rf, &m).unwrap();
                grounds.insert(m.clone(), g);
            }
            let Some(g) = grounds.get(&m).and_then(|g| g.as_ref()) else {
                continue;
            };
            near += usize::from(surface(g, f.at).is_some());
            let y: Byml = rf.read_byml(&f.file).unwrap();
            webs += usize::from(acts_of(&y).iter().any(|a| text(a, "Gyaml") == WEB && vec3(a, "Translate").is_some_and(|p| close(p, f.at, WEB_REACH))));
            let h: Option<f32> = g.floor_near(f.at[0], f.at[1], f.at[2], 0.5, WALL_DROP).map(|x| f.at[1] - x.0);
            heights.push((h.map_or(-1, |h| (h * 10.0).round() as i32), format!("{} {} night {}", m, f.hash, f.dynamic.iter().any(|d| d.0 == NOCTURNAL))));
        }
        heights.sort();
        eprintln!("height of each vanilla Gold Skulltula above the nav floor under it, in tenths of a metre (-1: no floor under it):");
        for (h, what) in &heights {
            eprintln!("  {h:>4}  {what}");
        }
        eprintln!("vanilla Gold Skulltula placements the surface rule accepts: {near} of {}; with a web decal within {WEB_REACH} m: {webs}", found.len());
        assert_eq!(heights.len(), found.len());
        let dc: &Entry = t.entries.iter().find(|e| e.file.contains("DodongoCavern")).unwrap();
        let y: Byml = rf.read_byml(&dc.file).unwrap();
        let other: ([f32; 3], i32) = rooms_of(acts_of(&y)).into_iter().find(|r| Some(r.1) != room(acts_of(&y).iter().find(|a| hash_of(a) == Some(dc.hash)).unwrap())).unwrap();
        let mut wrong_e: Entry = dc.clone();
        wrong_e.spots[0].at = other.0;
        let wrong: Table = Table { entries: vec![wrong_e], skipped: Vec::new() };
        let err: String = stage_with(&mut rf, &none, &wrong, "seed").unwrap_err().to_string();
        assert!(err.contains("belongs to dungeon room") || err.contains("not near"), "{err}");
        let seed: String = move_seed(dc);
        let outs: Vec<Out> = stage(&mut rf, &none, &seed).unwrap();
        let o: &Out = outs.iter().find(|o| o.path == dc.file).unwrap();
        let now: Byml = Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
        let decoy: &Node = acts_of(&now).iter().find(|a| text(a, "Gyaml") == DECOY && hash_of(a).is_some_and(|h| !acts_of(&y).iter().any(|b| hash_of(b) == Some(h)))).unwrap();
        assert_eq!(room(decoy), room(acts_of(&y).iter().find(|a| hash_of(a) == Some(dc.hash)).unwrap()), "the Cavern decoy has the Skulltula's room");
        assert!(room(decoy).is_some());
    }

    #[test]
    fn an_actor_that_is_not_a_gold_skulltula_is_not_touched() {
        let mut y: Byml = map();
        assert_eq!(apply1(&mut y, &sample(88, [0.0; 3]), b"raw").unwrap(), 0);
        assert_eq!(apply1(&mut y, &sample(1234, [0.0; 3]), b"raw").unwrap(), 0);
        assert_eq!(y, map());
    }

    #[test]
    fn no_entries_stage_nothing_and_the_default_build_is_unchanged() {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        assert!(stage_with(&mut rf, &none, &Table::default(), "seed").unwrap().is_empty());
        let outs: Vec<Out> = crate::difficulty::stage(&mut rf, &crate::difficulty::Opts::default(), &none, "seed").unwrap();
        assert!(outs.is_empty());
        let on: Vec<Out> = crate::difficulty::stage(&mut rf, &crate::difficulty::Opts { gs_move: true, ..crate::difficulty::Opts::default() }, &none, "seed").unwrap();
        assert_eq!(on.len() == 0, table().unwrap().entries.is_empty());
    }

    #[test]
    fn a_real_gold_skulltula_moves_in_the_game_map() {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let found: Vec<Found> = scan(&mut rf).unwrap();
        assert_eq!(found.iter().map(|f| f.hash).collect::<std::collections::BTreeSet<u64>>().len(), 100);
        let kf: &Found = found.iter().find(|f| f.file.contains("KokiriForest_Child_Static")).unwrap();
        let kf_e: Entry = Entry { hash: kf.hash, name: "KF test".to_string(), file: kf.file.clone(), spots: vec![Spot { at: [kf.at[0] + 2.0, kf.at[1], kf.at[2]], facing: Some(1.0), rot: None, surface: None, container: None, attach_hash: None, obstacles: Vec::new() }], needs: vec![if kf.dynamic.iter().any(|d| d.0 == NOCTURNAL) { NIGHT } else { "none" }.to_string()] };
        let kf_seed: String = move_seed(&kf_e);
        let t: Table = Table { entries: vec![kf_e], skipped: Vec::new() };
        let outs: Vec<Out> = stage_with(&mut rf, &none, &t, &kf_seed).unwrap();
        let y: Byml = Byml::parse(&rf.zs.decompress(&outs[0].z).unwrap()).unwrap();
        let was: Byml = rf.read_byml(&kf.file).unwrap();
        assert_eq!(acts(&y).len(), acts(&was).len(), "Kokiri Forest is peaceful: nothing is added, no wall Skulltula");
        let f: &Found = found.iter().find(|f| f.file.contains("DodongoCavern_Static")).unwrap();
        let to: [f32; 3] = [f.at[0] + 2.0, f.at[1], f.at[2]];
        let dc_e: Entry = Entry { hash: f.hash, name: "DC test".to_string(), file: f.file.clone(), spots: vec![Spot { at: to, facing: Some(1.0), rot: None, surface: None, container: None, attach_hash: None, obstacles: Vec::new() }], needs: vec!["none".to_string()] };
        let dc_seed: String = move_seed(&dc_e);
        let t: Table = Table { entries: vec![dc_e], skipped: Vec::new() };
        let outs: Vec<Out> = stage_with(&mut rf, &none, &t, &dc_seed).unwrap();
        assert_eq!(outs.len(), 1);
        let y: Byml = Byml::parse(&rf.zs.decompress(&outs[0].z).unwrap()).unwrap();
        let was: Byml = rf.read_byml(&f.file).unwrap();
        assert_eq!(acts(&y).len(), acts(&was).len() + 1);
        let moved: &Node = acts(&y).iter().find(|a| hash_of(a) == Some(f.hash)).unwrap();
        assert_eq!(text(moved, "Gyaml"), SKULL);
        assert_eq!(vec3(moved, "Translate"), Some(to));
        let decoys: Vec<&Node> = acts(&y).iter().filter(|a| text(a, "Gyaml") == DECOY && vec3(a, "Translate") == Some(f.at)).collect();
        assert_eq!(decoys.len(), 1);
    }

    #[test]
    fn every_shipped_move_keeps_its_skulltula_its_token_and_its_map() {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let t: Table = table().unwrap();
        check_identities(&t).unwrap();
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let mut tokens: std::collections::BTreeSet<u64> = std::collections::BTreeSet::new();
        for l in d.cat.locs.iter().filter(|l| l.kind == crate::slice::skulls::KIND) {
            tokens.extend(crate::slice::skull_names::hashes(&d, &l.name));
        }
        if let Some(sn) = crate::slice::skull_names::shared() {
            for s in &sn.spots {
                tokens.insert(s.hash);
            }
        }
        let seed: &str = "shipped-check";
        let outs: Vec<Out> = stage(&mut rf, &none, seed).unwrap();
        let mut files: Vec<&str> = t.entries.iter().map(|e| e.file.as_str()).collect();
        files.sort();
        files.dedup();
        for f in files {
            let here: Vec<&Entry> = t.entries.iter().filter(|e| e.file == f).collect();
            let picked: Vec<(&Entry, &Spot)> = here.iter().filter_map(|e| pick(e, seed).map(|s| (*e, s))).collect();
            if picked.is_empty() {
                assert!(outs.iter().all(|o| o.path != f), "{f}: untouched map is not staged");
                continue;
            }
            let o: &Out = outs.iter().find(|o| o.path == f).unwrap_or_else(|| panic!("{f} is not staged"));
            let y: Byml = Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            let was: Byml = rf.read_byml(f).unwrap();
            let added: usize = picked.iter().map(|(e, s)| usize::from(decoy_here(&e.file)) + s.obstacles.len()).sum();
            assert_eq!(acts(&y).len(), acts(&was).len() + added, "{f}: only the wall Skulltulas and obstacles are added");
            for (e, s) in picked {
                assert!(tokens.contains(&e.hash), "{}: the randomizer counts this Gold Skulltula's token", e.name);
                assert!(crate::slice::skull_names::hashes(&d, &e.name).contains(&e.hash), "{}: hash {} does not match name", e.name, e.hash);
                let old: &Node = acts(&was).iter().find(|a| hash_of(a) == Some(e.hash)).unwrap();
                let now: Vec<&Node> = acts(&y).iter().filter(|a| hash_of(a) == Some(e.hash)).collect();
                assert_eq!(now.len(), 1, "{}: the Gold Skulltula is still there, once", e.name);
                assert_eq!(text(now[0], "Gyaml"), SKULL);
                assert_eq!(vec3(now[0], "Translate"), Some(s.at), "{}: at its new spot", e.name);
                assert_eq!(now[0].get("Dynamic"), old.get("Dynamic"), "{}: its drop and flags are unchanged", e.name);
                let from: [f32; 3] = vec3(old, "Translate").unwrap();
                assert_eq!(acts(&y).iter().filter(|a| text(a, "Gyaml") == SKULL && vec3(a, "Translate") == Some(from)).count(), 0, "{}: nothing golden is left at the old spot", e.name);
                let want: usize = usize::from(decoy_here(&e.file));
                assert_eq!(acts(&y).iter().filter(|a| text(a, "Gyaml") == DECOY && vec3(a, "Translate") == Some(from)).count(), want, "{}: a wall Skulltula waits at the old spot everywhere but in peaceful places", e.name);
                if e.file.contains("KokiriForest_Child") {
                    assert_eq!(want, 0, "{}: no decoy", e.name);
                }
            }
            assert!(Byml::parse(&y.write().unwrap()).is_ok(), "{f} parses after writing");
        }
    }

    #[test]
    fn wrong_hash_for_location_name_is_refused() {
        let dc: Entry = table().unwrap().entries.into_iter().find(|e| e.hash == 13690401647626643497).unwrap();
        assert_eq!(dc.name, "Dodongos Cavern GS Back Room");
        let wrong: Table = Table { entries: vec![Entry { name: "Dodongos Cavern GS Alcove Above Stairs".to_string(), ..dc }], skipped: Vec::new() };
        let err: String = check_identities(&wrong).unwrap_err().to_string();
        assert!(err.contains("does not match"), "{err}");
    }

    #[test]
    fn enemy_randomizer_pure_random_keeps_moved_skulltula_decoy_and_rock() {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let dc: Entry = table().unwrap().entries.into_iter().find(|e| e.hash == 13690401647626643497).unwrap();
        let seed: String = move_seed(&dc);
        let o: crate::difficulty::Opts = crate::difficulty::Opts { gs_move: true, mix: crate::enemy_rando::swap_mix::Mix::PureRandom, ..crate::difficulty::Opts::default() };
        let mut notes: Vec<String> = Vec::new();
        let mut gates: bool = false;
        let outs: Vec<Out> = crate::difficulty::stage_planned(&mut rf, &o, &none, &seed, &[], &mut notes, &mut gates).unwrap();
        let dc_file: &str = "Banc/DodongoCavern/DodongoCavern_Static.bcett.byml.zs";
        let dc_out: &Out = outs.iter().find(|x| x.path == dc_file).unwrap();
        let y: Byml = Byml::parse(&rf.zs.decompress(&dc_out.z).unwrap()).unwrap();
        let moved: &Node = acts(&y).iter().find(|a| hash_of(a) == Some(13690401647626643497)).unwrap();
        assert_eq!(text(moved, "Gyaml"), SKULL);
        assert_eq!(vec3(moved, "Translate"), Some([-39.26, 95.53, -103.21]));
        let decoys: Vec<&Node> = acts(&y).iter().filter(|a| text(a, "Gyaml") == DECOY && close(vec3(a, "Translate").unwrap_or([0.0; 3]), [-48.84, 96.60, -104.25], 0.1)).collect();
        assert_eq!(decoys.len(), 1);
        let rocks: Vec<&Node> = acts(&y).iter().filter(|a| text(a, "Gyaml") == BOMB_ROCK && vec3(a, "Translate") == Some([-39.26, 95.53, -103.21])).collect();
        assert_eq!(rocks.len(), 1);
    }

    #[test]
    fn a_missing_obstacle_actor_is_refused() {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let found: Vec<Found> = scan(&mut rf).unwrap();
        let f: &Found = &found[0];
        let e: Entry = Entry { hash: f.hash, name: "x".to_string(), file: f.file.clone(), spots: vec![Spot { at: f.at, facing: None, rot: None, surface: None, container: None, attach_hash: None, obstacles: vec![Obstacle { kind: "Obj_NoSuchRock_Z_99".to_string(), at: f.at, facing: 0.0 }] }], needs: vec!["none".to_string()] };
        let seed: String = move_seed(&e);
        let t: Table = Table { entries: vec![e], skipped: Vec::new() };
        assert!(stage_with(&mut rf, &none, &t, &seed).is_err());
    }

    #[test]
    fn multi_spot_parse_and_seeded_pick_includes_vanilla() {
        let raw: &str = r#"{"format":1,"entries":[{"hash":"77","name":"Multi GS","file":"Banc/Test/Test_Static.bcett.byml.zs","needs":["none"],"spots":[{"to":[1,2,3],"surface":"wall","facing":90},{"to":[4,5,6],"container":"crate"},{"to":[7,8,9],"container":"tree","attach_hash":"9001"}]}]}"#;
        let t: Table = parse(raw).unwrap();
        assert_eq!(t.entries[0].spots.len(), 3);
        assert_eq!(t.entries[0].spots[1].container.as_deref(), Some("crate"));
        assert_eq!(t.entries[0].spots[2].attach_hash, Some(9001));
        let mut saw_none: bool = false;
        let mut saw_idx: [bool; 3] = [false; 3];
        for k in 0..200u32 {
            match pick(&t.entries[0], &format!("s-{k}")) {
                None => saw_none = true,
                Some(s) if s.at == [1.0, 2.0, 3.0] => saw_idx[0] = true,
                Some(s) if s.at == [4.0, 5.0, 6.0] => saw_idx[1] = true,
                Some(s) if s.at == [7.0, 8.0, 9.0] => saw_idx[2] = true,
                Some(other) => panic!("unexpected spot {other:?}"),
            }
        }
        assert!(saw_none && saw_idx.iter().all(|b| *b), "vanilla and every candidate spot should be reachable across seeds");
    }

    #[test]
    fn crate_and_tree_spawn_attach_and_detach_work_cleanly() {
        let mut y: Byml = map();
        let mut crate_e: Entry = Entry { file: "Banc/DodongoCavern/DodongoCavern_Static.bcett.byml.zs".to_string(), ..sample(77, [15.0, 10.0, 15.0]) };
        crate_e.spots[0].container = Some("crate".to_string());
        let added: usize = apply1(&mut y, &crate_e, b"raw").unwrap();
        assert_eq!(added, 4);
        assert!(acts_of(&y).iter().any(|a| text(a, "Gyaml") == BOX_BIG));
        assert!(acts_of(&y).iter().any(|a| text(a, "Gyaml") == BOX_SMALL));
        assert!(acts_of(&y).iter().any(|a| text(a, "Gyaml") == DECOY));
        let gs: &Node = acts_of(&y).iter().find(|a| hash_of(a) == Some(77)).unwrap();
        assert_eq!(gs.get("Dynamic").and_then(|d| d.get(GS_POP)), Some(&Node::Bool(true)));
        let groups: &[Node] = y.root.get("AiGroups").unwrap().as_arr().unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(text(&groups[0], "Logic"), BOX_LOGIC);

        let mut move_out: Entry = Entry { file: "Banc/DodongoCavern/DodongoCavern_Static.bcett.byml.zs".to_string(), ..sample(77, [20.0, 12.0, 20.0]) };
        move_out.spots[0].container = None;
        apply1(&mut y, &move_out, b"raw").unwrap();
        assert!(y.root.get("AiGroups").unwrap().as_arr().unwrap().is_empty(), "detaching removes the container AiGroup");
        assert_eq!(acts_of(&y).iter().filter(|a| text(a, "Gyaml") == BOX_SMALL).count(), 0, "detaching removes Obj_BrokenBox_A_06");
        assert_eq!(acts_of(&y).iter().filter(|a| text(a, "Gyaml") == BOX_BIG).count(), 1, "old Obj_BrokenBox_A_01 stays empty");
        assert_eq!(acts_of(&y).iter().filter(|a| text(a, "Gyaml") == DECOY).count(), 1, "no second decoy added when detaching from container");

        let mut y2: Byml = map();
        y2.root.get_mut(ACTORS).unwrap().as_arr_mut().unwrap().push(actor(TREE_ACTOR, 555, [30.0, 10.0, 30.0], [0.0; 3]));
        let mut tree_attach: Entry = sample(77, [0.0; 3]);
        tree_attach.spots[0].container = Some("tree".to_string());
        tree_attach.spots[0].attach_hash = Some(555);
        apply1(&mut y2, &tree_attach, b"raw").unwrap();
        let gs2: &Node = acts_of(&y2).iter().find(|a| hash_of(a) == Some(77)).unwrap();
        assert_eq!(vec3(gs2, "Translate"), Some([30.0, 10.0 + TREE_DROP_Y, 30.0]));
        assert_eq!(gs2.get("Dynamic").and_then(|d| d.get(GS_WARP_ROT)), Some(&Node::F32(45.0)));
        assert_eq!(text(&y2.root.get("AiGroups").unwrap().as_arr().unwrap()[0], "Logic"), TREE_LOGIC);
    }

    #[test]
    fn invalid_attach_hash_is_refused() {
        let g: Ground = floor([0.0, 10.0, 0.0], 40.0);
        let gs: Node = actor(SKULL, 77, [5.0, 12.0, 5.0], [0.0; 3]);
        let acts: Vec<Node> = vec![gs.clone(), actor(BOX_BIG, 101, [10.0, 10.0, 10.0], [0.0; 3]), actor(TREE_ACTOR, 202, [15.0, 10.0, 15.0], [0.0; 3])];
        let s: Site = site(&g, &acts);
        let mut e: Entry = sample(77, [10.0, 10.0, 10.0]);
        e.spots[0].container = Some("crate".to_string());
        e.spots[0].attach_hash = Some(101);
        assert!(check_entry(&g, &s, &e, &acts, &[], &gs).is_ok());
        e.spots[0].attach_hash = Some(202);
        assert!(check_entry(&g, &s, &e, &acts, &[], &gs).is_err(), "tree hash is refused for crate");
        e.spots[0].attach_hash = Some(999);
        assert!(check_entry(&g, &s, &e, &acts, &[], &gs).is_err(), "missing hash is refused");
        e.spots[0].attach_hash = Some(101);
        let claimed: Node = Node::Map(vec![("References".to_string(), Node::Arr(vec![link_ref("Obj_BrokenBox_A_01_dc28", 101)]))]);
        assert!(check_entry(&g, &s, &e, &acts, &[claimed], &gs).is_err(), "already claimed crate is refused");
    }

    #[test]
    fn a_wall_skulltula_moved_into_a_container_leaves_no_web_behind() {
        for c in ["crate", "tree"] {
            let mut y: Byml = map();
            let a: &mut Vec<Node> = y.root.get_mut(ACTORS).unwrap().as_arr_mut().unwrap();
            a.push(actor(WEB, 90, [1.0, 2.1, 3.1], [FRAC_PI_2, 0.0, 0.0]));
            a.push(actor(WEB, 91, [30.0, 2.0, 3.0], [0.0; 3]));
            y.root.set("FarDeleteGroups", Node::Arr(vec![Node::Arr(vec![Node::U64(90), Node::U64(91)])]));
            let mut e: Entry = sample(77, [15.0, 10.0, 15.0]);
            e.spots[0].container = Some(c.to_string());
            apply1(&mut y, &e, b"raw").unwrap();
            let a: &[Node] = acts_of(&y);
            assert!(!a.iter().any(|n| hash_of(n) == Some(90)), "{c}: the web at the old wall spot is removed");
            assert!(a.iter().any(|n| hash_of(n) == Some(91)), "{c}: another Skulltula's web stays");
            assert_eq!(y.root.get("FarDeleteGroups"), Some(&Node::Arr(vec![Node::Arr(vec![Node::U64(91)])])), "{c}: the removed web leaves its groups");
        }
        let mut y: Byml = map();
        let mut e: Entry = sample(77, [15.0, 10.0, 15.0]);
        e.spots[0].container = Some("crate".to_string());
        apply1(&mut y, &e, b"raw").unwrap();
        y.root.get_mut(ACTORS).unwrap().as_arr_mut().unwrap().push(actor(WEB, 95, [15.0, 10.5, 15.0], [0.0; 3]));
        assert_eq!(drop_web(&mut y, [100.0; 3]), 0, "no web near, nothing dropped");
        let mut again: Entry = sample(77, [25.0, 10.0, 25.0]);
        again.spots[0].container = Some("tree".to_string());
        apply1(&mut y, &again, b"raw").unwrap();
        assert!(acts_of(&y).iter().any(|n| hash_of(n) == Some(95)), "a Skulltula already in a container had no wall web to clean up");
    }

    #[test]
    fn a_gimmick_skulltula_moved_to_a_wall_is_held_to_the_height_rule() {
        let mut e: Entry = sample(77, [8.0, 10.5, 8.0]);
        e.needs = vec!["tree".to_string()];
        assert_eq!(reach_needs(&e, &e.spots[0]), Some(vec!["none".to_string()]));
        e.needs = vec!["crate".to_string(), NIGHT.to_string()];
        assert_eq!(reach_needs(&e, &e.spots[0]), Some(vec![NIGHT.to_string()]));
        e.needs = vec!["tree".to_string(), "hookshot".to_string()];
        assert_eq!(reach_needs(&e, &e.spots[0]), Some(vec!["hookshot".to_string()]));
        let mut inside_box: Spot = e.spots[0].clone();
        inside_box.container = Some("crate".to_string());
        assert_eq!(reach_needs(&e, &inside_box), None, "a container spot needs no height check");
        let g: Ground = floor([0.0, 10.0, 0.0], 40.0);
        let from: [f32; 3] = [5.0, 10.0, 5.0];
        let high: [f32; 3] = [20.0, 10.0 + crate::difficulty::gs_reach::SWORD + 3.0, 20.0];
        let raw: Vec<String> = vec!["tree".to_string()];
        assert!(crate::difficulty::gs_reach::check(&g, "x", &raw, from, high).is_ok(), "the raw gimmick need slips past the height rule");
        let mut wall: Entry = sample(77, high);
        wall.needs = raw;
        let need: Vec<String> = reach_needs(&wall, &wall.spots[0]).unwrap();
        let err: String = crate::difficulty::gs_reach::check(&g, "x", &need, from, high).unwrap_err().to_string();
        assert!(err.contains("needs no tool to reach"), "{err}");
        assert!(crate::difficulty::gs_reach::check(&g, "x", &need, from, [20.0, 11.0, 20.0]).is_ok());
    }

    #[test]
    fn obstacles_near_an_attached_container_are_measured_from_the_container() {
        let g: Ground = floor([0.0, 10.0, 0.0], 40.0);
        let gs: Node = actor(SKULL, 77, [5.0, 12.0, 5.0], [0.0; 3]);
        let acts: Vec<Node> = vec![gs.clone(), actor(BOX_BIG, 101, [20.0, 10.0, 20.0], [0.0; 3])];
        let s: Site = site(&g, &acts);
        let spot_with = |needs: &str, kind: &str, at: [f32; 3]| -> Entry {
            let mut e: Entry = sample(77, [8.0, 10.5, 8.0]);
            e.needs = vec![needs.to_string()];
            e.spots[0].container = Some("crate".to_string());
            e.spots[0].attach_hash = Some(101);
            e.spots[0].obstacles = vec![Obstacle { kind: kind.to_string(), at, facing: 0.0 }];
            e
        };
        assert!(check_entry(&g, &s, &spot_with(BOMBABLE, "boulder", [20.5, 10.0, 20.0]), &acts, &[], &gs).is_ok(), "a block over the attached crate locks it");
        let open: String = check_entry(&g, &s, &spot_with(BOMBABLE, "boulder", [8.5, 10.0, 8.0]), &acts, &[], &gs).unwrap_err().to_string();
        assert!(open.contains("must sit inside its bombable block"), "{open}");
        let near: String = check_entry(&g, &s, &spot_with("none", "rock", [21.0, 10.0, 20.0]), &acts, &[], &gs).unwrap_err().to_string();
        assert!(near.contains("Skulltula's new spot"), "{near}");
        assert!(check_entry(&g, &s, &spot_with("none", "rock", [9.0, 10.0, 8.0]), &acts, &[], &gs).is_ok(), "the unused spot position does not count");
        let mut bare: Node = actor(BOX_BIG, 101, [20.0, 10.0, 20.0], [0.0; 3]);
        bare.remove("Translate");
        let err: String = check_entry(&g, &s, &spot_with("none", "rock", [9.0, 10.0, 8.0]), &[gs.clone(), bare], &[], &gs).unwrap_err().to_string();
        assert!(err.contains("has no position"), "{err}");
    }

    #[test]
    fn container_files_are_checked_including_their_logic_graph() {
        assert_eq!(logic_graph(BOX_LOGIC), "Logic/Gimmick_BoxBroken_Skulltula_ed23.logic.module.ainb");
        assert_eq!(logic_graph(TREE_LOGIC), "Logic/Gimmick_SwayingTree_Skulltula_Gold_00_8dca.logic.module.ainb");
        for (c, l) in [("crate", BOX_LOGIC), ("tree", TREE_LOGIC)] {
            let mut e: Entry = sample(77, [0.0; 3]);
            e.spots[0].container = Some(c.to_string());
            assert!(check_files(&e, &|_p: &str| -> Res<bool> { Ok(true) }).is_ok(), "{c}");
            let missing: String = logic_graph(l);
            let err: String = check_files(&e, &|p: &str| -> Res<bool> { Ok(p != missing) }).unwrap_err().to_string();
            assert!(err.contains("no logic graph") && err.contains(&missing), "{c}: {err}");
            let err: String = check_files(&e, &|p: &str| -> Res<bool> { Ok(!p.starts_with("Pack/")) }).unwrap_err().to_string();
            assert!(err.contains("no actor"), "{c}: {err}");
        }
        assert!(check_files(&sample(77, [0.0; 3]), &|_p: &str| -> Res<bool> { Ok(false) }).is_ok(), "a plain spot needs no container files");
    }

    #[test]
    fn the_container_logic_graphs_are_in_the_game_and_drop_web_keeps_bound_webs_valid() {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        assert!(rf.has(&logic_graph(BOX_LOGIC)).unwrap(), "{}", logic_graph(BOX_LOGIC));
        assert!(rf.has(&logic_graph(TREE_LOGIC)).unwrap(), "{}", logic_graph(TREE_LOGIC));
        let webs: Vec<Seen> = census(&mut rf, WEB).unwrap();
        assert!(!webs.is_empty());
        let mut files: Vec<&str> = webs.iter().map(|w| w.file.as_str()).collect();
        files.sort();
        files.dedup();
        for f in files {
            let mut y: Byml = rf.read_byml(f).unwrap();
            let ws: Vec<Seen> = webs.iter().filter(|w| w.file == f).cloned().collect();
            for w in &ws {
                drop_web(&mut y, w.at);
            }
            let live: Vec<u64> = acts_of(&y).iter().filter_map(hash_of).collect();
            for g in y.root.get("AiGroups").and_then(|a| a.as_arr()).unwrap_or(&[]) {
                for r in g.get("References").and_then(|a| a.as_arr()).unwrap_or(&[]) {
                    if let Some(Node::U64(h)) = r.get("Path")
                        && ws.iter().any(|w| w.hash == *h)
                    {
                        assert!(live.contains(h), "{f}: drop_web deleted AiGroup-bound web {h}");
                    }
                }
            }
        }
    }
}
