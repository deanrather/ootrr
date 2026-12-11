use std::fs;
use std::path::PathBuf as PB;

use super::floormaster_mini::{retitle, stem};
use super::leevers::GLOBAL;
use super::poe::patch_utility_anchor;
use crate::ainb::{audit, Ainb};
use crate::byml::{Byml as By, Node as Nd};
pub use crate::custom_enemies::pack::{self as pk, actor_file, actor_param_with, pack_of, placed_of, Made};
use crate::error::{Error as E, Res};
use crate::flow_locations::dict_id;
use crate::modpack::Pack;
use crate::pickup_pack::rows::{ACTOR_INFO, GAME_ACTOR_INFO};
use crate::pickup_pack::sizes::{file_size, pack_size};
use crate::pickup_pack::tag::{Table, TAG};
use crate::pickup_pack::PACK_DICT;
use crate::romfs::Romfs as Rf;
use crate::rsizetable::{self, Rst};
use crate::sarc::{self, Entry};
use crate::staging::Out;
use crate::zs;

pub const BOOL: usize = 1;
pub const SMALL: &str = "Enemy_Stalchild";
pub const BIG: &str = "Enemy_Stalchild_Big";
pub const SMALL_CLONE: &str = "Enemy_C_Stalchild";
pub const BIG_CLONE: &str = "Enemy_C_StalchildBig";
pub const PAIRS: [(&str, &str); 2] = [(SMALL, SMALL_CLONE), (BIG, BIG_CLONE)];
pub const GRAPH: &str = "AI/Enemy_Stalchild_LandBattle.actionseq.root.ainb";
pub const BIG_GRAPH: &str = "AI/Enemy_Stalchild_Big_LandBattle.actionseq.root.ainb";
pub const SRC_UTIL: &str = "AI/Enemy_Stalchild.utility.root.ainb";
pub const SRC_PERC: &str = "Component/PerceptionReceiverParam/Enemy_Stalchild.game__component__PerceptionReceiverParam.bgyml";
pub const STAL_COMMON: &str = "GameParameter/EnemyCommonParam/Enemy_Stalchild.game__enemy__EnemyCommonParam.bgyml";
pub const STAL_PARAM: &str = "GameParameter/StalchildParam/Enemy_Stalchild.game__enemy__StalchildParam.bgyml";
pub const TIME_QUERY: &str = "QueryIsCurrentTimeInSpecifiedTimeRange";
pub const INVOKE: &str = "ExecuteBSAInvokeActionVerbWithArgs";
pub const VERB: &str = "ActionVerb";
pub const DISAPPEAR_VERB: i32 = 96;
pub const WAIT_VERB: i32 = 40;
const PERC_REF: &str = "PerceptionReceiverRef";
const BSA_REF: &str = "BSARef";
const USE_SIGHT: &str = "UseSight";
const USE_INTUITION: &str = "UseIntuition";
const SIGHT_PARAM: &str = "SightParam";
const DISCOVER_ANGLE: &str = "DiscoverAngle";
const INTUITION_PARAM: &str = "IntuitionParam";
const RANGE_KEY: &str = "Range";
const TRACK_RANGE_KEY: &str = "TrackRange";
const FULL_ANGLE: f32 = 180.0;
const VERT_CLOSE_MIN: f32 = -10.0;
const VERT_MIN: f32 = -20.0;
const INTUITION_RANGE: f32 = 8.0;
const INTUITION_TRACK: f32 = 12.0;
const BOOL_SEL: u16 = 7;
const SEQ: u16 = 2;

pub fn base_of(g: &str) -> Option<&'static str> {
    PAIRS.iter().find(|p| p.1 == g).map(|p| p.0)
}

pub fn placed(rf: &mut Rf, outs: &[Out]) -> Res<Vec<&'static str>> {
    placed_of(rf, outs, &PAIRS.map(|p| p.1))
}

fn util_file(class: &str) -> String {
    format!("AI/{class}.utility.root.ainb")
}

fn bsa_file(name: &str) -> String {
    format!("Component/BSAParam/{name}.game__component__BSAParam.bgyml")
}

fn set_int(root: &mut Nd, key: &str, val: i32) {
    let v: Nd = match root.get(key) {
        Some(Nd::U32(_)) => Nd::U32(val as u32),
        _ => Nd::I32(val),
    };
    root.set(key, v);
}

fn patch_perc(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    if y.root.get(USE_SIGHT) != Some(&Nd::Bool(false)) {
        return Err(E::Format("stalchild: perception UseSight is not false, the game files differ"));
    }
    y.root.set(USE_SIGHT, Nd::Bool(true));
    y.root.set(USE_INTUITION, Nd::Bool(true));
    y.root.set("DisableIfInsideEnemyForbidArea", Nd::Bool(false));
    y.root.set("NoReceiveEmitInEnemyForbidArea", Nd::Bool(false));
    y.root.set("IsForceSystemRange", Nd::Bool(true));
    let Nd::Map(root) = &mut y.root else {
        return Err(E::Format("stalchild: perception root is not a map"));
    };
    let sight: &mut Nd = root.iter_mut().find(|e| e.0 == SIGHT_PARAM).map(|e| &mut e.1).ok_or(E::Format("stalchild: perception has no SightParam"))?;
    sight.set(DISCOVER_ANGLE, Nd::F32(FULL_ANGLE));
    sight.set("DiscoverVerticalCloseRangeMin", Nd::F32(VERT_CLOSE_MIN));
    sight.set("DiscoverVerticalRangeMin", Nd::F32(VERT_MIN));
    let intui: &mut Nd = root.iter_mut().find(|e| e.0 == INTUITION_PARAM).map(|e| &mut e.1).ok_or(E::Format("stalchild: perception has no IntuitionParam"))?;
    intui.set(RANGE_KEY, Nd::F32(INTUITION_RANGE));
    intui.set(TRACK_RANGE_KEY, Nd::F32(INTUITION_TRACK));
    let out: Vec<u8> = y.write()?;
    if By::parse(&out)?.root != y.root {
        return Err(E::Format("stalchild: perception file does not read back"));
    }
    Ok(out)
}

fn patch_common(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    y.root.set("IsEnableOutRoomHomePos", Nd::Bool(true));
    y.write()
}

fn patch_stal_param(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    set_int(&mut y.root, "CreateStartTime", 0);
    set_int(&mut y.root, "CreateEndTime", 24);
    y.write()
}

fn patch_bsa(raw: &[u8], util_path: &str) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    y.root.set("UtilityAinPath", Nd::Str(format!("Work/AI/Root/{}.ain", stem(util_path))));
    y.write()
}

fn patch_utility(raw: &[u8], util_new: &str) -> Res<Vec<u8>> {
    let cleaned: Vec<u8> = patch_utility_anchor(raw, SRC_UTIL)?.0;
    let mut a: Ainb = Ainb::parse(&cleaned)?;
    retitle(&mut a, stem(util_new));
    let bad: Vec<String> = audit(&a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("stalchild: {util_new}: {}", bad.join("; "))));
    }
    let out: Vec<u8> = a.write()?;
    let back: Ainb = Ainb::parse(&out)?;
    if back.write()? != out || back.params != a.params || back.ins != a.ins {
        return Err(E::Msg(format!("stalchild: {util_new} does not read back")));
    }
    Ok(out)
}

pub fn anytime(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let queries: Vec<usize> = a.find_els(TIME_QUERY);
    if queries.len() != 1 {
        return Err(E::Format("stalchild: the graph does not have exactly one time-range test"));
    }
    let q: i16 = queries[0] as i16;
    let mut cut: Vec<(usize, String)> = Vec::new();
    for i in 0..a.els.len() {
        for g in a.input_ids(i, BOOL) {
            let Some(x) = a.input(BOOL, g) else {
                continue;
            };
            if x.src == q {
                cut.push((i, a.s(x.name).to_string()));
            }
        }
    }
    for (i, name) in &cut {
        a.force_bool(*i, name, true)?;
    }
    let mut disappear_els: Vec<usize> = Vec::new();
    for i in a.find_els(INVOKE) {
        if a.in_s32(i, VERB) == Some(DISAPPEAR_VERB) {
            a.force_s32(i, VERB, WAIT_VERB)?;
            disappear_els.push(i);
        }
    }
    if disappear_els.is_empty() {
        return Err(E::Format("stalchild: no Disappear action verb found to rewrite"));
    }
    let dive_sel: Option<usize> = (0..a.els.len()).find(|&i| {
        if a.el_type(i) != BOOL_SEL {
            return false;
        }
        let fl: Option<usize> = a.params[i].group(2).iter().find(|pl| a.s(pl.b) == "False").map(|pl| pl.a as usize);
        let tr: Option<usize> = a.params[i].group(2).iter().find(|pl| a.s(pl.b) == "True").map(|pl| pl.a as usize);
        let fl_hits: bool = fl.is_some_and(|x| disappear_els.contains(&x));
        let tr_hits: bool = tr.is_some_and(|x| a.el_type(x) == SEQ && a.params[x].group(2).iter().any(|pl| disappear_els.contains(&(pl.a as usize))));
        fl_hits && tr_hits
    });
    if let Some(sel95) = dive_sel {
        let sel94: usize = (0..a.els.len())
            .find(|&i| a.el_type(i) == BOOL_SEL && a.params[i].group(2).iter().any(|pl| a.s(pl.b) == "False" && pl.a as usize == sel95))
            .ok_or(E::Format("stalchild: missing ForbidStalchildDivingArea BoolSelector"))?;
        let sel36: usize = a.params[sel94]
            .group(2)
            .iter()
            .find(|pl| a.s(pl.b) == "True")
            .map(|pl| pl.a as usize)
            .ok_or(E::Format("stalchild: ForbidStalchildDivingArea BoolSelector has no True plug"))?;
        let combat_el: u32 = a.params[sel36]
            .group(2)
            .iter()
            .find(|pl| a.s(pl.b) == "False")
            .map(|pl| pl.a)
            .ok_or(E::Format("stalchild: combat BoolSelector has no False plug"))?;
        a.force_bool(sel94, "Input", true)?;
        a.force_bool(sel95, "Input", true)?;
        let s: usize = a.params[sel95].pl[2][1] as usize;
        let n: usize = a.params[sel95].pl[2][0] as usize;
        for pl in &mut a.params[sel95].plugs[s..s + n] {
            pl.a = combat_el;
        }
    }
    let bad: Vec<String> = audit(&a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("stalchild: {}", bad.join("; "))));
    }
    let out: Vec<u8> = a.write()?;
    let back: Ainb = Ainb::parse(&out)?;
    if back.write()? != out || back.params != a.params || back.ins != a.ins {
        return Err(E::Format("stalchild: the written graph does not read back"));
    }
    Ok(out)
}

pub fn build_with_global(base: &[Entry], global: &[Entry], from: &str, class: &str) -> Res<Vec<Entry>> {
    if base.iter().any(|e| e.name.contains(class)) {
        return Err(E::Msg(format!("stalchild: the {from} pack already holds files named {class}")));
    }
    let need: &str = if from == BIG { BIG_GRAPH } else { GRAPH };
    if !base.iter().any(|e| e.name == need) {
        return Err(E::Msg(format!("stalchild: the {from} pack has no {need}, the game files differ")));
    }
    let mut out: Vec<Entry> = base.to_vec();
    for g in [GRAPH, BIG_GRAPH] {
        if let Some(e) = out.iter_mut().find(|e| e.name == g) {
            e.data = anytime(&e.data)?;
        }
    }
    let cm: &mut Entry = out.iter_mut().find(|e| e.name == STAL_COMMON).ok_or(E::Format("stalchild: pack has no EnemyCommonParam"))?;
    cm.data = patch_common(&cm.data)?;
    let pm: &mut Entry = out.iter_mut().find(|e| e.name == STAL_PARAM).ok_or(E::Format("stalchild: pack has no StalchildParam"))?;
    pm.data = patch_stal_param(&pm.data)?;
    let su: &Entry = global.iter().find(|e| e.name == SRC_UTIL).ok_or(E::Format("stalchild: AI.Global has no Enemy_Stalchild utility"))?;
    let dst_util: String = util_file(class);
    out.push(Entry { name: dst_util.clone(), data: patch_utility(&su.data, &dst_util)? });
    let src_bsa: String = bsa_file(from);
    let sb: &Entry = base.iter().find(|e| e.name == src_bsa).ok_or_else(|| E::Msg(format!("stalchild: pack has no {src_bsa}")))?;
    let dst_bsa: String = bsa_file(class);
    out.push(Entry { name: dst_bsa.clone(), data: patch_bsa(&sb.data, &dst_util)? });
    let sp: &Entry = base.iter().find(|e| e.name == SRC_PERC).ok_or(E::Format("stalchild: pack has no perception file"))?;
    let dst_perc: String = pk::perception_file(class);
    out.push(Entry { name: dst_perc.clone(), data: patch_perc(&sp.data)? });
    out.push(Entry {
        name: actor_file(class),
        data: actor_param_with(from, &[(PERC_REF, format!("?{dst_perc}")), (BSA_REF, format!("?{dst_bsa}"))])?,
    });
    Ok(out)
}

pub fn stage(rf: &mut Rf, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst, classes: &[&str]) -> Res<Made> {
    let mut m: Made = Made::default();
    if classes.is_empty() {
        return Ok(m);
    }
    let global: Vec<Entry> = sarc::parse(&rf.read_zs(GLOBAL)?)?;
    let (iraw, iid): (Vec<u8>, u32) = pk::current(rf, have, ACTOR_INFO)?;
    let (graw, gid): (Vec<u8>, u32) = pk::current(rf, have, GAME_ACTOR_INFO)?;
    let (traw, tid): (Vec<u8>, u32) = pk::current(rf, have, TAG)?;
    let mut info: By = By::parse(&iraw)?;
    let mut game: By = By::parse(&graw)?;
    let mut tag: Table = Table::parse(&traw)?;
    for class in classes {
        let from: &str = base_of(class).ok_or_else(|| E::Msg(format!("stalchild: {class} is not one of the clones")))?;
        if rf.has(&pack_of(class))? {
            return Err(E::Msg(format!("stalchild: the game already ships {class}")));
        }
        let bz: Vec<u8> = match have(&pack_of(from)) {
            Some(z) => z,
            None => rf.read(&pack_of(from))?,
        };
        let braw: Vec<u8> = rf.zs.decompress(&bz)?;
        let base: Vec<Entry> = sarc::parse(&braw)?;
        let pid: u32 = dict_id(&bz).unwrap_or(PACK_DICT);
        let near: Vec<(String, usize)> = base.iter().chain(global.iter()).map(|e| (e.name.clone(), e.data.len())).collect();
        let es: Vec<Entry> = build_with_global(&base, &global, from, class)?;
        let raw: Vec<u8> = sarc::write(&es)?;
        for p in [actor_file(class), pk::perception_file(class), bsa_file(class), util_file(class)] {
            let len: usize = sarc::get(&es, &p).ok_or_else(|| E::Msg(format!("stalchild: missing {p}")))?.data.len();
            m.sizes.push((p.clone(), file_size(rst, &near, &p, len)?));
        }
        for e in es.iter().filter(|e| rst.get(&e.name).is_some()) {
            let was: usize = base.iter().chain(global.iter()).find(|b| b.name == e.name).map(|b| b.data.len()).unwrap_or(e.data.len());
            if e.data.len() > was {
                m.grown.push((e.name.clone(), was, e.data.len()));
            }
        }
        m.sizes.push((pack_of(class), pack_size(raw.len())?));
        m.outs.push(Out { path: pack_of(class), z: zs::compress_raw(&raw, Some(pid))?, old: 0, new: raw.len() });
        pk::rows(&mut info, &mut game, from, class, braw.len(), raw.len())?;
        pk::tags(&mut tag, from, class)?;
    }
    for (p, y, old, id) in [(ACTOR_INFO, &info, iraw.len(), iid), (GAME_ACTOR_INFO, &game, graw.len(), gid)] {
        let out: Vec<u8> = y.write()?;
        m.outs.push(Out { path: p.to_string(), z: zs::compress_raw(&out, Some(id))?, old, new: out.len() });
    }
    let tout: Vec<u8> = tag.write()?;
    m.outs.push(Out { path: TAG.to_string(), z: zs::compress_raw(&tout, Some(tid))?, old: traw.len(), new: tout.len() });
    Ok(m)
}

pub fn write(rf: &mut Rf, pk_out: &Pack, rst: &mut Option<Rst>, classes: &[&str]) -> Res<usize> {
    if classes.is_empty() {
        return Ok(0);
    }
    let root: PB = pk_out.work.join("romfs");
    if rst.is_none() {
        *rst = Some(rsizetable::load(rf)?);
    }
    let t: &mut Rst = rst.as_mut().ok_or(E::Format("stalchild: no size table"))?;
    let have = |p: &str| -> Option<Vec<u8>> { fs::read(p.split('/').fold(root.clone(), |a, s| a.join(s))).ok() };
    let m: Made = stage(rf, &have, t, classes)?;
    for o in &m.outs {
        pk_out.write_romfs(&o.path, &o.z)?;
    }
    pk::sized(rf, t, &m)?;
    Ok(m.outs.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sarc;

    #[test]
    fn both_stalchild_packs_patch_cleanly_for_daytime_and_no_disappear() {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            return;
        };
        let mut rf: Rf = Rf::open(std::path::Path::new(&root)).unwrap();
        let rst: Rst = rsizetable::load(&mut rf).unwrap();
        let m: Made = stage(&mut rf, &|_| None, &rst, &[SMALL_CLONE, BIG_CLONE]).unwrap();
        for (base, clone) in PAIRS {
            let need: &str = if base == BIG { BIG_GRAPH } else { GRAPH };
            let out: &Out = m.outs.iter().find(|o| o.path == pack_of(clone)).unwrap();
            let raw: Vec<u8> = rf.zs.decompress(&out.z).unwrap();
            let made: Vec<Entry> = sarc::parse(&raw).unwrap();
            for p in [GRAPH, BIG_GRAPH] {
                let Some(g) = made.iter().find(|e| e.name == p) else {
                    assert_ne!(p, need, "{clone}");
                    continue;
                };
                let a: Ainb = Ainb::parse(&g.data).unwrap();
                assert!(audit(&a).is_empty(), "{clone} {p}");
                for i in a.find_els(INVOKE) {
                    assert_ne!(a.in_s32(i, VERB), Some(DISAPPEAR_VERB), "{clone} {p} node {i}");
                }
            }
            let perc: &Entry = made.iter().find(|e| e.name == pk::perception_file(clone)).unwrap();
            let py: By = By::parse(&perc.data).unwrap();
            assert_eq!(py.root.get(USE_SIGHT), Some(&Nd::Bool(true)));
            assert_eq!(py.root.get(USE_INTUITION), Some(&Nd::Bool(true)));
            assert_eq!(py.root.get("DisableIfInsideEnemyForbidArea"), Some(&Nd::Bool(false)));
            assert_eq!(py.root.get("NoReceiveEmitInEnemyForbidArea"), Some(&Nd::Bool(false)));
            assert_eq!(py.root.get("IsForceSystemRange"), Some(&Nd::Bool(true)));
            assert_eq!(py.root.get(SIGHT_PARAM).and_then(|s| s.get(DISCOVER_ANGLE)), Some(&Nd::F32(FULL_ANGLE)));
            assert_eq!(py.root.get(SIGHT_PARAM).and_then(|s| s.get("DiscoverVerticalCloseRangeMin")), Some(&Nd::F32(VERT_CLOSE_MIN)));
            assert_eq!(py.root.get(SIGHT_PARAM).and_then(|s| s.get("DiscoverVerticalRangeMin")), Some(&Nd::F32(VERT_MIN)));
            assert_eq!(py.root.get(INTUITION_PARAM).and_then(|s| s.get(RANGE_KEY)), Some(&Nd::F32(INTUITION_RANGE)));
            assert_eq!(py.root.get(INTUITION_PARAM).and_then(|s| s.get(TRACK_RANGE_KEY)), Some(&Nd::F32(INTUITION_TRACK)));
            let com: By = By::parse(&made.iter().find(|e| e.name == STAL_COMMON).unwrap().data).unwrap();
            assert_eq!(com.root.get("IsEnableOutRoomHomePos"), Some(&Nd::Bool(true)));
            let sp: By = By::parse(&made.iter().find(|e| e.name == STAL_PARAM).unwrap().data).unwrap();
            assert!(matches!(sp.root.get("CreateStartTime"), Some(Nd::I32(0) | Nd::U32(0))));
            assert!(matches!(sp.root.get("CreateEndTime"), Some(Nd::I32(24) | Nd::U32(24))));
            let util: Ainb = Ainb::parse(&made.iter().find(|e| e.name == util_file(clone)).unwrap().data).unwrap();
            assert!(audit(&util).is_empty(), "{clone} util");
            let anch: usize = util.find_els("ExecuteSetHomePosFromRoomAnchor")[0];
            assert!(!(0..util.els.len()).filter(|&i| util.el_type(i) == 3).any(|i| util.params.get(i).is_some_and(|p| p.group(2).iter().any(|pl| pl.a as usize == anch))));
            let bsa: By = By::parse(&made.iter().find(|e| e.name == bsa_file(clone)).unwrap().data).unwrap();
            assert_eq!(bsa.root.get("UtilityAinPath"), Some(&Nd::Str(format!("Work/AI/Root/{clone}.utility.root.ain"))));
            for k in [pk::perception_file(clone), bsa_file(clone), util_file(clone)] {
                assert!(m.sizes.iter().any(|(s, _)| s == &k), "{clone} missing size {k}");
            }
        }
    }
}
