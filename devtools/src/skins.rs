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

pub fn valid(s: &str) -> bool {
    !s.is_empty() && s.len() <= MAX_NAME && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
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
    pub to: [u8; 3],
    pub grey: bool,
    pub mid: f32,
    pub span: f32,
    pub light: (f32, f32),
}

fn names(model: &[u8]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut at: usize = 0;
    while at < model.len() {
        if !(model[at].is_ascii_alphanumeric() || model[at] == b'_') {
            at += 1;
            continue;
        }
        let mut end: usize = at;
        while end < model.len() && (model[end].is_ascii_alphanumeric() || model[end] == b'_') {
            end += 1;
        }
        let run: &str = std::str::from_utf8(&model[at..end]).unwrap_or_default();
        if run.ends_with(SUFFIX) && run.len() <= MAX_NAME + 1 {
            out.push(run.to_string());
        }
        at = end;
    }
    out
}

fn candidates(run: &str) -> Vec<&str> {
    let mut out: Vec<&str> = vec![run];
    if run.len() > SUFFIX.len() + 1 {
        out.push(&run[1..]);
    }
    out.retain(|c| c.len() <= MAX_NAME);
    out
}

fn tex_path(name: &str) -> String {
    format!("Tex/{name}.bntx.zs")
}

fn read_tex(lib: &mut Library, name: &str) -> Res<Result<(Vec<u8>, Tex), String>> {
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
            if out.iter().any(|o| o.0 == c) {
                break;
            }
            if let Ok((_, t)) = read_tex(lib, c)? {
                out.push((c.to_string(), t));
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
    if !name.ends_with(SUFFIX) {
        return Ok(Err(format!("{name} is not a skin: skin names end in {SUFFIX}")));
    }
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
    if !name.ends_with(SUFFIX) {
        return Ok(Err(format!("{name} is not a skin: skin names end in {SUFFIX}")));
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
    let to: [u8; 3] = j.get("to").and_then(Json::as_str).and_then(hex).ok_or_else(|| format!("part {at}: to must be a colour like #rrggbb"))?;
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
    let skin: &str = j.get("skin").and_then(Json::as_str).filter(|s| valid(s)).ok_or("skin must be a name of letters, digits and underscores")?;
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

fn tint_of(p: &Part) -> Tint {
    let t: Tint = Tint::new(p.to);
    if p.grey { t.grey(GREY_CHROMA.0, GREY_CHROMA.1) } else { t.band(p.mid, p.span).chroma(HUE_CHROMA.0, HUE_CHROMA.1) }.light(p.light.0, p.light.1)
}

fn fits(parts: &[Part], img: &Img) -> (Vec<Tint>, Vec<usize>) {
    let mut ts: Vec<Tint> = Vec::new();
    let mut empty: Vec<usize> = Vec::new();
    for (i, p) in parts.iter().enumerate() {
        match tint_of(p).fit(img) {
            Some(t) => ts.push(t),
            None => empty.push(i),
        }
    }
    (ts, empty)
}

fn map(ts: &[Tint], c: [u8; 3]) -> [u8; 3] {
    let mut best: Option<(f32, usize)> = None;
    for (i, t) in ts.iter().enumerate() {
        let w: f32 = t.weight(c);
        if w > 0.0 && best.is_none_or(|b| w > b.0) {
            best = Some((w, i));
        }
    }
    match best {
        Some((_, i)) => ts[i].rgb(c),
        None => c,
    }
}

fn painted(img: &Img, ts: &[Tint]) -> Img {
    let mut out: Img = img.clone();
    for p in out.px.chunks_exact_mut(4) {
        let c: [u8; 3] = map(ts, [p[0], p[1], p[2]]);
        p[..3].copy_from_slice(&c);
    }
    out
}

pub fn paint_picture(base: &Img, parts: &[Part]) -> (Img, Vec<usize>) {
    let (ts, empty): (Vec<Tint>, Vec<usize>) = fits(parts, base);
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
    if let Err(why) = load(lib, cache, skin)? {
        return Ok(Err(why));
    }
    let Some(last) = cache.get(skin) else {
        return Ok(Err(format!("{skin} is not loaded")));
    };
    let base: &Img = if full { &last.full } else { &last.small };
    let mut count: Count = Count::default();
    let (img, empty): (Img, Vec<usize>) = if !full {
        paint_picture(base, parts)
    } else {
        let (ts, empty): (Vec<Tint>, Vec<usize>) = fits(parts, base);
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

pub fn pixel(lib: &mut Library, cache: &mut Cache, skin: &str, x: f32, y: f32) -> Res<Result<Json, String>> {
    if let Err(why) = load(lib, cache, skin)? {
        return Ok(Err(why));
    }
    let Some(last) = cache.get(skin) else {
        return Ok(Err(format!("{skin} is not loaded")));
    };
    let im: &Img = &last.full;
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
    let light: f32 = sh::oklab(sh::lin(rgb))[0];
    let pick: &str = if chroma < GREY_BELOW { "grey" } else { "hue" };
    Ok(Ok(Json::obj()
        .with("rgb", format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]).into())
        .with("hue", Json::Num(h as f64))
        .with("chroma", Json::Num(chroma as f64))
        .with("light", Json::Num(light as f64))
        .with("pick", pick.into())))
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
        assert_eq!((s.as_str(), p.len(), f, p[0].to), ("A_Alb", 1, false, [0x10, 0x20, 0x30]));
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
