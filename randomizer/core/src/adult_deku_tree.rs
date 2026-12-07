//! Remove Blockages from Dungeons (crate::dungeon_blockages): an adult can walk into the Deku Tree.
//!
//! Both Kokiri Forest maps carry the same Deku Tree (Land_Kokiri_DekuTree_A_01 and _A_04 in
//! the static maps, same transform) and the same entrance: a
//! FieldAndDungeonEntranceEventRequestActor named FrontDekuTree at (92.4, 127.6, -27.5) that
//! sends either age to InsideTheDekuTree (NextBancParamNameAdult and NextBancParamNameChild),
//! no presence, run by the same Common_FieldDungeonEntranceSet AI group with its Area inside the
//! mouth. What shuts the adult out is in the adult dynamic map alone:
//!
//! * Land_Kokiri_DekuTree_A_08, a model-less collision actor where the child map has
//!   Land_Kokiri_DekuTree_A_07. Read from their phive meshes, the child's only rings the roots
//!   beside the mouth and the lip above it, while the adult's walls the whole front of the mouth
//!   (world x about 88, z -40 to -22, from the ground up) and fills the opening with the debris'
//!   solid shape (x 87.4 to 93.5, y 116 to 128).
//! * Seven pieces of debris lodged in the mouth that the child map does not have: three
//!   Land_Kokiri_FieldProp_A_32, two Land_Kokiri_RockMossy_A_01, a Land_Kokiri_TreeStump_A_04 and
//!   a Land_Kokiri_GroundDetailPartsB raised off the ground (y 119.2, the ground is at 115).
//!
//! The game takes this collision from the map's baked tile (crate::static_compound), where all
//! eight own their bodies by hash, not from the actors' Gyaml: swapping A_08's Gyaml for A_07's
//! changed nothing in game. A presence does reach the baked bodies (vanilla gossip stones and
//! the Dream World's bakeable pedestals vanish by flag, collision and all), so with the setting all
//! eight get a presence that never holds, and the adult meets the open mouth the child walks
//! into. The child's root ring is not added in their place: the floor in the mouth is other
//! actors' (Land_Deku_Ground_A_02, in both maps), and the roots beside it are the tree's.
//!
//! The entrance is untouched: with shuffled dungeon entrances crate::entr::build rewrites the
//! adult FrontDekuTree in the static map, and the adult walks to wherever the shuffled Deku Tree
//! entrance leads.

use std::path::Path as P;

use crate::byml::{Byml, Node};
use crate::error::{Error, Res};
use crate::romfs::Romfs;
use crate::staging::Out;

pub const ADULT: &str = "Banc/KokiriForest/KokiriForest_Adult_Dynamic.bcett.byml.zs";
pub const CHILD: &str = "Banc/KokiriForest/KokiriForest_Child_Dynamic.bcett.byml.zs";
/// The adult map's collision tile that bakes the mouth.
pub const TILE: &str = "Phive/StaticCompoundBody/KokiriForest/KokiriForest_Adult_X2_Z1.Nin_Ounce_NVN2.bphsc.zs";
/// The adult map's collision in front of the Deku Tree, with the wall across the mouth.
pub const ADULT_MOUTH: (u64, &str) = (1873139170811345887, "Land_Kokiri_DekuTree_A_08");
/// The child map's collision in front of the Deku Tree, open at the mouth.
pub const CHILD_MOUTH: (u64, &str) = (7939234078485720029, "Land_Kokiri_DekuTree_A_07");
/// The adult wall and the debris in the mouth: none of them ever appears with the setting.
pub const HIDDEN: [(u64, &str); 8] = [
    ADULT_MOUTH,
    (14042205327208366681, "Land_Kokiri_FieldProp_A_32"),
    (16680444440944320445, "Land_Kokiri_FieldProp_A_32"),
    (3542030604015290706, "Land_Kokiri_FieldProp_A_32"),
    (15123958794573127274, "Land_Kokiri_RockMossy_A_01"),
    (3018160259590756533, "Land_Kokiri_RockMossy_A_01"),
    (3365184451401579984, "Land_Kokiri_TreeStump_A_04"),
    (4492590912570771242, "Land_Kokiri_GroundDetailPartsB"),
];

pub const NOTE: &str = "Remove Blockages from Dungeons: the adult Deku Tree's mouth is open. The invisible wall across it (Land_Kokiri_DekuTree_A_08) and the debris lodged in it, which only the adult Kokiri Forest has (three Land_Kokiri_FieldProp_A_32, two Land_Kokiri_RockMossy_A_01, a Land_Kokiri_TreeStump_A_04 and a Land_Kokiri_GroundDetailPartsB), never appear, collision and all, so an adult can walk into the Deku Tree, or wherever the Deku Tree entrance leads with shuffled dungeon entrances.";

fn never() -> Node {
    Node::Map(vec![
        ("FlagName".to_string(), Node::Str(crate::always::NAME.to_string())),
        ("IsCheckLazy".to_string(), Node::Bool(false)),
        ("IsNegation".to_string(), Node::Bool(true)),
    ])
}

pub fn patch(y: &mut Byml) -> Res<()> {
    let actors: &mut Vec<Node> = y.root.get_mut("Actors").and_then(|n| n.as_arr_mut()).ok_or(Error::Format("adult deku tree: the adult Kokiri Forest map has no actors"))?;
    for (h, g) in HIDDEN {
        let a: &mut Node = actors
            .iter_mut()
            .find(|a| matches!(a.get("Hash"), Some(Node::U64(x)) if *x == h))
            .ok_or(Error::Format("adult deku tree: the adult Kokiri Forest map lacks a piece of the Deku Tree's mouth"))?;
        if a.get("Gyaml").and_then(|n| n.as_str()) != Some(g) {
            return Err(Error::Format("adult deku tree: a piece of the Deku Tree's mouth is not the expected actor"));
        }
        if a.get("Presence").is_some() {
            return Err(Error::Format("adult deku tree: a piece of the Deku Tree's mouth already has a presence"));
        }
        a.set("Presence", never());
    }
    Ok(())
}

pub fn bytes(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    patch(&mut y)?;
    let out: Vec<u8> = y.write()?;
    if Byml::parse(&out)?.root != y.root {
        return Err(Error::Format("adult deku tree: the patched map does not read back"));
    }
    Ok(out)
}

pub fn stage(rf: &mut Romfs, more: &mut Vec<Out>, work: &P) -> Res<()> {
    crate::staging::edit_staged(rf, more, work, ADULT, true, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::static_compound::{self as sc, Tile};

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
            _ => 0,
        }
    }

    fn gyaml(a: &Node) -> &str {
        a.get("Gyaml").and_then(|g| g.as_str()).unwrap_or("")
    }

    fn xyz(a: &Node) -> [f32; 3] {
        let v: Vec<f32> = a.get("Translate").and_then(|t| t.as_arr()).map(|t| t.iter().map(|x| if let Node::F32(f) = x { *f } else { f32::NAN }).collect()).unwrap_or_default();
        if v.len() == 3 { [v[0], v[1], v[2]] } else { [f32::NAN; 3] }
    }

    #[test]
    fn only_the_wall_and_the_debris_get_a_presence_that_never_holds() {
        let Some(mut rf) = rom() else { return };
        let raw: Vec<u8> = rf.read_zs(ADULT).unwrap();
        let out: Vec<u8> = bytes(&raw).unwrap();
        assert!(bytes(&out).is_err(), "a second patch is refused");
        let before: Vec<Node> = actors(&raw);
        let after: Vec<Node> = actors(&out);
        assert_eq!(before.len(), after.len());
        let mut changed: Vec<u64> = Vec::new();
        for (x, y) in before.iter().zip(after.iter()) {
            if x == y {
                continue;
            }
            changed.push(hash(y));
            assert_eq!(y.get("Presence"), Some(&never()));
            let mut z: Node = y.clone();
            let Node::Map(m) = &mut z else { panic!() };
            m.retain(|e| e.0 != "Presence");
            assert_eq!(&z, x, "only the presence is added");
        }
        changed.sort();
        let mut want: Vec<u64> = HIDDEN.iter().map(|h| h.0).collect();
        want.sort();
        assert_eq!(changed, want);
    }

    /// The eight own baked bodies in the adult tile, so their presence is what removes the
    /// collision; and around the mouth they are all that the adult map has and the child's not.
    #[test]
    fn the_hidden_pieces_are_the_adults_whole_baked_mouth() {
        let Some(mut rf) = rom() else { return };
        let t: Tile = Tile::parse(&rf.read_zs(TILE).unwrap()).unwrap();
        for (h, g) in HIDDEN {
            let i: usize = t.find(h).unwrap_or_else(|| panic!("{g} is baked in the tile"));
            let e: &[u8] = &t.secs[sc::ACTORS][sc::ACTOR * i..sc::ACTOR * (i + 1)];
            assert_ne!(e[..4], [0xff; 4], "{g} owns bodies");
        }
        let mouth = |a: &Node| {
            let p: [f32; 3] = xyz(a);
            (p[0] - 92.4).hypot(p[2] + 27.5) < 12.0 && (gyaml(a).starts_with("Land_") || gyaml(a).starts_with("FldObj_"))
        };
        let key = |a: &Node| {
            let p: [f32; 3] = xyz(a);
            (gyaml(a).to_string(), (p[0] * 2.0).round() as i32, (p[2] * 2.0).round() as i32)
        };
        let child: Vec<_> = actors(&rf.read_zs(CHILD).unwrap()).iter().filter(|a| mouth(a)).map(key).collect();
        let mut only: Vec<u64> = actors(&rf.read_zs(ADULT).unwrap()).iter().filter(|a| mouth(a) && !child.contains(&key(a))).map(hash).collect();
        only.sort();
        let mut want: Vec<u64> = HIDDEN.iter().map(|h| h.0).collect();
        want.sort();
        assert_eq!(only, want);
        assert!(child.iter().any(|k| k.0 == CHILD_MOUTH.1));
    }

    /// Both ages have the same entrance in the mouth, sending either age into the Deku Tree.
    #[test]
    fn the_adult_has_the_childs_entrance() {
        let Some(mut rf) = rom() else { return };
        let mut doors: Vec<Node> = Vec::new();
        for (f, h) in [("Banc/KokiriForest/KokiriForest_Child_Static.bcett.byml.zs", 5055470052273839817u64), ("Banc/KokiriForest/KokiriForest_Adult_Static.bcett.byml.zs", 11591212048579065524)] {
            let acts: Vec<Node> = actors(&rf.read_zs(f).unwrap());
            let d: &Node = acts.iter().find(|a| hash(a) == h).unwrap();
            assert_eq!(gyaml(d), crate::entrances::ENTRANCE);
            assert!(d.get("Presence").is_none());
            let dy: &Node = d.get("Dynamic").unwrap();
            assert_eq!(dy.get("NextBancParamNameAdult").and_then(|n| n.as_str()), Some("InsideTheDekuTree"));
            assert_eq!(dy.get("NextBancParamNameChild").and_then(|n| n.as_str()), Some("InsideTheDekuTree"));
            doors.push(d.clone());
        }
        assert_eq!(doors[0].get("Dynamic"), doors[1].get("Dynamic"));
        assert_eq!(doors[0].get("Translate"), doors[1].get("Translate"));
    }

    #[test]
    fn only_the_blockages_setting_lists_the_note_and_the_stage_is_wired() {
        use crate::settings::{Settings, Value};
        assert!(crate::slice::stages::STAGES.iter().any(|(n, _)| *n == "adult deku tree mouth"));
        let plain = crate::slice::support::plan(&Settings::default()).unwrap();
        assert!(!plain.blockages && !plain.notes.iter().any(|n| n == NOTE));
        let mut s: Settings = Settings::default();
        s.set(crate::slice::no_logic::SETTING, Value::s(crate::slice::no_logic::ON)).unwrap();
        let bare = crate::slice::support::plan(&s).unwrap();
        assert!(bare.no_logic && !bare.notes.iter().any(|n| n == NOTE), "No Logic alone leaves it shut");
        let mut s: Settings = Settings::default();
        s.set(crate::dungeon_blockages::SETTING, Value::Bool(true)).unwrap();
        let on = crate::slice::support::plan(&s).unwrap();
        assert!(on.blockages && on.notes.iter().any(|n| n == NOTE));
    }
}
