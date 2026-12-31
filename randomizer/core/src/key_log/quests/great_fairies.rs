use crate::error::Res;
use crate::key_log::content::Plan;
use crate::key_log::quest::{Objective, Quest, Task};

const ID: &str = "OOTRR_GreatFairies";
const TASK: &str = "Visit the Great Fairy";
const FOUNTAINS: [(&str, &str); 6] = [
    ("Power", "Hyrule Castle"),
    ("Frore", "Zora's Fountain"),
    ("Din", "Death Mountain Trail"),
    ("Wisdom", "Death Mountain Crater"),
    ("Nayru", "Desert Colossus"),
    ("Courage", "Ganon's Castle"),
];

fn objective(fountain: &str, name: &str) -> Objective {
    let task: Task = Task::Left { done: format!("HavePlayedEvent.Dm_FairyFountain_{fountain}"), text: TASK.to_string() };
    Objective { id: format!("{ID}_{fountain}"), name: name.to_string(), tasks: vec![task] }
}

pub fn quests(_p: &Plan) -> Res<Vec<Quest>> {
    Ok(vec![Quest {
        id: ID.to_string(),
        name: "Great Fairies".to_string(),
        description: "Great Fairies wait in hidden fountains across Hyrule.\nSeek them out and receive their gifts.".to_string(),
        intro: false,
        heading_override: None,
        done_override: None,
        tally: None,
        any: Vec::new(),
        least: Vec::new(),
        objectives: FOUNTAINS.iter().map(|(f, n)| objective(f, n)).collect(),
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key_log::card::{Card, Kind, Line, Rule, ALWAYS};
    use crate::key_log::quest::lower;

    const WANT: [(&str, &str); 6] = [
        ("Hyrule Castle", "HavePlayedEvent.Dm_FairyFountain_Power"),
        ("Zora's Fountain", "HavePlayedEvent.Dm_FairyFountain_Frore"),
        ("Death Mountain Trail", "HavePlayedEvent.Dm_FairyFountain_Din"),
        ("Death Mountain Crater", "HavePlayedEvent.Dm_FairyFountain_Wisdom"),
        ("Desert Colossus", "HavePlayedEvent.Dm_FairyFountain_Nayru"),
        ("Ganon's Castle", "HavePlayedEvent.Dm_FairyFountain_Courage"),
    ];

    fn made() -> Vec<Card> {
        lower(&quests(&Plan::default()).unwrap()).unwrap()
    }

    #[test]
    fn feat_great_fairies_is_a_header_and_six_child_cards_with_the_text_of_the_spec() {
        let v: Vec<Card> = made();
        assert_eq!(v.len(), 7);
        assert!(v.iter().all(|c| c.body == "Great Fairies wait in hidden fountains across Hyrule.\nSeek them out and receive their gifts."));
        assert_eq!((v[0].kind, v[0].title.as_str(), v[0].heading.as_str()), (Kind::Header, "Great Fairies", "Select an objective below."));
        assert!(v[0].lines.is_empty());
        for (c, (name, flag)) in v[1..].iter().zip(WANT) {
            assert_eq!((c.kind, c.title.as_str(), c.heading.as_str()), (Kind::Child, name, name));
            assert_eq!(c.lines, [Line::Left { done: flag.to_string(), text: "Visit the Great Fairy".to_string() }]);
            assert!(c.shows_false(), "{name}");
            assert_eq!(c.gates(), [flag, ALWAYS, ALWAYS, ALWAYS, ALWAYS], "{name}");
        }
    }

    #[test]
    fn feat_a_visit_completes_its_objective_and_all_six_visits_complete_great_fairies() {
        let dones: Vec<Option<Rule>> = made().into_iter().map(|c| c.done).collect();
        let mut want: Vec<Option<Rule>> = vec![Rule::all(WANT.map(|(_, f)| (f.to_string(), true)))];
        want.extend(WANT.map(|(_, f)| Rule::all([(f.to_string(), true)])));
        assert_eq!(dones, want);
    }
}
