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
