use crate::error::Res;
use crate::key_log::any_of::AnyOf;
use crate::key_log::at_least::AtLeast;
use crate::key_log::card::number_tag;
use crate::key_log::content::Plan;
use crate::key_log::quest::{Objective, Quest, Task};
use crate::key_log::tally::{tag, Tally};
use crate::key_log::visits::ZORA_RIVER;
use crate::qol::poe::COUNTER;
use crate::sot_swap::TRAVELED;

const MASKS_KNOWN: &str = "OOTRR_MaskQuest_Unlock_Exp";
const POINTS: u16 = 1000;
const ENOUGH: &str = "OOTRR_BigPoes_Goal_Exp";

type Line = (&'static str, &'static str);

const MASKS: [Line; 5] = [
    ("Sell the Keaton Mask", "SubEvent_MaskSalesman_IsAfter_Step02_Exp"),
    ("Sell the Skull Mask", "SubEvent_MaskSalesman_IsAfter_Step04_Exp"),
    ("Sell the Spooky Mask", "SubEvent_MaskSalesman_IsAfter_Step06_Exp"),
    ("Sell the Bunny Hood", "SubEvent_MaskSalesman_IsAfter_Step08_Exp"),
    ("Borrow the Mask of Truth", "IsGet.Armor_Child_Mask_Truth"),
];

const SONGS: [Line; 5] = [
    ("Zelda's Lullaby", "MiniGame_FrogTenors_ZeldaLullaby"),
    ("Epona's Song", "MiniGame_FrogTenors_EponaSong"),
    ("Saria's Song", "MiniGame_FrogTenors_SariaSong"),
    ("Sun's Song", "MiniGame_FrogTenors_SunSong"),
    ("Song of Time", "MiniGame_FrogTenors_TimeSong"),
];

const BONOORU: [Line; 2] = [
    ("Play a song for Bonooru as a child", "SubEvent_GetScarecrow_IsAfter_PlayScarecrowSong_Exp"),
    ("Play Bonooru's song again as an adult", "SubEvent_GetScarecrow_IsCompleted_Exp"),
];

const RANCH: [Line; 1] = [("Win Epona from Ingo", "Get_Epona_IsCompleted_Exp")];

fn left(lines: &[Line]) -> Vec<Task> {
    lines.iter().map(|(t, f)| Task::Left { done: f.to_string(), text: t.to_string() }).collect()
}

fn single(id: &str, name: &str, description: &str, heading: &str, tasks: Vec<Task>) -> Quest {
    Quest {
        id: id.to_string(),
        name: name.to_string(),
        description: description.to_string(),
        heading: None,
        intro: false,
        unlock: None,
        done_override: None,
        tallies: Vec::new(),
        any: Vec::new(),
        least: Vec::new(),
        objectives: vec![Objective { id: format!("{id}_Objective"), name: heading.to_string(), heading: None, tasks }],
    }
}

fn big_poes() -> Res<Quest> {
    let points: Task = Task::Counter { done: Some(ENOUGH.to_string()), text: format!("Points: {} of {POINTS}", number_tag(COUNTER)?) };
    let q: Quest = single("OOTRR_BigPoes", "Big Poes", "Big Poes wander the plains of Hyrule Field.\nThe Hero can bottle them and bring them to the Ghost Shop.", "Ghost Shop", vec![points]);
    Ok(Quest { unlock: Some(TRAVELED.to_string()), least: vec![AtLeast::new(ENOUGH, COUNTER, POINTS)], ..q })
}

fn mask_quest() -> Quest {
    let q: Quest = single("OOTRR_MaskQuest", "Mask Quest", "The Happy Mask Shop hopes to bring smiles to Hyrule.\nThe Hero can help by finding a buyer for each mask.", "Masks to Sell", left(&MASKS));
    Quest { unlock: Some(MASKS_KNOWN.to_string()), any: vec![AnyOf::new(MASKS_KNOWN, &["IsGet.Item_ZeldaLetter", "Market_HappyMaskShop_FirstTalk"])], ..q }
}

fn zora_frogs() -> Res<Quest> {
    let frogs_t: Tally = Tally { name: "ZoraFrogs".to_string(), flags: SONGS.map(|(_, f)| f.to_string()).to_vec(), goal: None };
    let heading: String = format!("Songs: {} of 5", tag(&frogs_t)?);
    let q: Quest = single("OOTRR_ZoraFrogs", "Zora Frogs", "The frogs of Zora's River delight in ocarina melodies.\nThe Hero can earn their gratitude by playing for them.", &heading, left(&SONGS));
    Ok(Quest { unlock: Some(ZORA_RIVER.to_string()), tallies: vec![frogs_t], ..q })
}

pub fn quests(p: &Plan) -> Res<Vec<Quest>> {
    let mut out: Vec<Quest> = Vec::new();
    if !p.skip_mask_quest {
        out.push(mask_quest());
    }
    out.push(big_poes()?);
    if p.shuffle_frog_songs {
        out.push(zora_frogs()?);
    }
    if !p.free_scarecrow {
        out.push(single("OOTRR_ScarecrowsSong", "Scarecrow's Song", "A scarecrow by Lake Hylia claims he never forgets a tune.\nThe Hero can play him a melody of their own.", "Bonooru the Scarecrow", left(&BONOORU)));
    }
    if !p.skip_epona_race {
        out.push(single("OOTRR_Epona", "Epona", "Ingo has claimed Lon Lon Ranch and holds Epona there.\nThe Hero can challenge him to win her back.", "Lon Lon Ranch", left(&RANCH)));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key_log::card::{Card, Kind, Line as Row, Rule, ALWAYS, BOX_SLOTS};
    use crate::key_log::quest::lower;

    const ALL: [&str; 5] = ["OOTRR_MaskQuest", "OOTRR_BigPoes", "OOTRR_ZoraFrogs", "OOTRR_ScarecrowsSong", "OOTRR_Epona"];

    fn made(p: &Plan) -> Vec<Card> {
        lower(&quests(p).unwrap()).unwrap()
    }

    fn five() -> Vec<Card> {
        made(&Plan { shuffle_frog_songs: true, ..Plan::default() })
    }

    #[test]
    fn feat_the_five_side_quests_are_single_cards_with_the_text_of_the_spec() {
        let v: Vec<Card> = five();
        let got: Vec<(&str, &str, &str, &str)> = v.iter().map(|c| (c.id.as_str(), c.title.as_str(), c.body.as_str(), c.heading.as_str())).collect();
        let songs: String = format!("Songs: {} of 5", number_tag("OOTRR_Tally_ZoraFrogs").unwrap());
        let want: [(&str, &str, &str, &str); 5] = [
            (ALL[0], "Mask Quest", "The Happy Mask Shop hopes to bring smiles to Hyrule.\nThe Hero can help by finding a buyer for each mask.", "Masks to Sell"),
            (ALL[1], "Big Poes", "Big Poes wander the plains of Hyrule Field.\nThe Hero can bottle them and bring them to the Ghost Shop.", "Ghost Shop"),
            (ALL[2], "Zora Frogs", "The frogs of Zora's River delight in ocarina melodies.\nThe Hero can earn their gratitude by playing for them.", &songs),
            (ALL[3], "Scarecrow's Song", "A scarecrow by Lake Hylia claims he never forgets a tune.\nThe Hero can play him a melody of their own.", "Bonooru the Scarecrow"),
            (ALL[4], "Epona", "Ingo has claimed Lon Lon Ranch and holds Epona there.\nThe Hero can challenge him to win her back.", "Lon Lon Ranch"),
        ];
        assert_eq!(got, want);
        let sung: Vec<String> = ["ZeldaLullaby", "EponaSong", "SariaSong", "SunSong", "TimeSong"].map(|s| format!("MiniGame_FrogTenors_{s}")).to_vec();
        assert_eq!(v[2].tallies, [Tally { name: "ZoraFrogs".to_string(), flags: sung, goal: None }]);
        assert!(v.iter().all(|c| c.kind == Kind::Single && !c.intro));
        let unlocks: Vec<Option<&str>> = v.iter().map(|c| c.unlock.as_deref()).collect();
        assert_eq!(unlocks, [Some("OOTRR_MaskQuest_Unlock_Exp"), Some("Market_Child_Firsttime_GotoAdult"), Some("OOTRR_Visited_ZoraRiver"), None, None]);
        assert_eq!(v[0].any, [AnyOf::new("OOTRR_MaskQuest_Unlock_Exp", &["IsGet.Item_ZeldaLetter", "Market_HappyMaskShop_FirstTalk"])]);
    }

    #[test]
    fn feat_the_side_quest_lines_go_away_one_by_one_and_all_of_them_complete_the_card() {
        let v: Vec<Card> = five();
        let want: [(usize, &[(&str, &str)]); 4] = [
            (
                0,
                &[
                    ("Sell the Keaton Mask", "SubEvent_MaskSalesman_IsAfter_Step02_Exp"),
                    ("Sell the Skull Mask", "SubEvent_MaskSalesman_IsAfter_Step04_Exp"),
                    ("Sell the Spooky Mask", "SubEvent_MaskSalesman_IsAfter_Step06_Exp"),
                    ("Sell the Bunny Hood", "SubEvent_MaskSalesman_IsAfter_Step08_Exp"),
                    ("Borrow the Mask of Truth", "IsGet.Armor_Child_Mask_Truth"),
                ],
            ),
            (
                2,
                &[
                    ("Zelda's Lullaby", "MiniGame_FrogTenors_ZeldaLullaby"),
                    ("Epona's Song", "MiniGame_FrogTenors_EponaSong"),
                    ("Saria's Song", "MiniGame_FrogTenors_SariaSong"),
                    ("Sun's Song", "MiniGame_FrogTenors_SunSong"),
                    ("Song of Time", "MiniGame_FrogTenors_TimeSong"),
                ],
            ),
            (
                3,
                &[
                    ("Play a song for Bonooru as a child", "SubEvent_GetScarecrow_IsAfter_PlayScarecrowSong_Exp"),
                    ("Play Bonooru's song again as an adult", "SubEvent_GetScarecrow_IsCompleted_Exp"),
                ],
            ),
            (4, &[("Win Epona from Ingo", "Get_Epona_IsCompleted_Exp")]),
        ];
        for (i, lines) in want {
            let c: &Card = &v[i];
            assert_eq!(c.lines, lines.iter().map(|(t, f)| Row::Left { done: f.to_string(), text: t.to_string() }).collect::<Vec<Row>>(), "{}", c.id);
            assert_eq!(c.done, Rule::all(lines.iter().map(|(_, f)| (f.to_string(), true))), "{}", c.id);
            let mut gates: Vec<&str> = lines.iter().map(|l| l.1).collect();
            gates.resize(BOX_SLOTS, ALWAYS);
            assert_eq!(c.gates(), gates, "{}", c.id);
        }
    }

    #[test]
    fn feat_big_poes_counts_points_and_is_done_at_1000() {
        let v: Vec<Card> = five();
        let c: &Card = &v[1];
        assert_eq!(c.lines, [Row::Shown(format!("Points: {} of 1000", number_tag("GhostShop_CouponNum").unwrap()))]);
        assert_eq!(c.ints().unwrap(), ["GhostShop_CouponNum"]);
        assert_eq!(c.least, [AtLeast::new("OOTRR_BigPoes_Goal_Exp", "GhostShop_CouponNum", 1000)]);
        assert_eq!(c.done, Rule::all([("OOTRR_BigPoes_Goal_Exp".to_string(), true)]));
        assert_eq!((c.shows_false(), c.gates()), (false, vec![ALWAYS.to_string()]));
    }

    #[test]
    fn each_side_quest_setting_leaves_out_only_its_own_card() {
        let on: Plan = Plan { shuffle_frog_songs: true, ..Plan::default() };
        let offs: [(Plan, &str); 4] = [
            (Plan { skip_mask_quest: true, ..on.clone() }, ALL[0]),
            (Plan { shuffle_frog_songs: false, ..on.clone() }, ALL[2]),
            (Plan { free_scarecrow: true, ..on.clone() }, ALL[3]),
            (Plan { skip_epona_race: true, ..on }, ALL[4]),
        ];
        for (p, gone) in offs {
            let want: Vec<Card> = five().into_iter().filter(|c| c.id != gone).collect();
            assert_eq!(made(&p), want, "{gone}");
        }
        let none: Vec<Card> = made(&Plan { skip_mask_quest: true, free_scarecrow: true, skip_epona_race: true, ..Plan::default() });
        assert_eq!(none.iter().map(|c| c.id.as_str()).collect::<Vec<&str>>(), [ALL[1]]);
    }
}
