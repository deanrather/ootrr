import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const source = fs.readFileSync(path.resolve(here, "..", "lighting.js"), "utf8");
const plain = v => JSON.parse(JSON.stringify(v));
const camel = s => s.replace(/-([a-z])/g, (m, c) => c.toUpperCase());

class El {
  constructor(tag) {
    this.tagName = tag;
    this.childNodes = [];
    this.parentNode = null;
    this.attrs = {};
    this.dataset = {};
    this.style = {};
    this.className = "";
    this.hidden = false;
    this.disabled = false;
    this.value = "";
    this.data = "";
    this.listeners = {};
    const el = this;
    const names = () => el.className.split(/\s+/).filter(Boolean);
    this.classList = {
      contains: c => names().includes(c),
      add: c => { if (!names().includes(c)) el.className = names().concat(c).join(" "); },
      remove: c => { el.className = names().filter(x => x !== c).join(" "); },
      toggle: (c, on) => {
        const want = on === undefined ? !names().includes(c) : !!on;
        if (want) el.classList.add(c);
        else el.classList.remove(c);
        return want;
      }
    };
  }
  get id() { return this.attrs.id || ""; }
  get children() { return this.childNodes.filter(n => n.tagName !== "#text"); }
  get textContent() { return this.tagName === "#text" ? this.data : this.childNodes.map(n => n.textContent).join(""); }
  set textContent(v) { this.replaceChildren(text(v)); }
  setAttribute(k, v) { this.attrs[k] = String(v); }
  getAttribute(k) { return k in this.attrs ? this.attrs[k] : null; }
  appendChild(n) {
    n.remove();
    n.parentNode = this;
    this.childNodes.push(n);
    return n;
  }
  append(...ns) { for (const n of ns) this.appendChild(typeof n === "string" ? text(n) : n); }
  replaceChildren(...ns) {
    for (const n of this.childNodes) n.parentNode = null;
    this.childNodes = [];
    this.append(...ns);
  }
  remove() {
    if (!this.parentNode) return;
    this.parentNode.childNodes = this.parentNode.childNodes.filter(n => n !== this);
    this.parentNode = null;
  }
  addEventListener(type, fn) { (this.listeners[type] = this.listeners[type] || []).push(fn); }
  fire(type, extra) {
    for (const fn of this.listeners[type] || []) fn({ type, target: this, ...(extra || {}) });
  }
  click() { if (!this.disabled) this.fire("click"); }
  blur() { this.fire("blur"); }
  all() { return this.children.flatMap(c => [c, ...c.all()]); }
  matches(part) {
    const m = /^([a-z]*)(?:#([\w-]+))?(?:\.([\w-]+))?(?:\[([\w-]+)(?:="([^"]*)")?\])?$/.exec(part);
    if (!m) throw new Error("unsupported selector " + part);
    const [, tag, id, cls, attr, want] = m;
    if (tag && this.tagName !== tag) return false;
    if (id && this.id !== id) return false;
    if (cls && !this.classList.contains(cls)) return false;
    if (!attr) return true;
    const got = attr.startsWith("data-") ? this.dataset[camel(attr.slice(5))] : this.attrs[attr];
    return got !== undefined && (want === undefined || got === want);
  }
  querySelectorAll(sel) {
    let found = [this];
    for (const part of sel.trim().split(/\s+/)) {
      found = [...new Set(found.flatMap(e => e.all().filter(c => c.matches(part))))];
    }
    return found;
  }
  querySelector(sel) { return this.querySelectorAll(sel)[0] || null; }
}

function text(v) {
  const n = new El("#text");
  n.data = String(v);
  return n;
}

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
  const body = new El("body");
  const panel = new El("div");
  panel.setAttribute("id", "panel-lighting");
  body.appendChild(panel);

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

  const document = {
    createElement: tag => new El(tag),
    createTextNode: text,
    getElementById: id => body.all().find(e => e.id === id) || null,
    querySelector: s => body.querySelector(s),
    querySelectorAll: s => body.querySelectorAll(s)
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
  assert.ok(!page.state.lastStatusText.startsWith("Error"), page.state.lastStatusText);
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
  assert.equal(refused.state.lastStatusCls, "bad");
});

test("Selected Actor switches by button, nearby dropdown, and custom key", async () => {
  const page = await load({ hash: "sub=actor" });
  const lastKey = () => page.calls.filter(c => c.url.startsWith("/api/lighting/live/actor?")).map(c => c.url).at(-1);
  const steps = [
    ["player", () => page.$("lt-actor-btn-player").click()],
    ["target", () => page.$("lt-actor-btn-target").click()],
    ["12.3", () => { page.$("lt-actor-nearby-select").value = "12.3"; page.$("lt-actor-nearby-select").fire("change"); }],
    ["99.4", () => { page.$("lt-actor-key-input").value = "99.4"; page.$("lt-actor-inspect").click(); }],
    ["5.6", () => { page.$("lt-actor-key-input").value = "5.6"; page.$("lt-actor-key-input").fire("keydown", { key: "Enter" }); }]
  ];
  assert.deepEqual(page.$("lt-actor-nearby-select").children.map(c => c.value), ["", "7.1", "12.3"]);
  for (const [key, act] of steps) {
    act();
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
