use std::collections::BTreeSet as BS;
use std::path::PathBuf as PB;

use crate::byml::{Byml, Node};
use crate::error::{Error as E, Res};
use crate::flow_locations::dict_id;
use crate::modpack::Pack;
use crate::pickup_pack::rows::{self, ACTOR_INFO, GAME_ACTOR_INFO, POUCH_INFO, ROW_ID};
use crate::pickup_pack::sizes::{file_size, pack_size};
use crate::romfs::Romfs;
use crate::rsizetable::{self, Rst};
use crate::sarc::{self, Entry};
use crate::staging::{grow_out, Out};
use crate::zs;

pub const ACTOR: &str = "OOTRR_TriforcePiece";
pub const MAX_NAME: usize = 25;
pub const TEMPLATE: &str = "TBox_Rupee_Green";
pub const ANIM_ACTOR: &str = "Item_Token_Gold";
pub const RELIEF: &str = "Obj_TimeTemple_TriforceRelief_A_01";
pub const PROJECT: &str = "Obj_TimeTemple_TriforceRelief_A";
pub const SRC_FMDB: &str = "Obj_TimeTemple_TriforceRelief_A_01";
pub const FMDB: &str = "Obj_TimeTemple_TriforceRelief_A_P1";
pub const ANIM_PARAM: &str = "Component/AnimationParam/Obj_Token_Gold.engine__component__AnimationParam.bgyml";
pub const POUCH_MSG: &str = "ActorMsg/PouchContent.msbt";
pub const NAME: &str = "Triforce Piece";
pub const GET_MESSAGE: &str = "You got a Triforce Piece!";
pub const CAPTION: &str = "Gather enough pieces to\ncomplete the Triforce.";

const SCALE: f64 = 0.62;
const TOP_SHARE: f64 = 0.45;
const PIECE_FACES: usize = 12;
const CORNER_FACES: usize = 2;
const GLOW_INTENSITY: f32 = 1.5;
const GLOW_COLOUR: [f32; 4] = [1.0, 0.45, 0.032, 1.0];
const GLOW_INTENSITY_HASH: u64 = 0xF686DFDEF5207CB8;
const GLOW_COLOUR_HASH: u64 = 0xF98173481C0CBF24;
const CORNER_UV: [(f64, f64); 3] = [(0.04, 0.04), (0.08, 0.04), (0.04, 0.08)];
const VERTEX_FORMATS: [(&str, u16, u16); 4] = [("_p0", 0x1505, 0), ("_n0", 0x0E02, 8), ("_t0", 0x0E02, 12), ("_u0", 0x1201, 16)];

pub fn src_model() -> String {
    format!("Model/{PROJECT}.{SRC_FMDB}.bfres.zs")
}

pub fn model_path() -> String {
    format!("Model/{PROJECT}.{FMDB}.bfres.zs")
}

pub fn pack_of(name: &str) -> String {
    format!("Pack/Actor/{name}.pack.zs")
}

pub fn param_of(name: &str) -> String {
    format!("Actor/{name}.engine__actor__ActorParam.bgyml")
}

pub fn model_info_of(fmdb: &str) -> String {
    format!("Component/ModelInfo/{fmdb}.engine__component__ModelInfo.bgyml")
}

pub fn sources() -> Vec<String> {
    vec![src_model(), pack_of(TEMPLATE), pack_of(ANIM_ACTOR), pack_of(RELIEF)]
}

fn u64_at(d: &[u8], o: usize) -> Res<u64> {
    let b: [u8; 8] = d.get(o..o + 8).ok_or(E::Format("triforce model: read past the end"))?.try_into().map_err(|_| E::Format("triforce model: bad read"))?;
    Ok(u64::from_le_bytes(b))
}

fn q(d: &[u8], o: usize) -> Res<usize> {
    usize::try_from(u64_at(d, o)?).map_err(|_| E::Format("triforce model: offset too large"))
}

fn u32_at(d: &[u8], o: usize) -> Res<u32> {
    let b: [u8; 4] = d.get(o..o + 4).ok_or(E::Format("triforce model: read past the end"))?.try_into().map_err(|_| E::Format("triforce model: bad read"))?;
    Ok(u32::from_le_bytes(b))
}

fn u16_at(d: &[u8], o: usize) -> Res<u16> {
    let b: [u8; 2] = d.get(o..o + 2).ok_or(E::Format("triforce model: read past the end"))?.try_into().map_err(|_| E::Format("triforce model: bad read"))?;
    Ok(u16::from_le_bytes(b))
}

fn str_at(d: &[u8], o: usize) -> Res<String> {
    let n: usize = usize::from(u16_at(d, o)?);
    let b: &[u8] = d.get(o + 2..o + 2 + n).ok_or(E::Format("triforce model: name past the end"))?;
    Ok(String::from_utf8_lossy(b).into_owned())
}

pub fn half_to_f64(h: u16) -> f64 {
    let sign: f64 = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
    let e: i32 = i32::from((h >> 10) & 0x1F);
    let m: f64 = f64::from(h & 0x3FF);
    match e {
        0 => sign * m * 2f64.powi(-24),
        31 => {
            if m == 0.0 {
                sign * f64::INFINITY
            } else {
                f64::NAN
            }
        }
        _ => sign * (1.0 + m / 1024.0) * 2f64.powi(e - 15),
    }
}

pub fn f64_to_half(x: f64) -> u16 {
    let sign: u16 = if x.is_sign_negative() { 0x8000 } else { 0 };
    let a: f64 = x.abs();
    if a.is_nan() {
        return 0x7E00;
    }
    if a >= 65520.0 {
        return sign | 0x7C00;
    }
    if a < 2f64.powi(-14) {
        let m: f64 = (a / 2f64.powi(-24)).round_ties_even();
        return sign | m as u16;
    }
    let mut e: i32 = ((a.to_bits() >> 52) & 0x7FF) as i32 - 1023;
    let mut frac: f64 = ((a / 2f64.powi(e) - 1.0) * 1024.0).round_ties_even();
    if frac >= 1024.0 {
        frac = 0.0;
        e += 1;
    }
    if e > 15 {
        return sign | 0x7C00;
    }
    sign | (((e + 15) as u16) << 10) | frac as u16
}

fn snorm10(word: u32) -> [f64; 3] {
    let mut out: [f64; 3] = [0.0; 3];
    for (k, o) in out.iter_mut().enumerate() {
        let v: i32 = ((word >> (10 * k)) & 0x3FF) as i32;
        let s: i32 = if v >= 512 { v - 1024 } else { v };
        *o = (f64::from(s) / 511.0).max(-1.0);
    }
    out
}

fn pack_snorm10(xyz: [f64; 3], w_bits: u32) -> u32 {
    let mut word: u32 = w_bits << 30;
    for (k, v) in xyz.iter().enumerate() {
        let n: i32 = (v.clamp(-1.0, 1.0) * 511.0).round_ties_even() as i32;
        word |= ((n as u32) & 0x3FF) << (10 * k);
    }
    word
}

type V3 = [f64; 3];

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn norm(a: V3) -> f64 {
    dot(a, a).sqrt()
}

fn face_normal(p: &[V3], t: [usize; 3]) -> V3 {
    let c: V3 = cross(sub(p[t[1]], p[t[0]]), sub(p[t[2]], p[t[0]]));
    let n: f64 = norm(c);
    [c[0] / n, c[1] / n, c[2] / n]
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub mesh: usize,
    pub sub: usize,
    pub bounds: usize,
    pub sphere: usize,
    pub count: usize,
    pub stride: usize,
    pub vbuf: usize,
    pub ibuf: usize,
    pub icount: usize,
    pub name: String,
}

pub fn layout(d: &[u8]) -> Res<Layout> {
    if d.get(0..4) != Some(b"FRES".as_slice()) || u32_at(d, 8)? != 0x000A_0400 {
        return Err(E::Format("triforce model: not a BFRES 10.4 file"));
    }
    let fm: usize = q(d, 0x28)?;
    let mp: usize = q(d, 0xB0)?;
    let pool: usize = q(d, mp + 8)?;
    if d.get(fm..fm + 4) != Some(b"FMDL".as_slice()) || u16_at(d, fm + 0x6A)? != 1 {
        return Err(E::Format("triforce model: expected one model with one shape"));
    }
    let sh: usize = q(d, fm + 0x28)?;
    let vb: usize = q(d, sh + 0x10)?;
    if d.get(sh..sh + 4) != Some(b"FSHP".as_slice()) || d.get(vb..vb + 4) != Some(b"FVTX".as_slice()) || d.get(sh + 0x5B) != Some(&1) {
        return Err(E::Format("triforce model: expected one shape with one mesh"));
    }
    let mesh: usize = q(d, sh + 0x18)?;
    let n_attr: usize = usize::from(*d.get(vb + 0x4C).ok_or(E::Format("triforce model: no attribute count"))?);
    let mut attrs: Vec<(String, u16, u16)> = Vec::new();
    for i in 0..n_attr {
        let a: usize = q(d, vb + 0x08)? + 0x10 * i;
        attrs.push((str_at(d, q(d, a)?)?, u16_at(d, a + 8)?, u16_at(d, a + 0x0C)?));
    }
    for (name, fmt, off) in VERTEX_FORMATS {
        if !attrs.iter().any(|(n, f, o)| n == name && *f == fmt && *o == off) {
            return Err(E::Msg(format!("triforce model: vertex attribute {name} is not format {fmt:#x} at offset {off}")));
        }
    }
    if u32_at(d, mesh + 0x24)? != 3 || u32_at(d, mesh + 0x28)? != 1 || u16_at(d, mesh + 0x34)? != 1 || u32_at(d, mesh + 0x30)? != 0 {
        return Err(E::Format("triforce model: expected one u16 triangle list in one sub-mesh from vertex 0"));
    }
    Ok(Layout {
        mesh,
        sub: q(d, mesh)?,
        bounds: q(d, sh + 0x38)?,
        sphere: q(d, sh + 0x40)?,
        count: u32_at(d, vb + 0x50)? as usize,
        stride: u32_at(d, q(d, vb + 0x38)?)? as usize,
        vbuf: pool + u32_at(d, vb + 0x48)? as usize,
        ibuf: pool + u32_at(d, mesh + 0x20)? as usize,
        icount: u32_at(d, mesh + 0x2C)? as usize,
        name: str_at(d, q(d, fm + 8)?)?,
    })
}

fn glow_offsets(d: &[u8]) -> Res<(usize, usize)> {
    let fm: usize = q(d, 0x28)?;
    let fmat: usize = q(d, fm + 0x38)?;
    if u16_at(d, fm + 0x6C)? != 1 || d.get(fmat..fmat + 4) != Some(b"FMAT".as_slice()) {
        return Err(E::Format("triforce model: expected one material"));
    }
    let sa: usize = q(d, q(d, fmat + 0x10)?)?;
    let arr: usize = q(d, sa + 0x20)?;
    let data: usize = q(d, fmat + 0x58)?;
    let mut intensity: Option<usize> = None;
    let mut colour: Option<usize> = None;
    for i in 0..usize::from(u16_at(d, sa + 0x4A)?) {
        let h: u64 = u64_at(d, arr + 24 * i + 8)?;
        let off: usize = usize::from(u16_at(d, arr + 24 * i + 16)?);
        let ty: u16 = u16_at(d, arr + 24 * i + 18)?;
        if h == GLOW_INTENSITY_HASH && ty == 12 {
            intensity = Some(data + off);
        }
        if h == GLOW_COLOUR_HASH && ty == 15 {
            colour = Some(data + off);
        }
    }
    match (intensity, colour) {
        (Some(a), Some(b)) => Ok((a, b)),
        _ => Err(E::Format("triforce model: the material has no glow parameters")),
    }
}

fn positions(d: &[u8], l: &Layout) -> Res<Vec<V3>> {
    (0..l.count).map(|i| {
        let o: usize = l.vbuf + i * l.stride;
        Ok([half_to_f64(u16_at(d, o)?), half_to_f64(u16_at(d, o + 2)?), half_to_f64(u16_at(d, o + 4)?)])
    }).collect()
}

fn faces(d: &[u8], l: &Layout, n: usize) -> Res<Vec<[usize; 3]>> {
    (0..n / 3).map(|f| {
        let o: usize = l.ibuf + f * 6;
        Ok([usize::from(u16_at(d, o)?), usize::from(u16_at(d, o + 2)?), usize::from(u16_at(d, o + 4)?)])
    }).collect()
}

fn weld(p: &[V3]) -> Vec<usize> {
    let mut ids: Vec<([i64; 3], usize)> = Vec::new();
    let mut out: Vec<usize> = Vec::with_capacity(p.len());
    for v in p {
        let k: [i64; 3] = [(v[0] * 1e4).round() as i64, (v[1] * 1e4).round() as i64, (v[2] * 1e4).round() as i64];
        let id: usize = match ids.iter().find(|(x, _)| *x == k) {
            Some((_, i)) => *i,
            None => {
                ids.push((k, ids.len()));
                ids.len() - 1
            }
        };
        out.push(id);
    }
    out
}

fn open_edges(tris: &[[usize; 3]], p: &[V3]) -> (Vec<(usize, usize)>, Vec<usize>) {
    let w: Vec<usize> = weld(p);
    let edges: Vec<(usize, usize)> = tris.iter().flat_map(|t| [(w[t[0]], w[t[1]]), (w[t[1]], w[t[2]]), (w[t[2]], w[t[0]])]).collect();
    let have: BS<(usize, usize)> = edges.iter().copied().collect();
    (edges.into_iter().filter(|(a, b)| !have.contains(&(*b, *a))).collect(), w)
}

fn piece_faces(p: &[V3], tris: &[[usize; 3]]) -> Res<Vec<[usize; 3]>> {
    let top_y: f64 = p.iter().map(|v| v[1]).fold(f64::MIN, f64::max);
    let top: Vec<[usize; 3]> = tris.iter().copied().filter(|t| (p[t[0]][1] + p[t[1]][1] + p[t[2]][1]) / 3.0 > TOP_SHARE * top_y).collect();
    let (open, w): (Vec<(usize, usize)>, Vec<usize>) = open_edges(&top, p);
    let mut nxt: std::collections::BTreeMap<usize, usize> = std::collections::BTreeMap::new();
    for (a, b) in &open {
        nxt.insert(*a, *b);
    }
    if nxt.len() != open.len() {
        return Err(E::Format("triforce model: the top triangle's open edges do not form simple loops"));
    }
    let mut index_of: std::collections::BTreeMap<usize, usize> = std::collections::BTreeMap::new();
    for t in &top {
        for i in t {
            index_of.entry(w[*i]).or_insert(*i);
        }
    }
    let mut extra: Vec<[usize; 3]> = Vec::new();
    let mut seen: BS<usize> = BS::new();
    for a in nxt.keys().copied().collect::<Vec<usize>>() {
        if seen.contains(&a) {
            continue;
        }
        let mut lp: Vec<usize> = vec![a];
        while nxt[lp.last().unwrap()] != a {
            lp.push(nxt[lp.last().unwrap()]);
            if lp.len() > 3 {
                return Err(E::Format("triforce model: an open corner of the top triangle is not a single missing face"));
            }
        }
        seen.extend(lp.iter().copied());
        if lp.len() != 3 {
            return Err(E::Format("triforce model: an open corner of the top triangle is not a single missing face"));
        }
        extra.push([index_of[&lp[2]], index_of[&lp[1]], index_of[&lp[0]]]);
    }
    Ok(top.into_iter().chain(extra).collect())
}

#[derive(Debug, Clone, PartialEq)]
pub struct Info {
    pub faces: Vec<[usize; 3]>,
    pub min: V3,
    pub max: V3,
    pub radius: f64,
}

fn put(d: &mut [u8], o: usize, b: &[u8]) -> Res<()> {
    d.get_mut(o..o + b.len()).ok_or(E::Format("triforce model: write past the end"))?.copy_from_slice(b);
    Ok(())
}

pub fn rename(d: &mut [u8]) -> usize {
    let from: &[u8] = SRC_FMDB.as_bytes();
    let to: &[u8] = FMDB.as_bytes();
    let mut n: usize = 0;
    let mut i: usize = 0;
    while i + from.len() <= d.len() {
        if &d[i..i + from.len()] == from {
            d[i..i + to.len()].copy_from_slice(to);
            n += 1;
            i += from.len();
        } else {
            i += 1;
        }
    }
    n
}

pub fn build_model(src: &[u8]) -> Res<(Vec<u8>, Info)> {
    if FMDB.len() != SRC_FMDB.len() {
        return Err(E::Format("triforce model: the piece model name must keep the source name's length"));
    }
    let l: Layout = layout(src)?;
    let p: Vec<V3> = positions(src, &l)?;
    let tris: Vec<[usize; 3]> = faces(src, &l, l.icount)?;
    let piece: Vec<[usize; 3]> = piece_faces(&p, &tris)?;
    if piece.len() != PIECE_FACES {
        return Err(E::Msg(format!("triforce model: the top triangle has {} faces, not {PIECE_FACES}", piece.len())));
    }
    if !open_edges(&piece, &p).0.is_empty() {
        return Err(E::Format("triforce model: the piece is not a closed solid"));
    }
    let used: BS<usize> = piece.iter().flat_map(|t| t.iter().copied()).collect();
    let mut lo: V3 = [f64::MAX; 3];
    let mut hi: V3 = [f64::MIN; 3];
    for i in &used {
        for k in 0..3 {
            lo[k] = lo[k].min(p[*i][k]);
            hi[k] = hi[k].max(p[*i][k]);
        }
    }
    let centre: V3 = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
    let new_p: Vec<V3> = p.iter().map(|v| [(v[0] - centre[0]) * SCALE, (v[1] - centre[1]) * SCALE, (v[2] - centre[2]) * SCALE]).collect();
    let mut d: Vec<u8> = src.to_vec();
    for (i, v) in new_p.iter().enumerate() {
        let o: usize = l.vbuf + i * l.stride;
        for k in 0..3 {
            put(&mut d, o + 2 * k, &f64_to_half(v[k]).to_le_bytes())?;
        }
    }
    let half: Vec<V3> = used.iter().map(|i| {
        let v: V3 = new_p[*i];
        [half_to_f64(f64_to_half(v[0])), half_to_f64(f64_to_half(v[1])), half_to_f64(f64_to_half(v[2]))]
    }).collect();
    let mut lo: V3 = [f64::MAX; 3];
    let mut hi: V3 = [f64::MIN; 3];
    for v in &half {
        for k in 0..3 {
            lo[k] = lo[k].min(v[k]);
            hi[k] = hi[k].max(v[k]);
        }
    }
    let box_c: V3 = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
    let box_h: V3 = [(hi[0] - lo[0]) / 2.0, (hi[1] - lo[1]) / 2.0, (hi[2] - lo[2]) / 2.0];
    let radius: f64 = half.iter().map(|v| norm(sub(*v, box_c))).fold(0.0, f64::max);
    let piece: Vec<[usize; 3]> = corner_vertices(src, &l, &p, piece, &mut d)?;
    let mut idx: Vec<u8> = Vec::with_capacity(l.icount * 2);
    for t in &piece {
        for i in t {
            idx.extend_from_slice(&(u16::try_from(*i).map_err(|_| E::Format("triforce model: vertex index too large"))?).to_le_bytes());
        }
    }
    idx.resize(l.icount * 2, 0);
    put(&mut d, l.ibuf, &idx)?;
    let n: u32 = (piece.len() * 3) as u32;
    put(&mut d, l.mesh + 0x2C, &n.to_le_bytes())?;
    put(&mut d, l.sub, &[0u32.to_le_bytes(), n.to_le_bytes()].concat())?;
    let bx: Vec<u8> = box_c.iter().chain(box_h.iter()).flat_map(|v| (*v as f32).to_le_bytes()).collect();
    put(&mut d, l.bounds, &[bx.clone(), bx].concat())?;
    let sp: Vec<u8> = box_c.iter().map(|v| *v as f32).chain([radius as f32]).flat_map(|v| v.to_le_bytes()).collect();
    put(&mut d, l.sphere, &sp)?;
    let (gi, gc): (usize, usize) = glow_offsets(src)?;
    put(&mut d, gi, &GLOW_INTENSITY.to_le_bytes())?;
    put(&mut d, gc, &GLOW_COLOUR.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>())?;
    if rename(&mut d) == 0 {
        return Err(E::Format("triforce model: the source model does not carry its own name"));
    }
    Ok((d, Info { faces: piece, min: lo, max: hi, radius }))
}

fn corner_vertices(src: &[u8], l: &Layout, p: &[V3], piece: Vec<[usize; 3]>, d: &mut [u8]) -> Res<Vec<[usize; 3]>> {
    let s: usize = l.stride;
    let word = |i: usize, off: usize| -> Res<u32> { u32_at(src, l.vbuf + i * s + off) };
    let uv = |i: usize| -> Res<[f64; 2]> { Ok([f64::from(u16_at(src, l.vbuf + i * s + 16)?) / 65535.0, f64::from(u16_at(src, l.vbuf + i * s + 18)?) / 65535.0]) };
    let normal = |i: usize| -> Res<V3> { Ok(snorm10(word(i, 8)?)) };
    let (body, corners): (&[[usize; 3]], &[[usize; 3]]) = piece.split_at(piece.len() - CORNER_FACES);
    let taken: BS<usize> = piece.iter().flat_map(|t| t.iter().copied()).collect();
    let mut free: std::collections::VecDeque<usize> = (0..l.count).filter(|i| !taken.contains(i)).collect();
    if free.len() < 3 * CORNER_FACES {
        return Err(E::Format("triforce model: not enough unused vertices for the corner faces"));
    }
    let fronts: Vec<[usize; 3]> = body.iter().copied().filter(|t| face_normal(p, *t)[2] > 0.99).collect();
    if fronts.len() != 1 {
        return Err(E::Msg(format!("triforce model: {} faces face +z, want the one front face", fronts.len())));
    }
    let front: [usize; 3] = fronts[0];
    let mean = |t: [usize; 3]| -> Res<V3> {
        let mut m: V3 = [0.0; 3];
        for i in t {
            let n: V3 = normal(i)?;
            for k in 0..3 {
                m[k] += n[k] / 3.0;
            }
        }
        Ok(m)
    };
    if dot(face_normal(p, front), mean(front)?) < 0.9 {
        return Err(E::Format("triforce model: the front face's winding does not match its normals"));
    }
    let mut out: Vec<[usize; 3]> = body.to_vec();
    for t in corners {
        let n: V3 = face_normal(p, *t);
        if dot(n, mean(*t)?) <= 0.0 {
            return Err(E::Format("triforce model: a corner face faces inwards"));
        }
        let cen: V3 = [(p[t[0]][0] + p[t[1]][0] + p[t[2]][0]) / 3.0, (p[t[0]][1] + p[t[1]][1] + p[t[2]][1]) / 3.0, (p[t[0]][2] + p[t[1]][2] + p[t[2]][2]) / 3.0];
        let c: usize = *front.iter().min_by(|a, b| norm(sub(p[**a], cen)).total_cmp(&norm(sub(p[**b], cen)))).unwrap();
        let others: Vec<usize> = front.iter().copied().filter(|i| *i != c).collect();
        let (o1, o2): (usize, usize) = (others[0], others[1]);
        let (uc, u1, u2): ([f64; 2], [f64; 2], [f64; 2]) = (uv(c)?, uv(o1)?, uv(o2)?);
        let mut new: [usize; 3] = [0; 3];
        for (j, (k, (a, b))) in t.iter().zip(CORNER_UV).enumerate() {
            let slot: usize = free.pop_front().ok_or(E::Format("triforce model: ran out of vertex slots"))?;
            let mut rec: Vec<u8> = d[l.vbuf + k * s..l.vbuf + (k + 1) * s].to_vec();
            let w_bits: u32 = word(*k, 8)? >> 30;
            rec[8..12].copy_from_slice(&pack_snorm10(n, w_bits).to_le_bytes());
            rec[12..16].copy_from_slice(&d[l.vbuf + c * s + 12..l.vbuf + c * s + 16].to_vec());
            let u: f64 = (1.0 - a - b) * uc[0] + a * u1[0] + b * u2[0];
            let v: f64 = (1.0 - a - b) * uc[1] + a * u1[1] + b * u2[1];
            rec[16..18].copy_from_slice(&((u * 65535.0).round_ties_even() as u16).to_le_bytes());
            rec[18..20].copy_from_slice(&((v * 65535.0).round_ties_even() as u16).to_le_bytes());
            d[l.vbuf + slot * s..l.vbuf + (slot + 1) * s].copy_from_slice(&rec);
            new[j] = slot;
        }
        out.push(new);
    }
    Ok(out)
}

fn byml_entry(es: &[Entry], name: &str, pack: &str) -> Res<Byml> {
    Byml::parse(&sarc::get(es, name).ok_or_else(|| E::Msg(format!("{pack} has no {name}")))?.data)
}

pub fn build_pack(rf: &mut Romfs) -> Res<Vec<Entry>> {
    let tp: String = pack_of(TEMPLATE);
    let template: Vec<Entry> = sarc::parse(&rf.read_zs(&tp)?)?;
    let token: Vec<Entry> = sarc::parse(&rf.read_zs(&pack_of(ANIM_ACTOR))?)?;
    let relief: Vec<Entry> = sarc::parse(&rf.read_zs(&pack_of(RELIEF))?)?;
    let mut param: Byml = byml_entry(&template, &param_of(TEMPLATE), &tp)?;
    let comps: &mut Node = param.root.get_mut("Components").ok_or_else(|| E::Msg(format!("{TEMPLATE} has no Components")))?;
    let old_model: String = comps.get("ModelInfoRef").and_then(|v| v.as_str()).map(|s| s.trim_start_matches('?').to_string()).ok_or_else(|| E::Msg(format!("{TEMPLATE} has no ModelInfoRef")))?;
    let old_anim: String = comps.get("AnimationRef").and_then(|v| v.as_str()).map(|s| s.trim_start_matches('?').to_string()).ok_or_else(|| E::Msg(format!("{TEMPLATE} has no AnimationRef")))?;
    if comps.get("ASRef").and_then(|v| v.as_str()) != Some("?AS/Item_Common.root.asb") {
        return Err(E::Msg(format!("{TEMPLATE} no longer plays the Item_Common hold-up animation set")));
    }
    comps.set("ModelInfoRef", Node::Str(format!("?{}", model_info_of(FMDB))));
    comps.set("AnimationRef", Node::Str(format!("?{ANIM_PARAM}")));
    comps.set("ActorNameRef", Node::Str(crate::pickup_pack::actor::own_name_ref(ACTOR)));
    let mut info: Byml = byml_entry(&relief, &model_info_of(RELIEF), &pack_of(RELIEF))?;
    if info.root.get("FmdbName").and_then(|v| v.as_str()) != Some(SRC_FMDB) {
        return Err(E::Msg(format!("{RELIEF}'s model info does not name {SRC_FMDB}")));
    }
    info.root.set("FmdbName", Node::Str(FMDB.to_string()));
    info.root.set("ModelProjectName", Node::Str(PROJECT.to_string()));
    let anim: &Entry = sarc::get(&token, ANIM_PARAM).ok_or_else(|| E::Msg(format!("{ANIM_ACTOR} has no {ANIM_PARAM}")))?;
    let mut out: Vec<Entry> = template.iter().filter(|e| e.name != param_of(TEMPLATE) && e.name != old_model && e.name != old_anim).cloned().collect();
    out.push(Entry { name: param_of(ACTOR), data: param.write()? });
    out.push(Entry { name: model_info_of(FMDB), data: info.write()? });
    out.push(Entry { name: ANIM_PARAM.to_string(), data: anim.data.clone() });
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

fn aabb(v: V3) -> Node {
    Node::Map(vec![("X".to_string(), Node::F32(v[0] as f32)), ("Y".to_string(), Node::F32(v[1] as f32)), ("Z".to_string(), Node::F32(v[2] as f32))])
}

fn int(n: &Node, k: &str) -> i32 {
    match n.get(k) {
        Some(Node::I32(x)) => *x,
        Some(Node::U32(x)) => *x as i32,
        _ => 0,
    }
}

pub fn actor_rows(info: &mut Byml, game: &mut Byml, m: &Info, grow: usize) -> Res<()> {
    let base: Node = rows::need(info, TEMPLATE, ACTOR_INFO)?.clone();
    let tok: Node = rows::need(info, ANIM_ACTOR, ACTOR_INFO)?.clone();
    let mut a: Node = base.clone();
    a.remove("ModelVariationFmabName");
    a.set(ROW_ID, Node::Str(ACTOR.to_string()));
    a.set("ActorName", Node::Str(ACTOR.to_string()));
    a.set("ModelProjectName", Node::Str(PROJECT.to_string()));
    a.set("FmdbName", Node::Str(FMDB.to_string()));
    a.set("ModelAabbMin", aabb(m.min));
    a.set("ModelAabbMax", aabb(m.max));
    a.set("AnimationResources", tok.get("AnimationResources").cloned().ok_or_else(|| E::Msg(format!("{ANIM_ACTOR} has no AnimationResources")))?);
    let heap: i32 = int(&base, rows::HEAP).max(int(&tok, rows::HEAP)) + i32::try_from(grow).map_err(|_| E::Format("triforce piece: the pack grew too much"))?;
    a.set(rows::HEAP, Node::I32((heap + 7) / 8 * 8));
    a.set("PreActorRenderInfoHeapSize", Node::I32(int(&base, "PreActorRenderInfoHeapSize").max(int(&tok, "PreActorRenderInfoHeapSize"))));
    let mut g: Node = rows::need(game, ANIM_ACTOR, GAME_ACTOR_INFO)?.clone();
    g.set(ROW_ID, Node::Str(ACTOR.to_string()));
    let i: usize = rows::insert(info, a)?;
    let j: usize = rows::insert(game, g)?;
    if i != j {
        return Err(E::Msg(format!("triforce piece: {ACTOR} sits at {i} in the actor table and at {j} in the game actor table")));
    }
    Ok(())
}

pub fn pouch_row(pouch: &mut Byml) -> Res<()> {
    let r: Node = rows::pouch_row(rows::need(pouch, TEMPLATE, POUCH_INFO)?, ACTOR);
    rows::insert(pouch, r)?;
    Ok(())
}

pub fn text_file(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    let e: &Entry = sarc::get(&es, POUCH_MSG).ok_or_else(|| E::Msg(format!("a language archive has no {POUCH_MSG}")))?;
    let mut m: crate::msbt::Msbt = crate::msbt::parse(&e.data)?;
    m.put_markup(&format!("{ACTOR}_Name"), NAME)?;
    m.put_markup(&format!("{ACTOR}_GetMessage"), GET_MESSAGE)?;
    m.put_markup(&format!("{ACTOR}_GetCaption"), CAPTION)?;
    m.put_markup(&format!("{ACTOR}_Caption"), CAPTION)?;
    sarc::set(&mut es, POUCH_MSG, m.write()?);
    sarc::write(&es)
}

#[derive(Debug, Default)]
pub struct Made {
    pub outs: Vec<Out>,
    pub sizes: Vec<(String, u32)>,
}

fn current(rf: &mut Romfs, root: &PB, p: &str) -> Res<(Vec<u8>, Option<u32>)> {
    let f: PB = p.split('/').fold(root.clone(), |a, s| a.join(s));
    let z: Vec<u8> = match std::fs::read(&f) {
        Ok(b) => b,
        Err(_) => rf.read(p)?,
    };
    let id: Option<u32> = dict_id(&z);
    Ok((rf.zs.decompress(&z)?, id))
}

fn edited(rf: &mut Romfs, root: &PB, p: &str, f: impl FnOnce(&[u8]) -> Res<Vec<u8>>) -> Res<Out> {
    let (raw, id): (Vec<u8>, Option<u32>) = current(rf, root, p)?;
    let out: Vec<u8> = f(&raw)?;
    Ok(Out { path: p.to_string(), old: raw.len(), new: out.len(), z: zs::compress_raw(&out, id)? })
}

pub fn stage(rf: &mut Romfs, root: &PB, rst: &Rst) -> Res<Made> {
    if ACTOR.len() > MAX_NAME {
        return Err(E::Msg(format!("{ACTOR}: display names over {MAX_NAME} characters are not created")));
    }
    if rf.has(&pack_of(ACTOR))? {
        return Err(E::Msg(format!("the game already ships {ACTOR}")));
    }
    let mut m: Made = Made::default();
    let src_z: Vec<u8> = rf.read(&src_model())?;
    let src: Vec<u8> = rf.zs.decompress(&src_z)?;
    let (model, info): (Vec<u8>, Info) = build_model(&src)?;
    let mp: String = model_path();
    let model_size: u32 = rst.get(&src_model()).ok_or_else(|| E::Msg(format!("{} has no size table entry", src_model())))?;
    m.sizes.push((mp.clone(), model_size.max(model.len() as u32)));
    m.outs.push(Out { path: mp, old: 0, new: model.len(), z: zs::compress_raw(&model, dict_id(&src_z))? });
    let es: Vec<Entry> = build_pack(rf)?;
    let template_raw: Vec<u8> = rf.read_zs(&pack_of(TEMPLATE))?;
    let near: Vec<(String, usize)> = sarc::parse(&template_raw)?.iter().map(|e| (e.name.clone(), e.data.len())).collect();
    let raw: Vec<u8> = sarc::write(&es)?;
    for e in es.iter().filter(|e| e.name.contains(ACTOR) || e.name.contains(FMDB)) {
        m.sizes.push((e.name.clone(), file_size(rst, &near, &e.name, e.data.len())?));
    }
    let pp: String = pack_of(ACTOR);
    m.sizes.push((pp.clone(), pack_size(raw.len())?));
    let pid: Option<u32> = dict_id(&rf.read(&pack_of(TEMPLATE))?);
    m.outs.push(Out { path: pp, old: 0, new: raw.len(), z: zs::compress_raw(&raw, pid)? });
    let grow: usize = raw.len().saturating_sub(template_raw.len());
    let (iraw, iid): (Vec<u8>, Option<u32>) = current(rf, root, ACTOR_INFO)?;
    let (graw, gid): (Vec<u8>, Option<u32>) = current(rf, root, GAME_ACTOR_INFO)?;
    let mut ai: Byml = Byml::parse(&iraw)?;
    let mut gi: Byml = Byml::parse(&graw)?;
    actor_rows(&mut ai, &mut gi, &info, grow)?;
    for (p, y, old, id) in [(ACTOR_INFO, &ai, iraw.len(), iid), (GAME_ACTOR_INFO, &gi, graw.len(), gid)] {
        let out: Vec<u8> = y.write()?;
        m.outs.push(Out { path: p.to_string(), old, new: out.len(), z: zs::compress_raw(&out, id)? });
    }
    m.outs.push(edited(rf, root, POUCH_INFO, |raw: &[u8]| {
        let mut y: Byml = Byml::parse(raw)?;
        pouch_row(&mut y)?;
        y.write()
    })?);
    for l in crate::hints::languages(rf)? {
        m.outs.push(edited(rf, root, &l, text_file)?);
    }
    Ok(m)
}

pub fn write(rf: &mut Romfs, pk: &Pack, rst: &mut Option<Rst>, on: bool) -> Res<usize> {
    if !on {
        return Ok(0);
    }
    if rst.is_none() {
        *rst = Some(rsizetable::load(rf)?);
    }
    let t: &mut Rst = rst.as_mut().ok_or(E::Format("triforce piece: no size table"))?;
    let root: PB = pk.work.join("romfs");
    let m: Made = stage(rf, &root, t)?;
    for o in &m.outs {
        pk.write_romfs(&o.path, &o.z)?;
    }
    for (p, sz) in &m.sizes {
        t.set_size(p, *sz)?;
    }
    for o in m.outs.iter().filter(|o| !m.sizes.iter().any(|s| s.0 == o.path)) {
        grow_out(rf, t, o)?;
    }
    Ok(m.outs.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn real() -> Option<PB> {
        let p: PB = ootrr_game::test_romfs::path();
        if p.join("Pack").join("ZsDic.pack.zs").is_file() {
            Some(p)
        } else {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            None
        }
    }

    #[test]
    fn halves_round_trip_and_round_to_nearest_even() {
        for h in [0u16, 1, 0x3C00, 0xBC00, 0x3555, 0x7BFF, 0x0400, 0x03FF, 0x8001] {
            assert_eq!(f64_to_half(half_to_f64(h)), h, "{h:#x}");
        }
        assert_eq!(f64_to_half(1.0 + 1.0 / 2048.0), 0x3C00);
        assert_eq!(f64_to_half(1.0 + 3.0 / 2048.0), 0x3C02);
        assert_eq!(f64_to_half(0.0), 0);
    }

    #[test]
    fn snorm_words_round_trip() {
        let w: u32 = pack_snorm10([0.5, -0.25, 1.0], 1);
        let v: [f64; 3] = snorm10(w);
        assert!((v[0] - 0.5).abs() < 0.003 && (v[1] + 0.25).abs() < 0.003 && (v[2] - 1.0).abs() < 1e-9);
        assert_eq!(w >> 30, 1);
    }

    #[test]
    fn the_piece_model_is_one_closed_gold_triangle_of_item_size_centred_on_its_origin() {
        let Some(root) = real() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let src: Vec<u8> = rf.read_zs(&src_model()).unwrap();
        let (d, info): (Vec<u8>, Info) = build_model(&src).unwrap();
        assert_eq!(d.len(), src.len());
        let l: Layout = layout(&d).unwrap();
        assert_eq!(l.name, FMDB);
        assert_eq!(l.icount, PIECE_FACES * 3);
        let p: Vec<V3> = positions(&d, &l).unwrap();
        let tris: Vec<[usize; 3]> = faces(&d, &l, l.icount).unwrap();
        assert_eq!(tris, info.faces);
        assert!(open_edges(&tris, &p).0.is_empty());
        let size: V3 = sub(info.max, info.min);
        assert!(size[0] > 0.3 && size[0] < 0.5 && size[1] > 0.25 && size[1] < 0.45 && size[2] < 0.06, "{size:?}");
        assert!((info.max[0] + info.min[0]).abs() < 4e-3 && (info.max[1] + info.min[1]).abs() < 4e-3);
        let (gi, gc): (usize, usize) = glow_offsets(&d).unwrap();
        assert_eq!(f32::from_le_bytes(d[gi..gi + 4].try_into().unwrap()), GLOW_INTENSITY);
        assert_eq!(f32::from_le_bytes(d[gc..gc + 4].try_into().unwrap()), GLOW_COLOUR[0]);
        assert!(d.windows(6).any(|w| w == b"\x04\x00Root"), "the hold-up animation turns the bone Root");
        assert!(!d.windows(SRC_FMDB.len()).any(|w| w == SRC_FMDB.as_bytes()));
        assert!(d[l.ibuf + l.icount * 2..l.ibuf + src_layout_isize(&src)].iter().all(|b| *b == 0));
    }

    fn src_layout_isize(src: &[u8]) -> usize {
        let l: Layout = layout(src).unwrap();
        l.icount * 2
    }

    #[test]
    fn the_pack_swaps_the_rupee_model_for_the_piece_and_keeps_the_hold_up_set() {
        let Some(root) = real() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let es: Vec<Entry> = build_pack(&mut rf).unwrap();
        let names: Vec<&str> = es.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&param_of(ACTOR).as_str()) && names.contains(&model_info_of(FMDB).as_str()) && names.contains(&ANIM_PARAM));
        assert!(!names.contains(&param_of(TEMPLATE).as_str()));
        assert!(!names.iter().any(|n| n.contains("Obj_Rupee_Green.engine__component__ModelInfo")));
        let p: Byml = byml_entry(&es, &param_of(ACTOR), "piece").unwrap();
        let c: &Node = p.root.get("Components").unwrap();
        assert_eq!(c.get("ModelInfoRef").and_then(|v| v.as_str()), Some(format!("?{}", model_info_of(FMDB)).as_str()));
        assert_eq!(c.get("ASRef").and_then(|v| v.as_str()), Some("?AS/Item_Common.root.asb"));
        let mi: Byml = byml_entry(&es, &model_info_of(FMDB), "piece").unwrap();
        assert_eq!(mi.root.get("FmdbName").and_then(|v| v.as_str()), Some(FMDB));
    }

    #[test]
    fn the_rows_and_text_land_in_the_real_tables() {
        let Some(root) = real() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let src: Vec<u8> = rf.read_zs(&src_model()).unwrap();
        let (_, info): (Vec<u8>, Info) = build_model(&src).unwrap();
        let mut ai: Byml = rf.read_byml(ACTOR_INFO).unwrap();
        let mut gi: Byml = rf.read_byml(GAME_ACTOR_INFO).unwrap();
        let mut pi: Byml = rf.read_byml(POUCH_INFO).unwrap();
        actor_rows(&mut ai, &mut gi, &info, 1000).unwrap();
        pouch_row(&mut pi).unwrap();
        let a: &Node = rows::find(&ai, ACTOR).unwrap();
        assert_eq!(a.get("FmdbName").and_then(|v| v.as_str()), Some(FMDB));
        assert_eq!(a.get("ActorName").and_then(|v| v.as_str()), Some(ACTOR));
        assert!(a.get("ModelVariationFmabName").is_none());
        assert!(rows::find(&gi, ACTOR).is_some());
        assert!(rows::find(&pi, ACTOR).is_some());
        assert!(rows::sorted(&ai).unwrap() && rows::sorted(&gi).unwrap());
        let lang: String = crate::hints::languages(&rf).unwrap().into_iter().find(|l| l.contains("USen")).unwrap();
        let t: Vec<u8> = text_file(&rf.read_zs(&lang).unwrap()).unwrap();
        let es: Vec<Entry> = sarc::parse(&t).unwrap();
        let msg: crate::msbt::Msbt = crate::msbt::parse(&sarc::get(&es, POUCH_MSG).unwrap().data).unwrap();
        for sfx in ["_Name", "_GetMessage", "_GetCaption", "_Caption"] {
            assert!(msg.find(&format!("{ACTOR}{sfx}")).is_some(), "{sfx}");
        }
    }
}
