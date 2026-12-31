use crate::boss_souls::Boss;
use crate::enemy_souls::souls::REGIONS;
use crate::enemy_souls::Mode;
use crate::error::{Error as E, Res};
use crate::key_log::any_of::AnyOf;
use crate::key_log::card::unlock_exp;
use crate::key_log::content::Plan;
use crate::key_log::quest::{Objective, Quest, Task};
use crate::key_log::tally::{goal_name, tag, Tally};
use crate::start_state::VISIT;

const ID: &str = "OOTRR_Foes";
const REGION: &str = "Ootrr_EnemySoul_Region_";
const LANDS: [(&str, &[&str]); 7] = [
    ("Forest", &["Kokiri", "LostWd", "SFM", "DekuTree", "Forest"]),
    ("Death Mountain", &["DMT", "DMC", "Goron", "Dodongo", "Fire"]),
    ("Zora Waters", &["ZRiver", "ZDomain", "ZFount", "Jabu", "Ice"]),
    ("Kakariko", &["Kak", "Grave", "Well", "Shadow"]),
    ("Hyrule Field", &["HField", "Ranch", "Lake", "GValley", "Water"]),
    ("Desert", &["GFort", "GTG", "Waste", "Coloss", "Spirit"]),
    ("Castle", &["Market", "HCastle", "GanonC"]),
];

const AREAS: [&[&str]; 7] = [
    &["KokiriForest", "LostWood", "SacredForestMeadow", "InsideTheDekuTree", "ForestTemple"],
    &["DeathMountainTrail", "DeathMountainCrater", "GoronCity", "DodongoCavern", "FireTemple"],
    &["ZoraRiver", "ZoraDomain", "ZoraFountain", "InsideJabuJabuBelly", "IceCavern"],
    &["KakarikoVillage", "Graveyard", "BottomOfTheWell", "ShadowTemple"],
    &["HyruleField", "LonLonRanch", "IngoRanch", "LakeHylia", "GerudoValley", "WaterTemple"],
    &["GerudoFortress", "GerudoTrainingGround", "HountedWasteland", "DesertColossus", "SpiritTemple"],
    &["Market", "TimeTemple", "HyruleCastle", "GanonCastle", "InsideGanonCastle"],
];

fn quest(description: &str, tallies: Vec<Tally>, any: Vec<AnyOf>, objectives: Vec<Objective>) -> Quest {
    Quest {
        id: ID.to_string(),
        name: "Foes".to_string(),
        description: description.to_string(),
        intro: false,
        unlock: None,
        done_override: None,
        tallies,
        any,
        least: Vec::new(),
        objectives,
    }
}

fn by_enemy(souls: &[Boss]) -> Res<Quest> {
    let n: u16 = u16::try_from(souls.len()).map_err(|_| E::Format("key log: too many enemy souls"))?;
    let t: Tally = Tally { name: "Foes".to_string(), flags: souls.iter().map(|b| b.flag.to_string()).collect(), goal: Some(n) };
    let task: Task = Task::Counter { done: goal_name(&t), text: format!("Enemy Souls: {}/{n}", tag(&t)?) };
    let all: Objective = Objective { id: format!("{ID}_Objective"), name: "Souls of the Foes".to_string(), tasks: vec![task], unlock: None };
    Ok(quest("Monsters stay away until you find their souls.\nVisit the Dream Realm to see which ones you hold.", vec![t], Vec::new(), vec![all]))
}

fn find(suffix: &str) -> Res<Task> {
    let b: &Boss = REGIONS.iter().find(|b| b.flag.strip_prefix(REGION) == Some(suffix)).ok_or_else(|| E::Msg(format!("key log: no region soul {suffix}")))?;
    Ok(Task::Left { done: b.flag.to_string(), text: b.item.to_string() })
}

fn land(name: &str, suffixes: &[&str]) -> Res<Objective> {
    let tasks: Vec<Task> = suffixes.iter().map(|s| find(s)).collect::<Res<Vec<Task>>>()?;
    let id: String = land_id(name);
    Ok(Objective { name: name.to_string(), tasks, unlock: Some(unlock_exp(&id)), id })
}

fn land_id(name: &str) -> String {
    format!("{ID}_{}", name.replace(' ', ""))
}

fn seen(name: &str, suffixes: &[&str], areas: &[&str]) -> AnyOf {
    AnyOf { name: unlock_exp(&land_id(name)), flags: areas.iter().map(|a| format!("{VISIT}{a}")).chain(suffixes.iter().map(|s| format!("{REGION}{s}"))).collect() }
}

fn by_region() -> Res<Quest> {
    let lands: Vec<Objective> = LANDS.iter().map(|(n, s)| land(n, s)).collect::<Res<Vec<Objective>>>()?;
    let any: Vec<AnyOf> = LANDS.iter().zip(AREAS).map(|((n, s), a)| seen(n, s, a)).collect();
    Ok(quest("Each land stays quiet until you find the soul\nthat wakes its monsters.", Vec::new(), any, lands))
}

pub fn quests(p: &Plan) -> Res<Vec<Quest>> {
    Ok(match p.enemy_souls {
        Mode::Off => Vec::new(),
        Mode::Enemies => vec![by_enemy(p.enemy_souls.souls())?],
        Mode::Regional => vec![by_region()?],
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet as BS;

    use super::*;
    use crate::enemy_souls::souls::{GOLD, SOULS};
    use crate::flags::hash_name;
    use crate::key_log::card::{number_tag, Card, Kind, Line, Rule, ALWAYS, BOX_SLOTS};
    use crate::key_log::content::cards;
    use crate::key_log::quest::lower;
    use crate::key_log::{added_hashes, row_id, text_file};

    const WANT: [(&str, &str, &[(&str, &str)]); 7] = [
        ("OOTRR_Foes_Forest", "Forest", &[("Kokiri Forest Soul", "Kokiri"), ("Lost Woods Soul", "LostWd"), ("Sacred Forest Meadow Soul", "SFM"), ("Deku Tree Soul", "DekuTree"), ("Forest Temple Soul", "Forest")]),
        ("OOTRR_Foes_DeathMountain", "Death Mountain", &[("Death Mountain Trail Soul", "DMT"), ("Death Mountain Crater Soul", "DMC"), ("Goron City Soul", "Goron"), ("Dodongo Cavern Soul", "Dodongo"), ("Fire Temple Soul", "Fire")]),
        ("OOTRR_Foes_ZoraWaters", "Zora Waters", &[("Zora River Soul", "ZRiver"), ("Zora Domain Soul", "ZDomain"), ("Zora Fountain Soul", "ZFount"), ("Jabu Jabu Soul", "Jabu"), ("Ice Cavern Soul", "Ice")]),
        ("OOTRR_Foes_Kakariko", "Kakariko", &[("Kakariko Village Soul", "Kak"), ("Graveyard Soul", "Grave"), ("Bottom of the Well Soul", "Well"), ("Shadow Temple Soul", "Shadow")]),
        ("OOTRR_Foes_HyruleField", "Hyrule Field", &[("Hyrule Field Soul", "HField"), ("Lon Lon Ranch Soul", "Ranch"), ("Lake Hylia Soul", "Lake"), ("Gerudo Valley Soul", "GValley"), ("Water Temple Soul", "Water")]),
        ("OOTRR_Foes_Desert", "Desert", &[("Gerudo Fortress Soul", "GFort"), ("Gerudo Training Ground Soul", "GTG"), ("Haunted Wasteland Soul", "Waste"), ("Desert Colossus Soul", "Coloss"), ("Spirit Temple Soul", "Spirit")]),
        ("OOTRR_Foes_Castle", "Castle", &[("Market Soul", "Market"), ("Hyrule Castle Soul", "HCastle"), ("Ganon Castle Soul", "GanonC")]),
    ];

    fn made(enemy_souls: Mode) -> Vec<Card> {
        lower(&quests(&Plan { enemy_souls, ..Plan::default() }).unwrap()).unwrap()
    }

    fn rule(flags: &[String]) -> Option<Rule> {
        Rule::all(flags.iter().map(|f| (f.clone(), true)))
    }

    #[test]
    fn feat_souls_by_enemy_are_one_card_that_counts_all_43_and_not_the_gold_skulltula() {
        let v: Vec<Card> = made(Mode::Enemies);
        let [c] = v.as_slice() else { panic!("{} cards", v.len()) };
        assert_eq!((c.id.as_str(), c.kind, c.title.as_str(), c.heading.as_str(), c.intro), ("OOTRR_Foes", Kind::Single, "Foes", "Souls of the Foes", false));
        assert_eq!(c.body, "Monsters stay away until you find their souls.\nVisit the Dream Realm to see which ones you hold.");
        assert_eq!(c.lines, [Line::Shown(format!("Enemy Souls: {}/43", number_tag("OOTRR_Tally_Foes").unwrap()))]);
        assert_eq!(c.done, Rule::all([("OOTRR_Tally_Foes_Goal_Exp".to_string(), true)]));
        let [t] = c.tallies.as_slice() else { panic!("{} tallies", c.tallies.len()) };
        assert_eq!((t.name.as_str(), t.goal), ("Foes", Some(43)));
        assert_eq!(t.flags, SOULS.map(|b| b.flag.to_string()));
        assert_eq!(t.flags.iter().collect::<BS<&String>>().len(), 43);
        assert!(!t.flags.iter().any(|f| f == "Ootrr_EnemySoul_Gold_Skulltula" || f == GOLD[0].flag || f.starts_with(REGION)));
    }

    #[test]
    fn feat_souls_by_region_are_seven_cards_that_hold_each_of_the_32_regions_once() {
        let v: Vec<Card> = made(Mode::Regional);
        assert_eq!(v.len(), 8);
        assert!(v.iter().all(|c| !c.intro && c.tallies.is_empty() && c.body == "Each land stays quiet until you find the soul\nthat wakes its monsters."));
        assert_eq!((v[0].id.as_str(), v[0].kind, v[0].title.as_str(), v[0].heading.as_str()), ("OOTRR_Foes", Kind::Header, "Foes", "Select an objective below."));
        assert!(v[0].lines.is_empty());
        let mut all: Vec<String> = Vec::new();
        for (c, (id, name, souls)) in v[1..].iter().zip(WANT) {
            assert_eq!((c.id.as_str(), c.kind, c.title.as_str(), c.heading.as_str()), (id, Kind::Child, name, name));
            assert!(souls.len() <= BOX_SLOTS, "{name}");
            let flags: Vec<String> = souls.iter().map(|(_, s)| format!("Ootrr_EnemySoul_Region_{s}")).collect();
            let lines: Vec<Line> = souls.iter().zip(&flags).map(|((text, _), done)| Line::Left { done: done.clone(), text: text.to_string() }).collect();
            assert_eq!(c.lines, lines, "{name}");
            assert_eq!(c.done, rule(&flags), "{name}");
            all.extend(flags);
        }
        assert_eq!(v[0].done, rule(&all));
        assert_eq!(all.len(), 32);
        assert_eq!(all.iter().map(String::as_str).collect::<BS<&str>>(), REGIONS.iter().map(|b| b.flag).collect::<BS<&str>>());
    }

    #[test]
    fn without_enemy_souls_there_is_no_foes_row_flag_or_text() {
        assert!(made(Mode::Off).is_empty());
        let shown = |enemy_souls: Mode| -> Vec<Card> { cards(&Plan { enemy_souls, ..Plan::default() }).unwrap() };
        let files = |v: &[Card]| -> Vec<String> { v.iter().flat_map(|c| [row_id(&c.id), text_file(&c.id)]).collect() };
        let off: Vec<Card> = shown(Mode::Off);
        for mode in [Mode::Enemies, Mode::Regional] {
            let ours: Vec<Card> = made(mode);
            assert_eq!(shown(mode).len(), off.len() + ours.len(), "{mode:?}");
            assert!(files(&ours).iter().all(|f| !files(&off).contains(f)), "{mode:?}");
            let shared: Vec<u32> = added_hashes(&ours).into_iter().filter(|h| added_hashes(&off).contains(h)).collect();
            assert_eq!(shared, [hash_name(ALWAYS)], "{mode:?}");
        }
    }
}
