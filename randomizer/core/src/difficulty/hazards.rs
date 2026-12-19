use std::collections::BTreeSet as BS;

use crate::byml::{Byml, Node};
use crate::difficulty::ambush::{actor, fresh, list};
use crate::difficulty::extras::ROOM;
use crate::difficulty::fireballs::ANCHOR;
use crate::error::Res;
use crate::flow_locations::dict_id;
use crate::placement::hash_of;
use crate::qol::Have;
use crate::romfs::Romfs;
use crate::staging::{Out, BANC_DICT};
use crate::zs;

pub const SPIKE: &str = "Obj_MoveSpike_A_02";
pub const BLADE: &str = "Obj_ShadowTemple_RotateBlade_A_01";
pub const FIRE_WALL: &str = "Obj_FireWallTrap_A_01";
pub const SEED: &str = "ootrr extra hazards";

pub const NOTE: &str = "Adds moving floor spikes, spinning blades, flame wall traps and King Dodongo fire boulders across dungeons, doubles Death Mountain Trail boulders, and adds six Fire Keese per age on the Trail.";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Spike { end: [f32; 3], speed: f32 },
    Blade { speed: f32 },
    FireWall,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub name: &'static str,
    pub map: &'static str,
    pub room: i32,
    pub at: [f32; 3],
    pub kind: Kind,
}

pub const SPOTS: [Spot; 14] = [
    Spot { name: "shadow_r12_spike_a", map: "ShadowTemple", room: 12, at: [53.5, 52.49, 32.5], kind: Kind::Spike { end: [57.0, 52.49, 32.5], speed: 6.5 } },
    Spot { name: "shadow_r12_spike_b", map: "ShadowTemple", room: 12, at: [53.5, 52.49, 40.5], kind: Kind::Spike { end: [57.0, 52.49, 40.5], speed: 5.5 } },
    Spot { name: "shadow_r5_blade", map: "ShadowTemple", room: 5, at: [83.9, 87.19, -7.5], kind: Kind::Blade { speed: 55.0 } },
    Spot { name: "shadow_r19_blade", map: "ShadowTemple", room: 19, at: [-181.8, 41.29, -63.0], kind: Kind::Blade { speed: 55.0 } },
    Spot { name: "spirit_r0_spike_a", map: "SpiritTemple", room: 0, at: [-3.5, 100.25, -6.0], kind: Kind::Spike { end: [0.0, 100.25, -6.0], speed: 6.0 } },
    Spot { name: "spirit_r0_spike_b", map: "SpiritTemple", room: 0, at: [-3.0, 100.25, 1.0], kind: Kind::Spike { end: [0.0, 100.25, 1.0], speed: 7.0 } },
    Spot { name: "ice_r1_spike_a", map: "IceCavern", room: 1, at: [-3.0, 99.72, 32.0], kind: Kind::Spike { end: [0.0, 99.72, 32.0], speed: 5.5 } },
    Spot { name: "ice_r1_spike_b", map: "IceCavern", room: 1, at: [-2.5, 99.72, 37.5], kind: Kind::Spike { end: [0.0, 99.72, 37.5], speed: 6.5 } },
    Spot { name: "gtg_r0_spike", map: "GerudoTrainingGround", room: 0, at: [-3.5, 99.25, -5.0], kind: Kind::Spike { end: [0.0, 99.25, -5.0], speed: 6.0 } },
    Spot { name: "gtg_r7_spike", map: "GerudoTrainingGround", room: 7, at: [41.5, 98.07, -10.0], kind: Kind::Spike { end: [44.5, 98.01, -10.0], speed: 6.5 } },
    Spot { name: "gtg_r1_firewall", map: "GerudoTrainingGround", room: 1, at: [-47.0, 97.58, -5.0], kind: Kind::FireWall },
    Spot { name: "gtg_r3_firewall", map: "GerudoTrainingGround", room: 3, at: [-47.5, 103.99, -83.0], kind: Kind::FireWall },
    Spot { name: "fire_r1_firewall", map: "FireTemple", room: 1, at: [35.0, 101.45, -19.0], kind: Kind::FireWall },
    Spot { name: "fire_r15_firewall", map: "FireTemple", room: 15, at: [4.5, 100.05, -11.0], kind: Kind::FireWall },
];

pub fn file(map: &str, kind: &str) -> String {
    format!("Banc/{map}/{map}_{kind}.bcett.byml.zs")
}

pub fn reference(src: u64, dst: u64) -> Node {
    let mut l: Node = Node::Map(Vec::new());
    l.set("Dst", Node::U64(dst));
    l.set("Gyaml", Node::Str("Reference".to_string()));
    l.set("Name", Node::Str("Reference".to_string()));
    l.set("Src", Node::U64(src));
    l
}

fn pick_hash(raws: &[&[u8]], taken: &mut Vec<u64>, tag: &str) -> u64 {
    let mut n: u32 = 0;
    loop {
        let h: u64 = fresh(raws, &format!("{SEED} {tag} {n}"));
        if !taken.contains(&h) {
            taken.push(h);
            return h;
        }
        n += 1;
    }
}

pub fn place(y: &mut Byml, raws: &[&[u8]], map: &str) -> Res<usize> {
    let mut taken: Vec<u64> = Vec::new();
    for a in y.root.get("Actors").and_then(|a| a.as_arr()).unwrap_or(&[]) {
        taken.extend(hash_of(a));
    }
    let mut made: Vec<Node> = Vec::new();
    for s in SPOTS.iter().filter(|s| s.map == map) {
        let h: u64 = pick_hash(raws, &mut taken, s.name);
        match s.kind {
            Kind::Spike { end, speed } => {
                let ah: u64 = pick_hash(raws, &mut taken, &format!("{} anchor", s.name));
                let mut sp: Node = actor(SPIKE, h, s.at, [0.0; 3]);
                let mut dynm: Node = Node::Map(Vec::new());
                dynm.set(ROOM, Node::I32(s.room));
                dynm.set("IsReverseMove", Node::Bool(true));
                dynm.set("MoveSpeed", Node::F32(speed));
                sp.set("Dynamic", dynm);
                sp.set("Links", Node::Arr(vec![reference(h, ah)]));
                let mut an: Node = actor(ANCHOR, ah, end, [0.0; 3]);
                let mut adyn: Node = Node::Map(Vec::new());
                adyn.set(ROOM, Node::I32(s.room));
                an.set("Dynamic", adyn);
                made.push(sp);
                made.push(an);
            }
            Kind::Blade { speed } => {
                let mut bl: Node = actor(BLADE, h, s.at, [0.0; 3]);
                let mut dynm: Node = Node::Map(Vec::new());
                dynm.set(ROOM, Node::I32(s.room));
                dynm.set("RotateSpeed", Node::F32(speed));
                bl.set("Dynamic", dynm);
                made.push(bl);
            }
            Kind::FireWall => {
                let mut fw: Node = actor(FIRE_WALL, h, s.at, [0.0; 3]);
                let mut dynm: Node = Node::Map(Vec::new());
                dynm.set(ROOM, Node::I32(s.room));
                fw.set("Dynamic", dynm);
                made.push(fw);
            }
        }
    }
    let count: usize = made.len();
    list(y, "Actors")?.extend(made);
    Ok(count)
}

pub fn stage(rf: &mut Romfs, have: Have) -> Res<Vec<Out>> {
    let mut maps: BS<&str> = BS::new();
    for s in SPOTS.iter() {
        maps.insert(s.map);
    }
    let mut outs: Vec<Out> = Vec::new();
    for map in maps {
        let path: String = file(map, "Static");
        let z: Vec<u8> = match have(&path) {
            Some(b) => b,
            None => rf.read(&path)?,
        };
        let dict: u32 = dict_id(&z).unwrap_or(BANC_DICT);
        let raw: Vec<u8> = rf.zs.decompress(&z)?;
        let other: String = file(map, "Dynamic");
        let land: Vec<u8> = match have(&other) {
            Some(b) => rf.zs.decompress(&b)?,
            None => rf.zs.decompress(&rf.read(&other)?)?,
        };
        let mut y: Byml = Byml::parse(&raw)?;
        place(&mut y, &[&raw, &land], map)?;
        let bytes: Vec<u8> = y.write()?;
        outs.push(Out { path, old: raw.len(), new: bytes.len(), z: zs::compress_raw(&bytes, Some(dict))? });
    }
    Ok(outs)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::difficulty::ambush::text;

    fn dump() -> Option<PB> {
        std::env::var("OOTRR_ROMFS").ok().map(PB::from).filter(|p| p.join("Banc").is_dir())
    }

    fn none(_: &str) -> Option<Vec<u8>> {
        None
    }

    #[test]
    fn feat_hazards_spots_have_unique_names_and_valid_segments() {
        let mut names: BS<&str> = BS::new();
        for s in SPOTS.iter() {
            assert!(names.insert(s.name), "duplicate spot {}", s.name);
            if let Kind::Spike { end, speed } = s.kind {
                let dx: f32 = end[0] - s.at[0];
                let dz: f32 = end[2] - s.at[2];
                let len: f32 = (dx * dx + dz * dz).sqrt();
                assert!(len >= 2.0 && len <= 6.0, "{} length {len}", s.name);
                assert!(speed >= 4.0 && speed <= 10.0, "{} speed {speed}", s.name);
            }
            if let Kind::Blade { speed } = s.kind {
                assert!(speed >= 30.0 && speed <= 90.0, "{} blade speed {speed}", s.name);
            }
        }
    }

    #[test]
    fn feat_hazards_places_all_dungeon_hazards_with_valid_links_and_rooms() {
        let Some(root) = dump() else { return };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let outs: Vec<Out> = stage(&mut rf, &none).unwrap();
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
}
