use std::path::{Path as P, PathBuf as PB};

use ootrr_core::json::Json;
use ootrr_web::body;
use ootrr_web::error::{Fail, Hr};

use crate::gate_check::Scan;
use crate::one_spot::r3;
use crate::placements::KIND as PK;
use crate::records::{self as rs, Kind};

pub const FILE: &str = "data/gates.json";
const SETTING: &str = "enemy_gates";
const KIND: Kind = Kind { noun: "gate", plural: "gates", keyed: true, custom: "extra/gate_", fresh: "" };

pub fn path(modkit: &P) -> PB {
    modkit.join(FILE)
}

pub fn list(p: &P, map: Option<&str>) -> Hr<Json> {
    rs::list(p, KIND, map)
}

pub fn edit(p: &P, j: &Json, f: &Scan) -> Hr<Json> {
    rs::edit(p, KIND, j, &|old: &str, new: &str| crate::gate_check::on_gates(p, f, old, new))
}

pub struct Side {
    pub map: String,
    pub chest: [f64; 3],
    pub room: Option<i32>,
    pub kind: String,
    pub pos: [f64; 3],
    pub spot: Json,
}

pub fn ask<'a>(j: &'a Json, field: &str) -> Hr<(&'a str, [f64; 3])> {
    let g: &Json = j.get(field).filter(|g| matches!(g, Json::Obj(_))).ok_or_else(|| Fail::bad(&format!("{field} must be an object with kind and pos")))?;
    let at: [f64; 3] = crate::place::three(g.get("pos").and_then(Json::as_arr), &format!("{field} pos must be a list of three numbers"))?;
    Ok((body::text(g, "kind")?, at))
}

fn versions(j: &Json) -> Hr<(&str, &str)> {
    Ok((body::text(j, "gates_version")?, body::text(j, "placements_version")?))
}

fn guard(pid: &str, gid: &str, s: &Side) -> Json {
    Json::obj()
        .with("id", pid.into())
        .with("hash", Json::Null)
        .with("source", "extra".into())
        .with("setting", SETTING.into())
        .with("shuffle", Json::Bool(true))
        .with("map", crate::place::base_of(&s.map).into())
        .with("room", s.room.map_or(Json::Null, |r| Json::Int(i64::from(r))))
        .with("age", crate::place::age_of(&s.map).into())
        .with("kind", s.kind.as_str().into())
        .with("scale", Json::Null)
        .with("scope", "enemy".into())
        .with("pos", Json::Arr(s.pos.iter().map(|v| Json::Num(r3(*v))).collect()))
        .with("rot_y", Json::Num(0.0))
        .with("spot", s.spot.clone())
        .with("drop", Json::obj().with("location", Json::Null))
        .with("can_be_swapped", Json::Bool(true))
        .with("cannot_be_swapped_reason", Json::Null)
        .with("always", Json::Bool(true))
        .with("origin", "hand".into())
        .with("gate", gid.into())
        .with("soul_exempt", Json::Bool(false))
}

fn record(name: &str, loc: &str, h: u64, pid: &str, s: &Side) -> Json {
    let target: Json = Json::obj().with("kind", "chest".into()).with("name", name.into()).with("map", s.map.as_str().into()).with("chest_hash", format!("{h:016x}").as_str().into());
    let lock: Json = Json::obj().with("guard_kind", s.kind.as_str().into()).with("more_kind", Json::Null).with("zone", crate::zone::around(s.chest, s.pos));
    let watch: Json = Json::obj().with("placement", pid.into()).with("reads", Json::strs(["Dead", "Logic_Alive"])).with("counted", Json::Bool(true));
    Json::obj()
        .with("source", "extra".into())
        .with("setting", SETTING.into())
        .with("map", crate::place::base_of(&s.map).into())
        .with("room", Json::Null)
        .with("module", Json::Null)
        .with("timed", Json::Bool(false))
        .with("opens", Json::obj().with("locations", Json::strs([loc])).with("exits", Json::Arr(Vec::new())).with("entries", Json::Arr(Vec::new())))
        .with("watches", Json::Arr(vec![watch]))
        .with("requires", Json::Null)
        .with("is_gate", Json::Bool(true))
        .with("not_a_gate_reason", Json::Null)
        .with("guards_can_be_swapped", Json::Bool(true))
        .with("guards_cannot_be_swapped_reason", Json::Null)
        .with("target", target)
        .with("locks", Json::obj().with("enemies", lock))
        .with("held", Json::Bool(true))
}

fn made(recs: &[(String, Json)]) -> Json {
    Json::Arr(recs.iter().map(|(id, r)| Json::obj().with("id", id.as_str().into()).with("record", r.clone()).with("rev", rs::rev(r).into())).collect())
}

fn written(op: &str, (gp, pp): (&P, &P), j: &Json, old: (&str, &str), new: (&str, &str), recs: (&[(String, Json)], &[(String, Json)]), f: &Scan) -> Hr<Json> {
    let (gv, pv): (&str, &str) = versions(j)?;
    let said: Json = crate::gate_check::on_both(gp, f, old, new)?;
    rs::save_both((pp, PK, old.1, new.1), (gp, KIND, old.0, new.0))?;
    Ok(Json::obj()
        .with("op", op.into())
        .with("gates", made(recs.0))
        .with("placements", made(recs.1))
        .with("gates_version", rs::hash(new.0.as_bytes()).into())
        .with("placements_version", rs::hash(new.1.as_bytes()).into())
        .with("reapplied", (gv != rs::hash(old.0.as_bytes()) || pv != rs::hash(old.1.as_bytes())).into())
        .with("checked", said))
}

pub fn make(gp: &P, pp: &P, j: &Json, loc: &str, h: u64, sides: &[Side], f: &Scan) -> Hr<Json> {
    let name: &str = body::text(j, "name")?;
    versions(j)?;
    let (gt, gi): (String, Vec<(String, Json)>) = rs::text_of(gp, KIND)?;
    let (pt, pi): (String, Vec<(String, Json)>) = rs::text_of(pp, PK)?;
    let num = |id: &str, pre: &str| id.strip_prefix(pre).and_then(|s| s.split('/').next()).and_then(|s| s.parse::<u32>().ok());
    let top: u32 = gi.iter().filter_map(|x| num(&x.0, KIND.custom)).chain(pi.iter().filter_map(|x| num(&x.0, "extra/gate/"))).max().unwrap_or(0);
    let mut gates: Vec<(String, Json)> = Vec::new();
    let mut guards: Vec<(String, Json)> = Vec::new();
    for (i, s) in (1u32..).zip(sides) {
        let (gid, pid): (String, String) = (format!("{}{:02}", KIND.custom, top + i), format!("extra/gate/{:02}/0", top + i));
        guards.push((pid.clone(), guard(&pid, &gid, s)));
        gates.push((gid, record(name, loc, h, &pid, s)));
    }
    let (g1, p1): (String, String) = (rs::with_added(&gt, KIND, &gates)?, rs::with_added(&pt, PK, &guards)?);
    written("make", (gp, pp), j, (&gt, &pt), (&g1, &p1), (&gates, &guards), f)
}

fn deleted(j: &Json, k: &str) -> Hr<Vec<(String, usize, String)>> {
    let bad = || Fail::bad(&format!("{k} must be the list of id, index and text the delete answered"));
    let at = |x: &Json| x.get("index").and_then(Json::as_i64).and_then(|n| usize::try_from(n).ok()).ok_or_else(bad);
    j.get(k).and_then(Json::as_arr).ok_or_else(bad)?.iter().map(|x| Ok((body::text(x, "id")?.to_string(), at(x)?, body::text(x, "text")?.to_string()))).collect()
}

pub fn restore(gp: &P, pp: &P, j: &Json, f: &Scan) -> Hr<Json> {
    let (gb, pb): (Vec<(String, usize, String)>, Vec<(String, usize, String)>) = (deleted(j, "gates")?, deleted(j, "placements")?);
    if gb.is_empty() {
        return Err(Fail::bad("gates must name at least one gate"));
    }
    for x in &gb {
        rs::custom_only(&KIND, &x.0)?;
    }
    versions(j)?;
    let (gt, pt): (String, String) = (rs::text_of(gp, KIND)?.0, rs::text_of(pp, PK)?.0);
    let (g1, gates): (String, Vec<(String, Json)>) = rs::put_back(&gt, KIND, &gb)?;
    let (p1, guards): (String, Vec<(String, Json)>) = rs::put_back(&pt, PK, &pb)?;
    written("restore", (gp, pp), j, (&gt, &pt), (&g1, &p1), (&gates, &guards), f)
}

pub fn unmake(gp: &P, pp: &P, j: &Json, f: &Scan) -> Hr<Json> {
    let bad = || Fail::bad("ids must be a list of gate ids");
    let ids: Vec<String> = j.get("ids").and_then(Json::as_arr).filter(|a| !a.is_empty()).ok_or_else(bad)?.iter().map(|x| x.as_str().map(str::to_string).ok_or_else(bad)).collect::<Hr<Vec<String>>>()?;
    let (gv, pv): (&str, &str) = versions(j)?;
    let (gt, gi): (String, Vec<(String, Json)>) = rs::text_of(gp, KIND)?;
    let (pt, pi): (String, Vec<(String, Json)>) = rs::text_of(pp, PK)?;
    let (gs, ps): (bool, bool) = (gv != rs::hash(gt.as_bytes()), pv != rs::hash(pt.as_bytes()));
    let given = |id: &str| j.get("revs").and_then(|r| r.get(id)).and_then(Json::as_str);
    let mut guards: Vec<String> = Vec::new();
    for id in &ids {
        rs::custom_only(&KIND, id)?;
        let cur: &Json = gi.iter().find(|x| &x.0 == id).map(|x| &x.1).ok_or_else(|| if gs { Fail::new(409, &format!("gate {id} was deleted on disk since you read it; reload the gates")) } else { Fail::new(404, &format!("no gate has id {id}")) })?;
        rs::stale_check(&KIND, id, cur, gs, given(id))?;
        for (pid, rec) in pi.iter().filter(|x| x.1.get("gate").and_then(Json::as_str) == Some(id.as_str())) {
            rs::stale_check(&PK, pid, rec, ps, given(pid))?;
            guards.push(pid.clone());
        }
    }
    let (g1, gone): (String, Vec<Json>) = rs::without(&gt, KIND, &ids)?;
    let (p1, left): (String, Vec<Json>) = rs::without(&pt, PK, &guards)?;
    let said: Json = crate::gate_check::on_both(gp, f, (&gt, &pt), (&g1, &p1))?;
    rs::save_both((pp, PK, &pt, &p1), (gp, KIND, &gt, &g1))?;
    Ok(Json::obj()
        .with("op", "delete".into())
        .with("gates", Json::Arr(gone))
        .with("placements", Json::Arr(left))
        .with("gates_version", rs::hash(g1.as_bytes()).into())
        .with("placements_version", rs::hash(p1.as_bytes()).into())
        .with("checked", said))
}

fn owner(rec: &Json) -> Option<&str> {
    rec.get("barrier").or_else(|| rec.get("target")).and_then(|b| b.get("map")).and_then(Json::as_str)
}

pub fn matches_map(key: &str, rec: &Json, map: &str) -> bool {
    let gm: &str = rec.get("map").and_then(Json::as_str).unwrap_or("");
    if gm.is_empty() {
        return false;
    }
    let fam: &str = crate::warp::family(map);
    if gm != map && gm != fam && crate::warp::family(gm) != map {
        return false;
    }
    if map != fam {
        if let Some((prefix, _)) = key.split_once('/')
            && crate::warp::family(prefix) == fam
            && prefix != fam
            && prefix != map
        {
            return false;
        }
        if let Some(bm) = owner(rec) {
            return bm == map;
        }
    }
    true
}

pub fn map_mismatch_owner(key: &str, rec: &Json, map: &str) -> String {
    let gm: &str = rec.get("map").and_then(Json::as_str).unwrap_or("");
    let fam: &str = crate::warp::family(map);
    if (gm == map || gm == fam || crate::warp::family(gm) == map) && map != fam {
        if let Some((prefix, _)) = key.split_once('/')
            && crate::warp::family(prefix) == fam
            && prefix != fam
            && prefix != map
        {
            return prefix.to_string();
        }
        if let Some(bm) = owner(rec) {
            return bm.to_string();
        }
    }
    gm.to_string()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use ootrr_core::enemy_rando::data::{self as ed, Data};
    use ootrr_core::enemy_rando::gate_lock as gl;
    use ootrr_core::json;
    use ootrr_core::romfs::Romfs;
    use ootrr_web::error::Fail;
    use ootrr_web::req::Req;

    use super::*;
    use crate::api::{Answer, Api};
    use crate::gate_check::cat;
    use crate::gate_check::tests::{both_ages_files, game_dir, post, version as vt};
    use crate::records::{record_text, rev};

    const X: &str = " \"extra/gate_01\": {\r\n  \"source\": \"extra\",\r\n  \"map\": \"M\",\r\n  \"room\": null,\r\n  \"barrier\": {\r\n   \"radius\": 10.0,\r\n   \"zone\": {\r\n    \"center\": [\r\n     -6.4,\r\n     103.81,\r\n     -53.4\r\n    ],\r\n    \"half\": [\r\n     10.0,\r\n     10.0\r\n    ],\r\n    \"height\": 8.0,\r\n    \"yaw\": 0.0\r\n   }\r\n  },\r\n  \"notes\": {\r\n   \"why\": \"caf\u{e9} \\\"kept\\\"\"\r\n  }\r\n }";
    const Y: &str = " \"extra/gate_02\": {\r\n  \"map\": \"N\",\r\n  \"timed\": false,\r\n  \"watches\": []\r\n }";
    const V: &str = " \"Stage/Stage_1\": {\r\n  \"map\": \"D\",\r\n  \"notes\": {}\r\n }";

    fn file(recs: &[&str]) -> String {
        if recs.is_empty() {
            return "{}\r\n".to_string();
        }
        format!("{{\r\n{}\r\n}}\r\n", recs.join(",\r\n"))
    }

    fn dir(n: &str, text: &str) -> PB {
        let d: PB = std::env::temp_dir().join(format!("ootrr-gates-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("data")).unwrap();
        fs::write(path(&d), text).unwrap();
        d
    }

    fn version(p: &P) -> String {
        list(p, None).unwrap().get("version").and_then(Json::as_str).unwrap().to_string()
    }

    fn ask(p: &P, req: &str) -> Hr<Json> {
        edit(p, &json::parse(req).unwrap(), &crate::gate_check::no_game())
    }

    fn on_disk(p: &P) -> String {
        fs::read_to_string(p).unwrap()
    }

    #[test]
    fn a_gate_written_back_is_the_python_writer_s_bytes() {
        for r in [X, Y, V] {
            let (k, v): (&str, &str) = r.trim_start().split_once(": ").unwrap();
            let rec: Json = json::parse(v).unwrap();
            assert_eq!(format!(" {k}: {}", record_text(&rec, "\r\n")), r);
        }
    }

    #[test]
    fn the_list_is_keyed_by_id_and_can_be_cut_to_one_map() {
        let d: PB = dir("list", &file(&[X, Y, V]));
        let p: PB = path(&d);
        let all: Json = list(&p, None).unwrap();
        let g: &[(String, Json)] = all.get("gates").and_then(Json::as_obj).unwrap();
        assert_eq!(g.iter().map(|e| e.0.as_str()).collect::<Vec<&str>>(), ["extra/gate_01", "extra/gate_02", "Stage/Stage_1"]);
        assert_eq!(all.get("revs").and_then(|r| r.get("extra/gate_02")).and_then(Json::as_str), Some(rev(&g[1].1).as_str()));
        let one: Json = list(&p, Some("N")).unwrap();
        assert_eq!(one.get("gates").and_then(Json::as_obj).map(<[(String, Json)]>::len), Some(1));
        assert_eq!(one.get("version"), all.get("version"));
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn an_update_changes_only_the_touched_gate_and_keeps_its_notes_and_the_other_records() {
        let t: String = file(&[X, Y, V]);
        let d: PB = dir("update", &t);
        let p: PB = path(&d);
        let v: String = version(&p);
        let out: Json = ask(&p, &format!("{{\"op\":\"update\",\"id\":\"extra/gate_01\",\"version\":\"{v}\",\"record\":{{\"room\":3,\"barrier\":{{\"radius\":12,\"zone\":{{\"center\":[-6,100,-53.4],\"half\":[20,10],\"height\":8,\"yaw\":0}}}}}}}}")).unwrap();
        let after: String = on_disk(&p);
        let (pre, post): (usize, usize) = (t.find(X).unwrap(), t.len() - t.find(X).unwrap() - X.len());
        assert_eq!(after[..pre], t[..pre]);
        assert_eq!(after[after.len() - post..], t[t.len() - post..]);
        assert!(after.contains(Y) && after.contains(V));
        assert!(after.contains("\"radius\": 12.0,") && after.contains("-6.0,\r\n     100.0,\r\n     -53.4") && after.contains("\"room\": 3,"), "{after}");
        assert!(after.contains("\"notes\": {\r\n   \"why\": \"caf\u{e9} \\\"kept\\\"\"\r\n  }\r\n },\r\n \"extra/gate_02\""));
        let rec: &Json = out.get("record").unwrap();
        assert_eq!(rec.get("notes"), json::parse(X.trim_start().split_once(": ").unwrap().1).unwrap().get("notes"));
        assert_eq!(out.get("rev").and_then(Json::as_str), Some(rev(rec).as_str()));
        assert_eq!(out.get("version").and_then(Json::as_str), Some(version(&p).as_str()));
        assert!(!p.with_extension("json.tmp").exists());
        let v: String = version(&p);
        let out: Json = ask(&p, &format!("{{\"op\":\"update\",\"id\":\"extra/gate_02\",\"version\":\"{v}\",\"unset\":[\"watches\",\"timed\"]}}")).unwrap();
        let rec: &Json = out.get("record").unwrap();
        assert!(rec.get("watches").is_none() && rec.get("timed").is_none() && rec.get("map").is_some());
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn an_update_that_changes_nothing_leaves_the_file_byte_identical() {
        let t: String = file(&[X, Y, V]);
        let d: PB = dir("same", &t);
        let p: PB = path(&d);
        let v: String = version(&p);
        let rec: Json = json::parse(X.trim_start().split_once(": ").unwrap().1).unwrap();
        let out: Json = ask(&p, &format!("{{\"op\":\"update\",\"id\":\"extra/gate_01\",\"version\":\"{v}\",\"record\":{rec}}}")).unwrap();
        assert_eq!(out.get("changed"), Some(&Json::Bool(false)));
        assert_eq!(on_disk(&p), t);
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn add_appends_one_gate_under_the_next_free_custom_id_or_the_one_asked_for() {
        let t: String = file(&[X, V, " \"extra/gate_09\": {\r\n  \"map\": \"Q\"\r\n }"]);
        let d: PB = dir("add", &t);
        let p: PB = path(&d);
        let v: String = version(&p);
        let out: Json = ask(&p, &format!("{{\"op\":\"add\",\"version\":\"{v}\",\"record\":{{\"map\":\"R\",\"held\":true}}}}")).unwrap();
        assert_eq!(out.get("id").and_then(Json::as_str), Some("extra/gate_10"));
        assert!(on_disk(&p).ends_with(",\r\n \"extra/gate_10\": {\r\n  \"map\": \"R\",\r\n  \"held\": true\r\n }\r\n}\r\n"));
        assert!(on_disk(&p).starts_with(t.trim_end_matches("\r\n}\r\n")));
        let v: String = version(&p);
        let out: Json = ask(&p, &format!("{{\"op\":\"add\",\"id\":\"extra/gate_30\",\"version\":\"{v}\",\"record\":{{\"map\":\"S\"}}}}")).unwrap();
        assert_eq!(out.get("record").and_then(|r| r.get("map")).and_then(Json::as_str), Some("S"));
        let v: String = version(&p);
        let dup: Fail = ask(&p, &format!("{{\"op\":\"add\",\"id\":\"extra/gate_30\",\"version\":\"{v}\",\"record\":{{}}}}")).unwrap_err();
        assert!(dup.status == 409 && dup.msg.contains("exists"), "{dup:?}");
        fs::remove_dir_all(&d).unwrap();
        let d: PB = dir("add-empty", &file(&[]));
        let p: PB = path(&d);
        let v: String = version(&p);
        let out: Json = ask(&p, &format!("{{\"op\":\"add\",\"version\":\"{v}\",\"record\":{{\"map\":\"R\"}}}}")).unwrap();
        assert_eq!(out.get("id").and_then(Json::as_str), Some("extra/gate_01"));
        assert_eq!(on_disk(&p), "{\r\n \"extra/gate_01\": {\r\n  \"map\": \"R\"\r\n }\r\n}\r\n");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn delete_takes_a_custom_gate_first_middle_last_or_only_and_a_vanilla_one_is_refused() {
        let d: PB = dir("delete", &file(&[X]));
        let p: PB = path(&d);
        let del = |id: &str| {
            let v: String = version(&p);
            ask(&p, &format!("{{\"op\":\"delete\",\"id\":\"{id}\",\"version\":\"{v}\"}}"))
        };
        assert_eq!(del("extra/gate_01").unwrap().get("record"), Some(&Json::Null));
        assert_eq!(on_disk(&p), file(&[]));
        for (id, left) in [("extra/gate_01", [Y, V]), ("extra/gate_02", [X, V])] {
            fs::write(&p, file(&[X, Y, V])).unwrap();
            del(id).unwrap();
            assert_eq!(on_disk(&p), file(&left), "{id}");
        }
        fs::write(&p, file(&[V, X])).unwrap();
        del("extra/gate_01").unwrap();
        assert_eq!(on_disk(&p), file(&[V]));
        fs::write(&p, file(&[X, Y, V])).unwrap();
        assert_eq!(del("extra/gate_77").unwrap_err().status, 404);
        let before: String = on_disk(&p);
        assert_eq!(del("Stage/Stage_1").unwrap_err().status, 400);
        let v: String = version(&p);
        assert_eq!(ask(&p, &format!("{{\"op\":\"update\",\"id\":\"Stage/Stage_1\",\"version\":\"{v}\",\"record\":{{\"map\":\"Z\"}}}}")).unwrap_err().status, 400);
        assert_eq!(ask(&p, &format!("{{\"op\":\"add\",\"id\":\"Stage/Stage_2\",\"version\":\"{v}\",\"record\":{{}}}}")).unwrap_err().status, 400);
        assert_eq!(on_disk(&p), before);
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_file_changed_on_disk_is_reapplied_when_the_gate_is_unchanged_and_refused_when_it_changed() {
        let d: PB = dir("stale", &file(&[X, Y, V]));
        let p: PB = path(&d);
        let seen: Json = list(&p, None).unwrap();
        let v: String = seen.get("version").and_then(Json::as_str).unwrap().to_string();
        let rv = |id: &str| seen.get("revs").and_then(|r| r.get(id)).and_then(Json::as_str).unwrap().to_string();
        let other: String = V.replace("\"D\"", "\"E\"");
        fs::write(&p, file(&[X, Y, &other])).unwrap();
        let out: Json = ask(&p, &format!("{{\"op\":\"update\",\"id\":\"extra/gate_02\",\"version\":\"{v}\",\"rev\":\"{}\",\"record\":{{\"timed\":true}}}}", rv("extra/gate_02"))).unwrap();
        assert_eq!(out.get("reapplied"), Some(&Json::Bool(true)));
        assert!(on_disk(&p).contains(&other) && on_disk(&p).contains("\"timed\": true"));
        let moved: Fail = ask(&p, &format!("{{\"op\":\"update\",\"id\":\"extra/gate_02\",\"version\":\"{v}\",\"rev\":\"{}\",\"record\":{{\"timed\":false}}}}", rv("extra/gate_02"))).unwrap_err();
        assert!(moved.status == 409 && moved.msg.contains("gate extra/gate_02 changed on disk since you read it"), "{moved:?}");
        let norev: Fail = ask(&p, &format!("{{\"op\":\"delete\",\"id\":\"extra/gate_01\",\"version\":\"{v}\"}}")).unwrap_err();
        assert!(norev.status == 409 && norev.msg.contains("no rev"), "{norev:?}");
        let before: String = on_disk(&p);
        fs::write(&p, file(&[Y, V])).unwrap();
        let gone: Fail = ask(&p, &format!("{{\"op\":\"delete\",\"id\":\"extra/gate_01\",\"version\":\"{v}\",\"rev\":\"{}\"}}", rv("extra/gate_01"))).unwrap_err();
        assert!(gone.status == 409 && gone.msg.contains("deleted on disk"), "{gone:?}");
        fs::write(&p, before).unwrap();
        let raced: Fail = ask(&p, &format!("{{\"op\":\"add\",\"id\":\"extra/gate_02\",\"version\":\"{v}\",\"record\":{{}}}}")).unwrap_err();
        assert!(raced.status == 409 && raced.msg.contains("added on disk"), "{raced:?}");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_broken_file_or_request_is_refused_without_writing() {
        let d: PB = dir("broken", "[{\"id\":\"a\"}]");
        let p: PB = path(&d);
        assert_eq!(ask(&p, "{\"op\":\"delete\",\"id\":\"extra/gate_01\",\"version\":\"x\"}").unwrap_err().status, 422);
        fs::write(&p, "{\"extra/gate_01\":{},\"extra/gate_01\":{}}").unwrap();
        assert!(ask(&p, "{\"op\":\"delete\",\"id\":\"extra/gate_01\",\"version\":\"x\"}").unwrap_err().msg.contains("twice"));
        fs::write(&p, "{\"extra/gate_01\":3}").unwrap();
        assert_eq!(ask(&p, "{\"op\":\"delete\",\"id\":\"extra/gate_01\",\"version\":\"x\"}").unwrap_err().status, 422);
        fs::write(&p, file(&[X])).unwrap();
        for b in ["{\"op\":\"move\",\"version\":\"x\"}", "{\"op\":\"add\",\"version\":\"x\",\"record\":[]}", "{\"op\":\"add\",\"record\":{}}", "{\"op\":\"add\",\"version\":\"x\",\"id\":3,\"record\":{}}"] {
            assert_eq!(ask(&p, b).unwrap_err().status, 400, "{b}");
        }
        assert_eq!(on_disk(&p), file(&[X]));
        fs::remove_dir_all(&d).unwrap();
    }

    const ROUTE: &str = "/api/gates/chest-new";
    const ZR: &str = "8838426083116998768";
    const KF: &str = "16757992849254467386";

    fn opened(n: &str) -> Option<(Api, PB, String, String)> {
        let root: PB = game_dir()?;
        let (d, gt, pt): (PB, String, String) = both_ages_files(n, false);
        let a: Api = Api::new(false, false).with_longshot_mod(Some(d.clone()));
        a.open(&root, None, &[]).unwrap();
        Some((a, d, gt, pt))
    }

    fn get(a: &Api, path: &str, q: &[(&str, &str)]) -> Json {
        let heads: Vec<(String, String)> = vec![("host".into(), "127.0.0.1:47822".into())];
        let query: Vec<(String, String)> = q.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let r: Answer = a.answer(&Req { method: "GET".into(), path: path.into(), query, heads, body: Vec::new() });
        json::parse(&String::from_utf8(r.body).unwrap()).unwrap()
    }

    fn chest_at(a: &Api, map: &str, h: &str) -> ([f64; 3], Json) {
        let j: Json = get(a, "/api/silver/targets", &[("map", map)]);
        let c: Json = j.get("chests").and_then(Json::as_arr).unwrap().iter().find(|c| c.get("hash").and_then(Json::as_str) == Some(h)).unwrap().clone();
        let p: Vec<f64> = c.get("pos").and_then(Json::as_arr).unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
        ([p[0], p[1], p[2]], c.get("room").unwrap().clone())
    }

    fn near(c: [f64; 3]) -> String {
        format!("[{},{},{}]", c[0] + 3.0, c[1], c[2] + 3.0)
    }

    fn make_body(map: &str, h: &str, files: (&str, &str), guard: [f64; 3], other: Option<[f64; 3]>) -> String {
        let o: String = other.map_or(String::new(), |p| format!(r#""other":{{"kind":"Enemy_Stalfos","pos":{}}},"#, near(p)));
        format!(r#"{{"map":"{map}","chest":"{h}","name":"the test chest","guard":{{"kind":"Enemy_Stalfos","pos":{}}},{o}"gates_version":"{}","placements_version":"{}"}}"#, near(guard), vt(files.0), vt(files.1))
    }

    fn both_files(d: &P) -> (String, String) {
        (on_disk(&path(d)), on_disk(&crate::placements::path(d)))
    }

    fn ids(j: &Json, k: &str) -> Vec<String> {
        j.get(k).and_then(Json::as_arr).unwrap().iter().map(|x| x.get("id").and_then(Json::as_str).unwrap().to_string()).collect()
    }

    fn answered_as_saved(j: &Json, g1: &str, p1: &str) {
        assert_eq!(j.get("gates_version").and_then(Json::as_str), Some(vt(g1).as_str()));
        assert_eq!(j.get("placements_version").and_then(Json::as_str), Some(vt(p1).as_str()));
        let (gj, pj): (Json, Json) = (json::parse(g1).unwrap(), json::parse(p1).unwrap());
        for k in ["gates", "placements"] {
            for x in j.get(k).and_then(Json::as_arr).unwrap() {
                let id: &str = x.get("id").and_then(Json::as_str).unwrap();
                let saved: &Json = if k == "gates" { gj.get(id).unwrap() } else { pj.as_arr().unwrap().iter().find(|p| p.get("id").and_then(Json::as_str) == Some(id)).unwrap() };
                assert_eq!(x.get("record"), Some(saved), "{id}");
                assert_eq!(x.get("rev").and_then(Json::as_str), Some(rev(saved).as_str()), "{id}");
            }
        }
    }

    fn delete_both(a: &Api, d: &P) -> Json {
        let (g, p): (String, String) = both_files(d);
        let (st, j): (u16, Json) = post(a, ROUTE, &format!(r#"{{"op":"delete","ids":["extra/gate_41","extra/gate_42"],"gates_version":"{}","placements_version":"{}"}}"#, vt(&g), vt(&p)));
        assert_eq!(st, 200, "{j}");
        j
    }

    fn restore_body(d: &P, gates: &Json, places: &Json) -> String {
        let (g, p): (String, String) = both_files(d);
        format!(r#"{{"op":"restore","gates":{gates},"placements":{places},"gates_version":"{}","placements_version":"{}"}}"#, vt(&g), vt(&p))
    }

    #[test]
    fn feat_a_deleted_chest_gate_comes_back_byte_for_byte_with_its_edited_zone_and_second_guard_for_both_ages() {
        let (d, gt, pt): (PB, String, String) = both_ages_files("restore", false);
        let a: Api = Api::new(false, false).with_longshot_mod(Some(d.clone()));
        let mut second: Json = json::parse(&pt).unwrap().as_arr().unwrap().iter().find(|p| p.get("id").and_then(Json::as_str) == Some("extra/gate/41/0")).unwrap().clone();
        second.put("id", "extra/gate/41/1".into());
        second.put("pos", json::parse("[-84.0, 122.263, 35.0]").unwrap());
        let zone: &str = r#"{"guard_kind":"Enemy_Stalfos","more_kind":null,"zone":{"center":[-82.0,122.263,33.5],"half":[12.0,9.0],"height":8.0,"yaw":0.0}}"#;
        let edits: [(&str, String); 2] = [
            ("/api/gates/edit", format!(r#"{{"op":"update","id":"extra/gate_41","version":"{}","record":{{"locks":{{"enemies":{zone}}}}}}}"#, vt(&gt))),
            ("/api/placements/edit", format!(r#"{{"op":"add","version":"{}","record":{second}}}"#, vt(&pt))),
        ];
        for (route, body) in &edits {
            let (st, j): (u16, Json) = post(&a, route, body);
            assert_eq!(st, 200, "{route} {j}");
        }
        let before: (String, String) = both_files(&d);
        let gone: Json = delete_both(&a, &d);
        assert_eq!(ids(&gone, "placements"), ["extra/gate/41/0", "extra/gate/41/1", "extra/gate/42/0"]);
        let body: String = restore_body(&d, gone.get("gates").unwrap(), gone.get("placements").unwrap());
        let (st, j): (u16, Json) = post(&a, ROUTE, &body);
        println!("ASK {ROUTE} {body}\nANSWER {st} {j}");
        let after: (String, String) = both_files(&d);
        let _ = fs::remove_dir_all(&d);
        assert_eq!(st, 200, "{j}");
        assert_eq!(j.get("op").and_then(Json::as_str), Some("restore"));
        assert_eq!(ids(&j, "gates"), ["extra/gate_41", "extra/gate_42"]);
        assert_eq!(ids(&j, "placements"), ["extra/gate/41/0", "extra/gate/41/1", "extra/gate/42/0"]);
        answered_as_saved(&j, &after.0, &after.1);
        assert!(before.0 != gt && before.1 != pt, "the edits did not change the files");
        assert!(after == before, "deleted and restored is not byte for byte the files before");
    }

    #[test]
    fn feat_a_restore_that_leaves_one_age_or_whose_id_is_taken_again_is_refused_and_writes_nothing() {
        let (d, _, _): (PB, String, String) = both_ages_files("unrestore", false);
        let a: Api = Api::new(false, false).with_longshot_mod(Some(d.clone()));
        let gone: Json = delete_both(&a, &d);
        let first = |k: &str| Json::Arr(gone.get(k).and_then(Json::as_arr).unwrap()[..1].to_vec());
        let mut wrong: Vec<String> = Vec::new();
        let mut ask = |body: String, want_st: u16, want: &str| {
            let files: (String, String) = both_files(&d);
            let (st, j): (u16, Json) = post(&a, ROUTE, &body);
            println!("ASK {ROUTE} {body}\nANSWER {st} {j}");
            let msg: &str = j.get("error").and_then(Json::as_str).unwrap_or("");
            let same: bool = both_files(&d) == files;
            if st != want_st || !msg.contains(want) || !same {
                wrong.push(format!("{want}: {st} {msg}, files unchanged {same}"));
            }
        };
        ask(restore_body(&d, &first("gates"), &first("placements")), 422, "extra/gate_41 one_age_only");
        let p: String = both_files(&d).1;
        let squat: String = format!(r#"{{"op":"add","version":"{}","record":{{"id":"extra/gate/42/0","map":"KokiriForest","age":"child","kind":"Enemy_Stalfos","pos":[0.0,0.0,0.0]}}}}"#, vt(&p));
        let (st, j): (u16, Json) = post(&a, "/api/placements/edit", &squat);
        assert_eq!(st, 200, "{j}");
        ask(restore_body(&d, gone.get("gates").unwrap(), gone.get("placements").unwrap()), 409, "placement extra/gate/42/0 is taken again");
        let _ = fs::remove_dir_all(&d);
        assert!(wrong.is_empty(), "restores not refused as they should be: {wrong:#?}");
    }

    #[test]
    fn feat_the_zone_check_of_a_chest_gate_takes_the_chest_from_the_open_game_else_from_the_saved_zone() {
        let Some((a, d, _, _)) = opened("zone") else {
            println!("skipped: set OOTRR_ROMFS");
            return;
        };
        let shut: Api = Api::new(false, false).with_longshot_mod(Some(d.clone()));
        let (c, _): ([f64; 3], Json) = chest_at(&a, "KokiriForest_Child", KF);
        let q: [(&str, &str); 4] = [("id", "extra/gate_41"), ("center", "-82.623,32.954"), ("half", "10,10"), ("yaw", "0")];
        let (open, closed): (Json, Json) = (get(&a, "/api/gates/zone-check", &q), get(&shut, "/api/gates/zone-check", &q));
        println!("GAME {open}\nNO GAME {closed}");
        let _ = fs::remove_dir_all(&d);
        let chest = |j: &Json, k: &str| j.get("chest").and_then(|x| x.get(k)).cloned().unwrap_or(Json::Null);
        assert_eq!(chest(&open, "from").as_str(), Some("game"), "{open}");
        let at: Vec<f64> = chest(&open, "pos").as_arr().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
        assert!(at.iter().zip(c).all(|(z, w)| (z - w).abs() < 0.01), "{open}");
        assert_eq!(chest(&closed, "from").as_str(), Some("saved zone"), "{closed}");
    }

    #[test]
    fn feat_a_chest_gate_for_both_ages_is_made_in_one_call_loads_as_the_build_loads_it_and_one_delete_takes_it_back() {
        let Some((a, d, gt, pt)) = opened("make") else {
            println!("skipped: set OOTRR_ROMFS");
            return;
        };
        let ((c, room), (ca, _)): (([f64; 3], Json), ([f64; 3], Json)) = (chest_at(&a, "ZoraRiver_Child", ZR), chest_at(&a, "ZoraRiver_Adult", ZR));
        let body: String = make_body("ZoraRiver_Child", ZR, (&gt, &pt), c, Some(ca));
        let (st, j): (u16, Json) = post(&a, ROUTE, &body);
        println!("ASK {ROUTE} {body}\nANSWER {st} {j}");
        let (g1, p1): (String, String) = both_files(&d);
        assert_eq!(st, 200, "{j}");
        assert_eq!(ids(&j, "gates"), ["extra/gate_43", "extra/gate_44"]);
        assert_eq!(ids(&j, "placements"), ["extra/gate/43/0", "extra/gate/44/0"]);
        answered_as_saved(&j, &g1, &p1);
        let (gj, pj): (Json, Json) = (json::parse(&g1).unwrap(), json::parse(&p1).unwrap());
        let guard: &Json = pj.as_arr().unwrap().iter().find(|p| p.get("id").and_then(Json::as_str) == Some("extra/gate/43/0")).unwrap();
        assert_eq!(guard.get("room"), Some(&room));
        let zone: &Json = gj.get("extra/gate_43").and_then(|g| g.get("locks")).and_then(|l| l.get("enemies")).and_then(|e| e.get("zone")).unwrap();
        let centre: Vec<f64> = zone.get("center").and_then(Json::as_arr).unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
        assert!(centre.iter().zip(c).all(|(z, w)| (z - w).abs() < 0.01), "{zone}");
        let data: Data = Data::parse(ed::KINDS, &p1, &g1).unwrap();
        let facts: gl::Facts = gl::Facts::read(&mut Romfs::open(&game_dir().unwrap()).unwrap(), cat().unwrap()).unwrap();
        for id in ["extra/gate_43", "extra/gate_44"] {
            let g: &ed::Gate = data.gates.get(id).unwrap();
            assert_eq!(gl::record(&data, Some(cat().unwrap()), g), None, "{id}");
            assert_eq!(gl::game(&data, cat().unwrap(), &facts, g), None, "{id}");
        }
        let del: String = format!(r#"{{"op":"delete","ids":["extra/gate_43","extra/gate_44"],"gates_version":"{}","placements_version":"{}"}}"#, vt(&g1), vt(&p1));
        let (st, j): (u16, Json) = post(&a, ROUTE, &del);
        println!("ASK {ROUTE} {del}\nANSWER {st} {j}");
        let back: (String, String) = both_files(&d);
        let _ = fs::remove_dir_all(&d);
        assert_eq!(st, 200, "{j}");
        assert_eq!(ids(&j, "placements"), ["extra/gate/43/0", "extra/gate/44/0"]);
        assert!(back.0 == gt && back.1 == pt, "made and deleted again is not byte for byte the files before");
    }

    #[test]
    fn feat_each_refusal_of_the_chest_gate_call_writes_nothing() {
        let Some((a, d, gt, pt)) = opened("refuse") else {
            println!("skipped: set OOTRR_ROMFS");
            return;
        };
        let (c, ca, k, ka): ([f64; 3], [f64; 3], [f64; 3], [f64; 3]) = (chest_at(&a, "ZoraRiver_Child", ZR).0, chest_at(&a, "ZoraRiver_Adult", ZR).0, chest_at(&a, "KokiriForest_Child", KF).0, chest_at(&a, "KokiriForest_Adult", KF).0);
        let f: (&str, &str) = (&gt, &pt);
        let fixture = |p: [f64; 3]| [p[0] - 0.377, p[1], p[2] - 5.954];
        let asks: [(String, u16, &str); 5] = [
            (make_body("ZoraRiver_Child", ZR, f, c, None), 422, "one_age_only: the chest stands in both ages' maps and only one has a record; give other, the guard for ZoraRiver_Adult"),
            (make_body("KokiriForest_Child", KF, f, fixture(k), Some(fixture(ka))), 422, "taken"),
            (make_body("ZoraRiver_Child", "1", f, c, Some(ca)), 422, "chest 1 not_its_id"),
            (format!(r#"{{"op":"delete","ids":["extra/gate_41"],"gates_version":"{}","placements_version":"{}"}}"#, vt(&gt), vt(&pt)), 422, "extra/gate_42 one_age_only"),
            (format!(r#"{{"op":"delete","ids":["extra/gate_41","extra/gate_42"],"gates_version":"old","placements_version":"{}"}}"#, vt(&pt)), 409, "no rev for gate extra/gate_41"),
        ];
        let mut wrong: Vec<String> = Vec::new();
        for (body, want_st, want) in &asks {
            let (st, j): (u16, Json) = post(&a, ROUTE, body);
            println!("ASK {ROUTE} {body}\nANSWER {st} {j}");
            let msg: &str = j.get("error").and_then(Json::as_str).unwrap_or("");
            let same: bool = both_files(&d) == (gt.clone(), pt.clone());
            if st != *want_st || !msg.contains(want) || !same {
                wrong.push(format!("{want}: {st} {msg}, files unchanged {same}"));
            }
        }
        let _ = fs::remove_dir_all(&d);
        assert!(wrong.is_empty(), "asks not refused as they should be: {wrong:#?}");
    }

    #[test]
    fn feat_a_chest_gate_request_with_a_bad_op_map_or_ids_is_refused_and_writes_nothing() {
        let (d, gt, pt): (PB, String, String) = both_ages_files("bad", false);
        let a: Api = Api::new(false, false).with_longshot_mod(Some(d.clone()));
        let mut seen: Vec<String> = Vec::new();
        let asks: [(&str, &str); 8] = [
            (r#"{"op":"move"}"#, "op must be make, delete or restore"),
            (r#"{"map":"--age","chest":"1"}"#, "not a map name"),
            (r#"{"map":"KakarikoVillage_Adult_Alternative","chest":"1"}"#, "KakarikoVillage_Adult_Alternative is built from KakarikoVillage_Adult, so make the chest gate on KakarikoVillage_Adult"),
            (r#"{"op":"delete","ids":[3]}"#, "ids must be a list of gate ids"),
            (r#"{"op":"delete","ids":[]}"#, "ids must be a list of gate ids"),
            (r#"{"op":"restore","gates":[{"id":"extra/gate_41","index":-1,"text":"{}"}],"placements":[]}"#, "gates must be the list of id, index and text the delete answered"),
            (r#"{"op":"restore","gates":[],"placements":[]}"#, "gates must name at least one gate"),
            (r#"{"op":"restore","gates":[{"id":"extra/gate_99","index":0,"text":"[]"}],"placements":[],"gates_version":"x","placements_version":"y"}"#, "the text of gate extra/gate_99 is not its record"),
        ];
        for (body, want) in asks {
            let (st, j): (u16, Json) = post(&a, ROUTE, body);
            let msg: &str = j.get("error").and_then(Json::as_str).unwrap_or("");
            if st != 400 || !msg.contains(want) {
                seen.push(format!("{body}: {st} {msg}"));
            }
        }
        let after: (String, String) = both_files(&d);
        let _ = fs::remove_dir_all(&d);
        assert!(seen.is_empty(), "{seen:#?}");
        assert!(after.0 == gt && after.1 == pt);
    }

    const DUNGEONS: [&str; 12] = ["InsideTheDekuTree", "DodongoCavern", "InsideJabuJabuBelly", "ForestTemple", "FireTemple", "WaterTemple", "ShadowTemple", "SpiritTemple", "BottomOfTheWell", "IceCavern", "GerudoTrainingGround", "InsideGanonCastle"];

    #[test]
    fn bug_a_dungeon_chest_gate_s_guard_is_saved_with_the_room_it_stands_in_and_refused_in_the_next_room() {
        let Some((a, d, gt, pt)) = opened("rooms") else {
            println!("skipped: set OOTRR_ROMFS");
            return;
        };
        let room = |c: &Json| c.get("room").and_then(Json::as_i64);
        let mut pick: Option<(&str, Json, Json)> = None;
        for m in DUNGEONS {
            let cs: Vec<Json> = get(&a, "/api/silver/targets", &[("map", m)]).get("chests").and_then(Json::as_arr).map(<[Json]>::to_vec).unwrap_or_default();
            let Some(c) = cs.iter().find(|c| c.get("why") == Some(&Json::Null) && room(c).is_some()) else {
                continue;
            };
            if let Some(n) = cs.iter().find(|n| room(n).is_some() && room(n) != room(c)) {
                pick = Some((m, c.clone(), n.clone()));
                break;
            }
        }
        let (m, c, n): (&str, Json, Json) = pick.expect("no dungeon has a chest that can take a gate beside a chest in another room");
        let h: &str = c.get("hash").and_then(Json::as_str).unwrap();
        println!("{m}: chest {h} in room {:?}, the next room's spot {} in room {:?}", room(&c), n.get("pos").unwrap(), room(&n));
        let body = |at: &Json| format!(r#"{{"map":"{m}","chest":"{h}","name":"the test chest","guard":{{"kind":"Enemy_Stalfos","pos":{}}},"gates_version":"{}","placements_version":"{}"}}"#, at.get("pos").unwrap(), vt(&gt), vt(&pt));
        let (st, j): (u16, Json) = post(&a, ROUTE, &body(&n));
        println!("ASK next room\nANSWER {st} {j}");
        let same: bool = both_files(&d) == (gt.clone(), pt.clone());
        let (st2, j2): (u16, Json) = post(&a, ROUTE, &body(&c));
        println!("ASK chest's room\nANSWER {st2} {j2}");
        let (_, p1): (String, String) = both_files(&d);
        let _ = fs::remove_dir_all(&d);
        assert_eq!(st, 422, "{j}");
        assert!(j.get("error").and_then(Json::as_str).unwrap_or("").contains("other_room"), "{j}");
        assert!(same, "a refused make wrote a file");
        assert_eq!(st2, 200, "{j2}");
        let pid: String = ids(&j2, "placements")[0].clone();
        let guard: Json = json::parse(&p1).unwrap().as_arr().unwrap().iter().find(|p| p.get("id").and_then(Json::as_str) == Some(pid.as_str())).cloned().unwrap();
        assert_eq!(guard.get("room").and_then(Json::as_i64), room(&c), "{guard}");
    }

    #[test]
    fn feat_a_chest_gate_guard_is_refused_as_a_hand_placed_enemy_is_when_its_kind_is_not_placeable_or_the_map_holds_too_many_kinds() {
        let Some((a, d, gt, pt)) = opened("placeable") else {
            println!("skipped: set OOTRR_ROMFS");
            return;
        };
        let (c, ca): ([f64; 3], [f64; 3]) = (chest_at(&a, "ZoraRiver_Child", ZR).0, chest_at(&a, "ZoraRiver_Adult", ZR).0);
        let mut wrong: Vec<String> = Vec::new();
        let mut ask = |body: String, want_st: u16, want: &str, files: (String, String)| {
            let (st, j): (u16, Json) = post(&a, ROUTE, &body);
            println!("ASK {ROUTE} {body}\nANSWER {st} {j}");
            let msg: &str = j.get("error").and_then(Json::as_str).unwrap_or("");
            let same: bool = both_files(&d) == files;
            if st != want_st || !msg.contains(want) || !same {
                wrong.push(format!("{want}: {st} {msg}, files unchanged {same}"));
            }
        };
        ask(make_body("ZoraRiver_Child", ZR, (&gt, &pt), c, Some(ca)).replace("Enemy_Stalfos", "Enemy_Anubis"), 400, "Enemy_Anubis is not marked placeable", (gt.clone(), pt.clone()));
        let mut rows: Json = json::parse(&pt).unwrap();
        if let Json::Arr(v) = &mut rows {
            for i in 0..crate::crowd::MAX_KINDS {
                v.push(json::parse(&format!(r#"{{"id":"t/{i}","map":"ZoraRiver","age":"child","kind":"K{i}"}}"#)).unwrap());
            }
        }
        let full: String = crate::gate_check::tests::laid(&rows);
        fs::write(crate::placements::path(&d), &full).unwrap();
        ask(make_body("ZoraRiver_Child", ZR, (&gt, &full), c, Some(ca)), 409, "ZoraRiver (child) already holds 999 kinds", (gt.clone(), full.clone()));
        let _ = fs::remove_dir_all(&d);
        assert!(wrong.is_empty(), "makes not refused as a hand-placed enemy is: {wrong:#?}");
    }

    #[test]
    fn feat_a_failed_second_write_puts_the_first_file_back_byte_for_byte() {
        let Some((a, d, gt, pt)) = opened("half") else {
            println!("skipped: set OOTRR_ROMFS");
            return;
        };
        let (c, ca): ([f64; 3], [f64; 3]) = (chest_at(&a, "ZoraRiver_Child", ZR).0, chest_at(&a, "ZoraRiver_Adult", ZR).0);
        fs::create_dir_all(path(&d).with_extension("json.tmp")).unwrap();
        let (st, j): (u16, Json) = post(&a, ROUTE, &make_body("ZoraRiver_Child", ZR, (&gt, &pt), c, Some(ca)));
        println!("ANSWER {st} {j}");
        let after: (String, String) = both_files(&d);
        let _ = fs::remove_dir_all(&d);
        assert_eq!(st, 500, "{j}");
        assert!(j.get("error").and_then(Json::as_str).unwrap_or("").contains("put back as it was"), "{j}");
        assert!(after.0 == gt && after.1 == pt, "a failed second write left a file changed");
    }

    #[test]
    fn feat_a_chest_gate_is_listed_on_its_target_s_map_only() {
        let ch: Json = json::parse(r#"{"map":"ZoraRiver","target":{"kind":"chest","map":"ZoraRiver_Adult"}}"#).unwrap();
        assert!(matches_map("extra/gate_43", &ch, "ZoraRiver_Adult"));
        assert!(!matches_map("extra/gate_43", &ch, "ZoraRiver_Child"));
        assert_eq!(map_mismatch_owner("extra/gate_43", &ch, "ZoraRiver_Child"), "ZoraRiver_Adult");
    }

    #[test]
    fn overworld_child_and_adult_gates_match_by_prefix_and_barrier_map() {
        let kf_child: Json = json::parse(r#"{"map":"KokiriForest"}"#).unwrap();
        let kf_barrier: Json = json::parse(r#"{"map":"KokiriForest","barrier":{"map":"KokiriForest_Child"}}"#).unwrap();
        let wt: Json = json::parse(r#"{"map":"WaterTemple"}"#).unwrap();
        assert!(matches_map("KokiriForest_Child/hole_1", &kf_child, "KokiriForest_Child"));
        assert!(!matches_map("KokiriForest_Child/hole_1", &kf_child, "KokiriForest_Adult"));
        assert!(matches_map("KokiriForest_Child/hole_1", &kf_child, "KokiriForest"));
        assert!(matches_map("extra/gate_06", &kf_barrier, "KokiriForest_Child"));
        assert!(!matches_map("extra/gate_06", &kf_barrier, "KokiriForest_Adult"));
        assert!(!matches_map("WaterTemple/g", &wt, "KokiriForest_Child"));
        assert_eq!(map_mismatch_owner("KokiriForest_Adult/hole_bad", &kf_child, "KokiriForest_Child"), "KokiriForest_Adult");
        assert_eq!(map_mismatch_owner("extra/gate_06", &kf_barrier, "KokiriForest_Adult"), "KokiriForest_Child");
        assert_eq!(map_mismatch_owner("WaterTemple/g", &wt, "KokiriForest_Child"), "WaterTemple");
    }
}
