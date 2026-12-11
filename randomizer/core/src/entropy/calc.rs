use std::collections::BTreeMap as BM;
use std::collections::BTreeSet as BS;

use crate::settings::{schema, Setting, Settings};
use crate::slice::unsupported;
use crate::start_items::table as sit;

use super::{Category, CategoryScore, EntropyScore, Factor};

struct Acc {
    totals: [i32; 5],
    factors: Vec<Factor>,
}

impl Acc {
    fn new() -> Acc {
        Acc { totals: [0; 5], factors: Vec::new() }
    }

    fn push(&mut self, cat: Category, id: &'static str, label: &'static str, tenths: i32) {
        if tenths == 0 {
            return;
        }
        self.totals[cat.index()] += tenths;
        self.factors.push(Factor { id, label, category: cat, tenths });
    }
}

fn flag(s: &Settings, id: &str) -> bool {
    s.flag(id).unwrap_or(false)
}

fn text<'a>(s: &'a Settings, id: &'a str) -> &'a str {
    s.text(id).unwrap_or("")
}

fn num(s: &Settings, id: &str) -> i32 {
    s.int(id).unwrap_or(0) as i32
}

fn items<'a>(s: &'a Settings, id: &'a str) -> &'a [String] {
    s.items(id).unwrap_or(&[])
}

fn sanity_points(tenths: i32, box_id: &str, prog: &BS<&str>) -> i32 {
    let mult: i32 = if prog.contains(box_id) { 100 } else { 35 };
    (tenths * mult + 50) / 100
}

fn wallet_pressure(s: &Settings, prefix: &str, scale: [i32; 3], affordable_min: i32) -> i32 {
    let aff: String = format!("{prefix}_affordable");
    if flag(s, &aff) {
        return affordable_min;
    }
    let none: i32 = num(s, &format!("{prefix}_none")).max(0);
    let child: i32 = num(s, &format!("{prefix}_child")).max(0);
    let adult: i32 = num(s, &format!("{prefix}_adult")).max(0);
    let giant: i32 = num(s, &format!("{prefix}_giant")).max(0);
    let sum: i32 = none + child + adult + giant;
    if sum == 0 {
        return affordable_min;
    }
    let weighted: i32 = child * scale[0] + adult * scale[1] + giant * scale[2];
    (weighted + sum / 2) / sum
}

fn score_pool(s: &Settings, prog: &BS<&str>, acc: &mut Acc) {
    let chests_mode: &str = text(s, "shuffle_chests");
    let chests_overworld: bool = matches!(chests_mode, "overworld" | "all");
    let chests: i32 = match chests_mode {
        "overworld" => 40,
        "dungeons" => 100,
        "all" => 130,
        _ => 0,
    };
    acc.push(Category::Pool, "shuffle_chests", "Chest shuffle", chests);

    if text(s, "shuffle_rewards") == "supported" {
        acc.push(Category::Pool, "shuffle_rewards", "NPC & reward shuffle", 45);
        if flag(s, "shuffle_rewards_extra") {
            acc.push(Category::Pool, "shuffle_rewards_extra", "Extra rewards & fairies", 5);
        }
        if flag(s, "shuffle_weird_egg") && !flag(s, "skip_child_zelda") {
            acc.push(Category::Pool, "shuffle_weird_egg", "Weird Egg", 3);
        }
        if flag(s, "shuffle_gerudo_card") {
            acc.push(Category::Pool, "shuffle_gerudo_card", "Gerudo Card", 3);
        }
        if flag(s, "shuffle_cows") {
            acc.push(Category::Pool, "shuffle_cows", "Cow shuffle", 10);
        }
        if flag(s, "shuffle_frog_songs") {
            acc.push(Category::Pool, "shuffle_frog_songs", "Frog song checks", 8);
        }
        if flag(s, "shuffle_frog_bug_heart") {
            acc.push(Category::Pool, "shuffle_frog_bug_heart", "Frog bug check", 3);
        }
        if flag(s, "shuffle_potion_shop") {
            acc.push(Category::Pool, "shuffle_potion_shop", "Granny Potion Shop", 5);
        }
        if flag(s, "adult_trade_shuffle") {
            acc.push(Category::Pool, "adult_trade_shuffle", "Adult trade quest", 20);
        }
        if flag(s, "shuffle_scrubs_a") {
            acc.push(Category::Pool, "shuffle_scrubs_a", "3 scrub set", 5);
        }
        if flag(s, "shuffle_scrubs_b") {
            acc.push(Category::Pool, "shuffle_scrubs_b", "Full scrub set", 15);
        }
        if flag(s, "shuffle_100_gs_reward") {
            let tokens: i32 = num(s, "skull_repeat_tokens").clamp(1, 100);
            acc.push(Category::Pool, "shuffle_100_gs_reward", "100 Skulltula reward", 3 + (tokens * 7) / 100);
        }
        let beans: bool = flag(s, "plant_beans");
        let merch: i32 = match text(s, "shuffle_merchants") {
            "no_beans" => 4,
            "beans" if beans => 4,
            "all" if beans => 8,
            "all" => 4,
            _ => 0,
        };
        acc.push(Category::Pool, "shuffle_merchants", "Merchants", merch);
        if flag(s, "shuffle_ocarinas") {
            acc.push(Category::Pool, "shuffle_ocarinas", "Ocarina checks", 5);
        }
        if flag(s, "shuffle_master_sword") {
            acc.push(Category::Pool, "shuffle_master_sword", "Master Sword", 25);
        }
    }

    if flag(s, "shuffle_boss_hearts") {
        acc.push(Category::Pool, "shuffle_boss_hearts", "Boss Heart Containers", 10);
    }
    if flag(s, "shuffle_kokiri_sword") && chests_overworld {
        acc.push(Category::Pool, "shuffle_kokiri_sword", "Kokiri Sword", 5);
    }

    let shops: &str = text(s, "shuffle_shops");
    let shop_pts: i32 = match shops {
        "shuffle" => 15,
        "random" => 47,
        "deals_1" | "deals_2" | "deals_3" | "deals_4" | "deals_5" | "deals_6" | "deals_7" | "deals_8" => {
            let n: i32 = shops.strip_prefix("deals_").and_then(|d: &str| d.parse::<i32>().ok()).unwrap_or(0);
            15 + n * 8
        }
        _ => 0,
    };
    acc.push(Category::Pool, "shuffle_shops", "Shopsanity", shop_pts);

    let treasure: i32 = match text(s, "shuffle_treasure_reward") {
        "reward" if chests_overworld => 3,
        "keys" => 25,
        _ => 0,
    };
    acc.push(Category::Pool, "shuffle_treasure_reward", "Treasure Chest Game", treasure);

    if flag(s, "shuffle_silver_rupees") {
        acc.push(Category::Pool, "shuffle_silver_rupees", "Silver Rupees", 40);
    }

    let pots: i32 = match text(s, "shuffle_pots") {
        "overworld" => 110,
        "dungeons" => 160,
        "all" => 270,
        _ => 0,
    };
    acc.push(Category::Pool, "shuffle_pots", "Pot sanity", sanity_points(pots, "pots", prog));

    let crates: i32 = match text(s, "shuffle_crates") {
        "overworld" => 35,
        "dungeons" => 5,
        "all" => 40,
        _ => 0,
    };
    acc.push(Category::Pool, "shuffle_crates", "Crate sanity", sanity_points(crates, "crates", prog));

    let rocks: i32 = match text(s, "shuffle_rocks") {
        "overworld" | "all" => 100,
        _ => 0,
    };
    acc.push(Category::Pool, "shuffle_rocks", "Rock sanity", sanity_points(rocks, "rocks", prog));

    let grass: i32 = match text(s, "shuffle_grass") {
        "overworld" => 55,
        "dungeons" => 25,
        "all" => 80,
        _ => 0,
    };
    acc.push(Category::Pool, "shuffle_grass", "Grass sanity", sanity_points(grass, "grass", prog));

    if flag(s, "shuffle_beehives") {
        acc.push(Category::Pool, "shuffle_beehives", "Beehive sanity", sanity_points(12, "hives", prog));
    }

    let loose: i32 = match text(s, "shuffle_freestanding_items") {
        "dungeons" => 12,
        "overworld" => 85,
        "all" => 95,
        _ => 0,
    };
    acc.push(Category::Pool, "shuffle_freestanding_items", "Freestanding sanity", sanity_points(loose, "loose", prog));

    let skulls: i32 = match text(s, "shuffle_skulltulas") {
        "dungeons" => 60,
        "all" => 140,
        _ => 0,
    };
    acc.push(Category::Pool, "shuffle_skulltulas", "Tokensanity", sanity_points(skulls, "skulltulas", prog));

    if acc.totals[Category::Pool.index()] > 0 {
        if flag(s, "shuffle_child_wallet") {
            acc.push(Category::Pool, "shuffle_child_wallet", "Child Wallet", 25);
        }
        if text(s, "bombchu_bag") == "one" {
            acc.push(Category::Pool, "bombchu_bag", "Bombchu Bag", 10);
        }
    }
    if flag(s, "triforce_hunt") {
        let count: i32 = num(s, "triforce_count_per_world").clamp(1, 100);
        acc.push(Category::Pool, "triforce_hunt", "Triforce pieces in pool", 10 + count / 2);
    }
    let disabled: i32 = (items(s, "disabled_locations").len() as i32).min(40);
    if disabled > 0 {
        acc.push(Category::Pool, "disabled_locations", "Disabled locations relief", -disabled);
    }
}

fn score_keys(s: &Settings, prog: &BS<&str>, acc: &mut Acc) {
    let sk: &str = text(s, "shuffle_smallkeys");
    let mut sk_pts: i32 = match sk {
        "dungeon" => 20,
        "regional" => 45,
        "overworld" => 60,
        "any_dungeon" => 65,
        "keysanity" => 90,
        _ => 0,
    };
    if sk_pts > 0 {
        let reduction: i32 = match text(s, "key_rings") {
            "count" => (sk_pts * num(s, "key_rings_count").clamp(1, 8)) / 12,
            "selection" => (sk_pts * (items(s, "key_rings_dungeons").len() as i32).min(8)) / 12,
            "random" => (sk_pts * 4) / 12,
            _ => 0,
        };
        sk_pts = (sk_pts - reduction).max(0);
    }
    acc.push(Category::Keys, "shuffle_smallkeys", "Small keys", sk_pts);

    let bk: i32 = match text(s, "shuffle_bosskeys") {
        "dungeon" => 15,
        "regional" => 35,
        "overworld" => 45,
        "any_dungeon" => 50,
        "keysanity" => 70,
        _ => 0,
    };
    acc.push(Category::Keys, "shuffle_bosskeys", "Boss keys", bk);

    let gbk: i32 = match text(s, "shuffle_ganon_bosskey") {
        "dungeon" => 10,
        "regional" => 20,
        "overworld" => 25,
        "any_dungeon" => 30,
        "keysanity" => 40,
        "lacs_dungeons" | "lacs_medallions" | "lacs_triforce" => 35,
        _ => 0,
    };
    acc.push(Category::Keys, "shuffle_ganon_bosskey", "Ganon's Boss Key", gbk);

    let mc: i32 = match text(s, "shuffle_mapcompass") {
        "dungeon" => 5,
        "regional" => 10,
        "overworld" => 15,
        "any_dungeon" => 18,
        "keysanity" => 25,
        _ => 0,
    };
    acc.push(Category::Keys, "shuffle_mapcompass", "Maps & Compasses", mc);

    let songs: &str = text(s, "shuffle_songs");
    let song_pts: i32 = match songs {
        "own" => 20,
        "anywhere" => 55,
        _ => 0,
    };
    acc.push(Category::Keys, "shuffle_songs", "Song shuffle", song_pts);

    let rewards_supported: bool = text(s, "shuffle_rewards") == "supported";
    let dun_rewards: &str = text(s, "shuffle_dungeon_rewards");
    if rewards_supported {
        let rw: i32 = match dun_rewards {
            "dungeons" => 25,
            "anywhere" => 65,
            _ => 0,
        };
        acc.push(Category::Keys, "shuffle_dungeon_rewards", "Dungeon rewards", rw);
    }
    if text(s, "shuffle_boss_souls") == "dungeons" {
        acc.push(Category::Keys, "shuffle_boss_souls", "Boss Souls", 70);
    }
    if flag(s, "shuffle_ganon_soul") {
        acc.push(Category::Keys, "shuffle_ganon_soul", "Ganon Soul", 15);
    }

    let shops: &str = text(s, "shuffle_shops");
    let shop_prices_active: bool = shops != "off" && shops != "shuffle";
    if shop_prices_active {
        let sp: i32 = match text(s, "shopsanity_prices") {
            "cheap" => 5,
            "adult" => 20,
            "giant" => 35,
            "wallet" => wallet_pressure(s, "shop_wallet", [5, 20, 35], 5),
            _ => 0,
        };
        acc.push(Category::Keys, "shopsanity_prices", "Shop prices", sp);
    }

    let scrubs_active: bool = rewards_supported && (flag(s, "shuffle_scrubs_a") || flag(s, "shuffle_scrubs_b"));
    if scrubs_active {
        let sp: i32 = match text(s, "scrub_prices") {
            "cheap" => 5,
            "wallet" => wallet_pressure(s, "scrub_wallet", [3, 15, 25], 3),
            "fixed" => (num(s, "scrub_price_fixed").clamp(0, 99) + 5) / 10,
            _ => 0,
        };
        acc.push(Category::Keys, "scrub_prices", "Scrub prices", sp);
    }

    if rewards_supported && text(s, "shuffle_merchants") != "off" {
        let mp: i32 = match text(s, "merchant_prices") {
            "cheap" => 5,
            "wallet" => wallet_pressure(s, "merchant_wallet", [3, 15, 25], 3),
            "fixed" => (num(s, "merchant_price_fixed").clamp(0, 99) + 5) / 10,
            _ => 0,
        };
        acc.push(Category::Keys, "merchant_prices", "Merchant prices", mp);
    }

    if rewards_supported {
        let fp: i32 = match text(s, "fairy_prices") {
            "cheap" => 2,
            "wallet" => wallet_pressure(s, "fairy_wallet", [3, 15, 25], 3),
            "fixed" => (num(s, "fairy_price_fixed").clamp(0, 99) + 5) / 10,
            _ => 0,
        };
        acc.push(Category::Keys, "fairy_prices", "Great Fairy prices", fp);
    }

    if rewards_supported {
        let repeat_shop: i32 = match text(s, "skull_repeat_shops") {
            "adult" => 10,
            "giant" => 20,
            _ => 0,
        };
        acc.push(Category::Keys, "skull_repeat_shops", "Skulltula shop gating", repeat_shop);
    }

    if acc.totals[Category::Pool.index()] > 0 || acc.totals[Category::Keys.index()] > 0 {
        if flag(s, "bombchus_in_logic") {
            acc.push(Category::Keys, "bombchus_in_logic", "Bombchus in logic", 15);
        }
        if flag(s, "blue_fire_arrows") {
            acc.push(Category::Keys, "blue_fire_arrows", "Blue Fire Arrows", 10);
        }
        if flag(s, "sunlight_arrows") {
            acc.push(Category::Keys, "sunlight_arrows", "Sunlight Arrows", 10);
        }
        if flag(s, "night_skulls_suns_song") {
            acc.push(Category::Keys, "night_skulls_suns_song", "Sun's Song for night skulls", 5);
        }
    }

    if text(s, "shuffle_chests") != "off" && !prog.contains("chests") {
        acc.push(Category::Keys, "prog_excl_chests", "Chests non-progression", -50);
    }
    if shop_prices_active && !prog.contains("shops") {
        acc.push(Category::Keys, "prog_excl_shops", "Shops non-progression", -15);
    }
    if rewards_supported {
        if !prog.contains("givers") {
            acc.push(Category::Keys, "prog_excl_givers", "Givers non-progression", -25);
        }
        if !prog.contains("fairies") {
            acc.push(Category::Keys, "prog_excl_fairies", "Fairies non-progression", -10);
        }
        if (flag(s, "shuffle_scrubs_a") || flag(s, "shuffle_scrubs_b")) && !prog.contains("scrubs") {
            acc.push(Category::Keys, "prog_excl_scrubs", "Scrubs non-progression", -10);
        }
        if dun_rewards != "vanilla" && !prog.contains("rewards") {
            acc.push(Category::Keys, "prog_excl_rewards", "Rewards non-progression", -15);
        }
    }
    if songs != "off" && !prog.contains("songs") {
        acc.push(Category::Keys, "prog_excl_songs", "Songs non-progression", -15);
    }
}

fn score_topology(s: &Settings, acc: &mut Acc) {
    if text(s, "shuffle_entrances") == "dungeons" {
        acc.push(Category::Topology, "shuffle_entrances", "Dungeon entrance shuffle", 120);
    }
    let boss: i32 = match text(s, "boss_shuffle") {
        "age_restricted" => 35,
        "full" => 60,
        _ => 0,
    };
    acc.push(Category::Topology, "boss_shuffle", "Boss shuffle", boss);

    if flag(s, "grotto_shuffle") {
        acc.push(Category::Topology, "grotto_shuffle", "Grotto shuffle", 60);
    }
    if flag(s, "random_start_location") {
        acc.push(Category::Topology, "random_start_location", "Random spawn", 40);
    }
    let age: i32 = match text(s, "starting_age") {
        "adult" => 15,
        "random" => 20,
        _ => 0,
    };
    acc.push(Category::Topology, "starting_age", "Starting age", age);

    if text(s, "logic_rules") == "no_logic" {
        acc.push(Category::Topology, "logic_rules", "No Logic rules", 250);
        if flag(s, "no_logic_lockout_guard") {
            acc.push(Category::Topology, "no_logic_lockout_guard", "No Logic lockout guard", -20);
        }
    }
}

fn item_relief(group: &str, tier: u32) -> i32 {
    match (group, tier) {
        ("ocarina", 1) => 8,
        ("ocarina", _) => 9,
        ("hookshot", 1) => 7,
        ("hookshot", _) => 10,
        ("bow", _) => 7,
        ("bombs", _) => 7,
        ("megaton_hammer", _) => 7,
        ("magic", 1) => 7,
        ("magic", _) => 8,
        ("hover_boots", _) => 6,
        ("iron_boots", _) => 6,
        ("mirror_shield", _) => 6,
        ("dins_fire", _) => 6,
        ("light_arrows", _) => 6,
        ("strength", 1) => 5,
        ("strength", 2) => 7,
        ("strength", _) => 9,
        ("kokiri_sword", _) => 6,
        ("bottle", 1) => 6,
        ("bottle", 2) | ("bottle", 3) => 7,
        ("bottle", _) => 8,
        ("gerudo_card", _) => 5,
        ("slingshot", _) => 4,
        ("boomerang", _) => 4,
        ("lens_of_truth", _) => 4,
        ("fire_arrows", _) => 4,
        ("ice_arrows", _) => 3,
        ("farores_wind", _) => 2,
        ("nayrus_love", _) => 1,
        ("goron_tunic", _) => 3,
        ("zora_tunic", _) => 3,
        ("scale", 1) => 4,
        ("scale", _) => 6,
        ("wallet", 1) => 4,
        ("wallet", _) => 6,
        ("bombchus", _) => 4,
        ("magic_beans", _) => 3,
        ("hylian_shield", _) => 3,
        ("deku_shield", _) => 3,
        ("zeldas_letter", _) => 5,
        _ => 0,
    }
}

fn score_gating(s: &Settings, acc: &mut Acc) {
    if text(s, "starting_age") != "adult" && text(s, "open_forest") == "closed" {
        acc.push(Category::Gating, "open_forest", "Closed Forest", 20);
    }
    if !flag(s, "skip_child_zelda") {
        acc.push(Category::Gating, "skip_child_zelda", "Zelda courtyard check closed", 15);
    }
    if text(s, "open_kakariko") == "closed" {
        acc.push(Category::Gating, "open_kakariko", "Closed Kakariko gate", 10);
    }
    let dot: &str = text(s, "door_of_time_condition");
    let dot_pts: i32 = match dot {
        "vanilla" => 25,
        "stones" => 20,
        "song" => 10,
        _ => 0,
    };
    acc.push(Category::Gating, "door_of_time_condition", "Door of Time requirement", dot_pts);
    if matches!(dot, "vanilla" | "stones") && flag(s, "door_of_time_song") {
        acc.push(Category::Gating, "door_of_time_song", "Door of Time Song requirement", 5);
    }
    if matches!(dot, "open" | "song") {
        let esc: i32 = match text(s, "door_of_time_escape") {
            "vanilla" => 10,
            "stones" => 8,
            _ => 0,
        };
        acc.push(Category::Gating, "door_of_time_escape", "Child exit gating", esc);
    }
    let zf: i32 = match text(s, "zora_fountain") {
        "closed" => 15,
        _ => 0,
    };
    acc.push(Category::Gating, "zora_fountain", "Zora's Fountain gate", zf);

    if text(s, "sleeping_waterfall") == "closed" {
        acc.push(Category::Gating, "sleeping_waterfall", "Zora's Domain waterfall", 8);
    }
    if !flag(s, "jabu_open") {
        acc.push(Category::Gating, "jabu_open", "Closed Jabu-Jabu", 7);
    }
    let gf: i32 = match text(s, "gerudo_fortress") {
        "normal" => 15,
        "fast" => 7,
        _ => 0,
    };
    acc.push(Category::Gating, "gerudo_fortress", "Gerudo Fortress carpenters", gf);

    if !flag(s, "gerudo_bridge_open") {
        acc.push(Category::Gating, "gerudo_bridge_open", "Closed Gerudo Valley bridge", 8);
    }
    if !flag(s, "plant_beans") {
        acc.push(Category::Gating, "plant_beans", "Unplanted Magic Beans", 5);
    }
    if !flag(s, "free_scarecrow") {
        acc.push(Category::Gating, "free_scarecrow", "Locked Scarecrow's Song", 5);
    }
    if !flag(s, "skulls_by_day") {
        acc.push(Category::Gating, "skulls_by_day", "Night-only Overworld Skulltulas", 3);
    }
    if !flag(s, "remove_dungeon_blockages") {
        acc.push(Category::Gating, "remove_dungeon_blockages", "Vanilla dungeon blockages", 4);
    }
    if text(s, "bombchu_bowling") == "vanilla" {
        acc.push(Category::Gating, "bombchu_bowling", "Vanilla Bombchu Bowling gate", 3);
    }
    if flag(s, "song_of_time_age_swap") {
        acc.push(Category::Gating, "song_of_time_age_swap", "Song of Time age swap", -4);
    }
    if text(s, "start_reward") != "off" {
        acc.push(Category::Gating, "start_reward", "Starting Dungeon Reward", -8);
    }

    let mut by_group: BM<&str, i32> = BM::new();
    for item in items(s, "starting_items") {
        let pair: Option<(&str, i32)> = if item == "zeldas_letter" {
            Some(("zeldas_letter", 5))
        } else {
            sit::opt(item).map(|o: &sit::Opt| (o.group, item_relief(o.group, o.tier)))
        };
        if let Some((grp, pts)) = pair
            && pts > 0
        {
            let entry: &mut i32 = by_group.entry(grp).or_insert(0);
            if pts > *entry {
                *entry = pts;
            }
        }
    }
    let item_rel: i32 = by_group.values().sum();
    if item_rel > 0 {
        acc.push(Category::Gating, "starting_items", "Starting gear relief", -item_rel);
    }

    let mut song_rel: i32 = 0;
    for sg in items(s, "starting_songs") {
        song_rel += if sg == "suns_song" { 3 } else { 5 };
    }
    if song_rel > 0 {
        acc.push(Category::Gating, "starting_songs", "Starting songs relief", -song_rel);
    }

    if flag(s, "full_wallets") {
        acc.push(Category::Gating, "full_wallets", "Full starting wallets", -3);
    }
}

fn score_goals_info(s: &Settings, pool_tenths: i32, acc: &mut Acc) {
    let br: i32 = match text(s, "bridge") {
        "vanilla" => 20,
        "medallions" => num(s, "bridge_medallions").clamp(0, 6) * 4,
        "dungeons" => num(s, "bridge_rewards").clamp(0, 9) * 3,
        "triforce" => ((num(s, "bridge_triforce").clamp(1, 100) * 3) / 4).min(30),
        "random" => 18,
        _ => 0,
    };
    acc.push(Category::GoalsInfo, "bridge", "Rainbow Bridge condition", br);

    let gbk: &str = text(s, "shuffle_ganon_bosskey");
    let lacs: i32 = match gbk {
        "lacs_dungeons" => num(s, "lacs_rewards").clamp(1, 9) * 3,
        "lacs_medallions" => num(s, "lacs_medallions").clamp(1, 6) * 4,
        "lacs_triforce" => (num(s, "lacs_triforce").clamp(1, 100) / 2).min(25),
        _ => 0,
    };
    acc.push(Category::GoalsInfo, "lacs_condition", "LACS boss key condition", lacs);

    if !flag(s, "skip_ganon_trials") {
        let tr: i32 = if flag(s, "trials_random") {
            9
        } else {
            num(s, "trials").clamp(0, 6) * 3
        };
        acc.push(Category::GoalsInfo, "trials", "Ganon's Trials", tr);
    }

    if flag(s, "triforce_hunt") {
        let goal: i32 = (num(s, "triforce_goal_per_world").clamp(1, 100) / 2).min(30);
        acc.push(Category::GoalsInfo, "triforce_goal_per_world", "Triforce Hunt goal", goal);
        if flag(s, "triforce_hunt_ganon") {
            acc.push(Category::GoalsInfo, "triforce_hunt_ganon", "Defeat Ganon after Hunt", 10);
        }
    }

    if text(s, "nocturne_trigger") == "classic" {
        acc.push(Category::GoalsInfo, "nocturne_trigger", "Classic Nocturne trigger", 5);
    }
    if text(s, "prelude_trigger") == "classic" {
        acc.push(Category::GoalsInfo, "prelude_trigger", "Classic Prelude trigger", 3);
    }

    let info_base: i32 = (pool_tenths / 3).min(50);
    acc.push(Category::GoalsInfo, "scouting_uncertainty", "Un-hinted pool uncertainty", info_base);

    if flag(s, "gossip_hints") {
        acc.push(Category::GoalsInfo, "gossip_hints", "Gossip Stone hints", -20);
    }
    let misc_cnt: i32 = items(s, "misc_hints").len() as i32;
    if misc_cnt > 0 {
        acc.push(Category::GoalsInfo, "misc_hints", "Misc hints", -(misc_cnt * 3));
    }
    if flag(s, "prize_text") {
        acc.push(Category::GoalsInfo, "prize_text", "Quest prize text", -5);
        if flag(s, "prize_reveal") {
            acc.push(Category::GoalsInfo, "prize_reveal", "Named prize spoilers", -10);
        }
    }
    if flag(s, "scrub_hint_text")
        && text(s, "shuffle_rewards") == "supported"
        && (flag(s, "shuffle_scrubs_a") || flag(s, "shuffle_scrubs_b"))
    {
        acc.push(Category::GoalsInfo, "scrub_hint_text", "Scrub offer hints", -3);
    }
    if flag(s, "chests_match_contents") && text(s, "shuffle_chests") != "off" {
        acc.push(Category::GoalsInfo, "chests_match_contents", "Chest appearance matches contents", -15);
    }
}

fn collect_unsupported(s: &Settings) -> Vec<String> {
    let mut bad: Vec<String> = Vec::new();
    let def: Settings = Settings::default();
    if text(s, "shuffle_scrubs") != "off" {
        bad.push("shuffle_scrubs".to_string());
    }
    if text(s, "shuffle_hideoutkeys") != "vanilla" {
        bad.push("shuffle_hideoutkeys".to_string());
    }
    if matches!(text(s, "shuffle_entrances"), "overworld" | "everything") {
        bad.push("shuffle_entrances".to_string());
    }
    if text(s, "zora_fountain") == "adult" {
        bad.push("zora_fountain".to_string());
    }
    if matches!(text(s, "bridge"), "stones" | "tokens" | "hearts") {
        bad.push("bridge".to_string());
    }
    if matches!(
        text(s, "shuffle_ganon_bosskey"),
        "stones" | "medallions" | "dungeons" | "tokens" | "hearts"
    ) {
        bad.push("shuffle_ganon_bosskey".to_string());
    }
    for st in &schema().settings {
        let st_ref: &Setting = st;
        if unsupported::not_yet(&st_ref.id) && s.get(&st_ref.id) != def.get(&st_ref.id) {
            bad.push(st_ref.id.clone());
        }
    }
    bad.sort();
    bad.dedup();
    bad
}

fn round_tenths(tenths: i32) -> u32 {
    if tenths <= 0 {
        return 0;
    }
    ((tenths + 5) / 10) as u32
}

pub(crate) fn compute(raw: &Settings) -> EntropyScore {
    let mut norm: Settings = raw.clone();
    norm.normalize();

    let prog_list: &[String] = items(&norm, "progression_places");
    let prog: BS<&str> = prog_list.iter().map(String::as_str).collect();
    let mut acc: Acc = Acc::new();

    score_pool(&norm, &prog, &mut acc);
    score_keys(&norm, &prog, &mut acc);
    score_topology(&norm, &mut acc);

    let pool_pts: i32 = acc.totals[Category::Pool.index()].max(0);
    let keys_pts: i32 = acc.totals[Category::Keys.index()].max(0);
    let topo_pts: i32 = acc.totals[Category::Topology.index()].max(0);
    let is_randomized: bool = pool_pts > 0 || keys_pts > 0 || topo_pts > 0;

    if is_randomized {
        score_gating(&norm, &mut acc);
        score_goals_info(&norm, pool_pts, &mut acc);
    }

    let cats: [CategoryScore; 5] = Category::ALL.map(|cat: Category| CategoryScore {
        category: cat,
        id: cat.id(),
        label: cat.label(),
        points: round_tenths(acc.totals[cat.index()]),
    });
    let total: u32 = cats.iter().map(|c: &CategoryScore| c.points).sum();
    let unsupported_ids: Vec<String> = collect_unsupported(&norm);

    EntropyScore {
        total,
        tier: super::tier_for(total),
        categories: cats,
        factors: acc.factors,
        unsupported: unsupported_ids,
    }
}
