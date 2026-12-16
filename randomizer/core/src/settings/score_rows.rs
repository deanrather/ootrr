use std::collections::BTreeSet as Set;

use super::menu::menu_json;
use super::model::{Kind, Schema, Setting, Value};
use super::scores::{key, num, points, score_of};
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

fn of_pick(table: &Json, id: &str, value: &str, kind: &str) -> i64 {
    table.get(id).and_then(|t| t.get(value)).map_or(0, |d| num(d, kind))
}

fn highest(sch: &Schema, table: &Json, r: &Row, kind: &str) -> i64 {
    let (Some(s), none): (Option<&Setting>, Json) = (sch.get(&r.id), Json::obj()) else { return 0 };
    let t: &Json = table.get(&r.id).unwrap_or(&none);
    let best: i64 = match s.kind {
        Kind::Number => t.as_arr().unwrap_or(&[]).iter().map(|p| num(p, kind)).max().unwrap_or(0),
        Kind::Multi | Kind::List => {
            let all: usize = if s.kind == Kind::List { s.max_items } else { s.choices.len() };
            let ticked: i64 = t.get("each").map_or(0, |d| num(d, kind)) * all as i64;
            ticked.max(score_of(s, t, &Value::Set(Vec::new()), kind))
        }
        Kind::Toggle | Kind::Choice => {
            let sum = |p: &Pick| of_pick(table, &r.id, &p.value, kind) + p.also.iter().map(|(id, v)| of_pick(table, id, v, kind)).sum::<i64>();
            r.picks.iter().map(sum).max().unwrap_or(0)
        }
    };
    best.max(0)
}

pub fn most(sch: &Schema, table: &Json) -> (i64, i64) {
    let rs: Vec<Row> = rows(sch);
    let sum = |kind: &str| rs.iter().map(|r| highest(sch, table, r, kind)).sum();
    (sum(KINDS[0]), sum(KINDS[1]))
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
