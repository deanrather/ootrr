use std::fs;
use std::path::{Path as P, PathBuf as PB};

use crate::error::{Error as E, Res};
use crate::hash_art::{self as art, flat_block};
use crate::heat::score::{QR_CHARS, QR_MAX};
use crate::romfs::Romfs;
use crate::tex::bntx::{self, Tex};
use crate::tex::swizzle;
use crate::title_logo::{self as logo, Patch};

pub const SIZE: usize = 21;
pub const QUIET: usize = 2;
pub const MATRIX_PADDED: usize = SIZE + 2 * QUIET;
pub const MODULE_PX: usize = 4;
pub const SIDE_PX: usize = MATRIX_PADDED * MODULE_PX;
pub const QR_LEFT: usize = 1544;
pub const QR_TOP: usize = 1148;
pub const DATA_CODEWORDS: usize = 16;
pub const EC_CODEWORDS: usize = 10;
pub const MASKS: usize = 8;
pub const DARK: [u8; 4] = [0, 0, 0, 255];
pub const LIGHT: [u8; 4] = [255, 255, 255, 255];
pub const SETTING_WHERE: &str = "turn off \"Heat QR on title screen\" in the Heat settings";
const PRIM: u16 = 0x11D;
const FORMAT_POLY: u16 = 0x537;
const FORMAT_MASK: u16 = 0x5412;
const EC_M: u16 = 0b00;
const MODE_ALNUM: u32 = 0b0010;
const COUNT_BITS: usize = 9;
const PAD: [u8; 2] = [0xEC, 0x11];
const N1: u32 = 3;
const N2: u32 = 3;
const N3: u32 = 40;
const N4: u32 = 10;

pub fn gf_mul(a: u8, b: u8) -> u8 {
    let mut x: u16 = u16::from(a);
    let mut y: u8 = b;
    let mut out: u16 = 0;
    while y != 0 {
        if y & 1 != 0 {
            out ^= x;
        }
        x <<= 1;
        if x & 0x100 != 0 {
            x ^= PRIM;
        }
        y >>= 1;
    }
    out as u8
}

pub fn generator() -> [u8; EC_CODEWORDS] {
    let mut g: Vec<u8> = vec![1];
    let mut root: u8 = 1;
    for _ in 0..EC_CODEWORDS {
        let mut next: Vec<u8> = vec![0; g.len() + 1];
        for (i, c) in g.iter().enumerate() {
            next[i] ^= *c;
            next[i + 1] ^= gf_mul(*c, root);
        }
        g = next;
        root = gf_mul(root, 2);
    }
    let mut out: [u8; EC_CODEWORDS] = [0; EC_CODEWORDS];
    out.copy_from_slice(&g[1..]);
    out
}

pub fn ec_codewords(data: &[u8]) -> [u8; EC_CODEWORDS] {
    let g: [u8; EC_CODEWORDS] = generator();
    let mut r: [u8; EC_CODEWORDS] = [0; EC_CODEWORDS];
    for d in data {
        let f: u8 = d ^ r[0];
        r.copy_within(1.., 0);
        r[EC_CODEWORDS - 1] = 0;
        for (i, c) in g.iter().enumerate() {
            r[i] ^= gf_mul(*c, f);
        }
    }
    r
}

fn values(payload: &str) -> Res<Vec<u32>> {
    if payload.len() > QR_MAX {
        return Err(E::Msg(format!("heat QR: {payload:?} is longer than {QR_MAX} characters")));
    }
    payload.chars().map(|c| QR_CHARS.find(c).map(|i| i as u32).ok_or_else(|| E::Msg(format!("heat QR: {c:?} in {payload:?} is not a QR alphanumeric character")))).collect()
}

fn push(bits: &mut Vec<bool>, v: u32, n: usize) {
    for i in (0..n).rev() {
        bits.push((v >> i) & 1 == 1);
    }
}

pub fn data_codewords(payload: &str) -> Res<[u8; DATA_CODEWORDS]> {
    let vals: Vec<u32> = values(payload)?;
    let cap: usize = DATA_CODEWORDS * 8;
    let mut bits: Vec<bool> = Vec::with_capacity(cap);
    push(&mut bits, MODE_ALNUM, 4);
    push(&mut bits, vals.len() as u32, COUNT_BITS);
    for pair in vals.chunks(2) {
        match pair {
            [a, b] => push(&mut bits, *a * 45 + *b, 11),
            [a] => push(&mut bits, *a, 6),
            _ => {}
        }
    }
    if bits.len() > cap {
        return Err(E::Msg(format!("heat QR: {payload:?} does not fit a version 1-M code")));
    }
    let term: usize = (cap - bits.len()).min(4);
    push(&mut bits, 0, term);
    while bits.len() % 8 != 0 {
        bits.push(false);
    }
    let mut out: [u8; DATA_CODEWORDS] = [0; DATA_CODEWORDS];
    for (i, byte) in bits.chunks(8).enumerate() {
        out[i] = byte.iter().fold(0u8, |a, b| (a << 1) | u8::from(*b));
    }
    let used: usize = bits.len() / 8;
    for (k, slot) in out[used..].iter_mut().enumerate() {
        *slot = PAD[k % 2];
    }
    Ok(out)
}

pub fn format_bits(mask: usize) -> u16 {
    let d: u16 = (EC_M << 3) | (mask as u16 & 7);
    let mut r: u16 = d;
    for _ in 0..10 {
        r = (r << 1) ^ ((r >> 9) * FORMAT_POLY);
    }
    ((d << 10) | r) ^ FORMAT_MASK
}

pub fn mask_hit(mask: usize, x: usize, y: usize) -> bool {
    match mask {
        0 => (x + y) % 2 == 0,
        1 => y % 2 == 0,
        2 => x % 3 == 0,
        3 => (x + y) % 3 == 0,
        4 => (x / 3 + y / 2) % 2 == 0,
        5 => x * y % 2 + x * y % 3 == 0,
        6 => (x * y % 2 + x * y % 3) % 2 == 0,
        _ => ((x + y) % 2 + x * y % 3) % 2 == 0,
    }
}

#[derive(Clone)]
struct Grid {
    dark: Vec<bool>,
    func: Vec<bool>,
}

impl Grid {
    fn set(&mut self, x: usize, y: usize, v: bool) {
        let i: usize = y * SIZE + x;
        self.dark[i] = v;
        self.func[i] = true;
    }
}

fn draw_format(g: &mut Grid, mask: usize) {
    let bits: u16 = format_bits(mask);
    let bit = |i: usize| (bits >> i) & 1 == 1;
    for i in 0..=5 {
        g.set(8, i, bit(i));
    }
    g.set(8, 7, bit(6));
    g.set(8, 8, bit(7));
    g.set(7, 8, bit(8));
    for i in 9..15 {
        g.set(14 - i, 8, bit(i));
    }
    for i in 0..8 {
        g.set(SIZE - 1 - i, 8, bit(i));
    }
    for i in 8..15 {
        g.set(8, SIZE - 15 + i, bit(i));
    }
    g.set(8, SIZE - 8, true);
}

fn base() -> Grid {
    let mut g: Grid = Grid { dark: vec![false; SIZE * SIZE], func: vec![false; SIZE * SIZE] };
    for i in 0..SIZE {
        g.set(6, i, i % 2 == 0);
        g.set(i, 6, i % 2 == 0);
    }
    for (cx, cy) in [(3i32, 3i32), (SIZE as i32 - 4, 3), (3, SIZE as i32 - 4)] {
        for dy in -4i32..=4 {
            for dx in -4i32..=4 {
                let (x, y): (i32, i32) = (cx + dx, cy + dy);
                if (0..SIZE as i32).contains(&x) && (0..SIZE as i32).contains(&y) {
                    let d: i32 = dx.abs().max(dy.abs());
                    g.set(x as usize, y as usize, d != 2 && d != 4);
                }
            }
        }
    }
    draw_format(&mut g, 0);
    g
}

fn place(g: &mut Grid, cw: &[u8]) {
    let n: usize = cw.len() * 8;
    let mut i: usize = 0;
    let mut right: usize = SIZE - 1;
    loop {
        if right == 6 {
            right = 5;
        }
        let up: bool = ((right + 1) & 2) == 0;
        for vert in 0..SIZE {
            for j in 0..2 {
                let x: usize = right - j;
                let y: usize = if up { SIZE - 1 - vert } else { vert };
                let k: usize = y * SIZE + x;
                if !g.func[k] && i < n {
                    g.dark[k] = (cw[i >> 3] >> (7 - (i & 7))) & 1 == 1;
                    i += 1;
                }
            }
        }
        if right < 2 {
            break;
        }
        right -= 2;
    }
}

fn line_penalty(line: &[bool]) -> u32 {
    let mut out: u32 = 0;
    let mut run: usize = 1;
    for b in 1..=line.len() {
        if b < line.len() && line[b] == line[b - 1] {
            run += 1;
            continue;
        }
        if run >= 5 {
            out += N1 + (run - 5) as u32;
        }
        run = 1;
    }
    let mut ext: Vec<bool> = vec![false; 4];
    ext.extend_from_slice(line);
    ext.extend_from_slice(&[false; 4]);
    let core: [bool; 7] = [true, false, true, true, true, false, true];
    for w in ext.windows(11) {
        let before: bool = w[..4].iter().all(|v| !*v) && w[4..] == core;
        let after: bool = w[..7] == core && w[7..].iter().all(|v| !*v);
        if before || after {
            out += N3;
        }
    }
    out
}

fn penalty(d: &[bool]) -> u32 {
    let at = |x: usize, y: usize| d[y * SIZE + x];
    let mut out: u32 = 0;
    for a in 0..SIZE {
        let row: Vec<bool> = (0..SIZE).map(|b| at(b, a)).collect();
        let col: Vec<bool> = (0..SIZE).map(|b| at(a, b)).collect();
        out += line_penalty(&row) + line_penalty(&col);
    }
    for y in 0..SIZE - 1 {
        for x in 0..SIZE - 1 {
            let c: bool = at(x, y);
            if at(x + 1, y) == c && at(x, y + 1) == c && at(x + 1, y + 1) == c {
                out += N2;
            }
        }
    }
    let total: i64 = (SIZE * SIZE) as i64;
    let dark: i64 = d.iter().filter(|v| **v).count() as i64;
    let k: i64 = ((dark * 20 - total * 10).abs() + total - 1) / total - 1;
    if k > 0 {
        out += k as u32 * N4;
    }
    out
}

fn placed(payload: &str) -> Res<Grid> {
    let data: [u8; DATA_CODEWORDS] = data_codewords(payload)?;
    let ec: [u8; EC_CODEWORDS] = ec_codewords(&data);
    let cw: Vec<u8> = data.iter().chain(ec.iter()).copied().collect();
    let mut g: Grid = base();
    place(&mut g, &cw);
    Ok(g)
}

fn masked(g: &Grid, mask: usize) -> Vec<bool> {
    let mut t: Grid = g.clone();
    for y in 0..SIZE {
        for x in 0..SIZE {
            let k: usize = y * SIZE + x;
            if !t.func[k] && mask_hit(mask, x, y) {
                t.dark[k] = !t.dark[k];
            }
        }
    }
    draw_format(&mut t, mask);
    t.dark
}

pub fn encode_masked(payload: &str, mask: usize) -> Res<Vec<bool>> {
    if mask >= MASKS {
        return Err(E::Format("heat QR: a mask is out of range"));
    }
    Ok(masked(&placed(payload)?, mask))
}

pub fn encode(payload: &str) -> Res<Vec<bool>> {
    let g: Grid = placed(payload)?;
    let mut best: Option<(u32, Vec<bool>)> = None;
    for m in 0..MASKS {
        let d: Vec<bool> = masked(&g, m);
        let s: u32 = penalty(&d);
        let better: bool = match &best {
            Some(b) => s < b.0,
            None => true,
        };
        if better {
            best = Some((s, d));
        }
    }
    best.map(|b| b.1).ok_or(E::Format("heat QR: no mask fits"))
}

pub fn padded(qr: &[bool]) -> Res<Vec<bool>> {
    if qr.len() != SIZE * SIZE {
        return Err(E::Format("heat QR: the code is not 21 x 21 modules"));
    }
    let mut out: Vec<bool> = vec![false; MATRIX_PADDED * MATRIX_PADDED];
    for y in 0..SIZE {
        for x in 0..SIZE {
            out[(y + QUIET) * MATRIX_PADDED + x + QUIET] = qr[y * SIZE + x];
        }
    }
    Ok(out)
}

pub fn draw_into_tex(raw: &mut [u8], t: &Tex, qr: &[bool], left: usize, top: usize) -> Res<()> {
    if !bntx::supported(t.fmt) {
        return Err(E::Msg(format!("heat QR: the texture {} is not ASTC 4x4, the game files differ", t.name)));
    }
    if left % MODULE_PX != 0 || top % MODULE_PX != 0 {
        return Err(E::Format("heat QR: the code is not on whole ASTC blocks"));
    }
    if left + SIDE_PX > t.w || top + SIDE_PX > t.h {
        return Err(E::Msg(format!("heat QR: the code at {left},{top} does not fit the {}x{} texture {}", t.w, t.h, t.name)));
    }
    let pad: Vec<bool> = padded(qr)?;
    let wb: usize = t.w.div_ceil(MODULE_PX);
    let (x0, y0): (usize, usize) = (left / MODULE_PX, top / MODULE_PX);
    let (dark, light): ([u8; 16], [u8; 16]) = (flat_block(DARK), flat_block(LIGHT));
    for (i, d) in pad.iter().enumerate() {
        let a: usize = t.off + swizzle::addr(x0 + i % MATRIX_PADDED, y0 + i / MATRIX_PADDED, wb, t.gobs);
        let end: usize = a.checked_add(swizzle::BLOCK).filter(|e| *e <= raw.len() && *e <= t.off + t.size).ok_or(E::Format("heat QR: the code leaves the texture"))?;
        raw[a..end].copy_from_slice(if *d { &dark } else { &light });
    }
    Ok(())
}

pub fn drawn(raw: &[u8]) -> bool {
    let Ok(ts) = bntx::parse(raw) else {
        return false;
    };
    let (dark, light): ([u8; 16], [u8; 16]) = (flat_block(DARK), flat_block(LIGHT));
    ts.iter().filter(|t| bntx::supported(t.fmt) && t.w == art::LOGO_W && t.h == art::LOGO_H).any(|t| {
        let wb: usize = t.w.div_ceil(MODULE_PX);
        (0..MATRIX_PADDED * MATRIX_PADDED).all(|i| {
            let (x, y): (usize, usize) = (i % MATRIX_PADDED, i / MATRIX_PADDED);
            let a: usize = t.off + swizzle::addr(QR_LEFT / MODULE_PX + x, QR_TOP / MODULE_PX + y, wb, t.gobs);
            let ring: bool = x < QUIET || y < QUIET || x >= MATRIX_PADDED - QUIET || y >= MATRIX_PADDED - QUIET;
            match raw.get(a..a + swizzle::BLOCK) {
                Some(b) => b == light.as_slice() || (!ring && b == dark.as_slice()),
                None => false,
            }
        })
    })
}

fn fit(t: &Tex, f: &str) -> Res<Tex> {
    if t.w != art::LOGO_W || t.h != art::LOGO_H {
        return Err(E::Msg(format!("heat QR: the title logo in {f} is {}x{}, not {}x{}, the game files differ", t.w, t.h, art::LOGO_W, art::LOGO_H)));
    }
    Ok(t.clone())
}

fn target(raw: &[u8], rf: &mut Romfs, f: &str, p: &Patch) -> Res<Tex> {
    let ts: Vec<Tex> = bntx::parse(raw)?;
    if let Some(t) = bntx::find(&ts, &p.texture) {
        return fit(t, f);
    }
    let old: Vec<String> = bntx::parse(&rf.read_zs(f)?)?.into_iter().map(|t| t.name).collect();
    let new: Vec<&Tex> = ts.iter().filter(|t| !old.contains(&t.name) && t.w == art::LOGO_W && t.h == art::LOGO_H).collect();
    match new.as_slice() {
        [t] => fit(t, f),
        _ => Err(E::Msg(format!("heat QR: {f} has no title logo texture to draw on, the game files differ"))),
    }
}

fn check(mod_root: &P, rf: &mut Romfs, p: &Patch) -> Res<()> {
    let found: Vec<(String, String)> = logo::conflicts_by(mod_root, &p.files, rf, &|raw: &[u8]| logo::ours(raw, p) || drawn(raw));
    if found.is_empty() {
        return Ok(());
    }
    let list: Vec<String> = found.iter().map(|(m, f)| format!("\"{m}\" ({})", f.rsplit('/').next().unwrap_or(f))).collect();
    let dir: &P = mod_root.parent().unwrap_or(mod_root);
    Err(E::Msg(format!(
        "The Heat QR code on the title screen conflicts with another mod in {}: {} also changes the title screen texture the code is drawn into. To build, {SETTING_WHERE}, or move the other mod out of that folder.",
        dir.display(),
        list.join(" and ")
    )))
}

pub fn preflight(mod_root: &P, romfs: &P) -> Res<()> {
    let p: Patch = logo::patch()?;
    let mut rf: Romfs = Romfs::open(romfs)?;
    check(mod_root, &mut rf, &p)?;
    for f in &p.files {
        let raw: Vec<u8> = rf.read_zs(f)?;
        let ts: Vec<Tex> = bntx::parse(&raw)?;
        let t: &Tex = bntx::find(&ts, &p.texture).ok_or_else(|| E::Msg(format!("heat QR: {f} has no {}, the game files differ", p.texture)))?;
        fit(t, f)?;
        if !bntx::supported(t.fmt) {
            return Err(E::Msg(format!("heat QR: the title logo in {f} is not ASTC 4x4, the game files differ")));
        }
    }
    Ok(())
}

fn load(mod_root: &P, rf: &mut Romfs, f: &str) -> Res<Vec<u8>> {
    let out: PB = mod_root.join("romfs").join(f);
    if out.is_file() {
        let z: Vec<u8> = fs::read(&out)?;
        return rf.zs.decompress(&z);
    }
    rf.read_zs(f)
}

pub fn apply(mod_root: &P, romfs: &P, payload: &str) -> Res<Vec<String>> {
    let qr: Vec<bool> = encode(payload)?;
    let p: Patch = logo::patch()?;
    let mut rf: Romfs = Romfs::open(romfs)?;
    check(mod_root, &mut rf, &p)?;
    let mut jobs: Vec<(String, Vec<u8>, Tex)> = Vec::new();
    for f in &p.files {
        let raw: Vec<u8> = load(mod_root, &mut rf, f)?;
        let t: Tex = target(&raw, &mut rf, f, &p)?;
        let renamed: bool = t.name != p.texture;
        if renamed {
            jobs.clear();
        }
        jobs.push((f.clone(), raw, t));
        if renamed {
            break;
        }
    }
    let mut notes: Vec<String> = Vec::new();
    let mb = |n: usize| n as f64 / 1_048_576.0;
    for (f, mut raw, t) in jobs {
        draw_into_tex(&mut raw, &t, &qr, QR_LEFT, QR_TOP)?;
        let z: Vec<u8> = match logo::splice(&rf.read(&f)?, &raw)? {
            Some(z) => z,
            None => logo::compress(&raw)?,
        };
        let out: PB = mod_root.join("romfs").join(&f);
        if let Some(d) = out.parent() {
            fs::create_dir_all(d)?;
        }
        notes.push(format!("Heat QR: {payload} drawn on the title screen in {f} as {} ({:.1} MB)", t.name, mb(z.len())));
        fs::write(&out, z)?;
    }
    Ok(notes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tex::image::Img;

    const ALNUM: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";

    fn is_function(x: usize, y: usize) -> bool {
        (x <= 8 && y <= 8) || (x >= 13 && y <= 8) || (x <= 8 && y >= 13) || x == 6 || y == 6
    }

    fn spec_mask(m: usize, i: usize, j: usize) -> bool {
        match m {
            0 => (i + j) % 2 == 0,
            1 => i % 2 == 0,
            2 => j % 3 == 0,
            3 => (i + j) % 3 == 0,
            4 => (i / 2 + j / 3) % 2 == 0,
            5 => (i * j) % 2 + (i * j) % 3 == 0,
            6 => ((i * j) % 2 + (i * j) % 3) % 2 == 0,
            _ => ((i * j) % 3 + (i + j) % 2) % 2 == 0,
        }
    }

    fn bch_ok(raw: u16) -> bool {
        let d: u16 = raw >> 10;
        let mut r: u32 = u32::from(d) << 10;
        for b in (10..15).rev() {
            if r & (1 << b) != 0 {
                r ^= 0x537 << (b - 10);
            }
        }
        r as u16 == raw & 0x3FF
    }

    fn format_of(m: &[bool]) -> (u16, u16) {
        let at = |x: usize, y: usize| m[y * SIZE + x];
        let mut first: Vec<(usize, usize)> = (0..=5).map(|i| (8, i)).collect();
        first.extend([(8, 7), (8, 8), (7, 8)]);
        first.extend((9..15).map(|i| (14 - i, 8)));
        let mut second: Vec<(usize, usize)> = (0..8).map(|i| (SIZE - 1 - i, 8)).collect();
        second.extend((8..15).map(|i| (8, SIZE - 15 + i)));
        let read = |pos: &[(usize, usize)]| pos.iter().enumerate().fold(0u16, |a, (i, (x, y))| a | (u16::from(at(*x, *y)) << i));
        (read(&first), read(&second))
    }

    fn syndromes_zero(cw: &[u8]) -> bool {
        let mut alpha: u8 = 1;
        for _ in 0..EC_CODEWORDS {
            let s: u8 = cw.iter().fold(0u8, |a, c| gf_mul(a, alpha) ^ c);
            if s != 0 {
                return false;
            }
            alpha = gf_mul(alpha, 2);
        }
        true
    }

    fn decode(m: &[bool]) -> Result<String, String> {
        if m.len() != SIZE * SIZE {
            return Err("wrong size".to_string());
        }
        let at = |x: usize, y: usize| m[y * SIZE + x];
        if !at(8, 13) {
            return Err("no dark module".to_string());
        }
        for (ox, oy) in [(0, 0), (14, 0), (0, 14)] {
            for dy in 0..7 {
                for dx in 0..7 {
                    let d: usize = (dx as i32 - 3).unsigned_abs().max((dy as i32 - 3).unsigned_abs()) as usize;
                    if at(ox + dx, oy + dy) != (d != 2) {
                        return Err(format!("finder at {ox},{oy} is broken"));
                    }
                }
            }
        }
        for i in 8..13 {
            if at(i, 6) != (i % 2 == 0) || at(6, i) != (i % 2 == 0) {
                return Err("timing is broken".to_string());
            }
        }
        let (a, b): (u16, u16) = format_of(m);
        if a != b {
            return Err("format copies differ".to_string());
        }
        let raw: u16 = a ^ 0x5412;
        if !bch_ok(raw) {
            return Err("format BCH fails".to_string());
        }
        if raw >> 13 != 0 {
            return Err(format!("EC level bits {} are not M", raw >> 13));
        }
        let mask: usize = usize::from((raw >> 10) & 7);
        let cols: [usize; 10] = [20, 18, 16, 14, 12, 10, 8, 5, 3, 1];
        let mut bits: Vec<bool> = Vec::new();
        for (k, right) in cols.iter().enumerate() {
            let rows: Vec<usize> = if k % 2 == 0 { (0..SIZE).rev().collect() } else { (0..SIZE).collect() };
            for i in rows {
                for j in [*right, right - 1] {
                    if !is_function(j, i) {
                        bits.push(at(j, i) ^ spec_mask(mask, i, j));
                    }
                }
            }
        }
        if bits.len() != (DATA_CODEWORDS + EC_CODEWORDS) * 8 {
            return Err(format!("{} data modules", bits.len()));
        }
        let cw: Vec<u8> = bits.chunks(8).map(|c| c.iter().fold(0u8, |a, b| (a << 1) | u8::from(*b))).collect();
        if !syndromes_zero(&cw) {
            return Err("Reed-Solomon syndromes are not zero".to_string());
        }
        let data: &[bool] = &bits[..DATA_CODEWORDS * 8];
        let mut at_bit: usize = 0;
        let mut take = |n: usize| -> Result<u32, String> {
            let s: &[bool] = data.get(at_bit..at_bit + n).ok_or("data ends early")?;
            at_bit += n;
            Ok(s.iter().fold(0u32, |a, b| (a << 1) | u32::from(*b)))
        };
        if take(4)? != 0b0010 {
            return Err("mode is not alphanumeric".to_string());
        }
        let n: usize = take(9)? as usize;
        let chars: Vec<char> = ALNUM.chars().collect();
        let mut out: String = String::new();
        for _ in 0..n / 2 {
            let v: usize = take(11)? as usize;
            out.push(*chars.get(v / 45).ok_or("bad pair")?);
            out.push(*chars.get(v % 45).ok_or("bad pair")?);
        }
        if n % 2 == 1 {
            out.push(*chars.get(take(6)? as usize).ok_or("bad single")?);
        }
        let used: usize = (at_bit + 4).min(DATA_CODEWORDS * 8).div_ceil(8);
        for (k, c) in cw[used..DATA_CODEWORDS].iter().enumerate() {
            if *c != [0xEC, 0x11][k % 2] {
                return Err(format!("pad byte {k} is {c:#x}"));
            }
        }
        Ok(out)
    }

    fn samples() -> Vec<String> {
        vec!["0A1B2C3D4E5F/16P".to_string(), "ZZZZZZZZZZZZ/255L".to_string(), String::new(), "0123456789ABCDEFGHIJ".to_string(), "A".to_string(), ALNUM[25..].to_string(), "HELLO WORLD".to_string()]
    }

    #[test]
    fn gf_and_generator_match_the_standard() {
        assert_eq!(gf_mul(2, 0x80), 0x1D);
        assert_eq!(gf_mul(0, 77), 0);
        assert_eq!(gf_mul(1, 77), 77);
        let mut x: u8 = 1;
        let mut seen: Vec<u8> = Vec::new();
        for _ in 0..255 {
            assert!(!seen.contains(&x));
            seen.push(x);
            x = gf_mul(x, 2);
        }
        assert_eq!(x, 1);
        assert_eq!(generator(), [216, 194, 159, 111, 199, 94, 95, 113, 157, 193]);
        let gf_pow = |e: usize| -> u8 { (0..e).fold(1u8, |a, _| gf_mul(a, 2)) };
        let exps: [usize; EC_CODEWORDS] = [251, 67, 46, 61, 118, 70, 64, 94, 32, 45];
        let from_exps: Vec<u8> = exps.iter().map(|e| gf_pow(*e)).collect();
        assert_eq!(from_exps, generator().to_vec());
    }

    #[test]
    fn hello_world_codewords_match_the_published_example() {
        let d: [u8; DATA_CODEWORDS] = data_codewords("HELLO WORLD").unwrap();
        assert_eq!(d, [32, 91, 11, 120, 209, 114, 220, 77, 67, 64, 236, 17, 236, 17, 236, 17]);
        assert_eq!(ec_codewords(&d), [196, 35, 39, 119, 235, 215, 231, 226, 93, 23]);
    }

    #[test]
    fn format_bits_match_the_published_table() {
        let want: [&str; MASKS] = ["101010000010010", "101000100100101", "101111001111100", "101101101001011", "100010111111001", "100000011001110", "100111110010111", "100101010100000"];
        for (m, w) in want.iter().enumerate() {
            assert_eq!(format!("{:015b}", format_bits(m)), *w, "mask {m}");
            assert!(bch_ok(format_bits(m) ^ 0x5412));
        }
    }

    #[test]
    fn masks_match_the_spec_with_x_as_column() {
        for m in 0..MASKS {
            for y in 0..SIZE {
                for x in 0..SIZE {
                    assert_eq!(mask_hit(m, x, y), spec_mask(m, y, x), "mask {m} at {x},{y}");
                }
            }
        }
    }

    #[test]
    fn every_payload_and_mask_round_trips() {
        for s in samples() {
            assert_eq!(decode(&encode(&s).unwrap()), Ok(s.clone()), "{s:?}");
            for m in 0..MASKS {
                let q: Vec<bool> = encode_masked(&s, m).unwrap();
                assert_eq!(decode(&q), Ok(s.clone()), "{s:?} mask {m}");
                let (a, _): (u16, u16) = format_of(&q);
                assert_eq!(usize::from(((a ^ 0x5412) >> 10) & 7), m);
            }
        }
        assert!(encode_masked("A", MASKS).is_err());
    }

    #[test]
    fn the_chosen_mask_has_the_lowest_penalty() {
        for s in samples() {
            let best: Vec<bool> = encode(&s).unwrap();
            let p: u32 = penalty(&best);
            for m in 0..MASKS {
                assert!(p <= penalty(&encode_masked(&s, m).unwrap()), "{s:?} mask {m}");
            }
        }
    }

    #[test]
    fn a_flipped_module_fails_the_checks() {
        let q: Vec<bool> = encode("0A1B2C3D4E5F/16P").unwrap();
        let mut bad: Vec<bool> = q.clone();
        let k: usize = 20 * SIZE + 20;
        bad[k] = !bad[k];
        assert!(decode(&bad).is_err());
    }

    #[test]
    fn long_or_foreign_payloads_are_refused() {
        assert!(encode("0123456789ABCDEFGHIJK").is_err());
        assert!(encode("abc").is_err());
        assert!(encode("A_B").is_err());
        assert!(encode("É").is_err());
        assert!(data_codewords("0123456789ABCDEFGHIJ").is_ok());
        assert!(padded(&[false; 3]).is_err());
    }

    #[test]
    fn the_box_sits_on_whole_blocks_inside_the_logo_and_clear_of_the_hash() {
        assert_eq!((MATRIX_PADDED, SIDE_PX), (25, 100));
        assert_eq!((QR_LEFT % MODULE_PX, QR_TOP % MODULE_PX), (0, 0));
        assert!(QR_LEFT + SIDE_PX + 4 <= art::LOGO_W && QR_TOP + SIDE_PX + 4 <= art::LOGO_H);
        let (hx0, hx1, hy0, hy1): (usize, usize, usize, usize) = (art::left_of(0), art::left_of(art::SLOTS - 1) + art::SIDE, art::TOP, art::TOP + art::SIDE);
        assert_eq!((hx0, hx1, hy0, hy1), (744, 1512, 1120, 1248));
        let apart: bool = QR_LEFT >= hx1 + 4 || QR_LEFT + SIDE_PX + 4 <= hx0 || QR_TOP >= hy1 + 4 || QR_TOP + SIDE_PX + 4 <= hy0;
        assert!(apart);
    }

    fn read_img(im: &Img, left: usize, top: usize) -> Vec<bool> {
        for y in 0..SIDE_PX {
            for x in 0..SIDE_PX {
                let c: [u8; 4] = im.at(left + x, top + y);
                assert!(c == DARK || c == LIGHT, "{c:?} at {x},{y}");
                let ring: bool = x < QUIET * MODULE_PX || y < QUIET * MODULE_PX || x >= SIDE_PX - QUIET * MODULE_PX || y >= SIDE_PX - QUIET * MODULE_PX;
                if ring {
                    assert_eq!(c, LIGHT, "quiet zone at {x},{y}");
                }
            }
        }
        (0..SIZE * SIZE).map(|i| im.at(left + (QUIET + i % SIZE) * MODULE_PX + 2, top + (QUIET + i / SIZE) * MODULE_PX + 2) == DARK).collect()
    }

    #[test]
    fn the_drawn_blocks_decode_back_to_the_payload() {
        for fmt in [bntx::ASTC_4X4_UNORM, bntx::ASTC_4X4_SRGB] {
            let (w, h, gobs): (usize, usize, usize) = (136, 120, 2);
            let size: usize = swizzle::span(w / 4, h / 4, gobs);
            let t: Tex = Tex { name: "Fake".to_string(), fmt, w, h, gobs, off: 32, size, comp: [2, 3, 4, 5] };
            let clear: [u8; 16] = flat_block([0, 0, 0, 0]);
            let mut raw: Vec<u8> = vec![7; 32];
            for _ in 0..size / 16 {
                raw.extend_from_slice(&clear);
            }
            let before: Vec<u8> = raw.clone();
            let q: Vec<bool> = encode("0A1B2C3D4E5F/16P").unwrap();
            let (left, top): (usize, usize) = (12, 16);
            draw_into_tex(&mut raw, &t, &q, left, top).unwrap();
            assert_eq!(raw[..32], before[..32]);
            let mut px: [[u8; 4]; 16] = [[0; 4]; 16];
            for c in [DARK, LIGHT] {
                assert!(crate::tex::astc::decode_block(&flat_block(c), 4, 4, fmt == bntx::ASTC_4X4_SRGB, &mut px));
                assert!(px.iter().all(|p| *p == c));
            }
            let (im, failed): (Img, usize) = bntx::decode(&raw, &t).unwrap();
            assert_eq!(failed, 0);
            for y in 0..h {
                for x in 0..w {
                    let inside: bool = x >= left && x < left + SIDE_PX && y >= top && y < top + SIDE_PX;
                    if !inside {
                        assert_eq!(im.at(x, y), [0, 0, 0, 0], "{x},{y}");
                    }
                }
            }
            let back: Vec<bool> = read_img(&im, left, top);
            assert_eq!(back, q);
            assert_eq!(decode(&back), Ok("0A1B2C3D4E5F/16P".to_string()));
            assert!(draw_into_tex(&mut raw, &t, &q, 13, 16).is_err());
            assert!(draw_into_tex(&mut raw, &t, &q, 12, 18).is_err());
            assert!(draw_into_tex(&mut raw, &t, &q, 40, 16).is_err());
            assert!(draw_into_tex(&mut raw, &t, &q, 12, 24).is_err());
            let other: Tex = Tex { fmt: 0x0b01, ..t.clone() };
            assert!(draw_into_tex(&mut raw, &other, &q, 12, 16).is_err());
        }
    }

    fn clear_boxes(im: &Img, side: usize) -> Vec<(usize, usize)> {
        let w: usize = im.w + 1;
        let mut sat: Vec<u32> = vec![0; w * (im.h + 1)];
        for y in 0..im.h {
            for x in 0..im.w {
                let o: u32 = u32::from(im.at(x, y)[3] > 8);
                sat[(y + 1) * w + x + 1] = o + sat[y * w + x + 1] + sat[(y + 1) * w + x] - sat[y * w + x];
            }
        }
        let sum = |x0: usize, y0: usize, x1: usize, y1: usize| sat[y1 * w + x1] + sat[y0 * w + x0] - sat[y0 * w + x1] - sat[y1 * w + x0];
        let (hx0, hx1, hy0, hy1): (usize, usize, usize, usize) = (art::left_of(0), art::left_of(art::SLOTS - 1) + art::SIDE, art::TOP, art::TOP + art::SIDE);
        let mut out: Vec<(usize, usize)> = Vec::new();
        for y in (im.h / 2..=im.h - side).step_by(4) {
            for x in (0..=im.w - side).step_by(4) {
                let apart: bool = x >= hx1 || x + side <= hx0 || y >= hy1 || y + side <= hy0;
                if apart && sum(x, y, x + side, y + side) == 0 {
                    out.push((x + 4, y + 4));
                }
            }
        }
        out
    }

    #[test]
    fn the_code_lands_on_clear_logo_and_changes_nothing_else() {
        let root: PB = ootrr_game::test_romfs::path();
        if !root.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {}", root.display());
            return;
        }
        let p: Patch = logo::patch().unwrap();
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let mut raw: Vec<u8> = rf.read_zs(&p.files[0]).unwrap();
        logo::apply_raw(&mut raw, &p).unwrap();
        let t: Tex = bntx::find(&bntx::parse(&raw).unwrap(), &p.texture).cloned().unwrap();
        assert_eq!((t.w, t.h), (art::LOGO_W, art::LOGO_H));
        let (before, _): (Img, usize) = bntx::decode(&raw, &t).unwrap();
        let mut dirty: Vec<(usize, usize, u8)> = Vec::new();
        for y in QR_TOP - 4..QR_TOP + SIDE_PX + 4 {
            for x in QR_LEFT - 4..QR_LEFT + SIDE_PX + 4 {
                let a: u8 = before.at(x, y)[3];
                if a > 8 {
                    dirty.push((x, y, a));
                }
            }
        }
        if !dirty.is_empty() {
            let boxes: Vec<(usize, usize)> = clear_boxes(&before, SIDE_PX + 8);
            let lower_left: Vec<&(usize, usize)> = boxes.iter().filter(|b| b.0 < art::LOGO_W / 2).take(10).collect();
            let lower_right: Vec<&(usize, usize)> = boxes.iter().rev().filter(|b| b.0 >= art::LOGO_W / 2).take(10).collect();
            panic!("the logo is not clear under the code at {} texels, first {:?}; clear (left, top) spots: lower left {lower_left:?}, lower right {lower_right:?}", dirty.len(), &dirty[..dirty.len().min(8)]);
        }
        let q: Vec<bool> = encode("0A1B2C3D4E5F/16P").unwrap();
        assert!(!drawn(&raw));
        draw_into_tex(&mut raw, &t, &q, QR_LEFT, QR_TOP).unwrap();
        assert!(drawn(&raw));
        let (after, failed): (Img, usize) = bntx::decode(&raw, &t).unwrap();
        assert_eq!(failed, 0);
        for y in 0..t.h {
            for x in 0..t.w {
                let inside: bool = x >= QR_LEFT && x < QR_LEFT + SIDE_PX && y >= QR_TOP && y < QR_TOP + SIDE_PX;
                if !inside {
                    assert_eq!(after.at(x, y), before.at(x, y), "{x},{y} changed outside the code");
                }
            }
        }
        assert_eq!(decode(&read_img(&after, QR_LEFT, QR_TOP)), Ok("0A1B2C3D4E5F/16P".to_string()));
    }

    #[test]
    fn apply_draws_on_the_renamed_title_logo_only() {
        let root: PB = ootrr_game::test_romfs::path();
        if !root.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {}", root.display());
            return;
        }
        let dir: PB = std::env::temp_dir().join(format!("ootrr_heat_qr_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let own: PB = dir.join("OOTRR Seed");
        fs::create_dir_all(own.join("romfs")).unwrap();
        let p: Patch = logo::patch().unwrap();
        preflight(&own, &root).unwrap();
        logo::apply_with(&own, &root, None).unwrap();
        let title: &String = p.files.iter().find(|f| f.contains("/Title.")).unwrap();
        let common: &String = p.files.iter().find(|f| f.contains("/Common.")).unwrap();
        let renamed: bool = !own.join("romfs").join(common).is_file();
        let notes: Vec<String> = apply(&own, &root, "ZZZZZZZZZZZZ/255L").unwrap();
        assert!(!notes.is_empty(), "{notes:?}");
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let raw: Vec<u8> = rf.zs.decompress(&fs::read(own.join("romfs").join(title)).unwrap()).unwrap();
        assert!(drawn(&raw));
        let t: Tex = target(&raw, &mut rf, title, &p).unwrap();
        assert_eq!(t.name != p.texture, renamed);
        if renamed {
            assert_eq!(notes.len(), 1, "{notes:?}");
            assert!(!own.join("romfs").join(common).is_file());
        }
        let (im, failed): (Img, usize) = bntx::decode(&raw, &t).unwrap();
        assert_eq!(failed, 0);
        assert_eq!(decode(&read_img(&im, QR_LEFT, QR_TOP)), Ok("ZZZZZZZZZZZZ/255L".to_string()));
        assert!(logo::ours(&raw, &p));
        preflight(&dir.join("Second Seed"), &root).unwrap();
        let _ = fs::remove_dir_all(&dir);
    }
}
