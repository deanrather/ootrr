use std::collections::BTreeMap;
use std::collections::BTreeSet as BSet;
use std::collections::HashMap as Map;

use crate::byml::{Byml as By, Node as Nd};
use crate::difficulty::enemy_data::{self as ed, Anchor as An};
use crate::difficulty::extras::{files as banc, gyaml as gy, EXT as BEXT, SKIP_DIR as DREAM};
use crate::difficulty::gate_data::{self as gd, Foe as Fe, Gate as Gt, Rule as Ru};
use crate::difficulty::gate_kills as gk;
use crate::difficulty::gate_plan as gp;
use crate::difficulty::gate_refuse as gf;
use crate::difficulty::ground::{self as gr, Ground as Gd};
use crate::difficulty::horde::{self as hz, Kind as Kd};
use crate::difficulty::swap::{self as sp, Local as Lc, Mode as Md, Scan as Sc};
use crate::difficulty::swap_any::{self as sa, Site as St};
use crate::difficulty::swap_fit as sf;
use crate::difficulty::swap_skull as sk;
use crate::difficulty::swap_why::{self as wy, Why as W};
use crate::error::Res;
use crate::json::Json as Js;
use crate::placement::hash_of as hof;
use crate::qol::Have as Hv;
use crate::romfs::Romfs as Rf;

pub const PACKS: &str = "Pack/Actor";
pub const PACK_EXT: &str = ".pack.zs";
pub const ENEMY: &str = "Enemy_";
pub const MODES: &[Md] = &[Md::Ground, Md::Any, Md::Logic, Md::All];

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub map: String,
    pub file: String,
    pub hash: Option<u64>,
    pub kind: String,
    pub pool: Vec<&'static str>,
    pub why: Option<W>,
    pub also: Option<W>,
    pub out: Vec<(String, W, String)>,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct KindRow {
    pub kind: String,
    pub pool: bool,
    pub why: Option<W>,
}

#[derive(Clone, Debug)]
pub struct Census {
    pub mode: Md,
    pub rows: Vec<Row>,
    pub kinds: Vec<KindRow>,
}

pub fn label(m: Md) -> &'static str {
    match m {
        Md::Off => "off",
        Md::Ground => "ground",
        Md::Any => "any",
        Md::Logic => "logic",
        Md::All => "all",
    }
}

fn names<T>(o: &[T], f: impl Fn(&T) -> &'static str) -> Result<Vec<&'static str>, W> {
    let mut v: Vec<&'static str> = o.iter().map(f).collect();
    v.sort();
    v.dedup();
    if v.is_empty() { Err(W::NoOption) } else { Ok(v) }
}

pub fn ground(map: &str, a: &Nd, l: &Lc, seen: &Map<u64, u32>) -> Result<Vec<&'static str>, W> {
    let n: &str = gy(a);
    let k: &'static hz::Kind = sp::source(n)?;
    if let Some(w) = sp::why_kept(map, a, n, &l.vanilla, &l.guard, seen, None) {
        return Err(w);
    }
    names(&sp::choices(map, a, k, &l.pool, &l.guard), |o| o.gyaml)
}

pub fn any(map: &str, a: &Nd, l: &Lc, s: &St, sc: &Sc) -> Result<Vec<&'static str>, W> {
    let n: &str = gy(a);
    let k: &'static hz::Kind = if s.fit.is_some() { sf::source(n)? } else { sp::source(n)? };
    let wide: bool = sc.wide;
    if let Some(w) = sa::why_kept(map, a, n, &l.vanilla, &l.guard, s, &sc.seen, sc.held.as_ref()) {
        return Err(w);
    }
    names(&sa::choices(map, a, k, &l.pool, &l.guard, s, &[], wide), |o| o.0.gyaml).map_err(|w| if s.fit.is_some() { W::NoFit } else { w })
}

pub fn no_fit(map: &str, a: &Nd, l: &Lc, s: &St, wide: bool) -> String {
    let n: &str = gy(a);
    let Ok(k) = sf::source(n) else {
        return W::NoFit.text().to_string();
    };
    let cands: Vec<&'static str> = l.pool.kinds().into_iter().filter(|o| *o != n).collect();
    let mut by: BTreeMap<W, usize> = BTreeMap::new();
    for o in &cands {
        if let Err(w) = sa::choice_why(map, a, k, o, &l.guard, s, &[], wide) {
            *by.entry(w).or_insert(0) += 1;
        }
    }
    let mut v: Vec<(W, usize)> = by.into_iter().collect();
    v.sort_by(|x, y| y.1.cmp(&x.1).then(x.0.cmp(&y.0)));
    let parts: Vec<String> = v.iter().map(|(w, c)| format!("{c} of {} {}", cands.len(), w.key().replace('_', " "))).collect();
    format!("{}: {}", W::NoFit.text(), parts.join(", "))
}

pub fn foe<'a>(gates: &'a [Gt], map: &str, h: u64) -> Option<(&'a Gt, &'a Fe)> {
    gates.iter().filter(|g| g.map == map).find_map(|g| g.foes.iter().find(|f| f.hash == h).map(|f| (g, f)))
}

pub fn both(sw: Result<Vec<&'static str>, W>, gate: Option<Result<Vec<&'static str>, W>>) -> (Result<Vec<&'static str>, W>, Option<W>) {
    match (sw, gate) {
        (sw, None) => (sw, None),
        (Ok(mut a), Some(Ok(b))) => {
            a.extend(b);
            a.sort();
            a.dedup();
            (Ok(a), None)
        }
        (Ok(a), Some(Err(_))) => (Ok(a), None),
        (Err(_), Some(Ok(b))) => (Ok(b), None),
        (Err(x), Some(Err(W::NotWaited))) => (Err(x), Some(W::NotWaited)),
        (Err(x), Some(Err(y))) => (Err(y), Some(x)),
    }
}

fn row(map: &str, file: &str, a: &Nd, v: (Result<Vec<&'static str>, W>, Option<W>), out: Vec<(String, W, String)>) -> Row {
    let (pool, why): (Vec<&'static str>, Option<W>) = match v.0 {
        Ok(p) => (p, None),
        Err(w) => (Vec::new(), Some(w)),
    };
    Row { map: map.to_string(), file: file.to_string(), hash: hof(a), kind: gy(a).to_string(), pool, why, also: v.1, out, note: String::new() }
}

pub fn untested(w: W) -> W {
    match w {
        W::NotSource | W::Mini | W::Miniboss | W::Fixed => W::Untested,
        w => w,
    }
}

fn said(w: W) -> (W, String) {
    let u: W = untested(w);
    (u, u.text().to_string())
}

pub fn kind_level(r: Result<&'static Kd, W>, o: &str, here: &[&'static str], vk: &BSet<String>) -> Result<&'static Kd, W> {
    let t: &'static Kd = r.map_err(|w| if w == W::NotSource { sf::out_why(o) } else { w })?;
    if sp::NO_TARGET.contains(&t.gyaml) {
        Err(W::NoTarget)
    } else if !here.contains(&o) {
        Err(if vk.contains(o) { W::NoDonor } else { W::Unplaced })
    } else {
        Ok(t)
    }
}

fn words<'a>(a: impl Iterator<Item = &'a An>) -> String {
    let mut v: Vec<String> = Vec::new();
    for n in a.filter_map(|x| ed::ANCHORS.iter().find(|(_, y)| y == x).map(|(n, _)| n.replace('_', " "))) {
        if !v.contains(&n) {
            v.push(n);
        }
    }
    if v.is_empty() { "nothing".to_string() } else { v.join(", ") }
}

pub fn fit_text(tb: &sf::Table, g: &str, s: &sf::Spot, w: W) -> String {
    let Some(b) = tb.body(g) else {
        return w.text().to_string();
    };
    let on: Vec<ed::Offer> = s.at.as_ref().map(ed::offered).unwrap_or_default().into_iter().filter(|o| b.anchors.contains(&o.anchor)).collect();
    let (r, h): (f64, f64) = (b.needs.and_then(|n| n.clear_radius).unwrap_or(0.0), b.needs.and_then(|n| n.headroom).unwrap_or(0.0));
    let most = |v: Vec<f64>| -> f64 { v.into_iter().fold(0.0, f64::max) };
    let t: Option<String> = match w {
        W::FitWide => Some(format!("too wide for this spot: it needs {r:.2} m clear all round and the most within 3 m is {:.2} m", most(on.iter().filter_map(|o| o.space.clear_radius).collect()))),
        W::FitTall => Some(format!("too tall for this spot: it needs {h:.2} m of headroom and the most within 3 m where it is wide enough is {:.2} m", most(on.iter().filter(|o| o.space.clear_radius.is_some_and(|c| c >= r)).filter_map(|o| o.space.headroom).collect()))),
        W::FitRoof => Some("a ceiling kind with no ceiling within 10 m above this spot".to_string()),
        W::FitNeighbour => s.nearest.map(|n| format!("a big kind needs {:.2} m to the nearest enemy and the nearest one here is {n:.2} m away", 2.0 * sf::radius(b))),
        W::FitMedium => Some(format!("it stands on {} and this spot offers {}", words(b.anchors.iter()), words(s.at.iter().flat_map(|a| a.offers.iter().map(|o| &o.anchor))))),
        W::FitVoid => Some("it falls or jumps into voids and there is one within 3 m of this spot or in its room".to_string()),
        W::FitAir => s.at.as_ref().and_then(|a| a.floor_drop).map(|d| format!("this spot is {d:.2} m above the floor and the kind neither flies nor is known to fall")),
        W::FitWater => Some("it falls or jumps into voids and there is water within 10 m of this spot".to_string()),
        W::FitCap => Some("this kind is never placed as a replacement (its cap is zero)".to_string()),
        _ => None,
    };
    t.unwrap_or_else(|| w.text().to_string())
}

#[allow(clippy::too_many_arguments)]
pub fn spot_verdict(map: &str, a: &Nd, l: &Lc, s: &St, o: &str, here: &[&'static str], vk: &BSet<String>, wide: bool) -> Result<(), (W, String)> {
    let n: &str = gy(a);
    let k: &'static Kd = sf::source(n).map_err(said)?;
    let lv: Result<&'static Kd, W> = if n == sk::WALL { sp::sourced(o) } else { sf::target(o) };
    if let Err(w) = kind_level(lv, o, here, vk)
        && (o != sk::CEILING || sa::ceiling_why(map, a, k, &l.guard, s, &[]).is_err())
    {
        return Err(said(w));
    }
    sa::choice_why(map, a, k, o, &l.guard, s, &[], wide).map_err(|w| match s.fit.and_then(|tb| sa::measured(map, a, tb).map(|x| (tb, x))) {
        Some((tb, x)) if tb.why(o, x) == Err(w) => (w, fit_text(tb, o, x, w)),
        _ => said(w),
    })
}

#[allow(clippy::too_many_arguments)]
pub fn spot_why(map: &str, a: &Nd, l: &Lc, s: &St, o: &str, here: &[&'static str], vk: &BSet<String>, wide: bool) -> (W, String) {
    spot_verdict(map, a, l, s, o, here, vk, wide).err().unwrap_or_else(|| said(W::NoOption))
}

#[allow(clippy::too_many_arguments)]
pub fn refused(map: &str, a: &Nd, l: &Lc, s: &St, sw: bool, pool: &[&'static str], uni: &BSet<String>, vk: &BSet<String>, wide: bool) -> Vec<(String, W, String)> {
    let own: &str = gy(a);
    let here: Vec<&'static str> = l.pool.kinds();
    let mut out: Vec<(String, W, String)> = Vec::new();
    for o in uni.iter().filter(|o| o.as_str() != own && !pool.contains(&o.as_str())) {
        let v: (W, String) = if sw {
            spot_why(map, a, l, s, o, &here, vk, wide)
        } else if gk::of(o).is_some() {
            said(W::GateList)
        } else {
            match kind_level(sf::target(o), o, &here, vk) {
                Err(w) => said(w),
                Ok(_) => said(W::GateList),
            }
        };
        out.push((o.clone(), v.0, v.1));
    }
    out
}

pub fn packs(rf: &Rf) -> Res<BSet<String>> {
    Ok(rf.list(PACKS)?.iter().filter_map(|p| p.rsplit('/').next()?.strip_suffix(PACK_EXT).map(|s| s.to_string())).filter(|n| n.starts_with(ENEMY)).collect())
}

pub fn census(rf: &mut Rf, mode: Md) -> Res<Census> {
    let none = |_p: &str| -> Option<Vec<u8>> { None };
    let have: Hv = &none;
    sp::need_floor(rf, mode)?;
    let sc: Sc = sp::scan(rf, have, mode)?;
    let (gates, rules): (Vec<Gt>, Vec<Ru>) = if mode.gated() { (gd::catalog()?, gd::rules()?) } else { (Vec::new(), Vec::new()) };
    let mut rows: Vec<Row> = Vec::new();
    let full: bool = mode == Md::All;
    let vk: BSet<String> = if full { sc.vans.values().flatten().map(|a| gy(a).to_string()).filter(|n| n.starts_with(ENEMY)).collect() } else { BSet::new() };
    let mut uni: BSet<String> = if full { packs(rf)? } else { BSet::new() };
    if full {
        uni.extend(vk.iter().cloned());
        uni.extend(sc.all.keys().map(|k| k.to_string()));
    }
    let mut here: BTreeMap<String, (Lc, Option<Gd>)> = BTreeMap::new();
    for f in banc(rf)?.into_iter().filter(|f| f.ends_with(BEXT) && f.starts_with(sp::SCENES)) {
        let Some(map) = hz::map_of(&f) else {
            continue;
        };
        let y: By = rf.read_byml(&f)?;
        let acts: Vec<Nd> = y.root.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[]).iter().filter(|a| gy(a).starts_with(ENEMY)).cloned().collect();
        if acts.is_empty() {
            continue;
        }
        let gone: Option<W> = if f.starts_with(DREAM) { Some(W::DreamWorld) } else { wy::map_as(&map, mode == Md::All) };
        if let Some(w) = gone {
            rows.extend(acts.iter().map(|a| row(&map, &f, a, (Err(w), None), Vec::new())));
            continue;
        }
        if !here.contains_key(&map) {
            let floor: Option<Gd> = if mode.any_kind() { gr::load(rf, &map)? } else { None };
            here.insert(map.clone(), (sc.local(&map), floor));
        }
        let (l, floor): &(Lc, Option<Gd>) = &here[&map];
        let van: &[Nd] = sc.vans.get(&map).map(|v| v.as_slice()).unwrap_or(&[]);
        let s: St = sc.site(&map, van, floor.as_ref());
        for a in &acts {
            let mut out: Vec<(String, W, String)> = Vec::new();
            let v: (Result<Vec<&'static str>, W>, Option<W>) = match (mode, hof(a)) {
                (_, None) => (Err(W::NoHash), None),
                (Md::Ground | Md::Off, _) => (ground(&map, a, l, &sc.seen), None),
                (Md::Any, _) => (any(&map, a, l, &s, &sc), None),
                (Md::Logic | Md::All, Some(h)) => {
                    let sw: Result<Vec<&'static str>, W> = any(&map, a, l, &s, &sc);
                    let ok: bool = sw.is_ok();
                    let v: (Result<Vec<&'static str>, W>, Option<W>) = both(sw, foe(&gates, &map, h).map(|(g, f)| gp::verdict_in(g, f, &rules, full)));
                    if full && let Ok(p) = &v.0 {
                        out = refused(&map, a, l, &s, ok, p, &uni, &vk, sc.wide);
                    }
                    v
                }
            };
            let mut r: Row = row(&map, &f, a, v, out);
            if r.why == Some(W::NoFit) {
                r.note = no_fit(&map, a, l, &s, sc.wide);
            }
            if full && r.why == Some(W::GateNoOption) && let Some((g, fo)) = hof(a).and_then(|h| foe(&gates, &map, h)) && let Ok(room) = gp::room_in(g, &rules, true) {
                r.note = gf::note(&room, fo, true);
            }
            rows.push(r);
        }
    }
    let kinds: Vec<KindRow> = kinds_of(rf, mode, &sc, &rows)?;
    if full {
        let every: Vec<&'static str> = sc.all.keys().copied().collect();
        for r in rows.iter_mut().filter(|r| r.why.is_none()) {
            let have: BSet<String> = r.out.iter().map(|o| o.0.clone()).collect();
            let miss: Vec<&KindRow> = kinds.iter().filter(|k| k.kind != r.kind && !r.pool.contains(&k.kind.as_str()) && !have.contains(&k.kind)).collect();
            for k in miss {
                let w: W = kind_level(sf::target(&k.kind), &k.kind, &every, &vk).err().unwrap_or(W::NoOption);
                let v: (W, String) = said(w);
                r.out.push((k.kind.clone(), v.0, v.1));
            }
            r.out.sort();
        }
    }
    Ok(Census { mode, rows, kinds })
}

pub fn kinds_of(rf: &Rf, mode: Md, sc: &Sc, rows: &[Row]) -> Res<Vec<KindRow>> {
    let placed: BSet<String> = rows.iter().map(|r| r.kind.clone()).collect();
    let pooled: BSet<&str> = rows.iter().flat_map(|r| r.pool.iter().copied()).collect();
    let mut all: BSet<String> = packs(rf)?;
    all.extend(placed.iter().cloned());
    let mut out: Vec<KindRow> = Vec::new();
    for k in all {
        let t: Result<&'static hz::Kind, W> = match mode {
            Md::Ground | Md::Off => sp::sourced(&k),
            Md::All => sf::target(&k).map_err(|w| if w == W::NotSource { sf::out_why(&k) } else { w }),
            _ => sa::target_why(&k, mode.gated()),
        };
        let pool: bool = pooled.contains(k.as_str()) || t.is_ok_and(|t| pooled.contains(t.gyaml));
        let why: Option<W> = match (pool, t) {
            (true, _) => None,
            (false, Err(w)) => Some(w),
            (false, Ok(t)) if sp::NO_TARGET.contains(&t.gyaml) => Some(W::NoTarget),
            (false, Ok(t)) if !sc.all.contains_key(t.gyaml) => Some(if placed.contains(&k) { W::NoDonor } else { W::Unplaced }),
            (false, Ok(_)) => Some(W::NoSpot),
        };
        out.push(KindRow { kind: k, pool, why });
    }
    Ok(out)
}

pub fn counts(c: &Census) -> BTreeMap<String, String> {
    let m: &str = label(c.mode);
    let mut n: BTreeMap<String, usize> = BTreeMap::new();
    for r in &c.rows {
        *n.entry(format!("{m}.placements")).or_insert(0) += 1;
        let k: String = match r.why {
            None => format!("{m}.changeable"),
            Some(w) => format!("{m}.kept.{}", w.key()),
        };
        *n.entry(k).or_insert(0) += 1;
    }
    for r in &c.kinds {
        *n.entry(format!("{m}.kinds")).or_insert(0) += 1;
        let k: String = match r.why {
            None => format!("{m}.kinds.pool"),
            Some(w) => format!("{m}.kinds.out.{}", w.key()),
        };
        *n.entry(k).or_insert(0) += 1;
    }
    n.into_iter().map(|(k, v)| (k, v.to_string())).collect()
}

fn cell(s: &str) -> String {
    if s.contains(',') || s.contains('"') { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() }
}

pub fn csv(c: &Census) -> String {
    let mut t: String = String::from("map,file,hash,kind,changeable,pool,why,why_text,also\n");
    for r in &c.rows {
        let h: String = r.hash.map(|h| format!("{h:016x}")).unwrap_or_default();
        let why: &str = r.why.map(|w| w.key()).unwrap_or("");
        let text: &str = r.why.map(|w| w.text()).unwrap_or("");
        let also: &str = r.also.map(|w| w.key()).unwrap_or("");
        let cols: Vec<String> = vec![cell(&r.map), cell(&r.file), h, cell(&r.kind), r.why.is_none().to_string(), cell(&r.pool.join(" ")), why.to_string(), cell(text), also.to_string()];
        t.push_str(&cols.join(","));
        t.push('\n');
    }
    t
}

pub fn kinds_csv(c: &Census) -> String {
    let mut t: String = String::from("kind,in_pool,why,why_text\n");
    for r in &c.kinds {
        let why: &str = r.why.map(|w| w.key()).unwrap_or("");
        let text: &str = r.why.map(|w| w.text()).unwrap_or("");
        t.push_str(&format!("{},{},{},{}\n", cell(&r.kind), r.pool, why, cell(text)));
    }
    t
}

pub const ABOUT: &str = "Enemy randomizer replacement lookup for the All kinds mode, written by the census test. One entry per enemy placement, keyed by map file and placement hash. possible: the kinds the swap may put there. not_possible: every other enemy kind with the first rule that refuses it at that spot. A kept placement (changeable false) lists no kinds: kept_why says why nothing is placed there. The enemy gallery's entries (kinds named _Dictionary, _Dictionary_Undefeated or _Dictionary_Template) are not placeable enemies and are left out of kinds and not_possible.";
pub const GALLERY: &str = "_Dictionary";

pub fn key(r: &Row) -> String {
    format!("{}|{}", r.file, r.hash.map(|h| format!("{h:016x}")).unwrap_or_default())
}

pub fn gallery(k: &str) -> bool {
    k.contains(GALLERY)
}

pub fn lookup(c: &Census) -> Js {
    let kinds: BSet<&str> = c.kinds.iter().map(|k| k.kind.as_str()).filter(|k| !gallery(k)).collect();
    let mut ps: Vec<(String, Js)> = Vec::new();
    let mut used: Map<String, usize> = Map::new();
    for r in &c.rows {
        let base: String = key(r);
        let n: &mut usize = used.entry(base.clone()).or_insert(0);
        *n += 1;
        let k: String = if *n == 1 { base } else { format!("{base}#{n}") };
        let ch: bool = r.why.is_none();
        let not: Vec<Js> = if ch {
            r.out.iter().filter(|o| kinds.contains(o.0.as_str())).map(|o| Js::obj().with("kind", Js::Str(o.0.clone())).with("why", Js::Str(o.1.key().to_string())).with("text", Js::Str(o.2.clone()))).collect()
        } else {
            Vec::new()
        };
        let e: Js = Js::obj()
            .with("kind", Js::Str(r.kind.clone()))
            .with("changeable", Js::Bool(ch))
            .with("kept_why", Js::Str(r.why.map(|w| w.key()).unwrap_or("").to_string()))
            .with("kept_text", Js::Str(if r.note.is_empty() { r.why.map(|w| w.text()).unwrap_or("").to_string() } else { r.note.clone() }))
            .with("possible", Js::strs(r.pool.iter().copied()))
            .with("not_possible", Js::Arr(not));
        ps.push((k, e));
    }
    Js::obj().with("about", Js::Str(ABOUT.to_string())).with("mode", Js::Str(label(c.mode).to_string())).with("kinds", Js::strs(kinds.iter().copied())).with("placements", Js::Obj(ps))
}

pub fn markdown(cs: &[Census]) -> String {
    let mut t: String = String::from("# Enemy randomizer census\n\n| Mode | Placements | Changeable | Kinds in pool | Kinds out |\n|---|---|---|---|---|\n");
    for c in cs {
        let ch: usize = c.rows.iter().filter(|r| r.why.is_none()).count();
        let kp: usize = c.kinds.iter().filter(|r| r.pool).count();
        t.push_str(&format!("| {} | {} | {} | {} | {} |\n", label(c.mode), c.rows.len(), ch, kp, c.kinds.len() - kp));
    }
    for c in cs {
        let mut n: BTreeMap<W, usize> = BTreeMap::new();
        for w in c.rows.iter().filter_map(|r| r.why) {
            *n.entry(w).or_insert(0) += 1;
        }
        let mut v: Vec<(W, usize)> = n.into_iter().collect();
        v.sort_by(|x, y| y.1.cmp(&x.1).then(x.0.cmp(&y.0)));
        t.push_str(&format!("\n## {}: kept, by reason\n\n| Reason | Count | Text |\n|---|---|---|\n", label(c.mode)));
        for (w, k) in v {
            t.push_str(&format!("| {} | {k} | {} |\n", w.key(), w.text()));
        }
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf as PB;
    use std::sync::OnceLock as Once;

    fn dump() -> Option<PB> {
        let p: PB = std::env::var_os("OOTRR_ROMFS").map(PB::from)?;
        if p.is_dir() { Some(p) } else { None }
    }

    fn all() -> Option<&'static Vec<Census>> {
        static C: Once<Option<Vec<Census>>> = Once::new();
        C.get_or_init(|| {
            let root: PB = dump()?;
            let mut rf: Rf = Rf::open(&root).unwrap();
            Some(MODES.iter().map(|m| census(&mut rf, *m).unwrap()).collect())
        })
        .as_ref()
    }

    #[test]
    fn the_two_ways_of_joining_a_swap_reason_with_a_kill_room_reason() {
        let a: Result<Vec<&'static str>, W> = Ok(vec!["Enemy_Keese"]);
        let b: Result<Vec<&'static str>, W> = Ok(vec!["Enemy_Poe", "Enemy_Keese"]);
        assert_eq!(both(a.clone(), Some(b.clone())).0, Ok(vec!["Enemy_Keese", "Enemy_Poe"]));
        assert_eq!(both(Err(W::Counted), Some(b)).0, Ok(vec!["Enemy_Poe", "Enemy_Keese"]));
        assert_eq!(both(Err(W::Counted), Some(Err(W::NotWaited))), (Err(W::Counted), Some(W::NotWaited)));
        assert_eq!(both(Err(W::Counted), Some(Err(W::KeptRoom))), (Err(W::KeptRoom), Some(W::Counted)));
        assert_eq!(both(a.clone(), None), (a, None));
    }

    #[test]
    fn every_placement_has_a_pool_or_a_reason() {
        let Some(cs) = all() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        for c in cs {
            assert!(c.rows.len() > 1000, "{:?}: {} rows", c.mode, c.rows.len());
            let bad: Vec<&Row> = c.rows.iter().filter(|r| r.pool.is_empty() == r.why.is_none()).collect();
            assert!(bad.is_empty(), "{:?}: {bad:?}", c.mode);
            let ch: usize = c.rows.iter().filter(|r| r.why.is_none()).count();
            eprintln!("{:?}: {} placements, {ch} changeable", c.mode, c.rows.len());
            assert!(ch > 50, "{:?}", c.mode);
        }
    }

    #[test]
    fn the_four_shadow_temple_gibdos_in_their_coffins_stay_gibdos_in_every_mode() {
        let Some(cs) = all() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let hashes: [u64; 4] = [0x4093cb0e670d2c01, 0x9e3d5b6579caa457, 0x9d5b52febbc87f14, 0xe212915b8d50fcc7];
        for c in cs {
            for h in hashes {
                let r: &Row = c.rows.iter().find(|r| r.hash == Some(h) && r.map.starts_with("ShadowTemple")).unwrap();
                assert!(r.kind.starts_with("Enemy_Gibdo"), "{:?} {h:x}: {}", c.mode, r.kind);
                assert!(r.pool.is_empty(), "{:?} {h:x}: {:?}", c.mode, r.pool);
                if c.mode == Md::All {
                    assert_eq!(r.why, Some(W::Keep), "{h:x}");
                }
            }
        }
    }

    #[test]
    fn every_kind_is_in_the_pool_or_has_a_reason() {
        let Some(cs) = all() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        for c in cs {
            let bad: Vec<&KindRow> = c.kinds.iter().filter(|r| r.pool == r.why.is_some()).collect();
            assert!(bad.is_empty(), "{:?}: {bad:?}", c.mode);
            assert!(c.kinds.iter().filter(|r| r.pool).count() > 10, "{:?}", c.mode);
            assert!(c.kinds.iter().any(|r| r.kind == "Enemy_Bubble_Red" && r.why == Some(W::NoTarget)), "{:?}", c.mode);
        }
    }

    #[test]
    fn every_swap_of_two_builds_a_mode_is_in_its_census_pool() {
        let (Some(cs), Some(root)) = (all(), dump()) else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Rf = Rf::open(&root).unwrap();
        let none = |_p: &str| -> Option<Vec<u8>> { None };
        let mut seen: usize = 0;
        for c in cs {
            let by: Map<(String, u64), &Row> = c.rows.iter().filter_map(|r| r.hash.map(|h| ((r.map.clone(), h), r))).collect();
            for i in 0..2 {
                let seed: String = format!("census-{i}");
                let all: Vec<(crate::staging::Out, Vec<sp::Swap>)> = sp::made_as(&mut rf, &none, &seed, c.mode.share(), c.mode).unwrap();
                let mut moved: Vec<(String, u64, String)> = all.iter().flat_map(|x| x.1.iter()).map(|w| (w.map.clone(), w.hash, w.to.clone())).collect();
                if c.mode.gated() {
                    moved.extend(gp::plan_for(&seed, c.mode).unwrap().into_iter().map(|g| (g.map, g.hash, g.to)));
                }
                for (map, h, to) in moved {
                    let r: &Row = by.get(&(map.clone(), h)).unwrap_or_else(|| panic!("{:?} {seed}: {map} {h:x} is not in the census", c.mode));
                    let to: &str = crate::difficulty::tektites::plain(&to);
                    assert!(r.why.is_none() && r.pool.contains(&to), "{:?} {seed}: {map} {h:x} {} -> {to}, census {:?} {:?}", c.mode, r.kind, r.pool, r.why);
                    seen += 1;
                }
            }
        }
        eprintln!("{seen} swaps checked against the census");
        assert!(seen > 300);
    }

    #[test]
    fn the_lookup_lists_every_kind_once_per_changeable_placement_with_a_reason() {
        let Some(cs) = all() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let c: &Census = cs.iter().find(|c| c.mode == Md::All).unwrap();
        let j: Js = lookup(c);
        let kinds: Vec<&str> = j.get("kinds").and_then(|k| k.as_arr()).unwrap().iter().filter_map(|k| k.as_str()).collect();
        let ps: &[(String, Js)] = j.get("placements").and_then(|p| p.as_obj()).unwrap();
        assert_eq!(ps.len(), c.rows.len());
        let gone: usize = c.kinds.iter().filter(|k| gallery(&k.kind)).count();
        eprintln!("lookup kinds: {} of {} (gallery entries left out: {gone})", kinds.len(), c.kinds.len());
        assert!(gone > 0 && kinds.iter().all(|k| !gallery(k)) && kinds.len() + gone == c.kinds.len());
        let mut why: BTreeMap<String, usize> = BTreeMap::new();
        let mut sizes: BTreeMap<usize, usize> = BTreeMap::new();
        for ((_, e), r) in ps.iter().zip(c.rows.iter()) {
            let pos: Vec<&str> = e.get("possible").and_then(|p| p.as_arr()).unwrap().iter().filter_map(|p| p.as_str()).collect();
            assert_eq!(pos, r.pool, "{} {}", r.file, r.kind);
            let not: &[Js] = e.get("not_possible").and_then(|p| p.as_arr()).unwrap();
            if r.why == Some(W::NoFit) {
                assert!(r.note.contains(" of "), "{} {}", r.file, r.kind);
                eprintln!("no_fit|{}|{}|{}", r.map, r.kind, r.note);
            }
            if r.why.is_some() {
                assert!(pos.is_empty() && not.is_empty(), "{} {}", r.file, r.kind);
                assert!(!e.get("kept_text").and_then(|t| t.as_str()).unwrap().is_empty());
                continue;
            }
            *sizes.entry(pos.len()).or_insert(0) += 1;
            let mut got: Vec<&str> = pos.clone();
            got.push(r.kind.as_str());
            for n in not {
                let w: &str = n.get("why").and_then(|t| t.as_str()).unwrap();
                let t: &str = n.get("text").and_then(|t| t.as_str()).unwrap();
                assert!(!w.is_empty() && !t.is_empty() && w != W::NoOption.key(), "{} {} {:?}", r.file, r.kind, n.get("kind"));
                *why.entry(w.to_string()).or_insert(0) += 1;
                let nk: &str = n.get("kind").and_then(|t| t.as_str()).unwrap();
                assert!(!nk.starts_with(sp::BOSS) || w == W::Boss.key(), "{} {}: {nk} {w}", r.file, r.kind);
                got.push(nk);
            }
            got.sort();
            assert_eq!(got, kinds, "{} {}", r.file, r.kind);
        }
        eprintln!("lookup reasons: {why:?}");
        eprintln!("lookup possible sizes: {sizes:?}");
        assert!(why.get("untested").is_some_and(|n| *n > 0));
    }

    #[test]
    fn the_explainer_lets_through_exactly_the_pool_of_every_changeable_placement() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Rf = Rf::open(&root).unwrap();
        let none = |_p: &str| -> Option<Vec<u8>> { None };
        let have: Hv = &none;
        sp::need_floor(&mut rf, Md::All).unwrap();
        let sc: Sc = sp::scan(&mut rf, have, Md::All).unwrap();
        let mut uni: BSet<String> = packs(&rf).unwrap();
        uni.extend(sc.all.keys().map(|k| k.to_string()));
        let vk: BSet<String> = BSet::new();
        let mut floors: BTreeMap<String, Option<Gd>> = BTreeMap::new();
        let mut n: usize = 0;
        for f in banc(&rf).unwrap().into_iter().filter(|f| f.ends_with(BEXT) && f.starts_with(sp::SCENES) && !f.starts_with(DREAM)) {
            let Some(map) = hz::map_of(&f) else {
                continue;
            };
            if wy::map_as(&map, true).is_some() {
                continue;
            }
            let y: By = rf.read_byml(&f).unwrap();
            let acts: Vec<Nd> = y.root.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[]).iter().filter(|a| gy(a).starts_with(ENEMY)).cloned().collect();
            if acts.is_empty() {
                continue;
            }
            if !floors.contains_key(&map) {
                let g: Option<Gd> = gr::load(&mut rf, &map).unwrap();
                floors.insert(map.clone(), g);
            }
            let l: Lc = sc.local(&map);
            let van: &[Nd] = sc.vans.get(&map).map(|v| v.as_slice()).unwrap_or(&[]);
            let s: St = sc.site(&map, van, floors[&map].as_ref());
            let here: Vec<&'static str> = l.pool.kinds();
            for a in acts.iter().filter(|a| hof(a).is_some()) {
                let Ok(p) = any(&map, a, &l, &s, &sc) else {
                    continue;
                };
                let ok: Vec<&str> = uni.iter().map(|o| o.as_str()).filter(|o| spot_verdict(&map, a, &l, &s, o, &here, &vk, sc.wide).is_ok()).collect();
                assert_eq!(ok, p, "{f} {}", gy(a));
                n += 1;
            }
        }
        eprintln!("explained placements: {n}");
        assert!(n > 250);
    }

    #[test]
    fn the_untested_reason_replaces_only_the_not_yet_tried_kinds() {
        assert_eq!(untested(W::NotSource), W::Untested);
        assert_eq!(untested(W::Miniboss), W::Untested);
        assert_eq!(untested(W::Boss), W::Boss);
        assert_eq!(untested(W::GoldSkulltula), W::GoldSkulltula);
        assert_eq!(untested(W::FitWide), W::FitWide);
    }

    #[test]
    fn every_kill_room_placement_without_an_option_says_why_in_all_kinds_only() {
        let Some(cs) = all() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let gates: Vec<Gt> = gd::catalog().unwrap();
        let rules: Vec<Ru> = gd::rules().unwrap();
        let mut first: BTreeMap<&str, usize> = BTreeMap::new();
        let mut cand: BTreeMap<&str, usize> = BTreeMap::new();
        let mut by_kind: BTreeMap<(&str, String), usize> = BTreeMap::new();
        for c in cs {
            let none: usize = c.rows.iter().filter(|r| r.why == Some(W::GateNoOption)).count();
            if c.mode != Md::All {
                assert!(c.rows.iter().filter(|r| r.why == Some(W::GateNoOption)).all(|r| r.note.is_empty()), "{:?}", c.mode);
                continue;
            }
            let mut said: usize = 0;
            for r in c.rows.iter().filter(|r| r.why == Some(W::GateNoOption)) {
                let (g, f): (&Gt, &Fe) = foe(&gates, &r.map, r.hash.unwrap()).unwrap();
                let room: gp::Room = gp::room_in(g, &rules, true).unwrap();
                let w: gf::Cause = gf::cause(&room, f, true).unwrap();
                assert!(r.note.starts_with(w.text()), "{}", r.note);
                said += 1;
                *first.entry(w.key()).or_insert(0) += 1;
                *by_kind.entry((w.key(), f.kind.clone())).or_insert(0) += 1;
                for x in gf::refusals(&room, f, true) {
                    if let Some(k) = x.1 {
                        *cand.entry(k.key()).or_insert(0) += 1;
                    }
                }
            }
            assert_eq!(said, none);
            eprintln!("kill_room_no_option {none}: by first cause {first:?}; candidate refusals {cand:?}");
            eprintln!("by cause and old kind {by_kind:?}");
        }
    }

    #[test]
    fn counter_owned_lock_doors_free_only_enemies_that_no_gate_names() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Rf = Rf::open(&root).unwrap();
        let none = |_p: &str| -> Option<Vec<u8>> { None };
        let have: Hv = &none;
        sp::need_floor(&mut rf, Md::All).unwrap();
        let sc: Sc = sp::scan(&mut rf, have, Md::All).unwrap();
        let named: BSet<u64> = gd::catalog().unwrap().iter().flat_map(|g| g.foes.iter().map(|f| f.hash)).collect();
        let wait: Map<u64, ()> = crate::difficulty::swap_refs::waited(&gd::catalog().unwrap()).into_iter().map(|h| (h, ())).collect();
        let mut unheld: Vec<String> = Vec::new();
        let (mut freed, mut stays, mut doors, mut owned): (usize, usize, usize, usize) = (0, 0, 0, 0);
        let mut by_room: BTreeMap<String, usize> = BTreeMap::new();
        let mut in_gate: usize = 0;
        for (map, van) in &sc.vans {
            if wy::map_as(map, true).is_some() {
                continue;
            }
            let old: St = sa::site(van, None);
            let new: St = sc.site(map, van, None);
            for d in van.iter().filter(|a| sa::locking(a)) {
                doors += 1;
                let h: u64 = hof(d).unwrap_or(0);
                let own: bool = sc.owned.get(map).is_some_and(|s| s.contains(&h));
                owned += own as usize;
                if !own {
                    eprintln!("lock door kept: {map} {} {h:x} room {:?} at {:?}", gy(d), crate::difficulty::extras::room(d), crate::difficulty::extras::pos(d));
                }
            }
            for a in van.iter().filter(|a| gy(a).starts_with(ENEMY)) {
                let (Some(p), Some(h)) = (crate::difficulty::extras::pos(a), hof(a)) else {
                    continue;
                };
                let r: Option<i32> = crate::difficulty::extras::room(a);
                if !old.no_save(r, p) {
                    continue;
                }
                if new.no_save(r, p) {
                    stays += 1;
                    continue;
                }
                freed += 1;
                *by_room.entry(format!("{map} room {r:?}")).or_insert(0) += 1;
                if !named.contains(&h) {
                    eprintln!("freed: {map} {} {h:x} room {r:?} at {p:?}", gy(a));
                } else {
                    in_gate += 1;
                    eprintln!("freed and in a gate's foe list: {map} {} {h:x} room {r:?}", gy(a));
                    if wait.contains_key(&h) {
                        let l: Lc = sc.local(map);
                        let k: Option<W> = sa::why_kept(map, a, gy(a), &l.vanilla, &l.guard, &new, &sc.seen, sc.held.as_ref());
                        eprintln!("freed and waited on: {map} {} {h:x} kept: {k:?}", gy(a));
                        if k.is_none() {
                            unheld.push(format!("{map} {} {h:x}", gy(a)));
                        }
                    }
                }
            }
        }
        eprintln!("lock doors {doors}, counter-owned {owned}; enemies near a lock: freed {freed} (in a gate's foe list {in_gate}), still locked {stays}; by room {by_room:?}");
        assert!(unheld.is_empty(), "freed and waited on, but not kept: {unheld:?}");
        assert!(owned > 0 && freed > 0);
        assert_eq!((doors, owned), (45, 42));
        assert_eq!((freed, in_gate, stays), (87, 47, 7));
    }

    #[test]
    fn the_census_counts_are_pinned() {
        let Some(cs) = all() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut got: BTreeMap<String, String> = BTreeMap::new();
        for c in cs {
            got.extend(counts(c));
        }
        if let Ok(p) = std::env::var("OOTRR_ENEMY_CENSUS_OUT") {
            let dir: PB = PB::from(p);
            std::fs::create_dir_all(&dir).unwrap();
            for c in cs {
                std::fs::write(dir.join(format!("{}-placements.csv", label(c.mode))), csv(c)).unwrap();
                std::fs::write(dir.join(format!("{}-kinds.csv", label(c.mode))), kinds_csv(c)).unwrap();
            }
            std::fs::write(dir.join("summary.md"), markdown(cs)).unwrap();
            let a: &Census = cs.iter().find(|c| c.mode == Md::All).unwrap();
            std::fs::write(dir.join("all-lookup.json"), lookup(a).pretty()).unwrap();
        }
        crate::slice::pins::verify("enemy_census", &got);
    }
}
