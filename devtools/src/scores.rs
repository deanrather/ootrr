use std::collections::{BTreeMap as BM, BTreeSet as BS, HashMap as HM};
use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind as IK;
use std::path::{Path as P, PathBuf as PB};
use std::sync::MutexGuard as MG;

use ootrr_core::json::{self, Json, Limits as JL};
use ootrr_core::settings::{Kind, Schema, Setting, Settings, Value, menu::menu_json, schema};
use ootrr_core::settings::model::{Cond as SC, Dep as SD};
use ootrr_core::settings::scores::TOP;
use ootrr_web::error::{Fail, Hr};

use crate::gs;

const BIG: JL = JL { depth: 64, bytes: 1 << 30 };
pub const WEIGHTS_ENV: &str = "OOTRR_SCORE_WEIGHTS";
pub const WEIGHTS_FILE: &str = "setting_scores.json";
const WEIGHTS_VERSION: i64 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Delta {
    pub entropy: i32,
    pub heat: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Knot {
    pub value: i64,
    pub entropy: i32,
    pub heat: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WeightCategory {
    Pool,
    Keys,
    Topology,
    Gating,
    GoalsInfo,
    Heat,
    None,
}

impl WeightCategory {
    fn parse(s: &str) -> Option<WeightCategory> {
        match s {
            "pool" => Some(WeightCategory::Pool),
            "keys" => Some(WeightCategory::Keys),
            "topology" => Some(WeightCategory::Topology),
            "gating" => Some(WeightCategory::Gating),
            "goals_info" => Some(WeightCategory::GoalsInfo),
            "heat" => Some(WeightCategory::Heat),
            "none" => Some(WeightCategory::None),
            _ => None,
        }
    }

    fn id(self) -> &'static str {
        match self {
            WeightCategory::Pool => "pool",
            WeightCategory::Keys => "keys",
            WeightCategory::Topology => "topology",
            WeightCategory::Gating => "gating",
            WeightCategory::GoalsInfo => "goals_info",
            WeightCategory::Heat => "heat",
            WeightCategory::None => "none",
        }
    }

    fn to_entropy_category(self) -> Option<EntropyCat> {
        match self {
            WeightCategory::Pool => Some(EntropyCat::Pool),
            WeightCategory::Keys => Some(EntropyCat::Keys),
            WeightCategory::Topology => Some(EntropyCat::Topology),
            WeightCategory::Gating => Some(EntropyCat::Gating),
            WeightCategory::GoalsInfo => Some(EntropyCat::GoalsInfo),
            WeightCategory::Heat | WeightCategory::None => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EntropyCat {
    Pool,
    Keys,
    Topology,
    Gating,
    GoalsInfo,
}

impl EntropyCat {
    const ALL: [EntropyCat; 5] = [
        EntropyCat::Pool,
        EntropyCat::Keys,
        EntropyCat::Topology,
        EntropyCat::Gating,
        EntropyCat::GoalsInfo,
    ];

    fn index(self) -> usize {
        match self {
            EntropyCat::Pool => 0,
            EntropyCat::Keys => 1,
            EntropyCat::Topology => 2,
            EntropyCat::Gating => 3,
            EntropyCat::GoalsInfo => 4,
        }
    }

    fn id(self) -> &'static str {
        match self {
            EntropyCat::Pool => "pool",
            EntropyCat::Keys => "keys",
            EntropyCat::Topology => "topology",
            EntropyCat::Gating => "gating",
            EntropyCat::GoalsInfo => "goals_info",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    category: WeightCategory,
    options: Vec<(String, Delta)>,
    knots: Vec<Knot>,
    per_item: Option<Delta>,
    unticked: bool,
    has_options: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WeightsTable {
    version: i64,
    settings: BM<String, Entry>,
    kept: BM<String, Json>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct EvalScore {
    pub entropy: i64,
    pub raw_entropy: i64,
    pub heat: i64,
    pub raw_heat: i64,
    pub entropy_categories: [i64; 5],
}

#[derive(Clone, Debug)]
struct MenuLoc {
    major_idx: usize,
    major_id: String,
    major_label: String,
    heading: String,
    minor_idx: usize,
    minor_label: String,
    hidden: bool,
    has_view: bool,
}

const CATEGORIES: [(&str, &str, bool); 7] = [
    ("pool", "Pool & Checks", true),
    ("keys", "Keys & Routing", true),
    ("topology", "Topology & Logic", true),
    ("gating", "Gating & Loadout", true),
    ("goals_info", "Goals & Scouting", true),
    ("heat", "Heat", false),
    ("none", "None", false),
];

fn weights_path_with(data_dir: Option<&P>, env_val: Option<&OsStr>) -> Option<PB> {
    if let Some(v) = env_val.filter(|x| !x.is_empty()) {
        return Some(PB::from(v));
    }
    data_dir.map(|d| d.join(WEIGHTS_FILE))
}

fn menu_locations(sch: &Schema) -> HM<String, MenuLoc> {
    let menu: Json = menu_json(sch);
    let mut out: HM<String, MenuLoc> = HM::new();
    let pages: &[Json] = menu.as_arr().unwrap_or(&[]);
    for (major_idx, page) in pages.iter().enumerate() {
        let major_id: String = page.get("id").and_then(Json::as_str).unwrap_or("other").to_string();
        let major_label: String = page.get("label").and_then(Json::as_str).unwrap_or("Unsorted").to_string();
        let heading: String = page.get("heading").and_then(Json::as_str).unwrap_or("In Dev").to_string();
        let sections: &[Json] = page.get("sections").and_then(Json::as_arr).unwrap_or(&[]);
        for (minor_idx, sec) in sections.iter().enumerate() {
            let minor_label: String = sec.get("label").and_then(Json::as_str).unwrap_or("").to_string();
            let mut view_ids: BS<&str> = BS::new();
            for it in sec.get("items").and_then(Json::as_arr).unwrap_or(&[]) {
                if let Some(id) = it.get("id").and_then(Json::as_str)
                    && it.get("view").is_some_and(|v| !matches!(v, Json::Null))
                {
                    view_ids.insert(id);
                }
            }
            for (field, hidden) in [("ids", false), ("hidden", true)] {
                let ids: &[Json] = sec.get(field).and_then(Json::as_arr).unwrap_or(&[]);
                for item in ids {
                    if let Some(id) = item.as_str() {
                        let has_view: bool = !hidden && view_ids.contains(id);
                        out.entry(id.to_string()).or_insert_with(|| MenuLoc {
                            major_idx,
                            major_id: major_id.clone(),
                            major_label: major_label.clone(),
                            heading: heading.clone(),
                            minor_idx,
                            minor_label: minor_label.clone(),
                            hidden,
                            has_view,
                        });
                    }
                }
            }
        }
    }
    out
}

fn set_len(v: &Value) -> i64 {
    match v {
        Value::Set(xs) => xs.len() as i64,
        _ => 0,
    }
}

fn option_json(value: &str, label: &str, tip: &str, hidden: bool, is_default: bool) -> Json {
    Json::obj()
        .with("value", value.into())
        .with("label", label.into())
        .with("tip", tip.into())
        .with("hidden", Json::Bool(hidden))
        .with("is_default", Json::Bool(is_default))
}

fn dep_value_label(on: Option<&Setting>, v: &Value) -> String {
    match v {
        Value::Bool(true) => "On".to_string(),
        Value::Bool(false) => "Off".to_string(),
        Value::Str(s) => on
            .and_then(|st| st.choices.iter().find(|c| c.id == *s))
            .map_or_else(|| s.clone(), |c| c.label.clone()),
        Value::Int(n) => n.to_string(),
        Value::Set(xs) => {
            if xs.is_empty() {
                "None".to_string()
            } else {
                xs.iter()
                    .map(|s| {
                        on.and_then(|st| st.choices.iter().find(|c| c.id == *s))
                            .map_or(s.as_str(), |c| c.label.as_str())
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        }
    }
}

fn format_dep(sch: &Schema, dep: &SD) -> String {
    let on: Option<&Setting> = sch.get(&dep.on);
    let label: &str = on.map_or(dep.on.as_str(), |st| st.label.as_str());
    match &dep.cond {
        SC::Is(v) => format!("{label} is {}", dep_value_label(on, v)),
        SC::IsNot(v) => format!("{label} is not {}", dep_value_label(on, v)),
        SC::In(vs) => {
            let parts: Vec<String> = vs.iter().map(|v| dep_value_label(on, v)).collect();
            format!("{label} is {}", parts.join(" or "))
        }
    }
}

fn setting_catalog_json(sch: &Schema, st: &Setting, loc: &MenuLoc) -> Json {
    let deps: Vec<Json> = st.deps.iter().map(|d| Json::from(format_dep(sch, d))).collect();
    let unsupported: bool = ootrr_core::slice::support::not_yet(&st.id);
    let mut row: Json = Json::obj()
        .with("id", st.id.as_str().into())
        .with("num", Json::Int(i64::from(st.num)))
        .with("label", st.label.as_str().into())
        .with("tip", st.tip.as_str().into())
        .with("kind", st.kind.name().into())
        .with("tag", st.tag.name().into())
        .with("group", st.group.as_str().into())
        .with("legacy", Json::Bool(st.legacy))
        .with("unsupported", Json::Bool(unsupported))
        .with("deps", Json::Arr(deps))
        .with("default", st.default.to_json())
        .with("heading", loc.heading.as_str().into())
        .with("major", loc.major_label.as_str().into())
        .with("major_id", loc.major_id.as_str().into())
        .with("major_idx", Json::Int(loc.major_idx as i64))
        .with("minor", loc.minor_label.as_str().into())
        .with("minor_idx", Json::Int(loc.minor_idx as i64))
        .with("hidden", Json::Bool(loc.hidden))
        .with("has_view", Json::Bool(loc.has_view));
    match st.kind {
        Kind::Toggle => {
            let def: bool = matches!(st.default, Value::Bool(true));
            let opts: Vec<Json> = vec![
                option_json("false", "Off", "", false, !def),
                option_json("true", "On", "", false, def),
            ];
            row.put("options", Json::Arr(opts));
        }
        Kind::Choice => {
            let opts: Vec<Json> = st
                .choices
                .iter()
                .map(|c| {
                    let is_def: bool = matches!(&st.default, Value::Str(d) if d == &c.id);
                    option_json(&c.id, &c.label, &c.tip, c.hidden, is_def)
                })
                .collect();
            row.put("options", Json::Arr(opts));
        }
        Kind::Multi => {
            let opts: Vec<Json> = st
                .choices
                .iter()
                .map(|c| {
                    let is_def: bool = matches!(&st.default, Value::Set(xs) if xs.iter().any(|x| x == &c.id));
                    option_json(&c.id, &c.label, &c.tip, c.hidden, is_def)
                })
                .collect();
            row.put("options", Json::Arr(opts));
            row.put("per_item", Json::Bool(true));
            row.put("default_count", Json::Int(set_len(&st.default)));
        }
        Kind::List => {
            row.put("per_item", Json::Bool(true));
            row.put("max_items", Json::Int(st.max_items as i64));
            row.put("default_count", Json::Int(set_len(&st.default)));
        }
        Kind::Number => {
            row.put("is_slider", Json::Bool(true));
            row.put("min", Json::Int(st.min));
            row.put("max", Json::Int(st.max));
            row.put("step", Json::Int(st.step));
            row.put("times", Json::Int(st.times));
            row.put("min_label", st.min_label.as_deref().map_or(Json::Null, Json::from));
        }
    }
    row
}

pub fn catalog() -> Json {
    let sch: &Schema = schema();
    let locs: HM<String, MenuLoc> = menu_locations(sch);
    let fallback: MenuLoc = MenuLoc {
        major_idx: usize::MAX,
        major_id: "other".to_string(),
        major_label: "Unsorted".to_string(),
        heading: "In Dev".to_string(),
        minor_idx: usize::MAX,
        minor_label: "Not placed yet".to_string(),
        hidden: false,
        has_view: false,
    };
    let mut rows: Vec<((usize, usize, u16), Json)> = Vec::with_capacity(sch.settings.len());
    for st in &sch.settings {
        let loc: &MenuLoc = locs.get(&st.id).unwrap_or(&fallback);
        let key: (usize, usize, u16) = (loc.major_idx, loc.minor_idx, st.num);
        rows.push((key, setting_catalog_json(sch, st, loc)));
    }
    rows.sort_by_key(|r| r.0);
    Json::Arr(rows.into_iter().map(|r| r.1).collect())
}

fn categories_json() -> Json {
    let items: Vec<Json> = CATEGORIES
        .iter()
        .map(|(id, label, is_entropy)| {
            Json::obj()
                .with("id", (*id).into())
                .with("label", (*label).into())
                .with("is_entropy", Json::Bool(*is_entropy))
        })
        .collect();
    Json::Arr(items)
}

fn max_settings(table: &WeightsTable, by_heat: bool) -> Settings {
    let mut s: Settings = Settings::default();
    let _ = s.set("open_forest", Value::s("open"));
    for st in &schema().settings {
        let Some(e) = table.settings.get(&st.id) else {
            continue;
        };
        let rank = |v: &Value| -> (i32, i32) {
            let d: Delta = eval_entry(st, e, v);
            if by_heat { (d.heat, d.entropy) } else { (d.entropy, d.heat) }
        };
        let vals: Vec<Value> = match st.kind {
            Kind::Toggle => vec![Value::Bool(false), Value::Bool(true)],
            Kind::Choice => st.choices.iter().map(|c| Value::s(&c.id)).collect(),
            Kind::Number => e.knots.iter().map(|k| Value::Int(k.value)).collect(),
            Kind::Multi => vec![Value::Set(Vec::new()), Value::Set(st.choices.iter().map(|c| c.id.clone()).collect())],
            Kind::List => Vec::new(),
        };
        if let Some(best) = vals.into_iter().max_by_key(|v| rank(v)).filter(|v| rank(v) > rank(&st.default)) {
            let _ = s.set(&st.id, best);
        }
    }
    match s.clone().finish() {
        Ok(done) => done,
        Err(_) => {
            s.normalize();
            s
        }
    }
}

fn enabled_settings_map(s: &Settings) -> Json {
    let mut norm: Settings = s.clone();
    norm.normalize();
    let mut out: Json = Json::obj();
    for st in &schema().settings {
        if !norm.is_enabled(&st.id) {
            continue;
        }
        if let Some(v) = norm.get(&st.id) {
            out.put(&st.id, v.to_json());
        }
    }
    out
}

fn presets_json(table: &WeightsTable) -> Json {
    let def: Settings = Settings::default();
    let mh: Settings = max_settings(table, true);
    let me: Settings = max_settings(table, false);
    Json::obj()
        .with("default", enabled_settings_map(&def))
        .with("max_heat", enabled_settings_map(&mh))
        .with("max_entropy", enabled_settings_map(&me))
}

fn lerp(x: i64, x0: i64, y0: i32, x1: i64, y1: i32) -> i32 {
    if x0 == x1 {
        return y0;
    }
    let num: i128 = (i128::from(x) - i128::from(x0)) * i128::from(y1 - y0);
    let den: i128 = i128::from(x1) - i128::from(x0);
    let half: i128 = den / 2;
    let step: i128 = if num >= 0 { (num + half) / den } else { (num - half) / den };
    y0.saturating_add(step as i32)
}

pub fn eval_knots(knots: &[Knot], val: i64) -> Delta {
    let Some(first) = knots.first() else {
        return Delta::default();
    };
    if val <= first.value {
        return Delta { entropy: first.entropy, heat: first.heat };
    }
    let Some(last) = knots.last() else {
        return Delta::default();
    };
    if val >= last.value {
        return Delta { entropy: last.entropy, heat: last.heat };
    }
    for pair in knots.windows(2) {
        let a: Knot = pair[0];
        let b: Knot = pair[1];
        if val >= a.value && val <= b.value {
            return Delta {
                entropy: lerp(val, a.value, a.entropy, b.value, b.entropy),
                heat: lerp(val, a.value, a.heat, b.value, b.heat),
            };
        }
    }
    Delta::default()
}

pub fn eval_entry(st: &Setting, e: &Entry, v: &Value) -> Delta {
    match v {
        Value::Bool(b) => {
            let k: &str = if *b { "true" } else { "false" };
            e.options.iter().find(|(opt, _)| opt == k).map(|(_, d)| *d).unwrap_or_default()
        }
        Value::Str(s) => e.options.iter().find(|(opt, _)| opt == s).map(|(_, d)| *d).unwrap_or_default(),
        Value::Int(n) => eval_knots(&e.knots, *n),
        Value::Set(xs) => match e.per_item {
            Some(d) => {
                let count: usize = match &st.default {
                    Value::Set(all) if e.unticked => all.iter().filter(|x| !xs.contains(x)).count(),
                    _ => xs.len(),
                };
                let n: i32 = i32::try_from(count).unwrap_or(i32::MAX);
                Delta {
                    entropy: d.entropy.saturating_mul(n),
                    heat: d.heat.saturating_mul(n),
                }
            }
            None => Delta::default(),
        },
    }
}

pub fn eval_settings(table: &WeightsTable, s: &Settings) -> EvalScore {
    let mut norm: Settings = s.clone();
    norm.normalize();
    let mut raw_entropy: i64 = 0;
    let mut raw_heat: i64 = 0;
    let mut cats: [i64; 5] = [0; 5];
    for st in &schema().settings {
        if !norm.is_enabled(&st.id) {
            continue;
        }
        let Some(entry) = table.settings.get(&st.id) else {
            continue;
        };
        let Some(val) = norm.get(&st.id) else {
            continue;
        };
        let d: Delta = eval_entry(st, entry, val);
        raw_heat += i64::from(d.heat);
        if d.entropy != 0 {
            let cat: EntropyCat = entry.category.to_entropy_category().unwrap_or(EntropyCat::Pool);
            let e64: i64 = i64::from(d.entropy);
            cats[cat.index()] += e64;
            raw_entropy += e64;
        }
    }
    EvalScore {
        entropy: raw_entropy.clamp(0, TOP),
        raw_entropy,
        heat: raw_heat.clamp(0, TOP),
        raw_heat,
        entropy_categories: cats,
    }
}

pub fn default_totals(table: &WeightsTable) -> EvalScore {
    eval_settings(table, &Settings::default())
}

pub fn max_totals(table: &WeightsTable) -> (EvalScore, EvalScore) {
    (
        eval_settings(table, &max_settings(table, true)),
        eval_settings(table, &max_settings(table, false)),
    )
}

fn eval_score_json(ev: &EvalScore) -> Json {
    let mut cats: Json = Json::obj();
    for (i, cat) in EntropyCat::ALL.iter().enumerate() {
        cats.put(cat.id(), Json::Int(ev.entropy_categories[i]));
    }
    Json::obj()
        .with("heat", Json::Int(ev.heat))
        .with("raw_heat", Json::Int(ev.raw_heat))
        .with("entropy", Json::Int(ev.entropy))
        .with("raw_entropy", Json::Int(ev.raw_entropy))
        .with("entropy_categories", cats)
}

fn build_summary(table: &WeightsTable) -> Json {
    let sch: &Schema = schema();
    let sch_ids: BS<&str> = sch.settings.iter().map(|s| s.id.as_str()).collect();
    let tbl_ids: BS<&str> = table.settings.keys().map(String::as_str).collect();
    let missing_ids: Vec<&str> = sch_ids.difference(&tbl_ids).copied().collect();
    let unknown_ids: Vec<&str> = table.kept.keys().map(String::as_str).collect();
    let mapped_count: i64 = sch_ids.intersection(&tbl_ids).count() as i64;
    let def: EvalScore = default_totals(table);
    let (mh, me): (EvalScore, EvalScore) = max_totals(table);
    Json::obj()
        .with("schema_count", Json::Int(sch.settings.len() as i64))
        .with("weights_count", Json::Int(file_rows(table).len() as i64))
        .with("mapped_count", Json::Int(mapped_count))
        .with("missing_ids", Json::strs(missing_ids))
        .with("unknown_ids", Json::strs(unknown_ids))
        .with("default", eval_score_json(&def))
        .with("max_heat", eval_score_json(&mh))
        .with("max_entropy", eval_score_json(&me))
}

fn check_obj_keys<'a>(j: &'a Json, allowed: &[&str], ctx: &str) -> Hr<&'a [(String, Json)]> {
    let pairs: &[(String, Json)] = j.as_obj().ok_or_else(|| Fail::bad(&format!("{ctx} must be an object")))?;
    let mut seen: BS<&str> = BS::new();
    for (k, _) in pairs {
        if !seen.insert(k.as_str()) {
            return Err(Fail::bad(&format!("{ctx}: duplicate key {k}")));
        }
        if !allowed.contains(&k.as_str()) {
            return Err(Fail::bad(&format!("{ctx}: unknown key {k}")));
        }
    }
    Ok(pairs)
}

fn req_i32(obj: &Json, key: &str, ctx: &str) -> Hr<i32> {
    let n: i64 = obj
        .get(key)
        .and_then(Json::as_i64)
        .ok_or_else(|| Fail::bad(&format!("{ctx}: {key} must be an integer")))?;
    i32::try_from(n).map_err(|_| Fail::bad(&format!("{ctx}: {key} out of i32 range")))
}

fn parse_delta(j: &Json, ctx: &str) -> Hr<Delta> {
    let _pairs: &[(String, Json)] = check_obj_keys(j, &["entropy", "heat"], ctx)?;
    Ok(Delta {
        entropy: req_i32(j, "entropy", ctx)?,
        heat: req_i32(j, "heat", ctx)?,
    })
}

fn option_rank(st: Option<&Setting>, key: &str) -> (usize, usize) {
    let Some(s) = st else {
        return (1, 0);
    };
    match s.kind {
        Kind::Toggle => match key {
            "false" => (0, 0),
            "true" => (0, 1),
            _ => (1, 0),
        },
        Kind::Choice | Kind::Multi => match s.choice_index(key) {
            Some(i) => (0, i),
            None => (1, 0),
        },
        Kind::Number | Kind::List => (1, 0),
    }
}

fn normalize_options(id: &str, opts: &mut Vec<(String, Delta)>) {
    let st: Option<&Setting> = schema().get(id);
    if st.is_none() {
        return;
    }
    opts.sort_by(|a, b| {
        let ra: (usize, usize) = option_rank(st, &a.0);
        let rb: (usize, usize) = option_rank(st, &b.0);
        ra.cmp(&rb).then_with(|| a.0.cmp(&b.0))
    });
}

fn parse_entry(id: &str, row: &Json) -> Hr<Entry> {
    let _pairs: &[(String, Json)] = check_obj_keys(row, &["category", "options", "knots", "per_item", "unticked"], id)?;
    let cat_str: &str = row
        .get("category")
        .and_then(Json::as_str)
        .ok_or_else(|| Fail::bad(&format!("{id}: missing string category")))?;
    let category: WeightCategory = WeightCategory::parse(cat_str)
        .ok_or_else(|| Fail::bad(&format!("{id}: invalid category {cat_str}")))?;
    let mut options: Vec<(String, Delta)> = Vec::new();
    let has_options: bool = row.get("options").is_some();
    if let Some(opts_j) = row.get("options") {
        let opt_pairs: &[(String, Json)] = opts_j
            .as_obj()
            .ok_or_else(|| Fail::bad(&format!("{id}: options must be an object")))?;
        let mut seen_opts: BS<&str> = BS::new();
        for (k, v) in opt_pairs {
            if !seen_opts.insert(k.as_str()) {
                return Err(Fail::bad(&format!("{id}: duplicate option {k}")));
            }
            let ctx: String = format!("{id}.options.{k}");
            let d: Delta = parse_delta(v, &ctx)?;
            options.push((k.clone(), d));
        }
        normalize_options(id, &mut options);
    }
    let mut knots: Vec<Knot> = Vec::new();
    if let Some(knots_j) = row.get("knots") {
        let arr: &[Json] = knots_j
            .as_arr()
            .ok_or_else(|| Fail::bad(&format!("{id}: knots must be an array")))?;
        if arr.is_empty() {
            return Err(Fail::bad(&format!("{id}: knots must not be empty")));
        }
        let mut seen_vals: BS<i64> = BS::new();
        for (i, item) in arr.iter().enumerate() {
            let ctx: String = format!("{id}.knots[{i}]");
            let _k_pairs: &[(String, Json)] = check_obj_keys(item, &["value", "entropy", "heat"], &ctx)?;
            let value: i64 = item
                .get("value")
                .and_then(Json::as_i64)
                .ok_or_else(|| Fail::bad(&format!("{ctx}: value must be an integer")))?;
            if !seen_vals.insert(value) {
                return Err(Fail::bad(&format!("{id}: duplicate knot value {value}")));
            }
            let entropy: i32 = req_i32(item, "entropy", &ctx)?;
            let heat: i32 = req_i32(item, "heat", &ctx)?;
            knots.push(Knot { value, entropy, heat });
        }
        knots.sort_by_key(|k| k.value);
    }
    let per_item: Option<Delta> = match row.get("per_item") {
        Some(v) => Some(parse_delta(v, &format!("{id}.per_item"))?),
        None => None,
    };
    let unticked: bool = match row.get("unticked") {
        Some(v) => v.as_bool().ok_or_else(|| Fail::bad(&format!("{id}: unticked must be true or false")))?,
        None => false,
    };
    if !knots.is_empty() && !options.is_empty() {
        return Err(Fail::bad(&format!("{id}: cannot have both knots and options")));
    }
    if !knots.is_empty() && per_item.is_some() {
        return Err(Fail::bad(&format!("{id}: cannot have both knots and per_item")));
    }
    let keep_options: bool = has_options || knots.is_empty();
    Ok(Entry {
        category,
        options,
        knots,
        per_item,
        unticked,
        has_options: keep_options,
    })
}

fn parse_weights_table(j: &Json) -> Hr<WeightsTable> {
    let _top: &[(String, Json)] = check_obj_keys(j, &["version", "settings"], "weights")?;
    let version: i64 = j
        .get("version")
        .and_then(Json::as_i64)
        .ok_or_else(|| Fail::bad("version must be an integer"))?;
    if version != WEIGHTS_VERSION {
        return Err(Fail::bad(&format!("weights version must be {WEIGHTS_VERSION}")));
    }
    let rows: &[(String, Json)] = j
        .get("settings")
        .and_then(Json::as_obj)
        .ok_or_else(|| Fail::bad("settings must be an object"))?;
    let mut settings: BM<String, Entry> = BM::new();
    for (id, row) in rows {
        if schema().get(id).is_none() {
            return Err(Fail::bad(&format!("{id} is not a setting")));
        }
        if settings.contains_key(id) {
            return Err(Fail::bad(&format!("duplicate setting id {id}")));
        }
        let entry: Entry = parse_entry(id, row)?;
        settings.insert(id.clone(), entry);
    }
    Ok(WeightsTable { version, settings, kept: BM::new() })
}

fn category_of(st: &Setting) -> WeightCategory {
    match st.group.as_str() {
        "world" => WeightCategory::Topology,
        "shuffle" => WeightCategory::Pool,
        "keys" => WeightCategory::Keys,
        "goal" => WeightCategory::GoalsInfo,
        "starting" => WeightCategory::Gating,
        "difficulty" => WeightCategory::Heat,
        _ => WeightCategory::None,
    }
}

fn zero_entry(st: &Setting) -> Entry {
    let zero = |k: &str| (k.to_string(), Delta::default());
    let mut e: Entry = Entry {
        category: category_of(st),
        options: Vec::new(),
        knots: Vec::new(),
        per_item: None,
        unticked: false,
        has_options: st.kind != Kind::Number,
    };
    match st.kind {
        Kind::Toggle => e.options = vec![zero("false"), zero("true")],
        Kind::Choice => e.options = st.choices.iter().map(|c| zero(&c.id)).collect(),
        Kind::Multi | Kind::List => e.per_item = Some(Delta::default()),
        Kind::Number => {
            let value: i64 = if let Value::Int(n) = st.default { n } else { st.min };
            e.knots = vec![Knot { value, entropy: 0, heat: 0 }];
        }
    }
    e
}

fn file_delta(j: &Json, ctx: &str) -> Hr<Delta> {
    let get = |key: &str| if j.get(key).is_some() { req_i32(j, key, ctx) } else { Ok(0) };
    Ok(Delta { entropy: get("randomness")?, heat: get("difficulty")? })
}

fn entry_from_file(st: &Setting, row: &Json) -> Hr<Entry> {
    let id: &str = &st.id;
    let mut e: Entry = zero_entry(st);
    match st.kind {
        Kind::Number => {
            let arr: &[Json] = row.as_arr().ok_or_else(|| Fail::bad(&format!("{id} must be a list")))?;
            if arr.is_empty() {
                return Err(Fail::bad(&format!("{id} must not be empty")));
            }
            e.knots.clear();
            for (i, p) in arr.iter().enumerate() {
                let ctx: String = format!("{id}[{i}]");
                check_obj_keys(p, &["at", "randomness", "difficulty"], &ctx)?;
                let value: i64 =
                    p.get("at").and_then(Json::as_i64).ok_or_else(|| Fail::bad(&format!("{ctx}: at must be an integer")))?;
                if e.knots.last().is_some_and(|k| k.value >= value) {
                    return Err(Fail::bad(&format!("{ctx}: at must rise")));
                }
                let d: Delta = file_delta(p, &ctx)?;
                e.knots.push(Knot { value, entropy: d.entropy, heat: d.heat });
            }
        }
        Kind::Multi | Kind::List => {
            let [(k, d)] = check_obj_keys(row, &["each", "unticked"], id)? else {
                return Err(Fail::bad(&format!("{id} must hold either each or unticked")));
            };
            check_obj_keys(d, &["randomness", "difficulty"], id)?;
            e.per_item = Some(file_delta(d, id)?);
            e.unticked = k == "unticked";
        }
        Kind::Toggle | Kind::Choice => {
            let known: Vec<String> = e.options.iter().map(|(k, _)| k.clone()).collect();
            let known: Vec<&str> = known.iter().map(String::as_str).collect();
            for (k, d) in check_obj_keys(row, &known, id)? {
                let ctx: String = format!("{id}.{k}");
                check_obj_keys(d, &["randomness", "difficulty"], &ctx)?;
                let d: Delta = file_delta(d, &ctx)?;
                e.options.iter_mut().filter(|(o, _)| o == k).for_each(|(_, x)| *x = d);
            }
        }
    }
    Ok(e)
}

fn table_from_file(j: &Json) -> Hr<WeightsTable> {
    let rows: &[(String, Json)] = j.as_obj().ok_or_else(|| Fail::bad("the scores must be an object"))?;
    let mut t: WeightsTable = empty_table();
    let mut seen: BS<&str> = BS::new();
    for (id, row) in rows {
        if !seen.insert(id) {
            return Err(Fail::bad(&format!("duplicate setting id {id}")));
        }
        match schema().get(id) {
            Some(st) => {
                t.settings.insert(id.clone(), entry_from_file(st, row)?);
            }
            None if row.as_obj().is_some() || row.as_arr().is_some() => {
                t.kept.insert(id.clone(), row.clone());
            }
            None => return Err(Fail::bad(&format!("{id} is not a score"))),
        }
    }
    for st in &schema().settings {
        t.settings.entry(st.id.clone()).or_insert_with(|| zero_entry(st));
    }
    Ok(t)
}

fn put_delta(mut out: Json, entropy: i32, heat: i32) -> Json {
    for (k, n) in [("randomness", entropy), ("difficulty", heat)] {
        if n != 0 {
            out.put(k, Json::Int(i64::from(n)));
        }
    }
    out
}

fn entry_to_file(e: &Entry) -> Option<Json> {
    let zero = |d: &Delta| *d == Delta::default();
    if !e.knots.is_empty() {
        let scored: bool = e.knots.iter().any(|k| k.entropy != 0 || k.heat != 0);
        let at = |k: &Knot| put_delta(Json::obj().with("at", Json::Int(k.value)), k.entropy, k.heat);
        return scored.then(|| Json::Arr(e.knots.iter().map(at).collect()));
    }
    let mut out: Json = Json::obj();
    for (k, d) in e.options.iter().filter(|(_, d)| !zero(d)) {
        out.put(k, put_delta(Json::obj(), d.entropy, d.heat));
    }
    if let Some(d) = e.per_item.filter(|d| !zero(d)) {
        out.put(if e.unticked { "unticked" } else { "each" }, put_delta(Json::obj(), d.entropy, d.heat));
    }
    out.as_obj().is_some_and(|o| !o.is_empty()).then_some(out)
}

fn file_rows(t: &WeightsTable) -> BM<&str, Json> {
    let mut rows: BM<&str, Json> = t.kept.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
    rows.extend(t.settings.iter().filter_map(|(k, e)| Some((k.as_str(), entry_to_file(e)?))));
    rows
}

fn one_line(j: &Json) -> String {
    let name = |k: &str| Json::from(k).pretty();
    match j {
        Json::Obj(ps) => {
            let ps: Vec<String> = ps.iter().map(|(k, v)| format!("{}: {}", name(k), one_line(v))).collect();
            format!("{{{}}}", ps.join(", "))
        }
        Json::Arr(xs) => format!("[{}]", xs.iter().map(one_line).collect::<Vec<_>>().join(", ")),
        x => x.pretty(),
    }
}

fn file_text(t: &WeightsTable) -> String {
    let rows: Vec<String> =
        file_rows(t).iter().map(|(k, v)| format!("  {}: {}", Json::from(*k).pretty(), one_line(v))).collect();
    if rows.is_empty() { "{}\n".to_string() } else { format!("{{\n{}\n}}\n", rows.join(",\n")) }
}

fn delta_json(d: Delta) -> Json {
    Json::obj()
        .with("entropy", Json::Int(i64::from(d.entropy)))
        .with("heat", Json::Int(i64::from(d.heat)))
}

fn entry_to_json(e: &Entry) -> Json {
    let mut out: Json = Json::obj().with("category", e.category.id().into());
    if !e.knots.is_empty() {
        let ks: Vec<Json> = e
            .knots
            .iter()
            .map(|k| {
                Json::obj()
                    .with("value", Json::Int(k.value))
                    .with("entropy", Json::Int(i64::from(k.entropy)))
                    .with("heat", Json::Int(i64::from(k.heat)))
            })
            .collect();
        out.put("knots", Json::Arr(ks));
    } else if e.has_options || !e.options.is_empty() || e.per_item.is_some() {
        let mut opts: Json = Json::obj();
        for (k, d) in &e.options {
            opts.put(k, delta_json(*d));
        }
        out.put("options", opts);
    }
    if let Some(d) = e.per_item {
        out.put("per_item", delta_json(d));
    }
    if e.unticked {
        out.put("unticked", Json::Bool(true));
    }
    out
}

fn table_to_json(t: &WeightsTable) -> Json {
    let mut settings_j: Json = Json::obj();
    for (id, entry) in &t.settings {
        settings_j.put(id, entry_to_json(entry));
    }
    Json::obj()
        .with("version", Json::Int(t.version))
        .with("settings", settings_j)
}

fn empty_table() -> WeightsTable {
    WeightsTable { version: WEIGHTS_VERSION, settings: BM::new(), kept: BM::new() }
}

fn load_response(
    found: bool,
    weights_path_str: &str,
    error: Option<String>,
    table: &WeightsTable,
) -> Json {
    Json::obj()
        .with("found", Json::Bool(found))
        .with("weights_path", weights_path_str.into())
        .with("error", error.map_or(Json::Null, Json::from))
        .with("version", Json::Int(table.version))
        .with("settings_count", Json::Int(file_rows(table).len() as i64))
        .with("weights", table_to_json(table))
        .with("catalog", catalog())
        .with("categories", categories_json())
        .with("presets", presets_json(table))
        .with("summary", build_summary(table))
}

pub fn load(data_dir: Option<&P>) -> Hr<Json> {
    load_from(data_dir, std::env::var_os(WEIGHTS_ENV).as_deref())
}

fn load_from(data_dir: Option<&P>, env_val: Option<&OsStr>) -> Hr<Json> {
    let Some(path): Option<PB> = weights_path_with(data_dir, env_val) else {
        let msg: String = format!(
            "no Data Folder set ({WEIGHTS_FILE} not found; switch Data Folder in Settings or save to create it)"
        );
        return Ok(load_response(false, "", Some(msg), &empty_table()));
    };
    let shown: String = gs::shown(&path);
    let text: String = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) if e.kind() == IK::NotFound => {
            let msg: String = format!("{shown} not found; switch Data Folder in Settings or save to create it");
            return Ok(load_response(false, &shown, Some(msg), &empty_table()));
        }
        Err(e) => {
            return Err(Fail::new(500, &format!("failed to read {shown}: {e}")));
        }
    };
    let parsed: Json = json::parse_with(&text, &BIG)
        .map_err(|e| Fail::new(422, &format!("{shown}: {e}")))?;
    let table: WeightsTable = table_from_file(&parsed)
        .map_err(|f| Fail::new(422, &format!("{shown}: {}", f.msg)))?;
    Ok(load_response(true, &shown, None, &table))
}

fn default_write_rename(tmp: &P, dst: &P, text: &str) -> Hr<()> {
    fs::write(tmp, text.as_bytes())
        .map_err(|e| Fail::new(500, &format!("failed to write {}: {e}", tmp.display())))?;
    fs::rename(tmp, dst)
        .map_err(|e| Fail::new(500, &format!("failed to save {}: {e}", dst.display())))?;
    Ok(())
}

pub fn save(data_dir: Option<&P>, body: &Json) -> Hr<Json> {
    save_with(data_dir, body, default_write_rename)
}

#[cfg(test)]
pub fn save_with<F: FnMut(&P, &P, &str) -> Hr<()>>(
    data_dir: Option<&P>,
    body: &Json,
    write_rename: F,
) -> Hr<Json> {
    save_from(data_dir, std::env::var_os(WEIGHTS_ENV).as_deref(), body, write_rename)
}

#[cfg(not(test))]
fn save_with<F: FnMut(&P, &P, &str) -> Hr<()>>(
    data_dir: Option<&P>,
    body: &Json,
    write_rename: F,
) -> Hr<Json> {
    save_from(data_dir, std::env::var_os(WEIGHTS_ENV).as_deref(), body, write_rename)
}

fn save_from<F: FnMut(&P, &P, &str) -> Hr<()>>(
    data_dir: Option<&P>,
    env_val: Option<&OsStr>,
    body: &Json,
    mut write_rename: F,
) -> Hr<Json> {
    let path: PB = weights_path_with(data_dir, env_val)
        .ok_or_else(|| Fail::new(404, "no Data Folder or OOTRR_SCORE_WEIGHTS configured"))?;
    let doc: &Json = if body.get("version").is_none() && body.get("settings").is_none() {
        body.get("weights").unwrap_or(body)
    } else {
        body
    };
    let mut table: WeightsTable = parse_weights_table(doc)?;
    let _guard: MG<'_, ()> = crate::data_lock::hold();
    let shown: String = gs::shown(&path);
    match fs::read_to_string(&path) {
        Ok(existing_text) => {
            if let Ok(existing_json) = json::parse_with(&existing_text, &BIG)
                && let Ok(old) = table_from_file(&existing_json)
            {
                table.kept = old.kept;
            }
        }
        Err(e) if e.kind() == IK::NotFound => {}
        Err(e) => {
            return Err(Fail::new(500, &format!("failed to read {shown}: {e}")));
        }
    }
    let formatted: String = file_text(&table);
    let check = |text: &str| -> Hr<WeightsTable> {
        table_from_file(&json::parse_with(text, &BIG).map_err(|e| Fail::bad(&e.to_string()))?)
    };
    check(&formatted)?;
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty() && !p.is_dir()) {
        fs::create_dir_all(parent)
            .map_err(|e| Fail::new(500, &format!("failed to create {}: {e}", parent.display())))?;
    }
    let tmp: PB = path.with_extension("json.tmp");
    if let Err(e) = write_rename(&tmp, &path, &formatted) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    let verify_text: String = fs::read_to_string(&path)
        .map_err(|e| Fail::new(500, &format!("failed to verify saved {shown}: {e}")))?;
    let verify_table: WeightsTable = check(&verify_text)
        .map_err(|f| Fail::new(500, &format!("saved {shown} failed validation: {}", f.msg)))?;
    let summary: Json = build_summary(&verify_table);
    Ok(Json::obj()
        .with("ok", true.into())
        .with("weights_path", shown.into())
        .with("version", Json::Int(verify_table.version))
        .with("settings_count", Json::Int(file_rows(&verify_table).len() as i64))
        .with("summary", summary)
        .with("weights", table_to_json(&verify_table)))
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    const SHIPPED: &str = include_str!("../../data/setting_scores.json");
    static SEQ: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PB);

    impl TempDir {
        fn new(tag: &str) -> TempDir {
            let seq: u64 = SEQ.fetch_add(1, Ordering::Relaxed);
            let d: PB = std::env::temp_dir().join(format!("ootrr-scores-{tag}-{}-{seq}", std::process::id()));
            let _ = fs::remove_dir_all(&d);
            fs::create_dir_all(&d).unwrap();
            TempDir(d)
        }

        fn path(&self) -> &P {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn weights_path_prefers_non_empty_env_and_falls_back_to_data_dir() {
        let dir: &P = P::new("data_folder");
        assert_eq!(weights_path_with(Some(dir), None), Some(dir.join(WEIGHTS_FILE)));
        assert_eq!(weights_path_with(Some(dir), Some(OsStr::new(""))), Some(dir.join(WEIGHTS_FILE)));
        assert_eq!(
            weights_path_with(Some(dir), Some(OsStr::new("override.json"))),
            Some(PB::from("override.json"))
        );
        assert_eq!(weights_path_with(None, None), None);
        assert_eq!(
            weights_path_with(None, Some(OsStr::new("only_env.json"))),
            Some(PB::from("only_env.json"))
        );
    }

    #[test]
    fn catalog_covers_every_schema_setting_with_expected_fields_and_stable_order() {
        let sch: &Schema = schema();
        let cat: Json = catalog();
        let rows: &[Json] = cat.as_arr().unwrap();
        assert_eq!(rows.len(), sch.settings.len());

        let mut seen_ids: BS<&str> = BS::new();
        let mut prev_key: (i64, i64, i64) = (-1, -1, -1);
        let mut seen_kinds: BS<&str> = BS::new();
        for row in rows {
            let id: &str = row.get("id").and_then(Json::as_str).unwrap();
            assert!(seen_ids.insert(id), "duplicate catalog id {id}");
            let st: &Setting = sch.get(id).unwrap();
            let major_idx: i64 = row.get("major_idx").and_then(Json::as_i64).unwrap();
            let minor_idx: i64 = row.get("minor_idx").and_then(Json::as_i64).unwrap();
            let num: i64 = row.get("num").and_then(Json::as_i64).unwrap();
            assert_eq!(num, i64::from(st.num));
            let key: (i64, i64, i64) = (major_idx, minor_idx, num);
            assert!(key >= prev_key, "out of order at {id}: {key:?} < {prev_key:?}");
            prev_key = key;

            for req in ["label", "tip", "kind", "tag", "group", "default", "heading", "major", "major_id", "minor"] {
                assert!(row.get(req).is_some(), "{id} missing {req}");
            }
            assert!(row.get("hidden").and_then(Json::as_bool).is_some());
            assert_eq!(row.get("tag").and_then(Json::as_str), Some(st.tag.name()), "{id} tag");
            assert_eq!(row.get("group").and_then(Json::as_str), Some(st.group.as_str()), "{id} group");
            assert_eq!(row.get("legacy").and_then(Json::as_bool), Some(st.legacy), "{id} legacy");
            assert_eq!(
                row.get("unsupported").and_then(Json::as_bool),
                Some(ootrr_core::slice::support::not_yet(&st.id)),
                "{id} unsupported"
            );
            let deps: &[Json] = row.get("deps").and_then(Json::as_arr).unwrap();
            assert_eq!(deps.len(), st.deps.len(), "{id} deps len");
            for d in deps {
                assert!(d.as_str().is_some_and(|s| !s.is_empty()), "{id} empty dep");
            }
            assert!(row.get("has_view").and_then(Json::as_bool).is_some(), "{id} has_view");

            let kind: &str = row.get("kind").and_then(Json::as_str).unwrap();
            assert_eq!(kind, st.kind.name());
            seen_kinds.insert(kind);
            match st.kind {
                Kind::Toggle => {
                    let opts: &[Json] = row.get("options").and_then(Json::as_arr).unwrap();
                    assert_eq!(opts.len(), 2);
                    assert_eq!(opts[0].get("value").and_then(Json::as_str), Some("false"));
                    assert_eq!(opts[0].get("label").and_then(Json::as_str), Some("Off"));
                    assert_eq!(opts[1].get("value").and_then(Json::as_str), Some("true"));
                    assert_eq!(opts[1].get("label").and_then(Json::as_str), Some("On"));
                    let def_count: usize = opts.iter().filter(|o| o.get("is_default").and_then(Json::as_bool) == Some(true)).count();
                    assert_eq!(def_count, 1);
                }
                Kind::Choice => {
                    let opts: &[Json] = row.get("options").and_then(Json::as_arr).unwrap();
                    assert_eq!(opts.len(), st.choices.len());
                    let def_count: usize = opts.iter().filter(|o| o.get("is_default").and_then(Json::as_bool) == Some(true)).count();
                    assert_eq!(def_count, 1);
                }
                Kind::Multi => {
                    let opts: &[Json] = row.get("options").and_then(Json::as_arr).unwrap();
                    assert_eq!(opts.len(), st.choices.len());
                    assert_eq!(row.get("per_item"), Some(&Json::Bool(true)));
                    assert!(row.get("default_count").and_then(Json::as_i64).is_some());
                }
                Kind::List => {
                    assert_eq!(row.get("per_item"), Some(&Json::Bool(true)));
                    assert_eq!(row.get("max_items").and_then(Json::as_i64), Some(st.max_items as i64));
                    assert!(row.get("default_count").and_then(Json::as_i64).is_some());
                }
                Kind::Number => {
                    assert_eq!(row.get("is_slider"), Some(&Json::Bool(true)));
                    assert_eq!(row.get("min").and_then(Json::as_i64), Some(st.min));
                    assert_eq!(row.get("max").and_then(Json::as_i64), Some(st.max));
                    assert_eq!(row.get("step").and_then(Json::as_i64), Some(st.step));
                    assert_eq!(row.get("times").and_then(Json::as_i64), Some(st.times));
                    assert!(row.get("min_label").is_some());
                }
            }
        }
        for k in ["toggle", "choice", "number", "multi", "list"] {
            assert!(seen_kinds.contains(k), "missing kind {k}");
        }
        let eh: &Json = rows.iter().find(|r| r.get("id").and_then(Json::as_str) == Some("enemy_health")).unwrap();
        assert_eq!(eh.get("min_label").and_then(Json::as_str), Some("Insta-Kill"));
        assert_eq!(eh.get("has_view"), Some(&Json::Bool(false)));
        let scrub_b: &Json = rows.iter().find(|r| r.get("id").and_then(Json::as_str) == Some("shuffle_scrubs_b")).unwrap();
        assert_eq!(scrub_b.get("hidden"), Some(&Json::Bool(true)));
        assert_eq!(scrub_b.get("has_view"), Some(&Json::Bool(false)));

        let by_id = |target: &str| -> &Json {
            rows.iter().find(|r| r.get("id").and_then(Json::as_str) == Some(target)).unwrap()
        };
        let lr: &Json = by_id("logic_rules");
        assert_eq!(lr.get("tag").and_then(Json::as_str), Some("core"));
        assert_eq!(lr.get("group").and_then(Json::as_str), Some("world"));
        assert_eq!(lr.get("legacy"), Some(&Json::Bool(false)));
        assert_eq!(lr.get("unsupported"), Some(&Json::Bool(false)));
        assert_eq!(lr.get("has_view"), Some(&Json::Bool(true)));
        assert_eq!(lr.get("deps"), Some(&Json::Arr(Vec::new())));

        let dot: &Json = by_id("open_door_of_time");
        assert_eq!(dot.get("legacy"), Some(&Json::Bool(true)));

        let bs_row: &Json = by_id("bridge_stones");
        assert_eq!(bs_row.get("unsupported"), Some(&Json::Bool(true)));
        assert_eq!(bs_row.get("deps"), Some(&Json::strs(["Rainbow Bridge is Spiritual Stones"])));

        let of_row: &Json = by_id("open_forest");
        assert_eq!(of_row.get("deps"), Some(&Json::strs(["Starting age is not Adult"])));

        let esc_row: &Json = by_id("door_of_time_escape");
        assert_eq!(esc_row.get("deps"), Some(&Json::strs(["Door of Time is Open or Closed - Song Only"])));
    }

    #[test]
    fn eval_knots_and_lerp_match_rust_rounding_parity() {
        let knots: Vec<Knot> = vec![
            Knot { value: 25, entropy: 0, heat: -10 },
            Knot { value: 100, entropy: 0, heat: 0 },
            Knot { value: 500, entropy: 0, heat: 8 },
        ];
        assert_eq!(eval_knots(&knots, 0).heat, -10);
        assert_eq!(eval_knots(&knots, 25).heat, -10);
        assert_eq!(eval_knots(&knots, 100).heat, 0);
        assert_eq!(eval_knots(&knots, 500).heat, 8);
        assert_eq!(eval_knots(&knots, 999).heat, 8);
        assert_eq!(eval_knots(&knots, 50).heat, -7);
        assert_eq!(eval_knots(&knots, 300).heat, 4);

        let odd_knots: Vec<Knot> = vec![
            Knot { value: 25, entropy: 0, heat: -10 },
            Knot { value: 100, entropy: 0, heat: 0 },
            Knot { value: 500, entropy: 0, heat: 9 },
        ];
        assert_eq!(eval_knots(&odd_knots, 300).heat, 5);

        let neg_slope: Vec<Knot> = vec![
            Knot { value: 0, entropy: 0, heat: 0 },
            Knot { value: 10, entropy: 0, heat: -5 },
        ];
        assert_eq!(eval_knots(&neg_slope, 5).heat, -3);
        assert_eq!(eval_knots(&neg_slope, 3).heat, -2);
        assert_eq!(eval_knots(&neg_slope, 2).heat, -1);
    }

    #[test]
    fn the_shipped_file_scores_zero_and_top_and_saves_unchanged() {
        let parsed: Json = json::parse_with(SHIPPED, &BIG).unwrap();
        let table: WeightsTable = table_from_file(&parsed).unwrap();
        let def: EvalScore = default_totals(&table);
        assert_eq!((def.raw_heat, def.raw_entropy), (0, 0));
        let (mh, me): (EvalScore, EvalScore) = max_totals(&table);
        assert_eq!((mh.heat, mh.raw_heat), (TOP, TOP));
        assert_eq!((me.entropy, me.raw_entropy), (TOP, TOP));
        assert_eq!(me.entropy_categories.iter().sum::<i64>(), TOP);
        assert!(table.kept.is_empty());

        let dir: TempDir = TempDir::new("roundtrip");
        let saved: Json = save_from(Some(dir.path()), None, &table_to_json(&table), default_write_rename).unwrap();
        assert_eq!(saved.get("ok"), Some(&Json::Bool(true)));
        assert_eq!(saved.get("settings_count"), Some(&Json::Int(parsed.as_obj().unwrap().len() as i64)));
        let text: String = fs::read_to_string(dir.path().join(WEIGHTS_FILE)).unwrap();
        assert_eq!(text, SHIPPED.replace("\r\n", "\n"));
    }

    #[test]
    fn the_manager_and_the_randomizer_give_the_same_scores() {
        let table: WeightsTable = table_from_file(&json::parse_with(SHIPPED, &BIG).unwrap()).unwrap();
        let mut some: Settings = Settings::default();
        some.set("enemy_health", Value::Int(330)).unwrap();
        some.set("shuffle_pots", Value::s("all")).unwrap();
        some.set("shuffle_songs", Value::s("anywhere")).unwrap();
        let Some(Value::Set(groups)) = some.get("enemy_groups").cloned() else { panic!("enemy_groups is not a set") };
        some.set("enemy_randomizer", Value::s("all")).unwrap();
        some.set("enemy_groups", Value::Set(groups[2..].to_vec())).unwrap();
        for s in [Settings::default(), max_settings(&table, true), max_settings(&table, false), some] {
            let mine: EvalScore = eval_settings(&table, &s);
            let (r, d): (u8, u8) = ootrr_core::settings::scores::totals(s.values(), false);
            assert_eq!((mine.entropy, mine.heat), (i64::from(r), i64::from(d)));
        }
    }

    fn one(id: &str, entry: Json) -> Json {
        Json::obj().with("version", Json::Int(1)).with("settings", Json::obj().with(id, entry))
    }

    fn toggle(entropy: i32, heat: i32) -> Json {
        Json::obj().with("category", "heat".into()).with(
            "options",
            Json::obj()
                .with("false", delta_json(Delta::default()))
                .with("true", delta_json(Delta { entropy, heat })),
        )
    }

    fn knots(ks: &[(i64, i32, i32)]) -> Json {
        let ks: Vec<Json> = ks
            .iter()
            .map(|(v, e, h)| {
                Json::obj()
                    .with("value", Json::Int(*v))
                    .with("entropy", Json::Int(i64::from(*e)))
                    .with("heat", Json::Int(i64::from(*h)))
            })
            .collect();
        Json::obj().with("category", "heat".into()).with("knots", Json::Arr(ks))
    }

    #[test]
    fn eval_settings_clamps_routes_categories_and_ignores_disabled() {
        let file: &str = r#"{
            "enemy_health": [{"at": 25, "difficulty": -15}, {"at": 100}, {"at": 500, "difficulty": 220}],
            "starting_items": {"each": {"randomness": -2, "difficulty": 1}},
            "ice_trap_count": [{"at": 0}, {"at": 10, "randomness": 5, "difficulty": 20}],
            "no_heart_drops": {"true": {"randomness": 210}}
        }"#;
        let table: WeightsTable = table_from_file(&json::parse_with(file, &BIG).unwrap()).unwrap();

        let mut low: Settings = Settings::default();
        low.set("enemy_health", Value::Int(25)).unwrap();
        low.set("starting_items", Value::set(&["ocarina", "bow", "hookshot"])).unwrap();
        low.set("ice_trap_count", Value::Int(10)).unwrap();
        let ev_low: EvalScore = eval_settings(&table, &low);
        assert_eq!((ev_low.raw_heat, ev_low.heat), (-12, 0));
        assert_eq!((ev_low.raw_entropy, ev_low.entropy), (-6, 0));
        assert_eq!(ev_low.entropy_categories, [0, 0, 0, -6, 0]);

        let mut high: Settings = Settings::default();
        high.set("enemy_health", Value::Int(500)).unwrap();
        high.set("no_heart_drops", Value::Bool(true)).unwrap();
        let ev_high: EvalScore = eval_settings(&table, &high);
        assert_eq!((ev_high.raw_heat, ev_high.heat), (220, 200));
        assert_eq!((ev_high.raw_entropy, ev_high.entropy), (210, 200));
        assert_eq!(ev_high.entropy_categories, [210, 0, 0, 0, 0]);
    }

    #[test]
    fn save_rejects_none_data_dir_and_bad_extra_keys() {
        let empty_ok: Json = Json::obj().with("version", Json::Int(1)).with("settings", Json::obj());
        assert_eq!(save_from(None, None, &empty_ok, default_write_rename).unwrap_err().status, 404);
        let dir: TempDir = TempDir::new("extra-keys");
        let extra_top: Json = empty_ok.clone().with("extra", Json::Bool(true));
        assert_eq!(save_from(Some(dir.path()), None, &extra_top, default_write_rename).unwrap_err().status, 400);

        let wrapped: Json = Json::obj().with("weights", empty_ok);
        let res: Json = save_from(Some(dir.path()), None, &wrapped, default_write_rename).unwrap();
        assert_eq!(res.get("ok"), Some(&Json::Bool(true)));
        assert_eq!(res.get("settings_count"), Some(&Json::Int(0)));
    }

    #[test]
    fn load_handles_missing_file_and_none_data_dir_without_error() {
        let dir: TempDir = TempDir::new("missing");
        let res_missing: Json = load_from(Some(dir.path()), None).unwrap();
        assert_eq!(res_missing.get("found"), Some(&Json::Bool(false)));
        assert_eq!(res_missing.get("version"), Some(&Json::Int(1)));
        assert_eq!(res_missing.get("settings_count"), Some(&Json::Int(0)));
        assert_eq!(
            res_missing.get("weights").and_then(|w| w.get("settings")).and_then(Json::as_obj),
            Some(&[][..])
        );
        let err_str: &str = res_missing.get("error").and_then(Json::as_str).unwrap();
        assert!(err_str.contains(WEIGHTS_FILE), "{err_str}");
        assert!(err_str.contains("switch Data Folder in Settings or save to create it"), "{err_str}");
        assert!(res_missing.get("catalog").and_then(Json::as_arr).is_some_and(|a| !a.is_empty()));
        assert_eq!(res_missing.get("categories").and_then(Json::as_arr).map(|a| a.len()), Some(7));
        assert!(res_missing.get("presets").and_then(|p| p.get("default")).is_some());
        assert!(res_missing.get("summary").and_then(|s| s.get("default")).is_some());

        let res_none: Json = load_from(None, None).unwrap();
        assert_eq!(res_none.get("found"), Some(&Json::Bool(false)));
        assert_eq!(res_none.get("weights_path"), Some(&Json::Str(String::new())));
    }

    #[test]
    fn load_rejects_corrupt_or_invalid_existing_file_with_422() {
        let dir: TempDir = TempDir::new("corrupt");
        let p: PB = dir.path().join(WEIGHTS_FILE);
        for bad in [
            "{bad json",
            "[]",
            r#"{"version": 2, "settings": {}}"#,
            r#"{"no_heart_drops": {"maybe": {"difficulty": 3}}}"#,
            r#"{"no_heart_drops": {"true": {"heat": 3}}}"#,
            r#"{"no_heart_drops": {"true": {"difficulty": 1.5}}}"#,
            r#"{"enemy_health": []}"#,
            r#"{"enemy_health": [{"at": 100}, {"at": 100, "difficulty": 5}]}"#,
            r#"{"enemy_health": {"each": {"difficulty": 5}}}"#,
            r#"{"enemy_groups": {}}"#,
            r#"{"enemy_groups": {"each": {"difficulty": 5}, "unticked": {"difficulty": 5}}}"#,
        ] {
            fs::write(&p, bad).unwrap();
            assert_eq!(load_from(Some(dir.path()), None).unwrap_err().status, 422, "{bad}");
        }
    }

    #[test]
    fn save_rejects_bad_scores_with_400_and_writes_nothing() {
        let dir: TempDir = TempDir::new("validate");
        let per_item = |d: Json| Json::obj().with("category", "gating".into()).with("options", Json::obj()).with("per_item", d);
        let half: Json = Json::obj().with("entropy", Json::Num(1.5)).with("heat", Json::Int(3));
        let word: Json = Json::obj().with("entropy", "nope".into()).with("heat", Json::Int(0));
        for bad in [
            one("open_forest", Json::obj().with("category", "bogus".into()).with("options", Json::obj())),
            one("enemy_health", knots(&[(100, 0, 0), (100, 0, 5)])),
            one("enemy_health", knots(&[])),
            one("no_heart_drops", Json::obj().with("category", "heat".into()).with("options", Json::obj().with("true", half))),
            one("starting_items", per_item(word)),
            one("no_such_setting", toggle(0, 3)),
            one("no_heart_drops", knots(&[(0, 0, 5)])),
            one("enemy_health", toggle(0, 5)),
            one(
                "no_heart_drops",
                Json::obj()
                    .with("category", "heat".into())
                    .with("options", Json::obj().with("maybe", delta_json(Delta { entropy: 0, heat: 2 }))),
            ),
        ] {
            let err: Fail = save_from(Some(dir.path()), None, &bad, default_write_rename).unwrap_err();
            assert_eq!(err.status, 400, "{}: {}", bad.pretty(), err.msg);
        }
        assert!(!dir.path().join(WEIGHTS_FILE).exists());
    }

    #[test]
    fn save_writes_the_randomizers_format_and_keeps_unknown_rows() {
        let dir: TempDir = TempDir::new("preserve");
        let p: PB = dir.path().join(WEIGHTS_FILE);
        fs::write(&p, "{\n  \"heat_mode\": {\"hud\": {\"difficulty\": 1}},\n  \"shuffle_cows\": {\"true\": {\"randomness\": 1}}\n}\n").unwrap();

        let pots: Json = Json::obj().with("category", "pool".into()).with(
            "options",
            Json::obj()
                .with("all", delta_json(Delta { entropy: 9, heat: 1 }))
                .with("dungeons", delta_json(Delta { entropy: 4, heat: 0 }))
                .with("off", delta_json(Delta::default())),
        );
        let groups: Json = Json::obj()
            .with("category", "heat".into())
            .with("options", Json::obj())
            .with("per_item", delta_json(Delta { entropy: -1, heat: 0 }))
            .with("unticked", Json::Bool(true));
        let body: Json = Json::obj().with("version", Json::Int(1)).with(
            "settings",
            Json::obj()
                .with("shuffle_pots", pots)
                .with("enemy_groups", groups)
                .with("no_heart_drops", toggle(0, 0))
                .with("enemy_health", knots(&[(500, 0, 9), (25, 0, -10), (100, 0, 0)])),
        );
        let res: Json = save_from(Some(dir.path()), None, &body, default_write_rename).unwrap();
        assert_eq!(res.get("settings_count"), Some(&Json::Int(4)));
        assert_eq!(res.get("summary").and_then(|s| s.get("unknown_ids")), Some(&Json::strs(["heat_mode"])));
        let pool: Option<&Json> =
            res.get("weights").and_then(|w| w.get("settings")).and_then(|s| s.get("shuffle_pots")).and_then(|e| e.get("category"));
        assert_eq!(pool, Some(&Json::from("pool")));

        let want: &str = concat!(
            "{\n",
            "  \"enemy_groups\": {\"unticked\": {\"randomness\": -1}},\n",
            "  \"enemy_health\": [{\"at\": 25, \"difficulty\": -10}, {\"at\": 100}, {\"at\": 500, \"difficulty\": 9}],\n",
            "  \"heat_mode\": {\"hud\": {\"difficulty\": 1}},\n",
            "  \"shuffle_pots\": {\"dungeons\": {\"randomness\": 4}, \"all\": {\"randomness\": 9, \"difficulty\": 1}}\n",
            "}\n"
        );
        assert_eq!(fs::read_to_string(&p).unwrap(), want);
        assert!(!p.with_extension("json.tmp").exists());

        let loaded: Json = load_from(Some(dir.path()), None).unwrap();
        assert_eq!(loaded.get("found"), Some(&Json::Bool(true)));
        assert_eq!(loaded.get("error"), Some(&Json::Null));
        assert_eq!(loaded.get("settings_count"), Some(&Json::Int(4)));
        let back: &Json = loaded.get("weights").and_then(|w| w.get("settings")).and_then(|s| s.get("enemy_groups")).unwrap();
        assert_eq!(back.get("unticked"), Some(&Json::Bool(true)));
    }

    #[test]
    fn save_with_cleans_up_tmp_file_on_rename_failure() {
        let dir: TempDir = TempDir::new("tmp-cleanup");
        let p: PB = dir.path().join(WEIGHTS_FILE);
        let tmp_p: PB = p.with_extension("json.tmp");
        let orig: &str = "{\n}\n";
        fs::write(&p, orig).unwrap();

        let err: Fail = save_from(Some(dir.path()), None, &one("no_heart_drops", toggle(0, 3)), |tmp, _dst, text| {
            assert_eq!(tmp, tmp_p);
            fs::write(tmp, text.as_bytes()).unwrap();
            assert!(tmp.exists());
            Err(Fail::new(500, "injected rename failure"))
        })
        .unwrap_err();
        assert_eq!(err.status, 500);
        assert!(!tmp_p.exists());
        assert_eq!(fs::read_to_string(&p).unwrap(), orig);
    }

    #[test]
    fn a_weights_save_waits_for_the_data_lock() {
        let dir: TempDir = TempDir::new("lock");
        let d: PB = dir.path().to_path_buf();
        let body: Json = Json::obj().with("version", Json::Int(1)).with("settings", Json::obj());
        crate::data_lock::waits(move || save_from(Some(&d), None, &body, default_write_rename)).unwrap();
        assert!(dir.path().join(WEIGHTS_FILE).is_file());
    }
}
