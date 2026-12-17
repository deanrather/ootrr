# Files Tab (RomFS Explorer)

A tree of the game's files under **`RomFS` -> `Files`**, the first sub-tab of the RomFS tab. The tab opens on it.

## What You Can Inspect

- **Tree:** the root lists the game's top-level folders. A folder opens on click and loads its children then, folders first. Each folder shows its readable name, how many files are below it, and the first line of its layout row's description. A description that starts with `Not checked:` is shown in grey italics.
- **Archives:** `.pack.zs`, `.sarc.zs` and `.blarc.zs` files open like folders. Their members are grouped by their inner folders.
- **Long folders:** a folder shows 500 children at a time, then a "Show 500 more" row.
- **Names:** every row shows its readable name. Hover a row for its real path.
- **Search:** the box above the tree finds files by real or readable name (2 letters or more, the first 200). Members of an archive are found once that archive has been opened in the tree. Clicking a result opens the tree down to it.
- **Layout notice:** when the layout file (`<--longshot-mod folder>/data/romfs-layout.json`) is missing or bad, one line above the tree names the file and the error. The tree still works, with no descriptions.
- **Details:** the right-hand panel is empty for now.

## Deep Links

`#tab=romfs&sub=files&path=<path>[&q=<text>]`

| Key | Meaning |
|---|---|
| `path` | The selected folder, archive, file or member. The tree opens down to it; a folder or archive in `path` is opened too. |
| `q` | The search text. |

`#tab=romfs` alone opens Files. An old `#tab=romfs&g=...` link with no `sub` still opens Graph.

## Backend Endpoints

| Endpoint | Used for |
|---|---|
| `GET /api/romfs/layout` | The layout notice |
| `GET /api/romfs/list?path=<p>&from=<n>` | The children of a folder or archive, 500 at a time |
| `GET /api/romfs/search?q=<text>` | The search results |
