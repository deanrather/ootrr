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
const RIVER_LIGHT: f32 = 0.03;
const FOG_SCALES: [(&str, &str, f32); 3] =
    [("Fog1Params", "EmissionRate", 0.05), ("Fog1Params", "MieScatterRate", 0.15), ("Fog2Params", "MieScatterRate", 0.15)];
const COLOR_TEMPERATURE: f32 = 2400.0;
const INTENSITY: f32 = 8.0;
const SOURCE_RADIUS: f32 = 0.25;
const ENTRY_ROOM: u32 = 0x200;
const LANTERNS: [(f32, &[&str]); 10] = [
    (-0.19, &["Land_Kakariko_Lamp_A_01", "Land_Kakariko_Lamp_A_08"]),
    (-0.40, &["Land_Kakariko_Lamp_A_02"]),
    (-0.28, &["Land_Kakariko_Lamp_A_04"]),
    (-0.33, &["Land_Kakariko_Lamp_A_05", "Land_Kakariko_Lamp_A_06", "Land_Kakariko_Lamp_A_07"]),
    (0.24, &["Land_Kakariko_Lamp_B_01"]),
    (0.38, &["Land_Kakariko_Lamp_B_02"]),
    (0.27, &["Land_LakeHrl_Lantern_A_01"]),
    (-0.61, &["Land_LakeHrl_Lantern_B_01"]),
    (-0.32, &["Land_LakeHrl_Lantern_B_02"]),
    (-0.41, &["Land_DampeGrave_Lamp_A_01"]),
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

fn light(version: u16, i: usize, y: f32) -> Res<Vec<u8>> {
    let mut offset: Node = Node::Map(Vec::new());
    for (k, v) in [("X", 0.0), ("Y", y), ("Z", 0.0)] {
        offset.set(k, Node::F32(v));
    }
    let mut root: Node = Node::Map(Vec::new());
    root.set("ColorTemperature", Node::F32(COLOR_TEMPERATURE));
    root.set("Intensity", Node::F32(INTENSITY));
    root.set("IsEnableExposure", Node::Bool(false));
    root.set("IsUseColorTemperature", Node::Bool(true));
    root.set("IsValidVolumeFog", Node::Bool(false));
    root.set("Name", Node::Str(light_name(i)));
    root.set("PositionOffset", offset);
    root.set("SourceRadius", Node::F32(SOURCE_RADIUS));
    Byml { root, version, big: false }.write()
}

fn add_lanterns(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let Some(Node::Arr(list)) = y.root.get_mut(LIST) else {
        return Err(bad("the actor light list is missing"));
    };
    for (i, (_, classes)) in LANTERNS.iter().enumerate() {
        for class in *classes {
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
    for (i, (y, _)) in LANTERNS.iter().enumerate() {
        let z: Vec<u8> = light(version, i, *y)?;
        outs.push(Out { path: light_file(i), old: 0, new: z.len(), z });
    }
    Ok(outs)
}

pub fn size_with(rf: &Romfs, t: &mut Rst, len_of: &dyn Fn(&str) -> Res<usize>) -> Res<()> {
    let classes: u32 = LANTERNS.iter().map(|(_, c)| c.len() as u32).sum();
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

    const WANT: [(&str, f32); 13] = [
        ("Land_Kakariko_Lamp_A_01", -0.19),
        ("Land_Kakariko_Lamp_A_02", -0.40),
        ("Land_Kakariko_Lamp_A_04", -0.28),
        ("Land_Kakariko_Lamp_A_05", -0.33),
        ("Land_Kakariko_Lamp_A_06", -0.33),
        ("Land_Kakariko_Lamp_A_07", -0.33),
        ("Land_Kakariko_Lamp_A_08", -0.19),
        ("Land_Kakariko_Lamp_B_01", 0.24),
        ("Land_Kakariko_Lamp_B_02", 0.38),
        ("Land_LakeHrl_Lantern_A_01", 0.27),
        ("Land_LakeHrl_Lantern_B_01", -0.61),
        ("Land_LakeHrl_Lantern_B_02", -0.32),
        ("Land_DampeGrave_Lamp_A_01", -0.41),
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
    fn feat_lantern_light_hangs_a_warm_light_on_all_thirteen_lanterns() {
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
            for (class, y) in WANT {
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
                assert_eq!(num(l.get("ColorTemperature")), 2400.0);
                assert_eq!(num(l.get("Intensity")), 8.0);
                assert_eq!(num(l.get("SourceRadius")), 0.25);
                assert_eq!(l.get("IsUseColorTemperature"), Some(&Node::Bool(true)));
                assert_eq!(l.get("IsEnableExposure"), Some(&Node::Bool(false)));
                assert_eq!(l.get("IsValidVolumeFog"), Some(&Node::Bool(false)));
            }
        }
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
            assert_eq!(num(y.get("Intensity")), num(x.get("Intensity")) * 0.03);
            assert_eq!(y.get("Color"), x.get("Color"));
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
        assert_eq!(outs.len(), 13);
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
    }
}
