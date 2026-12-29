pub mod dark;
pub mod item;
pub mod look;

use crate::ainb::build::{Spec, QUERY};
use crate::ainb::{audit, Ainb, Plug};
use crate::byml::{Byml, Node};
use crate::cow_clone::rows::heap;
use crate::custom_enemies::pack::{self, actor_file, current, pack_of, read_z, Tables};
use crate::difficulty::backup::{feed, flag, switch, MAT33, MAT34, PLACE, SPLIT, WAKE};
use crate::difficulty::fairy::GET;
use crate::difficulty::hook::PARALLEL;
use crate::difficulty::spawn::{LESS_S32, PICK_S32, SUM};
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
pub const NOTE: &str = "Shows a line of small hearts under Navi while Z-targeting an enemy. Each tiny heart is 4 health and each larger heart is 20.";

pub const HEART_BASE: &str = "Shop_Heart";
pub const HEART_CLASS: &str = "Ootrr_HpHeart";
pub const DARK_CLASS: &str = "Ootrr_HpHeartDark";
pub const NAVI: &str = "Npc_Navi";
pub const NAVI_PACK: &str = "Pack/Actor/Npc_Navi.pack.zs";
pub const NAVI_UTILITY: &str = "AI/Navi.utility.root.ainb";
pub const NAVI_HOLDER: &str = "Component/ActorHolderParam/Npc_Navi_HpBars.game__component__ActorHolderParam.bgyml";

pub const SMALL_KEY: &str = "HpSmall";
pub const TINY_KEY: &str = "HpTiny";
pub const SMALL_DARK_KEY: &str = "HpSmallDark";
pub const TINY_DARK_KEY: &str = "HpTinyDark";
pub const SMALL_SLOTS: i32 = 10;
pub const TINY_SLOTS: i32 = 5;
pub const SMALL_HP: i32 = 20;
pub const TINY_HP: i32 = 4;
pub const SMALL_SCALE: f32 = 0.42;
pub const TINY_SCALE: f32 = 0.28;
pub const PER_ROW: i32 = 5;
pub const SMALL_STEP: f32 = 0.17;
pub const TINY_STEP: f32 = 0.115;
pub const SMALL_Y: [f32; 2] = [-0.18, -0.33];
pub const TINY_Y: [f32; 3] = [-0.18, -0.31, -0.46];
pub const LINE_Z: f32 = 0.25;
pub const DEPENDENCY: u32 = 3_707_532_803;
pub const KEPT_WITH_HOLDER: u32 = 122_156_233;
pub const NAVI_HEAP_EXTRA: i32 = 0x40000;
pub const BONE: &str = "Skl_Root";
pub const KEYS: [(&str, &str, i32, f32); 4] = [
    (SMALL_KEY, HEART_CLASS, SMALL_SLOTS, SMALL_STEP),
    (SMALL_DARK_KEY, DARK_CLASS, SMALL_SLOTS, SMALL_STEP),
    (TINY_KEY, HEART_CLASS, TINY_SLOTS, TINY_STEP),
    (TINY_DARK_KEY, DARK_CLASS, TINY_SLOTS, TINY_STEP),
];
const REDUCE: [i32; 4] = [8 * SMALL_HP, 4 * SMALL_HP, 2 * SMALL_HP, SMALL_HP];

const ATTN_NODE: usize = 59;
const LOCKON_BOOL: usize = 44;
const UPDATE_PAR: usize = 6;
const LIFE_BY_ACTOR: &str = "QueryLifeGetLifeByActor";
const SUB_S32: &str = "QueryMathSubS32";
const PICK_F32: &str = "QuerySelectF32ByBool";
const MAKE_VEC: &str = "QueryMathMakeVector3fFromXYZ";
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
        .opt("on", "Start With", "Shows a line of small hearts under Navi while Z-targeting an enemy from the start.")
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
    let at: usize = p.group(0).iter().position(|pl| pl.a as usize == from && pl.b == want).ok_or(E::Format("enemy health bars: missing S32 input plug"))?;
    p.remove_plug(0, at)?;
    let at5: usize = p.pl[5][0] as usize;
    p.add_plug(5, at5, Plug { a: from as u32, b: want, extra: Vec::new() })?;
    Ok(())
}

fn line_x(i: i32, count: i32, step: f32) -> f32 {
    (i as f32 - (count - 1) as f32 * 0.5) * step
}

fn line_bind_settings(count: i32, step: f32) -> Node {
    let mut list: Vec<Node> = Vec::with_capacity(count as usize);
    for i in 0..count {
        list.push(Node::Map(vec![
            ("BoneName".to_string(), Node::Str(BONE.to_string())),
            ("ModelBindType".to_string(), Node::I32(0)),
            ("RotOffset".to_string(), vec3_node(0.0, 0.0, 0.0)),
            ("TransOffset".to_string(), vec3_node(line_x(i % PER_ROW, PER_ROW, step), SMALL_Y[(i / PER_ROW) as usize], LINE_Z)),
        ]));
    }
    Node::Arr(list)
}

fn hold_setting(class: &str, max: i32, step: f32) -> Node {
    Node::Map(vec![
        ("Actor".to_string(), Node::Str(format!("Work/Actor/{class}.engine__actor__ActorParam.gyml"))),
        ("DependencyWithHolder".to_string(), Node::U32(DEPENDENCY)),
        ("IsAutoRecreate".to_string(), Node::Bool(true)),
        ("IsCreateFirstWithHolder".to_string(), Node::Bool(true)),
        ("IsEnableCancelSleepWithHolder".to_string(), Node::Bool(true)),
        ("IsEnableModelAlphaFadeIn".to_string(), Node::Bool(false)),
        ("IsEnableSleepDeleteWithHolder".to_string(), Node::Bool(true)),
        ("IsModelBind".to_string(), Node::Bool(true)),
        ("MaxActors".to_string(), Node::I32(max)),
        ("ModelBindSettings".to_string(), line_bind_settings(max, step)),
        ("ResidentTypeIfAlsoHolder".to_string(), Node::U32(KEPT_WITH_HOLDER)),
    ])
}

pub fn holder_param_bytes() -> Res<Vec<u8>> {
    let mut settings: Node = Node::Map(Vec::new());
    for (key, class, slots, step) in KEYS {
        settings.set(key, hold_setting(class, slots, step));
    }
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

fn below(a: &mut Ainb, tag: &str, src: (usize, i16), limit: i32) -> Res<usize> {
    let less: usize = a.add_node(&Spec::query(LESS_S32, tag).linked(0, "S32", src.0, src.1).constant(0, "S32Base", s32_bytes(limit)).out(1, "Bool"))?;
    move_int_plug_to_group5(a, less, src.0, "S32")?;
    Ok(less)
}

fn larger(a: &mut Ainb, tag: &str, x: usize, y: usize) -> Res<usize> {
    let less: usize = a.add_node(&Spec::query(LESS_S32, &format!("{tag} less")).linked(0, "S32", x, 0).linked(0, "S32Base", y, 0).out(1, "Bool"))?;
    move_int_plug_to_group5(a, less, x, "S32")?;
    move_int_plug_to_group5(a, less, y, "S32Base")?;
    let pick: usize = a.add_node(&Spec::query(PICK_S32, &format!("{tag} pick")).linked(0, "FalseValue", x, 0).linked(0, "TrueValue", y, 0).linked(1, "Bool", less, 0).out(0, "S32"))?;
    move_int_plug_to_group5(a, pick, x, "FalseValue")?;
    move_int_plug_to_group5(a, pick, y, "TrueValue")?;
    Ok(pick)
}

fn float_in<'a>(s: Spec<'a>, name: &'a str, from: Option<usize>, v: f32) -> Spec<'a> {
    match from {
        Some(n) => s.linked(2, name, n, 0),
        None => s.constant(2, name, v.to_le_bytes().to_vec()),
    }
}

fn stepped(a: &mut Ainb, tag: &str, src: (usize, i16), steps: &[(i32, f32)], last: f32) -> Res<usize> {
    let mut at: Option<usize> = None;
    for (limit, v) in steps.iter().rev() {
        let ask: usize = below(a, &format!("{tag} below {limit}"), src, *limit)?;
        let seed: String = format!("{tag} pick {limit}");
        let s: Spec = Spec::query(PICK_F32, &seed).linked(1, "Bool", ask, 0).constant(2, "A", v.to_le_bytes().to_vec());
        at = Some(a.add_node(&float_in(s, "B", at, last).out(2, "F32"))?);
    }
    at.ok_or(E::Format("enemy health bars: a value has no steps"))
}

fn line(a: &mut Ainb, tag: &str, src: (usize, i16), first: i32, every: i32, step: f32, y: (Option<usize>, f32)) -> Res<usize> {
    let lefts: [(i32, f32); 4] = [1, 2, 3, 4].map(|n: i32| (first + n * every, line_x(0, n, step)));
    let x: usize = stepped(a, &format!("{tag} left"), src, &lefts, line_x(0, PER_ROW, step))?;
    let s: Spec = Spec::query(MAKE_VEC, tag).linked(2, "X", x, 0);
    a.add_node(&float_in(float_in(s, "Y", y.0, y.1), "Z", None, LINE_Z).out(4, "Vector3f"))
}

fn along(a: &mut Ainb, tag: &str, line: usize, x: f32) -> Res<usize> {
    let spot: usize = a.add_node(&Spec::query(SUM, &format!("{tag} spot")).linked(4, "InputA", line, 0).constant(4, "InputB", vec3_bytes(x, 0.0, 0.0)).out(4, "Result"))?;
    feed(a, line, spot, "Vector3f")?;
    Ok(spot)
}

fn reduce_step(a: &mut Ainb, tag: &str, val: usize, val_out: i16, step: i32) -> Res<usize> {
    let sub: usize = a.add_node(&Spec::query(SUB_S32, &format!("{tag} sub {step}")).linked(0, "InputA", val, val_out).constant(0, "InputB", s32_bytes(step)).out(0, "Result"))?;
    move_int_plug_to_group5(a, sub, val, "InputA")?;
    let less: usize = below(a, &format!("{tag} less {step}"), (val, val_out), step)?;
    let pick: usize = a.add_node(&Spec::query(PICK_S32, &format!("{tag} pick {step}")).linked(0, "FalseValue", sub, 0).linked(0, "TrueValue", val, val_out).linked(1, "Bool", less, 0).out(0, "S32"))?;
    move_int_plug_to_group5(a, pick, sub, "FalseValue")?;
    move_int_plug_to_group5(a, pick, val, "TrueValue")?;
    Ok(pick)
}

fn remainder(a: &mut Ainb, tag: &str, val: usize, val_out: i16) -> Res<usize> {
    let mut at: (usize, i16) = (val, val_out);
    for step in REDUCE {
        at = (reduce_step(a, tag, at.0, at.1, step)?, 0);
    }
    Ok(at.0)
}

struct Slot<'a> {
    tag: String,
    lit: &'a str,
    dark: &'a str,
    idx: i32,
    scale: f32,
    spot: usize,
    pos_node: usize,
}

fn sleep(a: &mut Ainb, tag: &str, key: &str, idx: Option<i32>) -> Res<usize> {
    let k: Vec<u8> = str_bytes(a, key);
    a.add_node(
        &Spec::node(SLEEP, tag)
            .prop(1, "ExecuteEveryFrame", flag(false))
            .prop(1, "IsForeachActor", flag(idx.is_none()))
            .constant(0, "Index", s32_bytes(idx.unwrap_or(0)))
            .constant(3, "Key", k),
    )
}

fn show(a: &mut Ainb, s: &Slot, on: &str, off: &str) -> Res<usize> {
    let tag: String = format!("{} {on}", s.tag);
    let (key, bone): (Vec<u8>, Vec<u8>) = (str_bytes(a, on), str_bytes(a, BONE));
    let wake: usize = a.add_node(
        &Spec::node(WAKE, &format!("{tag} wake"))
            .prop(1, "ExecuteEveryFrame", flag(true))
            .prop(1, "IsForeachActor", flag(false))
            .constant(0, "Index", s32_bytes(s.idx))
            .constant(3, "Key", key.clone())
            .linked(4, "Pos", s.pos_node, 0)
            .constant(4, "Scale", vec3_bytes(s.scale, s.scale, s.scale))
            .idle_ptr("OverwriteParam", OVER)
            .idle_ptr("Rot", MAT33),
    )?;
    feed(a, s.pos_node, wake, "Translation")?;
    let bind: usize = a.add_node(
        &Spec::node(BIND_HOLDER, &format!("{tag} bind"))
            .prop(1, "ExecuteEveryFrame", flag(true))
            .constant(0, "ActorHolderIndex", s32_bytes(s.idx))
            .constant(3, "ActorHolderKey", key)
            .constant(3, "BindBoneName", bone)
            .constant(4, "RotOffset", vec3_bytes(0.0, 0.0, 0.0))
            .linked(4, "TransOffset", s.spot, 0),
    )?;
    feed(a, s.spot, bind, "Result")?;
    let other: usize = sleep(a, &format!("{tag} other sleep"), off, Some(s.idx))?;
    par(a, &format!("{tag} show"), &[wake, bind, other])
}

fn hide(a: &mut Ainb, s: &Slot) -> Res<usize> {
    let lit: usize = sleep(a, &format!("{} lit sleep", s.tag), s.lit, Some(s.idx))?;
    let dark: usize = sleep(a, &format!("{} dark sleep", s.tag), s.dark, Some(s.idx))?;
    par(a, &format!("{} hide", s.tag), &[lit, dark])
}

fn at_most(a: &mut Ainb, tag: &str, src: (usize, i16), limit: i32, yes: usize, no: usize) -> Res<usize> {
    let sel: usize = a.add_node(
        &Spec::node(LE_SEL, tag)
            .prop(1, "NoChangeWhenChildIsBusy", flag(false))
            .prop(1, "SelectChildOnEnterOnly", flag(false))
            .linked(0, "S32", src.0, src.1)
            .constant(0, "S32Base", s32_bytes(limit))
            .kid(yes, "if_true")
            .kid(no, "if_false"),
    )?;
    move_int_plug_to_group5(a, sel, src.0, "S32")?;
    Ok(sel)
}

fn slot_gate(a: &mut Ainb, s: &Slot, max: (usize, i16), now: (usize, i16), limit: i32) -> Res<usize> {
    let lit: usize = show(a, s, s.lit, s.dark)?;
    let dark: usize = show(a, s, s.dark, s.lit)?;
    let none: usize = hide(a, s)?;
    let lost: usize = at_most(a, &format!("{} lost", s.tag), max, limit, none, dark)?;
    at_most(a, &format!("{} gate", s.tag), now, limit, lost, lit)
}

fn sleep_every(a: &mut Ainb, tag: &str) -> Res<usize> {
    let mut kids: Vec<usize> = Vec::with_capacity(KEYS.len());
    for (key, ..) in KEYS {
        kids.push(sleep(a, &format!("{tag} {key}"), key, None)?);
    }
    par(a, tag, &kids)
}

fn found_gate(a: &mut Ainb, gate_flag: &str, shown: usize) -> Res<usize> {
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
    let hidden: usize = sleep_every(a, "ootrr hp not found sleep")?;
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
    let max_rem: usize = remainder(&mut a, "ootrr hp max rem", life, 0)?;
    let now_rem: usize = remainder(&mut a, "ootrr hp now rem", life, 1)?;
    let mut slot_nodes: Vec<usize> = Vec::with_capacity((SMALL_SLOTS + TINY_SLOTS) as usize);
    for (row, y) in (0..).zip(SMALL_Y) {
        let at: usize = line(&mut a, &format!("ootrr hp small line {row}"), (life, 0), (row * PER_ROW + 1) * SMALL_HP, SMALL_HP, SMALL_STEP, (None, y))?;
        for i in row * PER_ROW..(row + 1) * PER_ROW {
            let tag: String = format!("ootrr hp small {i}");
            let spot: usize = along(&mut a, &tag, at, (i % PER_ROW) as f32 * SMALL_STEP)?;
            let s: Slot = Slot { tag, lit: SMALL_KEY, dark: SMALL_DARK_KEY, idx: i, scale: SMALL_SCALE, spot, pos_node: split };
            slot_nodes.push(slot_gate(&mut a, &s, (life, 0), (life, 1), (i + 1) * SMALL_HP - 1)?);
        }
    }
    let most: usize = larger(&mut a, "ootrr hp tiny count", max_rem, now_rem)?;
    let drops: [(i32, f32); 2] = [(SMALL_HP, TINY_Y[0]), ((PER_ROW + 1) * SMALL_HP, TINY_Y[1])];
    let tiny_y: usize = stepped(&mut a, "ootrr hp tiny height", (life, 0), &drops, TINY_Y[2])?;
    let tiny_line: usize = line(&mut a, "ootrr hp tiny line", (most, 0), 1, TINY_HP, TINY_STEP, (Some(tiny_y), 0.0))?;
    for i in 0..TINY_SLOTS {
        let tag: String = format!("ootrr hp tiny {i}");
        let spot: usize = along(&mut a, &tag, tiny_line, i as f32 * TINY_STEP)?;
        let s: Slot = Slot { tag, lit: TINY_KEY, dark: TINY_DARK_KEY, idx: i, scale: TINY_SCALE, spot, pos_node: split };
        slot_nodes.push(slot_gate(&mut a, &s, (max_rem, 0), (now_rem, 0), i * TINY_HP)?);
    }
    let active: usize = par(&mut a, "ootrr hp active", &slot_nodes)?;
    let sleep_all: usize = sleep_every(&mut a, "ootrr hp sleep all")?;
    let lockon: usize = a.add_node(&switch("ootrr hp lockon", LOCKON_BOOL, active, sleep_all))?;
    let top: usize = match gate_flag {
        Some(f) => found_gate(&mut a, f, lockon)?,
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
    for class in [HEART_CLASS, DARK_CLASS] {
        let plain: Vec<Entry> = build_heart_pack(&heart_base, HEART_BASE, class)?;
        let mut own: Vec<String> = vec![actor_file(class)];
        let mut more: Vec<(&str, Node)> = Vec::new();
        let es: Vec<Entry> = if class == DARK_CLASS {
            own.push(dark::MODEL.to_string());
            more.push(("FmdbName", Node::Str(dark::FMDB.to_string())));
            look::wear(plain, class, dark::MODEL, dark::FMDB)?
        } else {
            plain
        };
        for f in own {
            let len: usize = sarc::get(&es, &f).ok_or(E::Format("enemy health bars: a heart pack lacks its own file"))?.data.len();
            m.sizes.push((f.clone(), file_size(rst, &near, &f, len)?));
        }
        let raw: Vec<u8> = sarc::write(&es)?;
        pack::packed(&mut m, class, &raw, heart_pid)?;
        pack::rows_by("enemy health bars", &mut t.info, &mut t.game, HEART_BASE, class, |own: i32| heap(own, heart_braw.len(), raw.len()), &more)?;
        pack::tags(&mut t.tag, HEART_BASE, class)?;
    }
    dark::stage(rf, rst, &mut m)?;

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
    use std::collections::BTreeSet as BS;

    use super::*;
    use crate::ainb::Input;
    use crate::pickup_pack::tag::{Table, TAG};
    use crate::settings::{Schema, Value, Vals};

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
        assert_eq!(util.write().unwrap(), sarc::get(&es, NAVI_UTILITY).unwrap().data);
        assert!(util.find_els(GET).into_iter().all(|i| util.in_str(i, "GameDataFullName") != Some(item::FLAG)));
        let slots: usize = (SMALL_SLOTS + TINY_SLOTS) as usize;
        assert_eq!(util.find_els(LIFE_BY_ACTOR).len(), 1);
        assert_eq!(util.find_els(SUB_S32).len(), 2 * REDUCE.len());
        assert_eq!(util.find_els(LE_SEL).len(), 2 * slots);
        assert_eq!(util.find_els(WAKE).len(), 2 * slots);
        assert_eq!(util.find_els(BIND_HOLDER).len(), 2 * slots);
        assert_eq!(util.find_els(SLEEP).len(), 4 * slots + KEYS.len());
        for (key, _, n, _) in KEYS {
            assert_eq!(util.find_els(WAKE).into_iter().filter(|i| util.in_str(*i, "Key") == Some(key)).count(), n as usize, "{key}");
        }
        assert_eq!(util.find_els(LESS_S32).len(), 2 * REDUCE.len() + 4 * (SMALL_Y.len() + 1) + 1 + (TINY_Y.len() - 1));
        for i in util.find_els(BIND_HOLDER) {
            let from: Input = util.input(4, util.find_in(i, 4, "TransOffset").unwrap()).unwrap();
            assert_eq!(util.el_name(from.src as usize), SUM);
            assert!(util.params[from.src as usize].group(0).iter().any(|p| p.a as usize == i && util.s(p.b) == "Result"));
        }
        let old: Ainb = Ainb::parse(&sarc::get(&sarc::parse(&navi_raw).unwrap(), NAVI_UTILITY).unwrap().data).unwrap();
        eprintln!("Navi graph: {} -> {} nodes, {util_len} bytes", old.els.len(), util.els.len());
    }

    #[test]
    fn feat_the_holder_keeps_a_dark_heart_at_the_place_of_every_bright_one() {
        let y: Byml = Byml::parse(&holder_param_bytes().unwrap()).unwrap();
        let hold = |key: &str| -> Node { y.root.get("ActorHoldSettings").and_then(|m| m.get(key)).unwrap().clone() };
        for (lit, dim, n) in [(SMALL_KEY, SMALL_DARK_KEY, SMALL_SLOTS), (TINY_KEY, TINY_DARK_KEY, TINY_SLOTS)] {
            let (a, b): (Node, Node) = (hold(lit), hold(dim));
            assert_eq!(a.get("ModelBindSettings"), b.get("ModelBindSettings"));
            assert_eq!((a.get("MaxActors"), b.get("MaxActors")), (Some(&Node::I32(n)), Some(&Node::I32(n))));
            assert_eq!(a.get("Actor").and_then(Node::as_str), Some("Work/Actor/Ootrr_HpHeart.engine__actor__ActorParam.gyml"));
            assert_eq!(b.get("Actor").and_then(Node::as_str), Some("Work/Actor/Ootrr_HpHeartDark.engine__actor__ActorParam.gyml"));
            for x in [&a, &b] {
                assert_eq!(x.get("IsAutoRecreate"), Some(&Node::Bool(true)));
                assert_eq!(x.get("ResidentTypeIfAlsoHolder"), Some(&Node::U32(KEPT_WITH_HOLDER)));
            }
        }
    }

    struct Bar<'a> {
        a: &'a Ainb,
        max: i32,
        now: i32,
        awake: BS<(String, i32)>,
        asleep: BS<(String, i32)>,
        binds: Vec<usize>,
    }

    impl Bar<'_> {
        fn number(&self, i: usize, name: &str) -> i32 {
            let x: Input = self.a.input(0, self.a.find_in(i, 0, name).unwrap()).unwrap();
            if x.src < 0 { self.a.in_s32(i, name).unwrap() } else { self.value(x.src as usize, x.plug) }
        }

        fn value(&self, i: usize, out: i16) -> i32 {
            match self.a.el_name(i) {
                LIFE_BY_ACTOR => [self.max, self.now][out as usize],
                SUB_S32 => self.number(i, "InputA") - self.number(i, "InputB"),
                PICK_S32 => self.number(i, if self.truth(i) { "TrueValue" } else { "FalseValue" }),
                n => panic!("{n} gives no number"),
            }
        }

        fn truth(&self, i: usize) -> bool {
            let ask: usize = self.a.input(1, self.a.find_in(i, 1, "Bool").unwrap()).unwrap().src as usize;
            assert_eq!(self.a.el_name(ask), LESS_S32);
            self.number(ask, "S32") < self.number(ask, "S32Base")
        }

        fn float(&self, i: usize, name: &str) -> f32 {
            let x: Input = self.a.input(2, self.a.find_in(i, 2, name).unwrap()).unwrap();
            if x.src < 0 {
                return f32::from_le_bytes([x.val[0], x.val[1], x.val[2], x.val[3]]);
            }
            let from: usize = x.src as usize;
            assert_eq!(self.a.el_name(from), PICK_F32);
            self.float(from, if self.truth(from) { "A" } else { "B" })
        }

        fn vector(&self, i: usize, name: &str) -> [f32; 3] {
            let x: Input = self.a.input(4, self.a.find_in(i, 4, name).unwrap()).unwrap();
            if x.src < 0 {
                return [0, 4, 8].map(|k| f32::from_le_bytes([x.val[k], x.val[k + 1], x.val[k + 2], x.val[k + 3]]));
            }
            let from: usize = x.src as usize;
            match self.a.el_name(from) {
                MAKE_VEC => ["X", "Y", "Z"].map(|k| self.float(from, k)),
                SUM => {
                    let (p, q): ([f32; 3], [f32; 3]) = (self.vector(from, "InputA"), self.vector(from, "InputB"));
                    [0, 1, 2].map(|k| p[k] + q[k])
                }
                n => panic!("{n} gives no vector"),
            }
        }

        fn run(&mut self, i: usize) {
            let kids: Vec<(usize, String)> = self.a.params[i].group(2).iter().map(|p| (p.a as usize, self.a.s(p.b).to_string())).collect();
            let name: String = self.a.el_name(i).to_string();
            if name == LE_SEL {
                let way: &str = if self.number(i, "S32") <= self.number(i, "S32Base") { "if_true" } else { "if_false" };
                return self.run(kids.iter().find(|k| k.1 == way).unwrap().0);
            }
            let slot = |a: &Ainb| -> (String, i32) { (a.in_str(i, "Key").unwrap().to_string(), a.in_s32(i, "Index").unwrap()) };
            match name.as_str() {
                WAKE => assert!(self.awake.insert(slot(self.a))),
                SLEEP => assert!(self.asleep.insert(slot(self.a))),
                BIND_HOLDER => self.binds.push(i),
                _ => {
                    assert_eq!(self.a.el_type(i), PARALLEL);
                    kids.iter().for_each(|k| self.run(k.0));
                }
            }
        }
    }

    fn shown(a: &Ainb, active: usize, now: i32, max: i32) -> [usize; 4] {
        let mut b: Bar = Bar { a, max, now, awake: BS::new(), asleep: BS::new(), binds: Vec::new() };
        b.run(active);
        assert!(b.awake.is_disjoint(&b.asleep), "{now}/{max}");
        assert_eq!(b.awake.len() + b.asleep.len(), KEYS.iter().map(|k| k.2 as usize).sum::<usize>(), "{now}/{max}: every heart is told what to do");
        KEYS.map(|(key, ..)| b.awake.iter().filter(|s| s.0 == key).count())
    }

    #[test]
    fn feat_bright_hearts_show_the_health_left_and_dark_hearts_the_health_lost() {
        let Some(dir) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let base: Vec<Entry> = sarc::parse(&rf.read_zs(NAVI_PACK).unwrap()).unwrap();
        let a: Ainb = Ainb::parse(&patch_navi_utility(&sarc::get(&base, NAVI_UTILITY).unwrap().data, None).unwrap()).unwrap();
        let lockon: usize = a.params[UPDATE_PAR].group(2).last().unwrap().a as usize;
        let active: usize = a.params[lockon].group(2).iter().map(|p| p.a as usize).max_by_key(|k| a.params[*k].group(2).len()).unwrap();
        let want: [((i32, i32), [usize; 4]); 17] = [
            ((2, 2), [0, 0, 1, 0]),
            ((1, 2), [0, 0, 1, 0]),
            ((10, 10), [0, 0, 3, 0]),
            ((6, 10), [0, 0, 2, 1]),
            ((2, 10), [0, 0, 1, 2]),
            ((40, 40), [2, 0, 0, 0]),
            ((34, 40), [1, 1, 4, 0]),
            ((10, 40), [0, 2, 3, 0]),
            ((100, 100), [5, 0, 0, 0]),
            ((40, 100), [2, 3, 0, 0]),
            ((8, 100), [0, 5, 2, 0]),
            ((36, 36), [1, 0, 4, 0]),
            ((20, 36), [1, 0, 0, 4]),
            ((19, 36), [0, 1, 5, 0]),
            ((10, 36), [0, 1, 3, 1]),
            ((200, 200), [10, 0, 0, 0]),
            ((0, 10), [0, 0, 0, 3]),
        ];
        for ((now, max), hearts) in want {
            assert_eq!(shown(&a, active, now, max), hearts, "{now}/{max}");
        }
        for max in 1..220 {
            for now in 0..=max {
                let [big, big_dark, tiny, tiny_dark]: [usize; 4] = shown(&a, active, now, max);
                assert_eq!((big, tiny), ((now / 20) as usize, ((now % 20 + 3) / 4) as usize), "{now}/{max}: the bright hearts are the health left");
                assert_eq!(big + big_dark, (max / 20) as usize, "{now}/{max}");
                assert_eq!(tiny + tiny_dark, tiny.max(((max % 20 + 3) / 4) as usize), "{now}/{max}");
            }
        }
    }

    struct Heart {
        big: bool,
        lit: bool,
        idx: i32,
        at: [f32; 3],
    }

    fn rows_shown(a: &Ainb, active: usize, now: i32, max: i32) -> Vec<Vec<Heart>> {
        let mut b: Bar = Bar { a, max, now, awake: BS::new(), asleep: BS::new(), binds: Vec::new() };
        b.run(active);
        let mut all: Vec<Heart> = Vec::new();
        for i in &b.binds {
            let (key, idx): (&str, i32) = (a.in_str(*i, "ActorHolderKey").unwrap(), a.in_s32(*i, "ActorHolderIndex").unwrap());
            assert!(b.awake.contains(&(key.to_string(), idx)));
            all.push(Heart { big: [SMALL_KEY, SMALL_DARK_KEY].contains(&key), lit: [SMALL_KEY, TINY_KEY].contains(&key), idx, at: b.vector(*i, "TransOffset") });
        }
        assert_eq!(all.len(), b.awake.len());
        all.sort_by(|p, q| q.at[1].total_cmp(&p.at[1]).then(q.big.cmp(&p.big)).then(p.idx.cmp(&q.idx)));
        let mut rows: Vec<Vec<Heart>> = Vec::new();
        for h in all {
            match rows.last_mut() {
                Some(r) if r[0].at[1] == h.at[1] => r.push(h),
                _ => rows.push(vec![h]),
            }
        }
        rows
    }

    #[test]
    fn feat_the_hearts_stand_in_centred_lines_from_left_to_right() {
        const SMALL_WIDE: f32 = 0.135;
        const TINY_WIDE: f32 = 0.090;
        let Some(dir) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let base: Vec<Entry> = sarc::parse(&rf.read_zs(NAVI_PACK).unwrap()).unwrap();
        let a: Ainb = Ainb::parse(&patch_navi_utility(&sarc::get(&base, NAVI_UTILITY).unwrap().data, None).unwrap()).unwrap();
        let lockon: usize = a.params[UPDATE_PAR].group(2).last().unwrap().a as usize;
        let active: usize = a.params[lockon].group(2).iter().map(|p| p.a as usize).max_by_key(|k| a.params[*k].group(2).len()).unwrap();
        let near = |p: f32, q: f32| -> bool { (p - q).abs() < 1e-5 };
        for n in 1..=PER_ROW {
            for (hp, step) in [(n * TINY_HP - 1, TINY_STEP), (n * SMALL_HP, SMALL_STEP)] {
                let rows: Vec<Vec<Heart>> = rows_shown(&a, active, hp, hp);
                assert_eq!(rows.len(), 1, "{hp}");
                assert_eq!(rows[0].len(), n as usize, "{hp}");
                for (i, h) in rows[0].iter().enumerate() {
                    assert!(near(h.at[0], (i as f32 - (n - 1) as f32 / 2.0) * step) && near(h.at[1], SMALL_Y[0]), "{hp}: {:?}", h.at);
                }
            }
        }
        let heights: [((i32, i32), &[(bool, f32)]); 9] = [
            ((2, 9), &[(false, TINY_Y[0])]),
            ((19, 19), &[(false, TINY_Y[0])]),
            ((40, 40), &[(true, SMALL_Y[0])]),
            ((8, 40), &[(true, SMALL_Y[0]), (false, TINY_Y[1])]),
            ((34, 40), &[(true, SMALL_Y[0]), (false, TINY_Y[1])]),
            ((21, 21), &[(true, SMALL_Y[0]), (false, TINY_Y[1])]),
            ((110, 110), &[(true, SMALL_Y[0]), (false, TINY_Y[1])]),
            ((130, 130), &[(true, SMALL_Y[0]), (true, SMALL_Y[1]), (false, TINY_Y[2])]),
            ((200, 200), &[(true, SMALL_Y[0]), (true, SMALL_Y[1])]),
        ];
        for ((now, max), want) in heights {
            let got: Vec<(bool, f32)> = rows_shown(&a, active, now, max).iter().map(|r| (r[0].big, r[0].at[1])).collect();
            assert_eq!(got, want, "{now}/{max}");
        }
        for max in (1..=24).chain([36, 40, 48, 60, 70, 81, 99, 100, 101, 119, 120, 139, 140, 200, 219]) {
            for now in [max, max * 2 / 3, max / 2, 1, 0] {
                let rows: Vec<Vec<Heart>> = rows_shown(&a, active, now, max);
                for r in &rows {
                    let (step, wide): (f32, f32) = if r[0].big { (SMALL_STEP, SMALL_WIDE) } else { (TINY_STEP, TINY_WIDE) };
                    assert!(step > wide && r.len() <= PER_ROW as usize);
                    assert!(r.iter().all(|h| h.big == r[0].big && near(h.at[2], LINE_Z) && h.at[1] < 0.0), "{now}/{max}");
                    assert!(near(r[0].at[0], -r[r.len() - 1].at[0]), "{now}/{max}: centred");
                    for w in r.windows(2) {
                        assert!(w[1].idx == w[0].idx + 1 && near(w[1].at[0] - w[0].at[0], step), "{now}/{max}: left to right");
                        assert!(w[0].lit || !w[1].lit, "{now}/{max}: bright hearts on the left");
                    }
                }
                for w in rows.windows(2) {
                    let wide = |r: &[Heart]| -> f32 { if r[0].big { SMALL_WIDE } else { TINY_WIDE } };
                    assert!(w[0][0].at[1] - w[1][0].at[1] > (wide(&w[0]) + wide(&w[1])) / 2.0, "{now}/{max}: the rows are apart");
                }
            }
        }
    }

    #[test]
    fn feat_the_dark_heart_is_its_own_actor_in_its_own_model() {
        let Some(dir) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let rst: Rst = crate::rsizetable::load(&mut rf).unwrap();
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let old: Tables = Tables::load(&mut rf, &none).unwrap();
        let m: pack::Made = stage(&mut rf, &none, &rst, Mode::On).unwrap();
        let mut file = |p: &str| -> Vec<u8> { rf.zs.decompress(&m.outs.iter().find(|o| o.path == p).unwrap().z).unwrap() };
        let info: Byml = Byml::parse(&file(rows::ACTOR_INFO)).unwrap();
        let game: Byml = Byml::parse(&file(rows::GAME_ACTOR_INFO)).unwrap();
        let tag: Table = Table::parse(&file(TAG)).unwrap();
        for (class, model, fmdb) in [(HEART_CLASS, item::HEART_MODEL, look::PROJECT), (DARK_CLASS, dark::MODEL, dark::FMDB)] {
            let row: &Node = rows::need(&info, class, rows::ACTOR_INFO).unwrap();
            assert_eq!(row.get("FmdbName").and_then(Node::as_str), Some(fmdb));
            assert_eq!(row.get("ModelProjectName").and_then(Node::as_str), Some(look::PROJECT));
            assert!(rows::need(&game, class, rows::GAME_ACTOR_INFO).is_ok());
            assert_eq!(tag.tags_of(class), old.tag.tags_of(HEART_BASE));
            let es: Vec<Entry> = sarc::parse(&file(&pack_of(class))).unwrap();
            let y: Byml = Byml::parse(&sarc::get(&es, &actor_file(class)).unwrap().data).unwrap();
            let comps: &Node = y.root.get("Components").unwrap();
            assert_eq!(comps.get("ModelInfoRef").and_then(Node::as_str), Some(format!("?{model}").as_str()));
            assert!(STRIP_COMPS.iter().all(|c| comps.get(c).is_none()));
            let mi: Byml = Byml::parse(&sarc::get(&es, model).unwrap().data).unwrap();
            assert_eq!(mi.root.get("FmdbName").and_then(Node::as_str), Some(fmdb));
            for p in [actor_file(class), pack_of(class)] {
                assert!(m.sizes.iter().any(|s| s.0 == p), "{p}");
            }
        }
        for p in [dark::MODEL.to_string(), dark::file()] {
            assert!(m.sizes.iter().any(|s| s.0 == p), "{p}");
        }
        for p in dark::sources().iter().chain([&pack_of(HEART_BASE)]) {
            assert!(m.outs.iter().all(|o| o.path != *p), "{p} stays the game's own");
        }
        assert_eq!(rows::own_heap(&info, NAVI).unwrap(), rows::own_heap(&old.info, NAVI).unwrap() + NAVI_HEAP_EXTRA);
        assert_eq!(rows::need(&info, HEART_BASE, rows::ACTOR_INFO).unwrap(), rows::need(&old.info, HEART_BASE, rows::ACTOR_INFO).unwrap());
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
        assert_eq!(a.els.len(), on.els.len() + KEYS.len() + 3);
        assert_eq!(a.find_els(SLEEP).len(), on.find_els(SLEEP).len() + KEYS.len());
        let kids = |g: &Ainb, i: usize| -> Vec<usize> { g.params[i].group(2).iter().map(|p| p.a as usize).collect() };
        let gate: usize = *kids(&a, UPDATE_PAR).last().unwrap();
        let lockon: usize = *kids(&on, UPDATE_PAR).last().unwrap();
        assert_eq!(a.el_type(gate), on.el_type(lockon));
        let (branches, was): (Vec<usize>, Vec<usize>) = (kids(&a, gate), kids(&on, lockon));
        assert_eq!(branches.len(), 2);
        assert_eq!(branches[0], lockon, "found: the lock-on selector");
        assert_eq!(kids(&a, lockon), was, "the lock-on selector is the always-on one");
        assert!(!was.contains(&branches[1]), "not found: its own sleep node");
        assert_eq!(kids(&a, branches[1]).iter().filter(|i| a.el_name(**i) == SLEEP).count(), KEYS.len());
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
