use crate::dungeon_credit::flag;
use crate::error::Res;
use crate::key_log::any_of::AnyOf;
use crate::key_log::at_least::AtLeast;
use crate::key_log::card::{number_tag, unlock_exp};
use crate::key_log::content::{Place, Plan, PLACES};
use crate::key_log::quest::{Objective, Quest, Task};
use crate::key_rings::TCG;
use crate::settings::Settings;
use crate::slice::tcg_keys::COUNT;

const ID: &str = "OOTRR_Keys";
const HIDEOUT: &str = "GerudoFortress";
const CHEST_GAME: &str = "TreasureChestGame";
const HIDEOUT_SETTING: &str = "shuffle_hideoutkeys";

fn objective(id: &str, name: &str, tasks: Vec<Task>) -> Objective {
    Objective { id: format!("{ID}_{id}"), name: name.to_string(), tasks, unlock: Some(unlock(id)) }
}

fn unlock(id: &str) -> String {
    unlock_exp(&format!("{ID}_{id}"))
}

fn found_exp(data: &str) -> String {
    format!("OOTRR_KeyFound_{data}_Exp")
}

fn count(text: String) -> Task {
    Task::Counter { done: None, text }
}

fn dungeon(p: &Plan, pl: &Place) -> Res<Objective> {
    let cap: u32 = p.caps.get(pl.data).copied().unwrap_or(0);
    let held: String = number_tag(&flag(pl.data, "SmallKeyNum"))?;
    let found: String = number_tag(&flag(pl.data, "SmallKeyTotalNum"))?;
    let mut tasks: Vec<Task> = vec![count(format!("Small Keys: {held} ({found}/{cap} Found)"))];
    if pl.boss_key {
        tasks.push(Task::Bool { flag: flag(pl.data, "IsGetBossKey"), yes: "Boss Key: 1/1".to_string(), no: "Boss Key: 0/1".to_string() });
    }
    Ok(objective(pl.data, pl.title, tasks))
}

pub fn hideout_shuffled(s: &Settings) -> Res<bool> {
    Ok(s.text(HIDEOUT_SETTING)? != "vanilla")
}

pub fn quests(p: &Plan) -> Res<Vec<Quest>> {
    let mut objectives: Vec<Objective> = Vec::new();
    let mut any: Vec<AnyOf> = Vec::new();
    let mut least: Vec<AtLeast> = Vec::new();
    for pl in PLACES.iter().filter(|x| x.logic.is_some()) {
        objectives.push(dungeon(p, pl)?);
        let total: String = flag(pl.data, "SmallKeyTotalNum");
        if pl.boss_key {
            least.push(AtLeast::new(&found_exp(pl.data), &total, 1));
            any.push(AnyOf::new(&unlock(pl.data), &[&found_exp(pl.data), &flag(pl.data, "IsGetBossKey")]));
        } else {
            least.push(AtLeast::new(&unlock(pl.data), &total, 1));
        }
    }
    if p.hideout_keys {
        let held_exp: String = format!("OOTRR_KeyHeld_{HIDEOUT}_Exp");
        least.extend([(&held_exp, "SmallKeyNum"), (&found_exp(HIDEOUT), "SmallKeyTotalNum")].map(|(name, int)| AtLeast::new(name, &flag(HIDEOUT, int), 1)));
        any.push(AnyOf::new(&unlock(HIDEOUT), &[&held_exp, &found_exp(HIDEOUT)]));
        let held: String = number_tag(&flag(HIDEOUT, "SmallKeyNum"))?;
        objectives.push(objective(HIDEOUT, "Thieves' Hideout", vec![count(format!("Small Keys: {held}"))]));
    }
    if p.tcg {
        least.push(AtLeast::new(&unlock(CHEST_GAME), COUNT, 1));
        objectives.push(objective(CHEST_GAME, "Treasure Chest Game", vec![count(format!("Small Keys: {}/{}", number_tag(COUNT)?, TCG.keys))]));
    }
    Ok(vec![Quest {
        id: ID.to_string(),
        name: "Keys".to_string(),
        description: "Keep track of the keys you hold and the keys you have found.".to_string(),
        intro: true,
        unlock: None,
        done_override: None,
        tallies: Vec::new(),
        any,
        least,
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
        assert_eq!((v[0].id.as_str(), v[0].kind, v[0].title.as_str(), v[0].heading.as_str()), ("OOTRR_Keys", Kind::Header, "Keys", "Select an objective below."));
        assert_eq!(v.iter().map(|c| c.intro).collect::<Vec<bool>>(), [true, false, false, false, false, false, false, false, false]);
        assert!(v.iter().all(|c| c.done.is_none() && c.body == "Keep track of the keys you hold and the keys you have found."));
        for ((c, (name, d, boss)), cap) in v[1..].iter().zip(WANT).zip(3..) {
            assert_eq!((c.kind, c.title.as_str(), c.heading.as_str()), (Kind::Child, name, name));
            let (held, found): (String, String) = (num(&format!("DungeonInfo.{d}.SmallKeyNum")), num(&format!("DungeonInfo.{d}.SmallKeyTotalNum")));
            let mut texts: Vec<String> = vec![format!("Small Keys: {held} ({found}/{cap} Found)")];
            let mut gates: Vec<String> = vec![ALWAYS.to_string()];
            if boss {
                texts.extend(["Boss Key: 1/1", "Boss Key: 0/1"].map(str::to_string));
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
        let hideout: (&str, &str, String) = ("OOTRR_Keys_GerudoFortress", "Thieves' Hideout", format!("Small Keys: {}", num("DungeonInfo.GerudoFortress.SmallKeyNum")));
        let game: (&str, &str, String) = ("OOTRR_Keys_TreasureChestGame", "Treasure Chest Game", format!("Small Keys: {}/6", num("DungeonInfo.FinalBattleField.SmallKeyNum")));
        for (hideout_keys, tcg) in [(false, false), (true, false), (false, true), (true, true)] {
            let v: Vec<Card> = made(&Plan { hideout_keys, tcg, ..Plan::default() });
            assert_eq!(v[1..base.len()], base[1..]);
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
    fn only_vanilla_hideout_keys_are_not_shuffled() {
        let mut s: Settings = Settings::default();
        assert!(!hideout_shuffled(&s).unwrap(), "the default");
        for (v, want) in [("vanilla", false), ("regional", true), ("overworld", true), ("any_dungeon", true), ("keysanity", true)] {
            s.set("shuffle_hideoutkeys", Value::s(v)).unwrap();
            assert_eq!(hideout_shuffled(&s).unwrap(), want, "{v}");
        }
    }
}
