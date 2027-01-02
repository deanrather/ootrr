use std::collections::BTreeSet as BS;

use super::paths::Loss;

#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub case: &'static str,
    pub name: &'static str,
    pub value: &'static str,
    pub why: &'static str,
}

const fn row(case: &'static str, name: &'static str, value: &'static str, why: &'static str) -> Row {
    Row { case, name, value, why }
}

const AWAKE: &str = "the scene sets it in a called flow once the Shadow Temple is done, and the skip copies only the scene's own writes";
const ARRIVE: &str = "the played flag swaps the whole first arrival for the later one, which does not ask for the step";
const CRATER: &str = "both first arrivals clear it and the later one does not, so it stays at its default";
const HINT: &str = "the gift scene clears the fairy's own mark after the part that the skip still runs";
const FAREWELL: &str = "the fairy's farewell marks a fairy that Link has not met, and the skip replaces it with a heal";

pub const KNOWN_BUGS: &[Row] = &[
    row("Arrival FromGerudoFortress_ArriveTrainingGround", "Step_SubEvent_GetIceArrow", "Step01", "the arrival asks for the step only while its scene is unplayed"),
    row("Arrival DeathMountainTrail_Arrive", "Step_Get_StoneOfFire", "DeathMtTrailNpc", ARRIVE),
    row("Arrival GoronCity_InitDemo_Arrive", "Step_Get_StoneOfFire", "GoronCityDarniaroomNpcTalk01", ARRIVE),
    row("Arrival GoTo_DeathMountainCrater", "DeathMtCrater_IsFirstEntry", "false", CRATER),
    row("Arrival GoTo_DeathMountainCrater_FromGoronCity", "DeathMtCrater_IsFirstEntry", "false", CRATER),
    row("Zora's River", "Step_Get_StoneOfWater", "Step02", "the owl's event never starts once its scene is marked as played"),
    row("Nabooru's meeting", "Step_SageOfSpirit", "Step06", "the meeting never starts, so the quest waits at Step05 until the chest"),
    row("Dungeon scenes at new game", "Step_SageOfSpirit", "Step07_pre00", "the crawl tunnel's event is marked as played and asks for the step; not in the audits"),
    row("First sword draw", "HrlField_HasEnteredFirstTime_Adult", "true", "Sheik's scene sets it and the draw's flag list leaves it out"),
    row("Prelude scene", "DoorOfTime_AfterAwakeInpa", "true", AWAKE),
    row("Sheik at Temple", "DoorOfTime_AfterAwakeInpa", "true", AWAKE),
    row("Requiem scene", "DoorOfTime_AfterAwakeInpa", "true", AWAKE),
    row("Darunia's song", "HavePlayedEvent.Dm_Goron_0025", "true", "the dance is skipped without its played flag"),
    row("Great Fairy, Power", "Meet_GreatFairy_01", "false", HINT),
    row("Great Fairy, Frore", "Meet_GreatFairy_02", "false", HINT),
    row("Great Fairy, Wisdom", "Meet_GreatFairy_03", "false", HINT),
    row("Great Fairy, Nayru", "Meet_GreatFairy_04", "false", HINT),
    row("Great Fairy, Courage", "Meet_GreatFairy_05", "false", HINT),
    row("Great Fairy, Power", "Meet_GreatFairy_*", "true", FAREWELL),
    row("Great Fairy, Frore", "Meet_GreatFairy_*", "true", FAREWELL),
    row("Great Fairy, Wisdom", "Meet_GreatFairy_*", "true", FAREWELL),
    row("Great Fairy, Nayru", "Meet_GreatFairy_*", "true", FAREWELL),
    row("Great Fairy, Courage", "Meet_GreatFairy_*", "true", FAREWELL),
    row("Great Fairy, Din", "Meet_GreatFairy_*", "true", FAREWELL),
    row("Zelda skip at new game", "Talon_AfterWakeUp", "true", "Talon's wake up scene sets it and the new game list leaves it out"),
    row("Open fountain", "Npc_Zora_KingZora_child_EnableClothCollidable", "true", "King Zora's scene sets it and the new game list leaves it out"),
];

const PLACED: &str = "the placed item of the check is given instead";
const GOT: &str = "item get record of the vanilla item, and the placed item keeps its own";
const SAGE: &str = "played flag of a cut sage stop, with no reader found; whether the game saves it needs a save diff";
const CLOCK: &str = "the new game sets the clock itself";
const TALKED: &str = "the new game sets the talk marks that the clock needs";
const OWL: &str = "its only reader also accepts IsVisitLocation.LakeHylia, which is set";
const GUIDE: &str = "the ocarina lesson is turned off for every build";

pub const ALLOWED_DROPS: &[Row] = &[
    row("Song from *", "item Item_Melody_*", "*", PLACED),
    row("Sheik *", "item Item_Melody_*", "*", PLACED),
    row("* scene", "item Item_Melody_*", "*", PLACED),
    row("Nocturne scene, every", "item Item_Melody_*", "*", PLACED),
    row("* scene", "IsGet.Item_Melody_FireBolero", "true", PLACED),
    row("Sheik in Crater", "IsGet.Item_Melody_FireBolero", "true", PLACED),
    row("Sheik in Kakariko", "EventTriggerSetHavePlayedGetEvent", "*", GOT),
    row("Song from Ocarina of Time", "item Item_Ocarina_Time", "+1", PLACED),
    row("Song from Ocarina of Time", "Step_DoorOfTime", "Step05", "the skipped escape already asks for it"),
    row("Zelda's escape", "Step_DoorOfTime", "Step04", "the skip asks for Step05 on purpose, past the moat"),
    row("Field owl", "EventTrigger_SetTime", "*", CLOCK),
    row("First sword draw", "item Item_Medal_Light", "+1", PLACED),
    row("First sword draw", "EventTriggerSetHavePlayedGetEvent", "*", GOT),
    row("First sword draw", "HavePlayedEvent.SageRoom_MeetGanondorf", "true", SAGE),
    row("First sword draw", "HavePlayedEvent.SageRoom_MeetRauru", "true", SAGE),
    row("First sword draw", "HavePlayedEvent.Market_Adult_AllSage_Start", "true", SAGE),
    row("Dungeon endings", "item Item_Medal_*", "+1", PLACED),
    row("Dungeon endings", "item Item_Stone_*", "+1", PLACED),
    row("Dungeon endings", "EventTriggerSetHavePlayedGetEvent", "*", GOT),
    row("Dungeon endings", "HavePlayedEvent.ForestTemple_SageOfForest_SageRoom", "true", SAGE),
    row("Dungeon endings", "HavePlayedEvent.FireTemple_SageOfFire_Kakariko", "true", SAGE),
    row("Dungeon endings", "HavePlayedEvent.FireTemple_SageOfFire_SageRoom", "true", SAGE),
    row("Dungeon endings", "HavePlayedEvent.SageOfWater_SageRoom", "true", SAGE),
    row("Dungeon endings", "HavePlayedEvent.ShadowTemple_SageOfShadow_SageRoom", "true", SAGE),
    row("Dungeon endings", "HavePlayedEvent.SpiritTemple_SageOfSpirit_SageRoom", "true", SAGE),
    row("Dungeon endings", "HavePlayedEvent.SageRoom_Allsage_LastSage", "true", SAGE),
    row("Fire Temple", "HavePlayedEvent.Dm_FireTemple_0000", "true", "nothing reads it"),
    row("Spirit Temple", "HavePlayedEvent.Dm_DesertColossus_0030", "true", "left unset on purpose, or the other owls would leave"),
    row("Spirit Temple", "NaviChat_Serious_Time", "true", "timer of Navi's chatter only"),
    row("Nabooru's meeting", "HavePlayedEvent.Dm_DesertColossus_002*", "true", "the meeting is removed by its own area flag, so nothing asks for its scenes"),
    row("Dungeon scenes at new game", "Step_SageOfForest", "Step06", "the edited Forest Temple door asks for it"),
    row("Arrival Dm_LakeHrl_0003", "Npc_Kaepora_LakeHrl_Appeared_FromValley", "true", OWL),
    row("Arrival Dm_LakeHrl_0005", "Npc_Kaepora_LakeHrl_Appeared_FromValley", "true", OWL),
    row("Zelda meeting", "item Item_ZeldaLetter", "+1", PLACED),
    row("Zelda meeting", "Step_DoorOfTime", "Step01", "the send off that follows moves the quest on to Step02"),
    row("Zelda meeting", "EventTriggerSetHaveTalked", "*", TALKED),
    row("Zelda meeting", "Hylia_Zelda_ThatsallTalk_Int", "*", "counter of the skipped talk"),
    row("Zelda skip at new game", "EventTriggerSetHaveTalked", "*", TALKED),
    row("Zelda skip at new game", "Npc_EventStarter EventTriggerSetRecentTalkFlag", "*", "mark of a talk that just ended"),
    row("Zelda skip at new game", "EventTrigger_SetTime", "*", CLOCK),
    row("Zelda skip at new game", "Event_SetTimeForFlowchart", "*", CLOCK),
    row("Zelda skip at new game", "ActionGuide_IsRequestOcarina", "false", GUIDE),
    row("Zelda skip at new game", "HavePlayedEvent.Dm_SY_Ocarina", "true", GUIDE),
    row("Zelda skip at new game", "HavePlayedEvent.Dm_Kokiri_0000", "true", "the opening movie, which is not part of this skip"),
    row("Zelda skip at new game", "HyruleCastle_IsMalonAppear", "false", "already false at new game"),
    row("Zelda skip at new game", "item Item_AlarmCucco", "-1", "the skip never gives the cucco"),
    row("Zelda skip at new game", "item Item_Melody_*", "+1", PLACED),
    row("Zelda skip at new game", "item Item_Ocarina_Fairy", "+1", PLACED),
    row("Zelda skip at new game", "EventTriggerSetHavePlayedGetEvent", "*", GOT),
];

fn fits(want: &str, got: &str) -> bool {
    match want.split_once('*') {
        Some((a, b)) => got.len() >= a.len() + b.len() && got.starts_with(a) && got.ends_with(b),
        None => want == got,
    }
}

pub fn hits(r: &Row, l: &Loss) -> bool {
    fits(r.case, &l.case) && fits(r.name, &l.name) && fits(r.value, &l.value)
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Verdict {
    pub new: Vec<Loss>,
    pub stale: Vec<String>,
}

pub fn judge<'a>(found: &BS<Loss>, rows: impl Iterator<Item = &'a Row> + Clone) -> Verdict {
    let new: Vec<Loss> = found.iter().filter(|l| !rows.clone().any(|r| hits(r, l))).cloned().collect();
    let stale: Vec<String> = rows.filter(|r| !found.iter().any(|l| hits(r, l))).map(|r| format!("{}: {} = {}", r.case, r.name, r.value)).collect();
    Verdict { new, stale }
}
