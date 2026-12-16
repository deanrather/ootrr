import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));

function makeEl(name) {
  const e = {
    name, attrs: {}, children: [], parentNode: null, textContent: "", style: {},
    classList: {
      set: new Set(),
      add(c) { this.set.add(c); }, remove(c) { this.set.delete(c); }, contains(c) { return this.set.has(c); },
      toggle(c, on) { if (on === undefined ? !this.set.has(c) : on) this.set.add(c); else this.set.delete(c); },
    },
    get firstChild() { return e.children[0] || null; },
    setAttribute(k, v) { e.attrs[k] = String(v); if (k === "class") { e.classList.set = new Set(String(v).split(/\s+/).filter(Boolean)); } },
    appendChild(c) { c.parentNode = e; e.children.push(c); return c; },
    removeChild(c) { e.children = e.children.filter((x) => x !== c); c.parentNode = null; return c; },
    addEventListener() {}, setPointerCapture() {},
    getComputedTextLength() { return e.textContent.length * 6; },
    getBoundingClientRect() { return { left: 0, top: 0, width: 1000, height: 700 }; },
  };
  return e;
}
const all = (e, out = []) => { out.push(e); e.children.forEach((c) => all(c, out)); return out; };
const ctx = { document: { createElementNS: (ns, n) => makeEl(n) } };
vm.runInNewContext(fs.readFileSync(path.resolve(here, "..", "graph", "node-graph.js"), "utf8") + "\nthis.NodeGraph = NodeGraph;", ctx);
vm.runInNewContext(fs.readFileSync(path.resolve(here, "..", "graph", "live-graph.js"), "utf8") + "\nthis.LiveGraph = LiveGraph;", ctx);
const { NodeGraph, LiveGraph } = ctx;

const pins = (names) => names.map((name) => ({ name }));
const rec = {
  nodes: [
    { id: "1", cls: "ActorLogicNpc", module: null, params: { Logic_Create: true }, ins: pins(["IsForceArrived", "Logic_Create"]), outs: pins(["IsArrived"]), actor: { gyaml: "Npc", instance: "Npc_1" } },
    { id: "6", cls: "OperateAND", short: "AND", module: null, params: { UpdateOnce: false }, ins: pins(["BoolMulti", "UpdateOnce"]), outs: pins(["False", "True"]) },
    { id: "8", cls: "ActorLogicNpc", module: null, params: {}, ins: pins([]), outs: pins(["Dead"]) },
  ],
  wires: [{ from: ["6", "True"], to: ["1", "IsForceArrived"], kind: "signal" }, { from: ["8", "Dead"], to: ["6", "BoolMulti"], kind: "signal" }],
  frames: [],
};
const ans = (nodes, changes = [], seq = 0) => ({ state: "on", why: "", pid: 7, run: 1, map: "GoronCity_Child", on_map: true, seq, nodes, changes });

function drawn() {
  const svg = makeEl("svg");
  const ng = NodeGraph.create(svg);
  ng.show(rec, {});
  const nodeG = (id) => all(svg).find((e) => e.attrs["data-id"] === id);
  return { svg, ng, nodeG };
}

test("feat: each drawn pin with a value shows it beside the pin, and a wire carrying true is lit", () => {
  const { svg, ng, nodeG } = drawn();
  let m = LiveGraph.step(null, rec, ans({ 1: { pins: { IsForceArrived: true, Logic_Create: true, IsArrived: false } }, 8: { pins: { Dead: false } } }), 0);
  m = LiveGraph.step(m, rec, ans({ 1: { pins: { IsForceArrived: true, Logic_Create: true, IsArrived: false } } }, [{ seq: 1, t: 900, node: "1", pin: "IsArrived", old: true, new: false }], 1), 1000);
  ng.setLive(LiveGraph.view(rec, m, 1000));
  const texts = (id) => all(nodeG(id)).filter((e) => e.classList.contains("ng-lv")).map((e) => [e.textContent, [...e.classList.set].join(" ")]);
  assert.deepEqual(texts("1"), [["true", "ng-lv ng-lv-read"]]);
  const line = all(nodeG("1")).find((e) => e.classList.contains("ng-lv-line"));
  assert.deepEqual([line.textContent, line.children[0].textContent], ["IsArrived true → false, just now", "IsForceArrived true\nIsArrived false"]);
  assert.deepEqual(texts("6"), [["true", "ng-lv ng-lv-inferred"]]);
  assert.equal(nodeG("1").classList.contains("ng-live-read"), true);
  assert.equal(nodeG("6").classList.contains("ng-live-inferred"), true);
  assert.equal(all(nodeG("1")).filter((e) => e.classList.contains("ng-live-flash")).length, 1);
  const lit = all(svg).filter((e) => e.classList.contains("ng-live-on"));
  assert.equal(lit.length, 1);
  assert.equal(nodeG("8").classList.contains("ng-live-gone"), true);
});

test("bug: a wire lit from an inferred true is drawn dashed, one lit from a read true solid", () => {
  const { svg, ng } = drawn();
  ng.setLive(LiveGraph.view(rec, LiveGraph.step(null, rec, ans({ 8: { pins: { Dead: true } } }), 0), 0));
  const wire = (from) => all(svg).find((e) => e.classList.contains("ng-live-on") && all(e).some((c) => c.name === "title" && c.textContent.startsWith(from)));
  assert.deepEqual([wire("Dead").classList.contains("ng-live-guess"), wire("True").classList.contains("ng-live-guess")], [false, true]);
});

test("feat: a poll keeps the nodes, their places and the view, and Live off clears the values", () => {
  const { ng, nodeG } = drawn();
  const g = nodeG("1"), place = g.attrs.transform;
  ng.setView(12, 34, 2);
  ng.setLive(LiveGraph.view(rec, LiveGraph.step(null, rec, ans({ 1: { pins: { IsArrived: true } } }), 0), 0));
  ng.setLive(LiveGraph.view(rec, LiveGraph.step(null, rec, ans({ 1: { pins: { IsArrived: false } } }), 0), 0));
  assert.equal(nodeG("1"), g);
  assert.equal(g.attrs.transform, place);
  assert.deepEqual({ ...ng.getView() }, { x: 12, y: 34, k: 2 });
  assert.equal(all(g).filter((e) => e.classList.contains("ng-live")).length, 1);
  ng.setLive(null);
  assert.equal(all(g).filter((e) => e.classList.contains("ng-live")).length, 0);
  assert.equal(g.classList.contains("ng-live-read"), false);
});
