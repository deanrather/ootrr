use std::cmp::Reverse;
use std::collections::BTreeSet as Set;

use super::menu::menu_json;
use super::model::{Kind, Schema, Setting, Value};
use super::scores::{key, num, parts, points, score_of, sum_of};
use super::Settings;
use super::state::Vals;
use crate::error::{Error, Res};
use crate::json::Json;

pub const KINDS: [&str; 2] = ["randomness", "difficulty"];
pub const SKIP: &str = "skip";
pub const FAR: i64 = 200;

#[derive(Debug, Clone, PartialEq)]
pub struct Pick {
    pub value: String,
    pub name: String,
    pub tip: String,
    pub also: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub id: String,
    pub label: String,
    pub tip: String,
    pub picks: Vec<Pick>,
}

fn text(j: &Json, k: &str) -> String {
    j.get(k).and_then(Json::as_str).unwrap_or("").to_string()
}

fn list<'a>(j: &'a Json, k: &str) -> &'a [Json] {
    j.get(k).and_then(Json::as_arr).unwrap_or(&[])
}

fn sets(sch: &Schema, also: &str) -> Vec<(String, String)> {
    let moved = |id: &str, v: &str| sch.get(id).is_some_and(|s| key(&s.default) != v);
    also.split(',').filter_map(|p| p.split_once('=')).filter(|(id, v)| moved(id, v)).map(|(id, v)| (id.to_string(), v.to_string())).collect()
}

fn own_picks(s: &Setting) -> Vec<Pick> {
    let pick = |value: String, name: &str, tip: &str| Pick { value, name: name.to_string(), tip: tip.to_string(), also: Vec::new() };
    match s.kind {
        Kind::Toggle => [(false, "Off"), (true, "On")].iter().map(|(b, n)| pick(b.to_string(), n, "")).collect(),
        Kind::Choice => s.choices.iter().filter(|c| !c.hidden).map(|c| pick(c.id.clone(), &c.label, &c.tip)).collect(),
        Kind::Number | Kind::Multi | Kind::List => Vec::new(),
    }
}

fn picks(sch: &Schema, s: &Setting, opts: &[Json]) -> Vec<Pick> {
    if opts.is_empty() || !matches!(s.kind, Kind::Toggle | Kind::Choice) {
        return own_picks(s);
    }
    let live = |o: &&Json| o.get("live").and_then(Json::as_bool) == Some(true) && !text(o, "ours").is_empty();
    let pick = |o: &Json| {
        let value: String = text(o, "ours");
        let tip: String = s.choices.iter().find(|c| c.id == value).map(|c| c.tip.clone()).unwrap_or_default();
        Pick { name: text(o, "label"), tip, also: sets(sch, &text(o, "also")), value }
    };
    opts.iter().filter(live).map(pick).collect()
}

fn row(sch: &Schema, item: &Json) -> Option<Row> {
    let s: &Setting = sch.get(item.get("id")?.as_str()?)?;
    let view: &Json = item.get("view").unwrap_or(&Json::Null);
    let shut: bool = view.get("kind").and_then(Json::as_str) == Some("number") && view.get("live").and_then(Json::as_bool) == Some(false);
    if shut || crate::slice::support::not_yet(&s.id) {
        return None;
    }
    let or = |k: &str, own: &str| Some(text(view, k)).filter(|t| !t.is_empty()).unwrap_or_else(|| own.to_string());
    Some(Row { id: s.id.clone(), label: or("label", &s.label), tip: or("tip", &s.tip), picks: picks(sch, s, list(view, "opts")) })
}

pub fn rows(sch: &Schema) -> Vec<Row> {
    let menu: Json = menu_json(sch);
    let mut seen: Set<String> = Set::new();
    let mut out: Vec<Row> = Vec::new();
    for sec in menu.as_arr().unwrap_or(&[]).iter().flat_map(|p| list(p, "sections")) {
        let items: Vec<Json> = match sec.get("items") {
            Some(_) => list(sec, "items").to_vec(),
            None => list(sec, "ids").iter().map(|id| Json::obj().with("id", id.clone())).collect(),
        };
        out.extend(items.iter().filter_map(|i| row(sch, i)).filter(|r| seen.insert(r.id.clone())));
    }
    out
}

type Pairs = Vec<(String, Value)>;

fn value_of(s: &Setting, text: &str) -> Value {
    if s.kind == Kind::Toggle { Value::Bool(text == "true") } else { Value::s(text) }
}

/// Everything a row can be set to that may score, as the settings each option changes.
fn options(sch: &Schema, table: &Json, r: &Row) -> Vec<Pairs> {
    let Some(s): Option<&Setting> = sch.get(&r.id) else { return Vec::new() };
    let own = |v: Value| vec![(s.id.clone(), v)];
    match s.kind {
        Kind::Number => {
            let ps: &[Json] = table.get(&s.id).and_then(Json::as_arr).unwrap_or(&[]);
            std::iter::once(own(s.default.clone())).chain(ps.iter().map(|p| own(Value::Int(num(p, "at"))))).collect()
        }
        Kind::Multi | Kind::List => {
            let all: Vec<String> = if s.kind == Kind::List { (0..s.max_items).map(|i| i.to_string()).collect() } else { s.choices.iter().map(|c| c.id.clone()).collect() };
            vec![own(s.default.clone()), own(Value::Set(Vec::new())), own(Value::Set(all))]
        }
        Kind::Toggle | Kind::Choice => {
            let linked: Set<&str> = r.picks.iter().flat_map(|p| &p.also).map(|(id, _)| id.as_str()).collect();
            let pairs = |p: &Pick| {
                let also = linked.iter().filter_map(|id| {
                    let l: &Setting = sch.get(id)?;
                    let v: Value = p.also.iter().find(|(x, _)| x == id).map_or_else(|| l.default.clone(), |(_, v)| value_of(l, v));
                    Some((l.id.clone(), v))
                });
                std::iter::once((s.id.clone(), value_of(s, &p.value))).chain(also).collect()
            };
            r.picks.iter().map(pairs).collect()
        }
    }
}

fn with(vals: &Vals, ps: &Pairs) -> Vals {
    let mut out: Vals = vals.clone();
    out.extend(ps.iter().cloned());
    out
}

/// The values as the settings page keeps them: a number never over the one that caps it, and what is
/// greyed out back at its off value.
pub fn settled(sch: &Schema, vals: &Vals) -> Res<Settings> {
    let mut s: Settings = Settings::default();
    for d in &sch.settings {
        let Some(v): Option<&Value> = vals.get(&d.id) else { continue };
        let v: Value = match (v, d.max_by.as_ref().and_then(|b| vals.get(b))) {
            (Value::Int(n), Some(Value::Int(m))) => Value::Int(*n.min(m)),
            _ => v.clone(),
        };
        s.set(&d.id, v)?;
    }
    s.finish()
}

/// How many things the randomizer refuses about these settings together.
fn faults(sch: &Schema, vals: &Vals) -> usize {
    match settled(sch, vals).and_then(|s| crate::slice::support::plan(&s)) {
        Ok(_) => 0,
        Err(e) => e.to_string().lines().count(),
    }
}

/// The settings of the highest seed a player can pick, with each of KINDS counted `weight` times.
/// Every row starts at its own highest; where settings shut each other out, the side that gives
/// more points stays, and a combination that the randomizer refuses is never taken.
pub fn best(sch: &Schema, table: &Json, weight: [i64; 2]) -> Vals {
    let rows: Vec<Vec<Pairs>> = rows(sch).iter().map(|r| options(sch, table, r)).collect();
    let both = |f: &dyn Fn(&str) -> i64| KINDS.iter().zip(weight).filter(|(_, w)| *w != 0).map(|(k, w)| w * f(k)).sum::<i64>();
    let own = |ps: &Pairs| both(&|kind| ps.iter().filter_map(|(id, v)| Some(score_of(sch.get(id)?, table.get(id)?, v, kind))).sum());
    let mut vals: Vals = sch.settings.iter().map(|s| (s.id.clone(), s.default.clone())).collect();
    for os in &rows {
        let mut top: i64 = 0;
        for o in os {
            if own(o) > top {
                top = own(o);
                vals = with(&vals, o);
            }
        }
    }
    let tied: Set<&str> = sch
        .settings
        .iter()
        .filter(|s| !s.deps.is_empty() || s.max_by.is_some())
        .flat_map(|s| std::iter::once(s.id.as_str()).chain(s.deps.iter().map(|d| d.on.as_str())).chain(s.max_by.as_deref()))
        .collect();
    let part: Vec<&Setting> = sch.settings.iter().filter(|s| tied.contains(s.id.as_str())).collect();
    let moves: Vec<&Pairs> = rows.iter().flatten().filter(|o| o.iter().any(|(id, _)| tied.contains(id.as_str()))).collect();
    let worth = |held: &Vals| both(&|kind| sum_of(&part, table, held, kind));
    let free: Vals = climb(vals, &moves, &worth, &|_| 0);
    climb(free, &moves, &worth, &|v| faults(sch, v))
}

/// Takes the best single move until none is better: first fewer faults, then more points.
fn climb(mut vals: Vals, moves: &[&Pairs], worth: &dyn Fn(&Vals) -> i64, faults: &dyn Fn(&Vals) -> usize) -> Vals {
    let mut top: (Reverse<usize>, i64) = (Reverse(faults(&vals)), worth(&vals));
    loop {
        let mut step: Option<Vals> = None;
        for o in moves {
            let next: Vals = with(&vals, o);
            let n: i64 = worth(&next);
            if (Reverse(0), n) <= top {
                continue;
            }
            let at: (Reverse<usize>, i64) = (Reverse(faults(&next)), n);
            if at > top {
                (top, step) = (at, Some(next));
            }
        }
        match step {
            Some(v) => vals = v,
            None => return vals,
        }
    }
}

/// The most points one seed can reach, of each score.
pub fn most(sch: &Schema, table: &Json) -> (i64, i64) {
    let all: Vec<&Setting> = sch.settings.iter().collect();
    let top = |kind: &str, weight: [i64; 2]| sum_of(&all, table, &best(sch, table, weight), kind);
    (top(KINDS[0], [1, 0]), top(KINDS[1], [0, 1]))
}

/// What one seed reaches of both scores together, and the settings that keep it from the most of each.
pub struct Together {
    pub most: (i64, i64),
    pub both: (i64, i64),
    pub clash: Vec<String>,
}

pub fn together(sch: &Schema, table: &Json) -> Together {
    let all: Vec<&Setting> = sch.settings.iter().collect();
    let total = |ps: &[(String, i64)]| ps.iter().map(|p| p.1).sum::<i64>();
    let tops: [Vec<(String, i64)>; 2] = [parts(&all, table, &best(sch, table, [1, 0]), KINDS[0]), parts(&all, table, &best(sch, table, [0, 1]), KINDS[1])];
    let most: (i64, i64) = (total(&tops[0]), total(&tops[1]));
    let held: Vals = best(sch, table, [most.1.max(1), most.0.max(1)]);
    let got: [Vec<(String, i64)>; 2] = KINDS.map(|k| parts(&all, table, &held, k));
    let points = |ps: &[(String, i64)], id: &str| ps.iter().find(|p| p.0 == id).map_or(0, |p| p.1);
    let less = |id: &str| (0..2).any(|i| total(&got[i]) < total(&tops[i]) && points(&got[i], id) < points(&tops[i], id));
    let clash: Vec<String> = all.iter().filter(|s| less(&s.id)).map(|s| s.id.clone()).collect();
    Together { most, both: (total(&got[0]), total(&got[1])), clash }
}

fn bad<T>(why: String) -> Res<T> {
    Err(Error::Msg(why))
}

fn fields<'a>(j: &'a Json, allowed: &[&str], at: &str) -> Res<&'a [(String, Json)]> {
    let Some(ps) = j.as_obj() else { return bad(format!("{at} must be an object")) };
    let mut seen: Set<&str> = Set::new();
    for (k, _) in ps {
        if !allowed.contains(&k.as_str()) {
            return bad(format!("{at} cannot hold {k}"));
        }
        if !seen.insert(k) {
            return bad(format!("{at} holds {k} twice"));
        }
    }
    Ok(ps)
}

fn check_score(d: &Json, at: &str, extra: &[&str]) -> Res<()> {
    let allowed: Vec<&str> = KINDS.iter().chain(extra).copied().collect();
    for (k, v) in fields(d, &allowed, at)? {
        let Some(n) = v.as_i64() else { return bad(format!("{at}: {k} must be a whole number")) };
        if KINDS.contains(&k.as_str()) && n.abs() > FAR {
            return bad(format!("{at}: {k} must be from -{FAR} to {FAR}"));
        }
    }
    Ok(())
}

fn check_points(s: &Setting, row: &Json) -> Res<()> {
    let id: &str = &s.id;
    let Some(ps) = row.as_arr().filter(|a| !a.is_empty()) else { return bad(format!("{id} must be a list of points")) };
    let mut last: Option<i64> = None;
    for p in ps {
        check_score(p, id, &["at"])?;
        let Some(at) = p.get("at").and_then(Json::as_i64) else { return bad(format!("{id}: a point has no place")) };
        if at < s.min || at > s.max {
            return bad(format!("{id}: {at} is not from {} to {}", s.min, s.max));
        }
        if last.is_some_and(|l| l >= at) {
            return bad(format!("{id}: the points must rise"));
        }
        last = Some(at);
    }
    Ok(())
}

fn check_options(s: &Setting, row: &Json) -> Res<()> {
    let id: &str = &s.id;
    let known: Vec<&str> = if s.kind == Kind::Toggle { vec!["false", "true"] } else { s.choices.iter().map(|c| c.id.as_str()).collect() };
    for (k, d) in fields(row, &known, id)? {
        let at: String = format!("{id}.{k}");
        if d.get(SKIP).is_none() {
            check_score(d, &at, &[])?;
        } else if d.as_obj().is_none_or(|o| o.len() != 1) || d.get(SKIP) != Some(&Json::Bool(true)) {
            return bad(format!("{at}: skip must be true and stand alone"));
        }
    }
    Ok(())
}

pub fn check(s: &Setting, row: &Json) -> Res<()> {
    let id: &str = &s.id;
    match s.kind {
        Kind::Number => check_points(s, row)?,
        Kind::Toggle | Kind::Choice => check_options(s, row)?,
        Kind::Multi | Kind::List => {
            let [(_, d)] = fields(row, &["each", "unticked"], id)? else { return bad(format!("{id} must hold either each or unticked")) };
            check_score(d, id, &[])?;
        }
    }
    let at_default = |kind: &str| match (&s.default, row.as_arr()) {
        (Value::Int(n), Some(ps)) => points(ps, *n, kind),
        _ => score_of(s, row, &s.default, kind),
    };
    let skipped: bool = row.get(&key(&s.default)).is_some_and(|d| d.get(SKIP).is_some());
    if skipped || KINDS.iter().any(|k| at_default(k) != 0) {
        return bad(format!("{id}: the default must score 0"));
    }
    Ok(())
}

pub fn tidy(s: &Setting, row: &Json) -> Option<Json> {
    let score = |d: &Json, start: Json| {
        let part = |out: Json, k: &&str| if num(d, k) == 0 { out } else { out.with(k, Json::Int(num(d, k))) };
        if d.get(SKIP).is_some() { d.clone() } else { KINDS.iter().fold(start, part) }
    };
    if let Some(ps) = row.as_arr() {
        let usual: [Option<i64>; 3] = [Some(s.min), Some(s.max), if let Value::Int(n) = s.default { Some(n) } else { None }];
        let plain = |p: &Json| KINDS.iter().all(|k| num(p, k) == 0) && usual.contains(&p.get("at").and_then(Json::as_i64));
        let point = |p: &Json| score(p, Json::obj().with("at", Json::Int(num(p, "at"))));
        return (!ps.iter().all(plain)).then(|| Json::Arr(ps.iter().map(point).collect()));
    }
    let names: Vec<String> = match s.kind {
        Kind::Toggle => vec!["false".to_string(), "true".to_string()],
        Kind::Choice => s.choices.iter().map(|c| c.id.clone()).collect(),
        _ => vec!["each".to_string(), "unticked".to_string()],
    };
    let kept = |k: String| row.get(&k).map(|d| score(d, Json::obj())).filter(|d| d.as_obj().is_some_and(|o| !o.is_empty())).map(|d| (k, d));
    let out: Vec<(String, Json)> = names.into_iter().filter_map(kept).collect();
    (!out.is_empty()).then_some(Json::Obj(out))
}

#[cfg(test)]
mod tests {
    use super::super::{schema, scores};
    use super::*;
    use crate::json;

    fn j(t: &str) -> Json {
        json::parse(t).unwrap()
    }

    #[test]
    fn feat_the_editor_is_told_which_settings_keep_both_scores_from_their_most() {
        let t = |no_hearts: i64| together(schema(), &j(&format!(r#"{{"no_heart_drops":{{"true":{{"randomness":{no_hearts},"difficulty":15}}}},"shuffle_cows":{{"true":{{"randomness":7}}}}}}"#)));
        let clean: Together = t(0);
        assert_eq!((clean.most, clean.both, clean.clash), ((7, 15), (7, 15), Vec::new()));
        let clash: Together = t(-2);
        assert_eq!((clash.most, clash.both, clash.clash), ((7, 15), (5, 15), vec!["no_heart_drops".to_string()]));
    }

    fn row_of(id: &str) -> Option<Row> {
        rows(schema()).into_iter().find(|r| r.id == id)
    }

    fn ok(id: &str, t: &str) -> bool {
        check(schema().get(id).unwrap(), &j(t)).is_ok()
    }

    #[test]
    fn every_setting_that_the_page_lists_has_one_row_with_something_to_score() {
        let rs: Vec<Row> = rows(schema());
        let ids: Set<&str> = rs.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids.len(), rs.len());
        for r in &rs {
            let s: &Setting = schema().get(&r.id).unwrap();
            assert!(!r.label.is_empty(), "{}", r.id);
            if matches!(s.kind, Kind::Toggle | Kind::Choice) {
                let only_default: bool = r.picks.len() == 1 && r.picks[0].value == key(&s.default);
                assert!(only_default || r.picks.iter().any(|p| p.value != key(&s.default) || !p.also.is_empty()), "{} has nothing to score", r.id);
            }
        }
        let menu: Json = menu_json(schema());
        for id in menu.as_arr().unwrap().iter().flat_map(|p| list(p, "sections")).flat_map(|s| list(s, "ids")).filter_map(Json::as_str) {
            assert!(ids.contains(id) || crate::slice::support::not_yet(id) || row(schema(), &Json::obj().with("id", id.into())).is_none() || is_shut(id), "{id} is on the page and cannot be scored");
        }
    }

    fn is_shut(id: &str) -> bool {
        let menu: Json = menu_json(schema());
        let items: Vec<Json> = menu.as_arr().unwrap().iter().flat_map(|p| list(p, "sections")).flat_map(|s| list(s, "items")).cloned().collect();
        items.iter().any(|i| i.get("id").and_then(Json::as_str) == Some(id) && i.get("view").and_then(|v| v.get("live")).and_then(Json::as_bool) == Some(false))
    }

    #[test]
    fn an_option_that_sets_a_second_setting_names_it() {
        let r: Row = row_of("shuffle_scrubs_a").unwrap();
        let all: &Pick = r.picks.iter().find(|p| p.name == "All").unwrap();
        assert_eq!(all.also, vec![("shuffle_scrubs_b".to_string(), "true".to_string())]);
        assert!(r.picks.iter().find(|p| p.name == "Off").unwrap().also.is_empty());
        assert!(row_of("shuffle_scrubs_b").is_none());
    }

    #[test]
    fn most_counts_the_best_offered_option_and_leaves_out_what_no_player_can_pick() {
        let sch: &Schema = schema();
        let shut: &str = "shuffle_smallkeys";
        let offered: Vec<String> = row_of(shut).unwrap().picks.iter().map(|p| p.value.clone()).collect();
        assert!(offered.contains(&"keysanity".to_string()) && !offered.contains(&"overworld".to_string()), "{offered:?}");
        let at = |t: &str| most(sch, &j(t));
        assert_eq!(at("{}"), (0, 0));
        assert_eq!(at(r#"{"shuffle_smallkeys":{"overworld":{"randomness":50},"keysanity":{"randomness":4,"difficulty":1}}}"#), (4, 1));
        assert_eq!(at(r#"{"shuffle_scrubs_a":{"true":{"randomness":2}},"shuffle_scrubs_b":{"true":{"randomness":3}}}"#), (5, 0));
        assert_eq!(at(r#"{"shuffle_chests":{"true":{"randomness":9},"false":{"randomness":9}}}"#), (0, 0));
        assert_eq!(at(r#"{"shuffle_smallkeys":{"keysanity":{"skip":true}}}"#), (0, 0));
        assert_eq!(at(r#"{"enemy_health":[{"at":25,"difficulty":-100},{"at":100},{"at":500,"difficulty":15}]}"#), (0, 15));
        assert_eq!(at(r#"{"enemy_groups":{"unticked":{"randomness":-1}}}"#), (0, 0));
    }

    #[test]
    fn of_settings_that_shut_each_other_out_only_the_higher_counts() {
        let at = |own: i64| most(schema(), &j(&format!(r#"{{"shuffle_ganon_bosskey":{{"keysanity":{{"randomness":{own}}}}},"lacs_rewards":[{{"at":1,"randomness":4}}],"lacs_medallions":[{{"at":1,"randomness":6}}]}}"#)));
        assert_eq!(at(3), (6, 0));
        assert_eq!(at(9), (9, 0));
        let hunt = |off: i64| most(schema(), &j(&format!(r#"{{"triforce_hunt":{{"true":{{"difficulty":{off}}}}},"triforce_hunt_ganon":{{"true":{{"difficulty":4}}}}}}"#)));
        assert_eq!((hunt(-3), hunt(-5)), ((0, 1), (0, 0)));
    }

    #[test]
    fn no_single_option_lifts_the_best_seed() {
        let (sch, table): (&Schema, &Json) = (schema(), scores::table());
        let all: Vec<&Setting> = sch.settings.iter().collect();
        let opts: Vec<Pairs> = rows(sch).iter().flat_map(|r| options(sch, table, r)).collect();
        for (kind, weight) in [(KINDS[0], [1, 0]), (KINDS[1], [0, 1])] {
            let vals: Vals = best(sch, table, weight);
            let top: i64 = sum_of(&all, table, &vals, kind);
            assert_eq!(faults(sch, &vals), 0, "{kind}");
            for o in &opts {
                let next: Vals = with(&vals, o);
                assert!(sum_of(&all, table, &next, kind) <= top || faults(sch, &next) > 0, "{kind}: {o:?}");
            }
        }
    }

    #[test]
    fn skip_stands_alone_and_the_default_stays_at_zero() {
        assert!(ok("shuffle_smallkeys", r#"{"keysanity":{"skip":true}}"#));
        assert!(ok("no_heart_drops", r#"{"true":{"skip":true}}"#));
        for t in [r#"{"keysanity":{"skip":true,"randomness":1}}"#, r#"{"keysanity":{"skip":false}}"#, r#"{"nope":{"randomness":1}}"#, r#"{"keysanity":{"randomness":201}}"#, r#"{"keysanity":{"randomness":1.5}}"#, r#"{"keysanity":3}"#, "[]"] {
            assert!(!ok("shuffle_smallkeys", t), "{t}");
        }
        assert!(!ok("no_heart_drops", r#"{"false":{"difficulty":1}}"#));
        assert!(!ok("no_heart_drops", r#"{"false":{"skip":true}}"#));
        assert!(ok("enemy_health", r#"[{"at":25,"difficulty":-10},{"at":100},{"at":500,"difficulty":9}]"#));
        for t in ["[]", r#"[{"at":100},{"at":100}]"#, r#"[{"at":25,"difficulty":1}]"#, r#"[{"at":24},{"at":100}]"#, r#"[{"at":100,"skip":true}]"#, r#"[{"difficulty":1}]"#] {
            assert!(!ok("enemy_health", t), "{t}");
        }
        assert!(ok("enemy_groups", r#"{"unticked":{"randomness":-1}}"#));
        assert!(!ok("enemy_groups", r#"{"each":{"randomness":-1}}"#));
        assert!(!ok("enemy_groups", r#"{"each":{},"unticked":{}}"#));
    }

    #[test]
    fn tidy_drops_zeros_orders_options_and_keeps_added_points() {
        let t = |id: &str, t: &str| tidy(schema().get(id).unwrap(), &j(t)).map(|x| x.to_string());
        assert_eq!(t("shuffle_smallkeys", r#"{"keysanity":{"difficulty":1,"randomness":4},"any_dungeon":{"randomness":0},"remove":{"skip":true}}"#).as_deref(), Some(r#"{"remove":{"skip":true},"keysanity":{"randomness":4,"difficulty":1}}"#));
        assert_eq!(t("shuffle_smallkeys", r#"{"keysanity":{}}"#), None);
        assert_eq!(t("enemy_health", r#"[{"at":25},{"at":100,"difficulty":0},{"at":500}]"#), None);
        assert_eq!(t("enemy_health", r#"[{"at":60},{"at":100}]"#).as_deref(), Some(r#"[{"at":60},{"at":100}]"#));
        for (id, row) in scores::table().as_obj().unwrap() {
            assert_eq!(tidy(schema().get(id).unwrap(), row).as_ref(), Some(row), "{id}");
        }
    }
}
