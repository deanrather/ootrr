use std::f32::consts::TAU;

pub mod item;
pub mod look;

use crate::ainb::build::{Spec, QUERY};
use crate::ainb::{audit, Ainb, Plug};
use crate::byml::{Byml, Node};
use crate::custom_enemies::pack::{self, actor_file, current, pack_of, read_z, Tables};
use crate::difficulty::backup::{feed, flag, switch, MAT33, MAT34, PLACE, SPLIT, WAKE};
use crate::difficulty::fairy::GET;
use crate::difficulty::hook::{both, PARALLEL};
use crate::difficulty::spawn::{LESS_S32, PICK_S32};
use crate::error::{Error as E, Res};
use crate::flow_locations::dict_id;
use crate::modpack::Pack;
use crate::pickup_pack::rows::{self, HEAP};
use crate::pickup_pack::sizes::{file_size, pack_size};
use crate::pickup_pack::PACK_DICT;
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::sarc::{self, Entry};
use crate::settings::{Setting, Settings as St};
use crate::staging::Out;
use crate::zs;

pub const NUM: u16 = 772;
pub const SETTING: &str = "enemy_health_bars";
pub const NOTE: &str = "Shows a ring of small hearts above the enemy you are Z-targeting. Each tiny heart is 4 health and each larger heart is 20.";

pub const HEART_BASE: &str = "Shop_Heart";
pub const HEART_CLASS: &str = "Ootrr_HpHeart";
pub const NAVI: &str = "Npc_Navi";
pub const NAVI_PACK: &str = "Pack/Actor/Npc_Navi.pack.zs";
pub const NAVI_UTILITY: &str = "AI/Navi.utility.root.ainb";
pub const NAVI_HOLDER: &str = "Component/ActorHolderParam/Npc_Navi_HpBars.game__component__ActorHolderParam.bgyml";

pub const SMALL_KEY: &str = "HpSmall";
pub const TINY_KEY: &str = "HpTiny";
pub const SMALL_SLOTS: i32 = 10;
pub const TINY_SLOTS: i32 = 5;
pub const SMALL_HP: i32 = 20;
pub const TINY_HP: i32 = 4;
pub const SMALL_SCALE: f32 = 0.42;
pub const TINY_SCALE: f32 = 0.26;
pub const SMALL_RADIUS: f32 = 0.36;
pub const TINY_RADIUS: f32 = 0.22;
pub const RING_Y: f32 = 0.25;
pub const DEPENDENCY: u32 = 3_707_532_803;
pub const NAVI_HEAP_EXTRA: i32 = 0x20000;
pub const BONE: &str = "Skl_Root";

const ATTN_NODE: usize = 59;
const LOCKON_BOOL: usize = 44;
const UPDATE_PAR: usize = 6;
const LIFE_BY_ACTOR: &str = "QueryLifeGetLifeByActor";
const SUB_S32: &str = "QueryMathSubS32";
const LE_SEL: &str = "SelectorMathLessOrEqualS32";
const SLEEP: &str = "OneShotActorHolderRequestSleep";
const BIND_HOLDER: &str = "OneShotModelBindSetBindActorHolder";
const ACTOR_LINK: &str = "game::actor::ActorLinkBase";
const OVER: &str = "bb::OverwriteParam";
const STRIP_COMPS: [&str; 5] = ["AIInfoRef", "PhysicsRef", "SensorHitRef", "PouchContentRef", "EventMemberRef"];
const BYML_VER: u16 = 7;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Off,
    Junk,
    Key,
    On,
}

impl Mode {
    pub fn on(self) -> bool {
        self != Mode::Off
    }

    pub fn shuffled(self) -> bool {
        matches!(self, Mode::Junk | Mode::Key)
    }

    pub fn key(self) -> bool {
        self == Mode::Key
    }

    pub fn gate(self) -> Option<&'static str> {
        self.shuffled().then_some(item::FLAG)
    }

    pub fn notes(self) -> Vec<String> {
        match self {
            Mode::Off => Vec::new(),
            Mode::On => vec![NOTE.to_string()],
            Mode::Junk | Mode::Key => vec![NOTE.to_string(), item::NOTE.to_string()],
        }
    }
}

pub fn setting() -> Setting {
    Setting::choice(NUM, SETTING, "world", "Enemy Health Bars", "off")
        .tip(NOTE)
        .opt("off", "None", "Enemies show no health bar.")
        .wire_code(0)
        .opt("junk", "Junk Item", "Adds Health Sight to the item pool in small chests.")
        .wire_code(2)
        .opt("key", "Key Item", "Adds Health Sight to the item pool in big chests.")
        .wire_code(3)
        .opt("on", "Start With", "Shows a ring of small hearts above the enemy you are Z-targeting from the start.")
        .wire_code(1)
}

pub fn read(s: &St, bad: &mut Vec<String>) -> Mode {
    match s.text(SETTING) {
        Ok("off") => Mode::Off,
        Ok("junk") => Mode::Junk,
        Ok("key") => Mode::Key,
        Ok("on") => Mode::On,
        Ok(v) => {
            bad.push(format!("{SETTING} is {v}, which is not a known choice"));
            Mode::Off
        }
        Err(e) => {
            bad.push(e.to_string());
            Mode::Off
        }
    }
}

fn vec3_bytes(x: f32, y: f32, z: f32) -> Vec<u8> {
    [x, y, z].iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn vec3_node(x: f32, y: f32, z: f32) -> Node {
    Node::Map(vec![("X".to_string(), Node::F32(x)), ("Y".to_string(), Node::F32(y)), ("Z".to_string(), Node::F32(z))])
}

fn s32_bytes(v: i32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

fn str_bytes(a: &mut Ainb, s: &str) -> Vec<u8> {
    a.pool.add(s).to_le_bytes().to_vec()
}

fn par(a: &mut Ainb, seed: &str, kids: &[usize]) -> Res<usize> {
    let mut s: Spec = Spec::composite(PARALLEL, seed).prop(0, "EndPolicy", vec![0; 4]).prop(0, "ResultPolicy", vec![0; 4]);
    for k in kids {
        s = s.kid(*k, "");
    }
    a.add_node(&s)
}

fn move_int_plug_to_group5(a: &mut Ainb, el: usize, from: usize, name: &str) -> Res<()> {
    let want: u32 = a.pool.add(name);
    let p: &mut crate::ainb::Param = a.params.get_mut(el).ok_or(E::Format("enemy health bars: missing selector"))?;
    let n0: usize = p.pl[0][0] as usize;
    let at: usize = p.group(0).iter().position(|pl| pl.a as usize == from && pl.b == want).ok_or(E::Format("enemy health bars: missing S32 input plug"))?;
    p.remove_plug(0, at)?;
    let _ = n0;
    let at5: usize = p.pl[5][0] as usize;
    p.add_plug(5, at5, Plug { a: from as u32, b: want, extra: Vec::new() })?;
    Ok(())
}

fn ring_pos(i: i32, count: i32, radius: f32, y: f32) -> (f32, f32, f32) {
    let ang: f32 = TAU * (i as f32) / (count as f32);
    (radius * ang.sin(), y, radius * ang.cos())
}

fn ring_bind_settings(count: i32, radius: f32, y: f32) -> Node {
    let mut list: Vec<Node> = Vec::with_capacity(count as usize);
    for i in 0..count {
        let (x, ry, z): (f32, f32, f32) = ring_pos(i, count, radius, y);
        list.push(Node::Map(vec![
            ("BoneName".to_string(), Node::Str(BONE.to_string())),
            ("ModelBindType".to_string(), Node::I32(0)),
            ("RotOffset".to_string(), vec3_node(0.0, 0.0, 0.0)),
            ("TransOffset".to_string(), vec3_node(x, ry, z)),
        ]));
    }
    Node::Arr(list)
}

fn hold_setting(max: i32, radius: f32, y: f32) -> Node {
    Node::Map(vec![
        ("Actor".to_string(), Node::Str(format!("Work/Actor/{HEART_CLASS}.engine__actor__ActorParam.gyml"))),
        ("DependencyWithHolder".to_string(), Node::U32(DEPENDENCY)),
        ("IsCreateFirstWithHolder".to_string(), Node::Bool(true)),
        ("IsEnableCancelSleepWithHolder".to_string(), Node::Bool(true)),
        ("IsEnableModelAlphaFadeIn".to_string(), Node::Bool(false)),
        ("IsEnableSleepDeleteWithHolder".to_string(), Node::Bool(true)),
        ("IsModelBind".to_string(), Node::Bool(true)),
        ("MaxActors".to_string(), Node::I32(max)),
        ("ModelBindSettings".to_string(), ring_bind_settings(max, radius, y)),
    ])
}

pub fn holder_param_bytes() -> Res<Vec<u8>> {
    let mut settings: Node = Node::Map(Vec::new());
    settings.set(SMALL_KEY, hold_setting(SMALL_SLOTS, SMALL_RADIUS, RING_Y));
    settings.set(TINY_KEY, hold_setting(TINY_SLOTS, TINY_RADIUS, RING_Y));
    let y: Byml = Byml { root: Node::Map(vec![("ActorHoldSettings".to_string(), settings)]), version: BYML_VER, big: false };
    y.write()
}

pub fn build_heart_pack(base: &[Entry], _from: &str, class: &str) -> Res<Vec<Entry>> {
    let base_item: &Entry = sarc::get(base, "Actor/Shop_Item_Base.engine__actor__ActorParam.bgyml").ok_or(E::Format("enemy health bars: Shop_Heart pack has no Shop_Item_Base"))?;
    let shop_heart: &Entry = sarc::get(base, "Actor/Shop_Heart.engine__actor__ActorParam.bgyml").ok_or(E::Format("enemy health bars: Shop_Heart pack has no Shop_Heart actor"))?;
    let yb: Byml = Byml::parse(&base_item.data)?;
    let yh: Byml = Byml::parse(&shop_heart.data)?;
    let mut merged: Node = Node::Map(Vec::new());
    if let Some(Node::Map(entries)) = yb.root.get("Components") {
        for (k, v) in entries {
            if !STRIP_COMPS.contains(&k.as_str()) {
                merged.set(k, v.clone());
            }
        }
    }
    if let Some(Node::Map(entries)) = yh.root.get("Components") {
        for (k, v) in entries {
            if !STRIP_COMPS.contains(&k.as_str()) {
                merged.set(k, v.clone());
            }
        }
    }
    let actor_byml: Byml = Byml { root: Node::Map(vec![("Components".to_string(), merged)]), version: BYML_VER, big: false };
    let mut out: Vec<Entry> = base.iter().filter(|e| !e.name.starts_with("Actor/")).cloned().collect();
    out.push(Entry { name: actor_file(class), data: actor_byml.write()? });
    Ok(out)
}

fn reduce_step(a: &mut Ainb, tag: &str, val: usize, val_out: i16, step: i32) -> Res<usize> {
    let sub: usize = a.add_node(&Spec::query(SUB_S32, &format!("{tag} sub {step}")).linked(0, "InputA", val, val_out).constant(0, "InputB", s32_bytes(step)).out(0, "Result"))?;
    move_int_plug_to_group5(a, sub, val, "InputA")?;
    let less: usize = a.add_node(&Spec::query(LESS_S32, &format!("{tag} less {step}")).linked(0, "S32", val, val_out).constant(0, "S32Base", s32_bytes(step)).out(1, "Bool"))?;
    move_int_plug_to_group5(a, less, val, "S32")?;
    let pick: usize = a.add_node(&Spec::query(PICK_S32, &format!("{tag} pick {step}")).linked(0, "FalseValue", sub, 0).linked(0, "TrueValue", val, val_out).linked(1, "Bool", less, 0).out(0, "S32"))?;
    move_int_plug_to_group5(a, pick, sub, "FalseValue")?;
    move_int_plug_to_group5(a, pick, val, "TrueValue")?;
    Ok(pick)
}

fn slot_gate(
    a: &mut Ainb,
    tag: &str,
    key: Vec<u8>,
    bone: Vec<u8>,
    idx: i32,
    scale: f32,
    offset: (f32, f32, f32),
    pos_node: usize,
    src: usize,
    src_out: i16,
    sleep_at_or_below: i32,
) -> Res<usize> {
    let wake: usize = a.add_node(
        &Spec::node(WAKE, &format!("{tag} wake"))
            .prop(1, "ExecuteEveryFrame", flag(true))
            .prop(1, "IsForeachActor", flag(false))
            .constant(0, "Index", s32_bytes(idx))
            .constant(3, "Key", key.clone())
            .linked(4, "Pos", pos_node, 0)
            .constant(4, "Scale", vec3_bytes(scale, scale, scale))
            .idle_ptr("OverwriteParam", OVER)
            .idle_ptr("Rot", MAT33),
    )?;
    feed(a, pos_node, wake, "Translation")?;
    let bind: usize = a.add_node(
        &Spec::node(BIND_HOLDER, &format!("{tag} bind"))
            .prop(1, "ExecuteEveryFrame", flag(true))
            .constant(0, "ActorHolderIndex", s32_bytes(idx))
            .constant(3, "ActorHolderKey", key.clone())
            .constant(3, "BindBoneName", bone)
            .constant(4, "RotOffset", vec3_bytes(0.0, 0.0, 0.0))
            .constant(4, "TransOffset", vec3_bytes(offset.0, offset.1, offset.2)),
    )?;
    let wake_bind: usize = a.add_node(&both(&format!("{tag} show"), wake, bind))?;
    let sleep: usize = a.add_node(
        &Spec::node(SLEEP, &format!("{tag} sleep"))
            .prop(1, "ExecuteEveryFrame", flag(false))
            .prop(1, "IsForeachActor", flag(false))
            .constant(0, "Index", s32_bytes(idx))
            .constant(3, "Key", key),
    )?;
    let sel: usize = a.add_node(
        &Spec::node(LE_SEL, &format!("{tag} gate"))
            .prop(1, "NoChangeWhenChildIsBusy", flag(false))
            .prop(1, "SelectChildOnEnterOnly", flag(false))
            .linked(0, "S32", src, src_out)
            .constant(0, "S32Base", s32_bytes(sleep_at_or_below))
            .kid(sleep, "if_true")
            .kid(wake_bind, "if_false"),
    )?;
    move_int_plug_to_group5(a, sel, src, "S32")?;
    Ok(sel)
}

fn sleep_every(a: &mut Ainb, tag: &str, small_key: &[u8], tiny_key: &[u8]) -> Res<usize> {
    let mut kids: Vec<usize> = Vec::with_capacity(2);
    for (size, key) in [("small", small_key), ("tiny", tiny_key)] {
        kids.push(a.add_node(
            &Spec::node(SLEEP, &format!("{tag} {size}"))
                .prop(1, "ExecuteEveryFrame", flag(false))
                .prop(1, "IsForeachActor", flag(true))
                .constant(0, "Index", s32_bytes(0))
                .constant(3, "Key", key.to_vec()),
        )?);
    }
    a.add_node(&both(tag, kids[0], kids[1]))
}

fn found_gate(a: &mut Ainb, gate_flag: &str, shown: usize, small_key: &[u8], tiny_key: &[u8]) -> Res<usize> {
    let key: Vec<u8> = str_bytes(a, gate_flag);
    let mut get: Spec = Spec::node(GET, "ootrr hp found")
        .prop(1, "DispError", flag(true))
        .prop(1, "OutputOnlyOnEnter", flag(false))
        .constant(0, "GameDataIndex", s32_bytes(-1))
        .constant(1, "IsDirect", flag(false))
        .constant(3, "GameDataFullName", key)
        .out(1, "Value");
    get.role = QUERY;
    let found: usize = a.add_node(&get)?;
    let hidden: usize = sleep_every(a, "ootrr hp not found sleep", small_key, tiny_key)?;
    a.add_node(&switch("ootrr hp found gate", found, shown, hidden))
}

pub fn patch_navi_utility(raw: &[u8], gate_flag: Option<&str>) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    if a.el_name(ATTN_NODE) != "QueryGetNaviAttentionInfo" || a.el_name(LOCKON_BOOL) != "QueryGenericMultiBool" || a.el_type(UPDATE_PAR) != PARALLEL {
        return Err(E::Format("enemy health bars: Navi.utility.root.ainb layout changed"));
    }
    let place: usize = a.add_node(&Spec::query(PLACE, "ootrr hp place").out_ptr("Mat34F", MAT34))?;
    let split: usize = a.add_node(&Spec::query(SPLIT, "ootrr hp split").linked_ptr("Matrix34f", MAT34, place).out(4, "Translation").spare_ptr("Rotation", MAT33))?;
    feed(&mut a, place, split, "Mat34F")?;
    let life: usize = a.add_node(&Spec::query(LIFE_BY_ACTOR, "ootrr hp life").linked_ptr("Actor", ACTOR_LINK, ATTN_NODE).out(0, "Max").out(0, "Now"))?;
    feed(&mut a, ATTN_NODE, life, "ActorLink")?;
    let r1: usize = reduce_step(&mut a, "ootrr hp rem", life, 1, 160)?;
    let r2: usize = reduce_step(&mut a, "ootrr hp rem", r1, 0, 80)?;
    let r3: usize = reduce_step(&mut a, "ootrr hp rem", r2, 0, 40)?;
    let rem: usize = reduce_step(&mut a, "ootrr hp rem", r3, 0, 20)?;
    let small_key: Vec<u8> = str_bytes(&mut a, SMALL_KEY);
    let tiny_key: Vec<u8> = str_bytes(&mut a, TINY_KEY);
    let bone_key: Vec<u8> = str_bytes(&mut a, BONE);
    let mut slot_nodes: Vec<usize> = Vec::with_capacity((SMALL_SLOTS + TINY_SLOTS) as usize);
    for i in 0..SMALL_SLOTS {
        let thresh: i32 = (i + 1) * SMALL_HP - 1;
        let off: (f32, f32, f32) = ring_pos(i, SMALL_SLOTS, SMALL_RADIUS, RING_Y);
        slot_nodes.push(slot_gate(&mut a, &format!("ootrr hp small {i}"), small_key.clone(), bone_key.clone(), i, SMALL_SCALE, off, split, life, 1, thresh)?);
    }
    for i in 0..TINY_SLOTS {
        let thresh: i32 = i * TINY_HP;
        let off: (f32, f32, f32) = ring_pos(i, TINY_SLOTS, TINY_RADIUS, RING_Y);
        slot_nodes.push(slot_gate(&mut a, &format!("ootrr hp tiny {i}"), tiny_key.clone(), bone_key.clone(), i, TINY_SCALE, off, split, rem, 0, thresh)?);
    }
    let active: usize = par(&mut a, "ootrr hp active", &slot_nodes)?;
    let sleep_all: usize = sleep_every(&mut a, "ootrr hp sleep all", &small_key, &tiny_key)?;
    let lockon: usize = a.add_node(&switch("ootrr hp lockon", LOCKON_BOOL, active, sleep_all))?;
    let top: usize = match gate_flag {
        Some(f) => found_gate(&mut a, f, lockon, &small_key, &tiny_key)?,
        None => lockon,
    };
    let empty: u32 = a.pool.add("");
    let pos: usize = a.params[UPDATE_PAR].pl[2][0] as usize;
    a.params[UPDATE_PAR].add_plug(2, pos, Plug { a: top as u32, b: empty, extra: Vec::new() })?;
    let bad: Vec<String> = audit(&a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("enemy health bars: {}", bad.join("; "))));
    }
    let out: Vec<u8> = a.write()?;
    let back: Ainb = Ainb::parse(&out)?;
    if back.write()? != out {
        return Err(E::Format("enemy health bars: written Navi utility graph does not round-trip"));
    }
    Ok(out)
}

pub fn patch_navi_pack(raw: &[u8], gate_flag: Option<&str>) -> Res<(Vec<u8>, usize, usize)> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    let holder_bytes: Vec<u8> = holder_param_bytes()?;
    let holder_len: usize = holder_bytes.len();
    sarc::set(&mut es, NAVI_HOLDER, holder_bytes);
    let actor_path: String = actor_file(NAVI);
    let actor_raw: Vec<u8> = sarc::get(&es, &actor_path).ok_or(E::Format("enemy health bars: Npc_Navi pack has no ActorParam"))?.data.clone();
    let mut ay: Byml = Byml::parse(&actor_raw)?;
    ay.root.get_mut("Components").ok_or(E::Format("enemy health bars: Npc_Navi has no Components"))?.set("ActorHolderRef", Node::Str(format!("?{NAVI_HOLDER}")));
    sarc::set(&mut es, &actor_path, ay.write()?);
    let util_raw: Vec<u8> = sarc::get(&es, NAVI_UTILITY).ok_or(E::Format("enemy health bars: Npc_Navi pack has no Navi.utility.root.ainb"))?.data.clone();
    let util_out: Vec<u8> = patch_navi_utility(&util_raw, gate_flag)?;
    let util_len: usize = util_out.len();
    sarc::set(&mut es, NAVI_UTILITY, util_out);
    Ok((sarc::write(&es)?, holder_len, util_len))
}

fn grow_navi_heap(info: &mut Byml) -> Res<()> {
    let cur: i32 = rows::own_heap(info, NAVI)?;
    let next: i32 = cur.checked_add(NAVI_HEAP_EXTRA).ok_or(E::Format("enemy health bars: Npc_Navi heap overflow"))?;
    let list: &mut Vec<Node> = info.root.as_arr_mut().ok_or(E::Format("enemy health bars: ActorInfo root is not an array"))?;
    let row: &mut Node = list.iter_mut().find(|r| rows::id(r) == Some(NAVI)).ok_or(E::Format("enemy health bars: ActorInfo has no Npc_Navi"))?;
    let v: Node = match row.get(HEAP) {
        Some(Node::U32(_)) => Node::U32(next.max(0) as u32),
        _ => Node::I32(next),
    };
    row.set(HEAP, v);
    Ok(())
}

pub fn stage(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst, mode: Mode) -> Res<pack::Made> {
    let mut m: pack::Made = pack::Made::default();
    let mut t: Tables = Tables::load(rf, have)?;
    let heart_bz: Vec<u8> = read_z(rf, have, &pack_of(HEART_BASE))?;
    let heart_braw: Vec<u8> = rf.zs.decompress(&heart_bz)?;
    let heart_base: Vec<Entry> = sarc::parse(&heart_braw)?;
    let heart_pid: u32 = dict_id(&heart_bz).unwrap_or(PACK_DICT);
    let near: Vec<(String, usize)> = heart_base.iter().map(|e| (e.name.clone(), e.data.len())).collect();
    let heart_es: Vec<Entry> = build_heart_pack(&heart_base, HEART_BASE, HEART_CLASS)?;
    let heart_raw: Vec<u8> = sarc::write(&heart_es)?;
    let heart_actor: String = actor_file(HEART_CLASS);
    let heart_actor_len: usize = sarc::get(&heart_es, &heart_actor).ok_or(E::Format("enemy health bars: missing heart actor entry"))?.data.len();
    m.sizes.push((heart_actor.clone(), file_size(rst, &near, &heart_actor, heart_actor_len)?));
    pack::packed(&mut m, HEART_CLASS, &heart_raw, heart_pid)?;
    pack::rows(&mut t.info, &mut t.game, HEART_BASE, HEART_CLASS, heart_braw.len(), heart_raw.len())?;
    pack::tags(&mut t.tag, HEART_BASE, HEART_CLASS)?;

    let (navi_raw, navi_pid): (Vec<u8>, u32) = current(rf, have, NAVI_PACK)?;
    let navi_base: Vec<Entry> = sarc::parse(&navi_raw)?;
    let (navi_new, holder_len, _util_len): (Vec<u8>, usize, usize) = patch_navi_pack(&navi_raw, mode.gate())?;
    let navi_es: Vec<Entry> = sarc::parse(&navi_new)?;
    pack::grown(&mut m, rst, &navi_es, &[&navi_base]);
    m.sizes.push((NAVI_HOLDER.to_string(), pack_size(holder_len)?));
    m.outs.push(Out { path: NAVI_PACK.to_string(), z: zs::compress_raw(&navi_new, Some(navi_pid))?, old: navi_raw.len(), new: navi_new.len() });
    grow_navi_heap(&mut t.info)?;
    t.outs(&mut m.outs)?;
    Ok(m)
}

pub fn write(rf: &mut Romfs, pk: &Pack, rst: &mut Option<Rst>, mode: Mode) -> Res<usize> {
    pack::write_staged(rf, pk, rst, "enemy health bars: missing ResourceSizeTable", |rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, t: &Rst| stage(rf, have, t, mode))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Schema, Value, Vals};

    const ALWAYS_ON_GRAPH: (usize, u32) = (60757, 0x1642_bb4e);

    fn dump() -> Option<std::path::PathBuf> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from)?;
        if p.is_dir() { Some(p) } else { None }
    }

    #[test]
    fn heart_pack_strips_ai_physics_and_sensor_without_touching_shared_paths() {
        let Some(dir) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let base: Vec<Entry> = sarc::parse(&rf.read_zs(&pack_of(HEART_BASE)).unwrap()).unwrap();
        let es: Vec<Entry> = build_heart_pack(&base, HEART_BASE, HEART_CLASS).unwrap();
        let actor_entry: &Entry = sarc::get(&es, &actor_file(HEART_CLASS)).unwrap();
        let y: Byml = Byml::parse(&actor_entry.data).unwrap();
        let comps: &Node = y.root.get("Components").unwrap();
        for stripped in STRIP_COMPS {
            assert!(comps.get(stripped).is_none(), "{stripped} should be stripped");
        }
        assert!(comps.get("ModelInfoRef").is_some());
        assert!(comps.get("ModelBindRef").is_some());
        assert!(!es.iter().any(|e| e.name.contains("Shop_Item_Base.engine__actor__ActorParam")));
    }

    #[test]
    fn navi_utility_patch_passes_audit_and_round_trips() {
        let Some(dir) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let navi_raw: Vec<u8> = rf.read_zs(NAVI_PACK).unwrap();
        let (patched, holder_len, util_len): (Vec<u8>, usize, usize) = patch_navi_pack(&navi_raw, None).unwrap();
        assert!(holder_len > 0 && util_len > 0);
        let es: Vec<Entry> = sarc::parse(&patched).unwrap();
        let util: Ainb = Ainb::parse(&sarc::get(&es, NAVI_UTILITY).unwrap().data).unwrap();
        assert!(audit(&util).is_empty());
        assert_eq!((util_len, crate::murmur::murmur3_32(&sarc::get(&es, NAVI_UTILITY).unwrap().data, 0)), ALWAYS_ON_GRAPH);
        assert!(util.find_els(GET).into_iter().all(|i| util.in_str(i, "GameDataFullName") != Some(item::FLAG)));
        assert_eq!(util.find_els(LIFE_BY_ACTOR).len(), 1);
        assert_eq!(util.find_els(WAKE).len(), (SMALL_SLOTS + TINY_SLOTS) as usize);
        assert_eq!(util.find_els(BIND_HOLDER).len(), (SMALL_SLOTS + TINY_SLOTS) as usize);
        assert_eq!(util.find_els(SLEEP).len(), (SMALL_SLOTS + TINY_SLOTS + 2) as usize);
        let ah: Byml = Byml::parse(&sarc::get(&es, NAVI_HOLDER).unwrap().data).unwrap();
        assert!(ah.root.get("ActorHoldSettings").and_then(|m| m.get(SMALL_KEY)).is_some());
        assert!(ah.root.get("ActorHoldSettings").and_then(|m| m.get(TINY_KEY)).is_some());
        assert!(RING_Y <= 0.30 && SMALL_RADIUS <= 0.40 && TINY_RADIUS <= 0.25);
    }

    #[test]
    fn feat_the_item_mode_graph_asks_for_the_flag_before_the_lock_on_selector() {
        let Some(dir) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let base: Vec<Entry> = sarc::parse(&rf.read_zs(NAVI_PACK).unwrap()).unwrap();
        let raw: &[u8] = &sarc::get(&base, NAVI_UTILITY).unwrap().data;
        let out: Vec<u8> = patch_navi_utility(raw, Some(item::FLAG)).unwrap();
        let a: Ainb = Ainb::parse(&out).unwrap();
        assert_eq!(audit(&a), Vec::<String>::new());
        assert_eq!(a.write().unwrap(), out);
        let on: Ainb = Ainb::parse(&patch_navi_utility(raw, None).unwrap()).unwrap();
        let asks: Vec<usize> = a.find_els(GET).into_iter().filter(|i| a.in_str(*i, "GameDataFullName") == Some(item::FLAG)).collect();
        assert_eq!(asks.len(), 1);
        assert_eq!(a.els.len(), on.els.len() + 5);
        assert_eq!(a.find_els(SLEEP).len(), on.find_els(SLEEP).len() + 2);
        let kids = |g: &Ainb, i: usize| -> Vec<usize> { g.params[i].group(2).iter().map(|p| p.a as usize).collect() };
        let gate: usize = *kids(&a, UPDATE_PAR).last().unwrap();
        let lockon: usize = *kids(&on, UPDATE_PAR).last().unwrap();
        assert_eq!(a.el_type(gate), on.el_type(lockon));
        let (branches, was): (Vec<usize>, Vec<usize>) = (kids(&a, gate), kids(&on, lockon));
        assert_eq!(branches.len(), 2);
        assert_eq!(branches[0], lockon, "found: the lock-on selector");
        assert_eq!(kids(&a, lockon), was, "the lock-on selector is the always-on one");
        assert!(!was.contains(&branches[1]), "not found: its own sleep node");
        assert_eq!(kids(&a, branches[1]).iter().filter(|i| a.el_name(**i) == SLEEP).count(), 2);
    }

    fn with(mode: &str) -> St {
        let mut s: St = St::default();
        s.set(SETTING, Value::s(mode)).unwrap();
        s
    }

    #[test]
    fn feat_the_default_string_is_unchanged_and_every_mode_round_trips() {
        assert_eq!(St::default().encode().unwrap(), "OOTRR1-EYAQCJYBAEZQCAKOAEBGSAIAQ4AQCAH2AEAQB35B");
        assert_eq!(with("off").encode().unwrap(), St::default().encode().unwrap());
        for (id, mode) in [("off", Mode::Off), ("junk", Mode::Junk), ("key", Mode::Key), ("on", Mode::On)] {
            let back: St = St::decode(&with(id).encode().unwrap()).unwrap().settings;
            assert_eq!(back.text(SETTING).unwrap(), id);
            let mut bad: Vec<String> = Vec::new();
            assert_eq!(read(&back, &mut bad), mode);
            assert!(bad.is_empty());
            assert_eq!(crate::slice::support::plan(&back).unwrap().qol.enemy_health_bars, mode);
        }
    }

    #[test]
    fn feat_the_menu_lists_four_choices_in_order_and_keeps_their_wire_codes() {
        let s: Setting = setting();
        let rows: Vec<(&str, &str, Option<usize>)> = s.choices.iter().map(|c| (c.id.as_str(), c.label.as_str(), c.wire)).collect();
        assert_eq!(rows, [("off", "None", Some(0)), ("junk", "Junk Item", Some(2)), ("key", "Key Item", Some(3)), ("on", "Start With", Some(1))]);
        assert_eq!(s.default, Value::s("off"));
        let on = |f: fn(Mode) -> bool| -> Vec<Mode> { [Mode::Off, Mode::Junk, Mode::Key, Mode::On].into_iter().filter(|m| f(*m)).collect() };
        assert_eq!(on(Mode::on), [Mode::Junk, Mode::Key, Mode::On]);
        assert_eq!(on(Mode::shuffled), [Mode::Junk, Mode::Key]);
        assert_eq!(on(Mode::key), [Mode::Key]);
        assert_eq!(on(|m| m.gate() == Some(item::FLAG)), [Mode::Junk, Mode::Key]);
    }

    #[test]
    fn feat_start_with_reads_a_string_written_by_the_old_toggle() {
        let new: &Schema = crate::settings::schema();
        let mut old: Schema = new.clone();
        let at: usize = old.settings.iter().position(|s| s.id == SETTING).unwrap();
        old.settings[at] = Setting::toggle(NUM, SETTING, "world", "Enemy Health Bars", false).tip(NOTE);
        let mut v: Vals = old.defaults();
        v.insert(SETTING.to_string(), Value::Bool(true));
        let t: String = old.encode(&v).unwrap();
        assert_eq!(t, with("on").encode().unwrap());
        assert_eq!(St::decode(&t).unwrap().settings.text(SETTING).unwrap(), "on");
    }

    #[test]
    fn feat_the_number_is_unique_and_the_setting_stays_with_link_and_navi() {
        let schema: &Schema = crate::settings::schema();
        assert_eq!(NUM, 772);
        assert_eq!(schema.get(SETTING).unwrap().num, NUM);
        assert_eq!(schema.settings.iter().filter(|s| s.num == NUM).count(), 1);
        assert!(crate::settings::list::retired_num(NUM).is_none() && !crate::settings::list::retired_id(SETTING));
        assert_eq!(crate::settings::menu::control(SETTING).map(|c| c.page.id), Some("tweaks"));
    }
}
