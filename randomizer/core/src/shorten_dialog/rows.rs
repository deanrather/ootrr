#[derive(Debug)]
pub(crate) struct Row {
    pub flow: &'static str,
    pub line: &'static str,
    pub more: &'static [&'static str],
    pub within: &'static [&'static str],
    pub cut: Option<&'static [&'static str]>,
    pub after: Option<&'static str>,
}

impl Row {
    pub fn lines(&self) -> impl Iterator<Item = &'static str> {
        std::iter::once(self.line).chain(self.more.iter().copied())
    }
}

const fn row(flow: &'static str, line: &'static str) -> Row {
    part(flow, line, &[])
}

const fn part(flow: &'static str, line: &'static str, within: &'static [&'static str]) -> Row {
    Row { flow, line, more: &[], within, cut: None, after: None }
}

const fn npc(flow: &'static str, line: &'static str, more: &'static [&'static str], cut: &'static [&'static str]) -> Row {
    Row { flow, line, more, within: &[], cut: Some(cut), after: None }
}

pub(crate) fn rows() -> impl Iterator<Item = &'static Row> {
    ROWS.iter().chain(&NPCS)
}

const FAIRY: &[&str] = &["C10", "C10-1", "C16"];
const FAIRY_DIN: &[&str] = &["FirstTimeAnother", "C01", "C02", "C03", "C10", "C16"];

pub(crate) const TWINS: [&str; 6] =
    ["Dm_Awake_Fire_Get", "Dm_Awake_Forest_Get", "Dm_Awake_Shadow_Get", "Dm_Awake_Spirit_Get", "Dm_Awake_Water_Get", "Dm_InsideJabu_Jabu_0030"];

#[cfg(test)]
pub(crate) const SILENT: [&str; 2] = ["Dm_Kokiri_0155", "Dm_TimeTemple_0130"];

pub(crate) const ROWS: [Row; 35] = [
    row("Dm_Awake_Fire_Get", "Event11"),
    row("Dm_Awake_Forest_Get", "Event7"),
    row("Dm_Awake_Shadow_Get", "Event8"),
    row("Dm_Awake_Spirit_Get", "Event8"),
    row("Dm_Awake_Water_Get", "Event7"),
    row("Dm_DeathMtTrail_0025", "Event135"),
    part("Dm_DeathMtTrail_0050", "Event1", &["C06", "C07", "C09", "Choice_Yes"]),
    part("Dm_FairyFountain_Courage", "Event34", FAIRY),
    part("Dm_FairyFountain_Din", "Event412", FAIRY_DIN),
    part("Dm_FairyFountain_Frore", "Event31", FAIRY),
    part("Dm_FairyFountain_Nayru", "Event34", FAIRY),
    part("Dm_FairyFountain_Power", "Event33", FAIRY),
    part("Dm_FairyFountain_Wisdom", "Event34", FAIRY),
    row("Dm_Gerudo_0025", "Event300"),
    row("Dm_Goron_0030", "Event173"),
    row("Dm_HrlCastle_0050", "Event48"),
    row("Dm_InsideJabu_Jabu_0030", "Event2"),
    row("Dm_Kokiri_0130", "Event1"),
    part("Dm_LostWood_0040", "Event22", &["C01"]),
    row("Dm_MelodyGet_Epona", "Event1"),
    row("Dm_MelodyGet_Fire", "Event27"),
    row("Dm_MelodyGet_Forest", "Event5"),
    row("Dm_MelodyGet_Saria", "Event139"),
    row("Dm_MelodyGet_Shadow", "Event11"),
    row("Dm_MelodyGet_Shine", "Event52"),
    row("Dm_MelodyGet_Spilit", "Event7"),
    row("Dm_MelodyGet_Storm", "Event2"),
    row("Dm_MelodyGet_Sun_03", "Event35"),
    row("Dm_MelodyGet_Time", "Event126"),
    row("Dm_MelodyGet_Water", "Event268"),
    row("Dm_MelodyGet_Zelda", "Event2"),
    row("Dm_SageRoom_0005", "Event109"),
    row("Dm_ZoraFountain_0030", "Event73"),
    row("LostWood_ScrubForestStageElder_SkullMaskFirst", "Event15"),
    row("LostWood_ScrubForestStageElder_TrueMaskFirst", "Event27"),
];

const SKULL_LINES: &[&str] = &["Event353", "Event362", "Event396", "Event476", "Event543", "Event326"];
const SKULL_CUTS: &[&str] = &[
    "Event15", "Event19", "Event100", "Event102", "Event104", "Event112", "Event118", "Event120", "Event123", "Event129", "Event130", "Event131", "Event132", "Event133", "Event134", "Event142", "Event145",
    "Event154", "Event163", "Event165", "Event169", "Event170", "Event174", "Event175", "Event179", "Event234", "Event241", "Event242", "Event250", "Event255", "Event257", "Event266", "Event273", "Event288",
    "Event307", "Event318", "Event328", "Event359", "Event360", "Event473", "Event524",
];
const ZORA_CUTS: &[&str] = &["Event12", "Event41", "Event46", "Event49", "Event53", "Event114", "Event198", "Event220", "Event222", "Event224", "Event321", "Event323"];

pub(crate) const NPCS: [Row; 16] = [
    npc("GatheringTokenGold", "Event390", SKULL_LINES, SKULL_CUTS),
    npc("Goto_HyruleCastle", "Event113", &[], &["Event33", "Event36", "Event38", "Event39", "Event40", "Event90", "Event150", "Event159", "Event197"]),
    npc("MiniGame_Diving", "Event247", &[], &["Event8", "Event36", "Event118", "Event121"]),
    npc("MiniGame_FrogTenors", "Event346", &["Event171", "Event277"], &["Event102", "Event103", "Event348"]),
    npc("MiniGame_HitTarget", "Event67", &[], &[]),
    Row { after: Some("Event181"), ..npc("Minigame_CatchCucco", "Event1", &[], &[]) },
    npc("Minigame_FindOutCucco", "Event206", &[], &["Event40", "Event43", "Event44"]),
    npc("Minigame_HorsebackArchery", "Event349", &["Event133"], &["Event121", "Event123", "Event125", "Event155", "Event201", "Event266"]),
    npc("Npc_Goron_006_Child", "Event54", &["Event94"], &[]),
    npc("Npc_Goron_Biggoron_Adult", "Event161", &[], &["Event60", "Event62", "Event65", "Event80", "Event85", "Event90", "Event111", "Event112", "Event113"]),
    npc("Npc_Hylia_001_Adult", "Event7", &[], &["Event13"]),
    npc("Npc_Kokiri_005_Child", "Event35", &["Event134"], &["Event31", "Event33", "Event46", "Event130", "Event131", "Event160"]),
    npc("Npc_SkullKid_Child", "Event2", &[], &[]),
    npc("Npc_SkullKid_Child_02", "Event93", &[], &[]),
    npc("SageOfWater", "Event81", &["Event225"], ZORA_CUTS),
    npc("SubEvent_FindRichard", "Event39", &[], &[]),
];
