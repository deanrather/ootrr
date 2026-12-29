use std::collections::{BTreeMap as BM, BTreeSet as BS};

use crate::ap::export::Detect as De;
use crate::bool_exp::row_hash;
use crate::byml::{Byml as By, Node as Nd};
use crate::catalog::{Loc as Lo, Via as Vi};
use crate::difficulty::enemy_presence::KEY;
use crate::enemy_insanity::{check as ec, give as eg};
use crate::error::Res;
use crate::flags::hash_name as hn;
use crate::placement::hash_of;
use crate::pot_slice::twin as tw;
use crate::progression_places::{progression, Opts as Po};
use crate::settings::seed::SeedFile as Sf;
use crate::slice::data::Data as D;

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    pub name: String,
    pub hash: u64,
    pub files: Vec<String>,
    pub flag: String,
    pub kind: Kind,
    pub how: How,
}

pub fn is_bool(list: &By, name: &str) -> bool {
    let k: u64 = u64::from(hn(name));
    list.root.get("Data").and_then(|d| d.get("Bool")).and_then(Nd::as_arr).is_some_and(|v| v.iter().any(|r| row_hash(r) == Some(k)))
}

pub fn got(hashes: impl Iterator<Item = u64>) -> String {
    format!("{GOT}{:016x}", hashes.min().unwrap_or(0))
}

fn of_loc(l: &Lo, flag: &str, kind: Kind, how: How) -> Vec<Check> {
    l.refs.iter().map(|r| Check { name: l.name.clone(), hash: r.hash, files: r.files.clone(), flag: flag.to_string(), kind, how }).collect()
}

fn skulls(d: &D, name: &str) -> Vec<Check> {
    let hs: Vec<u64> = crate::slice::skull_names::hashes(d, name);
    let flag: String = got(hs.iter().copied());
    let mut out: Vec<Check> = Vec::new();
    for h in hs {
        let files: BS<String> = d.cat.locs.iter().flat_map(|l| &l.refs).filter(|r| r.hash == h).flat_map(|r| r.files.clone()).collect();
        out.push(Check { name: name.to_string(), hash: h, files: files.into_iter().collect(), flag: flag.clone(), kind: Kind::Skulltula, how: How::Got });
    }
    out
}

fn enemies(name: &str, staged: &[String]) -> Res<Vec<Check>> {
    let d: &crate::enemy_rando::data::Data = crate::enemy_rando::data::data()?;
    let hs: Vec<u64> = eg::members(d, name).iter().filter_map(|p| p.hash).collect();
    Ok(hs.into_iter().map(|h| Check { name: name.to_string(), hash: eg::pick_hash(h), files: staged.to_vec(), flag: ec::flag(h), kind: Kind::Enemy, how: How::Enemy }).collect())
}

fn placed(d: &D, det: &De, l: &Lo, list: &By) -> Res<Vec<Check>> {
    let kind: Kind = if l.kind == "chest" {
        Kind::Chest
    } else if crate::slice::pickups::on_ground(l) || l.kind == "key" {
        Kind::Loose
    } else {
        Kind::Other
    };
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

pub fn of(d: &D, det: &De, list: &By, staged: &[String], name: &str) -> Res<Vec<Check>> {
    if ec::is_check(name) {
        return enemies(name, staged);
    }
    if let Some(l) = d.pots.get(name) {
        return Ok(of_loc(l, &got(l.refs.iter().map(|r| r.hash)), Kind::Breakable, How::Twin));
    }
    if crate::slice::skulls::is_skull(d, name) {
        return Ok(skulls(d, name));
    }
    match d.cat.by_name(name) {
        Some(l) => placed(d, det, l, list),
        None => Ok(Vec::new()),
    }
}

pub fn checks(d: &D, seed: &Sf, list: &By, o: &Po, staged: &[String]) -> Res<BM<String, Vec<Check>>> {
    let det: De = De::load()?;
    let mut out: BM<String, Vec<Check>> = BM::new();
    for (name, item) in &seed.placements {
        if progression(d, o, item) {
            out.insert(name.clone(), of(d, &det, list, staged, name)?);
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

pub fn seat(y: &By, c: &Check) -> Option<(Nd, Check)> {
    if c.how != How::Twin {
        return find(y, c.hash).map(|a| (a, c.clone()));
    }
    if let Some(a) = find(y, tw::twin_hash(c.hash))
        && let Some(flag) = waits_for(&a, tw::FLAG_HEAD)
    {
        return Some((a, Check { flag, how: How::Game, ..c.clone() }));
    }
    find(y, c.hash).map(|a| (a, Check { how: How::Got, ..c.clone() }))
}
