use std::collections::BTreeMap as BM;
use std::collections::BTreeSet as BS;

use ootrr_core::byml::{Byml, Node};
use ootrr_core::difficulty::extras;
use ootrr_core::error::Res;
use ootrr_core::json::Json;

use crate::gs::{self, Area, Class, Count, Loaded, Paths, Said};
use crate::horde;
use crate::land::Land;
use crate::library::Library;
use crate::maps::{self, Def};
use crate::solid::Hit;

pub const SKULL: &str = "Enemy_Skulltula_Gold";
pub const NOCTURNAL: &str = "Enemy_Skulltula_Gold_Nocturnal";
pub const BOX: &str = "Obj_BrokenBox_A_";
pub const TREE: &str = "Obj_Tree_";
pub const NEAR: f64 = 4.0;
pub const GROUND_HIGH: f64 = 2.0;
pub const RANGED_LOW: f64 = 3.5;
pub const FLOOR_SLACK: f64 = 0.25;
pub const ON_FLOOR: f64 = 1.5;
pub const WALL_STEP: f64 = 0.6;
pub const WALL_DROP: f64 = 0.15;
pub const RANGED: [&str; 6] = ["Boomerang", "Hookshot", "Longshot", "can_use_projectile", "Bow", "Slingshot"];
const KINDS: [&str; 2] = ["Static", "Dynamic"];

#[derive(Clone, Debug)]
pub struct Skull {
    pub hash: u64,
    pub file: String,
    pub map: String,
    pub pos: [f64; 3],
    pub rot: [f64; 3],
    pub room: Option<i32>,
    pub nocturnal: bool,
}

#[derive(Default)]
pub struct Index {
    pub skulls: Vec<Skull>,
    pub notes: Vec<String>,
}

pub struct Thing {
    pub hash: u64,
    pub gyaml: String,
    pub file: String,
    pub pos: [f64; 3],
    pub rot: [f64; 3],
    pub room: Option<i32>,
}

pub struct Group {
    pub logic: String,
    pub refs: Vec<u64>,
}

#[derive(Default)]
pub struct Site {
    pub things: Vec<Thing>,
    pub groups: Vec<Group>,
}

fn hash_of(a: &Node) -> Option<u64> {
    match a.get("Hash")? {
        Node::U64(h) => Some(*h),
        Node::I64(h) => Some(*h as u64),
        Node::U32(h) => Some(*h as u64),
        _ => None,
    }
}

fn gyaml(a: &Node) -> &str {
    a.get("Gyaml").and_then(Node::as_str).unwrap_or("")
}

fn three(a: &Node, k: &str) -> [f64; 3] {
    maps::vec3(a.get(k)).unwrap_or([0.0; 3])
}

fn nocturnal(a: &Node) -> bool {
    a.get("Dynamic").and_then(|d| d.get(NOCTURNAL)) == Some(&Node::Bool(true))
}

fn nums(v: [f64; 3]) -> Json {
    Json::Arr(v.iter().map(|x| Json::Num((x * 1000.0).round() / 1000.0)).collect())
}

fn room_json(r: Option<i32>) -> Json {
    r.map_or(Json::Null, |v| Json::Int(v as i64))
}

fn int(n: usize) -> Json {
    Json::Int(n as i64)
}

fn doc(lib: &mut Library, rel: &str) -> Res<Option<Node>> {
    match lib.fs.read_opt(rel)? {
        Some(b) => {
            let raw: Vec<u8> = if rel.ends_with(".zs") { lib.fs.unpack(&b)? } else { b };
            Ok(Some(Byml::view(&raw)?))
        }
        None => Ok(None),
    }
}

pub fn scan(lib: &mut Library) -> Index {
    let mut defs: Vec<Def> = lib.defs.clone();
    defs.sort_by_key(|d| d.variant);
    let mut seen: BS<String> = BS::new();
    let mut out: Index = Index::default();
    for d in defs {
        for k in KINDS {
            let rel: String = d.banc_rel(k);
            if !seen.insert(rel.clone()) {
                continue;
            }
            let n: Node = match doc(lib, &rel) {
                Ok(Some(n)) => n,
                Ok(None) => continue,
                Err(e) => {
                    out.notes.push(format!("{rel} can't be read: {e}"));
                    continue;
                }
            };
            for a in n.get("Actors").and_then(Node::as_arr).unwrap_or(&[]) {
                if gyaml(a) != SKULL {
                    continue;
                }
                let Some(h) = hash_of(a) else {
                    continue;
                };
                out.skulls.push(Skull { hash: h, file: rel.clone(), map: d.base.clone(), pos: three(a, "Translate"), rot: three(a, "Rotate"), room: extras::room(a), nocturnal: nocturnal(a) });
            }
        }
    }
    out
}

pub fn files_of(lib: &Library, map: &str) -> Res<Vec<String>> {
    let d: Def = lib.def(map)?;
    Ok(KINDS.iter().map(|k| d.banc_rel(k)).collect())
}

fn siblings(file: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![file.to_string()];
    for (a, b) in [("_Static.", "_Dynamic."), ("_Dynamic.", "_Static.")] {
        if file.contains(a) {
            out.push(file.replace(a, b));
        }
    }
    out
}

pub fn site(lib: &mut Library, files: &[String]) -> Res<Site> {
    let mut s: Site = Site::default();
    for f in files {
        let Some(n) = doc(lib, f)? else {
            continue;
        };
        for a in n.get("Actors").and_then(Node::as_arr).unwrap_or(&[]) {
            if let Some(h) = hash_of(a) {
                s.things.push(Thing { hash: h, gyaml: gyaml(a).to_string(), file: f.clone(), pos: three(a, "Translate"), rot: three(a, "Rotate"), room: extras::room(a) });
            }
        }
        for g in n.get("AiGroups").and_then(Node::as_arr).unwrap_or(&[]) {
            let refs: Vec<u64> = g
                .get("References")
                .and_then(Node::as_arr)
                .unwrap_or(&[])
                .iter()
                .filter_map(|r| match r.get("Reference") {
                    Some(Node::U64(h)) => Some(*h),
                    Some(Node::I64(h)) => Some(*h as u64),
                    _ => None,
                })
                .collect();
            let logic: String = g.get("Logic").and_then(Node::as_str).unwrap_or("").rsplit('/').next().unwrap_or("").to_string();
            s.groups.push(Group { logic, refs });
        }
    }
    Ok(s)
}

fn rooms(s: &Site) -> Vec<([f32; 3], i32)> {
    s.things.iter().filter_map(|t| Some((t.pos.map(|v| v as f32), t.room?))).collect()
}

pub fn room_at(s: &Site, p: [f64; 3]) -> Option<i32> {
    horde::room_near(&rooms(s), p.map(|v| v as f32))
}

fn container_kind(g: &str) -> Option<&'static str> {
    if g.starts_with(BOX) {
        Some("crate")
    } else if g.starts_with(TREE) {
        Some("tree")
    } else {
        None
    }
}

fn pool_of(d: &Json) -> Vec<Json> {
    d.get("pool").and_then(Json::as_arr).unwrap_or(&[]).to_vec()
}

fn id_of(s: &Json) -> &str {
    s.get("id").and_then(Json::as_str).unwrap_or("")
}

fn attached_by(pool: &[Json], target: u64) -> Vec<String> {
    let t: String = target.to_string();
    pool.iter().filter(|s| s.get("attach_hash").and_then(Json::as_str) == Some(t.as_str())).map(|s| id_of(s).to_string()).collect()
}

pub fn claimed_for(s: &Site, pool: &[Json], target: u64, own: &str) -> Vec<String> {
    let mut out: Vec<String> = s.groups.iter().filter(|g| g.refs.contains(&target)).map(|g| format!("AiGroup {}", g.logic)).collect();
    out.extend(attached_by(pool, target).into_iter().filter(|id| id != own).map(|id| format!("pool spot {id}")));
    out
}

pub fn decoy(file: &str) -> bool {
    horde::map_of(file).is_some_and(|m| horde::wanted(&m))
}

fn skull_json(k: &Skull) -> Json {
    Json::obj()
        .with("hash", k.hash.to_string().as_str().into())
        .with("file", k.file.as_str().into())
        .with("map_name", k.map.as_str().into())
        .with("pos", nums(k.pos))
        .with("rot", nums(k.rot))
        .with("room", room_json(k.room))
        .with("nocturnal", k.nocturnal.into())
}

fn skull_of<'a>(idx: &'a Index, hash: &str) -> Option<&'a Skull> {
    idx.skulls.iter().find(|s| s.hash.to_string() == hash)
}

fn soil(c: &Class) -> bool {
    c.gimmick.as_deref() == Some(gs::SOIL)
}

pub fn area_files(idx: &Index, cls: &[Class]) -> BM<String, BS<String>> {
    let mut out: BM<String, BS<String>> = BM::new();
    for c in cls {
        if let Some(k) = skull_of(idx, &c.hash) {
            out.entry(c.area.clone()).or_default().extend(siblings(&k.file));
        }
    }
    out
}

pub fn area_maps(idx: &Index, cls: &[Class]) -> BM<String, Vec<String>> {
    let mut out: BM<String, Vec<String>> = BM::new();
    for c in cls {
        if let Some(k) = skull_of(idx, &c.hash) {
            let maps: &mut Vec<String> = out.entry(c.area.clone()).or_default();
            if !maps.contains(&k.map) {
                maps.push(k.map.clone());
            }
        }
    }
    out
}

fn area_json(a: &Area, c: &Count, maps: &[String], files: Option<&BS<String>>) -> Json {
    Json::obj()
        .with("area", a.area.as_str().into())
        .with("quota", int(a.quota))
        .with("vanilla_count", int(a.quota))
        .with("excluded_count", int(c.excluded))
        .with("custom_count", int(c.custom))
        .with("pool_count", int(c.pool()))
        .with("regions", Json::strs(a.regions.iter().map(String::as_str)))
        .with("maps", Json::strs(maps.iter().map(String::as_str)))
        .with("files", Json::strs(files.map(|f| f.iter().map(String::as_str).collect::<Vec<&str>>()).unwrap_or_default()))
}

pub fn state(idx: Option<&Index>, l: &Loaded, p: &Paths, why: &str) -> Json {
    let known: Vec<Area> = gs::areas(&l.classes);
    let counts: Vec<Count> = gs::counts(&l.doc, &known);
    let out: BS<String> = gs::excluded(&l.doc);
    let maps: BM<String, Vec<String>> = idx.map(|i| area_maps(i, &l.classes)).unwrap_or_default();
    let files: BM<String, BS<String>> = idx.map(|i| area_files(i, &l.classes)).unwrap_or_default();
    let areas: Vec<Json> = known.iter().zip(&counts).map(|(a, c)| area_json(a, c, maps.get(&a.area).map(Vec::as_slice).unwrap_or(&[]), files.get(&a.area))).collect();
    let mut rows: Vec<Json> = Vec::new();
    for c in &l.classes {
        let mut r: Json = c.row.clone();
        r.put("area", c.area.as_str().into());
        match idx.and_then(|i| skull_of(i, &c.hash)) {
            Some(k) => {
                r.put("file", k.file.as_str().into());
                r.put("map_name", k.map.as_str().into());
                r.put("pos", nums(k.pos));
                r.put("rot", nums(k.rot));
                r.put("room", room_json(k.room));
                r.put("nocturnal", k.nocturnal.into());
                r.put("decoy", decoy(&k.file).into());
            }
            None => {
                r.put("file", Json::Null);
                r.put("map_name", Json::Null);
                r.put("pos", Json::Null);
                r.put("room", Json::Null);
            }
        }
        r.put("excluded", out.contains(&c.hash).into());
        r.put("soil_fallback", soil(c).into());
        rows.push(r);
    }
    let custom: usize = pool_of(&l.doc).len();
    let excluded: usize = l.classes.iter().filter(|c| out.contains(&c.hash)).count();
    let mut notes: Vec<String> = idx.map(|i| i.notes.clone()).unwrap_or_default();
    if l.migrated {
        notes.push(format!("{} is format 1: it was read as a format 2 pool of {custom} custom spots, and Save writes it as format 2", gs::POSITIONS));
    }
    if !why.is_empty() {
        notes.push(why.to_string());
    }
    Json::obj()
        .with("areas", Json::Arr(areas))
        .with("classes", Json::Arr(rows))
        .with("positions", l.doc.clone())
        .with("version", l.version.as_str().into())
        .with("migrated", l.migrated.into())
        .with("paths", Json::obj().with("positions_path", Json::Str(gs::shown(&p.positions))).with("classes_path", Json::Str(gs::shown(&p.classes))))
        .with("counts", Json::obj().with("vanilla", int(l.classes.len())).with("custom", int(custom)).with("excluded", int(excluded)).with("pool", int(l.classes.len() - excluded + custom)).with("areas", int(known.len())))
        .with("game", idx.is_some().into())
        .with("notes", Json::strs(notes.iter().map(String::as_str)))
}

fn map_areas(idx: &Index, cls: &[Class], files: &[String]) -> Vec<String> {
    let mut tally: Vec<(String, usize)> = Vec::new();
    for k in idx.skulls.iter().filter(|k| files.contains(&k.file)) {
        let Some(c) = gs::class_of(cls, &k.hash.to_string()) else {
            continue;
        };
        match tally.iter_mut().find(|t| t.0 == c.area) {
            Some(t) => t.1 += 1,
            None => tally.push((c.area.clone(), 1)),
        }
    }
    tally.sort_by(|a, b| b.1.cmp(&a.1));
    tally.into_iter().map(|t| t.0).collect()
}

pub fn map_view(lib: &mut Library, idx: &Index, l: &Loaded, map: &str) -> Res<Json> {
    let files: Vec<String> = files_of(lib, map)?;
    let s: Site = site(lib, &files)?;
    let pool: Vec<Json> = pool_of(&l.doc);
    let out: BS<String> = gs::excluded(&l.doc);
    let mut skulls: Vec<Json> = Vec::new();
    for k in idx.skulls.iter().filter(|k| files.contains(&k.file)) {
        let h: String = k.hash.to_string();
        let c: Option<&Class> = gs::class_of(&l.classes, &h);
        skulls.push(
            skull_json(k)
                .with("name", c.map_or("", |c| c.name.as_str()).into())
                .with("area", c.map_or(Json::Null, |c| c.area.as_str().into()))
                .with("region", c.map_or(Json::Null, |c| c.region.as_str().into()))
                .with("excluded", out.contains(&h).into())
                .with("soil_fallback", c.is_some_and(soil).into())
                .with("class", c.map_or(Json::Null, |c| c.row.clone())),
        );
    }
    let mut boxes: Vec<Json> = Vec::new();
    for t in &s.things {
        let Some(kind) = container_kind(&t.gyaml) else {
            continue;
        };
        let groups: Vec<Json> = s
            .groups
            .iter()
            .filter(|g| g.refs.contains(&t.hash))
            .map(|g| {
                let gs_in: Vec<String> = g.refs.iter().filter(|r| s.things.iter().any(|x| x.hash == **r && x.gyaml == SKULL)).map(|r| r.to_string()).collect();
                Json::obj().with("logic", g.logic.as_str().into()).with("gs", Json::strs(gs_in.iter().map(String::as_str)))
            })
            .collect();
        let by: Vec<String> = attached_by(&pool, t.hash);
        boxes.push(
            Json::obj()
                .with("hash", t.hash.to_string().as_str().into())
                .with("kind", kind.into())
                .with("gyaml", t.gyaml.as_str().into())
                .with("file", t.file.as_str().into())
                .with("pos", nums(t.pos))
                .with("rot", nums(t.rot))
                .with("room", room_json(t.room))
                .with("claimed", (!groups.is_empty() || !by.is_empty()).into())
                .with("groups", Json::Arr(groups))
                .with("pool_ids", Json::strs(by.iter().map(String::as_str))),
        );
    }
    let areas: Vec<String> = map_areas(idx, &l.classes, &files);
    let area: Option<&String> = areas.first();
    let regions: Vec<String> = area.and_then(|a| gs::areas(&l.classes).into_iter().find(|x| &x.area == a)).map(|a| a.regions).unwrap_or_default();
    let d: bool = files.first().is_some_and(|f| decoy(f));
    Ok(Json::obj()
        .with("map", map.into())
        .with("area", area.map_or(Json::Null, |a| a.as_str().into()))
        .with("areas", Json::strs(areas.iter().map(String::as_str)))
        .with("default_file", files.first().map_or(Json::Null, |f| f.as_str().into()))
        .with("files", Json::strs(files.iter().map(String::as_str)))
        .with("regions", Json::strs(regions.iter().map(String::as_str)))
        .with("decoy", d.into())
        .with("peaceful", (!d).into())
        .with("skulltulas", Json::Arr(skulls))
        .with("containers", Json::Arr(boxes)))
}

pub fn wall_foot(p: [f64; 3], facing_deg: f64) -> [f64; 3] {
    let r: f64 = facing_deg.to_radians();
    [p[0] + r.sin() * WALL_STEP, p[1], p[2] + r.cos() * WALL_STEP]
}

pub fn highest(ys: &[f64], top: f64, strict: bool) -> Option<f64> {
    ys.iter().copied().filter(|y| if strict { *y < top } else { *y <= top }).fold(None, |m: Option<f64>, y| Some(m.map_or(y, |v| v.max(y))))
}

fn floors_at(land: &mut Land, lib: &mut Library, x: f64, z: f64) -> Vec<f64> {
    land.near(lib, x, z);
    let hits: Vec<Hit> = land.solid.floors(x, z);
    hits.iter().map(|h| h.at[1]).collect()
}

pub fn floor_under(lib: &mut Library, map: &str, p: [f64; 3], facing_deg: Option<f64>, is_wall: bool) -> Res<Option<f64>> {
    let mut land: Land = Land::of(lib, map)?;
    if is_wall && let Some(f) = facing_deg {
        let q: [f64; 3] = wall_foot(p, f);
        let ys: Vec<f64> = floors_at(&mut land, lib, q[0], q[2]);
        if let Some(y) = highest(&ys, p[1] - WALL_DROP, true) {
            return Ok(Some(y));
        }
    }
    let ys: Vec<f64> = floors_at(&mut land, lib, p[0], p[2]);
    Ok(highest(&ys, p[1] + FLOOR_SLACK, false))
}

pub fn height_rules(rule: Option<&str>, container: bool, height: Option<f64>, out: &mut Said) {
    let Some(h) = height else {
        out.warnings.push("no walkable floor was found under this spot".to_string());
        return;
    };
    if container {
        if h > ON_FLOOR {
            out.errors.push(format!("a new crate or tree must stand on a floor, and this spot is {h:.1} m above one"));
        }
        return;
    }
    let r: &str = rule.unwrap_or("True");
    let ranged: Vec<&str> = RANGED.iter().copied().filter(|w| r.contains(*w)).collect();
    if !ranged.is_empty() {
        if h < RANGED_LOW {
            out.warnings.push(format!("it is {h:.1} m above the floor, so the {} its logic rule needs is not needed to reach it (keep it {RANGED_LOW} m up or more)", ranged.join("/")));
        }
    } else if h > GROUND_HIGH {
        out.warnings.push(format!("it is {h:.1} m above the floor, so it may need a tool its logic rule ({r}) does not list (keep it within {GROUND_HIGH} m, or add Boomerang or Hookshot in Logic)"));
    }
}

fn nearest<'a>(s: &'a Site, pool: &[Json], p: [f64; 3], want: Option<&str>, own: &str) -> Option<(&'a Thing, f64, &'static str, Vec<String>)> {
    s.things
        .iter()
        .filter_map(|t| {
            let k: &'static str = container_kind(&t.gyaml)?;
            if want.is_some_and(|w| w != k) {
                return None;
            }
            let d: f64 = gs::dist(t.pos, p);
            (d <= NEAR).then(|| (t, d, k, claimed_for(s, pool, t.hash, own)))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

pub struct Ask<'a> {
    pub map: &'a str,
    pub spot: &'a Json,
    pub rule: Option<String>,
}

fn attach_rules(st: &Site, pool: &[Json], s: &gs::Spot, own: &str, out: &mut Vec<String>) -> Option<[f64; 3]> {
    let ah: u64 = s.attach?;
    let Some(t) = st.things.iter().find(|t| t.hash == ah) else {
        out.push(format!("attach_hash {ah} is no actor of this map"));
        return None;
    };
    if container_kind(&t.gyaml) != s.container.as_deref() {
        out.push(format!("attach_hash {ah} is {}, not a {}", t.gyaml, s.container.as_deref().unwrap_or("container")));
    }
    let by: Vec<String> = claimed_for(st, pool, ah, own);
    if !by.is_empty() {
        out.push(format!("attach_hash {ah} is already taken by {}", by.join(", ")));
    }
    Some(t.pos)
}

pub fn check(lib: &mut Library, idx: &Index, l: &Loaded, a: &Ask) -> Res<Json> {
    let mut said: Said = Said::default();
    let known: Vec<Area> = gs::areas(&l.classes);
    gs::check_pool_spot(a.spot, "spot", &known, false, &mut said.errors);
    let own: &str = id_of(a.spot);
    let rule: Option<&str> = a.rule.as_deref();
    let files: Vec<String> = files_of(lib, a.map)?;
    let mut extra: Json = Json::obj();
    extra.put("rule", rule.map_or(Json::Null, Json::from));
    if let Some(f) = a.spot.get("file").and_then(Json::as_str)
        && !files.iter().any(|x| x == f)
    {
        said.errors.push(format!("its file {f} is not a file of {}", a.map));
    }
    let areas: Vec<String> = map_areas(idx, &l.classes, &files);
    extra.put("map_area", areas.first().map_or(Json::Null, |x| x.as_str().into()));
    if let Some(ar) = a.spot.get("area").and_then(Json::as_str)
        && !areas.is_empty()
        && !areas.iter().any(|x| x == ar)
    {
        said.warnings.push(format!("this map holds the Gold Skulltulas of {}, not of area {ar}", areas.join(", ")));
    }
    let Some(s) = gs::spot_of(a.spot) else {
        return Ok(finish(said, extra));
    };
    gs::rules(&s, rule, &mut said);
    let on_map: Vec<&Skull> = idx.skulls.iter().filter(|k| files.contains(&k.file)).collect();
    for k in &on_map {
        if gs::dist(k.pos, s.to) < gs::SAME_SPOT {
            let name: &str = gs::class_of(&l.classes, &k.hash.to_string()).map_or("a vanilla Gold Skulltula", |c| c.name.as_str());
            said.warnings.push(format!("it sits on {name}, whose vanilla spot is already in the pool"));
        }
    }
    let st: Site = site(lib, &files)?;
    let pool: Vec<Json> = pool_of(&l.doc);
    let at: [f64; 3] = attach_rules(&st, &pool, &s, own, &mut said.errors).unwrap_or(s.to);
    let room: Option<i32> = room_at(&st, at);
    extra.put("room", room_json(room));
    if let Some(r) = s.room
        && Some(r) != room.map(i64::from)
    {
        said.warnings.push(format!("it says room {r}, but it stands in {}", room.map_or("no room".to_string(), |v| format!("room {v}"))));
    }
    if room.is_none() && on_map.iter().any(|k| k.room.is_some()) {
        said.warnings.push("this is a dungeon map, and no dungeon room was found at this spot".to_string());
    }
    if s.attach.is_none() {
        let wall: bool = s.container.is_none() && s.surface.as_deref() == Some("wall");
        let h: Option<f64> = floor_under(lib, a.map, s.to, s.facing, wall)?.map(|f| s.to[1] - f);
        extra.put("height", h.map_or(Json::Null, |v| Json::Num((v * 100.0).round() / 100.0)));
        height_rules(rule, s.container.is_some(), h, &mut said);
    }
    if let Some((t, d, k, by)) = nearest(&st, &pool, s.to, s.container.as_deref(), own) {
        let free: bool = by.is_empty();
        if s.container.is_some() && s.attach.is_none() && free {
            said.warnings.push(format!("an existing {k} stands {d:.1} m away: attach to it (hash {}) rather than adding a new one", t.hash));
        }
        extra.put(
            "nearest_container",
            Json::obj()
                .with("hash", t.hash.to_string().as_str().into())
                .with("kind", k.into())
                .with("dist", Json::Num((d * 100.0).round() / 100.0))
                .with("pos", nums(t.pos))
                .with("room", room_json(t.room))
                .with("claimed", (!free).into()),
        );
    }
    Ok(finish(said, extra))
}

fn finish(said: Said, extra: Json) -> Json {
    let mut out: Json = Json::obj().with("ok", said.errors.is_empty().into()).with("warnings", Json::strs(said.warnings.iter().map(String::as_str))).with("errors", Json::strs(said.errors.iter().map(String::as_str)));
    if let Json::Obj(v) = extra {
        for (k, x) in v {
            out.put(&k, x);
        }
    }
    out
}

pub fn game_warnings(lib: &mut Library, idx: &Index, cls: &[Class], d: &Json) -> Res<Vec<String>> {
    let pool: Vec<Json> = pool_of(d);
    let by_area: BM<String, BS<String>> = area_files(idx, cls);
    let mut sites: BM<String, Site> = BM::new();
    let mut out: Vec<String> = Vec::new();
    for (i, sj) in pool.iter().enumerate() {
        let name: String = gs::spot_name(sj, i);
        let file: &str = sj.get("file").and_then(Json::as_str).unwrap_or("");
        let area: &str = sj.get("area").and_then(Json::as_str).unwrap_or("");
        if let Some(fs) = by_area.get(area)
            && !fs.contains(file)
        {
            out.push(format!("{name}: {file} holds no vanilla Gold Skulltula of area {area}"));
        }
        let Some(s) = gs::spot_of(sj) else {
            continue;
        };
        if !sites.contains_key(file) {
            let got: Site = site(lib, &siblings(file))?;
            sites.insert(file.to_string(), got);
        }
        let Some(st) = sites.get(file) else {
            continue;
        };
        let mut errs: Vec<String> = Vec::new();
        let at: [f64; 3] = attach_rules(st, &pool, &s, id_of(sj), &mut errs).unwrap_or(s.to);
        out.extend(errs.into_iter().map(|e| format!("{name}: {e}")));
        if let Some(r) = s.room {
            let got: Option<i32> = room_at(st, at);
            if got.map(i64::from) != Some(r) {
                out.push(format!("{name}: room {r} is not the room it stands in ({})", got.map_or("none".to_string(), |v| v.to_string())));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thing(hash: u64, gyaml: &str, pos: [f64; 3], room: Option<i32>) -> Thing {
        Thing { hash, gyaml: gyaml.to_string(), file: String::new(), pos, rot: [0.0; 3], room }
    }

    fn classes() -> Vec<Class> {
        gs::classes(r#"{"entries":[{"name":"KF GS Know It All House","hash":"2","region":"Kokiri Forest"},{"name":"KF GS Bean Patch","hash":"4","region":"Kokiri Forest","gimmick":"soil-and-bugs"},{"name":"HF GS Cow Grotto","hash":"5","region":"HF Cow Grotto"}]}"#).unwrap()
    }

    fn skull(hash: u64, file: &str, map: &str, room: Option<i32>) -> Skull {
        Skull { hash, file: file.to_string(), map: map.to_string(), pos: [0.0; 3], rot: [0.0; 3], room, nocturnal: false }
    }

    #[test]
    fn a_container_is_claimed_by_any_group_or_another_pool_spot_but_not_its_own() {
        let s: Site = Site { things: vec![thing(1, "Obj_BrokenBox_A_01", [0.0; 3], None), thing(2, SKULL, [0.0; 3], None), thing(3, "Obj_Tree_A_01", [1.0, 0.0, 0.0], None)], groups: vec![Group { logic: "Gimmick_BoxBroken_Skulltula_ed23.logic.module.ain".to_string(), refs: vec![1, 2] }] };
        assert_eq!(claimed_for(&s, &[], 1, ""), ["AiGroup Gimmick_BoxBroken_Skulltula_ed23.logic.module.ain"]);
        assert!(claimed_for(&s, &[], 3, "").is_empty());
        let e: Json = ootrr_core::json::parse(r#"[{"id":"kf-1","to":[0,0,0],"container":"tree","attach_hash":"3"}]"#).unwrap();
        let es: &[Json] = e.as_arr().unwrap();
        assert!(claimed_for(&s, es, 3, "kf-1").is_empty());
        assert_eq!(claimed_for(&s, es, 3, "kf-2"), ["pool spot kf-1"]);
        let n: Option<(&Thing, f64, &str, Vec<String>)> = nearest(&s, es, [0.5, 0.0, 0.0], Some("tree"), "kf-2");
        assert_eq!(n.map(|x| (x.0.hash, x.2, x.3.len())), Some((3, "tree", 1)));
        assert!(nearest(&s, es, [0.5, 0.0, 0.0], Some("tree"), "kf-1").is_some_and(|x| x.3.is_empty()));
        assert!(nearest(&s, es, [50.0, 0.0, 0.0], None, "kf-2").is_none());
    }

    #[test]
    fn free_pool_attach_rules_need_no_vanilla_hash() {
        let s: Site = Site { things: vec![thing(1, "Obj_BrokenBox_A_01", [5.0, 0.0, 0.0], Some(2)), thing(3, "Obj_Tree_A_01", [9.0, 0.0, 0.0], Some(2))], groups: Vec::new() };
        let pool: Json = ootrr_core::json::parse(r#"[{"id":"a","to":[5,0,0],"container":"crate","attach_hash":"1"}]"#).unwrap();
        let ps: &[Json] = pool.as_arr().unwrap();
        let mine: gs::Spot = gs::spot_of(&ps[0]).unwrap();
        let mut errs: Vec<String> = Vec::new();
        assert_eq!(attach_rules(&s, ps, &mine, "a", &mut errs), Some([5.0, 0.0, 0.0]));
        assert!(errs.is_empty(), "{errs:?}");
        assert_eq!(attach_rules(&s, ps, &mine, "b", &mut errs), Some([5.0, 0.0, 0.0]));
        assert!(errs[0].contains("already taken by pool spot a"), "{errs:?}");
        let tree: gs::Spot = gs::spot_of(&ootrr_core::json::parse(r#"{"to":[0,0,0],"container":"crate","attach_hash":"3"}"#).unwrap()).unwrap();
        let mut errs: Vec<String> = Vec::new();
        attach_rules(&s, ps, &tree, "", &mut errs);
        assert!(errs[0].contains("is Obj_Tree_A_01, not a crate"), "{errs:?}");
        let ghost: gs::Spot = gs::spot_of(&ootrr_core::json::parse(r#"{"to":[0,0,0],"container":"tree","attach_hash":"99"}"#).unwrap()).unwrap();
        let mut errs: Vec<String> = Vec::new();
        assert_eq!(attach_rules(&s, ps, &ghost, "", &mut errs), None);
        assert!(errs[0].contains("no actor of this map"), "{errs:?}");
        let plain: gs::Spot = gs::spot_of(&ootrr_core::json::parse(r#"{"to":[0,0,0]}"#).unwrap()).unwrap();
        assert_eq!(attach_rules(&s, ps, &plain, "", &mut Vec::new()), None);
        assert_eq!(room_at(&s, [6.0, 0.0, 0.0]), Some(2));
    }

    #[test]
    fn areas_map_to_their_maps_and_files_and_a_map_to_its_main_area() {
        let c: Vec<Class> = classes();
        let kf: &str = "Banc/KokiriForest/KokiriForest_Child_Static.bcett.byml.zs";
        let hf: &str = "Banc/HyruleField/HyruleField_Dynamic.bcett.byml.zs";
        let idx: Index = Index { skulls: vec![skull(2, kf, "KokiriForest_Child", None), skull(4, kf, "KokiriForest_Child", None), skull(5, hf, "HyruleField", Some(1))], notes: Vec::new() };
        let maps: BM<String, Vec<String>> = area_maps(&idx, &c);
        assert_eq!(maps.get("KF").map(Vec::as_slice), Some(&["KokiriForest_Child".to_string()][..]));
        let files: BM<String, BS<String>> = area_files(&idx, &c);
        assert!(files.get("HF").is_some_and(|f| f.contains("Banc/HyruleField/HyruleField_Static.bcett.byml.zs") && f.contains(hf)));
        let both: Vec<String> = vec![kf.to_string(), hf.to_string()];
        assert_eq!(map_areas(&idx, &c, &both), ["KF", "HF"]);
        assert!(map_areas(&idx, &c, &["Banc/X/X_Static.bcett.byml.zs".to_string()]).is_empty());
        assert!(soil(&c[1]) && !soil(&c[0]));
    }

    #[test]
    fn the_height_rules_follow_the_logic_rule() {
        let run = |r: Option<&str>, c: bool, h: Option<f64>| {
            let mut o: Said = Said::default();
            height_rules(r, c, h, &mut o);
            o
        };
        assert!(run(None, false, Some(1.0)).warnings.is_empty());
        assert!(run(None, false, Some(3.0)).warnings[0].contains("may need a tool its logic rule (True) does not list"));
        assert!(run(Some("can_get_night_gs"), false, Some(3.0)).warnings[0].contains("(can_get_night_gs)"));
        assert!(run(Some("can_use(Hookshot)"), false, Some(1.0)).warnings[0].contains("Hookshot its logic rule needs is not needed"));
        assert!(run(Some("(can_use(Boomerang) or can_use(Hookshot)) and can_get_night_gs"), false, Some(5.0)).warnings.is_empty());
        assert!(run(None, true, Some(2.5)).errors[0].contains("stand on a floor"));
        assert!(run(None, false, None).warnings[0].contains("no walkable floor"));
    }

    #[test]
    fn a_wall_spot_measures_the_floor_a_step_out_from_the_wall() {
        let near = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9);
        assert!(near(wall_foot([10.0, 5.0, 20.0], 0.0), [10.0, 5.0, 20.6]));
        assert!(near(wall_foot([10.0, 5.0, 20.0], 90.0), [10.6, 5.0, 20.0]));
        assert!(near(wall_foot([10.0, 5.0, 20.0], 180.0), [10.0, 5.0, 19.4]));
        assert!(near(wall_foot([0.0, 0.0, 0.0], 270.0), [-0.6, 0.0, 0.0]));
        let lip: f64 = 5.0;
        let ys: [f64; 3] = [0.0, lip, 9.0];
        assert_eq!(highest(&ys, lip + FLOOR_SLACK, false), Some(lip));
        assert_eq!(highest(&ys, lip - WALL_DROP, true), Some(0.0));
        assert_eq!(highest(&[lip - WALL_DROP], lip - WALL_DROP, true), None);
        assert_eq!(highest(&[lip - WALL_DROP], lip - WALL_DROP, false), Some(lip - WALL_DROP));
        assert_eq!(highest(&[], 1.0, false), None);
    }

    #[test]
    fn rooms_and_decoys_come_from_the_map() {
        let s: Site = Site { things: vec![thing(1, "X", [0.0, 0.0, 0.0], Some(4)), thing(2, "Y", [100.0, 0.0, 0.0], Some(5))], groups: Vec::new() };
        assert_eq!(room_at(&s, [3.0, 1.0, 0.0]), Some(4));
        assert_eq!(room_at(&s, [96.0, 1.0, 0.0]), Some(5));
        assert!(!decoy("Banc/KokiriForest/KokiriForest_Child_Static.bcett.byml.zs"));
        assert!(decoy("Banc/DodongoCavern/DodongoCavern_Static.bcett.byml.zs"));
        assert_eq!(siblings("Banc/A/A_Static.bcett.byml.zs"), ["Banc/A/A_Static.bcett.byml.zs", "Banc/A/A_Dynamic.bcett.byml.zs"]);
    }
}
