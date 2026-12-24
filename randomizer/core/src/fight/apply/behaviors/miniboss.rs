use std::collections::BTreeSet as BS;

use super::{
    ensure_bsa_slot_ainb, param_bool, param_f32, param_str, BehaviorCardDef, ParamDef, ParamDefault,
};
use crate::ainb::build::Spec;
use crate::ainb::graft::{SEQUENTIAL, SIMULTANEOUS};
use crate::ainb::{Ainb, Plug};
use crate::byml::{Byml as By, Node as Nd};
use crate::custom_enemies::{kit, pack as pk, readback as rb};
use crate::difficulty::hook::{self, flag};
use crate::difficulty::hurt::{EXTERNAL, RATES};
use crate::error::{Error as E, Res};
use crate::fight::apply::{find as find_entry, ref_str_opt, refd_opt, resolve_graph, resolve_ref, Fail, Names, State, AI_DIR, AI_INFO_REF, BB_TABLE, FIGHT, SEQ};
use crate::fight::cards::{Tried, Type, Unit};
use crate::fight::recipe::{Graph, Kind, Refusal};
use crate::json::Json as J;
use crate::murmur::murmur3_32;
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

const WALL_HIT: &str = "QueryPhysicsCctCheckWallHit";
const RAND_F32: &str = "QueryMathRandomF32";
const COUNTER: &str = "ExecuteGenericCounter";
const RESULT_NONE: &str = "ExecuteGenericSetResultNone";
const INVOKE_ACTION: &str = "ExecuteBSAInvokeActionVerbWithArgs";
const SET_ACTION: &str = "ExecuteBSASetActionVerb";
const SET_BOOL: &str = "ExecuteBlackboardSetBool";
const MOVE_RADIUS_KEY: &str = "Enemy_MiddleBoss_BigOcto_MoveRadius";
const IS_TURN_KEY: &str = "IsTurn";
const BOOL_SELECTOR: u16 = 7;

const DMG_EXT_KEY: &str = "DamageCalculatorExtensionType";
const GRD_EXT_KEY: &str = "GuardCalculatorExtensionType";
const EXT_BIG_OCTO: u32 = 3_979_293_837;
const EXT_NONE: u32 = 3_069_107_721;
const HOOKSHOT_HASH: u32 = 3_010_012_571;
const ARROW_HASH: u32 = 1_499_870_550;
const HAMMER_HASH: u32 = 85_358_548;
const INTERRUPT_BOOMERANG: u32 = 4_066_352_561;
const HEADSHOT_CALC_SPHERE: u32 = 957_022_509;
const CELL_LIST: &str = "CellList";
const CELL_TYPE: &str = "game__life__ExternalDamageReactionTableCell";
const ACTION_VERB: &str = "ActionVerb";
const REACT_CELLS: [&str; 10] = [
    "Arrow___Moderate",
    "Arrow___None",
    "Arrow___Smash",
    "Arrow___Strong",
    "Arrow___Weak",
    "Hookshot___Moderate",
    "Hookshot___None",
    "Hookshot___Smash",
    "Hookshot___Strong",
    "Hookshot___Weak",
];

pub const ANUBIS_HOME_SYMMETRY_PARAMS: &[ParamDef] = &[
    ParamDef { key: "center_name", title: "Center Anchor Name", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Center"), tried: Tried::Yes, choices: &[], note: "" },
    ParamDef { key: "home_link", title: "Home Link Name", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("HomePos"), tried: Tried::Yes, choices: &[], note: "" },
    ParamDef { key: "symmetry_plug", title: "Symmetry Logic Plug", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("PointSymmetryMoving"), tried: Tried::Yes, choices: &[], note: "" },
    ParamDef { key: "skip_initial_warp", title: "Skip Spawn Force-Pos Warp", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::Yes, choices: &[], note: "" },
];

pub const REROUTE_BRAIN_PARAMS: &[ParamDef] = &[
    ParamDef { key: "brain_ain_path", title: "Brain AIN Path", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Work/AI/Root/Enemy_Lizalfos.brain.root.ain"), tried: Tried::Yes, choices: &[], note: "" },
];

pub const SKIP_INTRO_WAIT_PARAMS: &[ParamDef] = &[
    ParamDef {
        key: "bb_keys",
        title: "Blackboard Bool Keys",
        unit: Unit::Text,
        ty: Type::Str,
        default: ParamDefault::Str("Enemy_MiddleBoss_BigOcto_BattleStartJump,Enemy_MiddleBoss_BigOcto_BattleStartWait"),
        tried: Tried::Yes,
        choices: &[],
        note: "",
    },
    ParamDef { key: "init_val", title: "Initial Bool Value", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::Yes, choices: &[], note: "" },
];

pub const ORBIT_HOME_CENTER_PARAMS: &[ParamDef] = &[
    ParamDef { key: "orbit_radius", title: "Orbit Radius", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(2.5), tried: Tried::Yes, choices: &[], note: "" },
    ParamDef { key: "move_radius_key", title: "Move Radius Blackboard Key", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Enemy_MiddleBoss_BigOcto_MoveRadius"), tried: Tried::Yes, choices: &[], note: "" },
    ParamDef { key: "ray_cast_dist", title: "Ground Raycast Distance", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(10.0), tried: Tried::Yes, choices: &[], note: "" },
    ParamDef { key: "is_raycast_ground", title: "Raycast To Ground", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(false), tried: Tried::Yes, choices: &[], note: "" },
    ParamDef { key: "set_home_pos", title: "Set Offset Home Position", unit: Unit::Text, ty: Type::Bool, default: ParamDefault::Bool(true), tried: Tried::Yes, choices: &[], note: "" },
];

pub const WALL_ORBIT_REVERSAL_PARAMS: &[ParamDef] = &[
    ParamDef { key: "wall_angle_deg", title: "Wall Angle Threshold", unit: Unit::Deg, ty: Type::F32, default: ParamDefault::F32(70.0), tried: Tried::Yes, choices: &[], note: "Minimum wall contact angle to trigger orbit reversal." },
    ParamDef { key: "cooldown_frames", title: "Reversal Cooldown", unit: Unit::Frames, ty: Type::F32, default: ParamDefault::F32(120.0), tried: Tried::Yes, choices: &[], note: "Frames before another wall hit can reverse orbit direction." },
    ParamDef { key: "min_radius", title: "Min Random Radius", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(1.5), tried: Tried::Yes, choices: &[], note: "Lower bound for randomized MoveRadius after hitting a wall." },
    ParamDef { key: "max_radius", title: "Max Random Radius", unit: Unit::M, ty: Type::F32, default: ParamDefault::F32(3.0), tried: Tried::Yes, choices: &[], note: "Upper bound for randomized MoveRadius after hitting a wall." },
];

pub const DAMAGE_GUARD_TUNING_PARAMS: &[ParamDef] = &[
    ParamDef {
        key: "damage_ext",
        title: "Damage Calculator Extension",
        unit: Unit::Text,
        ty: Type::Str,
        default: ParamDefault::Str(""),
        tried: Tried::Yes,
        choices: &[
            ParamDefault::Str(""),
            ParamDefault::Str("None"),
            ParamDefault::Str("EnemyCommon"),
            ParamDefault::Str("BossCommon"),
            ParamDefault::Str("BigOcto"),
        ],
        note: "Overrides DamageCalculatorExtensionType in DamageParameters (empty keeps vanilla).",
    },
    ParamDef {
        key: "guard_ext",
        title: "Guard Calculator Extension",
        unit: Unit::Text,
        ty: Type::Str,
        default: ParamDefault::Str(""),
        tried: Tried::Yes,
        choices: &[
            ParamDefault::Str(""),
            ParamDefault::Str("None"),
            ParamDefault::Str("EnemyCommon"),
            ParamDefault::Str("BigOcto"),
        ],
        note: "Overrides GuardCalculatorExtensionType in DamageParameters (empty keeps vanilla).",
    },
    ParamDef {
        key: "min_stun_rate",
        title: "Min Stun Weapon Rate",
        unit: Unit::Ratio,
        ty: Type::F32,
        default: ParamDefault::F32(0.0),
        tried: Tried::Yes,
        choices: &[],
        note: "Minimum DamageRates floor for Hookshot, Arrow, and Hammer (> 0 raises lower rates).",
    },
    ParamDef {
        key: "stun_rate",
        title: "Exact Stun Weapon Rate",
        unit: Unit::Ratio,
        ty: Type::F32,
        default: ParamDefault::F32(0.0),
        tried: Tried::Yes,
        choices: &[],
        note: "Exact DamageRates value for Hookshot and Arrow (> 0 overrides vanilla rate without changing Hammer).",
    },
    ParamDef {
        key: "weak_bone",
        title: "Weak Point Bone Name",
        unit: Unit::Text,
        ty: Type::Str,
        default: ParamDefault::Str(""),
        tried: Tried::Yes,
        choices: &[],
        note: "Enables IsHeadshotOnlyDamage and adds a HeadshotDamageParameters entry targeting this bone.",
    },
    ParamDef {
        key: "weak_radius",
        title: "Weak Point Bone Radius",
        unit: Unit::M,
        ty: Type::F32,
        default: ParamDefault::F32(1.0),
        tried: Tried::Yes,
        choices: &[],
        note: "Check and hit sphere radius around weak_bone when weak_bone is set.",
    },
    ParamDef {
        key: "remap_stun_reaction",
        title: "Remap Hookshot/Arrow To Boomerang Stun",
        unit: Unit::Text,
        ty: Type::Bool,
        default: ParamDefault::Bool(false),
        tried: Tried::Yes,
        choices: &[],
        note: "Clones ExternalDamageReactionTable and maps Hookshot/Arrow cells to InterruptBoomerang.",
    },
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

pub(super) fn own_brain(def: &BehaviorCardDef, base_pack: &[Entry], n: &Names, st: &mut State, at: usize) -> Result<String, Fail> {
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
    Ok(brain_old)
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

    let brain_old: String = own_brain(def, base_pack, n, st, at)?;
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

pub(super) fn apply_wall_orbit_reversal(
    def: &BehaviorCardDef,
    base_pack: &[Entry],
    n: &Names,
    st: &mut State,
    at: usize,
    values: &[(String, J)],
) -> Result<(), Fail> {
    let wall_angle: f32 = param_f32(def, values, "wall_angle_deg", at)?;
    let cooldown_f: f32 = param_f32(def, values, "cooldown_frames", at)?;
    let min_rad: f32 = param_f32(def, values, "min_radius", at)?;
    let max_rad: f32 = param_f32(def, values, "max_radius", at)?;
    if !wall_angle.is_finite() || wall_angle <= 0.0 || wall_angle > 180.0 {
        return Err(Refusal::new(Kind::BadValue, "wall_orbit_reversal: wall_angle_deg must be in (0, 180]".to_string()).at_change(at).at_card(def.id).into());
    }
    if !cooldown_f.is_finite() || cooldown_f < 1.0 {
        return Err(Refusal::new(Kind::BadValue, "wall_orbit_reversal: cooldown_frames must be at least 1".to_string()).at_change(at).at_card(def.id).into());
    }
    if !min_rad.is_finite() || !max_rad.is_finite() || min_rad <= 0.0 || max_rad < min_rad {
        return Err(Refusal::new(Kind::BadValue, "wall_orbit_reversal: radii must be positive with max_radius >= min_radius".to_string()).at_change(at).at_card(def.id).into());
    }

    let land_old: String = resolve_graph(base_pack, n, &Graph::Fight(FIGHT.to_string()))?;
    let land_new: String = st.ensure_ainb(base_pack, n, &land_old)?;
    st.repoint_ainb(base_pack, n, &land_old, &land_new, &mut BS::new())?;

    let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&land_old).ok_or(E::Format("wall_orbit_reversal: LandBattle missing"))?;
    let turn_sel: usize = (0..a.els.len())
        .find(|&i| {
            if a.el_type(i) != BOOL_SELECTOR {
                return false;
            }
            let g2: &[Plug] = a.params[i].group(2);
            let t: Option<usize> = g2.iter().find(|p| a.pool.get(p.b) == Some("True")).map(|p| p.a as usize);
            let f: Option<usize> = g2.iter().find(|p| a.pool.get(p.b) == Some("False")).map(|p| p.a as usize);
            t.is_some_and(|x| a.el_name(x) == SET_ACTION) && f.is_some_and(|x| a.el_name(x) == INVOKE_ACTION)
        })
        .ok_or(E::Format("wall_orbit_reversal: LandBattle lacks IsTurn BoolSelector"))?;
    let turn_node: usize = a.params[turn_sel]
        .group(2)
        .iter()
        .find(|p| a.pool.get(p.b) == Some("True"))
        .map(|p| p.a as usize)
        .ok_or(E::Format("wall_orbit_reversal: IsTurn BoolSelector lacks True branch"))?;
    let run_node: usize = a.params[turn_sel]
        .group(2)
        .iter()
        .find(|p| a.pool.get(p.b) == Some("False"))
        .map(|p| p.a as usize)
        .ok_or(E::Format("wall_orbit_reversal: IsTurn BoolSelector lacks False branch"))?;

    let wall_q: usize = a.add_node(
        &Spec::query(WALL_HIT, "ootrr big octo wall hit")
            .prop(2, "WallAngleThreshold", wall_angle.to_le_bytes().to_vec())
            .out(1, "IsHit")
            .spare(4, "ContactWallNormal")
            .spare(4, "ContactWallPoint"),
    )?;
    let rand_q: usize = a.add_node(
        &Spec::query(RAND_F32, "ootrr big octo rand radius")
            .constant(2, "Max", max_rad.to_le_bytes().to_vec())
            .constant(2, "Min", min_rad.to_le_bytes().to_vec())
            .out(2, "Output"),
    )?;
    let rad_key: Vec<u8> = a.pool.add(MOVE_RADIUS_KEY).to_le_bytes().to_vec();
    let set_rad: usize = a.add_node(
        &Spec::node(SET_F32, "ootrr big octo set radius")
            .prop(0, "BlackboardType", 1i32.to_le_bytes().to_vec())
            .prop(1, "ExecuteOnce", flag(false))
            .prop(1, "IsIgnoreNotExistsError", flag(false))
            .prop(3, "BlackboardKey", rad_key)
            .linked(2, "F32", rand_q, 0),
    )?;
    let turn_key: Vec<u8> = a.pool.add(IS_TURN_KEY).to_le_bytes().to_vec();
    let set_turn_true: usize = a.add_node(
        &Spec::node(SET_BOOL, "ootrr big octo set turn true")
            .prop(0, "BlackboardType", 0i32.to_le_bytes().to_vec())
            .prop(1, "ExecuteOnce", flag(false))
            .prop(1, "IsIgnoreNotExistsError", flag(false))
            .prop(3, "BlackboardKey", turn_key.clone())
            .constant(1, "Bool", flag(true)),
    )?;
    let on_wall: usize = a.add_node(
        &Spec::composite(SEQUENTIAL, "ootrr big octo on wall")
            .prop(0, "BusyPolicy", 0i32.to_le_bytes().to_vec())
            .prop(0, "NumLoop", 0i32.to_le_bytes().to_vec())
            .prop(0, "PlayPolicy", 0i32.to_le_bytes().to_vec())
            .prop(0, "ResultPolicy", 0i32.to_le_bytes().to_vec())
            .prop(1, "IsDelayJudge", flag(false))
            .prop(1, "IsLoop", flag(false))
            .prop(1, "IsUpdateNextInFrame", flag(true))
            .kid(set_rad, "")
            .kid(set_turn_true, ""),
    )?;
    let noop: usize = a.add_node(&Spec::node(RESULT_NONE, "ootrr big octo wall wait"))?;
    let mut wall_sel_spec: Spec = Spec::composite(BOOL_SELECTOR, "ootrr big octo wall sel")
        .prop(0, "CalculateTiming", 0i32.to_le_bytes().to_vec())
        .prop(1, "ChildFrameSync", flag(false))
        .prop(1, "InputValue", flag(false))
        .prop(1, "IsNoSelectWhenChildBusy", flag(false))
        .linked(1, "Input", wall_q, 0)
        .kid(on_wall, "True")
        .kid(noop, "False");
    wall_sel_spec.link_extra = 8;
    let wall_sel: usize = a.add_node(&wall_sel_spec)?;
    let cooldown: usize = a.add_node(
        &Spec::node(COUNTER, "ootrr big octo wall cooldown")
            .prop(0, "ResultBeforeFinish", 0i32.to_le_bytes().to_vec())
            .prop(0, "ResultOnFinish", 2i32.to_le_bytes().to_vec())
            .prop(2, "BaseFrameTime", cooldown_f.to_le_bytes().to_vec())
            .prop(2, "RandomTimeMax", 0.0f32.to_le_bytes().to_vec())
            .spare(2, "ElapsedFrameTime")
            .spare(2, "PercentComplete")
            .spare(2, "RemainingFrameTime"),
    )?;
    let watch_wall: usize = a.add_node(
        &Spec::composite(SEQUENTIAL, "ootrr big octo watch wall")
            .prop(0, "BusyPolicy", 0i32.to_le_bytes().to_vec())
            .prop(0, "NumLoop", 0i32.to_le_bytes().to_vec())
            .prop(0, "PlayPolicy", 0i32.to_le_bytes().to_vec())
            .prop(0, "ResultPolicy", 0i32.to_le_bytes().to_vec())
            .prop(1, "IsDelayJudge", flag(false))
            .prop(1, "IsLoop", flag(false))
            .prop(1, "IsUpdateNextInFrame", flag(true))
            .kid(cooldown, "")
            .kid(wall_sel, ""),
    )?;
    let run_and_watch: usize = a.add_node(
        &Spec::composite(SIMULTANEOUS, "ootrr big octo run watch")
            .prop(0, "EndPolicy", 1i32.to_le_bytes().to_vec())
            .prop(0, "ResultPolicy", 0i32.to_le_bytes().to_vec())
            .kid(run_node, "")
            .kid(watch_wall, ""),
    )?;
    let set_turn_false: usize = a.add_node(
        &Spec::node(SET_BOOL, "ootrr big octo set turn false")
            .prop(0, "BlackboardType", 0i32.to_le_bytes().to_vec())
            .prop(1, "ExecuteOnce", flag(false))
            .prop(1, "IsIgnoreNotExistsError", flag(false))
            .prop(3, "BlackboardKey", turn_key)
            .constant(1, "Bool", flag(false)),
    )?;
    let turn_and_clear: usize = a.add_node(
        &Spec::composite(SEQUENTIAL, "ootrr big octo turn clear")
            .prop(0, "BusyPolicy", 0i32.to_le_bytes().to_vec())
            .prop(0, "NumLoop", 0i32.to_le_bytes().to_vec())
            .prop(0, "PlayPolicy", 0i32.to_le_bytes().to_vec())
            .prop(0, "ResultPolicy", 0i32.to_le_bytes().to_vec())
            .prop(1, "IsDelayJudge", flag(false))
            .prop(1, "IsLoop", flag(false))
            .prop(1, "IsUpdateNextInFrame", flag(true))
            .kid(turn_node, "")
            .kid(set_turn_false, ""),
    )?;

    let [cnt, base]: [u8; 2] = a.params[turn_sel].pl[2];
    let mut hit_t: usize = 0;
    let mut hit_f: usize = 0;
    for j in base as usize..(base + cnt) as usize {
        let lbl: Option<&str> = a.pool.get(a.params[turn_sel].plugs[j].b);
        if lbl == Some("True") {
            a.params[turn_sel].plugs[j].a = turn_and_clear as u32;
            hit_t += 1;
        } else if lbl == Some("False") {
            a.params[turn_sel].plugs[j].a = run_and_watch as u32;
            hit_f += 1;
        }
    }
    if hit_t != 1 || hit_f != 1 {
        return Err(E::Format("wall_orbit_reversal: IsTurn BoolSelector plug rewrite failed").into());
    }
    Ok(())
}

fn ext_hash(name: &str) -> u32 {
    match name {
        "None" => EXT_NONE,
        "EnemyCommon" => kit::ENEMY_DAMAGE_EXT,
        "BossCommon" => kit::BOSS_DAMAGE_EXT,
        "BigOcto" => EXT_BIG_OCTO,
        other => murmur3_32(other.as_bytes(), 0),
    }
}

fn find_and_replace_reaction_ref(n: &mut Nd, replacement: Option<&str>) -> Option<String> {
    match n {
        Nd::Str(s) if s.contains("ExternalDamageReactionTable") => {
            let old: String = s.clone();
            if let Some(new_val) = replacement {
                *s = new_val.to_string();
            }
            Some(old)
        }
        Nd::Map(pairs) => {
            for (_, v) in pairs.iter_mut() {
                if let Some(hit) = find_and_replace_reaction_ref(v, replacement) {
                    return Some(hit);
                }
            }
            None
        }
        Nd::Arr(items) => {
            for v in items.iter_mut() {
                if let Some(hit) = find_and_replace_reaction_ref(v, replacement) {
                    return Some(hit);
                }
            }
            None
        }
        _ => None,
    }
}

pub(super) fn apply_damage_guard_tuning(
    def: &BehaviorCardDef,
    base_pack: &[Entry],
    rf: &mut Romfs,
    n: &Names,
    st: &mut State,
    at: usize,
    values: &[(String, J)],
) -> Result<(), Fail> {
    let damage_ext: String = param_str(def, values, "damage_ext", at)?;
    let guard_ext: String = param_str(def, values, "guard_ext", at)?;
    let min_stun_rate: f32 = param_f32(def, values, "min_stun_rate", at)?;
    let stun_rate: f32 = param_f32(def, values, "stun_rate", at)?;
    let weak_bone: String = param_str(def, values, "weak_bone", at)?;
    let weak_radius: f32 = param_f32(def, values, "weak_radius", at)?;
    let remap_stun: bool = param_bool(def, values, "remap_stun_reaction", at)?;
    if !min_stun_rate.is_finite() || min_stun_rate < 0.0 {
        return Err(Refusal::new(Kind::BadValue, "damage_guard_tuning: min_stun_rate must be non-negative and finite".to_string()).at_change(at).at_card(def.id).into());
    }
    if !stun_rate.is_finite() || stun_rate < 0.0 {
        return Err(Refusal::new(Kind::BadValue, "damage_guard_tuning: stun_rate must be non-negative and finite".to_string()).at_change(at).at_card(def.id).into());
    }
    if !weak_bone.is_empty() && (!weak_radius.is_finite() || weak_radius <= 0.0) {
        return Err(Refusal::new(Kind::BadValue, "damage_guard_tuning: weak_radius must be positive and finite".to_string()).at_change(at).at_card(def.id).into());
    }

    let life_old: String = n
        .life
        .clone()
        .ok_or_else(|| Refusal::new(Kind::DataFile, format!("{} has no LifeParam", n.base)).at_change(at).at_card(def.id))?;
    let life_new: String = st.ensure_byml(base_pack, &life_old, kit::life_file(&n.enemy))?;
    st.set_actor_ref("LifeRef", &life_new);

    if !damage_ext.is_empty() || !guard_ext.is_empty() || min_stun_rate > 0.0 || stun_rate > 0.0 || !weak_bone.is_empty() {
        let dmg_old: String = refd_opt(base_pack, &life_old, "DamageParameters")
            .ok_or_else(|| Refusal::new(Kind::DataFile, format!("{} LifeParam has no DamageParameters", n.base)).at_change(at).at_card(def.id))?;
        let dmg_entry: &Entry = find_entry(base_pack, &dmg_old)?;
        let raw: &[u8] = &dmg_entry.data;
        let mut dy: By = By::parse(raw)?;

        if !damage_ext.is_empty() {
            dy.root.set(DMG_EXT_KEY, Nd::U32(ext_hash(&damage_ext)));
        }
        if !guard_ext.is_empty() {
            dy.root.set(GRD_EXT_KEY, Nd::U32(ext_hash(&guard_ext)));
        }
        if min_stun_rate > 0.0 || stun_rate > 0.0 || !weak_bone.is_empty() {
            let ext: &mut Nd = dy
                .root
                .get_mut(EXTERNAL)
                .ok_or(E::Format("damage_guard_tuning: DamageParameters lacks ExternalDamageParameters"))?;
            if min_stun_rate > 0.0 || stun_rate > 0.0 {
                let rates: &mut Nd = ext
                    .get_mut(RATES)
                    .ok_or(E::Format("damage_guard_tuning: DamageParameters lacks DamageRates"))?;
                let Nd::Hash(pairs) = rates else {
                    return Err(E::Format("damage_guard_tuning: DamageRates is not a hash map").into());
                };
                for (h, v) in pairs.iter_mut() {
                    if min_stun_rate > 0.0 && (*h == HOOKSHOT_HASH || *h == ARROW_HASH || *h == HAMMER_HASH) {
                        if let Nd::F32(cur) = v {
                            if *cur < min_stun_rate {
                                *cur = min_stun_rate;
                            }
                        }
                    }
                    if stun_rate > 0.0 && (*h == HOOKSHOT_HASH || *h == ARROW_HASH) {
                        if let Nd::F32(cur) = v {
                            *cur = stun_rate;
                        }
                    }
                }
            }
            if !weak_bone.is_empty() {
                let zero_vec = || {
                    Nd::Map(vec![
                        ("X".to_string(), Nd::F32(0.0)),
                        ("Y".to_string(), Nd::F32(0.0)),
                        ("Z".to_string(), Nd::F32(0.0)),
                    ])
                };
                let entry: Nd = Nd::Map(vec![
                    ("CheckDirForAll".to_string(), Nd::Bool(false)),
                    ("CheckDirForLightShock".to_string(), Nd::Bool(false)),
                    ("CheckNonWeakPointHitDamage".to_string(), Nd::Bool(true)),
                    ("HeadshotBoneForwardDir".to_string(), Nd::I32(0)),
                    ("HeadshotBoneName".to_string(), Nd::Str(weak_bone)),
                    ("HeadshotCalcType".to_string(), Nd::U32(HEADSHOT_CALC_SPHERE)),
                    ("HeadshotCheckRadius".to_string(), Nd::F32(weak_radius)),
                    ("HeadshotCheckRadiusOffset".to_string(), zero_vec()),
                    ("HeadshotDamageRatio".to_string(), Nd::F32(1.0)),
                    ("HeadshotHitRadius".to_string(), Nd::F32(weak_radius)),
                    ("HeadshotHitRadiusOffset".to_string(), zero_vec()),
                    ("HeadshotNoTutorialUI".to_string(), Nd::Bool(true)),
                ]);
                ext.set("IsHeadshotOnlyDamage", Nd::Bool(true));
                ext.set("HeadshotDamageParameters", Nd::Arr(vec![entry]));
            }
        }
        let out: Vec<u8> = rb::byml(&dy, E::Format("damage_guard_tuning: DamageParameters does not read back"))?;
        let dmg_new: String = kit::damage_params_file(&n.enemy);
        st.add_peer(dmg_old, raw.len());
        st.add_own_raw(dmg_new.clone(), out);
        if let Some((_, ly)) = st.bymls.get_mut(&life_old) {
            ly.root.set("DamageParameters", Nd::Str(pk::work(&dmg_new)));
        }
    }

    if remap_stun {
        let seq_old: String = st.resolve_and_wire_data(base_pack, n, SEQ, at)?;
        let react_ref: String = {
            let (_, sby): &mut (String, By) = st.bymls.get_mut(&seq_old).ok_or(E::Format("damage_guard_tuning: InterruptSeqParam missing"))?;
            find_and_replace_reaction_ref(&mut sby.root, None)
                .ok_or_else(|| Refusal::new(Kind::DataFile, format!("{} InterruptSeqParam has no ExternalDamageReactionTable", n.base)).at_change(at).at_card(def.id))?
        };
        let react_old: String = resolve_ref(&react_ref).ok_or(E::Format("damage_guard_tuning: invalid ExternalDamageReactionTable ref"))?;
        let react_raw: Vec<u8> = if let Some(e) = base_pack.iter().find(|e| e.name == react_old) {
            e.data.clone()
        } else {
            let zs_path: String = format!("{react_old}.zs");
            if rf.has(&zs_path)? {
                rf.read_zs(&zs_path)?
            } else {
                rf.read(&react_old)?
            }
        };
        let mut y: By = By::parse(&react_raw)?;
        let cells: &mut Vec<(String, Nd)> = y
            .root
            .get_mut(CELL_LIST)
            .and_then(|n: &mut Nd| match n {
                Nd::Map(m) => Some(m),
                _ => None,
            })
            .ok_or(E::Format("damage_guard_tuning: reaction table lacks CellList"))?;
        for key in REACT_CELLS {
            let cell: Nd = Nd::Map(vec![
                ("$type".to_string(), Nd::Str(CELL_TYPE.to_string())),
                (ACTION_VERB.to_string(), Nd::U32(INTERRUPT_BOOMERANG)),
            ]);
            if let Some((_, existing)) = cells.iter_mut().find(|(k, _)| k == key) {
                *existing = cell;
            } else {
                cells.push((key.to_string(), cell));
            }
        }
        cells.sort_by(|a, b| a.0.cmp(&b.0));
        let react_bytes: Vec<u8> = rb::byml(&y, E::Format("damage_guard_tuning: reaction table does not read back"))?;
        let react_new: String = format!("System/CombinationDataTableData/game__life__ExternalDamageReactionTable_{}.pp__CombinationDataTableData.bgyml", n.enemy);
        st.add_peer(react_old, react_raw.len());
        st.add_own_raw(react_new.clone(), react_bytes);
        if let Some((_, sby)) = st.bymls.get_mut(&seq_old) {
            let new_ref: String = pk::work(&react_new);
            let _: Option<String> = find_and_replace_reaction_ref(&mut sby.root, Some(&new_ref));
        }
    }

    Ok(())
}
