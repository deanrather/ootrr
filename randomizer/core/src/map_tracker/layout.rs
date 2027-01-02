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
const ICON_TEMPLATE: &str = "P_TMelodyIconBG_00";
const ANIM_TEMPLATE: &str = "IsPlayer";
const GROUP_POS: (f32, f32) = (0.0, -92.0);
const COLLECT_ANIM: &str = "IsCollectItem";
const COLLECT_PANE: &str = "W_CollectBG_00";
const COLLECT_SHIFT_X: f32 = 215.0;
const ICON_POS: (f32, f32) = (195.0, 0.0);
const ICON_WH: (f32, f32) = (135.0, 135.0);
const COPIES: usize = 4;

pub fn anim_of(b: Badge) -> &'static str {
    match b {
        Badge::Hero => HERO_ANIM.0,
        Badge::Fool => FOOL_ANIM.0,
    }
}

pub fn region_group(raw: &[u8]) -> Res<(Vec<u8>, usize)> {
    if buil::pane_view(raw, ALL_PANE)?.idx != ALL_IDX {
        return Err(E::Format("map tracker: the region box does not start with N_All_00"));
    }
    let names: Vec<String> = buil::pane_names(raw)?;
    if let Some(group) = names.iter().position(|n| n == GROUP_PANE.0) {
        return Ok((raw.to_vec(), group));
    }
    let group: usize = names.len();
    let spec: Nps = Nps { template: ALL_PANE, name: GROUP_PANE.0, hash: GROUP_PANE.1, parent: ALL_IDX as u32, ancestors: &[0, ALL_IDX], pos: GROUP_POS };
    let out: Vec<u8> = buil::append_null_pane(raw, &spec)?;
    Ok((buil::append_move_x_target(&out, COLLECT_ANIM, COLLECT_PANE, group, COLLECT_SHIFT_X)?, group))
}

pub fn region_group_shift(raw: &[u8], shift_x: f32) -> Res<(Vec<u8>, usize)> {
    let (out, group): (Vec<u8>, usize) = region_group(raw)?;
    Ok((buil::set_move_x_target(&out, COLLECT_ANIM, group, shift_x)?, group))
}

pub fn patch_location(raw: &[u8]) -> Res<Vec<u8>> {
    let (mut out, group): (Vec<u8>, usize) = region_group(raw)?;
    let parent: u32 = u32::try_from(group).map_err(|_| E::Format("map tracker: pane index overflow"))?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flair::buil::TargetView;
    use crate::map_tracker::tests::romfs;

    #[test]
    fn feat_real_romfs_the_badges_move_right_while_the_region_shows_a_counter() {
        let Some(mut rf) = romfs() else { return };
        let old: Vec<Entry> = sarc::parse(&rf.read_zs(hud::BLARC_PATH).unwrap()).unwrap();
        let mut copies: usize = 0;
        for e in old.iter().filter(|e| e.name == LOCATION_BUIL) {
            let src: &[u8] = &e.data;
            let (grouped, group): (Vec<u8>, usize) = region_group(src).unwrap();
            let want: TargetView = TargetView {
                target: buil::pane_anim_target(group, buil::MOVE_X_TARGET).unwrap().to_vec(),
                prop: 0x0e,
                curves: 1,
                mode: 0,
                span: 215.0,
                frames: vec![0.0, 1.0, 1.0],
                values: vec![0.0, 0.0, 0.0, 0.0, 215.0, 0.0],
            };
            assert_eq!(buil::pane_view(&grouped, GROUP_PANE.0).unwrap().pos, (0.0, -92.0));
            assert_eq!(region_group(&grouped).unwrap(), (grouped.clone(), group));
            let out: Vec<u8> = patch_location(src).unwrap();
            assert_eq!(patch_location(&grouped).unwrap(), out);
            assert_eq!(region_group(&out).unwrap(), (out.clone(), group));
            assert!(patch_location(&out).is_err());
            for d in [&grouped, &out] {
                buil::verify_buil(d).unwrap();
                let mut now: Vec<TargetView> = buil::target_views(d, COLLECT_ANIM).unwrap();
                assert_eq!(now.pop().as_ref(), Some(&want));
                assert_eq!(now, buil::target_views(src, COLLECT_ANIM).unwrap());
                for a in buil::anim_names(src).unwrap().iter().filter(|a| a.as_str() != COLLECT_ANIM) {
                    assert_eq!(buil::target_views(d, a).unwrap(), buil::target_views(src, a).unwrap(), "{a}");
                }
                assert_eq!(buil::material_words(src).unwrap()[..], buil::material_words(d).unwrap()[..buil::material_words(src).unwrap().len()]);
                let names: Vec<String> = buil::pane_names(src).unwrap();
                assert_eq!(buil::pane_names(d).unwrap()[..names.len()], names[..]);
                for (i, p) in names.iter().enumerate() {
                    let (mut was, now): (Vec<u8>, Vec<u8>) = (buil::pane_bytes(src, p).unwrap(), buil::pane_bytes(d, p).unwrap());
                    if i <= ALL_IDX {
                        was[0x34..0x38].copy_from_slice(&now[0x34..0x38]);
                    }
                    assert_eq!(now, was, "{p}");
                }
            }
            copies += 1;
        }
        assert_eq!(copies, COPIES);
    }
}
