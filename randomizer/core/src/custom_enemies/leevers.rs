use std::fs;
use std::path::PathBuf as PB;

use crate::ainb::{audit, Ainb, Input, Plug};
use crate::byml::{Byml, Node};
use crate::cow_clone::rows::heap;
pub use crate::custom_enemies::pack::{actor_file, current, pack_of, perception_file, sized, work, Made};
use crate::difficulty::extras::EXT;
use crate::error::{Error, Res};
use crate::flow_locations::dict_id;
use crate::modpack::Pack;
use crate::pickup_pack::rows::{self, ACTOR_INFO, GAME_ACTOR_INFO, HEAP, ROW_ID};
use crate::pickup_pack::sizes::{file_size, pack_size};
use crate::pickup_pack::tag::{Table, TAG};
use crate::pickup_pack::PACK_DICT;
use crate::romfs::Romfs;
use crate::rsizetable::{self, Rst};
use crate::sarc::{self, Entry};
use crate::staging::Out;
use crate::zs;

pub const BOOL: usize = 1;
pub const GLOBAL: &str = "Pack/AI.Global.Product.111.pack.zs";
pub const BASE: &str = "Enemy_Leever_Fixed";
pub const SMALL_CLASS: &str = "Enemy_C_Leever";
pub const GIANT_CLASS: &str = "Enemy_C_LeeverGiant";
pub const SET_VERB: &str = "ExecuteBSASetActionVerb";
pub const DISAPPEAR_VERB: i32 = 96;
pub const WAIT_VERB: i32 = 40;
pub const SAND_QUERY: &str = "QueryPhysicsIsMaterialContactToSphere";
pub const FORBID_QUERY: &str = "QuerySensorHitIsContactForbidAutoPlacementArea";
pub const DISAPPEAR_MOD: &str = "AI/Leever.action.Disappear.module.ainb";
pub const RUN_MOD: &str = "AI/Leever.action.Run.module.ainb";
pub const MODULES: [&str; 4] = [RUN_MOD, DISAPPEAR_MOD, "AI/Leever.action.InterruptRepelled.module.ainb", "AI/Leever.action.InterruptSmallHit.module.ainb"];
pub const LAND: &str = "AI/Enemy_Leever_LandBattle.actionseq.root.ainb";
pub const PERC_FILE: &str = "Component/PerceptionReceiverParam/Enemy_Leever.game__component__PerceptionReceiverParam.bgyml";
pub const LIFE_FILE: &str = "Component/LifeParam/Enemy_Leever.game__component__LifeParam.bgyml";
pub const LIFE_PARAMS_FILE: &str = "Life/LifeParameters/Enemy_Leever.game__life__LifeParameters.bgyml";
pub const ATTACK_FILE: &str = "GameBalance/AttackParam/Enemy_Leever.game__gamebalance__AttackParam.bgyml";
pub const TABLE_FILE: &str = "GameParameter/GameParameterTable/Enemy_Leever_Fixed.engine__actor__GameParameterTable.bgyml";
pub const GIANT_LIFE: i32 = 16;
pub const GIANT_ATTACK: i32 = 3;
const FULL_ANGLE: f32 = 180.0;
const SIGHT_RANGE: f32 = 45.0;
const VERT_CLOSE_MIN: f32 = -15.0;
const VERT_MIN: f32 = -20.0;
const INTUITION_RANGE: f32 = 8.0;
const VEC3F: usize = 4;
pub const NOTE: &str = "At Lon Lon Ranch the guards are Leevers: a giant one with eight times the life and five small ones, which come up out of the grass and fight until you beat them. They are two new kinds copied from the Wasteland's fixed Leever with the sand test and the dive away cut out; the game's own Leevers are not touched.";

pub fn classes(giant: bool, placed: bool) -> Vec<&'static str> {
    match (giant, placed) {
        (true, _) => vec![SMALL_CLASS, GIANT_CLASS],
        (false, true) => vec![SMALL_CLASS],
        (false, false) => Vec::new(),
    }
}

pub fn is_custom(kind: &str) -> bool {
    kind == SMALL_CLASS || kind == GIANT_CLASS
}

pub fn base_of(kind: &str) -> Option<&'static str> {
    is_custom(kind).then_some(BASE)
}

fn matches_class(gy: &str, class: &str) -> bool {
    gy == class || gy.strip_prefix(class).is_some_and(|r: &str| r.starts_with("_Size"))
}

pub fn placed(rf: &mut Romfs, outs: &[Out]) -> Res<Vec<&'static str>> {
    let mut small: bool = false;
    let mut giant: bool = false;
    for o in outs.iter().filter(|o: &&Out| o.path.starts_with("Banc/") && o.path.ends_with(EXT)) {
        let raw: Vec<u8> = rf.zs.decompress(&o.z)?;
        let y: Byml = Byml::parse(&raw)?;
        let acts: &[Node] = y.root.get("Actors").and_then(|l: &Node| l.as_arr()).unwrap_or(&[]);
        for a in acts {
            let Some(gy) = a.get("Gyaml").and_then(|v: &Node| v.as_str()) else {
                continue;
            };
            if matches_class(gy, SMALL_CLASS) {
                small = true;
            }
            if matches_class(gy, GIANT_CLASS) {
                giant = true;
            }
        }
        if small && giant {
            break;
        }
    }
    let mut out: Vec<&'static str> = Vec::new();
    if small {
        out.push(SMALL_CLASS);
    }
    if giant {
        out.push(GIANT_CLASS);
    }
    Ok(out)
}

pub fn classes_placed(rf: &mut Romfs, outs: &[Out], giant: bool, swapped: bool) -> Res<Vec<&'static str>> {
    let mut out: Vec<&'static str> = if giant {
        vec![SMALL_CLASS, GIANT_CLASS]
    } else {
        placed(rf, outs)?
    };
    if swapped && out.is_empty() {
        out.push(SMALL_CLASS);
    }
    Ok(out)
}

pub fn life_file(name: &str) -> String {
    format!("Component/LifeParam/{name}.game__component__LifeParam.bgyml")
}

pub fn life_params_file(name: &str) -> String {
    format!("Life/LifeParameters/{name}.game__life__LifeParameters.bgyml")
}

pub fn attack_file(name: &str) -> String {
    format!("GameBalance/AttackParam/{name}.game__gamebalance__AttackParam.bgyml")
}

pub fn table_file(name: &str) -> String {
    format!("GameParameter/GameParameterTable/{name}.engine__actor__GameParameterTable.bgyml")
}

pub fn own(class: &str) -> Vec<String> {
    if class == GIANT_CLASS {
        vec![actor_file(class), perception_file(class), life_file(class), life_params_file(class), attack_file(class), table_file(class)]
    } else {
        vec![actor_file(class), perception_file(class)]
    }
}

fn get<'a>(es: &'a [Entry], p: &str) -> Res<&'a Entry> {
    es.iter().find(|e| e.name == p).ok_or_else(|| Error::Msg(format!("leever gate: the pack has no {p}, the game files differ")))
}

fn finish(a: Ainb) -> Res<Vec<u8>> {
    let bad: Vec<String> = audit(&a);
    if !bad.is_empty() {
        return Err(Error::Msg(format!("leevers: {}", bad.join("; "))));
    }
    let out: Vec<u8> = a.write()?;
    let back: Ainb = Ainb::parse(&out)?;
    if back.write()? != out || back.params != a.params || back.ins != a.ins {
        return Err(Error::Format("leevers: the written graph does not read back"));
    }
    Ok(out)
}

fn cut_query_bools(a: &mut Ainb, query_cls: &str, wrong_count: &'static str, unused: &'static str) -> Res<usize> {
    let queries: Vec<usize> = a.find_els(query_cls);
    if queries.len() != 1 {
        return Err(Error::Format(wrong_count));
    }
    let q: i16 = queries[0] as i16;
    let mut cut: Vec<(usize, String)> = Vec::new();
    for i in 0..a.els.len() {
        for g in a.input_ids(i, BOOL) {
            let Some(x) = a.input(BOOL, g) else {
                continue;
            };
            if x.src == q {
                cut.push((i, a.s(x.name).to_string()));
            }
        }
    }
    if cut.is_empty() {
        return Err(Error::Format(unused));
    }
    let n: usize = cut.len();
    for (i, name) in &cut {
        a.force_bool(*i, name, false)?;
    }
    Ok(n)
}

pub fn unbury(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    cut_query_bools(&mut a, SAND_QUERY, "leevers: the graph does not have exactly one sand test", "leevers: nothing reads the sand test")?;
    finish(a)
}

pub fn stay(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let verbs: Vec<usize> = a.find_els(SET_VERB).into_iter().filter(|i| a.in_s32(*i, "ActionVerb") == Some(DISAPPEAR_VERB)).collect();
    if verbs.len() != 1 {
        return Err(Error::Format("leevers: the graph does not have exactly one disappear verb"));
    }
    let mut cut: usize = 0;
    for i in 0..a.els.len() {
        if a.el_type(i) != 2 {
            continue;
        }
        for j in (0..a.params[i].group(2).len()).rev() {
            if a.params[i].group(2)[j].a as usize == verbs[0] {
                a.params[i].remove_plug(2, j)?;
                cut += 1;
            }
        }
    }
    if cut != 1 {
        return Err(Error::Format("leevers: the disappear verb is not the last step of exactly one sequence"));
    }
    finish(a)
}

pub fn chase_land(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let forces: Vec<usize> = a.find_els("SelectorGenericBoolForceResult");
    if forces.is_empty() {
        return Err(Error::Format("leevers: LandBattle has no SelectorGenericBoolForceResult"));
    }
    for i in forces {
        a.force_bool(i, "IsForce", false)?;
    }
    let target_el: usize = a
        .find_els("QueryTargetGetTargetInfoActor")
        .into_iter()
        .find(|&i| a.in_s32(i, "TargetSlot") == Some(0))
        .ok_or(Error::Format("leevers: LandBattle has no TargetSlot 0 query"))?;
    let valid_out: i16 = a
        .find_els("QueryLogicalConjunction")
        .into_iter()
        .find_map(|i| {
            let g: usize = a.find_in(i, BOOL, "ValueA")?;
            let inp: Input = a.input(BOOL, g)?;
            (inp.src >= 0 && a.el_name(inp.src as usize) == "QueryTargetGetTargetInfoActor").then_some(inp.plug)
        })
        .ok_or(Error::Format("leevers: LandBattle cannot locate IsValidTargetInfo output index"))?;
    let verbs: Vec<usize> = a.find_els(SET_VERB);
    if verbs.len() != 1 {
        return Err(Error::Format("leevers: LandBattle does not have exactly one SetActionVerb"));
    }
    let verb_el: usize = verbs[0];
    a.force_s32(verb_el, "ActionVerb", WAIT_VERB)?;
    a.set_prop_s32(verb_el, "ResultPolicy", 0)?;
    let seqs: Vec<usize> = (0..a.els.len()).filter(|&i| a.el_type(i) == 2).collect();
    if seqs.len() != 1 {
        return Err(Error::Format("leevers: LandBattle does not have exactly one Sequential"));
    }
    let seq_el: usize = seqs[0];
    let sel_el: usize = (0..a.els.len())
        .find(|&i| {
            a.el_type(i) == 7
                && a.params[i].group(2).iter().any(|p| p.a as usize == verb_el)
                && a.params[i].group(2).iter().any(|p| p.a as usize == seq_el)
        })
        .ok_or(Error::Format("leevers: LandBattle has no Wait/Run BoolSelector"))?;
    let mut swapped: usize = 0;
    let g2_b: usize = a.params[sel_el].pl[2][1] as usize;
    let g2_n: usize = a.params[sel_el].pl[2][0] as usize;
    for j in g2_b..g2_b + g2_n {
        let name: Option<&str> = a.pool.get(a.params[sel_el].plugs[j].b);
        if name == Some("True") {
            a.params[sel_el].plugs[j].a = seq_el as u32;
            swapped += 1;
        } else if name == Some("False") {
            a.params[sel_el].plugs[j].a = verb_el as u32;
            swapped += 1;
        }
    }
    if swapped != 2 {
        return Err(Error::Format("leevers: LandBattle BoolSelector lacks True/False plugs"));
    }
    a.link_bool(sel_el, "Input", target_el as i16, valid_out)?;
    finish(a)
}

pub fn chase_run(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    cut_query_bools(&mut a, FORBID_QUERY, "leevers: Run does not have exactly one forbid test", "leevers: nothing reads Run forbid test")?;
    let cancel_el: usize = (0..a.els.len())
        .find(|&i| {
            a.el_type(i) == 7
                && a.params[i].group(2).iter().any(|p| a.pool.get(p.b) == Some("True") && a.el_name(p.a as usize) == "ExecuteGenericBoolForceResult")
                && a.params[i].group(2).iter().any(|p| a.pool.get(p.b) == Some("False") && a.el_name(p.a as usize) == "ExecuteGenericSetResultNone")
        })
        .ok_or(Error::Format("leevers: Run has no IsCancelMoveInSquadMode selector"))?;
    a.force_bool(cancel_el, "Input", false)?;
    let timer_q: usize = a
        .find_els("QueryVFRCounterF32Input")
        .into_iter()
        .next()
        .ok_or(Error::Format("leevers: Run has no VFR timer"))?;
    let timer_sel: usize = (0..a.els.len())
        .find(|&i| a.el_type(i) == 7 && a.input_ids(i, BOOL).into_iter().any(|g| a.input(BOOL, g).is_some_and(|x| x.src == timer_q as i16)))
        .ok_or(Error::Format("leevers: Run has no timer selector"))?;
    a.force_bool(timer_sel, "Input", false)?;
    let fwd_sel: usize = (0..a.els.len())
        .find(|&i| {
            a.el_type(i) == 7
                && a.input_ids(i, BOOL).into_iter().any(|g| a.input(BOOL, g).is_some_and(|x| x.src >= 0 && a.el_name(x.src as usize) == "QueryBSAGetActionVerbArgs"))
                && a.params[i].group(2).iter().any(|p| {
                    a.pool.get(p.b) == Some("True")
                        && a.el_name(p.a as usize) == "ExecuteBlackboardSetVec3fToBlackBoard"
                        && a.prop_str(p.a as usize, "BlackboardKey") == Some("MoveDir")
                })
        })
        .ok_or(Error::Format("leevers: Run has no Actor.Forward fallback selector"))?;
    a.force_bool(fwd_sel, "Input", false)?;
    let update_el: usize = a
        .find_els("ExecuteBlackboardSetVec3fToBlackBoard")
        .into_iter()
        .find(|&i| {
            if a.prop_str(i, "BlackboardKey") != Some("MoveDir") {
                return false;
            }
            let Some(g) = a.find_in(i, VEC3F, "Vector") else {
                return false;
            };
            let Some(inp) = a.input(VEC3F, g) else {
                return false;
            };
            inp.src >= 0
                && a.el_name(inp.src as usize) == "QueryMathCalcDirAndDistToTarget"
                && a.prop_bool(inp.src as usize, "CalcOnXZPlane") == Some(true)
                && a.find_in(inp.src as usize, VEC3F, "StartPosition").and_then(|sg| a.input(VEC3F, sg)).is_some_and(|x| x.src == -1)
        })
        .ok_or(Error::Format("leevers: Run has no live TargetDirection MoveDir setter"))?;
    a.set_prop_bool(update_el, "ExecuteOnce", false)?;
    let repel_sel: usize = (0..a.els.len())
        .find(|&i| a.el_type(i) == 7 && a.input_ids(i, BOOL).into_iter().any(|g| a.input(BOOL, g).is_some_and(|x| x.src >= 0 && a.el_name(x.src as usize) == "QueryPhysicsIsRepeledByOtherLeever")))
        .ok_or(Error::Format("leevers: Run has no repel selector"))?;
    let chase_sim: usize = a.params[repel_sel]
        .group(2)
        .iter()
        .find(|p| a.pool.get(p.b) == Some("False") && a.el_type(p.a as usize) == 3)
        .map(|p| p.a as usize)
        .ok_or(Error::Format("leevers: Run has no chase Simultaneous node"))?;
    let b: u32 = a.params[chase_sim].group(2).first().ok_or(Error::Format("leevers: Run chase Simultaneous has no children"))?.b;
    a.params[chase_sim].add_plug(2, 0, Plug { a: update_el as u32, b, extra: Vec::new() })?;
    finish(a)
}

pub fn chase_disappear(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    cut_query_bools(&mut a, FORBID_QUERY, "leevers: Disappear does not have exactly one forbid test", "leevers: nothing reads Disappear forbid test")?;
    finish(a)
}

pub fn patch_perception(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let Node::Map(ref mut root) = y.root else {
        return Err(Error::Format("leevers: perception root is not a map"));
    };
    let sight: &mut Node = root.iter_mut().find(|e| e.0 == "SightParam").map(|e| &mut e.1).ok_or(Error::Format("leevers: perception has no SightParam"))?;
    sight.set("DiscoverAngle", Node::F32(FULL_ANGLE));
    sight.set("DiscoverHorizontalRange", Node::F32(SIGHT_RANGE));
    sight.set("DiscoverVerticalCloseRangeMin", Node::F32(VERT_CLOSE_MIN));
    sight.set("DiscoverVerticalRangeMin", Node::F32(VERT_MIN));
    let intui: &mut Node = root.iter_mut().find(|e| e.0 == "IntuitionParam").map(|e| &mut e.1).ok_or(Error::Format("leevers: perception has no IntuitionParam"))?;
    intui.set("Range", Node::F32(INTUITION_RANGE));
    intui.set("TrackRange", Node::F32(INTUITION_RANGE));
    y.root.set("UseSight", Node::Bool(true));
    y.root.set("UseIntuition", Node::Bool(true));
    y.root.set("DisableIfInsideEnemyForbidArea", Node::Bool(false));
    y.root.set("NoReceiveEmitInEnemyForbidArea", Node::Bool(false));
    y.write()
}


pub fn actor_param(class: &str) -> Res<Vec<u8>> {
    let mut inner: Node = Node::Map(Vec::new());
    inner.set("PerceptionReceiverRef", Node::Str(format!("?{}", perception_file(class))));
    if class == GIANT_CLASS {
        inner.set("GameParameterTableRef", Node::Str(format!("?{}", table_file(class))));
        inner.set("LifeRef", Node::Str(format!("?{}", life_file(class))));
    }
    let y: Byml = Byml { root: Node::Map(vec![("$parent".to_string(), Node::Str(work(&actor_file(BASE)))), ("Components".to_string(), inner)]), version: 7, big: false };
    y.write()
}

fn set_int(y: &mut Byml, key: &str, v: i32) -> Res<()> {
    let n: Node = match y.root.get(key) {
        Some(Node::I32(_)) => Node::I32(v),
        Some(Node::U32(_)) => Node::U32(v as u32),
        Some(Node::F32(_)) => Node::F32(v as f32),
        _ => return Err(Error::Msg(format!("leever gate: the file has no number {key}, the game files differ"))),
    };
    y.root.set(key, n);
    Ok(())
}

pub fn life(base: &[u8], class: &str) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(base)?;
    if !matches!(y.root.get("LifeParameters"), Some(Node::Str(_))) {
        return Err(Error::Format("leever gate: the life file does not name its life parameters"));
    }
    y.root.set("LifeParameters", Node::Str(work(&life_params_file(class))));
    y.write()
}

pub fn life_params(base: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(base)?;
    set_int(&mut y, "MaxLife", GIANT_LIFE)?;
    y.write()
}

pub fn attack(base: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(base)?;
    set_int(&mut y, "BaseAttackPower", GIANT_ATTACK)?;
    y.write()
}

pub fn table(class: &str) -> Res<Vec<u8>> {
    let y: Byml = Byml { root: Node::Map(vec![("$parent".to_string(), Node::Str(work(TABLE_FILE))), ("Components".to_string(), Node::Map(vec![("gamebalance_AttackParam".to_string(), Node::Str(format!("?{}", attack_file(class))))]))]), version: 7, big: false };
    y.write()
}

pub fn build(base: &[Entry], modules: &[Entry], class: &str) -> Res<Vec<Entry>> {
    if base.iter().any(|e| e.name.contains(class)) {
        return Err(Error::Msg(format!("leever gate: the {BASE} pack already holds files named {class}")));
    }
    let mut out: Vec<Entry> = base.to_vec();
    let at: usize = out.iter().position(|e| e.name == LAND).ok_or_else(|| Error::Msg(format!("leever gate: the pack has no {LAND}, the game files differ")))?;
    out[at].data = chase_land(&stay(&unbury(&out[at].data)?)?)?;
    for m in MODULES {
        if out.iter().any(|e| e.name == m) {
            return Err(Error::Msg(format!("leever gate: the {BASE} pack already holds {m}")));
        }
        let unburied: Vec<u8> = unbury(&get(modules, m)?.data)?;
        let patched: Vec<u8> = if m == RUN_MOD {
            chase_run(&unburied)?
        } else if m == DISAPPEAR_MOD {
            chase_disappear(&unburied)?
        } else {
            unburied
        };
        out.push(Entry { name: m.to_string(), data: patched });
    }
    out.push(Entry { name: perception_file(class), data: patch_perception(&get(base, PERC_FILE)?.data)? });
    out.push(Entry { name: actor_file(class), data: actor_param(class)? });
    if class == GIANT_CLASS {
        out.push(Entry { name: life_file(class), data: life(&get(base, LIFE_FILE)?.data, class)? });
        out.push(Entry { name: life_params_file(class), data: life_params(&get(base, LIFE_PARAMS_FILE)?.data)? });
        out.push(Entry { name: attack_file(class), data: attack(&get(base, ATTACK_FILE)?.data)? });
        out.push(Entry { name: table_file(class), data: table(class)? });
    }
    Ok(out)
}

pub fn rows(info: &mut Byml, game: &mut Byml, class: &str, base_len: usize, len: usize) -> Res<usize> {
    let mut a: Node = rows::need(info, BASE, ACTOR_INFO)?.clone();
    let h: i32 = heap(rows::own_heap(info, BASE)?, base_len, len)?;
    let v: Node = match a.get(HEAP) {
        Some(Node::U32(_)) => Node::U32(h.max(0) as u32),
        _ => Node::I32(h),
    };
    a.set(HEAP, v);
    a.set(ROW_ID, Node::Str(class.to_string()));
    let mut g: Node = rows::need(game, BASE, GAME_ACTOR_INFO)?.clone();
    g.set(ROW_ID, Node::Str(class.to_string()));
    if rows::find(info, class).is_some() || rows::find(game, class).is_some() {
        return Err(Error::Msg(format!("leever gate: the actor tables already hold {class}")));
    }
    let i: usize = rows::insert(info, a)?;
    let j: usize = rows::insert(game, g)?;
    if i != j {
        return Err(Error::Msg(format!("leever gate: {class} sits at {i} in the actor table and at {j} in the game actor table")));
    }
    Ok(i)
}

pub fn tags(t: &mut Table, class: &str) -> Res<()> {
    let own: Vec<String> = t.tags_of(BASE);
    if own.is_empty() {
        return Err(Error::Msg(format!("leever gate: {BASE} has no tag row, the game files differ")));
    }
    if t.find(class).is_some() {
        return Err(Error::Msg(format!("leever gate: the tag table already holds {class}")));
    }
    t.insert(class, &own)?;
    Ok(())
}

pub fn stage(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst, classes: &[&str]) -> Res<Made> {
    let mut m: Made = Made::default();
    let bz: Vec<u8> = match have(&pack_of(BASE)) {
        Some(z) => z,
        None => rf.read(&pack_of(BASE))?,
    };
    let braw: Vec<u8> = rf.zs.decompress(&bz)?;
    let base: Vec<Entry> = sarc::parse(&braw)?;
    let pid: u32 = dict_id(&bz).unwrap_or(PACK_DICT);
    let modules: Vec<Entry> = sarc::parse(&rf.read_zs(GLOBAL)?)?;
    let near: Vec<(String, usize)> = base.iter().map(|e| (e.name.clone(), e.data.len())).collect();
    let (iraw, iid): (Vec<u8>, u32) = current(rf, have, ACTOR_INFO)?;
    let (graw, gid): (Vec<u8>, u32) = current(rf, have, GAME_ACTOR_INFO)?;
    let (traw, tid): (Vec<u8>, u32) = current(rf, have, TAG)?;
    let mut info: Byml = Byml::parse(&iraw)?;
    let mut game: Byml = Byml::parse(&graw)?;
    let mut tag: Table = Table::parse(&traw)?;
    for class in classes {
        if rf.has(&pack_of(class))? {
            return Err(Error::Msg(format!("leever gate: the game already ships {class}")));
        }
        let es: Vec<Entry> = build(&base, &modules, class)?;
        let raw: Vec<u8> = sarc::write(&es)?;
        for p in own(class) {
            m.sizes.push((p.clone(), file_size(rst, &near, &p, get(&es, &p)?.data.len())?));
        }
        for e in es.iter().filter(|e| rst.get(&e.name).is_some()) {
            let was: usize = base.iter().chain(modules.iter()).find(|b| b.name == e.name).map(|b| b.data.len()).unwrap_or(e.data.len());
            if e.data.len() > was {
                m.grown.push((e.name.clone(), was, e.data.len()));
            }
        }
        m.sizes.push((pack_of(class), pack_size(raw.len())?));
        m.outs.push(Out { path: pack_of(class), z: zs::compress_raw(&raw, Some(pid))?, old: 0, new: raw.len() });
        rows(&mut info, &mut game, class, braw.len(), raw.len())?;
        tags(&mut tag, class)?;
    }
    for (p, y, old, id) in [(ACTOR_INFO, &info, iraw.len(), iid), (GAME_ACTOR_INFO, &game, graw.len(), gid)] {
        let out: Vec<u8> = y.write()?;
        m.outs.push(Out { path: p.to_string(), z: zs::compress_raw(&out, Some(id))?, old, new: out.len() });
    }
    let tout: Vec<u8> = tag.write()?;
    m.outs.push(Out { path: TAG.to_string(), z: zs::compress_raw(&tout, Some(tid))?, old: traw.len(), new: tout.len() });
    Ok(m)
}

pub fn write(rf: &mut Romfs, pk: &Pack, rst: &mut Option<Rst>, classes: &[&str]) -> Res<usize> {
    if classes.is_empty() {
        return Ok(0);
    }
    let root: PB = pk.work.join("romfs");
    if rst.is_none() {
        *rst = Some(rsizetable::load(rf)?);
    }
    let t: &mut Rst = rst.as_mut().ok_or(Error::Format("leever gate: no size table"))?;
    let have = |p: &str| -> Option<Vec<u8>> { fs::read(p.split('/').fold(root.clone(), |a, s| a.join(s))).ok() };
    let m: Made = stage(rf, &have, t, classes)?;
    for o in &m.outs {
        pk.write_romfs(&o.path, &o.z)?;
    }
    sized(rf, t, &m)?;
    Ok(m.outs.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dump() -> Option<std::path::PathBuf> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from)?;
        if p.is_dir() { Some(p) } else { None }
    }

    fn none(_p: &str) -> Option<Vec<u8>> {
        None
    }

    fn readers(a: &Ainb) -> usize {
        let q: i16 = a.find_els(SAND_QUERY)[0] as i16;
        (0..a.els.len()).map(|i| a.input_ids(i, BOOL).into_iter().filter(|g| a.input(BOOL, *g).is_some_and(|x| x.src == q)).count()).sum()
    }

    fn entries(rf: &mut Romfs, path: &str) -> Vec<Entry> {
        sarc::parse(&rf.read_zs(path).unwrap()).unwrap()
    }

    fn made(rf: &mut Romfs) -> Made {
        let t: Rst = rsizetable::load(rf).unwrap();
        stage(rf, &none, &t, &[SMALL_CLASS, GIANT_CLASS]).unwrap()
    }

    #[test]
    fn a_graph_without_a_sand_test_is_refused() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let es: Vec<Entry> = entries(&mut rf, &pack_of("Enemy_Leever"));
        assert!(unbury(&get(&es, "AI/Enemy_Leever.action.root.ainb").unwrap().data).is_err());
    }

    #[test]
    fn the_clone_graphs_do_not_read_the_sand_test_and_keep_every_other_node() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let base: Vec<Entry> = entries(&mut rf, &pack_of(BASE));
        let modules: Vec<Entry> = entries(&mut rf, GLOBAL);
        let es: Vec<Entry> = build(&base, &modules, SMALL_CLASS).unwrap();
        for n in MODULES.iter().copied().chain([LAND]) {
            let from: &[Entry] = if n == LAND { &base } else { &modules };
            let old: Ainb = Ainb::parse(&get(from, n).unwrap().data).unwrap();
            let new: Ainb = Ainb::parse(&get(&es, n).unwrap().data).unwrap();
            assert!(readers(&old) > 0, "{n}");
            assert_eq!(readers(&new), 0, "{n}");
            assert!(audit(&new).is_empty(), "{n}");
            assert_eq!(new.els.len(), old.els.len(), "{n}");
        }
    }

    #[test]
    fn the_clone_packs_add_files_and_change_only_the_land_battle_graph() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let base: Vec<Entry> = entries(&mut rf, &pack_of(BASE));
        let modules: Vec<Entry> = entries(&mut rf, GLOBAL);
        for class in [SMALL_CLASS, GIANT_CLASS] {
            let es: Vec<Entry> = build(&base, &modules, class).unwrap();
            assert_eq!(es.len(), base.len() + MODULES.len() + own(class).len(), "{class}");
            for b in &base {
                assert_eq!(get(&es, &b.name).unwrap().data != b.data, b.name == LAND, "{}", b.name);
            }
            assert!(own(class).iter().all(|p| es.iter().any(|e| e.name == *p)));
            let perc: Byml = Byml::parse(&get(&es, &perception_file(class)).unwrap().data).unwrap();
            assert_eq!(perc.root.get("UseSight"), Some(&Node::Bool(true)));
            assert_eq!(perc.root.get("UseIntuition"), Some(&Node::Bool(true)));
            assert_eq!(perc.root.get("DisableIfInsideEnemyForbidArea"), Some(&Node::Bool(false)));
            assert_eq!(perc.root.get("SightParam").and_then(|n| n.get("DiscoverAngle")), Some(&Node::F32(FULL_ANGLE)));
            assert_eq!(perc.root.get("IntuitionParam").and_then(|n| n.get("Range")), Some(&Node::F32(INTUITION_RANGE)));
            let land: Ainb = Ainb::parse(&get(&es, LAND).unwrap().data).unwrap();
            let v: usize = land.find_els(SET_VERB)[0];
            assert_eq!(land.in_s32(v, "ActionVerb"), Some(WAIT_VERB));
            let f_el: usize = land.find_els("SelectorGenericBoolForceResult")[0];
            let f_g: usize = land.find_in(f_el, BOOL, "IsForce").unwrap();
            assert_eq!(land.input(BOOL, f_g).map(|x| x.src), Some(-1));
            let run: Ainb = Ainb::parse(&get(&es, RUN_MOD).unwrap().data).unwrap();
            let f: i16 = run.find_els(FORBID_QUERY)[0] as i16;
            assert!((0..run.els.len()).all(|i| run.input_ids(i, BOOL).into_iter().all(|g| run.input(BOOL, g).is_none_or(|x| x.src != f))));
            let mv: usize = run.find_els("ExecuteBlackboardSetVec3fToBlackBoard").into_iter().find(|&i| run.prop_bool(i, "ExecuteOnce") == Some(false)).unwrap();
            assert_eq!(run.prop_str(mv, "BlackboardKey"), Some("MoveDir"));
        }
    }

    #[test]
    fn the_giant_has_eight_times_the_life_and_more_attack_and_the_small_clone_keeps_the_fixed_ones() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let base: Vec<Entry> = entries(&mut rf, &pack_of(BASE));
        let modules: Vec<Entry> = entries(&mut rf, GLOBAL);
        let small: f32 = match Byml::parse(&get(&base, LIFE_PARAMS_FILE).unwrap().data).unwrap().root.get("MaxLife") {
            Some(Node::F32(v)) => *v,
            Some(Node::I32(v)) => *v as f32,
            Some(Node::U32(v)) => *v as f32,
            other => panic!("no life: {other:?}"),
        };
        assert_eq!(GIANT_LIFE as f32, small * 8.0);
        let es: Vec<Entry> = build(&base, &modules, GIANT_CLASS).unwrap();
        let l: Byml = Byml::parse(&get(&es, &life_params_file(GIANT_CLASS)).unwrap().data).unwrap();
        assert_eq!(l.root.get("MaxLife").map(|n| format!("{n:?}")), Byml::parse(&life_params(&get(&base, LIFE_PARAMS_FILE).unwrap().data).unwrap()).unwrap().root.get("MaxLife").map(|n| format!("{n:?}")));
        let a: Byml = Byml::parse(&get(&es, &attack_file(GIANT_CLASS)).unwrap().data).unwrap();
        let was: Byml = Byml::parse(&get(&base, ATTACK_FILE).unwrap().data).unwrap();
        assert_eq!(was.root.get("BaseAttackPower").map(|n| format!("{n:?}")), Some("I32(2)".to_string()));
        assert_eq!(a.root.get("BaseAttackPower").map(|n| format!("{n:?}")), Some(format!("I32({GIANT_ATTACK})")));
        let small_es: Vec<Entry> = build(&base, &modules, SMALL_CLASS).unwrap();
        assert!(small_es.iter().all(|e| e.name != life_file(SMALL_CLASS)));
    }

    #[test]
    fn the_vanilla_leever_packs_and_the_shared_ai_pack_are_never_written() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let vanilla: Vec<String> = ["Enemy_Leever", "Enemy_Leever_Big", "Enemy_Leever_Fixed"].iter().map(|n| pack_of(n)).chain([GLOBAL.to_string()]).collect();
        let m: Made = made(&mut rf);
        assert!(m.outs.iter().all(|o| !vanilla.contains(&o.path)));
        let paths: Vec<&str> = m.outs.iter().map(|o| o.path.as_str()).collect();
        assert!(paths.contains(&pack_of(SMALL_CLASS).as_str()) && paths.contains(&pack_of(GIANT_CLASS).as_str()));
        let o: crate::difficulty::Opts = crate::difficulty::Opts { gates: true, ..crate::difficulty::Opts::default() };
        let outs: Vec<Out> = crate::difficulty::stage(&mut rf, &o, &none, "seed").unwrap();
        assert!(!outs.is_empty());
        assert!(outs.iter().all(|x| !vanilla.contains(&x.path)));
    }

    #[test]
    fn the_actor_rows_and_tags_of_both_clones_follow_the_fixed_leever() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let m: Made = made(&mut rf);
        let info: Byml = Byml::parse(&rf.zs.decompress(&m.outs.iter().find(|o| o.path == ACTOR_INFO).unwrap().z).unwrap()).unwrap();
        let game: Byml = Byml::parse(&rf.zs.decompress(&m.outs.iter().find(|o| o.path == GAME_ACTOR_INFO).unwrap().z).unwrap()).unwrap();
        for c in [SMALL_CLASS, GIANT_CLASS] {
            assert!(rows::find(&info, c).is_some() && rows::find(&game, c).is_some(), "{c}");
        }
        assert!(rows::find(&info, BASE).is_some());
        let t: Table = Table::parse(&rf.zs.decompress(&m.outs.iter().find(|o| o.path == TAG).unwrap().z).unwrap()).unwrap();
        assert_eq!(t.tags_of(SMALL_CLASS), t.tags_of(BASE));
        assert_eq!(t.tags_of(GIANT_CLASS), t.tags_of(BASE));
    }

    #[test]
    fn the_edit_is_the_same_every_time() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let a: Made = made(&mut rf);
        let b: Made = made(&mut rf);
        assert!(a.outs.iter().zip(b.outs.iter()).all(|(x, y)| x.path == y.path && x.z == y.z));
        assert_eq!(a.sizes, b.sizes);
    }
}
