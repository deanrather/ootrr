use crate::error::Res;
use crate::json::Json;
use crate::tex::image::Img;
use crate::tex::repaint::{self as rp, Count};
use crate::tex::shift::Tint;

pub const MAX_PARTS: usize = 8;
const HUE_CHROMA: (f32, f32) = (3.0, 12.0);
const GREY_CHROMA: (f32, f32) = (6.0, 18.0);

pub struct Part {
    pub to: Option<[u8; 3]>,
    pub grey: bool,
    pub mid: f32,
    pub span: f32,
    pub light: (f32, f32),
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

pub fn list(j: Option<&Json>) -> Result<Vec<Part>, String> {
    let arr: &[Json] = j.and_then(Json::as_arr).ok_or("parts must be a list")?;
    if arr.len() > MAX_PARTS {
        return Err(format!("parts holds at most {MAX_PARTS} entries"));
    }
    let mut parts: Vec<Part> = Vec::new();
    for (i, p) in arr.iter().enumerate() {
        parts.push(part(p, i)?);
    }
    Ok(parts)
}

pub fn ready(parts: &[Part]) -> Result<(), String> {
    match parts.iter().position(|p| p.to.is_none()) {
        Some(i) => Err(format!("part {i} has no new colour yet")),
        None => Ok(()),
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

pub fn paint_file(bytes: &mut [u8], base: &Img, parts: &[Part]) -> Res<(Count, Vec<usize>)> {
    let (ts, empty): (Vec<(usize, Tint)>, Vec<usize>) = fits(parts, base, false);
    if ts.is_empty() {
        return Ok((Count::default(), empty));
    }
    Ok((rp::repaint(bytes, &|c| map(&ts, c))?, empty))
}

pub fn share(img: &Img, parts: &[Part], i: usize) -> Vec<f32> {
    let (ts, _): (Vec<(usize, Tint)>, Vec<usize>) = fits(parts, img, true);
    let me: Option<usize> = ts.iter().position(|t| t.0 == i);
    img.px
        .chunks_exact(4)
        .map(|p| match (me, winner(&ts, [p[0], p[1], p[2]])) {
            (Some(m), Some((k, w))) if k == m => w,
            _ => 0.0,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::parse as jp;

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

    #[test]
    fn feat_a_part_with_no_colour_paints_nothing_and_empty_keeps_list_places() {
        let img: Img = two();
        let j: Json = jp(r##"[{"pick": "hue", "mid": 0, "span": 30}, {"to": null, "pick": "hue"}, {"to": "#2040e0", "pick": "hue", "mid": 0, "span": 30}, {"to": "#2040e0", "pick": "hue", "mid": 200, "span": 20}]"##).unwrap();
        let parts: Vec<Part> = list(Some(&j)).unwrap();
        assert_eq!(parts.iter().map(|p| p.to.is_some()).collect::<Vec<bool>>(), [false, false, true, true]);
        let (out, empty): (Img, Vec<usize>) = paint_picture(&img, &parts);
        let (only, _): (Img, Vec<usize>) = paint_picture(&img, &[part_of("#2040e0", "hue", 0.0, 30.0)]);
        assert_eq!(empty, [3]);
        assert_eq!(out, only);
        assert_ne!(out, img);
        assert_eq!(ready(&parts), Err("part 0 has no new colour yet".to_string()));
        assert_eq!(ready(&parts[2..]), Ok(()));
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
    fn bad_parts_are_refused_with_a_sentence() {
        let ok: Vec<Part> = list(Some(&jp(r##"[{"to": "#102030", "pick": "hue", "mid": 10, "span": 40, "light": [0.1, 0.9]}]"##).unwrap())).unwrap();
        assert_eq!((ok.len(), ok[0].to, ok[0].light), (1, Some([0x10, 0x20, 0x30]), (0.1, 0.9)));
        let nine: String = format!("[{}]", vec![r##"{"to": "#000000", "pick": "grey"}"##; MAX_PARTS + 1].join(","));
        let bad: Vec<String> = vec![
            nine,
            "{}".into(),
            "[5]".into(),
            r##"[{"to": "red", "pick": "hue"}]"##.into(),
            r##"[{"to": "#12345", "pick": "hue"}]"##.into(),
            r##"[{"to": "#12345g", "pick": "hue"}]"##.into(),
            r##"[{"to": "#123456", "pick": "both"}]"##.into(),
            r##"[{"to": "#123456"}]"##.into(),
            r##"[{"to": "#123456", "pick": "hue", "mid": 400}]"##.into(),
            r##"[{"to": "#123456", "pick": "hue", "mid": -1}]"##.into(),
            r##"[{"to": "#123456", "pick": "hue", "span": 0}]"##.into(),
            r##"[{"to": "#123456", "pick": "hue", "span": 1e999}]"##.into(),
            r##"[{"to": "#123456", "pick": "hue", "mid": "5"}]"##.into(),
            r##"[{"to": "#123456", "pick": "hue", "light": [0.9, 0.1]}]"##.into(),
            r##"[{"to": "#123456", "pick": "hue", "light": [0, 2]}]"##.into(),
            r##"[{"to": "#123456", "pick": "hue", "light": [0.5]}]"##.into(),
        ];
        for b in &bad {
            let got: Result<Vec<Part>, String> = list(jp(b).ok().as_ref());
            assert!(got.as_ref().is_err_and(|w| !w.contains('\n')), "{b}");
        }
        assert!(list(None).is_err());
    }
}
