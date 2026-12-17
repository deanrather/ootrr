import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const ctx = {};
vm.runInNewContext(fs.readFileSync(path.resolve(here, "..", "graph", "live-graph.js"), "utf8"), ctx);
const { activeOrder, activeHead, activeItems, activeView } = ctx.LiveGraph;

const NOW = 1_000_000;
const g = (key, distance, changed = null) => ({ key, actor: "Npc_" + key, loaded: 1, of: 2, distance, changed });
const ans = (groups, more = {}) => ({ state: "on", why: "", pid: 7, map: "GoronCity_Child", listed: true, capped: false, groups, ...more });
const keys = (list) => Array.from(list, (x) => x.key);

test("feat: the head line says each state in one short text", () => {
  assert.equal(activeHead(ans([g("a", 1)])), "Active graphs in GoronCity_Child:");
  assert.equal(activeHead(ans([])), "Active graphs in GoronCity_Child: none in use");
  assert.equal(activeHead(ans([], { listed: false })), "Active graphs in GoronCity_Child: loading");
  assert.equal(activeHead(ans([], { state: "starting", listed: false, map: null })), "Active graphs: loading");
  assert.equal(activeHead(ans([], { state: "restarting" })), "Active graphs: game restarting");
  assert.equal(activeHead(ans([], { state: "off", why: "looking for the game's control pipe" })), "Active graphs: looking for the game's control pipe");
  assert.equal(activeHead(ans([], { state: "failed", why: "the game closed" })), "Active graphs: the game closed");
  assert.equal(activeHead(ans([], { state: "off", why: "" })), "Active graphs: no game connected");
});

test("feat: graphs whose flag changed in the last 30 s come first, newest first, then the server's nearest-first order", () => {
  const list = [g("near", 1), g("old", 2, NOW - 31000), g("mid", 3, NOW - 5000), g("far", 9, NOW - 1000)];
  assert.deepEqual(keys(activeOrder(list, NOW)), ["far", "mid", "near", "old"]);
});

test("feat: the first 8 show and the rest is counted until all are asked for", () => {
  const list = Array.from({ length: 22 }, (_, i) => g("k" + String(i).padStart(2, "0"), i));
  const cut = activeItems(ans(list), NOW, false);
  assert.equal(cut.items.length, 8);
  assert.equal(cut.more, 14);
  assert.deepEqual(keys(cut.items), keys(list.slice(0, 8)));
  const all = activeItems(ans(list), NOW, true);
  assert.equal(all.items.length, 22);
  assert.equal(all.more, 0);
});

test("feat: a just-changed graph flashes and says how long ago, and its tooltip has key, loaded/of, metres and the last change", () => {
  const [a, b] = activeItems(ans([g("a", 12.345, NOW - 3200), g("b", null)]), NOW, false).items;
  assert.equal(a.note, "changed 3 s ago");
  assert.equal(a.flash, false);
  assert.equal(a.tip, "a\n1 of 2 actors loaded\n12.3 m from Link\na flag changed 3 s ago");
  assert.equal(b.note, "");
  assert.equal(b.tip, "b\n1 of 2 actors loaded\nno flag change seen");
  assert.equal(activeItems(ans([g("c", 1, NOW - 500)]), NOW, false).items[0].flash, true);
});

test("feat: a link's name leaves out the map, the hash and filler words, and names the actor when nothing telling is left", () => {
  const name = ctx.LiveGraph.activeName;
  assert.equal(name("Gimmick_DodongoCavern_BossBattle_75a7.logic.module", "DodongoCavern", "Obj_A"), "BossBattle");
  assert.equal(name("DodongoCavern_Level_Room_19_Prefab_6291.logic.module", "DodongoCavern", "Obj_SwitchShutter_A_06"), "Room_19 · Obj_SwitchShutter_A_06");
  assert.equal(name("GoronCity_Child_Prefab_5fa2.logic.module", "GoronCity", "Npc_Goron_006_Child"), "Child · Npc_Goron_006_Child");
  assert.equal(name("GoronCity_Prefab_5fa2.logic.module", "GoronCity", "Npc_A"), "Npc_A");
  assert.equal(name("GoronCity_Prefab_5fa2.logic.module", "GoronCity", ""), "GoronCity_Prefab");
  assert.deepEqual(Array.from(activeItems(ans([g("a", 12.6), g("b", null)]), NOW, false).items, (i) => i.far), ["13 m", ""]);
});

test("feat: the row keeps its order while the pointer or focus is in it, and catches up after", () => {
  const first = activeView(ans([g("a", 1), g("b", 2)]), NOW, { all: false, held: false, last: null });
  assert.deepEqual(keys(first.items), ["a", "b"]);
  assert.equal(first.head, "Active graphs in GoronCity_Child:");
  const moved = ans([g("a", 1), g("b", 2, NOW - 100)]);
  assert.equal(activeView(moved, NOW, { all: false, held: true, last: first }), first);
  assert.deepEqual(keys(activeView(moved, NOW, { all: false, held: false, last: first }).items), ["b", "a"]);
});

test("feat: no items while not listed or with no game", () => {
  assert.equal(activeItems(ans([g("a", 1)], { listed: false }), NOW, false).items.length, 0);
  assert.equal(activeItems(ans([g("a", 1)], { state: "off" }), NOW, false).items.length, 0);
  assert.equal(activeItems(null, NOW, false).items.length, 0);
});
