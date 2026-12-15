use std::sync::OnceLock as Once;

use super::model::{Cond, Dep, Kind, Schema, Setting, Value};
use super::seed::SeedFile;
use super::state::Vals;
use crate::error::Res;
use crate::json::{self as js, Json};

const SCORES: &str = include_str!("../../../../data/setting_scores.json");
pub const TOP: i64 = 200;
pub const PLANDO_RANDOMNESS: i64 = -100;

fn table() -> &'static Json {
    static T: Once<Json> = Once::new();
    T.get_or_init(|| js::parse(SCORES).unwrap_or_else(|_| Json::obj()))
}

pub fn of(id: &str) -> Option<&'static Json> {
    table().get(id)
}

fn holds(d: &Dep, v: &Vals) -> bool {
    match v.get(&d.on) {
        Some(x) => d.cond.holds(x),
        None => matches!(d.cond, Cond::IsNot(_)),
    }
}

fn on(s: &Setting, v: &Vals) -> bool {
    s.deps.iter().all(|d| holds(d, v))
}

fn effective(sch: &Schema, vals: &Vals) -> Vals {
    let mut out: Vals = Vals::new();
    for s in &sch.settings {
        let v: Value = vals.get(&s.id).cloned().unwrap_or_else(|| s.default.clone());
        out.insert(s.id.clone(), v.clone());
        let x: Value = if !on(s, &out) {
            s.off_value().clone()
        } else {
            match (&s.kind, v) {
                (Kind::Number, Value::Int(n)) => {
                    let top: i64 = match s.max_by.as_ref().and_then(|b| out.get(b)) {
                        Some(Value::Int(m)) => s.max.min(*m),
                        _ => s.max,
                    };
                    Value::Int(n.min(top).max(s.min))
                }
                (Kind::Multi | Kind::List, Value::Set(mut xs)) => {
                    xs.sort();
                    xs.dedup();
                    Value::Set(xs)
                }
                (_, v) => v,
            }
        };
        out.insert(s.id.clone(), x);
    }
    out
}

fn num(d: &Json, id: &str) -> i64 {
    d.get(id).and_then(Json::as_i64).unwrap_or(0)
}

fn between(a: &Json, b: &Json, at: i64, id: &str) -> i64 {
    let from: i64 = num(a, id);
    let start: i64 = num(a, "at");
    let span: i64 = (num(b, "at") - start).max(1);
    let n: i64 = (at - start) * (num(b, id) - from);
    from + n.signum() * ((n.abs() + span / 2) / span)
}

fn points(ps: &[Json], v: i64, id: &str) -> i64 {
    match ps.iter().position(|p| v <= num(p, "at")) {
        Some(0) => ps.first().map_or(0, |p| num(p, id)),
        Some(i) => between(&ps[i - 1], &ps[i], v, id),
        None => ps.last().map_or(0, |p| num(p, id)),
    }
}

fn key(v: &Value) -> String {
    match v {
        Value::Bool(b) => b.to_string(),
        Value::Str(s) => s.clone(),
        Value::Int(n) => n.to_string(),
        Value::Set(xs) => xs.join(","),
    }
}

fn score_of(s: &Setting, t: &Json, v: &Value, id: &str) -> i64 {
    match (&s.kind, v) {
        (Kind::Number, Value::Int(n)) => t.as_arr().map_or(0, |ps| points(ps, *n, id)),
        (_, Value::Set(xs)) if t.get("unticked").is_some() => {
            let Value::Set(all) = &s.default else { return 0 };
            t.get("unticked").map_or(0, |e| num(e, id)) * all.iter().filter(|x| !xs.contains(x)).count() as i64
        }
        (_, Value::Set(xs)) if t.get("each").is_some() => t.get("each").map_or(0, |e| num(e, id)) * xs.len() as i64,
        _ => t.get(&key(v)).map_or(0, |d| num(d, id)),
    }
}

pub fn totals(vals: &Vals, plando: bool) -> (u8, u8) {
    let sch: &Schema = super::schema();
    let eff: Vals = effective(sch, vals);
    let sum = |id: &str, extra: i64| -> u8 {
        let n: i64 = sch
            .settings
            .iter()
            .filter(|s| on(s, &eff))
            .filter_map(|s| of(&s.id).map(|t| (s, t)))
            .map(|(s, t)| eff.get(&s.id).map_or(0, |v| score_of(s, t, v, id)))
            .sum();
        (n + extra).clamp(0, TOP) as u8
    };
    (sum("randomness", if plando { PLANDO_RANDOMNESS } else { 0 }), sum("difficulty", 0))
}

pub fn of_seed(seed: &SeedFile) -> Res<(u8, u8)> {
    Ok(totals(seed.settings()?.settings.values(), seed.hand_placed()))
}

#[cfg(test)]
mod tests {
    use super::super::schema;
    use super::*;

    #[test]
    fn default_settings_score_zero() {
        let s: crate::settings::Settings = crate::settings::Settings::default();
        assert_eq!(totals(s.values(), false), (0, 0));
        assert_eq!(totals(s.values(), true), (0, 0));
    }

    fn best(s: &Setting) -> (Value, i64, i64) {
        let t: &Json = of(&s.id).unwrap();
        let all: Vec<Value> = match &s.kind {
            Kind::Toggle => vec![Value::Bool(true), Value::Bool(false)],
            Kind::Choice => s.choices.iter().map(|c| Value::s(&c.id)).collect(),
            Kind::Number => t.as_arr().unwrap().iter().map(|p| Value::Int(num(p, "at"))).collect(),
            Kind::Multi | Kind::List => vec![s.default.clone()],
        };
        let rows: Vec<(Value, i64, i64)> = all.into_iter().map(|v| (v.clone(), score_of(s, t, &v, "randomness"), score_of(s, t, &v, "difficulty"))).collect();
        let top: (Value, i64, i64) = rows.iter().max_by_key(|x| x.1 + x.2).unwrap().clone();
        for r in &rows {
            assert!(r.1 <= top.1 && r.2 <= top.2, "{}: no single option is highest in both scores", s.id);
        }
        top
    }

    fn maxed() -> Vals {
        let mut v: Vals = crate::settings::Settings::default().values().clone();
        v.insert("open_forest".to_string(), Value::s("open"));
        for s in schema().settings.iter().filter(|s| of(&s.id).is_some()) {
            let (b, r, d) = best(s);
            if r + d > 0 {
                v.insert(s.id.clone(), b);
            }
        }
        v
    }

    #[test]
    fn every_setting_at_its_highest_scores_exactly_the_top() {
        let (mut r, mut d): (i64, i64) = (0, 0);
        for s in schema().settings.iter().filter(|s| of(&s.id).is_some()) {
            let b: (Value, i64, i64) = best(s);
            r += b.1;
            d += b.2;
        }
        assert_eq!((r, d), (TOP, TOP));
        assert_eq!(totals(&maxed(), false), (200, 200));
    }

    #[test]
    fn plando_insta_kill_and_unticked_enemies_take_points_off() {
        let mut v: Vals = maxed();
        assert_eq!(totals(&v, true), (100, 200));
        let Some(Value::Set(xs)) = v.get("enemy_groups").cloned() else { panic!("enemy_groups is not a set") };
        v.insert("enemy_groups".to_string(), Value::Set(xs[3..].to_vec()));
        assert_eq!(totals(&v, false), (197, 200));
        let health: i64 = score_of(schema().get("enemy_health").unwrap(), of("enemy_health").unwrap(), &Value::Int(500), "difficulty");
        v.insert("enemy_health".to_string(), Value::Int(25));
        assert_eq!(totals(&v, true), (97, (TOP - health - 100) as u8));
    }

    #[test]
    fn a_shuffled_preset_scores_above_zero() {
        let s: crate::settings::Settings = crate::settings::Settings::decode("OOTRR1-AIAQCIYBBITACAJHAEASQAICGMAQCTQBAJ2ACAMHAEAQBFABAEB7UAIBACBAMAIBLRCQ").unwrap().settings;
        let (r, d): (u8, u8) = totals(s.values(), false);
        assert!(r > 0 && d > 0, "{r} {d}");
    }

    #[test]
    fn number_scores_round_like_the_web_page() {
        let ps: Vec<Json> = js::parse(r#"[{"at":25,"difficulty":-10},{"at":100},{"at":500,"difficulty":9}]"#).unwrap().as_arr().unwrap().to_vec();
        assert_eq!(points(&ps, 500, "difficulty"), 9);
        assert_eq!(points(&ps, 300, "difficulty"), 5);
        assert_eq!(points(&ps, 85, "difficulty"), -2);
        assert_eq!(points(&ps, 10, "difficulty"), -10);
        assert_eq!(points(&ps, 900, "difficulty"), 9);
    }

    fn check_delta(id: &str, d: &Json, extra: &[&str]) {
        let rows: &[(String, Json)] = d.as_obj().unwrap();
        assert!(rows.iter().any(|(k, _)| k == "randomness" || k == "difficulty") || !extra.is_empty(), "{id} has an empty score");
        for (k, v) in rows {
            assert!(k == "randomness" || k == "difficulty" || extra.contains(&k.as_str()), "{id}: {k}");
            assert!(v.as_i64().is_some(), "{id}: {k}");
        }
    }

    #[test]
    fn every_score_names_a_real_setting_and_option() {
        let rows: Vec<(String, Json)> = js::parse(SCORES).unwrap().as_obj().unwrap().to_vec();
        assert!(!rows.is_empty());
        for (id, v) in &rows {
            let s: &Setting = schema().get(id).unwrap_or_else(|| panic!("{id} is not a setting"));
            match s.kind {
                Kind::Number => {
                    let at: Vec<i64> = v.as_arr().unwrap().iter().map(|p| p.get("at").and_then(Json::as_i64).unwrap()).collect();
                    assert!(at.windows(2).all(|w| w[0] < w[1]), "{id}: {at:?}");
                    v.as_arr().unwrap().iter().for_each(|p| check_delta(id, p, &["at"]));
                }
                Kind::Multi | Kind::List => {
                    assert_eq!(v.as_obj().unwrap().len(), 1, "{id}");
                    check_delta(id, v.get("each").or_else(|| v.get("unticked")).unwrap(), &[]);
                }
                Kind::Toggle | Kind::Choice => {
                    for (k, d) in v.as_obj().unwrap() {
                        let known: bool = if s.kind == Kind::Toggle { k == "true" || k == "false" } else { s.choices.iter().any(|c| c.id == *k) };
                        assert!(known, "{id} has no option {k}");
                        check_delta(id, d, &[]);
                    }
                }
            }
        }
    }
}
