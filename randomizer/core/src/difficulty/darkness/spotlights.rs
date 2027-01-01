use std::collections::{BTreeMap as BM, BTreeSet as BS};
use std::path::PathBuf as PB;
use std::sync::OnceLock as Once;

use super::DarknessPlan;
use crate::byml::{Byml, Node};
use crate::error::{Error as E, Res};
use crate::json::{self as js, Json};
use crate::modpack::Pack;
use crate::pickup_pack::sizes::file_size;
use crate::qol::{edit_plain, Have};
use crate::romfs::Romfs;
use crate::rsizetable::{self as rs, Rst};
use crate::staging::{staged, Out};

const LIGHTS_JSON: &str = include_str!("../../../../../data/extra_lights.json");

const DIR: &str = "System/GameGraphics/";
const PLACEMENT: &str = "LocationalLightScenePlacement";
const SPOT_SETTING: &str = "LocationalLightSpotSetting";
const POINT_SETTING: &str = "LocationalLightPointSetting";
const PLACEMENT_PEER: &str = "ZoraDomain_Child";
const SETTING_PEER: &str = "Default";
const GROUPS: &str = "GroupSetting";
pub const GROUP: &str = "OotrrExtraLights";
const SPOT_TYPE: u32 = 1420666488;
const LIGHT_ROOM: u32 = 0x200;
const VERSION: u16 = 7;
const FIELDS: [&str; 13] = [
    "name",
    "kind",
    "pos",
    "y_offset",
    "lat",
    "lon",
    "intensity",
    "source_radius",
    "attenuation_distance",
    "inner_angle",
    "outer_angle",
    "color_temp",
    "color",
];
const SPOT_FIELDS: [&str; 5] = ["lat", "lon", "attenuation_distance", "inner_angle", "outer_angle"];

#[derive(Clone, Debug, PartialEq)]
pub struct Cone {
    pub lat: f32,
    pub lon: f32,
    pub attenuation: f32,
    pub inner: Option<f32>,
    pub outer: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Tint {
    Kelvin(f32),
    Rgb([f32; 3]),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Light {
    pub name: String,
    pub pos: [f32; 3],
    pub intensity: f32,
    pub radius: f32,
    pub tint: Tint,
    pub cone: Option<Cone>,
}

pub type Lights = BM<String, Vec<Light>>;

fn bad(m: &str) -> E {
    E::Msg(format!("extra lights: {m}"))
}

fn file_name(kind: &str, name: &str) -> String {
    format!("{DIR}{kind}/{name}.game__gfx__{kind}.bgyml")
}

pub fn placement_file(map: &str) -> String {
    file_name(PLACEMENT, map)
}

impl Light {
    fn setting_kind(&self) -> &'static str {
        if self.cone.is_some() { SPOT_SETTING } else { POINT_SETTING }
    }

    fn setting_name(&self) -> String {
        format!("Ootrr_{}", self.name)
    }

    pub fn setting_file(&self) -> String {
        file_name(self.setting_kind(), &self.setting_name())
    }

    fn setting_ref(&self) -> String {
        let kind: &str = self.setting_kind();
        format!("Work/{DIR}{kind}/{}.game__gfx__{kind}.gyml", self.setting_name())
    }

    fn setting(&self) -> Res<Vec<u8>> {
        let mut root: Node = Node::Map(Vec::new());
        root.set("Name", Node::Str(self.setting_name()));
        root.set("Intensity", Node::F32(self.intensity));
        root.set("SourceRadius", Node::F32(self.radius));
        root.set("IsEnableExposure", Node::Bool(false));
        match &self.tint {
            Tint::Kelvin(k) => {
                root.set("ColorTemperature", Node::F32(*k));
                root.set("IsUseColorTemperature", Node::Bool(true));
            }
            Tint::Rgb([r, g, b]) => {
                let mut c: Node = Node::Map(Vec::new());
                for (k, v) in [("A", 1.0), ("B", *b), ("G", *g), ("R", *r)] {
                    c.set(k, Node::F32(v));
                }
                root.set("Color", c);
                root.set("IsUseColorTemperature", Node::Bool(false));
            }
        }
        if let Some(c) = &self.cone {
            root.set("OuterAngle", Node::F32(c.outer));
            root.set("SourceAttenuationDistance", Node::F32(c.attenuation));
            if let Some(i) = c.inner {
                root.set("InnerAngle", Node::F32(i));
            }
        }
        Byml { root, version: VERSION, big: false }.write()
    }

    fn entry(&self) -> Node {
        let mut pos: Node = Node::Map(Vec::new());
        for (k, v) in ["X", "Y", "Z"].iter().zip(self.pos) {
            pos.set(k, Node::F32(v));
        }
        let mut out: Node = Node::Map(Vec::new());
        out.set("IsSetPositionDirect", Node::Bool(false));
        out.set("Position", pos);
        out.set("RandomHash", Node::U32(rs::hash(&self.name)));
        match &self.cone {
            Some(c) => {
                out.set("LightType", Node::U32(SPOT_TYPE));
                out.set("Latitude", Node::F32(c.lat));
                out.set("Longitude", Node::F32(c.lon));
                out.set("SpotLightSetting", Node::Str(self.setting_ref()));
            }
            None => {
                out.set("PointLightSetting", Node::Str(self.setting_ref()));
            }
        }
        out
    }
}

fn num(j: &Json, key: &str, name: &str, lo: f64, hi: f64) -> Res<Option<f32>> {
    let Some(v) = j.get(key) else {
        return Ok(None);
    };
    let n: f64 = v.as_f64().ok_or_else(|| bad(&format!("{name}.{key} must be a number")))?;
    if !n.is_finite() || n < lo || n > hi {
        return Err(bad(&format!("{name}.{key} value {n} is outside {lo} to {hi}")));
    }
    Ok(Some(n as f32))
}

fn need(j: &Json, key: &str, name: &str, lo: f64, hi: f64) -> Res<f32> {
    num(j, key, name, lo, hi)?.ok_or_else(|| bad(&format!("{name} lacks {key}")))
}

fn triple(j: &Json, key: &str, name: &str, lo: f64, hi: f64) -> Res<Option<[f32; 3]>> {
    let Some(v) = j.get(key) else {
        return Ok(None);
    };
    let xs: Vec<f64> = v.as_arr().unwrap_or(&[]).iter().filter_map(Json::as_f64).filter(|n| n.is_finite() && *n >= lo && *n <= hi).collect();
    match (xs.as_slice(), v.as_arr().map(<[Json]>::len)) {
        ([a, b, c], Some(3)) => Ok(Some([*a as f32, *b as f32, *c as f32])),
        _ => Err(bad(&format!("{name}.{key} must be three numbers from {lo} to {hi}"))),
    }
}

fn parse_light(j: &Json) -> Res<Light> {
    let name: &str = j.get("name").and_then(Json::as_str).ok_or_else(|| bad("a light lacks its name"))?;
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(bad(&format!("name {name:?} may hold only letters, digits and _")));
    }
    let fields: &[(String, Json)] = j.as_obj().ok_or_else(|| bad("a light must be an object"))?;
    if let Some((k, _)) = fields.iter().find(|(k, _)| !FIELDS.contains(&k.as_str())) {
        return Err(bad(&format!("{name} has the unknown field {k}")));
    }
    let cone: Option<Cone> = match j.get("kind").and_then(Json::as_str) {
        Some("spot") => Some(Cone {
            lat: need(j, "lat", name, -180.0, 180.0)?,
            lon: need(j, "lon", name, -180.0, 180.0)?,
            attenuation: need(j, "attenuation_distance", name, 0.01, 1000.0)?,
            inner: num(j, "inner_angle", name, 0.0, 90.0)?,
            outer: need(j, "outer_angle", name, 0.01, 90.0)?,
        }),
        Some("point") => {
            if let Some(k) = SPOT_FIELDS.iter().find(|k| j.get(k).is_some()) {
                return Err(bad(&format!("{name} is a point light and cannot have {k}")));
            }
            None
        }
        _ => return Err(bad(&format!("{name}.kind must be spot or point"))),
    };
    if cone.as_ref().is_some_and(|c| c.inner.is_some_and(|i| i > c.outer)) {
        return Err(bad(&format!("{name}.inner_angle is wider than its outer_angle")));
    }
    let tint: Tint = match (num(j, "color_temp", name, 1000.0, 20000.0)?, triple(j, "color", name, 0.0, 1.0)?) {
        (Some(k), None) => Tint::Kelvin(k),
        (None, Some(c)) => Tint::Rgb(c),
        _ => return Err(bad(&format!("{name} needs exactly one of color_temp and color"))),
    };
    let ground: [f32; 3] = triple(j, "pos", name, -10000.0, 10000.0)?.ok_or_else(|| bad(&format!("{name} lacks pos")))?;
    let up: f32 = num(j, "y_offset", name, 0.0, 1000.0)?.unwrap_or(0.0);
    Ok(Light {
        name: name.to_string(),
        pos: [ground[0], ground[1] + up, ground[2]],
        intensity: need(j, "intensity", name, 0.0001, 100000.0)?,
        radius: need(j, "source_radius", name, 0.0001, 1000.0)?,
        tint,
        cone,
    })
}

pub fn parse_lights(raw: &str) -> Res<Lights> {
    let root: Json = js::parse(raw)?;
    if root.get("version").and_then(Json::as_i64) != Some(1) {
        return Err(bad("version must be 1"));
    }
    let maps: &[(String, Json)] = root.get("maps").and_then(Json::as_obj).ok_or_else(|| bad("maps must be an object"))?;
    let mut names: BS<String> = BS::new();
    let mut out: Lights = BM::new();
    for (map, v) in maps {
        let arr: &[Json] = v.as_arr().ok_or_else(|| bad(&format!("maps.{map} must be an array")))?;
        let list: Vec<Light> = arr.iter().map(parse_light).collect::<Res<Vec<Light>>>()?;
        for l in &list {
            if !names.insert(l.name.to_ascii_lowercase()) {
                return Err(bad(&format!("the name {} is used twice", l.name)));
            }
        }
        out.insert(map.clone(), list);
    }
    Ok(out)
}

pub fn lights() -> Res<&'static Lights> {
    static LIGHTS: Once<Result<Lights, String>> = Once::new();
    match LIGHTS.get_or_init(|| parse_lights(LIGHTS_JSON).map_err(|e| e.to_string())) {
        Ok(l) => Ok(l),
        Err(e) => Err(E::Msg(e.clone())),
    }
}

pub fn sources() -> Vec<String> {
    let mut out: Vec<String> = vec![
        file_name(PLACEMENT, PLACEMENT_PEER),
        file_name(SPOT_SETTING, SETTING_PEER),
        file_name(POINT_SETTING, SETTING_PEER),
    ];
    if let Ok(all) = lights() {
        out.extend(all.keys().map(|m| placement_file(m)));
    }
    out
}

fn planned<'a>(all: &'a Lights, p: &'a DarknessPlan) -> impl Iterator<Item = (&'a String, &'a Vec<Light>)> {
    all.iter().filter(|(m, _)| p.maps.contains_key(*m))
}

fn add_group(raw: &[u8], map: &str, list: &[Light]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let hash: u32 = match y.root.get("Hash") {
        Some(Node::U32(h)) => *h,
        _ => return Err(bad(&format!("{map} has no Hash in its light placement"))),
    };
    if y.root.get(GROUPS).is_none() {
        y.root.set(GROUPS, Node::Map(Vec::new()));
    }
    let groups: &mut Node = y.root.get_mut(GROUPS).ok_or_else(|| bad(&format!("{map} has no {GROUPS}")))?;
    if groups.get(GROUP).is_some() {
        return Err(bad(&format!("{map} already has the group {GROUP}")));
    }
    let mut placed: Node = Node::Map(Vec::new());
    for l in list {
        placed.set(&l.name, l.entry());
    }
    let mut g: Node = Node::Map(Vec::new());
    g.set("EnableGroupOffset", Node::Bool(false));
    g.set("Hash", Node::U32(hash));
    g.set("PlacementSetting", placed);
    if !groups.set(GROUP, g) {
        return Err(bad(&format!("{map} has a {GROUPS} that is not a map")));
    }
    y.write()
}

fn stage_lights(rf: &Romfs, have: Have, all: &Lights, p: &DarknessPlan) -> Res<(Vec<Out>, usize)> {
    let mut outs: Vec<Out> = Vec::new();
    let mut n: usize = 0;
    for (map, list) in planned(all, p) {
        outs.push(edit_plain(rf, have, &placement_file(map), |raw| add_group(raw, map, list))?);
        for l in list {
            let z: Vec<u8> = l.setting()?;
            outs.push(Out { path: l.setting_file(), old: 0, new: z.len(), z });
            n += 1;
        }
    }
    Ok((outs, n))
}

pub fn stage(rf: &Romfs, have: Have, p: &DarknessPlan) -> Res<(Vec<Out>, usize)> {
    stage_lights(rf, have, lights()?, p)
}

fn peer(rf: &Romfs, kind: &str, name: &str) -> Res<Vec<(String, usize)>> {
    let f: String = file_name(kind, name);
    let n: usize = rf.read(&f)?.len();
    Ok(vec![(f, n)])
}

fn raise(t: &mut Rst, peers: &[(String, usize)], path: &str, len: usize, room: u32) -> Res<()> {
    let sz: u32 = file_size(t, peers, path, len)?.saturating_add(room);
    if t.get(path).is_none_or(|cur| cur < sz) {
        t.set_size(path, sz)?;
    }
    Ok(())
}

fn size_lights(rf: &Romfs, t: &mut Rst, all: &Lights, p: &DarknessPlan, len_of: &dyn Fn(&str) -> Res<usize>) -> Res<usize> {
    let mut n: usize = 0;
    for (map, list) in planned(all, p) {
        let f: String = placement_file(map);
        let room: u32 = LIGHT_ROOM.saturating_mul(u32::try_from(list.len()).unwrap_or(u32::MAX));
        raise(t, &peer(rf, PLACEMENT, PLACEMENT_PEER)?, &f, len_of(&f)?, room)?;
        for l in list {
            let f: String = l.setting_file();
            raise(t, &peer(rf, l.setting_kind(), SETTING_PEER)?, &f, len_of(&f)?, 0)?;
        }
        n += 1 + list.len();
    }
    Ok(n)
}

pub fn size(rf: &Romfs, pack: &Pack, t: &mut Rst, p: &DarknessPlan) -> Res<usize> {
    let root: PB = pack.work.join("romfs");
    size_lights(rf, t, lights()?, p, &|f| {
        staged(&root, f)?.map(|b| b.len()).ok_or_else(|| bad(&format!("{f} was not staged")))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::darkness::{config, plan};
    use crate::enemy_souls::Mode;

    const MAP: &str = "ZoraRiver_Child";
    const SPOTS: [[f32; 3]; 3] = [[-29.558, 102.724, -1.267], [15.968, 102.998, -13.034], [98.933, 120.048, -62.179]];

    fn one(fields: &str) -> Res<Lights> {
        parse_lights(&format!(r#"{{"version": 1, "maps": {{"M": [{{{fields}}}]}}}}"#))
    }

    fn full() -> DarknessPlan {
        plan("spotlights", 10, config().unwrap())
    }

    fn game() -> Option<Romfs> {
        let dir: PB = ootrr_game::test_romfs::path();
        dir.is_dir().then(|| Romfs::open(&dir).unwrap())
    }

    fn text<'a>(n: &'a Node, k: &str) -> &'a str {
        n.get(k).and_then(Node::as_str).unwrap()
    }

    #[test]
    fn the_embedded_lights_hold_the_three_river_spots() {
        let all: &Lights = lights().unwrap();
        let river: &Vec<Light> = &all[MAP];
        assert_eq!(river.len(), SPOTS.len());
        for (l, s) in river.iter().zip(SPOTS) {
            let c: &Cone = l.cone.as_ref().unwrap();
            assert_eq!([l.pos[0], l.pos[2]], [s[0], s[2]], "{}", l.name);
            assert!((l.pos[1] - s[1] - 6.0).abs() < 0.001, "{}", l.name);
            assert_eq!(c.lat, 0.0, "{} must point straight down", l.name);
            assert!(c.attenuation >= 14.0, "{}", l.name);
        }
        let known: BS<&String> = config().unwrap().areas.values().flat_map(|a| &a.maps).collect();
        for m in all.keys() {
            assert!(known.contains(m), "{m} is never darkened, so its lights would never be built");
        }
    }

    #[test]
    fn the_embedded_window_lights_are_warm_and_shine_down_and_out() {
        let all: &Lights = lights().unwrap();
        let counts: Vec<(&str, usize)> = all.iter().filter(|(m, _)| *m != MAP).map(|(m, l)| (m.as_str(), l.len())).collect();
        assert_eq!(counts, [("HyruleField_Child", 1), ("KakarikoVillage_Adult", 1), ("KakarikoVillage_Child", 1), ("Market_Child", 3)]);
        for l in all.iter().filter(|(m, _)| *m != MAP).flat_map(|(_, l)| l) {
            let c: &Cone = l.cone.as_ref().unwrap();
            assert_eq!((c.lat, l.intensity), (45.0, 1500.0), "{}", l.name);
            assert_eq!(l.tint, Tint::Kelvin(2400.0), "{}", l.name);
        }
    }

    #[test]
    fn faulty_lights_are_refused() {
        let spot: &str = r#""name": "a", "kind": "spot", "pos": [1, 2, 3], "lat": 0, "lon": 0, "intensity": 5, "source_radius": 1, "attenuation_distance": 14, "outer_angle": 45, "color_temp": 4500"#;
        assert!(one(spot).is_ok());
        for (from, to) in [
            (r#""name": "a""#, r#""name": "a/b""#),
            (r#""kind": "spot""#, r#""kind": "tube""#),
            (r#""kind": "spot""#, r#""kind": "point""#),
            ("[1, 2, 3]", "[1, 2]"),
            ("[1, 2, 3]", r#"[1, 2, 3, "x"]"#),
            (r#""lat": 0"#, r#""lat": 200"#),
            (r#""intensity": 5"#, r#""intensity": 0"#),
            (r#""outer_angle": 45"#, r#""outer_angle": 45, "inner_angle": 60"#),
            (r#""outer_angle": 45"#, r#""glow": 45"#),
            (r#""color_temp": 4500"#, r#""color_temp": 4500, "color": [1, 1, 1]"#),
            (r#", "color_temp": 4500"#, ""),
        ] {
            assert!(spot.contains(from), "{from}");
            assert!(one(&spot.replacen(from, to, 1)).is_err(), "{to}");
        }
        let twice: String = format!(r#"{{"version": 1, "maps": {{"M": [{{{spot}}}], "N": [{{{spot}}}]}}}}"#);
        assert!(parse_lights(&twice).is_err());
    }

    #[test]
    fn a_point_light_joins_the_groups_a_map_already_has() {
        let all: Lights = one(r#""name": "p", "kind": "point", "pos": [1, 2, 3], "y_offset": 4, "intensity": 5, "source_radius": 1, "color": [1, 0.5, 0.25]"#).unwrap();
        let l: &Light = &all["M"][0];
        let mut old: Node = Node::Map(Vec::new());
        old.set("Hash", Node::U32(7));
        let mut root: Node = Node::Map(Vec::new());
        root.set("Hash", Node::U32(7));
        root.set(GROUPS, Node::Map(vec![("Vanilla".to_string(), old.clone())]));
        let raw: Vec<u8> = Byml { root, version: VERSION, big: false }.write().unwrap();
        let out: Vec<u8> = add_group(&raw, "M", &all["M"]).unwrap();
        let y: Byml = Byml::parse(&out).unwrap();
        let groups: &Node = y.root.get(GROUPS).unwrap();
        assert_eq!(groups.get("Vanilla"), Some(&old));
        let e: &Node = groups.get(GROUP).and_then(|g| g.get("PlacementSetting")).and_then(|g| g.get("p")).unwrap();
        assert_eq!(e.get("LightType"), None);
        assert_eq!(e.get("Position").and_then(|p| p.get("Y")), Some(&Node::F32(6.0)));
        assert!(text(e, "PointLightSetting").contains("/LocationalLightPointSetting/Ootrr_p."));
        let set: Byml = Byml::parse(&l.setting().unwrap()).unwrap();
        assert_eq!(set.root.get("Color").and_then(|c| c.get("G")), Some(&Node::F32(0.5)));
        assert_eq!(set.root.get("OuterAngle"), None);
        assert!(add_group(&out, "M", &all["M"]).is_err(), "a second patch must be refused");
    }

    #[test]
    fn the_required_list_names_every_light_file_read() {
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let l: Vec<String> = crate::required::list(&d);
        for f in sources() {
            assert!(l.contains(&f), "missing {f}");
        }
        assert!(l.contains(&placement_file(MAP)));
    }

    #[test]
    fn maps_that_stay_bright_get_no_lights() {
        let Some(mut rf) = game() else {
            return;
        };
        let (outs, n): (Vec<Out>, usize) = stage(&rf, &|_| None, &plan("spotlights", 0, config().unwrap())).unwrap();
        assert_eq!((outs.len(), n), (0, 0));
        let mut part: DarknessPlan = full();
        for m in lights().unwrap().keys() {
            part.maps.remove(m);
        }
        assert!(!part.maps.is_empty());
        let (outs, n): (Vec<Out>, usize) = stage(&rf, &|_| None, &part).unwrap();
        assert_eq!((outs.len(), n), (0, 0));
        let off: Vec<Out> = super::super::stage(&mut rf, &|_| None, "spotlights", 0, Mode::Off, &mut Vec::new()).unwrap();
        assert!(off.is_empty());
    }

    #[test]
    fn real_romfs_full_darkness_lights_the_river() {
        let Some(mut rf) = game() else {
            return;
        };
        let mut notes: Vec<String> = Vec::new();
        let outs: Vec<Out> = super::super::stage(&mut rf, &|_| None, "spotlights", 10, Mode::Off, &mut notes).unwrap();
        assert!(notes.iter().any(|n| n.contains(", 9 spotlights")), "{notes:?}");
        let f: String = placement_file(MAP);
        let was: Byml = Byml::parse(&rf.read(&f).unwrap()).unwrap();
        let o: &Out = outs.iter().find(|o| o.path == f).unwrap();
        let y: Byml = Byml::parse(&o.z).unwrap();
        assert_eq!(y.version, was.version);
        assert_eq!(y.root.get("Hash"), Some(&Node::U32(2605803789)));
        assert_eq!(y.root.get("Hash"), was.root.get("Hash"));
        let g: &Node = y.root.get(GROUPS).and_then(|g| g.get(GROUP)).unwrap();
        assert_eq!(g.get("Hash"), was.root.get("Hash"));
        let placed: &Node = g.get("PlacementSetting").unwrap();
        for l in &lights().unwrap()[MAP] {
            let e: &Node = placed.get(&l.name).unwrap();
            assert_eq!(e.get("LightType"), Some(&Node::U32(SPOT_TYPE)));
            assert_eq!(e.get("Latitude"), Some(&Node::F32(0.0)));
            assert_eq!(e.get("Position").and_then(|p| p.get("Y")), Some(&Node::F32(l.pos[1])));
            let path: String = text(e, "SpotLightSetting").strip_prefix("Work/").unwrap().replace(".gyml", ".bgyml");
            assert!(!rf.has(&path).unwrap(), "{path} is a game file");
            let so: &Out = outs.iter().find(|o| o.path == path).unwrap();
            let s: Byml = Byml::parse(&so.z).unwrap();
            assert_eq!(s.root.get("Intensity"), Some(&Node::F32(l.intensity)));
            assert_eq!(s.root.get("IsEnableExposure"), Some(&Node::Bool(false)));
        }
    }

    #[test]
    fn real_romfs_light_files_match_the_shape_of_the_games_own() {
        let Some(rf) = game() else {
            return;
        };
        for m in lights().unwrap().keys() {
            assert!(rf.has(&placement_file(m)).unwrap(), "{m} has no light placement file");
        }
        let trail: Byml = Byml::parse(&rf.read(&placement_file("DeathMountainTrail_Child")).unwrap()).unwrap();
        let own: &Node = trail
            .root
            .get(GROUPS)
            .and_then(|g| g.get("GoronCityEntrance"))
            .and_then(|g| g.get("PlacementSetting"))
            .and_then(|g| g.get("GoronCityEntrance_AS_A_01"))
            .unwrap();
        assert_eq!(own.get("LightType"), Some(&Node::U32(SPOT_TYPE)));
        let floor: Byml = Byml::parse(&rf.read(&file_name(SPOT_SETTING, "26052619_5SK01GX3")).unwrap()).unwrap();
        let l: &Light = &lights().unwrap()[MAP][0];
        let made: Byml = Byml::parse(&l.setting().unwrap()).unwrap();
        for (ours, theirs) in [(l.entry(), own), (made.root, &floor.root)] {
            let Node::Map(fields) = &ours else {
                panic!("not a map");
            };
            for (k, v) in fields {
                let t: &Node = theirs.get(k).unwrap_or_else(|| panic!("the game's light has no {k}"));
                assert_eq!(std::mem::discriminant(v), std::mem::discriminant(t), "{k}");
            }
        }
    }

    #[test]
    fn real_romfs_light_files_get_size_table_entries() {
        let Some(mut rf) = game() else {
            return;
        };
        let mut t: Rst = rs::load(&mut rf).unwrap();
        let before: Rst = t.clone();
        let p: DarknessPlan = full();
        let (outs, _): (Vec<Out>, usize) = stage(&rf, &|_| None, &p).unwrap();
        let f: String = placement_file(MAP);
        let was: u32 = t.get(&f).unwrap();
        for l in &lights().unwrap()[MAP] {
            assert_eq!(t.get(&l.setting_file()), None);
        }
        let len_of = |x: &str| -> Res<usize> { outs.iter().find(|o| o.path == x).map(|o| o.new).ok_or_else(|| bad(x)) };
        assert_eq!(size_lights(&rf, &mut t, lights().unwrap(), &p, &len_of).unwrap(), outs.len());
        let base: u32 = was - rf.read(&f).unwrap().len() as u32;
        for o in &outs {
            let sz: u32 = t.get(&o.path).unwrap();
            assert!(sz as usize > o.new + base as usize, "{} has {sz} for {} bytes", o.path, o.new);
            if let Some(old) = before.get(&o.path) {
                assert!(sz as usize >= old as usize + o.new.saturating_sub(o.old), "{} grew less than its file", o.path);
            }
        }
        let first: Rst = t.clone();
        size_lights(&rf, &mut t, lights().unwrap(), &p, &len_of).unwrap();
        for o in &outs {
            assert!(t.get(&o.path) >= first.get(&o.path), "{} shrank", o.path);
        }
    }
}
