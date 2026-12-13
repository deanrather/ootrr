use crate::error::Res;
use crate::json::Json;
use crate::settings::{Loaded, Settings};

pub mod calc;
pub mod ownership;

pub use ownership::{owner, ownership_table, Owner};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    Pool,
    Keys,
    Topology,
    Gating,
    GoalsInfo,
}

impl Category {
    pub const ALL: [Category; 5] = [
        Category::Pool,
        Category::Keys,
        Category::Topology,
        Category::Gating,
        Category::GoalsInfo,
    ];

    pub fn index(self) -> usize {
        match self {
            Category::Pool => 0,
            Category::Keys => 1,
            Category::Topology => 2,
            Category::Gating => 3,
            Category::GoalsInfo => 4,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Category::Pool => "pool",
            Category::Keys => "keys",
            Category::Topology => "topology",
            Category::Gating => "gating",
            Category::GoalsInfo => "goals_info",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Category::Pool => "Pool & Checks",
            Category::Keys => "Keys & Routing",
            Category::Topology => "Topology & Logic",
            Category::Gating => "Gating & Loadout",
            Category::GoalsInfo => "Goals & Scouting",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CategoryScore {
    pub category: Category,
    pub id: &'static str,
    pub label: &'static str,
    pub points: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Factor {
    pub id: &'static str,
    pub label: &'static str,
    pub category: Category,
    pub points: i32,
    pub tenths: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntropyScore {
    pub total: u32,
    pub tier: &'static str,
    pub categories: [CategoryScore; 5],
    pub factors: Vec<Factor>,
    pub unsupported: Vec<String>,
}

impl EntropyScore {
    pub const TAG: &'static str = "ENTROPY";

    pub fn category(&self, cat: Category) -> i32 {
        self.categories[cat.index()].points
    }

    pub fn summary_rows(&self) -> [(&'static str, &'static str, i32); 5] {
        [
            (self.categories[0].id, self.categories[0].label, self.categories[0].points),
            (self.categories[1].id, self.categories[1].label, self.categories[1].points),
            (self.categories[2].id, self.categories[2].label, self.categories[2].points),
            (self.categories[3].id, self.categories[3].label, self.categories[3].points),
            (self.categories[4].id, self.categories[4].label, self.categories[4].points),
        ]
    }

    pub fn summary_json(&self) -> Json {
        let cats: Vec<Json> = self
            .categories
            .iter()
            .map(|c: &CategoryScore| {
                Json::obj()
                    .with("id", c.id.into())
                    .with("label", c.label.into())
                    .with("points", Json::Int(c.points as i64))
            })
            .collect();
        let mut active: Vec<&Factor> = self.factors.iter().filter(|f: &&Factor| f.points != 0).collect();
        active.sort_by(|a: &&Factor, b: &&Factor| b.points.abs().cmp(&a.points.abs()));
        let fac: Vec<Json> = active
            .into_iter()
            .map(|f: &Factor| {
                Json::obj()
                    .with("id", f.id.into())
                    .with("label", f.label.into())
                    .with("category", f.category.id().into())
                    .with("points", Json::Int(f.points as i64))
                    .with("tenths", Json::Int(f.tenths as i64))
            })
            .collect();
        let unsup: Vec<Json> = self.unsupported.iter().map(|u: &String| Json::Str(u.clone())).collect();
        Json::obj()
            .with("total", Json::Int(self.total as i64))
            .with("tier", self.tier.into())
            .with("categories", Json::Arr(cats))
            .with("factors", Json::Arr(fac))
            .with("unsupported", Json::Arr(unsup))
    }

    pub fn to_json(&self) -> Json {
        let fac: Vec<Json> = self
            .factors
            .iter()
            .map(|f: &Factor| {
                Json::obj()
                    .with("id", f.id.into())
                    .with("label", f.label.into())
                    .with("category", f.category.id().into())
                    .with("points", Json::Int(f.points as i64))
                    .with("tenths", Json::Int(f.tenths as i64))
            })
            .collect();
        self.summary_json().with("factors", Json::Arr(fac))
    }
}

pub fn tier_for(total: u32) -> &'static str {
    match total {
        0 => "Default",
        1..=15 => "Mild",
        16..=35 => "Standard",
        36..=55 => "Spicy",
        56..=79 => "Chaos",
        _ => "Maximum",
    }
}

pub fn score(s: &Settings) -> EntropyScore {
    calc::compute(s)
}

pub fn score_string(settings_string: &str) -> Res<EntropyScore> {
    let loaded: Loaded = Settings::decode(settings_string)?;
    Ok(calc::compute(&loaded.settings))
}

#[cfg(test)]
mod tests {
    use crate::settings::presets::{builtin, Preset};
    use crate::settings::{schema, Kind, Setting, Settings, Value};

    use super::*;

    fn preset_settings(id: &str) -> Settings {
        let all: Vec<Preset> = builtin().unwrap();
        let p: &Preset = all.iter().find(|p: &&Preset| p.id == id).unwrap();
        p.apply(&Settings::default()).unwrap()
    }

    fn max_chaos_settings() -> Settings {
        let mut s: Settings = Settings::default();
        let pairs: [(&str, Value); 44] = [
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
            ("bridge", Value::s("dungeons")),
        ];
        for (k, v) in pairs {
            s.set(k, v).unwrap();
        }
        s.finish().unwrap()
    }

    fn alt_value(st: &Setting, base: &Value) -> Option<Value> {
        match (&st.kind, base) {
            (Kind::Toggle, Value::Bool(b)) => Some(Value::Bool(!b)),
            (Kind::Choice, Value::Str(cur)) => {
                let mut pick: Option<&str> = None;
                for c in st.choices.iter().rev() {
                    if c.id != *cur && !c.hidden {
                        pick = Some(c.id.as_str());
                        break;
                    }
                }
                pick.map(Value::s)
            }
            (Kind::Number, Value::Int(cur)) => {
                let target: i64 = if *cur < st.max { st.max } else { st.min };
                if target != *cur { Some(Value::Int(target)) } else { None }
            }
            (Kind::Multi, Value::Set(cur)) => {
                if cur.is_empty() {
                    st.choices.first().map(|c| Value::Set(vec![c.id.clone()]))
                } else {
                    Some(Value::Set(Vec::new()))
                }
            }
            _ => None,
        }
    }

    #[test]
    fn preset_ladder_and_category_sum_invariant_hold() {
        let default: EntropyScore = score(&preset_settings("default"));
        let keysanity: EntropyScore = score(&preset_settings("keysanity"));
        let full_shuffle: EntropyScore = score(&preset_settings("full_shuffle"));
        let max_chaos: EntropyScore = score(&max_chaos_settings());

        assert_eq!(default.total, 0);
        assert_eq!(default.tier, "Default");
        assert!(default.factors.is_empty());

        for (name, es) in [
            ("default", &default),
            ("keysanity", &keysanity),
            ("full_shuffle", &full_shuffle),
            ("max_chaos", &max_chaos),
        ] {
            let sum: i32 = es.categories.iter().map(|c: &CategoryScore| c.points).sum();
            assert_eq!(es.total, sum.clamp(0, 100) as u32, "{name}");
        }

        assert_eq!(max_chaos.total, 100);
        assert_eq!(max_chaos.tier, "Maximum");
        assert!(default.total < keysanity.total);
        assert!(keysanity.total < full_shuffle.total);
        assert!(full_shuffle.total < max_chaos.total);

        assert_eq!(tier_for(0), "Default");
        assert_eq!(tier_for(1), "Mild");
        assert_eq!(tier_for(15), "Mild");
        assert_eq!(tier_for(16), "Standard");
        assert_eq!(tier_for(35), "Standard");
        assert_eq!(tier_for(36), "Spicy");
        assert_eq!(tier_for(55), "Spicy");
        assert_eq!(tier_for(56), "Chaos");
        assert_eq!(tier_for(79), "Chaos");
        assert_eq!(tier_for(80), "Maximum");
        assert_eq!(tier_for(100), "Maximum");
    }

    #[test]
    fn heat_settings_never_alter_entropy_score() {
        let base: EntropyScore = score(&Settings::default());
        for st in &schema().settings {
            if owner(&st.id) != Some(Owner::Heat) {
                continue;
            }
            let cur: Value = Settings::default().get(&st.id).unwrap().clone();
            if let Some(alt) = alt_value(st, &cur) {
                let mut s: Settings = Settings::default();
                s.set(&st.id, alt).unwrap();
                let next: EntropyScore = score(&s);
                assert_eq!(next, base, "heat setting {} changed entropy", st.id);
            }
        }
    }

    #[test]
    fn settings_string_round_trip_and_disabled_subsettings_hold() {
        let s: Settings = preset_settings("races");
        let encoded: String = s.encode().unwrap();
        let a: EntropyScore = score(&s);
        let b: EntropyScore = score_string(&encoded).unwrap();
        assert_eq!(a, b);

        let mut adult: Settings = Settings::default();
        adult.set("starting_age", Value::s("adult")).unwrap();
        let mut adult_closed_forest: Settings = adult.clone();
        adult_closed_forest.set("open_forest", Value::s("closed")).unwrap();
        assert_eq!(score(&adult), score(&adult_closed_forest));

        let mut cows_other: Settings = Settings::default();
        cows_other.set("shuffle_cows_other", Value::Bool(true)).unwrap();
        assert_eq!(score(&cows_other), score(&Settings::default()));

        let mut inactive_lacs: Settings = Settings::default();
        inactive_lacs.set("lacs_rewards", Value::Int(1)).unwrap();
        assert_eq!(score(&inactive_lacs), score(&Settings::default()));
    }

    #[test]
    fn non_unsupported_zero_settings_never_alter_entropy_totals_or_factors() {
        let def: Settings = Settings::default();
        let base: EntropyScore = score(&def);
        for st in &schema().settings {
            if owner(&st.id) != Some(Owner::Zero) {
                continue;
            }
            if matches!(
                st.id.as_str(),
                "shuffle_scrubs"
                    | "shuffle_hideoutkeys"
                    | "bridge_stones"
                    | "bridge_tokens"
                    | "bridge_hearts"
                    | "ganon_bosskey_stones"
                    | "ganon_bosskey_medallions"
                    | "ganon_bosskey_rewards"
                    | "ganon_bosskey_tokens"
                    | "ganon_bosskey_hearts"
            ) {
                continue;
            }
            let cur: Value = def.get(&st.id).unwrap().clone();
            if let Some(alt) = alt_value(st, &cur) {
                let mut s: Settings = def.clone();
                s.set(&st.id, alt).unwrap();
                let next: EntropyScore = score(&s);
                assert_eq!(next, base, "zero setting {} changed entropy", st.id);
            }
        }
    }

    #[test]
    fn unsupported_options_are_surfaced_explicitly() {
        let mut s: Settings = Settings::default();
        s.set("shuffle_scrubs", Value::s("regular")).unwrap();
        s.set("shuffle_hideoutkeys", Value::s("keysanity")).unwrap();
        s.set("zora_fountain", Value::s("adult")).unwrap();
        s.set("bridge", Value::s("stones")).unwrap();
        let es: EntropyScore = score(&s);
        assert!(es.unsupported.contains(&"shuffle_scrubs".to_string()));
        assert!(es.unsupported.contains(&"shuffle_hideoutkeys".to_string()));
        assert!(es.unsupported.contains(&"zora_fountain".to_string()));
        assert!(es.unsupported.contains(&"bridge".to_string()));
        let mut zf: Settings = Settings::default();
        zf.set("zora_fountain", Value::s("adult")).unwrap();
        let mut zf_open: Settings = Settings::default();
        zf_open.set("zora_fountain", Value::s("open")).unwrap();
        assert_eq!(score(&zf).category(Category::Gating), score(&zf_open).category(Category::Gating));
    }

    #[test]
    fn summary_json_includes_nonzero_factors_sorted_by_abs_points() {
        let mut s: Settings = Settings::default();
        s.set("shuffle_pots", Value::s("all")).unwrap();
        s.set("open_forest", Value::s("open")).unwrap();
        let es: EntropyScore = score(&s);
        let j: Json = es.summary_json();
        let fac: &[Json] = j.get("factors").and_then(Json::as_arr).unwrap();
        assert!(!fac.is_empty());
        let mut prev: i64 = i64::MAX;
        for f in fac {
            let p: i64 = f.get("points").and_then(Json::as_i64).unwrap();
            let t: i64 = f.get("tenths").and_then(Json::as_i64).unwrap();
            assert_ne!(p, 0);
            assert_eq!(t, p * 10);
            assert!(p.abs() <= prev);
            prev = p.abs();
            assert!(f.get("id").and_then(Json::as_str).is_some());
            assert!(f.get("label").and_then(Json::as_str).is_some());
            assert!(f.get("category").and_then(Json::as_str).is_some());
        }
    }
}
