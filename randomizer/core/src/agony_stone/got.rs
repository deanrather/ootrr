use std::collections::{BTreeMap as BM, BTreeSet as BS};

use crate::agony_stone::spots::Check;
use crate::ainb::build::QUERY;
use crate::ainb::{audit, retitle, Ainb as Ai};
use crate::byml::{Byml as By, Node as Nd};
use crate::difficulty::ambush::fresh;
use crate::difficulty::enemy_presence::KEY;
use crate::difficulty::gates::id_for;
use crate::difficulty::saved_flags as sf;
use crate::enemy_insanity::give::{dead_of, node_named, stem};
use crate::error::{Error as E, Res};
use crate::placement::hash_of;
use crate::pot_slice::twin::logic::{self, CHUNK, GRAPH};
use crate::pot_slice::twin::place::{claim, claimed, extend, group, Claim as Cl, GROUPS, ROOM};
use crate::pot_slice::twin::steer::file_of;
use crate::qol::Have as Hv;
use crate::romfs::Romfs as Rf;
use crate::slice::silver_rooms::mark_read;
use crate::staging::Out as Ot;

pub const BASE: &str = "Gimmick_OotrrAgonyGot";
const STATIC: &str = "_Static.bcett.byml.zs";

struct Shared {
    from: String,
    module: String,
    path: String,
    old: usize,
    graph: Ai,
}

#[derive(Default)]
pub struct Tags {
    used: BS<u16>,
}

impl Tags {
    fn names(&mut self, seed: &str) -> (String, String) {
        let mut tag: u16 = (crate::murmur::murmur3_32(seed.as_bytes(), 0) & 0xffff) as u16;
        while !self.used.insert(tag) {
            tag = tag.wrapping_add(1);
        }
        let n: String = format!("{BASE}_{tag:04x}");
        (format!("Logic/Module/{BASE}/{n}.logic.module.ain"), format!("Logic/{n}.logic.module.ainb"))
    }
}

pub struct Watch<'a> {
    file: &'a str,
    held: BM<u64, Shared>,
    free: Vec<(String, u64, String)>,
}

fn bad(m: String) -> E {
    E::Msg(format!("progressive stone of agony: {m}"))
}

fn source(rf: &Rf, have: Hv, path: &str) -> Res<Vec<u8>> {
    match have(path) {
        Some(b) => Ok(b),
        None => rf.read(path),
    }
}

fn uses(y: &By, module: &str) -> usize {
    y.root.get(GROUPS).and_then(Nd::as_arr).unwrap_or(&[]).iter().filter(|g| g.get("Logic").and_then(Nd::as_str) == Some(module)).count()
}

fn dead_node(a: &Ai, id: &str) -> Option<(usize, i16)> {
    let i: usize = node_named(a, id).ok()?;
    if a.role(i) != QUERY {
        return None;
    }
    dead_of(a, i).map(|o| (i, o))
}

fn written(a: &Ai, what: &str) -> Res<Vec<u8>> {
    let faults: Vec<String> = audit(a);
    if !faults.is_empty() {
        return Err(bad(format!("{what} no longer checks out: {}", faults.join(", "))));
    }
    let out: Vec<u8> = a.write()?;
    if Ai::parse(&out)?.write()? != out {
        return Err(bad(format!("{what} does not read back")));
    }
    Ok(out)
}

pub fn watchable(file: &str, y: &By, a: &Nd, h: u64) -> bool {
    file.ends_with(STATIC) && a.get(KEY).is_none() && (claim(y, h).is_some() || !claimed(y, h))
}

impl<'a> Watch<'a> {
    pub fn new(file: &'a str) -> Watch<'a> {
        Watch { file, held: BM::new(), free: Vec::new() }
    }

    fn share(&mut self, rf: &Rf, have: Hv, y: &By, a: &Nd, c: &Check, k: &Cl, tags: &mut Tags) -> Res<bool> {
        if !self.held.contains_key(&k.group) {
            let path: String = file_of(&k.module).ok_or_else(|| bad(format!("{} is not a graph", k.module)))?;
            let raw: Vec<u8> = source(rf, have, &path)?;
            let mut graph: Ai = Ai::parse(&raw)?;
            if dead_node(&graph, &k.id).is_none() {
                return Ok(false);
            }
            let in_room: bool = a.get("Dynamic").is_some_and(|d| d.get(ROOM).is_some());
            let s: Shared = if in_room && uses(y, &k.module) == 1 {
                Shared { from: k.module.clone(), module: k.module.clone(), path, old: raw.len(), graph }
            } else {
                let (module, path): (String, String) = tags.names(&format!("{BASE} {} {}", self.file, k.group));
                retitle(&mut graph, stem(&path));
                Shared { from: k.module.clone(), module, path, old: 0, graph }
            };
            self.held.insert(k.group, s);
        }
        let Some(s) = self.held.get_mut(&k.group) else {
            return Ok(false);
        };
        let Some((i, o)) = dead_node(&s.graph, &k.id) else {
            return Ok(false);
        };
        mark_read(&mut s.graph, i, o)?;
        sf::logic_set(&mut s.graph, &c.flag, &format!("{BASE} {:016x}", c.hash), i, o)?;
        Ok(true)
    }

    pub fn add(&mut self, rf: &Rf, have: Hv, y: &By, a: &Nd, c: &Check, tags: &mut Tags) -> Res<bool> {
        if !watchable(self.file, y, a, c.hash) {
            return Ok(false);
        }
        if let Some(k) = claim(y, c.hash) {
            return self.share(rf, have, y, a, c, &k, tags);
        }
        let Some(h) = hash_of(a) else {
            return Ok(false);
        };
        let what: &str = a.get("Gyaml").and_then(Nd::as_str).ok_or_else(|| bad(format!("{} has no actor name", c.name)))?;
        self.free.push((what.to_string(), h, c.flag.clone()));
        Ok(true)
    }

    pub fn finish(self, rf: &Rf, y: &mut By, raw: &[u8], tags: &mut Tags) -> Res<Vec<Ot>> {
        let mut outs: Vec<Ot> = Vec::new();
        for (g, s) in self.held {
            if s.module != s.from {
                extend(y, g, &s.from, &s.module, &[])?;
            }
            let z: Vec<u8> = written(&s.graph, &s.path)?;
            outs.push(Ot { path: s.path, old: s.old, new: z.len(), z });
        }
        for (n, part) in self.free.chunks(CHUNK).enumerate() {
            let (module, path): (String, String) = tags.names(&format!("{BASE} {} free {n}", self.file));
            let mut a: Ai = Ai::parse(&rf.read(GRAPH)?)?;
            retitle(&mut a, stem(&path));
            let mut refs: Vec<(String, u64)> = Vec::new();
            for (what, h, flag) in part {
                let taken: Vec<String> = refs.iter().map(|r| r.0.clone()).collect();
                let id: String = id_for(what, &format!("{BASE} {} {h}", self.file), &taken);
                let i: usize = logic::actor(&mut a, &id, None)?;
                sf::logic_set(&mut a, flag, &format!("{BASE} {h:016x}"), i, 0)?;
                refs.push((id, *h));
            }
            group(y, fresh(&[raw], &format!("{BASE} {} group {n}", self.file)), &module, &refs)?;
            let z: Vec<u8> = written(&a, &path)?;
            outs.push(Ot { path, old: 0, new: z.len(), z });
        }
        Ok(outs)
    }
}
