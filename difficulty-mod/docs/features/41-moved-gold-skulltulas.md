# 41. Alternative Skulltula locations (setting 607, id `moved_gold_skulltulas`)

State (26 Nov): **built; scripted game readings only, no person has played it** (see "What the game showed"). The position list holds 2 of the 100 Gold Skulltulas (the two the user marked on 23 Nov: `Dodongos Cavern GS Alcove Above Stairs` and `KF GS Know It All House`). The Cavern one sits inside a bombable rock the mod places (seen by script: solid, breaks to a bomb). Both put a wall-mounted actor on the ground with only a turn about the vertical axis: how it looks and whether a sword hits it are rows for a person. The other 98 positions come later.

## What was requested

The user's own words (25 Nov): "if the 'alternative skultulla locations' setting is enabled: all original skultullas are replaced by wall skultullas; new skultullas are positioned in places that meet exactly the same rando logic; therefore: if an old skultulla was locked behind a bombable block, the new skultulla must also be locked behind a bombable block, so therefore we must be able to place bombable blocks". The paragraph below is the earlier paraphrase; where the two differ, the user's words win, and the checklist near the end answers each of them against the branch.

Every Gold Skulltula in the game moves to a new, hand-chosen spot. The original spots get a plain wall Skulltula (Skullwalltula) as a decoy. At some spots the user may also add a boulder or another obstacle that blocks the original. The user picks positions that do not break the randomizer's logic: no new spot may need more items than the original's logic requires. The logic tables themselves stay unchanged.

## How it works

- **Setting:** `moved_gold_skulltulas`, number 607 (fork-only numbers start at 600; 600 to 606 are taken by other fork branches; it was 156 until 26 Nov), a toggle, default off, on the Difficulty page under "Environment". With it off nothing changes and the settings string is unchanged. With it on, only the Gold Skulltulas in the list move (2 today); with an empty list nothing is staged.
- **Data:** `data/gs_positions.json`, compiled into the build. One entry per Gold Skulltula placement: its actor hash, the map file, the new position, an optional facing in degrees (0 toward +z, 90 toward +x, the way the game reports Link) and a list of obstacles. `skipped` records the ones the user chose to leave. Gold Skulltulas without an entry stay where they are.
- **Code:** `difficulty/gs_move.rs`, one late-stage step (after every other difficulty step, so the decoys are never swapped, resized or doubled by the enemy features). For each entry it finds the `Enemy_Skulltula_Gold` with that hash in the map file and rewrites only `Translate` and `Rotate`. The actor keeps its hash, its `Dynamic` block (so a shuffled item drop moves with it) and its groups, so the saved token flag, the drop and the room logic are untouched. At the old position it adds an `Enemy_Skullwalltula` with the old rotation and a fresh, unused hash. Obstacles are added the same way (hash, position, yaw). An obstacle actor the game does not have is an error at build time.
- **Facing:** with a facing the Skulltula is turned to face back at Link: `euler(pi/2, facing + pi)`, the same wall-mount convention the Zora ambush feature uses for wall Skulltulas. An entry may carry an explicit `rotate` instead.
- **Obstacle kinds** (`gs_move::OBSTACLES`, a literal `Obj_...` or `Land_...` actor name also works):

| Kind | Actor | What it is |
|---|---|---|
| `boulder` | `Obj_BrokenRock_A_01` | the brown wall-crack boulder (bombs, hammer); 67 placed in the game |
| `hammer_rock` | `Obj_BrokenRock_A_02` | most likely the hammer-only red rock, not a small bomb boulder (it was listed here as `boulder_small` until 25 Nov; not seen in the game) |
| `rock` | `Obj_LiftRock_A_01` | the small liftable rock |
| `silver` | `Obj_LiftRock_B_01` | the white, heavier liftable rock (Goron City, Zora's Fountain, Colossus, Gerudo Valley) |

Which kind needs which item is read from the actor packs, not yet seen in the game.

## The logic rule (for the person choosing positions)

The randomizer's logic is not touched. It names every Gold Skulltula as a location with a rule (`data/logic/World/**`, for example `can_plant_bugs and can_child_attack` or `can_use(Longshot) and (at_night or gold_skulls_ignore_daytime)`). The moved Gold Skulltula is still that location, so:

**A new spot must need exactly what the original's rule asks for** (user, 25 Nov; this paragraph used to say "same items or fewer"). The build checks part of it through each entry's `needs` field (night and bombable blocks; see "The user's requirement of 25 Nov"); the rest is still read by a person from the rule the converter prints next to every move.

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
   - `boulder here` (or `rock here`, `silver here`, `hammer_rock here`, `obstacle <kind> here`): an obstacle 1.5 ahead of Link on the ground (`ahead N` changes it). Stand facing the old spot.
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

- (First version, 23 Nov; superseded by the sections below.) Unit tests (`difficulty::gs_move`, 10): the shipped list parses; bad lists are refused; an entry moves the actor and adds the decoy at the old position and rotation, with the same drop; the facing and an explicit rotation; obstacles with their own hashes; an actor that is not a Gold Skulltula is not touched; no entries stage nothing, default options stage nothing; the converter's output format parses.
- Game-file tests (`OOTRR_ROMFS`): every shipped entry: the map is staged once and parses after writing, only the wall Skulltulas and obstacles are added, the Gold Skulltula is still there exactly once with the same hash (so the same token and save flag) at its new spot with its drop and flags unchanged, nothing golden is left at the old spot and one wall Skulltula waits there, and the hash is one the randomizer counts as a Gold Skulltula location (the token still counts); 100 distinct Gold Skulltula hashes in the maps; a real Gold Skulltula in Kokiri Forest moves by two units and leaves exactly one decoy and one boulder; a missing obstacle actor is refused.
- `cargo test -p ootrr-core difficulty` and `settings` pass.
- (23 Nov; since then scripted game runs passed, see "What the game showed".) **Not tested in the game** (no game copy was free: two `--user` copies were running for other branches). Unverified: the facing convention (that the Skulltula really turns to face Link), where the Skulltula sits for the default `ahead`/`up`, what each obstacle kind needs, and that a moved Gold Skulltula can be collected and counts. The plan for the first free slot is in the "How to test in the game" section.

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

## Second review fixes (24 Nov, later)

A reviewer read the branch at 599f59f. Six findings.

### The doc said the list was empty
The first line said the position list was empty while the data file and the "From the Skulltula Manager" section had two entries. Corrected at the top.

### Every new spot is checked when the mod is built
`gs_move::stage_with` now loads the map's navmesh (`ground::load`) and refuses an entry (`gs_move::check_entry`) whose new spot is:
- outside the map: more than 1 m beyond the navmesh's bounds in x or z, below it by more than 1 m, or more than 30 m above its highest floor;
- not near a surface: no floor within 1.5 m above or 3 m below ("ground"), and not within 2 m of a navmesh wall edge with a floor within 30 m below ("wall");
- in another dungeon room: when the Gold Skulltula carries `DefaultDungeonRoomIndex`, the room at the new spot must be the same. The room at a spot is taken the way More enemies takes it (`horde`'s rule: the nearest actor with a room index within 25 m flat and 6 m of height). A spot with no room actor in reach is refused.
A map with no navmesh in the game files is refused too, since nothing could be checked. The navmesh files of the listed maps are added to `required::unpack` (`gs_move::nav_files` and `nav_trees`, with a `wants` test), so a build from an unpacked game package still has them.

Limits, stated plainly: the navmesh is the walkable floor, so "near a wall" means near the edge of walkable floor, not near a wall's real surface, and a ceiling or a tree is not known to it. The room rule is the nearest-actor rule, not the room's real volume. Run over the game's own 114 Gold Skulltula placements, the surface rule accepts 101 and turns down 13 (it first accepted only 30, when "wall" meant a floor edge at the same height; it now also takes a spot above any floor within 30 m, or within 2 m of a floor edge at any height below it). So a spot like 13 of the game's own would still be refused, and the message says why.

### The decoy and the obstacles get a room in a dungeon
In a dungeon the room creates its actors, and an added actor with no `DefaultDungeonRoomIndex` may never be created. The plain wall Skulltula left at the old spot now takes the Gold Skulltula's own room index. An obstacle takes the room at its own position (the same nearest-actor rule), or the Gold Skulltula's room when no room actor is in reach. Outside a dungeon nothing is set. Test `the_decoy_and_the_obstacles_take_a_room_in_a_dungeon_and_none_outside`, and the game-file test checks the shipped Dodongo's Cavern decoy carries room 20.

### An obstacle is refused where it could block the way
An obstacle is refused when it is:
- within 5 m (flat, on the same level) of an actor whose name contains `Door`, `Shutter`, `StartPos`, `DestinationAnchor`, `ChangeBancBeforehandAnchor`, `AbilityChangeAreaForSceneChange`, `FieldAndDungeonEntranceEventRequestActor`, `MapIconEntranceAnchor` or `Warp` (doors, loading zones and arrival points);
- within 3 m of the Gold Skulltula's new spot (its own approach), unless it is the bombable block or hammer rock the Skulltula is meant to sit inside (see the 25 Nov section);
- not on a floor inside the map.
**Not checked:** whether the obstacle closes a corridor or a ledge somewhere away from those points, how big the obstacle is, which item removes it, and whether the route to the old or the new spot still exists. Since 26 Nov the Cavern entry has one (its rock, inside a dead-end room). Nobody has walked past it in the game yet: a scripted test warps into the room; walking in through the cracked wall and the gate and out again is a row for a person. Dungeon gates and cracked walls (`Gate`, `CrackWall`) joined the list on 26 Nov. Test `an_obstacle_is_refused_near_a_door_an_arrival_or_the_new_spot_or_off_the_floor`.

### Both shipped moves put a wall actor on the ground
`Enemy_Skulltula_Gold` is a wall-mounted actor: the game places it with a pitch of a quarter turn so its back is on the wall (the alcove one has rotation (0, -1.57, -1.57)). Both shipped entries came from the Skulltula Manager with `"surface": "ground"` and `rotate` (0, yaw, 0): the actor stands at Link's feet position, upright, turned the way Link faced. **Unverified:** that it is visible and not sunk in the floor, which way its body faces, that a sword or a ranged item hits it there, and that its token drops where Link can reach it. This is the first game test (`playtest\gsmove\PLAN.md`); nothing ships to a player before it.

A logic note: the alcove Gold Skulltula's rule is `can_use(Hookshot) or can_use(Boomerang)`. On the ground at the new spot it needs neither. That was written here as allowed; under the user's wording of 25 Nov ("exactly the same rando logic") it is not, see the next section.

### How it was tested (scripts, no game)
`cargo test -p ootrr-core gs_move` with the game files: 18 passed, 0 failed. Earlier runs in this round: 14 passed and 2 failed (a unit test of mine with a wrong height, and the older game-file test that moved a Kokiri Skulltula 2 m sideways into mid air, which the new surface rule rightly refused before it was widened). The game-file test prints, for the two shipped moves: the Cavern one lands on the ground, in room 20, the Skulltula's own room; the Kokiri one on the ground, no room (not a dungeon). After the 25 Nov changes (needs, rocks, the web): `cargo test -p ootrr-core gs_move` 18 passed, 0 failed, and `cargo test --workspace` all green (core 1627 passed, 0 failed, 6 ignored). Not played.

### How to test it in the game
`playtest\gsmove\PLAN.md`, harness `playtest\gsmove\gsmove_test.py` (session runner; its selftest includes a death that hangs, which must FAIL). Mods `playtest\gsmove\mods\moved` and `mods\control`, built by `build_mods.sh` from the committed head. Tests: each map loads; the Gold Skulltula is listed at its new spot with the listed turn and not at the old one; the token count goes up by 1 after it is brought to 0 by damage; it stays collected when the map loads again; a plain wall Skulltula stands at the old spot in the Cavern and none in Kokiri Forest. For a person: how it looks and whether a sword kills it.

## The user's requirement of 25 Nov, and what changed for it

### The setting's name
The settings page now shows "Alternative Skulltula locations" (`gs_move::LABEL`). The setting id (`moved_gold_skulltulas`) is unchanged. The number moved from 156 to 607 on 26 Nov (fork-only settings take 600 and up), so a settings string made before that does not carry this setting.

### "all original skultullas are replaced by wall skultullas"
Before: a plain wall Skulltula was left only where the Gold Skulltula was there day and night and the place was not peaceful. Now a moved Gold Skulltula leaves one at its old spot whether or not it was night-only (`gs_move::decoy_here`). This is a map edit only.

One exception is kept and is the user's to decide: no wall Skulltula in a peaceful place (a map More enemies leaves alone: the Kokiri village, Kakariko, the child Market and the like). The standing rule is that peaceful places get no extra enemies, and the plain wall Skulltula has no night condition, so it would hang in the village by day. "All" and that rule disagree for those maps. Default taken: the peaceful rule wins until the user says otherwise. Of the two shipped moves this affects the Kokiri one (nothing is left at its old spot).

"All original" is also read as "every one that has moved". A Gold Skulltula with no entry in the list is still at its original spot, so nothing replaces it. 98 of 100 have no entry today.

### "new skultullas are positioned in places that meet exactly the same rando logic"
Before, nothing checked this. Now every entry must say what the old spot needs: `"needs": [...]`, one or more of the 16 classes in `gs_move::CLASSES` (`none`, `night`, `hookshot`, `boomerang`, `longshot`, `ranged`, `bombable`, `hammer`, `soil-and-bugs`, `song`, `scarecrow`, `fire`, `bean`, `keys`, `tree`, `crate`; `none` only alone). An entry without it is refused when the mod is built. What the build then proves:
- `night`: must agree with the game. A Gold Skulltula that carries the night-only flag must list `night`, and one that does not may not. The moved actor keeps the flag, so the new spot has the same night condition.
- `bombable`: the entry must have a bombable block (`Obj_BrokenRock_A_01`, kind `boulder`) among its obstacles, the new spot must be inside it (within 1.4 m of the rock's centre, as the game's own hidden ones are), and an entry with such a block must list `bombable`. A rock standing in the open in front of a Skulltula locks nothing, so it is refused. A recess closed by a rock is not supported yet.
- `hammer`: the same with the hammer rock (`Obj_BrokenRock_A_02`, kind `hammer_rock`). That it is hammer-only is read from its files, not seen.
- `soil-and-bugs`, `song`, `scarecrow`, `fire`, `bean`, `keys`: nothing placed can rebuild these elsewhere, so the new spot must stay within 5 m of the old one. Whether it stays on the right side of the block, web or fence is not checked.
- `tree`, `crate`: refused. Moving a Skulltula together with its tree or crate is not built.
- `hookshot`, `boomerang`, `longshot`, `ranged`: checked by height since 26 Nov (see "Reach by height"); before that **not proven.** These are heights, not obstacles, and the height at which a sword stops reaching is not measured, so the build cannot show the new spot needs the same thing. Such an entry builds, and the build report names it (`gs_move::UNMET_NOTE`: "... these new spots need a tool only by their height above the walkable floor, which is not yet seen in the game: ..."). No shipped entry is of this kind today. Which obstacle reproduces each of these classes is being researched; the position list is not designed here.

The class is what the person writing the entry states, and since 26 Nov the build compares it with the location's own rule (`difficulty/gs_logic.rs`, see "Needs are checked against the logic" below).

What the field does not prove, for any class: that the block actually stands between the player and the Skulltula (the build checks that a block exists and is not on a door or the new spot, not that it closes the approach), and the and/or structure of the original rule (the classes are a flat list; the rule itself stays in the logic tables, untouched).

Until 26 Nov the shipped Dodongo's Cavern move did not meet "exactly the same" (its rule then read Hookshot or Boomerang, and the new spot stands on the ground). Nightly's logic pass (7146d21c) changed that rule to `can_blast_or_smash`: the alcove sits behind the cracked wall at the end of the bridge. The entry now puts the Gold Skulltula inside a bombable rock at the user's new spot, see below.

The importer and the tour converter (playtest tools outside this repo) write `needs` from the location's logic rule with the same reading as the build (26 Nov), add a bombable or hammer rock at the new spot when the rule asks for one, and turn down marks the build would refuse. From the user's marks of 23 Nov they write exactly the shipped `data/gs_positions.json`. The Skulltula Manager card's own export still writes no `needs`: use the importer.

### "we must be able to place bombable blocks"
- The user, 26 Nov: some boulders break to bombs, Bombchus (stand next to it, take one out and wait for the fuse), Bomb Flowers (lift one, carry it over) and the hammer; other boulders break only to the hammer. This matches the files: `Obj_BrokenRock_A_01` is the first kind (`bombable`), `Obj_BrokenRock_A_02` the second (`hammer`). The user's word, not yet seen on a rock the mod placed.
- What the obstacle list uses: `boulder` is `Obj_BrokenRock_A_01`. `Obj_BrokenRock_A_02` was listed as `boulder_small`; from its files it is most likely the hammer-only rock (its chemical part is swapped for a dummy, and it stands at both hammer-only Skulltulas on Death Mountain Trail), so it is now `hammer_rock` and belongs to the `hammer` need, never `bombable`.
- A placed rock now carries the keys the game's own carry: `Bakeable: true` and a placement id equal to its hash. Its box is about 2.8 m wide and deep and 4.0 m tall (from its files).
- From the game files: `Obj_BrokenRock_A_01` is placed 67 times, and 47 of those placements have an empty parameter block (12 more only switch the drop off, 8 only carry a dungeon room). So a bare placement, which is what the mod writes, is the game's own usual form. The build refuses an obstacle whose actor pack is missing.
- (25 Nov; answered 26 Nov: the Cavern rock appears, is solid and breaks to a bomb, scripted; the hammer, Bombchus and Bomb Flowers are rows for a person.) **Not proven then:** that a block the mod adds appears, is solid, and breaks to a bomb (or the hammer). A lesson from other features applies: an added map actor has no baked collision, and only props that carry their own collision are solid. Whether this rock does was not checked in the game.
- **Unknown:** how big it is and so how wide a gap one block closes; whether it stays broken or comes back when the area reloads (an added actor has no save flag, so it most likely comes back each time, which keeps the requirement in force); what `_A_02` needs compared with `_A_01`.
- (25 Nov; since 26 Nov the Cavern entry has a block and the test mod carries it.) No shipped entry had a block then. The first game test is a spike in the Temple of Time (`playtest\gsmove\PLAN.md`, the `rock/*` tests): a bare rock of each kind created by the test tool, is it listed, does it stop Link. What breaks it, and whether it stays broken, are rows for a person. A rock placed by the mod in a map file is a later test, once an entry has one.

### The web behind a Gold Skulltula moves with it
The game puts a web decal (`Land_SkulltulaGold_SpiderWeb_A_01`) behind its Gold Skulltulas: 91 of the 114 placements have one within 2 m. The move left it at the old spot. Now the nearest one within 2 m of the old spot is moved by the same offset, and takes the new turn when it had the Skulltula's old turn. Test `the_web_behind_a_gold_skulltula_moves_with_it`. Not seen in the game: how a wall web looks under a Skulltula standing on the ground.

### Heights of the game's own Gold Skulltulas
The game-file test prints each vanilla Gold Skulltula's height above the walkable floor directly under it, to help set reach thresholds later. Result: only 48 of 114 have a floor under them at all (the rest hang on walls just outside the walkable floor), so this reading is not enough to set thresholds. Of the 48: 20 are within 0.3 m of the floor, 1 is at 1.3 m, and 27 are between 5.8 m and 25.3 m up. A better reading (height above the nearest floor edge) is still to do.

## Needs are checked against the logic, and the Cavern Gold Skulltula sits inside a bombable rock (26 Nov)

### Why
Nightly's logic pass (7146d21c, merged here with ef40f76b) changed `Dodongos Cavern GS Alcove Above Stairs` from `can_use(Hookshot) or can_use(Boomerang)` to `can_blast_or_smash` (behind the cracked wall at the bridge's end). `can_blast_or_smash` is `has_explosives or can_use(Megaton_Hammer)`, which is what the user says breaks the bombable kind of boulder: bombs, Bombchus, Bomb Flowers and the hammer (user, 26 Nov). So a bombable rock over the new spot asks for exactly the old rule.

### The entry
`data/gs_positions.json`: the Cavern entry now has `"needs": ["bombable"]` and one obstacle, `boulder` (`Obj_BrokenRock_A_01`), at the new spot itself (-39.26, 95.53, -103.21), turn 0. The build adds it with `Bakeable: true`, a placement id equal to its hash, and room 20 (the Gold Skulltula's room). It passes every placement check (inside the map, on the floor, at least 5 m from a door, loading zone or arrival point; the 3 m approach rule does not apply to a locking rock). With no entry left whose need is a reach, the build report has no "not yet shown to need" line any more.

### The logic check
`difficulty/gs_logic.rs`: `rule_of(name)` reads the location's rule from the shipped logic files (`slice::world_files`), `classes_of(rule)` turns the names in it into the classes of `gs_move::CLASSES` (for example `can_get_night_gs` is night; `can_blast_or_smash`, `has_explosives`, `Bombs` are bombable; `Megaton_Hammer` is hammer; `Hookshot`, `Longshot`, `Boomerang` are their own; `Slingshot`, `Bow`, `can_use_projectile`, `has_projectile`, `has_bombchus` are ranged; `can_plant_bugs`, `Song_of_Time`, `Scarecrow`, `has_fire_source`, `can_plant_bean`, `spirit_keys`, `can_bonk`, `can_break_crate` are the gimmick classes), and `check` refuses an entry whose `needs` are not exactly those classes. Trick names (`logic_*`) are skipped: a new spot must work with tricks off. `gs_move::stage` runs the check on every shipped entry before it builds; an entry whose name is not a location in the logic is refused.

Limits, stated plainly: the reading is flat. It sees which classes a rule names, not its and/or shape, so `can_use(Hookshot) or can_use(Boomerang)` and `Hookshot and Boomerang` both read as both. Region items and alternatives that are not classes (boots, sword, strength, magic) are ignored. Over the 100+ Gold Skulltula rules the test prints each reading; most are one or two classes, a handful of dungeon rules read as four (alternatives across several items). It is a guard against the wrong class, not a proof of the same logic.

### Tests
`cargo test -p ootrr-core gs_` with the game files: 102 passed, 0 failed (after one expected failure: the old test that pinned the Cavern entry as Hookshot or Boomerang). New: `gs_logic::a_rule_is_found_and_read_into_classes`, `needs_must_match_the_rule`, `every_gold_skulltula_rule_maps_to_known_classes` (prints every reading), `every_shipped_entry_matches_its_rule`; `spots_whose_old_need_is_not_reproduced_are_named_in_the_build_note` now checks the Cavern entry's rock and a made-up reach entry for the note. The shipped-list game-file test builds through `stage` and still finds only the decoy and the rock added.

### What the game showed (26 Nov, commit 87980961, scripted, no person playing)
Plan `playtest\gsmove\PLAN.md`, chain d56f: 16 PASS, 0 FAIL, 0 INVALID (one INVALID on a stalled teleport in the control session, passed on its retry).
- `dodongo/rock-there`: one `Obj_BrokenRock_A_01` 0.00 m from the new spot.
- `dodongo/rock-covers`: Link walked toward the spot stops 1.43 m short; the Gold Skulltula stays listed inside the rock.
- `dodongo/rock-bomb`: Link takes out a bomb (ZR) and sets it down beside the rock (A), both through the bridge's pad input; a bomb is listed and the ammo goes 40 to 39; the rock is gone 4.1 s later. The blast does not kill the Gold Skulltula.
- `dodongo/token`: rock broken first (gone 4.9 s after the bomb), then the Gold Skulltula dies after 2 damage steps and its token is taken: count 64 to 65.
- `dodongo/reload`: after the Cavern loads again the token stays taken (dead flag 1, count 65). Reading: **the rock is back after the map reload** (a mod-placed actor has no saved flag), so bombs are needed on every visit until the token is taken.
- `control/dodongo-rock`: with the setting off no rock at the new spot.
- `control/kokiri` (run later on 26 Nov from the test queue, control mod): with the setting off the Know It All House Gold Skulltula is 0.00 m from its usual spot at night, none at the new spot.
- Every earlier test passes again on this commit (spots, web turns, decoy, Kokiri token, bare rocks).

Not yet seen, rows for a person: a Bombchu, a Bomb Flower and the hammer breaking the rock; the sword, Boomerang and Hookshot not reaching the Skulltula through it; the look of both moved Skulltulas; save, quit and relaunch.

## Reach by height: a tool spot must be out of sword reach (26 Nov)

### The game's own Gold Skulltulas, measured
Game-file test `gs_logic::heights_of_the_games_own_gold_skulltulas_by_logic_class` prints, for every vanilla Gold Skulltula, its height above the lowest walkable floor (nav mesh) within 1.5 m and within 3 m flat, next to its logic class. Results (metres, within 1.5 m):
- No tool needed (`none`, 14): nine at 0.6 to 1.9. Five are higher (Water Temple River 12.4, Near Boss Key Chest 6.0, Goron City Center Platform 13.1, Ganon's Castle 8.0, Shadow Temple Single Giant Pot 28.4): reached from ledges, platforms or pots the walkable floor does not show.
- Night only (8): six at 0.3 to 1.4; Gerudo Fortress Top Floor 9.8 and Kakariko Above Impa's House (no floor within 1.5 m, 6.2 within 3 m) stand on roofs.
- Hookshot, Boomerang or ranged (about 40): almost all 3.5 to 9.5, some higher (Zora's River Above Bridge 19.4, Water Temple Central Pillar 26.3). Exceptions that sit behind something rather than high: Wasteland 1.1, Lon Lon Ranch House Window 1.3, Lake Hylia Lab Crate 0.0.
- Bombable and hammer: 1.0 to 1.4, or on the ground (behind their walls and rocks).

### The rule (default taken, `difficulty/gs_reach.rs`)
- A new spot whose needs are only `none`, `night`, `bombable` or `hammer` must be at most 2.0 m above a floor within 1.5 m (`SWORD`), so a child's sword reaches it.
- A new spot that needs a tool (`hookshot`, `boomerang`, `longshot`, `ranged`) must be at least 3.5 m above every floor within 3 m (`TOOL`), and no more than 1.0 m higher than the old spot's own height (`HIGHER`). This keeps it out of sword reach and not much higher than before; it does not prove that a Hookshot or a Boomerang can hit it (range, line of sight). A tool spot with no floor within 3 m is refused (26 Nov).
- The gimmick classes keep their own rules (stay within 5 m, or not built).
- Run for every shipped entry when the mod is built; the build report still names tool entries ("need a tool only by their height above the walkable floor, which is not yet seen in the game").

Limits: floors more than 0.5 m above the spot are not looked at, so a spot just under a walkable ledge can read as out of reach. The walkable floor also misses ledges, platforms, climbable walls and water, so a spot over a ledge can read as high when a player stands right under it. The 2.0 and 3.5 m are read from the game's own placements, not measured with a sword; the real reach of a child's sword, jump slash and spin attack, and the Hookshot's and Boomerang's ranges, are rows for a person (or a later scripted measurement). Both shipped spots stand on the ground (0 m) and need no tool, so they pass.

Tests: `gs_reach::a_free_spot_must_be_within_sword_reach_of_a_floor`, `a_tool_spot_must_be_out_of_reach_and_no_higher_than_the_old_one`, `gimmick_classes_are_left_to_their_own_rules`; `cargo test -p ootrr-core gs_` 106 passed, 0 failed.

## The logic reading parses and/or (26 Nov, after review)

A reviewer found that the first reading (`classes_of`, a flat list of the names in a rule) turned alternatives into needs. `Dodongos Cavern GS Side Room Near Lower Lizalfos` (`is_adult or has_explosives or Sticks or Slingshot or Boomerang or Kokiri_Sword`) read as bombable + Boomerang + ranged, so the build would have asked for a rock and a tool where an adult needs nothing, and refused the right entry. The tools that write entries use the same reading, so a tour would have shipped spots harder than the logic.

Now (`difficulty/gs_logic.rs`): the rule is parsed (`and`, `or`, `not`, brackets, calls such as `can_use(X)`, `here(...)` and `at('place', ...)` read as the rule inside them, comparisons such as `deadly_bonks != 'ohko'`, counts such as `(Silver_Rupee_..., 5)`) and expanded into its alternatives. Each alternative gets its classes. The rule can be checked only when:
- every alternative needs the same classes (age, sword and the like are not classes and do not count), or
- every alternative needs the same non-tool classes and at least one tool, and they differ only in which tool (`hookshot`, `boomerang`, `longshot`, `ranged` share the height rule); the needs are then the union, for example `has_fire_source and (Hookshot or Boomerang)` is fire + Hookshot + Boomerang.

Anything else is refused with the reason ("can't be moved yet"): alternatives that need different things (5 rules: the Dodongo's Cavern Lizalfos side room, Jabu Jabu's Near Boss, Spirit Temple Sun on Floor Room and Hall After Sun Block Room, Deku Tree Basement Back Room), and any rule with a trick (`logic_*`) as one of its ways (15 rules, among them both Death Mountain Trail hammer rocks and the Spirit Temple Metal Fence), since with that trick on the logic would count the token as easier than a placed rock or a height allows. 81 of the 101 Gold Skulltula rules can be checked. A refused one stays where the game has it until a better rule is built.

Logic region: not checked. In an overworld map nothing ties the new spot to the old spot's region (Kakariko and Impa's ledge, the two banks of Zora's River share maps); in a dungeon only the room index is compared. `gs_logic::region_of` returns the region name so the tools can show it next to each mark; the person placing it keeps the new spot in that region. So "exactly the same rando logic" is checked for items, age-free, by height and by room, not by region.

Tests: `gs_logic::a_rule_is_found_and_read_into_classes` (the forms above, a trick, mixed alternatives, `False`, an unclosed bracket, the region), `a_rule_whose_alternatives_need_different_things_is_refused` (the Lizalfos rule: `none` and the old flat reading both refused), `every_gold_skulltula_rule_maps_to_known_classes` (prints every reading and refusal; asserts at least 50 checkable); `gs_reach` refuses a tool spot with no floor; `cargo test -p ootrr-core gs_` 107 passed, 0 failed.

## What the game showed (scripted readings, no person playing)

Played on 6ba5828 (setting number 156 then), mods `playtest\gsmove\mods\moved` and `mods\control`, plan `playtest\gsmove\PLAN.md`. Killing was by bridge damage, not a sword.

First run (25 Nov): 6 PASS, 3 FAIL, 1 UNPROVEN, 1 INVALID. An investigator (`playtest\gsmove-probe\PLAN.md`, `run2.log`) then showed the FAILs were the test's own judges: the moved Cavern Gold Skulltula listed at its new spot, alive; the plain wall Skulltula at the old Cavern spot; the web where the data puts it.

Rerun (26 Nov, after the judges were fixed): 5 PASS, 4 INVALID, 0 FAIL.
- PASS: `dodongo/decoy` (one plain wall Skulltula 0.01 m from the old Cavern spot); `kokiri/no-decoy` (none within 3 m of the old Kokiri spot); `kokiri/token` (dead after 2 damage steps, token taken, count 64 to 65); `control/dodongo` (setting off: the Gold Skulltula at its usual spot, none at the new one); the four `rock/*` tests (a bare `Obj_BrokenRock_A_01` and `_A_02` made by the test tool in the Temple of Time each appear and stop Link 4.3 to 4.7 m along a line to a rock 6 m away).
- INVALID, test faults (fixed, see the resume below): `dodongo/spot` and `kokiri/spot` (the bridge refuses the web's 33-character name as a search prefix, so the web and facing check never ran); `dodongo/token` and `dodongo/reload` ("no Gold Skulltula at the new spot to damage": the test cleared the room's enemies first, killing 3, and did not warp into the room; being fixed in the harness, then rerun).
- Once: a teleport to Kokiri Forest left the game's frame counter stalled; the retry worked.

Resume after the harness fix (26 Nov, chain 0564, same mod): the four INVALIDs rerun, all PASS; the moved build is 7 PASS, 0 FAIL, 0 INVALID.
- `dodongo/spot`, `kokiri/spot`: the Gold Skulltula listed 0.00 m from its new spot, nothing golden at the old one, the web's turn 1.90 and 2.88 against 1.90 and 2.88 in the data.
- `dodongo/token`: dead after 2 damage steps, token taken, count 64 to 65.
- `dodongo/reload`: after the Cavern loads again no Gold Skulltula is listed, its dead flag reads 1 and the count stays 65. A map reload only, not save, quit and relaunch.

Not yet seen by anyone: how a Gold Skulltula standing on the ground looks and whether a sword reaches it; a rock breaking; a rock the mod itself places in a map; the token staying taken after save, quit and relaunch. These are rows for a person (below).

### Rows for a person
1. Dodongo's Cavern, room 20, new spot (-39.26, 95.53, -103.21): how the Gold Skulltula looks on the ground; which way it faces; whether a child's Kokiri Sword and a jump slash hit it.
2. Kokiri Forest at night, new spot (-85.66, 116.84, -19.17): the same.
3. Take a token, save, quit, relaunch: the Skulltula is gone and the count kept.
4. Each rock kind (`Obj_BrokenRock_A_01`, `_A_02`): what breaks it (bomb, Bombchu held until the fuse ends, Bomb Flower, hammer, sword, Deku Nut, Din's Fire, arrows), and whether it is back after leaving the map and after a relaunch.

## Requirements checklist (25 Nov)

Lines U1 to U4 are the user's own words of 25 Nov, each a part of one sentence that begins "if the 'alternative skultulla locations' setting is enabled:". They replace the earlier "recorded, not a verbatim quote" lines. Lines 1 to 5 are copied from the project's working notes (T, D and A numbers point into those notes). "Tester saw" stays empty until a tester has run the plan.

### U1. "all original skultullas are replaced by wall skultullas"
- Coder's answer: changed (why). Every Gold Skulltula that has moved leaves a plain wall Skulltula at its old spot, night-only ones included (new in this round), except in peaceful places, where the standing no-extra-enemies rule is kept until the user decides between the two. One that has no entry in the list has not moved and is not replaced; 2 of 100 have an entry. Scripted on the game files; not seen in the game.
- Tester saw (26 Nov, 87980961, scripted): a plain wall Skulltula 0.01 m from the old Cavern spot; none at the old Kokiri spot (peaceful).

### U2. "new skultullas are positioned in places that meet exactly the same rando logic"
- Coder's answer: not possible to prove in full (evidence: the build has no model of what a position needs). Done in part: every entry must state what the old spot needs, and the build proves the night condition and the bombable block against the game's map; Hookshot, Boomerang, soil-and-bugs and song needs are not reproduced by anything placed yet and such entries are named in the build report. Since 26 Nov the build also compares each entry's `needs` with the location's rule in the logic (a flat reading, see below) and refuses a mismatch. Both shipped moves match their rules: the Cavern one (`can_blast_or_smash`) sits inside a bombable rock, the Kokiri one (night) keeps its night flag. Seen in the game by script on 26 Nov (rock there, solid, bomb breaks it, token then taken).
- Tester saw (26 Nov, 87980961, scripted): both Gold Skulltulas at their new spots; Kokiri one at night as before; the Cavern one behind a rock that only a bomb removed in the test (Bombchu, Bomb Flower, hammer and other weapons are rows for a person).

### U3. "therefore: if an old skultulla was locked behind a bombable block, the new skultulla must also be locked behind a bombable block"
- Coder's answer: done as a build rule. An entry whose `needs` lists `bombable` is refused unless it has a bombable block (`Obj_BrokenRock_A_01`) and the new spot is inside it, within 1.4 m of the rock's centre; a block without `bombable` in `needs` is refused too. Not proven: that a Skulltula inside a rock is hidden and safe from every other weapon until the rock is gone (a game test). Shipped since 26 Nov: the Dodongo's Cavern move, its rock at the Skulltula's own spot.
- Tester saw (26 Nov, 87980961, scripted): the Cavern Gold Skulltula inside a mod-placed bombable rock; Link stops 1.43 m short; a bomb breaks the rock in about 4 s; then the token is taken (64 to 65). The rock comes back when the map reloads.

### U4. "so therefore we must be able to place bombable blocks"
- Coder's answer: done in code, unproven in the game. An entry can list `boulder` (`Obj_BrokenRock_A_01`); the mod adds it at its spot with the game's own keys and a room index in a dungeon. `_A_02` is treated as the hammer rock, not a bombable one. From the files a bare placement is the game's usual form (47 of 67). A rock the mod placed in the Cavern was seen to appear, stop Link and break to a bomb (26 Nov, scripted); Bombchus, Bomb Flowers and the hammer are not yet seen.
- Tester saw (26 Nov, 87980961, scripted): a mod-placed `Obj_BrokenRock_A_01` appears at its spot in room 20, is solid, and breaks to a bomb.

### Earlier lines (23 Nov) with a quotable source

#### 1. The next playtest has the custom Gold Skulltulas on
- Source (quote, 23 Nov; T26): "next playtest make sure to enable the custom skullies"
- Source (record, 23 Nov; D251): "next playtest has the custom Gold Skulltulas on."
- Requirement: the build for the next hands-on has the Moved Gold Skulltulas setting on and contains every position the user has saved in the Skulltula Manager.
- Coder's answer: done for the build side: `data/gs_positions.json` holds the two positions the user saved (23 Nov), and the test mod `playtest\gsmove\mods\moved` has the setting on. Whether the next hands-on preset has it on is the main thread's step.
- Tester saw:

#### 2. The Skulltula Manager places the way the Enemy Placer does
- Source (record, 23 Nov; D251): "Skulltula Manager should share the Enemy Placer's placing interface"
- Requirement: placing a Gold Skulltula in the Skulltula Manager uses the same controls and steps as placing an enemy in the Enemy Placer.
- Coder's answer: not answered on this branch: a Mod UI feature. For the tools coder.
- Tester saw:

#### 3. The managers save by themselves
- Source (record, 23 Nov; D251): "managers auto-save, no Save buttons"
- Requirement: a change in the Skulltula Manager is saved without pressing anything; the card has no Save button.
- Coder's answer: not answered on this branch: a Mod UI feature. For the tools coder.
- Tester saw:

#### 4. What is saved in the manager reaches the mod
- Source (quote, 23 Nov 21:48; A89, first half also T25): "it's important that those toolings work... my saved changes go somewhere they won't be lost"
- Requirement: a position saved in the Skulltula Manager ends up in the mod's position list (`gs_positions.json`) and in the next build without anyone retyping it.
- Coder's answer: changed (why): the saved marks reach `data/gs_positions.json` through the importer (a playtest tool outside this repo) and a file copy, with no retyping of positions; the file is compiled in, so a rebuild is needed. Since this round the build also asks each entry for `needs`, which the importer does not write yet, and refuses a spot outside the map, away from any surface or in another dungeon room: a saved mark can now be turned down with a message.
- Tester saw:

#### 5. Size of the job
- Source (quote, 21 Nov; T26): "this is a big one"
- Not a testable requirement; kept because it is the only user wording from the original request.

## MR Drafts

### Initial MR Draft
**Title:** New Difficulty > Alternative Skulltula locations Feature: Gold Skulltulas at hand-picked spots

A new setting (default off) moves the Gold Skulltulas listed in `data/gs_positions.json` to new spots inside their own map and leaves a plain wall Skulltula at the old spot (not in peaceful places). Tokens, drops and logic tables are unchanged. Before merging: only 2 of 100 are listed, both stand a wall-mounted actor on the ground, neither has been seen in the game, and one of them (Dodongo's Cavern) is easier to reach than its logic rule says, which the build report names; the setting number (607, fork-only) must be renumbered for upstream. Each entry is checked at build (inside the map, near a surface, same dungeon room, its stated need for night and bombable blocks). Base: `nightly`.

For details about implementation and testing, see difficulty-mod/docs/features/41-moved-gold-skulltulas.md.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

### 2nd MR Draft
**Title:** New Difficulty > Alternative Skulltula locations Feature: Gold Skulltulas at hand-picked spots, same logic, placed bombable rocks

A new setting (default off) moves the Gold Skulltulas listed in `data/gs_positions.json` inside their own map and leaves a plain wall Skulltula at the old spot (not in peaceful places). Tokens, drops and logic tables are unchanged. Each entry states what its old spot needs; the build checks it against the location's logic rule and the game's map (night flag, a bombable or hammer rock over the new spot, same dungeon room, on a surface, rocks clear of doors). Two moves are listed so far; one sits inside a placed bombable rock. Scripted game readings pass (spots, tokens, map reload); not yet played by a person. The setting number is a fork number and needs one from upstream's range. Base: `nightly`.

For details about implementation and testing, see difficulty-mod/docs/features/41-moved-gold-skulltulas.md.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
