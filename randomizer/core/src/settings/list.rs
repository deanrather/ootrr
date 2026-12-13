use super::model::{Cond, Group, Schema, Setting, Tag, Value};

pub const SCHEMA_VERSION: u32 = 1;

pub const RETIRED: [(u16, &str); 16] = [
    (crate::difficulty::ENCOUNTERS_NUM, crate::difficulty::ENCOUNTERS),
    (crate::difficulty::ZORA_AMBUSH_NUM, crate::difficulty::ZORA_AMBUSH),
    (crate::difficulty::BEAN_PITCH_NUM, crate::difficulty::BEAN_PITCH),
    crate::open_world::trade_shuffle::OLD,
    crate::slice::skulls::OLD,
    (crate::qol::owl::NUM, crate::qol::owl::SETTING),
    (55, "shuffle_remake_chests"),
    (63, "shop_deal_gear"),
    (92, "shuffle_remake_pots"),
    (106, crate::short_get::SETTING),
    crate::shops::plan::OLD[0],
    crate::shops::plan::OLD[1],
    crate::shops::plan::OLD[2],
    crate::shops::plan::OLD[3],
    crate::enemy_rando::swap_mix::OLD,
    crate::skull_repeat::OLD,
];

pub fn retired_num(num: u16) -> Option<&'static str> {
    RETIRED.iter().find(|r| r.0 == num).map(|r| r.1)
}

pub fn retired_id(id: &str) -> bool {
    RETIRED.iter().any(|r| r.1 == id)
}

fn group(id: &str, label: &str, tip: &str) -> Group {
    Group { id: id.to_string(), label: label.to_string(), tip: tip.to_string() }
}

fn where_checks(s: Setting) -> Setting {
    s.keys(&["off", "overworld", "dungeons", "all"])
}

fn key_places(s: Setting) -> Setting {
    s.keys(&["remove", "vanilla", "dungeon", "regional", "overworld", "any_dungeon", "keysanity"])
}

fn reward_goal(s: Setting) -> Setting {
    s.keys(&["stones", "medallions", "dungeons", "tokens", "hearts"])
}

fn bridge() -> Vec<Setting> {
    let b: Setting = reward_goal(Setting::choice(24, "bridge", "goal", "", "vanilla").tag(Tag::Core).keys(&["open", "vanilla"])).keys(&["random", crate::triforce::BRIDGE_VALUE]);
    vec![
        b,
        Setting::number(crate::triforce::BRIDGE_NUM, crate::triforce::BRIDGE_COUNT, "goal", "", 20, 1, crate::triforce::MAX_SETTING).when("bridge", crate::triforce::BRIDGE_VALUE),
        Setting::number(25, "bridge_stones", "goal", "", 3, 0, 3).when("bridge", "stones"),
        Setting::number(26, "bridge_medallions", "goal", "", 6, 0, 6).when("bridge", "medallions"),
        Setting::number(27, "bridge_rewards", "goal", "", 9, 0, 9).when("bridge", "dungeons"),
        Setting::number(28, "bridge_tokens", "goal", "", 100, 0, 100).when("bridge", "tokens"),
        Setting::number(29, "bridge_hearts", "goal", "", 20, 4, 20).when("bridge", "hearts"),
    ]
}

fn ganon_key() -> Vec<Setting> {
    let k: Setting = reward_goal(key_places(
        Setting::choice(18, "shuffle_ganon_bosskey", "keys", "", "dungeon").tag(Tag::Core).keys(&[crate::lacs_key::VALUE, crate::medal_gate::LACS_MEDALLIONS_VALUE]),
    ))
    .key(crate::triforce::LACS_VALUE);
    vec![
        k,
        Setting::number(crate::triforce::LACS_NUM, crate::triforce::LACS_COUNT, "keys", "", 20, 1, crate::triforce::MAX_SETTING).when("shuffle_ganon_bosskey", crate::triforce::LACS_VALUE),
        Setting::number(19, "ganon_bosskey_stones", "keys", "", 3, 0, 3).when("shuffle_ganon_bosskey", "stones"),
        Setting::number(20, "ganon_bosskey_medallions", "keys", "", 6, 0, 6).when("shuffle_ganon_bosskey", "medallions"),
        Setting::number(21, "ganon_bosskey_rewards", "keys", "", 9, 0, 9).when("shuffle_ganon_bosskey", "dungeons"),
        Setting::number(22, "ganon_bosskey_tokens", "keys", "", 100, 0, 100).when("shuffle_ganon_bosskey", "tokens"),
        Setting::number(23, "ganon_bosskey_hearts", "keys", "", 20, 4, 20).when("shuffle_ganon_bosskey", "hearts"),
    ]
}

fn starting_items() -> Setting {
    Setting::multi(36, "starting_items", "starting", "").keys(&[
        "ocarina",
        "slingshot",
        "boomerang",
        "bow",
        "bomb_bag",
        "bombchus",
        "hookshot",
        "longshot",
        "megaton_hammer",
        "lens_of_truth",
        "magic_meter",
        "dins_fire",
        "farores_wind",
        "nayrus_love",
        "fire_arrows",
        "ice_arrows",
        "light_arrows",
        "iron_boots",
        "hover_boots",
        "goron_tunic",
        "zora_tunic",
        "mirror_shield",
        "bottle",
        "magic_beans",
        "zeldas_letter",
        "stone_of_agony",
        "gerudo_card",
        "goron_bracelet",
        "silver_scale",
        "adult_wallet",
        "kokiri_sword",
        "deku_shield",
        "big_bullet_bag",
        "biggest_bullet_bag",
        "big_quiver",
        "biggest_quiver",
        "big_bomb_bag",
        "biggest_bomb_bag",
        "deku_sticks",
        "big_stick_bag",
        "biggest_stick_bag",
        "deku_nuts",
        "big_nut_bag",
        "biggest_nut_bag",
        "silver_gauntlets",
        "golden_gauntlets",
        "golden_scale",
        "giant_wallet",
        "double_magic",
        "ocarina_of_time",
        "two_bottles",
        "three_bottles",
        "four_bottles",
        "hylian_shield",
        "bunny_hood",
    ])
}

fn starting_songs() -> Setting {
    Setting::multi(37, "starting_songs", "starting", "").keys(&[
        "zeldas_lullaby",
        "eponas_song",
        "sarias_song",
        "suns_song",
        "song_of_time",
        "song_of_storms",
        "minuet_of_forest",
        "bolero_of_fire",
        "serenade_of_water",
        "requiem_of_spirit",
        "nocturne_of_shadow",
        "prelude_of_light",
    ])
}

fn difficulty() -> Vec<Setting> {
    use crate::difficulty as d;
    vec![
        Setting::number(d::HEALTH_NUM, d::HEALTH, "difficulty", "", d::NORMAL, d::HEALTH_RANGE.0, d::HEALTH_RANGE.1).multiplier(d::STAT_STEP, d::NORMAL).min_label("Insta-kill"),
        Setting::number(d::DAMAGE_NUM, d::DAMAGE, "difficulty", "", d::NORMAL, d::STAT_RANGE.0, d::STAT_RANGE.1).multiplier(d::STAT_STEP, d::NORMAL),
        Setting::choice(d::HURT_NUM, d::HURT, "difficulty", "", "normal").keys(&["normal", "double", "quadruple", "one_hit", "god"]),
        Setting::number(d::SPEED_NUM, d::SPEED, "difficulty", "", d::NORMAL, d::SPEED_RANGE.0, d::SPEED_RANGE.1).multiplier(d::SPEED_STEP, d::NORMAL),
        Setting::toggle(d::REGEN_NUM, d::REGEN, "difficulty", "", false),
        Setting::toggle(d::BACKUP_NUM, d::BACKUP, "difficulty", "", false),
        Setting::toggle(d::NO_HEARTS_NUM, d::NO_HEARTS, "difficulty", "", false),
        Setting::toggle(d::NO_FAIRIES_NUM, d::NO_FAIRIES, "difficulty", "", false),
        Setting::toggle(d::NO_AMMO_NUM, d::NO_AMMO, "difficulty", "", false),
        Setting::toggle(d::LOSE_HEART_NUM, d::LOSE_HEART, "difficulty", "", false),
        Setting::toggle(d::NO_BOTTLES_NUM, d::NO_BOTTLES, "difficulty", "", false),
        Setting::toggle(d::NO_TARGET_NUM, d::NO_TARGET, "difficulty", "", false),
        Setting::toggle(d::NO_DUPES_NUM, d::NO_DUPES, "difficulty", "", false),
        Setting::number(d::MORE_NUM, d::MORE, "difficulty", "", d::NORMAL, d::MORE_RANGE.0, d::MORE_RANGE.1).multiplier(d::MORE_STEP, d::NORMAL),
        Setting::toggle(d::RESPAWN_NUM, d::RESPAWN, "difficulty", "", false),
        Setting::toggle(d::MINIBOSSES_NUM, d::MINIBOSSES, "difficulty", "", false),
        Setting::toggle(d::MINIONS_NUM, d::MINIONS, "difficulty", "", false),
        Setting::toggle(d::GATES_NUM, d::GATES, "difficulty", "", false),
        Setting::toggle(d::CUCCO_NUM, d::CUCCO, "difficulty", "", false),
        Setting::toggle(d::BOWLING_NUM, d::BOWLING, "difficulty", "", false),
        Setting::toggle(d::TALON_NUM, d::TALON, "difficulty", "", false),
        Setting::toggle(d::FIREBALLS_NUM, d::FIREBALLS, "difficulty", "", false),
        Setting::toggle(d::SPAWN_COMBO_NUM, d::SPAWN_COMBO, "difficulty", "", false),
        Setting::toggle(d::VOLVAGIA_NUM, d::VOLVAGIA, "difficulty", "", false),
        Setting::toggle(d::MEGA_LIKE_NUM, d::MEGA_LIKE, "difficulty", "", false),
        Setting::toggle(d::FUSES_NUM, d::FUSES, "difficulty", "", false),
        Setting::choice(d::timers::NUM, d::timers::SETTING, "difficulty", "", "off").keys(&["off", "three_quarters", "half"]),
        Setting::choice(d::RANDOMIZER_NUM, d::RANDOMIZER, "difficulty", "", "off")
            .key("off")
            .wire_code(0)
            .old_key("ground")
            .wire_code(1)
            .old_key("any")
            .wire_code(2)
            .old_key("logic")
            .wire_code(3)
            .old_key("all")
            .wire_code(4)
            .old_key("every")
            .wire_code(5)
            .old_key("even")
            .wire_code(6)
            .key("very_easy")
            .wire_code(12)
            .key("easy")
            .wire_code(8)
            .key("shuffle")
            .wire_code(7)
            .key("hard")
            .wire_code(10)
            .key("very_hard")
            .wire_code(11)
            .key("random")
            .wire_code(9),
        crate::enemy_rando::data::SOULS
            .iter()
            .fold(Setting::multi(d::GROUPS_NUM, d::GROUPS, "difficulty", ""), |s: Setting, &(id, _, _): &(&str, &str, &str)| s.key(id))
            .all_ticked(),
        Setting::toggle(d::MINIBOSSES_ANYWHERE_NUM, d::MINIBOSSES_ANYWHERE, "difficulty", "", false).when_not(d::RANDOMIZER, "off"),
        Setting::choice(d::SIZES_NUM, d::SIZES, "difficulty", "", "off").keys(&["off", "mild", "wild"]),
        Setting::toggle(d::SIZES_HEALTH_NUM, d::SIZES_HEALTH, "difficulty", "", false),
        Setting::toggle(d::FAIRY_HELPS_NUM, d::FAIRY_HELPS, "difficulty", "", false),
        Setting::toggle(d::ONE_HIT_NUM, d::ONE_HIT, "difficulty", "", false),
    ]
}

pub fn build() -> Schema {
    let mut s: Vec<Setting> = vec![
        Setting::choice(1, "logic_rules", "world", "", "glitchless").tag(Tag::Core).keys(&["glitchless", "no_logic"]),
        Setting::toggle(crate::slice::no_logic::GUARD_NUM, crate::slice::no_logic::GUARD, "world", "", false).when("logic_rules", "no_logic").disabled_as(Value::Bool(false)),
        Setting::toggle(crate::dungeon_blockages::NUM, crate::dungeon_blockages::SETTING, "world", "", false),
        Setting::toggle(crate::winter::NUM, crate::winter::SETTING, "world", "", false),
    ];
    s.push(Setting::choice(2, "starting_age", "world", "", "child").tag(Tag::Core).keys(&["child", "adult", "random"]));
    s.push(Setting::choice(3, "open_forest", "world", "", "closed").when_not("starting_age", "adult").disabled_as(Value::s("open")).keys(&["open", "closed"]));
    s.push(
        Setting::toggle(crate::open_world::zelda::SKIP_NUM, crate::open_world::zelda::SKIP, "world", "", false)
            .dep("open_forest", Cond::Is(Value::s("open")))
            .disabled_as(Value::Bool(false)),
    );
    s.push(
        Setting::toggle(crate::spawn::NUM, crate::spawn::SETTING, "world", "", false)
            .dep("open_forest", Cond::Is(Value::s("open")))
            .dep(crate::qol::NAVI, Cond::Is(Value::s("everywhere")))
            .disabled_as(Value::Bool(false)),
    );
    s.push(Setting::choice(4, "open_kakariko", "world", "", "closed").keys(&["open", "closed"]));
    s.push(
        Setting::toggle(crate::open_world::zelda::EGG_NUM, crate::open_world::zelda::EGG, "shuffle", "", true)
            .dep(crate::open_world::zelda::SKIP, Cond::Is(Value::Bool(false)))
            .disabled_as(Value::Bool(false))
            .when("shuffle_rewards", "supported"),
    );
    s.push(Setting::toggle(5, "open_door_of_time", "world", "", false).legacy());
    s.push(Setting::choice(6, "zora_fountain", "world", "", "closed").keys(&["closed", "adult", "open"]));
    s.push(Setting::choice(215, crate::open_world::WATERFALL, "world", "", "closed").keys(&["closed", "open"]));
    s.push(Setting::toggle(75, "jabu_open", "world", "", false));
    s.push(Setting::toggle(76, "time_always_passes", "world", "", true).wire_as(Value::Bool(false)).legacy());
    s.push(Setting::toggle(77, "early_beds", "world", "", false).when_on("time_always_passes"));
    s.push(Setting::toggle(crate::frost::NUM, crate::frost::SETTING, "shuffle", "", false));
    s.push(
        Setting::number(crate::frost::COUNT_NUM, crate::frost::COUNT, "shuffle", "", crate::frost::DEFAULT, 1, crate::frost::MAX)
            .wire_as(Value::Int(crate::frost::MAX))
            .when_on(crate::frost::SETTING),
    );
    s.push(Setting::choice(crate::bombchu_bag::NUM, crate::bombchu_bag::SETTING, "shuffle", "", "off").wire_as(Value::s("one")).keys(&["off", "one"]));
    s.push(Setting::toggle(crate::chu_drops::NUM, crate::chu_drops::SETTING, "shuffle", "", true));
    s.push(Setting::toggle(crate::slice::skull_day::NUM, crate::slice::skull_day::SETTING, "world", "", false));
    s.push(Setting::choice(7, "gerudo_fortress", "world", "", "normal").keys(&["normal", "fast", "open"]));
    s.push(where_checks(Setting::choice(8, "shuffle_chests", "shuffle", "", "all").tag(Tag::Core)));
    s.push(where_checks(Setting::choice(9, "shuffle_pots", "shuffle", "", "off")));
    s.push(where_checks(Setting::choice(10, "shuffle_crates", "shuffle", "", "off")));
    s.push(Setting::toggle(crate::slice::pick::OCARINAS_NUM, crate::slice::pick::OCARINAS, "shuffle", "", false).wire_as(Value::Bool(true)));
    s.push(Setting::toggle(crate::slice::pick::SWORD_NUM, crate::slice::pick::SWORD, "shuffle", "", false).wire_as(Value::Bool(true)));
    s.push(Setting::toggle(67, crate::pot_slice::plan::HIVES, "shuffle", "", false));
    s.push(where_checks(Setting::choice(86, "shuffle_rocks", "shuffle", "", "off")));
    s.push(where_checks(Setting::choice(87, "shuffle_grass", "shuffle", "", "off")));
    s.push(Setting::choice(11, "shuffle_scrubs", "shuffle", "", "off").keys(&["off", "low", "regular", "random"]));
    s.push(Setting::choice(12, "shuffle_freestanding_items", "shuffle", "", "off").keys(&["off", "pieces", "all", "dungeons", "overworld"]));
    s.push(Setting::list(13, "disabled_locations", "shuffle", "", 500).tag(Tag::Core));
    s.push(key_places(Setting::choice(14, "shuffle_smallkeys", "keys", "", "dungeon").tag(Tag::Core)));
    s.push(key_places(Setting::choice(15, "shuffle_bosskeys", "keys", "", "dungeon").tag(Tag::Core)));
    s.push(Setting::choice(16, "shuffle_mapcompass", "keys", "", "dungeon").keys(&["remove", "startwith", "vanilla", "dungeon", "regional", "overworld", "any_dungeon", "keysanity"]));
    s.push(Setting::choice(17, "shuffle_hideoutkeys", "keys", "", "vanilla").tag(Tag::Niche).keys(&["vanilla", "regional", "overworld", "any_dungeon", "keysanity"]));
    s.extend(ganon_key());
    s.extend(bridge());
    s.extend(crate::medal_gate::settings());
    s.extend(crate::qol::settings());
    s.extend(crate::door_gate::settings());
    s.extend(crate::nocturne_gate::settings());
    s.extend(crate::prelude_gate::settings());
    s.extend(crate::pot_slice::strict::settings());
    s.push(Setting::toggle(30, crate::ganon_trials::SKIP, "goal", "", false));
    s.push(Setting::toggle(crate::ganon_trials::RANDOM_NUM, crate::ganon_trials::RANDOM, "goal", "", false).when_off(crate::ganon_trials::SKIP));
    s.push(Setting::toggle(crate::first_pickups::NUM, crate::first_pickups::SETTING, "world", "", false));
    s.push(Setting::toggle(crate::area_intros::NUM, crate::area_intros::SETTING, "world", "", false));
    s.push(Setting::number(31, "trials", "goal", "", 6, 0, 6).when_off(crate::ganon_trials::SKIP));
    s.push(Setting::toggle(32, "triforce_hunt", "goal", "", false).tag(Tag::Core));
    s.push(Setting::number(33, "triforce_count_per_world", "goal", "", 30, 1, crate::triforce::MAX_SETTING).when_on("triforce_hunt"));
    s.push(Setting::number(34, "triforce_goal_per_world", "goal", "", 20, 1, crate::triforce::MAX_SETTING).when_on("triforce_hunt").max_by("triforce_count_per_world"));
    s.push(Setting::toggle(crate::triforce::GANON_NUM, crate::triforce::GANON_SETTING, "goal", "", false).when_on("triforce_hunt"));
    s.push(Setting::number(35, "starting_hearts", "starting", "", 3, 1, 20));
    s.push(Setting::choice(156, "heart_pool", "starting", "", "random").keys(&["random", "pieces", "containers"]).dep("starting_hearts", Cond::IsNot(Value::Int(3))));
    s.push(Setting::choice(38, "shuffle_rewards", "shuffle", "", "supported").wire_as(Value::s("off")).keys(&["off", "supported"]));
    s.push(
        Setting::toggle(51, "shuffle_rewards_extra", "shuffle", "", true)
            .wire_as(Value::Bool(false))
            .disabled_as(Value::Bool(false))
            .when("shuffle_rewards", "supported"),
    );
    s.push(
        Setting::choice(74, "shuffle_dungeon_rewards", "shuffle", "", "vanilla")
            .disabled_as(Value::s("vanilla"))
            .keys(&["vanilla", "anywhere", "dungeons"])
            .when("shuffle_rewards", "supported"),
    );
    s.push(Setting::toggle(171, "adult_trade_shuffle", "shuffle", "", false).when("shuffle_rewards", "supported"));
    s.push(Setting::toggle(65, "shuffle_cows", "shuffle", "", false).when("shuffle_rewards", "supported"));
    s.push(Setting::toggle(66, "shuffle_cows_other", "shuffle", "", false).when("shuffle_rewards", "supported"));
    s.push(Setting::toggle(93, crate::flow_extra::frogs::SONGS_SETTING, "shuffle", "", false).when("shuffle_rewards", "supported"));
    s.push(Setting::toggle(94, crate::flow_extra::frogs::BUG_SETTING, "shuffle", "", false).when("shuffle_rewards", "supported"));
    s.push(Setting::toggle(90, crate::slice::silver::SETTING, "shuffle", "", false).when_not("shuffle_chests", "off").when_not(crate::qol::NAVI, "off"));
    s.push(Setting::choice(crate::boss_souls::NUM, crate::boss_souls::SETTING, "shuffle", "", "off").keys(&crate::boss_souls::CHOICES).when_not(crate::qol::NAVI, "off"));
    s.push(Setting::toggle(crate::boss_souls::GANON_NUM, crate::boss_souls::GANON_SETTING, "shuffle", "", false));
    s.push(Setting::toggle(crate::enemy_souls::NUM, crate::enemy_souls::SETTING, "shuffle", "", false).when_not(crate::qol::NAVI, "off"));
    s.push(
        Setting::choice(crate::enemy_souls::MODE_NUM, crate::enemy_souls::MODE_SETTING, "shuffle", "", crate::enemy_souls::MODE_ENEMIES)
            .keys(&[crate::enemy_souls::MODE_ENEMIES, crate::enemy_souls::MODE_REGIONAL])
            .dep(crate::enemy_souls::SETTING, Cond::Is(Value::Bool(true))),
    );
    s.push(
        Setting::number(crate::enemy_souls::START_NUM, crate::enemy_souls::START_SETTING, "shuffle", "", 0, 0, crate::enemy_souls::souls::SOULS.len() as i64)
            .dep(crate::enemy_souls::SETTING, Cond::Is(Value::Bool(true))),
    );
    s.push(Setting::toggle(46, crate::flow_extra::potion::SETTING, "shuffle", "", false).when("shuffle_rewards", "supported"));
    s.push(Setting::toggle(crate::flow_extra::GERUDO_CARD_NUM, crate::flow_extra::GERUDO_CARD, "shuffle", "", true).when("shuffle_rewards", "supported"));
    s.push(Setting::toggle(54, "shuffle_scrubs_a", "shuffle", "", false).when("shuffle_rewards", "supported"));
    s.push(Setting::choice(crate::flow_extra::MERCHANTS, "shuffle_merchants", "shuffle", "", "off").keys(&["off", "beans", "no_beans", "all"]));
    s.push(Setting::choice(crate::scrub_prices::NUM, crate::scrub_prices::SETTING, "shuffle", "", "vanilla").keys(&["vanilla", "cheap", "fixed", "wallet"]));
    s.push(Setting::choice(crate::merchant_prices::NUM, crate::merchant_prices::SETTING, "shuffle", "", "vanilla").keys(&["vanilla", "cheap", "fixed", "wallet"]));
    s.push(Setting::number(crate::merchant_prices::FIXED_NUM, crate::merchant_prices::FIXED, "shuffle", "", 10, 0, 99).when(crate::merchant_prices::SETTING, "fixed"));
    s.push(Setting::choice(crate::fairy_prices::NUM, crate::fairy_prices::SETTING, "shuffle", "", "vanilla").keys(&["vanilla", "cheap", "fixed", "wallet"]));
    s.push(Setting::number(crate::fairy_prices::FIXED_NUM, crate::fairy_prices::FIXED, "shuffle", "", 10, 0, 99).when(crate::fairy_prices::SETTING, "fixed"));
    s.push(Setting::toggle(crate::prize_text::NUM, crate::prize_text::SETTING, "world", "", false));
    s.push(Setting::toggle(crate::prize_text::REVEAL_NUM, crate::prize_text::REVEAL, "world", "", false).when_on(crate::prize_text::SETTING));
    s.push(Setting::toggle(crate::scrub_prices::HINT_NUM, crate::scrub_prices::HINT, "world", "", false));
    s.push(Setting::number(crate::scrub_prices::FIXED_NUM, crate::scrub_prices::FIXED, "shuffle", "", 10, 0, 99).when(crate::scrub_prices::SETTING, "fixed"));
    s.push(Setting::toggle(56, "shuffle_scrubs_b", "shuffle", "", false).when("shuffle_rewards", "supported"));
    s.push(Setting::toggle(39, "shuffle_boss_hearts", "shuffle", "", true).wire_as(Value::Bool(false)));
    s.push(Setting::choice(40, "shuffle_songs", "shuffle", "", "off").keys(&["off", "own", "anywhere"]));
    s.push(Setting::toggle(104, crate::song_models::SETTING, "shuffle", "", true).when("shuffle_songs", "anywhere"));
    s.push(Setting::toggle(41, "gossip_hints", "world", "", false));
    s.push(Setting::multi(80, crate::npc_hints::SETTING, "world", "").keys(&["altar", "dampe_diary", "skulltulas", "frogs", "great_fairies", "sheik", "malon", "mido", "saria"]));
    s.push(Setting::toggle(42, "faster_chests", "world", "", false));
    s.push(Setting::toggle(141, crate::qol::blocks::SETTING, "world", "", false));
    s.push(Setting::toggle(45, crate::chest_size::SETTING, "world", "", false));
    s.push(Setting::toggle(44, "skip_intro", "world", "", true));
    s.push(Setting::choice(43, "start_reward", "starting", "", "off").keys(&["off", "stone", "medal", "any"]));
    s.push(Setting::choice(crate::slice::skulls::NUM, crate::slice::skulls::SETTING, "shuffle", "", "off").keys(&["off", crate::slice::skulls::ALL, crate::slice::skulls::DUNGEONS]));
    s.push(Setting::choice(crate::bombchu_open::NUM, crate::bombchu_open::SETTING, "world", "", "vanilla").keys(&["vanilla", "bomb_bag"]));
    s.push(Setting::toggle(57, "bombchus_in_logic", "world", "", false));
    s.push(Setting::choice(70, crate::qol::SKIP, "world", "", "off").keys(&["off", "story", "all"]));
    s.push(Setting::toggle(71, crate::qol::ANJU, "world", "", false));
    s.push(Setting::toggle(72, crate::qol::POE, "world", "", false));
    s.push(Setting::choice(78, crate::qol::NAVI, "world", "", "everywhere").wire_as(Value::s("off")).keys(&["off", "dungeons", "everywhere"]));
    s.push(Setting::choice(79, crate::qol::BUNNY, "world", "", "off").keys(&["off", "speed", "jump"]));
    s.push(Setting::toggle(81, crate::open_world::EPONA, "world", "", true));
    s.push(Setting::toggle(82, crate::open_world::MASKS, "world", "", false));
    s.push(Setting::toggle(83, crate::open_world::BEANS, "world", "", false));
    s.push(Setting::toggle(84, crate::open_world::BRIDGE, "world", "", false));
    s.push(
        Setting::choice(73, crate::slice::treasure::SETTING, "shuffle", "", crate::slice::treasure::OFF).keys(&[crate::slice::treasure::OFF, crate::slice::treasure::REWARD, crate::slice::treasure::KEYS]),
    );
    s.extend(crate::shops::plan::settings());
    s.extend(crate::skull_repeat::settings());
    s.extend(crate::key_rings::settings());
    s.push(Setting::choice(85, "shuffle_entrances", "shuffle", "", "off").keys(&["off", "dungeons", "overworld", "everything"]));
    s.push(Setting::toggle(crate::deku_bridge::NUM, crate::deku_bridge::KEY, "world", "", false).wire_as(Value::Bool(false)));
    s.push(Setting::toggle(crate::debug_names::NUM, crate::debug_names::SETTING, "world", "", false));
    s.push(starting_items());
    s.push(starting_songs());
    s.extend(difficulty());
    s.push(Setting::toggle(crate::master_sword::NUM, crate::master_sword::SETTING, "shuffle", "", false));
    s.push(Setting::toggle(crate::child_wallet::NUM, crate::child_wallet::SETTING, "shuffle", "", false));
    s.push(Setting::toggle(crate::sot_swap::NUM, crate::sot_swap::SETTING, "world", "", false));
    s.push(
        Setting::choice(crate::boss_shuffle::NUM, crate::boss_shuffle::SETTING, "world", "", crate::boss_shuffle::OFF).keys(&[crate::boss_shuffle::OFF, crate::boss_shuffle::AGE, crate::boss_shuffle::FULL]),
    );
    s.push(Setting::toggle(crate::grotto_shuffle::NUM, crate::grotto_shuffle::SETTING, "world", "", false));
    s.extend(crate::progression_places::settings());
    s.extend(crate::wallet_prices::settings());
    s.push(Setting::toggle(crate::full_wallet::NUM, crate::full_wallet::SETTING, "world", "", false));
    s.push(Setting::toggle(crate::arrow_gimmicks::BLUE_NUM, crate::arrow_gimmicks::BLUE, "world", "", false));
    s.push(Setting::toggle(crate::arrow_gimmicks::SUN_NUM, crate::arrow_gimmicks::SUN, "world", "", false));
    s.push(Setting::choice(crate::heat::NUM, crate::heat::SETTING, "difficulty", "", "off").keys(&["off", "hud"]));
    s.sort_by_key(|x| x.num);
    Schema {
        version: SCHEMA_VERSION,
        groups: vec![
            group("world", "World", "How open the world is and who you start as."),
            group("shuffle", "Shuffles", "Which kinds of checks hold random items."),
            group("keys", "Keys", "Where dungeon keys and maps can appear."),
            group("goal", "Goals", "What you need to do to finish the game."),
            group("starting", "Starting items", "What you begin the game with."),
            group("difficulty", "Difficulty", "How hard enemies hit and how much help the game hands out."),
        ],
        settings: s,
    }
}

#[cfg(test)]
mod tests {
    use super::super::schema;
    use super::super::stability::StabilityMeta as Meta;
    use super::*;

    fn unstable(id: &str, m: Option<&Meta>) {
        assert!(m.is_some_and(|m| !m.is_stable()), "{id} should carry an unstable stamp: {m:?}");
    }

    fn no_untested_text(id: &str, t: &str) {
        assert!(!t.contains("ntested"), "{id}: {t}");
    }

    #[test]
    fn the_wire_list_carries_no_presentation_copy() {
        let sch: Schema = build();
        for s in &sch.settings {
            assert_eq!((s.label.as_str(), s.tip.as_str(), s.needs_text.as_str()), ("", "", ""), "{}", s.id);
            for c in &s.choices {
                assert_eq!((c.label.as_str(), c.tip.as_str()), ("", ""), "{} {}", s.id, c.id);
            }
        }
    }

    #[test]
    fn starting_age_option_tips_explain_closed_classic_on_an_adult_start_and_are_stamped_unstable() {
        let s: &Setting = schema().get("starting_age").unwrap();
        let ids: Vec<&str> = s.choices.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, vec!["child", "adult", "random"]);
        assert_eq!(s.choices[0].tip, "Start as a child in Kokiri Forest.");
        let adult: &str = s.choices[1].tip.as_str();
        let random: &str = s.choices[2].tip.as_str();
        assert!(adult.starts_with("Start as an adult in the Temple of Time with the Master Sword."), "{adult}");
        assert!(adult.contains("Cannot be used with Door of Time Closed - Vanilla."), "{adult}");
        assert!(random.starts_with("The seed picks child or adult."), "{random}");
        for t in [adult, random] {
            assert!(t.contains("Closed - Classic"), "{t}");
            assert!(t.contains("Dungeon Rewards"), "{t}");
            assert!(t.contains("shuffled"), "{t}");
            assert!(t.contains("only the Song of Time"), "{t}");
            assert!(!t.contains("a closed Door of Time needs only the Song of Time"), "{t}");
            assert!(t.contains("On an adult start, Kokiri Forest is open."), "{t}");
            no_untested_text("starting_age", t);
            assert!(!t.contains(';') && !t.contains('\u{2014}'), "{t}");
        }
        unstable("starting_age", s.stability.as_ref());
        assert_eq!(s.choices[0].stability, None);
        for c in &s.choices[1..] {
            unstable(&c.id, c.stability.as_ref());
        }
    }

    #[test]
    fn door_of_time_option_tips_stay_as_they_were() {
        let s: &Setting = schema().get("door_of_time_condition").unwrap();
        let tips: Vec<(&str, &str)> = s.choices.iter().map(|c| (c.id.as_str(), c.tip.as_str())).collect();
        let want: Vec<(&str, &str)> = vec![
            ("vanilla", "Defeat King Dodongo and Barinade."),
            ("stones", "Hold all three Spiritual Stones, as in the original game. Zelda's escape waits for the Stones too."),
            ("song", "Only the Song of Time is needed. Zelda's escape still waits for King Dodongo and Barinade."),
            ("open", "The Door of Time is open from the start."),
        ];
        assert_eq!(tips, want);
    }

    #[test]
    fn starting_age_and_door_tips_have_no_semicolon_or_em_dash() {
        for id in ["starting_age", "door_of_time_condition"] {
            let s: &Setting = schema().get(id).unwrap();
            let all: Vec<&str> = std::iter::once(s.tip.as_str()).chain(s.choices.iter().map(|c| c.tip.as_str())).collect();
            assert!(all.len() > 3, "{id}");
            for t in all {
                assert!(!t.contains(';') && !t.contains('\u{2014}'), "{id}: {t}");
            }
        }
    }

    fn says_no_sword_on_an_adult_start(id: &str, t: &str, m: Option<&Meta>) {
        assert!(t.contains("Master Sword Shuffle"), "{id}: {t}");
        assert!(t.to_lowercase().contains("no sword"), "{id}: {t}");
        no_untested_text(id, t);
        assert!(!t.contains(';') && !t.contains('\u{2014}'), "{id}: {t}");
        unstable(id, m);
    }

    #[test]
    fn starting_age_adult_and_random_tips_say_master_sword_shuffle_leaves_no_sword() {
        let s: &Setting = schema().get("starting_age").unwrap();
        says_no_sword_on_an_adult_start("adult", s.choices[1].tip.as_str(), s.choices[1].stability.as_ref());
        says_no_sword_on_an_adult_start("random", s.choices[2].tip.as_str(), s.choices[2].stability.as_ref());
    }

    #[test]
    fn master_sword_shuffle_tip_says_an_adult_start_has_no_sword() {
        let s: &Setting = schema().get(crate::master_sword::SETTING).unwrap();
        let t: &str = s.tip.as_str();
        says_no_sword_on_an_adult_start("shuffle_master_sword", t, s.stability.as_ref());
        assert!(t.to_lowercase().contains("adult start"), "{t}");
        assert!(t.contains("Biggoron Sword"), "{t}");
    }

    #[test]
    fn the_menu_scrub_tip_covers_every_menu_scrub_without_names_or_prices() {
        let s: &Setting = schema().get("shuffle_scrubs_b").unwrap();
        assert!(!s.tip.contains("Lost Woods") && !s.tip.contains("Jabu"), "{}", s.tip);
        assert!(!s.tip.contains("rupees") && !s.tip.contains("20") && !s.tip.contains("30"), "{}", s.tip);
    }
}
