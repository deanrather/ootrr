use super::floormaster_mini::{file, rename, repoint, stem};
use crate::custom_enemies::readback as rb;
use crate::ainb::build::Spec;
use crate::ainb::build::LINKED as LK;
use crate::ainb::{retitle, title, Ainb, Plug};
use crate::byml::{Byml as By, Node as Nd};
use crate::custom_enemies::pack::{self as pk, Made};
use crate::error::{Error as E, Res};
use crate::modpack::Pack;
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::sarc::Entry;
use crate::staging::Out;

pub const BASE: &str = "Enemy_Moblin_Club";
pub const CLASS: &str = "Enemy_C_MoblinClub";
pub const KIND: &str = CLASS;
pub const ACTION_ROOT: &str = "AI/Enemy_Moblin_Club.action.root.ainb";
pub const ACTION_ROOT_NEW: &str = "AI/Enemy_C_MoblinClub.action.root.ainb";
pub const LAND_BATTLE: &str = "AI/Enemy_Moblin_Club_LandBattle.actionseq.root.ainb";
pub const LAND_BATTLE_NEW: &str = "AI/Enemy_C_MoblinClub_LandBattle.actionseq.root.ainb";
pub const BASIC_ATTACK: &str = "AI/MoblinClub.action.basicattack.module.ainb";
pub const BASIC_ATTACK_NEW: &str = "AI/MoblinClubC.action.basicattack.module.ainb";
pub const LAND_ASC: &str = "Game/BSA/ActionSeqContainer/Enemy_Moblin_Club_LandBattle.game__bsa__ActionSeqContainer.bgyml";
pub const LAND_ASC_NEW: &str = "Game/BSA/ActionSeqContainer/Enemy_C_MoblinClub_LandBattle.game__bsa__ActionSeqContainer.bgyml";
pub const SCHED: &str = "BSA/SchedulerParam/Enemy_Moblin_Club.game__bsa__SchedulerParam.bgyml";
pub const SCHED_NEW: &str = "BSA/SchedulerParam/Enemy_C_MoblinClub.game__bsa__SchedulerParam.bgyml";
pub const BSA: &str = "Component/BSAParam/Enemy_Moblin_Club.game__component__BSAParam.bgyml";
pub const BSA_NEW: &str = "Component/BSAParam/Enemy_C_MoblinClub.game__component__BSAParam.bgyml";
pub const SIGHT: &str = "Component/PerceptionReceiverParam/Enemy_Moblin_Club.game__component__PerceptionReceiverParam.bgyml";
pub const REF: &str = "PerceptionReceiverRef";
const BSA_REF: &str = "BSARef";
pub const SIGHT_KEY: &str = "SightParam";
pub const DISCOVER_KEY: &str = "DiscoverAngle";
pub const DISCOVER_ANGLE: f32 = 360.0;

pub fn base_of(g: &str) -> Option<&'static str> {
    (g == CLASS).then_some(BASE)
}

const SELECTOR: &str = "SelectorRangeAntiChattering";
const SET_VEC3: &str = "ExecuteBlackboardSetVec3fToBlackBoard";
const FWD_QUERY: &str = "QueryPhysicsCctGetForwardDir";
const BB_KEY: &str = "BlackboardKey";
const HOME_FWD: &str = "HomeForwardDir";
const VEC_IN: &str = "Vector";
const RANGE_IN: &str = "Range";
const WEAPON_RANGE_IN: &str = "ConsiderWeaponRange";
const EXEC_ONCE: &str = "ExecuteOnce";
const IS_LOOP: &str = "IsLoop";
const PLAY: &str = "Common.ExecuteStopAndPlayAS.module";
const AS_CMD: &str = "ASCommand";
const ATTACK: &str = "Attack";
const THROW: &str = "QueryASGetTriggerEventObjThrow";
const PICK: &str = "SelectorMathLessOrEqualF32";
const SET_S32: &str = "ExecuteBlackboardSetS32";
const DIR_KEY: &str = "MoblinClub_CurrentDirection";
const ARGS: &str = "QueryBSAGetActionVerbArgs";
const TARGET_POS: &str = "TargetPos";
const FRAME_Q: &str = "QueryASGetSklAnmCurrentFrame";
const LE_Q: &str = "QueryMathLessOrEqualF32";
const AND_Q: &str = "QueryLogicalConjunction";
const ROT_Q: &str = "QueryPhysicsCctCalcDirRotateToTarget";
const ROT_OUT: &str = "RotateDirToTarget";
const SET_FWD: &str = "ExecutePhysicsSetForwardDir";
const DUMMY: &str = "ExecuteGenericDummyAction";
const SEQ: u16 = 2;
const SIMUL: u16 = 3;
const S32_SEL: u16 = 1;
const BOOL_SEL: u16 = 7;
const INT_K: usize = 0;
const BOOL_K: usize = 1;
const F32_K: usize = 2;
const STR_K: usize = 3;
const VEC3_K: usize = 4;
const CONST_FLAG: u32 = 0x180_0000;
const VEC3_INSZ: usize = 24;
const OUT_SZ: usize = 4;
const SEL_LINK: usize = 8;
const ALWAYS_RANGE: f32 = 999.0;
const TURN_FROM: f32 = 21.0;
const TURN_TO: f32 = 48.0;
const TURN_SPEED: f32 = 2.0;
const TURN_LERP: f32 = 0.15;
const MIN_ROTATE: f32 = 0.1;
const REACH: f32 = 0.0875;

fn f(v: f32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

fn i(v: i32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

fn b(v: bool) -> Vec<u8> {
    u32::from(v).to_le_bytes().to_vec()
}

fn one(xs: Vec<usize>, what: &'static str) -> Res<usize> {
    match xs.as_slice() {
        [x] => Ok(*x),
        _ => Err(E::Format(what)),
    }
}

fn kids(a: &Ainb, el: usize) -> Vec<usize> {
    a.params[el].group(2).iter().map(|q| q.a as usize).collect()
}

fn reaches(a: &Ainb, from: usize, to: usize) -> bool {
    let mut todo: Vec<usize> = vec![from];
    let mut seen: Vec<bool> = vec![false; a.els.len()];
    while let Some(n) = todo.pop() {
        if n == to {
            return true;
        }
        if n < seen.len() && !seen[n] {
            seen[n] = true;
            todo.extend(kids(a, n));
        }
    }
    false
}

fn sets_middle(a: &Ainb, c: usize) -> bool {
    a.el_type(c) == SIMUL && kids(a, c).into_iter().any(|s| s < a.els.len() && a.el_name(s) == SET_S32 && a.prop_str(s, BB_KEY) == Some(DIR_KEY) && a.in_s32(s, "S32") == Some(0))
}

fn out_word(a: &Ainb, el: usize, k: usize, j: usize) -> Option<u32> {
    let o: usize = (a.params[el].ioe[k][2] as usize + j) * OUT_SZ;
    a.outs[k].get(o..o + OUT_SZ).map(|r| u32::from_le_bytes([r[0], r[1], r[2], r[3]]))
}

fn read_out(a: &mut Ainb, el: usize, k: usize, name: &str) -> Res<i16> {
    let n: usize = a.params[el].ioe[k][3] as usize;
    let j: usize = (0..n)
        .find(|&j| out_word(a, el, k, j).is_some_and(|w| a.pool.get(w & !LK) == Some(name)))
        .ok_or(E::Format("club moblin: an output to read is missing"))?;
    let w: u32 = out_word(a, el, k, j).ok_or(E::Format("club moblin: output out of range"))? | LK;
    let o: usize = (a.params[el].ioe[k][2] as usize + j) * OUT_SZ;
    a.outs[k][o..o + OUT_SZ].copy_from_slice(&w.to_le_bytes());
    i16::try_from(j).map_err(|_| E::Format("club moblin: output index out of range"))
}

fn swing_of(a: &Ainb) -> Res<usize> {
    let q: usize = one(a.find_els(THROW), "club moblin: basicattack does not hold a single throw-event query")?;
    let sws: Vec<usize> = (0..a.els.len())
        .filter(|&n| a.el_type(n) == BOOL_SEL && a.find_in(n, BOOL_K, "Input").and_then(|g| a.input(BOOL_K, g)).is_some_and(|x| usize::try_from(x.src).ok() == Some(q)))
        .collect();
    let sw: usize = one(sws, "club moblin: basicattack does not hold a single shockwave switch")?;
    let (swing, _): (usize, usize) = a.parent_of(sw)?;
    let plays: Vec<usize> = a.find_els(PLAY).into_iter().filter(|&n| a.prop_str(n, AS_CMD) == Some(ATTACK)).collect();
    let play: usize = one(plays, "club moblin: basicattack does not play Attack once")?;
    if a.el_type(swing) != SIMUL || !reaches(a, swing, play) {
        return Err(E::Format("club moblin: the shockwave switch is not beside the swing"));
    }
    Ok(swing)
}

fn middle_of(a: &Ainb) -> Res<usize> {
    let ms: Vec<usize> = (0..a.els.len())
        .filter(|&n| {
            let ks: Vec<usize> = kids(a, n);
            a.el_type(n) == S32_SEL && !ks.is_empty() && ks.into_iter().all(|c| c < a.els.len() && sets_middle(a, c))
        })
        .collect();
    one(ms, "club moblin: basicattack does not hold a single middle swing")
}

fn picks(a: &Ainb) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (n, p) in a.params.iter().enumerate() {
        if a.el_name(n) == PICK {
            continue;
        }
        let at: usize = p.pl[2][1] as usize;
        for (j, q) in p.group(2).iter().enumerate() {
            if (q.a as usize) < a.els.len() && a.el_name(q.a as usize) == PICK {
                out.push((n, at + j));
            }
        }
    }
    out
}

fn child(a: &mut Ainb, parent: usize, c: usize) -> Res<()> {
    let nm: u32 = a.pool.add("");
    let n: usize = a.params[parent].group(2).len();
    a.params[parent].add_plug(2, n, Plug { a: c as u32, b: nm, extra: Vec::new() })
}

fn add_turn(a: &mut Ainb, swing: usize) -> Res<()> {
    let args: usize = one(a.find_els(ARGS), "club moblin: basicattack does not hold a single action-verb query")?;
    let tgt: i16 = read_out(a, args, VEC3_K, TARGET_POS)?;
    let frame: usize = a.add_node(&Spec::query(FRAME_Q, "ootrr club moblin frame").idle(INT_K, "Slot", i(0)).out(F32_K, "Frame"))?;
    let from: usize = a.add_node(&Spec::query(LE_Q, "ootrr club moblin turn from").constant(F32_K, "F32", f(TURN_FROM)).linked(F32_K, "F32Base", frame, 0).out(BOOL_K, "Bool"))?;
    let to: usize = a.add_node(&Spec::query(LE_Q, "ootrr club moblin turn to").linked(F32_K, "F32", frame, 0).constant(F32_K, "F32Base", f(TURN_TO)).out(BOOL_K, "Bool"))?;
    let both: usize = a.add_node(&Spec::query(AND_Q, "ootrr club moblin turn window").linked(BOOL_K, "ValueA", from, 0).linked(BOOL_K, "ValueB", to, 0).out(BOOL_K, "Result"))?;
    let rot: usize = a.add_node(
        &Spec::query(ROT_Q, "ootrr club moblin turn dir")
            .idle(F32_K, "MinRotateRate", f(MIN_ROTATE))
            .idle(F32_K, "ReachingThreshold", f(REACH))
            .constant(F32_K, "RotateAngularSpeed", f(TURN_SPEED))
            .constant(F32_K, "RotateBaseLerpRate", f(TURN_LERP))
            .idle(VEC3_K, "ForceTurnDir", vec![0; 12])
            .linked(VEC3_K, TARGET_POS, args, tgt)
            .spare(BOOL_K, "ReachedToTarget")
            .out(VEC3_K, ROT_OUT),
    )?;
    let set: usize = a.add_node(&Spec::node(SET_FWD, "ootrr club moblin turn").prop(BOOL_K, "IsDirZeroWhenLeave", b(false)).linked(VEC3_K, VEC_IN, rot, 0))?;
    let idle: usize = a.add_node(&Spec::node(DUMMY, "ootrr club moblin no turn"))?;
    let mut sw: Spec = Spec::composite(BOOL_SEL, "ootrr club moblin turn switch")
        .prop(INT_K, "CalculateTiming", i(0))
        .prop(BOOL_K, "ChildFrameSync", b(false))
        .prop(BOOL_K, "InputValue", b(false))
        .prop(BOOL_K, "IsNoSelectWhenChildBusy", b(false))
        .linked(BOOL_K, "Input", both, 0)
        .kid(set, "True")
        .kid(idle, "False");
    sw.link_extra = SEL_LINK;
    let s: usize = a.add_node(&sw)?;
    child(a, swing, s)
}

fn add_follow(a: &mut Ainb, swing: usize, fwd: usize, at: i16) -> Res<()> {
    let key: Vec<u8> = a.pool.add(HOME_FWD).to_le_bytes().to_vec();
    let s: usize = a.add_node(
        &Spec::node(SET_VEC3, "ootrr club moblin follow")
            .prop(INT_K, "BlackboardType", i(0))
            .prop(BOOL_K, EXEC_ONCE, b(false))
            .prop(BOOL_K, "IsIgnoreNotExistsError", b(false))
            .prop(STR_K, BB_KEY, key)
            .linked(VEC3_K, VEC_IN, fwd, at),
    )?;
    child(a, swing, s)
}

fn checked_write(a: &Ainb, what: &str) -> Res<Vec<u8>> {
    rb::sound(a, format_args!("club moblin: {what}: "), ", ")?;
    let out: Vec<u8> = a.write()?;
    let back: Ainb = Ainb::parse(&out)?;
    if back.write()? != out
        || back.params != a.params
        || back.props != a.props
        || back.ins != a.ins
        || back.outs != a.outs
        || back.qids != a.qids
        || back.att_idx != a.att_idx
        || back.atts.len() != a.atts.len()
    {
        return Err(E::Msg(format!("club moblin: patched {what} does not read back")));
    }
    Ok(out)
}

pub fn patch_land_battle(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let sels: Vec<usize> = a.find_els(SELECTOR);
    let [sel] = sels.as_slice() else {
        return Err(E::Format("club moblin: LandBattle is missing its range selector"));
    };
    let range_g: usize = a.find_in(*sel, F32_K, RANGE_IN).ok_or(E::Format("club moblin: LandBattle selector has no Range input"))?;
    let wpn_g: usize = a.find_in(*sel, BOOL_K, WEAPON_RANGE_IN).ok_or(E::Format("club moblin: LandBattle selector has no ConsiderWeaponRange input"))?;
    let range_ok: bool = a
        .input(F32_K, range_g)
        .is_some_and(|x| x.flags == CONST_FLAG && x.val == ALWAYS_RANGE.to_le_bytes());
    let wpn_ok: bool = a.input(BOOL_K, wpn_g).is_some_and(|x| x.val == 0u32.to_le_bytes());
    if range_ok && wpn_ok && title(&a) == Some(stem(LAND_BATTLE_NEW)) {
        return Ok(raw.to_vec());
    }
    a.set_in_flags(F32_K, range_g, CONST_FLAG)?;
    a.set_in_val(F32_K, range_g, &ALWAYS_RANGE.to_le_bytes())?;
    a.set_in_val(BOOL_K, wpn_g, &0u32.to_le_bytes())?;
    retitle(&mut a, stem(LAND_BATTLE_NEW));
    checked_write(&a, "LandBattle")
}

pub fn patch_basic_attack(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let swing: usize = swing_of(&a)?;
    let mid: usize = middle_of(&a)?;
    let outer: Vec<(usize, usize)> = picks(&a);
    match outer.as_slice() {
        [] if (0..a.els.len()).any(|n| a.el_type(n) == SEQ && kids(&a, n).contains(&mid)) => {}
        [(s, _)] if a.el_type(*s) == SEQ => {}
        _ => return Err(E::Format("club moblin: basicattack does not pick its swing side once")),
    }
    let in_swing: Vec<usize> = kids(&a, swing);
    let has_turn: bool = in_swing.iter().any(|&c| a.el_type(c) == BOOL_SEL && kids(&a, c).into_iter().any(|t| t < a.els.len() && a.el_name(t) == SET_FWD));
    let has_follow: bool = in_swing.iter().any(|&c| a.el_name(c) == SET_VEC3 && a.prop_str(c, BB_KEY) == Some(HOME_FWD));
    let sets: Vec<usize> = a.find_els(SET_VEC3).into_iter().filter(|&n| a.prop_str(n, BB_KEY) == Some(HOME_FWD) && !in_swing.contains(&n)).collect();
    let set_home: usize = one(sets, "club moblin: basicattack does not hold a single HomeForwardDir setter")?;
    let loops: Vec<usize> = (0..a.els.len()).filter(|&n| a.prop_bool(n, IS_LOOP) == Some(true)).collect();
    let has_fwd: bool = !a.find_els(FWD_QUERY).is_empty();
    let once_off: bool = a.prop_bool(set_home, EXEC_ONCE) == Some(false);
    if has_fwd && once_off && loops.is_empty() && outer.is_empty() && has_turn && has_follow && title(&a) == Some(stem(BASIC_ATTACK_NEW)) {
        return Ok(raw.to_vec());
    }
    if !has_fwd {
        let g: usize = a.find_in(set_home, VEC3_K, VEC_IN).ok_or(E::Format("club moblin: HomeForwardDir setter has no Vector input"))?;
        let old_src: usize = a
            .input(VEC3_K, g)
            .and_then(|x| usize::try_from(x.src).ok())
            .ok_or(E::Format("club moblin: HomeForwardDir Vector input is not linked"))?;
        let fwd: usize = a.add_node(&Spec::query(FWD_QUERY, "ootrr club moblin fwd").out(VEC3_K, VEC_IN))?;
        let vec_nm: u32 = a.pool.add(VEC_IN);
        a.params[fwd].add_plug(0, 0, Plug { a: set_home as u32, b: vec_nm, extra: Vec::new() })?;
        if let Some(pos) = a.params[old_src].group(0).iter().position(|q| q.a == set_home as u32) {
            a.params[old_src].remove_plug(0, pos)?;
        }
        let off: usize = g * VEC3_INSZ;
        let rec: &mut [u8] = a.ins[VEC3_K].get_mut(off..off + VEC3_INSZ).ok_or(E::Format("club moblin: Vector input out of range"))?;
        rec[4..6].copy_from_slice(&(fwd as i16).to_le_bytes());
        rec[6..8].copy_from_slice(&0i16.to_le_bytes());
        let qstart: usize = u16::from_le_bytes([a.els[set_home][0x24], a.els[set_home][0x25]]) as usize;
        let qcnt: usize = u16::from_le_bytes([a.els[set_home][0x26], a.els[set_home][0x27]]) as usize;
        if qcnt != 1 || 4 * (qstart + 1) > a.qids.len() {
            return Err(E::Format("club moblin: unexpected query list on HomeForwardDir setter"));
        }
        let qpos: usize = a.query_pos(fwd).ok_or(E::Format("club moblin: forward query has no query index"))?;
        a.qids[4 * qstart..4 * qstart + 2].copy_from_slice(&(qpos as u16).to_le_bytes());
    }
    a.set_prop_bool(set_home, EXEC_ONCE, false)?;
    for l in loops {
        a.set_prop_bool(l, IS_LOOP, false)?;
    }
    if let [(s, at)] = outer.as_slice() {
        a.params[*s].plugs[*at].a = mid as u32;
    }
    let fwd: usize = one(a.find_els(FWD_QUERY), "club moblin: basicattack does not hold a single forward query")?;
    let fwd_at: i16 = read_out(&mut a, fwd, VEC3_K, VEC_IN)?;
    if !has_turn {
        add_turn(&mut a, swing)?;
    }
    if !has_follow {
        add_follow(&mut a, swing, fwd, fwd_at)?;
    }
    retitle(&mut a, stem(BASIC_ATTACK_NEW));
    checked_write(&a, "basicattack")
}

pub fn patch_action_root(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let at: Vec<usize> = a.find_els(stem(BASIC_ATTACK));
    if at.is_empty() && !a.find_els(stem(BASIC_ATTACK_NEW)).is_empty() && title(&a) == Some(stem(ACTION_ROOT_NEW)) {
        return Ok(raw.to_vec());
    }
    if at.is_empty() {
        return Err(E::Format("club moblin: action.root has no basicattack module"));
    }
    for i in at {
        rename(&mut a, i, stem(BASIC_ATTACK_NEW));
    }
    repoint(&mut a, file(BASIC_ATTACK), file(BASIC_ATTACK_NEW))?;
    retitle(&mut a, stem(ACTION_ROOT_NEW));
    checked_write(&a, "action.root")
}

pub fn patch_sight(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    let s: &mut Nd = y.root.get_mut(SIGHT_KEY).ok_or(E::Format("club moblin: perception file has no SightParam"))?;
    match s.get(DISCOVER_KEY) {
        Some(Nd::F32(v)) if (*v - DISCOVER_ANGLE).abs() <= f32::EPSILON => return Ok(raw.to_vec()),
        Some(Nd::F32(_)) => {}
        _ => return Err(E::Format("club moblin: SightParam has no float DiscoverAngle")),
    }
    if !s.set(DISCOVER_KEY, Nd::F32(DISCOVER_ANGLE)) {
        return Err(E::Format("club moblin: could not set DiscoverAngle"));
    }
    rb::byml(&y, E::Format("club moblin: patched PerceptionReceiverParam does not read back"))
}

fn patch_land_asc(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    let Nd::Arr(seqs) = y.root.get_mut("ActionSeqs").ok_or(E::Format("club moblin: LandBattle container has no ActionSeqs"))? else {
        return Err(E::Format("club moblin: ActionSeqs is not an array"));
    };
    let old_ain: String = format!("Work/AI/Root/Enemy/{}.ain", stem(LAND_BATTLE));
    let new_ain: String = format!("Work/AI/Root/Enemy/{}.ain", stem(LAND_BATTLE_NEW));
    let mut hit: usize = 0;
    for s in seqs.iter_mut() {
        if s.get("AinPath").and_then(Nd::as_str) == Some(old_ain.as_str()) {
            s.set("AinPath", Nd::Str(new_ain.clone()));
            hit += 1;
        }
    }
    if hit == 0 {
        return Err(E::Msg(format!("club moblin: LandBattle container does not reference {old_ain}")));
    }
    y.write()
}

fn patch_sched(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    let Nd::Arr(verbs) = y.root.get_mut("BrainVerbs").ok_or(E::Format("club moblin: SchedulerParam has no BrainVerbs"))? else {
        return Err(E::Format("club moblin: BrainVerbs is not an array"));
    };
    let old_asc: String = pk::work(LAND_ASC);
    let new_asc: String = pk::work(LAND_ASC_NEW);
    let mut hit: usize = 0;
    for v in verbs.iter_mut() {
        if v.get("ActionSeqContainer").and_then(Nd::as_str) == Some(old_asc.as_str()) {
            v.set("ActionSeqContainer", Nd::Str(new_asc.clone()));
            hit += 1;
        }
    }
    if hit != 1 {
        return Err(E::Msg(format!("club moblin: SchedulerParam does not reference {old_asc} once")));
    }
    y.write()
}

fn patch_bsa(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    let old_act: String = format!("Work/AI/Root/Enemy/{}.ain", stem(ACTION_ROOT));
    if y.root.get("ActionSlotMainAin").and_then(Nd::as_str) != Some(old_act.as_str()) {
        return Err(E::Msg(format!("club moblin: BSAParam ActionSlotMainAin does not match {old_act}")));
    }
    y.root.set("ActionSlotMainAin", Nd::Str(format!("Work/AI/Root/Enemy/{}.ain", stem(ACTION_ROOT_NEW))));
    let old_sched: String = pk::work(SCHED);
    if y.root.get("SchedulerParamPath").and_then(Nd::as_str) != Some(old_sched.as_str()) {
        return Err(E::Msg(format!("club moblin: BSAParam SchedulerParamPath does not match {old_sched}")));
    }
    y.root.set("SchedulerParamPath", Nd::Str(pk::work(SCHED_NEW)));
    y.write()
}

fn entry<'a>(base: &'a [Entry], path: &str) -> Res<&'a Entry> {
    base.iter().find(|e| e.name == path).ok_or_else(|| E::Msg(format!("club moblin: Enemy_Moblin_Club pack is missing {path}")))
}

pub fn build(base: &[Entry], from: &str, class: &str) -> Res<Vec<Entry>> {
    if base.iter().any(|e| e.name.contains(class)) {
        return Err(E::Msg(format!("club moblin: the {from} pack already holds files named {class}")));
    }
    let mut out: Vec<Entry> = base.to_vec();
    out.push(Entry { name: LAND_BATTLE_NEW.to_string(), data: patch_land_battle(&entry(base, LAND_BATTLE)?.data)? });
    out.push(Entry { name: BASIC_ATTACK_NEW.to_string(), data: patch_basic_attack(&entry(base, BASIC_ATTACK)?.data)? });
    out.push(Entry { name: ACTION_ROOT_NEW.to_string(), data: patch_action_root(&entry(base, ACTION_ROOT)?.data)? });
    out.push(Entry { name: LAND_ASC_NEW.to_string(), data: patch_land_asc(&entry(base, LAND_ASC)?.data)? });
    out.push(Entry { name: SCHED_NEW.to_string(), data: patch_sched(&entry(base, SCHED)?.data)? });
    out.push(Entry { name: BSA_NEW.to_string(), data: patch_bsa(&entry(base, BSA)?.data)? });
    let dst_perc: String = pk::perception_file(class);
    out.push(Entry { name: dst_perc.clone(), data: patch_sight(&entry(base, SIGHT)?.data)? });
    out.push(Entry { name: pk::actor_file(class), data: pk::actor_param_with(from, &[(REF, format!("?{dst_perc}")), (BSA_REF, format!("?{BSA_NEW}"))])? });
    Ok(out)
}

pub fn placed(rf: &mut Romfs, outs: &[Out]) -> Res<Vec<&'static str>> {
    pk::placed_of(rf, outs, &[CLASS])
}

pub fn stage(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst) -> Res<Made> {
    let mut m: Made = pk::stage_with(rf, have, rst, &[CLASS], base_of, build)?;
    let perc: String = pk::perception_file(CLASS);
    pk::size_new(rf, have, rst, &mut m, BASE, CLASS, &[&perc, LAND_BATTLE_NEW, BASIC_ATTACK_NEW, ACTION_ROOT_NEW, LAND_ASC_NEW, SCHED_NEW, BSA_NEW])?;
    Ok(m)
}

pub fn write(rf: &mut Romfs, pack: &Pack, rst: &mut Option<Rst>, classes: &[&str]) -> Res<usize> {
    if !classes.contains(&CLASS) {
        return Ok(0);
    }
    pk::write_staged(rf, pack, rst, "club moblin: no size table", stage)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::audit;
    use crate::rsizetable;
    use crate::romfs::Romfs as Rf;

    fn game() -> Option<Rf> {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            eprintln!("OOTRR_ROMFS is not set: this game-file test is skipped");
            return None;
        };
        Some(Rf::open(std::path::Path::new(&root)).unwrap())
    }

    fn byml_bytes(root: Nd) -> Vec<u8> {
        By { root, version: 7, big: false }.write().unwrap()
    }

    #[test]
    fn patches_sight_and_is_idempotent() {
        let sight: Nd = Nd::Map(vec![(DISCOVER_KEY.to_string(), Nd::F32(90.0))]);
        let raw: Vec<u8> = byml_bytes(Nd::Map(vec![(SIGHT_KEY.to_string(), sight)]));
        let one: Vec<u8> = patch_sight(&raw).unwrap();
        let y: By = By::parse(&one).unwrap();
        assert_eq!(y.root.get(SIGHT_KEY).and_then(|s| s.get(DISCOVER_KEY)), Some(&Nd::F32(DISCOVER_ANGLE)));
        let two: Vec<u8> = patch_sight(&one).unwrap();
        assert_eq!(two, one);
    }

    #[test]
    fn rejects_bad_sight() {
        let no_sight: Vec<u8> = byml_bytes(Nd::Map(vec![("Other".to_string(), Nd::Bool(true))]));
        assert!(patch_sight(&no_sight).is_err());
        let no_angle: Vec<u8> = byml_bytes(Nd::Map(vec![(SIGHT_KEY.to_string(), Nd::Map(vec![]))]));
        assert!(patch_sight(&no_angle).is_err());
    }

    #[test]
    fn stage_pack_swings_in_the_middle_turns_while_the_club_is_up_and_audits_all_ainbs() {
        let Some(mut rf) = game() else {
            return;
        };
        let raw_pack: Vec<u8> = rf.read_zs(&pk::pack_of(BASE)).unwrap();
        let before: Vec<Entry> = crate::sarc::parse(&raw_pack).unwrap();
        let lb0: &Entry = before.iter().find(|e| e.name == LAND_BATTLE).unwrap();
        let ab0: Ainb = Ainb::parse(&lb0.data).unwrap();
        assert_eq!(ab0.atts.len(), 1);
        assert!(audit(&ab0).is_empty());
        assert_eq!(ab0.write().unwrap(), lb0.data);

        let mut rst: Rst = rsizetable::load(&mut rf).unwrap();
        let m: Made = stage(&mut rf, &|_| None, &rst).unwrap();
        assert!(m.grown.is_empty(), "unexpected grown vanilla files: {:?}", m.grown);
        let out1: &Out = m.outs.iter().find(|o| o.path == pk::pack_of(CLASS)).unwrap();
        let after1: Vec<Entry> = crate::sarc::parse(&rf.zs.decompress(&out1.z).unwrap()).unwrap();
        assert_eq!(after1.len(), before.len() + 8);
        for b in &before {
            let got: &Entry = after1.iter().find(|e| e.name == b.name).unwrap();
            assert_eq!(got.data, b.data, "{CLASS} mutated vanilla path {}", b.name);
        }

        let lb_bytes: &[u8] = &after1.iter().find(|e| e.name == LAND_BATTLE_NEW).unwrap().data;
        let lb1: Ainb = Ainb::parse(lb_bytes).unwrap();
        assert_eq!(lb1.els.len(), ab0.els.len());
        assert_eq!(lb1.atts.len(), 1);
        assert!(lb1.params == ab0.params, "LandBattle plugs changed");
        let sel: usize = lb1.find_els(SELECTOR)[0];
        let rg: usize = lb1.find_in(sel, F32_K, RANGE_IN).unwrap();
        let rg_in: crate::ainb::Input = lb1.input(F32_K, rg).unwrap();
        assert_eq!(rg_in.flags, CONST_FLAG);
        assert_eq!(rg_in.val, ALWAYS_RANGE.to_le_bytes());
        let wg: usize = lb1.find_in(sel, BOOL_K, WEAPON_RANGE_IN).unwrap();
        assert_eq!(lb1.input(BOOL_K, wg).unwrap().val, 0u32.to_le_bytes());
        assert_eq!(patch_land_battle(lb_bytes).unwrap(), lb_bytes);

        let ba0: Ainb = Ainb::parse(&before.iter().find(|e| e.name == BASIC_ATTACK).unwrap().data).unwrap();
        let ba_bytes: &[u8] = &after1.iter().find(|e| e.name == BASIC_ATTACK_NEW).unwrap().data;
        let ba1: Ainb = Ainb::parse(ba_bytes).unwrap();
        swing_is_wired(&ba0, &ba1);
        assert_eq!(patch_basic_attack(ba_bytes).unwrap(), ba_bytes);

        let act0: Ainb = Ainb::parse(&before.iter().find(|e| e.name == ACTION_ROOT).unwrap().data).unwrap();
        let act_bytes: &[u8] = &after1.iter().find(|e| e.name == ACTION_ROOT_NEW).unwrap().data;
        let act1: Ainb = Ainb::parse(act_bytes).unwrap();
        assert!(act1.find_els(stem(BASIC_ATTACK)).is_empty());
        assert_eq!(act1.find_els(stem(BASIC_ATTACK_NEW)).len(), act0.find_els(stem(BASIC_ATTACK)).len());
        assert!(act1.props == act0.props, "action.root properties changed");
        assert_eq!(patch_action_root(act_bytes).unwrap(), act_bytes);

        let asg: &Entry = after1.iter().find(|e| e.name == pk::perception_file(CLASS)).unwrap();
        assert_eq!(By::parse(&asg.data).unwrap().root.get(SIGHT_KEY).and_then(|s| s.get(DISCOVER_KEY)), Some(&Nd::F32(DISCOVER_ANGLE)));

        let mut audited: usize = 0;
        for e in &after1 {
            if e.name.ends_with(".ainb") {
                let ab: Ainb = Ainb::parse(&e.data).unwrap();
                assert!(audit(&ab).is_empty(), "{}: {:?}", e.name, audit(&ab));
                assert_eq!(ab.write().unwrap(), e.data, "round-trip mismatch: {}", e.name);
                audited += 1;
            }
        }
        assert_eq!(audited, 13);
        let perc_file: String = pk::perception_file(CLASS);
        for p in [perc_file.as_str(), LAND_BATTLE_NEW, BASIC_ATTACK_NEW, ACTION_ROOT_NEW, LAND_ASC_NEW, SCHED_NEW, BSA_NEW] {
            assert!(m.sizes.iter().any(|(k, _)| k == p), "missing size for {p}");
        }
        assert!(pk::sized(&mut rf, &mut rst, &m).unwrap() >= m.sizes.len());
        for (p, sz) in &m.sizes {
            assert_eq!(rst.get(p), Some(*sz), "missing rsize for {p}");
        }
    }

    fn le(b: &[u8], at: usize) -> usize {
        u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize
    }

    fn text(b: &[u8], at: usize) -> String {
        let end: usize = at + b[at..].iter().position(|&c| c == 0).unwrap();
        String::from_utf8(b[at..end].to_vec()).unwrap()
    }

    fn src(a: &Ainb, el: usize, k: usize, name: &str) -> crate::ainb::Input {
        a.input(k, a.find_in(el, k, name).unwrap()).unwrap()
    }

    fn is_read(a: &Ainb, el: usize, k: usize, name: &str) -> bool {
        (0..a.params[el].ioe[k][3] as usize).any(|j| out_word(a, el, k, j).is_some_and(|w| w & LK != 0 && a.pool.get(w & !LK) == Some(name)))
    }

    fn const_f32(a: &Ainb, el: usize, name: &str, v: f32) {
        let x: crate::ainb::Input = src(a, el, F32_K, name);
        assert_eq!((x.src, x.flags, x.val), (-1, crate::ainb::build::CONST, v.to_le_bytes().to_vec()), "{name}");
    }

    fn vanilla_attack(rf: &mut Rf) -> (Ainb, Vec<u8>) {
        let raw_pack: Vec<u8> = rf.read_zs(&pk::pack_of(BASE)).unwrap();
        let before: Vec<Entry> = crate::sarc::parse(&raw_pack).unwrap();
        let raw: Vec<u8> = entry(&before, BASIC_ATTACK).unwrap().data.clone();
        (Ainb::parse(&raw).unwrap(), raw)
    }

    fn swing_is_wired(ba0: &Ainb, ba1: &Ainb) {
        assert_eq!(ba1.els.len(), ba0.els.len() + 10);
        assert!((0..ba1.els.len()).all(|n| ba1.prop_bool(n, IS_LOOP) != Some(true)));
        let sw0: usize = swing_of(ba0).unwrap();
        let sw1: usize = swing_of(ba1).unwrap();
        assert_eq!(sw0, sw1);
        for p in ["EndPolicy", "ResultPolicy"] {
            assert_eq!(ba1.prop_s32(sw1, p), Some(0), "{p}");
            assert_eq!(ba1.prop_s32(sw1, p), ba0.prop_s32(sw0, p), "{p}");
        }
        let k0: Vec<usize> = kids(ba0, sw0);
        let k1: Vec<usize> = kids(ba1, sw1);
        assert_eq!(k1.len(), k0.len() + 2);
        assert_eq!(k1[..k0.len()], k0[..]);
        let (sel, follow): (usize, usize) = (k1[k0.len()], k1[k0.len() + 1]);

        let mid: usize = middle_of(ba1).unwrap();
        let p0: Vec<(usize, usize)> = picks(ba0);
        assert_eq!(p0.len(), 1);
        let (seq, at): (usize, usize) = p0[0];
        assert_eq!(ba1.el_type(seq), SEQ);
        assert_eq!(ba1.params[seq].plugs[at].a as usize, mid);
        assert!(picks(ba1).is_empty());
        let s0: Vec<usize> = kids(ba0, seq);
        assert_eq!(kids(ba1, seq), vec![s0[0], mid, sw1]);

        assert_eq!(ba1.el_type(sel), BOOL_SEL);
        let names: Vec<&str> = ba1.params[sel].group(2).iter().map(|q| ba1.pool.get(q.b).unwrap()).collect();
        assert_eq!(names, ["True", "False"]);
        let both: usize = src(ba1, sel, BOOL_K, "Input").src as usize;
        assert_eq!(ba1.el_name(both), AND_Q);
        let from: usize = src(ba1, both, BOOL_K, "ValueA").src as usize;
        let to: usize = src(ba1, both, BOOL_K, "ValueB").src as usize;
        assert_eq!((ba1.el_name(from), ba1.el_name(to)), (LE_Q, LE_Q));
        const_f32(ba1, from, "F32", TURN_FROM);
        const_f32(ba1, to, "F32Base", TURN_TO);
        let frame: usize = src(ba1, from, F32_K, "F32Base").src as usize;
        assert_eq!(src(ba1, to, F32_K, "F32").src as usize, frame);
        assert_eq!(ba1.el_name(frame), FRAME_Q);
        let turn: Vec<usize> = kids(ba1, sel);
        assert_eq!((ba1.el_name(turn[0]), ba1.el_name(turn[1])), (SET_FWD, DUMMY));
        assert_eq!(ba1.prop_bool(turn[0], "IsDirZeroWhenLeave"), Some(false));
        let rot: usize = src(ba1, turn[0], VEC3_K, VEC_IN).src as usize;
        assert_eq!(ba1.el_name(rot), ROT_Q);
        const_f32(ba1, rot, "RotateAngularSpeed", TURN_SPEED);
        const_f32(ba1, rot, "RotateBaseLerpRate", TURN_LERP);
        let args: usize = one(ba1.find_els(ARGS), "args").unwrap();
        let tp: crate::ainb::Input = src(ba1, rot, VEC3_K, TARGET_POS);
        let calc: usize = one(ba0.find_els("QueryMathCalcDirAndDistToTarget"), "calc").unwrap();
        let tp0: crate::ainb::Input = src(ba0, calc, VEC3_K, "TargetPosition");
        assert_eq!((tp.src, tp.plug), (tp0.src, tp0.plug));
        assert_eq!(tp.src as usize, args);

        assert_eq!(ba1.el_name(follow), SET_VEC3);
        assert_eq!(ba1.prop_str(follow, BB_KEY), Some(HOME_FWD));
        assert_eq!(ba1.prop_bool(follow, EXEC_ONCE), Some(false));
        assert_eq!(ba1.prop_s32(follow, "BlackboardType"), Some(0));
        let fwd: usize = one(ba1.find_els(FWD_QUERY), "fwd").unwrap();
        assert_eq!(src(ba1, follow, VEC3_K, VEC_IN).src as usize, fwd);
        let homes: Vec<usize> = ba1.find_els(SET_VEC3).into_iter().filter(|&n| ba1.prop_str(n, BB_KEY) == Some(HOME_FWD) && n != follow).collect();
        assert_eq!(homes.len(), 1);
        assert_eq!(ba1.prop_bool(homes[0], EXEC_ONCE), Some(false));
        assert_eq!(src(ba1, homes[0], VEC3_K, VEC_IN).src as usize, fwd);

        for (el, k, name) in [(frame, F32_K, "Frame"), (from, BOOL_K, "Bool"), (to, BOOL_K, "Bool"), (both, BOOL_K, "Result"), (rot, VEC3_K, ROT_OUT), (args, VEC3_K, TARGET_POS), (fwd, VEC3_K, VEC_IN)] {
            assert!(is_read(ba1, el, k, name), "{el} {name} has no read bit");
        }
        assert!(!is_read(ba1, rot, BOOL_K, "ReachedToTarget"));
    }

    fn globals(a: &Ainb, stride: usize) -> Vec<String> {
        let h = |o: usize| -> usize { u16::from_le_bytes([a.bb[o], a.bb[o + 1]]) as usize };
        let blocks: Vec<(usize, usize, usize)> = (0..7).map(|t| (h(8 * t), h(8 * t + 2), h(8 * t + 4))).collect();
        let (n, first, _): (usize, usize, usize) = blocks.windows(2).find(|w| w[0].0 > 0 && w[1].2 - w[0].2 == stride * w[0].0).unwrap()[0];
        (first..first + n).map(|e| a.pool.get(le(&a.bb, 0x38 + 8 * e) as u32 & 0x3f_ffff).unwrap().to_string()).collect()
    }

    #[test]
    fn the_shockwave_flies_along_home_forward_dir_in_the_game_file_and_the_clone() {
        let Some(mut rf) = game() else {
            return;
        };
        let (ba0, raw): (Ainb, Vec<u8>) = vanilla_attack(&mut rf);
        let ba1: Ainb = Ainb::parse(&patch_basic_attack(&raw).unwrap()).unwrap();
        for a in [&ba0, &ba1] {
            let shoot: usize = one(a.find_els("OneShotShooterShoot"), "shoot").unwrap();
            let mul: usize = src(a, shoot, VEC3_K, "InitVel").src as usize;
            let v: crate::ainb::Input = src(a, mul, VEC3_K, VEC_IN);
            assert_eq!(v.src, -1);
            assert_eq!(v.flags & 0xffff_0000, 0x8000_0000);
            assert_eq!(globals(a, 12)[(v.flags & 0xffff) as usize], HOME_FWD);
        }
        let lb: Vec<u8> = crate::sarc::parse(&rf.read_zs(&pk::pack_of(BASE)).unwrap()).unwrap().into_iter().find(|e| e.name == LAND_BATTLE).unwrap().data;
        assert!(patch_basic_attack(&lb).is_err());
    }

    #[test]
    fn the_middle_swing_sets_only_attack_kinds_whose_clips_end_in_the_middle() {
        let Some(mut rf) = game() else {
            return;
        };
        let (_, raw): (Ainb, Vec<u8>) = vanilla_attack(&mut rf);
        let ba1: Ainb = Ainb::parse(&patch_basic_attack(&raw).unwrap()).unwrap();
        let mid: usize = middle_of(&ba1).unwrap();
        let mut kinds: Vec<i32> = kids(&ba1, mid)
            .into_iter()
            .flat_map(|c| kids(&ba1, c))
            .filter(|&s| ba1.el_name(s) == SET_S32 && ba1.prop_str(s, BB_KEY) == Some("AttackAnimType"))
            .map(|s| ba1.in_s32(s, "S32").unwrap())
            .collect();
        kinds.sort();
        kinds.dedup();
        assert_eq!(kinds, vec![0, 3, 6]);

        let b: Vec<u8> = rf.read_zs("AS/Enemy_Moblin_Club.root.asb.zs").unwrap();
        let own: &[u8] = b"Enemy_Moblin_Club.root\0";
        let pool: usize = b.windows(own.len()).position(|w| w == own).unwrap();
        let cmds: Vec<(String, usize)> = (0..le(&b, 0xC)).map(|c| 0x80 + c * 0x30).map(|o| (text(&b, pool + le(&b, o)), le(&b, o + 0x2C))).collect();
        let (_, node): &(String, usize) = cmds.iter().find(|(n, _)| n == ATTACK).unwrap();
        let nodes: usize = le(&b, 0x18);
        let body: usize = le(&b, nodes + node * 0x24 + 8);
        let first: usize = le(&b, body + 0x20);
        let cases: Vec<(usize, i32, usize)> = (0..(first - body - 0x20) / 4)
            .map(|k| le(&b, body + 0x20 + 4 * k))
            .map(|c| (le(&b, c), le(&b, c + 4) as i32, le(&b, c + 8)))
            .collect();
        let clip = |v: i32| -> String {
            let (_, _, n): &(usize, i32, usize) = cases.iter().find(|(w, x, _)| *w == 0 && *x == v).unwrap();
            text(&b, pool + le(&b, le(&b, nodes + n * 0x24 + 8) + 4))
        };
        let all: Vec<String> = (0..9).map(clip).collect();
        assert!(all.iter().all(|c| c.starts_with("Attack_") && c.len() == 9), "{all:?}");
        assert_eq!(all.iter().filter(|c| c.ends_with('M')).count(), 3, "{all:?}");
        for k in kinds {
            let c: String = clip(k);
            assert!(c.ends_with('M'), "kind {k} plays {c}");
        }
    }
}
