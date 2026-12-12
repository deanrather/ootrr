use crate::entropy::EntropyScore;
use crate::error::Res;
use crate::settings::Settings;

pub mod calc;
pub mod score;
pub mod state;
pub mod ui;

pub const NUM: u16 = 770;
pub const SETTING: &str = "heat_mode";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Opts {
    pub on: bool,
}

impl Opts {
    pub fn read(s: &Settings) -> Res<Opts> {
        let on: bool = s.flag(SETTING)?;
        Ok(Opts { on })
    }
}

pub fn notes(o: Opts, h: &calc::HeatScore, e: &EntropyScore) -> Vec<String> {
    if !o.on {
        return Vec::new();
    }
    vec![
        format!("Heat: {} ({})", h.total, h.tier),
        format!("Entropy: {} ({})", e.total, e.tier),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entropy::score as entropy_score;
    use crate::settings::Value;

    #[test]
    fn default_opts_are_off_and_read_follows_setting() {
        let off: Opts = Opts::read(&Settings::default()).unwrap();
        assert!(!off.on);
        let mut s: Settings = Settings::default();
        s.set(SETTING, Value::Bool(true)).unwrap();
        let on: Opts = Opts::read(&s).unwrap();
        assert!(on.on);
    }

    #[test]
    fn notes_are_empty_when_off_and_show_heat_and_entropy_when_on() {
        let mut s: Settings = Settings::default();
        s.set("damage_taken", Value::s("one_hit")).unwrap();
        let h: calc::HeatScore = calc::score(&s).unwrap();
        let e: EntropyScore = entropy_score(&s);
        assert!(notes(Opts::default(), &h, &e).is_empty());
        let out: Vec<String> = notes(Opts { on: true }, &h, &e);
        assert_eq!(
            out,
            vec![
                format!("Heat: {} ({})", h.total, h.tier),
                format!("Entropy: {} ({})", e.total, e.tier),
            ]
        );
    }
}
