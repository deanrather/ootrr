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

- **Skin names:** a skin is a colour texture of the enemy's model, named `<letters, digits, underscores>_Alb`, or `_Alb.` and a number of 1 or 2 digits. Every call checks this one rule, so no path gets through.
- **Numbered skins:** some textures come in variants the model's animation picks from (Iron Knuckle armour `Mt_Armor_Enemy_IronKnuckle_Silver_Alb.0` to `.2`, Guay body `.0` and `.1`); the model names only one, and the list shows every variant the game has a `Tex/` file for, in number order, each a skin of its own.

- **Pick:** filter the enemy list (from `GET /api/skins/enemies`: the `Enemy_*` actor file names, without `_Dictionary` ones, no pack opened; an enemy with no skin says so when picked), choose an enemy (Like Like at first), and a skin when it has more than one. Opening an enemy shows its first skin unchanged, with no parts. Changing the enemy, or a failed load, empties both pictures and the parts at once, and the server's own error sentence is shown. Changing the skin of one enemy keeps the parts of every skin (see **All skins**).
- **Parts:** click the Before picture. The server reads the colour there (`GET /api/skin/pixel?skin=&x=&y=`, x and y from 0 to 1) and the page adds a part: a swatch of the picked colour, a colour box for the colour it should become, **Reach** (5 to 90, starts at 15, how far from the picked colour still counts; not shown for a grey part), **Darkest** and **Lightest** (0 to 1, darkest never above lightest) and **Remove**. At most 8 parts. A part the skin has no pixels for says "This part matches nothing". **Remove all parts** and **Show original** (the unchanged skin on the right) are beside the copy buttons.
- **No colour until chosen:** a new part has no new colour, so picking it changes nothing on the After picture. Its card says "Choose a colour" beside the colour box, which opens at the picked colour; the part takes its colour from the box's first change. Such a part goes to the server without `to`, in its place in the list, so the indices of `empty` still match the cards. **Save**, **Copy recipe** and **Copy Rust** refuse while any part of any skin has no colour, naming it ("Part 2 of <skin> has no new colour yet. Choose one, or remove the part."). **Show in game** leaves such a part out. Undo, redo and the unsaved-parts check count "no colour" as a value of its own.
- **Loading:** while the enemy list, the skin list or a skin picture is being fetched, both picture boxes say "Loading", without a break from the enemy list to the first skin; 1.5 s after it starts they add "The first load after a restart takes about 10 seconds." A box with no picture shows no broken-image mark or alt text and keeps its size. After an error they say nothing and the error sentence is shown. Each picture box keeps the skin's own width-to-height shape, so it does not change size when the Before picture is swapped for a smaller preview; a click is read as a share of the box.
- **Pick preview:** after the mouse rests about 120 ms on the Before picture, the page asks `POST /api/skin/pick` with `{skin, parts, at: [x, y], reach: 15}` (the Reach a new part starts with) and shows the answer in the Before box: what a click there would pick stays bright, the rest dims. With 8 parts nothing is sent. While the mouse is on a part's card, and while its **Reach**, **Darkest** or **Lightest** is dragged or typed in, the Before box shows `{part: i}`, what that part takes. One request is in flight, and the newest place or part is sent when it returns. Leaving the picture, a click (again once the part is added), another skin or enemy, and leaving the card (unless a slider is still held) bring the plain picture back, and so do letting go of the slider anywhere on the page, a cancelled pointer, and a number box losing the cursor (unless the mouse is still on the card). An answer for another skin, another look or another number of parts is dropped; a refused pick shows the server's sentence.
- **Painting:** all colour maths is on the server. While a slider or colour box is dragged the page posts `POST /api/skin/paint` with `full: false` (a small copy), with one request in flight and the newest values sent when it returns. On release it sends `full: true`, which uses the build's own block repaint. An answer for an enemy, skin or values that are no longer current is dropped. Under the pictures, after a full paint, the page says how many blocks the build cannot recolour when `skipped` is over 0. A number box being typed in is not rewritten.
- **All skins:** a recolour is `{name, enemy, skins: {<texture>: [parts]}}`. Each skin of an enemy keeps its own parts while the skin list is switched. **Copy parts to all skins** (shown when the enemy has two or more) gives every skin of the enemy a separate copy of the shown skin's parts, replacing what the others had. **Remove all parts** empties the shown skin only.
- **Undo:** **Undo** and **Redo** buttons, and Ctrl+Z, Ctrl+Y and Ctrl+Shift+Z while the Skin card is on screen and no text box, number box or text area has the cursor (a slider or colour box may have it). One step for each release of a slider or colour, an added part, a removed part, **Copy parts to all skins**, **Remove all parts** and a loaded recolour; a release that changes nothing is no step. A step holds the parts of every skin, so undo also works across a skin switch. At most 100 steps; a new step after an undo drops the redo steps. Changing the enemy starts the steps again. An undo or redo repaints and, with the tick on, sends the skins to the game.
- **Saved recolours:** needs `--longshot-mod`; without it the page says "Saving is off" and greys the buttons. They are kept in `data/skin_recipes.json` of that folder. The list shows `name (enemy)`. **Save** writes the loaded or last saved name again (replacing it), **Save as** writes the name typed in the box and, when that name exists, asks on the page "Replace it?". **Remove** asks once on the page. **Load** picks the enemy and all its parts as one undo step; a skin the game does not have is left out and named, and so is the number of parts over 8, which saving again drops. The page's own question (no browser pop-up) also appears when **Load** or changing the enemy would drop parts that are not saved. A loaded part keeps the colour it was picked at (`rgb`); a recipe from outside the page gets a guessed one.
- **Take it away:** **Copy recipe** copies `{name, enemy, skins: {<texture>: [parts]}}` as JSON (`name` only once a recolour is loaded or saved; only skins with parts), each part `{to, pick, mid, span, light: [low, high]}` (a grey part has no `mid` or `span`). **Copy Rust** gives, for each skin with parts, a line naming the skin (`// <texture>`) and then one line a part: `Tint::new([r, g, b]).band(mid, span).chroma(3.0, 12.0).light(lo, hi)`, or `.grey(6.0, 18.0)` instead of `.band(..).chroma(..)` for a grey part. Copying writes nothing to disk. Copying tries the clipboard, then a hidden text box with the browser's copy command, and when both are refused shows the text in a read-only box, selected, to copy by hand. The skin pictures reach the page as `data:` addresses (the page's security policy allows no `blob:`).
- **Show in game:** the tick **Show in game** puts the painted skin into the running game. It needs a game started with the empty texture pack `local/skin-preview` as a development mod (a playtest launch does this) and the game that DevTools may control (same pick and takeover rule as Color). The server finds the pack in the run folder's `manifest.json` (`environment.LONGSHOT_DEV_MODS`, the folder whose `mod.toml` has `id = "local/skin-preview"` and which holds `textures/`, not a link), paints full size and writes `textures/<skin>.png` through a temporary file in the pack folder. A numbered skin keeps its number (`textures/Mt_Armor_Enemy_IronKnuckle_Silver_Alb.1.png`): Longshot takes only `.png` off the file name, and the game's texture is named with its number. Longshot reads it again within seconds, on every enemy with that skin. The page sends on release of a slider or colour, never while dragging, one request at a time and the newest values last; each release sends only the skins whose parts changed since they were last sent, the shown skin first, one request after the other. A skin whose parts were all removed is sent once more with no parts (the game's own picture comes back) and then not again. Ticking, and a failed send, count every skin as not yet sent (the game may be a new one), so the next send has all skins that have parts. The loop stops when the tick goes off or the enemy changes. Unticked it sends nothing. Changing the enemy while ticked leaves the old enemy's pictures in the pack until **Put back**. **Put back** waits for a send under way, then deletes only the skin pictures this route can have written (`<skin name>.png`, by the rule under **Skin names**) from `textures/` and unticks; when the server refuses, the page shows its sentence and keeps its record of what was sent, so a second Put back works. A game without the pack answers "This game was started without the skin preview. Start it again from a playtest." The route is refused without `--longshot-mod`, from another origin, and when DevTools is not looking for a game.
- **Calls:** `POST /api/skin/live` with `{op: "status"}`, `{op: "show", skin, parts}` or `{op: "clear"}` answers `{ready, text}`. `GET /api/skins?kind=<Enemy_...>` gives `{kind, model, skins: [{name, w, h}]}`, `GET /api/skin.png?name=<texture>` gives one skin as a PNG, `GET /api/skin/pixel` gives `{rgb, hue, chroma, light, pick}` and `POST /api/skin/paint` gives `{w, h, png, blocks, skipped, changed, empty}`. The pictures come from the open game and are never saved or committed. A part in `parts` is `{to, pick, mid, span, light, area}`. `area` is `[left, top, right, bottom]`, each from 0 to 1, left below right and top below bottom; anything else is refused naming the part ("part 0: area must be ..."), and without it the part covers the whole skin. A part with an area measures its colour range on the pixels inside the box only and changes nothing outside it: the small copy decides pixel by pixel, the full paint block by block (a block belongs to the area when its centre is inside), on every mip level. The full paint refuses an area on a texture whose mip levels it cannot place, in one sentence.
- **Pick call:** `POST /api/skin/pick` answers `{w, h, png, taken}` on the small copy: the skin at a quarter of its brightness, brought back by the part's own weight where that part wins against the others (the paint's rule, the first on a tie), and `taken` the pixels it wins. A part with an `area` lights only inside it; the part `at` adds has none. It reads only, from the page's own origin. The server refuses a part with no colour in a saved recolour and in `POST /api/skin/live` ("part N has no new colour yet"); the page leaves such a part out before it sends.
- **Recipe calls:** `GET /api/skin/recipes` gives `{recipes: [..]}` sorted by name. `POST /api/skin/recipes` with `{op: "save", recipe, replace}` or `{op: "remove", name}` answers the new list. Both need `--longshot-mod` (404 without), and the POST only from the page's own origin. A name that exists is refused with 409 unless `replace` is true; a missing name on remove is 404. The recipe's name is 1 to 60 characters, not blank, with no control characters; the enemy is letters, digits and underscores, and each texture a skin name; each skin's parts go through the same check as `POST /api/skin/paint` (at most 8 a skin, `area` included, which is saved and loaded as sent; a recolour without it reads and writes as before) and the recipe holds at least one part, at most 64 skins, and at most 500 recipes are kept. The file is written to a temporary file beside it and renamed, sorted by name, one part a line; keys this code does not know (in the file, or in a replaced recipe) are kept. A file that cannot be read, is not JSON or does not hold recipes with names is answered with an error (422, or 500 when it cannot be opened) and is never overwritten.
- **Tests:** `devtools/page/test/skin.test.mjs` (undo and redo, the 100 limit, parts kept per skin, copy to all, keys, the questions on the page, save, load, remove, every skin sent to the game, parts with no colour, Loading, the pick preview on hover and on a part's card, with a stubbed `fetch` and clock) and `skin_recipes::` and `api::` tests in Rust, on a temporary folder. Not yet seen in a browser with a real mouse drag, Ctrl+Z on the real page, or a saved file reloaded after a restart.

## Scale

Edits the size tiers that Random Enemy Sizes uses, one enemy at a time.

- **Picker (left):** every enemy in `enemy_sizes.json` with its name, vanilla body size and tier summary. Filter by name, kind or sized actor, show hand-tuned enemies only, and sort by vanilla size, name or hand-tuned first.
- **Tiers:** `XS` and `S` take a scale from 0.05 to below 1. `L` and `XL` take a scale above 1 up to 20. `M` is the vanilla enemy at scale 1 and is not stored. A tier the enemy lacks can be ticked on. A saved tier cannot be removed here.
- **Auto S/L from XS/XL:** sets `S` to the square root of `XS` and `L` to the square root of `XL`, rounded to 3 decimals.
- **Readout:** the table shows the body size and the six stat multipliers (`hp_mult`, `damage_mult`, `speed_mult`, `turn_speed_mult`, `attack_interval_mult`, `sight_mult`) each scale gives, exactly as **Save** writes them.
- **Save:** writes only the changed tiers and marks them hand-tuned. **Save** is disabled while a save is running, and a slider moved during that time stays unsaved. **Revert** returns to the saved scales. Picking another enemy drops unsaved edits and the status line names the dropped tiers.

### Visual preview and Playtest hitbox

The two spawn cards answer different questions.

| | Visual preview | Playtest hitbox |
|---|---|---|
| Spawns | the vanilla enemy | the cloned `Enemy_C_<Tier>_<Stem>` actor from the loaded mod |
| Size comes from | the slider, saved or not | the scale the mod was built with |
| Hitbox and stats | vanilla | scaled |
| Needs a mod rebuild | no | yes |
| Calls | `POST /api/game/spawn`, then `POST /api/recolor/game` (`set` `scale`) | `POST /api/game/spawn` |

- **Visual preview:** **Spawn XS** to **Spawn XL** place one enemy, and **Spawn Lineup (XS–XL)** places all five side by side in front of Link. Dragging a slider afterwards resizes that tier's preview live. The resize calls go through one queue, so only the latest value per actor is sent. Picking another enemy during a spawn stops the run, and the actors already spawned are no longer resized.
- **Playtest hitbox:** use it to judge how the size plays. Save, build a mod with `feature-random-enemy-sizes` from the saved file, load it in the game, then spawn the clone. When the loaded mod lacks the clone, or the slider differs from the saved scale, the card says so.

## `GET /api/enemies/sizes`

Read only. Works without `--longshot-mod`.

```
{"found": true, "path": "<shown path>/enemy_sizes.json", "weights": {...}, "kinds": [
  {"kind": "Enemy_Amos", "name": "Armos", "body_size": 1.925, "hand_tuned": false, "tiers": {
    "XS": {"actor": "Enemy_C_XS_Amos", "scale": 0.4, "hp_mult": 0.4, "damage_mult": 0.577, "speed_mult": 1.51,
           "turn_speed_mult": 1.51, "attack_interval_mult": 0.662, "sight_mult": 0.76, "overrides": {...}, "hand_tuned": false}
  }}
]}
```

- `name` and `body_size` come from `enemy_kinds.json` beside the file (`body_size` is the larger of twice `body.radius` and `body.height`). Both are `null` when the kind or its body is missing.
- A missing file answers 200 with `"found": false`, the path that was tried and an empty `kinds`. With no data folder at all `path` is `null`. A file that is not JSON or has no `kinds` object answers 422.

## `POST /api/enemies/sizes`

Body: `{"kind": "Enemy_Amos", "tiers": {"XS": {"scale": 0.35}, "XL": {"scale": 3.333}}}`. Reply: `{"ok": true, "path": ..., "kind": {the row as GET shows it}}`.

- Each given tier gets the scale rounded to 3 decimals, the six multipliers recomputed from it (exponents 1.0, 0.60, -0.45, -0.45, 0.45, 0.30, as in `gen_enemy_sizes.py`) and `"hand_tuned": true`. Its `actor` and `overrides` are kept. A new tier gets the actor name `Enemy_C_<Tier>_<Stem>` and empty overrides.
- `version`, `weights`, `kinds_from`, every other kind and every tier not named stay as they were. The file is written to `enemy_sizes.json.tmp`, flushed to disk and renamed over the old file.
- Origin-checked like the other save routes (403), JSON only (415). 400 for a bad body: no kind, no tiers, an unknown tier, a scale that is not a number, outside 0.05 to 20, or on the wrong side of 1 after rounding. 404 when no data folder is set, the file is missing or the kind has no entry.

## Data path rule

Both routes use the first folder in this list that fits:

1. The **Data path** from Settings (`--data`), when it holds `enemy_sizes.json`, `enemy_kinds.json`, `enemy_placements.json` or `gates.json`.
2. With `--longshot-mod <dir>`: the `data/` folder of the ootrr worktree named in `<dir>/data/enemy-tables-source.json`, when it holds one of those files.
3. The Logic Editor data folder: the Data path, else `OOTRR_DATA_DIR`, else `data/` beside the working folder or the program.

`<dir>/data/` of `--longshot-mod` is never used, at any step, even when it is set as the Data path or holds its own `enemy_sizes.json`. That copy is not what the randomizer builds from. When nothing else fits, GET answers `"found": false` and POST answers 404.
