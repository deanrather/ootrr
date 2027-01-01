use crate::error::{Error as E, Res};
use crate::key_log::card::number_tag;
use crate::key_log::content::{Place, Plan, PLACES};
use crate::key_log::quest::{Objective, Quest, Task};
use crate::slice::silver::{count_flag, SPOTS};

const ID: &str = "OOTRR_SilverRupees";

struct Row {
    tag: &'static str,
    data: &'static str,
    label: &'static str,
    solved: &'static str,
}

const fn row(tag: &'static str, data: &'static str, label: &'static str, solved: &'static str) -> Row {
    Row { tag, data, label, solved }
}

const SILVER: [Row; 16] = [
    row("Well", "BottomOfTheWell", "Basement", "BottomOfTheWell_Level_Room_09_A_SilverRupee_GetAll"),
    row("IceScythe", "IceCavern", "Spinning Scythe", "IceCavern_Room05_Unlocked"),
    row("IceBlock", "IceCavern", "Push Block", "IceCavern_Room06_SilverRupeeGet"),
    row("GtgSlopes", "GerudoTrainingGround", "Slopes", "GerudoTrainingGround_Dungeon_Room02_SilverRupee"),
    row("GtgLava", "GerudoTrainingGround", "Lava", "GerudoTrainingGround_Dungeon_Room06_SilverRupee"),
    row("GtgWater", "GerudoTrainingGround", "Water", "GerudoTrainingGround_Dungeon_Room09_SilverRupee"),
    row("Shortcut", "ShadowTemple", "Scythe Shortcut", "ShadowTemple_RoomB2FC_Cleared"),
    row("ShadowPit", "ShadowTemple", "Huge Pit", "ShadowTemple_Level_Room_09_Clear_B"),
    row("Spikes", "ShadowTemple", "Invisible Spikes", "ShadowTemple_RoomB3FB4FE_Cleared_01"),
    row("SpiritNet", "SpiritTemple", "Child Torches", "SpiritTemple_Room05_BoardNet_On"),
    row("SunBlock", "SpiritTemple", "Sun Block", "SpiritTemple_Room10_Candle_On"),
    row("SpiritRock", "SpiritTemple", "Adult Boulders", "SpiritTemple_Room16_Unlocked"),
    row("Forest", "InsideGanonCastle", "Forest Trial", "InsideGanonCastle_Dungeon_Room03_SilverRupee"),
    row("Fire", "InsideGanonCastle", "Fire Trial", "InsideGanonCastle_Dungeon_Room10_SilverRupee"),
    row("Light", "InsideGanonCastle", "Light Trial", "InsideGanonCastle_Dungeon_Room14_SilverRupee"),
    row("Spirit", "InsideGanonCastle", "Spirit Trial", "InsideGanonCastle_Dungeon_Room16_SilverRupee"),
];

fn task(r: &Row) -> Res<Task> {
    Ok(Task::Left { done: r.solved.to_string(), text: format!("{}: {} of {SPOTS}", r.label, number_tag(&count_flag(r.tag)?)?) })
}

fn objective(rows: &[Row]) -> Res<Objective> {
    let data: &str = rows[0].data;
    let pl: &Place = PLACES.iter().find(|x| x.data == data).ok_or_else(|| E::Msg(format!("key log: no place {data}")))?;
    Ok(Objective { id: format!("OOTRR_Silver_{data}"), name: pl.title.to_string(), heading: None, tasks: rows.iter().map(task).collect::<Res<Vec<Task>>>()? })
}

pub fn quests(p: &Plan) -> Res<Vec<Quest>> {
    if !p.silver {
        return Ok(Vec::new());
    }
    Ok(vec![Quest {
        id: ID.to_string(),
        name: "Silver Rupees".to_string(),
        description: "Silver Rupees unseal hidden paths across Hyrule.\nGather every Silver Rupee belonging to each challenge.".to_string(),
        heading: Some("Silver Rupee challenges across Hyrule:".to_string()),
        intro: false,
        unlock: None,
        done_override: None,
        tallies: Vec::new(),
        any: Vec::new(),
        least: Vec::new(),
        objectives: SILVER.chunk_by(|a, b| a.data == b.data).map(objective).collect::<Res<Vec<Objective>>>()?,
    }])
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet as BS;

    use super::*;
    use crate::flags::hash_name;
    use crate::key_log::card::{done_exp, Card, Kind, Line, Rule, ALWAYS, BOX_SLOTS};
    use crate::key_log::content::cards;
    use crate::key_log::quest::lower;
    use crate::key_log::{added_hashes, flag, text_file};
    use crate::slice::silver;

    type Room = (&'static str, &'static str, &'static str);

    const WELL: [Room; 1] = [("Well", "Basement", "BottomOfTheWell_Level_Room_09_A_SilverRupee_GetAll")];
    const ICE: [Room; 2] = [("IceScythe", "Spinning Scythe", "IceCavern_Room05_Unlocked"), ("IceBlock", "Push Block", "IceCavern_Room06_SilverRupeeGet")];
    const GERUDO: [Room; 3] = [
        ("GtgSlopes", "Slopes", "GerudoTrainingGround_Dungeon_Room02_SilverRupee"),
        ("GtgLava", "Lava", "GerudoTrainingGround_Dungeon_Room06_SilverRupee"),
        ("GtgWater", "Water", "GerudoTrainingGround_Dungeon_Room09_SilverRupee"),
    ];
    const SHADOW: [Room; 3] = [
        ("Shortcut", "Scythe Shortcut", "ShadowTemple_RoomB2FC_Cleared"),
        ("ShadowPit", "Huge Pit", "ShadowTemple_Level_Room_09_Clear_B"),
        ("Spikes", "Invisible Spikes", "ShadowTemple_RoomB3FB4FE_Cleared_01"),
    ];
    const SPIRIT: [Room; 3] = [
        ("SpiritNet", "Child Torches", "SpiritTemple_Room05_BoardNet_On"),
        ("SunBlock", "Sun Block", "SpiritTemple_Room10_Candle_On"),
        ("SpiritRock", "Adult Boulders", "SpiritTemple_Room16_Unlocked"),
    ];
    const CASTLE: [Room; 4] = [
        ("Forest", "Forest Trial", "InsideGanonCastle_Dungeon_Room03_SilverRupee"),
        ("Fire", "Fire Trial", "InsideGanonCastle_Dungeon_Room10_SilverRupee"),
        ("Light", "Light Trial", "InsideGanonCastle_Dungeon_Room14_SilverRupee"),
        ("Spirit", "Spirit Trial", "InsideGanonCastle_Dungeon_Room16_SilverRupee"),
    ];
    const WANT: [(&str, &str, &[Room]); 6] = [
        ("OOTRR_Silver_BottomOfTheWell", "Bottom of the Well", &WELL),
        ("OOTRR_Silver_IceCavern", "Ice Cavern", &ICE),
        ("OOTRR_Silver_GerudoTrainingGround", "Gerudo Proving Grounds", &GERUDO),
        ("OOTRR_Silver_ShadowTemple", "Shadow Temple", &SHADOW),
        ("OOTRR_Silver_SpiritTemple", "Spirit Temple", &SPIRIT),
        ("OOTRR_Silver_InsideGanonCastle", "Ganon's Castle", &CASTLE),
    ];

    fn made() -> Vec<Card> {
        lower(&quests(&Plan { silver: true, ..Plan::default() }).unwrap()).unwrap()
    }

    fn rule(rooms: &[Room]) -> Option<Rule> {
        Rule::all(rooms.iter().map(|r| (r.2.to_string(), true)))
    }

    #[test]
    fn feat_each_silver_room_count_is_a_line_in_the_box_of_its_dungeon_card() {
        let v: Vec<Card> = made();
        assert_eq!(v.len(), 7);
        assert!(v.iter().all(|c| !c.intro && c.body == "Silver Rupees unseal hidden paths across Hyrule.\nGather every Silver Rupee belonging to each challenge."));
        assert_eq!((v[0].id.as_str(), v[0].kind, v[0].title.as_str(), v[0].heading.as_str()), (ID, Kind::Header, "Silver Rupees", "Silver Rupee challenges across Hyrule:"));
        assert!(v[0].lines.is_empty());
        for (c, (id, name, rooms)) in v[1..].iter().zip(WANT) {
            assert_eq!((c.id.as_str(), c.kind, c.title.as_str(), c.heading.as_str()), (id, Kind::Child, name, name));
            let lines: Vec<Line> = rooms
                .iter()
                .map(|(tag, label, solved)| Line::Left { done: solved.to_string(), text: format!("{label}: {} of 5", number_tag(&count_flag(tag).unwrap()).unwrap()) })
                .collect();
            assert_eq!(c.lines, lines, "{name}");
            let mut gates: Vec<&str> = rooms.iter().map(|r| r.2).collect();
            gates.resize(BOX_SLOTS, ALWAYS);
            assert_eq!(c.gates(), gates, "{name}");
        }
    }

    #[test]
    fn feat_solved_rooms_complete_their_dungeon_and_all_sixteen_complete_silver_rupees() {
        let dones: Vec<Option<Rule>> = made().into_iter().map(|c| c.done).collect();
        let all: Vec<Room> = WANT.iter().flat_map(|w| w.2).copied().collect();
        assert_eq!(all.len(), 16);
        let mut want: Vec<Option<Rule>> = vec![rule(&all)];
        want.extend(WANT.iter().map(|w| rule(w.2)));
        assert_eq!(dones, want);
    }

    #[test]
    fn the_table_has_every_silver_room_once_with_a_flag_its_fifth_rupee_sets() {
        let rooms: &[silver::Room] = silver::rooms().unwrap();
        assert_eq!(SILVER.iter().map(|r| r.tag).collect::<BS<&str>>(), rooms.iter().map(|r| r.tag).collect::<BS<&str>>());
        assert_eq!(SILVER.len(), rooms.len());
        for r in &SILVER {
            assert!(silver::room(r.tag).unwrap().solved.contains(&r.solved), "{}", r.tag);
        }
    }

    #[test]
    fn unshuffled_silver_rupees_add_no_card_flag_or_text() {
        let off: Plan = Plan::default();
        assert!(!off.silver && quests(&off).unwrap().is_empty());
        let v: Vec<Card> = cards(&off).unwrap();
        let added: Vec<u32> = added_hashes(&v);
        let texts: Vec<String> = v.iter().map(|c| text_file(&c.id)).collect();
        for c in made() {
            assert!(!v.iter().any(|x| x.id == c.id), "{}", c.id);
            assert!(!added.contains(&hash_name(&flag(&c.id))) && !added.contains(&hash_name(&done_exp(&c.id))), "{}", c.id);
            assert!(!texts.contains(&text_file(&c.id)), "{}", c.id);
        }
        assert!(v.iter().flat_map(Card::labels).all(|(_, t)| !t.contains("Silver")));
        assert_eq!(cards(&Plan { silver: true, ..Plan::default() }).unwrap().len(), v.len() + made().len());
    }
}
