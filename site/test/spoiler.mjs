import { strict as assert } from "node:assert";
import { test } from "node:test";
import { full_text, text } from "../../web/assets/js/spoiler.js";

const ctx = { schema: { settings: [], presets: [] }, vals: {}, pages: [] };
const summary = "Loot pool changes\n  Added:\n    4 x Piece of Heart\n\nTotal Heart Pool\n  Exactly 20 hearts: Yes\n";
const res = {
  seed: "test",
  checksum: "check",
  settings: {},
  spoiler: { loot_pool: summary, locations: [["Location", "Piece of Heart"]], playthrough: [[["Location", "Piece of Heart"]]] },
};

test("full and compact spoilers contain the generated summary", () => {
  const full = full_text(res, ctx);
  assert.ok(full.indexOf("Settings\n") < full.indexOf("Loot pool changes"));
  assert.ok(full.indexOf("Total Heart Pool") < full.indexOf("Playthrough"));
  assert.ok(full.includes(summary.trimEnd()));
  assert.ok(text(res).includes(summary.trimEnd()));
});

test("feat: both spoiler texts hold the whole time estimate only when the seed has one", () => {
  const time_estimate = {
    settings: { pill: "⏰6-9h", mid_minutes: 450, key_items: 60, eligible_checks: 480, total_shuffled_checks: 512, hit_rate_pct: 12.5, drivers: [{ label: "Chests", minutes: 200, detail: "175 of 175" }, { label: "Hints", minutes: -30, detail: "On" }] },
    playthrough: { required_checks: 42, sphere_count: 11, playthrough_key_items: 40, adjusted_low_hours: 7, adjusted_high_hours: 10, by_box: [{ id: "chests", label: "Chests", count: 31 }] },
  };
  const timed = { ...res, spoiler: { ...res.spoiler, time_estimate } };
  const wanted = ["Time Estimate\n", "Range: ⏰6-9h", "Key items / eligible checks: 60 / 480 (12.5%)", "Total shuffled checks: 512", "Base game: +280 min", "Chests (175 of 175): +200 min", "Hints (On): -30 min", "Adjusted range: ⏰7-10h", "Required checks: 42", "Spheres: 11", "Key items in the playthrough: 40", "    Chests: 31"];
  for (const log of [full_text(timed, ctx), text(timed)]) for (const w of wanted) assert.ok(log.includes(w), w);
  for (const spoiler of [res.spoiler, { available: false, locations: [], playthrough: [] }, undefined]) {
    const plain = { ...res, spoiler };
    for (const log of [full_text(plain, ctx), text(plain)]) assert.doesNotMatch(log, /Time Estimate|⏰|Required checks/);
  }
});

test("older seeds do not claim a pool summary", () => {
  const old = { ...res, spoiler: { locations: res.spoiler.locations } };
  for (const log of [full_text(old, ctx), text(old)]) {
    assert.match(log, /Loot pool changes[\s\S]*Unavailable for this seed\./);
    assert.match(log, /Total Heart Pool[\s\S]*Unavailable for this seed\./);
    assert.ok(!log.includes("Exactly 20 hearts"));
  }
});
