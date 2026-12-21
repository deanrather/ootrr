use std::collections::BTreeMap as BM;

use crate::byml::{Byml, Node};
use crate::difficulty::ambush::{actor, list};
use crate::difficulty::banc_rails::{add, attach_only, build_rail, edit_static, ellipse_points, pick_hash, reference};
use crate::difficulty::extras::ROOM;
use crate::difficulty::fireballs::ANCHOR;
use crate::difficulty::hazard_data::{Hazard, HazardKind, Selection};
use crate::error::Res;
use crate::placement::hash_of;
use crate::qol::Have;
use crate::romfs::Romfs;
use crate::staging::Out;

pub const SPIKE: &str = "Obj_MoveSpike_A_02";
pub const RAIL_SPIKE: &str = "Obj_MoveSpike_A_01";
pub const BLADE: &str = "Obj_ShadowTemple_RotateBlade_A_01";
pub const FIRE_WALL: &str = "Obj_FireWallTrap_A_01";
pub const SEED: &str = "ootrr extra hazards";
pub const CIRCLE_EPS: f32 = 0.05;
pub const OVAL_POINTS: usize = 16;

pub fn sources() -> Vec<String> {
    [SPIKE, RAIL_SPIKE, BLADE, FIRE_WALL].iter().map(|k| format!("Pack/Actor/{k}.pack.zs")).collect()
}

pub fn place(y: &mut Byml, raws: &[&[u8]], entries: &[&Hazard]) -> Res<usize> {
    let mut taken: Vec<u64> = Vec::new();
    for a in y.root.get("Actors").and_then(|a| a.as_arr()).unwrap_or(&[]) {
        taken.extend(hash_of(a));
    }
    for r in y.root.get("Rails").and_then(|r| r.as_arr()).unwrap_or(&[]) {
        taken.extend(hash_of(r));
        for pt in r.get("Points").and_then(|p| p.as_arr()).unwrap_or(&[]) {
            taken.extend(hash_of(pt));
        }
    }
    let mut made: Vec<Node> = Vec::new();
    let mut rails: Vec<Node> = Vec::new();
    for s in entries {
        let h: u64 = pick_hash(raws, &mut taken, &format!("{SEED} {}", s.id));
        match s.kind {
            HazardKind::SlidingSpike { start, end, speed, reverse } => {
                let pts: [[f32; 3]; 2] = if reverse { [end, start] } else { [start, end] };
                let mut idx: usize = 0;
                let (rh, rail): (u64, Node) = build_rail(&pts, false, &mut || {
                    let out: u64 = pick_hash(raws, &mut taken, &format!("{SEED} {} rail {idx}", s.id));
                    idx += 1;
                    out
                });
                let mut sp: Node = actor(RAIL_SPIKE, h, pts[0], [0.0; 3]);
                let mut dynm: Node = Node::Map(Vec::new());
                if let Some(r) = s.room {
                    dynm.set(ROOM, Node::I32(r));
                }
                dynm.set("MoveSpeed", Node::F32(speed));
                sp.set("Dynamic", dynm);
                attach_only(&mut sp, rh);
                made.push(sp);
                rails.push(rail);
            }
            HazardKind::OrbitSpike { center, radius_x, radius_z, yaw, speed, reverse } => {
                if (radius_x - radius_z).abs() < CIRCLE_EPS {
                    let (sy, cy): (f32, f32) = yaw.sin_cos();
                    let start: [f32; 3] = [center[0] + radius_x * cy, center[1], center[2] - radius_x * sy];
                    let ah: u64 = pick_hash(raws, &mut taken, &format!("{SEED} {} anchor", s.id));
                    let mut sp: Node = actor(SPIKE, h, start, [0.0; 3]);
                    let mut dynm: Node = Node::Map(Vec::new());
                    if let Some(r) = s.room {
                        dynm.set(ROOM, Node::I32(r));
                    }
                    dynm.set("IsReverseMove", Node::Bool(reverse));
                    dynm.set("MoveSpeed", Node::F32(speed));
                    sp.set("Dynamic", dynm);
                    sp.set("Links", Node::Arr(vec![reference(h, ah)]));
                    let mut an: Node = actor(ANCHOR, ah, center, [0.0; 3]);
                    if let Some(r) = s.room {
                        let mut adyn: Node = Node::Map(Vec::new());
                        adyn.set(ROOM, Node::I32(r));
                        an.set("Dynamic", adyn);
                    }
                    made.push(sp);
                    made.push(an);
                } else {
                    let mut pts: Vec<[f32; 3]> = ellipse_points(center, radius_x, radius_z, yaw, OVAL_POINTS);
                    if reverse {
                        pts[1..].reverse();
                    }
                    let mut idx: usize = 0;
                    let (rh, rail): (u64, Node) = build_rail(&pts, true, &mut || {
                        let out: u64 = pick_hash(raws, &mut taken, &format!("{SEED} {} rail {idx}", s.id));
                        idx += 1;
                        out
                    });
                    let mut sp: Node = actor(RAIL_SPIKE, h, pts[0], [0.0; 3]);
                    let mut dynm: Node = Node::Map(Vec::new());
                    if let Some(r) = s.room {
                        dynm.set(ROOM, Node::I32(r));
                    }
                    dynm.set("MoveSpeed", Node::F32(speed));
                    sp.set("Dynamic", dynm);
                    attach_only(&mut sp, rh);
                    made.push(sp);
                    rails.push(rail);
                }
            }
            HazardKind::FlameWall { pos, yaw } => {
                let mut fw: Node = actor(FIRE_WALL, h, pos, [0.0, yaw, 0.0]);
                if let Some(r) = s.room {
                    let mut dynm: Node = Node::Map(Vec::new());
                    dynm.set(ROOM, Node::I32(r));
                    fw.set("Dynamic", dynm);
                }
                made.push(fw);
            }
            HazardKind::SpinningBlade { pos, speed } => {
                let mut bl: Node = actor(BLADE, h, pos, [0.0; 3]);
                let mut dynm: Node = Node::Map(Vec::new());
                if let Some(r) = s.room {
                    dynm.set(ROOM, Node::I32(r));
                }
                dynm.set("RotateSpeed", Node::F32(speed));
                bl.set("Dynamic", dynm);
                made.push(bl);
            }
            _ => continue,
        }
    }
    let count: usize = made.len();
    list(y, "Actors")?.extend(made);
    if !rails.is_empty() {
        add(&mut y.root, rails);
    }
    Ok(count)
}

pub fn stage(rf: &mut Romfs, have: Have, sel: &Selection) -> Res<Vec<Out>> {
    let mut by_file: BM<String, Vec<&Hazard>> = BM::new();
    for h in &sel.hazards {
        if matches!(h.kind, HazardKind::SlidingSpike { .. } | HazardKind::OrbitSpike { .. } | HazardKind::FlameWall { .. } | HazardKind::SpinningBlade { .. }) {
            for map in &h.maps {
                by_file.entry(h.banc_file(map, "Static")).or_default().push(h);
            }
        }
    }
    let mut outs: Vec<Out> = Vec::new();
    for (path, entries) in by_file {
        outs.push(edit_static(rf, have, &path, |y, raws| {
            place(y, raws, &entries)?;
            Ok(())
        })?);
    }
    Ok(outs)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet as BS;
    use std::path::PathBuf as PB;

    use super::*;
    use crate::difficulty::ambush::{text, vec3};
    use crate::difficulty::hazard_data::{data, select};

    fn dump() -> Option<PB> {
        std::env::var("OOTRR_ROMFS").ok().map(PB::from).filter(|p| p.join("Banc").is_dir())
    }

    fn none(_: &str) -> Option<Vec<u8>> {
        None
    }

    #[test]
    fn feat_hazards_places_all_dungeon_hazards_with_valid_links_and_rooms() {
        let Some(root) = dump() else { return };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let sel: Selection = select(data().unwrap(), 100, "seed");
        let outs: Vec<Out> = stage(&mut rf, &none, &sel).unwrap();
        assert_eq!(outs.len(), 5);
        for o in &outs {
            let was: Byml = Byml::parse(&rf.zs.decompress(&rf.read(&o.path).unwrap()).unwrap()).unwrap();
            let now: Byml = Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            let w_acts: &[Node] = was.root.get("Actors").and_then(|a| a.as_arr()).unwrap();
            let n_acts: &[Node] = now.root.get("Actors").and_then(|a| a.as_arr()).unwrap();
            let added: &[Node] = &n_acts[w_acts.len()..];
            assert!(!added.is_empty(), "{}", o.path);
            let mut hashes: BS<u64> = BS::new();
            for a in n_acts {
                let h: u64 = hash_of(a).unwrap();
                assert!(hashes.insert(h), "duplicate hash {h} in {}", o.path);
            }
            for a in added {
                assert!(a.get("Dynamic").and_then(|d| d.get(ROOM)).is_some(), "missing room index in {}", o.path);
                if text(a, "Gyaml") == SPIKE {
                    let links: &[Node] = a.get("Links").and_then(|l| l.as_arr()).unwrap();
                    assert_eq!(links.len(), 1);
                    let dst: u64 = match links[0].get("Dst") {
                        Some(Node::U64(v)) => *v,
                        _ => panic!("bad Dst"),
                    };
                    assert!(added.iter().any(|x| hash_of(x) == Some(dst) && text(x, "Gyaml") == ANCHOR));
                }
            }
        }
    }

    #[test]
    fn feat_hazards_stages_sliding_oval_rotated_flame_and_overworld_traps() {
        let Some(root) = dump() else { return };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let sel: Selection = Selection {
            pct: 100,
            total: 4,
            hazards: vec![
                Hazard {
                    id: "test_slide".to_string(),
                    maps: vec!["SpiritTemple".to_string()],
                    dir: None,
                    room: Some(0),
                    can_be_used: true,
                    cannot_be_used_reason: None,
                    note: None,
                    kind: HazardKind::SlidingSpike { start: [-4.5, 100.25, 1.5], end: [4.5, 100.25, 1.5], speed: 6.0, reverse: false },
                },
                Hazard {
                    id: "test_oval".to_string(),
                    maps: vec!["SpiritTemple".to_string()],
                    dir: None,
                    room: Some(0),
                    can_be_used: true,
                    cannot_be_used_reason: None,
                    note: None,
                    kind: HazardKind::OrbitSpike { center: [0.0, 100.25, -4.5], radius_x: 3.5, radius_z: 1.8, yaw: 0.4, speed: 6.0, reverse: true },
                },
                Hazard {
                    id: "test_ow_wall".to_string(),
                    maps: vec!["HyruleField_Adult".to_string()],
                    dir: Some("HyruleField".to_string()),
                    room: None,
                    can_be_used: true,
                    cannot_be_used_reason: None,
                    note: None,
                    kind: HazardKind::FlameWall { pos: [-28.0, 148.2, 120.0], yaw: 1.25 },
                },
                Hazard {
                    id: "test_ow_blade".to_string(),
                    maps: vec!["HyruleField_Adult".to_string()],
                    dir: Some("HyruleField".to_string()),
                    room: None,
                    can_be_used: true,
                    cannot_be_used_reason: None,
                    note: None,
                    kind: HazardKind::SpinningBlade { pos: [-24.0, 148.2, 120.0], speed: 48.0 },
                },
            ],
            dmt_boulders: false,
        };
        let outs: Vec<Out> = stage(&mut rf, &none, &sel).unwrap();
        assert_eq!(outs.len(), 2);
        let spirit: &Out = outs.iter().find(|o| o.path.contains("SpiritTemple")).unwrap();
        let s_now: Byml = Byml::parse(&rf.zs.decompress(&spirit.z).unwrap()).unwrap();
        let s_rails: &[Node] = s_now.root.get("Rails").and_then(|r| r.as_arr()).unwrap();
        assert!(s_rails.iter().any(|r| r.get("IsClosed") == Some(&Node::Bool(false)) && r.get("Points").and_then(|p| p.as_arr()).map(|p| p.len()) == Some(2)));
        assert!(s_rails.iter().any(|r| r.get("IsClosed") == Some(&Node::Bool(true)) && r.get("Points").and_then(|p| p.as_arr()).map(|p| p.len()) == Some(OVAL_POINTS)));

        let hf: &Out = outs.iter().find(|o| o.path.contains("HyruleField_Adult")).unwrap();
        let h_now: Byml = Byml::parse(&rf.zs.decompress(&hf.z).unwrap()).unwrap();
        let h_acts: &[Node] = h_now.root.get("Actors").and_then(|a| a.as_arr()).unwrap();
        let added: &[Node] = &h_acts[h_acts.len() - 2..];
        assert_eq!(text(&added[0], "Gyaml"), FIRE_WALL);
        assert_eq!(vec3(&added[0], "Rotate"), Some([0.0, 1.25, 0.0]));
        assert!(added[0].get("Dynamic").is_none());
        assert_eq!(text(&added[1], "Gyaml"), BLADE);
        assert!(added[1].get("Dynamic").and_then(|d| d.get(ROOM)).is_none());
        assert_eq!(added[1].get("Dynamic").and_then(|d| d.get("RotateSpeed")), Some(&Node::F32(48.0)));
    }
}
