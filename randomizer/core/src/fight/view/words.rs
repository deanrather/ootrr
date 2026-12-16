use super::enemy::{base_value, changed, ROWS};
use crate::fight::cards::Cards;
use crate::fight::recipe::{Card, Change, Graph, Mode, NodeRef, Recipe, Source, Target};
use crate::json::Json as J;

pub struct Tt {
    pub level: &'static str,
    pub r: NodeRef,
    pub title: String,
    pub exits: Vec<(String, String)>,
    pub fields: Vec<(String, String, String, f64)>,
}

fn level(g: &Graph) -> &'static str {
    match g {
        Graph::Fight(_) => "fight",
        Graph::Action(_) => "swing",
        _ => "",
    }
}

fn where_in(g: &Graph) -> &'static str {
    match g {
        Graph::Fight(_) => "In the fight",
        Graph::Action(_) => "In the swing",
        _ => "In another graph",
    }
}

fn title(tt: &[Tt], cards: &Cards, r: &Recipe, l: &'static str, c: &Card) -> String {
    match c {
        Card::Added(id) => r
            .changes
            .iter()
            .find_map(|x| match x {
                Change::Add { id: i, card, .. } if i == id => Some(format!("the new card \u{201c}{}\u{201d}", cards.card(card).map_or(card.as_str(), |t| t.name.as_str()))),
                _ => None,
            })
            .unwrap_or_else(|| format!("the new card {id}")),
        Card::Node(n) => tt.iter().find(|t| t.level == l && t.r == *n).map_or_else(|| format!("{} ({})", n.class, &n.guid[..n.guid.len().min(8)]), |t| format!("\u{201c}{}\u{201d}", t.title)),
    }
}

fn shown(v: &J, scale: f64) -> String {
    match v {
        J::Int(i) => format!("{}", (*i as f64) / scale).trim_end_matches(".0").to_string(),
        J::Num(f) => format!("{}", ((f / scale) * 10000.0).round() / 10000.0),
        J::Bool(b) => if *b { "on" } else { "off" }.to_string(),
        J::Str(s) => s.clone(),
        _ => "?".to_string(),
    }
}

pub fn words(r: &Recipe, tt: &[Tt], cards: &Cards, perception: Option<&[u8]>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in &r.changes {
        let line: String = match c {
            Change::Link { graph, from, exit, to } => {
                let l: &'static str = level(graph);
                let t: String = match to {
                    Target::End => "the end".to_string(),
                    Target::Card(x) => title(tt, cards, r,l, x),
                };
                match (from, exit) {
                    (Source::Start, _) => format!("{}: the start now leads to {t}.", where_in(graph)),
                    (Source::Card(x), e) => {
                        let at: String = e.clone().unwrap_or_default();
                        let label: String = match x {
                            Card::Node(n) => tt.iter().find(|y| y.level == l && y.r == *n).and_then(|y| y.exits.iter().find(|z| z.0 == at).map(|z| z.1.clone())).unwrap_or(at.clone()),
                            Card::Added(_) => at.clone(),
                        };
                        if at == "+" {
                            format!("{}: {} gets one more exit, to {t}.", where_in(graph), title(tt, cards, r,l, x))
                        } else {
                            format!("{}: {}, \u{201c}{label}\u{201d} now leads to {t}.", where_in(graph), title(tt, cards, r,l, x))
                        }
                    }
                }
            }
            Change::Add { graph, card, .. } => {
                let n: String = cards.card(card).map_or(card.clone(), |x| x.name.clone());
                format!("{}: added the card \u{201c}{n}\u{201d}.", where_in(graph))
            }
            Change::Remove { graph, node } => format!("{}: took {} out of its row.", where_in(graph), title(tt, cards, r,level(graph), node)),
            Change::Set { graph, node, value, to } => {
                let l: &'static str = level(graph);
                let f: Option<&(String, String, String, f64)> = match node {
                    Card::Node(n) => tt.iter().find(|y| y.level == l && y.r == *n).and_then(|y| y.fields.iter().find(|z| z.0 == *value)),
                    Card::Added(_) => None,
                };
                let (name, unit, scale): (String, String, f64) = f.map_or((value.clone(), String::new(), 1.0), |f| (f.1.clone(), f.2.clone(), f.3));
                format!("{}: {}, {} set to {}{}.", where_in(graph), title(tt, cards, r,l, node), name.to_lowercase(), shown(to, scale), unit_text(&unit))
            }
            Change::Feed { graph, node, value, source, source_value } => {
                let l: &'static str = level(graph);
                format!("{}: {} reads {value} from {} ({source_value}).", where_in(graph), title(tt, cards, r,l, node), title(tt, cards, r,l, source))
            }
            Change::Data { file, path, mode, to } => {
                let row = ROWS.iter().find(|w| w.path == path && file == super::enemy::FILE);
                match (row, mode, to) {
                    (Some(w), Mode::Set, Some(t)) => {
                        let was: J = base_value(perception, path);
                        let was_text: String = if was == J::Null { String::new() } else { format!(" (was {}{})", shown(&was, 1.0), unit_text(w.unit)) };
                        let now: &J = changed(r, path).unwrap_or(t);
                        format!("{}: {} set to {}{}{was_text}.", w.group, w.name.to_lowercase(), shown(now, 1.0), unit_text(w.unit))
                    }
                    _ => format!("File {file}: {path} {} {}.", mode_text(*mode), to.as_ref().map_or(String::new(), |t| shown(t, 1.0))),
                }
            }
            Change::Code { routine, .. } => format!("Runs the routine {routine} (not built yet)."),
        };
        out.push(line);
    }
    out
}

fn unit_text(u: &str) -> String {
    if u.is_empty() { String::new() } else if u.starts_with('\u{b0}') { u.to_string() } else { format!(" {u}") }
}

fn mode_text(m: Mode) -> &'static str {
    match m {
        Mode::Set => "set to",
        Mode::Add => "added with",
        Mode::Remove => "removed",
    }
}
