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
pub const TEX_NAME: &str = "SelectItemBase_00";

const VANILLA_SIZE: f32 = 380.0;
const EXTENDED_W: f32 = 506.66666;
const EXTENDED_X: f32 = 63.333332;

const BUIL_EDITS: [(usize, f32, f32); 2] = [
    (0x82c, 0.0, EXTENDED_X),
    (0x83c, VANILLA_SIZE, EXTENDED_W),
];

const ICON_SRC: usize = 64;
const ICON_SIZE: usize = 28;
const ICON_GAP: usize = 4;
const DIGIT_W: usize = 12;
const DIGIT_H: usize = 19;
const DIGIT_PAD: usize = 2;
const DIGIT_ADV: usize = 14;
const ROW_OFFSET: usize = 24;

fn slot_tex_w(w: usize) -> usize {
    (w * 3 + 2) / 4
}

const DICE_RGBA: &[u8] = include_bytes!("assets/dice.rgba");
const FLAME_RGBA: &[u8] = include_bytes!("assets/flame.rgba");

const OUTLINE_RGB: [u8; 3] = [20, 17, 14];
const FILL_TOP_RGB: [u8; 3] = [234, 226, 208];
const FILL_BOT_RGB: [u8; 3] = [204, 192, 168];

const DIGITS: [[&str; DIGIT_H]; 10] = [
    [
        "...######...",
        "..########..",
        ".###....###.",
        "###......###",
        "###......###",
        "###......###",
        "###......###",
        "###......###",
        "###......###",
        "###......###",
        "###......###",
        "###......###",
        "###......###",
        "###......###",
        "###......###",
        "###......###",
        ".###....###.",
        "..########..",
        "...######...",
    ],
    [
        ".....###....",
        "....####....",
        "..######....",
        ".#######....",
        "....####....",
        "....####....",
        "....####....",
        "....####....",
        "....####....",
        "....####....",
        "....####....",
        "....####....",
        "....####....",
        "....####....",
        "....####....",
        "....####....",
        "....####....",
        ".##########.",
        ".##########.",
    ],
    [
        "..########..",
        ".##########.",
        "###......###",
        "###......###",
        ".........###",
        ".........###",
        "........###.",
        ".......###..",
        "......###...",
        ".....###....",
        "....###.....",
        "...###......",
        "..###.......",
        ".###........",
        "###.........",
        "###.......#.",
        "###......###",
        "############",
        "############",
    ],
    [
        "..########..",
        ".##########.",
        "###......###",
        "##.......###",
        ".........###",
        "........###.",
        ".......###..",
        ".....####...",
        "....######..",
        ".....######.",
        "........###.",
        ".........###",
        ".........###",
        ".........###",
        ".........###",
        "##.......###",
        "###......###",
        ".##########.",
        "..########..",
    ],
    [
        ".......###..",
        "......####..",
        ".....#####..",
        "....######..",
        "...###.###..",
        "..###..###..",
        ".###...###..",
        "###....###..",
        "###....###..",
        "###....###..",
        "###....###..",
        "############",
        "############",
        ".......###..",
        ".......###..",
        ".......###..",
        ".......###..",
        ".....#######",
        ".....#######",
    ],
    [
        ".##########.",
        ".##########.",
        ".###........",
        ".###........",
        ".###........",
        ".###........",
        ".###.#####..",
        ".##########.",
        ".###....###.",
        ".........###",
        ".........###",
        ".........###",
        ".........###",
        ".........###",
        ".........###",
        "##.......###",
        "###.....###.",
        ".#########..",
        "..#######...",
    ],
    [
        "....######..",
        "..########..",
        ".###....###.",
        "###......##.",
        "###.........",
        "###.........",
        "###.######..",
        "###########.",
        "####....###.",
        "###......###",
        "###......###",
        "###......###",
        "###......###",
        "###......###",
        "###......###",
        "###......###",
        ".###....###.",
        "..########..",
        "...######...",
    ],
    [
        "############",
        "############",
        "##.......###",
        "#.......###.",
        "........###.",
        ".......###..",
        ".......###..",
        "......###...",
        "......###...",
        ".....###....",
        ".....###....",
        "....###.....",
        "....###.....",
        "....###.....",
        "...###......",
        "...###......",
        "...###......",
        "...###......",
        "...###......",
    ],
    [
        "..########..",
        ".##########.",
        "###......###",
        "###......###",
        "###......###",
        "###......###",
        ".###....###.",
        "..########..",
        "...######...",
        "..########..",
        ".###....###.",
        "###......###",
        "###......###",
        "###......###",
        "###......###",
        "###......###",
        "###......###",
        ".##########.",
        "..########..",
    ],
    [
        "...######...",
        "..########..",
        ".###....###.",
        "###......###",
        "###......###",
        "###......###",
        "###......###",
        "###......###",
        "###......###",
        ".###....####",
        "..##########",
        "...######.##",
        ".........###",
        ".........###",
        "........###.",
        ".##.....###.",
        ".###...###..",
        "..#######...",
        "...#####....",
    ],
];

fn read_f32(b: &[u8], off: usize) -> Res<f32> {
    let s: &[u8] = b.get(off..off + 4).ok_or(E::Format("heat hud: PaItemBtn_00.buil too short"))?;
    Ok(f32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

pub fn patch_buil(raw: &[u8]) -> Res<Vec<u8>> {
    let mut out: Vec<u8> = raw.to_vec();
    for (off, expected, next) in BUIL_EDITS {
        let got: f32 = read_f32(&out, off)?;
        if (got - expected).abs() > 0.001 {
            return Err(E::Msg(format!("heat hud: unexpected float at {off:#x}: {got} (expected {expected})")));
        }
        out[off..off + 4].copy_from_slice(&next.to_le_bytes());
    }
    Ok(out)
}

pub fn patch_blarc(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    let data: Vec<u8> = sarc::get(&es, BUIL_NAME).ok_or(E::Format("heat hud: PaItemBtn_00.buil missing from Common.blarc"))?.data.clone();
    let updated: Vec<u8> = patch_buil(&data)?;
    if !sarc::set(&mut es, BUIL_NAME, updated) {
        return Err(E::Format("heat hud: failed to replace PaItemBtn_00.buil"));
    }
    sarc::write(&es)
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

fn blit_icon(dst: &mut Img, rgba: &[u8], x0: usize, y0: usize, size: usize) {
    let scale: f32 = ICON_SRC as f32 / size as f32;
    for dy in 0..size {
        if y0 + dy >= dst.h {
            continue;
        }
        let sy0: f32 = dy as f32 * scale;
        let sy1: f32 = (dy + 1) as f32 * scale;
        let iy0: usize = sy0.floor() as usize;
        let iy1: usize = (sy1.ceil() as usize).min(ICON_SRC);
        for dx in 0..size {
            if x0 + dx >= dst.w {
                continue;
            }
            let sx0: f32 = dx as f32 * scale;
            let sx1: f32 = (dx + 1) as f32 * scale;
            let ix0: usize = sx0.floor() as usize;
            let ix1: usize = (sx1.ceil() as usize).min(ICON_SRC);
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
                    let idx: usize = (sy * ICON_SRC + sx) * 4;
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

fn glyph_hit(d: usize, x: isize, y: isize) -> bool {
    if x < 0 || y < 0 || x >= DIGIT_W as isize || y >= DIGIT_H as isize {
        return false;
    }
    DIGITS[d][y as usize].as_bytes()[x as usize] == b'#'
}

fn draw_digit(dst: &mut Img, d: usize, x0: usize, y0: usize) {
    let bw: usize = DIGIT_W + DIGIT_PAD * 2;
    let bh: usize = DIGIT_H + DIGIT_PAD * 2;
    for py in 0..bh {
        let ty: usize = y0 + py;
        if ty >= dst.h {
            continue;
        }
        let gy: isize = py as isize - DIGIT_PAD as isize;
        for px in 0..bw {
            let tx: usize = x0 + px;
            if tx >= dst.w {
                continue;
            }
            let gx: isize = px as isize - DIGIT_PAD as isize;
            if glyph_hit(d, gx, gy) {
                let t: f32 = (gy.clamp(0, DIGIT_H as isize - 1) as f32) / (DIGIT_H - 1) as f32;
                let c: [u8; 4] = [
                    (FILL_TOP_RGB[0] as f32 + (FILL_BOT_RGB[0] as f32 - FILL_TOP_RGB[0] as f32) * t).round() as u8,
                    (FILL_TOP_RGB[1] as f32 + (FILL_BOT_RGB[1] as f32 - FILL_TOP_RGB[1] as f32) * t).round() as u8,
                    (FILL_TOP_RGB[2] as f32 + (FILL_BOT_RGB[2] as f32 - FILL_TOP_RGB[2] as f32) * t).round() as u8,
                    255,
                ];
                dst.put(tx, ty, c);
                continue;
            }
            let mut d2_min: i32 = 99;
            for oy in -2isize..=2 {
                for ox in -2isize..=2 {
                    if glyph_hit(d, gx + ox, gy + oy) {
                        let d2: i32 = (ox * ox + oy * oy) as i32;
                        if d2 < d2_min {
                            d2_min = d2;
                        }
                    }
                }
            }
            let oa: u8 = match d2_min {
                1 | 2 => 255,
                4 => 225,
                5 => 145,
                _ => 0,
            };
            if oa > 0 {
                let cur: [u8; 4] = dst.at(tx, ty);
                dst.put(tx, ty, blend_over(cur, [OUTLINE_RGB[0], OUTLINE_RGB[1], OUTLINE_RGB[2], oa]));
            }
        }
    }
}

fn draw_row(dst: &mut Img, cy: usize, icon: &[u8], value: u32) {
    let text: String = value.min(999).to_string();
    let n: usize = text.len();
    let text_w: usize = n.saturating_sub(1) * DIGIT_ADV + DIGIT_W + DIGIT_PAD * 2;
    let total_w: usize = ICON_SIZE + ICON_GAP + text_w;
    let x0: usize = dst.w.saturating_sub(total_w) / 2;
    let icon_y: usize = cy.saturating_sub(ICON_SIZE / 2);
    let digit_h_tot: usize = DIGIT_H + DIGIT_PAD * 2;
    let digit_y: usize = cy.saturating_sub(digit_h_tot / 2);
    blit_icon(dst, icon, x0, icon_y, ICON_SIZE);
    let mut dx: usize = x0 + ICON_SIZE + ICON_GAP;
    for ch in text.bytes() {
        let d: usize = (ch - b'0') as usize;
        draw_digit(dst, d, dx, digit_y);
        dx += DIGIT_ADV;
    }
}

pub fn compose_canvas(vanilla: &Img, heat: u32, entropy: u32) -> Img {
    let slot_w: usize = slot_tex_w(vanilla.w);
    let badge_w: usize = vanilla.w.saturating_sub(slot_w);
    let badge_virt_w: usize = ((badge_w * 4) / 3).max(1);
    let mid_y: usize = vanilla.h / 2;
    let mut out: Img = Img::new(vanilla.w, vanilla.h);
    resample_horiz(vanilla, &mut out, 0, slot_w);

    let mut badge: Img = Img::new(badge_virt_w, vanilla.h);
    if heat > 0 {
        draw_row(&mut badge, mid_y.saturating_sub(ROW_OFFSET), DICE_RGBA, entropy);
        draw_row(&mut badge, mid_y + ROW_OFFSET, FLAME_RGBA, heat);
    } else {
        draw_row(&mut badge, mid_y, DICE_RGBA, entropy);
    }
    resample_horiz(&badge, &mut out, slot_w, badge_w);
    out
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
            raw[addr..addr + 16].copy_from_slice(&blk);
        }
    }
    Ok(())
}

pub fn apply_bntx(mod_root: &P, romfs: &P, heat: u32, entropy: u32) -> Res<()> {
    let mut rf: Romfs = Romfs::open(romfs)?;
    let van_z: Vec<u8> = rf.read(BNTX_PATH)?;
    let out_path: PB = mod_root.join("romfs").join(BNTX_PATH);
    let src_z: Vec<u8> = if out_path.is_file() { fs::read(&out_path)? } else { van_z.clone() };
    let mut raw: Vec<u8> = rf.zs.decompress(&src_z)?;
    patch_bntx_raw(&mut raw, heat, entropy)?;
    let z: Vec<u8> = match title_logo::splice(&van_z, &raw)? {
        Some(z) => z,
        None => title_logo::compress(&raw)?,
    };
    if let Some(par) = out_path.parent() {
        fs::create_dir_all(par)?;
    }
    fs::write(out_path, z)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn icons_and_canvas_layout_keep_transparent_backdrop_and_hide_zero_heat() {
        assert_eq!(DICE_RGBA.len(), ICON_SRC * ICON_SRC * 4);
        assert_eq!(FLAME_RGBA.len(), ICON_SRC * ICON_SRC * 4);

        let blank: Img = Img::new(253, 253);
        let slot_w: usize = slot_tex_w(blank.w);
        let c_both: Img = compose_canvas(&blank, 16, 49);
        let c_zero: Img = compose_canvas(&blank, 0, 49);

        assert_eq!(c_both.at(slot_w + 2, 10), [0, 0, 0, 0]);
        assert_eq!(c_both.at(slot_w + 2, 240), [0, 0, 0, 0]);
        assert_eq!(c_zero.at(slot_w + 2, 10), [0, 0, 0, 0]);

        let count_alpha = |im: &Img, y0: usize, y1: usize| -> usize {
            let mut n: usize = 0;
            for y in y0..y1 {
                for x in slot_w..im.w {
                    if im.at(x, y)[3] > 32 {
                        n += 1;
                    }
                }
            }
            n
        };

        assert!(count_alpha(&c_both, 82, 118) > 100);
        assert!(count_alpha(&c_both, 134, 170) > 100);
        assert!(count_alpha(&c_zero, 108, 144) > 100);
        assert_eq!(count_alpha(&c_zero, 146, 200), 0);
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
        let es: Vec<Entry> = sarc::parse(&blarc_out).unwrap();
        let buil: &[u8] = &sarc::get(&es, BUIL_NAME).unwrap().data;
        for (off, _, next) in BUIL_EDITS {
            assert!((read_f32(buil, off).unwrap() - next).abs() < 0.001);
        }
        assert!(patch_buil(buil).is_err());

        let mut bntx_both: Vec<u8> = rf.read_zs(BNTX_PATH).unwrap();
        let mut bntx_zero: Vec<u8> = bntx_both.clone();
        let t0: Instant = Instant::now();
        patch_bntx_raw(&mut bntx_both, 16, 49).unwrap();
        let dt_ms: u128 = t0.elapsed().as_millis();
        eprintln!("ASTC 4x4 encode of SelectItemBase_00 took {dt_ms} ms");
        patch_bntx_raw(&mut bntx_zero, 0, 49).unwrap();
        assert_ne!(bntx_both, bntx_zero);

        let ts: Vec<bntx::Tex> = bntx::parse(&bntx_both).unwrap();
        let tex: &bntx::Tex = bntx::find(&ts, TEX_NAME).unwrap();
        let slot_w: usize = slot_tex_w(tex.w);
        let (dec_both, failed_both): (Img, usize) = bntx::decode(&bntx_both, tex).unwrap();
        let (dec_zero, failed_zero): (Img, usize) = bntx::decode(&bntx_zero, tex).unwrap();
        assert_eq!(failed_both, 0);
        assert_eq!(failed_zero, 0);

        assert_eq!(dec_both.at(slot_w + 4, 8), [0, 0, 0, 0]);
        assert_eq!(dec_both.at(slot_w + 4, tex.h - 8), [0, 0, 0, 0]);
        let mut bot_px_both: usize = 0;
        let mut bot_px_zero: usize = 0;
        for y in 146..170 {
            for x in slot_w..tex.w {
                if dec_both.at(x, y)[3] > 64 {
                    bot_px_both += 1;
                }
                if dec_zero.at(x, y)[3] > 64 {
                    bot_px_zero += 1;
                }
            }
        }
        assert!(bot_px_both > 80);
        assert_eq!(bot_px_zero, 0);
    }
}
