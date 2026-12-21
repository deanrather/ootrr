use std::collections::{BTreeMap as BM, BTreeSet as BS};
use std::fmt::Write as W;
use std::sync::OnceLock as Once;

use crate::byml::{Byml, Node};
use crate::difficulty::hook;
use crate::error::{Error, Res};
use crate::json::{self as js, Json};
use crate::qol::Have;
use crate::rng::Rng;
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::staging::Out;
use crate::zs;

const CONFIG_JSON: &str = include_str!("../../../../data/darkness_config.json");

pub const PALETTES: &str = "Pack/EnvPalette.pack.zs";
pub const PALETTE_DIRS: [&str; 3] = [
    "WorldMgr/ResEnvPalette/",
    "WorldMgr/ResFixedEnvPalette/",
    "WorldMgr/ResEnvPaletteAreaUnique/",
];
pub const EXCLUDED_PREFIXES: [&str; 8] = [
    "Parent_",
    "Default.",
    "Dm_",
    "Demo_",
    "SageRoom",
    "EnemyMuseum",
    "BossRush",
    "FinalBattleField",
];
pub const EXPOSURE: &str = "ExposureValue";
pub const STORM: &str = "Work/WorldMgr/ResWeatherInfluenceParam/Thunderstorm.game__wm__ResWeatherInfluenceParam.gyml";
pub const WEATHER: &str = "WeatherData";
pub const WEATHER_FILE: &str = "WeatherFileName";
pub const MIN_FACTOR: f32 = 0.0;
pub const MAX_FACTOR: f32 = 16.0;
pub const FACTOR_KEYS: [&str; 18] = [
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

#[derive(Clone, Debug, PartialEq)]
pub struct DefaultConfig {
    pub storm: bool,
    pub factors: BM<String, f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AreaConfig {
    pub label: String,
    pub maps: Vec<String>,
    pub palettes: Vec<String>,
    pub storm: bool,
    pub factors: BM<String, f32>,
    pub palette_overrides: BM<String, BM<String, f32>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub version: i64,
    pub default: DefaultConfig,
    pub areas: BM<String, AreaConfig>,
}

enum Target {
    Scalar(&'static [&'static str]),
    Rgb(&'static str),
    NestedScalar(&'static str, &'static str),
    NestedRgb(&'static str, &'static str),
}

fn bad(m: &str) -> Error {
    Error::Msg(format!("extra darkness: {m}"))
}

fn target_of(key: &str) -> Option<Target> {
    match key {
        "bgdif" => Some(Target::Scalar(&["BgDifIntensity"])),
        "skysun" => Some(Target::Scalar(&["SkySunColorIntensity"])),
        "hemi" => Some(Target::Scalar(&["HemiLightIntensity"])),
        "ambient" => Some(Target::Scalar(&["AmbientIntensity"])),
        "skybounce" => Some(Target::Scalar(&["SkyLightBounceScale"])),
        "skyadhoc" => Some(Target::Scalar(&["SkyLightAdhocScale"])),
        "fogcolor" => Some(Target::Rgb("FogColor")),
        "vfogmainlight" => Some(Target::Scalar(&["VolumeFogMainLightScale", "VFMainLightScale"])),
        "vfog1emission" => Some(Target::NestedScalar("VolumeFogParams1", "EmissionDensity")),
        "vfog2emission" => Some(Target::NestedScalar("VolumeFogParams2", "EmissionDensity")),
        "vfog1emissioncolor" => Some(Target::NestedRgb("VolumeFogParams1", "EmissionColor")),
        "vfog2emissioncolor" => Some(Target::NestedRgb("VolumeFogParams2", "EmissionColor")),
        "vfog1mie" => Some(Target::NestedScalar("VolumeFogParams1", "MieDensity")),
        "vfog2mie" => Some(Target::NestedScalar("VolumeFogParams2", "MieDensity")),
        "vfog1near" => Some(Target::NestedScalar("VolumeFogParams1", "NearDensity")),
        "vfog2near" => Some(Target::NestedScalar("VolumeFogParams2", "NearDensity")),
        "vfog1far" => Some(Target::NestedScalar("VolumeFogParams1", "FarDensity")),
        "vfog2far" => Some(Target::NestedScalar("VolumeFogParams2", "FarDensity")),
        _ => None,
    }
}

fn parse_factor(k: &str, v: &Json) -> Res<f32> {
    if !FACTOR_KEYS.contains(&k) {
        return Err(bad(&format!("unknown factor key {k}")));
    }
    let n: f64 = match v {
        Json::Int(x) => *x as f64,
        Json::Num(x) => *x,
        _ => return Err(bad(&format!("factor {k} must be a number"))),
    };
    if !n.is_finite() || n < MIN_FACTOR as f64 || n > MAX_FACTOR as f64 {
        return Err(bad(&format!("factor {k} value {n} is outside {MIN_FACTOR} to {MAX_FACTOR}")));
    }
    Ok(n as f32)
}

fn parse_factors(j: &Json) -> Res<BM<String, f32>> {
    let pairs: &[(String, Json)] = j.as_obj().ok_or_else(|| bad("factors must be an object"))?;
    let mut out: BM<String, f32> = BM::new();
    for (k, v) in pairs {
        out.insert(k.clone(), parse_factor(k, v)?);
    }
    Ok(out)
}

fn parse_str_list(j: &Json, field: &str) -> Res<Vec<String>> {
    let arr: &[Json] = j.as_arr().ok_or_else(|| bad(&format!("{field} must be an array")))?;
    let mut out: Vec<String> = Vec::with_capacity(arr.len());
    for x in arr {
        let s: &str = x.as_str().ok_or_else(|| bad(&format!("{field} entries must be strings")))?;
        out.push(s.to_string());
    }
    Ok(out)
}

pub fn parse_config(raw: &str) -> Res<Config> {
    let root: Json = js::parse(raw)?;
    let version: i64 = root.get("version").and_then(Json::as_i64).ok_or_else(|| bad("missing version"))?;
    if version != 1 {
        return Err(bad(&format!("unsupported version {version}")));
    }
    let def_j: &Json = root.get("default").ok_or_else(|| bad("missing default"))?;
    let def_storm: bool = def_j.get("storm").and_then(Json::as_bool).unwrap_or(false);
    let def_factors: BM<String, f32> = match def_j.get("factors") {
        Some(f) => parse_factors(f)?,
        None => BM::new(),
    };
    let areas_pairs: &[(String, Json)] = root.get("areas").and_then(Json::as_obj).ok_or_else(|| bad("missing areas"))?;
    if areas_pairs.is_empty() {
        return Err(bad("areas must not be empty"));
    }
    let mut areas: BM<String, AreaConfig> = BM::new();
    for (k, v) in areas_pairs {
        let label: String = v.get("label").and_then(Json::as_str).unwrap_or(k.as_str()).to_string();
        let maps: Vec<String> = match v.get("maps") {
            Some(m) => parse_str_list(m, "maps")?,
            None => Vec::new(),
        };
        let palettes: Vec<String> = match v.get("palettes") {
            Some(p) => parse_str_list(p, "palettes")?,
            None => Vec::new(),
        };
        let storm: bool = v.get("storm").and_then(Json::as_bool).unwrap_or(def_storm);
        let factors: BM<String, f32> = match v.get("factors") {
            Some(f) => parse_factors(f)?,
            None => BM::new(),
        };
        let mut palette_overrides: BM<String, BM<String, f32>> = BM::new();
        if let Some(ov) = v.get("palette_overrides") {
            let ov_pairs: &[(String, Json)] = ov.as_obj().ok_or_else(|| bad("palette_overrides must be an object"))?;
            for (pk, pv) in ov_pairs {
                palette_overrides.insert(pk.clone(), parse_factors(pv)?);
            }
        }
        areas.insert(k.clone(), AreaConfig { label, maps, palettes, storm, factors, palette_overrides });
    }
    Ok(Config { version, default: DefaultConfig { storm: def_storm, factors: def_factors }, areas })
}

pub fn config() -> Res<&'static Config> {
    static CFG: Once<Result<Config, String>> = Once::new();
    match CFG.get_or_init(|| parse_config(CONFIG_JSON).map_err(|e| e.to_string())) {
        Ok(c) => Ok(c),
        Err(e) => Err(Error::Msg(e.clone())),
    }
}

pub fn area_count(level: i64, total: usize) -> usize {
    if level <= 0 || total == 0 {
        return 0;
    }
    if level >= 10 {
        return total;
    }
    ((total * level as usize) + 5) / 10
}

pub fn select_areas(seed: &str, level: i64, cfg: &Config) -> Vec<String> {
    let n: usize = area_count(level, cfg.areas.len());
    if n == 0 {
        return Vec::new();
    }
    let mut keys: Vec<String> = cfg.areas.keys().cloned().collect();
    if n >= keys.len() {
        return keys;
    }
    let mut r: Rng = Rng::from_text(&format!("{seed} extra_darkness"));
    r.shuffle(&mut keys);
    keys.truncate(n);
    keys.sort();
    keys
}

pub fn note(level: i64) -> String {
    let total: usize = config().map_or(0, |c| c.areas.len());
    let n: usize = area_count(level, total);
    format!("Extra Darkness {level}/10: {n} of {total} areas are plunged into darkness with stormy skies outdoors.")
}

pub fn spoiler(seed: &str, level: i64) -> Res<String> {
    let cfg: &Config = config()?;
    let picked: Vec<String> = select_areas(seed, level, cfg);
    if picked.is_empty() {
        return Ok(String::new());
    }
    let mut out: String = String::new();
    let _ = writeln!(out, "Extra Darkness, {} areas darkened", picked.len());
    for k in &picked {
        if let Some(a) = cfg.areas.get(k) {
            let _ = writeln!(out, "  {k} ({})", a.label);
        } else {
            let _ = writeln!(out, "  {k}");
        }
    }
    Ok(out)
}

pub fn weather_file(map: &str) -> String {
    format!("WorldMgr/WorldParam/{map}.game__wm__WorldParam.bgyml")
}

pub fn sources() -> Vec<String> {
    let mut out: BS<String> = BS::new();
    out.insert(PALETTES.to_string());
    if let Ok(cfg) = config() {
        for a in cfg.areas.values() {
            if a.storm {
                for m in &a.maps {
                    out.insert(weather_file(m));
                }
            }
        }
    }
    out.into_iter().collect()
}

pub fn is_excluded(entry_name: &str) -> bool {
    let Some(stem) = PALETTE_DIRS.iter().find_map(|d| entry_name.strip_prefix(d)) else {
        return true;
    };
    EXCLUDED_PREFIXES.iter().any(|p| stem.starts_with(p))
}

fn stem_of(entry_name: &str) -> &str {
    let file: &str = entry_name.rsplit('/').next().unwrap_or(entry_name);
    file.split('.').next().unwrap_or(file)
}

fn parent_entry_name(p: &str) -> String {
    let trimmed: &str = p.strip_prefix("Work/").unwrap_or(p);
    match trimmed.strip_suffix(".gyml") {
        Some(base) => format!("{base}.bgyml"),
        None => trimmed.to_string(),
    }
}

fn resolve_field(orig: &BM<String, Byml>, name: &str, key: &str, depth: usize) -> Option<Node> {
    if depth > 16 {
        return None;
    }
    let b: &Byml = orig.get(name)?;
    if let Some(v) = b.root.get(key) {
        return Some(v.clone());
    }
    let p: &str = b.root.get("$parent").and_then(Node::as_str)?;
    let pname: String = parent_entry_name(p);
    resolve_field(orig, &pname, key, depth + 1)
}

fn resolve_nested(orig: &BM<String, Byml>, name: &str, parent_key: &str, sub_key: &str, depth: usize) -> Option<Node> {
    if depth > 16 {
        return None;
    }
    let b: &Byml = orig.get(name)?;
    if let Some(v) = b.root.get(parent_key).and_then(|n| n.get(sub_key)) {
        return Some(v.clone());
    }
    let p: &str = b.root.get("$parent").and_then(Node::as_str)?;
    let pname: String = parent_entry_name(p);
    resolve_nested(orig, &pname, parent_key, sub_key, depth + 1)
}

fn scale_f32(n: &Node, f: f32) -> Option<Node> {
    match n {
        Node::F32(v) => Some(Node::F32(*v * f)),
        _ => None,
    }
}

fn scale_rgb(n: &Node, f: f32) -> Option<Node> {
    let Node::Map(m) = n else {
        return None;
    };
    let mut out: Vec<(String, Node)> = Vec::with_capacity(m.len());
    let mut hit: bool = false;
    for (k, v) in m {
        if matches!(k.as_str(), "R" | "G" | "B")
            && let Node::F32(x) = v
        {
            out.push((k.clone(), Node::F32(*x * f)));
            hit = true;
        } else {
            out.push((k.clone(), v.clone()));
        }
    }
    if hit { Some(Node::Map(out)) } else { None }
}

fn set_nested(orig: &BM<String, Byml>, name: &str, target: &mut Byml, pk: &str, sk: &str, val: Node) -> bool {
    if target.root.get(pk).is_none() {
        let base: Node = resolve_field(orig, name, pk, 0).unwrap_or_else(|| Node::Map(Vec::new()));
        target.root.set(pk, base);
    }
    match target.root.get_mut(pk) {
        Some(sub) => sub.set(sk, val),
        None => false,
    }
}

fn apply_factors(orig: &BM<String, Byml>, name: &str, target: &mut Byml, factors: &BM<String, f32>) -> usize {
    let mut n: usize = 0;
    for (fk, fv) in factors {
        if (*fv - 1.0).abs() < 1e-6 {
            continue;
        }
        let Some(t) = target_of(fk) else {
            continue;
        };
        match t {
            Target::Scalar(keys) => {
                for k in keys {
                    if *k == EXPOSURE {
                        continue;
                    }
                    if let Some(base) = resolve_field(orig, name, k, 0)
                        && let Some(scaled) = scale_f32(&base, *fv)
                    {
                        target.root.set(k, scaled);
                        n += 1;
                    }
                }
            }
            Target::Rgb(k) => {
                if let Some(base) = resolve_field(orig, name, k, 0)
                    && let Some(scaled) = scale_rgb(&base, *fv)
                {
                    target.root.set(k, scaled);
                    n += 1;
                }
            }
            Target::NestedScalar(pk, sk) => {
                if let Some(base) = resolve_nested(orig, name, pk, sk, 0)
                    && let Some(scaled) = scale_f32(&base, *fv)
                    && set_nested(orig, name, target, pk, sk, scaled)
                {
                    n += 1;
                }
            }
            Target::NestedRgb(pk, sk) => {
                if let Some(base) = resolve_nested(orig, name, pk, sk, 0)
                    && let Some(scaled) = scale_rgb(&base, *fv)
                    && set_nested(orig, name, target, pk, sk, scaled)
                {
                    n += 1;
                }
            }
        }
    }
    n
}

fn matching_area<'a>(entry_name: &str, selected: &[String], cfg: &'a Config) -> Option<&'a AreaConfig> {
    let file: &str = entry_name.rsplit('/').next().unwrap_or(entry_name);
    for ak in selected {
        if let Some(a) = cfg.areas.get(ak)
            && a.palettes.iter().any(|p| file.starts_with(p.as_str()))
        {
            return Some(a);
        }
    }
    None
}

fn effective_factors(entry_name: &str, area: &AreaConfig, cfg: &Config) -> BM<String, f32> {
    let mut eff: BM<String, f32> = if area.factors.is_empty() {
        cfg.default.factors.clone()
    } else {
        area.factors.clone()
    };
    let stem: &str = stem_of(entry_name);
    let file: &str = entry_name.rsplit('/').next().unwrap_or(entry_name);
    for (pat, ov) in &area.palette_overrides {
        if stem == pat.as_str() || file.starts_with(pat.as_str()) {
            for (k, v) in ov {
                eff.insert(k.clone(), *v);
            }
        }
    }
    eff
}

pub fn edit_pack_entries(es: &mut [Entry], selected: &[String], cfg: &Config) -> Res<usize> {
    let mut orig: BM<String, Byml> = BM::new();
    for e in es.iter() {
        if PALETTE_DIRS.iter().any(|d| e.name.starts_with(d)) {
            orig.insert(e.name.clone(), Byml::parse(&e.data)?);
        }
    }
    let mut total: usize = 0;
    for e in es.iter_mut() {
        if is_excluded(&e.name) {
            continue;
        }
        let Some(area) = matching_area(&e.name, selected, cfg) else {
            continue;
        };
        let Some(base) = orig.get(&e.name) else {
            continue;
        };
        let eff: BM<String, f32> = effective_factors(&e.name, area, cfg);
        let mut y: Byml = base.clone();
        let n: usize = apply_factors(&orig, &e.name, &mut y, &eff);
        if n > 0 {
            e.data = y.write()?;
            total += n;
        }
    }
    Ok(total)
}

pub fn storm(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let only: Node = Node::Map(vec![(WEATHER_FILE.to_string(), Node::Str(STORM.to_string()))]);
    if !y.root.set(WEATHER, only) {
        return Err(bad("expected a table in WorldParam"));
    }
    y.write()
}

pub fn stage(rf: &mut Romfs, have: Have, seed: &str, level: i64, notes: &mut Vec<String>) -> Res<Vec<Out>> {
    let cfg: &Config = config()?;
    let selected: Vec<String> = select_areas(seed, level, cfg);
    if selected.is_empty() {
        return Ok(Vec::new());
    }
    let mut outs: Vec<Out> = Vec::new();
    let (z, old, mut es): (Vec<u8>, usize, Vec<Entry>) = hook::opened(rf, have, PALETTES)?;
    let changed: usize = edit_pack_entries(&mut es, &selected, cfg)?;
    if changed == 0 {
        return Err(bad("no light value was found to darken"));
    }
    let out: Vec<u8> = sarc::write(&es)?;
    outs.push(Out { path: PALETTES.to_string(), old, new: out.len(), z: zs::compress_raw(&out, zs::dict_of(&z))? });
    let mut storm_maps: BS<String> = BS::new();
    for ak in &selected {
        if let Some(a) = cfg.areas.get(ak)
            && a.storm
        {
            for m in &a.maps {
                storm_maps.insert(m.clone());
            }
        }
    }
    let mut storms: usize = 0;
    for map in &storm_maps {
        let wf: String = weather_file(map);
        let raw_opt: Option<Vec<u8>> = match have(&wf) {
            Some(b) => Some(b),
            None => rf.read_opt(&wf)?,
        };
        if let Some(raw) = raw_opt {
            let next: Vec<u8> = storm(&raw)?;
            outs.push(Out { path: wf, old: raw.len(), new: next.len(), z: next });
            storms += 1;
        }
    }
    notes.push(format!("Extra Darkness: darkened {} areas ({changed} palette fields, {storms} stormy maps).", selected.len()));
    Ok(outs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_byml(entries: Vec<(&str, Node)>) -> Vec<u8> {
        let mut m: Vec<(String, Node)> = entries.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        m.sort_by(|a, b| a.0.cmp(&b.0));
        Byml { root: Node::Map(m), version: 7, big: false }.write().unwrap()
    }

    fn rgb(r: f32, g: f32, b: f32, a: f32) -> Node {
        Node::Map(vec![
            ("A".to_string(), Node::F32(a)),
            ("B".to_string(), Node::F32(b)),
            ("G".to_string(), Node::F32(g)),
            ("R".to_string(), Node::F32(r)),
        ])
    }

    #[test]
    fn embedded_config_parses_and_validates_bounds() {
        let cfg: &Config = config().unwrap();
        assert_eq!(cfg.version, 1);
        assert!(cfg.areas.len() >= 5);
        for k in ["KokiriForest", "KakarikoVillage", "Graveyard", "HyruleField", "DodongosCavern"] {
            assert!(cfg.areas.contains_key(k), "missing area {k}");
        }
        assert!(parse_config(r#"{"version":1,"default":{"storm":false,"factors":{"bgdif":17.0}},"areas":{"A":{"maps":[],"palettes":[]}}}"#).is_err());
        assert!(parse_config(r#"{"version":1,"default":{"storm":false,"factors":{"bgdif":-0.1}},"areas":{"A":{"maps":[],"palettes":[]}}}"#).is_err());
        assert!(parse_config(r#"{"version":1,"default":{"storm":false,"factors":{"bogus":0.5}},"areas":{"A":{"maps":[],"palettes":[]}}}"#).is_err());
    }

    #[test]
    fn select_areas_is_deterministic_and_matches_slider_share() {
        let cfg: &Config = config().unwrap();
        let total: usize = cfg.areas.len();
        assert!(select_areas("seed-a", 0, cfg).is_empty());
        let all: Vec<String> = select_areas("seed-a", 10, cfg);
        assert_eq!(all.len(), total);
        let half_a: Vec<String> = select_areas("seed-a", 5, cfg);
        let half_b: Vec<String> = select_areas("seed-a", 5, cfg);
        assert_eq!(half_a, half_b);
        assert_eq!(half_a.len(), (total * 5 + 5) / 10);
        let other: Vec<String> = select_areas("seed-b", 5, cfg);
        assert_eq!(other.len(), half_a.len());
        assert_ne!(half_a, other);
    }

    #[test]
    fn excluded_palettes_and_shared_parents_are_never_darkened() {
        for p in [
            "WorldMgr/ResEnvPalette/Parent_Field.game__wm__ResEnvPalette.bgyml",
            "WorldMgr/ResEnvPalette/Parent_Dungeon.game__wm__ResEnvPalette.bgyml",
            "WorldMgr/ResEnvPalette/Default.game__wm__ResEnvPalette.bgyml",
            "WorldMgr/ResEnvPalette/Dm_Kokiri_0050.game__wm__ResEnvPalette.bgyml",
            "WorldMgr/ResEnvPalette/Demo_Tapestry.game__wm__ResEnvPalette.bgyml",
            "WorldMgr/ResEnvPalette/SageRoom.game__wm__ResEnvPalette.bgyml",
            "WorldMgr/ResEnvPalette/EnemyMuseum.game__wm__ResEnvPalette.bgyml",
            "WorldMgr/ResEnvPalette/BossRushIntervalRoom.game__wm__ResEnvPalette.bgyml",
            "WorldMgr/ResEnvPalette/FinalBattleField.game__wm__ResEnvPalette.bgyml",
            "WorldMgr/ResEnvPaletteTimeTable/MainField_Bluesky.game__wm__ResEnvPaletteTimeTable.bgyml",
        ] {
            assert!(is_excluded(p), "should exclude {p}");
        }
        assert!(!is_excluded("WorldMgr/ResEnvPalette/KokiriForest_Noon.game__wm__ResEnvPalette.bgyml"));
        assert!(!is_excluded("WorldMgr/ResFixedEnvPalette/DodongoCavern.game__wm__ResFixedEnvPaletteParam.bgyml"));
        assert!(!is_excluded("WorldMgr/ResEnvPaletteAreaUnique/KokiriForest.game__wm__ResEnvPaletteAreaUnique.bgyml"));
    }

    #[test]
    fn parent_resolution_scales_only_selected_children_and_leaves_exposure_untouched() {
        let cfg: &Config = config().unwrap();
        let parent_name: String = "WorldMgr/ResEnvPalette/Parent_Dungeon.game__wm__ResEnvPalette.bgyml".to_string();
        let child_dark: String = "WorldMgr/ResEnvPalette/DodongoCavern.game__wm__ResEnvPalette.bgyml".to_string();
        let child_untouched: String = "WorldMgr/ResEnvPalette/DekuTree.game__wm__ResEnvPalette.bgyml".to_string();
        let parent_raw: Vec<u8> = mk_byml(vec![
            ("BgDifIntensity", Node::F32(2.0)),
            ("ExposureValue", Node::F32(1.25)),
            ("FogColor", rgb(0.5, 0.4, 0.2, 1.0)),
            ("HemiLightIntensity", Node::F32(1.0)),
            ("VolumeFogMainLightScale", Node::F32(0.8)),
        ]);
        let child_raw: Vec<u8> = mk_byml(vec![
            ("$parent", Node::Str("Work/WorldMgr/ResEnvPalette/Parent_Dungeon.game__wm__ResEnvPalette.gyml".to_string())),
            ("ExposureValue", Node::F32(1.5)),
        ]);
        let mut es: Vec<Entry> = vec![
            Entry { name: parent_name.clone(), data: parent_raw.clone() },
            Entry { name: child_dark.clone(), data: child_raw.clone() },
            Entry { name: child_untouched.clone(), data: child_raw.clone() },
        ];
        let selected: Vec<String> = vec!["DodongosCavern".to_string()];
        let changed: usize = edit_pack_entries(&mut es, &selected, cfg).unwrap();
        assert!(changed > 0);
        assert_eq!(es[0].data, parent_raw);
        assert_eq!(es[2].data, child_raw);
        let got: Byml = Byml::parse(&es[1].data).unwrap();
        assert_eq!(got.root.get(EXPOSURE), Some(&Node::F32(1.5)));
        assert_eq!(got.root.get("BgDifIntensity"), Some(&Node::F32(0.0)));
        assert_eq!(got.root.get("HemiLightIntensity"), Some(&Node::F32(0.12)));
        let fc: &Node = got.root.get("FogColor").unwrap();
        assert_eq!(fc.get("A"), Some(&Node::F32(1.0)));
        assert_eq!(fc.get("R"), Some(&Node::F32(0.1)));
    }

    #[test]
    fn real_romfs_darkness_stage_preserves_parents_and_exposure() {
        let dir: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !dir.is_dir() {
            return;
        }
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let orig_pack: Vec<u8> = rf.read_zs(PALETTES).unwrap();
        let orig_es: Vec<Entry> = sarc::parse(&orig_pack).unwrap();
        let mut orig_by_name: BM<String, Vec<u8>> = BM::new();
        for e in &orig_es {
            orig_by_name.insert(e.name.clone(), e.data.clone());
        }
        let mut zero_notes: Vec<String> = Vec::new();
        assert!(stage(&mut rf, &|_| None, "dark-romfs-test", 0, &mut zero_notes).unwrap().is_empty());
        assert!(zero_notes.is_empty());
        let mut notes: Vec<String> = Vec::new();
        let outs: Vec<Out> = stage(&mut rf, &|_| None, "dark-romfs-test", 10, &mut notes).unwrap();
        assert!(!outs.is_empty());
        assert!(!notes.is_empty());
        let pack_out: &Out = outs.iter().find(|o| o.path == PALETTES).unwrap();
        let new_es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&pack_out.z).unwrap()).unwrap();
        let mut modified: usize = 0;
        for e in &new_es {
            let old: &Vec<u8> = orig_by_name.get(&e.name).unwrap();
            if is_excluded(&e.name) {
                assert_eq!(&e.data, old, "excluded palette mutated: {}", e.name);
            } else if &e.data != old {
                modified += 1;
                let a: Byml = Byml::parse(old).unwrap();
                let b: Byml = Byml::parse(&e.data).unwrap();
                assert_eq!(a.root.get(EXPOSURE), b.root.get(EXPOSURE), "ExposureValue changed in {}", e.name);
            }
        }
        assert!(modified > 0);
        let hf: String = weather_file("HyruleField_Child");
        let wp_out: &Out = outs.iter().find(|o| o.path == hf).unwrap();
        let wet: Byml = Byml::parse(&wp_out.z).unwrap();
        assert_eq!(wet.root.get(WEATHER).and_then(|w| w.get(WEATHER_FILE)).and_then(Node::as_str), Some(STORM));
    }

    #[test]
    fn spoiler_and_note_use_same_selection() {
        let cfg: &Config = config().unwrap();
        let picked: Vec<String> = select_areas("spoiler-seed", 5, cfg);
        let sp: String = spoiler("spoiler-seed", 5).unwrap();
        assert!(sp.contains(&format!("Extra Darkness, {} areas darkened", picked.len())));
        for k in &picked {
            assert!(sp.contains(k), "spoiler missing {k}");
        }
        assert!(spoiler("spoiler-seed", 0).unwrap().is_empty());
        let nt: String = note(5);
        assert!(nt.contains("Extra Darkness 5/10"));
        assert!(!nt.contains(';') && !nt.contains('\u{2014}'));
    }

    #[test]
    fn customized_area_does_not_inherit_omitted_default_factors() {
        let cfg: &Config = config().unwrap();
        let mut custom: AreaConfig = cfg.areas.get("KokiriForest").unwrap().clone();
        custom.factors.clear();
        custom.factors.insert("bgdif".to_string(), 0.0);
        let eff: BM<String, f32> = effective_factors("WorldMgr/ResEnvPalette/KokiriForest_Noon.game__wm__ResEnvPalette.bgyml", &custom, cfg);
        assert_eq!(eff.get("bgdif").copied(), Some(0.0));
        assert!(eff.get("hemi").is_none());
        assert!(eff.get("fogcolor").is_none());
    }

    #[test]
    fn ganon_castle_exterior_does_not_match_inside_ganon_castle() {
        let cfg: &Config = config().unwrap();
        let sel: Vec<String> = vec!["GanonsCastleExterior".to_string()];
        let inside: &str = "WorldMgr/ResEnvPalette/InsideGanonCastle_01.game__wm__ResEnvPalette.bgyml";
        assert!(matching_area(inside, &sel, cfg).is_none());
        let outside: &str = "WorldMgr/ResEnvPalette/GanonCastle_Noon.game__wm__ResEnvPalette.bgyml";
        assert!(matching_area(outside, &sel, cfg).is_some());
    }
}
