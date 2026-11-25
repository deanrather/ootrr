use crate::difficulty::gate_data::{self, Gate, Rule, COUNTER};
use crate::difficulty::gate_kills::{self, Kill};
use crate::difficulty::gate_rewire;
use crate::difficulty::horde;
use crate::error::Res;
use crate::rng::Rng;

pub const SALT: &str = "enemy-randomizer-gates";
pub const SHARE: u64 = 80;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub gate: String,
    pub map: String,
    pub room: Option<i32>,
    pub hash: u64,
    pub from: String,
    pub to: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Term {
    pub gate: String,
    pub term: String,
    pub locations: Vec<String>,
    pub exits: Vec<(String, String)>,
}

pub fn open<'a>(gates: &'a [Gate], rules: &'a [Rule]) -> Vec<(&'a Gate, &'a Rule)> {
    rules.iter().filter(|r| r.swap && !gate_kills::KEPT_ROOMS.iter().any(|k| k.0 == r.id)).filter_map(|r| gates.iter().find(|g| g.id == r.id).map(|g| (g, r))).filter(|(g, _)| g.mech == COUNTER && !g.boss && g.foes.iter().filter(|f| f.counted).all(|f| f.node == gate_kills::SAFE_NODE || gate_rewire::covers(&g.id, &f.node))).collect()
}

pub fn leavable(g: &Gate, r: &Rule, navi: bool) -> bool {
    !g.locking || !r.entries.is_empty() || navi
}

pub fn plan_of(gates: &[Gate], rules: &[Rule], seed: &str, share: u64, navi: bool) -> Vec<Change> {
    let mut out: Vec<Change> = Vec::new();
    for (g, r) in open(gates, rules) {
        let free: bool = leavable(g, r, navi);
        let mut grown: bool = false;
        for f in g.foes.iter().filter(|f| f.counted) {
            let mut rng: Rng = Rng::from_text(&format!("{seed}|{SALT}|{}|{:x}", g.map, f.hash));
            if rng.below(100) >= share {
                continue;
            }
            let old: Option<&Kill> = gate_kills::of(&f.kind);
            let small: bool = !horde::big(&f.kind);
            let opts: Vec<&Kill> = f.options.iter().filter_map(|o| gate_kills::of(o)).filter(|k| k.place && (free || old.is_some_and(|o| gate_kills::covers(o, k))) && !(grown && small && horde::big(k.gyaml))).collect();
            if opts.is_empty() {
                continue;
            }
            let to: &Kill = opts[rng.below(opts.len() as u64) as usize];
            grown |= small && horde::big(to.gyaml);
            out.push(Change { gate: g.id.clone(), map: g.map.clone(), room: g.room, hash: f.hash, from: f.kind.clone(), to: to.gyaml.to_string() });
        }
    }
    out
}

pub fn plan(seed: &str, navi: bool) -> Res<Vec<Change>> {
    Ok(plan_of(&gate_data::catalog()?, &gate_data::rules()?, seed, SHARE, navi))
}

pub fn terms_of(rules: &[Rule], changes: &[Change]) -> Vec<Term> {
    let mut out: Vec<Term> = Vec::new();
    for r in rules {
        let kinds: Vec<&str> = changes.iter().filter(|c| c.gate == r.id).map(|c| c.to.as_str()).collect();
        let Some(term) = gate_kills::term(&kinds) else {
            continue;
        };
        let mut exits: Vec<(String, String)> = r.exits.clone();
        exits.extend(r.entries.iter().cloned());
        out.push(Term { gate: r.id.clone(), term, locations: r.locations.clone(), exits });
    }
    out
}

pub fn terms(changes: &[Change]) -> Res<Vec<Term>> {
    Ok(terms_of(&gate_data::rules()?, changes))
}

fn plain(g: &str) -> &str {
    g.strip_prefix("Enemy_").unwrap_or(g)
}

pub fn summary(changes: &[Change]) -> String {
    let mut gates: Vec<&str> = changes.iter().map(|c| c.gate.as_str()).collect();
    gates.dedup();
    let rows: Vec<String> = gates
        .iter()
        .map(|g| {
            let list: Vec<String> = changes.iter().filter(|c| c.gate == *g).map(|c| format!("{} -> {}", plain(&c.from), plain(&c.to))).collect();
            let kinds: Vec<&str> = changes.iter().filter(|c| c.gate == *g).map(|c| c.to.as_str()).collect();
            format!("{g}: {} (the logic asks for {})", list.join(", "), gate_kills::term(&kinds).unwrap_or_default())
        })
        .collect();
    format!("Enemy randomizer changed {} enemies in {} rooms that open when their enemies are beaten: {}.", changes.len(), gates.len(), rows.join("; "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::gate_data::Foe;

    fn foe(h: u64, kind: &str, counted: bool, options: &[&str]) -> Foe {
        Foe { hash: h, kind: kind.to_string(), counted, node: "ActorLogicSimpleActor".to_string(), options: options.iter().map(|s| s.to_string()).collect() }
    }

    fn gate(id: &str, mech: &str, locking: bool, foes: Vec<Foe>) -> Gate {
        Gate { id: id.to_string(), map: "Map".to_string(), room: Some(1), mech: mech.to_string(), boss: false, locking, drives: vec!["Obj_SwitchShutter".to_string()], chests: Vec::new(), foes }
    }

    fn rule(id: &str, swap: bool, entries: &[(&str, &str)]) -> Rule {
        Rule { id: id.to_string(), swap, locations: vec!["A Chest".to_string()], exits: vec![("A".to_string(), "B".to_string())], entries: entries.iter().map(|e| (e.0.to_string(), e.1.to_string())).collect(), evidence: "test".to_string() }
    }

    const ALL: &[&str] = &["Enemy_Wolfos", "Enemy_ReDead", "Enemy_Tektite_Red", "Enemy_Bubble_Green", "Enemy_TorchSlug"];

    #[test]
    fn only_counted_enemies_of_reviewed_counter_gates_change_and_the_count_stays() {
        let foes = || -> Vec<Foe> { (0..10).map(|i| foe(100 + i, "Enemy_Stalfos", i != 9, ALL)).collect() };
        let gates: Vec<Gate> = vec![gate("a", COUNTER, false, foes()), gate("b", "counter+typed", false, foes()), gate("c", "typed", false, foes()), gate("d", COUNTER, false, foes()), Gate { boss: true, ..gate("e", COUNTER, false, foes()) }];
        let rules: Vec<Rule> = vec![rule("a", true, &[]), rule("b", true, &[]), rule("c", true, &[]), rule("d", false, &[]), rule("e", true, &[])];
        let got: Vec<Change> = plan_of(&gates, &rules, "seed", 100, false);
        assert_eq!(got.len(), 9);
        assert!(got.iter().all(|c| c.gate == "a" && c.hash != 109 && c.from == "Enemy_Stalfos" && ALL.contains(&c.to.as_str())));
        assert_eq!(got, plan_of(&gates, &rules, "seed", 100, false));
        assert_ne!(got, plan_of(&gates, &rules, "other", 100, false));
        assert!(plan_of(&gates, &rules, "seed", 0, false).is_empty());
        let part: usize = (0..40).map(|i| plan_of(&gates, &rules, &format!("s{i}"), SHARE, false).len()).sum();
        assert!((250..330).contains(&part), "{part}");
        let small: Vec<Gate> = vec![gate("a", COUNTER, false, (0..10).map(|i| foe(100 + i, "Enemy_TorchSlug", true, ALL)).collect())];
        for s in ["a", "b", "c", "d"] {
            let p: Vec<Change> = plan_of(&small, &rules, s, 100, false);
            assert!(p.iter().filter(|c| horde::big(&c.to)).count() <= 1, "{p:?}");
        }
    }

    #[test]
    fn a_room_whose_counted_enemies_sit_on_another_node_class_changes_only_with_a_rewire_row() {
        let mut odd: Vec<Foe> = (0..4).map(|i| foe(200 + i, "Enemy_Stalfos", true, ALL)).collect();
        odd[1].node = "ActorLogicSimpleEnemy".to_string();
        let gates: Vec<Gate> = vec![gate("a", COUNTER, false, odd), gate("b", COUNTER, false, (0..4).map(|i| foe(300 + i, "Enemy_Stalfos", true, ALL)).collect())];
        let rules: Vec<Rule> = vec![rule("a", true, &[]), rule("b", true, &[])];
        assert_eq!(open(&gates, &rules).iter().map(|(g, _)| g.id.as_str()).collect::<Vec<&str>>(), vec!["b"]);
        let real: Vec<Gate> = gate_data::catalog().unwrap();
        let rs: Vec<Rule> = gate_data::rules().unwrap();
        for (g, _) in open(&real, &rs) {
            assert!(g.foes.iter().filter(|f| f.counted).all(|f| f.node == gate_kills::SAFE_NODE || gate_rewire::covers(&g.id, &f.node)), "{}", g.id);
        }
        let g22: &Gate = real.iter().find(|g| g.id == "InsideGanonCastle/InsideGanonCastle_Level_Room_22_Prefab_f5f8").unwrap();
        assert!(g22.foes.iter().any(|f| f.counted && f.node != gate_kills::SAFE_NODE), "room 22 is the case seen in the game");
        assert!(open(&real, &rs).iter().any(|(g, _)| g.id == g22.id), "room 22 opens through its rewire row");
        let bare: Vec<Gate> = vec![Gate { id: "b".to_string(), ..g22.clone() }];
        assert!(open(&bare, &[rule("b", true, &[])]).is_empty(), "the same room without a rewire row stays shut");
    }

    #[test]
    fn a_room_that_locks_and_cannot_be_gated_only_takes_kinds_no_harder_than_its_own() {
        let stingers = |locking: bool| -> Vec<Gate> { vec![gate("a", COUNTER, locking, (0..12).map(|i| foe(200 + i, "Enemy_Stinger", true, ALL)).collect())] };
        for s in ["a", "b", "c", "d", "e"] {
            let shut: Vec<Change> = plan_of(&stingers(true), &[rule("a", true, &[])], s, 100, false);
            assert!(!shut.is_empty() && shut.iter().all(|c| c.to == "Enemy_Tektite_Red"), "{shut:?}");
            let gated: Vec<Change> = plan_of(&stingers(true), &[rule("a", true, &[("A", "B")])], s, 100, false);
            let open: Vec<Change> = plan_of(&stingers(false), &[rule("a", true, &[])], s, 100, false);
            let navi: Vec<Change> = plan_of(&stingers(true), &[rule("a", true, &[])], s, 100, true);
            assert_eq!(navi, open);
            assert_eq!(gated.len(), 12);
            assert_eq!(open.len(), 12);
        }
        let kinds: std::collections::BTreeSet<String> = (0..8).flat_map(|i| plan_of(&stingers(false), &[rule("a", true, &[])], &format!("k{i}"), 100, false)).map(|c| c.to).collect();
        assert!(kinds.len() >= 3, "{kinds:?}");
        let unknown: Vec<Gate> = vec![gate("a", COUNTER, true, vec![foe(1, "Enemy_Anubis", true, ALL)])];
        assert!(plan_of(&unknown, &[rule("a", true, &[])], "s", 100, false).is_empty());
    }

    #[test]
    fn terms_name_each_new_kind_once_and_cover_locations_exits_and_entries() {
        let rules: Vec<Rule> = vec![rule("a", true, &[("In", "Room")]), rule("b", true, &[])];
        let ch = |g: &str, to: &str| -> Change { Change { gate: g.to_string(), map: "Map".to_string(), room: Some(1), hash: 1, from: "Enemy_Stalfos".to_string(), to: to.to_string() } };
        let t: Vec<Term> = terms_of(&rules, &[ch("a", "Enemy_Wolfos"), ch("a", "Enemy_ReDead"), ch("a", "Enemy_Wolfos")]);
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].term, "kill_redead and kill_wolfos");
        assert_eq!(t[0].locations, vec!["A Chest".to_string()]);
        assert_eq!(t[0].exits, vec![("A".to_string(), "B".to_string()), ("In".to_string(), "Room".to_string())]);
        let s: String = summary(&[ch("a", "Enemy_Wolfos"), ch("a", "Enemy_ReDead")]);
        assert!(s.contains("2 enemies in 1 rooms") && s.contains("Stalfos -> Wolfos") && s.contains("kill_redead and kill_wolfos"), "{s}");
    }

    #[test]
    fn bosses_and_minibosses_are_never_changed_and_never_placed_in_200_seeds() {
        let gates: Vec<Gate> = gate_data::catalog().unwrap();
        let rules: Vec<Rule> = gate_data::rules().unwrap();
        let bosses: usize = gates.iter().filter(|g| g.boss).count();
        assert!(bosses >= 30, "{bosses}");
        assert!(open(&gates, &rules).iter().all(|(g, _)| !g.boss));
        let big: &[&str] = &[crate::difficulty::swap::BOSS, crate::difficulty::swap::MINIBOSS, "Enemy_Stalfos", "Enemy_Dinolfos", "Enemy_IronKnuckle"];
        for g in gate_kills::pool() {
            assert!(!big.iter().any(|b| g.starts_with(b)), "{g} may be placed");
        }
        let mut n: usize = 0;
        for i in 0..400 {
            for c in plan_of(&gates, &rules, &format!("boss{}", i / 2), SHARE, i % 2 == 0) {
                let g: &Gate = gates.iter().find(|g| g.id == c.gate).unwrap();
                assert!(!g.boss && !c.from.starts_with(crate::difficulty::swap::BOSS) && !c.from.starts_with(crate::difficulty::swap::MINIBOSS), "{c:?}");
                assert!(!big.iter().any(|b| c.to.starts_with(b)), "{c:?}");
                n += 1;
            }
        }
        println!("{bosses} boss or miniboss groups in the catalog, none changed; {n} changes over 200 seeds, none to a boss or miniboss kind");
        assert!(n > 200);
    }

    #[test]
    fn every_reviewed_gate_guards_something_and_no_kind_outside_the_kill_table_is_placed_in_200_seeds() {
        let gates: Vec<Gate> = gate_data::catalog().unwrap();
        let rules: Vec<Rule> = gate_data::rules().unwrap();
        let live: Vec<(&Gate, &Rule)> = open(&gates, &rules);
        assert!(live.len() >= 5, "{}", live.len());
        for (g, r) in &live {
            assert!(!r.locations.is_empty() || !r.exits.is_empty(), "{}", g.id);
            for c in &g.chests {
                assert!(r.locations.contains(c), "{}: the chest {c} is joined to the gate but not guarded", g.id);
            }
            assert!(horde::wanted(&g.map) && !gate_kills::KEPT_ROOMS.iter().any(|k| k.0 == g.id), "{}", g.id);
        }
        for r in rules.iter().filter(|r| r.swap) {
            assert!(live.iter().any(|(_, x)| x.id == r.id), "{} is marked for swapping but is not a plain counter gate", r.id);
        }
        let mut total: usize = 0;
        let mut kinds: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
        let mut rooms: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for i in 0..400 {
            let navi: bool = i % 2 == 0;
            let p: Vec<Change> = plan_of(&gates, &rules, &format!("seed{}", i / 2), SHARE, navi);
            for c in &p {
                let k: &Kill = gate_kills::of(&c.to).unwrap();
                let g: &Gate = gates.iter().find(|g| g.id == c.gate).unwrap();
                let f: &Foe = g.foes.iter().find(|f| f.hash == c.hash).unwrap();
                assert!(k.place && f.counted && f.kind == c.from && f.options.contains(&c.to), "{c:?}");
                assert!(!gate_kills::never(&c.to) && !horde::NEVER.iter().any(|n| c.to.starts_with(n)), "{c:?}");
                let r: &Rule = rules.iter().find(|r| r.id == c.gate).unwrap();
                if !leavable(g, r, navi) {
                    assert!(gate_kills::covers(gate_kills::of(&c.from).unwrap(), k), "{c:?}");
                }
                *kinds.entry(c.to.clone()).or_insert(0) += 1;
                rooms.insert(c.gate.clone());
            }
            assert_eq!(terms_of(&rules, &p).len(), p.iter().map(|c| c.gate.as_str()).collect::<std::collections::BTreeSet<&str>>().len());
            total += p.len();
        }
        println!("200 seeds, with and without Return with Navi: {total} gate enemies changed in {} of {} reviewed rooms; kinds {kinds:?}", rooms.len(), live.len());
        assert!(total > 200);
    }
}
