use std::collections::{BTreeMap as BM, BTreeSet as BS};
use std::fs;
use std::path::{Path as P, PathBuf as PB};

use crate::ainb::Ainb;
use crate::byml::{Byml, Node};
use crate::custom_enemies::pack::{actor_file, pack_of};
use crate::difficulty::extras::EXT;
use crate::difficulty::size_data::Tier;
use crate::error::{Error as E, Res};
use crate::pickup_pack::rows::{self, ACTOR_INFO};
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};

const SELECTOR: &str = "missing-selector-key";
const HELD: &str = "missing-held-actor";
const UNWIRED: &str = "unwired-ootrr-bsa";
const BLIND: &str = "blind-sight-perception";
const AI_GLOBAL: &str = "Pack/AI.Global.Product.111.pack.zs";
const ENEMY: &str = "Enemy_";
const KEY: &str = "ActionVerbContainerSelectorKey";
const PATHS: &str = "AddActionVerbContSelectorPaths";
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
}

struct Global {
    files: BM<String, Vec<u8>>,
    seen: BM<String, Graph>,
}

struct Src<'a> {
    rf: &'a mut Romfs,
    base: Option<&'a P>,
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

impl Src<'_> {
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
            None => n,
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

fn blind(src: &mut Src, es: &[Entry], actor: &str, b: &Brain) -> Res<Vec<String>> {
    if src.sight(es, &b.comps)? != Some(false) {
        return Ok(Vec::new());
    }
    let mut game: Src = Src { rf: &mut *src.rf, base: None };
    for s in stems(actor) {
        let Some(old) = game.pack(&s)? else { continue };
        let comps: Node = game.comps(&old, &s)?;
        if game.sight(&old, &comps)? == Some(true) {
            return Ok(vec![format!("{} are both off, but the game's {s} can see", SIGHT_ON.join(" and "))]);
        }
        break;
    }
    Ok(Vec::new())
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

fn inspect(src: &mut Src, all: &mut Global, info: &BS<String>, actor: &str, own: bool) -> Res<Vec<Finding>> {
    let to = |kind: &'static str, ds: Vec<String>| ds.into_iter().map(move |detail| Finding { kind, actor: actor.to_string(), detail });
    let Some(es) = src.pack(actor)? else {
        return Ok(to(HELD, vec!["is placed on a map but has no actor pack".to_string()]).collect());
    };
    let mut out: Vec<Finding> = Vec::new();
    if own {
        out.extend(to(HELD, held(src, info, &es)?));
    }
    if !actor.starts_with(ENEMY) {
        return Ok(out);
    }
    let b: Brain = src.brain(&es, actor)?;
    out.extend(to(SELECTOR, selectors(src, all, &es, &b)?));
    if own {
        out.extend(to(UNWIRED, unwired(src, &es, actor, &b)?));
        out.extend(to(BLIND, blind(src, &es, actor, &b)?));
    }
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
    let mut src: Src = Src { rf, base: Some(mod_romfs) };
    let mut all: Global = Global::load(&mut src)?;
    let table: Vec<u8> = src.unzip(ACTOR_INFO)?.ok_or_else(|| E::Msg(format!("the game has no {ACTOR_INFO}")))?;
    let info: BS<String> = rows::index(&Byml::parse(&table)?).keys().map(|k| k.to_string()).collect();
    let mut out: Vec<Finding> = Vec::new();
    for a in &actors {
        out.extend(inspect(&mut src, &mut all, &info, a, own.contains(a)).map_err(|e| E::Msg(format!("{a}: {e}")))?);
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
