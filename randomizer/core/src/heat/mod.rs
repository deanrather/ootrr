use crate::entropy::EntropyScore;
use crate::error::{Error as E, Res};
use crate::settings::Settings;

pub mod calc;
pub mod gameover;
pub mod longshot_hud;
pub mod score;
pub mod state;
pub mod ui;
pub mod weights;

pub const NUM: u16 = 770;
pub const SETTING: &str = "heat_mode";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BadgeMode {
    #[default]
    Off,
    Hud,
    Always,
}

impl BadgeMode {
    pub fn is_on(self) -> bool {
        self != BadgeMode::Off
    }

    pub fn as_str(self) -> &'static str {
        match self {
            BadgeMode::Off => "off",
            BadgeMode::Hud => "hud",
            BadgeMode::Always => "always",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Opts {
    pub mode: BadgeMode,
}

impl Opts {
    pub fn is_on(self) -> bool {
        self.mode.is_on()
    }

    pub fn read(s: &Settings) -> Res<Opts> {
        let mode: BadgeMode = match s.text(SETTING)? {
            "off" => BadgeMode::Off,
            "hud" => BadgeMode::Hud,
            "always" => BadgeMode::Always,
            v => return Err(E::Msg(format!("{SETTING} has no choice {v}"))),
        };
        Ok(Opts { mode })
    }
}

pub fn notes(o: Opts, h: &calc::HeatScore, e: &EntropyScore) -> Vec<String> {
    if !o.is_on() {
        return Vec::new();
    }
    let mut out: Vec<String> = Vec::with_capacity(2);
    if h.total > 0 {
        out.push(format!("Heat: {} ({})", h.total, h.tier));
    }
    out.push(format!("Entropy: {} ({})", e.total, e.tier));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entropy::score as entropy_score;
    use crate::settings::Value;

    #[test]
    fn default_opts_are_off_and_read_follows_setting() {
        let off: Opts = Opts::read(&Settings::default()).unwrap();
        assert_eq!(off.mode, BadgeMode::Off);
        assert!(!off.is_on());
        assert_eq!(off.mode.as_str(), "off");

        let mut s: Settings = Settings::default();
        s.set(SETTING, Value::s("hud")).unwrap();
        let hud: Opts = Opts::read(&s).unwrap();
        assert_eq!(hud.mode, BadgeMode::Hud);
        assert!(hud.is_on());
        assert_eq!(hud.mode.as_str(), "hud");

        s.set(SETTING, Value::s("always")).unwrap();
        let always: Opts = Opts::read(&s).unwrap();
        assert_eq!(always.mode, BadgeMode::Always);
        assert!(always.is_on());
        assert_eq!(always.mode.as_str(), "always");
    }

    #[test]
    fn notes_are_empty_when_off_hide_zero_heat_and_show_both_when_active() {
        let def: Settings = Settings::default();
        let h0: calc::HeatScore = calc::score(&def).unwrap();
        let e0: EntropyScore = entropy_score(&def);
        assert_eq!(notes(Opts { mode: BadgeMode::Hud }, &h0, &e0), vec![format!("Entropy: {} ({})", e0.total, e0.tier)]);

        let mut s: Settings = Settings::default();
        s.set("damage_taken", Value::s("one_hit")).unwrap();
        let h: calc::HeatScore = calc::score(&s).unwrap();
        let e: EntropyScore = entropy_score(&s);
        assert!(notes(Opts::default(), &h, &e).is_empty());
        let out: Vec<String> = notes(Opts { mode: BadgeMode::Always }, &h, &e);
        assert_eq!(
            out,
            vec![
                format!("Heat: {} ({})", h.total, h.tier),
                format!("Entropy: {} ({})", e.total, e.tier),
            ]
        );
    }
}
