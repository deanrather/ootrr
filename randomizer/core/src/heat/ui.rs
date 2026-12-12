use std::collections::HashSet;

use crate::ainb::build::Spec;
use crate::ainb::{audit, root, set_root, Ainb};
use crate::ap::saved::{hash as flag_hash, RESET_NEW_GAME, ROW_BYTES, SAVED};
use crate::bfevfl::flow::NONE;
use crate::bfevfl::{Actor, Bf, Case, Cont, Event, Flow, Kind, Val};
use crate::byml::{Byml, Node};
use crate::chest_slot::LIST as GAME_DATA_LIST;
use crate::difficulty::hook::{both, flag, switch};
use crate::dungeon_credit::{action_slot, query_slot, sound, talk};
use crate::error::{Error as E, Res};
use crate::heat::score::{ScoreKind, ScoreLine, ScoreSummary};
use crate::heat::state::{HUD_OFF_BOOL, HUD_TRANS_BOOL, PURE_BOOL, START_INT, TOTAL_INT};
use crate::hints::languages;
use crate::key_log::{grow_menu, MENU_FILE, MENU_PACK, TABLE as CHALLENGE_TABLE};
use crate::msbt::{self, Msbt, Sec};
use crate::now_playing::{PACKS, SCHEDULER, TABLE as LOC_TABLE, TEXT as LOC_TEXT};
use crate::qol::{edit_zs, Have};
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::sarc::{self, Entry};
use crate::staging::{grow_out, Out};
use crate::triforce::{DONE as TRIFORCE_DONE, ENDING_FLOW as VICTORY_FLOW};

pub const ENTRY_WAIT: f32 = 180.0;
pub const LOC_PREFIX: &str = "Work/Location/";
pub const LOC_SUFFIX: &str = ".game__location__Location.gyml";
pub const CHALLENGE_PREFIX: &str = "Work/Challenge/";
pub const CHALLENGE_SUFFIX: &str = ".game__challenge__Challenge.gyml";
pub const CHALLENGE_CATEGORY: i32 = 1_200_733_368;
pub const PANEL_LINES: usize = 5;
pub const ENDING_EVENT: &str = "Event47";
pub const ENDING_DEMO: &str = "Dm_Ending_0000";
pub const VICTORY_MSG_FILE: &str = "EventFlowMsg/Dm_SY_Get.msbt";
pub const VICTORY_MSG_PREFIX: &str = "EventFlowMsg/Dm_SY_Get";
const CHALLENGE_TEMPLATE: &str = "ChallengeMsg/Info_Get_StoneOfForest.msbt";
const CHALLENGE_STEPS: [&str; 5] = ["NotReady", "Ready", "Step01", "Lowered", "Complete"];

const S32_K: usize = 0;
const BOOL_K: usize = 1;
const F32_K: usize = 2;
const STR_K: usize = 3;
const SEQUENTIAL: u16 = 2;
const QUERY_ROLE: u8 = 1;
const BB_TYPES: usize = 7;
const BB_S32: usize = 1;
const BB_BOOL: usize = 4;
const BB_HEAD: usize = BB_TYPES * 8;
const BB_SIZES: [usize; BB_TYPES] = [4, 4, 4, 4, 4, 12, 0];
const BB_PLAIN: u32 = 0x0080_0000;
const LOCAL_BB: i32 = 0;

const GET_BOOL: &str = "QueryGetNonStructGameDataBool";
const GET_INT: &str = "QueryGetNonStructGameDataInt";
const BB_GET_S32: &str = "QueryBlackboardGetS32";
const BB_GET_BOOL: &str = "QueryBlackboardGetBoolNoError";
const BB_SET_S32: &str = "ExecuteBlackboardSetS32";
const BB_SET_BOOL: &str = "ExecuteBlackboardSetBool";
const NEQ_S32: &str = "QueryMathNotEqualS32";
const PICK_S32: &str = "QuerySelectS32ByBool";
const OR_BOOL: &str = "QueryLogicalDisjunction";
const OPEN_LOC: &str = "OneShotRequestOpenLocationUI";
const WAIT_CNT: &str = "ExecuteGenericCounterByPlug";
const IDLE: &str = "ExecuteGenericDummyAction";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flags<'a> {
    pub total: &'a str,
    pub start: &'a str,
    pub pure: &'a str,
    pub hud_off: &'a str,
    pub hud_trans: &'a str,
}

impl Flags<'static> {
    pub fn heat() -> Self {
        Self {
            total: TOTAL_INT,
            start: START_INT,
            pure: PURE_BOOL,
            hud_off: HUD_OFF_BOOL,
            hud_trans: HUD_TRANS_BOOL,
        }
    }
}

impl Default for Flags<'static> {
    fn default() -> Self {
        Self::heat()
    }
}

pub fn kind_stem(kind: ScoreKind) -> &'static str {
    match kind {
        ScoreKind::Heat => "Heat",
        ScoreKind::Entropy => "Entropy",
    }
}

pub fn location_keys(kind: ScoreKind) -> (&'static str, &'static str) {
    match kind {
        ScoreKind::Heat => ("OOTRR_Heat_Pure", "OOTRR_Heat_Lowered"),
        ScoreKind::Entropy => ("OOTRR_Entropy_Pure", "OOTRR_Entropy_Lowered"),
    }
}

pub fn number_tag(flag_name: &str) -> Res<String> {
    let n: u16 = u16::try_from(flag_name.len()).map_err(|_| E::Format("heat ui: flag name is too long for number tag"))?;
    let mut b: Vec<u8> = Vec::with_capacity(flag_name.len() + 5);
    b.extend_from_slice(&n.to_le_bytes());
    b.extend_from_slice(flag_name.as_bytes());
    b.extend_from_slice(&[0xff, 0xff, 0x00]);
    let hex: String = b.iter().map(|v| format!("{v:02x}")).collect();
    Ok(format!("{{2.1:{hex}}}"))
}

pub fn location_texts(summary: &ScoreSummary, flags: &Flags) -> Res<(String, String)> {
    let tot: String = number_tag(flags.total)?;
    let start: String = number_tag(flags.start)?;
    let pure: String = format!("{}: {tot} PURE", summary.tag);
    let lowered: String = format!("{}: {tot}/{start} LOWERED", summary.tag);
    Ok((pure, lowered))
}

fn row_id(n: &Node) -> Option<&str> {
    n.get("__RowId")?.as_str()
}

pub fn edit_location_table(raw: &[u8], kind: ScoreKind) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let rows: &mut Vec<Node> = y.root.as_arr_mut().ok_or(E::Format("heat ui: Location table is not a list"))?;
    let (pure_key, lowered_key): (&str, &str) = location_keys(kind);
    for key in [pure_key, lowered_key] {
        let id: String = format!("{LOC_PREFIX}{key}{LOC_SUFFIX}");
        if !rows.iter().any(|r| row_id(r) == Some(id.as_str())) {
            rows.push(Node::Map(vec![("__RowId".to_string(), Node::Str(id))]));
        }
    }
    rows.sort_by(|a, b| row_id(a).unwrap_or("").cmp(row_id(b).unwrap_or("")));
    y.write()
}

pub fn edit_location_texts(raw: &[u8], summary: &ScoreSummary, flags: &Flags) -> Res<Vec<u8>> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    let e: &mut Entry = es
        .iter_mut()
        .find(|e| e.name == LOC_TEXT)
        .ok_or_else(|| E::Msg(format!("heat ui: {LOC_TEXT} missing from language archive")))?;
    let (pure_key, lowered_key): (&str, &str) = location_keys(summary.kind);
    let (pure_text, lowered_text): (String, String) = location_texts(summary, flags)?;
    let mut m: Msbt = msbt::parse(&e.data)?;
    m.put_markup(pure_key, &pure_text)?;
    m.put_markup(lowered_key, &lowered_text)?;
    e.data = m.write()?;
    sarc::write(&es)
}

fn u16_at(b: &[u8], at: usize) -> Res<u16> {
    let x: [u8; 2] = b.get(at..at + 2).ok_or(E::Format("heat ui: blackboard header truncated"))?.try_into().map_err(|_| E::Format("heat ui: blackboard slice failed"))?;
    Ok(u16::from_le_bytes(x))
}

fn u32_at(b: &[u8], at: usize) -> Res<u32> {
    let x: [u8; 4] = b.get(at..at + 4).ok_or(E::Format("heat ui: blackboard row truncated"))?.try_into().map_err(|_| E::Format("heat ui: blackboard row slice failed"))?;
    Ok(u32::from_le_bytes(x))
}

fn append_bb(a: &mut Ainb, add: &[(usize, &str, [u8; 4])]) -> Res<()> {
    if a.bb.is_empty() {
        a.bb = vec![0u8; BB_HEAD];
    }
    if a.bb.len() < BB_HEAD {
        return Err(E::Format("heat ui: ainb blackboard smaller than header"));
    }
    let old: Vec<u8> = a.bb.clone();
    let mut old_total: usize = 0;
    for t in 0..BB_TYPES {
        old_total += u16_at(&old, t * 8)? as usize;
    }
    let vals_base: usize = BB_HEAD + old_total * 8;
    if old.len() < vals_base {
        return Err(E::Format("heat ui: ainb blackboard rows truncated"));
    }
    let notes: u32 = a.pool.add("");
    let mut head: Vec<u8> = Vec::with_capacity(BB_HEAD);
    let mut rows: Vec<u8> = Vec::new();
    let mut vals: Vec<u8> = Vec::new();
    let mut idx: u16 = 0;
    for t in 0..BB_TYPES {
        let oc: usize = u16_at(&old, t * 8)? as usize;
        let oi: usize = u16_at(&old, t * 8 + 2)? as usize;
        let ov: usize = u16_at(&old, t * 8 + 4)? as usize;
        let mine: Vec<(&str, [u8; 4])> = add.iter().filter(|x| x.0 == t).map(|x| (x.1, x.2)).collect();
        let cnt: usize = oc + mine.len();
        let (start_idx, start_val): (u16, u16) = if cnt == 0 && idx == 0 { (0, 0) } else { (idx, vals.len() as u16) };
        head.extend_from_slice(&(cnt as u16).to_le_bytes());
        head.extend_from_slice(&start_idx.to_le_bytes());
        head.extend_from_slice(&start_val.to_le_bytes());
        head.extend_from_slice(&0u16.to_le_bytes());
        if oc > 0 {
            let r_lo: usize = BB_HEAD + oi * 8;
            let r_hi: usize = r_lo + oc * 8;
            let v_lo: usize = vals_base + ov;
            let v_hi: usize = v_lo + oc * BB_SIZES[t];
            rows.extend_from_slice(old.get(r_lo..r_hi).ok_or(E::Format("heat ui: existing blackboard rows out of bounds"))?);
            vals.extend_from_slice(old.get(v_lo..v_hi).ok_or(E::Format("heat ui: existing blackboard values out of bounds"))?);
            idx += oc as u16;
        }
        for (k, v) in mine {
            if !k.is_empty() && BB_SIZES[t] != 4 {
                return Err(E::Format("heat ui: unsupported blackboard key type"));
            }
            for i in 0..oc {
                let off: u32 = u32_at(&old, BB_HEAD + (oi + i) * 8)? & !BB_PLAIN;
                if a.pool.get(off) == Some(k) {
                    return Err(E::Msg(format!("heat ui: duplicate blackboard key {k}")));
                }
            }
            rows.extend_from_slice(&(a.pool.add(k) | BB_PLAIN).to_le_bytes());
            rows.extend_from_slice(&notes.to_le_bytes());
            vals.extend_from_slice(&v);
            idx += 1;
        }
    }
    a.bb = [head, rows, vals].concat();
    Ok(())
}

fn s32b(v: i32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

fn str_id(a: &mut Ainb, s: &str) -> Vec<u8> {
    a.pool.add(s).to_le_bytes().to_vec()
}

fn seq(a: &mut Ainb, seed: &str, kids: &[usize]) -> Res<usize> {
    let mut s: Spec = Spec::composite(SEQUENTIAL, seed)
        .prop(S32_K, "BusyPolicy", s32b(0))
        .prop(S32_K, "NumLoop", s32b(0))
        .prop(S32_K, "PlayPolicy", s32b(0))
        .prop(S32_K, "ResultPolicy", s32b(0))
        .prop(BOOL_K, "IsDelayJudge", flag(false))
        .prop(BOOL_K, "IsLoop", flag(false))
        .prop(BOOL_K, "IsUpdateNextInFrame", flag(true));
    for k in kids {
        s = s.kid(*k, "");
    }
    a.add_node(&s)
}

fn gd_bool(a: &mut Ainb, seed: &str, name: &str) -> Res<usize> {
    let nm: Vec<u8> = str_id(a, name);
    let mut s: Spec = Spec::node(GET_BOOL, seed)
        .prop(BOOL_K, "DispError", flag(true))
        .prop(BOOL_K, "OutputOnlyOnEnter", flag(false))
        .constant(S32_K, "GameDataIndex", s32b(-1))
        .idle(BOOL_K, "IsDirect", flag(false))
        .constant(STR_K, "GameDataFullName", nm)
        .out(BOOL_K, "Value");
    s.role = QUERY_ROLE;
    a.add_node(&s)
}

fn gd_int(a: &mut Ainb, seed: &str, name: &str) -> Res<usize> {
    let nm: Vec<u8> = str_id(a, name);
    let mut s: Spec = Spec::node(GET_INT, seed)
        .prop(BOOL_K, "DispError", flag(true))
        .prop(BOOL_K, "OutputOnlyOnEnter", flag(false))
        .constant(S32_K, "GameDataIndex", s32b(-1))
        .idle(BOOL_K, "IsDirect", flag(false))
        .constant(STR_K, "GameDataFullName", nm)
        .out(S32_K, "Value");
    s.role = QUERY_ROLE;
    a.add_node(&s)
}

fn bb_get_s32(a: &mut Ainb, seed: &str, key: &str) -> Res<usize> {
    let nm: Vec<u8> = str_id(a, key);
    let s: Spec = Spec::query(BB_GET_S32, seed)
        .prop(S32_K, "BlackboardType", s32b(LOCAL_BB))
        .prop(STR_K, "BlackboardKey", nm)
        .out(S32_K, "S32");
    a.add_node(&s)
}

fn bb_get_bool(a: &mut Ainb, seed: &str, key: &str) -> Res<usize> {
    let nm: Vec<u8> = str_id(a, key);
    let s: Spec = Spec::query(BB_GET_BOOL, seed)
        .prop(S32_K, "BlackboardType", s32b(LOCAL_BB))
        .prop(STR_K, "BlackboardKey", nm)
        .out(BOOL_K, "Bool");
    a.add_node(&s)
}

fn bb_set_s32(a: &mut Ainb, seed: &str, key: &str, src: usize, once: bool) -> Res<usize> {
    let nm: Vec<u8> = str_id(a, key);
    let s: Spec = Spec::node(BB_SET_S32, seed)
        .prop(S32_K, "BlackboardType", s32b(LOCAL_BB))
        .prop(BOOL_K, "ExecuteOnce", flag(once))
        .prop(BOOL_K, "IsIgnoreNotExistsError", flag(false))
        .prop(STR_K, "BlackboardKey", nm)
        .linked(S32_K, "S32", src, 0);
    a.add_node(&s)
}

fn bb_set_bool(a: &mut Ainb, seed: &str, key: &str, src: usize, once: bool) -> Res<usize> {
    let nm: Vec<u8> = str_id(a, key);
    let s: Spec = Spec::node(BB_SET_BOOL, seed)
        .prop(S32_K, "BlackboardType", s32b(LOCAL_BB))
        .prop(BOOL_K, "ExecuteOnce", flag(once))
        .prop(BOOL_K, "IsIgnoreNotExistsError", flag(false))
        .prop(STR_K, "BlackboardKey", nm)
        .linked(BOOL_K, "Bool", src, 0);
    a.add_node(&s)
}

fn open_card(a: &mut Ainb, seed: &str, loc: &str) -> Res<usize> {
    let nm: Vec<u8> = str_id(a, loc);
    let s: Spec = Spec::node(OPEN_LOC, seed)
        .prop(BOOL_K, "ExecuteEveryFrame", flag(false))
        .constant(BOOL_K, "IsNeedOpenUI", flag(true))
        .constant(BOOL_K, "IsRequestedByArea", flag(false))
        .constant(BOOL_K, "IsSmallSize", flag(true))
        .constant(STR_K, "LocationName", nm);
    a.add_node(&s)
}

fn open_pure_or_lowered(a: &mut Ainb, seed: &str, q_pure: usize, pure_loc: &str, lowered_loc: &str) -> Res<usize> {
    let yes: usize = open_card(a, &format!("{seed} pure"), pure_loc)?;
    let no: usize = open_card(a, &format!("{seed} lowered"), lowered_loc)?;
    a.add_node(&switch(&format!("{seed} pick"), q_pure, yes, no))
}

fn has_open_loc(a: &Ainb, loc: &str) -> bool {
    a.find_els(OPEN_LOC).into_iter().any(|i| {
        a.find_in(i, STR_K, "LocationName")
            .and_then(|g| a.input(STR_K, g))
            .and_then(|x| {
                let b: [u8; 4] = x.val.as_slice().try_into().ok()?;
                a.pool.get(u32::from_le_bytes(b))
            })
            == Some(loc)
    })
}

pub fn graft_scheduler(raw: &[u8], kind: ScoreKind, flags: &Flags) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let (pure_loc, lowered_loc): (&str, &str) = location_keys(kind);
    if has_open_loc(&a, pure_loc) || has_open_loc(&a, lowered_loc) {
        return Err(E::Format("heat ui: player scheduler already has heat readout"));
    }
    let old_root: usize = root(&a).ok_or(E::Format("heat ui: player scheduler has no root"))?;
    let stem: &str = kind_stem(kind);
    let prev_total_key: String = format!("Ootrr{stem}PrevTotal");
    let prev_pure_key: String = format!("Ootrr{stem}PrevPure");
    append_bb(&mut a, &[(BB_S32, prev_total_key.as_str(), [0; 4]), (BB_BOOL, prev_pure_key.as_str(), [0; 4])])?;
    let sfx = |k: &str| -> String { format!("ootrr ui {stem} {k}") };

    let q_off: usize = gd_bool(&mut a, &sfx("hud off"), flags.hud_off)?;
    let q_trans: usize = gd_bool(&mut a, &sfx("hud trans"), flags.hud_trans)?;
    let q_pure_entry: usize = gd_bool(&mut a, &sfx("pure entry"), flags.pure)?;
    let wait: usize = a.add_node(
        &Spec::node(WAIT_CNT, &sfx("wait"))
            .prop(S32_K, "ResultBeforeFinish", s32b(0))
            .prop(S32_K, "ResultOnFinish", s32b(2))
            .constant(F32_K, "BaseFrameTime", ENTRY_WAIT.to_le_bytes().to_vec())
            .idle(F32_K, "RandomTimeMax", 0f32.to_le_bytes().to_vec())
            .out(F32_K, "ElapsedFrameTime")
            .out(F32_K, "PercentComplete")
            .out(F32_K, "RemainingFrameTime"),
    )?;
    let show_entry: usize = open_pure_or_lowered(&mut a, &sfx("entry card"), q_pure_entry, pure_loc, lowered_loc)?;
    let idle_entry: usize = a.add_node(&Spec::node(IDLE, &sfx("idle entry")))?;
    let entry_seq: usize = seq(&mut a, &sfx("entry seq"), &[wait, show_entry, idle_entry])?;
    let idle_no_trans: usize = a.add_node(&Spec::node(IDLE, &sfx("idle no trans")))?;
    let entry_gate: usize = a.add_node(&switch(&sfx("entry gate"), q_trans, entry_seq, idle_no_trans))?;

    let q_tot_init: usize = gd_int(&mut a, &sfx("tot init"), flags.total)?;
    let q_pure_init: usize = gd_bool(&mut a, &sfx("pure init"), flags.pure)?;
    let set_tot_init: usize = bb_set_s32(&mut a, &sfx("set tot init"), &prev_total_key, q_tot_init, true)?;
    let set_pure_init: usize = bb_set_bool(&mut a, &sfx("set pure init"), &prev_pure_key, q_pure_init, true)?;
    let init_both: usize = a.add_node(&both(&sfx("init both"), set_tot_init, set_pure_init))?;

    let q_tot_now: usize = gd_int(&mut a, &sfx("tot now"), flags.total)?;
    let q_tot_prev: usize = bb_get_s32(&mut a, &sfx("tot prev"), &prev_total_key)?;
    let q_tot_diff: usize = a.add_node(
        &Spec::query(NEQ_S32, &sfx("tot diff"))
            .linked(S32_K, "S32", q_tot_now, 0)
            .linked(S32_K, "S32Base", q_tot_prev, 0)
            .out(BOOL_K, "Bool"),
    )?;
    let q_pure_now: usize = gd_bool(&mut a, &sfx("pure now"), flags.pure)?;
    let q_pure_prev: usize = bb_get_bool(&mut a, &sfx("pure prev"), &prev_pure_key)?;
    let q_pure_i: usize = a.add_node(
        &Spec::query(PICK_S32, &sfx("pure int"))
            .constant(S32_K, "FalseValue", s32b(0))
            .constant(S32_K, "TrueValue", s32b(1))
            .linked(BOOL_K, "Bool", q_pure_now, 0)
            .out(S32_K, "S32"),
    )?;
    let q_pure_prev_i: usize = a.add_node(
        &Spec::query(PICK_S32, &sfx("pure prev int"))
            .constant(S32_K, "FalseValue", s32b(0))
            .constant(S32_K, "TrueValue", s32b(1))
            .linked(BOOL_K, "Bool", q_pure_prev, 0)
            .out(S32_K, "S32"),
    )?;
    let q_pure_diff: usize = a.add_node(
        &Spec::query(NEQ_S32, &sfx("pure diff"))
            .linked(S32_K, "S32", q_pure_i, 0)
            .linked(S32_K, "S32Base", q_pure_prev_i, 0)
            .out(BOOL_K, "Bool"),
    )?;
    let q_changed: usize = a.add_node(
        &Spec::query(OR_BOOL, &sfx("changed"))
            .linked(BOOL_K, "ValueA", q_tot_diff, 0)
            .linked(BOOL_K, "ValueB", q_pure_diff, 0)
            .out(BOOL_K, "Result"),
    )?;
    let set_tot_upd: usize = bb_set_s32(&mut a, &sfx("set tot upd"), &prev_total_key, q_tot_now, false)?;
    let set_pure_upd: usize = bb_set_bool(&mut a, &sfx("set pure upd"), &prev_pure_key, q_pure_now, false)?;
    let upd_both: usize = a.add_node(&both(&sfx("upd both"), set_tot_upd, set_pure_upd))?;
    let show_upd: usize = open_pure_or_lowered(&mut a, &sfx("upd card"), q_pure_now, pure_loc, lowered_loc)?;
    let fire_upd: usize = a.add_node(&both(&sfx("fire upd"), upd_both, show_upd))?;
    let idle_watch: usize = a.add_node(&Spec::node(IDLE, &sfx("idle watch")))?;
    let watch_gate: usize = a.add_node(&switch(&sfx("watch gate"), q_changed, fire_upd, idle_watch))?;
    let watch_seq: usize = seq(&mut a, &sfx("watch seq"), &[init_both, watch_gate])?;

    let active: usize = a.add_node(&both(&sfx("active"), entry_gate, watch_seq))?;
    let idle_off: usize = a.add_node(&Spec::node(IDLE, &sfx("idle off")))?;
    let hud_gate: usize = a.add_node(&switch(&sfx("off gate"), q_off, idle_off, active))?;
    let new_root: usize = a.add_node(&both(&sfx("root"), old_root, hud_gate))?;
    set_root(&mut a, new_root)?;

    let bad: Vec<String> = audit(&a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("heat ui: scheduler audit failed: {}", bad.join("; "))));
    }
    let out: Vec<u8> = a.write()?;
    let back: Ainb = Ainb::parse(&out)?;
    if back.write()? != out || back.bb != a.bb {
        return Err(E::Format("heat ui: edited scheduler does not round-trip"));
    }
    Ok(out)
}

fn edit_pack_scheduler(raw: &[u8], kind: ScoreKind, flags: &Flags) -> Res<Vec<u8>> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    let e: &mut Entry = es
        .iter_mut()
        .find(|e| e.name == SCHEDULER)
        .ok_or_else(|| E::Msg(format!("heat ui: {SCHEDULER} missing from player pack")))?;
    e.data = graft_scheduler(&e.data, kind, flags)?;
    sarc::write(&es)
}

pub fn stage_location(rf: &mut Romfs, t: &mut Rst, outs: &mut Vec<Out>, have: Have, summary: &ScoreSummary, flags: &Flags) -> Res<()> {
    let table_out: Out = edit_zs(rf, have, LOC_TABLE, |raw| edit_location_table(raw, summary.kind))?;
    grow_out(rf, t, &table_out)?;
    outs.push(table_out);

    let langs: Vec<String> = languages(rf)?;
    for lang in &langs {
        let o: Out = edit_zs(rf, have, lang, |raw| edit_location_texts(raw, summary, flags))?;
        grow_out(rf, t, &o)?;
        outs.push(o);
    }

    let mut grafted: Option<Vec<u8>> = None;
    for pack in PACKS {
        let o: Out = edit_zs(rf, have, pack, |raw| edit_pack_scheduler(raw, summary.kind, flags))?;
        let sched_bytes: Vec<u8> = sarc::parse(&rf.zs.decompress(&o.z)?)?
            .into_iter()
            .find(|e| e.name == SCHEDULER)
            .ok_or(E::Format("heat ui: grafted pack lost scheduler"))?
            .data;
        if let Some(prev) = &grafted {
            if prev != &sched_bytes {
                return Err(E::Msg(format!("heat ui: {pack} scheduler diverged from sibling player pack")));
            }
        } else {
            grafted = Some(sched_bytes);
        }
        grow_out(rf, t, &o)?;
        outs.push(o);
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChallengePage {
    pub id: String,
    pub is_single: bool,
    pub is_child: bool,
    pub title: String,
    pub step_pure: String,
    pub step_lowered: String,
    pub step_complete: String,
    pub next_action: String,
    pub checklist: Vec<(String, String)>,
}

pub fn challenge_id(kind: ScoreKind) -> &'static str {
    match kind {
        ScoreKind::Heat => "OOTRR_Heat",
        ScoreKind::Entropy => "OOTRR_Entropy",
    }
}

pub fn challenge_row_id(id: &str) -> String {
    format!("{CHALLENGE_PREFIX}{id}{CHALLENGE_SUFFIX}")
}

pub fn challenge_flag(id: &str) -> String {
    format!("Step_{id}")
}

pub fn challenge_text_file(id: &str) -> String {
    format!("ChallengeMsg/Info_{id}.msbt")
}

pub fn challenge_pages(summary: &ScoreSummary) -> Vec<ChallengePage> {
    let parent_id: &str = challenge_id(summary.kind);
    let stem: &str = kind_stem(summary.kind);
    let mods: Vec<&ScoreLine> = summary.lines.iter().filter(|l| l.runtime_flag.is_some()).collect();
    let line_list: String = summary
        .lines
        .iter()
        .filter(|l| l.points != 0)
        .map(|l| format!("+{} {}", l.points, l.label))
        .collect::<Vec<String>>()
        .join(", ");
    let step_pure: String = if line_list.is_empty() {
        format!("{} {} PURE (Base {}, Mods +{})\nSeed: {}", summary.tag, summary.total(), summary.base_points, summary.runtime_points, summary.seed_hash)
    } else {
        format!("{} {} PURE (Base {}, Mods +{})\nSeed: {}\n{}", summary.tag, summary.total(), summary.base_points, summary.runtime_points, summary.seed_hash, line_list)
    };
    let step_lowered: String = format!("{} LOWERED (Base {}, Started {} Pure)\nSeed: {}", summary.tag, summary.base_points, summary.total(), summary.seed_hash);
    let step_complete: String = format!("{} {}  Seed: {}", summary.tag, summary.total(), summary.seed_hash);
    let to_pairs = |chunk: &[&ScoreLine]| -> Vec<(String, String)> {
        chunk
            .iter()
            .filter_map(|l| l.runtime_flag.map(|f| (f.to_string(), format!("+{} {}", l.points, l.label))))
            .collect()
    };
    if mods.len() <= PANEL_LINES {
        return vec![ChallengePage {
            id: parent_id.to_string(),
            is_single: true,
            is_child: false,
            title: format!("{stem} Score"),
            step_pure,
            step_lowered,
            step_complete,
            next_action: "Active runtime modifiers:".to_string(),
            checklist: to_pairs(&mods),
        }];
    }
    let chunks: Vec<&[&ScoreLine]> = mods.chunks(PANEL_LINES).collect();
    let total_pages: usize = chunks.len();
    let mut pages: Vec<ChallengePage> = vec![ChallengePage {
        id: parent_id.to_string(),
        is_single: false,
        is_child: false,
        title: format!("{stem} Score"),
        step_pure,
        step_lowered,
        step_complete,
        next_action: String::new(),
        checklist: Vec::new(),
    }];
    for (idx, chunk) in chunks.into_iter().enumerate() {
        let cid: String = format!("{parent_id}_{}", idx + 1);
        pages.push(ChallengePage {
            id: cid,
            is_single: false,
            is_child: true,
            title: format!("{stem} Modifiers {}/{}", idx + 1, total_pages),
            step_pure: format!("{stem} runtime modifiers ({}/{}).\nSeed: {}", idx + 1, total_pages, summary.seed_hash),
            step_lowered: format!("{stem} runtime modifiers ({}/{}).\nSeed: {}", idx + 1, total_pages, summary.seed_hash),
            step_complete: format!("{stem} runtime modifiers ({}/{}).", idx + 1, total_pages),
            next_action: "Active runtime modifiers:".to_string(),
            checklist: to_pairs(chunk),
        });
    }
    pages
}

fn challenge_step_node(name: &str) -> Node {
    Node::Map(vec![
        ("DestinationPoint".to_string(), Node::Arr(Vec::new())),
        ("ForceProgressGameData".to_string(), Node::Str(String::new())),
        ("IsBossBattle".to_string(), Node::Bool(false)),
        ("IsMiniGame".to_string(), Node::Bool(false)),
        ("IsNotChangeAdventureLog".to_string(), Node::Bool(true)),
        ("IsStopEggHatchTimer".to_string(), Node::Bool(false)),
        ("Name".to_string(), Node::Str(name.to_string())),
        ("Participants".to_string(), Node::Arr(Vec::new())),
        ("ReplaceGameSafetySetting".to_string(), Node::Str(String::new())),
        ("SheikahCameraTarget".to_string(), Node::Arr(Vec::new())),
    ])
}

pub fn edit_challenge_table(raw: &[u8], pages: &[ChallengePage]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let rows: &mut Vec<Node> = y.root.as_arr_mut().ok_or(E::Format("heat ui: Challenge table is not a list"))?;
    for page in pages {
        let id: String = challenge_row_id(&page.id);
        if !rows.iter().any(|r| row_id(r) == Some(id.as_str())) {
            let steps: Vec<Node> = ["Ready", "Step01", "Lowered", "Complete"].into_iter().map(challenge_step_node).collect();
            let row: Node = Node::Map(vec![
                ("Category".to_string(), Node::I32(CHALLENGE_CATEGORY)),
                ("IsCompleteTarget".to_string(), Node::Bool(false)),
                ("Steps".to_string(), Node::Arr(steps)),
                ("__RowId".to_string(), Node::Str(id)),
            ]);
            rows.push(row);
        }
    }
    rows.sort_by(|a, b| row_id(a).unwrap_or("").cmp(row_id(b).unwrap_or("")));
    y.write()
}

fn xy_map(x: f32, y: f32) -> Node {
    Node::Map(vec![("X".to_string(), Node::F32(x)), ("Y".to_string(), Node::F32(y))])
}

fn xyz_map(x: f32, y: f32, z: f32) -> Node {
    Node::Map(vec![("X".to_string(), Node::F32(x)), ("Y".to_string(), Node::F32(y)), ("Z".to_string(), Node::F32(z))])
}

fn menu_entry(page: &ChallengePage, slot_idx: usize) -> Node {
    let y_off: f32 = if page.is_child { -0.38 - 0.04 * slot_idx as f32 } else { -0.35 };
    let mut fields: Vec<(String, Node)> = vec![
        ("ActorPos".to_string(), xy_map(0.0, y_off)),
        ("CameraFovy".to_string(), Node::F32(24.0)),
        ("CameraPosOffset".to_string(), xyz_map(-0.275, 0.11, 0.0)),
        ("Category".to_string(), Node::I32(CHALLENGE_CATEGORY)),
        ("ChallengeShort".to_string(), Node::Str(page.id.clone())),
        ("FNumber".to_string(), Node::F32(0.0)),
        ("FocalDist".to_string(), Node::F32(2.0)),
    ];
    if page.is_child {
        fields.push(("IsChildChallenge".to_string(), Node::Bool(true)));
    }
    if page.is_single {
        fields.push(("IsSingleChallenge".to_string(), Node::Bool(true)));
    }
    if !page.checklist.is_empty() {
        fields.push(("NextActionContent".to_string(), Node::Arr(page.checklist.iter().map(|(f, _)| Node::Str(f.clone())).collect())));
        fields.push(("UseNextActionContentStep".to_string(), Node::Arr(vec![Node::Str("Step01".to_string()), Node::Str("Lowered".to_string())])));
    }
    fields.sort_by(|a, b| a.0.cmp(&b.0));
    Node::Map(fields)
}

fn edit_menu_table_bytes(raw: &[u8], pages: &[ChallengePage]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let arr: &mut Vec<Node> = y
        .root
        .get_mut("ChallengeMenuParamArray")
        .and_then(|n| n.as_arr_mut())
        .ok_or(E::Format("heat ui: ChallengeMenuTable has no ChallengeMenuParamArray"))?;
    for (idx, page) in pages.iter().enumerate() {
        if page.checklist.len() > PANEL_LINES {
            return Err(E::Msg(format!("heat ui: challenge {} exceeds {PANEL_LINES} checklist lines", page.id)));
        }
        let exists: bool = arr.iter().any(|n| n.get("ChallengeShort").and_then(|v| v.as_str()) == Some(page.id.as_str()));
        if !exists {
            arr.push(menu_entry(page, idx));
        }
    }
    y.write()
}

pub fn edit_challenge_menu(raw: &[u8], pages: &[ChallengePage]) -> Res<Vec<u8>> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    let e: &mut Entry = es
        .iter_mut()
        .find(|e| e.name == MENU_FILE)
        .ok_or_else(|| E::Msg(format!("heat ui: {MENU_FILE} missing from menu pack")))?;
    e.data = edit_menu_table_bytes(&e.data, pages)?;
    sarc::write(&es)
}

fn gdl_hash_of(r: &Node) -> Option<u64> {
    match r.get("Hash")? {
        Node::U32(h) => Some(*h as u64),
        Node::U64(h) => Some(*h),
        Node::I32(h) => Some(*h as u32 as u64),
        _ => None,
    }
}

fn grow_gdl_num(n: &mut Node, by: i64, what: &str) -> Res<()> {
    match n {
        Node::I32(v) => {
            *v = i32::try_from(*v as i64 + by).map_err(|_| E::Msg(format!("heat ui: {what} would overflow")))?;
            Ok(())
        }
        Node::U32(v) => {
            *v = u32::try_from(*v as i64 + by).map_err(|_| E::Msg(format!("heat ui: {what} would overflow")))?;
            Ok(())
        }
        _ => Err(E::Msg(format!("heat ui: {what} is not an integer"))),
    }
}

fn grow_gdl_meta(y: &mut Byml, by: i64) -> Res<()> {
    let m: &mut Node = y.root.get_mut("MetaData").ok_or(E::Format("heat ui: GameDataList has no MetaData"))?;
    for k in ["SaveDataSize", "SaveDataOffsetPos"] {
        let first: &mut Node = m
            .get_mut(k)
            .and_then(|a| a.as_arr_mut())
            .and_then(|a| a.first_mut())
            .ok_or_else(|| E::Msg(format!("heat ui: MetaData has no {k}")))?;
        grow_gdl_num(first, by, k)?;
    }
    for k in ["AllDataSaveSize", "AllDataSaveOffset"] {
        let n: &mut Node = m.get_mut(k).ok_or_else(|| E::Msg(format!("heat ui: MetaData has no {k}")))?;
        grow_gdl_num(n, by, k)?;
    }
    Ok(())
}

fn enum_row(flag_name: &str) -> Node {
    Node::Map(vec![
        ("DefaultValue".to_string(), Node::U32(flag_hash("Step01"))),
        ("Hash".to_string(), Node::U32(flag_hash(flag_name))),
        ("RawValues".to_string(), Node::Arr(CHALLENGE_STEPS.iter().map(|s| Node::Str((*s).to_string())).collect())),
        ("ResetTypeValue".to_string(), Node::I32(RESET_NEW_GAME)),
        ("SaveFileIndex".to_string(), Node::I32(SAVED)),
        ("Values".to_string(), Node::Arr(CHALLENGE_STEPS.iter().map(|s| Node::U32(flag_hash(s))).collect())),
    ])
}

pub fn edit_challenge_flags(raw: &[u8], pages: &[ChallengePage]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let mut seen: HashSet<u64> = HashSet::new();
    if let Some(Node::Map(m)) = y.root.get("Data") {
        for (k, v) in m {
            if k == "Bool64bitKey" {
                continue;
            }
            for r in v.as_arr().unwrap_or(&[]) {
                if let Some(h) = gdl_hash_of(r) {
                    seen.insert(h);
                }
            }
        }
    }
    let mut add: Vec<String> = Vec::new();
    for page in pages {
        let fl: String = challenge_flag(&page.id);
        let h: u64 = flag_hash(&fl) as u64;
        if seen.insert(h) {
            add.push(fl);
        }
    }
    if !add.is_empty() {
        let rows: &mut Vec<Node> = y
            .root
            .get_mut("Data")
            .and_then(|d| d.get_mut("Enum"))
            .and_then(|e| e.as_arr_mut())
            .ok_or(E::Format("heat ui: GameDataList has no Enum table"))?;
        for fl in &add {
            rows.push(enum_row(fl));
        }
        grow_gdl_meta(&mut y, ROW_BYTES * add.len() as i64)?;
    }
    y.write()
}

fn blank_msbt(tpl: &Msbt) -> Msbt {
    let secs: Vec<Sec> = tpl
        .secs
        .iter()
        .filter_map(|s| match s {
            Sec::Lbl(bs) => Some(Sec::Lbl(vec![Vec::new(); bs.len()])),
            Sec::Txt(_) => Some(Sec::Txt(Vec::new())),
            Sec::Other(_) => None,
        })
        .collect();
    Msbt {
        be: tpl.be,
        unk_a: tpl.unk_a,
        enc: tpl.enc,
        ver: tpl.ver,
        unk_b: tpl.unk_b,
        pad: tpl.pad,
        secs,
    }
}

fn build_challenge_msbt(tpl: &Msbt, page: &ChallengePage) -> Res<Vec<u8>> {
    let mut m: Msbt = blank_msbt(tpl);
    m.put_markup("Name", &page.title)?;
    m.put_markup("Step01", &page.step_pure)?;
    m.put_markup("Lowered", &page.step_lowered)?;
    m.put_markup("Complete", &page.step_complete)?;
    if !page.checklist.is_empty() {
        m.put_markup("Step01_NextAction", &page.next_action)?;
        m.put_markup("Lowered_NextAction", &page.next_action)?;
        for (idx, (_, label)) in page.checklist.iter().enumerate() {
            m.put_markup(&format!("Step01_NextActionContent_{idx:02}"), label)?;
            m.put_markup(&format!("Lowered_NextActionContent_{idx:02}"), label)?;
        }
    }
    m.write()
}

pub fn edit_challenge_texts(raw: &[u8], pages: &[ChallengePage]) -> Res<Vec<u8>> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    let tpl_raw: &[u8] = &es
        .iter()
        .find(|e| e.name == CHALLENGE_TEMPLATE)
        .ok_or_else(|| E::Msg(format!("heat ui: {CHALLENGE_TEMPLATE} missing from language archive")))?
        .data;
    let tpl: Msbt = msbt::parse(tpl_raw)?;
    for page in pages {
        let name: String = challenge_text_file(&page.id);
        let data: Vec<u8> = build_challenge_msbt(&tpl, page)?;
        if let Some(existing) = es.iter_mut().find(|e| e.name == name) {
            existing.data = data;
        } else {
            es.push(Entry { name, data });
        }
    }
    sarc::write(&es)
}

pub fn stage_challenge(rf: &mut Romfs, t: &mut Rst, outs: &mut Vec<Out>, have: Have, summary: &ScoreSummary) -> Res<()> {
    let pages: Vec<ChallengePage> = challenge_pages(summary);
    let table_out: Out = edit_zs(rf, have, CHALLENGE_TABLE, |raw| edit_challenge_table(raw, &pages))?;
    grow_out(rf, t, &table_out)?;
    outs.push(table_out);

    let gdl_out: Out = edit_zs(rf, have, GAME_DATA_LIST, |raw| edit_challenge_flags(raw, &pages))?;
    grow_out(rf, t, &gdl_out)?;
    outs.push(gdl_out);

    let menu_out: Out = edit_zs(rf, have, MENU_PACK, |raw| edit_challenge_menu(raw, &pages))?;
    grow_out(rf, t, &menu_out)?;
    let _: bool = grow_menu(rf, t, &menu_out, true)?;
    outs.push(menu_out);

    let langs: Vec<String> = languages(rf)?;
    for lang in &langs {
        let o: Out = edit_zs(rf, have, lang, |raw| edit_challenge_texts(raw, &pages))?;
        grow_out(rf, t, &o)?;
        outs.push(o);
    }
    if t.get(CHALLENGE_TEMPLATE).is_some() {
        for page in &pages {
            let nm: String = challenge_text_file(&page.id);
            let mut max_len: usize = 0;
            for o in outs.iter().rev().filter(|o| langs.iter().any(|l| l == &o.path)) {
                let raw: Vec<u8> = rf.zs.decompress(&o.z)?;
                let es: Vec<Entry> = sarc::parse(&raw)?;
                if let Some(e) = es.into_iter().find(|e| e.name == nm) {
                    max_len = max_len.max(e.data.len());
                }
            }
            if max_len > 0 {
                let n: u32 = u32::try_from(max_len + 0x400).map_err(|_| E::Format("heat ui: challenge text size overflow"))?;
                if t.get(&nm).is_none_or(|old| old < n) {
                    t.set_size(&nm, n)?;
                }
            }
        }
    }
    Ok(())
}

pub fn victory_labels(kind: ScoreKind) -> (&'static str, &'static str) {
    match kind {
        ScoreKind::Heat => ("OOTRR_Heat_VictoryPure", "OOTRR_Heat_VictoryLowered"),
        ScoreKind::Entropy => ("OOTRR_Entropy_VictoryPure", "OOTRR_Entropy_VictoryLowered"),
    }
}

pub fn victory_message_id(label: &str) -> String {
    format!("{VICTORY_MSG_PREFIX}:{label}")
}

pub fn victory_texts(summary: &ScoreSummary, flags: &Flags) -> Res<(String, String)> {
    let tot_tag: String = number_tag(flags.total)?;
    let start_tag: String = number_tag(flags.start)?;
    let sig: String = format!("{}/{}P", summary.seed_hash, summary.total());
    let pure: String = format!("{}: {tot_tag} PURE\n{sig}", summary.tag);
    let lowered: String = format!("{}: {tot_tag}/{start_tag} LOWERED\n{sig}", summary.tag);
    Ok((pure, lowered))
}

pub fn edit_victory_texts(raw: &[u8], summary: &ScoreSummary, flags: &Flags) -> Res<Vec<u8>> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    let e: &mut Entry = es
        .iter_mut()
        .find(|e| e.name == VICTORY_MSG_FILE)
        .ok_or_else(|| E::Msg(format!("heat ui: {VICTORY_MSG_FILE} missing from language archive")))?;
    let (pure_lbl, lowered_lbl): (&str, &str) = victory_labels(summary.kind);
    let (pure_txt, lowered_txt): (String, String) = victory_texts(summary, flags)?;
    let mut m: Msbt = msbt::parse(&e.data)?;
    m.put_markup(pure_lbl, &pure_txt)?;
    m.put_markup(lowered_lbl, &lowered_txt)?;
    e.data = m.write()?;
    sarc::write(&es)
}

fn flow_idx(n: usize) -> Res<u16> {
    u16::try_from(n).ok().filter(|&i| i != NONE).ok_or(E::Format("heat ui: too many events in flow"))
}

fn push_event(f: &mut Flow, kind: Kind) -> Res<u16> {
    let i: u16 = flow_idx(f.events.len())?;
    f.events.push(Event { name: format!("OOTRR_HeatEv{i}"), kind });
    Ok(i)
}

fn gd_bool_cont(name: &str) -> Cont {
    Cont {
        items: vec![
            ("GameDataName".to_string(), Val::Str(name.to_string())),
            ("Index".to_string(), Val::Int(-1)),
        ],
    }
}

fn has_victory_message(f: &Flow, pure_id: &str, lowered_id: &str) -> bool {
    f.events.iter().any(|e| match &e.kind {
        Kind::Action { params: Some(c), .. } => matches!(c.get("MessageId"), Some(Val::Str(s)) if s == pure_id || s == lowered_id),
        _ => false,
    })
}

fn redirect_targets(f: &mut Flow, old_ev: u16, new_ev: u16, limit: usize) {
    for i in 0..limit {
        match &mut f.events[i].kind {
            Kind::Action { next, .. } | Kind::Sub { next, .. } | Kind::Join { next } => {
                if *next == old_ev {
                    *next = new_ev;
                }
            }
            Kind::Switch { cases, .. } | Kind::SubSwitch { cases, .. } => {
                for c in cases {
                    if c.ev == old_ev {
                        c.ev = new_ev;
                    }
                }
            }
            Kind::Fork { join, forks } => {
                if *join == old_ev {
                    *join = new_ev;
                }
                for fk in forks {
                    if *fk == old_ev {
                        *fk = new_ev;
                    }
                }
            }
            Kind::Label { .. } => {}
        }
    }
    for e in &mut f.entries {
        if e.main == old_ev {
            e.main = new_ev;
        }
    }
}

fn insert_victory_switch(f: &mut Flow, next_ev: u16, pure_flag: &str, pure_id: &str, lowered_id: &str) -> Res<u16> {
    let (talk_actor, talk_act): (u16, u16) = action_slot(f, "SystemTextNPC", "EventTalk")?;
    let (gd_actor, gd_query): (u16, u16) = query_slot(f, "GameDataActor", "EventQueryIsGameDataBool")?;
    let pure_ev: u16 = push_event(f, Kind::Action { next: next_ev, actor: talk_actor, act: talk_act, params: Some(talk(pure_id.to_string())) })?;
    let lowered_ev: u16 = push_event(f, Kind::Action { next: next_ev, actor: talk_actor, act: talk_act, params: Some(talk(lowered_id.to_string())) })?;
    let cases: Vec<Case> = vec![Case { val: 0, ev: lowered_ev }, Case { val: 1, ev: pure_ev }];
    push_event(f, Kind::Switch { actor: gd_actor, query: gd_query, params: Some(gd_bool_cont(pure_flag)), cases })
}

fn is_ending_event(f: &Flow, e: &Event) -> bool {
    if e.name == ENDING_EVENT {
        return true;
    }
    let Kind::Action { actor, act, params: Some(c), .. } = &e.kind else {
        return false;
    };
    let Some(a) = f.actors.get(*actor as usize) else {
        return false;
    };
    a.name == "EventSystemActor" && a.actions.get(*act as usize).map(|s| s.as_str()) == Some("EventTransition") && c.get("EventName") == Some(&Val::Str(ENDING_DEMO.to_string()))
}

fn is_triforce_done_talk(f: &Flow, e: &Event) -> Option<u16> {
    let Kind::Action { next, actor, act, params: Some(c) } = &e.kind else {
        return None;
    };
    let a: &Actor = f.actors.get(*actor as usize)?;
    if a.actions.get(*act as usize).map(|s| s.as_str()) != Some("EventTalk") {
        return None;
    }
    let Some(Val::Str(msg)) = c.get("MessageId") else {
        return None;
    };
    msg.ends_with(&format!(":{TRIFORCE_DONE}")).then_some(*next)
}

pub fn patch_victory_flow_bytes(raw: &[u8], summary: &ScoreSummary, flags: &Flags) -> Res<Vec<u8>> {
    let mut b: Bf = Bf::parse(raw)?;
    let (pure_lbl, lowered_lbl): (&str, &str) = victory_labels(summary.kind);
    let pure_id: String = victory_message_id(pure_lbl);
    let lowered_id: String = victory_message_id(lowered_lbl);
    let mut patched: bool = false;
    for f in &mut b.flows {
        if has_victory_message(f, &pure_id, &lowered_id) {
            return Err(E::Msg(format!("heat ui: flow {} already has victory summary", f.name)));
        }
        let end_targets: Vec<usize> = f.events.iter().enumerate().filter(|(_, e)| is_ending_event(f, e)).map(|(i, _)| i).collect();
        if !end_targets.is_empty() {
            let limit: usize = f.events.len();
            for t_idx in end_targets {
                let sw: u16 = insert_victory_switch(f, t_idx as u16, flags.pure, &pure_id, &lowered_id)?;
                redirect_targets(f, t_idx as u16, sw, limit);
            }
            patched = true;
        } else {
            let done_talks: Vec<(usize, u16)> = f.events.iter().enumerate().filter_map(|(i, e)| is_triforce_done_talk(f, e).map(|n| (i, n))).collect();
            if !done_talks.is_empty() {
                for (done_idx, old_next) in done_talks {
                    let sw: u16 = insert_victory_switch(f, old_next, flags.pure, &pure_id, &lowered_id)?;
                    if let Kind::Action { next, .. } = &mut f.events[done_idx].kind {
                        *next = sw;
                    }
                }
                patched = true;
            }
        }
        let bad: Vec<String> = sound(f);
        if !bad.is_empty() {
            return Err(E::Msg(format!("heat ui: flow {} invalid after victory patch: {}", f.name, bad.join("; "))));
        }
    }
    if !patched {
        return Err(E::Format("heat ui: no ending event or Triforce DONE talk found in flow"));
    }
    let out: Vec<u8> = b.write()?;
    if Bf::parse(&out)? != b {
        return Err(E::Format("heat ui: victory flow does not round-trip"));
    }
    Ok(out)
}

pub fn stage_victory(rf: &mut Romfs, t: &mut Rst, outs: &mut Vec<Out>, have: Have, flows: &[&str], summary: &ScoreSummary, flags: &Flags) -> Res<()> {
    let langs: Vec<String> = languages(rf)?;
    for lang in &langs {
        let o: Out = edit_zs(rf, have, lang, |raw| edit_victory_texts(raw, summary, flags))?;
        grow_out(rf, t, &o)?;
        outs.push(o);
    }
    for flow_path in flows {
        let o: Out = edit_zs(rf, have, flow_path, |raw| patch_victory_flow_bytes(raw, summary, flags))?;
        grow_out(rf, t, &o)?;
        outs.push(o);
    }
    Ok(())
}

fn merge_outs(dst: &mut Vec<Out>, src: Vec<Out>) {
    for o in src {
        if let Some(prev) = dst.iter_mut().find(|p| p.path == o.path) {
            prev.z = o.z;
            prev.new = o.new;
        } else {
            dst.push(o);
        }
    }
}

pub fn stage(rf: &mut Romfs, t: &mut Rst, outs: &mut Vec<Out>, have: Have, summary: &ScoreSummary, flags: &Flags, extra_victory_flows: &[&str]) -> Res<()> {
    let mut s1: Vec<Out> = Vec::new();
    stage_location(rf, t, &mut s1, have, summary, flags)?;
    merge_outs(outs, s1);

    let mut s2: Vec<Out> = Vec::new();
    let h2 = |p: &str| -> Option<Vec<u8>> { outs.iter().rev().find(|o| o.path == p).map(|o| o.z.clone()).or_else(|| have(p)) };
    stage_challenge(rf, t, &mut s2, &h2, summary)?;
    merge_outs(outs, s2);

    let mut vflows: Vec<&str> = vec![VICTORY_FLOW];
    for &vf in extra_victory_flows {
        if !vflows.contains(&vf) {
            vflows.push(vf);
        }
    }
    let mut s3: Vec<Out> = Vec::new();
    let h3 = |p: &str| -> Option<Vec<u8>> { outs.iter().rev().find(|o| o.path == p).map(|o| o.z.clone()).or_else(|| have(p)) };
    stage_victory(rf, t, &mut s3, &h3, &vflows, summary, flags)?;
    merge_outs(outs, s3);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf as PB;

    fn real() -> Option<PB> {
        let p: PB = ootrr_game::test_romfs::path();
        if p.join("Pack/ZsDic.pack.zs").is_file() {
            Some(p)
        } else {
            eprintln!("skipped: no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            None
        }
    }

    fn no_have(_: &str) -> Option<Vec<u8>> {
        None
    }

    fn staged_have(outs: &[Out]) -> impl Fn(&str) -> Option<Vec<u8>> + '_ {
        move |p: &str| outs.iter().rev().find(|o| o.path == p).map(|o| o.z.clone())
    }

    fn sample_summary(kind: ScoreKind) -> ScoreSummary {
        ScoreSummary {
            kind,
            tag: kind.tag(),
            base_points: 10,
            runtime_points: 6,
            lines: Vec::new(),
            seed_hash: "DEAD".to_string(),
        }
    }

    fn full_summary(kind: ScoreKind) -> ScoreSummary {
        let lines: Vec<ScoreLine> = (0..8)
            .map(|i| ScoreLine {
                id: "m",
                label: "Mod Line",
                points: i + 1,
                runtime_flag: Some(crate::heat::calc::RUNTIME_MODS[i as usize].flag),
            })
            .collect();
        ScoreSummary {
            kind,
            tag: kind.tag(),
            base_points: 10,
            runtime_points: 36,
            lines,
            seed_hash: "BEEF".to_string(),
        }
    }

    #[test]
    fn number_tag_and_location_texts_format_heat_and_entropy() {
        let heat: ScoreSummary = sample_summary(ScoreKind::Heat);
        let (hp, hl): (String, String) = location_texts(&heat, &Flags::heat()).unwrap();
        let tot_tag: String = number_tag(TOTAL_INT).unwrap();
        let start_tag: String = number_tag(START_INT).unwrap();
        assert!(tot_tag.starts_with("{2.1:") && tot_tag.ends_with("ffff00}"));
        assert_eq!(hp, format!("HEAT: {tot_tag} PURE"));
        assert_eq!(hl, format!("HEAT: {tot_tag}/{start_tag} LOWERED"));

        let ent: ScoreSummary = sample_summary(ScoreKind::Entropy);
        let (ep, el): (String, String) = location_texts(&ent, &Flags::heat()).unwrap();
        assert_eq!(ep, format!("ENTROPY: {tot_tag} PURE"));
        assert_eq!(el, format!("ENTROPY: {tot_tag}/{start_tag} LOWERED"));
    }

    #[test]
    fn location_table_adds_two_sorted_rows_only_and_composes_with_now_playing() {
        let Some(p) = real() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&p).unwrap();
        let raw_table: Vec<u8> = rf.read_zs(LOC_TABLE).unwrap();
        let cards: Vec<crate::now_playing::Card> = crate::now_playing::cards(&[ootrr_cosmetics::cosmetic::Heard {
            event: "Title".to_string(),
            title: "Title Theme".to_string(),
        }]);
        let np_table: Vec<u8> = crate::now_playing::rows(&raw_table, &cards).unwrap();
        let both_table: Vec<u8> = edit_location_table(&np_table, ScoreKind::Heat).unwrap();
        let y: Byml = Byml::parse(&both_table).unwrap();
        let rows: &[Node] = y.root.as_arr().unwrap();
        let orig_n: usize = Byml::parse(&raw_table).unwrap().root.as_arr().unwrap().len();
        assert_eq!(rows.len(), orig_n + 3);
        let ids: Vec<&str> = rows.iter().map(|r| row_id(r).unwrap()).collect();
        assert!(ids.windows(2).all(|w| w[0] < w[1]), "Location rows must stay sorted");
        assert!(ids.contains(&"Work/Location/OOTRR_Heat_Pure.game__location__Location.gyml"));
        assert!(ids.contains(&"Work/Location/OOTRR_Heat_Lowered.game__location__Location.gyml"));
        assert!(ids.iter().any(|x| x.contains("OOTRR_Music_")));
        assert_eq!(edit_location_table(&both_table, ScoreKind::Heat).unwrap(), both_table);
    }

    #[test]
    fn real_romfs_location_stage_matches_across_packs_composes_with_now_playing_and_grows_rst() {
        let Some(p) = real() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&p).unwrap();
        let mut t: Rst = Rst::parse(&rf.read_zs(crate::rsizetable::TABLE_PATH).unwrap()).unwrap();
        let old_sched: u32 = t.get(SCHEDULER).unwrap();
        let old_loc: u32 = t.get(LOC_TABLE).unwrap();
        let old_packs: Vec<u32> = PACKS.iter().map(|k| t.get(k).unwrap()).collect();

        let cards: Vec<crate::now_playing::Card> = crate::now_playing::cards(&[ootrr_cosmetics::cosmetic::Heard {
            event: "Title".to_string(),
            title: "Title Theme".to_string(),
        }]);
        let mut outs: Vec<Out> = Vec::new();
        for pk in PACKS {
            let np: Out = edit_zs(&mut rf, &no_have, pk, |raw| {
                let mut es: Vec<Entry> = sarc::parse(raw)?;
                let e: &mut Entry = es.iter_mut().find(|x| x.name == SCHEDULER).unwrap();
                e.data = crate::now_playing::graft(&e.data, &cards).unwrap();
                sarc::write(&es)
            })
            .unwrap();
            outs.push(np);
        }

        let sum: ScoreSummary = sample_summary(ScoreKind::Heat);
        let langs: Vec<String> = languages(&rf).unwrap();
        let old_langs: Vec<u32> = langs.iter().filter_map(|l| t.get(l)).collect();
        assert_eq!(old_langs.len(), langs.len());
        let have = staged_have(&outs);
        let mut outs2: Vec<Out> = Vec::new();
        stage_location(&mut rf, &mut t, &mut outs2, &have, &sum, &Flags::heat()).unwrap();

        let scheds: Vec<Vec<u8>> = PACKS
            .iter()
            .map(|pk| {
                let o: &Out = outs2.iter().find(|x| x.path == *pk).unwrap();
                let raw: Vec<u8> = rf.zs.decompress(&o.z).unwrap();
                sarc::parse(&raw).unwrap().into_iter().find(|e| e.name == SCHEDULER).unwrap().data
            })
            .collect();
        let a0: Ainb = Ainb::parse(&scheds[0]).unwrap();
        assert!(!a0.find_els("QuerySoundIsActiveBgm").is_empty(), "now_playing preserved");
        assert!(has_open_loc(&a0, "OOTRR_Heat_Pure"));
        assert!(has_open_loc(&a0, "OOTRR_Heat_Lowered"));
        assert!(audit(&a0).is_empty());
        assert_eq!(scheds[0], scheds[1]);
        assert_eq!(scheds[1], scheds[2]);

        let base_only: Vec<u8> = graft_scheduler(&sarc::parse(&rf.read_zs(PACKS[1]).unwrap()).unwrap().into_iter().find(|e| e.name == SCHEDULER).unwrap().data, ScoreKind::Heat, &Flags::heat()).unwrap();
        assert!(has_open_loc(&Ainb::parse(&base_only).unwrap(), "OOTRR_Heat_Pure"));

        assert!(t.get(SCHEDULER).unwrap() > old_sched);
        assert!(t.get(LOC_TABLE).unwrap() > old_loc);
        for (pk, old) in PACKS.iter().zip(old_packs) {
            assert!(t.get(pk).unwrap() > old, "{pk} Rst must grow");
        }

        for (lang, old_l) in langs.iter().zip(old_langs) {
            assert!(t.get(lang).unwrap() >= old_l);
            let o: &Out = outs2.iter().find(|x| &x.path == lang).unwrap();
            let raw: Vec<u8> = rf.zs.decompress(&o.z).unwrap();
            let loc: Vec<u8> = sarc::parse(&raw).unwrap().into_iter().find(|e| e.name == LOC_TEXT).unwrap().data;
            let m: Msbt = msbt::parse(&loc).unwrap();
            let lbl_idx = |name: &str| -> u32 {
                m.secs
                    .iter()
                    .find_map(|s| match s {
                        Sec::Lbl(bs) => bs.iter().flatten().find(|l| l.name == name).map(|l| l.idx),
                        _ => None,
                    })
                    .unwrap()
            };
            let txt: &[Vec<u8>] = m
                .secs
                .iter()
                .find_map(|s| match s {
                    Sec::Txt(t) => Some(t.as_slice()),
                    _ => None,
                })
                .unwrap();
            let p_toks: Vec<crate::msbt::Tok> = m.decode(&txt[lbl_idx("OOTRR_Heat_Pure") as usize]).unwrap();
            let l_toks: Vec<crate::msbt::Tok> = m.decode(&txt[lbl_idx("OOTRR_Heat_Lowered") as usize]).unwrap();
            assert!(p_toks.iter().any(|t| matches!(t, crate::msbt::Tok::Code { grp: 2, kind: 1, .. })));
            assert_eq!(l_toks.iter().filter(|t| matches!(t, crate::msbt::Tok::Code { grp: 2, kind: 1, .. })).count(), 2);
        }
    }

    #[test]
    fn graft_composes_with_spawn_local_blackboard_keys_and_entropy() {
        let Some(p) = real() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&p).unwrap();
        let raw_pack: Vec<u8> = rf.read_zs(PACKS[0]).unwrap();
        let raw_sched: Vec<u8> = sarc::parse(&raw_pack).unwrap().into_iter().find(|e| e.name == SCHEDULER).unwrap().data;
        let spawned: Vec<u8> = crate::difficulty::spawn::patch_graph(&raw_sched).unwrap();
        let both: Vec<u8> = graft_scheduler(&spawned, ScoreKind::Entropy, &Flags::heat()).unwrap();
        let a: Ainb = Ainb::parse(&both).unwrap();
        assert!(audit(&a).is_empty());
        assert!(has_open_loc(&a, "OOTRR_Entropy_Pure"));
        assert!(has_open_loc(&a, "OOTRR_Entropy_Lowered"));
        assert!(!a.find_els("QueryControllerGetMask").is_empty());
    }

    #[test]
    fn challenge_pages_chunk_at_panel_limit_and_reuse_entropy() {
        let sum: ScoreSummary = full_summary(ScoreKind::Heat);
        let pages: Vec<ChallengePage> = challenge_pages(&sum);
        assert_eq!(pages.len(), 3);
        assert_eq!(pages[0].id, "OOTRR_Heat");
        assert!(!pages[0].is_single);
        assert!(!pages[0].is_child);
        assert_eq!(pages[1].id, "OOTRR_Heat_1");
        assert!(pages[1].is_child);
        assert_eq!(pages[1].checklist.len(), PANEL_LINES);
        assert_eq!(pages[2].id, "OOTRR_Heat_2");
        assert!(pages[2].is_child);
        assert_eq!(pages[2].checklist.len(), 3);

        let ent_few: ScoreSummary = ScoreSummary {
            kind: ScoreKind::Entropy,
            tag: "ENTROPY",
            base_points: 5,
            runtime_points: 2,
            lines: vec![ScoreLine {
                id: "e1",
                label: "Fast Clock",
                points: 2,
                runtime_flag: Some("Ootrr_Entropy_Mod_Clock"),
            }],
            seed_hash: "CAFE".to_string(),
        };
        let epages: Vec<ChallengePage> = challenge_pages(&ent_few);
        assert_eq!(epages.len(), 1);
        assert_eq!(epages[0].id, "OOTRR_Entropy");
        assert!(epages[0].is_single);
        assert_eq!(epages[0].checklist.len(), 1);
    }

    #[test]
    fn real_romfs_challenge_stage_builds_menu_table_gdl_texts_and_composes_with_key_log() {
        let Some(p) = real() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&p).unwrap();
        let mut t: Rst = Rst::parse(&rf.read_zs(crate::rsizetable::TABLE_PATH).unwrap()).unwrap();
        let old_ch: u32 = t.get(CHALLENGE_TABLE).unwrap();
        let old_menu: u32 = t.get(MENU_PACK).unwrap();
        let old_menu_inner: u32 = t.get(MENU_FILE).unwrap();
        let old_gdl: u32 = t.get(GAME_DATA_LIST).unwrap();

        let mut pre_outs: Vec<Out> = Vec::new();
        crate::key_log::stage_table(&mut rf, &mut pre_outs, &[], crate::boss_souls::Mode::Off, false, false, false).unwrap();
        crate::key_log::stage_menu(&mut rf, &mut pre_outs, &[], crate::boss_souls::Mode::Off, false, false, false).unwrap();

        let sum: ScoreSummary = full_summary(ScoreKind::Heat);
        let have = staged_have(&pre_outs);
        let mut outs: Vec<Out> = Vec::new();
        stage_challenge(&mut rf, &mut t, &mut outs, &have, &sum).unwrap();

        let ch_out: &Out = outs.iter().find(|o| o.path == CHALLENGE_TABLE).unwrap();
        let ch_y: Byml = Byml::parse(&rf.zs.decompress(&ch_out.z).unwrap()).unwrap();
        let ch_rows: &[Node] = ch_y.root.as_arr().unwrap();
        let ch_ids: Vec<&str> = ch_rows.iter().map(|r| row_id(r).unwrap()).collect();
        assert!(ch_ids.windows(2).all(|w| w[0] < w[1]), "Challenge rows must stay sorted");
        assert!(ch_ids.contains(&"Work/Challenge/OOTRR_Heat.game__challenge__Challenge.gyml"));
        assert!(ch_ids.contains(&"Work/Challenge/OOTRR_Heat_1.game__challenge__Challenge.gyml"));
        assert!(ch_ids.contains(&"Work/Challenge/OOTRR_Heat_2.game__challenge__Challenge.gyml"));
        assert!(ch_ids.iter().any(|x| x.contains("OOTRR_") && !x.contains("Heat")), "key_log rows preserved");
        for row in ch_rows.iter().filter(|r| row_id(r).unwrap().contains("OOTRR_Heat")) {
            let steps: &[Node] = row.get("Steps").unwrap().as_arr().unwrap();
            assert!(steps.iter().all(|s| s.get("IsNotChangeAdventureLog") == Some(&Node::Bool(true))));
        }

        let menu_out: &Out = outs.iter().find(|o| o.path == MENU_PACK).unwrap();
        let menu_es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&menu_out.z).unwrap()).unwrap();
        let menu_b: &[u8] = &menu_es.iter().find(|e| e.name == MENU_FILE).unwrap().data;
        let menu_y: Byml = Byml::parse(menu_b).unwrap();
        let menu_arr: &[Node] = menu_y.root.get("ChallengeMenuParamArray").unwrap().as_arr().unwrap();
        assert!(menu_arr.iter().any(|n| n.get("ChallengeShort") == Some(&Node::Str("OOTRR_Heat".to_string()))));
        assert!(menu_arr.iter().any(|n| n.get("ChallengeShort") == Some(&Node::Str("OOTRR_Heat_1".to_string()))));
        assert!(menu_arr.iter().any(|n| n.get("ChallengeShort") == Some(&Node::Str("OOTRR_Heat_2".to_string()))));
        assert!(menu_arr.iter().any(|n| n.get("ChallengeShort").and_then(|v| v.as_str()).is_some_and(|s| s.starts_with("OOTRR_") && !s.contains("Heat"))));

        let gdl_out: &Out = outs.iter().find(|o| o.path == GAME_DATA_LIST).unwrap();
        let gdl_y: Byml = Byml::parse(&rf.zs.decompress(&gdl_out.z).unwrap()).unwrap();
        let enums: &[Node] = gdl_y.root.get("Data").unwrap().get("Enum").unwrap().as_arr().unwrap();
        assert!(enums.iter().any(|r| gdl_hash_of(r) == Some(flag_hash("Step_OOTRR_Heat") as u64)));
        assert!(enums.iter().any(|r| gdl_hash_of(r) == Some(flag_hash("Step_OOTRR_Heat_1") as u64)));
        assert!(enums.iter().any(|r| gdl_hash_of(r) == Some(flag_hash("Step_OOTRR_Heat_2") as u64)));

        assert!(t.get(CHALLENGE_TABLE).unwrap() > old_ch);
        let new_menu: u32 = t.get(MENU_PACK).unwrap();
        let new_menu_inner: u32 = t.get(MENU_FILE).unwrap();
        assert!(new_menu > old_menu, "MENU_PACK Rst: old={old_menu} new={new_menu} out.old={} out.new={} z={}", menu_out.old, menu_out.new, menu_out.z.len());
        assert!(new_menu_inner > old_menu_inner, "MENU_FILE Rst: old={old_menu_inner} new={new_menu_inner}");
        assert!(t.get(GAME_DATA_LIST).unwrap() > old_gdl);

        for lang in languages(&rf).unwrap() {
            let lo: &Out = outs.iter().find(|o| o.path == lang).unwrap();
            let les: Vec<Entry> = sarc::parse(&rf.zs.decompress(&lo.z).unwrap()).unwrap();
            let hm: Msbt = msbt::parse(&les.iter().find(|e| e.name == "ChallengeMsg/Info_OOTRR_Heat.msbt").unwrap().data).unwrap();
            let txt: &[Vec<u8>] = hm.secs.iter().find_map(|s| match s { Sec::Txt(t) => Some(t.as_slice()), _ => None }).unwrap();
            let decoded: Vec<String> = txt
                .iter()
                .map(|raw| {
                    hm.decode(raw)
                        .unwrap()
                        .into_iter()
                        .filter_map(|tk| match tk {
                            crate::msbt::Tok::Text(s) => Some(s),
                            _ => None,
                        })
                        .collect::<String>()
                })
                .collect();
            assert!(decoded.iter().any(|s| s.contains("BEEF") && s.contains("PURE") && s.contains("46")));
            assert!(decoded.iter().any(|s| s.contains("LOWERED")));
        }
    }

    #[test]
    fn real_romfs_victory_defeat_ganon_roundtrips_and_handles_triforce_done() {
        let Some(p) = real() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&p).unwrap();
        let mut t: Rst = Rst::parse(&rf.read_zs(crate::rsizetable::TABLE_PATH).unwrap()).unwrap();
        let old_dg: u32 = t.get(VICTORY_FLOW).unwrap();
        let old_dm_get: Option<u32> = t.get(VICTORY_MSG_FILE);

        let sum: ScoreSummary = full_summary(ScoreKind::Heat);
        let mut outs: Vec<Out> = Vec::new();
        stage_victory(&mut rf, &mut t, &mut outs, &no_have, &[VICTORY_FLOW], &sum, &Flags::heat()).unwrap();

        let dg_out: &Out = outs.iter().find(|o| o.path == VICTORY_FLOW).unwrap();
        let dg_bf: Bf = Bf::parse(&rf.zs.decompress(&dg_out.z).unwrap()).unwrap();
        let f: &Flow = dg_bf.flows.iter().find(|x| x.name == "Defeat_Ganon").unwrap();
        assert!(sound(f).is_empty());
        let (pl, ll): (&str, &str) = victory_labels(ScoreKind::Heat);
        assert!(has_victory_message(f, &victory_message_id(pl), &victory_message_id(ll)));
        let e37_next: u16 = match &f.events.iter().find(|e| e.name == "Event37").unwrap().kind {
            Kind::Action { next, .. } => *next,
            _ => panic!(),
        };
        match &f.events[e37_next as usize].kind {
            Kind::Switch { params: Some(c), cases, .. } => {
                assert_eq!(c.get("GameDataName"), Some(&Val::Str(PURE_BOOL.to_string())));
                assert_eq!(cases.len(), 2);
                let low_ev: u16 = cases.iter().find(|x| x.val == 0).unwrap().ev;
                let pure_ev: u16 = cases.iter().find(|x| x.val == 1).unwrap().ev;
                assert!(matches!(&f.events[pure_ev as usize].kind, Kind::Action { next, .. } if f.events[*next as usize].name == ENDING_EVENT));
                assert!(matches!(&f.events[low_ev as usize].kind, Kind::Action { next, .. } if f.events[*next as usize].name == ENDING_EVENT));
            }
            other => panic!("expected switch before Event47, got {other:?}"),
        }
        assert!(t.get(VICTORY_FLOW).unwrap() > old_dg);
        if let Some(old_m) = old_dm_get {
            assert!(t.get(VICTORY_MSG_FILE).unwrap() >= old_m);
        }

        let langs: Vec<String> = languages(&rf).unwrap();
        let lo: &Out = outs.iter().find(|o| o.path == langs[0]).unwrap();
        let les: Vec<Entry> = sarc::parse(&rf.zs.decompress(&lo.z).unwrap()).unwrap();
        let vm: Msbt = msbt::parse(&les.iter().find(|e| e.name == VICTORY_MSG_FILE).unwrap().data).unwrap();
        let lbls: Vec<String> = vm
            .secs
            .iter()
            .filter_map(|s| match s {
                Sec::Lbl(bs) => Some(bs.iter().flatten().map(|l| l.name.clone()).collect::<Vec<String>>()),
                _ => None,
            })
            .flatten()
            .collect();
        assert!(lbls.contains(&pl.to_string()));
        assert!(lbls.contains(&ll.to_string()));

        let mut tf_flow: Flow = dg_bf.flows[0].clone();
        tf_flow.name = "TfDone".to_string();
        tf_flow.actors.truncate(1);
        tf_flow.events.clear();
        tf_flow.entries.truncate(1);
        tf_flow.entries[0].main = 0;
        tf_flow.entries[0].subs.clear();
        let (sa, sx): (u16, u16) = action_slot(&mut tf_flow, "SystemTextNPC", "EventTalk").unwrap();
        tf_flow.events.push(Event {
            name: "DoneTalk".to_string(),
            kind: Kind::Action {
                next: NONE,
                actor: sa,
                act: sx,
                params: Some(talk(format!("{VICTORY_MSG_PREFIX}:{TRIFORCE_DONE}"))),
            },
        });
        let tf_bf: Bf = Bf {
            ver: dg_bf.ver,
            bom: dg_bf.bom,
            shift: dg_bf.shift,
            pad: dg_bf.pad,
            name: "TfDone".to_string(),
            flows: vec![tf_flow],
            tls: Vec::new(),
        };
        let tf_raw: Vec<u8> = tf_bf.write().unwrap();
        let ent_sum: ScoreSummary = full_summary(ScoreKind::Entropy);
        let tf_patched: Bf = Bf::parse(&patch_victory_flow_bytes(&tf_raw, &ent_sum, &Flags::heat()).unwrap()).unwrap();
        let tf_f: &Flow = &tf_patched.flows[0];
        assert!(sound(tf_f).is_empty());
        let (epl, ell): (&str, &str) = victory_labels(ScoreKind::Entropy);
        assert!(has_victory_message(tf_f, &victory_message_id(epl), &victory_message_id(ell)));

        let mut real_tb: Bf = Bf::parse(&rf.read_zs("Event/EventFlow/Dm_SY_Treasurebox.bfevfl.zs").unwrap()).unwrap();
        let end: crate::triforce::Ending = crate::triforce::ending(&mut rf).unwrap();
        let h: crate::triforce::Hunt = crate::triforce::Hunt::new(3, 3);
        crate::triforce::credit(&mut real_tb.flows[0], h, &end).unwrap();
        let tb_patched: Bf = Bf::parse(&patch_victory_flow_bytes(&real_tb.write().unwrap(), &sum, &Flags::heat()).unwrap()).unwrap();
        assert!(sound(&tb_patched.flows[0]).is_empty());
        assert!(has_victory_message(&tb_patched.flows[0], &victory_message_id(pl), &victory_message_id(ll)));
    }

    #[test]
    fn real_romfs_full_ui_stage_pipeline_runs_cleanly_and_passes_analyzed_check() {
        let Some(p) = real() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&p).unwrap();
        let mut t: Rst = Rst::parse(&rf.read_zs(crate::rsizetable::TABLE_PATH).unwrap()).unwrap();
        let sum: ScoreSummary = full_summary(ScoreKind::Heat);
        let mut outs: Vec<Out> = Vec::new();
        stage(&mut rf, &mut t, &mut outs, &no_have, &sum, &Flags::heat(), &[]).unwrap();
        assert!(outs.iter().any(|o| o.path == LOC_TABLE));
        assert!(outs.iter().any(|o| o.path == CHALLENGE_TABLE));
        assert!(outs.iter().any(|o| o.path == MENU_PACK));
        assert!(outs.iter().any(|o| o.path == GAME_DATA_LIST));
        assert!(outs.iter().any(|o| o.path == VICTORY_FLOW));
        for pk in PACKS {
            assert!(outs.iter().any(|o| o.path == pk));
        }
        let pairs: Vec<(String, Vec<u8>)> = outs.iter().map(|o| (o.path.clone(), o.z.clone())).collect();
        let flows: std::collections::HashMap<String, Flow> = crate::flow_extra::analyzed::flows_of(&mut rf, &pairs).unwrap();
        let have = staged_have(&outs);
        assert!(crate::flow_extra::analyzed::stage(&mut rf, &have, flows).unwrap().is_none());
    }
}
