use std::fs;
use std::path::Path as P;

use ootrr_core::difficulty::gates::{INSET, is_clear, zone_room};
use ootrr_core::json::{self as js, Json};
use ootrr_web::error::{Fail, Hr};

fn read(mk: &P, f: &str) -> Hr<Json> {
    let text: String = fs::read_to_string(mk.join("data").join(f)).map_err(|e| Fail::new(500, &format!("data/{f}: {e}")))?;
    Ok(js::parse(&text)?)
}

fn f3(j: Option<&Json>) -> Option<[f32; 3]> {
    let a: &[Json] = j?.as_arr()?;
    if a.len() != 3 {
        return None;
    }
    Some([a[0].as_f64()? as f32, a[1].as_f64()? as f32, a[2].as_f64()? as f32])
}

fn walls(b: &Json) -> Option<Vec<([f32; 3], [f32; 3])>> {
    b.get("walls")?.as_arr()?.iter().map(|w| Some((f3(w.as_arr()?.first())?, f3(w.as_arr()?.get(1))?))).collect()
}

fn guard(mk: &P, id: &str) -> Hr<Option<(String, [f32; 3])>> {
    let all: Json = read(mk, "enemy_placements.json")?;
    let rows: &[Json] = all.as_arr().ok_or_else(|| Fail::new(500, "enemy_placements.json is not a list"))?;
    let mut found: Vec<(String, [f32; 3])> = rows
        .iter()
        .filter(|r| r.get("gate").and_then(Json::as_str) == Some(id))
        .filter_map(|r| Some((r.get("id")?.as_str()?.to_string(), f3(r.get("pos"))?)))
        .collect();
    found.sort_by(|x, y| x.0.cmp(&y.0));
    Ok(found.into_iter().next())
}

fn n(v: f32) -> Json {
    Json::Num((f64::from(v) * 1000.0).round() / 1000.0)
}

pub fn nums<const K: usize>(s: &str, what: &str) -> Hr<[f32; K]> {
    let v: Vec<f32> = s.split(',').map(|x| x.trim().parse::<f32>()).collect::<Result<Vec<f32>, _>>().map_err(|_| Fail::bad(&format!("{what} is not {K} numbers")))?;
    let out: [f32; K] = v.try_into().map_err(|_| Fail::bad(&format!("{what} is not {K} numbers")))?;
    if out.iter().any(|x| !x.is_finite()) {
        return Err(Fail::bad(&format!("{what} is not {K} numbers")));
    }
    Ok(out)
}

pub fn check(mk: &P, id: &str, c: [f32; 2], h: [f32; 2], yaw: f32) -> Hr<Json> {
    let all: Json = read(mk, "gates.json")?;
    let rec: &Json = all.get(id).ok_or_else(|| Fail::new(404, &format!("no gate {id}")))?;
    let b: &Json = rec.get("barrier").ok_or_else(|| Fail::new(422, &format!("gate {id} has no barrier")))?;
    let ws: Vec<([f32; 3], [f32; 3])> = walls(b).ok_or_else(|| Fail::new(422, &format!("gate {id} has a wall that is not two points")))?;
    let base: Json = Json::obj().with("id", id.into()).with("inset", n(INSET));
    let Some((gid, spot)) = guard(mk, id)? else {
        return Ok(base.with("level", "warn".into()).with("guard", Json::Null).with("walls", Json::Arr(Vec::new())).with("text", "This gate has no guard yet, so its guard side is unknown.".into()));
    };
    let mut rows: Vec<Json> = Vec::new();
    let mut bad: Vec<String> = Vec::new();
    for (i, (a, e)) in ws.iter().enumerate() {
        let r: f32 = zone_room(*a, *e, spot, c, h, yaw);
        let (near, across): (bool, bool) = (!is_clear(r), r < 0.0);
        if across {
            bad.push(format!("the zone crosses wall {} by {:.1}", i + 1, -r));
        } else if near {
            bad.push(format!("the zone is {r:.1} from wall {} (keep {INSET})", i + 1));
        }
        rows.push(Json::obj().with("wall", ((i + 1) as i64).into()).with("room", n(r)).with("near", near.into()).with("across", across.into()));
    }
    let level: &str = if bad.is_empty() { "ok" } else { "warn" };
    let text: String = if bad.is_empty() { format!("Clear of every wall by at least {INSET}.") } else { format!("It could fire from the wrong side: {}.", bad.join("; ")) };
    Ok(base.with("level", level.into()).with("guard", Json::obj().with("id", gid.as_str().into()).with("pos", Json::Arr(spot.iter().map(|v| n(*v)).collect()))).with("walls", Json::Arr(rows)).with("text", text.into()))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;

    const GATES: &str = r#"{"extra/gate_01":{"barrier":{"map":"M_Child","walls":[[[0.0,5.0,0.0],[10.0,5.0,0.0]]],"zone":{"center":[5.0,5.0,10.0],"half":[2.0,2.0],"height":8.0,"yaw":0.0}}},"extra/gate_02":{"barrier":{"map":"M_Child","walls":[[[0.0,5.0,0.0],[10.0,5.0,0.0]]]}},"extra/gate_03":{"barrier":{"walls":[[[0.0,5.0,0.0]]]}}}"#;
    const PLACES: &str = r#"[{"id":"extra/gate/01/1","gate":"extra/gate_01","pos":[50.0,5.0,-50.0]},{"id":"extra/gate/01/0","gate":"extra/gate_01","pos":[5.0,5.0,6.0]},{"id":"z","pos":[0.0,0.0,0.0]}]"#;

    fn dir(n: &str) -> PB {
        let d: PB = std::env::temp_dir().join(format!("ootrr-zone-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("data")).unwrap();
        fs::write(d.join("data").join("gates.json"), GATES).unwrap();
        fs::write(d.join("data").join("enemy_placements.json"), PLACES).unwrap();
        d
    }

    fn level(j: &Json) -> &str {
        j.get("level").and_then(Json::as_str).unwrap()
    }

    #[test]
    fn a_zone_warns_within_the_randomizers_inset_of_a_wall_or_across_it_on_the_first_guards_side() {
        let d: PB = dir("rule");
        let ok: Json = check(&d, "extra/gate_01", [5.0, 10.0], [2.0, 2.0], 0.0).unwrap();
        assert_eq!(level(&ok), "ok");
        assert_eq!(ok.get("guard").and_then(|g| g.get("id")).and_then(Json::as_str), Some("extra/gate/01/0"));
        let room: f64 = ok.get("walls").and_then(Json::as_arr).unwrap()[0].get("room").and_then(Json::as_f64).unwrap();
        assert!((room - 8.0).abs() < 1e-6);
        let edge: Json = check(&d, "extra/gate_01", [5.0, 5.5], [2.0, 2.0], 0.0).unwrap();
        assert_eq!(level(&edge), "ok");
        let near: Json = check(&d, "extra/gate_01", [5.0, 5.4], [2.0, 2.0], 0.0).unwrap();
        assert_eq!(level(&near), "warn");
        let w: &Json = &near.get("walls").and_then(Json::as_arr).unwrap()[0];
        assert_eq!((w.get("near").and_then(Json::as_bool), w.get("across").and_then(Json::as_bool)), (Some(true), Some(false)));
        let across: Json = check(&d, "extra/gate_01", [5.0, -4.0], [2.0, 2.0], 0.0).unwrap();
        assert_eq!(level(&across), "warn");
        assert_eq!(across.get("walls").and_then(Json::as_arr).unwrap()[0].get("across").and_then(Json::as_bool), Some(true));
        assert!(across.get("text").and_then(Json::as_str).unwrap().contains("crosses wall 1"));
        let flat: Json = check(&d, "extra/gate_01", [5.0, 6.0], [4.0, 0.5], 0.0).unwrap();
        let turned: Json = check(&d, "extra/gate_01", [5.0, 6.0], [4.0, 0.5], std::f32::consts::FRAC_PI_2).unwrap();
        assert_eq!((level(&flat), level(&turned)), ("ok", "warn"));
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn an_unknown_gate_a_broken_wall_and_a_gate_with_no_guard_are_told_apart() {
        let d: PB = dir("bad");
        assert_eq!(check(&d, "extra/gate_09", [0.0, 0.0], [1.0, 1.0], 0.0).unwrap_err().status, 404);
        assert_eq!(check(&d, "extra/gate_03", [0.0, 0.0], [1.0, 1.0], 0.0).unwrap_err().status, 422);
        let none: Json = check(&d, "extra/gate_02", [5.0, 10.0], [1.0, 1.0], 0.0).unwrap();
        assert_eq!(level(&none), "warn");
        assert!(none.get("guard").is_some_and(|g| *g == Json::Null));
        assert_eq!(nums::<2>("1, -2.5", "half").unwrap(), [1.0, -2.5]);
        assert!(nums::<2>("1", "half").is_err() && nums::<2>("1,x", "half").is_err() && nums::<1>("NaN", "yaw").is_err());
        fs::remove_dir_all(&d).unwrap();
    }
}
