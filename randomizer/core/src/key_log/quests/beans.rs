use crate::error::Res;
use crate::key_log::any_of::AnyOf;
use crate::key_log::at_least::AtLeast;
use crate::key_log::card::{number_tag, unlock_exp};
use crate::key_log::content::Plan;
use crate::key_log::quest::{Objective, Quest, Task};
use crate::key_log::tally::{flag_name, Tally};

const ID: &str = "OOTRR_Beans";
const BOUGHT: &str = "Get_MagicBeans";
const ALL: u16 = 10;

const FARMS: [u64; ALL as usize] = [
    6092667454768667954,
    176409868210268833,
    5234955674857122897,
    17500344509500247365,
    18350441421271687772,
    12044463103654268862,
    17092212646454540992,
    6833516270248855649,
    10857724324414230743,
    14429198438059673734,
];

const SOIL: [&str; ALL as usize] = ["KokiriForest", "LostWood01", "LostWood02", "Graveyard", "DeathMountainTrail", "DeathMountainCrater", "ZoraRiver02", "LakeHylia", "GerudoValley", "DesertColossus"];

pub fn quests(_: &Plan) -> Res<Vec<Quest>> {
    let of: usize = usize::from(ALL);
    let planted: Tally = Tally { name: "BeansPlanted".to_string(), flags: FARMS.iter().map(|f| format!("IsPlantedMagicBean_SmallFarm.{f}")).collect(), goal: Some(ALL) };
    let bugged: Tally = Tally { name: "BeansBugged".to_string(), flags: crate::bean_gold::flags(), goal: Some(ALL) };
    let tasks: Vec<Task> = vec![
        Task::Counter { done: None, text: format!("Purchased: {} of {of}", number_tag(BOUGHT)?) },
        Task::count("Planted", &planted, of)?,
        Task::count("Bugged", &bugged, of)?,
    ];
    let least: Vec<AtLeast> = [("Bought", BOUGHT.to_string()), ("Planted", flag_name(&planted)), ("Bugged", flag_name(&bugged))].iter().map(|(what, int)| AtLeast::new(&format!("{ID}_{what}_Exp"), int, 1)).collect();
    let begun: AnyOf = AnyOf { name: unlock_exp(ID), flags: least.iter().map(|a| a.name.clone()).chain(SOIL.iter().map(|s| format!("Gimmick_MagicBeanSoil_{s}"))).collect(), unset: Vec::new(), and: false };
    Ok(vec![Quest {
        id: ID.to_string(),
        name: "Beans".to_string(),
        description: "Patches of soft soil lie hidden across Hyrule.\nThe Hero can plant Magic Beans and see what hides below.".to_string(),
        heading: None,
        intro: false,
        unlock: Some(unlock_exp(ID)),
        done_override: None,
        tallies: vec![planted, bugged],
        any: vec![begun],
        least,
        objectives: vec![Objective { id: format!("{ID}_Objective"), name: "Magic Beans".to_string(), heading: None, tasks }],
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key_log::card::{Card, Kind, Line, Rule};
    use crate::key_log::quest::lower;

    const PLANTED: [&str; 10] = [
        "IsPlantedMagicBean_SmallFarm.6092667454768667954",
        "IsPlantedMagicBean_SmallFarm.176409868210268833",
        "IsPlantedMagicBean_SmallFarm.5234955674857122897",
        "IsPlantedMagicBean_SmallFarm.17500344509500247365",
        "IsPlantedMagicBean_SmallFarm.18350441421271687772",
        "IsPlantedMagicBean_SmallFarm.12044463103654268862",
        "IsPlantedMagicBean_SmallFarm.17092212646454540992",
        "IsPlantedMagicBean_SmallFarm.6833516270248855649",
        "IsPlantedMagicBean_SmallFarm.10857724324414230743",
        "IsPlantedMagicBean_SmallFarm.14429198438059673734",
    ];

    #[test]
    fn feat_beans_is_one_card_that_counts_beans_bought_and_planted_and_patches_bugged() {
        let v: Vec<Card> = lower(&quests(&Plan::default()).unwrap()).unwrap();
        let [c] = v.as_slice() else { panic!("{} cards", v.len()) };
        assert_eq!((c.id.as_str(), c.kind, c.title.as_str(), c.heading.as_str(), c.intro), ("OOTRR_Beans", Kind::Single, "Beans", "Magic Beans", false));
        assert_eq!(c.body, "Patches of soft soil lie hidden across Hyrule.\nThe Hero can plant Magic Beans and see what hides below.");
        let line = |what: &str, int: &str| -> Line { Line::Shown(format!("{what}: {} of 10", number_tag(int).unwrap())) };
        assert_eq!(c.lines, [line("Purchased", "Get_MagicBeans"), line("Planted", "OOTRR_Tally_BeansPlanted"), line("Bugged", "OOTRR_Tally_BeansBugged")]);
        let got: Vec<(&str, Vec<&str>, Option<u16>)> = c.tallies.iter().map(|t| (t.name.as_str(), t.flags.iter().map(String::as_str).collect(), t.goal)).collect();
        let gold: Vec<String> = crate::bean_gold::flags();
        assert_eq!(got, [("BeansPlanted", PLANTED.to_vec(), Some(10)), ("BeansBugged", gold.iter().map(String::as_str).collect(), Some(10))]);
        assert_eq!(c.done, Rule::all(["OOTRR_Tally_BeansPlanted_Goal_Exp", "OOTRR_Tally_BeansBugged_Goal_Exp"].map(|f| (f.to_string(), true))));
    }
}
