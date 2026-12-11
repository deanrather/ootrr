use std::fs;
use std::path::PathBuf as PB;

use super::floormaster_mini::{retitle, stem};
use super::leevers::GLOBAL;
use super::poe::{patch_land_room, patch_utility_anchor};
use crate::ainb::{audit, Ainb};
use crate::byml::{Byml as By, Node as Nd};
use crate::custom_enemies::pack::{self as pk, Made};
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

pub const FLOCK_BASE: &str = "Enemy_Guay_Flock";
pub const FLOCK_CLASS: &str = "Enemy_C_GuayFlock";
pub const BOSS_BASE: &str = "Enemy_Guay_Boss";
pub const BOSS_CLASS: &str = "Enemy_C_GuayBoss";
pub const PAIRS: [(&str, &str); 2] = [(FLOCK_BASE, FLOCK_CLASS), (BOSS_BASE, BOSS_CLASS)];

pub const SRC_PERC: &str = "Component/PerceptionReceiverParam/Enemy_Guay_Flock.game__component__PerceptionReceiverParam.bgyml";
pub const LAND_BATTLE: &str = "Game/BSA/ActionSeqContainer/Enemy_Guay_Flock_LandBattle.game__bsa__ActionSeqContainer.bgyml";
pub const WANDER: &str = "Game/BSA/ActionSeqContainer/Enemy_Guay_Flock_Wander.game__bsa__ActionSeqContainer.bgyml";
pub const BRAIN_BATTLE: &str = "AI/Guay_Flock.brain.landbattle.module.ainb";
pub const BRAIN_WANDER: &str = "AI/Guay_Flock.brain.wander.module.ainb";
pub const BRAIN_RETURN: &str = "AI/Guay.brain.returntohomeposition.module.ainb";
pub const SRC_UTIL: &str = "AI/Enemy_Guay_Flock.utility.root.ainb";
pub const GUAY_PARAM: &str = "GameParameter/Guay/Enemy_Guay.game__enemy__Guay.bgyml";
pub const GUAY_COMMON: &str = "GameParameter/EnemyCommonParam/Enemy_Guay.game__enemy__EnemyCommonParam.bgyml";
pub const ATTACK_AIN: &str = "Work/AI/Root/Enemy/Enemy_Guay_TurnMoveAndAttack.actionseq.root.ain";
pub const WANDER_AIN: &str = "Work/AI/Root/Enemy/Enemy_Guay_Wander.actionseq.root.ain";
pub const NONE_COND: &str = "Work/BSA/ConditionContainer/None.game__bsa__ConditionContainer.gyml";
const PERC_REF: &str = "PerceptionReceiverRef";
const BSA_REF: &str = "BSARef";
const TIME_DIV: &str = "QueryTimeDivision";
const BOOL_KIND: usize = 1;
const BOOL_SEL: u16 = 7;
const USE_SIGHT: &str = "UseSight";
const USE_INTUITION: &str = "UseIntuition";
const INTUITION_PARAM: &str = "IntuitionParam";
const RANGE_KEY: &str = "Range";
const TRACK_RANGE_KEY: &str = "TrackRange";
const INTUITION_RANGE: f32 = 12.0;
const INTUITION_TRACK: f32 = 20.0;
const SIGHT_PARAM: &str = "SightParam";
const SIGHT_RANGE: f32 = 30.0;
const VERT_MIN: f32 = -30.0;
const SEQS_KEY: &str = "ActionSeqs";
const AIN_KEY: &str = "AinPath";
const COND_KEY: &str = "ConditionsRef";
const SET_BRAIN_PLUG: &str = "OneShotBSASetBrainVerbByPlug";
const BRAIN_VERB: &str = "BrainVerb";
const DISAPPEAR_BRAIN: i32 = 39;
const BATTLE_BRAIN: i32 = 12;
const WANDER_BRAIN: i32 = 18;

pub fn base_of(g: &str) -> Option<&'static str> {
    PAIRS.iter().find(|p| p.1 == g).map(|p| p.0)
}

pub fn placed(rf: &mut Rf, outs: &[Out]) -> Res<Vec<&'static str>> {
    pk::placed_of(rf, outs, &[FLOCK_CLASS, BOSS_CLASS])
}

fn patch_perc(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    if y.root.get(USE_SIGHT) != Some(&Nd::Bool(false)) {
        return Err(E::Format("guay fix: perception UseSight is not false, the game files differ"));
    }
    y.root.set(USE_SIGHT, Nd::Bool(true));
    y.root.set(USE_INTUITION, Nd::Bool(true));
    y.root.set("DisableIfInsideEnemyForbidArea", Nd::Bool(false));
    y.root.set("NoReceiveEmitInEnemyForbidArea", Nd::Bool(false));
    let Nd::Map(root) = &mut y.root else {
        return Err(E::Format("guay fix: perception root is not a map"));
    };
    let sight: &mut Nd = root.iter_mut().find(|e| e.0 == SIGHT_PARAM).map(|e| &mut e.1).ok_or(E::Format("guay fix: perception lacks SightParam"))?;
    sight.set("DiscoverHorizontalRange", Nd::F32(SIGHT_RANGE));
    sight.set("DiscoverVerticalRangeMin", Nd::F32(VERT_MIN));
    sight.set("DiscoverVerticalCloseRangeMin", Nd::F32(VERT_MIN));
    let intui: &mut Nd = root.iter_mut().find(|e| e.0 == INTUITION_PARAM).map(|e| &mut e.1).ok_or(E::Format("guay fix: perception lacks IntuitionParam"))?;
    intui.set(RANGE_KEY, Nd::F32(INTUITION_RANGE));
    intui.set(TRACK_RANGE_KEY, Nd::F32(INTUITION_TRACK));
    let out: Vec<u8> = y.write()?;
    if By::parse(&out)?.root != y.root {
        return Err(E::Format("guay fix: perception file does not read back"));
    }
    Ok(out)
}

fn patch_container(raw: &[u8], ain: &str) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    let Nd::Map(m) = &mut y.root else {
        return Err(E::Format("guay fix: ActionSeqContainer root is not a map"));
    };
    let seqs: &mut Nd = m.iter_mut().find(|e| e.0 == SEQS_KEY).map(|e| &mut e.1).ok_or(E::Format("guay fix: ActionSeqContainer lacks ActionSeqs"))?;
    let Nd::Arr(arr) = seqs else {
        return Err(E::Format("guay fix: ActionSeqs is not an array"));
    };
    if arr.is_empty() {
        return Err(E::Format("guay fix: ActionSeqs is empty"));
    }
    arr.truncate(1);
    arr[0].set(AIN_KEY, Nd::Str(ain.to_string()));
    arr[0].set(COND_KEY, Nd::Str(NONE_COND.to_string()));
    let out: Vec<u8> = y.write()?;
    if By::parse(&out)?.root != y.root {
        return Err(E::Format("guay fix: ActionSeqContainer does not read back"));
    }
    Ok(out)
}

fn patch_brain_no_disappear(raw: &[u8], replacement: i32) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let mut count: usize = 0;
    for i in a.find_els(SET_BRAIN_PLUG) {
        if a.in_s32(i, BRAIN_VERB) == Some(DISAPPEAR_BRAIN) {
            a.force_s32(i, BRAIN_VERB, replacement)?;
            count += 1;
        }
    }
    if count == 0 {
        return Err(E::Format("guay fix: brain module has no disappear BrainVerb setter"));
    }
    let errs: Vec<String> = audit(&a);
    if !errs.is_empty() {
        return Err(E::Msg(format!("guay fix: brain module failed audit: {}", errs.join("; "))));
    }
    let out: Vec<u8> = a.write()?;
    let back: Ainb = Ainb::parse(&out)?;
    if back.write()? != out || back.params != a.params || back.ins != a.ins {
        return Err(E::Format("guay fix: brain module does not read back"));
    }
    Ok(out)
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

fn patch_guay_param(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    set_int(&mut y.root, "CreateStartTime", 0);
    set_int(&mut y.root, "CreateEndTime", 24);
    y.write()
}

fn patch_guay_common(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    y.root.set("IsEnableOutRoomHomePos", Nd::Bool(true));
    y.write()
}

fn patch_bsa(raw: &[u8], util_path: &str) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    y.root.set("UtilityAinPath", Nd::Str(format!("Work/AI/Root/Enemy/{}.ain", stem(util_path))));
    y.write()
}

fn patch_utility(raw: &[u8], util_new: &str) -> Res<Vec<u8>> {
    let cleaned: Vec<u8> = patch_utility_anchor(raw, SRC_UTIL)?.0;
    let mut a: Ainb = Ainb::parse(&cleaned)?;
    let tds: Vec<usize> = a.find_els(TIME_DIV);
    let [td] = tds.as_slice() else {
        return Err(E::Format("guay fix: utility root does not have one QueryTimeDivision"));
    };
    let td_i16: i16 = *td as i16;
    let sel: usize = (0..a.els.len())
        .find(|&i| a.el_type(i) == BOOL_SEL && a.find_in(i, BOOL_KIND, "Input").and_then(|g| a.input(BOOL_KIND, g)).is_some_and(|inp| inp.src == td_i16))
        .ok_or(E::Format("guay fix: utility root lacks BoolSelector reading QueryTimeDivision"))?;
    a.force_bool(sel, "Input", false)?;
    retitle(&mut a, stem(util_new));
    let errs: Vec<String> = audit(&a);
    if !errs.is_empty() {
        return Err(E::Msg(format!("guay fix: {util_new} failed audit: {}", errs.join("; "))));
    }
    let out: Vec<u8> = a.write()?;
    let back: Ainb = Ainb::parse(&out)?;
    if back.write()? != out || back.params != a.params || back.ins != a.ins {
        return Err(E::Msg(format!("guay fix: {util_new} does not read back")));
    }
    Ok(out)
}

pub fn build_with_global(base: &[Entry], global: &[Entry], from: &str, class: &str) -> Res<Vec<Entry>> {
    if base.iter().any(|e| e.name.contains(class)) {
        return Err(E::Msg(format!("guay copy: the {from} pack already holds files named {class}")));
    }
    let mut out: Vec<Entry> = base.to_vec();
    let lb: &mut Entry = out.iter_mut().find(|e| e.name == LAND_BATTLE).ok_or(E::Format("guay fix: pack lacks Flock LandBattle container"))?;
    lb.data = patch_container(&lb.data, ATTACK_AIN)?;
    let wd: &mut Entry = out.iter_mut().find(|e| e.name == WANDER).ok_or(E::Format("guay fix: pack lacks Flock Wander container"))?;
    wd.data = patch_container(&wd.data, WANDER_AIN)?;
    for (path, verb) in [(BRAIN_BATTLE, BATTLE_BRAIN), (BRAIN_WANDER, WANDER_BRAIN), (BRAIN_RETURN, WANDER_BRAIN)] {
        let bm: &mut Entry = out.iter_mut().find(|e| e.name == path).ok_or_else(|| E::Msg(format!("guay fix: pack lacks {path}")))?;
        bm.data = patch_brain_no_disappear(&bm.data, verb)?;
    }
    let bmb: &mut Entry = out.iter_mut().find(|e| e.name == BRAIN_BATTLE).ok_or(E::Format("guay fix: pack lacks landbattle brain"))?;
    bmb.data = patch_land_room(&bmb.data, BRAIN_BATTLE)?.0;
    let gp: &mut Entry = out.iter_mut().find(|e| e.name == GUAY_PARAM).ok_or(E::Format("guay fix: pack lacks Enemy_Guay param"))?;
    gp.data = patch_guay_param(&gp.data)?;
    let gc: &mut Entry = out.iter_mut().find(|e| e.name == GUAY_COMMON).ok_or(E::Format("guay fix: pack lacks Enemy_Guay common param"))?;
    gc.data = patch_guay_common(&gc.data)?;
    let su: &Entry = global.iter().find(|e| e.name == SRC_UTIL).ok_or(E::Format("guay fix: AI.Global lacks Enemy_Guay_Flock utility"))?;
    let dst_util: String = util_file(class);
    out.push(Entry { name: dst_util.clone(), data: patch_utility(&su.data, &dst_util)? });
    let src_bsa: String = bsa_file(from);
    let sb: &Entry = base.iter().find(|e| e.name == src_bsa).ok_or_else(|| E::Msg(format!("guay fix: pack lacks {src_bsa}")))?;
    let dst_bsa: String = bsa_file(class);
    out.push(Entry { name: dst_bsa.clone(), data: patch_bsa(&sb.data, &dst_util)? });
    let sp: &Entry = base.iter().find(|e| e.name == SRC_PERC).ok_or(E::Format("guay fix: pack lacks Flock perception file"))?;
    let dst_perc: String = pk::perception_file(class);
    out.push(Entry { name: dst_perc.clone(), data: patch_perc(&sp.data)? });
    out.push(Entry {
        name: pk::actor_file(class),
        data: pk::actor_param_with(from, &[(PERC_REF, format!("?{dst_perc}")), (BSA_REF, format!("?{dst_bsa}"))])?,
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
        let from: &str = base_of(class).ok_or_else(|| E::Msg(format!("guay copy: {class} is not one of the clones")))?;
        if rf.has(&pk::pack_of(class))? {
            return Err(E::Msg(format!("guay copy: the game already ships {class}")));
        }
        let bz: Vec<u8> = match have(&pk::pack_of(from)) {
            Some(z) => z,
            None => rf.read(&pk::pack_of(from))?,
        };
        let braw: Vec<u8> = rf.zs.decompress(&bz)?;
        let base: Vec<Entry> = sarc::parse(&braw)?;
        let pid: u32 = dict_id(&bz).unwrap_or(PACK_DICT);
        let near: Vec<(String, usize)> = base.iter().chain(global.iter()).map(|e| (e.name.clone(), e.data.len())).collect();
        let es: Vec<Entry> = build_with_global(&base, &global, from, class)?;
        let raw: Vec<u8> = sarc::write(&es)?;
        for p in [pk::actor_file(class), pk::perception_file(class), bsa_file(class), util_file(class)] {
            let len: usize = sarc::get(&es, &p).ok_or_else(|| E::Msg(format!("guay copy: missing {p}")))?.data.len();
            m.sizes.push((p.clone(), file_size(rst, &near, &p, len)?));
        }
        for e in es.iter().filter(|e| rst.get(&e.name).is_some()) {
            let was: usize = base.iter().chain(global.iter()).find(|b| b.name == e.name).map(|b| b.data.len()).unwrap_or(e.data.len());
            if e.data.len() > was {
                m.grown.push((e.name.clone(), was, e.data.len()));
            }
        }
        m.sizes.push((pk::pack_of(class), pack_size(raw.len())?));
        m.outs.push(Out { path: pk::pack_of(class), z: zs::compress_raw(&raw, Some(pid))?, old: 0, new: raw.len() });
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

pub fn write(rf: &mut Rf, pack: &Pack, rst: &mut Option<Rst>, classes: &[&str]) -> Res<usize> {
    if classes.is_empty() {
        return Ok(0);
    }
    let root: PB = pack.work.join("romfs");
    if rst.is_none() {
        *rst = Some(rsizetable::load(rf)?);
    }
    let t: &mut Rst = rst.as_mut().ok_or(E::Format("guay copy: no size table"))?;
    let have = |p: &str| -> Option<Vec<u8>> { fs::read(p.split('/').fold(root.clone(), |a, s| a.join(s))).ok() };
    let m: Made = stage(rf, &have, t, classes)?;
    for o in &m.outs {
        pack.write_romfs(&o.path, &o.z)?;
    }
    pk::sized(rf, t, &m)?;
    Ok(m.outs.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sarc;

    fn game() -> Option<Rf> {
        let p: PB = PB::from(std::env::var_os("OOTRR_ROMFS")?);
        Rf::open(&p).ok()
    }

    #[test]
    fn guay_flock_and_boss_copies_enable_sight_and_unconditional_combat_and_wander() {
        let Some(mut rf) = game() else {
            return;
        };
        let rst: Rst = rsizetable::load(&mut rf).unwrap();
        let m: Made = stage(&mut rf, &|_| None, &rst, &[FLOCK_CLASS, BOSS_CLASS]).unwrap();
        for class in [FLOCK_CLASS, BOSS_CLASS] {
            let out: &Out = m.outs.iter().find(|o| o.path == pk::pack_of(class)).unwrap();
            let raw: Vec<u8> = rf.zs.decompress(&out.z).unwrap();
            let es: Vec<Entry> = sarc::parse(&raw).unwrap();
            assert!(es.iter().any(|e| e.name == pk::actor_file(class)));
            let p: &Entry = es.iter().find(|e| e.name == pk::perception_file(class)).unwrap();
            let py: By = By::parse(&p.data).unwrap();
            assert_eq!(py.root.get(USE_SIGHT), Some(&Nd::Bool(true)));
            assert_eq!(py.root.get(USE_INTUITION), Some(&Nd::Bool(true)));
            for (path, ain) in [(LAND_BATTLE, ATTACK_AIN), (WANDER, WANDER_AIN)] {
                let c: &Entry = es.iter().find(|e| e.name == path).unwrap();
                let cy: By = By::parse(&c.data).unwrap();
                let Some(Nd::Arr(arr)) = cy.root.get(SEQS_KEY) else {
                    panic!("{class} {path}");
                };
                assert_eq!(arr.len(), 1);
                assert_eq!(arr[0].get(AIN_KEY), Some(&Nd::Str(ain.to_string())));
                assert_eq!(arr[0].get(COND_KEY), Some(&Nd::Str(NONE_COND.to_string())));
            }
            for bm in [BRAIN_BATTLE, BRAIN_WANDER, BRAIN_RETURN] {
                let e: &Entry = es.iter().find(|x| x.name == bm).unwrap();
                let a: Ainb = Ainb::parse(&e.data).unwrap();
                assert!(audit(&a).is_empty(), "{class} {bm}");
                for i in a.find_els(SET_BRAIN_PLUG) {
                    assert_ne!(a.in_s32(i, BRAIN_VERB), Some(DISAPPEAR_BRAIN), "{class} {bm} node {i}");
                }
            }
            let lb_a: Ainb = Ainb::parse(&es.iter().find(|x| x.name == BRAIN_BATTLE).unwrap().data).unwrap();
            let room_el: usize = lb_a.find_els("EnemyCommon.SelectorCheckDungeonRoom.module")[0];
            let stack_el: usize = lb_a.find_els("SelectorStackNode")[0];
            assert!(!lb_a.params[stack_el].group(2).iter().any(|pl| pl.a as usize == room_el));
            let util_a: Ainb = Ainb::parse(&es.iter().find(|x| x.name == util_file(class)).unwrap().data).unwrap();
            assert!(audit(&util_a).is_empty(), "{class} util");
            let anch_el: usize = util_a.find_els("ExecuteSetHomePosFromRoomAnchor")[0];
            assert!(!(0..util_a.els.len()).filter(|&i| util_a.el_type(i) == 3).any(|i| util_a.params.get(i).is_some_and(|p| p.group(2).iter().any(|pl| pl.a as usize == anch_el))));
            let td_el: i16 = util_a.find_els(TIME_DIV)[0] as i16;
            assert!(!(0..util_a.els.len()).any(|i| util_a.find_in(i, BOOL_KIND, "Input").and_then(|g| util_a.input(BOOL_KIND, g)).is_some_and(|inp| inp.src == td_el)));
            let gp_by: By = By::parse(&es.iter().find(|x| x.name == GUAY_PARAM).unwrap().data).unwrap();
            assert!(matches!(gp_by.root.get("CreateStartTime"), Some(Nd::I32(0) | Nd::U32(0))));
            assert!(matches!(gp_by.root.get("CreateEndTime"), Some(Nd::I32(24) | Nd::U32(24))));
            let gc_by: By = By::parse(&es.iter().find(|x| x.name == GUAY_COMMON).unwrap().data).unwrap();
            assert_eq!(gc_by.root.get("IsEnableOutRoomHomePos"), Some(&Nd::Bool(true)));
            let bsa_by: By = By::parse(&es.iter().find(|x| x.name == bsa_file(class)).unwrap().data).unwrap();
            assert_eq!(bsa_by.root.get("UtilityAinPath"), Some(&Nd::Str(format!("Work/AI/Root/Enemy/{class}.utility.root.ain"))));
            for k in [pk::perception_file(class), bsa_file(class), util_file(class)] {
                assert!(m.sizes.iter().any(|(s, _)| s == &k), "{class} missing size {k}");
            }
        }
    }
}
