# 71. Silver rupee shuffle: room counters no longer open the room

Setting: `shuffle_silver_rupees` (Dungeons page, Silver Rupees section, "Silver rupees"), unchanged. This is a fix, not a new setting.

## Request

Upstream issue #77 (title only): "Silver rupee doors are open even if you dont get all the rupees you need with random silver rupees on". No seed, room or steps were given. The task: find why, fix it with data edits only, per room, leaving the build with the shuffle off byte-identical.

## Interpretation

With the shuffle on, each of the five rooms should open only when its fifth Silver Rupee item comes out of a chest (the chest flow's `Success_Silver_<room>` entry sets the room's solved flags, see `slice/silver.rs` `credit`). Nothing in the room itself may set those flags.

## Investigation (from the game files; nothing was played)

The shuffle turns the 25 placed `Obj_RupeeToken_Silver` actors into plain rupees by changing their `Gyaml` and keeping their placement hashes. It never touched the rooms' counters or room logic. Each room's counter (`Obj_silverRupeeCounter*`) keeps its five `Reference` links to those hashes, and the room's logic module still turns the counter's `AllGet` into the room's solved flags. The counter counts its linked actors (`QueryActorGetReferenceLinkDstActorCount` with `IsNoCountIfDead` in its root AI, see feature 50), whatever kind they are now. So picking up the five plain rupees on the spots (or the counter finding no live token) can fire `AllGet`, which sets the same flag the Silver Rupee items set, and the door opens with no Silver Rupee item found. Which of the two fires it is not decided by the files; the fix covers both.

Per room (modules are `Logic/<name>.logic.module.ainb`; each one belongs to exactly one AI group, in its room's map file, and that group references all of the room's token hashes: checked by a test):

| Room | Module | Counter | Flag(s) the counter path sets | Every reader of the flag (all logic modules searched) |
|---|---|---|---|---|
| Ganon's Castle Forest Trial (room 3) | `InsideGanonCastle_Level_Room_03_Prefab_71a7` | `Obj_silverRupeeCounter` 16682450164085901568, inside the shared `Obj_SilverToken_Group_Prefab_a475` | `InsideGanonCastle_Dungeon_Room03_SilverRupee` (element 0 `TriggerGameDataSetBoolTrue`, driven by the group's `AllTokenAcquired` = counter `AllGet`) | element 1 reads it; `OperateOR` False output is the shutter's `LockPlusZ` (`DungeonSwitchShutterWithLockSet_3b94`, door `Obj_InsideGanonCastle_SwitchShutter_A_01` at 45.16 102.90 58.11); also `InsideGanonCastle_Level_Room_03_Prefab_233d` element 3, the room-clear step (`TriggerDungeonRoomStepClear`) |
| Ganon's Castle Light Trial (room 14) | `InsideGanonCastle_Level_Room_14_Prefab_9b00` | inside `Obj_SilverToken_Group_Prefab_a475` | `InsideGanonCastle_Dungeon_Room14_SilverRupee` (element 0, from the group's `AllTokenAcquired`) | element 2 reads it, element 8 inverts it into the shutter's `LockPlusZ`; `InsideGanonCastle_Level_Room_15_Prefab_954c` element 1 (an `OperateOR` in the next room) |
| Ice Cavern push block room (room 6) | `IceCavern_Level_Room_06_Prefab_ef28` | `Obj_silverRupeeCounter_03_a6a5` (element 30, in the module itself) | `IceCavern_Room06_SilverRupeeGet` (element 5, from `AllGet`), `IceCavern_Room06_Unlocked` (element 1, from the unlock event request's `EventFinish`, the event being started by `AllGet`) | `SilverRupeeGet`: only `IceCavern_Level_Room_06_Prefab_c73e` element 4, which creates the area (`Area_568b`) that drives the room-clear step (`TriggerDungeonRoomStepClear`). `Unlocked`: only `ef28` element 2, into the unlock request's `Logic_Delete`. No shutter reads either flag directly |
| Bottom of the Well basement (room 9) | `BottomOfTheWell_Level_Room_10_Prefab_e580` | `Obj_silverRupeeCounter_1911` (element 10) | `BottomOfTheWell_Level_Room_09_A_SilverRupee_GetAll` (element 18) and `BottomOfTheWell_Level_Room_09_A_Clear` (element 20), both from the unlock event request's `EventFinish`, the request started by `AllGet` | `Clear`: `BottomOfTheWell_Level_Room_10_Prefab_cb30` element 1 (inverted, the `LockPlusZ` of shutter `DungeonSwitchShutterWithLockSet_3b94_5a6e`) and `BottomOfTheWell_Level_Room_10_Prefab_fa99` element 9 (into an `OperateAND` for the room-clear step); other setters: `cb30` element 2 (the shutter's own `IsFinishEvent`) and `BottomOfTheWell_Level_Room_07_Prefab_acc9` element 4 (Link in an area of room 7, the far side). `GetAll`: only `e580` element 19, into the unlock request's `Logic_Delete` (`cb30` element 4 sets it from a constant false: never) |
| Gerudo Training Ground slopes room (room 2) | `GerudoTrainingGround_Level_Room_02_Prefab_e14a` | two groups, `Obj_SilverToken_Group_Prefab_a475_2297` and `Obj_SilverToken_FirstDemoGroup_Prefab_2b57_d7b3` (one per entry side; the shuffle swaps both token sets) | `GerudoTrainingGround_Dungeon_Room02_SilverRupee` (element 1, from an OR of the groups' outputs) | `GerudoTrainingGround_Level_Room_02_Prefab_08f2` element 2, the room-clear step (`TriggerDungeonRoomStepClear`); `e14a` element 0, which deletes the other side's group. The room's shutter (`Obj_Gerudo_SwitchShutter_A_04` at -47.4 104.0 -65.0) has both lock inputs constant false: no shutter reads the flag directly |

The unlock events (`InsideGanonCastle_CommonGimmick` `CounterUnlock_Room03`/`_Room14`, `IceCavern_Gimmick` `CounterUnlock`, `BottomOfTheWell_Gimmick` `CounterUnlock`, `GerudoTrainingGround_Gimmick` `GerudoTrainingGround_02_SilverToken_Unlock` and `_02From03_`) only move the camera and Link (and call `Silver_Tolken_Finish`, `GimmickShutter_Changed`, also camera only): none sets game data. So every route from the counter to an open door goes through the flags above.

Which flags to cut. The first version of this fix cut every flag in `Room.solved`. A review found that one flag too many in two rooms: in the Ice Cavern, `IceCavern_Room06_Unlocked` is set when the unlock camera event finishes and is read only to delete that event's request; in the Well, `BottomOfTheWell_Level_Room_09_A_SilverRupee_GetAll` is the same kind of "the unlock event has played" flag. Neither opens anything. With them cut too, the counter's `AllGet` after the five spot pickups still starts the camera event, nothing ever deletes its request, and the camera can replay on every entry until the fifth item. So each `Room` now has a `cut` list, separate from `solved` (what the fifth item sets): Forest `InsideGanonCastle_Dungeon_Room03_SilverRupee`, Light `InsideGanonCastle_Dungeon_Room14_SilverRupee`, Ice Cavern `IceCavern_Room06_SilverRupeeGet`, Well `BottomOfTheWell_Level_Room_09_A_Clear`, GTG `GerudoTrainingGround_Dungeon_Room02_SilverRupee`. The Forest, Light and GTG rooms have one solved flag each, so nothing changes there.

The other direction (the fifth item): every reader in the table is a `HoldGameDataGetBoolSimple`, which reads the saved value whenever its module runs, so the fifth item's write reaches all of them: the shutters (Forest, Light, Well) unlock, the room-clear steps (Forest `_233d`, Ice Cavern `_c73e` through its area, Well `_fa99`, GTG `_08f2`) see the flag, and the Light Trial's next room (`_954c`) and the GTG's other-side group delete (`e14a`) see it. The chest flow's fifth branch sets exactly the `solved` flags, which are what the room modules themselves set (one for one), so the room ends in the same state as in vanilla, now only from the items. With `Unlocked` and `GetAll` among them, the fifth item also deletes the unlock camera request, so the camera does not play after it. All of this is read from the files; none of it has been checked in the game yet. They are saved flags (`reset` 8, `save` 0 in `data/flags.json`), as are the four spare counting flags, so a save and reload in between keeps the count and the open door.

## Implementation

`slice/silver.rs`: each `Room` names its logic module (`logic`) and the flags to cut (`cut`). A new late stage "silver rupee rooms" (`slice/stages.rs`, after "silver rupee text") runs for every room whose token spots the build swaps for rupees (`swapped`: the rooms of the spot locations in the seed's placements; the token swap keys on the same placements, so a room whose spots are swapped but none of whose items is routed, through a plando or a start item, is cut too) and, in that room's own module, turns the `IsDrive` input of the one linked `TriggerGameDataSetBoolTrue` of each cut flag into the constant false (`Ainb::force_bool`, which also drops the plug). Everything else stays: the counter, its links, the reveal, the unlock camera event, the flag readers and the door. The shared `Obj_SilverToken_Group_Prefab_a475` and `FirstDemoGroup` modules are not touched. The edit refuses a module where a flag has not exactly one linked setter, so a second patch is refused and a changed game file is reported instead of silently mis-patched.

What the player sees after the fix: collecting the rupees on the five spots still gives rupees and may still play the room's short "look at the door" camera once; the door stays locked until the fifth Silver Rupee item of that room is found in a chest.

Shuffle off: the stage does nothing (no spot is placed), so the build is unchanged.

## Tests

`cargo test -p ootrr-core silver` (16 tests, all pass, game files at `<game romfs>`):
- `the_cut_unlinks_only_the_triggers_of_the_cut_flags` (no game files): a synthetic graph per room with a setter for every solved flag; only the cut flags' setters lose their link and plug and read constant false; the other solved flags' setters (Ice Cavern `Unlocked`, Well `GetAll`), an unrelated setter and the reader stay; the output passes the AINB audit; a second cut is refused.
- `each_room_module_loses_only_the_triggers_of_its_cut_flags`: each of the five real modules has exactly one linked setter per cut flag before; after the edit every element and every input is identical except those `IsDrive` inputs (constant false), the solved-flag readers are all still there, the solved flags that are not cut keep their linked setter, every event request whose `Logic_Delete` comes from a flag reader is deleted by a flag that keeps its linked setter (the Ice Cavern and Well unlock requests among them), the file does not grow, and a second patch is refused.
- `the_room_cut_follows_the_swapped_spots_not_the_routed_chests`: a seed that swaps one spot each in the Ice Cavern and the Well and routes the Forest and Light items (but none of their spots) cuts exactly the Ice Cavern and Well modules.
- `each_room_module_belongs_to_one_group_in_its_map_that_holds_the_room_tokens`: across every map file, each module is used by exactly one AI group, in the room's own map, and that group references every token hash the shuffle swaps for the room.
- `a_built_mod_swaps_only_the_token_hashes_and_routes_every_silver_chest` (existing, extended): a full build with the shuffle on also writes the five modules with no linked setter left for the cut flags and one for each other solved flag; `flow_extra::analyzed::worked` (the `flow-loads` check) still finds no missing load; the chest flows still set the spare flags one by one and the solved flags on the fifth.
- `a_build_without_the_shuffle_writes_no_room_module`: a build with the setting off writes none of the five modules.
- The existing default-seed, settings-string and setting tests still pass.

Also `cargo test -p ootrr-core settings`, `difficulty` and `cargo test --workspace`. Shuffle off is byte-identical to upstream `main` (c139d4e): with the default settings and with a time-saver preset (`skip_intro`, `skip_cutscenes` all, `faster_chests`, `starting_hearts` 20), the same seed text gives the same `.ootrr` file and the same built mod (256 files, `diff -r` empty).

## How to test in the game

Not played yet. A tester plan exists outside the repo; it scripts one room per wiring (the Forest Trial, the Bottom of the Well basement, the Gerudo Training Ground slopes room entered from each side), checks after each plain rupee pickup that Link is not frozen, leaves and re-enters each room twice to catch a replaying camera, and takes the fifth item outside the room before entering. The short version for the Forest Trial:

1. Build three mods with the same time savers (`skip_intro`, `skip_cutscenes` all, `faster_chests`, `starting_hearts` 20): upstream main with `shuffle_silver_rupees` on (bug), this branch with it on (fix), this branch with it off (control). The bug and fix seeds can use a plando putting the five Forest Trial Silver Rupees into five chests of the same map that are always there: the Light Trial First Left, Second Right and Third Left chests, the Water Trial Right Chest and the Shadow Trial Front Chest.
2. As adult, go into the Forest Trial room (map `InsideGanonCastle`; the room's start trigger is at 30.37 102.02 32.37, the door at 45.16 102.90 58.11). Read `flag get InsideGanonCastle_Dungeon_Room03_SilverRupee` (hash `0x04e5dca5`).
3. Pick up the rupees on the five spots: 31.95 101.45 46.57, 36.03 103.49 32.42, 39.06 103.14 57.58, 42.00 100.95 52.66, 41.94 105.49 40.82. Read the flag again and try the door.
4. Expected: bug build, the flag becomes 1 and the door opens (this is the reproduction); fix build, the flag stays 0 and the door stays shut; control build, real silver rupees, the flag becomes 1 and the door opens (vanilla).
5. Fix build: open the five chests holding the Forest Trial Silver Rupees, all outside the room (the spare flags `HavePlayedEvent.Dm_StaffCredit_0021`, `Test_Npc_Hylia_063_D_N`, `Test_Npc_Zora_Ruto_Adult_003_D_T`, `Test_Npc_Zora_Ruto_Adult_003_D_N` turn on one by one); after the fifth the room flag is 1. Enter the room: the door opens from the saved flag alone, with no camera. Save, reload: still open.
6. The same in the Bottom of the Well basement as a child (cut flag `BottomOfTheWell_Level_Room_09_A_Clear`, shutter at -17.25 88.0 -7.49; after the spot pickups `..._A_SilverRupee_GetAll` turns 1 and the camera plays at most once) and in the Gerudo Training Ground slopes room from both doors (flag `GerudoTrainingGround_Dungeon_Room02_SilverRupee`).

## Notes for the next feature

- When a randomizer swaps a placed actor's class and keeps its hash, every `Reference` link and every AI group reference to that hash still points at it. Look for the actor's counters and groups (`AiGroups` `References`) before assuming the swap is local.
- To stop a room module doing one thing, `Ainb::force_bool` on the consumer's input is the smallest edit: it leaves the module's element list, the shared child modules and the other consumers untouched, and shrinks the file (no size-table entry needed).
- In the Ice Cavern push block room and the Gerudo Training Ground slopes room no shutter reads the flag directly; the flag drives the room-clear step (`_c73e`, `_08f2`), which is the likelier lock (not checked in the game). The randomizer logic requires the five items for the exits beyond them.
- A room's "solved" flags are not all locks: some only record that the unlock camera has played and delete its request. Cut only the flags something opens with; keep the bookkeeping ones, or the event replays.

## MR Drafts

### Initial MR Draft
**Title:** Improved Dungeons > Silver Rupees Fix: rooms open only with all five Silver Rupee items

With silver rupees shuffled, the rupees left on the five spots in each room were still linked to the room's own silver rupee counter, and the counter's finish sets the same flag the Silver Rupee items set, so the door could open without the items (issue #77; found in the game files, not yet reproduced in the game). Each room's own logic module no longer lets its counter set the flag that opens the room; only the fifth Silver Rupee item does. The flags that only record "the unlock camera has played" are left alone, so that camera does not replay. Data edits only; nothing changes with the setting off: outside `slice/silver.rs` the only hunk is one new late stage in `slice/stages.rs`, which writes nothing when no silver rupee spot is placed, so default seeds and the default build are unchanged (checked byte for byte against main).

Not played in the game yet (tester plan prepared: the Forest Trial, the Bottom of the Well and both sides of the Gerudo Training Ground room).

For details about implementation and testing, see difficulty-mod/docs/features/71-silver-rupee-shuffle-fix.md.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
