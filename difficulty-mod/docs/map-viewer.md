# Map viewer (`ootrr-map`)

## What was requested

A map of the game for OOTRR developers, in a browser: collision, actors, the randomizer's checks, what each needs, and with Longshot running, where Link is and what has been collected. Written in Rust, read from the repository it is built in, with no outside crate and nothing added to the players' download. It can also be hosted on the web.

## How it works

- `map/` is its own workspace member with its own program. The packages copy only `ootrr`.
- `ootrr-map [<game folder or package>] [--update <folder or package>] [--mod <folder>]... [--port <number>] [--no-browser] [--no-live]` serves 127.0.0.1 only. `--no-live` never looks for a running game.
- Collision is read from the game's body files: `bin`, `tag`, `shape`, `body`, `tile`. Placements: `maps`, `actors`. Names, logic text and mod comparison: `names`, `need`, `words`, `diff`, `mods`. Search and the mismatch page: `search`. Settings, seeds and reach: `seeds`. Running game: `live`, on `randomizer/mem`.
- While it runs, any web page open on the computer can ask `/api/live`, `/api/live/seed` and `/api/live/save`: Link's place, the save's items, and the seed's settings and placed items (none of a race seed, and not an `.apootrr` file's other contents). No other answer is open to another site. An `.apootrr` file's contents are stored, not compressed, so the 16 MB limit on the file is also the limit on what is read from it.
- The running game's seed is a guess: the newest seed file under the `mods` folders near the game, without folders whose name starts with an underscore. With two games running it follows the first it can read. The answer gives its process id.
- Saves and mods are looked for beside the game and up to three folders above it, saves then in Longshot's own save folder, so a game without a save of its own shows that one.
- Boxes round enemies, off by default: `/api/boxes` reads `ModelAabbMin` and `ModelAabbMax` of each `Enemy_` row from `RSDB/ActorInfo` of the game at run time, and from a compared mod's own copy of that file. The box is turned by the placement's `Rotate` and not scaled. An enemy without a size in the table has no box, and the page says how many.
- The filter "Vanilla enemies" is every `Enemy_` actor of the game that the compared mod leaves alone, without Gold Skulltulas, which have their own.
- Link's place is trusted only after it has changed twice, the second time at most 3 seconds after the first, on the same map of the same game. Until then `/api/live` says `moving: false` and the page doesn't mark Link or cut the height at his floor, and says so. `Player_Pos_For_Map` has been seen not to change in three dungeons. Two writes at a map's load would be taken for walking.
- `Player_Rot_For_Map` is one number. Its unit isn't known, so the page shows it and draws no arrow.
- It only reads. It writes no game file, mod, save or memory.
- A race seed never shows its items. An `.apootrr` seed shows each item under its own name, with the player's name on another player's item.
- A climbing surface is a shape whose filter holds the climb bit and nothing else but the body bit. Whether Link's body stops at it is not known. An invisible wall is an actor all of whose bodies that stop Link are air walls by the game's data. The Python viewer takes an actor with any such body, so the two differ, and the mark has not been compared with it. An actor that has no pack, or whose pack can't be understood, is judged by its name alone. A pack that can't be read, its own or the shared one, refuses the tile. A wall the collision files lack is not drawn.
- The web build: `site/README.md`.

## How it was tested

- Every map and tile against the Python viewer it is ported from, without the climbing and invisible wall marks, and the web build against the local one, byte for byte.
- In a browser: the local page, and the hosted page with no game open. The enemy boxes, the height slider and the filter "Vanilla enemies" on the local page, on the child's Hyrule Field, without a mod.
- `cargo test -p ootrr-map -p ootrr-mem`: 89 passed, 0 failed, 1 ignored. The whole suite has not been run since the boxes and the filter were added.
- Three reader tests fail on the reader before, given the new field's name and the middle number of its old vector so that it compiles. The page's rule for the marker and the cut was run in node with made-up answers, not in a browser.

## Not tested

- With a running game, seen once by the code's author and not by a tester: the map, the age, the process id and the save's name, in three dungeons as adult. Not seen: Link's place changing, the facing as it is read now, the seed, a check being collected. The height cut for his floor is his height plus 4 and has not been checked against a floor.
- The hosted page has not been used with a picked folder, and Connect has not been pressed in any browser.
- No `.nup` or `.nx` package has been opened.

## How to test it in the game

Start Longshot on a known map, start `ootrr-map <game romfs>`, and compare the Running game section with the place Link stands, at three spots on two maps, as child and adult. Collect one check and see it marked. Save and see the save's name change.

## Commit message

```
Added a map viewer for developers, ootrr-map, as its own program and as a web page

A developer opens the game's maps in a browser and sees collision, actors, the checks, what each check needs and, with Longshot running, where Link is and what has been collected. It isn't in the players' packages.

## Change

- New workspace member `map`, with no outside crate. It reads the game, mods, saves and the running game's memory, and writes none of them.
- `randomizer/game/src/byml.rs`: `Byml::view`, which passes over node 0x20. `parse` refuses it as before.
- `randomizer/mem`: reads Link's map, age, position and facing. The position and facing have not been seen to change in a running game.
- `web/src/lib.rs`: seven modules are public, with no other change.
- `site`: `host.js` and `worker.js` take the program to run, with `ootrr` as before when none is named. `make.mjs` adds `/map/` only when `ootrr-map.wasm` is there.

## Checked

Not complete. Web against local and tiles against the Python viewer: the sections above. Not played. The default output's comparison with nightly and the full test counts go here before this is used.
```
