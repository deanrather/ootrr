use crate::difficulty::gate_data::{Foe, Gate, Rule};
use crate::difficulty::gate_kills;
use crate::difficulty::gate_plan::{self, Change};
use crate::difficulty::gate_scan;
use crate::difficulty::horde;
use crate::difficulty::swap;
use crate::difficulty::swap_any;
use crate::difficulty::swap_fit::{self as sf, Spot, Table};
use crate::difficulty::swap_plando::{Entry, POINT, PREFIX};
use crate::difficulty::swap_rules;
use crate::difficulty::swap_why::{self as wy, Why as W};

pub const NEVER: &[&str] = &[
    "Enemy_Skulltula_Gold",
    "Enemy_Scrub_Business",
    "Enemy_Scrub_Deku_Brothers",
    "Enemy_Scrub_ForestStage",
    "Enemy_PhantomGanonHorse",
    "Enemy_Guay_Boss",
    "Enemy_MoblinClub_ShockWave",
    "Enemy_Poe_SistersBase",
    "Enemy_Poe_Base",
];

pub fn writable(g: &str) -> bool {
    sf::target(g).is_ok() || gate_scan::target(g).is_some()
}

pub fn listed(g: &str) -> bool {
    let lists: [&[&str]; 5] = [sf::PROPS, sf::BOSS_PARTS, sf::HANDS, sf::EVENT_KINDS, NEVER];
    g.starts_with(PREFIX) && !g.starts_with(swap::BOSS) && swap::not_ready(g).is_none() && !g.contains("Manager") && !lists.iter().any(|l| l.iter().any(|x| g.starts_with(x)))
}

pub fn plando_only(t: &Table) -> Vec<String> {
    kinds(t).into_iter().filter(|g| !writable(g)).collect()
}

pub fn kinds(t: &Table) -> Vec<String> {
    let mut v: Vec<String> = t.bodies.keys().cloned().collect();
    v.extend(t.spots.values().map(|s| s.kind.clone()));
    v.extend(horde::KINDS.iter().map(|k| k.gyaml.to_string()));
    v.extend(sf::MORE.iter().map(|k| k.gyaml.to_string()));
    v.extend(gate_kills::ROOM_KINDS.iter().map(|k| k.gyaml.to_string()));
    v.extend(gate_scan::STAND_INS.iter().map(|k| k.0.to_string()));
    v.extend(crate::difficulty::copies::names().iter().map(|k| k.to_string()));
    v.push(swap_rules::GATE.gyaml.to_string());
    v.push(swap_any::BEAMOS.gyaml.to_string());
    v.retain(|g| listed(g));
    v.sort();
    v.dedup();
    v
}

pub fn placeable(t: &Table, g: &str) -> bool {
    writable(g) || crate::difficulty::copies::base_of(g).is_some() || t.spots.values().any(|s| s.kind == g)
}

pub fn waited<'a>(gates: &'a [Gate], map: &str, h: u64) -> Option<(&'a Gate, &'a Foe)> {
    gates.iter().filter(|g| g.map == map).find_map(|g| g.foes.iter().find(|f| f.hash == h && gate_plan::waits_on(g, f)).map(|f| (g, f)))
}

fn logic(e: &Entry, from: &str, why: &str) -> String {
    format!("enemy plando: {} {:016x} ({from} -> {}) is not in logic: {why}", e.map(), e.hash, e.kind)
}

fn point(e: &Entry, from: &str) -> String {
    format!("enemy plando: {} {:016x} ({from} -> {}): {POINT}", e.map(), e.hash, e.kind)
}

pub fn whys(t: &Table, gates: &[Gate], rules: &[Rule], e: &Entry, s: &Spot, generic: bool) -> (Vec<W>, Vec<String>) {
    let (mut ws, mut out): (Vec<W>, Vec<String>) = spot_whys(t, e, s, generic);
    let (map, to, from): (&str, &str, &str) = (&s.map, &e.kind, &s.kind);
    if let Some((g, f)) = waited(gates, map, e.hash) {
        match gate_plan::room_in(g, rules, true) {
            Err(w) => ws.push(w),
            Ok(room) => {
                if let Some(w) = gate_plan::foe_why_in(g, f, true) {
                    ws.push(w);
                } else if !gate_plan::options_in(&room, f, false, false, true).iter().any(|k| k.gyaml == to) {
                    ws.push(W::GateNoOption);
                }
            }
        }
        if !rules.iter().any(|r| r.id == g.id) {
            out.push(logic(e, from, &format!("the door of {} waits on this enemy and no reviewed logic row covers that room, so the item logic is not changed for it", g.id)));
        } else if gate_kills::of(to).is_none() {
            out.push(logic(e, from, &format!("the kill table has no entry for {to}, so the item logic of {} is not changed for it", g.id)));
        }
    }
    (ws, out)
}

pub fn spot_whys(t: &Table, e: &Entry, s: &Spot, generic: bool) -> (Vec<W>, Vec<String>) {
    let (map, to, from): (&str, &str, &str) = (&s.map, &e.kind, &s.kind);
    let mut ws: Vec<W> = Vec::new();
    if let Some(w) = wy::map_as(map, true) {
        ws.push(w);
    }
    if let Err(w) = sf::source(from) {
        ws.push(w);
    }
    if t.kept_room(map, e.hash) {
        ws.push(W::KeptRoom);
    }
    if !generic
        && let Err(w) = sf::target(to)
    {
        ws.push(w);
    }
    if swap::NO_TARGET.contains(&to) {
        ws.push(W::NoTarget);
    }
    if to == from {
        ws.push(W::SameKind);
    }
    if swap::kept_in(map, to, true) {
        ws.push(W::KeptKind);
    }
    if to == swap_any::LIKE_LIKE && swap_any::TUNIC_MAPS.iter().any(|m| map.starts_with(m)) {
        ws.push(W::Tunic);
    }
    let mut out: Vec<String> = Vec::new();
    if e.at.is_some() {
        out.push(point(e, from));
    } else if let Err(w) = t.why(crate::difficulty::tektites::plain(to), s) {
        ws.push(w);
    }
    if swap::ALL_SOURCES.contains(&from) && swap::SOURCE_MAPS.iter().any(|m| map.starts_with(m)) {
        out.push(logic(e, from, "the item logic counts on this Deku Baba for Deku Sticks and Deku Nuts and still does"));
    }
    (ws, out)
}

pub fn merged(base: Vec<Change>, forced: &[Change]) -> Vec<Change> {
    let mut out: Vec<Change> = base.into_iter().filter(|c| !forced.iter().any(|f| f.map == c.map && f.hash == c.hash)).collect();
    out.extend(forced.iter().cloned());
    out
}
