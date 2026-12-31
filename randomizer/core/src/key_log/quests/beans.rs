use crate::bean_gold::flag;
use crate::error::Res;
use crate::key_log::content::Plan;
use crate::key_log::quest::{Objective, Quest, Task};

const ID: &str = "OOTRR_Beans";

const SOILS: [(&str, u64, &str); 10] = [
    ("Kokiri Forest", 6092667454768667954, "KokiriForest"),
    ("Lost Woods Bridge", 176409868210268833, "LostWood01"),
    ("Lost Woods Theater", 5234955674857122897, "LostWood02"),
    ("Graveyard", 17500344509500247365, "Graveyard"),
    ("Death Mountain Trail", 18350441421271687772, "DeathMountainTrail"),
    ("Death Mountain Crater", 12044463103654268862, "DeathMountainCrater"),
    ("Zora's River", 17092212646454540992, "ZoraRiver"),
    ("Lake Hylia", 6833516270248855649, "LakeHylia"),
    ("Gerudo Valley", 10857724324414230743, "GerudoValley"),
    ("Desert Colossus", 14429198438059673734, "DesertColossus"),
];

fn objective((name, farm, patch): (&str, u64, &str)) -> Objective {
    let plant: Task = Task::Left { done: format!("IsPlantedMagicBean_SmallFarm.{farm}"), text: "Plant a Magic Bean".to_string() };
    let fight: Task = Task::Left { done: flag(patch), text: "Defeat the Gold Skulltula".to_string() };
    Objective { id: format!("{ID}_{patch}"), name: name.to_string(), tasks: vec![plant, fight] }
}

pub fn quests(_: &Plan) -> Res<Vec<Quest>> {
    Ok(vec![Quest {
        id: ID.to_string(),
        name: "Beans".to_string(),
        description: "Magic Beans grow in patches of soft soil.\nDrop bugs in the soil to draw out what hides below.".to_string(),
        intro: false,
        heading_override: None,
        done_override: None,
        tally: None,
        any: Vec::new(),
        least: Vec::new(),
        objectives: SOILS.into_iter().map(objective).collect(),
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key_log::card::{Card, Kind, Line, Rule, TITLE_CHARS};
    use crate::key_log::quest::lower;

    const WANT: [(&str, &str, &str); 10] = [
        ("Kokiri Forest", "IsPlantedMagicBean_SmallFarm.6092667454768667954", "OOTRR_BeanGold_KokiriForest"),
        ("Lost Woods Bridge", "IsPlantedMagicBean_SmallFarm.176409868210268833", "OOTRR_BeanGold_LostWood01"),
        ("Lost Woods Theater", "IsPlantedMagicBean_SmallFarm.5234955674857122897", "OOTRR_BeanGold_LostWood02"),
        ("Graveyard", "IsPlantedMagicBean_SmallFarm.17500344509500247365", "OOTRR_BeanGold_Graveyard"),
        ("Death Mountain Trail", "IsPlantedMagicBean_SmallFarm.18350441421271687772", "OOTRR_BeanGold_DeathMountainTrail"),
        ("Death Mountain Crater", "IsPlantedMagicBean_SmallFarm.12044463103654268862", "OOTRR_BeanGold_DeathMountainCrater"),
        ("Zora's River", "IsPlantedMagicBean_SmallFarm.17092212646454540992", "OOTRR_BeanGold_ZoraRiver"),
        ("Lake Hylia", "IsPlantedMagicBean_SmallFarm.6833516270248855649", "OOTRR_BeanGold_LakeHylia"),
        ("Gerudo Valley", "IsPlantedMagicBean_SmallFarm.10857724324414230743", "OOTRR_BeanGold_GerudoValley"),
        ("Desert Colossus", "IsPlantedMagicBean_SmallFarm.14429198438059673734", "OOTRR_BeanGold_DesertColossus"),
    ];

    fn rule(flags: &[&str]) -> Option<Rule> {
        Rule::all(flags.iter().map(|f| (f.to_string(), true)))
    }

    #[test]
    fn feat_beans_has_a_card_for_each_patch_with_a_bean_to_plant_and_a_gold_skulltula_to_beat() {
        let v: Vec<Card> = lower(&quests(&Plan::default()).unwrap()).unwrap();
        assert_eq!(v.len(), 11);
        assert!(v.iter().all(|c| !c.intro && c.body == "Magic Beans grow in patches of soft soil.\nDrop bugs in the soil to draw out what hides below."));
        assert_eq!((v[0].id.as_str(), v[0].kind, v[0].title.as_str(), v[0].heading.as_str()), (ID, Kind::Header, "Beans", "Select an objective below."));
        assert!(v[0].lines.is_empty());
        let mut all: Vec<&str> = Vec::new();
        for (c, (name, plant, gold)) in v[1..].iter().zip(WANT) {
            assert_eq!((c.kind, c.title.as_str(), c.heading.as_str()), (Kind::Child, name, name));
            assert!(name.len() <= TITLE_CHARS.min(22), "{name}");
            let lines: [Line; 2] = [("Plant a Magic Bean", plant), ("Defeat the Gold Skulltula", gold)].map(|(t, f)| Line::Left { done: f.to_string(), text: t.to_string() });
            assert_eq!(c.lines, lines, "{name}");
            assert_eq!(c.done, rule(&[plant, gold]), "{name}");
            all.extend([plant, gold]);
        }
        assert_eq!(v[0].done, rule(&all));
        assert_eq!(all.iter().collect::<std::collections::BTreeSet<&&str>>().len(), 20);
    }

    #[test]
    fn every_patch_reads_a_flag_the_build_saves() {
        let read: Vec<String> = SOILS.iter().map(|s| flag(s.2)).collect();
        assert_eq!(read, crate::bean_gold::flags());
    }
}
