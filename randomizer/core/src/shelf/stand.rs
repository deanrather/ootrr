//! Stands a deal on the shelf board.
//!
//! A shelf actor plays its look's own pose (the model's animation file, [`POSES`]). The game's own
//! goods are posed to stand on their origin, but most items are posed around it, so they hang up to
//! 0.3 m below, and the actor table's ModelAabbMin (the unposed model) does not show that: a Bomb
//! Bag's says 0 while its pose reaches 0.19 m down. [`Stand`] measures the posed model itself.
//!
//! The spots of the vanilla maps are not the board either: the wood lies between 65 mm below and
//! 26 mm above them, and the next board is about half a metre up. [`SPOTS`] holds both, measured
//! with rays against the shop models. An item taller than the gap is shrunk to fit, as the game
//! does with its own arrows and sticks (Pose_Shop).

use crate::byml::{Byml, Node};
use crate::error::Res;
use crate::fres::bin::{f32_at, name, ptr_at, u16_at, u32_at};
use crate::fres::half;
use crate::fres::model::{self, Attr, Model, Vtx, BONE};
use crate::fres::space::{euler, invert, mul, point, quat, srt, Mat};

/// The pose a shelf actor rests in: the first of these its animation files hold.
pub const POSES: [&str; 2] = ["Pose_Shop", "Pose_Common"];
/// How far above the board an item stands, and how much air it keeps below the next one, in metres.
pub const AIR: f32 = 0.005;
pub const MIN_SCALE: f32 = 0.4;

const COMMON: &str = "Item_Common_Animation";
const HALF3: u32 = 0x1505;
const FLOAT3: u32 = 0x1805;
const FSKA_AT: usize = 0x58;
const FSKA_COUNT: usize = 0xe2;
const FSKA: usize = 0x50;
const TRACK: usize = 0x38;
const SCALING: u32 = 0x300;
const MAYA: u32 = 0x200;
const FREE: u32 = 1 << 23;

/// A shelf spot in millimetres: the board's top measured from the vanilla placement, and the free
/// height from there to whatever is above.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spot {
    pub board: i32,
    pub gap: i32,
}

const fn at(board: i32, gap: i32) -> Spot {
    Spot { board, gap }
}

/// Every shop's eight slots. The child and adult maps of a shop agree within a millimetre.
pub const SPOTS: [(&str, [Spot; 8]); 8] = [
    ("KF Shop", [at(-15, 425), at(0, 541), at(-22, 535), at(-25, 540), at(4, 477), at(-3, 562), at(-6, 522), at(23, 484)]),
    ("Market Bazaar", [at(-39, 574), at(-65, 574), at(-20, 567), at(-34, 567), at(-56, 574), at(-56, 544), at(-30, 568), at(-30, 568)]),
    ("Kak Bazaar", [at(-29, 556), at(-54, 570), at(-12, 566), at(-26, 566), at(-45, 570), at(-45, 474), at(-22, 567), at(-22, 567)]),
    ("Market Potion Shop", [at(-1, 889), at(-1, 886), at(0, 616), at(-1, 616), at(0, 894), at(-2, 889), at(-1, 616), at(-1, 615)]),
    ("Kak Potion Shop", [at(1, 886), at(1, 884), at(2, 616), at(1, 616), at(2, 893), at(0, 885), at(1, 615), at(1, 615)]),
    ("Market Bombchu Shop", [at(-10, 698); 8]),
    ("GC Shop", [at(-46, 2897), at(10, 1435), at(10, 565), at(6, 581), at(14, 1130), at(14, 1475), at(14, 569), at(23, 576)]),
    ("ZD Shop", [at(1, 738), at(3, 712), at(-2, 522), at(26, 541), at(-29, 682), at(-26, 693), at(2, 548), at(-19, 533)]),
];

pub fn spot(shop: &str, slot: usize) -> Option<Spot> {
    SPOTS.iter().find(|s| s.0 == shop).and_then(|s| s.1.get(slot)).copied()
}

/// How far a posed model reaches below and above its origin, in metres (`below` is positive down).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stand {
    pub below: f32,
    pub above: f32,
}

/// Where a shelf placement goes: metres above the vanilla height, and its size when it must shrink.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seat {
    pub dy: f32,
    pub scale: Option<f32>,
}

impl Stand {
    pub fn times(self, k: f32) -> Stand {
        Stand { below: self.below * k, above: self.above * k }
    }

    pub fn seat(&self, s: Spot) -> Seat {
        let room: f32 = s.gap as f32 / 1000.0 - 2.0 * AIR;
        let tall: f32 = self.below + self.above;
        let k: f32 = if tall > room { (room / tall).max(MIN_SCALE) } else { 1.0 };
        Seat { dy: s.board as f32 / 1000.0 + AIR + self.below * k, scale: (k < 1.0).then_some(k) }
    }
}

struct Track {
    bone: String,
    base: [Option<f64>; 10],
    /// The bone does not inherit its parent's scale (Maya's segment scale compensate).
    free: bool,
}

struct Clip {
    name: String,
    quat: bool,
    tracks: Vec<Track>,
}

fn clips(b: &[u8]) -> Res<Vec<Clip>> {
    let first: usize = ptr_at(b, FSKA_AT)?;
    let mut out: Vec<Clip> = Vec::new();
    for i in 0..u16_at(b, FSKA_COUNT)? as usize {
        let a: usize = first + i * FSKA;
        let list: usize = ptr_at(b, a + 0x28)?;
        let head: u32 = u32_at(b, a + 4)?;
        let mut tracks: Vec<Track> = Vec::new();
        for k in 0..u16_at(b, a + 0x4c)? as usize {
            let e: usize = list + k * TRACK;
            let flags: u32 = u32_at(b, e + 0x28)?;
            let mut base: [Option<f64>; 10] = [None; 10];
            // A moving track's base is not a pose by itself, the bone's own rest is closer.
            if b.get(e + 0x2e) == Some(&0) && flags & 0x38 != 0 {
                let mut p: usize = ptr_at(b, e + 0x10)?;
                for (bit, from, n) in [(0x08, 0, 3), (0x10, 3, 4), (0x20, 7, 3)] {
                    if flags & bit != 0 {
                        for v in base.iter_mut().skip(from).take(n) {
                            *v = Some(f32_at(b, p)? as f64);
                            p += 4;
                        }
                    }
                }
            }
            tracks.push(Track { bone: name(b, ptr_at(b, e)?)?, base, free: head & SCALING == MAYA && flags & FREE != 0 });
        }
        out.push(Clip { name: name(b, ptr_at(b, a + 8)?)?, quat: (head >> 12) & 7 == 0, tracks });
    }
    Ok(out)
}

fn posed(b: &[u8], m: &Model, clip: Option<&Clip>) -> Res<Vec<Mat>> {
    let sk: usize = ptr_at(b, m.fmdl + 0x18)?;
    let list: usize = ptr_at(b, sk + 0x10)?;
    let rest_quat: bool = (u32_at(b, sk + 4)? >> 12) & 3 == 0;
    let mut out: Vec<Mat> = Vec::new();
    let mut sizes: Vec<[f64; 3]> = Vec::new();
    for (i, bone) in m.bones.iter().enumerate() {
        let mut v: [f64; 10] = [0.0; 10];
        for (k, x) in v.iter_mut().enumerate() {
            *x = f32_at(b, list + BONE * i + 0x30 + 4 * k)? as f64;
        }
        let mut by_quat: bool = rest_quat;
        let mut free: bool = false;
        if let Some((c, t)) = clip.and_then(|c| c.tracks.iter().find(|t| t.bone == bone.name).map(|t| (c, t))) {
            for (x, n) in v.iter_mut().zip(t.base) {
                *x = n.unwrap_or(*x);
            }
            free = t.free;
            if t.base[3].is_some() {
                by_quat = c.quat;
            }
        }
        let turn: [[f64; 3]; 3] = if by_quat { quat([v[3], v[4], v[5], v[6]]) } else { euler([v[3], v[4], v[5]]) };
        let mut own: Mat = srt([v[0], v[1], v[2]], turn, [v[7], v[8], v[9]]);
        if let Some(up) = bone.parent.filter(|_| free).and_then(|p| sizes.get(p)).filter(|s| s.iter().all(|x| *x != 0.0)) {
            for (row, s) in own.iter_mut().zip(up) {
                row.iter_mut().take(3).for_each(|x| *x /= s);
            }
        }
        sizes.push([v[0], v[1], v[2]]);
        out.push(match bone.parent {
            Some(p) => mul(&out[p], &own),
            None => own,
        });
    }
    Ok(out)
}

fn weights(b: &[u8], v: &Vtx, q: usize) -> Option<Vec<(usize, f64)>> {
    if v.skin == 1 {
        return Some(vec![(*b.get(q + Model::attr(v, "_i0")?.offset)? as usize, 1.0)]);
    }
    let mut out: Vec<(usize, f64)> = Vec::new();
    for (i, w, n) in [("_i0", "_w0", v.skin.min(4)), ("_i1", "_w1", v.skin.saturating_sub(4).min(4))] {
        if n > 0 {
            let (i, w): (Attr, Attr) = (Model::attr(v, i)?, Model::attr(v, w)?);
            for k in 0..n as usize {
                out.push((*b.get(q + i.offset + k)? as usize, *b.get(q + w.offset + k)? as f64 / 255.0));
            }
        }
    }
    Some(out)
}

fn reach(b: &[u8], m: &Model, bones: &[Mat]) -> Res<Option<Stand>> {
    let (mut lo, mut hi): (f64, f64) = (f64::MAX, f64::MIN);
    let back: Vec<Option<Mat>> = m.bones.iter().map(|x| invert(&x.world)).collect();
    for s in &m.shapes {
        let Some(v) = m.vtx.get(s.vbi as usize) else { return Ok(None) };
        let Some(p) = Model::attr(v, "_p0").filter(|p| p.format == HALF3 || p.format == FLOAT3) else { return Ok(None) };
        let own: usize = u16_at(b, s.at + 0x54)? as usize;
        for i in 0..v.count {
            let q: usize = m.gpu + v.offset + v.stride * i;
            let mut src: [f64; 3] = [0.0; 3];
            for (k, x) in src.iter_mut().enumerate() {
                *x = if p.format == HALF3 { half::to_f32(u16_at(b, q + p.offset + 2 * k)?) } else { f32_at(b, q + p.offset + 4 * k)? } as f64;
            }
            let y: f64 = if v.skin == 0 {
                let Some(w) = bones.get(own) else { return Ok(None) };
                point(w, src)[1]
            } else {
                let Some(ws) = weights(b, v, q) else { return Ok(None) };
                let mut y: f64 = 0.0;
                for (r, w) in ws.into_iter().filter(|x| x.1 > 0.0) {
                    let Some(j) = m.rigid.get(r).copied().filter(|j| *j < bones.len()) else { return Ok(None) };
                    let at: [f64; 3] = if v.skin == 1 {
                        src
                    } else {
                        let Some(inv) = &back[j] else { return Ok(None) };
                        point(inv, src)
                    };
                    y += w * point(&bones[j], at)[1];
                }
                y
            };
            lo = lo.min(y);
            hi = hi.max(y);
        }
    }
    Ok((lo <= hi && lo.is_finite() && hi.is_finite()).then_some(Stand { below: -lo as f32, above: hi as f32 }))
}

/// Measures a model file in the pose a shelf shows it in, from its animation files.
pub fn measure(model: &[u8], anims: &[Vec<u8>]) -> Res<Option<Stand>> {
    let m: Model = model::read(model)?;
    let mut all: Vec<Clip> = Vec::new();
    for a in anims {
        all.extend(clips(a)?);
    }
    let clip: Option<&Clip> = POSES.iter().find_map(|p| all.iter().rev().find(|c| c.name == *p));
    reach(model, &m, &posed(model, &m, clip)?)
}

/// The stand of the actor `look`, from its row in the actor table `t` and its model files.
pub fn of(t: &Byml, look: &str, read: &mut dyn FnMut(&str) -> Res<Vec<u8>>) -> Option<Stand> {
    let row: &Node = crate::pickup_pack::rows::find(t, look)?;
    let rough = || crate::pickup_pack::lift::below_of(row).map(|below| Stand { below, above: 0.0 });
    let names: Vec<&str> = row.get(crate::soul_model::ANIM_LIST).and_then(Node::as_arr).unwrap_or(&[]).iter().filter_map(|a| a.get("ModelProjectName")?.as_str()).collect();
    // A boss figure's own animation file already stands it on the board (soul_model).
    if names.iter().any(|n| n.starts_with("Obj_SoulFig_") || n.starts_with("Obj_SoulGnd_")) {
        return rough();
    }
    let project: &str = row.get("ModelProjectName")?.as_str()?;
    let fmdb: &str = row.get("FmdbName")?.as_str()?;
    let Ok(m) = read(&format!("Model/{project}.{fmdb}.bfres.zs")) else { return rough() };
    let anims: Vec<Vec<u8>> = names.iter().filter(|n| **n != COMMON).filter_map(|n| read(&format!("Model/{n}.anim.bfres.zs")).ok()).collect();
    measure(&m, &anims).ok().flatten().or_else(rough)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pickup_pack::rows;
    use crate::romfs::Romfs;
    use crate::shelf::banc;
    use crate::shops::data::table;

    fn real() -> Option<Romfs> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return None;
        }
        Some(Romfs::open(&p).unwrap())
    }

    #[test]
    fn a_seat_puts_the_lowest_point_on_the_board_and_the_top_under_the_next_one() {
        let s: Stand = Stand { below: 0.2, above: 0.1 };
        let a: Seat = s.seat(at(-10, 500));
        assert!((a.dy - (0.2 - 0.01 + AIR)).abs() < 1e-6 && a.scale.is_none(), "{a:?}");
        let tall: Stand = Stand { below: 0.3, above: 0.4 };
        let b: Seat = tall.seat(at(20, 500));
        let k: f32 = b.scale.unwrap();
        let (low, top): (f32, f32) = (b.dy - tall.below * k, b.dy + tall.above * k);
        assert!((low - (0.02 + AIR)).abs() < 1e-5 && (top - (0.52 - AIR)).abs() < 1e-5, "{b:?}");
        assert_eq!(tall.times(0.5), Stand { below: 0.15, above: 0.2 });
        assert_eq!(tall.times(0.5).seat(at(20, 500)).scale, None);
        // A model that starts above its origin comes down to the board.
        assert!(Stand { below: -0.034, above: 0.304 }.seat(at(0, 500)).dy < 0.0);
    }

    #[test]
    fn every_shop_slot_has_a_measured_spot() {
        let t = table().unwrap();
        for s in &t.slots {
            assert!(spot(&s.shop, s.slot).is_some(), "{}", s.name);
        }
        assert!(spot("KF Shop", 8).is_none());
    }

    #[test]
    fn the_games_own_goods_measure_as_standing_on_the_boards_they_were_placed_on() {
        let Some(mut rf) = real() else { return };
        let t: Byml = rf.read_byml(rows::ACTOR_INFO).unwrap();
        let shops = table().unwrap();
        let mut n: usize = 0;
        for s in &shops.slots {
            let sh = shops.shop(&s.shop).unwrap();
            for b in &sh.bancs {
                let y: Byml = Byml::parse(&rf.read_zs(b).unwrap()).unwrap();
                for k in &sh.keepers {
                    for g in banc::on_shelf(&y, k, s.slot) {
                        let st: Stand = of(&t, &g, &mut |p| rf.read_zs(p)).unwrap();
                        let sp: Spot = spot(&s.shop, s.slot).unwrap();
                        let over: f32 = -st.below - sp.board as f32 / 1000.0;
                        assert!((-0.035..0.09).contains(&over), "{} {g}: {over} above the board", s.name);
                        assert!(over + st.below + st.above < sp.gap as f32 / 1000.0 + 0.04, "{} {g} meets the board above", s.name);
                        n += 1;
                    }
                }
            }
        }
        assert!(n >= 64, "{n}");
    }

    #[test]
    fn posed_deals_that_the_actor_table_calls_flat_are_lifted_by_their_real_depth() {
        let Some(mut rf) = real() else { return };
        let t: Byml = rf.read_byml(rows::ACTOR_INFO).unwrap();
        for (look, below) in [("Item_BombBag_Small", 0.193), ("Item_NutBag_Large", 0.229), ("Item_Quiver_Medium", 0.300), ("Item_Sword_Kokiri", 0.254), ("Item_Range_Bow", 0.428), ("Item_Scale_Silver", 0.192), ("Item_Dungeon_BossKey", 0.220)] {
            let s: Stand = of(&t, look, &mut |p| rf.read_zs(p)).unwrap();
            assert!((s.below - below).abs() < 0.002, "{look} {s:?}");
            assert!(crate::pickup_pack::lift::below_of(rows::find(&t, look).unwrap()).unwrap() < 0.06, "{look}");
        }
        // Poses that scale each bone by itself: neither ends up metres tall.
        for look in ["Item_GlassTruth", "Item_Gauntlet_Silver", "Item_Gauntlet_Gold", "Item_Mask_Bunny"] {
            let s: Stand = of(&t, look, &mut |p| rf.read_zs(p)).unwrap();
            assert!((0.08..0.8).contains(&(s.below + s.above)), "{look} {s:?}");
            let seat: Seat = s.seat(at(0, 540));
            let k: f32 = seat.scale.unwrap_or(1.0);
            assert!((seat.dy - s.below * k - AIR).abs() < 0.001 && seat.dy + s.above * k < 0.54, "{look} {seat:?}");
        }
    }
}
