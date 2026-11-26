# 45. Honest minigame prizes

## Requested

A minigame's prize lines should name the item the seed really gives. Extended after a play session where Dampé offered the first race and promised the Hookshot for it.

## Setting

`prize_text`, number 620, "Honest Minigame Prizes", World group, Hints page. Off by default. It was number 160 until nightly gave 160 to another setting.

## How it works

One text stage ("minigame prize text") rewrites English message labels only when the setting is on and a prize differs from the vanilla one.

| Game | Location read | Labels | Skipped when the location holds |
|---|---|---|---|
| Talon's Cucco game | `LLR Talons Chickens` | `Talk_28`, `Talk_29`, `Talk_30` | Bottle with Milk |
| Dampé, first race | `Graveyard Dampe Race Hookshot Chest` | `Talk_03`, `Talk_10`, `Talk_14` to `Talk_17`, `Talk_55` | Progressive Hookshot |
| Dampé, second race | `Graveyard Dampe Race High Rupee Chest` | `Talk_42`, `Talk_49` (last box only) | never |

The second race has no Heart Piece chest any more (the one-race change lays that item at the goal), and a run under one minute opens the high rupee chest, so the "heart-shaped stone" promise names that chest's item.

Leading voice and animation codes are kept. Sound codes in the middle of `Talk_03` are replaced by the leading ones.

## Known limits

- Which Dampé talk plays follows the Hookshot or Longshot in the pouch, not the chests opened (`MiniGame_DampeRace`, the `IsExistInPouch` switches of the talk entry), while the race's timer and result follow the chest and the clear count. So after a first win that gave something else he pitches the first race again, and with a Hookshot found elsewhere he pitches the second race before the first was won. In both cases the item named can differ from the one the run gives. The text change does not alter the flow.
- Not changed: `Talk_05`, `Talk_58` (how to leave the tomb with a Hookshot), `Talk_06` (asks about the Hookshot, only reached while carrying one), `Talk_22` and the general "treasure" lines.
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
- In the game: not tested, on any version.

## How to test it in the game

Build with the setting on and a plando putting a recognisable item at the three locations above. Talk to Talon before and after the Cucco game; talk to Dampé's ghost without a Hookshot, choose "Humdinger?", win in under a minute, then talk by the chest; talk again with a Hookshot to hear the second race line.

## Commit message

Name the real prize in Talon's and Dampé's lines

With "Honest Minigame Prizes" on (off by default), Talon's Cucco game and Dampé's race stop promising Lon Lon milk, the Hookshot and a heart-shaped stone when the seed gives something else.

## Cause

The lines are fixed game text, and the randomizer changes only the item behind them.

## Change

`prize_text.rs` rewrites English labels of `Npc_Hylia_Talon_Child.msbt` and `Npc_Hylia_Dampe_002.msbt` from the placements of the three locations. With the setting off nothing is written. The setting is number 620. Dampé still picks which race to pitch by the Hookshot in the pouch, so in that mismatch the named item can differ.

## Checked

Game-file tests over every English archive. Not played in the game.
