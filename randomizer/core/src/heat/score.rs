use crate::entropy::{CategoryScore, EntropyScore};
use crate::heat::calc::HeatScore;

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
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreSummary {
    pub kind: ScoreKind,
    pub tag: &'static str,
    pub total: u32,
    pub tier: &'static str,
    pub lines: Vec<ScoreLine>,
}

impl ScoreSummary {
    pub fn from_heat(h: &HeatScore) -> ScoreSummary {
        ScoreSummary {
            kind: ScoreKind::Heat,
            tag: ScoreKind::Heat.tag(),
            total: h.total,
            tier: h.tier,
            lines: h.lines.clone(),
        }
    }

    pub fn from_entropy(e: &EntropyScore) -> ScoreSummary {
        let lines: Vec<ScoreLine> = e
            .categories
            .iter()
            .map(|c: &CategoryScore| ScoreLine { id: c.id, label: c.label, points: c.points })
            .collect();
        ScoreSummary {
            kind: ScoreKind::Entropy,
            tag: ScoreKind::Entropy.tag(),
            total: e.total,
            tier: e.tier,
            lines,
        }
    }
}

pub fn format_hud_line(heat: u32, entropy: u32) -> String {
    if heat == 0 {
        format!("Entropy {entropy}")
    } else {
        format!("Heat {heat}  Entropy {entropy}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entropy::score as entropy_score;
    use crate::heat::calc::score as heat_score;
    use crate::settings::{Settings, Value};

    #[test]
    fn summaries_adapt_heat_and_entropy_with_matching_totals() {
        let mut s: Settings = Settings::default();
        s.set("damage_taken", Value::s("one_hit")).unwrap();
        s.set("no_heart_drops", Value::Bool(true)).unwrap();
        let h: HeatScore = heat_score(&s).unwrap();
        let hs: ScoreSummary = ScoreSummary::from_heat(&h);
        assert_eq!(hs.kind, ScoreKind::Heat);
        assert_eq!(hs.tag, "HEAT");
        assert_eq!(hs.total, h.total);
        assert_eq!(hs.tier, h.tier);
        assert_eq!(hs.lines.iter().map(|l| l.points).sum::<i32>().clamp(0, 100) as u32, hs.total);

        let e: EntropyScore = entropy_score(&s);
        let es: ScoreSummary = ScoreSummary::from_entropy(&e);
        assert_eq!(es.kind, ScoreKind::Entropy);
        assert_eq!(es.tag, "ENTROPY");
        assert_eq!(es.total, e.total);
        assert_eq!(es.tier, e.tier);
        assert_eq!(es.lines.len(), 5);
        assert_eq!(es.lines.iter().map(|l| l.points).sum::<i32>().clamp(0, 100) as u32, es.total);
    }

    #[test]
    fn hud_line_omits_heat_only_when_zero() {
        assert_eq!(format_hud_line(0, 49), "Entropy 49");
        assert_eq!(format_hud_line(0, 0), "Entropy 0");
        assert_eq!(format_hud_line(16, 49), "Heat 16  Entropy 49");
    }
}
