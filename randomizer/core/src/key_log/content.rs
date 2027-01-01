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
    fn feat_every_count_reads_x_of_y_and_every_header_names_its_own_list() {
        for p in &mixes() {
            for c in cards(p).unwrap() {
                assert!(c.labels().iter().all(|(_, t)| !t.contains('/') && !t.contains("Select an objective")), "{}", c.id);
            }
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
