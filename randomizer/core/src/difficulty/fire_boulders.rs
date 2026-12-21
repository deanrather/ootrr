use std::collections::BTreeSet as BS;

use crate::ainb::build::{Spec, QUERY};
use crate::ainb::graft::SEQUENTIAL;
use crate::ainb::{audit, graft, retitle, Ainb, Plug};
use crate::byml::{Byml, Node};
use crate::custom_enemies::pack as pk;
use crate::difficulty::ambush::{actor, fresh, list};
use crate::difficulty::extras::ROOM;
use crate::difficulty::fireballs::ANCHOR;
use crate::difficulty::hazards::{file, reference};
use crate::error::{Error as E, Res};
use crate::flow_locations::dict_id;
use crate::modpack::Pack;
use crate::pickup_pack::sizes::file_size;
use crate::pickup_pack::PACK_DICT;
use crate::placement::hash_of;
use crate::qol::Have;
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::sarc::{self, Entry};
use crate::staging::{Out, BANC_DICT};
use crate::zs;

pub const BASE: &str = "Obj_FallingRockManager_A_04";
pub const BASE_PACK: &str = "Pack/Actor/Obj_FallingRockManager_A_04.pack.zs";
pub const DODONGO_PACK: &str = "Pack/Actor/Enemy_DungeonBoss_Dodongo.pack.zs";
pub const BULLET_BASE: &str = "DungeonBossDodongo_Bullet_StrongFire";
pub const BULLET_PACK: &str = "Pack/Actor/DungeonBossDodongo_Bullet_StrongFire.pack.zs";
pub const BULLET_CLASS: &str = "DungeonBossDodongo_Bullet_FireBoulder";
pub const CLASS: &str = "Obj_FallingRockManager_DodongoFire";
pub const BULLET_KEY: &str = "DungeonBossDodongo_StrongFire";
pub const BULLET_HASH: u32 = 1207722486;
pub const SEED: &str = "ootrr fire boulders";

const BASE_AI: &str = "AI/Obj_FallingRockManager_A_04.root.ainb";
const DODONGO_SHOOTER: &str = "Component/ShooterParam/Enemy_DungeonBoss_Dodongo.game__component__ShooterParam.bgyml";
const OWN_AI: &str = "AI/Obj_FallingRockManager_DodongoFire.root.ainb";
const OWN_AI_INFO: &str = "AI/AIInfo/Obj_FallingRockManager_DodongoFire.engine__actor__AIInfo.bgyml";
const OWN_SHOOTER: &str = "Component/ShooterParam/Obj_FallingRockManager_DodongoFire.game__component__ShooterParam.bgyml";

const BULLET_BASE_AI: &str = "AI/DungeonBossDodongo_Bullet_StrongFire.root.ainb";
const BULLET_BASE_SHOOTABLE: &str = "Component/ShootableParam/DungeonBossDodongo_Bullet_Fire.game__component__ShootableParam.bgyml";
const BULLET_OWN_AI: &str = "AI/DungeonBossDodongo_Bullet_FireBoulder.root.ainb";
const BULLET_OWN_AI_INFO: &str = "AI/AIInfo/DungeonBossDodongo_Bullet_FireBoulder.engine__actor__AIInfo.bgyml";
const BULLET_OWN_SHOOTABLE: &str = "Component/ShootableParam/DungeonBossDodongo_Bullet_FireBoulder.game__component__ShootableParam.bgyml";

const COOLDOWN_FRAMES: f32 = 90.0;
const COOLDOWN_RAND: f32 = 0.0;
const RANGE: f32 = 30.0;
const SPEED: f32 = 7.0;
const FLIGHT_FRAMES: f32 = 50.0;
const LIFT: f32 = 1.5;
const EXTRA_HEAP: i32 = 0x20000;
const STRAIGHT_TYPE: u32 = 2542976835;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lane {
    pub name: &'static str,
    pub map: &'static str,
    pub room: i32,
    pub start: [f32; 3],
    pub end: [f32; 3],
}

pub const LANES: [Lane; 3] = [
    Lane { name: "gtg_r0_fireboulder", map: "GerudoTrainingGround", room: 0, start: [-6.0, 99.25 + LIFT, -2.5], end: [3.5, 99.25 + LIFT, -2.5] },
    Lane { name: "spirit_r0_fireboulder", map: "SpiritTemple", room: 0, start: [-4.2, 100.25 + LIFT, -4.0], end: [5.0, 100.25 + LIFT, -4.0] },
    Lane { name: "fire_r1_fireboulder", map: "FireTemple", room: 1, start: [34.0, 101.45 + LIFT, -18.0], end: [42.0, 101.45 + LIFT, -18.0] },
];

fn s32(v: i32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

fn b32(v: bool) -> Vec<u8> {
    u32::from(v).to_le_bytes().to_vec()
}

fn f32b(v: f32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

fn vec3b(v: [f32; 3]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(12);
    for x in v {
        out.extend_from_slice(&x.to_le_bytes());
    }
    out
}

fn strb(a: &mut Ainb, t: &str) -> Vec<u8> {
    a.pool.add(t).to_le_bytes().to_vec()
}

fn shooter_param(boss_shooter: &[u8]) -> Res<Vec<u8>> {
    let y: Byml = Byml::parse(boss_shooter)?;
    let want: String = pk::work(&pk::actor_file(BULLET_BASE));
    let all: &[Node] = y.root.get("ShootableActorSettings").and_then(|s| s.as_arr()).ok_or(E::Format("fire boulders: Dodongo shooter has no settings"))?;
    let mut entry: Node = all.iter().find(|s| s.get("Actor").and_then(|v| v.as_str()) == Some(want.as_str())).cloned().ok_or(E::Format("fire boulders: Dodongo shooter has no StrongFire entry"))?;
    if entry.get("KeyHash") != Some(&Node::U32(BULLET_HASH)) {
        return Err(E::Format("fire boulders: StrongFire KeyHash mismatch"));
    }
    entry.set("Actor", Node::Str(pk::work(&pk::actor_file(BULLET_CLASS))));
    let out: Byml = Byml { root: Node::Map(vec![("ShootableActorSettings".to_string(), Node::Arr(vec![entry]))]), version: y.version, big: false };
    out.write()
}

fn ai_info(class: &str) -> Res<Vec<u8>> {
    let mut root: Node = Node::Map(Vec::new());
    root.set("RootAIRef", Node::Str(format!("Work/AI/Root/{class}.root.ain")));
    Byml { root, version: 7, big: false }.write()
}

fn build_bullet_ai(base_raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(base_raw)?;
    retitle(&mut a, &format!("{BULLET_CLASS}.root"));
    let flight: usize = a.add_node(
        &Spec::node("ExecuteGenericCounter", "fb bullet flight")
            .prop(0, "ResultBeforeFinish", s32(0))
            .prop(0, "ResultOnFinish", s32(2))
            .prop(2, "BaseFrameTime", f32b(FLIGHT_FRAMES))
            .prop(2, "RandomTimeMax", f32b(0.0))
            .spare(2, "ElapsedFrameTime")
            .spare(2, "PercentComplete")
            .spare(2, "RemainingFrameTime"),
    )?;
    let sleep: usize = a.add_node(
        &Spec::node("OneShotShootableRequestSleep", "fb bullet sleep")
            .prop(1, "ExecuteEveryFrame", b32(false)),
    )?;
    let seq: usize = a.add_node(
        &Spec::composite(SEQUENTIAL, "fb bullet seq")
            .prop(0, "BusyPolicy", s32(0))
            .prop(0, "NumLoop", s32(0))
            .prop(0, "PlayPolicy", s32(0))
            .prop(0, "ResultPolicy", s32(0))
            .prop(1, "IsDelayJudge", b32(false))
            .prop(1, "IsLoop", b32(false))
            .prop(1, "IsUpdateNextInFrame", b32(true))
            .kid(flight, "")
            .kid(sleep, ""),
    )?;
    let vel: usize = a.add_node(
        &Spec::node("ExecutePhysicsRigidBodySetVelocityMps", "fb bullet vel")
            .constant(4, "AngularVelocity", vec3b([0.0; 3]))
            .constant(4, "LinearVelocity", vec3b([SPEED, 0.0, 0.0])),
    )?;
    let root_id: usize = graft::root(&a).ok_or(E::Format("fire boulders: bullet AI has no root"))?;
    let upd: usize = a.params[root_id]
        .group(2)
        .iter()
        .find(|p| a.s(p.b) == "Update")
        .map(|p| p.a as usize)
        .ok_or(E::Format("fire boulders: bullet AI has no Update child"))?;
    let empty_off: u32 = a.pool.add("");
    a.params[upd].remove_plug(2, 0)?;
    a.params[upd].add_plug(2, 0, Plug { a: seq as u32, b: empty_off, extra: Vec::new() })?;
    let vel_idx: usize = a.params[upd].group(2).len();
    a.params[upd].add_plug(2, vel_idx, Plug { a: vel as u32, b: empty_off, extra: Vec::new() })?;
    let issues: Vec<String> = audit(&a);
    if !issues.is_empty() {
        return Err(E::Msg(format!("fire boulders: bullet AI audit failed: {}", issues.join(", "))));
    }
    a.write()
}

fn build_ai(base_raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(base_raw)?;
    retitle(&mut a, &format!("{CLASS}.root"));

    let empty_s: Vec<u8> = strb(&mut a, "");
    let key_s: Vec<u8> = strb(&mut a, BULLET_KEY);
    let ow_cls: &str = "bb::OverwriteParam";
    let rot_cls: &str = "const sead::Matrix33f";

    let home: usize = a.add_node(&Spec::query("QueryActorGetHomePosition", "fb home").out(4, "HomePosition"))?;

    let player: usize = a.add_node(
        &Spec::query("QueryDungeonGetPlayerPos", "fb player")
            .out(4, "Position")
            .spare(4, "Speed")
            .spare_ptr("Rot", rot_cls),
    )?;

    let mut s_tp: Spec = Spec::node("QueryMathCalcDirAndDistToTarget", "fb to_player")
        .prop(1, "CalcOnXZPlane", b32(true))
        .prop(1, "OutputOnlyOnEnter", b32(false))
        .linked(4, "StartPosition", home, 0)
        .linked(4, "TargetPosition", player, 0)
        .out(2, "TargetDistance")
        .spare(2, "TargetWorldYDistance")
        .spare(4, "TargetDirection");
    s_tp.role = QUERY;
    let to_player: usize = a.add_node(&s_tp)?;

    let in_range: usize = a.add_node(
        &Spec::query("QueryMathLessOrEqualF32", "fb in_range")
            .linked(2, "F32", to_player, 0)
            .constant(2, "F32Base", f32b(RANGE))
            .out(1, "Bool"),
    )?;

    let wait_near: usize = a.add_node(
        &Spec::node("ExecuteGenericBoolForceResult", "fb wait_near")
            .prop(0, "FalseResult", s32(0))
            .prop(0, "TrueResult", s32(2))
            .linked(1, "Bool", in_range, 0),
    )?;

    let counter: usize = a.add_node(
        &Spec::node("ExecuteGenericCounter", "fb counter")
            .prop(0, "ResultBeforeFinish", s32(0))
            .prop(0, "ResultOnFinish", s32(2))
            .prop(2, "BaseFrameTime", f32b(COOLDOWN_FRAMES))
            .prop(2, "RandomTimeMax", f32b(COOLDOWN_RAND))
            .spare(2, "ElapsedFrameTime")
            .spare(2, "PercentComplete")
            .spare(2, "RemainingFrameTime"),
    )?;

    let prepare: usize = a.add_node(
        &Spec::node("ExecuteShooterPrepare", "fb prepare")
            .prop(1, "IsSuccessOnPrepare", b32(true))
            .idle(0, "ShootedIndex", s32(-1))
            .idle(1, "IsEnabledAttention", b32(false))
            .constant(1, "IsSetParentChildDependency", b32(true))
            .idle(2, "PrepareScale", f32b(-1.0))
            .constant(3, "ActorName", key_s.clone())
            .constant(3, "TrackBoneName", empty_s)
            .linked(4, "PreparePos", home, 0)
            .idle_ptr("OverwriteParam", ow_cls)
            .idle_ptr("PrepareRot", rot_cls)
            .spare(0, "ShootableIndex"),
    )?;

    let shoot: usize = a.add_node(
        &Spec::node("OneShotShooterShoot", "fb shoot")
            .prop(1, "ExecuteEveryFrame", b32(false))
            .idle(0, "ActorIndex", s32(-1))
            .idle(0, "AddDamage", s32(0))
            .idle(0, "AttackParamAttackType", s32(1))
            .idle(0, "LayerSensor", s32(8))
            .idle(1, "IsAddBaseAttack", b32(false))
            .idle(1, "IsSetLayerSensorFromAffiliation", b32(false))
            .idle(2, "DamageRate", f32b(1.0))
            .constant(3, "ActorName", key_s)
            .idle(4, "InitAngularVel", vec3b([0.0; 3]))
            .constant(4, "InitVel", vec3b([SPEED, 0.0, 0.0]))
            .idle_ptr("ActorNameHash", "const u32")
            .idle_ptr("OverwriteParam", ow_cls),
    )?;

    let root: usize = a.add_node(
        &Spec::composite(SEQUENTIAL, "fb root")
            .prop(0, "BusyPolicy", s32(0))
            .prop(0, "NumLoop", s32(0))
            .prop(0, "PlayPolicy", s32(0))
            .prop(0, "ResultPolicy", s32(0))
            .prop(1, "IsDelayJudge", b32(false))
            .prop(1, "IsLoop", b32(true))
            .prop(1, "IsUpdateNextInFrame", b32(false))
            .kid(counter, "")
            .kid(wait_near, "")
            .kid(prepare, "")
            .kid(shoot, ""),
    )?;

    graft::set_root(&mut a, root)?;
    let issues: Vec<String> = audit(&a);
    if !issues.is_empty() {
        return Err(E::Msg(format!("fire boulders: AI audit failed: {}", issues.join(", "))));
    }
    a.write()
}

pub fn build_pack(base: &[Entry], boss_shooter: &[u8], from: &str, class: &str) -> Res<Vec<Entry>> {
    let mut es: Vec<Entry> = base.to_vec();
    let ai_entry: &Entry = sarc::get(base, BASE_AI).ok_or(E::Format("fire boulders: base pack has no root AI"))?;
    let ai_bytes: Vec<u8> = build_ai(&ai_entry.data)?;
    let ap: Vec<u8> = pk::actor_param_with(
        from,
        &[
            ("AIInfoRef", format!("?{OWN_AI_INFO}")),
            ("ShooterRef", format!("?{OWN_SHOOTER}")),
        ],
    )?;
    sarc::set(&mut es, &pk::actor_file(class), ap);
    sarc::set(&mut es, OWN_AI_INFO, ai_info(class)?);
    sarc::set(&mut es, OWN_AI, ai_bytes);
    sarc::set(&mut es, OWN_SHOOTER, shooter_param(boss_shooter)?);
    Ok(es)
}

fn bullet_shootable(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    y.root.set("UseAIModelBind", Node::Bool(false));
    y.root.set("PrepearLeaveClearModelBind", Node::Bool(false));
    y.root.set("ShootableType", Node::U32(STRAIGHT_TYPE));
    y.write()
}

pub fn build_bullet_pack(base: &[Entry]) -> Res<Vec<Entry>> {
    let mut es: Vec<Entry> = base.to_vec();
    let ai_entry: &Entry = sarc::get(base, BULLET_BASE_AI).ok_or(E::Format("fire boulders: bullet pack has no root AI"))?;
    let sh_entry: &Entry = sarc::get(base, BULLET_BASE_SHOOTABLE).ok_or(E::Format("fire boulders: bullet pack has no ShootableParam"))?;
    let ai_bytes: Vec<u8> = build_bullet_ai(&ai_entry.data)?;
    let ap: Vec<u8> = pk::actor_param_with(
        BULLET_BASE,
        &[
            ("AIInfoRef", format!("?{BULLET_OWN_AI_INFO}")),
            ("ShootableRef", format!("?{BULLET_OWN_SHOOTABLE}")),
        ],
    )?;
    sarc::set(&mut es, &pk::actor_file(BULLET_CLASS), ap);
    sarc::set(&mut es, BULLET_OWN_AI_INFO, ai_info(BULLET_CLASS)?);
    sarc::set(&mut es, BULLET_OWN_AI, ai_bytes);
    sarc::set(&mut es, BULLET_OWN_SHOOTABLE, bullet_shootable(&sh_entry.data)?);
    Ok(es)
}

pub fn stage_pack(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst) -> Res<pk::Made> {
    for c in [CLASS, BULLET_CLASS] {
        if rf.has(&pk::pack_of(c))? {
            return Err(E::Msg(format!("fire boulders: the game already ships {c}")));
        }
    }
    let mut m: pk::Made = pk::Made::default();
    let mut t: pk::Tables = pk::Tables::load(rf, have)?;

    let bz: Vec<u8> = pk::read_z(rf, have, BASE_PACK)?;
    let braw: Vec<u8> = rf.zs.decompress(&bz)?;
    let base: Vec<Entry> = sarc::parse(&braw)?;
    let pid: u32 = dict_id(&bz).unwrap_or(PACK_DICT);
    let mut near: Vec<(String, usize)> = base.iter().map(|e| (e.name.clone(), e.data.len())).collect();
    let dz: Vec<u8> = pk::read_z(rf, have, DODONGO_PACK)?;
    let draw: Vec<u8> = rf.zs.decompress(&dz)?;
    let des: Vec<Entry> = sarc::parse(&draw)?;
    let sh: &Entry = sarc::get(&des, DODONGO_SHOOTER).ok_or(E::Format("fire boulders: Dodongo pack has no ShooterParam"))?;
    near.push((sh.name.clone(), sh.data.len()));
    let es: Vec<Entry> = build_pack(&base, &sh.data, BASE, CLASS)?;
    let raw: Vec<u8> = sarc::write(&es)?;
    let own: String = pk::actor_file(CLASS);
    for p in [own.as_str(), OWN_AI_INFO, OWN_AI, OWN_SHOOTER] {
        let len: usize = sarc::get(&es, p).ok_or_else(|| E::Msg(format!("fire boulders: missing {p}")))?.data.len();
        m.sizes.push((p.to_string(), file_size(rst, &near, p, len)?));
    }
    pk::grown(&mut m, rst, &es, &[&base]);
    pk::packed(&mut m, CLASS, &raw, pid)?;
    pk::rows_by("fire boulders", &mut t.info, &mut t.game, BASE, CLASS, |own_h| Ok(own_h + EXTRA_HEAP), &[])?;
    if !t.tag.tags_of(BASE).is_empty() {
        pk::tags_as("fire boulders", &mut t.tag, BASE, CLASS)?;
    }

    let fz: Vec<u8> = pk::read_z(rf, have, BULLET_PACK)?;
    let fraw: Vec<u8> = rf.zs.decompress(&fz)?;
    let fbase: Vec<Entry> = sarc::parse(&fraw)?;
    let fpid: u32 = dict_id(&fz).unwrap_or(PACK_DICT);
    let fnear: Vec<(String, usize)> = fbase.iter().map(|e| (e.name.clone(), e.data.len())).collect();
    let fes: Vec<Entry> = build_bullet_pack(&fbase)?;
    let fbytes: Vec<u8> = sarc::write(&fes)?;
    let fown: String = pk::actor_file(BULLET_CLASS);
    for p in [fown.as_str(), BULLET_OWN_AI_INFO, BULLET_OWN_AI, BULLET_OWN_SHOOTABLE] {
        let len: usize = sarc::get(&fes, p).ok_or_else(|| E::Msg(format!("fire boulders: missing {p}")))?.data.len();
        m.sizes.push((p.to_string(), file_size(rst, &fnear, p, len)?));
    }
    pk::grown(&mut m, rst, &fes, &[&fbase]);
    pk::packed(&mut m, BULLET_CLASS, &fbytes, fpid)?;
    pk::rows_as("fire boulders", &mut t.info, &mut t.game, BULLET_BASE, BULLET_CLASS, fraw.len(), fbytes.len())?;
    if !t.tag.tags_of(BULLET_BASE).is_empty() {
        pk::tags_as("fire boulders", &mut t.tag, BULLET_BASE, BULLET_CLASS)?;
    }

    t.outs(&mut m.outs)?;
    Ok(m)
}

pub fn write(rf: &mut Romfs, pk: &Pack, rst: &mut Option<Rst>) -> Res<usize> {
    pk::write_staged(rf, pk, rst, "fire boulders: no size table", stage_pack)
}

fn pick_hash(raws: &[&[u8]], taken: &mut Vec<u64>, tag: &str) -> u64 {
    let mut n: u32 = 0;
    loop {
        let h: u64 = fresh(raws, &format!("{SEED} {tag} {n}"));
        if !taken.contains(&h) {
            taken.push(h);
            return h;
        }
        n += 1;
    }
}

pub fn place(y: &mut Byml, raws: &[&[u8]], map: &str) -> Res<usize> {
    let mut taken: Vec<u64> = Vec::new();
    for a in y.root.get("Actors").and_then(|a| a.as_arr()).unwrap_or(&[]) {
        taken.extend(hash_of(a));
    }
    let mut made: Vec<Node> = Vec::new();
    for l in LANES.iter().filter(|l| l.map == map) {
        let mh: u64 = pick_hash(raws, &mut taken, l.name);
        let ah: u64 = pick_hash(raws, &mut taken, &format!("{} anchor", l.name));
        let mut mgr: Node = actor(CLASS, mh, l.start, [0.0; 3]);
        let mut dynm: Node = Node::Map(Vec::new());
        dynm.set(ROOM, Node::I32(l.room));
        mgr.set("Dynamic", dynm);
        mgr.set("Links", Node::Arr(vec![reference(mh, ah)]));
        let mut an: Node = actor(ANCHOR, ah, l.end, [0.0; 3]);
        let mut adyn: Node = Node::Map(Vec::new());
        adyn.set(ROOM, Node::I32(l.room));
        an.set("Dynamic", adyn);
        made.push(mgr);
        made.push(an);
    }
    let count: usize = made.len();
    list(y, "Actors")?.extend(made);
    Ok(count)
}

pub fn stage(rf: &mut Romfs, have: Have) -> Res<Vec<Out>> {
    let mut maps: BS<&str> = BS::new();
    for l in LANES.iter() {
        maps.insert(l.map);
    }
    let mut outs: Vec<Out> = Vec::new();
    for map in maps {
        let path: String = file(map, "Static");
        let z: Vec<u8> = match have(&path) {
            Some(b) => b,
            None => rf.read(&path)?,
        };
        let dict: u32 = dict_id(&z).unwrap_or(BANC_DICT);
        let raw: Vec<u8> = rf.zs.decompress(&z)?;
        let other: String = file(map, "Dynamic");
        let land: Vec<u8> = match have(&other) {
            Some(b) => rf.zs.decompress(&b)?,
            None => rf.zs.decompress(&rf.read(&other)?)?,
        };
        let mut y: Byml = Byml::parse(&raw)?;
        place(&mut y, &[&raw, &land], map)?;
        let bytes: Vec<u8> = y.write()?;
        outs.push(Out { path, old: raw.len(), new: bytes.len(), z: zs::compress_raw(&bytes, Some(dict))? });
    }
    Ok(outs)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::difficulty::ambush::text;

    fn dump() -> Option<PB> {
        std::env::var("OOTRR_ROMFS").ok().map(PB::from).filter(|p| p.join("Banc").is_dir())
    }

    fn none(_: &str) -> Option<Vec<u8>> {
        None
    }

    #[test]
    fn feat_fire_boulders_pack_audits_and_registers_sizes() {
        let Some(root) = dump() else { return };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let rst: Rst = crate::rsizetable::load(&mut rf).unwrap();
        let m: pk::Made = stage_pack(&mut rf, &none, &rst).unwrap();
        for (class, ai_p) in [(CLASS, OWN_AI), (BULLET_CLASS, BULLET_OWN_AI)] {
            let pack_out: &Out = m.outs.iter().find(|o| o.path == pk::pack_of(class)).unwrap();
            let raw: Vec<u8> = rf.zs.decompress(&pack_out.z).unwrap();
            let es: Vec<Entry> = sarc::parse(&raw).unwrap();
            let ai: &Entry = sarc::get(&es, ai_p).unwrap();
            let a: Ainb = Ainb::parse(&ai.data).unwrap();
            assert!(audit(&a).is_empty(), "{class}: {:?}", audit(&a));
        }
        let pack_out: &Out = m.outs.iter().find(|o| o.path == pk::pack_of(CLASS)).unwrap();
        let raw: Vec<u8> = rf.zs.decompress(&pack_out.z).unwrap();
        let es: Vec<Entry> = sarc::parse(&raw).unwrap();
        let sh: &Entry = sarc::get(&es, OWN_SHOOTER).unwrap();
        let sy: Byml = Byml::parse(&sh.data).unwrap();
        let arr: &[Node] = sy.root.get("ShootableActorSettings").and_then(|n| n.as_arr()).unwrap();
        assert_eq!(arr.len(), 1);
        assert_eq!(arr[0].get("KeyHash"), Some(&Node::U32(BULLET_HASH)));
        assert_eq!(arr[0].get("Actor"), Some(&Node::Str(pk::work(&pk::actor_file(BULLET_CLASS)))));
        let root_ai: Ainb = Ainb::parse(&sarc::get(&es, OWN_AI).unwrap().data).unwrap();
        let root_id: usize = graft::root(&root_ai).unwrap();
        assert_eq!(root_ai.el_type(root_id), SEQUENTIAL);
        let b_out: &Out = m.outs.iter().find(|o| o.path == pk::pack_of(BULLET_CLASS)).unwrap();
        let b_es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&b_out.z).unwrap()).unwrap();
        let b_ai: Ainb = Ainb::parse(&sarc::get(&b_es, BULLET_OWN_AI).unwrap().data).unwrap();
        let b_root: usize = graft::root(&b_ai).unwrap();
        let b_upd: usize = b_ai.params[b_root].group(2).iter().find(|p| b_ai.s(p.b) == "Update").unwrap().a as usize;
        let b_seq: usize = b_ai.params[b_upd].group(2)[0].a as usize;
        assert_eq!(b_ai.el_type(b_seq), SEQUENTIAL);
        let b_sh: Byml = Byml::parse(&sarc::get(&b_es, BULLET_OWN_SHOOTABLE).unwrap().data).unwrap();
        assert_eq!(b_sh.root.get("ShootableType"), Some(&Node::U32(STRAIGHT_TYPE)));
        for p in [
            pk::pack_of(CLASS),
            pk::actor_file(CLASS),
            OWN_AI_INFO.to_string(),
            OWN_AI.to_string(),
            OWN_SHOOTER.to_string(),
            pk::pack_of(BULLET_CLASS),
            pk::actor_file(BULLET_CLASS),
            BULLET_OWN_AI_INFO.to_string(),
            BULLET_OWN_AI.to_string(),
            BULLET_OWN_SHOOTABLE.to_string(),
        ] {
            assert!(m.sizes.iter().any(|(k, _)| k == &p), "missing size for {p}");
        }
    }

    #[test]
    fn feat_fire_boulders_lanes_place_linked_throwers_and_anchors() {
        let Some(root) = dump() else { return };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let outs: Vec<Out> = stage(&mut rf, &none).unwrap();
        assert_eq!(outs.len(), 3);
        for o in &outs {
            let was: Byml = Byml::parse(&rf.zs.decompress(&rf.read(&o.path).unwrap()).unwrap()).unwrap();
            let now: Byml = Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            let w_acts: &[Node] = was.root.get("Actors").and_then(|a| a.as_arr()).unwrap();
            let n_acts: &[Node] = now.root.get("Actors").and_then(|a| a.as_arr()).unwrap();
            let added: &[Node] = &n_acts[w_acts.len()..];
            assert_eq!(added.len(), 2);
            assert_eq!(text(&added[0], "Gyaml"), CLASS);
            assert_eq!(text(&added[1], "Gyaml"), ANCHOR);
            let links: &[Node] = added[0].get("Links").and_then(|l| l.as_arr()).unwrap();
            assert_eq!(links[0].get("Dst"), Some(&Node::U64(hash_of(&added[1]).unwrap())));
        }
    }
}
