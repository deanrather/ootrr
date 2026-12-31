use crate::byml::{Byml, Node};
use crate::error::{Error as E, Res};
use crate::qol::{edit_zs, Have};
use crate::romfs::Romfs;
use crate::staging::Out;

pub const NUM: u16 = 786;
pub const SETTING: &str = "quick_swap_hud";
pub const TABLE: &str = "RSDB/UIScreen.Product.111.rstbl.byml.zs";
pub const BACKDROP: &str = "ShortCutBG_00";
pub const HUD: &str = "PlayerStatus_00";
pub const NAME: &str = "Name";
pub const UNIT: &str = "DrawUnitId";
pub const KEY: &str = "SortKey";
pub const OLD_UNIT: i64 = 1;
pub const OLD_KEY: i64 = 6500;
pub const NEW_KEY: u16 = 6000;

pub const NOTE: &str = "Hearts, magic and the item buttons stay on screen while the Quick Swap menu is open.";

fn int(r: &Node, k: &str) -> i64 {
    match r.get(k) {
        Some(Node::I32(v)) => i64::from(*v),
        Some(Node::U32(v)) => i64::from(*v),
        _ => 0,
    }
}

fn name(r: &Node) -> &str {
    r.get(NAME).and_then(|v| v.as_str()).unwrap_or("")
}

fn rows(y: &Byml) -> Res<&[Node]> {
    y.root.as_arr().ok_or(E::Format("quick swap hud: the screen table is not a list"))
}

pub fn order(y: &Byml) -> Res<Vec<(i64, &str, i64)>> {
    let mut out: Vec<(i64, &str, i64)> = rows(y)?.iter().map(|r| (int(r, KEY), name(r), int(r, UNIT))).collect();
    out.sort();
    Ok(out)
}

pub fn below_hud(y: &Byml) -> Res<bool> {
    let o: Vec<(i64, &str, i64)> = order(y)?;
    let Some(i) = o.iter().position(|r| r.1 == BACKDROP) else {
        return Ok(false);
    };
    Ok(o[i].2 == 0 && o.get(i + 1).is_some_and(|r| r.1 == HUD && r.2 == 0))
}

pub fn patch(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let hits: Vec<usize> = rows(&y)?.iter().enumerate().filter(|(_, r)| name(r) == BACKDROP).map(|(i, _)| i).collect();
    let [i] = hits.as_slice() else {
        return Err(E::Msg(format!("quick swap hud: expected one {BACKDROP} row, found {}", hits.len())));
    };
    let list: &mut Vec<Node> = y.root.as_arr_mut().ok_or(E::Format("quick swap hud: the screen table is not a list"))?;
    let r: &mut Node = &mut list[*i];
    if int(r, UNIT) != OLD_UNIT || int(r, KEY) != OLD_KEY {
        return Err(E::Msg(format!("quick swap hud: {BACKDROP} is not in draw unit {OLD_UNIT} at sort key {OLD_KEY}, so the table is patched already or is not the one this edit knows")));
    }
    let key: Node = match r.get(KEY) {
        Some(Node::U32(_)) => Node::U32(u32::from(NEW_KEY)),
        _ => Node::I32(i32::from(NEW_KEY)),
    };
    r.remove(UNIT);
    r.set(KEY, key);
    if !below_hud(&y)? {
        return Err(E::Msg(format!("quick swap hud: {BACKDROP} does not land directly below {HUD} in the game view")));
    }
    y.write()
}

pub fn stage(rf: &mut Romfs, have: Have) -> Res<Out> {
    edit_zs(rf, have, TABLE, patch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::Ainb;
    use crate::settings::{Settings, Value};

    const WHEEL: &str = "ShortCut_00";
    const PAUSE_BACKDROP: &str = "MenuBG_00";
    const OPEN_NODE: &str = "SeqOneShotOpenScreen";
    const OPENERS: [&str; 2] = ["Sequence/ShortCutPauseOn.module.ainb", "Sequence/OcarinaPauseOn.module.ainb"];

    fn row(name: &str, unit: Option<i32>, key: i32) -> Node {
        let mut m: Vec<(String, Node)> = vec![("Class".to_string(), Node::Str(format!("UI{name}")))];
        if let Some(u) = unit {
            m.push((UNIT.to_string(), Node::I32(u)));
        }
        m.push((NAME.to_string(), Node::Str(name.to_string())));
        m.push((KEY.to_string(), Node::I32(key)));
        Node::Map(m)
    }

    fn table(more: Vec<Node>) -> Vec<u8> {
        let mut v: Vec<Node> = vec![row("MenuBG_00", None, 4000), row("NumDisplay_00", None, 6000), row(HUD, None, 6001), row(BACKDROP, Some(1), 6500), row(WHEEL, Some(1), 6700)];
        v.extend(more);
        Byml { root: Node::Arr(v), version: 7, big: false }.write().unwrap()
    }

    fn find<'a>(y: &'a Byml, n: &str) -> &'a Node {
        y.root.as_arr().unwrap().iter().find(|r| name(r) == n).unwrap()
    }

    fn romfs() -> Option<Romfs> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.is_dir() {
            eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", p.display());
            return None;
        }
        Some(Romfs::open(&p).unwrap())
    }

    #[test]
    fn setting_is_optional_and_adds_a_note() {
        let mut s: Settings = Settings::default();
        let mut bad: Vec<String> = Vec::new();
        assert!(!crate::qol::read(&s, &mut bad).quick_swap_hud);
        s.set(SETTING, Value::Bool(true)).unwrap();
        let o: crate::qol::Opts = crate::qol::read(&s, &mut bad);
        assert!(bad.is_empty());
        assert!(o.quick_swap_hud && o.any());
        assert!(o.notes().contains(&NOTE.to_string()));
    }

    #[test]
    fn feat_the_backdrop_moves_to_the_game_view_directly_below_the_hud() {
        let raw: Vec<u8> = table(Vec::new());
        let old: Byml = Byml::parse(&raw).unwrap();
        assert!(!below_hud(&old).unwrap());
        let new: Byml = Byml::parse(&patch(&raw).unwrap()).unwrap();
        assert!(below_hud(&new).unwrap());
        let names: Vec<&str> = order(&new).unwrap().iter().map(|r| r.1).collect();
        assert_eq!(names, vec!["MenuBG_00", "NumDisplay_00", BACKDROP, HUD, WHEEL]);
        let r: &Node = find(&new, BACKDROP);
        assert_eq!(r.get(UNIT), None);
        assert_eq!(r.get(KEY), Some(&Node::I32(i32::from(NEW_KEY))));
        assert_eq!(r.get("Class"), find(&old, BACKDROP).get("Class"));
        for n in ["MenuBG_00", "NumDisplay_00", HUD, WHEEL] {
            assert_eq!(find(&new, n), find(&old, n), "{n}");
        }
    }

    #[test]
    fn a_second_patch_is_refused() {
        let once: Vec<u8> = patch(&table(Vec::new())).unwrap();
        let e: String = patch(&once).unwrap_err().to_string();
        assert!(e.contains("patched already"), "{e}");
    }

    #[test]
    fn a_table_this_edit_does_not_know_is_refused() {
        let none: Vec<u8> = Byml { root: Node::Arr(vec![row(HUD, None, 6001)]), version: 7, big: false }.write().unwrap();
        assert!(patch(&none).unwrap_err().to_string().contains("found 0"));
        let two: Vec<u8> = table(vec![row(BACKDROP, Some(1), 6500)]);
        assert!(patch(&two).unwrap_err().to_string().contains("found 2"));
        let between: Vec<u8> = table(vec![row("Tips_00", None, 6000)]);
        assert!(patch(&between).unwrap_err().to_string().contains("directly below"));
        let overlay_hud: Vec<u8> = Byml { root: Node::Arr(vec![row(HUD, Some(1), 6001), row(BACKDROP, Some(1), 6500)]), version: 7, big: false }.write().unwrap();
        assert!(patch(&overlay_hud).unwrap_err().to_string().contains("directly below"));
        let not_a_list: Vec<u8> = Byml { root: Node::Map(Vec::new()), version: 7, big: false }.write().unwrap();
        assert!(patch(&not_a_list).is_err());
    }

    #[test]
    fn an_unsigned_sort_key_keeps_its_type() {
        let mut y: Byml = Byml::parse(&table(Vec::new())).unwrap();
        for r in y.root.as_arr_mut().unwrap() {
            let k: u32 = int(r, KEY) as u32;
            r.set(KEY, Node::U32(k));
        }
        let new: Byml = Byml::parse(&patch(&y.write().unwrap()).unwrap()).unwrap();
        assert_eq!(find(&new, BACKDROP).get(KEY), Some(&Node::U32(u32::from(NEW_KEY))));
        assert!(below_hud(&new).unwrap());
    }

    #[test]
    fn real_romfs_only_the_backdrop_row_changes_and_it_lands_directly_below_the_hud() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let raw: Vec<u8> = rf.read_zs(TABLE).unwrap();
        let old: Byml = Byml::parse(&raw).unwrap();
        assert_eq!(old.write().unwrap(), raw, "the vanilla table does not rewrite byte for byte");
        let out: Vec<u8> = patch(&raw).unwrap();
        assert!(out.len() <= raw.len(), "the table grew from {} to {}", raw.len(), out.len());
        let new: Byml = Byml::parse(&out).unwrap();
        let (a, b): (&[Node], &[Node]) = (old.root.as_arr().unwrap(), new.root.as_arr().unwrap());
        assert_eq!(a.len(), b.len());
        let mut changed: Vec<&str> = Vec::new();
        for (x, y) in a.iter().zip(b) {
            assert_eq!(name(x), name(y));
            if x != y {
                changed.push(name(x));
            }
        }
        assert_eq!(changed, vec![BACKDROP]);
        let (x, y): (&Node, &Node) = (find(&old, BACKDROP), find(&new, BACKDROP));
        let Node::Map(m) = x else {
            panic!("the backdrop row is not a map");
        };
        for (k, v) in m.iter().filter(|e| e.0 != UNIT && e.0 != KEY) {
            assert_eq!(y.get(k), Some(v), "{k}");
        }
        assert_eq!((int(y, UNIT), int(y, KEY)), (0, i64::from(NEW_KEY)));
        assert_eq!(y.get(UNIT), None);
        assert!(below_hud(&new).unwrap());
        assert!(patch(&out).unwrap_err().to_string().contains("patched already"));
        println!("screen table {} -> {} bytes, {} rows, changed rows {changed:?}", raw.len(), out.len(), a.len());
    }

    #[test]
    fn real_romfs_the_wheel_stays_above_the_hud_and_the_pause_backdrop_already_sits_below_it() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let raw: Vec<u8> = rf.read_zs(TABLE).unwrap();
        let old: Byml = Byml::parse(&raw).unwrap();
        assert_eq!((int(find(&old, HUD), UNIT), find(&old, HUD).get(UNIT)), (0, None));
        assert_eq!(int(find(&old, PAUSE_BACKDROP), UNIT), 0);
        assert!(int(find(&old, PAUSE_BACKDROP), KEY) < int(find(&old, HUD), KEY));
        assert_eq!((int(find(&old, BACKDROP), UNIT), int(find(&old, BACKDROP), KEY)), (OLD_UNIT, OLD_KEY));
        let new: Byml = Byml::parse(&patch(&raw).unwrap()).unwrap();
        let o: Vec<(i64, &str, i64)> = order(&new).unwrap();
        let at = |n: &str| o.iter().position(|r| r.1 == n).unwrap();
        assert_eq!(at(BACKDROP) + 1, at(HUD));
        assert!(at(WHEEL) > at(HUD));
        assert_eq!(o[at(WHEEL)].2, 1);
        let freed: Vec<&str> = order(&old).unwrap().iter().filter(|r| r.0 > i64::from(NEW_KEY) && r.0 < OLD_KEY).map(|r| r.1).collect();
        assert_eq!(freed, vec![HUD, "ActionGuideTips_00"], "screens the backdrop no longer covers");
    }

    #[test]
    fn real_romfs_the_wheel_and_the_ocarina_open_the_backdrop_and_no_graph_needs_an_edit() {
        let Some(rf) = romfs() else {
            return;
        };
        for f in OPENERS {
            let a: Ainb = Ainb::parse(&rf.read(f).unwrap()).unwrap();
            let opens: usize = a.find_els(OPEN_NODE).into_iter().filter(|&i| a.in_str(i, "ScreenName") == Some(BACKDROP)).count();
            assert_eq!(opens, 1, "{f}");
            for i in 0..a.els.len() {
                assert_ne!(a.in_str(i, "ScreenName"), Some(HUD), "{f} element {i} names the HUD");
            }
        }
    }

    #[test]
    fn real_romfs_only_this_setting_writes_the_screen_table() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let off: crate::qol::Opts = crate::qol::Opts::default();
        assert!(crate::qol::stage(&mut rf, &off, &|_| None).unwrap().is_empty());
        let on: crate::qol::Opts = crate::qol::Opts { quick_swap_hud: true, ..off };
        let outs: Vec<Out> = crate::qol::stage(&mut rf, &on, &|_| None).unwrap();
        assert_eq!(outs.iter().map(|o| o.path.as_str()).collect::<Vec<&str>>(), vec![TABLE]);
        assert!(outs[0].new <= outs[0].old);
        let back: Byml = Byml::parse(&rf.zs.decompress(&outs[0].z).unwrap()).unwrap();
        assert!(below_hud(&back).unwrap());
        assert!(crate::qol::files().contains(&TABLE.to_string()));
        let staged: Vec<u8> = rf.zs.decompress(&outs[0].z).unwrap();
        let again: Res<Vec<Out>> = crate::qol::stage(&mut rf, &on, &|p: &str| (p == TABLE).then(|| outs[0].z.clone()));
        assert!(again.is_err(), "a table staged twice must be refused");
        assert!(patch(&staged).is_err());
    }
}
