use crate::error::{Error as E, Res};
use crate::flair::buil::{self, NullPaneSpec as Nps, PaneView as Pv, PictureSpec as Pic, VisAnimSpec as Vas};
use crate::flair::hud;
use crate::map_tracker::layout::{region_group_shift, LOCATION_BUIL};
use crate::sarc::{self, Entry};

pub const READY_RGBA: &[u8] = include_bytes!("assets/gold_compass.rgba");
pub const LOCKED_RGBA: &[u8] = include_bytes!("assets/grey_compass.rgba");
pub const CLEARED_RGBA: &[u8] = include_bytes!("assets/cleared_compass.rgba");

pub const MAP_MENU_BUIL: &str = "MapMenu_00.buil";
pub const READY_PANE: (&str, u64) = ("P_IconBase_00", 0xaa2d30e423338546);
pub const LOCKED_PANE: (&str, u64) = ("P_IconBase_01", 0x5e4129c37e50f1a7);
pub const CLEARED_PANE: (&str, u64) = ("P_IconBase_02", 0xdc825fe266ddedef);
pub const READY_ANIM: (&str, u64) = ("IsGlassTruth", 0x8331c8259591a4aa);
pub const LOCKED_ANIM: (&str, u64) = ("IsSurfacing", 0x3bcf2d2d2449ae87);
pub const CLEARED_ANIM: (&str, u64) = ("IsBlinkOn", 0x4ec2925687175ea1);
pub const LOCAL_ANIM: (&str, u64) = ("LocationVisible", 0xc24b1a137e0d0bbf);
const LOCAL_PANES: [&str; 2] = ["N_PatternField_00", "N_PatternDungeonMini_01"];

type Named = (&'static str, u64);

const BADGES: [(Named, Named, usize); 3] =
    [(READY_PANE, READY_ANIM, hud::COMPASS_READY_CY), (LOCKED_PANE, LOCKED_ANIM, hud::COMPASS_LOCKED_CY), (CLEARED_PANE, CLEARED_ANIM, hud::COMPASS_CLEARED_CY)];

pub(crate) const MENU_TEMPLATE: &str = "P_ReplaceField_00";
const DUNGEON_PANE: &str = "N_Dungeon_00";
const DUNGEON_IDX: usize = 27;
pub(crate) const DUNGEON_CHAIN: [(&str, Named); 7] = [
    ("N_InOut_00", ("N_InOut_01", 0x134c1544ea392ef2)),
    ("N_EventEndIn_00", ("N_Pos_00", 0x0de1fda983bcd164)),
    ("N_MenuIn_00", ("N_Pos_01", 0x07bebe4963e12538)),
    ("N_InChallenge_00", ("N_Position_00", 0xbbbeede29fcda722)),
    ("N_LocalMap_00", ("N_Scale_00", 0xcb5ece3edd70b103)),
    ("N_LocalMapContents_00", ("N_Icon_00", 0x2289ad7ffc0b4b04)),
    (DUNGEON_PANE, ("N_IconPos_00", 0xa82c8d6b0faeb3e7)),
];

const BADGE_WH: (f32, f32) = (135.0, 135.0);
const REGION_POS: (f32, f32) = (60.0, 0.0);
const SINGLE_PILL_SHIFT_X: f32 = 130.0;
const DUNGEON_POS: (f32, f32) = (-1780.0, 695.0);
const COPIES: usize = 4;

struct Host<'a> {
    picture: &'a str,
    anim: &'a str,
    ancestors: &'a [usize],
    pos: (f32, f32),
}

fn idx32(n: usize) -> Res<u32> {
    u32::try_from(n).map_err(|_| E::Format("compass tracker: pane index overflow"))
}

fn has_badges(raw: &[u8]) -> Res<bool> {
    Ok(buil::pane_names(raw)?.iter().any(|n| n == READY_PANE.0))
}

fn add_badges(raw: &[u8], h: &Host) -> Res<Vec<u8>> {
    let parent: usize = *h.ancestors.last().ok_or(E::Format("compass tracker: a badge needs a parent"))?;
    let mut out: Vec<u8> = raw.to_vec();
    for ((name, hash), _, cy) in BADGES {
        let (uv_scale, uv_offset): ((f32, f32), (f32, f32)) = hud::icon_uv(hud::COMPASS_BADGE_X, cy);
        let spec: Pic = Pic {
            template: h.picture,
            name,
            hash,
            parent: idx32(parent)?,
            ancestors: h.ancestors,
            pos: h.pos,
            wh: BADGE_WH,
            tex: hud::TEX_NAME,
            uv_scale,
            uv_offset,
            color_mode: hud::ICON_COLOR_MODE,
        };
        out = buil::append_picture(&out, &spec)?;
        buil::set_pane_visible(&mut out, name, false)?;
    }
    for ((pane, _), (name, hash), _) in BADGES {
        let pane_idx: usize = buil::pane_view(&out, pane)?.idx;
        out = buil::append_visibility_anim(&out, &Vas { template: h.anim, name, hash, pane_idx })?;
    }
    Ok(out)
}

pub fn patch_location(raw: &[u8]) -> Res<Vec<u8>> {
    if has_badges(raw)? {
        return Ok(raw.to_vec());
    }
    let (grouped, group): (Vec<u8>, usize) = region_group_shift(raw, SINGLE_PILL_SHIFT_X)?;
    add_badges(&grouped, &Host { picture: "P_TMelodyIconBG_00", anim: "IsPlayer", ancestors: &[0, 1, group], pos: REGION_POS })
}

fn follow(raw: &[u8], like: &str, pane_idx: usize) -> Res<Vec<u8>> {
    let like_idx: usize = buil::pane_view(raw, like)?.idx;
    let mut out: Vec<u8> = raw.to_vec();
    for anim in buil::anim_names(raw)? {
        for target in buil::anim_targets(raw, &anim)? {
            let Some((idx, kind)): Option<(usize, u8)> = buil::pane_of_target(&target) else { continue };
            if idx == like_idx {
                out = buil::append_anim_target(&out, &anim, like, kind, pane_idx)?;
            }
        }
    }
    Ok(out)
}

pub fn patch_map_menu(raw: &[u8]) -> Res<Vec<u8>> {
    if has_badges(raw)? {
        return Ok(raw.to_vec());
    }
    if buil::pane_view(raw, DUNGEON_PANE)?.idx != DUNGEON_IDX {
        return Err(E::Format("compass tracker: N_Dungeon_00 is not pane 27 of the map menu"));
    }
    let mut out: Vec<u8> = raw.to_vec();
    let mut ancestors: Vec<usize> = vec![0];
    let mut above: usize = 0;
    for (like, (name, hash)) in DUNGEON_CHAIN {
        let from: Pv = buil::pane_view(raw, like)?;
        if from.parent as usize != above || from.scale != (1.0, 1.0) {
            return Err(E::Msg(format!("compass tracker: {like} is not where the map menu had it")));
        }
        let pane_idx: usize = buil::pane_names(&out)?.len();
        let parent: usize = *ancestors.last().ok_or(E::Format("compass tracker: a pane needs a parent"))?;
        out = buil::append_null_pane(&out, &Nps { template: like, name, hash, parent: idx32(parent)?, ancestors: &ancestors, pos: from.pos })?;
        out = follow(&out, like, pane_idx)?;
        ancestors.push(pane_idx);
        above = from.idx;
    }
    out = add_badges(&out, &Host { picture: MENU_TEMPLATE, anim: "IsCollectVisible", ancestors: &ancestors, pos: DUNGEON_POS })?;
    add_local_gate(&out)
}

fn add_local_gate(raw: &[u8]) -> Res<Vec<u8>> {
    let [ground, icons]: [&str; 2] = LOCAL_PANES;
    let (name, hash): Named = LOCAL_ANIM;
    let out: Vec<u8> = buil::append_visibility_anim(raw, &Vas { template: "IsCollectVisible", name, hash, pane_idx: buil::pane_view(raw, ground)?.idx })?;
    buil::append_anim_target(&out, name, ground, buil::VIS_TARGET, buil::pane_view(raw, icons)?.idx)
}

pub fn patch_blarc(raw: &[u8]) -> Res<Vec<u8>> {
    if raw.get(6..8) != Some([0xff, 0xfe].as_slice()) {
        return Err(E::Format("compass tracker: the layout archive is not little-endian SARC"));
    }
    let key: u32 = buil::sarc_hash_key(raw)?;
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    let mut counts: [usize; 3] = [0; 3];
    for e in es.iter_mut() {
        let (slot, updated): (usize, Vec<u8>) = match e.name.as_str() {
            hud::BUIL_NAME => (0, hud::patch_buil(&e.data)?),
            LOCATION_BUIL => (1, patch_location(&e.data)?),
            MAP_MENU_BUIL => (2, patch_map_menu(&e.data)?),
            _ => continue,
        };
        e.data = updated;
        counts[slot] += 1;
    }
    for (name, n) in [hud::BUIL_NAME, LOCATION_BUIL, MAP_MENU_BUIL].into_iter().zip(counts) {
        if n != COPIES {
            return Err(E::Msg(format!("compass tracker: expected {COPIES} copies of {name}, found {n}")));
        }
    }
    buil::write_sarc_aligned(&es, key, 16, 16)
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeSet as BS, HashSet as HS};
    use std::path::PathBuf as PB;

    use super::*;
    use crate::flair::buil::PictureView as Picv;
    use crate::map_tracker::layout as hints;
    use crate::romfs::Romfs;

    type Spot = (f32, f32);

    fn on_screen(d: &[u8], name: &str) -> Spot {
        let names: Vec<String> = buil::pane_names(d).unwrap();
        let mut v: Pv = buil::pane_view(d, name).unwrap();
        let mut at: Spot = v.pos;
        while v.idx != 0 {
            v = buil::pane_view(d, &names[v.parent as usize]).unwrap();
            at = (at.0 + v.pos.0, at.1 + v.pos.1);
        }
        at
    }

    fn blarc() -> Option<Vec<u8>> {
        let p: PB = ootrr_game::test_romfs::path();
        if !p.join("Pack/ZsDic.pack.zs").is_file() {
            eprintln!("skipped: no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return None;
        }
        Some(Romfs::open(&p).unwrap().read_zs(hud::BLARC_PATH).unwrap())
    }

    fn copies<'a>(es: &'a [Entry], name: &str) -> Vec<&'a [u8]> {
        let out: Vec<&[u8]> = es.iter().filter(|e| e.name == name).map(|e| e.data.as_slice()).collect();
        assert_eq!(out.len(), COPIES, "{name}");
        out
    }

    fn members_are_aligned(raw: &[u8]) {
        let u32_at = |o: usize| -> usize { u32::from_le_bytes(raw[o..o + 4].try_into().unwrap()) as usize };
        let n: usize = usize::from(u16::from_le_bytes(raw[0x1a..0x1c].try_into().unwrap()));
        assert_eq!(u32_at(0x0c) % 16, 0);
        assert!(n > 0 && (0..n).all(|i| u32_at(0x20 + i * 16 + 8) % 16 == 0));
    }

    fn keeps_vanilla(old: &[u8], new: &[u8]) {
        buil::verify_buil(new).unwrap();
        let (was, now): (Vec<String>, Vec<String>) = (buil::pane_names(old).unwrap(), buil::pane_names(new).unwrap());
        assert_eq!(now[..was.len()], was[..]);
        assert_eq!(now.iter().collect::<BS<&String>>().len(), now.len());
        for n in &was {
            let (o, e): (Pv, Pv) = (buil::pane_view(old, n).unwrap(), buil::pane_view(new, n).unwrap());
            assert_eq!(buil::pane_visible(old, n).unwrap(), buil::pane_visible(new, n).unwrap(), "{n}");
            let grown: u32 = if o.end as usize == was.len() && e.end != o.end { now.len() as u32 } else { o.end };
            assert_eq!(e, Pv { end: grown, ..o }, "{n}");
        }
        let (flags, kept): (HS<usize>, HS<usize>) = (buil::material_flag_offs(old).unwrap(), buil::material_flag_offs(new).unwrap());
        assert!(!flags.is_empty() && flags.is_subset(&kept));
        for at in flags {
            assert_eq!(old[at..at + 8], new[at..at + 8], "the shader options at {at:#x} changed");
        }
        let anims: Vec<String> = buil::anim_names(old).unwrap();
        let all: Vec<String> = buil::anim_names(new).unwrap();
        assert_eq!(all[..anims.len()], anims[..]);
        assert_eq!(all.iter().collect::<BS<&String>>().len(), all.len());
        for a in anims {
            let before: Vec<Vec<u8>> = buil::anim_targets(old, &a).unwrap();
            assert_eq!(buil::anim_targets(new, &a).unwrap()[..before.len()], before[..], "{a}");
        }
        for (i, n) in now.iter().enumerate().skip(1) {
            let v: Pv = buil::pane_view(new, n).unwrap();
            let up: Pv = buil::pane_view(new, &now[v.parent as usize]).unwrap();
            assert!(up.idx < i && v.end <= up.end, "{n} is not inside {}", now[up.idx]);
        }
    }

    fn badges_are_hidden_until_their_animation(d: &[u8], parent: usize, pos: (f32, f32)) {
        for ((pane, _), (anim, _), cy) in BADGES {
            let v: Picv = buil::picture_view(d, pane).unwrap();
            assert_eq!((v.pane.parent as usize, v.pane.pos, v.pane.wh, v.pane.scale), (parent, pos, (135.0, 135.0), (1.0, 1.0)), "{pane}");
            assert_eq!((v.tex.as_str(), v.color_mode), (hud::TEX_NAME, hud::ICON_COLOR_MODE));
            let (_, at): ((f32, f32), (f32, f32)) = hud::icon_uv(hud::COMPASS_BADGE_X, cy);
            assert!((v.uv_offset.0 - at.0).abs() < 1e-4 && (v.uv_offset.1 - at.1).abs() < 1e-4, "{pane}");
            assert!(v.uv_offset.0 + v.uv_scale.0 <= 1.0 && v.uv_offset.1 + v.uv_scale.1 <= 1.0, "{pane}");
            assert!(!buil::pane_visible(d, pane).unwrap(), "{pane}");
            assert_eq!(buil::anim_targets(d, anim).unwrap(), vec![buil::pane_anim_target(v.pane.idx, buil::VIS_TARGET).unwrap().to_vec()]);
            let keys: Vec<(f32, f32)> = buil::visibility_keys(d, anim).unwrap();
            assert_eq!((keys.first(), keys.last()), (Some(&(0.0, 0.0)), Some(&(1.0, 1.0))), "{anim}");
        }
    }

    fn cuts_apart(d: &[u8], panes: &[&str]) {
        let cuts: Vec<Picv> = panes.iter().map(|p| buil::picture_view(d, p).unwrap()).collect();
        for (i, a) in cuts.iter().enumerate() {
            for b in &cuts[i + 1..] {
                let apart = |ao: f32, asz: f32, bo: f32, bsz: f32| -> bool { ao + asz <= bo + 1e-5 || bo + bsz <= ao + 1e-5 };
                assert!(
                    apart(a.uv_offset.0, a.uv_scale.0, b.uv_offset.0, b.uv_scale.0) || apart(a.uv_offset.1, a.uv_scale.1, b.uv_offset.1, b.uv_scale.1),
                    "two badges cut the same part of the sheet"
                );
            }
        }
    }

    #[test]
    fn feat_the_three_badges_are_different_square_pictures() {
        let all: [&[u8]; 3] = [READY_RGBA, LOCKED_RGBA, CLEARED_RGBA];
        assert!(all.iter().all(|b| b.len() == 64 * 64 * 4));
        assert_eq!(all.iter().collect::<BS<&&[u8]>>().len(), 3);
    }

    #[test]
    fn feat_real_romfs_hint_and_compass_badges_share_the_layouts_in_every_combination() {
        let Some(raw) = blarc() else { return };
        let old: Vec<Entry> = sarc::parse(&raw).unwrap();
        for (hinted, compassed) in [(false, false), (true, false), (false, true), (true, true)] {
            let mut out: Vec<u8> = raw.clone();
            if hinted {
                out = hints::patch_blarc(&out).unwrap();
            }
            if compassed {
                out = patch_blarc(&out).unwrap();
                assert!(patch_blarc(&out).unwrap() == out, "a second patch changed the archive");
            }
            members_are_aligned(&out);
            let new: Vec<Entry> = sarc::parse(&out).unwrap();
            assert_eq!(old.len(), new.len());
            for (o, e) in old.iter().zip(&new) {
                assert_eq!(o.name, e.name);
                let touched: bool = match e.name.as_str() {
                    hud::BUIL_NAME | LOCATION_BUIL => hinted || compassed,
                    MAP_MENU_BUIL => compassed,
                    _ => false,
                };
                assert_eq!(o.data != e.data, touched, "{} hints {hinted} compasses {compassed}", e.name);
            }
            for name in [LOCATION_BUIL, MAP_MENU_BUIL] {
                for (o, e) in copies(&old, name).into_iter().zip(copies(&new, name)) {
                    keeps_vanilla(o, e);
                }
            }
            for d in copies(&new, LOCATION_BUIL) {
                let group: Option<Pv> = buil::pane_view(d, hints::GROUP_PANE.0).ok();
                assert_eq!(group.is_some(), hinted || compassed);
                let Some(g) = group else { continue };
                assert_eq!((g.parent, g.pos), (1, (0.0, -92.0)));
                let mut shown: Vec<&str> = Vec::new();
                if compassed {
                    badges_are_hidden_until_their_animation(d, g.idx, (60.0, 0.0));
                    shown.extend(BADGES.map(|b| b.0 .0));
                }
                if hinted {
                    let v: Pv = buil::pane_view(d, hints::HERO_PANE.0).unwrap();
                    assert_eq!((v.parent as usize, v.pos), (g.idx, (195.0, 0.0)));
                    assert!(REGION_POS.0 + BADGE_WH.0 / 2.0 <= v.pos.0 - v.wh.0 / 2.0);
                    shown.extend([hints::HERO_PANE.0, hints::FOOL_PANE.0]);
                }
                cuts_apart(d, &shown);
            }
        }
    }

    #[test]
    fn feat_real_romfs_the_region_box_takes_hint_and_compass_badges_in_either_order() {
        let Some(raw) = blarc() else { return };
        let es: Vec<Entry> = sarc::parse(&raw).unwrap();
        for d in copies(&es, LOCATION_BUIL) {
            let first: Vec<u8> = patch_location(&hints::patch_location(d).unwrap()).unwrap();
            let last: Vec<u8> = hints::patch_location(&patch_location(d).unwrap()).unwrap();
            let set = |b: &[u8]| -> BS<String> { buil::pane_names(b).unwrap().into_iter().chain(buil::anim_names(b).unwrap()).collect() };
            assert_eq!(set(&first), set(&last));
            for b in [&first, &last] {
                keeps_vanilla(d, b);
                let group: Pv = buil::pane_view(b, hints::GROUP_PANE.0).unwrap();
                assert_eq!(group.end as usize, group.idx + 6);
                badges_are_hidden_until_their_animation(b, group.idx, (60.0, 0.0));
            }
        }
    }

    #[test]
    fn feat_real_romfs_the_local_map_gate_hides_the_ground_and_its_icons_only() {
        let Some(raw) = blarc() else { return };
        let es: Vec<Entry> = sarc::parse(&raw).unwrap();
        for d in copies(&es, MAP_MENU_BUIL) {
            let out: Vec<u8> = patch_map_menu(d).unwrap();
            let names: Vec<String> = buil::pane_names(d).unwrap();
            let driven: Vec<(usize, u8)> = buil::anim_targets(&out, LOCAL_ANIM.0).unwrap().iter().map(|t| buil::pane_of_target(t).unwrap()).collect();
            assert_eq!(driven, LOCAL_PANES.map(|p| (buil::pane_view(d, p).unwrap().idx, buil::VIS_TARGET)));
            let curves: Vec<u64> = buil::anim_curves(&out, LOCAL_ANIM.0).unwrap();
            assert_eq!(curves.len(), 2);
            for c in curves {
                assert_eq!(buil::curve_keys(&out, c as usize).unwrap(), [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)]);
            }
            let hidden: Vec<&str> = LOCAL_PANES.iter().flat_map(|p| buil::pane_view(d, p).map(|v| &names[v.idx..v.end as usize]).unwrap()).map(String::as_str).collect();
            assert_eq!(hidden, ["N_PatternField_00", "P_ReplaceField_00", "N_PatternDungeonMini_01", "S_MapIcon_00", "Pa_MapIcon_00"]);
            for kept in ["N_Field_00", "N_WorldMapPict_00", "P_PicField_00", "Pa_Guide_01", "N_Dungeon_00", "T_MapTitle_00", "Pa_HeartPeace_00", "N_MiniMap_00", "Pa_WorldMap_00", "P_MapBase_00"] {
                assert!(names.iter().any(|n| n == kept) && !hidden.contains(&kept), "{kept}");
            }
            for pane in LOCAL_PANES {
                assert!(buil::pane_visible(&out, pane).unwrap(), "{pane} is hidden before its animation runs");
                let own: (usize, u8) = (buil::pane_view(d, pane).unwrap().idx, buil::VIS_TARGET);
                for anim in buil::anim_names(d).unwrap() {
                    assert!(buil::anim_targets(d, &anim).unwrap().iter().all(|t| buil::pane_of_target(t) != Some(own)), "{anim} also shows and hides {pane}");
                }
            }
        }
    }

    #[test]
    fn feat_real_romfs_the_dungeon_map_badge_moves_fades_and_hides_with_the_dungeon_map() {
        let Some(raw) = blarc() else { return };
        let es: Vec<Entry> = sarc::parse(&raw).unwrap();
        for d in copies(&es, MAP_MENU_BUIL) {
            let first: usize = buil::pane_names(d).unwrap().len();
            let out: Vec<u8> = patch_map_menu(d).unwrap();
            for water in ["P_WaterLevel_00", "P_WaterLevel_01"] {
                assert_eq!([d, &out].map(|b| buil::material_flags(b, water).unwrap()), [0x1c100; 2], "{water}");
            }
            keeps_vanilla(d, &out);
            assert_eq!(buil::pane_names(&out).unwrap().len(), first + DUNGEON_CHAIN.len() + BADGES.len());
            assert_eq!(DUNGEON_CHAIN.map(|(like, _)| buil::pane_view(d, like).unwrap().idx), [12, 13, 14, 15, 16, 20, DUNGEON_IDX]);
            let mut mirrored: BS<(String, String, u8)> = BS::new();
            for (k, (like, (name, _))) in DUNGEON_CHAIN.into_iter().enumerate() {
                let (from, to): (Pv, Pv) = (buil::pane_view(d, like).unwrap(), buil::pane_view(&out, name).unwrap());
                assert_eq!((to.idx, to.parent as usize, to.pos), (first + k, if k == 0 { 0 } else { first + k - 1 }, from.pos), "{name}");
                assert_eq!(buil::pane_visible(&out, name).unwrap(), buil::pane_visible(d, like).unwrap(), "{name}");
                for anim in buil::anim_names(&out).unwrap() {
                    let ts: Vec<(usize, u8)> = buil::anim_targets(&out, &anim).unwrap().iter().filter_map(|t| buil::pane_of_target(t)).collect();
                    let kinds = |idx: usize| -> Vec<u8> { ts.iter().filter(|t| t.0 == idx).map(|t| t.1).collect() };
                    assert_eq!(kinds(from.idx), kinds(to.idx), "{anim} drives {like} and {name} differently");
                    mirrored.extend(kinds(to.idx).into_iter().map(|kind| (anim.clone(), like.to_string(), kind)));
                }
            }
            let has = |anim: &str, like: &str, kind: u8| -> bool { mirrored.contains(&(anim.to_string(), like.to_string(), kind)) };
            assert!(has("MapType", DUNGEON_PANE, buil::VIS_TARGET), "the badge would stay on field maps");
            assert!(has("ChangeToWorld", "N_LocalMapContents_00", 4), "the badge would stay over the world map");
            assert!(has("MapIn", "N_InOut_00", 4) && has("MenuIn", "N_MenuIn_00", 4));
            badges_are_hidden_until_their_animation(&out, first + DUNGEON_CHAIN.len() - 1, (-1780.0, 695.0));
            cuts_apart(&out, &BADGES.map(|b| b.0 .0));
            let (title, line, badge): (Spot, Spot, Spot) = (on_screen(&out, "T_MapTitle_00"), on_screen(&out, "P_MapTitleLine"), on_screen(&out, READY_PANE.0));
            assert_eq!(badge, (-1780.0, 695.0));
            assert_eq!(title, (-1702.0, 640.0));
            assert_eq!(line, (-1782.0, 592.0));
        }
    }
}
