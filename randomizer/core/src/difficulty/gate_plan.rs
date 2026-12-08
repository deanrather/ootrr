use crate::difficulty::gate_data::{self, Foe, Gate, Rule, BOTH, COUNTER, TYPED_MECH};
use crate::difficulty::gate_kills::{self, RoomKind};
use crate::difficulty::{gate_derive, gate_rewire, gate_scan, horde, swap, swap_refs};
use crate::difficulty::enemy_data as ed;
use crate::difficulty::swap_mix::{self as mx, Deal, Mix};
use crate::difficulty::swap_why::Why as W;
use crate::error::Res;
use crate::rng::Rng;
use std::collections::{BTreeMap as Tree, HashMap as Hm};

pub const SALT: &str = "enemy-randomizer-gates";
pub const SHARE: u64 = 80;
pub const SIMPLE: &str = "simple";
pub const WHY_NO_RULE: &str = "kill_room_no_rule";
pub const WHY_NEVER: &str = "kill_room_kind_never";
pub const WHY_NO_KILL: &str = "kill_room_no_can_kill";
pub const WHY_NO_ADULT: &str = "kill_room_no_adult_way";
pub const WHY_SWORD: &str = "kill_room_not_sword_only";
pub const WHY_NARROWER: &str = "kill_room_untraced_narrower_kill";
pub const WHY_AGE: &str = "kill_room_no_way_for_an_age";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub gate: String,
    pub map: String,
    pub room: Option<i32>,
    pub hash: u64,
    pub from: String,
    pub to: String,
}

#[derive(Clone, Copy, Debug)]
pub struct Room<'a> {
    pub gate: &'a Gate,
    pub rule: Option<&'a Rule>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Term {
    pub gate: String,
    pub term: String,
    pub locations: Vec<String>,
    pub exits: Vec<(String, String)>,
}

pub fn kept(id: &str) -> bool {
    gate_kills::KEPT_ROOMS.iter().any(|k| k.0 == id)
}

pub fn room_of<'a>(g: &'a Gate, rules: &'a [Rule]) -> Result<Room<'a>, W> {
    room_in(g, rules, false)
}

pub fn typed_mech(g: &Gate) -> bool {
    g.mech == TYPED_MECH || g.mech == BOTH
}

pub fn mini_gate(g: &Gate) -> bool {
    g.foes.iter().any(|f| f.kind.starts_with(swap::MINIBOSS))
}

pub fn room_in<'a>(g: &'a Gate, rules: &'a [Rule], all: bool) -> Result<Room<'a>, W> {
    if mini_gate(g) {
        return Err(W::BossGate);
    }
    room_at(g, rules, all, false)
}

pub fn room_every<'a>(g: &'a Gate, rules: &'a [Rule], all: bool) -> Result<Room<'a>, W> {
    room_at(g, rules, all, true)
}

fn room_at<'a>(g: &'a Gate, rules: &'a [Rule], all: bool, every: bool) -> Result<Room<'a>, W> {
    if g.boss {
        return Err(W::BossGate);
    }
    if g.mech != COUNTER && g.mech != SIMPLE && !(all && typed_mech(g)) {
        return Err(W::GateMech);
    }
    if kept(&g.id) {
        return Err(W::KeptRoom);
    }
    if !safe_at(g, all, every) {
        return Err(W::GateNode);
    }
    match rules.iter().find(|r| r.id == g.id) {
        Some(r) if g.mech == COUNTER || all => if r.swap { Ok(Room { gate: g, rule: Some(r) }) } else { Err(W::RuleBars) },
        _ => Ok(Room { gate: g, rule: None }),
    }
}

pub fn open<'a>(gates: &'a [Gate], rules: &'a [Rule]) -> Vec<Room<'a>> {
    open_in(gates, rules, false)
}

pub fn open_in<'a>(gates: &'a [Gate], rules: &'a [Rule], all: bool) -> Vec<Room<'a>> {
    gates.iter().filter_map(|g| room_in(g, rules, all).ok()).collect()
}

pub fn open_at<'a>(gates: &'a [Gate], rules: &'a [Rule], all: bool, every: bool) -> Vec<Room<'a>> {
    gates.iter().filter_map(|g| if every { room_every(g, rules, all) } else { room_in(g, rules, all) }.ok()).collect()
}

pub fn mapped<'a>(gates: &'a [Gate], rules: &'a [Rule]) -> Vec<(&'a Gate, &'a Rule)> {
    open(gates, rules).into_iter().filter_map(|r| r.rule.map(|x| (r.gate, x))).collect()
}

pub fn leavable(g: &Gate, r: &Rule) -> bool {
    !g.locking || !r.entries.is_empty()
}

pub fn waits_on(g: &Gate, f: &Foe) -> bool {
    if g.mech == COUNTER { f.counted } else { f.node != gate_scan::NO_NODE }
}

pub fn fit(g: &Gate, f: &Foe) -> bool {
    fit_in(g, f, false)
}

pub fn fit_in(g: &Gate, f: &Foe, all: bool) -> bool {
    f.node == gate_kills::SAFE_NODE || gate_rewire::covers(&g.id, &f.node, all) || (all && f.node.starts_with(gate_scan::TYPED) && f.safe)
}

pub fn gives(f: &Foe, to: &str) -> bool {
    f.safe || ed::data().ok().and_then(|d| d.kind(to)).and_then(|k| k.outputs.as_ref()).is_some_and(|o| f.reads.iter().all(|r| o.contains(r)))
}

pub fn node_fits(f: &Foe) -> bool {
    f.node != gate_scan::NO_NODE && (f.safe || ed::data().ok().is_some_and(|d| d.placeable().iter().any(|k| gives(f, &k.id))))
}

pub fn fit_at(g: &Gate, f: &Foe, all: bool, every: bool) -> bool {
    fit_in(g, f, all) || (every && node_fits(f))
}

pub fn takes(g: &Gate, f: &Foe, all: bool, every: bool, to: &str) -> bool {
    fit_in(g, f, all) || (every && f.node != gate_scan::NO_NODE && gives(f, to))
}

pub fn safe(g: &Gate) -> bool {
    safe_in(g, false)
}

pub fn safe_in(g: &Gate, all: bool) -> bool {
    safe_at(g, all, false)
}

pub fn safe_at(g: &Gate, all: bool, every: bool) -> bool {
    g.foes.iter().filter(|f| waits_on(g, f)).all(|f| fit_at(g, f, all, every))
}

pub fn foe_why(g: &Gate, f: &Foe) -> Option<W> {
    foe_why_in(g, f, false)
}

pub fn foe_why_in(g: &Gate, f: &Foe, all: bool) -> Option<W> {
    foe_why_at(g, f, all, false)
}

pub fn foe_why_every(g: &Gate, f: &Foe) -> Option<W> {
    foe_why_at(g, f, true, true)
}

pub fn foe_why_at(g: &Gate, f: &Foe, all: bool, every: bool) -> Option<W> {
    let mini: bool = every && f.kind.starts_with(swap::MINIBOSS);
    let kept: bool = if every { swap::kept_every(&g.map, &f.kind, f.hash) } else { swap::kept_in(&g.map, &f.kind, all) };
    if swap::keep(f.hash).is_some() {
        Some(W::Keep)
    } else if !waits_on(g, f) {
        Some(W::NotWaited)
    } else if !ed::data().ok().is_some_and(|d| d.guards_can_be_swapped(&g.id)) {
        Some(W::GateGuards)
    } else if !fit_at(g, f, all, every) {
        Some(W::GateNode)
    } else if (kept && !mini) || gate_kills::NEVER_FROM.iter().any(|n| f.kind.starts_with(n)) {
        Some(W::NeverFrom)
    } else {
        swap_refs::name_why(&f.name)
    }
}

pub fn changeable(g: &Gate, f: &Foe) -> bool {
    changeable_in(g, f, false)
}

pub fn changeable_in(g: &Gate, f: &Foe, all: bool) -> bool {
    foe_why_in(g, f, all).is_none()
}

pub fn changeable_at(g: &Gate, f: &Foe, all: bool, every: bool) -> bool {
    foe_why_at(g, f, all, every).is_none()
}

pub fn options(room: &Room, f: &Foe, grown: bool, busy: bool) -> Vec<&'static RoomKind> {
    options_in(room, f, grown, busy, false)
}

pub fn options_in(room: &Room, f: &Foe, grown: bool, busy: bool, all: bool) -> Vec<&'static RoomKind> {
    let g: &Gate = room.gate;
    let free: bool = room.rule.is_some_and(|r| leavable(g, r) && !gate_derive::blank(r));
    let young: bool = room.rule.is_none_or(gate_derive::blank) && swap::child(&g.map);
    let old: Option<&RoomKind> = gate_kills::of(&f.kind);
    let small: bool = !horde::big(&f.kind);
    let timed: bool = timed_gate(g);
    f.kinds(all)
        .iter()
        .filter_map(|o| gate_kills::of(o))
        .filter(|k| k.place && (all || !gate_kills::ALL_ONLY.contains(&k.gyaml)) && !gate_kills::needs_items(k) &&!gate_kills::banned(&g.id, k.gyaml) && !(young && gate_kills::mini(k.gyaml)) && (free || old.is_some_and(|o| gate_kills::covers(o.gyaml, k.gyaml))) && !(grown && small && horde::big(k.gyaml)) && !(busy && knight(k.gyaml)) && !(timed && !gate_kills::blade(k.gyaml)) && fits_spot(f.hash, k.gyaml))
        .collect()
}

pub fn fits_spot(h: u64, g: &str) -> bool {
    let Ok(d) = ed::data() else {
        return false;
    };
    let at: Vec<&ed::Placement> = d.at_hash(h);
    at.is_empty() || d.kind(g).is_some_and(|k| at.iter().all(|p| ed::fits(k, p)))
}

pub fn verdict(g: &Gate, f: &Foe, rules: &[Rule]) -> Result<Vec<&'static str>, W> {
    verdict_in(g, f, rules, false)
}

pub fn verdict_in(g: &Gate, f: &Foe, rules: &[Rule], all: bool) -> Result<Vec<&'static str>, W> {
    let room: Room = room_in(g, rules, all)?;
    if let Some(w) = foe_why_in(g, f, all) {
        return Err(w);
    }
    let o: Vec<&'static str> = options_in(&room, f, false, false, all).into_iter().map(|k| k.gyaml).collect();
    if o.is_empty() { Err(W::GateNoOption) } else { Ok(o) }
}

pub fn helper_of(g: &str) -> Option<String> {
    ed::data().ok()?.kind(g)?.can_kill.clone()
}

pub fn term_of(kinds: &[&str]) -> Option<String> {
    let mut hs: Vec<String> = Vec::new();
    for g in kinds {
        hs.push(helper_of(g)?);
    }
    hs.sort();
    hs.dedup();
    if hs.is_empty() { None } else { Some(hs.join(" and ")) }
}

pub fn termed(room: &Room) -> bool {
    room.rule.is_some_and(|r| !gate_derive::blank(r) && leavable(room.gate, r))
}

pub fn timed_gate(g: &Gate) -> bool {
    swap::TIMED.iter().any(|t| t.0 == g.map && t.1.is_none_or(|r| g.room.is_some_and(|x| r.contains(&x))))
}

pub fn wide_why(room: &Room, from: &str, g: &str) -> Option<&'static str> {
    let gate: &Gate = room.gate;
    let Some(rule) = room.rule else {
        return Some(WHY_NO_RULE);
    };
    if gate_kills::wide_never(g) || gate_kills::banned(&gate.id, g) {
        return Some(WHY_NEVER);
    }
    if helper_of(g).is_none() {
        return Some(WHY_NO_KILL);
    }
    let young: bool = swap::child(&gate.map);
    let slow: bool = (young || timed_gate(gate)) && swap::TIMED_NOT.contains(&g);
    if termed(room) {
        return if slow {
            Some(WHY_SWORD)
        } else if gate_kills::every_age_kills(&gate.map, g) {
            None
        } else {
            Some(WHY_AGE)
        };
    }
    if !gate_kills::sword(g) {
        return Some(if young { WHY_SWORD } else { WHY_NO_ADULT });
    }
    if slow {
        return Some(WHY_SWORD);
    }
    if gate_derive::blank(rule) && !gate_kills::covers(from, g) {
        return Some(WHY_NARROWER);
    }
    None
}

pub fn wide_options<'a>(room: &Room, f: &'a Foe, grown: bool) -> Vec<&'a str> {
    let small: bool = !horde::big(&f.kind);
    f.wide.iter().map(|s| s.as_str()).filter(|g| wide_why(room, &f.kind, g).is_none() && !(grown && small && horde::big(g))).collect()
}

fn cap_of(g: &str) -> Option<u32> {
    gate_kills::room_cap(g).or_else(|| ed::data().ok()?.kind(g)?.max_per_room)
}

fn knight(g: &str) -> bool {
    g.starts_with(horde::KNIGHT_PREFIX)
}

pub fn plan_of(gates: &[Gate], rules: &[Rule], seed: &str, share: u64) -> Vec<Change> {
    plan_in(gates, rules, seed, share, false)
}

pub fn plan_in(gates: &[Gate], rules: &[Rule], seed: &str, share: u64, all: bool) -> Vec<Change> {
    plan_dealt(gates, rules, seed, share, all, false, &mut Deal::plain())
}

pub fn plan_wide(gates: &[Gate], rules: &[Rule], seed: &str, share: u64) -> Vec<Change> {
    plan_dealt(gates, rules, seed, share, true, true, &mut Deal::plain())
}

fn deal_maps(rooms: &[Room], seed: &str, all: bool, wide: bool, deal: &mut Deal) {
    let mut by: Tree<&str, Vec<&Room>> = Tree::new();
    for r in rooms {
        by.entry(if wide { r.gate.map.as_str() } else { r.gate.id.as_str() }).or_default().push(r);
    }
    let mut dealt: Hm<u64, String> = Hm::new();
    for (map, rs) in by {
        let mut spots: Vec<mx::Spot> = Vec::new();
        for room in rs {
            let g: &Gate = room.gate;
            for f in g.foes.iter().filter(|f| changeable_at(g, f, all, wide)) {
                let mut c: Vec<&str> = options_in(room, f, false, false, all).into_iter().map(|k| k.gyaml).collect();
                if wide {
                    c.extend(wide_options(room, f, false));
                }
                c.retain(|k| deal.bagged(k) && takes(g, f, all, wide, k));
                spots.push(mx::Spot { hash: f.hash, from: &f.kind, cands: c });
            }
        }
        deal.shuffle(&spots, &mut Rng::from_text(&format!("{seed}|{SALT}|{map}|shuffle")));
        dealt.extend(deal.dealt.drain());
    }
    deal.dealt = dealt;
}

#[allow(clippy::too_many_arguments)]
pub fn plan_dealt(gates: &[Gate], rules: &[Rule], seed: &str, share: u64, all: bool, wide: bool, deal: &mut Deal) -> Vec<Change> {
    let mut out: Vec<Change> = Vec::new();
    let mut knights: Vec<String> = Vec::new();
    let rooms: Vec<Room> = open_at(gates, rules, all, wide);
    if deal.mix == Mix::Shuffle {
        deal_maps(&rooms, seed, all, wide, deal);
    }
    for room in rooms {
        let g: &Gate = room.gate;
        let mut grown: bool = false;
        for f in g.foes.iter().filter(|f| changeable_at(g, f, all, wide)) {
            let mut rng: Rng = Rng::from_text(&format!("{seed}|{SALT}|{}|{:x}", g.map, f.hash));
            if deal.mix != Mix::Shuffle && rng.below(100) >= share {
                continue;
            }
            let small: bool = !horde::big(&f.kind);
            let busy: bool = knights.contains(&g.map);
            let mut names: Vec<&str> = options_in(&room, f, grown, busy, all).into_iter().map(|k| k.gyaml).collect();
            if wide {
                names.extend(wide_options(&room, f, grown));
            }
            names.retain(|k| (if wide { cap_of(k) } else { gate_kills::room_cap(k) }).is_none_or(|c| (g.foes.iter().filter(|x| x.kind == *k).count() + out.iter().filter(|x| x.gate == g.id && x.to == *k).count()) < c as usize));
            names.retain(|k| deal.bagged(k) && takes(g, f, all, wide, k));
            if names.is_empty() {
                continue;
            }
            let Some(i) = deal.pick(&names, f.hash, &mut rng) else {
                continue;
            };
            let to: &str = names[i];
            grown |= small && horde::big(to);
            if knight(to) {
                knights.push(g.map.clone());
            }
            out.push(Change { gate: g.id.clone(), map: g.map.clone(), room: g.room, hash: f.hash, from: f.kind.clone(), to: to.to_string() });
        }
    }
    out
}

pub fn plan(seed: &str) -> Res<Vec<Change>> {
    plan_for(seed, swap::Mode::Logic)
}

pub fn share(m: swap::Mode) -> u64 {
    if m == swap::Mode::All { swap::ALL_SHARE } else { SHARE }
}

pub fn plan_for(seed: &str, m: swap::Mode) -> Res<Vec<Change>> {
    plan_with(seed, m, Mix::PureRandom)
}

pub fn plan_with(seed: &str, m: swap::Mode, draw: Mix) -> Res<Vec<Change>> {
    plan_every(seed, m, draw, false)
}

pub fn plan_every(seed: &str, m: swap::Mode, draw: Mix, every: bool) -> Res<Vec<Change>> {
    let all: bool = m == swap::Mode::All;
    Ok(plan_dealt(&gate_data::catalog()?, &gate_derive::rules_for(all && every)?, seed, share(m), all, all && every, &mut Deal::new(draw)?))
}

pub fn terms_at(changes: &[Change], all: bool, every: bool) -> Res<Vec<Term>> {
    Ok(terms_of(&live(&gate_data::catalog()?, &gate_derive::rules_for(all && every)?, all), changes))
}

pub fn summary_at(changes: &[Change], all: bool, every: bool) -> String {
    let rules: Vec<Rule> = live(&gate_data::catalog().unwrap_or_default(), &gate_derive::rules_for(all && every).unwrap_or_default(), all);
    summary_of(&rules, changes)
}

pub fn terms_of(rules: &[Rule], changes: &[Change]) -> Vec<Term> {
    let mut out: Vec<Term> = Vec::new();
    for r in rules {
        let kinds: Vec<&str> = changes.iter().filter(|c| c.gate == r.id).map(|c| c.to.as_str()).collect();
        let Some(term) = term_of(&kinds) else {
            continue;
        };
        let mut exits: Vec<(String, String)> = r.exits.clone();
        exits.extend(r.entries.iter().cloned());
        out.push(Term { gate: r.id.clone(), term, locations: r.locations.clone(), exits });
    }
    out
}

pub fn live(gates: &[Gate], rules: &[Rule], all: bool) -> Vec<Rule> {
    rules.iter().filter(|r| all || gates.iter().find(|g| g.id == r.id).is_none_or(|g| g.mech == COUNTER)).cloned().collect()
}

pub fn terms(changes: &[Change]) -> Res<Vec<Term>> {
    terms_in(changes, false)
}

pub fn terms_in(changes: &[Change], all: bool) -> Res<Vec<Term>> {
    Ok(terms_of(&live(&gate_data::catalog()?, &gate_data::rules()?, all), changes))
}

fn plain(g: &str) -> &str {
    g.strip_prefix("Enemy_").unwrap_or(g)
}

pub fn summary(changes: &[Change]) -> String {
    summary_in(changes, false)
}

pub fn summary_in(changes: &[Change], all: bool) -> String {
    let rules: Vec<Rule> = live(&gate_data::catalog().unwrap_or_default(), &gate_data::rules().unwrap_or_default(), all);
    summary_of(&rules, changes)
}

pub fn summary_of(rules: &[Rule], changes: &[Change]) -> String {
    let mut gates: Vec<&str> = changes.iter().map(|c| c.gate.as_str()).collect();
    gates.dedup();
    let rows: Vec<String> = gates
        .iter()
        .map(|g| {
            let list: Vec<String> = changes.iter().filter(|c| c.gate == *g).map(|c| format!("{} -> {}", plain(&c.from), plain(&c.to))).collect();
            let kinds: Vec<&str> = changes.iter().filter(|c| c.gate == *g).map(|c| c.to.as_str()).collect();
            if rules.iter().any(|r| r.id == *g && r.swap) {
                format!("{g}: {} (the logic asks for {})", list.join(", "), term_of(&kinds).unwrap_or_default())
            } else {
                format!("{g}: {} (no logic change: whatever beats the old kinds beats these)", list.join(", "))
            }
        })
        .collect();
    format!("Enemy randomizer changed {} enemies in {} rooms that open when their enemies are beaten: {}.", changes.len(), gates.len(), rows.join("; "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn foe(h: u64, kind: &str, counted: bool, options: &[&str]) -> Foe {
        Foe { hash: h, kind: kind.to_string(), counted, node: "ActorLogicSimpleActor".to_string(), name: String::new(), options: options.iter().map(|s| s.to_string()).collect(), all: options.iter().map(|s| s.to_string()).collect(), reads: Vec::new(), safe: false, wide: Vec::new() }
    }

    fn real(id: &str) -> String {
        match id {
            "a" | "g" | "n" | "m" | "w" | "open" => "DeathMountainCrater_Adult/HidingHole_Level_Hole_25_Prefab_784f",
            "b" => "ForestTemple/ForestTemple_Level_Room_06_Prefab_61dc",
            "c" => "ForestTemple/ForestTemple_Level_Room_21_Prefab_eac1",
            "d" | "s" => "InsideGanonCastle/InsideGanonCastle_Level_Room_02_Prefab_f5b3",
            "e" | "o" => "InsideJabuJabuBelly/InsideJabuJabuBelly_Level_Room_09_Prefab_32ab",
            "SpiritTemple/x" => "SpiritTemple/SpiritTemple_Level_Room_02_Prefab_7258",
            _ => id,
        }
        .to_string()
    }

    fn gate(id: &str, mech: &str, locking: bool, foes: Vec<Foe>) -> Gate {
        Gate { id: real(id), map: "Map".to_string(), room: Some(1), mech: mech.to_string(), boss: false, locking, drives: vec!["Obj_SwitchShutter".to_string()], chests: Vec::new(), foes }
    }

    fn rule(id: &str, swap: bool, entries: &[(&str, &str)]) -> Rule {
        Rule { id: real(id), swap, locations: vec!["A Chest".to_string()], exits: vec![("A".to_string(), "B".to_string())], entries: entries.iter().map(|e| (e.0.to_string(), e.1.to_string())).collect(), evidence: "test".to_string() }
    }

    const ALL: &[&str] = &["Enemy_Wolfos", "Enemy_ReDead", "Enemy_Tektite_Red", "Enemy_Bubble_Green", "Enemy_TorchSlug"];

    #[test]
    fn only_counted_enemies_of_reviewed_counter_gates_change_and_the_count_stays() {
        let foes = || -> Vec<Foe> { (0..10).map(|i| foe(100 + i, "Enemy_Stalfos", i != 9, ALL)).collect() };
        let gates: Vec<Gate> = vec![gate("a", COUNTER, false, foes()), gate("b", "counter+typed", false, foes()), gate("c", "typed", false, foes()), gate("d", COUNTER, false, foes()), Gate { boss: true, ..gate("e", COUNTER, false, foes()) }];
        let rules: Vec<Rule> = vec![rule("a", true, &[]), rule("b", true, &[]), rule("c", true, &[]), rule("d", false, &[]), rule("e", true, &[])];
        let got: Vec<Change> = plan_of(&gates, &rules, "seed", 100);
        assert_eq!(got.len(), 9);
        assert!(got.iter().all(|c| c.gate == real("a") && c.hash != 109 && c.from == "Enemy_Stalfos" && ALL.contains(&c.to.as_str())));
        assert_eq!(got, plan_of(&gates, &rules, "seed", 100));
        assert_ne!(got, plan_of(&gates, &rules, "other", 100));
        assert!(plan_of(&gates, &rules, "seed", 0).is_empty());
        let part: usize = (0..40).map(|i| plan_of(&gates, &rules, &format!("s{i}"), SHARE).len()).sum();
        assert!((250..330).contains(&part), "{part}");
        let small: Vec<Gate> = vec![gate("a", COUNTER, false, (0..10).map(|i| foe(100 + i, "Enemy_TorchSlug", true, ALL)).collect())];
        for s in ["a", "b", "c", "d"] {
            let p: Vec<Change> = plan_of(&small, &rules, s, 100);
            assert!(p.iter().filter(|c| horde::big(&c.to)).count() <= 1, "{p:?}");
        }
    }

    #[test]
    fn a_room_whose_counted_enemies_sit_on_another_node_class_changes_only_with_a_rewire_row() {
        let mut odd: Vec<Foe> = (0..4).map(|i| foe(200 + i, "Enemy_Stalfos", true, ALL)).collect();
        odd[1].node = "ActorLogicSimpleEnemy".to_string();
        let gates: Vec<Gate> = vec![gate("a", COUNTER, false, odd), gate("b", COUNTER, false, (0..4).map(|i| foe(300 + i, "Enemy_Stalfos", true, ALL)).collect())];
        let rules: Vec<Rule> = vec![rule("a", true, &[]), rule("b", true, &[])];
        assert_eq!(open(&gates, &rules).iter().map(|r| r.gate.id.as_str()).collect::<Vec<&str>>(), vec![real("b").as_str()]);
        let real: Vec<Gate> = gate_data::catalog().unwrap();
        let rs: Vec<Rule> = gate_data::rules().unwrap();
        for r in open(&real, &rs) {
            let g: &Gate = r.gate;
            assert!(g.foes.iter().filter(|f| waits_on(g, f)).all(|f| f.node == gate_kills::SAFE_NODE || gate_rewire::covers(&g.id, &f.node, false)), "{}", g.id);
        }
        let g22: &Gate = real.iter().find(|g| g.id == "InsideGanonCastle/InsideGanonCastle_Level_Room_22_Prefab_f5f8").unwrap();
        assert!(g22.foes.iter().any(|f| f.counted && f.node != gate_kills::SAFE_NODE), "room 22 is the case seen in the game");
        assert!(open(&real, &rs).iter().any(|r| r.gate.id == g22.id), "room 22 opens through its rewire row");
        let bare: Vec<Gate> = vec![Gate { id: rules[1].id.clone(), ..g22.clone() }];
        assert!(open(&bare, &[rule("b", true, &[])]).is_empty(), "the same room without a rewire row stays shut");
    }

    #[test]
    fn a_room_that_locks_and_cannot_be_gated_only_takes_kinds_no_harder_than_its_own() {
        let stingers = |locking: bool| -> Vec<Gate> { vec![gate("a", COUNTER, locking, (0..12).map(|i| foe(200 + i, "Enemy_Stinger", true, ALL)).collect())] };
        for s in ["a", "b", "c", "d", "e"] {
            let shut: Vec<Change> = plan_of(&stingers(true), &[rule("a", true, &[])], s, 100);
            assert!(!shut.is_empty() && shut.iter().all(|c| gate_kills::of(&c.to).is_some() && gate_kills::covers("Enemy_Stinger", &c.to)), "{shut:?}");
            let gated: Vec<Change> = plan_of(&stingers(true), &[rule("a", true, &[("A", "B")])], s, 100);
            let open: Vec<Change> = plan_of(&stingers(false), &[rule("a", true, &[])], s, 100);
            assert_eq!(gated.len(), 12);
            assert_eq!(open.len(), 12);
        }
        let kinds: std::collections::BTreeSet<String> = (0..8).flat_map(|i| plan_of(&stingers(false), &[rule("a", true, &[])], &format!("k{i}"), 100)).map(|c| c.to).collect();
        assert!(kinds.len() >= 3, "{kinds:?}");
        let unknown: Vec<Gate> = vec![gate("a", COUNTER, true, vec![foe(1, "Enemy_Anubis", true, ALL)])];
        assert!(plan_of(&unknown, &[rule("a", true, &[])], "s", 100).is_empty());
    }

    #[test]
    fn terms_name_each_new_kind_once_and_cover_locations_exits_and_entries() {
        let rules: Vec<Rule> = vec![rule("a", true, &[("In", "Room")]), rule("b", true, &[])];
        let ch = |g: &str, to: &str| -> Change { Change { gate: real(g), map: "Map".to_string(), room: Some(1), hash: 1, from: "Enemy_Stalfos".to_string(), to: to.to_string() } };
        let t: Vec<Term> = terms_of(&rules, &[ch("a", "Enemy_Wolfos"), ch("a", "Enemy_ReDead"), ch("a", "Enemy_Wolfos")]);
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].term, "can_kill_redead and can_kill_wolfos");
        assert_eq!(t[0].locations, vec!["A Chest".to_string()]);
        assert_eq!(t[0].exits, vec![("A".to_string(), "B".to_string()), ("In".to_string(), "Room".to_string())]);
        let s: String = summary_of(&rules, &[ch("a", "Enemy_Wolfos"), ch("a", "Enemy_ReDead")]);
        assert!(s.contains("2 enemies in 1 rooms") && s.contains("Stalfos -> Wolfos") && s.contains("can_kill_redead and can_kill_wolfos"), "{s}");
    }

    #[test]
    fn an_unmapped_room_only_takes_kinds_that_beat_as_easily_as_its_own_and_simple_rooms_change_their_node_enemies() {
        let wolfos: Vec<Foe> = (0..12).map(|i| foe(300 + i, "Enemy_Wolfos", true, &["Enemy_ReDead", "Enemy_Keese", "Enemy_Stalfos", "Enemy_Beamos"])).collect();
        assert!(gate_kills::covers("Enemy_Wolfos", "Enemy_Tektite_Red"), "a red Tektite dies by every weapon a Wolfos does, so it is left out of the shut list");
        let stalfos: Vec<Foe> = (0..12).map(|i| foe(400 + i, "Enemy_Stalfos", false, &["Enemy_ReDead", "Enemy_Beamos", "Enemy_Dinolfos"])).collect();
        let off: Vec<Foe> = (0..4).map(|i| Foe { node: gate_scan::NO_NODE.to_string(), ..foe(500 + i, "Enemy_Stalfos", false, ALL) }).collect();
        let gates: Vec<Gate> = vec![gate("w", COUNTER, false, wolfos), gate("s", SIMPLE, true, [stalfos, off].concat())];
        let mut kinds: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for i in 0..20 {
            let p: Vec<Change> = plan_of(&gates, &[], &format!("u{i}"), 100);
            assert!(p.iter().all(|c| c.gate == real("s") && c.hash < 500 && c.to != "Enemy_Beamos"), "{p:?}");
            assert!(terms_of(&[], &p).is_empty());
            kinds.extend(p.into_iter().map(|c| c.to));
        }
        assert_eq!(kinds, ["Enemy_Dinolfos", "Enemy_ReDead"].iter().map(|s| s.to_string()).collect());
        let s: String = summary_of(&[], &plan_of(&gates, &[], "u0", 100));
        assert!(s.contains("no logic change"), "{s}");
        assert!(open(&gates, &[rule("s", false, &[])]).iter().any(|r| r.gate.id == real("s")), "a row on a non-counter room is ignored by the old modes");
        assert!(open_in(&gates, &[rule("s", false, &[])], true).iter().all(|r| r.gate.id == real("w")), "in All kinds a row that says no keeps the room");
        let mut odd: Vec<Foe> = (0..3).map(|i| foe(800 + i, "Enemy_Stalfos", false, ALL)).collect();
        odd[2].node = "ActorLogicSimpleEnemy".to_string();
        assert!(open(&[gate("o", SIMPLE, false, odd)], &[]).is_empty(), "one enemy on another node class closes the room");
    }

    #[test]
    fn kinds_that_need_items_never_go_into_a_kill_room_and_spirit_temple_rooms_take_no_stalfos() {
        let foes = || -> Vec<Foe> { (0..12).map(|i| foe(600 + i, "Enemy_Wolfos", true, &["Enemy_Beamos", "Enemy_Stalfos", "Enemy_ReDead"])).collect() };
        let rules: Vec<Rule> = vec![rule("open", true, &[]), rule("SpiritTemple/x", true, &[])];
        let gates: Vec<Gate> = vec![Gate { drives: vec!["EventRequestActor".to_string()], ..gate("open", COUNTER, false, foes()) }, gate("SpiritTemple/x", COUNTER, false, foes())];
        let mut kinds: std::collections::BTreeMap<(String, String), usize> = std::collections::BTreeMap::new();
        for i in 0..20 {
            for c in plan_of(&gates, &rules, &format!("i{i}"), 100) {
                *kinds.entry((c.gate.clone(), c.to.clone())).or_insert(0) += 1;
            }
        }
        assert!(!kinds.keys().any(|k| k.1 == "Enemy_Beamos"), "{kinds:?}");
        assert!(kinds.contains_key(&(real("open"), "Enemy_Stalfos".to_string())), "{kinds:?}");
        assert!(!kinds.contains_key(&(real("SpiritTemple/x"), "Enemy_Stalfos".to_string())), "{kinds:?}");
        assert!(kinds.contains_key(&(real("SpiritTemple/x"), "Enemy_ReDead".to_string())), "{kinds:?}");
        let t: Vec<Term> = terms_of(&rules, &[Change { gate: real("open"), map: "Map".to_string(), room: Some(1), hash: 600, from: "Enemy_Wolfos".to_string(), to: "Enemy_Beamos".to_string() }]);
        assert_eq!(t[0].term, "can_kill_beamos");
    }

    const TYPED_ROOMS: &[&str] = &["Prefab_95d1", "Prefab_3238", "Prefab_3462", "Prefab_6cf3", "Prefab_2671", "Prefab_ff08", "Prefab_dd4b", "Prefab_0136", "RoyalFamilyTomb_Common_eea8", "Prefab_c5fb"];

    #[test]
    fn typed_kill_rooms_open_in_all_kinds_only_when_every_waited_node_is_safe_and_the_old_modes_never_see_them() {
        let gates: Vec<Gate> = gate_data::catalog().unwrap();
        let rules: Vec<Rule> = gate_data::rules().unwrap();
        let ids = |all: bool| -> Vec<&str> { open_in(&gates, &rules, all).iter().map(|r| r.gate.id.as_str()).collect() };
        let (old, all): (Vec<&str>, Vec<&str>) = (ids(false), ids(true));
        assert_eq!(old, open(&gates, &rules).iter().map(|r| r.gate.id.as_str()).collect::<Vec<&str>>());
        assert!(old.iter().all(|i| gates.iter().find(|g| g.id == *i).is_some_and(|g| g.mech == COUNTER || g.mech == SIMPLE)));
        assert!(old.iter().all(|i| all.contains(i)));
        let mut lines: Vec<String> = Vec::new();
        for t in TYPED_ROOMS {
            for g in gates.iter().filter(|g| g.id.ends_with(t)) {
                assert!(typed_mech(g), "{}", g.id);
                assert_eq!(room_in(g, &rules, false).err(), Some(W::GateMech), "{}", g.id);
                assert!(all.contains(&g.id.as_str()), "{} stays shut in All kinds: {:?}", g.id, room_in(g, &rules, true).err());
                assert!(!old.contains(&g.id.as_str()));
                for f in &g.foes {
                    lines.push(format!("{} {:x} {} {:?}", g.id, f.hash, f.kind, verdict_in(g, f, &rules, true)));
                }
            }
        }
        println!("{}", lines.join("\n"));
        for g in gates.iter().filter(|g| g.id.ends_with("Prefab_2926")) {
            assert_eq!(room_in(g, &rules, true).err(), Some(W::GateNode), "{}: the grotto module feeds IsDeadNotDelay to flag setters", g.id);
        }
        for g in gates.iter().filter(|g| g.mech == "other" || g.boss) {
            assert!(room_in(g, &rules, true).is_err(), "{}", g.id);
        }
        for s in 0..20 {
            let seed: String = format!("typed{s}");
            let before: Vec<Change> = plan_in(&gates, &rules, &seed, SHARE, false);
            assert_eq!(before, plan_of(&gates, &rules, &seed, SHARE));
            assert!(before.iter().all(|c| old.contains(&c.gate.as_str())), "{seed}");
            let after: Vec<Change> = plan_in(&gates, &rules, &seed, 100, true);
            for c in &after {
                let g: &Gate = gates.iter().find(|g| g.id == c.gate).unwrap();
                let f: &Foe = g.foes.iter().find(|f| f.hash == c.hash).unwrap();
                assert!(gate_kills::of(&c.to).is_some(), "{c:?}");
                let ruled: bool = rules.iter().any(|r| r.id == g.id && r.swap);
                assert!(!typed_mech(g) || (f.safe || f.node == gate_kills::SAFE_NODE) && (ruled || gate_kills::covers(&c.from, &c.to)), "{c:?}");
            }
        }
    }

    #[test]
    fn the_royal_family_tomb_child_row_takes_no_mini_kind_because_the_scan_lists_no_kind_at_its_keese_spots() {
        let gates: Vec<Gate> = gate_data::catalog().unwrap();
        let rules: Vec<Rule> = gate_data::rules().unwrap();
        let g: &Gate = gates.iter().find(|g| g.id.ends_with("RoyalFamilyTomb_Common_eea8") && swap::child(&g.map)).unwrap();
        let room: Room = room_in(g, &rules, true).unwrap();
        assert!(room.rule.is_some());
        assert!(g.foes.iter().all(|f| f.kind == "Enemy_Keese" && f.all.is_empty()), "{:?}", g.foes.iter().map(|f| &f.all).collect::<Vec<_>>());
        assert!(g.foes.iter().all(|f| options_in(&room, f, false, false, true).is_empty()));
        let mut open: Gate = g.clone();
        for f in open.foes.iter_mut() {
            f.all = vec!["Enemy_Stalfos".to_string(), "Enemy_Dinolfos".to_string(), "Enemy_IronKnuckle_Silver".to_string()];
        }
        let ruled: Room = Room { gate: &open, rule: room.rule };
        let bare: Room = Room { gate: &open, rule: None };
        let n: usize = open.foes.iter().map(|f| options_in(&ruled, f, false, false, true).iter().filter(|k| gate_kills::mini(k.gyaml)).count()).sum();
        let m: usize = open.foes.iter().map(|f| options_in(&bare, f, false, false, true).len()).sum();
        assert_eq!(n, 3 * open.foes.len(), "a ruled child room takes every mini kind the scan lists");
        assert_eq!(m, 0, "an unruled child room takes none");
    }

    fn typed_foe(h: u64, kind: &str, safe: bool, options: &[&str]) -> Foe {
        Foe { node: format!("{}Wolfos", gate_scan::TYPED), safe, ..foe(h, kind, false, options) }
    }

    fn mech_gate(mech: &str, safe: bool, pool: &[&str]) -> Gate {
        let foes: Vec<Foe> = (0..12).map(|i| if mech == SIMPLE { foe(900 + i, "Enemy_ReDead", false, pool) } else { typed_foe(900 + i, "Enemy_ReDead", safe, pool) }).collect();
        gate("g", mech, false, foes)
    }

    fn items_free_pool() -> Vec<&'static str> {
        gate_kills::pool().into_iter().filter(|k| gate_kills::of(k).is_some_and(|x| !gate_kills::needs_items(x))).collect()
    }

    #[test]
    fn a_ruled_typed_counter_typed_or_simple_room_takes_a_kind_that_does_not_cover_the_old_one_in_all_kinds_and_never_in_the_old_modes() {
        let pool: Vec<&str> = items_free_pool();
        let old: &str = "Enemy_ReDead";
        assert!(pool.iter().any(|k| !gate_kills::covers(old, k)), "the pool has a kind the cover refuses");
        for mech in [TYPED_MECH, BOTH, SIMPLE] {
            let g: Gate = mech_gate(mech, true, &pool);
            let (ruled, bare): (Vec<Rule>, Vec<Rule>) = (vec![rule("g", true, &[])], Vec::new());
            let (mut loose, mut tight, mut kept): (usize, usize, usize) = (0, 0, 0);
            for s in 0..20 {
                let seed: String = format!("ruled{s}");
                for c in plan_in(std::slice::from_ref(&g), &ruled, &seed, 100, true) {
                    loose += usize::from(!gate_kills::covers(old, &c.to));
                    assert!(c.from == "Enemy_ReDead", "{mech}: {c:?}");
                }
                for c in plan_in(std::slice::from_ref(&g), &bare, &seed, 100, true) {
                    tight += usize::from(!gate_kills::covers(old, &c.to));
                }
                let old: Vec<Change> = plan_in(std::slice::from_ref(&g), &ruled, &seed, 100, false);
                assert_eq!(old, plan_in(std::slice::from_ref(&g), &bare, &seed, 100, false), "{mech}: the old modes plan the same with and without the row");
                assert!(live(std::slice::from_ref(&g), &ruled, false).is_empty() && terms_of(&live(std::slice::from_ref(&g), &ruled, false), &old).is_empty(), "{mech}: no term in the old modes");
                assert_eq!(live(std::slice::from_ref(&g), &ruled, true).len(), 1);
                kept += old.len();
                assert_eq!(plan_in(std::slice::from_ref(&g), &ruled, &seed, SHARE, false), plan_of(std::slice::from_ref(&g), &ruled, &seed, SHARE), "{mech}");
            }
            assert!(loose > 0, "{mech}: a ruled room never took a non-covering kind");
            assert_eq!(tight, 0, "{mech}: a room without a row took a non-covering kind");
            assert_eq!(kept > 0, mech == SIMPLE, "{mech}: only a simple room changes in the old modes");
            if mech == SIMPLE {
                assert!(room_in(&g, &ruled, false).is_ok_and(|r| r.rule.is_none()));
                assert!(room_in(&g, &[rule("g", false, &[])], false).is_ok_and(|r| r.rule.is_none()), "{mech}: a no row is ignored by the old modes");
            } else {
                assert_eq!(room_in(&g, &ruled, false).err(), Some(W::GateMech), "{mech}");
            }
            assert!(room_in(&g, &ruled, true).is_ok_and(|r| r.rule.is_some()), "{mech}");
            assert_eq!(room_in(&g, &[rule("g", false, &[])], true).err(), Some(W::RuleBars), "{mech}: a row that says no keeps the room");
            assert!(room_in(&g, &bare, true).unwrap().rule.is_none(), "{mech}");
        }
    }

    #[test]
    fn a_ruled_typed_room_with_an_unsafe_node_stays_kept_and_the_door_waits_on_nodes_not_on_the_counter() {
        let pool: Vec<&str> = items_free_pool();
        for mech in [TYPED_MECH, BOTH] {
            let g: Gate = mech_gate(mech, false, &pool);
            assert_eq!(room_in(&g, &[rule("g", true, &[])], true).err(), Some(W::GateNode), "{mech}");
            assert!((0..10).all(|s| plan_in(std::slice::from_ref(&g), &[rule("g", true, &[])], &format!("u{s}"), 100, true).is_empty()));
        }
        let mut g: Gate = mech_gate(BOTH, true, &pool);
        g.foes[0].counted = true;
        g.foes[1].node = gate_scan::NO_NODE.to_string();
        let r: Vec<Rule> = vec![rule("g", true, &[])];
        assert!(waits_on(&g, &g.foes[0]) && !waits_on(&g, &g.foes[1]), "a ruled room waits on the foes with a node, counted or not");
        assert!(changeable_in(&g, &g.foes[0], true) && !changeable_in(&g, &g.foes[1], true));
        let plan: Vec<Change> = plan_in(std::slice::from_ref(&g), &r, "w", 100, true);
        assert!(!plan.is_empty() && plan.iter().all(|c| c.hash != g.foes[1].hash), "{plan:?}");
    }

    #[test]
    fn the_logic_term_of_a_ruled_typed_room_names_the_kill_ways_of_the_new_kinds_and_lands_on_its_spots() {
        let pool: Vec<&str> = items_free_pool();
        let g: Gate = mech_gate(TYPED_MECH, true, &pool);
        let r: Vec<Rule> = vec![rule("g", true, &[("In", "Room")])];
        let helpers: String = crate::difficulty::kill_gen::helpers().unwrap();
        let mut seen: usize = 0;
        for s in 0..20 {
            let ch: Vec<Change> = plan_in(std::slice::from_ref(&g), &r, &format!("t{s}"), 100, true);
            let t: Vec<Term> = terms_of(&r, &ch);
            assert_eq!(t.len(), 1);
            let kinds: Vec<&str> = ch.iter().map(|c| c.to.as_str()).collect();
            assert_eq!(Some(t[0].term.clone()), term_of(&kinds));
            for k in &kinds {
                let h: String = helper_of(k).unwrap();
                assert!(t[0].term.split(" and ").any(|x| x == h) && helpers.contains(&format!("\"{h}\"")), "{h}");
            }
            let mut files: Vec<crate::logic_json::Json> = vec![crate::logic_json::parse(r#"[{"region_name": "A", "locations": {"A Chest": "True"}, "exits": {"B": "True"}}, {"region_name": "In", "exits": {"Room": "True"}}]"#).unwrap()];
            assert_eq!(crate::slice::enemy_rules::apply(&mut files, &t).unwrap(), 3);
            let text: String = format!("{files:?}");
            assert_eq!(text.matches(&format!("({})", t[0].term)).count(), 3);
            seen += 1;
        }
        assert_eq!(seen, 20);
    }

    #[test]
    fn at_most_one_iron_knuckle_per_map() {
        let foes: Vec<Foe> = (0..10).map(|i| foe(700 + i, "Enemy_Dinolfos", true, &["Enemy_IronKnuckle_Silver"])).collect();
        let two: Vec<Gate> = vec![gate("a", COUNTER, false, foes.clone()), gate("b", COUNTER, false, foes)];
        let rules: Vec<Rule> = vec![rule("a", true, &[]), rule("b", true, &[])];
        for i in 0..10 {
            let p: Vec<Change> = plan_of(&two, &rules, &format!("k{i}"), 100);
            assert_eq!(p.len(), 1, "{p:?}");
        }
    }

    #[test]
    fn bosses_minibosses_and_fight_scene_kinds_are_never_changed_and_only_three_miniboss_kinds_are_placed_in_200_seeds() {
        let gates: Vec<Gate> = gate_data::catalog().unwrap();
        let rules: Vec<Rule> = gate_data::rules().unwrap();
        let bosses: usize = gates.iter().filter(|g| g.boss || mini_gate(g)).count();
        assert!(bosses >= 30, "{bosses}");
        assert!(open(&gates, &rules).iter().all(|r| !r.gate.boss && !mini_gate(r.gate)));
        let never: &[&str] = &[swap::BOSS, swap::MINIBOSS, "Enemy_Lizalfos", "Enemy_IronKnuckle_White", "Enemy_IronKnuckle_Black", "Enemy_DeadHand", "Enemy_Wolfos_White"];
        for g in gate_kills::pool() {
            assert!(!never.iter().any(|b| g.starts_with(b)), "{g} may be placed");
        }
        let minis: Vec<&str> = gate_kills::pool().into_iter().filter(|g| horde::kind(g).is_some_and(|k| k.class == horde::Class::Mini)).collect();
        assert_eq!(minis, gate_kills::MINIS.to_vec());
        let mut n: usize = 0;
        let mut placed: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
        let mut from: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
        for i in 0..200 {
            let p: Vec<Change> = plan_of(&gates, &rules, &format!("boss{i}"), SHARE);
            for c in &p {
                let g: &Gate = gates.iter().find(|g| g.id == c.gate).unwrap();
                assert!(!g.boss && !never.iter().any(|b| c.from.starts_with(b)), "{c:?}");
                assert!(!never.iter().any(|b| c.to.starts_with(b)), "{c:?}");
                assert!(!swap::kept(&c.map, &c.from) && !swap::kept(&c.map, &c.to), "{c:?}");
                if gate_kills::mini(&c.to) {
                    *placed.entry(c.to.clone()).or_insert(0) += 1;
                }
                if gate_kills::mini(&c.from) {
                    *from.entry(c.from.clone()).or_insert(0) += 1;
                }
                n += 1;
            }
            let mut maps: Vec<&str> = p.iter().filter(|c| knight(&c.to)).map(|c| c.map.as_str()).collect();
            let all: usize = maps.len();
            maps.dedup();
            assert_eq!(all, maps.len(), "two knights in one map: {p:?}");
        }
        println!("{bosses} boss or miniboss groups in the catalog, none changed; {n} changes over 200 seeds; miniboss kinds placed {placed:?}, replaced {from:?}");
        assert!(n > 200);
        assert!(!placed.is_empty() && !from.is_empty(), "{placed:?} {from:?}");
    }

    #[test]
    fn no_dodongo_is_placed_in_the_ice_cavern_in_400_seeds() {
        let gates: Vec<Gate> = gate_data::catalog().unwrap();
        let rules: Vec<Rule> = gate_data::rules().unwrap();
        let mut seeds: Vec<String> = (0..200).map(|i| format!("seed{i}")).collect();
        seeds.extend(["er3-4", "att-2", "att-4"].iter().map(|s| s.to_string()));
        seeds.extend((0..200).map(|i| format!("er3-{i}")));
        let mut dodongos: usize = 0;
        let mut slugs: usize = 0;
        let mut ice: usize = 0;
        let mut elsewhere: usize = 0;
        for s in &seeds {
            for c in plan_of(&gates, &rules, s, SHARE) {
                if c.gate.starts_with("IceCavern/") {
                    ice += 1;
                    if c.to == "Enemy_Dodongo" {
                        dodongos += 1;
                    }
                    if c.to == "Enemy_TorchSlug" {
                        slugs += 1;
                    }
                } else if c.to == "Enemy_Dodongo" {
                    elsewhere += 1;
                }
            }
        }
        println!("{} seeds: {ice} Ice Cavern changes, {dodongos} Dodongos and {slugs} Torch Slugs there, {elsewhere} Dodongos in other kill rooms", seeds.len());
        assert!(ice > 0 && slugs > 0);
        assert_eq!(dodongos, 0);
    }

    #[test]
    fn all_kinds_opens_the_swap_only_maps_kill_rooms_with_sword_kinds_in_timed_rooms_and_logic_never_does() {
        assert!(gate_kills::blade("Enemy_Wolfos") && !gate_kills::blade("Enemy_Beamos") && !gate_kills::blade("Enemy_Lizalfos") && !gate_kills::blade("Enemy_Bari"));
        let gates: Vec<Gate> = gate_data::catalog().unwrap();
        let rules: Vec<Rule> = gate_data::rules().unwrap();
        let only = |m: &str| -> bool { swap::SWAP_ONLY.contains(&m) };
        let mut n: usize = 0;
        for i in 0..50 {
            let s: String = format!("only{i}");
            assert_eq!(plan_of(&gates, &rules, &s, SHARE), plan_in(&gates, &rules, &s, SHARE, false));
            assert!(plan_in(&gates, &rules, &s, 100, false).iter().all(|c| !only(&c.map)));
            for c in plan_in(&gates, &rules, &s, 100, true).into_iter().filter(|c| only(&c.map)) {
                let g: &Gate = gates.iter().find(|g| g.id == c.gate).unwrap();
                let timed: bool = swap::TIMED.iter().any(|t| t.0 == c.map && t.1.is_none_or(|r| g.room.is_some_and(|x| r.contains(&x))));
                assert!(!timed || gate_kills::blade(&c.to), "{c:?}");
                n += 1;
            }
        }
        println!("changes on swap-only maps in 50 All kinds plans: {n}");
        assert!(n > 0);
    }

    #[test]
    fn every_open_room_is_wired_and_no_kind_outside_the_kill_table_is_placed_in_200_seeds() {
        let gates: Vec<Gate> = gate_data::catalog().unwrap();
        let rules: Vec<Rule> = gate_data::rules().unwrap();
        let live: Vec<(&Gate, &Rule)> = mapped(&gates, &rules);
        let all: Vec<Room> = open(&gates, &rules);
        assert!(live.len() >= 5, "{}", live.len());
        for (g, r) in &live {
            assert!(!r.locations.is_empty() || !r.exits.is_empty(), "{}", g.id);
            for c in &g.chests {
                assert!(r.locations.contains(c), "{}: the chest {c} is joined to the gate but not guarded", g.id);
            }
            assert!(horde::wanted(&g.map) && !kept(&g.id), "{}", g.id);
        }
        for r in rules.iter().filter(|r| r.swap && !gate_rewire::of(&r.id).is_some_and(|w| w.only_all) && gates.iter().any(|g| g.id == r.id && g.mech == COUNTER)) {
            assert!(live.iter().any(|(_, x)| x.id == r.id), "{} is marked for swapping but is not a plain counter gate", r.id);
        }
        for r in &all {
            assert!(r.gate.mech == COUNTER || r.gate.mech == SIMPLE, "{}", r.gate.id);
        }
        for k in gate_kills::KEPT_ROOMS {
            assert!(gates.iter().any(|g| g.id == k.0) && !k.1.is_empty(), "{}", k.0);
        }
        let mut total: usize = 0;
        let mut kinds: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
        let mut rooms: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
        let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for i in 0..200 {
            let p: Vec<Change> = plan_of(&gates, &rules, &format!("seed{i}"), SHARE);
            for c in &p {
                let k: &RoomKind = gate_kills::of(&c.to).unwrap();
                let g: &Gate = gates.iter().find(|g| g.id == c.gate).unwrap();
                let f: &Foe = g.foes.iter().find(|f| f.hash == c.hash).unwrap();
                assert!(k.place && changeable(g, f) && f.kind == c.from && f.options.contains(&c.to) && fit(g, f), "{c:?}");
                assert!(f.node == gate_kills::SAFE_NODE || gate_rewire::of(&g.id).is_some(), "{c:?}");
                assert!(!gate_kills::never(&c.to), "{c:?}");
                let r: Option<&Rule> = rules.iter().find(|r| r.id == c.gate && r.swap && g.mech == COUNTER);
                match r {
                    Some(r) if leavable(g, r) => {}
                    _ => assert!(gate_kills::of(&c.from).is_some() && gate_kills::covers(&c.from, k.gyaml), "{c:?}"),
                }
                assert!(!gate_kills::needs_items(k) && !gate_kills::banned(&g.id, &c.to), "{c:?}");
                *kinds.entry(c.to.clone()).or_insert(0) += 1;
                *rooms.entry(format!("{} {}", if r.is_some() { "reviewed" } else { "unmapped" }, g.mech)).or_insert(0) += 1;
                seen.insert(c.gate.clone());
            }
            let lv: Vec<Rule> = super::live(&gates, &rules, false);
            let reviewed: usize = p.iter().filter(|c| lv.iter().any(|r| r.id == c.gate && r.swap)).map(|c| c.gate.as_str()).collect::<std::collections::BTreeSet<&str>>().len();
            assert_eq!(terms_of(&lv, &p).len(), reviewed);
            total += p.len();
        }
        let groups = |m: bool, mech: &str| -> usize { all.iter().filter(|r| r.gate.mech == mech && m == r.rule.is_some()).count() };
        let can: Vec<&str> = all.iter().filter(|r| r.gate.foes.iter().any(|f| changeable(r.gate, f) && !f.options.is_empty())).map(|r| r.gate.id.as_str()).collect();
        println!("open rooms: reviewed counter {}, unmapped counter {}, unmapped simple {}; {} with an enemy that has an option, {} changed at least once: {seen:?}; 200 seeds: {total} enemies changed, by room group {rooms:?}, kinds {kinds:?}", groups(true, COUNTER), groups(false, COUNTER), groups(false, SIMPLE), can.len(), seen.len());
        assert!(total > 200);
        let room22: &str = "InsideGanonCastle/InsideGanonCastle_Level_Room_22_Prefab_f5f8";
        assert_eq!(seen.contains(room22), ed::data().unwrap().guards_can_be_swapped(room22), "room 22 changes through its rewire row exactly when its guards may be swapped");
    }

    #[test]
    fn the_old_modes_plans_for_the_forest_and_shadow_temples_never_touch_a_stalfos() {
        let gates: Vec<Gate> = gate_data::catalog().unwrap();
        let rules: Vec<Rule> = gate_data::rules().unwrap();
        let mut n: usize = 0;
        for i in 0..200 {
            for c in plan_in(&gates, &rules, &format!("stal{i}"), 100, false).iter().filter(|c| c.map.starts_with("ForestTemple") || c.map.starts_with("ShadowTemple")) {
                assert!(!c.from.starts_with("Enemy_Stalfos") && !c.to.starts_with("Enemy_Stalfos"), "{c:?}");
                n += 1;
            }
        }
        println!("old-mode changes in the Forest and Shadow Temples over 200 seeds: {n}");
        for g in gates.iter().filter(|g| g.map.starts_with("ForestTemple") || g.map.starts_with("ShadowTemple")) {
            for f in g.foes.iter().filter(|f| f.kind.starts_with("Enemy_Stalfos")) {
                assert!(foe_why_in(g, f, false).is_some(), "{} {:x}", g.id, f.hash);
            }
        }
    }

    #[test]
    fn a_lizalfos_is_a_kill_room_replacement_in_all_kinds_only_and_never_more_than_twice_in_a_room() {
        const LIZ: &str = "Enemy_Lizalfos";
        let gates: Vec<Gate> = gate_data::catalog().unwrap();
        let rules: Vec<Rule> = gate_data::rules().unwrap();
        assert!(!gate_kills::pool().contains(&LIZ) && gate_kills::pool_in(true).contains(&LIZ));
        assert!(gate_kills::pool_in(true).iter().filter(|k| !gate_kills::ALL_ONLY.contains(k)).eq(gate_kills::pool().iter()));
        assert!(gates.iter().flat_map(|g| g.foes.iter()).all(|f| !f.options.iter().any(|o| o == LIZ)));
        assert!(!gate_kills::NEVER_FROM.contains(&LIZ));
        assert!(gates.iter().flat_map(|g| g.foes.iter()).filter(|f| f.kind == LIZ).all(|f| !f.all.iter().any(|o| o == LIZ)));
        for i in 0..100 {
            for c in plan_in(&gates, &rules, &format!("liz-old{i}"), 100, false) {
                assert!(c.to != LIZ && c.from != LIZ, "{c:?}");
            }
        }
        let mut placed: usize = 0;
        for i in 0..300 {
            let plan: Vec<Change> = plan_in(&gates, &rules, &format!("liz{i}"), 100, true);
            for c in plan.iter().filter(|c| c.to == LIZ) {
                let g: &Gate = gates.iter().find(|g| g.id == c.gate).unwrap();
                let here: usize = g.foes.iter().filter(|f| f.kind == LIZ).count() + plan.iter().filter(|x| x.gate == c.gate && x.to == LIZ).count();
                assert!(here <= 2, "{c:?}");
                assert!(!c.from.starts_with("Enemy_Lizalfos"), "{c:?}");
                placed += 1;
            }
        }
        let mut spots: Vec<String> = Vec::new();
        for g in &gates {
            for f in &g.foes {
                if verdict_in(g, f, &rules, true).is_ok_and(|v| v.contains(&LIZ)) {
                    spots.push(format!("{} {:x} {}", g.id, f.hash, f.kind));
                }
            }
        }
        println!("kill-room spots that gain a Lizalfos in All kinds: {}; placed in 300 seeds: {placed}\n{}", spots.len(), spots.join("\n"));
        assert!(!spots.is_empty() && placed > 0);
    }

    #[test]
    fn every_enemy_opens_a_miniboss_room_like_any_other_and_keeps_dungeon_boss_rooms_shut() {
        let mini: Gate = gate("m", COUNTER, true, vec![Foe { wide: vec!["Enemy_Gibdo".to_string()], ..foe(1, "Enemy_MiddleBoss_FlareDancer", true, &[]) }]);
        let boss: Gate = Gate { boss: true, ..gate("b", COUNTER, false, vec![foe(2, "Enemy_DungeonBoss_Gohma", true, &[])]) };
        let rules: Vec<Rule> = vec![rule("m", true, &[]), rule("b", true, &[])];
        assert_eq!(room_in(&mini, &rules, true).err(), Some(W::BossGate));
        assert_eq!(room_in(&mini, &rules, false).err(), Some(W::BossGate));
        assert!(room_every(&mini, &rules, true).is_ok());
        assert_eq!(room_every(&boss, &rules, true).err(), Some(W::BossGate));
        assert!(foe_why_every(&mini, &mini.foes[0]).is_none());
        assert_eq!(foe_why_every(&boss, &boss.foes[0]), Some(W::NeverFrom));
        let nab: Gate = Gate { map: "SpiritTemple".to_string(), ..gate("n", COUNTER, false, vec![foe(3, "Enemy_MiddleBoss_IronKnuckle_Nabooru", true, &[])]) };
        assert_eq!(foe_why_in(&nab, &nab.foes[0], true), Some(W::NeverFrom));
        assert!(foe_why_every(&nab, &nab.foes[0]).is_none());
        let real: Vec<Gate> = gate_data::catalog().unwrap();
        let minis: Vec<&Gate> = real.iter().filter(|g| mini_gate(g)).collect();
        assert!(minis.len() >= 19 && minis.iter().all(|g| !g.boss && room_in(g, &rules, true).err() == Some(W::BossGate)));
        assert!(real.iter().filter(|g| g.foes.iter().any(|f| f.kind.starts_with(swap::BOSS))).all(|g| g.boss));
        assert!(real.iter().filter(|g| g.boss).all(|g| room_every(g, &rules, true).err() == Some(W::BossGate)));
    }

    #[test]
    fn every_enemy_opens_a_node_of_any_class_when_the_new_kind_gives_all_it_reads() {
        let on = |h: u64, node: &str, reads: &[&str], safe: bool| -> Foe { Foe { node: node.to_string(), reads: reads.iter().map(|s| s.to_string()).collect(), safe, ..foe(h, "Enemy_Stalfos", true, &[]) } };
        let dead: Gate = gate("d", COUNTER, false, vec![on(1, "ActorLogicSimpleEnemy", &["Dead"], true)]);
        let battle: Gate = gate("b", COUNTER, false, vec![on(2, "ActorLogicSimpleEnemy", &["Dead", "IsBattle", "Logic_Alive"], false)]);
        let wait: Gate = gate("w", COUNTER, false, vec![on(3, "ActorLogicEnemyJabuTentacle", &["Dead", "IsWaitState"], false)]);
        let rules: Vec<Rule> = vec![rule("d", true, &[]), rule("b", true, &[]), rule("w", true, &[])];
        for g in [&dead, &battle, &wait] {
            assert_eq!(room_in(g, &rules, true).err(), Some(W::GateNode), "{}: older scopes keep it shut", g.id);
            assert_eq!(foe_why_in(g, &g.foes[0], true), Some(W::GateNode), "{}", g.id);
        }
        assert!(room_every(&dead, &rules, true).is_ok() && foe_why_every(&dead, &dead.foes[0]).is_none());
        assert!(takes(&dead, &dead.foes[0], true, true, "Enemy_Biri") && !takes(&dead, &dead.foes[0], true, false, "Enemy_Biri"));
        assert!(room_every(&battle, &rules, true).is_ok() && foe_why_every(&battle, &battle.foes[0]).is_none());
        assert!(takes(&battle, &battle.foes[0], true, true, "Enemy_Bubble_Blue"), "a Bubble gives IsBattle");
        assert!(!takes(&battle, &battle.foes[0], true, true, "Enemy_Biri"), "a Biri gives no IsBattle");
        assert!(!takes(&battle, &battle.foes[0], true, true, "Enemy_NoSuchKind"));
        assert_eq!(room_every(&wait, &rules, true).err(), Some(W::GateNode), "no bag kind gives IsWaitState");
        assert!(!node_fits(&Foe { node: gate_scan::NO_NODE.to_string(), ..dead.foes[0].clone() }));
        let real: Vec<Gate> = gate_data::catalog().unwrap();
        let mut opened: usize = 0;
        for g in real.iter().filter(|g| !g.boss) {
            for f in g.foes.iter().filter(|f| waits_on(g, f) && !fit_in(g, f, true)) {
                if fit_at(g, f, true, true) {
                    opened += 1;
                    assert!(f.node != gate_scan::NO_NODE && (f.safe || f.reads.iter().any(|r| r != crate::difficulty::gate_reads::DEAD && r != crate::difficulty::gate_reads::ALIVE)), "{} {:x}", g.id, f.hash);
                }
            }
        }
        println!("waited kill-room foes that only Every enemy fits: {opened}");
        assert!(opened > 0);
    }

    const COFFINS: &[u64] = &[0x4093cb0e670d2c01, 0x9e3d5b6579caa457, 0x9d5b52febbc87f14, 0xe212915b8d50fcc7];

    #[test]
    fn every_enemy_lifts_the_keep_rows_that_are_only_ship_of_harkinians_list_and_keeps_the_coffins() {
        for (m, k) in swap::EVERY_LIFTED {
            assert!(swap::kept_in(m, k, true) && !swap::kept_every(m, k, 1), "{m} {k}");
        }
        for h in COFFINS {
            assert!(swap::kept_every("ShadowTemple", "Enemy_Gibdo", *h));
            assert!(swap::keep(*h).is_some_and(|k| k.contains("coffin")), "{h:x}");
        }
        assert!(swap::kept_every("IceCavern", "Enemy_Dodongo", 1));
        assert!(swap::kept_every("SpiritTemple", "Enemy_MiddleBoss_IronKnuckle_Nabooru", 1));
        let real: Vec<Gate> = gate_data::catalog().unwrap();
        let mut coffins: usize = 0;
        let mut freed: usize = 0;
        for g in real.iter().filter(|g| !g.boss) {
            for f in &g.foes {
                let coffin: bool = COFFINS.contains(&f.hash);
                coffins += usize::from(coffin);
                if coffin {
                    assert_eq!(foe_why_every(g, f), Some(W::Keep), "{} {:x}", g.id, f.hash);
                }
                if coffin || f.kind.starts_with("Enemy_DeadHand") {
                    assert!(foe_why_every(g, f).is_none_or(|w| w == W::NeverFrom || w == W::NotWaited || w == W::Keep), "{} {:x}", g.id, f.hash);
                    assert!(!changeable_at(g, f, true, true), "{} {:x}", g.id, f.hash);
                }
                if swap::EVERY_LIFTED.iter().any(|(m, k)| g.map.starts_with(m) && f.kind.starts_with(k)) && !coffin {
                    assert_ne!(foe_why_every(g, f), Some(W::NeverFrom), "{} {:x}", g.id, f.hash);
                    let open: bool = ed::data().unwrap().guards_can_be_swapped(&g.id);
                    assert_eq!(foe_why_in(g, f, true) == Some(W::NeverFrom), waits_on(g, f) && open && fit_in(g, f, true), "{} {:x}: All kinds still keeps it", g.id, f.hash);
                    freed += 1;
                }
            }
        }
        println!("kill-room foes freed from a KEEP row in Every enemy: {freed}; coffin Gibdos kept: {coffins}");
        assert_eq!(coffins, 4);
        assert!(freed > 0);
    }

    #[test]
    #[ignore = "Deku Tree Room A is traced as guarding nothing and its guards are not swappable in data/gates.json; it returns when that gate has opens null and guards_can_be_swapped true"]
    fn in_every_an_untraced_kill_room_never_takes_a_wide_kind_with_fewer_kills_than_the_old_kind_deku_room_a_in_200_seeds() {
        let rules: Vec<Rule> = gate_derive::rules_for(true).unwrap();
        let deku: &str = "InsideTheDekuTree/InsideTheDekuTree_Level_Room_A_Prefab_66a2";
        let skull: u64 = 0x0293_d137_329d_8d91;
        let blank = |id: &str| -> bool { rules.iter().any(|r| r.id == id && gate_derive::blank(r)) };
        assert!(blank(deku));
        let (mut n, mut at, mut kinds): (usize, usize, Vec<String>) = (0, 0, Vec::new());
        for i in 0..200 {
            for c in plan_every(&format!("deku{i}"), swap::Mode::All, Mix::PureRandom, true).unwrap() {
                if !blank(&c.gate) || !(c.hash == skull || crate::difficulty::gate_swap::wide(&c.to)) {
                    continue;
                }
                assert!(gate_kills::covers(&c.from, &c.to), "{c:?}: {:?} lacks a weapon of {:?}", gate_kills::ways(&c.to), gate_kills::ways(&c.from));
                n += 1;
                if c.hash == skull {
                    at += 1;
                    if !kinds.contains(&c.to) {
                        kinds.push(c.to.clone());
                    }
                }
            }
        }
        println!("{n} wide changes in untraced kill rooms over 200 seeds; the Deku Room A Skulltula changed {at} times, to {kinds:?}");
        assert!(n > 0 || !ed::data().unwrap().guards_can_be_swapped(deku));
    }

    #[test]
    fn a_kill_room_traced_as_guarding_nothing_takes_the_full_bag_with_no_logic_spot_and_an_untraced_one_keeps_the_old_kinds_kills() {
        let d: &ed::Data = ed::data().unwrap();
        let mut dg: ed::Gate = d.gates.values().next().unwrap().clone();
        dg.opens = None;
        let unknown: Rule = gate_derive::derived("Map/G", &dg).unwrap();
        dg.opens = Some(ed::Opens { locations: Vec::new(), exits: Vec::new(), entries: Vec::new() });
        let nothing: Rule = gate_derive::derived("Map/G", &dg).unwrap();
        let mut f: Foe = foe(1, "Enemy_Skulltula", false, ALL);
        f.wide = d.placeable().iter().map(|k| k.id.clone()).collect();
        let g: Gate = gate("Map/G", SIMPLE, false, vec![f.clone()]);
        let (rn, ru): (Room, Room) = (Room { gate: &g, rule: Some(&nothing) }, Room { gate: &g, rule: Some(&unknown) });
        let traced: Vec<&str> = wide_options(&rn, &f, false);
        let untraced: Vec<&str> = wide_options(&ru, &f, false);
        let narrower: Vec<&str> = traced.iter().copied().filter(|k| !untraced.contains(k)).collect();
        println!("BAG {} kinds: traced as guarding nothing takes {}, untraced takes {}, {} refused as narrower: {narrower:?}", f.wide.len(), traced.len(), untraced.len(), narrower.len());
        assert!(untraced.iter().all(|k| traced.contains(k)));
        assert!(!narrower.is_empty());
        for k in &narrower {
            assert!(wide_why(&ru, &f.kind, k).is_some(), "{k}");
            if gate_kills::sword(k) {
                assert_eq!(wide_why(&ru, &f.kind, k), Some(WHY_NARROWER), "{k}");
            }
            assert_eq!(wide_why(&rn, &f.kind, k), None, "{k}");
        }
        let plain_n: Vec<&str> = options_in(&rn, &f, false, false, true).into_iter().map(|k| k.gyaml).collect();
        let plain_u: Vec<&str> = options_in(&ru, &f, false, false, true).into_iter().map(|k| k.gyaml).collect();
        println!("ALL kinds: traced as guarding nothing takes {plain_n:?}, untraced takes {plain_u:?}");
        assert!(plain_u.iter().all(|k| plain_n.contains(k)));
        let ch: Vec<Change> = vec![Change { gate: "Map/G".to_string(), map: "Map".to_string(), room: Some(1), hash: 1, from: f.kind.clone(), to: narrower[0].to_string() }];
        let t: Vec<Term> = terms_of(std::slice::from_ref(&nothing), &ch);
        assert!(t.iter().all(|t| t.locations.is_empty() && t.exits.is_empty()), "{t:?}");
    }

    #[test]
    fn shuffle_in_every_enemy_trades_kill_room_enemies_across_the_rooms_of_a_map() {
        let gates: Vec<Gate> = gate_data::catalog().unwrap();
        let rules: Vec<Rule> = gate_derive::rules_for(true).unwrap();
        let rooms: Vec<Room> = open_at(&gates, &rules, true, true);
        let mut on: Tree<&str, Vec<&str>> = Tree::new();
        for room in &rooms {
            let g: &Gate = room.gate;
            on.entry(g.map.as_str()).or_default().extend(g.foes.iter().filter(|f| changeable_at(g, f, true, true)).map(|f| f.kind.as_str()));
        }
        let deal: Deal = Deal::new(Mix::Shuffle).unwrap();
        let mut inside: usize = 0;
        for room in &rooms {
            let g: &Gate = room.gate;
            let ch: Vec<&Foe> = g.foes.iter().filter(|f| changeable_at(g, f, true, true)).collect();
            let cands: Vec<Vec<&str>> = ch
                .iter()
                .map(|f| {
                    let mut c: Vec<&str> = options_in(room, f, false, false, true).into_iter().map(|k| k.gyaml).collect();
                    c.extend(wide_options(room, f, false));
                    c.into_iter().filter(|k| deal.bagged(k) && takes(g, f, true, true, k)).collect()
                })
                .collect();
            for (i, f) in ch.iter().enumerate() {
                inside += ch.iter().enumerate().filter(|(j, e)| i != *j && f.kind != e.kind && cands[i].contains(&e.kind.as_str()) && cands[*j].contains(&f.kind.as_str())).count();
            }
        }
        let mut total: usize = 0;
        for i in 0..20 {
            let seed: String = if i == 0 { "wide-0".to_string() } else { format!("shuffle-{i}") };
            let plan: Vec<Change> = plan_every(&seed, swap::Mode::All, Mix::Shuffle, true).unwrap();
            for c in &plan {
                assert!(c.to != c.from && on.get(c.map.as_str()).is_some_and(|k| k.contains(&c.to.as_str())), "{seed}: {c:?} is no kind of the map's own kill rooms");
            }
            total += plan.len();
        }
        println!("SHUFFLE kill-room trades inside one room: {inside}; kill-room changes over 20 seeds: {total}");
        assert_eq!(inside, 0);
    }

    #[test]
    fn the_age_ways_match_the_items_each_age_can_use_in_the_logic() {
        let text: &str = include_str!("../../../../data/logic/LogicHelpers.json");
        let items = |key: &str| -> Vec<String> {
            let l: &str = text.lines().find(|l| l.contains(key)).unwrap();
            let v: &str = l.split_once("\": \"").unwrap().1.trim_end_matches(['"', ',']);
            v.split(" or ").map(|x| x.trim().trim_start_matches("item == ").to_string()).collect()
        };
        let (kid, grown): (Vec<String>, Vec<String>) = (items("\"_is_child_item(item)\""), items("\"_is_adult_item(item)\""));
        assert!(kid.contains(&"Slingshot".to_string()) && grown.contains(&"Megaton_Hammer".to_string()), "{kid:?} {grown:?}");
        for (name, _, term) in crate::difficulty::kill_gen::WEAPONS {
            let item: Option<String> = term.strip_prefix("can_use(").and_then(|t| t.strip_suffix(')')).map(|t| t.to_string());
            let (c, a): (bool, bool) = match &item {
                Some(i) => (!grown.contains(i), !kid.contains(i)),
                None => (true, true),
            };
            assert_eq!(gate_kills::CHILD_WAYS.contains(name), c, "{name}: {term}");
            assert_eq!(gate_kills::ADULT_WAYS.contains(name), a, "{name}: {term}");
        }
        let flare: &str = "Enemy_MiddleBoss_FlareDancer";
        assert_eq!(gate_kills::ways(flare), vec!["hammer"]);
        assert!(gate_kills::every_age_kills("Graveyard_Adult", flare) && !gate_kills::every_age_kills("Graveyard_Child", flare) && !gate_kills::every_age_kills("ForestTemple", flare));
        assert!(gate_kills::every_age_kills("Graveyard_Child", "Enemy_Amos") && gate_kills::every_age_kills("ForestTemple", "Enemy_Amos"));
    }

    #[test]
    fn in_every_a_kill_room_whose_kill_is_a_logic_term_takes_a_kind_the_sword_does_not_kill_and_a_room_without_one_does_not() {
        let amos: &str = "Enemy_Amos";
        assert!(!gate_kills::sword(amos) && helper_of(amos).is_some());
        let mut f: Foe = foe(1, "Enemy_Skulltula", true, ALL);
        f.wide = vec![amos.to_string(), "Enemy_Wolfos".to_string()];
        let open: Gate = gate("a", COUNTER, false, vec![f.clone()]);
        let shut: Gate = gate("a", COUNTER, true, vec![f.clone()]);
        let young: Gate = Gate { map: "Graveyard_Child".to_string(), ..open.clone() };
        let young_shut: Gate = Gate { map: "Graveyard_Child".to_string(), ..shut.clone() };
        let (ruled, entered): (Rule, Rule) = (rule("a", true, &[]), rule("a", true, &[("In", "Room")]));
        let mut dg: ed::Gate = ed::data().unwrap().gates.values().next().unwrap().clone();
        dg.opens = None;
        let blank: Rule = gate_derive::derived("Map/G", &dg).unwrap();
        let at = |g: &Gate, r: &Rule, k: &str| -> Option<&'static str> { wide_why(&Room { gate: g, rule: Some(r) }, &f.kind, k) };
        assert_eq!(at(&open, &ruled, amos), None, "a term guards what the room opens");
        assert_eq!(at(&shut, &entered, amos), None, "a term also guards the way in");
        assert_eq!(at(&young, &ruled, amos), None, "a child can beat it with bombs, and the term asks for them");
        assert_eq!(at(&shut, &ruled, amos), Some(WHY_NO_ADULT), "a room that locks with no way in to put the term on keeps the sword rule");
        assert_eq!(at(&young_shut, &ruled, amos), Some(WHY_SWORD));
        assert_eq!(at(&open, &blank, amos), Some(WHY_NO_ADULT), "an untraced room gets no term and keeps the sword rule");
        for (g, r) in [(&open, &ruled), (&shut, &ruled), (&shut, &entered), (&young, &ruled), (&open, &blank)] {
            assert_eq!(at(g, r, "Enemy_Wolfos"), if gate_derive::blank(r) { Some(WHY_NARROWER) } else { None }, "{} {}", g.map, r.evidence);
        }
        assert_eq!(at(&young, &ruled, "Enemy_Lizalfos"), Some(WHY_SWORD), "timed-room kinds stay out of child rooms");
        let gates: Vec<Gate> = gate_data::catalog().unwrap();
        let rules: Vec<Rule> = gate_derive::rules_for(true).unwrap();
        let mut by: Tree<&str, Vec<String>> = Tree::new();
        for room in open_at(&gates, &rules, true, true) {
            let g: &Gate = room.gate;
            let class: &str = match room.rule {
                None => "no rule",
                Some(r) if gate_derive::blank(r) => "untraced",
                Some(r) if !leavable(g, r) => "locks, no way in",
                Some(r) if gate_derive::guards_nothing(r) => "termed, guards nothing",
                Some(_) => "termed",
            };
            by.entry(class).or_default().push(format!("{}{}", g.id, if swap::child(&g.map) { " (child rule)" } else { "" }));
        }
        for (c, ids) in &by {
            println!("EVERY ROOMS {c}: {}\n  {}", ids.len(), ids.join("\n  "));
        }
        let (mut wide, mut off): (usize, usize) = (0, 0);
        for i in 0..100 {
            for c in plan_every(&format!("plan-pin-{i}"), swap::Mode::All, Mix::PureRandom, true).unwrap() {
                if gate_kills::sword(&c.to) {
                    continue;
                }
                off += 1;
                let g: &Gate = gates.iter().find(|g| g.id == c.gate).unwrap();
                let room: Room = room_every(g, &rules, true).unwrap();
                assert!(termed(&room) && gate_kills::every_age_kills(&g.map, &c.to), "{c:?}");
                wide += usize::from(crate::difficulty::gate_swap::wide(&c.to));
            }
        }
        println!("EVERY changes to a kind the sword does not kill over 100 seeds: {off} ({wide} wide), each in a termed room");
        assert!(off > 0);
    }

    #[test]
    fn the_kill_room_plans_of_fixed_seeds_in_the_logic_all_and_every_scopes_match_their_pins() {
        let mut got: Tree<String, String> = Tree::new();
        for (name, m, every) in [("logic", swap::Mode::Logic, false), ("all", swap::Mode::All, false), ("every", swap::Mode::All, true)] {
            let mut n: usize = 0;
            for i in 0..100 {
                let seed: String = format!("plan-pin-{i}");
                for c in plan_every(&seed, m, Mix::PureRandom, every).unwrap() {
                    got.insert(format!("{name} {seed} {} {:016x}", c.gate, c.hash), format!("{} -> {}", c.from, c.to));
                    n += 1;
                }
            }
            println!("PLAN PIN {name}: {n} changes over 100 seeds");
        }
        crate::slice::pins::verify("kill_room_plans", &got);
    }

    #[test]
    fn no_plan_row_of_any_scope_puts_a_kind_where_the_fit_rule_refuses_it() {
        let d: &ed::Data = ed::data().unwrap();
        let gates: Vec<Gate> = gate_data::catalog().unwrap();
        let (old, every): (Vec<Rule>, Vec<Rule>) = (gate_data::rules().unwrap(), gate_derive::rules_for(true).unwrap());
        let mut rooms: Vec<Room> = open_in(&gates, &old, false);
        rooms.extend(open_in(&gates, &old, true));
        rooms.extend(open_at(&gates, &every, true, true));
        let bare: Vec<&Room> = rooms.iter().filter(|r| r.gate.foes.iter().any(|f| d.at_hash(f.hash).is_empty())).collect();
        println!("FIT rooms with a foe the enemy data does not place: {:?}", bare.iter().map(|r| r.gate.id.as_str()).collect::<Vec<&str>>());
        assert!(bare.iter().all(|r| r.gate.map.ends_with("Stage")), "only a miniboss stage, which the enemy data leaves out, has a foe with no placement");
        let jabu: &str = "InsideJabuJabuBelly/InsideJabuJabuBelly_Level_Room_09_Prefab_32ab";
        let mut bad: Tree<String, usize> = Tree::new();
        for (name, m, every) in [("logic", swap::Mode::Logic, false), ("all", swap::Mode::All, false), ("every", swap::Mode::All, true)] {
            let mut n: usize = 0;
            for i in 0..100 {
                for c in plan_every(&format!("plan-pin-{i}"), m, Mix::PureRandom, every).unwrap() {
                    n += 1;
                    let at: Vec<&ed::Placement> = d.at_hash(c.hash);
                    if !at.is_empty() && !d.kind(&c.to).is_some_and(|k| at.iter().all(|p| ed::fits(k, p))) {
                        *bad.entry(format!("{name} {} {} -> {}", c.gate, c.from, c.to)).or_insert(0) += 1;
                    }
                }
            }
            println!("FIT {name}: {n} rows");
        }
        let green: usize = bad.iter().filter(|(k, _)| k.contains(jabu) && k.ends_with("-> Enemy_Bubble_Green")).map(|x| *x.1).sum();
        println!("FIT misfit rows {}, Jabu room 09 to a green Bubble {green}: {bad:#?}", bad.values().sum::<usize>());
        assert!(bad.is_empty(), "rows the fit rule refuses: {bad:#?}");
    }

    #[test]
    fn the_timed_gerudo_training_ground_rooms_take_no_slow_kind_in_any_scope_and_at_any_age() {
        let slow: &[&str] = &["Enemy_DarkLink_Roam","Enemy_IronKnuckle_Black_Awake", "Enemy_IronKnuckle_Silver_Awake", "Enemy_IronKnuckle_White_Awake", "Enemy_Gerudo_Fighter", "Enemy_Dinolfos", "Enemy_Bari", "Enemy_Lizalfos"];
        let rooms: &[&str] = &["Room_01_Prefab_dd8b", "Room_03_Prefab_9aa9", "Room_05_Prefab_0136"];
        let timed = |id: &str| -> bool { id.starts_with("GerudoTrainingGround/") && rooms.iter().any(|r| id.ends_with(r)) };
        let gates: Vec<Gate> = gate_data::catalog().unwrap();
        let rules: Vec<Rule> = gate_derive::rules_for(true).unwrap();
        let mut bad: Tree<String, usize> = Tree::new();
        for g in gates.iter().filter(|g| timed(&g.id)) {
            assert!(timed_gate(g), "{}", g.id);
            let room: Room = room_every(g, &rules, true).unwrap();
            for k in slow.iter().filter(|k| wide_why(&room, "Enemy_Stalfos", k).is_none()) {
                *bad.entry(format!("wide_why {} {k}", g.id)).or_insert(0) += 1;
            }
        }
        let mut seen: usize = 0;
        for (name, m, every) in [("logic", swap::Mode::Logic, false), ("all", swap::Mode::All, false), ("every", swap::Mode::All, true)] {
            for i in 0..100 {
                for c in plan_every(&format!("plan-pin-{i}"), m, Mix::PureRandom, every).unwrap().into_iter().filter(|c| timed(&c.gate)) {
                    seen += 1;
                    if slow.contains(&c.to.as_str()) {
                        *bad.entry(format!("{name} {} -> {}", c.gate, c.to)).or_insert(0) += 1;
                    }
                }
            }
        }
        println!("TIMED rows in Gerudo Training Ground rooms 1, 3 and 5: {seen}, slow: {bad:#?}");
        assert!(seen > 0);
        assert!(bad.is_empty(), "{bad:#?}");
    }

    fn blockers(g: Option<&Gate>, dg: &ed::Gate, d: &ed::Data, rules: &[Rule]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        match &dg.opens {
            None => out.push("untraced: what the kill opens is not traced".to_string()),
            Some(o) if g.is_some_and(|g| g.locking) && o.entries.is_empty() => out.push("locks the player in with no traced way in".to_string()),
            _ => {}
        }
        let mech: &str = g.map(|g| g.mech.as_str()).unwrap_or("None");
        if ![COUNTER, SIMPLE, TYPED_MECH, BOTH].contains(&mech) {
            out.push(format!("the scan reads no counter, simple or typed kill here (mech {mech})"));
        }
        if let Some(k) = gate_kills::KEPT_ROOMS.iter().find(|k| k.0 == dg.id) {
            out.push(format!("kept room: {}", k.1));
        }
        out.extend(BY_HAND.iter().filter(|h| h.0 == dg.id).map(|h| h.1.to_string()));
        let own: Vec<Option<&str>> = dg.watches.iter().map(|w| d.placement(&w.placement).and_then(|p| p.cannot_be_swapped_reason.as_deref())).collect();
        if !own.is_empty() && own.iter().all(|o| o.is_some_and(|r| r != "untested")) {
            let set: std::collections::BTreeSet<&str> = own.iter().flatten().copied().collect();
            out.push(format!("every guard is kept for its own reason: {}", set.into_iter().collect::<Vec<&str>>().join(", ")));
        }
        if out.is_empty()
            && let Some(Err(w)) = g.map(|g| room_every(g, rules, true))
        {
            out.push(format!("the kill-room plan refuses the room: {}", w.text()));
        }
        out
    }

    const BY_HAND: &[(&str, &str)] = &[("ShadowTemple/ShadowTemple_Level_Room_B3FB4F_F_Prefab_6cf3", "the room's place behind the key door is not proven")];

    #[test]
    fn every_real_gate_is_on_unless_a_blocker_holds_and_an_off_one_names_its_blockers() {
        let d: &ed::Data = ed::data().unwrap();
        let rules: Vec<Rule> = gate_derive::rules_for(true).unwrap();
        let (mut on, mut off, mut trace): (usize, usize, Vec<&str>) = (0, 0, Vec::new());
        let (mut held, mut wrong): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
        let gates: Vec<Gate> = gate_data::catalog().unwrap();
        for dg in d.gates.values().filter(|g| g.is_gate) {
            let g: Option<&Gate> = gates.iter().find(|g| g.id == dg.id);
            if g.is_some_and(|g| g.boss) || dg.guards_cannot_be_swapped_reason.as_deref().is_some_and(|r| r.starts_with("its guards are no ordinary enemies")) {
                continue;
            }
            let b: Vec<String> = blockers(g, dg, d, &rules);
            if dg.evidence.as_deref() == Some(ed::TRACE_ONLY) {
                trace.push(&dg.id);
            }
            if dg.guards_can_be_swapped {
                on += 1;
                if !b.is_empty() {
                    held.push(format!("{}: {}", dg.id, b.join("; ")));
                }
                continue;
            }
            off += 1;
            let want: Option<String> = Some(format!("{}{}", ed::NEEDS_FIXING, b.join("; ")));
            if b.is_empty() || dg.guards_cannot_be_swapped_reason != want {
                wrong.push(format!("{}: has {:?}, the blockers say {want:?}", dg.id, dg.guards_cannot_be_swapped_reason));
            }
        }
        println!("REAL GATES {on} on, {off} off; trace only {}: {trace:?}", trace.len());
        assert!(held.is_empty(), "on with a blocker: {held:#?}");
        assert!(wrong.is_empty(), "off with no blocker or with a reason that is not its blockers: {wrong:#?}");
        assert_eq!((on, off), (36, 37));
        assert_eq!(trace.len(), 12);
    }
}
