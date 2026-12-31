use crate::ainb::build::Spec;
use crate::ainb::graft::{SEQUENTIAL, SIMULTANEOUS};
use crate::ainb::{self, Ainb, Plug};
use crate::byml::{Byml, Node};
use crate::custom_enemies::pack::{self as pk, Made};
use crate::error::{Error as E, Res};
use crate::fight::apply as fa;
use crate::fight::recipe::{parse, Layers, Recipe};
use crate::flow_locations::dict_id;
use crate::modpack::Pack;
use crate::pickup_pack::rows::ACTOR_INFO;
use crate::pickup_pack::sizes::{file_size, pack_size};
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::sarc::{self, Entry};
use crate::staging::Out;
use crate::zs;

pub const BASE: &str = "Enemy_DeadHand";
pub const HAND_BASE: &str = "Enemy_DeadHand_Hand";
pub const CLASS: &str = "Enemy_C_DeadHandSolo";
pub const MOB_CLASS: &str = "Enemy_C_DeadHandMob";
pub const HAND_CLASS: &str = "Enemy_C_DeadHandHand";
pub const MOB_HAND_CLASS: &str = "Enemy_C_DeadHandMobHand";
pub const PAIRS: [(&str, &str); 4] = [(BASE, CLASS), (BASE, MOB_CLASS), (HAND_BASE, HAND_CLASS), (HAND_BASE, MOB_HAND_CLASS)];
const CARD_DONORS: [&str; 3] = ["Enemy_Guay", "Enemy_Wolfos", "Enemy_Moblin_Club"];
const AS_SOURCES: [&str; 2] = ["AS/Enemy_DeadHand.root.asb.zs", "AS/Enemy_DeadHand_Hand.root.asb.zs"];
const SHELL_DEATH_PROC: &str = "System/CombinationDataTableData/ShellBlade_game__death__DeathReasonProcedures.pp__CombinationDataTableData.bgyml";
const HAND_LOCKON_SRC: &str = "Attention/ClientParam/Enemy_DeadHand_Hand_LockOn.game__attention__ClientParam.bgyml";
const HAND_ATTN_SRC: &str = "Component/AttentionSenderParam/Enemy_DeadHand_Hand.game__component__AttentionSenderParam.bgyml";
const HAND_LOCKON_RADIUS: f32 = 3.5;
const QUICKTURN_SRC: &str = "AI/DeadHand.action.quickturn.module.ainb";
const QUICKTURN_TIMEOUT_FRAMES: f32 = 60.0;
const S32: usize = 0;
const BOOL: usize = 1;
const F32: usize = 2;
const STR: usize = 3;
const LANDBATTLE_SRC:&str = "AI/DeadHand.brain.landbattle.module.ainb";
const WALK_STALL_FRAMES: f32 = 240.0;
const CROUCH_STALL_FRAMES: f32 = 240.0;
const WAIT_STALL_FRAMES: f32 = 180.0;
const WATCHDOG_HEAP: i32 = 0x4000;
const ESCAPE_BRAIN_VERB: i32 = 20;
const WALK_VERB: i32 = 1;
const RUN_VERB: i32 = 4;
const WAIT_VERB: i32 = 40;
const RESULT_SUCCESS: i32 = 2;
const BOOL_SELECTOR: u16 = 7;
const UPRIGHT_KEY: &str = "DeadHand_IsSyncPartial";

pub fn sources() -> Vec<String> {
    [BASE, HAND_BASE]
        .into_iter()
        .chain(CARD_DONORS)
        .map(pk::pack_of)
        .chain(AS_SOURCES.into_iter().map(str::to_string))
        .chain(std::iter::once(SHELL_DEATH_PROC.to_string()))
        .collect()
}
const SOLO_RECIPE: &str = include_str!("../../../../data/behaviors/Enemy_C_DeadHandSolo.json");
const MOB_RECIPE: &str = include_str!("../../../../data/behaviors/Enemy_C_DeadHandMob.json");
const HAND_RECIPE: &str = include_str!("../../../../data/behaviors/Enemy_C_DeadHandHand.json");
const MOB_HAND_RECIPE: &str = include_str!("../../../../data/behaviors/Enemy_C_DeadHandMobHand.json");

pub fn base_of(g: &str) -> Option<&'static str> {
    PAIRS.iter().find(|p| p.1 == g).map(|p| p.0)
}

pub fn placed(rf: &mut Romfs, outs: &[Out]) -> Res<Vec<&'static str>> {
    pk::placed_of(rf, outs, &[CLASS, MOB_CLASS, HAND_CLASS, MOB_HAND_CLASS])
}

fn recipe_for(class: &str) -> Res<Recipe> {
    let raw: &str = match class {
        CLASS => SOLO_RECIPE,
        MOB_CLASS => MOB_RECIPE,
        HAND_CLASS => HAND_RECIPE,
        MOB_HAND_CLASS => MOB_HAND_RECIPE,
        _ => return Err(E::Msg(format!("dead hand copy: {class} is not one of the clones"))),
    };
    parse(raw).map_err(|e| E::Msg(format!("dead hand recipe for {class}: {e}")))
}

fn tighten_hand_lockon(rf: &mut Romfs, rst: &Rst, m: &mut Made, class: &str) -> Res<()> {
    let pack_path: String = pk::pack_of(class);
    let Some(out) = m.outs.iter_mut().find(|o| o.path == pack_path) else {
        return Ok(());
    };
    let dict: Option<u32> = dict_id(&out.z);
    let raw: Vec<u8> = rf.zs.decompress(&out.z)?;
    let mut es: Vec<Entry> = sarc::parse(&raw)?;
    let Some(lock_src) = es.iter().find(|e| e.name == HAND_LOCKON_SRC) else {
        return Err(E::Msg(format!("dead hand lockon: missing {HAND_LOCKON_SRC} in {pack_path}")));
    };
    let lock_src_len: usize = lock_src.data.len();
    let mut lock_by: Byml = Byml::parse(&lock_src.data)?;
    if let Some(Node::Arr(checks)) = lock_by.root.get_mut("CheckList")
        && let Some(first) = checks.first_mut()
        && let Some(fan) = first.get_mut("CheckTypeAreaFan")
    {
        fan.set("ModelFanRadius", Node::F32(HAND_LOCKON_RADIUS));
    }
    let lock_bytes: Vec<u8> = lock_by.write()?;
    let lock_name: String = format!("Attention/ClientParam/{class}_LockOn.game__attention__ClientParam.bgyml");
    let lock_gyml: String = format!("Work/Attention/ClientParam/{class}_LockOn.game__attention__ClientParam.gyml");

    let Some(attn_src) = es.iter().find(|e| e.name == HAND_ATTN_SRC) else {
        return Err(E::Msg(format!("dead hand lockon: missing {HAND_ATTN_SRC} in {pack_path}")));
    };
    let attn_src_len: usize = attn_src.data.len();
    let mut attn_by: Byml = Byml::parse(&attn_src.data)?;
    if let Some(Node::Arr(list)) = attn_by.root.get_mut("ClientList") {
        for item in list.iter_mut() {
            if item.as_str().is_some_and(|s| s.contains("Enemy_DeadHand_Hand_LockOn")) {
                *item = Node::Str(lock_gyml.clone());
            }
        }
    }
    let attn_bytes: Vec<u8> = attn_by.write()?;
    let attn_name: String = format!("Component/AttentionSenderParam/{class}.game__component__AttentionSenderParam.bgyml");
    let attn_ref: String = format!("?{attn_name}");

    let actor_path: String = pk::actor_file(class);
    let Some(actor_entry) = es.iter_mut().find(|e| e.name == actor_path) else {
        return Err(E::Msg(format!("dead hand lockon: missing {actor_path} in {pack_path}")));
    };
    let actor_src_len: usize = actor_entry.data.len();
    let mut actor_by: Byml = Byml::parse(&actor_entry.data)?;
    if let Some(comps) = actor_by.root.get_mut("Components") {
        comps.set("AttentionSenderRef", Node::Str(attn_ref));
    }
    actor_entry.data = actor_by.write()?;
    let actor_size: u32 = file_size(rst, &[(pk::actor_file(HAND_BASE), actor_src_len)], &actor_path, actor_entry.data.len())?;
    let lock_size: u32 = file_size(rst, &[(HAND_LOCKON_SRC.to_string(), lock_src_len)], &lock_name, lock_bytes.len())?;
    let attn_size: u32 = file_size(rst, &[(HAND_ATTN_SRC.to_string(), attn_src_len)], &attn_name, attn_bytes.len())?;

    es.retain(|e| e.name != lock_name && e.name != attn_name);
    es.push(Entry { name: lock_name.clone(), data: lock_bytes });
    es.push(Entry { name: attn_name.clone(), data: attn_bytes });
    es.sort_by(|a, b| a.name.cmp(&b.name));

    let new_raw: Vec<u8> = sarc::write(&es)?;
    out.new = new_raw.len();
    out.z = zs::compress_raw(&new_raw, dict)?;
    let new_pack_size: u32 = pack_size(new_raw.len())?;
    for (k, sz) in [(lock_name, lock_size), (attn_name, attn_size), (actor_path, actor_size), (pack_path, new_pack_size)] {
        if let Some(slot) = m.sizes.iter_mut().find(|(p, _)| *p == k) {
            slot.1 = slot.1.max(sz);
        } else {
            m.sizes.push((k, sz));
        }
    }
    Ok(())
}

pub fn stage_with(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst, classes: &[&str], layers: &Layers) -> Res<Made> {
    if classes.is_empty() {
        return Ok(Made::default());
    }
    let parsed: Vec<Recipe> = classes
        .iter()
        .map(|c| {
            let r: Recipe = recipe_for(c)?;
            layers.resolve(&r).map_err(|e| E::Msg(e.to_string()))
        })
        .collect::<Res<Vec<Recipe>>>()?;
    let refs: Vec<&Recipe> = parsed.iter().collect();
    let (mut m, notes): (Made, Vec<fa::Note>) = fa::stage_many_layers(rf, have, rst, &refs, layers).map_err(|f| E::Msg(f.to_string()))?;
    if !notes.is_empty() {
        return Err(E::Msg(format!("dead hand recipe: unexpected notes: {notes:?}")));
    }
    for &c in classes {
        if c == HAND_CLASS || c == MOB_HAND_CLASS {
            tighten_hand_lockon(rf, rst, &mut m, c)?;
        }
        if c == CLASS || c == MOB_CLASS {
            cap_stalls(rf, rst, &mut m, c)?;
        }
    }
    Ok(m)
}

fn first_el(a: &Ainb, name: &str) -> Res<usize> {
    a.find_els(name).into_iter().next().ok_or_else(|| E::Msg(format!("dead hand watchdog: landbattle lacks {name}")))
}

fn watch(a: &mut Ainb, seed: &str, frames: f32, escape: usize) -> Res<usize> {
    let zero: Vec<u8> = vec![0; 4];
    let count: usize = a.add_node(
        &Spec::node("ExecuteGenericCounter", &format!("{seed}#count"))
            .prop(S32, "ResultBeforeFinish", zero.clone())
            .prop(S32, "ResultOnFinish", RESULT_SUCCESS.to_le_bytes().to_vec())
            .prop(F32, "BaseFrameTime", frames.to_le_bytes().to_vec())
            .prop(F32, "RandomTimeMax", zero.clone())
            .spare(F32, "ElapsedFrameTime")
            .spare(F32, "PercentComplete")
            .spare(F32, "RemainingFrameTime"),
    )?;
    a.add_node(
        &Spec::composite(SEQUENTIAL, &format!("{seed}#then"))
            .prop(S32, "BusyPolicy", 2i32.to_le_bytes().to_vec())
            .prop(S32, "NumLoop", zero.clone())
            .prop(S32, "PlayPolicy", zero.clone())
            .prop(S32, "ResultPolicy", zero.clone())
            .prop(BOOL, "IsDelayJudge", zero.clone())
            .prop(BOOL, "IsLoop", zero)
            .prop(BOOL, "IsUpdateNextInFrame", 1u32.to_le_bytes().to_vec())
            .kid(count, "")
            .kid(escape, ""),
    )
}

fn verb_is(a: &mut Ainb, seed: &str, now: usize, verb: i32) -> Res<usize> {
    let q: usize = a.add_node(
        &Spec::query("QueryBSAIsMatchActionVerb", seed)
            .idle(S32, "ActionA", vec![0; 4])
            .constant(S32, "ActionB", verb.to_le_bytes().to_vec())
            .out(BOOL, "Bool"),
    )?;
    a.feed(q, S32, "ActionA", now, "ActionVerb")?;
    Ok(q)
}

fn pick(a: &mut Ainb, seed: &str, ask: usize, yes: usize, no: usize) -> Res<usize> {
    let zero: Vec<u8> = vec![0; 4];
    let mut s: Spec = Spec::composite(BOOL_SELECTOR, seed)
        .prop(S32, "CalculateTiming", zero.clone())
        .prop(BOOL, "ChildFrameSync", zero.clone())
        .prop(BOOL, "InputValue", zero.clone())
        .prop(BOOL, "IsNoSelectWhenChildBusy", zero)
        .linked(BOOL, "Input", ask, 0)
        .kid(yes, "True")
        .kid(no, "False");
    s.link_extra = 8;
    a.add_node(&s)
}

fn add_watchdogs(a: &mut Ainb) -> Res<()> {
    let escape: usize = a
        .find_els("OneShotBSABrainVerbSetter")
        .into_iter()
        .find(|&i| a.prop_s32(i, "BrainVerb") == Some(ESCAPE_BRAIN_VERB))
        .ok_or(E::Format("dead hand watchdog: landbattle lacks its Escape setter"))?;
    let calm: usize = first_el(a, "ExecuteGenericSetResultNone")?;
    let spots: Vec<usize> = a.find_els("ExecuteGenericDummyAction");
    let top: usize = (0..a.els.len())
        .find(|&i| a.el_type(i) == SIMULTANEOUS && a.params[i].group(2).len() == 3 && a.params[i].group(2).last().is_some_and(|p| spots.contains(&(p.a as usize))))
        .ok_or(E::Format("dead hand watchdog: the recipe left no spare step in landbattle"))?;
    let now: usize = a.add_node(&Spec::query("QueryBSAGetActionVerb", "deadhand_stall#verb").idle(S32, "ActionSlot", vec![0; 4]).out(S32, "ActionVerb"))?;
    let waits: usize = verb_is(a, "deadhand_stall#is_wait", now, WAIT_VERB)?;
    let walks: usize = verb_is(a, "deadhand_stall#is_walk", now, WALK_VERB)?;
    let runs: usize = verb_is(a, "deadhand_stall#is_run", now, RUN_VERB)?;
    let moves: usize = a.add_node(&Spec::query("QueryLogicalDisjunction", "deadhand_stall#moves").linked(BOOL, "ValueA", walks, 0).linked(BOOL, "ValueB", runs, 0).out(BOOL, "Result"))?;
    let key: u32 = a.pool.add(UPRIGHT_KEY);
    let upright: usize = a.add_node(
        &Spec::query("QueryBlackboardGetBool", "deadhand_stall#upright")
            .prop(S32, "BlackboardType", 1i32.to_le_bytes().to_vec())
            .prop(STR, "BlackboardKey", key.to_le_bytes().to_vec())
            .out(BOOL, "Bool"),
    )?;
    let wait: usize = watch(a, "deadhand_stall#wait", WAIT_STALL_FRAMES, escape)?;
    let walk: usize = watch(a, "deadhand_stall#walk", WALK_STALL_FRAMES, escape)?;
    let crouch: usize = watch(a, "deadhand_stall#crouch", CROUCH_STALL_FRAMES, escape)?;
    let stance: usize = pick(a, "deadhand_stall#stance", upright, walk, crouch)?;
    let moving: usize = pick(a, "deadhand_stall#moving", moves, stance, calm)?;
    let root: usize = pick(a, "deadhand_stall#root", waits, wait, moving)?;
    let old: Plug = a.params[top].remove_plug(2, 2)?;
    a.params[top].add_plug(2, 2, Plug { a: root as u32, b: old.b, extra: old.extra })
}

fn cap_stalls(rf: &mut Romfs, rst: &Rst, m: &mut Made, class: &str) -> Res<()> {
    let pack_path: String = pk::pack_of(class);
    let Some(out) = m.outs.iter_mut().find(|o| o.path == pack_path) else {
        return Ok(());
    };
    let dict: Option<u32> = dict_id(&out.z);
    let raw: Vec<u8> = rf.zs.decompress(&out.z)?;
    let mut es: Vec<Entry> = sarc::parse(&raw)?;
    let Some(qt_idx) = es.iter().position(|e| e.name.contains("C_DeadHand") && e.name.ends_with(".action.quickturn.module.ainb")) else {
        return Err(E::Msg(format!("dead hand quickturn: missing cloned quickturn ainb in {pack_path}")));
    };
    let Some(ap_entry) = es.iter().find(|e| e.name.ends_with(".action.appear.module.ainb")) else {
        return Err(E::Msg(format!("dead hand quickturn: missing appear ainb in {pack_path}")));
    };
    let mut ap: Ainb = Ainb::parse(&ap_entry.data)?;
    let counter_src: usize = ap
        .find_els("ExecuteGenericCounter")
        .into_iter()
        .next()
        .ok_or_else(|| E::Msg(format!("dead hand quickturn: missing ExecuteGenericCounter in {pack_path}")))?;
    let stack_src: usize = ap
        .find_els("SelectorStackNode")
        .into_iter()
        .next()
        .ok_or_else(|| E::Msg(format!("dead hand quickturn: missing SelectorStackNode in {pack_path}")))?;
    let dropped: Plug = ap.params[stack_src].remove_plug(2, 1)?;
    ap.params[stack_src].add_plug(2, 1, Plug { a: counter_src as u32, b: dropped.b, extra: dropped.extra })?;
    let qt_name: String = es[qt_idx].name.clone();
    let qt_src_len: usize = es[qt_idx].data.len();
    let mut qt: Ainb = Ainb::parse(&es[qt_idx].data)?;
    let bool_el: usize = qt
        .find_els("ExecuteGenericBoolForceResult")
        .into_iter()
        .next()
        .ok_or_else(|| E::Msg(format!("dead hand quickturn: missing ExecuteGenericBoolForceResult in {qt_name}")))?;
    let (sim_el, sim_pos): (usize, usize) = (0..qt.els.len())
        .find_map(|i| {
            qt.params
                .get(i)
                .and_then(|p| p.group(2).iter().position(|pl| pl.a as usize == bool_el))
                .map(|pos| (i, pos))
        })
        .ok_or_else(|| E::Msg(format!("dead hand quickturn: no parent for ExecuteGenericBoolForceResult in {qt_name}")))?;
    let grafted: Vec<usize> = ainb::graft::graft(&mut qt, &ap, &[counter_src, stack_src], "deadhand_quickturn_timeout")?;
    let new_counter: usize = grafted[0];
    let new_stack: usize = grafted[1];
    qt.set_prop_f32(new_counter, "BaseFrameTime", QUICKTURN_TIMEOUT_FRAMES)?;
    let old_st_0: Plug = qt.params[new_stack].remove_plug(2, 0)?;
    let old_st_1: Plug = qt.params[new_stack].remove_plug(2, 0)?;
    qt.params[new_stack].add_plug(2, 0, Plug { a: bool_el as u32, b: old_st_0.b, extra: old_st_0.extra })?;
    qt.params[new_stack].add_plug(2, 1, Plug { a: new_counter as u32, b: old_st_1.b, extra: old_st_1.extra })?;
    let old_sim: Plug = qt.params[sim_el].remove_plug(2, sim_pos)?;
    qt.params[sim_el].add_plug(2, sim_pos, Plug { a: new_stack as u32, b: old_sim.b, extra: old_sim.extra })?;
    let audit_errs: Vec<String> = ainb::audit(&qt);
    if !audit_errs.is_empty() {
        return Err(E::Msg(format!("dead hand quickturn audit failed for {qt_name}: {audit_errs:?}")));
    }
    es[qt_idx].data = qt.write()?;
    let qt_size: u32 = file_size(rst, &[(QUICKTURN_SRC.to_string(), qt_src_len)], &qt_name, es[qt_idx].data.len())?;
    let Some(lb_entry) = es.iter_mut().find(|e| e.name.contains("C_DeadHand") && e.name.ends_with(".brain.landbattle.module.ainb")) else {
        return Err(E::Msg(format!("dead hand watchdog: missing cloned landbattle brain in {pack_path}")));
    };
    let lb_name: String = lb_entry.name.clone();
    let lb_src_len: usize = lb_entry.data.len();
    let mut lb: Ainb = Ainb::parse(&lb_entry.data)?;
    add_watchdogs(&mut lb)?;
    let lb_errs: Vec<String> = ainb::audit(&lb);
    if !lb_errs.is_empty() {
        return Err(E::Msg(format!("dead hand watchdog audit failed for {lb_name}: {lb_errs:?}")));
    }
    lb_entry.data = lb.write()?;
    let lb_size: u32 = file_size(rst, &[(LANDBATTLE_SRC.to_string(), lb_src_len)], &lb_name, lb_entry.data.len())?;
    let new_raw: Vec<u8> = sarc::write(&es)?;
    out.new = new_raw.len();
    out.z = zs::compress_raw(&new_raw, dict)?;
    let new_pack_size: u32 = pack_size(new_raw.len())?;
    for (k, sz) in [(qt_name, qt_size), (lb_name, lb_size), (pack_path, new_pack_size)] {
        if let Some(slot) = m.sizes.iter_mut().find(|(p, _)| *p == k) {
            slot.1 = slot.1.max(sz);
        } else {
            m.sizes.push((k, sz));
        }
    }
    let info_out: &mut Out = m.outs.iter_mut().find(|o| o.path == ACTOR_INFO).ok_or(E::Format("dead hand watchdog: no actor table was staged"))?;
    let info_dict: Option<u32> = dict_id(&info_out.z);
    let mut info: Byml = Byml::parse(&rf.zs.decompress(&info_out.z)?)?;
    pk::grow_heap(&mut info, class, raw.len(), new_raw.len(), WATCHDOG_HEAP)?;
    let info_raw: Vec<u8> = info.write()?;
    info_out.new = info_raw.len();
    info_out.z = zs::compress_raw(&info_raw, info_dict)?;
    Ok(())
}

pub fn stage(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst, classes: &[&str]) -> Res<Made> {
    stage_with(rf, have, rst, classes, &Layers::default())
}

pub fn write(rf: &mut Romfs, pack: &Pack, rst: &mut Option<Rst>, classes: &[&str], layers: &Layers) -> Res<(usize, Vec<fa::StageRecord>)> {
    if classes.is_empty() {
        return Ok((0, Vec::new()));
    }
    pk::write_staged_records(rf, pack, rst, "dead hand copy: no size table", |rf, have, t| stage_with(rf, have, t, classes, layers))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::path::PathBuf as PB;

    use crate::byml::{Byml, Node};
    use crate::pickup_pack::rows::own_heap;
    use crate::enemy_rando::data as ed;
    use crate::rsizetable;
    use crate::sarc::{self, Entry};

    fn game() -> Option<Romfs> {
        let p: PB = PB::from(std::env::var("OOTRR_ROMFS").ok()?);
        p.is_dir().then(|| Romfs::open(&p).unwrap())
    }

    fn graph(es: &[Entry], suffix: &str) -> Ainb {
        let hits: Vec<&Entry> = es.iter().filter(|e| e.name.contains("C_DeadHand") && e.name.ends_with(suffix)).collect();
        assert_eq!(hits.len(), 1, "{suffix}");
        let a: Ainb = Ainb::parse(&hits[0].data).unwrap();
        assert!(ainb::audit(&a).is_empty(), "{:?}", ainb::audit(&a));
        a
    }

    fn crouch_greps(es: &[Entry]) -> Vec<String> {
        let hit: &Entry = es
            .iter()
            .find(|e| e.name.contains("C_DeadHand") && e.name.ends_with(".action.crouch.module.ainb"))
            .or_else(|| es.iter().find(|e| e.name == "AI/DeadHand.action.crouch.module.ainb"))
            .unwrap();
        let a: Ainb = Ainb::parse(&hit.data).unwrap();
        a.find_els("QueryEnemyCheckEnableAttackFromPerceptionData").into_iter().map(|i| a.in_str(i, "GrepEnemyName").unwrap().to_string()).collect()
    }

    pub(crate) fn assert_watchdogs(es: &[Entry]) {
        let a: Ainb = graph(es, ".brain.landbattle.module.ainb");
        let own: &str = es.iter().find(|e| e.name.contains("C_DeadHand") && e.name.ends_with(".brain.landbattle.module.ainb")).unwrap().name.strip_prefix("AI/").unwrap().strip_suffix(".ainb").unwrap();
        let brain: Ainb = graph(es, ".brain.root.ainb");
        assert_eq!((brain.find_els(own).len(), brain.find_els("DeadHand.brain.landbattle.module").len()), (1, 0));
        let kid = |i: usize, name: &str| -> usize { a.params[i].group(2).iter().find(|p| a.s(p.b) == name).unwrap().a as usize };
        let asks = |i: usize| -> usize { a.input(BOOL, a.find_in(i, BOOL, "Input").unwrap()).unwrap().src as usize };
        let verb = |q: usize| -> Option<i32> {
            let from: usize = a.input(S32, a.find_in(q, S32, "ActionA").unwrap()).unwrap().src as usize;
            assert_eq!(a.el_name(from), "QueryBSAGetActionVerb");
            a.in_s32(q, "ActionB")
        };
        let limit = |i: usize| -> (Option<f32>, Option<i32>) {
            assert_eq!(a.el_type(i), SEQUENTIAL);
            let kids: Vec<usize> = a.params[i].group(2).iter().map(|p| p.a as usize).collect();
            assert_eq!((kids.len(), a.el_name(kids[0]), a.el_name(kids[1])), (2, "ExecuteGenericCounter", "OneShotBSABrainVerbSetter"));
            (a.prop_f32(kids[0], "BaseFrameTime"), a.prop_s32(kids[1], "BrainVerb"))
        };
        let top: usize = (0..a.els.len()).find(|&i| a.el_type(i) == SIMULTANEOUS && a.params[i].group(2).len() == 3).unwrap();
        let root: usize = a.params[top].group(2)[2].a as usize;
        assert_eq!(verb(asks(root)), Some(WAIT_VERB));
        assert_eq!(limit(kid(root, "True")), (Some(WAIT_STALL_FRAMES), Some(ESCAPE_BRAIN_VERB)));
        let moving: usize = kid(root, "False");
        let either: usize = asks(moving);
        assert_eq!(a.el_name(either), "QueryLogicalDisjunction");
        let verbs: Vec<Option<i32>> = ["ValueA", "ValueB"].iter().map(|n| verb(a.input(BOOL, a.find_in(either, BOOL, n).unwrap()).unwrap().src as usize)).collect();
        assert_eq!(verbs, vec![Some(WALK_VERB), Some(RUN_VERB)]);
        assert_eq!(a.el_name(kid(moving, "False")), "ExecuteGenericSetResultNone");
        let stance: usize = kid(moving, "True");
        assert_eq!(a.prop_str(asks(stance), "BlackboardKey"), Some(UPRIGHT_KEY));
        assert_eq!(limit(kid(stance, "True")), (Some(WALK_STALL_FRAMES), Some(ESCAPE_BRAIN_VERB)));
        assert_eq!(limit(kid(stance, "False")), (Some(CROUCH_STALL_FRAMES), Some(ESCAPE_BRAIN_VERB)));
        for i in 0..a.els.len() {
            assert_eq!(a.queries_listed(i).len(), a.queries_read(i).len(), "element {i}");
        }
    }

    #[test]
    fn feat_dead_hand_variants_parse_and_map_to_bases() {
        assert_eq!(base_of(CLASS), Some(BASE));
        assert_eq!(base_of(MOB_CLASS), Some(BASE));
        assert_eq!(base_of(HAND_CLASS), Some(HAND_BASE));
        assert_eq!(base_of(MOB_HAND_CLASS), Some(HAND_BASE));
        assert_eq!(base_of(BASE), None);
        assert_eq!(base_of("Enemy_C_DeadHand"), None);
        for c in [CLASS, MOB_CLASS, HAND_CLASS, MOB_HAND_CLASS] {
            let r: Recipe = recipe_for(c).unwrap();
            assert_eq!(r.enemy, c);
            assert_eq!(Some(r.base.as_str()), base_of(c));
        }
    }

    #[test]
    fn feat_dead_hand_variants_are_registered_with_expected_joint_counts_and_companions() {
        let d: &ed::Data = ed::data().unwrap();
        let solo: &ed::Kind = d.kind(CLASS).expect("Enemy_C_DeadHandSolo in enemy_kinds.json");
        assert!(solo.can_be_randomly_placed && solo.can_be_hand_placed);
        assert_eq!((solo.base.as_deref(), solo.joint_count, solo.spawns_alone), (Some(BASE), 45, Some(true)));
        assert!(solo.companions.is_empty());
        let mob: &ed::Kind = d.kind(MOB_CLASS).expect("Enemy_C_DeadHandMob in enemy_kinds.json");
        assert!(mob.can_be_randomly_placed && mob.can_be_hand_placed);
        assert_eq!((mob.base.as_deref(), mob.joint_count, mob.spawns_alone), (Some(BASE), 117, Some(false)));
        assert_eq!(mob.companions, vec![MOB_HAND_CLASS.to_string()]);
        let hand: &ed::Kind = d.kind(HAND_CLASS).expect("Enemy_C_DeadHandHand in enemy_kinds.json");
        assert!(hand.can_be_randomly_placed && hand.can_be_hand_placed);
        assert_eq!((hand.base.as_deref(), hand.joint_count, hand.spawns_alone), (Some(HAND_BASE), 18, Some(true)));
        assert!(hand.companions.is_empty());
        let mob_hand: &ed::Kind = d.kind(MOB_HAND_CLASS).expect("Enemy_C_DeadHandMobHand in enemy_kinds.json");
        assert!(!mob_hand.can_be_randomly_placed && !mob_hand.can_be_hand_placed);
        assert_eq!((mob_hand.base.as_deref(), mob_hand.joint_count), (Some(HAND_BASE), 18));
        let van: &ed::Kind = d.kind(BASE).expect("Enemy_DeadHand in enemy_kinds.json");
        assert!(!van.can_be_randomly_placed && !van.can_be_hand_placed);
    }

    #[test]
    fn feat_dead_hand_all_four_variants_stage_cleanly_from_romfs() {
        let Some(mut rf) = game() else {
            return;
        };
        assert!(rf.read(SHELL_DEATH_PROC).is_ok(), "missing {SHELL_DEATH_PROC}");
        let rst: Rst = rsizetable::load(&mut rf).unwrap();
        let none: fn(&str) -> Option<Vec<u8>> = |_| None;
        let m: Made = stage(&mut rf, &none, &rst, &[CLASS, MOB_CLASS, HAND_CLASS, MOB_HAND_CLASS]).unwrap();
        for c in [CLASS, MOB_CLASS, HAND_CLASS, MOB_HAND_CLASS] {
            let pack_path: String = pk::pack_of(c);
            let out: &Out = m.outs.iter().find(|o| o.path == pack_path).unwrap_or_else(|| panic!("missing pack {pack_path}"));
            let raw: Vec<u8> = rf.zs.decompress(&out.z).unwrap();
            let es: Vec<Entry> = sarc::parse(&raw).unwrap();
            assert!(es.iter().any(|e| e.name == pk::actor_file(c)));
            if c == CLASS || c == MOB_CLASS {
                let pr: &Entry = es.iter().find(|e| e.name.contains("PerceptionReceiverParam/Enemy_C_DeadHand")).expect("cloned body PerceptionReceiverParam");
                let pby: Byml = Byml::parse(&pr.data).unwrap();
                let sp: &Node = pby.root.get("SightParam").unwrap();
                assert_eq!(sp.get("IsCastRayForSightOcclusion"), Some(&Node::Bool(true)));
                assert_eq!(sp.get("DiscoverHorizontalRange"), Some(&Node::F32(12.0)));
                let qt: &Entry = es.iter().find(|e| e.name.contains("C_DeadHand") && e.name.ends_with(".action.quickturn.module.ainb")).expect("cloned quickturn ainb");
                let qa: Ainb = Ainb::parse(&qt.data).unwrap();
                assert!(ainb::audit(&qa).is_empty());
                let stack: usize = qa.find_els("SelectorStackNode")[0];
                let cnt: usize = qa.find_els("ExecuteGenericCounter")[0];
                let bf: usize = qa.find_els("ExecuteGenericBoolForceResult")[0];
                assert_eq!(qa.prop_f32(cnt, "BaseFrameTime"), Some(QUICKTURN_TIMEOUT_FRAMES));
                let kids: Vec<usize> = qa.params[stack].group(2).iter().map(|p| p.a as usize).collect();
                assert_eq!(kids, vec![bf, cnt]);
                let as_el: usize = qa.find_els("Common.ExecuteAnimeDrivenASPlay.module")[0];
                assert_eq!(qa.prop_bool(as_el, "EnableMove"), Some(false));
                assert_watchdogs(&es);
                let grep: Vec<String> = crouch_greps(&es);
                let want: &str = if c == MOB_CLASS { MOB_HAND_CLASS } else { HAND_BASE };
                assert_eq!(grep, vec![want.to_string(), want.to_string()]);
                let info_out: &Out = m.outs.iter().find(|o| o.path == ACTOR_INFO).unwrap();
                let info: Byml = Byml::parse(&rf.zs.decompress(&info_out.z).unwrap()).unwrap();
                let van_info: Byml = Byml::parse(&rf.read_zs(ACTOR_INFO).unwrap()).unwrap();
                assert!(own_heap(&info, c).unwrap() >= own_heap(&van_info, BASE).unwrap() + WATCHDOG_HEAP);
            }
            if c == CLASS {
                let lp: &Entry = es.iter().find(|e| e.name.contains("LifeParameters/Enemy_C_DeadHandSolo")).expect("cloned solo LifeParameters");
                let by: Byml = Byml::parse(&lp.data).unwrap();
                assert_eq!(by.root.get("MaxLife"), Some(&Node::I32(14)));
            }
            if c == MOB_CLASS {
                let ec: &Entry = es.iter().find(|e| e.name.contains("EnemyCommonParam/Enemy_C_DeadHandMob")).expect("cloned mob EnemyCommonParam");
                let by: Byml = Byml::parse(&ec.data).unwrap();
                assert_eq!(by.root.get("IsEnableOutRoomHomePos"), Some(&Node::Bool(true)));
            }
            if c == HAND_CLASS || c == MOB_HAND_CLASS {
                let ap: &Entry = es.iter().find(|e| e.name.contains("C_DeadHand") && e.name.ends_with(".action.appear.module.ainb")).expect("cloned hand appear ainb");
                let a: crate::ainb::Ainb = crate::ainb::Ainb::parse(&ap.data).unwrap();
                assert!(crate::ainb::audit(&a).is_empty());
                let lo_name: String = format!("Attention/ClientParam/{c}_LockOn.game__attention__ClientParam.bgyml");
                let lo: &Entry = es.iter().find(|e| e.name == lo_name).expect("cloned hand LockOn param");
                let lby: Byml = Byml::parse(&lo.data).unwrap();
                let rad: Option<&Node> = lby.root.get("CheckList").and_then(Node::as_arr).and_then(|v| v.first()).and_then(|x| x.get("CheckTypeAreaFan")).and_then(|x| x.get("ModelFanRadius"));
                assert_eq!(rad, Some(&Node::F32(HAND_LOCKON_RADIUS)));
            }
            if c == HAND_CLASS {
                let bb: &Entry = es.iter().find(|e| e.name.contains("BlackboardParamTable/Enemy_C_DeadHandHand")).expect("cloned hand BlackboardParamTable");
                let by: Byml = Byml::parse(&bb.data).unwrap();
                let arr: &[Node] = by.root.get("BlackboardParamBoolArray").and_then(Node::as_arr).unwrap();
                let cancel: &Node = arr.iter().find(|x| x.get("BBKey").and_then(Node::as_str) == Some("DeadHandHand_IsCancelSleepByDeadHand")).unwrap();
                assert_eq!(cancel.get("InitVal"), Some(&Node::Bool(true)));
                let delay: &Node = arr.iter().find(|x| x.get("BBKey").and_then(Node::as_str) == Some("DeadHandHand_IsEnableAppearDelay")).unwrap();
                assert_eq!(delay.get("InitVal"), Some(&Node::Bool(false)));
            }
        }
    }
}
