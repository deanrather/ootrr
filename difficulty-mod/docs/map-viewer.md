# Map viewer (`ootrr-map`)

## What was requested

A map of the game for OOTRR developers, in a browser: collision, actors, the randomizer's checks, what each needs, and with Longshot running, where Link is and what has been collected. Written in Rust, read from the repository it is built in, with no outside crate and nothing added to the players' download. It can also be hosted on the web.

## How it works

- `map/` is its own workspace member with its own program. The packages copy only `ootrr`.
- `ootrr-map [<game folder or package>] [--update <folder or package>] [--mod <folder>]... [--port <number>] [--no-browser] [--no-live]` serves 127.0.0.1 only. `--no-live` never looks for a running game.
- `/api/info` says in `live` whether the program looks for a running game. The page of a program started with `--no-live` doesn't ask `/api/live`, and says so. The hosted page doesn't use that field: it asks after Connect.
- The page asks `/api/live` once a second and redraws only what an answer changes. The same answer twice rebuilds nothing.
- Collision is read from the game's body files: `bin`, `tag`, `shape`, `body`, `tile`. Placements: `maps`, `actors`. Names, logic text and mod comparison: `names`, `need`, `words`, `diff`, `mods`. Search and the mismatch page: `search`. Settings, seeds and reach: `seeds`. Running game: `live`, on `randomizer/mem`.
- While it runs, any web page open on the computer can ask `/api/live`, `/api/live/seed` and `/api/live/save`: Link's place, the save's items, and the seed's settings and placed items (none of a race seed, and not an `.apootrr` file's other contents). No other answer is open to another site. An `.apootrr` file's contents are stored, not compressed, so the 16 MB limit on the file is also the limit on what is read from it.
- The running game's seed is a guess: the newest seed file under the `mods` folders near the game, without folders whose name starts with an underscore. With two games running it follows the first it can read. The answer gives its process id.
- Saves and mods are looked for beside the game and up to three folders above it, saves then in Longshot's own save folder, so a game without a save of its own shows that one.
- Boxes round enemies, off by default: `/api/boxes` reads `ModelAabbMin` and `ModelAabbMax` of each `Enemy_` row from `RSDB/ActorInfo` of the game at run time, and from a compared mod's own copy of that file. The box is turned by the placement's `Rotate` and not scaled. An enemy with no size found has no box, and the page says how many. A mod's table is looked for only under the game's newest table name, so the new enemies of a mod built on an older table have no box.
- The filter "Vanilla enemies" is every `Enemy_` actor of the game that the compared mod leaves alone, without Gold Skulltulas, which have their own. `Enemy_FlockGuayManager`, `Enemy_KotakeKoumeBattleManager` and the museum's `*_Dictionary*` figures count as enemies.
- Link's place is trusted only after it has changed twice, the second time at most 3 seconds after the first, on the same map of the same game. Until then `/api/live` says `moving: false` and the page doesn't mark Link or cut the height at his floor, and says so. `Player_Pos_For_Map` has been seen not to change in three dungeons. Two writes at a map's load would be taken for walking.
- When the place can't be read, at the title screen for example, the watch starts again.
- The 3 seconds assume a request about every second. A browser may slow the timers of a hidden tab: at one request a minute a map entered while the tab is hidden isn't trusted until the tab is shown. The state belongs to the program, so every page, tab, site or script that asks `/api/live` shares it and changes it.
- The place is read while the game may be writing it, so a half-written one can count as one of the two changes.
- The page cuts the height at Link's floor while it follows him and his place is trusted. That cut isn't kept in the page's link, and ends when his place can't be read or trusted or he is on another map than the one shown. Turning Follow Link off leaves the cut as it is.
- A table, text or entry below the game's memory isn't read. An entry of the true/false and number tables must be of its table's kind, as `gdm.rs` checks. The kinds of the text and place tables aren't in the repository, so those entries aren't checked for it.
- `Player_Rot_For_Map` is one number. `randomizer/game/src/save/pos.rs` writes it into a save as the heading in degrees minus 180, beside `PlayerStatus.SavePosRadY` in radians. The running game uses the same convention: at e7e4d23c four facings read as a child in Kokiri Forest were within 0.1 degrees of it. The page shows the number and draws no arrow yet.
- It only reads. It writes no game file, mod, save or memory.
- "Checks in one version of a map" (`versions.rs`, `/api/versions`, with `?mod=<number>` for a compared mod): maps of one folder and one age are versions of each other. A check is listed when an actor of it is in the placement files of some versions and not of all. A compared mod's file replaces the game's. The answer gives the maps that have it and that don't, the maps elsewhere that have it, the rules as on the card, and where the data rows and the placement files disagree. A group with a map that can't be read isn't judged. A map without an age in its name is in no group, so boss rooms aren't compared with each other.
- What loads each version, and what hides or removes an actor as the story goes on, isn't read. Being listed isn't proof that a check can be missed, and not being listed isn't proof that it can't. A check without an actor isn't judged, and the page counts those.
- The list is sorted with the checks whose rule, through its helpers, names no event and no medallion (`told.rs`) first, then those without a namesake in the version that lacks them, then those that another map has too, then by the maps that have the check and by name. A name in the rule needn't be what brings the version, and what the area needs isn't looked at. Another map having the check is safe only if that map can be reached at the same point, and that isn't looked at either. So those rows are sorted after the ones no other map has, but before the ones with a namesake: Zora's Domain's five pots, which the child's map has too, come after the 21 Kakariko checks and above the six people.
- A namesake is an actor of the same name in the version without the check, where the check's own actor is the only one of its name on its map. A tracker row gives a gift one actor on one map, so a person who stands in both versions is listed with a namesake.
- A namesake is only told for a check of kind `gift`. A pot, crate, grass tuft, rock or chest never has one, because two of them can share a name without being the same one.
- The same spot: every row has a field `same`. It lists the checks that hold an actor of the same name within 0.5 of the check's own actor in the version without the check, or an empty name where no check holds that actor (an unnamed actor at the same spot, such as the second tuft of the adult Kakariko grass). The tracker rows name some of the same actors, so a row can list more than one check. The page says it under the row. The 20 adult Kakariko pots are 10 spots with two checks each. Old and new, in the village: 9-4, 10-3, 11-2, 12-1, 13-8, 14-7, 15-5, 16-6, and in the backyard: 3-1, 4-2.
- With a seed that shows its items, the list says what it put there and can be kept to major items. `/api/settings` gives `major` by `chest_size::major`, the rule of "Chest size matches contents". A chest's area is the catalog's. The area of any other spot is the dungeon of its logic region, and none outside a dungeon, so a pot, crate or tuft of grass in its own dungeon holds no major key of it, whatever the spot's name. No pot of the shipped logic is named without its dungeon, so with today's data this changes no row. Another player's item in an `.apootrr` seed isn't told to be major. A race seed shows no items and no filter.
- Choosing a check in the search opens the first of its maps the game has, unless the map shown holds it. Where every rule of the check can be met at one age only, the maps of the other age come last (`age.rs`, through helpers and `can_use`). A rule that can't be read, an unknown helper, an event and `here` or `at` bar no age, and the order by name stays. Whether the check's area can be reached at that age isn't judged.
- A race seed's file shows no items. A mod built from one is compared like any other, so its placed items can be seen: this is a developer tool. "Seed of" looks beside the mod's `romfs`: `Seed.ootrr`, otherwise the first `.ootrr` file by name. `ootrr build` writes no seed file. An `.apootrr` seed shows each item under its own name, with the player's name on another player's item.
- A climbing surface is a shape whose filter holds the climb bit and nothing else but the body bit. Whether Link's body stops at it is not known. An invisible wall is an actor all of whose bodies that stop Link are air walls by the game's data. The Python viewer takes an actor with any such body, so the two differ, and the mark has not been compared with it. An actor that has no pack, or whose pack can't be understood, is judged by its name alone. A pack that can't be read, its own or the shared one, refuses the tile. A wall the collision files lack is not drawn.
- The web build: `site/README.md`.

## Command line

`ootrr-map <command>` prints places on the game's maps as one line of JSON: where Link or an enemy fits, where Link stands to use a chest, and which way he looks. Every place is computed from the game's files, walked by nobody. A command judges places. It doesn't find items that are out of bounds, and doesn't say whether the randomizer's logic, or Link, can reach a place.

The game is `--game <folder or package>`, or the folder `OOTRR_ROMFS` names. `ootrr-map help <command>` lists a command's options. No command starts a server, and none writes a file.

| Command | Answer |
|---|---|
| `maps [text]` | The maps, or those whose name or area holds the text |
| `find <text>` | Checks and actors of every map by name, kind or hash |
| `actors <map> [target]` | The actors the files place on a map: hash, place, facing, checks |
| `near <target> [--map <map>]` | Where Link stands to use one thing, and where he looks |
| `place <map>` | Random places on the ground where Link, or the enemy named with `--for`, fits |
| `wall <map>` | Random places on a wall for a Skulltula, and where Link stands to see each |
| `tour <map> <target>` | A stop for Link at every actor the target names, in a short order |
| `spot <map> <x> <y> <z>` | Whether Link, or an enemy, fits at a place, and why not |
| `floor <map> <x> <y> <z>` | Every floor and ceiling within `--reach` (5) above and below a place |
| `judge <map> [target]` | The rules run on every actor's own place: how many fit, and why the others don't |
| `audit <map>` or `audit --all` | One row per check and actor: six facts about its place, whether it stands on a floor, and the other checks at its spot |
| `count <map>` | How many actors of each kind a map has |
| `datacount` | What each filter marks over every map |
| `help [command]` | The commands, or the options of one |

A target is an actor's hash, a check's name, an actor's name (`Obj_Tree*` for a start), a kind (`chests`, `trees`, `enemies`) or a part of a name, tried in that order. The first that finds something counts.

Every command also takes `--update` and `--mod` as the viewer does, `--open`, which leaves out whatever moves or is switched, and `--text`, which prints lines instead of JSON. `near`, when it finds no place, tries again without what moves and says in `why` when that fits. `--seed <text>` repeats an answer of `place` and `wall` on the same game files and program.

A command is recognised by the first word alone. When a file or folder of that name is in the current folder and the words also parse as the viewer's, the viewer opens instead.

### Exit codes

| Code | Meaning |
|---|---|
| 0 | Answered |
| 1 | Nothing fits or nothing is found. The reasons are in the JSON |
| 2 | Not understood, can't be read, or more than one thing it could be: `{command, error, choices}`. The error is also on stderr |
| 3 | `audit` only: answered, but a map was not read, or a row that stands has a fact that is `not_read` |

### JSON

Lengths are in the game's units, `yaw` is in degrees (0 looks along +z, 90 along +x), `rotate` is in radians, hashes are text.

| Command | Shape |
|---|---|
| `near`, `tour`, `spot`, `place`, `wall` | `{command, map, walked: false, passed, not_checked, body, places, notes}` |
| `place`, `wall` | also `seed`, `tries` and `rejected: {reason: count}` |
| `near`, `tour` | also `refused: [{target's fields, why}]` |
| `spot` | also `refused: [{at, why, blocker?}]` |
| `tour` | also `by` and `sums: {targets, stops, refused, length}` |
| a place | `{at, facing, yaw, slope, navmesh: true, false or null, patch, on?, moves?}` |
| a place of `near` and `tour` | also `from_target`, `sees_it` and `target: {hash, actor, checks, kinds, at, facing, yaw, rotate, file}`, and in a tour `stop` |
| a place of `wall` | `{at, facing, yaw, rotate, above_floor, on, link: place}`, where `facing` is the wall's normal |
| `floor` | `{command, map, at, reach, floors: [{y, above, side, slope, is, of}], why?, notes}` |
| `judge` | `{command, map, body, sums: {actors, fit, reasons}, refused: [{target's fields, why, blocker?, wall}], notes}` |
| `find` | `{command, text, checks: [{check, kinds, hashes, maps}], of}`. Without a check of that name also `maps`, `actors` and `notes` |
| `actors` | `{command, map, by, of, actors}` |
| `maps` | `{command, maps: [{name, area, age, tiles, variant}], notes}` |
| `count` | `{command, map, game, kinds, mods, filters, logic, notes}` |
| `datacount` | `{command, maps, filters, notes}` |

- `blocker` is `{hash, actor, distance}`: the actor that stands there, or the owner of the wall, ceiling or moving ground, `hash` null for the map's own terrain. `near` and `tour` name it in `why`. `place` and `wall` count reasons and name nobody.
- `distance` is sideways from the place's middle for an actor or a wall, upward for "no head room", and the height between the place asked for and the ground for ground that moves.

### What a place has passed

1. Ground that stops Link, within reach of the point. It isn't a void, an invisible wall or ground that moves or is switched (`--moving` allows the last).
2. Slope at most 30 degrees (`--slope`).
3. Head room and no wall or ceiling within the radius. A kerb up to 0.35 counts as ground.
4. No edge, void or moving ground on eight points round the radius.
5. Not under the back of a floor that neither moves nor is invisible, not where more than half of 16 rays at chest height meet the back of such a wall, and not inside a body that moves, is invisible or isn't known to stop Link.
6. No pot, person, enemy or other `Obj_` without collision of its own standing there, by the placement's point and not its size.
7. `place`, `wall` and `spot`, and `near` and `tour` for what is used from any side, unless `--any-floor`: on the walk mesh, on a patch of it that holds a chest, pot, person, enemy, sign, gossip stone, liftable rock or door. On a map without one, within 40 of such a thing. That is the ground the map uses, and no proof that Link can reach it. `place` without `--near` also draws only from patches of 50 square units or more.

Chests, people, signs and switches are used from their front, 1.0 to 2.0 away, with nothing between. `--any-side` lifts that, and for everything else any side within 6.0 will do: a clear place on ground the map uses. A clear one off it (`navmesh: false`) is given only with `--any-floor`, and one with something between (`sees_it: false`) only with `--blind`. A place from the front may be off the walk mesh: a chest in the Bottom of the Well was opened from one.

Something is between when it is hit farther than 0.45 from the thing. What lies at the thing's own point counts from 0.7, and the thing itself never. Mido's chests stand in their house's own collision, 0.35 away, so a wall that near isn't seen.

An enemy's body is its box's radius, at least 0.3, and as high as its box's top or its box's height, at least 1. `--radius` takes 0.3 to 50, `--height` 1 to 50, and the other lengths up to 50 (`--within` 200).

A wall place is a point whose wall is within 15 degrees of upright and flat over the radius, 2 to 6 above the floor (`--low`, `--high`), with a place for Link 1.0 before it. No other floor is nearer below it, and Link's eye, 1.0 up, sees it from that place. `rotate` is `[acos(n.y), atan2(n.x, n.z), 0]` for the wall's normal `n`. It puts the placement's own +y on the normal, as the game's 32 wall Skulltulas on its maps are placed. That count was made by a script on an earlier version and not repeated. The turn about the normal, which way the head points, isn't settled.

### What isn't checked

- Nobody has walked to a place, and no enemy has been spawned on one.
- Water. A floor below a map's water passes every rule.
- What the game makes while it runs, and what moves away from where the files put it.
- Reach: whether a way leads to the place.
- A mod's collision. The actors are the mod's and the collision is the game's.
- The parts of a map's collision that aren't decoded. `notes` names each tile that has some.

A map or tile whose collision can't be read gives "the collision of this map can't be read", or "of this tile", as the reason in `near`, `tour`, `place`, `wall`, `spot`, `judge` and `floor`. `notes` has the cause. Of eight maps read by a test, `FireTemple`, `FlareDancerStage`, `GerudoThiefStage`, `LizalfosStage` and `VolvagiaStage` can't be read, and `DarkLinkStage`, `MorphaStage` and `WaterTemple` can. The other maps were not read for this. This holds for the viewer, its tiles and every command except `audit`, which reads some of the five by a guess (below).

## Audit

`audit <map>` or `audit --all` answers one row per check and per actor with no check, for a developer who wants to know which checks sit in a place that looks wrong. It takes `--seed-file <file>`, a `.ootrr` seed, and then each row says which item the seed places there (a race seed places none). It takes no `--open`. It is a list of facts to look at, and no verdict that a place is wrong: some of what it flags are real gates, such as a bombable wall, ice or truth glass.

- A row has `check`, `kind`, `map`, `hash`, `actor`, `at`, `from`, `rule`, `stands`, `stands_why`, the six facts, `patch`, `entrances_on_patch`, `same_spot`, `maps`, `exists` and `notes`, and `item` with a seed. A check no map file holds has a row with `map` null.
- The six facts are `floor`, `buried`, `outside`, `walled_in`, `on_mesh` and `nearest`. Each is `{answer, why, ...}`, and the answer is `yes`, `no` or `not_read`.
  - `floor`: a floor lies at or below the place and at most 0.5 above it (`LEVEL`).
  - `buried`: the place is inside a solid, moving, invisible or not-known body. A face less than 0.55 behind it (`OWN`) is a doubtful case, below.
  - `outside`: no triangle of the map's collision lies above or below the place.
  - `walled_in`: Link can't stand anywhere within 6 with a clear line to it (the radii tried are in `STANDS`, 1.0 to 6.0).
  - `on_mesh`: the walk mesh is within 1.5 of the place.
  - `nearest`: the nearest place Link can stand, with its distance, whether the line to it is clear, and what is between.
- `not_read` means the files don't say, not that the place is fine. A fact is `not_read` when the map's collision or walk mesh can't be read, and `buried` is `not_read` in two more cases:
  - A face less than 0.55 behind the place is the only thing that makes it buried. A chest set into its own house's wall looks the same as a check buried in one: the four chests of Mido's house in each `KokiriForest` map are `not_read` for this.
  - Another actor within 0.3 (`TWIN`) of the place is the only thing that makes it buried. A twin is a `DropKeepAwayArea*` actor, or for a chest another chest (`Obj_TBox*`), and a twin never counts against the place.
- `stands` is false for what has no floor spot of its own: a Skulltula, a beehive, a shop shelf, a cow, and a marker (`*Anchor`, `EventRequestActor`). `stands_why` says which. The facts are still given. The exit code and `unread_rows` look at rows that stand only, and `sums` counts the two groups apart: `rows_that_stand`, `rows_that_do_not_stand`, and `facts.stands` and `facts.does_not_stand`.
- `never_judged` lists what no fact reads: water (a floor under a map's water counts as a floor), what moves or is switched (it is named, never followed), maps with floors stacked above each other (only the floor under the place is read), walls the files lack, and reach by swimming, climbing, the hookshot or riding.
- A map with a terrain mesh and no tile grid, whose collision can't be read without a place to start from, is read by `audit` with the guess [0, 0, 0] for its origin, only where the guess holds up: at least 80% of its floor-standing checks and enemies have a floor within 0.3 below them. Under that, every fact of the map is `not_read` and `why` says so. The other gridless maps are read as for every other command. The guess is `audit`'s alone: the viewer, its tiles and the other commands still refuse these maps, and a test asserts that for `FireTemple` and that a map with a grid gives the same tile bytes.
- `same_spot` lists the other checks that hold the same place, each as `{with, how, map, hash, actor, distance}`. `how` is one of `two names of one actor` (a tracker row and a data row on one actor), `the same actor` (two checks of one actor), `within 0.15 on the same map` and `the same actor name within 0.5 in another version`. A check is never paired with itself in another version, and an entry with no check is left out.
- `OOTRR_AUDIT_OUT` (a file the full run writes its answer to) and `OOTRR_AUDIT_CMD` (the command that run takes, `audit --all` by default) are read by the ignored test `every_map_is_audited_and_the_numbers_are_printed` only. The program reads neither.

## How it was tested

- Tiles against the Python viewer it is ported from, without the climbing and invisible wall marks, at e7e4d23c: 2064 the same, 28 read by neither, 0 different. The collision and tile code hasn't changed since.
- The web build against the local one, byte for byte, at 5eda2c9e: 397 of 397 answers the same over 82 maps, `/api/boxes` and `/api/versions` included.
- The default output against nightly 4c7defbe, at e7e4d23c: the seed file and 296 of 296 files the same, one default seed. Nothing outside `map`, its doc and `site/test` has changed since.
- In a browser: the local page, and the hosted page with no game open. The enemy boxes, the height slider and the filter "Vanilla enemies" on the local page, on the child's Hyrule Field, without a mod. At 5eda2c9e: the list of checks in one version, and a click on one of them that opened its map and card, with no error and no request to `/api/live` under `--no-live`.
- Three reader tests fail on the reader before, given the new field's name and the middle number of its old vector so that it compiles. The page's rules for the marker, the cut, its link and the number of enemies without a box were run in node with made-up answers, not in a browser: 16 of 16 right, 8 of them wrong on 06bbdd12's page. A further 17 checks, on when the page asks and redraws, with `start.js` run as well: 17 of 17 right, 10 of them wrong on the page before them.
- The first map the page opens holds an actor of the check, for every check that has one on any of its maps, against the game's files. The Kokiri Sword's chest is in both of Kokiri Forest's placement files.
- The checks in one version, against the game's files: 32 of 2285 listed in two groups, adult Kakariko (26) and adult Zora's Domain (6), and 621 have no actor on any map. The placement files were read by another program for the six people: each stands in both versions of their map under another hash. A test on the real files asserts the ten pot pairs, the unnamed twin of the grass, that only the six people have a namesake and that the 21 Kakariko checks come first. The page's list was run in node with made-up answers, 26 of 26 right. 33 rules of the first code were taken out one at a time, and a test run failed each time. The five rules added after the review (namesake for gifts only, the same spot, the order, a string in a list, a pot's dungeon) were each taken out, and a test failed each time.
- The tests of the age order and the `live` field each fail with their own part of the code taken out.
- The command line: unit tests with made-up collision, and tests that run each command on the game's files except `find`, `actors`, `maps`, `count` and `datacount`. The rules were taken out in 164 parts, one at a time, and a test failed each time. On an earlier version, a script ran `judge` at 1985 chests, people and enemies of 72 maps: 961 fit. It ran `near` at 241 chests: 227 had a place. Six chests and doors where Link was measured in the game: four agreed in side and facing, one was refused (a door in Ice Cavern, red ice 0.9 away) and one was on a map whose collision can't be read. Those runs were not repeated since.
- The full tests were not run, by the user's decision: the branch doesn't change the game.

## Not tested

- With a running game, by a live driver at e7e4d23c (`playtest` plan: map viewer live check): Link's place and facing follow him as a child outdoors, `moving` turns true at the second change, warps alone don't turn it, and a closed game is noticed. A chest opened without a seed was not told as collected 15 seconds later: not explained. Not settled: the place in a dungeon and as adult (the walks were blocked), a map change (the game closed), a seed, a race seed, a save. Seen once by the code's author: the map, the age, the process id and the save's name, in three dungeons as adult. The height cut for his floor is his height plus 4 and has not been checked against a floor.
- The hosted page has not been used with a picked folder, and Connect has not been pressed in any browser.
- No `.nup` or `.nx` package has been opened.
- The command line: no place has been walked to, no enemy spawned on one, and no command has been run with `--mod` or `--update`. `count` and `datacount` have not been compared with the Python viewer.
- `audit`: a check set into a wall by 0.3 or 1.0 was found in 21 of 33 and 16 of 17 tries on six maps, by the author's own wall rule, and one below the floor by 3.0 was missed 19 times in 179 for a cause not found. The origin guess of `FlareDancerStage`, `GerudoThiefStage` and `LizalfosStage` rests on one to three samples each, and `FireTemple` (74%) stays unread. The facts of the five gridless maps were not compared with the Python viewer.

## How to test it in the game

Start Longshot on a known map, start `ootrr-map <game romfs>`, and compare the Running game section with the place Link stands, at three spots on two maps, as child and adult. Collect one check and see it marked. Save and see the save's name change.

## Commit message

```
Added a map viewer for developers, ootrr-map, as its own program and as a web page

A developer opens the game's maps in a browser and sees collision, actors, the checks, what each check needs, which checks only one version of a map has and, with Longshot running, where Link is and what has been collected. It isn't in the players' packages.

## Change

- New workspace member `map`, with no outside crate. It reads the game, mods, saves and the running game's memory, and writes none of them.
- Its command line answers `near`, `place`, `wall`, `tour`, `spot`, `floor` and others in JSON: places for Link or an enemy, computed from the game's files, walked by nobody. It judges places and doesn't say whether one can be reached. Nothing outside `map` changed for it.
- `randomizer/game/src/byml.rs`: `Byml::view`, which passes over node 0x20. `parse` refuses it as before. Only `map` calls `view`, so no build's output can change by it.
- `randomizer/mem`: `Reader::place` reads Link's map, age, position and facing. `Reader::poll` and `gdm::snap` read as before. In `gdm.rs` the tables and the lowest address are visible to the crate, with no other change. Callers checked: `place::read` is called by `Reader::place` only, which only `map` calls. The position and facing were seen to change in a running game, as a child outdoors. The facing is the heading in degrees minus 180, as `save/pos.rs` writes it into a save.
- `web/src/lib.rs`: seven modules are public, and `Side` is added to the public `game_source` names. No other change.
- `site`: `host.js` and `worker.js` take the program to run, with `ootrr` as before when none is named. `make.mjs` adds `/map/` only when `ootrr-map.wasm` is there.

## Checked

The viewer:

- `cargo test -p ootrr-map -p ootrr-mem` at e7e4d23c: 119 passed, 0 failed, 2 ignored, with the game files set. The full tests were not run, by the user's decision: the branch doesn't change the game.
- Default output against nightly 4c7defbe, at e7e4d23c: the seed file and 296 of 296 files the same, one default seed.
- Web against local, at 5eda2c9e: 397 of 397 answers the same over 82 maps.
- Tiles against the Python viewer it is ported from, at e7e4d23c: 2064 the same, 28 read by neither, 0 different.
- The page's rules for the marker, the height cut, when it asks and redraws, and the list of checks in one version of a map (26 checks) were run in node with made-up answers.
- Scripted in a running game, as a child outdoors: Link's place and facing. A chest opened there without a seed was not told as collected, not explained. Not played.
- The game's packages are read through `Archive`, and an actor whose pack is missing is judged by its name.

The command line, with `audit`:

- `cargo test -p ootrr-map -p ootrr-mem`: 260 passed, 0 failed, 7 ignored, with the game files set. The full tests were not run, by the user's decision: the branch doesn't change the game.
- The command line's rules were taken out in 164 parts, one at a time, and a test failed each time. No place was walked to in the game.
- The origin guess for gridless maps was taken out of its limit (the guess given to every command), and the test on `FireTemple` failed.
- `audit --all`, in a debug build, took 129 s and exited 3. 1949 rows: 1712 stand, 237 don't. 80 maps: 78 read, 2 not (`FireTemple`, `VolvagiaStage`). 2285 checks, 621 with no actor, none in no map. Of the rows that stand: `floor` yes 1656, no 3, not_read 53; `buried` yes 27, no 1596, not_read 89; `walled_in` yes 39, no 1620, not_read 53; `outside` no 1659, not_read 53. Pairs, distinct checks: 255 two names of one actor, 198 within 0.15, 33 the same actor, 30 the same name in another version. Most of the 27 `buried` and 39 `walled_in` rows that stand look like real gates, and were not checked one by one.
- Not played, and the server was not started.

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```
