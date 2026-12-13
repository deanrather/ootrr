use std::fs;
use std::path::{Path as P, PathBuf as PB};

use ootrr_cosmetics::title_logo;
use ootrr_game::tex::astc::encode::{self, Shape};
use ootrr_game::tex::astc::recolor::Tables;
use ootrr_game::tex::image::Img;
use ootrr_game::tex::{bntx, swizzle};

use crate::error::{Error as E, Res};
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::staging::Out;

pub const BLARC_PATH: &str = "UI/Layout2Archive/Common.Product.100.Nin_Ounce_NVN2.blarc.zs";
pub const BNTX_PATH: &str = "UI/Layout2Archive/Common.Product.100.Nin_Ounce_NVN2.bntx.zs";
pub const BUIL_NAME: &str = "PaItemBtn_00.buil";
pub const PLAYER_STATUS_BUIL: &str = "PlayerStatus_00.buil";
pub const MENU_OVERLAY_BUIL: &str = "MenuOverlay_00.buil";
pub const STAFF_ROLL_END_BUIL: &str = "StaffRollEnd_00.buil";
pub const TEX_NAME: &str = "SelectItemBase_00";
pub const PAUSE_TEX_NAME: &str = "MenuHeader_00";
pub const END_TEX_NAME: &str = "StaffRollEndFade_00";

const VANILLA_SIZE: f32 = 380.0;
const EXTENDED_W: f32 = 570.0;
const EXTENDED_X: f32 = 95.0;
const EXPECTED_BUIL_COPIES: usize = 4;

const BUIL_F32_EDITS: [(usize, f32, f32); 2] = [
    (0x82c, 0.0, EXTENDED_X),
    (0x83c, VANILLA_SIZE, EXTENDED_W),
];
const BUIL_U32_EDITS: [(usize, u32, u32); 2] = [
    (0xf40, 5, 1),
    (0xf44, 6, 0),
];

const PLAYER_STATUS_FONT_OFF: usize = 0x6805;
const PLAYER_STATUS_FONT_OLD: &[u8; 12] = b"External_00\0";
const PLAYER_STATUS_FONT_NEW: &[u8; 12] = b"Number\0\0\0\0\0\0";
const PLAYER_STATUS_F32_EDITS: [(usize, f32, f32); 5] = [
    (0x1d18, 113.0, 90.0),
    (0x1d1c, 113.0, 90.0),
    (0x0a70, 0.0, 208.0),
    (0x0a74, 0.0, -249.0),
    (0x0a80, 175.0, 240.0),
];

const MENU_OVERLAY_U64_EDITS: [(usize, u64, u64); 1] = [
    (0x2200, 0xa20d, 0xa21c),
];
const MENU_OVERLAY_F32_EDITS: [(usize, f32, f32); 5] = [
    (0x2208, 90.0, 58.0),
    (0x220c, 90.0, 58.0),
    (0x0ad4, 990.0, 1820.0),
    (0x0ad8, 2.0, -364.0),
    (0x0ae4, 108.0, 220.0),
];

const STAFF_ROLL_END_U32_EDITS: [(usize, u32, u32); 2] = [
    (0x0b78, 0x001c48b1, 0x001c4bb1),
    (0x0b90, 2, 1),
];

const BC4_UNORM: u32 = 0x1d01;
const COMP_GRAY: [u8; 4] = [2, 2, 2, 5];
const COMP_RGBA: [u8; 4] = [2, 3, 4, 5];
const BLACK_LIN: f32 = 0.0176;

const ICON_SRC: usize = 64;
const ICON_SIZE: usize = 36;
const ICON_GAP: usize = 2;
const DIGIT_SRC_W: usize = 36;
const DIGIT_SRC_H: usize = 48;
const DIGIT_STRIDE: usize = DIGIT_SRC_W * DIGIT_SRC_H * 4;
const DIGIT_DRAW_W: usize = 22;
const DIGIT_DRAW_H: usize = 30;
const DIGIT_ADV: usize = 18;
const PLAY_ROW_1_Y: usize = 62;
const PLAY_ROW_2_Y: usize = 126;
const PLAY_ROW_3_Y: usize = 190;
const BADGE_X: usize = 234;

const PAUSE_BOX_X: usize = 2112;
const PAUSE_BOX_Y: usize = 268;
const PAUSE_BOX_W: usize = 420;
const PAUSE_BOX_H: usize = 56;
const PAUSE_ICON_SIZE: usize = 40;
const PAUSE_ICON_GAP: usize = 2;
const PAUSE_DIGIT_W: usize = 26;
const PAUSE_DIGIT_H: usize = 36;
const PAUSE_DIGIT_ADV: usize = 21;
const PAUSE_ITEM_GAP: usize = 14;
const PAUSE_SKULL_X: usize = 300;

const END_W: usize = 1280;
const END_SRC_H: usize = 720;
const END_DST_H: usize = 360;
const END_GOLD_RGB: [u8; 3] = [204, 185, 91];
const END_ROW_CY: usize = 245;
const END_ICON_W: usize = 44;
const END_ICON_H: usize = 22;
const END_ICON_GAP: usize = 4;
const END_DIGIT_W: usize = 26;
const END_DIGIT_H: usize = 17;
const END_DIGIT_ADV: usize = 22;
const END_ITEM_GAP: usize = 28;

fn virt_canvas_w(w: usize) -> usize {
    (w * 3).div_ceil(2)
}

const DICE_RGBA: &[u8] = include_bytes!("assets/dice.rgba");
const FLAME_RGBA: &[u8] = include_bytes!("assets/flame.rgba");
pub const SKULL_RGBA: &[u8] = include_bytes!("assets/skull.rgba");
const DIGITS_RGBA: &[u8] = include_bytes!("assets/digits_cinzel.rgba");

fn read_u16(b: &[u8], off: usize) -> Res<u16> {
    let s: &[u8] = b.get(off..off + 2).ok_or(E::Format("heat hud: buffer too short for u16"))?;
    Ok(u16::from_le_bytes([s[0], s[1]]))
}

fn read_u32(b: &[u8], off: usize) -> Res<u32> {
    let s: &[u8] = b.get(off..off + 4).ok_or(E::Format("heat hud: buffer too short for u32"))?;
    Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn read_u64(b: &[u8], off: usize) -> Res<u64> {
    let s: &[u8] = b.get(off..off + 8).ok_or(E::Format("heat hud: buffer too short for u64"))?;
    Ok(u64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]))
}

fn read_f32(b: &[u8], off: usize) -> Res<f32> {
    let s: &[u8] = b.get(off..off + 4).ok_or(E::Format("heat hud: PaItemBtn_00.buil too short"))?;
    Ok(f32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn patch_f32s(out: &mut [u8], edits: &[(usize, f32, f32)]) -> Res<()> {
    for &(off, expected, next) in edits {
        let got: f32 = read_f32(out, off)?;
        if (got - expected).abs() > 0.001 {
            return Err(E::Msg(format!("heat hud: unexpected float at {off:#x}: {got} (expected {expected})")));
        }
        out[off..off + 4].copy_from_slice(&next.to_le_bytes());
    }
    Ok(())
}

fn patch_u32s(out: &mut [u8], edits: &[(usize, u32, u32)]) -> Res<()> {
    for &(off, expected, next) in edits {
        let got: u32 = read_u32(out, off)?;
        if got != expected {
            return Err(E::Msg(format!("heat hud: unexpected u32 at {off:#x}: {got:#x} (expected {expected:#x})")));
        }
        out[off..off + 4].copy_from_slice(&next.to_le_bytes());
    }
    Ok(())
}

fn patch_u64s(out: &mut [u8], edits: &[(usize, u64, u64)]) -> Res<()> {
    for &(off, expected, next) in edits {
        let got: u64 = read_u64(out, off)?;
        if got != expected {
            return Err(E::Msg(format!("heat hud: unexpected u64 at {off:#x}: {got:#x} (expected {expected:#x})")));
        }
        out[off..off + 8].copy_from_slice(&next.to_le_bytes());
    }
    Ok(())
}

pub fn patch_buil(raw: &[u8]) -> Res<Vec<u8>> {
    let mut out: Vec<u8> = raw.to_vec();
    patch_f32s(&mut out, &BUIL_F32_EDITS)?;
    patch_u32s(&mut out, &BUIL_U32_EDITS)?;
    Ok(out)
}

pub fn patch_player_status_buil(raw: &[u8]) -> Res<Vec<u8>> {
    let mut out: Vec<u8> = raw.to_vec();
    let end: usize = PLAYER_STATUS_FONT_OFF + PLAYER_STATUS_FONT_OLD.len();
    let cur: &[u8] = out.get(PLAYER_STATUS_FONT_OFF..end).ok_or(E::Format("heat hud: PlayerStatus_00.buil too short"))?;
    if cur != PLAYER_STATUS_FONT_OLD {
        return Err(E::Format("heat hud: unexpected font string in PlayerStatus_00.buil"));
    }
    out[PLAYER_STATUS_FONT_OFF..end].copy_from_slice(PLAYER_STATUS_FONT_NEW);
    patch_f32s(&mut out, &PLAYER_STATUS_F32_EDITS)?;
    Ok(out)
}

pub fn patch_menu_overlay_buil(raw: &[u8]) -> Res<Vec<u8>> {
    let mut out: Vec<u8> = raw.to_vec();
    patch_u64s(&mut out, &MENU_OVERLAY_U64_EDITS)?;
    patch_f32s(&mut out, &MENU_OVERLAY_F32_EDITS)?;
    Ok(out)
}

pub fn patch_staff_roll_end_buil(raw: &[u8]) -> Res<Vec<u8>> {
    let mut out: Vec<u8> = raw.to_vec();
    patch_u32s(&mut out, &STAFF_ROLL_END_U32_EDITS)?;
    Ok(out)
}

pub fn patch_blarc(raw: &[u8]) -> Res<Vec<u8>> {
    if raw.get(6..8) != Some([0xff, 0xfe].as_slice()) {
        return Err(E::Format("heat hud: Common.blarc is not little-endian SARC"));
    }
    let es: Vec<Entry> = sarc::parse(raw)?;
    let sfat: usize = read_u16(raw, 4)? as usize;
    let data: usize = read_u32(raw, 12)? as usize;
    let mut out: Vec<u8> = raw.to_vec();
    let mut counts: [usize; 4] = [0; 4];
    for (i, e) in es.iter().enumerate() {
        let (slot, updated): (usize, Vec<u8>) = match e.name.as_str() {
            BUIL_NAME => (0, patch_buil(&e.data)?),
            PLAYER_STATUS_BUIL => (1, patch_player_status_buil(&e.data)?),
            MENU_OVERLAY_BUIL => (2, patch_menu_overlay_buil(&e.data)?),
            STAFF_ROLL_END_BUIL => (3, patch_staff_roll_end_buil(&e.data)?),
            _ => continue,
        };
        let node: usize = sfat + 12 + i * 16;
        let start: usize = data + read_u32(raw, node + 8)? as usize;
        let end: usize = data + read_u32(raw, node + 12)? as usize;
        if end < start || end - start != e.data.len() {
            return Err(E::Format("heat hud: buil SARC span mismatch"));
        }
        if updated.len() != end - start {
            return Err(E::Format("heat hud: buil length changed"));
        }
        let dst: &mut [u8] = out.get_mut(start..end).ok_or(E::Format("heat hud: buil span out of bounds"))?;
        dst.copy_from_slice(&updated);
        counts[slot] += 1;
    }
    let names: [&str; 4] = [BUIL_NAME, PLAYER_STATUS_BUIL, MENU_OVERLAY_BUIL, STAFF_ROLL_END_BUIL];
    for (name, count) in names.into_iter().zip(counts) {
        if count != EXPECTED_BUIL_COPIES {
            return Err(E::Msg(format!("heat hud: expected {EXPECTED_BUIL_COPIES} copies of {name}, found {count}")));
        }
    }
    Ok(out)
}

pub fn stage_blarc(rf: &mut Romfs, more: &mut Vec<Out>) -> Res<()> {
    crate::dungeon_grant::merge(rf, more, BLARC_PATH, patch_blarc)
}

fn blend_over(dst: [u8; 4], src: [u8; 4]) -> [u8; 4] {
    let sa: u32 = src[3] as u32;
    if sa == 0 {
        return dst;
    }
    if sa == 255 || dst[3] == 0 {
        return src;
    }
    let da: u32 = dst[3] as u32;
    let inv: u32 = 255 - sa;
    let oa: u32 = sa + (da * inv + 127) / 255;
    if oa == 0 {
        return [0, 0, 0, 0];
    }
    let mut out: [u8; 4] = [0, 0, 0, oa.min(255) as u8];
    for c in 0..3 {
        let num: u32 = src[c] as u32 * sa * 255 + dst[c] as u32 * da * inv;
        out[c] = ((num + oa * 127) / (oa * 255)).min(255) as u8;
    }
    out
}

fn resample_horiz(src: &Img, dst: &mut Img, dst_x0: usize, dst_w: usize) {
    let scale: f32 = src.w as f32 / dst_w as f32;
    for y in 0..dst.h.min(src.h) {
        for dx in 0..dst_w {
            let x0: f32 = dx as f32 * scale;
            let x1: f32 = (dx + 1) as f32 * scale;
            let s0: usize = x0.floor() as usize;
            let s1: usize = (x1.ceil() as usize).min(src.w);
            let mut r: f32 = 0.0;
            let mut g: f32 = 0.0;
            let mut b: f32 = 0.0;
            let mut a: f32 = 0.0;
            let mut wsum: f32 = 0.0;
            for sx in s0..s1 {
                let lo: f32 = x0.max(sx as f32);
                let hi: f32 = x1.min((sx + 1) as f32);
                let w: f32 = (hi - lo).max(0.0);
                if w == 0.0 {
                    continue;
                }
                let p: [u8; 4] = src.at(sx, y);
                let pa: f32 = p[3] as f32 / 255.0;
                r += p[0] as f32 * pa * w;
                g += p[1] as f32 * pa * w;
                b += p[2] as f32 * pa * w;
                a += pa * w;
                wsum += w;
            }
            if wsum <= 0.0 || a <= 0.0001 {
                dst.put(dst_x0 + dx, y, [0, 0, 0, 0]);
            } else {
                let oa: u8 = ((a / wsum) * 255.0).round().clamp(0.0, 255.0) as u8;
                let or: u8 = (r / a).round().clamp(0.0, 255.0) as u8;
                let og: u8 = (g / a).round().clamp(0.0, 255.0) as u8;
                let ob: u8 = (b / a).round().clamp(0.0, 255.0) as u8;
                dst.put(dst_x0 + dx, y, [or, og, ob, oa]);
            }
        }
    }
}

fn blit_rgba(dst: &mut Img, rgba: &[u8], src_w: usize, src_h: usize, x0: usize, y0: usize, dst_w: usize, dst_h: usize) {
    if src_w == 0 || src_h == 0 || dst_w == 0 || dst_h == 0 {
        return;
    }
    let scale_x: f32 = src_w as f32 / dst_w as f32;
    let scale_y: f32 = src_h as f32 / dst_h as f32;
    for dy in 0..dst_h {
        if y0 + dy >= dst.h {
            continue;
        }
        let sy0: f32 = dy as f32 * scale_y;
        let sy1: f32 = (dy + 1) as f32 * scale_y;
        let iy0: usize = sy0.floor() as usize;
        let iy1: usize = (sy1.ceil() as usize).min(src_h);
        for dx in 0..dst_w {
            if x0 + dx >= dst.w {
                continue;
            }
            let sx0: f32 = dx as f32 * scale_x;
            let sx1: f32 = (dx + 1) as f32 * scale_x;
            let ix0: usize = sx0.floor() as usize;
            let ix1: usize = (sx1.ceil() as usize).min(src_w);
            let mut r: f32 = 0.0;
            let mut g: f32 = 0.0;
            let mut b: f32 = 0.0;
            let mut a: f32 = 0.0;
            let mut wsum: f32 = 0.0;
            for sy in iy0..iy1 {
                let wy: f32 = (sy1.min((sy + 1) as f32) - sy0.max(sy as f32)).max(0.0);
                for sx in ix0..ix1 {
                    let wx: f32 = (sx1.min((sx + 1) as f32) - sx0.max(sx as f32)).max(0.0);
                    let w: f32 = wx * wy;
                    if w <= 0.0 {
                        continue;
                    }
                    let idx: usize = (sy * src_w + sx) * 4;
                    let pa: f32 = rgba[idx + 3] as f32 / 255.0;
                    r += rgba[idx] as f32 * pa * w;
                    g += rgba[idx + 1] as f32 * pa * w;
                    b += rgba[idx + 2] as f32 * pa * w;
                    a += pa * w;
                    wsum += w;
                }
            }
            if wsum > 0.0 && a > 0.001 {
                let px: [u8; 4] = [
                    (r / a).round().clamp(0.0, 255.0) as u8,
                    (g / a).round().clamp(0.0, 255.0) as u8,
                    (b / a).round().clamp(0.0, 255.0) as u8,
                    ((a / wsum) * 255.0).round().clamp(0.0, 255.0) as u8,
                ];
                let cur: [u8; 4] = dst.at(x0 + dx, y0 + dy);
                dst.put(x0 + dx, y0 + dy, blend_over(cur, px));
            }
        }
    }
}

fn srgb_to_lin(v: u8) -> f32 {
    let s: f32 = v as f32 / 255.0;
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

fn lin_to_srgb(l: f32) -> u8 {
    let c: f32 = l.clamp(0.0, 1.0);
    let s: f32 = if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round().clamp(0.0, 255.0) as u8
}

fn bake_slot_tint(src: &Img) -> Img {
    let mut out: Img = Img::new(src.w, src.h);
    for y in 0..src.h {
        for x in 0..src.w {
            let p: [u8; 4] = src.at(x, y);
            if p[3] == 0 {
                continue;
            }
            let t: f32 = srgb_to_lin(p[0]);
            let v: u8 = lin_to_srgb(BLACK_LIN * (1.0 - t));
            out.put(x, y, [v, v, v, p[3]]);
        }
    }
    out
}

fn draw_digit_rgba(dst: &mut Img, d: usize, x0: usize, y0: usize, dw: usize, dh: usize) {
    let off: usize = d * DIGIT_STRIDE;
    let glyph: &[u8] = &DIGITS_RGBA[off..off + DIGIT_STRIDE];
    blit_rgba(dst, glyph, DIGIT_SRC_W, DIGIT_SRC_H, x0, y0, dw, dh);
}

fn item_width(value: u32, icon_size: usize, icon_gap: usize, digit_w: usize, digit_adv: usize) -> usize {
    let text: String = value.min(999).to_string();
    let n: usize = text.len();
    icon_size + icon_gap + (n.saturating_sub(1)) * digit_adv + digit_w
}

fn draw_item_rect(
    dst: &mut Img,
    x0: usize,
    cy: usize,
    icon: &[u8],
    value: u32,
    icon_w: usize,
    icon_h: usize,
    icon_gap: usize,
    digit_w: usize,
    digit_h: usize,
    digit_adv: usize,
) -> usize {
    let text: String = value.min(999).to_string();
    let icon_y: usize = cy.saturating_sub(icon_h / 2);
    let digit_y: usize = cy.saturating_sub(digit_h / 2);
    blit_rgba(dst, icon, ICON_SRC, ICON_SRC, x0, icon_y, icon_w, icon_h);
    let mut dx: usize = x0 + icon_w + icon_gap;
    for ch in text.bytes() {
        let d: usize = (ch - b'0') as usize;
        draw_digit_rgba(dst, d, dx, digit_y, digit_w, digit_h);
        dx += digit_adv;
    }
    x0 + item_width(value, icon_w, icon_gap, digit_w, digit_adv)
}

fn draw_item_at(
    dst: &mut Img,
    x0: usize,
    cy: usize,
    icon: &[u8],
    value: u32,
    icon_size: usize,
    icon_gap: usize,
    digit_w: usize,
    digit_h: usize,
    digit_adv: usize,
) -> usize {
    draw_item_rect(dst, x0, cy, icon, value, icon_size, icon_size, icon_gap, digit_w, digit_h, digit_adv)
}

fn draw_row_at(dst: &mut Img, x0: usize, cy: usize, icon: &[u8], value: u32) {
    draw_item_at(dst, x0, cy, icon, value, ICON_SIZE, ICON_GAP, DIGIT_DRAW_W, DIGIT_DRAW_H, DIGIT_ADV);
}

pub fn compose_pause_badge(heat: u32, entropy: u32) -> Img {
    let mut box_img: Img = Img::new(PAUSE_BOX_W, PAUSE_BOX_H);
    let mid_y: usize = PAUSE_BOX_H / 2;
    let w_dice: usize = item_width(entropy, PAUSE_ICON_SIZE, PAUSE_ICON_GAP, PAUSE_DIGIT_W, PAUSE_DIGIT_ADV);
    let w_flame: usize = item_width(heat, PAUSE_ICON_SIZE, PAUSE_ICON_GAP, PAUSE_DIGIT_W, PAUSE_DIGIT_ADV);
    let left_w: usize = w_dice + PAUSE_ITEM_GAP + w_flame;
    let x0: usize = PAUSE_SKULL_X.saturating_sub(PAUSE_ITEM_GAP).saturating_sub(left_w);
    let x_after_dice: usize = draw_item_at(
        &mut box_img,
        x0,
        mid_y,
        DICE_RGBA,
        entropy,
        PAUSE_ICON_SIZE,
        PAUSE_ICON_GAP,
        PAUSE_DIGIT_W,
        PAUSE_DIGIT_H,
        PAUSE_DIGIT_ADV,
    );
    draw_item_at(
        &mut box_img,
        x_after_dice + PAUSE_ITEM_GAP,
        mid_y,
        FLAME_RGBA,
        heat,
        PAUSE_ICON_SIZE,
        PAUSE_ICON_GAP,
        PAUSE_DIGIT_W,
        PAUSE_DIGIT_H,
        PAUSE_DIGIT_ADV,
    );
    let skull_y: usize = mid_y.saturating_sub(PAUSE_ICON_SIZE / 2);
    blit_rgba(&mut box_img, SKULL_RGBA, ICON_SRC, ICON_SRC, PAUSE_SKULL_X, skull_y, PAUSE_ICON_SIZE, PAUSE_ICON_SIZE);
    box_img
}

pub fn compose_virtual(vanilla: &Img, heat: u32, entropy: u32) -> Img {
    let virt_w: usize = virt_canvas_w(vanilla.w);
    let tinted: Img = bake_slot_tint(vanilla);
    let mut virt: Img = Img::new(virt_w, vanilla.h);
    for y in 0..vanilla.h {
        for x in 0..vanilla.w {
            virt.put(x, y, tinted.at(x, y));
        }
    }
    let bx: usize = BADGE_X.min(virt_w.saturating_sub(1));
    draw_row_at(&mut virt, bx, PLAY_ROW_1_Y, DICE_RGBA, entropy);
    draw_row_at(&mut virt, bx, PLAY_ROW_2_Y, FLAME_RGBA, heat);
    let skull_y: usize = PLAY_ROW_3_Y.saturating_sub(ICON_SIZE / 2);
    blit_rgba(&mut virt, SKULL_RGBA, ICON_SRC, ICON_SRC, bx, skull_y, ICON_SIZE, ICON_SIZE);
    virt
}

pub fn compose_canvas(vanilla: &Img, heat: u32, entropy: u32) -> Img {
    let virt: Img = compose_virtual(vanilla, heat, entropy);
    let mut out: Img = Img::new(vanilla.w, vanilla.h);
    resample_horiz(&virt, &mut out, 0, vanilla.w);
    out
}

fn swizzle_addr_bc4(x: usize, y: usize, wb: usize, gobs: usize) -> usize {
    let gobs: usize = gobs.max(1);
    let stride: usize = wb.div_ceil(8);
    let rob: usize = 8 * gobs;
    (y / rob) * 512 * gobs * stride
        + (x / 8) * 512 * gobs
        + ((y % rob) / 8) * 512
        + (x & 1) * 8
        + (y & 1) * 16
        + ((y >> 1) & 1) * 32
        + ((x >> 1) & 1) * 64
        + ((y >> 2) & 1) * 128
        + ((x >> 2) & 1) * 256
}

fn decode_bc4_block(blk: &[u8]) -> [u8; 16] {
    let a0: u16 = blk[0] as u16;
    let a1: u16 = blk[1] as u16;
    let mut pal: [u8; 8] = [blk[0], blk[1], 0, 0, 0, 0, 0, 255];
    if a0 > a1 {
        for i in 1..=6 {
            pal[i + 1] = (((7 - i as u16) * a0 + (i as u16) * a1 + 3) / 7) as u8;
        }
    } else {
        for i in 1..=4 {
            pal[i + 1] = (((5 - i as u16) * a0 + (i as u16) * a1 + 2) / 5) as u8;
        }
    }
    let bits: u64 = u64::from_le_bytes([blk[2], blk[3], blk[4], blk[5], blk[6], blk[7], 0, 0]);
    let mut out: [u8; 16] = [0; 16];
    for (i, slot) in out.iter_mut().enumerate() {
        let idx: usize = ((bits >> (3 * i)) & 7) as usize;
        *slot = pal[idx];
    }
    out
}

fn decode_end_fade_half(raw: &[u8], tex: &bntx::Tex) -> Res<Img> {
    let wb: usize = tex.w.div_ceil(4);
    let hb: usize = tex.h.div_ceil(4);
    let mut out: Img = Img::new(END_W, END_DST_H);
    for by in 0..hb {
        for bx in 0..wb {
            let addr: usize = tex.off + swizzle_addr_bc4(bx, by, wb, tex.gobs);
            let blk: &[u8] = raw.get(addr..addr + 8).ok_or(E::Format("heat hud: BC4 read out of bounds"))?;
            let alphas: [u8; 16] = decode_bc4_block(blk);
            for dy_pair in 0..2 {
                let y_out: usize = by * 2 + dy_pair;
                if y_out >= END_DST_H {
                    continue;
                }
                let r0: usize = (dy_pair * 2) * 4;
                let r1: usize = (dy_pair * 2 + 1) * 4;
                for dx in 0..4 {
                    let x_out: usize = bx * 4 + dx;
                    if x_out >= END_W {
                        continue;
                    }
                    let a: u8 = ((alphas[r0 + dx] as u16 + alphas[r1 + dx] as u16 + 1) / 2) as u8;
                    if a > 0 {
                        out.put(x_out, y_out, [END_GOLD_RGB[0], END_GOLD_RGB[1], END_GOLD_RGB[2], a]);
                    }
                }
            }
        }
    }
    Ok(out)
}

pub fn compose_end_screen(bg: &Img, heat: u32, entropy: u32) -> Img {
    let mut out: Img = bg.clone();
    let w_dice: usize = item_width(entropy, END_ICON_W, END_ICON_GAP, END_DIGIT_W, END_DIGIT_ADV);
    let w_flame: usize = item_width(heat, END_ICON_W, END_ICON_GAP, END_DIGIT_W, END_DIGIT_ADV);
    let total_w: usize = w_dice + END_ITEM_GAP + w_flame + END_ITEM_GAP + END_ICON_W;
    let x0: usize = out.w.saturating_sub(total_w) / 2;
    let x_after_dice: usize = draw_item_rect(
        &mut out,
        x0,
        END_ROW_CY,
        DICE_RGBA,
        entropy,
        END_ICON_W,
        END_ICON_H,
        END_ICON_GAP,
        END_DIGIT_W,
        END_DIGIT_H,
        END_DIGIT_ADV,
    );
    let x_after_flame: usize = draw_item_rect(
        &mut out,
        x_after_dice + END_ITEM_GAP,
        END_ROW_CY,
        FLAME_RGBA,
        heat,
        END_ICON_W,
        END_ICON_H,
        END_ICON_GAP,
        END_DIGIT_W,
        END_DIGIT_H,
        END_DIGIT_ADV,
    );
    let skull_y: usize = END_ROW_CY.saturating_sub(END_ICON_H / 2);
    blit_rgba(&mut out, SKULL_RGBA, ICON_SRC, ICON_SRC, x_after_flame + END_ITEM_GAP, skull_y, END_ICON_W, END_ICON_H);
    out
}

fn find_brti_off(raw: &[u8], name: &str) -> Res<usize> {
    if raw.len() < 0x40 || &raw[..4] != b"BNTX" {
        return Err(E::Format("heat hud: bad BNTX header"));
    }
    let n: usize = read_u32(raw, 0x24)? as usize;
    let arr: usize = usize::try_from(read_u64(raw, 0x28)?).map_err(|_| E::Format("heat hud: BNTX array pointer overflow"))?;
    for i in 0..n {
        let o: usize = usize::try_from(read_u64(raw, arr + i * 8)?).map_err(|_| E::Format("heat hud: BRTI pointer overflow"))?;
        let np: usize = usize::try_from(read_u64(raw, o + 0x60)?).map_err(|_| E::Format("heat hud: BRTI name pointer overflow"))?;
        let nlen: usize = read_u16(raw, np)? as usize;
        let nb: &[u8] = raw.get(np + 2..np + 2 + nlen).ok_or(E::Format("heat hud: BRTI name out of bounds"))?;
        if nb == name.as_bytes() {
            return Ok(o);
        }
    }
    Err(E::Msg(format!("heat hud: {name} BRTI missing from Common.bntx")))
}

fn encode_block(img: &Img, bx: usize, by: usize, srgb: bool, shape: &Shape, tb: &Tables) -> [u8; 16] {
    let mut want: [[u8; 4]; 16] = [[0; 4]; 16];
    let mut all_clear: bool = true;
    for dy in 0..4 {
        let y: usize = (by * 4 + dy).min(img.h - 1);
        for dx in 0..4 {
            let x: usize = (bx * 4 + dx).min(img.w - 1);
            let p: [u8; 4] = img.at(x, y);
            if p[3] != 0 {
                all_clear = false;
            }
            want[dy * 4 + dx] = p;
        }
    }
    if all_clear {
        return encode::solid([0, 0, 0, 0]);
    }
    let first: [u8; 4] = want[0];
    if want.iter().all(|p| *p == first) {
        return encode::solid(first);
    }
    let seed: [u8; 16] = encode::solid(first);
    encode::encode(&want, &seed, &seed, srgb, shape, tb)
}

pub fn patch_bntx_raw(raw: &mut [u8], heat: u32, entropy: u32) -> Res<()> {
    let ts: Vec<bntx::Tex> = bntx::parse(raw)?;
    let tex: bntx::Tex = bntx::find(&ts, TEX_NAME).ok_or(E::Format("heat hud: SelectItemBase_00 missing from Common.bntx"))?.clone();
    let pause_tex: bntx::Tex = bntx::find(&ts, PAUSE_TEX_NAME).ok_or(E::Format("heat hud: MenuHeader_00 missing from Common.bntx"))?.clone();
    let end_tex: bntx::Tex = bntx::find(&ts, END_TEX_NAME).ok_or(E::Format("heat hud: StaffRollEndFade_00 missing from Common.bntx"))?.clone();
    for (t, msg) in [
        (&tex, "heat hud: SelectItemBase_00 is not ASTC 4x4"),
        (&pause_tex, "heat hud: MenuHeader_00 is not ASTC 4x4"),
    ] {
        if t.fmt != bntx::ASTC_4X4_UNORM && t.fmt != bntx::ASTC_4X4_SRGB {
            return Err(E::Format(msg));
        }
    }
    if PAUSE_BOX_X + PAUSE_BOX_W > pause_tex.w || PAUSE_BOX_Y + PAUSE_BOX_H > pause_tex.h {
        return Err(E::Format("heat hud: MenuHeader_00 too small for pause badge"));
    }
    if end_tex.fmt != BC4_UNORM || end_tex.w != END_W || end_tex.h != END_SRC_H {
        return Err(E::Format("heat hud: StaffRollEndFade_00 has unexpected format or size"));
    }
    let brti: usize = find_brti_off(raw, TEX_NAME)?;
    let comp_slice: &[u8] = raw.get(brti + 0x58..brti + 0x5c).ok_or(E::Format("heat hud: BRTI comp out of bounds"))?;
    if comp_slice != COMP_GRAY && comp_slice != COMP_RGBA {
        return Err(E::Format("heat hud: unexpected SelectItemBase_00 channel swizzle"));
    }
    let end_brti: usize = find_brti_off(raw, END_TEX_NAME)?;
    let end_bg: Img = decode_end_fade_half(raw, &end_tex)?;
    let end_img: Img = compose_end_screen(&end_bg, heat, entropy);

    let (img, _): (Img, usize) = bntx::decode(raw, &tex)?;
    let canvas: Img = compose_canvas(&img, heat, entropy);
    let wb: usize = tex.w.div_ceil(4);
    let hb: usize = tex.h.div_ceil(4);
    let srgb: bool = tex.fmt == bntx::ASTC_4X4_SRGB;
    let shape: Shape = Shape::new(4, 4);
    let tb: Tables = Tables::new();

    for by in 0..hb {
        for bx in 0..wb {
            let blk: [u8; 16] = encode_block(&canvas, bx, by, srgb, &shape, &tb);
            let addr: usize = tex.off + swizzle::addr(bx, by, wb, tex.gobs);
            raw.get_mut(addr..addr + 16).ok_or(E::Format("heat hud: ASTC write out of bounds"))?.copy_from_slice(&blk);
        }
    }
    raw[brti + 0x58..brti + 0x5c].copy_from_slice(&COMP_RGBA);

    let pause_img: Img = compose_pause_badge(heat, entropy);
    let p_wb: usize = pause_tex.w.div_ceil(4);
    let p_srgb: bool = pause_tex.fmt == bntx::ASTC_4X4_SRGB;
    let bx0: usize = PAUSE_BOX_X / 4;
    let by0: usize = PAUSE_BOX_Y / 4;
    let bw: usize = PAUSE_BOX_W / 4;
    let bh: usize = PAUSE_BOX_H / 4;
    for lby in 0..bh {
        for lbx in 0..bw {
            let blk: [u8; 16] = encode_block(&pause_img, lbx, lby, p_srgb, &shape, &tb);
            let addr: usize = pause_tex.off + swizzle::addr(bx0 + lbx, by0 + lby, p_wb, pause_tex.gobs);
            raw.get_mut(addr..addr + 16).ok_or(E::Format("heat hud: ASTC write out of bounds"))?.copy_from_slice(&blk);
        }
    }

    let e_wb: usize = END_W / 4;
    let e_hb: usize = END_DST_H / 4;
    for by in 0..e_hb {
        for bx in 0..e_wb {
            let blk: [u8; 16] = encode_block(&end_img, bx, by, true, &shape, &tb);
            let addr: usize = end_tex.off + swizzle::addr(bx, by, e_wb, end_tex.gobs);
            raw.get_mut(addr..addr + 16).ok_or(E::Format("heat hud: ASTC write out of bounds"))?.copy_from_slice(&blk);
        }
    }
    raw[end_brti + 0x1c..end_brti + 0x20].copy_from_slice(&bntx::ASTC_4X4_SRGB.to_le_bytes());
    raw[end_brti + 0x28..end_brti + 0x2c].copy_from_slice(&(END_DST_H as u32).to_le_bytes());
    raw[end_brti + 0x58..end_brti + 0x5c].copy_from_slice(&COMP_RGBA);
    Ok(())
}

pub fn apply_bntx(mod_root: &P, romfs: &P, heat: u32, entropy: u32) -> Res<()> {
    let mut rf: Romfs = Romfs::open(romfs)?;
    let out_path: PB = mod_root.join("romfs").join(BNTX_PATH);
    let src_z: Vec<u8> = if out_path.is_file() { fs::read(&out_path)? } else { rf.read(BNTX_PATH)? };
    let mut raw: Vec<u8> = rf.zs.decompress(&src_z)?;
    patch_bntx_raw(&mut raw, heat, entropy)?;
    let z: Vec<u8> = match title_logo::splice(&src_z, &raw)? {
        Some(z) => z,
        None => title_logo::compress(&raw)?,
    };
    if let Some(par) = out_path.parent() {
        fs::create_dir_all(par)?;
    }
    fs::write(out_path, z)?;
    Ok(())
}

pub fn apply_bntx_for(mod_root: &P, romfs: &P, s: &crate::settings::Settings) -> Res<()> {
    if !crate::heat::Opts::read(s)?.is_on() {
        return Ok(());
    }
    let hs: crate::heat::calc::HeatScore = crate::heat::calc::score(s)?;
    let es: crate::entropy::EntropyScore = crate::entropy::score(s);
    apply_bntx(mod_root, romfs, hs.total, es.total)
}

pub fn apply_bntx_for_patch(mod_root: &P, romfs: &P, settings_str: &str, seed: &str) -> Res<()> {
    let l: crate::settings::Loaded = crate::settings::Settings::decode(settings_str)?;
    let s: crate::settings::Settings = crate::start_age::settle(&l.settings, seed)?;
    apply_bntx_for(mod_root, romfs, &s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn slot_tex_w(w: usize) -> usize {
        (w * 2 + 1) / 3
    }

    #[test]
    fn icons_and_canvas_layout_keep_transparent_backdrop_and_always_show_both() {
        assert_eq!(DICE_RGBA.len(), ICON_SRC * ICON_SRC * 4);
        assert_eq!(FLAME_RGBA.len(), ICON_SRC * ICON_SRC * 4);
        assert_eq!(SKULL_RGBA.len(), ICON_SRC * ICON_SRC * 4);
        assert_eq!(DIGITS_RGBA.len(), 10 * DIGIT_SRC_W * DIGIT_SRC_H * 4);

        let blank: Img = Img::new(253, 253);
        let slot_w: usize = slot_tex_w(blank.w);
        let c_both: Img = compose_canvas(&blank, 16, 49);
        let c_zero: Img = compose_canvas(&blank, 0, 0);
        let v_hundred: Img = compose_virtual(&blank, 100, 100);

        assert_eq!(c_both.at(slot_w + 2, 10), [0, 0, 0, 0]);
        assert_eq!(c_both.at(slot_w + 2, 240), [0, 0, 0, 0]);
        assert_eq!(c_zero.at(slot_w + 2, 10), [0, 0, 0, 0]);

        let mut max_x_hundred: usize = 0;
        for y in 0..v_hundred.h {
            for x in 0..v_hundred.w {
                if v_hundred.at(x, y)[3] > 0 {
                    max_x_hundred = max_x_hundred.max(x);
                }
            }
        }
        assert!(max_x_hundred < 359 && max_x_hundred < v_hundred.w, "100/100 play badge clipped or exceeded 1280px edge: {max_x_hundred}");

        let count_alpha_rect = |im: &Img, x0: usize, x1: usize, y0: usize, y1: usize| -> usize {
            let mut n: usize = 0;
            for y in y0..y1 {
                for x in x0..x1 {
                    if im.at(x, y)[3] > 32 {
                        n += 1;
                    }
                }
            }
            n
        };

        let bx0: usize = slot_w.saturating_sub(15);
        assert!(count_alpha_rect(&c_both, bx0, c_both.w, 44, 80) > 100);
        assert!(count_alpha_rect(&c_both, bx0, c_both.w, 108, 144) > 100);
        assert!(count_alpha_rect(&c_both, bx0, c_both.w, 172, 208) > 100);
        assert!(count_alpha_rect(&c_zero, bx0, c_zero.w, 44, 80) > 100);
        assert!(count_alpha_rect(&c_zero, bx0, c_zero.w, 108, 144) > 100);
        assert!(count_alpha_rect(&c_zero, bx0, c_zero.w, 172, 208) > 100);

        let pb_hundred: Img = compose_pause_badge(100, 100);
        let pb_zero: Img = compose_pause_badge(0, 0);
        let mut p_max_x: usize = 0;
        for y in 0..pb_hundred.h {
            for x in 0..pb_hundred.w {
                if pb_hundred.at(x, y)[3] > 0 {
                    p_max_x = p_max_x.max(x);
                }
            }
        }
        assert!(p_max_x < PAUSE_SKULL_X + PAUSE_ICON_SIZE && p_max_x + 1 < PAUSE_BOX_W, "100/100 pause badge clipped or entered death-count area: {p_max_x}");
        assert!(count_alpha_rect(&pb_hundred, 0, PAUSE_SKULL_X, 0, PAUSE_BOX_H) > 200);
        assert!(count_alpha_rect(&pb_hundred, PAUSE_SKULL_X, PAUSE_SKULL_X + PAUSE_ICON_SIZE, 0, PAUSE_BOX_H) > 100);
        assert_eq!(count_alpha_rect(&pb_hundred, PAUSE_SKULL_X + PAUSE_ICON_SIZE + 2, PAUSE_BOX_W, 0, PAUSE_BOX_H), 0);
        assert!(count_alpha_rect(&pb_zero, 0, PAUSE_SKULL_X, 0, PAUSE_BOX_H) > 200);
        assert!(count_alpha_rect(&pb_zero, PAUSE_SKULL_X, PAUSE_SKULL_X + PAUSE_ICON_SIZE, 0, PAUSE_BOX_H) > 100);

        let end_blank: Img = Img::new(END_W, END_DST_H);
        let end_comp: Img = compose_end_screen(&end_blank, 100, 100);
        assert!(count_alpha_rect(&end_comp, 400, 880, 225, 265) > 500);
        assert_eq!(count_alpha_rect(&end_comp, 0, END_W, 0, 200), 0);
    }

    #[test]
    fn real_romfs_buil_and_bntx_astc_round_trip() {
        let p: PB = ootrr_game::test_romfs::path();
        if !p.join("Pack/ZsDic.pack.zs").is_file() {
            eprintln!("skipped: no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return;
        }
        let mut rf: Romfs = Romfs::open(&p).unwrap();

        let blarc_raw: Vec<u8> = rf.read_zs(BLARC_PATH).unwrap();
        let blarc_out: Vec<u8> = patch_blarc(&blarc_raw).unwrap();
        assert_eq!(blarc_out.len(), blarc_raw.len());
        let es: Vec<Entry> = sarc::parse(&blarc_out).unwrap();
        let mut copies: [usize; 4] = [0; 4];
        for e in &es {
            match e.name.as_str() {
                BUIL_NAME => {
                    for (off, _, next) in BUIL_F32_EDITS {
                        assert!((read_f32(&e.data, off).unwrap() - next).abs() < 0.001);
                    }
                    for (off, _, next) in BUIL_U32_EDITS {
                        assert_eq!(read_u32(&e.data, off).unwrap(), next);
                    }
                    assert!(patch_buil(&e.data).is_err());
                    copies[0] += 1;
                }
                PLAYER_STATUS_BUIL => {
                    assert_eq!(&e.data[PLAYER_STATUS_FONT_OFF..PLAYER_STATUS_FONT_OFF + PLAYER_STATUS_FONT_NEW.len()], PLAYER_STATUS_FONT_NEW);
                    for (off, _, next) in PLAYER_STATUS_F32_EDITS {
                        assert!((read_f32(&e.data, off).unwrap() - next).abs() < 0.001);
                    }
                    assert!(patch_player_status_buil(&e.data).is_err());
                    copies[1] += 1;
                }
                MENU_OVERLAY_BUIL => {
                    for (off, _, next) in MENU_OVERLAY_U64_EDITS {
                        assert_eq!(read_u64(&e.data, off).unwrap(), next);
                    }
                    for (off, _, next) in MENU_OVERLAY_F32_EDITS {
                        assert!((read_f32(&e.data, off).unwrap() - next).abs() < 0.001);
                    }
                    assert!(patch_menu_overlay_buil(&e.data).is_err());
                    copies[2] += 1;
                }
                STAFF_ROLL_END_BUIL => {
                    for (off, _, next) in STAFF_ROLL_END_U32_EDITS {
                        assert_eq!(read_u32(&e.data, off).unwrap(), next);
                    }
                    assert!(patch_staff_roll_end_buil(&e.data).is_err());
                    copies[3] += 1;
                }
                _ => {}
            }
        }
        assert_eq!(copies, [EXPECTED_BUIL_COPIES; 4]);
        assert!(patch_blarc(&blarc_out).is_err());

        let mut bntx_both: Vec<u8> = rf.read_zs(BNTX_PATH).unwrap();
        let mut bntx_zero: Vec<u8> = bntx_both.clone();
        let t0: Instant = Instant::now();
        patch_bntx_raw(&mut bntx_both, 16, 49).unwrap();
        let dt_ms: u128 = t0.elapsed().as_millis();
        eprintln!("ASTC 4x4 encode of all 3 heat HUD textures took {dt_ms} ms");
        patch_bntx_raw(&mut bntx_zero, 0, 49).unwrap();
        assert_ne!(bntx_both, bntx_zero);

        let ts: Vec<bntx::Tex> = bntx::parse(&bntx_both).unwrap();
        let tex: &bntx::Tex = bntx::find(&ts, TEX_NAME).unwrap();
        assert_eq!(tex.comp, COMP_RGBA);
        let slot_w: usize = slot_tex_w(tex.w);
        let (dec_both, failed_both): (Img, usize) = bntx::decode(&bntx_both, tex).unwrap();
        let (dec_zero, failed_zero): (Img, usize) = bntx::decode(&bntx_zero, tex).unwrap();
        assert_eq!(failed_both, 0);
        assert_eq!(failed_zero, 0);

        assert_eq!(dec_both.at(slot_w + 4, 8), [0, 0, 0, 0]);
        assert_eq!(dec_both.at(slot_w + 4, tex.h - 8), [0, 0, 0, 0]);
        let badge_tex_x: usize = (BADGE_X * 2) / 3;
        let mut slot_max_rgb: u8 = 0;
        for y in 0..tex.h {
            for x in 0..badge_tex_x {
                let px: [u8; 4] = dec_both.at(x, y);
                if px[3] > 32 {
                    slot_max_rgb = slot_max_rgb.max(px[0]).max(px[1]).max(px[2]);
                }
            }
        }
        assert!(slot_max_rgb <= 45);
        let mut bright_badge: usize = 0;
        let mut mid_px_both: usize = 0;
        let mut mid_px_zero: usize = 0;
        let mut skull_px: usize = 0;
        for y in 108..144 {
            for x in badge_tex_x..tex.w {
                let pb: [u8; 4] = dec_both.at(x, y);
                if pb[3] > 64 {
                    mid_px_both += 1;
                }
                if pb[0] > 180 && pb[1] > 170 && pb[2] > 150 && pb[3] > 200 {
                    bright_badge += 1;
                }
                if dec_zero.at(x, y)[3] > 64 {
                    mid_px_zero += 1;
                }
            }
        }
        for y in 172..208 {
            for x in badge_tex_x..tex.w {
                if dec_both.at(x, y)[3] > 64 {
                    skull_px += 1;
                }
            }
        }
        assert!(mid_px_both > 100);
        assert!(bright_badge > 40);
        assert!(mid_px_zero > 100);
        assert!(skull_px > 100);

        let pause_tex: &bntx::Tex = bntx::find(&ts, PAUSE_TEX_NAME).unwrap();
        let (pdec_both, pfail_both): (Img, usize) = bntx::decode(&bntx_both, pause_tex).unwrap();
        let (pdec_zero, pfail_zero): (Img, usize) = bntx::decode(&bntx_zero, pause_tex).unwrap();
        assert_eq!(pfail_both, 0);
        assert_eq!(pfail_zero, 0);
        let p_skull_x: usize = PAUSE_BOX_X + PAUSE_SKULL_X;
        let mut p_left_both: usize = 0;
        let mut p_skull_both: usize = 0;
        let mut p_left_zero: usize = 0;
        let mut p_skull_zero: usize = 0;
        for y in PAUSE_BOX_Y..(PAUSE_BOX_Y + PAUSE_BOX_H) {
            for x in PAUSE_BOX_X..p_skull_x {
                if pdec_both.at(x, y)[3] > 64 {
                    p_left_both += 1;
                }
                if pdec_zero.at(x, y)[3] > 64 {
                    p_left_zero += 1;
                }
            }
            for x in p_skull_x..(p_skull_x + PAUSE_ICON_SIZE) {
                if pdec_both.at(x, y)[3] > 64 {
                    p_skull_both += 1;
                }
                if pdec_zero.at(x, y)[3] > 64 {
                    p_skull_zero += 1;
                }
            }
        }
        assert!(p_left_both > 200);
        assert!(p_skull_both > 100);
        assert!(p_left_zero > 200);
        assert!(p_skull_zero > 100);

        let end_tex: &bntx::Tex = bntx::find(&ts, END_TEX_NAME).unwrap();
        assert_eq!(end_tex.fmt, bntx::ASTC_4X4_SRGB);
        assert_eq!((end_tex.w, end_tex.h), (END_W, END_DST_H));
        assert_eq!(end_tex.comp, COMP_RGBA);
        let (edec, efail): (Img, usize) = bntx::decode(&bntx_both, end_tex).unwrap();
        assert_eq!(efail, 0);
        let mut end_icons: usize = 0;
        for y in 225..265 {
            for x in 420..860 {
                if edec.at(x, y)[3] > 64 {
                    end_icons += 1;
                }
            }
        }
        assert!(end_icons > 500);
    }

    #[test]
    fn apply_bntx_for_respects_heat_mode_and_preserves_existing_out_path() {
        let root: PB = std::env::temp_dir().join(format!("ootrr_heat_hud_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let off_dir: PB = root.join("off");
        let hud_dir: PB = root.join("a").join("hud");
        let icon_dir: PB = root.join("b").join("icon_then_hud");
        fs::create_dir_all(&off_dir).unwrap();
        fs::create_dir_all(&hud_dir).unwrap();
        fs::create_dir_all(&icon_dir).unwrap();

        let off: crate::settings::Settings = crate::settings::Settings::default();
        apply_bntx_for(&off_dir, P::new("nonexistent_romfs"), &off).unwrap();
        assert_eq!(fs::read_dir(&off_dir).unwrap().count(), 0);

        let p: PB = ootrr_game::test_romfs::path();
        if !p.join("Pack/ZsDic.pack.zs").is_file() {
            let _ = fs::remove_dir_all(&root);
            eprintln!("skipped: no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return;
        }

        let mut s: crate::settings::Settings = crate::settings::Settings::default();
        s.set(crate::heat::SETTING, crate::settings::Value::s("hud")).unwrap();
        s.set("damage_taken", crate::settings::Value::s("one_hit")).unwrap();
        let hs: crate::heat::calc::HeatScore = crate::heat::calc::score(&s).unwrap();
        assert!(hs.total > 0);

        apply_bntx_for(&hud_dir, &p, &s).unwrap();
        let hud_out: PB = hud_dir.join("romfs").join(BNTX_PATH);
        assert!(hud_out.is_file());

        let mut rf: Romfs = Romfs::open(&p).unwrap();
        let hud_raw: Vec<u8> = rf.zs.decompress(&fs::read(&hud_out).unwrap()).unwrap();
        let ts: Vec<bntx::Tex> = bntx::parse(&hud_raw).unwrap();
        let tex: &bntx::Tex = bntx::find(&ts, TEX_NAME).unwrap();
        let (dec, failed): (Img, usize) = bntx::decode(&hud_raw, tex).unwrap();
        assert_eq!(failed, 0);
        let badge_tex_x: usize = (BADGE_X * 2) / 3;
        let mut bright_badge: usize = 0;
        for y in 108..144 {
            for x in badge_tex_x..tex.w {
                let px: [u8; 4] = dec.at(x, y);
                if px[0] > 180 && px[1] > 170 && px[2] > 150 && px[3] > 200 {
                    bright_badge += 1;
                }
            }
        }
        assert!(bright_badge > 40);

        let icon_notes: Vec<String> = crate::hud_icon::apply(&icon_dir, &p).unwrap();
        assert!(!icon_notes.is_empty());
        apply_bntx_for(&icon_dir, &p, &s).unwrap();
        let icon_out: PB = icon_dir.join("romfs").join(BNTX_PATH);
        assert!(icon_out.is_file());
        let icon_raw: Vec<u8> = rf.zs.decompress(&fs::read(&icon_out).unwrap()).unwrap();
        assert!(crate::hud_icon::drawn(&icon_raw));
        let ts2: Vec<bntx::Tex> = bntx::parse(&icon_raw).unwrap();
        let tex2: &bntx::Tex = bntx::find(&ts2, TEX_NAME).unwrap();
        let (dec2, failed2): (Img, usize) = bntx::decode(&icon_raw, tex2).unwrap();
        assert_eq!(failed2, 0);
        let mut bright_badge2: usize = 0;
        for y in 108..144 {
            for x in badge_tex_x..tex2.w {
                let px: [u8; 4] = dec2.at(x, y);
                if px[0] > 180 && px[1] > 170 && px[2] > 150 && px[3] > 200 {
                    bright_badge2 += 1;
                }
            }
        }
        assert!(bright_badge2 > 40);

        let _ = fs::remove_dir_all(&root);
    }

    fn zero_rgba(_bx: usize, _by: usize) -> [u8; 4] {
        [0, 0, 0, 0]
    }

    #[test]
    fn patch_bntx_raw_rejects_non_astc_formats_and_out_of_bounds_writes() {
        let bad_hud: Vec<u8> = bntx::fixture::build(&[
            bntx::fixture::Fake {
                name: TEX_NAME,
                fmt: 0x1d01,
                w: 8,
                h: 8,
                layout: 0,
                comp: COMP_RGBA,
                rgba: zero_rgba,
            },
            bntx::fixture::Fake {
                name: PAUSE_TEX_NAME,
                fmt: bntx::ASTC_4X4_SRGB,
                w: PAUSE_BOX_X + PAUSE_BOX_W,
                h: PAUSE_BOX_Y + PAUSE_BOX_H,
                layout: 0,
                comp: COMP_RGBA,
                rgba: zero_rgba,
            },
            bntx::fixture::Fake {
                name: END_TEX_NAME,
                fmt: BC4_UNORM,
                w: END_W,
                h: END_SRC_H,
                layout: 4,
                comp: [1, 1, 1, 2],
                rgba: zero_rgba,
            },
        ]);
        let mut raw_hud: Vec<u8> = bad_hud.clone();
        let err_hud: E = patch_bntx_raw(&mut raw_hud, 16, 49).unwrap_err();
        assert!(matches!(err_hud, E::Format(_)), "got {err_hud}");
        assert_eq!(raw_hud, bad_hud);

        let bad_pause: Vec<u8> = bntx::fixture::build(&[
            bntx::fixture::Fake {
                name: TEX_NAME,
                fmt: bntx::ASTC_4X4_UNORM,
                w: 8,
                h: 8,
                layout: 0,
                comp: COMP_GRAY,
                rgba: zero_rgba,
            },
            bntx::fixture::Fake {
                name: PAUSE_TEX_NAME,
                fmt: 0x1d01,
                w: PAUSE_BOX_X + PAUSE_BOX_W,
                h: PAUSE_BOX_Y + PAUSE_BOX_H,
                layout: 0,
                comp: COMP_RGBA,
                rgba: zero_rgba,
            },
            bntx::fixture::Fake {
                name: END_TEX_NAME,
                fmt: BC4_UNORM,
                w: END_W,
                h: END_SRC_H,
                layout: 4,
                comp: [1, 1, 1, 2],
                rgba: zero_rgba,
            },
        ]);
        let mut raw_pause: Vec<u8> = bad_pause.clone();
        let err_pause: E = patch_bntx_raw(&mut raw_pause, 16, 49).unwrap_err();
        assert!(matches!(err_pause, E::Format(_)), "got {err_pause}");
        assert_eq!(raw_pause, bad_pause);

        let mut trunc: Vec<u8> = bntx::fixture::build(&[
            bntx::fixture::Fake {
                name: TEX_NAME,
                fmt: bntx::ASTC_4X4_SRGB,
                w: 8,
                h: 8,
                layout: 0,
                comp: COMP_RGBA,
                rgba: zero_rgba,
            },
            bntx::fixture::Fake {
                name: END_TEX_NAME,
                fmt: BC4_UNORM,
                w: END_W,
                h: END_SRC_H,
                layout: 4,
                comp: [1, 1, 1, 2],
                rgba: zero_rgba,
            },
            bntx::fixture::Fake {
                name: PAUSE_TEX_NAME,
                fmt: bntx::ASTC_4X4_SRGB,
                w: PAUSE_BOX_X + PAUSE_BOX_W,
                h: PAUSE_BOX_Y + PAUSE_BOX_H,
                layout: 0,
                comp: COMP_RGBA,
                rgba: zero_rgba,
            },
        ]);
        let ts: Vec<bntx::Tex> = bntx::parse(&trunc).unwrap();
        let pause_off: usize = bntx::find(&ts, PAUSE_TEX_NAME).unwrap().off;
        trunc.truncate(pause_off + 16);
        let err_oob: E = patch_bntx_raw(&mut trunc, 16, 49).unwrap_err();
        assert!(matches!(err_oob, E::Format("heat hud: ASTC write out of bounds")), "got {err_oob}");
    }

    #[test]
    fn apply_bntx_for_patch_gates_heat_mode_and_settles_starting_age() {
        let root: PB = std::env::temp_dir().join(format!("ootrr_heat_hud_patch_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let bad_dir: PB = root.join("bad");
        let off_dir: PB = root.join("off");
        let missing_dir: PB = root.join("missing");
        fs::create_dir_all(&bad_dir).unwrap();
        fs::create_dir_all(&off_dir).unwrap();
        fs::create_dir_all(&missing_dir).unwrap();

        assert!(apply_bntx_for_patch(&bad_dir, P::new("nonexistent_romfs"), "not_valid_settings", "seed").is_err());
        assert_eq!(fs::read_dir(&bad_dir).unwrap().count(), 0);

        let mut off_s: crate::settings::Settings = crate::settings::Settings::default();
        off_s.set(crate::start_age::SETTING, crate::settings::Value::s("random")).unwrap();
        let off_str: String = off_s.encode().unwrap();
        apply_bntx_for_patch(&off_dir, P::new("nonexistent_romfs"), &off_str, "seed").unwrap();
        assert_eq!(fs::read_dir(&off_dir).unwrap().count(), 0);

        let mut hud_s: crate::settings::Settings = crate::settings::Settings::default();
        hud_s.set(crate::heat::SETTING, crate::settings::Value::s("hud")).unwrap();
        hud_s.set(crate::start_age::SETTING, crate::settings::Value::s("random")).unwrap();
        let hud_str: String = hud_s.encode().unwrap();
        assert!(apply_bntx_for_patch(&missing_dir, P::new("nonexistent_romfs"), &hud_str, "hud_patch_seed").is_err());

        let p: PB = ootrr_game::test_romfs::path();
        if !p.join("Pack/ZsDic.pack.zs").is_file() {
            let _ = fs::remove_dir_all(&root);
            eprintln!("skipped: no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return;
        }

        let settled: crate::settings::Settings = crate::start_age::settle(&hud_s, "hud_patch_seed").unwrap();
        assert_ne!(settled.text(crate::start_age::SETTING).unwrap(), "random");
        assert!(crate::entropy::score(&hud_s).total > crate::entropy::score(&settled).total);

        let patch_dir: PB = root.join("patch");
        let settled_dir: PB = root.join("settled");
        let raw_dir: PB = root.join("unsettled");
        fs::create_dir_all(&patch_dir).unwrap();
        fs::create_dir_all(&settled_dir).unwrap();
        fs::create_dir_all(&raw_dir).unwrap();

        apply_bntx_for_patch(&patch_dir, &p, &hud_str, "hud_patch_seed").unwrap();
        apply_bntx_for(&settled_dir, &p, &settled).unwrap();
        apply_bntx_for(&raw_dir, &p, &hud_s).unwrap();

        let patch_bntx: Vec<u8> = fs::read(patch_dir.join("romfs").join(BNTX_PATH)).unwrap();
        let settled_bntx: Vec<u8> = fs::read(settled_dir.join("romfs").join(BNTX_PATH)).unwrap();
        let raw_bntx: Vec<u8> = fs::read(raw_dir.join("romfs").join(BNTX_PATH)).unwrap();
        assert_eq!(patch_bntx, settled_bntx);
        assert_ne!(patch_bntx, raw_bntx);

        let _ = fs::remove_dir_all(&root);
    }
}
