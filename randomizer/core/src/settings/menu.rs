
use std::collections::BTreeSet as Set;

use super::model::Schema;
use crate::json::Json;

pub struct Section {
    pub label: &'static str,
    pub ids: &'static [&'static str],
}

pub struct Page {
    pub id: &'static str,
    pub label: &'static str,
    pub heading: &'static str,
    pub sections: &'static [Section],
}

const fn sec(label: &'static str, ids: &'static [&'static str]) -> Section {
    Section { label, ids }
}

pub enum Entry {
    View(&'static View),
    Plain(&'static str),
    Hidden(&'static str),
}

pub struct View {
    pub id: &'static str,
    pub label: &'static str,
    pub tip: &'static str,
    pub kind: Kind,
    pub opts: &'static [Opt],
}

pub enum Kind {
    Pick,
    Check,
    Steps(i64, i64),
    Number(i64, i64, bool),
}

pub struct Opt {
    pub label: &'static str,
    pub ours: &'static str,
    pub live: bool,
    pub needs: &'static str,
}

const fn yes(label: &'static str, ours: &'static str) -> Opt {
    Opt { label, ours, live: true, needs: "" }
}

const fn needs(label: &'static str, ours: &'static str, on: &'static str) -> Opt {
    Opt { label, ours, live: true, needs: on }
}

const BIG_POE: View = View {
    id: "big_poe_one",
    label: "Big Poe Target Count",
    tip: "How many Big Poes the Poe Collector demands before parting with his treasure.",
    kind: Kind::Steps(1, 5),
    opts: &[yes("1", "true"), yes("5", "false")],
};

const PLANT_BEANS: View = View {
    id: "plant_beans",
    label: "Pre-Planted Magic Beans",
    tip: "Every soft soil patch across Hyrule already blooms with grown bean platforms for Adult Link. Magic Beans are removed from the item pool.",
    kind: Kind::Check,
    opts: &[yes("Off", "false"), yes("On", "true")],
};

const EPONA: View = View {
    id: "skip_epona_race",
    label: "Skip Epona Race",
    tip: "Playing Epona's Song is enough to summon your faithful steed — no need to race Ingo at Lon Lon Ranch.",
    kind: Kind::Check,
    opts: &[yes("Don't Skip", "false"), yes("Skip", "true")],
};

const RAINBOW_BRIDGE: View = View {
    id: "bridge",
    label: "Rainbow Bridge",
    tip: RAINBOW_BRIDGE_TIP,
    kind: Kind::Pick,
    opts: &[
        yes("Vanilla", "vanilla"),
        yes("Medallions", "medallions"),
        yes("Dungeon Rewards", "dungeons"),
    ],
};

const GANON_BK: View = View {
    id: "shuffle_ganon_bosskey",
    label: "Ganon's Boss Key",
    tip: "Where the Boss Key to Ganon's Tower hides.\n\nVanilla - Its usual sanctuary.\n\nOwn Dungeon - Inside Ganon's Castle.\n\nStart With - Already in your pouch.\n\nAny Dungeon - Sealed inside any dungeon.\n\nOverworld - Hidden outside dungeons.\n\nAnywhere - Anywhere in Hyrule.\n\nLACS - Dungeon Rewards - Princess Zelda bestows it in the Light Arrows Cutscene once you hold enough Stones and Medallions.\n\nLACS - Medallions - Bestowed by Zelda once you hold enough Medallions.\n\nSame Region - Within Ganon's Castle or a neighboring land.",
    kind: Kind::Pick,
    opts: &[
        yes("Vanilla", "vanilla"),
        yes("Own Dungeon", "dungeon"),
        yes("Start With", "remove"),
        yes("Any Dungeon", "any_dungeon"),
        yes("Overworld", "overworld"),
        yes("Anywhere", "keysanity"),
        yes("LACS - Dungeon Rewards", "lacs_dungeons"),
        yes("LACS - Medallions", "lacs_medallions"),
        yes("Same Region", "regional"),
    ],
};

const FOREST: View = View {
    id: "open_forest",
    label: "Kokiri Forest",
    tip: "Open - Mido stands aside and both the forest exit and Great Deku Tree are open.\n\nClosed - The forest opens through the tale.\n\nSkip Zelda Meeting requires Kokiri Forest to be Open.",
    kind: Kind::Pick,
    opts: &[yes("Open", "open"), needs("Closed", "closed", "!skip_child_zelda")],
};

const GV_BRIDGE: View = View {
    id: "gerudo_bridge_open",
    label: "Gerudo Valley Bridge",
    tip: "Vanilla - The valley bridge lies broken until the carpenters are freed.\n\nRepaired - The bridge stands whole from the very start.",
    kind: Kind::Pick,
    opts: &[yes("Vanilla", "false"), yes("Repaired", "true")],
};

const DOOR_OF_TIME: View = View {
    id: "door_of_time_condition",
    label: "Door of Time",
    tip: "What opens the sacred Door of Time.\n\nClosed - Vanilla - Clear Dodongo's Cavern and Jabu-Jabu's Belly.\n\nClosed - Classic - Gather all three Spiritual Stones.\n\nClosed - Song Only - Play the Song of Time at the altar.\n\nOpen - The door stands open from the dawn of your quest.",
    kind: Kind::Pick,
    opts: &[
        yes("Closed - Vanilla", "vanilla"),
        yes("Closed - Classic", "stones"),
        yes("Closed - Song Only", "song"),
        yes("Open", "open"),
    ],
};

const ZORAS_FOUNTAIN: View = View {
    id: "zora_fountain",
    label: "Zora's Fountain",
    tip: "Closed - Present Ruto's Letter to King Zora as a child so he shifts aside.\n\nOpen - King Zora has already moved aside, granting passage to the Fountain.",
    kind: Kind::Pick,
    opts: &[yes("Closed", "closed"), yes("Open", "open")],
};

const JABU: View = View {
    id: "jabu_open",
    label: "Jabu-Jabu's Belly",
    tip: "Closed - Offer Lord Jabu-Jabu a fish to enter.\n\nOpen - Lord Jabu-Jabu's jaws already yawn wide.",
    kind: Kind::Pick,
    opts: &[yes("Closed", "false"), yes("Open", "true")],
};

const CARPENTERS: View = View {
    id: "gerudo_fortress",
    label: "Fortress Carpenters",
    tip: "How many carpenters await rescue in Gerudo Fortress.\n\nNormal - Rescue all four.\n\nFast - Rescue just one; freeing him yields the Membership Card check.\n\nOpen - Start with the Membership Card; its check waits at the first jail cell.",
    kind: Kind::Pick,
    opts: &[
        yes("Normal", "normal"),
        yes("Fast", "fast"),
        yes("Open", "open"),
    ],
};

const TRIAL_COUNT: View = View {
    id: "trials",
    label: "Ganon's Trials",
    tip: "How many of the six barriers in Ganon's Castle must be dispelled. Set to 0 to dispel the barrier from the start.",
    kind: Kind::Number(0, 6, true),
    opts: &[],
};

const DUNGEON_ENTRANCES: View = View {
    id: "shuffle_entrances",
    label: "Shuffle Dungeon Entrances",
    tip: "Scramble the doorways of eleven dungeons, including Bottom of the Well, Ice Cavern, and Gerudo Training Ground. Stepping into a blue warp returns you to the doorway you entered.",
    kind: Kind::Pick,
    opts: &[yes("Off", "off"), yes("On", "dungeons")],
};

const RAINBOW_BRIDGE_TIP: &str = "What conjures the Rainbow Bridge to Ganon's Castle.\n\nVanilla - Shadow Medallion, Spirit Medallion, and Light Arrows.\n\nMedallions - A chosen count of Sage Medallions.\n\nDungeon Rewards - A chosen count of Spiritual Stones and Medallions combined.";


const MAPS: View = View {
    id: "shuffle_mapcompass",
    label: "Maps & Compasses",
    tip: "Start With - Begin holding every Map and Compass.\n\nVanilla - Kept in their original chests.\n\nOwn Dungeon - Hidden within their own dungeon.\n\nAny Dungeon - Hidden in any dungeon across Hyrule.\n\nAnywhere - Scattered anywhere in the realm.\n\nSame Region - In their dungeon or a neighboring area.",
    kind: Kind::Pick,
    opts: &[
        yes("Start With", "startwith"),
        yes("Vanilla", "vanilla"),
        yes("Own Dungeon", "dungeon"),
        yes("Any Dungeon", "any_dungeon"),
        yes("Anywhere", "keysanity"),
        yes("Same Region", "regional"),
    ],
};

const SMALL_KEYS: View = View {
    id: "shuffle_smallkeys",
    label: "Small Key Shuffle",
    tip: "Vanilla - Kept in their usual chests.\n\nOwn Dungeon - Shuffled within their own dungeon.\n\nAny Dungeon - Found inside any dungeon.\n\nAnywhere - Scattered anywhere in Hyrule.\n\nRoaming keys are tinted by the temple they unlock.",
    kind: Kind::Pick,
    opts: &[
        yes("Vanilla", "vanilla"),
        yes("Own Dungeon", "dungeon"),
        yes("Any Dungeon", "any_dungeon"),
        yes("Anywhere", "keysanity"),
    ],
};

const BOSS_KEYS: View = View {
    id: "shuffle_bosskeys",
    label: "Boss Key Shuffle",
    tip: "Start With - Begin holding every Boss Key.\n\nVanilla - Kept in their original chests.\n\nOwn Dungeon - Shuffled within their own dungeon.\n\nAny Dungeon - Found inside any dungeon.\n\nOverworld - Hidden outside dungeons.\n\nAnywhere - Scattered anywhere in Hyrule.\n\nSame Region - In their dungeon or a nearby land.",
    kind: Kind::Pick,
    opts: &[
        yes("Start With", "remove"),
        yes("Vanilla", "vanilla"),
        yes("Own Dungeon", "dungeon"),
        yes("Any Dungeon", "any_dungeon"),
        yes("Overworld", "overworld"),
        yes("Anywhere", "keysanity"),
        yes("Same Region", "regional"),
    ],
};

const DUNGEON_REWARDS: View = View {
    id: "shuffle_dungeon_rewards",
    label: "Dungeon Rewards",
    tip: "Where the three Spiritual Stones and six Medallions rest.\n\nVanilla - Each boss and Rauru grant their usual relic.\n\nEnd of Dungeons - Shuffled among the bosses and Rauru.\n\nAnywhere - Scattered across all of Hyrule; bosses and Rauru hold any treasure.",
    kind: Kind::Pick,
    opts: &[yes("Vanilla", "vanilla"), yes("End of Dungeons", "dungeons"), yes("Anywhere", "anywhere")],
};

pub struct PortSection {
    pub label: &'static str,
    pub entries: &'static [Entry],
}

pub struct PortPage {
    pub id: &'static str,
    pub label: &'static str,
    pub sections: &'static [PortSection],
}

const fn port(label: &'static str, entries: &'static [Entry]) -> PortSection {
    PortSection { label, entries }
}

pub const SOH_PORT: &str = "SOH Port";

pub const PORT: &[PortPage] = &[];

pub const MOVED: &[(&str, &[PortSection])] = &[
    ("win", &[LOGIC, WIN_CONDITION]),
    ("world", &[CHILD_GATES, REGION_ACCESS]),
    ("locations", LOCATIONS_TAB),
    ("dungeon", DUNGEONS_TAB),
];

/// A warning shown at the top of a page, above its settings.
pub const WARNINGS: &[(&str, &str)] = &[("difficulty", UNSTABLE)];

pub const UNSTABLE: &str = "Tread carefully, Hero — these untamed relics may weave an unbeatable fate or curious anomalies across Hyrule.";

pub const HIDDEN: &[&str] = &["navi_return", "enemy_sizes", "enemy_sizes_health"];

const LOGIC: PortSection = port(
                "Logic Rules",
                &[
                    Entry::Hidden("logic_rules"),
                    Entry::Hidden("starting_age"),
                    Entry::Plain(crate::full_wallet::SETTING),
                    Entry::View(&PLANT_BEANS),
                    Entry::View(&EPONA),
                    Entry::Plain("night_skulls_suns_song"),
                    Entry::Hidden("bombchus_in_logic"),
                    Entry::Plain("nocturne_trigger"),
                    Entry::Plain("prelude_trigger"),
                ],
            );

const WIN_CONDITION: PortSection = port(
                "Ganon's Castle & Goal",
                &[
                    Entry::Hidden("triforce_hunt"),
                    Entry::Hidden("triforce_count_per_world"),
                    Entry::Hidden("triforce_goal_per_world"),
                    Entry::View(&RAINBOW_BRIDGE),
                    Entry::Plain("bridge_rewards"),
                    Entry::Plain("bridge_medallions"),
                    Entry::Hidden("bridge_stones"),
                    Entry::Hidden("bridge_tokens"),
                    Entry::Hidden("bridge_hearts"),
                    Entry::Hidden("skip_ganon_trials"),
                    Entry::View(&TRIAL_COUNT),
                    Entry::View(&GANON_BK),
                    Entry::Plain("lacs_rewards"),
                    Entry::Plain("lacs_medallions"),
                    Entry::Hidden("ganon_bosskey_stones"),
                    Entry::Hidden("ganon_bosskey_medallions"),
                    Entry::Hidden("ganon_bosskey_rewards"),
                    Entry::Hidden("ganon_bosskey_tokens"),
                    Entry::Hidden("ganon_bosskey_hearts"),
                ],
            );

const CHILD_GATES: PortSection = port(
                "Child & Temple Gates",
                &[
                    Entry::View(&FOREST),
                    Entry::Plain("skip_child_zelda"),
                    Entry::Plain("open_kakariko"),
                    Entry::View(&DOOR_OF_TIME),
                    Entry::Plain("door_of_time_escape"),
                    Entry::Plain("door_of_time_song"),
                    Entry::Hidden("open_door_of_time"),
                    // Always on now (open_world::read); kept for old settings strings.
                    Entry::Hidden("time_always_passes"),
                ],
            );

const REGION_ACCESS: PortSection = port(
                "Regions & Entrances",
                &[
                    Entry::View(&ZORAS_FOUNTAIN),
                    Entry::View(&JABU),
                    Entry::View(&CARPENTERS),
                    Entry::View(&GV_BRIDGE),
                    Entry::View(&DUNGEON_ENTRANCES),
                ],
            );

const DUNGEONS_TAB: &[PortSection] = &[
            port(
                "Dungeon Items & Puzzles",
                &[
                    Entry::View(&MAPS),
                    Entry::View(&SMALL_KEYS),
                    Entry::View(&BOSS_KEYS),
                    Entry::View(&DUNGEON_REWARDS),
                    Entry::Plain("shuffle_silver_rupees"),
                    Entry::Hidden("shuffle_hideoutkeys"),
                ],
            ),
        ];

const FREESTANDING: View = View {
    id: "shuffle_freestanding_items",
    label: "Freestanding Items",
    tip: "Treasures resting in the open. Pieces of Heart are always shuffled.\n\nOff - Only Pieces of Heart.\n\nEverywhere - All freestanding rupees, hearts, and pickups across Hyrule.",
    kind: Kind::Pick,
    opts: &[yes("Off", "off"), yes("Everywhere", "all")],
};

const SKULLTULAS: View = View {
    id: "shuffle_skulltulas",
    label: "Gold Skulltulas",
    tip: "Off - Gold Skulltulas drop their usual tokens.\n\nEverywhere - Every Gold Skulltula drops a randomized treasure.",
    kind: Kind::Pick,
    opts: &[yes("Off", "off"), yes("Everywhere", "matched")],
};

const COWS: View = View {
    id: "shuffle_cows",
    label: "Shuffle Cows",
    tip: "Each of Hyrule's eight cows offers a surprise treasure the first time you play Epona's Song to it. Lon Lon Milk still flows freely.",
    kind: Kind::Check,
    opts: &[yes("Off", "false"), yes("On", "true")],
};

const SCRUBS: View = View {
    id: "shuffle_scrubs_a",
    label: "Shuffle Scrubs",
    tip: "Off - Only the Hyrule Field grotto scrub is shuffled.\n\nOne-Time Sales - Also shuffles the Death Mountain Crater scrub and the two Lost Woods upgrade scrubs.",
    kind: Kind::Pick,
    opts: &[yes("Off", "false"), yes("One-Time Sales", "true")],
};

const SCRUB_PRICES: View = View {
    id: "scrub_prices",
    label: "Scrub Prices",
    tip: "Vanilla - Their usual asking price.\n\nCheap Balanced - 0 to 95 rupees.\n\nFixed - Every shuffled scrub asks the rupee price set below.",
    kind: Kind::Pick,
    opts: &[
        yes("Vanilla", "vanilla"),
        yes("Cheap Balanced", "cheap"),
        yes("Fixed", "fixed"),
    ],
};

const SCRUB_FIXED: View = View {
    id: "scrub_price_fixed",
    label: "Scrub Fixed Price",
    tip: "Rupees charged by every shuffled Business Scrub when Scrub Prices is Fixed.",
    kind: Kind::Number(0, 99, true),
    opts: &[],
};

const MERCHANT_PRICES: View = View {
    id: "merchant_prices",
    label: "Merchant Prices",
    tip: "Vanilla - Their usual price.\n\nCheap Balanced - 0 to 95 rupees.\n\nFixed - Every shuffled merchant charges the rupee price set below.",
    kind: Kind::Pick,
    opts: &[
        yes("Vanilla", "vanilla"),
        yes("Cheap Balanced", "cheap"),
        yes("Fixed", "fixed"),
    ],
};

const MERCHANT_FIXED: View = View {
    id: "merchant_price_fixed",
    label: "Merchant Fixed Price",
    tip: "Rupees charged by every shuffled merchant when Merchant Prices is Fixed.",
    kind: Kind::Number(0, 99, true),
    opts: &[],
};

const FAIRY_PRICES: View = View {
    id: "fairy_prices",
    label: "Great Fairy Offerings",
    tip: "What offerings the Great Fairies ask at their fountains.\n\nVanilla - Their traditional tribute.\n\nCheap Balanced - 0 to 95 rupees.\n\nFixed - Every Great Fairy asks the rupee offering set below.",
    kind: Kind::Pick,
    opts: &[
        yes("Vanilla", "vanilla"),
        yes("Cheap Balanced", "cheap"),
        yes("Fixed", "fixed"),
    ],
};

const FAIRY_FIXED: View = View {
    id: "fairy_price_fixed",
    label: "Great Fairy Fixed Offering",
    tip: "Rupees asked by every Great Fairy when Great Fairy Offerings is Fixed.",
    kind: Kind::Number(0, 99, true),
    opts: &[],
};

const MERCHANTS: View = View {
    id: "shuffle_merchants",
    label: "Shuffle Merchants",
    tip: "Which traveling merchants stock randomized wares.\n\nBean Merchant Only - The Zora's River Bean Salesman (requires Pre-Planted Magic Beans).\n\nAll But Beans - Medigoron in Goron City.\n\nAll - Both Medigoron and the Bean Salesman.",
    kind: Kind::Pick,
    opts: &[
        yes("Off", "off"),
        needs("Bean Merchant Only", "beans", "plant_beans"),
        yes("All But Beans", "no_beans"),
        needs("All", "all", "plant_beans"),
    ],
};

const SHOPSANITY: View = View {
    id: "shuffle_shops",
    label: "Shopsanity",
    tip: "Off - Shops sell their usual supplies.\n\n0 Items - Shop shelves are shuffled among Hyrule's merchants.\n\n1-4 Items - Adds 1 to 4 special one-time treasures per shop.\n\nRandom - Adds 0 to 4 special treasures per shop.",
    kind: Kind::Pick,
    opts: &[
        yes("Off", "off"),
        yes("0 Items", "shuffle"),
        yes("1 Item", "deals_1"),
        yes("2 Items", "deals_2"),
        yes("3 Items", "deals_3"),
        yes("4 Items", "deals_4"),
        yes("Random", "random"),
    ],
};

const SHOPSANITY_PRICES: View = View {
    id: "shopsanity_prices",
    label: "Shopsanity Prices",
    tip: "What special shop deals cost.\n\nAffordable - 10 rupees each.\n\nCheap - Up to 95 rupees.\n\nAdult Wallet - Up to 500 rupees.\n\nGiant's Wallet - Up to 995 rupees.",
    kind: Kind::Pick,
    opts: &[yes("Affordable", "affordable"), yes("Cheap", "cheap"), yes("Adult Wallet", "adult"), yes("Giant's Wallet", "giant")],
};

const LOCATIONS_TAB: &[PortSection] = &[
    port(
        "Chests",
        &[
            Entry::Hidden("shuffle_chests"),
            Entry::Hidden("shuffle_boss_hearts"),
            Entry::Hidden("shuffle_cows_other"),
            Entry::Hidden("shuffle_rewards"),
            Entry::Hidden("shuffle_rewards_extra"),
            Entry::Hidden("shuffle_scrubs"),
            Entry::Hidden("shuffle_scrubs_b"),
        ],
    ),
    port(
        "Items",
        &[
            Entry::Plain("shuffle_songs"),
            Entry::Plain("song_harp_colors"),
            Entry::Plain("shuffle_ocarinas"),
            Entry::Plain("shuffle_kokiri_sword"),
            Entry::Plain("shuffle_gerudo_card"),
            Entry::View(&SKULLTULAS),
            Entry::View(&FREESTANDING),
            Entry::Plain(crate::frost::SETTING),
            Entry::Plain(crate::frost::COUNT),
        ],
    ),
    port(
        "Shops",
        &[
            Entry::View(&SHOPSANITY),
            Entry::View(&SHOPSANITY_PRICES),
            Entry::View(&SCRUBS),
            Entry::View(&SCRUB_PRICES),
            Entry::View(&SCRUB_FIXED),
            Entry::View(&MERCHANTS),
            Entry::View(&MERCHANT_PRICES),
            Entry::View(&MERCHANT_FIXED),
            Entry::View(&FAIRY_PRICES),
            Entry::View(&FAIRY_FIXED),
        ],
    ),
    port(
        "Rewards",
        &[
            Entry::Plain("shuffle_treasure_reward"),
            Entry::Plain("shuffle_potion_shop"),
            Entry::Plain("shuffle_weird_egg"),
            Entry::Plain("adult_trade_shuffle"),
            Entry::View(&COWS),
            Entry::Plain("shuffle_frog_songs"),
            Entry::Plain("shuffle_frog_bug_heart"),
            Entry::View(&BIG_POE),
        ],
    ),
    port(
        "Sanities",
        &[
            Entry::Plain("shuffle_pots"),
            Entry::Plain("shuffle_crates"),
            Entry::Plain("shuffle_rocks"),
            Entry::Plain("shuffle_grass"),
            Entry::Plain("shuffle_beehives"),
        ],
    ),
];

pub const RANDOMIZER: &str = "Randomizer";
pub const GAMEPLAY: &str = "Gameplay";
pub const IN_DEV: &str = "In Dev";
pub const DEBUG: &str = "Debug";

pub const MENU: &[Page] = &[
    Page { id: "win", label: "Logic / Goal", heading: RANDOMIZER, sections: &[] },
    Page {
        id: "world",
        label: "World",
        heading: RANDOMIZER,
        sections: &[],
    },
    Page {
        id: "dungeon",
        label: "Dungeons",
        heading: RANDOMIZER,
        sections: &[],
    },
    Page {
        id: "locations",
        label: "Shuffle",
        heading: RANDOMIZER,
        sections: &[],
    },
    Page {
        id: "npcs",
        label: "NPCs and rewards",
        heading: RANDOMIZER,
        sections: &[
        ],
    },
    Page {
        id: "starting",
        label: "Starting inventory",
        heading: RANDOMIZER,
        sections: &[sec("Start", &["starting_hearts", "start_reward"]), sec("Songs", &["starting_songs"]), sec("Items", &["starting_items"])],
    },
    Page { id: "excluded", label: "Excluded locations", heading: RANDOMIZER, sections: &[sec("Excluded locations", &["disabled_locations"])] },
    Page {
        id: "timesavers",
        label: "Quality of life",
        heading: GAMEPLAY,
        sections: &[
            sec("Cutscenes & Text", &["skip_intro", "skip_cutscenes", "skip_story_scenes", "faster_chests", "skip_first_pickup_text", "skip_area_intros"]),
            sec("Quests & Dungeons", &["skip_mask_quest", "anju_one_cucco", "skulls_by_day", "free_scarecrow", "deku_bridge_safe", "skip_tower_escape"]),
            sec("Movement & World", &["owl_warps", "faster_blocks", "early_beds", "navi_return", "bunny_hood", "disable_low_health_warnings"]),
        ],
    },
    Page { id: "hints", label: "Hints", heading: GAMEPLAY, sections: &[sec("Hints", &["gossip_hints", "chests_match_contents", "misc_hints", "scrub_hint_text"])] },
    Page {
        id: "difficulty",
        label: "Difficulty",
        heading: GAMEPLAY,
        sections: &[
            sec("Enemies & Combat", &["enemy_health", "enemy_damage", "damage_taken", "enemy_speed", "enemy_regen", "enemy_backup", "more_enemies", "enemies_respawn_sooner"]),
            sec("Chaos & Bosses", &["enemy_randomizer", "enemy_sizes", "enemy_sizes_health", "enemy_gates", "volvagia_roams", "boss_minibosses", "boss_minions"]),
            sec("Player & Scarcity", &["no_z_targeting", "lose_heart_on_death", "random_fuses", "no_heart_drops", "no_ammo_drops", "no_gossip_fairies", "no_bottles_in_combat", "no_dupe_items", "fairy_helps_enemies"]),
            sec("Hazards & Minigames", &["cucco_revenge", "fireball_storms", "shorter_timers", "unbreakable_bowling_grass", "harder_talon_cuccos"]),
        ],
    },
    Page { id: "cosmetics", label: "Cosmetics", heading: GAMEPLAY, sections: &[sec("World Extras", &["mega_like_likes"])] },
    Page { id: "debug", label: "Debug", heading: DEBUG, sections: &[sec("Developer Tools", &["debug_location_names", "enemy_spawn_combo"])] },
];

pub fn problems(sch: &Schema) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut placed: Set<&str> = Set::new();
    let mut pages: Set<&str> = Set::new();
    let moved = MOVED.iter().flat_map(|(_, t)| t.iter());
    for p in PORT {
        if !pages.insert(p.id) {
            out.push(format!("menu page {} is listed twice", p.id));
        }
    }
    for s in PORT.iter().flat_map(|p| p.sections.iter()).chain(moved) {
        {
            for e in s.entries {
                let id: &str = match e {
                    Entry::View(v) => v.id,
                    Entry::Hidden(id) | Entry::Plain(id) => id,
                };
                if !placed.insert(id) {
                    out.push(format!("setting {id} is placed in the menu more than once"));
                }
            }
        }
    }
    for p in MENU {
        if !pages.insert(p.id) {
            out.push(format!("menu page {} is listed twice", p.id));
        }
        for s in p.sections {
            for id in s.ids {
                if !placed.insert(id) {
                    out.push(format!("setting {id} is placed in the menu more than once"));
                }
            }
        }
    }
    for s in &sch.settings {
        if !placed.contains(s.id.as_str()) {
            out.push(format!("setting {} has no place in the settings menu (settings/menu.rs)", s.id));
        }
    }
    out
}

pub fn menu_json(sch: &Schema) -> Json {
    let have: Set<&str> = sch.settings.iter().map(|s| s.id.as_str()).collect();
    let mut placed: Set<&str> = Set::new();
    let mut out: Vec<Json> = Vec::new();
    for p in PORT {
        let secs: Vec<Json> = port_secs(p.sections, &have, &mut placed);
        out.push(page_json(p.id, p.label, SOH_PORT, secs));
    }
    for p in MENU {
        let mut secs: Vec<Json> = match MOVED.iter().find(|(id, _)| *id == p.id) {
            Some((_, tab)) => port_secs(tab, &have, &mut placed),
            None => Vec::new(),
        };
        for s in p.sections {
            let all: Vec<&str> = s.ids.iter().copied().filter(|x| have.contains(x) && placed.insert(x)).collect();
            let (hidden, ids): (Vec<&str>, Vec<&str>) = all.into_iter().partition(|x| HIDDEN.contains(x));
            if !ids.is_empty() {
                let j: Json = Json::obj().with("label", s.label.into()).with("ids", Json::strs(ids.into_iter()));
                secs.push(if hidden.is_empty() { j } else { j.with("hidden", Json::strs(hidden.into_iter())) });
            }
        }
        if !secs.is_empty() {
            out.push(page_json(p.id, p.label, p.heading, secs));
        }
    }
    let left: Vec<&str> = sch.settings.iter().map(|s| s.id.as_str()).filter(|x| !placed.contains(x)).collect();
    if !left.is_empty() {
        let sec: Json = Json::obj().with("label", "Not placed yet".into()).with("ids", Json::strs(left.into_iter()));
        out.push(page_json("other", "Unsorted", IN_DEV, vec![sec]));
    }
    Json::Arr(out)
}

fn port_secs<'a>(sections: &'a [PortSection], have: &Set<&str>, placed: &mut Set<&'a str>) -> Vec<Json> {
    let mut secs: Vec<Json> = Vec::new();
    for s in sections {
        let mut ids: Vec<&str> = Vec::new();
        let mut hidden: Vec<&str> = Vec::new();
        let mut items: Vec<Json> = Vec::new();
        for e in s.entries {
            match e {
                Entry::View(v) if have.contains(v.id) && placed.insert(v.id) => {
                    ids.push(v.id);
                    items.push(Json::obj().with("id", v.id.into()).with("view", view_json(v)));
                }
                Entry::Hidden(id) if have.contains(id) && placed.insert(id) => hidden.push(id),
                Entry::Plain(id) if have.contains(id) && placed.insert(id) => {
                    ids.push(id);
                    items.push(Json::obj().with("id", (*id).into()));
                }
                Entry::View(_) | Entry::Hidden(_) | Entry::Plain(_) => {}
            }
        }
        if !items.is_empty() || !hidden.is_empty() {
            secs.push(
                Json::obj()
                    .with("label", s.label.into())
                    .with("ids", Json::strs(ids.into_iter()))
                    .with("hidden", Json::strs(hidden.into_iter()))
                    .with("items", Json::Arr(items)),
            );
        }
    }
    secs
}

fn view_json(v: &View) -> Json {
    let opts: Vec<Json> =
        v.opts.iter().map(|o| Json::obj().with("label", o.label.into()).with("ours", o.ours.into()).with("live", o.live.into()).with("needs", o.needs.into())).collect();
    let j: Json = Json::obj().with("label", v.label.into()).with("tip", v.tip.into()).with("opts", Json::Arr(opts));
    match v.kind {
        Kind::Pick => j.with("kind", "pick".into()),
        Kind::Check => j.with("kind", "check".into()),
        Kind::Steps(min, max) => j.with("kind", "steps".into()).with("min", min.into()).with("max", max.into()),
        Kind::Number(min, max, live) => j.with("kind", "number".into()).with("min", min.into()).with("max", max.into()).with("live", live.into()),
    }
}

fn page_json(id: &str, label: &str, heading: &str, secs: Vec<Json>) -> Json {
    let j: Json = Json::obj().with("id", id.into()).with("label", label.into()).with("heading", heading.into()).with("sections", Json::Arr(secs));
    match WARNINGS.iter().find(|(p, _)| *p == id) {
        Some((_, w)) => j.with("warning", (*w).into()),
        None => j,
    }
}

#[cfg(test)]
mod tests {
    use super::super::schema;
    use super::*;

    #[test]
    fn every_setting_has_exactly_one_place_in_the_menu() {
        assert_eq!(problems(schema()), Vec::<String>::new());
    }

    #[test]
    fn exported_menu_lists_each_setting_once_and_skips_unknown_ids() {
        let sch: &Schema = schema();
        let j: Json = menu_json(sch);
        let mut seen: Vec<String> = Vec::new();
        for p in j.as_arr().unwrap() {
            for s in p.get("sections").and_then(|x| x.as_arr()).unwrap() {
                for id in s.get("ids").and_then(|x| x.as_arr()).unwrap() {
                    seen.push(id.as_str().unwrap().to_string());
                }
                for id in s.get("hidden").and_then(|x| x.as_arr()).map(|a| a.to_vec()).unwrap_or_default() {
                    seen.push(id.as_str().unwrap().to_string());
                }
            }
        }
        let mut want: Vec<String> = sch.settings.iter().map(|s| s.id.clone()).collect();
        seen.sort();
        want.sort();
        assert_eq!(seen, want);
    }

    #[test]
    fn the_sanities_sit_on_the_locations_page_with_no_experimental_tab() {
        let j: Json = menu_json(schema());
        assert!(j.as_arr().unwrap().iter().all(|p| p.get("id").and_then(|x| x.as_str()) != Some("experimental")));
        let p: &Json = j.as_arr().unwrap().iter().find(|p| p.get("id").and_then(|x| x.as_str()) == Some("locations")).unwrap();
        let san = p
            .get("sections")
            .and_then(|x| x.as_arr())
            .unwrap()
            .iter()
            .find(|s| s.get("label").and_then(|x| x.as_str()) == Some("Sanities"))
            .unwrap();
        let ids: Vec<&str> = san.get("ids").and_then(|x| x.as_arr()).unwrap().iter().map(|i| i.as_str().unwrap()).collect();
        assert_eq!(ids, vec!["shuffle_pots", "shuffle_crates", "shuffle_rocks", "shuffle_grass", "shuffle_beehives"]);
    }

    #[test]
    fn every_soh_port_tab_is_exported_even_when_empty() {
        let j: Json = menu_json(schema());
        let port: Vec<&str> = j
            .as_arr()
            .unwrap()
            .iter()
            .filter(|p| p.get("heading").and_then(|x| x.as_str()) == Some(SOH_PORT))
            .map(|p| p.get("id").and_then(|x| x.as_str()).unwrap())
            .collect();
        assert_eq!(port, PORT.iter().map(|p| p.id).collect::<Vec<_>>());
    }
}
