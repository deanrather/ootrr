# Flags Tab (Global GameData Flag Explorer)

Searchable whole-game index of `GameData` flags built lazily on first open from `GameData/GameDataList.Product.*.byml.zs`, `RSDB/Challenge.Product.*.rstbl.byml.zs`, `Logic/*.ainb`, `Banc/*/*.bcett.byml.zs`, `Event/EventFlow/*.bfevfl.zs`, and recovered Murmur3 names (`data/flag_names.tsv`).

## What You Can Inspect

- **Search & Filter:** Filter by flag name, hex hash, decimal hash, type (`Bool`, `BoolExp`, `Int`, `Float`, `Enum`, `String`), or cross-reference source (`Has Writers`, `Has Readers`, `EventFlow`, `Banc Actors`).
- **Flag Detail Inspector:** Click any flag to see its Murmur3 hash, type, default value, save-file status, `BoolExp` formula operands (clickable), and every static **Writer** and **Reader** across the entire game.
- **Cross-Jumping:** Jump directly from any writer or reader row to the exact actor on the **3D Map**, the **Logic Graph** group, or the **EventFlow** graph.
- **Deep Links:** Supports `#tab=romfs&sub=flags&q=...&filter=...&flag=<name_or_hash>` (the Flags table lives under **`RomFS` -> `Flags`**; legacy `#tab=flags&...` links redirect). Clicking any GameData flag inside a Graph node's details card opens that flag directly here.

## Backend Endpoints

| Endpoint | Description |
|---|---|
| `GET /api/flags/summary` | Returns counts, type breakdown, and the summary table for all indexed flags |
| `GET /api/flags/detail?q=<name_or_hash>` | Returns metadata, `BoolExp` operands, and full writer/reader cross-references for one flag |

| `GET /api/flags/live?since=<seq>&flags=<hex,...>` | Returns flag changes after `seq` in the running game, and the current value of up to 64 named hashes. Needs `--longshot-mod` |

## Live Values

While the tab is open, **Changed while you play** lists each flag the running game changes, newest first, with its old and new value and how often it changed. Hover a row for its last 12 changes; click it for its writers and readers. **Hide noisy** (on by default) leaves out flags that changed 12 times within 15 seconds, such as timers. The **Changed** chip filters the table to flags seen changing, and the `Live` column shows the value of the rows on screen.

- **How it reads the game:** `flag_watch.rs` starts Longshot's own HTTP server (`mod mcp --http 127.0.0.1:0 --read-only`) for the game DevTools is attached to, and subscribes with its `watch` tool. The server stops 180 seconds after the last request, or when DevTools exits.
- **Which game:** the one picked in **Settings -> Running game**. It needs a control pipe. When that game is missing from the playtest tools' game list, DevTools reads the list again at most once a second (otherwise every 15 seconds), so a restarted game is found within a second or two.
- **Each change** in `changes` has `seq`, `t`, `hex`, `old` and `new`, plus `map`, `pos` (`[x, y, z]` in metres) and `event` (an event was playing) of the game sample that reported it; each is `null` when the sample had none. `old` is the last value the change stream gave, so the asked-for values the `Live` column reads never make `old` equal `new`. The one exception is a flag's first change when only the `Live` column has given a value for it so far.
- **States:** `state` is `off`, `starting`, `on`, `failed` or `restarting`. `restarting` (with `why` "game restarting") runs from the moment the followed game closes until the next one is followed. After 60 seconds without a new game it gives way to `off` or `failed` and their reason.
- **Limits:** `BoolExp` flags have no live value. `Float` and `String` changes are not reported, though their value shows in the `Live` column. A flag that changes and changes back between two scans is missed. The game reports at most 32 changes in one sample; the bar shows how many were missed.

## Backlog

1. Highlight currently executing `EventFlow` and `AiGroup` nodes in real time in the **Graph** tab.
