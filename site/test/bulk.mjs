import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { bulk_set, effective, needs_met, sanitize } from "../../web/assets/js/rules.js";

const tog = (id, deps = [], def = false) => ({ id, kind: "toggle", default: def, deps });
const schema = {
  settings: [
    tog("a"),
    tog("b", [{ on: "a", is: true }]),
    tog("c"),
    tog("x", [{ on: "c", is: false }]),
    { id: "m", kind: "multi", default: [], deps: [], choices: [{ id: "p" }, { id: "q" }] },
    { id: "n", kind: "number", default: 1, min: 0, max: 5, deps: [] },
  ],
};
const ids = ["a", "b", "c", "x", "m", "n"];

let r = bulk_set(schema, {}, ids, true);
let eff = effective(schema, r.vals);
assert.equal(eff.a, true);
assert.equal(eff.b, true);
assert.equal(eff.c, true);
assert.equal(eff.x, false);
assert.deepEqual(eff.m, ["p", "q"]);
assert.equal(eff.n, 1);
assert.deepEqual(r.skipped, ["x"]);

r = bulk_set(schema, r.vals, ids, false);
eff = effective(schema, r.vals);
assert.equal(eff.a, false);
assert.equal(eff.b, false);
assert.equal(eff.c, false);
assert.deepEqual(eff.m, []);
assert.deepEqual(r.skipped, []);

const old_schema = { settings: [{ id: "h", kind: "multi", default: [], deps: [], choices: [{ id: "altar", hidden: true }, { id: "sheik" }] }] };
assert.deepEqual(bulk_set(old_schema, {}, ["h"], true).vals.h, ["sheik"]);
assert.deepEqual(bulk_set(old_schema, { h: ["altar"] }, ["h"], true).vals.h, ["altar", "sheik"]);
assert.deepEqual(bulk_set(old_schema, { h: ["altar"] }, ["h"], false).vals.h, []);

r = bulk_set(schema, {}, ["a", "zzz"], true);
assert.deepEqual(effective(schema, r.vals).a, true);
const lock = "starting_age!=adult|door_of_time_condition!=stones";
for (const age of ["child", "adult", "random"]) {
  for (const door of ["vanilla", "stones", "song", "open"]) {
    assert.equal(needs_met(lock, { starting_age: age, door_of_time_condition: door }), !(age === "adult" && door === "stones"), `${age} ${door}`);
  }
}
assert.equal(needs_met("door_of_time_condition!=vanilla", { door_of_time_condition: "vanilla" }), false);
assert.equal(needs_met("door_of_time_condition!=vanilla", { door_of_time_condition: "stones" }), true);
assert.equal(needs_met("starting_age=adult", { starting_age: "adult" }), true);
assert.equal(needs_met("starting_age=adult", { starting_age: "child" }), false);
assert.equal(needs_met("!skip_child_zelda", { skip_child_zelda: true }), false);
assert.equal(needs_met("!skip_child_zelda", { skip_child_zelda: false }), true);
assert.equal(needs_met("!skip_child_zelda", {}), true);
assert.equal(needs_met("plant_beans", { plant_beans: true }), true);
assert.equal(needs_met("plant_beans", { plant_beans: false }), false);
assert.equal(needs_met("plant_beans", {}), false);

const mig_schema = {
  settings: [
    { id: "open_door_of_time", kind: "toggle", default: false, legacy: true, deps: [] },
    { id: "door_of_time_condition", kind: "choice", default: "vanilla", deps: [], choices: [{ id: "vanilla" }, { id: "stones" }, { id: "song" }, { id: "open" }] },
    { id: "adult_trade_shuffle", kind: "toggle", default: false, deps: [] },
    { id: "shuffle_treasure_reward", kind: "choice", default: "off", deps: [], choices: [{ id: "off" }, { id: "reward" }, { id: "keys" }] },
    { id: "shuffle_skulltulas", kind: "choice", default: "off", deps: [], choices: [{ id: "off" }, { id: "all" }, { id: "dungeons" }] },
    {
      id: "enemy_randomizer",
      kind: "choice",
      default: "off",
      deps: [],
      choices: [{ id: "off" }, { id: "ground", hidden: true }, { id: "very_easy" }, { id: "easy" }, { id: "shuffle" }, { id: "hard" }, { id: "very_hard" }, { id: "random" }],
    },
  ],
};

assert.equal(sanitize(mig_schema, { enemy_randomizer: true }).enemy_randomizer, "ground");
assert.equal(sanitize(mig_schema, { enemy_randomizer: false }).enemy_randomizer, "off");
assert.equal(sanitize(mig_schema, { enemy_randomizer: "easier" }).enemy_randomizer, "easy");
assert.equal(sanitize(mig_schema, { enemy_randomizer: "harder" }).enemy_randomizer, "hard");
assert.equal(sanitize(mig_schema, { enemy_randomizer: "nightmare" }).enemy_randomizer, "very_hard");
assert.equal(sanitize(mig_schema, { enemy_randomizer: "every", enemy_mix: "harder" }).enemy_randomizer, "hard");
assert.equal(sanitize(mig_schema, { enemy_randomizer: "every", enemy_mix: "even" }).enemy_randomizer, "random");
assert.equal(sanitize(mig_schema, { enemy_randomizer: "every" }).enemy_randomizer, "random");
assert.equal(sanitize(mig_schema, { shuffle_skulltulas: "pinned" }).shuffle_skulltulas, "all");
assert.equal(sanitize(mig_schema, { shuffle_skulltulas: "matched" }).shuffle_skulltulas, "all");
assert.equal(sanitize(mig_schema, { shuffle_treasure_reward: true }).shuffle_treasure_reward, "reward");
assert.equal(sanitize(mig_schema, { shuffle_treasure_reward: false }).shuffle_treasure_reward, "off");
assert.equal(sanitize(mig_schema, { open_door_of_time: true }).door_of_time_condition, "open");
assert.equal(sanitize(mig_schema, { open_door_of_time: true, door_of_time_condition: "stones" }).door_of_time_condition, "stones");
assert.equal(sanitize(mig_schema, { shuffle_trade_checks: true }).adult_trade_shuffle, true);
assert.equal(sanitize(mig_schema, { shuffle_trade_checks: false }).adult_trade_shuffle, false);

const dir = mkdtempSync(join(tmpdir(), "ootrr-site-make-"));
try {
  const here = dirname(fileURLToPath(import.meta.url));
  const wasm = join(dir, "dummy.wasm");
  const out = join(dir, "dist");
  writeFileSync(wasm, new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0]));
  const res = spawnSync(process.execPath, [join(here, "..", "make.mjs"), "--wasm", wasm, "--out", out], { encoding: "utf8" });
  assert.equal(res.status, 0, res.stderr || res.stdout);
  const mem = new Map();
  globalThis.window = { addEventListener: () => {} };
  globalThis.localStorage = { getItem: (k) => (mem.has(k) ? mem.get(k) : null), setItem: (k, v) => mem.set(k, String(v)) };
  globalThis.sessionStorage = { getItem: () => null, setItem: () => {} };
  const store = await import(pathToFileURL(join(out, "js", "store.js")).href);
  const cfg = await import(pathToFileURL(join(out, "js", "config.js")).href);
  const srch = await import(pathToFileURL(join(out, "js", "search.js")).href);
  mem.set("ootrr.v1", JSON.stringify({ install_folder: true, paths: { game: "/game", dev: "/zip/mods" } }));
  store.restore(mig_schema);
  assert.equal(store.state.install_folder, false);
  assert.equal(store.state.paths.dev, "");
  store.state.install_folder = true;
  store.state.info = { dev: true };
  assert.equal(cfg.install_on(), false);
  assert.equal(cfg.gen_missing(), "");
  const ids = cfg.FIELDS.map((f) => f.id);
  for (const gone of ["install", "dev", "delete_others", "n64_rom"]) assert.equal(ids.includes(gone), false, gone);
  const idx = srch.build_index({ settings: [] }, [], cfg.FIELDS);
  for (const term of ["music", "rom", "install", "delete"]) {
    const hits = srch.search(idx, term).map((h) => h.id);
    for (const gone of ["install", "dev", "delete_others", "n64_rom"]) assert.equal(hits.includes(gone), false, `${term}: ${gone}`);
  }
  const ap_src = readFileSync(join(out, "js", "ap.js"), "utf8");
  assert.equal(ap_src.includes("flair: state.cosmetic.flair === true"), true);
  assert.equal(ap_src.includes("no_bottles_in_combat"), true);
} finally {
  rmSync(dir, { recursive: true, force: true });
}
console.log("bulk ok");
