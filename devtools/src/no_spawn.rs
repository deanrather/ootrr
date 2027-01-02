use std::fs;
use std::io::ErrorKind;
use std::path::{Path as P, PathBuf as PB};

use ootrr_core::enemy_rando::data::Age;
use ootrr_core::json::{self as jn, Json};
use ootrr_web::body;
use ootrr_web::error::{Fail, Hr};

use crate::hazards::{format_json, next_id, save_atomic};
use crate::place::{age_of, base_of};
use crate::records::hash;
use crate::warp;

const FILE: &str = "no_spawn_zones.json";
const AGES: [&str; 3] = ["child", "adult", "both"];

#[derive(Clone, Debug, PartialEq)]
pub struct Zone {
    pub id: String,
    map: String,
    age: String,
    center: [f64; 3],
    half_extents: [f64; 3],
    yaw: f64,
    reason: String,
}

fn word(j: &Json, k: &str) -> Result<String, String> {
    j.get(k).and_then(Json::as_str).map(str::to_string).ok_or_else(|| format!("{k} must be a string"))
}

fn three(j: &Json, k: &str) -> Result<[f64; 3], String> {
    let v: Option<Vec<f64>> = j.get(k).and_then(Json::as_arr).map(|a| a.iter().filter_map(Json::as_f64).filter(|n| n.is_finite()).collect());
    v.and_then(|v| <[f64; 3]>::try_from(v).ok()).ok_or_else(|| format!("{k} must be three numbers"))
}

impl Zone {
    fn read(j: &Json) -> Result<Zone, String> {
        let yaw: f64 = match j.get("yaw") {
            None => 0.0,
            Some(y) => y.as_f64().filter(|n| n.is_finite()).ok_or("yaw must be a number")?,
        };
        let z: Zone = Zone { id: word(j, "id")?, map: word(j, "map")?, age: word(j, "age")?, center: three(j, "center")?, half_extents: three(j, "half_extents")?, yaw, reason: word(j, "reason")? };
        if z.id.is_empty() {
            return Err("id must not be empty".to_string());
        }
        if !warp::plain_name(&z.map) {
            return Err(format!("invalid map name: {}", z.map));
        }
        if !AGES.contains(&z.age.as_str()) {
            return Err(format!("age must be child, adult or both, not {}", z.age));
        }
        if z.half_extents.iter().any(|h| *h <= 0.0) {
            return Err("half_extents must all be over 0".to_string());
        }
        Ok(z)
    }

    fn json(&self) -> Json {
        let nums = |v: [f64; 3]| Json::Arr(v.into_iter().map(Json::Num).collect());
        Json::obj()
            .with("id", self.id.as_str().into())
            .with("map", self.map.as_str().into())
            .with("age", self.age.as_str().into())
            .with("center", nums(self.center))
            .with("half_extents", nums(self.half_extents))
            .with("yaw", Json::Num(self.yaw))
            .with("reason", self.reason.as_str().into())
    }

    pub fn matches(&self, map: &str, age: Age) -> bool {
        let years: bool = match self.age.as_str() {
            "both" => true,
            "adult" => age != Age::Child,
            _ => age != Age::Adult,
        };
        years && base_of(&self.map) == base_of(map)
    }

    pub fn contains(&self, p: [f64; 3]) -> bool {
        let d: [f64; 3] = [p[0] - self.center[0], p[1] - self.center[1], p[2] - self.center[2]];
        let (s, c): (f64, f64) = self.yaw.sin_cos();
        let local: [f64; 3] = [d[0] * c - d[2] * s, d[1], d[0] * s + d[2] * c];
        local.iter().zip(&self.half_extents).all(|(v, h)| v.abs() <= *h)
    }
}

fn read_doc(p: &P) -> Hr<(String, Vec<Zone>)> {
    let text: String = match fs::read_to_string(p) {
        Ok(t) => t,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok((String::new(), Vec::new())),
        Err(e) => return Err(Fail::new(409, &format!("the no-spawn file {} cannot be read: {e}", p.display()))),
    };
    let bad = |m: &str| Fail::new(422, &format!("the no-spawn file is not valid: {m}"));
    let root: Json = jn::parse(&text).map_err(|e| bad(&e.to_string()))?;
    if root.get("version").and_then(Json::as_i64) != Some(1) {
        return Err(bad("its version is not 1"));
    }
    let list: &[Json] = root.get("zones").and_then(Json::as_arr).ok_or_else(|| bad("it has no zones list"))?;
    let mut zones: Vec<Zone> = Vec::new();
    for (i, j) in list.iter().enumerate() {
        let z: Zone = Zone::read(j).map_err(|m| bad(&format!("zones[{i}]: {m}")))?;
        if zones.iter().any(|x| x.id == z.id) {
            return Err(bad(&format!("two zones have the id {}", z.id)));
        }
        zones.push(z);
    }
    Ok((text, zones))
}

pub fn load_dir(data: &P) -> Hr<Vec<Zone>> {
    Ok(read_doc(&path(data))?.1)
}

fn answer(text: &str, zones: &[Zone]) -> Json {
    Json::obj()
        .with("version", Json::Int(1))
        .with("rev", hash(text.as_bytes()).as_str().into())
        .with("zones", Json::Arr(zones.iter().map(Zone::json).collect()))
}

pub fn list(p: &P, map: Option<&str>) -> Hr<Json> {
    let (text, mut zones): (String, Vec<Zone>) = read_doc(p)?;
    zones.retain(|z| map.is_none_or(|m| base_of(&z.map) == base_of(m)));
    Ok(answer(&text, &zones))
}

fn made(rec: &Json) -> Hr<Zone> {
    let mut rec: Json = rec.clone();
    if let Some(m) = rec.get("map").and_then(Json::as_str).map(str::to_string) {
        if rec.get("age").is_none() {
            rec.put("age", age_of(&m).into());
        }
        rec.put("map", base_of(&m).into());
    }
    Zone::read(&rec).map_err(|m| Fail::bad(&m))
}

pub fn edit(p: &P, j: &Json) -> Hr<Json> {
    let op: &str = body::text(j, "op")?;
    let given: &str = body::text(j, "rev")?;
    let zone = || j.get("zone").filter(|z| z.as_obj().is_some()).ok_or_else(|| Fail::bad("zone must be an object"));
    let _g: std::sync::MutexGuard<'static, ()> = crate::data_lock::hold();
    let (text, mut zones): (String, Vec<Zone>) = read_doc(p)?;
    if given != hash(text.as_bytes()) {
        return Err(Fail::new(409, "no_spawn_zones.json changed on disk since you read it. Reload and try again."));
    }
    let place = |id: &str| zones.iter().position(|z| z.id == id).ok_or_else(|| Fail::new(404, &format!("no no-spawn zone has id {id}")));
    let id: String = match op {
        "add" => {
            let mut rec: Json = zone()?.clone();
            if rec.get("id").is_none() {
                let taken: Vec<Json> = zones.iter().map(Zone::json).collect();
                let map: &str = rec.get("map").and_then(Json::as_str).map_or("map", base_of);
                let id: String = next_id(&taken, &Json::obj().with("map", map.into()).with("kind", "no_spawn".into()));
                rec.put("id", id.as_str().into());
            }
            let z: Zone = made(&rec)?;
            if zones.iter().any(|x| x.id == z.id) {
                return Err(Fail::new(409, &format!("a no-spawn zone named {} already exists", z.id)));
            }
            let id: String = z.id.clone();
            zones.push(z);
            id
        }
        "update" => {
            let id: &str = body::text(j, "id")?;
            let at: usize = place(id)?;
            let mut rec: Json = zones[at].json();
            for (k, v) in zone()?.as_obj().unwrap_or(&[]) {
                rec.put(k, v.clone());
            }
            let z: Zone = made(&rec)?;
            if z.id != id {
                return Err(Fail::bad("an update cannot change id"));
            }
            zones[at] = z;
            id.to_string()
        }
        "delete" => {
            let id: &str = body::text(j, "id")?;
            let at: usize = place(id)?;
            zones.remove(at);
            id.to_string()
        }
        _ => return Err(Fail::bad("op must be add, update or delete")),
    };
    let doc: Json = Json::obj().with("version", Json::Int(1)).with("zones", Json::Arr(zones.iter().map(Zone::json).collect()));
    let mut out: String = String::new();
    format_json(&doc, 0, &mut out);
    out.push('\n');
    save_atomic(p, &out)?;
    let done: Json = answer(&out, &zones).with("ok", true.into());
    Ok(if op == "delete" { done } else { done.with("id", id.as_str().into()) })
}

pub fn path(data: &P) -> PB {
    data.join(FILE)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn zone(map: &str, age: &str, center: [f64; 3], half_extents: [f64; 3], yaw: f64) -> Zone {
        Zone { id: "z".to_string(), map: map.to_string(), age: age.to_string(), center, half_extents, yaw, reason: String::new() }
    }

    #[test]
    fn feat_no_spawn_zone_contains_respects_yaw_and_bounds() {
        let z: Zone = zone("DeathMountainTrail", "adult", [10.0, 5.0, 20.0], [6.0, 2.0, 1.0], 0.0);
        assert!(z.contains([16.0, 7.0, 21.0]));
        for out in [[16.1, 5.0, 20.0], [10.0, 7.1, 20.0], [10.0, 5.0, 21.1]] {
            assert!(!z.contains(out), "{out:?}");
        }
        let turned: Zone = Zone { yaw: std::f64::consts::FRAC_PI_4, ..z.clone() };
        assert!(turned.contains([13.0, 5.0, 17.0]), "local x points to -z as yaw grows, as the editor draws it");
        assert!(!turned.contains([13.0, 5.0, 23.0]) && !turned.contains([15.7, 5.0, 14.3]));
        assert!(z.matches("DeathMountainTrail_Adult", Age::Adult) && z.matches("DeathMountainTrail", Age::Both));
        assert!(!z.matches("DeathMountainTrail", Age::Child) && !z.matches("DeathMountainCrater", Age::Adult));
        let both: Zone = Zone { age: "both".to_string(), ..z };
        assert!([Age::Child, Age::Adult, Age::Both].iter().all(|a| both.matches("DeathMountainTrail", *a)));
    }

    #[test]
    fn feat_no_spawn_edit_add_update_delete_and_stale_rev() {
        let dir: PB = std::env::temp_dir().join(format!("ootrr-no-spawn-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let f: PB = path(&dir);
        let ask = |s: String| edit(&f, &jn::parse(&s).unwrap());
        let rev = |j: &Json| j.get("rev").and_then(Json::as_str).unwrap().to_string();
        assert!(load_dir(&dir).unwrap().is_empty(), "a missing file holds no zones");
        let r0: String = rev(&list(&f, None).unwrap());
        let add: &str = r#""zone":{"map":"DeathMountainTrail_Adult","center":[1,2,3],"half_extents":[12,15,12],"reason":"boulders"}"#;
        let one: Json = ask(format!(r#"{{"op":"add","rev":"{r0}",{add}}}"#)).unwrap();
        assert_eq!(one.get("ok"), Some(&Json::Bool(true)));
        let id: String = one.get("id").and_then(Json::as_str).unwrap().to_string();
        assert_eq!(id, "deathmountaintrail_no_spawn_01");
        let z: Zone = load_dir(&dir).unwrap().remove(0);
        assert_eq!((z.map.as_str(), z.age.as_str(), z.yaw), ("DeathMountainTrail", "adult", 0.0));
        assert_eq!(ask(format!(r#"{{"op":"delete","rev":"{r0}","id":"{id}"}}"#)).unwrap_err().status, 409);
        let two: Json = ask(format!(r#"{{"op":"add","rev":"{}",{add}}}"#, rev(&one))).unwrap();
        assert_ne!(two.get("id").and_then(Json::as_str), Some(id.as_str()));
        for bad in [r#"{"half_extents":[1,0,1]}"#, r#"{"age":"old"}"#, r#"{"center":[1,2]}"#, r#"{"map":"../x"}"#, r#"{"id":"other"}"#] {
            assert_eq!(ask(format!(r#"{{"op":"update","rev":"{}","id":"{id}","zone":{bad}}}"#, rev(&two))).unwrap_err().status, 400, "{bad}");
        }
        let moved: Json = ask(format!(r#"{{"op":"update","rev":"{}","id":"{id}","zone":{{"center":[4.5,5,6],"yaw":0.5}}}}"#, rev(&two))).unwrap();
        let z: Zone = load_dir(&dir).unwrap().remove(0);
        assert_eq!((z.center, z.yaw, z.half_extents, z.reason.as_str()), ([4.5, 5.0, 6.0], 0.5, [12.0, 15.0, 12.0], "boulders"));
        assert_eq!(ask(format!(r#"{{"op":"delete","rev":"{}","id":"nope"}}"#, rev(&moved))).unwrap_err().status, 404);
        let gone: Json = ask(format!(r#"{{"op":"delete","rev":"{}","id":"{id}"}}"#, rev(&moved))).unwrap();
        assert_eq!(gone.get("zones").and_then(Json::as_arr).map(<[Json]>::len), Some(1));
        let count = |m: &str| list(&f, Some(m)).unwrap().get("zones").and_then(Json::as_arr).map(<[Json]>::len);
        assert_eq!((count("DeathMountainTrail_Child"), count("HyruleField")), (Some(1), Some(0)));
        fs::remove_dir_all(&dir).unwrap();
    }
}
