use crate::difficulty::enemy_data::{self as ed, Gate as Dg};
use crate::difficulty::gate_data::{self, Gate, Rule};
use crate::error::{Error as E, Res};

pub const ARROW: &str = " -> ";
pub const EVIDENCE: &str = "derived from data/gates.json: what the gate opens";
pub const GAME_REASONS: &[&str] = &[
    "IceCavern/IceCavern_Level_Room_04_Prefab_2b51",
    "ForestTemple/ForestTemple_Level_Room_13_Prefab_48cb",
    "BottomOfTheWell/BottomOfTheWell_Level_Room_06_Prefab_9f8c",
    "ShadowTemple/ShadowTemple_Level_Room_B1F_D_Prefab_8ce8",
    "SpiritTemple/SpiritTemple_Level_Room_25_Prefab_1804",
    "SpiritTemple/SpiritTemple_Level_Room_12_Prefab_036c",
];

fn pair(s: &str, id: &str) -> Res<(String, String)> {
    s.split_once(ARROW).map(|(a, b)| (a.to_string(), b.to_string())).ok_or_else(|| E::Msg(format!("enemy gates: {id}: the way {s} is not written as region -> region")))
}

fn pairs(list: &[String], id: &str) -> Res<Vec<(String, String)>> {
    list.iter().map(|x| pair(x, id)).collect()
}

pub fn derived(id: &str, d: &Dg) -> Res<Rule> {
    Ok(Rule { id: id.to_string(), swap: true, locations: d.opens.locations.clone(), exits: pairs(&d.opens.exits, id)?, entries: pairs(&d.opens.entries, id)?, evidence: EVIDENCE.to_string() })
}

pub fn stands(r: &Rule) -> bool {
    r.swap || GAME_REASONS.contains(&r.id.as_str())
}

pub fn rules_with(gates: &[Gate], hand: &[Rule], data: &ed::Data) -> Res<Vec<Rule>> {
    let mut out: Vec<Rule> = hand.iter().filter(|r| stands(r) || data.gate(&r.id).is_none()).cloned().collect();
    let held: Vec<String> = out.iter().map(|r| r.id.clone()).collect();
    for g in gates.iter().filter(|g| !held.contains(&g.id)) {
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
        let mut opened: Vec<&str> = Vec::new();
        for h in &hand {
            let got: &Rule = all.iter().find(|r| r.id == h.id).unwrap();
            if stands(h) {
                assert_eq!(got, h);
            } else {
                assert!(got.swap && got.evidence == EVIDENCE, "{}: a hand row that holds no reason about the game gives way to the data", h.id);
                opened.push(&h.id);
            }
        }
        for id in GAME_REASONS {
            assert!(hand.iter().any(|h| h.id == *id && !h.swap), "{id}");
        }
        let made: Vec<&Rule> = all.iter().filter(|r| r.evidence == EVIDENCE).collect();
        let named: usize = made.iter().filter(|r| !guards_nothing(r)).count();
        println!("DERIVE {} catalog gates, {} hand rows ({} give way: {opened:?}), {} rows from gates.json ({named} name a location, exit or entry, {} name nothing)", gates.len(), hand.len(), opened.len(), made.len(), made.len() - named);
        assert_eq!(opened.len(), 5);
        assert_eq!(made.len() + hand.iter().filter(|h| stands(h) && gates.iter().any(|g| g.id == h.id)).count(), gates.len());
        assert!(made.iter().all(|r| r.swap));
        assert_eq!(rules_for(false).unwrap(), hand);
    }

    #[test]
    fn a_way_not_written_region_to_region_is_refused() {
        assert_eq!(pair("A -> B", "g").unwrap(), ("A".to_string(), "B".to_string()));
        assert!(pair("A to B", "g").unwrap_err().to_string().contains("region -> region"));
    }
}
