use std::collections::BTreeMap as BM;

use crate::ainb::build::Spec;
use crate::ainb::graft::SIMULTANEOUS;
use crate::ainb::{Ainb, Plug};
use crate::error::{Error as E, Res};
use crate::flair::gameover::{check_and_write, str_val};
use crate::map_tracker::{flag_name, layout, visits_of, Badge};

pub const MAP_AINB: &str = "Sequence/Map.module.ainb";
pub const SCREEN: &str = "MapMenu_00";
pub const WORLD_PART: &str = "Pa_WorldMap_00";
pub const OPEN_NODE: &str = "SeqOneShotOpenMapMenu";
pub const GET_NODE: &str = "SeqQueryGetNonStructGameDataFloat";
pub const STOP_NODE: &str = "SeqOneShotRequestStopAnimationScreen";
pub const STRUCT_NODE: &str = "SeqQueryGetNonStructGameDataStruct";
pub const MEMBER_NODE: &str = "SeqQueryGetGameDataBool";
pub const EITHER_NODE: &str = "SeqQueryLogicalDisjunction";
pub const VISIT: &str = "IsVisitLocation";
pub const BOOL_SELECTOR: u16 = 7;
const STRUCT_CLASS: &str = "const void";
const S32: usize = 0;
const BOOL: usize = 1;
const F32: usize = 2;
const STR: usize = 3;

pub fn anim_path(pin: &str, badge: Badge) -> String {
    format!("{WORLD_PART}/{pin}/{}", layout::anim_of(badge))
}

pub(crate) fn open_spot(a: &Ainb) -> Res<(usize, usize)> {
    let opens: Vec<usize> = a.find_els(OPEN_NODE);
    let [open]: [usize; 1] = opens.try_into().map_err(|_| E::Format("map tracker: the map graph does not open the map in one place"))?;
    let (root, _): (usize, usize) = a.parent_of(open)?;
    let ours = |i: usize| a.in_str(i, "AnimationName").is_some_and(|n| n.starts_with(WORLD_PART));
    let stops: Vec<usize> = a.find_els(STOP_NODE).into_iter().filter(|&i| a.in_str(i, "ScreenName") == Some(SCREEN) && !ours(i)).collect();
    if a.el_type(root) != SIMULTANEOUS || stops.is_empty() {
        return Err(E::Format("map tracker: the map graph does not start the open animation where the map opens"));
    }
    let mut at: usize = 0;
    for s in stops {
        let pick: usize = a.parent_of(a.parent_of(s)?.0)?.0;
        let (over, plug): (usize, usize) = a.parent_of(pick)?;
        if over != root {
            return Err(E::Format("map tracker: an open animation does not run where the map opens"));
        }
        at = at.max(plug + 1 - a.params[root].pl[2][1] as usize);
    }
    Ok((root, at))
}

pub(crate) fn add_visit_struct(a: &mut Ainb) -> Res<usize> {
    let name: Vec<u8> = str_val(a, VISIT);
    a.add_node(
        &Spec::query(STRUCT_NODE, "ootrr-map#visits")
            .idle(S32, "GameDataIndex", (-1i32).to_le_bytes().to_vec())
            .idle(BOOL, "IsDirect", vec![0; 4])
            .constant(STR, "GameDataFullName", name)
            .out_ptr("Value", STRUCT_CLASS),
    )
}

pub(crate) fn add_visit_member(a: &mut Ainb, visits: usize, member: &str, seed: &str) -> Res<usize> {
    let name: Vec<u8> = str_val(a, member);
    let query: usize = a.add_node(
        &Spec::query(MEMBER_NODE, seed)
            .idle(S32, "GameDataIndex", (-1i32).to_le_bytes().to_vec())
            .idle(BOOL, "IsDirect", vec![0; 4])
            .constant(STR, "GameDataName", name)
            .linked_ptr("ParentStruct", STRUCT_CLASS, visits)
            .out(BOOL, "Value"),
    )?;
    a.params[query].remove_plug(0, 0)?;
    let b: u32 = a.pool.add("Value");
    let at: usize = a.params[visits].group(0).len();
    a.params[visits].add_plug(0, at, Plug { a: query as u32, b, extra: Vec::new() })?;
    Ok(query)
}

fn add_visited(a: &mut Ainb, visits: usize, pin: &str) -> Res<usize> {
    let mut any: Option<usize> = None;
    for member in visits_of(pin)? {
        let one: usize = add_visit_member(a, visits, member, &format!("ootrr-map#visit-{pin}-{member}"))?;
        any = Some(match any {
            None => one,
            Some(was) => a.add_node(
                &Spec::query(EITHER_NODE, &format!("ootrr-map#either-{pin}-{member}"))
                    .linked(BOOL, "ValueA", was, 0)
                    .linked(BOOL, "ValueB", one, 0)
                    .out(BOOL, "Result"),
            )?,
        });
    }
    any.ok_or(E::Format("map tracker: a pin has no visited flag"))
}

pub(crate) fn add_gate(a: &mut Ainb, seed: &str, input: usize, yes: usize, no: usize) -> Res<usize> {
    let mut sel: Spec = Spec::composite(BOOL_SELECTOR, seed)
        .prop(S32, "CalculateTiming", vec![0; 4])
        .prop(BOOL, "ChildFrameSync", vec![0; 4])
        .prop(BOOL, "InputValue", vec![0; 4])
        .prop(BOOL, "IsNoSelectWhenChildBusy", vec![0; 4])
        .linked(BOOL, "Input", input, 0)
        .kid(yes, "True")
        .kid(no, "False");
    sel.link_extra = 8;
    a.add_node(&sel)
}

fn add_badge(a: &mut Ainb, visits: usize, pin: &str, badge: Badge) -> Res<usize> {
    let visited: usize = add_visited(a, visits, pin)?;
    let flag: Vec<u8> = str_val(a, &flag_name(pin));
    let anim: Vec<u8> = str_val(a, &anim_path(pin, badge));
    let screen: Vec<u8> = str_val(a, SCREEN);
    let get: usize = a.add_node(
        &Spec::query(GET_NODE, &format!("ootrr-map#get-{pin}"))
            .idle(S32, "GameDataIndex", (-1i32).to_le_bytes().to_vec())
            .idle(BOOL, "IsDirect", vec![0; 4])
            .constant(STR, "GameDataFullName", flag)
            .out(F32, "Value"),
    )?;
    let yes: usize = a.add_node(
        &Spec::node(STOP_NODE, &format!("ootrr-map#show-{pin}"))
            .prop(BOOL, "ExecuteEveryFrame", vec![0; 4])
            .linked(F32, "Frame", get, 0)
            .constant(STR, "AnimationName", anim.clone())
            .constant(STR, "ScreenName", screen.clone()),
    )?;
    let no: usize = a.add_node(
        &Spec::node(STOP_NODE, &format!("ootrr-map#hide-{pin}"))
            .prop(BOOL, "ExecuteEveryFrame", vec![0; 4])
            .idle(F32, "Frame", 0.0f32.to_le_bytes().to_vec())
            .constant(STR, "AnimationName", anim)
            .constant(STR, "ScreenName", screen),
    )?;
    add_gate(a, &format!("ootrr-map#gate-{pin}"), visited, yes, no)
}

pub fn patch(raw: &[u8], pins: &BM<&'static str, Badge>) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let (root, at): (usize, usize) = open_spot(&a)?;
    let visits: usize = add_visit_struct(&mut a)?;
    let b: u32 = a.pool.add("");
    for (i, (pin, badge)) in pins.iter().enumerate() {
        let gate: usize = add_badge(&mut a, visits, pin, *badge)?;
        a.params[root].add_plug(2, at + i, Plug { a: gate as u32, b, extra: Vec::new() })?;
    }
    check_and_write(&a, "map badges")
}
