use std::collections::BTreeSet as BS;

use super::{
    ensure_bsa_slot_ainb, param_bool, param_f32, param_str, BehaviorCardDef, ParamDef, ParamDefault,
};
use crate::ainb::build::Spec;
use crate::ainb::{Ainb, Plug};
use crate::byml::{Byml as By, Node as Nd};
use crate::custom_enemies::pack as pk;
use crate::difficulty::hook;
use crate::error::{Error as E, Res};
use crate::fight::apply::{ref_str_opt, refd_opt, Fail, Names, State, AI_DIR, AI_INFO_REF, BB_TABLE};
use crate::fight::cards::{Tried, Type, Unit};
use crate::fight::recipe::{Kind, Refusal};
use crate::json::Json as J;
use crate::romfs::Romfs;
use crate::sarc::Entry;

const REF_QUERY: &str = "QueryActorGetReferenceLinkDstActorInfo";
const LOGIC_BOOL: &str = "QueryLogicGetBool";
const FORCE_POS: &str = "ExecuteActorForceSetPos";
const OR_QUERY: &str = "QueryLogicalDisjunction";
const DUMMY: &str = "ExecuteGenericDummyAction";
const LINKED_MASK: u32 = 0x3fff_ffff;
const HOME_VALID_PLUG: i16 = 1;
const BOOL_INSZ: usize = 16;
const PTR_OUTSZ: usize = 8;

const BRAIN_KEY: &str = "BrainAinPath";

const BOOL_ARR: &str = "BlackboardParamBoolArray";
const BB_KEY: &str = "BBKey";
const INIT_VAL: &str = "InitVal";

const SET_F32: &str = "ExecuteBlackboardSetF32";
const MUL_VEC: &str = "QueryMathMulF32AndVector3f";
const ADD_VEC: &str = "QueryMathAddVector3f";
const SET_HOME: &str = "OneShotSetActorHomePosAndRot";
const MATRIX_CLASS: &str = "const sead::Matrix33f";

pub const ANUBIS_HOME_SYMMETRY_PARAMS: &[ParamDef] = &[
    ParamDef { key: "center_name", title: "Center Anchor Name", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Center"), tried: Tried::Yes },
    ParamDef { key: "home_link", title: "Home Link Name", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("HomePos"), tried: Tried::Yes },
    ParamDef { key: "symmetry_plug", title: "Symmetry Logic Plug", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("PointSymmetryMoving"), tried: Tried::Yes },
    ParamDef { key: "skip_initial_warp", title: "Skip Spawn Force-Pos Warp", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::Yes },
];

pub const REROUTE_BRAIN_PARAMS: &[ParamDef] = &[
    ParamDef { key: "brain_ain_path", title: "Brain AIN Path", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Work/AI/Root/Enemy_Lizalfos.brain.root.ain"), tried: Tried::Yes },
];

pub const SKIP_INTRO_WAIT_PARAMS: &[ParamDef] = &[
    ParamDef {
        key: "bb_keys",
        title: "Blackboard Bool Keys",
        unit: Unit::Text,
        ty: Type::Str,
        default: ParamDefault::Str("Enemy_MiddleBoss_BigOcto_BattleStartJump,Enemy_MiddleBoss_BigOcto_BattleStartWait"),
        tried: Tried::Yes,
    },
    ParamDef { key: "init_val", title: "Initial Bool Value", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::Yes },
];

pub const ORBIT_HOME_CENTER_PARAMS: &[ParamDef] = &[
    ParamDef { key: "orbit_radius", title: "Orbit Radius", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(2.5), tried: Tried::Yes },
    ParamDef { key: "move_radius_key", title: "Move Radius Blackboard Key", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Enemy_MiddleBoss_BigOcto_MoveRadius"), tried: Tried::Yes },
    ParamDef { key: "ray_cast_dist", title: "Ground Raycast Distance", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(10.0), tried: Tried::Yes },
    ParamDef { key: "is_raycast_ground", title: "Raycast To Ground", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(false), tried: Tried::Yes },
    ParamDef { key: "set_home_pos", title: "Set Offset Home Position", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::Yes },
];

fn find_ref_by_links(a: &Ainb, link_name: &str, dst: &str) -> Vec<usize> {
    a.find_els(REF_QUERY)
        .into_iter()
        .filter(|i: &usize| a.in_str(*i, "LinkName") == Some(link_name) && a.in_str(*i, "LinkDstInstanceName") == Some(dst))
        .collect()
}

fn find_unique(a: &Ainb, name: &str) -> Res<usize> {
    let hits: Vec<usize> = a.find_els(name);
    match hits.as_slice() {
        [one] => Ok(*one),
        _ => Err(E::Msg(format!("anubis_home_symmetry: brain lacks unique {name}"))),
    }
}

fn rd32(b: &[u8], o: usize) -> Res<u32> {
    let s: &[u8] = b.get(o..o + 4).ok_or(E::Format("anubis_home_symmetry: truncated ainb u32"))?;
    Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn ptr_outs(a: &Ainb, el: usize) -> Res<Vec<(String, String)>> {
    let p: &crate::ainb::Param = a.params.get(el).ok_or(E::Format("anubis_home_symmetry: missing ref node params"))?;
    let start: usize = p.ioe[5][2] as usize;
    let count: usize = p.ioe[5][3] as usize;
    let mut out: Vec<(String, String)> = Vec::with_capacity(count);
    for idx in start..start + count {
        let base: usize = idx * PTR_OUTSZ;
        let nm: u32 = rd32(&a.outs[5], base)? & LINKED_MASK;
        let cl: u32 = rd32(&a.outs[5], base + 4)? & LINKED_MASK;
        out.push((a.s(nm).to_string(), a.s(cl).to_string()));
    }
    Ok(out)
}

fn relink_bool_inputs(a: &mut Ainb, old_src: usize, new_src: usize, new_plug: i16) -> Res<()> {
    let old_qp: u16 = a.query_pos(old_src).ok_or(E::Format("anubis_home_symmetry: source is not a query"))? as u16;
    let new_qp: u16 = a.query_pos(new_src).ok_or(E::Format("anubis_home_symmetry: disjunction is not a query"))? as u16;
    let mut touched: usize = 0;
    for reader in 0..new_src {
        let mut reader_hit: bool = false;
        for g in a.input_ids(reader, 1) {
            if a.input(1, g).is_some_and(|x| x.src == old_src as i16) {
                let off: usize = g * BOOL_INSZ;
                let slot: &mut [u8] = a.ins[1].get_mut(off + 4..off + 8).ok_or(E::Format("anubis_home_symmetry: input out of range"))?;
                slot[0..2].copy_from_slice(&(new_src as i16).to_le_bytes());
                slot[2..4].copy_from_slice(&new_plug.to_le_bytes());
                reader_hit = true;
            }
        }
        if !reader_hit {
            continue;
        }
        touched += 1;
        let n0: usize = a.params[reader].pl[0][0] as usize;
        for pl in a.params[reader].plugs.iter_mut().take(n0) {
            if pl.a == old_src as u32 {
                pl.a = new_src as u32;
            }
        }
        let el: &[u8] = &a.els[reader];
        let qb: usize = u16::from_le_bytes([el[0x24], el[0x25]]) as usize;
        let qc: usize = u16::from_le_bytes([el[0x26], el[0x27]]) as usize;
        for qi in qb..qb + qc {
            let qo: usize = qi * 4;
            let qslice: &mut [u8] = a.qids.get_mut(qo..qo + 2).ok_or(E::Format("anubis_home_symmetry: qids out of range"))?;
            if u16::from_le_bytes([qslice[0], qslice[1]]) == old_qp {
                qslice.copy_from_slice(&new_qp.to_le_bytes());
            }
        }
    }
    if touched != 1 {
        return Err(E::Format("anubis_home_symmetry: expected single reader per symmetry query"));
    }
    Ok(())
}

fn splice_or(a: &mut Ainb, sym: usize, home: usize, seed: &str) -> Res<()> {
    let spec: Spec = Spec::query(OR_QUERY, seed)
        .linked(1, "ValueA", sym, 0)
        .linked(1, "ValueB", home, HOME_VALID_PLUG)
        .out(1, "Result");
    let or_id: usize = a.add_node(&spec)?;
    relink_bool_inputs(a, sym, or_id, 0)
}

pub(super) fn apply_anubis_home_symmetry(
    def: &BehaviorCardDef,
    base_pack: &[Entry],
    n: &Names,
    st: &mut State,
    at: usize,
    values: &[(String, J)],
) -> Result<(), Fail> {
    let center_name: String = param_str(def, values, "center_name", at)?;
    let home_link: String = param_str(def, values, "home_link", at)?;
    let symmetry_plug: String = param_str(def, values, "symmetry_plug", at)?;
    let skip_warp: bool = param_bool(def, values, "skip_initial_warp", at)?;

    let actor: String = pk::actor_file(&n.base);
    let ai_info: String = refd_opt(base_pack, &actor, &format!("Components/{AI_INFO_REF}"))
        .ok_or_else(|| Refusal::new(Kind::DataFile, format!("{} has no AIInfo", n.base)).at_change(at).at_card(def.id))?;
    let root_ref: String = ref_str_opt(base_pack, &ai_info, "RootAIRef")
        .ok_or_else(|| Refusal::new(Kind::Graph, format!("{} AIInfo has no RootAIRef", n.base)).at_change(at).at_card(def.id))?;
    let file_part: &str = root_ref.rsplit('/').next().unwrap_or(&root_ref);
    let root_stem: &str = file_part.strip_suffix(".ain").or_else(|| file_part.strip_suffix(".ainb")).unwrap_or(file_part);
    let brain_old: String = format!("{AI_DIR}{root_stem}.ainb");
    let brain_new: String = st.ensure_ainb(base_pack, n, &brain_old)?;
    st.repoint_ainb(base_pack, n, &brain_old, &brain_new, &mut BS::new())?;

    let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&brain_old).ok_or(E::Format("anubis_home_symmetry: brain missing"))?;
    if !find_ref_by_links(a, &home_link, &center_name).is_empty() {
        return Ok(());
    }
    let center: usize = match find_ref_by_links(a, "Reference", &center_name).as_slice() {
        [one] => *one,
        _ => return Err(E::Msg(format!("anubis_home_symmetry: brain lacks unique Reference({center_name})")).into()),
    };
    let syms: Vec<usize> = a.find_els(LOGIC_BOOL).into_iter().filter(|i: &usize| a.in_str(*i, "PlugName") == Some(symmetry_plug.as_str())).collect();
    if syms.len() != 2 {
        return Err(E::Msg(format!("anubis_home_symmetry: expected two {symmetry_plug} queries")).into());
    }
    let ptrs: Vec<(String, String)> = ptr_outs(a, center)?;
    let dst_s: Vec<u8> = a.pool.add(&center_name).to_le_bytes().to_vec();
    let link_s: Vec<u8> = a.pool.add(&home_link).to_le_bytes().to_vec();
    let mut home_spec: Spec = Spec::query(REF_QUERY, "anubis er home anchor")
        .constant(3, "LinkDstInstanceName", dst_s)
        .constant(3, "LinkName", link_s)
        .spare(0, "TransceiverID")
        .spare(1, "IsValid")
        .out(1, "IsValidPreActor")
        .spare(1, "PreActorIsDisableDisplay")
        .spare(4, "LastAngularVelocity")
        .spare(4, "LastLinearVelocity")
        .spare(4, "Position")
        .spare(4, "PreActorPos")
        .spare(4, "PreActorRot")
        .spare(4, "Rotation");
    for (nm, cl) in &ptrs {
        home_spec = home_spec.spare_ptr(nm, cl);
    }
    let home: usize = a.add_node(&home_spec)?;
    for (idx, sym) in syms.into_iter().enumerate() {
        splice_or(a, sym, home, &format!("anubis er sym or {idx}"))?;
    }
    if skip_warp {
        let force_pos: usize = find_unique(a, FORCE_POS)?;
        let (par, slot): (usize, usize) = a.parent_of(force_pos)?;
        let noop: usize = a.add_node(&Spec::node(DUMMY, "anubis er skip warp noop"))?;
        let mut gate_spec: Spec = Spec::composite(hook::SWITCH, "anubis er skip warp")
            .prop(0, "CalculateTiming", vec![0; 4])
            .prop(1, "ChildFrameSync", hook::flag(false))
            .prop(1, "InputValue", hook::flag(false))
            .prop(1, "IsNoSelectWhenChildBusy", hook::flag(false))
            .linked(1, "Input", home, HOME_VALID_PLUG)
            .kid(noop, "True")
            .kid(force_pos, "False");
        gate_spec.link_extra = 8;
        let gate: usize = a.add_node(&gate_spec)?;
        a.params[par].plugs[slot].a = gate as u32;
    }
    Ok(())
}

pub(super) fn apply_reroute_brain(
    def: &BehaviorCardDef,
    base_pack: &[Entry],
    n: &Names,
    st: &mut State,
    at: usize,
    values: &[(String, J)],
) -> Result<(), Fail> {
    let brain_path: String = param_str(def, values, "brain_ain_path", at)?;
    let bsa_key: String = st
        .ensure_bsa(base_pack, n)?
        .ok_or_else(|| Refusal::new(Kind::Graph, format!("{} has no BSAParam", n.base)).at_change(at).at_card(def.id))?;
    let (_, by): &mut (String, By) = st.bymls.get_mut(&bsa_key).ok_or(E::Format("reroute_brain: BSAParam missing"))?;
    if by.root.get(BRAIN_KEY).and_then(Nd::as_str).is_none() {
        return Err(E::Format("reroute_brain: BSAParam lacks BrainAinPath").into());
    }
    by.root.set(BRAIN_KEY, Nd::Str(brain_path));
    Ok(())
}

pub(super) fn apply_skip_intro_wait(
    def: &BehaviorCardDef,
    base_pack: &[Entry],
    n: &Names,
    st: &mut State,
    at: usize,
    values: &[(String, J)],
) -> Result<(), Fail> {
    let raw_keys: String = param_str(def, values, "bb_keys", at)?;
    let init_val: bool = param_bool(def, values, "init_val", at)?;
    let keys: Vec<&str> = raw_keys.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
    if keys.is_empty() {
        return Ok(());
    }
    let tbl_old: String = st.resolve_and_wire_data(base_pack, n, BB_TABLE, at)?;
    let (_, by): &mut (String, By) = st.bymls.get_mut(&tbl_old).ok_or(E::Format("skip_intro_wait: blackboard table missing"))?;
    let Nd::Map(root) = &mut by.root else {
        return Err(E::Format("skip_intro_wait: blackboard root is not a map").into());
    };
    let arr: &mut Nd = root
        .iter_mut()
        .find(|e| e.0 == BOOL_ARR)
        .map(|e| &mut e.1)
        .ok_or(E::Format("skip_intro_wait: blackboard lacks bool array"))?;
    let Nd::Arr(items) = arr else {
        return Err(E::Format("skip_intro_wait: blackboard bool array is not an array").into());
    };
    let mut hit: usize = 0;
    for item in items.iter_mut() {
        for key in &keys {
            if item.get(BB_KEY) == Some(&Nd::Str((*key).to_string())) {
                item.set(INIT_VAL, Nd::Bool(init_val));
                hit += 1;
            }
        }
    }
    if hit != keys.len() {
        return Err(E::Msg(format!("skip_intro_wait: matched {hit} of {} blackboard bool keys", keys.len())).into());
    }
    Ok(())
}

pub(super) fn apply_orbit_home_center(
    def: &BehaviorCardDef,
    base_pack: &[Entry],
    rf: &mut Romfs,
    n: &Names,
    st: &mut State,
    at: usize,
    values: &[(String, J)],
) -> Result<(), Fail> {
    let orbit_radius: f32 = param_f32(def, values, "orbit_radius", at)?;
    let move_radius_key: String = param_str(def, values, "move_radius_key", at)?;
    let ray_cast_dist: f32 = param_f32(def, values, "ray_cast_dist", at)?;
    let is_raycast_ground: bool = param_bool(def, values, "is_raycast_ground", at)?;
    let set_home_pos: bool = param_bool(def, values, "set_home_pos", at)?;

    let (brain_key, _): (String, String) = ensure_bsa_slot_ainb(base_pack, rf, n, st, BRAIN_KEY, at, def.id)?;
    let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&brain_key).ok_or(E::Format("orbit_home_center: brain missing"))?;
    let radius_setters: Vec<usize> = a
        .find_els(SET_F32)
        .into_iter()
        .filter(|&i| a.prop_str(i, "BlackboardKey") == Some(move_radius_key.as_str()) && a.find_in(i, 2, "F32").and_then(|g| a.input(2, g)).is_some_and(|x| x.src < 0))
        .collect();
    let [radius_node] = radius_setters.as_slice() else {
        return Err(E::Format("orbit_home_center: brain lacks unique constant MoveRadius setter").into());
    };
    a.force_f32(*radius_node, "F32", orbit_radius)?;
    let muls: Vec<usize> = a.find_els(MUL_VEC);
    let [mul_node] = muls.as_slice() else {
        return Err(E::Format("orbit_home_center: brain lacks unique offset multiplier").into());
    };
    a.force_f32(*mul_node, "F32", orbit_radius)?;
    if set_home_pos {
        let adds: Vec<usize> = a.find_els(ADD_VEC);
        let [add_node] = adds.as_slice() else {
            return Err(E::Format("orbit_home_center: brain lacks unique offset adder").into());
        };
        let refs: Vec<usize> = a.find_els(REF_QUERY);
        let [ref_node] = refs.as_slice() else {
            return Err(E::Format("orbit_home_center: brain lacks unique ReferenceStartPos query").into());
        };
        let sel: usize = (0..a.els.len())
            .find(|&i| a.find_in(i, 1, "Input").and_then(|g| a.input(1, g)).is_some_and(|x| x.src == *ref_node as i16))
            .ok_or(E::Format("orbit_home_center: brain lacks ReferenceStartPos bool selector"))?;
        let false_branch: usize = a.params[sel]
            .group(2)
            .iter()
            .find(|p| a.pool.get(p.b) == Some("False"))
            .map(|p| p.a as usize)
            .ok_or(E::Format("orbit_home_center: bool selector lacks False branch"))?;
        let spec: Spec = Spec::node(SET_HOME, "ootrr big octo offset home")
            .prop(1, "ExecuteEveryFrame", vec![0; 4])
            .idle(1, "IsRayCastAndGround", u32::from(is_raycast_ground).to_le_bytes().to_vec())
            .idle(2, "RayCastDist", ray_cast_dist.to_le_bytes().to_vec())
            .linked(4, "Position", *add_node, 0)
            .idle_ptr("Rotation", MATRIX_CLASS);
        let set_home: usize = a.add_node(&spec)?;
        let empty: u32 = a.pool.add("");
        let pos: usize = a.params[false_branch].group(2).len();
        a.params[false_branch].add_plug(2, pos, Plug { a: set_home as u32, b: empty, extra: Vec::new() })?;
    }
    Ok(())
}
