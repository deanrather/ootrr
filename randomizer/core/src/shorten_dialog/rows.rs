#[derive(Debug)]
pub(crate) struct Row {
    pub flow: &'static str,
    pub line: &'static str,
    pub within: &'static [&'static str],
}

const fn row(flow: &'static str, line: &'static str) -> Row {
    Row { flow, line, within: &[] }
}

const fn part(flow: &'static str, line: &'static str, within: &'static [&'static str]) -> Row {
    Row { flow, line, within }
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
