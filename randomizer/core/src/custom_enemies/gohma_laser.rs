use crate::ainb::build::Spec;
use crate::ainb::graft::{root as graph_root, SEQUENTIAL};
use crate::ainb::{retitle, Ainb, Plug};
use crate::byml::{Byml, Node};
use crate::cow_clone::rows::heap;
use crate::custom_enemies::floormaster_mini as fm;
use crate::custom_enemies::pack::{self, actor_file, current, pack_of, packed, read_z, rows_by, tags, work, Made, Tables};
use crate::custom_enemies::readback as rb;
use crate::difficulty::backup::feed;
use crate::difficulty::hook::{flag, PARALLEL};
use crate::error::{Error as E, Res};
use crate::flow_locations::dict_id;
use crate::modpack::Pack;
use crate::pickup_pack::sizes::file_size;
use crate::pickup_pack::PACK_DICT;
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::sarc::{self, Entry};
use crate::staging::Out;
use crate::zs;

pub const BASE: &str = "Enemy_DungeonBoss_Gohma";
pub const CLASS: &str = "Enemy_C_GohmaLaser";
pub const BEAM_BASE: &str = "BeamosBeam";
pub const BEAM_CLASS: &str = "BeamosBeam_C_Gohma";
pub const BEAMOS_BASE: &str = "Enemy_Beamos";
pub const MAP: &str = "Banc/InsideTheDekuTree/InsideTheDekuTree_Static.bcett.byml.zs";
pub const GOHMA_HASH: u64 = 15_302_759_724_049_838_417;
pub const HEAP_ROOM: i32 = 0x20000;
pub const SHOOTER_SRC: &str = "Component/ShooterParam/Enemy_Beamos.game__component__ShooterParam.bgyml";
pub const SHOOTER_CLONE: &str = "Component/ShooterParam/Enemy_C_GohmaLaser.game__component__ShooterParam.bgyml";
pub const BEAM_BB_TABLE_OWN: &str = "Component/Blackboard/BlackboardParamTable/BeamosBeam.engine__component__BlackboardParamTable.bgyml";
pub const BEAM_BB_TABLE_CLONE: &str = "Component/Blackboard/BlackboardParamTable/BeamosBeam_C_Gohma.engine__component__BlackboardParamTable.bgyml";
pub const BEAM_BB_INFO_OWN: &str = "Component/Blackboard/BlackboardInfo/BeamosBeam.engine__component__BlackboardInfo.bgyml";
pub const BEAM_BB_INFO_CLONE: &str = "Component/Blackboard/BlackboardInfo/BeamosBeam_C_Gohma.engine__component__BlackboardInfo.bgyml";
pub const BSA_OWN: &str = "Component/BSAParam/Enemy_DungeonBoss_Gohma.game__component__BSAParam.bgyml";
pub const BSA_CLONE: &str = "Component/BSAParam/Enemy_C_GohmaLaser.game__component__BSAParam.bgyml";
pub const UTILITY_OWN: &str = "AI/Enemy_DungeonBoss_Gohma.utility.root.ainb";
pub const UTILITY_CLONE: &str = "AI/Enemy_C_GohmaLaser.utility.root.ainb";
pub const UTILITY_OWN_WORK: &str = "Work/AI/Root/Enemy_DungeonBoss_Gohma.utility.root.ain";
pub const UTILITY_CLONE_WORK: &str = "Work/AI/Root/Enemy_C_GohmaLaser.utility.root.ain";
pub const EYE_BONE: &str = "Eyeball";
pub const BEAM_KEY: &str = "Beam";
pub const COOLDOWN_FRAMES: f32 = 120.0;
pub const DURATION_FRAMES: f32 = 180.0;
pub const BEAM_RANGE: f32 = 50.0;
pub const BEAM_RADIUS_SCALE: f32 = 2.5;
pub const LAND_BATTLE_VERB: i32 = 12;
pub const STUN_ATTR: i32 = 3;
pub const SEED: &str = "ootrr gohma laser poc";
pub const NOTE: &str = "Queen Gohma laser POC: replaces Queen Gohma in the Deku Tree with a custom copy that fires a Beamos laser from her eye.";

const BOOL_SEL: u16 = 7;
const COUNTER: &str = "ExecuteGenericCounter";
const PREPARE: &str = "ExecuteShooterPrepare";
const SHOOT: &str = "OneShotShooterShoot";
const SLEEP: &str = "OneShotShooterRequestSleep";
const Q_BRAIN_VERB: &str = "QueryBSAIsBrainVerb";
const Q_ACT_ATTR: &str = "QueryBSAIsActionVerbAttribute";
const Q_INVERT: &str = "QueryInvertBool";
const Q_AND: &str = "QueryLogicalConjunction";
const OVER: &str = "bb::OverwriteParam";
const MAT33: &str = "const sead::Matrix33f";
const U32_PTR: &str = "const u32";

pub fn sources() -> Vec<String> {
    vec![pack_of(BASE), pack_of(BEAM_BASE), pack_of(BEAMOS_BASE), MAP.to_string()]
}

fn get<'a>(es: &'a [Entry], p: &str) -> Res<&'a Entry> {
    es.iter().find(|e| e.name == p).ok_or_else(|| E::Msg(format!("gohma laser: pack has no {p}")))
}

fn xyz(x: f32, y: f32, z: f32) -> Vec<u8> {
    [x, y, z].iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn key(a: &mut Ainb, k: &str) -> Vec<u8> {
    a.pool.add(k).to_le_bytes().to_vec()
}

pub fn beam_bb_table(base: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(base)?;
    let arr: &mut Vec<Node> = y.root.get_mut("BlackboardParamF32Array").and_then(|v| match v { Node::Arr(a) => Some(a), _ => None }).ok_or(E::Format("gohma laser: beam table has no BlackboardParamF32Array"))?;
    let mut power: bool = false;
    let mut range: bool = false;
    let mut radius: bool = false;
    for row in arr.iter_mut() {
        match row.get("BBKey").and_then(|v| v.as_str()) {
            Some("BeamPowerRate") => {
                row.set("InitVal", Node::F32(1.0));
                power = true;
            }
            Some("BeamosBeamRange") => {
                row.set("InitVal", Node::F32(BEAM_RANGE));
                row.set("IsInstanceParam", Node::Bool(false));
                range = true;
            }
            Some("BeamRadiusScale") => {
                row.set("InitVal", Node::F32(BEAM_RADIUS_SCALE));
                radius = true;
            }
            _ => {}
        }
    }
    if !power || !range || !radius {
        return Err(E::Format("gohma laser: beam table missing BeamPowerRate, BeamosBeamRange, or BeamRadiusScale"));
    }
    y.write()
}

pub fn beam_bb_info(base: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(base)?;
    let arr: &mut Vec<Node> = y.root.get_mut("BlackboardParamTables").and_then(|v| match v { Node::Arr(a) => Some(a), _ => None }).ok_or(E::Format("gohma laser: beam info has no BlackboardParamTables"))?;
    if arr.is_empty() {
        return Err(E::Format("gohma laser: beam info has empty BlackboardParamTables"));
    }
    arr[0] = Node::Str(work(BEAM_BB_TABLE_CLONE));
    y.write()
}

pub fn shooter_param(base: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(base)?;
    let arr: &mut Vec<Node> = y.root.get_mut("ShootableActorSettings").and_then(|v| match v { Node::Arr(a) => Some(a), _ => None }).ok_or(E::Format("gohma laser: shooter has no ShootableActorSettings"))?;
    let first: &mut Node = arr.first_mut().ok_or(E::Format("gohma laser: shooter has empty ShootableActorSettings"))?;
    first.set("Actor", Node::Str(work(&actor_file(BEAM_CLASS))));
    y.write()
}

pub fn bsa_param(base: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(base)?;
    if y.root.get("UtilityAinPath").and_then(|v| v.as_str()) != Some(UTILITY_OWN_WORK) {
        return Err(E::Format("gohma laser: Gohma BSAParam UtilityAinPath mismatch"));
    }
    y.root.set("UtilityAinPath", Node::Str(UTILITY_CLONE_WORK.to_string()));
    y.write()
}

pub fn utility_root(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    retitle(&mut a, fm::stem(UTILITY_CLONE));
    let top: usize = graph_root(&a).ok_or(E::Format("gohma laser: Gohma utility root missing"))?;
    if a.el_type(top) != PARALLEL {
        return Err(E::Format("gohma laser: Gohma utility root is not Simultaneous"));
    }
    let s = |n: &str| -> String { format!("{SEED} {n}") };
    let wait_off: usize = a.add_node(
        &Spec::node(COUNTER, &s("cooldown"))
            .prop(0, "ResultBeforeFinish", 1i32.to_le_bytes().to_vec())
            .prop(0, "ResultOnFinish", 2i32.to_le_bytes().to_vec())
            .prop(2, "BaseFrameTime", COOLDOWN_FRAMES.to_le_bytes().to_vec())
            .prop(2, "RandomTimeMax", 0.0f32.to_le_bytes().to_vec())
            .spare(2, "ElapsedFrameTime")
            .spare(2, "PercentComplete")
            .spare(2, "RemainingFrameTime"),
    )?;
    let beam_k: Vec<u8> = key(&mut a, BEAM_KEY);
    let bone_k: Vec<u8> = key(&mut a, EYE_BONE);
    let prep: usize = a.add_node(
        &Spec::node(PREPARE, &s("prepare"))
            .prop(1, "IsSuccessOnPrepare", flag(false))
            .idle(0, "ShootedIndex", (-1i32).to_le_bytes().to_vec())
            .idle(1, "IsEnabledAttention", flag(false))
            .constant(1, "IsSetParentChildDependency", flag(true))
            .idle(2, "PrepareScale", (-1.0f32).to_le_bytes().to_vec())
            .constant(3, "ActorName", beam_k.clone())
            .constant(3, "TrackBoneName", bone_k)
            .idle(4, "PreparePos", xyz(0.0, 0.0, 0.0))
            .idle_ptr("OverwriteParam", OVER)
            .idle_ptr("PrepareRot", MAT33)
            .spare(0, "ShootableIndex"),
    )?;
    let shoot: usize = a.add_node(
        &Spec::node(SHOOT, &s("shoot"))
            .prop(1, "ExecuteEveryFrame", flag(false))
            .idle(0, "ActorIndex", (-1i32).to_le_bytes().to_vec())
            .idle(0, "AddDamage", 0i32.to_le_bytes().to_vec())
            .idle(0, "AttackParamAttackType", 1i32.to_le_bytes().to_vec())
            .constant(0, "LayerSensor", 8i32.to_le_bytes().to_vec())
            .idle(1, "IsAddBaseAttack", flag(false))
            .idle(1, "IsSetLayerSensorFromAffiliation", flag(false))
            .idle(2, "DamageRate", 1.0f32.to_le_bytes().to_vec())
            .constant(3, "ActorName", beam_k.clone())
            .idle(4, "InitAngularVel", xyz(0.0, 0.0, 0.0))
            .idle(4, "InitVel", xyz(0.0, 0.0, 0.0))
            .idle_ptr("ActorNameHash", U32_PTR)
            .idle_ptr("OverwriteParam", OVER),
    )?;
    let hold: usize = a.add_node(
        &Spec::node(COUNTER, &s("duration"))
            .prop(0, "ResultBeforeFinish", 1i32.to_le_bytes().to_vec())
            .prop(0, "ResultOnFinish", 2i32.to_le_bytes().to_vec())
            .prop(2, "BaseFrameTime", DURATION_FRAMES.to_le_bytes().to_vec())
            .prop(2, "RandomTimeMax", 0.0f32.to_le_bytes().to_vec())
            .spare(2, "ElapsedFrameTime")
            .spare(2, "PercentComplete")
            .spare(2, "RemainingFrameTime"),
    )?;
    let sleep: usize = a.add_node(
        &Spec::node(SLEEP, &s("sleep"))
            .prop(1, "ExecuteEveryFrame", flag(false))
            .constant(0, "Index", 0i32.to_le_bytes().to_vec())
            .constant(3, "ActorName", beam_k.clone())
            .idle_ptr("ActorNameHash", U32_PTR),
    )?;
    let seq: usize = a.add_node(
        &Spec::composite(SEQUENTIAL, &s("loop"))
            .prop(0, "BusyPolicy", 2i32.to_le_bytes().to_vec())
            .prop(0, "NumLoop", 0i32.to_le_bytes().to_vec())
            .prop(0, "PlayPolicy", 0i32.to_le_bytes().to_vec())
            .prop(0, "ResultPolicy", 0i32.to_le_bytes().to_vec())
            .prop(1, "IsDelayJudge", flag(false))
            .prop(1, "IsLoop", flag(true))
            .prop(1, "IsUpdateNextInFrame", flag(true))
            .kid(wait_off, "")
            .kid(prep, "")
            .kid(shoot, "")
            .kid(hold, "")
            .kid(sleep, ""),
    )?;
    let stop: usize = a.add_node(
        &Spec::node(SLEEP, &s("stop"))
            .prop(1, "ExecuteEveryFrame", flag(false))
            .constant(0, "Index", 0i32.to_le_bytes().to_vec())
            .constant(3, "ActorName", beam_k)
            .idle_ptr("ActorNameHash", U32_PTR),
    )?;
    let q_land: usize = a.add_node(
        &Spec::query(Q_BRAIN_VERB, &s("is_land"))
            .constant(0, "BrainBerb", LAND_BATTLE_VERB.to_le_bytes().to_vec())
            .out(1, "Bool"),
    )?;
    let q_stun: usize = a.add_node(
        &Spec::query(Q_ACT_ATTR, &s("is_stun"))
            .constant(0, "Attribute", STUN_ATTR.to_le_bytes().to_vec())
            .out(1, "Bool"),
    )?;
    let q_not_stun: usize = a.add_node(
        &Spec::query(Q_INVERT, &s("not_stun"))
            .linked(1, "Bool", q_stun, 0)
            .out(1, "Bool"),
    )?;
    feed(&mut a, q_stun, q_not_stun, "Bool")?;
    let q_can: usize = a.add_node(
        &Spec::query(Q_AND, &s("can_fire"))
            .linked(1, "ValueA", q_land, 0)
            .linked(1, "ValueB", q_not_stun, 0)
            .out(1, "Result"),
    )?;
    feed(&mut a, q_land, q_can, "Bool")?;
    feed(&mut a, q_not_stun, q_can, "Bool")?;
    let gate: usize = a.add_node(
        &Spec::composite(BOOL_SEL, &s("gate"))
            .prop(0, "CalculateTiming", 0i32.to_le_bytes().to_vec())
            .prop(1, "ChildFrameSync", flag(false))
            .prop(1, "InputValue", flag(false))
            .prop(1, "IsNoSelectWhenChildBusy", flag(false))
            .linked(1, "Input", q_can, 0)
            .kid(seq, "True")
            .kid(stop, "False"),
    )?;
    feed(&mut a, q_can, gate, "Result")?;
    let empty: u32 = a.pool.add("");
    let at: usize = a.params[top].group(2).len();
    a.params[top].add_plug(2, at, Plug { a: gate as u32, b: empty, extra: Vec::new() })?;
    rb::sound(&a, format_args!("gohma laser: "), "; ")?;
    rb::graph(&a, rb::Keep::Links, E::Format("gohma laser: written utility graph does not read back"))
}

pub fn swap_map(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let actors: &mut Vec<Node> = y.root.get_mut("Actors").and_then(|v| match v { Node::Arr(a) => Some(a), _ => None }).ok_or(E::Format("gohma laser: Deku Tree map has no Actors"))?;
    let mut hits: usize = 0;
    for a in actors.iter_mut() {
        let h: Option<u64> = match a.get("Hash") {
            Some(Node::U64(v)) => Some(*v),
            Some(Node::I64(v)) => Some(*v as u64),
            _ => None,
        };
        if h == Some(GOHMA_HASH) && a.get("Gyaml").and_then(|v| v.as_str()) == Some(BASE) {
            a.set("Gyaml", Node::Str(CLASS.to_string()));
            hits += 1;
        }
    }
    if hits != 1 {
        return Err(E::Msg(format!("gohma laser: expected 1 Gohma in Deku Tree map, found {hits}")));
    }
    y.write()
}

pub fn stage(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst) -> Res<Made> {
    let mut m: Made = Made::default();
    let mut t: Tables = Tables::load(rf, have)?;

    let beam_bz: Vec<u8> = read_z(rf, have, &pack_of(BEAM_BASE))?;
    let beam_braw: Vec<u8> = rf.zs.decompress(&beam_bz)?;
    let beam_base: Vec<Entry> = sarc::parse(&beam_braw)?;
    let beam_pid: u32 = dict_id(&beam_bz).unwrap_or(PACK_DICT);
    let beam_near: Vec<(String, usize)> = beam_base.iter().map(|e| (e.name.clone(), e.data.len())).collect();
    let bb_tab: Vec<u8> = beam_bb_table(&get(&beam_base, BEAM_BB_TABLE_OWN)?.data)?;
    let bb_inf: Vec<u8> = beam_bb_info(&get(&beam_base, BEAM_BB_INFO_OWN)?.data)?;
    let beam_ap: Vec<u8> = pack::actor_param_with(BEAM_BASE, &[("BlackboardRef", format!("?{BEAM_BB_INFO_CLONE}"))])?;
    let mut beam_es: Vec<Entry> = beam_base.clone();
    beam_es.push(Entry { name: BEAM_BB_TABLE_CLONE.to_string(), data: bb_tab.clone() });
    beam_es.push(Entry { name: BEAM_BB_INFO_CLONE.to_string(), data: bb_inf.clone() });
    beam_es.push(Entry { name: actor_file(BEAM_CLASS), data: beam_ap.clone() });
    let beam_raw: Vec<u8> = sarc::write(&beam_es)?;
    for (p, len) in [(BEAM_BB_TABLE_CLONE, bb_tab.len()), (BEAM_BB_INFO_CLONE, bb_inf.len())] {
        m.sizes.push((p.to_string(), file_size(rst, &beam_near, p, len)?));
    }
    let beam_own: String = actor_file(BEAM_CLASS);
    m.sizes.push((beam_own.clone(), file_size(rst, &beam_near, &beam_own, beam_ap.len())?));
    packed(&mut m, BEAM_CLASS, &beam_raw, beam_pid)?;
    rows_by("gohma laser", &mut t.info, &mut t.game, BEAM_BASE, BEAM_CLASS, |own| heap(own, beam_braw.len(), beam_raw.len()), &[])?;
    tags(&mut t.tag, BEAM_BASE, BEAM_CLASS)?;

    let beamos_bz: Vec<u8> = read_z(rf, have, &pack_of(BEAMOS_BASE))?;
    let beamos_braw: Vec<u8> = rf.zs.decompress(&beamos_bz)?;
    let beamos_es: Vec<Entry> = sarc::parse(&beamos_braw)?;
    let beamos_near: Vec<(String, usize)> = beamos_es.iter().map(|e| (e.name.clone(), e.data.len())).collect();
    let shooter_data: Vec<u8> = shooter_param(&get(&beamos_es, SHOOTER_SRC)?.data)?;

    let gohma_bz: Vec<u8> = read_z(rf, have, &pack_of(BASE))?;
    let gohma_braw: Vec<u8> = rf.zs.decompress(&gohma_bz)?;
    let gohma_base: Vec<Entry> = sarc::parse(&gohma_braw)?;
    let gohma_pid: u32 = dict_id(&gohma_bz).unwrap_or(PACK_DICT);
    let gohma_near: Vec<(String, usize)> = gohma_base.iter().map(|e| (e.name.clone(), e.data.len())).collect();
    let bsa_data: Vec<u8> = bsa_param(&get(&gohma_base, BSA_OWN)?.data)?;
    let util_data: Vec<u8> = utility_root(&get(&gohma_base, UTILITY_OWN)?.data)?;
    let gohma_ap: Vec<u8> = pack::actor_param_with(BASE, &[("BSARef", format!("?{BSA_CLONE}")), ("ShooterRef", format!("?{SHOOTER_CLONE}"))])?;
    let mut gohma_es: Vec<Entry> = gohma_base.clone();
    gohma_es.push(Entry { name: SHOOTER_CLONE.to_string(), data: shooter_data.clone() });
    gohma_es.push(Entry { name: BSA_CLONE.to_string(), data: bsa_data.clone() });
    gohma_es.push(Entry { name: UTILITY_CLONE.to_string(), data: util_data.clone() });
    gohma_es.push(Entry { name: actor_file(CLASS), data: gohma_ap.clone() });
    let gohma_raw: Vec<u8> = sarc::write(&gohma_es)?;
    m.sizes.push((SHOOTER_CLONE.to_string(), file_size(rst, &beamos_near, SHOOTER_CLONE, shooter_data.len())?));
    for (p, len) in [(BSA_CLONE, bsa_data.len()), (UTILITY_CLONE, util_data.len())] {
        m.sizes.push((p.to_string(), file_size(rst, &gohma_near, p, len)?));
    }
    let gohma_own: String = actor_file(CLASS);
    m.sizes.push((gohma_own.clone(), file_size(rst, &gohma_near, &gohma_own, gohma_ap.len())?));
    packed(&mut m, CLASS, &gohma_raw, gohma_pid)?;
    rows_by("gohma laser", &mut t.info, &mut t.game, BASE, CLASS, |own| heap(own + HEAP_ROOM, gohma_braw.len(), gohma_raw.len()), &[])?;
    tags(&mut t.tag, BASE, CLASS)?;

    let (map_raw, map_id): (Vec<u8>, u32) = current(rf, have, MAP)?;
    let map_new: Vec<u8> = swap_map(&map_raw)?;
    m.outs.push(Out { path: MAP.to_string(), z: zs::compress_raw(&map_new, Some(map_id))?, old: map_raw.len(), new: map_new.len() });
    t.outs(&mut m.outs)?;
    Ok(m)
}

pub fn write(rf: &mut Romfs, pk: &Pack, rst: &mut Option<Rst>) -> Res<usize> {
    pack::write_staged(rf, pk, rst, "gohma laser: no size table", |rf, have, t| stage(rf, have, t))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::rsizetable;

    fn romfs() -> Option<Romfs> {
        let p: String = std::env::var("OOTRR_ROMFS").ok()?;
        Some(Romfs::open(&PB::from(p)).unwrap())
    }

    #[test]
    fn feat_gohma_laser_utility_graph_audits_and_stages() {
        let Some(mut rf): Option<Romfs> = romfs() else { return };
        let rst: Rst = rsizetable::load(&mut rf).unwrap();
        let m: Made = stage(&mut rf, &|_| None, &rst).unwrap();
        assert!(m.outs.iter().any(|o| o.path == pack_of(BEAM_CLASS)));
        assert!(m.outs.iter().any(|o| o.path == pack_of(CLASS)));
        assert!(m.outs.iter().any(|o| o.path == MAP));
        let g_out: &Out = m.outs.iter().find(|o| o.path == pack_of(CLASS)).unwrap();
        let g_raw: Vec<u8> = rf.zs.decompress(&g_out.z).unwrap();
        let g_es: Vec<Entry> = sarc::parse(&g_raw).unwrap();
        let u_raw: &[u8] = &get(&g_es, UTILITY_CLONE).unwrap().data;
        let a: Ainb = Ainb::parse(u_raw).unwrap();
        assert_eq!(crate::ainb::audit(&a).len(), 0);
        assert_eq!(a.find_els(PREPARE).len(), 1);
        assert_eq!(a.find_els(SHOOT).len(), 1);
        assert_eq!(a.find_els(SLEEP).len(), 2);
        assert_eq!(a.find_els(Q_BRAIN_VERB).len(), 1);
    }
}
