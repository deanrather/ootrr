import { strict as assert } from "node:assert";
import { mock, test } from "node:test";
import { breakdown, draw_estimate, estimate_lines, format_delta, tip_rows } from "../../web/assets/js/estimate.js";
import { state } from "../../web/assets/js/store.js";
import { views_of } from "../../web/assets/js/viewer.js";

const driver = (label, minutes) => ({ label, minutes, detail: `${label} detail` });
const settings = {
  pill: "⏰6-9h",
  low_hours: 6,
  high_hours: 9,
  mid_minutes: 450,
  key_items: 60,
  eligible_checks: 480,
  total_shuffled_checks: 512,
  hit_rate_pct: 12.5,
  drivers: [driver("Chests", 200), driver("Pots", 90), driver("Hints", -75), driver("Souls", 45), driver("Skips", -30), driver("Cows", 5)],
};
const playthrough = {
  required_checks: 42,
  sphere_count: 11,
  playthrough_key_items: 40,
  adjusted_low_hours: 7,
  adjusted_high_hours: 10,
  adjusted_minutes: 500,
  by_box: [{ id: "chests", label: "Chests", count: 30 }, { id: "pots", label: "Pots", count: 12 }],
};
const both = { settings, playthrough };

test("feat: time drivers read as signed hours or minutes", () => {
  assert.deepEqual([90, 45, -30, 60, -120, 59, 100].map(format_delta), ["+1.5h", "+45m", "-30m", "+1h", "-2h", "+59m", "+1.7h"]);
});

test("feat: the tooltip shows the ratio, the total and the five biggest drivers", () => {
  const t = tip_rows(settings);
  assert.equal(t.ratio, "Key items / eligible checks: 60 / 480 (12.5%)");
  assert.equal(t.total, "Total shuffled checks: 512");
  assert.deepEqual(t.drivers.map((d) => d.name), ["+3.3h Chests", "+1.5h Pots", "-1.3h Hints", "+45m Souls", "-30m Skips"]);
  assert.equal(t.drivers[0].detail, "Chests detail");
  assert.deepEqual(tip_rows({ ...settings, drivers: [] }).drivers, []);
});

test("feat: the breakdown adds up to the middle of the range", () => {
  const times = breakdown(both).find((s) => s.rows[0][0] === "Base game").rows.map((r) => parseInt(r[1], 10));
  assert.equal(times.length, settings.drivers.length + 1);
  assert.equal(times.reduce((a, b) => a + b), settings.mid_minutes);
});

test("feat: no text names a skill level", () => {
  const shown = `${JSON.stringify(tip_rows(settings))}\n${estimate_lines(both).join("\n")}`;
  assert.doesNotMatch(shown, /average|experienced|expert|beginner|casual|veteran|skill|player|~/i);
});

test("feat: the Time Estimate tab shows only with an available spoiler that has one", () => {
  const names = (spoiler) => views_of({ spoiler }).map((v) => v[0]);
  assert.ok(names({ available: true, time_estimate: both }).includes("Time Estimate"));
  for (const sp of [undefined, { available: true }, { available: false }, { available: false, time_estimate: both }]) assert.ok(!names(sp).includes("Time Estimate"));
});

test("feat: the pill follows the settings alone and ignores late answers", async () => {
  mock.timers.enable({ apis: ["setTimeout"] });
  const calls = [];
  globalThis.fetch = (path, opts) => new Promise((done) => calls.push({ path, body: JSON.parse(opts.body), reply: (e, ok = true) => done({ ok, status: ok ? 200 : 422, json: async () => e }) }));
  const settle = () => new Promise((r) => setImmediate(r));
  const btn = { textContent: "", hidden: false, setAttribute() {} };
  const pick = (v) => {
    state.vals = { pots: v };
    draw_estimate(btn);
  };
  state.schema = { settings: [{ id: "pots", kind: "choice", default: "off", deps: [], choices: [{ id: "off" }, { id: "some" }, { id: "all" }] }] };
  state.cosmetic.flair = false;

  pick("off");
  pick("some");
  mock.timers.tick(249);
  assert.equal(calls.length, 0);
  mock.timers.tick(1);
  assert.equal(calls.length, 1);
  assert.equal(calls[0].path, "/api/settings/estimate");
  assert.deepEqual(calls[0].body, { settings: { pots: "some" }, plando: [] });

  pick("all");
  mock.timers.tick(250);
  calls[1].reply({ ...settings, pill: "⏰8-12h" });
  await settle();
  calls[0].reply(settings);
  await settle();
  assert.equal(btn.textContent, "⏰8-12h");
  assert.equal(btn.hidden, false);

  state.result = { seed: "s", spoiler: { available: true, time_estimate: both } };
  draw_estimate(btn);
  pick("some");
  pick("all");
  mock.timers.tick(250);
  assert.equal(calls.length, 2);
  assert.equal(btn.textContent, "⏰8-12h");

  pick("off");
  mock.timers.tick(250);
  calls[2].reply({ error: "no" }, false);
  await settle();
  assert.equal(btn.textContent, "⏰?");
  draw_estimate(btn);
  mock.timers.tick(250);
  calls[3].reply(settings);
  await settle();
  assert.equal(btn.textContent, "⏰6-9h");
  mock.timers.reset();
});
