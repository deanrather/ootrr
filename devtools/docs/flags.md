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
| `GET /api/graph/live?map=<name>&mod=<as /api/graph/map>&key=<group key>&since=<seq>` | Returns the live pin values of one logic group's actor nodes and the values of its flag nodes in the running game, and their changes after `seq`. Needs `--longshot-mod` |
| `GET /api/graph/active?mod=<as /api/graph/map>` | Returns the logic groups of the running game's map that are in use: at least one of their actors is in the game's actor list. Needs `--longshot-mod` |

## Live Values

While the tab is open, **Changed while you play** lists each flag the running game changes, newest first, with its old and new value ("first seen" when the game gave no old value), its origin (first writer, else first reader; click to open it; `…` until a good answer, and a refused or failed request is asked again at the next poll), Link's map at the change, and how often it changed. A change whose old value equals its new one is left out. Hover a row for its last 12 changes; click it for its writers and readers. **Timeline** switches to one row per change (the last 2000), with map and position. **Mark** (with an optional label) draws a line in the list, and **Since mark** hides what came before the last one. **Hide noisy** (on by default) leaves out flags that changed 12 times within 15 seconds, such as timers; it, **Bool only**, **Saved only** (flags the save file keeps) and **Hide** work in both views. While a mouse button is down on the list it is not redrawn, so a click lands on the row it started on; it is redrawn after the release. A game restart keeps the list and draws a "new game" line; until then the pill says `Live: restarting`. The **Changed** chip filters the table to flags seen changing, and the `Live` column shows the value of the rows on screen.

- **How it reads the game:** `flag_watch.rs` starts Longshot's own HTTP server (`mod mcp --http 127.0.0.1:0 --read-only`) for the game DevTools is attached to, and subscribes with its `watch` tool. The server stops 180 seconds after the last request, or when DevTools exits.
- **Which game:** the one picked in **Settings -> Running game**, else the one DevTools is attached to. It needs a control pipe. A live request never searches every process for a game: with none picked or attached it answers `no running game is connected`, and the main page's `/api/live` poll (once a second, whatever the tab) finds and attaches a new one. When that game is missing from the playtest tools' game list, DevTools reads the list again at most once a second (otherwise every 15 seconds), so a restarted game is found within a second or two.
- **Each change** in `changes` has `seq`, `t`, `hex`, `old` and `new`, plus `map`, `pos` (`[x, y, z]` in metres) and `event` (an event was playing) of the game sample that reported it; each is `null` when the sample had none. `old` is the last value the change stream gave, so the asked-for values the `Live` column reads never make `old` equal `new`. The one exception is a flag's first change when only the `Live` column has given a value for it so far.
- **States:** `state` is `off`, `starting`, `on`, `failed` or `restarting`. `restarting` (with `why` "game restarting") runs from the moment the followed game closes until the next one is followed. After 60 seconds without a new game it gives way to `off` or `failed` and their reason.
- **Limits:** `BoolExp` flags have no live value. `Float` and `String` changes are not reported, though their value shows in the `Live` column. A flag that changes and changes back between two scans is missed. The game reports at most 32 changes in one sample; the bar shows how many were missed.

## Live Logic Groups

`/api/graph/live` uses the same game, server and state words as `/api/flags/live`. It answers `state`, `why`, `pid`, `run`, `map` (the game's map), `on_map`, `seq`, `nodes` and `changes`.

- **What it reads:** while the Graph tab asks (at least once every 10 seconds), the session lists the game's actors (`actor list`) at once when the group is first asked, when the map changes and when an actor answers `not_found`, and again 5 seconds after the last list was answered or refused, so actors that load later are found. A refused list changes nothing: the nodes stay and the next try is 5 seconds later. A new list keeps the round and the place in it, and an actor with the same key keeps its values. It then reads each of the group's actors with `bb <key> list`, one at a time, starting a round at most 4 times a second. The group's flag nodes come from one more `watch` with their hashes, at most 64. Flag samples are taken between two reads. Ten seconds after the last request it stops reading and ends that `watch`. Two pages asking for different groups do not settle on one: each request switches the session to its own group, with a new `run`, and clears the other group's values, so both pages keep starting over.
- **Nodes:** an actor node is `{"pins": {<pin>: <value>}, "t"}`, a flag node `{"flag", "value", "t"}`; `t` is the time of the last read in ms. A pin's name is found from its key (`MurmurHash3(name) xor plug_type`, 0 to 2 inputs, 7 to 9 outputs). A bool input with no wire is left out, because the game always reads 1 there. One actor that is 2 or more nodes gives its values to each of them. A node the game does not have is left out: `Area` nodes never appear, and a node leaves when its actor is missing from a new list or still answers `not_found` after one. When it comes back it starts afresh.
- **Changes:** `{seq, t, node, pin, old, new}`. A flag node's change has `pin` `value`. The first value of a pin and a new actor key for the same placement log no change.
- **`run`:** changes whenever the asked group, its map, its `mod`, the game or its run changes. Values and changes from before are then gone and `seq` starts again from 0: the page asks again with `since=0` when `run` differs from the last answer.
- **`on_map`:** true when the game's map is the group's own scene or a variant of it. A `GoronCity_Child` group is on the map in `GoronCity_Child`, whether `map` was asked as `GoronCity` or `GoronCity_Child`, and not in `GoronCity_Adult`.

### Groups in use

`/api/graph/active` uses the same game, server and state words. It answers `state`, `why`, `pid`, `map` (the game's map, or `null`), `listed` (false until the first actor list on this map), `capped` (the game cut the list at 1024 rows) and `groups`, each `{key, actor, loaded, of, distance, changed}`.

- **In use** means that an actor of the group is loaded: one of its actor nodes has a placement that is in the game's `actor list`. It does not say that the group's logic ran.
- **Which groups:** those of the game's map's own scene (`GoronCity_Child_V2` gives the `GoronCity_Child` groups), worked out once per game map and `mod` and kept.
- **Each group:** `key` as `/api/graph/index` gives it. `actor` is the type of its nearest loaded actor, one that is not `EventProxyRequestActor` when another is loaded. `loaded` and `of` count placements. `distance` is the nearest of them in metres from Link (`null` when the game gave none). `changed` is the time (ms) of the last change of a flag one of its nodes names, or `null`. Nearest first, `null` last, then by key.
- **Reading:** while this route is asked (at least once every 10 seconds) the session stays up, with or without a flags page or an open group, and lists the actors at once on a new map and then every 5 seconds. One list serves both this route and an open group: a group opened on the same map starts from the last list. A map change empties `groups` until the next list. A refused list keeps the last one.

### In the Graph tab

A row of its own above the graph names the groups in use: `Active graphs in GoronCity_Child:` and a button per group with a short name and the distance to Link: `BossBattle 6 m`. The short name is the logic name without the map, the hash, `Gimmick`, `Level` and `Prefab`; when only a room, an age or a number is left, the main actor follows (`Room_19 · Obj_SwitchShutter_A_06 24 m`). It shows whenever the tab shows, with or without an open graph, in every view. While the tab shows and the page is not hidden, the page asks `/api/graph/active` once a second, one request at a time, whatever the `Live` switch says. A server without the route (404) hides the row.

- **Order:** groups whose flag changed in the last 30 seconds first, newest first, with `changed 3 s ago` and a short flash; then nearest first. At most 8 show, fewer when the row is too narrow for them; `+N more` counts the rest and shows them all until `show fewer`. The order stands still while the pointer or the keyboard focus is in the row, so a click lands on what was aimed at, and catches up after.
- **A button:** its tooltip gives the full logic name, the main actor, the group key, the loaded actors of all, the distance in metres and the last flag change. The open graph's button is marked. A click opens the graph the page's own way, so Back works.
- **Other states,** in the same one-line row: `Active graphs: game restarting`, `Active graphs: <why>` (`no game connected` when there is no reason), `Active graphs in <map>: loading` until the first actor list, and `none in use`.

An open map group (not an AI graph, an EventFlow, a pack or a gate drawing) gets a **Live** box at the top right: a switch (on by default), a status line and a legend. While the switch is on and the tab shows, the page asks `/api/graph/live` about twice a second, one request at a time, and draws over the graph without moving a box: pan, zoom, selection and folds stay.

- **Status:** it goes by `state` first, since an `off` or `restarting` answer still holds the old `nodes`: `Live: game restarting`, `Live: <why>`, then `Not in use: Link is in <map>`, else `Live: game <pid> in <map>`. Only the last one shows values.
- **Read values:** beside each drawn pin, in bold, with a solid outline round the node. A flag node shows `flag <value>` above it; a flag with no value yet is unknown, not false. An unwired bool input shows its parameter only (the game reads 1 there). Pins the graph does not draw are listed in the tooltip of the line above the node, which says how many values there are until one changes.
- **Inferred values:** slanted, with a dashed outline when the node has no read value. `live-graph.js` works them out from read values: `OperateAND`, `OperateOR` and `OperateInvertBool` from known inputs (an AND with one unknown input stays unknown unless another is false; `UpdateOnce` nodes and the `Pulse` and `FixInputTrue` kinds stay unknown), the output of a `HoldGameDataGet*Simple` node from its flag, an input from the output at the other end of its only wire, and that output from the input's read value when the wire is the input's only one. A loop of unknowns stays unknown.
- **Unknown:** drawn as without Live.
- **Wires:** a wire whose source is `true` is drawn lit (green): solid when that `true` was read, dashed when it was inferred.
- **Changes:** a node flashes for 1.5 seconds when one of its values changes, read or inferred, and the line above it says which pin, from what to what, and how long ago, with `(inferred)` after an inferred one: `IsDrive false → true (inferred), 2 s ago`. A `TriggerGameData*` node whose flag changed while its `IsDrive` was on says `ran ... ago (inferred)`; something else may have written the flag.
- **Not in the game now:** a node that had values in this run and leaves `nodes` while Link stays on the map (the game removed the actor) is faded with a dotted outline, and keeps its last change. A new `run` forgets all changes and asks again with `since=0`.

## Backlog

1. Highlight currently executing `EventFlow` and `AiGroup` nodes in real time in the **Graph** tab.
