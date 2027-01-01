use std::collections::BTreeSet as BS;

use super::{hi, place, where_is, world_of, Edit, Kind, Op, ALTAR_FILE, ALTAR_LABEL, SHEIK_FILE, SHEIK_TALKS};
use crate::boss_shuffle::Pairing as Pg;
use crate::settings::seed::SeedFile;
use crate::settings::{Settings, Setting};
use crate::slice::data::Data;
use crate::start_age::Age;
use crate::start_items::Start;
use crate::start_reward as sr;
use crate::story_skip::RAURU_LOC;

pub const SETTING: &str = "reward_hints";
pub const NUM: u16 = 777;
const POCKET: &str = "Links Pocket";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RewardHints {
    #[default]
    Gossip,
    Altar,
    Npc,
}

pub struct Row {
    pub item: &'static str,
    pub shown: &'static str,
    pub home: &'static str,
}

pub const ROWS: [Row; 9] = [
    Row { item: "Kokiri Emerald", shown: "Kokiri's Emerald", home: "Queen Gohma" },
    Row { item: "Goron Ruby", shown: "Goron's Ruby", home: "King Dodongo" },
    Row { item: "Zora Sapphire", shown: "Zora's Sapphire", home: "Barinade" },
    Row { item: "Forest Medallion", shown: "Forest Medallion", home: "Phantom Ganon" },
    Row { item: "Fire Medallion", shown: "Fire Medallion", home: "Volvagia" },
    Row { item: "Water Medallion", shown: "Water Medallion", home: "Morpha" },
    Row { item: "Shadow Medallion", shown: "Shadow Medallion", home: "Bongo Bongo" },
    Row { item: "Spirit Medallion", shown: "Spirit Medallion", home: "Twinrova" },
    Row { item: "Light Medallion", shown: "Light Medallion", home: RAURU_LOC },
];

pub const KEEPERS: [(&str, &str, &[&str]); 7] = [
    ("Goron Ruby", "EventFlowMsg/Get_StoneOfFire.msbt", &["DodongoCavernOpne_Talk_00", "DodongoCavernOpne_Talk_02"]),
    ("Goron Ruby", "EventFlowMsg/Npc_Goron_Darunia_Child.msbt", &["Talk_02", "Talk_03", "Talk_04"]),
    ("Zora Sapphire", "EventFlowMsg/Get_StoneOfWater.msbt", &["StoneOfWater_Ruto_Talk_01", "StoneOfWater_Ruto_Talk_03"]),
    ("Light Medallion", SHEIK_FILE, &SHEIK_TALKS),
    ("Forest Medallion", "EventFlowMsg/SageOfForest.msbt", &["Talk_06", "Talk_07"]),
    ("Forest Medallion", "EventFlowMsg/Npc_Kokiri_Mido_Adult.msbt", &["Talk_02", "Talk_04", "Talk_16"]),
    ("Fire Medallion", "EventFlowMsg/Npc_Goron_DaruniaJr_Adult.msbt", &["Talk_0018", "Talk_0035", "Talk_0100", "Talk_0104", "Talk_0105"]),
];

pub fn setting() -> Setting {
    Setting::choice(NUM, SETTING, "world", "Stone and Medallion hints", "gossip")
        .tip("Who tells you where the Spiritual Stones and Medallions are.")
        .opt("gossip", "Gossip hints", "Spiritual Stones and Medallions can appear on Gossip Stones.")
        .opt("altar", "Altar hints", "The Temple of Time altar tells where every Spiritual Stone and Medallion is, and Gossip Stones skip them.")
        .opt("npc", "NPC hints", "Characters and dedicated Gossip Stones at vanilla spots tell where each Spiritual Stone and Medallion is, and Gossip Stones skip them.")
}

pub fn read(s: &Settings, bad: &mut Vec<String>) -> RewardHints {
    match s.text(SETTING) {
        Ok("gossip") => RewardHints::Gossip,
        Ok("altar") => RewardHints::Altar,
        Ok("npc") => RewardHints::Npc,
        Ok(v) => {
            bad.push(format!("{SETTING} is {v}, which is not a known choice"));
            RewardHints::Gossip
        }
        Err(e) => {
            bad.push(e.to_string());
            RewardHints::Gossip
        }
    }
}

pub fn of(seed: &SeedFile) -> RewardHints {
    seed.settings().map(|l| super::read(&l.settings, false, &mut Vec::new()).mode()).unwrap_or_default()
}

pub fn unsaid(seed: &SeedFile) -> BS<&'static str> {
    if of(seed) == RewardHints::Gossip {
        return BS::new();
    }
    ROWS.iter().map(|r| r.item).collect()
}

fn spot(d: &Data, seed: &SeedFile, r: &Row) -> String {
    where_is(d, seed, r.item).unwrap_or_else(|| r.home.to_string())
}

fn lies_in(d: &Data, seed: &SeedFile, r: &Row) -> Option<String> {
    world_of(seed, r.item).or_else(|| place(d, seed, &spot(d, seed, r)))
}

pub fn owned(d: &Data, seed: &SeedFile) -> BS<&'static str> {
    let set: Option<Settings> = seed.settings().ok().map(|l| l.settings);
    let adult: bool = set.as_ref().is_some_and(|s| crate::start_age::read(s, &mut Vec::new()) == Age::Adult);
    let kind: sr::Reward = set.as_ref().map_or(sr::Reward::Off, |s| Start::read(s, &mut Vec::new()).reward);
    let given: Option<&str> = sr::pick(&seed.seed, kind).map(|p| p.0);
    let at_start = |r: &Row| {
        let l: String = spot(d, seed, r);
        world_of(seed, r.item).is_none() && (l == POCKET || (adult && l == RAURU_LOC))
    };
    ROWS.iter().filter(|r| given == Some(r.item) || at_start(r)).map(|r| r.item).collect()
}

fn moved(seed: &SeedFile, item: &str) -> bool {
    seed.placements.values().any(|i| i == item) || world_of(seed, item).is_some() || matches!(Pg::from_map(&seed.entrances), Ok(Some(_)))
}

fn line(d: &Data, seed: &SeedFile, r: &Row, have: &BS<&str>, verb: &str, show: fn(&str) -> String) -> Option<String> {
    if have.contains(r.item) {
        return Some(format!("The {} is already yours.", show(r.shown)));
    }
    lies_in(d, seed, r).map(|p| format!("The {} {verb} in {}.", show(r.shown), show(&p)))
}

fn row(item: &str) -> Option<&'static Row> {
    ROWS.iter().find(|r| r.item == item)
}

pub fn stone_line(d: &Data, seed: &SeedFile, item: &str) -> Option<String> {
    line(d, seed, row(item)?, &owned(d, seed), "lies", str::to_string)
}

pub fn altar(d: &Data, seed: &SeedFile) -> Option<Edit> {
    let have: BS<&str> = owned(d, seed);
    let lines: Vec<String> = ROWS.iter().filter_map(|r| line(d, seed, r, &have, "rests", hi)).collect();
    if lines.is_empty() {
        return None;
    }
    let pages: Vec<String> = lines.chunks(2).map(|c| c.join(" ")).collect();
    let text: String = format!("Ye who would awaken the six sages, heed the words carved upon this stone.|{}", pages.join("|"));
    Some(Edit { kind: Kind::Altar, file: ALTAR_FILE, label: ALTAR_LABEL.to_string(), op: Op::Append(text), page_prefix: "" })
}

pub fn keepers(d: &Data, seed: &SeedFile, sheik_told: bool) -> Vec<Edit> {
    let have: BS<&str> = owned(d, seed);
    let mut out: Vec<Edit> = Vec::new();
    for (item, file, labels) in KEEPERS {
        if !have.contains(item) && !moved(seed, item) {
            continue;
        }
        let Some(t) = row(item).and_then(|r| line(d, seed, r, &have, "lies", hi)) else {
            continue;
        };
        let text: String = if file == SHEIK_FILE && !sheik_told { format!("{}|{t}", crate::prize_text::SHEIK_HINT) } else { t };
        out.extend(labels.iter().map(|l| Edit { kind: Kind::Reward, file, label: l.to_string(), op: Op::Append(text.clone()), page_prefix: "" }));
    }
    out
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::npc_hints::{edits, Opts};
    use crate::settings::Value;

    pub const SPREAD: [(&str, &str); 9] = [
        ("KF Midos Top Left Chest", "Kokiri Emerald"),
        ("LH Sun", "Goron Ruby"),
        ("Graveyard Dampe Race Hookshot Chest", "Zora Sapphire"),
        ("ZR Frogs Ocarina Game", "Forest Medallion"),
        ("HC Malon Egg", "Fire Medallion"),
        ("Forest Temple First Room Chest", "Water Medallion"),
        ("Shadow Temple Map Chest", "Shadow Medallion"),
        ("Dodongos Cavern Map Chest", "Spirit Medallion"),
        ("DMT Chest", "Light Medallion"),
    ];

    pub fn seed(set: &[(&str, Value)], spots: &[(&str, &str)]) -> SeedFile {
        let mut s: Settings = Settings::default();
        for (k, v) in set {
            s.set(k, v.clone()).unwrap();
        }
        SeedFile::new("s", &s, "g", spots.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()).unwrap()
    }

    fn opts(seed: &SeedFile) -> Opts {
        crate::npc_hints::read(&seed.settings().unwrap().settings, false, &mut Vec::new())
    }

    fn said(e: &Edit) -> &str {
        match &e.op {
            Op::Set(t) | Op::Append(t) => t,
        }
    }

    #[test]
    fn the_setting_defaults_to_gossip_and_reads_every_choice() {
        let mut s: Settings = Settings::default();
        let mut bad: Vec<String> = Vec::new();
        assert_eq!(read(&s, &mut bad), RewardHints::Gossip);
        for (v, want) in [("altar", RewardHints::Altar), ("npc", RewardHints::Npc), ("gossip", RewardHints::Gossip)] {
            s.set(SETTING, Value::s(v)).unwrap();
            assert_eq!(read(&s, &mut bad), want);
        }
        assert!(bad.is_empty(), "{bad:?}");
        assert_eq!(crate::settings::schema().settings.iter().filter(|x| x.num == NUM).count(), 1);
    }

    #[test]
    fn the_old_altar_tick_is_hidden_and_the_other_eight_stay() {
        let s: &Setting = crate::settings::schema().get("misc_hints").unwrap();
        let shown: Vec<&str> = s.choices.iter().filter(|c| !c.hidden).map(|c| c.id.as_str()).collect();
        assert_eq!(shown, ["dampe_diary", "skulltulas", "frogs", "great_fairies", "sheik", "malon", "mido", "saria"]);
        assert_eq!((s.choices[0].id.as_str(), s.choices[0].hidden), ("altar", true));
    }

    #[test]
    fn the_old_altar_tick_still_means_altar_hints_and_survives_a_settings_string() {
        let old: SeedFile = seed(&[("misc_hints", Value::set(&["altar"]))], &SPREAD);
        let new: SeedFile = seed(&[(SETTING, Value::s("altar"))], &SPREAD);
        assert_eq!(of(&old), RewardHints::Altar);
        let d: Data = Data::load().unwrap();
        assert_eq!(edits(&d, &old, &opts(&old)), edits(&d, &new, &opts(&new)));
        let both: SeedFile = seed(&[("misc_hints", Value::set(&["altar"])), (SETTING, Value::s("npc"))], &SPREAD);
        assert_eq!(of(&both), RewardHints::Npc);
        assert!(!edits(&d, &both, &opts(&both)).iter().any(|e| e.kind == Kind::Altar));
    }

    #[test]
    fn gossip_mode_rewrites_no_character_line_and_hides_no_reward() {
        let d: Data = Data::load().unwrap();
        let s: SeedFile = seed(&[], &SPREAD);
        assert!(!opts(&s).any());
        assert!(edits(&d, &s, &opts(&s)).is_empty());
        assert!(unsaid(&s).is_empty());
    }

    #[test]
    fn the_altar_names_all_nine_two_to_a_page() {
        let d: Data = Data::load().unwrap();
        let s: SeedFile = seed(&[(SETTING, Value::s("altar"))], &SPREAD);
        let es: Vec<Edit> = edits(&d, &s, &opts(&s));
        assert_eq!(es.len(), 1);
        let t: &str = said(&es[0]);
        for r in &ROWS {
            assert!(t.contains(&format!("The {} rests in ", hi(r.shown))), "{}: {t}", r.item);
        }
        let pages: Vec<usize> = t.split('|').skip(1).map(|p| p.matches(" rests in ").count()).collect();
        assert_eq!(pages, [2, 2, 2, 2, 1]);
    }

    #[test]
    fn each_keeper_names_its_reward_and_no_other() {
        let d: Data = Data::load().unwrap();
        let s: SeedFile = seed(&[(SETTING, Value::s("npc"))], &SPREAD);
        let es: Vec<Edit> = edits(&d, &s, &opts(&s));
        assert_eq!(es.len(), KEEPERS.iter().map(|k| k.2.len()).sum::<usize>());
        for (item, file, labels) in KEEPERS {
            for l in labels {
                let e: &Edit = es.iter().find(|e| e.file == file && e.label == *l).unwrap();
                assert!(said(e).contains(&format!("The {} lies in ", hi(row(item).unwrap().shown))), "{file} {l}: {}", said(e));
                assert!(!ROWS.iter().any(|r| r.item != item && said(e).contains(r.shown)), "{file} {l}: {}", said(e));
            }
        }
    }

    #[test]
    fn sheik_opens_with_one_more_thing_only_when_the_light_arrows_are_not_told() {
        let d: Data = Data::load().unwrap();
        for (on, want) in [(false, 1), (true, 0)] {
            let mut set: Vec<(&str, Value)> = vec![(SETTING, Value::s("npc"))];
            if on {
                set.push(("misc_hints", Value::set(&["sheik"])));
            }
            let mut spots: Vec<(&str, &str)> = SPREAD.to_vec();
            spots.push(("KF Kokiri Sword Chest", "Light Arrows"));
            let s: SeedFile = seed(&set, &spots);
            let es: Vec<Edit> = edits(&d, &s, &opts(&s));
            for l in SHEIK_TALKS {
                let all: Vec<&Edit> = es.iter().filter(|e| e.file == SHEIK_FILE && e.label == l).collect();
                let light: &Edit = all.iter().find(|e| e.kind == Kind::Reward).unwrap();
                assert_eq!(said(light).matches(crate::prize_text::SHEIK_HINT).count(), want, "{}", said(light));
                assert_eq!(all.len(), if on { 2 } else { 1 });
                assert_eq!(all.last().unwrap().kind, Kind::Reward);
            }
        }
    }

    #[test]
    fn a_reward_you_start_with_is_already_yours() {
        let d: Data = Data::load().unwrap();
        let pocket: SeedFile = seed(&[(SETTING, Value::s("npc"))], &[(POCKET, "Spirit Medallion")]);
        assert_eq!(stone_line(&d, &pocket, "Spirit Medallion").unwrap(), "The Spirit Medallion is already yours.");
        let adult: SeedFile = seed(&[("starting_age", Value::s("adult"))], &[]);
        assert!(owned(&d, &adult).contains("Light Medallion"));
        let child: SeedFile = seed(&[], &[]);
        assert!(owned(&d, &child).is_empty());
        let given: SeedFile = seed(&[("start_reward", Value::s("any"))], &[]);
        assert_eq!(owned(&d, &given).len(), 1);
    }

    #[test]
    fn a_vanilla_reward_lies_with_its_own_boss_and_its_keeper_keeps_quiet() {
        let d: Data = Data::load().unwrap();
        let s: SeedFile = seed(&[(SETTING, Value::s("npc"))], &[]);
        assert!(keepers(&d, &s, false).is_empty());
        for r in &ROWS {
            assert!(stone_line(&d, &s, r.item).unwrap().starts_with(&format!("The {} lies in ", r.shown)), "{}", r.item);
        }
    }
}
