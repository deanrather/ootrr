use crate::error::Res;
use crate::key_log::any_of::AnyOf;
use crate::key_log::card::unlock_exp;
use crate::key_log::content::Plan;
use crate::key_log::quest::{Objective, Quest, Task};
use crate::start_state::VISIT;

const ID: &str = "OOTRR_Minigames";
const INGO: &str = "Get_Epona_IsAfter_AfterWonGambleRace_Exp";

type Region = (&'static str, &'static str, [(&'static str, &'static str); 5]);

const REGIONS: [Region; 5] = [
    (
        "CastleTown",
        "Castle Town",
        [
            ("Win the first Bombchu Bowling prize", "MiniGame_BombchuBowling_ClearFirstTime"),
            ("Win the second Bombchu Bowling prize", "MiniGame_BombchuBowling_ClearSecondTime"),
            ("Win at the Shooting Gallery", "MiniGame_HitTarget_HrlCity_Get_BulletBag"),
            ("Win the Treasure Chest Game", "MiniGame_ChoiceTreasure_IsClear"),
            ("Bring Richard home", "SubEvent_FindRichard_GetHeartPiece"),
        ],
    ),
    (
        "Kakariko",
        "Kakariko",
        [
            ("Round up Anju's cuccos", "MiniGame_CatchCucco_IsCompleted"),
            ("Win at the Shooting Gallery", "MiniGame_HitTarget_Kakariko_Get_Quiver"),
            ("Dig up the prize on Dampé's tour", "GraveYard_DiggingHoleTour_Drop_HeartPiece"),
            ("Race Dampé's ghost", "IsTreasureBoxOpen.16041366920820397198"),
            ("Beat Dampé's ghost in under a minute", "UnderTheGrave_DampeRace_HeartGeted"),
        ],
    ),
    (
        "RanchFortress",
        "Ranch and Fortress",
        [
            ("Win Talon's cucco game", "IsClear_Minigame_FindOutCucco"),
            ("Beat Ingo in a horse race", INGO),
            ("Clear Malon's obstacle course", "MiniGame_HorseRace_IsNewRecord"),
            ("Score 1,000 in Horseback Archery", "MiniGame_HorsebackArchery_GotaHeart"),
            ("Score 1,500 in Horseback Archery", "MiniGame_HorseBackArchery_Get_Quiver"),
        ],
    ),
    (
        "Waterside",
        "Waterside",
        [
            ("Catch a big fish as a child", "MiniGame_Fishing_GetHeartPiece"),
            ("Catch a big fish as an adult", "MiniGame_Fishing_GetGoldScale"),
            ("Win the Zora diving game", "MiniGame_Diving_Cleared"),
            ("Play the Song of Storms for the frogs", "MiniGame_FrogTenors_StormSong"),
            ("Help the frogs catch their bugs", "MiniGame_FrogTenors_InsectRepellent_ClearAfter"),
        ],
    ),
    (
        "LostWoods",
        "Lost Woods",
        [
            ("Play Saria's Song for the Skull Kid", "Npc_SkullKid_Child_IsGetHeartPiece"),
            ("Win the Skull Kids' ocarina game", "Minigame_SkullKidSession_IsGetHeartPiece"),
            ("Win the target shooting game", "LostWood_HitTargetOfDekuScrub_FirstClear"),
            ("Wear the Skull Mask at the theater", "LostWood_ScrubForestStage_SkullMaskEventLaunched"),
            ("Wear the Mask of Truth at the theater", "LostWood_ScrubForestStage_TrueMaskEventLaunched"),
        ],
    ),
];

const AREAS: [&[&str]; 5] =
    [&["Market"], &["KakarikoVillage", "Graveyard"], &["LonLonRanch", "IngoRanch", "GerudoFortress"], &["ZoraRiver", "ZoraDomain", "LakeHylia"], &["LostWood"]];

fn objective((tag, name, games): &Region, skip_epona_race: bool) -> Objective {
    let id: String = format!("{ID}_{tag}");
    let tasks: Vec<Task> = open(games, skip_epona_race).map(|(t, f)| Task::Left { done: f.to_string(), text: t.to_string() }).collect();
    Objective { name: name.to_string(), tasks, unlock: Some(unlock_exp(&id)), id }
}

fn open(games: &[(&'static str, &'static str); 5], skip_epona_race: bool) -> impl Iterator<Item = (&'static str, &'static str)> {
    games.to_owned().into_iter().filter(move |(_, f)| !(skip_epona_race && *f == INGO))
}

fn seen((tag, _, games): &Region, areas: &[&str], skip_epona_race: bool) -> AnyOf {
    AnyOf {
        name: unlock_exp(&format!("{ID}_{tag}")),
        flags: areas.iter().map(|a| format!("{VISIT}{a}")).chain(open(games, skip_epona_race).map(|(_, f)| f.to_string())).collect(),
    }
}

pub fn quests(p: &Plan) -> Res<Vec<Quest>> {
    if !p.rewards {
        return Ok(Vec::new());
    }
    Ok(vec![Quest {
        id: ID.to_string(),
        name: "Minigames".to_string(),
        description: "Games and contests are held all over Hyrule.\nWin them to claim their prizes.".to_string(),
        intro: false,
        unlock: None,
        done_override: None,
        tallies: Vec::new(),
        any: REGIONS.iter().zip(AREAS).map(|(r, a)| seen(r, a, p.skip_epona_race)).collect(),
        least: Vec::new(),
        objectives: REGIONS.iter().map(|r| objective(r, p.skip_epona_race)).collect(),
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key_log::card::{Card, Kind, Line, Rule, ALWAYS, BOX_SLOTS, LINE_CHARS, TITLE_CHARS};
    use crate::key_log::quest::lower;

    const NAMES: [&str; 5] = ["Castle Town", "Kakariko", "Ranch and Fortress", "Waterside", "Lost Woods"];

    fn made(skip_epona_race: bool) -> Vec<Card> {
        lower(&quests(&Plan { rewards: true, skip_epona_race, ..Plan::default() }).unwrap()).unwrap()
    }

    fn rule<'a>(flags: impl IntoIterator<Item = &'a str>) -> Option<Rule> {
        Rule::all(flags.into_iter().map(|f| (f.to_string(), true)))
    }

    #[test]
    fn feat_minigames_is_a_header_and_five_regions_of_five_games_that_fit_the_menu() {
        let v: Vec<Card> = made(false);
        assert_eq!(v.len(), 6);
        assert!(v.iter().all(|c| !c.intro && c.body == "Games and contests are held all over Hyrule.\nWin them to claim their prizes."));
        assert_eq!((v[0].id.as_str(), v[0].kind, v[0].title.as_str(), v[0].heading.as_str()), ("OOTRR_Minigames", Kind::Header, "Minigames", "Select an objective below."));
        assert!(v[0].lines.is_empty());
        for ((c, name), (_, _, games)) in v[1..].iter().zip(NAMES).zip(REGIONS) {
            assert_eq!((c.kind, c.title.as_str(), c.heading.as_str()), (Kind::Child, name, name));
            assert!(name.chars().count() <= TITLE_CHARS, "{name}");
            assert_eq!(c.lines, games.map(|(t, f)| Line::Left { done: f.to_string(), text: t.to_string() }), "{name}");
            assert!(games.iter().all(|(t, _)| t.chars().count() <= LINE_CHARS), "{name}");
            assert_eq!(c.gates(), games.map(|g| g.1), "{name}");
        }
    }

    #[test]
    fn feat_each_region_completes_with_its_games_and_minigames_with_all_of_them() {
        for skip in [false, true] {
            let all: Vec<Vec<&str>> = REGIONS.iter().map(|r| r.2.iter().map(|g| g.1).filter(|f| !skip || *f != INGO).collect()).collect();
            let mut want: Vec<Option<Rule>> = vec![rule(all.concat())];
            want.extend(all.iter().map(|r| rule(r.iter().copied())));
            assert_eq!(made(skip).into_iter().map(|c| c.done).collect::<Vec<Option<Rule>>>(), want, "{skip}");
        }
    }

    #[test]
    fn feat_a_skipped_epona_race_leaves_only_ingos_race_out() {
        let (with, without): (Vec<Card>, Vec<Card>) = (made(false), made(true));
        assert_eq!(without.iter().map(|c| c.lines.len()).collect::<Vec<usize>>(), [0, 5, 5, 4, 5, 5]);
        let mut lines: Vec<Line> = with[3].lines.clone();
        assert_eq!(lines.remove(1), Line::Left { done: INGO.to_string(), text: "Beat Ingo in a horse race".to_string() });
        assert_eq!(without[3].lines, lines);
        assert_eq!(without[3].gates().len(), BOX_SLOTS);
        assert_eq!(without[3].gates()[4], ALWAYS);
        for i in [0, 1, 2, 4, 5] {
            assert_eq!(without[i].lines, with[i].lines);
        }
    }

    #[test]
    fn without_npc_rewards_there_is_no_minigames_quest() {
        for skip_epona_race in [false, true] {
            assert!(quests(&Plan { skip_epona_race, ..Plan::default() }).unwrap().is_empty());
        }
    }
}
