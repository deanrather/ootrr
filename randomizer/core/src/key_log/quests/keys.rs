use crate::dungeon_credit::flag;
use crate::error::Res;
use crate::key_log::card::number_tag;
use crate::key_log::content::{Place, Plan, PLACES};
use crate::key_log::quest::{Objective, Quest, Task};
use crate::key_rings::TCG;
use crate::open_world::Fortress;
use crate::settings::Settings;
use crate::slice::tcg_keys::COUNT;

const ID: &str = "OOTRR_Keys";
const HIDEOUT: Place = Place { data: "GerudoFortress", title: "Thieves' Hideout", logic: None, boss_key: false };
const HIDEOUT_SETTING: &str = "shuffle_hideoutkeys";

fn objective(id: &str, name: &str, tasks: Vec<Task>) -> Objective {
    Objective { id: format!("{ID}_{id}"), name: name.to_string(), heading: None, tasks }
}

fn count(text: String) -> Task {
    Task::Counter { done: None, text }
}

fn dungeon(p: &Plan, pl: &Place) -> Res<Objective> {
    let cap: u32 = p.caps.get(pl.data).copied().unwrap_or(0);
    let held: String = number_tag(&flag(pl.data, "SmallKeyNum"))?;
    let found: String = number_tag(&flag(pl.data, "SmallKeyTotalNum"))?;
    let mut tasks: Vec<Task> = vec![count(format!("Found {found} of {cap} keys, holding {held}."))];
    if pl.boss_key {
        tasks.push(Task::Bool { flag: flag(pl.data, "IsGetBossKey"), yes: "Boss Key: Obtained".to_string(), no: "Boss Key: Unobtained".to_string() });
    }
    Ok(objective(pl.data, pl.title, tasks))
}

pub fn hideout_shuffled(s: &Settings) -> Res<bool> {
    Ok(s.text(HIDEOUT_SETTING)? != "vanilla")
}

pub fn hideout_cap(f: Fortress) -> (&'static str, u32) {
    let keys: u32 = match f {
        Fortress::Normal => 4,
        Fortress::Fast => 1,
        Fortress::Open => 0,
    };
    (HIDEOUT.data, keys)
}

pub fn quests(p: &Plan) -> Res<Vec<Quest>> {
    let mut objectives: Vec<Objective> = PLACES.iter().filter(|x| x.logic.is_some()).map(|x| dungeon(p, x)).collect::<Res<Vec<Objective>>>()?;
    if p.hideout_keys {
        objectives.push(dungeon(p, &HIDEOUT)?);
    }
    if p.tcg {
        objectives.push(objective("TreasureChestGame", "Treasure Chest Game", vec![count(format!("Small Keys: {} of {}", number_tag(COUNT)?, TCG.keys))]));
    }
    Ok(vec![Quest {
        id: ID.to_string(),
        name: "Keys".to_string(),
        description: "Locked doors guard the passages of Hyrule's dungeons.\nThe Hero must gather keys to press deeper within.".to_string(),
        heading: Some("Gather keys across Hyrule's dungeons".to_string()),
        intro: true,
        unlock: None,
        done_override: None,
        tallies: Vec::new(),
        any: Vec::new(),
        least: Vec::new(),
        objectives,
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flags::hash_name;
    use crate::key_log::added_hashes;
    use crate::key_log::card::{Card, Kind, Line, ALWAYS, BOX_SLOTS};
    use crate::key_log::content::cards;
    use crate::key_log::quest::lower;
    use crate::settings::Value;

    const WANT: [(&str, &str, bool); 8] = [
        ("Forest Temple", "ForestTemple", true),
        ("Fire Temple", "FireTemple", true),
        ("Water Temple", "WaterTemple", true),
        ("Shadow Temple", "ShadowTemple", true),
        ("Spirit Temple", "SpiritTemple", true),
        ("Bottom of the Well", "BottomOfTheWell", false),
        ("Gerudo Proving Grounds", "GerudoTrainingGround", false),
        ("Ganon's Castle", "InsideGanonCastle", true),
    ];

    fn made(p: &Plan) -> Vec<Card> {
        lower(&quests(p).unwrap()).unwrap()
    }

    fn num(name: &str) -> String {
        number_tag(name).unwrap()
    }

    #[test]
    fn feat_keys_is_the_intro_header_and_eight_dungeon_cards_that_are_never_done() {
        let caps: std::collections::BTreeMap<&'static str, u32> = WANT.iter().zip(3..).map(|((_, d, _), n)| (*d, n)).collect();
        let v: Vec<Card> = made(&Plan { caps, ..Plan::default() });
        assert_eq!(v.len(), 9);
        assert_eq!((v[0].id.as_str(), v[0].kind, v[0].title.as_str(), v[0].heading.as_str()), ("OOTRR_Keys", Kind::Header, "Keys", "Gather keys across Hyrule's dungeons"));
        assert_eq!(v.iter().map(|c| c.intro).collect::<Vec<bool>>(), [true, false, false, false, false, false, false, false, false]);
        assert!(v.iter().all(|c| c.done.is_none() && c.body == "Locked doors guard the passages of Hyrule's dungeons.\nThe Hero must gather keys to press deeper within."));
        for ((c, (name, d, boss)), cap) in v[1..].iter().zip(WANT).zip(3..) {
            assert_eq!((c.kind, c.title.as_str(), c.heading.as_str()), (Kind::Child, name, name));
            let (held, found): (String, String) = (num(&format!("DungeonInfo.{d}.SmallKeyNum")), num(&format!("DungeonInfo.{d}.SmallKeyTotalNum")));
            let mut texts: Vec<String> = vec![format!("Found {found} of {cap} keys, holding {held}.")];
            let mut gates: Vec<String> = vec![ALWAYS.to_string()];
            if boss {
                texts.extend(["Boss Key: Obtained", "Boss Key: Unobtained"].map(str::to_string));
                gates.extend([format!("DungeonInfo.{d}.IsGetBossKey"), format!("OOTRR_Not_DungeonInfo_{d}_IsGetBossKey_Exp")]);
            }
            assert_eq!(c.slots().into_iter().map(|s| s.text).collect::<Vec<String>>(), texts, "{name}");
            assert_eq!(c.gates(), gates, "{name}");
            assert!(texts.len() <= BOX_SLOTS, "{name}");
        }
    }

    #[test]
    fn feat_shuffled_hideout_keys_and_chest_game_keys_each_add_one_card_at_the_end() {
        let base: Vec<Card> = made(&Plan::default());
        let (found, held): (String, String) = (num("DungeonInfo.GerudoFortress.SmallKeyTotalNum"), num("DungeonInfo.GerudoFortress.SmallKeyNum"));
        let hideout: (&str, &str, String) = ("OOTRR_Keys_GerudoFortress", "Thieves' Hideout", format!("Found {found} of 4 keys, holding {held}."));
        let game: (&str, &str, String) = ("OOTRR_Keys_TreasureChestGame", "Treasure Chest Game", format!("Small Keys: {} of 6", num("DungeonInfo.FinalBattleField.SmallKeyNum")));
        for (hideout_keys, tcg) in [(false, false), (true, false), (false, true), (true, true)] {
            let v: Vec<Card> = made(&Plan { caps: [hideout_cap(Fortress::Normal)].into(), hideout_keys, tcg, ..Plan::default() });
            assert_eq!(v[..base.len()], base[..]);
            let want: Vec<&(&str, &str, String)> = [(hideout_keys, &hideout), (tcg, &game)].into_iter().filter(|x| x.0).map(|x| x.1).collect();
            assert_eq!(v.len(), base.len() + want.len());
            for (c, (id, name, line)) in v[base.len()..].iter().zip(want) {
                assert_eq!((c.id.as_str(), c.kind, c.title.as_str(), c.heading.as_str()), (*id, Kind::Child, *name, *name));
                assert_eq!((&c.lines, &c.done), (&vec![Line::Shown(line.clone())], &None));
            }
        }
    }

    #[test]
    fn unshuffled_hideout_keys_and_no_chest_game_keys_add_no_card_flag_or_text() {
        let v: Vec<Card> = cards(&Plan::default()).unwrap();
        let added: Vec<u32> = added_hashes(&v);
        for id in ["OOTRR_Keys_GerudoFortress", "OOTRR_Keys_TreasureChestGame"] {
            assert!(!v.iter().any(|c| c.id == id), "{id}");
            assert!(!added.contains(&hash_name(&format!("Step_{id}"))), "{id}");
        }
    }

    #[test]
    fn the_hideout_has_one_key_for_each_jail_the_fortress_setting_leaves_shut() {
        let got: [(&str, u32); 3] = [Fortress::Normal, Fortress::Fast, Fortress::Open].map(hideout_cap);
        assert_eq!(got, [("GerudoFortress", 4), ("GerudoFortress", 1), ("GerudoFortress", 0)]);
    }

    #[test]
    fn only_vanilla_hideout_keys_are_not_shuffled() {
        let mut s: Settings = Settings::default();
        assert!(!hideout_shuffled(&s).unwrap(), "the default");
        for (v, want) in [("vanilla", false), ("regional", true), ("overworld", true), ("any_dungeon", true), ("keysanity", true)] {
            s.set("shuffle_hideoutkeys", Value::s(v)).unwrap();
            assert_eq!(hideout_shuffled(&s).unwrap(), want, "{v}");
        }
    }
}
