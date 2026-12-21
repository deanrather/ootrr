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
pub const MAX_DEAD_HANDS: u8 = 3;
pub const BGM_AUTO: &str = "auto";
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

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Tier {
    Super,
    Medium,
    Little,
    Normal,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HandsConfig {
    pub max_active: u32,
    pub interval_frames: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DefaultConfig {
    pub storm: bool,
    pub hands: HandsConfig,
    pub factors: BM<String, f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AreaConfig {
    pub label: String,
    pub maps: Vec<String>,
    pub palettes: Vec<String>,
    pub dead_hands: u8,
    pub cursed_by: Option<String>,
    pub storm: bool,
    pub bgm: String,
    pub hands: Option<HandsConfig>,
    pub factors: BM<String, f32>,
    pub tier_overrides: BM<String, BM<String, f32>>,
    pub palette_overrides: BM<String, BM<String, f32>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub version: i64,
    pub bgm_candidates: Vec<String>,
    pub default: DefaultConfig,
    pub areas: BM<String, AreaConfig>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MapPlan {
    pub area: String,
    pub map: String,
    pub is_host: bool,
    pub host_area: String,
    pub host_maps: Vec<String>,
    pub dead_hands: u8,
    pub storm: bool,
    pub bgm: String,
    pub hands: HandsConfig,
    pub flags: Vec<String>,
    pub palettes: BM<Tier, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DarknessPlan {
    pub host_areas: Vec<String>,
    pub linked_areas: Vec<String>,
    pub maps: BM<String, MapPlan>,
    pub flags: Vec<String>,
}

impl DarknessPlan {
    pub fn empty() -> Self {
        Self {
            host_areas: Vec::new(),
            linked_areas: Vec::new(),
            maps: BM::new(),
            flags: Vec::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.host_areas.is_empty()
    }

    pub fn all_areas(&self) -> Vec<String> {
        let mut s: BS<String> = BS::new();
        for a in &self.host_areas {
            s.insert(a.clone());
        }
        for a in &self.linked_areas {
            s.insert(a.clone());
        }
        s.into_iter().collect()
    }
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
        if s.trim().is_empty() {
            return Err(bad(&format!("{field} entries must not be empty")));
        }
        out.push(s.to_string());
    }
    Ok(out)
}

fn parse_hands(j: &Json, field: &str) -> Res<HandsConfig> {
    if j.as_obj().is_none() {
        return Err(bad(&format!("{field} must be an object")));
    }
    let raw_max: i64 = j
        .get("max_active")
        .and_then(Json::as_i64)
        .ok_or_else(|| bad(&format!("{field}.max_active must be an integer")))?;
    let max_active: u32 = u32::try_from(raw_max)
        .map_err(|_| bad(&format!("{field}.max_active must be non-negative")))?;
    let raw_int: i64 = j
        .get("interval_frames")
        .and_then(Json::as_i64)
        .ok_or_else(|| bad(&format!("{field}.interval_frames must be an integer")))?;
    if raw_int <= 0 {
        return Err(bad(&format!("{field}.interval_frames must be positive")));
    }
    let interval_frames: u32 = u32::try_from(raw_int)
        .map_err(|_| bad(&format!("{field}.interval_frames is out of range")))?;
    Ok(HandsConfig { max_active, interval_frames })
}

fn parse_tier_overrides(j: &Json, area_key: &str) -> Res<BM<String, BM<String, f32>>> {
    let pairs: &[(String, Json)] = j
        .as_obj()
        .ok_or_else(|| bad(&format!("areas.{area_key}.tier_overrides must be an object")))?;
    let mut out: BM<String, BM<String, f32>> = BM::new();
    for (k, v) in pairs {
        if !matches!(k.as_str(), "medium" | "little") {
            return Err(bad(&format!("areas.{area_key}.tier_overrides has invalid tier {k}")));
        }
        out.insert(k.clone(), parse_factors(v)?);
    }
    Ok(out)
}

pub fn parse_config(raw: &str) -> Res<Config> {
    let root: Json = js::parse(raw)?;
    let version: i64 = root.get("version").and_then(Json::as_i64).ok_or_else(|| bad("missing version"))?;
    if version != 2 {
        return Err(bad(&format!("unsupported version {version}")));
    }
    let bgm_candidates: Vec<String> = match root.get("bgm_candidates") {
        Some(v) => parse_str_list(v, "bgm_candidates")?,
        None => return Err(bad("missing bgm_candidates")),
    };
    if bgm_candidates.is_empty() {
        return Err(bad("bgm_candidates must not be empty"));
    }
    let def_j: &Json = root.get("default").ok_or_else(|| bad("missing default"))?;
    let def_storm: bool = def_j.get("storm").and_then(Json::as_bool).unwrap_or(false);
    let def_hands: HandsConfig = match def_j.get("hands") {
        Some(h) => parse_hands(h, "default.hands")?,
        None => HandsConfig { max_active: 3, interval_frames: 300 },
    };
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
        let cursed_by: Option<String> = match v.get("cursed_by") {
            None | Some(Json::Null) => None,
            Some(cb) => {
                let s: &str = cb
                    .as_str()
                    .ok_or_else(|| bad(&format!("areas.{k}.cursed_by must be a string")))?;
                if s.trim().is_empty() {
                    return Err(bad(&format!("areas.{k}.cursed_by must not be empty")));
                }
                Some(s.to_string())
            }
        };
        let raw_dh: i64 = match v.get("dead_hands") {
            Some(d) => d
                .as_i64()
                .ok_or_else(|| bad(&format!("areas.{k}.dead_hands must be an integer")))?,
            None => {
                if cursed_by.is_some() { 0 } else { 1 }
            }
        };
        if !(0..=MAX_DEAD_HANDS as i64).contains(&raw_dh) {
            return Err(bad(&format!("areas.{k}.dead_hands value {raw_dh} is outside 0 to {MAX_DEAD_HANDS}")));
        }
        let dead_hands: u8 = raw_dh as u8;
        if cursed_by.is_some() && dead_hands != 0 {
            return Err(bad(&format!("areas.{k} has cursed_by and non-zero dead_hands")));
        }
        if cursed_by.is_none() && dead_hands == 0 {
            return Err(bad(&format!("areas.{k} has dead_hands 0 without cursed_by")));
        }
        let storm: bool = v.get("storm").and_then(Json::as_bool).unwrap_or(def_storm);
        let bgm: String = match v.get("bgm") {
            None | Some(Json::Null) => BGM_AUTO.to_string(),
            Some(b) => {
                let s: &str = b
                    .as_str()
                    .ok_or_else(|| bad(&format!("areas.{k}.bgm must be a string")))?;
                if s != BGM_AUTO && !bgm_candidates.iter().any(|c| c == s) {
                    return Err(bad(&format!("areas.{k}.bgm value {s} is not auto or in bgm_candidates")));
                }
                s.to_string()
            }
        };
        let hands: Option<HandsConfig> = match v.get("hands") {
            None | Some(Json::Null) => None,
            Some(h) => Some(parse_hands(h, &format!("areas.{k}.hands"))?),
        };
        let factors: BM<String, f32> = match v.get("factors") {
            Some(f) => parse_factors(f)?,
            None => BM::new(),
        };
        let tier_overrides: BM<String, BM<String, f32>> = match v.get("tier_overrides") {
            Some(tov) => parse_tier_overrides(tov, k)?,
            None => BM::new(),
        };
        let mut palette_overrides: BM<String, BM<String, f32>> = BM::new();
        if let Some(ov) = v.get("palette_overrides") {
            let ov_pairs: &[(String, Json)] = ov.as_obj().ok_or_else(|| bad("palette_overrides must be an object"))?;
            for (pk, pv) in ov_pairs {
                palette_overrides.insert(pk.clone(), parse_factors(pv)?);
            }
        }
        areas.insert(
            k.clone(),
            AreaConfig {
                label,
                maps,
                palettes,
                dead_hands,
                cursed_by,
                storm,
                bgm,
                hands,
                factors,
                tier_overrides,
                palette_overrides,
            },
        );
    }
    for (k, a) in &areas {
        if let Some(host_key) = &a.cursed_by {
            if host_key == k {
                return Err(bad(&format!("areas.{k}.cursed_by cannot point to itself")));
            }
            let Some(host) = areas.get(host_key) else {
                return Err(bad(&format!("areas.{k}.cursed_by points to unknown area {host_key}")));
            };
            if host.dead_hands == 0 || host.cursed_by.is_some() {
                return Err(bad(&format!("areas.{k}.cursed_by must point to a host area with dead_hands >= 1")));
            }
        }
    }
    Ok(Config {
        version,
        bgm_candidates,
        default: DefaultConfig { storm: def_storm, hands: def_hands, factors: def_factors },
        areas,
    })
}

pub fn config() -> Res<&'static Config> {
    static CFG: Once<Result<Config, String>> = Once::new();
    match CFG.get_or_init(|| parse_config(CONFIG_JSON).map_err(|e| e.to_string())) {
        Ok(c) => Ok(c),
        Err(e) => Err(Error::Msg(e.clone())),
    }
}

pub fn tier_factors(area: &AreaConfig, def: &DefaultConfig, tier: Tier) -> BM<String, f32> {
    if tier == Tier::Normal {
        return BM::new();
    }
    let base: &BM<String, f32> = if area.factors.is_empty() {
        &def.factors
    } else {
        &area.factors
    };
    let step: f32 = match tier {
        Tier::Super => 0.0,
        Tier::Medium => 0.5,
        Tier::Little => 0.75,
        Tier::Normal => 1.0,
    };
    let mut out: BM<String, f32> = BM::new();
    for (k, s) in base {
        let v: f32 = if step == 0.0 {
            *s
        } else {
            *s + step * (1.0 - *s)
        };
        out.insert(k.clone(), v);
    }
    let ov_key: Option<&str> = match tier {
        Tier::Medium => Some("medium"),
        Tier::Little => Some("little"),
        Tier::Super | Tier::Normal => None,
    };
    if let Some(ok) = ov_key
        && let Some(ov) = area.tier_overrides.get(ok)
    {
        for (k, v) in ov {
            out.insert(k.clone(), *v);
        }
    }
    out
}

pub fn flag_name(map: &str, idx: u8) -> String {
    format!("Ootrr_Darkness_{map}_{idx}")
}

pub fn palette_name(map: &str, tier: Tier) -> Option<String> {
    match tier {
        Tier::Super => Some(format!("OotrrDark_{map}_Super")),
        Tier::Medium => Some(format!("OotrrDark_{map}_Med")),
        Tier::Little => Some(format!("OotrrDark_{map}_Little")),
        Tier::Normal => None,
    }
}

fn map_palettes(map: &str, dead_hands: u8) -> BM<Tier, String> {
    let mut out: BM<Tier, String> = BM::new();
    if dead_hands >= 1
        && let Some(p) = palette_name(map, Tier::Super)
    {
        out.insert(Tier::Super, p);
    }
    if dead_hands >= 2
        && let Some(p) = palette_name(map, Tier::Medium)
    {
        out.insert(Tier::Medium, p);
    }
    if dead_hands >= 3
        && let Some(p) = palette_name(map, Tier::Little)
    {
        out.insert(Tier::Little, p);
    }
    out
}

fn pick_bgm(seed: &str, map: &str, area: &AreaConfig, cfg: &Config) -> String {
    if area.bgm != BGM_AUTO {
        return area.bgm.clone();
    }
    if cfg.bgm_candidates.is_empty() {
        return String::new();
    }
    let mut r: Rng = Rng::from_text(&format!("{seed} extra_darkness bgm {map}"));
    let idx: usize = r.below(cfg.bgm_candidates.len() as u64) as usize;
    cfg.bgm_candidates[idx].clone()
}

fn match_host_maps(linked_map: &str, host_maps: &[String]) -> Vec<String> {
    let suffix: Option<&str> = if linked_map.ends_with("_Child") || linked_map == "HyruleCastle" {
        Some("_Child")
    } else if linked_map.ends_with("_Adult") {
        Some("_Adult")
    } else {
        None
    };
    if let Some(sfx) = suffix {
        let matched: Vec<String> = host_maps.iter().filter(|m| m.ends_with(sfx)).cloned().collect();
        if !matched.is_empty() {
            return matched;
        }
    }
    host_maps.to_vec()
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
    let mut keys: Vec<String> = cfg
        .areas
        .iter()
        .filter(|(_, a)| a.dead_hands >= 1)
        .map(|(k, _)| k.clone())
        .collect();
    let n: usize = area_count(level, keys.len());
    if n == 0 {
        return Vec::new();
    }
    if n >= keys.len() {
        return keys;
    }
    let mut r: Rng = Rng::from_text(&format!("{seed} extra_darkness"));
    r.shuffle(&mut keys);
    keys.truncate(n);
    keys.sort();
    keys
}

pub fn plan(seed: &str, level: i64, cfg: &Config) -> DarknessPlan {
    if level <= 0 {
        return DarknessPlan::empty();
    }
    let host_areas: Vec<String> = select_areas(seed, level, cfg);
    if host_areas.is_empty() {
        return DarknessPlan::empty();
    }
    let host_set: BS<&str> = host_areas.iter().map(String::as_str).collect();
    let mut maps: BM<String, MapPlan> = BM::new();
    let mut all_flags: BS<String> = BS::new();
    for ak in &host_areas {
        let Some(area) = cfg.areas.get(ak) else {
            continue;
        };
        let hands: HandsConfig = area.hands.clone().unwrap_or_else(|| cfg.default.hands.clone());
        for m in &area.maps {
            let mut m_flags: Vec<String> = Vec::with_capacity(area.dead_hands as usize);
            for i in 0..area.dead_hands {
                let f: String = flag_name(m, i);
                all_flags.insert(f.clone());
                m_flags.push(f);
            }
            let bgm: String = pick_bgm(seed, m, area, cfg);
            let palettes: BM<Tier, String> = map_palettes(m, area.dead_hands);
            maps.insert(
                m.clone(),
                MapPlan {
                    area: ak.clone(),
                    map: m.clone(),
                    is_host: true,
                    host_area: ak.clone(),
                    host_maps: vec![m.clone()],
                    dead_hands: area.dead_hands,
                    storm: area.storm,
                    bgm,
                    hands: hands.clone(),
                    flags: m_flags,
                    palettes,
                },
            );
        }
    }
    let mut linked_areas: Vec<String> = Vec::new();
    for (ak, area) in &cfg.areas {
        let Some(host_key) = &area.cursed_by else {
            continue;
        };
        if !host_set.contains(host_key.as_str()) {
            continue;
        }
        let Some(host_area) = cfg.areas.get(host_key) else {
            continue;
        };
        linked_areas.push(ak.clone());
        let hands: HandsConfig = area.hands.clone().unwrap_or_else(|| cfg.default.hands.clone());
        for m in &area.maps {
            let h_maps: Vec<String> = match_host_maps(m, &host_area.maps);
            let mut m_flags: Vec<String> = Vec::new();
            for hm in &h_maps {
                for i in 0..host_area.dead_hands {
                    m_flags.push(flag_name(hm, i));
                }
            }
            let bgm: String = pick_bgm(seed, m, area, cfg);
            let palettes: BM<Tier, String> = map_palettes(m, host_area.dead_hands);
            maps.insert(
                m.clone(),
                MapPlan {
                    area: ak.clone(),
                    map: m.clone(),
                    is_host: false,
                    host_area: host_key.clone(),
                    host_maps: h_maps,
                    dead_hands: host_area.dead_hands,
                    storm: area.storm,
                    bgm,
                    hands: hands.clone(),
                    flags: m_flags,
                    palettes,
                },
            );
        }
    }
    DarknessPlan {
        host_areas,
        linked_areas,
        maps,
        flags: all_flags.into_iter().collect(),
    }
}

pub fn note(level: i64) -> String {
    let (n, total): (usize, usize) = match config() {
        Ok(cfg) => {
            let t: usize = cfg.areas.values().filter(|a| a.dead_hands >= 1).count();
            let p: DarknessPlan = plan("", level, cfg);
            (p.host_areas.len(), t)
        }
        Err(_) => (0, 0),
    };
    format!("Extra Darkness {level}/10: {n} of {total} host areas are cursed with darkness, spooky music and Dead Hand bosses.")
}

pub fn spoiler(seed: &str, level: i64) -> Res<String> {
    let cfg: &Config = config()?;
    let p: DarknessPlan = plan(seed, level, cfg);
    if p.is_empty() {
        return Ok(String::new());
    }
    let mut linked_by_host: BM<&str, Vec<&str>> = BM::new();
    for lk in &p.linked_areas {
        if let Some(la) = cfg.areas.get(lk)
            && let Some(hk) = &la.cursed_by
        {
            linked_by_host.entry(hk.as_str()).or_default().push(lk.as_str());
        }
    }
    let mut out: String = String::new();
    let _ = writeln!(
        out,
        "Extra Darkness, {} host areas cursed, {} linked safe areas",
        p.host_areas.len(),
        p.linked_areas.len()
    );
    for hk in &p.host_areas {
        let Some(a) = cfg.areas.get(hk) else {
            let _ = writeln!(out, "  {hk}");
            continue;
        };
        let mut bgms: Vec<&str> = Vec::new();
        for m in &a.maps {
            if let Some(mp) = p.maps.get(m)
                && !bgms.contains(&mp.bgm.as_str())
            {
                bgms.push(mp.bgm.as_str());
            }
        }
        let dh_noun: &str = if a.dead_hands == 1 { "Dead Hand" } else { "Dead Hands" };
        let bgm_text: String = bgms.join(" / ");
        let linked_text: String = match linked_by_host.get(hk.as_str()) {
            Some(list) if !list.is_empty() => format!(", linked: {}", list.join(", ")),
            _ => String::new(),
        };
        let _ = writeln!(
            out,
            "  {hk} ({}): {} {dh_noun}, BGM {bgm_text}{linked_text}",
            a.label, a.dead_hands
        );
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
    let p: DarknessPlan = plan(seed, level, cfg);
    if p.is_empty() {
        return Ok(Vec::new());
    }
    let selected: Vec<String> = p.all_areas();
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
    notes.push(format!(
        "Extra Darkness: cursed {} host areas and {} linked areas ({changed} palette fields, {storms} stormy maps).",
        p.host_areas.len(),
        p.linked_areas.len()
    ));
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
    fn embedded_config_parses_and_validates_v2_schema() {
        let cfg: &Config = config().unwrap();
        assert_eq!(cfg.version, 2);
        assert_eq!(cfg.bgm_candidates.len(), 9);
        assert_eq!(cfg.default.hands, HandsConfig { max_active: 3, interval_frames: 300 });
        assert_eq!(cfg.areas.len(), 34);
        let host_count: usize = cfg.areas.values().filter(|a| a.dead_hands >= 1).count();
        let linked_count: usize = cfg.areas.values().filter(|a| a.cursed_by.is_some()).count();
        assert_eq!(host_count, 27);
        assert_eq!(linked_count, 7);
        assert_eq!(cfg.areas.get("HyruleField").unwrap().dead_hands, 3);
        assert_eq!(cfg.areas.get("KokiriForestAdult").unwrap().dead_hands, 2);
        assert_eq!(cfg.areas.get("KokiriForestChild").unwrap().cursed_by.as_deref(), Some("LostWoods"));
        assert_eq!(cfg.areas.get("MarketChild").unwrap().cursed_by.as_deref(), Some("HyruleField"));
        assert_eq!(cfg.areas.get("MarketAdult").unwrap().dead_hands, 1);
        assert_eq!(cfg.areas.get("KakarikoVillage").unwrap().cursed_by.as_deref(), Some("Graveyard"));
        assert_eq!(cfg.areas.get("GoronCity").unwrap().cursed_by.as_deref(), Some("DeathMountainTrail"));
        assert_eq!(cfg.areas.get("ZorasDomain").unwrap().cursed_by.as_deref(), Some("ZorasFountain"));
        assert_eq!(cfg.areas.get("HyruleCastle").unwrap().cursed_by.as_deref(), Some("HyruleField"));
        assert_eq!(cfg.areas.get("TempleOfTime").unwrap().cursed_by.as_deref(), Some("HyruleField"));
        for bad_json in [
            r#"{"version":1,"bgm_candidates":["BGM_ShadowTemple"],"default":{"storm":false,"factors":{}},"areas":{"A":{"maps":[],"palettes":[],"dead_hands":1}}}"#,
            r#"{"version":2,"bgm_candidates":[],"default":{"storm":false,"factors":{}},"areas":{"A":{"maps":[],"palettes":[],"dead_hands":1}}}"#,
            r#"{"version":2,"bgm_candidates":["BGM_ShadowTemple"],"default":{"storm":false,"factors":{"bgdif":17.0}},"areas":{"A":{"maps":[],"palettes":[],"dead_hands":1}}}"#,
            r#"{"version":2,"bgm_candidates":["BGM_ShadowTemple"],"default":{"storm":false,"factors":{"bgdif":-0.1}},"areas":{"A":{"maps":[],"palettes":[],"dead_hands":1}}}"#,
            r#"{"version":2,"bgm_candidates":["BGM_ShadowTemple"],"default":{"storm":false,"factors":{"bogus":0.5}},"areas":{"A":{"maps":[],"palettes":[],"dead_hands":1}}}"#,
            r#"{"version":2,"bgm_candidates":["BGM_ShadowTemple"],"default":{"storm":false,"factors":{}},"areas":{"A":{"maps":[],"palettes":[],"dead_hands":4}}}"#,
            r#"{"version":2,"bgm_candidates":["BGM_ShadowTemple"],"default":{"storm":false,"factors":{}},"areas":{"A":{"maps":[],"palettes":[],"dead_hands":0}}}"#,
            r#"{"version":2,"bgm_candidates":["BGM_ShadowTemple"],"default":{"storm":false,"factors":{}},"areas":{"A":{"maps":[],"palettes":[],"dead_hands":1,"cursed_by":"A"}}}"#,
            r#"{"version":2,"bgm_candidates":["BGM_ShadowTemple"],"default":{"storm":false,"factors":{}},"areas":{"A":{"maps":[],"palettes":[],"dead_hands":0,"cursed_by":"A"}}}"#,
            r#"{"version":2,"bgm_candidates":["BGM_ShadowTemple"],"default":{"storm":false,"factors":{}},"areas":{"A":{"maps":[],"palettes":[],"dead_hands":0,"cursed_by":"Missing"}}}"#,
            r#"{"version":2,"bgm_candidates":["BGM_ShadowTemple"],"default":{"storm":false,"factors":{}},"areas":{"H":{"maps":[],"palettes":[],"dead_hands":1},"A":{"maps":[],"palettes":[],"dead_hands":0,"cursed_by":"H"},"B":{"maps":[],"palettes":[],"dead_hands":0,"cursed_by":"A"}}}"#,
            r#"{"version":2,"bgm_candidates":["BGM_ShadowTemple"],"default":{"storm":false,"factors":{}},"areas":{"A":{"maps":[],"palettes":[],"dead_hands":1,"bgm":"BGM_NotInPool"}}}"#,
            r#"{"version":2,"bgm_candidates":["BGM_ShadowTemple"],"default":{"storm":false,"factors":{}},"areas":{"A":{"maps":[],"palettes":[],"dead_hands":1,"tier_overrides":{"super":{"hemi":0.1}}}}}"#,
        ] {
            assert!(parse_config(bad_json).is_err(), "expected error for {bad_json}");
        }
    }

    #[test]
    fn tier_factors_interpolates_and_respects_overrides() {
        let cfg: &Config = config().unwrap();
        let mut area: AreaConfig = cfg.areas.get("HyruleField").unwrap().clone();
        let super_f: BM<String, f32> = tier_factors(&area, &cfg.default, Tier::Super);
        let med_f: BM<String, f32> = tier_factors(&area, &cfg.default, Tier::Medium);
        let lit_f: BM<String, f32> = tier_factors(&area, &cfg.default, Tier::Little);
        let norm_f: BM<String, f32> = tier_factors(&area, &cfg.default, Tier::Normal);
        assert!(norm_f.is_empty());
        assert!((super_f["bgdif"] - 0.0).abs() < 1e-6);
        assert!((med_f["bgdif"] - 0.5).abs() < 1e-6);
        assert!((lit_f["bgdif"] - 0.75).abs() < 1e-6);
        assert!((super_f["hemi"] - 0.12).abs() < 1e-6);
        assert!((med_f["hemi"] - 0.56).abs() < 1e-6);
        assert!((lit_f["hemi"] - 0.78).abs() < 1e-6);
        let mut med_ov: BM<String, f32> = BM::new();
        med_ov.insert("hemi".to_string(), 0.33);
        area.tier_overrides.insert("medium".to_string(), med_ov);
        let med_overridden: BM<String, f32> = tier_factors(&area, &cfg.default, Tier::Medium);
        assert!((med_overridden["hemi"] - 0.33).abs() < 1e-6);
        assert!((med_overridden["bgdif"] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn plan_is_deterministic_and_resolves_links_flags_palettes_and_bgm() {
        let cfg: &Config = config().unwrap();
        let p0: DarknessPlan = plan("seed-a", 0, cfg);
        assert!(p0.is_empty());
        assert!(p0.maps.is_empty());
        assert!(p0.flags.is_empty());
        assert!(p0.linked_areas.is_empty());

        let host_total: usize = cfg.areas.values().filter(|a| a.dead_hands >= 1).count();
        let p5a: DarknessPlan = plan("seed-a", 5, cfg);
        let p5b: DarknessPlan = plan("seed-a", 5, cfg);
        assert_eq!(p5a, p5b);
        assert_eq!(p5a.host_areas.len(), (host_total * 5 + 5) / 10);
        let p5_other: DarknessPlan = plan("seed-b", 5, cfg);
        assert_eq!(p5_other.host_areas.len(), p5a.host_areas.len());
        assert_ne!(p5a.host_areas, p5_other.host_areas);

        let p10: DarknessPlan = plan("seed-a", 10, cfg);
        assert_eq!(p10.host_areas.len(), host_total);
        assert_eq!(p10.linked_areas.len(), 7);

        let gy_c: &MapPlan = p10.maps.get("Graveyard_Child").unwrap();
        assert!(gy_c.is_host);
        assert_eq!(gy_c.flags, vec!["Ootrr_Darkness_Graveyard_Child_0"]);
        assert_eq!(gy_c.palettes.len(), 1);
        assert_eq!(gy_c.palettes.get(&Tier::Super).map(String::as_str), Some("OotrrDark_Graveyard_Child_Super"));
        assert!(cfg.bgm_candidates.contains(&gy_c.bgm));

        let kak_c: &MapPlan = p10.maps.get("KakarikoVillage_Child").unwrap();
        assert!(!kak_c.is_host);
        assert_eq!(kak_c.host_area, "Graveyard");
        assert_eq!(kak_c.host_maps, vec!["Graveyard_Child"]);
        assert_eq!(kak_c.flags, vec!["Ootrr_Darkness_Graveyard_Child_0"]);

        let kak_a: &MapPlan = p10.maps.get("KakarikoVillage_Adult").unwrap();
        assert_eq!(kak_a.host_maps, vec!["Graveyard_Adult"]);
        assert_eq!(kak_a.flags, vec!["Ootrr_Darkness_Graveyard_Adult_0"]);

        let kf_c: &MapPlan = p10.maps.get("KokiriForest_Child").unwrap();
        assert!(!kf_c.is_host);
        assert_eq!(kf_c.host_area, "LostWoods");
        assert_eq!(kf_c.host_maps, vec!["LostWood_Child"]);
        assert_eq!(kf_c.flags, vec!["Ootrr_Darkness_LostWood_Child_0", "Ootrr_Darkness_LostWood_Child_1"]);
        assert_eq!(kf_c.palettes.len(), 2);

        let kf_a: &MapPlan = p10.maps.get("KokiriForest_Adult").unwrap();
        assert!(kf_a.is_host);
        assert_eq!(kf_a.dead_hands, 2);
        assert_eq!(kf_a.flags, vec!["Ootrr_Darkness_KokiriForest_Adult_0", "Ootrr_Darkness_KokiriForest_Adult_1"]);

        let mkt_c: &MapPlan = p10.maps.get("Market_Child").unwrap();
        assert!(!mkt_c.is_host);
        assert_eq!(mkt_c.host_maps, vec!["HyruleField_Child"]);
        assert_eq!(mkt_c.flags.len(), 3);
        assert_eq!(mkt_c.palettes.len(), 3);
        assert_eq!(mkt_c.palettes.get(&Tier::Little).map(String::as_str), Some("OotrrDark_Market_Child_Little"));

        let hc: &MapPlan = p10.maps.get("HyruleCastle").unwrap();
        assert!(!hc.is_host);
        assert_eq!(hc.host_maps, vec!["HyruleField_Child"]);
        assert_eq!(hc.flags.len(), 3);

        let tot: &MapPlan = p10.maps.get("TempleOfTime").unwrap();
        assert!(!tot.is_host);
        assert_eq!(tot.host_maps, vec!["HyruleField_Child", "HyruleField_Adult"]);
        assert_eq!(tot.flags.len(), 6);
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
    fn spoiler_and_note_use_same_plan() {
        let cfg: &Config = config().unwrap();
        let p: DarknessPlan = plan("spoiler-seed", 5, cfg);
        let sp: String = spoiler("spoiler-seed", 5).unwrap();
        assert!(sp.contains(&format!("Extra Darkness, {} host areas cursed", p.host_areas.len())));
        for k in &p.host_areas {
            assert!(sp.contains(k), "spoiler missing host {k}");
        }
        for k in &p.linked_areas {
            assert!(sp.contains(k), "spoiler missing linked {k}");
        }
        assert!(sp.contains("BGM "));
        assert!(spoiler("spoiler-seed", 0).unwrap().is_empty());
        let nt: String = note(5);
        assert!(nt.contains("Extra Darkness 5/10"));
        assert!(!nt.contains(';') && !nt.contains('\u{2014}'));
    }

    #[test]
    fn customized_area_does_not_inherit_omitted_default_factors() {
        let cfg: &Config = config().unwrap();
        let mut custom: AreaConfig = cfg.areas.get("KokiriForestAdult").unwrap().clone();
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
