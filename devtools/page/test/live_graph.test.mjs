import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const ctx = {};
vm.runInNewContext(fs.readFileSync(path.resolve(here, "..", "graph", "live-graph.js"), "utf8"), ctx);
const { infer, step, view, statusText, pinKey } = ctx.LiveGraph;

const pins = (names) => names.map((name) => ({ name }));
const and = (id, cls = "OperateAND", params = { UpdateOnce: false }) => ({ id, cls, params, ins: pins(["BoolMulti", "UpdateOnce"]), outs: pins(["False", "True"]) });
const actor = (id, ins, outs, params = {}) => ({ id, cls: "ActorLogicNpc", params, ins: pins(ins), outs: pins(outs) });
const wire = (a, ap, b, bp) => ({ from: [a, ap], to: [b, bp], kind: "signal" });
const out = (r, id, pin) => { const v = r.vals[pinKey(id, "out", pin)]; return v ? [v.v, v.how] : null; };

const goron = {
  nodes: [
    actor("1", ["IsForceArrived", "Logic_Create"], ["IsArrived"], { Logic_Create: true }),
    { id: "5", cls: "HoldGameDataGetBoolSimple", params: { GameDataArrayIndex: -1, GameDataNameBool: "BombHits" }, ins: pins(["GameDataArrayIndex", "GameDataNameBool"]), outs: pins(["Bool"]) },
    and("6"),
    { id: "9", cls: "TriggerGameDataSetBoolTrue", params: { GameDataNameBool: "Arrived" }, ins: pins(["IsDrive", "GameDataNameBool"]), outs: [] },
  ],
  wires: [wire("5", "Bool", "6", "BoolMulti"), wire("6", "True", "1", "IsForceArrived"), wire("1", "IsArrived", "9", "IsDrive")],
};
const on = (seq, nodes, changes = [], more = {}) => ({ state: "on", why: "", pid: 7, run: 1, map: "GoronCity_Child", on_map: true, seq, nodes, changes, ...more });

test("feat: an AND with one unknown input is unknown unless another input is false", () => {
  const rec = { nodes: [actor("a", [], ["X"]), actor("b", [], ["X"]), and("c")], wires: [wire("a", "X", "c", "BoolMulti"), wire("b", "X", "c", "BoolMulti")] };
  assert.equal(out(infer(rec, { a: { pins: { X: true } } }), "c", "True"), null);
  assert.deepEqual(out(infer(rec, { a: { pins: { X: true } }, b: { pins: { X: true } } }), "c", "True"), [true, "inferred"]);
  assert.deepEqual(out(infer(rec, { a: { pins: { X: false } } }), "c", "True"), [false, "inferred"]);
  assert.deepEqual(out(infer(rec, { a: { pins: { X: false } } }), "c", "False"), [true, "inferred"]);
});

test("feat: an OR is true from one true input and a NOT turns its input round", () => {
  const rec = { nodes: [actor("a", [], ["X"]), actor("b", [], ["X"]), and("c", "OperateOR"), { id: "d", cls: "OperateInvertBool", params: {}, ins: pins(["Bool"]), outs: pins(["Bool"]) }], wires: [wire("a", "X", "c", "BoolMulti"), wire("b", "X", "c", "BoolMulti"), wire("c", "True", "d", "Bool")] };
  const r = infer(rec, { a: { pins: { X: true } } });
  assert.deepEqual([out(r, "c", "True"), out(r, "d", "Bool")], [[true, "inferred"], [false, "inferred"]]);
  assert.equal(out(infer(rec, { a: { pins: { X: false } } }), "c", "True"), null);
});

test("feat: a chain of two logic nodes is inferred through both", () => {
  const rec = { nodes: [actor("a", [], ["X"]), and("b"), and("c")], wires: [wire("a", "X", "b", "BoolMulti"), wire("b", "True", "c", "BoolMulti")] };
  assert.deepEqual(out(infer(rec, { a: { pins: { X: true } } }), "c", "True"), [true, "inferred"]);
});

test("feat: a loop of logic nodes ends and stays unknown", () => {
  const rec = { nodes: [actor("a", [], ["X"]), and("b"), and("c")], wires: [wire("a", "X", "b", "BoolMulti"), wire("c", "True", "b", "BoolMulti"), wire("b", "True", "c", "BoolMulti")] };
  const r = infer(rec, { a: { pins: { X: true } } });
  assert.deepEqual([out(r, "b", "True"), out(r, "c", "True")], [null, null]);
  assert.deepEqual(out(infer(rec, { a: { pins: { X: false } } }), "c", "True"), [false, "inferred"]);
});

test("feat: a wired input read from the game tells the output at the other end", () => {
  const r = infer({ nodes: goron.nodes.filter((n) => n.id !== "5"), wires: goron.wires }, { 1: { pins: { IsForceArrived: true } } });
  assert.deepEqual(out(r, "6", "True"), [true, "inferred"]);
  assert.deepEqual({ ...r.vals[pinKey("1", "in", "IsForceArrived")] }, { v: true, how: "read" });
});

test("bug: an unwired bool input shows its parameter, not the 1 the game reads", () => {
  const r = infer(goron, { 1: { pins: { Logic_Create: true, IsArrived: false } } });
  assert.equal(r.vals[pinKey("1", "in", "Logic_Create")], undefined);
  assert.deepEqual({ ...r.vals[pinKey("1", "out", "IsArrived")] }, { v: false, how: "read" });
});

test("bug: a true/false flag's change reads false → true, not 0 → 1, and a number stays a number", () => {
  const rec = { nodes: [goron.nodes[1], { id: "n", cls: "HoldGameDataGetIntSimple", params: { GameDataNameInt: "Count" }, ins: [], outs: pins(["Int"]) }], wires: [] };
  const m = step(null, rec, on(2, { 5: { flag: "BombHits", value: 1 }, n: { flag: "Count", value: 1 } }, [{ seq: 1, t: 0, node: "5", pin: "value", old: 0, new: 1 }, { seq: 2, t: 0, node: "n", pin: "value", old: 0, new: 1 }]), 0);
  const v = view(rec, m, 0);
  assert.deepEqual([v.nodes["5"].line, v.nodes.n.line], ["flag true · value false → true, just now", "flag 1 · value 0 → 1, just now"]);
});

test("feat: a node with read values and no change yet says how many, so its tooltip can be reached", () => {
  const n = view(goron, step(null, goron, on(0, { 1: { pins: { IsForceArrived: true, IsArrived: false } } }), 0), 0).nodes["1"];
  assert.deepEqual([n.line, n.tip], ["2 values", "IsForceArrived true\nIsArrived false"]);
});

test("feat: a flag node with no value yet is unknown, not false", () => {
  assert.equal(out(infer(goron, { 5: { flag: "BombHits", value: null } }), "5", "Bool"), null);
  assert.equal(view(goron, step(null, goron, on(0, { 5: { flag: "BombHits", value: null } }), 0), 0).nodes["5"], undefined);
  const r = infer(goron, { 5: { flag: "BombHits", value: 1 } });
  assert.deepEqual([out(r, "5", "Bool"), out(r, "6", "True"), r.flags["5"]], [[true, "inferred"], [true, "inferred"], true]);
});

test("feat: a node flashes and says how long ago when a value changes", () => {
  let m = step(null, goron, on(0, { 1: { pins: { IsArrived: false } } }), 1000);
  m = step(m, goron, on(1, { 1: { pins: { IsArrived: true } } }, [{ seq: 1, t: 2000, node: "1", pin: "IsArrived", old: false, new: true }]), 2000);
  let v = view(goron, m, 2500);
  assert.deepEqual([v.nodes["1"].how, v.nodes["1"].flash, v.nodes["1"].line], ["read", 500, "IsArrived false → true, just now"]);
  assert.equal(v.lit[pinKey("1", "out", "IsArrived")], "read");
  v = view(goron, m, 5000);
  assert.deepEqual([v.nodes["1"].flash, v.nodes["1"].line], [null, "IsArrived false → true, 3 s ago"]);
});

test("bug: an inferred value that changes flashes its node, drawn as inferred, and its line says inferred", () => {
  let m = step(null, goron, on(0, { 5: { flag: "BombHits", value: 0 } }), 1000);
  m = step(m, goron, on(1, { 5: { flag: "BombHits", value: 1 } }), 3000);
  const v = view(goron, m, 3000);
  assert.deepEqual([v.nodes["6"].how, v.nodes["6"].flash, v.nodes["6"].line], ["inferred", 0, "True false → true (inferred), just now"]);
  assert.equal(view(goron, m, 5000).nodes["1"].line, "IsForceArrived false → true (inferred), 2 s ago");
});

test("feat: a trigger whose flag changes while its drive is on is shown as ran", () => {
  let m = step(null, goron, on(0, { 1: { pins: { IsArrived: true } }, 9: { flag: "Arrived", value: 0 } }), 0);
  m = step(m, goron, on(1, { 1: { pins: { IsArrived: true } }, 9: { flag: "Arrived", value: 1 } }, [{ seq: 1, t: 4000, node: "9", pin: "value", old: 0, new: 1 }]), 4000);
  assert.match(view(goron, m, 6000).nodes["9"].line, /^flag true · ran 2 s ago \(inferred\)/);
});

test("feat: a node the game removed while Link stays shows not in the game now, with its last change", () => {
  let m = step(null, goron, on(1, { 1: { pins: { IsArrived: true } } }, [{ seq: 1, t: 100, node: "1", pin: "IsArrived", old: false, new: true }]), 100);
  m = step(m, goron, on(1, {}), 200);
  const n = view(goron, m, 200).nodes["1"];
  assert.deepEqual([n.how, n.line], ["gone", "not in the game now · IsArrived false → true, just now"]);
});

test("feat: an off or restarting game with old nodes shows nothing live", () => {
  const nodes = { 1: { pins: { IsArrived: true } } };
  for (const st of ["off", "restarting"]) assert.equal(view(goron, step(null, goron, on(0, nodes, [], { state: st })), 0), null);
  assert.equal(view(goron, step(null, goron, on(0, nodes, [], { on_map: false })), 0), null);
});

test("feat: a new run forgets the old changes", () => {
  let m = step(null, goron, on(1, { 1: { pins: { IsArrived: true } } }, [{ seq: 1, t: 100, node: "1", pin: "IsArrived", old: false, new: true }]), 100);
  m = step(m, goron, on(0, { 1: { pins: { IsArrived: true } } }, [], { run: 2 }), 200);
  assert.equal(view(goron, m, 200).nodes["1"].line, "1 value");
});

test("feat: the status line goes by state first, then by map", () => {
  assert.equal(statusText(on(0, {}), true), "Live: game 7 in GoronCity_Child");
  assert.equal(statusText(on(0, {}, [], { on_map: false, map: "Kakariko_Child" }), true), "Link is not on this map (he is in Kakariko_Child)");
  assert.equal(statusText(on(0, {}, [], { state: "restarting" }), true), "Live: game restarting");
  assert.equal(statusText(on(0, {}, [], { state: "off", why: "no running game is connected" }), true), "Live: no running game is connected");
  assert.equal(statusText(on(0, {}), false), "Live: off");
});
