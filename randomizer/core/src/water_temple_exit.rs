//! The Water Temple can be left without a Scale or Iron Boots, in every seed.
//!
//! The temple's first room is a pool of fixed depth: its water (Obj_WaterTemple_WaterPlane_A_01,
//! no presence) stands at y 124, over a floor at y 118.6. To the south (+z) the pool runs under an
//! arch into the flooded tunnel to Lake Hylia: the ceiling dips below the surface at z 40.5 and the
//! tunnel (floor 118.6, ceiling 122.6) runs on from z 46.5. To the north a dry platform at y 124.21
//! (z 30 to 33.3) holds the stairs into the temple. In vanilla:
//!
//! * The exit is an Area of the Common_FieldDungeonEntranceSet AI group with the entrance
//!   WaterTemple_FromLakeHylia, deep in the tunnel (bottom y 114.1, z about 52.5), so leaving
//!   means diving into the tunnel.
//! * The arrival from the lake (start WaterTemple_FromLakeHylia, and its _Air twin) is on the
//!   tunnel floor under the arch (y 118.6 and 120, z 43.6), so an adult without Iron Boots floats
//!   up into the ceiling and swims out north.
//!
//! In a seed:
//!
//! * The exit Area is stretched from the tunnel floor to above the water surface and moved north,
//!   so that it fills the pool from a little south of the platform to under the arch: swimming on
//!   the surface toward the arch leaves the temple, and so does walking the floor with Iron Boots.
//!   The anchor the banc change walks Link to (FieldDungeonEntranceGo) moves into it, under the
//!   arch. Its y Translate is the box's bottom (in vanilla the Area's y is the tunnel floor's
//!   minus 4.5, and its height 7.57 reaches the tunnel ceiling). Whether a Scale is the box's full
//!   size or half of it is not settled (crate::difficulty::gates reads it as half), so the box is
//!   sized to work either way: read as full size it reaches the surface short of the arch, read
//!   as half it stays clear of the platform.
//! * Both lake arrivals move to the platform at the stairs, the map's own default arrival (the
//!   unnamed row of the arrival table), facing north, away from the exit. Arriving there takes no
//!   swimming, and the exit is a short swim south.
//!
//! The entrance actor is untouched, so shuffled entrances still send the exit wherever the Water
//! Temple's lake entrance leads.

use std::path::Path as P;

use crate::byml::{Byml, Node};
use crate::error::{Error, Res};
use crate::romfs::Romfs;
use crate::staging::Out;

pub const STATIC: &str = "Banc/WaterTemple/WaterTemple_Static.bcett.byml.zs";
pub const DYNAMIC: &str = "Banc/WaterTemple/WaterTemple_Dynamic.bcett.byml.zs";
pub const MAP: &str = "WaterTemple";
pub const ENTRANCE_LOGIC: &str = "Common_FieldDungeonEntranceSet";

/// FieldAndDungeonEntranceEventRequestActor WaterTemple_FromLakeHylia (Static), left as it is.
pub const ENTRANCE: u64 = 15195247349712517277;
/// The Area of its AI group (Static).
pub const AREA: u64 = 13231211705367337517;
/// DestinationAnchor FieldDungeonEntranceGo (Static).
pub const GO: u64 = 2845211658311050160;
/// The first room's water (Static), always present.
pub const WATER: u64 = 17231457580651097265;
/// The lake arrivals (Dynamic StartPos actors and arrival table rows).
pub const STARTS: [(u64, &str); 2] = [(4257320464749626379, "WaterTemple_FromLakeHylia"), (413157923610699624, "WaterTemple_FromLakeHylia_Air")];

pub const VANILLA_AREA: [f32; 3] = [-4.5, 114.10709, 52.461983];
pub const VANILLA_SCALE: [f32; 3] = [5.0, 7.5662365, 5.0];
pub const SURFACE: f32 = 124.0;
/// The platform's south edge (its floor at y 124.21 ends here).
pub const PLATFORM_EDGE: f32 = 33.3;
/// Where the ceiling meets the water surface, under the arch.
pub const ARCH: f32 = 40.5;

/// The stretched exit: same bottom, x across the pool, z from short of the arch to the platform.
pub const AREA_AT: [f32; 3] = [-4.5, 114.10709, 42.0];
pub const AREA_SCALE: [f32; 3] = [7.0, 12.9, 7.5];
/// The walk target: inside the Area under the arch, between the surface and the floor.
pub const GO_AT: [f32; 3] = [-4.5, 122.0, 41.5];

pub const NOTE: &str = "The Water Temple can be left without a Scale or Iron Boots. The exit trigger in the flooded entrance tunnel now reaches up to the water surface and out to just under the arch, so swimming from the platform toward the tunnel leaves the temple, and arriving from Lake Hylia puts Link on the platform at the stairs instead of on the tunnel floor.";

fn floats(v: [f32; 3]) -> Node {
    Node::Arr(v.iter().map(|x| Node::F32(*x)).collect())
}

fn hash_of(a: &Node) -> Option<u64> {
    match a.get("Hash") {
        Some(Node::U64(h)) => Some(*h),
        _ => None,
    }
}

pub fn vec3(a: &Node, k: &str) -> Option<[f32; 3]> {
    let t: &[Node] = a.get(k)?.as_arr()?;
    let f = |n: &Node| match n {
        Node::F32(x) => Some(*x),
        _ => None,
    };
    Some([f(t.first()?)?, f(t.get(1)?)?, f(t.get(2)?)?])
}

fn actors_mut(y: &mut Byml) -> Res<&mut Vec<Node>> {
    y.root.get_mut("Actors").and_then(|n| n.as_arr_mut()).ok_or(Error::Format("water temple exit: the map has no actors"))
}

fn find<'a>(actors: &'a mut [Node], h: u64, gyaml: &str) -> Res<&'a mut Node> {
    let a: &mut Node = actors.iter_mut().find(|a| hash_of(a) == Some(h)).ok_or(Error::Format("water temple exit: the map lacks an actor at the entrance"))?;
    if a.get("Gyaml").and_then(|g| g.as_str()) != Some(gyaml) {
        return Err(Error::Format("water temple exit: an actor at the entrance is not the expected one"));
    }
    Ok(a)
}

fn named<'a>(actors: &'a mut [Node], h: u64, gyaml: &str, name: &str) -> Res<&'a mut Node> {
    let a: &mut Node = find(actors, h, gyaml)?;
    if a.get("Name").and_then(|n| n.as_str()) != Some(name) {
        return Err(Error::Format("water temple exit: an actor at the entrance has another name"));
    }
    Ok(a)
}

/// The AI group that runs the exit must name both the entrance and its Area.
fn check_group(y: &Byml) -> Res<()> {
    let groups: &[Node] = y.root.get("AiGroups").and_then(|n| n.as_arr()).ok_or(Error::Format("water temple exit: the map has no AI groups"))?;
    let ok: bool = groups.iter().any(|g| {
        let logic: bool = g.get("Logic").and_then(|l| l.as_str()).is_some_and(|l| l.contains(ENTRANCE_LOGIC));
        let refs: Vec<u64> = g
            .get("References")
            .and_then(|r| r.as_arr())
            .map(|r| r.iter().filter_map(|x| match x.get("Reference") { Some(Node::U64(h)) => Some(*h), _ => None }).collect())
            .unwrap_or_default();
        logic && refs.contains(&ENTRANCE) && refs.contains(&AREA)
    });
    if !ok {
        return Err(Error::Format("water temple exit: the exit's AI group does not name its Area"));
    }
    Ok(())
}

pub fn patch_static(y: &mut Byml) -> Res<()> {
    check_group(y)?;
    let actors: &mut Vec<Node> = actors_mut(y)?;
    named(actors, ENTRANCE, crate::entrances::ENTRANCE, "WaterTemple_FromLakeHylia")?;
    let area: &mut Node = find(actors, AREA, "Area")?;
    if vec3(area, "Translate") != Some(VANILLA_AREA) || vec3(area, "Scale") != Some(VANILLA_SCALE) || area.get("Presence").is_some() {
        return Err(Error::Format("water temple exit: the exit Area is not where the game has it"));
    }
    area.set("Translate", floats(AREA_AT));
    area.set("Scale", floats(AREA_SCALE));
    named(actors, GO, "DestinationAnchor", "FieldDungeonEntranceGo")?.set("Translate", floats(GO_AT));
    Ok(())
}

/// The platform: the map's unnamed (default) arrival row.
pub fn platform(table: &Byml) -> Res<[f32; 3]> {
    crate::start_table::trans(table, MAP, "").ok_or(Error::Format("water temple exit: the arrival table has no default Water Temple arrival"))
}

pub fn patch_dynamic(y: &mut Byml, at: [f32; 3]) -> Res<()> {
    let actors: &mut Vec<Node> = actors_mut(y)?;
    for (h, name) in STARTS {
        let a: &mut Node = named(actors, h, "StartPos", name)?;
        if vec3(a, "Translate") == Some(at) {
            return Err(Error::Format("water temple exit: a lake arrival is already on the platform"));
        }
        a.set("Translate", floats(at));
    }
    Ok(())
}

fn write(y: &Byml) -> Res<Vec<u8>> {
    let out: Vec<u8> = y.write()?;
    if Byml::parse(&out)?.root != y.root {
        return Err(Error::Format("water temple exit: the patched map does not read back"));
    }
    Ok(out)
}

pub fn static_bytes(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    patch_static(&mut y)?;
    write(&y)
}

pub fn dynamic_bytes(raw: &[u8], at: [f32; 3]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    patch_dynamic(&mut y, at)?;
    write(&y)
}

pub fn arrivals(at: [f32; 3]) -> Vec<crate::start_table::Row<'static>> {
    STARTS.iter().map(|(_, n)| (MAP, *n, at)).collect()
}

pub fn stage(rf: &mut Romfs, more: &mut Vec<Out>, work: &P) -> Res<()> {
    let at: [f32; 3] = platform(&Byml::parse(&rf.read_zs(crate::start_table::FILE)?)?)?;
    crate::staging::edit_staged(rf, more, work, STATIC, true, static_bytes)?;
    crate::staging::edit_staged(rf, more, work, DYNAMIC, true, |r| dynamic_bytes(r, at))?;
    crate::start_table::stage(rf, more, work, &arrivals(at))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rom() -> Option<Romfs> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return None;
        }
        Some(Romfs::open(&p).unwrap())
    }

    fn actors(b: &[u8]) -> Vec<Node> {
        Byml::parse(b).unwrap().root.get("Actors").and_then(|n| n.as_arr()).unwrap().to_vec()
    }

    fn by(acts: &[Node], h: u64) -> Node {
        acts.iter().find(|a| hash_of(a) == Some(h)).unwrap().clone()
    }

    fn without(a: &Node, keys: &[&str]) -> Node {
        let mut n: Node = a.clone();
        let Node::Map(m) = &mut n else { panic!() };
        m.retain(|e| !keys.contains(&e.0.as_str()));
        n
    }

    /// The box in z, read with Scale as its full size (`half` false) or as half of it.
    fn z_span(half: bool) -> (f32, f32) {
        let h: f32 = if half { AREA_SCALE[2] } else { AREA_SCALE[2] / 2.0 };
        (AREA_AT[2] - h, AREA_AT[2] + h)
    }

    /// The new box catches a swimmer at the surface short of the arch and anyone entering the
    /// tunnel, read either way, and never reaches the platform or the arrival.
    #[test]
    fn the_box_works_whichever_way_the_scale_is_read() {
        for half in [false, true] {
            let (lo, hi) = z_span(half);
            assert!(lo <= ARCH - 2.0, "half {half}: a surface swimmer reaches it before the arch");
            assert!(hi >= ARCH + 5.0, "half {half}: it spans the arch");
            assert!(lo >= PLATFORM_EDGE + 1.0, "half {half}: it stays off the platform");
            let w: f32 = if half { AREA_SCALE[0] } else { AREA_SCALE[0] / 2.0 };
            assert!(AREA_AT[0] - w <= -8.0 + 0.01 && AREA_AT[0] + w >= -1.0 - 0.01, "half {half}: it spans the pool");
            assert!(AREA_AT[1] + AREA_SCALE[1] >= SURFACE + 2.5, "half {half}: it reaches above the surface");
            assert!((lo..hi).contains(&GO_AT[2]) && GO_AT[1] > AREA_AT[1] && GO_AT[1] < SURFACE);
        }
        // The vanilla box sat in the tunnel, well past the arch.
        assert!(VANILLA_AREA[2] - VANILLA_SCALE[2] / 2.0 > ARCH + 5.0);
        assert_eq!(AREA_AT[1], VANILLA_AREA[1]);
    }

    #[test]
    fn the_static_map_moves_the_exit_area_and_anchor_only() {
        let Some(mut rf) = rom() else { return };
        let raw: Vec<u8> = rf.read_zs(STATIC).unwrap();
        let out: Vec<u8> = static_bytes(&raw).unwrap();
        assert!(static_bytes(&out).is_err(), "a second patch is refused");
        let (before, after) = (actors(&raw), actors(&out));
        assert_eq!(before.len(), after.len());
        let mut changed: Vec<u64> = Vec::new();
        for (x, y) in before.iter().zip(after.iter()) {
            if x != y {
                changed.push(hash_of(y).unwrap());
                assert_eq!(without(x, &["Translate", "Scale"]), without(y, &["Translate", "Scale"]));
            }
        }
        changed.sort();
        let mut want: Vec<u64> = vec![AREA, GO];
        want.sort();
        assert_eq!(changed, want);
        assert_eq!(vec3(&by(&after, AREA), "Translate"), Some(AREA_AT));
        assert_eq!(vec3(&by(&after, AREA), "Scale"), Some(AREA_SCALE));
        assert_eq!(vec3(&by(&after, GO), "Translate"), Some(GO_AT));
        assert_eq!(by(&after, ENTRANCE), by(&before, ENTRANCE));
        // The room's water stands where the box is measured from, whatever the water level.
        let w: Node = by(&before, WATER);
        assert_eq!(w.get("Gyaml").and_then(|g| g.as_str()), Some("Obj_WaterTemple_WaterPlane_A_01"));
        assert!(w.get("Presence").is_none());
        assert_eq!(vec3(&w, "Translate").unwrap()[1], SURFACE);
        let (mut a, mut b) = (Byml::parse(&raw).unwrap(), Byml::parse(&out).unwrap());
        a.root.set("Actors", Node::Arr(Vec::new()));
        b.root.set("Actors", Node::Arr(Vec::new()));
        assert_eq!(a.root, b.root);
    }

    #[test]
    fn every_seed_lists_the_note_and_the_stage_is_wired() {
        let p: crate::slice::support::Plan = crate::slice::support::plan(&crate::settings::Settings::default()).unwrap();
        assert!(!p.no_logic && p.notes.iter().any(|n| n == NOTE));
        assert!(!NOTE.contains("No Logic"));
        assert!(crate::slice::stages::STAGES.iter().any(|(n, _)| *n == "water temple exit"));
    }

    /// The exit keeps its vanilla destination keys, so shuffled entrances (which rewrite them)
    /// still apply.
    #[test]
    fn the_exit_still_leads_to_the_lake() {
        let Some(mut rf) = rom() else { return };
        let y: Byml = Byml::parse(&rf.read_zs(STATIC).unwrap()).unwrap();
        check_group(&y).unwrap();
        let e: Node = by(y.root.get("Actors").and_then(|a| a.as_arr()).unwrap(), ENTRANCE);
        let d: &Node = e.get("Dynamic").unwrap();
        assert_eq!(d.get("NextBancParamNameAdult").and_then(|n| n.as_str()), Some("HyruleField_Adult"));
        assert_eq!(d.get("NextStartPosName").and_then(|n| n.as_str()), Some("OutsideOfWaterTemple"));
    }

    /// The lake arrivals move to the platform in the table (base and AoC1) and in the map, both
    /// on the dry platform, out of the box, and the rest of the table stays.
    #[test]
    fn the_lake_arrivals_move_to_the_platform() {
        let Some(mut rf) = rom() else { return };
        let base: Byml = Byml::parse(&rf.read_zs(crate::start_table::FILE).unwrap()).unwrap();
        let at: [f32; 3] = platform(&base).unwrap();
        assert!((at[1] - 124.21).abs() < 0.1 && at[2] < PLATFORM_EDGE && at[2] > 30.0);
        for half in [false, true] {
            assert!(at[2] < z_span(half).0 - 2.0);
        }
        let dyn_raw: Vec<u8> = rf.read_zs(DYNAMIC).unwrap();
        let out: Vec<u8> = dynamic_bytes(&dyn_raw, at).unwrap();
        assert!(dynamic_bytes(&out, at).is_err());
        let (before, after) = (actors(&dyn_raw), actors(&out));
        let mut moved: usize = 0;
        for (x, y) in before.iter().zip(after.iter()) {
            if x != y {
                moved += 1;
                assert!(STARTS.iter().any(|(h, _)| Some(*h) == hash_of(y)));
                assert_eq!(vec3(y, "Translate"), Some(at));
                assert_eq!(without(x, &["Translate"]), without(y, &["Translate"]));
            }
        }
        assert_eq!(moved, STARTS.len());
        for (n, file) in crate::entr::blue_warp::STARTS.into_iter().enumerate() {
            if n > 0 && !rf.has(file).unwrap() {
                continue;
            }
            let raw: Vec<u8> = rf.read_zs(file).unwrap();
            let t: Byml = Byml::parse(&raw).unwrap();
            for (h, name) in STARTS {
                assert_eq!(crate::start_table::trans(&t, MAP, name), vec3(&by(&before, h), "Translate"), "{file}: the table and the map agree in the dump");
            }
            let moved: Byml = Byml::parse(&crate::start_table::move_rows(&raw, &arrivals(at)).unwrap()).unwrap();
            for (_, name) in STARTS {
                assert_eq!(crate::start_table::trans(&moved, MAP, name), Some(at));
            }
            let mut a: Node = t.root.clone();
            let mut b: Node = moved.root.clone();
            for r in [&mut a, &mut b] {
                let wt: &mut Node = r.get_mut(MAP).unwrap();
                let Node::Map(rows) = wt else { panic!() };
                rows.retain(|(k, _)| !STARTS.iter().any(|(_, n)| n == k));
            }
            assert_eq!(a, b, "{file}: only the lake arrivals move");
        }
    }
}
