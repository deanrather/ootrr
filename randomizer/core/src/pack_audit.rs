use std::collections::{BTreeMap as BM, BTreeSet as BS};
use std::fs;
use std::path::{Path as P, PathBuf as PB};

use crate::ainb::Ainb;
use crate::byml::{Byml, Node};
use crate::custom_enemies::pack::{actor_file, pack_of};
use crate::difficulty::extras::EXT;
use crate::difficulty::size_data::Tier;
use crate::error::{Error as E, Res};
use crate::murmur::murmur3_32;
use crate::pickup_pack::rows::{self, ACTOR_INFO};
use crate::romfs::Romfs;
use crate::rsizetable::{Rst, TABLE_PATH as SIZES, align};
use crate::sarc::{self, Entry};

const SELECTOR: &str = "missing-selector-key";
const HELD: &str = "missing-held-actor";
const UNWIRED: &str = "unwired-ootrr-bsa";
const BLIND: &str = "blind-sight-perception";
const PARENT: &str = "missing-parent";
const TARGET: &str = "broken-selector-target";
const SIZE: &str = "undersized-bsa-rstbl";
const PATH_LEN: &str = "pack-path-too-long";
pub const MAX_PACK_PATH: usize = 159;
const AI_GLOBAL: &str = "Pack/AI.Global.Product.111.pack.zs";
const ENEMY: &str = "Enemy_";
const KEY: &str = "ActionVerbContainerSelectorKey";
const PATHS: &str = "AddActionVerbContSelectorPaths";
const DEFAULT: &str = "ActionVerbContainerSelectorPath";
const ACTION_ROOT: &str = ".action.root.";
const NO_VERB: &str = "None";
const VERBS: [(&str, &str); 2] = [("ActionVerb", "ActionVerbVariation"), ("AltActionVerb", "AltActionVerbVariation")];
const CMD: usize = 0x18;
const SIZE_BASE: f64 = 5090.0;
const SIZE_BYTE: f64 = 1.047;
const SIZE_CONTAINER: f64 = 141.2;
const SIZE_ACTION: f64 = 218.3;
const SIZE_PICK: f64 = 90.5;
const SIZE_START_END: f64 = 85.8;
const SIZE_SLACK: f64 = 213.0;
const SIZE_HEADROOM: f64 = 256.0;
const MODULE: &str = ".module";
const STR: usize = 3;
const DEPTH: usize = 32;
const SEQ_DIR: &str = "Game/BSA/ActionSeqContainer/";
const MARK: &str = "_Ootrr";
const MAIN: [&str; 2] = ["ActionAinPath", "ActionSlotMainAin"];
const HOLDERS: [&str; 2] = ["Component/ActorHolderParam/", "Component/ShooterParam/"];
const CHILD_HEAD: &str = "Work/Actor/";
const CHILD_TAIL: &str = ".engine__actor__ActorParam.gyml";
const SIGHT_ON: [&str; 2] = ["IsDiscoverEnabled", "IsAlertEnabled"];

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    pub kind: &'static str,
    pub actor: String,
    pub detail: String,
}

#[derive(Clone, Default)]
struct Graph {
    calls: Vec<String>,
    keys: Vec<String>,
    cmds: Vec<String>,
}

struct Global {
    files: BM<String, Vec<u8>>,
    seen: BM<String, Graph>,
}

struct Src<'a> {
    rf: &'a mut Romfs,
    base: Option<&'a P>,
    orphans: Vec<String>,
}

struct Fault {
    row: Option<(u32, String)>,
    detail: String,
}

struct Brain {
    comps: Node,
    bsa: Option<Node>,
    refs: Vec<String>,
    seqs: BM<String, Node>,
    lost: Vec<String>,
}

fn file_of(r: &str) -> String {
    let s: &str = r.trim_start_matches('?');
    let s: &str = s.strip_prefix("Work/").unwrap_or(s);
    match s.strip_suffix(".gyml") {
        Some(t) => format!("{t}.bgyml"),
        None => s.to_string(),
    }
}

fn graph_of(r: &str) -> String {
    let n: &str = r.rsplit('/').next().unwrap_or(r);
    format!("AI/{}.ainb", n.strip_suffix(".ain").unwrap_or(n))
}

fn merge(base: Node, over: Node) -> Node {
    match (base, over) {
        (Node::Map(b), Node::Map(o)) => {
            let mut out: Node = Node::Map(b);
            for (k, v) in o {
                let n: Node = match out.get(&k) {
                    Some(p) => merge(p.clone(), v),
                    None => v,
                };
                out.set(&k, n);
            }
            out
        }
        (_, o) => o,
    }
}

fn strings(n: &Node, out: &mut Vec<String>) {
    match n {
        Node::Str(s) => out.push(s.clone()),
        Node::Arr(a) => a.iter().for_each(|x| strings(x, out)),
        Node::Map(m) => m.iter().for_each(|x| strings(&x.1, out)),
        Node::Hash(m) => m.iter().for_each(|x| strings(&x.1, out)),
        _ => {}
    }
}

fn text<'a>(n: &'a Node, k: &str) -> Option<&'a str> {
    n.get(k).and_then(Node::as_str).filter(|s| !s.is_empty())
}

fn arr<'a>(n: &'a Node, k: &str) -> &'a [Node] {
    n.get(k).and_then(Node::as_arr).unwrap_or(&[])
}

fn hash(s: &str) -> u32 {
    murmur3_32(s.as_bytes(), 0)
}

fn verb(n: &Node, k: &str) -> Option<u32> {
    match n.get(k) {
        Some(Node::U32(v)) => Some(*v),
        Some(Node::I32(v)) => Some(*v as u32),
        _ => None,
    }
}

impl<'a> Src<'a> {
    fn new(rf: &'a mut Romfs, base: Option<&'a P>) -> Src<'a> {
        Src { rf, base, orphans: Vec::new() }
    }

    fn first(&mut self, actor: &str) -> Res<Option<(String, Vec<Entry>)>> {
        for s in stems(actor) {
            if let Some(es) = self.pack(&s)? {
                return Ok(Some((s, es)));
            }
        }
        Ok(None)
    }

    fn unzip(&mut self, r: &str) -> Res<Option<Vec<u8>>> {
        match self.read(r)? {
            Some(z) => Ok(Some(self.rf.zs.decompress(&z)?)),
            None => Ok(None),
        }
    }

    fn read(&self, r: &str) -> Res<Option<Vec<u8>>> {
        if let Some(b) = self.base {
            let p: PB = b.join(r);
            if p.is_file() {
                return Ok(Some(fs::read(p)?));
            }
        }
        self.rf.read_opt(r)
    }

    fn has(&self, r: &str) -> Res<bool> {
        Ok(self.base.is_some_and(|b| b.join(r).is_file()) || self.rf.has(r)?)
    }

    fn pack(&mut self, actor: &str) -> Res<Option<Vec<Entry>>> {
        match self.unzip(&pack_of(actor))? {
            Some(b) => Ok(Some(sarc::parse(&b)?)),
            None => Ok(None),
        }
    }

    fn find(&mut self, es: &[Entry], p: &str) -> Res<Option<Vec<u8>>> {
        if let Some(e) = sarc::get(es, p) {
            return Ok(Some(e.data.clone()));
        }
        if let Some(b) = self.read(p)? {
            return Ok(Some(b));
        }
        let actor: Option<&str> = p.strip_prefix("Actor/").and_then(|s| s.split('.').next());
        let Some(a) = actor else { return Ok(None) };
        Ok(self.pack(a)?.and_then(|o| sarc::get(&o, p).map(|e| e.data.clone())))
    }

    fn load(&mut self, es: &[Entry], p: &str, depth: usize) -> Res<Option<Node>> {
        if depth > DEPTH {
            return Err(E::Msg(format!("{p} has a parent chain that never ends")));
        }
        let Some(b) = self.find(es, p)? else { return Ok(None) };
        let mut n: Node = Byml::parse(&b)?.root;
        let Some(up) = text(&n, "$parent").map(file_of) else { return Ok(Some(n)) };
        n.remove("$parent");
        Ok(Some(match self.load(es, &up, depth + 1)? {
            Some(b) => merge(b, n),
            None => {
                self.orphans.push(format!("{p} names $parent {up}, which is missing"));
                n
            }
        }))
    }

    fn comps(&mut self, es: &[Entry], actor: &str) -> Res<Node> {
        let n: Option<Node> = self.load(es, &actor_file(actor), 0)?;
        Ok(n.and_then(|x| x.get("Components").cloned()).unwrap_or(Node::Null))
    }

    fn brain(&mut self, es: &[Entry], actor: &str) -> Res<Brain> {
        let comps: Node = self.comps(es, actor)?;
        let mut out: Brain = Brain { comps, bsa: None, refs: Vec::new(), seqs: BM::new(), lost: Vec::new() };
        let Some(at) = text(&out.comps, "BSARef").map(file_of) else { return Ok(out) };
        let Some(bsa) = self.load(es, &at, 0)? else {
            out.lost.push(at);
            return Ok(out);
        };
        strings(&bsa, &mut out.refs);
        if let Some(s) = text(&bsa, "SchedulerParamPath").map(file_of) {
            match self.load(es, &s, 0)? {
                Some(n) => strings(&n, &mut out.refs),
                None => out.lost.push(s),
            }
        }
        out.bsa = Some(bsa);
        let mut i: usize = 0;
        while i < out.refs.len() {
            let p: String = file_of(&out.refs[i]);
            i += 1;
            if !p.starts_with(SEQ_DIR) || out.seqs.contains_key(&p) || out.lost.contains(&p) {
                continue;
            }
            match self.load(es, &p, 0)? {
                Some(n) => {
                    strings(&n, &mut out.refs);
                    out.seqs.insert(p, n);
                }
                None => out.lost.push(p),
            }
        }
        Ok(out)
    }

    fn sight(&mut self, es: &[Entry], comps: &Node) -> Res<Option<bool>> {
        let Some(p) = text(comps, "PerceptionReceiverRef").map(file_of) else { return Ok(None) };
        let n: Option<Node> = self.load(es, &p, 0)?;
        let on = |s: &Node| SIGHT_ON.iter().any(|k| s.get(k) == Some(&Node::Bool(true)));
        Ok(n.as_ref().and_then(|x| x.get("SightParam")).map(on))
    }
}

fn scan(b: &[u8]) -> Res<Graph> {
    let a: Ainb = Ainb::parse(b)?;
    let mut out: Graph = Graph::default();
    out.cmds.extend(a.cmds.chunks_exact(CMD).filter_map(|c| a.pool.get(u32::from_le_bytes([c[0], c[1], c[2], c[3]]))).map(str::to_string));
    for i in 0..a.els.len() {
        let n: &str = a.el_name(i);
        if n.ends_with(MODULE) {
            out.calls.push(format!("AI/{n}.ainb"));
        }
        let own: bool = a.find_in(i, STR, KEY).and_then(|g| a.input(STR, g)).is_some_and(|x| x.src == -1);
        if let Some(k) = a.in_str(i, KEY).filter(|k| own && !k.is_empty() && !k.contains('%')) {
            out.keys.push(k.to_string());
        }
    }
    Ok(out)
}

impl Global {
    fn load(src: &mut Src) -> Res<Global> {
        let b: Vec<u8> = src.unzip(AI_GLOBAL)?.ok_or_else(|| E::Msg(format!("the game has no {AI_GLOBAL}")))?;
        let files: BM<String, Vec<u8>> = sarc::parse(&b)?.into_iter().map(|e| (e.name, e.data)).collect();
        Ok(Global { files, seen: BM::new() })
    }

    fn graph(&mut self, es: &[Entry], p: &str) -> Res<Graph> {
        let named = |e: E| E::Msg(format!("{p}: {e}"));
        if let Some(e) = sarc::get(es, p) {
            return scan(&e.data).map_err(named);
        }
        if let Some(g) = self.seen.get(p) {
            return Ok(g.clone());
        }
        let g: Graph = match self.files.get(p) {
            Some(b) => scan(b).map_err(named)?,
            None => Graph::default(),
        };
        self.seen.insert(p.to_string(), g.clone());
        Ok(g)
    }

    fn asked(&mut self, es: &[Entry], roots: &[String]) -> Res<BM<String, String>> {
        let mut out: BM<String, String> = BM::new();
        let mut done: BS<String> = BS::new();
        let mut todo: Vec<String> = roots.to_vec();
        while let Some(p) = todo.pop() {
            if !done.insert(p.clone()) {
                continue;
            }
            let g: Graph = self.graph(es, &p)?;
            todo.extend(g.calls);
            for k in g.keys {
                out.entry(k).or_insert_with(|| p.clone());
            }
        }
        Ok(out)
    }
}

fn stems(actor: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![actor.to_string()];
    for t in Tier::ALL.into_iter().filter(|t| *t != Tier::M) {
        if let Some(rest) = actor.strip_prefix(&format!("Enemy_C_{}_", t.key())) {
            out.push(format!("{ENEMY}{rest}"));
        }
    }
    out
}

fn selectors(src: &mut Src, all: &mut Global, es: &[Entry], b: &Brain) -> Res<Vec<String>> {
    let mut out: Vec<String> = b.lost.iter().map(|p| format!("{p} is missing, so its selector keys cannot be checked")).collect();
    let mut have: BS<&str> = BS::new();
    for (p, n) in &b.seqs {
        for s in n.get("ActionSeqs").and_then(Node::as_arr).unwrap_or(&[]) {
            let Some(Node::Map(m)) = s.get(PATHS) else { continue };
            for (k, v) in m {
                have.insert(k);
                let t: String = file_of(v.as_str().unwrap_or(""));
                if t.is_empty() || src.find(es, &t)?.is_none() {
                    out.push(format!("{p} registers {k}, but its selector file {t:?} is missing"));
                }
            }
        }
    }
    let roots: Vec<String> = b.refs.iter().filter(|r| r.ends_with(".ain")).map(|r| graph_of(r)).collect();
    for (k, g) in all.asked(es, &roots)? {
        if !have.contains(k.as_str()) {
            out.push(format!("{g} asks for selector key {k}, which no {PATHS} registers"));
        }
    }
    Ok(out)
}

fn picked(b: &Brain) -> BM<String, bool> {
    let mut out: BM<String, bool> = BM::new();
    for s in b.seqs.values().flat_map(|n| arr(n, "ActionSeqs")) {
        if let Some(p) = text(s, DEFAULT) {
            out.insert(file_of(p), true);
        }
        let Some(Node::Map(m)) = s.get(PATHS) else { continue };
        for p in m.iter().filter_map(|x| x.1.as_str()).filter(|p| !p.is_empty()) {
            out.entry(file_of(p)).or_insert(false);
        }
    }
    out
}

fn targets(src: &mut Src, all: &mut Global, es: &[Entry], b: &Brain) -> Res<Vec<Fault>> {
    let mut verbs: BM<u32, (String, BS<String>)> = BM::new();
    for r in b.refs.iter().filter(|r| r.contains(ACTION_ROOT)) {
        for c in all.graph(es, &graph_of(r))?.cmds {
            let (v, w): (&str, &str) = c.split_once(':').unwrap_or((&c, ""));
            verbs.entry(hash(v)).or_insert_with(|| (v.to_string(), BS::new())).1.insert(w.to_string());
        }
    }
    let none: u32 = hash(NO_VERB);
    let mut out: Vec<Fault> = Vec::new();
    for (p, default) in picked(b) {
        let Some(n) = src.load(es, &p, 0)? else {
            if default {
                out.push(Fault { row: None, detail: format!("{p} is a {DEFAULT}, but the file is missing") });
            }
            continue;
        };
        let mut refs: Vec<String> = Vec::new();
        strings(&n, &mut refs);
        for r in refs.iter().filter(|r| r.ends_with(".gyml")).map(|r| file_of(r)) {
            if src.load(es, &r, 0)?.is_none() {
                out.push(Fault { row: None, detail: format!("{p} names {r}, which is missing") });
            }
        }
        for a in arr(&n, "ActionVerbContainers").iter().flat_map(|c| arr(c, "ActionList")) {
            for (vk, wk) in VERBS {
                let Some(v) = verb(a, vk).filter(|v| *v != none) else { continue };
                let w: &str = text(a, wk).unwrap_or("");
                let detail: String = match verbs.get(&v) {
                    None => format!("{p} has {vk} {v:#010x} with variation {w:?}, but no active action graph has that verb"),
                    Some((_, ws)) if ws.contains(w) => continue,
                    Some((name, _)) => format!("{p} has {vk} {name} with variation {w:?}, but no active action graph has that variation"),
                };
                out.push(Fault { row: Some((v, w.to_string())), detail });
            }
        }
    }
    Ok(out)
}

fn broken(src: &mut Src, all: &mut Global, base: &mut Option<Global>, es: &[Entry], actor: &str, b: &Brain) -> Res<Vec<String>> {
    let mut out: Vec<Fault> = targets(src, all, es, b)?;
    if out.iter().any(|f| f.row.is_some()) {
        let mut game: Src = Src::new(&mut *src.rf, None);
        if let Some((s, old)) = game.first(actor)? {
            if base.is_none() {
                *base = Some(Global::load(&mut game)?);
            }
            if let Some(graphs) = base.as_mut() {
                let brain: Brain = game.brain(&old, &s)?;
                let had: BS<(u32, String)> = targets(&mut game, graphs, &old, &brain)?.into_iter().filter_map(|f| f.row).collect();
                out.retain(|f| f.row.as_ref().is_none_or(|r| !had.contains(r)));
            }
        }
    }
    Ok(out.into_iter().map(|f| f.detail).collect())
}

fn needed(bytes: usize, n: &Node) -> f64 {
    let cs: &[Node] = arr(n, "ActionVerbContainers");
    let acts: Vec<&Node> = cs.iter().flat_map(|c| arr(c, "ActionList")).collect();
    let picks: usize = cs.iter().map(|c| arr(c, "PickConditions").len()).sum();
    let ends: usize = acts.iter().map(|a| arr(a, "StartCondition").len() + arr(a, "EndCondition").len()).sum();
    SIZE_BASE
        + SIZE_BYTE * bytes as f64
        + SIZE_CONTAINER * cs.len() as f64
        + SIZE_ACTION * acts.len() as f64
        + SIZE_PICK * picks as f64
        + SIZE_START_END * ends as f64
}

pub fn selector_size(bytes: &[u8]) -> Res<u32> {
    let root: Node = Byml::parse(bytes)?.root;
    let n: u64 = align((needed(bytes.len(), &root) + SIZE_HEADROOM).ceil() as u64);
    u32::try_from(n).map_err(|_| E::Format("selector size does not fit in 32 bits"))
}

fn undersized(src: &mut Src, es: &[Entry], b: &Brain, table: &Rst) -> Res<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for p in picked(b).into_keys() {
        let Some(d) = src.find(es, &p)? else { continue };
        let need: f64 = needed(d.len(), &Byml::parse(&d)?.root);
        match table.get(&p) {
            Some(v) if f64::from(v) + SIZE_SLACK >= need => {}
            Some(v) => out.push(format!("{p} has {v} bytes in {SIZES}, but needs about {need:.0}")),
            None => out.push(format!("{p} has no entry in {SIZES}, but needs about {need:.0} bytes")),
        }
    }
    Ok(out)
}

fn long_paths(es: &[Entry]) -> Vec<String> {
    es.iter()
        .filter(|e| e.name.len() > MAX_PACK_PATH)
        .map(|e| format!("{} is {} bytes, over the {MAX_PACK_PATH}-byte pack path limit", e.name, e.name.len()))
        .collect()
}

fn held(src: &Src, info: &BS<String>, es: &[Entry]) -> Res<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for e in es.iter().filter(|e| e.name.ends_with(".bgyml") && HOLDERS.iter().any(|h| e.name.starts_with(h))) {
        let mut refs: Vec<String> = Vec::new();
        strings(&Byml::parse(&e.data)?.root, &mut refs);
        for c in refs.iter().filter_map(|r| r.strip_prefix(CHILD_HEAD)?.strip_suffix(CHILD_TAIL)) {
            if !src.has(&pack_of(c))? {
                out.push(format!("{} names {c}, which has no actor pack", e.name));
            } else if !info.contains(c) {
                out.push(format!("{} names {c}, which has no row in {ACTOR_INFO}", e.name));
            }
        }
    }
    Ok(out)
}

fn unwired(src: &Src, es: &[Entry], actor: &str, b: &Brain) -> Res<Vec<String>> {
    let names: Vec<String> = stems(actor);
    let mut out: Vec<String> = Vec::new();
    let main: Option<&str> = b.bsa.as_ref().and_then(|n| MAIN.iter().find_map(|k| text(n, k)));
    let active: String = main.map(graph_of).unwrap_or_default();
    let mine: Vec<String> = names.iter().map(|s| format!("AI/{s}{MARK}.action.root.ainb")).filter(|p| sarc::get(es, p).is_some()).collect();
    if !mine.contains(&active) {
        out.extend(mine.iter().map(|p| format!("{p} never loads, the active action graph is {active:?}")));
    }
    for e in es {
        let Some(owner) = e.name.strip_prefix(SEQ_DIR).filter(|n| n.ends_with(".bgyml")).and_then(|n| n.split_once(MARK)).map(|x| x.0) else { continue };
        if b.seqs.contains_key(&e.name) {
            continue;
        }
        let exact: bool = names.iter().any(|s| s == owner);
        let below: bool = names.iter().any(|s| owner.strip_prefix(s.as_str()).is_some_and(|r| r.starts_with('_')));
        if exact || (below && !src.has(&pack_of(owner))?) {
            out.push(format!("{} never loads, the active scheduler does not name it", e.name));
        }
    }
    Ok(out)
}

fn blind(src: &mut Src, actor: &str) -> Res<Vec<String>> {
    let mut game: Src = Src::new(&mut *src.rf, None);
    let Some((s, old)) = game.first(actor)? else { return Ok(Vec::new()) };
    let comps: Node = game.comps(&old, &s)?;
    if game.sight(&old, &comps)? != Some(true) {
        return Ok(Vec::new());
    }
    Ok(vec![format!("{} are both off, but the game's {s} can see", SIGHT_ON.join(" and "))])
}

fn walk(dir: &P, tail: &str, out: &mut Vec<PB>) -> Res<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    for e in fs::read_dir(dir)? {
        let p: PB = e?.path();
        if p.is_dir() {
            walk(&p, tail, out)?;
        } else if p.to_string_lossy().ends_with(tail) {
            out.push(p);
        }
    }
    Ok(())
}

fn edited(mod_romfs: &P) -> Res<BS<String>> {
    let mut ps: Vec<PB> = Vec::new();
    walk(&mod_romfs.join("Pack").join("Actor"), ".pack.zs", &mut ps)?;
    Ok(ps.iter().filter_map(|p| p.file_name()?.to_str()?.strip_suffix(".pack.zs").map(str::to_string)).collect())
}

fn placed(rf: &mut Romfs, mod_romfs: &P) -> Res<BS<String>> {
    let mut ps: Vec<PB> = Vec::new();
    walk(&mod_romfs.join("Banc"), EXT, &mut ps)?;
    let mut out: BS<String> = BS::new();
    for p in ps {
        let y: Byml = Byml::parse(&rf.zs.decompress(&fs::read(&p)?)?).map_err(|e| E::Msg(format!("{}: {e}", p.display())))?;
        let actors: &[Node] = y.root.get("Actors").and_then(Node::as_arr).unwrap_or(&[]);
        out.extend(actors.iter().filter_map(|a| text(a, "Gyaml")).filter(|g| g.starts_with(ENEMY)).map(str::to_string));
    }
    Ok(out)
}

fn inspect(src: &mut Src, all: &mut Global, base: &mut Option<Global>, info: &BS<String>, table: Option<&Rst>, actor: &str, own: bool) -> Res<Vec<Finding>> {
    src.orphans.clear();
    let to = |kind: &'static str, ds: Vec<String>| ds.into_iter().map(move |detail| Finding { kind, actor: actor.to_string(), detail });
    let Some(es) = src.pack(actor)? else {
        return Ok(to(HELD, vec!["is placed on a map but has no actor pack".to_string()]).collect());
    };
    let mut out: Vec<Finding> = Vec::new();
    out.extend(to(PATH_LEN, long_paths(&es)));
    if own {
        out.extend(to(HELD, held(src, info, &es)?));
    }
    if !actor.starts_with(ENEMY) {
        return Ok(out);
    }
    let b: Brain = src.brain(&es, actor)?;
    let sees: Option<bool> = src.sight(&es, &b.comps)?;
    out.extend(to(SELECTOR, selectors(src, all, &es, &b)?));
    out.extend(to(TARGET, broken(src, all, base, &es, actor, &b)?));
    if own {
        out.extend(to(UNWIRED, unwired(src, &es, actor, &b)?));
        if sees == Some(false) {
            out.extend(to(BLIND, blind(src, actor)?));
        }
        if let Some(t) = table {
            out.extend(to(SIZE, undersized(src, &es, &b, t)?));
        }
    }
    out.extend(to(PARENT, std::mem::take(&mut src.orphans)));
    Ok(out)
}

pub fn audit(rf: &mut Romfs, mod_romfs: &P) -> Res<Vec<Finding>> {
    if !mod_romfs.join("Pack").join("Actor").is_dir() && !mod_romfs.join("Banc").is_dir() {
        let child: PB = mod_romfs.join("romfs");
        let hint: String = if child.is_dir() { format!(" (pass {})", child.display()) } else { String::new() };
        return Err(E::Msg(format!("{} has neither Pack/Actor nor Banc{hint}", mod_romfs.display())));
    }
    let own: BS<String> = edited(mod_romfs)?;
    let mut actors: BS<String> = placed(rf, mod_romfs)?;
    actors.extend(own.iter().cloned());
    let mut src: Src = Src::new(rf, Some(mod_romfs));
    let mut all: Global = Global::load(&mut src)?;
    let mut base: Option<Global> = None;
    let table: Vec<u8> = src.unzip(ACTOR_INFO)?.ok_or_else(|| E::Msg(format!("the game has no {ACTOR_INFO}")))?;
    let info: BS<String> = rows::index(&Byml::parse(&table)?).keys().map(|k| k.to_string()).collect();
    let sizes: Option<Rst> = src.unzip(SIZES)?.map(|b| Rst::parse(&b)).transpose()?;
    let mut out: Vec<Finding> = Vec::new();
    for a in &actors {
        out.extend(inspect(&mut src, &mut all, &mut base, &info, sizes.as_ref(), a, own.contains(a)).map_err(|e| E::Msg(format!("{a}: {e}")))?);
    }
    out.sort();
    out.dedup();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::tests::{node, synth};
    use crate::zs;

    const BSA: &str = "Component/BSAParam/T.game__component__BSAParam.bgyml";
    const SCHED: &str = "BSA/SchedulerParam/T.game__bsa__SchedulerParam.bgyml";
    const SENSE: &str = "Component/PerceptionReceiverParam/T.game__component__PerceptionReceiverParam.bgyml";
    const SEQ: &str = "Game/BSA/ActionSeqContainer/T_LandBattle.game__bsa__ActionSeqContainer.bgyml";
    const PICK: &str = "Game/BSA/ActionVerbContainerSelector/T.game__bsa__ActionVerbContainerSelector.bgyml";
    const HOLD: &str = "Component/ActorHolderParam/T.game__component__ActorHolderParam.bgyml";

    fn s(v: &str) -> Node {
        Node::Str(v.to_string())
    }

    fn map(xs: Vec<(&str, Node)>) -> Node {
        let mut out: Node = Node::Map(Vec::new());
        for (k, v) in xs {
            out.set(k, v);
        }
        out
    }

    fn file(name: &str, root: Node) -> Entry {
        Entry { name: name.to_string(), data: Byml { root, version: 7, big: false }.write().unwrap() }
    }

    fn graph(name: &str, call: &str, key: &str) -> Entry {
        let mut a: Ainb = synth();
        let v: Vec<u8> = a.pool.add(key).to_le_bytes().to_vec();
        node(&mut a, call, 0, &[(STR, KEY, v)]);
        Entry { name: name.to_string(), data: a.write().unwrap() }
    }

    fn actor(name: &str) -> Entry {
        let c: Node = map(vec![("BSARef", s(&format!("?{BSA}"))), ("PerceptionReceiverRef", s(&format!("?{SENSE}")))]);
        file(&actor_file(name), map(vec![("Components", c)]))
    }

    fn sense(discover: bool, alert: bool) -> Entry {
        let v: Node = map(vec![(SIGHT_ON[0], Node::Bool(discover)), (SIGHT_ON[1], Node::Bool(alert))]);
        file(SENSE, map(vec![("SightParam", v)]))
    }

    fn bsa(action: &str) -> Entry {
        file(BSA, map(vec![("ActionSlotMainAin", s(&format!("Work/AI/Root/Enemy/{action}.action.root.ain"))), ("SchedulerParamPath", s(&crate::custom_enemies::pack::work(SCHED)))]))
    }

    fn sched(seq: &str) -> Entry {
        file(SCHED, map(vec![("BrainVerbs", Node::Arr(vec![map(vec![("ActionSeqContainer", s(&crate::custom_enemies::pack::work(seq)))])]))]))
    }

    fn seq(name: &str, keys: &[&str]) -> Entry {
        let paths: Node = map(keys.iter().map(|k| (*k, s(&crate::custom_enemies::pack::work(PICK)))).collect());
        file(name, map(vec![("ActionSeqs", Node::Arr(vec![map(vec![(PATHS, paths), ("AinPath", s("Work/AI/Root/T.actionseq.root.ain"))])]))]))
    }

    fn enemy(name: &str) -> Vec<Entry> {
        vec![actor(name), bsa("T"), sched(SEQ), seq(SEQ, &["Known"]), file(PICK, map(vec![])), sense(false, true)]
    }

    fn with(mut es: Vec<Entry>, e: Entry) -> Vec<Entry> {
        sarc::set(&mut es, &e.name, e.data);
        es
    }

    struct Rig {
        at: PB,
    }

    impl Rig {
        fn new(name: &str) -> Rig {
            let at: PB = std::env::temp_dir().join(format!("ootrr_pack_audit_{name}_{}", std::process::id()));
            let r: Rig = Rig { at };
            r.global("Known");
            r.rows("game", &["Enemy_Kid", "Enemy_T"]);
            r
        }

        fn put(&self, side: &str, path: &str, b: &[u8]) {
            let p: PB = self.at.join(side).join(path);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, zs::compress_raw(b, None).unwrap()).unwrap();
        }

        fn pack(&self, side: &str, actor: &str, es: &[Entry]) {
            self.put(side, &pack_of(actor), &sarc::write(es).unwrap());
        }

        fn global(&self, key: &str) {
            let es: Vec<Entry> = vec![graph("AI/T.actionseq.root.ainb", "T.pick.module", ""), graph("AI/T.pick.module.ainb", "Pick", key)];
            self.put("game", AI_GLOBAL, &sarc::write(&es).unwrap());
        }

        fn rows(&self, side: &str, names: &[&str]) {
            let root: Node = Node::Arr(names.iter().map(|n| map(vec![(rows::ROW_ID, s(n))])).collect());
            self.put(side, ACTOR_INFO, &Byml { root, version: 7, big: false }.write().unwrap());
        }

        fn place(&self, names: &[&str]) {
            let root: Node = map(vec![("Actors", Node::Arr(names.iter().map(|n| map(vec![("Gyaml", s(n))])).collect()))]);
            self.put("mod", &format!("Banc/T/T_Static{EXT}"), &Byml { root, version: 7, big: false }.write().unwrap());
        }

        fn found(&self) -> Vec<(&'static str, String)> {
            let mut rf: Romfs = Romfs::bare(&self.at.join("game"));
            audit(&mut rf, &self.at.join("mod")).unwrap().into_iter().map(|f| (f.kind, f.detail)).collect()
        }

        fn only(&self, kind: &str, part: &str) {
            let f: Vec<(&'static str, String)> = self.found();
            assert!(f.len() == 1 && f[0].0 == kind && f[0].1.contains(part), "{f:?}");
        }
    }

    impl Drop for Rig {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.at);
        }
    }

    #[test]
    fn feat_unregistered_selector_key_is_found_through_a_called_module() {
        let r: Rig = Rig::new("selector");
        r.pack("game", "Enemy_T", &enemy("Enemy_T"));
        r.place(&["Enemy_T"]);
        assert_eq!(r.found(), vec![]);
        r.global("CoopAlly");
        r.only(SELECTOR, "AI/T.pick.module.ainb asks for selector key CoopAlly");
        r.pack("mod", "Enemy_T", &with(enemy("Enemy_T"), seq(SEQ, &["CoopAlly"])));
        assert_eq!(r.found(), vec![]);
        r.global("Step%d");
        assert_eq!(r.found(), vec![]);
    }

    #[test]
    fn feat_registered_selector_whose_file_is_missing_is_found() {
        let r: Rig = Rig::new("selector_file");
        let mut es: Vec<Entry> = enemy("Enemy_T");
        es.retain(|e| e.name != PICK);
        r.pack("mod", "Enemy_T", &es);
        r.only(SELECTOR, "registers Known, but its selector file");
        r.pack("mod", "Enemy_T", &enemy("Enemy_T"));
        assert_eq!(r.found(), vec![]);
    }

    #[test]
    fn feat_child_actor_file_inherits_the_brain_of_its_parent() {
        let r: Rig = Rig::new("parent");
        let up: Node = map(vec![("$parent", s(&crate::custom_enemies::pack::work(&actor_file("Enemy_T")))), ("Components", map(vec![]))]);
        r.pack("game", "Enemy_T", &enemy("Enemy_T"));
        let mut es: Vec<Entry> = enemy("Enemy_T");
        es.retain(|e| e.name != actor_file("Enemy_T"));
        r.pack("mod", "Enemy_Kid", &with(es, file(&actor_file("Enemy_Kid"), up)));
        assert_eq!(r.found(), vec![]);
        r.global("CoopAlly");
        r.only(SELECTOR, "CoopAlly");
    }

    #[test]
    fn feat_held_actor_needs_a_pack_and_a_row() {
        let r: Rig = Rig::new("held");
        let hold: Entry = file(HOLD, map(vec![("Actor", s(&format!("{CHILD_HEAD}Enemy_New{CHILD_TAIL}")))]));
        r.pack("mod", "Obj_T", &[hold]);
        r.only(HELD, "names Enemy_New, which has no actor pack");
        r.pack("mod", "Enemy_New", &enemy("Enemy_New"));
        r.only(HELD, "names Enemy_New, which has no row");
        r.rows("mod", &["Enemy_New"]);
        assert_eq!(r.found(), vec![]);
    }

    #[test]
    fn feat_enhanced_action_graph_must_be_the_active_one() {
        let r: Rig = Rig::new("action");
        for a in ["Enemy_T", "Enemy_C_XS_T"] {
            let es: Vec<Entry> = with(enemy(a), graph("AI/Enemy_T_Ootrr.action.root.ainb", "Wait", ""));
            r.pack("mod", a, &es);
            r.only(UNWIRED, "AI/Enemy_T_Ootrr.action.root.ainb never loads");
            r.pack("mod", a, &with(es, bsa("Enemy_T_Ootrr")));
            assert_eq!(r.found(), vec![]);
        }
    }

    #[test]
    fn feat_enhanced_container_must_be_in_the_active_scheduler() {
        let r: Rig = Rig::new("container");
        let name = |owner: &str| format!("{SEQ_DIR}{owner}_Ootrr_LandBattle.game__bsa__ActionSeqContainer.bgyml");
        let mine: String = name("Enemy_T");
        let es: Vec<Entry> = with(enemy("Enemy_T"), seq(&mine, &["Known"]));
        r.pack("mod", "Enemy_T", &es);
        r.only(UNWIRED, &mine);
        r.pack("mod", "Enemy_T", &with(es, sched(&mine)));
        assert_eq!(r.found(), vec![]);
        r.pack("mod", "Enemy_T", &with(enemy("Enemy_T"), seq(&name("Enemy_T_Kid"), &["Known"])));
        r.only(UNWIRED, "Enemy_T_Kid_Ootrr");
        r.pack("game", "Enemy_T_Kid", &enemy("Enemy_T_Kid"));
        assert_eq!(r.found(), vec![]);
    }

    #[test]
    fn feat_enemy_that_could_see_must_still_see() {
        let r: Rig = Rig::new("sight");
        r.pack("game", "Enemy_T", &enemy("Enemy_T"));
        for a in ["Enemy_T", "Enemy_C_XL_T"] {
            r.pack("mod", a, &with(enemy(a), sense(false, false)));
            r.only(BLIND, "the game's Enemy_T can see");
            r.pack("mod", a, &with(enemy(a), sense(true, false)));
            assert_eq!(r.found(), vec![]);
        }
        r.pack("game", "Enemy_T", &with(enemy("Enemy_T"), sense(false, false)));
        r.pack("mod", "Enemy_T", &with(enemy("Enemy_T"), sense(false, false)));
        assert_eq!(r.found(), vec![]);
    }

    #[test]
    fn bug_child_stalfos_is_the_only_game_enemy_with_a_missing_selector_key() {
        let p: PB = ootrr_game::test_romfs::path();
        let Ok(mut rf) = Romfs::open(&p) else {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return;
        };
        let packs: Vec<String> = rf.list("Pack/Actor").unwrap();
        let names: Vec<&str> = packs.iter().filter_map(|f| f.strip_prefix("Pack/Actor/")?.strip_suffix(".pack.zs")).filter(|n| n.starts_with(ENEMY)).collect();
        assert!(names.contains(&"Enemy_Stalfos") && names.contains(&"Enemy_Stalfos_ForChild"));
        let r: Rig = Rig::new("game");
        r.place(&names);
        let f: Vec<Finding> = audit(&mut rf, &r.at.join("mod")).unwrap();
        println!("{} enemies, {f:?}", names.len());
        assert_eq!(f.len(), 1);
        assert_eq!((f[0].kind, f[0].actor.as_str()), (SELECTOR, "Enemy_Stalfos_ForChild"));
        assert!(f[0].detail.contains("selector key CoopAlly"));
    }

    fn commands(names: &[&str]) -> Entry {
        let mut a: Ainb = synth();
        a.hdr[0xc..0x10].copy_from_slice(&(names.len() as u32).to_le_bytes());
        a.cmds = vec![0; CMD * names.len()];
        for (i, n) in names.iter().enumerate() {
            let o: u32 = a.pool.add(n);
            a.cmds[i * CMD..i * CMD + 4].copy_from_slice(&o.to_le_bytes());
        }
        Entry { name: "AI/T.action.root.ainb".to_string(), data: a.write().unwrap() }
    }

    fn list(k: &str, v: Node) -> (&str, Node) {
        (k, Node::Arr(vec![v]))
    }

    fn moves_with_alt(verb: &str, variation: &str, alt: &str, alt_var: &str, table: &str) -> Entry {
        let cond: Node = map(vec![("BlackboardParamTable", s(&crate::custom_enemies::pack::work(table)))]);
        let act: Node = map(vec![
            ("ActionVerb", Node::U32(hash(verb))),
            ("ActionVerbVariation", s(variation)),
            ("AltActionVerb", Node::U32(hash(alt))),
            ("AltActionVerbVariation", s(alt_var)),
            list("StartCondition", map(vec![])),
        ]);
        file(PICK, map(vec![list("ActionVerbContainers", map(vec![list("ActionList", act), list("PickConditions", cond)]))]))
    }

    fn moves(verb: &str, variation: &str, table: &str) -> Entry {
        moves_with_alt(verb, variation, NO_VERB, "", table)
    }

    fn fighter(pick: Entry) -> Vec<Entry> {
        with(with(enemy("Enemy_T"), commands(&["Attack", "Attack:Fast"])), pick)
    }

    #[test]
    fn feat_missing_parent_in_active_bgyml_is_found() {
        let r: Rig = Rig::new("orphan");
        let gone: &str = "Game/BSA/Gone.bgyml";
        for name in [SEQ, PICK, SENSE, SCHED, BSA] {
            let mut es: Vec<Entry> = enemy("Enemy_T");
            let mut root: Node = Byml::parse(&sarc::get(&es, name).unwrap().data).unwrap().root;
            root.set("$parent", s(&crate::custom_enemies::pack::work(gone)));
            es = with(es, file(name, root));
            r.pack("mod", "Enemy_T", &es);
            r.only(PARENT, &format!("{name} names $parent {gone}"));
            r.pack("mod", "Enemy_T", &with(es, file(gone, map(vec![]))));
            assert_eq!(r.found(), vec![]);
        }
    }

    #[test]
    fn feat_selector_verb_and_variation_must_be_in_the_action_graph() {
        let r: Rig = Rig::new("verb");
        for (verb, variation, part) in [("Atack", "", "no active action graph has that verb"), ("Attack", "Slow", "ActionVerb Attack with variation \"Slow\"")] {
            r.pack("mod", "Enemy_T", &fighter(moves(verb, variation, SCHED)));
            r.only(TARGET, part);
        }
        r.pack("mod", "Enemy_T", &fighter(moves_with_alt("Attack", "", "Attack", "Slow", SCHED)));
        r.only(TARGET, "AltActionVerb Attack with variation \"Slow\"");
        for variation in ["", "Fast"] {
            r.pack("mod", "Enemy_T", &fighter(moves("Attack", variation, SCHED)));
            assert_eq!(r.found(), vec![]);
        }
    }

    #[test]
    fn feat_file_named_inside_a_selector_must_exist() {
        let r: Rig = Rig::new("inner");
        let inner: &str = "Game/BSA/ActionVerbContainer/T.game__bsa__ActionVerbContainer.bgyml";
        let es: Vec<Entry> = fighter(moves("Attack", "", inner));
        r.pack("mod", "Enemy_T", &es);
        r.only(TARGET, &format!("names {inner}, which is missing"));
        r.pack("mod", "Enemy_T", &with(es, file(inner, map(vec![]))));
        assert_eq!(r.found(), vec![]);
    }

    #[test]
    fn feat_missing_default_selector_is_found() {
        let r: Rig = Rig::new("default");
        let main: &str = "Game/BSA/ActionVerbContainerSelector/T_Main.game__bsa__ActionVerbContainerSelector.bgyml";
        let row: Node = map(vec![(DEFAULT, s(&crate::custom_enemies::pack::work(main))), (PATHS, map(vec![("Known", s(&crate::custom_enemies::pack::work(PICK)))])), ("AinPath", s("Work/AI/Root/T.actionseq.root.ain"))]);
        let es: Vec<Entry> = with(enemy("Enemy_T"), file(SEQ, map(vec![list("ActionSeqs", row)])));
        r.pack("mod", "Enemy_T", &es);
        r.only(TARGET, &format!("{main} is a {DEFAULT}"));
        r.pack("mod", "Enemy_T", &with(es, file(main, map(vec![]))));
        assert_eq!(r.found(), vec![]);
    }

    #[test]
    fn feat_verb_fault_the_game_already_has_is_not_reported() {
        let r: Rig = Rig::new("game_fault");
        r.pack("game", "Enemy_T", &fighter(moves("Attack", "Slow", SCHED)));
        r.pack("mod", "Enemy_T", &fighter(moves("Attack", "Slow", SCHED)));
        assert_eq!(r.found(), vec![]);
        r.pack("mod", "Enemy_T", &fighter(moves("Attack", "Slower", SCHED)));
        r.only(TARGET, "Slower");
    }

    #[test]
    fn feat_undersized_bsa_rstbl_entry_is_found() {
        let r: Rig = Rig::new("size");
        let es: Vec<Entry> = fighter(moves("Attack", "", SCHED));
        let bytes: usize = sarc::get(&es, PICK).unwrap().data.len();
        let need: f64 = 5090.0 + 1.047 * bytes as f64 + 141.2 + 218.3 + 90.5 + 85.8;
        r.pack("mod", "Enemy_T", &es);
        assert_eq!(r.found(), vec![]);
        let mut t: Rst = Rst { version: 1, name_len: 16, crc: Vec::new(), names: Vec::new() };
        r.put("mod", SIZES, &t.write().unwrap());
        r.only(SIZE, "has no entry");
        let least: u32 = (need - 213.0).ceil() as u32;
        t.set_size(PICK, least - 1).unwrap();
        r.put("mod", SIZES, &t.write().unwrap());
        r.only(SIZE, &format!("{PICK} has {} bytes", least - 1));
        t.set_size(PICK, least).unwrap();
        r.put("mod", SIZES, &t.write().unwrap());
        assert_eq!(r.found(), vec![]);

        let base_pick: &str = "Game/BSA/ActionVerbContainerSelector/T_Base.game__bsa__ActionVerbContainerSelector.bgyml";
        let mut base_e: Entry = moves("Attack", "", SCHED);
        base_e.name = base_pick.to_string();
        let child_e: Entry = file(PICK, map(vec![("$parent", s(&crate::custom_enemies::pack::work(base_pick)))]));
        let child_bytes: usize = child_e.data.len();
        let child_need: f64 = 5090.0 + 1.047 * child_bytes as f64;
        let child_least: u32 = (child_need - 213.0).ceil() as u32;
        let es_parent: Vec<Entry> = with(fighter(child_e), base_e);
        r.pack("mod", "Enemy_T", &es_parent);
        t.set_size(PICK, child_least - 1).unwrap();
        r.put("mod", SIZES, &t.write().unwrap());
        r.only(SIZE, &format!("{PICK} has {} bytes", child_least - 1));
        t.set_size(PICK, child_least).unwrap();
        r.put("mod", SIZES, &t.write().unwrap());
        assert_eq!(r.found(), vec![]);
    }

    #[test]
    fn feat_game_selectors_fit_the_size_formula_and_have_three_known_faults() {
        let p: PB = ootrr_game::test_romfs::path();
        let Ok(mut rf) = Romfs::open(&p) else {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return;
        };
        let packs: Vec<String> = rf.list("Pack/Actor").unwrap();
        let names: Vec<&str> = packs.iter().filter_map(|f| f.strip_prefix("Pack/Actor/")?.strip_suffix(".pack.zs")).filter(|n| n.starts_with(ENEMY)).collect();
        let mut src: Src = Src::new(&mut rf, None);
        let mut all: Global = Global::load(&mut src).unwrap();
        let table: Rst = Rst::parse(&src.unzip(SIZES).unwrap().unwrap()).unwrap();
        let mut faults: BS<(u32, String)> = BS::new();
        let mut errors: BM<String, f64> = BM::new();
        for a in &names {
            let es: Vec<Entry> = src.pack(a).unwrap().unwrap();
            let b: Brain = src.brain(&es, a).unwrap();
            assert_eq!(undersized(&mut src, &es, &b, &table).unwrap(), Vec::<String>::new(), "{a}");
            for f in targets(&mut src, &mut all, &es, &b).unwrap() {
                faults.insert(f.row.unwrap_or_else(|| panic!("{a}: {}", f.detail)));
            }
            for k in picked(&b).into_keys() {
                let d: Vec<u8> = src.find(&es, &k).unwrap().unwrap();
                let need: f64 = needed(d.len(), &Byml::parse(&d).unwrap().root);
                let own: u32 = selector_size(&d).unwrap();
                assert!(f64::from(own) >= need + SIZE_HEADROOM && own.is_multiple_of(32), "{k}: {own} for {need}");
                let off: f64 = f64::from(table.get(&k).unwrap()) - need;
                errors.insert(k, off.abs());
            }
        }
        let worst: f64 = errors.values().copied().fold(0.0, f64::max);
        println!("{} enemies, {} selectors, worst size error {worst:.1}, {faults:?}", names.len(), errors.len());
        assert_eq!(src.orphans, Vec::<String>::new());
        assert!(errors.len() == 75 && worst <= SIZE_SLACK, "{} {worst}", errors.len());
        let known: BS<(u32, String)> = [(0x1c04_3d9a, ""), (hash("Turn"), "Quick"), (hash("ChargeAttack"), "DoubleAttack_Second")].into_iter().map(|(v, w)| (v, w.to_string())).collect();
        assert_eq!(faults, known);
    }

    #[test]
    fn feat_pack_entry_path_over_159_bytes_is_found() {
        let r: Rig = Rig::new("path_len");
        let make = |len: usize| -> Entry {
            let head: &str = "Game/BSA/ActionVerbContainerSelector/";
            let tail: &str = ".bgyml";
            let mid: String = "a".repeat(len - head.len() - tail.len());
            file(&format!("{head}{mid}{tail}"), map(vec![]))
        };
        r.pack("mod", "Enemy_T", &with(enemy("Enemy_T"), make(MAX_PACK_PATH)));
        assert_eq!(r.found(), vec![]);
        r.pack("mod", "Enemy_T", &with(enemy("Enemy_T"), make(MAX_PACK_PATH + 1)));
        r.only(PATH_LEN, &format!("is {} bytes, over the {MAX_PACK_PATH}-byte pack path limit", MAX_PACK_PATH + 1));
    }

    #[test]
    fn bug_audit_refuses_mod_folder_without_pack_or_banc() {
        let r: Rig = Rig::new("bad_root");
        let empty: PB = r.at.join("empty");
        fs::create_dir_all(&empty).unwrap();
        let mut rf: Romfs = Romfs::bare(&r.at.join("game"));
        let e1: String = audit(&mut rf, &empty).unwrap_err().to_string();
        assert!(e1.contains("has neither Pack/Actor nor Banc"), "{e1}");

        let parent: PB = r.at.join("mod_parent");
        fs::create_dir_all(parent.join("romfs").join("Banc")).unwrap();
        let e2: String = audit(&mut rf, &parent).unwrap_err().to_string();
        assert!(e2.contains("has neither Pack/Actor nor Banc") && e2.contains("romfs"), "{e2}");
    }
}
