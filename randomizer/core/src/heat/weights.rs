use std::collections::BTreeMap as BM;
use std::sync::OnceLock as Once;

use crate::entropy::{Category, CategoryScore, Factor};
use crate::error::{Error as E, Res};
use crate::heat::score::ScoreLine;
use crate::json::Json as J;
use crate::settings::ui_data::{self as ud, UiData, UiOption, UiSetting};
use crate::settings::{schema, Kind, Setting, Settings, Value};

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
pub enum WeightCategory {
    Pool,
    Keys,
    Topology,
    Gating,
    GoalsInfo,
    Heat,
    None,
}

impl WeightCategory {
    fn parse(s: &str) -> Res<WeightCategory> {
        match s {
            "pool" => Ok(WeightCategory::Pool),
            "keys" => Ok(WeightCategory::Keys),
            "topology" => Ok(WeightCategory::Topology),
            "gating" => Ok(WeightCategory::Gating),
            "goals_info" => Ok(WeightCategory::GoalsInfo),
            "heat" => Ok(WeightCategory::Heat),
            "none" => Ok(WeightCategory::None),
            other => Err(bad(&format!("unknown category {other}"))),
        }
    }

    pub fn to_entropy_category(self) -> Option<Category> {
        match self {
            WeightCategory::Pool => Some(Category::Pool),
            WeightCategory::Keys => Some(Category::Keys),
            WeightCategory::Topology => Some(Category::Topology),
            WeightCategory::Gating => Some(Category::Gating),
            WeightCategory::GoalsInfo => Some(Category::GoalsInfo),
            WeightCategory::Heat | WeightCategory::None => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub category: WeightCategory,
    pub options: BM<String, Delta>,
    pub knots: Vec<Knot>,
    pub per_item: Option<Delta>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeightsTable {
    pub version: i64,
    pub settings: BM<String, Entry>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeatEval {
    pub raw: i32,
    pub total: u32,
    pub lines: Vec<ScoreLine>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntropyEval {
    pub raw: i32,
    pub total: u32,
    pub categories: [CategoryScore; 5],
    pub factors: Vec<Factor>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadgeMeta {
    pub entropy_min: i32,
    pub entropy_max: i32,
    pub heat_min: i32,
    pub heat_max: i32,
    pub is_slider: bool,
    pub is_toggle: bool,
    pub is_list: bool,
    pub active_entropy: i32,
    pub active_heat: i32,
}

impl BadgeMeta {
    pub fn to_json(self) -> J {
        J::obj()
            .with("entropy_min", J::Int(self.entropy_min as i64))
            .with("entropy_max", J::Int(self.entropy_max as i64))
            .with("heat_min", J::Int(self.heat_min as i64))
            .with("heat_max", J::Int(self.heat_max as i64))
            .with("is_slider", J::Bool(self.is_slider))
            .with("is_toggle", J::Bool(self.is_toggle))
            .with("is_list", J::Bool(self.is_list))
            .with("active_entropy", J::Int(self.active_entropy as i64))
            .with("active_heat", J::Int(self.active_heat as i64))
    }
}

fn bad(m: &str) -> E {
    E::Msg(format!("ui_settings weights: {m}"))
}

fn small(n: i64, key: &str, ctx: &str) -> Res<i32> {
    i32::try_from(n).map_err(|_| bad(&format!("{ctx}: {key} out of range")))
}

fn delta_of(entropy: i64, heat: i64, ctx: &str) -> Res<Delta> {
    Ok(Delta { entropy: small(entropy, "entropy", ctx)?, heat: small(heat, "heat", ctx)? })
}

fn entry_of(u: &UiSetting) -> Res<Entry> {
    let id: &str = u.id.as_str();
    let category: WeightCategory = WeightCategory::parse(&u.category)?;
    let mut options: BM<String, Delta> = BM::new();
    for o in &u.options {
        let opt: &UiOption = o;
        if opt.entropy == 0 && opt.heat == 0 {
            continue;
        }
        let d: Delta = delta_of(opt.entropy, opt.heat, &format!("{id}.{}", opt.id))?;
        options.insert(opt.id.clone(), d);
    }
    let mut knots: Vec<Knot> = Vec::new();
    if let Some(ks) = &u.knots {
        for k in ks {
            let d: Delta = delta_of(k.entropy, k.heat, id)?;
            knots.push(Knot { value: k.value, entropy: d.entropy, heat: d.heat });
        }
        knots.sort_by_key(|k: &Knot| k.value);
    }
    let per_item: Option<Delta> = match u.per_item {
        Some(p) => Some(delta_of(p.entropy, p.heat, id)?),
        None => None,
    };
    Ok(Entry { category, options, knots, per_item })
}

pub fn weights_from(ui: &UiData) -> Res<WeightsTable> {
    if ui.settings.is_empty() {
        return Err(bad("no settings"));
    }
    let mut settings: BM<String, Entry> = BM::new();
    for u in &ui.settings {
        settings.insert(u.id.clone(), entry_of(u)?);
    }
    Ok(WeightsTable { version: ui.version, settings })
}

pub fn weights() -> Res<&'static WeightsTable> {
    static W: Once<Result<WeightsTable, String>> = Once::new();
    match W.get_or_init(|| weights_from(ud::ui_data()).map_err(|e| e.to_string())) {
        Ok(w) => Ok(w),
        Err(e) => Err(E::Msg(e.clone())),
    }
}

fn lerp(x: i64, x0: i64, y0: i32, x1: i64, y1: i32) -> i32 {
    if x0 == x1 {
        return y0;
    }
    let num: i64 = (x - x0) * (y1 - y0) as i64;
    let den: i64 = x1 - x0;
    let half: i64 = den / 2;
    let step: i64 = if num >= 0 { (num + half) / den } else { (num - half) / den };
    y0 + step as i32
}

fn eval_knots(knots: &[Knot], val: i64) -> Delta {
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

fn eval_entry(e: &Entry, v: &Value) -> Delta {
    match v {
        Value::Bool(b) => {
            let k: &str = if *b { "true" } else { "false" };
            e.options.get(k).copied().unwrap_or_default()
        }
        Value::Str(s) => e.options.get(s.as_str()).copied().unwrap_or_default(),
        Value::Int(n) => eval_knots(&e.knots, *n),
        Value::Set(xs) => match e.per_item {
            Some(d) => {
                let n: i32 = xs.len() as i32;
                Delta { entropy: d.entropy * n, heat: d.heat * n }
            }
            None => Delta::default(),
        },
    }
}

pub fn eval_heat(s: &Settings) -> Res<HeatEval> {
    let w: &WeightsTable = weights()?;
    let mut norm: Settings = s.clone();
    norm.normalize();
    let mut raw: i32 = 0;
    let mut lines: Vec<ScoreLine> = Vec::new();
    for st in &schema().settings {
        let st_ref: &'static Setting = st;
        if !norm.is_enabled(&st_ref.id) {
            continue;
        }
        let Some(entry) = w.settings.get(&st_ref.id) else {
            continue;
        };
        let Some(val) = norm.get(&st_ref.id) else {
            continue;
        };
        let d: Delta = eval_entry(entry, val);
        if d.heat != 0 {
            raw += d.heat;
            lines.push(ScoreLine {
                id: st_ref.id.as_str(),
                label: st_ref.label.as_str(),
                points: d.heat,
            });
        }
    }
    let total: u32 = raw.clamp(0, 100) as u32;
    Ok(HeatEval { raw, total, lines })
}

pub fn eval_entropy(s: &Settings) -> EntropyEval {
    let Ok(w) = weights() else {
        let cats: [CategoryScore; 5] = Category::ALL.map(|cat: Category| CategoryScore {
            category: cat,
            id: cat.id(),
            label: cat.label(),
            points: 0,
        });
        return EntropyEval { raw: 0, total: 0, categories: cats, factors: Vec::new() };
    };
    let mut norm: Settings = s.clone();
    norm.normalize();
    let mut totals: [i32; 5] = [0; 5];
    let mut raw: i32 = 0;
    let mut factors: Vec<Factor> = Vec::new();
    for st in &schema().settings {
        let st_ref: &'static Setting = st;
        if !norm.is_enabled(&st_ref.id) {
            continue;
        }
        let Some(entry) = w.settings.get(&st_ref.id) else {
            continue;
        };
        let Some(val) = norm.get(&st_ref.id) else {
            continue;
        };
        let d: Delta = eval_entry(entry, val);
        if d.entropy != 0 {
            let cat: Category = entry.category.to_entropy_category().unwrap_or(Category::Pool);
            totals[cat.index()] += d.entropy;
            raw += d.entropy;
            factors.push(Factor {
                id: st_ref.id.as_str(),
                label: st_ref.label.as_str(),
                category: cat,
                points: d.entropy,
                tenths: d.entropy * 10,
            });
        }
    }
    let cats: [CategoryScore; 5] = Category::ALL.map(|cat: Category| CategoryScore {
        category: cat,
        id: cat.id(),
        label: cat.label(),
        points: totals[cat.index()],
    });
    let total: u32 = raw.clamp(0, 100) as u32;
    EntropyEval { raw, total, categories: cats, factors }
}

pub fn badge_meta(setting_id: &str) -> Option<BadgeMeta> {
    let w: &WeightsTable = weights().ok()?;
    let entry: &Entry = w.settings.get(setting_id)?;
    let st: &Setting = schema().get(setting_id)?;
    let is_slider: bool = st.kind == Kind::Number;
    let is_toggle: bool = st.kind == Kind::Toggle;
    let is_list: bool = matches!(st.kind, Kind::Multi | Kind::List) || entry.per_item.is_some();
    let mut e_min: i32 = 0;
    let mut e_max: i32 = 0;
    let mut h_min: i32 = 0;
    let mut h_max: i32 = 0;
    if is_slider {
        for k in &entry.knots {
            e_min = e_min.min(k.entropy);
            e_max = e_max.max(k.entropy);
            h_min = h_min.min(k.heat);
            h_max = h_max.max(k.heat);
        }
    } else if !entry.options.is_empty() {
        for d in entry.options.values() {
            e_min = e_min.min(d.entropy);
            e_max = e_max.max(d.entropy);
            h_min = h_min.min(d.heat);
            h_max = h_max.max(d.heat);
        }
    } else if let Some(d) = entry.per_item {
        e_min = d.entropy;
        e_max = d.entropy;
        h_min = d.heat;
        h_max = d.heat;
    }
    if e_min == 0 && e_max == 0 && h_min == 0 && h_max == 0 {
        return None;
    }
    let (active_entropy, active_heat): (i32, i32) = if is_toggle {
        let side: &str = match st.default {
            Value::Bool(true) => "false",
            _ => "true",
        };
        let d: Delta = entry.options.get(side).copied().unwrap_or_default();
        (d.entropy, d.heat)
    } else {
        (0, 0)
    };
    Some(BadgeMeta {
        entropy_min: e_min,
        entropy_max: e_max,
        heat_min: h_min,
        heat_max: h_max,
        is_slider,
        is_toggle,
        is_list,
        active_entropy,
        active_heat,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet as BS;

    use super::*;

    fn max_heat_settings() -> Settings {
        let mut s: Settings = Settings::default();
        let pairs: [(&str, Value); 32] = [
            ("enemy_health", Value::Int(500)),
            ("enemy_damage", Value::Int(500)),
            ("enemy_speed", Value::Int(200)),
            ("more_enemies", Value::Int(1000)),
            ("damage_taken", Value::s("one_hit")),
            ("enemy_randomizer", Value::s("very_hard")),
            ("enemy_sizes", Value::s("wild")),
            ("enemy_sizes_health", Value::Bool(true)),
            ("shorter_timers", Value::s("half")),
            ("shuffle_ice_traps", Value::Bool(true)),
            ("ice_trap_count", Value::Int(10)),
            ("no_heart_drops", Value::Bool(true)),
            ("no_gossip_fairies", Value::Bool(true)),
            ("no_ammo_drops", Value::Bool(true)),
            ("lose_heart_on_death", Value::Bool(true)),
            ("no_bottles_in_combat", Value::Bool(true)),
            ("enemy_regen", Value::Bool(true)),
            ("boss_minibosses", Value::Bool(true)),
            ("boss_minions", Value::Bool(true)),
            ("no_dupe_items", Value::Bool(true)),
            ("enemies_respawn_sooner", Value::Bool(true)),
            ("no_z_targeting", Value::Bool(true)),
            ("fairy_helps_enemies", Value::Bool(true)),
            ("enemy_backup", Value::Bool(true)),
            ("enemy_gates", Value::Bool(true)),
            ("cucco_revenge", Value::Bool(true)),
            ("unbreakable_bowling_grass", Value::Bool(true)),
            ("fireball_storms", Value::Bool(true)),
            ("volvagia_roams", Value::Bool(true)),
            ("mega_like_likes", Value::Bool(true)),
            ("random_fuses", Value::Bool(true)),
            ("harder_talon_cuccos", Value::Bool(true)),
        ];
        for (k, v) in pairs {
            s.set(k, v).unwrap();
        }
        s.finish().unwrap()
    }

    fn max_entropy_settings() -> Settings {
        let mut s: Settings = Settings::default();
        let pairs: [(&str, Value); 43] = [
            ("navi_return", Value::s("everywhere")),
            ("open_forest", Value::s("open")),
            ("random_start_location", Value::Bool(true)),
            ("logic_rules", Value::s("no_logic")),
            ("shuffle_entrances", Value::s("dungeons")),
            ("boss_shuffle", Value::s("full")),
            ("grotto_shuffle", Value::Bool(true)),
            ("starting_age", Value::s("random")),
            ("shuffle_pots", Value::s("all")),
            ("shuffle_skulltulas", Value::s("all")),
            ("shuffle_rocks", Value::s("all")),
            ("shuffle_shops", Value::s("deals_8")),
            ("shopsanity_prices", Value::s("giant")),
            ("shuffle_freestanding_items", Value::s("all")),
            ("shuffle_grass", Value::s("all")),
            ("shuffle_silver_rupees", Value::Bool(true)),
            ("shuffle_crates", Value::s("all")),
            ("triforce_hunt", Value::Bool(true)),
            ("triforce_count_per_world", Value::Int(100)),
            ("triforce_hunt_ganon", Value::Bool(true)),
            ("shuffle_master_sword", Value::Bool(true)),
            ("shuffle_child_wallet", Value::Bool(true)),
            ("adult_trade_shuffle", Value::Bool(true)),
            ("shuffle_treasure_reward", Value::s("keys")),
            ("shuffle_beehives", Value::Bool(true)),
            ("shuffle_cows", Value::Bool(true)),
            ("shuffle_scrubs_b", Value::Bool(true)),
            ("shuffle_100_gs_reward", Value::Bool(true)),
            ("bombchu_bag", Value::s("one")),
            ("shuffle_smallkeys", Value::s("keysanity")),
            ("shuffle_bosskeys", Value::s("keysanity")),
            ("shuffle_ganon_bosskey", Value::s("lacs_dungeons")),
            ("shuffle_mapcompass", Value::s("keysanity")),
            ("shuffle_dungeon_rewards", Value::s("anywhere")),
            ("shuffle_boss_souls", Value::s("dungeons")),
            ("shuffle_ganon_soul", Value::Bool(true)),
            ("shuffle_songs", Value::s("anywhere")),
            ("fairy_prices", Value::s("wallet")),
            ("skull_repeat_shops", Value::s("giant")),
            ("bombchus_in_logic", Value::Bool(true)),
            ("blue_fire_arrows", Value::Bool(true)),
            ("sunlight_arrows", Value::Bool(true)),
            ("night_skulls_suns_song", Value::Bool(true)),
        ];
        for (k, v) in pairs {
            s.set(k, v).unwrap();
        }
        s.set("bridge", Value::s("dungeons")).unwrap();
        s.finish().unwrap()
    }

    #[test]
    fn json_covers_every_schema_setting_without_unknown_ids() {
        let w: &WeightsTable = weights().unwrap();
        assert_eq!(w.version, 1);
        let sch_ids: BS<&str> = schema().settings.iter().map(|s: &Setting| s.id.as_str()).collect();
        let json_ids: BS<&str> = w.settings.keys().map(String::as_str).collect();
        let missing: Vec<&&str> = sch_ids.difference(&json_ids).collect();
        let extra: Vec<&&str> = json_ids.difference(&sch_ids).collect();
        assert!(missing.is_empty(), "missing settings in json: {missing:?}");
        assert!(extra.is_empty(), "unknown settings in json: {extra:?}");
    }

    #[test]
    fn default_scores_zero_and_max_valid_scores_exact_hundred() {
        let def: Settings = Settings::default();
        let dh: HeatEval = eval_heat(&def).unwrap();
        let de: EntropyEval = eval_entropy(&def);
        assert_eq!(dh.raw, 0);
        assert_eq!(dh.total, 0);
        assert!(dh.lines.is_empty());
        assert_eq!(de.raw, 0);
        assert_eq!(de.total, 0);
        assert!(de.factors.is_empty());

        let mh: HeatEval = eval_heat(&max_heat_settings()).unwrap();
        assert_eq!(mh.raw, 100);
        assert_eq!(mh.total, 100);

        let me: EntropyEval = eval_entropy(&max_entropy_settings());
        assert_eq!(me.raw, 100);
        assert_eq!(me.total, 100);
    }

    #[test]
    fn negative_deltas_offset_positive_and_clamp_to_zero_through_hundred() {
        let mut h_easy: Settings = Settings::default();
        h_easy.set("enemy_health", Value::Int(25)).unwrap();
        let he: HeatEval = eval_heat(&h_easy).unwrap();
        assert_eq!(he.raw, -10);
        assert_eq!(he.total, 0);
        assert_eq!(he.lines.len(), 1);
        assert_eq!(he.lines[0].points, -10);

        let mut h_mix: Settings = h_easy.clone();
        h_mix.set("damage_taken", Value::s("one_hit")).unwrap();
        let hm: HeatEval = eval_heat(&h_mix).unwrap();
        assert_eq!(hm.raw, 4);
        assert_eq!(hm.total, 4);

        let mut e_easy: Settings = Settings::default();
        e_easy.set("open_forest", Value::s("open")).unwrap();
        let ee: EntropyEval = eval_entropy(&e_easy);
        assert_eq!(ee.raw, -2);
        assert_eq!(ee.total, 0);
        assert_eq!(ee.factors.len(), 1);
        assert_eq!(ee.factors[0].points, -2);

        let mut e_mix: Settings = e_easy.clone();
        e_mix.set("shuffle_pots", Value::s("all")).unwrap();
        let em: EntropyEval = eval_entropy(&e_mix);
        assert_eq!(em.raw, 7);
        assert_eq!(em.total, 7);
    }

    #[test]
    fn badge_meta_reports_ranges_for_sliders_toggles_and_omits_zeros() {
        let hp: BadgeMeta = badge_meta("enemy_health").unwrap();
        assert!(hp.is_slider);
        assert!(!hp.is_toggle);
        assert_eq!(hp.heat_min, -10);
        assert_eq!(hp.heat_max, 9);
        assert_eq!(hp.entropy_min, 0);
        assert_eq!(hp.entropy_max, 0);

        let nh: BadgeMeta = badge_meta("no_heart_drops").unwrap();
        assert!(!nh.is_slider);
        assert!(nh.is_toggle);
        assert!(!nh.is_list);
        assert_eq!(nh.active_heat, 3);
        assert_eq!(nh.active_entropy, 0);

        let dot: BadgeMeta = badge_meta("door_of_time_song").unwrap();
        assert!(dot.is_toggle);
        assert!(!dot.is_list);
        assert_eq!(dot.active_entropy, -1);
        assert_eq!(dot.active_heat, 0);

        let si: BadgeMeta = badge_meta("starting_items").unwrap();
        assert!(!si.is_slider);
        assert!(!si.is_toggle);
        assert!(si.is_list);
        assert_eq!(si.entropy_min, -1);
        assert_eq!(si.entropy_max, -1);

        assert!(badge_meta("heat_mode").is_none());
    }

    #[test]
    fn weights_come_from_ui_settings_and_skip_zero_options() {
        let ui: &UiData = ud::ui_data();
        let w: &WeightsTable = weights().unwrap();
        assert_eq!(w.version, ui.version);
        let nh: &Entry = w.settings.get("no_heart_drops").unwrap();
        assert_eq!(nh.category, WeightCategory::Heat);
        assert_eq!(nh.options.get("true"), Some(&Delta { entropy: 0, heat: 3 }));
        assert!(!nh.options.contains_key("false"));
        let si: &Entry = w.settings.get("starting_items").unwrap();
        assert!(si.options.is_empty());
        assert_eq!(si.per_item, Some(Delta { entropy: -1, heat: 0 }));
        let hp: &Entry = w.settings.get("enemy_health").unwrap();
        let vals: Vec<i64> = hp.knots.iter().map(|k: &Knot| k.value).collect();
        assert_eq!(vals, vec![25, 100, 500]);
        assert!(weights_from(&UiData::default()).is_err());
        let mut odd: UiData = ui.clone();
        if let Some(u) = odd.settings.first_mut() {
            u.category = "nope".to_string();
        }
        assert!(weights_from(&odd).unwrap_err().to_string().contains("unknown category nope"));
    }

    #[test]
    fn every_option_key_in_json_matches_schema_setting() {
        let w: &WeightsTable = weights().unwrap();
        for (id, entry) in &w.settings {
            let st: &Setting = schema().get(id).unwrap();
            match st.kind {
                Kind::Toggle => {
                    for k in entry.options.keys() {
                        assert!(k == "true" || k == "false", "{id}: invalid toggle key {k}");
                    }
                }
                Kind::Choice | Kind::Multi => {
                    let valid: BS<&str> = st.choices.iter().map(|c| c.id.as_str()).collect();
                    for k in entry.options.keys() {
                        assert!(valid.contains(k.as_str()), "{id}: unknown choice key {k}");
                    }
                }
                Kind::Number | Kind::List => {
                    assert!(entry.options.is_empty(), "{id}: unexpected options on {:?}", st.kind);
                }
            }
        }
    }
}
