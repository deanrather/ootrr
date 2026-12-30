use crate::error::{Error as E, Res};
use crate::flair::buil::{self, NullPaneSpec as Nps, PictureSpec as Pic, VisAnimSpec as Vas};
use crate::flair::hud;
use crate::map_tracker::Badge;
use crate::sarc::{self, Entry};

pub const LOCATION_BUIL: &str = "PaMapLocationBtn_00.buil";
pub const GROUP_PANE: (&str, u64) = ("N_InOut_00", 0x9794f522c0e1971b);
pub const HERO_PANE: (&str, u64) = ("P_Icon_01", 0x196ea1ef5d79f285);
pub const FOOL_PANE: (&str, u64) = ("P_Icon_02", 0x8d3de810f8012958);
const HERO_ANIM: (&str, u64) = ("IsTitleMenu", 0x5beed1ac1a2d0c54);
const FOOL_ANIM: (&str, u64) = ("IsVisibleInfo", 0x899e2ddeab88689e);
const ALL_PANE: &str = "N_All_00";
const ALL_IDX: usize = 1;
const COLLECT_PANE: &str = "N_Collect_00";
const MOVE_ANIM: &str = "Variation";
const ICON_TEMPLATE: &str = "P_TMelodyIconBG_00";
const ANIM_TEMPLATE: &str = "IsPlayer";
const GROUP_POS: (f32, f32) = (0.0, -92.0);
const ICON_POS: (f32, f32) = (195.0, 0.0);
const ICON_WH: (f32, f32) = (135.0, 135.0);
const COPIES: usize = 4;

pub fn anim_of(b: Badge) -> &'static str {
    match b {
        Badge::Hero => HERO_ANIM.0,
        Badge::Fool => FOOL_ANIM.0,
    }
}

pub fn patch_location(raw: &[u8]) -> Res<Vec<u8>> {
    if buil::pane_view(raw, ALL_PANE)?.idx != ALL_IDX {
        return Err(E::Format("map tracker: the region box does not start with N_All_00"));
    }
    let group: usize = buil::pane_names(raw)?.len();
    let parent: u32 = u32::try_from(group).map_err(|_| E::Format("map tracker: pane index overflow"))?;
    let mut out: Vec<u8> = buil::append_null_pane(
        raw,
        &Nps { template: ALL_PANE, name: GROUP_PANE.0, hash: GROUP_PANE.1, parent: ALL_IDX as u32, ancestors: &[0, ALL_IDX], pos: GROUP_POS },
    )?;
    out = buil::append_anim_target(&out, MOVE_ANIM, COLLECT_PANE, buil::MOVE_Y_TARGET, group)?;
    for ((name, hash), cy) in [(HERO_PANE, hud::MAP_WOTH_CY), (FOOL_PANE, hud::MAP_FOOL_CY)] {
        let (uv_scale, uv_offset): ((f32, f32), (f32, f32)) = hud::icon_uv(hud::MAP_BADGE_X, cy);
        let spec: Pic = Pic {
            template: ICON_TEMPLATE,
            name,
            hash,
            parent,
            ancestors: &[0, ALL_IDX, group],
            pos: ICON_POS,
            wh: ICON_WH,
            tex: hud::TEX_NAME,
            uv_scale,
            uv_offset,
            color_mode: hud::ICON_COLOR_MODE,
        };
        out = buil::append_picture(&out, &spec)?;
        buil::set_pane_visible(&mut out, name, false)?;
    }
    for ((name, hash), pane) in [(HERO_ANIM, HERO_PANE.0), (FOOL_ANIM, FOOL_PANE.0)] {
        let pane_idx: usize = buil::pane_view(&out, pane)?.idx;
        out = buil::append_visibility_anim(&out, &Vas { template: ANIM_TEMPLATE, name, hash, pane_idx })?;
    }
    Ok(out)
}

pub fn patch_blarc(raw: &[u8]) -> Res<Vec<u8>> {
    if raw.get(6..8) != Some([0xff, 0xfe].as_slice()) {
        return Err(E::Format("map tracker: the layout archive is not little-endian SARC"));
    }
    let key: u32 = buil::sarc_hash_key(raw)?;
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    let mut counts: [usize; 2] = [0; 2];
    for e in es.iter_mut() {
        let (slot, updated): (usize, Vec<u8>) = match e.name.as_str() {
            hud::BUIL_NAME => (0, hud::patch_buil(&e.data)?),
            LOCATION_BUIL => (1, patch_location(&e.data)?),
            _ => continue,
        };
        e.data = updated;
        counts[slot] += 1;
    }
    for (name, n) in [hud::BUIL_NAME, LOCATION_BUIL].into_iter().zip(counts) {
        if n != COPIES {
            return Err(E::Msg(format!("map tracker: expected {COPIES} copies of {name}, found {n}")));
        }
    }
    buil::write_sarc_aligned(&es, key, 16, 16)
}
