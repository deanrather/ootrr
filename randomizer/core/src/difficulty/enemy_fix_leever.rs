use crate::byml::{Byml, Node};
use crate::difficulty::extras::EXT;
use crate::difficulty::leevers as lv;
use crate::error::Res;
use crate::romfs::Romfs;
use crate::staging::Out;

pub fn is_custom(kind: &str) -> bool {
    kind == lv::SMALL_CLASS || kind == lv::GIANT_CLASS
}

fn matches_class(gy: &str, class: &str) -> bool {
    gy == class || gy.strip_prefix(class).is_some_and(|r: &str| r.starts_with("_Size"))
}

pub fn placed(rf: &mut Romfs, outs: &[Out]) -> Res<Vec<&'static str>> {
    let mut small: bool = false;
    let mut giant: bool = false;
    for o in outs.iter().filter(|o: &&Out| o.path.starts_with("Banc/") && o.path.ends_with(EXT)) {
        let raw: Vec<u8> = rf.zs.decompress(&o.z)?;
        let y: Byml = Byml::parse(&raw)?;
        let acts: &[Node] = y.root.get("Actors").and_then(|l: &Node| l.as_arr()).unwrap_or(&[]);
        for a in acts {
            let Some(gy) = a.get("Gyaml").and_then(|v: &Node| v.as_str()) else {
                continue;
            };
            if matches_class(gy, lv::SMALL_CLASS) {
                small = true;
            }
            if matches_class(gy, lv::GIANT_CLASS) {
                giant = true;
            }
        }
        if small && giant {
            break;
        }
    }
    let mut out: Vec<&'static str> = Vec::new();
    if small {
        out.push(lv::SMALL_CLASS);
    }
    if giant {
        out.push(lv::GIANT_CLASS);
    }
    Ok(out)
}

pub fn classes(rf: &mut Romfs, outs: &[Out], giant: bool, swapped: bool) -> Res<Vec<&'static str>> {
    let mut out: Vec<&'static str> = if giant {
        vec![lv::SMALL_CLASS, lv::GIANT_CLASS]
    } else {
        placed(rf, outs)?
    };
    if swapped && out.is_empty() {
        out.push(lv::SMALL_CLASS);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::ainb::{audit, Ainb};
    use crate::difficulty::enemy_data::{self as ed, Age, Placement, Scope, Source as Src};
    use crate::difficulty::enemy_plan::{Add, Pick};
    use crate::difficulty::enemy_write::{self as ew, Written};
    use crate::difficulty::leevers::Made;
    use crate::rsizetable::{self, Rst};
    use crate::sarc::{self, Entry};
    use crate::staging::BANC_DICT;
    use crate::zs;

    fn none(_p: &str) -> Option<Vec<u8>> {
        None
    }

    fn dump() -> Option<PB> {
        let s: String = std::env::var("OOTRR_ROMFS").ok()?;
        let p: PB = PB::from(s);
        p.is_dir().then_some(p)
    }

    fn banc_out(path: &str, kinds: &[&str]) -> Out {
        let acts: Vec<Node> = kinds.iter().enumerate().map(|(i, k): (usize, &&str)| Node::Map(vec![("Gyaml".to_string(), Node::Str((*k).to_string())), ("Hash".to_string(), Node::U64(i as u64 + 1))])).collect();
        let y: Byml = Byml { root: Node::Map(vec![("Actors".to_string(), Node::Arr(acts))]), version: 7, big: false };
        let b: Vec<u8> = y.write().unwrap();
        let z: Vec<u8> = zs::compress_raw(&b, Some(BANC_DICT)).unwrap();
        Out { path: path.to_string(), old: b.len(), new: b.len(), z }
    }

    #[test]
    fn custom_match_distinguishes_small_and_giant_and_sized_variants() {
        assert!(is_custom(lv::SMALL_CLASS));
        assert!(is_custom(lv::GIANT_CLASS));
        assert!(!is_custom(lv::BASE));
        assert!(matches_class("Enemy_Leever_Gate_Size150", lv::SMALL_CLASS));
        assert!(!matches_class(lv::GIANT_CLASS, lv::SMALL_CLASS));
        assert!(matches_class("Enemy_Leever_Gate_Giant_Size075", lv::GIANT_CLASS));
    }

    #[test]
    fn classes_detects_only_placed_variants_across_banc_files_without_romfs_packs() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let g_only: Vec<Out> = vec![banc_out("Banc/Field/HyruleField_Adult_Static.bcett.byml.zs", &[lv::GIANT_CLASS])];
        assert_eq!(classes(&mut rf, &g_only, false, false).unwrap(), vec![lv::GIANT_CLASS]);
        let s_sized: Vec<Out> = vec![banc_out("Banc/Dungeon/InsideDekuTree_Static.bcett.byml.zs", &["Enemy_Leever_Gate_Size125"])];
        assert_eq!(classes(&mut rf, &s_sized, false, false).unwrap(), vec![lv::SMALL_CLASS]);
        assert_eq!(classes(&mut rf, &g_only, true, false).unwrap(), vec![lv::SMALL_CLASS, lv::GIANT_CLASS]);
        assert_eq!(classes(&mut rf, &[], false, true).unwrap(), vec![lv::SMALL_CLASS]);
        assert!(classes(&mut rf, &[], false, false).unwrap().is_empty());
    }

    #[test]
    fn both_custom_leever_packs_audit_cleanly_and_write_for_swaps_and_extras() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let rst: Rst = rsizetable::load(&mut rf).unwrap();
        let m: Made = lv::stage(&mut rf, &none, &rst, &[lv::SMALL_CLASS, lv::GIANT_CLASS]).unwrap();
        let again: Made = lv::stage(&mut rf, &none, &rst, &[lv::SMALL_CLASS, lv::GIANT_CLASS]).unwrap();
        assert!(m.outs.iter().zip(again.outs.iter()).all(|(a, b): (&Out, &Out)| a.path == b.path && a.z == b.z));
        for c in [lv::SMALL_CLASS, lv::GIANT_CLASS] {
            let p: String = lv::pack_of(c);
            let o: &Out = m.outs.iter().find(|x: &&Out| x.path == p).unwrap();
            let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            let mut ainbs: usize = 0;
            for e in es.iter().filter(|e: &&Entry| e.name.ends_with(".ainb")) {
                let a: Ainb = Ainb::parse(&e.data).unwrap();
                let errs: Vec<String> = audit(&a);
                assert!(errs.is_empty(), "{c} {}: {errs:?}", e.name);
                let qs: Vec<i16> = a.find_els(lv::SAND_QUERY).into_iter().map(|q: usize| q as i16).collect();
                for i in 0..a.els.len() {
                    for g in a.input_ids(i, lv::BOOL) {
                        assert!(a.input(lv::BOOL, g).is_none_or(|x| !qs.contains(&x.src)), "{c} {} el {i} still reads sand query", e.name);
                    }
                }
                ainbs += 1;
            }
            assert!(ainbs >= 5, "{c}: {ainbs}");
        }
        let d: &ed::Data = ed::data().unwrap();
        let from: &Placement = d.placements.iter().find(|p: &&Placement| p.scope == Scope::Enemy && p.source == Src::Vanilla && p.kind == "Enemy_Keese" && p.can_be_swapped).unwrap();
        let pk: Pick = Pick { id: from.id.clone(), map: from.map.clone(), hash: from.hash.unwrap(), from: from.kind.clone(), to: lv::GIANT_CLASS.to_string() };
        let w: Written = ew::write(&mut rf, &none, &[pk]).unwrap();
        assert!(w.leevers);
        assert_eq!(classes(&mut rf, &w.outs, false, w.leevers).unwrap(), vec![lv::GIANT_CLASS]);
        let add_g: Add = Add { id: "extra-lg".to_string(), map: from.map.clone(), age: Age::Both, room: from.room, kind: lv::GIANT_CLASS.to_string(), pos: [from.pos[0], from.pos[1], from.pos[2]], rot_y: 0.0, scale: None, behavior: None };
        let add_s: Add = Add { id: "extra-ls".to_string(), kind: lv::SMALL_CLASS.to_string(), ..add_g.clone() };
        let xs: Vec<Out> = ew::write_extras(&mut rf, &none, &[add_g, add_s]).unwrap();
        assert_eq!(classes(&mut rf, &xs, false, false).unwrap(), vec![lv::SMALL_CLASS, lv::GIANT_CLASS]);
    }
}
