use crate::ainb::build::Spec;
use crate::ainb::graft::SIMULTANEOUS;
use crate::ainb::{audit, Ainb};
use crate::byml::{Byml, Node};
use crate::error::{Error as E, Res};
use crate::flair::gameover::{add_choice, add_stop, add_subtitle_query, add_toggle, append_kid, in_bool_const, source_of, str_val, subtitle_query, BOOL, BOOL_SELECTOR, MASTER_NODE, S32, STOP_ANIM_NODE, STR, VISIBLE_NODE};
use crate::flair::hud::{HUD_HIDDEN_FRAME, HUD_OWN_ANIM, HUD_SHOWN_FRAME, HUD_TOGGLE_ANIM};
use crate::qol::{edit_plain, edit_zs, Have};
use crate::romfs::Romfs;
use crate::staging::Out;
use std::path::Path as P;

pub const OPEN: &str = "Sequence/ShortCutPauseOn.module.ainb";
pub const CLOSE: &str = "Sequence/ShortCutPauseOff.module.ainb";
pub const GAUGE_ANIM: &str = "InGauge";
pub const GAUGE_FRAME: f32 = 12.0;
const OPEN_NODE: &str = "SeqOneShotOpenScreen";
const CLOSE_NODE: &str = "SeqOneShotCloseScreen";
const PARTS_NODE: &str = "SeqOneShotSetVisibleOfPlayerStatusScreenForProMode";
const LAYER_NODE: &str = "SeqOneShotSetLayerVisible";
const PRO_NODE: &str = "SeqQueryIsProMode";
const SUBTITLE_SCREEN: &str = "MessageInGame_00";
const MAIN_LAYER: i32 = 460120899;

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

pub const NOTE: &str = "Hearts, magic and the item buttons stay on screen while the Quick Swap menu is open. With the In-Game Interface set to Pro or Master, hearts and magic appear while it is open.";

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

fn flag(v: bool) -> Vec<u8> {
    u32::from(v).to_le_bytes().to_vec()
}

fn names_hud(a: &Ainb) -> bool {
    (0..a.els.len()).any(|i| a.in_str(i, "ScreenName") == Some(HUD))
}

fn fresh(raw: &[u8]) -> Res<Ainb> {
    let a: Ainb = Ainb::parse(raw)?;
    if names_hud(&a) {
        return Err(E::Format("quick swap hud: the graph already names the play HUD"));
    }
    Ok(a)
}

fn host(a: &Ainb, node: &str) -> Res<usize> {
    let hits: Vec<usize> = a.find_els(node).into_iter().filter(|&i| a.in_str(i, "ScreenName") == Some(BACKDROP)).collect();
    let [i] = hits.as_slice() else {
        return Err(E::Msg(format!("quick swap hud: expected one {node} of {BACKDROP}, found {}", hits.len())));
    };
    let (p, _): (usize, usize) = a.parent_of(*i)?;
    if a.el_type(p) != SIMULTANEOUS {
        return Err(E::Msg(format!("quick swap hud: the {node} of {BACKDROP} is not a step of a Simultaneous node")));
    }
    Ok(p)
}

fn finish(a: &Ainb, label: &str) -> Res<Vec<u8>> {
    let bad: Vec<String> = audit(a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("quick swap hud {label}: the patched graph fails its audit: {}", bad.join("; "))));
    }
    let out: Vec<u8> = a.write()?;
    if Ainb::parse(&out)?.write()? != out {
        return Err(E::Msg(format!("quick swap hud {label}: the patched graph does not read back")));
    }
    Ok(out)
}

fn add_visible(a: &mut Ainb, screen: &str, on: bool, seed: &str) -> Res<usize> {
    let name: Vec<u8> = str_val(a, screen);
    let s: Spec = Spec::node(VISIBLE_NODE, seed).prop(BOOL, "ExecuteEveryFrame", vec![0; 4]);
    let s: Spec = if on { s.constant(BOOL, "IsVisible", flag(true)) } else { s.idle(BOOL, "IsVisible", flag(false)) };
    a.add_node(&s.constant(STR, "ScreenName", name))
}

fn add_parts(a: &mut Ainb, on: bool, seed: &str) -> Res<usize> {
    let s: Spec = Spec::node(PARTS_NODE, seed).prop(BOOL, "ExecuteEveryFrame", vec![0; 4]);
    a.add_node(&if on { s.constant(BOOL, "isVisible", flag(true)) } else { s.idle(BOOL, "isVisible", flag(false)) })
}

fn add_main_shown(a: &mut Ainb, seed: &str) -> Res<usize> {
    a.add_node(
        &Spec::node(LAYER_NODE, seed)
            .prop(BOOL, "ExecuteEveryFrame", vec![0; 4])
            .constant(S32, "LayerTag", MAIN_LAYER.to_le_bytes().to_vec())
            .constant(BOOL, "IsVisible", flag(true)),
    )
}

fn add_by_mode(a: &mut Ainb, master: usize, pro: usize, other: usize, tag: &str) -> Res<usize> {
    let seeds: [String; 4] = ["is-master", "is-pro", "pro", "mode"].map(|s| format!("ootrr-quick-swap#{tag}-{s}"));
    let is_master: usize = a.add_node(&Spec::query(MASTER_NODE, &seeds[0]).out(BOOL, "IsProMasterMode"))?;
    let is_pro: usize = a.add_node(&Spec::query(PRO_NODE, &seeds[1]).out(BOOL, "IsProMode"))?;
    let lower: usize = add_choice(a, is_pro, pro, other, &seeds[2])?;
    add_choice(a, is_master, master, lower, &seeds[3])
}

pub fn patch_open(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = fresh(raw)?;
    let at: usize = host(&a, OPEN_NODE)?;
    let show: usize = add_visible(&mut a, HUD, true, "ootrr-quick-swap#open-show")?;
    let parts: usize = add_parts(&mut a, true, "ootrr-quick-swap#open-master-parts")?;
    let master: usize = a.add_node(&Spec::composite(SIMULTANEOUS, "ootrr-quick-swap#open-master").prop(S32, "EndPolicy", vec![0; 4]).prop(S32, "ResultPolicy", vec![0; 4]).kid(show, "").kid(parts, ""))?;
    let pro: usize = add_parts(&mut a, true, "ootrr-quick-swap#open-parts")?;
    let other: usize = add_visible(&mut a, SUBTITLE_SCREEN, false, "ootrr-quick-swap#open-other")?;
    let mode: usize = add_by_mode(&mut a, master, pro, other, "open")?;
    append_kid(&mut a, at, mode)?;
    finish(&a, "open")
}

pub fn patch_close(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = fresh(raw)?;
    let at: usize = host(&a, CLOSE_NODE)?;
    let master: usize = add_visible(&mut a, HUD, false, "ootrr-quick-swap#close-hide")?;
    let pro: usize = add_parts(&mut a, false, "ootrr-quick-swap#close-parts")?;
    let other: usize = add_main_shown(&mut a, "ootrr-quick-swap#close-other")?;
    let mode: usize = add_by_mode(&mut a, master, pro, other, "close")?;
    append_kid(&mut a, at, mode)?;
    finish(&a, "close")
}

fn master_step(a: &Ainb) -> Res<(usize, usize)> {
    let hits: Vec<usize> = (0..a.els.len()).filter(|&i| a.el_type(i) == BOOL_SELECTOR && source_of(a, i, BOOL, "Input").is_some_and(|q| a.el_name(q) == MASTER_NODE)).collect();
    let [sel] = hits.as_slice() else {
        return Err(E::Msg(format!("quick swap hud: expected one Master choice in the graph, found {}", hits.len())));
    };
    let at: usize = a.params[*sel].plugs.iter().position(|g| a.s(g.b) == "True").ok_or(E::Format("quick swap hud: the Master choice has no True step"))?;
    Ok((*sel, at))
}

fn with_flair(raw: &[u8]) -> Res<Ainb> {
    let a: Ainb = Ainb::parse(raw)?;
    if a.find_els(STOP_ANIM_NODE).into_iter().any(|i| a.in_str(i, "AnimationName") == Some(HUD_OWN_ANIM.0)) {
        return Err(E::Format("quick swap hud: the graph already shows the parts Flair hides"));
    }
    Ok(a)
}

pub fn flair_open(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = with_flair(raw)?;
    let (sel, at): (usize, usize) = master_step(&a)?;
    let master: usize = a.params[sel].plugs[at].a as usize;
    if master >= a.els.len() || a.el_type(master) != SIMULTANEOUS {
        return Err(E::Format("quick swap hud: the Master step of the open graph is not a Simultaneous node"));
    }
    let own: usize = add_stop(&mut a, HUD_OWN_ANIM.0, HUD_SHOWN_FRAME, "ootrr-quick-swap#open-own")?;
    append_kid(&mut a, master, own)?;
    let parent: usize = host(&a, OPEN_NODE)?;
    let row: usize = add_stop(&mut a, HUD_TOGGLE_ANIM.0, HUD_SHOWN_FRAME, "ootrr-quick-swap#open-flair")?;
    append_kid(&mut a, parent, row)?;
    finish(&a, "open with flair")
}

pub fn flair_close(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = with_flair(raw)?;
    let (sel, at): (usize, usize) = master_step(&a)?;
    let hide: usize = a.params[sel].plugs[at].a as usize;
    if hide >= a.els.len() || a.el_name(hide) != VISIBLE_NODE || a.in_str(hide, "ScreenName") != Some(HUD) || in_bool_const(&a, hide, "IsVisible") != Some(false) {
        return Err(E::Format("quick swap hud: the Master step of the close graph does not hide the play HUD"));
    }
    let own: usize = add_stop(&mut a, HUD_OWN_ANIM.0, HUD_HIDDEN_FRAME, "ootrr-quick-swap#close-own")?;
    a.params[sel].plugs[at].a = own as u32;
    let parent: usize = host(&a, CLOSE_NODE)?;
    let subtitles: usize = match subtitle_query(&a)? {
        Some(q) => q,
        None => add_subtitle_query(&mut a)?,
    };
    add_toggle(&mut a, parent, subtitles, HUD_TOGGLE_ANIM.0, HUD_SHOWN_FRAME, HUD_HIDDEN_FRAME)?;
    finish(&a, "close with flair")
}

pub fn stage(rf: &mut Romfs, have: Have) -> Res<Vec<Out>> {
    Ok(vec![edit_zs(rf, have, TABLE, patch)?, edit_plain(rf, have, OPEN, patch_open)?, edit_plain(rf, have, CLOSE, patch_close)?])
}

pub fn stage_flair(rf: &mut Romfs, late: &mut Vec<Out>, work: &P) -> Res<()> {
    let open: Option<Vec<u8>> = match late.iter().find(|o| o.path == OPEN) {
        Some(o) => Some(o.z.clone()),
        None => crate::staging::staged(work, OPEN)?,
    };
    let Some(raw) = open else {
        return Ok(());
    };
    if !names_hud(&Ainb::parse(&raw)?) {
        return Ok(());
    }
    crate::staging::edit_staged(rf, late, work, OPEN, false, flair_open)?;
    crate::staging::edit_staged(rf, late, work, CLOSE, false, flair_close)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::build::ROLE;
    use crate::ainb::{Input, Param};
    use crate::flair::hud::{BLARC_PATH, PLAYER_STATUS_BUIL};
    use crate::flair::{buil, layout};
    use crate::qol::Opts;
    use crate::settings::{Settings, Value};
    use std::collections::{HashMap as HM, HashSet as HS};
    use std::path::PathBuf as PB;

    const WHEEL: &str = "ShortCut_00";
    const PAUSE_BACKDROP: &str = "MenuBG_00";
    const OPENERS: [&str; 2] = [OPEN, "Sequence/OcarinaPauseOn.module.ainb"];
    const F32: usize = 2;
    const ALPHA_TARGET: u8 = 4;
    const NO_WORK: &str = "no work folder";

    fn kids(a: &Ainb, i: usize) -> Vec<usize> {
        a.params[i].group(2).iter().map(|g| g.a as usize).collect()
    }

    fn choice(a: &Ainb, i: usize) -> (&str, usize, usize) {
        assert_eq!(a.el_type(i), BOOL_SELECTOR, "element {i}");
        let q: usize = source_of(a, i, BOOL, "Input").unwrap();
        let kid = |n: &str| a.params[i].group(2).iter().find(|g| a.s(g.b) == n).unwrap().a as usize;
        (a.el_name(q), kid("True"), kid("False"))
    }

    fn sets_screen(a: &Ainb, i: usize, screen: &str, on: bool) -> bool {
        a.el_name(i) == VISIBLE_NODE && a.in_str(i, "ScreenName") == Some(screen) && in_bool_const(a, i, "IsVisible") == Some(on)
    }

    fn sets_parts(a: &Ainb, i: usize, on: bool) -> bool {
        a.el_name(i) == PARTS_NODE && in_bool_const(a, i, "isVisible") == Some(on)
    }

    fn shows_main(a: &Ainb, i: usize) -> bool {
        a.el_name(i) == LAYER_NODE && a.in_s32(i, "LayerTag") == Some(MAIN_LAYER) && in_bool_const(a, i, "IsVisible") == Some(true)
    }

    fn stops(a: &Ainb, i: usize, anim: &str, frame: f32) -> bool {
        let at: Option<f32> = a.find_in(i, F32, "Frame").and_then(|g| a.input(F32, g)).and_then(|x: Input| x.val.get(..4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])));
        a.el_name(i) == STOP_ANIM_NODE && a.in_str(i, "ScreenName") == Some(HUD) && a.in_str(i, "AnimationName") == Some(anim) && at == Some(frame)
    }

    fn flair_row(a: &Ainb, i: usize, mode: &str, subtitles: bool) -> Vec<bool> {
        if a.in_str(i, "AnimationName") == Some(HUD_TOGGLE_ANIM.0) {
            let shown: bool = stops(a, i, HUD_TOGGLE_ANIM.0, HUD_SHOWN_FRAME);
            assert!(shown || stops(a, i, HUD_TOGGLE_ANIM.0, HUD_HIDDEN_FRAME), "element {i}");
            return vec![shown];
        }
        if a.el_type(i) == BOOL_SELECTOR {
            let (query, yes, no): (&str, usize, usize) = choice(a, i);
            let on: bool = if source_of(a, i, BOOL, "Input") == subtitle_query(a).unwrap() { subtitles } else { query == mode };
            return flair_row(a, if on { yes } else { no }, mode, subtitles);
        }
        kids(a, i).into_iter().flat_map(|k| flair_row(a, k, mode, subtitles)).collect()
    }

    fn shape(a: &Ainb, i: usize) -> Vec<String> {
        let p: &Param = &a.params[i];
        let mut s: Vec<String> = vec![format!("type {} role {}", a.el_type(i), a.els[i][ROLE])];
        for k in 0..6 {
            for g in p.pe[k][0] as usize..(p.pe[k][0] + p.pe[k][1]) as usize {
                s.push(format!("prop {k} {}", a.prop_name(k, g).unwrap_or("?")));
            }
            for g in a.input_ids(i, k) {
                s.push(format!("in {k} {}", a.input(k, g).map(|x: Input| a.s(x.name).to_string()).unwrap_or_default()));
            }
            s.push(format!("outs {k} {}", p.ioe[k][3]));
        }
        if a.el_type(i) == BOOL_SELECTOR {
            for k in 0..p.pl.len() {
                s.extend(p.group(k).iter().map(|g| format!("plug {k} {}", a.s(g.b))));
            }
        }
        s
    }

    fn key(a: &Ainb, i: usize) -> String {
        if a.el_name(i).is_empty() {
            format!("type {}", a.el_type(i))
        } else {
            a.el_name(i).to_string()
        }
    }

    fn work(tag: &str) -> PB {
        let p: PB = std::env::temp_dir().join(format!("ootrr-quick-swap-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        p
    }

    fn put(root: &P, outs: &[Out]) {
        for o in outs {
            let p: PB = o.path.split('/').fold(root.to_path_buf(), |a, s| a.join(s));
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, &o.z).unwrap();
        }
    }

    fn graph(outs: &[Out], path: &str) -> Ainb {
        Ainb::parse(&outs.iter().find(|o| o.path == path).unwrap_or_else(|| panic!("{path} is not staged")).z).unwrap()
    }

    fn on() -> Opts {
        Opts { quick_swap_hud: true, ..Opts::default() }
    }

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
    fn real_romfs_the_wheel_and_the_ocarina_open_the_backdrop_and_no_game_graph_of_theirs_names_the_hud() {
        let Some(rf) = romfs() else {
            return;
        };
        for f in OPENERS.into_iter().chain([CLOSE, "Sequence/OcarinaPauseOff.module.ainb", "Sequence/ShortCut.module.ainb"]) {
            let a: Ainb = Ainb::parse(&rf.read(f).unwrap()).unwrap();
            if OPENERS.contains(&f) {
                let opens: usize = a.find_els(OPEN_NODE).into_iter().filter(|&i| a.in_str(i, "ScreenName") == Some(BACKDROP)).count();
                assert_eq!(opens, 1, "{f}");
            }
            assert!(!names_hud(&a), "{f} names the HUD");
            assert!(a.find_els(MASTER_NODE).is_empty() && a.find_els(PRO_NODE).is_empty(), "{f} asks for the interface mode");
        }
    }

    #[test]
    fn real_romfs_only_this_setting_writes_the_screen_table_and_the_two_pause_graphs_of_the_wheel() {
        let Some(mut rf) = romfs() else {
            return;
        };
        assert!(crate::qol::stage(&mut rf, &Opts::default(), &|_| None).unwrap().is_empty());
        let outs: Vec<Out> = crate::qol::stage(&mut rf, &on(), &|_| None).unwrap();
        assert_eq!(outs.iter().map(|o| o.path.as_str()).collect::<Vec<&str>>(), vec![TABLE, OPEN, CLOSE]);
        assert!(outs[0].new <= outs[0].old);
        let back: Byml = Byml::parse(&rf.zs.decompress(&outs[0].z).unwrap()).unwrap();
        assert!(below_hud(&back).unwrap());
        for o in &outs {
            assert!(crate::qol::files().contains(&o.path), "{} is not in the file list", o.path);
            assert!(crate::required::list(&crate::slice::data::Data::load().unwrap()).contains(&o.path), "{} is not asked of a game folder", o.path);
        }
        for o in &outs[1..] {
            assert_eq!(o.old, rf.read(&o.path).unwrap().len(), "{}", o.path);
            assert!(o.new > o.old && names_hud(&Ainb::parse(&o.z).unwrap()), "{}", o.path);
        }
        let staged: Vec<u8> = rf.zs.decompress(&outs[0].z).unwrap();
        for o in &outs {
            let again: Res<Vec<Out>> = crate::qol::stage(&mut rf, &on(), &|p: &str| (p == o.path).then(|| o.z.clone()));
            assert!(again.is_err(), "{} staged twice must be refused", o.path);
        }
        assert!(patch(&staged).is_err());
    }

    #[test]
    fn feat_real_romfs_opening_the_wheel_shows_the_hud_in_master_and_its_faded_parts_in_pro_and_nothing_new_in_normal() {
        let Some(rf) = romfs() else {
            return;
        };
        let raw: Vec<u8> = rf.read(OPEN).unwrap();
        let old: Ainb = Ainb::parse(&raw).unwrap();
        let new: Ainb = Ainb::parse(&patch_open(&raw).unwrap()).unwrap();
        let at: usize = host(&old, OPEN_NODE).unwrap();
        let before: Vec<usize> = kids(&old, at);
        let after: Vec<usize> = kids(&new, at);
        assert_eq!(after[..before.len()], before[..]);
        assert_eq!(after.len(), before.len() + 1);
        let (mode, master, lower): (&str, usize, usize) = choice(&new, after[before.len()]);
        assert_eq!(mode, MASTER_NODE);
        assert_eq!(new.el_type(master), SIMULTANEOUS);
        let steps: Vec<usize> = kids(&new, master);
        assert_eq!(steps.len(), 2);
        assert!(sets_screen(&new, steps[0], HUD, true));
        assert!(sets_parts(&new, steps[1], true));
        let (mode, pro, other): (&str, usize, usize) = choice(&new, lower);
        assert_eq!(mode, PRO_NODE);
        assert!(sets_parts(&new, pro, true));
        assert!(sets_screen(&new, other, SUBTITLE_SCREEN, false));
        assert_eq!(before.iter().filter(|&&i| sets_screen(&old, i, SUBTITLE_SCREEN, false)).count(), 1, "the Normal step must repeat a step the game takes beside it");
        assert_eq!(new.els.len(), old.els.len() + 9);
    }

    #[test]
    fn feat_real_romfs_closing_the_wheel_hides_the_hud_in_master_and_fades_its_parts_in_pro_and_nothing_new_in_normal() {
        let Some(rf) = romfs() else {
            return;
        };
        let raw: Vec<u8> = rf.read(CLOSE).unwrap();
        let old: Ainb = Ainb::parse(&raw).unwrap();
        let new: Ainb = Ainb::parse(&patch_close(&raw).unwrap()).unwrap();
        let at: usize = host(&old, CLOSE_NODE).unwrap();
        let before: Vec<usize> = kids(&old, at);
        let after: Vec<usize> = kids(&new, at);
        assert_eq!(after[..before.len()], before[..]);
        assert_eq!(after.len(), before.len() + 1);
        let (mode, master, lower): (&str, usize, usize) = choice(&new, after[before.len()]);
        assert_eq!(mode, MASTER_NODE);
        assert!(sets_screen(&new, master, HUD, false));
        let (mode, pro, other): (&str, usize, usize) = choice(&new, lower);
        assert_eq!(mode, PRO_NODE);
        assert!(sets_parts(&new, pro, false));
        assert!(shows_main(&new, other));
        let shown: Vec<usize> = (0..old.els.len()).filter(|&i| shows_main(&old, i)).collect();
        assert_eq!(shown.len(), 1, "the Normal step must repeat a step the game takes");
        let (pause_off, _): (usize, usize) = old.parent_of(shown[0]).unwrap();
        let (root, _): (usize, usize) = old.parent_of(at).unwrap();
        assert_eq!(kids(&old, root), vec![pause_off, at], "the game shows the 3D scene before the step this edit extends");
        assert_eq!(new.els.len(), old.els.len() + 7);
    }

    #[test]
    fn real_romfs_a_second_patch_and_the_wrong_graph_are_refused() {
        let Some(rf) = romfs() else {
            return;
        };
        let (open, close): (Vec<u8>, Vec<u8>) = (rf.read(OPEN).unwrap(), rf.read(CLOSE).unwrap());
        let said = |r: Res<Vec<u8>>| r.unwrap_err().to_string();
        assert!(said(patch_open(&patch_open(&open).unwrap())).contains("already names the play HUD"));
        assert!(said(patch_close(&patch_close(&close).unwrap())).contains("already names the play HUD"));
        assert!(said(patch_open(&close)).contains("expected one SeqOneShotOpenScreen of ShortCutBG_00, found 0"));
        assert!(said(patch_close(&open)).contains("expected one SeqOneShotCloseScreen of ShortCutBG_00, found 0"));
        assert!(said(flair_open(&open)).contains("expected one Master choice in the graph, found 0"));
        assert!(said(flair_close(&close)).contains("expected one Master choice in the graph, found 0"));
        assert!(said(flair_open(&patch_close(&close).unwrap())).contains("not a Simultaneous node"));
        assert!(said(flair_close(&patch_open(&open).unwrap())).contains("does not hide the play HUD"));
        assert!(said(flair_open(&flair_open(&patch_open(&open).unwrap()).unwrap())).contains("already shows the parts Flair hides"));
        assert!(said(flair_close(&flair_close(&patch_close(&close).unwrap()).unwrap())).contains("already shows the parts Flair hides"));
    }

    #[test]
    fn real_romfs_every_added_node_has_the_shape_of_one_of_the_games_own_and_the_games_nodes_keep_theirs() {
        let Some(rf) = romfs() else {
            return;
        };
        let mut known: HM<String, HS<Vec<String>>> = HM::new();
        for f in rf.list("Sequence").unwrap().into_iter().filter(|f| f.ends_with(".ainb")) {
            let a: Ainb = Ainb::parse(&rf.read(&f).unwrap()).unwrap();
            for i in 0..a.els.len() {
                known.entry(key(&a, i)).or_default().insert(shape(&a, i));
            }
        }
        let both = |f: fn(&[u8]) -> Res<Vec<u8>>, g: fn(&[u8]) -> Res<Vec<u8>>| move |raw: &[u8]| g(&f(raw)?);
        let mut seen: HS<String> = HS::new();
        for (path, node) in [(OPEN, OPEN_NODE), (CLOSE, CLOSE_NODE)] {
            let raw: Vec<u8> = rf.read(path).unwrap();
            let old: Ainb = Ainb::parse(&raw).unwrap();
            let at: usize = host(&old, node).unwrap();
            let plain: Vec<u8> = if path == OPEN { patch_open(&raw).unwrap() } else { patch_close(&raw).unwrap() };
            let flair: Vec<u8> = if path == OPEN { both(patch_open, flair_open)(&raw).unwrap() } else { both(patch_close, flair_close)(&raw).unwrap() };
            for out in [plain, flair] {
                let new: Ainb = Ainb::parse(&out).unwrap();
                assert!(audit(&new).is_empty(), "{path}");
                for i in (0..old.els.len()).filter(|&i| i != at) {
                    assert_eq!(shape(&new, i), shape(&old, i), "{path} element {i}");
                    assert_eq!(kids(&new, i), kids(&old, i), "{path} element {i}");
                }
                for i in old.els.len()..new.els.len() {
                    let k: String = key(&new, i);
                    let want: &HS<Vec<String>> = known.get(&k).unwrap_or_else(|| panic!("{path}: the game has no {k} node"));
                    assert!(want.contains(&shape(&new, i)), "{path} {k}: {:?} matches none of {want:?}", shape(&new, i));
                    seen.insert(k);
                }
            }
        }
        let mut names: Vec<String> = seen.into_iter().collect();
        names.sort();
        assert_eq!(names, [STOP_ANIM_NODE, LAYER_NODE, VISIBLE_NODE, PARTS_NODE, MASTER_NODE, PRO_NODE, "type 3", "type 7"]);
    }

    #[test]
    fn feat_real_romfs_the_flair_row_always_shows_on_the_wheel_and_follows_subtitles_when_it_closes_in_every_mode() {
        let Some(rf) = romfs() else {
            return;
        };
        let raw: Vec<u8> = rf.read(CLOSE).unwrap();
        let game_query: Option<usize> = subtitle_query(&Ainb::parse(&raw).unwrap()).unwrap();
        assert!(game_query.is_some(), "the close graph of the game asks for subtitles itself");
        let open: Ainb = Ainb::parse(&flair_open(&patch_open(&rf.read(OPEN).unwrap()).unwrap()).unwrap()).unwrap();
        let close: Ainb = Ainb::parse(&flair_close(&patch_close(&raw).unwrap()).unwrap()).unwrap();
        assert_eq!(subtitle_query(&close).unwrap(), game_query, "the edit must reuse the game's own query");
        let (opened, closed): (usize, usize) = (host(&open, OPEN_NODE).unwrap(), host(&close, CLOSE_NODE).unwrap());
        for mode in ["Normal", PRO_NODE, MASTER_NODE] {
            for subtitles in [true, false] {
                assert_eq!(flair_row(&open, opened, mode, subtitles), [true], "open, {mode}, subtitles {subtitles}");
                assert_eq!(flair_row(&close, closed, mode, subtitles), [subtitles], "close, {mode}, subtitles {subtitles}");
            }
        }
    }

    #[test]
    fn real_romfs_the_gauge_animation_drives_the_alpha_of_hearts_and_magic_and_only_flair_adds_its_own() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let es: Vec<crate::sarc::Entry> = crate::sarc::parse(&rf.read_zs(BLARC_PATH).unwrap()).unwrap();
        let copies: Vec<&[u8]> = es.iter().filter(|e| e.name == PLAYER_STATUS_BUIL).map(|e| e.data.as_slice()).collect();
        assert_eq!(copies.len(), 4);
        for d in copies {
            let panes: Vec<String> = buil::pane_names(d).unwrap();
            let mut driven: Vec<(&str, u8)> = buil::anim_targets(d, GAUGE_ANIM).unwrap().iter().map(|t| buil::pane_of_target(t).unwrap()).map(|(i, kind)| (panes[i].as_str(), kind)).collect();
            driven.sort();
            assert_eq!(driven, [("Pa_HeartGauge_00", ALPHA_TARGET), ("Pa_MpGauge_00", ALPHA_TARGET)]);
            assert!(!buil::anim_names(d).unwrap().contains(&HUD_OWN_ANIM.0.to_string()));
        }
    }

    #[test]
    fn feat_real_romfs_flair_and_this_setting_stage_together_and_master_keeps_the_flair_row_when_the_wheel_closes() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let alone: Vec<Out> = crate::qol::stage(&mut rf, &on(), &|_| None).unwrap();
        let root: PB = work("flair");
        put(&root, &alone);
        let mut hook: Vec<Out> = Vec::new();
        crate::flair::stage(&mut rf, &root, &mut hook, 1, 2, &layout::shipped().unwrap()).unwrap();
        let _ = std::fs::remove_dir_all(&root);
        crate::staging::once("hook", hook.iter().map(|o| o.path.as_str())).unwrap();
        for path in [OPEN, CLOSE] {
            let (mine, theirs): (&Out, &Out) = (alone.iter().find(|o| o.path == path).unwrap(), hook.iter().find(|o| o.path == path).unwrap());
            assert_eq!(theirs.old, mine.new, "{path}: Flair must edit the staged graph, not the game's");
            assert!(theirs.new > theirs.old, "{path}");
        }
        assert!(!hook.iter().any(|o| o.path == TABLE));
        let open: Ainb = graph(&hook, OPEN);
        let (sel, at): (usize, usize) = master_step(&open).unwrap();
        let steps: Vec<usize> = kids(&open, open.params[sel].plugs[at].a as usize);
        assert_eq!(steps.len(), 3);
        assert!(sets_screen(&open, steps[0], HUD, true) && sets_parts(&open, steps[1], true) && stops(&open, steps[2], HUD_OWN_ANIM.0, HUD_SHOWN_FRAME));
        let close: Ainb = graph(&hook, CLOSE);
        let (mode, master, lower): (&str, usize, usize) = choice(&close, master_step(&close).unwrap().0);
        assert_eq!(mode, MASTER_NODE);
        assert!(stops(&close, master, HUD_OWN_ANIM.0, HUD_HIDDEN_FRAME));
        let hides: Vec<usize> = (0..close.els.len()).filter(|&i| sets_screen(&close, i, HUD, false)).collect();
        assert_eq!(hides.len(), 1);
        assert!(close.parent_of(hides[0]).is_err(), "with Flair, Master must not hide the whole play HUD: the Flair row is part of it");
        let (mode, pro, other): (&str, usize, usize) = choice(&close, lower);
        assert_eq!(mode, PRO_NODE);
        assert!(sets_parts(&close, pro, false) && shows_main(&close, other));
        let blarc: Vec<u8> = rf.zs.decompress(&hook.iter().find(|o| o.path == BLARC_PATH).unwrap().z).unwrap();
        for e in crate::sarc::parse(&blarc).unwrap().iter().filter(|e| e.name == PLAYER_STATUS_BUIL) {
            let anims: Vec<String> = buil::anim_names(&e.data).unwrap();
            assert!(anims.contains(&HUD_OWN_ANIM.0.to_string()) && anims.contains(&GAUGE_ANIM.to_string()));
        }
        for path in crate::flair::gameover::HUD_AINBS {
            assert!(hook.iter().any(|o| o.path == path), "{path}");
            assert!(!alone.iter().any(|o| o.path == path), "{path}");
        }
        let mut twice: Vec<Out> = hook.iter().filter(|o| o.path == OPEN || o.path == CLOSE).cloned().collect();
        assert!(stage_flair(&mut rf, &mut twice, P::new(NO_WORK)).is_err(), "a second Flair pass must be refused");
    }

    #[test]
    fn real_romfs_flair_extends_graphs_staged_in_the_same_batch_and_touches_neither_without_this_setting() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let mut none: Vec<Out> = Vec::new();
        stage_flair(&mut rf, &mut none, P::new(NO_WORK)).unwrap();
        assert!(none.is_empty());
        let mut flair_only: Vec<Out> = Vec::new();
        crate::flair::gameover::stage(&mut rf, &mut flair_only, P::new(NO_WORK), &layout::shipped().unwrap()).unwrap();
        assert!(!flair_only.iter().any(|o| o.path == OPEN || o.path == CLOSE));
        let mut same: Vec<Out> = crate::qol::stage(&mut rf, &on(), &|_| None).unwrap();
        let sizes: Vec<usize> = same.iter().map(|o| o.old).collect();
        stage_flair(&mut rf, &mut same, P::new(NO_WORK)).unwrap();
        assert_eq!(same.iter().map(|o| o.path.as_str()).collect::<Vec<&str>>(), vec![TABLE, OPEN, CLOSE]);
        assert_eq!(same.iter().map(|o| o.old).collect::<Vec<usize>>(), sizes);
        let open: Ainb = graph(&same, OPEN);
        assert_eq!(open.find_els(STOP_ANIM_NODE).into_iter().filter(|&i| stops(&open, i, HUD_OWN_ANIM.0, HUD_SHOWN_FRAME)).count(), 1);
        let close: Ainb = graph(&same, CLOSE);
        assert_eq!(close.find_els(STOP_ANIM_NODE).into_iter().filter(|&i| stops(&close, i, HUD_OWN_ANIM.0, HUD_HIDDEN_FRAME)).count(), 1);
    }
}
