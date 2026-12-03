---
summary: Two bomb flowers on the Lost Woods side of the Goron City rock, so Din's Fire from that side breaks it.
kind: feature
feature: 112
---
# 112. Two bomb flowers on the Lost Woods side of the rock between Goron City and Lost Woods

No setting. Two bomb flowers always grow on the wall on the Lost Woods side of the rock in Goron City, so Din's Fire from that side lights one and the blast breaks the rock. The logic is unchanged: it already counted Din's Fire as a way through that rock, and the flowers now make that true.

As first seen in Mozencaz-OotrR 9d0869f.

An earlier version put the same flowers behind a setting (`dins_fire_breaks_rock`, number 720) with a logic change. The user decided on 2 December: "separate PRs, but neither of these need settings. they're both just logic bugfixes." So the setting and the logic change are gone and the flowers are always added.

## Requested

The logic counts Din's Fire as breaking the rock between Lost Woods and Goron City (`data/logic/World/Overworld/Goron City.json`, event `GC Woods Warp Open`). In the remake it does not break the rock when cast from the Lost Woods side. Seen in the user's own game and again in a scripted run: child, from the Lost Woods side at 2.5 m and 1 m with full magic, the fire shows on screen and the rock stands, while a thrown bomb from the same spot breaks it. From the Goron City side Din's Fire does open the way, because it lights the two bomb flowers beside the rock.

The user prefers the N64 mechanism: Din's Fire lights a bomb flower and the flower's explosion breaks the rock. Where the flowers go was decided on 2 December: "add two more bomb flowers onto the wall, at the same height as the two which are already on the wall, but on the KF-side (Lost Woods side) of the boulders."

## Cause

The rock is the actor `Obj_Goron_BrokenRock_A_01`. Its damage table is the file `CrackStoneObject`, shared by 29 crackable actors, and the Fire rate in that table is 0.0, so Din's Fire does no damage to it. The two bomb flowers in `GoronCity_Child_Dynamic` and `GoronCity_Adult_Dynamic` (`Obj_BombFlower_A_03` at (15.46, 106.43, 0.93) and (14.17, 106.59, -3.77)) stand on the Goron City side. From the Lost Woods side (the player arrives at (21.70, 104.94, -2.54)) they are 7 m or more away. Read from the game data: whether range or the rock itself stops the fire is not proven.

## How it works

`lw_rock_flowers::stage`, a step in `slice::stages::STAGES` that runs in every mod build next to the Lake Hylia tree wall step, appends two `Obj_BombFlower_A_03` actors to each of `Banc/GoronCity/GoronCity_Child_Dynamic.bcett.byml.zs` and `Banc/GoronCity/GoronCity_Adult_Dynamic.bcett.byml.zs` (4 added actors, none removed or moved). It goes through `staging::edit_staged`, so the size table entries of the two grown files come from the generic staging step.

- Each added actor is a copy of one of the two bomb flowers on the Goron City side of the same map (child: hashes 7966326031307316945 and 4547230728780892731, adult: 9706505068154001370 and 7238665186396676143). The copy gets a new `Hash`, `Phive.Placement.ID` and `SRTHash`, a new x and z, the y of its source, and the source's `Rotate` mirrored across the plane of the rock. It has no `Presence` key and no `Links`, so it has no save flag and nothing waits on it.
- The hashes and `SRTHash` values are fixed constants. The step refuses when any of the new hashes is already in the map (which refuses a second patch) and when the actor to copy is missing or is not a bomb flower. A test checks the new values are unused in every banc file.
- Positions, the same in both maps: (16.68, 106.43, 0.58) and (17.97, 106.59, -4.03). Each is the source flower mirrored across the plane x = 16.07 (the x of the rock), with z set just in front of the wall.
- The flower fruit uses the explosion data `BombFruit_ExplodeBlast` (the same as a thrown bomb breaking the rock), takes Fire at rate 1.0, has a life of 1 and sets `RequestDeathIfBurned`, so Din's Fire lights it.

Fire arrows and lit Deku Sticks are not added. The logic file and the settings are as on the base commit.

## Where the flowers stand and why

1. Height: each new flower keeps the y of its source (106.43 and 106.59), as the user asked.
2. Along the wall: the rock is at x 16.07, so each source is mirrored across x = 16.07: x 16.68 for the source at 15.46 and x 17.97 for the source at 14.17.
3. In front of the wall: the wall is the mesh actor `Land_Goron_Ground_A_28`, nearly vertical there. Vertical columns of its collision mesh were scanned at the flowers' height, in 0.1 m steps in z, at x 16.7, 17.2, 17.7 and 18.2. The north wall is at z about 0.65 at x 16.7 and the south wall at about -4.1 at x 18.0. The Goron City flowers sit 0.05 to 0.1 m in front of the wall, so the new ones are about 0.07 m in front: z 0.58 and z -4.03. The adult mesh gave the same surfaces at the points scanned.
4. The tilt: the sources are tilted (`Rotate` (-1.19, -0.387, 2.282) and (1.791, 0.115, -1.468)). The new flowers use the mirror image across a plane x = const, which for this rotation order is (x, -y, -z) of the Euler angles. This is a guess (see below).
5. Clear of everything else: a test requires 0.9 m or more on the ground plane from every `Land_*` prop within 1 m of the flowers' height, and 2.5 m or more from the arrival point. The nearest prop is 1.2 m away and 1.4 m below.
6. Distances for a cast: from the 2.5 m spot the flowers are 3.2 m and 3.0 m away, from the 1 m spot 2.7 m and 3.1 m. The blast `Size` of `BombFruit_ExplodeBlast` is 4.3, a radius or a diameter, which is not known.

## Seen in the game

Scripted by a tester on the earlier branch (the same flower code behind the setting, 2 December), by actor list, flag and one screenshot, not a clip:

- Child and adult: Din's Fire from the Lost Woods side lights a new flower and breaks the rock. The flag `GoronCity_LostWood_WallCrack_Broke` went from 0 to 1 about 1.9 s after the cast.
- The flowers stay and regrow: after a blast the plant stays listed, its fruit actor goes and the plant shows the `PickFluit` state.
- Link lost no heart at 2.5 m and at most a quarter heart at 1 m (adult, hitguard off).
- After the rock breaks, the title card `SageOfFire_CityIn_CrackWall` plays.
- A thrown bomb broke the rock in the arms that were run, except the adult bomb with the flowers present, which did not break it in a 12 s window and was not rerun.

This version has not been played yet. A scripted test plan (Din's Fire at 2.5 m and 1 m as child and adult, a bomb as the alive check, against a build of the base commit) is written and queued for a tester.

## Not seen

1. How the north flower (16.68, 106.43, 0.58) looks on the wall: it was never looked at. The south flower looked right in one screenshot.
2. The tilt of both flowers. It is the mirror of the Goron City flowers' tilt, a guess. The wall on the Lost Woods side slopes one way, so the north flower's tilt is about 44 degrees off the wall normal where the source's own rotation would be about 17. The user may ask for the unmirrored rotation.
3. The surface offset is a guess within about 0.05 to 0.25 m: a flower could float a little off the wall or sink into it.
4. The adult bomb on this arm (see above).
5. The regrow time, and a second Din's Fire in the same visit.
6. A clip of any of it.

## Tested offline

- 5 tests in `lw_rock_flowers.rs`, all passed with the game files: exactly 2 added actors per map and nothing else changed (hash, `SRTHash`, position, mirrored `Rotate`, y of the source, no `Presence` or `Links`), the new hashes and `SRTHash` values unused in every banc file, a second patch refused, the flowers mirrored across the rock and clear of every prop and the arrival point, and the Goron City logic as on the base commit (a search from the Lost Woods side with only Din's Fire and the magic meter reaches Goron City, and a Bomb Bag does too, Din's Fire alone does not). The logic test also passes on the base commit's rule, since the rule is unchanged.
- The quick run: 2005 passed, 1 failed (the default build-notes count, now 31). Full workspace run with the game files: 2774 passed, 1 failed, 13 ignored: the failure was the Silver Rupee test counting actors per banc file, which now allows the two flowers in the two Goron City files and passes on its own run.

## Default output

Default output now changes, on purpose: every mod build gains the two flowers in the two banc files. Against the build of the parent commit:

- 15 seed files and spoilers (seeds 1 to 3 for default, dungeon chests, pots and crates, shops with freestanding items and Skulltulas, and songs with dungeon rewards and keysanity): identical to the base, 15 of 15. The flowers touch no logic and no placement.
- One full mod built from a preset with the time savers and 20 hearts, built from the base commit and from this change: 307 files each, 303 the same, 4 different: `GoronCity_Child_Dynamic.bcett.byml.zs`, `GoronCity_Adult_Dynamic.bcett.byml.zs`, `ResourceSizeTable.Product.111.Nin_Ounce_NVN2.rsizetable.zs` and `mod.json` (the build notes gain one line). Those are the deliberate output changes.
- `ootrr flow-loads` on the new mod finds no missing loads. The release build has no warnings.

## How to test it in the game

1. Build a mod from this branch, and a control from the base commit (the same preset).
2. Load a child save (and again an adult one) in Goron City on the Lost Woods side of the rock with Din's Fire, magic and no bombs.
3. Look at the wall on each side of the path just east of the rock, at the height of the two flowers on the Goron City side. Two new bomb flowers should grow there, one on each wall, tilted out of the wall. On the control they are not there. Note whether they float off the wall or sink into it.
4. Cast Din's Fire (it casts once per game launch in the test setup, so one cast per launch).
5. Expect a flower to blow and the rock to go, with the flag `GoronCity_LostWood_WallCrack_Broke` set. On the control the rock stands. A bomb breaks it in both cases.

## Commit message

```
Din's Fire from the Lost Woods side now breaks the rock into Goron City

The logic counts Din's Fire as a way through the rock between Lost Woods and Goron City, but a cast from the Lost Woods side does not break it in the remake. Two bomb flowers now grow on the wall on that side, in both the child and the adult map, so Din's Fire lights one and the blast breaks the rock, as on the N64. The logic is unchanged: the flowers make its assumption true.

As first seen in Mozencaz-OotrR 9d0869f.

## Cause

The rock `Obj_Goron_BrokenRock_A_01` uses the damage table `CrackStoneObject`, shared by 29 actors, whose Fire rate is 0.0. The two bomb flowers that exist beside the rock stand on the Goron City side, so Din's Fire from there opens it, but from the Lost Woods side they are 7 m or more away. The way was seen shut at 2.5 m and 1 m with a full meter, while a bomb from the same spot opened it. The logic event `GC Woods Warp Open` already counts `can_use(Dins_Fire)`, so it was wrong for that side.

## Change

- New `lw_rock_flowers` step in `slice::stages::STAGES`, next to the Lake Hylia tree wall step, so it runs in every mod build with no setting. It appends two `Obj_BombFlower_A_03` actors to `GoronCity_Child_Dynamic` and to `GoronCity_Adult_Dynamic` (4 actors in all). Each is a copy of one of the two wall flowers of that map on the Goron City side, with a fixed new hash and `SRTHash`, the source's height, its position mirrored across the rock (x 16.68, z 0.58 and x 17.97, z -4.03, set just in front of the wall surface) and its tilted `Rotate` mirrored, with no `Presence` key and no `Links`. The step refuses when one of the new hashes is already in the map, which also refuses a second patch, and when the actor to copy is missing or not a bomb flower. It goes through `edit_staged`, so the two grown files get their size table entries from the generic staging step.
- `slice/support.rs` adds one build note and the default-notes test counts 31 instead of 30. `slice/silver.rs` only lets its actor-count test expect the two new flowers in the two Goron City files. Nothing else outside the new file changes.
- Default output changes on purpose: every mod build differs from before in the two banc files, the size table and the build notes in `mod.json`. Seed files and spoilers are unchanged, because the flowers touch no logic and no placement.

## Checked

- 5 `lw_rock_flowers` tests pass: exactly 2 actors added per map and nothing else changed, the new hashes and `SRTHash` values unused in every banc file, a second patch refused, the flowers mirrored across the rock and clear of every nearby prop and of the arrival point, and the Goron City logic as it was (a search from the Lost Woods side with only Din's Fire and the magic meter reaches Goron City, which also passes without this change).
- Full workspace run with the game files: 2774 passed, 1 failed, 13 ignored. The one failure was a Silver Rupee test counting actors per banc file, which did not expect the two new flowers: it now allows them and passes on its own run (1 of 1). The default-notes test now counts 31 notes. The quick run before that, 2005 passed and 1 failed (the notes count), was fixed the same way.
- Against a build of the parent commit: 15 of 15 seed files and spoilers identical (3 seeds each for default, dungeon chests, pots and crates, shops with freestanding items and Skulltulas, songs with dungeon rewards and keysanity). A full mod built from the same preset differs in exactly 4 of 307 files: the two Goron City banc files, the size table and `mod.json`. `ootrr flow-loads` finds no missing loads. The release build has no warnings.
- Scripted in the game on an earlier version of the same flower code, behind a setting (child and adult, actor list, flag and one screenshot, no clip): Din's Fire from the Lost Woods side lit a new flower and broke the rock, the flag `GoronCity_LostWood_WallCrack_Broke` going from 0 to 1 about 1.9 s after the cast. The flowers regrow. Link lost no heart at 2.5 m and at most a quarter heart at 1 m. Not seen: how the north flower looks on the wall, the tilt of both (the mirror of the Goron City flowers' tilt, a guess), and an adult bomb thrown at the rock with the flowers present, which did not break it in a 12 s window and was not rerun. This version has not been played yet.

Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>
```
