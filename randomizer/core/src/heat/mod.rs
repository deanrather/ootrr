use crate::entropy::EntropyScore;
use crate::error::Res;
use crate::settings::Settings;

pub mod calc;
pub mod gameover;
pub mod hud;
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
        assert!(!off.on);
        let mut s: Settings = Settings::default();
        s.set(SETTING, Value::Bool(true)).unwrap();
        let on: Opts = Opts::read(&s).unwrap();
        assert!(on.on);
    }

    #[test]
    fn notes_are_empty_when_off_hide_zero_heat_and_show_both_when_active() {
        let def: Settings = Settings::default();
        let h0: calc::HeatScore = calc::score(&def).unwrap();
        let e0: EntropyScore = entropy_score(&def);
        assert_eq!(notes(Opts { on: true }, &h0, &e0), vec![format!("Entropy: {} ({})", e0.total, e0.tier)]);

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
