import { same, clone } from "./rules.js";

// Mandatory enhancements woven into every Hyrule seed (cannot be turned off).
export const MANDATORY_LAWS = [
  {
    id: "navi_warp",
    icon: "spark",
    title: "Navi's Return Warp",
    tag: "Always Active",
    body: "Call Navi with the D-Pad anywhere safe to return to a dungeon's entrance, Kokiri Forest as Young Link, or the Temple of Time as Adult Link. Disabled inside boss arenas and while minigame timers run.",
  },
  {
    id: "time_passes",
    icon: "hourglass",
    title: "The Sun & Moon Always Turn",
    tag: "Always Active",
    body: "Day and night flow across Hyrule Field from the moment your quest begins — no need to meet Kaepora Gaebora or Princess Zelda first.",
  },
  {
    id: "gear_cycle",
    icon: "sword",
    title: "Swift Equipment Swaps",
    tag: "Always Active",
    body: "Boots and tunics swap swiftly without Link's sluggish hopping animation, keeping temple traversal crisp.",
  },
  {
    id: "story_skip",
    icon: "scroll",
    title: "Streamlined Tales & Item Fanfares",
    tag: "Always Active",
    body: "Long story interruptions (Saria's bridge farewell, Temple of Time intros, dungeon ending speeches) and drawn-out item-get fanfares are shortened automatically.",
  },
  {
    id: "swift_minigames",
    icon: "crown",
    title: "Generous Hyrule Trials",
    tag: "Always Active",
    body: "Any fish satisfies the Fishing Pond, Skull Kid's ocarina sessions fly by, Dampé grants his prize on your first victorious race, and his Heart Piece turns up on your first dig.",
  },
  {
    id: "softlock_guards",
    icon: "shield",
    title: "Sacred Anti-Softlock Wards",
    tag: "Always Active",
    body: "Bombchu Bowling opens without defeating King Dodongo, Fire & Water Temple key-lock safeguards stay in place, and Lake Hylia / Zora's River softlock traps are sealed.",
  },
];

// Settings that are explicitly experimental or only partly tested in Hyrule.
export const EXPERIMENTAL_IDS = {
  shuffle_pots: "Untested in Hyrule — uncollected drops vanish when you leave the room.",
  shuffle_crates: "Untested in Hyrule — uncollected drops vanish when you leave the room.",
  shuffle_rocks: "Untested in Hyrule — uncollected drops vanish when you leave the room.",
  shuffle_grass: "Untested in Hyrule — uncollected drops vanish when you leave the room.",
  shuffle_beehives: "Untested in Hyrule — uncollected drops vanish when you leave the room.",
  shuffle_entrances: "Experimental doorway magic — untested in full runs.",
  shuffle_shops: "Experimental merchant wares — lightly tested in game.",
  shuffle_silver_rupees: "Experimental silver rupee hunt — relies on shuffled chests & Navi's Return Warp.",
  shuffle_songs: "Experimental melody shuffle — lightly tested in game.",
  song_harp_colors: "Experimental harp tinting — untested in game.",
  shuffle_smallkeys: "Experimental roaming keys when moved outside their own dungeon.",
  shuffle_bosskeys: "Experimental roaming Boss Keys when moved outside their own dungeon.",
  gerudo_bridge_open: "Experimental bridge repair — untested in game.",
  plant_beans: "Experimental pre-planted bean patches — lightly tested in game.",
  skip_epona_race: "Experimental steed summons — lightly tested in game.",
  skip_mask_quest: "Experimental Happy Mask Shop shortcut — untested in game.",
  deku_bridge_safe: "Experimental Deku Tree carpentry — untested in game.",
  misc_hints: "Experimental character prophecies — rewritten in English across languages.",
  chests_match_contents: "Experimental chest sizing — untested in game.",
  fairy_prices: "Experimental Great Fairy offerings — untested in game.",
  nocturne_trigger: "Experimental Kakariko trigger — untested in game.",
  prelude_trigger: "Experimental Temple of Time trigger — untested in game.",
  volvagia_roams: "Work in progress — Volvagia prowling Hyrule Field is untested in game.",
  mega_like_likes: "Experimental giant Like Likes in Kokiri Forest — untested in game.",
  no_ammo_drops: "Experimental scarcity — untested in game.",
  enemies_respawn_sooner: "Experimental quick respawns — untested in game.",
  boss_minibosses: "Experimental boss reinforcements — only tested on Gohma & Phantom Ganon.",
  boss_minions: "Experimental boss minions — only tested on Gohma & Phantom Ganon.",
  shorter_timers: "Experimental shortened switches — eye switches untested.",
  enemy_speed: "Experimental haste — many foes ignore it so far.",
  enemy_randomizer: "Experimental monster swap — may create wild encounters.",
  merge: "Experimental Mod Merger — rebuild without merged mods if anything misbehaves.",
};

// Settings & features newly introduced in this overhaul / recent builds.
export const NEW_IDS = {
  start_random_things: "New — roll a mystery bundle of random items and songs at forge.",
  shuffle_pots: "New — pot checks woven into the Shuffle tab.",
  shuffle_crates: "New — crate checks woven into the Shuffle tab.",
  shuffle_rocks: "New — rock checks woven into the Shuffle tab.",
  shuffle_grass: "New — grass checks woven into the Shuffle tab.",
  shuffle_beehives: "New — Kakariko beehive checks.",
  shuffle_silver_rupees: "New — Silver Rupee puzzle chests.",
  fairy_prices: "New — Great Fairy rupee offering customization.",
  volvagia_roams: "New — Volvagia prowling Hyrule Field.",
  enemy_gates: "New — guarded enemy barriers along dungeon routes.",
  boss_minibosses: "New — miniboss reinforcements during boss fights.",
  boss_minions: "New — extra minions during boss fights.",
  mega_like_likes: "New — giant shield-hungry Like Likes in Kokiri Forest.",
  merge: "New — weave other mods together via Mod Merger.",
};

// Settings significantly upgraded in this UI overhaul.
export const UPDATED_IDS = {
  trials: "Updated — unified 0–6 slider with Random toggle (0 dispels the barrier).",
  open_forest: "Updated — now supports Random (Fate Decides).",
  skip_child_zelda: "Updated — now supports Random (Fate Decides).",
  open_kakariko: "Updated — now supports Random (Fate Decides).",
  door_of_time_condition: "Updated — now supports Random (Fate Decides).",
  zora_fountain: "Updated — now supports Random (Fate Decides).",
  jabu_open: "Updated — now supports Random (Fate Decides).",
  gerudo_fortress: "Updated — now supports Random (Fate Decides).",
  gerudo_bridge_open: "Updated — now supports Random (Fate Decides).",
  starting_songs: "Updated — now supports Random Songs mode and quick Roll.",
  starting_items: "Updated — now supports Random Items mode and quick Roll.",
  gossip_hints: "Updated — unified under the None / Random / All Hints slider.",
  disabled_locations: "Updated — now supports full area-name search (e.g. kokiri → KF).",
};

export function experimental_reason(s, val) {
  if (!s) return "";
  const id = s.id;
  if (id === "shuffle_ganon_bosskey") {
    if (val === "lacs_dungeons" || val === "lacs_medallions") {
      return "LACS Ganon's Boss Key triggers are experimental and untested in game.";
    }
    return "";
  }
  if (id === "shuffle_smallkeys" || id === "shuffle_bosskeys") {
    return val && val !== "vanilla" && val !== "dungeon" ? EXPERIMENTAL_IDS[id] : "";
  }
  if (id in EXPERIMENTAL_IDS) return EXPERIMENTAL_IDS[id];
  const tip = String(s.tip || "").toLowerCase();
  if (tip.includes("experimental") || tip.includes("untested") || tip.includes("work in progress")) {
    return "Experimental enchantment — still being tested across Hyrule.";
  }
  return "";
}

export function setting_flairs(s, val) {
  if (!s) return [];
  const out = [];
  const exp = experimental_reason(s, val);
  if (exp) out.push({ kind: "exp", label: "Experimental", tip: exp });
  if (s.id in NEW_IDS) out.push({ kind: "new", label: "New", tip: NEW_IDS[s.id] });
  else if (s.id in UPDATED_IDS) out.push({ kind: "upd", label: "Updated", tip: UPDATED_IDS[s.id] });
  return out;
}

// Every open/closed world gate & trial setting that supports a "Random" choice.
export const RANDOM_GATES = {
  open_forest: { kind: "choice", pool: ["open", "closed"], label: "Kokiri Forest" },
  skip_child_zelda: { kind: "toggle", pool: [false, true], label: "Skip Zelda Meeting" },
  open_kakariko: { kind: "choice", pool: ["open", "closed"], label: "Kakariko Gate" },
  door_of_time_condition: { kind: "choice", pool: ["vanilla", "stones", "song", "open"], label: "Door of Time" },
  zora_fountain: { kind: "choice", pool: ["closed", "open"], label: "Zora's Fountain" },
  jabu_open: { kind: "toggle", pool: [false, true], label: "Jabu-Jabu's Belly" },
  gerudo_fortress: { kind: "choice", pool: ["normal", "fast", "open"], label: "Fortress Carpenters" },
  gerudo_bridge_open: { kind: "toggle", pool: [false, true], label: "Gerudo Valley Bridge" },
  trials: { kind: "number", pool: [0, 1, 2, 3, 4, 5, 6], label: "Ganon's Trials" },
};

// Upgrade families in starting_items so random rolls don't pick redundant lower+higher tiers.
const ITEM_GROUPS = [
  ["ocarina", "ocarina_of_time"],
  ["slingshot", "big_bullet_bag", "biggest_bullet_bag"],
  ["bow", "big_quiver", "biggest_quiver"],
  ["bomb_bag", "big_bomb_bag", "biggest_bomb_bag"],
  ["hookshot", "longshot"],
  ["deku_sticks", "big_stick_bag", "biggest_stick_bag"],
  ["deku_nuts", "big_nut_bag", "biggest_nut_bag"],
  ["goron_bracelet", "silver_gauntlets", "golden_gauntlets"],
  ["silver_scale", "golden_scale"],
  ["adult_wallet", "giant_wallet"],
  ["magic_meter", "double_magic"],
  ["bottle", "two_bottles", "three_bottles", "four_bottles"],
];

const ALL_HINTS = ["altar", "dampe_diary", "skulltulas", "frogs", "great_fairies", "sheik", "malon", "mido", "saria"];
const WARP_SONGS = ["minuet_of_forest", "bolero_of_fire", "serenade_of_water", "requiem_of_spirit", "nocturne_of_shadow", "prelude_of_light"];
const ALL_SONGS = ["zeldas_lullaby", "eponas_song", "sarias_song", "suns_song", "song_of_time", "song_of_storms", ...WARP_SONGS];

// Gate IDs owned by each section so sliding/resetting one section never clobbers another.
export const SECTION_GATES = {
  "win:Ganon's Castle & Goal": ["trials"],
  "world:Child & Temple Gates": ["open_forest", "skip_child_zelda", "open_kakariko", "door_of_time_condition"],
  "world:Regions & Entrances": ["zora_fountain", "jabu_open", "gerudo_fortress", "gerudo_bridge_open"],
};

// Section-level preset sliders: each key is "<page_id>:<section_label>".
// Selecting a tier applies its settings & rolls, and locks sub-settings under Advanced until unlocked.
export const SECTION_PRESETS = {
  "win:Logic Rules": [
    {
      name: "Classic",
      desc: "Original quest pacing with Epona's Song summoning your steed.",
      vals: { full_wallets: false, plant_beans: false, skip_epona_race: true, night_skulls_suns_song: false, nocturne_trigger: "vanilla", prelude_trigger: "vanilla" },
    },
    {
      name: "Breezy",
      desc: "Full wallets, pre-planted beans, and Sun's Song expected for night Skulltulas.",
      vals: { full_wallets: true, plant_beans: true, skip_epona_race: true, night_skulls_suns_song: true, nocturne_trigger: "vanilla", prelude_trigger: "vanilla" },
    },
    {
      name: "Race Standard",
      desc: "Breezy rules plus classic medallion triggers for Nocturne and Prelude.",
      vals: { full_wallets: true, plant_beans: true, skip_epona_race: true, night_skulls_suns_song: true, nocturne_trigger: "classic", prelude_trigger: "classic" },
    },
  ],
  "win:Ganon's Castle & Goal": [
    {
      name: "Vanilla Castle",
      desc: "Vanilla Rainbow Bridge, all 6 trials, and Ganon's Boss Key inside Ganon's Castle.",
      vals: { bridge: "vanilla", skip_ganon_trials: false, trials: 6, shuffle_ganon_bosskey: "dungeon" },
      rolls: { gates: {} },
    },
    {
      name: "Classic Open",
      desc: "4-Reward Rainbow Bridge, 0 trials, and Ganon's Boss Key inside his castle.",
      vals: { bridge: "dungeons", bridge_rewards: 4, skip_ganon_trials: false, trials: 0, shuffle_ganon_bosskey: "dungeon" },
      rolls: { gates: {} },
    },
    {
      name: "Quick Castle",
      desc: "3-Medallion Bridge, 0 trials, and start holding Ganon's Boss Key.",
      vals: { bridge: "medallions", bridge_medallions: 3, skip_ganon_trials: false, trials: 0, shuffle_ganon_bosskey: "remove" },
      rolls: { gates: {} },
    },
    {
      name: "Race (7 Rewards)",
      desc: "4-Reward Bridge, 0 trials, and Zelda grants Ganon's Boss Key at 7 Stones & Medallions.",
      vals: { bridge: "dungeons", bridge_rewards: 4, skip_ganon_trials: false, trials: 0, shuffle_ganon_bosskey: "lacs_dungeons", lacs_rewards: 7 },
      rolls: { gates: {} },
    },
    {
      name: "Fate Decides",
      desc: "4-Reward Bridge, random Ganon's Trials count (0–6), and Boss Key anywhere in Hyrule!",
      vals: { bridge: "dungeons", bridge_rewards: 4, skip_ganon_trials: false, shuffle_ganon_bosskey: "keysanity" },
      rolls: { gates: { trials: true } },
    },
  ],
  "world:Child & Temple Gates": [
    {
      name: "Vanilla",
      desc: "Kokiri Forest, Kakariko Gate, and Door of Time begin closed as in the original legend.",
      vals: { open_forest: "closed", skip_child_zelda: false, open_kakariko: "closed", door_of_time_condition: "vanilla" },
      rolls: { gates: {} },
    },
    {
      name: "Classic Open",
      desc: "Open Forest, Kakariko Gate, and Door of Time with Spiritual Stones escape.",
      vals: { open_forest: "open", skip_child_zelda: false, open_kakariko: "open", door_of_time_condition: "open", door_of_time_escape: "stones" },
      rolls: { gates: {} },
    },
    {
      name: "Wide Open",
      desc: "Skip Zelda's meeting, open every early gate, and leave the castle freely.",
      vals: { open_forest: "open", skip_child_zelda: true, open_kakariko: "open", door_of_time_condition: "open", door_of_time_escape: "moat" },
      rolls: { gates: {} },
    },
    {
      name: "Fate Decides",
      desc: "Kokiri Forest, Kakariko Gate, and Door of Time are rolled randomly per seed!",
      vals: { skip_child_zelda: false },
      rolls: { gates: { open_forest: true, open_kakariko: true, door_of_time_condition: true } },
    },
  ],
  "world:Regions & Entrances": [
    {
      name: "Vanilla",
      desc: "Fountain & Jabu closed, 4 carpenters, broken valley bridge, vanilla dungeon doorways.",
      vals: { zora_fountain: "closed", jabu_open: false, gerudo_fortress: "normal", gerudo_bridge_open: false, shuffle_entrances: "off" },
      rolls: { gates: {} },
    },
    {
      name: "Fast Access",
      desc: "Open Jabu-Jabu, 1-carpenter Fast Fortress, vanilla valley bridge & doorways.",
      vals: { zora_fountain: "closed", jabu_open: true, gerudo_fortress: "fast", gerudo_bridge_open: false, shuffle_entrances: "off" },
      rolls: { gates: {} },
    },
    {
      name: "Wide Open",
      desc: "Open Fountain & Jabu-Jabu, open Fortress, repaired Gerudo Valley Bridge.",
      vals: { zora_fountain: "open", jabu_open: true, gerudo_fortress: "open", gerudo_bridge_open: true, shuffle_entrances: "off" },
      rolls: { gates: {} },
    },
    {
      name: "Dungeon Shuffle",
      desc: "Fast regional access plus all eleven dungeon doorways scrambled together!",
      vals: { zora_fountain: "open", jabu_open: true, gerudo_fortress: "fast", gerudo_bridge_open: false, shuffle_entrances: "dungeons" },
      rolls: { gates: {} },
    },
    {
      name: "Fate Decides",
      desc: "Zora's Fountain, Jabu-Jabu, Fortress Carpenters, and Gerudo Bridge roll randomly!",
      vals: { shuffle_entrances: "off" },
      rolls: { gates: { zora_fountain: true, jabu_open: true, gerudo_fortress: true, gerudo_bridge_open: true } },
    },
  ],
  "dungeon:Dungeon Items & Puzzles": [
    {
      name: "Own Dungeon",
      desc: "Maps, Compasses, Small Keys, and Boss Keys stay inside their own temples.",
      vals: { shuffle_mapcompass: "dungeon", shuffle_smallkeys: "dungeon", shuffle_bosskeys: "dungeon", shuffle_dungeon_rewards: "vanilla", shuffle_silver_rupees: false },
    },
    {
      name: "Explorer",
      desc: "Start with Maps & Compasses; Stones and Medallions shuffle among dungeon bosses.",
      vals: { shuffle_mapcompass: "startwith", shuffle_smallkeys: "dungeon", shuffle_bosskeys: "dungeon", shuffle_dungeon_rewards: "dungeons", shuffle_silver_rupees: false },
    },
    {
      name: "Dungeon Mix",
      desc: "Small Keys & Boss Keys roam across any temple; rewards shuffle among bosses.",
      vals: { shuffle_mapcompass: "startwith", shuffle_smallkeys: "any_dungeon", shuffle_bosskeys: "any_dungeon", shuffle_dungeon_rewards: "dungeons", shuffle_silver_rupees: false },
    },
    {
      name: "Full Keysanity",
      desc: "Maps, Keys, Boss Keys, Rewards, and Silver Rupees scatter across all of Hyrule!",
      vals: { shuffle_mapcompass: "keysanity", shuffle_smallkeys: "keysanity", shuffle_bosskeys: "keysanity", shuffle_dungeon_rewards: "anywhere", shuffle_silver_rupees: true },
    },
  ],
  "locations:Items": [
    {
      name: "Standard",
      desc: "Core chests & heart pieces shuffled; songs, ocarinas, and Kokiri Sword stay put.",
      vals: { shuffle_songs: "off", shuffle_ocarinas: false, shuffle_kokiri_sword: false, shuffle_gerudo_card: true, shuffle_skulltulas: "off", shuffle_freestanding_items: "off", shuffle_ice_traps: false },
    },
    {
      name: "Adventurer",
      desc: "Songs shuffle among teachers; Kokiri Sword, Ocarinas, and Membership Card join the pool.",
      vals: { shuffle_songs: "own", shuffle_ocarinas: true, shuffle_kokiri_sword: true, shuffle_gerudo_card: true, shuffle_skulltulas: "off", shuffle_freestanding_items: "off", shuffle_ice_traps: false },
    },
    {
      name: "Grand Shuffle",
      desc: "Songs anywhere, Gold Skulltulas, freestanding loot, and frosty Ice Traps!",
      vals: { shuffle_songs: "anywhere", song_harp_colors: true, shuffle_ocarinas: true, shuffle_kokiri_sword: true, shuffle_gerudo_card: true, shuffle_skulltulas: "matched", shuffle_freestanding_items: "all", shuffle_ice_traps: true, ice_trap_count: 10 },
    },
  ],
  "locations:Shops": [
    {
      name: "Vanilla",
      desc: "Merchants, scrubs, and Great Fairies keep their customary wares and prices.",
      vals: { shuffle_shops: "off", shuffle_scrubs_a: false, scrub_prices: "vanilla", shuffle_merchants: "off", merchant_prices: "vanilla", fairy_prices: "vanilla" },
    },
    {
      name: "Market Day",
      desc: "2 special deals per shop, one-time scrubs, and Medigoron at affordable prices.",
      vals: { shuffle_shops: "deals_2", shopsanity_prices: "cheap", shuffle_scrubs_a: true, scrub_prices: "cheap", shuffle_merchants: "no_beans", merchant_prices: "cheap", fairy_prices: "cheap" },
    },
    {
      name: "Grand Bazaar",
      desc: "4 special deals per shop, 10-rupee scrubs, shuffled Medigoron, and cheap Fairy offerings.",
      vals: { shuffle_shops: "deals_4", shopsanity_prices: "cheap", shuffle_scrubs_a: true, scrub_prices: "fixed", scrub_price_fixed: 10, shuffle_merchants: "no_beans", merchant_prices: "cheap", fairy_prices: "cheap" },
    },
    {
      name: "Wild Market",
      desc: "Random shop deal counts up to Adult Wallet prices with shuffled scrubs & merchants.",
      vals: { shuffle_shops: "random", shopsanity_prices: "adult", shuffle_scrubs_a: true, scrub_prices: "cheap", shuffle_merchants: "no_beans", merchant_prices: "cheap", fairy_prices: "cheap" },
    },
  ],
  "locations:Rewards": [
    {
      name: "Standard",
      desc: "Core NPC rewards & Weird Egg shuffled; minigames and cows keep vanilla gifts.",
      vals: { shuffle_treasure_reward: false, shuffle_potion_shop: false, shuffle_weird_egg: true, adult_trade_shuffle: false, shuffle_cows: false, shuffle_frog_songs: false, shuffle_frog_bug_heart: false, big_poe_one: false },
    },
    {
      name: "Townsfolk",
      desc: "Adds Treasure Chest Game, Potion Shop, Cows, and 1-Poe Collector.",
      vals: { shuffle_treasure_reward: true, shuffle_potion_shop: true, shuffle_weird_egg: true, adult_trade_shuffle: false, shuffle_cows: true, shuffle_frog_songs: false, shuffle_frog_bug_heart: false, big_poe_one: true },
    },
    {
      name: "All Rewards",
      desc: "Every cow, frog, trade quest step, minigame, and Big Poe yields randomized treasure.",
      vals: { shuffle_treasure_reward: true, shuffle_potion_shop: true, shuffle_weird_egg: true, adult_trade_shuffle: true, shuffle_cows: true, shuffle_frog_songs: true, shuffle_frog_bug_heart: true, big_poe_one: true },
    },
  ],
  "locations:Sanities": [
    { name: "Off", desc: "Pots, crates, rocks, grass, and beehives drop their usual pickups.", vals: { shuffle_pots: "off", shuffle_crates: "off", shuffle_rocks: "off", shuffle_grass: "off", shuffle_beehives: false } },
    { name: "Containers", desc: "Every pot and wooden crate across Hyrule may hide a treasure.", vals: { shuffle_pots: "all", shuffle_crates: "all", shuffle_rocks: "off", shuffle_grass: "off", shuffle_beehives: false } },
    { name: "Wilderness", desc: "Small rocks, blades of grass, and Kakariko beehives hold shuffled loot.", vals: { shuffle_pots: "off", shuffle_crates: "off", shuffle_rocks: "all", shuffle_grass: "all", shuffle_beehives: true } },
    { name: "Total Sanity", desc: "Every pot, crate, rock, tuft of grass, and beehive hides a check!", vals: { shuffle_pots: "all", shuffle_crates: "all", shuffle_rocks: "all", shuffle_grass: "all", shuffle_beehives: true } },
  ],
  "starting:Start": [
    { name: "Humble", desc: "Begin with 3 hearts and no Spiritual Stone or Medallion.", vals: { starting_hearts: 3, start_reward: "off" } },
    { name: "Seasoned", desc: "Begin with 5 hearts and one random Spiritual Stone.", vals: { starting_hearts: 5, start_reward: "stone" } },
    { name: "Blessed", desc: "Begin with 8 hearts and one random Sage Medallion.", vals: { starting_hearts: 8, start_reward: "medal" } },
    { name: "Champion", desc: "Begin with 12 hearts and a random Stone or Medallion.", vals: { starting_hearts: 12, start_reward: "any" } },
  ],
  "starting:Songs": [
    { name: "None", desc: "Learn every melody along your journey.", vals: { starting_songs: [] }, rolls: { start_songs_mode: "pick", start_songs_count: 0 } },
    { name: "Random (2)", desc: "Awaken knowing 2 randomly chosen melodies.", vals: { starting_songs: [] }, rolls: { start_songs_mode: "random", start_songs_count: 2 } },
    { name: "Random (4)", desc: "Awaken knowing 4 randomly chosen melodies.", vals: { starting_songs: [] }, rolls: { start_songs_mode: "random", start_songs_count: 4 } },
    { name: "Warp Songs", desc: "Begin with all six temple warp melodies.", vals: { starting_songs: WARP_SONGS }, rolls: { start_songs_mode: "pick", start_songs_count: 0 } },
    { name: "All Songs", desc: "Begin knowing all twelve ocarina melodies.", vals: { starting_songs: ALL_SONGS }, rolls: { start_songs_mode: "pick", start_songs_count: 0 } },
  ],
  "starting:Items": [
    { name: "Empty Pouch", desc: "Wake up in Kokiri Forest with nothing in your pockets.", vals: { starting_items: [] }, rolls: { start_items_mode: "pick", start_items_count: 0 } },
    { name: "Kokiri Kit", desc: "Begin with the Kokiri Sword, Deku Shield, and Ocarina.", vals: { starting_items: ["ocarina", "kokiri_sword", "deku_shield"] }, rolls: { start_items_mode: "pick", start_items_count: 0 } },
    { name: "Random (3)", desc: "Begin carrying 3 random items chosen by destiny.", vals: { starting_items: [] }, rolls: { start_items_mode: "random", start_items_count: 3 } },
    { name: "Random (6)", desc: "Begin carrying 6 random items chosen by destiny.", vals: { starting_items: [] }, rolls: { start_items_mode: "random", start_items_count: 6 } },
  ],
  "timesavers:Cutscenes & Text": [
    { name: "Classic", desc: "Skip the opening movie; keep in-world scenes intact.", vals: { skip_intro: true, skip_cutscenes: "off", faster_chests: false, skip_first_pickup_text: false, skip_area_intros: false } },
    { name: "Brisk", desc: "Fast chest openings, no repeat pickup blurbs, and skipped area flyovers.", vals: { skip_intro: true, skip_cutscenes: "story", faster_chests: true, skip_first_pickup_text: true, skip_area_intros: true } },
    { name: "Speedrun", desc: "Every skippable cutscene unlocked, fast pickups, and zero filler.", vals: { skip_intro: true, skip_cutscenes: "all", faster_chests: true, skip_first_pickup_text: true, skip_area_intros: true } },
  ],
  "timesavers:Quests & Dungeons": [
    { name: "Vanilla", desc: "Original side quests, Deku Tree bridge, and Ganon's Tower escape.", vals: { skip_mask_quest: false, anju_one_cucco: false, skulls_by_day: false, free_scarecrow: false, deku_bridge_safe: false, skip_tower_escape: false } },
    { name: "Breezy", desc: "1 Cucco for Anju, all masks ready, daytime Skulltulas, and free Pierre.", vals: { skip_mask_quest: true, anju_one_cucco: true, skulls_by_day: true, free_scarecrow: true, deku_bridge_safe: false, skip_tower_escape: false } },
    { name: "Swift", desc: "All breezy side quests plus sturdy Deku bridge and skipped Tower escape.", vals: { skip_mask_quest: true, anju_one_cucco: true, skulls_by_day: true, free_scarecrow: true, deku_bridge_safe: true, skip_tower_escape: true } },
  ],
  "timesavers:Movement & World": [
    { name: "Classic", desc: "Traditional owl flights, block speed, beds, Bunny Hood, and low-heart chime.", vals: { owl_warps: false, faster_blocks: false, early_beds: false, bunny_hood: "off", disable_low_health_warnings: false } },
    { name: "Swift Hero", desc: "Owl Express, fast push-blocks, early beds, 1.5x Bunny Hood sprint, quiet hearts.", vals: { owl_warps: true, faster_blocks: true, early_beds: true, bunny_hood: "speed", disable_low_health_warnings: true } },
    { name: "Sky Strider", desc: "Everything in Swift Hero plus Bunny Hood jump boost across Hyrule.", vals: { owl_warps: true, faster_blocks: true, early_beds: true, bunny_hood: "jump", disable_low_health_warnings: true } },
  ],
  "hints:Hints": [
    {
      name: "None",
      desc: "Zero hints — rely purely on instinct and exploration.",
      vals: { gossip_hints: false, chests_match_contents: false, scrub_hint_text: false, misc_hints: [] },
      rolls: { hints_mode: "none" },
    },
    {
      name: "Random",
      desc: "Fate chooses a surprise mix of Gossip Stones, chest tells, and sage whispers!",
      vals: { gossip_hints: false, chests_match_contents: false, scrub_hint_text: false, misc_hints: [] },
      rolls: { hints_mode: "random" },
    },
    {
      name: "All",
      desc: "Gossip Stones, content-sized chests, scrub labels, and all 9 character prophecies!",
      vals: { gossip_hints: true, chests_match_contents: true, scrub_hint_text: true, misc_hints: ALL_HINTS },
      rolls: { hints_mode: "all" },
    },
  ],
  "difficulty:Enemies & Combat": [
    {
      name: "Normal",
      desc: "Hyrule's foes fight with their familiar strength.",
      vals: { enemy_health: 100, enemy_damage: 100, damage_taken: "normal", enemy_speed: 100, enemy_regen: false, enemy_backup: false, more_enemies: 100, enemies_respawn_sooner: false },
    },
    {
      name: "Hero Mode",
      desc: "Double damage taken and sturdier monsters (1.5x HP).",
      vals: { enemy_health: 150, enemy_damage: 100, damage_taken: "double", enemy_speed: 100, enemy_regen: false, enemy_backup: false, more_enemies: 100, enemies_respawn_sooner: false },
    },
    {
      name: "Master Quest",
      desc: "Double HP & damage, 2x monster packs, regenerating foes calling for backup.",
      vals: { enemy_health: 200, enemy_damage: 150, damage_taken: "double", enemy_speed: 125, enemy_regen: true, enemy_backup: true, more_enemies: 200, enemies_respawn_sooner: false },
    },
    {
      name: "Calamity",
      desc: "Quadruple damage, 3x HP, 4x swarms, swift respawns, and relentless haste!",
      vals: { enemy_health: 300, enemy_damage: 200, damage_taken: "quadruple", enemy_speed: 150, enemy_regen: true, enemy_backup: true, more_enemies: 400, enemies_respawn_sooner: true },
    },
  ],
  "difficulty:Chaos & Bosses": [
    { name: "Classic", desc: "Standard enemy placements and one-on-one boss arenas.", vals: { enemy_randomizer: false, enemy_gates: false, volvagia_roams: false, boss_minibosses: false, boss_minions: false } },
    { name: "Ambush", desc: "Randomized monsters and bosses summoning minions to the fight.", vals: { enemy_randomizer: true, enemy_gates: false, volvagia_roams: false, boss_minibosses: false, boss_minions: true } },
    { name: "Mayhem", desc: "Randomized foes, roaming Volvagia, and full boss gauntlets with minibosses!", vals: { enemy_randomizer: true, enemy_gates: false, volvagia_roams: true, boss_minibosses: true, boss_minions: true } },
  ],
  "difficulty:Player & Scarcity": [
    { name: "Normal", desc: "Standard targeting, hearts, drops, bottles, and fuses.", vals: { no_z_targeting: false, lose_heart_on_death: false, random_fuses: false, no_heart_drops: false, no_ammo_drops: false, no_gossip_fairies: false, no_bottles_in_combat: false, no_dupe_items: false, fairy_helps_enemies: false } },
    { name: "Scarce", desc: "No heart drops, no Gossip Stone fairies, and unpredictable bomb fuses.", vals: { no_z_targeting: false, lose_heart_on_death: false, random_fuses: true, no_heart_drops: true, no_ammo_drops: false, no_gossip_fairies: true, no_bottles_in_combat: false, no_dupe_items: false, fairy_helps_enemies: false } },
    { name: "Iron Hero", desc: "Lose hearts on death, no Z-targeting, zero healing drops, and traitor fairies!", vals: { no_z_targeting: true, lose_heart_on_death: true, random_fuses: true, no_heart_drops: true, no_ammo_drops: true, no_gossip_fairies: true, no_bottles_in_combat: true, no_dupe_items: true, fairy_helps_enemies: true } },
  ],
  "difficulty:Hazards & Minigames": [
    { name: "Calm", desc: "Peaceful skies, forgiving switches, and classic minigames.", vals: { cucco_revenge: false, fireball_storms: false, shorter_timers: "off", unbreakable_bowling_grass: false, harder_talon_cuccos: false } },
    { name: "Fierce", desc: "Short-tempered Cuccos, 75% switch timers, and harder Talon Cucco hunt.", vals: { cucco_revenge: true, fireball_storms: false, shorter_timers: "three_quarters", unbreakable_bowling_grass: false, harder_talon_cuccos: true } },
    { name: "Tempest", desc: "Furious Cuccos, raining fireballs, halved timers, and cruel minigames!", vals: { cucco_revenge: true, fireball_storms: true, shorter_timers: "half", unbreakable_bowling_grass: true, harder_talon_cuccos: true } },
  ],
  "debug:Developer Tools": [
    { name: "Off", desc: "Standard gameplay with debug overlays disabled.", vals: { debug_location_names: false, enemy_spawn_combo: false } },
    { name: "Location Tags", desc: "Display each check's location name after collecting it.", vals: { debug_location_names: true, enemy_spawn_combo: false } },
    { name: "All Tools", desc: "Show check location names and enable stick + D-Pad enemy spawner.", vals: { debug_location_names: true, enemy_spawn_combo: true } },
  ],
};

export function match_section_preset(key, eff, rolls) {
  const tiers = SECTION_PRESETS[key];
  if (!tiers) return -1;
  const g = (rolls && rolls.gates) || {};
  const secGates = SECTION_GATES[key] || null;
  for (let i = 0; i < tiers.length; i++) {
    const t = tiers[i];
    if (key === "hints:Hints") {
      const hm = (rolls && rolls.hints_mode) || "custom";
      if (t.rolls && t.rolls.hints_mode === "random") {
        if (hm === "random") return i;
        continue;
      }
      if (hm === "random") continue;
    }
    if (secGates) {
      const wantGates = (t.rolls && t.rolls.gates) || {};
      const gatesMatch = secGates.every((k) => Boolean(g[k]) === Boolean(wantGates[k]));
      if (!gatesMatch) continue;
      const valsMatch = Object.entries(t.vals || {}).every(([k, v]) => g[k] || same(eff[k], v));
      if (valsMatch) return i;
      continue;
    }
    if (t.rolls && "start_songs_mode" in t.rolls) {
      const mode = (rolls && rolls.start_songs_mode) || "pick";
      const cnt = (rolls && rolls.start_songs_count) || 0;
      if (mode !== t.rolls.start_songs_mode) continue;
      if (mode === "random" && cnt !== t.rolls.start_songs_count) continue;
      if (mode === "random") return i;
    }
    if (t.rolls && "start_items_mode" in t.rolls) {
      const mode = (rolls && rolls.start_items_mode) || "pick";
      const cnt = (rolls && rolls.start_items_count) || 0;
      if (mode !== t.rolls.start_items_mode) continue;
      if (mode === "random" && cnt !== t.rolls.start_items_count) continue;
      if (mode === "random") return i;
    }
    const ok = Object.entries(t.vals || {}).every(([k, v]) => same(eff[k], v));
    if (ok) return i;
  }
  return -1;
}

// Detect mutex / conflicting / mutually-exclusive settings and provide one-click fixes.
export function detect_conflicts(eff, rolls, extra = {}) {
  const out = [];
  const gates = (rolls && rolls.gates) || {};
  const zelda = !gates.skip_child_zelda && eff.skip_child_zelda === true;
  const forest = gates.open_forest ? "random" : eff.open_forest;
  const items = Array.isArray(eff.starting_items) ? eff.starting_items : [];
  const songs = Array.isArray(eff.starting_songs) ? eff.starting_songs : [];
  const hints = Array.isArray(eff.misc_hints) ? eff.misc_hints : [];

  if (zelda && forest === "closed") {
    out.push({
      id: "zelda_forest",
      severity: "error",
      ids: ["skip_child_zelda", "open_forest"],
      pages: ["world"],
      title: "Skip Zelda Meeting clashes with Closed Kokiri Forest",
      detail: "Skipping the castle audience advances past Mido's blockade, so Kokiri Forest must start Open.",
      fix_label: "Open Kokiri Forest",
      fix: (vals) => ({ ...vals, open_forest: "open" }),
    });
  }
  if (zelda && items.includes("zeldas_letter")) {
    out.push({
      id: "zelda_letter",
      severity: "error",
      ids: ["skip_child_zelda", "starting_items"],
      pages: ["world", "starting"],
      title: "Skip Zelda Meeting conflicts with Starting Zelda's Letter",
      detail: "Skipping Princess Zelda's audience already removes Zelda's Letter from the realm — holding it at start will be refused.",
      fix_label: "Remove Zelda's Letter from start",
      fix: (vals) => ({ ...vals, starting_items: (vals.starting_items || []).filter((x) => x !== "zeldas_letter") }),
    });
  }
  if (zelda && songs.includes("zeldas_lullaby")) {
    out.push({
      id: "zelda_lullaby",
      severity: "error",
      ids: ["skip_child_zelda", "starting_songs"],
      pages: ["world", "starting"],
      title: "Skip Zelda Meeting conflicts with Starting Zelda's Lullaby",
      detail: "Skipping the castle visit already awards Impa's song check at new game — drop Zelda's Lullaby from Starting Songs.",
      fix_label: "Remove Zelda's Lullaby from start",
      fix: (vals) => ({ ...vals, starting_songs: (vals.starting_songs || []).filter((x) => x !== "zeldas_lullaby") }),
    });
  }
  if (zelda && hints.includes("malon")) {
    out.push({
      id: "zelda_malon",
      severity: "warn",
      ids: ["skip_child_zelda", "misc_hints"],
      pages: ["world", "hints"],
      title: "Malon's Hint sleeps while Skip Zelda Meeting is active",
      detail: "Because the castle audience is skipped, Malon never gives her Weird Egg clue.",
      fix_label: "Disable Malon's hint",
      fix: (vals) => ({ ...vals, misc_hints: (vals.misc_hints || []).filter((x) => x !== "malon") }),
    });
  }
  if (eff.enemy_gates && eff.shuffle_entrances && eff.shuffle_entrances !== "off") {
    out.push({
      id: "enemy_gates_er",
      severity: "warn",
      ids: ["enemy_gates", "shuffle_entrances"],
      pages: ["difficulty", "world"],
      title: "Enemy Barriers are incompatible with Dungeon Entrance Shuffle",
      detail: "Guarded path barriers automatically stand down whenever dungeon entrances are shuffled.",
      fix_label: "Turn off Enemy Barriers",
      fix: (vals) => ({ ...vals, enemy_gates: false }),
    });
  }
  if ((eff.shuffle_ganon_bosskey === "lacs_dungeons" || eff.shuffle_ganon_bosskey === "lacs_medallions")
    && (eff.shuffle_rewards !== "supported" || eff.shuffle_chests === "off" || eff.shuffle_chests === "overworld")) {
    out.push({
      id: "lacs_chests",
      severity: "error",
      ids: ["shuffle_ganon_bosskey", "shuffle_chests", "shuffle_rewards"],
      pages: ["win", "locations"],
      title: "LACS Ganon's Boss Key requires Shuffled Dungeon Chests & Rewards",
      detail: "Princess Zelda cannot bestow the Boss Key in the Light Arrows Cutscene unless dungeon chests and NPC rewards are shuffled.",
      fix_label: "Enable Chest & Reward Shuffle",
      fix: (vals) => ({ ...vals, shuffle_chests: "all", shuffle_rewards: "supported" }),
    });
  }
  if (eff.shuffle_silver_rupees && eff.shuffle_chests === "off") {
    out.push({
      id: "silver_chests",
      severity: "error",
      ids: ["shuffle_silver_rupees", "shuffle_chests"],
      pages: ["dungeon", "locations"],
      title: "Silver Rupee Shuffle needs Shuffled Chests",
      detail: "Silver Rupee pouches only appear inside shuffled treasure chests.",
      fix_label: "Turn off Silver Rupees",
      fix: (vals) => ({ ...vals, shuffle_silver_rupees: false }),
    });
  }
  if ((eff.shuffle_merchants === "beans" || eff.shuffle_merchants === "all") && !eff.plant_beans) {
    out.push({
      id: "bean_merchant",
      severity: "error",
      ids: ["shuffle_merchants", "plant_beans"],
      pages: ["locations", "win"],
      title: "Bean Merchant Shuffle requires Pre-Planted Magic Beans",
      detail: "The Zora's River Bean Salesman only offers a randomized treasure when Magic Beans start pre-planted.",
      fix_label: "Enable Pre-Planted Beans",
      fix: (vals) => ({ ...vals, plant_beans: true }),
    });
  }
  if (extra.race_seed && extra.plando_count > 0) {
    out.push({
      id: "race_plando",
      severity: "error",
      ids: ["race_seed"],
      pages: ["config", "plando"],
      title: "Race Seeds forbid Plandomizer placements",
      detail: `You have ${extra.plando_count} hand-placed Plandomizer ${extra.plando_count === 1 ? "item" : "items"}. Clear Plandomizer or turn off Race Seed before forging.`,
      fix_label: "Disable Race Seed",
      fix_state: (st) => { st.race_seed = false; },
    });
  }
  if (extra.music === "none") {
    out.push({
      id: "no_music_lost_woods",
      severity: "warn",
      ids: ["music"],
      pages: ["cosmetics"],
      title: "Silent Hyrule silences the Lost Woods",
      detail: "No Music mutes Saria's guiding tune in the Lost Woods — watch the tunnel darkness carefully to find the Sacred Forest Meadow!",
    });
  }
  return out;
}

// Deterministic PRNG (FNV-1a + Mulberry32) so a typed seed rolls identical Random choices every time.
function hash_seed(str) {
  let h = 2166136261 >>> 0;
  for (let i = 0; i < str.length; i++) {
    h ^= str.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return h >>> 0;
}

function make_rng(seed_str) {
  let a = hash_seed(seed_str || String(Date.now()));
  return () => {
    a |= 0;
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function pick_one(arr, rng) {
  return arr[Math.floor(rng() * arr.length)];
}

function shuffle_copy(arr, rng) {
  const a = arr.slice();
  for (let i = a.length - 1; i > 0; i--) {
    const j = Math.floor(rng() * (i + 1));
    [a[i], a[j]] = [a[j], a[i]];
  }
  return a;
}

export function random_seed_code() {
  const words = ["KOKIRI", "DEKU", "HYRULE", "TRIFORCE", "EPONA", "SHEIKAH", "GORON", "ZORA", "GERUDO", "NAVI", "SAGES", "OCARINA", "TEMPLE", "MEDALLION", "FAIRY", "MASTER"];
  const arr = new Uint32Array(3);
  if (window.crypto && window.crypto.getRandomValues) window.crypto.getRandomValues(arr);
  else {
    arr[0] = Math.floor(Math.random() * 1e9);
    arr[1] = Math.floor(Math.random() * 1e9);
    arr[2] = Math.floor(Math.random() * 1e9);
  }
  return `${words[arr[0] % words.length]}-${(1000 + (arr[1] % 9000))}-${words[arr[2] % words.length].slice(0, 3)}`;
}

function item_group_of(id) {
  return ITEM_GROUPS.find((g) => g.includes(id)) || null;
}

export function pick_random_items(schema, count, existing, forbid, rng) {
  const s = schema.settings.find((x) => x.id === "starting_items");
  if (!s) return existing.slice();
  const chosen = new Set(existing);
  const usedGroups = new Set();
  for (const id of chosen) {
    const g = item_group_of(id);
    if (g) usedGroups.add(g);
  }
  const pool = shuffle_copy(s.choices.map((c) => c.id), rng);
  let added = 0;
  for (const id of pool) {
    if (added >= count) break;
    if (chosen.has(id) || forbid.has(id)) continue;
    const g = item_group_of(id);
    if (g && usedGroups.has(g)) continue;
    chosen.add(id);
    if (g) usedGroups.add(g);
    added++;
  }
  return [...chosen];
}

export function pick_random_songs(schema, count, existing, forbid, rng) {
  const s = schema.settings.find((x) => x.id === "starting_songs");
  if (!s) return existing.slice();
  const chosen = new Set(existing);
  const pool = shuffle_copy(s.choices.map((c) => c.id), rng);
  let added = 0;
  for (const id of pool) {
    if (added >= count) break;
    if (chosen.has(id) || forbid.has(id)) continue;
    chosen.add(id);
    added++;
  }
  return [...chosen];
}

// Resolve all client-side "Random" options deterministically from seed_str.
// Returns { settings, rolled } where rolled is a human-readable list of rolled choices.
export function resolve_rolls(schema, eff, rolls, seed_str) {
  const out = clone(eff);
  const rolled = [];
  const r = rolls || {};
  const rng = make_rng(`ootrr-rolls::${seed_str}`);
  const gates = r.gates || {};

  // Always enforce mandatory Navi Return Warp
  out.navi_return = "everywhere";
  // Always normalize single-slider Ganon's Trials (0 means skip_ganon_trials=false, trials=0)
  if (out.skip_ganon_trials) {
    out.skip_ganon_trials = false;
    out.trials = 0;
  }

  const by_id = new Map(schema.settings.map((s) => [s.id, s]));
  const label_of = (id, v) => {
    const s = by_id.get(id);
    if (!s) return String(v);
    if (s.kind === "toggle") return v ? (id === "gerudo_bridge_open" ? "Repaired" : id === "jabu_open" ? "Open" : "On") : (id === "gerudo_bridge_open" ? "Vanilla" : id === "jabu_open" ? "Closed" : "Off");
    if (s.kind === "choice") return (s.choices.find((c) => c.id === v) || { label: String(v) }).label;
    if (id === "trials") return v === 0 ? "0 (Dispelled)" : `${v} Trial${v === 1 ? "" : "s"}`;
    return String(v);
  };

  for (const [id, spec] of Object.entries(RANDOM_GATES)) {
    if (!gates[id]) continue;
    const v = pick_one(spec.pool, rng);
    out[id] = v;
    if (id === "trials") out.skip_ganon_trials = false;
    rolled.push({ label: spec.label, value: label_of(id, v) });
  }
  // Ensure Skip Zelda Meeting never conflicts with Kokiri Forest Closed after rolling.
  if (out.skip_child_zelda && out.open_forest !== "open") {
    out.open_forest = "open";
    const row = rolled.find((x) => x.label === "Kokiri Forest");
    if (row) row.value = "Open (for Skip Zelda)";
  }

  // Hints slider: Random mode
  if (r.hints_mode === "random") {
    out.gossip_hints = rng() < 0.7;
    out.chests_match_contents = rng() < 0.5;
    out.scrub_hint_text = rng() < 0.5;
    const eligible = out.skip_child_zelda ? ALL_HINTS.filter((x) => x !== "malon") : ALL_HINTS;
    const nHints = Math.floor(rng() * (eligible.length + 1));
    out.misc_hints = shuffle_copy(eligible, rng).slice(0, nHints);
    rolled.push({
      label: "Hints",
      value: [
        out.gossip_hints ? "Gossip Stones" : null,
        out.chests_match_contents ? "Chest Sizes" : null,
        out.scrub_hint_text ? "Scrub Labels" : null,
        out.misc_hints.length ? `${out.misc_hints.length} Character Hints` : null,
      ].filter(Boolean).join(", ") || "None this time",
    });
  }

  const forbidItems = new Set(out.skip_child_zelda ? ["zeldas_letter"] : []);
  const forbidSongs = new Set(out.skip_child_zelda ? ["zeldas_lullaby"] : []);

  // Random starting songs mode
  if (r.start_songs_mode === "random") {
    const n = r.start_songs_count === -1 ? 1 + Math.floor(rng() * 6) : Math.max(0, Math.min(12, Number(r.start_songs_count) || 0));
    out.starting_songs = pick_random_songs(schema, n, [], forbidSongs, rng);
    const s = by_id.get("starting_songs");
    const names = out.starting_songs.map((id) => (s && s.choices.find((c) => c.id === id)?.label) || id);
    rolled.push({ label: "Random Starting Songs", value: names.length ? names.join(", ") : "None" });
  }

  // Random starting items mode
  if (r.start_items_mode === "random") {
    const n = r.start_items_count === -1 ? 1 + Math.floor(rng() * 8) : Math.max(0, Math.min(20, Number(r.start_items_count) || 0));
    out.starting_items = pick_random_items(schema, n, [], forbidItems, rng);
    const s = by_id.get("starting_items");
    const names = out.starting_items.map((id) => (s && s.choices.find((c) => c.id === id)?.label) || id);
    rolled.push({ label: "Random Starting Items", value: names.length ? names.join(", ") : "None" });
  }

  // Start with N random things (combined items + songs bonus!)
  const extraN = Math.max(0, Math.min(20, Number(r.start_random_things) || 0));
  if (extraN > 0) {
    const itemDef = by_id.get("starting_items");
    const songDef = by_id.get("starting_songs");
    const curItems = new Set(out.starting_items || []);
    const curSongs = new Set(out.starting_songs || []);
    const usedGroups = new Set();
    for (const id of curItems) {
      const g = item_group_of(id);
      if (g) usedGroups.add(g);
    }
    const bag = [
      ...(itemDef ? itemDef.choices.map((c) => ({ kind: "item", id: c.id, label: c.label })) : []),
      ...(songDef ? songDef.choices.map((c) => ({ kind: "song", id: c.id, label: c.label })) : []),
    ];
    const picked = [];
    for (const entry of shuffle_copy(bag, rng)) {
      if (picked.length >= extraN) break;
      if (entry.kind === "item") {
        if (curItems.has(entry.id) || forbidItems.has(entry.id)) continue;
        const g = item_group_of(entry.id);
        if (g && usedGroups.has(g)) continue;
        curItems.add(entry.id);
        if (g) usedGroups.add(g);
        picked.push(entry.label);
      } else {
        if (curSongs.has(entry.id) || forbidSongs.has(entry.id)) continue;
        curSongs.add(entry.id);
        picked.push(entry.label);
      }
    }
    out.starting_items = [...curItems];
    out.starting_songs = [...curSongs];
    if (picked.length) rolled.push({ label: `Start with ${picked.length} Random Things`, value: picked.join(", ") });
  }

  return { settings: out, rolled };
}

export function default_rolls() {
  return {
    gates: {},
    hints_mode: "none",
    start_songs_mode: "pick",
    start_songs_count: 0,
    start_items_mode: "pick",
    start_items_count: 0,
    start_random_things: 0,
    unlocked: {},
  };
}

// Compact URL serialization for client-side random rolls (only non-default fields).
export function encode_rolls_param(rolls) {
  if (!rolls || typeof rolls !== "object") return "";
  const compact = {};
  const gs = Object.keys(rolls.gates || {}).filter((k) => rolls.gates[k] === true && k in RANDOM_GATES);
  if (gs.length) compact.g = gs;
  if (rolls.hints_mode && rolls.hints_mode !== "none" && rolls.hints_mode !== "custom") compact.h = rolls.hints_mode;
  if (rolls.start_songs_mode === "random") compact.ss = rolls.start_songs_count ?? 2;
  if (rolls.start_items_mode === "random") compact.si = rolls.start_items_count ?? 3;
  if (rolls.start_random_things > 0) compact.rt = rolls.start_random_things;
  if (!Object.keys(compact).length) return "";
  try {
    return btoa(JSON.stringify(compact)).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
  } catch {
    return "";
  }
}

export function decode_rolls_param(raw) {
  const out = default_rolls();
  if (!raw || typeof raw !== "string" || raw.length > 512) return out;
  try {
    const pad = raw.replace(/-/g, "+").replace(/_/g, "/");
    const obj = JSON.parse(atob(pad));
    if (!obj || typeof obj !== "object") return out;
    if (Array.isArray(obj.g)) {
      for (const k of obj.g) if (k in RANDOM_GATES) out.gates[k] = true;
    }
    if (["none", "random", "all", "custom"].includes(obj.h)) out.hints_mode = obj.h;
    if (Number.isInteger(obj.ss)) {
      out.start_songs_mode = "random";
      out.start_songs_count = Math.max(-1, Math.min(12, obj.ss));
    }
    if (Number.isInteger(obj.si)) {
      out.start_items_mode = "random";
      out.start_items_count = Math.max(-1, Math.min(20, obj.si));
    }
    if (Number.isInteger(obj.rt)) out.start_random_things = Math.max(0, Math.min(20, obj.rt));
  } catch {
    return default_rolls();
  }
  return out;
}
