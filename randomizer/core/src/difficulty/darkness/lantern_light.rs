use crate::byml::{Byml, Node};
use crate::difficulty::darkness::navi_light::{raise, rig_entry, staged_len, LIGHT_PEER};
use crate::error::{Error as E, Res};
use crate::modpack::Pack;
use crate::qol::{edit_plain, Have};
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::staging::Out;

const GROUP_FILE: &str = "System/GameGraphics/LocationalLightRigGroupSetting/Gimmick4.game__gfx__LocationalLightRigGroupSetting.bgyml";
const TIMETABLE_FILE: &str = "System/GameGraphics/LightTimeTableList/Main.game__gfx__LightTimeTableList.bgyml";
const FOG_FILE: &str = "System/GameGraphics/VolumeFogAreaParam/SceneConnectArea_White_HrlField_04.game__gfx__VolumeFogAreaParam.bgyml";
const LIST: &str = "LightRigSettingList";
const RIVER_TIMETABLE: &str = "HrlField_ZoraRiverEntrance";
const RIVER_LIGHT: f32 = 0.002;
const RIVER_COLOR: f32 = 0.0;
const FOG_SCALES: [(&str, &str, f32); 3] =
    [("Fog1Params", "EmissionRate", 0.05), ("Fog1Params", "MieScatterRate", 0.15), ("Fog2Params", "MieScatterRate", 0.15)];
const ENTRY_ROOM: u32 = 0x200;

struct Glow {
    intensity: f32,
    radius: f32,
    temp: f32,
}

struct Lantern {
    glow: Glow,
    y: f32,
    z: f32,
    classes: &'static [&'static str],
}

const TALL: Glow = Glow { intensity: 12.0, radius: 0.30, temp: 2400.0 };
const LOW: Glow = Glow { intensity: 8.0, radius: 0.25, temp: 2400.0 };
const TEMPLE: Glow = Glow { intensity: 3.0, radius: 0.25, temp: 2400.0 };
const OIL: Glow = Glow { intensity: 4.0, radius: 0.25, temp: 2400.0 };
const BONFIRE: Glow = Glow { intensity: 14.0, radius: 0.35, temp: 2000.0 };
const STOVE: Glow = Glow { intensity: 4.0, radius: 0.25, temp: 2000.0 };
const TORCH_TALL: Glow = Glow { intensity: 12.0, radius: 0.30, temp: 2100.0 };
const TORCH_WALL: Glow = Glow { intensity: 8.0, radius: 0.25, temp: 2100.0 };
const GTG_HANG: Glow = Glow { intensity: 6.0, radius: 0.25, temp: 2200.0 };
const GTG_CANDLE: Glow = Glow { intensity: 4.0, radius: 0.25, temp: 2200.0 };
const BOWLING: Glow = Glow { intensity: 4.0, radius: 0.25, temp: 2400.0 };
const LAMP_PLANT: Glow = Glow { intensity: 2.0, radius: 0.20, temp: 2400.0 };
const GORON_HANG: Glow = Glow { intensity: 8.0, radius: 0.30, temp: 2200.0 };
const GORON_FLOOR: Glow = Glow { intensity: 6.0, radius: 0.30, temp: 2200.0 };
const GORON_LARGE: Glow = Glow { intensity: 12.0, radius: 0.35, temp: 2200.0 };
const GORON_SMALL: Glow = Glow { intensity: 4.0, radius: 0.25, temp: 2200.0 };
const GORON_COAL: Glow = Glow { intensity: 6.0, radius: 0.25, temp: 2000.0 };
const FUSE: Glow = Glow { intensity: 4.0, radius: 0.40, temp: 2400.0 };

const fn lantern(glow: Glow, y: f32, z: f32, classes: &'static [&'static str]) -> Lantern {
    Lantern { glow, y, z, classes }
}

const LANTERNS: [Lantern; 52] = [
    lantern(TALL, -0.19, 0.0, &["Land_Kakariko_Lamp_A_01", "Land_Kakariko_Lamp_A_08"]),
    lantern(TALL, -0.40, 0.0, &["Land_Kakariko_Lamp_A_02"]),
    lantern(TALL, -0.28, 0.0, &["Land_Kakariko_Lamp_A_04"]),
    lantern(TALL, -0.33, 0.0, &["Land_Kakariko_Lamp_A_05", "Land_Kakariko_Lamp_A_06", "Land_Kakariko_Lamp_A_07"]),
    lantern(TALL, -0.41, 0.0, &["Land_DampeGrave_Lamp_A_01"]),
    lantern(LOW, 0.24, 0.0, &["Land_Kakariko_Lamp_B_01"]),
    lantern(LOW, 0.38, 0.0, &["Land_Kakariko_Lamp_B_02"]),
    lantern(LOW, 0.27, 0.0, &["Land_LakeHrl_Lantern_A_01"]),
    lantern(LOW, -0.61, 0.0, &["Land_LakeHrl_Lantern_B_01"]),
    lantern(LOW, -0.32, 0.0, &["Land_LakeHrl_Lantern_B_02"]),
    lantern(TEMPLE, 0.24, 0.53, &["Land_ForestTemple_Lamp_B_01"]),
    lantern(TEMPLE, -2.74, 0.0, &["Land_ForestTemple_Lamp_C_01", "Land_ForestTemple_Lamp_C_01_Default"]),
    lantern(TEMPLE, -0.97, 0.0, &["Land_ForestTemple_Lamp_C_02"]),
    lantern(TEMPLE, 0.38, 0.40, &["Land_ForestTemple_Lamp_D_01"]),
    lantern(LOW, 0.33, 0.0, &["Land_Gerudo_FortressExteriorLamp_A_01"]),
    lantern(LOW, 0.38, 0.0, &["Land_Gerudo_FortressExteriorLamp_A_02"]),
    lantern(OIL, -0.09, 0.36, &["Land_Gerudo_FortressPrisonOilLamp_A_01"]),
    lantern(OIL, 0.23, 0.0, &["Land_Gerudo_FortressPrisonOilLamp_A_02"]),
    lantern(TEMPLE, -0.37, 0.12, &["Land_ShadowTemple_Lamp_A_01", "Land_ShadowTemple_Lamp_A_03"]),
    lantern(TEMPLE, 4.92, 0.0, &["Land_ShadowTemple_Lamp_A_04", "Land_ShadowTemple_Lamp_A_07"]),
    lantern(TEMPLE, 1.73, 0.28, &["Land_SpiritTemple_Lamp_A_01", "Land_SpiritTemple_Lamp_A_03"]),
    lantern(TEMPLE, 0.53, 0.23, &["Land_SpiritTemple_Lamp_A_02"]),
    lantern(BONFIRE, 2.0, 0.0, &["Land_Kakariko_Bonfire_A_01"]),
    lantern(STOVE, 0.9, 0.0, &["Land_Kakariko_CookingStove_A_01"]),
    lantern(TORCH_TALL, 0.90, 0.35, &["Land_HrlField_Torch_A_01"]),
    lantern(TORCH_TALL, 2.05, 0.0, &["Land_GerudoValley_Torch_A_01", "Land_GerudoValley_Torch_A_01_B"]),
    lantern(TORCH_TALL, 1.90, 0.0, &["Land_DesertColossus_Torch_A_01"]),
    lantern(TORCH_WALL, 0.35, 0.30, &["Land_Gerudo_FortressWallTorch_A_01"]),
    lantern(TORCH_WALL, 0.90, 0.40, &["Land_GerudoTraining_Torch_A_01"]),
    lantern(TORCH_WALL, 0.50, 0.0, &["Land_GerudoTraining_Torch_B_01"]),
    lantern(TORCH_WALL, 0.75, 0.50, &["Land_GerudoTraining_Torch_C_01"]),
    lantern(GTG_HANG, -4.90, 0.0, &["Land_GerudoTraining_HangingLight_A_01"]),
    lantern(GTG_CANDLE, 0.10, 0.40, &["Land_GerudoTraining_CandleStick_A_01"]),
    lantern(TEMPLE, 0.0, 0.20, &["Land_WaterTemple_Light_A_01", "Land_WaterTemple_Light_A_02"]),
    lantern(TEMPLE, 0.0, 0.25, &["Land_WaterTemple_Light_B_01"]),
    lantern(TEMPLE, -0.60, 0.0, &["Land_WaterTemple_Light_D_01"]),
    lantern(BOWLING, -1.30, 0.20, &["Land_HrlCity_ShopBombBoring_Inside_CeilingLamp"]),
    lantern(LAMP_PLANT, 0.40, 0.0, &["Land_Kokiri_LampPlant_A_01"]),
    lantern(LAMP_PLANT, 1.10, 0.70, &["Land_Kokiri_LampPlant_A_08"]),
    lantern(GORON_HANG, -1.0, 0.0, &["Land_Goron_Prop_A_04"]),
    lantern(GORON_HANG, -0.75, 0.0, &["Land_Goron_Prop_A_08"]),
    lantern(GORON_HANG, -1.20, 0.0, &["Land_Goron_Prop_A_26"]),
    lantern(GORON_FLOOR, 0.60, 0.0, &["Land_Goron_Prop_A_14", "Land_Goron_Prop_A_15"]),
    lantern(GORON_FLOOR, 0.55, 0.0, &["Land_Goron_Prop_A_16"]),
    lantern(GORON_FLOOR, 1.0, 0.0, &["Land_Goron_Prop_A_17"]),
    lantern(GORON_LARGE, 0.95, 0.0, &["Land_Goron_Prop_A_55", "Land_Goron_Prop_A_56"]),
    lantern(GORON_SMALL, 0.55, 0.0, &["Land_Goron_Prop_A_48"]),
    lantern(GORON_SMALL, 1.20, 3.02, &["Land_Goron_Prop_A_50"]),
    lantern(GORON_COAL, -0.20, 0.60, &["Land_Goron_Prop_A_73"]),
    lantern(TORCH_TALL, 1.60, 0.0, &["Obj_CandleStick_A_01"]),
    lantern(FUSE, 0.45, 0.0, &["Item_Bomb"]),
    lantern(FUSE, 0.35, 0.0, &["Item_Bombchu"]),
];

fn bad(m: &str) -> E {
    E::Msg(format!("extra darkness lantern lights: {m}"))
}

pub fn sources() -> Vec<String> {
    [GROUP_FILE, TIMETABLE_FILE, FOG_FILE, LIGHT_PEER].map(str::to_string).to_vec()
}

fn light_name(i: usize) -> String {
    format!("Ootrr_Lantern_{i:02}")
}

fn light_file(i: usize) -> String {
    format!("System/GameGraphics/LocationalLightRigPointSetting/{}.game__gfx__LocationalLightRigPointSetting.bgyml", light_name(i))
}

fn light_ref(i: usize) -> String {
    format!("Work/{}", light_file(i).replace(".bgyml", ".gyml"))
}

fn actor_ref(class: &str) -> String {
    format!("Work/Actor/{class}.engine__actor__ActorParam.gyml")
}

fn light(version: u16, i: usize, l: &Lantern) -> Res<Vec<u8>> {
    let mut offset: Node = Node::Map(Vec::new());
    for (k, v) in [("X", 0.0), ("Y", l.y), ("Z", l.z)] {
        offset.set(k, Node::F32(v));
    }
    let mut root: Node = Node::Map(Vec::new());
    root.set("ColorTemperature", Node::F32(l.glow.temp));
    root.set("Intensity", Node::F32(l.glow.intensity));
    root.set("IsEnableExposure", Node::Bool(false));
    root.set("IsUseColorTemperature", Node::Bool(true));
    root.set("IsValidVolumeFog", Node::Bool(false));
    root.set("Name", Node::Str(light_name(i)));
    root.set("PositionOffset", offset);
    root.set("SourceRadius", Node::F32(l.glow.radius));
    Byml { root, version, big: false }.write()
}

fn add_lanterns(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let Some(Node::Arr(list)) = y.root.get_mut(LIST) else {
        return Err(bad("the actor light list is missing"));
    };
    for (i, l) in LANTERNS.iter().enumerate() {
        for class in l.classes {
            let actor: String = actor_ref(class);
            if !list.iter().any(|e| e.get("Actor").and_then(Node::as_str) == Some(actor.as_str())) {
                list.push(rig_entry(&actor, &light_ref(i)));
            }
        }
    }
    y.write()
}

fn scale(n: Option<&mut Node>, by: f32, what: &str) -> Res<()> {
    let Some(Node::F32(v)) = n else {
        return Err(bad(&format!("{what} is not a number")));
    };
    *v *= by;
    Ok(())
}

fn dim_river_light(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let Some(Node::Arr(rows)) =
        y.root.get_mut("TimeTableList").and_then(|t| t.get_mut(RIVER_TIMETABLE)).and_then(|t| t.get_mut("TimeTableArray"))
    else {
        return Err(bad("the Zora's River entrance timetable is missing"));
    };
    for row in rows {
        scale(row.get_mut("Intensity"), RIVER_LIGHT, "a Zora's River entrance intensity")?;
        for k in ["R", "G", "B"] {
            scale(row.get_mut("Color").and_then(|c| c.get_mut(k)), RIVER_COLOR, "a Zora's River entrance color")?;
        }
    }
    y.write()
}

fn dim_river_fog(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    for (layer, rate, by) in FOG_SCALES {
        let alpha: Option<&mut Node> = y.root.get_mut(layer).and_then(|l| l.get_mut(rate)).and_then(|r| r.get_mut("A"));
        scale(alpha, by, &format!("{layer} {rate}"))?;
    }
    y.write()
}

pub fn stage(rf: &Romfs, have: Have) -> Res<Vec<Out>> {
    let version: u16 = Byml::parse(&rf.read(LIGHT_PEER)?)?.version;
    let mut outs: Vec<Out> = vec![
        edit_plain(rf, have, GROUP_FILE, add_lanterns)?,
        edit_plain(rf, have, TIMETABLE_FILE, dim_river_light)?,
        edit_plain(rf, have, FOG_FILE, dim_river_fog)?,
    ];
    for (i, l) in LANTERNS.iter().enumerate() {
        let z: Vec<u8> = light(version, i, l)?;
        outs.push(Out { path: light_file(i), old: 0, new: z.len(), z });
    }
    Ok(outs)
}

pub fn size_with(rf: &Romfs, t: &mut Rst, len_of: &dyn Fn(&str) -> Res<usize>) -> Res<()> {
    let classes: u32 = LANTERNS.iter().map(|l| l.classes.len() as u32).sum();
    for (path, room) in [(GROUP_FILE, ENTRY_ROOM * classes), (TIMETABLE_FILE, 0), (FOG_FILE, 0)] {
        raise(rf, t, path, path, len_of(path)?, room)?;
    }
    for i in 0..LANTERNS.len() {
        let path: String = light_file(i);
        raise(rf, t, LIGHT_PEER, &path, len_of(&path)?, 0)?;
    }
    Ok(())
}

pub fn size(rf: &Romfs, pack: &Pack, t: &mut Rst) -> Res<()> {
    size_with(rf, t, &|path| staged_len(pack, path))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::difficulty::darkness;
    use crate::enemy_souls::Mode;
    use crate::murmur::murmur3_32 as mm3;

    const GORON_CITY: [(&str, usize); 13] = [
        ("Land_Goron_Prop_A_04", 8),
        ("Land_Goron_Prop_A_08", 18),
        ("Land_Goron_Prop_A_26", 3),
        ("Land_Goron_Prop_A_14", 18),
        ("Land_Goron_Prop_A_15", 14),
        ("Land_Goron_Prop_A_16", 13),
        ("Land_Goron_Prop_A_17", 10),
        ("Land_Goron_Prop_A_55", 2),
        ("Land_Goron_Prop_A_56", 2),
        ("Land_Goron_Prop_A_48", 4),
        ("Land_Goron_Prop_A_50", 1),
        ("Land_Goron_Prop_A_73", 4),
        ("Obj_CandleStick_A_01", 2),
    ];

    const COOLER: [(&str, f32); 25] = [
        ("Land_Goron_Prop_A_04", 2200.0),
        ("Land_Goron_Prop_A_08", 2200.0),
        ("Land_Goron_Prop_A_26", 2200.0),
        ("Land_Goron_Prop_A_14", 2200.0),
        ("Land_Goron_Prop_A_15", 2200.0),
        ("Land_Goron_Prop_A_16", 2200.0),
        ("Land_Goron_Prop_A_17", 2200.0),
        ("Land_Goron_Prop_A_55", 2200.0),
        ("Land_Goron_Prop_A_56", 2200.0),
        ("Land_Goron_Prop_A_48", 2200.0),
        ("Land_Goron_Prop_A_50", 2200.0),
        ("Land_Goron_Prop_A_73", 2000.0),
        ("Obj_CandleStick_A_01", 2100.0),
        ("Land_Kakariko_Bonfire_A_01", 2000.0),
        ("Land_Kakariko_CookingStove_A_01", 2000.0),
        ("Land_HrlField_Torch_A_01", 2100.0),
        ("Land_GerudoValley_Torch_A_01", 2100.0),
        ("Land_GerudoValley_Torch_A_01_B", 2100.0),
        ("Land_DesertColossus_Torch_A_01", 2100.0),
        ("Land_Gerudo_FortressWallTorch_A_01", 2100.0),
        ("Land_GerudoTraining_Torch_A_01", 2100.0),
        ("Land_GerudoTraining_Torch_B_01", 2100.0),
        ("Land_GerudoTraining_Torch_C_01", 2100.0),
        ("Land_GerudoTraining_HangingLight_A_01", 2200.0),
        ("Land_GerudoTraining_CandleStick_A_01", 2200.0),
    ];

    const WANT: [(&str, f32, f32, f32, f32); 63] = [
        ("Land_Goron_Prop_A_04", -1.0, 0.0, 8.0, 0.30),
        ("Land_Goron_Prop_A_08", -0.75, 0.0, 8.0, 0.30),
        ("Land_Goron_Prop_A_26", -1.20, 0.0, 8.0, 0.30),
        ("Land_Goron_Prop_A_14", 0.60, 0.0, 6.0, 0.30),
        ("Land_Goron_Prop_A_15", 0.60, 0.0, 6.0, 0.30),
        ("Land_Goron_Prop_A_16", 0.55, 0.0, 6.0, 0.30),
        ("Land_Goron_Prop_A_17", 1.0, 0.0, 6.0, 0.30),
        ("Land_Goron_Prop_A_55", 0.95, 0.0, 12.0, 0.35),
        ("Land_Goron_Prop_A_56", 0.95, 0.0, 12.0, 0.35),
        ("Land_Goron_Prop_A_48", 0.55, 0.0, 4.0, 0.25),
        ("Land_Goron_Prop_A_50", 1.20, 3.02, 4.0, 0.25),
        ("Land_Goron_Prop_A_73", -0.20, 0.60, 6.0, 0.25),
        ("Obj_CandleStick_A_01", 1.60, 0.0, 12.0, 0.30),
        ("Item_Bomb", 0.45, 0.0, 4.0, 0.40),
        ("Item_Bombchu", 0.35, 0.0, 4.0, 0.40),
        ("Land_Kakariko_Lamp_A_01", -0.19, 0.0, 12.0, 0.30),
        ("Land_Kakariko_Lamp_A_02", -0.40, 0.0, 12.0, 0.30),
        ("Land_Kakariko_Lamp_A_04", -0.28, 0.0, 12.0, 0.30),
        ("Land_Kakariko_Lamp_A_05", -0.33, 0.0, 12.0, 0.30),
        ("Land_Kakariko_Lamp_A_06", -0.33, 0.0, 12.0, 0.30),
        ("Land_Kakariko_Lamp_A_07", -0.33, 0.0, 12.0, 0.30),
        ("Land_Kakariko_Lamp_A_08", -0.19, 0.0, 12.0, 0.30),
        ("Land_DampeGrave_Lamp_A_01", -0.41, 0.0, 12.0, 0.30),
        ("Land_Kakariko_Lamp_B_01", 0.24, 0.0, 8.0, 0.25),
        ("Land_Kakariko_Lamp_B_02", 0.38, 0.0, 8.0, 0.25),
        ("Land_LakeHrl_Lantern_A_01", 0.27, 0.0, 8.0, 0.25),
        ("Land_LakeHrl_Lantern_B_01", -0.61, 0.0, 8.0, 0.25),
        ("Land_LakeHrl_Lantern_B_02", -0.32, 0.0, 8.0, 0.25),
        ("Land_ForestTemple_Lamp_B_01", 0.24, 0.53, 3.0, 0.25),
        ("Land_ForestTemple_Lamp_C_01", -2.74, 0.0, 3.0, 0.25),
        ("Land_ForestTemple_Lamp_C_01_Default", -2.74, 0.0, 3.0, 0.25),
        ("Land_ForestTemple_Lamp_C_02", -0.97, 0.0, 3.0, 0.25),
        ("Land_ForestTemple_Lamp_D_01", 0.38, 0.40, 3.0, 0.25),
        ("Land_Gerudo_FortressExteriorLamp_A_01", 0.33, 0.0, 8.0, 0.25),
        ("Land_Gerudo_FortressExteriorLamp_A_02", 0.38, 0.0, 8.0, 0.25),
        ("Land_Gerudo_FortressPrisonOilLamp_A_01", -0.09, 0.36, 4.0, 0.25),
        ("Land_Gerudo_FortressPrisonOilLamp_A_02", 0.23, 0.0, 4.0, 0.25),
        ("Land_ShadowTemple_Lamp_A_01", -0.37, 0.12, 3.0, 0.25),
        ("Land_ShadowTemple_Lamp_A_03", -0.37, 0.12, 3.0, 0.25),
        ("Land_ShadowTemple_Lamp_A_04", 4.92, 0.0, 3.0, 0.25),
        ("Land_ShadowTemple_Lamp_A_07", 4.92, 0.0, 3.0, 0.25),
        ("Land_SpiritTemple_Lamp_A_01", 1.73, 0.28, 3.0, 0.25),
        ("Land_SpiritTemple_Lamp_A_02", 0.53, 0.23, 3.0, 0.25),
        ("Land_SpiritTemple_Lamp_A_03", 1.73, 0.28, 3.0, 0.25),
        ("Land_Kakariko_Bonfire_A_01", 2.0, 0.0, 14.0, 0.35),
        ("Land_Kakariko_CookingStove_A_01", 0.9, 0.0, 4.0, 0.25),
        ("Land_HrlField_Torch_A_01", 0.90, 0.35, 12.0, 0.30),
        ("Land_GerudoValley_Torch_A_01", 2.05, 0.0, 12.0, 0.30),
        ("Land_GerudoValley_Torch_A_01_B", 2.05, 0.0, 12.0, 0.30),
        ("Land_DesertColossus_Torch_A_01", 1.90, 0.0, 12.0, 0.30),
        ("Land_Gerudo_FortressWallTorch_A_01", 0.35, 0.30, 8.0, 0.25),
        ("Land_GerudoTraining_Torch_A_01", 0.90, 0.40, 8.0, 0.25),
        ("Land_GerudoTraining_Torch_B_01", 0.50, 0.0, 8.0, 0.25),
        ("Land_GerudoTraining_Torch_C_01", 0.75, 0.50, 8.0, 0.25),
        ("Land_GerudoTraining_HangingLight_A_01", -4.90, 0.0, 6.0, 0.25),
        ("Land_GerudoTraining_CandleStick_A_01", 0.10, 0.40, 4.0, 0.25),
        ("Land_WaterTemple_Light_A_01", 0.0, 0.20, 3.0, 0.25),
        ("Land_WaterTemple_Light_A_02", 0.0, 0.20, 3.0, 0.25),
        ("Land_WaterTemple_Light_B_01", 0.0, 0.25, 3.0, 0.25),
        ("Land_WaterTemple_Light_D_01", -0.60, 0.0, 3.0, 0.25),
        ("Land_HrlCity_ShopBombBoring_Inside_CeilingLamp", -1.30, 0.20, 4.0, 0.25),
        ("Land_Kokiri_LampPlant_A_01", 0.40, 0.0, 2.0, 0.20),
        ("Land_Kokiri_LampPlant_A_08", 1.10, 0.70, 2.0, 0.20),
    ];

    fn none(_: &str) -> Option<Vec<u8>> {
        None
    }

    fn romfs() -> Option<Romfs> {
        let dir: PB = ootrr_game::test_romfs::path();
        dir.is_dir().then(|| Romfs::open(&dir).unwrap())
    }

    fn staged_at(rf: &mut Romfs, level: i64) -> Vec<Out> {
        let mut notes: Vec<String> = Vec::new();
        darkness::stage(rf, &none, "lantern-light", level, Mode::Off, &mut notes).unwrap()
    }

    fn root_of(outs: &[Out], path: &str) -> Node {
        Byml::parse(&outs.iter().find(|o| o.path == path).unwrap().z).unwrap().root
    }

    fn vanilla(rf: &Romfs, path: &str) -> Node {
        Byml::parse(&rf.read(path).unwrap()).unwrap().root
    }

    fn num(n: Option<&Node>) -> f32 {
        match n {
            Some(Node::F32(v)) => *v,
            other => panic!("not a float: {other:?}"),
        }
    }

    #[test]
    fn feat_lantern_light_off_writes_nothing_and_leaves_the_size_table_alone() {
        let Some(mut rf) = romfs() else {
            return;
        };
        assert!(staged_at(&mut rf, 0).is_empty());
        let pack: Pack = Pack { root: PB::from("unused-root"), work: PB::from("unused-work") };
        let before: Rst = crate::rsizetable::load(&mut rf).unwrap();
        let mut rst: Option<Rst> = Some(crate::rsizetable::load(&mut rf).unwrap());
        assert_eq!(darkness::write(&mut rf, &pack, &mut rst, "lantern-light", 0).unwrap(), 0);
        assert!(rst == Some(before));
    }

    #[test]
    fn feat_lantern_light_skips_nothing_the_game_already_lights() {
        let Some(rf) = romfs() else {
            return;
        };
        let wanted: Vec<String> = WANT.iter().map(|w| actor_ref(w.0)).collect();
        let files: Vec<String> = rf.list("System/GameGraphics/LocationalLightRigGroupSetting").unwrap();
        assert!(files.iter().any(|f| f == GROUP_FILE));
        for f in &files {
            for e in vanilla(&rf, f).get(LIST).and_then(Node::as_arr).unwrap_or_default() {
                let lit: bool = ["PointLightRigSetting", "SpotLightRigSetting"].iter().any(|k| e.get(k).and_then(Node::as_str).is_some_and(|s| !s.is_empty()));
                let actor: &str = e.get("Actor").and_then(Node::as_str).unwrap_or_default();
                assert!(!lit || !wanted.iter().any(|w| w == actor), "{actor} already has a light in {f}");
            }
        }
    }

    #[test]
    fn feat_lantern_light_hangs_a_warm_light_on_every_lantern() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let old: Node = vanilla(&rf, GROUP_FILE);
        let before: &[Node] = old.get(LIST).and_then(Node::as_arr).unwrap();
        for level in [1, 10] {
            let outs: Vec<Out> = staged_at(&mut rf, level);
            let group: Node = root_of(&outs, GROUP_FILE);
            let after: &[Node] = group.get(LIST).and_then(Node::as_arr).unwrap();
            assert_eq!(after.len(), before.len() + WANT.len());
            assert_eq!(&after[..before.len()], before);
            for (class, y, z, intensity, radius) in WANT {
                assert!(rf.has(&format!("Pack/Actor/{class}.pack.zs")).unwrap(), "{class} is not an actor");
                let actor: String = format!("Work/Actor/{class}.engine__actor__ActorParam.gyml");
                let hits: Vec<&Node> = after.iter().filter(|e| e.get("Actor").and_then(Node::as_str) == Some(&actor)).collect();
                assert_eq!(hits.len(), 1, "{class}");
                let e: &Node = hits[0];
                assert_eq!(e.get("BonePrefix").and_then(Node::as_str), Some("Root"));
                assert_eq!(e.get("IsExactMatchBoneName"), Some(&Node::Bool(true)));
                assert_eq!(e.get("RefineType"), before[0].get("RefineType"));
                let target: &str = e.get("PointLightRigSetting").and_then(Node::as_str).unwrap();
                assert_eq!(e.get("PointLightRigHash"), Some(&Node::U32(mm3(target.as_bytes(), 0))));
                let file: String = target.replace("Work/", "").replace(".gyml", ".bgyml");
                assert!(!rf.has(&file).unwrap(), "{file} replaces a game file");
                let l: Node = root_of(&outs, &file);
                assert_eq!(num(l.get("PositionOffset").and_then(|o| o.get("Y"))), y, "{class}");
                assert_eq!(num(l.get("PositionOffset").and_then(|o| o.get("Z"))), z, "{class}");
                let temp: f32 = COOLER.iter().find(|c| c.0 == class).map_or(2400.0, |c| c.1);
                assert_eq!(num(l.get("ColorTemperature")), temp, "{class}");
                assert_eq!(num(l.get("Intensity")), intensity, "{class}");
                assert_eq!(num(l.get("SourceRadius")), radius, "{class}");
                assert_eq!(l.get("IsUseColorTemperature"), Some(&Node::Bool(true)));
                assert_eq!(l.get("IsEnableExposure"), Some(&Node::Bool(false)));
                assert_eq!(l.get("IsValidVolumeFog"), Some(&Node::Bool(false)));
            }
        }
    }

    #[test]
    fn feat_lantern_light_covers_every_goron_city_lantern_in_both_ages() {
        let Some(mut rf) = romfs() else {
            return;
        };
        for age in ["Adult", "Child"] {
            let mut actors: Vec<Node> = Vec::new();
            for part in ["Static", "Dynamic"] {
                let raw: Vec<u8> = rf.read_zs(&format!("Banc/GoronCity/GoronCity_{age}_{part}.bcett.byml.zs")).unwrap();
                actors.extend(Byml::parse(&raw).unwrap().root.get("Actors").and_then(Node::as_arr).unwrap().iter().cloned());
            }
            for (class, count) in GORON_CITY {
                let placed: usize = actors.iter().filter(|a| a.get("Gyaml").and_then(Node::as_str) == Some(class)).count();
                assert_eq!(placed, count, "{class} in {age}");
                assert!(LANTERNS.iter().any(|l| l.classes.contains(&class)), "{class} has no light");
            }
        }
    }

    #[test]
    fn feat_lantern_light_names_every_class_once() {
        let mut classes: Vec<&str> = LANTERNS.iter().flat_map(|l| l.classes.iter().copied()).collect();
        let listed: usize = classes.len();
        classes.sort_unstable();
        classes.dedup();
        assert_eq!(classes.len(), listed);
        assert_eq!(listed, WANT.len());
    }

    #[test]
    fn feat_lantern_light_never_lists_a_lantern_twice() {
        let Some(rf) = romfs() else {
            return;
        };
        let once: Vec<u8> = add_lanterns(&rf.read(GROUP_FILE).unwrap()).unwrap();
        assert_eq!(add_lanterns(&once).unwrap(), once);
    }

    #[test]
    fn feat_lantern_light_dims_only_the_hyrule_field_side_of_zoras_river() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let outs: Vec<Out> = staged_at(&mut rf, 10);
        let mut old: Node = vanilla(&rf, TIMETABLE_FILE);
        let mut new: Node = root_of(&outs, TIMETABLE_FILE);
        let tables: [&mut Node; 2] = [old.get_mut("TimeTableList").unwrap(), new.get_mut("TimeTableList").unwrap()];
        let [was, now]: [&mut Node; 2] = tables;
        assert!(was.get("ZoraRiverEntrance").is_some());
        assert_eq!(now.get("ZoraRiverEntrance"), was.get("ZoraRiverEntrance"));
        let rows = |n: &Node| -> Vec<Node> { n.get(RIVER_TIMETABLE).unwrap().get("TimeTableArray").and_then(Node::as_arr).unwrap().to_vec() };
        let (a, b): (Vec<Node>, Vec<Node>) = (rows(was), rows(now));
        assert!(!a.is_empty());
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(&b) {
            assert_eq!(num(y.get("Intensity")), num(x.get("Intensity")) * 0.002);
            let mut black: Node = x.get("Color").unwrap().clone();
            for k in ["R", "G", "B"] {
                assert!(black.set(k, Node::F32(0.0)));
            }
            assert_ne!(x.get("Color"), Some(&black));
            assert_eq!(y.get("Color"), Some(&black));
            assert_eq!(y.get("Hour"), x.get("Hour"));
        }
        assert!(was.remove(RIVER_TIMETABLE) && now.remove(RIVER_TIMETABLE));
        assert_eq!(now, was);

        let mut fog: Node = vanilla(&rf, FOG_FILE);
        let dim: Node = root_of(&outs, FOG_FILE);
        for (layer, rate, by) in [("Fog1Params", "EmissionRate", 0.05), ("Fog1Params", "MieScatterRate", 0.15), ("Fog2Params", "MieScatterRate", 0.15)] {
            let a: &mut Node = fog.get_mut(layer).unwrap().get_mut(rate).unwrap();
            let want: f32 = num(a.get("A")) * by;
            assert!(want > 0.0);
            a.set("A", Node::F32(want));
        }
        assert_eq!(dim, fog);
    }

    #[test]
    fn feat_lantern_light_sizes_every_new_and_edited_file() {
        let Some(mut rf) = romfs() else {
            return;
        };
        for s in sources() {
            assert!(darkness::sources().contains(&s), "{s} is not a declared source");
        }
        let outs: Vec<Out> = stage(&rf, &none).unwrap();
        assert_eq!(outs.len(), 55);
        let before: Rst = crate::rsizetable::load(&mut rf).unwrap();
        let mut t: Rst = crate::rsizetable::load(&mut rf).unwrap();
        size_with(&rf, &mut t, &|p| Ok(outs.iter().find(|o| o.path == p).unwrap().new)).unwrap();
        for o in &outs {
            let now: usize = t.get(&o.path).unwrap() as usize;
            match before.get(&o.path) {
                Some(was) => assert!(now >= was as usize + o.new.saturating_sub(o.old), "{}", o.path),
                None => assert!(o.old == 0 && now > o.new, "{}", o.path),
            }
        }
        let group: &Out = outs.iter().find(|o| o.path == GROUP_FILE).unwrap();
        let grown: usize = (t.get(GROUP_FILE).unwrap() - before.get(GROUP_FILE).unwrap()) as usize;
        assert!(grown >= group.new - group.old + 0x200 * WANT.len());
    }
}
