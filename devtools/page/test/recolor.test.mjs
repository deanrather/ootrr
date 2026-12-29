import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";
import { makeDoc } from "./studio_dom.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const read = name => fs.readFileSync(path.resolve(here, "..", name), "utf8");
const SOURCES = ["studio_live.js", "enemy_picker.js", "material_params.js", "recolor.js"].map(n => [n, read(n)]);
const HTML = read("index.html");
const plain = v => JSON.parse(JSON.stringify(v));
const wait = ms => new Promise(r => setTimeout(r, ms || 5));
const LEGACY = "ootrr.recolor.presets";

const KINDS = [{ kind: "Enemy_Amos", name: "Armos" }, { kind: "Enemy_Gibdo", name: "Gibdo" }, { kind: "Enemy_Keese", name: "Keese" }];
const METAS = [{ enemy: "Enemy_Keese", base: "Enemy_Keese", in_place: true, name: "Keese", family: "Bats" }];

function makeStorage(start) {
  const map = new Map(Object.entries(start || {}));
  return { map, getItem: k => (map.has(k) ? map.get(k) : null), setItem: (k, v) => map.set(k, String(v)), removeItem: k => map.delete(k) };
}

function makeActor() {
  const col = (value, vanilla) => ({ name: "p_col", kind: "vec4", curated: true, changed: JSON.stringify(value) !== JSON.stringify(vanilla), value, vanilla });
  return {
    ok: true, key: "41.2", file: "Enemy_Amos", frozen: true,
    scale: [1, 1, 1], vanilla_scale: [1, 1, 1], scale_changed: false,
    extra_color: [0, 0, 0, 0], vanilla_extra_color: [0, 0, 0, 0], extra_color_changed: false,
    materials: [
      { name: "Mt_A", params: [col([2, 0, 0, 1], [1, 0, 0, 1])] },
      { name: "Mt_B", params: [col([2, 0, 0, 1], [0, 0, 1, 1])] }
    ]
  };
}

function makeGame(opts) {
  const o = opts || {};
  const g = {
    live: o.live || { live: true, pid: 4242, map: "HyruleField", target_pid: null, warp: { ok: true, why: "" } },
    presets: o.presets || {},
    editable: true,
    actor: makeActor(),
    nearby: [{ key: "41.2", file: "Enemy_Amos", dist: 3 }],
    diff: { ok: true, key: "41.2", file: "Enemy_Amos", changed: true, materials: { Mt_A: { p_col: [2, 0, 0, 1] }, Mt_B: { p_col: [2, 0, 0, 1] } } },
    games: [{ pid: 4242, user: "hands-on" }, { pid: 2002, takeover: true }],
    calls: [],
    posts: []
  };
  g.ops = op => g.calls.filter(c => c.url === "/api/recolor/game" && (!op || c.body.op === op)).map(c => c.body);
  const answer = (url, body) => {
    if (url === "/api/recolor/presets") {
      if (body) {
        if (g.refuse) return [400, { error: g.refuse }];
        g.posts.push(plain(body));
        g.presets = body.presets;
      }
      return [200, { ok: true, presets: plain(g.presets), path: "data/recolor_presets.json", editable: g.editable }];
    }
    if (url === "/api/enemies/kinds") return [200, { kinds: KINDS }];
    if (url === "/api/behavior/enemies") return [200, { enemies: METAS }];
    if (url === "/api/live?probe=1") return [200, g.live];
    if (url === "/api/live/games") return [200, { games: g.games, target_pid: g.live.target_pid }];
    if (url === "/api/live/select") {
      g.live = { ...g.live, target_pid: body.pid, pid: body.pid || 4242 };
      return [200, { ok: true, target_pid: body.pid }];
    }
    if (url === "/api/live/control") {
      g.live = { ...g.live, warp: { ok: true } };
      return [200, { ok: true }];
    }
    if (url === "/api/recolor/game") {
      if (body.op === "get") return [200, body.key === "41.2" ? g.actor : { ok: false, error: "no such actor" }];
      if (body.op === "diff") return [200, g.diff];
      if (body.op === "nearby") return [200, { ok: true, actors: g.nearby }];
      if (body.op === "spawn") return [200, { ...g.actor, key: "50.1", file: body.kind }];
      return [200, { ok: true, updated: 1 }];
    }
    throw new Error("unexpected " + url);
  };
  g.fetch = async (url, init) => {
    const body = init && init.body ? JSON.parse(init.body) : undefined;
    g.calls.push({ url, body });
    const [status, doc] = answer(url, body);
    return { ok: status < 400, status, json: async () => plain(doc) };
  };
  return g;
}

function load(opts) {
  const o = opts || {};
  const doc = makeDoc();
  for (const [, tag, id, rest] of HTML.matchAll(/<(\w+)(?: class="[^"]*")? id="(rc-[\w-]+|actor-mod-live)"([^>]*)>/g)) {
    const node = doc.createElement(tag);
    node.setAttribute("id", id);
    node.hidden = /\shidden/.test(rest);
    node.value = (/\svalue="([^"]*)"/.exec(rest) || ["", ""])[1];
    doc.append(node);
  }
  const g = o.game || makeGame();
  const window = Object.assign({ LONGSHOT_MOD: true }, o.window || {});
  const storage = o.storage || makeStorage();
  const ctx = vm.createContext({ window, document: doc, fetch: g.fetch, localStorage: storage, console, URLSearchParams, setTimeout, clearTimeout, HOSTED: false, navigator: {} });
  for (const [name, code] of SOURCES) vm.runInContext(code, ctx, { filename: name });
  const RC = vm.runInContext("RC", ctx);
  const at = id => doc.getElementById(id);
  const pick = async kind => {
    RC.picker.open();
    await wait();
    const row = at("rc-enemy-pick").one("ep-list").all().find(n => n.dataset.enemy === kind);
    await row.click();
    await wait();
  };
  const open = async more => {
    window.RecolorStudio.open(more);
    await wait();
  };
  return { ctx, g, RC, at, pick, open, window, storage };
}

test("recolor.js holds no comments, builds with the DOM only and keeps presets out of localStorage", () => {
  const src = read("recolor.js");
  for (const bad of ["innerHTML", "outerHTML", "insertAdjacentHTML", "//", "/*", "setItem", "RecolorStudio.setLive"]) {
    assert.equal(src.includes(bad), false, bad);
  }
  assert.ok(HTML.includes('<div id="actor-mod-live"></div>'));
});

test("rcRustSnippet formats scale, extra_color, and shader param entries with no comments", () => {
  const { ctx } = load();
  const text = ctx.rcRustSnippet({
    file: "Enemy_Beamos",
    scale: [1.5, 1.5, 1.5],
    extra_color: [1, 0, 0, 0.5],
    materials: { Mt_Body: { p_death_petrified_ratio: 0.65, ns_param_color0: [0.88, 0.84, 0.76, 1] } }
  });
  assert.ok(!text.includes("//"), "Rust snippet must contain no comments");
  assert.ok(text.includes("const SCALE: [f32; 3] = [1.5000f32, 1.5000f32, 1.5000f32];"));
  assert.ok(text.includes("const EXTRA_COLOR: [f32; 4] = [1.0000f32, 0.0000f32, 0.0000f32, 0.5000f32];"));
  assert.ok(text.includes('("Mt_Body", "p_death_petrified_ratio", &[0.6500f32])'));
  assert.ok(text.includes('("Mt_Body", "ns_param_color0", &[0.8800f32, 0.8400f32, 0.7600f32, 1.0000f32])'));
  assert.equal(ctx.rcRustSnippet({}), "");
});

test("rcPresetCalls starts with reset then scale, extra_color, and per-material sets", () => {
  const { ctx } = load();
  assert.deepEqual(plain(ctx.rcPresetCalls("42.1", {
    scale: [1.5, 1.5, 1.5],
    extra_color: [0.1, 0.2, 0.3, 0.8],
    materials: { Mt_Body: { p_death_petrified_ratio: 0.6 } }
  })), [
    { op: "reset", key: "42.1" },
    { op: "set", key: "42.1", param: "scale", value: [1.5, 1.5, 1.5] },
    { op: "set", key: "42.1", param: "extra_color", value: [0.1, 0.2, 0.3, 0.8] },
    { op: "set", key: "42.1", material: "Mt_Body", param: "p_death_petrified_ratio", value: 0.6 }
  ]);
});

test("rcParseHash validates optional kind parameter", () => {
  const { ctx } = load();
  assert.deepEqual(plain(ctx.rcParseHash("tab=recolor&kind=Enemy_Beamos")), { kind: "Enemy_Beamos" });
  assert.deepEqual(plain(ctx.rcParseHash("tab=recolor&kind=--bad!")), { kind: "" });
  assert.deepEqual(plain(ctx.rcParseHash("tab=actor_mod&sub=color&kind=Enemy_Beamos")), { kind: "Enemy_Beamos" });
  assert.deepEqual(plain(ctx.rcParseHash("tab=actor_mod&sub=scale")), { kind: "" });
});

test("bug: a newly loaded actor is shown in the Skin card, a refresh of the same one is not", () => {
  const followed = [];
  const { ctx } = load({ window: { SkinCard: { follow: k => followed.push(k) } } });
  ctx.rcApplyActorDoc({ key: "41.23", file: "Enemy_Amos" });
  ctx.rcApplyActorDoc({ key: "41.23", file: "Enemy_Amos" });
  assert.deepEqual(followed, ["Enemy_Amos"]);
  ctx.rcApplyActorDoc({ key: "42.1", file: "Enemy_Gibdo" });
  assert.deepEqual(followed, ["Enemy_Amos", "Enemy_Gibdo"]);
});

test("feat: a link that names an enemy shows it in the Skin card and the picker, also without Longshot", async () => {
  const followed = [];
  const s = load({ window: { LONGSHOT_MOD: false, SkinCard: { follow: k => followed.push(k) } } });
  await s.open({ kind: "Enemy_Gibdo" });
  await s.open({});
  assert.deepEqual(followed, ["Enemy_Gibdo"]);
  assert.equal(s.RC.picker.selected(), "Enemy_Gibdo");
  assert.equal(s.at("actor-mod-live").one("sl-banner").hidden, false);
  assert.equal(s.at("rc-spawn-btn").disabled, true);
  assert.equal(s.g.calls.some(c => c.url.startsWith("/api/live") || c.url === "/api/recolor/game"), false);
});

test("feat: Spawn & Freeze spawns the Skin card's enemy, also one the spawn list lacks or over a typed name", async () => {
  const s = load();
  await s.open();
  s.at("rc-custom-kind").value = "Enemy_Amos";
  for (const kind of ["Enemy_Gibdo", "Enemy_IronKnuckle_Silver", "Enemy_Gibdo"]) {
    s.window.RecolorStudio.pickKind(kind);
    assert.equal(s.RC.picker.selected(), kind);
    await s.at("rc-spawn-btn").click();
  }
  assert.deepEqual(s.g.ops("spawn").map(b => b.kind), ["Enemy_Gibdo", "Enemy_IronKnuckle_Silver", "Enemy_Gibdo"]);
});

test("feat: the shared bar authorizes a seen game and picks between PIDs", async () => {
  const g = makeGame({ live: { live: true, pid: 4242, map: "KokiriForest", target_pid: null, warp: { ok: false, why: "not user's own" } } });
  const s = load({ game: g });
  await s.open();
  const bar = s.at("actor-mod-live");
  assert.ok(bar.one("sl-dot").classList.contains("warn"));
  assert.ok(bar.one("sl-banner").textContent.includes("not user's own Saved presets and enemy sizes can still be edited offline."));
  assert.equal(s.at("rc-spawn-btn").disabled, true);
  await bar.one("sl-connect").click();
  assert.deepEqual(g.calls.filter(c => c.body && /select|control/.test(c.url)).map(c => [c.url, c.body.pid]), [["/api/live/select", 4242], ["/api/live/control", 4242]]);
  assert.ok(bar.one("sl-dot").classList.contains("ok"));
  assert.equal(bar.one("sl-connect").hidden, true);
  assert.equal(s.at("rc-spawn-btn").disabled, false);

  const sel = bar.one("sl-pid");
  assert.deepEqual(sel.childNodes.map(o => o.value), ["", "2002", "4242"]);
  sel.value = "2002";
  await sel.fire("change");
  assert.equal(s.window.StudioLive.state().pid, 2002);
  await s.ctx.rcGame({ op: "noon" });
  assert.deepEqual(g.ops("noon"), [{ op: "noon", pid: 2002 }]);
});

test("feat: presets load from the file, and Save writes only preset fields and shows Saved", async () => {
  const s = load({ game: makeGame({ presets: { Old: { file: "Enemy_Gibdo", scale: [2, 2, 2] } } }) });
  await s.open();
  assert.equal(s.at("rc-preset-path").textContent, "data/recolor_presets.json");
  await s.ctx.rcLoadActor("41.2");
  assert.equal(s.at("rc-preset-dirty").textContent, "Unsaved");
  assert.equal(s.at("rc-live-mark").textContent, "Live look is modified");
  s.g.presets.Elsewhere = { file: "Enemy_Keese" };
  s.at("rc-preset-name").value = "Red";
  await s.at("rc-preset-save").click();
  assert.deepEqual(s.g.posts, [{
    presets: {
      Old: { file: "Enemy_Gibdo", scale: [2, 2, 2] },
      Elsewhere: { file: "Enemy_Keese" },
      Red: { file: "Enemy_Amos", materials: { Mt_A: { p_col: [2, 0, 0, 1] }, Mt_B: { p_col: [2, 0, 0, 1] } } }
    }
  }]);
  assert.equal(s.at("rc-preset-dirty").textContent, "Saved");
  assert.equal(s.at("rc-preset-sel").value, "Red");
  assert.ok(s.at("rc-file-status").textContent.startsWith("✓ Save preset 'Red'"));

  s.g.diff = { ...s.g.diff, scale: [3, 3, 3] };
  await s.ctx.rcRefreshDiff();
  assert.equal(s.at("rc-preset-dirty").textContent, "Unsaved");
  await s.at("rc-preset-del").click();
  assert.deepEqual(Object.keys(s.g.presets), ["Old", "Elsewhere"]);
});

test("feat: browser presets move into the file once, trimmed, and a different one of the same name is kept beside it", async () => {
  const legacy = {
    Mine: { ok: true, key: "9.1", changed: true, file: "Enemy_Keese", scale: 1.5, extra_color: [1, 0, 0, 1], materials: { Mt_A: { p_x: 0.5, bad: "no" }, Mt_Empty: {} } },
    Same: { ok: true, file: "Enemy_Amos", scale: [2, 2, 2] },
    Clash: { file: "Enemy_Amos", scale: [4, 4, 4] }
  };
  const storage = makeStorage({ [LEGACY]: JSON.stringify(legacy) });
  const saved = { Same: { file: "Enemy_Amos", scale: [2, 2, 2] }, Clash: { file: "Enemy_Amos", scale: [3, 3, 3] } };
  const s = load({ storage, game: makeGame({ presets: saved }) });
  await s.open();
  assert.deepEqual(s.g.posts, [{
    presets: {
      ...saved,
      Mine: { file: "Enemy_Keese", scale: [1.5, 1.5, 1.5], extra_color: [1, 0, 0, 1], materials: { Mt_A: { p_x: 0.5 } } },
      "Clash (browser)": { file: "Enemy_Amos", scale: [4, 4, 4] }
    }
  }]);
  assert.equal(storage.map.has(LEGACY), false);
  await s.open();
  assert.equal(s.g.posts.length, 1);
});

test("feat: a refused import leaves the browser presets where they were", async () => {
  const storage = makeStorage({ [LEGACY]: JSON.stringify({ Mine: { file: "Enemy_Keese" } }) });
  const game = makeGame();
  game.refuse = "disk full";
  const s = load({ storage, game });
  await s.open();
  assert.equal(storage.map.has(LEGACY), true);
  assert.ok(s.at("rc-file-status").textContent.includes("disk full"));
  assert.deepEqual(plain(s.RC.presets), {});
});

test("bug: Undo with All Materials picked puts back each material's own vanilla value", async () => {
  const s = load();
  await s.open();
  await s.ctx.rcLoadActor("41.2");
  const tile = s.at("rc-params-grid").one("rc-tile");
  assert.ok(tile.textContent.includes("Vanilla") && tile.textContent.includes("Live") && tile.textContent.includes("Modified"));
  s.g.calls.length = 0;
  await tile.one("rc-mini").click();
  assert.deepEqual(s.g.ops("set"), [
    { op: "set", key: "41.2", material: "Mt_A", param: "p_col", value: [1, 0, 0, 1] },
    { op: "set", key: "41.2", material: "Mt_B", param: "p_col", value: [0, 0, 1, 1] }
  ]);
  assert.equal(s.g.ops("get").length, 1);
});

test("feat: an edit goes to the actor it was made on, and Undo drops an edit still waiting", async () => {
  const s = load();
  await s.open();
  await s.ctx.rcLoadActor("41.2");
  s.g.calls.length = 0;
  s.ctx.rcEdit("p:p_col", "*", "p_col", [9, 9, 9, 1]);
  await s.ctx.rcUndo([{ material: "Mt_A", param: "p_col", value: [1, 0, 0, 1] }]);
  await wait(180);
  assert.deepEqual(s.g.ops("set").map(b => b.value), [[1, 0, 0, 1]]);
  s.ctx.rcEdit("p:p_col", "*", "p_col", [5, 5, 5, 1]);
  s.ctx.rcDropActor();
  await wait(180);
  assert.deepEqual(s.g.ops("set").at(-1), { op: "set", key: "41.2", material: "*", param: "p_col", value: [5, 5, 5, 1] });
});

test("feat: picking an enemy that is not in the scene shows its saved preset and a Spawn button, and spawns nothing by itself", async () => {
  const s = load({ game: makeGame({ presets: { Frost: { file: "Enemy_Keese", scale: [2, 2, 2] } } }) });
  await s.open();
  await s.pick("Enemy_Keese");
  assert.equal(s.at("rc-offer").hidden, false);
  assert.ok(s.at("rc-offer").textContent.includes("Keese is not loaded from the live scene. Showing its saved preset: Frost."));
  assert.equal(s.at("rc-preset-sel").value, "Frost");
  assert.deepEqual(JSON.parse(s.at("rc-preset-pre").textContent), { file: "Enemy_Keese", scale: [2, 2, 2] });
  assert.equal(s.at("rc-actor-card").style.display, "none");
  assert.equal(s.g.ops("spawn").length, 0);
  s.RC.picker.open();
  const badge = s.at("rc-enemy-pick").one("ep-list").all().find(n => n.dataset.enemy === "Enemy_Keese").one("ep-badge");
  assert.equal(badge.textContent, "1 saved");
  s.RC.picker.close();
  await s.at("rc-offer").one("warpbtn").click();
  assert.deepEqual(s.g.ops("spawn"), [{ op: "spawn", kind: "Enemy_Keese", dist: 4 }]);
  assert.equal(s.at("rc-offer").hidden, true);
  assert.equal(s.RC.key, "50.1");
});

test("feat: picking an enemy that is in the scene loads that actor, and another game drops it", async () => {
  const s = load();
  await s.open();
  await s.pick("Enemy_Amos");
  assert.equal(s.RC.key, "41.2");
  assert.equal(s.g.ops("spawn").length, 0);
  assert.equal(s.at("rc-reset-btn").disabled, false);
  s.window.StudioLive.publish({ live: true, pid: 2002, warp: { ok: true } });
  assert.equal(s.RC.key, "");
  assert.equal(s.at("rc-reset-btn").disabled, true);
});

test("feat: Revert Live to Preset resets, then sends the preset, and Reset Live only resets", async () => {
  const s = load({ game: makeGame({ presets: { Big: { file: "Enemy_Amos", scale: [2, 2, 2] } } }) });
  await s.open();
  await s.pick("Enemy_Amos");
  s.g.calls.length = 0;
  await s.at("rc-preset-load").click();
  assert.deepEqual(s.g.ops().map(b => b.op), ["reset", "set", "get", "diff"]);
  s.g.calls.length = 0;
  await s.at("rc-reset-btn").click();
  assert.deepEqual(s.g.ops().map(b => b.op), ["reset", "get", "diff"]);
  assert.equal(s.g.posts.length, 0);
});
