use std::collections::BTreeMap as BM;

use crate::ainb::build::Spec;
use crate::ainb::graft::{SEQUENTIAL, SIMULTANEOUS};
use crate::ainb::{Ainb, Plug};
use crate::error::{Error as E, Res};
use crate::flair::gameover::{check_and_write, str_val};
use crate::map_tracker::{flag_name, layout, Badge};

pub const MAP_AINB: &str = "Sequence/Map.module.ainb";
pub const SCREEN: &str = "MapMenu_00";
pub const WORLD_PART: &str = "Pa_WorldMap_00";
pub const OPEN_NODE: &str = "SeqOneShotOpenMapMenu";
pub const GET_NODE: &str = "SeqQueryGetNonStructGameDataFloat";
pub const STOP_NODE: &str = "SeqOneShotRequestStopAnimationScreen";
const S32: usize = 0;
const BOOL: usize = 1;
const F32: usize = 2;
const STR: usize = 3;

pub fn anim_path(pin: &str, badge: Badge) -> String {
    format!("{WORLD_PART}/{pin}/{}", layout::anim_of(badge))
}

fn open_spot(a: &Ainb) -> Res<(usize, usize)> {
    let opens: Vec<usize> = a.find_els(OPEN_NODE);
    let [open]: [usize; 1] = opens.try_into().map_err(|_| E::Format("map tracker: the map graph does not open the map in one place"))?;
    let (root, _): (usize, usize) = a.parent_of(open)?;
    let stops: Vec<usize> = a.find_els(STOP_NODE).into_iter().filter(|&i| a.in_str(i, "ScreenName") == Some(SCREEN)).collect();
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

fn add_badge(a: &mut Ainb, pin: &str, badge: Badge) -> Res<usize> {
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
    a.add_node(
        &Spec::node(STOP_NODE, &format!("ootrr-map#show-{pin}"))
            .prop(BOOL, "ExecuteEveryFrame", vec![0; 4])
            .linked(F32, "Frame", get, 0)
            .constant(STR, "AnimationName", anim)
            .constant(STR, "ScreenName", screen),
    )
}

pub fn patch(raw: &[u8], pins: &BM<&'static str, Badge>) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let (root, at): (usize, usize) = open_spot(&a)?;
    let mut shows: Vec<usize> = Vec::with_capacity(pins.len());
    for (pin, badge) in pins {
        shows.push(add_badge(&mut a, pin, *badge)?);
    }
    let mut chain: Spec = Spec::composite(SEQUENTIAL, "ootrr-map#badges")
        .prop(S32, "BusyPolicy", vec![0; 4])
        .prop(S32, "NumLoop", vec![0; 4])
        .prop(S32, "PlayPolicy", vec![0; 4])
        .prop(S32, "ResultPolicy", vec![0; 4])
        .prop(BOOL, "IsDelayJudge", vec![0; 4])
        .prop(BOOL, "IsLoop", vec![0; 4])
        .prop(BOOL, "IsUpdateNextInFrame", 1u32.to_le_bytes().to_vec());
    for s in shows {
        chain = chain.kid(s, "");
    }
    let node: usize = a.add_node(&chain)?;
    let b: u32 = a.pool.add("");
    a.params[root].add_plug(2, at, Plug { a: node as u32, b, extra: Vec::new() })?;
    check_and_write(&a, "map badges")
}
