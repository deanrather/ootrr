use std::collections::{BTreeMap as BM, BTreeSet as BS};
use std::fs;
use std::path::{Path as P, PathBuf as PB};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration as Dur;

use ootrr_core::difficulty::darkness::{
    self, AreaConfig, BGM_AUTO, Config, DefaultConfig, FACTOR_KEYS, MAX_DEAD_HANDS, Tier,
};
use ootrr_core::json::{self, Json};
use ootrr_web::body;
use ootrr_web::error::{Fail, Hr};

use crate::data_lock;
use crate::gs;
use crate::recolor;
use crate::warp;

pub const FILE: &str = "darkness_config.json";
pub const MIN_FACTOR: f64 = 0.0;
pub const MAX_FACTOR: f64 = 16.0;
pub const MIN_INTENSITY: f64 = 0.0;
pub const MAX_INTENSITY: f64 = 10000.0;
pub const MIN_RADIUS: f64 = 0.001;
pub const MAX_RADIUS: f64 = 1000.0;
pub const MIN_LIGHT_FACTOR: f64 = 0.0;
pub const MAX_LIGHT_FACTOR: f64 = 64.0;
pub const MIN_COLOR: f64 = 0.0;
pub const MAX_COLOR: f64 = 16.0;
pub const MAX_RIG_LEN: usize = 64;
pub const GROUP_KEYS: [&str; 3] = ["all", "sky", "vfogemission"];
pub const LIVE_FACTOR_KEYS: [&str; 18] = [
    "bgdif",
    "skysun",
    "hemi",
    "ambient",
    "skybounce",
    "skyadhoc",
    "fogcolor",
    "vfogmainlight",
    "vfog1emission",
    "vfog2emission",
    "vfog1emissioncolor",
    "vfog2emissioncolor",
    "vfog1mie",
    "vfog2mie",
    "vfog1near",
    "vfog2near",
    "vfog1far",
    "vfog2far",
];
const EMBEDDED_CONFIG: &str = include_str!("../../data/darkness_config.json");
const LIVE_TIMEOUT: Dur = Dur::from_secs(10);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn is_valid_factor_key(name: &str) -> bool {
    FACTOR_KEYS.contains(&name)
}

pub fn is_valid_live_key(name: &str) -> bool {
    LIVE_FACTOR_KEYS.contains(&name) || GROUP_KEYS.contains(&name)
}

pub fn format_factor(v: f64) -> String {
    let clean: f64 = if v == 0.0 { 0.0 } else { v };
    format!("{clean}")
}

pub fn parse_factor(v: &Json, label: &str) -> Hr<f64> {
    parse_range(v, label, MIN_FACTOR, MAX_FACTOR)
}

fn parse_range(v: &Json, label: &str, min: f64, max: f64) -> Hr<f64> {
    let n: f64 = v
        .as_f64()
        .filter(|x| x.is_finite())
        .ok_or_else(|| Fail::bad(&format!("{label} must be a finite number")))?;
    if !(min..=max).contains(&n) {
        return Err(Fail::bad(&format!("{label} must be between {min} and {max}")));
    }
    Ok(if n == 0.0 { 0.0 } else { n })
}

fn parse_rgb(v: &Json, label: &str, allow_str: bool) -> Hr<[f64; 3]> {
    if let Some(arr) = v.as_arr() {
        if arr.len() != 3 {
            return Err(Fail::bad(&format!("{label} must be an array of 3 numbers")));
        }
        let r: f64 = parse_range(&arr[0], &format!("{label}[0]"), MIN_COLOR, MAX_COLOR)?;
        let g: f64 = parse_range(&arr[1], &format!("{label}[1]"), MIN_COLOR, MAX_COLOR)?;
        let b: f64 = parse_range(&arr[2], &format!("{label}[2]"), MIN_COLOR, MAX_COLOR)?;
        return Ok([r, g, b]);
    }
    if allow_str && let Some(s) = v.as_str() {
        let parts: Vec<&str> = s.split(',').map(str::trim).collect();
        if parts.len() != 3 || parts.iter().any(|p| p.is_empty()) {
            return Err(Fail::bad(&format!("{label} must be 3 comma-separated numbers")));
        }
        let mut out: [f64; 3] = [0.0; 3];
        for (i, part) in parts.iter().enumerate() {
            let n: f64 = part
                .parse::<f64>()
                .ok()
                .filter(|x| x.is_finite())
                .ok_or_else(|| Fail::bad(&format!("{label}[{i}] must be a finite number")))?;
            if !(MIN_COLOR..=MAX_COLOR).contains(&n) {
                return Err(Fail::bad(&format!("{label}[{i}] must be between {MIN_COLOR} and {MAX_COLOR}")));
            }
            out[i] = if n == 0.0 { 0.0 } else { n };
        }
        return Ok(out);
    }
    Err(Fail::bad(&format!("{label} must be an array of 3 numbers")))
}

fn validate_light_obj(v: &Json, label: &str) -> Hr<Json> {
    let pairs: &[(String, Json)] = v
        .as_obj()
        .ok_or_else(|| Fail::bad(&format!("{label} must be an object")))?;
    let mut out: Vec<(String, Json)> = Vec::with_capacity(pairs.len());
    for (k, val) in pairs {
        let clean: Json = match k.as_str() {
            "intensity" => Json::Num(parse_range(val, &format!("{label}.intensity"), MIN_INTENSITY, MAX_INTENSITY)?),
            "intensity_factor" => Json::Num(parse_range(val, &format!("{label}.intensity_factor"), MIN_LIGHT_FACTOR, MAX_LIGHT_FACTOR)?),
            "radius" => Json::Num(parse_range(val, &format!("{label}.radius"), MIN_RADIUS, MAX_RADIUS)?),
            "radius_factor" => Json::Num(parse_range(val, &format!("{label}.radius_factor"), MIN_LIGHT_FACTOR, MAX_LIGHT_FACTOR)?),
            "color" => {
                let rgb: [f64; 3] = parse_rgb(val, &format!("{label}.color"), false)?;
                Json::Arr(vec![Json::Num(rgb[0]), Json::Num(rgb[1]), Json::Num(rgb[2])])
            }
            "color_factor" => {
                let rgb: [f64; 3] = parse_rgb(val, &format!("{label}.color_factor"), false)?;
                Json::Arr(vec![Json::Num(rgb[0]), Json::Num(rgb[1]), Json::Num(rgb[2])])
            }
            _ => return Err(Fail::bad(&format!("{label}.{k} is not a known light field"))),
        };
        out.push((k.clone(), clean));
    }
    Ok(Json::Obj(out))
}

fn validate_actor_map(v: &Json, label: &str) -> Hr<Json> {
    let actors: &[(String, Json)] = v
        .as_obj()
        .ok_or_else(|| Fail::bad(&format!("{label} must be an object")))?;
    let mut out: Vec<(String, Json)> = Vec::with_capacity(actors.len());
    for (key, rigs_val) in actors {
        if key.trim().is_empty() || key.chars().any(char::is_control) {
            return Err(Fail::bad(&format!("{label} keys must be non-empty plain strings")));
        }
        let rigs: &[(String, Json)] = rigs_val
            .as_obj()
            .ok_or_else(|| Fail::bad(&format!("{label}.{key} must be an object")))?;
        let mut rigs_out: Vec<(String, Json)> = Vec::with_capacity(rigs.len());
        for (rig, light) in rigs {
            if !valid_rig(rig) {
                return Err(Fail::bad(&format!(
                    "{label}.{key} rig names must be * or 1 to {MAX_RIG_LEN} printable ASCII characters"
                )));
            }
            let clean: Json = validate_light_obj(light, &format!("{label}.{key}.{rig}"))?;
            rigs_out.push((rig.clone(), clean));
        }
        out.push((key.clone(), Json::Obj(rigs_out)));
    }
    Ok(Json::Obj(out))
}

fn validate_factors_obj(v: &Json, label: &str) -> Hr<Json> {
    let pairs: &[(String, Json)] = v
        .as_obj()
        .ok_or_else(|| Fail::bad(&format!("{label} must be an object")))?;
    let mut out: Vec<(String, Json)> = Vec::with_capacity(pairs.len());
    for (k, val) in pairs {
        if !is_valid_factor_key(k) {
            return Err(Fail::bad(&format!("{label}.{k} is not a known lighting factor")));
        }
        let n: f64 = parse_factor(val, &format!("{label}.{k}"))?;
        out.push((k.clone(), Json::Num(n)));
    }
    Ok(Json::Obj(out))
}

fn validate_str_list(v: &Json, label: &str) -> Hr<Json> {
    let items: &[Json] = v
        .as_arr()
        .ok_or_else(|| Fail::bad(&format!("{label} must be an array of strings")))?;
    let mut out: Vec<Json> = Vec::with_capacity(items.len());
    for (i, item) in items.iter().enumerate() {
        let s: &str = item
            .as_str()
            .ok_or_else(|| Fail::bad(&format!("{label}[{i}] must be a string")))?;
        if s.trim().is_empty() || s.chars().any(char::is_control) {
            return Err(Fail::bad(&format!("{label}[{i}] must be a non-empty plain string")));
        }
        out.push(Json::Str(s.to_string()));
    }
    Ok(Json::Arr(out))
}

fn validate_hands_obj(v: &Json, label: &str) -> Hr<Json> {
    if v.as_obj().is_none() {
        return Err(Fail::bad(&format!("{label} must be an object")));
    }
    let raw_max: i64 = v
        .get("max_active")
        .and_then(Json::as_i64)
        .ok_or_else(|| Fail::bad(&format!("{label}.max_active must be an integer")))?;
    let max_active: u32 = u32::try_from(raw_max)
        .map_err(|_| Fail::bad(&format!("{label}.max_active must be non-negative")))?;
    let raw_int: i64 = v
        .get("interval_frames")
        .and_then(Json::as_i64)
        .ok_or_else(|| Fail::bad(&format!("{label}.interval_frames must be an integer")))?;
    if raw_int <= 0 {
        return Err(Fail::bad(&format!("{label}.interval_frames must be positive")));
    }
    let interval_frames: u32 = u32::try_from(raw_int)
        .map_err(|_| Fail::bad(&format!("{label}.interval_frames is out of range")))?;
    Ok(Json::obj()
        .with("max_active", Json::Int(max_active as i64))
        .with("interval_frames", Json::Int(interval_frames as i64)))
}

fn validate_tier_overrides(v: &Json, label: &str) -> Hr<Json> {
    let pairs: &[(String, Json)] = v
        .as_obj()
        .ok_or_else(|| Fail::bad(&format!("{label} must be an object")))?;
    let mut out: Vec<(String, Json)> = Vec::with_capacity(pairs.len());
    for (tier_key, tier_val) in pairs {
        if !matches!(tier_key.as_str(), "medium" | "little") {
            return Err(Fail::bad(&format!("{label}.{tier_key} must be medium or little")));
        }
        let clean: Json = validate_factors_obj(tier_val, &format!("{label}.{tier_key}"))?;
        out.push((tier_key.clone(), clean));
    }
    Ok(Json::Obj(out))
}

pub fn validate_config(doc: &Json) -> Hr<Json> {
    if doc.as_obj().is_none() {
        return Err(Fail::bad("config must be a JSON object"));
    }
    let version: i64 = doc
        .get("version")
        .and_then(Json::as_i64)
        .ok_or_else(|| Fail::bad("version must be 1 or 2"))?;
    if version != 1 && version != 2 {
        return Err(Fail::bad("version must be 1 or 2"));
    }
    let bgm_candidates: Option<Json> = match doc.get("bgm_candidates") {
        None => {
            if version == 2 {
                return Err(Fail::bad("bgm_candidates is required for version 2"));
            }
            None
        }
        Some(v) => {
            let list: Json = validate_str_list(v, "bgm_candidates")?;
            if version == 2 && list.as_arr().is_none_or(|a| a.is_empty()) {
                return Err(Fail::bad("bgm_candidates must not be empty"));
            }
            Some(list)
        }
    };
    let bgm_set: BS<String> = bgm_candidates
        .as_ref()
        .and_then(Json::as_arr)
        .map(|arr| {
            arr.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();

    let def_raw: &Json = doc
        .get("default")
        .ok_or_else(|| Fail::bad("default object is missing"))?;
    if def_raw.as_obj().is_none() {
        return Err(Fail::bad("default must be an object"));
    }
    let def_storm: bool = match def_raw.get("storm") {
        None => false,
        Some(v) => v.as_bool().ok_or_else(|| Fail::bad("default.storm must be a boolean"))?,
    };
    let def_hands: Option<Json> = match def_raw.get("hands") {
        None | Some(Json::Null) => {
            if version == 2 {
                Some(
                    Json::obj()
                        .with("max_active", Json::Int(3))
                        .with("interval_frames", Json::Int(300)),
                )
            } else {
                None
            }
        }
        Some(v) => Some(validate_hands_obj(v, "default.hands")?),
    };
    let def_factors: Json = match def_raw.get("factors") {
        None => Json::obj(),
        Some(v) => validate_factors_obj(v, "default.factors")?,
    };
    let mut def_clean: Json = Json::obj().with("storm", Json::Bool(def_storm));
    if let Some(hands) = def_hands {
        def_clean.put("hands", hands);
    }
    def_clean.put("factors", def_factors);

    let areas_raw: &[(String, Json)] = doc
        .get("areas")
        .and_then(Json::as_obj)
        .ok_or_else(|| Fail::bad("areas must be an object"))?;
    if areas_raw.is_empty() {
        return Err(Fail::bad("areas must not be empty"));
    }
    let mut areas_out: Vec<(String, Json)> = Vec::with_capacity(areas_raw.len());
    let mut area_links: BM<String, (u8, Option<String>)> = BM::new();
    for (area_key, area_val) in areas_raw {
        if area_key.trim().is_empty() || area_key.chars().any(char::is_control) {
            return Err(Fail::bad("area key must be a non-empty plain string"));
        }
        if area_val.as_obj().is_none() {
            return Err(Fail::bad(&format!("areas.{area_key} must be an object")));
        }
        let mut entry: Vec<(String, Json)> = Vec::new();
        if let Some(lbl) = area_val.get("label") {
            let s: &str = lbl
                .as_str()
                .ok_or_else(|| Fail::bad(&format!("areas.{area_key}.label must be a string")))?;
            entry.push(("label".to_string(), Json::Str(s.to_string())));
        }
        if let Some(maps) = area_val.get("maps") {
            entry.push(("maps".to_string(), validate_str_list(maps, &format!("areas.{area_key}.maps"))?));
        } else {
            entry.push(("maps".to_string(), Json::Arr(Vec::new())));
        }
        if let Some(pals) = area_val.get("palettes") {
            entry.push(("palettes".to_string(), validate_str_list(pals, &format!("areas.{area_key}.palettes"))?));
        } else {
            entry.push(("palettes".to_string(), Json::Arr(Vec::new())));
        }
        let cursed_by: Option<String> = match area_val.get("cursed_by") {
            None | Some(Json::Null) => None,
            Some(cb) => {
                let s: &str = cb
                    .as_str()
                    .ok_or_else(|| Fail::bad(&format!("areas.{area_key}.cursed_by must be a string")))?;
                if s.trim().is_empty() || s.chars().any(char::is_control) {
                    return Err(Fail::bad(&format!("areas.{area_key}.cursed_by must be a non-empty plain string")));
                }
                Some(s.to_string())
            }
        };
        let dead_hands: Option<u8> = match area_val.get("dead_hands") {
            None | Some(Json::Null) => {
                if version == 2 {
                    Some(if cursed_by.is_some() { 0 } else { 1 })
                } else {
                    None
                }
            }
            Some(dh) => {
                let n: i64 = dh
                    .as_i64()
                    .ok_or_else(|| Fail::bad(&format!("areas.{area_key}.dead_hands must be an integer")))?;
                if !(0..=MAX_DEAD_HANDS as i64).contains(&n) {
                    return Err(Fail::bad(&format!(
                        "areas.{area_key}.dead_hands must be between 0 and {MAX_DEAD_HANDS}"
                    )));
                }
                Some(n as u8)
            }
        };
        if let Some(dh) = dead_hands {
            if cursed_by.is_some() && dh != 0 {
                return Err(Fail::bad(&format!(
                    "areas.{area_key} has cursed_by and non-zero dead_hands"
                )));
            }
            if cursed_by.is_none() && dh == 0 {
                return Err(Fail::bad(&format!(
                    "areas.{area_key} has dead_hands 0 without cursed_by"
                )));
            }
            entry.push(("dead_hands".to_string(), Json::Int(dh as i64)));
            area_links.insert(area_key.clone(), (dh, cursed_by.clone()));
        } else if cursed_by.is_some() {
            area_links.insert(area_key.clone(), (0, cursed_by.clone()));
        }
        if let Some(cb) = &cursed_by {
            entry.push(("cursed_by".to_string(), Json::Str(cb.clone())));
        }
        let storm: bool = match area_val.get("storm") {
            None => false,
            Some(v) => v
                .as_bool()
                .ok_or_else(|| Fail::bad(&format!("areas.{area_key}.storm must be a boolean")))?,
        };
        entry.push(("storm".to_string(), Json::Bool(storm)));
        let bgm: Option<String> = match area_val.get("bgm") {
            None | Some(Json::Null) => {
                if version == 2 {
                    Some(BGM_AUTO.to_string())
                } else {
                    None
                }
            }
            Some(b) => {
                let s: &str = b
                    .as_str()
                    .ok_or_else(|| Fail::bad(&format!("areas.{area_key}.bgm must be a string")))?;
                if s != BGM_AUTO && !bgm_set.contains(s) {
                    return Err(Fail::bad(&format!(
                        "areas.{area_key}.bgm value {s} is not auto or in bgm_candidates"
                    )));
                }
                Some(s.to_string())
            }
        };
        if let Some(b) = bgm {
            entry.push(("bgm".to_string(), Json::Str(b)));
        }
        if let Some(hands) = area_val.get("hands")
            && !matches!(hands, Json::Null)
        {
            let clean_h: Json = validate_hands_obj(hands, &format!("areas.{area_key}.hands"))?;
            entry.push(("hands".to_string(), clean_h));
        }
        let factors: Json = match area_val.get("factors") {
            None => Json::obj(),
            Some(v) => validate_factors_obj(v, &format!("areas.{area_key}.factors"))?,
        };
        entry.push(("factors".to_string(), factors));
        let tier_ov: Option<Json> = match area_val.get("tier_overrides") {
            None | Some(Json::Null) => {
                if version == 2 {
                    Some(Json::obj())
                } else {
                    None
                }
            }
            Some(tov) => Some(validate_tier_overrides(tov, &format!("areas.{area_key}.tier_overrides"))?),
        };
        if let Some(tov) = tier_ov {
            entry.push(("tier_overrides".to_string(), tov));
        }
        let overrides: Json = match area_val.get("palette_overrides") {
            None => Json::obj(),
            Some(v) => {
                let ov_pairs: &[(String, Json)] = v
                    .as_obj()
                    .ok_or_else(|| Fail::bad(&format!("areas.{area_key}.palette_overrides must be an object")))?;
                let mut ov_out: Vec<(String, Json)> = Vec::with_capacity(ov_pairs.len());
                for (pal_name, pal_factors) in ov_pairs {
                    if pal_name.trim().is_empty() || pal_name.chars().any(char::is_control) {
                        return Err(Fail::bad(&format!("areas.{area_key}.palette_overrides has an invalid key")));
                    }
                    let clean_pf: Json = validate_factors_obj(
                        pal_factors,
                        &format!("areas.{area_key}.palette_overrides.{pal_name}"),
                    )?;
                    ov_out.push((pal_name.clone(), clean_pf));
                }
                Json::Obj(ov_out)
            }
        };
        entry.push(("palette_overrides".to_string(), overrides));
        areas_out.push((area_key.clone(), Json::Obj(entry)));
    }

    for (area_key, (_, cursed_by)) in &area_links {
        if let Some(host_key) = cursed_by {
            if host_key == area_key {
                return Err(Fail::bad(&format!(
                    "areas.{area_key}.cursed_by cannot point to itself"
                )));
            }
            let Some((host_dh, host_cb)) = area_links.get(host_key) else {
                return Err(Fail::bad(&format!(
                    "areas.{area_key}.cursed_by points to unknown area {host_key}"
                )));
            };
            if *host_dh == 0 || host_cb.is_some() {
                return Err(Fail::bad(&format!(
                    "areas.{area_key}.cursed_by must point to a host area with dead_hands >= 1"
                )));
            }
        }
    }

    let navi_cfg: Option<Json> = match doc.get("navi") {
        None | Some(Json::Null) => None,
        Some(v) => Some(validate_light_obj(v, "navi")?),
    };
    let actor_cfg: Option<Json> = match doc.get("actor") {
        None | Some(Json::Null) => None,
        Some(v) => Some(validate_actor_map(v, "actor")?),
    };

    let mut root_out: Json = Json::obj().with("version", Json::Int(version));
    if let Some(cands) = bgm_candidates {
        root_out.put("bgm_candidates", cands);
    }
    if let Some(navi) = navi_cfg {
        root_out.put("navi", navi);
    }
    if let Some(actor) = actor_cfg {
        root_out.put("actor", actor);
    }
    Ok(root_out
        .with("default", def_clean)
        .with("areas", Json::Obj(areas_out)))
}

fn round4_f64(v: f32) -> f64 {
    let r: f64 = ((v as f64) * 10000.0).round() / 10000.0;
    if r == 0.0 { 0.0 } else { r }
}

fn factors_to_json(map: &BM<String, f32>) -> Json {
    let pairs: Vec<(String, Json)> = map
        .iter()
        .map(|(k, v)| (k.clone(), Json::Num(round4_f64(*v))))
        .collect();
    Json::Obj(pairs)
}

pub fn area_tier_factors(area: &AreaConfig, def: &DefaultConfig) -> Json {
    let super_f: BM<String, f32> = darkness::tier_factors(area, def, Tier::Super);
    let med_f: BM<String, f32> = darkness::tier_factors(area, def, Tier::Medium);
    let lit_f: BM<String, f32> = darkness::tier_factors(area, def, Tier::Little);
    let norm_f: BM<String, f32> = darkness::tier_factors(area, def, Tier::Normal);
    Json::obj()
        .with("super", factors_to_json(&super_f))
        .with("medium", factors_to_json(&med_f))
        .with("little", factors_to_json(&lit_f))
        .with("normal", factors_to_json(&norm_f))
}

pub fn computed_tier_factors(cfg: &Config) -> Json {
    let mut out: Vec<(String, Json)> = Vec::with_capacity(cfg.areas.len());
    for (k, area) in &cfg.areas {
        out.push((k.clone(), area_tier_factors(area, &cfg.default)));
    }
    Json::Obj(out)
}

fn is_scalar_arr(items: &[Json]) -> bool {
    items.iter().all(|v| matches!(v, Json::Null | Json::Bool(_) | Json::Int(_) | Json::Num(_) | Json::Str(_)))
}

pub fn pretty_json(v: &Json, indent: usize) -> String {
    match v {
        Json::Null | Json::Bool(_) | Json::Int(_) | Json::Num(_) | Json::Str(_) => v.to_string(),
        Json::Arr(items) => {
            if items.is_empty() {
                return "[]".to_string();
            }
            if is_scalar_arr(items) {
                let parts: Vec<String> = items.iter().map(Json::to_string).collect();
                let inline: String = format!("[{}]", parts.join(", "));
                if inline.len() <= 100 {
                    return inline;
                }
            }
            let pad: String = " ".repeat(indent + 2);
            let close: String = " ".repeat(indent);
            let mut out: String = "[\n".to_string();
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(",\n");
                }
                out.push_str(&pad);
                out.push_str(&pretty_json(item, indent + 2));
            }
            out.push('\n');
            out.push_str(&close);
            out.push(']');
            out
        }
        Json::Obj(pairs) => {
            if pairs.is_empty() {
                return "{}".to_string();
            }
            let pad: String = " ".repeat(indent + 2);
            let close: String = " ".repeat(indent);
            let mut out: String = "{\n".to_string();
            for (i, (k, val)) in pairs.iter().enumerate() {
                if i > 0 {
                    out.push_str(",\n");
                }
                out.push_str(&pad);
                out.push_str(&Json::Str(k.clone()).to_string());
                out.push_str(": ");
                out.push_str(&pretty_json(val, indent + 2));
            }
            out.push('\n');
            out.push_str(&close);
            out.push('}');
            out
        }
    }
}

fn config_reply(doc: Json, path: Option<&P>, editable: bool) -> Json {
    let shown: String = path.map(gs::shown).unwrap_or_default();
    let tiers: Option<Json> = if doc.get("version").and_then(Json::as_i64) == Some(2) {
        darkness::parse_config(&doc.to_string())
            .ok()
            .map(|cfg| computed_tier_factors(&cfg))
    } else {
        None
    };
    let mut out: Json = doc
        .with("path", Json::Str(shown))
        .with("editable", Json::Bool(editable));
    if let Some(tf) = tiers {
        out.put("tier_factors", tf);
    }
    out
}

pub fn read_config(path: Option<&P>) -> Hr<Json> {
    if let Some(p) = path
        && p.is_file()
    {
        let raw: String = fs::read_to_string(p)
            .map_err(|e| Fail::new(500, &format!("{FILE} could not be read: {e}")))?;
        let parsed: Json = json::parse(&raw)
            .map_err(|e| Fail::new(422, &format!("{FILE} is not valid JSON: {e}")))?;
        let valid: Json = validate_config(&parsed)?;
        return Ok(config_reply(valid, Some(p), true));
    }
    let parsed: Json = json::parse(EMBEDDED_CONFIG)
        .map_err(|e| Fail::new(500, &format!("embedded {FILE} is not valid JSON: {e}")))?;
    let valid: Json = validate_config(&parsed)?;
    let editable: bool = path.is_some();
    Ok(config_reply(valid, path, editable))
}

pub fn write_config(path: &P, doc: &Json) -> Hr<Json> {
    let valid: Json = validate_config(doc)?;
    let text: String = format!("{}\n", pretty_json(&valid, 0));
    let _guard: MutexGuard<'static, ()> = data_lock::hold();
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)
            .map_err(|e| Fail::new(500, &format!("{} could not be created: {e}", dir.display())))?;
    }
    let mut tmp_os: std::ffi::OsString = path.as_os_str().to_os_string();
    tmp_os.push(".tmp");
    let tmp: PB = PB::from(tmp_os);
    fs::write(&tmp, text.as_bytes())
        .map_err(|e| Fail::new(500, &format!("{FILE} could not be written: {e}")))?;
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(Fail::new(500, &format!("{FILE} could not be saved in place: {e}")));
    }
    Ok(config_reply(valid, Some(path), true).with("ok", Json::Bool(true)))
}

pub fn parse_pid_opt(j: &Json) -> Hr<Option<u32>> {
    match j.get("pid") {
        None | Some(Json::Null) => Ok(None),
        Some(v) => {
            let n: i64 = v.as_i64().ok_or_else(|| Fail::bad("pid must be a positive integer"))?;
            let p: u32 = u32::try_from(n)
                .ok()
                .filter(|x| *x > 0)
                .ok_or_else(|| Fail::bad("pid must be a positive integer"))?;
            Ok(Some(p))
        }
    }
}

pub fn parse_set(j: &Json) -> Hr<(String, f64)> {
    let name: &str = body::text(j, "name")?.trim();
    if !is_valid_live_key(name) {
        return Err(Fail::bad(&format!("unknown lighting factor or group: {name}")));
    }
    let raw: &Json = j.get("factor").ok_or_else(|| Fail::bad("factor is missing"))?;
    let factor: f64 = parse_factor(raw, "factor")?;
    Ok((name.to_string(), factor))
}

pub fn parse_batch(j: &Json) -> Hr<(Vec<(String, f64)>, bool)> {
    let pairs: &[(String, Json)] = j
        .get("factors")
        .and_then(Json::as_obj)
        .ok_or_else(|| Fail::bad("factors must be an object"))?;
    if pairs.is_empty() {
        return Err(Fail::bad("factors must be a non-empty object"));
    }
    let mut out: Vec<(String, f64)> = Vec::with_capacity(pairs.len());
    for (raw_name, raw_val) in pairs {
        let name: &str = raw_name.trim();
        if !is_valid_live_key(name) {
            return Err(Fail::bad(&format!("unknown lighting factor or group: {name}")));
        }
        let factor: f64 = parse_factor(raw_val, &format!("factors.{name}"))?;
        out.push((name.to_string(), factor));
    }
    let reset_first: bool = match j.get("reset_first") {
        None | Some(Json::Null) => false,
        Some(v) => v.as_bool().ok_or_else(|| Fail::bad("reset_first must be a boolean"))?,
    };
    Ok((out, reset_first))
}

pub fn parse_time(j: &Json) -> Hr<i64> {
    let raw: &Json = j.get("hour").ok_or_else(|| Fail::bad("hour is missing"))?;
    let h: i64 = raw
        .as_i64()
        .ok_or_else(|| Fail::bad("hour must be an integer 0 to 23"))?;
    if !(0..=23).contains(&h) {
        return Err(Fail::bad("hour must be an integer 0 to 23"));
    }
    Ok(h)
}

pub fn args_get() -> Vec<String> {
    vec!["light".to_string(), "get".to_string()]
}

pub fn args_set(name: &str, factor: f64) -> Vec<String> {
    vec!["light".to_string(), "set".to_string(), name.to_string(), format_factor(factor)]
}

pub fn args_reset() -> Vec<String> {
    vec!["light".to_string(), "reset".to_string()]
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LightPatch {
    pub intensity: Option<f64>,
    pub intensity_factor: Option<f64>,
    pub radius: Option<f64>,
    pub radius_factor: Option<f64>,
    pub color: Option<[f64; 3]>,
    pub color_factor: Option<[f64; 3]>,
}

impl LightPatch {
    pub fn is_empty(&self) -> bool {
        self.intensity.is_none()
            && self.intensity_factor.is_none()
            && self.radius.is_none()
            && self.radius_factor.is_none()
            && self.color.is_none()
            && self.color_factor.is_none()
    }
}

pub fn valid_actor_key(s: &str, allow_all: bool) -> bool {
    s == "player" || recolor::valid_key(s) || (allow_all && s == "all")
}

pub fn valid_rig(s: &str) -> bool {
    if s == "*" {
        return true;
    }
    !s.is_empty()
        && s.len() <= MAX_RIG_LEN
        && !s.trim().is_empty()
        && s.bytes().all(|b| b.is_ascii() && !b.is_ascii_control())
}

pub fn parse_light_patch(j: &Json) -> Hr<LightPatch> {
    if j.as_obj().is_none() {
        return Err(Fail::bad("light patch must be an object"));
    }
    let intensity: Option<f64> = match j.get("intensity") {
        None | Some(Json::Null) => None,
        Some(v) => Some(parse_range(v, "intensity", MIN_INTENSITY, MAX_INTENSITY)?),
    };
    let intensity_factor: Option<f64> = match j.get("intensity_factor") {
        None | Some(Json::Null) => None,
        Some(v) => Some(parse_range(v, "intensity_factor", MIN_LIGHT_FACTOR, MAX_LIGHT_FACTOR)?),
    };
    let radius: Option<f64> = match j.get("radius") {
        None | Some(Json::Null) => None,
        Some(v) => Some(parse_range(v, "radius", MIN_RADIUS, MAX_RADIUS)?),
    };
    let radius_factor: Option<f64> = match j.get("radius_factor") {
        None | Some(Json::Null) => None,
        Some(v) => Some(parse_range(v, "radius_factor", MIN_LIGHT_FACTOR, MAX_LIGHT_FACTOR)?),
    };
    let color: Option<[f64; 3]> = match j.get("color") {
        None | Some(Json::Null) => None,
        Some(v) => Some(parse_rgb(v, "color", true)?),
    };
    let color_factor: Option<[f64; 3]> = match j.get("color_factor") {
        None | Some(Json::Null) => None,
        Some(v) => Some(parse_rgb(v, "color_factor", true)?),
    };
    let patch: LightPatch = LightPatch {
        intensity,
        intensity_factor,
        radius,
        radius_factor,
        color,
        color_factor,
    };
    if patch.is_empty() {
        return Err(Fail::bad("at least one light field must be set"));
    }
    Ok(patch)
}

pub fn parse_actor_key(j: &Json) -> Hr<String> {
    match j.get("key") {
        None | Some(Json::Null) => Ok("target".to_string()),
        Some(v) => {
            let s: &str = v
                .as_str()
                .map(str::trim)
                .ok_or_else(|| Fail::bad("key must be a string"))?;
            if !valid_actor_key(s, false) {
                return Err(Fail::bad("key must be target, player, or <digits>.<digits>"));
            }
            Ok(s.to_string())
        }
    }
}

pub fn parse_actor_reset_key(j: &Json) -> Hr<Option<String>> {
    match j.get("key") {
        None | Some(Json::Null) => Ok(None),
        Some(v) => {
            let s: &str = v
                .as_str()
                .map(str::trim)
                .ok_or_else(|| Fail::bad("key must be a string"))?;
            if !valid_actor_key(s, true) {
                return Err(Fail::bad("key must be all, target, player, or <digits>.<digits>"));
            }
            Ok(Some(s.to_string()))
        }
    }
}

pub fn parse_rig_opt(j: &Json) -> Hr<Option<String>> {
    match j.get("rig") {
        None | Some(Json::Null) => Ok(None),
        Some(v) => {
            let s: &str = v
                .as_str()
                .map(str::trim)
                .ok_or_else(|| Fail::bad("rig must be a string"))?;
            if !valid_rig(s) {
                return Err(Fail::bad("rig must be * or 1 to 64 printable ASCII characters"));
            }
            Ok(Some(s.to_string()))
        }
    }
}

fn format_rgb(rgb: [f64; 3]) -> String {
    format!("{},{},{}", format_factor(rgb[0]), format_factor(rgb[1]), format_factor(rgb[2]))
}

fn push_patch_args(out: &mut Vec<String>, patch: &LightPatch) {
    if let Some(v) = patch.intensity {
        out.push("--intensity".to_string());
        out.push(format_factor(v));
    }
    if let Some(v) = patch.intensity_factor {
        out.push("--intensity-factor".to_string());
        out.push(format_factor(v));
    }
    if let Some(v) = patch.radius {
        out.push("--radius".to_string());
        out.push(format_factor(v));
    }
    if let Some(v) = patch.radius_factor {
        out.push("--radius-factor".to_string());
        out.push(format_factor(v));
    }
    if let Some(rgb) = patch.color {
        out.push("--color".to_string());
        out.push(format_rgb(rgb));
    }
    if let Some(rgb) = patch.color_factor {
        out.push("--color-factor".to_string());
        out.push(format_rgb(rgb));
    }
}

pub fn args_navi_get() -> Vec<String> {
    vec!["light".to_string(), "navi".to_string(), "get".to_string()]
}

pub fn args_navi_set(patch: &LightPatch) -> Vec<String> {
    let mut out: Vec<String> = vec!["light".to_string(), "navi".to_string(), "set".to_string()];
    push_patch_args(&mut out, patch);
    out
}

pub fn args_navi_reset() -> Vec<String> {
    vec!["light".to_string(), "navi".to_string(), "reset".to_string()]
}

pub fn args_actor_get(key: &str) -> Vec<String> {
    vec![
        "light".to_string(),
        "actor".to_string(),
        "get".to_string(),
        "--key".to_string(),
        key.to_string(),
    ]
}

pub fn args_actor_set(key: &str, rig: Option<&str>, patch: &LightPatch) -> Vec<String> {
    let mut out: Vec<String> = vec![
        "light".to_string(),
        "actor".to_string(),
        "set".to_string(),
        "--key".to_string(),
        key.to_string(),
    ];
    if let Some(r) = rig {
        out.push("--rig".to_string());
        out.push(r.to_string());
    }
    push_patch_args(&mut out, patch);
    out
}

pub fn args_actor_reset(key: Option<&str>) -> Vec<String> {
    let mut out: Vec<String> = vec!["light".to_string(), "actor".to_string(), "reset".to_string()];
    if let Some(k) = key {
        out.push("--key".to_string());
        out.push(k.to_string());
    }
    out
}

pub fn args_time(hour: i64) -> Vec<String> {
    vec!["time".to_string(), hour.to_string()]
}

fn call_ctl(tools: &P, target: &str, extra: &[String], timeout: Dur) -> Hr<Json> {
    let argv: Vec<String> = recolor::build_argv(recolor::python_bin(), tools, target, extra);
    let text: Arc<Mutex<String>> = Arc::new(Mutex::new(String::new()));
    let sink: Arc<Mutex<String>> = Arc::clone(&text);
    let got: Result<Option<i32>, String> = warp::run(
        &argv,
        timeout,
        Arc::new(move |l: &str| lock(&sink).push_str(&format!("{l}\n"))),
    );
    let out: String = lock(&text).clone();
    match got {
        Ok(Some(0)) => recolor::reply(&out).map_err(|e| Fail::new(502, &e)),
        Ok(Some(code)) => {
            let msg: String = match recolor::last_line(&out) {
                Some(l) => format!("lighting command failed (code {code}): {l}"),
                None => format!("lighting command failed (code {code})"),
            };
            Err(Fail::new(502, &msg))
        }
        Ok(None) => Err(Fail::new(504, "the lighting tool did not finish in time")),
        Err(e) => Err(Fail::new(500, &e)),
    }
}

pub fn live_get(tools: &P, target: &str) -> Hr<Json> {
    call_ctl(tools, target, &args_get(), LIVE_TIMEOUT)
}

pub fn live_set(tools: &P, target: &str, name: &str, factor: f64) -> Hr<Json> {
    call_ctl(tools, target, &args_set(name, factor), LIVE_TIMEOUT)
}

pub fn live_reset(tools: &P, target: &str) -> Hr<Json> {
    call_ctl(tools, target, &args_reset(), LIVE_TIMEOUT)
}

pub fn live_navi_get(tools: &P, target: &str) -> Hr<Json> {
    call_ctl(tools, target, &args_navi_get(), LIVE_TIMEOUT)
}

pub fn live_navi_set(tools: &P, target: &str, patch: &LightPatch) -> Hr<Json> {
    call_ctl(tools, target, &args_navi_set(patch), LIVE_TIMEOUT)
}

pub fn live_navi_reset(tools: &P, target: &str) -> Hr<Json> {
    call_ctl(tools, target, &args_navi_reset(), LIVE_TIMEOUT)
}

pub fn live_actor_get(tools: &P, target: &str, key: &str) -> Hr<Json> {
    call_ctl(tools, target, &args_actor_get(key), LIVE_TIMEOUT)
}

pub fn live_actor_set(tools: &P, target: &str, key: &str, rig: Option<&str>, patch: &LightPatch) -> Hr<Json> {
    call_ctl(tools, target, &args_actor_set(key, rig, patch), LIVE_TIMEOUT)
}

pub fn live_actor_reset(tools: &P, target: &str, key: Option<&str>) -> Hr<Json> {
    call_ctl(tools, target, &args_actor_reset(key), LIVE_TIMEOUT)
}

pub fn live_time(tools: &P, target: &str, hour: i64) -> Hr<Json> {
    let mut doc: Json = call_ctl(tools, target, &args_time(hour), LIVE_TIMEOUT)?;
    if doc.get("ok").is_none() {
        let applied: bool = doc.get("applied").and_then(Json::as_bool).unwrap_or(true);
        doc.put("ok", Json::Bool(applied));
    }
    if doc.get("hour").is_none() {
        doc.put("hour", Json::Int(hour));
    }
    Ok(doc)
}

pub fn execute_batch_with<F>(factors: &[(String, f64)], reset_first: bool, mut run_cmd: F) -> Hr<Json>
where
    F: FnMut(&[String]) -> Hr<Json>,
{
    let mut applied: Vec<Json> = Vec::new();
    let mut reset: Vec<Json> = Vec::new();
    let mut errors: Vec<Json> = Vec::new();
    let mut target_names: BS<String> = BS::new();
    for (name, factor) in factors {
        target_names.insert(name.clone());
        let args: Vec<String> = args_set(name, *factor);
        match run_cmd(&args) {
            Ok(res) if res.get("ok").and_then(Json::as_bool) != Some(false) => {
                applied.push(Json::Str(name.clone()));
            }
            Ok(res) => {
                let err_msg: &str = res.get("error").and_then(Json::as_str).unwrap_or("set failed");
                errors.push(
                    Json::obj()
                        .with("name", Json::Str(name.clone()))
                        .with("error", Json::Str(err_msg.to_string())),
                );
            }
            Err(f) => {
                errors.push(
                    Json::obj()
                        .with("name", Json::Str(name.clone()))
                        .with("error", Json::Str(f.msg)),
                );
            }
        }
    }
    if reset_first && !target_names.contains("all") {
        let cur: Json = run_cmd(&args_get())?;
        let rows: &[Json] = cur.get("values").and_then(Json::as_arr).unwrap_or(&[]);
        for row in rows {
            let rname: &str = row.get("name").and_then(Json::as_str).unwrap_or("");
            if rname.is_empty() || target_names.contains(rname) {
                continue;
            }
            let rgroup: &str = row.get("group").and_then(Json::as_str).unwrap_or("");
            if !rgroup.is_empty() && target_names.contains(rgroup) {
                continue;
            }
            let rf: f64 = row.get("factor").and_then(Json::as_f64).unwrap_or(1.0);
            if (rf - 1.0).abs() > 0.001 {
                let rargs: Vec<String> = args_set(rname, 1.0);
                let _ = run_cmd(&rargs);
                reset.push(Json::Str(rname.to_string()));
            }
        }
    }
    Ok(Json::obj()
        .with("ok", Json::Bool(errors.is_empty()))
        .with("applied", Json::Arr(applied))
        .with("reset", Json::Arr(reset))
        .with("errors", Json::Arr(errors)))
}

pub fn live_batch(tools: &P, target: &str, factors: &[(String, f64)], reset_first: bool) -> Hr<Json> {
    execute_batch_with(factors, reset_first, |args: &[String]| {
        call_ctl(tools, target, args, LIVE_TIMEOUT)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PB {
        let d: PB = std::env::temp_dir().join(format!("ootrr-lighting-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn config_round_trip_writes_pretty_atomically_and_reads_back() {
        let dir: PB = temp_dir("roundtrip");
        let path: PB = dir.join(FILE);
        let initial: Json = read_config(None).unwrap();
        assert_eq!(initial.get("version").and_then(Json::as_i64), Some(2));
        assert_eq!(initial.get("editable").and_then(Json::as_bool), Some(false));
        assert!(initial.get("bgm_candidates").and_then(Json::as_arr).is_some());
        assert!(initial.get("areas").and_then(|a| a.get("KokiriForestChild")).is_some());
        assert!(initial.get("areas").and_then(|a| a.get("KokiriForestAdult")).is_some());

        let written: Json = write_config(&path, &initial).unwrap();
        assert_eq!(written.get("ok").and_then(Json::as_bool), Some(true));
        assert_eq!(written.get("editable").and_then(Json::as_bool), Some(true));
        assert!(!dir.join("darkness_config.json.tmp").exists());

        let raw: String = fs::read_to_string(&path).unwrap();
        assert!(raw.contains("\"version\": 2"));
        assert!(raw.contains("\"KokiriForestChild\""));
        assert!(raw.contains("\"bgm_candidates\""));

        let reread: Json = read_config(Some(&path)).unwrap();
        assert_eq!(reread.get("version").and_then(Json::as_i64), Some(2));
        assert_eq!(reread.get("editable").and_then(Json::as_bool), Some(true));
        assert_eq!(
            reread.get("areas").and_then(|a| a.get("HyruleField")).and_then(|hf| hf.get("dead_hands")).and_then(Json::as_i64),
            Some(2)
        );
        assert_eq!(
            reread.get("default").and_then(|d| d.get("factors")).and_then(|f| f.get("hemi")).and_then(Json::as_f64),
            Some(0.06)
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn validation_rejects_bad_version_bounds_and_unknown_factor_names() {
        for bad in [
            r#"{"version":3,"default":{"storm":false,"factors":{}},"areas":{}}"#,
            r#"{"version":1,"default":{"storm":false,"factors":{"bogus":0.5}},"areas":{}}"#,
            r#"{"version":1,"default":{"storm":false,"factors":{"hemi":-0.1}},"areas":{}}"#,
            r#"{"version":1,"default":{"storm":false,"factors":{"hemi":16.5}},"areas":{}}"#,
            r#"{"version":1,"default":{"storm":"yes","factors":{}},"areas":{}}"#,
            r#"{"version":1,"default":{"storm":false,"factors":{}},"areas":{"KF":{"factors":{"nope":1.0}}}}"#,
            r#"{"version":1,"default":{"storm":false,"factors":{}},"areas":{"KF":{"palette_overrides":{"P":{"hemi":99}}}}}"#,
        ] {
            let doc: Json = json::parse(bad).unwrap();
            let err: Fail = validate_config(&doc).unwrap_err();
            assert_eq!(err.status, 400, "{bad}");
        }

        for bad_set in [
            r#"{"name":"","factor":1.0}"#,
            r#"{"name":"bogus","factor":1.0}"#,
            r#"{"name":"hemi","factor":-1.0}"#,
            r#"{"name":"hemi","factor":16.01}"#,
            r#"{"name":"hemi","factor":"loud"}"#,
        ] {
            let j: Json = json::parse(bad_set).unwrap();
            assert_eq!(parse_set(&j).unwrap_err().status, 400, "{bad_set}");
        }

        assert_eq!(parse_set(&json::parse(r#"{"name":"all","factor":0}"#).unwrap()).unwrap(), ("all".to_string(), 0.0));
        assert_eq!(parse_set(&json::parse(r#"{"name":"sky","factor":2.5}"#).unwrap()).unwrap(), ("sky".to_string(), 2.5));
        assert_eq!(parse_set(&json::parse(r#"{"name":"vfogemission","factor":16}"#).unwrap()).unwrap(), ("vfogemission".to_string(), 16.0));

        assert_eq!(parse_time(&json::parse(r#"{"hour":0}"#).unwrap()).unwrap(), 0);
        assert_eq!(parse_time(&json::parse(r#"{"hour":23}"#).unwrap()).unwrap(), 23);
        for bad_t in [r#"{}"#, r#"{"hour":-1}"#, r#"{"hour":24}"#, r#"{"hour":"noon"}"#] {
            assert_eq!(parse_time(&json::parse(bad_t).unwrap()).unwrap_err().status, 400, "{bad_t}");
        }
    }

    #[test]
    fn batch_applies_target_factors_before_resetting_untouched_modified_rows() {
        let mut seen: Vec<Vec<String>> = Vec::new();
        let factors: Vec<(String, f64)> = vec![
            ("bgdif".to_string(), 0.0),
            ("skysun".to_string(), 0.0),
        ];
        let live_state: Json = json::parse(
            r#"{"ok":true,"values":[
                {"name":"bgdif","factor":0.0},
                {"name":"skysun","factor":0.0},
                {"name":"hemi","factor":0.15},
                {"name":"ambient","factor":1.0},
                {"name":"fogcolor","factor":0.2}
            ]}"#,
        )
        .unwrap();

        let out: Json = execute_batch_with(&factors, true, |args: &[String]| {
            seen.push(args.to_vec());
            if args == ["light", "get"] {
                Ok(live_state.clone())
            } else {
                Ok(Json::obj().with("ok", Json::Bool(true)))
            }
        })
        .unwrap();

        assert_eq!(out.get("ok").and_then(Json::as_bool), Some(true));
        assert_eq!(
            seen,
            vec![
                vec!["light".to_string(), "set".to_string(), "bgdif".to_string(), "0".to_string()],
                vec!["light".to_string(), "set".to_string(), "skysun".to_string(), "0".to_string()],
                vec!["light".to_string(), "get".to_string()],
                vec!["light".to_string(), "set".to_string(), "hemi".to_string(), "1".to_string()],
                vec!["light".to_string(), "set".to_string(), "fogcolor".to_string(), "1".to_string()],
            ]
        );
        assert!(!seen.iter().any(|cmd| cmd == &["light", "reset"]));
    }

    #[test]
    fn batch_with_all_skips_extra_reset_pass() {
        let mut seen: Vec<Vec<String>> = Vec::new();
        let factors: Vec<(String, f64)> = vec![("all".to_string(), 0.0)];
        let out: Json = execute_batch_with(&factors, true, |args: &[String]| {
            seen.push(args.to_vec());
            Ok(Json::obj().with("ok", Json::Bool(true)))
        })
        .unwrap();
        assert_eq!(out.get("ok").and_then(Json::as_bool), Some(true));
        assert_eq!(seen, vec![vec!["light".to_string(), "set".to_string(), "all".to_string(), "0".to_string()]]);
    }

    #[test]
    fn validation_rejects_v2_invalid_dead_hands_cursed_by_bgm_hands_and_tiers() {
        for bad in [
            r#"{"version":2,"default":{"storm":false,"factors":{}},"areas":{"A":{"dead_hands":1,"storm":false,"bgm":"auto","factors":{}}}}"#,
            r#"{"version":2,"bgm_candidates":[],"default":{"storm":false,"factors":{}},"areas":{"A":{"dead_hands":1,"storm":false,"bgm":"auto","factors":{}}}}"#,
            r#"{"version":2,"bgm_candidates":["BGM_A"],"default":{"storm":false,"hands":{"max_active":-1,"interval_frames":300},"factors":{}},"areas":{"A":{"dead_hands":1,"storm":false,"bgm":"auto","factors":{}}}}"#,
            r#"{"version":2,"bgm_candidates":["BGM_A"],"default":{"storm":false,"hands":{"max_active":3,"interval_frames":0},"factors":{}},"areas":{"A":{"dead_hands":1,"storm":false,"bgm":"auto","factors":{}}}}"#,
            r#"{"version":2,"bgm_candidates":["BGM_A"],"default":{"storm":false,"factors":{}},"areas":{"A":{"dead_hands":4,"storm":false,"bgm":"auto","factors":{}}}}"#,
            r#"{"version":2,"bgm_candidates":["BGM_A"],"default":{"storm":false,"factors":{}},"areas":{"A":{"dead_hands":-1,"storm":false,"bgm":"auto","factors":{}}}}"#,
            r#"{"version":2,"bgm_candidates":["BGM_A"],"default":{"storm":false,"factors":{}},"areas":{"A":{"dead_hands":0,"storm":false,"bgm":"auto","factors":{}}}}"#,
            r#"{"version":2,"bgm_candidates":["BGM_A"],"default":{"storm":false,"factors":{}},"areas":{"A":{"dead_hands":1,"cursed_by":"B","storm":false,"bgm":"auto","factors":{}},"B":{"dead_hands":1,"storm":false,"bgm":"auto","factors":{}}}}"#,
            r#"{"version":2,"bgm_candidates":["BGM_A"],"default":{"storm":false,"factors":{}},"areas":{"A":{"dead_hands":0,"cursed_by":"A","storm":false,"bgm":"auto","factors":{}}}}"#,
            r#"{"version":2,"bgm_candidates":["BGM_A"],"default":{"storm":false,"factors":{}},"areas":{"A":{"dead_hands":0,"cursed_by":"Missing","storm":false,"bgm":"auto","factors":{}}}}"#,
            r#"{"version":2,"bgm_candidates":["BGM_A"],"default":{"storm":false,"factors":{}},"areas":{"A":{"dead_hands":0,"cursed_by":"B","storm":false,"bgm":"auto","factors":{}},"B":{"dead_hands":0,"cursed_by":"A","storm":false,"bgm":"auto","factors":{}}}}"#,
            r#"{"version":2,"bgm_candidates":["BGM_A"],"default":{"storm":false,"factors":{}},"areas":{"H":{"dead_hands":1,"storm":false,"bgm":"auto","factors":{}},"L1":{"dead_hands":0,"cursed_by":"H","storm":false,"bgm":"auto","factors":{}},"L2":{"dead_hands":0,"cursed_by":"L1","storm":false,"bgm":"auto","factors":{}}}}"#,
            r#"{"version":2,"bgm_candidates":["BGM_A"],"default":{"storm":false,"factors":{}},"areas":{"A":{"dead_hands":1,"storm":false,"bgm":"BGM_Unknown","factors":{}}}}"#,
            r#"{"version":2,"bgm_candidates":["BGM_A"],"default":{"storm":false,"factors":{}},"areas":{"A":{"dead_hands":1,"storm":false,"bgm":"auto","hands":{"max_active":2,"interval_frames":0},"factors":{}}}}"#,
            r#"{"version":2,"bgm_candidates":["BGM_A"],"default":{"storm":false,"factors":{}},"areas":{"A":{"dead_hands":1,"storm":false,"bgm":"auto","factors":{},"tier_overrides":{"super":{"hemi":0.1}}}}}"#,
        ] {
            let doc: Json = json::parse(bad).unwrap();
            let err: Fail = validate_config(&doc).unwrap_err();
            assert_eq!(err.status, 400, "{bad}");
        }

        let good: &str = r#"{
            "version": 2,
            "bgm_candidates": ["BGM_A", "BGM_B"],
            "default": {"storm": false, "hands": {"max_active": 3, "interval_frames": 300}, "factors": {"hemi": 0.2}},
            "areas": {
                "Host": {
                    "label": "Host Area",
                    "maps": ["M1"],
                    "palettes": ["P1"],
                    "dead_hands": 3,
                    "storm": true,
                    "bgm": "BGM_B",
                    "hands": {"max_active": 5, "interval_frames": 180},
                    "factors": {"hemi": 0.1},
                    "tier_overrides": {"medium": {"hemi": 0.4}, "little": {"hemi": 0.7}},
                    "palette_overrides": {}
                },
                "Safe": {
                    "label": "Safe Area",
                    "maps": ["M2"],
                    "palettes": ["P2"],
                    "dead_hands": 0,
                    "cursed_by": "Host",
                    "storm": false,
                    "bgm": "auto",
                    "factors": {},
                    "tier_overrides": {},
                    "palette_overrides": {}
                }
            }
        }"#;
        let parsed: Json = json::parse(good).unwrap();
        let valid: Json = validate_config(&parsed).unwrap();
        assert_eq!(
            valid.get("areas").and_then(|a| a.get("Host")).and_then(|h| h.get("bgm")).and_then(Json::as_str),
            Some("BGM_B")
        );
        assert_eq!(
            valid.get("areas").and_then(|a| a.get("Host")).and_then(|h| h.get("hands")).and_then(|x| x.get("max_active")).and_then(Json::as_i64),
            Some(5)
        );
        assert_eq!(
            valid.get("areas").and_then(|a| a.get("Safe")).and_then(|s| s.get("cursed_by")).and_then(Json::as_str),
            Some("Host")
        );
    }

    #[test]
    fn tier_factors_matches_core_darkness_tier_factors() {
        let reply: Json = read_config(None).unwrap();
        let tf_root: &Json = reply.get("tier_factors").unwrap();
        let cfg: &Config = darkness::config().unwrap();
        for (area_key, area) in &cfg.areas {
            let area_tf: &Json = tf_root.get(area_key).unwrap();
            for (tier_name, tier) in [
                ("super", Tier::Super),
                ("medium", Tier::Medium),
                ("little", Tier::Little),
                ("normal", Tier::Normal),
            ] {
                let expected: BM<String, f32> = darkness::tier_factors(area, &cfg.default, tier);
                let got_pairs: &[(String, Json)] = area_tf.get(tier_name).and_then(Json::as_obj).unwrap();
                assert_eq!(got_pairs.len(), expected.len(), "{area_key}.{tier_name}");
                for (k, v) in &expected {
                    let got: f64 = area_tf.get(tier_name).and_then(|t| t.get(k)).and_then(Json::as_f64).unwrap();
                    assert!((got - (*v as f64)).abs() < 1e-4, "{area_key}.{tier_name}.{k}: {got} vs {v}");
                }
            }
        }

        let custom_raw: &str = r#"{
            "version": 2,
            "bgm_candidates": ["BGM_A"],
            "default": {"storm": false, "hands": {"max_active": 3, "interval_frames": 300}, "factors": {"hemi": 0.2}},
            "areas": {
                "Custom": {
                    "label": "Custom",
                    "maps": ["M"],
                    "palettes": ["P"],
                    "dead_hands": 3,
                    "storm": false,
                    "bgm": "auto",
                    "factors": {"bgdif": 0.0, "hemi": 0.2},
                    "tier_overrides": {"medium": {"hemi": 0.45}, "little": {"bgdif": 0.8}},
                    "palette_overrides": {}
                }
            }
        }"#;
        let custom_cfg: Config = darkness::parse_config(custom_raw).unwrap();
        let custom_tf: Json = computed_tier_factors(&custom_cfg);
        let c: &Json = custom_tf.get("Custom").unwrap();
        assert_eq!(c.get("super").and_then(|t| t.get("bgdif")).and_then(Json::as_f64), Some(0.0));
        assert_eq!(c.get("medium").and_then(|t| t.get("bgdif")).and_then(Json::as_f64), Some(0.0));
        assert_eq!(c.get("medium").and_then(|t| t.get("hemi")).and_then(Json::as_f64), Some(0.45));
        assert_eq!(c.get("little").and_then(|t| t.get("bgdif")).and_then(Json::as_f64), Some(0.8));
        assert_eq!(c.get("little").and_then(|t| t.get("hemi")).and_then(Json::as_f64), Some(0.52));
        assert_eq!(c.get("normal").and_then(Json::as_obj).map(<[_]>::len), Some(0));
    }

    #[test]
    fn config_navi_section_is_optional_validated_and_preserved() {
        let base: &str = r#"{"version":1,"default":{"storm":false,"factors":{"hemi":0.2}},"areas":{"A":{"storm":false,"factors":{}}}}"#;
        let without_navi: Json = validate_config(&json::parse(base).unwrap()).unwrap();
        assert!(without_navi.get("navi").is_none());

        let with_null: &str = r#"{"version":1,"navi":null,"default":{"storm":false,"factors":{}},"areas":{"A":{"storm":false,"factors":{}}}}"#;
        assert!(validate_config(&json::parse(with_null).unwrap()).unwrap().get("navi").is_none());

        let with_navi: &str = r#"{
            "version": 2,
            "bgm_candidates": ["BGM_A"],
            "navi": {
                "intensity": 500.0,
                "intensity_factor": 2.5,
                "radius": 12.5,
                "radius_factor": 1.25,
                "color": [0.2, 0.8, 1.0],
                "color_factor": [1.0, 1.0, 2.0]
            },
            "default": {"storm": false, "factors": {}},
            "areas": {"A": {"dead_hands": 1, "storm": false, "bgm": "auto", "factors": {}}}
        }"#;
        let valid: Json = validate_config(&json::parse(with_navi).unwrap()).unwrap();
        let navi: &Json = valid.get("navi").unwrap();
        assert_eq!(navi.get("intensity").and_then(Json::as_f64), Some(500.0));
        assert_eq!(navi.get("intensity_factor").and_then(Json::as_f64), Some(2.5));
        assert_eq!(navi.get("radius").and_then(Json::as_f64), Some(12.5));
        assert_eq!(navi.get("radius_factor").and_then(Json::as_f64), Some(1.25));
        assert_eq!(navi.get("color").and_then(Json::as_arr).map(<[_]>::len), Some(3));
        assert_eq!(navi.get("color_factor").and_then(Json::as_arr).map(<[_]>::len), Some(3));

        for bad in [
            r#"{"version":1,"navi":42,"default":{"storm":false,"factors":{}},"areas":{"A":{"storm":false,"factors":{}}}}"#,
            r#"{"version":1,"navi":{"unknown":1},"default":{"storm":false,"factors":{}},"areas":{"A":{"storm":false,"factors":{}}}}"#,
            r#"{"version":1,"navi":{"intensity":-0.1},"default":{"storm":false,"factors":{}},"areas":{"A":{"storm":false,"factors":{}}}}"#,
            r#"{"version":1,"navi":{"intensity":10000.1},"default":{"storm":false,"factors":{}},"areas":{"A":{"storm":false,"factors":{}}}}"#,
            r#"{"version":1,"navi":{"intensity_factor":64.1},"default":{"storm":false,"factors":{}},"areas":{"A":{"storm":false,"factors":{}}}}"#,
            r#"{"version":1,"navi":{"radius":0.0},"default":{"storm":false,"factors":{}},"areas":{"A":{"storm":false,"factors":{}}}}"#,
            r#"{"version":1,"navi":{"radius":1000.1},"default":{"storm":false,"factors":{}},"areas":{"A":{"storm":false,"factors":{}}}}"#,
            r#"{"version":1,"navi":{"radius_factor":-1},"default":{"storm":false,"factors":{}},"areas":{"A":{"storm":false,"factors":{}}}}"#,
            r#"{"version":1,"navi":{"color":[1,2]},"default":{"storm":false,"factors":{}},"areas":{"A":{"storm":false,"factors":{}}}}"#,
            r#"{"version":1,"navi":{"color":[1,2,16.1]},"default":{"storm":false,"factors":{}},"areas":{"A":{"storm":false,"factors":{}}}}"#,
            r#"{"version":1,"navi":{"color_factor":[-0.1,1,1]},"default":{"storm":false,"factors":{}},"areas":{"A":{"storm":false,"factors":{}}}}"#,
            r#"{"version":1,"navi":{"color":"1,1,1"},"default":{"storm":false,"factors":{}},"areas":{"A":{"storm":false,"factors":{}}}}"#,
        ] {
            let doc: Json = json::parse(bad).unwrap();
            assert_eq!(validate_config(&doc).unwrap_err().status, 400, "{bad}");
        }
    }

    #[test]
    fn config_actor_section_is_optional_validated_and_preserved() {
        let with_actor = |actor: &str| -> Json {
            let raw: String = format!(
                r#"{{"version":1,"actor":{actor},"default":{{"storm":false,"factors":{{}}}},"areas":{{"A":{{"storm":false,"factors":{{}}}}}}}}"#
            );
            json::parse(&raw).unwrap()
        };

        let omitted: &str = r#"{"version":1,"default":{"storm":false,"factors":{}},"areas":{"A":{"storm":false,"factors":{}}}}"#;
        assert!(validate_config(&json::parse(omitted).unwrap()).unwrap().get("actor").is_none());
        assert!(validate_config(&with_actor("null")).unwrap().get("actor").is_none());

        let doc: Json = with_actor(
            r#"{
                "Enemy_Lizalfos": {
                    "*": {"intensity_factor": 2.5, "radius_factor": 1.25},
                    "PointLight_0": {"intensity": 500.0, "radius": 12.5, "color": [0.2, 0.8, 1.0]}
                },
                "player": {"Lantern": {"color_factor": [1.0, 1.0, 2.0]}}
            }"#,
        );
        let check = |cfg: &Json| {
            let actor: &Json = cfg.get("actor").unwrap();
            assert_eq!(actor.as_obj().map(<[_]>::len), Some(2));
            let liz: &Json = actor.get("Enemy_Lizalfos").unwrap();
            assert_eq!(liz.as_obj().map(<[_]>::len), Some(2));
            let any: &Json = liz.get("*").unwrap();
            assert_eq!(any.get("intensity_factor").and_then(Json::as_f64), Some(2.5));
            assert_eq!(any.get("radius_factor").and_then(Json::as_f64), Some(1.25));
            let point: &Json = liz.get("PointLight_0").unwrap();
            assert_eq!(point.get("intensity").and_then(Json::as_f64), Some(500.0));
            assert_eq!(point.get("radius").and_then(Json::as_f64), Some(12.5));
            let color: Vec<f64> = point.get("color").and_then(Json::as_arr).unwrap().iter().filter_map(Json::as_f64).collect();
            assert_eq!(color, vec![0.2, 0.8, 1.0]);
            let lantern: &Json = actor.get("player").and_then(|p| p.get("Lantern")).unwrap();
            let tint: Vec<f64> = lantern.get("color_factor").and_then(Json::as_arr).unwrap().iter().filter_map(Json::as_f64).collect();
            assert_eq!(tint, vec![1.0, 1.0, 2.0]);
        };
        check(&validate_config(&doc).unwrap());

        let dir: PB = temp_dir("actor");
        let path: PB = dir.join(FILE);
        check(&write_config(&path, &doc).unwrap());
        check(&read_config(Some(&path)).unwrap());
        let _ = fs::remove_dir_all(&dir);

        let long_rig: String = format!(r#"{{"player":{{"{}":{{}}}}}}"#, "a".repeat(MAX_RIG_LEN + 1));
        for bad in [
            "42",
            "[]",
            r#"{"":{"*":{"radius":1.0}}}"#,
            r#"{"  ":{"*":{"radius":1.0}}}"#,
            r#"{"bad\nkey":{"*":{"radius":1.0}}}"#,
            r#"{"player":42}"#,
            r#"{"player":{"":{"radius":1.0}}}"#,
            r#"{"player":{"bad\nrig":{"radius":1.0}}}"#,
            long_rig.as_str(),
            r#"{"player":{"*":42}}"#,
            r#"{"player":{"*":{"unknown":1}}}"#,
            r#"{"player":{"*":{"intensity":-0.1}}}"#,
            r#"{"player":{"*":{"intensity_factor":64.1}}}"#,
            r#"{"player":{"*":{"radius":0.0}}}"#,
            r#"{"player":{"*":{"color":[1,2]}}}"#,
            r#"{"player":{"*":{"color_factor":[1,2,16.1]}}}"#,
        ] {
            assert_eq!(validate_config(&with_actor(bad)).unwrap_err().status, 400, "{bad}");
        }
    }

    #[test]
    fn locational_light_patch_validators_and_argv_builders() {
        assert!(valid_actor_key("target", false));
        assert!(valid_actor_key("player", false));
        assert!(valid_actor_key("12.345", false));
        assert!(!valid_actor_key("all", false));
        assert!(valid_actor_key("all", true));
        assert!(!valid_actor_key("", true));
        assert!(!valid_actor_key("12.", true));
        assert!(!valid_actor_key(".34", true));
        assert!(!valid_actor_key("abc.123", true));
        assert!(!valid_actor_key("target ", true));

        assert!(valid_rig("*"));
        assert!(valid_rig("PointLight_0"));
        assert!(valid_rig(&"a".repeat(64)));
        assert!(!valid_rig(""));
        assert!(!valid_rig("   "));
        assert!(!valid_rig(&"a".repeat(65)));
        assert!(!valid_rig("bad\nrig"));
        assert!(!valid_rig("bad\x07rig"));

        for bad in [
            r#"{}"#,
            r#"{"intensity":null}"#,
            r#"{"intensity":-1}"#,
            r#"{"intensity":10001}"#,
            r#"{"intensity_factor":65}"#,
            r#"{"radius":0}"#,
            r#"{"radius":1001}"#,
            r#"{"radius_factor":-0.5}"#,
            r#"{"color":[1,2]}"#,
            r#"{"color":"1,2"}"#,
            r#"{"color":"1,2,17"}"#,
            r#"{"color_factor":[0,0,-1]}"#,
        ] {
            let j: Json = json::parse(bad).unwrap();
            assert_eq!(parse_light_patch(&j).unwrap_err().status, 400, "{bad}");
        }

        let p_arr: LightPatch = parse_light_patch(
            &json::parse(r#"{"intensity":120,"radius":8.5,"color":[0.5,1,2],"color_factor":"1,0.5,0"}"#).unwrap(),
        )
        .unwrap();
        assert_eq!(p_arr.intensity, Some(120.0));
        assert_eq!(p_arr.radius, Some(8.5));
        assert_eq!(p_arr.color, Some([0.5, 1.0, 2.0]));
        assert_eq!(p_arr.color_factor, Some([1.0, 0.5, 0.0]));

        assert_eq!(args_navi_get(), vec!["light", "navi", "get"]);
        assert_eq!(args_navi_reset(), vec!["light", "navi", "reset"]);
        assert_eq!(
            args_navi_set(&p_arr),
            vec![
                "light",
                "navi",
                "set",
                "--intensity",
                "120",
                "--radius",
                "8.5",
                "--color",
                "0.5,1,2",
                "--color-factor",
                "1,0.5,0",
            ]
        );

        let p_fac: LightPatch = parse_light_patch(
            &json::parse(r#"{"intensity_factor":3,"radius_factor":1.5}"#).unwrap(),
        )
        .unwrap();
        assert_eq!(args_actor_get("target"), vec!["light", "actor", "get", "--key", "target"]);
        assert_eq!(args_actor_get("player"), vec!["light", "actor", "get", "--key", "player"]);
        assert_eq!(args_actor_reset(None), vec!["light", "actor", "reset"]);
        assert_eq!(args_actor_reset(Some("all")), vec!["light", "actor", "reset", "--key", "all"]);
        assert_eq!(
            args_actor_set("12.34", Some("Point_0"), &p_fac),
            vec![
                "light",
                "actor",
                "set",
                "--key",
                "12.34",
                "--rig",
                "Point_0",
                "--intensity-factor",
                "3",
                "--radius-factor",
                "1.5",
            ]
        );
        assert_eq!(
            args_actor_set("player", None, &p_fac),
            vec![
                "light",
                "actor",
                "set",
                "--key",
                "player",
                "--intensity-factor",
                "3",
                "--radius-factor",
                "1.5",
            ]
        );
    }
}
