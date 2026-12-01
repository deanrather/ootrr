# 45. Honest minigame prizes

## Requested

A minigame's prize lines should name the item the seed really gives, in every minigame that names a prize. Extended after a play session where Dampé offered the first race and promised the Hookshot for it. Extended again: Dampé picks the race by whether the first race was won, not by a Hookshot or Longshot carried. Extended again: an ammo prize that turns into rupees for a Link without the bag is named as rupees, and the fishing lines no longer ask for a size the build does not check. Extended again after a play session where a Piece of Heart rose from Dampé's hole and he then handed over a Purple Rupee: the item that rises at the digging tour's big win is the one Dampé names. Extended again: the characters and signs outside the minigames that say what a spot holds (the Goron City pot hider, the theater elder, Sheik in the adult Market, the Kokiri at the passage and the sword trial sign, Mido's chest sign, the password scrub, Darunia after his dance and Medigoron) name the item the seed really placed there.

## Decisions

- 30 Nov 06:56 (user): the Bean Merchant is not part of this sweep. His lines (PR 171) stay as they are.
- 26 Nov: Dampé offers the first race once and the second race every other time, decided by the first race won, not by the Hookshot carried.
- 28 Nov: when an ammo prize (bombs, arrows, seeds) turns into rupees because Link lacks the bag, the host's text names what is really given, not the ammo.
- 28 Nov: the fishing 50 cm and 60 cm lines follow the seed's settings.

## Setting

`prize_text`, number 620, "Honest Minigame Prizes", World group, Hints page. Off by default. It was number 160 until nightly gave 160 to another setting.

## How it works

One text stage ("minigame prize text") rewrites English message labels only when the setting is on. A line is left alone while its location holds the vanilla prize, except where this document says it is always rewritten (lines that state a size, the fishing pond's lines and Dampé's second-race lines). One flow edit (`prize_text::patch_race` on `MiniGame_DampeRace`) applies whenever the setting is on, in every language and also when the prizes stay vanilla. A second kind of flow edit (`prize_ammo`) applies only where ammo is a prize.

| Game | Location read | Labels | Skipped when the location holds |
|---|---|---|---|
| Talon's Cucco game | `LLR Talons Chickens` | `Talk_09_2`, `Talk_28`, `Talk_29`, `Talk_30` | Bottle with Milk |
| Dampé, first race | `Graveyard Dampe Race Hookshot Chest` | `Talk_03`, `Talk_10`, `Talk_14` to `Talk_17`, `Talk_22`, `Talk_55`, `Talk_58` | Progressive Hookshot |
| Dampé, second race | none: its chests always hold rupees | `Talk_42`, `Talk_49` (last box only) | never |

`Talk_09_2` is Talon's cheer at the first win's hand over. His pitch (`Talk_29`) is said again after the first win, when winning gives Lon Lon milk, so the new line names the prize for the first win and then the milk. `Talk_58` (Dampé on leaving the tomb) mentions the Hookshot only on the condition that Link has one. `Talk_22` is his call after Link declines.

The second race has no Heart Piece chest any more (the one-race change lays that item at the goal) and its chests always hold their rupees, so the "heart-shaped stone" promise becomes a promise of some rupees.

Leading voice and animation codes are kept. Sound codes in the middle of `Talk_03` are replaced by the leading ones.

The other games are a table in `prize_games.rs`: for each message file, the location or locations read, the item that leaves the game's own lines in place, and the new line for each label (the list under "Every minigame and prize-giving challenge"). A line is rewritten when the location holds something else. Where the game's line states a size ("holds 30 bombs", "up to 500 rupees", "a bigger Deku-seed bag" at the Market gallery), it is rewritten whatever the location holds, because a shuffled item may not be that size.

Lines rewritten this way keep the leading voice code on every box and the leading animation and text-size codes on the first box only. Codes in the middle of a line are dropped, apart from the pauses and name colours the new line writes itself. Wording is English only.

## An ammo prize for a Link without the bag

The randomizer never hands bombs, arrows or Deku seeds to a Link who has not got a bag for them: he gets a Blue Rupee and 5 rupees more (`progressive::NO_BAG`, `NO_BAG_EXTRA`). Minigame and NPC hand-overs do this (`progressive::ammo_guard`), and so do Dampé's race chest and the Training Ground's final chest (`progressive::guard`) and the treasure chest game (`progressive::guard_entry`). Each asks `GameDataActor.EventQueryCheckIsGet` for the small, medium and large bag of that ammo. Bombchus are not converted.

With the setting on and one of those ammo items at a prize:

- every label that names it gets a second version, `<label>_OOTRR_Short<n>`, that says "10 rupees" in its place;
- every flow event that says the label is replaced by the same bag questions the hand-over asks. With a bag it says the label, without one the second version;
- a line that names two prizes (horseback archery `Talk_16`, the only one) asks about each kind of bag and has up to three second versions. The 1,000-point prize is handed over before the 1,500-point one, so when the first brings the bag the second's ammo needs (a Bomb Bag, or a Bow or Slingshot with its starting bag, any tier), the line does not ask for that bag and keeps the ammo's name. `Talk_17` and `Talk_07_3` name only the second prize and still ask;
- the other languages get the second labels too, holding a copy of the game's own line, because the flow edit is the same for every language.

A seed with no ammo at a prize gets no second label and no such flow edit.

| Message file | Flow file | Labels that can name ammo |
|---|---|---|
| `Npc_Hylia_067_Shop_Child` | `MiniGame_BombchuBowling` | `Talk_05`, `06`, `22`, `30`, `31`, `36`, `37`, `72`, `73`, `74` |
| `Npc_Hylia_019_Shop_Child` | `MiniGame_HitTarget` | `Talk_04`, `23` |
| `Npc_Hylia_019_Shop_Adult` | `MiniGame_HitTarget` | `Talk_04`, `05` |
| `Npc_Hylia_022_Shop_Child` | `MiniGame_SequentialChoiceTreasure` | `Talk_04` |
| `Npc_Gerudo_008` | `Minigame_HorsebackArchery` | `Talk_07_3`, `16`, `17` |
| `MiniGame_Fishing` | `MiniGame_Fishing` | `Talk_153`, `154` |
| `MiniGame_Diving` | `MiniGame_Diving` | `Talk_08`, `14`, `16`, `18`, `21`, `57`, `64`, `67` |
| `Npc_Hylia_048_BottleShop` | `Npc_Hylia_048_BottleShop` | `Talk_63` |
| `Npc_Hylia_049_Child` | `Minigame_CatchCucco` | `Talk_07`, `12`, `21` |
| `Npc_Goron_006_Child` | `Npc_Goron_006_Child` | `Talk_06` |
| `SageOfFire` | `SageOfFire` | `Talk_0028_2` |
| `Npc_Goron_DaruniaJr_Adult` | `Npc_Goron_DaruniaJr_Adult` | `Talk_0027` |
| `Npc_Hylia_Dampe_001` | `Npc_Hylia_Dampe_001`, `Npc_Hylia_Dampe_001.110` | `Talk_26` |
| `Npc_Hylia_029` | `Npc_Hylia_029` | `Talk_12`, `13`, `15`, `16` |
| `Npc_Hylia_028` | `Npc_Hylia_028` | `Talk_02`, `03`, `11`, `14` |
| `Npc_Hylia_027` | `Npc_Hylia_027` | `Talk_05`, `06`, `14` |
| `Npc_Hylia_026` | `Npc_Hylia_026` | `Talk_06`, `09`, `14` |
| `Npc_Gerudo_004` | `Npc_Gerudo_004` | `Talk_15`, `22`, `24` |
| `Npc_Gerudo_009` | `Npc_Gerudo_009` | `Talk_09`, `10` |
| `Npc_Hylia_Talon_Child` | `Minigame_FindOutCucco` | `Talk_09_2`, `29`, `30` |
| `Npc_Hylia_Dampe_002` | `MiniGame_DampeRace` | `Talk_03`, `10`, `17` |

The frogs' bug game (`ZR Frogs Bug Game`, `Talk_19`) differs in the amount: without the bag its hand-over gives a Blue Rupee alone, so its second label says "5 rupees". That call also returns without a payout (a lost game, a known song), so no extra rupees follow it. A test holds this against the staged flow.

## The fishing pond with any fish

Every build lets any fish win the pond's prize (`qol::fishing`, always on). With the setting on and that change in the build (`any_fish`), the lines the pond can still say that ask for a big fish are reworded, also when the prizes stay vanilla:

| Label | Change |
|---|---|
| `Talk_01`, `01_2`, `51`, `129`, `129_2` | "a big enough fish" becomes "any fish" |
| `Talk_144` | "It's seriously huge!" becomes "That's a fine catch!" |
| `Talk_145` | "a BIG fish" becomes "a fish" |
| `Talk_152` | a new line: any fish wins a prize (it said bigger fish, fancier prize) |
| `Talk_153`, `154` | a new pitch: any fish wins, followed by the prize's name (the heart-shaped or golden prize while the vanilla one is there) |

`Talk_145_2` ("You get a BIG prize!") speaks of the prize, not the fish, and stays. The lines about the record and a fish's size stay. The sinking lure is still banned and taken away (`Talk_36`, `200`), which says nothing about winning. The size lines the pond can no longer say with every size check at 0 (`Talk_140`, `143`, `164`, `165`, `176`, `177`, `195` to `199`) are not edited. Without `any_fish` the two pitches keep 50 cm and 60 cm, with the prize's name.

## What Dampé digs up

At the digging tour's big win the item rises out of the hole before Dampé names it. In a build with another item there, the Piece of Heart still rose and Dampé then handed over the other item (hands-on, 28 Nov, a Purple Rupee at the tour). With the setting on, the hole shows the item the seed places there.

What can rise is fixed by Dampé's own files. His flow event `Event82` asks his AI command `EventMiniGameDiggingHoleAdventActor` for `ActorName="Obj_Heart_Piece"`. In `AI/Npc_Hylia_Dampe_001.event.root.ainb` that command is a string switch with seven cases (the five rupee pickups, `Dm_Obj_Graveyard_Rock_A_01` and `Obj_Heart_Piece`) and a default case that does nothing. Each case wakes one slot of Dampé's actor holder (`Component/ActorHolderParam/Npc_Hylia_Dampe_001...`). The `Obj_Heart_Piece` case wakes the `HeartPiece` slot, which holds `Obj_Heart_Piece_Digging_Hole`, a Piece of Heart pickup that plays the rising animation `Act_Dig`. The slot is never released into the world: `Event301` (`EventMiniGameDiggingHoleRequestDeleteHeartPiece`) deletes it 15 frames after the item get starts. Any other actor name falls to the default case, so a flow edit alone can only show a rupee, the rock, the Piece of Heart or nothing, and the five rupee cases release a real rupee Link can collect.

So the build points the `HeartPiece` slot at another actor and leaves the AI file alone. One pack holds the holder file (`Npc_Hylia_Dampe_001`). `Npc_Hylia_Dampe_002` names it through the actor file it inherits but does not ship it.

| The prize | What rises | How |
|---|---|---|
| A Piece of Heart (any of its three names) | the Piece of Heart | nothing changes |
| An item with a pickup the game ships (rupees, hearts, Heart Container, shields, tunics, Fire Arrows, bombs, arrows, seeds, nuts, a stick, five Bombchus, Gold Skulltula Token, large magic jar, fairy, scrub seed) | that pickup, for example `Obj_Rupee_Purple` | the slot holds the shipped pickup |
| An item the build can make a pickup pack for (songs as the harp, the Ocarina, swords, bags, upgrades, bottles, medallions and stones, dungeon keys, maps and compasses, and the rest of the 103 such items) | `Obj_DampeDigPrize`, a pickup pack this build adds for the item | `slice::seed_packs` builds the pack with its three actor rows and size table entries, as it does for a key item in a pot, and the slot holds it |
| An Ice Trap | the item it is disguised as | the trap's disguise is the item the build sees at the tour |
| Bombs, arrows or Deku seeds while Link has no bag for them | nothing | the flow asks for the bags, as the hand-over does, and skips `Event82` without one |
| An item with no pickup (masks, trade items, Milk, the Treasure Chest Game's key, the Scarecrow's Song, the Thieves' Hideout keys, shop-only items, an item for another world) | nothing | `Event291` goes straight to the event after `Event82` |

An upgrade shows its first tier (the Hookshot for a Progressive Hookshot), since Dampé's line names the upgrade and not a tier. A tier the build fixes for the spot is shown instead. The built pickup pack is pressed with A, never picked up by touch. Most shipped pickups (rupees, hearts, ammo and the like) are picked up by touch, as is the vanilla Piece of Heart in the same slot. In the scene Link stands about 2.4 m from the soil and the game deletes the slot's actor 15 frames into the item get, so it is not expected to reach him, but that has not been seen in the game.

`prize_dig` holds the rules. `seed_packs::need` asks it for the pack, and the late stage writes the holder edit to Dampé's pack and, where needed, the flow edit to both Dampé flows (`Npc_Hylia_Dampe_001` and `.110`). It merges with the ammo stage's edit of the same flows. The build report names what rises.

## What stands on a counter before it is given

With the setting on, the two counters that show a prize before Link has it show the item the seed places there. A display is left as the game has it when its spot is not shuffled, holds its vanilla item, or holds an item of another world. Nothing in this section has been seen in the game.

| Counter | Location | The game shows | With the setting on |
|---|---|---|---|
| Talon's table at Lon Lon Ranch | `LLR Talons Chickens` | `Item_OrnamentalBottle_Milk` (`HyruleField_Child_Static`, 11457557478267217151, named `LonLon_Milk`) | `Obj_TalonPrize` until the first win, the milk after |
| Market Potion Shop counter | `Market Potion Shop Free Bottle` | `Weapon_Bottle` (`Market_Child_Dynamic`, 6177505292770218128) until the keeper's scene takes it | `Obj_PotionShopPrize`, taken by the same scene |

`prize_show` builds both, after the shelves. Each new actor is the milk bottle's actor file with the prize's model, in its own pack with its own rows in the two actor tables and its own size table entries. The model is the one the dig shows (`prize_dig::show`), else the item's own or its shop model. A song is the harp, in its song's colour when that setting is on. An Ice Trap shows its disguise. The height is the counter's top minus the model's lowest point, and both tops (151.70 and 101.08) are computed from the standing bottle's size, not measured.

1. Talon's table: the placement keeps its hash and its name `LonLon_Milk`, so Talon's links and `EventMemberRef` still point at it. `Event340` of `Minigame_FindOutCucco`, which turns the camera to the bottle by class name, names `Obj_TalonPrize`. The display is present while the game's own flag `IsClear_Minigame_FindOutCucco` is false. A second milk placement (new hash, no name) is present while it is true, because later wins give milk. No path of the flow reaches `Event340` once the flag is true, so the camera never looks for a display that is gone. No saved flag is added.
2. Potion shop: the placement keeps its Presence (`Npc_Hylia_020_Shop_Item_Bottle_Present`, negated). In the keeper's scene `Event133` takes the bottle's actor offstage and waits for it, then sets that flag. The flow's actor is renamed to `Obj_PotionShopPrize`, which carries the event performer of `Item_Ocarina_Fairy`, an actor the game itself takes offstage this way (the milk bottle has none).

Note: if the game does not let `Obj_PotionShopPrize` perform `Event133`, the keeper's scene freezes, since the event waits for its end. That is read from the files and not proven either way.

These two are not the only places the game shows an item before giving it. A search of the 167 map files and 914 flows found six more: the Lost Woods target's bullet bag scene, Lake Hylia's Fire Arrows (unproven), the moat's Ocarina of Time, Zelda's letter in her hand (probable), the Sapphire in Jabu-Jabu's Belly (a story prop) and the Treasure Chest Game's Lens of Truth previews. They keep the game's item. So do five hidden held-item slots of people (Anju, Malon, Darunia's son, King Zora and the Bombchu salesman), which only the game can show to be visible or not.

### Limits of the two displays

- An upgrade shows its first tier, although Link may get a later one. A placed actor cannot ask what Link owns.
- Bombs, arrows or Deku seeds are shown also to a Link without the bag, who then gets 10 rupees. The dig hides them in that case, and a counter cannot.
- Multiworld: an item of another world keeps the vanilla display, and the build report says it was skipped. No test covers this.
- A long item (the Megaton Hammer, the Bow, the Hookshot) may hang over the counter's edge.
- Whether Talon's table changes at the first win or only when the map next loads is not known. A save that already won shows milk.
- Talon's placement links to the display as a `Reference`. After the first win that actor is absent. What the link is read for is not known.

## Which race Dampé offers

The first race is won once its chest is opened. The check is `IsTreasureBoxOpen.16041366920820397198`, the saved open flag of the chest at `Graveyard Dampe Race Hookshot Chest`.

| First chest | Pitch, balloon and race |
|---|---|
| Not opened | First race, also with a Hookshot or Longshot carried |
| Opened | Second race, whatever the chest held, with or without a Hookshot |

A first race that is won but whose chest is left closed counts as not won, so the chest stays collectable.

Eleven switches that read the pouch or `EventQueryCheckIsGet` for `Item_Hookshot` now read the chest flag and keep their branches:

| Events | Where |
|---|---|
| 74, 75 | talk: which pitch |
| 39 | reply after declining |
| 165, 167 | balloon when Link is near |
| 424 | line after accepting |
| 90 | race start: first or timed race |
| 95, 108 | hiding the timer display at the goal and on a failed race |
| 422, 423 | clear count and best time |

The randomizer already points events 90 and 422 at this flag when it edits the first chest (`special::open_gate`), so the pitch now agrees with the run.

Flags not used: `Minigame_DampeRace_TreasureBoxState` and `HavePlayedEvent.MiniGame_DampeRace_OpenGoalTBox` are reset at every talk. `MiniGame_DampeRace_ClearCount` counts second-race finishes. `HaveTalked_Special.MiniGame_DampeRace_HookShot_Event63` is set before the chest is opened.

`Talk_06` ("how's the Hookshot treatin' ya?") is a greeting on the way to the second race pitch. With the setting on it is said only while a Hookshot or Longshot is carried. Otherwise the pitch continues without it.

The one-race change (`qol/dampe_race.rs`) edits another event of the same flow, so the two combine in either state. The grave logic graph `UnderTheGrave` is not edited.

## Characters and signs outside the minigames

`prize_lines.rs` rewrites the lines of characters and signs that state what a spot holds. Each row is read when the location holds something other than its vanilla item, and the new box is a new box (`|`) where the old text had one. English archives only, as the other lines of this setting. Leading voice and animation codes are kept on every row (tested).

| Who | Location read | Labels | Names the item |
|---|---|---|---|
| Goron City pot hider (`Npc_Goron_004_Child`) | `GC Darunia Pot 3`, with pots shuffled | `Talk_04`, `Talk_52`, `Near_03` | `Talk_04` and `Talk_52`, ammo named |
| Theater elder, Skull Mask (`SubEvent_ForestStage`) | `Deku Theater Skull Mask` | `Talk_01` | yes |
| Theater elder, Mask of Truth | `Deku Theater Mask of Truth` | `Talk_02` | yes |
| Kokiri at the passage (`Npc_Kokiri_006_Child`) | `KF Kokiri Sword Chest` | `Talk_21`, `Talk_21_2`, `Talk_23`, `Talk_24`, `Talk_75` | `Talk_21_2` |
| Sword trial sign (`SignboardWood`) | `KF Kokiri Sword Chest` | `KokiriForest_014` | yes, "something useful" for ammo |
| Mido's chest sign (`SignboardWood`) | the four `KF Midos ...` chests | `KokiriForest_021` | every chest's item, each name once, kept when every moved item is a rupee |
| Password scrub (`Enemy_Event`) | `HF Deku Scrub Grotto` | `Enemy_Scrub_Business_Secret_07`, `_10`, `_11` | yes, "something useful" for ammo |
| Darunia after his dance (`Get_StoneOfFire`) | `GC Darunias Joy` | `DodongoCavernOpne_Talk_01` | yes |
| Medigoron (`Npc_Goron_Medigoron_Adult`) | `GC Medigoron` | `Talk_01`, `Talk_02`, `Talk_03`, `Talk_06`, `Talk_07`, `Talk_09`, `Talk_17`, `Talk_18` | all but `Talk_06` and `Talk_07`, "something useful" for ammo |
| Sheik, adult Market (`Npc_Hylia_Sheik_Adult`) | `Graveyard Dampe Race Hookshot Chest` | `Talk_00` to `Talk_03` | no (neutral) |

Kokiri `Talk_23`, `Talk_24` and `Talk_75` are said once Link has a sword and `Talk_75` while he has none. They spoke of "the sword that was hidden back there". They now speak of "the sword you found" and "a sword", which is true wherever the sword came from. Medigoron's `Talk_06` ("Let the world witness my masterwork!") is said at a sale and becomes "Let the world witness your purchase!".

Sheik's lines are exact text swaps, so the Light Arrows box the misc hint adds survives (tested). With the Dampé race chest holding another item they no longer name Kakariko Village. The one that said the tool lies hidden elsewhere now says "where it lies hidden now, I cannot say", which stays true when another Kakariko spot holds the Hookshot.

Mido's sign lists all four chests, up to three boxes with long dungeon item names. Default taken, for the user to decide: the shorter "Help yourself to what's in the treasure chests."

Ammo (bombs, arrows, seeds) at a spot whose flow asks for the bag (the theater elder, the passage Kokiri, Darunia) says "10 rupees" when Link has no bag, through the same second labels as the minigames (`prize_ammo`, tested in the flows and in all languages). Signs, the scrub and Medigoron do not ask, and say "something useful". Whether Medigoron's and the scrub's sales turn ammo into rupees was not checked.

Each row has its own test (`prize_lines`), and one build test builds a seed with 20 rupees in the Goron City pot, with the setting on and off. Width rule: 3 lines of 46 characters, Sheik 54 (his untouched lines are already that wide).

The Goron's other labels are left as they are. `Near_04`, `Talk_50` and `Talk_51` name no item. The rest are general tips about Deku sticks that stay true whatever the pot holds. The Bean Merchant is left alone (Decisions).

Tests added for this table: an Ice Trap at every spot it reads that can hold one (the pot and Mido's four chests among them) never reaches a line, because `frost::prepare` swaps in the disguise first. The test found that the pot hider named the stand-in rupee the prepared seed holds in the pot while the pot drops the disguise. `prize_lines::disguise` now reads the disguise from the seed's drop and ground names, so the pot hider names what the pot shows. Without `prepare` the lines name a single rupee, not the disguise, and the test compares the two. A progressive item is named as the progressive item. Archives in other languages keep every label of the table.

## Known limits

- The new lines of "Characters and signs outside the minigames" have not been seen in the game.
- The new lines of that section are English only. In the other languages the Goron still names the stick, Sheik still names Kakariko Village, and so on. Only the ammo labels exist in every language.
- A progressive item is named by its progressive name ("a Progressive Hookshot"), never by the tier Link gets.
- The Goron City pot hider's scene looks at the actor `Obj_DekuStick` (the camera turns to the drop, and `Event87` waits for nothing, but actor 7 binds with `EventMemberCreateMethod` 2). With another item in the pot the scene could freeze. Pot shuffle alone has that exposure, with the setting off too. Not seen in the game.
- With the setting off, Dampé still picks the talk by the pouch.
- The Skulltula children's follow-up tips are replaced by three short remarks when the 10-token reward is not a wallet.
- Not changed: Dampé's `Talk_05` (it speaks of the Hookshot only "as long as you have" one) and the general "treasure" lines.
- `Talk_50` and `Talk_44` (later second-race pitches) say "my treasure" is already won.
- The bag is asked about when the line is said. A line that can be said after the prize was claimed (the Skulltula House children, the rolling Goron, Darunia's son, the Training Ground man and gatekeeper, and Talon's pitch said again after a first win) names the ammo to a Link who got 10 rupees and found the bag later.
- Archery with the bag at 1,000 points and its ammo at 1,500: that the hand-over's own bag question already sees the bag just given has not been seen in the game.
- A line that names ammo can break between the number and the name ("5" at the end of one line, "Bombs" on the next).
- A line names ammo by the item's name ("10 bombs", "30 arrows"). The bundle handed over can hold fewer: the item table marks those counts approximate.
- The frogs' bug game gives a Blue Rupee (5 rupees) for ammo without its bag. Read in the build's flows, not seen in the game.
- Diving `Talk_30_2` ("you've more than earned the right to carry one of these") and Anju's `Talk_28` ("Pretty, isn't it? Handle it with care now!") are the game's own remarks at the hand-over. They name no item, and can read oddly with some.
- English only.
- With the frog character hint also on, this setting's `Talk_19` is the one used; both name the same item.
- An Ice Trap is named as the disguise the game's other item names give it.
- Default taken, for the user to decide: Dampé's hole shows nothing for bombs, arrows or seeds while Link has no bag for them, and nothing for an item with no pickup. Each of the hole's seven names either shows another prize or releases a real rupee Link could pick up as well as his 10 rupees, so nothing is the only honest choice without editing Dampé's AI file.
- Only the Piece of Heart plays the rising animation (`Act_Dig`, set on `Obj_Heart_Piece_Digging_Hole` alone). Other pickups are woken at the bottom of the hole (the dig point raised by 0.05 m). The built pack turns in place on its spin layer. In the game a shipped Purple Rupee and a built Boomerang pickup were both seen above the mound, the boomerang small and dark at night; no other pickup has been seen there.
- Most shipped pickups are picked up by touch. If Link reached one during the scene he would collect it as well as the item get. Not expected (he stands about 2.4 m away and it is deleted 15 frames into the get), not seen in the game.
- The fairy (Fairy Drop) is a live fairy pickup and may drift out of the hole before the item get deletes it.
- `Obj_DampeDigPrize` is a real pickup of the item, pressed with A. The game deletes it 15 frames into the item get, as it deletes the Piece of Heart. In the game it left the actor list at the item get. Walking over the hole afterwards has not been tried.
- A dungeon item's `Obj_DampeDigPrize` does not take the steps the build keys on dungeon pack names (`Obj_OOTRR_`: its own name text, a pouch row that pushes nothing, its own pouch identity), because its name text is written only for those names. It shows the dungeon item's model. Its pouch row is the dungeon item's generic actor (for a small key, `Item_Dungeon_SmallKey`, read from the build), so what collecting it would give is not known. The press and the delete are there to keep it from being collected.
- A song's `Obj_DampeDigPrize` takes its song's harp colour with harp colours on, like the song pickups (`seed_packs::song_packs` finds the song by the item the pack carries, not only by an `Obj_Melody_` name).
- An upgrade shows its first tier, whatever tier Link gets.

## Lines left alone that use the old prize's words

A test reads every message file this setting rewrites and looks, in each label it does not rewrite, for the words of the old prize and of what it does (the word list is in `prize_text.rs`). Each hit is either rewritten or on the test's allow list with a reason, and the test fails on a new hit and on an allowed line that no longer matches.

## Every minigame and prize-giving challenge

Found by reading all English message files and the event flows that use them. "Names it" means a line says what the prize is; the labels are the lines to rewrite.

| Game (message file) | Location | Names it, and what it says today | Labels |
|---|---|---|---|
| Talon's Cucco game | `LLR Talons Chickens` | Lon Lon milk, a free bottle | done |
| Dampé's race, first and second | the first race chest; none for the second | the Hookshot, a heart-shaped stone | done |
| Bombchu Bowling, Bombchu round (`Npc_Hylia_067_Shop_Child`) | `Market Bombchu Bowling Bombchus` | Bombchus | `Talk_37`, `Talk_36`, `Talk_73` |
| Bombchu Bowling, bomb bag round | `Market Bombchu Bowling First Prize` | a bag of 30 or 40 bombs | `Talk_06`, `Talk_22`, `Talk_31`, `Talk_74` |
| Bombchu Bowling, heart round | `Market Bombchu Bowling Second Prize` | a Piece of Heart | `Talk_05`, `Talk_30`, `Talk_72` |
| Market shooting gallery (`Npc_Hylia_019_Shop_Child`) | `Market Shooting Gallery Reward` | a bigger Deku-seed bag | `Talk_04`, `Talk_23` |
| Kakariko shooting gallery (`Npc_Hylia_019_Shop_Adult`) | `Kak Shooting Gallery Reward` | a bigger quiver | `Talk_04`, `Talk_05` |
| Treasure chest game (`Npc_Hylia_022_Shop_Child`) | `Market Treasure Chest Game Reward` | a one-time Piece of Heart | `Talk_04` |
| Horseback archery (`Npc_Gerudo_008`) | `GF HBA 1000 Points`, `GF HBA 1500 Points` | a Piece of Heart, a bigger quiver | `Talk_16` (both), `Talk_17`, `Talk_07_3` |
| Fishing, child (`MiniGame_Fishing`) | `LH Child Fishing` | a heart-shaped prize | `Talk_153` |
| Fishing, adult | `LH Adult Fishing` | a golden prize | `Talk_154` |
| Frogs' bug game (`MiniGame_FrogTenors`) | `ZR Frogs Bug Game` | a Piece of Heart | `Talk_19` |
| Zora diving game (`MiniGame_Diving`) | `ZD Diving Minigame` | the lesson in diving deep before the win; "With this scale", "a silver scale" after it | `Talk_67`, `Talk_08`, `Talk_14`, `Talk_16`, `Talk_18`, `Talk_21`, `Talk_57`, `Talk_64`, `Talk_39`, `Talk_49`, `Talk_69` |
| Big Poe collection (`Npc_Hylia_048_BottleShop`) | `Market 5 Big Poes` | "something that's useful for catching poes" | `Talk_63` |
| Anju's cuccos, child (`Npc_Hylia_049_Child`) | `Kak Anju as Child` | an empty bottle | `Talk_07`, `Talk_12`, `Talk_21` |
| Rolling Goron, child (`Npc_Goron_006_Child`) | `GC Rolling Goron as Child` | a bigger bomb bag, after the prize | `Talk_06` |
| Rolling Goron, adult (`SageOfFire`, `Npc_Goron_DaruniaJr_Adult`) | `GC Rolling Goron as Adult` | the Goron Tunic | `Talk_0028_2`; `Talk_0003`, `Talk_0027` to `Talk_0032` |
| Dampé's digging tour (`Npc_Hylia_Dampe_001`) | `Graveyard Dampe Gravedigging Tour` | "the shiny rock" | `Talk_26` |
| Skulltula house, 10 and 30 tokens (`Npc_Hylia_029`) | `Kak 10 Gold Skulltula Reward`, `Kak 30 Gold Skulltula Reward` | a wallet holding 500 or 1,000 | `Talk_12`, `Talk_13`, `Talk_15`, `Talk_16` |
| Skulltula house, 20 tokens (`Npc_Hylia_028`) | `Kak 20 Gold Skulltula Reward` | the Echo Gem | `Talk_01`, `Talk_02`, `Talk_03`, `Talk_08` to `Talk_11`, `Talk_14` |
| Skulltula house, 30 tokens (`Npc_Hylia_027`) | `Kak 30 Gold Skulltula Reward` | the wallet | `Talk_05`, `Talk_06`, `Talk_14` |
| Skulltula house, 40 tokens (`Npc_Hylia_026`) | `Kak 40 Gold Skulltula Reward` | Bombchus | `Talk_05`, `Talk_06`, `Talk_09`, `Talk_14` |
| Gerudo Training Ground, talk after clearing it (`Npc_Gerudo_009`) | `Gerudo Training Ground Maze Path Final Chest` | ice arrows | `Talk_09`, `Talk_10`, `Talk_12` |
| Gerudo Training Ground, gatekeeper (`Npc_Gerudo_004`) | `Gerudo Training Ground Maze Path Final Chest` | ice arrows | `Talk_15`, `Talk_22`, `Talk_24` |

Prize-giving challenges that name no prize, so nothing changes: lost dog, Ocarina memory game, target in the woods, Lake Hylia lab dive, the man on the roof, the frogs' song rounds, the Big Poe shop's 1,000-point gold rupee (never shuffled), Skulltula house 50 and 100 tokens, the father's own lines, the rolling Goron before the prize, shooting gallery repeat rupee awards (true as written), Ingo's horse race (the prize is Epona, not shuffled), Malon's obstacle race (the prize is the cow, not shuffled), the running man's race.

## Tested

The lines of characters and signs outside the minigames and the tests of the displays, on the commit that adds them (base nightly a873ca20):

- `cargo test -p ootrr-core prize_` with the game files: 77 passed on the first commit of this step, 13 `prize_lines` tests passed after the four added lines. Each row has its own test: the lines change, fit 3 lines of 46 characters (Sheik 54), keep their leading codes, name the item only where the table says so, and every other label of the file is unchanged. A seed with the item at home changes nothing. The Medigoron price code and the Kokiri `{3.0:000000}` voice code in `Talk_24` are kept (tested).
- Taken out alone or in groups, these make tests fail (each test names its mutation): the line table rows for the pot hider, Skull Mask, Mask of Truth, Kokiri, the sign, the scrub, Darunia and Medigoron (one test each, the Skull Mask and Mask of Truth in separate runs), Sheik's swaps (2 tests), Mido's sign (1), the call to the stage in `prize_text.rs` and the bag questions in `prize_ammo.rs` together (11 `prize_lines` tests, the ammo test among them, run in one batch so the two are not told apart), and the setting-off return (2). In `prize_show`, the performer copy (the potion test), the member removal (the potion test), the pack size entry, the file size entry and the grow of a changed flow (the two tests each).
- Workspace tests with the game files: 2693 passed, 0 failed, 13 ignored.
- Default output identical to nightly a873ca20 (301 files) and 9 of 9 seeds (3 each for default settings, dungeon chests and pots). These compare builds with the setting off, so they show that the setting off changes nothing, not that the new lines are right.
- Build tests: a plando with the Lens of Truth, Boomerang, Hover Boots, Iron Boots, Megaton Hammer, Fire Arrows, Ice Arrows, Mirror Shield and Goron Tunic at the nine spots builds with the setting on and off, and `flow-loads` finds no missing call.
- 10 seeds built with the setting on, pots shuffled, Kokiri Sword shuffled and merchants shuffled: no build failed and `flow-loads` finds no missing call in any.
- Not seen in the game: any of the new lines, and the Goron City pot with another item in it.

The two counter displays, on nightly a873ca20:

- `cargo test -p ootrr-core prize_show` with the game files: 7 tests. One seed with the Lens of Truth at Talon's and one with 20 rupees at the potion shop are each built twice, with the setting on and off. 193 items build a display at Talon's and 99 at the potion shop, none without a model.
- Each of these, taken out alone, makes the tests fail: the call in `slice/edit.rs` (3 fail, both counters still show the vanilla prize), the presence flag on Talon's display (1 fails, no milk afterwards), the rename of the flow's actor (2 fail, the scene takes `Weapon_Bottle`).
- 10 seeds built with the setting on, `shuffle_rewards` supported and `shuffle_potion_shop` on: no build failed, `flow-loads` finds no missing call in any. Both displays are built in all 10.
- Workspace tests with the game files: 2680 passed, 0 failed, 13 ignored. Default output identical to nightly (301 files), and 9 of 9 seeds (3 each for default settings, dungeon chests, and pots). The default settings string and the pins are unchanged.
- Not seen in the game: both displays, the keeper's scene and Talon's camera.

The rest of the feature, on earlier bases:

- `cargo test -p ootrr-core prize_dig` with the game files: 12 passed. Dampé's holder has the seven slots the hole's command names, the edit moves only the `HeartPiece` slot and no other file of the pack, and a second edit is refused. Of the items the tour can hold (and every dungeon item), 3 Pieces of Heart keep the Piece of Heart, 32 show a shipped pickup whose pack and actor row the game has, 103 build a pressed pickup pack on an item with an actor row, and 55 show nothing (the list is pinned in the test). An Ice Trap shows its disguise (Ice Arrows in the test seed), an item for another world shows nothing, an upgrade its first tier or the fixed one. In both Dampé flows, for bombs, arrows and seeds, the scene reaches `Event82` with any bag of that ammo and skips it without one. The ammo stage and this stage write one file each and combine on the same flows.
- The same filter's build test: a generated seed with the tour's item swapped for a chest's (Small Key (Bottom of the Well) in that seed), setting on, writes Dampé's pack with the slot on `Obj_DampeDigPrize`, that pack and its three actor rows, and leaves the flows' rise in place. The same seed with the setting off writes neither Dampé's pack nor the new pack. With the late stage call removed from `slice/edit.rs` this test fails (no Dampé pack in the mod, so the Piece of Heart rises).
- A song at the tour with harp colours on (Song of Time in that seed): `Obj_DampeDigPrize` names the song's own model info (`Item_Melody_TimeSong`). Before the fix it kept Sheik's uncoloured harp, and the test failed.
- After this change: `cargo test -p ootrr-core prize_dig` 12 passed, `prize_` 57 passed, `seed_packs` 7 passed, `song_models` 5 passed.
- Release checks with the hole's change: workspace tests 2592 passed, 2 failed, 13 ignored, default output identical to nightly c147b11d (299 files), audits and push check clean. The 2 failures are the menu scrub test and the story chest pin, which nightly corrected after this branch's base; this branch changes neither file.
- What was seen in the game is under Played.

- `cargo test -p ootrr-core prize_` with the game files: 45 passed. Ammo of the three kinds at every prize, staged as a build stages it: in six states of owned bags, every hand-over gives the ammo or 10 rupees and every line that names it says the matching version. The test covers 1278 line and bag states, and in 714 of them a bag the line asks about is missing, so the second version is said. That is a count of the states tested, not a measurement of an unpatched build, whose one line for each label names the item. A chest's bag question gives the same answer as the lines. Every language has the second labels; only English rewords them. Lens of Truth or Bombchus at every prize make no second label.
- Archery pair: with each bag, Bow or Slingshot at 1,000 points and its ammo at 1,500, `Talk_16` asks nothing and names the ammo; other pairs still ask. This test fails without the rule (the pitch said 10 rupees). A second test reads the game's flow: the 1,500-point prize is only handed over after the 1,000-point one or once that is already won.
- A build with ammo moved to Talon's spot writes the bag questions into his flow, the second line and the pond's lines into the English archives. With the two calls in `slice/` removed this test fails.
- The same run walks the pond's flow with the size checks at 0: without the change 10 lines it can say ask for a big fish, with it none does, and every other fishing label is unchanged.
- Quick test set (`quicktest`, slow tests skipped) with the game files, nightly f99427b6 plus this feature: 2419 passed, 0 failed, 12 ignored. Clippy is not installed for this toolchain and was not run.
- Release checks on f09c7a32: workspace tests 2521 passed, 0 failed, 13 ignored, default output identical to nightly f99427b6 (298 files), audits and push check clean.
- A mod built with ammo at seven prizes (chest game, Dampé's race chest, digging tour, both archery prizes, Talon, the 10-token reward), setting on and off from the same plando: `flow-loads` finds no missing call. The two differ only in the flows of those prizes and Dampé's race, the language archives and the size table.
- `cargo test -p ootrr-core prize_text` with the game files: unchanged when the prize stays vanilla; in every English archive the listed labels of Talon and Dampé name the new item where they name a prize, fit three lines of 46 characters, no longer promise milk, the Hookshot or the heart-shaped stone (Talon's pitch keeps the milk for later wins and `Talk_58` the conditional Hookshot), and every other label of both files is unchanged.
- The same filter runs the test of the lines left alone: in every message file the setting rewrites, a label that is not rewritten and uses a word of the old prize must be on the allow list.
- `cargo test -p ootrr-core dampe_race_keeps_the_ammo_guard`: with Bombs in the first race chest, the upstream bomb bag guard and the race-order edit combine, with and without the one-race edit. The chest still starts the guard and all six states pitch the right race.
- `cargo test -p ootrr-core prize_games` with the game files: one test for each game in the list. In every English archive exactly the listed labels change, each fits three lines of 46 characters a box, none still says the old prize, the lines that name the item contain it, and every other label of the file is unchanged. A further test checks every location name against the catalog.
- Some locations in the list (the frogs' bug game among them) are not shuffled by the generator with ordinary settings, so their lines stay the game's own until they are.
- `cargo test -p ootrr-core dampe_race`: walks the talk entry of the game's flow in six states (first chest opened or not; no Hookshot, Hookshot, Longshot). Without the change 3 of 6 pitch the wrong race. With it all 6 pitch the right one, with the one-race edit on and off and with `special::open_gate` applied first or not. Also checks the balloon, the eleven switches, `Talk_06`, and that no other check in the flow reads the Hookshot.
- Played, on an older version (277a08b8), by script: with the setting off and the chest flag set by the test, Dampé still pitches the first race.
- Not seen in the game: a race timer, winning the first race, and so that the game itself sets the chest flag when this summoned chest opens.

## Played

The lines below were read in the game, on a mod with a different item planted at each prize, with the flags each talk needs set by the test. A script or an agent driving by hand pressed through the talks. Each line named the planted item, the old prize's words were gone from the box and the text fitted. No minigame was won, so no hand-over was compared with its pitch.

| Game | Seen | Version |
|---|---|---|
| Bombchu Bowling | the pitch of all three rounds | 8c3ecccb |
| Treasure chest game, Market shooting gallery | the prize pitch | 8c3ecccb |
| Skulltula House | the lines of the 10, 20, 30 and 40 token rewards | a8f88980 |
| Dampé's races | the first pitch (Stone of Agony) and the second (rupees) | a8f88980 |
| Talon | the pitch, with the milk for later wins | 64d40aa1 |
| Kakariko shooting gallery | both pitches | 64d40aa1 |
| Big Poes | the points answer | 64d40aa1 |
| Fishing, child and adult | the pitch: any fish, with the item | ff0a536b |
| Anju, Zora diving, adult rolling Goron | the request, the offer and its repeat, the promise | ff0a536b |
| Training Ground talker and gatekeeper | 10 rupees for the final chest's arrows, no quiver | ff0a536b, gatekeeper also f09c7a32 |
| Bombchu Bowling with bombs as the prize | "10 rupees" without a bomb bag, "5 Bombs" with one | f09c7a32 |
| Market shooting gallery with arrows as the prize | "10 rupees" without a quiver, "10 Arrows" with one | f09c7a32 |

Each game in the table above was read on f09c7a32 or on a version whose test mod has the same message files for that game as f09c7a32's. The flow files were compared from 64d40aa1 on, and match for the same games.

Played by hand after that, on dd68d1fc: the frogs' prize and the child rolling Goron's line after the prize passed. At the digging tour's big win Dampé named the 50 rupees, and a Piece of Heart rose from the hole.

The digging tour's big win after the hole's change, by script, with the tour's flags set by the test, on a test mod whose files are identical to one built from 44ac181b:

| Prize at the tour | Seen |
|---|---|
| Purple Rupee | the rupee above the mound, "50 rupees", the wallet up by 50 |
| Boomerang | the boomerang above the mound, "the Boomerang", the item get |
| Bombs, without a bomb bag | an empty hole, "10 rupees", then the item box for a blue rupee (the randomizer gives a blue rupee and 5 more) |

Not seen in the game:

- horseback archery: the keeper turns Link away unless he has his own Epona,
- walking over Dampé's hole after the prize, any other pickup in the hole, and the same dig with the setting off,
- the refusals, repeats and lines after a win, apart from those above,
- ammo lines of any other game, and a Link who has the bag at Dampé's tour.

## How to test it in the game

For each game in the list, plant a recognisable item at its location and read the listed lines. Reaching some needs progress: the Skulltula children need the tokens, the Gerudo talk needs the Training Ground cleared, the Big Poe lines need points.

For Dampé's hole, plant an item at `Graveyard Dampe Gravedigging Tour` (a Purple Rupee, a Boomerang, bombs), go to the graveyard as a child at night, pay Dampé and lead him to one of the three big-hit soils (`Dm_Locator_Soil_A`, `B` or `C`). The first dig there is the big win. Watch what rises, then compare it with what he names and hands over. Build the same plando with the setting off as a control: the Piece of Heart rises.

For the characters and signs, plant the Lens of Truth at each location of "Characters and signs outside the minigames" (the pot hider needs `shuffle_pots` set to all) and read the listed labels with the setting on, then the same plando with the setting off as a control. Break the Goron City pot first as a child: the Goron should say where he hid the Lens, the camera should still turn to the drop and Link should be free at the end. Walk to the theater with each mask, to Sheik in the adult Market before the Hookshot, to the passage Kokiri and the two signs in Kokiri Forest, to the grotto scrub after buying out his stock (speak twice), to Darunia after his dance, and to Medigoron (adult, merchants shuffled: the offer with its price, the line after the sale, and with a broken knife).

For the ammo lines, put an ammo item at a prize and read its lines without the bag (they say 10 rupees and the hand-over gives rupees), then again with the bag (they name the ammo). For the pond, read the owner's lines with the setting on: none asks for a big fish.

Build with the setting on and a plando putting a recognisable item at `LLR Talons Chickens` and `Graveyard Dampe Race Hookshot Chest` (the second race's chests are not shuffled, and its pitch should offer some rupees). Talk to Talon before and after the Cucco game; talk to Dampé's ghost with a Hookshot already carried and check that he still pitches the first race. Choose "Humdinger?", win, talk by the chest and open it. Talk again, with and without a Hookshot, and check that he pitches the second race and that its timer shows at the start and goes at the goal.

## Commit message

Name real minigame prizes, show them in Dampé's hole, and pick his race by his first chest

With "Honest Minigame Prizes" on (off by default), minigame hosts, and nine characters and signs elsewhere (the Goron City pot hider, the theater elder, Sheik in the adult Market, the Kokiri at the passage and his sign, Mido's chest sign, the password scrub, Darunia and Medigoron), name what the seed really gives, including 10 rupees where an ammo prize turns into rupees because Link has no bag for it, and the fishing pond stops asking for a big fish. At Dampé's digging tour the item that rises from the hole at the big win is that prize instead of a Piece of Heart, and nothing rises for bombs, arrows or seeds while Link has no bag for them or for a prize with no pickup (masks, trade items, an item for another world). Dampé offers the first race until its chest is opened and the second race after that, whatever Link carries.

## Cause

The prize lines are fixed game text. Dampé also chooses which race to offer by whether Link carries a Hookshot, the first race's usual prize. With shuffled items he offered the first race again after it was won, or the second race before the first was ever run. The randomizer gives 10 rupees for bombs, arrows or seeds to a Link without the bag, and lets any fish win the pond's prizes, but the lines did not follow either change. Dampé's digging tour raised the Piece of Heart from the hole whatever it then handed over (seen in a play session with a Purple Rupee there), because the hole's flow event names `Obj_Heart_Piece` and its actor holder slot holds `Obj_Heart_Piece_Digging_Hole`.

## Change

Dampé now looks at whether the first race's chest has been opened. He only asks how the Hookshot is going while Link carries one, and when that chest holds another item his exit hint mentions the Hookshot only on the condition that Link has one. The prize lines of every minigame that names one are written from the items the seed places (English only): bowling, both shooting galleries, the treasure chest game, horseback archery, fishing, the frogs, diving, Big Poes, Anju's cuccos, the rolling Goron (child and adult), Dampé's first race and digging tour (his second race promises rupees), Talon, the Skulltula children and the Training Ground talk, including the gatekeeper's. Talon repeats his pitch after the first win, so it names the prize for the first win and Lon Lon milk after it.

Where bombs, arrows or Deku seeds are a prize, each line that names them has a second version saying 10 rupees, and the flow asks for the bags as the hand-over does before it picks one. The horseback archery pitch names both prizes: when the 1,000-point prize brings the bag the 1,500-point ammo needs, it keeps the ammo's name, since the first prize is handed over before the second. Other languages get the second labels with the game's own words. The frogs' bug game gives its ammo without asking, so its line names the ammo. The fishing pond's lines that asked for a big fish say any fish.

At the digging tour's big win the item that rises from the hole is the seed's prize. Dampé's hole can raise only seven names, each tied to a slot of his actor holder, so the build points the Piece of Heart's slot at the prize's pickup: a pickup the game ships (rupees, hearts, shields, ammo and the like), or a pressed pickup pack this build adds with its actor rows (songs as the harp, swords, bags, upgrades at their first tier, dungeon keys). An Ice Trap shows its disguise. Nothing rises for ammo while Link has no bag for it (the flow asks for the bags as the hand-over does) or for an item with no pickup (masks, trade items, an item for another world).

The two edits in `slice/` pass the item data to the text stage and add the bag questions as a late flow step, and a third stages the hole's holder and flow edit. `slice::seed_packs::need` asks for the hole's pickup pack only when the setting is on and the prize needs one. All run only with the setting on, so default output does not change. The setting is number 620.

The characters and signs listed under "Characters and signs outside the minigames" are rewritten the same way, from the item placed at their spot, by `prize_lines.rs`. Sheik's four lines in the adult Market stop naming Kakariko Village when the Dampé race chest holds another item. The Kokiri apprentice's `Talk_23`, `Talk_24` and `Talk_75` and Medigoron's `Talk_06` no longer claim the old item. The prize displays' tests read the performer and every size table entry.

A line that can be said after the prize was claimed (the Skulltula children, the rolling Goron, Darunia's son, the Training Ground talk and Talon's repeated pitch) asks for the bag at that moment, so a bag found in between makes it name the ammo.

## Checked

The race-order test fails without the change in 3 of its 6 states. The bag tests cover 1278 line and bag states, 714 of them with a bag missing, where the line must say 10 rupees (counted by the test, not measured on an unpatched build). The archery pair test fails without its rule, the build test fails when the build stops calling the new stages, and without the pond edit 10 lines the pond can say ask for a big fish. Automated tests over the game's own files cover each minigame's English lines, the bag states against the hand-overs, the second labels in every language and the Dampé talk. Seen in the game, with the talk's flags set by the test: prize lines of bowling, both shooting galleries, the treasure chest game, fishing, diving, Big Poes, Anju, the adult rolling Goron, Dampé's two pitches, Talon, the Skulltula House and the Training Ground, and the bomb and arrow lines of bowling and the Market gallery with and without the bag. The hole's tests cover every item the tour can hold (3 keep the Piece of Heart, 32 a shipped pickup, 103 a built pack, 55 nothing), the bag question in both Dampé flows, and a build with the setting on and off from one seed. The build test fails without the stage call, and the song test fails without the harp colour fix (the hole's harp kept Sheik's uncoloured model). Workspace tests: 2592 passed, 2 failed, both tests that nightly corrected after this branch's base (the menu scrub test and the story chest pin). Default output identical to nightly c147b11d (299 files), content audits FAIL 0. Played by hand: the frogs and the child rolling Goron after his prize. Seen at the digging tour's big win, by script: a Purple Rupee and a Boomerang above the hole with the matching line, and an empty hole for bombs without a bag. Not seen: horseback archery, walking over the hole afterwards, other items in the hole, and most later lines.
