use crate::error::Res;
use crate::key_log::content::Plan;
use crate::key_log::quest::{Objective, Quest, Task};
use crate::key_log::tally::Tally;

const ID: &str = "OOTRR_GreatFairies";
const ALL: u16 = 6;
const FOUNTAINS: [&str; ALL as usize] = ["Power", "Frore", "Din", "Wisdom", "Nayru", "Courage"];

pub fn quests(_p: &Plan) -> Res<Vec<Quest>> {
    let t: Tally = Tally { name: "Fairies".to_string(), flags: FOUNTAINS.map(|f| format!("HavePlayedEvent.Dm_FairyFountain_{f}")).to_vec(), goal: Some(ALL) };
    let task: Task = Task::count("Blessings", &t, usize::from(ALL))?;
    Ok(vec![Quest {
        id: ID.to_string(),
        name: "Great Fairies".to_string(),
        description: "Great Fairies wait in hidden fountains across Hyrule.\nThe Hero may seek them out to receive their blessings.".to_string(),
        heading: None,
        intro: false,
        unlock: None,
        done_override: None,
        tallies: vec![t],
        any: Vec::new(),
        least: Vec::new(),
        objectives: vec![Objective { id: format!("{ID}_Objective"), name: "Great Fairy Fountains".to_string(), heading: None, tasks: vec![task] }],
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key_log::card::{number_tag, Card, Kind, Line, Rule};
    use crate::key_log::quest::lower;

    const VISITS: [&str; 6] = [
        "HavePlayedEvent.Dm_FairyFountain_Power",
        "HavePlayedEvent.Dm_FairyFountain_Frore",
        "HavePlayedEvent.Dm_FairyFountain_Din",
        "HavePlayedEvent.Dm_FairyFountain_Wisdom",
        "HavePlayedEvent.Dm_FairyFountain_Nayru",
        "HavePlayedEvent.Dm_FairyFountain_Courage",
    ];

    #[test]
    fn feat_great_fairies_is_one_card_done_at_six_blessings() {
        let v: Vec<Card> = lower(&quests(&Plan::default()).unwrap()).unwrap();
        let [c] = v.as_slice() else { panic!("{} cards", v.len()) };
        assert_eq!((c.id.as_str(), c.kind, c.title.as_str(), c.heading.as_str()), ("OOTRR_GreatFairies", Kind::Single, "Great Fairies", "Great Fairy Fountains"));
        assert_eq!(c.body, "Great Fairies wait in hidden fountains across Hyrule.\nThe Hero may seek them out to receive their blessings.");
        assert_eq!(c.lines, [Line::Shown(format!("Blessings: {} of 6", number_tag("OOTRR_Tally_Fairies").unwrap()))]);
        assert_eq!(c.tallies, [Tally { name: "Fairies".to_string(), flags: VISITS.map(str::to_string).to_vec(), goal: Some(6) }]);
        assert_eq!(c.done, Rule::all([("OOTRR_Tally_Fairies_Goal_Exp".to_string(), true)]));
    }
}
