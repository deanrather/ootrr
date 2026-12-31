use std::collections::BTreeMap as BM;

use super::card::{check_all, number_tag, Card, Kind, Line, STEP};
use super::{quest, quests};
use crate::boss_souls::Mode;
use crate::error::{Error as E, Res};
use crate::medal_gate::Goal;
use crate::slice::silver;

const SILVER_SUMMARY: &str = "Tracks the Silver Rupees found in each room.";
const PICK: &str = "Select a location below.";
const SILVER_BODY: &str = "Silver Rupees found in each room.";
const SILVER_NAME: &str = "Silver Rupees";

pub struct Place {
    pub data: &'static str,
    pub title: &'static str,
    pub logic: Option<&'static str>,
    pub boss_key: bool,
}

const fn place(data: &'static str, title: &'static str, logic: Option<&'static str>, boss_key: bool) -> Place {
    Place { data, title, logic, boss_key }
}

pub const PLACES: [Place; 9] = [
    place("ForestTemple", "Forest Temple", Some("Forest Temple"), true),
    place("FireTemple", "Fire Temple", Some("Fire Temple"), true),
    place("WaterTemple", "Water Temple", Some("Water Temple"), true),
    place("ShadowTemple", "Shadow Temple", Some("Shadow Temple"), true),
    place("SpiritTemple", "Spirit Temple", Some("Spirit Temple"), true),
    place("BottomOfTheWell", "Bottom of the Well", Some("Bottom of the Well"), false),
    place("GerudoTrainingGround", "Gerudo Proving Grounds", Some("Gerudo Training Ground"), false),
    place("InsideGanonCastle", "Ganon's Castle", Some("Ganons Castle"), true),
    place("IceCavern", "Ice Cavern", None, false),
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
    pub lacs: Option<Goal>,
    pub bridge: Option<Goal>,
    pub silver: bool,
    pub tcg: bool,
    pub hideout_keys: bool,
    pub triforce: Option<(u16, bool)>,
    pub trials: usize,
    pub time_door: crate::door_gate::Opts,
    pub master_sword: bool,
}

pub fn cards(p: &Plan) -> Res<Vec<Card>> {
    let mut out: Vec<Card> = if p.silver { silver_cards()? } else { Vec::new() };
    out.extend(quest::lower(&quests::all(p)?)?);
    check_all(&out)?;
    Ok(out)
}

fn header(id: &str, title: &str, body: &str) -> Card {
    Card { id: id.to_string(), kind: Kind::Header, title: title.to_string(), body: body.to_string(), heading: PICK.to_string(), lines: Vec::new(), step: STEP, intro: false, done: None, tally: None, any: Vec::new(), least: Vec::new() }
}

fn child(id: String, title: &str, body: &str, heading: &str, lines: Vec<Line>) -> Card {
    Card { id, kind: Kind::Child, title: title.to_string(), body: body.to_string(), heading: heading.to_string(), lines, step: STEP, intro: false, done: None, tally: None, any: Vec::new(), least: Vec::new() }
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet as BS;

    use super::*;

    const GOALS: [(Option<Goal>, Option<Goal>); 3] =
        [(None, None), (Some(Goal::Medallions(6)), Some(Goal::Rewards(9))), (Some(Goal::TriforceLacs(100)), Some(Goal::Medallions(4)))];

    fn everything() -> Plan {
        let (lacs, bridge): (Option<Goal>, Option<Goal>) = GOALS[1];
        Plan { souls: Mode::All, lacs, bridge, silver: true, tcg: true, hideout_keys: true, triforce: Some((20, true)), trials: 6, ..Plan::default() }
    }

    fn mixes() -> Vec<Plan> {
        let mut out: Vec<Plan> = Vec::new();
        for (silver, tcg, hideout_keys, trials) in [(false, false, false, 0), (false, true, true, 6), (true, false, true, 1), (true, true, false, 0)] {
            for triforce in [None, Some((20, true)), Some((999, false))] {
                for (lacs, bridge) in GOALS {
                    let caps: BM<&'static str, u32> = PLACES.iter().map(|x| (x.data, 99)).collect();
                    out.push(Plan { caps, lacs, bridge, silver, tcg, hideout_keys, triforce, trials, ..Plan::default() });
                }
            }
        }
        out
    }

    fn by_id<'a>(v: &'a [Card], id: &str) -> &'a Card {
        v.iter().find(|c| c.id == id).unwrap_or_else(|| panic!("no card {id}"))
    }

    fn split(p: &Plan) -> (Vec<Card>, Vec<Card>) {
        let mut v: Vec<Card> = cards(p).unwrap();
        let n: usize = quest::lower(&quests::all(p).unwrap()).unwrap().len();
        let q: Vec<Card> = v.split_off(v.len() - n);
        (v, q)
    }

    #[test]
    fn feat_every_mix_of_settings_gives_cards_the_menu_can_show() {
        let all: Vec<Plan> = mixes();
        assert_eq!(all.len(), 4 * 3 * GOALS.len());
        for p in &all {
            let v: Vec<Card> = cards(p).unwrap_or_else(|e| panic!("{p:?}: {e}"));
            assert!(v.iter().all(|c| !c.id.starts_with(crate::quest_events::PREFIX) && c.step == STEP), "an event card is left");
            assert_eq!(v.iter().filter(|c| c.intro).map(|c| c.id.as_str()).collect::<Vec<&str>>(), ["OOTRR_Keys"]);
        }
    }

    #[test]
    fn feat_every_mix_starts_with_the_silver_cards_and_ends_with_the_quests_in_the_order_of_the_spec() {
        for p in &mixes() {
            let (own, quests): (Vec<Card>, Vec<Card>) = split(p);
            let tops: Vec<(&str, Kind)> = quests.iter().filter(|c| c.kind != Kind::Child).map(|c| (c.title.as_str(), c.kind)).collect();
            let mut want: Vec<(&str, Kind)> = vec![("Great Fairies", Kind::Header), ("Master Sword", Kind::Single)];
            want.extend(p.lacs.map(|_| ("Light Arrows", Kind::Single)));
            want.extend(p.bridge.map(|g| ("Rainbow Bridge", if g.kind() == "medallions" { Kind::Header } else { Kind::Single })));
            want.push(("Keys", Kind::Header));
            want.extend(p.triforce.map(|_| ("Triforce Hunt", Kind::Single)));
            want.extend((p.trials > 0).then_some(("Ganon's Trials", Kind::Header)));
            assert_eq!(tops, want);
            assert_eq!(own, if p.silver { silver_cards().unwrap() } else { Vec::new() }, "{p:?}");
        }
    }

    #[test]
    fn every_card_has_its_step_texts_a_heading_and_lines_numbered_without_a_gap() {
        for p in &mixes() {
            for c in cards(p).unwrap() {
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
        let v: Vec<Card> = cards(&everything()).unwrap();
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
        let off: Vec<Card> = cards(&Plan { silver: false, ..everything() }).unwrap();
        assert!(off.iter().all(|c| !c.id.contains("Silver") && !c.id.contains("IceCavern")));
    }

    #[test]
    fn feat_a_header_card_has_one_row_of_text_and_no_padding() {
        let v: Vec<Card> = split(&everything()).0;
        let heads: Vec<&Card> = v.iter().filter(|c| c.kind == Kind::Header).collect();
        assert_eq!(heads.iter().map(|c| c.title.as_str()).collect::<Vec<&str>>(), ["Silver Rupees"]);
        assert!(heads[0].lines.is_empty());
        for c in &v {
            assert_eq!(c.body.split('\n').count(), 1, "{}", c.id);
        }
    }

    #[test]
    fn boss_souls_add_no_line_to_the_keys() {
        for souls in crate::boss_souls::MODES {
            let v: Vec<Card> = cards(&Plan { souls, ..Plan::default() }).unwrap();
            assert!(v.iter().filter(|c| c.id.starts_with("OOTRR_Keys")).flat_map(Card::labels).all(|(_, t)| !t.contains("Soul")), "{souls:?}");
        }
    }
}
