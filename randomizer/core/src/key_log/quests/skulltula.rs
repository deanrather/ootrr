use crate::error::Res;
use crate::key_log::card::number_tag;
use crate::key_log::content::Plan;
use crate::key_log::quest::{Objective, Quest, Task};
use crate::skull_dad::{REWARDS, TOKENS};

const ID: &str = "OOTRR_SkulltulasCurse";

pub fn quests(_: &Plan) -> Res<Vec<Quest>> {
    let claim = |(n, flag): &(i32, &str)| -> Task { Task::Left { done: flag.to_string(), text: format!("Claim the reward for {n} Tokens") } };
    Ok(vec![Quest {
        id: ID.to_string(),
        name: "Skulltula's Curse".to_string(),
        description: "A family in Kakariko Village suffers under a dark curse.\nGold Skulltula Tokens are the only way to break it.".to_string(),
        heading: None,
        intro: false,
        unlock: Some("GatheringTokenGold_FirstTalk".to_string()),
        done_override: None,
        tallies: Vec::new(),
        any: Vec::new(),
        least: Vec::new(),
        objectives: vec![Objective { id: format!("{ID}_Objective"), name: format!("Tokens: {} of 100", number_tag(TOKENS)?), heading: None, tasks: REWARDS.iter().map(claim).collect() }],
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key_log::card::{Card, Kind, Line, Rule};
    use crate::key_log::quest::lower;

    const COUNT: &str = "PouchData.Item_Token_Gold.StockNum";
    const WANT: [(&str, &str); 5] = [
        ("KakarikoVillage_GatheringTokenGold_GetReward10", "Claim the reward for 10 Tokens"),
        ("KakarikoVillage_GatheringTokenGold_GetReward20", "Claim the reward for 20 Tokens"),
        ("KakarikoVillage_GatheringTokenGold_GetReward30", "Claim the reward for 30 Tokens"),
        ("KakarikoVillage_GatheringTokenGold_GetReward40", "Claim the reward for 40 Tokens"),
        ("KakarikoVillage_GatheringTokenGold_GetReward50", "Claim the reward for 50 Tokens"),
    ];

    #[test]
    fn feat_skulltulas_curse_counts_tokens_and_is_done_with_the_five_rewards() {
        let v: Vec<Card> = lower(&quests(&Plan::default()).unwrap()).unwrap();
        let [c] = v.as_slice() else { panic!("{} cards", v.len()) };
        assert_eq!((c.id.as_str(), c.kind, c.title.as_str(), c.intro), ("OOTRR_SkulltulasCurse", Kind::Single, "Skulltula's Curse", false));
        assert_eq!(c.body, "A family in Kakariko Village suffers under a dark curse.\nGold Skulltula Tokens are the only way to break it.");
        assert_eq!(c.unlock.as_deref(), Some("GatheringTokenGold_FirstTalk"));
        assert_eq!(c.heading, format!("Tokens: {} of 100", number_tag(COUNT).unwrap()));
        assert_eq!(c.ints().unwrap(), [COUNT]);
        assert_eq!(c.lines, WANT.map(|(f, t)| Line::Left { done: f.to_string(), text: t.to_string() }));
        assert_eq!((c.slots().len(), c.gates()), (5, WANT.map(|w| w.0.to_string()).to_vec()));
        assert_eq!(c.done, Rule::all(WANT.map(|(f, _)| (f.to_string(), true))));
    }
}
