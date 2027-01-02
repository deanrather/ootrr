use crate::boss_kills::{BARINADE, DODONGO};
use crate::door_gate::{Need, Opts};
use crate::error::Res;
use crate::key_log::any_of::AnyOf;
use crate::key_log::content::Plan;
use crate::key_log::quest::{Objective, Quest, Task};
use crate::key_log::visits::TEMPLE;

const ID: &str = "OOTRR_MasterSword";
const HAS_OCARINA: &str = "OOTRR_HasOcarina_Exp";
const OCARINAS: [&str; 2] = ["IsGet.Item_Ocarina_Fairy", "IsGet.Item_Ocarina_Time"];
const PLAY: [(&str, &str); 2] = [("Find an Ocarina", HAS_OCARINA), ("Learn the Song of Time", "IsGet.Item_Melody_TimeSong")];
const STONES: [(&str, &str); 3] = [
    ("Collect the Kokiri's Emerald", "IsGet.Item_Stone_Forest"),
    ("Collect the Goron's Ruby", "IsGet.Item_Stone_Fire"),
    ("Collect the Zora's Sapphire", "IsGet.Item_Stone_Water"),
];
const BOSSES: [(&str, &str); 2] = [("Collect the Goron's Ruby", DODONGO), ("Collect the Zora's Sapphire", BARINADE)];
const SWORD: [(&str, &str); 1] = [("Find the missing blade", "IsGet.Weapon_Sword_Master")];
const STONES_BODY: &str = "The Door of Time stands sealed within the Temple of Time.\nAn ocarina, a sacred song, and three stones hold the key.";
const SONG_BODY: &str = "The Door of Time stands sealed within the Temple of Time.\nAn ocarina and a sacred song hold the key.";
const VANILLA_BODY: &str = "The Door of Time stands sealed within the Temple of Time.\nTrials across Hyrule hold the key to opening it.";
const OPEN_BODY: &str = "The pedestal behind the Door of Time stands empty.\nThe Hero must search Hyrule for what once rested there.";

fn quest(body: &str, heading: &str, tasks: &[(&str, &str)], any: Vec<AnyOf>) -> Quest {
    Quest {
        id: ID.to_string(),
        name: "Temple of Time".to_string(),
        description: body.to_string(),
        heading: None,
        intro: false,
        unlock: Some(TEMPLE.to_string()),
        done_override: None,
        tallies: Vec::new(),
        any,
        least: Vec::new(),
        objectives: vec![Objective {
            id: format!("{ID}_Objective"),
            name: heading.to_string(),
            heading: None,
            tasks: tasks.iter().map(|(text, done)| Task::Left { done: done.to_string(), text: text.to_string() }).collect(),
        }],
    }
}

fn closed(door: &Opts) -> Option<Quest> {
    let mut tasks: Vec<(&str, &str)> = Vec::new();
    let mut any: Vec<AnyOf> = Vec::new();
    if door.song {
        tasks.extend(PLAY);
        any.push(AnyOf::new(HAS_OCARINA, &OCARINAS));
    }
    let body: &str = match door.need {
        _ if door.only => SONG_BODY,
        Need::Stones => {
            tasks.extend(STONES);
            STONES_BODY
        }
        Need::Vanilla => {
            tasks.extend(BOSSES);
            VANILLA_BODY
        }
    };
    (!tasks.is_empty()).then(|| quest(body,"Open the Door of Time", &tasks, any))
}

pub fn quests(p: &Plan) -> Res<Vec<Quest>> {
    let made: Option<Quest> = if p.time_door.open {
        p.master_sword.then(|| quest(OPEN_BODY, "Search for the Blade", &SWORD, Vec::new()))
    } else {
        closed(&p.time_door)
    };
    Ok(made.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flags::hash_name;
    use crate::key_log::added_hashes;
    use crate::key_log::card::{Card, Kind, Line, Rule};
    use crate::key_log::content::cards;
    use crate::key_log::quest::lower;
    use crate::settings::{Settings, Value};

    const DOOR: &str = "The Door of Time stands sealed within the Temple of Time.\nAn ocarina, a sacred song, and three stones hold the key.";
    const SONG_DOOR: &str = "The Door of Time stands sealed within the Temple of Time.\nAn ocarina and a sacred song hold the key.";
    const TRIALS_DOOR: &str = "The Door of Time stands sealed within the Temple of Time.\nTrials across Hyrule hold the key to opening it.";
    const OCARINA: (&str, &str) = ("Find an Ocarina", "OOTRR_HasOcarina_Exp");
    const SONG: (&str, &str) = ("Learn the Song of Time", "IsGet.Item_Melody_TimeSong");
    const EMERALD: (&str, &str) = ("Collect the Kokiri's Emerald", "IsGet.Item_Stone_Forest");
    const RUBY: (&str, &str) = ("Collect the Goron's Ruby", "IsGet.Item_Stone_Fire");
    const SAPPHIRE: (&str, &str) = ("Collect the Zora's Sapphire", "IsGet.Item_Stone_Water");
    const DODONGO_TASK: (&str, &str) = ("Collect the Goron's Ruby", "OOTRR_DefeatedDodongo_Exp");
    const BARINADE_TASK: (&str, &str) = ("Collect the Zora's Sapphire", "OOTRR_DefeatedBarinade_Exp");

    fn plan(door: &str, song: bool, sword: bool) -> Plan {
        let mut s: Settings = Settings::default();
        s.set("door_of_time_condition", Value::s(door)).unwrap();
        s.set("door_of_time_song", Value::Bool(song)).unwrap();
        s.set("shuffle_master_sword", Value::Bool(sword)).unwrap();
        let p: crate::slice::support::Plan = crate::slice::support::plan(&s).unwrap();
        Plan { time_door: p.door, master_sword: p.master_sword, ..Plan::default() }
    }

    fn check(p: &Plan, body: &str, heading: &str, tasks: &[(&str, &str)]) {
        let v: Vec<Card> = lower(&quests(p).unwrap()).unwrap();
        let [c] = v.as_slice() else { panic!("{} cards", v.len()) };
        assert_eq!((c.kind, c.title.as_str(), c.body.as_str(), c.heading.as_str()), (Kind::Single, "Temple of Time", body, heading));
        assert_eq!(c.unlock.as_deref(), Some("OOTRR_Visited_TimeTemple"));
        assert_eq!(c.lines, tasks.iter().map(|(text, done)| Line::Left { done: done.to_string(), text: text.to_string() }).collect::<Vec<Line>>());
        assert_eq!(c.done, Rule::all(tasks.iter().map(|(_, done)| (done.to_string(), true))));
        let ocarina: usize = usize::from(tasks.contains(&OCARINA));
        assert_eq!(c.any, vec![AnyOf::new("OOTRR_HasOcarina_Exp", &["IsGet.Item_Ocarina_Fairy", "IsGet.Item_Ocarina_Time"]); ocarina]);
        assert_eq!(added_hashes(&v).iter().filter(|h| **h == hash_name("OOTRR_HasOcarina_Exp")).count(), ocarina);
    }

    #[test]
    fn feat_a_classic_door_asks_for_the_ocarina_the_song_and_the_three_stones() {
        check(&plan("stones", true, false), DOOR, "Open the Door of Time", &[OCARINA, SONG, EMERALD, RUBY, SAPPHIRE]);
    }

    #[test]
    fn feat_a_vanilla_door_asks_for_the_ocarina_the_song_and_the_two_bosses() {
        check(&plan("vanilla", true, false), TRIALS_DOOR, "Open the Door of Time", &[OCARINA, SONG, DODONGO_TASK, BARINADE_TASK]);
    }

    #[test]
    fn feat_a_song_only_door_asks_for_the_ocarina_and_the_song_whatever_the_song_toggle_says() {
        for song in [true, false] {
            check(&plan("song", song, false), SONG_DOOR, "Open the Door of Time", &[OCARINA, SONG]);
        }
    }

    #[test]
    fn feat_a_door_that_needs_no_song_leaves_out_the_ocarina_and_the_song() {
        check(&plan("stones", false, false), DOOR, "Open the Door of Time", &[EMERALD, RUBY, SAPPHIRE]);
        check(&plan("vanilla", false, false), TRIALS_DOOR, "Open the Door of Time", &[DODONGO_TASK, BARINADE_TASK]);
        let none: Opts = Opts { only: true, song: false, ..Opts::default() };
        assert!(quests(&Plan { time_door: none, ..Plan::default() }).unwrap().is_empty());
    }

    #[test]
    fn feat_an_open_door_with_the_sword_shuffled_asks_for_the_sword_only() {
        let body: &str = "The pedestal behind the Door of Time stands empty.\nThe Hero must search Hyrule for what once rested there.";
        check(&plan("open", true, true), body, "Search for the Blade", &[("Find the missing blade", "IsGet.Weapon_Sword_Master")]);
    }

    #[test]
    fn an_open_door_with_the_sword_in_its_pedestal_adds_no_card_flag_or_text() {
        let p: Plan = plan("open", true, false);
        assert!(quests(&p).unwrap().is_empty());
        let v: Vec<Card> = cards(&p).unwrap();
        assert!(!v.iter().any(|c| c.id.contains("MasterSword")));
        let added: Vec<u32> = added_hashes(&v);
        for name in ["Step_OOTRR_MasterSword", "OOTRR_Done_OOTRR_MasterSword_Exp", "OOTRR_HasOcarina_Exp"] {
            assert!(!added.contains(&hash_name(name)), "{name}");
        }
    }
}
