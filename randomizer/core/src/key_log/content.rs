use std::collections::BTreeMap as BM;

use super::card::{check_all, number_tag, Card, Kind, Line, DONE, STEP};
use super::{quest, quests};
use crate::boss_shuffle::Pairing as Pg;
use crate::boss_souls::{Boss, Mode, BOSSES};
use crate::dungeon_credit::flag;
use crate::error::{Error as E, Res};
use crate::quest_events::Ev;
use crate::slice::silver;

const SUMMARY: &str = "Tracks your current keys and total keys found.";
const SILVER_SUMMARY: &str = "Tracks the Silver Rupees found in each room.";
const PICK: &str = "Select a location below.";
const KEYS_BODY: &str = "Total keys earned for this location.";
const SOUL_BODY: &str = "The boss soul for this location.";
const BOTH_BODY: &str = "Keys and the boss soul for this location.";
const SILVER_BODY: &str = "Silver Rupees found in each room.";
const KEYS: &str = "Keys";
const SILVER_NAME: &str = "Silver Rupees";

pub struct Place {
    pub data: &'static str,
    pub title: &'static str,
    pub logic: Option<&'static str>,
    pub boss_key: bool,
    pub soul: Option<&'static str>,
}

const fn place(data: &'static str, title: &'static str, logic: Option<&'static str>, boss_key: bool, soul: Option<&'static str>) -> Place {
    Place { data, title, logic, boss_key, soul }
}

pub const PLACES: [Place; 12] = [
    place("InsideTheDekuTree", "Inside the Deku Tree", None, false, Some("Gohma")),
    place("DodongoCavern", "Dodongo's Cavern", None, false, Some("Dodongo")),
    place("InsideJabuJabuBelly", "Jabu-Jabu's Belly", None, false, Some("Barinade")),
    place("ForestTemple", "Forest Temple", Some("Forest Temple"), true, Some("Phantom")),
    place("FireTemple", "Fire Temple", Some("Fire Temple"), true, Some("Volvagia")),
    place("WaterTemple", "Water Temple", Some("Water Temple"), true, Some("Morpha")),
    place("ShadowTemple", "Shadow Temple", Some("Shadow Temple"), true, Some("Bongo")),
    place("SpiritTemple", "Spirit Temple", Some("Spirit Temple"), true, Some("Twinrova")),
    place("BottomOfTheWell", "Bottom of the Well", Some("Bottom of the Well"), false, None),
    place("GerudoTrainingGround", "Gerudo Proving Grounds", Some("Gerudo Training Ground"), false, None),
    place("InsideGanonCastle", "Ganon's Castle", Some("Ganons Castle"), true, Some("Ganon")),
    place("IceCavern", "Ice Cavern", None, false, None),
];

pub const SILVER: [(&str, &str, &str); 16] = [
    ("Well", "BottomOfTheWell", "Basement"),
    ("IceScythe", "IceCavern", "Spinning Scythe"),
    ("IceBlock", "IceCavern", "Push Block"),
    ("GtgSlopes", "GerudoTrainingGround", "Slopes"),
    ("GtgLava", "GerudoTrainingGround", "Lava"),
    ("GtgWater", "GerudoTrainingGround", "Water"),
    ("Shortcut", "ShadowTemple", "Scythe Shortcut"),
    ("ShadowPit", "ShadowTemple", "Huge Pit"),
    ("Spikes", "ShadowTemple", "Invisible Spikes"),
    ("SpiritNet", "SpiritTemple", "Child Torches"),
    ("SunBlock", "SpiritTemple", "Sun Block"),
    ("SpiritRock", "SpiritTemple", "Adult Boulders"),
    ("Forest", "InsideGanonCastle", "Forest Trial"),
    ("Fire", "InsideGanonCastle", "Fire Trial"),
    ("Light", "InsideGanonCastle", "Light Trial"),
    ("Spirit", "InsideGanonCastle", "Spirit Trial"),
];

#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub caps: BM<&'static str, u32>,
    pub souls: Mode,
    pub events: Vec<Ev>,
    pub silver: bool,
    pub tcg: bool,
    pub triforce: Option<(u16, bool)>,
    pub time_door: crate::door_gate::Opts,
    pub master_sword: bool,
}

pub fn cards(p: &Plan, door: Option<&Pg>) -> Res<Vec<Card>> {
    let mut out: Vec<Card> = Vec::new();
    if let Some((goal, ganon)) = p.triforce {
        out.push(triforce_card(goal, ganon)?);
    }
    out.extend(event_cards(&p.events));
    out.extend(key_cards(p, door)?);
    if p.silver {
        out.extend(silver_cards()?);
    }
    if p.tcg {
        out.extend(other_cards()?);
    }
    out.extend(quest::lower(&quests::all(p)?)?);
    check_all(&out)?;
    Ok(out)
}

fn header(id: &str, title: &str, body: &str) -> Card {
    Card { id: id.to_string(), kind: Kind::Header, title: title.to_string(), body: body.to_string(), heading: PICK.to_string(), lines: Vec::new(), step: STEP, intro: false, done: None, tally: None, any: Vec::new() }
}

fn child(id: String, title: &str, body: &str, heading: &str, lines: Vec<Line>) -> Card {
    Card { id, kind: Kind::Child, title: title.to_string(), body: body.to_string(), heading: heading.to_string(), lines, step: STEP, intro: false, done: None, tally: None, any: Vec::new() }
}

fn triforce_card(goal: u16, ganon: bool) -> Res<Card> {
    let body: &str = if ganon { "Find all of the pieces and defeat Ganon to win." } else { "Find all of the pieces to win." };
    Ok(Card {
        id: "OOTRR_TriforceHunt".to_string(),
        kind: Kind::Single,
        title: "Triforce Hunt".to_string(),
        body: body.to_string(),
        heading: "Triforce Pieces".to_string(),
        lines: vec![Line::Shown(format!("Found: {}/{goal}", number_tag(crate::triforce::COUNTER)?))],
        step: STEP,
        intro: false,
        done: None,
        tally: None,
        any: Vec::new(),
    })
}

fn event_cards(evs: &[Ev]) -> Vec<Card> {
    evs.iter()
        .map(|e| Card { id: e.id(), kind: Kind::Single, title: e.title.to_string(), body: e.line(), heading: e.after.to_string(), lines: Vec::new(), step: DONE, intro: false, done: None, tally: None, any: Vec::new() })
        .collect()
}

fn soul(pl: &Place, souls: Mode, door: Option<&Pg>) -> Option<&'static Boss> {
    let home: usize = BOSSES.iter().position(|b| Some(b.tag) == pl.soul)?;
    let own: &'static Boss = souls.bosses().iter().find(|b| Some(b.tag) == pl.soul)?;
    let at: Option<usize> = door.and_then(|p| p.to.get(home).copied());
    at.and_then(|t| BOSSES.get(t)).or(Some(own))
}

fn key_cards(p: &Plan, door: Option<&Pg>) -> Res<Vec<Card>> {
    let mut out: Vec<Card> = vec![Card { intro: true, ..header("OOTRR_DungeonKeys", "Dungeon Keys", SUMMARY) }];
    for pl in &PLACES {
        let boss: Option<&Boss> = soul(pl, p.souls, door);
        let (heading, body): (&str, &str) = match (pl.logic, boss) {
            (Some(_), None) => (KEYS, KEYS_BODY),
            (None, Some(_)) => ("Boss Soul", SOUL_BODY),
            (Some(_), Some(_)) => ("Keys and Boss Soul", BOTH_BODY),
            (None, None) => continue,
        };
        let mut lines: Vec<Line> = Vec::new();
        if pl.logic.is_some() {
            let cap: u32 = p.caps.get(pl.data).copied().unwrap_or(0);
            let held: String = number_tag(&flag(pl.data, "SmallKeyNum"))?;
            let found: String = number_tag(&flag(pl.data, "SmallKeyTotalNum"))?;
            lines.push(Line::Shown(format!("Small Keys: {held} ({found}/{cap} Found)")));
        }
        if pl.boss_key {
            lines.push(Line::Either { flag: flag(pl.data, "IsGetBossKey"), yes: "Boss Key: 1/1".to_string(), no: "Boss Key: 0/1".to_string() });
        }
        if let Some(b) = boss {
            lines.push(Line::Either { flag: b.flag.to_string(), yes: "Boss Soul: Obtained".to_string(), no: "Boss Soul: Unobtained".to_string() });
        }
        out.push(child(format!("OOTRR_Keys_{}", pl.data), pl.title, body, heading, lines));
    }
    Ok(out)
}

fn silver_cards() -> Res<Vec<Card>> {
    let mut out: Vec<Card> = vec![header("OOTRR_SilverRupees", SILVER_NAME, SILVER_SUMMARY)];
    for rooms in SILVER.chunk_by(|a, b| a.1 == b.1) {
        let data: &str = rooms[0].1;
        let pl: &Place = PLACES.iter().find(|x| x.data == data).ok_or_else(|| E::Msg(format!("key log: no place {data}")))?;
        let mut lines: Vec<Line> = Vec::new();
        for (tag, _, label) in rooms {
            lines.push(Line::Shown(format!("{label}: {}/{}", number_tag(&silver::count_flag(tag)?)?, silver::SPOTS)));
        }
        out.push(child(format!("OOTRR_Silver_{data}"), pl.title, SILVER_BODY, SILVER_NAME, lines));
    }
    Ok(out)
}

fn other_cards() -> Res<Vec<Card>> {
    let line: Line = Line::Shown(format!("Small Keys: {}/{}", number_tag(crate::slice::tcg_keys::COUNT)?, crate::key_rings::TCG.keys));
    Ok(vec![
        header("OOTRR_OtherKeys", "Other", SUMMARY),
        child("OOTRR_Keys_TreasureChestGame".to_string(), "Treasure Chest Game", KEYS_BODY, KEYS, vec![line]),
    ])
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet as BS;

    use super::super::card::{BODY_ROWS, BOX_SLOTS};
    use super::*;
    use crate::boss_souls::{DUNGEON_BOSSES, MODES};
    use crate::medal_gate::Goal;

    const MOVED: [[usize; 8]; 3] = [[1, 2, 3, 4, 5, 6, 7, 0], [7, 6, 5, 4, 3, 2, 1, 0], [3, 7, 0, 5, 1, 6, 4, 2]];

    fn goals() -> Vec<Ev> {
        vec![
            Ev { key: "Lacs", title: "Ganon's Key", after: "Visit Sheik in the Temple of Time.", goal: Goal::Medallions(6) },
            Ev { key: "Bridge", title: "Rainbow Bridge", after: "The rainbow bridge is now open.", goal: Goal::Rewards(9) },
        ]
    }

    fn doors() -> Vec<Option<Pg>> {
        [None, Some(Pg::vanilla())].into_iter().chain(MOVED.map(|to| Some(Pg { to }))).collect()
    }

    fn everything() -> Plan {
        Plan { souls: Mode::All, events: goals(), silver: true, tcg: true, triforce: Some((20, true)), ..Plan::default() }
    }

    fn mixes() -> Vec<(Plan, Option<Pg>)> {
        let mut out: Vec<(Plan, Option<Pg>)> = Vec::new();
        for souls in MODES {
            for (silver, tcg) in [(false, false), (false, true), (true, false), (true, true)] {
                for triforce in [None, Some((20, true)), Some((999, false))] {
                    for events in [Vec::new(), goals()] {
                        let caps: BM<&'static str, u32> = PLACES.iter().map(|x| (x.data, 99)).collect();
                        let p: Plan = Plan { caps, souls, events, silver, tcg, triforce, ..Plan::default() };
                        out.extend(doors().into_iter().map(|d| (p.clone(), d)));
                    }
                }
            }
        }
        out
    }

    fn ids(v: &[Card]) -> Vec<&str> {
        v.iter().map(|c| c.id.as_str()).collect()
    }

    fn by_id<'a>(v: &'a [Card], id: &str) -> &'a Card {
        v.iter().find(|c| c.id == id).unwrap_or_else(|| panic!("no card {id}"))
    }

    fn split(p: &Plan, door: Option<&Pg>) -> (Vec<Card>, Vec<Card>) {
        let mut v: Vec<Card> = cards(p, door).unwrap();
        let n: usize = quest::lower(&quests::all(p).unwrap()).unwrap().len();
        let q: Vec<Card> = v.split_off(v.len() - n);
        (v, q)
    }

    fn soul_flags(c: &Card) -> Vec<String> {
        c.lines
            .iter()
            .filter_map(|l| match l {
                Line::Either { flag, yes, .. } if yes == "Boss Soul: Obtained" => Some(flag.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn feat_every_mix_of_settings_gives_cards_the_menu_can_show() {
        let all: Vec<(Plan, Option<Pg>)> = mixes();
        assert_eq!(all.len(), 4 * 4 * 3 * 2 * 5);
        for (p, d) in &all {
            let v: Vec<Card> = cards(p, d.as_ref()).unwrap_or_else(|e| panic!("{p:?} {d:?}: {e}"));
            assert_eq!(v.iter().filter(|c| c.intro).map(|c| c.id.as_str()).collect::<Vec<&str>>(), ["OOTRR_DungeonKeys"]);
        }
    }

    #[test]
    fn feat_every_mix_keeps_the_cards_it_had_and_ends_with_the_great_fairies_and_the_master_sword() {
        for (p, d) in &mixes() {
            let (own, quests): (Vec<Card>, Vec<Card>) = split(p, d.as_ref());
            let tops: Vec<(&str, Kind)> = quests.iter().filter(|c| c.kind != Kind::Child).map(|c| (c.title.as_str(), c.kind)).collect();
            assert_eq!(tops, [("Great Fairies", Kind::Header), ("Master Sword", Kind::Single)]);
            let mut old: Vec<Card> = p.triforce.iter().map(|(goal, ganon)| triforce_card(*goal, *ganon).unwrap()).collect();
            old.extend(event_cards(&p.events));
            old.extend(key_cards(p, d.as_ref()).unwrap());
            old.extend(if p.silver { silver_cards().unwrap() } else { Vec::new() });
            old.extend(if p.tcg { other_cards().unwrap() } else { Vec::new() });
            assert_eq!(own, old, "{p:?} {d:?}");
        }
    }

    #[test]
    fn every_card_has_its_step_texts_a_heading_and_lines_numbered_without_a_gap() {
        for (p, d) in &mixes() {
            for c in cards(p, d.as_ref()).unwrap() {
                let texts: BM<String, String> = c.labels().into_iter().collect();
                for k in ["Name", "Ready", "Tracking", "Complete", "Tracking_NextAction"] {
                    assert!(texts.get(k).is_some_and(|s| !s.is_empty()), "{} is missing {k}", c.id);
                }
                assert!(!texts.contains_key("Ready_NextAction"), "{}", c.id);
                let lines: Vec<&String> = texts.keys().filter(|k| k.contains("_NextActionContent_")).collect();
                let want: Vec<String> = (0..c.slots().len()).map(|i| format!("Tracking_NextActionContent_0{i}")).collect();
                assert_eq!(lines, want.iter().collect::<Vec<&String>>(), "{}", c.id);
            }
        }
    }

    #[test]
    fn feat_each_silver_room_count_is_a_line_in_the_box_of_its_dungeon_card() {
        let tags: BS<&str> = silver::rooms().unwrap().iter().map(|r| r.tag).collect();
        assert_eq!(SILVER.iter().map(|l| l.0).collect::<BS<&str>>(), tags);
        assert_eq!(SILVER.len(), tags.len());
        for souls in MODES {
            let v: Vec<Card> = cards(&Plan { souls, ..everything() }, None).unwrap();
            for (tag, data, label) in &SILVER {
                let f: String = silver::count_flag(tag).unwrap();
                let on: Vec<&str> = v.iter().filter(|c| c.ints().unwrap().contains(&f)).map(|c| c.id.as_str()).collect();
                assert_eq!(on, [format!("OOTRR_Silver_{data}")], "{tag}");
                let line: Line = Line::Shown(format!("{label}: {}/5", number_tag(&f).unwrap()));
                assert_eq!(by_id(&v, on[0]).lines.iter().filter(|l| **l == line).count(), 1, "{tag}");
            }
            for c in v.iter().filter(|c| c.id.starts_with("OOTRR_Keys_")) {
                assert!(c.labels().iter().all(|(_, t)| !t.contains("Silver")), "{}", c.id);
            }
        }
        let off: Vec<Card> = cards(&Plan { silver: false, ..everything() }, None).unwrap();
        assert!(off.iter().all(|c| !c.id.contains("Silver") && !c.id.contains("IceCavern")));
    }

    #[test]
    fn feat_a_header_card_has_one_row_of_text_and_no_padding() {
        let v: Vec<Card> = split(&everything(), None).0;
        let heads: Vec<&Card> = v.iter().filter(|c| c.kind == Kind::Header).collect();
        assert_eq!(heads.iter().map(|c| c.title.as_str()).collect::<Vec<&str>>(), ["Dungeon Keys", "Silver Rupees", "Other"]);
        for c in heads {
            assert!(!c.body.contains('\n') && c.lines.is_empty(), "{}", c.id);
        }
        for c in v.iter().filter(|c| c.step == STEP) {
            assert_eq!(c.body.split('\n').count(), 1, "{}", c.id);
        }
        assert!(goals().iter().all(|e| e.line().split('\n').count() <= BODY_ROWS));
    }

    #[test]
    fn feat_ganons_castle_with_everything_on_fills_the_box_with_both_states_of_each_find() {
        let v: Vec<Card> = cards(&everything(), None).unwrap();
        let c: &Card = by_id(&v, "OOTRR_Keys_InsideGanonCastle");
        let texts: Vec<String> = c.slots().into_iter().map(|s| s.text).collect();
        assert_eq!(texts.len(), BOX_SLOTS);
        assert!(texts[0].starts_with("Small Keys: "));
        assert_eq!(texts[1..], ["Boss Key: 1/1", "Boss Key: 0/1", "Boss Soul: Obtained", "Boss Soul: Unobtained"]);
        let mut more: Card = c.clone();
        more.lines.push(Line::Shown("Sixth".to_string()));
        assert!(more.check().is_err());
        assert_eq!(by_id(&v, "OOTRR_Silver_InsideGanonCastle").lines.len(), 4);
    }

    #[test]
    fn a_place_with_nothing_to_track_gets_no_card_and_the_default_plan_has_the_eight_key_dungeons() {
        let v: Vec<Card> = split(&Plan::default(), None).0;
        let want: Vec<String> = PLACES.iter().filter(|x| x.logic.is_some()).map(|x| format!("OOTRR_Keys_{}", x.data)).collect();
        assert_eq!(want.len(), 8);
        assert_eq!(ids(&v[1..]), want);
        assert!(v.iter().all(|c| soul_flags(c).is_empty()));
    }

    #[test]
    fn with_the_tcg_keys_on_the_other_header_and_the_treasure_chest_game_come_last_and_nothing_else_changes() {
        for silver in [false, true] {
            let off: Vec<Card> = split(&Plan { silver, tcg: false, ..everything() }, None).0;
            let on: Vec<Card> = split(&Plan { silver, tcg: true, ..everything() }, None).0;
            assert_eq!(on[..off.len()], off[..]);
            assert_eq!(ids(&on[off.len()..]), ["OOTRR_OtherKeys", "OOTRR_Keys_TreasureChestGame"]);
            let game: &Card = &on[off.len() + 1];
            assert_eq!(game.title, "Treasure Chest Game");
            assert_eq!(game.lines, [Line::Shown(format!("Small Keys: {}/6", number_tag("DungeonInfo.FinalBattleField.SmallKeyNum").unwrap()))]);
        }
    }

    fn behind_door(data: &str, m: Mode, door: Option<&Pg>) -> Option<&'static Boss> {
        let home: usize = match data {
            "InsideGanonCastle" => DUNGEON_BOSSES,
            _ => crate::boss_shuffle::BOSSES.iter().position(|b| b.map == data)?,
        };
        let at: usize = door.filter(|_| home < DUNGEON_BOSSES).map_or(home, |p| p.to[home]);
        m.bosses().iter().find(|b| b.tag == BOSSES[at].tag)
    }

    fn souls_on_the_cards(door: Option<&Pg>) {
        for m in MODES {
            let v: Vec<Card> = cards(&Plan { souls: m, ..Plan::default() }, door).unwrap();
            let mut seen: Vec<String> = Vec::new();
            for pl in &PLACES {
                let id: String = format!("OOTRR_Keys_{}", pl.data);
                let have: Vec<String> = v.iter().filter(|c| c.id == id).flat_map(soul_flags).collect();
                let want: Vec<String> = behind_door(pl.data, m, door).iter().map(|b| b.flag.to_string()).collect();
                assert_eq!(have, want, "{m:?} {door:?} {}", pl.data);
                seen.extend(have);
            }
            seen.sort();
            let mut all: Vec<&str> = m.bosses().iter().map(|b| b.flag).collect();
            all.sort();
            assert_eq!(seen, all, "{m:?}: every boss in play has exactly one soul line");
        }
    }

    #[test]
    fn each_boss_soul_is_a_line_in_its_dungeon_card_and_the_child_dungeons_join_only_with_souls() {
        souls_on_the_cards(None);
        souls_on_the_cards(Some(&Pg::vanilla()));
    }

    #[test]
    fn bug_with_every_boss_door_moved_each_dungeon_card_tracks_the_soul_of_the_boss_behind_its_door() {
        for to in MOVED {
            let p: Pg = Pg { to };
            p.check().unwrap();
            assert!(p.to.iter().enumerate().all(|(i, t)| i != *t), "{to:?} moves every door");
            souls_on_the_cards(Some(&p));
        }
    }
}
