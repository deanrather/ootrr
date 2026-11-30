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
- `Player_Rot_For_Map` is one number. `randomizer/game/src/save/pos.rs` writes it into a save as the heading in degrees minus 180, beside `PlayerStatus.SavePosRadY` in radians. That the running game uses the same convention isn't checked, so the page shows the number and draws no arrow.
- It only reads. It writes no game file, mod, save or memory.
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

A map or tile whose collision can't be read gives "the collision of this map can't be read", or "of this tile", as the reason in `near`, `tour`, `place`, `wall`, `spot`, `judge` and `floor`. `notes` has the cause. Of eight maps read by a test, `FireTemple`, `FlareDancerStage`, `GerudoThiefStage`, `LizalfosStage` and `VolvagiaStage` can't be read, and `DarkLinkStage`, `MorphaStage` and `WaterTemple` can. The other maps were not read for this.

## How it was tested

- Tiles against the Python viewer it is ported from, without the climbing and invisible wall marks, at a5ab7fb1: 2064 the same, 28 read by neither, 0 different. Not repeated since. `map/src/shape.rs` and `actors.rs` have changed.
- The web build against the local one, byte for byte, at 30eb456c: 395 of 395 answers the same. Not repeated since. `/api/boxes` isn't in it.
- The default output against nightly 4c7defbe, at 1b7eb9bc: 293 of 293 files the same. Not repeated since.
- In a browser: the local page, and the hosted page with no game open. The enemy boxes, the height slider and the filter "Vanilla enemies" on the local page, on the child's Hyrule Field, without a mod.
- Three reader tests fail on the reader before, given the new field's name and the middle number of its old vector so that it compiles. The page's rules for the marker, the cut, its link and the number of enemies without a box were run in node with made-up answers, not in a browser: 16 of 16 right, 8 of them wrong on 06bbdd12's page. A further 17 checks, on when the page asks and redraws, with `start.js` run as well: 17 of 17 right, 10 of them wrong on the page before them.
- The first map the page opens holds an actor of the check, for every check that has one on any of its maps, against the game's files. The Kokiri Sword's chest is in both of Kokiri Forest's placement files.
- The tests of the age order and the `live` field each fail with their own part of the code taken out.
- The command line: unit tests with made-up collision, and tests that run each command on the game's files except `find`, `actors`, `maps`, `count` and `datacount`. The rules were taken out in 164 parts, one at a time, and a test failed each time. On an earlier version, a script ran `judge` at 1985 chests, people and enemies of 72 maps: 961 fit. It ran `near` at 241 chests: 227 had a place. Six chests and doors where Link was measured in the game: four agreed in side and facing, one was refused (a door in Ice Cavern, red ice 0.9 away) and one was on a map whose collision can't be read. Those runs were not repeated since.
- The full tests were not run, by the user's decision: the branch doesn't change the game.

## Not tested

- With a running game, seen once by the code's author and not by a tester: the map, the age, the process id and the save's name, in three dungeons as adult. Not seen: Link's place changing, the facing as it is read now and whether it is the heading in degrees minus 180, the seed, a check being collected. The height cut for his floor is his height plus 4 and has not been checked against a floor.
- The hosted page has not been used with a picked folder, and Connect has not been pressed in any browser.
- No `.nup` or `.nx` package has been opened.
- The command line: no place has been walked to, no enemy spawned on one, and no command has been run with `--mod` or `--update`. `count` and `datacount` have not been compared with the Python viewer.

## How to test it in the game

Start Longshot on a known map, start `ootrr-map <game romfs>`, and compare the Running game section with the place Link stands, at three spots on two maps, as child and adult. Collect one check and see it marked. Save and see the save's name change.

## Commit message

```
Added a map viewer for developers, ootrr-map, as its own program and as a web page

A developer opens the game's maps in a browser and sees collision, actors, the checks, what each check needs and, with Longshot running, where Link is and what has been collected. It isn't in the players' packages.

## Change

- New workspace member `map`, with no outside crate. It reads the game, mods, saves and the running game's memory, and writes none of them.
- Its command line answers `near`, `place`, `wall`, `tour`, `spot`, `floor` and others in JSON: places for Link or an enemy, computed from the game's files, walked by nobody. It judges places and doesn't say whether one can be reached. Nothing outside `map` changed for it.
- `randomizer/game/src/byml.rs`: `Byml::view`, which passes over node 0x20. `parse` refuses it as before. Only `map` calls `view`, so no build's output can change by it.
- `randomizer/mem`: `Reader::place` reads Link's map, age, position and facing. `Reader::poll` and `gdm::snap` read as before. In `gdm.rs` the tables and the lowest address are visible to the crate, with no other change. Callers checked: `place::read` is called by `Reader::place` only, which only `map` calls. The position and facing have not been seen to change in a running game. A facing in degrees, the heading minus 180, is what `save/pos.rs` writes into a save, and isn't checked against the game.
- `web/src/lib.rs`: seven modules are public, and `Side` is added to the public `game_source` names. No other change.
- `site`: `host.js` and `worker.js` take the program to run, with `ootrr` as before when none is named. `make.mjs` adds `/map/` only when `ootrr-map.wasm` is there.

## Checked

- `cargo test -p ootrr-map -p ootrr-mem`: 201 passed, 0 failed, 1 ignored, with the game files set. The full tests were not run, by the user's decision: the branch doesn't change the game.
- Default output against nightly: <RERUN, WITH COMMIT>
- Web against local: <RERUN, WITH COMMIT>
- Tiles against the Python viewer it is ported from: <RERUN, WITH COMMIT>
- The page's rules for the marker, the height cut, and when it asks and redraws were run in node with made-up answers.
- The command line's rules were taken out in 164 parts, one at a time, and a test failed each time. No place was walked to in the game.
- Not played. With a running game only its author has seen the map, the age, the process id and the save's name, in three dungeons.
- The game's packages are read through `Archive`, and an actor whose pack is missing is judged by its name.

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
```
