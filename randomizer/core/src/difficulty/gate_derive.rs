use crate::difficulty::enemy_data::{self as ed, Gate as Dg};
use crate::difficulty::gate_data::{self, Gate, Rule};
use crate::error::{Error as E, Res};

pub const ARROW: &str = " -> ";
pub const EVIDENCE: &str = "derived from data/gates.json: what the gate opens";

fn pair(s: &str, id: &str) -> Res<(String, String)> {
    s.split_once(ARROW).map(|(a, b)| (a.to_string(), b.to_string())).ok_or_else(|| E::Msg(format!("enemy gates: {id}: the way {s} is not written as region -> region")))
}

fn pairs(list: &[String], id: &str) -> Res<Vec<(String, String)>> {
    list.iter().map(|x| pair(x, id)).collect()
}

pub fn derived(id: &str, d: &Dg) -> Res<Rule> {
    Ok(Rule { id: id.to_string(), swap: true, locations: d.opens.locations.clone(), exits: pairs(&d.opens.exits, id)?, entries: pairs(&d.opens.entries, id)?, evidence: EVIDENCE.to_string() })
}

pub fn rules_with(gates: &[Gate], hand: &[Rule], data: &ed::Data) -> Res<Vec<Rule>> {
    let mut out: Vec<Rule> = hand.to_vec();
    for g in gates.iter().filter(|g| !hand.iter().any(|r| r.id == g.id)) {
        if let Some(d) = data.gate(&g.id) {
            out.push(derived(&g.id, d)?);
        }
    }
    Ok(out)
}

pub fn rules() -> Res<Vec<Rule>> {
    rules_with(&gate_data::catalog()?, &gate_data::rules()?, ed::data()?)
}

pub fn rules_for(every: bool) -> Res<Vec<Rule>> {
    if every { rules() } else { gate_data::rules() }
}

pub fn guards_nothing(r: &Rule) -> bool {
    r.locations.is_empty() && r.exits.is_empty() && r.entries.is_empty()
}

pub fn blank(r: &Rule) -> bool {
    r.evidence == EVIDENCE && guards_nothing(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_catalog_gate_gets_a_row_and_a_hand_row_wins_over_the_data() {
        let gates: Vec<Gate> = gate_data::catalog().unwrap();
        let hand: Vec<Rule> = gate_data::rules().unwrap();
        let all: Vec<Rule> = rules().unwrap();
        for g in &gates {
            assert_eq!(all.iter().filter(|r| r.id == g.id).count(), 1, "{}", g.id);
        }
        for h in &hand {
            assert_eq!(all.iter().find(|r| r.id == h.id), Some(h));
        }
        let made: Vec<&Rule> = all.iter().filter(|r| r.evidence == EVIDENCE).collect();
        let named: usize = made.iter().filter(|r| !guards_nothing(r)).count();
        println!("DERIVE {} catalog gates, {} hand rows, {} rows from gates.json ({named} name a location, exit or entry, {} name nothing)", gates.len(), hand.len(), made.len(), made.len() - named);
        assert_eq!(made.len() + hand.iter().filter(|h| gates.iter().any(|g| g.id == h.id)).count(), gates.len());
        assert!(made.iter().all(|r| r.swap));
        assert_eq!(rules_for(false).unwrap(), hand);
    }

    #[test]
    fn a_way_not_written_region_to_region_is_refused() {
        assert_eq!(pair("A -> B", "g").unwrap(), ("A".to_string(), "B".to_string()));
        assert!(pair("A to B", "g").unwrap_err().to_string().contains("region -> region"));
    }
}
