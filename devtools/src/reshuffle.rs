use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet as BS, HashMap as HM};
use std::path::Path as P;
use std::time::{SystemTime as ST, UNIX_EPOCH as EPOCH};

use ootrr_core::byml::{Byml, Node};
use ootrr_core::difficulty::ambush::euler;
use ootrr_core::difficulty::extras::room as room_of;
use ootrr_core::difficulty::moving_ground::Movers;
use ootrr_core::enemy_rando::data as ed;
use ootrr_core::enemy_rando::point_spot::r3;
use ootrr_core::error::Res;
use ootrr_core::json::Json;
use ootrr_core::romfs::Romfs;

use crate::cli::{Ask, No, Said, Shelf, said};
use crate::diff::{KINDS, hash_of};
use crate::horde::{self, Ask as HAsk, Foe, Plan, SHARES, Spot, Tally};
use crate::library::Library;
use crate::maps::{Def, vec3};
use crate::names::Names;
use crate::no_spawn::{self, Zone};
use crate::placement_audit as pa;
use crate::settle;
use crate::opts::Opts;
use crate::place::{age_of, base_of};

pub const TIMES: usize = 10;
pub const HORDE: &str = "extra/horde/";
pub const OTHERS: [&str; 2] = ["hand", "special"];
pub const MOST: usize = 100_000;

pub struct Job {
    pub variant: String,
    pub target: Option<usize>,
    pub seed: String,
    pub stamp: String,
}

pub struct Out {
    pub summary: Json,
    pub batch: Json,
}

fn text<'a>(r: &'a Json, k: &str) -> &'a str {
    r.get(k).and_then(Json::as_str).unwrap_or("")
}

fn age(r: &Json) -> &str {
    r.get("age").and_then(Json::as_str).unwrap_or("both")
}

pub fn covers(row: &str, age: &str) -> bool {
    row == age || row == "both" || age == "both"
}

pub fn mine(r: &Json, base: &str, age: &str) -> bool {
    text(r, "origin") == "generated" && text(r, "map") == base && self::age(r) == age
}

pub fn other(r: &Json, base: &str, age: &str) -> bool {
    OTHERS.contains(&text(r, "origin")) && text(r, "map") == base && covers(self::age(r), age)
}

pub fn random_count(target: usize, goal: usize, hand: usize, special: usize) -> usize {
    if goal == 0 { 0 } else { target.saturating_sub(goal + hand + special) }
}

pub fn skipped(kept: usize) -> String {
    let mut s: String = "the generator skips this map (a town, a peaceful map, a variant of a map, or no walk mesh), so nothing is deleted and nothing placed".to_string();
    if kept > 0 {
        s += &format!(": its {kept} generated rows stay as they are");
    }
    s
}

pub fn ids(kept: &BS<&str>, variant: &str, n: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut i: usize = 0;
    while out.len() < n {
        i += 1;
        let id: String = format!("{HORDE}{variant}/{i:04}");
        if !kept.contains(id.as_str()) {
            out.push(id);
        }
    }
    out
}

fn num3(p: [f32; 3]) -> Json {
    Json::Arr(p.iter().map(|v| Json::Num(r3(*v as f64))).collect())
}

pub fn row(id: &str, base: &str, age: &str, s: &Spot, spot: Json, stamp: &str) -> Json {
    Json::obj()
        .with("id", id.into())
        .with("hash", Json::Null)
        .with("source", "extra".into())
        .with("origin", "generated".into())
        .with("setting", "more_enemies".into())
        .with("shuffle", Json::Bool(true))
        .with("map", base.into())
        .with("room", s.room.map_or(Json::Null, |r| Json::Int(r as i64)))
        .with("age", age.into())
        .with("kind", s.gyaml.as_str().into())
        .with("scale", Json::Null)
        .with("scope", "enemy".into())
        .with("pos", num3(s.at))
        .with("rot_y", Json::Num(r3(s.turn.unwrap_or(euler(0.0, s.yaw)[1]) as f64)))
        .with("spot", spot)
        .with("drop", Json::obj().with("location", Json::Null))
        .with("can_be_swapped", Json::Bool(true))
        .with("always", Json::Bool(false))
        .with("generated", stamp.into())
}

pub fn batch(version: &str, gone: &[(String, Json)], added: Vec<Json>) -> Json {
    let mut ops: Vec<Json> = gone.iter().map(|(id, rev)| Json::obj().with("op", "delete".into()).with("id", id.as_str().into()).with("rev", rev.clone())).collect();
    ops.extend(added.into_iter().map(|r| Json::obj().with("op", "add".into()).with("record", r)));
    Json::obj().with("op", "batch".into()).with("version", version.into()).with("ops", Json::Arr(ops))
}

pub fn shares(m: [usize; 3]) -> String {
    let n: usize = m.iter().sum();
    let pc: Vec<String> = m.iter().map(|v| if n == 0 { "0".to_string() } else { format!("{}", (*v as f64 * 100.0 / n as f64).round()) }).collect();
    format!("{} %", pc.join("/"))
}

pub fn today() -> String {
    let days: i64 = ST::now().duration_since(EPOCH).map(|d| d.as_secs() as i64 / 86400).unwrap_or(0);
    let (y, m, d): (i64, i64, i64) = civil(days);
    format!("generated-{y:04}-{m:02}-{d:02}")
}

pub fn civil(days: i64) -> (i64, i64, i64) {
    let z: i64 = days + 719_468;
    let era: i64 = z.div_euclid(146_097);
    let doe: i64 = z - era * 146_097;
    let yoe: i64 = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy: i64 = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp: i64 = (5 * doy + 2) / 153;
    let d: i64 = doy - (153 * mp + 2) / 5 + 1;
    let m: i64 = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

pub fn seed() -> String {
    let t: u128 = ST::now().duration_since(EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("reshuffle-{}", t ^ std::process::id() as u128)
}

fn pos(r: &Json) -> Option<[f32; 3]> {
    let a: &[Json] = r.get("pos").and_then(Json::as_arr).filter(|a| a.len() == 3)?;
    Some([a[0].as_f64()? as f32, a[1].as_f64()? as f32, a[2].as_f64()? as f32])
}

pub fn foe(r: &Json) -> Option<Foe> {
    Some(Foe { at: pos(r)?, room: r.get("room").and_then(Json::as_i64).map(|n| n as i32), kind: text(r, "kind").to_string() })
}

pub fn goal(lib: &mut Library, variant: &str, rows: &[Json], not_goal: &BS<String>) -> Res<Vec<Foe>> {
    let d: Def = lib.def(variant)?;
    let by: HM<String, &Json> = rows.iter().filter_map(|r| Some((r.get("hash").and_then(Json::as_str)?.to_lowercase(), r))).collect();
    let mut out: Vec<Foe> = Vec::new();
    for k in KINDS {
        let Some(b) = lib.fs.read_opt(&d.banc_rel(k))? else {
            continue;
        };
        let doc: Node = Byml::view(&lib.fs.unpack(&b)?)?;
        for a in doc.get("Actors").and_then(Node::as_arr).unwrap_or(&[]) {
            let Some(gy) = a.get("Gyaml").and_then(Node::as_str) else {
                continue;
            };
            if !gy.starts_with("Enemy_") {
                continue;
            }
            let hex: String = format!("{:016x}", hash_of(a).unwrap_or(0));
            if crate::tables::in_goal(by.get(&hex).copied(), gy, not_goal) {
                let p: [f64; 3] = vec3(a.get("Translate")).unwrap_or([0.0; 3]);
                out.push(Foe { at: p.map(|v| v as f32), room: room_of(a), kind: gy.to_string() });
            }
        }
    }
    Ok(out)
}

fn nums(v: &[usize]) -> Json {
    Json::Arr(v.iter().map(|n| Json::Int(*n as i64)).collect())
}

pub fn room_json(t: &Tally) -> Json {
    let counts = |m: &BTreeMap<&'static str, usize>| -> Json {
        let mut out: Json = Json::obj();
        for (k, n) in m {
            out.put(k, Json::Int(*n as i64));
        }
        out
    };
    let kinds: Json = counts(&t.kinds);
    Json::obj()
        .with("room", t.room.map_or(Json::Null, |r| Json::Int(r as i64)))
        .with("in_goal", Json::Int(t.vanilla as i64))
        .with("hand_and_special", Json::Int(t.others as i64))
        .with("want", Json::Int(t.want as i64))
        .with("placed", Json::Int(t.placed as i64))
        .with("why", t.why.into())
        .with("cells", Json::Int(t.cells as i64))
        .with("kept_clear", Json::Int(t.kept_clear as i64))
        .with("kept_clear_by", counts(&t.clear_by))
        .with("refused", counts(&t.refused))
        .with("walk_cells", Json::Int(t.walk as i64))
        .with("swim_cells", Json::Int(t.swim as i64))
        .with("kinds_out_of_space", Json::Int(t.by_space as i64))
        .with("kinds_out_of_joints", Json::Int(t.by_joints as i64))
        .with("sizes", nums(&t.sizes))
        .with("mix", Json::obj().with("vanilla", nums(&t.mix.vanilla)).with("want", nums(&t.mix.want)).with("placed", nums(&t.mix.placed)))
        .with("kinds", kinds)
}

pub fn short_rooms(rooms: &[Tally]) -> String {
    let short: Vec<String> = rooms.iter().filter(|t| t.placed < t.want).map(|t| format!("{} has {} of {} ({})", t.room.map_or("the map".to_string(), |r| format!("room {r}")), t.placed, t.want, t.why)).collect();
    short.join("; ")
}

fn floor_pt(s: &Spot) -> [f64; 3] {
    [s.at[0] as f64, s.floor as f64, s.at[2] as f64]
}

pub fn plan(lib: &mut Library, names: &Names, rf: &mut Romfs, data: &P, zones: &[Zone], listed: &Json, job: &Job) -> Res<Out> {
    let rows: &[Json] = listed.get("placements").and_then(Json::as_arr).unwrap_or(&[]);
    let version: &str = listed.get("version").and_then(Json::as_str).unwrap_or("");
    let revs: Option<&Json> = listed.get("revs");
    let v: &str = job.variant.as_str();
    let (base, age): (&str, &str) = (base_of(v), age_of(v));
    let not_goal: BS<String> = crate::tables::not_goal(data);
    let goal: Vec<Foe> = goal(lib, v, rows, &not_goal)?;
    let hand: usize = rows.iter().filter(|r| other(r, base, age) && text(r, "origin") == "hand").count();
    let special: usize = rows.iter().filter(|r| other(r, base, age) && text(r, "origin") == "special").count();
    let others: Vec<Foe> = rows.iter().filter(|r| other(r, base, age)).filter_map(foe).collect();
    let gone: Vec<(String, Json)> = rows.iter().filter(|r| mine(r, base, age)).map(|r| (text(r, "id").to_string(), revs.and_then(|x| x.get(text(r, "id"))).cloned().unwrap_or(Json::Null))).collect();
    let target: usize = job.target.unwrap_or(TIMES * goal.len());
    let count: usize = random_count(target, goal.len(), hand, special);
    let mut notes: Vec<String> = Vec::new();
    let mut moving_checked: bool = false;
    let mut water_checked: bool = false;
    let mut skips: bool = false;
    let measured: RefCell<HM<[u32; 3], Json>> = RefCell::new(HM::new());
    let p: Option<Plan> = if count == 0 {
        if goal.is_empty() {
            notes.push("no vanilla enemy of this map and age is in the goal, so it gets no generated enemies".to_string());
        } else {
            let none = |_: &str| -> Option<Vec<u8>> { None };
            skips = !horde::runs(rf, &none, v)?;
        }
        None
    } else {
        let mv: Option<Movers> = match crate::movers::of_map(lib, v) {
            Ok((m, _)) => {
                moving_checked = true;
                Some(m)
            }
            Err(e) => {
                notes.push(format!("{} ({e})", crate::movers::NOT_CHECKED));
                None
            }
        };
        let ask: HAsk = HAsk { goal: goal.clone(), others, times: TIMES, most: job.target.map(|_| count), zones: zones.to_vec() };
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let land: Option<pa::Ground> = match pa::ground_of(lib, names, v) {
            Ok(g) => Some(g),
            Err(e) => {
                notes.push(format!("the collision was not read, so nothing is placed ({e})"));
                None
            }
        };
        water_checked = land.as_ref().is_some_and(|g| g.pool.is_some());
        if land.is_some() && !water_checked {
            notes.push("water was not read, so every floor counts as dry".to_string());
        }
        let child: bool = age != "adult";
        let years: ed::Age = match age {
            "child" => ed::Age::Child,
            "adult" => ed::Age::Adult,
            _ => ed::Age::Both,
        };
        let gate = |k: &horde::Kind, at: [f32; 3], floor: f32, room: Option<i32>, wet: bool| -> Result<horde::Fixed, &'static str> {
            let g: &pa::Ground = land.as_ref().ok_or(settle::UNREAD)?;
            let d: &ed::Data = ed::data().map_err(|_| settle::NO_SIZE)?;
            let s: settle::Settled = settle::settle(&g.site(), k.of, wet, at.map(|x| x as f64), floor as f64, child)?;
            if !wet && g.pool.as_ref().is_some_and(|p| p.under_water(s.at)) {
                return Err(settle::DROWNED);
            }
            let fixed: horde::Fixed = horde::Fixed { at: s.at.map(|x| x as f32), floor: s.floor as f32, turn: s.yaw.map(|y| y as f32) };
            let line: String = settle::line_of("gate", base, room, age, k.id(), &s);
            let p: ed::Placement = ed::extra_rows(&line, "gate").ok().and_then(|mut v| v.pop()).ok_or(settle::NO_SIZE)?;
            let (verdict, _): (pa::Verdict, Option<crate::sound::Found>) = pa::check(&g.site(), d, &pa::Row { p, fill: Some(0) }, &[], &g.drop_ban);
            if let Some(code) = verdict.codes.iter().copied().find(|c| *c != pa::UNREAD) {
                return Err(code);
            }
            measured.borrow_mut().insert(fixed.at.map(f32::to_bits), settle::spot_of(&s));
            Ok(fixed)
        };
        let out: Option<Plan> = match land.as_ref() {
            Some(g) => horde::reshuffle(rf, &none, v, base, years, &job.seed, &ask, g, mv.as_ref(), &gate as &horde::Gate)?,
            None => None,
        };
        out
    };
    let skip_kept: usize = gone.len();
    let skips: bool = skips || (p.is_none() && count > 0);
    let gone: Vec<(String, Json)> = if skips { Vec::new() } else { gone };
    let gone_ids: BS<&str> = gone.iter().map(|x| x.0.as_str()).collect();
    let kept: BS<&str> = rows.iter().map(|r| text(r, "id")).filter(|id| !gone_ids.contains(id)).collect();
    let spots: Vec<&Spot> = p.as_ref().map(|p| p.spots.iter().collect()).unwrap_or_default();
    let mut fit: Vec<(&Spot, Json)> = Vec::new();
    let mut no_spot: usize = 0;
    let measured: HM<[u32; 3], Json> = measured.into_inner();
    for s in spots {
        match measured.get(&s.at.map(f32::to_bits)).cloned() {
            Some(j) => fit.push((s, j)),
            None => no_spot += 1,
        }
    }
    let names_of: Vec<String> = ids(&kept, v, fit.len());
    let mut placed: [usize; 3] = [0; 3];
    let mut added: Vec<Json> = Vec::new();
    for ((s, spot), id) in fit.iter().zip(&names_of) {
        placed[horde::share_of(s.class)] += 1;
        added.push(row(id, base, age, s, spot.clone(), &job.stamp));
    }
    let dry: Vec<[f64; 3]> = fit.iter().filter(|(s, _)| horde::share_of(s.class) != 2).map(|(s, _)| floor_pt(s)).collect();
    let mut refused: Json = Json::obj();
    let mut refused_n: usize = 0;
    if !dry.is_empty() {
        match crate::spots::refusals(lib, names, v, &dry) {
            Ok(by) => {
                for (why, n) in by {
                    refused_n += n;
                    refused.put(why, Json::Int(n as i64));
                }
            }
            Err(e) => notes.push(format!("the spot check could not run: {e}")),
        }
    }
    let moving: usize = p.as_ref().map_or(0, |p| p.moving);
    let underwater: usize = p.as_ref().and_then(|p| p.refused.get(settle::DROWNED)).copied().unwrap_or(0);
    let van: [usize; 3] = p.as_ref().map(|p| p.mix.vanilla).unwrap_or([0; 3]);
    let count: usize = p.as_ref().map_or(count, |p| p.target);
    let mut line: String = format!("{v}: deleted {}, placed {} of {count}", gone.len(), added.len());
    line += &format!(" (target {target} by room, minus {} in goal, {hand} hand, {special} special)", goal.len());
    if p.is_some() {
        line += &if moving_checked { format!(". {moving} tries refused by the moving-surface rule on the 1 map checked") } else { format!(". {}", crate::movers::NOT_CHECKED) };
        if water_checked {
            line += &format!(", {underwater} underwater");
        }
        line += &format!(". Vanilla {}, placed {} ({})", shares(van), shares(placed), SHARES.join("/"));
    }
    let room: usize = p.as_ref().map_or(0, |p| p.target);
    let short: usize = count.saturating_sub(added.len() + no_spot);
    if let Some(p) = p.as_ref().filter(|_| short > 0) {
        line += &format!(". {short} not placed: {}", short_rooms(&p.rooms));
    }
    if no_spot > 0 {
        line += &format!(". {no_spot} left out, no spot could be measured");
    }
    if refused_n > 0 {
        line += &format!(". The spot rule of Place would refuse {refused_n} of the {} floor points placed", dry.len());
    }
    if skips {
        line += &format!(". {}", skipped(skip_kept));
    }
    let mut walls: Json = Json::obj();
    let mut halls: Vec<Json> = Vec::new();
    if let Some(p) = &p {
        for (why, n) in &p.refused {
            walls.put(why, Json::Int(*n as i64));
        }
        halls = p.rooms.iter().map(room_json).collect();
    }
    let mix: Json = Json::obj().with("vanilla", Json::Arr(van.iter().map(|n| Json::Int(*n as i64)).collect())).with("placed", Json::Arr(placed.iter().map(|n| Json::Int(*n as i64)).collect())).with("closed", Json::Arr(p.as_ref().map(|p| p.mix.closed).unwrap_or([false; 3]).iter().map(|b| Json::Bool(*b)).collect()));
    let summary: Json = Json::obj()
        .with("map", v.into())
        .with("base", base.into())
        .with("age", age.into())
        .with("target", Json::Int(target as i64))
        .with("in_goal", Json::Int(goal.len() as i64))
        .with("hand", Json::Int(hand as i64))
        .with("special", Json::Int(special as i64))
        .with("random", Json::Int(count as i64))
        .with("deleted", Json::Int(gone.len() as i64))
        .with("placed", Json::Int(added.len() as i64))
        .with("room", Json::Int(room as i64))
        .with("rooms", Json::Arr(halls))
        .with("moving_checked", moving_checked.into())
        .with("refused_moving", Json::Int(moving as i64))
        .with("water_checked", water_checked.into())
        .with("refused_underwater", Json::Int(underwater as i64))
        .with("refused_by_collision", walls)
        .with("no_spot", Json::Int(no_spot as i64))
        .with("mix", mix)
        .with("spot_refused", Json::obj().with("checked", Json::Int(dry.len() as i64)).with("refused", Json::Int(refused_n as i64)).with("why", refused))
        .with("seed", job.seed.as_str().into())
        .with("line", line.as_str().into())
        .with("notes", Json::strs(notes.iter().map(String::as_str)));
    Ok(Out { summary, batch: batch(version, &gone, added) })
}

pub fn variants(defs: &[Def]) -> Vec<String> {
    let mut by: HM<(&str, &str), &str> = HM::new();
    for d in defs {
        let k: (&str, &str) = (base_of(&d.base), age_of(&d.base));
        let e: &mut &str = by.entry(k).or_insert(d.base.as_str());
        if (d.base.len(), d.base.as_str()) < (e.len(), *e) {
            *e = d.base.as_str();
        }
    }
    let aged: BS<&str> = by.keys().filter(|k| k.1 != "both").map(|k| k.0).collect();
    let mut out: Vec<String> = by.iter().filter(|(k, _)| k.1 != "both" || !aged.contains(k.0)).map(|(_, v)| v.to_string()).collect();
    out.sort();
    out
}

fn num(j: &Json, k: &str) -> usize {
    j.get(k).and_then(Json::as_i64).unwrap_or(0).max(0) as usize
}

pub const SUMS: [&str; 10] = ["in_goal", "hand", "special", "random", "deleted", "placed", "refused_moving", "refused_underwater", "no_spot", "spot_refused"];

pub fn left(rows: &[Json], maps: &[String]) -> usize {
    let seen: BS<(&str, &str)> = maps.iter().map(|v| (base_of(v), age_of(v))).collect();
    rows.iter().filter(|r| text(r, "origin") == "generated" && !seen.contains(&(text(r, "map"), age(r)))).count()
}

pub fn every(lib: &mut Library, names: &Names, rf: &mut Romfs, data: &P, zones: &[Zone], listed: &Json, maps: &[String], seed: &str, stamp: &str) -> Res<Out> {
    let rows: &[Json] = listed.get("placements").and_then(Json::as_arr).unwrap_or(&[]);
    let version: &str = listed.get("version").and_then(Json::as_str).unwrap_or("");
    let mut ops: Vec<Json> = Vec::new();
    let mut each: Vec<Json> = Vec::new();
    let mut sums: [usize; 10] = [0; 10];
    let mut mix: [[usize; 3]; 2] = [[0; 3]; 2];
    let mut unchecked: Vec<String> = Vec::new();
    for v in maps {
        let job: Job = Job { variant: v.clone(), target: None, seed: format!("{seed}/{v}"), stamp: stamp.to_string() };
        let out: Out = plan(lib, names, rf, data, zones, listed, &job)?;
        ops.extend(out.batch.get("ops").and_then(Json::as_arr).unwrap_or(&[]).iter().cloned());
        let sm: &Json = &out.summary;
        for (i, k) in SUMS.iter().enumerate() {
            sums[i] += if *k == "spot_refused" { sm.get(k).map_or(0, |x| num(x, "refused")) } else { num(sm, k) };
        }
        for (i, k) in ["vanilla", "placed"].iter().enumerate() {
            let m: &[Json] = sm.get("mix").and_then(|x| x.get(k)).and_then(Json::as_arr).unwrap_or(&[]);
            for (j, n) in m.iter().take(3).enumerate() {
                mix[i][j] += n.as_i64().unwrap_or(0).max(0) as usize;
            }
        }
        if num(sm, "placed") > 0 && (sm.get("moving_checked") != Some(&Json::Bool(true)) || sm.get("water_checked") != Some(&Json::Bool(true))) {
            unchecked.push(v.clone());
        }
        each.push(out.summary);
    }
    let kept: usize = left(rows, maps);
    let mut line: String = format!("{} maps and ages: deleted {}, placed {} of {}", maps.len(), sums[4], sums[5], sums[3]);
    line += &format!(". {} tries refused by the moving-surface rule, {} underwater", sums[6], sums[7]);
    if !unchecked.is_empty() {
        line += &format!(", not checked on {}", unchecked.join(", "));
    }
    line += &format!(". Vanilla {}, placed {} ({})", shares(mix[0]), shares(mix[1]), SHARES.join("/"));
    if kept > 0 {
        line += &format!(". {kept} generated rows left alone, their map and age is none of these");
    }
    let mut total: Json = Json::obj();
    for (i, k) in SUMS.iter().enumerate() {
        total.put(k, Json::Int(sums[i] as i64));
    }
    let summary: Json = Json::obj()
        .with("line", line.as_str().into())
        .with("seed", seed.into())
        .with("total", total.with("left", Json::Int(kept as i64)))
        .with("unchecked", Json::strs(unchecked.iter().map(String::as_str)))
        .with("maps", Json::Arr(each));
    Ok(Out { summary, batch: Json::obj().with("op", "batch".into()).with("version", version.into()).with("ops", Json::Arr(ops)) })
}

pub fn cli(s: &mut Shelf, o: &Opts) -> Ask<Said> {
    let f: &P = o.placements.as_deref().ok_or_else(|| No::from("reshuffle needs --placements <enemy_placements.json>, the file it changes".to_string()))?;
    if o.update.is_some() {
        return Err(No::from("reshuffle reads the game from one folder or package: leave out --update".to_string()));
    }
    if o.all == !o.words.is_empty() {
        return Err(No::from("usage: reshuffle <map>, or reshuffle --all".to_string()));
    }
    if o.all && o.target.is_some() {
        return Err(No::from("reshuffle --all gives every map its default target: leave out --target".to_string()));
    }
    let data: &P = f.parent().ok_or_else(|| No::from(format!("{} has no folder", f.display())))?;
    let listed: Json = crate::placements::list(f, None).map_err(|e| No::from(e.msg))?;
    let zones: Vec<Zone> = no_spawn::load_dir(data).map_err(|e| No::from(e.msg))?;
    let mut rf: Romfs = Romfs::open(&o.home().map_err(No::from)?)?;
    let sd: String = o.seed.clone().unwrap_or_else(seed);
    let out: Out = if o.all {
        let maps: Vec<String> = variants(&s.lib.defs);
        every(&mut s.lib, &s.names, &mut rf, data, &zones, &listed, &maps, &sd, &today())?
    } else {
        let job: Job = Job { variant: s.map(&o.words[0])?, target: o.target, seed: sd, stamp: today() };
        plan(&mut s.lib, &s.names, &mut rf, data, &zones, &listed, &job)?
    };
    let checked: Json = crate::origin::batch(f, &out.batch).map_err(|e| No::from(e.msg))?;
    let done: Json = crate::placements::edit(f, &checked).map_err(|e| No::from(e.msg))?;
    said(out.summary.with("version", done.get("version").cloned().unwrap_or(Json::Null)).with("file", f.display().to_string().as_str().into()), true)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap as BM;
    use std::fs;
    use std::path::PathBuf as PB;

    use crate::horde::Class;
    use ootrr_core::json;

    use super::*;
    use crate::placements;

    fn counts(rows: &[Json]) -> BM<String, usize> {
        let mut by: BM<String, usize> = BM::new();
        for r in rows {
            *by.entry(format!("{}|{}|{}", text(r, "origin"), text(r, "map"), age(r))).or_insert(0) += 1;
        }
        by
    }

    fn rec(s: &str) -> Json {
        json::parse(s).unwrap()
    }

    fn r(id: &str, origin: &str, map: &str, age: &str, kind: &str) -> Json {
        rec(&format!(r#"{{"id":"{id}","origin":"{origin}","map":"{map}","age":"{age}","kind":"{kind}","pos":[1.5,2.0,3.0]}}"#))
    }

    fn rows() -> Vec<Json> {
        vec![
            r("v1", "vanilla", "LostWood", "adult", "Enemy_Wolfos"),
            r("extra/horde/LostWood_Adult/0001", "generated", "LostWood", "adult", "Enemy_Keese"),
            r("extra/horde/LostWood_Adult/0002", "hand", "LostWood", "adult", "Enemy_Stalfos"),
            r("extra/horde/LostWood_Adult/0003", "generated", "LostWood", "adult", "Enemy_Octorok"),
            r("extra/horde/LostWood_Child/0001", "generated", "LostWood", "child", "Enemy_Keese"),
            r("s1", "special", "LostWood", "both", "Enemy_DeadHand"),
            r("extra/horde/Graveyard_Adult/0001", "generated", "Graveyard", "adult", "Enemy_Keese"),
        ]
    }

    fn spot(at: [f32; 3]) -> Spot {
        Spot { gyaml: "Enemy_Wolfos".into(), class: Class::Flat, at, yaw: 1.0, room: Some(3), floor: at[1], turn: None }
    }

    #[test]
    fn reshuffle_counts_the_target_minus_in_goal_hand_and_special_and_none_without_in_goal() {
        assert_eq!(random_count(860, 86, 3, 1), 770);
        assert_eq!(random_count(10, 86, 3, 1), 0);
        assert_eq!(random_count(500, 0, 0, 0), 0);
        assert_eq!(random_count(0, 0, 4, 2), 0);
        let full: Tally = Tally { room: Some(2), want: 18, placed: 18, why: horde::FULL, ..Tally::default() };
        let short: Tally = Tally { room: Some(13), want: 18, placed: 11, why: horde::NO_ROOM, ..Tally::default() };
        let field: Tally = Tally { room: None, want: 90, placed: 80, why: horde::NO_JOINTS, ..Tally::default() };
        assert_eq!(short_rooms(std::slice::from_ref(&full)), "");
        assert_eq!(short_rooms(&[full, short.clone(), field]), format!("room 13 has 11 of 18 ({}); the map has 80 of 90 ({})", horde::NO_ROOM, horde::NO_JOINTS));
        let j: Json = room_json(&short);
        assert_eq!((j.get("room"), j.get("want"), j.get("placed"), j.get("why").and_then(Json::as_str)), (Some(&Json::Int(13)), Some(&Json::Int(18)), Some(&Json::Int(11)), Some(horde::NO_ROOM)));
        let rs: Vec<Json> = rows();
        assert_eq!(foe(&rs[0]), Some(Foe { at: [1.5, 2.0, 3.0], room: None, kind: "Enemy_Wolfos".to_string() }));
        assert_eq!(rs.iter().filter(|x| other(x, "LostWood", "adult")).count(), 2);
        assert_eq!(rs.iter().filter(|x| other(x, "LostWood", "child")).count(), 1);
    }

    #[test]
    fn reshuffle_touches_only_the_generated_rows_of_its_own_map_and_age() {
        let rs: Vec<Json> = rows();
        let mut mov: Vec<Json> = rows();
        mov[1].put("origin", "hand".into());
        let ids: Vec<&str> = rs.iter().filter(|x| mine(x, "LostWood", "adult")).map(|x| text(x, "id")).collect();
        assert_eq!(ids, ["extra/horde/LostWood_Adult/0001", "extra/horde/LostWood_Adult/0003"]);
        assert!(rs.iter().filter(|x| mine(x, "LostWood", "adult")).all(|x| text(x, "origin") == "generated" && age(x) == "adult" && text(x, "map") == "LostWood"));
        assert_eq!(mov.iter().filter(|x| mine(x, "LostWood", "adult")).count(), 1);
        let kept: BS<&str> = rs.iter().map(|x| text(x, "id")).filter(|i| !ids.contains(i)).collect();
        assert_eq!(super::ids(&kept, "LostWood_Adult", 3), ["extra/horde/LostWood_Adult/0001", "extra/horde/LostWood_Adult/0003", "extra/horde/LostWood_Adult/0004"]);
    }

    #[test]
    fn reshuffle_rows_are_written_the_way_gen_extra_enemies_writes_them() {
        let j: Json = row("extra/horde/LostWood_Adult/0001", "LostWood", "adult", &spot([1.23456, 2.0, -3.0]), rec(r#"{"offers":[],"offers_from":"point"}"#), "generated-2026-12-10");
        let keys: Vec<&str> = j.as_obj().unwrap().iter().map(|e| e.0.as_str()).collect();
        assert_eq!(keys, ["id", "hash", "source", "origin", "setting", "shuffle", "map", "room", "age", "kind", "scale", "scope", "pos", "rot_y", "spot", "drop", "can_be_swapped", "always", "generated"]);
        assert_eq!(j.get("pos"), Some(&Json::Arr(vec![Json::Num(1.235), Json::Num(2.0), Json::Num(-3.0)])));
        assert_eq!((text(&j, "origin"), text(&j, "source"), j.get("room")), ("generated", "extra", Some(&Json::Int(3))));
        assert!(text(&j, "id").starts_with(HORDE));
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(20_797), (2026, 12, 10));
        assert_eq!(civil(11_016), (2000, 2, 29));
        assert_eq!(shares([70, 25, 5]), "70/25/5 %");
        assert_eq!(shares([0, 0, 0]), "0/0/0 %");
    }

    fn def(base: &str, body: &str, variant: bool) -> Def {
        Def { base: base.into(), area: "A".into(), body: body.into(), tiles: BS::new(), variant }
    }

    #[test]
    fn reshuffle_all_takes_each_age_of_a_map_once_and_never_its_shared_body() {
        let defs: Vec<Def> = vec![
            def("DodongoCavern", "DodongoCavern", false),
            def("HyruleField_Adult", "HyruleField_Adult", false),
            def("HyruleField_Adult_WithLakeHyliaDrained", "HyruleField_Adult", true),
            def("GerudoValley_Adult_FixedBridge", "GerudoValley_Adult", true),
            def("GerudoValley_Adult", "GerudoValley_Adult", false),
            def("LostWood", "LostWood", false),
            def("LostWood_Adult", "LostWood", true),
            def("LostWood_Child", "LostWood", true),
        ];
        let maps: Vec<String> = variants(&defs);
        assert_eq!(maps, ["DodongoCavern", "GerudoValley_Adult", "HyruleField_Adult", "LostWood_Adult", "LostWood_Child"], "one map per map and age, the plain name, the way the generator names its rows");
        let rs: Vec<Json> = rows();
        assert_eq!(left(&rs, &maps), 1, "Graveyard's generated row is no map of the list");
        let mut more: Vec<Json> = rows();
        more.push(r("x", "generated", "LostWood", "both", "Enemy_Keese"));
        assert_eq!(left(&more, &maps), 2, "a row of age both on a map with an age each is left");
        assert_eq!(left(&rs, &["LostWood_Adult".to_string(), "LostWood_Child".to_string(), "Graveyard_Adult".to_string()]), 0);
    }

    fn file(rs: &[Json]) -> String {
        let body: Vec<String> = rs.iter().map(|x| format!(" {}", crate::records::record_text(x, "\r\n"))).collect();
        format!("[\r\n{}\r\n]\r\n", body.join(",\r\n"))
    }

    fn dir(n: &str, text: &str) -> PB {
        let d: PB = std::env::temp_dir().join(format!("ootrr-reshuffle-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("data")).unwrap();
        fs::write(placements::path(&d), text).unwrap();
        d
    }

    fn undo(done: &Json, version: &str) -> Json {
        let mut ops: Vec<Json> = done.get("added").and_then(Json::as_arr).unwrap().iter().map(|a| Json::obj().with("op", "delete".into()).with("id", a.get("id").unwrap().clone()).with("rev", a.get("rev").unwrap().clone())).collect();
        for g in done.get("deleted").and_then(Json::as_arr).unwrap().iter().rev() {
            ops.push(Json::obj().with("op", "add".into()).with("index", g.get("index").unwrap().clone()).with("raw", g.get("text").unwrap().clone()));
        }
        Json::obj().with("op", "batch".into()).with("version", version.into()).with("ops", Json::Arr(ops))
    }

    #[test]
    fn reshuffle_is_one_batch_write_and_one_undo_restores_the_file_byte_for_byte() {
        let rs: Vec<Json> = rows();
        let t: String = file(&rs);
        let d: PB = dir("batch", &t);
        let p: PB = placements::path(&d);
        let listed: Json = placements::list(&p, None).unwrap();
        let rv = |id: &str| listed.get("revs").and_then(|x| x.get(id)).cloned().unwrap();
        let gone: Vec<(String, Json)> = rs.iter().filter(|x| mine(x, "LostWood", "adult")).map(|x| (text(x, "id").to_string(), rv(text(x, "id")))).collect();
        let kept: BS<&str> = rs.iter().map(|x| text(x, "id")).filter(|i| !gone.iter().any(|g| g.0 == *i)).collect();
        let new: Vec<Json> = super::ids(&kept, "LostWood_Adult", 3).iter().enumerate().map(|(i, id)| row(id, "LostWood", "adult", &spot([i as f32, 1.0, 2.0]), rec(r#"{"offers_from":"point"}"#), "generated-2026-12-10")).collect();
        let body: Json = batch(listed.get("version").and_then(Json::as_str).unwrap(), &gone, new);
        let before: BM<String, usize> = counts(&rs);
        let done: Json = placements::edit(&p, &body).unwrap();
        let after: Json = placements::list(&p, None).unwrap();
        let now: &[Json] = after.get("placements").and_then(Json::as_arr).unwrap();
        let moved: BM<String, usize> = counts(now);
        for (k, n) in &before {
            if k != "generated|LostWood|adult" {
                assert_eq!(moved.get(k), Some(n), "{k}");
            }
        }
        assert_eq!(moved.get("generated|LostWood|adult"), Some(&3));
        for x in rs.iter().filter(|x| !mine(x, "LostWood", "adult")) {
            assert!(now.contains(x), "{} was changed", text(x, "id"));
        }
        assert_eq!(done.get("deleted").and_then(Json::as_arr).map(<[Json]>::len), Some(2));
        let v: &str = after.get("version").and_then(Json::as_str).unwrap();
        let back: Json = placements::edit(&p, &undo(&done, v)).unwrap();
        assert_eq!(back.get("changed"), Some(&Json::Bool(true)));
        assert_eq!(fs::read_to_string(&p).unwrap(), t);
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn reshuffle_a_batch_is_refused_whole_when_one_edit_fails() {
        let rs: Vec<Json> = rows();
        let t: String = file(&rs);
        let d: PB = dir("refused", &t);
        let p: PB = placements::path(&d);
        let v: String = placements::list(&p, None).unwrap().get("version").and_then(Json::as_str).unwrap().to_string();
        let bad: Json = batch(&v, &[("extra/horde/LostWood_Adult/0001".to_string(), Json::Null), ("nope".to_string(), Json::Null)], Vec::new());
        let f: ootrr_web::error::Fail = placements::edit(&p, &bad).unwrap_err();
        assert!(f.status == 404 && f.msg.contains("edit 2 of the batch"), "{f:?}");
        let dup: Json = batch(&v, &[], vec![rec(r#"{"id":"s1"}"#)]);
        assert_eq!(placements::edit(&p, &dup).unwrap_err().status, 409);
        let upd: Json = rec(&format!(r#"{{"op":"batch","version":"{v}","ops":[{{"op":"update","id":"s1"}}]}}"#));
        assert_eq!(placements::edit(&p, &upd).unwrap_err().status, 400);
        assert_eq!(fs::read_to_string(&p).unwrap(), t);
        fs::write(&p, t.replace(",\r\n {", ",\r\n\r\n {")).unwrap();
        assert_eq!(placements::edit(&p, &batch(&v, &[], Vec::new())).unwrap_err().status, 422);
        fs::remove_dir_all(&d).unwrap();
    }

    struct Game {
        lib: Library,
        names: Names,
        rf: Romfs,
    }

    fn game() -> Option<Game> {
        let root: String = std::env::var("OOTRR_ROMFS").ok().filter(|r| !r.is_empty())?;
        let home: &P = P::new(&root);
        let lib: Library = Library::open(crate::files::Files::folder(home).unwrap(), Vec::new()).unwrap();
        Some(Game { lib, names: Names::load().unwrap(), rf: Romfs::open(home).unwrap() })
    }

    fn at(id: &str, origin: &str, map: &str, age: &str, room: Option<i64>, p: &Json) -> Json {
        let mut x: Json = r(id, origin, map, age, "Enemy_Stalfos");
        x.put("pos", p.clone());
        x.put("room", room.map_or(Json::Null, Json::Int));
        x
    }

    fn planned(g: &mut Game, rs: &[Json], tag: &str, variant: &str) -> Out {
        planned_to(g, rs, tag, variant, None)
    }

    fn planned_to(g: &mut Game, rs: &[Json], tag: &str, variant: &str, target: Option<usize>) -> Out {
        let d: PB = dir(tag, &file(rs));
        let listed: Json = placements::list(&placements::path(&d), None).unwrap();
        let job: Job = Job { variant: variant.to_string(), target, seed: format!("test/{variant}"), stamp: "generated-2026-12-10".to_string() };
        let out: Out = plan(&mut g.lib, &g.names, &mut g.rf, &d.join("data"), &[], &listed, &job).unwrap();
        fs::remove_dir_all(&d).unwrap();
        out
    }

    fn ops<'a>(b: &'a Json, op: &str) -> Vec<&'a Json> {
        b.get("ops").and_then(Json::as_arr).unwrap().iter().filter(|o| text(o, "op") == op).collect()
    }

    fn xyz(r: &Json) -> [f32; 3] {
        pos(r).unwrap()
    }

    fn far(a: [f32; 3], b: [f32; 3]) -> f32 {
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    }

    fn per_room(rows: &[&Json]) -> BM<(String, i64), usize> {
        let mut by: BM<(String, i64), usize> = BM::new();
        for x in rows {
            if let Some(n) = x.get("room").and_then(Json::as_i64) {
                *by.entry((text(x, "map").to_string(), n)).or_insert(0) += 1;
            }
        }
        by
    }

    fn halls(summary: &Json) -> Vec<&Json> {
        summary.get("rooms").and_then(Json::as_arr).unwrap().iter().collect()
    }

    fn within_targets(summary: &Json) {
        for h in halls(summary) {
            let (goal, others, want, placed): (usize, usize, usize, usize) = (num(h, "in_goal"), num(h, "hand_and_special"), num(h, "want"), num(h, "placed"));
            assert!(want <= (TIMES * goal).saturating_sub(goal + others), "{}: room {:?} wants {want} with {goal} in goal and {others} hand and special", text(summary, "map"), h.get("room"));
            assert!(placed <= want, "{}: room {:?} holds {placed} of {want}", text(summary, "map"), h.get("room"));
            assert!(!text(h, "why").is_empty());
        }
    }

    #[test]
    fn reshuffle_deletes_nothing_on_a_map_the_generator_skips_and_says_why() {
        let Some(mut g) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        for (v, base, age) in [("HyruleField_Adult_WithLakeHyliaDrained", "HyruleField", "adult"), ("GerudoValley_Adult_FixedBridge", "GerudoValley", "adult"), ("GerudoTrainingGround", "GerudoTrainingGround", "both")] {
            let rs: Vec<Json> = vec![r("g1", "generated", base, age, "Enemy_Keese"), r("g2", "generated", base, age, "Enemy_Wolfos"), r("h1", "hand", base, age, "Enemy_Stalfos")];
            let out: Out = planned(&mut g, &rs, "skip", v);
            let line: &str = text(&out.summary, "line");
            println!("{line}");
            assert!(num(&out.summary, "random") > 0, "{v}: the test needs a map that asks for enemies");
            assert!(ops(&out.batch, "delete").is_empty() && ops(&out.batch, "add").is_empty(), "{v}: {line}");
            assert_eq!(num(&out.summary, "deleted"), 0, "{v}");
            assert!(line.contains("the generator skips this map") && line.contains("nothing is deleted") && line.contains("its 2 generated rows stay"), "{v}: {line}");
            let full: Out = planned_to(&mut g, &rs, "skip0", v, Some(1));
            let line0: &str = text(&full.summary, "line");
            println!("{line0}");
            assert_eq!(num(&full.summary, "random"), 0, "{v}: the test needs a map with nothing left to ask for");
            assert!(ops(&full.batch, "delete").is_empty() && ops(&full.batch, "add").is_empty(), "{v}: {line0}");
            assert_eq!(num(&full.summary, "deleted"), 0, "{v}");
            assert!(line0.contains("the generator skips this map") && line0.contains("its 2 generated rows stay"), "{v}: {line0}");
        }
    }

    #[test]
    fn reshuffle_plan_deletes_only_its_own_generated_rows_and_keeps_room_targets_and_spacing() {
        let Some(mut g) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let map: &str = "FireTemple";
        let mut rs: Vec<Json> = vec![r("extra/horde/FireTemple/0001", "generated", map, "both", "Enemy_Keese"), r("extra/horde/FireTemple/0002", "generated", map, "both", "Enemy_Keese"), r("v1", "vanilla", map, "both", "Enemy_Keese"), r("extra/horde/LostWood_Adult/0001", "generated", "LostWood", "adult", "Enemy_Keese")];
        let first: Out = planned(&mut g, &rs, "plan1", map);
        let added: Vec<Json> = ops(&first.batch, "add").iter().map(|o| o.get("record").unwrap().clone()).collect();
        let busy: BM<(String, i64), usize> = per_room(&added.iter().collect::<Vec<&Json>>());
        let (room, n): (i64, usize) = busy.iter().map(|(k, n)| (k.1, *n)).max_by_key(|x| x.1).unwrap();
        println!("{map}: first plan placed {}, busiest room {room} holds {n}", added.len());
        let fixed: Vec<&Json> = added.iter().filter(|x| x.get("room").and_then(Json::as_i64) == Some(room)).take(8).collect();
        for (i, x) in fixed.iter().enumerate() {
            let origin: &str = if i % 2 == 0 { "hand" } else { "special" };
            rs.push(at(&format!("{origin}{i}"), origin, map, "both", Some(room), x.get("pos").unwrap()));
        }
        let out: Out = planned(&mut g, &rs, "plan2", map);
        let gone: BS<&str> = ops(&out.batch, "delete").iter().map(|o| text(o, "id")).collect();
        let mine: BS<&str> = rs.iter().filter(|x| text(x, "origin") == "generated" && text(x, "map") == map).map(|x| text(x, "id")).collect();
        assert_eq!(gone, mine, "deletes are exactly the generated rows of {map} and its age");
        let adds: Vec<&Json> = ops(&out.batch, "add").iter().map(|o| o.get("record").unwrap()).collect();
        assert!(!adds.is_empty());
        let kept: BS<&str> = rs.iter().map(|x| text(x, "id")).filter(|i| !gone.contains(i)).collect();
        for a in &adds {
            assert_eq!((text(a, "map"), age(a), text(a, "origin")), (map, "both", "generated"), "{}", text(a, "id"));
            assert!(!kept.contains(text(a, "id")), "{} takes a kept id", text(a, "id"));
        }
        let min_gap: f32 = horde::SPACING;
        let others: Vec<&Json> = rs.iter().filter(|x| OTHERS.contains(&text(x, "origin"))).collect();
        let near: usize = adds.iter().filter(|a| others.iter().any(|o| far(xyz(a), xyz(o)) < min_gap)).count();
        let most: usize = per_room(&adds).values().copied().max().unwrap();
        println!("{map}: placed {}, {} hand and special in room {room}, fullest room holds {most}, new rows within {min_gap} u of a hand or special row: {near}", adds.len(), others.len());
        within_targets(&out.summary);
        let held: &Json = halls(&out.summary).into_iter().find(|h| h.get("room").and_then(Json::as_i64) == Some(room)).unwrap();
        assert_eq!(num(held, "hand_and_special"), fixed.len());
        assert_eq!(num(held, "want"), (TIMES - 1) * num(held, "in_goal") - fixed.len(), "the room's target is ten times its in-goal enemies, less them and its hand and special rows");
        assert!(most > 12, "{map}: no room holds more than 12, the cap that was taken out");
        assert_eq!(near, 0, "{map}: new rows within {min_gap} u of a hand or special row");
        assert!(text(&out.summary, "line").contains(&format!("{} hand, {} special", 4, 4)));
    }

    #[test]
    fn reshuffle_every_map_touches_only_generated_rows_of_the_maps_it_runs() {
        let Some(mut g) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let some: [&str; 7] = ["InsideJabuJabuBelly", "InsideTheDekuTree", "IceCavern", "KokiriForest_Child", "GerudoTrainingGround", "LostWood_Adult", "LostWood_Child"];
        let maps: Vec<String> = variants(&g.lib.defs).into_iter().filter(|v| some.contains(&v.as_str())).collect();
        assert_eq!(maps.len(), some.len());
        let pt: Json = json::parse("[0.0, 0.0, 0.0]").unwrap();
        let mut rs: Vec<Json> = Vec::new();
        for (i, v) in maps.iter().enumerate() {
            let (b, a): (&str, &str) = (base_of(v), age_of(v));
            rs.push(r(&format!("extra/horde/{v}/0001"), "generated", b, a, "Enemy_Keese"));
            rs.push(r(&format!("v{i}"), "vanilla", b, a, "Enemy_Keese"));
            rs.push(at(&format!("h{i}"), "hand", b, a, Some(0), &pt));
        }
        rs.push(r("odd", "generated", "NoSuchMap", "adult", "Enemy_Keese"));
        let d: PB = dir("every", &file(&rs));
        let listed: Json = placements::list(&placements::path(&d), None).unwrap();
        let out: Out = every(&mut g.lib, &g.names, &mut g.rf, &d.join("data"), &[], &listed, &maps, "test-every", "generated-2026-12-10").unwrap();
        fs::remove_dir_all(&d).unwrap();
        let run: BS<(&str, &str)> = maps.iter().map(|v| (base_of(v), age_of(v))).collect();
        let skipped: BS<&str> = out.summary.get("maps").and_then(Json::as_arr).unwrap().iter().filter(|m| text(m, "line").contains("the generator skips this map")).map(|m| text(m, "map")).collect();
        let gone: BS<&str> = ops(&out.batch, "delete").iter().map(|o| text(o, "id")).collect();
        let want: BS<&str> = rs.iter().filter(|x| text(x, "origin") == "generated" && run.contains(&(text(x, "map"), age(x)))).filter(|x| !skipped.iter().any(|v| (base_of(v), age_of(v)) == (text(x, "map"), age(x)))).map(|x| text(x, "id")).collect();
        println!("{} maps, {} skipped, {} deleted, {} added", maps.len(), skipped.len(), gone.len(), ops(&out.batch, "add").len());
        assert_eq!(gone, want, "deletes are the generated rows of the maps run, less the maps the generator skips");
        let adds: Vec<&Json> = ops(&out.batch, "add").iter().map(|o| o.get("record").unwrap()).collect();
        let mut ids: BS<&str> = rs.iter().map(|x| text(x, "id")).filter(|i| !gone.contains(i)).collect();
        for a in &adds {
            assert_eq!(text(a, "origin"), "generated");
            assert!(run.contains(&(text(a, "map"), age(a))), "{} is on no map of the run", text(a, "id"));
            assert!(ids.insert(text(a, "id")), "{} repeats an id", text(a, "id"));
        }
        for m in out.summary.get("maps").and_then(Json::as_arr).unwrap() {
            within_targets(m);
        }
        assert!(per_room(&adds).values().any(|n| *n > 12), "no room holds more than 12, the cap that was taken out");
        let min_gap: f32 = horde::SPACING;
        let others: Vec<&Json> = rs.iter().filter(|x| OTHERS.contains(&text(x, "origin"))).collect();
        let near: usize = adds.iter().filter(|a| others.iter().any(|o| text(o, "map") == text(a, "map") && covers(age(o), age(a)) && far(xyz(a), xyz(o)) < min_gap)).count();
        assert_eq!(near, 0, "new rows within {min_gap} u of a hand or special row");
    }

    fn added_at(g: &mut Game, variant: &str) -> Vec<[f32; 3]> {
        let out: Out = planned(g, &[], variant, variant);
        println!("{}", text(&out.summary, "line"));
        let at: Vec<[f32; 3]> = ops(&out.batch, "add").iter().map(|o| xyz(o.get("record").unwrap())).collect();
        assert!(!at.is_empty(), "{variant}");
        at
    }

    #[test]
    fn bug_dmt_adult_keeps_biggoron_fairy_fountain_and_unreachable_cliffs_clear() {
        let Some(mut g) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let map: &str = "DeathMountainTrail_Adult";
        let places: crate::body::Places = g.lib.map(map).unwrap().places;
        let spots = |actor: &str| -> Vec<[f32; 3]> { places.values().filter(|p| p.actor.starts_with(actor)).map(|p| p.at.map(|v| v as f32)).collect() };
        let clear: [(Vec<[f32; 3]>, f32); 3] = [(spots("Npc_Goron_Biggoron_Adult"), 25.0), (spots("Land_GreatFairyFountain_Base_A_01"), 20.0), (spots("Land_GreatFairyFountain_Base_A_0"), 8.0)];
        assert!(clear.iter().all(|c| !c.0.is_empty()));
        for p in added_at(&mut g, map) {
            for (from, r) in &clear {
                assert!(from.iter().all(|f| far(*f, p) >= *r), "{p:?} is within {r} of {from:?}");
            }
            assert!(p[0] > -70.0, "{p:?} is on the cliffs to the west");
            assert!(p[2] < 92.0, "{p:?} is past the way to Kakariko");
        }
    }

    fn codes_at(g: &pa::Ground, map: &str, kind: &str, at: &str, offer: &str) -> Vec<&'static str> {
        let line: String = format!("x\t{map}\t\tchild\t{kind}\t{at}\t0\t0\t{offer},1,3");
        let p: ed::Placement = ed::extra_rows(&line, "test").unwrap().pop().unwrap();
        pa::check(&g.site(), ed::data().unwrap(), &pa::Row { p, fill: Some(0) }, &[], &g.drop_ban).0.codes
    }

    fn lava_under(g: &pa::Ground, p: [f32; 3]) -> bool {
        let p: [f64; 3] = p.map(|v| v as f64);
        g.land.solid.floors(p[0], p[2]).iter().rfind(|h| h.at[1] <= p[1] + 0.05).is_some_and(|h| h.flags & crate::body::LAVA != 0)
    }

    #[test]
    fn bug_wall_enemy_never_hangs_over_lava_or_pit_in_dmc() {
        let Some(mut g) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let map: &str = "DeathMountainCrater_Child";
        let land: pa::Ground = pa::ground_of(&mut g.lib, &g.names, map).unwrap();
        let codes: Vec<&str> = codes_at(&land, map, "Enemy_Skullwalltula", "-23.9\t108.6\t-28.3", "wall");
        assert!(codes.contains(&crate::sound::OVER_LAVA), "{codes:?}");
        let k: &ed::Kind = ed::data().unwrap().kind("Enemy_Skullwalltula").unwrap();
        let mut hung: usize = 0;
        for n in land.reach.spots(&land.land.solid, &[]) {
            let Ok(s) = settle::settle(&land.site(), k, false, n.at, n.at[1], true) else {
                continue;
            };
            hung += 1;
            assert!(s.at[1] - s.floor <= 3.0, "{:?} hangs {} over its floor", s.at, s.at[1] - s.floor);
            assert!(!lava_under(&land, s.found.on.map(|v| v as f32)), "{:?} hangs over lava", s.at);
        }
        println!("{map}: {hung} cells offer a wall");
        assert!(hung > 50, "{hung}");
        for p in added_at(&mut g, map) {
            assert!(!lava_under(&land, p), "{p:?} is over lava");
        }
    }

    #[test]
    fn bug_dmc_child_reshuffle_places_no_enemy_under_map_or_on_lava() {
        let Some(mut g) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let map: &str = "DeathMountainCrater_Child";
        let land: pa::Ground = pa::ground_of(&mut g.lib, &g.names, map).unwrap();
        for n in land.reach.spots(&land.land.solid, &[]) {
            let p: [f32; 3] = n.at.map(|v| v as f32);
            assert!(!lava_under(&land, p), "Link walks on lava at {p:?}");
            assert!(!(p[2] > 34.0 && p[1] > 90.0 && p[1] < 115.0), "{p:?} is behind the crater wall, under the map");
        }
        for p in added_at(&mut g, map) {
            assert!(!lava_under(&land, p), "{p:?} is over lava");
            assert!(p[1] > 107.0 || p[1] < 90.0, "{p:?} is at the height of the lava");
            let up: Option<crate::solid::Hit> = land.land.solid.ray_but([p[0] as f64, p[1] as f64 + 1.0, p[2] as f64], [0.0, 1.0, 0.0], 200.0, crate::body::MOVES | crate::body::HIDDEN);
            assert!(up.is_none_or(|h| h.normal[1] <= 0.05), "{p:?} is under the map");
        }
    }

    #[test]
    fn bug_water_surface_enemy_stays_inside_pit_wall_in_botw() {
        let Some(mut g) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let map: &str = "BottomOfTheWell";
        let land: pa::Ground = pa::ground_of(&mut g.lib, &g.names, map).unwrap();
        let k: &ed::Kind = ed::data().unwrap().kind("Enemy_Octorok").unwrap();
        assert!(settle::settle(&land.site(), k, true, [-19.5, 85.3, -37.5], 85.3, true).is_err());
        let codes: Vec<&str> = codes_at(&land, map, "Enemy_Octorok", "-19.5\t85.3\t-37.5", "water_surface");
        assert!(codes.contains(&crate::sound::NO_FLOOR) && codes.contains(&crate::sound::BEHIND), "{codes:?}");
        assert!(settle::settle(&land.site(), k, true, [-26.0, 85.3, -37.5], 85.3, true).is_ok(), "the pool inside the wall still takes one");
        let out: Out = planned(&mut g, &[], map, map);
        for r in ops(&out.batch, "add").iter().map(|o| o.get("record").unwrap()) {
            let p: [f32; 3] = xyz(r);
            assert!(!(p[0] > -20.5 && p[0] < -18.5 && (p[2] + 37.5).abs() < 1.0 && (p[1] - 85.3).abs() < 1.0), "{} at {p:?} is outside the pit", text(r, "kind"));
        }
    }

    #[test]
    fn bug_no_enemy_stands_past_the_graveyard_exit_or_on_the_lost_woods_canopy() {
        let Some(mut g) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        for p in added_at(&mut g, "Graveyard_Child") {
            assert!(p[0] > -52.0, "{p:?} is past the way to Kakariko");
        }
        for p in added_at(&mut g, "LostWood_Adult") {
            assert!(p[1] < 105.0, "{p:?} is on the canopy");
        }
    }

    #[test]
    fn reshuffle_fills_the_rooms_of_jabu_jabu_by_what_fits_and_mixes_the_octorok_room() {
        let Some(mut g) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let out: Out = planned(&mut g, &[], "jabu", "InsideJabuJabuBelly");
        println!("{}", text(&out.summary, "line"));
        within_targets(&out.summary);
        let hs: Vec<&Json> = halls(&out.summary);
        for room in [0, 1, 2, 5, 7, 8, 11, 13, 14, 18] {
            let h: &Json = hs.iter().copied().find(|h| h.get("room").and_then(Json::as_i64) == Some(room)).unwrap_or_else(|| panic!("room {room} has no entry"));
            println!("room {room}: {} of {} ({})", num(h, "placed"), num(h, "want"), text(h, "why"));
            assert!(num(h, "placed") > 0, "room {room} has enemies in the game and got none: {}", text(h, "why"));
        }
        let pond: &Json = hs.iter().copied().find(|h| h.get("room").and_then(Json::as_i64) == Some(13)).unwrap();
        let kinds: Vec<&str> = pond.get("kinds").and_then(Json::as_obj).unwrap().iter().map(|e| e.0.as_str()).collect();
        let shares: BS<usize> = kinds.iter().map(|k| horde::share_of_kind(ed::data().unwrap(), k)).collect();
        assert!(kinds.len() >= 4 && shares.len() == 3, "room 13 holds {kinds:?}");
        assert!(num(&out.summary, "placed") > 200, "{}", text(&out.summary, "line"));
    }

    #[test]
    fn reshuffle_places_no_ground_enemy_under_water_on_water_maps() {
        let Some(mut g) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        for map in ["ZoraRiver_Child", "ZoraFountain_Child", "WaterTemple", "HyruleField_Child"] {
            let out: Out = planned(&mut g, &[], "water-check", map);
            let pool: crate::water::Pool = crate::water::pool(&mut g.lib, map).unwrap();
            let adds: Vec<&Json> = ops(&out.batch, "add").iter().map(|o| o.get("record").unwrap()).collect();
            for a in &adds {
                let k: &ed::Kind = ed::data().unwrap().kind(text(a, "kind")).unwrap();
                let walker: bool = k.anchors.contains(&ed::Anchor::WaterSurface);
                if horde::share_of(horde::class_of(k)) == 0 && !walker {
                    let p: [f32; 3] = xyz(a);
                    assert!(!pool.under_water([p[0] as f64, p[1] as f64, p[2] as f64]), "{map}: ground {} placed underwater at {p:?}", text(a, "kind"));
                }
            }
        }
    }

    #[test]
    fn bug_dmc_child_flood_stays_inside_the_crater_wall() {
        let Some(mut g) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let gr: pa::Ground = pa::ground_of(&mut g.lib, &g.names, "DeathMountainCrater_Child").unwrap();
        let s: &crate::solid::Solid = &gr.land.solid;
        for out in [[3.5, 128.92, 58.5], [2.5, 127.147, 69.5], [-16.5, 127.262, 61.5]] {
            assert!(!gr.reach.holds(s, out), "outer hillside {out:?} leaked through crater wall");
        }
        for inside in [[1.54, 128.1, 48.32], [-17.373, 68.89, 52.575], [-50.847, 71.165, -0.197]] {
            assert!(gr.reach.holds(s, inside), "playable spot {inside:?} lost");
        }
    }

    #[test]
    fn bug_dmc_adult_flood_stays_out_of_the_fire_temple() {
        let Some(mut g) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let gr: pa::Ground = pa::ground_of(&mut g.lib, &g.names, "DeathMountainCrater_Adult").unwrap();
        let s: &crate::solid::Solid = &gr.land.solid;
        for out in [[-2.5, 109.76, -62.5], [3.5, 109.80, -62.5], [-1.5, 114.87, -55.5]] {
            assert!(!gr.reach.holds(s, out), "Fire Temple leak reached {out:?}");
        }
        for inside in [[0.5, 113.0, -30.5], [1.54, 128.1, 48.32], [-17.373, 68.89, 52.575]] {
            assert!(gr.reach.holds(s, inside), "playable spot {inside:?} lost");
        }
    }
}
