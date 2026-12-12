use crate::difficulty as d;
use crate::enemy_rando::swap_mix::{self as mix, Mix};
use crate::error::Res;
use crate::frost;
use crate::heat::score::ScoreLine;
use crate::json::Json;
use crate::settings::{Loaded, Settings};

const TOGGLES: [(&str, &str, u32); 22] = [
    (d::NO_HEARTS, "No heart drops", 3),
    (d::NO_FAIRIES, "No gossip fairies", 1),
    (d::NO_AMMO, "Limited ammo", 2),
    (d::LOSE_HEART, "Lose heart on death", 3),
    (d::NO_BOTTLES, "No bottles during combat", 3),
    (d::REGEN, "Enemies regen health", 2),
    (d::MINIBOSSES, "Bosses spawn minibosses", 2),
    (d::MINIONS, "Bosses spawn minions", 2),
    (d::NO_DUPES, "No dupe items", 1),
    (d::RESPAWN, "Enemies respawn sooner", 2),
    (d::NO_TARGET, "No Z-targeting", 4),
    (d::FAIRY_HELPS, "Fairies help enemies", 1),
    (d::BACKUP, "Enemies call for backup", 3),
    (d::GATES, "Enemies block the way", 2),
    (d::CUCCO, "Short-tempered cuccos", 2),
    (d::BOWLING, "Unbreakable bowling grass", 1),
    (d::FIREBALLS, "Fireball storms", 3),
    (d::VOLVAGIA, "Volvagia roams", 1),
    (d::MEGA_LIKE, "Mega Like Likes", 1),
    (d::SIZES_HEALTH, "Health follows size", 1),
    (d::FUSES, "Random fuses", 1),
    (d::TALON, "Harder Talon cuccos", 1),
];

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
        1..=5 => "Mild",
        6..=14 => "Spicy",
        15..=29 => "Brutal",
        30..=49 => "Nightmare",
        _ => "Inferno",
    }
}

fn scaled(pct: i64, step: i64, max: i64) -> u32 {
    if pct > d::NORMAL {
        ((pct - d::NORMAL) / step).clamp(1, max) as u32
    } else {
        0
    }
}

fn mix_points(v: &str) -> u32 {
    if v == mix::OFF || v == "vanilla" {
        return 0;
    }
    match Mix::from_setting(v) {
        Mix::Vanilla => 0,
        Mix::Easier => 1,
        Mix::Shuffle => 2,
        Mix::PureRandom => 3,
        Mix::Harder => 4,
        Mix::Nightmare => 6,
    }
}

pub fn score(s: &Settings) -> Res<HeatScore> {
    let hurt: u32 = match s.text(d::HURT)? {
        "double" => 3,
        "quadruple" => 6,
        "one_hit" => 12,
        _ => 0,
    };
    let sizes: u32 = match s.text(d::SIZES)? {
        "mild" => 1,
        "wild" => 2,
        _ => 0,
    };
    let timers: u32 = match s.text(d::timers::SETTING)? {
        "three_quarters" => 1,
        "half" => 2,
        _ => 0,
    };
    let ice_traps: bool = s.flag(frost::SETTING)?;
    let ice_count: i64 = s.int(frost::COUNT)?;
    let extra_ice: u32 = if ice_traps && ice_count > frost::DEFAULT {
        (ice_count - frost::DEFAULT).clamp(1, 3) as u32
    } else {
        0
    };
    let mut all: Vec<(&'static str, &'static str, u32)> = vec![
        (d::HEALTH, "Enemy health", scaled(s.int(d::HEALTH)?, 50, 8)),
        (d::DAMAGE, "Enemy damage", scaled(s.int(d::DAMAGE)?, 50, 8)),
        (d::HURT, "Damage Link takes", hurt),
        (d::SPEED, "Enemy speed", scaled(s.int(d::SPEED)?, 25, 4)),
        (d::RANDOMIZER, "Random enemies", mix_points(s.text(d::RANDOMIZER)?)),
        (d::SIZES, "Random enemy sizes", sizes),
        (d::timers::SETTING, "Shorter timers", timers),
        (d::MORE, "More enemies", scaled(s.int(d::MORE)?, 150, 6)),
        (frost::SETTING, "Ice traps", if ice_traps { 2 } else { 0 }),
        (frost::COUNT, "Extra ice traps", extra_ice),
    ];
    for (id, label, points) in TOGGLES {
        all.push((id, label, if s.flag(id)? { points } else { 0 }));
    }
    let lines: Vec<ScoreLine> = all
        .into_iter()
        .filter(|l| l.2 > 0)
        .map(|(id, label, points)| ScoreLine { id, label, points })
        .collect();
    let total: u32 = lines.iter().map(|l: &ScoreLine| l.points).sum();
    Ok(HeatScore { total, tier: tier_for(total), lines })
}

pub fn score_string(raw: &str) -> Res<HeatScore> {
    let loaded: Loaded = Settings::decode(raw)?;
    score(&loaded.settings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entropy::ownership::{owner, ownership_table, Owner};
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
        assert_eq!(tier_for(5), "Mild");
        assert_eq!(tier_for(6), "Spicy");
        assert_eq!(tier_for(14), "Spicy");
        assert_eq!(tier_for(15), "Brutal");
        assert_eq!(tier_for(29), "Brutal");
        assert_eq!(tier_for(30), "Nightmare");
        assert_eq!(tier_for(49), "Nightmare");
        assert_eq!(tier_for(50), "Inferno");
    }

    #[test]
    fn lines_sum_to_total_and_summary_json_matches() {
        let s: Settings = with(&[
            (d::HEALTH, Value::Int(300)),
            (d::DAMAGE, Value::Int(150)),
            (d::HURT, Value::s("one_hit")),
            (d::NO_HEARTS, Value::Bool(true)),
            (d::MORE, Value::Int(1000)),
            (frost::SETTING, Value::Bool(true)),
            (frost::COUNT, Value::Int(frost::MAX)),
        ]);
        let h: HeatScore = score(&s).unwrap();
        let sum: u32 = h.lines.iter().map(|l: &ScoreLine| l.points).sum();
        assert_eq!(sum, h.total);
        assert_eq!(h.total, 4 + 1 + 12 + 3 + 6 + 2 + 3);
        assert_eq!(h.tier, "Nightmare");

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
    fn scaled_choices_and_ice_trap_rules_score_as_specified() {
        assert_eq!(score(&with(&[(d::HEALTH, Value::Int(25))])).unwrap().total, 0);
        assert_eq!(score(&with(&[(d::HEALTH, Value::Int(500))])).unwrap().total, 8);
        assert_eq!(score(&with(&[(d::DAMAGE, Value::Int(500))])).unwrap().total, 8);
        assert_eq!(score(&with(&[(d::SPEED, Value::Int(200))])).unwrap().total, 4);
        assert_eq!(score(&with(&[(d::MORE, Value::Int(150))])).unwrap().total, 1);
        assert_eq!(score(&with(&[(d::MORE, Value::Int(1000))])).unwrap().total, 6);

        for (v, want) in [("normal", 0), ("double", 3), ("quadruple", 6), ("one_hit", 12), ("god", 0)] {
            assert_eq!(score(&with(&[(d::HURT, Value::s(v))])).unwrap().total, want, "{v}");
        }
        for (v, want) in [("off", 0), ("easier", 1), ("shuffle", 2), ("random", 3), ("harder", 4), ("nightmare", 6)] {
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
        assert_eq!(score(&with(&[(frost::SETTING, Value::Bool(true)), (frost::COUNT, Value::Int(frost::DEFAULT + 1))])).unwrap().total, 3);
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
            let cur: Value = base.get(id).unwrap().clone();
            let alt: Value = if id == d::HURT { Value::s("one_hit") } else { alt_value(st, &cur) };
            let mut next: Settings = base.clone();
            next.set(id, alt).unwrap();
            let before: HeatScore = score(&base).unwrap();
            let after: HeatScore = score(&next).unwrap();
            assert!(after.total > before.total, "heat setting {id} did not increase score ({} -> {})", before.total, after.total);
            assert_eq!(after.lines.iter().map(|l| l.points).sum::<u32>(), after.total);
        }
    }
}
