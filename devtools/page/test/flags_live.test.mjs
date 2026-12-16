import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));

function load() {
  const window = {};
  const document = { getElementById: () => null, addEventListener: () => {} };
  vm.runInNewContext(fs.readFileSync(path.resolve(here, "..", "flags.js"), "utf8"), { window, document, URLSearchParams, setInterval: () => 1, Date });
  const live = window.FlagsStudio.live;
  live.W.byHex.set("0x00000001", { hex: "0x00000001", name: "IsOpen", ty: "Bool" });
  live.W.byHex.set("0x00000002", { hex: "0x00000002", name: "Timer", ty: "Int" });
  return live;
}

const reply = (seq, changes, more = {}) => ({ state: "on", why: "", pid: 5, run: 1, seq, missed: 0, changes, values: {}, ...more });
const change = (seq, hex, old, now, t = seq * 1000) => ({ seq, hex, old, new: now, t });

test("a bool flag's first change shows the value it had before", () => {
  const { takeLive, feedRows } = load();
  assert.equal(takeLive(reply(1, [change(1, "0x00000001", null, 1)])), 1);
  const [f] = feedRows().rows;
  assert.deepEqual([f.name, f.old, f.now, f.n], ["IsOpen", "false", "true", 1]);
});

test("a change sent twice is counted once, and the newest flag is first", () => {
  const { takeLive, feedRows } = load();
  takeLive(reply(1, [change(1, "0x00000001", null, 1)]));
  takeLive(reply(2, [change(1, "0x00000001", null, 1), change(2, "0x00000002", 4, 5)]));
  const { rows } = feedRows();
  assert.deepEqual(Array.from(rows, f => [f.name, f.n]), [["Timer", 1], ["IsOpen", 1]]);
});

test("a flag that changes all the time is hidden until asked for", () => {
  const { W, takeLive, feedRows } = load();
  const many = Array.from({ length: 12 }, (_, i) => change(i + 1, "0x00000002", i, i + 1, i * 100));
  takeLive(reply(13, [...many, change(13, "0x00000001", 0, 1)]));
  assert.deepEqual(Array.from(feedRows().rows, f => f.name), ["IsOpen"]);
  assert.equal(feedRows().noisy, 1);
  W.quiet = false;
  assert.equal(feedRows().rows.length, 2);
});

test("another game starts an empty list", () => {
  const { W, takeLive, feedRows } = load();
  takeLive(reply(9, [change(9, "0x00000001", 0, 1)]));
  takeLive(reply(1, [change(1, "0x00000002", 1, 2)], { pid: 6, run: 2 }));
  assert.deepEqual(Array.from(feedRows().rows, f => f.name), ["Timer"]);
  assert.equal(W.since, 1);
});
