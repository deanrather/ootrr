import assert from "node:assert/strict";
import { SCORES, most_added, tier, totals } from "../../web/assets/js/scores.js";

const schema = {
  score_most: { randomness: 999, difficulty: 999 },
  settings: [
    { id: "pots", kind: "choice", default: "off", deps: [], scores: { some: { randomness: 4 }, all: { randomness: 9, difficulty: 1 } } },
    { id: "open", kind: "toggle", default: false, deps: [], scores: { true: { randomness: -2 } } },
    { id: "drops", kind: "toggle", default: true, deps: [], scores: { false: { difficulty: 3 } } },
    { id: "health", kind: "number", default: 100, min: 25, max: 500, deps: [], scores: [{ at: 25, difficulty: -10 }, { at: 100 }, { at: 500, difficulty: 9 }] },
    { id: "items", kind: "list", default: [], deps: [], scores: { each: { randomness: -1 } } },
    { id: "foes", kind: "multi", default: ["a", "b", "c"], choices: [{ id: "a" }, { id: "b" }, { id: "c" }], deps: [], scores: { unticked: { randomness: -1 } } },
    { id: "extra", kind: "toggle", default: false, deps: [{ on: "open", is: true }], scores: { true: { difficulty: 50 } } },
    { id: "logic_rules", kind: "choice", default: "glitchless", deps: [] },
    { id: "damage_taken", kind: "choice", default: "normal", deps: [], scores: { one_hit: { difficulty: 100 } } },
    { id: "plain", kind: "toggle", default: false, deps: [] },
  ],
};
const sum = (vals, plando) => {
  const t = totals(schema, vals, plando);
  return [t.randomness, t.difficulty];
};
const most = (id) => most_added(schema, schema.settings.find((s) => s.id === id)).map((x) => [x.kind.id, x.n]);

assert.deepEqual(sum({}), [0, 0]);
assert.deepEqual(sum({ pots: "all" }), [9, 1]);
assert.deepEqual(sum({ pots: "all", open: true, items: ["a", "b"] }), [5, 1]);
assert.deepEqual(sum({ open: true }), [0, 0]);
assert.deepEqual(sum({ drops: false, health: 500 }), [0, 12]);
assert.deepEqual(sum({ drops: false, health: 300 }), [0, 8]);
assert.deepEqual(sum({ drops: false, health: 85 }), [0, 1]);
assert.deepEqual(sum({ extra: true }), [0, 0]);
assert.deepEqual(sum({ extra: true, open: true }), [0, 50]);
assert.deepEqual(sum({ plain: true }), [0, 0]);
assert.deepEqual(sum({ pots: "all", foes: ["b"] }), [7, 1]);
assert.deepEqual(sum({ pots: "all", extra: true, open: true }, true), [0, 51]);
assert.deepEqual(sum({ pots: "all", logic_rules: "no_logic" }), [999, 1]);
assert.deepEqual(sum({ pots: "all", logic_rules: "no_logic" }, true), [0, 1]);
assert.deepEqual(sum({ pots: "all", damage_taken: "god" }), [9, 0]);
assert.deepEqual(sum({ pots: "all", damage_taken: "god" }, true), [0, 0]);
assert.deepEqual(sum({ pots: "all", logic_rules: "no_logic", damage_taken: "god" }), [999, 0]);
assert.deepEqual(sum({ pots: "all", logic_rules: "no_logic", damage_taken: "god" }, true), [0, 0]);

assert.deepEqual(most("pots"), [["randomness", 9], ["difficulty", 1]]);
assert.deepEqual(most("open"), []);
assert.deepEqual(most("drops"), [["difficulty", 3]]);
assert.deepEqual(most("health"), [["difficulty", 9]]);
assert.deepEqual(most("items"), []);
assert.deepEqual(most("foes"), []);
assert.deepEqual(most("plain"), []);

schema.score_most = { randomness: 18, difficulty: 4 };
assert.deepEqual(sum({}), [0, 0]);
assert.deepEqual(sum({ pots: "all" }), [500, 250]);
assert.deepEqual(sum({ pots: "all", open: true }), [389, 250]);
assert.deepEqual(sum({ drops: false }), [0, 749]);
assert.deepEqual(sum({ drops: false, health: 500 }), [0, 999]);
assert.deepEqual(sum({ pots: "all" }, true), [0, 250]);
assert.deepEqual(most("pots"), [["randomness", 500], ["difficulty", 250]]);
schema.score_most = { randomness: 0, difficulty: 0 };
assert.deepEqual(sum({ pots: "all" }), [0, 0]);

assert.deepEqual([0, 1, 30, 31, 159, 160, 200].map((n) => tier(SCORES[1], n)), ["Vanilla", "Mild", "Mild", "Spicy", "Nightmare", "Inferno", "Inferno"]);
console.log("scores ok");
