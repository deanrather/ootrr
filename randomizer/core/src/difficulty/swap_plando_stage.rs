use std::collections::HashMap as Map;

use crate::byml::{Byml, Node};
use crate::difficulty::extras::{files, gyaml, raw, EXT};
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
    if let Some(s) = swap::loose(swap::donors_with(every, seen, &|x: &str| (x == g).then_some(ONE))).remove(ONE) {
        return Some(s);
    }
    if gate_kills::MINIS.iter().chain(gate_kills::ALL_ONLY.iter()).any(|k| *k == g) {
        return Some(Vec::new());
    }
    let mut best: Option<((u8, usize, usize), Vec<(String, Node)>)> = None;
    for a in every.iter().filter(|a| gyaml(a) == g) {
        let Some(s) = params(a) else {
            continue;
        };
        let rank: (u8, usize, usize) = (if swap::free(a, seen) { 0 } else { 1 }, extra_keys(a), s.len());
        if best.as_ref().is_none_or(|b| rank < b.0) {
            best = Some((rank, s));
        }
    }
    best.map(|b| b.1)
}

pub fn shape_in(pool: &Pool, every: &[Node], seen: &Map<u64, u32>, g: &str) -> Option<Vec<(String, Node)>> {
    pool.shape(g).cloned().or_else(|| shape_for(every, seen, g))
}

pub fn no_shape(g: &str, at: &str) -> E {
    E::Msg(format!("enemy plando: {at}: {g} cannot be placed, no placement of it in the game files has parameters the enemy randomizer can copy"))
}

pub fn generic(a: &Node, g: &str, shape: &[(String, Node)], dungeon: bool) -> Node {
    let mut n: Node = swap::swapped(a, &NEUTRAL, &NEUTRAL, shape, dungeon);
    n.set("Gyaml", Node::Str(g.to_string()));
    sr::carry(a, &mut n);
    n
}

pub fn generic_checked(rf: &Romfs, a: &Node, g: &str, every: &[Node], seen: &Map<u64, u32>, dungeon: bool, at: &str) -> Res<Node> {
    if !rf.has(&pack(g))? {
        return Err(E::Msg(format!("enemy plando: {at}: {g} cannot be placed, the game files have no {}", pack(g))));
    }
    let s: Vec<(String, Node)> = shape_for(every, seen, g).ok_or_else(|| no_shape(g, at))?;
    let mut n: Node = generic(a, g, &s, dungeon);
    if g == horde::wake_kind() {
        gate_swap::woken(&mut n);
    }
    Ok(n)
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
}

pub fn node(rf: &Romfs, c: &Ctx, a: &Node, e: &Entry) -> Res<(Node, Vec<W>)> {
    let from: &str = gyaml(a);
    let k: Kind = source(from);
    let g: &swap::Guard = &c.local.guard;
    let at: String = format!("{} {:016x}", c.map, e.hash);
    let mut why: Vec<W> = Vec::new();
    if let Some(w) = sa::why_kept(c.map, a, from, &c.local.vanilla, g, c.site, &c.sc.seen, c.sc.held.as_ref()) {
        why.push(w);
    }
    let Some(to) = target(&e.kind) else {
        let mut n: Node = generic_checked(rf, a, &e.kind, c.every, &c.sc.seen, g.dungeon, &at)?;
        moved(&mut n, e);
        return Ok((n, why));
    };
    if let Err(w) = sa::choice_why(c.map, a, &k, &e.kind, g, c.site, &[], true) {
        why.push(w);
    }
    let fit: Fit = sa::option_why(c.map, a, &k, &e.kind, g, c.site, &[], true).map(|x| x.1).unwrap_or(Fit { y: None, big: false });
    let shape: Vec<(String, Node)> = shape_in(&c.local.pool, c.every, &c.sc.seen, to.gyaml).ok_or_else(|| no_shape(to.gyaml, &at))?;
    let mut n: Node = if from == sk::WALL && horde::percher(to.gyaml) { sk::onto_wall(a, &k, &to, &shape, g.dungeon) } else { swap::swapped(a, &k, &to, &shape, g.dungeon) };
    swap::place(a, &mut n, fit.y, fit.y.is_some());
    sr::carry(a, &mut n);
    if to.gyaml == horde::wake_kind() {
        gate_swap::woken(&mut n);
    }
    moved(&mut n, e);
    Ok((n, why))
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
        let c: Ctx = Ctx { map, local: &local, site: &site, sc: &sc, every: &every };
        let mut built: Vec<(u64, Node, String, String)> = Vec::new();
        for e in left.iter().filter(|e| e.map() == map) {
            let a: &Node = van.iter().find(|a| hash_of(a) == Some(e.hash)).ok_or_else(|| E::Msg(format!("enemy plando: {map} has no enemy placement with the hash {:016x} in these game files", e.hash)))?;
            let (n, why): (Node, Vec<W>) = node(rf, &c, a, e)?;
            let from: String = gyaml(a).to_string();
            notes.push(line(map, e, &from));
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
    let mut out: Vec<Out> = swap_ceiling::fix(rf, have, all)?;
    if woke && !out.iter().any(|o| o.path == wake::PACK) && !wake::done(rf, have)? {
        out.push(wake::stage(rf, have)?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::extras::pos;
    use crate::difficulty::swap_plando::{self as sp, parse};
    use crate::difficulty::{self as d, Opts};

    fn game() -> Option<Romfs> {
        let root: String = std::env::var("OOTRR_ROMFS").ok()?;
        Some(Romfs::open(std::path::Path::new(&root)).unwrap())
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
        let only: Vec<String> = sp::plando_only(&t);
        let pool: Pool = Pool { here: std::collections::BTreeMap::new(), all: sc.all.clone() };
        let mut rows: Vec<String> = vec!["| Kind | Route | Placements | Unlinked | Result | Parameters copied |".to_string(), "|---|---|---|---|---|---|".to_string()];
        let mut bad: Vec<String> = Vec::new();
        for g in sp::kinds(&t) {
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
    fn four_entries_come_out_as_the_named_kind_at_the_named_point_with_the_randomizer_off_and_on() {
        let Some(mut rf) = game() else {
            return;
        };
        let (wm, wh): (String, u64) = wall_keese(&mut rf);
        let lines: Vec<String> = vec![
            "DeathMountainTrail_Child:2f912e65996ce773=Enemy_Keese".to_string(),
            "BottomOfTheWell:174b4ee636f68a3b=Enemy_Wolfos @ 12.5, 3, -40, 90".to_string(),
            "ForestTemple:d43b64999c272d7c=Enemy_Stalfos".to_string(),
            format!("{wm}:{wh:016x}=Enemy_Skullwalltula"),
        ];
        println!("plando file:\n{}\n{}", sp::SECTION, lines.join("\n"));
        let entries: Vec<Entry> = sp::parse_all(&lines).unwrap();
        assert_eq!(sp::resolve(&entries).unwrap().iter().map(|f| f.entry.clone()).collect::<Vec<Entry>>(), entries);
        let none = |_: &str| -> Option<Vec<u8>> { None };
        for mode in [Mode::Off, Mode::All] {
            let o: Opts = Opts { randomizer: mode, ..Opts::default() };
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
            if mode == Mode::Off {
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
