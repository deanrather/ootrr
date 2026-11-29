# Enemy randomizer

Setting `enemy_randomizer` (number 150, was 138 before rc 19), a checkbox until 25 Nov, now a choice Off / Same ground / Any kind / Any kind, with logic (see "Any kind" and "Any kind, with logic: stage 2" below), on the Difficulty page, Enemies section, after "More enemies". Default off. Code: `randomizer/core/src/difficulty/swap.rs`. Branch `feature/enemy-randomizer` from `playtest/next`, worktree `worktree enemyrando`. Exe: `<playtest folder>\enemyrando\ootrr.exe`. Version 2, built 20 Nov (after your v1 play) by an Opus agent with no game run (the user was playing). Load-test plan: `<playtest folder>\enemyrando\PLAN.md`.

## Request
20 Nov: "new feature: enemy randomizer", like Ship of Harkinian's. The design is "Our design proposal" in `docs\research-soh.md`.

Correction from another modder, endorsed by you (20 Nov): in this remake a Deku Stick breaks after one hit, so a child may have no sword and zero or one stick. Sticks are never counted on to kill anything; for child maps "killable" means killable with the Kokiri Sword alone. Any room or flag that needs enemies killed (room-clear counters, enemy groups that open doors or chests, events waiting on kills) keeps its original enemies untouched, and a game-file test lists the counted actors of each child dungeon and checks none changed.

## Interpretation
- Like SoH's "Random (Seeded)": each placed ordinary enemy may become another kind, fixed by the seed. The build edits the map placement files at build time (data only), so it works on every runtime.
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
4. **How many and which (v2).** Each candidate with at least one option changes with chance 80 in 100 (`SHARE`), so about four in five change and one in five keeps its original kind. The new kind is drawn with weights that favour kinds the room does not have yet: weight 12 / (1 + 2 x that kind's count in the room), at least 1. "Room" is the dungeon room index, outdoors a 40-unit square. Counts start from the vanilla enemies there and follow each swap.
5. **Parameters.** The new enemy gets the `Dynamic` of a placement of the new kind: the map's own if the kind lives there, otherwise the best one from any map (plain-keyed ones only, preferring one that nothing references, then the one with fewest keys), with event, game-data, drop and room keys removed. Parameters taken from another map also lose keys that only mean something where they came from (`PLACE_KEYS`: the ReDead `IsBottomOfTheWell`, named perception ranges, the Keese jump-out, the Bubble `ApperMinHeightLimit`, and any key with "Territory" in its name, such as `Enemy_Tektite_Red_CustomTerritoryName`: a red Tektite built from a Hyrule Field donor carried the name `HyruleField_NearKakariko` into the Shadow Temple, Dodongo's Cavern and the Fire Temple, seen in built mods by the review of 27 Nov; the Same ground run over the game files showed no such copy). Its original room index is put back. Its own old kind-specific keys are dropped. Hash, physics id and position stay; so does the rotation, except when a Keese (any of the three, all in `horde::PERCHERS`) becomes a kind that does not perch (see "Perched Keese" below). Fliers and ceiling kinds are raised or lowered by the difference of their usual height above the floor (`horde` lift values, e.g. Keese 3.5 to Bubble 1.5 moves it down 2), except for that same case.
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

**Why the count did not go up.** The pool is no longer the limit; the v1 candidate rules are. Of the 411 vanilla enemies of pool kinds in the edited maps, 187 are free; the rest: 102 are referenced by an AI group (most also by the streaming groups `FarDeleteGroups` / `SimultaneousGroups`), 7 by another actor, 36 carry an event, game-data or drop key, 79 carry extra placement keys (`Name` 39, `Links` 34, `Presence` 26, `IsPhysicsStable` 9, `IsForceActive` 8). Of the 187 free ones, 29 have no other kind in their class (26 Octoroks, 3 red Tektites), 18 Skulltulas have none (they are on child maps or in counted rooms, where the Wallmaster, the only other ceiling kind, is not allowed), and the rest are in boss rooms, near minibosses, or child Deku Babas. Loosening any of these is a question for you (`suggested-improvements.md`): allowing `Presence` (22 enemies with only that extra key) and `IsPhysicsStable` (9) would add about 30, all still unreferenced.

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
- SoH's timed room in Jabu-Jabu is not identified in the gate data (Jabu is child, so only sword-only kinds land there; v2: 7 Biri become Shaboms, Bubbles and a Poe).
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
73 enemies changed in 14 maps (Same ground: 102 in 15): Dodongo's Cavern 14, Fire Temple 12, Bottom of the Well 8, adult Market 8, Jabu-Jabu 7, adult Hyrule Field 7, adult Graveyard 5, Ice Cavern 3, Shadow, Spirit and Water Temple 2 each, Ganon's Castle 1, Desert Colossus 1 child and 1 adult. Fewer than Same ground because the locked and counted rooms no longer change. Over 20 seeds: 1468 swaps, 250 of them across ground classes, into 16 kinds (Shabom 201, red Bubble 185, Deku Baba 177, Biri 151, Poe 150, green Bubble 147, Torch Slug 84 (recounted 27 Nov with the Ice Cavern rule: unchanged), Like Like 65, Ice Keese 63, red Tektite 51, Keese 48, Baby Dodongo 43, Wolfos 36, fire Keese 24, Guay 23, ReDead 20). After the review fixes (25 Nov) the arrival, lava and tunic rules turned some Like Likes and ReDeads into Deku Babas; the count per map is unchanged.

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

### Stage 2 (kill rooms join the pool with per-seed rules): not built on this branch
Built since on `feature/enemy-randomizer-stage2`: see "Any kind, with logic: stage 2" below. What follows is the plan as it stood.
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

## Any kind, with logic: stage 2 (25 Nov, branch `feature/enemy-randomizer-stage2`)

### Request
The user (25 Nov): "start stage 2 enemy rando". The upstream maintainer asked for an "Enemy randomizer with logic ... not just randomize enemies within a sub type" and named what he will test: "1: Make sure you can't soft lock a room/can Navi warp out. 2: Logic behind it as well." Stage 1 (Any kind, above) never changes an enemy that progress depends on. Stage 2 lets rooms that open when their enemies are beaten change kind too, with the item logic of that seed knowing what the player needs to kill what is now there.

### The maintainer's four points (25 Nov, passed on by the user)
The upstream maintainer's further spec, to be named in this doc, the tests and the MR description:
1. **"Fully random."** Not met yet. Any kind (stage 1) changes enemies the game's progress does not depend on to any kind that fits the spot; this option adds the counted enemies of 6 kill rooms (7 open, the Forest Temple Floormaster has no kind that fits its room; Ganon's tower room 22 was closed on 25 Nov and reopened the same day with a rewire of its room module, below), out of 91 kill rooms in the game. The other 85 keep their enemies, and the new kinds are limited to ones a sword should beat. Fully random needs the other rooms reviewed (their logic spots and their room modules) and kinds that need items placed (point 3).
2. **"Support logic."** Met for the rooms it covers: the seed's logic asks for what beats the new kinds on every check and way the room guards (`slice/enemy_rules.rs`; tests `a_guarded_chest_is_out_of_reach_without_what_kills_the_new_kind_and_in_reach_with_it`, `every_reviewed_gate_finds_each_of_its_logic_spots_once_and_the_world_still_builds`, `fifty_seeds_put_each_changed_rooms_kill_terms_on_every_spot_it_guards`, and the 5 presets x 50 seeds playthroughs). In practice it has not changed an item placement yet (250 seeds), because every placed kind is beaten by an adult or the Kokiri Sword.
3. **"Some enemies can only be killed with bombs/hammer."** Partly met. The logic form handles a kind that needs items: `a_kind_only_explosives_or_fire_beat_makes_the_logic_ask_for_them` puts a Freezard (explosives or Din's Fire as a child) into Jabu-Jabu room 9 and the chest is out of reach with the Kokiri Sword alone and in reach with bombs. Not met: no kind that needs bombs or the hammer is placed yet, and the kill table counts an adult as always able (the Master Sword), so a kind that needs bombs or the hammer even as an adult (as upstream's Beamos and Armos helpers say) cannot be written yet. That is the next step, and it raises the soft-lock stakes in rooms that lock: a decision for the user.
4. **"Enemies should only be base enemies, not bosses. Bosses shouldn't be shuffled."** Met. Boss and miniboss groups (39 in the catalog) are never changed, and no boss, miniboss or miniboss-class kind (Stalfos, Dinolfos, Iron Knuckle) is ever placed: `bosses_and_minibosses_are_never_changed_and_never_placed_in_200_seeds` (400 plans), and for Same ground and Any kind `boss_rooms_and_the_ground_near_a_miniboss_are_left_alone` and `the_pool_has_no_boss_miniboss_or_never_placed_kind` in `difficulty/swap.rs`.

### Interpretation
- A fourth value of the same setting (number 150): **Any kind, with logic** (`enemy_randomizer: "logic"`). It does what Any kind does and also changes the counted enemies of the kill rooms that were reviewed by hand. Off, Same ground and Any kind are untouched: their seeds and outputs are the same as before (tests below).
- The seed generator has no game files, so the swap of a kill room is planned from data shipped with the randomizer: a catalog of every kill gate (`data/enemy_gates.json`, identifiers only, written from the game files by a test) and a reviewed table from gates to logic spots (`data/enemy_gate_rules.json`). The generator and the build both run the same plan function on the seed text, so the logic and the built files agree; the build refuses when the game files do not match the catalog.
- Not played by a person. Scripted game results for this option are under "What the game showed for this option" below; the investigator's probes (next section) used the test-only force setting, not this option.

### What the game showed (investigator, 25 Nov, test-only force build, not this option)
From the investigation working notes (not in the repo); probes built with the test-only branch `test/enemy-rando-force`:
- A gate enemy renamed in place (same hash, links and room index) is still counted, and the room opens when it dies. Seen for a counter room with a generic node (Forest Temple room 22, Floormaster made a Wolfos: locked in, the room's clear flag set 0.4 s after the kill, saving worked again) and for typed nodes plus a counter (Shadow Temple room 3, Keese made Stingers and a ReDead made a Stalfos: the shutter flag set in 0.6 s). The kills were bridge kills (life set to 0), which prove the room's wiring, not that a weapon can kill the kind.
- The real danger is the reverse of a soft-lock: a replacement that never appears counts as dead and the room opens early (Shadow room 3 with the Keese made Wolfos: both were placed under the floor and never appeared; the shutter opened when the Stalfos alone died).
- Not run: the Ice Cavern rooms; a typed node bound to a big walker standing on the floor.

### How it works
1. **The gate inventory** (`difficulty/gate_scan.rs`, `gate_data.rs`, `data/enemy_gates.json`). For every map, every logic group (`AiGroups` entry) that names a fighting enemy and something it drives (shutter, chest, counter, lock, switch...). Per gate: map, room, mechanism, whether the room has a door that locks (`IsDisableSaveAndWarp`), what it drives, the logic chest locations joined through the placement hashes of `data/locations.json`, and per enemy its hash, kind, whether the counter links to it, the node class it sits on in the room module (read from the module file's `InstanceName` properties) and the kinds it may become. The test `the_shipped_gate_catalog_matches_the_game` rebuilds the catalog from the game files and fails when the shipped file differs (`OOTRR_UPDATE_PINS=1` rewrites it).
2. **The reviewed table** (`data/enemy_gate_rules.json`): per gate looked at, whether it may be swapped, the logic locations and exits it guards, the exits that lead into it when the room is a logic region of its own, and the evidence for the row.
3. **The kill table** (`difficulty/gate_kills.rs`): per kind a logic helper under a new name (`kill_wolfos`...: the engine refuses a redefined helper), "is_adult or what a child needs". Also the never-list and the kept rooms, as data.
4. **The plan** (`difficulty/gate_plan.rs`): for each reviewed counter gate, each counted enemy changes with chance 80 in 100 to one of its catalog options, drawn from `seed | enemy-randomizer-gates | map | hash`. One for one: a room's count never changes. At most one small enemy per room grows into a big kind.
5. **The logic rewrite** (`slice/enemy_rules.rs`, called from `slice/generate.rs`): for each gate whose enemies changed, the helpers of the new kinds are ANDed onto every location and exit the gate guards, and onto the way in when the table has one. The helpers are only added to the logic when the option is on.
6. **The build** (`difficulty/gate_swap.rs`): after the Any kind step, the planned placements are renamed in place: hash, links, name, physics id, room index and every event, game-data and drop key stay; the new kind's parameters come from a donor as in the other options; the height is the walk-mesh floor under the placement plus the new kind's own lift. No room module is changed. The build report lists every changed room with the kill terms the logic asks for.

### The gate inventory (from the game files)
130 groups: 39 belong to a boss or miniboss (never changed), 91 are ordinary kill gates in 35 maps.

| Mechanism | Gates | In this version |
|---|---|---|
| Enemy counter, generic nodes | 27 | 19 reviewed, 7 open to swaps (room 22 closed, then reopened with a rewire, 25 Nov) |
| Enemy counter and typed nodes | 12 | unchanged (the probe of Shadow room 3 says typed nodes work for a flier and a walker; a big walker on a typed node is not seen yet) |
| Typed nodes only | 25 | unchanged |
| Generic nodes only (grotto chests and others) | 21 | unchanged (not reviewed) |
| Other (Poe sisters, Wallmaster's own node, enemies not in the module) | 6 | unchanged |

36 of the 91 have at least one chest joined to a logic location by its hash (45 chests); 17 are in a room with a locking door. The doors a gate opens are logic exits with no link to the game files: those are only mapped for the 7 open gates. **Covered: 7 of 91 gates. The other 84 keep their enemies.**

The dungeons a child reaches first have nothing to open: the Deku Tree's only kill gate is the web room (a Skulltula on a typed node and two wall Skulltulas, which never change), and Dodongo's Cavern's are the two Lizalfos fights and the boss (minibosses and a boss). The first child gate is Jabu-Jabu room 9.

### The 7 open gates and what they guard (`data/enemy_gate_rules.json`, evidence per row in the file)
| Gate | Enemies | Guards | Way in gated |
|---|---|---|---|
| Fire Temple room 15 | 6 Torch Slugs | Fire Temple Flare Dancer Chest, Boss Key Chest, GS Boss Key Loop | yes: Fire Temple Lower -> Fire Temple Lower Locked Door (the room is the first room behind the loop door; the door named by the `fire_loop_door` flag stands in room 15) |
| Forest Temple room 22 | Floormaster | Forest Temple Floormaster Chest | no (a side room of a larger region) |
| Ice Cavern room 1 | 3 Freezards | exit Ice Cavern Beginning -> Spinning Scythe Room | not a locking room |
| Ganon's Castle room 20 | 2 Dinolfos | Ganons Tower Boss Key Chest, exit Ganons Castle Tower -> Tower Below Boss | no |
| Ganon's Castle room 22 | 2 Stalfos | the same | not a locking room |
| Jabu-Jabu room 9 | 4 Stingers | Jabu Jabus Belly Boomerang Chest | no |
| Shadow Temple room 21 | invisible Floormaster | Shadow Temple Invisible Floormaster Chest | no |

Twelve more counter gates are in the table as kept, each with its reason: the Ice Cavern White Wolfos (it appears on the room's own event), the Forest Temple weak Stalfos (their own fight stage) and Poe sister, both Dead Hands, the Iron Knuckles on thrones (Ganon's Castle room 24, Spirit Temple rooms 11 and 24), Jabu-Jabu's timed Shabom room, the meadow gate Wolfos, the Spirit Temple Anubis rooms (the Anubis are on no node of the room module).

With the floor, size, map and medium rules, the options per enemy are few: Ice Cavern room 1 and Ganon's Castle room 22 take up to six walkers and the green Bubble (counted before 27 Nov; Ice Cavern room 1 no longer takes the Dodongo, and takes the Torch Slug again since 28 Nov); Ganon's Castle room 20 Wolfos or Dodongo; Fire Temple room 15 a green Bubble for five slugs (the room is next to the entrance, where a swap keeps its ground class and never grows; one also a red Tektite); Jabu-Jabu room 9 a green Bubble for two of the four Stingers; the invisible Floormaster a red Tektite or green Bubble; the Forest Temple Floormaster has no option that stands in its room, so it never changes (6 of the 7 gates change in practice).

### The kill table
Adult: always true (the adult has the Master Sword in this logic). Child rule below. Every row is **checked against the game's damage files** (source `Files`): the test `every_way_the_table_names_hurts_the_kind_in_the_games_damage_files` opens each kind's actor pack, reads `Life/DamageParameters/*` (`ExternalDamageParameters.DamageRates`) and requires a rate above 0 for the adult's Master Sword and for every way the row lists. The ways map to damage names as `gate_kills::RATE_NAMES` says: both swords `SmallWeapon`, Slingshot `SlingshotBullet`, Boomerang `Boomerang`, Bombs and explosives `Bomb`, Din's Fire `Fire`. Two of those mappings are inferred, not read: that a sword hit counts as `SmallWeapon` (the weapon files call both swords `SmallSword`) and that Din's Fire hits as `Fire`; Bombchus are counted as `Bomb`. **A rate above 0 is necessary, not sufficient**: an AI state can still make an enemy unhurtable (the Floormaster passes this check and still could not be finished in the game, because its body cannot be hurt while it is split). No row was confirmed by a fight in the game: that is the hands-on list. "Placed" kinds may be put into a kill room; the others are only the old kinds of the open gates, used to compare difficulty.

| Kind | Helper | Child needs one of | Placed | Damage file (immune, of the logic's ways) | Source |
|---|---|---|---|---|---|
| Wolfos | `kill_wolfos` | Kokiri Sword, Slingshot, Din's Fire | yes | `Enemy_Wolfos` (Boomerang) | files; no fight seen |
| ReDead | `kill_redead` | Kokiri Sword, Din's Fire | yes | `Enemy_ReDead` (none) | files; no fight seen |
| Torch Slug | `kill_torch_slug` | Kokiri Sword, Bombs | yes | `Enemy_TorchSlug` (Slingshot, Boomerang) | files; no fight seen |
| red Tektite | `kill_red_tektite` | Kokiri Sword, Slingshot, explosives | yes | `Enemy_Tektite_Red` (Boomerang) | files; no fight seen |
| green Bubble | `kill_green_bubble` | Kokiri Sword, Slingshot, Bombs | yes | `Enemy_BubbleBase` (Boomerang) | files; no fight seen |
| Dodongo | `kill_dodongo` | Kokiri Sword, Slingshot, explosives | yes | `Enemy_Dodongo` (none) | files; no fight seen |
| Baby Dodongo | `kill_baby_dodongo` | Kokiri Sword, Slingshot, Boomerang, explosives | yes | `Enemy_BabyDodongo` (none) | files; no fight seen |
| Keese | `kill_keese` | Kokiri Sword, Slingshot, Boomerang, Deku Nuts together with explosives | yes (only where a Keese stood; no open gate has one) | `Keese` (none) | files; no fight seen |
| Like Like | `kill_like_like` | Kokiri Sword, Slingshot, Bombs, Din's Fire | no (never-list) | `Enemy_LikeLike` (Boomerang) | files; no fight seen |
| Stinger | `kill_stinger` | Kokiri Sword, Slingshot, explosives | no (old kind only) | `Enemy_Stinger` (Boomerang) | files; no fight seen |
| Stalfos, Dinolfos, Floormaster, invisible Floormaster | `kill_stalfos` and so on | Kokiri Sword | no (old kinds only) | `Enemy_Stalfos`, `Enemy_Lizalfos`, `Enemy_Floormaster` (Boomerang) | files; the Floormaster's AI makes it unhurtable while split (seen) |
| Freezard | `kill_freezard` | explosives, Din's Fire | no (old kind only) | `Enemy_Freezard` (none; Hammer, Fire and Bomb x99) | files; the file also lets the sword hurt it, which the row leaves out (the row only judges which replacements are no harder, in rooms that lock; the Freezard room does not lock) |

Checked against the damage files: 15 of 15 rows. Seen in a fight in the game: 0 (the hands-on list in the tester plan). Deku Sticks never count (DECISIONS 20 Nov). Every placed kind is one whose damage files let the Kokiri Sword hurt it and that should die once and stay dead; no fight has confirmed it. **No row is broader than the upstream helper it parallels** (`no_kill_row_is_broader_than_the_upstream_helper_it_parallels`: every way a row lists is one of the top-level ways of the upstream `can_kill_<kind>`; the Keese row was corrected on 25 Nov from plain explosives to Deku Nuts with explosives, as upstream has it; Keese are not placed in any of the open rooms today). **The helpers leave out `has_soul(...)`**: with enemy souls shuffled, the logic could ask a player to clear a changed room before they hold the new kind's soul. Enemy souls are not combined with this option yet; to be handled before they are.

**Never placed in a kill room** (`gate_kills::NEVER`, with the evidence): Floormaster of both kinds (the body cannot be hurt while split and it regrows from its hands: seen in the game, the room stayed shut), every Leever (cannot be hurt while burrowed: seen in feature 20), Wallmaster (carries Link to the entrance and is alive while gone), Anubis (fire only), TrickyDoor, FlyingPot and CrazyFloorTile (no death by losing life), Dead Hand and its hands, the Poe sisters, bosses and minibosses, Like Like (takes a shield or tunic the logic may need afterwards), Octorok, wall Skulltula. Anything without a floor under it is refused (next section). **Rooms kept whole** (`gate_kills::KEPT_ROOMS`): the Spirit Temple Armos step-switch room (its module reads `IsSleep`, which only an Armos node has) and the three Jabu-Jabu tentacle rooms (`IsWaitState`). "AlwaysRespawn" kinds are not on the list: they return only when the map loads again, and no placed kind is one.

### Never opening early: the floor rule
A replacement that falls out of the room counts as dead (the probe above). So a gate placement only gets an option when the walk mesh has a floor under it (within 1 unit above and 8 below the old kind's feet), and for a walker the new kind's own slope, ring and wall-clearance limits hold there; the new height is that floor plus the new kind's lift. No floor, no swap. `only_the_planned_gate_enemies_change_in_the_game_files_and_a_stale_plan_is_refused` builds 12 seeds on the game files and checks every changed gate enemy has a mesh floor exactly under its feet. In the game, the tester plan's "every expected enemy is listed" reading is the check. The probe mod that showed the bug (`shadow3-wolfos-stalfos`) was built with the force setting, which has no floor rule, and Shadow room 3 is a typed-node room this option does not change, so that mod cannot serve as this option's regression check.

### 1. Soft-locks and the Navi trip out: the rule chosen
- **Where the room is a logic region of its own, the way in asks for the kill items** (Fire Temple room 15: the exit into the region carries the kill terms, so the logic never sends a player in who cannot clear it).
- **Where it is not** (Forest Temple room 22, Ganon's Castle room 20, Jabu-Jabu room 9, Shadow Temple room 21: side rooms of larger regions, the way in cannot be gated without closing the rest of the region), the kill terms go on what the room guards, and a player who walks in without them leaves with Return with Navi. With Return with Navi off there is no such escape, so then a replacement in such a room must be killable by everything that kills the room's own enemy (`gate_kills::covers`): the room is never harder to leave than in the unmodified game. No `when_not` was declared: a dependency is per setting, and greying out the whole Enemy randomizer when Return with Navi is off would also take Same ground and Any kind away from players who use them today. The build needs no refusal either: the option only narrows its own choices.
- Rooms that do not lock (Ice Cavern room 1, Ganon's Castle room 22) have no save lock: a manual save inside one is not refused. Whether Ganon's Castle room 22's door shuts behind the player is a hands-on check (the script never started its fight).
- Return with Navi out of a locked room with changed enemies: passed twice in Ganon's Castle room 20 (see "What the game showed for this option" below). Jabu-Jabu room 9 as a child (the one room where a child can really be locked in) is a hands-on check.

### 2. Logic
- With the option on the generator reads the setting: the plan's kill terms are in the world the fill and the playthrough use.
- With it off, or at Same ground or Any kind, the generator takes exactly the old path (`generate::world_for` returns the old world when the mode is not `Logic`).
- A seed rebuilt from its file at build time (`slice/starts::rebuild`, used by the key log and the tier order and census) goes through the same `world_for` since 25 Nov, so it carries the kill rules too (`a_rebuilt_seed_carries_the_kill_rules_only_with_the_logic_option`; with the option off the rebuilt world is the plain one).

### Tests (25 Nov, with the game files)
All offline, on commit ed1eba50 (code) with the game files. Nothing here was played.
- **Catalog** (`difficulty::gate_scan`): the shipped catalog equals a fresh scan of the game files; 130 groups (39 boss or miniboss; counter 27, counter and typed 12, typed 25, generic 21, other 6; 36 with a joined chest; 17 locking); every option has an actor pack and is a kill-table kind.
- **Kill table** (`difficulty::gate_kills`, 3 tests): every placed kind is sword-only, in the randomizer's pool and not on the never-list; helper names are new (not in `LogicHelpers.json` or `shims.json`) and unique; `covers` (a Stinger room takes a red Tektite or a Keese, not a Wolfos).
- **Plan** (`difficulty::gate_plan`, 4 tests): only counted enemies of reviewed counter gates change, one for one; deterministic per seed; about four in five change; at most one small enemy grows per room; a locking room without a gated way in and without Navi only takes kinds no harder than its own. Over 200 seeds, each with and without Return with Navi (400 plans): 4411 gate enemies changed in 6 of the 7 open rooms (the Forest Temple Floormaster has no option), into green Bubble 2209, red Tektite 552, Wolfos 512, Dodongo 432, Baby Dodongo 292, Torch Slug 272, ReDead 142; none on the never-list, none outside its catalog options, every changed room has kill terms.
- **Build** (`difficulty::gate_swap`, 2 tests): 12 seeds on the game files, 127 gate enemies changed in 6 rooms: only the planned actors differ in each map file; hash, room, links, name and physics id kept; x and z kept; every one stands on a walk-mesh floor (found within 0.05 under its feet); a plan that names another kind or a missing placement is refused ("the game files do not match the gate catalog").
- **Logic rewrite** (`slice::enemy_rules`, 11 tests): terms go onto locations, events and exits and nothing else; a missing or double name is refused; all 7 open gates find each of their 12 logic spots exactly once and the world builds; the Jabu-Jabu Boomerang Chest with a ReDead in room 9 is out of reach for a child without the Kokiri Sword and Din's Fire, in reach with either, and in reach without both in the unchanged world; the Fire Temple gate puts its term on three checks and the way in; 50 seeds: 257 changed rooms, each with its terms on every spot it guards.
- **Seeds**: every built-in preset (`default`, `easy`, keysanity, full_shuffle, open_world), 50 seeds each with the option on: all 250 generate with a playthrough computed in the world that carries the kill rules; for default, keysanity and full_shuffle the placement was also replayed in a rebuilt world with the rules (150 seeds won; `easy` and `open_world` cannot be replayed by that helper, with or without the rules). 4 seeds per preset: off, Same ground and Any kind give identical placements, entrances and playthroughs. **In all 250 seeds the item placement with the option on equals the placement with it off**: the rules are in the logic (the chest test above), but every placed kind's rule is "adult, or the Kokiri Sword, or ...", and six of the seven open gates are in adult dungeons, so they did not bind. Only the settings string and the notes differ.
- `cargo test -p ootrr-core -- difficulty settings`: 443 passed, 1 ignored (after one stale assertion on the choice list was updated). `python tools/audit.py randomizer` and `difficulty-mod`: FAIL 0, no new WARN.
- **Kill table against the damage files** (`gate_kills`, 25 Nov, the test named in the kill table section): 15 of 15 rows pass.
- **`cargo test --workspace`** (25 Nov, with the game files): 2387 passed, 0 failed, 9 ignored.
- **Default output, byte for byte** (25 Nov, a release build of this branch, seed `cmp-1`, the default settings, each into an empty folder): identical to the parent branch's build (280 files). Against nightly dda8087, 2 files differ, both from the Navi warp fix this branch depends on: `Event/EventFlow/NaviHint.bfevfl.zs` and the resource size table. Any kind (seed `cmp-2`): identical to the parent branch's build (287 files).
- **Build sweep** (25 Nov): 20 seeds with the option on (10 with the option alone, 10 with the time savers too), each `generate`, `build` and `flow-loads`: 20 of 20 passed. Each seed changed 9 to 15 gate enemies in 4 to 6 rooms (246 in all).
- **After merging nightly ef40f76b** (25 Nov, merge commit efedfc94): `cargo test --workspace` with the game files 2396 passed, 0 failed, 9 ignored; filtered `difficulty settings gate_ enemy_rules` 476 passed; default output (the default settings, seed text `pr groups`) byte for byte identical to nightly ef40f76b's own build, 286 files.
- `push_check.py --base origin/nightly`: see the handover log for the result on each commit.

### How to test it in the game
Tester plan: `<playtest folder>\er2-logic\PLAN.md` (seed `er2l-3`, which changes all three scripted rooms; mods built; results below once run). For each of Ice Cavern room 1 and Ganon's tower rooms 20 and 22 it checks, with the option on and off, that the new kinds appear, the room's clear flag sets after bridge kills, and the way on opens (the shutter shows Open; the Ice Cavern's ice gate, which has no prompt, lets Link walk past it where it stopped him before the kills). It also checks Return with Navi out of room 20 with the new enemies alive. By hand: build with Enemy randomizer "Any kind, with logic" (plus `skip_intro`, `skip_cutscenes` all, `faster_chests`); the build report names each changed room. Go to one (Ice Cavern room 1 is the first room of the cavern), kill what stands there with the sword and check the way on opens; in a room that locks (Ganon's Castle tower, first fight) check Return with Navi takes you out with the enemies alive.

### What the game showed for this option (25 and 25 Nov, scripted, code of commit 487e8a46, seed `er2l-3`)
Five tester runs of `<playtest folder>\er2-logic\PLAN.md` on a release build of commit 487e8a46 (the later commits on this branch are docs, tests and a merge of nightly ef40f76b, whose only content is the Navi warp and new-game dungeon item fixes). Bridge kills (life set to 0: they prove the room's wiring, not that a weapon kills the kind). Not played by a person.
| Test | Result |
|---|---|
| Before 27 Nov (the seed then gave a Torch Slug; banned on 27 Nov, allowed again on 28 Nov): Ice Cavern room 1, option on (Torch Slug and two Baby Dodongos for the Freezards) | PASS: the three new enemies listed and no Freezard; the room's clear flag set 4.6 s after the kills; walking Link into the ice gate stopped him before the kills (z 22.26, gate at 21.7) and he walked past it after (z 17.63) |
| Ice Cavern room 1, option off | PASS: three Freezards; flag in 2.3 s; the same walk stopped, then passed |
| Ganon's tower room 20, option on (Wolfos and Dinolfos for two Dinolfos), a room that locks | PASS (run 5, 25 Nov): Wolfos and Dinolfos listed, no old kind left over; locked in (a save inside wrote nothing with the pause menu open); clear flag set 2.5 s after the kills; a save afterwards wrote 3 files; the east shutter showed Open and opened. Runs 2 to 4 ended FAIL or INVALID on harness faults (a missed save input, a stale event reading, a door press that started nothing), each fixed before the next run |
| Ganon's tower room 20, option off | PASS: locked, flag in 2.3 s, save afterwards, east shutter opened |
| Return with Navi out of room 20 with the new Wolfos and Dinolfos alive | PASS (two runs): locked in, Navi took Link to the castle entrance (0.0 units off), saving worked there |
| Ganon's tower room 22, option on (Wolfos and Baby Dodongo for two Stalfos) | **FAIL, a defect (25 Nov, run 9): the room is closed since.** Entered as the game does (the user's hands-on showed the earlier runs never started the fight: warps skip the room's entry sensor, and the test's "peaceful" bridge setting kept the Stalfos from noticing Link, so they stayed idle and unhurtable and the doors stayed in their before-the-fight look). With the walk-in the fight started and the Wolfos and Baby Dodongo were listed; after both were bridge-killed the clear flag stayed 0 for 60 s and the north shutter gave no prompt. |
| Ganon's tower room 22, option off | Clear flag set 2.7 s after the two Stalfos were bridge-killed, then the room's defeat scene (run 10). The north shutter step could not be judged (the door helper ran out of time turning Link). |

### Requirements, line by line
| Asked | Answer |
|---|---|
| The gate inventory as data, generated from the game files and `data/logic` in a test that fails when they disagree | Done: `data/enemy_gates.json` (130 groups), test `the_shipped_gate_catalog_matches_the_game`; chests joined by hash (43). |
| The hand-mapped part in one reviewed table with evidence per row | Done for 19 counter gates (7 open, 12 kept): `data/enemy_gate_rules.json`. Not done: the other gates (72 of the 91 have no row). |
| Start with the Deku Tree and Dodongo's Cavern | Not possible: their kill gates are a typed Skulltula room and miniboss fights (catalog rows above). Jabu-Jabu room 9 is the first child gate covered. |
| The kill table in the logic's own words, each row marked | Done: 15 rows, each checked against the game's damage files by a test (every listed way has a damage rate above 0). Not seen in a fight: 0 of 15 (hands-on). A rate above 0 does not prove a kill (the Floormaster). |
| Unkillable, respawning or leaving kinds never placed in a gated room; the investigator's list | Done as data (`NEVER`, `KEPT_ROOMS`), tested over 200 seeds. Not tested in the game: that no placed kind leaves its room is a hands-on check. |
| A third value of the setting that may change gated rooms, counter rooms first, typed rooms unchanged, fits the room, count unchanged | Done (it is the fourth value: Off, Same ground, Any kind, Any kind with logic). Counter rooms only; one for one. |
| The logic rewrite; seeds differ with the option on; identical with it off or at the stage 1 values | Logic rewrite: done. Identical with it off or at the stage 1 values: done (numbers under Tests). Seeds differ with the option on: **not met in practice**: in 250 seeds the item placement was the same as with the option off, because every placed kind is beaten by an adult or the Kokiri Sword and six of the seven open rooms are in adult dungeons. Only the settings string and the notes differ. The rules do bind in a constructed case (the Jabu-Jabu chest test). |
| Soft-lock rule decided and stated | Done (section 1 above): the way in is gated where the gate map allows it (1 gate), Navi elsewhere, and without Navi only kinds no harder than the room's own. Changed from the brief: no `when_not`. |
| Tests | Under Tests, which also says what was not run. |
| A build, test mods, a tester plan with a harness | Done: a release build of this branch, the two mods (seed `er2l-3`), the plan and its harness (`<playtest folder>\er2-logic\`; selftest passes, `check_harness` 0 FAIL and 1 deliberate WARN for bridge kills). The tester run is reported below. Fights are hands-on. |
| The maintainer: fully random | Not met yet: 6 of 91 kill rooms change, to kinds a sword should beat (point 1 above). |
| The maintainer: support logic | Met for the covered rooms (point 2 above); has not changed an item placement yet. |
| The maintainer: some enemies only die to bombs or the hammer | Partly: the logic handles a kind that needs items (Freezard test); no such kind is placed yet, and adult-side needs cannot be written yet (point 3 above). |
| The maintainer: only base enemies, bosses not shuffled | Met, tested (point 4 above). |
| Proven offline / needs the game | Offline: everything under Tests. In the game (scripted): new kinds appear, stand and open the room when they die in Ice Cavern room 1 and Ganon's tower room 20; room 20 locks, lets Link save once its new enemies are dead and opens its way on; Return with Navi out of the changed locked room 20 works. Found in the game: Ganon's tower room 22 did not count its changed enemies, so it was closed; it is reopened with a rewire of its room module (section "Ganon's tower room 22 rewired"), which cleared in a scripted game run (bridge kill). Still needed (hands-on): the other changed rooms, and every fight with a weapon. |

## Any kind, with logic: stage 3, "like SoH" (25 Nov, branch `feature/enemy-randomizer-stage3`)

### Request
The user (25 Nov), on the four stage 2 design questions: "1-4: do it like soh, or explain to me why we can't do it like soh." Ship of Harkinian's enemy randomizer (read for its ideas and names only, nothing copied) never changes bosses; shuffles the minibosses both ways (Stalfos, Lizalfos and Dinolfos, Iron Knuckles, Dark Link) except where the game needs that exact one; has no item logic; keeps a hand list of rooms that must be cleared, where it bans kinds that need items or wander away; and lets anything go where the player can leave. The maintainer's four points (above) still hold.

### How each SoH point maps onto this option
| SoH | Here | Why the difference |
|---|---|---|
| Bosses never change | Same: boss and miniboss groups (39) are never changed; no boss, `Enemy_MiddleBoss*` kind, Lizalfos, white or black Iron Knuckle or Dead Hand is placed or replaced (`gate_kills::NEVER_FROM`, test below) | none |
| Minibosses shuffled both ways | Stalfos, Dinolfos and the silver Iron Knuckle may now be placed into kill rooms, and placed Stalfos and Dinolfos may be replaced. The Lizalfos, the white and black Iron Knuckles and Dead Hand stay out: each has its own fight scene or parts. Stage 1's kept list still holds both ways (`swap::KEEP`: Dodongo's Cavern Lizalfos, Forest and Shadow Temple Stalfos, Nabooru's Iron Knuckle). Miniboss kinds go to child maps only in rooms with a reviewed logic row (see "SoH rules" below), and at most one Iron Knuckle goes to a map, never one that already has an Iron Knuckle (the project's rule) | the game's own fight scenes would break; SoH keeps the same ones |
| "Where the game needs that exact one" | `swap::KEEP` plus `gate_kills::KEPT_ROOMS` (data, a reason per row): the Armos step-switch room, the three Jabu-Jabu tentacle rooms, the eight maps the game builds for one fight (`DinolfosStage`, `StalfosStage`, `IronKnuckleWhiteStage` and the others) and the collapsing castle's escape | same idea |
| No logic; a hand list of clear-the-room rooms | The logic stays: every reviewed room's new kinds are asked for on what it guards. Every room that opens on its enemies is now in the plan (counter rooms with generic nodes and rooms with generic nodes only, such as the grotto chests); a room with no reviewed logic row only takes kinds that every way that beats its own enemy also beats (`gate_kills::covers`), so its logic needs no change | the maintainer asked for logic; `covers` is SoH's "basic kinds in clear rooms" made exact |
| Kinds that need items banned from clear rooms, allowed where the player can leave | Superseded by "SoH rules" below: the Beamos never goes into a kill room; with "Any kind, with logic" it may replace an ordinary enemy outside kill rooms | SoH's rule |
| Wanderers banned from clear rooms | Same as stage 2: Wallmaster, Floormaster, Leever, Like Like and the others stay on `gate_kills::NEVER` | none |

### The node rule from the game, and Ganon's tower room 22
Stage 3 carries stage 2's rule into its wider plan, as a room rule: a room is open only when every enemy it waits on (the counted ones in a counter room; every enemy on a node of the room module in a generic-node room) sits on `ActorLogicSimpleActor` (`gate_kills::SAFE_NODE`) or on a node class a rewire row covers for that room (`gate_plan::fit`, `gate_plan::safe`), and only those enemies change (`gate_plan::changeable`). The one rewire row is Ganon's tower room 22 (below): it opens through that row; the same room without the row stays shut (test `a_room_whose_counted_enemies_sit_on_another_node_class_changes_only_with_a_rewire_row`). Other typed nodes (`ActorLogicEnemy*`) and `ActorLogicSimpleEnemy` rooms stay closed until the probe below shows a weapon kill of a changed kind counting there.

#### Room 22 closed (stage 2, 25 Nov; superseded by the rewire below)
Room 22's counted enemies sit on a different room-logic node class (`ActorLogicSimpleEnemy`: the room creates them when Link walks in) from every other open room (`ActorLogicSimpleActor`). In the game, the changed kinds did not count (above) while the game's own Stalfos did. The user's account of the room (25 Nov) explains it: unlike other rooms locked by their enemies, this one is scripted around its two idle guards; the back door looks unlocked, and only when Link walks past the guards do both doors lock and the fight begin. The guards' own wake-up drives that lock, so other kinds put in their place never start it, and the room's count never runs. Whether a weapon kill would change that is not known, so the room is closed: its row in `data/enemy_gate_rules.json` says `swap: false` with this evidence, and `gate_plan::open` only opens a room whose counted enemies all sit on `ActorLogicSimpleActor` (test `a_room_whose_counted_enemies_sit_on_another_node_class_never_changes`, since renamed `..._changes_only_with_a_rewire_row`). The Boss Key chest it guarded is still guarded by room 20. **6 rooms are open to swaps now, and 5 of them can change** (the Forest Temple Floormaster has no kind that fits).

#### Room 22 rewired (25 Nov, branch `feature/enemy-randomizer-room22`, merged into stage 3)
**Request.** The user (25 Nov), on why room 22 never opened with other kinds: the room is scripted around its two idle guards, and walking past them is what locks both doors and starts the fight, so other kinds never trigger it. Asked whether to rewire the room's logic graph so the lock and the fight start do not depend on the guards' kind: "yes, do that".

**What the room's module does** (`Logic/InsideGanonCastle_Level_Room_22_Prefab_f5f8.logic.module.ainb`, 20 elements, read with `ootrr ainb-dump`; compared element by element with room 20's `..._Room_20_Prefab_d2ed`, which opened in the game with a changed Wolfos and Dinolfos):
| Part | Room 22 | Room 20 |
|---|---|---|
| Fight start | an `ActorLogicAreaActor` (`Area_6a61`, Player layer) -> `HoldActorObserverBySensorHitInfo` (Player) -> 1-frame `HoldGeneralDelayBool` -> `OperateANDFixInputTrue` -> `Logic_Create` of both guards | the same (`Area_0eab`) |
| Lock | both `DungeonSwitchShutterWithLockSet` sub-modules: `LockPlusZ` = NOT the clear flag (from the start, kind-independent) | the same |
| Battle area | a second area sensor -> `HoldWmSetMultiBattleArea` | the same |
| Counters | two `Obj_EnemyCounter_A_01` nodes, created from the first shutter's outputs, finished by the clear flag; no output read | the same |
| Clear | `OperateANDFixInputTrue` over the multi-links (guard 1 `Dead`, guard 2 `Dead`) -> `EventRequestActor` -> `TriggerGameDataSetBoolTrue InsideGanonCastle_Dungeon_Room22_Cleared` | the same over the two Dinolfos' `Dead` |
| The guards' node | `ActorLogicSimpleEnemy`: inputs `Logic_Create`, `Logic_Delete`, `RequestPartyMemberClient`, `RespawnTrigger`; outputs `Dead` (read), `IsBattle`, `IsNotBattle`, `Logic_Alive` (not read) | `ActorLogicSimpleActor`: inputs `Logic_Create`, `Logic_Delete`, `RespawnTrigger`; outputs `Dead` (read), `Logic_Alive` |

So the lock, the fight start, the battle area and the counters do not read the guards at all; the only thing in the module that depends on them is the clear, through each guard node's `Dead` output, and the only difference from room 20 is that node's class. In the game (stage 2 runs 9 to 11) the changed kinds were created by the area sensor (listed after the walk-in) but their `Dead` never fired on the `ActorLogicSimpleEnemy` node, while room 20's `ActorLogicSimpleActor` node fired for a changed Wolfos and Dinolfos. Why the engine's `ActorLogicSimpleEnemy` ignores the other kinds is not in the files (UNPROVEN; the two outputs it adds, `IsBattle`/`IsNotBattle`, suggest it follows an enemy battle state the other kinds report differently).

**The rewire** (`difficulty/gate_rewire.rs`, one data row; shared helpers `ainb/retype.rs` in their own commit): when the option is "Any kind, with logic" and the seed changes a guard of room 22, that guard's node in the module becomes room 20's `ActorLogicSimpleActor`: the class name and its hash change, the unlinked constant input `RequestPartyMemberClient` and the two unread outputs `IsBattle`, `IsNotBattle` are dropped, so the node has exactly room 20's inputs and outputs, with the same links (`Logic_Create` from the area sensor, `Logic_Delete` from the clear flag) and the same read bit on `Dead`. A guard that keeps its Stalfos keeps its own node. Nothing else in the module changes; the module is a loose file held by no pack (all 8384 packs of the game files checked); it shrinks, so no size-table entry grows. A seed that does not change room 22 leaves the module byte for byte as the game has it. The rules row is `swap: true` again with this evidence, and `gate_plan::open` opens a room whose counted enemies sit on another node class only when a rewire row covers that class for that room (test `a_room_whose_counted_enemies_sit_on_another_node_class_changes_only_with_a_rewire_row`).

**Tests (offline, with the game files, 25 Nov, commit 3a2bd765).**
- `difficulty::gate_rewire` (3 tests): the rewire row names a reviewed gate whose counted enemies sit on its old class; for each of the three choices (either guard, both) the rewired node has exactly room 20's class, hash, inputs, outputs and read bits, keeps its links, plugs and instance name, and every other element (its class, inputs, outputs, links, the multi-link table and every reference to each element's outputs) is unchanged; the module goes from 8194 bytes to 8192 (one guard) or 8168 (both); a second rewire is refused, a read output (`Dead`) and a linked input (`Logic_Create`) cannot be dropped; a build with no change in room 22 (none at all, or only other rooms) writes no module; one changed guard rewires only that guard; an unknown enemy hash is refused.
- `ainb::retype` (1 test): dropping an input keeps the arrays contiguous (the `ainb::audit` check) and the other nodes' inputs unchanged; the class name and its hash change; the file writes back byte for byte.
- `difficulty::gate_plan`: room 22 opens through its rewire row; the same room without the row stays shut. `difficulty::gate_swap` (12 seeds on the game files): 127 gate enemies changed in 6 rooms, the room module written exactly when the plan changes room 22 (10 of the 12 seeds).
- Filtered `cargo test -p ootrr-core -- difficulty settings gate_ enemy_rules ainb`: 512 passed, 0 failed, 2 ignored.
- Default output (preset `default`, an empty folder, release build 072 of commit 3a2bd765): identical to nightly b17a3680's reference build, 295 files.
- The test mod's room 22 module (seed `r22-8`, Wolfos and Baby Dodongo for the two Stalfos, the same kinds as the failing run 9) read back with `ootrr ainb-dump`: both guard nodes are `ActorLogicSimpleActor` with room 20's parameters; the rest of the dump is unchanged; `flow-loads` finds no missing loads in either mod.
- Audits: `randomizer` FAIL 0 (15 old WARNs, none in these files), `difficulty-mod` FAIL 0.
- Against stage 2's own build on the same nightly (build 076, stage 2 at bf214e99 with room 22 closed), each into an empty folder: the default output (295 files) and Any kind (seed `cmp-2`, 302 files) are byte-identical.
- Build sweep, 20 seeds with the option on (10 with the option alone, 10 with the time savers too), each `generate`, `build` and `flow-loads`: 20 of 20 built, no missing loads; all 20 changed room 22 (8 to 15 gate enemies a seed), and in every one the built module's rewired nodes were exactly the changed guards (11 seeds one, 9 seeds both; the others kept `ActorLogicSimpleEnemy`).
- `release` build and upstream's CI test step (`cargo test --release --locked -p ootrr-web -p ootrr -- stdio options_parse jobs::`, no game files): pass (9 tests). **Not run: `cargo test --workspace`** (stopped in the build gate's queue when work was paused, 25 Nov).

**Not played by a person; scripted result on 558c1400 under "Torch Slug" below (28 Nov): both arms open the north door.** Whether the new node counts the changed kinds in room 22 is shown offline only by its being room 20's node, wired the same way; the tester plan is `<playtest folder>\er2-room22\PLAN.md`. Every fight with a weapon is hands-on.


### What can change now (catalog of 130 groups, 400 plans: 200 seeds, each with and without Return with Navi)
| Group | Rooms open to the plan | Rooms that changed at least once | Enemies changed |
|---|---|---|---|
| Reviewed counter rooms (logic row) | 6 | 5 (Fire Temple 15, Ice Cavern 1, Ganon's tower 20, Jabu-Jabu 9, Shadow Temple 21; the Forest Temple Floormaster has no kind that fits) | 3777 |
| Counter rooms with no row | 1 (Gerudo Training Ground room 1; room 7 holds a Dinolfos on another node class) | 0: the map is one Any kind and More enemies leave alone (`horde::SKIP_MAPS`) | 0 |
| Generic-node rooms with no row (grottos and others) | 13 (five more hold an enemy on another node class: closed) | 2: the Death Mountain Crater hammer grotto, adult and child map (two Dinolfos) | 628 |
| Typed-node rooms, `ActorLogicSimpleEnemy` rooms, other | 0 | closed | 0 |

The other open rooms keep their enemies because no kind passes both the floor and space rules and `covers`: a Wolfos is only covered by a kind a child can also beat with the Slingshot and Din's Fire (none of the placed kinds is), a Baby Dodongo or Like Like likewise; the Octorok, wall Skulltula, Moblin and White Wolfos rooms have no kill row or no option; the Forest and Shadow Temple Stalfos are on the kept list. Kinds placed over 200 plans (recounted 27 Nov, after the Ice Cavern Torch Slug rule; the 400-plan counts that stood here, with Return with Navi and a Beamos in Ice Cavern room 1, are out of date): green Bubble 945, Wolfos 389, red Tektite 288, Stalfos 190, Dodongo 160, Baby Dodongo 141, silver Iron Knuckle 83, Dinolfos 71, ReDead 61, Torch Slug 32, no Beamos (2360 enemies changed).

### The kill table now
Two rows and a column more. A row can now say what an adult needs (`Kill::adult`; empty means the Master Sword is enough, the old rule, so every old helper's text is unchanged): the helper is then `(is_adult and (A)) or (is_child and (C))`.
| Kind | Helper | Adult needs | Child needs | Placed |
|---|---|---|---|---|
| silver Iron Knuckle | `kill_iron_knuckle` | nothing more | Kokiri Sword | yes |
| Stalfos, Dinolfos | `kill_stalfos`, `kill_dinolfos` | nothing more | Kokiri Sword | yes (were old kinds only) |
| Beamos | `kill_beamos` | explosives | explosives | yes, only as above |
Kinds that need items, and which qualify: only the Beamos. It has a working pack (13 placements in the game stand on the walk mesh, 0.01 above it in the middle, `a_walking_stand_in_stands_on_the_floor_in_the_games_own_placements`), the game itself counts it in two kill rooms (Gerudo Training Ground room 7, Spirit Temple room 21), and it dies once. Its damage file lets a sword hurt it; the row follows upstream's helper (explosives) and so asks for more than the file needs, which can only keep the logic safe. Not placed: the Armos (its sleep state is read by an Armos node, Spirit Temple room 23; on a generic node it may never wake), the Freezard (a child need only, and the only reviewed room that does not hold the player in is reached as an adult, so it would change nothing), the Shell Blade and Spike (no upstream helper, Water Temple kept list, typed nodes), the Anubis (fire only, on no node).
The silver Iron Knuckle gets the More enemies wake edit (`wake.rs`: the placed knight carries `OotrrKnightWake` and its pack's sit graph lets it stand at once). The build adds the edit once, and only when no earlier step did (`wake::done`; More enemies now asks the same before adding it).

### Return with Navi off (point 4)
Superseded by "SoH rules" below: no rule reads Return with Navi. A room that locks only takes kinds `covers` allows unless its way in is gated; a room with no reviewed row always does. Test `a_room_that_locks_and_cannot_be_gated_only_takes_kinds_no_harder_than_its_own`.

### The maintainer's four points, stage 3 status
1. **Fully random:** closer, not met. Every room that opens on its enemies and passes the node rule is now planned (20 rooms), but 7 change: the rest are held by the floor and space rules, the generic-node rule from the game, the kept lists and `covers`. Typed-node rooms (37 groups) need the probe below.
2. **Support logic:** met for the reviewed rooms, and the logic now changes item placements: the logic now asks for more than a sword: 16 of every 50 seeds put a Beamos in Ice Cavern room 1, and the rest of the cavern then asks an adult for explosives (`a_beamos_in_the_first_ice_cavern_room_makes_the_rest_of_the_cavern_ask_an_adult_for_explosives`: with the Door of Time open, the Iron Boots chest is out of reach without a Bomb Bag). Still, in 250 preset seeds the item placement equals the placement with the option off: in these presets an adult already needs explosives for the Goron's Ruby (King Dodongo) before the Master Sword, so the new need is met wherever the fill puts things. Rooms with no row change no logic by construction (`covers`), checked against the kill table's rows and, on child maps, against upstream's helpers (test below).
3. **Some enemies only die to bombs or the hammer:** met for one kind, the Beamos, in the one room where that is safe today.
4. **Only base enemies, bosses never shuffled:** met; the three miniboss kinds that move are ordinary fights (no scene, no flag of their own) and are tested never to come from or go to a boss room, a fight stage or the kept list.

### Typed-node probe (for a tester or investigator; not run)
Question: does a room whose counted enemies sit on typed nodes (`ActorLogicEnemyKeese`, `...ReDead`, `...Stalfos`) or on `ActorLogicSimpleEnemy` still count a changed kind when it dies by a weapon, and does it stay shut while the changed kind lives? Build: the test-only force build (`builds\047_2026-11-25_enemy-rando-force`, setting `enemy_force`, how-to `<playtest folder>\er2-gates\FORCE.md`). Mods: (a) Shadow Temple room 3 (`ShadowTemple_Level_Room_B1F_C`, two Keese on `ActorLogicEnemyKeese` and a ReDead on `ActorLogicEnemyReDead`): the ReDead made a Wolfos (a big walker on a typed node, the case not yet seen), the Keese left alone; (b) Ganon's tower room 22 (two Stalfos on `ActorLogicSimpleEnemy`): one Stalfos made a Wolfos; (c) the same rooms with nothing forced (control). Per mod: the changed kind is listed alive at the expected spot (not under the floor), the room's clear flag reads 0 while it lives after the others die, the flag sets within 10 s of its bridge kill, and (hands-on) of a sword kill. Pass for a node class: both kills set the flag, and the flag never sets while it lives. Only then may `GENERIC_NODE` widen to that class, one class at a time.

### Tests (25 Nov, with the game files)
- `cargo test -p ootrr-core -- gate_ enemy_rules difficulty settings` on the merge with stage 2 (c0cdae0b): 487 passed, 0 failed, 2 ignored. New: `an_unmapped_room_only_takes_kinds_that_beat_as_easily_as_its_own_and_simple_rooms_change_their_node_enemies`, `kinds_that_need_items_go_only_into_reviewed_rooms_that_do_not_lock`, `at_most_one_iron_knuckle_per_map`, `bosses_minibosses_and_fight_scene_kinds_are_never_changed_and_only_three_miniboss_kinds_are_placed_in_200_seeds` (400 plans: 4441 changes; placed Stalfos 368, silver Iron Knuckle 142, Dinolfos 62; never a forbidden kind, never two knights in a map, never a miniboss on a child map), `every_open_room_is_wired_and_no_kind_outside_the_kill_table_is_placed_in_200_seeds` (counts above; every change on a generic-actor node or a node a rewire row covers), `in_a_room_with_no_reviewed_row_on_a_child_map_every_way_upstream_lets_a_child_kill_the_old_kind_kills_the_new_one_in_400_plans`, `a_walking_stand_in_stands_on_the_floor_in_the_games_own_placements`; the damage-file test covers the two new rows (Beamos: explosives hurt it; the sword too, noted); the upstream-helper test covers them (`can_kill_iron_knuckle`, `can_kill_beamos`); the build test (12 seeds on the game files: 131 enemies changed, each on a walk-mesh floor, 5 seeds with a silver Iron Knuckle and exactly one wake edit, the knight carries the wake key). The catalog (`data/enemy_gates.json`) was rebuilt from the game files for the new kinds (24 enemies gained options).
- Release build 071 (code of c0cdae0b, the merge with stage 2 on nightly b17a3680). Default settings (seed text `pr groups`): byte-identical to nightly b17a3680's own build, 295 files. Off, Same ground and Any kind (seeds `cmp-off`, `cmp-ground`, `cmp-any`): byte-identical to stage 2's build at bf214e99 (build 076), 289, 301 and 302 files.
- Build sweep: 20 seeds with the option on (10 alone, 10 with the time savers), each `generate`, `build` and `flow-loads`: 20 of 20 passed; 244 enemies changed in 5 to 7 rooms a seed.
- Upstream CI steps without game files (release build; `cargo test --release --locked -p ootrr-web -p ootrr -- stdio options_parse jobs::`): pass, 9 tests. Audits: FAIL 0 (the WARNs are in upstream files). `push_check.py --base origin/nightly`: 0 findings. 0 commits behind nightly.
- `cargo test --workspace`: not run on c0cdae0b; run on the SoH rules commit (see "SoH rules" below).

### How to test it in the game
Tester plan: `<playtest folder>\er3\PLAN.md` (seed and mods named there): Ice Cavern room 1 with a Beamos and a miniboss kind (standing, listed, the room opening on their deaths), the Death Mountain Crater hammer grotto (a room with no reviewed row, newly open: the new kinds listed and the chest appearing), each with an option-off control. By hand: build with Enemy randomizer "Any kind, with logic" and the time savers; the build report names each changed room and what the logic asks for (or "no logic change").

### Requirements, line by line (stage 3 brief)
| Asked | Answer |
|---|---|
| Part 2: every counter and generic-node kill room may change; a room without a reviewed row only takes kinds `covers` its own; exceptions as data with reasons; floor and space rules unchanged | Done: 20 rooms open to the plan (6 reviewed, 14 with no row), 7 change in practice (table above). Exceptions in `KEPT_ROOMS` with reasons (9 new rows). Changed from the brief by a game result: only rooms whose waited-on enemies all sit on `ActorLogicSimpleActor` (room 22). |
| Typed-node rooms unchanged; a probe plan for a tester | Done: closed; the probe is above and in the tester plan. |
| Part 1: Stalfos, Dinolfos and the silver Iron Knuckle placed; those kinds replaced where not kept; never `MiddleBoss`, Lizalfos, white or black Iron Knuckles, Dead Hand, bosses; kill rows checked against damage files and upstream helpers; boss test extended | Done (tests above). Iron Knuckles are never replaced (they all sit on kept lists or fight stages). |
| Part 3: a kill row can state an adult need; such kinds only in reviewed rooms that do not lock; which kinds qualify and why | Done: the Beamos (above); placed only where the room neither locks nor holds the player in, which is stricter than "does not lock". |
| Part 4: Navi off is today's rule, test kept | Done. |
| Off, Same ground and Any kind generate and build as before | Done: byte-identical to stage 2's build (076) for all three, and the default output to nightly b17a3680 (Tests above); for 4 seeds per preset, off, Same ground and Any kind give the same placements, entrances and playthrough. |
| 5 presets x 50 seeds beatable; 20-seed build sweep with flow-loads; workspace; audits; push check | 250 of 250 generate with a playthrough in the world with the kill rules (150 also replayed in a rebuilt world); sweep 20 of 20; audits FAIL 0; push check 0; workspace: see Tests. |
| Counts: rooms by group, kinds placed, how often the logic changes an item placement in 250 seeds | Above; 0 of 250 seeds place items differently (why: point 2 above); 80 of 250 carry an adult explosives need from a Beamos. |
| Build, tester plan | Build 071; tester plan `<playtest folder>\er3\PLAN.md` (seed `er3-4`: a Beamos and a Baby Dodongo in Ice Cavern room 1, a silver Iron Knuckle in the hammer grotto; mods built; selftest passes; `check_harness` 0 FAIL, 1 deliberate WARN for bridge kills). Not run yet. |

### SoH rules (25 Nov)

#### Decisions
- **25 Nov (user):** on the five stage 3 defaults, "do what SoH does": Beamos banned from every clear room and timed room, free elsewhere; no age rule for Stalfos, Dinolfos and Iron Knuckles (Stalfos kept out of the child Spirit Temple clear room only); Iron Knuckles randomized except Nabooru's and the MQ Spirit Trial one; bosses never; the castle escape randomized as a timed room; no rule keyed on Return with Navi; logic like SoH, or the reason it cannot be. Where the data cannot do what SoH does, the safe behaviour stays and the reason is below.
- **28 Nov (user):** hazard damage to a swapped enemy is not a fault. A kind is kept out of a map only if it soft-locks or blocks the way on. Applied: the Ice Cavern Torch Slug ban is removed; the Ice Cavern Dodongo ban is added (an enemy the game never created in room 1; the room opened without it, so this is not a soft-lock fix: the seed only loses the enemy).

#### What follows SoH now
| Rule | Here |
|---|---|
| Beamos out of clear and timed rooms, free elsewhere | No kind that needs items goes into a room that opens on its enemies (`gate_plan::plan_of`, test `kinds_that_need_items_never_go_into_a_kill_room_and_spirit_temple_rooms_take_no_stalfos`). With "Any kind, with logic", a Beamos may replace an ordinary enemy outside kill rooms (`swap_any::target`); the same rules as every Any kind swap keep it out of rooms that lock or count. Same ground and Any kind never place one (test `beamos_is_a_target_only_with_logic_and_never_a_source`). |
| No rule keyed on Return with Navi | The plan no longer reads the setting (`Opts::navi_out` removed); a room that locks takes only kinds `covers` allows unless its way in is gated. |
| Stalfos out of the child Spirit Temple clear room | No Stalfos goes into any Spirit Temple kill room (`gate_kills::BANNED`). |
| No Dodongo in the Ice Cavern (not a SoH rule; seen in the game, 28 Nov) | A Dodongo placed in Ice Cavern room 1 (seed `er3-4`, the slot of the Freezard at placement `0x0d91c16e19a8d11e`) was never in the actor list in three reads, while a Wolfos and a silver Iron Knuckle placed in the same slot were created. The room opened without it: the flag turned 1 and the gate opened once the Tektite and the Freezard died, so the seed only loses that enemy and no soft-lock was seen. The cause was not found; the enemy is kept out so a seed does not lose it. No Dodongo goes into any Ice Cavern map (the map names `IceCavern*`; the catalogue holds two Ice Cavern kill rooms, room 1 and the Iron Boots room). `swap::KEEP` carries the rule: `gate_scan.rs` reads it when it builds the room catalogue, so the Dodongo is no option of the Ice Cavern enemies in `data/enemy_gates.json`. `gate_kills::BANNED` repeats it for kill rooms and only guards a catalogue built before it. Same ground and Any kind never place a Dodongo (a big kind) outside kill rooms, so the rule changes only the kill-room plan. Tests: `no_dodongo_is_placed_in_the_ice_cavern_in_400_seeds`, `the_ice_cavern_bans_the_dodongo_and_only_there`. |
| Torch Slug allowed in the Ice Cavern again (user, 28 Nov) | Commit c4bae2d7 had banned it after one slug placed in room 1 lost 2 to 6 of its 8 life within seconds of Link arriving (5 of 5 loads) and ran from him until it relit. The only evidence was hazard damage on arrival; no soft-lock was seen. The user's decision: hazard damage to a swapped enemy is not a fault, and a kind is kept out of a map only if it soft-locks or blocks the way on. The ban, its tests and its three catalogue options are removed; the Dodongo test asserts the kill-room plan places the slug there again. Played by a scripted driver on commit 558c1400 (`playtest/er3/RESULTS-slug.md`): the room opens with a slug in it in both seeds (`slug-62`, `slug-22`) and in the control (flag 1 after the last counted kill, Link passes the ice gate), no soft-lock seen. The slug was never killed by the sword (0 of 4 sessions: it ran from Link, or died by itself once, or was bridge-killed), so a sword kill of a Torch Slug in that room is unproven. |
| Iron Knuckles randomized except Nabooru's and the MQ Spirit Trial one | `swap::KEEP` now keeps only Nabooru's Iron Knuckle (`Enemy_MiddleBoss_IronKnuckle`) in the Spirit Temple. The white and black Iron Knuckles of Ganon's Castle room 24 stay out (`gate_kills::NEVER_FROM`). |
| Bosses never | Unchanged. |

#### Where SoH is not followed, and why
- **Spirit Temple Iron Knuckles (rooms 12 and 25) still keep their kind.** The rooms wait on them through an `ActorLogicSimpleEnemy` node, and a changed kind on that node does not count when it dies (Ganon's tower room 22, seen in the game). Such a room opens only through a rewire row, and the one rewire (room 22) is not yet seen in the game.
- **The castle escape keeps its two Stalfos.** They are `Enemy_Stalfos_AlwaysRespawn` on `ActorLogicSimpleEnemy` nodes that open the escape's switch shutters, the same case as above, and More enemies leaves the map alone. The row stays in `gate_kills::KEPT_ROOMS` until a rewire for this node class passes a game test.
- **Miniboss kinds on child maps, in rooms with no reviewed row.** No miniboss kind is placed there. Such a room changes no logic only because every way that beats its own enemy also beats the new one, and upstream lets a child beat a Dinolfos with Deku Sticks but not a Stalfos; the kill table has no Deku Stick row checked against the game's damage files. Test `in_a_room_with_no_reviewed_row_on_a_child_map_every_way_upstream_lets_a_child_kill_the_old_kind_kills_the_new_one_in_200_plans` fails without this rule (Dinolfos to Stalfos in the Death Mountain Crater hammer grotto, child map). Rooms with a reviewed row have no age rule: their logic asks for what beats the new kind.
- **Stalfos in every Spirit Temple kill room, not only the child one.** The gate data does not say which room the child clear room is.
- **Logic.** SoH has no item logic. Here the reviewed rooms still ask for what beats their new kinds, so no seed is unbeatable; rooms with no row change no logic by construction.

#### Tests (25 Nov, with the game files, commit 5788d484)
- `cargo test -p ootrr-core -- gate_ enemy_rules swap difficulty::tests`: 139 passed, 0 failed.
- Plans, 200 seeds: 2360 gate enemies changed (reviewed counter rooms 2046, rooms with no row 314) in 7 rooms; kinds placed green Bubble 945, Wolfos 389, red Tektite 288, Stalfos 190, Dodongo 160, Baby Dodongo 141, silver Iron Knuckle 83, Dinolfos 71, ReDead 61, Torch Slug 32 (recounted 27 Nov, after the Ice Cavern Torch Slug rule, which 28 Nov removed again: counts not redone); no Beamos in a kill room.
- 5 presets x 50 seeds with the option on: 250 of 250 generate with a playthrough in the world with the kill rules (150 also replayed in a rebuilt world); 0 of 250 place items differently from the option off.
- `cargo test --workspace --no-fail-fast` on 5788d484: 2462 passed, 0 failed, 13 ignored.
- Release build of 5788d484 against nightly 2be61b88's own build, each into an empty folder: the default settings are byte-identical (296 files); Same ground with More enemies 300% (both run `swap::made_as` and the knight wake check) differs in 4 files, the Forest Temple and adult Market maps and the size table. That is the Deku Baba fix (Initial MR Draft), which nightly does not have.
- Build sweep, 20 seeds with the option on (10 with the time savers), each `generate`, `build` and `flow-loads`: 20 of 20 built, no missing loads; 8 to 14 gate enemies changed in 4 to 7 rooms a seed.
- Not played in the game. Not counted: how many Beamos the Any kind swap places outside kill rooms (the build report counts swaps per map, not per kind).

#### Game results of commit 5788d484 (26 Nov; history)
Scripted runs (bridge kills, no weapon) on commit 5788d484 first reported two rooms that did not clear with changed enemies. Both reports came from faults in the test harness, not from the mod (`docs/reports/2026-11-26-investigator-enemy-rando-2.md` in the working notes). Commit 1ed4e7ca closed room 22 and banned the Wolfos from Ice Cavern room 1 on that evidence; it was reverted, so the code is the code of 5788d484 again.
- **Ganon's tower room 22 (rewired): PASS in the game.** With the harness fixed, the rewired room cleared with changed guards in a scripted run on a build of 5788d484 (rewire084/ganon22, bridge kill, no weapon). A sword kill of a changed guard is still a hands-on check.
- **Ice Cavern room 1, Wolfos: ban withdrawn.** The cause of the missing Wolfos was the harness; the mod does nothing to the Wolfos there.
- **Ice Cavern room 1, Wolfos seen idle: open.** A player watching a scripted run saw the changed Wolfos stand still and not attack. A probe on the same build did not reproduce it: the Wolfos ran at Link and hit him (life 80 to 65). Its placement keeps the room's AI group, enemy-counter link and groups; game-placed Wolfos carry no wake key either. Cause not found; no change made. The stage 3 test plan should check that each changed enemy attacks, since a room that clears when its enemies die does not show this.

### The locked doors of the kill rooms show no bars

A person played Ganon's tower room 22 on a build of commit 5788d484 (26 Nov): both changed guards died to the sword and the north door then opened, so the room works. The door showed no lock or bars while it was shut.

**From the game files, the unmodified room shows no bars either.** Room 22 has two shutter sets in its module, one for each door. Each set takes the constant inputs `InvalidLatticePlusZ` = true and `InvalidLatticeMinusZ` = true, and the set's module wires each input to `Logic_Delete` of that side's bar actor. So both doors are locked from inside the room (`LockPlusZ` = NOT `InsideGanonCastle_Dungeon_Room22_Cleared`) with no bars on any side. The rewire does not change these inputs: it edits only the two guard nodes, and the test `room_22s_changed_guards_get_room_20s_node_and_nothing_else_in_the_module_changes` holds every other element to the game's own bytes. In the build tested, the door actors, the bar actors and the two enemy counters of room 22 are also the game's own. The two enemy placements differ in kind and by 0.003 in height, and the red Tektite carries its territory name.

No change is made. Adding bars would show something the unmodified game does not.

**The door has no other lock look.** The door actor (`Obj_InsideGanonCastle_SwitchShutter_A_02`) plays only opening, closing and pushing animations, so the bar actors are its only locked look. Each doorway also holds an `Obj_EnemyCounter_A_01` linked to the two guards. The game draws gems with this actor at some other doors, but none show at room 22's north door in the control view below. Why it shows nothing there is not established.

**Seen in the game (26 Nov, scripted):** with the option off (the game's two Stalfos, commit 5788d484, with `skip_intro`, `skip_cutscenes` all and `faster_chests`), the north door shows no bars and no lock while both Stalfos live, the same as with the option on. Neither the time savers nor any other edit of that control build hides a lock: it writes no door, bar, counter or shutter module file, and its two `InsideGanonCastle` map files differ from the game's only in chest contents. A build with no mod at all was not viewed.

The other rooms whose enemies this option changes, with the sides their module locks. The mod writes no shutter input and no door actor in any of them, so each door looks as the unmodified game builds it:

| Room | Bars on the locked sides (game files) |
|---|---|
| Ganon's tower room 22 (rewired) | none, both doors |
| Ganon's tower room 20 | none, both doors |
| Fire Temple room 15 | none |
| Shadow Temple room 21 | none |
| Jabu-Jabu room 9 | bars on `PlusZ`, none on `MinusZ` |
| Ice Cavern room 1 | no shutter lock in the module |
| Death Mountain Crater hammer grotto (child and adult) | no shutter lock in the module |

Locked doors with no bars are common in the unmodified game: of the locked sides in all room modules, 60 have no bars, 47 have bars and 8 could not be read as either (a script over `ootrr ainb-dump`, 1294 modules).

### Tests with nightly 240af8b merged (26 Nov)

- `cargo test --workspace --no-fail-fast` with the game files: 2491 passed, 0 failed, 13 ignored. The merge needed no code fix.
- The default build of this branch is byte-identical to the default build of nightly 240af8b (281 files).
- Audits: `randomizer` FAIL 0 (15 WARN), `difficulty-mod` FAIL 0.
- Room 22 test mods (seed `r22-8`, option on and off) build with no missing loads. The room still gets a red Tektite and a Torch Slug.
- Not played in the game on the merged code.

### Tests with nightly 52db1a1 merged (27 Nov)

- The merge changed two entries of the shipped room catalogue (`data/enemy_gates.json`): the Gerudo Training Ground Heavy Block Fourth Chest and the Spirit Temple First Mirror Left Chest are new locations in rooms that open when their enemies are beaten. The catalogue was regenerated with `OOTRR_UPDATE_PINS=1`.
- Not played in the game on the merged code.

### Tests with nightly ce63c08 merged (27 Nov)

- The merge (Full Wallets, Ice Traps and Requiem, the Ice crash fix) touched no file of this branch and needed no change. The room catalogue needed no change: the game data folder of nightly is the same as at 52db1a1.
- `cargo test --workspace --no-fail-fast` with the game files: 2512 passed, 0 failed, 13 ignored.
- The default build of this branch is byte-identical to the default build of nightly ce63c08 (286 files).
- Audits: `randomizer` FAIL 0, `difficulty-mod` FAIL 0.

### Tests with the Ice Cavern Torch Slug ban (27 Nov; the ban was removed on 28 Nov, see the next section)

- `cargo test -p ootrr-core -- gate_ enemy_rules difficulty settings no_torch_slug` with the game files: 496 passed, 1 failed (`the_shipped_gate_catalog_matches_the_game`: the ban drops `Enemy_TorchSlug` from three Ice Cavern enemies' options in `data/enemy_gates.json`; regenerated with `OOTRR_UPDATE_PINS=1`, and the test then passes).
- `cargo test --workspace --no-fail-fast` with the game files on the head with the territory change (27 Nov): 2516 passed, 0 failed, 13 ignored.
- Which test fails without which row (run in this worktree): with `swap::KEEP` removed alone, the Same ground test (302 Torch Slugs placed over 100 seeds), the Any kind test (143), `the_shipped_gate_catalog_matches_the_game` (the catalogue gains the slug options back) and `the_ice_cavern_bans_the_torch_slug_and_only_there` fail; the kill-room plan test still passes, because `BANNED` stops the slug there. With `BANNED` removed alone, only `the_ice_cavern_bans_the_torch_slug_and_only_there` fails: the catalogue no longer holds the option, so `BANNED` only guards a stale catalogue.
- The 159 Torch Slugs in the Ice Cavern that the kill-room plan test counted over 403 seeds (200 `seed{i}`, 200 `er3-{i}`, `er3-4`, `att-2`, `att-4`) were counted against the old catalogue, with both rows removed; it is that plan test's number only. Each of the three swap tests also asserts that the Ice Cavern run placed something, and that the Forest Temple control places a slug.
- Recounted with the rule: the Any kind 20-seed test still gives 1468 swaps and Torch Slug 84 (no Ice Cavern swap picked one); the 200-seed plan counts (2360 enemies changed; Torch Slug 32) replace the old ones in the stage 3 test lists.
- Not played in the game on this commit.

### Ice Cavern: Dodongo banned, Torch Slug allowed again (28 Nov)

- Seen (build 177, `playtest/er3/RESULTS-ice1.md`): seed `er3-4`, Ice Cavern room 1, Dodongo at placement `0x0d91c16e19a8d11e`: never in the actor list (3 reads; `enemyhp` refused: no actor with that placement hash); the Wolfos of `att-4` and the silver Iron Knuckle of `att-1` in the same slot were created. The room opened once the Tektite and the Freezard died (flag `IceCavern_Room01_Unlocked` = 1). Offline report: the placement and its group links are right; why it was not created is not settled.
- `cargo test -p ootrr-core -- gate_ enemy_rules difficulty` with the game files, on the Torch Slug commit: 391 passed, 0 failed, 1 ignored. The kill-room plan test over 403 seeds (200 `seed{i}`, 200 `er3-{i}`, `er3-4`, `att-2`, `att-4`): 958 Ice Cavern changes, 0 Dodongos there, 285 Dodongos in other kill rooms, Torch Slugs there again (asserted above 0).
- Other kill rooms that may still get a Dodongo (no change made): Ganon's Castle room 20 (locking) and room 22, the Dinolfos stage and the white Iron Knuckle stage. A Dodongo in Ganon's tower room 22 was listed at 6/6 life in the game (`playtest/er2-logic/results/trace.jsonl`).
- Torch Slug in the Ice Cavern since the ban was removed, played by a scripted driver on 558c1400 (`playtest/er3/STEPS-slug.md`, mods of seeds `slug-62` and `slug-22`, results in `playtest/er3/RESULTS-slug.md`): room 1 opens with a slug in it in both seeds and in the control; the slug was never sword-killed (it runs, or died by itself once, or was bridge-killed), so its sword kill is unproven. Not played with the ban on the Dodongo.
- Ganon's Castle room 22 on 558c1400 (`playtest/er2-room22/STEPS.md`, build 188 sections): logic arm (Torch Slug and red Tektite): the Tektite died by sword (the slug by bridge kill), `Room22_Cleared` read 1 and one A press moved Link through the north door; control arm (two Stalfos, bridge kills): flag 1 and the door opened. Scripted, not played by a person.

### Territory names from another map (27 Nov)

- `PLACE_KEYS` gains "Territory". Test `parameters_from_another_map_lose_their_place_keys` now holds a red Tektite and a Dodongo donor with a `CustomTerritoryName` key and asserts no key containing "Territory" survives `loose`; without the addition it fails. The game-file test `the_game_maps_swap_only_free_enemies_within_their_class` already asserts no place key reaches an enemy kind new to a map.
- Built mods of seeds `er3-4`, `att-1` to `att-4` compared before and after (swap lists of the mods): every red Tektite that carried `Enemy_Tektite_Red_CustomTerritoryName` from another map (Dodongo's Cavern, Fire Temple, Shadow Temple, Ganon's Castle, Jabu-Jabu's Belly, Ice Cavern; 10 placements) loses it, and nothing else about those placements changes. In the same builds the Ice Cavern room 1 placements that differ from before the ban, the slug ones and others because the options changed the random stream: er3-4 Wolfos to Dodongo and Torch Slug to red Tektite; att-1 green Bubble to silver Iron Knuckle; att-2 Baby Dodongo to red Tektite and Torch Slug to green Bubble; att-3 green Bubble to red Tektite; att-4 Baby Dodongo to Wolfos and Torch Slug to Baby Dodongo. Nothing outside the Ice Cavern changed kind.
- Where the keys live in the game files (probe over every map): territory names on Hyrule Field Poes and red and blue Tektites, Lake Hylia and Zora River blue Tektites, and two Spirit Temple Lizalfos (`IsUseCustomTerritory`, `UseCustomTerritoryName`).
- `Enemy_TorchSlug_IsDisableRoomOutWarp` (Bool true) is on four Spirit Temple Torch Slugs only. A donor is the free placement with the fewest keys, the same whatever the seed, so a slug from another map is the plain one; over the game files, Same ground copied the key only to a Spirit Temple slug (its own map). Any kind was not probed. What the key does is not in any file read here (the name says a slug stays in its room instead of warping out); not filtered, since nothing showed harm.

### Perched Keese and the ReDead finding (28 Nov)

**Seen in the game (build 177, round 3):** red Bubble `0x5745392b33ce8d4a` (seed `att-2`, Dodongo's Cavern room 3) never noticed Link standing 1.7 units away. Offline cause (investigator report of 28 Nov, from the game files, not yet seen in the game): all 42 vanilla `Enemy_Keese` are wall or ceiling mounted (`IsCreateOnSurface`, X or Z rotation of plus or minus pi/2), and the swap kept the Keese's `Rotate`. The Bubble notices only inside a 45 degree front cone (8 units), or within 1.4 units all round; tilted, its front axis pointed up. Its height also dropped by the hover difference (Keese 2.5, Bubble 1.5 in a dungeon) although the Keese sat on a wall 1 unit above the floor.

**Fix (`swap::perch`, `swap::swapped`, `swap_any::wall_floor`):** when the old kind is a percher and the new kind is not:
1. The up axis of the old placement is read as R = Rz Ry Rx. Checked on the 93 vanilla Keese placements of all maps: for the wall mounts, 38 of 45 have that normal pointing towards the middle of the other actors of their room; the other Euler order gives 19 of 45, which is chance. A wall mount (up axis within 30 degrees of horizontal) gets `Rotate` `[0, yaw, 0]` with the yaw along the wall's normal, so the new enemy faces away from the wall. A ceiling mount keeps its yaw, and a Keese already upright keeps its yaw. Percher to percher, and every other source, keep `Rotate` as before.
2. Height. A wall Keese is not treated as hovering. With a navmesh fit (Any kind, a floor within 6 units below it) the new enemy is placed on that floor plus its own usual height. Otherwise (Same ground, or no floor found) it keeps the Keese's height with no lowering. A ceiling Keese's replacement hangs its own usual height below the ceiling placement, at least 1.5 units (a Poe's usual height is 0, which would put it in the ceiling). No vanilla Keese is ceiling mounted in this reading (of the 93: 42 wall mounted Keese, 3 Truth Keese, 32 upright Fire and Ice Keese, 16 with no rotation), so that arm is a guard for placements the game does not have. Chosen because the Keese's height above the floor is not known from the placement (it sits on the wall), and a lift taken from a guessed hover height put the Bubble 1 unit lower than its place.
3. Position (added after build 192, see below). A wall Keese sits on the wall plane or just inside it, so its replacement is moved `swap::WALL_OUT` (1.5 units) out along the same wall normal, in x and z; the height rule above is then read at the new spot (`wall_floor`). The push is kept only where the walk mesh has floor at the new spot (`swap::place`, called from `swap_any::swap_list`): with no floor there the replacement keeps the Keese's own x and z, as before. Same ground has no floor data and so does not push at all (its output is as before the push), and kill-room swaps (`gate_swap::rekind`) do not push either, because their height is read at the Keese's own spot. Ceiling, upright, percher-to-percher and non-percher sources keep their position. Of the game's 42 wall Keese, 29 have floor at the pushed spot and move (27 of them with 0.43 units of room), 13 stay on their wall spot. Whether any wall Keese is a kill-room source of a non-percher is not known: the gate catalog lists Keese as a kind, not whether a placed Keese is a source; the rule above makes it safe either way.
4. Same ground output changes for these swaps, so the `enemy_randomizer_same_ground` pins moved (`OOTRR_UPDATE_PINS=1`, on purpose; moved again by the position change).

**ReDead (finding, nothing changed):** a swapped ReDead sits by default. `Enemy_Redead_IsInitialStateCrouching` defaults to true (21 of 33 vanilla ReDeads sit, 12 set it false), and a sitting ReDead notices Link only inside an 80 degree front cone up to 7.5 units, or within 1.4 units all round. ReDead `0x4026b4a43972904d` kept the Baby Dodongo's rotation and Link stood 114 degrees off its front, 1.7 units away. That is the game's own behaviour, not a fault of the swap. Live check: `playtest/er3/STEPS-perch.md`.

**Played on build 192 (scripted, a live driver, 28 Nov; the mod with the upright rotation and no push-out):** the swapped ReDead attacked from the front: it stayed seated 1.65 units away outside its cone for about 40 s, then at 3 units on its front axis it left Sit within 2 to 6 s (Attack_Loop at 0.75 units on the first read), the game's own cone. The red Bubble was upright (yaw pi) at (65.50, 98.55, 16.00), which is the wall plane, and stayed in Wait for about 22 s with Link 2.9 units from it (22 degrees off its front); the Fire Keese in the same room attacked. Two screenshots from 1.5 and 2.9 units did not show the Bubble. Reading: upright was not enough; the Bubble most likely sat in the wall, and its brain checks for a fight only while it is on screen (investigator report of 28 Nov, element 16 of `Bubble.brain.wander.module`; the bypass is inferred, not read).

**Second fix: out of the wall (`swap::WALL_OUT`).** Is (65.5, 98.55, 16.0) in the wall? The walk mesh of Dodongo's Cavern cannot say: at x 65.5 it has floor to about z 15.4 (floor height 97.2 at z 13, 97.47 at z 15; no floor at z 15.5 or beyond; distance to the mesh edge 0.45 at z 15, 0 at about 15.45, 0.52 at z 16), so the Bubble stood about 0.55 units past the edge of the walkable floor. A walk mesh is cut back from the real wall by an unknown amount, so this fits both "in the wall" and "just in front of it"; the game's collision is not read by the mod. What the data does say: none of the 42 vanilla wall Keese has walk-mesh floor under its x and z (all 42 sit past the mesh edge), while the vanilla non-Keese fliers do (distance of a flier's floor point to the nearest mesh edge: red Bubble n 24, 25th percentile 0.43, median 0.99; Biri n 18, 25th 0.34, median 1.01; Poe n 8, 25th 1.07, median 1.55; green Bubble n 4, about 0.34; there are no placed Shabom). The margin is picked from that: walking out along the wall normal in 0.25 steps, the first spot that has walk-mesh floor and at least 0.43 (the Bubble's 25th percentile) of clearance is 0.75 to 1.25 units for 28 of the 36 wall Keese that reach one within 4 units (6 reach none, the rest need 1.5 to 3.75). `WALL_OUT` is 1.5: 27 of the 42 end on mesh floor with that clearance (0 before the push), the Dodongo's Cavern Bubble ends 0.7 inside the edge at (65.5, 14.5). Not derived from the actor's own body size (collision shapes were not read). The other 15 wall Keese (6 reach no such spot within 4 units, 7 need 1.5 to 3.75, and 2 have mesh floor with room nearer in but not at 1.5) have less than 0.43 units of room at 1.5. Of those, 13 find no mesh floor at the pushed spot and are left on their wall spot (a guard added after review: the first version pushed them over whatever lay there), 2 are pushed onto floor with less room. Not judged in the game.

Not yet seen in the game: the Bubble after this second fix.

### Red Bubble is never a replacement (28 Nov)

**Seen in the game (builds 192 and 194, seed `att-2`):** after the upright rotation and after the push out of the wall, the red Bubble in Dodongo's Cavern room 3 was still idle (Wait) with Link beside it, while the Poe that replaced a wall Keese in the same way attacked.

**Cause (investigator report of 28 Nov, from the game files; not seen in the game):** the red Bubble is a lava lurker. All 33 vanilla `Enemy_Bubble_Red` sit under a lava plane (`MinusObj_EldinHardLavaPlane_A_01`), 2 to 7 units below the walkable floor, and rise when Link is above them (`ApperMinHeightLimit` 2.5 to 6.0 is about that rise). Its close sight is vertical 0 to 6 with intuition off, so it cannot look down; the swapped one stood 1.7 to 1.9 units above a solid floor, with Link below it, the opposite of every vanilla case. The other fliers can look down (Keese -10 to 10, Biri -20 to 10, green Bubble -10 to 5, Poe -3 to 15). So a red Bubble placed above a floor is expected never to notice Link in any value, not only from a Keese.

**Change:** `swap::NO_TARGET` lists `Enemy_Bubble_Red`. It is a target exclusion, not a kind-table flag: `horde::KINDS` also drives the More enemies feature, the donor pool and the source side, and a vanilla red Bubble still counts as a source and can change to another flier as before. `swap::options` (Same ground), `swap_any::options` (Any kind, and with logic) and `gate_scan::Place::fit` (kill rooms) all refuse it. `data/enemy_gates.json` did not change: no kill room offered it. The two earlier fixes stay: they are right for every other kind (the Poe now attacks). The later fix, placing it at floor height with `ApperMinHeightLimit` about 2.5, needs a live probe first and is not done.

Tests: `swap::tests::no_enemy_becomes_a_red_bubble_but_a_red_bubble_can_still_change` (Same ground, Keese and red Bubble slots, 8 seeds), `swap_any::tests::no_enemy_becomes_a_red_bubble_in_any_kind_mode` (Any kind, walkers and fliers, 8 seeds), and the gate catalogue test asserts no option is the red Bubble. Not seen in the game.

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

### 3rd MR Draft
**Title:** Improved Difficulty > Enemy randomizer Improvement: Any kind, with logic (kill rooms change too and the seed's logic knows what beats them)

Rooms that stay shut until their enemies are beaten kept the game's own enemies under every Enemy randomizer choice.

With the new choice "Any kind, with logic", the enemies of some of those rooms, reviewed by hand (the first room of the Ice Cavern, two fights in Ganon's tower, and rooms in the Fire Temple, the Shadow Temple and Jabu-Jabu's Belly), can become other kinds, only where they have floor to stand on, and the seed's logic asks for what beats the new kinds before it counts on what the room guards. The new kinds are limited to ones a sword should beat, so the logic seldom asks for more.

Bosses and minibosses are never changed and never placed. Not yet fully random: most kill rooms keep their enemies, and no kind that only dies to bombs or the hammer is placed yet, though the logic can already ask a child for bombs where a kind needs them.

This PR adds that choice. It was checked by scripts in the game, not yet played by a person.

Depends on the 2nd MR Draft above (Any kind), the Deku Baba fix and the Navi warp fix (Return with Navi is the way out of a room that locks).

For details about implementation and testing, see difficulty-mod/docs/features/26-enemy-randomizer.md.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

### 4th MR Draft
**Title:** Improved Difficulty > Enemy randomizer Improvement: Any kind, with logic reaches more kill rooms, moves minibosses and places Beamos

With "Any kind, with logic", only the 7 hand-checked rooms that stay shut until their enemies are beaten could get other enemies, and only enemies a sword beats.

Most of those rooms kept the game's own enemies, Stalfos, Dinolfos and Iron Knuckles never moved, and no enemy that only bombs beat was ever placed.

This PR lets more of those rooms change (a room without a hand-checked logic entry only gets enemies that whatever beats its own also beats), moves Stalfos, Dinolfos and silver Iron Knuckles into and out of them, and puts a Beamos into a room you can walk back out of, with the seed's logic asking for bombs past it. Bosses and fights with their own scenes never change.

Checked by tests and scripts, not yet played in the game. It builds on the previous draft (Any kind, with logic).

For details about implementation and testing, see difficulty-mod/docs/features/26-enemy-randomizer.md.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

## Commit message

```
Enemy randomizer can now change any kind, and kill rooms with logic

The Enemy randomizer (Difficulty > Enemy randomizer) is now a choice of Off, Same ground, Any kind and Any kind, with logic. Off by default. Same ground is what the checkbox did. Any kind also turns walkers into fliers and fliers into walkers where there is floor below. Any kind, with logic also changes the enemies of rooms that stay shut until their enemies are beaten, and the seed's logic asks for what beats the new kinds. Old settings strings, settings files and presets with true or false still load, as Same ground and Off.

## Cause

The checkbox only swapped a kind for another of the same ground class, and every room that waits on its enemies kept the game's own, because a swapped enemy there could leave the room unwinnable or the logic wrong. The Forest Temple Deku Babas the logic counts on for sticks and nuts could be swapped away on adult maps.

## Change

- `difficulty/swap.rs`, `swap_any.rs`: the four values. Any kind reads the walk meshes to place a new class only where it has floor and room, and keeps every enemy in a room with a locking door or an enemy counter, and every enemy something refers to. Deku Babas keep their kind on every map.
- `difficulty/gate_*.rs`, `data/enemy_gates.json`, `data/enemy_gate_rules.json`: the kill rooms the last value may change, the kinds each may take, the plan per seed and the map edits. Bosses, minibosses with their own scenes and kinds that cannot be beaten or that leave their room are never placed.
- `difficulty/gate_rewire.rs`, `ainb/retype.rs`: Ganon's Castle room 22 creates its two guards on a node class that only counts the game's Stalfos. A changed guard's node becomes the node class room 20 uses, so the room counts the new kinds and opens.
- `slice/enemy_rules.rs`, `slice/generate.rs`, `slice/starts.rs`: with the last value only, the logic gets a kill rule on every check and exit a changed room guards. Every other value builds the world as before.
- `settings/list.rs`, `settings/state.rs`, `settings/presets.rs`: the checkbox becomes a choice with the same number (150) and default. `swap::legacy` maps an old true or false, so default seeds and old settings strings are unchanged.
- `required.rs`: `Phive/NavMesh` and `Phive/StitchedNavMesh` are unpacked for every build (about 34 MB), so a build from a game package places the same enemies. Default output does not read them.
- `difficulty/swap.rs`, `gate_kills.rs`, `data/enemy_gates.json`: no Dodongo is placed in the Ice Cavern by any value. One placed in its first room was never created in the game (3 reads), while a Wolfos and a silver Iron Knuckle in the same slot were; the room opened without it, so the seed only loses that enemy. `swap::KEEP` carries the rule: the room catalogue reads it (`gate_scan.rs`), so the Dodongo leaves the options of the Ice Cavern enemies, and `gate_kills::BANNED` repeats it for kill rooms and only guards a catalogue built before the rule. Dodongos still go into other kill rooms (Ganon's Castle rooms 20 and 22, the Dinolfos stage, the white Iron Knuckle stage). The Torch Slug is allowed in the Ice Cavern.
- `difficulty/swap.rs`: `PLACE_KEYS` gains "Territory", so a donor from another map no longer carries a territory name (a red Tektite built from a Hyrule Field donor carried `HyruleField_NearKakariko` into three dungeons).
- `difficulty/wake.rs`, `horde.rs`: the knight wake edit is added once when both More enemies and the randomizer place a silver Iron Knuckle.
- `difficulty/swap.rs`, `swap_any.rs`: every vanilla Keese sits on a wall or ceiling, and a Keese replaced by a kind that does not perch kept that tilt (a red Bubble in Dodongo's Cavern never noticed Link 1.7 units away: its front axis pointed up). A wall Keese's replacement now stands upright facing away from the wall, a ceiling Keese's keeps its yaw, and neither is lowered by the hover difference; with a navmesh floor below, a wall Keese's replacement takes that floor plus its own usual height. In Any kind, a wall Keese's replacement is also moved 1.5 units out from the wall along its normal, where the walk mesh has floor at the new spot (otherwise it keeps the Keese's spot; Same ground and kill rooms do not move it): all 42 vanilla wall Keese sit past the edge of the walk mesh (on or in the wall), while the game's own Bubbles, Biris and Poes stand over it with a median 1.0 to 1.5 units to the nearest edge; 1.5 puts 27 of the 42 on mesh floor with at least 0.43 units of room (0 before), and 13 find no floor there and stay. Percher to percher and every other source keep their rotation and position.
- `difficulty/swap.rs`, `swap_any.rs`, `gate_scan.rs`: the red Bubble is never placed as a replacement in any value. All 33 of the game's red Bubbles lurk in lava below the floor and rise when Link is above them, and their close sight cannot look down, so one placed above a floor never noticed Link (idle in two game runs). A red Bubble in the game's own map still changes to another kind as before. `data/enemy_gates.json` is unchanged: no kill room offered it.
- `web/assets/js/search.js`: search words for the setting.

## Checked

- `cargo test --workspace` with the game files: 2697 passed, 0 failed, 13 ignored, on the branch merged with nightly d310b9fc (2560 on f99427b6 before it). Two tests for the red Bubble (no slot of any kind becomes one in Same ground or Any kind over 8 seeds, a red Bubble slot still changes; both fail with the exclusion list empty), and the Same ground pin moved on purpose because the red Bubble left the options. Seven tests for the upright rotation and height (a Keese's replacement stands upright, hangs right and keeps its height; a ceiling Keese's replacement, a Poe included, hangs below the ceiling; non-perchers and percher to percher keep their rotation; none tilted over 30 seeds; one over a navmesh floor); all but the "keeps its rotation" one fail on the code before that change (that one guards the limit of the fix). Eight for the push out of the wall: a wall Keese's replacement (Bubble, Poe, Biri) is 1.5 units out along the normal, only a wall Keese is moved, the Any kind swap keeps the new spot where there is floor, the height is read at the new spot, and over the game's 42 wall Keese 0 have mesh floor with 0.43 units of room at their own spot and 27 have it after the push (the last two fail with the margin set to 0); after review, three guards: no floor at the pushed spot keeps the wall spot (Any kind, synthetic, and over the game's maps: 29 move onto floor, 13 stay), Same ground never moves a wall Keese, and a kill-room swap keeps the Keese's spot and takes the fit height. The Ice Cavern plan test over 403 seeds counts 0 Dodongos in the Ice Cavern, 285 in other kill rooms, and asserts Torch Slugs there again.
- Default output is byte-identical to the default build of nightly 29a859e0 (298 files); after merging nightly d310b9fc it is byte-identical to that nightly's own build (301 files). The merge needed one fix: nightly dropped the has_explosives logic helper (explosives are Bombs alone), so the kill rows now say Bombs and a Stinger room also takes the kinds that row now covers. Same ground writes what the checkbox wrote over 20 seeds except for swaps that start from a Keese (rotation and height, above); that pin was moved on purpose.
- Every built-in preset, 50 seeds each with the last value: all 250 generate and have a playthrough with the kill rules. 20 seeds of generate, build and flow-loads pass.
- Driven in the game by test agents, not played by a person. Ganon's Castle room 22 with a red Tektite and a Torch Slug as guards: both are created when Link walks in, the door stays shut while they live, and once both die the room's flag is set and Link goes through the north door; with the option off the room's own Stalfos do the same. Ice Cavern first room: a Torch Slug loses life on arrival and runs from Link, and the room still opens in both seeds tried, once after the slug died by itself; a Wolfos and a silver Iron Knuckle in the Dodongo's slot are created. Death Mountain Crater hammer grotto: the silver Iron Knuckle is placed and starts its double attack. A red Tektite, a Stalfos, a Wolfos and a Beamos hurt Link; a ReDead attacks once Link stands in front of it and stays seated when he stands beside it (the game's own sight cone); a Poe in a wall Keese's place attacks after the push out of the wall. A red Bubble in a wall Keese's place stayed idle and was never seen on screen after both the upright and the push-out changes; the cause is in the game data (a red Bubble lurks below its floor and cannot look down), so it is no longer placed as a replacement, which has not been seen in the game. Fire Keese, Keese, Shabom, Guay, Biri and a Dodongo in Ganon's Castle room 20 were not seen to attack.
```
