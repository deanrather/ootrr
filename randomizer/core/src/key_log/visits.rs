use super::card::Card;

pub const TEMPLE: &str = "OOTRR_Visited_TimeTemple";
pub const CASTLE: &str = "OOTRR_Visited_GanonCastle";
pub const ZORA_RIVER: &str = "OOTRR_Visited_ZoraRiver";
pub const INSIDE_CASTLE: &str = "OOTRR_Visited_InsideGanonCastle";

const RIVER: [&str; 5] =
    ["Dm_SY_BancChangeArrive_ZoraRiver_01_Under", "ZoraRiver_ArriveFromLostWood", "ZoraRiver_ArriveFromZoraDomain", "Dm_SY_BancChangeArrive_HyruleField_03_Land", "Dm_SY_BancChangeArrive_LostWood_01"];

pub const ARRIVALS: [(&str, &[&str]); 4] = [
    (TEMPLE, &["Dm_SY_BancChangeArrive_Market", "Dm_SY_BancChangeArrive_Market_01", "Dm_SY_BancChangeArrive_Market_02", "Dm_SY_BancChangeArrive_Market_03"]),
    (CASTLE, &["GanonCastle_Adult_Field_Entry", "Dm_SY_BancChangeArrive_GanonCastle_01", "Dm_SY_BancChangeArrive_GanonCastle_02"]),
    (ZORA_RIVER, &RIVER),
    (INSIDE_CASTLE, &["Dm_SY_BancChangeArrive_InsideGanonCastle_01"]),
];

pub fn flags(cards: &[Card]) -> Vec<String> {
    let read = |f: &str| -> bool { cards.iter().any(|c| c.unlock.as_deref() == Some(f)) };
    ARRIVALS.iter().filter(|(f, _)| read(f)).map(|(f, _)| f.to_string()).collect()
}

pub fn entries(flags: &[String]) -> Vec<(&'static str, &'static str)> {
    ARRIVALS.iter().filter(|(f, _)| flags.iter().any(|x| x == f)).flat_map(|(f, names)| names.iter().map(move |n| (*n, *f))).collect()
}
