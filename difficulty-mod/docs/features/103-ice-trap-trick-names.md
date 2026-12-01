# 103. Ice Trap Trick Names: how hints name an Ice Trap's disguise

New setting `ice_trap_trick_names` (number 702, shown as "Ice Trap Trick Names" on the In Dev page of the same name), with the values `identical` and `similar`. Default `similar`. It needs Ice Traps (`shuffle_ice_traps`) and is greyed out without it. It changes hints only: Gossip Stones (`gossip_hints`) and Character hints (`misc_hints`).

| Value | A hint about a trap's own location | A character asked where an item lies |
|---|---|---|
| Identical | Names the disguise as the real item | Can name the trap's location |
| Similar (default) | Misspells the name ("the Biggoron Swrod") | Skips traps and names the real item's place |

The trap's own pickup name and shop name are the same with both values.

## Requested

On 29 Nov: add a setting like Ship of Harkinian's Ice Trap Trick Names. "Identical" is the behaviour without this change, where hints name the disguised item. "Similar" misspells the item an Ice Trap looks like.

## Interpretation

- Two values, Identical then Similar. Ship of Harkinian's Misspelled (Vowel), Misspelled (Duplicate) and Revealed are not added.
- The default is Similar, which is also Ship of Harkinian's default.
- Ship of Harkinian's Similar uses hand-written look-alike names. This Similar misspells the real name, with the routine that already misspells a trap's own item name.

## The problem Similar fixes

`frost::prepare` writes the item a trap looks like into the trap's location and lists the location in `SeedFile::cold`. The hint code on the base reads `placements` and ignores `cold`, so it treats the trap as the real item:

- a Gossip Stone can place an item where only a trap that looks like it lies,
- the Great Fairies, the House of Skulltula and the frogs can offer such an item,
- the altar, Dampe's diary, Sheik, Malon, Mido and Saria take the first location that holds the item, which can be the trap.

It was seen in a playthrough with the Races preset (seed `play-de63ea123b`): two Gossip Stones hinted the one Biggoron Sword, at Gerudo's Fortress and in Kokiri Forest.

## How it works

With Similar:

- `typo::hint` misspells the item's name in a hint about a location in `cold`. The misspelling depends on the seed and the item.
- `npc_hints::where_is` skips the locations in `cold`. When no real item lies anywhere, Mido and Sheik say their usual words and the altar names the medallion's boss.
- When the real item and its trap are in the same area, `hints::candidates` tells the one hint once, with the real name. The list keeps its order and length.

With Identical, `frost::trick_names::seen` gives `hints::stage` a copy of the seed with `cold` empty, so every hint reader behaves as on the base. The other stages that read `cold` (the chest upgrade order) get the seed unchanged.

Files outside the setting's own module:

- `hints.rs`: `stage` calls `trick_names::seen`. `candidates` keeps one entry per item and area. Its Archipelago loop uses the same map, and adds each pair once as before.
- `settings/list.rs`, `settings/menu.rs`: the setting and its In Dev page.
- Nothing in `slice/`, `staging.rs` or the byml and sarc code changes.

Seed generation does not read the setting.

## Settings strings

The default is not written into a settings string, so the default string is unchanged and a string without the setting reads as Similar.

Note: a settings string with Ice Traps and hints on now builds the misspelled hints. That is the fix: the hints of such a build differ from the ones the base builds. Pick Identical to get those.

With Identical chosen, the settings string holds the choice, so it differs from the base's string. With Ice Traps off the choice is not written.

## Limits

- The misspelled name in a hint is made from the name the hint uses (`Zeldas Lullaby`, without the apostrophe). A trap's own pickup and shop names are made from the game's name, so the two misspellings can differ.
- Hints are English in every language, as before.
- A trap that lies on the ground, in a pot or at a Gold Skulltula, or whose look has upgrade tiers, gets no Gossip Stone hint, as before.
- `ootrr hints-show` reads the unprepared seed, as before.
- Deku Scrub text, shop shelf names and shop captions are unchanged.

## Tests

Unit tests in `frost.rs`, `hints.rs`, `npc_hints.rs` and `frost/trick_names.rs`:

- `no_hint_tells_the_real_name_of_any_look`: every look a trap can take, 20 seed texts each.
- `an_item_a_stone_names_lies_where_the_stone_says`: 4 Races seeds.
- `a_stone_misspells_a_trap_unless_the_real_item_is_in_the_same_area`.
- `a_character_never_sends_the_player_to_a_trap`.
- `only_identical_stones_name_a_trap_as_a_real_item`: counts the false hints with each value.
- `identical_hints_read_a_trap_as_the_real_item_and_similar_ones_do_not`.
- `the_setting_has_two_values_defaults_to_similar_and_needs_ice_traps`.
- `an_old_settings_string_takes_similar_and_the_strings_stay`: the string is the one the base build writes.

## Results

Release build of the branch (base 59068a37), all through the build gate with the game files set:

- `cargo test --workspace`: 2778 passed, 0 failed, 13 ignored. One test is left out by the gate because it opens a network port.
- `cargo test -p ootrr-core --lib -- trick_names frost settings`: 138 passed, 0 failed, 1 ignored.
- `only_identical_stones_name_a_trap_as_a_real_item`: 14 possible stone hints over 4 Races seeds name a trap's location with the real item with Identical, 0 with Similar.
- `no_hint_tells_the_real_name_of_any_look`: 37800 hints about a trap, 0 of them by the real name.
- `an_item_a_stone_names_lies_where_the_stone_says`: 278 stone hints that name an item, 0 false.

Byte comparison with a build of the base commit (seed `play-de63ea123b`, Races preset with Ice Traps, Gossip Stone and Character hints on):

| Build | Files differing from the base build |
|---|---|
| Identical | 0 of 458 |
| Similar | 17 of 458: `mod.zip` and the 16 `Mals` files. In English 3 messages differ of 21293, all in `GossipStone.msbt` |
| Ice Traps off, default value | 0 of 444 |
| Default settings, all 309 hashed files of `nightly_ref.py default` | identical |

Seed generation: 15 seed files and spoilers (3 each for default, dungeon chests, pots and crates, shops with freestanding items and Skulltulas, songs with dungeon rewards and keysanity) are identical to the base build. The Races preset with Ice Traps gives an identical seed file and spoiler with Similar. With Identical only two lines of the seed file differ: the settings line and the checksum line.

Note: a preset that sets the choice with Ice Traps off is refused (`ice_trap_trick_names is switched off by its controlling setting`), as for every setting that needs another. Without Ice Traps the choice cannot be set, so a build with Ice Traps off has no second value to compare.

## Played

Not played in the game. The tests and the byte comparisons above run offline. The test plan for a tester is `playtest\ice-trap-names\PLAN.md` in the project's working folder.

## How to test it in the game

1. Build the Races preset with Ice Traps on and Ice Trap Trick Names set to Similar, with the seed `play-de63ea123b`.
2. As a child, read the Gossip Stones in Kokiri Forest, Zora's River and Lake Hylia. One stone in each says a misspelled name: `Sarias Soong` in the Ganon's Castle, `Minnuet of Forest` in the Market, `Dins Fiire` in the Market.
3. Build the same seed with Identical and read the same stones. The names are spelled correctly (`Sarias Song`, `Minuet of Forest`, `Dins Fire`).
4. The four Gossip Stones in the Temple of Time courtyard say the same with both values for this seed.

## Decisions

- 29 Nov, user: add the setting like Ship of Harkinian's Ice Trap Trick Names, with Identical as the behaviour without this change and Similar as the misspelling.
- Default taken, open to change: Similar is the default, as in Ship of Harkinian. The user has not been asked.

## Commit message

```
Hints now misspell what an Ice Trap looks like (Ice Trap Trick Names)

With Ice Traps and Gossip stone hints on, a Gossip Stone could place the
Biggoron Sword where only a trap that looks like it lies. With Character
hints on, the Great Fairies, the House of Skulltula and the frogs could
offer such an item, and the altar, Mido and Sheik could send Link to a
trap.

## Cause

`frost::prepare` writes a trap's look into its location and lists the
location in `SeedFile::cold`. `hints.rs` and `npc_hints.rs` did not read
`cold`.

## Change

- New setting Ice Trap Trick Names (`ice_trap_trick_names`, number 702, In
  Dev page): Identical or Similar, Similar by default. It needs Ice Traps
  and changes hints only. A trap's pickup and shop names are unchanged.
- Similar: `typo::hint` misspells the item in a hint about a trap's
  location, `where_is` skips trap locations, and a real item and its trap
  in one area get one hint with the real name.
- Identical: `hints::stage` reads the seed with `cold` empty, so the hints
  are the ones built before.
- Seed generation does not read the setting. Without Ice Traps `cold` is
  empty and no hint changes.

Hunks outside the feature's folder: `hints.rs` and `npc_hints.rs` read
`cold` through `typo::hint` and `where_is`, which return the old text when
`cold` is empty, and `cold` is empty without Ice Traps. `settings/list.rs`
and `settings/menu.rs` add the setting and its page. Nothing in `slice/`.

A settings string with Ice Traps and hints on now builds the misspelled
hints, because it reads as Similar.

The base of this branch is 59068a37 (`faster-tests`), not `origin/nightly`.

## Checked

- With Identical on seeds where Ice Traps are placed, 14 possible stone hints
  over 4 Races seeds name a trap's location with the real item. With
  Similar, 0. Of 37800 hints about a trap over every look it can take, 0
  say the real name.
- `cargo test --workspace`: 2778 passed, 0 failed, 13 ignored (one test
  that opens a network port is left out by the gate). The release build has
  one warning from the base (`unused variable: rf` in `slice/silver_gems.rs`).
- Against a build of the base commit: Identical builds 0 of 458 files
  differently. Similar differs in `mod.zip` and the 16 `Mals` files; in
  English 3 of 21293 messages differ, all Gossip Stone texts. With Ice
  Traps off the build is identical (0 of 444 files), and the default
  settings give identical output in 309 of 309 hashed files.
- 15 seed files and spoilers (default, dungeon chests, pots and crates,
  shops, freestanding items and Skulltulas, songs with dungeon rewards and
  keysanity) are identical to the base. An old settings string reads as
  Similar and the default settings string is unchanged.
- The game-file tests ran. Not played in the game.

Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>
```
