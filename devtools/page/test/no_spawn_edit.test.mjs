import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const pageDir = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const MAP = "DeathMountainTrail_Adult";
const plain = v => JSON.parse(JSON.stringify(v));

function node(tag, props, ...kids) {
  const heard = {};
  const n = {
    tagName: tag.toUpperCase(), children: [], width: 800, height: 600,
    classList: { on: new Set(), toggle(c, v) { if (v) this.on.add(c); else this.on.delete(c); } },
    setAttribute(k, v) { n[k] = v; },
    setPointerCapture() {},
    blur() {},
    getBoundingClientRect: () => ({ left: 0, top: 0, width: 800, height: 600 }),
    addEventListener(t, f) { (heard[t] ||= []).push(f); },
    fire(t, more) { for (const f of heard[t] || []) f({ button: 0, target: n, stopImmediatePropagation() {}, preventDefault() {}, ...more }); },
    append(...k) { n.children.push(...k); },
    replaceChildren(...k) { n.children = k; },
  };
  Object.assign(n, props, { style: {} });
  n.append(...kids);
  return n;
}

function load(zones = [], paths = []) {
  const srv = { rev: 1, zones: plain(zones), posts: [] };
  const top = Object.fromEntries(["gl", "nsz-btn", "nsz-badge", "nsz-panel"].map(id => [id, node("div", { id })]));
  const find = (n, id) => (n.id === id ? n : (n.children || []).map(c => find(c, id)).find(Boolean));
  const $ = id => top[id] || find(top["nsz-panel"], id) || null;
  const win = node("window");
  const F = { w: 800, h: 600, e: [0, 100, 0], f: [0, -1, 0], r: [1, 0, 0], u: [0, 0, 1], ax: 1, k: 1 };
  const box = {
    console, $, el: node, window: win, S: { map: { name: MAP }, t: [0, 0, 0] },
    frame: () => F,
    add: (a, b, k) => a.map((v, i) => v + b[i] * k),
    project: (_, p) => [(p[0] / (100 - p[1]) + 1) * 400, (1 - p[2] / (100 - p[1])) * 300, 100 - p[1]],
    pickGround: (x, y) => [(x / 400 - 1) * 100, 0, (1 - y / 300) * 100],
    get: async url => {
      if (url.startsWith("/api/boulder-paths?")) return { paths: url.endsWith(MAP) ? plain(paths) : [] };
      const base = decodeURIComponent(url.split("map=")[1]).replace(/_(Adult|Child)$/, "");
      return { rev: `r${srv.rev}`, zones: plain(srv.zones.filter(z => z.map === base)) };
    },
    post: async (url, b) => {
      assert.equal(url, "/api/no-spawn/edit");
      srv.posts.push(plain(b));
      if (b.rev !== `r${srv.rev}`) throw new Error("stale");
      const id = b.id || `zone_${srv.rev}`;
      if (b.op === "add") srv.zones.push({ id, ...plain(b.zone) });
      if (b.op === "update") Object.assign(srv.zones.find(z => z.id === id), plain(b.zone));
      if (b.op === "delete") srv.zones = srv.zones.filter(z => z.id !== id);
      srv.rev++;
      return { ok: true, rev: `r${srv.rev}`, zones: plain(srv.zones), ...(b.op === "delete" ? {} : { id }) };
    },
  };
  vm.createContext(box);
  for (const f of ["hazard-edit.js", "no-spawn-edit.js"]) vm.runInContext(fs.readFileSync(path.join(pageDir, f), "utf8"), box, { filename: f });
  vm.runInContext("this.NSZ = NSZ;", box);
  const settle = async () => { for (let i = 0; i < 5; i++) { await box.NSZ.chain; await new Promise(r => setImmediate(r)); } };
  const at = (x, z) => ({ clientX: (x / 100 + 1) * 400, clientY: (1 - z / 100) * 300 });
  const labelled = l => { const go = n => (n["aria-label"] === l ? n : (n.children || []).map(go).find(Boolean)); return go(top["nsz-panel"]); };
  return { box, srv, $, settle, at, labelled, NSZ: box.NSZ, gl: top.gl };
}

const ZONE = { id: "a", map: "DeathMountainTrail", age: "adult", center: [10, 0, 10], half_extents: [12, 15, 12], yaw: 0, reason: "" };

async function opened(zones) {
  const t = load(zones);
  t.$("nsz-btn").fire("click");
  await t.settle();
  return t;
}

test("feat: Add No-Spawn then a click on the map saves a default box for the map's age", async () => {
  const t = await opened([]);
  t.$("nsz-add-btn").fire("click");
  t.gl.fire("pointerdown", t.at(20, -30));
  await t.settle();
  assert.equal(t.srv.zones.length, 1);
  const { id, ...z } = t.srv.zones[0];
  assert.deepEqual(z, { map: "DeathMountainTrail", age: "adult", center: [20, 0, -30], half_extents: [12, 15, 12], yaw: 0, reason: "" });
  assert.equal(t.NSZ.sel, id);
  assert.match(t.$("nsz-msg").textContent, /^Saved/);
});

test("feat: a box is selected by a click inside it, and a drag moves it in X and Z", async () => {
  const t = await opened([ZONE]);
  t.gl.fire("pointerdown", t.at(18, 4));
  t.gl.fire("pointerup", t.at(18, 4));
  assert.equal(t.NSZ.sel, "a");
  t.gl.fire("pointerdown", t.at(10, 10));
  t.gl.fire("pointermove", t.at(40, -5));
  assert.equal(t.srv.posts.length, 0);
  t.gl.fire("pointerup", t.at(40, -5));
  await t.settle();
  assert.deepEqual(t.srv.zones[0].center, [40, 0, -5]);
});

test("feat_no_spawn_yaw_wraps_in_range: a turn past half a circle comes out on the other side", async () => {
  const t = await opened([{ ...ZONE, yaw: 3 }]);
  t.box.nszSelect("a");
  for (const [ring, want] of [[0.1, 3.1], [0.5, 3.5 - 2 * Math.PI], [-6.5, -3.5 + 2 * Math.PI], [13, 16 - 6 * Math.PI]]) {
    t.NSZ.drag = { id: "a", mode: "yaw", from: { ...ZONE, yaw: 3 }, a0: 0 };
    t.box.gizmoRingAngle = () => ring;
    t.box.nszApplyDrag(0, 0);
    assert.ok(Math.abs(t.NSZ.rows[0].yaw - want) < 0.001, `${ring}: ${t.NSZ.rows[0].yaw}`);
  }
});

test("feat: a field changes the box live and saves once it is committed", async () => {
  const t = await opened([ZONE]);
  t.box.nszSelect("a");
  const half = t.labelled("Half-X"), yaw = t.labelled("Yaw (deg)");
  half.value = "40";
  half.fire("input");
  assert.equal(t.NSZ.rows[0].half_extents[0], 40);
  assert.equal(t.srv.posts.length, 0);
  half.fire("change");
  yaw.value = "90";
  yaw.fire("change");
  t.$("nsz-age").value = "both";
  t.$("nsz-age").fire("change");
  await t.settle();
  const z = t.srv.zones[0];
  assert.deepEqual([z.half_extents, z.yaw, z.age], [[40, 15, 12], 1.5708, "both"]);
  half.value = "0";
  half.fire("change");
  assert.equal(t.srv.posts.length, 3);
  assert.equal(t.NSZ.msgBad, true);
});

test("feat: Delete removes the selected box, and a stale save reloads and says so", async () => {
  const t = await opened([ZONE, { ...ZONE, id: "b" }]);
  t.box.nszSelect("a");
  t.$("nsz-del-btn").fire("click");
  await t.settle();
  assert.deepEqual(t.srv.zones.map(z => z.id), ["b"]);
  assert.equal(t.NSZ.sel, "");
  t.srv.rev++;
  t.box.nszSelect("b");
  t.NSZ.rows[0].center = [0, 0, 0];
  await t.box.nszCommit(t.NSZ.rows[0]);
  assert.match(t.$("nsz-msg").textContent, /^Not saved: stale/);
  assert.deepEqual(plain(t.NSZ.rows[0].center), ZONE.center);
});

test("feat: a map change shows that map's boxes with the panel open or closed", async () => {
  const t = load([ZONE, { ...ZONE, id: "f", map: "HyruleField" }]);
  for (const [map, ids] of [["HyruleField_Child", ["f"]], [MAP, ["a"]]]) {
    t.box.nszOnMapChange("");
    assert.equal(t.NSZ.rows.length, 0);
    t.box.nszOnMapChange(map);
    await t.settle();
    assert.deepEqual(plain(t.NSZ.rows.map(z => z.id)), ids);
  }
  assert.equal(t.$("nsz-badge").textContent, "1");
  let fills = 0;
  const g = new Proxy({}, { get: (o, k) => (k in o ? o[k] : k === "fill" ? () => { fills++; } : () => {}), set: (o, k, v) => { o[k] = v; return true; } });
  t.box.drawNoSpawn({}, g);
  assert.ok(fills >= 6);
});

test("feat: boulder spheres stand every radius along a path, with one at each end", () => {
  const { box } = load();
  const got = plain(box.nszAlong([[0, 0, 0], [3, 0, 0], [3, 4, 0], [3, 4, 2]], 2));
  assert.deepEqual(got, [[0, 0, 0], [2, 0, 0], [3, 1, 0], [3, 3, 0], [3, 4, 1], [3, 4, 2]]);
  assert.deepEqual(plain(box.nszAlong([[0, 0, 0], [0, 0, 0], [4, 0, 0]], 2)), [[0, 0, 0], [2, 0, 0], [4, 0, 0]]);
});

test("feat: boulder paths are counted and drawn at their size until unticked", async () => {
  const rail = { actor: "RollingRockSpawnActor_X", rail: "1", points: [[0, 0, 0], [0, 0, 4]] };
  const t = load([], [{ ...rail, radius: 1.875 }, { ...rail, rail: "2", radius: 2.25 }]);
  t.$("nsz-btn").fire("click");
  await t.settle();
  assert.equal(t.$("nsz-paths-count").textContent, "2 boulder paths (r = 1.88 m, 2.25 m)");
  assert.equal(t.$("nsz-paths").checked, true);
  const draw = () => {
    const arcs = [];
    const g = new Proxy({}, { get: (o, k) => (k in o ? o[k] : k === "arc" ? (x, y, r) => { arcs.push(r); } : () => {}), set: (o, k, v) => { o[k] = v; return true; } });
    t.box.drawNoSpawn(t.box.frame(), g);
    return arcs;
  };
  const arcs = draw();
  assert.equal(arcs.length, 7);
  assert.ok(Math.abs(arcs[0] - 1.875 * 3) < 0.01);
  t.$("nsz-paths").checked = false;
  t.$("nsz-paths").fire("change");
  assert.equal(draw().length, 0);
  t.box.nszOnMapChange("HyruleField_Child");
  await t.settle();
  assert.equal(t.$("nsz-paths"), null);
});

test("feat: the editor's box turns the way the placement check turns it", () => {
  const t = load([]);
  const z = { ...ZONE, center: [10, 5, 20], half_extents: [6, 2, 1], yaw: Math.PI / 4 };
  assert.equal(t.box.nszContains(z, [13, 5, 17]), true);
  assert.equal(t.box.nszContains(z, [13, 5, 23]), false);
  assert.equal(t.box.nszContains(z, [15.7, 5, 14.3]), false);
  const inner = { ...z, half_extents: [5.99, 1.99, 0.99] };
  for (const p of t.box.nszCorners(inner)) assert.equal(t.box.nszContains(z, p), true);
});
