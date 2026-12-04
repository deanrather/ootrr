use std::collections::BTreeSet as BS;
use std::fmt;

use crate::difficulty::gate_data::{self, Foe, Gate, Rule};
use crate::difficulty::gate_kills;
use crate::difficulty::gate_plan::{self, Change, Term};
use crate::difficulty::gate_scan;
use crate::difficulty::horde;
use crate::difficulty::swap;
use crate::difficulty::swap_any;
use crate::difficulty::swap_fit::{self as sf, Spot, Table};
use crate::difficulty::swap_rules;
use crate::difficulty::swap_why::{self as wy, Why as W};
use crate::error::{Error as E, Res};
use crate::settings::seed;

pub const MAX: usize = 200;
pub const SECTION: &str = "[enemies]";
pub const ITEMS: &str = "[items]";
pub const FLAG: &str = "--plando-enemy";
pub const PREFIX: &str = "Enemy_";
pub const SUGGEST: usize = 5;
pub const POINT: &str = "the point is checked at build, against the walk mesh and the placements of its room";
pub const SHAPE: &str ="hash=Kind, Map:hash=Kind, or either followed by @ x, y, z or @ x, y, z, yaw";

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub map: Option<String>,
    pub hash: u64,
    pub kind: String,
    pub at: Option<[f32; 3]>,
    pub yaw: Option<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fixed {
    pub entry: Entry,
    pub from: String,
    pub warns: Vec<String>,
}

impl fmt::Display for Entry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(m) = &self.map {
            write!(f, "{m}:")?;
        }
        write!(f, "{:016x}={}", self.hash, self.kind)?;
        if let Some(p) = self.at {
            write!(f, " @ {}, {}, {}", p[0], p[1], p[2])?;
        }
        if let Some(y) = self.yaw {
            write!(f, ", {y}")?;
        }
        Ok(())
    }
}

impl Entry {
    pub fn map(&self) -> &str {
        self.map.as_deref().unwrap_or("")
    }

    pub fn radians(&self) -> Option<f32> {
        self.yaw.map(|d| d.to_radians())
    }
}

pub fn parse(s: &str) -> Res<Entry> {
    let bad = || E::Msg(format!("enemy plando entry {s:?} must look like {SHAPE}"));
    let (l, r): (&str, &str) = s.split_once('=').ok_or_else(bad)?;
    let (map, h): (Option<String>, &str) = match l.trim().rsplit_once(':') {
        Some((m, h)) => (Some(m.trim().to_string()), h.trim()),
        None => (None, l.trim()),
    };
    if map.as_deref() == Some("") {
        return Err(bad());
    }
    let hex: &str = h.strip_prefix("0x").unwrap_or(h);
    let hash: u64 = u64::from_str_radix(hex, 16).map_err(|_| bad())?;
    if let Some(k) = swap::keep(hash) {
        return Err(E::Msg(format!("enemy plando: {hash:016x} stays as it is and takes no plando: {k}")));
    }
    let (k, at): (&str, Option<&str>) = match r.split_once('@') {
        Some((k, a)) => (k.trim(), Some(a.trim())),
        None => (r.trim(), None),
    };
    if k.is_empty() || k.contains(char::is_whitespace) {
        return Err(bad());
    }
    let nums: Vec<f32> = match at {
        Some(a) => a.split(',').map(|x| x.trim().parse::<f32>().ok().filter(|v| v.is_finite()).ok_or_else(bad)).collect::<Res<Vec<f32>>>()?,
        None => Vec::new(),
    };
    let (at, yaw): (Option<[f32; 3]>, Option<f32>) = match nums.as_slice() {
        [] if at.is_none() => (None, None),
        [x, y, z] => (Some([*x, *y, *z]), None),
        [x, y, z, w] => (Some([*x, *y, *z]), Some(*w)),
        _ => return Err(bad()),
    };
    Ok(Entry { map, hash, kind: k.to_string(), at, yaw })
}

pub fn parse_all(lines: &[String]) -> Res<Vec<Entry>> {
    lines.iter().map(|l| parse(l)).collect()
}

pub fn writable(g: &str) -> bool {
    sf::target(g).is_ok() || gate_scan::target(g).is_some()
}

pub const NEVER: &[&str] = &[
    "Enemy_Skulltula_Gold",
    "Enemy_Scrub_Business",
    "Enemy_Scrub_Deku_Brothers",
    "Enemy_Scrub_ForestStage",
    "Enemy_PhantomGanonHorse",
    "Enemy_Guay_Boss",
    "Enemy_MoblinClub_ShockWave",
    "Enemy_Poe_SistersBase",
    "Enemy_Poe_Base",
];

pub fn listed(g: &str) -> bool {
    let lists: [&[&str]; 5] = [sf::PROPS, sf::BOSS_PARTS, sf::HANDS, sf::EVENT_KINDS, NEVER];
    g.starts_with(PREFIX) && !g.starts_with(swap::BOSS) && swap::not_ready(g).is_none() && !g.contains("Manager") && !lists.iter().any(|l| l.iter().any(|x| g.starts_with(x)))
}

pub fn plando_only(t: &Table) -> Vec<String> {
    kinds(t).into_iter().filter(|g| !writable(g)).collect()
}

pub fn kinds(t: &Table) -> Vec<String> {
    let mut v: Vec<String> = t.bodies.keys().cloned().collect();
    v.extend(t.spots.values().map(|s| s.kind.clone()));
    v.extend(horde::KINDS.iter().map(|k| k.gyaml.to_string()));
    v.extend(sf::MORE.iter().map(|k| k.gyaml.to_string()));
    v.extend(gate_kills::ROOM_KINDS.iter().map(|k| k.gyaml.to_string()));
    v.extend(gate_scan::STAND_INS.iter().map(|k| k.0.to_string()));
    v.extend(crate::difficulty::copies::names().iter().map(|k| k.to_string()));
    v.push(swap_rules::GATE.gyaml.to_string());
    v.push(swap_any::BEAMOS.gyaml.to_string());
    v.retain(|g| listed(g));
    v.sort();
    v.dedup();
    v
}

pub fn kind_of(list: &[String], want: &str) -> Res<String> {
    let low: String = want.to_lowercase();
    let full: String = format!("{}{low}", PREFIX.to_lowercase());
    if let Some(k) = list.iter().find(|k| k.as_str() == want).or_else(|| list.iter().find(|k| k.to_lowercase() == low || k.to_lowercase() == full)) {
        return Ok(k.clone());
    }
    let bare: &str = low.strip_prefix(&PREFIX.to_lowercase()).unwrap_or(&low);
    let hits: Vec<&str> = list.iter().filter(|k| k.to_lowercase().contains(bare)).take(SUGGEST).map(|k| k.as_str()).collect();
    if hits.is_empty() {
        Err(E::Msg(format!("enemy plando: {want:?} is not a kind the enemy randomizer can place ({} kinds can be placed)", list.len())))
    } else {
        Err(E::Msg(format!("enemy plando: {want:?} is not a kind the enemy randomizer can place, did you mean {}?", hits.join(" or "))))
    }
}

pub fn spots_of<'a>(t: &'a Table, e: &Entry) -> Vec<&'a Spot> {
    let mut v: Vec<&Spot> = t.spots.values().filter(|s| s.hash == e.hash && e.map.as_ref().is_none_or(|m| *m == s.map)).collect();
    v.sort_by(|a, b| a.map.cmp(&b.map));
    v
}

pub fn waited<'a>(gates: &'a [Gate], map: &str, h: u64) -> Option<(&'a Gate, &'a Foe)> {
    gates.iter().filter(|g| g.map == map).find_map(|g| g.foes.iter().find(|f| f.hash == h && gate_plan::waits_on(g, f)).map(|f| (g, f)))
}

fn warn(e: &Entry, from: &str, w: W) -> String {
    format!("enemy plando: {} {:016x} ({from} -> {}) is forced past {}: {}", e.map(), e.hash, e.kind, w.key(), w.text())
}

fn logic(e: &Entry, from: &str, why: &str) -> String {
    format!("enemy plando: {} {:016x} ({from} -> {}) is not in logic: {why}", e.map(), e.hash, e.kind)
}

fn point(e: &Entry, from: &str) -> String {
    format!("enemy plando: {} {:016x} ({from} -> {}): {POINT}", e.map(), e.hash, e.kind)
}

pub fn placeable(t: &Table, g: &str) -> bool {
    writable(g) || crate::difficulty::copies::base_of(g).is_some() || t.spots.values().any(|s| s.kind == g)
}

pub fn checks(t: &Table, gates: &[Gate], rules: &[Rule], e: &Entry, s: &Spot) -> Vec<String> {
    let (ws, out): (Vec<W>, Vec<String>) = whys(t, gates, rules, e, s, false);
    let from: &str = &s.kind;
    let mut seen: BS<W> = BS::new();
    let mut lines: Vec<String> = ws.into_iter().filter(|w| seen.insert(*w)).map(|w| warn(e, from, w)).collect();
    lines.extend(out);
    lines
}

pub fn whys(t: &Table, gates: &[Gate], rules: &[Rule], e: &Entry, s: &Spot, generic: bool) -> (Vec<W>, Vec<String>) {
    let (mut ws, mut out): (Vec<W>, Vec<String>) = spot_whys(t, e, s, generic);
    let (map, to, from): (&str, &str, &str) = (&s.map, &e.kind, &s.kind);
    if let Some((g, f)) = waited(gates, map, e.hash) {
        match gate_plan::room_in(g, rules, true) {
            Err(w) => ws.push(w),
            Ok(room) => {
                if let Some(w) = gate_plan::foe_why_in(g, f, true) {
                    ws.push(w);
                } else if !gate_plan::options_in(&room, f, false, false, true).iter().any(|k| k.gyaml == to) {
                    ws.push(W::GateNoOption);
                }
            }
        }
        if !rules.iter().any(|r| r.id == g.id) {
            out.push(logic(e, from, &format!("the door of {} waits on this enemy and no reviewed logic row covers that room, so the item logic is not changed for it", g.id)));
        } else if gate_kills::of(to).is_none() {
            out.push(logic(e, from, &format!("the kill table has no entry for {to}, so the item logic of {} is not changed for it", g.id)));
        }
    }
    (ws, out)
}

pub fn spot_whys(t: &Table, e: &Entry, s: &Spot, generic: bool) -> (Vec<W>, Vec<String>) {
    let (map, to, from): (&str, &str, &str) = (&s.map, &e.kind, &s.kind);
    let mut ws: Vec<W> = Vec::new();
    if let Some(w) = wy::map_as(map, true) {
        ws.push(w);
    }
    if let Err(w) = sf::source(from) {
        ws.push(w);
    }
    if t.kept_room(map, e.hash) {
        ws.push(W::KeptRoom);
    }
    if !generic
        && let Err(w) = sf::target(to)
    {
        ws.push(w);
    }
    if swap::NO_TARGET.contains(&to) {
        ws.push(W::NoTarget);
    }
    if to == from {
        ws.push(W::SameKind);
    }
    if swap::kept_in(map, to, true) {
        ws.push(W::KeptKind);
    }
    if to == swap_any::LIKE_LIKE && swap_any::TUNIC_MAPS.iter().any(|m| map.starts_with(m)) {
        ws.push(W::Tunic);
    }
    let mut out: Vec<String> = Vec::new();
    if e.at.is_some() {
        out.push(point(e, from));
    } else if let Err(w) = t.why(crate::difficulty::tektites::plain(to), s) {
        ws.push(w);
    }
    if swap::ALL_SOURCES.contains(&from) && swap::SOURCE_MAPS.iter().any(|m| map.starts_with(m)) {
        out.push(logic(e, from, "the item logic counts on this Deku Baba for Deku Sticks and Deku Nuts and still does"));
    }
    (ws, out)
}

pub fn resolve(entries: &[Entry]) -> Res<Vec<Fixed>> {
    if entries.is_empty() {
        return Ok(Vec::new());
    }
    if entries.len() > MAX {
        return Err(E::Msg(format!("enemy plando: at most {MAX} entries are allowed")));
    }
    let t: Table = sf::table()?;
    let gates: Vec<Gate> = gate_data::catalog()?;
    let rules: Vec<Rule> = gate_data::rules()?;
    let list: Vec<String> = kinds(&t);
    let mut out: Vec<Fixed> = Vec::with_capacity(entries.len());
    for e in entries {
        let found: Vec<&Spot> = spots_of(&t, e);
        let s: &Spot = match found.as_slice() {
            [s] => s,
            [] => {
                return Err(E::Msg(match &e.map {
                    Some(m) => format!("enemy plando: {m} has no enemy placement with the hash {:016x}", e.hash),
                    None => format!("enemy plando: no enemy placement in the game has the hash {:016x}", e.hash),
                }))
            }
            many => {
                let maps: Vec<&str> = many.iter().map(|s| s.map.as_str()).collect();
                return Err(E::Msg(format!("enemy plando: the hash {:016x} is in {} maps ({}), write it as Map:{:016x}", e.hash, maps.len(), maps.join(", "), e.hash)));
            }
        };
        let kind: String = kind_of(&list, &e.kind)?;
        if !placeable(&t, &kind) {
            return Err(E::Msg(format!("enemy plando: {kind} cannot be placed, the enemy randomizer has no kind data for it and no enemy placement in its fit table is one")));
        }
        if out.iter().any(|x| x.entry.hash == e.hash && x.entry.map() == s.map) {
            return Err(E::Msg(format!("enemy plando: {} {:016x} is given more than once", s.map, e.hash)));
        }
        let entry: Entry = Entry { map: Some(s.map.clone()), hash: e.hash, kind, at: e.at, yaw: e.yaw };
        if !seed::ident_ok(&entry.to_string()) {
            return Err(E::Msg(format!("enemy plando: the entry {entry} is longer than {} bytes once written to the seed file", seed::MAX_ID_BYTES)));
        }
        let warns: Vec<String> = checks(&t, &gates, &rules, &entry, s);
        out.push(Fixed { entry, from: s.kind.clone(), warns });
    }
    Ok(out)
}

pub fn gate_changes(entries: &[Entry]) -> Res<Vec<Change>> {
    if entries.is_empty() {
        return Ok(Vec::new());
    }
    let gates: Vec<Gate> = gate_data::catalog()?;
    Ok(entries
        .iter()
        .filter_map(|e| waited(&gates, e.map(), e.hash).map(|(g, f)| Change { gate: g.id.clone(), map: g.map.clone(), room: g.room, hash: e.hash, from: f.kind.clone(), to: e.kind.clone() }))
        .collect())
}

pub fn merged(base: Vec<Change>, forced: &[Change]) -> Vec<Change> {
    let mut out: Vec<Change> = base.into_iter().filter(|c| !forced.iter().any(|f| f.map == c.map && f.hash == c.hash)).collect();
    out.extend(forced.iter().cloned());
    out
}

pub fn in_logic(changes: Vec<Change>, forced: &[Change], every: bool) -> Vec<Change> {
    changes.into_iter().filter(|c| !forced.iter().any(|f| f.map == c.map && f.hash == c.hash) || if every { gate_plan::helper_of(&c.to).is_some() } else { gate_kills::of(&c.to).is_some() }).collect()
}

pub fn terms(changes: &[Change], all: bool, every: bool, forced: &[Change]) -> Res<Vec<Term>> {
    let gates: Vec<Gate> = gate_data::catalog()?;
    let rules: Vec<Rule> = crate::difficulty::gate_derive::rules_for(all && every)?;
    let mut live: Vec<Rule> = gate_plan::live(&gates, &rules, all);
    let more: Vec<Rule> = rules.iter().filter(|r| forced.iter().any(|f| f.gate == r.id) && !live.iter().any(|x| x.id == r.id)).cloned().collect();
    live.extend(more);
    Ok(gate_plan::terms_of(&live, changes))
}

pub fn report(fixed: &[Fixed]) -> Vec<String> {
    if fixed.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<String> = vec![format!("Enemy plando: {} enemy placements were fixed by hand.", fixed.len())];
    out.extend(fixed.iter().flat_map(|f| f.warns.iter().cloned()));
    out
}

pub fn spoiler(fixed: &[Fixed]) -> String {
    if fixed.is_empty() {
        return String::new();
    }
    let mut t: String = format!("Enemy plando, {} placed\n", fixed.len());
    for f in fixed {
        let e: &Entry = &f.entry;
        let at: String = match (e.at, e.yaw) {
            (Some(p), Some(y)) => format!(" at {}, {}, {} facing {y} degrees", p[0], p[1], p[2]),
            (Some(p), None) => format!(" at {}, {}, {}", p[0], p[1], p[2]),
            _ => " at its own spot".to_string(),
        };
        t.push_str(&format!("  {} {:016x}: {} -> {}{at}\n", e.map(), e.hash, f.from, e.kind));
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::enemy_data::Anchor;

    const ID: &str = "InsideTheDekuTree/InsideTheDekuTree_Level_Room_00";

    fn spot(map: &str, h: u64, kind: &str, medium: &str, clear: Option<f32>) -> Spot {
        let c: f64 = clear.map_or(9.0, f64::from);
        let on: Vec<(Anchor, f64, f64)> = match medium {
            "water" => vec![(Anchor::WaterSurface, c, 100.0), (Anchor::Underwater, c, 100.0)],
            _ => vec![(Anchor::Floor, c, 100.0), (Anchor::Air, c, 100.0)],
        };
        sf::made(map, h, kind, &on)
    }

    #[test]
    fn entries_read_a_hash_a_kind_and_an_optional_map_point_and_facing() {
        let a: Entry = parse(" 0cd202c9be7130c3 = Enemy_Keese ").unwrap();
        assert_eq!(a, Entry { map: None, hash: 0x0cd2_02c9_be71_30c3, kind: "Enemy_Keese".to_string(), at: None, yaw: None });
        let b: Entry = parse("Graveyard_Child:0x174b4ee636f68a3b=Stalfos @ 1.5, -2, 30.25").unwrap();
        assert_eq!(b, Entry { map: Some("Graveyard_Child".to_string()), hash: 0x174b_4ee6_36f6_8a3b, kind: "Stalfos".to_string(), at: Some([1.5, -2.0, 30.25]), yaw: None });
        let c: Entry = parse("1=Enemy_Wolfos@0,0,0,90").unwrap();
        assert_eq!((c.at, c.yaw), (Some([0.0, 0.0, 0.0]), Some(90.0)));
        assert!((c.radians().unwrap() - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        for x in [a, b, c] {
            assert_eq!(parse(&x.to_string()).unwrap(), x, "{x}");
        }
        for bad in ["", "nothing", "=Enemy_Keese", "zz=Enemy_Keese", "1=", "1=Enemy Keese", ":1=Enemy_Keese", "1=Enemy_Keese @", "1=Enemy_Keese @ 1, 2", "1=Enemy_Keese @ 1, 2, 3, 4, 5", "1=Enemy_Keese @ 1, nan, 3", "1=Enemy_Keese @ 1, x, 3"] {
            let e: String = parse(bad).unwrap_err().to_string();
            assert!(e.contains("must look like"), "{bad}: {e}");
        }
    }

    #[test]
    fn kinds_are_found_with_or_without_the_prefix_and_unknown_ones_are_named() {
        let t: Table = sf::table().unwrap();
        let list: Vec<String> = kinds(&t);
        println!("enemy plando accepts {} kinds: {}", list.len(), list.join(", "));
        assert!(list.len() >= 26, "{}", list.len());
        for k in ["Enemy_Stalfos", "Enemy_Wallmaster", "Enemy_Keese", "Enemy_Skullwalltula", "Enemy_Octorok", "Enemy_IronKnuckle_Silver", "Enemy_Moblin"] {
            assert!(list.iter().any(|x| x == k), "{k}");
        }
        for k in &list {
            assert!(!k.starts_with(swap::BOSS) && swap::not_ready(k).is_none(), "{k}");
        }
        assert!(list.iter().any(|x| x == "Enemy_DarkLink_Roam") && list.iter().any(|x| x == "Enemy_MiddleBoss_DarkLink"), "Dark Link and his copy are placeable by hand");
        assert!(!list.iter().any(|x| x.starts_with("Enemy_MiddleBoss_DarkLink_")), "a Dark Link part is not a kind");
        for k in ["Enemy_Skulltula_Gold", "Enemy_Scrub_Business_Seed", "Enemy_GhostPicturePerformer_Poe_Amy", "Enemy_KotakeKoumeBattleManager", "Enemy_Poe_Big"] {
            assert!(!list.iter().any(|x| x == k), "{k}");
        }
        for k in ["Enemy_TrickyDoor", "Enemy_TrickyDoor_SpiritTemple", "Enemy_CrazyFloorTile"] {
            assert!(list.iter().any(|x| x == k), "{k}: placeable by hand");
            assert!(crate::difficulty::gate_kills::never(k) && !crate::difficulty::gate_kills::pool_in(true).contains(&k), "{k}: never in a kill room");
        }
        let only: Vec<String> = plando_only(&t);
        println!("plando-only kinds: {}", only.join(", "));
        assert!(only.iter().any(|k| k == "Enemy_Skullwalltula"), "{only:?}");
        assert!(only.iter().all(|k| !writable(k)));
        assert_eq!(kind_of(&list, "Enemy_Stalfos").unwrap(), "Enemy_Stalfos");
        assert_eq!(kind_of(&list, "stalfos").unwrap(), "Enemy_Stalfos");
        let e: String = kind_of(&list, "Enemy_DungeonBoss_Goma").unwrap_err().to_string();
        assert!(e.contains("Enemy_DungeonBoss_Goma") && e.contains("is not a kind"), "{e}");
        let near: String = kind_of(&list, "Stalf").unwrap_err().to_string();
        assert!(near.contains("did you mean") && near.contains("Enemy_Stalfos"), "{near}");
    }

    #[test]
    fn an_unknown_or_doubled_or_shared_hash_stops_generation_naming_it() {
        let e: String = resolve(&[parse("0123456789abcdef=Enemy_Keese").unwrap()]).unwrap_err().to_string();
        assert!(e.contains("0123456789abcdef") && e.contains("no enemy placement"), "{e}");
        let t: Table = sf::table().unwrap();
        let s: &Spot = t.spots.values().find(|s| s.kind == "Enemy_Keese" && swap::keep(s.hash).is_none()).unwrap();
        let one: String = format!("{}:{:016x}=Enemy_Wolfos", s.map, s.hash);
        let twice: String = resolve(&[parse(&one).unwrap(), parse(&one).unwrap()]).unwrap_err().to_string();
        assert!(twice.contains("more than once"), "{twice}");
        let wrong: String = resolve(&[parse(&format!("{}:{:016x}=Enemy_Wolfos", "NoSuchMap", s.hash)).unwrap()]).unwrap_err().to_string();
        assert!(wrong.contains("NoSuchMap has no enemy placement"), "{wrong}");
        let kind: String = resolve(&[parse(&format!("{:016x}=Enemy_NoSuchKind", s.hash)).unwrap()]).unwrap_err().to_string();
        assert!(kind.contains("Enemy_NoSuchKind"), "{kind}");
        let mut by: std::collections::BTreeMap<u64, Vec<&str>> = std::collections::BTreeMap::new();
        for x in t.spots.values() {
            by.entry(x.hash).or_default().push(&x.map);
        }
        if let Some((h, _)) = by.iter().find(|(_, v)| v.len() > 1) {
            let direct: Entry = Entry { map: None, hash: *h, kind: "Enemy_Wolfos".to_string(), at: None, yaw: None };
            let e: String = resolve(&[direct]).unwrap_err().to_string();
            assert!(e.contains("write it as Map:"), "{e}");
        }
    }

    #[test]
    fn a_forced_entry_reports_each_rule_it_skips_and_a_fitting_one_reports_none() {
        let t: Table = sf::table().unwrap();
        let gates: Vec<Gate> = Vec::new();
        let rules: Vec<Rule> = Vec::new();
        let dry: Spot = spot("HyruleField", 9, "Enemy_Keese", "floor", Some(10.0));
        let e: Entry = Entry { map: Some("HyruleField".to_string()), hash: 9, kind: "Enemy_Octorok".to_string(), at: None, yaw: None };
        let w: Vec<String> = checks(&t, &gates, &rules, &e, &dry);
        assert!(w.iter().any(|l| l.contains(W::FitMedium.key()) && l.contains("HyruleField 0000000000000009")), "{w:?}");
        let tight: Spot = spot("HyruleField", 9, "Enemy_Keese", "floor", Some(0.1));
        let big: Entry = Entry { kind: "Enemy_IronKnuckle_Silver".to_string(), ..e.clone() };
        let w: Vec<String> = checks(&t, &gates, &rules, &big, &tight);
        assert!(w.iter().any(|l| l.contains(W::FitWide.key())), "{w:?}");
        let open: Spot = spot("HyruleField", 9, "Enemy_Keese", "floor", Some(10.0));
        let fine: Entry = Entry { kind: "Enemy_Wolfos".to_string(), ..e.clone() };
        assert_eq!(checks(&t, &gates, &rules, &fine, &open), Vec::<String>::new());
        let same: Entry = Entry { kind: "Enemy_Keese".to_string(), ..e };
        assert!(checks(&t, &gates, &rules, &same, &open).iter().any(|l| l.contains(W::SameKind.key())));
    }

    #[test]
    fn a_forced_kind_in_a_kill_room_takes_the_rooms_logic_row_or_says_it_is_not_in_logic() {
        let gates: Vec<Gate> = gate_data::catalog().unwrap();
        let rules: Vec<Rule> = gate_data::rules().unwrap();
        let t: Table = sf::table().unwrap();
        let (g, f): (&Gate, &Foe) = gates.iter().filter(|g| rules.iter().any(|r| r.id == g.id && r.swap)).find_map(|g| g.foes.iter().find(|f| gate_plan::waits_on(g, f)).map(|f| (g, f))).unwrap();
        let e: Entry = Entry { map: Some(g.map.clone()), hash: f.hash, kind: "Enemy_Wolfos".to_string(), at: None, yaw: None };
        let ch: Vec<Change> = gate_changes(std::slice::from_ref(&e)).unwrap();
        assert_eq!(ch.len(), 1);
        assert_eq!((ch[0].gate.as_str(), ch[0].to.as_str(), ch[0].from.as_str()), (g.id.as_str(), "Enemy_Wolfos", f.kind.as_str()));
        let ts: Vec<Term> = terms(&ch, false, false, &ch).unwrap();
        assert!(ts.iter().any(|x| x.gate == g.id && x.term.split(" and ").any(|h| Some(h.to_string()) == gate_plan::helper_of("Enemy_Wolfos"))), "{ts:?}");
        assert!(terms(&ch, false, false, &[]).unwrap().iter().all(|x| x.gate != g.id) || g.mech == gate_data::COUNTER);
        let s: Spot = t.spot(&g.map, f.hash).cloned().unwrap_or_else(|| spot(&g.map, f.hash, &f.kind, "floor", Some(10.0)));
        assert!(!checks(&t, &gates, &rules, &e, &s).iter().any(|l| l.contains("is not in logic")));
        assert!(gate_kills::of("Enemy_Octorok").is_none(), "the Octorok needs no kill row for this test");
        let odd: Entry = Entry { kind: "Enemy_Octorok".to_string(), ..e.clone() };
        let ow: Vec<String> = checks(&t, &gates, &rules, &odd, &s);
        assert!(ow.iter().any(|l| l.contains("is not in logic") && l.contains("kill table has no entry for Enemy_Octorok")), "{ow:?}");
        let oc: Vec<Change> = gate_changes(std::slice::from_ref(&odd)).unwrap();
        assert_eq!(oc.len(), 1);
        let base: Vec<Change> = vec![Change { to: "Enemy_Wolfos".to_string(), ..oc[0].clone() }];
        assert_eq!(merged(base.clone(), &oc), oc);
        assert!(in_logic(merged(base, &oc), &oc, false).is_empty(), "the forced kind replaces the randomized one and stays out of the logic");
        assert!(terms(&in_logic(oc.clone(), &oc, false), false, false, &oc).unwrap().iter().all(|x| x.gate != g.id) || g.mech == gate_data::COUNTER);
        let none: Vec<Rule> = Vec::new();
        assert!(checks(&t, &gates, &none, &e, &s).iter().any(|l| l.contains("no reviewed logic row")));
    }

    #[test]
    fn a_point_leaves_the_fit_of_the_old_spot_unjudged_and_says_it_is_checked_at_build() {
        let t: Table = sf::table().unwrap();
        let dry: Spot = spot("HyruleField", 9, "Enemy_Keese", "floor", Some(10.0));
        let here: Entry = Entry { map: Some("HyruleField".to_string()), hash: 9, kind: "Enemy_Octorok".to_string(), at: None, yaw: None };
        let there: Entry = Entry { at: Some([1.0, 2.0, 3.0]), ..here.clone() };
        let a: Vec<String> = checks(&t, &[], &[], &here, &dry);
        let b: Vec<String> = checks(&t, &[], &[], &there, &dry);
        println!("own spot: {a:?}\nmoved: {b:?}");
        assert!(a.iter().any(|l| l.contains(W::FitMedium.key())) && !a.iter().any(|l| l.contains(POINT)), "{a:?}");
        assert!(!b.iter().any(|l| l.contains(W::FitMedium.key())), "{b:?}");
        assert_eq!(b.iter().filter(|l| l.contains(POINT)).count(), 1, "{b:?}");
        let same: Entry = Entry { kind: "Enemy_Keese".to_string(), ..there };
        assert!(checks(&t, &[], &[], &same, &dry).iter().any(|l| l.contains(W::SameKind.key())));
    }

    #[test]
    fn a_forced_deku_baba_that_the_logic_counts_on_is_said_to_be_still_in_logic() {
        let t: Table = sf::table().unwrap();
        let e: Entry = Entry { map: Some("InsideTheDekuTree".to_string()), hash: 9, kind: "Enemy_Wolfos".to_string(), at: None, yaw: None };
        for from in swap::ALL_SOURCES {
            let s: Spot = spot("InsideTheDekuTree", 9, from, "floor", Some(10.0));
            let w: Vec<String> = checks(&t, &[], &[], &e, &s);
            assert!(w.iter().any(|l| l.contains("is not in logic") && l.contains("Deku Sticks and Deku Nuts")), "{from}: {w:?}");
        }
        let field: Spot = spot("HyruleField", 9, "Enemy_Dekubaba", "floor", Some(10.0));
        let e: Entry = Entry { map: Some("HyruleField".to_string()), ..e };
        assert!(!checks(&t, &[], &[], &e, &field).iter().any(|l| l.contains("Deku Sticks")));
    }

    #[test]
    fn a_kind_with_no_data_and_no_spot_in_the_fit_table_is_refused_at_generate_by_name() {
        let t: Table = sf::table().unwrap();
        let s: &Spot = t.spots.values().find(|s| s.kind == "Enemy_Keese" && swap::keep(s.hash).is_none()).unwrap();
        let bad: Vec<String> = kinds(&t).into_iter().filter(|g| !placeable(&t, g)).collect();
        println!("{} kinds are refused at generate: {}", bad.len(), bad.join(", "));
        assert!(!bad.is_empty());
        for g in &bad {
            let e: String = resolve(&[parse(&format!("{}:{:016x}={g}", s.map, s.hash)).unwrap()]).unwrap_err().to_string();
            assert!(e.contains(g.as_str()) && e.contains("cannot be placed"), "{e}");
        }
        assert!(placeable(&t, "Enemy_Wolfos") && placeable(&t, "Enemy_Skullwalltula"));
        assert!(resolve(&[parse(&format!("{}:{:016x}=Enemy_Wolfos", s.map, s.hash)).unwrap()]).is_ok());
    }

    #[test]
    fn an_entry_too_long_for_the_seed_file_stops_generation() {
        let t: Table = sf::table().unwrap();
        let s: &Spot = t.spots.values().find(|s| s.kind == "Enemy_Keese" && swap::keep(s.hash).is_none()).unwrap();
        let tiny: f32 = 1e-30;
        let e: Entry = Entry { map: Some(s.map.clone()), hash: s.hash, kind: "Enemy_Wolfos".to_string(), at: Some([tiny, tiny, tiny]), yaw: Some(tiny) };
        assert!(e.to_string().len() > seed::MAX_ID_BYTES, "{e}");
        assert_eq!(parse(&e.to_string()).unwrap(), e);
        let err: String = resolve(std::slice::from_ref(&e)).unwrap_err().to_string();
        assert!(err.contains("longer than") && err.contains(&format!("{:016x}", s.hash)), "{err}");
        let short: Entry = Entry { at: Some([1.0, 2.0, 3.0]), yaw: None, ..e };
        let ok: Vec<Fixed> = resolve(std::slice::from_ref(&short)).unwrap();
        assert!(seed::ident_ok(&ok[0].entry.to_string()));
    }

    #[test]
    fn no_entries_change_nothing() {
        assert!(resolve(&[]).unwrap().is_empty());
        assert!(gate_changes(&[]).unwrap().is_empty());
        let base: Vec<Change> = vec![Change { gate: ID.to_string(), map: "m".to_string(), room: None, hash: 1, from: "a".to_string(), to: "b".to_string() }];
        assert_eq!(merged(base.clone(), &[]), base);
        assert_eq!(in_logic(base.clone(), &[], false), base);
        assert_eq!(in_logic(base.clone(), &[], true), base);
        assert!(report(&[]).is_empty() && spoiler(&[]).is_empty());
    }

    #[test]
    fn in_every_a_forced_wide_kind_with_a_kill_helper_in_the_enemy_data_stays_in_the_logic() {
        let c: Change = Change { gate: ID.to_string(), map: "m".to_string(), room: None, hash: 1, from: "Enemy_Skulltula".to_string(), to: "Enemy_Stalfos_ForChild".to_string() };
        assert!(gate_kills::of(&c.to).is_none() && gate_plan::helper_of(&c.to).is_some());
        let forced: Vec<Change> = vec![c.clone()];
        assert!(in_logic(forced.clone(), &forced, false).is_empty());
        assert_eq!(in_logic(forced.clone(), &forced, true), forced);
        let none: Change = Change { to: "Enemy_NoSuchKind".to_string(), ..c };
        assert!(in_logic(vec![none.clone()], &[none], true).is_empty());
    }

    #[test]
    fn plando_onto_a_kept_placement_is_refused_with_its_why() {
        let d: &crate::difficulty::enemy_data::Data = crate::difficulty::enemy_data::data().unwrap();
        for p in d.kept() {
            let h: u64 = p.hash.unwrap();
            let why: &str = p.cannot_be_swapped_reason.as_deref().unwrap();
            for s in [format!("{h:016x}=Enemy_Keese"), format!("{}:{h:x}=Enemy_Keese @ 1, 2, 3", p.map)] {
                let e: String = parse(&s).unwrap_err().to_string();
                assert!(e.contains("takes no plando") && e.contains(why), "{s}: {e}");
            }
        }
        let free: &crate::difficulty::enemy_data::Placement = d.placements.iter().find(|p| p.can_be_swapped && p.hash.is_some()).unwrap();
        assert!(parse(&format!("{:016x}=Enemy_Keese", free.hash.unwrap())).is_ok());
    }
}
