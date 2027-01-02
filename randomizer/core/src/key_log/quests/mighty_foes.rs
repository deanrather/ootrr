use crate::boss_kills::{BARINADE, BONGO, DODONGO, TWINROVA};
use crate::boss_souls::{Boss, BOSSES};
use crate::error::Res;
use crate::key_log::any_of::AnyOf;
use crate::key_log::content::Plan;
use crate::key_log::quest::{Objective, Quest, Task};

const ID: &str = "OOTRR_MightyFoes";
const VOLVAGIA: &str = "OOTRR_DefeatedVolvagia_Exp";
const VOLVAGIAS: [&str; 2] = ["HaveDefeatedEnemy_Enemy_DungeonBoss_Volvagia", "HaveDefeatedEnemy_Dm_Enemy_DungeonBoss_Volvagia"];
const DEFEATS: [&str; BOSSES.len()] = [
    "HaveDefeatedEnemy_Enemy_DungeonBoss_Gohma",
    DODONGO,
    BARINADE,
    "HaveDefeatedEnemy_Enemy_DungeonBoss_PhantomGanon",
    VOLVAGIA,
    "HaveDefeatedEnemy_Enemy_DungeonBoss_Morpha",
    BONGO,
    TWINROVA,
    "HaveDefeatedEnemy_Enemy_DungeonBoss_Ganondorf",
];

fn objective(b: &Boss, defeat: &str, soul: bool) -> Objective {
    let find: Option<Task> = soul.then(|| Task::Left { done: b.flag.to_string(), text: format!("Find {}'s Soul", b.name) });
    let fight: Task = Task::Left { done: defeat.to_string(), text: format!("Defeat {}", b.name) };
    Objective { id: format!("{ID}_{}", b.tag), name: b.name.to_string(), heading: None, tasks: find.into_iter().chain([fight]).collect() }
}

pub fn quests(p: &Plan) -> Res<Vec<Quest>> {
    Ok(vec![Quest {
        id: ID.to_string(),
        name: "Mighty Foes".to_string(),
        description: "Fearsome monsters lurk in the depths of Hyrule's dungeons.\nA true Hero may seek them out to test their mettle.".to_string(),
        heading: Some("Find and defeat each mighty foe".to_string()),
        intro: false,
        unlock: None,
        done_override: None,
        tallies: Vec::new(),
        any: vec![AnyOf::new(VOLVAGIA, &VOLVAGIAS)],
        least: Vec::new(),
        objectives: BOSSES.iter().zip(DEFEATS).map(|(b, f)| objective(b, f, p.souls.bosses().contains(b))).collect(),
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boss_souls::{Mode, MODES};
    use crate::key_log::card::{Card, Kind, Line, Rule, ALWAYS, BOX_SLOTS, TITLE_CHARS};
    use crate::key_log::quest::lower;

    const WANT: [(&str, &str, &str); 9] = [
        ("Queen Gohma", "Ootrr_BossSoul_Gohma", "HaveDefeatedEnemy_Enemy_DungeonBoss_Gohma"),
        ("King Dodongo", "Ootrr_BossSoul_Dodongo", "OOTRR_DefeatedDodongo_Exp"),
        ("Barinade", "Ootrr_BossSoul_Barinade", "OOTRR_DefeatedBarinade_Exp"),
        ("Phantom Ganon", "Ootrr_BossSoul_Phantom", "HaveDefeatedEnemy_Enemy_DungeonBoss_PhantomGanon"),
        ("Volvagia", "Ootrr_BossSoul_Volvagia", "OOTRR_DefeatedVolvagia_Exp"),
        ("Morpha", "Ootrr_BossSoul_Morpha", "HaveDefeatedEnemy_Enemy_DungeonBoss_Morpha"),
        ("Bongo Bongo", "Ootrr_BossSoul_Bongo", "OOTRR_DefeatedBongoBongo_Exp"),
        ("Twinrova", "Ootrr_BossSoul_Twinrova", "OOTRR_DefeatedTwinrova_Exp"),
        ("Ganondorf", "Ootrr_BossSoul_Ganon", "HaveDefeatedEnemy_Enemy_DungeonBoss_Ganondorf"),
    ];

    fn made(souls: Mode) -> Vec<Card> {
        lower(&quests(&Plan { souls, ..Plan::default() }).unwrap()).unwrap()
    }

    fn asks_soul(souls: Mode, i: usize) -> bool {
        match souls {
            Mode::Off => false,
            Mode::Dungeons => i < 8,
            Mode::Ganon => i == 8,
            Mode::All => true,
        }
    }

    fn flags(souls: Mode, i: usize) -> Vec<&'static str> {
        let (_, soul, defeat) = WANT[i];
        asks_soul(souls, i).then_some(soul).into_iter().chain([defeat]).collect()
    }

    fn rule(flags: &[&str]) -> Option<Rule> {
        Rule::all(flags.iter().map(|f| (f.to_string(), true)))
    }

    #[test]
    fn feat_mighty_foes_has_a_card_for_each_boss_and_a_soul_line_only_for_a_shuffled_soul() {
        for souls in MODES {
            let v: Vec<Card> = made(souls);
            assert_eq!(v.len(), 10, "{souls:?}");
            assert!(v.iter().all(|c| !c.intro && c.body == "Fearsome monsters lurk in the depths of Hyrule's dungeons.\nA true Hero may seek them out to test their mettle."));
            assert_eq!((v[0].id.as_str(), v[0].kind, v[0].title.as_str(), v[0].heading.as_str()), ("OOTRR_MightyFoes", Kind::Header, "Mighty Foes", "Find and defeat each mighty foe"));
            assert!(v[0].lines.is_empty());
            for (i, (c, (name, soul, defeat))) in v[1..].iter().zip(WANT).enumerate() {
                assert_eq!((c.kind, c.title.as_str(), c.heading.as_str()), (Kind::Child, name, name));
                assert!(name.len() <= TITLE_CHARS, "{name}");
                let mut lines: Vec<Line> = vec![Line::Left { done: defeat.to_string(), text: format!("Defeat {name}") }];
                if asks_soul(souls, i) {
                    lines.insert(0, Line::Left { done: soul.to_string(), text: format!("Find {name}'s Soul") });
                }
                assert_eq!(c.lines, lines, "{name} {souls:?}");
                let mut gates: Vec<&str> = flags(souls, i);
                gates.resize(BOX_SLOTS, ALWAYS);
                assert_eq!(c.gates(), gates, "{name} {souls:?}");
            }
        }
    }

    #[test]
    fn feat_each_boss_completes_with_its_own_tasks_and_mighty_foes_with_all_nine() {
        for souls in MODES {
            let dones: Vec<Option<Rule>> = made(souls).into_iter().map(|c| c.done).collect();
            let each: Vec<Vec<&str>> = (0..WANT.len()).map(|i| flags(souls, i)).collect();
            let mut want: Vec<Option<Rule>> = vec![rule(&each.concat())];
            want.extend(each.iter().map(|f| rule(f)));
            assert_eq!(dones, want, "{souls:?}");
        }
    }
}
