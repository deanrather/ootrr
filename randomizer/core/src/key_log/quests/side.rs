use crate::error::Res;
use crate::key_log::at_least::AtLeast;
use crate::key_log::card::number_tag;
use crate::key_log::content::Plan;
use crate::key_log::quest::{Objective, Quest, Task};
use crate::qol::poe::COUNTER;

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
    ("Play it for him again as an adult", "SubEvent_GetScarecrow_IsCompleted_Exp"),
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
        intro: false,
        unlock: None,
        done_override: None,
        tallies: Vec::new(),
        any: Vec::new(),
        least: Vec::new(),
        objectives: vec![Objective { id: format!("{id}_Objective"), name: heading.to_string(), tasks, unlock: None }],
    }
}

fn big_poes() -> Res<Quest> {
    let points: Task = Task::Counter { done: Some(ENOUGH.to_string()), text: format!("Points: {}/{POINTS}", number_tag(COUNTER)?) };
    let q: Quest = single("OOTRR_BigPoes", "Big Poes", "Big Poes haunt Hyrule Field.\nCatch them in a bottle and sell them at the Ghost Shop.", "Ghost Shop", vec![points]);
    Ok(Quest { least: vec![AtLeast::new(ENOUGH, COUNTER, POINTS)], ..q })
}

pub fn quests(p: &Plan) -> Res<Vec<Quest>> {
    let mut out: Vec<Quest> = Vec::new();
    if !p.skip_mask_quest {
        out.push(single("OOTRR_MaskQuest", "Mask Quest", "The Happy Mask Shop wants to bring smiles to Hyrule.\nFind a buyer for each mask.", "Masks to Sell", left(&MASKS)));
    }
    out.push(big_poes()?);
    if p.shuffle_frog_songs {
        out.push(single("OOTRR_ZoraFrogs", "Zora Frogs", "The frogs of Zora's River love music.\nPlay each of these songs for them.", "Songs to Play", left(&SONGS)));
    }
    if !p.free_scarecrow {
        out.push(single("OOTRR_ScarecrowsSong", "Scarecrow's Song", "A scarecrow by Lake Hylia never forgets a tune.\nPlay him one of your own.", "Bonooru the Scarecrow", left(&BONOORU)));
    }
    if !p.skip_epona_race {
        out.push(single("OOTRR_Epona", "Epona", "Epona is held at the ranch by Ingo.\nWin her back.", "Lon Lon Ranch", left(&RANCH)));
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
        let want: [(&str, &str, &str, &str); 5] = [
            (ALL[0], "Mask Quest", "The Happy Mask Shop wants to bring smiles to Hyrule.\nFind a buyer for each mask.", "Masks to Sell"),
            (ALL[1], "Big Poes", "Big Poes haunt Hyrule Field.\nCatch them in a bottle and sell them at the Ghost Shop.", "Ghost Shop"),
            (ALL[2], "Zora Frogs", "The frogs of Zora's River love music.\nPlay each of these songs for them.", "Songs to Play"),
            (ALL[3], "Scarecrow's Song", "A scarecrow by Lake Hylia never forgets a tune.\nPlay him one of your own.", "Bonooru the Scarecrow"),
            (ALL[4], "Epona", "Epona is held at the ranch by Ingo.\nWin her back.", "Lon Lon Ranch"),
        ];
        assert_eq!(got, want);
        assert!(v.iter().all(|c| c.kind == Kind::Single && !c.intro));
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
                    ("Play it for him again as an adult", "SubEvent_GetScarecrow_IsCompleted_Exp"),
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
        assert_eq!(c.lines, [Row::Shown(format!("Points: {}/1000", number_tag("GhostShop_CouponNum").unwrap()))]);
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
