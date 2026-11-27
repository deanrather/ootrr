# 45. Honest minigame prizes

## Requested

A minigame's prize lines should name the item the seed really gives, in every minigame that names a prize. Extended after a play session where Dampé offered the first race and promised the Hookshot for it. Extended again: Dampé picks the race by whether the first race was won, not by a Hookshot or Longshot carried.

## Setting

`prize_text`, number 620, "Honest Minigame Prizes", World group, Hints page. Off by default. It was number 160 until nightly gave 160 to another setting.

## How it works

One text stage ("minigame prize text") rewrites English message labels only when the setting is on. A line is left alone while its location holds the vanilla prize, except where this document says it is always rewritten (lines that state a size, and Dampé's second-race lines). One flow edit (`prize_text::patch_race` on `MiniGame_DampeRace`) applies whenever the setting is on, in every language and also when the prizes stay vanilla.

| Game | Location read | Labels | Skipped when the location holds |
|---|---|---|---|
| Talon's Cucco game | `LLR Talons Chickens` | `Talk_09_2`, `Talk_28`, `Talk_29`, `Talk_30` | Bottle with Milk |
| Dampé, first race | `Graveyard Dampe Race Hookshot Chest` | `Talk_03`, `Talk_10`, `Talk_14` to `Talk_17`, `Talk_22`, `Talk_55`, `Talk_58` | Progressive Hookshot |
| Dampé, second race | none: its chests always hold rupees | `Talk_42`, `Talk_49` (last box only) | never |

`Talk_09_2` is Talon's cheer at the first win's hand over. His pitch (`Talk_29`) is said again after the first win, when winning gives Lon Lon milk, so the new line names the prize for the first win and then the milk. `Talk_58` (Dampé on leaving the tomb) mentions the Hookshot only on the condition that Link has one. `Talk_22` is his call after Link declines.

The second race has no Heart Piece chest any more (the one-race change lays that item at the goal) and its chests always hold their rupees, so the "heart-shaped stone" promise becomes a promise of some rupees.

Leading voice and animation codes are kept. Sound codes in the middle of `Talk_03` are replaced by the leading ones.

The other games are a table in `prize_games.rs`: for each message file, the location or locations read, the item that leaves the game's own lines in place, and the new line for each label (the list under "Every minigame and prize-giving challenge"). A line is rewritten when the location holds something else. Where the game's line states a size ("holds 30 bombs", "up to 500 rupees", "a bigger Deku-seed bag" at the Market gallery), it is rewritten whatever the location holds, because a shuffled item may not be that size.

Lines rewritten this way keep the leading voice code on every box and the leading animation and text-size codes on the first box only. Codes in the middle of a line are dropped, apart from the pauses and name colours the new line writes itself. English only.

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

## Known limits

- With the setting off, Dampé still picks the talk by the pouch.
- The Skulltula children's follow-up tips are replaced by three short remarks when the 10-token reward is not a wallet.
- Not changed: Dampé's `Talk_05` (it speaks of the Hookshot only "as long as you have" one) and the general "treasure" lines.
- `Talk_50` and `Talk_44` (later second-race pitches) say "my treasure" is already won.
- Ammo placed at the Treasure Chest Game's first win, Dampé's race chest or the Training Ground's final chest gives rupees to a Link without the matching bag, while the line names the ammo.
- Both fishing pitches still state a size (50 cm and 60 cm).
- Diving `Talk_30_2` ("you've more than earned the right to carry one of these") and Anju's `Talk_28` ("Pretty, isn't it? Handle it with care now!") are the game's own remarks at the hand-over. They name no item, and can read oddly with some.
- English only.
- With the frog character hint also on, this setting's `Talk_19` is the one used; both name the same item.
- An Ice Trap is named as the disguise the game's other item names give it.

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

Prize-giving challenges that name no prize, so nothing changes: lost dog, Ocarina memory game, target in the woods, Lake Hylia lab dive, mask judging at the theater, the man on the roof, the frogs' song rounds, the Big Poe shop's 1,000-point gold rupee (never shuffled), Skulltula house 50 and 100 tokens, the father's own lines, the rolling Goron before the prize, shooting gallery repeat rupee awards (true as written), Ingo's horse race (the prize is Epona, not shuffled), Malon's obstacle race (the prize is the cow, not shuffled), the running man's race.

## Tested

- `cargo test -p ootrr-core prize_text` with the game files: unchanged when the prize stays vanilla; in every English archive the listed labels of Talon and Dampé name the new item where they name a prize, fit three lines of 46 characters, no longer promise milk, the Hookshot or the heart-shaped stone (Talon's pitch keeps the milk for later wins and `Talk_58` the conditional Hookshot), and every other label of both files is unchanged.
- The same filter runs the test of the lines left alone: in every message file the setting rewrites, a label that is not rewritten and uses a word of the old prize must be on the allow list.
- `cargo test -p ootrr-core dampe_race_keeps_the_ammo_guard`: with Bombs in the first race chest, the upstream bomb bag guard and the race-order edit combine, with and without the one-race edit. The chest still starts the guard and all six states pitch the right race.
- `cargo test -p ootrr-core prize_games` with the game files: one test for each game in the list. In every English archive exactly the listed labels change, each fits three lines of 46 characters a box, none still says the old prize, the lines that name the item contain it, and every other label of the file is unchanged. A further test checks every location name against the catalog.
- Played, on an older version (c53ad38d), by script with a different item planted at each location: the Bombchu Bowling first pitch, the treasure chest game's one-time prize and Anju's cucco request named the planted item, the old prize words were gone from the boxes read and the text fitted. With the setting off, Anju still says an empty bottle. The Market shooting gallery, fishing, Talon and horseback archery pitches were not reached; the other lines were not tried. No line added or reworded since then has been seen in the game.
- Full workspace tests with the game files, on nightly 29a859e0 plus this feature: 2510 passed, 0 failed, 13 ignored. Default output identical to that nightly (298 files).
- Some locations in the list (the frogs' bug game among them) are not shuffled by the generator with ordinary settings, so their lines stay the game's own until they are.
- `cargo test -p ootrr-core dampe_race`: walks the talk entry of the game's flow in six states (first chest opened or not; no Hookshot, Hookshot, Longshot). Without the change 3 of 6 pitch the wrong race. With it all 6 pitch the right one, with the one-race edit on and off and with `special::open_gate` applied first or not. Also checks the balloon, the eleven switches, `Talk_06`, and that no other check in the flow reads the Hookshot.
- Played, on an older version (277a08b8), by script with the chest flag set by the test: with the chest not opened and a Hookshot carried he pitches the first race; with it opened, with or without a Longshot, the second race (that version named a planted item there; the "some rupees" line that replaced it has not been seen); with the setting off and the flag set he still pitches the first race. No box overflowed in the shots.
- Not seen in the game: the first race's item name, a race timer, winning the first race, and so that the game itself sets the chest flag when this summoned chest opens.

## How to test it in the game

For each game in the list, plant a recognisable item at its location and read the listed lines. Reaching some needs progress: the Skulltula children need the tokens, the Gerudo talk needs the Training Ground cleared, the Big Poe lines need points.

Build with the setting on and a plando putting a recognisable item at `LLR Talons Chickens` and `Graveyard Dampe Race Hookshot Chest` (the second race's chests are not shuffled, and its pitch should offer some rupees). Talk to Talon before and after the Cucco game; talk to Dampé's ghost with a Hookshot already carried and check that he still pitches the first race. Choose "Humdinger?", win, talk by the chest and open it. Talk again, with and without a Hookshot, and check that he pitches the second race and that its timer shows at the start and goes at the goal.

## Commit message

Pick Dampé's race by his first chest and name real minigame prizes

With "Honest Minigame Prizes" on (off by default), Dampé offers the first race until its chest is opened and the second race after that, whatever Link carries. His lines and Talon's name the items the seed really gives; in the second race he promises rupees, which is all its chests hold.

## Cause

The prize lines are fixed game text. Dampé also chooses which race to offer by whether Link carries a Hookshot, the first race's usual prize. With shuffled items he offered the first race again after it was won, or the second race before the first was ever run.

## Change

Dampé now looks at whether the first race's chest has been opened. He only asks how the Hookshot is going while Link carries one, and when that chest holds another item his exit hint mentions the Hookshot only on the condition that Link has one. The prize lines of every minigame that names one are written from the items the seed places (English only): bowling, both shooting galleries, the treasure chest game, horseback archery, fishing, the frogs, diving, Big Poes, Anju's cuccos, the rolling Goron (child and adult), Dampé's first race and digging tour (his second race promises rupees), Talon, the Skulltula children and the Training Ground talk, including the gatekeeper's. Talon repeats his pitch after the first win, so it names the prize for the first win and Lon Lon milk after it. With the setting off nothing changes. The setting is number 620.

Ammo placed at the Treasure Chest Game's first win, Dampé's race chest or the Training Ground's final chest still gives rupees without the matching bag, while the line names the ammo.

## Checked

The race-order test fails without the change in 3 of its 6 states. Automated tests over the game's own files cover, for each minigame, every English line rewritten, the Dampé talk with and without the first chest opened and a Hookshot carried, and the same talk with ammo in the first chest. A further test fails when a line left alone in a rewritten file uses the old prize's words and is not allowed with a reason. On older versions, scripted game runs read three of the new pitches (bowling, treasure chest game, Anju) and showed the first or second race pitched by a chest flag the script set. The other lines have not been seen, and winning a race has not been played. Workspace tests: 2510 passed, 0 failed, 13 ignored. Default output is identical to nightly (298 files).
