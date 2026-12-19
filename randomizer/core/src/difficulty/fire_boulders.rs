use std::collections::BTreeSet as BS;

use crate::ainb::build::{Spec, PTR, QUERY};
use crate::ainb::{audit, graft, retitle, Ainb};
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
pub const CLASS: &str = "Obj_FallingRockManager_DodongoFire";
pub const BULLET: &str = "DungeonBossDodongo_Bullet_StrongFire";
pub const BULLET_KEY: &str = "DungeonBossDodongo_StrongFire";
pub const BULLET_HASH: u32 = 1207722486;
pub const SEED: &str = "ootrr fire boulders";

const BASE_AI: &str = "AI/Obj_FallingRockManager_A_04.root.ainb";
const DODONGO_SHOOTER: &str = "Component/ShooterParam/Enemy_DungeonBoss_Dodongo.game__component__ShooterParam.bgyml";
const OWN_AI: &str = "AI/Obj_FallingRockManager_DodongoFire.root.ainb";
const OWN_AI_INFO: &str = "AI/AIInfo/Obj_FallingRockManager_DodongoFire.engine__actor__AIInfo.bgyml";
const OWN_SHOOTER: &str = "Component/ShooterParam/Obj_FallingRockManager_DodongoFire.game__component__ShooterParam.bgyml";

const COOLDOWN_FRAMES: f32 = 90.0;
const COOLDOWN_RAND: f32 = 30.0;
const RANGE: f32 = 30.0;
const SPEED: f32 = 10.0;
const SCALE_FRAMES: f32 = 20.0;
const MAX_AFTER_CORNER: f32 = 0.5;
const LIFT: f32 = 0.6;
const EXTRA_HEAP: i32 = 0x20000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lane {
    pub name: &'static str,
    pub map: &'static str,
    pub room: i32,
    pub start: [f32; 3],
    pub end: [f32; 3],
}

pub const LANES: [Lane; 3] = [
    Lane { name: "gtg_r0_fireboulder", map: "GerudoTrainingGround", room: 0, start: [-7.5, 99.25 + LIFT, -2.5], end: [3.5, 99.25 + LIFT, -2.5] },
    Lane { name: "spirit_r0_fireboulder", map: "SpiritTemple", room: 0, start: [-5.0, 100.25 + LIFT, -4.0], end: [5.0, 100.25 + LIFT, -4.0] },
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

fn shooter_param() -> Res<Vec<u8>> {
    let mut entry: Node = Node::Map(Vec::new());
    entry.set("Actor", Node::Str(pk::work(&pk::actor_file(BULLET))));
    entry.set("CreateMethod", Node::I32(1182125243));
    entry.set("CreateNumOnInitialization", Node::I32(1));
    entry.set("CreatePriority", Node::Str("High".to_string()));
    entry.set("InvalidAlphaFadeIn", Node::Bool(false));
    entry.set("IsAttachInitAllCreate", Node::Bool(false));
    entry.set("IsMakeReserveActor", Node::Bool(true));
    entry.set("IsMakeReserveActorShooting", Node::Bool(false));
    entry.set("IsWaitCreationChangeReadyState", Node::Bool(true));
    entry.set("KeyHash", Node::U32(BULLET_HASH));
    entry.set("MaxActors", Node::I32(2));
    entry.set("ParamNum", Node::I32(12));
    let mut root: Node = Node::Map(Vec::new());
    root.set("ShootableActorSettings", Node::Arr(vec![entry]));
    Byml { root, version: 7, big: false }.write()
}

fn ai_info() -> Res<Vec<u8>> {
    let mut root: Node = Node::Map(Vec::new());
    root.set("RootAIRef", Node::Str(format!("Work/AI/Root/{CLASS}.root.ain")));
    Byml { root, version: 7, big: false }.write()
}

fn build_ai(base_raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(base_raw)?;
    retitle(&mut a, &format!("{CLASS}.root"));

    let empty_s: Vec<u8> = strb(&mut a, "");
    let ref_s: Vec<u8> = strb(&mut a, "Reference");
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

    let anchor: usize = a.add_node(
        &Spec::query("QueryActorGetReferenceLinkDstActorInfo", "fb anchor")
            .idle(3, "LinkDstInstanceName", empty_s.clone())
            .idle(3, "LinkName", ref_s)
            .spare(0, "TransceiverID")
            .spare(1, "IsValid")
            .spare(1, "IsValidPreActor")
            .spare(1, "PreActorIsDisableDisplay")
            .spare(4, "LastAngularVelocity")
            .spare(4, "LastLinearVelocity")
            .out(4, "Position")
            .spare(4, "PreActorPos")
            .spare(4, "PreActorRot")
            .spare(4, "Rotation")
            .spare_ptr("BaseProcID", "const u32")
            .spare_ptr("PreActorRotMat33f", rot_cls)
            .spare_ptr("RotationMat33f", rot_cls),
    )?;

    let mut s_ld: Spec = Spec::node("QueryMathCalcDirAndDistToTarget", "fb lane_dir")
        .prop(1, "CalcOnXZPlane", b32(true))
        .prop(1, "OutputOnlyOnEnter", b32(false))
        .linked(4, "StartPosition", home, 0)
        .linked(4, "TargetPosition", anchor, 2)
        .spare(2, "TargetDistance")
        .spare(2, "TargetWorldYDistance")
        .out(4, "TargetDirection");
    s_ld.role = QUERY;
    let lane_dir: usize = a.add_node(&s_ld)?;

    let vel: usize = a.add_node(
        &Spec::query("QueryMathMulF32AndVector3f", "fb vel")
            .constant(2, "F32", f32b(SPEED))
            .linked(4, "Vector", lane_dir, 0)
            .out(4, "Vector"),
    )?;

    let ow0: usize = a.add_node(&Spec::query("QueryGenericMakeOverwriteParam", "fb ow0").out_ptr("OverwriteParam", ow_cls))?;

    let k_c1: Vec<u8> = strb(&mut a, "DungeonBossDodongo_Bullet_Fire_FirstCornerPos");
    let ow1: usize = a.add_node(
        &Spec::query("QueryBlackboardOverwriteParamAddVec3f", "fb ow1")
            .prop(3, "Key", k_c1)
            .linked(4, "Vector", anchor, 2)
            .linked_ptr("OverwriteParam", ow_cls, ow0)
            .out_ptr("OverwriteParam", ow_cls),
    )?;

    let k_c2: Vec<u8> = strb(&mut a, "DungeonBossDodongo_Bullet_Fire_SecondCornerPos");
    let ow2: usize = a.add_node(
        &Spec::query("QueryBlackboardOverwriteParamAddVec3f", "fb ow2")
            .prop(3, "Key", k_c2)
            .linked(4, "Vector", anchor, 2)
            .linked_ptr("OverwriteParam", ow_cls, ow1)
            .out_ptr("OverwriteParam", ow_cls),
    )?;

    let k_dist: Vec<u8> = strb(&mut a, "DungeonBossDodongo_Bullet_Fire_MaxFlightDistance");
    let ow3: usize = a.add_node(
        &Spec::query("QueryBlackboardOverwriteParamAddF32", "fb ow3")
            .prop(3, "Key", k_dist)
            .constant(2, "F32", f32b(MAX_AFTER_CORNER))
            .linked_ptr("OverwriteParam", ow_cls, ow2)
            .out_ptr("OverwriteParam", ow_cls),
    )?;

    let k_s1: Vec<u8> = strb(&mut a, "DungeonBossDodongo_Bullet_Fire_FirstSpeed");
    let ow4: usize = a.add_node(
        &Spec::query("QueryBlackboardOverwriteParamAddF32", "fb ow4")
            .prop(3, "Key", k_s1)
            .constant(2, "F32", f32b(SPEED))
            .linked_ptr("OverwriteParam", ow_cls, ow3)
            .out_ptr("OverwriteParam", ow_cls),
    )?;

    let k_s2: Vec<u8> = strb(&mut a, "DungeonBossDodongo_Bullet_Fire_SecondSpeed");
    let ow5: usize = a.add_node(
        &Spec::query("QueryBlackboardOverwriteParamAddF32", "fb ow5")
            .prop(3, "Key", k_s2)
            .constant(2, "F32", f32b(SPEED))
            .linked_ptr("OverwriteParam", ow_cls, ow4)
            .out_ptr("OverwriteParam", ow_cls),
    )?;

    let k_sc: Vec<u8> = strb(&mut a, "DungeonBossDodongo_Bullet_Fire_MaxScaleApproachFrame");
    let ow6: usize = a.add_node(
        &Spec::query("QueryBlackboardOverwriteParamAddF32", "fb ow6")
            .prop(3, "Key", k_sc)
            .constant(2, "F32", f32b(SCALE_FRAMES))
            .linked_ptr("OverwriteParam", ow_cls, ow5)
            .out_ptr("OverwriteParam", ow_cls),
    )?;

    let k_tn: Vec<u8> = strb(&mut a, "DungeonBossDodongo_Bullet_Fire_TurnNum");
    let ow7: usize = a.add_node(
        &Spec::query("QueryBlackboardOverwriteParamAddS32", "fb ow7")
            .prop(3, "Key", k_tn)
            .constant(0, "S32", s32(0))
            .linked_ptr("OverwriteParam", ow_cls, ow6)
            .out_ptr("OverwriteParam", ow_cls),
    )?;

    let k_wc: Vec<u8> = strb(&mut a, "DungeonBossDodongo_Bullet_Fire_IsWallCheckMove");
    let ow8: usize = a.add_node(
        &Spec::query("QueryBlackboardOverwriteParamAddBool", "fb ow8")
            .prop(3, "Key", k_wc)
            .constant(1, "Bool", b32(false))
            .linked_ptr("OverwriteParam", ow_cls, ow7)
            .out_ptr("OverwriteParam", ow_cls),
    )?;

    let k_rv: Vec<u8> = strb(&mut a, "DungeonBossDodongo_Bullet_Fire_IsReverse");
    let ow9: usize = a.add_node(
        &Spec::query("QueryBlackboardOverwriteParamAddBool", "fb ow9")
            .prop(3, "Key", k_rv)
            .constant(1, "Bool", b32(false))
            .linked_ptr("OverwriteParam", ow_cls, ow8)
            .out_ptr("OverwriteParam", ow_cls),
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
            .idle(1, "IsSetParentChildDependency", b32(false))
            .constant(2, "PrepareScale", f32b(1.0))
            .constant(3, "ActorName", key_s.clone())
            .constant(3, "TrackBoneName", empty_s)
            .linked(4, "PreparePos", home, 0)
            .linked_ptr("OverwriteParam", ow_cls, ow9)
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
            .linked(4, "InitVel", vel, 0)
            .idle_ptr("ActorNameHash", "const u32")
            .idle_ptr("OverwriteParam", ow_cls),
    )?;

    let root: usize = a.add_node(
        &Spec::composite(1, "fb root")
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

    let _ = PTR;
    graft::set_root(&mut a, root)?;
    let issues: Vec<String> = audit(&a);
    if !issues.is_empty() {
        return Err(E::Msg(format!("fire boulders: AI audit failed: {}", issues.join("; "))));
    }
    a.write()
}

pub fn build_pack(base: &[Entry], from: &str, class: &str) -> Res<Vec<Entry>> {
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
    sarc::set(&mut es, OWN_AI_INFO, ai_info()?);
    sarc::set(&mut es, OWN_AI, ai_bytes);
    sarc::set(&mut es, OWN_SHOOTER, shooter_param()?);
    Ok(es)
}

pub fn stage_pack(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst) -> Res<pk::Made> {
    if rf.has(&pk::pack_of(CLASS))? {
        return Err(E::Msg(format!("fire boulders: the game already ships {CLASS}")));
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
    if let Some(sh) = sarc::get(&des, DODONGO_SHOOTER) {
        near.push((sh.name.clone(), sh.data.len()));
    }
    let es: Vec<Entry> = build_pack(&base, BASE, CLASS)?;
    let raw: Vec<u8> = sarc::write(&es)?;
    let own: String = pk::actor_file(CLASS);
    for p in [own.as_str(), OWN_AI_INFO, OWN_AI, OWN_SHOOTER] {
        let len: usize = sarc::get(&es, p).ok_or_else(|| E::Msg(format!("fire boulders: missing {p}")))?.data.len();
        m.sizes.push((p.to_string(), file_size(rst, &near, p, len)?));
    }
    pk::grown(&mut m, rst, &es, &[&base]);
    pk::packed(&mut m, CLASS, &raw, pid)?;
    pk::rows_by("fire boulders", &mut t.info, &mut t.game, BASE, CLASS, |own| Ok(own + EXTRA_HEAP), &[])?;
    if !t.tag.tags_of(BASE).is_empty() {
        pk::tags_as("fire boulders", &mut t.tag, BASE, CLASS)?;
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
        let pack_out: &Out = m.outs.iter().find(|o| o.path == pk::pack_of(CLASS)).unwrap();
        let raw: Vec<u8> = rf.zs.decompress(&pack_out.z).unwrap();
        let es: Vec<Entry> = sarc::parse(&raw).unwrap();
        let ai: &Entry = sarc::get(&es, OWN_AI).unwrap();
        let a: Ainb = Ainb::parse(&ai.data).unwrap();
        assert!(audit(&a).is_empty(), "{:?}", audit(&a));
        let sh: &Entry = sarc::get(&es, OWN_SHOOTER).unwrap();
        let sy: Byml = Byml::parse(&sh.data).unwrap();
        let arr: &[Node] = sy.root.get("ShootableActorSettings").and_then(|n| n.as_arr()).unwrap();
        assert_eq!(arr.len(), 1);
        assert_eq!(arr[0].get("KeyHash"), Some(&Node::U32(BULLET_HASH)));
        for p in [pk::pack_of(CLASS), pk::actor_file(CLASS), OWN_AI_INFO.to_string(), OWN_AI.to_string(), OWN_SHOOTER.to_string()] {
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
