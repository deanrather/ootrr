import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const NAMES = ["studio_live.js", "enemy_picker.js", "material_params.js"];
const SOURCES = NAMES.map(n => fs.readFileSync(path.resolve(here, "..", n), "utf8"));
const plain = v => JSON.parse(JSON.stringify(v));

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
    const names = () => this.className.split(/\s+/).filter(Boolean);
    this.classList = {
      contains: c => names().includes(c),
      add: c => { if (!names().includes(c)) this.className = names().concat(c).join(" "); },
      remove: c => { this.className = names().filter(x => x !== c).join(" "); }
    };
  }
  get textContent() { return this.tagName === "#text" ? this.data : this.childNodes.map(n => n.textContent).join(""); }
  set textContent(v) { this.replaceChildren(String(v)); }
  setAttribute(k, v) { this.attrs[k] = String(v); }
  appendChild(n) {
    n.remove();
    n.parentNode = this;
    this.childNodes.push(n);
    return n;
  }
  append(...ns) { for (const n of ns) this.appendChild(typeof n === "string" ? text(n) : n); }
  prepend(n) {
    this.appendChild(n);
    this.childNodes.unshift(this.childNodes.pop());
  }
  replaceChildren(...ns) {
    for (const n of this.childNodes) n.parentNode = null;
    this.childNodes = [];
    this.append(...ns);
  }
  remove() {
    if (this.parentNode) this.parentNode.childNodes = this.parentNode.childNodes.filter(n => n !== this);
    this.parentNode = null;
  }
  contains(n) { return n === this || this.childNodes.some(c => c.contains(n)); }
  focus() {}
  addEventListener(type, fn) { (this.listeners[type] = this.listeners[type] || []).push(fn); }
  removeEventListener(type, fn) { this.listeners[type] = (this.listeners[type] || []).filter(f => f !== fn); }
  fire(type, extra) {
    return Promise.all((this.listeners[type] || []).slice().map(fn => fn({ type, target: this, stopPropagation() {}, ...extra })));
  }
  click() { return this.disabled ? Promise.resolve() : this.fire("click"); }
  all(cls) {
    const kids = this.childNodes.flatMap(c => [c, ...c.all()]);
    return cls ? kids.filter(c => c.classList.contains(cls)) : kids;
  }
  one(cls) { return this.all(cls)[0]; }
}

function text(v) {
  const n = new El("#text");
  n.data = String(v);
  return n;
}

function load(opts) {
  const o = opts || {};
  const calls = [];
  const doc = new El("#document");
  doc.createElement = tag => new El(tag);
  doc.createTextNode = text;
  const window = { LONGSHOT_MOD: o.longshot === undefined ? true : o.longshot };
  const fetch = async (url, init) => {
    const body = init.body ? JSON.parse(init.body) : undefined;
    calls.push({ url, body, cache: init.cache });
    const [status, reply] = (o.reply && await o.reply(url, body, calls.length)) || [200, { ok: true }];
    return { ok: status < 400, status, json: async () => reply };
  };
  const ctx = vm.createContext({ window, document: doc, fetch, setTimeout, console, HOSTED: !!o.hosted });
  for (const s of SOURCES) vm.runInContext(s, ctx);
  return { ...window, doc, calls };
}

const ROWS = [
  { enemy: "Enemy_Keese_Fire", base: "Enemy_Keese_Fire", in_place: true, name: "Keese (Fire)", family: "Keese" },
  { enemy: "Enemy_C_IceBat", base: "Enemy_Keese", name: "Ice Bat", family: "Keese" },
  { enemy: "Enemy_Keese", base: "Enemy_Keese", in_place: true, name: "Keese", family: "Keese" },
  { enemy: "Enemy_Beamos", base: "Enemy_Beamos", in_place: true, name: "Beamos", family: "Beamos" },
  { enemy: "Enemy_Beamos_Dummy", base: "Enemy_Beamos_Dummy", in_place: true, name: "Beamos Prop", family: "Beamos" }
];

const MATERIALS = [
  { name: "Mt_A", params: [
    { name: "p_col", kind: "vec4", changed: true, curated: true, value: [2, 0, 0, 1], vanilla: [1, 0, 0, 1] },
    { name: "rim_power", kind: "float", changed: false, curated: true, value: 1, vanilla: 1 }
  ] },
  { name: "Mt_B", params: [
    { name: "p_col", kind: "vec4", changed: true, curated: true, value: [2, 0, 0, 1], vanilla: [0, 0, 1, 1] },
    { name: "hidden_one", kind: "float", changed: false, curated: false, value: 5, vanilla: 5 }
  ] },
  { name: "Mt_C", params: [{ name: "p_col", kind: "vec4", changed: false, curated: true, value: [0, 1, 0, 1], vanilla: [0, 1, 0, 1] }] }
];

test("feat: the shared modules hold no comments and build with the DOM only", () => {
  SOURCES.forEach((s, i) => {
    assert.doesNotMatch(s, /(^|[^:"'\\])\/\/|\/\*/m, NAMES[i]);
    assert.doesNotMatch(s, /innerHTML|outerHTML|insertAdjacentHTML/, NAMES[i]);
    assert.doesNotMatch(s, /^(?:async )?function /m, NAMES[i]);
  });
});

test("feat: both live payloads become one shape", () => {
  const { StudioLive: S } = load();
  const a = plain(S.normalize({ live: true, pid: 7, map: "M", target_pid: 7, warp: { ok: true } }));
  const b = plain(S.normalize({ connected: true, pid: 7, map: "M", targetPid: 7, games: [] }));
  assert.deepEqual(a, b);
  assert.deepEqual([a.state, a.connected, a.pid, a.targetPid, a.map], ["ok", true, 7, 7, "M"]);
  const refused = S.normalize({ live: true, pid: 7, warp: { ok: false, why: "not yours" } });
  assert.deepEqual([refused.state, refused.connected, refused.why], ["warn", false, "not yours"]);
  const seen = S.normalize({ connected: false, reason: "no pipe", games: [{ pid: 9 }] });
  assert.deepEqual([seen.state, seen.why], ["warn", "no pipe"]);
  assert.equal(S.normalize({ live: false, why: "none" }).state, "bad");
});

test("feat: the hosted page and a missing Longshot are never shown as connected", () => {
  for (const o of [{ hosted: true }, { longshot: false }]) {
    const { StudioLive: S, doc } = load(o);
    const got = S.normalize({ live: true, pid: 7 });
    assert.deepEqual([got.state, got.connected], ["bad", false]);
    const el = doc.createElement("div");
    S.mountBar(el, {}).update({ live: true, pid: 7, target_pid: 7 });
    assert.equal(el.one("sl-pid").hidden, true);
    assert.equal(el.one("sl-connect").hidden, true);
    assert.equal(el.one("sl-banner").hidden, false);
  }
});

test("feat: published state reaches subscribers until they leave", () => {
  const { StudioLive: S } = load();
  const got = [];
  const leave = S.subscribe(s => got.push(s.pid));
  S.publish({ live: true, pid: 1, games: [{ pid: 1 }, { pid: 2 }] });
  S.publish({ live: true, pid: 2 });
  assert.equal(S.state().games.length, 2);
  leave();
  S.publish({ live: true, pid: 3 });
  assert.deepEqual(got, [1, 2]);
});

test("feat: game calls run one at a time and wait out a busy tool", async () => {
  let open = 0;
  const { StudioLive: S, calls } = load({
    reply: async (url, body, n) => {
      assert.equal(++open, 1);
      await new Promise(r => setTimeout(r, 1));
      open--;
      return n < 3 ? [409, { error: "a recolor command is already running" }] : [200, { ok: true, op: body.op }];
    }
  });
  const got = await Promise.all([S.gameCall({ op: "nearby" }, { waitMs: 0 }), S.gameCall({ op: "noon" }, { waitMs: 0 })]);
  assert.deepEqual(got.map(g => g.op), ["nearby", "noon"]);
  assert.deepEqual(calls.map(c => c.body.op), ["nearby", "nearby", "nearby", "noon"]);
});

test("feat: a busy tool stops the retries at 30, and another refusal is not retried", async () => {
  const busy = load({ reply: () => [409, { error: "a recolor command is already running" }] });
  await assert.rejects(busy.StudioLive.gameCall({ op: "nearby" }, { waitMs: 0 }), { status: 409 });
  assert.equal(busy.calls.length, 30);
  const shut = load({ reply: () => [409, { error: "no running game is connected" }] });
  await assert.rejects(shut.StudioLive.gameCall({ op: "nearby" }, { waitMs: 0 }), /no running game/);
  assert.equal(shut.calls.length, 1);
});

test("feat: the chosen PID goes with every game call", async () => {
  const { StudioLive: S, calls } = load();
  await S.gameCall({ op: "noon" });
  await S.gameCall({ op: "noon" }, { pid: 5 });
  await S.authorize(8);
  await S.gameCall({ op: "noon" });
  assert.deepEqual(calls.map(c => [c.url, c.body.pid]), [
    ["/api/recolor/game", undefined],
    ["/api/recolor/game", 5],
    ["/api/live/select", 8],
    ["/api/live/control", 8],
    ["/api/recolor/game", 8]
  ]);
  assert.ok(calls.every(c => c.cache === "no-store"));
  await assert.rejects(S.authorize(0), /no running game PID/);
});

test("feat: a PID chosen elsewhere is followed, and an old poll does not undo a choice", async () => {
  const { StudioLive: S, calls } = load();
  S.publish({ live: true, pid: 4, target_pid: 4 });
  await S.select(6);
  S.publish({ live: true, pid: 4, target_pid: 4 });
  await S.gameCall({ op: "noon" });
  assert.equal(calls.at(-1).body.pid, 6);
  S.publish({ live: true, pid: 9, target_pid: 9 });
  await S.gameCall({ op: "noon" });
  assert.equal(calls.at(-1).body.pid, 9);
  S.publish({ live: true, pid: 9, target_pid: null });
  await S.gameCall({ op: "noon" });
  assert.equal(calls.at(-1).body.pid, undefined);
});

test("feat: the live bar offers a PID list and authorizes the seen game", async () => {
  let refuse = true;
  const { StudioLive: S, doc, calls } = load({ reply: url => (refuse && url.endsWith("control") ? [409, { error: "nope" }] : null) });
  const el = doc.createElement("div");
  const bar = S.mountBar(el, { onRefresh: () => {} });
  bar.update({ connected: false, reason: "locked", games: [{ pid: 3, user: "me" }, { pid: 4 }], targetPid: null });
  assert.deepEqual(el.one("sl-pid").childNodes.map(c => c.textContent), ["Auto", "PID 3 (me)", "PID 4"]);
  assert.equal(el.one("sl-connect").textContent, "Connect / Authorize PID 3");
  assert.match(el.one("sl-banner").textContent, /locked/);
  await el.one("sl-connect").click();
  assert.match(el.one("sl-banner").textContent, /nope/);
  refuse = false;
  el.one("sl-pid").value = "4";
  await el.one("sl-pid").fire("change");
  assert.equal(bar.selectedPid(), 4);
  assert.deepEqual(calls.at(-1), { url: "/api/live/select", body: { pid: 4 }, cache: "no-store" });
  bar.update({ connected: true, pid: 4, map: "M", games: [{ pid: 4 }] });
  assert.equal(el.one("sl-banner").hidden, true);
  assert.equal(el.one("sl-connect").hidden, true);
  bar.setPid(null);
  assert.equal(bar.selectedPid(), null);
});

test("feat: the status pill counts work in flight, then says how it ended", async () => {
  const { StudioLive: S, doc } = load();
  const el = doc.createElement("span");
  const btn = doc.createElement("button");
  const st = S.makeStatus(el);
  const ends = [];
  const wait = () => new Promise((ok, bad) => ends.push({ ok, bad }));
  const a = st.run("glow", wait, btn);
  assert.equal(el.textContent, "⟳ Applying… glow");
  const b = st.run("size", wait, btn);
  assert.equal(el.textContent, "⟳ Applying 2 changes…");
  ends[0].ok(5);
  assert.equal(await a, 5);
  assert.ok(btn.classList.contains("sl-btn-busy"));
  ends[1].bad(new Error("boom"));
  await assert.rejects(b, /boom/);
  assert.match(el.textContent, /^✗ size: boom · \d\d:\d\d:\d\d$/);
  assert.ok(!btn.classList.contains("sl-btn-busy"));
  st.set("saved", "ok");
  assert.match(el.textContent, /^✓ saved · /);
});

test("feat: enemies are grouped by family with vanilla kinds first", () => {
  const { EnemyPicker: E } = load();
  const got = E.groupEnemies(ROWS.filter(r => !E.isNonCombat(r)));
  assert.deepEqual(plain(got.map(g => [g.family, g.items.map(r => r.enemy)])), [
    ["Beamos", ["Enemy_Beamos"]],
    ["Keese", ["Enemy_Keese", "Enemy_Keese_Fire", "Enemy_C_IceBat"]]
  ]);
  assert.deepEqual(plain(got[1].items.map(r => E.variantLabel(r, "Keese"))), ["Base", "Fire", "Custom: IceBat"]);
  assert.equal(E.variantLabel({ kind: "Enemy_Stalfos", name: "Stalfos" }, "Stalfos"), "Base");
  assert.equal(E.isNonCombat({ enemy: "Enemy_C_X_Dummy" }), false);
  assert.equal(E.isNonCombat({ enemy: "Enemy_X_Dummy", non_combat: false }), false);
});

test("feat: nearby enemies keep their own keys unless one per kind is asked for", () => {
  const { EnemyPicker: E } = load();
  const map = new Map(ROWS.map(r => [r.enemy, r]));
  const actors = [
    { id: "1.1", name: "Enemy_Keese", dist: 2 },
    { id: "1.2", name: "Enemy_Keese", dist: "3.5" },
    { key: "1.3", file: "Enemy_Beamos" },
    { id: "1.4", name: "Enemy_Beamos_Dummy" },
    { id: "1.5", name: "Unknown" },
    null
  ];
  const all = E.extractNearby(actors, map);
  assert.deepEqual(plain(all.map(n => [n.key, n.dist, n.entry.enemy])), [["1.1", 2, "Enemy_Keese"], ["1.2", 3.5, "Enemy_Keese"], ["1.3", null, "Enemy_Beamos"]]);
  assert.deepEqual(plain(E.extractNearby(actors, Object.fromEntries(map), { dedupeByKind: true }).map(n => n.key)), ["1.1", "1.3"]);
  assert.deepEqual(plain(E.extractNearby(null, map)), []);
});

test("feat: the picker filters, badges and picks a kind or a live actor", async () => {
  const { EnemyPicker: E, doc } = load();
  const picks = [];
  const mount = doc.createElement("div");
  const p = E.create({
    mount,
    rows: ROWS,
    filters: [{ key: "tuned", label: "Tuned only", test: r => r.enemy === "Enemy_Beamos" }],
    sorts: [{ key: "name", label: "Name" }, { key: "last", label: "Reverse", compare: (a, b) => b.family.localeCompare(a.family) }],
    badge: r => (r.enemy === "Enemy_Keese" ? { text: "draft", cls: "dirty" } : null),
    onSelect: (row, near) => picks.push([row.enemy, near && near.key])
  });
  const listed = () => mount.one("ep-list").all().filter(e => e.dataset.enemy).map(e => e.dataset.enemy);
  await mount.one("ep-btn").click();
  assert.deepEqual(listed(), ["Enemy_Beamos", "Enemy_Keese", "Enemy_Keese_Fire", "Enemy_C_IceBat"]);
  assert.equal(mount.one("ep-badge").textContent, "draft");
  mount.one("ep-sort").value = "last";
  await mount.one("ep-sort").fire("change");
  assert.equal(listed().at(-1), "Enemy_Beamos");
  const [tuned, junk] = mount.all("ep-chk").map(l => l.childNodes[0]);
  tuned.checked = true;
  await tuned.fire("change");
  assert.deepEqual(listed(), ["Enemy_Beamos"]);
  tuned.checked = false;
  await tuned.fire("change");
  junk.checked = true;
  await junk.fire("change");
  assert.ok(listed().includes("Enemy_Beamos_Dummy"));
  mount.one("ep-search").value = "ice keese";
  await mount.one("ep-search").fire("input");
  assert.deepEqual(listed(), ["Enemy_C_IceBat"]);
  await mount.one("ep-single").click();
  assert.equal(mount.one("ep-panel").hidden, true);
  assert.equal(mount.one("ep-label").textContent, "Ice Bat");

  p.setNearby([{ key: "1.1", dist: 2, entry: ROWS[2] }, { key: "1.2", dist: null, entry: ROWS[2] }]);
  p.open();
  const near = mount.one("ep-live").all("ep-var");
  assert.deepEqual(near.map(n => n.textContent), ["Keese (2.0m) [1.1]", "Keese [1.2]"]);
  await near[1].click();
  assert.deepEqual(picks, [["Enemy_C_IceBat", null], ["Enemy_Keese", "1.2"]]);
  p.open();
  await doc.fire("click", { target: new El("p") });
  assert.equal(mount.one("ep-panel").hidden, true);
});

test("feat: only whole glow and rim words count as glow or rim", () => {
  const { MaterialParams: M } = load();
  for (const n of ["emission_color", "ns_emission_intensity", "emissive", "rim", "p_rim_power", "rimPower", "glow0", "bloom_mul", "self_illum", "selfIllum"]) assert.ok(M.isEmissiveOrRim(n), n);
  for (const n of ["trim", "trim_color", "primary", "p_primary_color", "grime", "self", "illum", "", null]) assert.ok(!M.isEmissiveOrRim(n), String(n));
});

test("bug: undo on all materials puts back each material's own vanilla value", () => {
  const { MaterialParams: M } = load();
  assert.deepEqual(plain(M.collectUndoCalls({ materials: MATERIALS }, "*", "p_col")), [
    { material: "Mt_A", param: "p_col", value: [1, 0, 0, 1] },
    { material: "Mt_B", param: "p_col", value: [0, 0, 1, 1] }
  ]);
  assert.deepEqual(plain(M.collectUndoCalls({ materials: MATERIALS }, "Mt_B", "p_col").map(c => c.material)), ["Mt_B"]);
  assert.deepEqual(plain(M.collectUndoCalls(null, "*", "p_col")), []);
});

test("feat: colors convert both ways and parameters filter", () => {
  const { MaterialParams: M } = load();
  assert.deepEqual(plain(M.colorToVec4("#ff0000", 2, 0.5, true)), [2, 0, 0, 0.5]);
  assert.deepEqual(plain(M.colorToVec4("#00ff00", 1, 1, false)), [0, 1, 0]);
  assert.equal(M.vecToHex([2, 1, 0]), "#ff8000");
  const names = (...a) => plain(M.filterParams(MATERIALS, ...a).list.map(p => p.name));
  assert.deepEqual(names("*", false, ""), ["p_col", "rim_power"]);
  assert.deepEqual(names("*", true, ""), ["p_col", "rim_power", "hidden_one"]);
  assert.deepEqual(names("*", false, "hidden"), ["hidden_one"]);
  assert.deepEqual(names("*", true, "", M.isEmissiveOrRim), ["rim_power"]);
  assert.equal(M.filterParams(MATERIALS, "Mt_A", false, "").total, 2);
});

test("feat: tiles show vanilla beside live and hand back edits and undo calls", async () => {
  const { MaterialParams: M, doc } = load();
  const el = doc.createElement("div");
  const edits = [];
  const undone = [];
  const got = M.renderTiles(el, { doc: { materials: MATERIALS }, matFilter: "*", onChange: c => edits.push(c), onUndo: c => undone.push(c) });
  assert.deepEqual(plain(got), { shown: 2, total: 3 });
  const [col, rim] = el.all("rc-tile");
  assert.equal(col.one("sl-badge").textContent, "Modified");
  assert.match(col.one("vanilla").textContent, /Vanilla\[1\.00, 0\.00, 0\.00, 1\.00\] \(varies by material\)/);
  assert.match(col.one("live").textContent, /Live\[2\.00, 0\.00, 0\.00, 1\.00\]/);
  await col.one("rc-mini").click();
  assert.deepEqual(plain(undone[0].map(c => c.material)), ["Mt_A", "Mt_B"]);
  assert.equal(rim.one("dirty").hidden, true);
  assert.equal(rim.one("rc-mini"), undefined);
  const range = rim.all().find(e => e.attrs.type === "range");
  range.value = "1.5";
  await range.fire("input");
  assert.deepEqual(plain(edits), [{ material: "*", param: "rim_power", value: 1.5 }]);
  assert.equal(rim.one("dirty").hidden, false);
  assert.match(rim.one("live").textContent, /1\.50/);
});
