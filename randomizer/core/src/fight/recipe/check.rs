use super::refusal::{Kind, Refusal};
use super::{Card, Change, Graph, NodeRef, Recipe, Source, Target};
use crate::ainb::Ainb;

pub fn check(r: &Recipe) -> Result<(), Refusal> {
    let mut seen: Vec<(&str, &Graph)> = Vec::new();
    for (i, c) in r.changes.iter().enumerate() {
        step(r, i, c, &mut seen).map_err(|e| e.at_change(i))?;
    }
    Ok(())
}

pub fn resolve(a: &Ainb, r: &NodeRef) -> Result<usize, Refusal> {
    let hits: Vec<usize> = a.find_els(&r.class).into_iter().filter(|&i| hex(&a.els[i][0x2c..0x3c]) == r.guid).collect();
    if hits.len() == 1 {
        return Ok(hits[0]);
    }
    let kind: Kind = if hits.is_empty() { Kind::NoMatch } else { Kind::ManyMatch };
    Err(Refusal::new(kind, format!("{}:{} matches {} nodes in the graph, wanted exactly 1", r.class, r.guid, hits.len())).at_card(label(r)).found(hits.len()))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn label(r: &NodeRef) -> String {
    format!("{}:{}", r.class, r.guid)
}

fn step<'a>(r: &'a Recipe, i: usize, c: &'a Change, seen: &mut Vec<(&'a str, &'a Graph)>) -> Result<(), Refusal> {
    match c {
        Change::Code { routine, .. } => Err(Refusal::new(Kind::NotBuilt, format!("code {routine} is not built yet"))),
        Change::Data { .. } => Ok(()),
        Change::Link { graph, from, exit, to } => {
            allowed(graph)?;
            let on_exit = |e: Refusal| -> Refusal {
                match exit {
                    Some(x) => e.at_exit(x.as_str()),
                    None => e,
                }
            };
            if let Source::Card(x) = from {
                used(r, i, x, graph, seen).map_err(on_exit)?;
            }
            if let Target::Card(x) = to {
                used(r, i, x, graph, seen).map_err(on_exit)?;
            }
            Ok(())
        }
        Change::Add { graph, id, .. } => {
            allowed(graph)?;
            if seen.iter().any(|e| e.0 == id) {
                return Err(Refusal::new(Kind::IdTwice, format!("id {id} is added twice")).at_card(id.as_str()));
            }
            seen.push((id.as_str(), graph));
            Ok(())
        }
        Change::Remove { graph, node } | Change::Set { graph, node, .. } => {
            allowed(graph)?;
            used(r, i, node, graph, seen)
        }
        Change::Feed { graph, node, source, .. } => {
            allowed(graph)?;
            used(r, i, node, graph, seen)?;
            used(r, i, source, graph, seen)
        }
    }
}

fn allowed(g: &Graph) -> Result<(), Refusal> {
    match g {
        Graph::Fight(n) if n == "LandBattle" => Ok(()),
        Graph::Action(n) if n == "BasicAttack" => Ok(()),
        _ => Err(Refusal::new(Kind::Graph, format!("in {}: format 1 accepts fight:LandBattle and action:BasicAttack", g.text()))),
    }
}

fn used(r: &Recipe, i: usize, c: &Card, g: &Graph, seen: &[(&str, &Graph)]) -> Result<(), Refusal> {
    let Card::Added(id) = c else {
        return Ok(());
    };
    if let Some(e) = seen.iter().find(|e| e.0 == id) {
        if e.1 == g {
            return Ok(());
        }
        return Err(Refusal::new(Kind::IdOtherGraph, format!("id {id} was added in {}, not in {}", e.1.text(), g.text())).at_card(id.as_str()));
    }
    let later: bool = r.changes[i..].iter().any(|x| matches!(x, Change::Add { id: n, .. } if n == id));
    if later {
        return Err(Refusal::new(Kind::IdBeforeAdd, format!("id {id} is used before its add")).at_card(id.as_str()));
    }
    Err(Refusal::new(Kind::IdUnknown, format!("id {id} is never added")).at_card(id.as_str()))
}
