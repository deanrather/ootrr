use std::collections::{BTreeMap as BM, BTreeSet as BS};

use crate::agony_stone::got::watchable;
use crate::ap::export::Detect as De;
use crate::bool_exp::row_hash;
use crate::byml::{Byml as By, Node as Nd};
use crate::catalog::{Loc as Lo, Via as Vi};
use crate::difficulty::ambush::vec3;
use crate::difficulty::enemy_presence::KEY;
use crate::enemy_insanity::{check as ec, give as eg};
use crate::enemy_rando::gate_lock::map_of;
use crate::error::Res;
use crate::flags::hash_name as hn;
use crate::placement::hash_of;
use crate::pot_slice::twin as tw;
use crate::progression_places::{progression, Opts as Po};
use crate::settings::seed::SeedFile as Sf;
use crate::slice::data::Data as D;
use crate::slice::skulls::KIND;

pub const GOT: &str = "Ootrr_AgonyGot_";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Chest,
    Breakable,
    Skulltula,
    Loose,
    Enemy,
    Other,
}

pub const KINDS: [(Kind, &str); 6] = [
    (Kind::Chest, "chests"),
    (Kind::Breakable, "breakables"),
    (Kind::Skulltula, "Gold Skulltulas"),
    (Kind::Loose, "loose pickups"),
    (Kind::Enemy, "enemy drops"),
    (Kind::Other, "other spots"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Game,
    Twin,
    Enemy,
    Got,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Density {
    Isolated,
    Medium,
    Dense,
}

pub const CROWD_M: f32 = 10.0;

pub fn density(others_within_10_m: usize) -> Density {
    match others_within_10_m {
        0 => Density::Isolated,
        1..=3 => Density::Medium,
        _ => Density::Dense,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    pub name: String,
    pub hash: u64,
    pub files: Vec<String>,
    pub flag: String,
    pub kind: Kind,
    pub how: How,
    pub key: bool,
    pub density: Density,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tracked {
    pub checks: Vec<Check>,
    pub skipped: BM<Kind, usize>,
    pub unseen: BS<(Kind, String)>,
}

pub fn is_bool(list: &By, name: &str) -> bool {
    let k: u64 = u64::from(hn(name));
    list.root.get("Data").and_then(|d| d.get("Bool")).and_then(Nd::as_arr).is_some_and(|v| v.iter().any(|r| row_hash(r) == Some(k)))
}

pub fn got(hashes: impl Iterator<Item = u64>) -> String {
    format!("{GOT}{:016x}", hashes.min().unwrap_or(0))
}

fn of_loc(l: &Lo, flag: &str, kind: Kind, how: How) -> Vec<Check> {
    l.refs.iter().map(|r| Check { name: l.name.clone(), hash: r.hash, files: r.files.clone(), flag: flag.to_string(), kind, how, key: false, density: Density::Isolated }).collect()
}

pub fn kind_of(d: &D, name: &str) -> Kind {
    if ec::is_check(name) {
        return Kind::Enemy;
    }
    if d.pots.get(name).is_some() {
        return Kind::Breakable;
    }
    if crate::slice::skulls::is_skull(d, name) {
        return Kind::Skulltula;
    }
    match d.cat.by_name(name) {
        Some(l) if l.kind == "chest" => Kind::Chest,
        Some(l) if crate::slice::pickups::on_ground(l) || l.kind == "key" => Kind::Loose,
        _ => Kind::Other,
    }
}

fn skulls(d: &D, name: &str) -> Res<Vec<Check>> {
    let maps: BM<u64, Vec<String>> = crate::difficulty::gold_presence::spots(d)?;
    let hs: Vec<u64> = crate::slice::skull_names::hashes(d, name);
    let mut out: Vec<Check> = Vec::new();
    for h in hs {
        let files: Vec<String> = maps.get(&h).cloned().unwrap_or_default();
        out.push(Check { name: name.to_string(), hash: h, files, flag: crate::debug_names::skull_flag(h), kind: Kind::Skulltula, how: How::Game, key: false, density: Density::Isolated });
    }
    Ok(out)
}

fn enemies(name: &str, staged: &[String]) -> Res<Vec<Check>> {
    let d: &crate::enemy_rando::data::Data = crate::enemy_rando::data::data()?;
    let hs: Vec<u64> = eg::members(d, name).iter().filter_map(|p| p.hash).collect();
    Ok(hs.into_iter().map(|h| Check { name: name.to_string(), hash: eg::pick_hash(h), files: staged.to_vec(), flag: ec::flag(h), kind: Kind::Enemy, how: How::Enemy, key: false, density: Density::Isolated }).collect())
}

fn placed(d: &D, det: &De, l: &Lo, kind: Kind, list: &By) -> Res<Vec<Check>> {
    let (flags, _): (BS<String>, BS<String>) = det.of(d, &l.name)?;
    let known: Vec<&String> = flags.iter().filter(|f| is_bool(list, f)).collect();
    if let ([flag], 1) = (&known[..], flags.len()) {
        return Ok(of_loc(l, flag, kind, How::Game));
    }
    if kind == Kind::Loose && l.via == Vi::Actor {
        return Ok(of_loc(l, &got(l.refs.iter().map(|r| r.hash)), kind, How::Got));
    }
    Ok(Vec::new())
}

fn of(d: &D, det: &De, list: &By, staged: &[String], name: &str) -> Res<Vec<Check>> {
    match kind_of(d, name) {
        Kind::Enemy => enemies(name, staged),
        Kind::Breakable => Ok(d.pots.get(name).map(|l| of_loc(l, &got(l.refs.iter().map(|r| r.hash)), Kind::Breakable, How::Twin)).unwrap_or_default()),
        Kind::Skulltula => Ok(skulls(d, name)?.into_iter().filter(|c| is_bool(list, &c.flag)).collect()),
        kind => d.cat.by_name(name).map_or_else(|| Ok(Vec::new()), |l| placed(d, det, l, kind, list)),
    }
}

fn members<'a>(d: &'a D, seed: &'a Sf) -> BM<&'a str, Option<&'a str>> {
    let mut out: BM<&str, Option<&str>> = d.cat.locs.iter().filter(|l| l.kind == KIND).map(|l| (l.name.as_str(), None)).collect();
    out.extend(crate::slice::skull_names::extra(d).into_iter().map(|n| (n, None)));
    out.extend(seed.placements.iter().map(|(n, i)| (n.as_str(), Some(i.as_str()))));
    out
}

fn seated(y: &By, file: &str, spots: &[Check], unseen: &mut BS<(Kind, String)>) -> Vec<([f32; 3], Check)> {
    let held: BS<u64> = y.root.get("Actors").and_then(Nd::as_arr).unwrap_or(&[]).iter().filter_map(hash_of).collect();
    spots
        .iter()
        .filter(|c| held.contains(&c.hash) || c.how == How::Twin && held.contains(&tw::twin_hash(c.hash)))
        .filter_map(|c| seat(y, c))
        .filter(|(a, c)| {
            let seen: bool = c.how != How::Got || watchable(file, y, a, c.hash);
            if !seen {
                unseen.insert((c.kind, c.name.clone()));
            }
            seen
        })
        .filter_map(|(a, c)| vec3(&a, "Translate").map(|at| (at, Check { files: vec![file.to_string()], ..c })))
        .collect()
}

fn others(all: &[([f32; 3], Check)], at: &[f32; 3], name: &str) -> usize {
    let near = |p: &[f32; 3]| -> bool { p.iter().zip(at).map(|(a, b)| (a - b).powi(2)).sum::<f32>() <= CROWD_M * CROWD_M };
    all.iter().filter(|(p, c)| c.name != name && near(p)).map(|(_, c)| c.name.as_str()).collect::<BS<&str>>().len()
}

pub fn tracked(d: &D, seed: &Sf, list: &By, o: &Po, staged: &[String], mut map: impl FnMut(&str) -> Res<By>) -> Res<Tracked> {
    let det: De = De::load()?;
    let all: BM<&str, Option<&str>> = members(d, seed);
    let mut by: BM<String, Vec<Check>> = BM::new();
    for (name, item) in &all {
        let key: bool = item.is_some_and(|i| progression(d, o, i));
        for c in of(d, &det, list, staged, name)? {
            for f in &c.files {
                by.entry(f.clone()).or_default().push(Check { key, ..c.clone() });
            }
        }
    }
    let mut out: Tracked = Tracked::default();
    let mut maps: BM<&str, Vec<([f32; 3], Check)>> = BM::new();
    for (file, spots) in &by {
        maps.entry(map_of(file)).or_default().extend(seated(&map(file)?, file, spots, &mut out.unseen));
    }
    for here in maps.values() {
        out.checks.extend(here.iter().map(|(at, c)| Check { density: density(others(here, at, &c.name)), ..c.clone() }));
    }
    let met: BS<&str> = out.checks.iter().map(|c| c.name.as_str()).collect();
    out.unseen.retain(|(_, n)| !met.contains(n.as_str()));
    for name in all.keys().filter(|n| !met.contains(*n)) {
        let kind: Kind = kind_of(d, name);
        if !out.unseen.contains(&(kind, name.to_string())) {
            *out.skipped.entry(kind).or_default() += 1;
        }
    }
    Ok(out)
}

fn find(y: &By, h: u64) -> Option<Nd> {
    y.root.get("Actors").and_then(Nd::as_arr)?.iter().find(|a| hash_of(a) == Some(h)).cloned()
}

fn waits_for(a: &Nd, head: &str) -> Option<String> {
    a.get(KEY).and_then(|p| p.get("FlagName")).and_then(Nd::as_str).filter(|f| f.starts_with(head)).map(str::to_string)
}

pub fn source(y: &By, c: &Check) -> Option<Nd> {
    if c.how == How::Enemy {
        return y.root.get("Actors").and_then(Nd::as_arr)?.iter().find(|a| hash_of(a).map(eg::pick_hash) == Some(c.hash)).cloned();
    }
    find(y, c.hash)
}

pub fn seat(y: &By, c: &Check) -> Option<(Nd, Check)> {
    if c.how != How::Twin {
        return find(y, c.hash).map(|a| (a, c.clone()));
    }
    if let Some(a) = find(y, tw::twin_hash(c.hash))
        && let Some(flag) = waits_for(&a, tw::FLAG_HEAD)
    {
        return Some((a, Check { flag, how: How::Game, hash: tw::twin_hash(c.hash), ..c.clone() }));
    }
    find(y, c.hash).map(|a| (a, Check { how: How::Got, ..c.clone() }))
}
