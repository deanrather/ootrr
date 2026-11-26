# 45. Honest minigame prizes

## Requested

A minigame's prize lines should name the item the seed really gives. Extended after a play session where Dampé offered the first race and promised the Hookshot for it. Extended again: Dampé picks the race by whether the first race was won, not by a Hookshot or Longshot carried.

## Setting

`prize_text`, number 620, "Honest Minigame Prizes", World group, Hints page. Off by default. It was number 160 until nightly gave 160 to another setting.

## How it works

One text stage ("minigame prize text") rewrites English message labels only when the setting is on and a prize differs from the vanilla one. One flow edit (`prize_text::patch_race` on `MiniGame_DampeRace`) applies whenever the setting is on, in every language and also when the prizes stay vanilla.

| Game | Location read | Labels | Skipped when the location holds |
|---|---|---|---|
| Talon's Cucco game | `LLR Talons Chickens` | `Talk_28`, `Talk_29`, `Talk_30` | Bottle with Milk |
| Dampé, first race | `Graveyard Dampe Race Hookshot Chest` | `Talk_03`, `Talk_10`, `Talk_14` to `Talk_17`, `Talk_55` | Progressive Hookshot |
| Dampé, second race | `Graveyard Dampe Race High Rupee Chest` | `Talk_42`, `Talk_49` (last box only) | never |

The second race has no Heart Piece chest any more (the one-race change lays that item at the goal), and a run under one minute opens the high rupee chest, so the "heart-shaped stone" promise names that chest's item.

Leading voice and animation codes are kept. Sound codes in the middle of `Talk_03` are replaced by the leading ones.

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
- Not changed: `Talk_05`, `Talk_58` (how to leave the tomb, both mention a Hookshot even when none is carried), `Talk_22` and the general "treasure" lines.
- `Talk_50` and `Talk_44` (later second-race pitches) say "my treasure" is already won.
- English only.

## Other minigames, not done

| Minigame | What it needs |
|---|---|
| Bombchu Bowling | seven attendant lines name the prize by round; map each round to its location |
| Market and Kakariko shooting galleries | list the keeper's prize lines, one location each |
| Horseback archery | the lines naming the 1000 and 1500 point prizes, two locations |
| Fishing | the pond owner's record-catch lines, child and adult locations |

## Tested

- `cargo test -p ootrr-core prize_text` with the game files: unchanged when the prize stays vanilla; in every English archive the listed labels name the new item, fit three lines of 46 characters, no longer say milk, Hookshot or heart-shaped, and every other label of both files is unchanged.
- `cargo test -p ootrr-core dampe_race`: walks the talk entry of the game's flow in six states (first chest opened or not; no Hookshot, Hookshot, Longshot). Without the change 3 of 6 pitch the wrong race. With it all 6 pitch the right one, with the one-race edit on and off and with `special::open_gate` applied first or not. Also checks the balloon, the eleven switches, `Talk_06`, and that no other check in the flow reads the Hookshot.
- In the game, scripted, with the chest flag set by the test: with the chest not opened and a Hookshot carried he pitches the first race; with it opened, with or without a Longshot, the second race, naming its planted item; with the setting off and the flag set he still pitches the first race. No box overflowed in the shots.
- Not seen in the game: the first race's item name, a race timer, winning the first race, and so that the game itself sets the chest flag when this summoned chest opens.

## How to test it in the game

Build with the setting on and a plando putting a recognisable item at the three locations above. Talk to Talon before and after the Cucco game; talk to Dampé's ghost with a Hookshot already carried and check that he still pitches the first race. Choose "Humdinger?", win, talk by the chest and open it. Talk again, with and without a Hookshot, and check that he pitches the second race and that its timer shows at the start and goes at the goal.

## Commit message

Pick Dampé's race by his first chest and name the real prizes

With "Honest Minigame Prizes" on (off by default), Dampé offers the first race until its chest is opened and the second race after that, whatever Link carries. His lines and Talon's name the items the seed really gives.

## Cause

The prize lines are fixed game text. Dampé also chooses which race to offer by whether Link carries a Hookshot, the first race's usual prize. With shuffled items he offered the first race again after it was won, or the second race before the first was ever run.

## Change

Dampé now looks at whether the first race's chest has been opened. He only asks how the Hookshot is going while Link carries one. His prize lines and Talon's are written from the items the seed places (English only). With the setting off nothing changes. The setting is number 620.

## Checked

Automated tests over the game's own files cover every English text and the talk with and without the first chest opened and a Hookshot carried. Default output is identical to nightly. A scripted game run showed the first or second race pitched according to the chest flag set by the script; winning a race has not been played.
