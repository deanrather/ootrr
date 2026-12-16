use std::collections::{BTreeMap as BM, BTreeSet as BS};
use std::f32::consts::{FRAC_PI_2, PI};

use crate::byml::{Byml, Node};
use crate::difficulty::ambush::{actor, euler, floats, fresh, text, vec3, wrap};
use crate::difficulty::extras::{room, ROOM};
use crate::difficulty::ground::{self, Ground};
use crate::difficulty::horde::{map_of, ROOM_BAND, ROOM_REACH};
use crate::error::{Error as E, Res};
use crate::flow_locations::dict_id;
use crate::json::{self, Json};
use crate::logic_json::Json as Lj;
use crate::placement::{banc_files, hash_of};
use crate::qol::Have;
use crate::romfs::Romfs;
use crate::staging::{Out, BANC_DICT};
use crate::zs;

pub const SETTING: &str = "moved_gold_skulltulas";
pub const NUM: u16 = 701;
pub const DATA: &str = include_str!("../../../../data/gs_positions.json");
pub const FORMAT: i64 = 2;
pub const SKULL: &str = "Enemy_Skulltula_Gold";
pub const DECOY: &str = "Enemy_Skullwalltula";
pub const NOCTURNAL: &str = "Enemy_Skulltula_Gold_Nocturnal";
pub const SEED: &str = "ootrr moved gold skulltulas";
pub const WALL_PITCH: f32 = FRAC_PI_2;
pub const ACTORS: &str = "Actors";
pub const GROUPS: [&str; 2] = ["FarDeleteGroups", "SimultaneousGroups"];
pub const LABEL: &str = "Randomize Gold Skulltula Locations";
pub const NOTE: &str = "Each area keeps its usual number of Gold Skulltulas, drawn for the seed from its vanilla spots and new spots in the same area. A moved Gold Skulltula keeps its token and its item, and the logic asks for what its new spot needs. A soil patch whose Gold Skulltula moved away gives a regular Skulltula when you drop bugs on it.";
pub const UNMET_NOTE: &str = "New Gold Skulltula spots that need a tool only by their height above the walkable floor, which is not yet seen in the game:";
pub const MOVED_NOTE: &str = "Gold Skulltulas moved this seed:";
pub const CLASSES: [&str; 17] = ["none", "night", "hookshot", "boomerang", "longshot", "ranged", "bombable", "hammer", "soil-and-bugs", "song", "scarecrow", "fire", "bean", "keys", "lens", "tree", "crate"];
pub const NEED_RULES: [(&str, &str); 15] = [
    ("night", "can_get_night_gs"),
    ("hookshot", "can_use(Hookshot)"),
    ("boomerang", "can_use(Boomerang)"),
    ("longshot", "can_use(Longshot)"),
    ("ranged", "can_use_projectile"),
    ("bombable", "can_blast_or_smash"),
    ("hammer", "can_use(Megaton_Hammer)"),
    ("soil-and-bugs", "can_plant_bugs"),
    ("song", "can_play(Song_of_Time)"),
    ("scarecrow", "can_use(Scarecrow)"),
    ("fire", "has_fire_source"),
    ("bean", "can_plant_bean"),
    ("lens", "can_use(Lens_of_Truth)"),
    ("tree", "can_bonk"),
    ("crate", "can_break_crate"),
];
pub const KEYS: &str = "keys";
pub const SOIL: &str = "soil-and-bugs";
pub const BOMBABLE: &str = "bombable";
pub const HAMMER: &str = "hammer";
pub const NIGHT: &str = "night";
pub const UNMET: [&str; 4] = ["hookshot", "boomerang", "longshot", "ranged"];
pub const WITH_GIMMICK: [&str; 2] = ["tree", "crate"];
pub const POOL_KEY: &str = "gs_pool";
pub const LOGIC_ONLY: [&str; 2] = ["needs", "rule"];
pub const GOLD_ONLY: [&str; 2] = ["Enemy_Skulltula_Gold", "Drop__"];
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
pub const NIGHT_PREFIX: &str = "Logic/Module/Gimmick_Nighttime_Skulltula_Gold_Appear";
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
pub struct Custom {
    pub id: String,
    pub area: String,
    pub label: String,
    pub file: String,
    pub region: String,
    pub spot: Spot,
    pub room: Option<i32>,
    pub nocturnal: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ruled {
    pub rule: String,
    pub classes: Vec<&'static str>,
}

pub type Rules = BM<String, Ruled>;

#[derive(Clone, Debug, PartialEq)]
pub struct Excluded {
    pub hash: u64,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pool {
    pub pool: Vec<Custom>,
    pub excluded: Vec<Excluded>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Vanilla {
    pub name: String,
    pub hash: u64,
    pub area: String,
    pub gimmick: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Swap {
    pub vanilla: Vanilla,
    pub custom: Custom,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub kept: Vec<Vanilla>,
    pub swaps: Vec<Swap>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Map {
    pub raw: Vec<u8>,
    pub y: Byml,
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

#[derive(Clone, Copy)]
enum Cand<'a> {
    Old(&'a Vanilla),
    New(&'a Custom),
}

pub fn actor_for(kind: &str) -> Option<&str> {
    match OBSTACLES.iter().find(|(k, _)| *k == kind) {
        Some((_, a)) => Some(a),
        None if LITERAL.iter().any(|p| kind.starts_with(p)) && kind.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') => Some(kind),
        None => None,
    }
}

pub fn active() -> bool {
    table().is_ok_and(|t| !t.pool.is_empty() || !t.excluded.is_empty())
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
    let at: [f32; 3] = triple(v.get("to"), "gold skulltula positions: a pool spot has no position")?;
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

fn word<'a>(v: &'a Json, k: &str, who: &str) -> Res<&'a str> {
    v.get(k).and_then(|x| x.as_str()).filter(|s| !s.is_empty()).ok_or_else(|| E::Msg(format!("gold skulltula positions: {who} has no {k}")))
}

fn custom(v: &Json) -> Res<Custom> {
    let id: String = word(v, "id", "a pool spot")?.to_string();
    let area: String = word(v, "area", &id)?.to_string();
    let label: String = word(v, "label", &id)?.to_string();
    let file: String = word(v, "file", &id)?.to_string();
    let region: String = word(v, "region", &id)?.to_string();
    if !file.starts_with("Banc/") || !file.ends_with(".bcett.byml.zs") {
        return Err(E::Msg(format!("gold skulltula positions: {id}: {file} is not a map file")));
    }
    if let Some(k) = LOGIC_ONLY.iter().find(|k| v.get(k).is_some()) {
        return Err(E::Msg(format!("gold skulltula positions: {id} has {k}, but gs_positions.json holds positions only: give its logic rule under {POOL_KEY} of region {region} in data/logic/World")));
    }
    let spot: Spot = parse_spot(v, &id)?;
    let room: Option<i32> = match v.get("room") {
        Some(r) => Some(r.as_i64().and_then(|x| i32::try_from(x).ok()).ok_or_else(|| E::Msg(format!("gold skulltula positions: {id} has a room that is not a whole number")))?),
        None => None,
    };
    let nocturnal: bool = match v.get("nocturnal") {
        Some(b) => b.as_bool().ok_or_else(|| E::Msg(format!("gold skulltula positions: {id} has a nocturnal that is not true or false")))?,
        None => false,
    };
    Ok(Custom { id, area, label, file, region, spot, room, nocturnal })
}

pub fn parse(t: &str) -> Res<Pool> {
    let j: Json = json::parse(t)?;
    if j.get("format").and_then(|v| v.as_i64()) != Some(FORMAT) {
        return Err(E::Format("gold skulltula positions: unsupported format"));
    }
    if j.get("note").and_then(|v| v.as_str()).is_none_or(|s| s.is_empty()) {
        return Err(E::Format("gold skulltula positions: no note"));
    }
    let mut out: Pool = Pool::default();
    for v in j.get("pool").and_then(|v| v.as_arr()).ok_or(E::Format("gold skulltula positions: no pool list"))? {
        let c: Custom = custom(v)?;
        if out.pool.iter().any(|x| x.id == c.id) {
            return Err(E::Msg(format!("gold skulltula positions: {} is listed twice", c.id)));
        }
        out.pool.push(c);
    }
    for v in j.get("excluded_vanilla").and_then(|v| v.as_arr()).ok_or(E::Format("gold skulltula positions: no excluded_vanilla list"))? {
        let hash: u64 = v.get("hash").and_then(|x| x.as_str()).and_then(|s| s.parse::<u64>().ok()).ok_or(E::Format("gold skulltula positions: an excluded vanilla spot has no numeric hash text"))?;
        let name: String = word(v, "name", "an excluded vanilla spot")?.to_string();
        if out.excluded.iter().any(|x| x.hash == hash) {
            return Err(E::Msg(format!("gold skulltula positions: {name} is excluded twice")));
        }
        out.excluded.push(Excluded { hash, name });
    }
    Ok(out)
}

pub fn table() -> Res<Pool> {
    parse(DATA)
}

pub fn area_of(name: &str) -> String {
    let cut: &str = if name.ends_with(" GS") { " " } else { " GS" };
    name.split(cut).next().unwrap_or(name).to_string()
}

pub fn vanilla() -> Res<Vec<Vanilla>> {
    Ok(crate::difficulty::gs_logic::table()?.into_iter().map(|r| Vanilla { area: area_of(&r.name), name: r.name, hash: r.hash, gimmick: r.gimmick }).collect())
}

pub fn quotas(rows: &[Vanilla]) -> BM<String, usize> {
    let mut out: BM<String, usize> = BM::new();
    for r in rows {
        *out.entry(r.area.clone()).or_insert(0) += 1;
    }
    out
}

pub fn check_pool(p: &Pool, rows: &[Vanilla]) -> Res<()> {
    let q: BM<String, usize> = quotas(rows);
    for c in &p.pool {
        if !q.contains_key(&c.area) {
            return Err(E::Msg(format!("gold skulltula positions: {} is in area {}, which has no vanilla Gold Skulltula", c.id, c.area)));
        }
    }
    for x in &p.excluded {
        match rows.iter().find(|r| r.hash == x.hash) {
            Some(r) if r.name == x.name => {}
            Some(r) => return Err(E::Msg(format!("gold skulltula positions: excluded hash {} is {}, not {}", x.hash, r.name, x.name))),
            None => return Err(E::Msg(format!("gold skulltula positions: excluded {} (hash {}) is not one of the 100 Gold Skulltulas", x.name, x.hash))),
        }
    }
    for (area, k) in &q {
        let olds: usize = rows.iter().filter(|r| r.area == *area && !p.excluded.iter().any(|x| x.hash == r.hash)).count();
        let news: usize = p.pool.iter().filter(|c| c.area == *area).count();
        if olds + news < *k {
            return Err(E::Msg(format!("gold skulltula positions: {area} needs {k} Gold Skulltula spots, but only {olds} vanilla and {news} pool spots are left")));
        }
    }
    Ok(())
}

fn fnv(parts: &[&[u8]]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for p in parts {
        for b in *p {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    h
}

fn split(s: &mut u64) -> u64 {
    *s = s.wrapping_add(0x9e3779b97f4a7c15);
    let mut z: u64 = *s;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}

pub fn plan_pool_with(p: &Pool, rows: &[Vanilla], seed: &str) -> Res<Plan> {
    check_pool(p, rows)?;
    let mut areas: BM<&str, Vec<&Vanilla>> = BM::new();
    for r in rows {
        areas.entry(r.area.as_str()).or_default().push(r);
    }
    let mut out: Plan = Plan::default();
    for (area, olds) in areas.iter_mut() {
        olds.sort_by_key(|v| v.hash);
        let quota: usize = olds.len();
        let mut news: Vec<&Custom> = p.pool.iter().filter(|c| c.area == *area).collect();
        news.sort_by(|a, b| a.id.cmp(&b.id));
        let mut cands: Vec<Cand> = olds.iter().copied().filter(|v| !p.excluded.iter().any(|x| x.hash == v.hash)).map(Cand::Old).collect();
        cands.extend(news.iter().copied().map(Cand::New));
        let sep: [u8; 1] = [0];
        let mut st: u64 = fnv(&[seed.as_bytes(), &sep, area.as_bytes()]);
        for i in (1..cands.len()).rev() {
            let j: usize = (split(&mut st) % (i as u64 + 1)) as usize;
            cands.swap(i, j);
        }
        let won: &[Cand] = cands.get(..quota).ok_or_else(|| E::Msg(format!("gold skulltula positions: {area} has too few spots")))?;
        let kept: Vec<&Vanilla> = won.iter().filter_map(|c| if let Cand::Old(v) = c { Some(*v) } else { None }).collect();
        let fresh_ones: Vec<&Custom> = won.iter().filter_map(|c| if let Cand::New(n) = c { Some(*n) } else { None }).collect();
        let gone: Vec<&Vanilla> = olds.iter().copied().filter(|v| !kept.iter().any(|k| k.hash == v.hash)).collect();
        if gone.len() != fresh_ones.len() {
            return Err(E::Msg(format!("gold skulltula positions: {area} pairs {} moved Gold Skulltulas with {} new spots", gone.len(), fresh_ones.len())));
        }
        out.kept.extend(kept.into_iter().cloned());
        for (v, c) in gone.into_iter().zip(fresh_ones) {
            out.swaps.push(Swap { vanilla: v.clone(), custom: c.clone() });
        }
    }
    Ok(out)
}

pub fn plan_pool(seed: &str) -> Res<Plan> {
    plan_pool_with(&table()?, &vanilla()?, seed)
}

pub fn need_rule(n: &str) -> Option<&'static str> {
    NEED_RULES.iter().find(|(k, _)| *k == n).map(|(_, r)| *r)
}

pub fn age_rule(file: &str) -> Option<&'static str> {
    let m: String = map_of(file)?;
    if m.contains("_Child") {
        Some("is_child")
    } else if m.contains("_Adult") {
        Some("is_adult")
    } else {
        None
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PoolRow {
    pub region: String,
    pub id: String,
    pub rule: String,
}

pub fn pool_rows(files: &[Lj]) -> Res<Vec<PoolRow>> {
    let mut out: Vec<PoolRow> = Vec::new();
    for f in files {
        let Some(regions) = f.as_arr() else {
            continue;
        };
        for reg in regions {
            let Some(pool) = reg.get(POOL_KEY) else {
                continue;
            };
            let region: &str = reg.get("region_name").and_then(|v| v.as_str()).unwrap_or("");
            let rows: &[(String, Lj)] = pool.as_obj().ok_or_else(|| E::Msg(format!("gold skulltula positions: {POOL_KEY} of region {region} in data/logic/World is not a table")))?;
            for (id, r) in rows {
                let rule: &str = r.as_str().ok_or_else(|| E::Msg(format!("gold skulltula positions: the {POOL_KEY} rule of {id} in region {region} is not text")))?;
                out.push(PoolRow { region: region.to_string(), id: id.clone(), rule: rule.to_string() });
            }
        }
    }
    Ok(out)
}

fn rule_in(rows: &[PoolRow], c: &Custom) -> Res<String> {
    let hits: Vec<&PoolRow> = rows.iter().filter(|r| r.id == c.id).collect();
    match hits.as_slice() {
        [r] if r.region == c.region => Ok(r.rule.clone()),
        [r] => Err(E::Msg(format!("gold skulltula positions: {} is in region {}, but its logic rule is under {POOL_KEY} of region {} in data/logic/World", c.id, c.region, r.region))),
        [] => Err(E::Msg(format!("gold skulltula positions: {} has no logic rule: add \"{}\": \"<rule>\" under {POOL_KEY} of region {} in data/logic/World", c.id, c.id, c.region))),
        _ => Err(E::Msg(format!("gold skulltula positions: {} has {} logic rules under {POOL_KEY} in data/logic/World instead of one", c.id, hits.len()))),
    }
}

pub fn pool_rule(files: &[Lj], c: &Custom) -> Res<String> {
    rule_in(&pool_rows(files)?, c)
}

pub fn ruled(c: &Custom, rule: &str) -> Res<Ruled> {
    let id: &str = &c.id;
    let classes: Vec<&'static str> = crate::difficulty::gs_logic::classes_of(rule).map_err(|e| E::Msg(format!("gold skulltula positions: the {POOL_KEY} rule of {id} ({rule}) can't be checked against its spot: {e}")))?;
    if classes.contains(&KEYS) {
        return Err(E::Msg(format!("gold skulltula positions: the {POOL_KEY} rule of {id} needs keys, which the logic can't ask of a new spot")));
    }
    if let Some(age) = age_rule(&c.file)
        && !crate::difficulty::gs_logic::every_way_has(rule, age)?
    {
        return Err(E::Msg(format!("gold skulltula positions: {id} is in a map for one age only, so its {POOL_KEY} rule must ask for {age} on every way ({rule})")));
    }
    for k in WITH_GIMMICK {
        let held: bool = c.spot.container.as_deref() == Some(k);
        if held != classes.contains(&k) {
            let helper: &str = need_rule(k).unwrap_or(k);
            return Err(E::Msg(format!("gold skulltula positions: the {POOL_KEY} rule of {id} must ask for {helper} exactly when its container is a {k} ({rule})")));
        }
    }
    if c.nocturnal != classes.contains(&NIGHT) {
        let helper: &str = need_rule(NIGHT).unwrap_or(NIGHT);
        return Err(E::Msg(format!("gold skulltula positions: {id} comes out only at night (nocturnal) exactly when its {POOL_KEY} rule asks for {helper} ({rule})")));
    }
    Ok(Ruled { rule: rule.to_string(), classes })
}

pub fn rules_in(files: &[Lj], p: &Pool) -> Res<Rules> {
    let rows: Vec<PoolRow> = pool_rows(files)?;
    let mut out: Rules = BM::new();
    for c in &p.pool {
        let rule: String = rule_in(&rows, c)?;
        out.insert(c.id.clone(), ruled(c, &rule)?);
    }
    Ok(out)
}

pub fn check_orphans(files: &[Lj], p: &Pool) -> Res<()> {
    for r in pool_rows(files)? {
        if !p.pool.iter().any(|c| c.id == r.id) {
            return Err(E::Msg(format!("gold skulltula positions: {POOL_KEY} of region {} in data/logic/World has a rule for {}, which is not a spot in gs_positions.json", r.region, r.id)));
        }
    }
    Ok(())
}

pub fn world_logic() -> Res<Vec<Lj>> {
    let mut out: Vec<Lj> = Vec::new();
    for t in crate::slice::world_files::all() {
        out.push(crate::logic_json::parse(t)?);
    }
    Ok(out)
}

pub fn rules(p: &Pool) -> Res<Rules> {
    rules_in(&world_logic()?, p)
}

fn region_is(fields: &[(String, Lj)], name: &str) -> bool {
    fields.iter().any(|(k, v)| k == "region_name" && v.as_str() == Some(name))
}

fn take_loc(files: &mut [Lj], name: &str) -> Res<()> {
    let mut n: usize = 0;
    for f in files.iter_mut() {
        let Lj::Arr(regions) = f else {
            continue;
        };
        for reg in regions.iter_mut() {
            let Lj::Obj(fields) = reg else {
                continue;
            };
            for (k, v) in fields.iter_mut() {
                if k != "locations" {
                    continue;
                }
                let Lj::Obj(rows) = v else {
                    continue;
                };
                let before: usize = rows.len();
                rows.retain(|(row, _)| row != name);
                n += before - rows.len();
            }
        }
    }
    match n {
        1 => Ok(()),
        _ => Err(E::Msg(format!("gold skulltula positions: {name} matched {n} logic locations instead of one"))),
    }
}

fn put_loc(files: &mut [Lj], region: &str, name: &str, rule: &str) -> Res<()> {
    let mut n: usize = 0;
    for f in files.iter_mut() {
        let Lj::Arr(regions) = f else {
            continue;
        };
        for reg in regions.iter_mut() {
            let Lj::Obj(fields) = reg else {
                continue;
            };
            if !region_is(fields, region) {
                continue;
            }
            n += 1;
            if !fields.iter().any(|(k, _)| k == "locations") {
                fields.push(("locations".to_string(), Lj::Obj(Vec::new())));
            }
            for (k, v) in fields.iter_mut() {
                if k != "locations" {
                    continue;
                }
                let Lj::Obj(rows) = v else {
                    return Err(E::Msg(format!("gold skulltula positions: the locations of {region} are not a table")));
                };
                rows.push((name.to_string(), Lj::Str(rule.to_string())));
            }
        }
    }
    match n {
        1 => Ok(()),
        _ => Err(E::Msg(format!("gold skulltula positions: region {region} matched {n} logic regions instead of one"))),
    }
}

pub fn patch_regions(files: &mut [Lj], swaps: &[Swap], over: &[(&str, &str)]) -> Res<usize> {
    for s in swaps {
        let own: String = ruled(&s.custom, &pool_rule(files, &s.custom)?)?.rule;
        let rule: String = if crate::slice::no_logic::wanted(over) {
            "True".to_string()
        } else if crate::gold_souls::wanted(over) {
            crate::slice::gold_rules::lock(&own)
        } else {
            own
        };
        take_loc(files, &s.vanilla.name)?;
        put_loc(files, &s.custom.region, &s.vanilla.name, &rule)?;
    }
    Ok(swaps.len())
}

pub fn patch_world(s: &mut crate::world::Spec, seed: &str, over: &[(&str, &str)]) -> Res<Plan> {
    let t: Pool = table()?;
    check_orphans(&s.regions, &t)?;
    rules_in(&s.regions, &t)?;
    let p: Plan = plan_pool_with(&t, &vanilla()?, seed)?;
    patch_regions(&mut s.regions, &p.swaps, over)?;
    Ok(p)
}

pub fn world_for(d: &crate::slice::data::Data, p: &crate::slice::support::Plan, over: &[(&str, &str)], lay: Option<&crate::shops::Layout>, priced: &[(String, i32)], seed: &str) -> Res<crate::world::World> {
    let mut s: crate::world::Spec = crate::slice::logic::world_spec(d, over, lay, priced)?;
    if p.difficulty.gs_move {
        patch_world(&mut s, seed, over)?;
    }
    crate::slice::logic::world_from(s)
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

pub fn unmet<'a>(classes: &[&'a str]) -> Vec<&'a str> {
    classes.iter().copied().filter(|n| UNMET.contains(n)).collect()
}

pub fn unmet_note(p: &Pool, r: &Rules) -> Option<String> {
    let mut rows: Vec<String> = Vec::new();
    for c in &p.pool {
        let tools: Vec<&str> = r.get(&c.id).map(|x| unmet(&x.classes)).unwrap_or_default();
        if !tools.is_empty() {
            rows.push(format!("{} ({})", c.label, tools.join(", ")));
        }
    }
    if rows.is_empty() {
        return None;
    }
    Some(format!("{UNMET_NOTE} {}.", rows.join(", ")))
}

pub fn notes() -> Vec<String> {
    let mut out: Vec<String> = vec![NOTE.to_string()];
    if let Some(n) = table().ok().and_then(|t| rules(&t).ok().and_then(|r| unmet_note(&t, &r))) {
        out.push(n);
    }
    out
}

pub fn seed_notes(p: &Plan) -> Vec<String> {
    if p.swaps.is_empty() {
        return Vec::new();
    }
    let rows: Vec<String> = p.swaps.iter().map(|s| format!("{} to {}", s.vanilla.name, s.custom.label)).collect();
    vec![format!("{MOVED_NOTE} {}.", rows.join(", "))]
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

fn is_nighttime_logic(logic: &str) -> bool {
    logic.starts_with(NIGHT_PREFIX)
}

fn group_has(g: &Node, h: u64) -> bool {
    g.get("References").and_then(|r| r.as_arr()).unwrap_or(&[]).iter().any(|r| r.get("Reference") == Some(&Node::U64(h)))
}

fn valid_attach_gyaml(container: &str, gyaml: &str) -> bool {
    match container {
        "crate" => gyaml.starts_with("Obj_BrokenBox_A_"),
        "tree" => gyaml.starts_with("Obj_Tree_"),
        _ => false,
    }
}

fn anchor_of(c: &Custom, acts: &[Node]) -> [f32; 3] {
    c.spot.attach_hash.and_then(|ah| acts.iter().find(|a| hash_of(a) == Some(ah))).and_then(|a| vec3(a, "Translate")).unwrap_or(c.spot.at)
}

pub fn room_for(s: &Site, c: &Custom, at: [f32; 3]) -> Res<Option<i32>> {
    let got: Option<i32> = room_at(&s.rooms, at);
    match (c.room, got) {
        (Some(w), Some(g)) if w != g => Err(E::Msg(format!("gold skulltula positions: {} belongs to dungeon room {w}, but its spot is in room {g}", c.id))),
        (Some(w), None) => Err(E::Msg(format!("gold skulltula positions: {} belongs to dungeon room {w}, but its spot is in no room", c.id))),
        (Some(w), Some(_)) => Ok(Some(w)),
        (None, None) if !s.rooms.is_empty() => Err(E::Msg(format!("gold skulltula positions: {} is in a map with dungeon rooms, but no room is near its spot: give it a room", c.id))),
        (None, g) => Ok(g),
    }
}

pub fn check_spot(g: &Ground, s: &Site, c: &Custom, classes: &[&str], acts: &[Node], groups: &[Node]) -> Res<()> {
    let spot: &Spot = &c.spot;
    let name: &str = &c.id;
    let anchor: [f32; 3] = if let Some(ah) = spot.attach_hash {
        let k: &str = spot.container.as_deref().ok_or_else(|| E::Msg(format!("gold skulltula positions: {name} sets attach_hash without container")))?;
        let Some(target) = acts.iter().find(|a| hash_of(a) == Some(ah)) else {
            return Err(E::Msg(format!("gold skulltula positions: {name} attaches to missing {k} actor {ah}")));
        };
        let gy: &str = target.get("Gyaml").and_then(|v| v.as_str()).unwrap_or("");
        if !valid_attach_gyaml(k, gy) {
            return Err(E::Msg(format!("gold skulltula positions: {name} attach_hash {ah} is {gy}, not a {k}")));
        }
        if groups.iter().any(|gr| group_has(gr, ah)) {
            return Err(E::Msg(format!("gold skulltula positions: {name} attach_hash {ah} is already bound to another AiGroup")));
        }
        vec3(target, "Translate").ok_or_else(|| E::Msg(format!("gold skulltula positions: {name} attaches to {k} actor {ah}, which has no position")))?
    } else if spot.container.is_some() {
        if !inside(s, spot.at) {
            return Err(E::Msg(format!("gold skulltula positions: the container spot of {name} is outside its map")));
        }
        if g.floor_near(spot.at[0], spot.at[1], spot.at[2], FLOOR_UP, FLOOR_DOWN).is_none() {
            return Err(E::Msg(format!("gold skulltula positions: the container spot of {name} is not on a floor")));
        }
        spot.at
    } else {
        if !inside(s, spot.at) {
            return Err(E::Msg(format!("gold skulltula positions: the spot of {name} is outside its map")));
        }
        if surface(g, spot.at).is_none() {
            return Err(E::Msg(format!("gold skulltula positions: the spot of {name} is not near a floor or a wall")));
        }
        spot.at
    };
    room_for(s, c, anchor)?;
    for (class, actor, what) in [(BOMBABLE, BOMB_ROCK, "bombable block"), (HAMMER, HAMMER_ROCK, "hammer rock")] {
        let locked: bool = classes.contains(&class);
        let here: Vec<&Obstacle> = rocks(spot, actor);
        if locked && here.is_empty() {
            return Err(E::Msg(format!("gold skulltula positions: the {POOL_KEY} rule of {name} needs {class} and it has no {what} at its spot")));
        }
        if !locked && !here.is_empty() {
            return Err(E::Msg(format!("gold skulltula positions: {name} has a {what}, but its {POOL_KEY} rule does not need {class}: the logic would not ask for it")));
        }
        if locked && !here.iter().any(|o| flat(o.at, anchor) <= LOCK_REACH) {
            return Err(E::Msg(format!("gold skulltula positions: {name} must sit inside its {what}, within {LOCK_REACH} m of the rock's centre: a rock standing in front of it in the open locks nothing")));
        }
    }
    for o in &spot.obstacles {
        if !inside(s, o.at) || g.floor_near(o.at[0], o.at[1], o.at[2], FLOOR_UP, FLOOR_DOWN).is_none() {
            return Err(E::Msg(format!("gold skulltula positions: an obstacle of {name} is not on a floor inside its map")));
        }
        if !locks(o) && flat(o.at, anchor) < APPROACH_GAP {
            return Err(E::Msg(format!("gold skulltula positions: an obstacle of {name} stands within {APPROACH_GAP} m of the Skulltula's new spot")));
        }
        if s.ways.iter().any(|w| flat(*w, o.at) < WAY_GAP) {
            return Err(E::Msg(format!("gold skulltula positions: an obstacle of {name} stands within {WAY_GAP} m of a door, a loading zone or an arrival point")));
        }
    }
    Ok(())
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

fn keep_dyn(a: &mut Node, keep: impl Fn(&str) -> bool) {
    let empty: bool = match a.get_mut("Dynamic") {
        Some(Node::Map(m)) => {
            m.retain(|(k, _)| keep(k));
            m.is_empty()
        }
        _ => false,
    };
    if empty {
        a.remove("Dynamic");
    }
}

fn rm_dyn(a: &mut Node, keys: &[&str]) {
    keep_dyn(a, |k| !keys.contains(&k));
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

fn detach_nighttime(y: &mut Byml, gs_hash: u64) {
    if let Some(groups) = y.root.get_mut("AiGroups").and_then(|a| a.as_arr_mut()) {
        groups.retain(|g| {
            let logic: &str = g.get("Logic").and_then(|v| v.as_str()).unwrap_or("");
            !(is_nighttime_logic(logic) && group_has(g, gs_hash))
        });
    }
}

fn actors_of(y: &Byml) -> &[Node] {
    y.root.get(ACTORS).and_then(|a| a.as_arr()).unwrap_or(&[])
}

fn groups_of(y: &Byml) -> Vec<Node> {
    y.root.get("AiGroups").and_then(|a| a.as_arr()).map(|a| a.to_vec()).unwrap_or_default()
}

pub fn bound(y: &Byml, h: u64) -> bool {
    groups_of(y).iter().any(|g| group_has(g, h)) || actors_of(y).iter().filter(|a| hash_of(a) != Some(h)).any(|a| a.get("Links").and_then(|x| x.as_arr()).unwrap_or(&[]).iter().any(|l| l.get("Src") == Some(&Node::U64(h)) || l.get("Dst") == Some(&Node::U64(h))))
}

fn swap_hash(n: &mut Node, k: &str, old: u64, new: u64) {
    if n.get(k) == Some(&Node::U64(old)) {
        n.set(k, Node::U64(new));
    }
}

pub fn rewire(y: &mut Byml, old: u64, new: u64) {
    for g in y.root.get_mut("AiGroups").and_then(|a| a.as_arr_mut()).map(|a| a.as_mut_slice()).unwrap_or(&mut []) {
        for r in g.get_mut("References").and_then(|a| a.as_arr_mut()).map(|a| a.as_mut_slice()).unwrap_or(&mut []) {
            swap_hash(r, "Reference", old, new);
        }
    }
    for a in y.root.get_mut(ACTORS).and_then(|a| a.as_arr_mut()).map(|a| a.as_mut_slice()).unwrap_or(&mut []) {
        for l in a.get_mut("Links").and_then(|x| x.as_arr_mut()).map(|a| a.as_mut_slice()).unwrap_or(&mut []) {
            swap_hash(l, "Src", old, new);
            swap_hash(l, "Dst", old, new);
        }
    }
    for k in GROUPS {
        for g in y.root.get_mut(k).and_then(|a| a.as_arr_mut()).map(|a| a.as_mut_slice()).unwrap_or(&mut []) {
            for h in g.as_arr_mut().map(|a| a.as_mut_slice()).unwrap_or(&mut []) {
                if *h == Node::U64(old) {
                    *h = Node::U64(new);
                }
            }
        }
    }
}

pub fn stand_in(y: &mut Byml, old: u64, file: &str, raw: &[u8]) -> Res<u64> {
    let groups: Vec<Node> = groups_of(y);
    let h: u64 = fresh_hash(actors_of(y), &groups, raw, &format!("{SEED} {old} {file} stand-in"));
    let list: &mut Vec<Node> = y.root.get_mut(ACTORS).and_then(|a| a.as_arr_mut()).ok_or(E::Format("gold skulltula positions: the map has no actor list"))?;
    let i: usize = list.iter().position(|a| hash_of(a) == Some(old)).ok_or(E::Format("gold skulltula positions: the Gold Skulltula to stand in for is gone"))?;
    let a: &mut Node = &mut list[i];
    a.set("Gyaml", Node::Str(DECOY.to_string()));
    a.set("Hash", Node::U64(h));
    if let Some(pl) = a.get_mut("Phive").and_then(|p| p.get_mut("Placement")) {
        pl.set("ID", Node::U64(h));
    }
    keep_dyn(a, |k| !GOLD_ONLY.iter().any(|p| k.starts_with(*p)));
    rewire(y, old, h);
    Ok(h)
}

pub fn remove_actor(y: &mut Byml, h: u64) {
    if let Some(acts) = y.root.get_mut(ACTORS).and_then(|a| a.as_arr_mut()) {
        acts.retain(|a| hash_of(a) != Some(h));
    }
    for k in GROUPS {
        for g in y.root.get_mut(k).and_then(|a| a.as_arr_mut()).map(|a| a.as_mut_slice()).unwrap_or(&mut []) {
            if let Some(hs) = g.as_arr_mut() {
                hs.retain(|x| *x != Node::U64(h));
            }
        }
    }
}

pub fn vacate(y: &mut Byml, v: &Vanilla, file: &str, raw: &[u8]) -> Res<Option<Node>> {
    let Some(i) = locate(y, v.hash) else {
        return Ok(None);
    };
    let node: Node = actors_of(y)[i].clone();
    if v.gimmick.as_deref() == Some(SOIL) {
        stand_in(y, v.hash, file, raw)?;
        return Ok(Some(node));
    }
    let held: bool = detach_container(y, v.hash);
    detach_nighttime(y, v.hash);
    if bound(y, v.hash) {
        stand_in(y, v.hash, file, raw)?;
        return Ok(Some(node));
    }
    if held || v.gimmick.as_deref().is_some_and(|g| WITH_GIMMICK.contains(&g)) {
        remove_actor(y, v.hash);
        return Ok(Some(node));
    }
    let at: [f32; 3] = vec3(&node, "Translate").ok_or(E::Format("gold skulltula positions: the Gold Skulltula has no position"))?;
    let rot: [f32; 3] = vec3(&node, "Rotate").unwrap_or([0.0; 3]);
    remove_actor(y, v.hash);
    drop_web(y, at);
    if decoy_here(file) {
        let groups: Vec<Node> = groups_of(y);
        let h: u64 = fresh_hash(actors_of(y), &groups, raw, &format!("{SEED} {} {file} decoy", v.hash));
        let d: Node = with_room(actor(DECOY, h, at, rot), room(&node));
        y.root.get_mut(ACTORS).and_then(|a| a.as_arr_mut()).ok_or(E::Format("gold skulltula positions: the map has no actor list"))?.push(d);
    }
    Ok(Some(node))
}

pub fn place(y: &mut Byml, mut node: Node, c: &Custom, raw: &[u8]) -> Res<usize> {
    let gs_hash: u64 = hash_of(&node).ok_or(E::Format("gold skulltula positions: the moving Gold Skulltula has no hash"))?;
    let spot: &Spot = &c.spot;
    let (rooms, anchor): (Vec<([f32; 3], i32)>, [f32; 3]) = (rooms_of(actors_of(y)), anchor_of(c, actors_of(y)));
    let own: Option<i32> = c.room.or_else(|| room_at(&rooms, anchor));
    rm_dyn(&mut node, &[GS_POP, GS_CHECK, GS_HIGHT, GS_SPEED, GS_WARP_ROT, NOCTURNAL, ROOM, crate::difficulty::enemy_presence::SOIL]);
    for k in ["Links", "Rails", crate::difficulty::enemy_presence::KEY] {
        node.remove(k);
    }
    if c.nocturnal {
        set_dyn(&mut node, NOCTURNAL, Node::Bool(true));
    }
    if let Some(r) = own {
        set_dyn(&mut node, ROOM, Node::I32(r));
    }
    let tag: String = format!("{SEED} {gs_hash} {}", c.file);
    let mut n: usize = 1;
    let mut new_group: Option<Node> = None;
    {
        let groups: Vec<Node> = groups_of(y);
        let acts: &mut Vec<Node> = y.root.get_mut(ACTORS).and_then(|a| a.as_arr_mut()).ok_or(E::Format("gold skulltula positions: the map has no actor list"))?;
        acts.push(node);
        let i: usize = acts.len() - 1;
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
                        let bh: u64 = fresh_hash(acts, &groups, raw, &format!("{tag} box01"));
                        let rot: [f32; 3] = euler(0.0, wrap(spot.facing.unwrap_or(0.0)));
                        acts.push(with_room(actor(BOX_BIG, bh, spot.at, rot), own));
                        n += 1;
                        (bh, spot.at, rot)
                    }
                };
                let b6h: u64 = fresh_hash(acts, &groups, raw, &format!("{tag} box06"));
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
                let gh: u64 = fresh_hash(acts, &groups, raw, &format!("{tag} boxgrp"));
                let mut g: Node = Node::Map(Vec::new());
                g.set("Hash", Node::U64(gh));
                g.set("Logic", Node::Str(BOX_LOGIC.to_string()));
                g.set("References", Node::Arr(vec![link_ref("Enemy_Skulltula_Gold_1316", gs_hash), link_ref("Obj_BrokenBox_A_06_0009", b6h), link_ref("Obj_BrokenBox_A_01_dc28", box01_hash)]));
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
                        let th: u64 = fresh_hash(acts, &groups, raw, &format!("{tag} tree"));
                        let rot: [f32; 3] = euler(0.0, wrap(spot.facing.unwrap_or(0.0)));
                        let mut tree: Node = with_room(actor(TREE_ACTOR, th, spot.at, rot), own);
                        set_dyn(&mut tree, "Drop__DropTable", Node::Str("None".to_string()));
                        acts.push(tree);
                        n += 1;
                        (th, spot.at)
                    }
                };
                let gs_at: [f32; 3] = [tree_at[0], tree_at[1] + TREE_DROP_Y, tree_at[2]];
                let gs_rot: [f32; 3] = [PI, spot.facing.unwrap_or(1.3962647), PI];
                acts[i].set("Translate", floats(gs_at));
                acts[i].set("Rotate", floats(gs_rot));
                set_dyn(&mut acts[i], GS_HIGHT, Node::F32(0.1));
                set_dyn(&mut acts[i], GS_SPEED, Node::F32(2.8));
                set_dyn(&mut acts[i], GS_CHECK, Node::Bool(true));
                set_dyn(&mut acts[i], GS_POP, Node::Bool(true));
                set_dyn(&mut acts[i], GS_WARP_ROT, Node::F32(45.0));
                let gh: u64 = fresh_hash(acts, &groups, raw, &format!("{tag} treegrp"));
                let mut g: Node = Node::Map(Vec::new());
                g.set("Hash", Node::U64(gh));
                g.set("Logic", Node::Str(TREE_LOGIC.to_string()));
                g.set("References", Node::Arr(vec![link_ref("Enemy_Skulltula_Gold_c079", gs_hash), link_ref("Obj_Tree_A_01_b0e7", tree_hash)]));
                new_group = Some(g);
            }
            _ => {
                let was_rot: [f32; 3] = vec3(&acts[i], "Rotate").unwrap_or([0.0; 3]);
                let new_rot: [f32; 3] = match (spot.rot, spot.facing) {
                    (Some(r), _) => r,
                    (None, Some(f)) => wall_rot(f),
                    (None, None) => was_rot,
                };
                acts[i].set("Translate", floats(spot.at));
                acts[i].set("Rotate", floats(new_rot));
            }
        }
        for (k, o) in spot.obstacles.iter().enumerate() {
            let name: &str = actor_for(&o.kind).ok_or_else(|| E::Msg(format!("gold skulltula positions: unknown obstacle kind {}", o.kind)))?;
            let r: Option<i32> = own.and_then(|own| room_at(&rooms, o.at).or(Some(own)));
            let h: u64 = fresh_hash(acts, &groups, raw, &format!("{tag} {k}"));
            let mut a: Node = with_room(actor(name, h, o.at, euler(0.0, wrap(o.facing))), r);
            a.set(BAKEABLE, Node::Bool(true));
            acts.push(a);
            n += 1;
        }
    }
    if let Some(g) = new_group {
        insert_group(y, g)?;
    }
    Ok(n)
}

pub fn move_all(maps: &mut BM<String, Map>, swaps: &[Swap], homes: &BM<u64, Vec<String>>) -> Res<BS<String>> {
    let mut changed: BS<String> = BS::new();
    for s in swaps {
        let fs: &[String] = homes.get(&s.vanilla.hash).map(|v| v.as_slice()).unwrap_or(&[]);
        let mut moving: Option<Node> = None;
        for f in fs {
            let m: &mut Map = maps.get_mut(f).ok_or_else(|| E::Msg(format!("gold skulltula positions: {f} is not loaded")))?;
            if let Some(n) = vacate(&mut m.y, &s.vanilla, f, &m.raw)? {
                if moving.is_none() {
                    moving = Some(n);
                }
                changed.insert(f.clone());
            }
        }
        let node: Node = moving.ok_or_else(|| E::Msg(format!("gold skulltula positions: {} (actor {}) is not a Gold Skulltula in the game files, the game files differ", s.vanilla.name, s.vanilla.hash)))?;
        let m: &mut Map = maps.get_mut(&s.custom.file).ok_or_else(|| E::Msg(format!("gold skulltula positions: {} is not loaded", s.custom.file)))?;
        place(&mut m.y, node, &s.custom, &m.raw)?;
        changed.insert(s.custom.file.clone());
    }
    Ok(changed)
}

pub fn logic_graph(logic: &str) -> String {
    format!("Logic/{}b", logic.rsplit('/').next().unwrap_or(logic))
}

pub fn reach_needs(c: &Custom, classes: &[&str]) -> Option<Vec<String>> {
    if c.spot.container.is_some() {
        return None;
    }
    let out: Vec<String> = classes.iter().copied().filter(|n| !WITH_GIMMICK.contains(n) && *n != CLASSES[0]).map(|n| n.to_string()).collect();
    if out.is_empty() { Some(vec![CLASSES[0].to_string()]) } else { Some(out) }
}

pub fn check_files(c: &Custom, present: &dyn Fn(&str) -> Res<bool>) -> Res<()> {
    let s: &Spot = &c.spot;
    let (actors, logic): (&[&str], Option<&str>) = match s.container.as_deref() {
        Some("crate") => (&[BOX_BIG, BOX_SMALL], Some(BOX_LOGIC)),
        Some("tree") => (&[TREE_ACTOR], Some(TREE_LOGIC)),
        _ => (&[], None),
    };
    let k: &str = s.container.as_deref().unwrap_or("");
    for name in actors {
        if !present(&pack_of(name))? {
            return Err(E::Msg(format!("gold skulltula positions: the game has no actor {name} for the {k} of {}", c.id)));
        }
    }
    if let Some(l) = logic {
        let p: String = logic_graph(l);
        if !present(&p)? {
            return Err(E::Msg(format!("gold skulltula positions: the game has no logic graph {p} for the {k} of {}", c.id)));
        }
    }
    for o in &s.obstacles {
        let name: &str = actor_for(&o.kind).ok_or_else(|| E::Msg(format!("gold skulltula positions: unknown obstacle kind {}", o.kind)))?;
        if !present(&pack_of(name))? {
            return Err(E::Msg(format!("gold skulltula positions: the game has no actor {name} for the obstacle of {}", c.id)));
        }
    }
    Ok(())
}

pub fn holds(raw: &[u8], h: u64) -> bool {
    let (le, be): ([u8; 8], [u8; 8]) = (h.to_le_bytes(), h.to_be_bytes());
    raw.windows(8).any(|w| w == le || w == be)
}

fn read_z(rf: &mut Romfs, have: Have, f: &str) -> Res<Vec<u8>> {
    match have(f) {
        Some(b) => Ok(b),
        None => rf.read(f),
    }
}

pub fn homes_of(rf: &mut Romfs, have: Have, hashes: &[u64]) -> Res<BM<u64, Vec<String>>> {
    let mut out: BM<u64, Vec<String>> = BM::new();
    if hashes.is_empty() {
        return Ok(out);
    }
    for f in banc_files(rf)? {
        let z: Vec<u8> = read_z(rf, have, &f)?;
        let raw: Vec<u8> = rf.zs.decompress(&z)?;
        let hits: Vec<u64> = hashes.iter().copied().filter(|h| holds(&raw, *h)).collect();
        if hits.is_empty() {
            continue;
        }
        let y: Byml = Byml::parse(&raw)?;
        for h in hits {
            if locate(&y, h).is_some() {
                out.entry(h).or_default().push(f.clone());
            }
        }
    }
    Ok(out)
}

pub fn stage_for(rf: &mut Romfs, have: Have, seed: &str, notes: &mut Vec<String>) -> Res<Vec<Out>> {
    let p: Pool = table()?;
    check_orphans(&world_logic()?, &p)?;
    let plan: Plan = plan_pool_with(&p, &vanilla()?, seed)?;
    let outs: Vec<Out> = stage_with(rf, have, &p, &plan)?;
    notes.extend(seed_notes(&plan));
    Ok(outs)
}

pub fn stage(rf: &mut Romfs, have: Have, seed: &str) -> Res<Vec<Out>> {
    stage_for(rf, have, seed, &mut Vec::new())
}

pub fn stage_with(rf: &mut Romfs, have: Have, p: &Pool, plan: &Plan) -> Res<Vec<Out>> {
    let ruled_pool: Rules = rules(p)?;
    {
        let held: &Romfs = rf;
        let present = |x: &str| -> Res<bool> { Ok(have(x).is_some() || held.has(x)?) };
        for c in &p.pool {
            check_files(c, &present)?;
        }
    }
    let wanted: Vec<u64> = plan.swaps.iter().map(|s| s.vanilla.hash).collect();
    let homes: BM<u64, Vec<String>> = homes_of(rf, have, &wanted)?;
    for s in &plan.swaps {
        if !homes.contains_key(&s.vanilla.hash) {
            return Err(E::Msg(format!("gold skulltula positions: {} (actor {}) is not a Gold Skulltula in the game files, the game files differ", s.vanilla.name, s.vanilla.hash)));
        }
    }
    let mut files: BS<String> = p.pool.iter().map(|c| c.file.clone()).collect();
    files.extend(homes.values().flatten().cloned());
    let mut maps: BM<String, Map> = BM::new();
    let mut dicts: BM<String, u32> = BM::new();
    for f in &files {
        let z: Vec<u8> = read_z(rf, have, f)?;
        dicts.insert(f.clone(), dict_id(&z).unwrap_or(BANC_DICT));
        let raw: Vec<u8> = rf.zs.decompress(&z)?;
        let y: Byml = Byml::parse(&raw)?;
        maps.insert(f.clone(), Map { raw, y });
    }
    let mut grounds: BM<String, Ground> = BM::new();
    for c in &p.pool {
        let m: &Map = maps.get(&c.file).ok_or_else(|| E::Msg(format!("gold skulltula positions: {} is not loaded", c.file)))?;
        let map: String = map_of(&c.file).ok_or_else(|| E::Msg(format!("gold skulltula positions: {} names no map", c.file)))?;
        if !grounds.contains_key(&map) {
            let g: Ground = ground::load(rf, &map)?.ok_or_else(|| E::Msg(format!("gold skulltula positions: {map} has no navmesh in the game files, so its new spots can't be checked")))?;
            grounds.insert(map.clone(), g);
        }
        let g: &Ground = grounds.get(&map).ok_or_else(|| E::Msg(format!("gold skulltula positions: {map} has no navmesh")))?;
        let acts: &[Node] = actors_of(&m.y);
        let s: Site = site(g, acts);
        let r: &Ruled = ruled_pool.get(&c.id).ok_or_else(|| E::Msg(format!("gold skulltula positions: {} has no logic rule", c.id)))?;
        check_spot(g, &s, c, &r.classes, acts, &groups_of(&m.y))?;
        if let Some(needs) = reach_needs(c, &r.classes) {
            crate::difficulty::gs_reach::check(g, &c.label, &needs, c.spot.at, c.spot.at)?;
        }
    }
    let changed: BS<String> = move_all(&mut maps, &plan.swaps, &homes)?;
    let mut outs: Vec<Out> = Vec::new();
    for f in changed {
        let m: &Map = maps.get(&f).ok_or_else(|| E::Msg(format!("gold skulltula positions: {f} is not loaded")))?;
        let bytes: Vec<u8> = m.y.write()?;
        let dict: u32 = dicts.get(&f).copied().unwrap_or(BANC_DICT);
        outs.push(Out { path: f.clone(), old: m.raw.len(), new: bytes.len(), z: zs::compress_raw(&bytes, Some(dict))? });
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

    const DC: &str = "Banc/DodongoCavern/DodongoCavern_Static.bcett.byml.zs";
    const KF: &str = "Banc/KokiriForest/KokiriForest_Child_Static.bcett.byml.zs";
    const KAK: &str = "Banc/KakarikoVillage/KakarikoVillage_Child_Static.bcett.byml.zs";
    const HF: &str = "Banc/HyruleField/HyruleField_Child_Static.bcett.byml.zs";
    const RAW: &[u8] = b"raw";

    fn game() -> Option<Romfs> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from)?;
        Romfs::open(&p).ok()
    }

    fn none(_p: &str) -> Option<Vec<u8>> {
        None
    }

    fn spot(at: [f32; 3]) -> Spot {
        Spot { at, facing: Some(0.0), rot: None, surface: None, container: None, attach_hash: None, obstacles: Vec::new() }
    }

    fn new_spot(id: &str, area: &str, file: &str, at: [f32; 3]) -> Custom {
        Custom { id: id.to_string(), area: area.to_string(), label: format!("{id} label"), file: file.to_string(), region: "Test Region".to_string(), spot: spot(at), room: None, nocturnal: false }
    }

    const NONE: [&str; 1] = ["none"];

    fn add_pool_rule(files: &mut [Lj], region: &str, id: &str, rule: &str) {
        let mut n: usize = 0;
        for f in files.iter_mut() {
            let Lj::Arr(regions) = f else {
                continue;
            };
            for reg in regions.iter_mut() {
                let Lj::Obj(fields) = reg else {
                    continue;
                };
                if !region_is(fields, region) {
                    continue;
                }
                if !fields.iter().any(|(k, _)| k == POOL_KEY) {
                    fields.push((POOL_KEY.to_string(), Lj::Obj(Vec::new())));
                }
                for (k, v) in fields.iter_mut() {
                    if let (true, Lj::Obj(rows)) = (k == POOL_KEY, v) {
                        rows.push((id.to_string(), Lj::Str(rule.to_string())));
                        n += 1;
                    }
                }
            }
        }
        assert_eq!(n, 1, "{region}");
    }

    fn drop_pools(files: &mut [Lj]) -> usize {
        let mut n: usize = 0;
        for f in files.iter_mut() {
            let Lj::Arr(regions) = f else {
                continue;
            };
            for reg in regions.iter_mut() {
                if let Lj::Obj(fields) = reg {
                    let before: usize = fields.len();
                    fields.retain(|(k, _)| k != POOL_KEY);
                    n += before - fields.len();
                }
            }
        }
        n
    }

    fn old(hash: u64, gimmick: Option<&str>) -> Vanilla {
        Vanilla { name: "Test GS".to_string(), hash, area: "Test".to_string(), gimmick: gimmick.map(|g| g.to_string()) }
    }

    fn pool_of(pool: Vec<Custom>, excluded: Vec<Excluded>) -> Pool {
        Pool { pool, excluded }
    }

    fn byml(list: Vec<Node>) -> Byml {
        let mut root: Node = Node::Map(Vec::new());
        root.set(ACTORS, Node::Arr(list));
        Byml { root, version: 7, big: false }
    }

    fn map() -> Byml {
        let mut gs: Node = actor(SKULL, 77, [1.0, 2.0, 3.0], [FRAC_PI_2, 0.0, 0.0]);
        gs.set("Dynamic", Node::Map(vec![(crate::pots::DROP.to_string(), Node::Str("Obj_Heart".to_string()))]));
        byml(vec![gs, actor("Enemy_Keese", 88, [9.0, 9.0, 9.0], [0.0; 3])])
    }

    fn acts(y: &Byml) -> &[Node] {
        y.root.get(ACTORS).unwrap().as_arr().unwrap()
    }

    fn acts_mut(y: &mut Byml) -> &mut Vec<Node> {
        y.root.get_mut(ACTORS).unwrap().as_arr_mut().unwrap()
    }

    fn by_hash(y: &Byml, h: u64) -> Option<&Node> {
        acts(y).iter().find(|a| hash_of(a) == Some(h))
    }

    fn by_kind<'a>(y: &'a Byml, g: &str) -> Vec<&'a Node> {
        acts(y).iter().filter(|a| text(a, "Gyaml") == g).collect()
    }

    fn drop_of(a: &Node) -> Option<&str> {
        a.get("Dynamic").and_then(|d| d.get(crate::pots::DROP)).and_then(|v| v.as_str())
    }

    fn dyn_keys(a: &Node) -> Vec<String> {
        match a.get("Dynamic") {
            Some(Node::Map(m)) => m.iter().map(|(k, _)| k.clone()).collect(),
            _ => Vec::new(),
        }
    }

    fn link_of(src: u64, dst: u64) -> Node {
        let mut l: Node = Node::Map(Vec::new());
        l.set("Dst", Node::U64(dst));
        l.set("Gyaml", Node::Str("BasicSignal".to_string()));
        l.set("Src", Node::U64(src));
        l
    }

    fn group(h: u64, logic: &str, refs: &[u64]) -> Node {
        let mut g: Node = Node::Map(Vec::new());
        g.set("Hash", Node::U64(h));
        g.set("Logic", Node::Str(logic.to_string()));
        g.set("References", Node::Arr(refs.iter().map(|r| link_ref(&format!("Ref_{r}"), *r)).collect()));
        g
    }

    fn refs_of(y: &Byml) -> Vec<u64> {
        let mut out: Vec<u64> = Vec::new();
        for g in groups_of(y) {
            for r in g.get("References").and_then(|x| x.as_arr()).unwrap_or(&[]) {
                if let Some(Node::U64(h)) = r.get("Reference") {
                    out.push(*h);
                }
            }
        }
        out
    }

    fn shift(y: &mut Byml, file: &str, v: &Vanilla, c: &Custom) -> usize {
        let n: Node = vacate(y, v, file, RAW).unwrap().unwrap();
        place(y, n, c, RAW).unwrap()
    }

    fn roomed(g: &str, h: u64, at: [f32; 3], r: i32) -> Node {
        with_room(actor(g, h, at, [0.0; 3]), Some(r))
    }

    fn floor(at: [f32; 3], s: f32) -> Ground {
        let verts: Vec<[f32; 3]> = vec![at, [at[0] + s, at[1], at[2]], [at[0] + s, at[1], at[2] + s], [at[0], at[1], at[2] + s]];
        Ground::build(&[ground::Mesh { verts, faces: vec![vec![0, 1, 2, 3]], open: vec![vec![true; 4]], next: vec![vec![-1; 4]] }])
    }

    const ONE: &str = r#"{"format":2,"note":"n","pool":[{"id":"a","area":"KF","label":"A spot","file":"Banc/A/A_Static.bcett.byml.zs","region":"Kokiri Forest","to":[1,2,3]}],"excluded_vanilla":[]}"#;

    #[test]
    fn the_setting_takes_a_fork_number() {
        assert!(NUM >= 700);
    }

    #[test]
    fn the_shipped_pool_parses_and_the_setting_is_off_by_default() {
        let t: Pool = table().unwrap();
        assert!(t.pool.len() >= 2);
        assert!(t.excluded.is_empty());
        check_pool(&t, &vanilla().unwrap()).unwrap();
        let dc: &Custom = t.pool.iter().find(|c| c.id == "dc-back-room-boulder").unwrap();
        let r: Rules = rules(&t).unwrap();
        check_orphans(&world_logic().unwrap(), &t).unwrap();
        assert_eq!((dc.area.as_str(), dc.region.as_str(), dc.file.as_str()), ("Dodongos Cavern", "Dodongos Cavern Mouth", DC));
        assert_eq!(r[&dc.id], Ruled { rule: "can_blast_or_smash".to_string(), classes: vec![BOMBABLE] });
        assert_eq!(rocks(&dc.spot, BOMB_ROCK).len(), 1);
        assert!(flat(rocks(&dc.spot, BOMB_ROCK)[0].at, dc.spot.at) <= LOCK_REACH);
        let kf: &Custom = t.pool.iter().find(|c| c.id == "kf-know-it-all-house-ground").unwrap();
        assert_eq!((kf.area.as_str(), kf.region.as_str(), kf.file.as_str()), ("KF", "Kokiri Forest", KF));
        assert_eq!(r[&kf.id], Ruled { rule: "is_child and can_get_night_gs".to_string(), classes: vec![NIGHT] });
        assert!(kf.nocturnal && !dc.nocturnal);
        assert!(active());
        let has_unmet: bool = r.values().any(|v| v.classes.iter().any(|c| UNMET.contains(c)));
        assert_eq!(unmet_note(&t, &r).is_some(), has_unmet);
        assert_eq!(notes().first().map(String::as_str), Some(NOTE));
        assert_eq!(notes().len(), if has_unmet { 2 } else { 1 });
        assert!(!crate::difficulty::Opts::default().gs_move);
        let mut bad: Vec<String> = Vec::new();
        let o: crate::difficulty::Opts = crate::difficulty::read(&crate::settings::Settings::default(), &mut bad);
        assert!(bad.is_empty() && !o.gs_move && !o.any());
        let on: crate::difficulty::Opts = crate::difficulty::Opts { gs_move: true, ..crate::difficulty::Opts::default() };
        assert_eq!(on.notes(), notes());
        assert_eq!(LABEL, "Randomize Gold Skulltula Locations");
    }

    #[test]
    fn bad_pools_are_refused() {
        let t: Pool = parse(ONE).unwrap();
        assert_eq!(t.pool.len(), 1);
        assert_eq!(t.pool[0].spot.at, [1.0, 2.0, 3.0]);
        assert_eq!((t.pool[0].room, t.pool[0].nocturnal), (None, false));
        assert!(parse(&ONE.replace(r#""format":2"#, r#""format":1"#)).is_err(), "format 1 is retired");
        assert!(parse(&ONE.replace(r#""note":"n","#, "")).is_err());
        assert!(parse(&ONE.replace(r#""note":"n""#, r#""note":"""#)).is_err());
        assert!(parse(&ONE.replace(r#","excluded_vanilla":[]"#, "")).is_err());
        assert!(parse(r#"{"format":2,"note":"n","excluded_vanilla":[]}"#).is_err());
        let two: String = ONE.replace("]}],", r#"]},{"id":"a","area":"KF","label":"B","file":"Banc/A/A_Static.bcett.byml.zs","region":"R","to":[1,2,3]}],"#);
        assert!(parse(&two).unwrap_err().to_string().contains("listed twice"));
        assert!(parse(&ONE.replace("Banc/A/A_Static.bcett.byml.zs", "Pack/x")).is_err());
        assert!(parse(&ONE.replace("[1,2,3]", "[1,2]")).is_err());
        for k in ["label", "region", "area", "id"] {
            let cut: String = ONE.replace(&format!(r#""{k}":"#), r#""gone":"#);
            assert!(parse(&cut).is_err(), "{k}");
        }
        for k in LOGIC_ONLY {
            let e: String = parse(&ONE.replace(r#""to""#, &format!(r#""{k}":["night"],"to""#))).unwrap_err().to_string();
            assert!(e.contains("positions only") && e.contains(POOL_KEY), "{k}: {e}");
        }
        assert!(parse(&ONE.replace(r#""to""#, r#""nocturnal":true,"to""#)).unwrap().pool[0].nocturnal);
        assert!(parse(&ONE.replace(r#""to""#, r#""nocturnal":"yes","to""#)).is_err());
        assert_eq!(parse(&ONE.replace(r#""to""#, r#""container":"crate","to""#)).unwrap().pool[0].spot.container.as_deref(), Some("crate"));
        assert!(parse(&ONE.replace(r#""to""#, r#""container":"barrel","to""#)).is_err());
        assert!(parse(&ONE.replace(r#""to""#, r#""attach_hash":"5","to""#)).unwrap_err().to_string().contains("without container"));
        assert!(parse(&ONE.replace(r#""to""#, r#""obstacles":[{"kind":"lava","at":[0,0,0]}],"to""#)).is_err());
        assert!(parse(&ONE.replace(r#""to""#, r#""obstacles":[{"kind":"boulder","at":[0,0,0]}],"to""#)).is_ok());
        assert!(parse(&ONE.replace(r#""to""#, r#""room":"x","to""#)).is_err());
        assert_eq!(parse(&ONE.replace(r#""to""#, r#""room":3,"to""#)).unwrap().pool[0].room, Some(3));
        let ex: Pool = parse(&ONE.replace(r#""excluded_vanilla":[]"#, r#""excluded_vanilla":[{"hash":"9","name":"KF GS X"}]"#)).unwrap();
        assert_eq!(ex.excluded, vec![Excluded { hash: 9, name: "KF GS X".to_string() }]);
        assert!(parse(&ONE.replace(r#""excluded_vanilla":[]"#, r#""excluded_vanilla":[{"hash":"x","name":"KF GS X"}]"#)).is_err());
        assert!(parse(&ONE.replace(r#""excluded_vanilla":[]"#, r#""excluded_vanilla":[{"hash":"9","name":"A"},{"hash":"9","name":"B"}]"#)).unwrap_err().to_string().contains("excluded twice"));
    }

    #[test]
    fn areas_and_their_quotas_come_from_the_class_table() {
        assert_eq!(area_of("OGC GS"), "OGC");
        assert_eq!(area_of("LLR Tower Vines GS"), "LLR");
        assert_eq!(area_of("Bottom of the Well GS East Inner Room"), "Bottom of the Well");
        assert_eq!(area_of("KF GS Know It All House"), "KF");
        let rows: Vec<Vanilla> = vanilla().unwrap();
        assert_eq!(rows.len(), 100);
        let want: BM<String, usize> = [
            ("KF", 3), ("LW", 3), ("SFM", 1), ("HF", 3), ("LLR", 3), ("Market", 1), ("HC", 2), ("OGC", 1), ("Kak", 6), ("Graveyard", 2), ("DMT", 4),
            ("GC", 2), ("DMC", 2), ("ZR", 4), ("ZD", 1), ("ZF", 3), ("LH", 5), ("GV", 4), ("GF", 2), ("Wasteland", 1), ("Colossus", 3),
            ("Deku Tree", 4), ("Dodongos Cavern", 5), ("Jabu Jabus Belly", 4), ("Forest Temple", 5), ("Fire Temple", 5), ("Water Temple", 5),
            ("Shadow Temple", 5), ("Spirit Temple", 5), ("Bottom of the Well", 3), ("Ice Cavern", 3),
        ]
        .into_iter()
        .map(|(a, n)| (a.to_string(), n))
        .collect();
        let got: BM<String, usize> = quotas(&rows);
        assert_eq!(got.len(), 31);
        assert_eq!(got.values().sum::<usize>(), 100);
        assert_eq!(got, want);
        let soil: Vec<&Vanilla> = rows.iter().filter(|r| r.gimmick.as_deref() == Some(SOIL)).collect();
        assert_eq!(soil.len(), 10, "{:?}", soil.iter().map(|r| &r.name).collect::<Vec<&String>>());
        let schema: Json = json::parse(include_str!("../../../../data/schemas/gs_positions.schema.json")).unwrap();
        let listed: Vec<&str> = schema.get("properties").and_then(|p| p.get("pool")).and_then(|p| p.get("items")).and_then(|p| p.get("properties")).and_then(|p| p.get("area")).and_then(|p| p.get("enum")).and_then(|e| e.as_arr()).unwrap().iter().filter_map(|x| x.as_str()).collect();
        assert_eq!(listed.iter().map(|s| s.to_string()).collect::<BS<String>>(), want.keys().cloned().collect::<BS<String>>(), "the schema names the same 31 areas");
    }

    #[test]
    fn each_area_draws_exactly_its_quota_with_its_vanilla_spots_in_the_draw() {
        let rows: Vec<Vanilla> = vanilla().unwrap();
        let q: BM<String, usize> = quotas(&rows);
        let p: Pool = pool_of(vec![new_spot("kf-1", "KF", KF, [1.0; 3]), new_spot("kf-2", "KF", KF, [2.0; 3]), new_spot("kak-1", "Kak", KAK, [3.0; 3])], Vec::new());
        let mut won: BS<String> = BS::new();
        let mut plans: BS<String> = BS::new();
        for k in 0..300u32 {
            let s: String = format!("seed-{k}");
            let plan: Plan = plan_pool_with(&p, &rows, &s).unwrap();
            assert_eq!(plan, plan_pool_with(&p, &rows, &s).unwrap(), "the same seed draws the same");
            for (area, n) in &q {
                let kept: usize = plan.kept.iter().filter(|v| v.area == *area).count();
                let moved: usize = plan.swaps.iter().filter(|w| w.vanilla.area == *area).count();
                assert_eq!(kept + moved, *n, "{s} {area}");
            }
            let mut hs: BS<u64> = plan.kept.iter().map(|v| v.hash).collect();
            hs.extend(plan.swaps.iter().map(|w| w.vanilla.hash));
            assert_eq!(hs.len(), 100, "{s}: every vanilla Gold Skulltula is kept or moved, once");
            let ids: BS<&str> = plan.swaps.iter().map(|w| w.custom.id.as_str()).collect();
            assert_eq!(ids.len(), plan.swaps.len(), "{s}: a pool spot takes one Skulltula");
            for w in &plan.swaps {
                assert_eq!(w.vanilla.area, w.custom.area, "{s}: moved within its area");
                assert!(!plan.kept.iter().any(|v| v.hash == w.vanilla.hash));
                won.insert(w.custom.id.clone());
            }
            plans.insert(format!("{:?}", plan.swaps.iter().map(|w| (w.vanilla.hash, w.custom.id.as_str())).collect::<Vec<(u64, &str)>>()));
        }
        assert_eq!(won.len(), 3, "every pool spot wins on some seed");
        assert!(plans.len() > 3, "seeds draw differently");
        let one: Pool = pool_of(vec![new_spot("kf-1", "KF", KF, [1.0; 3])], Vec::new());
        let (mut stays, mut moves): (bool, bool) = (false, false);
        for k in 0..300u32 {
            let plan: Plan = plan_pool_with(&one, &rows, &format!("one-{k}")).unwrap();
            stays |= plan.swaps.is_empty();
            moves |= !plan.swaps.is_empty();
        }
        assert!(stays && moves, "a vanilla spot stays in the draw unless excluded");
        let plain: Plan = plan_pool_with(&Pool::default(), &rows, "x").unwrap();
        assert!(plain.swaps.is_empty() && plain.kept.len() == 100);
    }

    #[test]
    fn excluded_vanilla_always_moves_and_short_areas_are_refused() {
        let rows: Vec<Vanilla> = vanilla().unwrap();
        let mut kf: Vec<&Vanilla> = rows.iter().filter(|r| r.area == "KF").collect();
        kf.sort_by_key(|v| v.hash);
        let ex: Excluded = Excluded { hash: kf[0].hash, name: kf[0].name.clone() };
        let p: Pool = pool_of(vec![new_spot("kf-1", "KF", KF, [1.0; 3])], vec![ex.clone()]);
        for k in 0..50u32 {
            let plan: Plan = plan_pool_with(&p, &rows, &format!("x-{k}")).unwrap();
            let here: Vec<&Swap> = plan.swaps.iter().filter(|w| w.vanilla.area == "KF").collect();
            assert_eq!(here.len(), 1);
            assert_eq!(here[0].vanilla.hash, kf[0].hash, "the excluded spot is the one replaced");
            assert!(plan.kept.iter().any(|v| v.hash == kf[1].hash) && plan.kept.iter().any(|v| v.hash == kf[2].hash));
        }
        let short: String = plan_pool_with(&pool_of(Vec::new(), vec![ex.clone()]), &rows, "s").unwrap_err().to_string();
        assert!(short.contains("KF needs 3") && short.contains("only 2 vanilla and 0 pool"), "{short}");
        let ex2: Excluded = Excluded { hash: kf[1].hash, name: kf[1].name.clone() };
        assert!(plan_pool_with(&pool_of(vec![new_spot("kf-1", "KF", KF, [1.0; 3])], vec![ex.clone(), ex2]), &rows, "s").is_err());
        let wrong: Excluded = Excluded { hash: kf[0].hash, name: "KF GS Somewhere Else".to_string() };
        assert!(check_pool(&pool_of(Vec::new(), vec![wrong]), &rows).unwrap_err().to_string().contains("not KF GS Somewhere Else"));
        assert!(check_pool(&pool_of(Vec::new(), vec![Excluded { hash: 1, name: "X".to_string() }]), &rows).unwrap_err().to_string().contains("not one of the 100"));
        assert!(check_pool(&pool_of(vec![new_spot("n", "Nowhere", KF, [0.0; 3])], Vec::new()), &rows).unwrap_err().to_string().contains("no vanilla Gold Skulltula"));
    }

    #[test]
    fn a_pool_rule_is_read_into_classes_and_held_to_its_spot() {
        let mut c: Custom = new_spot("x", "KF", KF, [0.0; 3]);
        assert_eq!(ruled(&c, "is_child").unwrap(), Ruled { rule: "is_child".to_string(), classes: vec!["none"] });
        assert!(ruled(&c, "True").unwrap_err().to_string().contains("must ask for is_child on every way"));
        assert!(ruled(&c, "is_child or Hookshot").is_err());
        assert!(ruled(&c, "is_child and can_get_night_gs").unwrap_err().to_string().contains("only at night"));
        c.nocturnal = true;
        assert_eq!(ruled(&c, "is_child and can_get_night_gs").unwrap().classes, vec![NIGHT]);
        assert!(ruled(&c, "is_child").unwrap_err().to_string().contains("only at night"));
        c.file = DC.to_string();
        assert_eq!(ruled(&c, "(can_use(Boomerang) or can_use(Hookshot)) and can_get_night_gs").unwrap().classes, vec!["boomerang", "hookshot", NIGHT]);
        c.nocturnal = false;
        assert_eq!(ruled(&c, "True").unwrap().classes, vec!["none"]);
        c.file = "Banc/HyruleField/HyruleField_Adult_Static.bcett.byml.zs".to_string();
        assert_eq!(ruled(&c, "is_adult and can_blast_or_smash and can_use(Hookshot)").unwrap().classes, vec![BOMBABLE, "hookshot"]);
        assert!(ruled(&c, "is_adult and (Silver_Rupee_X, 5)").unwrap_err().to_string().contains("needs keys"));
        assert!(ruled(&c, "is_adult and logic_some_trick").unwrap_err().to_string().contains("trick"));
        assert!(ruled(&c, "is_adult and (").is_err());
        c.file = DC.to_string();
        c.spot.container = Some("crate".to_string());
        assert!(ruled(&c, "True").unwrap_err().to_string().contains("can_break_crate exactly when its container is a crate"));
        assert_eq!(ruled(&c, "can_break_crate").unwrap().classes, vec!["crate"]);
        c.spot.container = Some("tree".to_string());
        assert!(ruled(&c, "can_break_crate").is_err());
        assert_eq!(ruled(&c, "can_bonk").unwrap().classes, vec!["tree"]);
        c.spot.container = None;
        assert!(ruled(&c, "can_bonk").unwrap_err().to_string().contains("container is a tree"));
        assert_eq!((age_rule(KF), age_rule(DC), age_rule(KAK)), (Some("is_child"), None, Some("is_child")));
        for (n, r) in NEED_RULES {
            assert!(CLASSES.contains(&n), "{n}");
            assert_eq!(need_rule(n), Some(r));
        }
    }

    #[test]
    fn pool_rules_come_from_gs_pool_of_their_region_and_broken_data_is_refused() {
        let files: Vec<Lj> = logic_files();
        let mut c: Custom = new_spot("x", "Test", KF, [0.0; 3]);
        c.region = "B".to_string();
        c.nocturnal = true;
        assert_eq!(pool_rule(&files, &c).unwrap(), "is_child and can_get_night_gs");
        assert_eq!(pool_rows(&files).unwrap(), vec![PoolRow { region: "B".to_string(), id: "x".to_string(), rule: "is_child and can_get_night_gs".to_string() }]);
        let p: Pool = pool_of(vec![c.clone()], Vec::new());
        assert_eq!(rules_in(&files, &p).unwrap()["x"].classes, vec![NIGHT]);
        assert!(check_orphans(&files, &p).is_ok());
        assert!(check_orphans(&files, &Pool::default()).unwrap_err().to_string().contains("rule for x, which is not a spot"));
        let mut lost: Custom = c.clone();
        lost.id = "y".to_string();
        let e: String = pool_rule(&files, &lost).unwrap_err().to_string();
        assert!(e.contains("y has no logic rule") && e.contains("under gs_pool of region B"), "{e}");
        assert!(rules_in(&files, &pool_of(vec![lost], Vec::new())).is_err());
        let mut moved: Custom = c.clone();
        moved.region = "C".to_string();
        assert!(pool_rule(&files, &moved).unwrap_err().to_string().contains("is in region C, but its logic rule is under gs_pool of region B"));
        let mut twice: Vec<Lj> = logic_files();
        add_pool_rule(&mut twice, "C", "x", "True");
        assert!(pool_rule(&twice, &c).unwrap_err().to_string().contains("2 logic rules"));
        let bad: Vec<Lj> = vec![crate::logic_json::parse(r#"[{"region_name": "B", "gs_pool": ["x"]}]"#).unwrap()];
        assert!(pool_rows(&bad).unwrap_err().to_string().contains("not a table"));
        let bad: Vec<Lj> = vec![crate::logic_json::parse(r#"[{"region_name": "B", "gs_pool": {"x": true}}]"#).unwrap()];
        assert!(pool_rows(&bad).unwrap_err().to_string().contains("not text"));
        let mut wrong: Vec<Lj> = vec![crate::logic_json::parse(r#"[{"region_name": "B"}]"#).unwrap()];
        add_pool_rule(&mut wrong, "B", "x", "can_get_night_gs");
        assert!(rules_in(&wrong, &p).unwrap_err().to_string().contains("is_child on every way"));
    }

    fn logic_files() -> Vec<Lj> {
        vec![crate::logic_json::parse(r#"[{"region_name": "A", "locations": {"Test GS": "old rule", "Chest": "True"}}, {"region_name": "B", "exits": {"A": "True"}, "gs_pool": {"x": "is_child and can_get_night_gs"}}, {"region_name": "C", "locations": {"Pot": "True"}}]"#).unwrap()]
    }

    fn loc_rule(f: &[Lj], region: &str, name: &str) -> Option<String> {
        f[0].as_arr().unwrap().iter().find(|r| r.get("region_name").and_then(|x| x.as_str()) == Some(region))?.get("locations")?.get(name).and_then(|x| x.as_str()).map(|s| s.to_string())
    }

    #[test]
    fn a_swap_moves_its_location_to_the_new_region_with_the_new_rule() {
        let mut f: Vec<Lj> = logic_files();
        let mut c: Custom = new_spot("x", "Test", KF, [0.0; 3]);
        c.region = "B".to_string();
        c.nocturnal = true;
        let w: Swap = Swap { vanilla: old(77, None), custom: c.clone() };
        assert_eq!(patch_regions(&mut f, std::slice::from_ref(&w), &[]).unwrap(), 1);
        assert_eq!(loc_rule(&f, "A", "Test GS"), None, "it leaves its old region");
        assert_eq!(loc_rule(&f, "A", "Chest").as_deref(), Some("True"), "the rest of the region stays");
        assert_eq!(loc_rule(&f, "B", "Test GS").as_deref(), Some("is_child and can_get_night_gs"), "the rule is the one under gs_pool of the new region");
        assert_eq!(pool_rule(&f, &c).unwrap(), "is_child and can_get_night_gs", "gs_pool itself is left alone");
        let mut f: Vec<Lj> = logic_files();
        add_pool_rule(&mut f, "A", "y", "is_child and can_get_night_gs");
        let mut same: Custom = c.clone();
        same.id = "y".to_string();
        same.region = "A".to_string();
        patch_regions(&mut f, &[Swap { vanilla: old(77, None), custom: same }], &[]).unwrap();
        assert_eq!(loc_rule(&f, "A", "Test GS").as_deref(), Some("is_child and can_get_night_gs"), "the same region takes the new rule");
        let mut f: Vec<Lj> = logic_files();
        let mut far: Custom = c.clone();
        far.region = "Nowhere".to_string();
        assert!(patch_regions(&mut f, &[Swap { vanilla: old(77, None), custom: far }], &[]).unwrap_err().to_string().contains("is in region Nowhere"));
        assert_eq!(f, logic_files(), "a refused swap changes nothing");
        let mut f: Vec<Lj> = logic_files();
        let gone: Swap = Swap { vanilla: Vanilla { name: "Missing GS".to_string(), ..old(77, None) }, custom: c.clone() };
        assert!(patch_regions(&mut f, &[gone], &[]).unwrap_err().to_string().contains("Missing GS matched 0"));
        let mut f: Vec<Lj> = logic_files();
        let mut unruled: Custom = c.clone();
        unruled.id = "w".to_string();
        assert!(patch_regions(&mut f, &[Swap { vanilla: old(77, None), custom: unruled }], &[]).unwrap_err().to_string().contains("w has no logic rule"));
        let mut f: Vec<Lj> = logic_files();
        assert_eq!(patch_regions(&mut f, &[], &[]).unwrap(), 0);
        assert_eq!(f, logic_files());
    }

    fn seed_with_swaps() -> (String, Plan) {
        for k in 0..100u32 {
            let s: String = format!("world-{k}");
            let p: Plan = plan_pool(&s).unwrap();
            if !p.swaps.is_empty() {
                return (s, p);
            }
        }
        panic!("no seed moves a Gold Skulltula");
    }

    fn region_of_loc(w: &crate::world::World, name: &str) -> String {
        let l: usize = w.loc(name).unwrap();
        w.regions[w.locs[l].region].name.clone()
    }

    #[test]
    fn patch_world_moves_the_location_in_the_real_spec() {
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let (seed, plan): (String, Plan) = seed_with_swaps();
        let mut s: crate::world::Spec = crate::slice::logic::world_spec(&d, &[], None, &[]).unwrap();
        let got: Plan = patch_world(&mut s, &seed, &[]).unwrap();
        assert_eq!(got, plan);
        for sw in &plan.swaps {
            let want: String = pool_rule(&s.regions, &sw.custom).unwrap();
            assert_eq!(spec_rule(&s.regions, &sw.custom.region, &sw.vanilla.name), Some(want), "{} takes the gs_pool rule of {}", sw.vanilla.name, sw.custom.id);
        }
        let w: crate::world::World = crate::slice::logic::world_from(s).unwrap();
        for sw in &plan.swaps {
            assert_eq!(region_of_loc(&w, &sw.vanilla.name), sw.custom.region, "{}", sw.vanilla.name);
        }
        let mut stripped: crate::world::Spec = crate::slice::logic::world_spec(&d, &[], None, &[]).unwrap();
        assert_eq!(drop_pools(&mut stripped.regions), 2, "the two shipped regions carry a gs_pool");
        assert!(patch_world(&mut stripped, &seed, &[]).unwrap_err().to_string().contains("has no logic rule"), "a pool spot without a gs_pool rule is refused");
        let mut extra: crate::world::Spec = crate::slice::logic::world_spec(&d, &[], None, &[]).unwrap();
        add_pool_rule(&mut extra.regions, "Kokiri Forest", "kf-gone", "is_child");
        assert!(patch_world(&mut extra, &seed, &[]).unwrap_err().to_string().contains("rule for kf-gone, which is not a spot"), "a gs_pool rule without a pool spot is refused");
    }

    fn spec_rule(files: &[Lj], region: &str, name: &str) -> Option<String> {
        files.iter().filter_map(|f| f.as_arr()).flatten().filter(|r| r.get("region_name").and_then(|x| x.as_str()) == Some(region)).find_map(|r| r.get("locations")?.get(name).and_then(|x| x.as_str()).map(|s| s.to_string()))
    }

    fn world_text(w: &crate::world::World) -> String {
        format!("{:?}|{:?}|{:?}", w.regions, w.exits, w.locs)
    }

    #[test]
    fn gs_pool_in_the_world_files_leaves_the_off_world_unchanged() {
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let with: crate::world::Spec = crate::slice::logic::world_spec(&d, &[], None, &[]).unwrap();
        let n: usize = pool_rows(&with.regions).unwrap().len();
        assert!(n >= 2);
        let mut without: crate::world::Spec = with.clone();
        assert!(drop_pools(&mut without.regions) >= 2);
        assert!(pool_rows(&without.regions).unwrap().is_empty());
        let a: crate::world::World = crate::slice::logic::world_from(with).unwrap();
        let b: crate::world::World = crate::slice::logic::world_from(without).unwrap();
        assert_eq!(world_text(&a), world_text(&b), "the solver never reads gs_pool");
        for id in ["dc-back-room-boulder", "kf-know-it-all-house-ground"] {
            assert!(a.loc(id).is_none() && a.region(id).is_none(), "{id} is not a location or a region");
        }
    }

    #[test]
    fn an_and_of_ors_pool_rule_patches_the_real_spec_and_compiles() {
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let mut s: crate::world::Spec = crate::slice::logic::world_spec(&d, &[], None, &[]).unwrap();
        let rule: &str = "(can_use(Boomerang) or can_use(Hookshot)) and can_get_night_gs";
        let region: &str = "Dodongos Cavern Mouth";
        add_pool_rule(&mut s.regions, region, "dc-and-of-or", rule);
        let mut c: Custom = new_spot("dc-and-of-or", "Dodongos Cavern", DC, [0.0; 3]);
        c.region = region.to_string();
        c.nocturnal = true;
        let r: Ruled = ruled(&c, &pool_rule(&s.regions, &c).unwrap()).unwrap();
        assert_eq!(r.classes, vec!["boomerang", "hookshot", NIGHT]);
        assert_eq!(reach_needs(&c, &r.classes), Some(vec!["boomerang".to_string(), "hookshot".to_string(), NIGHT.to_string()]));
        assert_eq!(unmet(&r.classes), vec!["boomerang", "hookshot"]);
        let v: Vanilla = vanilla().unwrap().into_iter().find(|v| v.name == "Dodongos Cavern GS Before Bridge Bombable Wall").unwrap();
        assert_eq!(patch_regions(&mut s.regions, &[Swap { vanilla: v.clone(), custom: c }], &[]).unwrap(), 1);
        assert_eq!(spec_rule(&s.regions, region, &v.name).as_deref(), Some(rule));
        let w: crate::world::World = crate::slice::logic::world_from(s).unwrap();
        assert_eq!(region_of_loc(&w, &v.name), region);
        let l: usize = w.loc(&v.name).unwrap();
        assert!(!w.locs[l].rule.always && !w.locs[l].rule.never, "{:?}", w.locs[l].rule);
    }

    #[test]
    fn the_solver_world_changes_only_with_the_setting_on() {
        use crate::settings::{Settings as St, Value as V};
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let off: crate::slice::support::Plan = crate::slice::support::plan(&St::default()).unwrap();
        assert!(!off.difficulty.gs_move);
        let (seed, plan): (String, Plan) = seed_with_swaps();
        let plain: String = format!("{:?}", crate::slice::logic::world_with(&d, &off.logic()).unwrap().locs);
        let (w0, _): (crate::world::World, Vec<crate::enemy_rando::plan::Pick>) = crate::slice::generate::world_for(&d, &off, None, &seed, &[]).unwrap();
        assert_eq!(format!("{:?}", w0.locs), plain, "off builds the plain world");
        let mut on: St = St::default();
        on.set(SETTING, V::Bool(true)).unwrap();
        let p: crate::slice::support::Plan = crate::slice::support::plan(&on).unwrap();
        assert!(p.difficulty.gs_move);
        let (w1, _): (crate::world::World, Vec<crate::enemy_rando::plan::Pick>) = crate::slice::generate::world_for(&d, &p, None, &seed, &[]).unwrap();
        for sw in &plan.swaps {
            assert_eq!(region_of_loc(&w1, &sw.vanilla.name), sw.custom.region, "{}", sw.vanilla.name);
        }
        let base: crate::world::World = crate::slice::logic::world_with(&d, &p.logic()).unwrap();
        for v in &plan.kept {
            if let Some(l) = base.loc(&v.name) {
                assert_eq!(region_of_loc(&w1, &v.name), base.regions[base.locs[l].region].name, "{} stays", v.name);
            }
        }
    }

    #[test]
    fn feat_a_moved_gold_skulltula_waits_for_the_soul_in_the_logic_and_no_logic_opens_it() {
        use crate::settings::{Settings as St, Value as V};
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let (seed, plan): (String, Plan) = seed_with_swaps();
        let mut st: St = St::default();
        st.set(SETTING, V::Bool(true)).unwrap();
        st.set(crate::gold_souls::SETTING, V::s(crate::gold_souls::ONE)).unwrap();
        for mix in ["off", "random"] {
            st.set(crate::difficulty::RANDOMIZER, V::s(mix)).unwrap();
            let p: crate::slice::support::Plan = crate::slice::support::plan(&st).unwrap();
            let (mut w, _): (crate::world::World, Vec<crate::enemy_rando::plan::Pick>) = crate::slice::generate::world_for(&d, &p, None, &seed, &[]).unwrap();
            crate::slice::starts::add(&d, &p, &mut w, &seed).unwrap();
            let v: crate::world::Placement = crate::slice::fill::vanilla_place(&w, &d).unwrap();
            let soul: usize = w.item(crate::gold_souls::ITEM).unwrap();
            let rest: Vec<usize> = (0..w.items.names.len()).filter(|i| *i != soul).collect();
            let every: Vec<usize> = (0..w.items.names.len()).collect();
            let (none, all): (crate::search::Search, crate::search::Search) = (crate::search::explore(&w, &v, &rest), crate::search::explore(&w, &v, &every));
            for s in &plan.swaps {
                let l: usize = w.loc(&s.vanilla.name).unwrap();
                assert!(!none.loc_access(l), "{mix}: {} is reached at {} without the soul", s.vanilla.name, s.custom.id);
                assert!(all.loc_access(l), "{mix}: {} is not reached at {} with the soul", s.vanilla.name, s.custom.id);
            }
        }
        let open: [(&str, &str); 2] = [(crate::slice::no_logic::LOGIC_KEY, "true"), (crate::gold_souls::LOGIC, "true")];
        let mut s: crate::world::Spec = crate::slice::logic::world_spec(&d, &open, None, &[]).unwrap();
        patch_world(&mut s, &seed, &open).unwrap();
        for sw in &plan.swaps {
            assert_eq!(spec_rule(&s.regions, &sw.custom.region, &sw.vanilla.name).as_deref(), Some("True"), "No Logic: {}", sw.vanilla.name);
        }
        st.set(crate::difficulty::RANDOMIZER, V::s("off")).unwrap();
        st.set(crate::slice::no_logic::SETTING, V::s(crate::slice::no_logic::ON)).unwrap();
        let p: crate::slice::support::Plan = crate::slice::support::plan(&st).unwrap();
        let real: crate::world::World = crate::slice::no_logic::real_world(&d, &p, None, &seed, None, None).unwrap();
        for sw in &plan.swaps {
            assert_eq!(region_of_loc(&real, &sw.vanilla.name), sw.custom.region, "the lockout guard judges {} at its new spot", sw.vanilla.name);
            assert!(!real.locs[real.loc(&sw.vanilla.name).unwrap()].rule.always, "{} keeps its rule for the guard", sw.vanilla.name);
        }
    }

    #[test]
    fn a_wall_skulltula_moves_within_its_map_and_leaves_a_decoy() {
        let mut y: Byml = map();
        let n: usize = shift(&mut y, DC, &old(77, None), &new_spot("x", "Test", DC, [10.0, 20.0, 30.0]));
        assert_eq!(n, 1);
        assert_eq!(acts(&y).len(), 3);
        let gs: &Node = by_hash(&y, 77).unwrap();
        assert_eq!(text(gs, "Gyaml"), SKULL);
        assert_eq!(vec3(gs, "Translate"), Some([10.0, 20.0, 30.0]));
        assert_eq!(drop_of(gs), Some("Obj_Heart"), "the item drop moves with it");
        let d: Vec<&Node> = by_kind(&y, DECOY);
        assert_eq!(d.len(), 1);
        assert_eq!((vec3(d[0], "Translate"), vec3(d[0], "Rotate")), (Some([1.0, 2.0, 3.0]), Some([FRAC_PI_2, 0.0, 0.0])));
        assert!(hash_of(d[0]).is_some_and(|h| h != 77 && h != 88));
        assert_eq!(drop_of(d[0]), None);
        assert_eq!(vec3(by_hash(&y, 88).unwrap(), "Translate"), Some([9.0, 9.0, 9.0]));
    }

    #[test]
    fn a_decoy_everywhere_but_in_a_peaceful_place() {
        assert!(decoy_here(DC) && decoy_here(HF));
        assert!(!decoy_here(KF) && !decoy_here(KAK) && !decoy_here("Banc/Market/Market_Child_Static.bcett.byml.zs"));
        for (f, want) in [(DC, 1), (HF, 1), (KF, 0), (KAK, 0)] {
            let mut y: Byml = map();
            acts_mut(&mut y)[0].set("Dynamic", Node::Map(vec![(NOCTURNAL.to_string(), Node::Bool(true))]));
            shift(&mut y, f, &old(77, None), &new_spot("x", "Test", f, [10.0, 20.0, 30.0]));
            assert_eq!(by_kind(&y, DECOY).len(), want, "{f}");
            assert!(!nocturnal(by_hash(&y, 77).unwrap()), "{f}: a day spot clears the night flag");
        }
    }

    #[test]
    fn a_gold_skulltula_moves_to_another_map_with_its_hash_and_drop() {
        let mut a: Byml = map();
        acts_mut(&mut a)[0].set("Links", Node::Arr(vec![link_of(77, 88)]));
        acts_mut(&mut a).push(actor(WEB, 90, [1.0, 2.1, 3.1], [FRAC_PI_2, 0.0, 0.0]));
        a.root.set("FarDeleteGroups", Node::Arr(vec![Node::Arr(vec![Node::U64(77), Node::U64(90)])]));
        let b: Byml = byml(vec![actor("Enemy_Keese", 99, [0.0; 3], [0.0; 3])]);
        let mut maps: BM<String, Map> = BM::new();
        maps.insert(DC.to_string(), Map { raw: RAW.to_vec(), y: a });
        maps.insert(HF.to_string(), Map { raw: RAW.to_vec(), y: b });
        let mut c: Custom = new_spot("far", "Test", HF, [40.0, 5.0, 40.0]);
        c.nocturnal = true;
        let homes: BM<u64, Vec<String>> = [(77u64, vec![DC.to_string()])].into_iter().collect();
        let changed: BS<String> = move_all(&mut maps, &[Swap { vanilla: old(77, None), custom: c }], &homes).unwrap();
        assert_eq!(changed, [DC.to_string(), HF.to_string()].into_iter().collect::<BS<String>>());
        let a: &Byml = &maps[DC].y;
        assert!(by_hash(a, 77).is_none() && by_kind(a, SKULL).is_empty(), "nothing golden is left in the old map");
        assert_eq!(by_kind(a, DECOY).len(), 1);
        assert!(by_hash(a, 90).is_none(), "the web at the old spot goes");
        assert_eq!(a.root.get("FarDeleteGroups"), Some(&Node::Arr(vec![Node::Arr(Vec::new())])), "the old actors leave their groups");
        let b: &Byml = &maps[HF].y;
        let gs: &Node = by_hash(b, 77).unwrap();
        assert_eq!(text(gs, "Gyaml"), SKULL);
        assert_eq!(vec3(gs, "Translate"), Some([40.0, 5.0, 40.0]));
        assert_eq!(vec3(gs, "Rotate"), Some(wall_rot(0.0)));
        assert_eq!(drop_of(gs), Some("Obj_Heart"), "the shuffled item goes with the vanilla hash");
        assert!(nocturnal(gs), "a night spot sets the night flag");
        assert!(gs.get("Links").is_none(), "links into the old map are cut");
        assert_eq!(gs.get("Phive").and_then(|p| p.get("Placement")).and_then(|p| p.get("ID")), Some(&Node::U64(77)));
        let missing: BM<u64, Vec<String>> = BM::new();
        let mut empty: BM<String, Map> = BM::new();
        empty.insert(HF.to_string(), Map { raw: RAW.to_vec(), y: byml(Vec::new()) });
        assert!(move_all(&mut empty, &[Swap { vanilla: old(77, None), custom: new_spot("far", "Test", HF, [0.0; 3]) }], &missing).unwrap_err().to_string().contains("game files differ"));
    }

    #[test]
    fn a_soil_patch_gets_a_regular_skulltula_and_its_hash_moves_away() {
        let mut gs: Node = actor(SKULL, 77, [1.0, 2.0, 3.0], [0.0, 0.5, 0.0]);
        gs.set(
            "Dynamic",
            Node::Map(vec![
                (crate::pots::DROP.to_string(), Node::Str("Obj_Heart".to_string())),
                (GS_POP.to_string(), Node::Bool(true)),
                (NOCTURNAL.to_string(), Node::Bool(true)),
                (GS_HIGHT.to_string(), Node::F32(0.1)),
                (ROOM.to_string(), Node::I32(3)),
                ("SoilDepth".to_string(), Node::F32(0.5)),
            ]),
        );
        gs.set("Links", Node::Arr(vec![link_of(77, 300)]));
        let bugs: Node = Node::Map(vec![("FlagName".to_string(), Node::Str("Gimmick_MagicBeanSoil_Test".to_string()))]);
        gs.set(crate::difficulty::enemy_presence::KEY, bugs.clone());
        gs.set("Rails", Node::Arr(vec![link_of(77, 400)]));
        let mut soil: Node = actor("Obj_SoftSoil_A_01", 300, [1.0, 2.0, 3.0], [0.0; 3]);
        soil.set("Links", Node::Arr(vec![link_of(300, 77)]));
        let mut a: Byml = byml(vec![gs, soil]);
        a.root.set("AiGroups", Node::Arr(vec![group(5000, "Logic/Module/Gimmick_Soil/Gimmick_Soil_00.logic.module.ain", &[77, 300])]));
        a.root.set("FarDeleteGroups", Node::Arr(vec![Node::Arr(vec![Node::U64(77), Node::U64(300)])]));
        let mut maps: BM<String, Map> = BM::new();
        maps.insert(KF.to_string(), Map { raw: RAW.to_vec(), y: a });
        maps.insert(HF.to_string(), Map { raw: RAW.to_vec(), y: byml(vec![actor("Enemy_Keese", 99, [0.0; 3], [0.0; 3])]) });
        let homes: BM<u64, Vec<String>> = [(77u64, vec![KF.to_string()])].into_iter().collect();
        let w: Swap = Swap { vanilla: old(77, Some(SOIL)), custom: new_spot("far", "Test", HF, [40.0, 5.0, 40.0]) };
        move_all(&mut maps, &[w], &homes).unwrap();
        let a: &Byml = &maps[KF].y;
        assert!(by_kind(a, SKULL).is_empty() && by_hash(a, 77).is_none());
        let d: Vec<&Node> = by_kind(a, DECOY);
        assert_eq!(d.len(), 1, "a regular Skulltula waits in the soil, even in a peaceful place");
        let h: u64 = hash_of(d[0]).unwrap();
        assert!(h != 77 && h != 300 && h != 5000);
        assert_eq!(d[0].get("Phive").and_then(|p| p.get("Placement")).and_then(|p| p.get("ID")), Some(&Node::U64(h)));
        assert_eq!((vec3(d[0], "Translate"), vec3(d[0], "Rotate")), (Some([1.0, 2.0, 3.0]), Some([0.0, 0.5, 0.0])), "it keeps the soil spot");
        assert_eq!(dyn_keys(d[0]), vec![ROOM.to_string(), "SoilDepth".to_string()], "only the Gold Skulltula keys and the drop go");
        assert_eq!(d[0].get("Links"), Some(&Node::Arr(vec![link_of(h, 300)])));
        assert_eq!(d[0].get(crate::difficulty::enemy_presence::KEY), Some(&bugs), "it still waits for the bugs");
        assert_eq!(by_hash(a, 300).unwrap().get("Links"), Some(&Node::Arr(vec![link_of(300, h)])));
        assert_eq!(refs_of(a), vec![h, 300], "the soil logic now points at the regular Skulltula");
        assert_eq!(a.root.get("FarDeleteGroups"), Some(&Node::Arr(vec![Node::Arr(vec![Node::U64(h), Node::U64(300)])])));
        let b: &Byml = &maps[HF].y;
        let gs: &Node = by_hash(b, 77).unwrap();
        assert_eq!(text(gs, "Gyaml"), SKULL);
        assert_eq!(drop_of(gs), Some("Obj_Heart"));
        assert!(!nocturnal(gs) && gs.get("Links").is_none() && gs.get("Rails").is_none());
        assert!(gs.get(crate::difficulty::enemy_presence::KEY).is_none(), "it does not wait for bugs in the soil it left");
        assert_eq!(dyn_keys(gs), vec![crate::pots::DROP.to_string(), "SoilDepth".to_string()], "the pop-out, night and room keys of the soil spot do not follow");
    }

    #[test]
    fn a_bound_wall_skulltula_gets_a_stand_in_rather_than_a_dangling_reference() {
        let mut y: Byml = map();
        y.root.set("AiGroups", Node::Arr(vec![group(5000, "Logic/Module/Gimmick_Other/Other.logic.module.ain", &[77])]));
        assert!(bound(&y, 77) && !bound(&y, 88));
        let n: Node = vacate(&mut y, &old(77, None), KF, RAW).unwrap().unwrap();
        assert_eq!(hash_of(&n), Some(77));
        let d: Vec<&Node> = by_kind(&y, DECOY);
        assert_eq!(d.len(), 1);
        assert_eq!(refs_of(&y), vec![hash_of(d[0]).unwrap()]);
        assert!(by_kind(&y, SKULL).is_empty());
        let mut l: Byml = map();
        acts_mut(&mut l)[1].set("Links", Node::Arr(vec![link_of(88, 77)]));
        assert!(bound(&l, 77));
        let mut own: Byml = map();
        acts_mut(&mut own)[0].set("Links", Node::Arr(vec![link_of(77, 88)]));
        assert!(!bound(&own, 77), "its own links do not hold it");
        assert!(vacate(&mut map(), &old(1234, None), DC, RAW).unwrap().is_none());
        assert!(vacate(&mut map(), &old(88, None), DC, RAW).unwrap().is_none(), "a Keese is not a Gold Skulltula");
    }

    #[test]
    fn crate_and_tree_skulltulas_leave_an_empty_container_and_no_decoy() {
        for (k, kept) in [("crate", BOX_BIG), ("tree", TREE_ACTOR)] {
            for gimmick in [Some(k), None] {
                let mut y: Byml = map();
                let node: Node = acts(&y)[0].clone();
                remove_actor(&mut y, 77);
                let mut c: Custom = new_spot("c", "Test", DC, [15.0, 10.0, 15.0]);
                c.spot.container = Some(k.to_string());
                place(&mut y, node, &c, RAW).unwrap();
                assert_eq!(groups_of(&y).len(), 1, "{k}");
                let back: Option<Node> = vacate(&mut y, &old(77, gimmick), DC, RAW).unwrap();
                assert!(back.is_some_and(|n| drop_of(&n) == Some("Obj_Heart")), "{k}");
                assert!(groups_of(&y).is_empty(), "{k}: the container logic is gone");
                assert!(by_kind(&y, BOX_SMALL).is_empty(), "{k}: no inner crate is left");
                assert_eq!(by_kind(&y, kept).len(), 1, "{k}: the container stays, empty");
                assert!(by_kind(&y, SKULL).is_empty() && by_kind(&y, DECOY).is_empty(), "{k}: {gimmick:?}: no decoy in a container");
            }
        }
    }

    #[test]
    fn the_facing_or_an_explicit_rotation_sets_the_turn() {
        let r: [f32; 3] = wall_rot(0.0);
        assert!(r.iter().all(|x| x.is_finite()));
        let mut c: Custom = new_spot("x", "Test", KF, [0.0; 3]);
        c.spot.facing = None;
        let mut y: Byml = map();
        shift(&mut y, KF, &old(77, None), &c);
        assert_eq!(vec3(by_hash(&y, 77).unwrap(), "Rotate"), Some([FRAC_PI_2, 0.0, 0.0]));
        c.spot.rot = Some([0.0, 1.0, 0.0]);
        let mut y: Byml = map();
        shift(&mut y, KF, &old(77, None), &c);
        assert_eq!(vec3(by_hash(&y, 77).unwrap(), "Rotate"), Some([0.0, 1.0, 0.0]));
        c.spot.rot = None;
        c.spot.facing = Some(0.0);
        let mut y: Byml = map();
        shift(&mut y, KF, &old(77, None), &c);
        assert_eq!(vec3(by_hash(&y, 77).unwrap(), "Rotate"), Some(r));
    }

    #[test]
    fn obstacles_are_added_with_their_own_hashes() {
        let mut y: Byml = map();
        let mut c: Custom = new_spot("x", "Test", DC, [10.0, 20.0, 30.0]);
        c.spot.obstacles = vec![Obstacle { kind: "boulder".to_string(), at: [1.0, 2.0, 4.0], facing: 0.5 }, Obstacle { kind: "silver".to_string(), at: [1.0, 2.0, 5.0], facing: 0.0 }];
        assert_eq!(shift(&mut y, DC, &old(77, None), &c), 3);
        assert_eq!(by_kind(&y, "Obj_BrokenRock_A_01").len(), 1);
        assert_eq!(by_kind(&y, "Obj_LiftRock_B_01").len(), 1);
        let mut hs: Vec<u64> = acts(&y).iter().filter_map(hash_of).collect();
        hs.sort();
        hs.dedup();
        assert_eq!(hs.len(), 5);
        assert_eq!((rocks(&c.spot, BOMB_ROCK).len(), rocks(&c.spot, HAMMER_ROCK).len()), (1, 0), "the liftable rock is not a bombable block");
        for r in [by_kind(&y, "Obj_BrokenRock_A_01")[0], by_kind(&y, "Obj_LiftRock_B_01")[0]] {
            assert_eq!(r.get(BAKEABLE), Some(&Node::Bool(true)));
            assert_eq!(r.get("Phive").and_then(|p| p.get("Placement")).and_then(|p| p.get("ID")), r.get("Hash"));
        }
        assert_eq!(by_kind(&y, DECOY)[0].get(BAKEABLE), None, "the wall Skulltula is an enemy, not a baked prop");
    }

    #[test]
    fn the_moved_skulltula_and_its_obstacles_take_the_room_of_the_new_spot() {
        let mut y: Byml = map();
        acts_mut(&mut y)[0].set("Dynamic", Node::Map(vec![(ROOM.to_string(), Node::I32(20))]));
        acts_mut(&mut y).push(roomed("Obj_Torch", 5, [40.0, 2.0, 40.0], 21));
        let mut c: Custom = new_spot("x", "Test", DC, [39.0, 2.0, 30.0]);
        c.spot.obstacles = vec![Obstacle { kind: "boulder".to_string(), at: [39.0, 2.0, 39.0], facing: 0.0 }, Obstacle { kind: "rock".to_string(), at: [300.0, 2.0, 300.0], facing: 0.0 }];
        assert_eq!(shift(&mut y, DC, &old(77, None), &c), 3);
        assert_eq!(room(by_hash(&y, 77).unwrap()), Some(21), "the Skulltula takes the room at its new spot");
        assert_eq!(room(by_kind(&y, DECOY)[0]), Some(20), "the decoy keeps the old spot's room");
        assert_eq!(room(by_kind(&y, "Obj_BrokenRock_A_01")[0]), Some(21));
        assert_eq!(room(by_kind(&y, "Obj_LiftRock_A_01")[0]), Some(21), "an obstacle far from any room actor falls back to the Skulltula's room");
        let mut y: Byml = map();
        acts_mut(&mut y)[0].set("Dynamic", Node::Map(vec![(ROOM.to_string(), Node::I32(20))]));
        c.room = Some(20);
        c.spot.obstacles = Vec::new();
        shift(&mut y, DC, &old(77, None), &c);
        assert_eq!(room(by_hash(&y, 77).unwrap()), Some(20), "a room given in the data wins");
        let mut y: Byml = map();
        shift(&mut y, KF, &old(77, None), &new_spot("x", "Test", KF, [10.0, 2.0, 30.0]));
        assert!(acts(&y).iter().all(|n| room(n).is_none()), "no room outside a dungeon");
    }

    #[test]
    fn a_pool_spot_must_be_inside_the_map_near_a_surface_and_in_a_room() {
        let g: Ground = floor([0.0, 10.0, 0.0], 40.0);
        let list: Vec<Node> = vec![roomed("Obj_Torch", 1, [6.0, 10.0, 6.0], 3), roomed("Obj_Torch", 2, [34.0, 10.0, 34.0], 4), actor("Obj_Door_A_01", 3, [20.0, 10.0, 39.0], [0.0; 3]), actor("StartPos", 4, [0.0, 0.0, 0.0], [0.0; 3])];
        let s: Site = site(&g, &list);
        assert_eq!((s.lo, s.hi), ([0.0, 10.0, 0.0], [40.0, 10.0, 40.0]));
        assert_eq!(s.ways, vec![[20.0, 10.0, 39.0]], "the origin anchor is not a way");
        assert_eq!(room_at(&s.rooms, [8.0, 10.0, 8.0]), Some(3));
        assert_eq!(room_at(&s.rooms, [30.0, 10.0, 30.0]), Some(4));
        assert_eq!(surface(&g, [8.0, 10.5, 8.0]), Some("ground"));
        assert_eq!(surface(&g, [20.0, 18.0, 20.0]), Some("above a floor"));
        assert_eq!(surface(&g, [-1.0, 18.0, 8.0]), Some("wall"));
        assert_eq!(surface(&g, [80.0, 10.0, 8.0]), None);
        let check = |c: &Custom| -> Res<()> { check_spot(&g, &s, c, &NONE, &list, &[]) };
        let c: Custom = new_spot("x", "Test", DC, [8.0, 10.5, 8.0]);
        assert!(check(&c).is_ok());
        assert_eq!(room_for(&s, &c, c.spot.at).unwrap(), Some(3));
        assert!(check(&Custom { room: Some(3), ..c.clone() }).is_ok());
        let other: String = check(&Custom { room: Some(4), ..c.clone() }).unwrap_err().to_string();
        assert!(other.contains("belongs to dungeon room 4") && other.contains("room 3"), "{other}");
        assert!(check(&new_spot("x", "Test", DC, [80.0, 10.5, 8.0])).unwrap_err().to_string().contains("outside its map"));
        let air: String = check(&new_spot("x", "Test", DC, [45.0, 10.5, 20.0])).unwrap_err().to_string();
        assert!(air.contains("not near a floor or a wall") || air.contains("outside its map"), "{air}");
        let lost: String = check(&new_spot("x", "Test", DC, [38.0, 10.5, 2.0])).unwrap_err().to_string();
        assert!(lost.contains("no room is near"), "{lost}");
        let bare: Vec<Node> = vec![actor("Obj_Torch", 1, [6.0, 10.0, 6.0], [0.0; 3])];
        let open: Site = site(&g, &bare);
        assert!(check_spot(&g, &open, &new_spot("x", "Test", DC, [20.0, 10.5, 20.0]), &NONE, &bare, &[]).is_ok(), "a map without rooms asks for none");
        let rock = |k: &str, at: [f32; 3]| -> Vec<Obstacle> { vec![Obstacle { kind: k.to_string(), at, facing: 0.0 }] };
        let with = |class: &str, obs: Vec<Obstacle>| -> Res<()> {
            let mut x: Custom = c.clone();
            x.spot.obstacles = obs;
            check_spot(&g, &s, &x, &[class], &list, &[])
        };
        let inside_it: [f32; 3] = [8.0 + LOCK_REACH - 0.2, 10.0, 8.0];
        assert!(with(BOMBABLE, Vec::new()).unwrap_err().to_string().contains("no bombable block"));
        assert!(with(BOMBABLE, rock("boulder", inside_it)).is_ok());
        assert!(with(BOMBABLE, rock("boulder", [15.0, 10.0, 15.0])).unwrap_err().to_string().contains("must sit inside its bombable block"));
        assert!(with("none", rock("boulder", inside_it)).unwrap_err().to_string().contains("rule does not need bombable"));
        assert!(with(BOMBABLE, rock("rock", inside_it)).is_err(), "a liftable rock does not stand in for a bombable block");
        assert!(with(BOMBABLE, rock("hammer_rock", inside_it)).is_err());
        assert!(with(HAMMER, Vec::new()).unwrap_err().to_string().contains("no hammer rock"));
        assert!(with(HAMMER, rock("hammer_rock", inside_it)).is_ok());
        assert!(with(HAMMER, rock("boulder", inside_it)).is_err());
        let both: Custom = Custom { spot: Spot { obstacles: rock("boulder", inside_it), ..c.spot.clone() }, ..c.clone() };
        let tools: Vec<&str> = crate::difficulty::gs_logic::classes_of("(can_use(Boomerang) or can_use(Hookshot)) and can_blast_or_smash").unwrap();
        assert!(check_spot(&g, &s, &both, &tools, &list, &[]).is_ok(), "an and-of-ors rule still asks for the block");
        assert_eq!((actor_for("boulder"), actor_for("hammer_rock"), actor_for("boulder_small")), (Some(BOMB_ROCK), Some(HAMMER_ROCK), None));
        for (at, why) in [([20.0, 10.0, 39.0 - WAY_GAP + 0.5], "door"), ([8.0 + APPROACH_GAP - 0.5, 10.0, 8.0], "new spot"), ([15.0, 16.0, 15.0], "floor"), ([60.0, 10.0, 15.0], "floor")] {
            let err: String = with("none", rock("rock", at)).unwrap_err().to_string();
            assert!(err.contains(why), "{at:?}: {err}");
        }
        assert!(with("none", rock("rock", [15.0, 10.0, 15.0])).is_ok());
    }

    #[test]
    fn a_crate_or_tree_is_spawned_or_attached() {
        let mut y: Byml = map();
        let mut c: Custom = new_spot("c", "Test", DC, [15.0, 10.0, 15.0]);
        c.spot.container = Some("crate".to_string());
        assert_eq!(shift(&mut y, DC, &old(77, None), &c), 3);
        assert_eq!((by_kind(&y, BOX_BIG).len(), by_kind(&y, BOX_SMALL).len(), by_kind(&y, DECOY).len()), (1, 1, 1));
        let gs: &Node = by_hash(&y, 77).unwrap();
        assert_eq!(gs.get("Dynamic").and_then(|d| d.get(GS_POP)), Some(&Node::Bool(true)));
        assert_eq!(text(&groups_of(&y)[0], "Logic"), BOX_LOGIC);
        let mut y2: Byml = map();
        acts_mut(&mut y2).push(actor(TREE_ACTOR, 555, [30.0, 10.0, 30.0], [0.0; 3]));
        let mut t: Custom = new_spot("t", "Test", KF, [0.0; 3]);
        t.spot.container = Some("tree".to_string());
        t.spot.attach_hash = Some(555);
        assert_eq!(shift(&mut y2, KF, &old(77, None), &t), 1);
        let gs2: &Node = by_hash(&y2, 77).unwrap();
        assert_eq!(vec3(gs2, "Translate"), Some([30.0, 10.0 + TREE_DROP_Y, 30.0]));
        assert_eq!(gs2.get("Dynamic").and_then(|d| d.get(GS_WARP_ROT)), Some(&Node::F32(45.0)));
        assert_eq!(text(&groups_of(&y2)[0], "Logic"), TREE_LOGIC);
        assert_eq!(refs_of(&y2), vec![77, 555]);
    }

    #[test]
    fn invalid_attach_hash_is_refused() {
        let g: Ground = floor([0.0, 10.0, 0.0], 40.0);
        let list: Vec<Node> = vec![actor(BOX_BIG, 101, [10.0, 10.0, 10.0], [0.0; 3]), actor(TREE_ACTOR, 202, [15.0, 10.0, 15.0], [0.0; 3])];
        let s: Site = site(&g, &list);
        let mut c: Custom = new_spot("x", "Test", DC, [10.0, 10.0, 10.0]);
        c.spot.container = Some("crate".to_string());
        c.spot.attach_hash = Some(101);
        let cl: [&str; 1] = ["crate"];
        assert!(check_spot(&g, &s, &c, &cl, &list, &[]).is_ok());
        c.spot.attach_hash = Some(202);
        assert!(check_spot(&g, &s, &c, &cl, &list, &[]).is_err(), "tree hash is refused for crate");
        c.spot.attach_hash = Some(999);
        assert!(check_spot(&g, &s, &c, &cl, &list, &[]).is_err(), "missing hash is refused");
        c.spot.attach_hash = Some(101);
        assert!(check_spot(&g, &s, &c, &cl, &list, &[group(7, BOX_LOGIC, &[101])]).unwrap_err().to_string().contains("already bound"));
        let mut bare: Node = actor(BOX_BIG, 101, [20.0, 10.0, 20.0], [0.0; 3]);
        bare.remove("Translate");
        assert!(check_spot(&g, &s, &c, &cl, &[bare], &[]).unwrap_err().to_string().contains("has no position"));
    }

    #[test]
    fn obstacles_near_an_attached_container_are_measured_from_the_container() {
        let g: Ground = floor([0.0, 10.0, 0.0], 40.0);
        let list: Vec<Node> = vec![actor(BOX_BIG, 101, [20.0, 10.0, 20.0], [0.0; 3])];
        let s: Site = site(&g, &list);
        let with = |classes: &[&str], kind: &str, at: [f32; 3]| -> Res<()> {
            let mut c: Custom = new_spot("x", "Test", DC, [8.0, 10.5, 8.0]);
            c.spot.container = Some("crate".to_string());
            c.spot.attach_hash = Some(101);
            c.spot.obstacles = vec![Obstacle { kind: kind.to_string(), at, facing: 0.0 }];
            check_spot(&g, &s, &c, classes, &list, &[])
        };
        assert!(with(&[BOMBABLE, "crate"], "boulder", [20.5, 10.0, 20.0]).is_ok(), "a block over the attached crate locks it");
        assert!(with(&[BOMBABLE, "crate"], "boulder", [8.5, 10.0, 8.0]).unwrap_err().to_string().contains("must sit inside its bombable block"));
        assert!(with(&["crate"], "rock", [21.0, 10.0, 20.0]).unwrap_err().to_string().contains("Skulltula's new spot"));
        assert!(with(&["crate"], "rock", [9.0, 10.0, 8.0]).is_ok(), "the unused spot position does not count");
    }

    #[test]
    fn container_files_are_checked_including_their_logic_graph() {
        assert_eq!(logic_graph(BOX_LOGIC), "Logic/Gimmick_BoxBroken_Skulltula_ed23.logic.module.ainb");
        assert_eq!(logic_graph(TREE_LOGIC), "Logic/Gimmick_SwayingTree_Skulltula_Gold_00_8dca.logic.module.ainb");
        for (k, l) in [("crate", BOX_LOGIC), ("tree", TREE_LOGIC)] {
            let mut c: Custom = new_spot("x", "Test", DC, [0.0; 3]);
            c.spot.container = Some(k.to_string());
            assert!(check_files(&c, &|_p: &str| -> Res<bool> { Ok(true) }).is_ok(), "{k}");
            let missing: String = logic_graph(l);
            let err: String = check_files(&c, &|p: &str| -> Res<bool> { Ok(p != missing) }).unwrap_err().to_string();
            assert!(err.contains("no logic graph") && err.contains(&missing), "{k}: {err}");
            assert!(check_files(&c, &|p: &str| -> Res<bool> { Ok(!p.starts_with("Pack/")) }).unwrap_err().to_string().contains("no actor"), "{k}");
        }
        assert!(check_files(&new_spot("x", "Test", DC, [0.0; 3]), &|_p: &str| -> Res<bool> { Ok(false) }).is_ok(), "a plain spot needs no container files");
    }

    #[test]
    fn a_gimmick_spot_on_a_wall_is_held_to_the_height_rule() {
        let mut c: Custom = new_spot("x", "Test", DC, [8.0, 10.5, 8.0]);
        assert_eq!(reach_needs(&c, &NONE), Some(vec!["none".to_string()]));
        assert_eq!(reach_needs(&c, &["hookshot", NIGHT]), Some(vec!["hookshot".to_string(), NIGHT.to_string()]));
        let either: Vec<&str> = crate::difficulty::gs_logic::classes_of("(can_use(Boomerang) or can_use(Hookshot)) and can_get_night_gs").unwrap();
        assert_eq!(reach_needs(&c, &either), Some(vec!["boomerang".to_string(), "hookshot".to_string(), NIGHT.to_string()]), "either tool counts as a tool to reach it");
        c.spot.container = Some("crate".to_string());
        assert_eq!(reach_needs(&c, &["crate"]), None, "a container spot needs no height check");
        c.spot.container = None;
        assert_eq!(reach_needs(&c, &["crate"]), Some(vec!["none".to_string()]));
    }

    #[test]
    fn the_web_at_an_old_wall_spot_is_dropped_but_bound_webs_are_hidden() {
        let mut y: Byml = map();
        acts_mut(&mut y).push(actor(WEB, 90, [1.0, 2.1, 3.1], [FRAC_PI_2, 0.0, 0.0]));
        acts_mut(&mut y).push(actor(WEB, 91, [30.0, 2.0, 3.0], [0.0; 3]));
        acts_mut(&mut y).push(actor(WEB, 92, [1.0, 2.0, 3.5], [0.0; 3]));
        y.root.set("FarDeleteGroups", Node::Arr(vec![Node::Arr(vec![Node::U64(90), Node::U64(91)])]));
        let mut bound_ref: Node = Node::Map(Vec::new());
        bound_ref.set("Path", Node::U64(92));
        let mut g: Node = Node::Map(Vec::new());
        g.set("References", Node::Arr(vec![bound_ref]));
        y.root.set("AiGroups", Node::Arr(vec![g]));
        vacate(&mut y, &old(77, None), KF, RAW).unwrap();
        assert!(by_hash(&y, 90).is_none(), "the web at the old spot goes");
        assert!(by_hash(&y, 91).is_some(), "another Skulltula's web stays");
        assert!(vec3(by_hash(&y, 92).unwrap(), "Translate").is_some_and(|p| p[1] < -900.0), "a web held by logic is hidden, not deleted");
        assert_eq!(y.root.get("FarDeleteGroups"), Some(&Node::Arr(vec![Node::Arr(vec![Node::U64(91)])])));
        assert_eq!(drop_web(&mut y, [100.0; 3]), 0);
    }

    #[test]
    fn hashes_are_found_in_raw_map_bytes_and_seed_notes_name_the_moves() {
        let raw: Vec<u8> = [vec![1, 2, 3], 77u64.to_le_bytes().to_vec(), vec![4]].concat();
        assert!(holds(&raw, 77) && !holds(&raw, 78));
        assert!(holds(&77u64.to_be_bytes(), 77));
        assert!(seed_notes(&Plan::default()).is_empty());
        let p: Plan = Plan { kept: Vec::new(), swaps: vec![Swap { vanilla: old(77, None), custom: new_spot("x", "Test", KF, [0.0; 3]) }] };
        assert_eq!(seed_notes(&p), vec![format!("{MOVED_NOTE} Test GS to x label.")]);
        let t: Pool = pool_of(vec![new_spot("x", "Test", KF, [0.0; 3])], Vec::new());
        let r: Rules = [("x".to_string(), Ruled { rule: "is_child and can_use(Hookshot) and can_get_night_gs".to_string(), classes: vec!["hookshot", NIGHT] })].into_iter().collect();
        assert_eq!(unmet_note(&t, &r), Some(format!("{UNMET_NOTE} x label (hookshot).")));
        assert!(unmet_note(&t, &Rules::new()).is_none());
        assert!(unmet_note(&Pool::default(), &r).is_none());
    }

    #[test]
    fn every_vanilla_gold_skulltula_has_a_home_in_the_game_files() {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let rows: Vec<Vanilla> = vanilla().unwrap();
        let hs: Vec<u64> = rows.iter().map(|r| r.hash).collect();
        let homes: BM<u64, Vec<String>> = homes_of(&mut rf, &none, &hs).unwrap();
        for r in &rows {
            let fs: &Vec<String> = homes.get(&r.hash).unwrap_or_else(|| panic!("{} has no map", r.name));
            eprintln!("{} ({:?}): {fs:?}", r.name, r.gimmick);
        }
        assert_eq!(homes.len(), 100);
    }

    #[test]
    fn the_shipped_pool_stages_in_the_game_files() {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        assert!(stage_with(&mut rf, &none, &Pool::default(), &Plan::default()).unwrap().is_empty());
        let outs: Vec<Out> = crate::difficulty::stage(&mut rf, &crate::difficulty::Opts::default(), &none, "seed").unwrap();
        assert!(outs.is_empty(), "the default build is unchanged");
        let (seed, plan): (String, Plan) = seed_with_swaps();
        let mut notes: Vec<String> = Vec::new();
        let outs: Vec<Out> = stage_for(&mut rf, &none, &seed, &mut notes).unwrap();
        assert_eq!(notes, seed_notes(&plan));
        let homes: BM<u64, Vec<String>> = homes_of(&mut rf, &none, &plan.swaps.iter().map(|w| w.vanilla.hash).collect::<Vec<u64>>()).unwrap();
        for w in &plan.swaps {
            let o: &Out = outs.iter().find(|o| o.path == w.custom.file).unwrap();
            let y: Byml = Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            let gs: Vec<&Node> = acts(&y).iter().filter(|a| hash_of(a) == Some(w.vanilla.hash)).collect();
            assert_eq!(gs.len(), 1, "{}", w.vanilla.name);
            assert_eq!(text(gs[0], "Gyaml"), SKULL);
            if w.custom.spot.container.is_none() && w.custom.spot.attach_hash.is_none() {
                assert_eq!(vec3(gs[0], "Translate"), Some(w.custom.spot.at), "{}", w.vanilla.name);
            }
            for f in &homes[&w.vanilla.hash] {
                if *f == w.custom.file {
                    continue;
                }
                let o: &Out = outs.iter().find(|o| o.path == *f).unwrap();
                let y: Byml = Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
                assert!(by_hash(&y, w.vanilla.hash).is_none(), "{}: gone from {f}", w.vanilla.name);
            }
        }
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
            let live: Vec<u64> = acts(&y).iter().filter_map(hash_of).collect();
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

    #[test]
    fn a_real_bean_patch_gets_a_regular_skulltula() {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let rows: Vec<Vanilla> = vanilla().unwrap();
        let soil: &Vanilla = rows.iter().find(|r| r.gimmick.as_deref() == Some(SOIL)).unwrap();
        let homes: BM<u64, Vec<String>> = homes_of(&mut rf, &none, &[soil.hash]).unwrap();
        let f: &str = &homes[&soil.hash][0];
        let was: Byml = rf.read_byml(f).unwrap();
        let mut y: Byml = was.clone();
        let raw: Vec<u8> = was.write().unwrap();
        let node: Node = vacate(&mut y, soil, f, &raw).unwrap().unwrap();
        assert_eq!(hash_of(&node), Some(soil.hash));
        assert!(by_hash(&y, soil.hash).is_none(), "{}: the vanilla hash is free", soil.name);
        assert_eq!(acts(&y).len(), acts(&was).len(), "{}: one actor for one", soil.name);
        assert_eq!(by_kind(&y, DECOY).len(), by_kind(&was, DECOY).len() + 1);
        assert!(!refs_of(&y).contains(&soil.hash));
        assert!(Byml::parse(&y.write().unwrap()).is_ok());
    }

    #[test]
    fn nighttime_aigroup_detaches_without_a_stand_in_and_respects_decoy_here() {
        let night_logic: &str = "Logic/Module/Gimmick_Nighttime_Skulltula_Gold_Appear/Gimmick_Nighttime_Skulltula_Gold_Appear_05a9.logic.module.ain";
        for (file, decoys) in [(KF, 0usize), (DC, 1usize)] {
            let mut y: Byml = map();
            acts_mut(&mut y).push(actor(WEB, 90, [1.0, 2.1, 3.1], [FRAC_PI_2, 0.0, 0.0]));
            y.root.set("AiGroups", Node::Arr(vec![group(5001, night_logic, &[77, 90])]));
            assert!(bound(&y, 77));
            let n: Node = vacate(&mut y, &old(77, None), file, RAW).unwrap().unwrap();
            assert_eq!(hash_of(&n), Some(77));
            assert!(by_hash(&y, 77).is_none());
            assert!(by_hash(&y, 90).is_none());
            assert!(groups_of(&y).is_empty());
            assert_eq!(by_kind(&y, DECOY).len(), decoys);
        }
    }

    #[test]
    fn vacating_kf_know_it_all_house_detaches_nighttime_group_and_drops_web() {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let rows: Vec<Vanilla> = vanilla().unwrap();
        let kf: &Vanilla = rows.iter().find(|r| r.name == "KF GS Know It All House").unwrap();
        let homes: BM<u64, Vec<String>> = homes_of(&mut rf, &none, &[kf.hash]).unwrap();
        let f: &str = &homes[&kf.hash][0];
        assert!(f.ends_with("KokiriForest_Child_Static.bcett.byml.zs"), "{f}");
        let was: Byml = rf.read_byml(f).unwrap();
        assert!(bound(&was, kf.hash));
        let had_night: bool = groups_of(&was).iter().any(|g| {
            let logic: &str = g.get("Logic").and_then(|v| v.as_str()).unwrap_or("");
            is_nighttime_logic(logic) && group_has(g, kf.hash)
        });
        assert!(had_night, "expected nighttime AiGroup for {}", kf.name);
        let at: [f32; 3] = vec3(by_hash(&was, kf.hash).unwrap(), "Translate").unwrap();
        let web_hash: u64 = by_kind(&was, WEB)
            .into_iter()
            .find(|a| vec3(a, "Translate").is_some_and(|p| dist(p, at) <= WEB_REACH))
            .and_then(hash_of)
            .unwrap();
        let mut y: Byml = was.clone();
        let raw: Vec<u8> = was.write().unwrap();
        let node: Node = vacate(&mut y, kf, f, &raw).unwrap().unwrap();
        assert_eq!(hash_of(&node), Some(kf.hash));
        assert!(by_hash(&y, kf.hash).is_none());
        assert_eq!(groups_of(&y).len(), groups_of(&was).len() - 1);
        assert!(!bound(&y, kf.hash));
        for g in y.root.get("AiGroups").and_then(|a| a.as_arr()).unwrap_or(&[]) {
            for r in g.get("References").and_then(|a| a.as_arr()).unwrap_or(&[]) {
                assert_ne!(r.get("Reference"), Some(&Node::U64(kf.hash)));
                assert_ne!(r.get("Reference"), Some(&Node::U64(web_hash)));
            }
        }
        for a in acts(&y) {
            for l in a.get("Links").and_then(|x| x.as_arr()).unwrap_or(&[]) {
                assert_ne!(l.get("Src"), Some(&Node::U64(kf.hash)));
                assert_ne!(l.get("Dst"), Some(&Node::U64(kf.hash)));
                assert_ne!(l.get("Src"), Some(&Node::U64(web_hash)));
                assert_ne!(l.get("Dst"), Some(&Node::U64(web_hash)));
            }
        }
        for k in GROUPS {
            for g in y.root.get(k).and_then(|a| a.as_arr()).unwrap_or(&[]) {
                for x in g.as_arr().unwrap_or(&[]) {
                    assert_ne!(x, &Node::U64(kf.hash));
                    assert_ne!(x, &Node::U64(web_hash));
                }
            }
        }
        assert!(by_kind(&y, DECOY).is_empty(), "peaceful Kokiri Forest must get no decoy");
        assert!(by_hash(&y, web_hash).is_none(), "daytime spiderweb must be dropped");
        assert_eq!(by_kind(&y, WEB).len(), by_kind(&was, WEB).len() - 1);
        assert!(Byml::parse(&y.write().unwrap()).is_ok());
    }
}
