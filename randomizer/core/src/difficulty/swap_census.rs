use std::collections::BTreeMap;
use std::collections::BTreeSet as BSet;
use std::collections::HashMap as Map;

use crate::byml::{Byml as By, Node as Nd};
use crate::difficulty::extras::{files as banc, gyaml as gy, EXT as BEXT, SKIP_DIR as DREAM};
use crate::difficulty::gate_data::{self as gd, Foe as Fe, Gate as Gt, Rule as Ru};
use crate::difficulty::gate_plan as gp;
use crate::difficulty::ground::{self as gr, Ground as Gd};
use crate::difficulty::horde as hz;
use crate::difficulty::swap::{self as sp, Local as Lc, Mode as Md, Scan as Sc};
use crate::difficulty::swap_any::{self as sa, Site as St};
use crate::difficulty::swap_fit as sf;
use crate::difficulty::swap_why::{self as wy, Why as W};
use crate::error::Res;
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
    names(&sa::choices(map, a, k, &l.pool, &l.guard, s, &[], wide), |o| o.0.gyaml)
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

fn row(map: &str, file: &str, a: &Nd, v: (Result<Vec<&'static str>, W>, Option<W>)) -> Row {
    let (pool, why): (Vec<&'static str>, Option<W>) = match v.0 {
        Ok(p) => (p, None),
        Err(w) => (Vec::new(), Some(w)),
    };
    Row { map: map.to_string(), file: file.to_string(), hash: hof(a), kind: gy(a).to_string(), pool, why, also: v.1 }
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
            rows.extend(acts.iter().map(|a| row(&map, &f, a, (Err(w), None))));
            continue;
        }
        if !here.contains_key(&map) {
            let floor: Option<Gd> = if mode.any_kind() { gr::load(rf, &map)? } else { None };
            here.insert(map.clone(), (sc.local(&map), floor));
        }
        let (l, floor): &(Lc, Option<Gd>) = &here[&map];
        let van: &[Nd] = sc.vans.get(&map).map(|v| v.as_slice()).unwrap_or(&[]);
        let mut s: St = sa::site(van, floor.as_ref());
        s.fit = sc.fit.as_ref();
        for a in &acts {
            let v: (Result<Vec<&'static str>, W>, Option<W>) = match (mode, hof(a)) {
                (_, None) => (Err(W::NoHash), None),
                (Md::Ground | Md::Off, _) => (ground(&map, a, l, &sc.seen), None),
                (Md::Any, _) => (any(&map, a, l, &s, &sc), None),
                (Md::Logic | Md::All, Some(h)) => both(any(&map, a, l, &s, &sc), foe(&gates, &map, h).map(|(g, f)| gp::verdict(g, f, &rules))),
            };
            rows.push(row(&map, &f, a, v));
        }
    }
    let kinds: Vec<KindRow> = kinds_of(rf, mode, &sc, &rows)?;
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
        }
        crate::slice::pins::verify("enemy_census", &got);
    }
}
