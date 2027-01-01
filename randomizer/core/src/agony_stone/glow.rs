use std::collections::BTreeSet as BS;
use std::path::Path as P;

use crate::agony_stone::asb::{put, u32_at, Asb};
use crate::byml::{Byml as By, Node as Nd};
use crate::difficulty::elink::{Call, Link, Param, User, TEXT};
use crate::difficulty::fx::{ASSET_NAME, RUNTIME_NAME};
use crate::error::{Error as E, Res};
use crate::flow_locations::dict_id;
use crate::romfs::Romfs as Rf;
use crate::rsizetable::hash;
use crate::staging::Out as Ot;
use crate::story_skip::stage_late_file as late;
use crate::zs;

pub const AS_FILE: &str = "AS/Armor_Child_AgonyStone.root.asb.zs";
pub const ANIM_FILE: &str = "Model/Item_AgonyStone.anim.bfres.zs";
pub const LINK_FILE: &str = "ELink2/elink2.Product.110.belnk.zs";
pub const RUMBLE_FILE: &str = "RSDB/RumbleCall.Product.111.rstbl.byml.zs";
pub const USER: &str = "Armor_Child_AgonyStone";
pub const DIM: &str = "RoomDim";
pub const FAR_SILVER: &str = "FarSilver";
pub const NEAR_SILVER: &str = "NearSilver";
pub const FAR_GOLD: &str = "FarGold";
pub const NEAR_GOLD: &str = "NearGold";
pub const WEAK_CALL: &str = "Ootrr_AgonyWeak";
pub const STRONG_CALL: &str = "PlayerDottSmall";
pub const WEAK_GAIN: f32 = 0.08;
pub const SILVER_RGB: [f32; 3] = [0.75, 0.82, 0.95];
pub const GOLD_RGB: [f32; 3] = [1.0, 0.82, 0.15];
pub const DIM_LEVEL: f32 = 0.5;
pub const SILVER_PEAK: f32 = 2.5;
pub const SILVER_LIGHT: [f32; 3] = [0.7, 0.82, 1.0];
pub const GOLD_LIGHT: [f32; 3] = [1.0, 0.62, 0.02];
pub const FAR_SET: &str = "Obj_AgonyStone_PointLight_Far_00";
pub const NEAR_SET: &str = "Obj_AgonyStone_PointLight_Near_00";
pub const DIM_SET: &str = "Obj_AgonyStone_PointLight_Dim_00";
pub const SPARE_SET: &str = "Obj_AgonyStone_PointLight_Dims_00";
pub const SILVER_FAR_SET: &str = "Obj_AgonyStone_PointLight_Arg_00";
pub const SILVER_NEAR_SET: &str = "Obj_AgonyStone_PointLight_Args_00";
pub const GOLD_FAR_SET: &str = "Obj_AgonyStone_PointLight_Gol_00";
pub const GOLD_NEAR_SET: &str = "Obj_AgonyStone_PointLight_Gold_00";
pub const LIGHTS: [(&str, &str, &str, f32); 5] = [
    (NEAR_GOLD, "ON_near", GOLD_NEAR_SET, 1.0),
    (FAR_GOLD, "ON_far", GOLD_FAR_SET, 0.7),
    (NEAR_SILVER, "ON_near", SILVER_NEAR_SET, 1.0),
    (FAR_SILVER, "ON_far", SILVER_FAR_SET, 0.7),
    (DIM, "ON_far", DIM_SET, 0.12),
];
pub const EFFECTS: &str = "Effect/EffectFileInfo.Product.110.Nin_Ounce_NVN2.byml.zs";
pub const TEXTURE: &str = "Noise_Cloud_Fog_Magic_00_Dir_Fi";
pub const BUNDLES: [Bundle; 3] = [
    Bundle { user: "Ootrr_AgonyStone_Dim00", sets: [DIM_SET, SPARE_SET], rgb: SILVER_LIGHT, glow: 12.0, steady: true },
    Bundle { user: "Ootrr_AgonyStone_Near0", sets: [SILVER_FAR_SET, SILVER_NEAR_SET], rgb: SILVER_LIGHT, glow: 30.0, steady: false },
    Bundle { user: "Ootrr_AgonyStone_Gold0", sets: [GOLD_FAR_SET, GOLD_NEAR_SET], rgb: GOLD_LIGHT, glow: 60.0, steady: false },
];
const SHADERS: [Shader; 2] = [
    Shader { red: &[0x12974], minus_red: 0x128e4, late: [0x11c14, 0x11c24], ramp: [(0x11c30, [0x180d_8823, 0x0001_000b, 0x040f_e200], 0x000d_8802), (0x11c40, [0x180c_8423, 0x0001_000b, 0x000f_e200], 0x000c_8802)] },
    Shader { red: &[0x13c64, 0x14bf4], minus_red: 0x14bb4, late: [0x13a74, 0x13a84], ramp: [(0x13a90, [0x0105_8823, 0x0001_0000, 0x040f_e200], 0x0005_8802), (0x13aa0, [0x0104_8423, 0x0001_0000, 0x000f_e200], 0x0004_8802)] },
];
const SHADER_GLOW: f32 = 30.0;
const SHADER_RAMP: [u32; 2] = [0x4040_0003, 0x4040_0000];
const MOV_TAIL: [u32; 2] = [0x0f00, 0x000f_e200];
const HALO: [f32; 3] = [1.0, 0.9, 0.1];
const HALO_AT: [[usize; 2]; 2] = [[0x518c, 0x51a0], [0xa27c, 0xa290]];
const HALO_MAX: [usize; 2] = [0x5180, 0xa270];
const HALO_END: [usize; 2] = [0x51b0, 0xa2a0];
const POINT: [f32; 3] = [1.0, 1.0, 0.1];
const POINT_AT: [usize; 2] = [0x5e68, 0xaf58];
const WAVE_AT: [usize; 2] = [0x60f4, 0xb1e4];
const WAVE: [u32; 2] = [0x2c01, 0x0c01];
const PHASE_AT: [usize; 2] = [0x11664, 0x13824];
const PHASE: u32 = 0x3e22_f983;
const SINE_AT: [usize; 2] = [0x116a8, 0x13868];
const SINE: [u32; 2] = [0x0400, 0];
const GLOW_TEXTURE: [f32; 3] = [0.52, 1.0, 0.29];
const STONE: [(u64, f32); 4] = [(0xf981_7348_1c0c_bf24, 0.7), (0x68e1_31e7_2bcd_91ad, 0.025), (0xe647_277d_46e8_c1d8, 0.032), (0x0187_464e_c654_1f6e, 0.5)];
const PARAMS: usize = 0x48;
const PARAM: usize = 0x18;
const CONSTS: usize = 0x60;
const CONSTS_PTR: usize = 0x28;
const PARAM_COUNT: usize = 0x38;
const CONST_COUNT: usize = 0x3c;
const HEAD_CONSTS: usize = 0x64;
const COLOR_SILVER: &str = "Color_Silver";
const COLOR_GOLD: &str = "Color_Gold";
const ON_DIM: &str = "On_DimSilver";
const BLINK_SILVER: &str = "On_BlinkSilver";
const BLINK: &str = "On_Blink";
const BLINK_QUICK: &str = "On_BlinkQuick";
const COMMANDS: [(&str, &str, &str, &str); 5] = [
    (DIM, "Off", ON_DIM, COLOR_SILVER),
    (FAR_SILVER, BLINK, BLINK_SILVER, COLOR_SILVER),
    (NEAR_SILVER, BLINK_QUICK, BLINK_QUICK, COLOR_SILVER),
    (FAR_GOLD, BLINK, BLINK_SILVER, COLOR_GOLD),
    (NEAR_GOLD, BLINK_QUICK, BLINK_QUICK, COLOR_GOLD),
];
const FMAA: usize = 0x70;
const ARRAY_PTR: usize = 0x68;
const DICT_PTR: usize = 0x70;
const COUNT_AT: usize = 0xe4;
const RLT_PTR: usize = 0x18;
const SIZE_AT: usize = 0x1c;
const DATA_PTR: usize = 0x20;
const RGB: [u32; 3] = [20, 21, 22];
const SLOT: usize = 16;
const ACTION: usize = 16;
const TRIGGER: usize = 40;

fn bad(m: &str) -> E {
    E::Msg(format!("agony glow: {m}"))
}

fn at(b: &[u8], o: usize) -> Res<usize> {
    Ok(u32_at(b, o)? as usize)
}

fn small(n: usize) -> Res<u32> {
    u32::try_from(n).map_err(|_| bad("a file is too large"))
}

fn half(b: &[u8], o: usize) -> Res<usize> {
    Ok(at(b, o)? & 0xffff)
}

pub fn pointers(b: &[u8]) -> Res<BS<usize>> {
    let r: usize = at(b, RLT_PTR)?;
    if b.get(r..r + 4) != Some(b"_RLT".as_slice()) {
        return Err(bad("the animation file has no relocation table"));
    }
    let sections: usize = at(b, r + 8)?;
    let mut out: BS<usize> = BS::new();
    for i in 0..at(b, r + 16 + 20)? {
        let e: usize = r + 16 + 24 * sections + 8 * i;
        let (pos, shape): (usize, usize) = (at(b, e)?, at(b, e + 4)?);
        let (many, run, pad): (usize, usize, usize) = (shape & 0xffff, shape >> 16 & 0xff, shape >> 24);
        for s in 0..many {
            for k in 0..run {
                out.insert(pos + 8 * (s * (run + pad) + k));
            }
        }
    }
    Ok(out)
}

fn bit(s: &[u8], n: i32) -> usize {
    let Ok(n) = usize::try_from(n) else {
        return 0;
    };
    s.len().checked_sub(1 + n / 8).map_or(0, |i| usize::from(s[i] >> (n % 8) & 1))
}

pub fn tree(names: &[&str]) -> Vec<(i32, [usize; 2])> {
    let all: Vec<&[u8]> = std::iter::once("").chain(names.iter().copied()).map(str::as_bytes).collect();
    let mut t: Vec<(i32, [usize; 2])> = vec![(-1, [0, 0])];
    let mut up: Vec<usize> = vec![0];
    for i in 1..all.len() {
        let s: &[u8] = all[i];
        let (mut last, mut n): (usize, usize) = (0, t[0].1[0]);
        while t[n].0 > t[last].0 {
            last = n;
            n = t[n].1[bit(s, t[n].0)];
        }
        let end: i32 = 8 * s.len().max(all[n].len()) as i32;
        let diff: i32 = (0..end).find(|k| bit(s, *k) != bit(all[n], *k)).unwrap_or(end);
        let (mut p, mut c): (usize, usize) = (0, t[0].1[0]);
        while t[c].0 > t[p].0 && t[c].0 < diff {
            p = c;
            c = t[c].1[bit(s, t[c].0)];
        }
        let mut kids: [usize; 2] = [c; 2];
        kids[bit(s, diff)] = i;
        t.push((diff, kids));
        up.push(p);
        let side: usize = bit(s, t[p].0);
        t[p].1[side] = i;
    }
    t
}

pub fn text(b: &[u8], o: usize) -> Res<&str> {
    let n: usize = half(b, o)?;
    b.get(o + 2..o + 2 + n).and_then(|x| std::str::from_utf8(x).ok()).ok_or_else(|| bad("a name leaves the animation file"))
}

pub struct Bundle {
    pub user: &'static str,
    pub sets: [&'static str; 2],
    pub rgb: [f32; 3],
    pub glow: f32,
    pub steady: bool,
}

struct Shader {
    red: &'static [usize],
    minus_red: usize,
    late: [usize; 2],
    ramp: [(usize, [u32; 3], u32); 2],
}

pub fn bundle_file(user: &str) -> String {
    format!("Effect/{user}.Nin_Ounce_NVN2.vsetb.byml.zs")
}

pub fn size_peer(path: &str) -> Option<String> {
    BUNDLES.iter().any(|b| path == bundle_file(b.user)).then(|| bundle_file(USER))
}

fn swap(b: &mut [u8], o: usize, was: u32, now: u32) -> Res<()> {
    if u32_at(b, o)? != was {
        return Err(bad(&format!("the light effect holds another value at {o:#x}, the game files differ")));
    }
    put(b, o, now)
}

fn tint(b: &mut [u8], o: usize, was: [f32; 3], now: [f32; 3]) -> Res<()> {
    for (i, (w, n)) in was.into_iter().zip(now).enumerate() {
        swap(b, o + 4 * i, w.to_bits(), n.to_bits())?;
    }
    Ok(())
}

fn repaint(b: &mut [u8], s: &Shader, rgb: [f32; 3]) -> Res<()> {
    for o in s.red {
        swap(b, *o, SHADER_GLOW.to_bits(), rgb[0].to_bits())?;
    }
    swap(b, s.minus_red, (-SHADER_GLOW).to_bits(), (-rgb[0]).to_bits())?;
    for (i, (o, was, head)) in s.ramp.into_iter().enumerate() {
        let v: u32 = rgb[i + 1].to_bits();
        swap(b, s.late[i], SHADER_GLOW.to_bits(), v)?;
        swap(b, o, was[0], head)?;
        swap(b, o + 4, SHADER_RAMP[i], v)?;
        swap(b, o + 8, was[1], MOV_TAIL[0])?;
        swap(b, o + 12, was[2], MOV_TAIL[1])?;
    }
    Ok(())
}

pub fn bundle(raw: &[u8], to: &Bundle) -> Res<Vec<u8>> {
    let mut b: Vec<u8> = raw.to_vec();
    for (i, s) in SHADERS.iter().enumerate() {
        repaint(&mut b, s, to.rgb.map(|v| v * to.glow))?;
        tint(&mut b, HALO_MAX[i], [1.0; 3], to.rgb)?;
        tint(&mut b, HALO_END[i], [1.0; 3], to.rgb)?;
        for o in HALO_AT[i] {
            tint(&mut b, o, HALO, to.rgb)?;
        }
        tint(&mut b, POINT_AT[i], POINT, to.rgb)?;
        if to.steady {
            swap(&mut b, WAVE_AT[i], WAVE[0], WAVE[1])?;
            swap(&mut b, PHASE_AT[i], PHASE, 0)?;
            swap(&mut b, SINE_AT[i], SINE[0], SINE[1])?;
        }
    }
    for (old, new) in [(USER, to.user), (FAR_SET, to.sets[0]), (NEAR_SET, to.sets[1])] {
        let spots: Vec<usize> = raw.windows(old.len()).enumerate().filter(|(_, w)| *w == old.as_bytes()).map(|(i, _)| i).collect();
        if spots.len() != 2 || old.len() != new.len() {
            return Err(bad("the light effect is named in other places, the game files differ"));
        }
        for o in spots {
            b[o..o + new.len()].copy_from_slice(new.as_bytes());
        }
    }
    Ok(b)
}

pub fn effects(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    let gone = |k: &str| -> E { bad(&format!("the effect list has no {k}")) };
    for b in &BUNDLES {
        let name = || -> Nd { Nd::Str(b.user.to_string()) };
        y.root.get_mut("BinaryDict").ok_or_else(|| gone("BinaryDict"))?.set(b.user, name());
        let sets: &mut Vec<Nd> = y.root.get_mut("EsetbList").and_then(Nd::as_arr_mut).ok_or_else(|| gone("EsetbList"))?;
        let low: String = b.user.to_lowercase();
        let to: usize = sets.iter().position(|s| s.as_str().is_some_and(|s| s.to_lowercase() > low)).unwrap_or(sets.len());
        sets.insert(to, name());
        y.root.get_mut("StaticEsetb").and_then(Nd::as_arr_mut).ok_or_else(|| gone("StaticEsetb"))?.push(name());
    }
    let looks: &mut Vec<Nd> = y.root.get_mut("StaticTexture").and_then(Nd::as_arr_mut).ok_or_else(|| gone("StaticTexture"))?;
    if !looks.iter().any(|t| t.as_str() == Some(TEXTURE)) {
        looks.push(Nd::Str(TEXTURE.to_string()));
    }
    y.write()
}

pub fn stone(rgb: [f32; 3]) -> [[f32; 3]; 4] {
    let [glow, a, b, c]: [[f32; 3]; 4] = STONE.map(|s| rgb.map(|v| v * s.1));
    [[0, 1, 2].map(|i| glow[i] / GLOW_TEXTURE[i]), a, b, c]
}

fn paint(data: &mut Vec<u8>, base: usize, rgb: [f32; 3]) -> Res<()> {
    if data.len() != CONSTS + 32 || u32_at(data, PARAM_COUNT)? >> 16 != 1 || u32_at(data, CONST_COUNT)? >> 16 != 4 {
        return Err(bad("a colour animation has another layout"));
    }
    let low = |v: u32, n: usize| -> Res<u32> { Ok(v & 0xffff | small(n)? << 16) };
    let (params, consts): (u32, u32) = (low(u32_at(data, PARAM_COUNT)?, STONE.len())?, low(u32_at(data, CONST_COUNT)?, 4 * STONE.len())?);
    put(data, PARAM_COUNT, params)?;
    put(data, CONST_COUNT, consts)?;
    put(data, CONSTS_PTR, small(base + PARAMS + PARAM * STONE.len())?)?;
    data.truncate(PARAMS);
    for (i, (id, _)) in STONE.into_iter().enumerate() {
        data.extend(id.to_le_bytes());
        data.extend([0, small(4 * i)? << 16, 0xffff_0004, 0].iter().flat_map(|v| v.to_le_bytes()));
    }
    for c in stone(rgb) {
        for (i, v) in c.into_iter().chain([1.0]).enumerate() {
            data.extend(small(4 * i)?.to_le_bytes());
            data.extend(v.to_le_bytes());
        }
    }
    Ok(())
}

struct New {
    from: &'static str,
    name: &'static str,
    edits: Vec<(usize, f32, f32)>,
    paint: Option<[f32; 3]>,
}

fn news() -> Vec<New> {
    let color = |name: &'static str, c: [f32; 3]| -> New { New { from: "Color_00", name, edits: Vec::new(), paint: Some(c) } };
    let [r, g, b]: [f32; 3] = stone(SILVER_RGB)[0];
    vec![
        color(COLOR_SILVER, SILVER_RGB),
        color(COLOR_GOLD, GOLD_RGB),
        New { from: "Off", name: ON_DIM, edits: vec![(0x7c, 0.3, r), (0x84, 1.0, g), (0x8c, 0.0, b), (0x9c, 0.5, DIM_LEVEL)], paint: None },
        New { from: BLINK, name: BLINK_SILVER, edits: vec![(0xa0, 5.0, SILVER_PEAK), (0xb0, 5.0, SILVER_PEAK)], paint: None },
    ]
}

pub fn anims(b: &[u8]) -> Res<Vec<(String, usize)>> {
    let a: usize = at(b, ARRAY_PTR)?;
    (0..half(b, COUNT_AT)?).map(|i| Ok((text(b, at(b, a + FMAA * i + 8)?)?.to_string(), a + FMAA * i))).collect()
}

pub fn anim_file(raw: &[u8]) -> Res<Vec<u8>> {
    let old: Vec<(String, usize)> = anims(raw)?;
    let mut ptrs: BS<usize> = pointers(raw)?;
    let was: BS<usize> = ptrs.clone();
    let rlt: usize = at(raw, RLT_PTR)?;
    let mut out: Vec<u8> = raw[..rlt].to_vec();
    let mut starts: Vec<usize> = old.iter().map(|x| at(raw, x.1 + DATA_PTR)).collect::<Res<Vec<usize>>>()?;
    starts.push(raw.windows(4).position(|w| w == b"_STR").ok_or_else(|| bad("the animation file has no names"))?);
    let mut heads: Vec<(Vec<u8>, usize)> = old.iter().map(|x| (raw[x.1..x.1 + FMAA].to_vec(), x.1)).collect();
    let mut names: Vec<(String, usize)> = old.iter().map(|x| Ok((x.0.clone(), at(raw, x.1 + 8)?))).collect::<Res<Vec<(String, usize)>>>()?;
    for n in news() {
        let i: usize = old.iter().position(|x| x.0 == n.from).ok_or_else(|| bad("an animation to copy is missing"))?;
        let (from, to): (usize, usize) = (starts[i], starts[i + 1]);
        out.resize(out.len().next_multiple_of(8), 0);
        let base: usize = out.len();
        let mut data: Vec<u8> = raw[from..to].to_vec();
        for (o, want, v) in n.edits {
            if f32::from_bits(u32_at(&data, o)?) != want {
                return Err(bad(&format!("{} does not hold {want} at {o:#x}", n.from)));
            }
            put(&mut data, o, v.to_bits())?;
        }
        let shift = |v: usize| -> usize { if v >= from && v < to { v - from + base } else { v } };
        for p in was.range(from..to) {
            let v: usize = at(&data, p - from)?;
            put(&mut data, p - from, small(shift(v))?)?;
            ptrs.insert(p - from + base);
        }
        if let Some(rgb) = n.paint {
            paint(&mut data, base, rgb)?;
        }
        out.extend(data);
        let label: usize = out.len();
        out.extend(u16::try_from(n.name.len()).map_err(|_| bad("a long name"))?.to_le_bytes());
        out.extend(n.name.as_bytes());
        out.push(0);
        let mut head: Vec<u8> = heads[i].0.clone();
        for p in was.range(old[i].1..old[i].1 + FMAA) {
            let o: usize = p - old[i].1;
            let v: usize = at(&head, o)?;
            put(&mut head, o, small(shift(v))?)?;
        }
        put(&mut head, 8, small(label)?)?;
        if n.paint.is_some() {
            put(&mut head, HEAD_CONSTS, small(4 * STONE.len())? << 16)?;
        }
        heads.push((head, old[i].1));
        names.push((n.name.to_string(), label));
    }
    out.resize(out.len().next_multiple_of(8), 0);
    let array: usize = out.len();
    for (i, (h, from)) in heads.iter().enumerate() {
        out.extend(h);
        ptrs.extend(was.range(*from..from + FMAA).map(|p| p - from + array + FMAA * i));
    }
    let dict: usize = out.len();
    let labels: Vec<&str> = names.iter().map(|n| n.0.as_str()).collect();
    let empty: usize = at(raw, at(raw, DICT_PTR)? + 16)?;
    out.extend([0u32, small(labels.len())?].iter().flat_map(|v| v.to_le_bytes()));
    for ((n, kids), label) in tree(&labels).into_iter().zip(std::iter::once(empty).chain(names.iter().map(|n| n.1))) {
        out.extend(n.to_le_bytes());
        for k in kids {
            out.extend(u16::try_from(k).map_err(|_| bad("too many animations"))?.to_le_bytes());
        }
        ptrs.insert(out.len());
        out.extend((label as u64).to_le_bytes());
    }
    put(&mut out, ARRAY_PTR, small(array)?)?;
    put(&mut out, DICT_PTR, small(dict)?)?;
    let n: u32 = small(names.len())?;
    let high: u32 = u32_at(&out, COUNT_AT)? & 0xffff_0000;
    put(&mut out, COUNT_AT, high | n)?;
    let end: usize = out.len();
    let mut runs: Vec<(usize, u32)> = Vec::new();
    for p in &ptrs {
        match runs.last_mut() {
            Some((s, k)) if *p == *s + 8 * *k as usize && *k < 255 => *k += 1,
            _ => runs.push((*p, 1)),
        }
    }
    let sections: usize = at(raw, rlt + 8)?;
    let mut t: Vec<u8> = raw[rlt..rlt + 16 + 24 * sections].to_vec();
    if (1..sections).any(|s| at(&t, 16 + 24 * s + 20).ok() != Some(0)) {
        return Err(bad("the relocation table has more than one full section"));
    }
    put(&mut t, 4, small(end)?)?;
    for s in 0..sections {
        let o: usize = 16 + 24 * s;
        put(&mut t, o + 8, if s == 0 { 0 } else { small(end)? })?;
        put(&mut t, o + 12, if s == 0 { small(end)? } else { 0 })?;
        put(&mut t, o + 16, if s == 0 { 0 } else { small(runs.len())? })?;
        put(&mut t, o + 20, if s == 0 { small(runs.len())? } else { 0 })?;
    }
    out.extend(t);
    for (p, k) in runs {
        out.extend(small(p)?.to_le_bytes());
        out.extend((1 | k << 16).to_le_bytes());
    }
    let size: u32 = small(out.len())?;
    put(&mut out, RLT_PTR, small(end)?)?;
    put(&mut out, SIZE_AT, size)?;
    Ok(out)
}

pub fn sequence(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Asb = Asb::parse(raw)?;
    let find = |a: &Asb, clip: &str| -> Res<usize> { (0..a.nodes.len()).find(|n| a.nodes[*n].head[0] == 0x0b && a.clip(*n) == Some(clip)).ok_or_else(|| bad("a clip to copy is missing")) };
    for (name, from, clip, color) in COMMANDS {
        let host: usize = find(&a, from)?;
        let tint: usize = find(&a, "Color_Default")?;
        a.add_command(name, [(host, clip), (tint, color)])?;
    }
    a.write()
}

pub fn rumble(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    let rows: &mut Vec<Nd> = y.root.as_arr_mut().ok_or_else(|| bad("the rumble table is not a list"))?;
    let name = |r: &Nd| -> String { r.get("Name").and_then(Nd::as_str).unwrap_or("").to_string() };
    let mut r: Nd = rows.iter().find(|r| name(r) == STRONG_CALL).cloned().ok_or_else(|| bad("the vanilla rumble row is missing"))?;
    r.set("Name", Nd::Str(WEAK_CALL.to_string()));
    r.set("Gain", Nd::F32(WEAK_GAIN));
    let to: usize = rows.iter().position(|x| name(x).as_str() >= WEAK_CALL).unwrap_or(rows.len());
    if rows.get(to).is_some_and(|x| name(x) == WEAK_CALL) {
        return Err(bad("the weak rumble row is already there"));
    }
    rows.insert(to, r);
    y.write()
}

pub fn lights(raw: &[u8]) -> Res<Vec<u8>> {
    let mut l: Link = Link::parse(raw)?;
    let u: usize = l.user(USER).ok_or_else(|| bad("the gem has no effect user"))?;
    if l.users[u].head[5..8] != [1, 2, 2] || l.users[u].triggers.len() != SLOT + 2 * (ACTION + TRIGGER) {
        return Err(bad("the gem's effect triggers are not the known ones"));
    }
    let old: Vec<u8> = l.users[u].triggers.clone();
    let mut actions: Vec<(String, Vec<u8>)> = Vec::new();
    for i in 0..2 {
        let a: &[u8] = &old[SLOT + ACTION * i..SLOT + ACTION * (i + 1)];
        actions.push((l.name(at(a, 0)?).ok_or_else(|| bad("an action has no name"))?.to_string(), a.to_vec()));
    }
    let mut triggers: Vec<u8> = old[SLOT + 2 * ACTION..].to_vec();
    for (n, (name, from, set, level)) in LIGHTS.into_iter().enumerate() {
        let c: usize = l.find_key(u, from).ok_or_else(|| bad("a light to copy is missing"))?;
        let host: Param = l.param_at(l.users[u].calls[c].param_pos()).cloned().ok_or_else(|| bad("a light has no values"))?;
        let key: String = format!("Ootrr_{name}");
        let named: Vec<u32> = host.pairs().into_iter().filter(|x| [FAR_SET, NEAR_SET].iter().any(|s| l.text(x.1) == Some(*s))).map(|x| x.0).collect();
        if !named.contains(&RUNTIME_NAME) {
            return Err(bad("a light does not name its effect"));
        }
        let mut p: Param = host;
        for k in named {
            p = p.with(k, TEXT << 24 | small(l.add_name(set)?)?)?;
        }
        p = p.with(ASSET_NAME, TEXT << 24 | small(l.add_name(&key)?)?)?;
        for k in RGB {
            p = p.with(k, l.nearest_f32(level, 0.0, 2.0).ok_or_else(|| bad("no stored value for a light"))?)?;
        }
        let call: usize = l.add_call(u, &key, p)?;
        let mut t: Vec<u8> = old[SLOT + 2 * ACTION..SLOT + 2 * ACTION + TRIGGER].to_vec();
        put(&mut t, 0, hash(&format!("ootrr trigger {name}")))?;
        put(&mut t, 8, small(call * std::mem::size_of::<Call>())?)?;
        triggers.extend(t);
        let mut a: Vec<u8> = vec![0; ACTION];
        put(&mut a, 0, small(l.add_name(name)?)?)?;
        put(&mut a, 8, small(n + 2)?)?;
        put(&mut a, 12, small(n + 2)?)?;
        actions.push((name.to_string(), a));
    }
    actions.sort();
    let mut all: Vec<u8> = old[..SLOT].to_vec();
    put(&mut all, 8, small(actions.len() - 1)? << 16)?;
    let user: &mut User = &mut l.users[u];
    user.head[6] = small(actions.len())?;
    user.head[7] = user.head[6];
    all.extend(actions.into_iter().flat_map(|a| a.1));
    all.extend(triggers);
    user.triggers = all;
    l.write()
}

pub fn sources() -> Vec<String> {
    let mut out: Vec<String> = [AS_FILE, ANIM_FILE, LINK_FILE, RUMBLE_FILE, EFFECTS].iter().map(|s| s.to_string()).collect();
    out.push(bundle_file(USER));
    out
}

pub fn stage(rf: &mut Rf, outs: &mut Vec<Ot>, work: &P) -> Res<()> {
    late(rf, outs, work, AS_FILE, sequence)?;
    late(rf, outs, work, ANIM_FILE, anim_file)?;
    late(rf, outs, work, LINK_FILE, lights)?;
    late(rf, outs, work, RUMBLE_FILE, rumble)?;
    late(rf, outs, work, EFFECTS, effects)?;
    let z: Vec<u8> = rf.read(&bundle_file(USER))?;
    let light: Vec<u8> = rf.zs.decompress(&z)?;
    for b in &BUNDLES {
        let path: String = bundle_file(b.user);
        if rf.has(&path)? {
            return Err(bad(&format!("the game already has {path}")));
        }
        let new: Vec<u8> = bundle(&light, b)?;
        outs.push(Ot { path, old: 0, new: new.len(), z: zs::compress_raw(&new, dict_id(&z))? });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf as PB;

    fn clips(a: &Asb, command: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut todo: Vec<usize> = vec![a.root(command).unwrap()];
        while let Some(n) = todo.pop() {
            if a.nodes[n].head[0] == 0x0b {
                out.push(a.clip(n).unwrap().to_string());
            }
            todo.extend(a.nodes[n].kids().unwrap().into_iter().rev());
        }
        out
    }

    #[test]
    fn agony_stone_vanilla_commands_play_the_same_clips_as_before() {
        let Some(mut rf) = game() else {
            return;
        };
        let raw: Vec<u8> = rf.read_zs(AS_FILE).unwrap();
        let old: Asb = Asb::parse(&raw).unwrap();
        let new: Asb = Asb::parse(&sequence(&raw).unwrap()).unwrap();
        let names: Vec<&str> = old.commands.iter().map(|c| old.text(u32_at(c, 0).unwrap() as usize).unwrap()).collect();
        assert_eq!(names, ["Off", "OffFade", "OnFar", "OnNear"]);
        for name in names {
            let was: Vec<String> = clips(&old, name);
            println!("AGONY CLIPS {name}: {was:?}");
            assert!(was.len() > 1, "{name} plays {was:?}");
            assert_eq!(clips(&new, name), was, "{name}");
            assert_eq!(new.commands[new.command(name).unwrap()], old.commands[old.command(name).unwrap()], "{name}");
        }
        assert_eq!(clips(&new, DIM), [ON_DIM, COLOR_SILVER]);
        assert_eq!(clips(&new, FAR_SILVER), [BLINK_SILVER, COLOR_SILVER]);
        assert_eq!(clips(&new, NEAR_SILVER), ["On_BlinkQuick", COLOR_SILVER]);
        assert_eq!(clips(&new, FAR_GOLD), [BLINK_SILVER, COLOR_GOLD]);
        assert_eq!(clips(&new, NEAR_GOLD), ["On_BlinkQuick", COLOR_GOLD]);
    }

    fn game() -> Option<Rf> {
        let r: PB = ootrr_game::test_romfs::path();
        if r.join("Pack").join("ZsDic.pack.zs").is_file() {
            return Some(Rf::open(&r).unwrap());
        }
        eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", r.display());
        None
    }

    #[test]
    fn agony_stone_asb_round_trips_and_gains_five_commands() {
        let Some(mut rf) = game() else {
            return;
        };
        let raw: Vec<u8> = rf.read_zs(AS_FILE).unwrap();
        let old: Asb = Asb::parse(&raw).unwrap();
        assert_eq!(old.write().unwrap(), raw);
        let new: Vec<u8> = sequence(&raw).unwrap();
        let a: Asb = Asb::parse(&new).unwrap();
        assert_eq!(a.write().unwrap(), new);
        assert_eq!((a.commands.len(), a.nodes.len()), (9, 51));
        let names: Vec<&str> = a.commands.iter().map(|c| a.text(u32_at(c, 0).unwrap() as usize).unwrap()).collect();
        assert_eq!(names, [FAR_GOLD, FAR_SILVER, NEAR_GOLD, NEAR_SILVER, "Off", "OffFade", "OnFar", "OnNear", DIM]);
        let events: usize = a.nodes.len() - 2;
        assert!(a.nodes[events..].iter().all(|n| n.head[0] == 0x0a));
        assert_eq!(a.nodes[events..], old.nodes[34..]);
        for (name, clips, event) in [
            (DIM, [ON_DIM, COLOR_SILVER], None),
            (FAR_SILVER, [BLINK_SILVER, COLOR_SILVER], Some(events)),
            (NEAR_SILVER, ["On_BlinkQuick", COLOR_SILVER], Some(events + 1)),
            (FAR_GOLD, [BLINK_SILVER, COLOR_GOLD], Some(events)),
            (NEAR_GOLD, ["On_BlinkQuick", COLOR_GOLD], Some(events + 1)),
        ] {
            let kids: Vec<usize> = a.nodes[a.root(name).unwrap()].kids().unwrap();
            assert_eq!(kids.iter().map(|k| a.clip(*k).unwrap()).collect::<Vec<&str>>(), clips);
            assert_eq!(a.nodes[kids[0]].kids().unwrap(), event.into_iter().collect::<Vec<usize>>());
        }
        for name in ["Off", "OffFade", "OnFar", "OnNear"] {
            assert_eq!(a.root(name).unwrap(), old.root(name).unwrap());
        }
        assert_eq!(a.nodes[2..34], old.nodes[2..34]);
        assert_eq!((a.nodes[0].kids().unwrap(), a.nodes[1].kids().unwrap()), (vec![events], vec![events + 1]));
    }

    #[test]
    fn agony_stone_anim_file_keeps_the_games_own_and_adds_four() {
        let Some(mut rf) = game() else {
            return;
        };
        let raw: Vec<u8> = rf.read_zs(ANIM_FILE).unwrap();
        let old: Vec<(String, usize)> = anims(&raw).unwrap();
        let names: Vec<&str> = old.iter().map(|x| x.0.as_str()).collect();
        let d: usize = u32_at(&raw, DICT_PTR).unwrap() as usize + 8;
        for (i, (n, kids)) in tree(&names).into_iter().enumerate() {
            let o: usize = d + 16 * i;
            let (l, r): (usize, usize) = (half(&raw, o + 4).unwrap(), u32_at(&raw, o + 4).unwrap() as usize >> 16);
            assert_eq!((n as u32, kids), (u32_at(&raw, o).unwrap(), [l, r]), "dictionary entry {i}");
        }
        let new: Vec<u8> = anim_file(&raw).unwrap();
        let now: Vec<(String, usize)> = anims(&new).unwrap();
        assert_eq!(now.iter().skip(7).map(|x| x.0.as_str()).collect::<Vec<&str>>(), [COLOR_SILVER, COLOR_GOLD, ON_DIM, BLINK_SILVER]);
        let keep: BS<usize> = [RLT_PTR, SIZE_AT, ARRAY_PTR, DICT_PTR, COUNT_AT].into_iter().flat_map(|o| o..o + 4).collect();
        assert!((0..u32_at(&raw, RLT_PTR).unwrap() as usize).all(|o| keep.contains(&o) || raw[o] == new[o]));
        for (a, b) in old.iter().zip(&now) {
            assert_eq!(raw[a.1..a.1 + FMAA], new[b.1..b.1 + FMAA]);
        }
        let ptrs: BS<usize> = pointers(&new).unwrap();
        assert!(pointers(&raw).unwrap().is_subset(&ptrs));
        assert!(ptrs.iter().all(|p| u32_at(&new, *p).unwrap() < u32_at(&new, RLT_PTR).unwrap() && u32_at(&new, p + 4).unwrap() == 0));
        assert_eq!(u32_at(&new, SIZE_AT).unwrap() as usize, new.len());
        let t: Vec<(i32, [usize; 2])> = tree(&now.iter().map(|x| x.0.as_str()).collect::<Vec<&str>>());
        for (i, x) in now.iter().enumerate() {
            let (mut p, mut n): (usize, usize) = (0, t[0].1[0]);
            while t[n].0 > t[p].0 {
                p = n;
                n = t[n].1[bit(x.0.as_bytes(), t[n].0)];
            }
            assert_eq!(n, i + 1, "{}", x.0);
        }
    }

    #[test]
    fn agony_stone_colour_animations_paint_every_stone_colour() {
        let Some(mut rf) = game() else {
            return;
        };
        let new: Vec<u8> = anim_file(&rf.read_zs(ANIM_FILE).unwrap()).unwrap();
        let model: Vec<u8> = rf.read_zs("Model/Item_AgonyStone.Item_AgonyStone.bfres.zs").unwrap();
        for (id, _) in STONE {
            assert!(model.windows(8).any(|w| w == id.to_le_bytes()));
        }
        for (name, rgb) in [(COLOR_SILVER, SILVER_RGB), (COLOR_GOLD, GOLD_RGB)] {
            let head: usize = anims(&new).unwrap().into_iter().find(|x| x.0 == name).unwrap().1;
            let d: usize = at(&new, head + DATA_PTR).unwrap();
            let (params, consts): (usize, usize) = (at(&new, d + 0x10).unwrap(), at(&new, d + CONSTS_PTR).unwrap());
            assert_eq!((at(&new, d + PARAM_COUNT).unwrap() >> 16, at(&new, d + CONST_COUNT).unwrap() >> 16, at(&new, head + HEAD_CONSTS).unwrap() >> 16), (4, 16, 16));
            let seen: [f32; 3] = [0, 1, 2].map(|i| stone(rgb)[0][i] * GLOW_TEXTURE[i]);
            assert!(if name == COLOR_SILVER { seen[2] > seen[0] && seen[0] > 0.7 * seen[2] } else { seen[0] > seen[1] && seen[1] > 3.0 * seen[2] });
            for (i, (id, _)) in STONE.into_iter().enumerate() {
                assert_eq!(new[params + PARAM * i..params + PARAM * i + 8], id.to_le_bytes());
                assert_eq!(at(&new, params + PARAM * i + 12).unwrap() >> 16, 4 * i);
                for (k, c) in stone(rgb)[i].into_iter().enumerate() {
                    let o: usize = consts + 8 * (4 * i + k);
                    assert_eq!((at(&new, o).unwrap(), u32_at(&new, o + 4).unwrap()), (4 * k, c.to_bits()));
                }
            }
        }
    }

    #[test]
    fn agony_stone_light_copies_change_only_colour_name_and_pulse() {
        let Some(mut rf) = game() else {
            return;
        };
        let raw: Vec<u8> = rf.read_zs(&bundle_file(USER)).unwrap();
        for b in &BUNDLES {
            let new: Vec<u8> = bundle(&raw, b).unwrap();
            assert_eq!(new.len(), raw.len());
            let places = |b: &[u8], n: &str| -> Vec<usize> { b.windows(n.len()).enumerate().filter(|(_, w)| *w == n.as_bytes()).map(|(i, _)| i).collect() };
            for (old, now) in [(USER, b.user), (FAR_SET, b.sets[0]), (NEAR_SET, b.sets[1])] {
                assert_eq!(places(&new, now), places(&raw, old));
            }
            assert!(b.sets.is_sorted());
            for old in [USER, FAR_SET, NEAR_SET] {
                assert!(!new.windows(old.len()).any(|w| w == old.as_bytes()), "{old}");
            }
            let touched: usize = raw.iter().zip(&new).filter(|x| x.0 != x.1).count();
            assert!(touched < 340, "{touched}");
            assert!(if b.rgb == GOLD_LIGHT { b.rgb.is_sorted_by(|x, y| x > y) } else { b.rgb[2] > b.rgb[0] });
            let lit: [u32; 3] = b.rgb.map(|v| (v * b.glow).to_bits());
            let word = |o: usize| -> u32 { u32_at(&new, o).unwrap() };
            for s in &SHADERS {
                assert!(s.red.iter().all(|o| word(*o) == lit[0]) && word(s.minus_red) == lit[0] | 1 << 31);
                for (k, (o, _, head)) in s.ramp.iter().enumerate() {
                    let v: u32 = lit[k + 1];
                    assert_eq!([word(*o), word(o + 4), word(o + 8), word(o + 12)], [*head, v, MOV_TAIL[0], MOV_TAIL[1]]);
                    let host: [u32; 2] = [s.late[k] - 4, s.late[k] + 4].map(word);
                    assert_eq!((word(s.late[k]), host[0] | 0x8000, host[1]), (v, *head, MOV_TAIL[0]));
                }
            }
            for i in 0..2 {
                let wave: [u32; 3] = [WAVE_AT[i], PHASE_AT[i], SINE_AT[i]].map(|o| u32_at(&new, o).unwrap());
                assert_eq!(wave, if b.steady { [WAVE[1], 0, 0] } else { [WAVE[0], PHASE, SINE[0]] });
            }
        }
        let info: By = By::parse(&effects(&rf.read_zs(EFFECTS).unwrap()).unwrap()).unwrap();
        for b in &BUNDLES {
            assert_eq!(info.root.get("BinaryDict").unwrap().get(b.user).and_then(Nd::as_str), Some(b.user));
            for list in ["EsetbList", "StaticEsetb"] {
                assert_eq!(info.root.get(list).and_then(Nd::as_arr).unwrap().iter().filter(|s| s.as_str() == Some(b.user)).count(), 1);
            }
            assert_eq!(size_peer(&bundle_file(b.user)), Some(bundle_file(USER)));
        }
        assert_eq!(size_peer(&bundle_file(USER)), None);
    }

    #[test]
    fn agony_stone_lights_and_rumble_gain_their_rows() {
        let Some(mut rf) = game() else {
            return;
        };
        let l: Link = Link::parse(&lights(&rf.read_zs(LINK_FILE).unwrap()).unwrap()).unwrap();
        let u: usize = l.user(USER).unwrap();
        let t: &[u8] = &l.users[u].triggers;
        assert_eq!(t.len(), SLOT + 7 * (ACTION + TRIGGER));
        let mut seen: Vec<(String, String)> = Vec::new();
        for i in 0..7 {
            let a: usize = SLOT + ACTION * i;
            let g: usize = SLOT + 7 * ACTION + TRIGGER * at(t, a + 8).unwrap();
            seen.push((l.name(at(t, a).unwrap()).unwrap().to_string(), l.key(u, at(t, g + 8).unwrap() / 48).unwrap().to_string()));
        }
        assert_eq!(seen.iter().map(|s| s.1.as_str()).collect::<Vec<&str>>(), ["Ootrr_FarGold", "Ootrr_FarSilver", "Ootrr_NearGold", "Ootrr_NearSilver", "ON_far", "ON_near", "Ootrr_RoomDim"]);
        for (name, from, set, level) in LIGHTS {
            let side: usize = usize::from(from == "ON_near");
            assert!(BUNDLES.iter().any(|b| b.sets[side] == set), "{name} pulses at the pace of the other ring");
            let c: usize = l.find_key(u, &format!("Ootrr_{name}")).unwrap();
            let p: &Param = l.param_at(l.users[u].calls[c].param_pos()).unwrap();
            assert_eq!(l.text(p.get(RUNTIME_NAME).unwrap()), Some(set));
            for k in RGB {
                let got: f32 = f32::from_bits(l.direct(p.get(k).unwrap() as usize).unwrap());
                assert!((got - level).abs() < 0.03, "{name} {got} {level}");
            }
        }
        let old: Link = Link::parse(&rf.read_zs(LINK_FILE).unwrap()).unwrap();
        let v: usize = old.user(USER).unwrap();
        for key in ["ON_far", "ON_near"] {
            let (a, b): (usize, usize) = (old.find_key(v, key).unwrap(), l.find_key(u, key).unwrap());
            assert_eq!(old.param_at(old.users[v].calls[a].param_pos()).unwrap().pairs(), l.param_at(l.users[u].calls[b].param_pos()).unwrap().pairs());
        }
        let y: By = By::parse(&rumble(&rf.read_zs(RUMBLE_FILE).unwrap()).unwrap()).unwrap();
        let names: Vec<&str> = y.root.as_arr().unwrap().iter().map(|r| r.get("Name").and_then(Nd::as_str).unwrap()).collect();
        assert_eq!(names.len(), 123);
        assert!(names.is_sorted() && names.contains(&WEAK_CALL));
    }
}
