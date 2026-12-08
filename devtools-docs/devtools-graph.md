# Graph Tab (Logic Graphs & Actor Pack Viewer)

Unreal Engine Blueprint-style viewer for the game's AINB logic graphs (`v0x408`), parsed directly on demand from `romfs` and any loaded `--mod` folders (`map/src/graph.rs`). No pre-built derived JSON files are required.

## What You Can Inspect

1. **Map `AiGroup` Logic Graphs**
   - Browse by map and `AiGroup` (`Banc/<Map>_{Static,Dynamic}.bcett.byml.zs`).
   - Renders every logic node, built-in `NodeType` name, `exec` flow wire, data plug/parameter, and attachment (e.g. timers, counters, gates, enemy defeat triggers).
   - Displays all actors referenced by the group with role colors (enemies, gates, triggers, doors, switches).
2. **Actor Pack & AI Brains**
   - Switch to an enemy or actor kind (e.g. `Enemy_Wolfos`, `Enemy_MiddleBoss_GerudoThief`, or a custom mod copy) to inspect its `Pack/Actor/<Kind>.pack.zs` contents and open its embedded `.ainb` brain/behavior modules.
3. **Vanilla vs Mod Comparison**
   - When launched with `--mod <dir>`, modded `AiGroups` and custom actor packs are merged alongside vanilla so you can inspect how features like Enemy Gates or custom enemy copies wire into a room's logic without breaking existing triggers.

## Cross-Linking

- **From `Map`:** Click any actor that belongs to an `AiGroup` (or any `Enemy_*`) and click **Open in Graph** on its card to jump straight to that group or actor pack.
- **From `Data`:** Click **Pack / AI** on any Enemy Kind or **Graph** on any Placement / Gate row.
- **Back to `Map`:** Click any referenced actor inside a graph node or sidebar to focus and highlight it on the 3D Map.

## Backend Endpoints

| Endpoint | Description |
|---|---|
| `GET /api/graph/index` | Lists all maps, `AiGroups`, and actor packs discovered in `romfs` + `--mod` |
| `GET /api/graph/group?k=<key>` | Parses and returns the full node/edge graph for one `AiGroup` |
| `GET /api/graph/pack?kind=<kind>` | Lists pack members and parses embedded `.ainb` graphs for an actor kind |
