use std::collections::BTreeMap as BM;
use std::path::Path as P;

use crate::byml::{Byml, Node};
use crate::error::{Error as E, Res};
use crate::flair::{edit_zs, hud};
use crate::map_tracker::menu::MAP_AINB;
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::staging::{edit_staged, Out};

pub mod atoms;
pub mod events;
pub mod layout;
pub mod logic;
pub mod menu;
pub mod plan;
pub mod stamp;

pub use plan::{plan_areas, CheckFlag, Input, StampKind, TrackedCheck};

pub const MAP_ROOM: u32 = 0x10000;
pub const HEAP_DEF: &str = "System/HeapSize/Product.Nin_Ounce_NVN2.HeapDef.byml.zs";
pub const HEAPS_KB: [(&str, i32); 2] = [("Scene", 36864), ("SceneHeapParent", 34816)];

pub fn patch_heap_def(raw: &[u8]) -> Res<Vec<u8>> {
    let mut b: Byml = Byml::parse(raw)?;
    for (name, kb) in HEAPS_KB {
        let size: Option<&mut Node> = b.root.get_mut("Heaps").and_then(|h| h.get_mut(name)).and_then(|h| h.get_mut("Size"));
        let Some(Node::I32(n)) = size else {
            return Err(E::Msg(format!("compass tracker: the heap table has no size for {name}")));
        };
        *n = kb.max(*n);
    }
    b.write()
}

pub fn stage(rf: &mut Romfs, work: &P, outs: &mut Vec<Out>, areas: &BM<&'static str, Vec<TrackedCheck>>) -> Res<()> {
    hud::stage_bntx(rf, work, outs)?;
    edit_zs(rf, work, outs, hud::BLARC_PATH, layout::patch_blarc)?;
    edit_zs(rf, work, outs, HEAP_DEF, patch_heap_def)?;
    edit_staged(rf, outs, work, MAP_AINB, false, |raw: &[u8]| menu::patch(raw, areas))
}

pub fn budget(t: &mut Rst) -> Res<()> {
    let now: u32 = t.get(MAP_AINB).ok_or(E::Format("compass tracker: the map graph has no size entry"))?;
    let room: u32 = now.checked_add(MAP_ROOM).ok_or(E::Format("compass tracker: the map graph is too large"))?;
    t.set_size(MAP_AINB, room)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;

    fn heaps(raw: &[u8]) -> Vec<(String, Node)> {
        let b: Byml = Byml::parse(raw).unwrap();
        let Some(Node::Map(m)) = b.root.get("Heaps") else { panic!("no heaps") };
        m.clone()
    }

    fn table(scene: i32, parent: Node) -> Vec<u8> {
        let row = |n: Node| -> Node { Node::Map(vec![("Size".to_string(), n)]) };
        let all: Node = Node::Map(vec![("Scene".to_string(), row(Node::I32(scene))), ("SceneHeapParent".to_string(), row(parent))]);
        Byml { root: Node::Map(vec![("Heaps".to_string(), all)]), version: 7, big: false }.write().unwrap()
    }

    #[test]
    fn feat_a_larger_heap_is_kept_and_a_table_without_the_heaps_is_refused() {
        let out: Vec<(String, Node)> = heaps(&patch_heap_def(&table(50000, Node::I32(18432))).unwrap());
        assert_eq!(out[0].1.get("Size"), Some(&Node::I32(50000)));
        assert_eq!(out[1].1.get("Size"), Some(&Node::I32(34816)));
        assert!(patch_heap_def(&table(20480, Node::Null)).is_err());
    }

    #[test]
    fn feat_real_romfs_only_the_two_scene_heaps_grow() {
        let p: PB = ootrr_game::test_romfs::path();
        if !p.join("Pack/ZsDic.pack.zs").is_file() {
            eprintln!("skipped: no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return;
        }
        let mut rf: Romfs = Romfs::open(&p).unwrap();
        let raw: Vec<u8> = rf.read_zs(HEAP_DEF).unwrap();
        let out: Vec<u8> = patch_heap_def(&raw).unwrap();
        assert!(patch_heap_def(&out).unwrap() == out, "a second patch changed the heap table");
        let (was, now): (Vec<(String, Node)>, Vec<(String, Node)>) = (heaps(&raw), heaps(&out));
        assert_eq!(was.len(), now.len());
        let mut moved: Vec<(&str, Option<&Node>, Option<&Node>)> = Vec::new();
        for (a, b) in was.iter().zip(&now) {
            assert_eq!((&a.0, a.1.get("Parent")), (&b.0, b.1.get("Parent")));
            if a != b {
                moved.push((&a.0, a.1.get("Size"), b.1.get("Size")));
            }
        }
        println!("COMPASS heaps {moved:?}, {} rows, {} -> {} bytes", now.len(), raw.len(), out.len());
        assert_eq!(moved, [("Scene", Some(&Node::I32(20480)), Some(&Node::I32(36864))), ("SceneHeapParent", Some(&Node::I32(18432)), Some(&Node::I32(34816)))]);
    }
}
