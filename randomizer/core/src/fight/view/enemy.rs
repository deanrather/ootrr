use crate::byml::{Byml as By, Node as Nd};
use crate::fight::recipe::{Change, Mode, Recipe};
use crate::json::Json as J;

pub const FILE: &str = "PerceptionReceiverParam";
const LATER: &str = "This version changes only what he notices and when he gives up. This value lives in a file it does not write yet.";

pub struct Row {
    pub group: &'static str,
    pub path: &'static str,
    pub name: &'static str,
    pub unit: &'static str,
}

pub const ROWS: [Row; 5] = [
    Row { group: "What he notices", path: "SightParam/DiscoverHorizontalRange", name: "Sees Link from", unit: "m" },
    Row { group: "What he notices", path: "SightParam/DiscoverAngle", name: "Sees to each side", unit: "\u{b0}" },
    Row { group: "What he notices", path: "IntuitionParam/Range", name: "Senses Link without seeing him", unit: "m" },
    Row { group: "What he notices", path: "SightParam/IsCastRayForSightOcclusion", name: "Walls block his view", unit: "" },
    Row { group: "When he gives up", path: "SightParam/TrackHorizontalRange", name: "Loses sight of Link at", unit: "m" },
];

const LATER_ROWS: [(&str, &str); 3] = [("When he gives up", "Goes home afterwards"), ("Body", "Life"), ("Reacts to", "Hookshot, shock, ice, Light Arrows, critical and weak point hits")];

fn walk<'a>(root: &'a Nd, path: &str) -> Option<&'a Nd> {
    path.split('/').try_fold(root, |n, s| n.get(s))
}

fn json_of(n: &Nd) -> J {
    match n {
        Nd::Bool(b) => J::Bool(*b),
        Nd::I32(v) => J::Int(i64::from(*v)),
        Nd::U32(v) => J::Int(i64::from(*v)),
        Nd::I64(v) => J::Int(*v),
        Nd::F32(v) => J::Num((f64::from(*v) * 10000.0).round() / 10000.0),
        Nd::F64(v) => J::Num(*v),
        Nd::Str(s) => J::from(s.as_str()),
        _ => J::Null,
    }
}

pub fn base_value(file: Option<&[u8]>, path: &str) -> J {
    let Some(raw) = file else {
        return J::Null;
    };
    match By::parse(raw) {
        Ok(y) => walk(&y.root, path).map_or(J::Null, json_of),
        Err(_) => J::Null,
    }
}

pub fn changed<'a>(r: &'a Recipe, path: &str) -> Option<&'a J> {
    r.changes.iter().rev().find_map(|c| match c {
        Change::Data { file, path: p, mode: Mode::Set, to: Some(t) } if file == FILE && p == path => Some(t),
        _ => None,
    })
}

pub fn json(file: Option<&[u8]>, r: &Recipe) -> J {
    let rows: Vec<J> = ROWS
        .iter()
        .map(|w| {
            let base: J = base_value(file, w.path);
            let now: Option<&J> = changed(r, w.path);
            J::obj()
                .with("group", J::from(w.group))
                .with("name", J::from(w.name))
                .with("unit", J::from(w.unit))
                .with("value", now.cloned().unwrap_or_else(|| base.clone()))
                .with("base", base)
                .with("changed", J::Bool(now.is_some()))
                .with("not_tried", J::Bool(true))
                .with("tried", J::from("no"))
                .with("set", J::obj().with("file", J::from(FILE)).with("path", J::from(w.path)))
        })
        .collect();
    let later: Vec<J> = LATER_ROWS.iter().map(|(g, n)| J::obj().with("group", J::from(*g)).with("name", J::from(*n)).with("read_only", J::from(LATER))).collect();
    J::obj().with("values", J::Arr(rows)).with("later", J::Arr(later))
}
