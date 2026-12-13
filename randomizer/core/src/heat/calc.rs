use crate::error::Res;
use crate::heat::score::ScoreLine;
use crate::heat::weights::{eval_heat, HeatEval};
use crate::json::Json;
use crate::settings::{Loaded, Settings};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeatScore {
    pub total: u32,
    pub tier: &'static str,
    pub lines: Vec<ScoreLine>,
}

impl HeatScore {
    pub const TAG: &'static str = "HEAT";

    pub fn summary_json(&self) -> Json {
        let rows: Vec<Json> = self
            .lines
            .iter()
            .map(|l: &ScoreLine| {
                Json::obj()
                    .with("id", l.id.into())
                    .with("label", l.label.into())
                    .with("points", Json::Int(l.points as i64))
            })
            .collect();
        Json::obj()
            .with("total", Json::Int(self.total as i64))
            .with("tier", self.tier.into())
            .with("lines", Json::Arr(rows))
    }
}

pub fn tier_for(total: u32) -> &'static str {
    match total {
        0 => "Vanilla",
        1..=15 => "Mild",
        16..=35 => "Spicy",
        36..=55 => "Brutal",
        56..=79 => "Nightmare",
        _ => "Inferno",
    }
}

pub fn score(s: &Settings) -> Res<HeatScore> {
    let ev: HeatEval = eval_heat(s)?;
    Ok(HeatScore { total: ev.total, tier: tier_for(ev.total), lines: ev.lines })
}

pub fn score_string(raw: &str) -> Res<HeatScore> {
    let loaded: Loaded = Settings::decode(raw)?;
    score(&loaded.settings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty as d;
    use crate::entropy::ownership::{owner, ownership_table, Owner};
    use crate::frost;
    use crate::settings::{schema, Kind, Setting, Value};

    fn with(vals: &[(&str, Value)]) -> Settings {
        let mut s: Settings = Settings::default();
        for (k, v) in vals {
            s.set(k, v.clone()).unwrap();
        }
        s
    }

    fn alt_value(st: &Setting, cur: &Value) -> Value {
        match (&st.kind, cur) {
            (Kind::Toggle, Value::Bool(b)) => Value::Bool(!b),
            (Kind::Choice, Value::Str(cur)) => {
                let pick: &str = st
                    .choices
                    .iter()
                    .rev()
                    .find(|c| c.id != *cur && !c.hidden)
                    .map(|c| c.id.as_str())
                    .unwrap();
                Value::s(pick)
            }
            (Kind::Number, Value::Int(cur)) => {
                let target: i64 = if *cur < st.max { st.max } else { st.min };
                Value::Int(target)
            }
            _ => panic!("unexpected kind for {}", st.id),
        }
    }

    #[test]
    fn default_settings_score_zero_and_tiers_match_bands() {
        let h: HeatScore = score(&Settings::default()).unwrap();
        assert_eq!(h.total, 0);
        assert_eq!(h.tier, "Vanilla");
        assert!(h.lines.is_empty());
        assert_eq!(tier_for(0), "Vanilla");
        assert_eq!(tier_for(1), "Mild");
        assert_eq!(tier_for(15), "Mild");
        assert_eq!(tier_for(16), "Spicy");
        assert_eq!(tier_for(35), "Spicy");
        assert_eq!(tier_for(36), "Brutal");
        assert_eq!(tier_for(55), "Brutal");
        assert_eq!(tier_for(56), "Nightmare");
        assert_eq!(tier_for(79), "Nightmare");
        assert_eq!(tier_for(80), "Inferno");
        assert_eq!(tier_for(100), "Inferno");
    }

    #[test]
    fn lines_sum_to_total_and_summary_json_matches() {
        let s: Settings = with(&[
            (d::HEALTH, Value::Int(500)),
            (d::DAMAGE, Value::Int(500)),
            (d::HURT, Value::s("one_hit")),
            (d::NO_HEARTS, Value::Bool(true)),
            (d::MORE, Value::Int(1000)),
            (frost::SETTING, Value::Bool(true)),
            (frost::COUNT, Value::Int(frost::MAX)),
        ]);
        let h: HeatScore = score(&s).unwrap();
        let sum: i32 = h.lines.iter().map(|l: &ScoreLine| l.points).sum();
        assert_eq!(sum as u32, h.total);
        assert_eq!(h.total, 9 + 9 + 14 + 3 + 7 + 2 + 3);
        assert_eq!(h.tier, "Brutal");

        let j: Json = h.summary_json();
        assert_eq!(j.get("total").and_then(Json::as_i64), Some(h.total as i64));
        assert_eq!(j.get("tier").and_then(Json::as_str), Some(h.tier));
        let rows: &[Json] = j.get("lines").and_then(Json::as_arr).unwrap();
        assert_eq!(rows.len(), h.lines.len());
        for (row, line) in rows.iter().zip(&h.lines) {
            assert_eq!(row.get("id").and_then(Json::as_str), Some(line.id));
            assert_eq!(row.get("label").and_then(Json::as_str), Some(line.label));
            assert_eq!(row.get("points").and_then(Json::as_i64), Some(line.points as i64));
        }

        let enc: String = s.encode().unwrap();
        assert_eq!(score_string(&enc).unwrap(), h);
    }

    #[test]
    fn scaled_choices_negative_deltas_and_ice_trap_rules_score_as_specified() {
        let easy_hp: HeatScore = score(&with(&[(d::HEALTH, Value::Int(25))])).unwrap();
        assert_eq!(easy_hp.total, 0);
        assert_eq!(easy_hp.lines[0].points, -10);
        assert_eq!(score(&with(&[(d::HEALTH, Value::Int(500))])).unwrap().total, 9);
        assert_eq!(score(&with(&[(d::DAMAGE, Value::Int(500))])).unwrap().total, 9);
        assert_eq!(score(&with(&[(d::SPEED, Value::Int(200))])).unwrap().total, 4);
        assert_eq!(score(&with(&[(d::MORE, Value::Int(1000))])).unwrap().total, 7);

        for (v, want) in [("normal", 0), ("double", 3), ("quadruple", 6), ("one_hit", 14), ("god", 0)] {
            assert_eq!(score(&with(&[(d::HURT, Value::s(v))])).unwrap().total, want, "{v}");
        }
        for (v, want) in [("off", 0), ("very_easy", 0), ("easy", 1), ("shuffle", 2), ("random", 3), ("hard", 4), ("very_hard", 6)] {
            assert_eq!(score(&with(&[(d::RANDOMIZER, Value::s(v))])).unwrap().total, want, "{v}");
        }
        for (v, want) in [("off", 0), ("mild", 1), ("wild", 2)] {
            assert_eq!(score(&with(&[(d::SIZES, Value::s(v))])).unwrap().total, want, "{v}");
        }
        for (v, want) in [("off", 0), ("three_quarters", 1), ("half", 2)] {
            assert_eq!(score(&with(&[(d::timers::SETTING, Value::s(v))])).unwrap().total, want, "{v}");
        }

        assert_eq!(score(&with(&[(frost::COUNT, Value::Int(frost::MAX))])).unwrap().total, 0);
        assert_eq!(score(&with(&[(frost::SETTING, Value::Bool(true))])).unwrap().total, 2);
        assert_eq!(score(&with(&[(frost::SETTING, Value::Bool(true)), (frost::COUNT, Value::Int(frost::MAX))])).unwrap().total, 5);
    }

    #[test]
    fn every_active_heat_setting_increases_score() {
        let heat_ids: Vec<&str> = ownership_table()
            .iter()
            .filter(|(_, o)| *o == Owner::Heat)
            .map(|(id, _)| *id)
            .collect();
        assert_eq!(heat_ids.len(), 32);

        for id in heat_ids {
            let st: &Setting = schema().get(id).unwrap();
            assert_eq!(owner(&st.id), Some(Owner::Heat));
            let mut base: Settings = Settings::default();
            if id == frost::COUNT {
                base.set(frost::SETTING, Value::Bool(true)).unwrap();
            }
            if id == d::SIZES_HEALTH {
                base.set(d::SIZES, Value::s("wild")).unwrap();
            }
            let cur: Value = base.get(id).unwrap().clone();
            let alt: Value = if id == d::HURT { Value::s("one_hit") } else { alt_value(st, &cur) };
            let mut next: Settings = base.clone();
            next.set(id, alt).unwrap();
            let before: HeatScore = score(&base).unwrap();
            let after: HeatScore = score(&next).unwrap();
            assert!(after.total > before.total, "heat setting {id} did not increase score ({} -> {})", before.total, after.total);
            assert_eq!(after.lines.iter().map(|l| l.points).sum::<i32>().clamp(0, 100) as u32, after.total);
        }
    }
}
