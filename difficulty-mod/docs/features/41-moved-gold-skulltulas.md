# 41. Moved Gold Skulltulas (setting 156)

State: **built, never seen in the game; the position list is empty on purpose.** The tooling and the code skeleton are done and tested against the game files. The positions come later, from a guided tour the user walks by hand.

## What was requested

Every Gold Skulltula in the game moves to a new, hand-chosen spot. The original spots get a plain wall Skulltula (Skullwalltula) as a decoy. At some spots the user may also add a boulder or another obstacle that blocks the original. The user picks positions that do not break the randomizer's logic: no new spot may need more items than the original's logic requires. The logic tables themselves stay unchanged.

## How it works

- **Setting:** `moved_gold_skulltulas`, number 156 (next free after 155; checked against every `wt\*` branch), a toggle, default off, on the Difficulty page under "Gold Skulltulas". With it off nothing changes and the settings string is unchanged. With it on and an empty list, nothing is staged either.
- **Data:** `data/gs_positions.json`, compiled into the build. One entry per Gold Skulltula placement: its actor hash, the map file, the new position, an optional facing in degrees (0 toward +z, 90 toward +x, the way the game reports Link) and a list of obstacles. `skipped` records the ones the user chose to leave. Gold Skulltulas without an entry stay where they are.
- **Code:** `difficulty/gs_move.rs`, one late-stage step (after every other difficulty step, so the decoys are never swapped, resized or doubled by the enemy features). For each entry it finds the `Enemy_Skulltula_Gold` with that hash in the map file and rewrites only `Translate` and `Rotate`. The actor keeps its hash, its `Dynamic` block (so a shuffled item drop moves with it) and its groups, so the saved token flag, the drop and the room logic are untouched. At the old position it adds an `Enemy_Skullwalltula` with the old rotation and a fresh, unused hash. Obstacles are added the same way (hash, position, yaw). An obstacle actor the game does not have is an error at build time.
- **Facing:** with a facing the Skulltula is turned to face back at Link: `euler(pi/2, facing + pi)`, the same wall-mount convention the Zora ambush feature uses for wall Skulltulas. An entry may carry an explicit `rotate` instead.
- **Obstacle kinds** (`gs_move::OBSTACLES`, a literal `Obj_...` or `Land_...` actor name also works):

| Kind | Actor | What it is |
|---|---|---|
| `boulder` | `Obj_BrokenRock_A_01` | the brown wall-crack boulder (bombs, hammer); 67 placed in the game |
| `boulder_small` | `Obj_BrokenRock_A_02` | the smaller one |
| `rock` | `Obj_LiftRock_A_01` | the small liftable rock |
| `silver` | `Obj_LiftRock_B_01` | the white, heavier liftable rock (Goron City, Zora's Fountain, Colossus, Gerudo Valley) |

Which kind needs which item is read from the actor packs, not yet seen in the game.

## The logic rule (for the person choosing positions)

The randomizer's logic is not touched. It names every Gold Skulltula as a location with a rule (`data/logic/World/**`, for example `can_plant_bugs and can_child_attack` or `can_use(Longshot) and (at_night or gold_skulls_ignore_daytime)`). The moved Gold Skulltula is still that location, so:

**A new spot may need nothing the original's rule does not already ask for** (same age, same night or day need, same items or fewer, and not behind anything the rule does not name). Nothing checks this automatically: the converter prints the original's rule next to every move so it can be read at the time.

Also keep in mind:

- Skulltulas in dungeons have a room (`DefaultDungeonRoomIndex`); keep the new spot inside the same room.
- Some are tied to a gimmick: a swaying tree, a crate, planted soil, a hidden hole. Moving them away from the gimmick probably breaks the way they appear. `skip` is the usual answer.
- Child and adult map files share 14 of them. The converter writes the same new position for both files (and says so); look at the other age too.
- A Gold Skulltula is moved inside its own map only.

## Tooling (all outside the repo except the CLI commands)

| What | Where |
|---|---|
| `ootrr gs-list <game romfs> <out.json>` | every Gold Skulltula actor in the map files with its position, rotation, `Dynamic` block, groups and randomizer name (114 actors, 100 distinct hashes) |
| `ootrr actor-find <game romfs> <name part>` | every placed actor whose name contains the text, with position and rotation (how the obstacle kinds were found) |
| `<playtest folder>\gs-tour\build_inventory.py` | builds the inventory (`gs-list.json`, `docs\gs-inventory.md`) and the tour (`steps.json`) from `gs-list` output and `data/logic` |
| `<playtest folder>\gs-tour\notes_to_positions.py` | turns a session's notes into `data/gs_positions.json` |

The inventory (100 Gold Skulltulas): `docs\gs-inventory.md` and `gs-list.json`. Each record has the map, hash, position, rotation, age, night flag, appearance gimmick, dungeon room, the randomizer location name and the rule as the logic states it.

## The tour workflow

1. Start the panel with the tour: copy `<playtest folder>\gs-tour\steps.json` over the panel's `steps.json` when you start the session (the tour is not installed over the live file). The panel needs the `facing` field in its notes (added to `server.py`: `"facing": st.get("facing")`); restart the panel after that.
2. One step per Gold Skulltula, ordered child maps first, then adult, by area (the Kokiri Forest first, the dungeons after the overworld of each age). The step names the Gold Skulltula, says what the logic needs, and has a goto that warps Link about 3 units in front of the original spot.
3. Stand at the new spot, facing the surface the Skulltula should sit on, and add a panel note:
   - `gs here`: the new position is Link's position plus 0.8 ahead and 1.0 up. Options: `ahead N`, `up N`, `facing DEG`, `feet` (exactly at Link).
   - `boulder here` (or `rock here`, `silver here`, `boulder_small here`, `obstacle <kind> here`): an obstacle 1.5 ahead of Link on the ground (`ahead N` changes it). Stand facing the old spot.
   - `skip`: leave this Gold Skulltula where it is.
4. The last `gs here` or `skip` of a step wins; obstacles add up. Notes from another map than the Gold Skulltula's are rejected.

## Running the converter

```
python notes_to_positions.py <session>\notes\notes.jsonl             dry run: the report only
python notes_to_positions.py <session>\notes\notes.jsonl --write     writes data\gs_positions.json
```

The default output is `data/gs_positions.json` in the `gsrelocate` worktree (`--out` changes it). Entries already in the file are kept unless the new notes cover the same Gold Skulltula (`--fresh` starts empty). Several note files can be given; later ones win. The dry-run report lists, per step, what happened (moved with the distance, skipped, untouched, rejected), the original's logic rule next to each move, and warnings: moves of more than 60 units, dungeon rooms, gimmick-tied Gold Skulltulas, the other age's map, a missing facing, notes from the wrong map.

## From the Skulltula Manager (24 Nov)

The Mod UI's Skulltula Manager card saves its marks in `<session>/notes/panel_gs.json`. `python -I <playtest>/tools/import_placements.py <session>/notes` turns them into `<session>/import/gs-relocate/data/gs_positions.json` (the same shape as above, via the card's own export, one entry per map file that holds the Gold Skulltula), with a report: marks with a bad position, an unknown surface or a map the game lacks are rejected; Gold Skulltulas missing from the inventory or from the marked map are left out; moves of more than 60 units, dungeon rooms (keep the new spot in the same room), and a plain wall Skulltula left in a peaceful place are warned. The card's own `gs_positions.json` export in the notes is only compared (the import reads the marks, so a stale export does not matter). Copy the file over `data/gs_positions.json` and run the tests. Today's file holds the two marks the user placed on 23 Nov: Dodongo's Cavern `Dodongos Cavern GS Alcove Above Stairs` (ground, room 20) and `KF GS Know It All House` (ground).

## How it was tested

- Unit tests (`difficulty::gs_move`, 10): the shipped list parses; bad lists are refused; an entry moves the actor and adds the decoy at the old position and rotation, with the same drop; the facing and an explicit rotation; obstacles with their own hashes; an actor that is not a Gold Skulltula is not touched; no entries stage nothing, default options stage nothing; the converter's output format parses.
- Game-file tests (`OOTRR_ROMFS`): every shipped entry: the map is staged once and parses after writing, only the wall Skulltulas and obstacles are added, the Gold Skulltula is still there exactly once with the same hash (so the same token and save flag) at its new spot with its drop and flags unchanged, nothing golden is left at the old spot and one wall Skulltula waits there, and the hash is one the randomizer counts as a Gold Skulltula location (the token still counts); 100 distinct Gold Skulltula hashes in the maps; a real Gold Skulltula in Kokiri Forest moves by two units and leaves exactly one decoy and one boulder; a missing obstacle actor is refused.
- `cargo test -p ootrr-core difficulty` and `settings` pass.
- **Not tested in the game** (no game copy was free: two `--user` copies were running for other branches). Unverified: the facing convention (that the Skulltula really turns to face Link), where the Skulltula sits for the default `ahead`/`up`, what each obstacle kind needs, and that a moved Gold Skulltula can be collected and counts. The plan for the first free slot is in the "How to test in the game" section.

## How to test in the game

1. Put two or three entries in `data/gs_positions.json` by running the converter on a small notes file, or by hand: a Kokiri Forest one (`KF GS Know It All House`, at night), a field one, and a dungeon one (Deku Tree, same room). Build with the setting on and everything else off.
2. Load each map. Look: the Gold Skulltula at the new spot, facing you, a plain Skulltula at the old one (and the obstacle). Kill the moved Gold Skulltula, collect the token: the Skulltula count goes up by one. Reload: it stays collected (the same hash, so the same save flag).
3. Check the boulder: it blocks the decoy, and what breaks it matches the kind.
4. Walk away and back: nothing duplicates, no black screen on loading the map (load-test every map a feature touches).

## Open

- Pick all 100 positions (the tour).
- A cross-map move would need the actor to leave one map file and join another, with its groups; not built.
- Hints and the tracker still describe the old spots.

## Review fix: no day-and-night decoy where the Gold Skulltula is night-only or the place is peaceful (24 Nov)

The reviewer found that the plain wall Skulltula left at a moved Gold Skulltula's old spot had no appearance condition. `KF GS Know It All House` only comes out at night and stands on the village side of Mido, so its decoy would have stood in the Kokiri village day and night.

What the game files say (verified):
- A night-only Gold Skulltula carries `Enemy_Skulltula_Gold_Nocturnal: true` in its `Dynamic` (30 in the game) and sits in an AI group with the logic module `Gimmick_Nighttime_Skulltula_Gold_Appear`, whose graph feeds `HoldWmGetTimeDiv` (day) into the Gold Skulltula's `Logic_Delete` through `ActorLogicEnemySkulltulaGold`, a node made for the Gold Skulltula.
- `Enemy_Skullwalltula`'s pack has no nocturnal parameter (nothing in it names `Nocturnal`), so the decoy cannot carry the condition itself. Giving it one needs a new logic module of its own (`ActorLogicSimpleActor` with `HoldWmGetTimeDiv.Day` into `Logic_Delete`, the shape the game uses for `Enemy_Guay_NightOnly`); that is not built.

Change: `gs_move::decoy_here` leaves no decoy when the original is night-only (the `Dynamic` flag) or when its map is one More enemies leaves alone (`horde::wanted` false: the peaceful places, Kakariko, the child Market and the like). Day-and-night Gold Skulltulas outside peaceful places still leave one. Of the two shipped moves, the Kokiri one (night-only, peaceful) now leaves nothing at its old spot; the Dodongo's Cavern one (all day, `Gimmick_AllDay_Skulltula`) keeps its decoy. The importer reports "no wall Skulltula is left at its old spot (a peaceful place)" instead of a warning.

After the fix `cargo test -p ootrr-core gs_move`: 12 passed. The first run of `cargo test -p ootrr-core gs_move` failed one game-file test, `a_real_gold_skulltula_moves_in_the_game_map`: it moved a Kokiri Forest Gold Skulltula and expected a decoy (559 actors where 560 were expected). It now checks both sides: the Kokiri one gets only its boulder (no decoy), and a Dodongo's Cavern one gets the boulder and the decoy.

Tests: `no_decoy_for_a_night_only_skulltula_or_in_a_peaceful_place` (unit: a nocturnal Gold Skulltula, a Kokiri and a Kakariko file give no decoy, Dodongo's Cavern gives one); `every_shipped_move_keeps_its_skulltula_its_token_and_its_map` (game files) now expects a decoy only where `decoy_here` says, and none for the Kokiri move.

Plan lines added (`playtest\import1\PLAN.md`): the Kokiri old spot has no wall Skulltula by day or by night; the Dodongo's Cavern Gold Skulltula, moved about 10 m to the ground, keeps `DefaultDungeonRoomIndex` 20 (the game-file test checks its `Dynamic` is unchanged), and in the game it is created when Link stands in that room (listed with life, not only held), seen from its new spot.
