use std::collections::BTreeMap as BM;
use std::path::Path as P;

use crate::error::{Error as E, Res};
use crate::flair::{edit_zs, hud};
use crate::map_tracker::menu::MAP_AINB;
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::staging::{edit_staged, Out};

pub mod layout;
pub mod menu;
pub mod plan;
pub mod stamp;

pub use plan::{plan_areas, CheckFlag, Input, StampKind, TrackedCheck};

pub const MAP_ROOM: u32 = 0x10000;

pub fn stage(rf: &mut Romfs, work: &P, outs: &mut Vec<Out>, areas: &BM<&'static str, Vec<TrackedCheck>>) -> Res<()> {
    hud::stage_bntx(rf, work, outs)?;
    edit_zs(rf, work, outs, hud::BLARC_PATH, layout::patch_blarc)?;
    edit_staged(rf, outs, work, MAP_AINB, false, |raw: &[u8]| menu::patch(raw, areas))
}

pub fn budget(t: &mut Rst) -> Res<()> {
    let now: u32 = t.get(MAP_AINB).ok_or(E::Format("compass tracker: the map graph has no size entry"))?;
    let room: u32 = now.checked_add(MAP_ROOM).ok_or(E::Format("compass tracker: the map graph is too large"))?;
    t.set_size(MAP_AINB, room)?;
    Ok(())
}
