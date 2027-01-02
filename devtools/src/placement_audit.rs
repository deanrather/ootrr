use std::collections::BTreeMap as BM;
use std::fs;
use std::path::{Path as P, PathBuf as PB};

use ootrr_core::byml::Node;
use ootrr_core::enemy_rando::data::{self as ed, Age, Anchor, Dies, Kind, Offer, Placement, Source, Spot};
use ootrr_core::enemy_rando::plan;
use ootrr_core::error::{Error, Res};
use ootrr_core::json::Json;
use ootrr_core::zs::Zs;

use crate::air::{Span, Wall};
use crate::body::{Place, Places};
use crate::cli::{Ask, No, Said, Shelf, said};
use crate::diff::KINDS;
use crate::horde::{ARRIVAL_ANCHOR, ARRIVAL_NAMES};
use crate::land::Land;
use crate::library::Library;
use crate::links::hash;
use crate::maps::vec3;
use crate::mat::{M3, V3, euler};
use crate::opts::Opts;
use crate::names::Names;
use crate::no_spawn::{self, Zone};
use crate::reach::{MARGIN, Reach};
use crate::sound::{self, Found, Site, Stand};
use crate::water::{self, Pool};

const EXIT: &str = "FieldAndDungeonEntranceEventRequestActor";
const PAST_EXIT: &str = "FieldDungeonEntranceGo";
const EXIT_SPAN: Span = [[-1.0; 3], [1.0; 3]];
const EXIT_AREA: &str = "Area_6674";
const DROP_BAN: &str = "ForbiddenCreateDropArea";
const DROP_SPAN: Span = [[-0.5; 3], [0.5; 3]];
const AREA_SENSOR: f64 = 0.40;
const LINK_RADIUS_CHILD: f64 = 0.23;
const LINK_RADIUS_ADULT: f64 = 0.35;
const SEEDS: [&str; 14] = ["Enemy_", "Obj_TBox", "StartPos", "Obj_Pot", "Door_", "Obj_WarpPoint", "Obj_SignBoard", "Obj_GossipStone", "Obj_LiftRock", "Obj_Crate", "Obj_WoodBox", "Obj_Torch", "Item_", "Obj_Grass"];
const SEED_PARTS: [&str; 2] = ["Door", "Switch"];
pub const HANGS: f64 = 0.6;
pub const SWIM: f64 = 1.0;
pub const FILLS: usize = 64;
pub const SHOWN: usize = 400;

pub const FALSE_WATER: &str = "offers_water_where_none_is";
pub const FALSE_FLOOR: &str = "offers_floor_in_mid_air";
pub const FALSE_ROOF: &str = "offers_ceiling_where_none_is";
pub const FALSE_WALL: &str = "offers_wall_where_none_is";
pub const UNREAD: &str = "collision_not_read";
pub const GAP_NEAR: f64 = 2.0;
pub const DROWNED_FLOOR: &str = "floor_deep_under_water";
pub const NO_CHILD_WET: &str = "child_cannot_kill_it_under_water";
pub const NO_CHILD: &str = "child_cannot_kill_it";
pub const NO_ADULT: &str = "adult_cannot_kill_it";
pub const MISFIT: &str = "own_kind_does_not_fit_its_offers";
pub const SWAP_WALL: &str = "a_kind_it_may_become_is_in_collision";
pub const SWAP_KILL: &str = "a_kind_it_may_become_cannot_be_killed";
pub const NO_SPOT: &str = "no_spot";
pub const NO_KIND: &str = "kind_or_its_size_not_in_the_data";
pub const IN_NO_SPAWN: &str = "in_no_spawn";
pub const IN_DROP_BAN: &str = "in_drop_ban";

pub struct Ground {
    pub land: Land,
    pub pool: Option<Pool>,
    pub reach: Reach,
    pub drop_ban: Vec<Wall>,
}

#[derive(Clone, Debug)]
pub struct Row {
    pub p: Placement,
    pub fill: Option<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct Verdict {
    pub codes: Vec<&'static str>,
    pub notes: Vec<String>,
}

fn link_stands(a: &Node) -> bool {
    let named = |k: &str| a.get(k).and_then(Node::as_str).unwrap_or("");
    let (actor, name): (&str, &str) = (named("Gyaml"), named("Name"));
    if actor == ARRIVAL_ANCHOR {
        return !name.starts_with(PAST_EXIT) && ARRIVAL_NAMES.iter().any(|n| name.starts_with(n));
    }
    SEEDS.iter().any(|s| actor.starts_with(s)) || actor.starts_with("Obj_") && SEED_PARTS.iter().any(|s| actor.contains(s))
}

fn seeds_of(docs: &[Node]) -> Vec<V3> {
    docs.iter().flat_map(|d| d.get("Actors").and_then(Node::as_arr).unwrap_or(&[])).filter(|a| link_stands(a)).filter_map(|a| vec3(a.get("Translate"))).filter(|p| p[0].abs() >= 0.01 || p[2].abs() >= 0.01).collect()
}

fn exits_of(docs: &[Node], places: &Places) -> Vec<Wall> {
    let mut out: Vec<Wall> = Vec::new();
    for g in docs.iter().flat_map(|d| d.get("AiGroups").and_then(Node::as_arr).unwrap_or(&[])) {
        let refs: Vec<(&str, u64, &Place)> = g.get("References").and_then(Node::as_arr).unwrap_or(&[]).iter().filter_map(|r| Some((r.get("Path")?.as_str()?, hash(r.get("Reference"))?))).filter_map(|(path, h)| Some((path, h, places.get(&h)?))).collect();
        for (path, _, _) in refs.iter().filter(|r| r.2.actor == EXIT) {
            let set: &str = path.rfind('/').map_or("", |i| &path[..=i]);
            let Some((_, h, p)) = refs.iter().find(|r| r.2.actor == "Area" && r.0.strip_prefix(set) == Some(EXIT_AREA)) else {
                continue;
            };
            let turn: M3 = euler(p.rotate);
            let mut wide: Place = (*p).clone();
            wide.scale = [0, 1, 2].map(|i| p.scale[i].abs() + AREA_SENSOR * (1.0 - turn[1][i].powi(2)).max(0.0).sqrt());
            out.push(if rounded(docs, *h) { Wall::round(*h, &wide) } else { Wall::of(*h, &wide, &EXIT_SPAN) });
        }
    }
    out
}

fn rounded(docs: &[Node], h: u64) -> bool {
    docs.iter().flat_map(|d| d.get("Actors").and_then(Node::as_arr).unwrap_or(&[])).filter(|a| hash(a.get("Hash")) == Some(h)).any(|a| a.get("Dynamic").is_some_and(|d| d.get("RigidBodyShapeType").is_some()))
}

pub fn ground_of(lib: &mut Library, names: &Names, variant: &str) -> Res<Ground> {
    let mut land: Land = crate::audit::land_for(lib, names, variant)?;
    land.all(lib);
    let pool: Option<Pool> = water::pool(lib, variant).ok();
    let docs: Vec<Node> = KINDS.iter().map(|k| lib.fs.view(&land.open.def.banc_rel(k))).collect::<Res<Vec<Node>>>()?;
    let exits: Vec<Wall> = exits_of(&docs, &land.open.places);
    let cell: f64 = Reach::cell_for(&land.solid);
    let radius: f64 = if variant.contains("_Adult") { LINK_RADIUS_ADULT } else { LINK_RADIUS_CHILD };
    let reach: Reach = Reach::boxed(&land.solid, pool.as_ref(), &seeds_of(&docs), &exits, cell, MARGIN, radius);
    let drop_ban: Vec<Wall> = land.open.places.iter().filter(|(_, p)| p.actor == DROP_BAN).map(|(h, p)| Wall::of(*h, p, &DROP_SPAN)).collect();
    Ok(Ground { land, pool, reach, drop_ban })
}

impl Ground {
    pub fn site(&self) -> Site<'_> {
        Site { solid: &self.land.solid, pool: self.pool.as_ref(), reach: &self.reach }
    }
}

pub fn fill_rows(dir: &P) -> Res<Vec<Row>> {
    let mut out: Vec<Row> = Vec::new();
    for i in 0..FILLS {
        let file: PB =dir.join(format!("{i}.tsv.zs"));
        if !file.is_file() {
            continue;
        }
        let raw: Vec<u8> = Zs::new().decompress(&fs::read(&file)?)?;
        let text: String = String::from_utf8(raw).map_err(|e| Error::Msg(format!("{}: invalid utf-8: {e}", file.display())))?;
        out.extend(ed::extra_rows(&text, &format!("{i}.tsv"))?.into_iter().map(|p| Row { p, fill: Some(i) }));
    }
    Ok(out)
}

pub fn base_rows(d: &ed::Data) -> Vec<Row> {
    d.placements.iter().filter(|p| p.scope == ed::Scope::Enemy).map(|p| Row { p: p.clone(), fill: None }).collect()
}

fn has(s: &Spot, a: Anchor) -> bool {
    s.offers.iter().any(|o| o.anchor == a)
}

pub fn water_here(site: &Site, at: V3) -> bool {
    sound::surface(site.pool, at).is_some()
}

pub fn under_here(site: &Site, at: V3) -> bool {
    site.pool.is_some_and(|p| p.under_water([at[0], at[1] + sound::FLAT, at[2]]))
}

pub fn stand_of(site: &Site, p: &Placement, s: &Spot) -> Stand {
    let drop: f64 = s.floor_drop.unwrap_or(0.0);
    let floor: bool = has(s, Anchor::Floor) || has(s, Anchor::Sand);
    if has(s, Anchor::Underwater) && under_here(site, p.pos) {
        Stand::Under
    } else if has(s, Anchor::WaterSurface) && water_here(site, p.pos) {
        Stand::Surface
    } else if has(s, Anchor::WaterSurface) && !floor && !has(s, Anchor::Air) {
        Stand::Surface
    } else if has(s, Anchor::Underwater) && !floor {
        Stand::Under
    } else if has(s, Anchor::Wall) && !floor && !has(s, Anchor::Air) && !has(s, Anchor::Ceiling) {
        Stand::Wall
    } else if has(s, Anchor::Ceiling) && !floor && !has(s, Anchor::Air) {
        Stand::Roof
    } else if drop > HANGS || !floor {
        Stand::Air
    } else {
        Stand::Floor
    }
}

fn any(w: &[Option<bool>]) -> bool {
    w.contains(&Some(true))
}

pub fn child_dies(k: &Kind) -> bool {
    let w: Dies = k.dies_by;
    any(&[w.sword, w.bomb, w.boomerang, w.slingshot, w.dins_fire, w.shield]) || k.dies_by_combo.iter().any(|c| c.iter().all(|x| matches!(*x, "sword" | "bomb" | "boomerang" | "slingshot" | "dins_fire" | "shield")))
}

pub fn adult_dies(k: &Kind) -> bool {
    let w: Dies = k.dies_by;
    any(&[w.sword, w.bomb, w.hammer, w.dins_fire, w.hookshot, w.shield, w.bow, w.fire_arrows]) || k.dies_by_combo.iter().any(|c| c.iter().all(|x| matches!(*x, "sword" | "bomb" | "hammer" | "dins_fire" | "hookshot" | "shield" | "bow" | "fire_arrows")))
}

pub fn fights_wet(k: &Kind, stand: Stand, water: bool, depth: Option<f64>) -> bool {
    let sinks: bool = k.anchors.contains(&Anchor::Underwater);
    let pooled: bool = water && matches!(stand, Stand::Surface | Stand::Under) && depth.is_none_or(|d| d >= SWIM);
    let drowned: bool = stand == Stand::Floor && !k.anchors.contains(&Anchor::WaterSurface) && depth.is_some_and(|d| d >= SWIM);
    (sinks && pooled) || drowned
}

pub fn kill_fault(k: &Kind, age: Age, wet: bool) -> Option<&'static str> {
    let child: bool = matches!(age, Age::Child | Age::Both);
    let adult: bool = matches!(age, Age::Adult | Age::Both);
    if child && wet {
        Some(NO_CHILD_WET)
    } else if child && !child_dies(k) {
        Some(NO_CHILD)
    } else if adult && !adult_dies(k) {
        Some(NO_ADULT)
    } else {
        None
    }
}

fn offer_faults(site: &Site, p: &Placement, s: &Spot, v: &mut Verdict) {
    let drop: f64 = s.floor_drop.unwrap_or(0.0);
    for o in &s.offers {
        let o: &Offer = o;
        let bad: Option<&'static str> = match o.anchor {
            Anchor::WaterSurface if !water_here(site, p.pos) => Some(FALSE_WATER),
            Anchor::Underwater if !under_here(site, p.pos) => Some(FALSE_WATER),
            Anchor::Floor | Anchor::Sand if drop > HANGS => Some(FALSE_FLOOR),
            Anchor::Ceiling if sound::hang_of(site.solid, p.pos).is_none() => Some(FALSE_ROOF),
            Anchor::Wall if sound::wall_of(site.solid, p.pos).is_none() => Some(FALSE_WALL),
            _ => None,
        };
        if let Some(code) = bad
            && !v.codes.contains(&code)
        {
            v.codes.push(code);
            v.notes.push(format!("{code}: the row offers {:?}", o.anchor));
        }
    }
}

pub fn swaps<'a>(d: &'a ed::Data, p: &Placement) -> Vec<&'a Kind> {
    if !p.can_be_swapped {
        return Vec::new();
    }
    d.placeable().into_iter().filter(|k| plan::age_fits(d, k, p, false) && ed::fit_why(k, p.spot.as_ref(), 1.0).is_ok() && plan::holds(d, k, p) && plan::rails(k, p)).collect()
}

pub fn check(site: &Site, d: &ed::Data, row: &Row, zones: &[Zone], drop_ban: &[Wall]) -> (Verdict, Option<Found>) {
    let p: &Placement = &row.p;
    let mut v: Verdict = Verdict::default();
    if let Some(z) = zones.iter().find(|z| z.matches(&p.map, p.age) && z.contains(p.pos)) {
        v.codes.push(IN_NO_SPAWN);
        v.notes.push(format!("{IN_NO_SPAWN}: {}", z.id));
    }
    if let Some(w) = drop_ban.iter().find(|w| w.holds(p.pos)) {
        v.codes.push(IN_DROP_BAN);
        v.notes.push(format!("{IN_DROP_BAN}: {}", w.hash));
    }
    let Some(s) = p.spot.as_ref() else {
        v.codes.push(NO_SPOT);
        return (v, None);
    };
    if let Some(gap) = site.solid.gap(p.pos[0], p.pos[2], GAP_NEAR) {
        v.codes.push(UNREAD);
        v.notes.push(format!("{UNREAD}: {gap}"));
        return (v, None);
    }
    let k: Option<&Kind> = d.kind(if row.fill.is_some() { plan::extra_kind_remap(&p.kind) } else { &p.kind });
    let stand: Stand = stand_of(site, p, s);
    let lift = |k: &Kind| -> f64 { if stand == Stand::Air { (d.lifted_on(&k.id, p) - p.pos[1]).max(0.0) } else { 0.0 } };
    let body: Option<(f64, f64)> = k.and_then(|k| crate::settle::size_of(k).map(|b| (b.0, b.1 + lift(k))));
    if body.is_none() && row.fill.is_some() {
        v.codes.push(NO_KIND);
        v.notes.push(format!("{NO_KIND}: {}", p.kind));
    }
    let found: Found = sound::judge(site, p.pos, stand, s.floor_drop.unwrap_or(0.0), body);
    for f in &found.faults {
        v.codes.push(f.code);
        v.notes.push(format!("{}: {}", f.code, f.note));
    }
    if stand == Stand::Surface && found.top.is_some_and(|w| w - p.pos[1] > sound::SURFACE) {
        let own: Found = sound::judge(site, p.pos, Stand::Air, 0.0, None);
        for f in &own.faults {
            if !v.codes.contains(&f.code) {
                v.codes.push(f.code);
                v.notes.push(format!("{}: at the place written down, {:.2} under the surface: {}", f.code, found.top.map_or(0.0, |w| w - p.pos[1]), f.note));
            }
        }
    }
    if found.moves {
        v.codes.push(sound::MOVING_FLOOR);
        v.notes.push(format!("{}: the floor under it is a thing that moves", sound::MOVING_FLOOR));
    }
    let own: bool = p.source == Source::Vanilla;
    if own {
        return (v, Some(found));
    }
    offer_faults(site, p, s, &mut v);
    if let Some(code) = sound::footing(site, p.pos, stand, &found) {
        v.codes.push(code);
        v.notes.push(format!("{code}: the ground under it at {:.2?}", found.foot.unwrap_or(p.pos)));
    }
    let under: Option<f64> = found.foot.and_then(|f| sound::depth_at(site, f));
    let depth: Option<f64> = if stand == Stand::Floor { under } else { found.depth };
    let water: bool = found.top.is_some();
    if stand == Stand::Floor && under.is_some_and(|w| w >= SWIM) {
        v.codes.push(DROWNED_FLOOR);
        v.notes.push(format!("{DROWNED_FLOOR}: its floor lies {:.2} under a water surface", under.unwrap_or(0.0)));
    }
    if let Some(k) = k {
        if let Some(code) = kill_fault(k, p.age, fights_wet(k, stand, water, depth)) {
            v.codes.push(code);
            v.notes.push(format!("{code}: {} at depth {}", k.id, depth.map_or("unknown".to_string(), |x| format!("{x:.2}"))));
        }
        if row.fill.is_some() && ed::fit_why(k, Some(s), 1.0).is_err() {
            v.codes.push(MISFIT);
        }
    }
    let mut walled: Vec<&str> = Vec::new();
    let mut deadly: Vec<&str> = Vec::new();
    for c in swaps(d, p) {
        let size: Option<(f64, f64)> = crate::settle::size_of(c);
        let hit: bool = match stand {
            Stand::Wall => false,
            Stand::Roof => size.is_some_and(|b| sound::judge(site, p.pos, stand, s.floor_drop.unwrap_or(0.0), Some(b)).faults.iter().any(|f| f.code == sound::IN_WALL)),
            _ => size.is_some_and(|b| sound::clips(&found.touches, b.0, b.1 + lift(c)).is_some()),
        };
        if hit {
            walled.push(c.id.as_str());
        }
        if kill_fault(c, p.age, fights_wet(c, stand, water, depth)).is_some() {
            deadly.push(c.id.as_str());
        }
    }
    if !walled.is_empty() {
        v.codes.push(SWAP_WALL);
        v.notes.push(format!("{SWAP_WALL}: {}", walled.join(", ")));
    }
    if !deadly.is_empty() {
        v.codes.push(SWAP_KILL);
        v.notes.push(format!("{SWAP_KILL}: {}", deadly.join(", ")));
    }
    (v, Some(found))
}

fn age_name(a: Age) -> &'static str {
    match a {
        Age::Child => "child",
        Age::Adult => "adult",
        Age::Both => "both",
    }
}

pub fn variants_for(lib: &Library, map: &str, age: &str) -> Vec<String> {
    if lib.def(map).is_ok() {
        return vec![map.to_string()];
    }
    let mut out: Vec<String> = Vec::new();
    for (a, v) in [("child", format!("{map}_Child")), ("adult", format!("{map}_Adult"))] {
        if (age == a || age == "both") && lib.def(&v).is_ok() {
            out.push(v);
        }
    }
    out
}

fn group_of(r: &Row) -> String {
    match (r.fill, r.p.source, r.p.origin) {
        (Some(_), _, _) => "fill".to_string(),
        (None, Source::Vanilla, _) => "vanilla".to_string(),
        (None, _, o) => format!("{o:?}").to_lowercase(),
    }
}

#[derive(Default)]
struct Tally {
    rows: usize,
    bad: usize,
    codes: BM<&'static str, usize>,
}

impl Tally {
    fn add(&mut self, codes: &[&'static str]) {
        self.rows += 1;
        if codes.iter().any(|c| *c != UNREAD) {
            self.bad += 1;
        }
        for c in codes {
            *self.codes.entry(c).or_default() += 1;
        }
    }

    fn json(&self) -> Json {
        let mut by: Json = Json::obj();
        for (c, n) in &self.codes {
            by.put(c, Json::Int(*n as i64));
        }
        Json::obj().with("rows", Json::Int(self.rows as i64)).with("bad", Json::Int(self.bad as i64)).with("by_code", by)
    }
}

fn probed(r: &Row, variant: &str, stand: Stand, v: &Verdict, f: Option<&Found>) -> Json {
    let near: Option<(f64, f64)> = f.and_then(|f| f.touches.iter().map(|t| (t.side, t.up)).min_by(|a, b| a.0.total_cmp(&b.0)));
    Json::obj()
        .with("id", r.p.id.as_str().into())
        .with("fill", r.fill.map_or(Json::Null, |n| Json::Int(n as i64)))
        .with("map", variant.into())
        .with("kind", r.p.kind.as_str().into())
        .with("pos", crate::target::vec(r.p.pos))
        .with("stand", format!("{stand:?}").as_str().into())
        .with("codes", Json::strs(v.codes.iter().copied()))
        .with("notes", Json::strs(v.notes.iter().map(String::as_str)))
        .with("foot", f.and_then(|x| x.foot).map_or(Json::Null, crate::target::vec))
        .with("head", f.map_or(Json::Null, |x| Json::Num(x.head)))
        .with("depth", f.and_then(|x| x.depth).map_or(Json::Null, Json::Num))
        .with("back", f.map_or(Json::Null, |x| Json::Int(x.back as i64)))
        .with("lost", f.map_or(Json::Null, |x| Json::Int(x.lost as i64)))
        .with("walked", f.map_or(Json::Null, |x| x.walked.into()))
        .with("seen", f.map_or(Json::Null, |x| x.seen.into()))
        .with("nearest_side", near.map_or(Json::Null, |n| Json::Num(n.0)))
        .with("nearest_up", near.map_or(Json::Null, |n| Json::Num(n.1)))
}

pub fn run(lib: &mut Library, names: &Names, d: &ed::Data, rows: &[Row], only: Option<&str>, probe: &[String], zones: &[Zone]) -> Res<Json> {
    let mut by_map: BM<String, Vec<usize>> = BM::new();
    let mut unknown: BM<String, usize> = BM::new();
    for (i, r) in rows.iter().enumerate() {
        let vs: Vec<String> = variants_for(lib, &r.p.map, age_name(r.p.age));
        if vs.is_empty() {
            *unknown.entry(r.p.map.clone()).or_default() += 1;
        }
        for v in vs {
            if only.is_none_or(|o| o == v || o == r.p.map) {
                by_map.entry(v).or_default().push(i);
            }
        }
    }
    let mut groups: BM<String, Tally> = BM::new();
    let mut maps: BM<String, BM<String, Tally>> = BM::new();
    let mut rooms: BM<(String, String, i64), Tally> = BM::new();
    let mut fails: Vec<Json> = Vec::new();
    let mut probes: Vec<Json> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let mut flood: Json = Json::obj();
    for (variant, list) in &by_map {
        let g: Ground = match ground_of(lib, names, variant) {
            Ok(g) => g,
            Err(e) => {
                notes.push(format!("{variant}: not checked, its collision can't be read: {e} ({} rows)", list.len()));
                continue;
            }
        };
        if let Some(gap) = g.land.solid.any_gap() {
            notes.push(format!("{variant}: {gap}"));
        }
        notes.extend(g.land.notes.iter().map(|n| format!("{variant}: {n}")));
        flood.put(variant, Json::obj().with("seeds", Json::Int(g.reach.seeds as i64)).with("nodes", Json::Int(g.reach.nodes as i64)).with("cell", Json::Num(g.reach.cell)).with("capped", g.reach.capped.into()));
        eprintln!("audit-placements: {variant}: {} rows, {} seeds, {} nodes", list.len(), g.reach.seeds, g.reach.nodes);
        let site: Site = g.site();
        for i in list {
            let r: &Row = &rows[*i];
            let (v, found): (Verdict, Option<Found>) = check(&site, d, r, zones, &g.drop_ban);
            let grp: String = group_of(r);
            groups.entry(grp.clone()).or_default().add(&v.codes);
            maps.entry(grp.clone()).or_default().entry(variant.clone()).or_default().add(&v.codes);
            if let Some(room) = r.p.room {
                rooms.entry((grp.clone(), variant.clone(), room)).or_default().add(&v.codes);
            }
            if probe.iter().any(|w| r.p.id.ends_with(w.as_str())) {
                let stand: Stand = r.p.spot.as_ref().map_or(Stand::Floor, |s| stand_of(&site, &r.p, s));
                probes.push(probed(r, variant, stand, &v, found.as_ref()));
            }
            if !v.codes.iter().any(|c| *c != UNREAD) {
                continue;
            }
            let f: Json = Json::obj()
                .with("id", r.p.id.as_str().into())
                .with("fill", r.fill.map_or(Json::Null, |n| Json::Int(n as i64)))
                .with("group", grp.as_str().into())
                .with("map", variant.as_str().into())
                .with("room", r.p.room.map_or(Json::Null, Json::Int))
                .with("age", age_name(r.p.age).into())
                .with("kind", r.p.kind.as_str().into())
                .with("pos", crate::target::vec(r.p.pos))
                .with("codes", Json::strs(v.codes.iter().copied()))
                .with("notes", Json::strs(v.notes.iter().map(String::as_str)))
                .with("back", found.as_ref().map_or(Json::Null, |x| Json::Int(x.back as i64)))
                .with("walked", found.as_ref().map_or(Json::Null, |x| x.walked.into()))
                .with("seen", found.as_ref().map_or(Json::Null, |x| x.seen.into()));
            fails.push(f);
        }
    }
    for (m, n) in &unknown {
        notes.push(format!("{m}: {n} rows on no map the game has collision for"));
    }
    let mut gj: Json = Json::obj();
    for (g, t) in &groups {
        gj.put(g, t.json());
    }
    let mut mj: Json = Json::obj();
    for (g, by) in &maps {
        let mut one: Json = Json::obj();
        for (m, t) in by {
            one.put(m, t.json());
        }
        mj.put(g, one);
    }
    let mut worst: Vec<(&(String, String, i64), &Tally)> = rooms.iter().filter(|(_, t)| t.bad > 0).collect();
    worst.sort_by(|a, b| b.1.bad.cmp(&a.1.bad).then(a.0.cmp(b.0)));
    let rj: Vec<Json> = worst.iter().map(|(k, t)| Json::obj().with("group", k.0.as_str().into()).with("map", k.1.as_str().into()).with("room", Json::Int(k.2)).with("rows", Json::Int(t.rows as i64)).with("bad", Json::Int(t.bad as i64))).collect();
    let bad: usize = groups.iter().filter(|(g, _)| g.as_str() != "vanilla").map(|(_, t)| t.bad).sum();
    let checked: usize = groups.values().map(|t| t.rows).sum();
    Ok(Json::obj().with("bad", Json::Int(bad as i64)).with("checked", Json::Int(checked as i64)).with("groups", gj).with("maps", mj).with("rooms", Json::Arr(rj)).with("flood", flood).with("failures", Json::Arr(fails)).with("probes", Json::Arr(probes)).with("notes", Json::strs(notes.iter().map(String::as_str))))
}

pub fn cli(s: &mut Shelf, o: &Opts) -> Ask<Said> {
    if o.fills.is_none() && !o.all {
        return Err(No::from("audit-placements needs --fills <folder of N.tsv.zs>, --all for the placements built into this tool, or both".to_string()));
    }
    let d: &ed::Data = ed::data()?;
    let mut rows: Vec<Row> = Vec::new();
    if let Some(dir) = &o.fills {
        rows.extend(fill_rows(dir)?);
    }
    if o.all {
        rows.extend(base_rows(d));
    }
    if let Some(kind) = &o.who {
        if d.kind(kind).is_none() {
            return Err(No::from(format!("{kind} is no enemy kind of this tool")));
        }
        for r in &mut rows {
            r.p.kind = kind.clone();
            r.p.source = Source::Extra;
        }
    }
    let only: Option<String> = o.map.clone();
    let zones: Vec<Zone> = match crate::editor::data_dir(None) {
        Some(data) => no_spawn::load_dir(&data).map_err(|e| No::from(e.msg))?,
        None => return Err(No::from("audit-placements needs the data folder for its no-spawn zones: run it from the repo or set OOTRR_DATA_DIR".to_string())),
    };
    let full: Json = run(&mut s.lib, &s.names, d, &rows, only.as_deref(), &o.words, &zones)?;
    if let Some(out) = &o.out {
        fs::write(out, format!("{}\n", full.pretty())).map_err(|e| No::from(format!("{}: {e}", out.display())))?;
    }
    let bad: i64 = full.get("bad").and_then(Json::as_i64).unwrap_or(0);
    let checked: i64 = full.get("checked").and_then(Json::as_i64).unwrap_or(0);
    let all: &[Json] = full.get("failures").and_then(Json::as_arr).unwrap_or(&[]);
    let shown: Vec<Json> = all.iter().take(o.count.unwrap_or(SHOWN)).cloned().collect();
    let j: Json = Json::obj()
        .with("line", format!("{bad} bad non-vanilla placements, of {checked} rows checked").as_str().into())
        .with("bad", Json::Int(bad))
        .with("groups", full.get("groups").cloned().unwrap_or(Json::Null))
        .with("rooms", Json::Arr(full.get("rooms").and_then(Json::as_arr).unwrap_or(&[]).iter().take(30).cloned().collect()))
        .with("failures_shown", Json::Int(shown.len() as i64))
        .with("failures", Json::Arr(shown))
        .with("probes", full.get("probes").cloned().unwrap_or(Json::Null))
        .with("notes", full.get("notes").cloned().unwrap_or(Json::Null));
    said(j, bad == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(id: &str) -> &'static Kind {
        ed::data().unwrap().kind(id).unwrap()
    }

    fn spot(offers: &[(Anchor, f64, f64)]) -> Spot {
        Spot { offers: offers.iter().map(|o| Offer { anchor: o.0, space: ed::Space { clear_radius: Some(o.1), headroom: Some(o.2) } }).collect(), floor_drop: Some(0.0), water_depth: None, nearest_open: None, has_voids: Some(false), offers_from: "point".to_string(), water_near: Some(false), measured: None }
    }

    #[test]
    fn audit_a_shell_blade_in_deep_water_has_no_child_kill_and_one_in_a_puddle_or_on_land_has() {
        let k: &Kind = kind("Enemy_ShellBlade");
        assert!(fights_wet(k, Stand::Under, true, Some(2.4)));
        assert!(fights_wet(k, Stand::Surface, true, Some(2.447)));
        assert!(fights_wet(k, Stand::Under, true, None));
        assert_eq!(kill_fault(k, Age::Both, true), Some(NO_CHILD_WET));
        assert_eq!(kill_fault(k, Age::Child, true), Some(NO_CHILD_WET));
        assert_eq!(kill_fault(k, Age::Adult, true), None);
        assert!(!fights_wet(k, Stand::Under, true, Some(0.5)));
        assert!(!fights_wet(k, Stand::Under, false, None));
        assert!(!fights_wet(k, Stand::Floor, false, None));
        assert_eq!(kill_fault(k, Age::Both, false), None);
    }

    #[test]
    fn audit_a_floor_kind_on_a_drowned_floor_fights_wet_and_a_water_walker_does_not() {
        assert!(fights_wet(kind("Enemy_Stalfos"), Stand::Floor, false, Some(3.0)));
        assert!(!fights_wet(kind("Enemy_Stalfos"), Stand::Floor, false, Some(0.4)));
        assert!(!fights_wet(kind("Enemy_C_TektiteBlue"), Stand::Surface, true, Some(3.0)));
        assert!(!fights_wet(kind("Enemy_Octorok"), Stand::Surface, true, Some(3.0)));
    }

    #[test]
    fn audit_the_planner_gives_a_child_no_sinking_kind_on_water_but_keeps_the_game_s_own() {
        let d: &ed::Data = ed::data().unwrap();
        let blade: &Kind = kind("Enemy_ShellBlade");
        let mut p: Placement = d.placements.iter().find(|p| p.spot.is_some()).unwrap().clone();
        p.source = Source::Extra;
        p.kind = "Enemy_Octorok".to_string();
        p.spot = Some(spot(&[(Anchor::Underwater, 9.0, 9.0)]));
        for (age, fits) in [(Age::Child, false), (Age::Both, false), (Age::Adult, true)] {
            p.age = age;
            assert_eq!(plan::age_fits(d, blade, &p, false), fits, "{age:?}");
        }
        p.age = Age::Both;
        p.spot.as_mut().unwrap().water_depth = Some(0.5);
        assert!(plan::age_fits(d, blade, &p, false));
        p.spot.as_mut().unwrap().water_depth = None;
        p.source = Source::Vanilla;
        p.kind = "Enemy_ShellBlade".to_string();
        assert!(plan::age_fits(d, blade, &p, false));
        p.kind = "Enemy_Octorok".to_string();
        assert!(!plan::age_fits(d, blade, &p, false));
        p.source = Source::Extra;
        p.spot = Some(spot(&[(Anchor::Floor, 9.0, 9.0)]));
        assert!(plan::age_fits(d, blade, &p, false));
    }

    fn room() -> crate::solid::Solid {
        use crate::rules::made::{floor, quad, roof};
        let yes: u16 = crate::body::YES;
        let mut s: crate::solid::Solid = crate::solid::Solid::default();
        floor(&mut s, 10.0, 0.0, yes);
        roof(&mut s, 10.0, 6.0);
        quad(&mut s, [[10.0, 0.0, -10.0], [10.0, 0.0, 10.0], [10.0, 6.0, 10.0], [10.0, 6.0, -10.0]], yes, 3);
        quad(&mut s, [[-10.0, 0.0, 10.0], [-10.0, 0.0, -10.0], [-10.0, 6.0, -10.0], [-10.0, 6.0, 10.0]], yes, 3);
        quad(&mut s, [[-10.0, 0.0, -10.0], [10.0, 0.0, -10.0], [10.0, 6.0, -10.0], [-10.0, 6.0, -10.0]], yes, 3);
        quad(&mut s, [[10.0, 0.0, 10.0], [-10.0, 0.0, 10.0], [-10.0, 6.0, 10.0], [10.0, 6.0, 10.0]], yes, 3);
        s
    }

    fn judged(site: &Site, line: &str) -> Verdict {
        let p: Placement = ed::extra_rows(line, "test").unwrap().pop().unwrap();
        check(site, ed::data().unwrap(), &Row { p, fill: Some(0) }, &[], &[]).0
    }

    #[test]
    fn feat_no_spawn_zone_flags_audit_rows() {
        let s: crate::solid::Solid = room();
        let r: Reach = Reach::of(&s, None, &[[0.0, 0.0, 0.0]], crate::reach::CELL);
        let site: Site = Site { solid: &s, pool: None, reach: &r };
        let set: crate::settle::Settled = crate::settle::settle(&site, kind("Enemy_Wolfos"), false, [2.0, 0.0, 3.0], 0.0, false).unwrap();
        let p: Placement = ed::extra_rows(&crate::settle::line_of("t", "NoSuchMap", Some(0), "adult", "Enemy_Wolfos", &set), "test").unwrap().pop().unwrap();
        let codes = |map: &str, age: &str, x: f64| {
            let z: Zone = no_spawn::tests::zone(map, age, [x, 0.0, 3.0], [1.0, 1.0, 1.0], 0.0);
            check(&site, ed::data().unwrap(), &Row { p: p.clone(), fill: Some(0) }, &[z], &[]).0.codes
        };
        assert_eq!(codes("NoSuchMap", "adult", 2.0), [IN_NO_SPAWN]);
        assert!(codes("NoSuchMap", "child", 2.0).is_empty());
        assert!(codes("OtherMap", "adult", 2.0).is_empty());
        assert!(codes("NoSuchMap", "adult", 5.0).is_empty());
    }

    #[test]
    fn audit_the_row_the_gate_writes_passes_this_check_and_the_same_row_in_the_wall_does_not() {
        let s: crate::solid::Solid = room();
        let r: Reach = Reach::of(&s, None, &[[0.0, 0.0, 0.0]], crate::reach::CELL);
        let site: Site = Site { solid: &s, pool: None, reach: &r };
        for (id, at) in [("Enemy_Wolfos", [2.0, 0.0, 3.0]), ("Enemy_Keese", [2.0, 1.5, 3.0]), ("Enemy_Skulltula", [2.0, 4.0, 3.0]), ("Enemy_Skullwalltula", [8.0, 0.0, 0.0])] {
            let set: crate::settle::Settled = crate::settle::settle(&site, kind(id), false, at, 0.0, false).unwrap();
            let v: Verdict = judged(&site, &crate::settle::line_of("t", "NoSuchMap", Some(0), "adult", id, &set));
            assert!(v.codes.is_empty(), "{id}: {:?} {:?}", v.codes, v.notes);
        }
        let mut wolf: crate::settle::Settled = crate::settle::settle(&site, kind("Enemy_Wolfos"), false, [2.0, 0.0, 3.0], 0.0, false).unwrap();
        wolf.at = [9.9, 0.0, 3.0];
        assert!(judged(&site, &crate::settle::line_of("t", "NoSuchMap", Some(0), "adult", "Enemy_Wolfos", &wolf)).codes.contains(&sound::IN_WALL));
        wolf.at = [14.0, 0.0, 3.0];
        assert!(judged(&site, &crate::settle::line_of("t", "NoSuchMap", Some(0), "adult", "Enemy_Wolfos", &wolf)).codes.contains(&sound::NO_FLOOR));
    }

    #[test]
    fn bug_an_exit_is_the_area_set_with_its_request_and_no_other_of_the_group() {
        let table = |v: Vec<(&str, Node)>| Node::Map(v.into_iter().map(|(k, n)| (k.to_string(), n)).collect());
        let refer = |path: &str, h: u64| table(vec![("Path", Node::Str(path.into())), ("Reference", Node::U64(h))]);
        let group = |r: Vec<Node>| table(vec![("References", Node::Arr(r))]);
        let round: Node = table(vec![("Hash", Node::U64(5)), ("Dynamic", table(vec![("RigidBodyShapeType", Node::I32(2))]))]);
        let arena: Node = group(vec![refer("Area_2e30", 1), refer("Request_7c30", 2)]);
        let castle: Node = group(vec![refer("Area_a07f", 1), refer("_38f9/Area_6674", 3), refer("_38f9/Request_57cf", 2)]);
        let twins: Node = group(vec![refer("_a/Area_6674", 4), refer("_b/Area_6674", 5), refer("_a/Request_57cf", 2), refer("_b/Request_57cf", 2)]);
        let docs: [Node; 1] = [table(vec![("Actors", Node::Arr(vec![round])), ("AiGroups", Node::Arr(vec![arena, castle, twins]))])];
        let put = |actor: &str, rotate: V3| Place { actor: actor.to_string(), at: [0.0; 3], rotate, scale: [2.0; 3] };
        let places: Places = [(1, put("Area", [0.0; 3])), (2, put(EXIT, [0.0; 3])), (3, put("Area", [0.0; 3])), (4, put("Area", [0.0, 0.0, std::f64::consts::FRAC_PI_2])), (5, put("Area", [0.0; 3]))].into_iter().collect();
        let got: Vec<Wall> = exits_of(&docs, &places);
        assert_eq!(got.iter().map(|w| w.hash).collect::<Vec<u64>>(), [3, 4, 5]);
        for w in &got[..2] {
            assert!(w.holds([2.39, 1.99, 2.39]) && !w.holds([2.41, 0.0, 0.0]) && !w.holds([0.0, 2.01, 0.0]));
        }
        assert!(got[2].holds([2.35, 1.99, 0.0]) && !got[2].holds([2.0, 0.0, 2.0]));
    }

    fn jabu() -> Option<Ground> {
        let root: String = std::env::var(crate::opts::ENV).ok()?;
        let mut lib: Library = Library::open(crate::files::Files::folder(P::new(&root)).ok()?, Vec::new()).ok()?;
        ground_of(&mut lib, &Names::load().ok()?, "InsideJabuJabuBelly").ok()
    }

    fn jabu_row(id: &str, room: i64, kind: &str, at: V3) -> String {
        format!("extra/horde/InsideJabuJabuBelly/{id}\tInsideJabuJabuBelly\t{room}\tboth\t{kind}\t{}\t{}\t{}\t0\t0\twater_surface,0.5,2", at[0], at[1], at[2])
    }

    #[test]
    fn audit_the_jabu_jabu_rows_a_player_reported_fail_and_the_gate_refuses_their_places() {
        let Some(g) = jabu() else {
            println!("SKIPPED: the reported rows need the game files in OOTRR_ROMFS");
            return;
        };
        let site: Site = g.site();
        let octo: &Kind = kind("Enemy_Octorok");
        let walled: [(&str, i64, V3, &str); 6] = [
            ("0023", 5, [42.935, 99.493, -58.264], sound::BEHIND),
            ("0022", 5, [43.005, 99.493, -54.633], sound::IN_WALL),
            ("0027", 5, [43.245, 99.493, -52.143], sound::IN_WALL),
            ("0063", 18, [-8.394, 73.709, -39.357], sound::BEHIND),
            ("0021", 5, [32.603, 99.493, -41.72], sound::BEHIND),
            ("0058", 5, [37.365, 99.493, -48.916], sound::BEHIND),
        ];
        for (id, room, at, code) in walled {
            let v: Verdict = judged(&site, &jabu_row(id, room, "Enemy_Octorok", at));
            assert!(v.codes.contains(&code), "{id}: {:?}", v.codes);
            assert!(crate::settle::settle(&site, octo, true, at, at[1], true).is_err(), "{id}");
        }
        let deep: V3 = [-13.789, 73.709, -42.44];
        let blade: Verdict = judged(&site, &jabu_row("0038", 18, "Enemy_ShellBlade", deep));
        assert!(blade.codes.contains(&NO_CHILD_WET), "{:?}", blade.codes);
        assert_eq!(crate::settle::settle(&site, kind("Enemy_ShellBlade"), true, deep, deep[1], true).unwrap_err(), crate::settle::CHILD_WET);
        let own: Verdict = judged(&site, &jabu_row("0038", 18, "Enemy_Octorok", deep));
        assert!(own.codes.is_empty(), "{:?}", own.codes);
    }

    #[test]
    fn fills_of_jabu_jabu_as_shipped_hold_no_row_this_check_fails() {
        let Some(g) = jabu() else {
            println!("SKIPPED: the shipped fills need the game files in OOTRR_ROMFS");
            return;
        };
        let site: Site = g.site();
        let d: &ed::Data = ed::data().unwrap();
        let rows: Vec<Row> = fill_rows(&P::new(env!("CARGO_MANIFEST_DIR")).join("../data/enemy_extras")).unwrap();
        let mine: Vec<&Row> = rows.iter().filter(|r| r.p.map == "InsideJabuJabuBelly").collect();
        assert!(mine.len() > 100, "{}", mine.len());
        let bad: Vec<String> = mine.iter().filter_map(|r| Some(check(&site, d, r, &[], &[]).0).filter(|v| v.codes.iter().any(|c| *c != UNREAD)).map(|v| format!("{:?} {} {:?}", r.fill, r.p.id, v.codes))).collect();
        assert!(bad.is_empty(), "{} of {}: {:?}", bad.len(), mine.len(), bad.iter().take(5).collect::<Vec<&String>>());
        assert!(mine.iter().all(|r| r.p.age == Age::Adult || r.p.spot.as_ref().is_none_or(|s| !s.offers.iter().any(|o| o.anchor == Anchor::Underwater))));
    }

    #[test]
    fn audit_the_child_and_adult_weapon_lists_agree_with_the_planner_on_dry_floor() {
        let d: &ed::Data = ed::data().unwrap();
        let mut p: Placement = d.placements.iter().find(|p| p.spot.is_some()).unwrap().clone();
        p.source = Source::Extra;
        p.spot = Some(spot(&[(Anchor::Floor, 9.0, 9.0)]));
        for k in d.placeable() {
            p.age = Age::Child;
            assert_eq!(child_dies(k), plan::age_fits(d, k, &p, false), "{}", k.id);
            p.age = Age::Adult;
            assert_eq!(adult_dies(k), plan::age_fits(d, k, &p, false), "{}", k.id);
        }
    }
}
