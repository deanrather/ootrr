use crate::error::Res;
use crate::key_log::content::Plan;
use crate::key_log::quest::{Objective, Quest, Task};
use crate::key_log::tally::{tag, Tally};

const ID: &str = "OOTRR_Minigames";
const INGO: &str = "Get_Epona_IsAfter_AfterWonGambleRace_Exp";
const WATERSIDE: &str = "Waterside";
const FROGS: [&str; 2] = ["MiniGame_FrogTenors_StormSong", "MiniGame_FrogTenors_InsectRepellent_ClearAfter"];

type Region = (&'static str, &'static str, &'static [(&'static str, &'static str)]);

const REGIONS: [Region; 5] = [
    (
        "CastleTown",
        "Castle Town",
        &[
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
        &[
            ("Round up Anju's cuccos", "MiniGame_CatchCucco_IsCompleted"),
            ("Win at the Shooting Gallery", "MiniGame_HitTarget_Kakariko_Get_Quiver"),
            ("Find the prize on Dampé's tour", "GraveYard_DiggingHoleTour_Drop_HeartPiece"),
            ("Win the first prize in Dampé's race", "IsTreasureBoxOpen.16041366920820397198"),
            ("Win the second prize in Dampé's race", "UnderTheGrave_DampeRace_HeartGeted"),
        ],
    ),
    (
        "RanchFortress",
        "Ranch and Fortress",
        &[
            ("Win Talon's cucco game", "IsClear_Minigame_FindOutCucco"),
            ("Beat Ingo in a horse race", INGO),
            ("Clear Malon's obstacle course", "MiniGame_HorseRace_IsNewRecord"),
            ("Win the first Horseback Archery prize", "MiniGame_HorsebackArchery_GotaHeart"),
            ("Win the second Horseback Archery prize", "MiniGame_HorseBackArchery_Get_Quiver"),
        ],
    ),
    (
        WATERSIDE,
        "Waterside",
        &[
            ("Win the child fishing prize", "MiniGame_Fishing_GetHeartPiece"),
            ("Win the adult fishing prize", "MiniGame_Fishing_GetGoldScale"),
            ("Win the Zora diving game", "MiniGame_Diving_Cleared"),
        ],
    ),
    (
        "LostWoods",
        "Lost Woods",
        &[
            ("Earn the Skull Kid's reward", "Npc_SkullKid_Child_IsGetHeartPiece"),
            ("Win the Skull Kids' music game", "Minigame_SkullKidSession_IsGetHeartPiece"),
            ("Win the target shooting game", "LostWood_HitTargetOfDekuScrub_FirstClear"),
            ("Win the first Forest Stage prize", "LostWood_ScrubForestStage_SkullMaskEventLaunched"),
            ("Win the second Forest Stage prize", "LostWood_ScrubForestStage_TrueMaskEventLaunched"),
        ],
    ),
];

fn tally(name: &str, flags: &[&str], goal: Option<u16>) -> Tally {
    Tally { name: format!("Minigames{name}"), flags: flags.iter().map(|f| f.to_string()).collect(), goal }
}

fn region((id, name, games): &Region, skip_epona_race: bool, frogs: &Tally) -> Res<(Objective, Tally)> {
    let shown: Vec<&(&str, &str)> = games.iter().filter(|(_, f)| !(skip_epona_race && *f == INGO)).collect();
    let mut tasks: Vec<Task> = shown.iter().map(|(t, f)| Task::Left { done: f.to_string(), text: t.to_string() }).collect();
    let mut flags: Vec<&str> = shown.iter().map(|(_, f)| *f).collect();
    if *id == WATERSIDE {
        tasks.push(Task::count("Zora's River Frogs", frogs, FROGS.len())?);
        flags.extend(FROGS);
    }
    let won: Tally = tally(id, &flags, None);
    let heading: String = format!("Prizes won: {} of {}", tag(&won)?, flags.len());
    Ok((Objective { id: format!("{ID}_{id}"), name: name.to_string(), heading: Some(heading), tasks }, won))
}

pub fn quests(p: &Plan) -> Res<Vec<Quest>> {
    if !p.rewards {
        return Ok(Vec::new());
    }
    let frogs: Tally = tally("Frogs", &FROGS, Some(2));
    let (objectives, mut tallies): (Vec<Objective>, Vec<Tally>) = REGIONS.iter().map(|r| region(r, p.skip_epona_race, &frogs)).collect::<Res<Vec<(Objective, Tally)>>>()?.into_iter().unzip();
    tallies.push(frogs);
    Ok(vec![Quest {
        id: ID.to_string(),
        name: "Minigames".to_string(),
        description: "Games and contests await the Hero all across Hyrule.\nEach land holds trials and prizes waiting to be won.".to_string(),
        heading: Some("Win every contest across Hyrule".to_string()),
        intro: false,
        unlock: None,
        done_override: None,
        tallies,
        any: Vec::new(),
        least: Vec::new(),
        objectives,
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key_log::card::{number_tag, Card, Kind, Line, Rule, ALWAYS, BOX_SLOTS, LINE_CHARS, NEVER, TITLE_CHARS};
    use crate::key_log::quest::lower;

    const NAMES: [&str; 5] = ["Castle Town", "Kakariko", "Ranch and Fortress", "Waterside", "Lost Woods"];
    const TALLIES: [&str; 5] = ["MinigamesCastleTown", "MinigamesKakariko", "MinigamesRanchFortress", "MinigamesWaterside", "MinigamesLostWoods"];
    const FROGS_DONE: &str = "OOTRR_Tally_MinigamesFrogs_Goal_Exp";

    fn made(skip_epona_race: bool) -> Vec<Card> {
        lower(&quests(&Plan { rewards: true, skip_epona_race, ..Plan::default() }).unwrap()).unwrap()
    }

    fn rule<'a>(flags: impl IntoIterator<Item = &'a str>) -> Option<Rule> {
        Rule::all(flags.into_iter().map(|f| (f.to_string(), true)))
    }

    fn lefts(i: usize, skip: bool) -> Vec<(&'static str, &'static str)> {
        REGIONS[i].2.iter().filter(|g| !skip || g.1 != INGO).copied().collect()
    }

    #[test]
    fn feat_minigames_is_a_header_and_five_regions_that_fit_the_menu() {
        let v: Vec<Card> = made(false);
        assert_eq!(v.len(), 6);
        assert!(v.iter().all(|c| !c.intro && c.body == "Games and contests await the Hero all across Hyrule.\nEach land holds trials and prizes waiting to be won."));
        assert_eq!((v[0].id.as_str(), v[0].kind, v[0].title.as_str(), v[0].heading.as_str()), ("OOTRR_Minigames", Kind::Header, "Minigames", "Win every contest across Hyrule"));
        assert!(v[0].lines.is_empty());
        for (i, (c, name)) in v[1..].iter().zip(NAMES).enumerate() {
            assert_eq!((c.kind, c.title.as_str()), (Kind::Child, name));
            assert!(name.chars().count() <= TITLE_CHARS, "{name}");
            let games: Vec<(&str, &str)> = lefts(i, false);
            let mut lines: Vec<Line> = games.iter().map(|(t, f)| Line::Left { done: f.to_string(), text: t.to_string() }).collect();
            let mut gates: Vec<&str> = games.iter().map(|g| g.1).collect();
            if name == "Waterside" {
                lines.push(Line::Shown(format!("Zora's River Frogs: {} of 2", number_tag("OOTRR_Tally_MinigamesFrogs").unwrap())));
                gates.extend([NEVER, ALWAYS]);
            }
            assert_eq!(c.lines, lines, "{name}");
            assert!(games.iter().all(|(t, _)| t.chars().count() <= LINE_CHARS), "{name}");
            assert_eq!(c.gates(), gates, "{name}");
        }
    }

    #[test]
    fn feat_each_region_counts_its_prizes_over_the_box_and_the_frogs_have_their_own_count() {
        for (skip, sizes) in [(false, [5, 5, 5, 5, 5]), (true, [5, 5, 4, 5, 5])] {
            let v: Vec<Card> = made(skip);
            assert!(v[1..].iter().all(|c| c.tallies.is_empty()));
            let [regions @ .., frogs] = v[0].tallies.as_slice() else { panic!("no tallies") };
            assert_eq!((frogs.name.as_str(), &frogs.flags, frogs.goal), ("MinigamesFrogs", &FROGS.map(str::to_string).to_vec(), Some(2)));
            assert_eq!(regions.iter().map(|t| (t.name.as_str(), t.flags.len(), t.goal)).collect::<Vec<(&str, usize, Option<u16>)>>(), TALLIES.iter().zip(sizes).map(|(t, n)| (*t, n, None)).collect::<Vec<(&str, usize, Option<u16>)>>());
            for (i, (c, t)) in v[1..].iter().zip(regions).enumerate() {
                assert_eq!(c.heading, format!("Prizes won: {} of {}", number_tag(&format!("OOTRR_Tally_{}", TALLIES[i])).unwrap(), sizes[i]));
                let mut flags: Vec<&str> = lefts(i, skip).iter().map(|g| g.1).collect();
                flags.extend(FROGS.iter().filter(|_| NAMES[i] == "Waterside"));
                assert_eq!(t.flags, flags, "{}", t.name);
            }
        }
    }

    #[test]
    fn feat_each_region_completes_with_its_games_and_minigames_with_all_of_them() {
        for skip in [false, true] {
            let all: Vec<Vec<&str>> = (0..5).map(|i| lefts(i, skip).iter().map(|g| g.1).chain((NAMES[i] == "Waterside").then_some(FROGS_DONE)).collect()).collect();
            let mut want: Vec<Option<Rule>> = vec![rule(all.concat())];
            want.extend(all.iter().map(|r| rule(r.iter().copied())));
            assert_eq!(made(skip).into_iter().map(|c| c.done).collect::<Vec<Option<Rule>>>(), want, "{skip}");
        }
    }

    #[test]
    fn feat_a_skipped_epona_race_leaves_only_ingos_race_out() {
        let (with, without): (Vec<Card>, Vec<Card>) = (made(false), made(true));
        assert_eq!(without.iter().map(|c| c.lines.len()).collect::<Vec<usize>>(), [0, 5, 5, 4, 4, 5]);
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
