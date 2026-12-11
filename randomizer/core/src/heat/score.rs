use crate::error::{Error as E, Res};

pub const QR_MAX: usize = 20;
pub const QR_CHARS: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScoreKind {
    Heat,
    Entropy,
}

impl ScoreKind {
    pub fn tag(self) -> &'static str {
        match self {
            ScoreKind::Heat => "HEAT",
            ScoreKind::Entropy => "ENTROPY",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreLine {
    pub id: &'static str,
    pub label: &'static str,
    pub points: i32,
    pub runtime_flag: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreSummary {
    pub kind: ScoreKind,
    pub tag: &'static str,
    pub base_points: i32,
    pub runtime_points: i32,
    pub lines: Vec<ScoreLine>,
    pub seed_hash: String,
}

impl ScoreSummary {
    pub fn from_parts(kind: ScoreKind, tag: &'static str, base_points: i32, runtime_points: i32, lines: Vec<ScoreLine>, seed_hash: String) -> ScoreSummary {
        ScoreSummary { kind, tag, base_points, runtime_points, lines, seed_hash }
    }

    pub fn total(&self) -> i32 {
        self.base_points + self.runtime_points
    }

    pub fn format_location_card(&self, current: i32, start: i32, pure: bool) -> String {
        if pure {
            format!("{}: {current} PURE", self.tag)
        } else {
            format!("{}: {current}/{start} LOWERED", self.tag)
        }
    }

    pub fn pause_headline(&self, current: i32, start: i32, pure: bool) -> String {
        if pure {
            format!("{} {current} (pure)", self.tag)
        } else {
            format!("{} {current} (lowered from {start})", self.tag)
        }
    }

    pub fn format_qr_payload(&self, points: i32, pure: bool) -> Res<String> {
        let mark: char = if pure { 'P' } else { 'L' };
        let out: String = format!("{}/{points}{mark}", self.seed_hash);
        if out.len() > QR_MAX {
            return Err(E::Msg(format!("QR payload {out} is longer than {QR_MAX} characters")));
        }
        if let Some(c) = out.chars().find(|c| !QR_CHARS.contains(*c)) {
            return Err(E::Msg(format!("QR payload {out} has {c:?}, which is not QR alphanumeric")));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(kind: ScoreKind) -> ScoreSummary {
        let lines: Vec<ScoreLine> = vec![ScoreLine { id: "a", label: "A", points: 3, runtime_flag: None }, ScoreLine { id: "b", label: "B", points: 2, runtime_flag: Some("Flag_B") }];
        ScoreSummary::from_parts(kind, kind.tag(), 3, 2, lines, "0A1B2C3D4E5F".to_string())
    }

    #[test]
    fn total_adds_base_and_runtime_points() {
        assert_eq!(sample(ScoreKind::Heat).total(), 5);
    }

    #[test]
    fn heat_cards_and_headlines_read_pure_or_lowered() {
        let s: ScoreSummary = sample(ScoreKind::Heat);
        assert_eq!(s.format_location_card(5, 5, true), "HEAT: 5 PURE");
        assert_eq!(s.format_location_card(3, 5, false), "HEAT: 3/5 LOWERED");
        assert_eq!(s.pause_headline(5, 5, true), "HEAT 5 (pure)");
        assert_eq!(s.pause_headline(3, 5, false), "HEAT 3 (lowered from 5)");
    }

    #[test]
    fn entropy_uses_the_same_contract() {
        let s: ScoreSummary = sample(ScoreKind::Entropy);
        assert_eq!(s.kind, ScoreKind::Entropy);
        assert_eq!(s.format_location_card(12, 12, true), "ENTROPY: 12 PURE");
        assert_eq!(s.format_location_card(7, 12, false), "ENTROPY: 7/12 LOWERED");
        assert_eq!(s.format_qr_payload(12, true).unwrap(), "0A1B2C3D4E5F/12P");
    }

    #[test]
    fn qr_payload_fits_and_rejects_bad_input() {
        let s: ScoreSummary = sample(ScoreKind::Heat);
        let p: String = s.format_qr_payload(120, false).unwrap();
        assert_eq!(p, "0A1B2C3D4E5F/120L");
        assert!(p.len() <= QR_MAX);
        assert!(s.format_qr_payload(1_000_000, true).is_err());
        let mut low: ScoreSummary = s.clone();
        low.seed_hash = "abc".to_string();
        assert!(low.format_qr_payload(1, true).is_err());
    }
}
