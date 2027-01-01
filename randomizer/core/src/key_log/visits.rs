use super::card::Card;

pub const TEMPLE: &str = "OOTRR_Visited_TimeTemple";
pub const CASTLE: &str = "OOTRR_Visited_GanonCastle";

pub const ARRIVALS: [(&str, &[&str]); 2] = [
    (TEMPLE, &["Dm_SY_BancChangeArrive_Market", "Dm_SY_BancChangeArrive_Market_01", "Dm_SY_BancChangeArrive_Market_02", "Dm_SY_BancChangeArrive_Market_03"]),
    (CASTLE, &["GanonCastle_Adult_Field_Entry", "Dm_SY_BancChangeArrive_GanonCastle_01", "Dm_SY_BancChangeArrive_GanonCastle_02"]),
];

pub fn flags(cards: &[Card]) -> Vec<String> {
    let read = |f: &str| -> bool { cards.iter().any(|c| c.unlock.as_deref() == Some(f)) };
    ARRIVALS.iter().filter(|(f, _)| read(f)).map(|(f, _)| f.to_string()).collect()
}

pub fn entries(flags: &[String]) -> Vec<(&'static str, &'static str)> {
    ARRIVALS.iter().filter(|(f, _)| flags.iter().any(|x| x == f)).flat_map(|(f, names)| names.iter().map(move |n| (*n, *f))).collect()
}
