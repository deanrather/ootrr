import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));

function load(fetch = () => Promise.reject(new Error("no fetch"))) {
  const window = {};
  const document = { getElementById: () => null, addEventListener: () => {} };
  vm.runInNewContext(fs.readFileSync(path.resolve(here, "..", "flags.js"), "utf8"), { window, document, URLSearchParams, setInterval: () => 1, Date, fetch });
  const live = window.FlagsStudio.live;
  live.W.byHex.set("0x00000001", { hex: "0x00000001", name: "IsOpen", ty: "Bool", save: true });
  live.W.byHex.set("0x00000002", { hex: "0x00000002", name: "Timer", ty: "Int", save: false });
  return live;
}

const reply = (seq, changes, more = {}) => ({ state: "on", why: "", pid: 5, run: 1, seq, missed: 0, changes, values: {}, ...more });
const change = (seq, hex, old, now, t = seq * 1000, more = {}) => ({ seq, hex, old, new: now, t, map: null, pos: null, event: false, ...more });
const names = rows => Array.from(rows, f => f.name || f.hex);

test("feat: a flag's first change says first seen, not a guessed value", () => {
  const { takeLive, feedRows } = load();
  assert.equal(takeLive(reply(1, [change(1, "0x00000001", null, 1)])), 1);
  const [f] = feedRows().rows;
  assert.deepEqual([f.name, f.old, f.now, f.n], ["IsOpen", null, "true", 1]);
});

test("feat: a change whose old value equals its new one is left out", () => {
  const { takeLive, feedRows, W } = load();
  assert.equal(takeLive(reply(2, [change(1, "0x578d41e1", 3, 3), change(2, "0x00000001", true, 1)])), 0);
  assert.equal(feedRows().rows.length, 0);
  assert.equal(W.log.length, 0);
});

test("feat: a change sent twice is counted once, and the newest flag is first", () => {
  const { takeLive, feedRows } = load();
  takeLive(reply(1, [change(1, "0x00000001", null, 1)]));
  takeLive(reply(2, [change(1, "0x00000001", null, 1), change(2, "0x00000002", 4, 5)]));
  const { rows } = feedRows();
  assert.deepEqual(Array.from(rows, f => [f.name, f.n]), [["Timer", 1], ["IsOpen", 1]]);
});

test("feat: a flag that changes all the time is hidden until asked for", () => {
  const { W, takeLive, feedRows } = load();
  const many = Array.from({ length: 12 }, (_, i) => change(i + 1, "0x00000002", i, i + 1, i * 100));
  takeLive(reply(13, [...many, change(13, "0x00000001", 0, 1)]));
  assert.deepEqual(names(feedRows().rows), ["IsOpen"]);
  assert.equal(feedRows().noisy, 1);
  W.quiet = false;
  assert.equal(feedRows().rows.length, 2);
});

test("feat: another game keeps the list and draws a new game line", () => {
  const { W, takeLive, feedRows, liveLabel } = load();
  takeLive(reply(9, [change(9, "0x00000001", 0, 1)]));
  takeLive(reply(9, [], { state: "restarting", why: "game restarting", pid: null }));
  assert.equal(liveLabel(), "Live: restarting");
  takeLive(reply(1, [change(1, "0x00000002", 1, 2)], { pid: 6, run: 2 }));
  const { rows, lines } = feedRows();
  assert.deepEqual(names(rows), ["Timer", "IsOpen"]);
  assert.deepEqual(Array.from(lines, l => l.text), ["new game"]);
  assert.ok(rows[1].i < lines[0].i && lines[0].i < rows[0].i);
  assert.equal(W.since, 1);
});

test("feat: since mark shows only the changes after the last mark", () => {
  const { W, takeLive, feedRows, addMark } = load();
  takeLive(reply(2, [change(1, "0x00000001", 0, 1), change(2, "0x00000002", 1, 2)]));
  addMark("before rupee");
  takeLive(reply(3, [change(3, "0x00000002", 2, 3)]));
  W.sinceMark = true;
  assert.deepEqual(names(feedRows().rows), ["Timer"]);
  assert.deepEqual(Array.from(feedRows().lines, l => l.text), ["Mark: before rupee"]);
  W.timeline = true;
  assert.deepEqual(Array.from(feedRows().rows, e => e.now), ["3"]);
  addMark("");
  assert.equal(feedRows().rows.length, 0);
  W.sinceMark = false;
  assert.equal(feedRows().rows.length, 3);
});

test("feat: the timeline lists every change in order with map and position, and the filters apply", () => {
  const { W, takeLive, feedRows } = load();
  const at = { map: "HyruleField", pos: [1, 2, 3] };
  takeLive(reply(3, [change(1, "0x00000001", 0, 1, 1000, at), change(2, "0x00000002", 1, 2), change(3, "0x00000001", 1, 0, 3000, at)]));
  W.timeline = true;
  assert.deepEqual(Array.from(feedRows().rows, e => [e.hex, e.now, e.map, e.pos && e.pos.join()]),
    [["0x00000001", "false", "HyruleField", "1,2,3"], ["0x00000002", "2", "", null], ["0x00000001", "true", "HyruleField", "1,2,3"]]);
  W.bools = true;
  assert.equal(feedRows().rows.length, 2);
  W.bools = false;
  W.hidden.add("0x00000001");
  assert.deepEqual(Array.from(feedRows().rows, e => e.hex), ["0x00000002"]);
  W.hidden.clear();
  const many = Array.from({ length: 2005 }, (_, i) => change(10 + i, "0x00000002", i, i + 1, 10000 + i));
  takeLive(reply(3000, many));
  W.quiet = false;
  assert.equal(feedRows().rows.length, 2000);
  assert.equal(feedRows().rows[0].now, "2005");
});

test("feat: saved only shows flags the save file keeps, in both views", () => {
  const { W, takeLive, feedRows } = load();
  takeLive(reply(2, [change(1, "0x00000001", 0, 1), change(2, "0x00000002", 1, 2)]));
  W.saved = true;
  assert.deepEqual(names(feedRows().rows), ["IsOpen"]);
  W.timeline = true;
  assert.deepEqual(Array.from(feedRows().rows, e => e.hex), ["0x00000001"]);
});

test("feat: a flag's origin is asked once and is its first writer, else its first reader", async () => {
  const asked = [];
  const answers = {
    "0x00000001": { writers: [{ kind: "logic", label: "Grp" }], readers: [{ kind: "banc", label: "Door" }] },
    "0x00000002": { writers: [], readers: [{ kind: "evflow", label: "Talk" }] },
    "0x00000003": { writers: [], readers: [] }
  };
  const fetch = url => {
    const hex = decodeURIComponent(url.split("q=")[1]);
    asked.push(hex);
    return Promise.resolve({ ok: true, json: () => Promise.resolve(answers[hex]) });
  };
  const { W, askOrigin } = load(fetch);
  const waits = ["0x00000001", "0x00000002", "0x00000003"].map(askOrigin);
  assert.equal(askOrigin("0x00000001"), undefined);
  assert.equal(W.origin.get("0x00000001"), null);
  await Promise.all(waits);
  assert.deepEqual(asked, ["0x00000001", "0x00000002", "0x00000003"]);
  assert.deepEqual([W.origin.get("0x00000001").label, W.origin.get("0x00000002").label, W.origin.get("0x00000003")], ["Grp", "Talk", false]);
});

function el(tag) {
  const e = {
    tag, kids: [], attrs: {}, on: {}, style: {}, className: "", textContent: "", nodeType: 1,
    setAttribute(k, v) { e.attrs[k] = v; }, append(...c) { e.kids.push(...c); }, replaceChildren(...c) { e.kids = c.map(k => k || { nodeType: 3, remove() {} }); },
    get childNodes() { return e.kids; }, addEventListener(t, f) { (e.on[t] = e.on[t] || []).push(f); },
  };
  return e;
}
const walk = (e, out = []) => { out.push(e); (e.kids || []).forEach(c => walk(c, out)); return out; };

async function loadDom(detail) {
  const ids = { "fl-feed-bar": el("div"), "fl-feed-rows": el("div") }, docOn = {}, timers = [], polls = [];
  const window = { DevTools: { currentTab: () => "romfs", currentSub: () => "flags", syncHash() {} }, addEventListener: (t, f) => { docOn[t] = f; } };
  const document = { getElementById: id => ids[id] || null, createElement: el, createTextNode: t => ({ nodeType: 3, textContent: t, remove() {} }), addEventListener: (t, f) => { docOn[t] = f; } };
  const rows = [{ hex: "0x00000001", name: "IsOpen", ty: "Bool", save: true }, { hex: "0x00000002", name: "Timer", ty: "Int", save: false }];
  const answer = j => Promise.resolve({ ok: true, status: 200, json: () => Promise.resolve(j) });
  const fetch = url => url.startsWith("/api/flags/summary") ? answer({ rows }) : url.startsWith("/api/flags/live") ? answer(reply(0, [])) : detail(url);
  vm.runInNewContext(fs.readFileSync(path.resolve(here, "..", "flags.js"), "utf8"), { window, document, URLSearchParams, setInterval: f => polls.push(f), setTimeout: f => timers.push(f), Date, fetch });
  docOn.DOMContentLoaded();
  await window.FlagsStudio.open();
  const poll = async () => { await polls[0](); await new Promise(r => setImmediate(r)); };
  return { live: window.FlagsStudio.live, box: ids["fl-feed-rows"], docOn, timers, poll };
}

test("bug: a refused or failed origin request shows … and is asked again at the next poll, not before", async () => {
  let mode = "refuse";
  const asked = [];
  const detail = url => {
    asked.push(url);
    if (mode === "refuse") return Promise.resolve({ ok: false, status: 500 });
    if (mode === "fail") return Promise.reject(new Error("down"));
    return Promise.resolve({ ok: true, json: () => Promise.resolve({ writers: [{ kind: "logic", label: "Grp" }], readers: [] }) });
  };
  const { live, box, poll } = await loadDom(detail);
  live.takeLive(reply(1, [change(1, "0x00000001", 0, 1)]));
  await live.askOrigin("0x00000001");
  live.renderFeed(true);
  const cell = () => walk(box).filter(e => e.tag === "td")[4];
  assert.deepEqual([live.W.origin.get("0x00000001"), cell().textContent, asked.length], [null, "…", 1]);
  mode = "fail";
  await poll();
  assert.deepEqual([live.W.origin.get("0x00000001"), asked.length], [null, 2]);
  mode = "ok";
  await poll();
  await poll();
  live.renderFeed(true);
  assert.deepEqual([live.W.origin.get("0x00000001").label, walk(cell()).find(e => e.tag === "button").textContent, asked.length], ["Grp", "Grp", 3]);
});

test("bug: the origin of a flag the server does not know is asked once", async () => {
  const asked = [];
  const { live, poll } = await loadDom(url => { asked.push(url); return Promise.resolve({ ok: false, status: 404 }); });
  await live.askOrigin("0x0000000a");
  await poll();
  await poll();
  assert.deepEqual([live.W.origin.get("0x0000000a"), asked.length], [false, 1]);
});

for (const end of ["dragend", "pointercancel", "blur"]) test("bug: a press on the list that ends in " + end + " does not stop its redraws", async () => {
  const { live, box, docOn, timers } = await loadDom(() => Promise.resolve({ ok: true, json: () => Promise.resolve({ writers: [], readers: [] }) }));
  live.renderFeed(false);
  const before = box.kids[0];
  (box.on.mousedown || []).forEach(f => f());
  live.takeLive(reply(1, [change(1, "0x00000001", 0, 1)]));
  (docOn[end] || (() => {}))();
  timers.forEach(f => f());
  assert.equal(live.W.held, false);
  assert.notEqual(box.kids[0], before);
});

test("bug: a redraw while the mouse is down on the list waits for the release, so the click is not lost", async () => {
  const { live, box, docOn, timers } = await loadDom(() => Promise.resolve({ ok: true, json: () => Promise.resolve({ writers: [], readers: [] }) }));
  live.takeLive(reply(1, [change(1, "0x00000001", 0, 1)]));
  live.renderFeed(false);
  const table = box.kids[0];
  (box.on.mousedown || []).forEach(f => f());
  live.takeLive(reply(2, [change(2, "0x00000002", 1, 2)]));
  live.renderFeed(false);
  assert.equal(box.kids[0], table);
  (docOn.mouseup || (() => {}))();
  assert.equal(box.kids[0], table);
  timers.forEach(f => f());
  assert.notEqual(box.kids[0], table);
});
