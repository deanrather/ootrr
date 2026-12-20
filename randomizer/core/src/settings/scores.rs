use std::sync::OnceLock as Once;

use super::model::{Cond, Dep, Kind, Schema, Setting, Value};
use super::seed::SeedFile;
use super::state::Vals;
use crate::error::Res;
use crate::json::{self as js, Json};

const SCORES: &str = include_str!("../../../../data/setting_scores.json");
pub const TOP: i64 = 999;

pub fn table() -> &'static Json {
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

fn effective(settings: &[&Setting], vals: &Vals) -> Vals {
    let mut out: Vals = Vals::new();
    for s in settings {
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

pub(super) fn num(d: &Json, id: &str) -> i64 {
    d.get(id).and_then(Json::as_i64).unwrap_or(0)
}

fn between(a: &Json, b: &Json, at: i64, id: &str) -> i64 {
    let from: i64 = num(a, id);
    let start: i64 = num(a, "at");
    let span: i64 = (num(b, "at") - start).max(1);
    let n: i64 = (at - start) * (num(b, id) - from);
    from + n.signum() * ((n.abs() + span / 2) / span)
}

pub(super) fn points(ps: &[Json], v: i64, id: &str) -> i64 {
    match ps.iter().position(|p| v <= num(p, "at")) {
        Some(0) => ps.first().map_or(0, |p| num(p, id)),
        Some(i) => between(&ps[i - 1], &ps[i], v, id),
        None => ps.last().map_or(0, |p| num(p, id)),
    }
}

pub(super) fn key(v: &Value) -> String {
    match v {
        Value::Bool(b) => b.to_string(),
        Value::Str(s) => s.clone(),
        Value::Int(n) => n.to_string(),
        Value::Set(xs) => xs.join(","),
    }
}

pub(super) fn score_of(s: &Setting, t: &Json, v: &Value, id: &str) -> i64 {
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

pub(super) fn sum_of(settings: &[&Setting], scores: &Json, vals: &Vals, id: &str) -> i64 {
    let eff: Vals = effective(settings, vals);
    settings
        .iter()
        .filter(|s| on(s, &eff))
        .filter_map(|s| scores.get(&s.id).map(|t| (s, t)))
        .map(|(s, t)| eff.get(&s.id).map_or(0, |v| score_of(s, t, v, id)))
        .sum()
}

pub fn most() -> (i64, i64) {
    static M: Once<(i64, i64)> = Once::new();
    *M.get_or_init(|| super::score_rows::most(super::schema(), table()))
}

pub fn scaled(n: i64, most: i64) -> i64 {
    if most <= 0 { 0 } else { (n.clamp(0, most) * TOP + most / 2) / most }
}

fn totals_in(scores: &Json, most: (i64, i64), vals: &Vals, plando: bool) -> (u16, u16) {
    let sch: &Schema = super::schema();
    let all: Vec<&Setting> = sch.settings.iter().collect();
    let eff: Vals = effective(&all, vals);
    let no_logic: bool = eff.get(crate::slice::no_logic::SETTING) == Some(&Value::s(crate::slice::no_logic::ON));
    let god_mode: bool = eff.get(crate::difficulty::HURT) == Some(&Value::s("god"));
    let r: u16 = if plando {
        0
    } else if no_logic {
        TOP as u16
    } else {
        scaled(sum_of(&all, scores, vals, "randomness"), most.0) as u16
    };
    let d: u16 = if god_mode { 0 } else { scaled(sum_of(&all, scores, vals, "difficulty"), most.1) as u16 };
    (r, d)
}

pub fn totals(vals: &Vals, plando: bool) -> (u16, u16) {
    totals_in(table(), most(), vals, plando)
}

pub fn of_seed(seed: &SeedFile) -> Res<(u16, u16)> {
    Ok(totals(seed.asked_settings()?.settings.values(), seed.hand_placed()))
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

    #[test]
    fn the_best_seed_shows_exactly_the_top() {
        use super::super::score_rows::{best, best_of_both};
        let (r, d): (i64, i64) = most();
        assert!(r > 0 && d > 0, "{r} {d}");
        assert_eq!(totals(&best(schema(), table(), [1, 0]), false).0, TOP as u16);
        assert_eq!(totals(&best(schema(), table(), [0, 1]), false).1, TOP as u16);
        assert_eq!(totals(&best_of_both(schema(), table()), false), (TOP as u16, TOP as u16));
    }

    #[test]
    fn scaling_rounds_half_up_and_stays_in_range() {
        let got: Vec<i64> = [-5, 0, 1, 2, 3, 4, 9].iter().map(|n| scaled(*n, 4)).collect();
        assert_eq!(got, [0, 0, 250, 500, 749, 999, 999]);
        assert_eq!((scaled(1000, 1998), scaled(5, 0)), (500, 0));
    }

    #[test]
    fn totals_stop_at_three_digits() {
        let mut v: Vals = crate::settings::Settings::default().values().clone();
        v.insert("shuffle_pots".to_string(), Value::s("all"));
        let pots = |n: i64| js::parse(&format!(r#"{{"shuffle_pots":{{"all":{{"randomness":{n},"difficulty":{n}}}}}}}"#)).unwrap();
        assert_eq!(totals_in(&pots(553), (999, 1106), &v, false), (553, 500));
        assert_eq!(totals_in(&pots(1200), (999, 1100), &v, false), (999, 999));
    }

    #[test]
    fn insta_kill_and_unticked_enemies_take_points_off() {
        let scores: Json = js::parse(r#"{"shuffle_pots":{"all":{"randomness":150,"difficulty":120}},"enemy_groups":{"unticked":{"randomness":-1}},"enemy_health":[{"at":25,"difficulty":-100},{"at":100},{"at":500,"difficulty":15}],"shuffle_cows":{"true":{"skip":true}}}"#).unwrap();
        let mut v: Vals = crate::settings::Settings::default().values().clone();
        for (id, x) in [("shuffle_pots", Value::s("all")), ("shuffle_cows", Value::Bool(true)), ("enemy_randomizer", Value::s("all")), ("enemy_health", Value::Int(500))] {
            v.insert(id.to_string(), x);
        }
        let same: (i64, i64) = (TOP, TOP);
        assert_eq!(totals_in(&scores, same, &v, false), (150, 135));
        assert_eq!(totals_in(&scores, (333, 333), &v, false), (450, 405));
        let Some(Value::Set(xs)) = v.get("enemy_groups").cloned() else { panic!("enemy_groups is not a set") };
        v.insert("enemy_groups".to_string(), Value::Set(xs[3..].to_vec()));
        v.insert("enemy_health".to_string(), Value::Int(25));
        assert_eq!(totals_in(&scores, same, &v, false), (147, 20));
    }

    #[test]
    fn feat_no_logic_plando_and_god_mode_override_totals_directly() {
        let scores: Json = js::parse(r#"{"shuffle_pots":{"all":{"randomness":150,"difficulty":120}}}"#).unwrap();
        let same: (i64, i64) = (TOP, TOP);
        let base: Vals = crate::settings::Settings::default().values().clone();
        let mut v: Vals = base.clone();
        v.insert("shuffle_pots".to_string(), Value::s("all"));
        assert_eq!(totals_in(&scores, same, &v, false), (150, 120));
        assert_eq!(totals_in(&scores, same, &v, true), (0, 120));
        let mut nl: Vals = v.clone();
        nl.insert(crate::slice::no_logic::SETTING.to_string(), Value::s(crate::slice::no_logic::ON));
        assert_eq!(totals_in(&scores, same, &nl, false), (TOP as u16, 120));
        assert_eq!(totals_in(&scores, same, &nl, true), (0, 120));
        let mut god: Vals = v.clone();
        god.insert(crate::difficulty::HURT.to_string(), Value::s("god"));
        assert_eq!(totals_in(&scores, same, &god, false), (150, 0));
        assert_eq!(totals_in(&scores, same, &god, true), (0, 0));
        nl.insert(crate::difficulty::HURT.to_string(), Value::s("god"));
        assert_eq!(totals_in(&scores, same, &nl, false), (TOP as u16, 0));
        assert_eq!(totals_in(&scores, same, &nl, true), (0, 0));
    }

    #[test]
    fn feat_no_logic_and_god_mode_have_no_score_weight() {
        assert!(of(crate::slice::no_logic::SETTING).is_none());
        assert!(of(crate::slice::no_logic::GUARD).is_none());
        assert!(of(crate::difficulty::HURT).and_then(|r| r.get("god")).is_none());
    }

    #[test]
    fn a_shuffled_preset_scores_above_zero() {
        let s: crate::settings::Settings = crate::settings::Settings::decode("OOTRR1-AIAQCIYBBITACAJHAEASQAICGMAQCTQBAJ2ACAMHAEAQBFABAEB7UAIBACBAMAIBLRCQ").unwrap().settings;
        let (r, d): (u16, u16) = totals(s.values(), false);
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

    #[test]
    fn every_score_names_a_real_setting_and_option() {
        let rows: &[(String, Json)] = table().as_obj().unwrap();
        assert!(!rows.is_empty());
        for (id, row) in rows {
            let s: &Setting = schema().get(id).unwrap_or_else(|| panic!("{id} is not a setting"));
            super::super::score_rows::check(s, row).unwrap();
        }
    }
}
