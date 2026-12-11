use std::fs;
use std::path::PathBuf as PB;

use crate::ainb::Plug;
use crate::ainb::{audit, Ainb};
use crate::byml::{Byml, Node};
use crate::custom_enemies::pack::{self as pk, Made};
use crate::error::{Error as E, Res};
use crate::modpack::Pack;
use crate::pickup_pack::sizes::file_size;
use crate::romfs::Romfs as Rf;
use crate::rsizetable::{self, Rst};
use crate::sarc::{self, Entry};
use crate::staging::Out;

pub const BASE: &str = "Enemy_Wallmaster";
pub const CLASS: &str = "Enemy_C_Wallmaster";
pub const KIND: &str = CLASS;
pub const WAIT: &str = "AI/Wallmaster.brain.wait.module.ainb";
pub const LAND: &str = "AI/Wallmaster.brain.landbattle.module.ainb";
pub const BRAIN: &str = "AI/Enemy_Wallmaster.brain.root.ainb";
pub const LAND_SEQ: &str = "AI/Enemy_Wallmaster_LandBattle.actionseq.root.ainb";
pub const DISAPPEAR: &str = "AI/Wallmaster.action.disappear.module.ainb";
pub const UTILITY: &str = "AI/Enemy_Wallmaster.utility.root.ainb";
const ACTIVE_KEY: &str = "IsActive";
const ROOM_CHK: &str = "EnemyCommon.SelectorCheckDungeonRoom.module";
const NOOP: &str = "ExecuteGenericSetResultNone";
const STACK: &str = "SelectorStackNode";
const ANCHOR_HOME: &str = "ExecuteSetHomePosFromRoomAnchor";
const WAIT_MOD: &str = "Wallmaster.brain.wait.module";
const SET_BRAIN: &str = "OneShotBSABrainVerbSetter";
const GRAB_CHK: &str = "QueryWallmasterGetIsTargetEnableGrab";
const MULTI_BOOL: &str = "QueryGenericMultiBool";
const FADE_OUT: &str = "OneShotStartModelAlphaFadeOut";
const DUMMY: &str = "ExecuteGenericDummyAction";
const BOOL_KIND: usize = 1;
const BOOL_SEL: u16 = 7;
const UNMAPPED_VERB: i32 = 20;
const LAND_VERB: i32 = 12;
const PERC_REF: &str = "PerceptionReceiverRef";
const RANGE: f32 = 16.0;
const TRACK_RANGE: f32 = 24.0;

pub fn base_of(g: &str) -> Option<&'static str> {
    (g == CLASS).then_some(BASE)
}

fn force_active(a: &mut Ainb, ctx: &str) -> Res<()> {
    let query: usize = a
        .find_els("QueryLogicGetBool")
        .into_iter()
        .find(|&i| a.in_str(i, "PlugName") == Some(ACTIVE_KEY))
        .ok_or_else(|| E::Msg(format!("wallmaster fix: {ctx} has no QueryLogicGetBool(IsActive)")))?;
    let sel: usize = (0..a.els.len())
        .find(|&i| a.find_in(i, 1, "Input").and_then(|g| a.input(1, g)).is_some_and(|inp| inp.src == query as i16))
        .ok_or_else(|| E::Msg(format!("wallmaster fix: {ctx} has no BoolSelector reading QueryLogicGetBool(IsActive)")))?;
    a.force_bool(sel, "Input", true)?;
    Ok(())
}

pub fn patch_wait(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    force_active(&mut a, "Wait module")?;
    let errs: Vec<String> = audit(&a);
    if !errs.is_empty() {
        return Err(E::Msg(format!("wallmaster fix: Wait module failed audit: {}", errs.join("; "))));
    }
    a.write()
}

pub fn patch_land(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    force_active(&mut a, "LandBattle module")?;
    let rooms: Vec<usize> = a.find_els(ROOM_CHK);
    if rooms.len() != 1 {
        return Err(E::Format("wallmaster fix: LandBattle module should have one SelectorCheckDungeonRoom"));
    }
    let room_el: usize = rooms[0];
    let noop_el: usize = a
        .params
        .get(room_el)
        .and_then(|p| p.group(2).iter().find(|pl| a.s(pl.b) == "IsInRoom"))
        .map(|pl| pl.a as usize)
        .ok_or(E::Format("wallmaster fix: SelectorCheckDungeonRoom has no IsInRoom plug"))?;
    if a.el_name(noop_el) != NOOP {
        return Err(E::Format("wallmaster fix: IsInRoom target is not ExecuteGenericSetResultNone"));
    }
    let stacks: Vec<usize> = a.find_els(STACK);
    let (stack_el, pos): (usize, usize) = stacks
        .into_iter()
        .find_map(|st| a.params.get(st).and_then(|p| p.group(2).iter().position(|pl| pl.a as usize == room_el)).map(|pos| (st, pos)))
        .ok_or(E::Format("wallmaster fix: SelectorStackNode does not reference SelectorCheckDungeonRoom"))?;
    let old: Plug = a.params[stack_el].remove_plug(2, pos)?;
    a.params[stack_el].add_plug(2, pos, Plug { a: noop_el as u32, b: old.b, extra: old.extra })?;
    let mut rewrote: usize = 0;
    for i in a.find_els(SET_BRAIN) {
        if a.prop_s32(i, "BrainVerb") == Some(UNMAPPED_VERB) {
            a.set_prop_s32(i, "BrainVerb", LAND_VERB)?;
            rewrote += 1;
        }
    }
    if rewrote == 0 {
        return Err(E::Format("wallmaster fix: LandBattle module lacks BrainVerb 20 setter"));
    }
    let errs: Vec<String> = audit(&a);
    if !errs.is_empty() {
        return Err(E::Msg(format!("wallmaster fix: LandBattle module failed audit: {}", errs.join("; "))));
    }
    a.write()
}

pub fn patch_brain_root(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let waits: Vec<usize> = a.find_els(WAIT_MOD);
    let [wait_el] = waits.as_slice() else {
        return Err(E::Format("wallmaster fix: brain root should have one Wallmaster.brain.wait.module"));
    };
    a.set_prop_bool(*wait_el, "IsCheckTargetBySystem", true)?;
    let errs: Vec<String> = audit(&a);
    if !errs.is_empty() {
        return Err(E::Msg(format!("wallmaster fix: brain root failed audit: {}", errs.join("; "))));
    }
    a.write()
}

pub fn patch_land_seq(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let grabs: Vec<usize> = a.find_els(GRAB_CHK);
    let [grab_el] = grabs.as_slice() else {
        return Err(E::Format("wallmaster fix: LandBattle seq should have one QueryWallmasterGetIsTargetEnableGrab"));
    };
    let grab_el: usize = *grab_el;
    let multi_el: usize = a
        .find_els(MULTI_BOOL)
        .into_iter()
        .find(|&i| a.params[i].group(0).iter().any(|pl| pl.a as usize == grab_el))
        .ok_or(E::Format("wallmaster fix: LandBattle seq lacks QueryGenericMultiBool reading grab check"))?;
    let sel_el: usize = (0..a.els.len())
        .find(|&i| a.el_type(i) == BOOL_SEL && a.find_in(i, BOOL_KIND, "Input").and_then(|g| a.input(BOOL_KIND, g)).is_some_and(|inp| inp.src == multi_el as i16))
        .ok_or(E::Format("wallmaster fix: LandBattle seq lacks BoolSelector reading multi bool"))?;
    a.force_bool(sel_el, "Input", false)?;
    a.link_bool(sel_el, "Input", grab_el as i16, 0)?;
    let errs: Vec<String> = audit(&a);
    if !errs.is_empty() {
        return Err(E::Msg(format!("wallmaster fix: LandBattle seq failed audit: {}", errs.join("; "))));
    }
    let out: Vec<u8> = a.write()?;
    let back: Ainb = Ainb::parse(&out)?;
    if back.write()? != out || back.params != a.params || back.ins != a.ins {
        return Err(E::Format("wallmaster fix: LandBattle seq does not read back"));
    }
    Ok(out)
}

pub fn patch_disappear(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let sel_el: usize = (0..a.els.len())
        .find(|&i| {
            if a.el_type(i) != BOOL_SEL {
                return false;
            }
            let tr: Option<usize> = a.params[i].group(2).iter().find(|pl| a.s(pl.b) == "True").map(|pl| pl.a as usize);
            let fl: Option<usize> = a.params[i].group(2).iter().find(|pl| a.s(pl.b) == "False").map(|pl| pl.a as usize);
            let has_fade: bool = tr.is_some_and(|t| a.el_type(t) == 3 && a.params[t].group(2).iter().any(|pl| a.el_name(pl.a as usize) == FADE_OUT));
            let has_dummy: bool = fl.is_some_and(|f| a.el_name(f) == DUMMY);
            has_fade && has_dummy
        })
        .ok_or(E::Format("wallmaster fix: disappear module lacks fade-out BoolSelector"))?;
    a.force_bool(sel_el, "Input", true)?;
    let errs: Vec<String> = audit(&a);
    if !errs.is_empty() {
        return Err(E::Msg(format!("wallmaster fix: disappear module failed audit: {}", errs.join("; "))));
    }
    let out: Vec<u8> = a.write()?;
    let back: Ainb = Ainb::parse(&out)?;
    if back.write()? != out || back.params != a.params || back.ins != a.ins {
        return Err(E::Format("wallmaster fix: disappear module does not read back"));
    }
    Ok(out)
}

pub fn patch_utility(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let anchors: Vec<usize> = a.find_els(ANCHOR_HOME);
    if anchors.len() != 1 {
        return Err(E::Format("wallmaster fix: utility root should have one ExecuteSetHomePosFromRoomAnchor"));
    }
    let anchor_el: usize = anchors[0];
    let (sim_el, pos): (usize, usize) = (0..a.els.len())
        .filter(|&i| a.el_type(i) == 3)
        .find_map(|i| a.params.get(i).and_then(|p| p.group(2).iter().position(|pl| pl.a as usize == anchor_el)).map(|pos| (i, pos)))
        .ok_or(E::Format("wallmaster fix: utility Simultaneous does not call ExecuteSetHomePosFromRoomAnchor"))?;
    a.params[sim_el].remove_plug(2, pos)?;
    let errs: Vec<String> = audit(&a);
    if !errs.is_empty() {
        return Err(E::Msg(format!("wallmaster fix: utility root failed audit: {}", errs.join("; "))));
    }
    a.write()
}

pub fn patch_perc(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    for k in ["DisableIfInsideEnemyForbidArea", "NoReceiveEmitInEnemyForbidArea"] {
        if y.root.get(k).is_none() {
            return Err(E::Msg(format!("wallmaster fix: perception file has no {k}")));
        }
        y.root.set(k, Node::Bool(false));
    }
    let int: &mut Node = y.root.get_mut("IntuitionParam").ok_or(E::Format("wallmaster fix: perception file has no IntuitionParam"))?;
    if int.get("Range").is_none() || int.get("TrackRange").is_none() {
        return Err(E::Format("wallmaster fix: IntuitionParam missing Range or TrackRange"));
    }
    int.set("Range", Node::F32(RANGE));
    int.set("TrackRange", Node::F32(TRACK_RANGE));
    y.write()
}

pub fn build(base: &[Entry], from: &str, class: &str) -> Res<Vec<Entry>> {
    if base.iter().any(|e| e.name.contains(class)) {
        return Err(E::Msg(format!("wallmaster copy: the {from} pack already holds files named {class}")));
    }
    let mut out: Vec<Entry> = base.to_vec();
    let w: &mut Entry = out.iter_mut().find(|e| e.name == WAIT).ok_or(E::Format("wallmaster fix: pack has no Wait module"))?;
    w.data = patch_wait(&w.data)?;
    let l: &mut Entry = out.iter_mut().find(|e| e.name == LAND).ok_or(E::Format("wallmaster fix: pack has no LandBattle module"))?;
    l.data = patch_land(&l.data)?;
    let br: &mut Entry = out.iter_mut().find(|e| e.name == BRAIN).ok_or(E::Format("wallmaster fix: pack has no brain root"))?;
    br.data = patch_brain_root(&br.data)?;
    let ls: &mut Entry = out.iter_mut().find(|e| e.name == LAND_SEQ).ok_or(E::Format("wallmaster fix: pack has no LandBattle seq"))?;
    ls.data = patch_land_seq(&ls.data)?;
    let ds: &mut Entry = out.iter_mut().find(|e| e.name == DISAPPEAR).ok_or(E::Format("wallmaster fix: pack has no disappear module"))?;
    ds.data = patch_disappear(&ds.data)?;
    let u: &mut Entry = out.iter_mut().find(|e| e.name == UTILITY).ok_or(E::Format("wallmaster fix: pack has no utility root"))?;
    u.data = patch_utility(&u.data)?;
    let src_perc: String = pk::perception_file(from);
    let dst_perc: String = pk::perception_file(class);
    let p_raw: &[u8] = &base.iter().find(|e| e.name == src_perc).ok_or(E::Format("wallmaster fix: pack has no PerceptionReceiverParam"))?.data;
    out.push(Entry { name: dst_perc.clone(), data: patch_perc(p_raw)? });
    out.push(Entry { name: pk::actor_file(class), data: pk::actor_param_with(from, &[(PERC_REF, format!("?{dst_perc}"))])? });
    Ok(out)
}

pub fn placed(rf: &mut Rf, outs: &[Out]) -> Res<Vec<&'static str>> {
    pk::placed_of(rf, outs, &[CLASS])
}

pub fn stage(rf: &mut Rf, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst) -> Res<Made> {
    let mut m: Made = pk::stage_with(rf, have, rst, &[CLASS], base_of, build)?;
    let bz: Vec<u8> = match have(&pk::pack_of(BASE)) {
        Some(z) => z,
        None => rf.read(&pk::pack_of(BASE))?,
    };
    let braw: Vec<u8> = rf.zs.decompress(&bz)?;
    let base: Vec<Entry> = sarc::parse(&braw)?;
    let near: Vec<(String, usize)> = base.iter().map(|e| (e.name.clone(), e.data.len())).collect();
    let dst_perc: String = pk::perception_file(CLASS);
    let out_pack: &Out = m.outs.iter().find(|o| o.path == pk::pack_of(CLASS)).ok_or(E::Format("wallmaster fix: missing staged pack"))?;
    let raw: Vec<u8> = rf.zs.decompress(&out_pack.z)?;
    let es: Vec<Entry> = sarc::parse(&raw)?;
    let p_len: usize = es.iter().find(|e| e.name == dst_perc).ok_or(E::Format("wallmaster fix: staged pack has no perception file"))?.data.len();
    m.sizes.push((dst_perc.clone(), file_size(rst, &near, &dst_perc, p_len)?));
    Ok(m)
}

pub fn write(rf: &mut Rf, pack: &Pack, rst: &mut Option<Rst>, classes: &[&str]) -> Res<usize> {
    if classes.is_empty() {
        return Ok(0);
    }
    if !classes.iter().all(|&c| c == CLASS) {
        return Err(E::Msg(format!("wallmaster fix: unknown class in {classes:?}")));
    }
    let root: PB = pack.work.join("romfs");
    if rst.is_none() {
        *rst = Some(rsizetable::load(rf)?);
    }
    let t: &mut Rst = rst.as_mut().ok_or(E::Format("custom enemy: no size table"))?;
    let have = |p: &str| -> Option<Vec<u8>> { fs::read(p.split('/').fold(root.clone(), |a, s| a.join(s))).ok() };
    let m: Made = stage(rf, &have, t)?;
    for o in &m.outs {
        pack.write_romfs(&o.path, &o.z)?;
    }
    pk::sized(rf, t, &m)?;
    Ok(m.outs.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> Option<Rf> {
        let p: PB = PB::from(std::env::var_os("OOTRR_ROMFS")?);
        Rf::open(&p).ok()
    }

    fn assert_active_forced(a: &Ainb) {
        assert!(audit(a).is_empty(), "{:?}", audit(a));
        let query: usize = a.find_els("QueryLogicGetBool").into_iter().find(|&i| a.in_str(i, "PlugName") == Some(ACTIVE_KEY)).unwrap();
        let sel: usize = (0..a.els.len()).find(|&i| a.find_in(i, 1, "Input").and_then(|g| a.input(1, g)).is_some_and(|inp| inp.src < 0 && inp.val == &[1, 0, 0, 0]) && a.el_type(i) == 7).unwrap();
        assert_ne!(sel, query);
    }

    #[test]
    fn wallmaster_patches_wait_landbattle_utility_and_perception_and_passes_audit() {
        let Some(mut rf) = game() else {
            return;
        };
        let rst: Rst = rsizetable::load(&mut rf).unwrap();
        let m1: Made = stage(&mut rf, &|_| None, &rst).unwrap();
        let m2: Made = stage(&mut rf, &|_| None, &rst).unwrap();
        let p1: &Out = m1.outs.iter().find(|o| o.path == pk::pack_of(CLASS)).unwrap();
        let p2: &Out = m2.outs.iter().find(|o| o.path == pk::pack_of(CLASS)).unwrap();
        assert_eq!(p1.z, p2.z);

        let raw: Vec<u8> = rf.zs.decompress(&p1.z).unwrap();
        let es: Vec<Entry> = sarc::parse(&raw).unwrap();
        let act: Byml = Byml::parse(&es.iter().find(|x| x.name == pk::actor_file(CLASS)).unwrap().data).unwrap();
        assert_eq!(act.root.get("Components").and_then(|c| c.get(PERC_REF)).and_then(Node::as_str), Some(format!("?{}", pk::perception_file(CLASS)).as_str()));

        let wait: Ainb = Ainb::parse(&es.iter().find(|x| x.name == WAIT).unwrap().data).unwrap();
        assert_active_forced(&wait);

        let land: Ainb = Ainb::parse(&es.iter().find(|x| x.name == LAND).unwrap().data).unwrap();
        assert_active_forced(&land);
        let room_el: usize = land.find_els(ROOM_CHK)[0];
        let stack_el: usize = land.find_els(STACK)[0];
        assert!(!land.params[stack_el].group(2).iter().any(|pl| pl.a as usize == room_el));
        for i in land.find_els(SET_BRAIN) {
            assert_ne!(land.prop_s32(i, "BrainVerb"), Some(UNMAPPED_VERB));
        }

        let br: Ainb = Ainb::parse(&es.iter().find(|x| x.name == BRAIN).unwrap().data).unwrap();
        assert!(audit(&br).is_empty(), "{:?}", audit(&br));
        let bw: usize = br.find_els(WAIT_MOD)[0];
        assert_eq!(br.prop_bool(bw, "IsCheckTargetBySystem"), Some(true));

        let ls: Ainb = Ainb::parse(&es.iter().find(|x| x.name == LAND_SEQ).unwrap().data).unwrap();
        assert!(audit(&ls).is_empty(), "{:?}", audit(&ls));
        let grab_el: i16 = ls.find_els(GRAB_CHK)[0] as i16;
        assert!((0..ls.els.len()).any(|i| ls.el_type(i) == BOOL_SEL && ls.find_in(i, BOOL_KIND, "Input").and_then(|g| ls.input(BOOL_KIND, g)).is_some_and(|inp| inp.src == grab_el)));

        let ds: Ainb = Ainb::parse(&es.iter().find(|x| x.name == DISAPPEAR).unwrap().data).unwrap();
        assert!(audit(&ds).is_empty(), "{:?}", audit(&ds));
        assert!((0..ds.els.len()).any(|i| {
            ds.el_type(i) == BOOL_SEL
                && ds.find_in(i, BOOL_KIND, "Input").and_then(|g| ds.input(BOOL_KIND, g)).is_some_and(|inp| inp.src < 0 && inp.val == &[1, 0, 0, 0])
                && ds.params[i].group(2).iter().any(|pl| ds.s(pl.b) == "True" && ds.params[pl.a as usize].group(2).iter().any(|q| ds.el_name(q.a as usize) == FADE_OUT))
        }));

        let util: Ainb = Ainb::parse(&es.iter().find(|x| x.name == UTILITY).unwrap().data).unwrap();
        assert!(audit(&util).is_empty(), "{:?}", audit(&util));
        let anchor_el: usize = util.find_els(ANCHOR_HOME)[0];
        assert!(!(0..util.els.len()).filter(|&i| util.el_type(i) == 3).any(|i| util.params.get(i).is_some_and(|p| p.group(2).iter().any(|pl| pl.a as usize == anchor_el))));

        let perc: Byml = Byml::parse(&es.iter().find(|x| x.name == pk::perception_file(CLASS)).unwrap().data).unwrap();
        assert_eq!(perc.root.get("DisableIfInsideEnemyForbidArea"), Some(&Node::Bool(false)));
        assert_eq!(perc.root.get("NoReceiveEmitInEnemyForbidArea"), Some(&Node::Bool(false)));
        let int: &Node = perc.root.get("IntuitionParam").unwrap();
        assert_eq!(int.get("Range"), Some(&Node::F32(RANGE)));
        assert_eq!(int.get("TrackRange"), Some(&Node::F32(TRACK_RANGE)));

        assert!(m1.sizes.iter().any(|(k, _)| k == &pk::actor_file(CLASS)));
        assert!(m1.sizes.iter().any(|(k, _)| k == &pk::perception_file(CLASS)));
        assert!(m1.sizes.iter().any(|(k, _)| k == &pk::pack_of(CLASS)));
    }
}
