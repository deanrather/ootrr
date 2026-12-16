mod enemy;
mod fields;
mod model;
mod rule;
mod swing;
mod words;

use std::collections::{BTreeMap as Map, BTreeSet as Set};

use crate::ainb::Ainb;
use crate::custom_enemies::pack as pk;
use crate::fight::apply::{apply, Fail, Note, ACTION, FIGHT};
use crate::fight::cards::{node_class, Card as Tc, Cards, Kind as Ck, Names};
use crate::fight::recipe::{Change, Graph, Kind, Recipe, Refusal};
use crate::json::Json as J;
use crate::sarc::Entry;
use model::{all_reached, feeds, node_ref, ref_json, Cd, Edge, Ex, Fd, Fold, Level, To};
use words::Tt;

const MODULE_END: &str = ".action.basicattack.module.ainb";
const FIGHT_END: &str = "_LandBattle.actionseq.root.ainb";
const NO_REMOVE: &str = "He runs this card from a place that is not a row or an At the same time. Link past it instead.";
const NO_ADD: &str = "Adding cards is not built yet.";
const NO_ANIMATION: &str = "He has no animation for it";

pub struct Inputs<'a> {
    pub pack: &'a [Entry],
    pub recipe: &'a Recipe,
    pub cards: &'a Cards,
    pub names: &'a Names,
    pub asb: Option<&'a [u8]>,
}

pub(crate) fn finish(id: &'static str, title: &str, graph: &str, a: &Ainb, names: &Names, start: Ex, mut cds: Vec<Cd>, mut named: Vec<Fold>, base_len: usize) -> Level {
    let mut on: Set<String> = Set::new();
    let mut todo: Vec<String> = Vec::new();
    if let To::Card(c) = &start.to {
        todo.push(c.clone());
    }
    while let Some(id) = todo.pop() {
        if on.insert(id.clone())
            && let Some(c) = cds.iter().find(|c| c.id == id)
        {
            todo.extend(c.exits.iter().filter_map(|e| if let To::Card(n) = &e.to { Some(n.clone()) } else { None }));
        }
    }
    for c in cds.iter_mut() {
        c.linked = on.contains(&c.id);
    }
    let mut covered: Set<usize> = Set::new();
    for c in cds.iter_mut() {
        c.nodes.retain(|n| covered.insert(*n));
    }
    for f in named.iter_mut() {
        f.nodes.retain(|n| covered.insert(*n));
    }
    let mut reach: Set<usize> = all_reached(a).into_iter().collect();
    let seen: Vec<usize> = reach.iter().copied().collect();
    reach.extend(feeds(a, &seen));
    let mut groups: Map<String, Vec<usize>> = Map::new();
    for &n in reach.iter().filter(|n| !covered.contains(n)) {
        if n >= base_len && a.el_type(n) == 0 && a.el_name(n) == model::END_CLASS {
            continue;
        }
        groups.entry(node_class(a, n)).or_default().push(n);
    }
    let mut folded: Vec<Fold> = named;
    for (class, nodes) in groups {
        let s = names.step(&class);
        folded.push(Fold { name: s.map_or_else(|| class.clone(), |s| s.name.clone()), says: s.map(|s| s.says.clone()).unwrap_or_default(), no_name: s.is_none(), class, nodes });
    }
    Level { id, title: title.to_string(), graph: graph.to_string(), start, cards: cds, folded }
}

fn to_json(t: &To) -> J {
    match t {
        To::Card(c) => J::from(c.as_str()),
        To::End => J::from("end"),
        To::Open => J::Null,
    }
}

fn edge_json(a: &Ainb, e: &Option<Edge>) -> J {
    match e {
        None => J::Null,
        Some(Edge::Start) => J::obj().with("from", J::from("start")),
        Some(Edge::Exit(n, x)) => J::obj().with("node", ref_json(a, *n)).with("exit", J::from(x.as_str())),
    }
}

fn exit_json(a: &Ainb, x: &Ex) -> J {
    J::obj()
        .with("name", J::from(x.name.as_str()))
        .with("label", J::from(x.label.as_str()))
        .with("to", to_json(&x.to))
        .with("open", J::Bool(x.to == To::Open))
        .with("edge", edge_json(a, &x.edge))
        .with("locked", x.locked.as_deref().map_or(J::Null, J::from))
}

fn field_json(a: &Ainb, graph: &str, f: &Fd) -> J {
    let set: J = match &f.set {
        Some((n, v)) => J::obj().with("in", J::from(graph)).with("node", ref_json(a, *n)).with("value", J::from(v.as_str())),
        None => J::Null,
    };
    J::obj()
        .with("key", J::from(f.key.as_str()))
        .with("name", J::from(f.name.as_str()))
        .with("unit", J::from(f.unit.as_str()))
        .with("value", f.value.clone())
        .with("choices", J::Arr(f.choices.clone()))
        .with("scale", J::Num(f.scale))
        .with("read_only", f.read_only.as_deref().map_or(J::Null, J::from))
        .with("fixed", f.fixed.as_deref().map_or(J::Null, J::from))
        .with("not_tried", J::Bool(f.not_tried))
        .with("tried", J::from(f.tried.as_str()))
        .with("note", f.note.as_deref().map_or(J::Null, J::from))
        .with("set", set)
}

fn ints(v: &[usize]) -> J {
    J::Arr(v.iter().map(|&n| J::Int(n as i64)).collect())
}

fn card_json(a: &Ainb, graph: &str, c: &Cd) -> J {
    let ok: bool = c.remove && c.fixed.is_none();
    let why: J = match (&c.fixed, c.remove) {
        (Some(f), _) => J::from(f.as_str()),
        (None, false) => J::from(NO_REMOVE),
        _ => J::Null,
    };
    J::obj()
        .with("id", J::from(c.id.as_str()))
        .with("kind", J::from(c.kind))
        .with("title", J::from(c.title.as_str()))
        .with("says", J::from(c.says.as_str()))
        .with("no_name", J::Bool(c.no_name))
        .with("game_name", J::from(c.game_name.as_str()))
        .with("node", ref_json(a, c.entry))
        .with("nodes", ints(&c.nodes))
        .with("exits", J::Arr(c.exits.iter().map(|x| exit_json(a, x)).collect()))
        .with("add_exit", c.add_exit.as_ref().map_or(J::Null, |(n, x)| J::obj().with("node", ref_json(a, *n)).with("exit", J::from(x.as_str()))))
        .with("ends_with_parent", J::Bool(c.ends_with_parent))
        .with("linked", J::Bool(c.linked))
        .with("fields", J::Arr(c.fields.iter().map(|f| field_json(a, graph, f)).collect()))
        .with("fixed", c.fixed.as_deref().map_or(J::Null, J::from))
        .with("remove", J::obj().with("ok", J::Bool(ok)).with("node", ref_json(a, c.main)).with("reason", why))
        .with("open", c.open.map_or(J::Null, J::from))
}

fn level_json(a: &Ainb, lv: &Level) -> J {
    let folded: Vec<J> = lv
        .folded
        .iter()
        .map(|f| J::obj().with("name", J::from(f.name.as_str())).with("says", J::from(f.says.as_str())).with("class", J::from(f.class.as_str())).with("no_name", J::Bool(f.no_name)).with("count", J::Int(f.nodes.len() as i64)).with("nodes", ints(&f.nodes)))
        .collect();
    J::obj()
        .with("id", J::from(lv.id))
        .with("title", J::from(lv.title.as_str()))
        .with("graph", J::from(lv.graph.as_str()))
        .with("start", exit_json(a, &lv.start))
        .with("cards", J::Arr(lv.cards.iter().map(|c| card_json(a, &lv.graph, c)).collect()))
        .with("folded", J::Arr(folded))
}

fn graph_in(es: &[Entry], name: &str) -> Result<Ainb, String> {
    let e: &Entry = es.iter().find(|e| e.name == name).ok_or_else(|| format!("the pack has no {name}"))?;
    Ainb::parse(&e.data).map_err(|x| x.to_string())
}

fn module_name(es: &[Entry]) -> Result<String, String> {
    let m: Vec<&str> = es.iter().map(|e| e.name.as_str()).filter(|n| n.starts_with("AI/") && n.ends_with(MODULE_END)).collect();
    match m.as_slice() {
        [one] => Ok((*one).to_string()),
        _ => Err(format!("the pack must hold one basic attack module, it holds {}", m.len())),
    }
}

pub struct Graphs {
    pub fight: Ainb,
    pub module: Ainb,
}

fn graphs_of(es: &[Entry], fight: &str, module: &str) -> Result<Graphs, String> {
    Ok(Graphs { fight: graph_in(es, fight)?, module: graph_in(es, module)? })
}

pub struct Levels {
    pub fight: Level,
    pub swing: Result<Level, String>,
}

pub fn levels(g: &Graphs, base: &Graphs, cards: &Cards, names: &Names, enemy: &str) -> Levels {
    let fight: Level = rule::fight(&g.fight, &base.fight, names, cards, enemy, base.fight.els.len(), "Fight", &Graph::Fight(FIGHT.to_string()).text());
    let t: Vec<swing::K> = swing::table();
    let f: Vec<swing::F> = swing::folds();
    let swing: Result<Level, String> = swing::fit(&base.module, &t, &f, names, cards)
        .and_then(|()| swing::fit_classes(&g.module, &t, &f))
        .and_then(|()| swing::level(&g.module, &t, &f, names, cards, base.module.els.len(), "Swing the club", &Graph::Action(ACTION.to_string()).text()));
    Levels { fight, swing }
}

fn tts(base: &Levels, base_g: &Graphs) -> Vec<Tt> {
    let mut out: Vec<Tt> = Vec::new();
    let mut put = |l: &Level, a: &Ainb| {
        for c in &l.cards {
            let exits: Vec<(String, String)> = c.exits.iter().filter_map(|x| match &x.edge {
                Some(Edge::Exit(_, t)) => Some((t.clone(), x.label.clone())),
                _ => None,
            }).collect();
            let fields: Vec<(String, String, String, f64)> = c.fields.iter().filter_map(|f| f.set.as_ref().map(|(_, v)| (v.clone(), f.name.clone(), f.unit.clone(), f.scale))).collect();
            for n in [c.entry, c.main] {
                out.push(Tt { level: l.id, r: node_ref(a, n), title: c.title.clone(), exits: exits.clone(), fields: fields.clone() });
            }
        }
    };
    put(&base.fight, &base_g.fight);
    if let Ok(s) = &base.swing {
        put(s, &base_g.module);
    }
    out
}

fn blurb(t: &Tc, names: &Names) -> String {
    match (t.kind, t.verb.and_then(|v| names.action_for_verb(v))) {
        (_, Some(a)) if a.says.is_some() => a.says.clone().unwrap_or_default(),
        (Ck::Wait, _) => "Stand for a while".to_string(),
        (Ck::Modifier, _) => names.step("ExecutePhysicsSetForwardDir").map(|s| s.says.clone()).unwrap_or_default(),
        (Ck::Question, _) => match t.id.as_str() {
            "close" => "Link is closer than the set distance".to_string(),
            "at_random" => "Yes some of the time, by chance".to_string(),
            k => names.questions.iter().find(|q| q.key == k).map(|q| q.says.clone()).unwrap_or_default(),
        },
        _ => String::new(),
    }
}

fn addable(i: &Inputs, built: bool) -> J {
    let list: Vec<J> = i
        .cards
        .cards
        .iter()
        .map(|t| {
            let missing: Vec<String> = i.asb.map(|b| t.clips_in(b).into_iter().filter(|c| !c.has).map(|c| c.name).collect()).unwrap_or_default();
            let reason: Option<String> = if missing.is_empty() { None } else { Some(format!("{NO_ANIMATION} ({}).", missing.join(", "))) };
            let kind: &str = match t.kind {
                Ck::Action => "action",
                Ck::Wait => "wait",
                Ck::Modifier => "modifier",
                Ck::Question => "question",
            };
            let fs: Vec<J> = t
                .fields
                .iter()
                .map(|f| {
                    J::obj()
                        .with("key", J::from(f.key.as_str()))
                        .with("name", J::from(fields::human(&f.key)))
                        .with("unit", J::from(fields::unit_text(f.shown_unit)))
                        .with("value", f.default.as_f64().map_or(f.default.clone(), |v| J::Num(f.shown(v))))
                        .with("not_tried", J::Bool(f.tried == crate::fight::cards::Tried::No))
                        .with("read_only", if f.read_only() { J::from(fields::WHY_NO_EFFECT) } else { J::Null })
                })
                .collect();
            J::obj()
                .with("card", J::from(t.id.as_str()))
                .with("name", J::from(t.name.as_str()))
                .with("kind", J::from(kind))
                .with("says", J::from(blurb(t, i.names)))
                .with("usable", J::Bool(reason.is_none()))
                .with("reason", reason.as_deref().map_or(J::Null, J::from))
                .with("tested", J::Bool(t.tested))
                .with("fields", J::Arr(fs))
        })
        .collect();
    J::obj().with("built", J::Bool(built)).with("reason", if built { J::Null } else { J::from(NO_ADD) }).with("checked_animations", J::Bool(i.asb.is_some())).with("cards", J::Arr(list))
}

fn adding_built(i: &Inputs) -> bool {
    let probe: Recipe = Recipe {
        enemy: i.recipe.enemy.clone(),
        base: i.recipe.base.clone(),
        changes: vec![Change::Add { graph: Graph::Fight(FIGHT.to_string()), id: "probe".to_string(), card: "stand_still".to_string(), values: Vec::new() }],
        layout: None,
    };
    !matches!(apply(i.pack, &probe), Err(Fail::Refused(x)) if x.kind == Kind::NotBuilt)
}

fn refusal_json(r: &Refusal) -> J {
    r.json()
}

pub fn view(i: &Inputs) -> J {
    let base_name: String = i.recipe.base.clone();
    let fight_p: String = format!("AI/{base_name}_{FIGHT}.actionseq.root.ainb");
    let top: J = J::obj().with("format", J::Int(1)).with("enemy", J::from(i.recipe.enemy.as_str())).with("base", J::from(base_name.as_str())).with("enemy_name", J::from(i.names.enemies.iter().find(|e| e.key == base_name).map_or(base_name.as_str(), |e| e.name.as_str())));
    let base_g: Graphs = match module_name(i.pack).and_then(|m| graphs_of(i.pack, &fight_p, &m)) {
        Ok(g) => g,
        Err(e) => return top.with("refusal", refusal_json(&Refusal::new(Kind::Base, e))).with("levels", J::Arr(Vec::new())),
    };
    let base: Levels = levels(&base_g, &base_g, i.cards, i.names, &base_name);
    let applied: Result<crate::fight::apply::Applied, Fail> = apply(i.pack, i.recipe);
    let (cur_g, notes, refusal): (Option<Graphs>, Vec<Note>, J) = match &applied {
        Ok(ap) => (
            ap.own.iter().find(|n| n.ends_with(FIGHT_END)).zip(ap.own.iter().find(|n| n.ends_with(MODULE_END))).and_then(|(f, m)| graphs_of(&ap.entries, f, m).ok()),
            ap.notes.clone(),
            J::Null,
        ),
        Err(Fail::Refused(r)) => (None, Vec::new(), refusal_json(r)),
        Err(Fail::Build(e)) => (None, Vec::new(), refusal_json(&Refusal::new(Kind::Base, e.to_string()))),
    };
    let shown_g: &Graphs = cur_g.as_ref().unwrap_or(&base_g);
    let cur: Levels = if cur_g.is_some() { levels(shown_g, &base_g, i.cards, i.names, &base_name) } else { levels(&base_g, &base_g, i.cards, i.names, &base_name) };
    let perc: Option<&[u8]> = i.pack.iter().find(|e| e.name == pk::perception_file(&base_name)).map(|e| e.data.as_slice());
    let mut lv: Vec<J> = vec![level_json(&shown_g.fight, &cur.fight)];
    let mut swing_error: J = J::Null;
    match &cur.swing {
        Ok(s) => lv.push(level_json(&shown_g.module, s)),
        Err(e) => swing_error = J::from(e.as_str()),
    }
    let rows: Vec<J> = notes.iter().map(|n| J::obj().with("change", J::Int(n.change as i64)).with("text", J::from(n.text.as_str()))).collect();
    let built: bool = adding_built(i);
    top.with("levels", J::Arr(lv))
        .with("swing_error", swing_error)
        .with("enemy_values", enemy::json(perc, i.recipe))
        .with("addable", addable(i, built))
        .with("changes", J::Arr(words::words(i.recipe, &tts(&base, &base_g), i.cards, perc).into_iter().map(J::from).collect()))
        .with("notes", J::Arr(rows))
        .with("refusal", refusal)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet as Bs;
    use std::path::PathBuf as PB;

    use super::*;
    use crate::fight::recipe::parse;
    use crate::romfs::Romfs;
    use crate::sarc;

    const BASE: &str = "Enemy_Moblin_Club";
    const ENEMY: &str = "Enemy_C_MoblinClub";
    const FIGHT_G: &str = "fight:LandBattle";
    const SWING_G: &str = "action:BasicAttack";

    fn game() -> Option<Romfs> {
        let p: PB = ootrr_game::test_romfs::path();
        if !p.join("Pack").is_dir() {
            eprintln!("skipped: no game folder at {}, set OOTRR_ROMFS and OOTRR_TESTS=all", p.display());
            return None;
        }
        Some(Romfs::open(&p).unwrap())
    }

    fn pack(rf: &mut Romfs) -> Vec<Entry> {
        sarc::parse(&rf.read_zs(&pk::pack_of(BASE)).unwrap()).unwrap()
    }

    fn rec(changes: &str) -> Recipe {
        parse(&format!(r#"{{"format": 1, "enemy": "{ENEMY}", "base": "{BASE}", "changes": [{changes}]}}"#)).unwrap()
    }

    fn run(es: &[Entry], r: &Recipe, asb: Option<&[u8]>) -> J {
        let c: Cards = Cards::load().unwrap();
        let n: Names = Names::load().unwrap();
        view(&Inputs { pack: es, recipe: r, cards: &c, names: &n, asb })
    }

    fn get<'a>(j: &'a J, k: &str) -> &'a J {
        j.get(k).unwrap_or_else(|| panic!("no {k}"))
    }

    fn list<'a>(j: &'a J, k: &str) -> &'a [J] {
        get(j, k).as_arr().unwrap_or_else(|| panic!("{k} is not a list"))
    }

    fn text(j: &J, k: &str) -> String {
        get(j, k).as_str().map_or_else(|| "-".to_string(), str::to_string)
    }

    fn level<'a>(v: &'a J, id: &str) -> &'a J {
        list(v, "levels").iter().find(|l| text(l, "id") == id).unwrap_or_else(|| panic!("no level {id}"))
    }

    fn card<'a>(l: &'a J, title: &str) -> &'a J {
        list(l, "cards").iter().find(|c| text(c, "title") == title).unwrap_or_else(|| panic!("no card {title}"))
    }

    fn to_text(x: &J) -> String {
        let t: String = text(x, "to");
        let lock: &str = if get(x, "locked") != &J::Null { "L" } else if get(x, "edge") == &J::Null { "?" } else { "" };
        format!("{}->{}{}", text(x, "label"), if get(x, "open") == &J::Bool(true) { "OPEN".to_string() } else { t }, lock)
    }

    fn plain(l: &J) -> String {
        let mut s: String = format!("{} {:?} start {}\n", text(l, "id"), text(l, "title"), to_text(get(l, "start")));
        for c in list(l, "cards") {
            let ex: Vec<String> = list(c, "exits").iter().map(to_text).collect();
            let fs: Vec<String> = list(c, "fields")
                .iter()
                .map(|f| format!("{}={}{}{}{}", text(f, "key"), get(f, "value").pretty().trim(), text(f, "unit"), if get(f, "not_tried") == &J::Bool(true) { " NT" } else { "" }, if get(f, "read_only") != &J::Null { " RO" } else { "" }))
                .collect();
            let rm: &str = if get(get(c, "remove"), "ok") == &J::Bool(true) { " rm" } else { "" };
            let op: &str = if get(c, "open") != &J::Null { " open" } else { "" };
            s += format!("  {} [{}] {:?} ({}){}{} exits: {} fields: {}", text(c, "id"), text(c, "kind"), text(c, "title"), text(c, "game_name"), rm, op, ex.join(", "), fs.join(", ")).trim_end();
            s += "\n";
        }
        for f in list(l, "folded") {
            s += &format!("  folded {:?} x{}{}\n", text(f, "name"), get(f, "count").as_i64().unwrap_or(0), if get(f, "no_name") == &J::Bool(true) { " NO NAME" } else { "" });
        }
        s
    }

    fn pin(got: &str, snap: &str) -> Result<(), String> {
        if snap.trim().is_empty() {
            return Err("the snapshot file is empty".to_string());
        }
        let snap: String = snap.replace("\r\n", "\n");
        if got != snap {
            return Err(format!("the snapshot differs\n--- got\n{got}--- file\n{snap}"));
        }
        Ok(())
    }

    fn pinned(got: &str, snap: &str) {
        if let Err(e) = pin(got, snap) {
            panic!("{e}");
        }
    }

    fn index_of(a: &Ainb, r: &J) -> Option<usize> {
        let want: String = format!("{}:{}", text(r, "class"), text(r, "guid"));
        (0..a.els.len()).find(|&i| crate::fight::recipe::label_of(a, i) == want)
    }

    fn land(a: &Ainb, l: &J, c: usize, depth: usize) -> Option<String> {
        if c >= a.els.len() || depth > 8 {
            return None;
        }
        if a.el_type(c) == 0 && a.el_name(c) == model::END_CLASS {
            return Some("end".to_string());
        }
        if let Some(k) = list(l, "cards").iter().find(|k| list(k, "nodes").iter().any(|v| v.as_i64() == Some(c as i64))) {
            return Some(text(k, "id"));
        }
        if matches!(a.el_type(c), 2 | 3) {
            return model::plugs(a, c).iter().find_map(|q| land(a, l, q.a as usize, depth + 1));
        }
        None
    }

    fn check_exits(a: &Ainb, l: &J) -> Result<usize, String> {
        let mut seen: usize = 0;
        let mut all: Vec<(String, &J)> = vec![("start".to_string(), get(l, "start"))];
        for c in list(l, "cards") {
            for x in list(c, "exits") {
                all.push((format!("{} exit {}", text(c, "id"), text(x, "name")), x));
            }
        }
        for (who, x) in all {
            let edge: &J = get(x, "edge");
            if edge == &J::Null {
                continue;
            }
            let child: Option<usize> = if edge.get("from").is_some() {
                crate::ainb::root(a)
            } else {
                let from: usize = index_of(a, get(edge, "node")).ok_or_else(|| format!("{who}: the node of its edge is not in the graph"))?;
                let ex: String = text(edge, "exit");
                if ex == "+" {
                    continue;
                }
                model::child_at(a, from, &ex)
            };
            let got: String = match child {
                None => "-".to_string(),
                Some(c) => land(a, l, c, 0).unwrap_or_else(|| format!("node {c} on no card")),
            };
            if got != text(x, "to") {
                return Err(format!("{who}: the view says it leads to {}, the graph says {got}", text(x, "to")));
            }
            seen += 1;
        }
        Ok(seen)
    }

    fn graphs_after(es: &[Entry], r: &Recipe) -> Graphs {
        let ap: crate::fight::apply::Applied = match apply(es, r) {
            Ok(a) => a,
            Err(_) => panic!("the recipe was refused"),
        };
        let f: &String = ap.own.iter().find(|n| n.ends_with(FIGHT_END)).unwrap();
        let m: &String = ap.own.iter().find(|n| n.ends_with(MODULE_END)).unwrap();
        graphs_of(&ap.entries, f, m).unwrap()
    }

    fn nodes_of(l: &J) -> Vec<i64> {
        let mut v: Vec<i64> = Vec::new();
        for c in list(l, "cards") {
            v.extend(list(c, "nodes").iter().filter_map(J::as_i64));
        }
        for f in list(l, "folded") {
            v.extend(list(f, "nodes").iter().filter_map(J::as_i64));
        }
        v
    }

    fn base_view() -> Option<(Vec<Entry>, J)> {
        let mut rf: Romfs = game()?;
        let es: Vec<Entry> = pack(&mut rf);
        let v: J = run(&es, &rec(""), None);
        Some((es, v))
    }

    #[test]
    fn the_games_own_fight_and_swing_read_as_cards_exits_and_folded_kinds() {
        let Some((_, v)) = base_view() else { return };
        assert_eq!(get(&v, "refusal"), &J::Null);
        assert_eq!(get(&v, "swing_error"), &J::Null);
        let fight: String = plain(level(&v, "fight"));
        let swing: String = plain(level(&v, "swing"));
        eprintln!("{fight}{swing}");
        pinned(&fight, include_str!("view/fight.snap"));
        pinned(&swing, include_str!("view/swing.snap"));
        for id in ["fight", "swing"] {
            for c in list(level(&v, id), "cards") {
                assert_eq!(get(c, "linked"), &J::Bool(true), "{id} {}", text(c, "id"));
            }
        }
    }

    #[test]
    fn every_exit_of_the_games_own_levels_leads_where_the_graph_itself_says() {
        let Some((es, v)) = base_view() else { return };
        let g: Graphs = graphs_after(&es, &rec(""));
        let (f, s): (usize, usize) = (check_exits(&g.fight, level(&v, "fight")).unwrap(), check_exits(&g.module, level(&v, "swing")).unwrap());
        eprintln!("exits checked against the graph: fight {f}, swing {s}");
        assert_eq!((f, s), (4, 6));
    }

    #[test]
    fn an_empty_snapshot_file_fails_and_so_does_an_exit_that_leads_somewhere_the_graph_does_not() {
        let Some((es, v)) = base_view() else { return };
        let fight: String = plain(level(&v, "fight"));
        assert!(pin(&fight, "").unwrap_err().contains("empty"));
        assert!(pin(&fight, "\n").unwrap_err().contains("empty"));
        assert!(pin(&fight, &fight).is_ok());
        let sel: J = get(card(level(&v, "fight"), "Is Link in front?"), "node").clone();
        let still: J = get(card(level(&v, "fight"), "Stand still"), "node").clone();
        let r: Recipe = rec(&link_text(FIGHT_G, &J::obj().with("node", sel).with("exit", J::from("InsideRange")), &still));
        let other: Graphs = graphs_after(&es, &r);
        let e: String = check_exits(&other.fight, level(&v, "fight")).unwrap_err();
        eprintln!("{e}");
        assert!(e.contains("the graph says"));
    }

    #[test]
    fn a_card_taken_out_or_passed_by_is_listed_unlinked_and_every_other_exit_stays() {
        let Some((es, v)) = base_view() else { return };
        let same = |b: &J, n: &J, skip: &[&str]| {
            for c in list(b, "cards").iter().filter(|c| !skip.contains(&text(c, "id").as_str())) {
                let id: String = text(c, "id");
                assert_eq!(get(card_by_id(n, &id), "exits").pretty(), get(c, "exits").pretty(), "exits of {id}");
                assert_eq!(get(card_by_id(n, &id), "linked"), &J::Bool(true), "{id}");
            }
        };
        let (bs, bf): (&J, &J) = (level(&v, "swing"), level(&v, "fight"));
        let wave: String = get(get(card_by_id(bs, "wave"), "remove"), "node").pretty();
        let w: J = run(&es, &rec(&format!(r#"{{"op": "remove", "in": "{SWING_G}", "node": {wave}}}"#)), None);
        assert_eq!(get(&w, "refusal"), &J::Null, "{}", get(&w, "refusal").pretty());
        assert_eq!(get(&w, "swing_error"), &J::Null);
        let ns: &J = level(&w, "swing");
        assert_eq!(list(ns, "cards").len(), list(bs, "cards").len());
        assert_eq!(get(card_by_id(ns, "wave"), "linked"), &J::Bool(false));
        same(bs, ns, &["wave", "all"]);
        let all: &[J] = list(card_by_id(ns, "all"), "exits");
        assert_eq!(all[0].pretty(), list(card_by_id(bs, "all"), "exits")[0].pretty());
        assert_eq!(get(&all[1], "open"), &J::Bool(true));
        assert_eq!(get(get(&all[1], "edge"), "exit"), &J::from("+"));
        assert_eq!(all[2].pretty(), list(card_by_id(bs, "all"), "exits")[2].pretty());
        eprintln!("{}", plain(ns));
        let wait: String = get(get(card_by_id(bs, "wait"), "remove"), "node").pretty();
        let x: J = run(&es, &rec(&format!(r#"{{"op": "remove", "in": "{SWING_G}", "node": {wait}}}"#)), None);
        assert_eq!(get(&x, "refusal"), &J::Null, "{}", get(&x, "refusal").pretty());
        let ws: &J = level(&x, "swing");
        let gone: &J = card_by_id(ws, "wait");
        assert_eq!(get(gone, "linked"), &J::Bool(false));
        let done: &J = &list(gone, "exits")[0];
        assert_eq!(get(done, "edge"), &J::Null);
        assert_ne!(get(done, "locked"), &J::Null);
        eprintln!("{}", plain(ws));
        let look: &J = card(bf, "Look around");
        let id: String = text(look, "id");
        let next: String = text(&list(look, "exits")[0], "to");
        let (from, edge): (String, J) = list(bf, "cards").iter().flat_map(|c| list(c, "exits").iter().map(move |e| (text(c, "id"), e))).find(|(_, e)| text(e, "to") == id).map(|(c, e)| (c, get(e, "edge").clone())).unwrap();
        let target: J = get(card_by_id(bf, &next), "node").clone();
        let p: J = run(&es, &rec(&link_text(FIGHT_G, &edge, &target)), None);
        assert_eq!(get(&p, "refusal"), &J::Null, "{}", get(&p, "refusal").pretty());
        let nf: &J = level(&p, "fight");
        eprintln!("{from} was the way to {id}, now past it to {next}\n{}", plain(nf));
        assert_eq!(get(card_by_id(nf, &id), "linked"), &J::Bool(false));
        assert_eq!(get(card_by_id(nf, &next), "linked"), &J::Bool(true));
        same(bf, nf, &[id.as_str(), next.as_str(), from.as_str()]);
        let exits_of = |l: &J, c: &str| -> Vec<String> { list(card_by_id(l, c), "exits").iter().filter(|e| text(e, "to") != id && text(e, "to") != next).map(|e| e.pretty()).collect() };
        assert_eq!(exits_of(nf, &from), exits_of(bf, &from));
    }

    #[test]
    fn every_reached_node_is_on_a_card_or_in_a_folded_kind_and_none_is_on_two() {
        let Some((es, v)) = base_view() else { return };
        let mut edited: Option<J> = None;
        let sel: &J = get(card(level(&v, "fight"), "Is Link in front?"), "node");
        let ch: String = format!(r#"{{"op": "set", "in": "{FIGHT_G}", "node": {}, "value": "Range", "to": 0.5}}"#, sel.pretty());
        edited.replace(run(&es, &rec(&ch), None));
        for (name, j) in [("own", &v), ("edited", edited.as_ref().unwrap())] {
            for id in ["fight", "swing"] {
                let l: &J = level(j, id);
                let ns: Vec<i64> = nodes_of(l);
                let set: Bs<i64> = ns.iter().copied().collect();
                let a: Ainb = {
                    let m: String = module_name(&es).unwrap();
                    graph_in(&es, &if id == "fight" { format!("AI/{BASE}_{FIGHT}.actionseq.root.ainb") } else { m }).unwrap()
                };
                let reach: Vec<usize> = all_reached(&a);
                let missing: Vec<usize> = reach.iter().copied().filter(|n| !set.contains(&(*n as i64))).collect();
                assert!(missing.is_empty(), "{name} {id}: reached nodes on no card and in no folded kind: {missing:?}");
                assert_eq!(set.len(), ns.len(), "{name} {id}: a node is listed twice");
                eprintln!("{name} {id}: {} reached nodes, {} listed", reach.len(), set.len());
            }
        }
    }

    fn link_text(graph: &str, edge: &J, to: &J) -> String {
        let from: String = if edge.get("from").is_some() { "\"start\"".to_string() } else { get(edge, "node").pretty() };
        let exit: String = match edge.get("exit") {
            Some(x) => format!(", \"exit\": {}", x.pretty()),
            None => String::new(),
        };
        format!(r#"{{"op": "link", "in": "{graph}", "from": {from}{exit}, "to": {to}}}"#, to = to.pretty())
    }

    #[test]
    fn every_exit_of_the_view_linked_to_another_card_shows_that_link_in_the_view_of_the_result() {
        let Some((es, v)) = base_view() else { return };
        let (mut tried, mut shown, mut refused, mut locked): (usize, usize, usize, usize) = (0, 0, 0, 0);
        for id in ["fight", "swing"] {
            let l: &J = level(&v, id);
            let graph: &str = if id == "fight" { FIGHT_G } else { SWING_G };
            let mut exits: Vec<(String, &J, String)> = vec![("start".to_string(), get(l, "start"), String::new())];
            for c in list(l, "cards") {
                for x in list(c, "exits") {
                    exits.push((text(c, "id"), x, text(x, "name")));
                }
            }
            for (cid, x, name) in exits {
                if get(x, "locked") != &J::Null {
                    locked += 1;
                }
                let edge: &J = get(x, "edge");
                if get(x, "locked") != &J::Null || edge == &J::Null {
                    continue;
                }
                let cards: &[J] = list(l, "cards");
                let mut targets: Vec<(String, J)> = vec![("end".to_string(), J::from("end"))];
                for c in cards.iter().filter(|c| text(c, "id") != cid && text(c, "kind") != "question").take(3) {
                    targets.push((text(c, "id"), get(c, "node").clone()));
                }
                let mut ok: bool = false;
                for (want, to) in targets {
                    tried += 1;
                    let r: Recipe = rec(&link_text(graph, edge, &to));
                    let w: J = run(&es, &r, None);
                    if get(&w, "refusal") != &J::Null {
                        refused += 1;
                        continue;
                    }
                    let nl: &J = level(&w, id);
                    let ex: &J = if cid == "start" { get(nl, "start") } else { list(card_by_id(nl, &cid), "exits").iter().find(|e| text(e, "name") == name).unwrap() };
                    assert_eq!(text(ex, "to"), want, "{id} {cid} exit {name}: after linking to {want} the view says {}", text(ex, "to"));
                    shown += 1;
                    ok = true;
                }
                assert!(ok, "{id} {cid} exit {name}: no link could be made at all");
            }
        }
        eprintln!("{tried} links tried, {shown} shown in the result, {refused} refused by the check, {locked} exits locked with a reason");
        assert!(shown >= 10);
    }

    fn card_by_id<'a>(l: &'a J, id: &str) -> &'a J {
        list(l, "cards").iter().find(|c| text(c, "id") == id).unwrap_or_else(|| panic!("no card {id}"))
    }

    #[test]
    fn an_edited_recipe_shows_its_changes_in_both_levels_and_in_words() {
        let Some((es, v)) = base_view() else { return };
        let sel: String = get(card(level(&v, "fight"), "Is Link in front?"), "node").pretty();
        let still: String = get(card(level(&v, "fight"), "Stand still"), "node").pretty();
        let wait: String = get(get(card_by_id(level(&v, "swing"), "wait"), "remove"), "node").pretty();
        let ch: String = format!(
            r#"{{"op": "set", "in": "{FIGHT_G}", "node": {sel}, "value": "Range", "to": 0.3490658}},
            {{"op": "link", "in": "{FIGHT_G}", "from": {sel}, "exit": "InsideRange", "to": {still}}},
            {{"op": "set", "in": "{SWING_G}", "node": {wait}, "value": "BaseFrameTime", "to": 60}},
            {{"op": "data", "file": "PerceptionReceiverParam", "path": "SightParam/DiscoverAngle", "to": 360}}"#
        );
        let w: J = run(&es, &rec(&ch), None);
        assert_eq!(get(&w, "refusal"), &J::Null, "{}", get(&w, "refusal").pretty());
        let fight: String = plain(level(&w, "fight"));
        let swing: String = plain(level(&w, "swing"));
        let words: Vec<String> = list(&w, "changes").iter().map(|x| x.as_str().unwrap().to_string()).collect();
        let vals: String = list(get(&w, "enemy_values"), "values").iter().map(|x| format!("{}={} (was {}) changed={}", text(x, "name"), get(x, "value").pretty(), get(x, "base").pretty(), get(x, "changed").pretty())).collect::<Vec<String>>().join("\n");
        eprintln!("{fight}{swing}{}\n{vals}", words.join("\n"));
        pinned(&format!("{fight}{swing}{}\n{vals}\n", words.join("\n")), include_str!("view/edited.snap"));
        let g: Graphs = graphs_after(&es, &rec(&ch));
        eprintln!("exits checked against the edited graph: fight {}, swing {}", check_exits(&g.fight, level(&w, "fight")).unwrap(), check_exits(&g.module, level(&w, "swing")).unwrap());
    }

    #[test]
    fn a_recipe_with_an_add_or_a_bad_node_shows_the_refusal_and_still_shows_the_cards() {
        let Some((es, v)) = base_view() else { return };
        let add: J = run(&es, &rec(&format!(r#"{{"op": "add", "in": "{FIGHT_G}", "id": "x", "card": "stand_still"}}"#)), None);
        assert_eq!(text(get(&add, "refusal"), "kind"), "not_built");
        assert_eq!(plain(level(&add, "fight")), plain(level(&v, "fight")));
        assert!(list(&add, "changes")[0].as_str().unwrap().contains("not built yet"));
        let bad: J = run(&es, &rec(&format!(r#"{{"op": "remove", "in": "{FIGHT_G}", "node": {{"class": "Sequential", "guid": "00000000000000000000000000000000"}}}}"#)), None);
        assert_eq!(text(get(&bad, "refusal"), "kind"), "no_match");
        assert_eq!(get(get(&bad, "refusal"), "change"), &J::Int(0));
        assert_eq!(list(&bad, "levels").len(), 2);
        let both: J = run(&es, &rec(&format!(r#"{{"op": "link", "in": "reaction:Burn", "from": "start", "to": "end"}}"#)), None);
        assert_eq!(text(get(&both, "refusal"), "kind"), "graph");
        assert_eq!(list(&both, "levels").len(), 2);
        assert_eq!(get(get(&v, "addable"), "built"), &J::Bool(false));
    }

    #[test]
    fn no_field_without_a_tried_value_lacks_the_not_tried_tag_and_only_the_two_tried_values_are_not_tagged() {
        let Some((es, v)) = base_view() else { return };
        let mut n: usize = 0;
        let mut yes: Vec<String> = Vec::new();
        for id in ["fight", "swing"] {
            for c in list(level(&v, id), "cards") {
                for f in list(c, "fields") {
                    n += 1;
                    let (t, nt): (String, bool) = (text(f, "tried"), get(f, "not_tried") == &J::Bool(true));
                    assert_eq!(nt, t == "no", "{} {}: tried {t}, not_tried {nt}", text(c, "title"), text(f, "key"));
                    if t == "yes" {
                        yes.push(format!("{}.{}", text(c, "id"), text(f, "key")));
                    }
                }
            }
        }
        for r in list(get(&v, "enemy_values"), "values") {
            assert_eq!(get(r, "not_tried"), &J::Bool(true), "{}", text(r, "name"));
        }
        let cs: Cards = Cards::load().unwrap();
        let tried: usize = cs.cards.iter().flat_map(|c| c.fields.iter()).filter(|f| f.tried != crate::fight::cards::Tried::No).count();
        for c in list(get(&v, "addable"), "cards") {
            for f in list(c, "fields") {
                let t: &crate::fight::cards::Field = cs.card(&text(c, "card")).unwrap().field(&text(f, "key")).unwrap();
                assert_eq!(get(f, "not_tried") == &J::Bool(true), t.tried == crate::fight::cards::Tried::No, "{} {}", text(c, "card"), text(f, "key"));
                n += 1;
            }
        }
        eprintln!("{n} fields checked, tried in the cards file: {tried}, tried on the graph cards: {yes:?}");
        assert_eq!(tried, 3);
        assert!(yes.iter().all(|y| y.ends_with(".angle") || y.ends_with(".clip")), "{yes:?}");
        assert!(es.len() > 5);
    }

    #[test]
    fn the_cards_he_can_add_say_which_he_can_use_and_why_not_and_the_reasons_of_read_only_fields_differ() {
        let Some(mut rf) = game() else { return };
        let es: Vec<Entry> = pack(&mut rf);
        let asb: Vec<u8> = rf.read_zs("AS/Enemy_Moblin_Club.root.asb.zs").unwrap();
        let v: J = run(&es, &rec(""), Some(&asb));
        let cards: &[J] = list(get(&v, "addable"), "cards");
        let usable: Vec<(String, bool)> = cards.iter().map(|c| (text(c, "card"), get(c, "usable") == &J::Bool(true))).collect();
        eprintln!("{usable:?}");
        assert_eq!(usable.iter().filter(|u| !u.1).map(|u| u.0.as_str()).collect::<Vec<&str>>(), ["run_to_link", "walk_to_link"]);
        let run_c: &J = cards.iter().find(|c| text(c, "card") == "run_to_link").unwrap();
        assert!(text(run_c, "reason").contains("no animation for it"), "{}", text(run_c, "reason"));
        let turn: &J = cards.iter().find(|c| text(c, "card") == "turn_to_link").unwrap();
        let speed: &J = list(turn, "fields").iter().find(|f| text(f, "key") == "speed").unwrap();
        assert!(text(speed, "read_only").contains("do nothing"));
        let stop: &J = list(run_c, "fields").iter().find(|f| text(f, "key") == "stop_distance").unwrap();
        assert_eq!(get(stop, "read_only"), &J::Null);
        assert_eq!(get(get(&v, "addable"), "checked_animations"), &J::Bool(true));
        let n: Names = Names::load().unwrap();
        let c: Cards = Cards::load().unwrap();
        let run_t: &Tc = c.card("run_to_link").unwrap();
        let f: &crate::fight::cards::Field = run_t.field("speed").unwrap();
        let d: Fd = fields::of_field(&Ainb::parse(&es.iter().find(|e| e.name == format!("AI/{BASE}_{FIGHT}.actionseq.root.ainb")).unwrap().data).unwrap(), &n, f, None, run_t, false).unwrap();
        assert_eq!(d.read_only.as_deref(), Some(fields::WHY_ACTION));
        let m: String = module_name(&es).unwrap();
        let a: Ainb = graph_in(&es, &m).unwrap();
        match fields::read(&a, 74, crate::fight::cards::FieldSlot::Input, "F32", crate::fight::cards::Type::F32) {
            fields::Got::Fed(s) => assert_eq!(s, 16),
            _ => panic!("the side picker's number is fed by another node"),
        }
        let fa: Ainb = graph_in(&es, &format!("AI/{BASE}_{FIGHT}.actionseq.root.ainb")).unwrap();
        assert!(matches!(fields::read(&fa, 5, crate::fight::cards::FieldSlot::Input, "Range", crate::fight::cards::Type::F32), fields::Got::Param));
    }

    #[test]
    fn the_swing_description_fails_when_the_graph_no_longer_fits_it() {
        let Some(mut rf) = game() else { return };
        let es: Vec<Entry> = pack(&mut rf);
        let a: Ainb = graph_in(&es, &module_name(&es).unwrap()).unwrap();
        let n: Names = Names::load().unwrap();
        let c: Cards = Cards::load().unwrap();
        let (t, f): (Vec<swing::K>, Vec<swing::F>) = (swing::table(), swing::folds());
        swing::fit(&a, &t, &f, &n, &c).unwrap();
        let mut t1: Vec<swing::K> = t.clone();
        t1[2].class = "ExecuteGenericCounter";
        assert!(swing::fit(&a, &t1, &f, &n, &c).unwrap_err().contains("clip"));
        let mut t2: Vec<swing::K> = t.clone();
        t2[1].kids.reverse();
        assert!(swing::fit(&a, &t2, &f, &n, &c).unwrap_err().contains("exit"));
        let mut f1: Vec<swing::F> = f.clone();
        f1[0].root = 3;
        assert!(swing::fit(&a, &t, &f1, &n, &c).unwrap_err().contains("Guard"));
        let mut t3: Vec<swing::K> = t.clone();
        t3[0].entry = 9999;
        assert!(swing::fit(&a, &t3, &f, &n, &c).is_err());
    }
}
