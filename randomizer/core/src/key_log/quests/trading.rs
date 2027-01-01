use crate::error::Res;
use crate::key_log::any_of::AnyOf;
use crate::key_log::at_least::AtLeast;
use crate::key_log::card::unlock_exp;
use crate::key_log::content::Plan;
use crate::key_log::quest::{Objective, Quest, Task};
use crate::key_log::tally::{flag_name, Tally};
use crate::open_world::trade_shuffle::hand_in::{flag, flags};

const ID: &str = "OOTRR_Trading";
const ALL: u16 = 10;
const ITEMS: [&str; ALL as usize] = ["PocketCucco", "CojiroCucco", "OddMushroom", "OddPowder", "PoacherSaw", "BrokenSword", "Prescription", "EyeballFrog", "EyeDrop", "ClaimCheck"];

fn found(item: &str) -> String {
    format!("OOTRR_TradeFound_{item}_Exp")
}

pub fn quests(p: &Plan) -> Res<Vec<Quest>> {
    if !p.adult_trade_shuffle {
        return Ok(Vec::new());
    }
    let of: usize = usize::from(ALL);
    let seen: Tally = Tally { name: "TradeFound".to_string(), flags: ITEMS.map(found).to_vec(), goal: None };
    let given: Tally = Tally { name: "TradeGiven".to_string(), flags: flags(), goal: Some(ALL) };
    let tasks: Vec<Task> = vec![Task::count("Discovered", &seen, of)?, Task::count("Gifted", &given, of)?];
    Ok(vec![Quest {
        id: ID.to_string(),
        name: "Trading".to_string(),
        description: "Folks across Hyrule are searching for rare keepsakes.\nLink can pass each one along to the one who needs it.".to_string(),
        heading: None,
        intro: false,
        unlock: Some(unlock_exp(ID)),
        done_override: None,
        least: vec![AtLeast::new(&unlock_exp(ID), &flag_name(&seen), 1)],
        tallies: vec![seen, given],
        any: ITEMS.iter().map(|i| AnyOf::new(&found(i), &[&format!("IsGet.Item_{i}"), &flag(i)])).collect(),
        objectives: vec![Objective { id: format!("{ID}_Objective"), name: "Hyrule's Keepsakes".to_string(), heading: None, tasks }],
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key_log::card::{number_tag, Card, Kind, Line, Rule};
    use crate::key_log::quest::lower;

    fn made(adult_trade_shuffle: bool) -> Vec<Card> {
        lower(&quests(&Plan { adult_trade_shuffle, ..Plan::default() }).unwrap()).unwrap()
    }

    #[test]
    fn feat_trading_is_one_card_that_counts_items_discovered_and_gifted() {
        let v: Vec<Card> = made(true);
        let [c] = v.as_slice() else { panic!("{} cards", v.len()) };
        assert_eq!((c.id.as_str(), c.kind, c.title.as_str(), c.heading.as_str(), c.intro), ("OOTRR_Trading", Kind::Single, "Trading", "Hyrule's Keepsakes", false));
        assert_eq!(c.body, "Folks across Hyrule are searching for rare keepsakes.\nLink can pass each one along to the one who needs it.");
        let line = |what: &str, int: &str| -> Line { Line::Shown(format!("{what}: {} of 10", number_tag(int).unwrap())) };
        assert_eq!(c.lines, [line("Discovered", "OOTRR_Tally_TradeFound"), line("Gifted", "OOTRR_Tally_TradeGiven")]);
        assert_eq!(ITEMS.map(flag).as_slice(), flags());
        let [seen, given] = c.tallies.as_slice() else { panic!("{} tallies", c.tallies.len()) };
        assert_eq!((seen.name.as_str(), &seen.flags, seen.goal), ("TradeFound", &ITEMS.map(|i| format!("OOTRR_TradeFound_{i}_Exp")).to_vec(), None));
        assert_eq!((given.name.as_str(), &given.flags, given.goal), ("TradeGiven", &flags(), Some(10)));
        assert_eq!(c.done, Rule::all([("OOTRR_Tally_TradeGiven_Goal_Exp".to_string(), true)]));
    }

    #[test]
    fn without_the_trade_shuffle_there_is_no_trading_quest() {
        assert!(made(false).is_empty());
    }
}
