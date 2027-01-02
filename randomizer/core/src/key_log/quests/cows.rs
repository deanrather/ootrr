use crate::error::{Error as E, Res};
use crate::flow_extra::cows::{flag_of, LOCS, OTHER};
use crate::key_log::any_of::AnyOf;
use crate::key_log::content::Plan;
use crate::key_log::quest::{Objective, Quest, Task};
use crate::key_log::tally::{goal_name, tag, Tally};

const ID: &str = "OOTRR_Cows";
const HAS_OCARINA: &str = "OOTRR_HasOcarina_Exp";
const OCARINAS: [&str; 2] = ["IsGet.Item_Ocarina_Fairy", "IsGet.Item_Ocarina_Time"];
const UNLOCK: &str = "OOTRR_Cows_Unlock_Exp";
const EPONA_SONG: &str = "IsGet.Item_Melody_EponaSong";

fn in_play(p: &Plan) -> Res<Vec<String>> {
    let near: &[&str] = if p.cows { &LOCS } else { &[] };
    let other: &[&str] = if p.cows_other { &OTHER } else { &[] };
    near.iter().chain(other).map(|c| flag_of(c).ok_or_else(|| E::Msg(format!("key log: {c} has no flag")))).collect()
}

pub fn quests(p: &Plan) -> Res<Vec<Quest>> {
    let flags: Vec<String> = in_play(p)?;
    if flags.is_empty() {
        return Ok(Vec::new());
    }
    let n: u16 = u16::try_from(flags.len()).map_err(|_| E::Format("key log: too many cows"))?;
    let t: Tally = Tally { name: "Cows".to_string(), flags, goal: Some(n) };
    let task: Task = Task::Counter { done: goal_name(&t), text: format!("Cows: {} of {n}", tag(&t)?) };
    Ok(vec![Quest {
        id: ID.to_string(),
        name: "Cows".to_string(),
        description: "Cows across Hyrule have more than milk to share.".to_string(),
        heading: None,
        intro: false,
        unlock: Some(UNLOCK.to_string()),
        done_override: None,
        tallies: vec![t],
        any: vec![AnyOf::new(HAS_OCARINA, &OCARINAS), AnyOf::all(UNLOCK, &[HAS_OCARINA, EPONA_SONG])],
        least: Vec::new(),
        objectives: vec![Objective { id: format!("{ID}_Objective"), name: "Friendly Cows".to_string(), heading: None, tasks: vec![task] }],
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flags::hash_name;
    use crate::key_log::added_hashes;
    use crate::key_log::card::{number_tag, Card, Kind, Line, Rule};
    use crate::key_log::content::cards;
    use crate::key_log::quest::lower;

    const NEAR: [&str; 2] = ["27", "28"];
    const FAR: [&str; 6] = ["23", "29", "30", "24", "25", "26"];

    #[test]
    fn feat_cows_counts_only_the_cows_in_play_and_is_done_with_all_of_them() {
        for (cows, cows_other, want) in [(true, false, NEAR.to_vec()), (false, true, FAR.to_vec()), (true, true, [NEAR.as_slice(), FAR.as_slice()].concat())] {
            let v: Vec<Card> = lower(&quests(&Plan { cows, cows_other, ..Plan::default() }).unwrap()).unwrap();
            let [c] = v.as_slice() else { panic!("{} cards", v.len()) };
            assert_eq!((c.id.as_str(), c.kind, c.title.as_str(), c.heading.as_str(), c.intro), ("OOTRR_Cows", Kind::Single, "Cows", "Friendly Cows", false));
            assert_eq!(c.body, "Cows across Hyrule have more than milk to share.");
            assert_eq!(c.unlock.as_deref(), Some("OOTRR_Cows_Unlock_Exp"));
            assert_eq!(c.any, [AnyOf::new("OOTRR_HasOcarina_Exp", &["IsGet.Item_Ocarina_Fairy", "IsGet.Item_Ocarina_Time"]), AnyOf::all("OOTRR_Cows_Unlock_Exp", &["OOTRR_HasOcarina_Exp", "IsGet.Item_Melody_EponaSong"])]);
            let n: usize = want.len();
            assert_eq!(c.lines, [Line::Shown(format!("Cows: {} of {n}", number_tag("OOTRR_Tally_Cows").unwrap()))]);
            let flags: Vec<String> = want.iter().map(|x| format!("HavePlayedEvent.Dm_StaffCredit_00{x}")).collect();
            assert_eq!(c.tallies, [Tally { name: "Cows".to_string(), flags, goal: Some(n as u16) }]);
            assert_eq!(c.done, Rule::all([("OOTRR_Tally_Cows_Goal_Exp".to_string(), true)]));
        }
    }

    #[test]
    fn no_cow_in_play_adds_no_card_flag_or_text() {
        let p: Plan = Plan::default();
        assert!(quests(&p).unwrap().is_empty());
        let v: Vec<Card> = cards(&p).unwrap();
        assert!(!v.iter().any(|c| c.id.contains("Cows") || c.labels().iter().any(|(_, t)| t.contains("Cow"))));
        let added: Vec<u32> = added_hashes(&v);
        for name in ["Step_OOTRR_Cows", "OOTRR_Tally_Cows", "OOTRR_Tally_Cows_Goal_Exp", "OOTRR_Done_OOTRR_Cows_Exp"] {
            assert!(!added.contains(&hash_name(name)), "{name}");
        }
    }
}
