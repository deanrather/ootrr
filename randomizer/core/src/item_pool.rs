pub mod cures;
pub mod flask;
pub mod free_pairs;
pub mod junk_fill;
pub mod need;
pub mod nut;
pub mod pair_flow;
pub mod pair_logic;
pub mod upgrades;

use crate::error::{Error as E, Res};
use crate::settings::{Setting, Settings};

pub(crate) const SETTING: &str = "item_pool";
pub(crate) const NUM: u16 = 788;
pub(crate) const TIP: &str = "How many upgrades and supplies fill the item pool. Plentiful and Ludicrous add extra major items, Generous upgrades supplies, and Scarce and Minimal cut optional upgrades, hearts, and heart or ammo world drops. Extra supplies turn into Rupees when your bags or meters are already full.";

const MODES: [(Mode, &str); 6] = [
    (Mode::Ludicrous, "Ludicrous"),
    (Mode::Plentiful, "Plentiful"),
    (Mode::Generous, "Generous"),
    (Mode::Balanced, "Balanced"),
    (Mode::Scarce, "Scarce"),
    (Mode::Minimal, "Minimal"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mode {
    Ludicrous,
    Plentiful,
    Generous,
    #[default]
    Balanced,
    Scarce,
    Minimal,
}

impl Mode {
    pub(crate) fn parse(id: &str) -> Option<Mode> {
        MODES.iter().map(|(m, _)| *m).find(|m| m.as_str() == id)
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Mode::Ludicrous => "ludicrous",
            Mode::Plentiful => "plentiful",
            Mode::Generous => "generous",
            Mode::Balanced => "balanced",
            Mode::Scarce => "scarce",
            Mode::Minimal => "minimal",
        }
    }

    pub(crate) fn read(s: &Settings) -> Res<Mode> {
        let id: &str = s.text(SETTING)?;
        Mode::parse(id).ok_or_else(|| E::Msg(format!("{SETTING} is {id}, which is not a known choice")))
    }

    pub(crate) fn cuts_world_drops(self) -> bool {
        matches!(self, Mode::Scarce | Mode::Minimal)
    }
}

pub(crate) fn setting() -> Setting {
    let s: Setting = Setting::choice(NUM, SETTING, "shuffle", "Item Pool", Mode::default().as_str()).tip(TIP);
    MODES.iter().fold(s, |s, (m, label)| s.opt(m.as_str(), label, ""))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::Json;
    use crate::settings::menu::{control, Control, IN_DEV};
    use crate::settings::{list, schema, scores, Value};
    use crate::slice::support::plan;

    const IDS: [&str; 6] = ["ludicrous", "plentiful", "generous", "balanced", "scarce", "minimal"];

    fn with(id: &str) -> Settings {
        let mut s: Settings = Settings::default();
        s.set(SETTING, Value::s(id)).unwrap();
        s
    }

    #[test]
    fn feat_item_pool_is_balanced_by_default_and_old_settings_strings_stay_the_same() {
        let s: Settings = Settings::default();
        assert_eq!(s.text(SETTING).unwrap(), "balanced");
        assert_eq!(s.encode().unwrap(), "OOTRR1-EYAQCJYBAEZQCAKOAEBGSAIAQ4AQCAH2AEAQB35B");
        assert_eq!(with("balanced").encode().unwrap(), s.encode().unwrap());
        assert_eq!(Settings::decode(&s.encode().unwrap()).unwrap().settings.text(SETTING).unwrap(), "balanced");
    }

    #[test]
    fn feat_every_item_pool_choice_survives_the_settings_string_and_reaches_the_plan() {
        let shown: Vec<&str> = schema().get(SETTING).unwrap().choices.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(shown, IDS);
        let want: [Mode; 6] = [Mode::Ludicrous, Mode::Plentiful, Mode::Generous, Mode::Balanced, Mode::Scarce, Mode::Minimal];
        let mut seen: Vec<String> = Vec::new();
        for (id, mode) in IDS.into_iter().zip(want) {
            let text: String = with(id).encode().unwrap();
            let back: Settings = Settings::decode(&text).unwrap().settings;
            assert_eq!(back.text(SETTING).unwrap(), id);
            assert_eq!(plan(&back).unwrap().item_pool, mode, "{id}");
            assert!(!seen.contains(&text), "{id}");
            seen.push(text);
        }
        assert_eq!(Mode::parse("Balanced"), None);
    }

    #[test]
    fn feat_item_pool_has_its_own_number_page_and_short_tooltip() {
        let s: &Setting = schema().get(SETTING).unwrap();
        assert_eq!((s.num, s.label.as_str(), s.tip.as_str()), (788, "Item Pool", TIP));
        assert_eq!(schema().settings.iter().filter(|x| x.num == NUM).count(), 1);
        assert!(list::retired_num(NUM).is_none() && !list::retired_id(SETTING));
        assert!(TIP.split_whitespace().count() <= 50 && !TIP.contains(';'));
        let at: Control = control(SETTING).unwrap();
        assert_eq!((at.page.id, at.page.heading), ("item_pool", IN_DEV));
    }

    #[test]
    fn feat_item_pool_choices_carry_the_approved_scores() {
        let row: &Json = scores::of(SETTING).unwrap();
        let num = |id: &str, kind: &str| row.get(id).and_then(|x| x.get(kind)).and_then(Json::as_i64).unwrap_or(0);
        let got: Vec<(i64, i64)> = IDS.iter().map(|id| (num(id, "randomness"), num(id, "difficulty"))).collect();
        assert_eq!(got, [(8, -15), (3, -8), (0, -3), (0, 0), (-1, 25), (-3, 40)]);
    }
}
