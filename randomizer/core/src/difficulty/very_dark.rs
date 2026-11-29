use crate::ainb::{audit, graft, Ainb};
use crate::byml::{Byml, Node};
use crate::difficulty::elink::{self, Link, Param, TEXT};
use crate::difficulty::{fx, hook};
use crate::error::{Error, Res};
use crate::qol::{edit_plain, edit_zs, Have};
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::staging::Out;
use crate::zs;

pub const NOTE: &str = "Very dark: the world is darkened, outdoor areas are stormy and Navi gives off light. Experimental.";
pub const PALETTES: &str = "Pack/EnvPalette.pack.zs";
pub const PALETTE_DIRS: [&str; 2] = ["WorldMgr/ResEnvPalette/", "WorldMgr/ResFixedEnvPalette/"];
pub const KEPT: [&str; 3] = ["Dm_", "Demo_", "Default."];
pub const SCALED: [(&str, f32); 7] = [("HemiLightIntensity", 0.05), ("AmbientIntensity", 0.08), ("BgDifIntensity", 0.02), ("SkySunColorIntensity", 0.05), ("SkyLightAdhocScale", 0.05), ("VolumeFogMainLightScale", 0.1), ("VolumeFogProbeBakeLightScale", 0.1)];
pub const REFLECT: &str = "CubeMapAmbientColor";
pub const REFLECT_SCALE: f32 = 0.08;
pub const EXPOSURE: &str = "ExposureValue";
pub const EXPOSURE_ADD: f32 = 1.5;
pub const STORM: &str = "Work/WorldMgr/ResWeatherInfluenceParam/Thunderstorm.game__wm__ResWeatherInfluenceParam.gyml";
pub const WEATHER: &str = "WeatherData";
pub const WEATHER_FILE: &str = "WeatherFileName";
pub const OUTDOORS: [&str; 22] = [
    "DeathMountainTrail_Child",
    "DeathMountainTrail_Adult",
    "GerudoFortress_Adult",
    "GerudoValley_Child",
    "Graveyard_Child",
    "Graveyard_Adult",
    "HyruleCastle",
    "HyruleField_Child",
    "HyruleField_Adult",
    "KakarikoVillage_Child",
    "KakarikoVillage_Adult",
    "KokiriForest_Child",
    "KokiriForest_Adult",
    "LostWood_Child",
    "LostWood_Adult",
    "Market_Child",
    "Market_Adult",
    "SacredForestMeadow_Child",
    "SacredForestMeadow_Adult",
    "ZoraFountain_Child",
    "ZoraFountain_Adult",
    "ZoraRiver_Child",
];
pub const SOURCE_USER: &str = "Obj_TimeTemple_SpiritStone_A_01";
pub const SOURCE_KEY: &str = "Wait_01";
pub const NAVI: &str = "Npc_Navi";
pub const NAVI_PACK: &str = "Pack/Actor/Npc_Navi.pack.zs";
pub const NAVI_GRAPH: &str = "AI/Navi.utility.root.ainb";
pub const LIGHT_KEY: &str = "OotrrNaviLight";
pub const BONE_NAME: &str = "Head";
pub const POSITION_Y: u32 = 15;
pub const TINT: [(u32, f32); 3] = [(20, 0.5), (21, 0.7), (22, 1.0)];
pub const SIZE: f32 = 2.0;
pub const EFFECT_FILES: &str = "Effect/EffectFileInfo.Product.110.Nin_Ounce_NVN2.byml.zs";
pub const EFFECT_MAP: &str = "BinaryDict";

fn bad(m: &str) -> Error {
    Error::Msg(format!("very dark: {m}"))
}

pub fn weather_file(map: &str) -> String {
    format!("WorldMgr/WorldParam/{map}.game__wm__WorldParam.bgyml")
}

pub fn darkens(name: &str) -> bool {
    PALETTE_DIRS.iter().any(|d| name.strip_prefix(d).is_some_and(|f| !KEPT.iter().any(|k| f.starts_with(k))))
}

fn scale(n: &mut Node, by: f32) -> usize {
    match n {
        Node::F32(v) => {
            *v *= by;
            1
        }
        _ => 0,
    }
}

pub fn palette(raw: &[u8]) -> Res<(Vec<u8>, usize)> {
    let mut y: Byml = Byml::parse(raw)?;
    let mut n: usize = 0;
    if let Node::Map(m) = &mut y.root {
        for (k, v) in m.iter_mut() {
            if let Some((_, by)) = SCALED.iter().find(|s| s.0 == k.as_str()) {
                n += scale(v, *by);
            } else if k.as_str() == EXPOSURE {
                if let Node::F32(x) = v {
                    *x += EXPOSURE_ADD;
                    n += 1;
                }
            } else if k.as_str() == REFLECT
                && let Node::Map(c) = v
            {
                for (_, a) in c.iter_mut().filter(|(k, _)| k.as_str() == "A") {
                    n += scale(a, REFLECT_SCALE);
                }
            }
        }
    }
    if n == 0 {
        return Ok((raw.to_vec(), 0));
    }
    Ok((y.write()?, n))
}

fn map_set(n: &mut Node, key: &str, v: Node) -> Res<()> {
    let Node::Map(m) = n else {
        return Err(bad("expected a table"));
    };
    match m.iter_mut().find(|(k, _)| k.as_str() == key) {
        Some(row) => row.1 = v,
        None => {
            m.push((key.to_string(), v));
            m.sort_by(|a, b| a.0.cmp(&b.0));
        }
    }
    Ok(())
}

pub fn storm(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let only: Node = Node::Map(vec![(WEATHER_FILE.to_string(), Node::Str(STORM.to_string()))]);
    map_set(&mut y.root, WEATHER, only)?;
    y.write()
}

pub fn effect_files(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let map: &mut Node = y.root.get_mut(EFFECT_MAP).ok_or_else(|| bad("the effect file list has no actor map"))?;
    if map.get(NAVI).is_some() {
        return Err(bad("Navi already has an effect file"));
    }
    let file: Node = map.get(SOURCE_USER).cloned().ok_or_else(|| bad("the light's effect file is not listed"))?;
    map_set(map, NAVI, file)?;
    y.write()
}

pub fn light_link(raw: &[u8]) -> Res<Vec<u8>> {
    let mut l: Link = Link::parse(raw)?;
    let from: usize = l.user(SOURCE_USER).ok_or_else(|| bad("the light's source has no effect entry"))?;
    let call: usize = l.find_key(from, SOURCE_KEY).ok_or_else(|| bad("the light's source call is gone"))?;
    let source: Param = l.param_at(l.users[from].calls[call].param_pos()).cloned().ok_or_else(|| bad("the light's settings are gone"))?;
    let mine: [u32; 6] = [fx::ASSET_NAME, fx::BONE, fx::SCALE, POSITION_Y, TINT[0].0, TINT[1].0];
    let mut pairs: Vec<(u32, u32)> = source.pairs().into_iter().filter(|(b, _)| !mine.contains(b) && *b != TINT[2].0).collect();
    let bone: usize = l.add_name(BONE_NAME)?;
    pairs.push((fx::BONE, (TEXT << 24) | bone as u32));
    for (bit, want) in TINT.into_iter().chain([(fx::SCALE, SIZE)]) {
        let at: u32 = l.direct_f32(want).ok_or_else(|| bad("the effect link has no stored value for the light"))?;
        pairs.push((bit, at));
    }
    let navi: usize = l.user(NAVI).ok_or_else(|| bad("Navi has no effect entry"))?;
    l.add_call(navi, LIGHT_KEY, Param::from_pairs(&pairs)?)?;
    let out: Vec<u8> = l.write()?;
    let back: Link = Link::parse(&out)?;
    if back.user(NAVI).and_then(|u| back.find_key(u, LIGHT_KEY)).is_none() {
        return Err(bad("the effect link does not read back"));
    }
    Ok(out)
}

pub fn light_graph(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    if hook::has(raw, LIGHT_KEY) {
        return Err(bad("Navi's graph is already patched"));
    }
    let old: usize = graft::root(&a).ok_or_else(|| bad("Navi's graph has no root"))?;
    let cue: usize = fx::cue(&mut a, "ootrr navi light", LIGHT_KEY)?;
    let top: usize = a.add_node(&hook::both("ootrr navi light and rest", old, cue))?;
    graft::set_root(&mut a, top)?;
    let wrong: Vec<String> = audit(&a);
    if !wrong.is_empty() {
        return Err(bad(&wrong.join("; ")));
    }
    a.write()
}

fn pack(rf: &mut Romfs, have: Have, path: &str, f: impl FnOnce(&mut Vec<Entry>) -> Res<()>) -> Res<Out> {
    let (z, old, mut es): (Vec<u8>, usize, Vec<Entry>) = hook::opened(rf, have, path)?;
    f(&mut es)?;
    let out: Vec<u8> = sarc::write(&es)?;
    Ok(Out { path: path.to_string(), old, new: out.len(), z: zs::compress_raw(&out, zs::dict_of(&z))? })
}

pub fn stage(rf: &mut Romfs, have: Have) -> Res<Vec<Out>> {
    let mut outs: Vec<Out> = Vec::new();
    outs.push(pack(rf, have, PALETTES, |es| {
        let mut n: usize = 0;
        for e in es.iter_mut().filter(|e| darkens(&e.name)) {
            let (data, changed): (Vec<u8>, usize) = palette(&e.data)?;
            e.data = data;
            n += changed;
        }
        if n == 0 {
            return Err(bad("no light value was found to darken"));
        }
        Ok(())
    })?);
    for map in OUTDOORS {
        outs.push(edit_plain(rf, have, &weather_file(map), storm)?);
    }
    outs.push(edit_zs(rf, have, EFFECT_FILES, effect_files)?);
    outs.push(edit_zs(rf, have, elink::FILE, light_link)?);
    outs.push(pack(rf, have, NAVI_PACK, |es| {
        let data: Vec<u8> = sarc::get(es, NAVI_GRAPH).map(|e| e.data.clone()).ok_or_else(|| bad("Navi's graph is gone"))?;
        let new: Vec<u8> = light_graph(&data)?;
        if !sarc::set(es, NAVI_GRAPH, new) {
            return Err(bad("Navi's graph could not be replaced"));
        }
        Ok(())
    })?);
    Ok(outs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dump() -> Option<std::path::PathBuf> {
        let p: std::path::PathBuf = std::env::var_os("OOTRR_ROMFS").map(std::path::PathBuf::from)?;
        if p.is_dir() { Some(p) } else { None }
    }

    #[test]
    fn cutscene_and_default_palettes_are_left_alone() {
        assert!(darkens("WorldMgr/ResEnvPalette/ForestTemple.game__wm__ResEnvPalette.bgyml"));
        assert!(!darkens("WorldMgr/ResEnvPalette/Dm_Kokiri_0050.game__wm__ResEnvPalette.bgyml"));
        assert!(!darkens("WorldMgr/ResEnvPalette/Default.game__wm__ResEnvPalette.bgyml"));
        assert!(!darkens("WorldMgr/ResEnvPaletteTimeTable/MainField_Bluesky.game__wm__ResEnvPaletteTimeTable.bgyml"));
    }

    #[test]
    fn the_real_game_files_take_every_edit_once() {
        let Some(dir) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let outs: Vec<Out> = stage(&mut rf, &|_| None).unwrap();
        assert_eq!(outs.len(), 4 + OUTDOORS.len());
        let seen = |p: &str| -> Option<Vec<u8>> { outs.iter().find(|x| x.path == p).map(|x| x.z.clone()) };
        let link: Vec<u8> = rf.zs.decompress(&seen(elink::FILE).unwrap()).unwrap();
        let l: Link = Link::parse(&link).unwrap();
        let navi: usize = l.user(NAVI).unwrap();
        let call: usize = l.find_key(navi, LIGHT_KEY).unwrap();
        let p: &Param = l.param_at(l.users[navi].calls[call].param_pos()).unwrap();
        assert_eq!(p.get(fx::RUNTIME_NAME).and_then(|v| l.text(v)), Some("SpiritStone_PointLight_Infinity_00"));
        assert!(light_link(&link).is_err());
        let files: Vec<u8> = rf.zs.decompress(&seen(EFFECT_FILES).unwrap()).unwrap();
        assert!(effect_files(&files).is_err());
        assert!(stage(&mut rf, &seen).is_err());
        let wet: Byml = Byml::parse(&seen(&weather_file("HyruleField_Child")).unwrap()).unwrap();
        assert_eq!(wet.root.get(WEATHER).and_then(|w| w.get(WEATHER_FILE)).and_then(Node::as_str), Some(STORM));
    }
}
