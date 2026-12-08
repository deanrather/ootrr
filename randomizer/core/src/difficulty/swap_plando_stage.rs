use std::collections::HashMap as Map;

use crate::byml::{Byml, Node};
use crate::difficulty::extras::{files, gyaml, pos, raw, room, EXT};
use crate::difficulty::gate_plan::Change;
use crate::difficulty::gate_scan;
use crate::difficulty::gate_swap;
use crate::difficulty::gate_kills;
use crate::difficulty::ground::{self, Ground};
use crate::difficulty::horde::{self, Class, Kind};
use crate::difficulty::swap::{self, Local, Mode, Pool, Scan, Swap};
use crate::difficulty::swap_any::{self as sa, Fit, Site};
use crate::difficulty::swap_ceiling;
use crate::difficulty::swap_fit as sf;
use crate::difficulty::swap_plando::Entry;
use crate::difficulty::swap_refs as sr;
use crate::difficulty::swap_rules;
use crate::difficulty::swap_skull as sk;
use crate::difficulty::swap_why::Why as W;
use crate::difficulty::wake;
use crate::error::{Error as E, Res};
use crate::placement::hash_of;
use crate::qol::Have;
use crate::romfs::Romfs;
use crate::staging::{Out, BANC_DICT};
use crate::zs;

pub const NEUTRAL: Kind = Kind { gyaml: "", class: Class::Flat, fun: 0, lift: 0.0, group: 0, away: false };
const ONE: &str = "one";
pub const LINK_KEYS: &[&str] = &["Links", "Rails", "Name", "Presence"];
pub const LINKED: &str = "copied from a linked placement without its links (unproven)";
pub const FIT: &str = "forced past fit: the kill room's fit rules refuse this kind at this spot";

pub fn target(g: &str) -> Option<Kind> {
    sf::target(g).ok().copied().or_else(|| gate_scan::target(g))
}

pub fn source(g: &str) -> Kind {
    sf::source(g).ok().copied().or_else(|| gate_scan::source_in(g, true)).unwrap_or(NEUTRAL)
}

pub fn pack(g: &str) -> String {
    format!("Pack/Actor/{g}.pack.zs")
}

pub fn params(a: &Node) -> Option<Vec<(String, Node)>> {
    match a.get("Dynamic") {
        None => Some(Vec::new()),
        Some(Node::Map(d)) => Some(d.iter().filter(|e| !horde::DROP_KEYS.iter().any(|x| e.0.contains(x)) && !swap::PLACE_KEYS.iter().any(|x| e.0.contains(x))).cloned().collect()),
        Some(_) => None,
    }
}

pub fn extra_keys(a: &Node) -> usize {
    match a {
        Node::Map(m) => m.iter().filter(|e| !horde::TEMPLATE_KEYS.contains(&e.0.as_str())).count(),
        _ => usize::MAX,
    }
}

pub fn shape_for(every: &[Node], seen: &Map<u64, u32>, g: &str) -> Option<Vec<(String, Node)>> {
    donor_for(every, seen, g).map(|x| x.0)
}

pub fn donor_for<'a>(every: &'a [Node], seen: &Map<u64, u32>, g: &str) -> Option<(Vec<(String, Node)>, Option<&'a Node>)> {
    if let Some(s) = crate::difficulty::copies::shape(g) {
        return Some((s, None));
    }
    let o: &str = crate::difficulty::copies::origin(g);
    let mut first: Option<((u8, usize), &Node, Vec<(String, Node)>)> = None;
    for a in every.iter().filter(|a| gyaml(a) == o) {
        let Some(s) = swap::shape(a) else {
            continue;
        };
        let rank: (u8, usize) = (if swap::free(a, seen) { 0 } else { 1 }, s.len());
        if first.as_ref().is_none_or(|b| rank < b.0) {
            first = Some((rank, a, s));
        }
    }
    if let Some((_, a, s)) = first {
        return swap::loose([(ONE, s)].into_iter().collect()).remove(ONE).map(|s| (s, Some(a)));
    }
    if gate_kills::MINIS.iter().chain(gate_kills::ALL_ONLY.iter()).any(|k| *k == g) {
        return Some((Vec::new(), None));
    }
    let mut best: Option<((u8, usize, usize), &Node, Vec<(String, Node)>)> = None;
    for a in every.iter().filter(|a| gyaml(a) == o) {
        let Some(s) = params(a) else {
            continue;
        };
        let rank: (u8, usize, usize) = (if swap::free(a, seen) { 0 } else { 1 }, extra_keys(a), s.len());
        if best.as_ref().is_none_or(|b| rank < b.0) {
            best = Some((rank, a, s));
        }
    }
    best.map(|b| (b.2, Some(b.1)))
}

pub fn linked(a: &Node) -> bool {
    LINK_KEYS.iter().any(|k| match a.get(k) {
        None => false,
        Some(Node::Arr(v)) => !v.is_empty(),
        Some(_) => true,
    })
}

pub fn blocked(d: Option<&Node>, g: &str) -> bool {
    d.is_some_and(linked) && !crate::difficulty::enemy_data::data().is_ok_and(|x| x.links_not_needed(g))
}

pub fn shape_in(pool: &Pool, every: &[Node], seen: &Map<u64, u32>, g: &str) -> Option<Vec<(String, Node)>> {
    pool.shape(g).cloned().or_else(|| shape_for(every, seen, g))
}

pub fn copied_linked(pool: &Pool, every: &[Node], seen: &Map<u64, u32>, g: &str) -> bool {
    pool.shape(g).is_none() && donor_for(every, seen, g).and_then(|x| x.1).is_some_and(linked)
}

pub fn no_shape(g: &str, at: &str) -> E {
    E::Msg(format!("enemy plando: {at}: {g} cannot be placed, no placement of it in the game files has parameters the enemy randomizer can copy"))
}

pub fn generic(a: &Node, g: &str, shape: &[(String, Node)], dungeon: bool) -> Node {
    let mut n: Node = swap::swapped(a, &NEUTRAL, &NEUTRAL, shape, dungeon);
    n.set("Gyaml", Node::Str(g.to_string()));
    sr::carry(a, &mut n);
    raise(a, &mut n, g);
    n
}

pub fn raise(a: &Node, n: &mut Node, g: &str) {
    let (Some(h), Some(p)) = (hash_of(a), pos(n)) else {
        return;
    };
    let Some(y) = crate::difficulty::enemy_data::data().ok().and_then(|d| d.ground_y(g, h, f64::from(p[1]))) else {
        return;
    };
    n.set("Translate", Node::Arr(vec![Node::F32(p[0]), Node::F32(y as f32), Node::F32(p[2])]));
}

pub fn generic_checked(rf: &Romfs, a: &Node, g: &str, every: &[Node], seen: &Map<u64, u32>, dungeon: bool, at: &str) -> Res<(Node, bool)> {
    let o: &str = crate::difficulty::copies::origin(g);
    if !rf.has(&pack(o))? {
        return Err(E::Msg(format!("enemy plando: {at}: {g} cannot be placed, the game files have no {}", pack(o))));
    }
    let (s, d): (Vec<(String, Node)>, Option<&Node>) = donor_for(every, seen, g).ok_or_else(|| no_shape(g, at))?;
    let mut n: Node = generic(a, g, &s, dungeon);
    if g == horde::wake_kind() {
        gate_swap::woken(&mut n);
    }
    Ok((n, d.is_some_and(linked)))
}

fn gap(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2]).hypot(a[1] - b[1])
}

pub fn room_near(van: &[Node], h: Option<u64>, p: [f32; 3]) -> Option<i32> {
    van.iter().filter(|x| hash_of(x) != h).filter_map(|x| Some((room(x)?, gap(pos(x)?, p)))).min_by(|x, y| x.1.total_cmp(&y.1)).map(|x| x.0)
}

pub fn moved_why(map: &str, van: &[Node], s: &Site, g: &swap::Guard, a: &Node, e: &Entry, to: Option<&Kind>) -> Vec<W> {
    let mut m: Node = a.clone();
    moved(&mut m, e);
    let mut ws: Vec<W> = Vec::new();
    let Some(p) = pos(&m).filter(|_| e.at.is_some()) else {
        return ws;
    };
    if let Some(r) = room(a)
        && room_near(van, hash_of(a), p) != Some(r)
    {
        ws.push(W::PointRoom);
    }
    let Some(t) = to else {
        return ws;
    };
    let from: &str = gyaml(a);
    let kinds: [(bool, W); 8] = [
        (swap::NO_TARGET.contains(&t.gyaml), W::NoTarget),
        (t.gyaml == from, W::SameKind),
        (swap::kept(map, t.gyaml), W::KeptKind),
        (!swap::fits_in(map, t, g, g.dungeon), W::MapRule),
        (g.blade(&m) && !sk::beaten(g, &m, from, t.gyaml), W::Blade),
        (g.timed(&m) && swap::TIMED_NOT.contains(&t.gyaml), W::Timed),
        (t.gyaml == sa::LIKE_LIKE && sa::TUNIC_MAPS.iter().any(|x| map.starts_with(x)), W::Tunic),
        (!swap_rules::allowed(g, &m, t.gyaml), W::RoomRule),
    ];
    ws.extend(kinds.iter().filter(|k| k.0).map(|k| k.1));
    if sa::rank(t.class).is_some() {
        match s.ground {
            None => ws.push(W::PointUnchecked),
            Some(gr) => {
                if !gr.floor_near(p[0], p[1], p[2], sa::FLOOR_BAND, sa::FLOOR_BAND).is_some_and(|(y, f)| s.stands([p[0], y, p[2]], f, t)) {
                    ws.push(W::NoFloor);
                }
            }
        }
    }
    if horde::big(t.gyaml) && s.crowded(p, &[]) {
        ws.push(W::FitNeighbour);
    }
    if horde::big(t.gyaml) && s.calm(p) {
        ws.push(W::Arrival);
    }
    ws
}

pub fn moved(n: &mut Node, e: &Entry) {
    if let Some(p) = e.at {
        n.set("Translate", Node::Arr(p.iter().map(|v| Node::F32(*v)).collect()));
    }
    if let Some(r) = e.radians() {
        n.set("Rotate", Node::Arr(vec![Node::F32(0.0), Node::F32(r), Node::F32(0.0)]));
    }
}

pub fn line(map: &str, e: &Entry, from: &str) -> String {
    format!("Enemy plando: {map} {:016x}: {from} -> {}", e.hash, e.kind)
}

pub fn past(map: &str, e: &Entry, from: &str, w: W) -> String {
    format!("{}: forced past {}: {}", line(map, e, from), w.key(), w.text())
}

pub struct Ctx<'a> {
    pub map: &'a str,
    pub local: &'a Local,
    pub site: &'a Site<'a>,
    pub sc: &'a Scan,
    pub every: &'a [Node],
    pub van: &'a [Node],
}

pub fn node(rf: &Romfs, c: &Ctx, a: &Node, e: &Entry) -> Res<(Node, Vec<W>, bool)> {
    let from: &str = gyaml(a);
    let k: Kind = source(from);
    let g: &swap::Guard = &c.local.guard;
    let at: String = format!("{} {:016x}", c.map, e.hash);
    let mut why: Vec<W> = Vec::new();
    if let Some(w) = sa::why_kept(c.map, a, from, &c.local.vanilla, g, c.site, &c.sc.seen, c.sc.held.as_ref()) {
        why.push(w);
    }
    let Some(to) = target(&e.kind) else {
        let (mut n, ln): (Node, bool) = generic_checked(rf, a, &e.kind, c.every, &c.sc.seen, g.dungeon, &at)?;
        why.extend(moved_why(c.map, c.van, c.site, g, a, e, None));
        moved(&mut n, e);
        return Ok((n, why, ln));
    };
    let fit: Fit = if e.at.is_some() {
        why.extend(moved_why(c.map, c.van, c.site, g, a, e, Some(&to)));
        Fit { y: None, big: false }
    } else {
        if let Err(w) = sa::choice_why(c.map, a, &k, &e.kind, g, c.site, &[], true) {
            why.push(w);
        }
        sa::option_why(c.map, a, &k, &e.kind, g, c.site, &[], true).map(|x| x.1).unwrap_or(Fit { y: None, big: false })
    };
    let ln: bool = copied_linked(&c.local.pool, c.every, &c.sc.seen, to.gyaml);
    let shape: Vec<(String, Node)> = shape_in(&c.local.pool, c.every, &c.sc.seen, to.gyaml).ok_or_else(|| no_shape(to.gyaml, &at))?;
    let mut n: Node = if from == sk::WALL && horde::percher(to.gyaml) { sk::onto_wall(a, &k, &to, &shape, g.dungeon) } else { swap::swapped(a, &k, &to, &shape, g.dungeon) };
    swap::place(a, &mut n, fit.y, fit.y.is_some());
    sr::carry(a, &mut n);
    if to.gyaml == horde::wake_kind() {
        gate_swap::woken(&mut n);
    }
    moved(&mut n, e);
    Ok((n, why, ln))
}

pub fn stage(rf: &mut Romfs, have: Have, plando: &[Entry], forced: &[Change], notes: &mut Vec<String>, gates: &mut bool) -> Res<Vec<Out>> {
    let left: Vec<&Entry> = plando.iter().filter(|e| !forced.iter().any(|c| c.map == e.map() && c.hash == e.hash)).collect();
    if left.is_empty() {
        return Ok(Vec::new());
    }
    let sc: Scan = swap::scan(rf, have, Mode::All)?;
    let every: Vec<Node> = sc.vans.values().flatten().cloned().collect();
    let list: Vec<String> = files(rf)?;
    let mut names: Vec<&str> = left.iter().map(|e| e.map()).collect();
    names.sort();
    names.dedup();
    let mut all: Vec<(Out, Vec<Swap>)> = Vec::new();
    let mut woke: bool = false;
    for map in names {
        let fs: Vec<&String> = list.iter().filter(|f| f.ends_with(EXT) && horde::map_of(f).as_deref() == Some(map)).collect();
        let mut van: Vec<Node> = Vec::new();
        for f in &fs {
            van.extend(rf.read_byml(f)?.root.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[]).iter().cloned());
        }
        let floor: Option<Ground> = ground::load(rf, map)?;
        let local: Local = sc.local(map);
        let site: Site = sc.site(map, &van, floor.as_ref());
        let c: Ctx = Ctx { map, local: &local, site: &site, sc: &sc, every: &every, van: &van };
        let mut built: Vec<(u64, Node, String, String)> = Vec::new();
        for e in left.iter().filter(|e| e.map() == map) {
            let a: &Node = van.iter().find(|a| hash_of(a) == Some(e.hash)).ok_or_else(|| E::Msg(format!("enemy plando: {map} has no enemy placement with the hash {:016x} in these game files", e.hash)))?;
            let (n, why, ln): (Node, Vec<W>, bool) = node(rf, &c, a, e)?;
            let from: String = gyaml(a).to_string();
            notes.push(line(map, e, &from));
            if ln {
                notes.push(format!("{}: {LINKED}", line(map, e, &from)));
            }
            let mut seen: Vec<W> = Vec::new();
            for w in why {
                if !seen.contains(&w) {
                    notes.push(past(map, e, &from, w));
                    seen.push(w);
                }
            }
            *gates |= e.kind == swap_rules::GATE.gyaml;
            woke |= e.kind == horde::wake_kind();
            built.push((e.hash, n, from, e.kind.clone()));
        }
        let mut done: Vec<u64> = Vec::new();
        for f in &fs {
            let (b, id): (Vec<u8>, Option<u32>) = raw(rf, have, f)?;
            let mut y: Byml = Byml::parse(&b)?;
            let Some(acts) = y.root.get_mut("Actors").and_then(|l| l.as_arr_mut()) else {
                continue;
            };
            let mut sw: Vec<Swap> = Vec::new();
            for a in acts.iter_mut() {
                let Some(x) = hash_of(a).and_then(|h| built.iter().find(|x| x.0 == h)) else {
                    continue;
                };
                *a = x.1.clone();
                done.push(x.0);
                sw.push(Swap { map: map.to_string(), file: f.to_string(), hash: x.0, from: x.2.clone(), to: x.3.clone() });
            }
            if !sw.is_empty() {
                let new: Vec<u8> = y.write()?;
                all.push((Out { path: f.to_string(), old: b.len(), new: new.len(), z: zs::compress_raw(&new, Some(id.unwrap_or(BANC_DICT)))? }, sw));
            }
        }
        if let Some(x) = built.iter().find(|x| done.iter().filter(|d| **d == x.0).count() != 1) {
            return Err(E::Msg(format!("enemy plando: {map} {:016x}: the placement is not in the staged map files once", x.0)));
        }
    }
    let mut out: Vec<Out> = swap_ceiling::fix(rf, have, swap::wrote(all))?;
    if woke && !out.iter().any(|o| o.path == wake::PACK) && !wake::done(rf, have)? {
        out.push(wake::stage(rf, have)?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::swap_plando::{self as sp, parse};
    use crate::difficulty::swap_plando_old as spo;
    use crate::difficulty::{self as d, Opts};

    fn game() -> Option<Romfs> {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            eprintln!("OOTRR_ROMFS is not set: this game-file test is skipped");
            return None;
        };
        Some(Romfs::open(std::path::Path::new(&root)).unwrap())
    }

    fn noted(rf: &mut Romfs, e: &Entry) -> Vec<String> {
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let (mut notes, mut gates): (Vec<String>, bool) = (Vec::new(), false);
        stage(rf, &none, std::slice::from_ref(e), &[], &mut notes, &mut gates).unwrap();
        let head: String = format!("Enemy plando: {} {:016x}: ", e.map(), e.hash);
        notes.into_iter().filter(|n| n.starts_with(&head)).collect()
    }

    fn found(rf: &mut Romfs,outs: &[Out], h: u64) -> Vec<Node> {
        let mut v: Vec<Node> = Vec::new();
        for o in outs.iter().filter(|o| o.path.ends_with(EXT)) {
            let y: Byml = Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            v.extend(y.root.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[]).iter().filter(|a| hash_of(a) == Some(h)).cloned());
        }
        v
    }

    fn rot(a: &Node) -> Option<Vec<f32>> {
        a.get("Rotate").and_then(|r| r.as_arr()).map(|r| r.iter().filter_map(|x| if let Node::F32(f) = x { Some(*f) } else { None }).collect())
    }

    fn vanilla(rf: &mut Romfs, e: &Entry) -> Node {
        for f in files(rf).unwrap().iter().filter(|f| f.ends_with(EXT) && horde::map_of(f).as_deref() == Some(e.map())) {
            let y: Byml = rf.read_byml(f).unwrap();
            if let Some(a) = y.root.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[]).iter().find(|a| hash_of(a) == Some(e.hash)) {
                return a.clone();
            }
        }
        panic!("{e} is not in the game files");
    }

    fn wall_keese(rf: &mut Romfs) -> (String, u64) {
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let sc: Scan = swap::scan(rf, &none, Mode::All).unwrap();
        let k: &Kind = horde::kind("Enemy_Keese").unwrap();
        let t: sf::Table = sf::table().unwrap();
        for (map, acts) in &sc.vans {
            for a in acts.iter().filter(|a| gyaml(a) == "Enemy_Keese") {
                if let (Some((swap::Mount::Wall, _)), Some(h)) = (swap::perch(a, k, &NEUTRAL), hash_of(a))
                    && t.spot(map, h).is_some()
                    && swap::keep(h).is_none()
                {
                    return (map.clone(), h);
                }
            }
        }
        panic!("no Keese perches on a wall");
    }

    #[test]
    fn every_accepted_kind_has_a_shape_or_is_refused_by_name() {
        let Some(mut rf) = game() else {
            return;
        };
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let sc: Scan = swap::scan(&mut rf, &none, Mode::All).unwrap();
        let every: Vec<Node> = sc.vans.values().flatten().cloned().collect();
        let t: sf::Table = sf::table().unwrap();
        let only: Vec<String> = spo::plando_only(&t);
        let pool: Pool = Pool { here: std::collections::BTreeMap::new(), all: sc.all.clone() };
        let mut rows: Vec<String> = vec!["| Kind | Route | Placements | Unlinked | Result | Parameters copied |".to_string(), "|---|---|---|---|---|---|".to_string()];
        let mut bad: Vec<String> = Vec::new();
        for g in spo::kinds(&t) {
            let generic: bool = target(&g).is_none();
            assert_eq!(generic, only.contains(&g), "{g}");
            let n: usize = every.iter().filter(|a| gyaml(a) == g).count();
            let c: usize = every.iter().filter(|a| gyaml(a) == g && swap::shape(a).is_some()).count();
            let has: bool = rf.has(&pack(&g)).unwrap();
            let shape: Option<Vec<(String, Node)>> = match target(&g) {
                Some(k) => shape_in(&pool, &every, &sc.seen, k.gyaml),
                None => shape_for(&every, &sc.seen, &g),
            };
            let res: &str = match (generic && !has, &shape) {
                (true, _) => "refused: no actor pack",
                (false, None) => "refused: no placement in the game files to copy",
                _ => "placed",
            };
            if res != "placed" {
                bad.push(g.clone());
            }
            let keys: Vec<String> = shape.unwrap_or_default().into_iter().map(|e| e.0).collect();
            rows.push(format!("| {g} | {} | {n} | {c} | {res} | {} |", if generic { "generic" } else { "randomizer" }, keys.join(" ")));
        }
        println!("{} kinds, {} plando-only, {} refused\n{}", rows.len() - 2, only.len(), bad.len(), rows.join("\n"));
        let at_generate: Vec<String> = spo::kinds(&t).into_iter().filter(|g| !spo::placeable(&t, g)).collect();
        println!("refused at generate: {}", at_generate.join(", "));
        assert_eq!(bad, at_generate, "the kinds the build refuses must be the kinds generation refuses");
        let left: Vec<&String> = bad.iter().filter(|g| spo::placeable(&t, g)).collect();
        assert!(left.is_empty(), "accepted at generate, refused at build: {left:?}");
        for g in ["Enemy_Skullwalltula", "Enemy_Octorok", "Enemy_Moblin", "Enemy_IronKnuckle_Black", "Enemy_IronKnuckle_White", "Enemy_Wallmaster", "Enemy_Skulltula", "Enemy_Stalfos", "Enemy_Lizalfos", "Enemy_Keese"] {
            assert!(!bad.iter().any(|b| b == g), "{g} is refused");
        }
    }

    #[test]
    fn moved_sets_the_point_and_the_yaw_in_radians_and_nothing_else() {
        let a: Node = Node::Map(vec![("Gyaml".to_string(), Node::Str("Enemy_Keese".to_string())), ("Rotate".to_string(), Node::Arr(vec![Node::F32(1.0), Node::F32(2.0), Node::F32(3.0)])), ("Translate".to_string(), Node::Arr(vec![Node::F32(1.0), Node::F32(2.0), Node::F32(3.0)]))]);
        let mut n: Node = a.clone();
        moved(&mut n, &parse("M:1=Enemy_Keese").unwrap());
        assert_eq!(n, a);
        moved(&mut n, &parse("M:1=Enemy_Keese @ 4, 5, 6, 90").unwrap());
        assert_eq!(pos(&n), Some([4.0, 5.0, 6.0]));
        assert_eq!(rot(&n), Some(vec![0.0, 90f32.to_radians(), 0.0]));
    }

    fn donor(h: u64) -> Node {
        let p: &crate::difficulty::enemy_data::Placement = crate::difficulty::enemy_data::data().unwrap().by_hash(h).unwrap();
        let at: Vec<Node> = p.pos.iter().map(|v| Node::F32(*v as f32)).collect();
        Node::Map(vec![("Gyaml".to_string(), Node::Str(p.kind.clone())), ("Hash".to_string(), Node::U64(h)), ("Translate".to_string(), Node::Arr(at))])
    }

    #[test]
    fn a_kind_seen_sunk_at_a_ground_spot_stands_its_ground_lift_above_the_floor_and_is_never_lowered() {
        let rows: [(u64, &str, f32); 4] = [(0x296b_ca07_20ab_2c6f, "Enemy_Biri", 1.0), (0xd9dd_527f_edcf_e892, "Enemy_Tailpasaran", 0.3), (0x9e5c_61dc_d64f_5e7c, "Enemy_Biri", 0.0), (0x296b_ca07_20ab_2c6f, "Enemy_Stalfos", 0.0)];
        for (h, g, up) in rows {
            let a: Node = donor(h);
            let n: Node = generic(&a, g, &[], false);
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
    fn a_plando_only_kind_takes_its_own_donor_parameters_and_keeps_the_spot() {
        let a: Node = Node::Map(vec![("Dynamic".to_string(), Node::Map(vec![(crate::difficulty::extras::ROOM.to_string(), Node::I32(4))])), ("Gyaml".to_string(), Node::Str("Enemy_Keese".to_string())), ("Hash".to_string(), Node::U64(3)), ("Translate".to_string(), Node::Arr(vec![Node::F32(1.0), Node::F32(2.0), Node::F32(3.0)]))]);
        let donor: Node = Node::Map(vec![("Dynamic".to_string(), Node::Map(vec![("Own".to_string(), Node::I32(1))])), ("Gyaml".to_string(), Node::Str("Enemy_Moblin".to_string())), ("Hash".to_string(), Node::U64(5))]);
        let s: Vec<(String, Node)> = shape_for(&[donor.clone()], &Map::new(), "Enemy_Moblin").unwrap();
        let n: Node = generic(&a, "Enemy_Moblin", &s, true);
        assert_eq!(gyaml(&n), "Enemy_Moblin");
        assert_eq!((hash_of(&n), pos(&n)), (Some(3), Some([1.0, 2.0, 3.0])));
        assert_eq!(n.get("Dynamic").and_then(|d| d.get("Own")), Some(&Node::I32(1)));
        assert_eq!(crate::difficulty::extras::room(&n), Some(4));
        assert!(shape_for(&[], &Map::new(), "Enemy_Moblin").is_none());
        let mut linked: Node = donor.clone();
        linked.set("Links", Node::Arr(Vec::new()));
        linked.set("Dynamic", Node::Map(vec![("Drop__DropActor".to_string(), Node::I32(2)), ("Own".to_string(), Node::I32(7)), ("Territory".to_string(), Node::I32(3))]));
        assert_eq!(shape_for(&[linked.clone()], &Map::new(), "Enemy_Moblin"), Some(vec![("Own".to_string(), Node::I32(7))]));
        assert_eq!(shape_for(&[linked, donor], &Map::new(), "Enemy_Moblin"), Some(vec![("Own".to_string(), Node::I32(1))]));
        assert_eq!(shape_for(&[], &Map::new(), "Enemy_Stalfos"), Some(Vec::new()));
    }

    #[test]
    fn a_donor_with_links_rails_a_name_or_presence_is_marked_linked() {
        let plain: Node = Node::Map(vec![("Dynamic".to_string(), Node::Map(vec![("Own".to_string(), Node::I32(1))])), ("Gyaml".to_string(), Node::Str("Enemy_Moblin".to_string())), ("Hash".to_string(), Node::U64(5))]);
        assert!(!linked(&plain));
        let mut empty: Node = plain.clone();
        empty.set("Links", Node::Arr(Vec::new()));
        assert!(!linked(&empty));
        for k in LINK_KEYS {
            let mut x: Node = plain.clone();
            x.set(k, if *k == "Name" { Node::Str("n".to_string()) } else { Node::Arr(vec![Node::I32(1)]) });
            assert!(linked(&x), "{k}");
            let (_, d): (Vec<(String, Node)>, Option<&Node>) = donor_for(std::slice::from_ref(&x), &Map::new(), "Enemy_Moblin").unwrap();
            assert!(d.is_some_and(linked), "{k}");
            let both: Vec<Node> = vec![x.clone(), plain.clone()];
            let (_, d): (Vec<(String, Node)>, Option<&Node>) = donor_for(&both, &Map::new(), "Enemy_Moblin").unwrap();
            assert!(!d.is_some_and(linked), "{k}: an unlinked placement is copied first");
        }
        let (s, d): (Vec<(String, Node)>, Option<&Node>) = donor_for(&[], &Map::new(), "Enemy_Stalfos").unwrap();
        assert!(s.is_empty() && d.is_none());
    }

    #[test]
    fn a_point_is_judged_at_the_point_and_not_at_the_old_spot() {
        let Some(mut rf) = game() else {
            return;
        };
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let sc: Scan = swap::scan(&mut rf, &none, Mode::All).unwrap();
        let t: sf::Table = sf::table().unwrap();
        let to: Kind = target("Enemy_BabyDodongo").unwrap();
        let spot: [W; 5] = [W::NoFloor, W::PointRoom, W::PointUnchecked, W::FitNeighbour, W::Arrival];
        let of_spot = |l: &Vec<String>| -> Vec<String> { l.iter().filter(|x| spot.iter().any(|w| x.contains(&format!("forced past {}:", w.key())))).cloned().collect() };
        let mut found: Option<(String, u64, [f32; 3])> = None;
        for (map, acts) in &sc.vans {
            let Some(gr) = ground::load(&mut rf, map).unwrap() else {
                continue;
            };
            let local: Local = sc.local(map);
            let site: Site = sc.site(map, acts, Some(&gr));
            for a in acts.iter().filter(|a| gyaml(a) == "Enemy_Keese" && room(a).is_some()) {
                let Some(h) = hash_of(a).filter(|h| t.spot(map, *h).is_some() && swap::keep(*h).is_none()) else {
                    continue;
                };
                let e: Entry = parse(&format!("{map}:{h:016x}=Enemy_BabyDodongo")).unwrap();
                let good: Option<[f32; 3]> = acts
                    .iter()
                    .filter(|x| room(x) == room(a) && hash_of(x) != Some(h))
                    .filter_map(pos)
                    .filter_map(|p| gr.floor_near(p[0], p[1], p[2], 1.0, 30.0).map(|(y, _)| [p[0], y, p[2]]))
                    .find(|p| moved_why(map, acts, &site, &local.guard, a, &Entry { at: Some(*p), ..e.clone() }, Some(&to)).iter().all(|w| !spot.contains(w)));
                if let Some(p) = good {
                    found = Some((map.clone(), h, p));
                    break;
                }
            }
            if found.is_some() {
                break;
            }
        }
        let (wm, wh, good): (String, u64, [f32; 3]) = found.expect("no Keese room has floor for a Baby Dodongo under one of its placements");
        let van: Vec<Node> = sc.vans.get(&wm).cloned().unwrap();
        let a: Node = van.iter().find(|x| hash_of(x) == Some(wh)).cloned().unwrap();
        let here: Entry = parse(&format!("{wm}:{wh:016x}=Enemy_BabyDodongo")).unwrap();
        let at = |p: [f32; 3]| -> Entry { Entry { at: Some(p), ..here.clone() } };
        let own: Vec<String> = noted(&mut rf, &here);
        let open: Vec<String> = noted(&mut rf, &at(good));
        println!("{wm} {wh:016x} room {:?}\nown spot: {own:#?}\nmoved to {good:?}: {open:#?}", room(&a));
        let dropped: Vec<&String> = own.iter().filter(|l| !open.contains(l)).collect();
        let own_spot: bool = own.iter().any(|l| l.contains("forced past fit_") || l.contains(W::NoFloor.key()));
        assert!(!own_spot || !dropped.is_empty(), "a fit or floor warning of the old spot goes with the point: {own:?}");
        assert!(of_spot(&open).is_empty(), "{open:?}");
        let air: Vec<String> = noted(&mut rf, &at([good[0], good[1] + 500.0, good[2]]));
        println!("in the air: {air:#?}");
        assert!(air.iter().any(|l| l.contains(W::NoFloor.key())), "{air:?}");
        if let Some(r) = room(&a) {
            let other: [f32; 3] = van.iter().filter(|x| room(x).is_some_and(|q| q != r)).filter_map(pos).next().expect("a placement in another room");
            let away: Vec<String> = noted(&mut rf, &at(other));
            println!("in another room at {other:?}: {away:#?}");
            assert!(away.iter().any(|l| l.contains(W::PointRoom.key())), "{away:?}");
            assert!(!open.iter().any(|l| l.contains(W::PointRoom.key())));
        }
        let moblin: Entry = parse(&format!("{wm}:{wh:016x}=Enemy_Moblin")).unwrap();
        let mo: Vec<String> = noted(&mut rf, &moblin);
        println!("Moblin: {mo:#?}");
        assert!(mo.iter().any(|l| l.ends_with(LINKED)), "every Moblin placement has rails: {mo:?}");
        assert!(!own.iter().any(|l| l.ends_with(LINKED)));
        let o: Opts = Opts { mix: crate::difficulty::swap_mix::Mix::Vanilla, ..Opts::default() };
        for (p, fit) in [("", true), (" @ 0, -1000, 0", false)] {
            let kill: Entry = parse(&format!("ForestTemple:16bf797c856ddcc9=Enemy_Stalfos{p}")).unwrap();
            let (mut notes, mut gates): (Vec<String>, bool) = (Vec::new(), false);
            d::stage_planned(&mut rf, &o, &none, "plando", std::slice::from_ref(&kill), &mut notes, &mut gates).unwrap();
            println!("kill room{p}: {notes:#?}");
            assert_eq!(notes.iter().any(|l| l.ends_with(FIT)), fit, "{notes:?}");
            assert_eq!(notes.iter().any(|l| l.contains(W::PointRoom.key())), !fit, "{notes:?}");
        }
    }

    #[test]
    fn four_entries_come_out_as_the_named_kind_at_the_named_point_with_the_randomizer_off_and_on() {
        let Some(mut rf) = game() else {
            return;
        };
        let (wm, wh): (String, u64) = wall_keese(&mut rf);
        let lines: Vec<String> = vec![
            "DeathMountainTrail_Child:2f912e65996ce773=Enemy_Keese".to_string(),
            "BottomOfTheWell:174b4ee636f68a3b=Enemy_Wolfos @ 12.5, 3, -40, 90".to_string(),
            "ForestTemple:16bf797c856ddcc9=Enemy_Stalfos".to_string(),
            format!("{wm}:{wh:016x}=Enemy_Skullwalltula"),
        ];
        println!("plando file:\n{}\n{}", sp::SECTION, lines.join("\n"));
        let entries: Vec<Entry> = sp::parse_all(&lines).unwrap();
        assert_eq!(sp::resolve(&entries).unwrap().iter().map(|f| f.entry.clone()).collect::<Vec<Entry>>(), entries);
        let none = |_: &str| -> Option<Vec<u8>> { None };
        for mode in [crate::difficulty::swap_mix::Mix::Vanilla, crate::difficulty::swap_mix::Mix::PureRandom] {
            let o: Opts = Opts { mix: mode, ..Opts::default() };
            let (mut notes, mut gates): (Vec<String>, bool) = (Vec::new(), false);
            let outs: Vec<Out> = d::stage_planned(&mut rf, &o, &none, "plando", &entries, &mut notes, &mut gates).unwrap();
            println!("{mode:?}: {} files, notes:\n{}", outs.len(), notes.iter().filter(|n| n.starts_with("Enemy plando")).cloned().collect::<Vec<String>>().join("\n"));
            for e in &entries {
                let v: Vec<Node> = found(&mut rf, &outs, e.hash);
                assert_eq!(v.len(), 1, "{e}");
                assert_eq!(gyaml(&v[0]), e.kind, "{e}");
                let old: Node = vanilla(&mut rf, e);
                if e.kind == "Enemy_Skullwalltula" || e.kind == "Enemy_Stalfos" {
                    let (p, q): ([f32; 3], [f32; 3]) = (pos(&old).unwrap(), pos(&v[0]).unwrap());
                    assert!(p[0] == q[0] && p[2] == q[2], "{e}: {p:?} -> {q:?}");
                }
                if e.kind == "Enemy_Skullwalltula" {
                    assert_eq!((pos(&old), rot(&old)), (pos(&v[0]), rot(&v[0])), "{e}");
                }
                match e.at {
                    Some(p) => {
                        assert_eq!(pos(&v[0]), Some(p), "{e}");
                        assert_eq!(rot(&v[0]), Some(vec![0.0, e.radians().unwrap(), 0.0]), "{e}");
                    }
                    None => assert!(pos(&v[0]).is_some(), "{e}"),
                }
                assert!(notes.iter().any(|n| n.starts_with(&format!("Enemy plando: {} {:016x}: ", e.map(), e.hash))), "{e}");
            }
            if mode == crate::difficulty::swap_mix::Mix::Vanilla {
                let mut changed: Vec<u64> = Vec::new();
                for o in outs.iter().filter(|o| o.path.ends_with(EXT)) {
                    let old: Byml = rf.read_byml(&o.path).unwrap();
                    let new: Byml = Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
                    let (b, a): (&[Node], &[Node]) = (old.root.get("Actors").unwrap().as_arr().unwrap(), new.root.get("Actors").unwrap().as_arr().unwrap());
                    assert_eq!(b.len(), a.len(), "{}", o.path);
                    changed.extend(b.iter().zip(a.iter()).filter(|(x, y)| x != y).filter_map(|(x, _)| hash_of(x)));
                }
                changed.sort();
                let mut want: Vec<u64> = entries.iter().map(|e| e.hash).collect();
                want.sort();
                assert_eq!(changed, want);
            }
        }
    }
}
