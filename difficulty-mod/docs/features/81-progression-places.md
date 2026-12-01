# 81. Key Item Locations

New setting `progression_places` (number 710, shown as "Key Item Locations" in the section of the same name on the Experimental page), a list of 18 check-boxes, all ticked by default. Default seeds and settings strings are unchanged. The id, the number and the box ids keep the old name.

## Requested

"maybe we make this new feature called "Places progression items can appear", and it's a list of check-boxes, which includes everything we just discussed except trees. would that work?" (30 Nov), then "yes. build it." after the design below was set out.

On 1 Dec, from a screenshot of the page:

1. "in ui, rename it 'Key Items'".
2. "Explain [in] the tooltip key items are ones required to beat the game."
3. "Move the section into the existing 'experimental' section."
4. "Make the checkboxes line-up nicer, like in the 'starting inventory' tab."
5. "by default tick only the ones that would have been ticked if this feature weren't in the build".

Later on 1 Dec, after nine suggestions about the page, the user wrote "implement all 9 of your suggestions":

1. Tooltips explain surprising ticks.
2. A greyed box names the setting and its page, and a click goes there.
3. A warning before Generate.
4. The reasons show on a tap on a phone.
5. Each box shows its number of places.
6. The boxes sit in three groups.
7. One name.
8. Tooltips in the page's own style.
9. No "Experimental." in the tooltip.

Where this stops short: the warning shows in the Key Item Locations section only, not by Generate. With Chests off two heart piece chests are still shuffled, and with Shuffle Scrubs off one scrub is, so those two boxes stay ticked and say why.

## What the page does (the 1 Dec changes)

1. Every player-visible string says Key Items: the setting label and the section "Key Item Locations", the build note, the errors and the advice lines. The id, number 710 and the box ids are unchanged.
2. The tooltip says Key Items are the items you may need to beat the game (the logic counts the items a seed could not be finished without), that maps, compasses, rupees and Deku Stick and Nut upgrades don't count, that hearts and Skulltula Tokens count only while something needs them (what `progression()` does), and that places that aren't shuffled are greyed out. It ends there.
3. The section sits in the Experimental page after Sanities. The "Progression places" page is gone. The In Dev heading stays, because the "Unsorted" page still uses it.
4. The boxes use the same `multi` control as the Starting inventory tab, in their own grid (`.cgrid.places`): one block per `group`, with a small heading, in the order the groups first appear, and columns at least 270 px wide. The stored value keeps the order of the list. The code of this control is in `web/assets/js/places.js`. Starting items, Starting songs and Character hints look and behave as on nightly.
5. The page shows a box ticked only when that kind of place can hold a Key Item with the current settings. A kind that isn't shuffled shows unticked and greyed out. It can still take the keyboard focus (`aria-disabled`), and a click or Space doesn't tick it. The count reads "N of M selected" over the open boxes. The stored value is unchanged: it still lists the boxes that are not unticked by the player, so the default is all 18 and the settings string, old strings and presets read as before. Toggling one box rewrites only the open boxes and keeps the stored state of the greyed ones, None unticks only the open boxes, All ticks only the open boxes, and the reset button beside the heading restores all 18 (a greyed-out box too). Turning Pots on with the box untouched therefore shows it ticked, and the seed puts Key Items in pots as in plain nightly. A box the player unticked stays unticked when its shuffle is turned off and on again.
6. While the list is on screen, the page asks `/api/settings/places` 250 ms after the last change of settings and drops a reply that a newer change has overtaken. Greying follows `needs` at once. The numbers stay until the new reply arrives, a box that has just opened shows none until then, and a failed request clears the counts and the warning, with each tooltip falling back to the box's own text. The warning shows beside the count, in a polite live region, in this section only and not by Generate.
7. Each open box shows its count, as in "Chests (173)". A closed box shows none.
8. Hovering a box, or focusing it with the keyboard, shows the page's own tooltip with the reply's `tip` (the box's `why` or `tip` until the reply is in). No box has a browser title.
9. A click, Space or Enter on a closed box that has a `goto` opens that setting's page (or stays on it), scrolls the setting to the middle, flashes it and focuses its control. A touch shows the tooltip with a "Go to" button naming the setting. A touch on an open box ticks or unticks it as usual and, when its tooltip has a second paragraph at the time of the tap, shows the tooltip too. That tooltip keeps the words it had at the tap, so a paragraph that only a ticked box carries stays readable after the tap unticks it. A tap that ticks such a box shows nothing, and the next tap does. A tap elsewhere, a scroll or Escape closes it. Without a `goto` the box only shows its tooltip.
10. On the settings page the row label is hidden from view and kept for screen readers, because the section heading says the same words. Search results show it.

### Which box is open

One table, `OPEN` in `progression_places.rs`, lists for each box the settings that make a place of it shuffled (alternatives are OR, the entries of one alternative are AND). It goes out in the settings dump as `needs` and `why` on each choice, and `is_open` evaluates it on the Rust side. The page reads `needs` with the same `holds` function as the setting dependencies.

| Box | Open when |
|---|---|
| Chests | always (the two heart piece chests are shuffled even with Chests off) |
| Shops | `shuffle_shops` is 1 to 4 Items or Random (not Off or 0 Items) |
| Pieces of Heart on the ground | always |
| Boss Heart Containers | `shuffle_boss_hearts` is on |
| Quest givers and minigames | `shuffle_rewards` is supported |
| Great Fairies | `shuffle_rewards` is supported |
| Songs | `shuffle_songs` is Song locations or Anywhere |
| Dungeon Rewards | `shuffle_rewards` is supported and `shuffle_dungeon_rewards` is End of dungeons or Anywhere |
| Gold Skulltulas | `shuffle_rewards` is supported, or `shuffle_skulltulas` is Confident matches or Confident and pooled |
| Cows | `shuffle_rewards` is supported and `shuffle_cows` is on |
| Business Scrubs | `shuffle_rewards` is supported |
| Merchants | `shuffle_rewards` is supported, and `shuffle_merchants` is All But Beans or All, or Bean Merchant Only with `plant_beans` on |
| Freestanding Items | always |
| Pots, Crates, Grass | their setting is Overworld, Dungeons or All |
| Small Rocks | `shuffle_rocks` is Overworld only or Everywhere (Dungeons only holds no rocks) |
| Beehives | `shuffle_beehives` is on |

Chests, Pieces of Heart and Freestanding Items have no condition, so they are always open. A test takes each box under the default settings, under settings with nothing shuffled and under everything shuffled, flips each of 15 settings to every value, tries the three merchant choices with `plant_beans` on, and checks that the table agrees with the seed: the page says open exactly when a shuffled place of that box takes a Bomb Bag.

Merchants with Bean Merchant Only and Skip Planting Beans on used to read as closed while the Bean Salesman was shuffled. The sweep missed it because none of its starting settings had `plant_beans` on.

### Counts, tips and warning

`POST /api/settings/places` takes `{"settings": {...}, "plando": [...]}` (`plando` optional, the same form as `/api/generate`) and answers `{"boxes": [{"id", "count", "tip", "goto"}], "warning"}` with all 18 boxes in the order of the list. `progression_places/page.rs` builds it. It runs the same `shuffled` and `pooled` steps as `prepare` (`slice/generate.rs`) with a fixed seed text and skips the entrance choice. The web crate loads the game data once and keeps it. In a release test build a request took about 25 ms with the default settings or entrances shuffled, and about 70 ms with everything shuffled and Random Shopsanity (41 ms for the first request, which loads the data).

1. `count` is the number of shuffled places of the box that are not excluded and 0 for a closed box. It is null for an open box when the settings can't be planned, and the page then shows no number.
2. The tip of an open box is the box's own tip. A second paragraph is added where the box still holds places although its own switch is off (Chests, Pieces of Heart on the ground, Freestanding Items, Gold Skulltulas, Business Scrubs), when the box is ticked. With Chests off that is the two heart piece chests, and with Shuffle Scrubs off it is the one grotto scrub. Under Random Shopsanity the Shops box says that its count is the most there can be, ticked or not.
3. Where another setting puts its own item in a box, the open box says so in a further paragraph, ticked or not: songs on song spots (Songs), rewards at the end of dungeons (Dungeon Rewards), Ganon's Boss Key on the Light Arrows cutscene (Quest givers and minigames), and Silver Rupees in chests (Chests, only while a shuffled chest that can hold one exists). The conditions are those of `pinned()`. A closed box doesn't say it.
4. The tip of a closed box is the reason and what to do, for example "Pots aren't shuffled. Turn on Pots, on this page." `goto` names the setting to change. A way of opening the box is offered only when every setting it still needs is on the page. Otherwise the tip says that a preset or Reset all puts it back, and `goto` is null. No built-in preset changes `shuffle_rewards` or `shuffle_boss_hearts`, and a test holds that.
5. `warning` is empty, "No place ticked", or "Too few places: N, needs M or more". It is set only when a box is unticked. Generation stops with an error that starts with the same words.
6. Under Random Shopsanity the number of deals depends on the seed. The places are counted with four deals in every shop and the Key Items with none, so the warning can stay silent for a seed that has too few places, but does not warn when every seed would fit.
7. Settings that cannot be planned still answer 200 with every box, no number for an open box, 0 for a closed one, no extra paragraphs and no warning.

Each choice of `progression_places` in the settings dump also carries `group`: "Always shuffled" (chests, hearts, boss_hearts, givers, fairies), "From the Shuffle and Dungeons pages" (shops, songs, rewards, skulltulas, cows, scrubs, merchants, loose) or "From the Sanities above" (pots, crates, rocks, grass, hives). "Always shuffled" means the page has no switch for these.

## Interpretation

An unticked box is a kind of place that never holds an item you need to finish the game, unless another setting puts that item there. It may still hold maps, compasses, 50 and 200 rupees, Deku Stick and Deku Nut capacity, and every other item the logic does not count. Wallets, bomb bags, quivers and bullet bags are not on that list: in `data/items.json` the Progressive Wallet, Bomb Bag, Bow and Slingshot (whose tiers are the quivers and bullet bags) are marked `adv`, so they count as items you need and stay out of unticked places. Only `Deku Stick Capacity` and `Deku Nut Capacity` have `adv` false.

The setting shuffles nothing by itself. It narrows where the shuffles of other settings may put progression items. Trees have no box, and enemies get one only once enemies can hold items.

## The boxes

Every shuffled place is in exactly one box. Two tests check this (see Tested). The order of the list is the wire format of the settings string, so a test pins it as a literal list: a new box goes at the end.

| Box | Setting id | Places |
|---|---|---|
| Chests | `chests` | Treasure chests, and the scan rows of chests |
| Shops | `shops` | Shop shelf places of the shop shuffle |
| Pieces of Heart on the ground | `hearts` | Heart pieces lying out in the open |
| Boss Heart Containers | `boss_hearts` | The Heart Containers the bosses leave |
| Quest givers and minigames | `givers` | Gifts of people, scene and cutscene gifts, minigame prizes (frogs, treasure game), trade quests, the Market Potion Shop, Talon's chickens |
| Great Fairies | `fairies` | Great Fairy gifts |
| Songs | `songs` | Places that teach a song |
| Dungeon Rewards | `rewards` | Boss and Rauru Stone and Medallion places |
| Gold Skulltulas | `skulltulas` | Gold Skulltulas and the Skulltula House rewards |
| Cows | `cows` | Cow milk |
| Business Scrubs | `scrubs` | Scrub deals and the scrub menu |
| Merchants | `merchants` | Bean Salesman, Medigoron, the old potion seller (Granny) |
| Freestanding Items | `loose` | Freestanding rupees, hearts and small keys, Ruto's Letter, and the silver rupee spots |
| Pots | `pots` | Pots, and flying pots |
| Crates | `crates` | Wooden crates |
| Small Rocks | `rocks` | Liftable rocks |
| Grass | `grass` | Tufts of grass |
| Beehives | `hives` | Beehives |

With everything shuffled (and the frog songs, the frog bug game, the Market Potion Shop, the Gerudo card and Medigoron shuffled too) the census is 1214 places: chests 175, shops 32, hearts 15, boss hearts 8, givers 53, fairies 6, songs 12, rewards 9, skulltulas 106, cows 8, scrubs 6, merchants 1, loose 142, pots 374, crates 36, rocks 133, grass 91, hives 7.

## How it works

`randomizer/core/src/progression_places.rs`. `read` turns the unticked boxes into `Plan::places`. `Opts::settle` runs in `prepare` right after the shuffled places are known and before entrances are chosen, so entrance shuffle sees the final pool. It stores each shuffled place's box (an error naming the place when it is in no box or two) and decides whether hearts and tokens count.

- Placement rule `unticked` in `SETTING_RULES` (`slice/place_rules.rs`): an item you need may not go to a place of an unticked box. The vanilla-item pass in `generate_data` spares refused places, a plando entry that breaks it is refused with a plain message, and `verify` re-checks the finished fill. `ap/patch.rs` `check` runs the same `verify` on the placements of an Archipelago patch, so a patch that breaks the rule is refused when the mod is built.
- `check` runs in `prepare`. When the items you need outnumber the ticked places, the seed stops with "Too few places: N, needs M or more. Tick more places in Key Item Locations or shuffle fewer items", or starts with "No place ticked." when no shuffled kind is ticked and no place is left. A fill that fails for another reason with unticked boxes also advises to tick more places in Key Item Locations.
- Hearts count as items you need only when the bridge or Ganon's Boss Key asks for hearts. Tokens count when either asks for tokens, or while a Skulltula House reward can still hold an item you need. A reward does not count as open when its box is unticked or when the reward is excluded. The only readers of hearts and tokens in `data/logic` are the bridge, Light Arrows and Boss Key rules in `LogicHelpers.json`, the six Kakariko Skulltula rewards and `has_hearts` in `shims.json`. A test pins the counts per file, and when it trips its message names the file and says to check `progression()` in `progression_places.rs`.

### Stronger settings win, for their own item only

A place a stronger setting reserves is spared only for the item that setting puts there (`pinned`):

1. Songs on song spots (`shuffle_songs` = Song locations): a song on a song spot.
2. Dungeon rewards at the end of dungeons: a Stone or Medallion at a reward spot.
3. The Light Arrows key (`shuffle_ganon_bosskey` = LACS): Ganon's Boss Key at the Light Arrows cutscene.
4. Silver rupees (`shuffle_silver_rupees`): a Silver Rupee item in a chest that can hold one. Silver Rupee items can sit only in those chests, so with Chests unticked they still go there and nothing else you need does.

Keys that stay in their own dungeon (`dungeon`, the default) go only to ticked places of that dungeon. With the default settings and Chests unticked the seed is refused with the "Too few places" message, and a test builds the default settings once for each of the 18 boxes to show that Chests is the only box that refuses. Vanilla keys are not shuffled and are not affected.

## Settings string

A ticked list is written as the unticked boxes (`Setting::all_ticked`, `settings/string.rs`). The default writes nothing, so the default string is byte for byte the one without the setting. A string that lacks the entry reads all ticked, all unticked reads back as none ticked, and a box appended later reads ticked in an old string. JSON settings take the list of ticked box ids: `[]` is none ticked and a missing key is all ticked. The web page builds its check-boxes from the schema default (all 18 ids) and shows a box ticked only while its kind of place is shuffled (see "What the page does"). The stored list keeps the boxes a greyed-out kind had when it was greyed out. None and All change the open boxes only, and the reset button beside the heading restores all 18.

## Archipelago

The export row of each place has `noprog`, true when the place's box is unticked. The world (`archipelago/ootrr/__init__.py`) refuses another player's item at such a place when Archipelago classifies it as progression, and keeps useful and filler items allowed. Items of this slot go through the usual deny list, which already holds the rule. The `excluded` path is unchanged. The error the world raises when a slot's own items have no spot says to tick more places only when some place is unticked. The Archipelago Python was not run: its tests need the Archipelago modules (`archipelago/tests/test_fill.py` imports `BaseClasses`), which are not installed here, and the Python file was only syntax-checked.

## Tested

All through the build gate with the game files set. `cargo test -p ootrr-core -- progression_places settings:: ap::patch advice`: 202 passed, 0 failed. `cargo test -p ootrr-web`: 251 passed, 0 failed, 1 ignored (the timing test). Before the page changes of 1 Dec, `progression_places` alone ran 68 tests, and with the `unticked` rule turned off 30 of those 68 failed, so the tests do not pass by accident. The page code has no test in the repository. On the final code it was looked at in the app's built-in browser at 1200 px: the counts, a mouse click on a greyed box, the "Go to" button after a script-made tap, script-made taps on open boxes closed by an outside tap, Escape and a scroll, the songs paragraph, and the Starting inventory, Starting songs and Hints lists. The warning, and a request made to fail by a script clearing the counts and the warning, were seen before the last change to the tapped tooltip. An earlier version was checked there against `ootrr serve`, with real keys and mouse for hovering, clicking, Tab, Space and Enter, and with events made by a script for touch. At 375, 1000, 1400 and 2000 px no label was cut or wrapped and the page didn't scroll sideways. Over 10 changes of one box, the page's own work on a change took 1.5 to 2.7 ms and the request about 30 ms (29 to 46) with the default settings. With everything shuffled and Random Shopsanity it took 1.5 to 2.8 ms and about 76 ms (73 to 81). The request left 252 to 264 ms after the change. None of it was tried on a touch screen, in another browser or in the other themes.

1. Census: with everything shuffled, with entrances shuffled to Dungeons, with songs on song spots plus rewards at the end of dungeons plus the Light Arrows key, and with default settings, every shuffled place is in exactly one box. The everything setting also turns on the frog songs, the frog bug game, the Market Potion Shop, the Gerudo card and Medigoron.
2. A data-only test takes every name in the flow locations, the catalog locations, the scan rows and the pots, remake pots and rocks catalogs and checks that each is in exactly one box, whatever the settings. A place in no box would otherwise fail every seed once a box is unticked.
3. The 18 boxes are pinned as a literal ordered list of ids, because their order is the wire format.
4. Each box unticked alone, everything shuffled, 3 seeds each (18 boxes, 54 seeds): every placement is checked, and no item you need is in an unticked place except the ones a stronger setting pins. As a control, the Bomb Bag is allowed at every place of the box with the box ticked and refused at all of them unticked.
5. The default settings with one box unticked, one box at a time (18 builds): every build succeeds except Chests, which is refused with "Too few places" and the advice to tick more places, because the default keeps small keys in their own dungeon.
6. All nine minor boxes (pots, crates, rocks, grass, beehives, loose, cows, scrubs, merchants) unticked, 3 seeds each, with everything shuffled, with default settings and with entrances shuffled to Dungeons: no violation. Heart pieces and Heart Containers do sit in unticked places, as intended when no goal asks for hearts.
7. All 18 boxes unticked, silver off: "No place ticked. Tick more places in Key Item Locations or shuffle fewer items".
8. Songs on song spots with Songs unticked, end-of-dungeon rewards with Dungeon rewards unticked, the Light Arrows key with Quest givers unticked, silver rupees with Chests unticked, own-dungeon keys with Pots, Crates and Grass unticked, vanilla keys with Chests unticked.
9. A pin spares only its own item: for every shuffled place, `pinned` is true exactly for a song on a song spot, a Stone or Medallion on a reward spot and nothing else.
10. Plando: a Bomb Bag at `KF Midos Top Left Chest` is refused with Chests unticked, accepted with it ticked, and a rupee at that chest is accepted with it unticked.
11. Hearts and tokens: no hearts item counts by default and all three do with `hearts` true. `read` takes both from `bridge` and `shuffle_ganon_bosskey`. Tokens count while a Skulltula House reward can hold an item you need, and they stop counting when every shuffled reward is excluded. One excluded reward leaves the others open. The logic readers of `Gold_Skulltula_Token`, `has_hearts` and `Piece_of_Heart` are exactly the listed ones, by count per file.
12. Settings string: the default string equals the string of the schema without the setting (41 characters). A ticked list round trips with 1, 2 and 0 ticked boxes, an old string reads a box appended later as ticked, JSON settings and the built-in presets read all ticked, and the settings dump lists all 18 boxes. A race seed with nine boxes unticked builds again from its race file. Growth: 41 characters by default, 49 with one box unticked, 62 with nine, 76 with all eighteen.
13. Archipelago: `noprog` is true at a place of an unticked box and false everywhere by default, and the deny list holds the items you need there. `ap::patch::tests::a_placement_that_breaks_places_progression_items_can_appear_is_refused` swaps a Bomb Bag onto a song spot with Songs unticked and expects `check` to refuse it. That test fails with the `verify` call removed from `check`.
14. Open-box table: `OPEN` names every box in order and only real settings and values. For the default settings, for settings with nothing shuffled and for everything shuffled, each of 15 settings is flipped to every value and "the table says open" must equal "a free place of that box takes a Key Item". The dump carries `needs` and `why` only on the choices that have a condition. The wording test checks the label, the tooltip and the build note say Key Items.
15. Names and groups: the five boxes named after a setting read as the page names that setting, each box is in one group, and the group's settings are on the named page. Skip Planting Beans, on the Logic / Goal page, is the exception.
16. Closed tips: the exact tip and target of every closed box under the defaults, with Story and NPC rewards and boss hearts off, and with Skip Planting Beans on.
17. Counts and notes: with the defaults (244 places), everything shuffled (silver on and off), chests off, silver rupees and Random shops, each count equals the census of a prepared seed. A plando item on a shop shelf adds that place. Settings that cannot be planned give 18 boxes.
18. Warning: six starting settings (defaults, everything, chests off with vanilla keys, Random shops with the defaults and with everything, entrances shuffled) times seven sets of unticked boxes. Wherever there was a warning, generation failed for 3 seeds with an error that starts with it (under Random shops, with its first words).
19. Settings that put their own item in a box: for songs on song spots, rewards at the end of dungeons, the Light Arrows key and silver rupees, the box says so ticked and unticked, and no box says it with the setting off. Without a chest that can hold one, the silver rupee paragraph is left out.
20. Workspace: `cargo test --workspace --no-fail-fast` after merging nightly 98eda77, with the game files: 2852 passed, 1 failed, 14 ignored. The failure is `open_world::tests::each_setting_becomes_its_logic_value_its_new_game_defaults_and_a_note`, which fails the same way on plain nightly 98eda77: nightly's tooltip change reworded the note about beds and the test still looks for "Beds offer". The filtered counts above are from before the merge.

## Default output

At an earlier version of this branch a review compared the release build with the release build of nightly 7de5a22: the seed file, the spoiler and the printed output were identical for 6 presets and 5 modes, 3 seeds each. After that commit only the page, its endpoint, the setting's tooltip, tests and docs changed.

After merging nightly 98eda77, the release build against the release build of that nightly, built mod files compared byte for byte:

1. The default settings: identical to the reference list, 306 of 306 files.
2. Pots set to All: seed file, spoiler and all 356 built files identical.
3. Shops set to 4 Items with Skulltulas set to Confident and pooled: seed file, spoiler and all 383 built files identical.

The merge had one conflict, in `settings/list.rs`, where nightly's new Full Wallets tooltip was kept. It also needed one change: the count of script files in `web/src/assets.rs` is now 41, since nightly and this branch each add one.

Hunks outside the feature's own file, and why default seeds are unchanged: `settings/model.rs` (`ticked` flag, false for every other setting), `settings/string.rs` (the new arm only runs for a ticked multi), `slice/support.rs` (reads the setting into `Plan::places`, all ticked by default), `slice/generate.rs` (`prepare` split into `shuffled` and `pooled` with the steps in the same order, `settle`, `check`, `verify`, the plando and vanilla-item tests all return at once when every box is ticked, and two songs-first errors now pass through `advice::explain`, which changes only error text), `slice/place_rules.rs` (a rule that answers nothing when every box is ticked), `slice/advice.rs` (advice only when a box is unticked), `ap/export.rs` and `ap/patch.rs` (`noprog` is false by default and `verify` returns at once when every box is ticked), and the Archipelago world (only the error text, and only when a place is unticked).

## How to test it in the game

Not played. By hand: untick Pots, Crates and Grass, shuffle pots, crates and grass, and build a seed. Use the spoiler to confirm that no item you need is in a pot, crate or tuft of grass, then open some in the game. Untick Chests with `shuffle_silver_rupees` on and open a silver rupee chest. A test plan has not been written for this branch.

## Commit message

```
Choose which kinds of places can hold Key Items

A new section on the Experimental page, Key Item Locations, lists 18 kinds of place, from chests and shops to pots and grass. All of them start ticked. An unticked kind holds no Key Item, an item you may need to beat the game, unless another setting puts it there. It can still hold maps, compasses, 50 and 200 rupees and Deku Stick and Nut upgrades. The list shuffles nothing by itself.

Each open box shows how many places it has. A kind that isn't shuffled is greyed out, and its tooltip says why and, where the page has a switch for it, which setting to change on which page. A click goes there. Tooltips also say when places stay shuffled although their switch is off, and when a song, a Stone or Medallion, Ganon's Boss Key or a Silver Rupee keeps its place ticked or not. A warning in the section says when the ticked places are too few. On a touch screen a tap shows the reasons.

## Cause

Every Key Item may go to every shuffled place, so a seed can hide one in a tuft of grass or a pot. There was no way to keep those places for other items.

## Change

- `progression_places.rs` holds the setting (`progression_places`, number 710), puts every shuffled place in exactly one box, and gives an error naming a place that is in none or two. The rule `unticked` refuses a Key Item at a place of an unticked box. `check` stops a seed early when the ticked places are too few, and `verify` checks the finished placement.
- A stronger setting spares its own item only: a song on a song spot, a Stone or Medallion on a reward spot, Ganon's Boss Key at the Light Arrows cutscene and a Silver Rupee in a chest that can hold one.
- Hearts count as Key Items only when the bridge or Ganon's Boss Key asks for hearts. Tokens count when either asks for tokens, or while a Skulltula House reward that isn't excluded can hold a Key Item.
- `slice/generate.rs`: `prepare` is split into `shuffled` (world, vanilla placement, shuffled places) and `pooled` (item pool, trade items, exclusion check), with the steps in the same order and the entrance choice still between them. `prepare` calls both. So does the new page endpoint, which skips the entrance choice. The callers of `prepare` (`generate_data`, `ap/export.rs`, `ap/patch.rs`) call it as before. With every box ticked the new checks refuse nothing, so default seeds are unchanged. Two songs-first errors now go through `advice::explain`, which only changes error text.
- `slice/support.rs` reads the setting into `Plan::places`, all ticked by default. The rule in `slice/place_rules.rs` then answers nothing, and `slice/advice.rs` adds advice only when a box is unticked.
- `settings/list.rs`, `model.rs` and `string.rs` add the setting with a `ticked` flag no other setting has. The settings string writes only the unticked boxes, so the default string is unchanged, a missing entry reads all ticked and a box added later reads ticked in an old string.
- `settings/export.rs` writes `needs`, `why` and `group` only on choices that have them. `settings/menu.rs` adds the section and `control`, which only the page's tooltips read. `lib.rs` declares the module.
- `ap/export.rs` adds `noprog` to each row, false by default. The Archipelago world refuses another player's progression item at a row where it is true, and its error mentions the list only when such a row exists. `ap/patch.rs` runs `verify`.
- New call `POST /api/settings/places` (`progression_places/page.rs`, `api_generate.rs`, `router.rs`) answers each box's count, tooltip and target setting, and the warning. It writes nothing and places no items. The game data is loaded once and kept. When the settings can't be planned, open boxes get no count. `e2e.rs` holds the call to the same token check as the others.
- `places.js` (new, registered in `assets.rs`) draws the list. `controls.js` greys a closed choice, counts only open ones and gives a list with a default the buttons None and All. Other lists look and behave as before.
- `tooltip.js` can hold a tooltip open after a tap, until a tap elsewhere, a scroll or Escape, and a "?" button now closes only its own tooltip. `menu.js` can jump to a setting on any page and focus it, and search results use the same jump. `menu.css` styles the groups, greyed boxes and held tooltips.
- Old settings strings still parse. The string grows by 8 characters for one unticked box and 35 for all eighteen. No file inside a game pack grows, so no size table entry changes.

## Checked

- The release build has no warnings.
- `cargo test --workspace`: 2852 passed, 1 failed, 14 ignored, with the game files. The failing test, `open_world::tests::each_setting_becomes_its_logic_value_its_new_game_defaults_and_a_note`, fails the same way on `nightly` without this change.
- The table of open boxes agrees with the seed: for the default settings, for nothing shuffled and for everything shuffled, each of 15 settings flipped to every value, a box is open exactly when a shuffled place of it takes a Key Item.
- Each of the 18 boxes unticked alone with everything shuffled, 3 seeds each: no Key Item sits in an unticked place unless another setting puts it there. The default settings with each box unticked in turn build, except Chests, which is refused with its message.
- At an earlier commit of this branch, before the last page changes, the seed file, spoiler and printed output matched nightly 7de5a22 for 6 presets and 5 modes, 3 seeds each.
- Built mod files compared byte for byte with nightly 98eda77: identical for the default settings (306 files), for Pots set to All (356 files) and for Shops set to 4 Items with Skulltulas set to Confident and pooled (383 files).
- Played: nothing. The page was looked at in a browser, with touch only simulated. The Archipelago Python was not run because Archipelago's modules were not installed. The file was only syntax-checked.
```
