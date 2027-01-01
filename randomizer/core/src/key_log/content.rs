use std::collections::BTreeMap as BM;

use super::card::Card;
use super::{quest, quests};
use crate::boss_souls::Mode;
use crate::error::Res;
use crate::medal_gate::Goal;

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
    pub rewards: bool,
    pub skip_epona_race: bool,
    pub cows: bool,
    pub cows_other: bool,
    pub adult_trade_shuffle: bool,
    pub skip_mask_quest: bool,
    pub shuffle_frog_songs: bool,
    pub free_scarecrow: bool,
    pub enemy_souls: crate::enemy_souls::Mode,
}

pub fn cards(p: &Plan) -> Res<Vec<Card>> {
    quest::lower(&quests::all(p)?)
}

#[cfg(test)]
mod tests {
    use super::super::card::{Kind, STEP};
    use super::*;
    use crate::enemy_souls::Mode as Foes;

    const GOALS: [(Option<Goal>, Option<Goal>); 3] =
        [(None, None), (Some(Goal::Medallions(6)), Some(Goal::Rewards(9))), (Some(Goal::TriforceLacs(100)), Some(Goal::Medallions(4)))];

    fn mixes() -> Vec<Plan> {
        let mut out: Vec<Plan> = Vec::new();
        for (silver, tcg, hideout_keys, trials, rewards, cows, cows_other) in
            [(false, false, false, 0, false, false, false), (false, true, true, 6, true, true, false), (true, false, true, 1, true, false, true), (true, true, false, 0, true, true, true)]
        {
            for triforce in [None, Some((20, true)), Some((999, false))] {
                for (lacs, bridge) in GOALS {
                    let caps: BM<&'static str, u32> = PLACES.iter().map(|x| (x.data, 99)).collect();
                    let enemy_souls: Foes = if cows_other { Foes::Regional } else if tcg { Foes::Enemies } else { Foes::Off };
                    let side: Plan = Plan { skip_mask_quest: silver, shuffle_frog_songs: cows_other, free_scarecrow: hideout_keys, skip_epona_race: tcg, enemy_souls, ..Plan::default() };
                    out.push(Plan { caps, lacs, bridge, silver, tcg, hideout_keys, triforce, trials, rewards, cows, cows_other, adult_trade_shuffle: rewards && tcg, ..side });
                }
            }
        }
        out
    }

    #[test]
    fn feat_every_mix_of_settings_gives_cards_the_menu_can_show() {
        let all: Vec<Plan> = mixes();
        assert_eq!(all.len(), 4 * 3 * GOALS.len());
        for p in &all {
            let v: Vec<Card> = cards(p).unwrap_or_else(|e| panic!("{p:?}: {e}"));
            assert!(v.iter().all(|c| !c.id.starts_with("OOTRR_Event_") && c.step == STEP), "an event card is left");
            assert_eq!(v.iter().filter(|c| c.intro).map(|c| c.id.as_str()).collect::<Vec<&str>>(), ["OOTRR_Keys"]);
        }
    }

    #[test]
    fn feat_every_mix_has_the_quests_in_the_order_of_the_spec() {
        for p in &mixes() {
            let v: Vec<Card> = cards(p).unwrap();
            let tops: Vec<(&str, Kind)> = v.iter().filter(|c| c.kind != Kind::Child).map(|c| (c.title.as_str(), c.kind)).collect();
            let mut want: Vec<(&str, Kind)> = vec![("Great Fairies", Kind::Single), ("Temple of Time", Kind::Single)];
            want.extend(p.lacs.map(|_| ("Light Arrows", Kind::Single)));
            want.extend(p.bridge.map(|_| ("Access Ganon's Castle", Kind::Single)));
            want.push(("Skulltula's Curse", Kind::Single));
            want.extend(p.adult_trade_shuffle.then_some(("Trading", Kind::Single)));
            want.extend(p.rewards.then_some(("Minigames", Kind::Header)));
            want.push(("Mighty Foes", Kind::Header));
            want.extend(p.enemy_souls.on().then_some(("Foes", if p.enemy_souls.regional() { Kind::Header } else { Kind::Single })));
            want.push(("Keys", Kind::Header));
            want.extend(p.silver.then_some(("Silver Rupees", Kind::Header)));
            want.extend((!p.skip_mask_quest).then_some(("Mask Quest", Kind::Single)));
            want.push(("Big Poes", Kind::Single));
            want.extend(p.shuffle_frog_songs.then_some(("Zora Frogs", Kind::Single)));
            want.extend((!p.free_scarecrow).then_some(("Scarecrow's Song", Kind::Single)));
            want.extend((!p.skip_epona_race).then_some(("Epona", Kind::Single)));
            want.extend(p.triforce.map(|_| ("Triforce Hunt", Kind::Single)));
            want.extend((p.trials > 0).then_some(("Ganon's Trials", Kind::Single)));
            want.extend((p.cows || p.cows_other).then_some(("Cows", Kind::Single)));
            want.push(("Beans", Kind::Single));
            assert_eq!(tops, want, "{p:?}");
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
    fn feat_no_text_has_a_banned_word_a_slash_count_or_the_stand_in_heading() {
        let (base, flips): (Plan, Vec<(&str, Plan)>) = flips();
        for p in mixes().into_iter().chain([base]).chain(flips.into_iter().map(|(_, p)| p)) {
            for c in cards(&p).unwrap() {
                let lines: Vec<String> = c.slots().into_iter().map(|s| s.text).collect();
                for t in [&c.title, &c.body, &c.heading].into_iter().chain(&lines) {
                    let low: String = t.to_lowercase();
                    assert!(!low.replace("forget", "").contains("forge") && !low.contains("forging"), "{}: {t}", c.id);
                    assert!(!low.split(|x: char| !x.is_alphanumeric()).any(|w| w == "link"), "{}: {t}", c.id);
                    assert!(!t.contains('/') && !t.contains("Select an objective below."), "{}: {t}", c.id);
                }
            }
        }
    }

    fn flips() -> (Plan, Vec<(&'static str, Plan)>) {
        let base: Plan = Plan { hideout_keys: true, time_door: crate::door_gate::Opts { open: true, ..Default::default() }, ..Plan::default() };
        let Plan {
            caps,
            souls,
            lacs,
            bridge,
            silver,
            tcg,
            hideout_keys,
            triforce,
            trials,
            time_door,
            master_sword,
            rewards,
            skip_epona_race,
            cows,
            cows_other,
            adult_trade_shuffle,
            skip_mask_quest,
            shuffle_frog_songs,
            free_scarecrow,
            enemy_souls,
        } = base.clone();
        assert!(caps.is_empty() && lacs.is_none() && bridge.is_none() && triforce.is_none() && trials == 0);
        assert!(souls == Mode::Off && enemy_souls == Foes::Off);
        let b = || -> Plan { base.clone() };
        let all: Vec<(&'static str, Plan)> = vec![
            ("caps", Plan { caps: [("GerudoFortress", 4)].into(), ..b() }),
            ("souls", Plan { souls: Mode::All, ..b() }),
            ("lacs", Plan { lacs: Some(Goal::Medallions(6)), ..b() }),
            ("bridge", Plan { bridge: Some(Goal::Medallions(6)), ..b() }),
            ("silver", Plan { silver: !silver, ..b() }),
            ("tcg", Plan { tcg: !tcg, ..b() }),
            ("hideout_keys", Plan { hideout_keys: !hideout_keys, ..b() }),
            ("triforce", Plan { triforce: Some((20, true)), ..b() }),
            ("trials", Plan { trials: 6, ..b() }),
            ("time_door", Plan { time_door: crate::door_gate::Opts { open: !time_door.open, ..time_door }, ..b() }),
            ("master_sword", Plan { master_sword: !master_sword, ..b() }),
            ("rewards", Plan { rewards: !rewards, ..b() }),
            ("skip_epona_race", Plan { skip_epona_race: !skip_epona_race, ..b() }),
            ("cows", Plan { cows: !cows, ..b() }),
            ("cows_other", Plan { cows_other: !cows_other, ..b() }),
            ("adult_trade_shuffle", Plan { adult_trade_shuffle: !adult_trade_shuffle, ..b() }),
            ("skip_mask_quest", Plan { skip_mask_quest: !skip_mask_quest, ..b() }),
            ("shuffle_frog_songs", Plan { shuffle_frog_songs: !shuffle_frog_songs, ..b() }),
            ("free_scarecrow", Plan { free_scarecrow: !free_scarecrow, ..b() }),
            ("enemy_souls", Plan { enemy_souls: Foes::Regional, ..b() }),
        ];
        (base, all)
    }

    #[test]
    fn feat_each_field_of_the_plan_changes_the_cards() {
        let (base, flips): (Plan, Vec<(&str, Plan)>) = flips();
        let old: Vec<Card> = cards(&base).unwrap();
        let same: Vec<&str> = flips.iter().filter(|(_, p)| cards(p).unwrap() == old).map(|(n, _)| *n).collect();
        assert!(same.is_empty(), "no quest changes with {same:?}");
    }

    #[test]
    fn boss_souls_add_no_line_to_the_keys() {
        for souls in crate::boss_souls::MODES {
            let v: Vec<Card> = cards(&Plan { souls, ..Plan::default() }).unwrap();
            assert!(v.iter().filter(|c| c.id.starts_with("OOTRR_Keys")).flat_map(Card::labels).all(|(_, t)| !t.contains("Soul")), "{souls:?}");
        }
    }
}
