import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const page = (p) => readFileSync(new URL(p, import.meta.url), "utf8");
const src = page("../score_overlay.js");
const { add_point, badge, lines, make_store, one_line, put_back, set_score, shown, spaced, spread, spreads, take_out, together } = await import(`data:text/javascript;base64,${Buffer.from(src).toString("base64")}`);

const pick = (value, name, also = []) => ({ value, name, tip: "", also });
const ROWS = [
  { id: "flip", label: "Flip", tip: "", kind: "toggle", default: "false", picks: [pick("false", "Off"), pick("true", "On")] },
  { id: "keys", label: "Keys", tip: "", kind: "choice", default: "own", picks: [pick("own", "Own"), pick("far", "Far"), pick("any", "Any")] },
  { id: "health", label: "Health", tip: "", kind: "number", default: 100, picks: [], min: 25, max: 500, times: 100, min_label: "One hit" },
  { id: "gifts", label: "Gifts", tip: "", kind: "number", default: 9, picks: [], min: 1, max: 9, times: 0, min_label: null },
  { id: "hearts", label: "Hearts", tip: "", kind: "number", default: 3, picks: [], min: 1, max: 20, times: 0, min_label: null },
  { id: "foes", label: "Foes", tip: "", kind: "multi", default: 3, picks: [] },
  { id: "items", label: "Items", tip: "", kind: "list", default: 0, picks: [] },
  { id: "shops", label: "Shops", tip: "", kind: "toggle", default: "false", picks: [pick("false", "Off"), pick("true", "Some"), pick("true", "All", [{ id: "shops_b", value: "true" }])] },
];
const row = (id) => ROWS.find((r) => r.id === id);
const names = (id, scores = {}) => lines(row(id), scores).map((l) => l.name);
const at = (id, scores, name) => lines(row(id), scores).find((l) => l.name === name);
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

function server(scores = {}) {
  const s = { scores: structuredClone(scores), done: [], calls: [], fail: null };
  s.send = async (method, path, body) => {
    await wait(1);
    s.calls.push([method, path, body]);
    if (method === "GET") return { rows: ROWS, scores: structuredClone(s.scores), done: [...s.done], most: { randomness: 0, difficulty: 0 }, far: 200 };
    if (s.fail) throw s.fail;
    if (path.endsWith("done")) {
      s.done = s.done.filter((x) => x !== body.id);
      if (body.done) s.done.push(body.id);
      return { done: s.done };
    }
    if (JSON.stringify(body.was) !== JSON.stringify(s.scores[body.id] || null)) throw Object.assign(new Error("The scores changed somewhere else."), { status: 409 });
    if (body.now) s.scores[body.id] = structuredClone(body.now);
    else delete s.scores[body.id];
    return { row: body.now, most: { randomness: 1, difficulty: 2 } };
  };
  return s;
}

test("each kind of setting lists what can be scored", () => {
  assert.deepEqual(names("flip"), ["On"]);
  assert.deepEqual(names("keys"), ["Own", "Far", "Any"]);
  assert.deepEqual(lines(row("keys"), {}).map((l) => l.fixed), [true, false, false]);
  assert.deepEqual(names("gifts"), ["1", "2", "3", "4", "5", "6", "7", "8", "9"]);
  assert.deepEqual(names("health").slice(0, 4), ["One hit", "0.5x", "1x", "1.5x"]);
  assert.ok(names("health", { health: [{ at: 60 }, { at: 100 }] }).includes("0.6x"));
  assert.deepEqual(names("foes"), ["each one un-ticked"]);
  assert.deepEqual(names("items"), ["each one ticked"]);
  assert.deepEqual(names("shops"), ["Off", "Some", "All"]);
  assert.deepEqual(ROWS.filter(one_line).map((r) => r.id), ["flip", "foes", "items"]);
});

test("an option that also sets another setting shows the sum and saves on the other one", () => {
  const scores = { shops: { true: { randomness: 2 } }, shops_b: { true: { randomness: 3, difficulty: 1 } } };
  const all = at("shops", scores, "All");
  assert.deepEqual(all.v, { randomness: 5, difficulty: 1 });
  assert.deepEqual(set_score(row("shops"), scores, all, "randomness", 9), { id: "shops_b", now: { true: { randomness: 7, difficulty: 1 } } });
  assert.deepEqual(set_score(row("shops"), scores, at("shops", scores, "Some"), "randomness", 4).id, "shops");
  assert.equal(badge(row("shops"), scores, "randomness"), "+5");
});

test("zero removes the number, taking off marks the option and points are deleted", () => {
  const scores = { keys: { far: { randomness: 2, difficulty: 1 } }, health: [{ at: 25, difficulty: -9 }, { at: 60 }, { at: 100 }] };
  assert.deepEqual(set_score(row("keys"), scores, at("keys", scores, "Far"), "randomness", 0).now, { far: { difficulty: 1 } });
  const off = take_out(row("keys"), scores, at("keys", scores, "Far"));
  assert.deepEqual(off.now, { far: { skip: true } });
  const back = put_back(row("keys"), { keys: off.now }, at("keys", { keys: off.now }, "Far"), { randomness: 2, difficulty: 1 });
  assert.deepEqual(back.now, scores.keys);
  const fewer = take_out(row("health"), scores, at("health", scores, "0.6x")).now;
  assert.deepEqual(fewer.map((p) => p.at), shown(row("health")));
  assert.deepEqual(fewer[0], { at: 25, difficulty: -9 });
  assert.equal(badge(row("health"), scores, "difficulty"), "-9");
});

test("a new point lies on the line between its neighbours", () => {
  const scores = { health: [{ at: 100 }, { at: 500, difficulty: 20, randomness: 4 }] };
  assert.deepEqual(add_point(row("health"), scores, 320).now.find((p) => p.at === 320), { at: 320, randomness: 2, difficulty: 11 });
  assert.deepEqual(add_point(row("health"), {}, 60).now.find((p) => p.at === 60), { at: 60 });
  for (const n of [100, 24, 501, 1.5, NaN]) assert.equal(add_point(row("health"), scores, n), null);
});

test("a number setting lists every value, or evenly spaced ones when there are many", () => {
  const range = (min, max, usual) => ({ ...row("gifts"), min, max, default: usual });
  assert.deepEqual(shown(range(0, 6, 6)), [0, 1, 2, 3, 4, 5, 6]);
  assert.equal(shown(row("hearts")).length, 20);
  assert.deepEqual([spaced(row("gifts")), spaced(row("hearts")), spaced(row("health"))], [false, false, true]);
  assert.deepEqual(shown(range(1, 100, 20)).slice(0, 5), [1, 5, 10, 15, 20]);
  assert.deepEqual(shown(range(0, 39, 0)).slice(-3), [36, 38, 39]);
  for (const r of [range(1, 100, 33), range(0, 5000, 7), range(25, 500, 100), range(100, 1000, 100), range(4, 4, 4)]) {
    const all = shown(r);
    assert.ok(all.length <= 24 && [r.min, r.default, r.max].every((n) => all.includes(n)), String(all));
    assert.deepEqual(all, [...new Set(all)].sort((a, b) => a - b));
  }
});

test("a value without a score of its own shows the number on the line, rounded as the randomizer does", () => {
  const v = (id, scores, key) => lines(row(id), scores).find((l) => l.key === key).v;
  const scores = { gifts: [{ at: 1, randomness: 4, difficulty: -4 }, { at: 9 }] };
  assert.deepEqual([2, 3, 4, 8].map((n) => v("gifts", scores, n).randomness), [3, 3, 2, undefined]);
  assert.deepEqual([2, 3, 4, 8].map((n) => v("gifts", scores, n).difficulty), [-3, -3, -2, undefined]);
  assert.deepEqual(v("hearts", { hearts: [{ at: 3 }, { at: 10, difficulty: 2 }] }, 20), { at: 20, difficulty: 2 });
  assert.equal(lines(row("gifts"), {}).filter((l) => l.fixed).map((l) => l.key).join(), "9");
});

test("changing one value leaves every other value as it was", () => {
  const scores = { gifts: [{ at: 1, randomness: 4, difficulty: -4 }, { at: 9 }] };
  const before = lines(row("gifts"), scores);
  const { now } = set_score(row("gifts"), scores, at("gifts", scores, "5"), "randomness", 9);
  const after = lines(row("gifts"), { gifts: now });
  for (const [i, l] of after.entries()) {
    assert.equal(l.v.randomness, l.key === 5 ? 9 : before[i].v.randomness);
    assert.equal(l.v.difficulty, before[i].v.difficulty);
  }
  const one = set_score(row("gifts"), {}, at("gifts", {}, "5"), "randomness", 9).now;
  assert.equal(set_score(row("gifts"), { gifts: one }, at("gifts", { gifts: one }, "5"), "randomness", 0).now, null);
});

test("spreading fills one side from 0 at the default to the number at its end", () => {
  const r = row("gifts");
  const start = { gifts: [{ at: 1, randomness: 4, difficulty: -4 }, { at: 9 }] };
  const half = { gifts: spread(r, start, spreads(r, start).top, "randomness").now };
  assert.deepEqual(half.gifts.map((p) => p.difficulty), lines(r, start).map((l) => l.v.difficulty));
  const { now } = spread(r, half, spreads(r, half).top, "difficulty");
  assert.deepEqual(now.map((p) => p.randomness || 0), [4, 4, 3, 3, 2, 2, 1, 1, 0]);
  assert.deepEqual(now.map((p) => p.difficulty || 0), [-4, -4, -3, -3, -2, -2, -1, -1, 0]);
  const hearts = { hearts: [{ at: 1, difficulty: 6 }, { at: 3 }, { at: 20, difficulty: -14 }] };
  const up = spread(row("hearts"), hearts, spreads(row("hearts"), hearts).bottom, "difficulty").now;
  assert.deepEqual(up.slice(0, 4).map((p) => p.difficulty || 0), [6, 3, 0, -1]);
  assert.equal(up.at(-1).difficulty, -14);
  assert.equal(spread(r, { gifts: [{ at: 1 }, { at: 5, randomness: 3 }, { at: 9 }] }, { zero: 9, end: 1 }, "randomness").now, null);
});

test("a list that ends at the default also spreads from 0 at its first value", () => {
  const r = row("gifts");
  const start = { gifts: [{ at: 1, randomness: 5, difficulty: 2 }, { at: 8, randomness: 7 }, { at: 9 }] };
  const { top, bottom } = spreads(r, start);
  assert.deepEqual([top, bottom], [{ zero: 9, end: 1 }, { zero: 1, end: 8 }]);
  const { now } = spread(r, start, bottom, "randomness");
  assert.deepEqual(now.map((p) => p.randomness || 0), [0, 1, 2, 3, 4, 5, 6, 7, 0]);
  assert.deepEqual(now.map((p) => p.difficulty || 0), lines(r, start).map((l) => l.v.difficulty || 0));
  assert.deepEqual(spreads(row("hearts"), {}), { top: { zero: 3, end: 1 }, bottom: { zero: 3, end: 20 } });
  assert.deepEqual(spreads({ ...r, default: 1 }, {}), { top: null, bottom: { zero: 1, end: 9 } });
  assert.deepEqual(spreads({ ...r, default: 8 }, {}).bottom, { zero: 1, end: 7 });
  assert.deepEqual(spreads({ ...r, min: 8 }, {}), { top: null, bottom: null });
});

test("one spread is one save and one undo", async () => {
  const s = server({ gifts: [{ at: 1, randomness: 4 }, { at: 9 }] });
  const st = make_store(s.send);
  await st.load();
  const start = structuredClone(s.scores);
  st.spread(row("gifts"), { zero: 9, end: 1 }, "randomness");
  await st.settled();
  assert.equal(s.calls.filter((c) => c[1] === "/api/score" && c[0] === "POST").length, 1);
  assert.equal(s.scores.gifts.length, 9);
  st.undo();
  await st.settled();
  assert.deepEqual(s.scores, start);
  assert.deepEqual(s.done, []);
});

test("edits save in order, tick the setting, and undo step by step", async () => {
  const s = server({ shops_b: { true: { randomness: 3 } } });
  const st = make_store(s.send);
  await st.load();
  const start = structuredClone(s.scores);
  st.set(row("shops"), at("shops", st.scores, "All"), "randomness", 8);
  st.set(row("shops"), at("shops", st.scores, "Some"), "randomness", 1);
  assert.deepEqual(at("shops", st.scores, "All").v.randomness, 9);
  await st.settled();
  assert.deepEqual(s.scores, { shops: { true: { randomness: 1 } }, shops_b: { true: { randomness: 8 } } });
  assert.deepEqual(s.done, ["shops"]);
  assert.deepEqual(st.most, { randomness: 1, difficulty: 2 });
  st.undo();
  st.undo();
  st.undo();
  await st.settled();
  assert.deepEqual(s.scores, start);
  assert.deepEqual(s.done, []);
});

test("an option taken off comes back with its scores", async () => {
  const s = server({ keys: { far: { randomness: 2 } } });
  const st = make_store(s.send);
  await st.load();
  st.remove(row("keys"), at("keys", st.scores, "Far"));
  assert.deepEqual(st.scores.keys, { far: { skip: true } });
  st.back(row("keys"), at("keys", st.scores, "Far"));
  await st.settled();
  assert.deepEqual(s.scores, { keys: { far: { randomness: 2 } } });
});

test("a refused save says why, shows the file again and forgets what was waiting", async () => {
  const s = server({ flip: { true: { randomness: 2 } } });
  const st = make_store(s.send);
  await st.load();
  s.scores.flip.true.randomness = 5;
  st.set(row("flip"), at("flip", st.scores, "On"), "randomness", 3);
  st.set(row("flip"), at("flip", st.scores, "On"), "randomness", 4);
  await st.settled();
  assert.equal(st.message, "The scores changed somewhere else.");
  assert.deepEqual(st.scores, { flip: { true: { randomness: 5 } } });
  assert.equal(st.done.size, 0);
  assert.equal(s.calls.filter((c) => c[0] === "POST").length, 1);
  st.undo();
  st.mark("flip", true);
  st.set(row("flip"), at("flip", st.scores, "On"), "randomness", 6);
  await st.settled();
  assert.equal(st.message, "");
  assert.deepEqual(s.scores, { flip: { true: { randomness: 6 } } });
});

test("undo never takes back a change made somewhere else", async () => {
  const s = server({ flip: { true: { randomness: 2 } }, keys: { far: { randomness: 1 } } });
  const st = make_store(s.send);
  await st.load();
  st.set(row("keys"), at("keys", st.scores, "Far"), "randomness", 5);
  st.set(row("flip"), at("flip", st.scores, "On"), "randomness", 3);
  await st.settled();
  s.scores.flip = { true: { randomness: 9, difficulty: 9 } };
  await st.load();
  st.undo();
  st.undo();
  await st.settled();
  assert.deepEqual(s.scores, { flip: { true: { randomness: 9, difficulty: 9 } }, keys: { far: { randomness: 1 } } });
});

test("an edit made while the scores load again is kept", async () => {
  const s = server({ flip: { true: { randomness: 2 } } });
  const st = make_store(s.send);
  await st.load();
  const again = st.load();
  st.set(row("flip"), at("flip", st.scores, "On"), "randomness", 3);
  await again;
  assert.equal(st.scores.flip.true.randomness, 3);
  await st.settled();
  st.set(row("flip"), at("flip", st.scores, "On"), "randomness", 4);
  await st.settled();
  assert.equal(st.message, "");
  assert.deepEqual(s.scores, { flip: { true: { randomness: 4 } } });
});

test("when the program is gone the last saved scores come back", async () => {
  const s = server({ flip: { true: { randomness: 2 } } });
  let gone = false;
  const st = make_store((...a) => (gone ? Promise.reject(new Error("No answer.")) : s.send(...a)));
  await st.load();
  gone = true;
  st.set(row("flip"), at("flip", st.scores, "On"), "randomness", 3);
  await st.settled();
  assert.deepEqual(st.scores, { flip: { true: { randomness: 2 } } });
  assert.equal(st.message, "Your last change was not saved. No answer.");
});

test("the randomizer page still marks its settings the way the overlay finds them", () => {
  const made = [page("../../../web/assets/js/controls.js"), page("../../../web/assets/js/menu.js")].join("\n").split("\n").filter((l) => l.includes('"data-id": s.id'));
  assert.ok(made.length >= 4, "no settings are marked with data-id");
  for (const l of made) assert.match(l, /class: "w", "data-id": s\.id/);
  for (const f of ["controls.js", "menu.js"]) assert.match(page(`../../../web/assets/js/${f}`), /class: "wl"/);
  assert.match(page("../../../web/assets/index.html"), /id="main"/);
  assert.match(page("../../../web/assets/js/theme.js"), /id: "theme-pick"/);
  assert.match(page("../../../web/assets/js/theme.js"), /for: "theme-pick"/);
  assert.match(src, /#theme-pick, \[for=theme-pick\]/);
});

test("every real setting on the page can be opened and scored", { skip: !process.env.SCORE_DATA }, () => {
  const j = JSON.parse(readFileSync(process.env.SCORE_DATA, "utf8"));
  assert.ok(j.rows.length > 100);
  for (const r of j.rows) {
    assert.ok(lines(r, j.scores).length, `${r.id} opens with nothing in it`);
    const free = lines(r, j.scores).filter((l) => !l.fixed && !l.v.skip);
    assert.equal(new Set(lines(r, j.scores).map((l) => l.uid)).size, lines(r, j.scores).length, `${r.id} has two lines alike`);
    for (const l of free) {
      const next = set_score(r, j.scores, l, "randomness", 7);
      const after = lines(r, { ...j.scores, [next.id]: next.now }).find((x) => x.uid === l.uid);
      assert.equal(after.v.randomness, 7, `${r.id}, ${l.name}`);
    }
  }
});

test("feat: the bar says what one seed reaches of both scores, and names the settings that hold it back", () => {
  const rows = new Map(ROWS.map((r) => [r.id, r]));
  const most = { randomness: 5, difficulty: 9, both: { randomness: 999, difficulty: 988 }, clash: ["keys", "gone"] };
  assert.deepEqual(together(most, rows), { text: "999 Randomness / 988 Difficulty", why: "Held back by: Keys, gone" });
  assert.equal(together({ ...most, clash: [] }, rows).why, "");
  assert.equal(together({}, rows), null);
});
