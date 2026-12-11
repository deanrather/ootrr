use crate::settings::{Settings, Value};

pub mod calc;
pub mod score;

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
    pub fn read(s: &Settings) -> Opts {
        let on: bool = matches!(s.get(SETTING), Some(Value::Bool(true)));
        let hud: HudMode = match s.get(HUD) {
            Some(Value::Str(v)) => HudMode::from_setting(v),
            _ => HudMode::default(),
        };
        let qr_title: bool = matches!(s.get(QR_TITLE), Some(Value::Bool(true)));
        Opts { on, hud, qr_title }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hud_modes_round_trip_and_default_opts_are_off() {
        for m in [HudMode::On, HudMode::ChangesOnly, HudMode::Off] {
            assert_eq!(HudMode::from_setting(m.name()), m);
        }
        let o: Opts = Opts::read(&Settings::default());
        assert!(!o.on && !o.qr_title);
        assert_eq!(o.hud, HudMode::On);
    }
}
