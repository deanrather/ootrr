import { h, debounce } from "./dom.js";
import { effective } from "./rules.js";
import { post } from "./api.js";
import { state } from "./store.js";
import { redraw as redraw_tip } from "./tooltip.js";

const TOP_DRIVERS = 5;
let reply = null;
let asked = "";

export function format_delta(minutes) {
  const n = Math.abs(minutes);
  const sign = minutes < 0 ? "-" : "+";
  return n < 60 ? `${sign}${n}m` : `${sign}${Number((n / 60).toFixed(1))}h`;
}

function ratio(e) {
  return `${e.key_items} / ${e.eligible_checks} (${e.hit_rate_pct.toFixed(1)}%)`;
}

export function tip_rows(e) {
  return {
    ratio: `Key items / eligible checks: ${ratio(e)}`,
    total: `Total shuffled checks: ${e.total_shuffled_checks}`,
    drivers: e.drivers.slice(0, TOP_DRIVERS).map((d) => ({ name: `${format_delta(d.minutes)} ${d.label}`, detail: d.detail })),
  };
}

export function estimate_tip() {
  if (!reply) return [h("div", { class: "tiptext" }, "No time estimate yet.")];
  const t = tip_rows(reply.data);
  return [
    h("div", { class: "tiptext" }, `${t.ratio}\n${t.total}`),
    t.drivers.length ? h("dl", null, t.drivers.map((d) => [h("dt", null, d.name), h("dd", null, d.detail)])) : null,
  ];
}

function paint(btn) {
  const e = reply && reply.data;
  btn.textContent = e ? e.pill : "⏰?";
  btn.setAttribute("aria-label", e ? `Time estimate ${e.low_hours}-${e.high_hours}h` : "No time estimate yet");
  redraw_tip(btn);
}

const ask = debounce(async (btn, key, body) => {
  if (key !== asked) return;
  try {
    const data = await post("/api/settings/estimate", body);
    if (key !== asked) return;
    reply = { key, data };
  } catch {
    if (key !== asked) return;
    asked = "";
    reply = null;
  }
  paint(btn);
}, 250);

export function draw_estimate(btn) {
  const body = { settings: effective(state.schema, state.vals), plando: state.plando };
  const key = JSON.stringify(body);
  if (key === asked) return;
  asked = key;
  if (!reply || reply.key !== key) ask(btn, key, body);
}

const signed = (n) => `${n < 0 ? "-" : "+"}${Math.abs(n)} min`;

export function breakdown(both) {
  const e = both.settings;
  const p = both.playthrough;
  const base = e.drivers.reduce((n, d) => n - d.minutes, e.mid_minutes);
  return [
    {
      title: "From the settings",
      head: ["Estimate", "Value"],
      rows: [
        ["Range", e.pill],
        ["Key items / eligible checks", ratio(e)],
        ["Total shuffled checks", String(e.total_shuffled_checks)],
      ],
    },
    {
      title: "Time by setting and location type",
      head: ["Part", "Time"],
      rows: [["Base game", signed(base)], ...e.drivers.map((d) => [`${d.label} (${d.detail})`, signed(d.minutes)])],
    },
    {
      title: "This seed's playthrough",
      head: ["Playthrough", "Value"],
      rows: [
        ["Adjusted range", `⏰${p.adjusted_low_hours}-${p.adjusted_high_hours}h`],
        ["Required checks", String(p.required_checks)],
        ["Spheres", String(p.sphere_count)],
        ["Key items in the playthrough", String(p.playthrough_key_items)],
      ],
    },
    {
      title: "Required checks by location type",
      head: ["Location Type", "Required checks"],
      rows: p.by_box.map((b) => [b.label, String(b.count)]),
    },
  ].filter((s) => s.rows.length);
}

export function estimate_lines(both) {
  return breakdown(both).flatMap((s) => [`  ${s.title}`, ...s.rows.map(([a, b]) => `    ${a}: ${b}`)]);
}
