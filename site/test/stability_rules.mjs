import assert from "node:assert/strict";
import {
  active_experimental_ids,
  badge_info,
  hides_unstable,
  is_choice_stable,
  is_choice_visible,
  is_row_visible,
  is_setting_stable,
  same_value,
  visible_ids,
} from "../../web/assets/js/rules.js";

const st = (stable, badge) => ({ created: "1.0", updated: "1.0", certified: stable ? "1.0" : null, note: "", stable, freshness: "plain", badge });

const want = {
  none: ["", null, false],
  new: ["New", "star", false],
  updated: ["Updated", "up", false],
  new_experimental: ["New · Experimental", "warn", true],
  updated_experimental: ["Updated · Experimental", "warn", true],
  experimental: ["Experimental", "warn", true],
};
for (const [badge, [label, icon, exp]] of Object.entries(want)) {
  const b = badge_info(st(!exp, badge));
  assert.equal(b.state, badge, badge);
  assert.equal(b.label, label, badge);
  assert.equal(b.icon, icon, badge);
  assert.equal(b.experimental, exp, badge);
  assert.equal(b.show, badge !== "none", badge);
  assert.ok(b.kind, badge);
  assert.deepEqual(badge_info(badge), b, badge);
}
assert.equal(badge_info(st(false, "new_experimental")).tag, "New");
assert.equal(badge_info(st(false, "updated_experimental")).tag, "Updated");
assert.equal(badge_info(undefined).show, false);
assert.equal(badge_info(null).state, "none");
assert.equal(badge_info({}).state, "none");
assert.equal(badge_info("junk").show, false);

assert.equal(hides_unstable({ channel: "stable" }), true);
assert.equal(hides_unstable({ channel: "nightly" }), false);
assert.equal(hides_unstable({}), false);
assert.equal(hides_unstable(undefined), false);
assert.equal(hides_unstable(null), false);

const ok = { id: "ok", kind: "toggle", default: false, deps: [], stability: st(true, "none") };
const bare = { id: "bare", kind: "toggle", default: false, deps: [] };
const wip = { id: "wip", kind: "toggle", default: false, deps: [], stability: st(false, "experimental") };
const wipm = {
  id: "wipm",
  kind: "multi",
  default: ["p", "q"],
  deps: [],
  stability: st(false, "new_experimental"),
  choices: [{ id: "p" }, { id: "q" }, { id: "r" }],
};
const mix = {
  id: "mix",
  kind: "choice",
  default: "off",
  deps: [],
  stability: st(true, "none"),
  choices: [{ id: "off", stability: st(true, "none") }, { id: "on" }, { id: "wild", stability: st(false, "experimental") }],
};
const mixm = {
  id: "mixm",
  kind: "multi",
  default: [],
  deps: [],
  stability: st(true, "none"),
  choices: [{ id: "a" }, { id: "b", stability: st(false, "new_experimental") }],
};

assert.equal(is_setting_stable(ok), true);
assert.equal(is_setting_stable(bare), true);
assert.equal(is_setting_stable(undefined), true);
assert.equal(is_setting_stable(wip), false);
assert.equal(is_choice_stable(mix.choices[0]), true);
assert.equal(is_choice_stable(mix.choices[1]), true);
assert.equal(is_choice_stable(undefined), true);
assert.equal(is_choice_stable(mix.choices[2]), false);

assert.equal(same_value(["p", "q"], ["q", "p"]), true);
assert.equal(same_value(["p"], ["p", "q"]), false);
assert.equal(same_value("a", "a"), true);
assert.equal(same_value(false, true), false);

for (const hide of [false, true]) {
  for (const show of [false, true]) {
    for (const [s, v] of [[ok, false], [ok, true], [bare, true], [wip, false], [wip, true]]) {
      const expect = !hide || s !== wip || show || v !== false;
      assert.equal(is_row_visible(s, v, s.default, show, hide), expect, `${s.id} ${v} show=${show} hide=${hide}`);
    }
    assert.equal(is_row_visible(wipm, ["q", "p"], wipm.default, show, hide), !hide || show, `wipm reorder show=${show} hide=${hide}`);
    assert.equal(is_row_visible(wipm, ["p"], wipm.default, show, hide), true, `wipm changed show=${show} hide=${hide}`);
    assert.equal(is_row_visible(wipm, [], wipm.default, show, hide), true, `wipm empty show=${show} hide=${hide}`);
  }
}
assert.equal(is_row_visible(wip, false, false, undefined, true), false);
assert.equal(is_row_visible(wip, false, false, 1, true), true);

const wild = mix.choices[2];
assert.equal(is_choice_visible(wild, "off", false, false), true);
assert.equal(is_choice_visible(wild, "off", false, true), false);
assert.equal(is_choice_visible(wild, "off", true, true), true);
assert.equal(is_choice_visible(wild, "wild", false, true), true);
assert.equal(is_choice_visible(mix.choices[1], "off", false, true), true);
assert.equal(is_choice_visible(mix.choices[0], "on", false, true), true);
const bm = mixm.choices[1];
assert.equal(is_choice_visible(bm, [], false, true), false);
assert.equal(is_choice_visible(bm, ["a"], false, true), false);
assert.equal(is_choice_visible(bm, ["a", "b"], false, true), true);
assert.equal(is_choice_visible(bm, ["a"], true, true), true);
assert.equal(is_choice_visible(bm, undefined, false, true), false);
assert.equal(is_choice_visible(undefined, "off", false, true), true);

const all = [ok, bare, wip, wipm, mix, mixm];
const by_obj = Object.fromEntries(all.map((s) => [s.id, s]));
const by_map = new Map(all.map((s) => [s.id, s]));
const ids = ["ok", "bare", "wip", "wipm", "mix", "mixm"];
for (const by of [by_obj, by_map]) {
  assert.deepEqual(visible_ids(by, ids, {}, false, false), ids);
  assert.deepEqual(visible_ids(by, ids, {}, true, true), ids);
  assert.deepEqual(visible_ids(by, ids, {}, false, true), ["ok", "bare", "mix", "mixm"]);
  assert.deepEqual(visible_ids(by, ids, { wip: true }, false, true), ["ok", "bare", "wip", "mix", "mixm"]);
  assert.deepEqual(visible_ids(by, ids, { wipm: ["q", "p"] }, false, true), ["ok", "bare", "mix", "mixm"]);
  assert.deepEqual(visible_ids(by, ids, { wipm: ["r"] }, false, true), ["ok", "bare", "wipm", "mix", "mixm"]);
  assert.deepEqual(visible_ids(by, ["wip", "wipm"], {}, false, true), []);
  assert.deepEqual(visible_ids(by, ["wip", "wipm"], {}, false, false), ["wip", "wipm"]);
  assert.deepEqual(visible_ids(by, [], {}, false, true), []);
  assert.deepEqual(visible_ids(by, ["wip", "wipm"], undefined, false, true), []);
}

for (const by of [by_obj, by_map]) {
  assert.deepEqual(active_experimental_ids(by, {}), []);
  assert.deepEqual(active_experimental_ids(by, undefined), []);
  assert.deepEqual(active_experimental_ids(by, { ok: false, wip: false, wipm: ["q", "p"], mix: "off", mixm: [] }), []);
  assert.deepEqual(active_experimental_ids(by, { ok: true, mix: "on", mixm: ["a"] }), []);
  assert.deepEqual(active_experimental_ids(by, { wip: true }), ["wip"]);
  assert.deepEqual(active_experimental_ids(by, { wipm: ["p"] }), ["wipm"]);
  assert.deepEqual(active_experimental_ids(by, { mix: "wild" }), ["mix"]);
  assert.deepEqual(active_experimental_ids(by, { mixm: ["a", "b"] }), ["mixm"]);
  assert.deepEqual(active_experimental_ids(by, { wipm: [], wip: true, mixm: ["b"], mix: "wild", ok: true }), ["mix", "mixm", "wip", "wipm"]);
}
console.log("stability_rules ok");
