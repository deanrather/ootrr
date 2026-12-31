use crate::error::Res;
use crate::key_log::any_of::AnyOf;
use crate::key_log::content::Plan;
use crate::key_log::quest::{Objective, Quest, Task};
use crate::open_world::trade_shuffle::hand_in::flag;

const ID: &str = "OOTRR_Trading";

const TRADES: [(&str, &str, &str, &str); 10] = [
    ("PocketCucco", "Talon", "Find the Pocket Cucco", "Show the Pocket Cucco to Talon"),
    ("CojiroCucco", "Grog", "Find Cojiro", "Show Cojiro to Grog"),
    ("OddMushroom", "Granny's Potion Shop", "Find the Odd Mushroom", "Give the Odd Mushroom to Granny"),
    ("OddPowder", "Fado", "Find the Odd Potion", "Give the Odd Potion to Fado"),
    ("PoacherSaw", "Master Carpenter", "Find the Poacher's Saw", "Give the Poacher's Saw to the carpenter"),
    ("BrokenSword", "Biggoron: Sword", "Find the Broken Goron's Sword", "Give the broken sword to Biggoron"),
    ("Prescription", "King Zora", "Find the Prescription", "Show the Prescription to King Zora"),
    ("EyeballFrog", "Lakeside Scientist", "Find the Eyeball Frog", "Give the Eyeball Frog to the scientist"),
    ("EyeDrop", "Biggoron: Eye Drops", "Find the World's Finest Eye Drops", "Give the Eye Drops to Biggoron"),
    ("ClaimCheck", "Biggoron: Claim Check", "Find the Claim Check", "Show the Claim Check to Biggoron"),
];

fn found(item: &str) -> String {
    format!("OOTRR_TradeFound_{item}_Exp")
}

fn objective((item, name, find, give): &(&str, &str, &str, &str)) -> Objective {
    let left = |done: String, text: &str| -> Task { Task::Left { done, text: text.to_string() } };
    Objective { id: format!("{ID}_{item}"), name: name.to_string(), tasks: vec![left(found(item), find), left(flag(item), give)] }
}

pub fn quests(p: &Plan) -> Res<Vec<Quest>> {
    if !p.adult_trade_shuffle {
        return Ok(Vec::new());
    }
    Ok(vec![Quest {
        id: ID.to_string(),
        name: "Trading".to_string(),
        description: "People all over Hyrule are waiting for something special.\nFind each item and bring it to the one who needs it.".to_string(),
        intro: false,
        heading_override: None,
        done_override: None,
        tally: None,
        any: TRADES.iter().map(|t| AnyOf::new(&found(t.0), &[&format!("IsGet.Item_{}", t.0), &flag(t.0)])).collect(),
        least: Vec::new(),
        objectives: TRADES.iter().map(objective).collect(),
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key_log::card::{Card, Kind, Line, Rule, LINE_CHARS, TITLE_CHARS};
    use crate::key_log::quest::lower;
    use crate::open_world::trade_shuffle::hand_in::flags;

    fn made(adult_trade_shuffle: bool) -> Vec<Card> {
        lower(&quests(&Plan { adult_trade_shuffle, ..Plan::default() }).unwrap()).unwrap()
    }

    #[test]
    fn feat_trading_is_a_header_and_ten_people_with_an_item_to_find_and_to_give() {
        let v: Vec<Card> = made(true);
        assert_eq!(v.len(), 11);
        assert!(v.iter().all(|c| !c.intro && c.body == "People all over Hyrule are waiting for something special.\nFind each item and bring it to the one who needs it."));
        assert_eq!((v[0].id.as_str(), v[0].kind, v[0].title.as_str(), v[0].heading.as_str()), ("OOTRR_Trading", Kind::Header, "Trading", "Select an objective below."));
        assert!(v[0].lines.is_empty());
        assert_eq!(TRADES.map(|t| flag(t.0)).as_slice(), flags());
        for (c, (item, name, find, give)) in v[1..].iter().zip(TRADES) {
            assert_eq!((c.kind, c.title.as_str(), c.heading.as_str()), (Kind::Child, name, name));
            assert!(name.chars().count() <= TITLE_CHARS && [find, give].iter().all(|t| t.chars().count() <= LINE_CHARS), "{name}");
            let (has, gave): (String, String) = (format!("OOTRR_TradeFound_{item}_Exp"), format!("OOTRR_TradeGiven_{item}"));
            assert_eq!(c.lines, [Line::Left { done: has.clone(), text: find.to_string() }, Line::Left { done: gave.clone(), text: give.to_string() }]);
            assert_eq!(c.done, Rule::all([(has, true), (gave, true)]), "{name}");
        }
        let all: Vec<(String, bool)> = v[1..].iter().flat_map(|c| c.done.clone().unwrap().wants).collect();
        assert_eq!(v[0].done, Rule::all(all));
    }

    #[test]
    fn without_the_trade_shuffle_there_is_no_trading_quest() {
        assert!(made(false).is_empty());
    }
}
