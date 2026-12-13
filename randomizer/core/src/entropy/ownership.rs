#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Owner {
    Entropy,
    Heat,
    Zero,
}

const ENTROPY_IDS: [&str; 126] = [
    "adult_trade_shuffle",
    "blue_fire_arrows",
    "bombchu_bag",
    "bombchu_bowling",
    "bombchus_in_logic",
    "boss_shuffle",
    "bridge",
    "bridge_medallions",
    "bridge_rewards",
    "bridge_triforce",
    "chests_match_contents",
    "disabled_locations",
    "door_of_time_condition",
    "door_of_time_escape",
    "door_of_time_song",
    "fairy_price_fixed",
    "fairy_prices",
    "fairy_wallet_adult",
    "fairy_wallet_affordable",
    "fairy_wallet_child",
    "fairy_wallet_giant",
    "fairy_wallet_none",
    "free_scarecrow",
    "full_wallets",
    "gerudo_bridge_open",
    "gerudo_fortress",
    "gossip_hints",
    "grotto_shuffle",
    "jabu_open",
    "key_rings",
    "key_rings_count",
    "key_rings_dungeons",
    "lacs_medallions",
    "lacs_rewards",
    "lacs_triforce",
    "logic_rules",
    "merchant_price_fixed",
    "merchant_prices",
    "merchant_wallet_adult",
    "merchant_wallet_affordable",
    "merchant_wallet_child",
    "merchant_wallet_giant",
    "merchant_wallet_none",
    "misc_hints",
    "night_skulls_suns_song",
    "no_logic_lockout_guard",
    "nocturne_trigger",
    "open_forest",
    "open_kakariko",
    "plant_beans",
    "prelude_trigger",
    "prize_reveal",
    "prize_text",
    "progression_places",
    "random_start_location",
    "remove_dungeon_blockages",
    "scrub_hint_text",
    "scrub_price_fixed",
    "scrub_prices",
    "scrub_wallet_adult",
    "scrub_wallet_affordable",
    "scrub_wallet_child",
    "scrub_wallet_giant",
    "scrub_wallet_none",
    "shop_wallet_adult",
    "shop_wallet_affordable",
    "shop_wallet_child",
    "shop_wallet_giant",
    "shop_wallet_none",
    "shopsanity_prices",
    "shuffle_100_gs_reward",
    "shuffle_beehives",
    "shuffle_boss_hearts",
    "shuffle_boss_souls",
    "shuffle_bosskeys",
    "shuffle_chests",
    "shuffle_child_wallet",
    "shuffle_cows",
    "shuffle_crates",
    "shuffle_dungeon_rewards",
    "shuffle_entrances",
    "shuffle_freestanding_items",
    "shuffle_frog_bug_heart",
    "shuffle_frog_songs",
    "shuffle_ganon_bosskey",
    "shuffle_ganon_soul",
    "shuffle_gerudo_card",
    "shuffle_grass",
    "shuffle_kokiri_sword",
    "shuffle_mapcompass",
    "shuffle_master_sword",
    "shuffle_merchants",
    "shuffle_ocarinas",
    "shuffle_potion_shop",
    "shuffle_pots",
    "shuffle_rewards",
    "shuffle_rewards_extra",
    "shuffle_rocks",
    "shuffle_scrubs_a",
    "shuffle_scrubs_b",
    "shuffle_shops",
    "shuffle_silver_rupees",
    "shuffle_skulltulas",
    "shuffle_smallkeys",
    "shuffle_songs",
    "shuffle_treasure_reward",
    "shuffle_weird_egg",
    "skip_child_zelda",
    "skip_ganon_trials",
    "skull_repeat_shops",
    "skull_repeat_tokens",
    "skulls_by_day",
    "sleeping_waterfall",
    "song_of_time_age_swap",
    "start_reward",
    "starting_age",
    "starting_items",
    "starting_songs",
    "sunlight_arrows",
    "trials",
    "trials_random",
    "triforce_count_per_world",
    "triforce_goal_per_world",
    "triforce_hunt",
    "triforce_hunt_ganon",
    "zora_fountain",
];

const HEAT_IDS: [&str; 32] = [
    "boss_minibosses",
    "boss_minions",
    "cucco_revenge",
    "damage_taken",
    "enemies_respawn_sooner",
    "enemy_backup",
    "enemy_damage",
    "enemy_gates",
    "enemy_health",
    "enemy_randomizer",
    "enemy_regen",
    "enemy_sizes",
    "enemy_sizes_health",
    "enemy_speed",
    "fairy_helps_enemies",
    "fireball_storms",
    "harder_talon_cuccos",
    "ice_trap_count",
    "lose_heart_on_death",
    "mega_like_likes",
    "more_enemies",
    "no_ammo_drops",
    "no_bottles_in_combat",
    "no_dupe_items",
    "no_gossip_fairies",
    "no_heart_drops",
    "no_z_targeting",
    "random_fuses",
    "shorter_timers",
    "shuffle_ice_traps",
    "unbreakable_bowling_grass",
    "volvagia_roams",
];

const ZERO_IDS: [&str; 44] = [
    "anju_one_cucco",
    "big_poe_one",
    "bombchu_drops",
    "bridge_hearts",
    "bridge_stones",
    "bridge_tokens",
    "bunny_hood",
    "debug_location_names",
    "deku_bridge_safe",
    "disable_low_health_warnings",
    "early_beds",
    "enemy_groups",
    "enemy_souls_mode",
    "enemy_spawn_combo",
    "faster_blocks",
    "faster_chests",
    "ganon_bosskey_hearts",
    "ganon_bosskey_medallions",
    "ganon_bosskey_rewards",
    "ganon_bosskey_stones",
    "ganon_bosskey_tokens",
    "heart_pool",
    "heat_mode",
    "minibosses_anywhere",
    "navi_return",
    "one_hit_bosses",
    "open_door_of_time",
    "sanity_logic_fix",
    "shuffle_cows_other",
    "shuffle_enemy_souls",
    "shuffle_hideoutkeys",
    "shuffle_scrubs",
    "skip_area_intros",
    "skip_cutscenes",
    "skip_epona_race",
    "skip_first_pickup_text",
    "skip_intro",
    "skip_mask_quest",
    "skip_tower_escape",
    "song_harp_colors",
    "starting_enemy_souls",
    "starting_hearts",
    "time_always_passes",
    "winter_hyrule",
];

const OWNERSHIP_TOTAL: usize = ENTROPY_IDS.len() + HEAT_IDS.len() + ZERO_IDS.len();

const TABLE: [(&str, Owner); OWNERSHIP_TOTAL] = build_table();

const fn build_table() -> [(&'static str, Owner); OWNERSHIP_TOTAL] {
    let mut out: [(&'static str, Owner); OWNERSHIP_TOTAL] = [("", Owner::Zero); OWNERSHIP_TOTAL];
    let mut pos: usize = 0;
    let mut i: usize = 0;
    while i < ENTROPY_IDS.len() {
        out[pos] = (ENTROPY_IDS[i], Owner::Entropy);
        pos += 1;
        i += 1;
    }
    i = 0;
    while i < HEAT_IDS.len() {
        out[pos] = (HEAT_IDS[i], Owner::Heat);
        pos += 1;
        i += 1;
    }
    i = 0;
    while i < ZERO_IDS.len() {
        out[pos] = (ZERO_IDS[i], Owner::Zero);
        pos += 1;
        i += 1;
    }
    out
}

pub fn owner(setting_id: &str) -> Option<Owner> {
    if ENTROPY_IDS.contains(&setting_id) {
        return Some(Owner::Entropy);
    }
    if HEAT_IDS.contains(&setting_id) {
        return Some(Owner::Heat);
    }
    if ZERO_IDS.contains(&setting_id) {
        return Some(Owner::Zero);
    }
    None
}

pub fn ownership_table() -> &'static [(&'static str, Owner)] {
    &TABLE
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap as BM;
    use std::collections::BTreeSet as BS;

    use crate::settings::{schema, Setting};

    use super::*;

    #[test]
    fn ownership_covers_every_schema_setting_without_gaps_or_overlap() {
        let sch_ids: BS<&str> = schema().settings.iter().map(|s: &Setting| s.id.as_str()).collect();
        let mut seen: BM<&str, Owner> = BM::new();
        for (id, own) in ownership_table() {
            let prev: Option<Owner> = seen.insert(*id, *own);
            assert!(prev.is_none(), "duplicate id in ownership_table: {id}");
        }
        let table_ids: BS<&str> = seen.keys().copied().collect();
        let missing: Vec<&&str> = sch_ids.difference(&table_ids).collect();
        let extra: Vec<&&str> = table_ids.difference(&sch_ids).collect();
        assert!(missing.is_empty(), "unclassified schema settings: {missing:?}");
        assert!(extra.is_empty(), "unknown ids in ownership_table: {extra:?}");
        assert_eq!(sch_ids.len(), 202);
        assert_eq!(ENTROPY_IDS.len(), 126);
        assert_eq!(HEAT_IDS.len(), 32);
        assert_eq!(ZERO_IDS.len(), 44);
    }
}
