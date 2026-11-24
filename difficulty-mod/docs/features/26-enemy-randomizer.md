# Enemy randomizer

Setting `enemy_randomizer` (number 150, was 138 before rc 19), a checkbox until 25 Nov, now a choice Off / Same ground / Any kind (see "Any kind" below), on the Difficulty page, Enemies section, after "More enemies". Default off. Code: `randomizer/core/src/difficulty/swap.rs`. Branch `feature/enemy-randomizer` from `playtest/next`, worktree `worktree enemyrando`. Exe: `<playtest folder>\enemyrando\ootrr.exe`. Version 2, built 20 Nov (after your v1 play) by an Opus agent with no game run (the user was playing). Load-test plan: `<playtest folder>\enemyrando\PLAN.md`.

## Request
20 Nov: "new feature: enemy randomizer", like Ship of Harkinian's. The design is "Our design proposal" in `docs\research-soh.md`.

Correction from another modder, endorsed by you (20 Nov): in this remake a Deku Stick breaks after one hit, so a child may have no sword and zero or one stick. Sticks are never counted on to kill anything; for child maps "killable" means killable with the Kokiri Sword alone. Any room or flag that needs enemies killed (room-clear counters, enemy groups that open doors or chests, events waiting on kills) keeps its original enemies untouched, and a game-file test lists the counted actors of each child dungeon and checks none changed.

## Interpretation
- Like SoH's "Random (Seeded)": each placed ordinary enemy may become another kind, fixed by the seed. We edit the map placement files at build time (data only), so it works on every runtime.
- Version 1 only used kinds that the same map already places, so the kind's actor pack was certainly loaded there.
- Your feedback on v1 (20 Nov): "the enemies don't feel particularly randomised" (Fire Temple mostly swapped fire Keese and Keese; adult Hyrule Field Guays and Poes traded places). Version 2 draws from every map, changes about four in five of the enemies that may change, and spreads the kinds so a room gets a mix. The safety rules are the same, plus two new locks (below).

## What makes a kind appear outside its home map (from the game files)
- There is no per-map resource or preload list to extend. A map's Banc file holds `Actors`, `AiGroups`, `FarDeleteGroups`, `SimultaneousGroups`, `Rails`, `PlgGdTable`, `PhiveHeader` and `FilePath`, nothing that names actor packs. `Banc/GameBancParam` and `Scene/Component/DungeonParam` hold room and map settings, not actor lists.
- Nothing enemy-like is resident. `Scene/Component/ResidentActorMgrParam/Default` lists only the player, cameras and system actors; `Pack/ResidentCommon.pack.zs` (145 files) holds no actor pack. Every `Enemy_*` kind has its own `Pack/Actor/<kind>.pack.zs`.
- So a map's actor list is its load list: whatever `Gyaml` a placement names is loaded with the map. This is exactly how the horde makes kinds that "never live in the area" appear at 5x: it adds a placement copied (as a template) from any map where the kind lives, and nothing else. A swap does the same by renaming an existing placement. Seen working in the game: Like Likes, Dead Hand and Iron Knuckles added by the horde in Hyrule Field, and the silver Iron Knuckle placed by special encounters in Hyrule Field.
- Kinds created at run time (spawn combo, backup calls) are a different path. Created in child Hyrule Field, 38 of the spawn combo's 43 kinds appeared; blue Bubble, Gibdo, fire Keese, big Poe and the silver Iron Knuckle did not. In today's Forest Temple boss room Moblin, Wolfos, Skulltula, Poe, Octorok, Dinolfos, ReDead, Stalfos, Deku Baba and Stalchild appeared, blue Bubble did not. The packs of the failing kinds have the same structure as the working ones (compared Keese / fire Keese, red / blue Bubble, ReDead / Gibdo, Poe / big Poe), so the files do not say why. The silver Iron Knuckle failed when created but works when placed, so placement is at least as strong.
- **Safe anywhere** (placed, and also seen appearing when created away from home): Wolfos, Floormaster, Dodongo, Like Like, ReDead, Baby Dodongo, Torch Slug, Deku Baba, red Tektite, Keese, Ice Keese, Guay, Poe, green and red Bubble, Shabom, Biri, Skulltula, Wallmaster.
- **Only where the map already has it**: fire Keese (never seen away from home; the horde's `HOME_ONLY` rule). Blue Bubble, Gibdo and big Poe stay out of the pool altogether.

## How it works
For each map (both its `_Static` and `_Dynamic` files), seeded by `seed | enemy-randomizer | map`:
1. **Candidates.** A vanilla enemy whose placement has only the plain keys (`Dynamic`, `Gyaml`, `Hash`, `Phive`, `Rotate`, `SRTHash`, `Translate`; so no `Links`, `Rails`, `Name`, `Presence`, `Scale`...), whose `Dynamic` holds no event, game-data or drop key (`extras::tied`), whose hash appears exactly twice in all map files (its own `Hash` and `Phive` id: nothing else, no counter, AI group, link or rail, points at it; the same test the 2x copies use), and whose kind is in the pool below.
2. **Pool.** `horde::KINDS` minus the miniboss class (Stalfos, Dinolfos, silver Iron Knuckle, white Wolfos), minus wall Skulltulas (their placement is turned onto a wall), blue Tektites (they stand on water) and Armos (statues that may sit on a puzzle spot; SoH keeps one in the Spirit Temple; dropped after the first count showed 3 Armos becoming Wolfos in the Spirit Temple and Ganon's Castle). A replacement must be in the same ground class: flat (Wolfos, Floormaster, Dodongo), gentle slope (Like Like, ReDead, Baby Dodongo, Torch Slug, Deku Baba), any ground (red Tektite), fliers (Keese, ice and fire Keese, Guay, Poe, green and red Bubble, Shabom, Biri), ceiling (Skulltula, Wallmaster). Water (Octorok) and sand (Leever) only have one kind, so they never change. The original kind is not a choice.
3. **From any map (v2).** The kinds offered are every pool kind with a parameter shape anywhere in the game (next point), of the same class, that fits the map (`fits`):
   - fire Keese only in a map that already places one (see "What makes a kind appear");
   - ceiling kinds (Skulltula, Wallmaster) only in dungeons, Guays only outdoors (the horde's rules);
   - Keese of any kind only replace Keese of any kind: Keese hang from a surface and a Keese in open air has no vanilla example, so a Guay, Poe, Bubble or Biri spot never becomes a Keese;
   - Dodongos and Baby Dodongos are not brought into a map with a bomb wall (they blast it) unless they already live there, and never in Dodongo's Cavern;
   - in the Water Temple (rising water) only fliers or kinds already there.
4. **How many and which (v2).** Each candidate with at least one option changes with chance 80 in 100 (`SHARE`), so about four in five change and a few originals stay. The new kind is drawn with weights that favour kinds the room does not have yet: weight 12 / (1 + 2 x that kind's count in the room), at least 1. "Room" is the dungeon room index, outdoors a 40-unit square. Counts start from the vanilla enemies there and follow each swap.
5. **Parameters.** The new enemy gets the `Dynamic` of a placement of the new kind: the map's own if the kind lives there, otherwise the best one from any map (plain-keyed ones only, preferring one that nothing references, then the one with fewest keys), with event, game-data, drop and room keys removed. Parameters taken from another map also lose keys that only mean something where they came from (`PLACE_KEYS`: the ReDead `IsBottomOfTheWell`, named perception ranges, the Keese jump-out, the Bubble `ApperMinHeightLimit`). Its original room index is put back. Its own old kind-specific keys are dropped. Hash, physics id, rotation and position stay; fliers and ceiling kinds are raised or lowered by the difference of their usual height above the floor (`horde` lift values, e.g. Keese 3.5 to Bubble 1.5 moves it down 2).
6. **Never touched.**
   - anything a counter, AI group, link, rail, name or event refers to (point 1), so a room that opens when enemies are beaten still has the very enemies it counts;
   - bosses and minibosses (not in the pool), every enemy in a dungeon room that holds a `Enemy_DungeonBoss*` or `Enemy_MiddleBoss*`, and outdoors anything within 40 units of a boss or 25 of a miniboss;
   - Gold Skulltulas, scrubs, Poe sisters and everything on the horde's "never placed" list (not in the pool);
   - the maps the horde skips (towns, Zora's Domain, Goron City, Gerudo Fortress, Hyrule Castle, Gerudo Training Ground (timed rooms), the collapse, the Sage room, the final battle, Haunted Wasteland child, the peaceful places: child Kokiri Forest, Kakariko), `Demo_` stages and the dream world;
   - the SoH special cases, by map and kind (`KEEP`): Dodongo's Cavern Lizalfos, Sacred Forest Meadow Wolfos, Forest Temple and Shadow Temple Stalfos, Water Temple Shell Blades and Spikes, Spirit Temple Iron Knuckles, Lost Woods Skull Kids; and in Dodongo's Cavern every Dodongo and Baby Dodongo (bomb-wall helpers), which are also never offered as a replacement there. Most of these are already out of the pool or referenced; the list is a second lock.
   - enemies other difficulty features added (only hashes present in the vanilla file are touched);
   - (v2) Deku Babas on child maps: they are the child's source of Deku Sticks and Nuts (torches, webs). They can still be a replacement there.
7. **Kill rule (beatability).** Each kind is tagged "Kokiri Sword alone is enough" or "needs more" (`HARD`: Armos, Wallmaster, Octorok, Freezard, Beamos, Shell Blade, Spike, Anubis; only the Wallmaster can actually come up now). Deku Sticks are never counted on: one hit breaks them. On a child map (any `_Child` map, the Deku Tree, Dodongo's Cavern, Jabu-Jabu, Bottom of the Well, the Spirit Temple) every replacement must be sword-only killable. In an adult dungeon, a room that holds an enemy counter or any enemy something refers to only takes sword-only kinds; outdoors the same within 30 units of one.
8. **Logic stays safe.** The item logic is not changed. A swapped enemy is never one a counter, group, link or event needs, so no door, chest or flag waits on it; the player can always walk past it or leave.

### Order
It runs after the 2x copies, boss minibosses and minions, the Zora ambush, special encounters and surprises, Cucco and gates, and just before the horde fill (above 2x). Reasons: the copy step keeps its kind list and random stream, so 1.5x and 2x stay byte for byte as before; any link a later-added feature makes to a vanilla enemy (the gates guards, encounters) is already in the files when the reference check runs, so such an enemy is left alone; and the horde sees the final kinds when it picks "home" kinds near existing enemies. A copy made by the 2x step keeps the original kind (it is not vanilla), so with both on a swapped enemy can stand next to a copy of what it used to be.

### Build report
With the setting on, the report has the feature note and one line: `Enemy randomizer swapped N enemies in M maps: <map> <count>, ...`. (`difficulty::worked` now returns notes; `slice/edit.rs` appends them.)

### Numbers (seed "game")
**v2:** 91 enemies swapped in 16 maps, of 117 candidates that have at least one option (78%). Kinds now used as replacements (15): Deku Baba 12, Poe 11, Like Like 11, Shabom 8, green Bubble 8, red Bubble 8, Biri 7, Torch Slug 6, ReDead 5, Guay 4, Ice Keese 4, Baby Dodongo 3, Keese 2, Wolfos 1, fire Keese 1.

| Map | v1 swaps | v2 swaps / candidates |
|---|---|---|
| Fire Temple | 22 | 18 / 22 |
| Dodongo's Cavern | 8 | 7 / 8 |
| Jabu-Jabu | 8 | 7 / 8 |
| Bottom of the Well | 8 | 6 / 7 (its Deku Baba is now kept) |
| Ice Cavern | 6 | 6 / 6 |
| Spirit Temple | 5 | 4 / 5 |
| Ganon's Castle | 5 | 3 / 5 |
| Shadow Temple | 2 | 3 / 4 |
| Forest Temple | 0 | 2 / 2 |
| Water Temple | 0 | 1 / 2 |
| Hyrule Field adult | 14 | 10 / 14 |
| Market adult | 13 | 9 / 13 |
| Graveyard adult | 3 | 8 / 11 |
| Graveyard child | 0 | 4 / 4 |
| Hyrule Field child | 0 | 2 / 3 |
| Desert Colossus adult | 0 | 1 / 1 |
| Desert Colossus child | 0 | 0 / 1 |
| Total | 94 in 11 maps | 91 in 16 maps / 117 |

v1 swapped every candidate that had another kind of its class in its own map, which was mostly the same few pairs (fire Keese to Keese 14, ReDead to Deku Baba 12, Guay to Poe 9, Biri to Shabom 8, Torch Slug to Like Like 8). v2 has about the same count but each map now gets a mix: the Fire Temple's 18 go to 9 different kinds (Poe, Ice Keese, Biri, Shabom, red Bubble, Deku Baba, ReDead, Like Like, fire Keese), adult Hyrule Field's 10 to Poe, Guay, Biri, Shabom and red Bubble.

**Why the count did not go up.** The pool is no longer the limit; the v1 candidate rules are. Of the 411 vanilla enemies of pool kinds in the maps we edit, 187 are free; the rest: 102 are referenced by an AI group (most also by the streaming groups `FarDeleteGroups` / `SimultaneousGroups`), 7 by another actor, 36 carry an event, game-data or drop key, 79 carry extra placement keys (`Name` 39, `Links` 34, `Presence` 26, `IsPhysicsStable` 9, `IsForceActive` 8). Of the 187 free ones, 29 have no other kind in their class (26 Octoroks, 3 red Tektites), 18 Skulltulas have none (they are on child maps or in counted rooms, where the Wallmaster, the only other ceiling kind, is not allowed), and the rest are in boss rooms, near minibosses, or child Deku Babas. Loosening any of these is a question for you (`suggested-improvements.md`): allowing `Presence` (22 enemies with only that extra key) and `IsPhysicsStable` (9) would add about 30, all still unreferenced.

Every swapped spot (map, kinds, room, position) is in `PLAN.md`.

Child dungeons, what is kept because something needs it (from the game-file test): Deku Tree (56 AI groups, no counter actor) 3 Deku Babas, 3 Skulltulas, 2 wall Skulltulas; Dodongo's Cavern (84 groups, 4 `Obj_EnemyCounter_A_09`) 3 Beamos, 2 Keese, 4 Lizalfos; Jabu-Jabu (96 groups, 4 `Obj_EnemyCounter_A_05`) 4 Bari, 10 Biri, 13 Shabom, 6 Stingers, 3 Tailpasaran, 2 Octoroks, Big Octo, 3 tentacles; Bottom of the Well (49 groups, 1 enemy counter, 1 silver rupee counter) 8 Keese, 2 Gibdos, 2 big green Bubbles, Dead Hand and hands, 1 Skulltula, 1 Wallmaster.

## Version 3 addition (20 Nov, Q14: yes)
Enemies whose placement also carries `Presence` or `IsPhysicsStable` (nothing else extra) may now be swapped, under the same rule as the others: nothing links to the placement (hash seen exactly twice, no event, game-data or drop key). Only the `Gyaml` and parameters change; the extra keys are kept as they were. Per-map load-list rule unchanged. Result for seed "game": 98 swaps instead of 91, 7 added: Bottom of the Well +4 (6 to 10), Dodongo's Cavern +1, Ice Cavern +1, Spirit Temple (child) +1. Other maps unchanged. Far fewer than the 30 expected: most of those placements are kinds the pool never touches (kept, boss-room, counted or hard kinds). Child maps still get only sword-only kinds and keep their Deku Babas and counted enemies. Left out: none by map; every swapped map passes the game-file tests (class, fit, no referenced hash, counted enemies of the child dungeons unchanged). Not run in the game: load-test Bottom of the Well, Dodongo's Cavern (black screen history), Ice Cavern and Spirit Temple child first. Exe: `<playtest folder>\enemy-rando\ootrr.exe`. Tests: `difficulty` 215, `settings` 106 passed.

## How it was tested
- v2 unit tests (`swap.rs`): kinds from other maps are offered and a room of 12 Keese becomes at least 3 kinds; fire Keese never leave home, Guays stay outdoors, ceiling kinds indoors, a Poe never becomes a Keese; blasters stay away from bomb walls and the Water Temple gets no new walkers; parameters from another map lose their place keys; about four in five change (280 to 360 of 400) and with share 0 nothing changes; child Deku Babas stay and can still be a replacement.
- v1 unit tests, kept: the class is kept and the new kind's parameters are used; linked, counted, evented and drop-carrying enemies are never swapped; boss rooms and miniboss surroundings are left alone; child maps and counted rooms only get sword-only kinds (adult dungeons without a counter can get a Wallmaster); same seed same swaps, another seed differs; no boss, miniboss or never-placed kind in the pool.
- Game-file tests over all maps: only free vanilla enemies change, nothing else in any file; nothing referenced changed; class kept; Octoroks and Leevers never change; the new kind fits the map (`fits`), is not on the never-placed list, and fire Keese only where they live; Keese only replace Keese; parameters from another map carry no place key; child maps keep their Deku Babas; between 70 and 90 per cent of the candidates change and at least 12 kinds are used; child maps only sword-only kinds; room and rotation kept, height within 7; no event, game-data or drop key added; deterministic; another seed differs; with the setting off the difficulty stage writes nothing; the stage's report line matches. A second test lists the counted actors of the four child dungeons (above) and checks none changed.
- v2: `cargo test -p ootrr-core difficulty` 215 passed, `settings` 106 passed (includes the default settings string), release build copied to the exe above. Not run in the game at all.

## How to test it in the game
Turn on "Enemy randomizer" only (with `skip_intro`, `skip_cutscenes` all, `faster_chests`), seed "game". Load every map in `PLAN.md` (dungeons first) and look at the swapped spots listed there: does the new kind appear, stand on the ground (or fly) where expected, fight and die? Check that the counted rooms in the child dungeons still open. Then play the Fire Temple and Hyrule Field adult a while.

## Risks not settled from the files
- (v2, main risk) Kinds new to a map. The files show no load list other than the placements, and the horde's new kinds were seen in Hyrule Field, but no v2 swap has been seen in the game. Fire Temple, Dodongo's Cavern and Jabu-Jabu get the most kinds that never lived there. Load-test first (PLAN.md).
- (v2) Shabom (`Enemy_Shabom_AlwaysRespawn`), Biri and Bubbles now float outdoors (Hyrule Field, Graveyard, Desert Colossus) and Poes in fire and water dungeons: odd-looking but no rule says they cannot.
- (v2) Swapped enemies keep their hash, so they stay in the map's streaming groups (`FarDeleteGroups`, `SimultaneousGroups`) exactly as before; only unreferenced placements are touched, so no group membership changes.
- A donor's remaining `Dynamic` keys may mean something only where the donor stands (e.g. a Keese `IsCreateOnSurface` or Bubble ellipse radii): copied as they are; from another map the place keys listed above are removed.
- Whether the remake loads an actor pack per map or per room: a kind that lives only in one room of a dungeon may not be loaded in another room.
- Fliers that perched on walls or hung from ceilings keep that spot with a new kind (v2: a non-Keese spot never becomes a Keese, but a Keese spot can become a Bubble, Poe, Biri or Shabom).
- SoH's timed room in Jabu-Jabu is not identified in our data (Jabu is child, so only sword-only kinds land there; v2: 7 Biri become Shaboms, Bubbles and a Poe).
- Market adult (v2: 9, ReDeads become Torch Slugs, Deku Babas, Like Likes and a Baby Dodongo) is a story area; Graveyard adult is close to the Shadow Temple entrance.


## Moved from STATUS.md (20 Nov): randomizer v1 and v2

- **Hands-on session 4 (20 Nov late afternoon), seen by the user:** gates without the sword (absent), with the sword (stay when walked up to: the fix works), the guard kill drops the barrier; the Zora ambush works with the fix; the spawn combo; lose heart on death. Enemy randomizer v1: works but is too subtle ("boring"). v2 built (``b461862``, not played): 91 swaps in 16 maps, into 15 kinds; 78% of the 117 enemies the safety rules allow; the Fire Temple's 18 go to 9 kinds. The count is limited by the safety rules, not the pool.

  - **Enemy randomizer v2:** all 16 swapped maps load, Dodongo's Cavern included, and the new kinds are present at every planned spot checked. Movement and walls not judged.

## Dodongo's Cavern (21 Nov)
Seed handson9 swapped 8 enemies in Dodongo's Cavern, all Keese (Fire Keese and Keese turned into Bubbles, Biri, Poes and similar). The 12 Baby Dodongos, 5 Dodongos and 5 Armos were left, because Dodongo kinds are kept in that dungeon. Baby Dodongos are now allowed to be swapped out (never swapped in), which brings the seed to 15 swaps there. Dodongos and Armos still keep their kind.

## Fix: Deku Babas the logic counts on are never swapped (24 Nov, branch `fix/swap-forest-babas`)
**The bug.** The item logic counts Deku Babas as a source of Deku Sticks and Nuts: `data/logic/World` has `Deku Baba Sticks` and `Deku Baba Nuts` locations (vanilla items `Deku Stick Drop` / `Deku Nut Drop`, `data/logic/vanilla.json`) in the Deku Tree lobby, in Kokiri Forest outside the Deku Tree (adult too: "is_adult and not entrance_shuffle") and in both outdoor courtyards of the Forest Temple. The randomizer only kept Deku Babas on child maps (`swap_list`: `g.child && SOURCES.contains(..)`, from 2a2fc47, 21 Nov, "Difficulty rc 17"; the doc's intent was "they are the child's source of Deku Sticks and Nuts"). The Forest Temple is an adult map, so its Deku Babas were swapped (seed `game`: to a ReDead in room 14 and a Like Like in room 12). With the setting on, a seed whose logic relied on the Forest Temple for sticks or nuts (most likely with dungeon entrances shuffled or with No ammo drops) could lose that source.

**Every enemy-sourced logic location (from the files, 24 Nov).** A test reads every key under `locations` and `events` in `data/logic/World/**/*.json` and matches it against a table of enemy names (every kind in the game, from Deku Baba to Peahat). Only seven match: `Deku Baba Sticks` and `Deku Baba Nuts` in `Deku Tree.json`, `Forest Temple.json` and `Kokiri Forest.json`, and `Big Poe Kill` in `Hyrule Field.json`. Big Poes (`Enemy_Poe_Big`) are never in the randomizer's pool. Others that look related are not enemy drops: `Defeat <boss>` events (bosses are never swapped), `Market 5 Big Poes` and `Sell Big Poe` (the Poe buyer), Gold Skulltula tokens (never swapped), `... Like Like Room` and similar region names.

**The fix.** A Deku Baba keeps its kind in every map (`SOURCES.contains(..)` without the child-map condition). Measured over 20 seeds on the unfixed code: 28 Forest Temple and 35 adult Market Deku Babas changed kind; with the fix none do (2108 swaps over the same 20 seeds, none of a Deku Baba). The adult Market's Babas are not in the logic but are kept too (one rule, and they drop sticks and nuts like any other). Deku Babas can still be chosen as a replacement for another kind. No Kokiri Forest Baba changed in those 20 seeds on the unfixed code either (child Kokiri Forest is a peaceful map the randomizer skips; the adult ones were never picked), so the fix is also a guard for them.

**Tested.** `cargo test -p ootrr-core difficulty::swap` with the game files (15 pass, 0 fail): `the_logic_names_only_known_enemy_sources` (the list above is exactly what the logic holds, and each kind is kept or outside the pool; a new enemy-named logic location fails it until it is handled), `no_enemy_the_logic_counts_on_changes_in_twenty_seeds`, and the existing game-file test now checks no Deku Baba changes in any map. Seed `game` now swaps 102 enemies in 15 maps (the Forest Temple drops out). Not played in the game, and there is no tester plan for it yet.

**Offline check of the built files.** `the_staged_forest_temple_keeps_every_deku_baba` runs the whole difficulty stage for 20 seeds (15 with only the Enemy randomizer on, 5 with More enemies 2x as well, so the Forest Temple map is rewritten), and looks up every Deku Baba the game places in the Forest Temple by its hash in the staged map files. The game places 4 there. With the randomizer alone the mod no longer holds a Forest Temple map file at all (60 of the 80 lookups: the game's own file is used, so the Babas are the game's); in the 5 builds that do rewrite the map, all 20 were read back and are still Deku Babas. The same can be done by hand on a built mod: unpack `Banc/ForestTemple/ForestTemple_Static.bcett.byml.zs` (and `_Dynamic` if the mod has it) and compare the `Gyaml` of the `Enemy_Dekubaba` actors with the game's file, hash by hash. On the unfixed code seed `game` turned the ones in rooms 12 and 14 into a Like Like and a ReDead.

**The logic test fails on purpose when upstream adds an enemy-named location.** `the_logic_names_only_known_enemy_sources` compares the logic's enemy-named keys with a hard-coded list of seven. A new one (say `Keese Kill` or a Deku Baba source in another region) fails the test until someone decides whether the randomizer must keep that enemy and adds the key to the list.

## Any kind: enemy randomizer with logic, stage 1 (25 Nov, branch `feature/enemy-randomizer-logic`)

### Request
From the upstream maintainer, on the Difficulty page's Enemy randomizer: "Enemy randomizer with logic could likely go here, not just randomize enemies within a sub type." The user put it on the "do it" list (25 Nov). What the maintainer will test (25 Nov, via the user): "Biggest things to test for specifically regarding enemy randomizer is. 1: Make sure you can't soft lock a room/can Navi warp out. 2: Logic behind it as well."

### Interpretation
- An improvement to the existing setting, not a new one. `enemy_randomizer` (number 150) was a checkbox; it is now a choice: **Off** (default), **Same ground** (what the checkbox did, unchanged), **Any kind** (new).
- "Any kind" lets an enemy become a kind from another ground class: walkers become fliers, walkers of another class, and fliers become walkers where there is floor. Rooms where an enemy matters to progress keep their enemies, so the item logic stays exactly as it is (stage 1). Making kill rooms join the pool with a per-seed logic rule is stage 2 (below: not built).
- Upstream hides the Enemy randomizer on the settings page (commit 79463e77, "Menu: hide Enemy randomizer and warn on the Difficulty page", 22 Nov: `menu::HIDDEN`). This branch keeps it hidden; showing it again is the maintainer's call. Presets and settings strings reach it as before.

### Settings string and old files
- The choice keeps the checkbox's wire value: a checkbox writes byte 1 for on, a choice writes its index as a varint, and "Same ground" is index 1, so a string made with the old checkbox on reads as "Same ground" and "Same ground" writes the very same string. Off is the default and writes nothing, so the default settings string is unchanged.
- A settings file or a preset file (JSON) that still says `"enemy_randomizer": true` or `false` reads as "ground" or "off". This uses the same kind of one-off migration upstream already has for a changed setting (`door_gate::legacy`, which turns the retired Open Door of Time checkbox into the Door of Time choice): a function owned by the feature, `swap::legacy`, called by the readers. Here it runs where each JSON value is read, before the value is checked, in `Schema::from_json` (settings files, the web page, the CLI) and `Preset::from_json` (built-in presets, `presets::load_dir`, `settings-dump --presets`). Only this setting's id is mapped, so every other setting still refuses a true/false. The settings string needs nothing (above).
- The first version of this change added a `Setting::was_toggle` field instead, and only mapped settings files: a preset file with the old value failed, and `load_dir` then refused the whole presets folder ("expected a choice value"). Replaced by `swap::legacy`, which adds no field to the shared settings model.
- Tests: `difficulty::tests::the_enemy_randomizer_choice_keeps_the_strings_and_files_of_its_old_checkbox` builds the schema with the old checkbox, encodes it with the box ticked, and checks the new schema's "ground" encodes to the same string and decodes back to Same ground; off gives the default string; "any" gives a different string. `an_old_enemy_randomizer_checkbox_loads_through_every_reader` loads true and false through a settings JSON, a preset text, a presets folder (`load_dir`) and a settings string, and reads back Same ground and Off from each. `presets::tests::an_old_checkbox_value_in_a_preset_still_loads` (a true/false for another choice is still refused); the CLI's `settings_cmd::tests::a_presets_folder_with_an_old_checkbox_value_dumps` runs `settings-dump --presets` on a folder holding such a preset.

### How Any kind works (`difficulty/swap_any.rs`, chosen in `swap::made_as`)
The candidates are the Same ground option's (`swap::free`: a vanilla placement with plain keys that nothing refers to, no event, game-data or drop key; not a boss or miniboss or near one; not a kept kind; not a Deku Baba, which the logic counts on for sticks and nuts), with more taken out and a wider choice of replacements:
1. **Rooms that matter keep every enemy.** A dungeon room with a door that locks until its enemies are beaten (`IsDisableSaveAndWarp: true`; 45 such doors in 13 maps, list in the `fix/navi-warp-keeps-saving` investigation) or with an enemy counter is skipped whole, and outdoors anything within 30 units of a locking door (the rooms under the graves in the Graveyard) or a counter. Every enemy a counter, AI group, link or event names was already left alone.
2. **The medium is kept.** Ceiling, water and sand enemies (Skulltula, Wallmaster, Octorok, Leever) only change within their class; perching Keese only replace Keese (as before).
3. **Walkers** (flat, gentle and any-slope classes) can take:
   - a non-perching flier (Poe, green or red Bubble, Biri, Shabom, Guay outdoors), raised to its usual height above the walker's floor;
   - a walker of any ground class where the navigation mesh (`ground::load`) has floor right under the spot and the new kind's own slope, ring and wall-clearance limits hold there (the horde's `limits`: the same checks More enemies uses to place a kind); with no mesh, only a kind at least as tolerant of slopes as the old one.
4. **Fliers that do not perch** can come down to walk where the mesh has floor within 1 unit under their usual height and the new kind fits there, never in a map with lava. A map has lava when one of its placements names a lava actor (`Gyaml` containing `Lava`: lava planes, lava sets, lava damage areas), read from the map files at build time. Of the maps the randomizer edits that gives Dodongo's Cavern, the Fire Temple, Death Mountain Trail and Crater (child and adult) and Ganon's Castle (the fire trial); Gerudo Training Ground has lava too but is skipped whole. The first version listed only the Fire Temple and Death Mountain Crater.
5. **Big kinds** (Like Like, Wolfos, Floormaster, Dodongo, ReDead) only replace a small one with at least 4 units to the nearest wall and no other big enemy (the game's own or one placed by the swap) within 25 units.
6. **Near an arrival point** (within 30 units of a StartPos, warp point or entrance anchor; the horde's list) a swap keeps the ground class, as Same ground does, and never turns a small kind into a big one (a Torch Slug next to an entrance no longer becomes a Like Like, which is of the same class).
7. **No new Like Like where the logic can ask for a tunic**: the Fire Temple, Death Mountain Crater, the Water Temple, Gerudo Training Ground and Ganon's Castle (`TUNIC_MAPS`). The game's own steal takes an equipped Deku or Hylian Shield, and its code also knows the Goron and Zora Tunics (feature 32, `32-shield-eating-like-likes.md`); a Like Like gives what it took back when it dies. The Mirror Shield cannot be taken, so the first version's reason ("it eats the Mirror Shield") was wrong, and its Spirit Temple guard is dropped: the Spirit Temple can get a new Like Like like any other map. The tunic guard stays because losing the Goron Tunic in a hot room can kill Link before he beats the Like Like. Whether the remake's steal really takes a tunic is not seen in the game (only shields were, in feature 32). Same ground has no such guard (it can turn a Torch Slug in the Fire Temple into a Like Like, as it did before this branch).
8. The rest is as before: child maps only get kinds the Kokiri Sword alone can beat; fire Keese only where the map has them; Guays outdoors only; Dodongos and Baby Dodongos away from bomb walls; the Water Temple only gets fliers or kinds it has; about four in five candidates change; new kinds are spread so a room gets a mix. Each placement's draw comes from `seed | enemy-randomizer-any | map | hash`, so one enemy's choice does not depend on the file order.

Same ground (`swap::swap_list`) is untouched: `swap::made` and the stage with "ground" go through the same code and random stream as before.

### Game files a build reads
Any kind reads the navigation meshes (`Phive/NavMesh` and `Phive/StitchedNavMesh`). Neither folder was in `required::TREES`, the list of folders the web page unpacks from a game package (.nup or .nx) before it builds, so a build from a partly unpacked package found no mesh, took the no-floor path, and gave other enemies for the same seed than a build from a full game folder. Both folders are now in `TREES` (846 files, 34 MB; the unpacked part grows from about 300 MB to about 335 MB for every build, since the list does not depend on the settings). `required::tests::every_navmesh_file_the_ground_reader_opens_is_unpacked` checks both folders are in the list and, with the game files, that every file under them is unpacked. As a second guard, Any kind refuses to build when either folder is missing (`swap::need_floor`: "the enemy randomizer's Any kind needs the navmesh files"), so two users never get different enemies for one seed. The only caller of `required::unpack` is `web/src/game_source.rs` (`unpack_set`).

More enemies on nightly reads the same meshes (`horde.rs`, `ground::load` in the fill) and had the same gap upstream. The `TREES` change closes it for both; the refusal is only for Any kind (More enemies' no-mesh path is upstream's and not changed here).

### Exclusions per dungeon (game files, `no_locked_or_counted_room_changes_and_every_new_kind_has_its_pack_in_twenty_seeds`)
Enemies of pool kinds the game places in the maps the randomizer edits, and why they are not candidates for Any kind. "Locked or counted" is the new rule; the other columns were already kept by Same ground.

| Area | Pool kinds | Referenced (counter, group, link, event) | Boss or miniboss room or near one | Locked or counted room | Kept kind or logic source | Free |
|---|---|---|---|---|---|---|
| Deku Tree | 17 | 6 | 0 | 2 | 6 | 3 |
| Dodongo's Cavern | 30 | 0 | 11 | 3 | 0 | 16 |
| Jabu-Jabu | 35 | 21 | 2 | 0 | 0 | 12 |
| Forest Temple | 21 | 11 | 4 | 2 | 1 | 3 |
| Fire Temple | 60 | 34 | 4 | 5 | 0 | 17 |
| Water Temple | 3 | 0 | 0 | 1 | 0 | 2 |
| Shadow Temple | 26 | 17 | 0 | 1 | 0 | 8 |
| Spirit Temple | 20 | 13 | 0 | 5 | 0 | 2 |
| Bottom of the Well | 21 | 6 | 0 | 1 | 1 | 13 |
| Ice Cavern | 9 | 2 | 0 | 4 | 0 | 3 |
| Ganon's Castle | 29 | 20 | 4 | 2 | 0 | 3 |
| Hyrule Field | 34 | 13 | 0 | 12 | 0 | 9 |
| Graveyard | 23 | 8 | 0 | 10 | 0 | 5 |
| Market | 13 | 0 | 0 | 0 | 2 | 11 |
| Zora's River | 10 | 0 | 0 | 1 | 0 | 9 |
| Zora's Fountain | 6 | 0 | 0 | 0 | 0 | 6 |
| Gerudo Valley | 11 | 6 | 0 | 1 | 0 | 4 |
| Desert Colossus | 6 | 4 | 0 | 0 | 0 | 2 |
| Kokiri Forest, Death Mountain Trail and Crater, Sacred Forest Meadow, Haunted Wasteland | 59 | 59 | 0 | 0 | 0 | 0 |

(Child and adult copies of an area are added together. Gerudo Training Ground, towns and the peaceful places are skipped whole, as before.)

### What it gives (seed "game")
73 enemies changed in 14 maps (Same ground: 102 in 15): Dodongo's Cavern 14, Fire Temple 12, Bottom of the Well 8, adult Market 8, Jabu-Jabu 7, adult Hyrule Field 7, adult Graveyard 5, Ice Cavern 3, Shadow, Spirit and Water Temple 2 each, Ganon's Castle 1, Desert Colossus 1 child and 1 adult. Fewer than Same ground because the locked and counted rooms no longer change. Over 20 seeds: 1468 swaps, 250 of them across ground classes, into 16 kinds (Shabom 201, red Bubble 185, Deku Baba 177, Biri 151, Poe 150, green Bubble 147, Torch Slug 84, Like Like 65, Ice Keese 63, red Tektite 51, Keese 48, Baby Dodongo 43, Wolfos 36, fire Keese 24, Guay 23, ReDead 20). After the review fixes (25 Nov) the arrival, lava and tunic rules turned some Like Likes and ReDeads into Deku Babas; the count per map is unchanged.

The report the test prints (`the_report_lists_every_changed_room_with_its_enemies_and_rule`), one line per changed room, sample for seed "game":

| Map | Room | Changes | Rule |
|---|---|---|---|
| Dodongo's Cavern | room 2 | Baby Dodongo -> green Bubble, Like Like, Shabom, red Tektite | unchanged: no locking door, counter, group or link waits on these enemies |
| Dodongo's Cavern | room 3 | Keese -> fire Keese, Ice Keese, green Bubble | unchanged |
| Dodongo's Cavern | room 20 | Baby Dodongo -> Biri, red Tektite x2 | unchanged |
| Fire Temple | room 5 | Torch Slug -> Deku Baba x2 | unchanged |
| Fire Temple | room 21 | Keese -> Poe x2, green Bubble, Ice Keese | unchanged |
| Fire Temple | rooms 4, 27 | Torch Slug -> ReDead | unchanged |
| Hyrule Field adult | near -140 147 32 | Poe -> Guay | unchanged |
| Hyrule Field adult | near -4 146 409 | Poe -> Deku Baba (came down to the floor) | unchanged |
| Market adult | the square | ReDeads -> Like Like x2, Baby Dodongo x2, Poe, Deku Baba x2, Torch Slug | unchanged |

### 1. Soft-locks and the Navi trip out
- **No locked room's enemies change with Any kind.** Over 20 seeds, every swap is checked against the room it is in: none is in a room with a locking door or an enemy counter, nor within 30 units of one outdoors, and none is an enemy anything refers to (`no_locked_or_counted_room_changes_...`, 1468 swaps checked). So a room that locks its doors still holds exactly the game's enemies, which the logic already accounts for, and every room whose enemies changed has no door that waits on them: the player can always leave.
- **Return with Navi is the escape from a locked room**, with the fix `fix/navi-warp-keeps-saving` (#71, #72; feature doc 75): the trip leaves the room's "saving and warping off" section, so saving works afterwards. The feature relies on it. The working branch `feature/enemy-randomizer-logic` has it merged in (35fa1326) for test builds; the PR branch `pr/enemy-randomizer-any-kind` does not carry it and depends on it. The trip is refused only while a minigame timer counts.
- **States a swap could create.** A swap can bring a Like Like (grabs Link and eats a shield), ReDead (freezes him), Floormaster (grabs) or Biri (shocks) to a spot that had none; each lets go after a short time or a button mash, so no state lasts. None of the pool kinds starts an event that never ends. Whether the Navi button answers during a grab is not known from the files (not tested); after the grab it does. In the locked rooms nothing changes, so no swapped kind can be there.
- **Tester plan** (`<playtest folder>\enemy-rando-logic\PLAN.md`): with the Any kind mod, enter three locked rooms (the Deku Tree scrub room, Dodongo's Cavern room 5, the Forest Temple Floormaster room 22), read the door's lock, take the Navi trip, check Link arrives at the dungeon entrance and a manual save writes a file. Those rooms keep their enemies, so they test the Navi fix in this build, not a swapped room. Added after review (second mod set): a room whose enemies did change and that has a shutter, read with the new enemies alive (the door must not be locked), then the Navi trip and a save; and one visit per room that receives a kind new to its map in Dodongo's Cavern and the Fire Temple (the King Dodongo black screen history), each checking that frames advance and the new enemy is listed and moves.

### 2. Logic
- Stage 1 changes no logic rule. The seed generator does not read the setting at all: `every_built_in_preset_generates_the_same_seed_with_the_option_on` generates every built-in preset with the option off and with Any kind, two seeds each, and checks the placements, the entrances and the spoiler's playthrough spheres are identical (only the settings string differs). Since no enemy a door, chest, counter, group or logic event waits on changes (above), the playthrough never needs a kill the vanilla rule did not already cover.
- The logic's enemy-named locations (Deku Baba sticks and nuts, Big Poe) are kept as before (`the_logic_names_only_known_enemy_sources`).

### Stage 2 (kill rooms join the pool with per-seed rules): not built
What it needs, from `docs\research-enemy-randomizer-with-logic.md` and this branch's reading:
1. **The generator has no game files.** Seeds are generated without the romfs (`generate_data` works from `Data` and settings); the swap runs at build time with them. A per-seed rule needs the swaps to be planned at generation time from a shipped catalog of enemy spots (identifiers only, like `pots_catalog.json`: map, hash, kind, room, class, who refers to it, gate id), refused at build if the romfs disagrees.
2. **A hand map from each kill gate to the logic spots it unlocks.** Chests join through `data/locations.json` hashes (the research found 45), but doors are logic exits with no link to the game files: about 70 gates to map by hand once.
3. **A kill table in the logic's words.** The research's table (section 3b) gives, per kind, the child and adult rule (`kill_<kind>` helpers, new names because the engine rejects a redefined helper); the game's damage files say what cannot hurt a kind, not what kills it, and disagree with the logic on Freezard, Armos and Beamos (to see in the game first).
4. **An exit rewrite** in `slice/logic.rs`'s spec step (the skull-rule pattern only walks locations), ANDing the gate's `kill_<kind>` terms onto its chest locations and exits; and a 50-seed beatability test with the option on.
5. **Unknowns that need the game:** whether a room script with a typed enemy node (`ActorLogicEnemyKeese`, `...ReDead`, `...BubbleBase`, `...Tektite`...) still opens when its enemy is another kind, and whether a counter counts splitting or respawning kinds.
No hidden option was added for it: an option with nothing behind it would be refused by `check` and is dead code until stage 2 exists.

### Tests (25 Nov)
- Unit (`swap_any.rs`): walkers become fliers or other walkers on open floor (at least 3 classes over 4 seeds, heights at floor or the flier's lift); without a floor a walker only takes a looser walker or a flier, and a big kind only of its own class; a flier comes down only over a floor, never in a map holding a lava actor, and a Keese never; locked and counted rooms keep every enemy (dungeon room and the Graveyard's 30-unit rule); a big kind needs room and 25 units from other big ones; near an arrival a swap keeps its class and never grows (8 seeds next to a StartPos: no big kind; the same row away from it: some); no new Like Like in any tunic map over 8 seeds, while the Spirit Temple does get one; each placement has its own random stream, the same seed gives the same swaps. `swap::tests::any_kind_refuses_game_files_without_the_navmesh`.
- Game files: the exclusion table above; 20 seeds of Any kind: no change in a locked or counted room, each changed placement was free, not barred, not a Deku Baba; each new kind has its actor pack `Pack/Actor/<kind>.pack.zs` and fits the map; water, sand and ceiling kinds keep their class; Keese only from Keese; the maps with lava (printed: both Death Mountain Crater and Trail maps, Dodongo's Cavern, the Fire Temple, Ganon's Castle; never the Forest Temple or Hyrule Field); no flier brought down in a lava map; no new Like Like in a tunic map; no small kind grown into a big one within 30 units of an arrival; child maps only sword-only kinds; room kept, x and z kept, height within 7; only the swapped actors differ in each file.
- Same ground is byte-identical to before: `the_same_ground_option_writes_what_it_wrote_before_on_twenty_seeds` hashes every file the option writes for 20 seeds; the pin (`data/pins/enemy_randomizer_same_ground.json`) was written by the same test on `fix/swap-forest-babas` (b8054fd, the code before this branch) and this branch matches it.
- Presets: every built-in preset generates with Any kind, with the same placements as with it off.
- `cargo test -p ootrr-core difficulty` 319 passed, `settings` 113 passed (with the game files). After the review fixes (25 Nov): `difficulty` 323 passed, 1 ignored; `settings` 114 passed; the swap and required filters 45 passed; `cargo test -p ootrr settings_cmd` 3 passed.
- Default output (working branch, with the Navi fix merged in): a default build is byte-identical to a build of `fix/navi-warp-keeps-saving` (#75) and differs from nightly dda8087 only in `Event/EventFlow/NaviHint.bfevfl.zs` and its size-table entry, which is #75's change (Return with Navi defaults to on); the default seed file is identical.
- `cargo test --workspace` with the game files: 1726 passed, 1 failed, 6 ignored in the core library, every other crate passed. The failure, `deku_bridge::tests::a_seed_build_with_the_toggle_writes_the_same_two_packs_and_a_covering_size_table`, passes when run alone on this branch and on nightly dda8087: it builds into a fixed folder in the system temp directory, which other test runs on the same machine were using at the time.
- After the review fixes (25 Nov): `cargo test --workspace --exclude ootrr` on the working branch with the game files: core 1733 passed, 0 failed, 6 ignored; every other crate passed (the `deku_bridge` seed-build test passed this time). Default output of the PR branch: the default preset, seed `def`, built with the PR branch's exe and with nightly dda8087's: the seed files and all 288 mod files are byte-identical.
- Branches (25 Nov): the working branch `feature/enemy-randomizer-logic` holds the merges (nightly, the Navi fix, the Deku Baba fix) and is what test builds come from. `pr/enemy-randomizer-any-kind` is the PR branch: nightly dda8087, the Deku Baba fix `fix/swap-forest-babas` merged (a dependency its code is built on), then only this feature's commits, cherry-picked.
- Not played in the game. The load test plan is `<playtest folder>\enemy-rando-logic\PLAN.md`.

### How to test it in the game
Build with Enemy randomizer "Any kind" only (plus `skip_intro`, `skip_cutscenes` all, `faster_chests`), seed "game". The build report lists the changed count per map. Load Dodongo's Cavern, the Fire Temple, adult Hyrule Field and the adult Market: the new kinds should stand on the floor or fly where the old ones were, fight and die. Enter a room whose door locks (the Deku Tree scrub room): its enemies are the game's own; Return with Navi takes you to the entrance and saving works afterwards.

### Unknowns
- Kinds new to a dungeon in every room (per-map or per-room pack loading): every new kind has its pack, and Same ground's new kinds were seen loading in 16 maps (22 Nov), but no Any kind swap has been seen.
- A walker on another class's spot (a Like Like where a Torch Slug stood): the mesh check says the floor and walls allow it; whether it paths and stays in the room is for the game.
- Poes and Bubbles brought outdoors or down to walk-level spots, child Poes and red Bubbles with the sword alone (research section 7).

## MR Drafts

### Initial MR Draft
**Title:** Improved Difficulty > Enemy randomizer Fix: keep the Deku Babas the logic counts on for sticks and nuts

The item logic counts the Forest Temple's Deku Babas as a Deku Stick and Nut source, but the Enemy randomizer only kept Deku Babas on child maps, so it could swap them away. Deku Babas now keep their kind everywhere, and a test checks the logic's enemy-sourced locations against what the randomizer may change. Only changes seeds with the Enemy randomizer on.

To know before merging:
- Deku Babas the logic does not count on are kept too (the adult Market's, for one): one rule for the kind. Deku Babas can still be chosen as a replacement.
- The setting's text in the build report (`swap::NOTE`) changed to say so. The tooltip on the settings page is unchanged.
- The test `the_logic_names_only_known_enemy_sources` hard-codes the seven enemy-named logic keys and fails when upstream adds one. That is by design: the new key has to be looked at.
- Not played in the game.

For details about implementation and testing, see difficulty-mod/docs/features/26-enemy-randomizer.md.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

### 2nd MR Draft
**Title:** Improved Difficulty > Enemy randomizer Improvement: Any kind, enemies change across ground classes away from the rooms the logic needs

Base: `nightly` (dda8087). The Enemy randomizer becomes a choice: Off, Same ground (what the checkbox did, with the same settings string) and Any kind (new): walkers can also become fliers or walkers of another class where the navigation mesh shows room, and fliers walkers where there is floor below. No room that waits on its enemies has any of them changed: rooms with a door that locks until they are beaten, rooms with an enemy counter, and every enemy a counter, group, link or event names keep the game's enemies (checked over 20 seeds). The item logic is unchanged (every built-in preset generates the same seed with it on).

Depends on:
- The Deku Baba fix (branch `fix/swap-forest-babas`, the Initial MR Draft above): its commits are in this branch's history and should go in first. Same ground writes byte for byte what it wrote on that branch (20 seeds hashed); against nightly it differs by that fix only.
- The Navi warp fix (branch `fix/navi-warp-keeps-saving`, for #71 and #72): Return with Navi is the way out of a locked room and saving works afterwards only with it. Not included here.

To know before merging:
- The setting changes from a checkbox to a choice (number 150 kept). Old settings strings, settings files and preset files with true/false still load, through a one-off `swap::legacy` like `door_gate::legacy` (no new field on the settings model).
- `Phive/NavMesh` and `Phive/StitchedNavMesh` join `required::TREES` (about 34 MB more to unpack, for every build): Any kind reads them, and without them a build from a partly unpacked package gave other enemies for the same seed. Any kind now refuses to build without them. More enemies reads the same files and had the same gap.
- No new Like Like in a map where the logic can ask for a tunic; the Spirit Temple guard of the first draft is gone (the game's steal never takes the Mirror Shield).
- The setting stays hidden on the settings page, as upstream set it (79463e77).
- Kill rooms with per-seed logic rules (stage 2) are not in this MR.
- Not yet seen in the game: a kind new to a map loading in every room it is placed in, and swapped walkers staying in their room. Not played by a person.

For details about implementation and testing, see difficulty-mod/docs/features/26-enemy-randomizer.md.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
