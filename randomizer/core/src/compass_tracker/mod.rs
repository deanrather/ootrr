use std::collections::BTreeMap as BM;
use std::path::Path as P;

use crate::ap::watch::MAIN;
use crate::byml::{Byml, Node};
use crate::compass_tracker::logic::CompiledLogic;
use crate::error::{Error as E, Res};
use crate::flair::{edit_zs, hud};
use crate::map_tracker::menu::MAP_AINB;
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::settings::seed::SeedFile as Sf;
use crate::shops::Layout as Ly;
use crate::slice::data::Data;
use crate::slice::support::Plan as Sp;
use crate::staging::{edit_staged, Out};

pub mod atoms;
pub mod events;
pub mod layout;
pub mod logic;
pub mod menu;
pub mod minimap;
pub mod pins;
pub mod plan;
pub mod stamp;

pub use plan::{plan_areas, CheckFlag, Input, StampKind, TrackedCheck};

pub const MAP_ROOM: u32 = 0x10000;
pub const HEAP_DEF: &str = "System/HeapSize/Product.Nin_Ounce_NVN2.HeapDef.byml.zs";
pub const NODE_DEFS: &str = "Logic/NodeDefinition/Node.Product.111.aidefn.byml.zs";
pub const HEAPS_KB: [(&str, i32); 2] = [("Scene", 20480), ("SceneHeapParent", 18432)];
pub const MAP_COPIES: usize = 4;
pub const SPARE_KB: usize = 8192;
pub const LEAST_KB: usize = 16384;

pub fn heap_growth_kb(map_bytes: usize) -> Res<i32> {
    let kb: usize = map_bytes.saturating_mul(MAP_COPIES).div_ceil(1024).saturating_add(SPARE_KB).max(LEAST_KB);
    i32::try_from(kb).map_err(|_| E::Format("compass tracker: the map graph is too large for the scene heap"))
}

pub fn patch_heap_def(raw: &[u8], map_bytes: usize) -> Res<Vec<u8>> {
    let more: i32 = heap_growth_kb(map_bytes)?;
    let mut b: Byml = Byml::parse(raw)?;
    for (name, own) in HEAPS_KB {
        let kb: i32 = own.saturating_add(more);
        let size: Option<&mut Node> = b.root.get_mut("Heaps").and_then(|h| h.get_mut(name)).and_then(|h| h.get_mut("Size"));
        let Some(Node::I32(n)) = size else {
            return Err(E::Msg(format!("compass tracker: the heap table has no size for {name}")));
        };
        *n = kb.max(*n);
    }
    b.write()
}

pub fn sources() -> Vec<String> {
    [HEAP_DEF, NODE_DEFS, hud::BLARC_PATH, hud::BNTX_PATH, crate::chest_slot::LIST, pins::MAP_PARAM].into_iter().chain(graphs()).map(str::to_string).collect()
}

fn graphs() -> impl Iterator<Item = &'static str> {
    [MAP_AINB, MAIN].into_iter().chain(minimap::HUDS)
}

pub fn stage(rf: &mut Romfs, work: &P, outs: &mut Vec<Out>, d: &Data, seed: &Sf, p: &Sp, areas: &BM<&'static str, Vec<TrackedCheck>>) -> Res<()> {
    let marks: pins::Plan = pins::Plan::new(rf, d, seed, p, areas)?;
    let hides: Vec<&pins::Pin> = marks.hides().collect();
    let lay: Option<Ly> = crate::shops::seed::layout(seed)?;
    let owned: Option<Data> = lay.as_ref().map(|l| crate::shops::logic::data_with(d, l)).transpose()?;
    let logic: CompiledLogic = logic::compile(d, owned.as_ref().unwrap_or(d), seed, areas)?;
    hud::stage_bntx(rf, work, outs)?;
    marks.stage(rf, work, outs)?;
    edit_zs(rf, work, outs, hud::BLARC_PATH, layout::patch_blarc)?;
    edit_staged(rf, outs, work, MAP_AINB, false, |raw: &[u8]| minimap::menu_show(&menu::patch(raw, &logic, &hides)?))?;
    let live: BM<&str, Vec<&pins::Pin>> = marks.live();
    edit_staged(rf, outs, work, MAIN, false, |raw: &[u8]| minimap::play(&pins::live::patch(raw, &live)?))?;
    for path in minimap::HUDS {
        edit_staged(rf, outs, work, path, false, minimap::hud)?;
    }
    let bytes: usize = outs.iter().filter(|o| graphs().any(|g| g == o.path)).map(|o| o.new).sum();
    edit_zs(rf, work, outs, HEAP_DEF, |raw: &[u8]| patch_heap_def(raw, bytes))
}

pub fn budget(t: &mut Rst) -> Res<()> {
    for path in graphs() {
        let now: u32 = t.get(path).ok_or_else(|| E::Msg(format!("compass tracker: {path} has no size entry")))?;
        let room: u32 = now.checked_add(MAP_ROOM).ok_or_else(|| E::Msg(format!("compass tracker: {path} is too large")))?;
        t.set_size(path, room)?;
    }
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
        let out: Vec<(String, Node)> = heaps(&patch_heap_def(&table(50000, Node::I32(18432)), 0).unwrap());
        assert_eq!(out[0].1.get("Size"), Some(&Node::I32(50000)));
        assert_eq!(out[1].1.get("Size"), Some(&Node::I32(34816)));
        assert!(patch_heap_def(&table(20480, Node::Null), 0).is_err());
    }

    #[test]
    fn feat_the_scene_heaps_grow_with_the_four_copies_of_the_map_graph() {
        assert_eq!(heap_growth_kb(635_820).unwrap(), 16384);
        for bytes in [1usize << 21, 3_000_001, 10_000_000] {
            let more: usize = heap_growth_kb(bytes).unwrap() as usize * 1024;
            assert!(more >= 4 * bytes + (8 << 20) && more < 4 * bytes + (8 << 20) + 1024, "{bytes}: {more}");
        }
        assert!(heap_growth_kb(usize::MAX).is_err());
        let out: Vec<(String, Node)> = heaps(&patch_heap_def(&table(20480, Node::I32(18432)), 10_000_000).unwrap());
        assert_eq!((out[0].1.get("Size"), out[1].1.get("Size")), (Some(&Node::I32(20480 + 47255)), Some(&Node::I32(18432 + 47255))));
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
        let out: Vec<u8> = patch_heap_def(&raw, 635_820).unwrap();
        assert!(patch_heap_def(&out, 635_820).unwrap() == out, "a second patch changed the heap table");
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
