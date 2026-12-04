use std::collections::BTreeMap as BM;

use crate::difficulty::gate_data::{Foe, Gate};
use crate::difficulty::gate_kills::{self, RoomKind};
use crate::difficulty::gate_plan::{leavable, Room};
use crate::difficulty::swap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cause {
    NoCandidate,
    NoTableRow,
    NotPlaced,
    NeedsItems,
    Banned,
    Young,
    NoOldRow,
    NoCover,
}

pub const CAUSES: &[Cause] = &[Cause::NoCandidate, Cause::NoTableRow, Cause::NotPlaced, Cause::NeedsItems, Cause::Banned, Cause::Young, Cause::NoOldRow, Cause::NoCover];

impl Cause {
    pub fn key(self) -> &'static str {
        match self {
            Cause::NoCandidate => "no_candidate",
            Cause::NoTableRow => "no_table_row",
            Cause::NotPlaced => "not_placed",
            Cause::NeedsItems => "needs_items",
            Cause::Banned => "banned",
            Cause::Young => "young_mini",
            Cause::NoOldRow => "no_old_row",
            Cause::NoCover => "no_cover",
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            Cause::NoCandidate => "no kind fits this spot",
            Cause::NoTableRow => "the kind has no kill table row",
            Cause::NotPlaced => "the kind is never placed as a replacement",
            Cause::NeedsItems => "the kind needs an adult's items to kill",
            Cause::Banned => "the kind is banned from this kill room",
            Cause::Young => "a miniboss is refused in a child room",
            Cause::NoOldRow => "the old kind has no kill table row, so what it needs killed is unknown",
            Cause::NoCover => "no fitting kind covers every way the old kind can be killed",
        }
    }
}

pub fn refusals(room: &Room, f: &Foe, all: bool) -> Vec<(String, Option<Cause>)> {
    let g: &Gate = room.gate;
    let free: bool = room.rule.is_some_and(|r| leavable(g, r));
    let young: bool = room.rule.is_none() && swap::child(&g.map);
    let old: Option<&RoomKind> = gate_kills::of(&f.kind);
    let mut out: Vec<(String, Option<Cause>)> = Vec::new();
    for o in f.kinds(all) {
        let Some(k) = gate_kills::of(o) else {
            out.push((o.clone(), Some(Cause::NoTableRow)));
            continue;
        };
        let c: Option<Cause> = if !k.place {
            Some(Cause::NotPlaced)
        } else if gate_kills::needs_items(k) {
            Some(Cause::NeedsItems)
        } else if gate_kills::banned(&g.id, k.gyaml) {
            Some(Cause::Banned)
        } else if young && gate_kills::mini(k.gyaml) {
            Some(Cause::Young)
        } else if free || old.is_some_and(|o| gate_kills::covers(o.gyaml, k.gyaml)) {
            None
        } else if old.is_none() {
            Some(Cause::NoOldRow)
        } else {
            Some(Cause::NoCover)
        };
        out.push((k.gyaml.to_string(), c));
    }
    out
}

fn tally(r: &[(String, Option<Cause>)]) -> BM<Cause, usize> {
    let mut n: BM<Cause, usize> = BM::new();
    for x in r {
        if let Some(c) = x.1 {
            *n.entry(c).or_insert(0) += 1;
        }
    }
    n
}

pub fn cause(room: &Room, f: &Foe, all: bool) -> Option<Cause> {
    let r: Vec<(String, Option<Cause>)> = refusals(room, f, all);
    if r.is_empty() {
        return Some(Cause::NoCandidate);
    }
    if r.iter().any(|x| x.1.is_none()) {
        return None;
    }
    tally(&r).into_iter().max_by_key(|(c, k)| (*k, std::cmp::Reverse(*c))).map(|x| x.0)
}

pub fn note(room: &Room, f: &Foe, all: bool) -> String {
    let r: Vec<(String, Option<Cause>)> = refusals(room, f, all);
    let Some(c) = cause(room, f, all) else {
        return String::new();
    };
    if c == Cause::NoCandidate {
        return format!("{}: it has no candidate kind in All kinds", c.text());
    }
    let parts: Vec<String> = tally(&r).iter().map(|(c, k)| format!("{k} {}", c.text())).collect();
    format!("{}: of {} candidate kinds, {}", c.text(), r.len(), parts.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::gate_data;
    use crate::difficulty::gate_plan;

    #[test]
    fn a_kind_has_no_refusal_exactly_when_the_option_list_holds_it() {
        let gates: Vec<Gate> = gate_data::catalog().unwrap();
        let rules: Vec<gate_data::Rule> = gate_data::rules().unwrap();
        let mut seen: usize = 0;
        for all in [false, true] {
            for g in &gates {
                let Ok(room) = gate_plan::room_in(g, &rules, all) else {
                    continue;
                };
                for f in &g.foes {
                    let opts: Vec<String> = gate_plan::options_in(&room, f, false, false, all).iter().map(|k| k.gyaml.to_string()).collect();
                    let free: Vec<String> = refusals(&room, f, all).into_iter().filter(|x| x.1.is_none()).map(|x| x.0).collect();
                    assert_eq!(opts, free, "{} {:x} all {all}", g.id, f.hash);
                    assert_eq!(cause(&room, f, all).is_none(), !opts.is_empty(), "{} {:x}", g.id, f.hash);
                    seen += 1;
                }
            }
        }
        assert!(seen > 100);
    }

    #[test]
    fn every_cause_has_a_key_and_a_text() {
        let keys: std::collections::BTreeSet<&str> = CAUSES.iter().map(|c| c.key()).collect();
        assert_eq!(keys.len(), CAUSES.len());
        assert!(CAUSES.iter().all(|c| !c.text().is_empty()));
    }
}
