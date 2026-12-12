use crate::error::Res;
use crate::settings::Settings;

pub mod calc;
pub mod qr;
pub mod score;
pub mod state;
pub mod ui;

pub const NUM: u16 = 770;
pub const SETTING: &str = "heat_mode";
pub const HUD_NUM: u16 = 771;
pub const HUD: &str = "heat_hud";
pub const QR_NUM: u16 = 772;
pub const QR_TITLE: &str = "heat_qr_title";
pub const MAX_RUNTIME_HEAT: i32 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum HudMode {
    #[default]
    On,
    ChangesOnly,
    Off,
}

impl HudMode {
    pub fn from_setting(v: &str) -> HudMode {
        match v {
            "changes_only" => HudMode::ChangesOnly,
            "off" => HudMode::Off,
            _ => HudMode::On,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            HudMode::On => "on",
            HudMode::ChangesOnly => "changes_only",
            HudMode::Off => "off",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Opts {
    pub on: bool,
    pub hud: HudMode,
    pub qr_title: bool,
}

impl Opts {
    pub fn read(s: &Settings) -> Res<Opts> {
        let on: bool = s.flag(SETTING)?;
        let hud: HudMode = HudMode::from_setting(s.text(HUD)?);
        let qr_title: bool = s.flag(QR_TITLE)?;
        Ok(Opts { on, hud, qr_title })
    }
}

pub fn notes(o: Opts, p: &calc::HeatPlan) -> Vec<String> {
    if !o.on {
        return Vec::new();
    }
    let qr: String = match p.summary().format_qr_payload(p.total_heat, true) {
        Ok(q) => q,
        Err(e) => format!("unavailable ({e})"),
    };
    let lock: &str = if p.starts_outside_house { "challenges locked from the start" } else { "challenges can be toggled in Link's House" };
    vec![
        format!("Seed Heat: {}", p.seed_heat),
        format!("Runtime Heat: {} of {MAX_RUNTIME_HEAT}", p.init_runtime_heat),
        format!("Total Heat: {}", p.total_heat),
        format!("Purity: Pure, {lock}"),
        format!("Heat QR: {qr}"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Value;

    #[test]
    fn hud_modes_round_trip_and_default_opts_are_off() {
        for m in [HudMode::On, HudMode::ChangesOnly, HudMode::Off] {
            assert_eq!(HudMode::from_setting(m.name()), m);
        }
        let o: Opts = Opts::read(&Settings::default()).unwrap();
        assert!(!o.on && o.qr_title);
        assert_eq!(o.hud, HudMode::On);
    }

    #[test]
    fn opts_follow_the_settings() {
        let mut s: Settings = Settings::default();
        s.set(SETTING, Value::Bool(true)).unwrap();
        s.set(HUD, Value::s("changes_only")).unwrap();
        s.set(QR_TITLE, Value::Bool(false)).unwrap();
        assert_eq!(Opts::read(&s).unwrap(), Opts { on: true, hud: HudMode::ChangesOnly, qr_title: false });
        s.set(HUD, Value::s("off")).unwrap();
        assert_eq!(Opts::read(&s).unwrap().hud, HudMode::Off);
    }

    #[test]
    fn notes_sum_up_the_plan_only_when_heat_is_on() {
        let p: calc::HeatPlan = calc::HeatPlan {
            seed_heat: 7,
            init_runtime_heat: 5,
            total_heat: 12,
            seed_hash: "0A1B2C3D4E5F".to_string(),
            starts_outside_house: false,
            runtime_active: [true, true, false, false, false, false, false, false],
            static_lines: Vec::new(),
        };
        assert!(notes(Opts::default(), &p).is_empty());
        let n: Vec<String> = notes(Opts { on: true, hud: HudMode::On, qr_title: true }, &p);
        assert_eq!(
            n,
            vec![
                "Seed Heat: 7".to_string(),
                "Runtime Heat: 5 of 20".to_string(),
                "Total Heat: 12".to_string(),
                "Purity: Pure, challenges can be toggled in Link's House".to_string(),
                "Heat QR: 0A1B2C3D4E5F/12P".to_string(),
            ]
        );
    }
}
