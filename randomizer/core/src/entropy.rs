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
    pub points: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Factor {
    pub id: &'static str,
    pub label: &'static str,
    pub category: Category,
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

    pub fn category(&self, cat: Category) -> u32 {
        self.categories[cat.index()].points
    }

    pub fn summary_rows(&self) -> [(&'static str, &'static str, i32); 5] {
        [
            (self.categories[0].id, self.categories[0].label, self.categories[0].points as i32),
            (self.categories[1].id, self.categories[1].label, self.categories[1].points as i32),
            (self.categories[2].id, self.categories[2].label, self.categories[2].points as i32),
            (self.categories[3].id, self.categories[3].label, self.categories[3].points as i32),
            (self.categories[4].id, self.categories[4].label, self.categories[4].points as i32),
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
        let mut active: Vec<&Factor> = self.factors.iter().filter(|f: &&Factor| f.tenths != 0).collect();
        active.sort_by(|a: &&Factor, b: &&Factor| b.tenths.abs().cmp(&a.tenths.abs()));
        let fac: Vec<Json> = active
            .into_iter()
            .map(|f: &Factor| {
                Json::obj()
                    .with("id", f.id.into())
                    .with("label", f.label.into())
                    .with("category", f.category.id().into())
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
                    .with("tenths", Json::Int(f.tenths as i64))
            })
            .collect();
        self.summary_json().with("factors", Json::Arr(fac))
    }
}

pub fn tier_for(total: u32) -> &'static str {
    match total {
        0 => "Vanilla",
        1..=39 => "Mild",
        40..=69 => "Standard",
        70..=99 => "Spicy",
        100..=159 => "Chaos",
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

    fn vanilla_settings() -> Settings {
        let mut s: Settings = Settings::default();
        s.set("shuffle_chests", Value::s("off")).unwrap();
        s.set("shuffle_rewards", Value::s("off")).unwrap();
        s.set("shuffle_boss_hearts", Value::Bool(false)).unwrap();
        s.set("shuffle_smallkeys", Value::s("vanilla")).unwrap();
        s.set("shuffle_bosskeys", Value::s("vanilla")).unwrap();
        s.set("shuffle_ganon_bosskey", Value::s("vanilla")).unwrap();
        s.set("shuffle_mapcompass", Value::s("vanilla")).unwrap();
        s
    }

    fn max_chaos_settings() -> Settings {
        let mut s: Settings = Settings::default();
        let pairs: [(&str, Value); 51] = [
            ("shuffle_chests", Value::s("all")),
            ("shuffle_pots", Value::s("all")),
            ("shuffle_crates", Value::s("all")),
            ("shuffle_rocks", Value::s("all")),
            ("shuffle_grass", Value::s("all")),
            ("shuffle_beehives", Value::Bool(true)),
            ("shuffle_freestanding_items", Value::s("all")),
            ("shuffle_skulltulas", Value::s("all")),
            ("shuffle_scrubs_a", Value::Bool(true)),
            ("shuffle_scrubs_b", Value::Bool(true)),
            ("shuffle_shops", Value::s("deals_8")),
            ("shopsanity_prices", Value::s("giant")),
            ("shuffle_merchants", Value::s("all")),
            ("shuffle_cows", Value::Bool(true)),
            ("shuffle_frog_songs", Value::Bool(true)),
            ("shuffle_frog_bug_heart", Value::Bool(true)),
            ("shuffle_potion_shop", Value::Bool(true)),
            ("adult_trade_shuffle", Value::Bool(true)),
            ("shuffle_treasure_reward", Value::s("keys")),
            ("shuffle_silver_rupees", Value::Bool(true)),
            ("shuffle_boss_souls", Value::s("dungeons")),
            ("shuffle_ganon_soul", Value::Bool(true)),
            ("shuffle_master_sword", Value::Bool(true)),
            ("shuffle_child_wallet", Value::Bool(true)),
            ("shuffle_ocarinas", Value::Bool(true)),
            ("shuffle_kokiri_sword", Value::Bool(true)),
            ("shuffle_songs", Value::s("anywhere")),
            ("shuffle_dungeon_rewards", Value::s("anywhere")),
            ("shuffle_100_gs_reward", Value::Bool(true)),
            ("skull_repeat_tokens", Value::Int(100)),
            ("skull_repeat_shops", Value::s("giant")),
            ("shuffle_smallkeys", Value::s("keysanity")),
            ("shuffle_bosskeys", Value::s("keysanity")),
            ("shuffle_ganon_bosskey", Value::s("keysanity")),
            ("shuffle_mapcompass", Value::s("keysanity")),
            ("boss_shuffle", Value::s("full")),
            ("grotto_shuffle", Value::Bool(true)),
            ("shuffle_entrances", Value::s("dungeons")),
            ("starting_age", Value::s("random")),
            ("random_start_location", Value::Bool(true)),
            ("open_forest", Value::s("open")),
            ("bombchu_bag", Value::s("one")),
            ("bombchus_in_logic", Value::Bool(true)),
            ("blue_fire_arrows", Value::Bool(true)),
            ("sunlight_arrows", Value::Bool(true)),
            ("night_skulls_suns_song", Value::Bool(true)),
            ("triforce_hunt", Value::Bool(true)),
            ("triforce_count_per_world", Value::Int(100)),
            ("triforce_goal_per_world", Value::Int(100)),
            ("triforce_hunt_ganon", Value::Bool(true)),
            ("bridge", Value::s("medallions")),
        ];
        for (k, v) in pairs {
            s.set(k, v).unwrap();
        }
        s.set("bridge_medallions", Value::Int(6)).unwrap();
        s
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

    fn seed_for_setting(id: &str) -> Settings {
        let mut s: Settings = Settings::default();
        if id == "skip_child_zelda" || id == "random_start_location" {
            s.set("open_forest", Value::s("open")).unwrap();
        }
        if id == "open_forest" {
            s.set("starting_age", Value::s("child")).unwrap();
        }
        if matches!(id, "no_logic_lockout_guard") {
            s.set("logic_rules", Value::s("no_logic")).unwrap();
        }
        if matches!(id, "trials" | "trials_random") {
            s.set("skip_ganon_trials", Value::Bool(false)).unwrap();
        }
        if matches!(
            id,
            "triforce_count_per_world" | "triforce_goal_per_world" | "triforce_hunt_ganon"
        ) {
            s.set("triforce_hunt", Value::Bool(true)).unwrap();
            s.set("triforce_count_per_world", Value::Int(50)).unwrap();
            s.set("triforce_goal_per_world", Value::Int(20)).unwrap();
        }
        if id == "bridge_medallions" {
            s.set("bridge", Value::s("medallions")).unwrap();
        }
        if id == "bridge_rewards" {
            s.set("bridge", Value::s("dungeons")).unwrap();
        }
        if id == "bridge_triforce" {
            s.set("bridge", Value::s("triforce")).unwrap();
        }
        if id == "lacs_rewards" {
            s.set("shuffle_ganon_bosskey", Value::s("lacs_dungeons")).unwrap();
        }
        if id == "lacs_medallions" {
            s.set("shuffle_ganon_bosskey", Value::s("lacs_medallions")).unwrap();
        }
        if id == "lacs_triforce" {
            s.set("shuffle_ganon_bosskey", Value::s("lacs_triforce")).unwrap();
        }
        if id == "door_of_time_escape" {
            s.set("door_of_time_condition", Value::s("open")).unwrap();
        }
        if id == "door_of_time_song" {
            s.set("door_of_time_condition", Value::s("stones")).unwrap();
        }
        if id == "prize_reveal" {
            s.set("prize_text", Value::Bool(true)).unwrap();
        }
        if id == "scrub_hint_text" {
            s.set("shuffle_scrubs_a", Value::Bool(true)).unwrap();
        }
        if id == "skull_repeat_tokens" {
            s.set("shuffle_100_gs_reward", Value::Bool(true)).unwrap();
        }
        if matches!(id, "key_rings" | "key_rings_count" | "key_rings_dungeons") {
            s.set("shuffle_smallkeys", Value::s("keysanity")).unwrap();
            if id == "key_rings_count" {
                s.set("key_rings", Value::s("count")).unwrap();
            }
            if id == "key_rings_dungeons" {
                s.set("key_rings", Value::s("selection")).unwrap();
            }
        }
        if id == "shopsanity_prices" || id.starts_with("shop_wallet_") {
            s.set("shuffle_shops", Value::s("deals_4")).unwrap();
            if id.starts_with("shop_wallet_") {
                s.set("shopsanity_prices", Value::s("wallet")).unwrap();
            }
        }
        if id == "scrub_prices" || id == "scrub_price_fixed" || id.starts_with("scrub_wallet_") {
            s.set("shuffle_scrubs_a", Value::Bool(true)).unwrap();
            if id == "scrub_price_fixed" {
                s.set("scrub_prices", Value::s("fixed")).unwrap();
            }
            if id.starts_with("scrub_wallet_") {
                s.set("scrub_prices", Value::s("wallet")).unwrap();
            }
        }
        if id == "merchant_prices" || id == "merchant_price_fixed" || id.starts_with("merchant_wallet_") {
            s.set("shuffle_merchants", Value::s("no_beans")).unwrap();
            if id == "merchant_price_fixed" {
                s.set("merchant_prices", Value::s("fixed")).unwrap();
            }
            if id.starts_with("merchant_wallet_") {
                s.set("merchant_prices", Value::s("wallet")).unwrap();
            }
        }
        if id == "fairy_price_fixed" || id.starts_with("fairy_wallet_") {
            if id == "fairy_price_fixed" {
                s.set("fairy_prices", Value::s("fixed")).unwrap();
            }
            if id.starts_with("fairy_wallet_") {
                s.set("fairy_prices", Value::s("wallet")).unwrap();
            }
        }
        s
    }

    #[test]
    fn preset_ladder_and_category_sum_invariant_hold() {
        let vanilla: EntropyScore = score(&vanilla_settings());
        let open_world: EntropyScore = score(&preset_settings("open_world"));
        let easy: EntropyScore = score(&preset_settings("easy"));
        let default: EntropyScore = score(&preset_settings("default"));
        let no_logic: EntropyScore = score(&preset_settings("no_logic"));
        let races: EntropyScore = score(&preset_settings("races"));
        let keysanity: EntropyScore = score(&preset_settings("keysanity"));
        let full_shuffle: EntropyScore = score(&preset_settings("full_shuffle"));
        let max_chaos: EntropyScore = score(&max_chaos_settings());

        let expected: [(&str, &EntropyScore, u32, [u32; 5]); 9] = [
            ("vanilla", &vanilla, 0, [0, 0, 0, 0, 0]),
            ("open_world", &open_world, 32, [19, 4, 0, 4, 5]),
            ("easy", &easy, 35, [19, 2, 0, 8, 6]),
            ("default", &default, 49, [20, 5, 0, 15, 9]),
            ("no_logic", &no_logic, 53, [19, 4, 23, 2, 5]),
            ("races", &races, 55, [27, 17, 0, 7, 4]),
            ("keysanity", &keysanity, 64, [20, 20, 0, 15, 9]),
            ("full_shuffle", &full_shuffle, 102, [61, 16, 0, 15, 10]),
            ("max_chaos", &max_chaos, 238, [129, 53, 30, 13, 13]),
        ];
        for (name, es, want_total, want_cats) in expected {
            let sum: u32 = es.categories.iter().map(|c: &CategoryScore| c.points).sum();
            assert_eq!(es.total, sum, "{name}");
            assert_eq!(es.total, want_total, "{name}");
            let got_cats: [u32; 5] = es.categories.map(|c: CategoryScore| c.points);
            assert_eq!(got_cats, want_cats, "{name}");
        }

        assert_eq!(vanilla.tier, "Vanilla");
        assert_eq!(default.tier, "Standard");
        assert!(vanilla.total < open_world.total);
        assert!(open_world.total <= easy.total);
        assert!(easy.total < default.total);
        assert!(default.total < no_logic.total);
        assert!(no_logic.total <= races.total);
        assert!(races.total < keysanity.total);
        assert!(keysanity.total < full_shuffle.total);
        assert!(full_shuffle.total < max_chaos.total);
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
    fn every_entropy_setting_changes_score_or_tenths_when_active() {
        for st in &schema().settings {
            if owner(&st.id) != Some(Owner::Entropy) {
                continue;
            }
            let base: Settings = seed_for_setting(&st.id);
            let cur: Value = base.get(&st.id).unwrap().clone();
            let alt: Value = if st.id == "progression_places" {
                Value::Set(vec!["pots".to_string(), "chests".to_string()])
            } else if st.id == "starting_items" {
                Value::Set(vec!["longshot".to_string()])
            } else if st.id == "starting_songs" {
                Value::Set(vec!["zeldas_lullaby".to_string()])
            } else if st.id == "key_rings_dungeons" {
                Value::Set(vec!["forest_temple".to_string()])
            } else if st.id == "disabled_locations" {
                Value::Set(vec!["KF Midos Top Left Chest".to_string()])
            } else if st.id == "shuffle_pots" {
                Value::s("all")
            } else if st.id == "key_rings" {
                Value::s("count")
            } else {
                alt_value(st, &cur).unwrap_or_else(|| panic!("no alt value for {}", st.id))
            };
            let mut next: Settings = base.clone();
            if st.id == "shuffle_pots" {
                let mut prog: Vec<String> = next.items("progression_places").unwrap().to_vec();
                if !prog.contains(&"pots".to_string()) {
                    prog.push("pots".to_string());
                    next.set("progression_places", Value::Set(prog)).unwrap();
                }
            }
            next.set(&st.id, alt).unwrap();
            let before: EntropyScore = score(&base);
            let after: EntropyScore = score(&next);
            let changed: bool = before.total != after.total || before.factors != after.factors || before.unsupported != after.unsupported;
            assert!(changed, "entropy setting {} had zero effect when changed", st.id);
        }
    }

    #[test]
    fn settings_string_round_trip_and_dedup_invariants_hold() {
        let s: Settings = preset_settings("races");
        let encoded: String = s.encode().unwrap();
        let a: EntropyScore = score(&s);
        let b: EntropyScore = score_string(&encoded).unwrap();
        assert_eq!(a, b);

        let mut single: Settings = Settings::default();
        single.set("starting_items", Value::Set(vec!["longshot".to_string()])).unwrap();
        let mut both: Settings = Settings::default();
        both.set(
            "starting_items",
            Value::Set(vec!["hookshot".to_string(), "longshot".to_string()]),
        )
        .unwrap();
        assert_eq!(score(&single), score(&both));

        let mut adult: Settings = Settings::default();
        adult.set("starting_age", Value::s("adult")).unwrap();
        let mut adult_closed_forest: Settings = adult.clone();
        adult_closed_forest.set("open_forest", Value::s("closed")).unwrap();
        assert_eq!(score(&adult), score(&adult_closed_forest));

        let mut cows_other: Settings = Settings::default();
        cows_other.set("shuffle_cows_other", Value::Bool(true)).unwrap();
        assert_eq!(score(&cows_other), score(&Settings::default()));

        let mut pots_on: Settings = Settings::default();
        pots_on.set("shuffle_pots", Value::s("all")).unwrap();
        let mut pots_off: Settings = pots_on.clone();
        let prog_without_pots: Vec<String> = pots_off
            .items("progression_places")
            .unwrap()
            .iter()
            .filter(|x: &&String| x.as_str() != "pots")
            .cloned()
            .collect();
        pots_off.set("progression_places", Value::Set(prog_without_pots)).unwrap();
        assert!(score(&pots_on).category(Category::Pool) > score(&pots_off).category(Category::Pool));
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
    fn ignored_settings_on_vanilla_or_inactive_parents_score_zero() {
        let van: Settings = vanilla_settings();
        let ignored_on_vanilla: [(&str, Value); 25] = [
            ("shuffle_ocarinas", Value::Bool(true)),
            ("shuffle_kokiri_sword", Value::Bool(true)),
            ("shuffle_master_sword", Value::Bool(true)),
            ("shuffle_child_wallet", Value::Bool(true)),
            ("shuffle_treasure_reward", Value::s("reward")),
            ("bombchu_bag", Value::s("one")),
            ("bombchus_in_logic", Value::Bool(true)),
            ("blue_fire_arrows", Value::Bool(true)),
            ("sunlight_arrows", Value::Bool(true)),
            ("night_skulls_suns_song", Value::Bool(true)),
            ("skull_repeat_shops", Value::s("giant")),
            ("shuffle_weird_egg", Value::Bool(true)),
            ("shuffle_gerudo_card", Value::Bool(true)),
            ("shuffle_cows", Value::Bool(true)),
            ("shuffle_cows_other", Value::Bool(true)),
            ("shuffle_frog_songs", Value::Bool(true)),
            ("shuffle_frog_bug_heart", Value::Bool(true)),
            ("shuffle_potion_shop", Value::Bool(true)),
            ("adult_trade_shuffle", Value::Bool(true)),
            ("shuffle_scrubs_a", Value::Bool(true)),
            ("shuffle_scrubs_b", Value::Bool(true)),
            ("shuffle_100_gs_reward", Value::Bool(true)),
            ("shuffle_merchants", Value::s("all")),
            ("shuffle_freestanding_items", Value::s("pieces")),
            ("shuffle_rocks", Value::s("dungeons")),
        ];
        for (k, v) in ignored_on_vanilla {
            let mut s: Settings = van.clone();
            s.set(k, v).unwrap();
            let es: EntropyScore = score(&s);
            assert_eq!(es.total, 0, "ignored setting {k} lifted vanilla score above 0");
        }

        let mut dun: Settings = van.clone();
        dun.set("shuffle_chests", Value::s("dungeons")).unwrap();
        let dun_base: EntropyScore = score(&dun);
        for (k, v) in [
            ("shuffle_kokiri_sword", Value::Bool(true)),
            ("shuffle_treasure_reward", Value::s("reward")),
        ] {
            let mut s: Settings = dun.clone();
            s.set(k, v).unwrap();
            assert_eq!(score(&s), dun_base, "{k} changed dungeon-only chest score");
        }

        let mut shop_only: Settings = van.clone();
        shop_only.set("shuffle_shops", Value::s("random")).unwrap();
        shop_only.set("shopsanity_prices", Value::s("giant")).unwrap();
        let mut shop_repeat: Settings = shop_only.clone();
        shop_repeat.set("skull_repeat_shops", Value::s("giant")).unwrap();
        assert!(score(&shop_repeat).category(Category::Keys) > score(&shop_only).category(Category::Keys));

        let mut ent_only: Settings = van.clone();
        ent_only.set("shuffle_entrances", Value::s("dungeons")).unwrap();
        let mut ent_arrows: Settings = ent_only.clone();
        ent_arrows.set("blue_fire_arrows", Value::Bool(true)).unwrap();
        assert!(score(&ent_arrows).category(Category::Keys) > score(&ent_only).category(Category::Keys));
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
    fn summary_json_includes_nonzero_factors_sorted_by_abs_tenths() {
        let mut s: Settings = Settings::default();
        s.set("shuffle_pots", Value::s("all")).unwrap();
        s.set("open_forest", Value::s("open")).unwrap();
        let es: EntropyScore = score(&s);
        let j: Json = es.summary_json();
        let fac: &[Json] = j.get("factors").and_then(Json::as_arr).unwrap();
        assert!(!fac.is_empty());
        let mut prev: i64 = i64::MAX;
        for f in fac {
            let t: i64 = f.get("tenths").and_then(Json::as_i64).unwrap();
            assert_ne!(t, 0);
            assert!(t.abs() <= prev);
            prev = t.abs();
            assert!(f.get("id").and_then(Json::as_str).is_some());
            assert!(f.get("label").and_then(Json::as_str).is_some());
            assert!(f.get("category").and_then(Json::as_str).is_some());
        }
    }
}
