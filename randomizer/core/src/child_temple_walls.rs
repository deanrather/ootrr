//! Remove Blockages from Dungeons (crate::dungeon_blockages): the child-only blockers in front
//! of the Forest and the Fire Temple.
//!
//! The child maps of the Sacred Forest Meadow and the Death Mountain Crater carry actors the
//! adult maps do not, put there only to keep a child out of the two temples:
//!
//! * Sacred Forest Meadow: two FldObj_AirWall_Player_Unridable boxes on the temple porch, one
//!   at the top of the broken stairs by the gate (Child_Dynamic, (-6.9, 118.5, -117.6)) and a
//!   large one filling the gate corridor up to the door (Child_Static, (-8.7, 122.9, -128.8)).
//! * Death Mountain Crater: three Obj_BrokenRock_A_02 boulders across the path from the Bolero
//!   warp pad to the temple door (z -15.6 to -16.9; the adult map has liftable rocks there) and
//!   four FldObj_AirWall_Player boxes over the dip just before the door (z -21.6 to -25.0).
//!
//! None has a presence flag, so they stand in every quest state. With the setting each gets a
//! presence that reads the always-true expression negated and never appears, so a child meets
//! the same approach an adult does. The temple entrances themselves already send either age in
//! (NextBancParamNameChild = ForestTemple / FireTemple). Nothing is taken out of the void
//! guards: every actor here is child-only, so the adult maps stand without them.
//!
//! The Forest Temple porch is still a ledge above the meadow floor (adults hook the target on the
//! stone frame); a child without a way up stays below it. The adult Deku Tree mouth is shut by
//! a collision mesh, not an air wall actor; crate::adult_deku_tree opens it.

use std::path::Path as P;

use crate::byml::{Byml, Node};
use crate::error::{Error, Res};
use crate::romfs::Romfs;
use crate::staging::Out;

pub const SFM_STATIC: &str = "Banc/SacredForestMeadow/SacredForestMeadow_Child_Static.bcett.byml.zs";
pub const SFM_DYNAMIC: &str = "Banc/SacredForestMeadow/SacredForestMeadow_Child_Dynamic.bcett.byml.zs";
pub const DMC_DYNAMIC: &str = "Banc/DeathMountainCrater/DeathMountainCrater_Child_Dynamic.bcett.byml.zs";

pub const UNRIDABLE: &str = "FldObj_AirWall_Player_Unridable";
pub const WALL: &str = "FldObj_AirWall_Player";
pub const BOULDER: &str = "Obj_BrokenRock_A_02";

/// The Forest Temple gate corridor (Child_Static).
pub const FOREST_CORRIDOR: [(u64, &str); 1] = [(12203467064146293105, UNRIDABLE)];
/// The Forest Temple porch at the top of the stairs (Child_Dynamic).
pub const FOREST_PORCH: [(u64, &str); 1] = [(16852750932779465735, UNRIDABLE)];
/// The Fire Temple approach (Child_Dynamic): three boulders, then four air walls.
pub const FIRE_APPROACH: [(u64, &str); 7] = [
    (15044423826661592135, BOULDER),
    (5416806354710087510, BOULDER),
    (13991526616466298561, BOULDER),
    (7605608966338212464, WALL),
    (13689726361166707049, WALL),
    (12486026435797633509, WALL),
    (12293367376072468601, WALL),
];

pub const FILES: [(&str, &[(u64, &str)]); 3] = [(SFM_STATIC, &FOREST_CORRIDOR), (SFM_DYNAMIC, &FOREST_PORCH), (DMC_DYNAMIC, &FIRE_APPROACH)];

pub const NOTE: &str = "Remove Blockages from Dungeons: the child-only invisible walls in front of the Forest Temple (two FldObj_AirWall_Player_Unridable on the porch and in the gate corridor) and in front of the Fire Temple (four FldObj_AirWall_Player), and the three boulders (Obj_BrokenRock_A_02) on the child's path from the Bolero warp pad to the Fire Temple door, never appear. A child can walk into the Fire Temple, and can enter the Forest Temple with Ageless Hookshot.";
pub const FOREST_NOTE: &str = "Ageless Hookshot: the child-only invisible walls in front of the Forest Temple (two FldObj_AirWall_Player_Unridable on the porch and in the gate corridor) never appear, so a child with the Hookshot can enter.";

fn presence() -> Node {
    Node::Map(vec![
        ("FlagName".to_string(), Node::Str(crate::always::NAME.to_string())),
        ("IsCheckLazy".to_string(), Node::Bool(false)),
        ("IsNegation".to_string(), Node::Bool(true)),
    ])
}

pub fn patch(y: &mut Byml, pieces: &[(u64, &str)]) -> Res<()> {
    let actors: &mut Vec<Node> = y.root.get_mut("Actors").and_then(|n| n.as_arr_mut()).ok_or(Error::Format("child temple walls: the map has no actors"))?;
    for (h, gyaml) in pieces {
        let a: &mut Node = actors
            .iter_mut()
            .find(|a| matches!(a.get("Hash"), Some(Node::U64(x)) if x == h))
            .ok_or(Error::Format("child temple walls: the map lacks a temple blocker"))?;
        if a.get("Gyaml").and_then(|g| g.as_str()) != Some(*gyaml) {
            return Err(Error::Format("child temple walls: a temple blocker is not the expected actor"));
        }
        if a.get("Presence").is_some() {
            return Err(Error::Format("child temple walls: a temple blocker already has a presence"));
        }
        a.set("Presence", presence());
    }
    Ok(())
}

pub fn bytes(raw: &[u8], pieces: &[(u64, &str)]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    patch(&mut y, pieces)?;
    let out: Vec<u8> = y.write()?;
    if Byml::parse(&out)?.root != y.root {
        return Err(Error::Format("child temple walls: the patched map does not read back"));
    }
    Ok(out)
}

pub fn stage(rf: &mut Romfs, more: &mut Vec<Out>, work: &P, forest: bool, fire: bool) -> Res<()> {
    for (file, pieces) in FILES {
        let on: bool = if file == DMC_DYNAMIC { fire } else { forest };
        if on {
            crate::staging::edit_staged(rf, more, work, file, true, |r| bytes(r, pieces))?;
        }
    }
    Ok(())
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

    fn hash(a: &Node) -> u64 {
        match a.get("Hash") {
            Some(Node::U64(h)) => *h,
            _ => panic!("hash"),
        }
    }

    fn gyaml(a: &Node) -> &str {
        a.get("Gyaml").and_then(|g| g.as_str()).unwrap_or("")
    }

    /// Actors without a Translate (whole-map pieces) stand at the origin.
    fn xyz(a: &Node) -> (f32, f32, f32) {
        let Some(t) = a.get("Translate").and_then(|n| n.as_arr()) else { return (0.0, 0.0, 0.0) };
        match (&t[0], &t[1], &t[2]) {
            (Node::F32(x), Node::F32(y), Node::F32(z)) => (*x, *y, *z),
            _ => panic!("translate"),
        }
    }

    #[test]
    fn every_blocker_never_appears_and_nothing_else_changes() {
        let Some(mut rf) = rom() else { return };
        for (file, pieces) in FILES {
            let raw: Vec<u8> = rf.read_zs(file).unwrap();
            let out: Vec<u8> = bytes(&raw, pieces).unwrap();
            assert!(bytes(&out, pieces).is_err(), "{file}: a second patch is refused");
            let before: Vec<Node> = actors(&raw);
            let after: Vec<Node> = actors(&out);
            assert_eq!(before.len(), after.len());
            let mut changed: usize = 0;
            for (x, y) in before.iter().zip(after.iter()) {
                if x == y {
                    continue;
                }
                changed += 1;
                assert!(pieces.iter().any(|p| p.0 == hash(y)));
                let p: &Node = y.get("Presence").unwrap();
                assert_eq!(p.get("FlagName").and_then(|n| n.as_str()), Some(crate::always::NAME));
                assert_eq!(p.get("IsNegation"), Some(&Node::Bool(true)));
                let mut plain: Node = y.clone();
                let Node::Map(m) = &mut plain else { panic!() };
                m.retain(|e| e.0 != "Presence");
                assert_eq!(&plain, x, "{file}: only the presence is added");
            }
            assert_eq!(changed, pieces.len(), "{file}");
        }
    }

    #[test]
    fn bug_ageless_hookshot_hides_forest_temple_child_walls_only() {
        use crate::settings::{Settings, Value};
        use crate::slice::data::Data;
        use crate::slice::stages::{Ctx, Stage, STAGES};
        use crate::slice::support::{plan, Plan};
        let Some(mut rf) = rom() else { return };
        let d: Data = Data::load().unwrap();
        let needed: Vec<String> = crate::required::list(&d);
        assert!(FILES.iter().all(|(f, _)| needed.iter().any(|n| n == f)));
        let made: crate::slice::Generated = crate::slice::generate::generate_data(&d, &Settings::default(), "child-temple-walls", &crate::slice::GenOpts::default()).unwrap();
        let marked: std::collections::BTreeSet<(crate::dungeon_grant::Kind, &'static str)> = Default::default();
        let work: std::path::PathBuf = std::env::temp_dir().join(format!("ootrr-child-temple-walls-{}", std::process::id()));
        let stage: Stage = STAGES.iter().find(|(n, _)| *n == "child temple walls").unwrap().1;
        let all: Vec<&str> = vec![SFM_STATIC, SFM_DYNAMIC, DMC_DYNAMIC];
        let want: [(bool, bool, Vec<&str>, Vec<&str>); 4] = [
            (false, false, vec![], vec![]),
            (true, false, vec![SFM_STATIC, SFM_DYNAMIC], vec![FOREST_NOTE]),
            (false, true, all.clone(), vec![NOTE]),
            (true, true, all, vec![NOTE]),
        ];
        let mut staged: Vec<Vec<Out>> = Vec::new();
        let mut plans: Vec<Plan> = Vec::new();
        for (hookshot, blockages, _, _) in &want {
            let mut s: Settings = Settings::default();
            s.set(crate::ageless::HOOKSHOT, Value::Bool(*hookshot)).unwrap();
            s.set(crate::dungeon_blockages::SETTING, Value::Bool(*blockages)).unwrap();
            let p: Plan = plan(&s.finish().unwrap()).unwrap();
            let c: Ctx = Ctx { d: &d, seed: &made.seed_file, p: &p, roam: false, keys: &[], hearts: &[], marked: &marked, quiet: &[], work: &work, pots: &[], scrub_jobs: &[], scrub_rows: 0, traps: &[], door: None };
            let mut more: Vec<Out> = Vec::new();
            stage(&mut rf, &c, &mut more).unwrap();
            staged.push(more);
            plans.push(p);
        }
        let got: Vec<(bool, bool, Vec<&str>, Vec<&str>)> = want
            .iter()
            .zip(staged.iter().zip(plans.iter()))
            .map(|((h, b, _, _), (more, p))| {
                let notes: Vec<&str> = p.notes.iter().map(|n| n.as_str()).filter(|n| [NOTE, FOREST_NOTE].contains(n)).collect();
                (*h, *b, more.iter().map(|o| o.path.as_str()).collect(), notes)
            })
            .collect();
        assert_eq!(got, want);
        for o in staged.iter().flatten() {
            let map: Vec<Node> = actors(&rf.zs.decompress(&o.z).unwrap());
            for (h, _) in FILES.iter().find(|(f, _)| *f == o.path).unwrap().1 {
                let p: &Node = map.iter().find(|a| hash(a) == *h).unwrap().get("Presence").unwrap();
                assert_eq!(p.get("FlagName").and_then(|n| n.as_str()), Some(crate::always::NAME));
                assert_eq!(p.get("IsNegation"), Some(&Node::Bool(true)));
            }
        }
    }

    /// Every blocker is child-only: the adult map has nothing of that kind at that spot, so the
    /// child gets the adult's approach and no void guard goes.
    #[test]
    fn the_blockers_are_child_only_and_cover_the_temple_approaches() {
        let Some(mut rf) = rom() else { return };
        for (file, pieces) in FILES {
            let child: Vec<Node> = actors(&rf.read_zs(file).unwrap());
            let adult: Vec<Node> = actors(&rf.read_zs(&file.replace("_Child_", "_Adult_")).unwrap());
            for (h, g) in pieces {
                let a: &Node = child.iter().find(|a| hash(a) == *h).unwrap();
                assert_eq!(gyaml(a), *g);
                let (x, y, z) = xyz(a);
                let twin: bool = adult.iter().any(|b| {
                    let (bx, by, bz) = xyz(b);
                    gyaml(b) == *g && (bx - x).abs() < 0.5 && (by - y).abs() < 0.5 && (bz - z).abs() < 0.5
                });
                assert!(!twin, "{file}: {h} has an adult twin");
            }
        }
        // The Fire Temple approach: every player wall and boulder between the warp pad and the door.
        let acts: Vec<Node> = actors(&rf.read_zs(DMC_DYNAMIC).unwrap());
        let mut found: Vec<u64> = acts
            .iter()
            .filter(|a| [WALL, BOULDER].contains(&gyaml(a)))
            .filter(|a| {
                let (x, _, z) = xyz(a);
                (-8.0..=8.0).contains(&x) && (-30.0..=-10.0).contains(&z)
            })
            .map(hash)
            .collect();
        found.sort();
        let mut want: Vec<u64> = FIRE_APPROACH.iter().map(|p| p.0).collect();
        want.sort();
        assert_eq!(found, want);
        // The Forest Temple porch and corridor: every player wall past the top of the stairs,
        // leaving the cylinder around Saria's stump.
        let mut found: Vec<u64> = Vec::new();
        for f in [SFM_STATIC, SFM_DYNAMIC] {
            for a in actors(&rf.read_zs(f).unwrap()) {
                let (_, _, z) = xyz(&a);
                if gyaml(&a).starts_with("FldObj_AirWall_Player") && z < -110.0 {
                    found.push(hash(&a));
                }
            }
        }
        found.sort();
        let mut want: Vec<u64> = vec![FOREST_CORRIDOR[0].0, FOREST_PORCH[0].0];
        want.sort();
        assert_eq!(found, want);
    }

    /// The temple entrances send a child in, and no air wall actor stands at the adult Deku Tree
    /// (its mouth is shut by the tree's own collision, see crate::adult_deku_tree).
    #[test]
    fn the_entrances_take_a_child_and_the_deku_tree_takes_an_adult() {
        let Some(mut rf) = rom() else { return };
        for (file, next) in [(SFM_STATIC, "ForestTemple"), ("Banc/DeathMountainCrater/DeathMountainCrater_Child_Static.bcett.byml.zs", "FireTemple")] {
            let acts: Vec<Node> = actors(&rf.read_zs(file).unwrap());
            let door: &Node = acts
                .iter()
                .find(|a| gyaml(a) == "FieldAndDungeonEntranceEventRequestActor" && a.get("Dynamic").and_then(|d| d.get("NextBancParamNameChild")).and_then(|n| n.as_str()) == Some(next))
                .unwrap_or_else(|| panic!("{file}: no child entrance to {next}"));
            assert!(door.get("Presence").is_none());
        }
        for f in ["Banc/KokiriForest/KokiriForest_Adult_Static.bcett.byml.zs", "Banc/KokiriForest/KokiriForest_Adult_Dynamic.bcett.byml.zs"] {
            for a in actors(&rf.read_zs(f).unwrap()) {
                let (x, _, z) = xyz(&a);
                let near: bool = (x - 92.4).powi(2) + (z + 27.5).powi(2) < 20.0f32.powi(2);
                let g: &str = gyaml(&a);
                if near && g.starts_with("FldObj_AirWall") {
                    assert_eq!(g, "FldObj_AirWall_NoHitFootStep_Cube", "{f}: a wall by the Deku Tree");
                }
            }
        }
    }
}
