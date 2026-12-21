use std::collections::BTreeSet as Set;
use std::sync::OnceLock as Once;

use crate::error::{Error as E, Res};
use crate::json::{self as js, Json as J};

pub const JSON: &str = include_str!("../../../../data/extra_hazards.json");
pub const FILE: &str = "data/extra_hazards.json";
pub const VERSION: i64 = 1;

#[derive(Clone, Debug, PartialEq)]
pub struct HazardData {
    pub version: i64,
    pub hazards: Vec<Hazard>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hazard {
    pub id: String,
    pub maps: Vec<String>,
    pub dir: Option<String>,
    pub room: Option<i32>,
    pub can_be_used: bool,
    pub cannot_be_used_reason: Option<String>,
    pub note: Option<String>,
    pub kind: HazardKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum HazardKind {
    GiantFireball { start: [f32; 3], end: [f32; 3], speed: f32, cooldown: f32 },
    SlidingSpike { start: [f32; 3], end: [f32; 3], speed: f32, reverse: bool },
    OrbitSpike { center: [f32; 3], radius_x: f32, radius_z: f32, yaw: f32, speed: f32, reverse: bool },
    FlameWall { pos: [f32; 3], yaw: f32 },
    SpinningBlade { pos: [f32; 3], speed: f32 },
    FireballStorm { area: [f32; 3], size: [f32; 3], manager: [f32; 3], volcano: [f32; 2], anchors: Vec<[f32; 3]>, slug: Option<[f32; 3]>, interval: f32, fall: f32 },
    RoamingVolvagia { center: [f32; 3], scale: f32, lift: f32 },
}

impl HazardKind {
    pub fn key(&self) -> &'static str {
        match self {
            HazardKind::GiantFireball { .. } => "giant_fireball",
            HazardKind::SlidingSpike { .. } => "sliding_spike",
            HazardKind::OrbitSpike { .. } => "orbit_spike",
            HazardKind::FlameWall { .. } => "flame_wall",
            HazardKind::SpinningBlade { .. } => "spinning_blade",
            HazardKind::FireballStorm { .. } => "fireball_storm",
            HazardKind::RoamingVolvagia { .. } => "roaming_volvagia",
        }
    }
}

impl Hazard {
    pub fn dir_of<'a>(&'a self, map: &'a str) -> &'a str {
        if let Some(d) = self.dir.as_deref() {
            return d;
        }
        map.strip_suffix("_Child").or_else(|| map.strip_suffix("_Adult")).unwrap_or(map)
    }

    pub fn banc_file(&self, map: &str, suffix: &str) -> String {
        format!("Banc/{}/{map}_{suffix}.bcett.byml.zs", self.dir_of(map))
    }
}

fn bad(ctx: &str, msg: &str) -> E {
    E::Msg(format!("{FILE}: {ctx}: {msg}"))
}

fn req<'a>(obj: &'a J, key: &str, ctx: &str) -> Res<&'a J> {
    obj.get(key).ok_or_else(|| bad(ctx, &format!("missing field {key}")))
}

fn req_str<'a>(obj: &'a J, key: &str, ctx: &str) -> Res<&'a str> {
    req(obj, key, ctx)?.as_str().ok_or_else(|| bad(ctx, &format!("field {key} is not a string")))
}

fn opt_str<'a>(obj: &'a J, key: &str, ctx: &str) -> Res<Option<&'a str>> {
    match obj.get(key) {
        None | Some(J::Null) => Ok(None),
        Some(v) => v.as_str().map(Some).ok_or_else(|| bad(ctx, &format!("field {key} is not a string or null"))),
    }
}

fn req_bool(obj: &J, key: &str, ctx: &str) -> Res<bool> {
    req(obj, key, ctx)?.as_bool().ok_or_else(|| bad(ctx, &format!("field {key} is not a boolean")))
}

fn opt_bool(obj: &J, key: &str, default: bool, ctx: &str) -> Res<bool> {
    match obj.get(key) {
        None => Ok(default),
        Some(v) => v.as_bool().ok_or_else(|| bad(ctx, &format!("field {key} is not a boolean"))),
    }
}

fn as_f32(v: &J, ctx: &str, key: &str) -> Res<f32> {
    let n: f64 = v.as_f64().ok_or_else(|| bad(ctx, &format!("field {key} is not a number")))?;
    if !n.is_finite() {
        return Err(bad(ctx, &format!("field {key} is not finite")));
    }
    Ok(n as f32)
}

fn req_f32(obj: &J, key: &str, ctx: &str) -> Res<f32> {
    as_f32(req(obj, key, ctx)?, ctx, key)
}

fn opt_f32(obj: &J, key: &str, default: f32, ctx: &str) -> Res<f32> {
    match obj.get(key) {
        None => Ok(default),
        Some(v) => as_f32(v, ctx, key),
    }
}

fn req_pos_f32(obj: &J, key: &str, ctx: &str) -> Res<f32> {
    let v: f32 = req_f32(obj, key, ctx)?;
    if v <= 0.0 {
        return Err(bad(ctx, &format!("field {key} must be > 0")));
    }
    Ok(v)
}

fn opt_pos_f32(obj: &J, key: &str, default: f32, ctx: &str) -> Res<f32> {
    let v: f32 = opt_f32(obj, key, default, ctx)?;
    if v <= 0.0 {
        return Err(bad(ctx, &format!("field {key} must be > 0")));
    }
    Ok(v)
}

fn parse_vec3(v: &J, ctx: &str, key: &str) -> Res<[f32; 3]> {
    let arr: &[J] = v.as_arr().ok_or_else(|| bad(ctx, &format!("field {key} is not an array")))?;
    if arr.len() != 3 {
        return Err(bad(ctx, &format!("field {key} must have 3 numbers")));
    }
    Ok([as_f32(&arr[0], ctx, key)?, as_f32(&arr[1], ctx, key)?, as_f32(&arr[2], ctx, key)?])
}

fn req_vec3(obj: &J, key: &str, ctx: &str) -> Res<[f32; 3]> {
    parse_vec3(req(obj, key, ctx)?, ctx, key)
}

fn req_vec2(obj: &J, key: &str, ctx: &str) -> Res<[f32; 2]> {
    let arr: &[J] = req(obj, key, ctx)?.as_arr().ok_or_else(|| bad(ctx, &format!("field {key} is not an array")))?;
    if arr.len() != 2 {
        return Err(bad(ctx, &format!("field {key} must have 2 numbers")));
    }
    Ok([as_f32(&arr[0], ctx, key)?, as_f32(&arr[1], ctx, key)?])
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn parse_maps(obj: &J, ctx: &str) -> Res<Vec<String>> {
    match (obj.get("map"), obj.get("maps")) {
        (Some(m), None) => {
            let s: &str = m.as_str().ok_or_else(|| bad(ctx, "field map is not a string"))?;
            if s.is_empty() {
                return Err(bad(ctx, "field map is empty"));
            }
            Ok(vec![s.to_string()])
        }
        (None, Some(ms)) => {
            let arr: &[J] = ms.as_arr().ok_or_else(|| bad(ctx, "field maps is not an array"))?;
            if arr.is_empty() {
                return Err(bad(ctx, "field maps is empty"));
            }
            let mut out: Vec<String> = Vec::with_capacity(arr.len());
            let mut seen: Set<&str> = Set::new();
            for item in arr {
                let s: &str = item.as_str().ok_or_else(|| bad(ctx, "field maps entry is not a string"))?;
                if s.is_empty() || !seen.insert(s) {
                    return Err(bad(ctx, "field maps has empty or duplicate entry"));
                }
                out.push(s.to_string());
            }
            Ok(out)
        }
        (Some(_), Some(_)) => Err(bad(ctx, "set either map or maps, not both")),
        (None, None) => Err(bad(ctx, "missing field map or maps")),
    }
}

fn parse_room(obj: &J, ctx: &str) -> Res<Option<i32>> {
    match obj.get("room") {
        None | Some(J::Null) => Ok(None),
        Some(v) => {
            let n: i64 = v.as_i64().ok_or_else(|| bad(ctx, "field room is not an integer or null"))?;
            let r: i32 = i32::try_from(n).map_err(|_| bad(ctx, "field room out of i32 range"))?;
            Ok(Some(r))
        }
    }
}

fn parse_kind(obj: &J, ctx: &str) -> Res<HazardKind> {
    match req_str(obj, "kind", ctx)? {
        "giant_fireball" => {
            let start: [f32; 3] = req_vec3(obj, "start", ctx)?;
            let end: [f32; 3] = req_vec3(obj, "end", ctx)?;
            let dist: f32 = (end[0] - start[0]).hypot(end[2] - start[2]);
            if dist < 0.5 {
                return Err(bad(ctx, "giant_fireball start and end must be at least 0.5m apart"));
            }
            Ok(HazardKind::GiantFireball { start, end, speed: opt_pos_f32(obj, "speed", 7.0, ctx)?, cooldown: opt_pos_f32(obj, "cooldown", 90.0, ctx)? })
        }
        "sliding_spike" => {
            let start: [f32; 3] = req_vec3(obj, "start", ctx)?;
            let end: [f32; 3] = req_vec3(obj, "end", ctx)?;
            let dist: f32 = (end[0] - start[0]).hypot(end[2] - start[2]);
            if dist < 0.5 {
                return Err(bad(ctx, "sliding_spike start and end must be at least 0.5m apart"));
            }
            Ok(HazardKind::SlidingSpike { start, end, speed: opt_pos_f32(obj, "speed", 6.0, ctx)?, reverse: opt_bool(obj, "reverse", false, ctx)? })
        }
        "orbit_spike" => Ok(HazardKind::OrbitSpike {
            center: req_vec3(obj, "center", ctx)?,
            radius_x: req_pos_f32(obj, "radius_x", ctx)?,
            radius_z: req_pos_f32(obj, "radius_z", ctx)?,
            yaw: opt_f32(obj, "yaw", 0.0, ctx)?,
            speed: opt_pos_f32(obj, "speed", 6.0, ctx)?,
            reverse: opt_bool(obj, "reverse", true, ctx)?,
        }),
        "flame_wall" => Ok(HazardKind::FlameWall { pos: req_vec3(obj, "pos", ctx)?, yaw: opt_f32(obj, "yaw", 0.0, ctx)? }),
        "spinning_blade" => Ok(HazardKind::SpinningBlade { pos: req_vec3(obj, "pos", ctx)?, speed: opt_pos_f32(obj, "speed", 55.0, ctx)? }),
        "fireball_storm" => {
            let raw_anchors: &[J] = req(obj, "anchors", ctx)?.as_arr().ok_or_else(|| bad(ctx, "field anchors is not an array"))?;
            if raw_anchors.is_empty() {
                return Err(bad(ctx, "field anchors must not be empty"));
            }
            let mut anchors: Vec<[f32; 3]> = Vec::with_capacity(raw_anchors.len());
            for a in raw_anchors {
                anchors.push(parse_vec3(a, ctx, "anchors")?);
            }
            let slug: Option<[f32; 3]> = match obj.get("slug") {
                None | Some(J::Null) => None,
                Some(v) => Some(parse_vec3(v, ctx, "slug")?),
            };
            Ok(HazardKind::FireballStorm {
                area: req_vec3(obj, "area", ctx)?,
                size: req_vec3(obj, "size", ctx)?,
                manager: req_vec3(obj, "manager", ctx)?,
                volcano: req_vec2(obj, "volcano", ctx)?,
                anchors,
                slug,
                interval: opt_pos_f32(obj, "interval", 45.0, ctx)?,
                fall: opt_pos_f32(obj, "fall", 3.5, ctx)?,
            })
        }
        "roaming_volvagia" => Ok(HazardKind::RoamingVolvagia { center: req_vec3(obj, "center", ctx)?, scale: opt_pos_f32(obj, "scale", 1.0, ctx)?, lift: opt_f32(obj, "lift", 0.0, ctx)? }),
        other => Err(bad(ctx, &format!("unknown hazard kind {other}"))),
    }
}

pub fn parse(src: &str) -> Res<HazardData> {
    let root: J = js::parse(src).map_err(|e| E::Msg(format!("{FILE}: {e}")))?;
    let version: i64 = req(&root, "version", "root")?.as_i64().ok_or_else(|| bad("root", "field version is not an integer"))?;
    if version != VERSION {
        return Err(bad("root", &format!("unsupported version {version}, expected {VERSION}")));
    }
    let arr: &[J] = req(&root, "hazards", "root")?.as_arr().ok_or_else(|| bad("root", "field hazards is not an array"))?;
    let mut hazards: Vec<Hazard> = Vec::with_capacity(arr.len());
    let mut ids: Set<String> = Set::new();
    let mut volvagia_maps: Set<String> = Set::new();
    for (i, item) in arr.iter().enumerate() {
        let fallback: String = format!("hazards[{i}]");
        let id: String = req_str(item, "id", &fallback)?.to_string();
        if !valid_id(&id) {
            return Err(bad(&id, "id must match ^[a-z0-9_]+$"));
        }
        if !ids.insert(id.clone()) {
            return Err(bad(&id, "duplicate hazard id"));
        }
        let maps: Vec<String> = parse_maps(item, &id)?;
        let dir: Option<String> = opt_str(item, "dir", &id)?.map(|s| s.to_string());
        if dir.as_deref() == Some("") {
            return Err(bad(&id, "field dir must not be empty"));
        }
        let room: Option<i32> = parse_room(item, &id)?;
        let can_be_used: bool = req_bool(item, "can_be_used", &id)?;
        let cannot_be_used_reason: Option<String> = match item.get("cannot_be_used_reason") {
            None => return Err(bad(&id, "missing field cannot_be_used_reason")),
            Some(J::Null) => None,
            Some(v) => Some(v.as_str().ok_or_else(|| bad(&id, "field cannot_be_used_reason is not a string or null"))?.to_string()),
        };
        if can_be_used && cannot_be_used_reason.is_some() {
            return Err(bad(&id, "can_be_used is true so cannot_be_used_reason must be null"));
        }
        if !can_be_used && cannot_be_used_reason.as_deref().is_none_or(|s| s.trim().is_empty()) {
            return Err(bad(&id, "can_be_used is false so cannot_be_used_reason must be a non-empty string"));
        }
        let note: Option<String> = opt_str(item, "note", &id)?.map(|s| s.to_string());
        let kind: HazardKind = parse_kind(item, &id)?;
        if matches!(kind, HazardKind::RoamingVolvagia { .. }) {
            for m in &maps {
                if !volvagia_maps.insert(m.clone()) {
                    return Err(bad(&id, &format!("at most one roaming_volvagia per map ({m})")));
                }
            }
        }
        hazards.push(Hazard { id, maps, dir, room, can_be_used, cannot_be_used_reason, note, kind });
    }
    Ok(HazardData { version, hazards })
}

pub fn data() -> Res<&'static HazardData> {
    static CELL: Once<Res<HazardData>> = Once::new();
    match CELL.get_or_init(|| parse(JSON)) {
        Ok(d) => Ok(d),
        Err(e) => Err(E::Msg(e.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feat_extra_hazards_json_migrates_all_28_spots_and_matches_schema() {
        let d: &HazardData = data().unwrap();
        assert_eq!(d.version, 1);
        assert_eq!(d.hazards.len(), 28);
        assert!(d.hazards.iter().all(|h| h.can_be_used && h.cannot_be_used_reason.is_none()));
        let count = |k: &str| d.hazards.iter().filter(|h| h.kind.key() == k).count();
        assert_eq!(count("orbit_spike"), 8);
        assert_eq!(count("spinning_blade"), 2);
        assert_eq!(count("flame_wall"), 4);
        assert_eq!(count("giant_fireball"), 3);
        assert_eq!(count("fireball_storm"), 10);
        assert_eq!(count("roaming_volvagia"), 1);
        assert_eq!(count("sliding_spike"), 0);
        let schema: J = js::parse(include_str!("../../../../data/schemas/extra_hazards.schema.json")).unwrap();
        let kinds: &[J] = schema.get("$defs").and_then(|x| x.get("hazard")).and_then(|x| x.get("properties")).and_then(|x| x.get("kind")).and_then(|x| x.get("enum")).and_then(|x| x.as_arr()).unwrap();
        assert_eq!(kinds.len(), 7);
    }

    #[test]
    fn feat_extra_hazards_rejects_bad_readiness_tuples_duplicates_and_two_volvagias() {
        let true_with_reason: &str = r#"{"version":1,"hazards":[{"id":"a","kind":"flame_wall","map":"FireTemple","can_be_used":true,"cannot_be_used_reason":"nope","pos":[0,0,0]}]}"#;
        assert!(parse(true_with_reason).unwrap_err().to_string().contains("must be null"));
        let false_with_null: &str = r#"{"version":1,"hazards":[{"id":"a","kind":"flame_wall","map":"FireTemple","can_be_used":false,"cannot_be_used_reason":null,"pos":[0,0,0]}]}"#;
        assert!(parse(false_with_null).unwrap_err().to_string().contains("non-empty string"));
        let false_with_empty: &str = r#"{"version":1,"hazards":[{"id":"a","kind":"flame_wall","map":"FireTemple","can_be_used":false,"cannot_be_used_reason":"  ","pos":[0,0,0]}]}"#;
        assert!(parse(false_with_empty).unwrap_err().to_string().contains("non-empty string"));
        let dup_id: &str = r#"{"version":1,"hazards":[{"id":"a","kind":"flame_wall","map":"FireTemple","can_be_used":true,"cannot_be_used_reason":null,"pos":[0,0,0]},{"id":"a","kind":"flame_wall","map":"FireTemple","can_be_used":true,"cannot_be_used_reason":null,"pos":[1,0,0]}]}"#;
        assert!(parse(dup_id).unwrap_err().to_string().contains("duplicate hazard id"));
        let two_volvagia: &str = r#"{"version":1,"hazards":[{"id":"v1","kind":"roaming_volvagia","map":"HyruleField_Adult","can_be_used":true,"cannot_be_used_reason":null,"center":[0,0,0]},{"id":"v2","kind":"roaming_volvagia","map":"HyruleField_Adult","can_be_used":true,"cannot_be_used_reason":null,"center":[10,0,0]}]}"#;
        assert!(parse(two_volvagia).unwrap_err().to_string().contains("at most one roaming_volvagia"));
        let valid_draft: &str = r#"{"version":1,"hazards":[{"id":"d1","kind":"sliding_spike","map":"SpiritTemple","room":0,"can_be_used":false,"cannot_be_used_reason":"untested draft","start":[0,0,0],"end":[4,0,0]}]}"#;
        let parsed: HazardData = parse(valid_draft).unwrap();
        assert_eq!(parsed.hazards.len(), 1);
        assert!(!parsed.hazards[0].can_be_used);
        assert_eq!(parsed.hazards[0].cannot_be_used_reason.as_deref(), Some("untested draft"));
    }
}
