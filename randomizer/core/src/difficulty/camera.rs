use crate::ainb::build::{NIn, Spec, Src, CONST, IDLE as IDLE_IN, PTR};
use crate::ainb::{audit, graft, root, Ainb, Attachment as Att, Plug};
use crate::byml::{Byml, Node};
use crate::difficulty::backup::IDLE;
use crate::difficulty::camera_sets::{self, Set, V};
use crate::difficulty::hook::{both, flag, switch, SWITCH};
use crate::difficulty::spawn::{BB_HEAD, BB_PLAIN, BB_S32, BB_SIZES, BB_TYPES, CHECK, CONJUNCTION, GET_S32, LESS_S32, LOCAL, MASK, PARALLEL, SET_S32, U32};
use crate::error::{Error, Res};
use crate::pickup_pack::rows;
use crate::qol::{edit_zs, Have};
use crate::romfs::Romfs as Rf;
use crate::rsizetable::{self as rst, Rst};
use crate::sarc::{self, Entry as E};
use crate::staging::Out;

pub const SETTING: &str = "camera_zoom";
pub const NUM: u16 = 700;

pub const PACK: &str = camera_sets::PACK;
pub const GRAPH: &str = "AI/PlayerCamera.root.ainb";
pub const ACTOR: &str = "PlayerCamera";
pub const ACTOR_INFO: &str = rows::ACTOR_INFO;
pub const MODE_KEY: &str = "OotrrCameraMode";
pub const READY_KEY: &str = "OotrrCameraReady";
pub const SWITCHER: &str = "ExecutePlayerCameraSwitcher";
pub const CHASE: &str = "ExecutePlayerCameraChase";
pub const EQUAL_S32: &str = "QueryMathEqualS32";
pub const INVERT: &str = "QueryInvertBool";
pub const NORMAL: &str = "Normal";
pub const TEMPLATE: &str = "CliffHoldBack";
pub const NAMES: [&str; 4] = ["Name", "Name_Child", "Name_Child_Wide", "Name_Wide"];
pub const ROOT_KIDS: usize = 4;
pub const HEAP_EXTRA: i32 = 0x20000;
pub const SIZE_MARGIN: u64 = 0x4000;

pub const TRIGS: [&str; 16] = ["TrigA", "TrigB", "TrigDown", "TrigL", "TrigLeft", "TrigLSPush", "TrigMinus", "TrigPlus", "TrigR", "TrigRight", "TrigRSPush", "TrigUp", "TrigX", "TrigY", "TrigZL", "TrigZR"];
pub const LS: usize = 5;
pub const RS: usize = 10;
pub const STR: usize = 3;
pub const STR_IN: usize = 16;
pub const FLAGS_AT: usize = 8;

pub const EAR_PACK: &str = "Pack/Actor/EventCamera.pack.zs";
pub const EAR: &str = "Target";
pub const EAR_FILE: &str = "Sound/Listener/Target.alto__ListenerParam.bgyml";
pub const EAR_REF: &str = "Work/Sound/Listener/Target.alto__ListenerParam.gyml";
pub const LISTENER: &str = "Component/GameListenerParam/PlayerCamera.game__component__GameListenerParam.bgyml";
pub const LISTENS: &str = "UseListenerParams";
pub const PRESET_ATT: &str = "ListenerChangePresetAttachment";
pub const PRESET: &str = "PresetName";

pub const LOCK_PLUGS: [&str; 7] = ["LockOn", "ForceLockOn", "SituationLockOn", "SituationLockOnManual", "LockOnHuge", "SituationLockOnHuge", "SituationLockOnManualHuge"];
pub const LEAD: [&str; 4] = ["Crawl", "Crawl", "", ""];

pub const FIRST_NAME: &str = "Near";
pub const FIRST_CHILD: &str = "LatNear";
pub const NORTH_NAME: &str = "RadiusFar";
pub const NORTH_CHILD: &str = "LatFar";

pub const FIRST_IN: f32 = -35.0;
pub const FIRST_OUT: f32 = 55.0;
pub const OVER_IN: f32 = 60.0;
pub const OVER_OUT: f32 = 47.0;
pub const ARM_LOW: f32 = -25.0;
pub const ARM_HIGH: f32 = 45.0;

pub const USUAL_AT: i32 = 0;
pub const LEAD_AT: i32 = 1;
pub const FIRST_AT: i32 = 2;
pub const OVER_AT: i32 = 3;
pub const UNREADY: i32 = -1;

pub const CAMERA: &str = "QueryCameraGetCameraParamater";
pub const SUB: &str = "QueryMathSubVector3f";
pub const NORMALIZE: &str = "QueryMathNormalizeVector";
pub const PARTS_OF: &str = "QueryMathVector3fGetElements";
pub const LESS: &str = "QueryMathLessF32";
pub const LESS_EQUAL: &str = "QueryMathLessOrEqualF32";
pub const FORWARD: &str = "QueryCameraGetGameCameraDirectionZ";
pub const EVENT: &str = "QueryIsPlayingMainEvent";

const F32: usize = 2;
const VEC: usize = 4;
const CAMERA_AT: i16 = 0;
const CAMERA_POS: i16 = 1;
const Y: i16 = 1;

pub const OVER_LAT: f32 = 55.0;
pub const OVER_LOW: f32 = 45.0;
pub const OVER_HIGH: f32 = 65.0;
pub const OVER_RADIUS: f32 = 22.0;
pub const OVER_NEAR: f32 = 12.0;
pub const OVER_FAR: f32 = 30.0;
pub const OVER_FOV_HIGH: f32 = 42.0;
pub const OVER_FOV_LOW: f32 = 36.0;
pub const EYE_PITCH: f32 = 60.0;
pub const SWITCH_RATE: f32 = 0.5;

const OVER: [(&str, V); 16] = [
    ("Lat", V::F(OVER_LAT)),
    ("LatMin", V::F(OVER_LOW)),
    ("LatMax", V::F(OVER_HIGH)),
    ("LatLimitMin", V::F(OVER_LOW)),
    ("LatLimitMax", V::F(OVER_HIGH)),
    ("ShieldControlLatMin", V::F(OVER_LOW)),
    ("ShieldControlLatMax", V::F(OVER_HIGH)),
    ("Radius", V::F(OVER_RADIUS)),
    ("RadiusMin", V::F(OVER_NEAR)),
    ("RadiusMax", V::F(OVER_FAR)),
    ("LatStickScale", V::F(1.0)),
    ("Fovy", V::F(OVER_FOV_HIGH)),
    ("FovyLookUp", V::F(OVER_FOV_LOW)),
    ("LatStartLookUp", V::F(OVER_HIGH)),
    ("LatEndLookUp", V::F(OVER_LOW)),
    ("OffsetYExtraOnLookUp", V::F(0.0)),
];

const HOLD: [(&str, V); 5] = [
    ("IsCameraResetTrigOnly", V::B(true)),
    ("LngCus", V::F(0.0)),
    ("LngCusSpeedEffect", V::F(0.0)),
    ("LngLimitAngleDegree", V::F(-1.0)),
    ("LngStickScale", V::F(0.0)),
];

const FAST: [(&str, V); 3] = [("Connect", V::Scale(SWITCH_RATE)), ("ConnectFromVariation", V::Scale(SWITCH_RATE)), ("ConnectIndoor", V::Scale(SWITCH_RATE))];

const EYE: [(&str, V); 8] = [
    ("LatMin", V::F(-EYE_PITCH)),
    ("LatMax", V::F(EYE_PITCH)),
    ("LatLimitMin", V::F(-EYE_PITCH)),
    ("LatLimitMax", V::F(EYE_PITCH)),
    ("LngLimitAngleDegree", V::F(-1.0)),
    ("LatStickScale", V::F(1.0)),
    ("LngStickScale", V::F(1.0)),
    ("IsFirstReset", V::B(false)),
];

const fn join<const N: usize>(parts: &[&[(&'static str, V)]]) -> [(&'static str, V); N] {
    let mut out: [(&str, V); N] = [("", V::F(0.0)); N];
    let mut n: usize = 0;
    let mut p: usize = 0;
    while p < parts.len() {
        let mut i: usize = 0;
        while i < parts[p].len() {
            out[n] = parts[p][i];
            n += 1;
            i += 1;
        }
        p += 1;
    }
    assert!(n == N);
    out
}

const OVER_HOLD: [(&str, V); 24] = join(&[&OVER, &HOLD, &FAST]);
const EYE_FAST: [(&str, V); 11] = join(&[&EYE, &FAST]);

pub const SETS: [Set; 4] = [
    Set { name: FIRST_NAME, base: "Crawl", keys: &EYE_FAST },
    Set { name: FIRST_CHILD, base: "Crawl", keys: &EYE_FAST },
    Set { name: NORTH_NAME, base: "Normal", keys: &OVER_HOLD },
    Set { name: NORTH_CHILD, base: "Normal_Child", keys: &OVER_HOLD },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mode {
    pub sets: [&'static str; 4],
    pub lead: i32,
    pub high: bool,
}

pub const FIRST: Mode = Mode { sets: [FIRST_NAME, FIRST_CHILD, "", ""], lead: 1, high: false };
pub const NORTH: Mode = Mode { sets: [NORTH_NAME, NORTH_CHILD, "", ""], lead: 0, high: true };
pub const MODES: [Mode; 2] = [FIRST, NORTH];

pub const NOTE: &str = "Camera zoom: tilt the right stick past looking up to see through Link's eyes, or high above him for an overhead view that holds its heading. Click the right stick to leave first-person, and Z-targeting stays high above. Aiming, climbing, swimming, horse riding, cutscenes and indoor rooms keep their usual view. Experimental.";

pub fn sine(degrees: f32) -> f32 {
    degrees.to_radians().sin()
}

fn name(n: &str) -> String {
    format!("ootrr camera zoom {n}")
}

fn route(a: &mut Ainb, from: usize, to: usize, out: &str, input: &str) -> Res<()> {
    let want: u32 = a.pool.add(input);
    let label: u32 = a.pool.add(out);
    let at: usize = a
        .params
        .get(to)
        .ok_or(Error::Format("camera zoom: no such reader"))?
        .group(0)
        .iter()
        .position(|p| p.a as usize == from && p.b == want)
        .ok_or(Error::Format("camera zoom: the reader does not have that link"))?;
    a.params[to].remove_plug(0, at)?;
    let n: usize = a.params.get(from).ok_or(Error::Format("camera zoom: no such source"))?.pl[0][0] as usize;
    a.params[from].add_plug(0, n, Plug { a: to as u32, b: label, extra: Vec::new() })
}

fn checker<'a>(seed: &'a str, mask: usize, at: i16, read: usize) -> Spec<'a> {
    let mut s: Spec = Spec::query(CHECK, seed);
    s.ins.push(NIn { k: PTR, name: "ControllerTrigMask", class: U32, src: Src::Link(mask, at) });
    for (i, n) in TRIGS.iter().enumerate() {
        s = if i == read { s.out(1, n) } else { s.spare(1, n) };
    }
    s
}

struct Keys {
    rows: Vec<Vec<[u8; 8]>>,
    values: Vec<Vec<u8>>,
}

fn read_keys(bb: &[u8]) -> Res<Keys> {
    let bad: Error = Error::Format("camera zoom: the blackboard is not the layout this edit reads");
    let head: &[u8] = bb.get(..BB_HEAD).ok_or(Error::Format("camera zoom: the blackboard is too short"))?;
    let mut rows: Vec<Vec<[u8; 8]>> = Vec::new();
    let mut values: Vec<Vec<u8>> = Vec::new();
    let mut seen: usize = 0;
    for t in 0..BB_TYPES {
        let n: usize = u16::from_le_bytes([head[t * 8], head[t * 8 + 1]]) as usize;
        let at: usize = u16::from_le_bytes([head[t * 8 + 2], head[t * 8 + 3]]) as usize;
        if n > 0 && at != seen {
            return Err(bad);
        }
        let mut mine: Vec<[u8; 8]> = Vec::new();
        for i in seen..seen + n {
            let r: &[u8] = bb.get(BB_HEAD + i * 8..BB_HEAD + i * 8 + 8).ok_or(Error::Format("camera zoom: a blackboard row is missing"))?;
            mine.push([r[0], r[1], r[2], r[3], r[4], r[5], r[6], r[7]]);
        }
        seen += n;
        rows.push(mine);
        values.push(Vec::new());
    }
    let base: usize = BB_HEAD + seen * 8;
    let mut off: usize = 0;
    for t in 0..BB_TYPES {
        let n: usize = rows[t].len() * BB_SIZES[t];
        if n > 0 && u16::from_le_bytes([head[t * 8 + 4], head[t * 8 + 5]]) as usize != off {
            return Err(Error::Format("camera zoom: the blackboard values are out of order"));
        }
        values[t] = bb.get(base + off..base + off + n).ok_or(Error::Format("camera zoom: the blackboard values are short"))?.to_vec();
        off += n;
    }
    if base + off != bb.len() {
        return Err(Error::Format("camera zoom: stray bytes after the blackboard"));
    }
    Ok(Keys { rows, values })
}

fn write_keys(k: &Keys) -> Vec<u8> {
    let mut head: Vec<u8> = Vec::new();
    let mut rows: Vec<u8> = Vec::new();
    let mut values: Vec<u8> = Vec::new();
    let mut index: u16 = 0;
    for t in 0..BB_TYPES {
        let mine: &[[u8; 8]] = &k.rows[t];
        let (at, offset): (u16, u16) = if index == 0 && mine.is_empty() { (0, 0) } else { (index, values.len() as u16) };
        head.extend_from_slice(&(mine.len() as u16).to_le_bytes());
        head.extend_from_slice(&at.to_le_bytes());
        head.extend_from_slice(&offset.to_le_bytes());
        head.extend_from_slice(&[0; 2]);
        for r in mine {
            rows.extend_from_slice(r);
        }
        values.extend_from_slice(&k.values[t]);
        index += mine.len() as u16;
    }
    [head, rows, values].concat()
}

fn add_keys(a: &mut Ainb, keys: &[(usize, &str)]) -> Res<()> {
    let mut k: Keys = read_keys(&a.bb)?;
    let notes: u32 = a.pool.add("");
    for (t, key_name) in keys {
        if *t >= BB_TYPES || BB_SIZES[*t] == 0 {
            return Err(Error::Format("camera zoom: that kind of local key is not supported"));
        }
        let w: u32 = a.pool.add(key_name);
        if k.rows.iter().flatten().any(|r| u32::from_le_bytes([r[0], r[1], r[2], r[3]]) & 0x3f_ffff == w) {
            return Err(Error::Msg(format!("camera zoom: the graph already has a local key {key_name}")));
        }
        let mut r: [u8; 8] = [0; 8];
        r[..4].copy_from_slice(&(w | BB_PLAIN).to_le_bytes());
        r[4..].copy_from_slice(&notes.to_le_bytes());
        k.rows[*t].push(r);
        k.values[*t].extend(std::iter::repeat_n(0u8, BB_SIZES[*t]));
    }
    a.bb = write_keys(&k);
    Ok(())
}

fn get_s32(a: &mut Ainb, seed: &str, key: &str) -> Res<usize> {
    let k: Vec<u8> = a.pool.add(key).to_le_bytes().to_vec();
    a.add_node(&Spec::query(GET_S32, seed).prop(0, "BlackboardType", LOCAL.to_le_bytes().to_vec()).prop(3, "BlackboardKey", k).out(0, "S32"))
}

fn set_s32<'a>(a: &mut Ainb, seed: &'a str, key: &str, once: bool) -> Spec<'a> {
    let k: Vec<u8> = a.pool.add(key).to_le_bytes().to_vec();
    Spec::node(SET_S32, seed)
        .prop(0, "BlackboardType", LOCAL.to_le_bytes().to_vec())
        .prop(1, "ExecuteOnce", flag(once))
        .prop(1, "IsIgnoreNotExistsError", flag(false))
        .prop(3, "BlackboardKey", k)
}

fn put(a: &mut Ainb, n: &str, key: &str, v: i32, once: bool) -> Res<usize> {
    let seed: String = name(n);
    let spec: Spec = set_s32(a, &seed, key, once).constant(0, "S32", v.to_le_bytes().to_vec());
    a.add_node(&spec)
}

fn is_s32(a: &mut Ainb, seed: &str, now: usize, v: i32) -> Res<usize> {
    a.add_node(&Spec::query(EQUAL_S32, seed).linked(0, "S32", now, 0).constant(0, "S32Base", v.to_le_bytes().to_vec()).out(1, "Bool"))
}

fn in_range(a: &mut Ainb, seed: &dyn Fn(&str) -> String, now: usize, lo: i32, hi: i32) -> Res<usize> {
    let below: usize = a.add_node(&Spec::query(LESS_S32, &seed("below")).linked(0, "S32", now, 0).constant(0, "S32Base", lo.to_le_bytes().to_vec()).out(1, "Bool"))?;
    let from: usize = a.add_node(&Spec::query(INVERT, &seed("from")).linked(1, "Bool", below, 0).out(1, "Bool"))?;
    let under: usize = a.add_node(&Spec::query(LESS_S32, &seed("under")).linked(0, "S32", now, 0).constant(0, "S32Base", hi.to_le_bytes().to_vec()).out(1, "Bool"))?;
    a.add_node(&Spec::query(CONJUNCTION, &seed("within")).linked(1, "ValueA", from, 0).linked(1, "ValueB", under, 0).out(1, "Result"))
}

fn click(a: &mut Ainb, seed: &dyn Fn(&str) -> String) -> Res<usize> {
    let user: u32 = a.pool.add("");
    let mask_seed: String = seed("mask");
    let spec: Spec = Spec::query(MASK, &mask_seed)
        .constant(0, "ControllerIndex", vec![0; 4])
        .idle(3, "ControllerUserName", user.to_le_bytes().to_vec())
        .out_ptr("ControllerHoldMask", U32)
        .spare_ptr("ControllerReleaseMask", U32)
        .spare_ptr("ControllerRepeatMask", U32)
        .out_ptr("ControllerTrigMask", U32)
        .spare_ptr("ControllerTrigWithRepeatMask", U32);
    let mask: usize = a.add_node(&spec)?;
    let held: usize = a.add_node(&checker(&seed("hold check"), mask, 0, LS))?;
    route(a, mask, held, "ControllerHoldMask", "ControllerTrigMask")?;
    let pressed: usize = a.add_node(&checker(&seed("press check"), mask, 3, RS))?;
    route(a, mask, pressed, "ControllerTrigMask", "ControllerTrigMask")?;
    let free: usize = a.add_node(&Spec::query(INVERT, &seed("left stick free")).linked(1, "Bool", held, LS as i16).out(1, "Bool"))?;
    a.add_node(&Spec::query(CONJUNCTION, &seed("click")).linked(1, "ValueA", pressed, RS as i16).linked(1, "ValueB", free, 0).out(1, "Result"))
}

fn set_name(a: &mut Ainb, el: usize, field: &str, v: &str) -> Res<()> {
    let g: usize = a.find_in(el, STR, field).ok_or_else(|| Error::Msg(format!("camera zoom: the chase copy has no {field}")))?;
    let w: u32 = a.pool.add(v);
    a.set_in_val(STR, g, &w.to_le_bytes())?;
    let fl: u32 = if v.is_empty() { IDLE_IN } else { CONST };
    let o: usize = g * STR_IN + FLAGS_AT;
    a.ins[STR].get_mut(o..o + 4).ok_or(Error::Format("camera zoom: input out of range"))?.copy_from_slice(&fl.to_le_bytes());
    Ok(())
}

fn hear_at(a: &mut Ainb, el: usize, preset: &str) -> Res<()> {
    let js: Vec<usize> = a.el_atts(el);
    let [j] = js.as_slice() else {
        return Err(Error::Format("camera zoom: a chase copy does not have one listener attachment"));
    };
    if a.att_name(*j) != PRESET_ATT {
        return Err(Error::Format("camera zoom: a chase copy's attachment is not the listener preset"));
    }
    a.set_att_str(*j, PRESET, preset)
}

fn chase_named(a: &Ainb, set: &str) -> Res<usize> {
    let hits: Vec<usize> = a.find_els(CHASE).into_iter().filter(|i| a.in_str(*i, NAMES[0]) == Some(set)).collect();
    match hits.as_slice() {
        [one] => Ok(*one),
        _ => Err(Error::Msg(format!("camera zoom: expected one {set} chase node, found {}", hits.len()))),
    }
}

pub fn normal_plug(a: &Ainb) -> Res<(usize, usize)> {
    let sws: Vec<usize> = a.find_els(SWITCHER);
    let [sw] = sws.as_slice() else {
        return Err(Error::Format("camera zoom: expected one camera switcher"));
    };
    let at: usize = a.params[*sw].group(2).iter().position(|p| a.s(p.b) == NORMAL).ok_or(Error::Format("camera zoom: the switcher has no Normal plug"))?;
    Ok((*sw, a.params[*sw].pl[2][1] as usize + at))
}

fn height(a: &mut Ainb, seed: &str, from: usize, out: &str) -> Res<usize> {
    let y: usize = a.add_node(&Spec::query(PARTS_OF, seed).linked(VEC, "Vector", from, 0).spare(F32, "f32_X").out(F32, "f32_Y").spare(F32, "f32_Z"))?;
    route(a, from, y, out, "Vector")?;
    Ok(y)
}

fn pitch(a: &mut Ainb) -> Res<usize> {
    let cam: usize = a.add_node(&Spec::query(CAMERA, &name("camera")).spare(F32, "Fovy").out(VEC, "CameraAt").out(VEC, "CameraPos").spare(VEC, "Up"))?;
    let sub: usize = a.add_node(&Spec::query(SUB, &name("back")).linked(VEC, "InputA", cam, CAMERA_POS).linked(VEC, "InputB", cam, CAMERA_AT).out(VEC, "Result"))?;
    route(a, cam, sub, "CameraPos", "InputA")?;
    route(a, cam, sub, "CameraAt", "InputB")?;
    let unit: usize = a.add_node(&Spec::query(NORMALIZE, &name("unit")).linked(VEC, "Vector3f", sub, 0).spare(F32, "Magnitude").out(VEC, "Vector3f"))?;
    route(a, sub, unit, "Result", "Vector3f")?;
    height(a, &name("pitch"), unit, "Vector3f")
}

fn forward(a: &mut Ainb) -> Res<usize> {
    let look: usize = a.add_node(&Spec::query(FORWARD, &name("forward")).out(VEC, "CameraForwardDirection"))?;
    height(a, &name("forward height"), look, "CameraForwardDirection")
}

fn compare(a: &mut Ainb, kind: &str, n: &str, y: usize, limit: f32) -> Res<usize> {
    a.add_node(&Spec::query(kind, &name(n)).linked(F32, "F32", y, Y).constant(F32, "F32Base", limit.to_le_bytes().to_vec()).out(1, "Bool"))
}

fn not(a: &mut Ainb, n: &str, x: usize) -> Res<usize> {
    a.add_node(&Spec::query(INVERT, &name(n)).linked(1, "Bool", x, 0).out(1, "Bool"))
}

fn all(a: &mut Ainb, n: &str, xs: &[usize]) -> Res<usize> {
    let (first, rest): (&usize, &[usize]) = xs.split_first().ok_or(Error::Format("camera zoom: nothing to join"))?;
    let mut at: usize = *first;
    for (i, x) in rest.iter().enumerate() {
        at = a.add_node(&Spec::query(CONJUNCTION, &name(&format!("{n} {i}"))).linked(1, "ValueA", at, 0).linked(1, "ValueB", *x, 0).out(1, "Result"))?;
    }
    Ok(at)
}

fn same_att(x: &Att, y: &Att) -> bool {
    x.hdr[..4] == y.hdr[..4] && x.hdr[8..] == y.hdr[8..] && x.blk[..56] == y.blk[..56] && [60, 68, 76, 84, 92].iter().all(|o| x.blk[*o..*o + 4] == y.blk[*o..*o + 4])
}

fn finish(a: &Ainb) -> Res<Vec<u8>> {
    let bad: Vec<String> = audit(a);
    if !bad.is_empty() {
        return Err(Error::Msg(format!("camera zoom: {}", bad.join(", "))));
    }
    let out: Vec<u8> = a.write()?;
    let back: Ainb = Ainb::parse(&out)?;
    let same_atts: bool = back.atts.len() == a.atts.len() && back.atts.iter().zip(&a.atts).all(|(x, y)| same_att(x, y));
    if back.write()? != out || back.bb != a.bb || back.params != a.params || back.props != a.props || back.ins != a.ins || back.outs != a.outs || back.qids != a.qids || !same_atts || back.att_idx != a.att_idx {
        return Err(Error::Format("camera zoom: the written graph does not read back"));
    }
    Ok(out)
}

pub fn patch_graph(raw: &[u8]) -> Res<Vec<u8>> {
    let src: Ainb = Ainb::parse(raw)?;
    let mut a: Ainb = src.clone();
    if !a.find_els(MASK).is_empty() || !a.find_els(EQUAL_S32).is_empty() {
        return Err(Error::Format("camera zoom: the camera graph is already patched"));
    }
    let top: usize = root(&a).ok_or(Error::Format("camera zoom: the camera graph has no root"))?;
    if a.el_type(top) != PARALLEL || a.params[top].group(2).len() != ROOT_KIDS {
        return Err(Error::Format("camera zoom: the camera root is not the four way parallel this edit was written for"));
    }
    let (sw, plug): (usize, usize) = normal_plug(&a)?;
    let normal: usize = a.params[sw].plugs[plug].a as usize;
    if a.el_name(normal) != CHASE || a.in_str(normal, NAMES[0]) != Some(NORMAL) {
        return Err(Error::Format("camera zoom: the Normal plug is not the game's own follow camera"));
    }
    let template: usize = chase_named(&src, TEMPLATE)?;
    add_keys(&mut a, &[(BB_S32, MODE_KEY), (BB_S32, READY_KEY)])?;
    let now: usize = get_s32(&mut a, &name("mode"), MODE_KEY)?;
    let values: [i32; 2] = [LEAD_AT, OVER_AT];
    let mut chain: usize = normal;
    let mut inside: Option<usize> = None;
    for (i, m) in MODES.iter().enumerate().rev() {
        let copy: usize = graft(&mut a, &src, &[template], &name(&format!("chase {}", i + 1)))?[0];
        for (n, v) in NAMES.iter().zip(m.sets) {
            set_name(&mut a, copy, n, v)?;
        }
        if m.high {
            hear_at(&mut a, copy, EAR)?;
        }
        let on: usize = is_s32(&mut a, &name(&format!("is {}", i + 1)), now, values[i] + m.lead)?;
        chain = a.add_node(&switch(&name(&format!("pick {}", i + 1)), on, copy, chain))?;
        if m.lead > 0 {
            let lead: usize = graft(&mut a, &src, &[template], &name(&format!("lead chase {}", i + 1)))?[0];
            for (n, v) in NAMES.iter().zip(LEAD) {
                set_name(&mut a, lead, n, v)?;
            }
            let lead_seed = |n: &str| name(&format!("lead {} {n}", i + 1));
            let in_lead: usize = in_range(&mut a, &lead_seed, now, values[i], values[i] + m.lead)?;
            chain = a.add_node(&switch(&lead_seed("pick"), in_lead, lead, chain))?;
            inside = Some(in_lead);
        }
    }
    a.params[sw].plugs[plug].a = chain as u32;
    let inside: usize = inside.ok_or(Error::Format("camera zoom: first-person has no lead-in"))?;
    for lock_name in LOCK_PLUGS {
        let at: usize = a.params[sw].group(2).iter().position(|p| a.s(p.b) == lock_name).ok_or_else(|| Error::Msg(format!("camera zoom: the switcher has no {lock_name} plug")))?;
        let lp: usize = a.params[sw].pl[2][1] as usize + at;
        let low: usize = a.params[sw].plugs[lp].a as usize;
        let tag = |n: &str| name(&format!("{lock_name} {n}"));
        let copy: usize = graft(&mut a, &src, &[template], &tag("chase"))?[0];
        for (n, v) in NAMES.iter().zip(NORTH.sets) {
            set_name(&mut a, copy, n, v)?;
        }
        hear_at(&mut a, copy, EAR)?;
        let on: usize = is_s32(&mut a, &tag("is"), now, OVER_AT)?;
        a.params[sw].plugs[lp].a = a.add_node(&switch(&tag("pick"), on, copy, low))? as u32;
    }
    let pick: usize = a.params[sw].plugs[plug].a as usize;
    if a.el_type(pick) != SWITCH || a.params[pick].group(2).len() != 2 {
        return Err(Error::Format("camera zoom: the walking plug does not start with the lead-in"));
    }
    let under: usize = a.params[pick].pl[2][1] as usize + 1;
    let inner_chain: usize = a.params[pick].plugs[under].a as usize;
    let g: &mut Ainb = &mut a;
    let ready: usize = get_s32(g, &name("ready"), READY_KEY)?;
    let y: usize = pitch(g)?;
    let fy: usize = forward(g)?;
    let usual: usize = is_s32(g, &name("usual"), now, USUAL_AT)?;
    let first: usize = is_s32(g, &name("first"), now, FIRST_AT)?;
    let over: usize = is_s32(g, &name("over"), now, OVER_AT)?;
    let usual_ready: usize = is_s32(g, &name("usual ready"), ready, USUAL_AT)?;
    let first_ready: usize = is_s32(g, &name("first ready"), ready, FIRST_AT)?;
    let over_ready: usize = is_s32(g, &name("over ready"), ready, OVER_AT)?;
    let low: usize = compare(g, LESS_EQUAL, "low", y, sine(FIRST_IN))?;
    let not_high: usize = compare(g, LESS, "not high", y, sine(OVER_IN))?;
    let high: usize = not(g, "high", not_high)?;
    let leave_over: usize = compare(g, LESS_EQUAL, "leave over", y, sine(OVER_OUT))?;
    let stay_over: usize = not(g, "stay over", leave_over)?;
    let leave_first: usize = compare(g, LESS_EQUAL, "leave first", fy, -sine(FIRST_OUT))?;
    let stay_first: usize = not(g, "stay first", leave_first)?;
    let arm_low: usize = compare(g, LESS_EQUAL, "arm low", y, sine(ARM_LOW))?;
    let arm_not_low: usize = not(g, "arm not low", arm_low)?;
    let arm_not_high: usize = compare(g, LESS, "arm not high", y, sine(ARM_HIGH))?;
    let seen_not_low: usize = compare(g, LESS, "seen not low", fy, -sine(ARM_LOW))?;
    let seen_high: usize = compare(g, LESS_EQUAL, "seen high", fy, -sine(ARM_HIGH))?;
    let seen_not_high: usize = not(g, "seen not high", seen_high)?;
    let unset: [usize; 3] = [not(g, "usual unset", usual_ready)?, not(g, "first unset", first_ready)?, not(g, "over unset", over_ready)?];
    let pressed: usize = click(g, &|n: &str| name(&format!("click {n}")))?;
    let rules: [(&str, &[usize], &str, i32); 7] = [
        ("enter first", &[usual, usual_ready, low], MODE_KEY, LEAD_AT),
        ("enter over", &[usual, usual_ready, high], MODE_KEY, OVER_AT),
        ("look out of first", &[first, first_ready, leave_first], MODE_KEY, USUAL_AT),
        ("tilt out of over", &[over, over_ready, leave_over], MODE_KEY, USUAL_AT),
        ("ready usual", &[usual, unset[0], arm_not_low, arm_not_high, seen_not_low, seen_not_high], READY_KEY, USUAL_AT),
        ("ready first", &[first, unset[1], stay_first], READY_KEY, FIRST_AT),
        ("ready over", &[over, unset[2], stay_over], READY_KEY, OVER_AT),
    ];
    let mut rest: usize = g.add_node(&Spec::node(IDLE, &name("idle")))?;
    for (n, xs, key, v) in rules.iter().rev() {
        let on: usize = all(g, n, xs)?;
        let set: usize = put(g, &format!("{n} set"), key, *v, false)?;
        rest = g.add_node(&switch(&name(&format!("{n} gate")), on, set, rest))?;
    }
    let playing: usize = g.add_node(&Spec::query(EVENT, &name("event")).out(1, "IsPlayingMainEvent").spare(3, "PlayingMainEventName"))?;
    let held: usize = g.add_node(&Spec::node(IDLE, &name("event idle")))?;
    rest = g.add_node(&switch(&name("event gate"), playing, held, rest))?;
    let out: usize = all(g, "click out of first", &[first, pressed])?;
    let click_set: usize = put(g, "click out of first set", MODE_KEY, USUAL_AT, false)?;
    rest = g.add_node(&switch(&name("click out of first gate"), out, click_set, rest))?;
    let shown: usize = g.add_node(&both(&name("shown"), inner_chain, rest))?;
    let start: usize = put(g, "start", READY_KEY, UNREADY, true)?;
    let walking: usize = g.add_node(&both(&name("walking"), start, shown))?;
    g.params[pick].plugs[under].a = walking as u32;
    let lead_set: usize = put(g, "step lead set", MODE_KEY, FIRST_AT, false)?;
    let lead_idle: usize = g.add_node(&Spec::node(IDLE, &name("step lead idle")))?;
    let lead_gate: usize = g.add_node(&switch(&name("step lead gate"), inside, lead_set, lead_idle))?;
    let blank: u32 = g.pool.add("");
    g.params[top].add_plug(2, ROOT_KIDS, Plug { a: lead_gate as u32, b: blank, extra: Vec::new() })?;
    finish(&a)
}

fn add_ear(pack: &mut Vec<E>, ear: &[u8]) -> Res<()> {
    if sarc::get(pack, EAR_FILE).is_some() {
        return Err(Error::Format("camera zoom: the camera pack already has the listener preset"));
    }
    let raw: Vec<u8> = sarc::get(pack, LISTENER).ok_or(Error::Format("camera zoom: the camera pack has no listener settings"))?.data.clone();
    let mut y: Byml = Byml::parse(&raw)?;
    let list: &mut Vec<Node> = y.root.get_mut(LISTENS).and_then(|n| n.as_arr_mut()).ok_or(Error::Format("camera zoom: the listener settings have no preset list"))?;
    if list.iter().any(|n| n.as_str() == Some(EAR_REF)) {
        return Err(Error::Format("camera zoom: the listener settings already list the preset"));
    }
    list.push(Node::Str(EAR_REF.to_string()));
    sarc::set(pack, LISTENER, y.write()?);
    sarc::set(pack, EAR_FILE, ear.to_vec());
    Ok(())
}

pub fn ear_of(rf: &mut Rf) -> Res<Vec<u8>> {
    let es: Vec<E> = sarc::parse(&rf.read_zs(EAR_PACK)?)?;
    Ok(sarc::get(&es, EAR_FILE).ok_or(Error::Format("camera zoom: the event camera pack has no Target listener preset"))?.data.clone())
}

pub fn patch_pack(raw: &[u8], ear: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<E> = sarc::parse(raw)?;
    let data: Vec<u8> = sarc::get(&es, GRAPH).ok_or(Error::Format("camera zoom: the camera pack has no camera graph"))?.data.clone();
    sarc::set(&mut es, GRAPH, patch_graph(&data)?);
    add_ear(&mut es, ear)?;
    let raw_t: Vec<u8> = sarc::get(&es, camera_sets::FILE).ok_or(Error::Format("camera zoom: the camera pack has no camera table"))?.data.clone();
    let t: Vec<u8> = camera_sets::add(&raw_t, &SETS)?;
    sarc::set(&mut es, camera_sets::FILE, t.clone());
    let have: Vec<String> = camera_sets::names(&t)?;
    for n in MODES.iter().flat_map(|m| m.sets).filter(|n| !n.is_empty()) {
        if !have.iter().any(|h| h == n) {
            return Err(Error::Msg(format!("camera zoom: a mode names the camera set {n}, which the camera table does not have")));
        }
    }
    sarc::write(&es)
}

pub fn heap_of(y: &Byml) -> Option<i32> {
    match rows::find(y, ACTOR)?.get(rows::HEAP)? {
        Node::I32(v) => Some(*v),
        Node::U32(v) => i32::try_from(*v).ok(),
        _ => None,
    }
}

pub fn grow_heap(raw: &[u8], extra: i32) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let old: i32 = heap_of(&y).ok_or(Error::Format("camera zoom: the actor table has no camera heap size"))?;
    let new: i32 = old.checked_add(extra).ok_or(Error::Format("camera zoom: the heap size does not fit"))?;
    let all: &mut Vec<Node> = y.root.as_arr_mut().ok_or(Error::Format("camera zoom: the actor table is not a row list"))?;
    let row: &mut Node = all.iter_mut().find(|r| rows::id(r) == Some(ACTOR)).ok_or(Error::Format("camera zoom: no camera row"))?;
    let v: Node = match row.get(rows::HEAP) {
        Some(Node::U32(_)) => Node::U32(new as u32),
        _ => Node::I32(new),
    };
    row.set(rows::HEAP, v);
    let out: Vec<u8> = y.write()?;
    if heap_of(&Byml::parse(&out)?) != Some(new) {
        return Err(Error::Format("camera zoom: the actor table does not read back"));
    }
    Ok(out)
}

pub fn play(rf: &mut Rf, have: Have) -> Res<Vec<Out>> {
    let ear: Vec<u8> = ear_of(rf)?;
    Ok(vec![edit_zs(rf, have, PACK, |raw| patch_pack(raw, &ear))?, edit_zs(rf, have, ACTOR_INFO, |raw| grow_heap(raw, HEAP_EXTRA))?])
}

pub fn scaled(entry: u32, old: usize, new: usize) -> Res<u32> {
    if old == 0 {
        return Err(Error::Format("camera zoom: an empty file has no size rule"));
    }
    let n: u64 = (entry as u64 * new as u64).div_ceil(old as u64) + SIZE_MARGIN;
    u32::try_from(rst::align(n)).map_err(|_| Error::Format("camera zoom: the size does not fit"))
}

pub fn play_size(rf: &mut Rf, t: &mut Rst) -> Res<usize> {
    let base: Rst = rst::load(rf)?;
    let raw: Vec<u8> = rf.read_zs(PACK)?;
    let was: Vec<E> = sarc::parse(&raw)?;
    let ear: Vec<u8> = ear_of(rf)?;
    let now: Vec<E> = sarc::parse(&patch_pack(&raw, &ear)?)?;
    if sarc::get(&now, EAR_FILE).is_some() && base.get(EAR_FILE).is_none() {
        return Err(Error::Format("camera zoom: the size table has no entry for the listener preset"));
    }
    let mut n: usize = 0;
    for f in [GRAPH, camera_sets::FILE, LISTENER] {
        let (a, b): (usize, usize) = (sarc::get(&was, f).map(|e| e.data.len()).unwrap_or(0), sarc::get(&now, f).map(|e| e.data.len()).unwrap_or(0));
        if b <= a {
            continue;
        }
        let e: u32 = base.get(f).ok_or_else(|| Error::Msg(format!("camera zoom: the size table has no {f}")))?;
        let want: u32 = scaled(e, a, b)?;
        if t.get(f).is_none_or(|cur| cur < want) {
            t.set_size(f, want)?;
            n += 1;
        }
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::build::LINKED;
    use crate::ainb::{Input, Param};
    use crate::difficulty::lottery::{find, Doc, Slot};

    fn game() -> Option<Rf> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
            return None;
        }
        Rf::open(&p).ok()
    }

    fn none(_p: &str) -> Option<Vec<u8>> {
        None
    }

    fn vanilla(rf: &mut Rf) -> Vec<u8> {
        sarc::get(&sarc::parse(&rf.read_zs(PACK).unwrap()).unwrap(), GRAPH).unwrap().data.clone()
    }

    fn graphs(rf: &mut Rf) -> (Ainb, Ainb) {
        let raw: Vec<u8> = vanilla(rf);
        (Ainb::parse(&raw).unwrap(), Ainb::parse(&patch_graph(&raw).unwrap()).unwrap())
    }

    fn graph_in(rf: &mut Rf, pack: &str, file: &str) -> Ainb {
        Ainb::parse(&sarc::get(&sarc::parse(&rf.read_zs(pack).unwrap()).unwrap(), file).unwrap().data).unwrap()
    }

    fn two(v: Vec<usize>) -> (usize, usize) {
        assert_eq!(v.len(), 2, "{v:?}");
        (v[0], v[1])
    }

    fn kids(a: &Ainb, i: usize) -> Vec<usize> {
        a.params[i].group(2).iter().map(|p| p.a as usize).collect()
    }

    fn kid_names(a: &Ainb, i: usize) -> Vec<String> {
        a.params[i].group(2).iter().map(|p| a.s(p.b).to_string()).collect()
    }

    fn reads(a: &Ainb, i: usize) -> Vec<usize> {
        let mut out: Vec<usize> = Vec::new();
        for k in 0..6 {
            for g in a.input_ids(i, k) {
                if let Some(x) = a.input(k, g).filter(|x| x.src >= 0) {
                    out.push(x.src as usize);
                }
            }
        }
        out
    }

    fn shape(a: &Ainb, i: usize) -> Vec<String> {
        let mut out: Vec<String> = vec![format!("{} role {} type {}", a.el_name(i), a.role(i), a.el_type(i))];
        let p: &Param = &a.params[i];
        for k in 0..6 {
            for g in p.pe[k][0] as usize..p.pe[k][0] as usize + p.pe[k][1] as usize {
                out.push(format!("p{k} {}", a.prop_name(k, g).unwrap_or("?")));
            }
        }
        for k in 0..6 {
            for g in a.input_ids(i, k) {
                let x: Input = a.input(k, g).unwrap();
                out.push(format!("i{k} {}", a.s(x.name)));
            }
        }
        for k in 0..6 {
            let sz: usize = if k == 5 { 8 } else { 4 };
            for g in p.ioe[k][2] as usize..p.ioe[k][2] as usize + p.ioe[k][3] as usize {
                let w: u32 = u32::from_le_bytes(a.outs[k][g * sz..g * sz + 4].try_into().unwrap());
                out.push(format!("o{k} {}", a.s(w & 0x3fff_ffff)));
            }
        }
        out
    }

    fn value(t: &[u8], set: &str, k: &str) -> Option<V> {
        let d: Doc = Doc::open(t).unwrap();
        let top: Vec<(String, Slot)> = d.map(d.root().unwrap()).unwrap();
        let p: Vec<(String, Slot)> = d.map(find(&top, camera_sets::PARAMS).unwrap()).unwrap();
        let s: Slot = find(&p, set)?;
        let x: Slot = find(&d.map(s).unwrap(), k)?;
        match x.ty {
            0xD2 => Some(V::F(f32::from_bits(x.val))),
            0xD0 => Some(V::B(x.val != 0)),
            _ => None,
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    struct World {
        mode: i32,
        ready: i32,
        pitch: f32,
        seen: f32,
        click: bool,
        left: bool,
        event: bool,
    }

    fn at(mode: i32, pitch: f32) -> World {
        World { mode, ready: mode, pitch, seen: pitch, click: false, left: false, event: false }
    }

    fn input(g: &Ainb, i: usize, k: usize, n: &str) -> Input {
        g.input(k, g.find_in(i, k, n).unwrap()).unwrap()
    }

    fn int(g: &Ainb, i: usize, w: &World) -> i32 {
        assert_eq!(g.el_name(i), GET_S32);
        match g.prop_str(i, "BlackboardKey").unwrap() {
            MODE_KEY => w.mode,
            READY_KEY => w.ready,
            k => panic!("{k}"),
        }
    }

    fn tilt(g: &Ainb, i: usize, w: &World) -> f32 {
        assert_eq!(g.el_name(i), PARTS_OF);
        let from: usize = reads(g, i)[0];
        match g.el_name(from) {
            FORWARD => -sine(w.seen),
            NORMALIZE => {
                let sub: usize = reads(g, from)[0];
                assert_eq!(g.el_name(sub), SUB);
                let (a, b): (Input, Input) = (input(g, sub, VEC, "InputA"), input(g, sub, VEC, "InputB"));
                assert_eq!(a.src, b.src);
                assert_eq!(g.el_name(a.src as usize), CAMERA);
                assert_eq!((a.plug, b.plug), (CAMERA_POS, CAMERA_AT), "position minus target");
                sine(w.pitch)
            }
            n => panic!("{n}"),
        }
    }

    fn truth(g: &Ainb, i: usize, w: &World) -> bool {
        let via = |n: &str| -> bool {
            let x: Input = input(g, i, 1, n);
            let from: usize = x.src as usize;
            if g.el_name(from) == CHECK {
                return match x.plug as usize {
                    LS => w.left,
                    RS => w.click,
                    p => panic!("button {p}"),
                };
            }
            assert_eq!(x.plug, 0);
            truth(g, from, w)
        };
        let base = || -> f32 { f32::from_le_bytes(input(g, i, F32, "F32Base").val.try_into().unwrap()) };
        let linked = || -> f32 {
            let x: Input = input(g, i, F32, "F32");
            assert_eq!(x.plug, Y);
            tilt(g, x.src as usize, w)
        };
        match g.el_name(i) {
            EVENT => w.event,
            INVERT => !via("Bool"),
            CONJUNCTION => via("ValueA") && via("ValueB"),
            LESS => linked() < base(),
            LESS_EQUAL => linked() <= base(),
            EQUAL_S32 => int(g, input(g, i, 0, "S32").src as usize, w) == g.in_s32(i, "S32Base").unwrap(),
            LESS_S32 => int(g, input(g, i, 0, "S32").src as usize, w) < g.in_s32(i, "S32Base").unwrap(),
            n => panic!("{n}"),
        }
    }

    fn gates(g: &Ainb) -> (usize, usize, usize) {
        let (sw, plug): (usize, usize) = normal_plug(g).unwrap();
        let (_, walking): (usize, usize) = two(kids(g, g.params[sw].plugs[plug].a as usize));
        let (start, shown): (usize, usize) = two(kids(g, walking));
        let (chain, steps): (usize, usize) = two(kids(g, shown));
        (start, chain, steps)
    }

    fn once(g: &Ainb, i: usize) -> bool {
        let b: usize = g.params[i].pe[1][0] as usize;
        assert_eq!(g.prop_name(1, b), Some("ExecuteOnce"));
        let o: usize = b * 12;
        g.props[1][o + 8] == 1
    }

    fn pick(g: &Ainb, from: usize, w: &World) -> usize {
        let mut i: usize = from;
        while g.el_type(i) == SWITCH {
            let (yes, no): (usize, usize) = two(kids(g, i));
            i = if truth(g, reads(g, i)[0], w) { yes } else { no };
        }
        i
    }

    fn write(g: &Ainb, i: usize, w: &mut World) {
        let v: i32 = g.in_s32(i, "S32").unwrap();
        match g.prop_str(i, "BlackboardKey").unwrap() {
            MODE_KEY => w.mode = v,
            READY_KEY => w.ready = v,
            k => panic!("{k}"),
        }
    }

    fn step(g: &Ainb, w: &World) -> World {
        let mut out: World = *w;
        let root_hit: usize = pick(g, kids(g, root(g).unwrap())[ROOT_KIDS], w);
        if g.el_name(root_hit) == SET_S32 {
            assert!(!walks(g, w), "the root steps only while the walking part is not shown");
            write(g, root_hit, &mut out);
            return if walks(g, &out) { enter(g, &out) } else { out };
        }
        assert_eq!(g.el_name(root_hit), IDLE);
        assert!(walks(g, w));
        let i: usize = pick(g, gates(g).2, w);
        if g.el_name(i) == SET_S32 {
            write(g, i, &mut out);
        } else {
            assert_eq!(g.el_name(i), IDLE);
        }
        out
    }

    fn walks(g: &Ainb, w: &World) -> bool {
        let (sw, plug): (usize, usize) = normal_plug(g).unwrap();
        g.el_type(pick(g, g.params[sw].plugs[plug].a as usize, w)) == PARALLEL
    }

    fn enter(g: &Ainb, w: &World) -> World {
        let mut out: World = *w;
        write(g, gates(g).0, &mut out);
        out
    }

    fn shown(g: &Ainb, w: &World) -> String {
        let (sw, plug): (usize, usize) = normal_plug(g).unwrap();
        let i: usize = pick(g, g.params[sw].plugs[plug].a as usize, w);
        g.in_str(if g.el_type(i) == PARALLEL { pick(g, gates(g).1, w) } else { i }, NAMES[0]).unwrap().to_string()
    }

    fn view(m: i32) -> i32 {
        if m == LEAD_AT { FIRST_AT } else { m }
    }

    fn sweep(g: &Ainb, from: World, up: bool, ticks: usize) -> Vec<(f32, World)> {
        let mut w: World = from;
        let mut out: Vec<(f32, World)> = Vec::new();
        while w.pitch.abs() <= 89.0 {
            for _ in 0..ticks {
                let n: World = step(g, &w);
                if view(n.mode) != view(w.mode) {
                    out.push((w.pitch, n));
                }
                w = n;
            }
            let p: f32 = w.pitch + if up { 1.0 } else { -1.0 };
            (w.pitch, w.seen) = (p, p);
        }
        out
    }

    const EXPRESSION: u32 = 0xc000_0000;

    fn sound(g: &Ainb, i: usize, k: usize, x: &Input, own: bool) -> Result<(), String> {
        let src: usize = x.src as usize;
        let o: usize = g.params[src].ioe[k][2] as usize + x.plug as usize;
        if x.plug as u32 >= g.params[src].ioe[k][3] {
            return Err(format!("no output {} of kind {k}", x.plug));
        }
        let sz: usize = if k == PTR { 8 } else { 4 };
        let w: u32 = u32::from_le_bytes(g.outs[k][o * sz..o * sz + 4].try_into().unwrap());
        if w & LINKED == 0 {
            return Err("the source output has no read bit".to_string());
        }
        let has = |from: usize, to: usize, n: u32| -> bool { g.params[from].group(0).iter().any(|p: &Plug| p.a as usize == to && g.s(p.b) == g.s(n)) };
        if k == VEC || k == PTR {
            let shared: bool = !own && g.params[src].group(0).iter().any(|p: &Plug| g.s(p.b) == g.s(w & 0x3fff_ffff));
            if !shared && !has(src, i, w & 0x3fff_ffff) {
                return Err("the source does not list its reader".to_string());
            }
        } else if !has(i, src, x.name) {
            return Err("the reader does not list its source".to_string());
        }
        let (b, n): (usize, usize) = (u16::from_le_bytes([g.els[i][0x24], g.els[i][0x25]]) as usize, u16::from_le_bytes([g.els[i][0x26], g.els[i][0x27]]) as usize);
        let q: usize = g.query_pos(src).ok_or("the source is no query")?;
        if !(b..b + n).any(|j| u32::from_le_bytes(g.qids[j * 4..j * 4 + 4].try_into().unwrap()) as usize == q) {
            return Err("the source is not in the query list".to_string());
        }
        Ok(())
    }

    #[test]
    fn the_walking_plug_runs_the_view_chain_and_the_stepper_side_by_side() {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS and OOTRR_TESTS=difficulty");
            return;
        };
        let (old, new): (Ainb, Ainb) = graphs(&mut rf);
        assert!(audit(&new).is_empty());
        let (sw, plug): (usize, usize) = normal_plug(&new).unwrap();
        assert_eq!(new.s(new.params[sw].plugs[plug].b), NORMAL);
        let top: usize = two(kids(&new, new.params[sw].plugs[plug].a as usize)).1;
        let (start, _, _): (usize, usize, usize) = gates(&new);
        for i in [top, kids(&new, top)[1]] {
            assert_eq!(new.el_type(i), PARALLEL);
            assert_eq!(kid_names(&new, i), ["", ""]);
        }
        assert_eq!(shape(&new, top)[1..], shape(&old, root(&old).unwrap())[1..], "the game's own parallel");
        assert_eq!(new.params[top].pl[2], [2, 0]);
        assert_eq!(new.role(top), 0);
        assert_eq!(new.el_name(start), SET_S32);
        assert_eq!((new.prop_str(start, "BlackboardKey"), new.in_s32(start, "S32")), (Some(READY_KEY), Some(UNREADY)));
        let view_of = |m: i32| -> String { shown(&new, &at(m, 0.0)) };
        assert_eq!([view_of(0), view_of(1), view_of(2), view_of(3), view_of(9)], ["Normal", "Crawl", "Near", "RadiusFar", "Normal"]);
        let r: usize = root(&new).unwrap();
        assert_eq!(kids(&new, r)[..ROOT_KIDS], kids(&old, r), "the root keeps its children");
        assert_eq!(kids(&new, r).len(), ROOT_KIDS + 1);
        for n in LOCK_PLUGS {
            let j: usize = new.params[sw].group(2).iter().position(|p| new.s(p.b) == n).unwrap();
            let sel: usize = new.params[sw].group(2)[j].a as usize;
            for m in 0..4 {
                let i: usize = pick(&new, sel, &at(m, 0.0));
                if m == OVER_AT {
                    assert_eq!(new.in_str(i, NAMES[0]), Some(NORTH_NAME), "{n}");
                    assert_eq!(new.att_str(new.el_atts(i)[0], PRESET), Some(EAR), "{n}");
                } else {
                    assert_eq!(i, old.params[sw].group(2)[j].a as usize, "{n}");
                }
            }
            assert_eq!(new.el_name(reads(&new, sel)[0]), EQUAL_S32);
        }
        assert_eq!(new.find_els(CHASE).len(), old.find_els(CHASE).len() + 3 + LOCK_PLUGS.len());
        let sets: Vec<usize> = new.find_els(SET_S32);
        assert_eq!(sets.len(), 10, "one for each rule and the one on entry, all under the walking plug");
        for s in sets {
            assert_eq!(once(&new, s), s == start, "only the entry write is made once");
        }
        let indoor: usize = chase_named(&new, "Normal_Indoor").unwrap();
        assert_eq!(new.parent_of(indoor).unwrap().0, sw, "the indoor camera is not behind a picker");
        for i in 0..old.els.len() {
            let b: usize = new.params[sw].pl[2][1] as usize;
            if i == sw {
                for (j, (p, q)) in old.params[i].plugs.iter().zip(new.params[i].plugs.iter()).enumerate() {
                    let own: bool = j == plug || (j >= b && LOCK_PLUGS.contains(&new.s(p.b)));
                    assert_eq!(p.a == q.a, !own, "plug {j}");
                }
            } else if i == r {
                assert_eq!(shape(&old, i), shape(&new, i), "the root gets one child and nothing else");
            } else {
                assert_eq!(old.params[i], new.params[i], "element {i}");
            }
        }
    }

    #[test]
    fn the_stick_moves_between_the_three_views_with_gaps_that_stop_flicker() {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS and OOTRR_TESTS=difficulty");
            return;
        };
        let g: Ainb = graphs(&mut rf).1;
        for p in -89..=89 {
            let p: f32 = p as f32;
            let go = |m: i32| -> i32 { step(&g, &at(m, p)).mode };
            let usual: i32 = if p <= FIRST_IN { LEAD_AT } else if p >= OVER_IN { OVER_AT } else { USUAL_AT };
            assert_eq!(go(USUAL_AT), usual, "usual at {p}");
            assert_eq!(go(LEAD_AT), FIRST_AT, "lead-in at {p}");
            assert_eq!(go(FIRST_AT), if p >= FIRST_OUT { USUAL_AT } else { FIRST_AT }, "first-person at {p}");
            assert_eq!(go(OVER_AT), if p <= OVER_OUT { USUAL_AT } else { OVER_AT }, "overhead at {p}");
            for m in [USUAL_AT, FIRST_AT, OVER_AT] {
                let mut w: World = at(m, p);
                let mut moved: usize = 0;
                for _ in 0..20 {
                    let n: World = step(&g, &w);
                    moved += (n.mode != w.mode && n.mode != FIRST_AT) as usize;
                    w = n;
                }
                assert!(moved <= 1, "a still camera at {p} in view {m} changes {moved} times");
            }
        }
        assert!(FIRST_IN < ARM_LOW && ARM_HIGH < OVER_OUT && OVER_OUT < FIRST_OUT && FIRST_OUT < OVER_IN);
    }

    #[test]
    fn holding_the_stick_on_after_a_change_never_chains_into_another_view() {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS and OOTRR_TESTS=difficulty");
            return;
        };
        let g: Ainb = graphs(&mut rf).1;
        let mut whole: usize = 0;
        for ticks in [1, 4] {
            let starts: [(i32, f32, bool, f32, i32); 4] = [
                (USUAL_AT, 10.0, false, FIRST_IN, FIRST_AT),
                (USUAL_AT, 10.0, true, OVER_IN, OVER_AT),
                (FIRST_AT, 0.0, true, FIRST_OUT, USUAL_AT),
                (OVER_AT, 55.0, false, OVER_OUT, USUAL_AT),
            ];
            for (m, p, up, limit, to) in starts {
                let moves: Vec<(f32, World)> = sweep(&g, at(m, p), up, ticks);
                let (when, after): (f32, World) = moves[0];
                assert_eq!((when, view(after.mode)), (limit, to), "from view {m}");
                for dir in [false, true] {
                    let next: Vec<(f32, World)> = sweep(&g, after, dir, ticks);
                    if to == OVER_AT && !dir {
                        assert_eq!(next.iter().map(|(p, w)| (*p, view(w.mode))).collect::<Vec<(f32, i32)>>(), [(OVER_OUT, USUAL_AT), (FIRST_IN, FIRST_AT)]);
                        assert!(OVER_OUT - FIRST_IN > 80.0, "only a push through the whole usual view reaches the third one");
                        whole += 1;
                    } else {
                        assert!(next.len() <= 1, "view {m} to {to}, then up {dir}: {next:?}");
                    }
                    if to == USUAL_AT && dir == up && m == FIRST_AT {
                        assert!(next.is_empty(), "leaving first-person does not go on to overhead");
                    }
                }
            }
        }
        assert_eq!(whole, 2);
    }

    #[test]
    fn a_cutscene_changes_no_view_by_itself() {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS and OOTRR_TESTS=difficulty");
            return;
        };
        let g: Ainb = graphs(&mut rf).1;
        for m in [USUAL_AT, FIRST_AT, OVER_AT] {
            for ready in [UNREADY, USUAL_AT, FIRST_AT, OVER_AT] {
                for p in -89..=89 {
                    let w: World = World { ready, event: true, ..at(m, p as f32) };
                    assert_eq!(step(&g, &w), w);
                    let pressed: World = step(&g, &World { click: true, ..w });
                    assert_eq!((pressed.mode, pressed.ready), (if m == FIRST_AT { USUAL_AT } else { m }, ready), "only the click still leaves first-person");
                }
            }
        }
        assert_eq!(step(&g, &World { event: true, ..at(LEAD_AT, 0.0) }).mode, FIRST_AT);
    }

    #[test]
    fn a_threshold_counts_only_after_the_view_has_been_clear_of_it() {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS and OOTRR_TESTS=difficulty");
            return;
        };
        let g: Ainb = graphs(&mut rf).1;
        for (m, past, clear) in [(USUAL_AT, -80.0, 5.0), (USUAL_AT, 80.0, 5.0), (FIRST_AT, 58.0, 0.0), (OVER_AT, 0.0, 55.0)] {
            let mut w: World = enter(&g, &at(m, past));
            assert_eq!(w.ready, UNREADY);
            for _ in 0..10 {
                w = step(&g, &w);
                assert_eq!(w, World { mode: m, ready: UNREADY, ..w }, "back from aiming at {past} in view {m}");
            }
            (w.pitch, w.seen) = (clear, clear);
            w = step(&g, &w);
            assert_eq!((w.mode, w.ready), (m, m));
            assert_eq!(step(&g, &w), w, "ready is written once");
            (w.pitch, w.seen) = (past, past);
            assert_ne!(step(&g, &w).mode, m);
        }
        for m in [USUAL_AT, FIRST_AT, OVER_AT] {
            for other in [UNREADY, USUAL_AT, LEAD_AT, FIRST_AT, OVER_AT] {
                let w: World = World { ready: other, ..at(m, 0.0) };
                for p in [-80.0, 0.0, 80.0] {
                    let n: World = step(&g, &World { pitch: p, seen: p, ..w });
                    assert!(n.mode == m || other == m, "view {m} ready {other} pitch {p}");
                }
            }
        }
    }

    #[test]
    fn first_person_ignores_the_target_distance_and_a_click_always_leaves_it() {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS and OOTRR_TESTS=difficulty");
            return;
        };
        let g: Ainb = graphs(&mut rf).1;
        for p in [-60.0, -35.0, 0.0, 54.0, 60.0, f32::NAN] {
            for ready in [UNREADY, USUAL_AT, FIRST_AT] {
                for seen in [-60.0, 0.0, 60.0] {
                    let w: World = World { mode: FIRST_AT, ready, pitch: p, seen, click: true, left: false, event: false };
                    let out: World = step(&g, &w);
                    assert_eq!(out.mode, USUAL_AT, "{w:?}");
                    let mut n: World = World { click: false, ..out };
                    if n.ready != USUAL_AT {
                        n.pitch = f32::NAN;
                        for _ in 0..5 {
                            n = step(&g, &n);
                            assert_eq!((n.mode, n.ready == USUAL_AT), (USUAL_AT, false), "no view to read yet: {w:?}");
                        }
                        n.pitch = -50.0;
                        n.seen = -50.0;
                        n = step(&g, &n);
                        assert_eq!(n.mode, USUAL_AT, "a click while looking up is not undone");
                    }
                    let quiet: World = World { click: false, ..w };
                    assert_eq!(step(&g, &quiet).mode == USUAL_AT, ready == FIRST_AT && seen >= FIRST_OUT, "{quiet:?}");
                    assert_eq!(step(&g, &World { left: true, ..w }).mode, step(&g, &quiet).mode, "both sticks clicked");
                }
            }
        }
        let mut back: World = World { mode: USUAL_AT, ready: FIRST_AT, pitch: 0.0, seen: -50.0, click: false, left: false, event: false };
        for _ in 0..5 {
            back = step(&g, &back);
            assert_eq!((back.mode, back.ready), (USUAL_AT, FIRST_AT), "a zero distance from first-person does not read as a level view");
        }
        for m in [USUAL_AT, OVER_AT] {
            let w: World = World { click: true, ..at(m, 50.0) };
            assert_eq!(step(&g, &w), w, "a click does nothing in view {m}");
        }
    }

    #[test]
    fn every_view_has_a_way_back_and_one_frame_changes_one_key() {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS and OOTRR_TESTS=difficulty");
            return;
        };
        let g: Ainb = graphs(&mut rf).1;
        let range = |m: i32| -> Vec<f32> {
            let (lo, hi): (f32, f32) = match m {
                FIRST_AT => (-EYE_PITCH, EYE_PITCH),
                OVER_AT => (OVER_LOW, OVER_HIGH),
                _ => (-85.0, 89.0),
            };
            (lo as i32..=hi as i32).map(|p| p as f32).collect()
        };
        for m in [USUAL_AT, LEAD_AT, FIRST_AT, OVER_AT] {
            for ready in [UNREADY, USUAL_AT, FIRST_AT, OVER_AT] {
                let mut todo: Vec<(i32, i32)> = vec![(m, ready)];
                let mut seen: Vec<(i32, i32)> = todo.clone();
                while let Some((v, r)) = todo.pop() {
                    for p in range(v) {
                        let w: World = World { ready: r, ..at(v, p) };
                        let n: World = step(&g, &w);
                        assert!(v == LEAD_AT || (n.mode != w.mode) as u8 + (n.ready != w.ready) as u8 <= 1);
                        assert!((USUAL_AT..=OVER_AT).contains(&n.mode));
                        if !seen.contains(&(n.mode, n.ready)) {
                            seen.push((n.mode, n.ready));
                            todo.push((n.mode, n.ready));
                        }
                    }
                }
                for want in [USUAL_AT, FIRST_AT, OVER_AT] {
                    assert!(seen.iter().any(|s| s.0 == want), "from view {m} ready {ready} the stick never reaches {want}");
                }
            }
        }
    }

    #[test]
    fn the_thresholds_fit_the_camera_sets() {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS and OOTRR_TESTS=difficulty");
            return;
        };
        let was: Vec<E> = sarc::parse(&rf.read_zs(PACK).unwrap()).unwrap();
        let ear: Vec<u8> = ear_of(&mut rf).unwrap();
        let now: Vec<E> = sarc::parse(&patch_pack(&rf.read_zs(PACK).unwrap(), &ear).unwrap()).unwrap();
        let t: Vec<u8> = sarc::get(&now, camera_sets::FILE).unwrap().data.clone();
        let num = |set: &str, k: &str| -> f32 {
            match value(&t, set, k) {
                Some(V::F(x)) => x,
                x => panic!("{set} {k} {x:?}"),
            }
        };
        for s in ["Normal", "Normal_Child", "Normal_Wide", "Normal_Wide_Child"] {
            assert!(num(s, "LatMin") < FIRST_IN && num(s, "LatMax") > OVER_IN, "{s} reaches both thresholds");
            assert!(num(s, "Lat") > ARM_LOW && num(s, "Lat") < ARM_HIGH, "{s} rests clear of both");
        }
        for s in NORTH.sets.iter().filter(|s| !s.is_empty()) {
            assert!(num(s, "LatMin") < OVER_OUT && OVER_OUT < num(s, "Lat") && num(s, "Lat") < num(s, "LatMax"), "{s}");
            assert!(num(s, "LatMin") <= OVER_IN && OVER_IN <= num(s, "LatMax"), "{s}: the pitch it is entered at is one it allows");
        }
        for s in FIRST.sets.iter().filter(|s| !s.is_empty()) {
            assert!(num(s, "LatMax") > FIRST_OUT && num(s, "Lat") < FIRST_OUT, "{s}");
            assert!(num(s, "LatMin") <= FIRST_IN && FIRST_IN < FIRST_OUT, "{s}");
        }
        assert_eq!(num("Crawl", "Radius"), 0.0, "why first-person cannot use the target");
        let old: Vec<u8> = sarc::get(&was, camera_sets::FILE).unwrap().data.clone();
        let (a, b): (Vec<String>, Vec<String>) = (camera_sets::names(&old).unwrap(), camera_sets::names(&t).unwrap());
        assert_eq!(b.len(), a.len() + SETS.len());
        let added: Vec<&str> = b.iter().filter(|n| !a.contains(n)).map(|n| n.as_str()).collect();
        for s in SETS {
            assert!(added.contains(&s.name));
            for (k, v) in s.keys {
                let want: Option<V> = match (v, value(&old, s.base, k)) {
                    (V::Scale(x), Some(V::F(b))) => Some(V::F(b * x)),
                    (V::Scale(_), _) => None,
                    _ => Some(*v),
                };
                assert_eq!(value(&t, s.name, k), want, "{} {k}", s.name);
            }
        }
        for n in ["Normal", "Normal_Child", "Indoor", "Crawl", "Keep"] {
            for k in ["Lat", "LatMin", "Radius", "Fovy", "LngStickScale"] {
                assert_eq!(value(&t, n, k), value(&old, n, k), "{n} {k}");
            }
        }
    }

    #[test]
    fn the_new_nodes_have_the_shapes_and_links_of_vanilla_nodes() {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS and OOTRR_TESTS=difficulty");
            return;
        };
        let (old, new): (Ainb, Ainb) = graphs(&mut rf);
        let mut all: Vec<Ainb> = vec![graph_in(&mut rf, "Pack/Actor/GameSystemActor.pack.zs", "AI/GameSystemActor.event.root.ainb"), graph_in(&mut rf, EAR_PACK, "AI/EventCamera.root.ainb")];
        for e in sarc::parse(&rf.read_zs(crate::difficulty::backup::GLOBAL).unwrap()).unwrap().into_iter().filter(|e| e.name.ends_with(".ainb")) {
            if let Ok(a) = Ainb::parse(&e.data) {
                all.push(a);
            }
        }
        for n in [CAMERA, SUB, NORMALIZE, PARTS_OF, FORWARD, EVENT, LESS, LESS_EQUAL, INVERT, CONJUNCTION, GET_S32, SET_S32, EQUAL_S32, MASK, CHECK, IDLE] {
            let theirs: Vec<String> = all.iter().find_map(|g| g.find_els(n).first().map(|i| shape(g, *i))).unwrap_or_else(|| panic!("{n} is in no vanilla graph"));
            let ours: Vec<usize> = new.find_els(n);
            assert!(!ours.is_empty(), "{n}");
            for o in ours {
                assert_eq!(shape(&new, o), theirs, "{n}");
                assert_eq!(new.role(o), if [SET_S32, IDLE].contains(&n) { 0 } else { 1 }, "{n}");
            }
        }
        let mut links: usize = 0;
        for i in old.els.len()..new.els.len() {
            for k in 0..6 {
                for id in new.input_ids(i, k) {
                    let x: Input = new.input(k, id).unwrap();
                    if x.src >= 0 {
                        sound(&new, i, k, &x, true).unwrap_or_else(|e| panic!("element {i} {}: {e}", new.el_name(i)));
                        links += 1;
                    }
                }
            }
        }
        assert!(links > 60, "{links}");
        let mut checked: usize = 0;
        let mut skipped: usize = 0;
        for g in &all {
            for n in [SUB, NORMALIZE, PARTS_OF, LESS, LESS_EQUAL] {
                for i in g.find_els(n) {
                    for k in [F32, VEC] {
                        for id in g.input_ids(i, k) {
                            let x: Input = g.input(k, id).unwrap();
                            if x.flags & EXPRESSION != 0 {
                                skipped += 1;
                            } else if x.src >= 0 && g.el_type(x.src as usize) == 0 && g.role(x.src as usize) == 1 && (x.plug as u32) < g.params[x.src as usize].ioe[k][3] {
                                sound(g, i, k, &x, false).unwrap_or_else(|e| panic!("the game's own {n} at {i}: {e}"));
                                checked += 1;
                            }
                        }
                    }
                }
            }
        }
        eprintln!("links checked: ours {links}, the game's {checked}, expressions skipped {skipped}");
        assert!(checked > 100, "the same rules hold in the game's own graphs: {checked}");
    }

    #[test]
    fn the_listener_preset_comes_from_the_event_camera_pack_and_feeds_the_high_views() {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS and OOTRR_TESTS=difficulty");
            return;
        };
        let raw: Vec<u8> = rf.read_zs(PACK).unwrap();
        let ear: Vec<u8> = ear_of(&mut rf).unwrap();
        let was: Vec<E> = sarc::parse(&raw).unwrap();
        let now: Vec<E> = sarc::parse(&patch_pack(&raw, &ear).unwrap()).unwrap();
        assert_eq!(sarc::get(&now, EAR_FILE).unwrap().data, ear);
        assert!(sarc::get(&was, EAR_FILE).is_none());
        let list = |es: &[E]| -> Vec<String> {
            let y: Byml = Byml::parse(&sarc::get(es, LISTENER).unwrap().data).unwrap();
            y.root.get(LISTENS).unwrap().as_arr().unwrap().iter().map(|n| n.as_str().unwrap().to_string()).collect()
        };
        let mut want: Vec<String> = list(&was);
        want.push(EAR_REF.to_string());
        assert_eq!(list(&now), want);
        let old: Ainb = Ainb::parse(&sarc::get(&was, GRAPH).unwrap().data).unwrap();
        let new: Ainb = Ainb::parse(&sarc::get(&now, GRAPH).unwrap().data).unwrap();
        for i in 0..old.els.len() {
            let a: Vec<Option<&str>> = old.el_atts(i).iter().map(|j| old.att_str(*j, PRESET)).collect();
            let b: Vec<Option<&str>> = new.el_atts(i).iter().map(|j| new.att_str(*j, PRESET)).collect();
            assert_eq!(a, b, "element {i}");
        }
        let mut heard: Vec<String> = Vec::new();
        for i in new.find_els(CHASE).into_iter().filter(|i| *i >= old.els.len()) {
            let p: &str = new.att_str(new.el_atts(i)[0], PRESET).unwrap();
            heard.push(format!("{} {p}", new.in_str(i, "Name").unwrap()));
        }
        heard.sort();
        let mut expect: Vec<String> = vec!["Crawl Normal".to_string(), format!("{FIRST_NAME} Normal"), format!("{NORTH_NAME} {EAR}")];
        for _ in LOCK_PLUGS {
            expect.push(format!("{NORTH_NAME} {EAR}"));
        }
        expect.sort();
        assert_eq!(heard, expect);
        let mut twice: Vec<E> = now.clone();
        assert!(add_ear(&mut twice, &ear).is_err(), "a second listener edit is refused");
    }

    #[test]
    fn the_mod_is_the_camera_pack_and_the_camera_row_and_both_grow_enough() {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS and OOTRR_TESTS=difficulty");
            return;
        };
        let was: Vec<E> = sarc::parse(&rf.read_zs(PACK).unwrap()).unwrap();
        let outs: Vec<Out> = play(&mut rf, &none).unwrap();
        assert_eq!(outs.iter().map(|o| o.path.as_str()).collect::<Vec<&str>>(), vec![PACK, ACTOR_INFO]);
        let now: Vec<E> = sarc::parse(&rf.zs.decompress(&outs[0].z).unwrap()).unwrap();
        assert_eq!(now.len(), was.len() + 1);
        for a in &was {
            assert_eq!(a.data == sarc::get(&now, &a.name).unwrap().data, ![GRAPH, camera_sets::FILE, LISTENER].contains(&a.name.as_str()), "{}", a.name);
        }
        assert!(sarc::get(&now, EAR_FILE).is_some());
        let t0: Byml = Byml::parse(&rf.read_zs(ACTOR_INFO).unwrap()).unwrap();
        let t1: Byml = Byml::parse(&rf.zs.decompress(&outs[1].z).unwrap()).unwrap();
        assert_eq!(heap_of(&t1), Some(heap_of(&t0).unwrap() + HEAP_EXTRA));
        let base: Rst = rst::load(&mut rf).unwrap();
        let mut t: Rst = rst::load(&mut rf).unwrap();
        assert!(crate::staging::grow_out(&mut rf, &mut t, &outs[0]).unwrap() >= 2);
        assert_eq!(play_size(&mut rf, &mut t).unwrap(), 3);
        assert_eq!(play_size(&mut rf, &mut t).unwrap(), 0, "a second sizing changes nothing");
        let mut grown: u64 = base.get(EAR_FILE).unwrap() as u64;
        for f in [GRAPH, camera_sets::FILE, LISTENER] {
            let (a, b): (usize, usize) = (sarc::get(&was, f).unwrap().data.len(), sarc::get(&now, f).unwrap().data.len());
            let (x, y): (u32, u32) = (base.get(f).unwrap(), t.get(f).unwrap());
            assert_eq!(y, scaled(x, a, b).unwrap(), "{f}");
            eprintln!("{f}: {a} -> {b} bytes, size entry {x} -> {y}");
            grown += (y - x) as u64;
        }
        eprintln!("camera files grow by {grown} bytes, heap extra {HEAP_EXTRA}");
        assert!(HEAP_EXTRA as u64 >= grown);
        let z: Vec<u8> = outs[0].z.clone();
        let again = |p: &str| -> Option<Vec<u8>> { (p == PACK).then(|| z.clone()) };
        assert!(play(&mut rf, &again).is_err(), "a second patch is refused");
    }

    const PARTS: usize = 4;

    fn holders(k: usize) {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS and OOTRR_TESTS=difficulty");
            return;
        };
        let mut packs: Vec<String> = rf.list(super::super::ACTOR_PACKS).unwrap().into_iter().filter(|p| p.ends_with(".pack.zs")).collect();
        assert!(packs.len() > 1000);
        packs.push(crate::difficulty::backup::GLOBAL.to_string());
        let mut found: Vec<String> = Vec::new();
        for p in packs.iter().skip(k).step_by(PARTS) {
            let es: Vec<E> = sarc::parse(&rf.read_zs(p).unwrap()).unwrap();
            if es.iter().any(|e| {
                e.name == GRAPH
                    || e.name == camera_sets::FILE
                    || e.name == LISTENER
                    || (e.name.ends_with(".ainb") && crate::difficulty::hook::has(&e.data, SWITCHER))
            }) {
                found.push(p.clone());
            }
        }
        let want: Vec<String> = packs.iter().skip(k).step_by(PARTS).filter(|p| p.as_str() == PACK).cloned().collect();
        assert_eq!(found, want);
    }

    parts!(holders, only_the_camera_pack_holds_the_camera_files_0 = 0, only_the_camera_pack_holds_the_camera_files_1 = 1, only_the_camera_pack_holds_the_camera_files_2 = 2, only_the_camera_pack_holds_the_camera_files_3 = 3);

    #[test]
    fn the_setting_takes_a_fork_number() {
        assert!(NUM >= 700);
    }

    #[test]
    fn bad_input_is_refused() {
        assert!(patch_graph(b"not a graph").is_err());
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS and OOTRR_TESTS=difficulty");
            return;
        };
        let other: Ainb = graph_in(&mut rf, crate::qol::bunny::FILE, crate::difficulty::spawn::ROOT);
        assert!(patch_graph(&other.write().unwrap()).is_err());
    }
}
