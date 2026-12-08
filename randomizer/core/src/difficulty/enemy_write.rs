use std::collections::{BTreeMap as Tree, HashMap as Map};

use crate::byml::{Byml as By, Node as Nd};
use crate::difficulty::enemy_data::{self as ed, Source as Src};
use crate::difficulty::enemy_plan::Pick;
use crate::difficulty::extras::{files, gyaml, own_body, pos, raw, room, tally, tied, EXT, KEYS, OWN, ROOM, SKIP_DIR, TIED};
use crate::difficulty::swap_ceiling::{self as sc, Wrote};
use crate::difficulty::swap_plando::Entry;
use crate::difficulty::{copies, horde, leevers, tektites, wake};
use crate::error::{Error as E, Res};
use crate::placement::hash_of;
use crate::qol::Have;
use crate::romfs::Romfs;
use crate::staging::{Out, BANC_DICT};
use crate::zs;

pub const BANC: &str = "Banc/";
pub const LEEVER: &str = leevers::SMALL_CLASS;
pub const EXTRA_KEYS: &[&str] = &["Presence", "IsPhysicsStable"];
pub const PLACE_KEYS: &[&str] = &["BottomOfTheWell", "CustomPerceptionRange", "SpJumpOut", "ApperMinHeightLimit", "Territory"];
pub const LINK_KEYS: &[&str] = &["Links", "Rails", "Name", "Presence"];
pub const LINKED: &str = "copied from a linked placement without its links (unproven)";
pub const NOTE: &str = "Enemy randomizer: one plan per seed, made from the enemy data alone, changes the kind of the enemies the data lets change, each only where its kind fits. The item logic asks for what kills the new kinds in every room whose door or chest waits on them. Experimental, not yet played in the game.";

type Shapes = Map<String, (Vec<(String, Nd)>, bool)>;

#[derive(Clone, Debug)]
pub struct Written {
    pub outs: Vec<Out>,
    pub leevers: bool,
    pub linked: Vec<String>,
}

pub struct Scan {
    pub seen: Map<u64, u32>,
    pub every: Vec<Nd>,
}

pub fn pack(g: &str) -> String {
    format!("Pack/Actor/{g}.pack.zs")
}

pub fn origin(g: &str) -> String {
    let base: Option<&str> = ed::data().ok().and_then(|d| d.kind(g)).filter(|k| k.source == Src::Custom).and_then(|k| k.base.as_deref());
    base.unwrap_or_else(|| copies::origin(g)).to_string()
}

pub fn params(a: &Nd) -> Option<Vec<(String, Nd)>> {
    match a.get("Dynamic") {
        None => Some(Vec::new()),
        Some(Nd::Map(d)) => Some(d.iter().filter(|e| !horde::DROP_KEYS.iter().any(|x| e.0.contains(x)) && !PLACE_KEYS.iter().any(|x| e.0.contains(x))).cloned().collect()),
        Some(_) => None,
    }
}

pub fn extra_keys(a: &Nd) -> usize {
    match a {
        Nd::Map(m) => m.iter().filter(|e| !horde::TEMPLATE_KEYS.contains(&e.0.as_str())).count(),
        _ => usize::MAX,
    }
}

pub fn shape(a: &Nd) -> Option<Vec<(String, Nd)>> {
    let Nd::Map(m) = a else {
        return None;
    };
    if !m.iter().all(|e| horde::TEMPLATE_KEYS.contains(&e.0.as_str())) {
        return None;
    }
    match a.get("Dynamic") {
        None => Some(Vec::new()),
        Some(Nd::Map(d)) => Some(d.iter().filter(|e| !horde::DROP_KEYS.iter().any(|x| e.0.contains(x))).cloned().collect()),
        Some(_) => None,
    }
}

pub fn free(a: &Nd, seen: &Map<u64, u32>) -> bool {
    let (Nd::Map(m), Some(h)) = (a, hash_of(a)) else {
        return false;
    };
    m.iter().all(|e| KEYS.contains(&e.0.as_str()) || EXTRA_KEYS.contains(&e.0.as_str())) && own_body(a, h) && !tied(a) && seen.get(&h) == Some(&OWN) && pos(a).is_some()
}

pub fn loose(s: Vec<(String, Nd)>) -> Vec<(String, Nd)> {
    s.into_iter().filter(|e| !PLACE_KEYS.iter().any(|x| e.0.contains(x))).collect()
}

pub fn donor_for<'a>(every: &'a [Nd], seen: &Map<u64, u32>, g: &str) -> Option<(Vec<(String, Nd)>, Option<&'a Nd>)> {
    if let Some(s) = copies::shape(g) {
        return Some((s, None));
    }
    let o: String = origin(g);
    let mut first: Option<((u8, usize), &Nd, Vec<(String, Nd)>)> = None;
    for a in every.iter().filter(|a| gyaml(a) == o) {
        let Some(s) = shape(a) else {
            continue;
        };
        let rank: (u8, usize) = (if free(a, seen) { 0 } else { 1 }, s.len());
        if first.as_ref().is_none_or(|b| rank < b.0) {
            first = Some((rank, a, s));
        }
    }
    if let Some((_, a, s)) = first {
        return Some((loose(s), Some(a)));
    }
    let mut best: Option<((u8, usize, usize), &Nd, Vec<(String, Nd)>)> = None;
    for a in every.iter().filter(|a| gyaml(a) == o) {
        let Some(s) = params(a) else {
            continue;
        };
        let rank: (u8, usize, usize) = (if free(a, seen) { 0 } else { 1 }, extra_keys(a), s.len());
        if best.as_ref().is_none_or(|b| rank < b.0) {
            best = Some((rank, a, s));
        }
    }
    best.map(|b| (b.2, Some(b.1)))
}

pub fn shape_for(every: &[Nd], seen: &Map<u64, u32>, g: &str) -> Option<Vec<(String, Nd)>> {
    donor_for(every, seen, g).map(|x| x.0)
}

pub fn linked(a: &Nd) -> bool {
    LINK_KEYS.iter().any(|k| match a.get(k) {
        None => false,
        Some(Nd::Arr(v)) => !v.is_empty(),
        Some(_) => true,
    })
}

pub fn carry(a: &Nd, n: &mut Nd) {
    let kept: Vec<(String, Nd)> = match a.get("Dynamic") {
        Some(Nd::Map(old)) => old.iter().filter(|e| TIED.iter().any(|t| e.0.contains(t))).cloned().collect(),
        _ => Vec::new(),
    };
    if kept.is_empty() {
        return;
    }
    let mut d: Vec<(String, Nd)> = match n.get("Dynamic") {
        Some(Nd::Map(d)) => d.iter().filter(|e| !kept.iter().any(|k| k.0 == e.0)).cloned().collect(),
        _ => Vec::new(),
    };
    d.extend(kept);
    d.sort_by(|x, y| x.0.cmp(&y.0));
    n.set("Dynamic", Nd::Map(d));
}

pub fn woken(a: &mut Nd) {
    let mut d: Vec<(String, Nd)> = match a.get("Dynamic") {
        Some(Nd::Map(d)) => d.iter().filter(|e| e.0 != wake::KEY).cloned().collect(),
        _ => Vec::new(),
    };
    d.push((wake::KEY.to_string(), Nd::Bool(true)));
    d.sort_by(|x, y| x.0.cmp(&y.0));
    a.set("Dynamic", Nd::Map(d));
}

pub fn swapped(a: &Nd, g: &str, shape: &[(String, Nd)]) -> Nd {
    let mut n: Nd = a.clone();
    n.set("Gyaml", Nd::Str(g.to_string()));
    let mut d: Vec<(String, Nd)> = shape.iter().filter(|e| e.0 != ROOM).cloned().collect();
    if let Some(r) = room(a) {
        d.push((ROOM.to_string(), Nd::I32(r)));
        d.sort_by(|x, y| x.0.cmp(&y.0));
    }
    if d.is_empty() {
        n.remove("Dynamic");
    } else {
        n.set("Dynamic", Nd::Map(d));
    }
    n
}

pub fn raise(a: &Nd, n: &mut Nd, g: &str) {
    let (Some(h), Some(p)) = (hash_of(a), pos(n)) else {
        return;
    };
    let Some(y) = ed::data().ok().and_then(|d| d.ground_y(g, h, f64::from(p[1]))) else {
        return;
    };
    n.set("Translate", Nd::Arr(vec![Nd::F32(p[0]), Nd::F32(y as f32), Nd::F32(p[2])]));
}

pub fn generic(a: &Nd, g: &str, shape: &[(String, Nd)]) -> Nd {
    let mut n: Nd = swapped(a, g, shape);
    carry(a, &mut n);
    raise(a, &mut n, g);
    if g == horde::wake_kind() {
        woken(&mut n);
    }
    n
}

fn gap(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2]).hypot(a[1] - b[1])
}

pub fn room_near(van: &[Nd], h: Option<u64>, p: [f32; 3]) -> Option<i32> {
    van.iter().filter(|x| hash_of(x) != h).filter_map(|x| Some((room(x)?, gap(pos(x)?, p)))).min_by(|x, y| x.1.total_cmp(&y.1)).map(|x| x.0)
}

pub fn moved(n: &mut Nd, e: &Entry) {
    if let Some(p) = e.at {
        n.set("Translate", Nd::Arr(p.iter().map(|v| Nd::F32(*v)).collect()));
    }
    if let Some(r) = e.radians() {
        n.set("Rotate", Nd::Arr(vec![Nd::F32(0.0), Nd::F32(r), Nd::F32(0.0)]));
    }
}

fn donor_file(f: &str) -> bool {
    f.ends_with(EXT) && f.starts_with(BANC) && !f.starts_with(SKIP_DIR) && horde::map_of(f).is_some_and(|m| !horde::SKIP_PREFIX.iter().any(|p| m.starts_with(p)))
}

pub fn scan(rf: &mut Romfs, have: Have, kinds: &[&str]) -> Res<Scan> {
    let want: Vec<String> = kinds.iter().map(|g| origin(g)).collect();
    let mut seen: Map<u64, u32> = Map::new();
    let mut every: Vec<Nd> = Vec::new();
    for f in files(rf)? {
        let y: By = By::parse(&raw(rf, have, &f)?.0)?;
        tally(&y.root, &mut seen);
        if !donor_file(&f) {
            continue;
        }
        let v: By = if have(&f).is_some() { rf.read_byml(&f)? } else { y };
        every.extend(v.root.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[]).iter().filter(|a| want.iter().any(|w| w == gyaml(a))).cloned());
    }
    Ok(Scan { seen, every })
}

fn shapes(rf: &Romfs, s: &Scan, picks: &[Pick]) -> Res<Shapes> {
    let mut m: Shapes = Map::new();
    for p in picks {
        if m.contains_key(&p.to) {
            continue;
        }
        let o: String = origin(&p.to);
        if !rf.has(&pack(&o))? {
            return Err(E::Msg(format!("enemy write: {}: {} cannot be placed, the game files have no {}", p.id, p.to, pack(&o))));
        }
        let (sh, d): (Vec<(String, Nd)>, Option<&Nd>) = donor_for(&s.every, &s.seen, &p.to).ok_or_else(|| E::Msg(format!("enemy write: {}: {} cannot be placed, no placement of {o} in the game files has parameters to copy", p.id, p.to)))?;
        m.insert(p.to.clone(), (sh, d.is_some_and(linked)));
    }
    Ok(m)
}

fn in_file(id: &str, f: &str) -> bool {
    match id.split_once('/') {
        None => true,
        Some((_, stem)) => f.rsplit('/').next().and_then(|n| n.strip_suffix(EXT)) == Some(stem),
    }
}

fn built(a: &Nd, p: &Pick, sh: &Shapes) -> Res<Nd> {
    let was: &str = tektites::plain(gyaml(a));
    if was != p.from {
        return Err(E::Msg(format!("enemy write: {}: the map file has {was} here and the plan says {}", p.id, p.from)));
    }
    let (s, _): &(Vec<(String, Nd)>, bool) = sh.get(&p.to).ok_or_else(|| E::Msg(format!("enemy write: {}: no parameters for {}", p.id, p.to)))?;
    Ok(generic(a, &p.to, s))
}

pub fn staged(rf: &mut Romfs, have: Have, picks: &[Pick]) -> Res<(Vec<(Out, Vec<Wrote>)>, Vec<String>)> {
    if picks.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let mut ids: Vec<&str> = picks.iter().map(|p| p.id.as_str()).collect();
    ids.sort();
    if let Some(w) = ids.windows(2).find(|w| w[0] == w[1]) {
        return Err(E::Msg(format!("enemy write: two picks for the placement {}", w[0])));
    }
    if let Some(p) = picks.iter().find(|p| p.hash == 0) {
        return Err(E::Msg(format!("enemy write: {}: the placement has no hash", p.id)));
    }
    let kinds: Vec<&str> = picks.iter().map(|p| p.to.as_str()).collect();
    let s: Scan = scan(rf, have, &kinds)?;
    let sh: Shapes = shapes(rf, &s, picks)?;
    let mut by: Tree<&str, Vec<&Pick>> = Tree::new();
    for p in picks {
        by.entry(p.map.as_str()).or_default().push(p);
    }
    let list: Vec<String> = files(rf)?;
    let mut all: Vec<(Out, Vec<Wrote>)> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    for (map, ps) in by {
        let dir: String = format!("{BANC}{map}/");
        let fs: Vec<&String> = list.iter().filter(|f| f.starts_with(&dir) && f.ends_with(EXT)).collect();
        if fs.is_empty() {
            return Err(E::Msg(format!("enemy write: the game files have no map files under {dir}")));
        }
        let mut done: Vec<&str> = Vec::new();
        for f in fs {
            let (b, id): (Vec<u8>, Option<u32>) = raw(rf, have, f)?;
            let mut y: By = By::parse(&b)?;
            let Some(acts) = y.root.get_mut("Actors").and_then(|l| l.as_arr_mut()) else {
                continue;
            };
            let mut sw: Vec<Wrote> = Vec::new();
            for a in acts.iter_mut() {
                let Some(h) = hash_of(a) else {
                    continue;
                };
                let Some(p) = ps.iter().find(|p| p.hash == h && in_file(&p.id, f)) else {
                    continue;
                };
                *a = built(a, p, &sh)?;
                done.push(p.id.as_str());
                sw.push(Wrote { file: f.to_string(), pick: (*p).clone() });
                if sh.get(&p.to).is_some_and(|x| x.1) {
                    notes.push(format!("Enemy randomizer: {map} {:016x}: {} -> {}: {LINKED}", p.hash, p.from, p.to));
                }
            }
            if !sw.is_empty() {
                let new: Vec<u8> = y.write()?;
                all.push((Out { path: f.to_string(), old: b.len(), new: new.len(), z: zs::compress_raw(&new, Some(id.unwrap_or(BANC_DICT)))? }, sw));
            }
        }
        if let Some(p) = ps.iter().find(|p| done.iter().filter(|d| **d == p.id.as_str()).count() != 1) {
            return Err(E::Msg(format!("enemy write: {}: the placement is not in the staged map files of {map} once", p.id)));
        }
    }
    Ok((all, notes))
}

pub fn write(rf: &mut Romfs, have: Have, picks: &[Pick]) -> Res<Written> {
    let (all, linked): (Vec<(Out, Vec<Wrote>)>, Vec<String>) = staged(rf, have, picks)?;
    let mut outs: Vec<Out> = sc::fix(rf, have, all)?;
    let woke: bool = picks.iter().any(|p| p.to == horde::wake_kind());
    if woke && !outs.iter().any(|o| o.path == wake::PACK) && !wake::done(rf, have)? {
        outs.push(wake::stage(rf, have)?);
    }
    Ok(Written { outs, leevers: picks.iter().any(|p| p.to == LEEVER), linked })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::enemy_plan as plan;
    use crate::difficulty::swap_mix::Mix;
    use crate::difficulty::swap_plando::parse;

    fn game() -> Option<Romfs> {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            eprintln!("OOTRR_ROMFS is not set: this game-file test is skipped");
            return None;
        };
        Some(Romfs::open(std::path::Path::new(&root)).unwrap())
    }

    fn none(_: &str) -> Option<Vec<u8>> {
        None
    }

    fn rot(a: &Nd) -> Option<Vec<f32>> {
        a.get("Rotate").and_then(|r| r.as_arr()).map(|r| r.iter().filter_map(|x| if let Nd::F32(f) = x { Some(*f) } else { None }).collect())
    }

    fn vanilla(rf: &mut Romfs, p: &Pick) -> Nd {
        for f in files(rf).unwrap().iter().filter(|f| f.starts_with(&format!("{BANC}{}/", p.map)) && f.ends_with(EXT) && in_file(&p.id, f)) {
            let y: By = rf.read_byml(f).unwrap();
            if let Some(a) = y.root.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[]).iter().find(|a| hash_of(a) == Some(p.hash)) {
                return a.clone();
            }
        }
        panic!("{} is not in the game files", p.id);
    }

    fn found(rf: &mut Romfs, outs: &[Out], p: &Pick) -> Vec<Nd> {
        let mut v: Vec<Nd> = Vec::new();
        for o in outs.iter().filter(|o| o.path.ends_with(EXT) && o.path.starts_with(&format!("{BANC}{}/", p.map)) && in_file(&p.id, &o.path)) {
            let y: By = By::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            v.extend(y.root.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[]).iter().filter(|a| hash_of(a) == Some(p.hash)).cloned());
        }
        v
    }

    fn pick_of(id: &str, to: &str) -> Pick {
        let p: &ed::Placement = ed::data().unwrap().placement(id).unwrap();
        Pick { id: p.id.clone(), map: p.map.clone(), hash: p.hash.unwrap(), from: p.kind.clone(), to: to.to_string() }
    }

    #[test]
    fn every_placeable_kind_has_a_writable_donor_in_the_game_files() {
        let Some(mut rf) = game() else {
            return;
        };
        let d: &ed::Data = ed::data().unwrap();
        let kinds: Vec<&str> = d.placeable().iter().map(|k| k.id.as_str()).collect();
        let s: Scan = scan(&mut rf, &none, &kinds).unwrap();
        let mut rows: Vec<String> = vec!["| Kind | Origin | Donors | Linked donor | Shape keys |".to_string(), "|---|---|---|---|---|".to_string()];
        let mut bad: Vec<String> = Vec::new();
        for g in &kinds {
            let o: String = origin(g);
            let n: usize = s.every.iter().filter(|a| gyaml(a) == o).count();
            let has: bool = rf.has(&pack(&o)).unwrap();
            let got: Option<(Vec<(String, Nd)>, Option<&Nd>)> = donor_for(&s.every, &s.seen, g);
            if !has || got.is_none() {
                bad.push(format!("{g}: pack {has}, donor {}", got.is_some()));
            }
            let (keys, ln): (Vec<String>, bool) = got.map(|x| (x.0.into_iter().map(|e| e.0).collect(), x.1.is_some_and(linked))).unwrap_or_default();
            rows.push(format!("| {g} | {o} | {n} | {ln} | {} |", keys.join(" ")));
        }
        println!("{} placeable kinds, {} without a pack or a donor\n{}", kinds.len(), bad.len(), rows.join("\n"));
        assert!(bad.is_empty(), "{bad:?}");
        assert!(!kinds.is_empty());
        let sh: Shapes = shapes(&rf, &s, &kinds.iter().map(|g| Pick { id: "x".to_string(), map: "M".to_string(), hash: 1, from: "Enemy_Keese".to_string(), to: g.to_string() }).collect::<Vec<Pick>>()).unwrap();
        assert_eq!(sh.len(), kinds.len());
    }

    #[test]
    fn a_pick_with_no_pack_or_no_donor_fails_the_build_and_is_never_skipped() {
        let Some(mut rf) = game() else {
            return;
        };
        let d: &ed::Data = ed::data().unwrap();
        let p: &ed::Placement = d.placements.iter().find(|p| p.scope == ed::Scope::Enemy && p.source == Src::Vanilla && p.kind == "Enemy_Keese").unwrap();
        let mut pick: Pick = pick_of(&p.id, "Enemy_Stalfos");
        pick.to = "Enemy_Not_A_Kind".to_string();
        let e: String = format!("{}", write(&mut rf, &none, std::slice::from_ref(&pick)).unwrap_err());
        println!("{e}");
        assert!(e.contains("Enemy_Not_A_Kind") && e.contains("cannot be placed"), "{e}");
        let mut again: Pick = pick_of(&p.id, "Enemy_Stalfos");
        again.hash = 0x1234;
        let e: String = format!("{}", write(&mut rf, &none, &[again.clone()]).unwrap_err());
        println!("{e}");
        assert!(e.contains("not in the staged map files"), "{e}");
        let mut wrong: Pick = pick_of(&p.id, "Enemy_Stalfos");
        wrong.from = "Enemy_Poe".to_string();
        let e: String = format!("{}", write(&mut rf, &none, &[wrong]).unwrap_err());
        println!("{e}");
        assert!(e.contains("the plan says"), "{e}");
        let dup: Pick = pick_of(&p.id, "Enemy_Stalfos");
        assert!(write(&mut rf, &none, &[dup.clone(), dup]).is_err());
        assert!(write(&mut rf, &none, &[]).unwrap().outs.is_empty());
    }

    #[test]
    fn every_pick_of_three_seeds_is_in_the_staged_maps_once() {
        let Some(mut rf) = game() else {
            return;
        };
        let d: &ed::Data = ed::data().unwrap();
        for i in 0..3 {
            let picks: Vec<Pick> = plan::plan(&format!("census-{i}"), Mix::PureRandom, d, &[]).unwrap();
            let w: Written = write(&mut rf, &none, &picks).unwrap();
            let maps: std::collections::BTreeSet<&str> = picks.iter().map(|p| p.map.as_str()).collect();
            println!("census-{i}: {} picks in {} maps, {} files written, leevers {}, linked donors {}", picks.len(), maps.len(), w.outs.iter().filter(|o| o.path.ends_with(EXT)).count(), w.leevers, w.linked.len());
            assert!(picks.len() > 100, "{}", picks.len());
            let mut bad: Vec<String> = Vec::new();
            for p in &picks {
                let v: Vec<Nd> = found(&mut rf, &w.outs, p);
                if v.len() != 1 || gyaml(&v[0]) != p.to || hash_of(&v[0]) != Some(p.hash) {
                    bad.push(format!("{}: {} actors, first {:?}", p.id, v.len(), v.first().map(gyaml)));
                }
            }
            assert!(bad.is_empty(), "{} of {}: {:#?}", bad.len(), picks.len(), &bad[..bad.len().min(10)]);
            assert_eq!(w.leevers, picks.iter().any(|p| p.to == LEEVER));
            let mut stray: Vec<String> = Vec::new();
            for o in w.outs.iter().filter(|o| o.path.ends_with(EXT)) {
                let new: By = By::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
                let old: By = rf.read_byml(&o.path).unwrap();
                let was: &[Nd] = old.root.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[]);
                for a in new.root.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[]) {
                    let h: Option<u64> = hash_of(a);
                    let mine: bool = picks.iter().any(|p| Some(p.hash) == h && p.map == o.path.split('/').nth(1).unwrap_or(""));
                    if !was.contains(a) && !mine && gyaml(a) != "Area" {
                        stray.push(format!("{}: {:?} {}", o.path, h, gyaml(a)));
                    }
                }
            }
            assert!(stray.is_empty(), "{stray:#?}");
            let again: Written = write(&mut rf, &none, &picks).unwrap();
            assert_eq!(again.outs.len(), w.outs.len());
            assert!(again.outs.iter().zip(w.outs.iter()).all(|(a, b)| a.path == b.path && a.z == b.z), "the same picks write the same files");
        }
    }

    #[test]
    fn moved_sets_the_point_and_the_yaw_in_radians_and_nothing_else() {
        let a: Nd = Nd::Map(vec![("Gyaml".to_string(), Nd::Str("Enemy_Keese".to_string())), ("Rotate".to_string(), Nd::Arr(vec![Nd::F32(1.0), Nd::F32(2.0), Nd::F32(3.0)])), ("Translate".to_string(), Nd::Arr(vec![Nd::F32(1.0), Nd::F32(2.0), Nd::F32(3.0)]))]);
        let mut n: Nd = a.clone();
        moved(&mut n, &parse("M:1=Enemy_Keese").unwrap());
        assert_eq!(n, a);
        moved(&mut n, &parse("M:1=Enemy_Keese @ 4, 5, 6, 90").unwrap());
        assert_eq!(pos(&n), Some([4.0, 5.0, 6.0]));
        assert_eq!(rot(&n), Some(vec![0.0, 90f32.to_radians(), 0.0]));
    }

    fn donor(h: u64) -> Nd {
        let p: &ed::Placement = ed::data().unwrap().by_hash(h).unwrap();
        let at: Vec<Nd> = p.pos.iter().map(|v| Nd::F32(*v as f32)).collect();
        Nd::Map(vec![("Gyaml".to_string(), Nd::Str(p.kind.clone())), ("Hash".to_string(), Nd::U64(h)), ("Translate".to_string(), Nd::Arr(at))])
    }

    #[test]
    fn a_kind_seen_sunk_at_a_ground_spot_stands_its_ground_lift_above_the_floor_and_is_never_lowered() {
        let rows: [(u64, &str, f32); 4] = [(0x296b_ca07_20ab_2c6f, "Enemy_Biri", 1.0), (0xd9dd_527f_edcf_e892, "Enemy_Tailpasaran", 0.3), (0x9e5c_61dc_d64f_5e7c, "Enemy_Biri", 0.0), (0x296b_ca07_20ab_2c6f, "Enemy_Stalfos", 0.0)];
        for (h, g, up) in rows {
            let a: Nd = donor(h);
            let n: Nd = generic(&a, g, &[]);
            let (was, now): ([f32; 3], [f32; 3]) = (pos(&a).unwrap(), pos(&n).unwrap());
            println!("{h:016x} {} -> {g}: y {} -> {}", gyaml(&a), was[1], now[1]);
            assert_eq!((now[0], now[2]), (was[0], was[2]));
            assert!(now[1] >= was[1] + up - 1e-3, "{h:x} {g}: {} -> {}", was[1], now[1]);
            if up == 0.0 {
                assert_eq!(now[1], was[1], "{h:x} {g}");
            }
        }
    }

    #[test]
    fn a_kind_takes_its_own_donor_parameters_and_keeps_the_spot() {
        let a: Nd = Nd::Map(vec![("Dynamic".to_string(), Nd::Map(vec![(ROOM.to_string(), Nd::I32(4))])), ("Gyaml".to_string(), Nd::Str("Enemy_Keese".to_string())), ("Hash".to_string(), Nd::U64(3)), ("Translate".to_string(), Nd::Arr(vec![Nd::F32(1.0), Nd::F32(2.0), Nd::F32(3.0)]))]);
        let donor: Nd = Nd::Map(vec![("Dynamic".to_string(), Nd::Map(vec![("Own".to_string(), Nd::I32(1))])), ("Gyaml".to_string(), Nd::Str("Enemy_Moblin".to_string())), ("Hash".to_string(), Nd::U64(5))]);
        let s: Vec<(String, Nd)> = shape_for(&[donor.clone()], &Map::new(), "Enemy_Moblin").unwrap();
        let n: Nd = generic(&a, "Enemy_Moblin", &s);
        assert_eq!(gyaml(&n), "Enemy_Moblin");
        assert_eq!((hash_of(&n), pos(&n)), (Some(3), Some([1.0, 2.0, 3.0])));
        assert_eq!(n.get("Dynamic").and_then(|d| d.get("Own")), Some(&Nd::I32(1)));
        assert_eq!(room(&n), Some(4));
        assert!(shape_for(&[], &Map::new(), "Enemy_Moblin").is_none());
        let mut linked: Nd = donor.clone();
        linked.set("Links", Nd::Arr(Vec::new()));
        linked.set("Dynamic", Nd::Map(vec![("Drop__DropActor".to_string(), Nd::I32(2)), ("Own".to_string(), Nd::I32(7)), ("Territory".to_string(), Nd::I32(3))]));
        assert_eq!(shape_for(&[linked.clone()], &Map::new(), "Enemy_Moblin"), Some(vec![("Own".to_string(), Nd::I32(7))]));
        assert_eq!(shape_for(&[linked, donor], &Map::new(), "Enemy_Moblin"), Some(vec![("Own".to_string(), Nd::I32(1))]));
    }

    #[test]
    fn the_old_kinds_tied_keys_stay_with_the_placement() {
        let a: Nd = Nd::Map(vec![("Dynamic".to_string(), Nd::Map(vec![("Drop__DropTable".to_string(), Nd::Str("T".to_string())), ("Event".to_string(), Nd::I32(1)), ("Old".to_string(), Nd::I32(5))])), ("Gyaml".to_string(), Nd::Str("Enemy_Keese".to_string())), ("Hash".to_string(), Nd::U64(3))]);
        let n: Nd = generic(&a, "Enemy_Moblin", &[("Own".to_string(), Nd::I32(1))]);
        let d: Vec<&str> = match n.get("Dynamic") {
            Some(Nd::Map(d)) => d.iter().map(|e| e.0.as_str()).collect(),
            _ => Vec::new(),
        };
        assert_eq!(d, vec!["Drop__DropTable", "Event", "Own"]);
        let k: Nd = generic(&a, horde::wake_kind(), &[]);
        assert_eq!(k.get("Dynamic").and_then(|d| d.get(wake::KEY)), Some(&Nd::Bool(true)));
    }

    #[test]
    fn a_donor_with_links_rails_a_name_or_presence_is_marked_linked() {
        let plain: Nd = Nd::Map(vec![("Dynamic".to_string(), Nd::Map(vec![("Own".to_string(), Nd::I32(1))])), ("Gyaml".to_string(), Nd::Str("Enemy_Moblin".to_string())), ("Hash".to_string(), Nd::U64(5))]);
        assert!(!linked(&plain));
        let mut empty: Nd = plain.clone();
        empty.set("Links", Nd::Arr(Vec::new()));
        assert!(!linked(&empty));
        for k in LINK_KEYS {
            let mut x: Nd = plain.clone();
            x.set(k, if *k == "Name" { Nd::Str("n".to_string()) } else { Nd::Arr(vec![Nd::I32(1)]) });
            assert!(linked(&x), "{k}");
            let (_, d): (Vec<(String, Nd)>, Option<&Nd>) = donor_for(std::slice::from_ref(&x), &Map::new(), "Enemy_Moblin").unwrap();
            assert!(d.is_some_and(linked), "{k}");
            let both: Vec<Nd> = vec![x.clone(), plain.clone()];
            let (_, d): (Vec<(String, Nd)>, Option<&Nd>) = donor_for(&both, &Map::new(), "Enemy_Moblin").unwrap();
            assert!(!d.is_some_and(linked), "{k}: an unlinked placement is copied first");
        }
    }

    #[test]
    fn four_picks_come_out_as_the_named_kind_at_the_same_spot_and_nothing_else_changes() {
        let Some(mut rf) = game() else {
            return;
        };
        let d: &ed::Data = ed::data().unwrap();
        let wall: &ed::Placement = d
            .placements
            .iter()
            .find(|p| p.scope == ed::Scope::Enemy && p.source == Src::Vanilla && p.kind == "Enemy_Keese" && p.can_be_swapped && d.kind("Enemy_Skullwalltula").is_some_and(|k| ed::fits(k, p)))
            .expect("a Keese place a Skullwalltula fits");
        let picks: Vec<Pick> = vec![
            pick_of("2f912e65996ce773", "Enemy_Keese"),
            pick_of("174b4ee636f68a3b", "Enemy_Wolfos"),
            pick_of("16bf797c856ddcc9", "Enemy_Stalfos"),
            pick_of(&wall.id, "Enemy_Skullwalltula"),
        ];
        let w: Written = write(&mut rf, &none, &picks).unwrap();
        println!("{} files, linked: {:#?}", w.outs.len(), w.linked);
        for p in &picks {
            let v: Vec<Nd> = found(&mut rf, &w.outs, p);
            assert_eq!(v.len(), 1, "{}", p.id);
            assert_eq!(gyaml(&v[0]), p.to, "{}", p.id);
            let old: Nd = vanilla(&mut rf, p);
            let (a, b): ([f32; 3], [f32; 3]) = (pos(&old).unwrap(), pos(&v[0]).unwrap());
            assert!(a[0] == b[0] && a[2] == b[2], "{}: {a:?} -> {b:?}", p.id);
            if p.to == "Enemy_Skullwalltula" {
                assert_eq!((pos(&old), rot(&old)), (pos(&v[0]), rot(&v[0])), "{}", p.id);
            }
        }
        let mut changed: Vec<u64> = Vec::new();
        for o in w.outs.iter().filter(|o| o.path.ends_with(EXT)) {
            let old: By = rf.read_byml(&o.path).unwrap();
            let new: By = By::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            let (b, a): (&[Nd], &[Nd]) = (old.root.get("Actors").unwrap().as_arr().unwrap(), new.root.get("Actors").unwrap().as_arr().unwrap());
            assert_eq!(b.len(), a.len(), "{}", o.path);
            changed.extend(b.iter().zip(a.iter()).filter(|(x, y)| x != y).filter_map(|(x, _)| hash_of(x)));
        }
        changed.sort();
        let mut want: Vec<u64> = picks.iter().filter(|p| p.from != p.to).map(|p| p.hash).collect();
        want.sort();
        let same: Vec<u64> = picks.iter().filter(|p| p.from == p.to).map(|p| p.hash).collect();
        assert!(changed.iter().all(|h| want.contains(h) || same.contains(h)), "{changed:?}");
        assert!(want.iter().all(|h| changed.contains(h)), "{changed:?} {want:?}");
        assert!(w.outs.iter().all(|o| o.path.ends_with(EXT)), "no pack or graph without a Wallmaster or a knight");
    }

    #[test]
    fn a_silver_knuckle_pick_wakes_and_stages_the_wake_pack_once_and_a_leever_gate_sets_the_flag() {
        let Some(mut rf) = game() else {
            return;
        };
        let d: &ed::Data = ed::data().unwrap();
        let from: &ed::Placement = d.placements.iter().find(|p| p.scope == ed::Scope::Enemy && p.source == Src::Vanilla && p.kind == "Enemy_Keese" && p.can_be_swapped).unwrap();
        let w: Written = write(&mut rf, &none, &[pick_of(&from.id, horde::wake_kind())]).unwrap();
        assert!(!w.leevers);
        assert_eq!(w.outs.iter().filter(|o| o.path == wake::PACK).count(), 1);
        let n: Vec<Nd> = found(&mut rf, &w.outs, &pick_of(&from.id, horde::wake_kind()));
        assert_eq!(n[0].get("Dynamic").and_then(|x| x.get(wake::KEY)), Some(&Nd::Bool(true)));
        let l: Written = write(&mut rf, &none, &[pick_of(&from.id, LEEVER)]).unwrap();
        assert!(l.leevers);
        assert!(l.outs.iter().all(|o| o.path != wake::PACK));
    }
}
