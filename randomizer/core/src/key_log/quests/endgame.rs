use crate::error::Res;
use crate::ganon_trials::{ALL_CLEAR, LEFT, NAMES, REMOVED};
use crate::key_log::at_least::AtLeast;
use crate::key_log::card::{number_tag, Rule};
use crate::key_log::content::Plan;
use crate::key_log::quest::{Objective, Quest, Task};
use crate::triforce::COUNTER;

const HUNT_ID: &str = "OOTRR_TriforceHunt";
const TRIALS_ID: &str = "OOTRR_GanonTrials";
const ENOUGH: &str = "OOTRR_Pieces_TriforceHunt_Goal_Exp";
const GANONDORF: &str = "HaveDefeatedEnemy_Enemy_DungeonBoss_Ganondorf";
const PIECES_BODY: &str = "Find all of the pieces to win.";
const GANON_BODY: &str = "Find all of the pieces and defeat Ganon to win.";
const TRIALS_BODY: &str = "Barriers of evil power protect Ganon's Tower.\nClear the trials to break them.";
const PER_OBJECTIVE: usize = 3;

fn triforce_hunt(goal: u16, ganon: bool) -> Res<Quest> {
    let mut tasks: Vec<Task> = vec![Task::Counter { done: Some(ENOUGH.to_string()), text: format!("Found: {}/{goal}", number_tag(COUNTER)?) }];
    if ganon {
        tasks.push(Task::Left { done: GANONDORF.to_string(), text: "Defeat Ganondorf".to_string() });
    }
    Ok(Quest {
        id: HUNT_ID.to_string(),
        name: "Triforce Hunt".to_string(),
        description: if ganon { GANON_BODY } else { PIECES_BODY }.to_string(),
        intro: false,
        heading_override: None,
        done_override: None,
        tally: None,
        any: Vec::new(),
        least: vec![AtLeast::new(ENOUGH, COUNTER, goal)],
        objectives: vec![Objective { id: format!("{HUNT_ID}_Objective"), name: "Triforce Pieces".to_string(), tasks }],
    })
}

fn trial(t: &str) -> Task {
    Task::Left { done: format!("{REMOVED}{t}"), text: format!("Clear the {t} Trial") }
}

fn ganon_trials() -> Res<Quest> {
    let objective = |ts: &[&str]| -> Objective { Objective { id: format!("{TRIALS_ID}_{}", ts.concat()), name: ts.join(", "), tasks: ts.iter().map(|t| trial(t)).collect() } };
    Ok(Quest {
        id: TRIALS_ID.to_string(),
        name: "Ganon's Trials".to_string(),
        description: TRIALS_BODY.to_string(),
        intro: false,
        heading_override: Some(format!("Barriers left: {}", number_tag(LEFT)?)),
        done_override: Rule::all([(ALL_CLEAR[0].to_string(), true)]),
        tally: None,
        any: Vec::new(),
        least: Vec::new(),
        objectives: NAMES.chunks(PER_OBJECTIVE).map(objective).collect(),
    })
}

pub fn quests(p: &Plan) -> Res<Vec<Quest>> {
    let hunt: Option<Quest> = p.triforce.map(|(goal, ganon)| triforce_hunt(goal, ganon)).transpose()?;
    let trials: Option<Quest> = (p.trials > 0).then(ganon_trials).transpose()?;
    Ok(hunt.into_iter().chain(trials).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flags::hash_name;
    use crate::key_log::added_hashes;
    use crate::key_log::card::{Card, Kind, Line, ALWAYS, NEVER};
    use crate::key_log::content::cards;
    use crate::key_log::quest::lower;
    use crate::settings::{Settings, Value};

    const PIECES: &str = "OOTRR_TriforcePieceNum";
    const BOSS: &str = "HaveDefeatedEnemy_Enemy_DungeonBoss_Ganondorf";
    const COUNT: &str = "InsideGanonCastle_Dungeon_Barrier_Count";

    fn plan(sets: &[(&str, Value)]) -> Plan {
        let mut s: Settings = Settings::default();
        for (k, v) in sets {
            s.set(k, v.clone()).unwrap();
        }
        let p: crate::slice::support::Plan = crate::slice::support::plan(&s).unwrap();
        Plan { triforce: p.triforce.as_ref().map(|h| (h.goal, h.ganon)), trials: p.trials.required, ..Plan::default() }
    }

    fn made(p: &Plan) -> Vec<Card> {
        lower(&quests(p).unwrap()).unwrap()
    }

    fn wants(flags: &[&str]) -> Option<Rule> {
        Rule::all(flags.iter().map(|f| (f.to_string(), true)))
    }

    fn hunt(ganon: bool) -> Card {
        let sets: [(&str, Value); 5] = [
            ("triforce_hunt", Value::Bool(true)),
            ("triforce_hunt_ganon", Value::Bool(ganon)),
            ("triforce_count_per_world", Value::Int(30)),
            ("triforce_goal_per_world", Value::Int(20)),
            ("skip_ganon_trials", Value::Bool(true)),
        ];
        let v: Vec<Card> = made(&plan(&sets));
        let [c] = v.as_slice() else { panic!("{} cards", v.len()) };
        assert_eq!((c.id.as_str(), c.kind, c.title.as_str(), c.heading.as_str()), ("OOTRR_TriforceHunt", Kind::Single, "Triforce Hunt", "Triforce Pieces"));
        assert_eq!(c.least, [AtLeast::new("OOTRR_Pieces_TriforceHunt_Goal_Exp", PIECES, 20)]);
        assert_eq!(c.ints().unwrap(), [PIECES]);
        c.clone()
    }

    #[test]
    fn feat_a_triforce_hunt_is_done_at_its_goal() {
        let c: Card = hunt(false);
        assert_eq!(c.body, "Find all of the pieces to win.");
        assert_eq!(c.lines, [Line::Shown(format!("Found: {}/20", number_tag(PIECES).unwrap()))]);
        assert_eq!(c.done, wants(&["OOTRR_Pieces_TriforceHunt_Goal_Exp"]));
    }

    #[test]
    fn feat_a_triforce_hunt_with_ganon_also_asks_for_his_defeat() {
        let c: Card = hunt(true);
        assert_eq!(c.body, "Find all of the pieces and defeat Ganon to win.");
        assert_eq!(c.lines, [Line::Shown(format!("Found: {}/20", number_tag(PIECES).unwrap())), Line::Left { done: BOSS.to_string(), text: "Defeat Ganondorf".to_string() }]);
        assert_eq!(c.gates(), [NEVER, BOSS, ALWAYS, ALWAYS, ALWAYS]);
        assert_eq!(c.done, wants(&["OOTRR_Pieces_TriforceHunt_Goal_Exp", BOSS]));
    }

    #[test]
    fn feat_ganons_trials_show_all_six_and_are_done_when_the_barriers_are_gone() {
        for n in [6, 4, 1] {
            let v: Vec<Card> = made(&plan(&[("trials", Value::Int(n))]));
            let got: Vec<(&str, Kind, &str)> = v.iter().map(|c| (c.id.as_str(), c.kind, c.title.as_str())).collect();
            let want: [(&str, Kind, &str); 3] = [
                ("OOTRR_GanonTrials", Kind::Header, "Ganon's Trials"),
                ("OOTRR_GanonTrials_ForestFireWater", Kind::Child, "Forest, Fire, Water"),
                ("OOTRR_GanonTrials_ShadowSpiritLight", Kind::Child, "Shadow, Spirit, Light"),
            ];
            assert_eq!(got, want);
            assert!(v.iter().all(|c| c.body == "Barriers of evil power protect Ganon's Tower.\nClear the trials to break them."));
            assert_eq!(v[0].heading, format!("Barriers left: {}", number_tag(COUNT).unwrap()));
            assert_eq!(v[0].ints().unwrap(), [COUNT]);
            assert_eq!(v[0].done, wants(&["InsideGanonCastle_IsAllBarrierClear"]));
            for (c, trials) in v[1..].iter().zip([["Forest", "Fire", "Water"], ["Shadow", "Spirit", "Light"]]) {
                let flags: [String; 3] = trials.map(|t| format!("InsideGanonCastle_Dungeon_BarrierRemove_{t}"));
                let lines: Vec<Line> = trials.iter().zip(&flags).map(|(t, f)| Line::Left { done: f.clone(), text: format!("Clear the {t} Trial") }).collect();
                assert_eq!((&c.heading, &c.lines), (&c.title, &lines));
                assert_eq!(c.done, wants(&flags.each_ref().map(String::as_str)));
            }
        }
    }

    #[test]
    fn no_hunt_and_skipped_or_zero_trials_add_no_card_or_flag() {
        for sets in [[("skip_ganon_trials", Value::Bool(true)), ("trials", Value::Int(6))], [("skip_ganon_trials", Value::Bool(false)), ("trials", Value::Int(0))]] {
            let p: Plan = plan(&sets);
            assert!(quests(&p).unwrap().is_empty(), "{p:?}");
            let v: Vec<Card> = cards(&p).unwrap();
            assert!(!v.iter().any(|c| c.id.contains("Triforce") || c.id.contains("Trials")), "{p:?}");
            let added: Vec<u32> = added_hashes(&v);
            for name in ["Step_OOTRR_TriforceHunt", "Step_OOTRR_GanonTrials", "OOTRR_Pieces_TriforceHunt_Goal_Exp", "OOTRR_Done_OOTRR_GanonTrials_Exp"] {
                assert!(!added.contains(&hash_name(name)), "{name}");
            }
        }
    }
}
