# Actor Modifier Tab

Live look and size tuning for actors in a running game. The tab has two sub-tabs, **Color** and **Scale**, and one shared bar above them with the game connection dot, the Longshot PID selector and the **Control this game** button. Both sub-tabs act on the game picked there.

- Address: `#tab=actor_mod&sub=color` and `#tab=actor_mod&sub=scale&kind=<EnemyKind>`. The old `#tab=recolor` address opens **Color**.
- Everything that touches a running game needs `--longshot-mod <dir>` and a controllable game. Without them the spawn buttons are disabled and say why. Browsing, editing and **Save** on **Scale** still work.

## Color

Recolors one actor in the running game and hands back a recipe for the randomizer.

- **Pick an actor:** **Spawn & Freeze** an enemy from the list (or a typed actor name) at a set distance in front of Link, **Scan Nearby** and pick one, or **Use Z-Target**.
- **Tune it:** the Actor Controls card sets `extra_color` (color, alpha, boost) and model scale live, also while the actor is frozen. **Freeze**, **Refresh**, **Reset to Vanilla** and **Daytime (12:00)** help with a steady look.
- **Take it away:** **Copy JSON Recipe** and **Copy Rust Snippet** copy the current values. Nothing is written to disk.
- **Calls:** every action is one `POST /api/recolor/game` with an `op` (`nearby`, `spawn`, `get`, `set`, `diff`, `freeze`, `reset`, `noon`).

### Skin

The card at the top of **Color** colours an enemy's skin part by part. It needs a game folder open in DevTools, and no running game; only saving needs `--longshot-mod`. Nothing loads until the Color tab is first shown.

- **Pick:** filter the enemy list (from `GET /api/skins/enemies`: the `Enemy_*` actor file names, without `_Dictionary` ones, no pack opened; an enemy with no skin says so when picked), choose an enemy (Like Like at first), and a skin when it has more than one. Opening an enemy shows its first skin unchanged, with no parts. Changing the enemy, or a failed load, empties both pictures and the parts at once, and the server's own error sentence is shown. Changing the skin of one enemy keeps the parts of every skin (see **All skins**).
- **Parts:** click the Before picture. The server reads the colour there (`GET /api/skin/pixel?skin=&x=&y=`, x and y from 0 to 1) and the page adds a part: a swatch of the picked colour, a colour box for the colour it should become (it starts as the picked colour), **Reach** (5 to 90, starts at 15, how far from the picked colour still counts; not shown for a grey part), **Darkest** and **Lightest** (0 to 1, darkest never above lightest) and **Remove**. At most 8 parts. A part the skin has no pixels for says "This part matches nothing". **Remove all parts** and **Show original** (the unchanged skin on the right) are beside the copy buttons.
- **Painting:** all colour maths is on the server. While a slider or colour box is dragged the page posts `POST /api/skin/paint` with `full: false` (a small copy), with one request in flight and the newest values sent when it returns. On release it sends `full: true`, which uses the build's own block repaint. An answer for an enemy, skin or values that are no longer current is dropped. Under the pictures, after a full paint, the page says how many blocks the build cannot recolour when `skipped` is over 0. A number box being typed in is not rewritten.
- **All skins:** a recolour is `{name, enemy, skins: {<texture>: [parts]}}`. Each skin of an enemy keeps its own parts while the skin list is switched. **Copy parts to all skins** (shown when the enemy has two or more) gives every skin of the enemy a separate copy of the shown skin's parts, replacing what the others had. **Remove all parts** empties the shown skin only.
- **Undo:** **Undo** and **Redo** buttons, and Ctrl+Z, Ctrl+Y and Ctrl+Shift+Z while the Skin card is on screen and no text box, number box or text area has the cursor (a slider or colour box may have it). One step for each release of a slider or colour, an added part, a removed part, **Copy parts to all skins**, **Remove all parts** and a loaded recolour; a release that changes nothing is no step. A step holds the parts of every skin, so undo also works across a skin switch. At most 100 steps; a new step after an undo drops the redo steps. Changing the enemy starts the steps again. An undo or redo repaints and, with the tick on, sends the skins to the game.
- **Saved recolours:** needs `--longshot-mod`; without it the page says "Saving is off" and greys the buttons. They are kept in `data/skin_recipes.json` of that folder. The list shows `name (enemy)`. **Save** writes the loaded or last saved name again (replacing it), **Save as** writes the name typed in the box and, when that name exists, asks on the page "Replace it?". **Remove** asks once on the page. **Load** picks the enemy and all its parts as one undo step; a skin the game does not have is left out and named, and so is the number of parts over 8, which saving again drops. The page's own question (no browser pop-up) also appears when **Load** or changing the enemy would drop parts that are not saved. A loaded part keeps the colour it was picked at (`rgb`); a recipe from outside the page gets a guessed one.
- **Take it away:** **Copy recipe** copies `{name, enemy, skins: {<texture>: [parts]}}` as JSON (`name` only once a recolour is loaded or saved; only skins with parts), each part `{to, pick, mid, span, light: [low, high]}` (a grey part has no `mid` or `span`). **Copy Rust** gives, for each skin with parts, a line naming the skin (`// <texture>`) and then one line a part: `Tint::new([r, g, b]).band(mid, span).chroma(3.0, 12.0).light(lo, hi)`, or `.grey(6.0, 18.0)` instead of `.band(..).chroma(..)` for a grey part. Copying writes nothing to disk. Copying tries the clipboard, then a hidden text box with the browser's copy command, and when both are refused shows the text in a read-only box, selected, to copy by hand. The skin pictures reach the page as `data:` addresses (the page's security policy allows no `blob:`).
- **Show in game:** the tick **Show in game** puts the painted skin into the running game. It needs a game started with the empty texture pack `local/skin-preview` as a development mod (a playtest launch does this) and the game that DevTools may control (same pick and takeover rule as Color). The server finds the pack in the run folder's `manifest.json` (`environment.LONGSHOT_DEV_MODS`, the folder whose `mod.toml` has `id = "local/skin-preview"` and which holds `textures/`, not a link), paints full size and writes `textures/<skin>.png` through a temporary file in the pack folder. Longshot reads it again within seconds, on every enemy with that skin. The page sends on release of a slider or colour, never while dragging, one request at a time and the newest values last; each release sends only the skins whose parts changed since they were last sent, the shown skin first, one request after the other. A skin whose parts were all removed is sent once more with no parts (the game's own picture comes back) and then not again. Ticking, and a failed send, count every skin as not yet sent (the game may be a new one), so the next send has all skins that have parts. The loop stops when the tick goes off or the enemy changes. Unticked it sends nothing. Changing the enemy while ticked leaves the old enemy's pictures in the pack until **Put back**. **Put back** waits for a send under way, then deletes only the skin pictures this route can have written (`<letters, digits, underscores>_Alb.png`) from `textures/` and unticks; when the server refuses, the page shows its sentence and keeps its record of what was sent, so a second Put back works. A game without the pack answers "This game was started without the skin preview. Start it again from a playtest." The route is refused without `--longshot-mod`, from another origin, and when DevTools is not looking for a game.
- **Calls:** `POST /api/skin/live` with `{op: "status"}`, `{op: "show", skin, parts}` or `{op: "clear"}` answers `{ready, text}`. `GET /api/skins?kind=<Enemy_...>` gives `{kind, model, skins: [{name, w, h}]}`, `GET /api/skin.png?name=<texture>` gives one skin as a PNG, `GET /api/skin/pixel` gives `{rgb, hue, chroma, light, pick}` and `POST /api/skin/paint` gives `{w, h, png, blocks, skipped, changed, empty}`. The pictures come from the open game and are never saved or committed.
- **Recipe calls:** `GET /api/skin/recipes` gives `{recipes: [..]}` sorted by name. `POST /api/skin/recipes` with `{op: "save", recipe, replace}` or `{op: "remove", name}` answers the new list. Both need `--longshot-mod` (404 without), and the POST only from the page's own origin. A name that exists is refused with 409 unless `replace` is true; a missing name on remove is 404. The recipe's name is 1 to 60 characters, not blank, with no control characters; the enemy and each texture are letters, digits and underscores; each skin's parts go through the same check as `POST /api/skin/paint` (at most 8 a skin) and the recipe holds at least one part, at most 64 skins, and at most 500 recipes are kept. The file is written to a temporary file beside it and renamed, sorted by name, one part a line; keys this code does not know (in the file, or in a replaced recipe) are kept. A file that cannot be read, is not JSON or does not hold recipes with names is answered with an error (422, or 500 when it cannot be opened) and is never overwritten.
- **Tests:** `devtools/page/test/skin.test.mjs` (undo and redo, the 100 limit, parts kept per skin, copy to all, keys, the questions on the page, save, load, remove, every skin sent to the game) and `skin_recipes::` and `api::` tests in Rust, on a temporary folder. Not yet seen in a browser with a real mouse drag, Ctrl+Z on the real page, or a saved file reloaded after a restart.

## Scale

Edits the size tiers that Random Enemy Sizes uses, one enemy at a time.

- **Picker (left):** every enemy in `enemy_sizes.json` with its name, vanilla body size and tier summary. Filter by name, kind or sized actor, show hand-tuned enemies only, and sort by vanilla size, name or hand-tuned first.
- **Tier rows:** each row is a tier badge (`XS`, `S`, `L`, `XL`), a slider across almost the whole row, a small number box with an `x`, and a warning mark when the value is outside the recommended range. There are no checkboxes.
- **Logarithmic track:** every slider runs from 0.05 to 5 on a log scale with 1 at exactly the middle: 0.05 to 1 fills the left half and 1 to 5 the right half, so 0.224 sits at 25% and 2.236 at 75%. A vertical line marked `1x` crosses every track at the middle, to show how far each thumb is from vanilla size. The slider maps back to a scale rounded to 3 decimals, and every 3-decimal scale from 0.05 to 5 maps back to itself. The number box takes values the track cannot show, up to 20.
- **Hard rules:** `XS` and `S` stay from 0.05 to 0.999, and `L` and `XL` from 1.001 to 20. The slider and number box stop there, and the server refuses anything past them.
- **Recommended range (soft):** each enemy also has a recommended range, from the same physical floor and ceiling `gen_enemy_sizes.py` uses: a sized enemy stays from 0.35 m to 8 m tall or wide. So `XS` and `S` start at 0.35 m divided by the vanilla body size (at least 0.05), and `L` and `XL` end at 8 m divided by it (at most 5). The track greys out the parts outside it, in the same log positions as the thumb. Dragging, typing and **Save** all still work there: the row shows a warning mark and a line under it such as "XL 4.5x makes this 4.00 m enemy 18.00 m, over the recommended 8 m largest. Save still takes it." Hovering the slider explains the range. An enemy with no vanilla body size has no recommended size range, only 0.05 to 0.999 and 1.001 to 5.
- **Tiny enemies:** an enemy at 0.35 m or smaller, such as Tailpasaran (0.26 m), has no recommended `XS` or `S`, so their whole small track is grey. Their unsaved scales still start at 0.5 and 0.75, never 0.999, and any value warns but saves.
- **Tiers an enemy lacks:** a tier with no saved entry shows its row dimmed, at the default scale (`XS` 0.5, `S` 0.75, `L` 1.414, `XL` 2). Dragging or clicking its slider, or typing a number, adds it. Clicking the badge of an added, unsaved tier drops it again; clicking the badge of an omitted `S` or `L` adds it at the square root of `XS` or `XL` when that is on. A saved tier cannot be removed here. `M` is the vanilla enemy at scale 1 and is not stored.
- **Saved values outside the range:** a saved scale outside the enemy's recommended range, such as one written from an older body size, shows as it is, with the warning. It is not counted as an unsaved change.
- **Auto S/L from XS/XL:** sets `S` to the square root of `XS` and `L` to the square root of `XL`, rounded to 3 decimals.
- **Stat multipliers:** a closed **Stat multipliers** section under the sliders holds the table with the body size and the six multipliers (`hp_mult`, `damage_mult`, `speed_mult`, `turn_speed_mult`, `attack_interval_mult`, `sight_mult`) each scale gives, exactly as **Save** writes them. It stays open or closed across enemies.
- **Save:** writes only the changed tiers and marks them hand-tuned. **Save** is disabled while a save is running, and a slider moved during that time stays unsaved. **Revert** returns to the saved scales. Picking another enemy drops unsaved edits and the status line names the dropped tiers.

### Visual preview and Playtest hitbox

The two spawn cards answer different questions.

| | Visual preview | Playtest hitbox |
|---|---|---|
| Spawns | the vanilla enemy; for a custom `Enemy_C_*` kind, its vanilla `base` actor | the cloned `Enemy_C_<Tier>_<Stem>` actor from the loaded mod |
| Size comes from | the slider, saved or not | the scale the mod was built with |
| Hitbox and stats | vanilla | scaled |
| Needs a mod rebuild | no | yes |
| Calls | `POST /api/game/spawn`, then `POST /api/recolor/game` (`set` `scale`) | `POST /api/game/spawn` |

- **Custom kinds:** a custom kind such as `Enemy_C_MoblinClub` exists only in a mod built with that custom enemy, so spawning it in another game fails. Visual preview spawns its vanilla `base` from `enemy_kinds.json` (`Enemy_Moblin_Club`), which has the same model. The card names the actor it spawns.
- **Where they land:** each spot in front of Link is sent with `"ground": true`. The server moves it onto the map's floor there, 0.5 m above it, using the map's collision: the floor nearest Link's height, from 6 m above to 30 m below him. With no floor found it goes 1.5 m above Link's height, and the status line says so. Both cards land this way.
- **Visual preview:** **Spawn XS** to **Spawn XL** place one enemy, and **Spawn Lineup (XS–XL)** places all five side by side in front of Link. Dragging a slider afterwards resizes that tier's preview live. The resize calls go through one queue, so only the latest value per actor is sent. Picking another enemy during a spawn stops the run, and the actors already spawned are no longer resized.
- **Playtest hitbox:** use it to judge how the size plays. Save, build a mod with `feature-random-enemy-sizes` from the saved file, load it in the game, then spawn the clone. When the loaded mod lacks the clone, or the slider differs from the saved scale, the card says so.

## `GET /api/enemies/sizes`

Read only. Works without `--longshot-mod`.

```
{"found": true, "path": "<shown path>/enemy_sizes.json", "weights": {...}, "kinds": [
  {"kind": "Enemy_Amos", "name": "Armos", "base": null, "body_size": 1.925, "hand_tuned": false,
   "limits": {"XS": {"min": 0.182, "max": 0.999}, "S": {...}, "L": {"min": 1.001, "max": 4.156}, "XL": {...}}, "tiers": {
    "XS": {"actor": "Enemy_C_XS_Amos", "scale": 0.4, "hp_mult": 0.4, "damage_mult": 0.577, "speed_mult": 1.51,
           "turn_speed_mult": 1.51, "attack_interval_mult": 0.662, "sight_mult": 0.76, "overrides": {...}, "hand_tuned": false}
  }}
]}
```

- `name`, `base` and `body_size` come from `enemy_kinds.json` beside the file (`body_size` is the larger of twice `body.radius` and `body.height`). Each is `null` when the kind, its base or its body is missing.
- `limits` gives each tier's recommended scale, which the page shows as grey zones and warnings. POST does not enforce it. Small tiers: from the larger of 0.05 and 0.35 m divided by `body_size`, to 0.999. Large tiers: from 1.001 to the smaller of 5 and 8 m divided by `body_size`. Both are rounded to 3 decimals as `gen_enemy_sizes.py` rounds, so every scale it writes is inside. With no `body_size` the limits are 0.05 to 0.999 and 1.001 to 5. A body of 0.35 m or less gets 0.999 to 0.999 for the small tiers, meaning no small scale is recommended.
- A missing file answers 200 with `"found": false`, the path that was tried and an empty `kinds`. With no data folder at all `path` is `null`. A file that is not JSON or has no `kinds` object answers 422.

## `POST /api/enemies/sizes`

Body: `{"kind": "Enemy_Amos", "tiers": {"XS": {"scale": 0.35}, "XL": {"scale": 3.333}}}`. Reply: `{"ok": true, "path": ..., "kind": {the row as GET shows it}}`.

- Each given tier gets the scale rounded to 3 decimals, the six multipliers recomputed from it (exponents 1.0, 0.60, -0.45, -0.45, 0.45, 0.30, as in `gen_enemy_sizes.py`) and `"hand_tuned": true`. Its `actor` and `overrides` are kept. A new tier gets the actor name `Enemy_C_<Tier>_<Stem>` and empty overrides.
- `version`, `weights`, `kinds_from`, every other kind and every tier not named stay as they were. The file is written to `enemy_sizes.json.tmp`, flushed to disk and renamed over the old file.
- Origin-checked like the other save routes (403), JSON only (415). 400 for a bad body: no kind, no tiers, an unknown tier, a scale that is not a number, outside 0.05 to 20, or on the wrong side of 1 after rounding. A scale outside the kind's `limits` is saved. 404 when no data folder is set, the file is missing or the kind has no entry.

## `POST /api/game/spawn` with `ground`

Scale sends `{"kind": ..., "at": [x, y, z], "ground": true}`. With `ground` true the server looks up the floor heights at `x`, `z` in the game's map (by its name, else another map of the same family, child or adult), using the open game's collision. It keeps the one nearest `y` from 6 m above to 30 m below, and spawns 0.5 m above it. With no floor there, or no game folder open, it spawns 1.5 m above `y`. The reply adds `"at"` (the spot used) and `"ground"` (`"floor"` or `"link"`). Without `ground`, or with `false`, the spot is used as given, as the Gold Skulltula and map spawns need. A `ground` that is not true or false answers 400.

## Data path rule

Both routes use the first folder in this list that fits:

1. The **Data path** from Settings (`--data`), when it holds `enemy_sizes.json`, `enemy_kinds.json`, `enemy_placements.json` or `gates.json`.
2. With `--longshot-mod <dir>`: the `data/` folder of the ootrr worktree named in `<dir>/data/enemy-tables-source.json`, when it holds one of those files.
3. The Logic Editor data folder: the Data path, else `OOTRR_DATA_DIR`, else `data/` beside the working folder or the program.

`<dir>/data/` of `--longshot-mod` is never used, at any step, even when it is set as the Data path or holds its own `enemy_sizes.json`. That copy is not what the randomizer builds from. When nothing else fits, GET answers `"found": false` and POST answers 404.
