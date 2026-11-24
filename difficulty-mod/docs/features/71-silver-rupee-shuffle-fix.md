# 71. Silver rupee shuffle: rooms no longer open on arrival

Setting: `shuffle_silver_rupees` (Dungeons page, Silver Rupees section, "Silver rupees"), unchanged. This is a fix, not a new setting.

## Request

Upstream issue #77 (title only): "Silver rupee doors are open even if you dont get all the rupees you need with random silver rupees on". No seed, room or steps were given. The task: find why, fix it with data edits only, per room, leaving the build with the shuffle off byte-identical.

## Interpretation

With the shuffle on, each of the five rooms should open only when its fifth Silver Rupee item comes out of a chest (the chest flow's `Success_Silver_<room>` entry sets the room's solved flags, see `slice/silver.rs` `credit`). Nothing in the room itself may open it, and nothing may pretend to: no "door unlocked" scene before the fifth item.

## What happens in the game (seen 24 Nov)

An investigator ran the upstream build (nightly/main c139d4e) with the shuffle on, and the first version of this fix, in the game (bridge readings, one launch each, a clip of the fifth chest):

- **Upstream: the rooms open on arrival, before any rupee is touched.** Bottom of the Well: `BottomOfTheWell_Level_Room_09_A_Clear` read 1 at the first reading after the map loaded, with the event `BottomOfTheWell_SilverToken_Unlock` requested during the load; set back to 0 and the map loaded again: 1 again. Forest Trial: `InsideGanonCastle_Dungeon_Room03_SilverRupee` read 1 right after arriving, with `InsideGanonCastle_SilverToken_Unlock_Room03` requested.
- **First fix (aba09e5):** in the Well, `Clear` stayed 0 on arrival and after five honest pickups, the shutter stayed locked (no Open prompt), the four counting flags turned on one per Silver Rupee chest, and `Clear` turned 1 exactly on the fifth (seen twice). But the "door unlocked" camera scene still played on first arrival (`GetAll` read 1) while the door stayed shut: misleading.

Cause, read from the files: each room's silver rupee counter (`Obj_silverRupeeCounter*`) is placed with five `Reference` links to the spots. The shuffle turns the five silver rupees into plain rupees with the same hashes, so the links still find five live actors and the counter starts. Its control (`ExecuteRupeeCounterControl` in `AI/Obj_silverRupeeCounter.root.ainb`, inside `Pack/AI.Global.Product.111.pack.zs`) counts only real silver rupees, finds none left, and reports `AllGet` at once; Link arrives inside the room's start areas, so this happens on arrival. `AllGet` sets the room's flag (in the Forest, Light and GTG rooms directly, in the Ice Cavern as `SilverRupeeGet`) and starts the room's unlock event request, whose finish sets the rest (Well: `GetAll` and `Clear`).

## Per room: what opens it (all from the files)

| Room | Counter (map hash, links) | Where its unlock request lives | Flag the fifth item sets | What opens the room from that flag |
|---|---|---|---|---|
| Ganon's Castle Forest Trial (room 3) | `Obj_silverRupeeCounter` 16682450164085901568, the five spots | the shared `Obj_SilverToken_Group_Prefab_a475` (element 2, triggered by its counter's `AllGet`) | `InsideGanonCastle_Dungeon_Room03_SilverRupee` | `..._Room_03_Prefab_71a7`: the shutter `DungeonSwitchShutterWithLockSet_3b94_ce1b` has `LockPlusZ` = the False output of an OR whose one input reads the flag, so the lock lifts when the flag is 1; `_233d` reads it into the room-clear step |
| Ganon's Castle Light Trial (room 14) | `Obj_silverRupeeCounter` 17875820752556747042 | shared group (a475) | `InsideGanonCastle_Dungeon_Room14_SilverRupee` | `_9b00`: shutter `_851a` `LockPlusZ` = NOT the flag (same shape) |
| Ice Cavern push block room (room 6) | `Obj_silverRupeeCounter_05` 9589276576518015200 | the room's own module `IceCavern_Level_Room_06_Prefab_ef28`, `EventRequestActor_ebe8` | `IceCavern_Room06_SilverRupeeGet` (and `IceCavern_Room06_Unlocked`) | `_c73e`: the flag creates `Area_568b`; Link in it drives `TriggerDungeonRoomStepClear` (no shutter reads the flags directly) |
| Bottom of the Well basement (room 9) | `Obj_silverRupeeCounter` 16625183292448018016 | the room's own module `BottomOfTheWell_Level_Room_10_Prefab_e580`, `EventRequestActor_98e5` | `BottomOfTheWell_Level_Room_09_A_Clear` (and `..._A_SilverRupee_GetAll`) | `_cb30`: shutter `_5a6e` `LockPlusZ` = NOT `Clear`; `_fa99` reads `Clear` into the room-clear step |
| Gerudo Training Ground slopes room (room 2) | two, 6357240931969779658 and 12823581757598790153, one per entry side (each links one of the two token sets) | the shared group (a475) and `Obj_SilverToken_FirstDemoGroup_Prefab_2b57` | `GerudoTrainingGround_Dungeon_Room02_SilverRupee` | `_08f2`: the flag drives `TriggerDungeonRoomStepClear` directly; the room's shutter `Obj_Gerudo_SwitchShutter_A_04` has both lock inputs constant false |

The unlock scenes (`InsideGanonCastle_CommonGimmick` `CounterUnlock_Room03`/`_Room14`, `IceCavern_Gimmick` `CounterUnlock`, `BottomOfTheWell_Gimmick` `CounterUnlock`, `GerudoTrainingGround_Gimmick` `GerudoTrainingGround_02_SilverToken_Unlock` and `_02From03_`) write no game data (checked by a test that walks every event of those entries): they move the camera and Link. Their request's outputs only make the counter vanish (`EventBool`) and set the bookkeeping flags (`EventFinish`: Well `GetAll` and `Clear`, Ice `Unlocked`, GTG the room flag through the groups' `GimmickClear`). So every door and room-clear step opens from the flag alone, and the fifth item, which sets that flag, opens the room by the game's own mechanism; the unlock scene does not have to run for it. The investigator saw the Well shutter's lock input flip from 1 to 0 right after the fifth chest; the door opening itself is still to be seen (see "How to test").

## The fix

Three edits per room whose spots the build swaps for rupees (`silver_rooms::swapped`), all in `slice/silver_rooms.rs` and run by the late stage "silver rupee rooms":

1. **The counter loses its links (map file).** In the room's `_Static` map, each counter whose `Reference` links are exactly one set of the room's spot hashes loses its `Links`. With no linked actor, the counter's own AI deletes it as it is created (`QueryActorGetReferenceLinkDstActorCount` into a selector whose first case is `OneShotGenericDeleteThisActor`: checked by a test on the game file; the same thing was seen in the game with our own unlinked counter in feature 50). A deleted counter never reports `AllGet`, so neither the flag nor the unlock scene can start, in every room, including the three whose unlock request is inside the shared group modules (`a475` is used by four other rooms, so it is not edited). Nothing else changes in the map: every other actor, and the `AiGroups`, are identical (tested). The plain rupees on the spots stay where they are and are still picked up as rupees.
2. **The room's own module no longer lets a counter set the flag** (the first version of this fix, kept as a second guard): the one linked `TriggerGameDataSetBoolTrue` of each cut flag gets a constant false `IsDrive`. Cut flags: Forest `..._Room03_SilverRupee`, Light `..._Room14_SilverRupee`, Ice `IceCavern_Room06_SilverRupeeGet`, Well `..._A_Clear`, GTG `..._Room02_SilverRupee`. The bookkeeping flags (Ice `Unlocked`, Well `GetAll`) keep their setters.
3. **The room's own unlock request no longer starts from a counter** (Well `EventRequestActor_98e5`, Ice `EventRequestActor_ebe8`): its `EventRequestTrigger` becomes constant false. The rooms whose request is in a shared group have no such request in their own module (the edit refuses a module where the count differs from the table's `request`).

The chest flow is unchanged: the first four items each set one spare counting flag, the fifth sets every `solved` flag of the room (the open flag and the bookkeeping flags), so after the fifth item the room is in the state vanilla leaves it in after its camera scene.

What the player sees: on arrival nothing happens (no silver rupee counter at the door, no camera); the rupees on the spots give rupees; the door stays locked (no Open prompt) until the fifth Silver Rupee item of that room is found; then it opens with A (Forest, Light, Well) or the room counts as cleared (Ice Cavern, GTG). The "door unlocked" camera no longer plays at all: the item is usually found in another room or map, where that camera would point at a door the player cannot see.

Each edit refuses a file that does not have exactly what it expects (one setter per cut flag, the expected number of counter requests, one counter per spot set), so a second patch is refused and changed game files are reported. Shuffle off: no spot is swapped, the stage writes nothing.

Existing saves: a save made on an upstream build where a room already opened on arrival keeps its open flag (it is the game's own saved state); no repair is attempted, since the player may already be past that door.

## Borrowed flags

The 20 spare counting flags (four per room, `Room.spare`) are `HavePlayedEvent.*` test and staff-credit rows of the game's own flag list (`data/flags.json`: Bool, default false, saved). Checked by tests: no file in the game's romfs except the flag list itself names any of them (every file walked, packs and `.zs` included: flows, logic, AI, event settings); no source or data file of OOTRR names them outside `silver.rs` and the flag lists; none is a cow or `flow_extra` flag. In the game the Well's four (`Test_HidingHoleCoverDisappearStrom_Disappear`, `CuccoTest`, `EventAddTest`, `EventWarpTest`) turned on one per chest and nothing else moved them.

## Tests

`cargo test -p ootrr-core silver` (23 tests of this fix, all pass with the game files):
- `silver_rooms::the_cut_unlinks_the_cut_flags_and_the_counter_request_only` (no game files): per room a synthetic graph with a counter, the setters, a counter-driven unlock request (where the room has one) and an appear request driven by something else; only the cut setters and the counter request lose their link; a counter request where none is expected is refused; a second cut is refused.
- `each_room_module_loses_only_its_cut_flag_triggers_and_its_counter_request`: the five real modules; every element and input identical except those inputs; afterwards no event request in any of them is started by a counter.
- `the_shared_group_modules_start_their_unlock_request_from_their_counter`: in `a475` and `2b57` the unlock request is started by the counter (why the counter must go), and each room has its counter either in its own module or in a shared group.
- `a_counter_with_no_link_deletes_itself_when_it_is_created`: the counter's root AI in the AI pack.
- `each_room_map_has_its_counters_linked_to_exactly_its_spots_and_unlinks_only_them`: one counter per spot set (GTG two), only their `Links` removed, `AiGroups` unchanged, a second unlink refused.
- `forest_and_light_share_one_map_edit_with_both_counters_unlinked`: the two trials share one map file; one output, two counters changed.
- `the_flag_the_fifth_item_sets_is_what_opens_each_room`: for each room the open flag reaches the shutter's `LockPlusZ` (as NOT the flag) or the room-clear step's `IsDrive`.
- `no_unlock_scene_flow_writes_game_data`: the seven unlock entries above.
- `the_room_edits_follow_the_swapped_spots_not_the_routed_chests`, `a_built_mod_unlinks_every_room_counter_and_leaves_the_shared_groups_alone` (a full build: counters unlinked, spots are rupees, no counter request left, `a475`/`2b57` not written, size entries cover the modules), `a_build_without_the_shuffle_writes_no_room_module_or_map_edit`.
- `silver::no_other_source_or_data_file_names_a_spare_flag`, and the existing ones: the chest flow sets the spare flags one by one and the solved flags on the fifth (also through the flow simulator), `flow-loads` finds no missing load, the spare flags have no reader in the game, default seeds and settings string unchanged.

Run on the branch merged with `origin/nightly` (80eb5be), 24 Nov: `silver` 24 passed (23 of this fix). `cargo test --workspace --exclude ootrr`: ootrr-core 1714 passed, 8 failed, 6 ignored; the same 8 tests fail on nightly 80eb5be itself (menu placement, potion, door, child and market logic, chest targets, seed pins, shop tiers), none touches this fix. The `ootrr` binary's tests do not compile on nightly (`pack_add_cmd.rs` misses the new `pose` field), on this branch and on nightly alike, so the upstream CI step `cargo test --release --locked -p ootrr-web -p ootrr -- stdio options_parse jobs::` fails there for both; `-p ootrr-web` alone passes (7). Default output: with the default settings and with a time-saver preset, the same seed text gives the same `.ootrr` file and a byte-identical built mod (279 and 280 files) from this branch and from nightly 80eb5be. Audit: `randomizer` and `difficulty-mod` FAIL 0 (8 old WARNs in upstream files).

## How to test in the game

Harness: a packed session plan (`tools/sessionlib.py`) with three mods built with the same time savers (`skip_intro`, `skip_cutscenes` all, `faster_chests`, `starting_hearts` 20): bug = upstream nightly with the shuffle on, fix = this branch with the shuffle on, control = this branch with the shuffle off. Bug and fix put each room's five Silver Rupee items in five plain chests outside the room (plando). By hand, for the Bottom of the Well (child, map `BottomOfTheWell`, arrive at -14.8 88.4 -7.49):

1. Arrive. Read `flag get BottomOfTheWell_Level_Room_09_A_Clear` before doing anything, and `event`. Expected: bug 1 with `BottomOfTheWell_SilverToken_Unlock` requested (the bug); fix 0, no unlock request, no `Obj_silverRupeeCounter` actor; control 0.
2. Stand at the door (-15.6 88.4 -7.49, facing -17.25 89.0 -7.49): bug shows Open; fix and control show no Open prompt.
3. Fix: pick up the rupees on the five spots: each gives rupees, the flag stays 0, no camera.
4. Fix: open the five Silver Rupee chests (Center Skulltula, Compass, Front Left Fake Wall, Right Bottom Fake Wall and Fire Keese chests): the counting flags `HavePlayedEvent.Test_HidingHoleCoverDisappearStrom_Disappear`, `CuccoTest`, `EventAddTest`, `EventWarpTest` turn on one per chest; the fifth turns `Clear` on. Go back to the door: Open is offered and the door opens; no camera on the way. Leave and come back: nothing plays.
5. The same in the Forest Trial (adult, flag `InsideGanonCastle_Dungeon_Room03_SilverRupee`, door at 45.16 102.90 58.11) and the GTG slopes room from both doors (flag `GerudoTrainingGround_Dungeon_Room02_SilverRupee`; no shutter: after the fifth item the room counts as cleared). The Light Trial and the Ice Cavern push block room: enter once on the fix build (load test).

## Played in the game (25 Nov, by script, build 025)

A tester ran the packed session plan against three mods: bug (upstream nightly, shuffle on), fix (this branch, shuffle on) and control (this branch, shuffle off). 32 of 40 tests PASS, 8 INVALID from faults in the test script (not the fix), 0 FAIL. Seen:

- **The bug, reproduced in five rooms.** On the unfixed nightly build the room's open flag reads 1 on arrival and the unlock event is requested, in the Bottom of the Well, Forest Trial, Light Trial, Ice Cavern and Gerudo Training Ground (GTG) side A.
- **The fix, same five rooms.** The flag reads 0 on arrival and on a second visit, with no unlock request and no counter.
- **The shutter's lock input** (`LockPlusZ`) reads 1 (locked) on the fix after arrival and 0 on the unfixed build, in the Well and Forest Trial; on the fix it reads 0 once the room's flags are set.
- **Honest pickups.** Collecting the five rupees in the Well and Forest Trial leaves the room shut on the fix (flag 0) and opens it with the shuffle off (control, flag 1).
- **Chests (Well).** The four counting flags fill one per Silver Rupee chest and the fifth chest sets the room open. The game kept running after the fifth Well chest (three runs).
- **Control.** With the shuffle off the rooms behave as the normal game everywhere.

Not played (test-script faults, not seen failing): GTG side B arrival; the Forest Trial and GTG chest counting; one GTG rupee spot. Not played: the door physically opening with A; the Light Trial and Ice Cavern after the fifth item. Human-only: the HUD. The camera-scene change below is by design, not a test result.

Results are kept in the tester's run log and ledger for this branch.

## Notes for the next feature

- When a randomizer swaps a placed actor's class and keeps its hash, every `Reference` link and every AI group reference to that hash still points at it. Look for the actor's counters and groups (`AiGroups` `References`) before assuming the swap is local.
- A silver rupee counter fires `AllGet` at once when its links find live actors that are not silver rupees. Removing its links makes it delete itself; that is the smallest way to silence a counter whose request lives in a shared module.
- A room's "solved" flags are not all locks: some only record that the unlock camera has played and delete its request.
- Read the flag at arrival first: in this bug the state was wrong before any input.

## MR Drafts

### Initial MR Draft
**Title:** Improved Dungeons > Silver Rupees Fix: rooms no longer open on arrival

With silver rupees shuffled, each room's silver rupee counter still pointed at the five spots, now plain rupees, so it reported "all collected" as soon as Link arrived: the door opened (and its unlock camera played) before any Silver Rupee item was found (issue #77, reproduced in the game in the Bottom of the Well and the Forest Trial). The counters lose those links and remove themselves, and the room logic no longer lets a counter set the room's flag or start the unlock scene; only the fifth Silver Rupee item opens the room. Two things go beyond the bare bug and were accepted: with the shuffle on, the "door unlocked" camera scene no longer plays (the door opens without it after the fifth item); and a save made on an affected build where a room already opened keeps that room open (no repair). Played by script on the Well, Forest Trial, Light Trial, Ice Cavern and GTG side A (arrival, revisit, rupee pickups, Well chests); not played: GTG side B, the Forest Trial and GTG chest counting, the door opening with A, the Light Trial and Ice Cavern after the fifth item; the HUD is human-only. Fixes #77. Includes #120 and #121 (nightly's own test fixes) so CI passes; those lines drop out of this diff once they merge. Data edits only, nothing changes with the setting off: outside the new `slice/silver_rooms.rs` the only hunks are one late stage in `slice/stages.rs` and one module line in `slice.rs`, which write nothing when no silver rupee spot is placed (default output checked byte for byte against nightly).

For details about implementation and testing, see difficulty-mod/docs/features/71-silver-rupee-shuffle-fix.md.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
