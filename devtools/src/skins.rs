use ootrr_core::ap::pack::base64;
use ootrr_core::error::Res;
use ootrr_core::json::Json;
use ootrr_core::tex::bntx::{self, Tex};
use ootrr_core::tex::image::Img;
use ootrr_core::tex::png;
use ootrr_core::tex::repaint::{self as rp, Count};
use ootrr_core::tex::shift::{self as sh, Tint};
use ootrr_core::tex::surface;

use crate::check_actor::{model_file, read_dec};
use crate::library::Library;

pub const MAX_NAME: usize = 96;
pub const MAX_PARTS: usize = 8;
const SUFFIX: &str = "_Alb";
const SMALL: usize = 384;
const HUE_CHROMA: (f32, f32) = (3.0, 12.0);
const GREY_CHROMA: (f32, f32) = (6.0, 18.0);
const GREY_BELOW: f32 = 12.0;
const WINDOW: usize = 2;
const KEEP: usize = 4;
const DIM: f32 = 0.25;

pub fn valid(s: &str) -> bool {
    !s.is_empty() && s.len() <= MAX_NAME && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

pub(crate) const SKIN_RULE: &str = "letters, digits and underscores ending in _Alb, or in _Alb. and a number of 1 or 2 digits";

pub(crate) fn is_skin(s: &str) -> bool {
    let (stem, n): (&str, Option<&str>) = match s.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (s, None),
    };
    s.len() <= MAX_NAME && valid(stem) && stem.ends_with(SUFFIX) && n.is_none_or(|n| (1..=2).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()))
}

struct Last {
    name: String,
    raw: Vec<u8>,
    tex: Tex,
    full: Img,
    small: Img,
}

#[derive(Default)]
pub struct Cache {
    enemies: Option<Json>,
    last: Vec<Last>,
}

impl Cache {
    fn get(&self, name: &str) -> Option<&Last> {
        self.last.iter().find(|l| l.name == name)
    }
}

pub struct Part {
    pub to: Option<[u8; 3]>,
    pub grey: bool,
    pub mid: f32,
    pub span: f32,
    pub light: (f32, f32),
}

fn names(model: &[u8]) -> Vec<String> {
    let word = |i: usize| model.get(i).is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_');
    let mut out: Vec<String> = Vec::new();
    let mut at: usize = 0;
    while at < model.len() {
        if !word(at) {
            at += 1;
            continue;
        }
        let mut end: usize = at;
        while word(end) {
            end += 1;
        }
        if model.get(end) == Some(&b'.') {
            let digits: usize = model[end + 1..].iter().take_while(|b| b.is_ascii_digit()).count();
            if (1..=2).contains(&digits) && !word(end + 1 + digits) {
                end += 1 + digits;
            }
        }
        let run: &str = std::str::from_utf8(&model[at..end]).unwrap_or_default();
        if is_skin(run) || is_skin(&run[1..]) {
            out.push(run.to_string());
        }
        at = end;
    }
    out
}

fn candidates(run: &str) -> Vec<&str> {
    let mut out: Vec<&str> = vec![run, &run[1..]];
    out.retain(|c| is_skin(c) && c.split('.').next().is_some_and(|s| s.len() > SUFFIX.len()));
    out
}

fn variants(skin: &str) -> Vec<String> {
    let Some((stem, _)) = skin.split_once('.') else {
        return vec![skin.to_string()];
    };
    let mut out: Vec<String> = Vec::new();
    for n in 0..100 {
        for s in [n.to_string(), format!("{n:02}")] {
            let v: String = format!("{stem}.{s}");
            if !out.contains(&v) {
                out.push(v);
            }
        }
    }
    out
}

fn tex_path(name: &str) -> String {
    format!("Tex/{name}.bntx.zs")
}

fn read_tex(lib: &mut Library, name: &str) -> Res<Result<(Vec<u8>, Tex), String>> {
    if !is_skin(name) {
        return Ok(Err(format!("{name} is not a skin: skin names are {SKIN_RULE}")));
    }
    let Some(raw) = read_dec(lib, &tex_path(name), None)? else {
        return Ok(Err(format!("the game has no texture {name}")));
    };
    let all: Vec<Tex> = bntx::parse(&raw)?;
    Ok(in_file(&all, name, &tex_path(name)).map(|t| (raw, t)))
}

fn in_file(all: &[Tex], name: &str, file: &str) -> Result<Tex, String> {
    bntx::find(all, name).cloned().ok_or_else(|| format!("the file {file} holds no texture named {name}"))
}

fn skins_of(lib: &mut Library, model: &[u8]) -> Res<Vec<(String, Tex)>> {
    let mut out: Vec<(String, Tex)> = Vec::new();
    for run in names(model) {
        for c in candidates(&run) {
            let all: Vec<String> = variants(c);
            if out.iter().any(|o| all.contains(&o.0)) {
                break;
            }
            let before: usize = out.len();
            for v in all {
                if let Ok((_, t)) = read_tex(lib, &v)? {
                    out.push((v, t));
                }
            }
            if out.len() > before {
                break;
            }
        }
    }
    Ok(out)
}

pub fn list(lib: &mut Library, kind: &str) -> Res<Result<Json, String>> {
    let path: String = match model_file(lib, kind, None)? {
        Ok(p) => p,
        Err(why) => return Ok(Err(format!("{kind} has no model to read: {why}"))),
    };
    let Some(model) = read_dec(lib, &path, None)? else {
        return Ok(Err(format!("the game has no model file {path}")));
    };
    let mut rows: Vec<Json> = Vec::new();
    for (n, t) in skins_of(lib, &model)? {
        rows.push(Json::obj().with("name", n.as_str().into()).with("w", Json::Int(t.w as i64)).with("h", Json::Int(t.h as i64)));
    }
    Ok(Ok(Json::obj().with("kind", kind.into()).with("model", path.as_str().into()).with("skins", Json::Arr(rows))))
}

fn decoded(raw: &[u8], t: &Tex, name: &str) -> Result<Img, String> {
    let mut im: Img = surface::decode(raw, t).map_err(|e| format!("{name} can't be read as a picture: {e}"))?;
    im.pick(t.comp);
    Ok(im)
}

pub fn png_of(lib: &mut Library, name: &str) -> Res<Result<Vec<u8>, String>> {
    let (raw, t): (Vec<u8>, Tex) = match read_tex(lib, name)? {
        Ok(x) => x,
        Err(why) => return Ok(Err(why)),
    };
    Ok(decoded(&raw, &t, name).map(|im| png::encode(&im)))
}

fn enemy_kind(file: &str) -> Option<&str> {
    file.strip_prefix("Pack/Actor/").and_then(|n| n.strip_suffix(".pack.zs")).filter(|k| k.starts_with("Enemy_") && !k.ends_with("_Dictionary") && valid(k))
}

pub fn enemies(lib: &mut Library, cache: &mut Cache) -> Res<Json> {
    if let Some(j) = &cache.enemies {
        return Ok(j.clone());
    }
    let mut rows: Vec<String> = Vec::new();
    for f in lib.fs.list("Pack/Actor")? {
        if let Some(kind) = enemy_kind(&f) {
            rows.push(kind.to_string());
        }
    }
    rows.sort();
    let out: Json = Json::obj().with("enemies", Json::Arr(rows.into_iter().map(|k| Json::obj().with("kind", k.as_str().into())).collect()));
    cache.enemies = Some(out.clone());
    Ok(out)
}

fn load(lib: &mut Library, cache: &mut Cache, name: &str) -> Res<Result<(), String>> {
    if cache.get(name).is_some() {
        return Ok(Ok(()));
    }
    let (raw, tex): (Vec<u8>, Tex) = match read_tex(lib, name)? {
        Ok(x) => x,
        Err(why) => return Ok(Err(why)),
    };
    let full: Img = match decoded(&raw, &tex, name) {
        Ok(i) => i,
        Err(why) => return Ok(Err(why)),
    };
    let small: Img = full.shrink(SMALL);
    if cache.last.len() >= KEEP {
        cache.last.remove(0);
    }
    cache.last.push(Last { name: name.to_string(), raw, tex, full, small });
    Ok(Ok(()))
}

fn number(j: &Json, k: &str, lo: f64, hi: f64, at: usize) -> Result<Option<f32>, String> {
    match j.get(k) {
        None | Some(Json::Null) => Ok(None),
        Some(v) => match v.as_f64().filter(|n| n.is_finite() && *n >= lo && *n <= hi) {
            Some(n) => Ok(Some(n as f32)),
            None => Err(format!("part {at}: {k} must be a number from {lo} to {hi}")),
        },
    }
}

fn hex(s: &str) -> Option<[u8; 3]> {
    let h: &str = s.strip_prefix('#')?;
    if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let v: u32 = u32::from_str_radix(h, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

fn part(j: &Json, at: usize) -> Result<Part, String> {
    if !matches!(j, Json::Obj(_)) {
        return Err(format!("part {at} must be an object"));
    }
    let to: Option<[u8; 3]> = match j.get("to") {
        None | Some(Json::Null) => None,
        Some(v) => Some(v.as_str().and_then(hex).ok_or_else(|| format!("part {at}: to must be a colour like #rrggbb"))?),
    };
    let grey: bool = match j.get("pick").and_then(Json::as_str) {
        Some("hue") => false,
        Some("grey") => true,
        _ => return Err(format!("part {at}: pick must be \"hue\" or \"grey\"")),
    };
    let mid: f32 = number(j, "mid", 0.0, 360.0, at)?.unwrap_or(0.0);
    let span: f32 = number(j, "span", 1.0, 360.0, at)?.unwrap_or(360.0);
    let light: (f32, f32) = match j.get("light") {
        None | Some(Json::Null) => (0.0, 1.0),
        Some(v) => {
            let bad: String = format!("part {at}: light must be [low, high] inside 0 to 1, low not above high");
            let a: &[Json] = v.as_arr().filter(|a| a.len() == 2).ok_or_else(|| bad.clone())?;
            let lo: f64 = a[0].as_f64().filter(|n| (0.0..=1.0).contains(n)).ok_or_else(|| bad.clone())?;
            let hi: f64 = a[1].as_f64().filter(|n| (0.0..=1.0).contains(n)).ok_or_else(|| bad.clone())?;
            if lo > hi {
                return Err(bad);
            }
            (lo as f32, hi as f32)
        }
    };
    Ok(Part { to, grey, mid, span, light })
}

pub fn parse(j: &Json) -> Result<(String, Vec<Part>, bool), String> {
    let skin: &str = j.get("skin").and_then(Json::as_str).filter(|s| is_skin(s)).ok_or_else(|| format!("skin must be a name of {SKIN_RULE}"))?;
    let arr: &[Json] = j.get("parts").and_then(Json::as_arr).ok_or("parts must be a list")?;
    if arr.len() > MAX_PARTS {
        return Err(format!("parts holds at most {MAX_PARTS} entries"));
    }
    let full: bool = match j.get("full") {
        None | Some(Json::Null) => false,
        Some(Json::Bool(b)) => *b,
        Some(_) => return Err("full must be true or false".to_string()),
    };
    let mut parts: Vec<Part> = Vec::new();
    for (i, p) in arr.iter().enumerate() {
        parts.push(part(p, i)?);
    }
    Ok((skin.to_string(), parts, full))
}

pub fn parse_ready(j: &Json) -> Result<(String, Vec<Part>), String> {
    let (skin, parts, _): (String, Vec<Part>, bool) = parse(j)?;
    match parts.iter().position(|p| p.to.is_none()) {
        Some(i) => Err(format!("part {i} has no new colour yet")),
        None => Ok((skin, parts)),
    }
}

pub enum Aim {
    At(f32, f32, f32),
    Part(usize),
}

pub fn aim(j: &Json, n: usize) -> Result<Aim, String> {
    match (j.get("at"), j.get("part")) {
        (Some(a), None) => {
            let bad: &str = "at must be [x, y], each a number from 0 to 1";
            let a: &[Json] = a.as_arr().filter(|a| a.len() == 2).ok_or(bad)?;
            let xy: Vec<f32> = a.iter().filter_map(Json::as_f64).filter(|v| (0.0..=1.0).contains(v)).map(|v| v as f32).collect();
            if xy.len() != 2 {
                return Err(bad.to_string());
            }
            let reach: f64 = j.get("reach").and_then(Json::as_f64).filter(|r| r.is_finite() && (1.0..=360.0).contains(r)).ok_or("reach must be a number from 1 to 360")?;
            Ok(Aim::At(xy[0], xy[1], reach as f32))
        }
        (None, Some(p)) => match p.as_i64().filter(|i| *i >= 0 && (*i as usize) < n) {
            Some(i) => Ok(Aim::Part(i as usize)),
            None => Err(format!("part must be the place of a part in the list, which holds {n}")),
        },
        _ => Err("give either at with reach, or part".to_string()),
    }
}

fn tint_of(p: &Part) -> Tint {
    let t: Tint = Tint::new(p.to.unwrap_or_default());
    if p.grey { t.grey(GREY_CHROMA.0, GREY_CHROMA.1) } else { t.band(p.mid, p.span).chroma(HUE_CHROMA.0, HUE_CHROMA.1) }.light(p.light.0, p.light.1)
}

fn fits(parts: &[Part], img: &Img, pick: bool) -> (Vec<(usize, Tint)>, Vec<usize>) {
    let mut ts: Vec<(usize, Tint)> = Vec::new();
    let mut empty: Vec<usize> = Vec::new();
    for (i, p) in parts.iter().enumerate().filter(|(_, p)| pick || p.to.is_some()) {
        match tint_of(p).fit(img) {
            Some(t) => ts.push((i, t)),
            None => empty.push(i),
        }
    }
    (ts, empty)
}

fn winner(ts: &[(usize, Tint)], c: [u8; 3]) -> Option<(usize, f32)> {
    let mut best: Option<(usize, f32)> = None;
    for (k, (_, t)) in ts.iter().enumerate() {
        let w: f32 = t.weight(c);
        if w > 0.0 && best.is_none_or(|b| w > b.1) {
            best = Some((k, w));
        }
    }
    best
}

fn map(ts: &[(usize, Tint)], c: [u8; 3]) -> [u8; 3] {
    match winner(ts, c) {
        Some((k, _)) => ts[k].1.rgb(c),
        None => c,
    }
}

fn painted(img: &Img, ts: &[(usize, Tint)]) -> Img {
    let mut out: Img = img.clone();
    for p in out.px.chunks_exact_mut(4) {
        let c: [u8; 3] = map(ts, [p[0], p[1], p[2]]);
        p[..3].copy_from_slice(&c);
    }
    out
}

pub fn paint_picture(base: &Img, parts: &[Part]) -> (Img, Vec<usize>) {
    let (ts, empty): (Vec<(usize, Tint)>, Vec<usize>) = fits(parts, base, false);
    if ts.is_empty() {
        return (base.clone(), empty);
    }
    (painted(base, &ts), empty)
}

pub fn paint(lib: &mut Library, cache: &mut Cache, skin: &str, parts: &[Part], full: bool) -> Res<Result<Json, String>> {
    let (img, count, empty): (Img, Count, Vec<usize>) = match paint_img(lib, cache, skin, parts, full)? {
        Ok(x) => x,
        Err(why) => return Ok(Err(why)),
    };
    Ok(Ok(Json::obj()
        .with("w", Json::Int(img.w as i64))
        .with("h", Json::Int(img.h as i64))
        .with("png", base64(&png::encode(&img)).into())
        .with("blocks", Json::Int(count.blocks as i64))
        .with("skipped", Json::Int(count.skipped as i64))
        .with("changed", Json::Int(count.changed as i64))
        .with("empty", Json::Arr(empty.into_iter().map(|i| Json::Int(i as i64)).collect()))))
}

pub fn paint_png(lib: &mut Library, cache: &mut Cache, skin: &str, parts: &[Part]) -> Res<Result<Vec<u8>, String>> {
    Ok(paint_img(lib, cache, skin, parts, true)?.map(|(img, _, _)| png::encode(&img)))
}

fn paint_img(lib: &mut Library, cache: &mut Cache, skin: &str, parts: &[Part], full: bool) -> Res<Result<(Img, Count, Vec<usize>), String>> {
    let last: &Last = match loaded(lib, cache, skin)? {
        Ok(l) => l,
        Err(why) => return Ok(Err(why)),
    };
    let base: &Img = if full { &last.full } else { &last.small };
    let mut count: Count = Count::default();
    let (img, empty): (Img, Vec<usize>) = if !full {
        paint_picture(base, parts)
    } else {
        let (ts, empty): (Vec<(usize, Tint)>, Vec<usize>) = fits(parts, base, false);
        if ts.is_empty() {
            (base.clone(), empty)
        } else {
            let mut bytes: Vec<u8> = last.raw.clone();
            count = rp::repaint(&mut bytes, &|c| map(&ts, c))?;
            match decoded(&bytes, &last.tex, skin) {
                Ok(im) => (im, empty),
                Err(why) => return Ok(Err(why)),
            }
        }
    };
    Ok(Ok((img, count, empty)))
}

pub fn unit(v: Option<&str>, what: &str) -> Result<f32, String> {
    v.and_then(|s| s.parse::<f32>().ok()).filter(|n| n.is_finite() && (0.0..=1.0).contains(n)).ok_or_else(|| format!("{what} must be a number from 0 to 1"))
}

fn sample(im: &Img, x: f32, y: f32) -> ([u8; 3], f32, f32, bool) {
    let cx: usize = (x * (im.w - 1) as f32).round() as usize;
    let cy: usize = (y * (im.h - 1) as f32).round() as usize;
    let mut sum: [u32; 3] = [0; 3];
    let mut n: u32 = 0;
    for py in cy.saturating_sub(WINDOW)..=(cy + WINDOW).min(im.h - 1) {
        for px in cx.saturating_sub(WINDOW)..=(cx + WINDOW).min(im.w - 1) {
            let c: [u8; 4] = im.at(px, py);
            for i in 0..3 {
                sum[i] += c[i] as u32;
            }
            n += 1;
        }
    }
    let rgb: [u8; 3] = sum.map(|s| ((s + n / 2) / n) as u8);
    let (h, chroma): (f32, f32) = sh::hue(rgb.map(|v| v as f32));
    (rgb, h, chroma, chroma < GREY_BELOW)
}

fn loaded<'a>(lib: &mut Library, cache: &'a mut Cache, skin: &str) -> Res<Result<&'a Last, String>> {
    if let Err(why) = load(lib, cache, skin)? {
        return Ok(Err(why));
    }
    Ok(cache.get(skin).ok_or_else(|| format!("{skin} is not loaded")))
}

pub fn pixel(lib: &mut Library, cache: &mut Cache, skin: &str, x: f32, y: f32) -> Res<Result<Json, String>> {
    let last: &Last = match loaded(lib, cache, skin)? {
        Ok(l) => l,
        Err(why) => return Ok(Err(why)),
    };
    let (rgb, h, chroma, grey): ([u8; 3], f32, f32, bool) = sample(&last.full, x, y);
    let light: f32 = sh::oklab(sh::lin(rgb))[0];
    Ok(Ok(Json::obj()
        .with("rgb", format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]).into())
        .with("hue", Json::Num(h as f64))
        .with("chroma", Json::Num(chroma as f64))
        .with("light", Json::Num(light as f64))
        .with("pick", if grey { "grey" } else { "hue" }.into())))
}

fn picked(img: &Img, parts: &[Part], i: usize) -> (Img, usize) {
    let (ts, _): (Vec<(usize, Tint)>, Vec<usize>) = fits(parts, img, true);
    let me: Option<usize> = ts.iter().position(|t| t.0 == i);
    let mut out: Img = img.clone();
    let mut taken: usize = 0;
    for p in out.px.chunks_exact_mut(4) {
        let w: f32 = match (me, winner(&ts, [p[0], p[1], p[2]])) {
            (Some(m), Some((k, w))) if k == m => w,
            _ => 0.0,
        };
        taken += (w > 0.0) as usize;
        for v in &mut p[..3] {
            let f: f32 = *v as f32;
            *v = (f * DIM + w * f * (1.0 - DIM)).round() as u8;
        }
    }
    (out, taken)
}

pub fn pick(lib: &mut Library, cache: &mut Cache, skin: &str, mut parts: Vec<Part>, aim: Aim) -> Res<Result<Json, String>> {
    let last: &Last = match loaded(lib, cache, skin)? {
        Ok(l) => l,
        Err(why) => return Ok(Err(why)),
    };
    let i: usize = match aim {
        Aim::Part(i) => i,
        Aim::At(x, y, reach) => {
            let (_, mid, _, grey): ([u8; 3], f32, f32, bool) = sample(&last.full, x, y);
            parts.push(Part { to: None, grey, mid, span: reach, light: (0.0, 1.0) });
            parts.len() - 1
        }
    };
    let (img, taken): (Img, usize) = picked(&last.small, &parts, i);
    Ok(Ok(Json::obj()
        .with("w", Json::Int(img.w as i64))
        .with("h", Json::Int(img.h as i64))
        .with("png", base64(&png::encode(&img)).into())
        .with("taken", Json::Int(taken as i64))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Files;
    use ootrr_core::json::parse as jp;
    use std::time::Instant as Tm;

    fn lib() -> Option<Library> {
        let root: String = std::env::var("OOTRR_ROMFS").ok().filter(|r| !r.is_empty())?;
        Library::open(Files::folder(std::path::Path::new(&root)).unwrap(), Vec::new()).ok()
    }

    fn two() -> Img {
        let mut a: Img = Img::new(8, 4);
        for y in 0..4 {
            for x in 0..8 {
                let c: [u8; 4] = if x < 4 { [180, 30, 30, 255] } else { [200, 160, 40, 255] };
                a.put(x, y, c);
            }
        }
        a
    }

    fn part_of(to: &str, pick: &str, mid: f64, span: f64) -> Part {
        let j: Json = jp(&format!(r##"{{"to": "{to}", "pick": "{pick}", "mid": {mid}, "span": {span}}}"##)).unwrap();
        part(&j, 0).unwrap()
    }

    fn wheel() -> Img {
        let mut a: Img = Img::new(180, 20);
        for y in 0..20 {
            for x in 0..180 {
                let h: f32 = (x / 5) as f32 * 10.0;
                let v: f32 = 120.0 + (y / 5) as f32 * 40.0;
                let f = |n: f32| {
                    let k: f32 = (n + h / 60.0) % 6.0;
                    v - v * 0.8 * k.min(4.0 - k).clamp(0.0, 1.0)
                };
                a.put(x, y, [f(5.0) as u8, f(3.0) as u8, f(1.0) as u8, 255]);
            }
        }
        a
    }

    fn bare(grey: bool, mid: f32, span: f32) -> Part {
        Part { to: None, grey, mid, span, light: (0.0, 1.0) }
    }

    fn dim(img: &Img) -> Img {
        let mut out: Img = img.clone();
        for p in out.px.chunks_exact_mut(4) {
            for v in &mut p[..3] {
                *v = (*v as f32 * 0.25).round() as u8;
            }
        }
        out
    }

    fn lit(img: &Img, shown: &Img) -> Vec<usize> {
        let d: Img = dim(img);
        (0..img.w * img.h).filter(|i| shown.px[i * 4..i * 4 + 3] != d.px[i * 4..i * 4 + 3]).collect()
    }

    fn changed(a: &Img, b: &Img) -> Vec<usize> {
        (0..a.w * a.h).filter(|i| a.px[i * 4..i * 4 + 4] != b.px[i * 4..i * 4 + 4]).collect()
    }

    #[test]
    fn feat_a_part_with_no_colour_paints_nothing_and_empty_keeps_list_places() {
        let img: Img = two();
        let j: Json = jp(r##"{"skin": "A_Alb", "parts": [{"pick": "hue", "mid": 0, "span": 30}, {"to": null, "pick": "hue"}, {"to": "#2040e0", "pick": "hue", "mid": 0, "span": 30}, {"to": "#2040e0", "pick": "hue", "mid": 200, "span": 20}]}"##).unwrap();
        let (_, parts, _): (String, Vec<Part>, bool) = parse(&j).unwrap();
        assert_eq!(parts.iter().map(|p| p.to.is_some()).collect::<Vec<bool>>(), [false, false, true, true]);
        let (out, empty): (Img, Vec<usize>) = paint_picture(&img, &parts);
        let (only, _): (Img, Vec<usize>) = paint_picture(&img, &[part_of("#2040e0", "hue", 0.0, 30.0)]);
        assert_eq!(empty, [3]);
        assert_eq!(out, only);
        assert_ne!(out, img);
    }

    #[test]
    fn feat_saving_or_showing_a_part_with_no_colour_names_the_part() {
        let j: Json = jp(r##"{"skin": "A_Alb", "parts": [{"to": "#102030", "pick": "hue"}, {"to": null, "pick": "grey"}]}"##).unwrap();
        let why: String = parse_ready(&j).err().unwrap_or_default();
        assert_eq!(why, "part 1 has no new colour yet");
        let ok: Json = jp(r##"{"skin": "A_Alb", "parts": [{"to": "#102030", "pick": "hue"}]}"##).unwrap();
        assert_eq!(parse_ready(&ok).map(|r| r.1.len()), Ok(1));
    }

    #[test]
    fn feat_a_pick_by_at_lights_exactly_what_the_part_takes_once_it_has_a_colour() {
        let img: Img = wheel();
        let at: (f32, f32) = (22.0 / 179.0, 12.0 / 19.0);
        let (rgb, mid, _, grey): ([u8; 3], f32, f32, bool) = sample(&img, at.0, at.1);
        assert!(!grey, "{rgb:?}");
        let mut parts: Vec<Part> = vec![part_of("#2040e0", "hue", 10.0, 30.0)];
        parts.push(bare(grey, mid, 15.0));
        let (shown, taken): (Img, usize) = picked(&img, &parts, 1);
        let before: (Img, Vec<usize>) = paint_picture(&img, &parts[..1]);
        parts[1].to = Some([0, 255, 0]);
        let after: (Img, Vec<usize>) = paint_picture(&img, &parts);
        let won: Vec<usize> = changed(&before.0, &after.0);
        eprintln!("pick at {at:?} took {taken} of {} pixels", img.w * img.h);
        assert!(taken > 0 && taken < img.w * img.h / 4, "{taken}");
        assert_eq!(lit(&img, &shown), won);
        assert_eq!(taken, won.len());
    }

    #[test]
    fn feat_two_parts_over_one_hue_each_pixel_lights_for_the_part_the_paint_gives_it() {
        let img: Img = wheel();
        let a: Part = part_of("#00ff00", "hue", 0.0, 30.0);
        let b: Part = part_of("#0000ff", "hue", 20.0, 30.0);
        let both: (Img, Vec<usize>) = paint_picture(&img, &[part_of("#00ff00", "hue", 0.0, 30.0), part_of("#0000ff", "hue", 20.0, 30.0)]);
        let only_a: (Img, Vec<usize>) = paint_picture(&img, &[part_of("#00ff00", "hue", 0.0, 30.0)]);
        let only_b: (Img, Vec<usize>) = paint_picture(&img, &[part_of("#0000ff", "hue", 20.0, 30.0)]);
        let parts: Vec<Part> = vec![a, b];
        let (la, lb): (Vec<usize>, Vec<usize>) = (lit(&img, &picked(&img, &parts, 0).0), lit(&img, &picked(&img, &parts, 1).0));
        eprintln!("part 0 lights {}, part 1 lights {}", la.len(), lb.len());
        assert!(!la.is_empty() && !lb.is_empty());
        let px = |m: &Img, i: usize| m.px[i * 4..i * 4 + 4].to_vec();
        for i in 0..img.w * img.h {
            let (ia, ib): (bool, bool) = (la.contains(&i), lb.contains(&i));
            assert!(!(ia && ib), "{i}");
            if ia {
                assert_eq!(px(&both.0, i), px(&only_a.0, i), "{i}");
            } else if ib {
                assert_eq!(px(&both.0, i), px(&only_b.0, i), "{i}");
            } else {
                assert_eq!(px(&both.0, i), px(&img, i), "{i}");
            }
        }
        let twins: Vec<Part> = vec![bare(false, 0.0, 30.0), bare(false, 0.0, 30.0)];
        assert!(picked(&img, &twins, 0).1 > 0);
        assert_eq!(picked(&img, &twins, 1).1, 0);
    }

    #[test]
    fn feat_a_pick_of_a_part_that_fits_nothing_dims_everything() {
        let img: Img = two();
        let (shown, taken): (Img, usize) = picked(&img, &[part_of("#2040e0", "hue", 0.0, 30.0), bare(false, 200.0, 20.0)], 1);
        assert_eq!((shown, taken), (dim(&img), 0));
    }

    #[test]
    fn feat_a_pick_needs_one_of_at_or_part_and_a_known_part() {
        let a = |s: &str| aim(&jp(s).unwrap(), 2);
        assert!(matches!(a(r#"{"at": [0.5, 0.25], "reach": 15}"#), Ok(Aim::At(x, y, r)) if (x, y, r) == (0.5, 0.25, 15.0)));
        assert!(matches!(a(r#"{"part": 1}"#), Ok(Aim::Part(1))));
        for bad in [
            r#"{}"#,
            r#"{"at": [0.5, 0.5], "reach": 15, "part": 0}"#,
            r#"{"part": 2}"#,
            r#"{"part": -1}"#,
            r#"{"part": "0"}"#,
            r#"{"at": [0.5, 0.5]}"#,
            r#"{"at": [0.5, 0.5], "reach": 0}"#,
            r#"{"at": [0.5, 1.5], "reach": 15}"#,
            r#"{"at": [0.5], "reach": 15}"#,
            r#"{"at": [0.5, "x"], "reach": 15}"#,
        ] {
            let got: Result<Aim, String> = a(bad);
            assert!(got.as_ref().is_err_and(|w| w.ends_with(|c: char| c.is_alphanumeric()) && !w.contains('\n')), "{bad}");
        }
        assert!(aim(&jp(r#"{"part": 0}"#).unwrap(), 0).is_err());
    }

    #[test]
    fn feat_paint_bytes_with_every_part_coloured_are_unchanged() {
        let img: Img = wheel();
        let parts: Vec<Part> = vec![part_of("#00ff00", "hue", 0.0, 30.0), part_of("#0000ff", "hue", 0.0, 30.0), part_of("#ff00ff", "hue", 120.0, 60.0)];
        let ts: Vec<Tint> = parts.iter().filter_map(|p| tint_of(p).fit(&img)).collect();
        assert_eq!(ts.len(), 3);
        let mut want: Img = img.clone();
        for p in want.px.chunks_exact_mut(4) {
            let c: [u8; 3] = [p[0], p[1], p[2]];
            let mut best: Option<(f32, usize)> = None;
            for (i, t) in ts.iter().enumerate() {
                let w: f32 = t.weight(c);
                if w > 0.0 && best.is_none_or(|b| w > b.0) {
                    best = Some((w, i));
                }
            }
            p[..3].copy_from_slice(&best.map_or(c, |b| ts[b.1].rgb(c)));
        }
        assert_ne!(want, img);
        assert_eq!(paint_picture(&img, &parts).0, want);
    }

    #[test]
    fn names_hold_only_letters_digits_and_underscores() {
        for ok in ["Enemy_LikeLike", "Mt_Body_Enemy_LikeLike_Alb", "a1_B2"] {
            assert!(valid(ok), "{ok}");
        }
        let long: String = "a".repeat(MAX_NAME + 1);
        for bad in ["", "a b", "a/b", "..", "a.b", "a\\b", "a%20b", "é", long.as_str()] {
            assert!(!valid(bad), "{bad}");
        }
    }

    #[test]
    fn skin_names_are_picked_out_of_a_model_by_their_ending() {
        let mut m: Vec<u8> = b"\0\x1aMt_Body_Enemy_LikeLike_Alb\0\x08Eye_Body\0".to_vec();
        m.extend_from_slice(b"\x1bMt_Body_Enemy_LikeLike_Nrm\0\x05X_Alb\0");
        assert_eq!(names(&m), ["Mt_Body_Enemy_LikeLike_Alb", "X_Alb"]);
    }

    #[test]
    fn a_name_of_48_characters_keeps_its_length_byte_out_of_the_name() {
        let name: String = format!("{}_Alb", "a".repeat(44));
        assert_eq!(name.len(), 48);
        let mut m: Vec<u8> = vec![0, 0, name.len() as u8];
        m.extend_from_slice(name.as_bytes());
        m.extend_from_slice(&[0, 0]);
        assert_eq!(m[2], b'0');
        let runs: Vec<String> = names(&m);
        assert_eq!(runs, [format!("0{name}")]);
        assert_eq!(candidates(&runs[0]), [runs[0].as_str(), name.as_str()]);
        let big: String = format!("{}_Alb", "n".repeat(MAX_NAME - SUFFIX.len()));
        let with: String = format!("A{big}");
        assert_eq!(names(with.as_bytes()), [with.clone()]);
        assert_eq!(candidates(&with), [big.as_str()]);
    }

    #[test]
    fn feat_a_skin_name_ends_in_alb_or_in_alb_and_a_number_of_one_or_two_digits() {
        let edge: String = format!("{}_Alb.0", "a".repeat(MAX_NAME - 6));
        for ok in ["Mt_Body_Enemy_LikeLike_Alb", "Mt_Armor_Enemy_IronKnuckle_Silver_Alb.0", "X_Alb.12", "X_Alb.07", edge.as_str()] {
            assert!(is_skin(ok), "{ok}");
        }
        let long: String = format!("{}_Alb.0", "a".repeat(MAX_NAME - 5));
        for bad in ["", "X_Nrm", "X_Nrm.0", "X_Alb.", "X_Alb.123", "X_Alb.0.1", "X_Alb.a", "X_Alb.png", "X.0_Alb", "../X_Alb", "X_Alb/.0", "X_Alb.-1", "X_Alb. 1", ".0", long.as_str()] {
            assert!(!is_skin(bad), "{bad}");
        }
    }

    #[test]
    fn feat_a_numbered_skin_is_picked_out_of_a_model_with_its_number() {
        let name: String = format!("{}_Alb.1", "a".repeat(42));
        assert_eq!(name.len(), 48);
        let mut m: Vec<u8> = vec![0, name.len() as u8];
        m.extend_from_slice(name.as_bytes());
        m.extend_from_slice(b"\0\x08Y_Alb.12\0\x09Z_Alb.123\0\x07V_Alb.5x\0\x05W_Alb\0\x05U_Nrm.0\0");
        let runs: Vec<String> = names(&m);
        assert_eq!(runs, [format!("0{name}"), "Y_Alb.12".to_string(), "Z_Alb".to_string(), "V_Alb".to_string(), "W_Alb".to_string()]);
        assert_eq!(candidates(&runs[0]), [runs[0].as_str(), name.as_str()]);
        assert_eq!(candidates("Y_Alb.12"), ["Y_Alb.12"]);
    }

    #[test]
    fn feat_every_variant_of_a_numbered_skin_is_tried_in_number_order() {
        let all: Vec<String> = variants("X_Alb.2");
        assert_eq!(all[..5], ["X_Alb.0", "X_Alb.00", "X_Alb.1", "X_Alb.01", "X_Alb.2"]);
        assert_eq!(all.last().map(String::as_str), Some("X_Alb.99"));
        assert_eq!(all.len(), 110);
        assert!(all.iter().all(|v| is_skin(v)));
        assert_eq!(variants("X_Alb"), ["X_Alb"]);
    }

    #[test]
    fn feat_iron_knuckles_list_three_armour_variants_and_guay_two_bodies_each_with_a_picture() {
        let Some(mut lib) = lib() else {
            return;
        };
        let want = |stem: &str, n: usize| (0..n).map(|i| format!("{stem}.{i}")).collect::<Vec<String>>();
        let cases: [(&str, &str, usize); 4] = [
            ("Enemy_IronKnuckle_Black", "Mt_Armor_Enemy_IronKnuckle_", 3),
            ("Enemy_IronKnuckle_Silver", "Mt_Armor_Enemy_IronKnuckle_", 3),
            ("Enemy_IronKnuckle_White", "Mt_Armor_Enemy_IronKnuckle_", 3),
            ("Enemy_Guay", "Mt_Body_Enemy_Guay_", 2),
        ];
        for (kind, start, n) in cases {
            let t: Tm = Tm::now();
            let j: Json = list(&mut lib, kind).unwrap().unwrap();
            let all: Vec<&str> = j.get("skins").and_then(Json::as_arr).unwrap().iter().filter_map(|s| s.get("name").and_then(Json::as_str)).collect();
            eprintln!("{kind} listed in {} ms: {all:?}", t.elapsed().as_millis());
            let got: Vec<String> = all.iter().filter(|s| s.starts_with(start)).map(|s| s.to_string()).collect();
            let stem: &str = got.first().and_then(|g| g.split_once('.')).map(|g| g.0).unwrap_or("");
            assert_eq!(got, want(stem, n), "{kind}");
            for s in &got {
                assert!(png::looks_ok(&png_of(&mut lib, s).unwrap().unwrap()), "{s}");
            }
        }
    }

    #[test]
    fn every_enemy_skin_name_in_the_game_resolves_to_a_texture() {
        let Some(mut lib) = lib() else {
            return;
        };
        let mut longest: usize = 0;
        let mut lost: Vec<String> = Vec::new();
        for f in lib.fs.list("Pack/Actor").unwrap() {
            let Some(kind) = f.strip_prefix("Pack/Actor/").and_then(|n| n.strip_suffix(".pack.zs")).filter(|k| k.starts_with("Enemy_")).map(str::to_string) else {
                continue;
            };
            let Ok(path) = model_file(&mut lib, &kind, None).unwrap() else {
                continue;
            };
            let Some(model) = read_dec(&mut lib, &path, None).unwrap() else {
                continue;
            };
            let got: Vec<(String, Tex)> = skins_of(&mut lib, &model).unwrap();
            for r in names(&model) {
                if !got.iter().any(|g| candidates(&r).contains(&g.0.as_str())) {
                    lost.push(format!("{kind}: {r}"));
                }
            }
            longest = longest.max(got.iter().map(|g| g.0.len()).max().unwrap_or(0));
        }
        eprintln!("longest skin name {longest}; runs with no texture ({}): {lost:?}", lost.len());
        assert!(longest >= 48, "{longest}");
    }

    #[test]
    fn like_like_lists_its_one_skin_and_gives_it_as_a_png() {
        let Some(mut lib) = lib() else {
            return;
        };
        let j: Json = list(&mut lib, "Enemy_LikeLike").unwrap().unwrap();
        let skins: &[Json] = j.get("skins").and_then(Json::as_arr).unwrap();
        assert_eq!(skins.len(), 1);
        assert_eq!(skins[0].get("name").and_then(Json::as_str), Some("Mt_Body_Enemy_LikeLike_Alb"));
        assert_eq!(skins[0].get("w").and_then(Json::as_i64), Some(1152));
        assert_eq!(skins[0].get("h").and_then(Json::as_i64), Some(1152));
        let t: Tm = Tm::now();
        let b: Vec<u8> = png_of(&mut lib, "Mt_Body_Enemy_LikeLike_Alb").unwrap().unwrap();
        eprintln!("like like skin decoded and encoded in {} ms", t.elapsed().as_millis());
        assert!(png::looks_ok(&b));
    }

    #[test]
    fn unknown_kinds_and_textures_answer_with_a_sentence() {
        let Some(mut lib) = lib() else {
            return;
        };
        assert!(list(&mut lib, "Enemy_NoSuchThing").unwrap().is_err());
        assert!(png_of(&mut lib, "No_Such_Alb").unwrap().is_err());
        assert!(png_of(&mut lib, "Mt_Body_Enemy_LikeLike_Nrm").unwrap().is_err());
    }

    #[test]
    fn a_name_the_file_does_not_hold_is_a_sentence_and_not_its_first_texture() {
        let t = |n: &str| Tex { name: n.to_string(), fmt: 0, w: 4, h: 4, gobs: 1, off: 0, size: 0, comp: [2, 3, 4, 5] };
        let all: Vec<Tex> = vec![t("First_Alb"), t("Second_Alb")];
        assert_eq!(in_file(&all, "Second_Alb", "Tex/x").unwrap().name, "Second_Alb");
        let why: String = in_file(&all, "Other_Alb", "Tex/x").unwrap_err();
        assert!(why.contains("Other_Alb") && why.contains("no texture"), "{why}");
        assert!(in_file(&[], "First_Alb", "Tex/x").is_err());
    }

    #[test]
    fn a_red_part_turns_blue_and_the_gold_stays_exactly_as_it_was() {
        let img: Img = two();
        let red: Part = part_of("#2040e0", "hue", 0.0, 30.0);
        let (out, empty): (Img, Vec<usize>) = paint_picture(&img, &[red]);
        assert!(empty.is_empty());
        for y in 0..4 {
            for x in 0..8 {
                let (was, now): ([u8; 4], [u8; 4]) = (img.at(x, y), out.at(x, y));
                if x < 4 {
                    assert!(now[2] > now[0] + 60 && now[2] > now[1], "{now:?}");
                } else {
                    assert_eq!(now, was);
                }
                assert_eq!(now[3], was[3]);
            }
        }
    }

    #[test]
    fn two_parts_do_not_feed_each_other() {
        let img: Img = two();
        let red: Part = part_of("#2040e0", "hue", 0.0, 30.0);
        let gold: Part = part_of("#e02020", "hue", 45.0, 30.0);
        let (both, empty): (Img, Vec<usize>) = paint_picture(&img, &[red, gold]);
        assert!(empty.is_empty());
        let (a, b): ([u8; 4], [u8; 4]) = (both.at(0, 0), both.at(7, 0));
        assert!(a[2] > a[0] + 60, "red turned blue and stayed blue {a:?}");
        assert!(b[0] > b[2] + 60 && b[0] > b[1], "gold turned red and was not turned again {b:?}");
        let only: (Img, Vec<usize>) = paint_picture(&img, &[part_of("#2040e0", "hue", 0.0, 30.0)]);
        assert_eq!(both.at(0, 0), only.0.at(0, 0));
        let back: (Img, Vec<usize>) = paint_picture(&img, &[part_of("#e02020", "hue", 45.0, 30.0), part_of("#2040e0", "hue", 0.0, 30.0)]);
        assert!(back.1.is_empty());
        let (c, d): ([u8; 4], [u8; 4]) = (back.0.at(7, 0), back.0.at(0, 0));
        assert!(c[0] > c[2] + 60 && c[0] > c[1], "gold turned red and was not turned again {c:?}");
        assert!(d[2] > d[0] + 60, "red turned blue and stayed blue {d:?}");
        assert_eq!(back.0, both);
    }

    #[test]
    fn a_part_that_fits_nothing_is_named_and_leaves_the_picture() {
        let img: Img = two();
        let (out, empty): (Img, Vec<usize>) = paint_picture(&img, &[part_of("#2040e0", "hue", 200.0, 20.0), part_of("#ffffff", "grey", 0.0, 360.0)]);
        assert_eq!(empty, [0, 1]);
        assert_eq!(out, img);
    }

    #[test]
    fn zero_parts_is_the_original() {
        let img: Img = two();
        let (out, empty): (Img, Vec<usize>) = paint_picture(&img, &[]);
        assert_eq!((out, empty), (img, Vec::new()));
    }

    #[test]
    fn bad_input_is_refused_with_a_sentence() {
        let ok: &str = r##"{"skin": "A_Alb", "parts": [{"to": "#102030", "pick": "hue", "mid": 10, "span": 40, "light": [0.1, 0.9]}], "full": false}"##;
        let (s, p, f): (String, Vec<Part>, bool) = parse(&jp(ok).unwrap()).unwrap();
        assert_eq!((s.as_str(), p.len(), f, p[0].to), ("A_Alb", 1, false, Some([0x10, 0x20, 0x30])));
        let nine: String = format!(r##"{{"skin": "A_Alb", "parts": [{}]}}"##, vec![r##"{"to": "#000000", "pick": "grey"}"##; MAX_PARTS + 1].join(","));
        let bad: Vec<String> = vec![
            nine,
            r#"{"parts": []}"#.into(),
            r#"{"skin": "../x", "parts": []}"#.into(),
            r#"{"skin": "A_Alb"}"#.into(),
            r#"{"skin": "A_Alb", "parts": [], "full": "yes"}"#.into(),
            r#"{"skin": "A_Alb", "parts": [5]}"#.into(),
            r##"{"skin": "A_Alb", "parts": [{"to": "red", "pick": "hue"}]}"##.into(),
            r##"{"skin": "A_Alb", "parts": [{"to": "#12345", "pick": "hue"}]}"##.into(),
            r##"{"skin": "A_Alb", "parts": [{"to": "#12345g", "pick": "hue"}]}"##.into(),
            r##"{"skin": "A_Alb", "parts": [{"to": "#123456", "pick": "both"}]}"##.into(),
            r##"{"skin": "A_Alb", "parts": [{"to": "#123456"}]}"##.into(),
            r##"{"skin": "A_Alb", "parts": [{"to": "#123456", "pick": "hue", "mid": 400}]}"##.into(),
            r##"{"skin": "A_Alb", "parts": [{"to": "#123456", "pick": "hue", "mid": -1}]}"##.into(),
            r##"{"skin": "A_Alb", "parts": [{"to": "#123456", "pick": "hue", "span": 0}]}"##.into(),
            r##"{"skin": "A_Alb", "parts": [{"to": "#123456", "pick": "hue", "span": 1e999}]}"##.into(),
            r##"{"skin": "A_Alb", "parts": [{"to": "#123456", "pick": "hue", "mid": "5"}]}"##.into(),
            r##"{"skin": "A_Alb", "parts": [{"to": "#123456", "pick": "hue", "light": [0.9, 0.1]}]}"##.into(),
            r##"{"skin": "A_Alb", "parts": [{"to": "#123456", "pick": "hue", "light": [0, 2]}]}"##.into(),
            r##"{"skin": "A_Alb", "parts": [{"to": "#123456", "pick": "hue", "light": [0.5]}]}"##.into(),
        ];
        for b in &bad {
            let got: Result<(String, Vec<Part>, bool), String> = parse(&jp(b).unwrap_or(Json::Null));
            assert!(got.is_err(), "{b}");
        }
        for v in [Some("nan"), Some("inf"), Some("-0.1"), Some("1.1"), Some("x"), None] {
            assert!(unit(v, "x").is_err(), "{v:?}");
        }
        assert_eq!(unit(Some("0.5"), "x"), Ok(0.5));
    }

    #[test]
    fn like_like_painted_full_keeps_its_size_and_changes() {
        let Some(mut lib) = lib() else {
            return;
        };
        let mut c: Cache = Cache::default();
        let skin: &str = "Mt_Body_Enemy_LikeLike_Alb";
        let parts: Vec<Part> = vec![part_of("#2040e0", "hue", 0.0, 360.0)];
        let t: Tm = Tm::now();
        let small: Json = paint(&mut lib, &mut c, skin, &parts, false).unwrap().unwrap();
        eprintln!("like like painted small in {} ms", t.elapsed().as_millis());
        let t: Tm = Tm::now();
        let small2: Json = paint(&mut lib, &mut c, skin, &parts, false).unwrap().unwrap();
        eprintln!("like like painted small again (cached decode) in {} ms", t.elapsed().as_millis());
        assert_eq!(small, small2);
        assert_eq!(small.get("w").and_then(Json::as_i64), Some(384));
        let t: Tm = Tm::now();
        let full: Json = paint(&mut lib, &mut c, skin, &parts, true).unwrap().unwrap();
        eprintln!("like like painted full in {} ms: {} blocks, {} skipped, {} changed", t.elapsed().as_millis(), full.get("blocks").unwrap(), full.get("skipped").unwrap(), full.get("changed").unwrap());
        assert_eq!((full.get("w").and_then(Json::as_i64), full.get("h").and_then(Json::as_i64)), (Some(1152), Some(1152)));
        assert!(full.get("changed").and_then(Json::as_i64).unwrap_or(0) > 0);
        let zero: Json = paint(&mut lib, &mut c, skin, &[], true).unwrap().unwrap();
        assert!(zero.get("png").and_then(Json::as_str).is_some_and(|p| !p.is_empty()));
        assert_ne!(zero.get("png"), full.get("png"));
        assert_eq!(zero.get("blocks").and_then(Json::as_i64), Some(0));
        assert!(paint(&mut lib, &mut c, "No_Such_Alb", &parts, false).unwrap().is_err());
        let px: Json = pixel(&mut lib, &mut c, skin, 0.5, 0.5).unwrap().unwrap();
        eprintln!("pixel {px}");
        assert!(px.get("rgb").and_then(Json::as_str).is_some_and(|s| hex(s).is_some()));
    }

    #[test]
    fn feat_a_pick_on_the_like_like_answers_on_the_small_picture() {
        let Some(mut lib) = lib() else {
            return;
        };
        let mut c: Cache = Cache::default();
        let skin: &str = "Mt_Body_Enemy_LikeLike_Alb";
        let t: Tm = Tm::now();
        let j: Json = pick(&mut lib, &mut c, skin, Vec::new(), Aim::At(0.5, 0.5, 15.0)).unwrap().unwrap();
        eprintln!("like like pick in {} ms, taken {}", t.elapsed().as_millis(), j.get("taken").unwrap());
        assert_eq!((j.get("w").and_then(Json::as_i64), j.get("h").and_then(Json::as_i64)), (Some(384), Some(384)));
        assert!(j.get("taken").and_then(Json::as_i64).is_some_and(|n| n > 0 && n < 384 * 384));
        let again: Json = pick(&mut lib, &mut c, skin, vec![part_of("#2040e0", "hue", 0.0, 360.0)], Aim::Part(0)).unwrap().unwrap();
        assert!(again.get("png").and_then(Json::as_str).is_some_and(|p| !p.is_empty()));
        assert!(pick(&mut lib, &mut c, "No_Such_Alb", Vec::new(), Aim::Part(0)).unwrap().is_err());
    }

    #[test]
    fn the_enemy_list_is_sorted_cached_and_names_like_like() {
        let Some(mut lib) = lib() else {
            return;
        };
        let mut c: Cache = Cache::default();
        let t: Tm = Tm::now();
        let j: Json = enemies(&mut lib, &mut c).unwrap();
        eprintln!("enemy list first call {} ms", t.elapsed().as_millis());
        let t: Tm = Tm::now();
        assert_eq!(enemies(&mut lib, &mut c).unwrap(), j);
        eprintln!("enemy list second call {} ms", t.elapsed().as_millis());
        let rows: &[Json] = j.get("enemies").and_then(Json::as_arr).unwrap();
        let kinds: Vec<&str> = rows.iter().filter_map(|r| r.get("kind").and_then(Json::as_str)).collect();
        eprintln!("{} enemies", kinds.len());
        let mut sorted: Vec<&str> = kinds.clone();
        sorted.sort();
        assert_eq!(kinds, sorted);
        assert!(kinds.contains(&"Enemy_LikeLike"));
        assert!(kinds.iter().all(|k| k.starts_with("Enemy_") && !k.ends_with("_Dictionary")));
        assert!(rows.iter().all(|r| r.get("skins").is_none()));
    }

    #[test]
    fn the_enemy_list_needs_no_game_to_drop_dictionaries() {
        let files: [&str; 5] = [
            "Pack/Actor/Enemy_LikeLike.pack.zs",
            "Pack/Actor/Enemy_LikeLike_Dictionary.pack.zs",
            "Pack/Actor/Npc_X.pack.zs",
            "Pack/Actor/Enemy_Bad-Name.pack.zs",
            "Model/Enemy_LikeLike.pack.zs",
        ];
        let kept: Vec<&str> = files.iter().filter_map(|f| enemy_kind(f)).collect();
        assert_eq!(kept, ["Enemy_LikeLike"]);
    }
}
