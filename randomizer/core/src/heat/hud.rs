use std::fs;
use std::path::Path as P;

use ootrr_cosmetics::{hash_art::flat_block, title_logo};
use ootrr_game::tex::{bntx, swizzle};

use crate::error::{Error as E, Res};
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::staging::Out;

pub const BLARC_PATH: &str = "UI/Layout2Archive/Common.Product.100.Nin_Ounce_NVN2.blarc.zs";
pub const BNTX_PATH: &str = "UI/Layout2Archive/Common.Product.100.Nin_Ounce_NVN2.bntx.zs";
pub const BUIL_NAME: &str = "PaItemBtn_00.buil";
pub const TEX_NAME: &str = "SelectItemBase_00";

const BUIL_EDITS: [(usize, f32, f32); 8] = [
    (0x830, 0.0, -190.0),
    (0x840, 380.0, 760.0),
    (0x5ef0, 380.0, 760.0),
    (0x5ef8, 380.0, 760.0),
    (0x5f00, 460.0, 840.0),
    (0x5fd0, 0.0, -190.0),
    (0x5fd8, 0.0, -190.0),
    (0x5fe0, 40.0, -150.0),
];

const PILL_W: usize = 56;
const PILL_H: usize = 9;
const PILL_X: usize = 4;
const PILL_Y_TOP: usize = 41;
const PILL_Y_BOT: usize = 52;

const SKULL: [&str; 5] = [
    "..WWWWWWWW..",
    "WWWWWWWWWWWW",
    "WWKKWWWWKKWW",
    "WWWWWWWWWWWW",
    "..WWKKWWKK..",
];

const DICE: [&str; 5] = [
    "WWWWWWWWWWWW",
    "WWKKWWWWKKWW",
    "WWWWWWWWWWWW",
    "WWKKWWWWKKWW",
    "WWWWWWWWWWWW",
];

const DIGITS: [[&str; 5]; 10] = [
    ["WWWWWW", "WW..WW", "WW..WW", "WW..WW", "WWWWWW"],
    ["..WW..", "WWWW..", "..WW..", "..WW..", "WWWWWW"],
    ["WWWWWW", "....WW", "WWWWWW", "WW....", "WWWWWW"],
    ["WWWWWW", "....WW", "..WWWW", "....WW", "WWWWWW"],
    ["WW..WW", "WW..WW", "WWWWWW", "....WW", "....WW"],
    ["WWWWWW", "WW....", "WWWWWW", "....WW", "WWWWWW"],
    ["WWWWWW", "WW....", "WWWWWW", "WW..WW", "WWWWWW"],
    ["WWWWWW", "....WW", "...WW.", "..WW..", "..WW.."],
    ["WWWWWW", "WW..WW", "WWWWWW", "WW..WW", "WWWWWW"],
    ["WWWWWW", "WW..WW", "WWWWWW", "....WW", "WWWWWW"],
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

fn draw_pill(raw: &mut [u8], tex: &bntx::Tex, by0: usize, icon: &[&str; 5], value: u32) {
    let wb: usize = tex.w.div_ceil(4);
    let pill: [u8; 16] = flat_block([16, 20, 28, 235]);
    let rim: [u8; 16] = flat_block([168, 176, 188, 205]);
    let ivory: [u8; 16] = flat_block([248, 246, 240, 255]);
    let hole: [u8; 16] = flat_block([16, 20, 28, 255]);
    let mut grid: [[u8; PILL_W]; PILL_H] = [[b'D'; PILL_W]; PILL_H];

    for x in 0..PILL_W {
        grid[0][x] = if x < 2 || x >= PILL_W - 2 { b'.' } else { b'B' };
        grid[PILL_H - 1][x] = if x < 2 || x >= PILL_W - 2 { b'.' } else { b'B' };
    }
    grid[1][0] = b'.';
    grid[1][1] = b'B';
    grid[1][PILL_W - 2] = b'B';
    grid[1][PILL_W - 1] = b'.';
    grid[PILL_H - 2][0] = b'.';
    grid[PILL_H - 2][1] = b'B';
    grid[PILL_H - 2][PILL_W - 2] = b'B';
    grid[PILL_H - 2][PILL_W - 1] = b'.';
    for row in grid.iter_mut().take(PILL_H - 2).skip(2) {
        row[0] = b'B';
        row[PILL_W - 1] = b'B';
    }

    for (dy, r) in icon.iter().enumerate() {
        for (dx, ch) in r.bytes().enumerate() {
            if ch != b'.' {
                grid[2 + dy][4 + dx] = ch;
            }
        }
    }

    let text: String = value.min(999).to_string();
    let total_w: usize = text.len() * 6 + text.len().saturating_sub(1) * 2;
    let mut x0: usize = 22 + (30usize.saturating_sub(total_w)) / 2;
    for ch in text.bytes() {
        let d: usize = (ch - b'0') as usize;
        for (dy, r) in DIGITS[d].iter().enumerate() {
            for (dx, px) in r.bytes().enumerate() {
                if px == b'W' && x0 + dx < PILL_W - 2 {
                    grid[2 + dy][x0 + dx] = b'W';
                }
            }
        }
        x0 += 8;
    }

    for (dy, row) in grid.iter().enumerate() {
        for (dx, ch) in row.iter().enumerate() {
            let blk: Option<[u8; 16]> = match *ch {
                b'B' => Some(rim),
                b'D' => Some(pill),
                b'W' => Some(ivory),
                b'K' => Some(hole),
                _ => None,
            };
            if let Some(b) = blk {
                let a: usize = tex.off + swizzle::addr(PILL_X + dx, by0 + dy, wb, tex.gobs);
                raw[a..a + 16].copy_from_slice(&b);
            }
        }
    }
}

pub fn patch_bntx_raw(raw: &mut [u8], heat: u32, entropy: u32) -> Res<()> {
    let ts: Vec<bntx::Tex> = bntx::parse(raw)?;
    let tex: bntx::Tex = bntx::find(&ts, TEX_NAME).ok_or(E::Format("heat hud: SelectItemBase_00 missing from Common.bntx"))?.clone();
    let (img, _): (ootrr_game::tex::image::Img, usize) = bntx::decode(raw, &tex)?;
    let wb: usize = tex.w.div_ceil(4);
    let hb: usize = tex.h.div_ceil(4);
    let clear: [u8; 16] = flat_block([0, 0, 0, 0]);

    for by in 0..hb {
        for bx in 0..wb {
            let blk: [u8; 16] = if by < 32 {
                let mut r: u64 = 0;
                let mut g: u64 = 0;
                let mut b: u64 = 0;
                let mut a: u64 = 0;
                let mut n: u64 = 0;
                for dy in 0..8 {
                    let sy: usize = (by * 8 + dy).min(img.h - 1);
                    for dx in 0..4 {
                        let sx: usize = (bx * 4 + dx).min(img.w - 1);
                        let c: [u8; 4] = img.at(sx, sy);
                        r += c[0] as u64;
                        g += c[1] as u64;
                        b += c[2] as u64;
                        a += c[3] as u64;
                        n += 1;
                    }
                }
                flat_block([(r / n) as u8, (g / n) as u8, (b / n) as u8, (a / n) as u8])
            } else {
                clear
            };
            let addr: usize = tex.off + swizzle::addr(bx, by, wb, tex.gobs);
            raw[addr..addr + 16].copy_from_slice(&blk);
        }
    }

    if heat > 0 {
        draw_pill(raw, &tex, PILL_Y_TOP, &SKULL, heat);
        draw_pill(raw, &tex, PILL_Y_BOT, &DICE, entropy);
    } else {
        draw_pill(raw, &tex, PILL_Y_TOP, &DICE, entropy);
    }
    Ok(())
}

pub fn apply_bntx(mod_root: &P, romfs: &P, heat: u32, entropy: u32) -> Res<()> {
    let mut rf: Romfs = Romfs::open(romfs)?;
    let van_z: Vec<u8> = rf.read(BNTX_PATH)?;
    let out_path: std::path::PathBuf = mod_root.join("romfs").join(BNTX_PATH);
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
    use std::path::PathBuf as PB;

    #[test]
    fn real_romfs_buil_and_bntx_patch_cleanly_and_hide_zero_heat() {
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
        patch_bntx_raw(&mut bntx_both, 16, 49).unwrap();
        patch_bntx_raw(&mut bntx_zero, 0, 49).unwrap();
        assert_ne!(bntx_both, bntx_zero);

        let ts: Vec<bntx::Tex> = bntx::parse(&bntx_zero).unwrap();
        let tex: &bntx::Tex = bntx::find(&ts, TEX_NAME).unwrap();
        let wb: usize = tex.w.div_ceil(4);
        let clear: [u8; 16] = flat_block([0, 0, 0, 0]);
        let bot_addr: usize = tex.off + swizzle::addr(PILL_X + 10, PILL_Y_BOT + 4, wb, tex.gobs);
        assert_eq!(&bntx_zero[bot_addr..bot_addr + 16], &clear);
        assert_ne!(&bntx_both[bot_addr..bot_addr + 16], &clear);
    }
}
