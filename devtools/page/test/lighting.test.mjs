import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";
import { El, makeDoc } from "./studio_dom.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const read = name => fs.readFileSync(path.resolve(here, "..", name), "utf8");
const SHARED = ["studio_live.js", "enemy_picker.js", "material_params.js"];
const source = read("lighting.js");
const plain = v => JSON.parse(JSON.stringify(v));

function baseConfig(extra) {
  return {
    version: 2,
    bgm_candidates: ["BGM_A"],
    ...(extra || {}),
    default: { storm: false, hands: { max_active: 3, interval_frames: 300 }, factors: { hemi: 0.2 } },
    areas: { A: { label: "A", maps: ["M"], palettes: ["P"], dead_hands: 1, storm: false, bgm: "auto", factors: {} } }
  };
}

const LIGHTS = [
  { index: 0, rig: "PointLight_0", kind: "Point", bone: "Head", raw: { intensity: 1, radius: 2, color: [1, 1, 1] }, drawn: { intensity: 2, radius: 2, color: [1, 1, 1] }, override: { intensity_factor: 2 } },
  { index: 1, rig: "SpotLight_1", kind: "Spot", raw: { intensity: 3, radius: 4, color: [1, 0, 0] }, drawn: { intensity: 3, radius: 4, color: [1, 0, 0] } }
];

async function load(opts) {
  const o = opts || {};
  const calls = [];
  const errors = [];
  const timers = new Map();
  let nextId = 1;
  let hashSyncs = 0;
  const document = makeDoc();
  const panel = new El("div");
  panel.setAttribute("id", "panel-lighting");
  document.appendChild(panel);

  const reply = async (url, sent) => {
    const u = new URL(url, "http://localhost");
    const replaced = o.reply && await o.reply(u, sent);
    if (replaced) return replaced;
    const connected = o.connected !== false;
    switch (u.pathname) {
      case "/api/lighting/config":
        return { ok: true, ...plain(sent || o.config || baseConfig()), path: "darkness_config.json", editable: true };
      case "/api/lighting/live":
        return { connected, games: [], map: "M", have: true, palettes: [], values: [] };
      case "/api/lighting/live/navi":
        return { connected, have: true, raw: { intensity: 1, radius: 1, color: [1, 1, 0] }, drawn: { intensity: 1, radius: 1, color: [1, 1, 0] } };
      case "/api/lighting/live/actor":
        return { connected, key: u.searchParams.get("key"), lights: plain(o.lights || LIGHTS) };
      case "/api/recolor/game":
        return { actors: [{ key: "12.3", file: "Obj_Torch", dist: 4 }, { key: "7.1", file: "Enemy_Lizalfos", dist: 2 }] };
      default:
        return { ok: true };
    }
  };

  const window = { DevTools: { currentTab: () => "lighting", syncHash: () => { hashSyncs++; } } };
  const context = vm.createContext({
    window,
    document,
    URLSearchParams,
    console: { ...console, error: (...a) => errors.push(a.map(String).join(" ")) },
    fetch: async (url, init) => {
      const sent = init && init.body ? JSON.parse(init.body) : undefined;
      calls.push({ url, method: (init && init.method) || "GET", body: sent });
      const res = await reply(url, sent);
      return { ok: true, status: 200, json: async () => res };
    },
    setTimeout: fn => { timers.set(nextId, fn); return nextId++; },
    clearTimeout: id => timers.delete(id),
    setInterval: () => 1,
    clearInterval: () => {}
  });
  for (const name of SHARED) vm.runInContext(read(name), context, { filename: name });
  vm.runInContext(source, context, { filename: "lighting.js" });

  const settle = async () => {
    for (let i = 0; i < 50; i++) {
      await new Promise(r => setImmediate(r));
      if (!timers.size) return;
      const due = [...timers.values()];
      timers.clear();
      for (const fn of due) fn();
    }
    throw new Error("timers never settled");
  };
  const $ = id => {
    const el = document.getElementById(id);
    assert.ok(el, "missing #" + id);
    return el;
  };
  const page = {
    studio: window.LightingStudio,
    live: window.StudioLive,
    state: window.LightingStudio._state,
    panel,
    calls,
    errors,
    settle,
    $,
    hashSyncs: () => hashSyncs,
    tab: key => panel.querySelector('[data-lt-tab="' + key + '"]'),
    preset: key => panel.querySelector('[data-lt-navi-color="' + key + '"]'),
    posts: prefix => calls.filter(c => c.method === "POST" && c.url.startsWith(prefix)).map(c => ({ url: c.url, body: c.body })),
    game: op => calls.filter(c => c.url === "/api/recolor/game" && c.body.op === op).map(c => c.body),
    pick: async (enemy, key) => {
      const picker = $("lt-actor-picker");
      picker.querySelector(".ep-btn").click();
      await settle();
      const hit = picker.querySelectorAll('button[data-enemy="' + enemy + '"]').find(b => (b.dataset.key || "") === (key || ""));
      assert.ok(hit, "no picker entry for " + enemy);
      hit.click();
      await settle();
    },
    input: async (id, value, type) => {
      $(id).value = value;
      $(id).fire(type || "input");
      await settle();
    }
  };
  if (o.open !== false) {
    page.studio.applyHash(o.hash || "");
    await settle();
    calls.length = 0;
  }
  return page;
}

function assertTab(page, active) {
  for (const key of ["env", "navi", "actor"]) {
    const on = key === active;
    assert.equal(page.tab(key).getAttribute("role"), "tab");
    assert.equal(page.tab(key).getAttribute("aria-selected"), String(on), key + " aria-selected");
    assert.equal(page.tab(key).classList.contains("on"), on, key + " on class");
    assert.equal(page.$("lt-tab-" + key).getAttribute("role"), "tabpanel");
    assert.equal(page.$("lt-tab-" + key).hidden, !on, key + " pane hidden");
  }
}

const NAVI = "/api/lighting/live/navi/";
const ACTOR = "/api/lighting/live/actor/";
const RESET = { url: NAVI + "reset", body: {} };
const SET = body => ({ url: NAVI + "set", body });

test("lighting.js has zero comments, stays pure DOM, and loads and opens without console errors", async () => {
  assert.equal(source.includes("//"), false, "no line comments");
  assert.equal(source.includes("/*"), false, "no block comments");
  for (const bad of ["innerHTML", "outerHTML", "insertAdjacentHTML", "document.write"]) {
    assert.equal(source.includes(bad), false, "must not contain " + bad);
  }
  const page = await load();
  assert.deepEqual(page.errors, []);
  assert.equal(page.state.configLoaded, true);
  assert.equal(page.$("lt-status").className, "sl-status ok", page.$("lt-status").textContent);
  assert.equal(page.$("lt-groups").children.length, 3);
});

test("the three tabs carry roles, toggle panes, and round-trip through the hash", async () => {
  const page = await load();
  assert.deepEqual(["env", "navi", "actor"].map(k => page.tab(k).childNodes[0].textContent), ["Environment", "Navi", "Selected Actor"]);
  assertTab(page, "env");
  assert.equal(page.studio.getHashParams(), "");

  for (const [key, want] of [["navi", "sub=navi"], ["actor", "sub=actor"], ["env", ""]]) {
    const before = page.hashSyncs();
    page.tab(key).click();
    await page.settle();
    assertTab(page, key);
    assert.equal(page.studio.getHashParams(), want);
    assert.equal(page.hashSyncs(), before + 1);
  }

  for (const key of ["navi", "actor"]) {
    page.studio.applyHash("area=A&sub=" + key);
    await page.settle();
    assertTab(page, key);
    assert.equal(page.studio.getHashParams(), "area=A&sub=" + key);
  }
  page.studio.applyHash("sub=bogus");
  assertTab(page, "actor");
  page.studio.applyHash("");
  assertTab(page, "env");

  const fresh = await load({ hash: "sub=navi" });
  assertTab(fresh, "navi");
});

test("opening the studio does not rewrite the hash the shell is about to push", async () => {
  const page = await load({ open: false });
  page.studio.open();
  await page.settle();
  assert.equal(page.hashSyncs(), 0);
});

test("tab badges count Navi draft fields and actor lights, and hide at zero", async () => {
  const page = await load();
  assert.equal(page.$("lt-tab-navi-cnt").hidden, true);
  assert.equal(page.$("lt-tab-actor-cnt").hidden, true);
  await page.input("lt-navi-int-rng", "2");
  assert.equal(page.$("lt-tab-navi-cnt").hidden, false);
  assert.equal(page.$("lt-tab-navi-cnt").textContent, "1");
  page.$("lt-navi-int-rst").click();
  assert.equal(page.$("lt-tab-navi-cnt").hidden, true);
  page.tab("actor").click();
  await page.settle();
  assert.equal(page.$("lt-tab-actor-cnt").hidden, false);
  assert.equal(page.$("lt-tab-actor-cnt").textContent, "2");
});

test("config load and save preserve the optional navi and actor sections", async () => {
  const navi = { intensity_factor: 2, color: [1, 0.92, 0.8] };
  const actor = { Enemy_Lizalfos: { "*": { radius_factor: 1.5 }, PointLight_0: { color: [1, 0, 0] } }, player: { "*": { intensity: 5 } } };
  for (const extra of [{}, { navi }, { navi, actor }]) {
    const config = baseConfig(extra);
    const page = await load({ config });
    assert.deepEqual(plain(page.state.draftConfig), config);
    await page.input("lt-navi-rad-rng", "3");
    page.$("lt-save-btn").click();
    await page.settle();
    const saves = page.posts("/api/lighting/config");
    assert.equal(saves.length, 1);
    assert.deepEqual(saves[0].body, { ...config, navi: { ...(extra.navi || {}), radius_factor: 3 } });
    assert.equal("actor" in saves[0].body, "actor" in extra);
    assert.deepEqual(plain(page.state.savedConfig), saves[0].body);
  }
});

test("Navi multipliers and the Warm White preset update the draft and send live patches", async () => {
  const page = await load({ hash: "sub=navi" });
  await page.input("lt-navi-int-rng", "2.5");
  await page.input("lt-navi-rad-num", "0.5", "change");
  page.$("lt-navi-col-g").value = "0.5";
  await page.input("lt-navi-col-b", "2", "change");
  page.preset("warm").click();
  await page.settle();
  const want = { intensity_factor: 2.5, radius_factor: 0.5, color_factor: [1, 0.5, 2], color: [1, 0.92, 0.8] };
  assert.deepEqual(plain(page.state.draftConfig.navi), want);
  assert.deepEqual(page.posts(NAVI), Object.entries(want).map(([k, v]) => SET({ [k]: v })));
  assert.equal(page.preset("warm").classList.contains("on"), true);
  assert.equal(page.preset("dynamic").classList.contains("on"), false);
});

test("Dynamic (Navi) resets the live light then re-applies only the remaining fields", async () => {
  const page = await load({ hash: "sub=navi", config: baseConfig({ navi: { intensity_factor: 2, color: [1, 0.92, 0.8] } }) });
  page.preset("dynamic").click();
  await page.settle();
  assert.deepEqual(page.posts(NAVI), [RESET, SET({ intensity_factor: 2 })]);
  assert.ok(page.calls.some(c => c.url === "/api/lighting/live/navi"), "polls after the resync");
  assert.equal(page.preset("dynamic").classList.contains("on"), true);

  page.$("lt-navi-int-rst").click();
  await page.settle();
  page.preset("warm").click();
  await page.settle();
  page.calls.length = 0;
  page.preset("dynamic").click();
  await page.settle();
  assert.deepEqual(page.posts(NAVI), [RESET]);
  assert.equal("navi" in page.state.draftConfig, false);
});

test("clearing absolute intensity or radius resyncs the live game", async () => {
  const page = await load({ hash: "sub=navi", config: baseConfig({ navi: { intensity: 5, radius: 2 } }) });
  page.$("lt-navi-abs-int-clr").click();
  await page.settle();
  assert.deepEqual(page.posts(NAVI), [RESET, SET({ radius: 2 })]);
  page.calls.length = 0;
  await page.input("lt-navi-abs-rad", "", "change");
  assert.deepEqual(page.posts(NAVI), [RESET]);
});

test("clearing a Navi field sends nothing with Live Preview off or no game", async () => {
  for (const connected of [true, false]) {
    const page = await load({ connected, config: baseConfig({ navi: { color: [1, 1, 1] } }) });
    if (connected) page.$("lt-sync-toggle").click();
    page.preset("dynamic").click();
    await page.settle();
    assert.deepEqual(page.posts(NAVI), []);
    assert.equal("navi" in page.state.draftConfig, false);
  }
});

test("Apply Config to Live resets first, and stops when the reset is refused", async () => {
  const navi = { intensity_factor: 2, radius: 3 };
  const page = await load({ hash: "sub=navi", config: baseConfig({ navi }) });
  page.$("lt-navi-apply").click();
  await page.settle();
  assert.deepEqual(page.posts(NAVI), [RESET, SET(navi)]);

  const refused = await load({
    hash: "sub=navi",
    config: baseConfig({ navi }),
    reply: u => (u.pathname === NAVI + "reset" ? { ok: false, error: "no game" } : null)
  });
  refused.$("lt-navi-apply").click();
  await refused.settle();
  assert.deepEqual(refused.posts(NAVI), [RESET]);
  assert.equal(refused.$("lt-status").className, "sl-status bad");
});

const ENEMIES = [
  { enemy: "Enemy_Lizalfos", name: "Lizalfos", family: "Lizalfos" },
  { enemy: "Enemy_Beamos", name: "Beamos", family: "Beamos" }
];
const PRESETS = "/api/recolor/presets";
const CONFIG = "/api/lighting/config";
const LIZ_PRESET = { PointLight_0: { intensity_factor: 2 }, "*": { radius_factor: 3 } };

function glowActor(key) {
  return {
    ok: true,
    key,
    file: "Enemy_Lizalfos",
    materials: [
      { name: "Mt_A", params: [
        { name: "p_emission_intensity", kind: "float", value: 5, vanilla: 1, changed: true },
        { name: "p_rim_color", kind: "vec3", value: [1, 1, 1], vanilla: [1, 1, 1], changed: false },
        { name: "p_base_color", kind: "vec3", value: [0, 1, 0], vanilla: [1, 1, 1], changed: true, curated: true }
      ] },
      { name: "Mt_B", params: [{ name: "p_emission_intensity", kind: "float", value: 5, vanilla: 2, changed: true }] }
    ]
  };
}

function loadActor(opts) {
  const o = opts || {};
  return load({
    hash: "sub=actor",
    config: baseConfig({ actor: o.actor || { Enemy_Lizalfos: LIZ_PRESET, Enemy_Beamos: { "*": { intensity_factor: 4 } } } }),
    connected: o.connected,
    reply: (u, sent) => {
      const own = o.reply && o.reply(u, sent);
      if (own) return own;
      if (u.pathname === "/api/behavior/enemies") return { enemies: ENEMIES };
      if (u.pathname === PRESETS) return sent ? { ok: true, ...sent, editable: true } : { presets: plain(o.presets || {}), editable: true };
      if (u.pathname === "/api/recolor/game" && sent.op === "get") return glowActor(sent.key === "target" ? "7.1" : sent.key);
      if (u.pathname === "/api/recolor/game" && sent.op === "spawn") return { ok: true, appeared: true, key: "50.1", file: sent.kind };
      return null;
    }
  });
}

test("Z-Target is named and pinned, so slider edits keep going to the same actor", async () => {
  const page = await loadActor({ actor: {} });
  assert.equal(page.state.actorLive.key, "7.1");
  assert.equal(page.state.actorSel.kind, "Enemy_Lizalfos");
  const range = page.$("lt-actor-lights").children[0].querySelector('input[type="range"]');
  range.value = "3";
  range.fire("input");
  await page.settle();
  assert.deepEqual(page.posts(ACTOR), [{ url: ACTOR + "set", body: { key: "7.1", rig: "PointLight_0", intensity_factor: 3 } }]);
  assert.deepEqual(plain(page.state.draftConfig.actor), { Enemy_Lizalfos: { PointLight_0: { intensity_factor: 3 } } });
  assert.equal(page.$("lt-dirty-badge").textContent, "1 unsaved change");
});

test("Save Preset writes only the selected actor and keeps area and Navi edits in the draft", async () => {
  const page = await loadActor();
  page.state.draftConfig.areas.A.storm = true;
  page.state.draftConfig.navi = { intensity: 9 };
  page.state.draftConfig.actor.Enemy_Beamos["*"].intensity_factor = 8;
  page.state.draftConfig.actor.Enemy_Lizalfos.PointLight_0.intensity_factor = 6;
  page.studio.open();
  await page.settle();
  page.calls.length = 0;
  page.$("lt-actor-preset-save").click();
  await page.settle();

  const liz = { ...LIZ_PRESET, PointLight_0: { intensity_factor: 6 } };
  const sent = page.posts(CONFIG);
  assert.equal(sent.length, 1);
  assert.deepEqual(sent[0].body, baseConfig({ actor: { Enemy_Lizalfos: liz, Enemy_Beamos: { "*": { intensity_factor: 4 } } } }));
  assert.deepEqual(plain(page.state.savedConfig.actor.Enemy_Lizalfos), liz);
  assert.equal(page.state.draftConfig.areas.A.storm, true);
  assert.deepEqual(plain(page.state.draftConfig.navi), { intensity: 9 });
  assert.equal(page.$("lt-dirty-badge").textContent, "3 unsaved changes");
  assert.equal(page.$("lt-actor-preset-badge").textContent, "Saved");
});

test("Remove Preset waits for Save Preset, and Revert to Saved brings it back", async () => {
  const page = await loadActor();
  page.$("lt-actor-preset-remove").click();
  assert.equal(page.state.draftConfig.actor.Enemy_Lizalfos, undefined);
  page.$("lt-actor-preset-revert").click();
  assert.deepEqual(plain(page.state.draftConfig.actor.Enemy_Lizalfos), LIZ_PRESET);
  assert.equal(page.$("lt-actor-preset-save").disabled, true);
  assert.deepEqual(page.posts("/api/lighting"), []);
  page.$("lt-actor-preset-remove").click();
  page.$("lt-actor-preset-save").click();
  await page.settle();
  assert.deepEqual(Object.keys(page.posts(CONFIG)[0].body.actor), ["Enemy_Beamos"]);
});

test("Apply Saved Preset resets the live actor, then sends * before the named rigs", async () => {
  const page = await loadActor();
  page.state.draftConfig.actor.Enemy_Lizalfos.PointLight_0.intensity_factor = 6;
  page.$("lt-actor-preset-apply").click();
  await page.settle();
  assert.deepEqual(page.posts(ACTOR), [
    { url: ACTOR + "reset", body: { key: "7.1" } },
    { url: ACTOR + "set", body: { key: "7.1", rig: "*", radius_factor: 3 } },
    { url: ACTOR + "set", body: { key: "7.1", rig: "PointLight_0", intensity_factor: 2 } }
  ]);
  assert.ok(page.calls.some(c => c.url === "/api/lighting/live/actor?key=7.1"));

  const refused = await loadActor({ reply: u => (u.pathname === ACTOR + "reset" ? { ok: false, error: "no game" } : null) });
  refused.$("lt-actor-preset-apply").click();
  await refused.settle();
  assert.equal(refused.posts(ACTOR).length, 1);
  assert.equal(refused.$("lt-status").className, "sl-status bad");
});

test("an enemy that is not in the scene shows its preset and spawns only on request", async () => {
  const page = await loadActor();
  await page.pick("Enemy_Beamos");
  assert.deepEqual(page.game("spawn"), []);
  assert.equal(page.$("lt-actor-offer").hidden, false);
  assert.ok(page.$("lt-actor-preset-rows").textContent.includes("×4.00"));
  assert.equal(page.$("lt-actor-lights").children.length, 1);
  assert.equal(page.$("lt-actor-preset-apply").disabled, true);
  const range = page.$("lt-actor-lights").querySelector('input[type="range"]');
  range.value = "5";
  range.fire("input");
  await page.settle();
  assert.deepEqual(page.posts(ACTOR), []);
  assert.equal(page.state.draftConfig.actor.Enemy_Beamos["*"].intensity_factor, 5);

  page.$("lt-actor-spawn").click();
  await page.settle();
  assert.deepEqual(page.game("spawn"), [{ op: "spawn", kind: "Enemy_Beamos" }]);
  assert.equal(page.state.actorLive.key, "50.1");
  assert.equal(page.$("lt-actor-offer").hidden, true);
  assert.deepEqual(page.errors, []);
});

test("offline, the picker still shows saved presets with badges and no live calls", async () => {
  const page = await loadActor({ connected: false });
  await page.pick("Enemy_Lizalfos");
  assert.equal(page.$("lt-actor-lights").children.length, 2);
  assert.equal(page.$("lt-actor-spawn").disabled, true);
  page.$("lt-actor-preset-remove").click();
  page.$("lt-actor-picker").querySelector(".ep-btn").click();
  const entry = page.$("lt-actor-picker").querySelector('button[data-enemy="Enemy_Lizalfos"]');
  assert.ok(entry.textContent.includes("Preset") && entry.textContent.includes("Unsaved"), entry.textContent);
  assert.equal(page.calls.some(c => c.url === "/api/recolor/game"), false);
});

test("material tiles show only emissive and rim values, set live, and undo per material", async () => {
  const page = await loadActor();
  const tiles = () => page.$("lt-actor-mat-tiles").children;
  assert.deepEqual(tiles().map(t => t.dataset.param), ["p_emission_intensity", "p_rim_color"]);
  const range = tiles()[0].querySelector('input[type="range"]');
  range.value = "7";
  range.fire("input");
  await page.settle();
  assert.deepEqual(page.game("set"), [{ op: "set", key: "7.1", material: "*", param: "p_emission_intensity", value: 7 }]);
  page.calls.length = 0;
  tiles()[0].querySelectorAll("button").find(b => b.textContent === "Undo").click();
  await page.settle();
  assert.deepEqual(page.game("set"), [
    { op: "set", key: "7.1", material: "Mt_A", param: "p_emission_intensity", value: 1 },
    { op: "set", key: "7.1", material: "Mt_B", param: "p_emission_intensity", value: 2 }
  ]);
  assert.deepEqual(page.game("reset"), []);

  page.$("lt-sync-toggle").click();
  assert.equal(tiles()[0].querySelector('input[type="range"]'), null);
  page.$("lt-actor-btn-player").click();
  await page.settle();
  assert.equal(page.$("lt-actor-mat-card").hidden, true);
  assert.equal(page.$("lt-actor-mat-note").hidden, false);
});

test("Save to Recolor Presets merges only emissive and rim values into this actor's entry", async () => {
  const other = { file: "Enemy_Beamos", materials: { M: { p_x: 1 } } };
  const had = { file: "Enemy_Lizalfos", scale: [2, 2, 2], materials: { Mt_A: { p_base_color: [1, 0, 0] } } };
  const page = await loadActor({ presets: { Other: other, Enemy_Lizalfos: had } });
  page.$("lt-actor-mat-save").click();
  await page.settle();
  assert.deepEqual(page.posts(PRESETS), [{ url: PRESETS, body: { presets: {
    Other: other,
    Enemy_Lizalfos: { ...had, materials: { Mt_A: { p_base_color: [1, 0, 0], p_emission_intensity: 5 }, Mt_B: { p_emission_intensity: 5 } } }
  } } }]);
  assert.deepEqual(page.errors, []);
});

test("the game picked in another tab becomes the Lighting game and drops the old actor", async () => {
  const page = await loadActor();
  page.live.publish({ live: true, pid: 11, target_pid: 11, games: [{ pid: 11 }] });
  await page.settle();
  page.$("lt-actor-btn-target").click();
  await page.settle();
  assert.equal(page.game("get").at(-1).pid, 11);
  page.live.publish({ live: true, pid: 22, target_pid: 22, games: [{ pid: 22 }] });
  assert.equal(page.$("lt-pid-select").value, "22");
  assert.equal(page.state.actorLive.key, "target");
  await page.settle();
});

test("Selected Actor switches by button, enemy picker, and custom key", async () => {
  const page = await load({ hash: "sub=actor" });
  const lastKey = () => page.calls.filter(c => c.url.startsWith("/api/lighting/live/actor?")).map(c => c.url).at(-1);
  const steps = [
    ["player", () => page.$("lt-actor-btn-player").click()],
    ["target", () => page.$("lt-actor-btn-target").click()],
    ["12.3", () => page.pick("Obj_Torch", "12.3")],
    ["99.4", () => { page.$("lt-actor-key-input").value = "99.4"; page.$("lt-actor-inspect").click(); }],
    ["5.6", () => { page.$("lt-actor-key-input").value = "5.6"; page.$("lt-actor-key-input").fire("keydown", { key: "Enter" }); }]
  ];
  assert.deepEqual(plain(page.state.actorNearby.found.map(n => [n.key, n.dist])), [["7.1", 2], ["12.3", 4]]);
  for (const [key, act] of steps) {
    await act();
    await page.settle();
    assert.equal(lastKey(), "/api/lighting/live/actor?key=" + key);
    assert.equal(page.state.actorLive.key, key);
    assert.equal(page.$("lt-actor-lights").children.length, 2);
  }
});

test("switching actor while a poll is in flight keeps the new selection", async () => {
  let release = null;
  const page = await load({
    hash: "sub=actor",
    reply: u => (release === null && u.searchParams.get("key") === "player"
      ? new Promise(r => { release = () => r({ connected: true, key: "player", lights: [] }); })
      : null)
  });
  page.$("lt-actor-btn-player").click();
  await page.settle();
  page.$("lt-actor-btn-target").click();
  release();
  await page.settle();
  assert.equal(page.state.actorLive.key, "target");
  assert.equal(page.$("lt-actor-lights").children.length, 2);
  assert.equal(page.calls.at(-1).url, "/api/lighting/live/actor?key=target");
});

test("actor light cards send per-rig patches and the reset buttons target one or all", async () => {
  const page = await load({ hash: "sub=actor" });
  const [first, second] = page.$("lt-actor-lights").children;
  assert.ok(first.textContent.includes("PointLight_0"));
  assert.ok(second.textContent.includes("SpotLight_1"));
  const ranges = first.querySelectorAll('input[type="range"]');
  assert.equal(ranges.length, 2);
  assert.equal(ranges[0].value, "2");
  assert.ok(first.querySelector('input[type="color"]'));

  ranges[0].value = "3";
  ranges[0].fire("input");
  await page.settle();
  ranges[1].value = "0.5";
  ranges[1].fire("input");
  await page.settle();
  const picker = second.querySelector('input[type="color"]');
  picker.value = "#ff0000";
  picker.fire("input");
  await page.settle();
  page.$("lt-actor-reset").click();
  await page.settle();
  page.$("lt-actor-reset-all").click();
  await page.settle();
  assert.deepEqual(page.posts(ACTOR), [
    { url: ACTOR + "set", body: { key: "target", rig: "PointLight_0", intensity_factor: 3 } },
    { url: ACTOR + "set", body: { key: "target", rig: "PointLight_0", radius_factor: 0.5 } },
    { url: ACTOR + "set", body: { key: "target", rig: "SpotLight_1", color_factor: [1, 0, 0] } },
    { url: ACTOR + "reset", body: { key: "target" } },
    { url: ACTOR + "reset", body: { key: "all" } }
  ]);
  assert.deepEqual(page.errors, []);
});
