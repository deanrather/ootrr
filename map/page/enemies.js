"use strict";
const EM_COLOUR = { vanilla: "#ff9db0", special: "#ffd800", hand: "#3cff9a", generated: "#3fd0ff" };
const EM_SPARE = ["#d17bff", "#ff7b72", "#ffffff"];
const EM_GUARD = "#ff9f1a";
const EM = { open: false, name: "", rows: [], seq: 0, off: new Set(), guards: true, why: "", hover: null, kinds: [], loads: {}, max: 0, kwhy: "", sel: new Set(), sort: "name", dir: 1 };
const EM_COLS = [
  ["name", "Kind"], ["type", "Type"], ["size", "Size r x h"], ["hp", "HP"], ["rank", "Rank"], ["count", "On map"],
];
const emLoads = k => EM.loads[k] || [k];
const emSortVal = (k, c, key) => {
  if (key === "name") return (k.name || k.kind).toLowerCase();
  if (key === "type") return k.type || "";
  if (key === "size") return k.radius == null ? null : k.radius * 1000 + (k.height || 0);
  if (key === "count") return c;
  return k[key] == null ? null : k[key];
};
function emSorted(list, counts) {
  const key = EM.sort, dir = EM.dir;
  return [...list].sort((a, b) => {
    const x = emSortVal(a, counts.get(a.kind) || 0, key), y = emSortVal(b, counts.get(b.kind) || 0, key);
    if (x === y) return a.kind < b.kind ? -1 : 1;
    if (x === null) return 1;
    if (y === null) return -1;
    return (x < y ? -1 : 1) * dir;
  });
}
const emFix = v => v == null ? "?" : String(+v.toFixed(2));

async function emLoadKinds() {
  try {
    const j = await get("/api/enemies/kinds");
    EM.kinds = j.kinds; EM.loads = j.loads; EM.max = j.max_kinds; EM.kwhy = "";
  } catch (e) {
    EM.kinds = []; EM.kwhy = `Enemy kinds can't be read: ${e.message}`;
  }
  emShow();
}

function emPick1(k, ev) {
  if (ev.ctrlKey || ev.metaKey) { if (EM.sel.has(k)) EM.sel.delete(k); else EM.sel.add(k); }
  else EM.sel = new Set([k]);
  emShow();
}

function emRow(k, counts) {
  const tr = el("tr", { className: EM.sel.has(k.kind) ? "sel" : "" });
  const n = counts.get(k.kind) || 0;
  const bar = k.rank == null ? el("span", { className: "soft", textContent: "-" })
    : el("span", { className: "bar", title: `rank ${k.rank} of 10` }, el("span", { style: `width:${Math.min(10, k.rank) * 10}%` }));
  tr.append(
    el("td", { title: k.kind }, el("div", { textContent: k.name || k.kind }), el("div", { className: "soft kid", textContent: k.kind })),
    el("td", {}, el("span", { className: "pill " + (k.type || ""), textContent: k.type || "?" })),
    el("td", { textContent: `${emFix(k.radius)} x ${emFix(k.height)}` }),
    el("td", { textContent: k.hp == null ? "?" : String(k.hp) }),
    el("td", {}, bar),
    el("td", { textContent: String(n) }),
  );
  tr.addEventListener("click", ev => emPick1(k.kind, ev));
  return tr;
}

function emTable(list, counts) {
  const t = el("table", { className: "em-pal" });
  const head = el("tr", {});
  for (const [key, label] of EM_COLS) {
    const th = el("th", { textContent: label + (EM.sort === key ? (EM.dir > 0 ? " ▲" : " ▼") : ""), title: "sort by " + label });
    th.dataset.sort = key;
    th.addEventListener("click", () => { if (EM.sort === key) EM.dir = -EM.dir; else { EM.sort = key; EM.dir = key === "hp" || key === "rank" || key === "count" ? -1 : 1; } emShow(); });
    head.append(th);
  }
  t.append(el("thead", {}, head));
  const body = el("tbody", {});
  for (const k of emSorted(list, counts)) body.append(emRow(k, counts));
  t.append(body);
  return t;
}

function emPalette() {
  const box = $("em-pal");
  box.replaceChildren();
  if (EM.kwhy) { box.append(el("div", { className: "warn", textContent: EM.kwhy })); return; }
  if (!EM.kinds.length) { box.append(el("div", { className: "soft", textContent: "loading kinds..." })); return; }
  const counts = new Map(), seen = new Set();
  const here = S.map && S.map.name === EM.name && !EM.why;
  if (here) for (const r of EM.rows) { counts.set(r.kind, (counts.get(r.kind) || 0) + 1); for (const c of emLoads(r.kind)) seen.add(c); }
  const on = EM.kinds.filter(k => counts.has(k.kind));
  if (here) {
    const over = seen.size > EM.max;
    box.append(el("h3", { textContent: "On this map" }));
    box.append(el("div", { id: "em-limit", className: over ? "warn" : "", title: "Distinct kinds on this map and age, the enemies they make counted too (the randomizer's kind limit)", textContent: `${seen.size} / ${EM.max} kinds` }));
    const hidden = [...seen].filter(c => !on.some(k => k.kind === c)).length;
    if (hidden) box.append(el("div", { className: "soft", textContent: `${hidden} of them are not placeable kinds (vanilla kinds and the enemies others make)` }));
    if (on.length) box.append(emTable(on, counts));
  }
  box.append(el("h3", { textContent: "All placeable", style: "margin-top:10px" }));
  box.append(emTable(EM.kinds, counts));
}

const emOrigin = r => r.origin || "unknown";
const emGuard = r => !!r.gate;
function emOrigins() {
  const seen = new Set([...Object.keys(EM_COLOUR), ...EM.rows.map(emOrigin)]);
  return [...seen];
}
function emColour(o) {
  if (EM_COLOUR[o]) return EM_COLOUR[o];
  const extra = emOrigins().filter(x => !EM_COLOUR[x]).indexOf(o);
  return EM_SPARE[Math.max(0, extra) % EM_SPARE.length];
}
const emShown = r => !EM.off.has(emOrigin(r)) && (EM.guards || !emGuard(r)) && (!S.cutOn || r.pos[1] <= S.cut + 2);

async function emLoad() {
  const name = S.map ? S.map.name : "";
  if (!EM.open || !name || name === EM.name) return;
  const seq = ++EM.seq;
  EM.name = name; EM.rows = []; EM.why = "loading..."; emShow();
  const base = name.replace(/_(Adult|Child).*$/, ""), me = S.maps.find(m => m.name === name), age = me ? me.age : "";
  try {
    const j = await get("/api/enemies/placements?map=" + encodeURIComponent(base));
    if (seq !== EM.seq) return;
    EM.rows = j.rows.filter(r => !age || r.age === "both" || r.age === age); EM.why = "";
  } catch (e) {
    if (seq !== EM.seq) return;
    EM.rows = []; EM.why = `Enemy placements can't be read: ${e.message}`;
  }
  emShow(); touch();
}

function emCheck(box, colour, text, count, on, flip, guard) {
  const cb = el("input", { type: "checkbox", checked: on });
  cb.addEventListener("change", () => { flip(cb.checked); emShow(); touch(); });
  const d = el("span", { className: "dot" + (guard ? " guard" : "") });
  if (!guard) d.style.background = colour;
  box.append(el("label", {}, cb, d, el("span", { textContent: text }), el("span", { className: "n", textContent: String(count) })));
}

function emShow() {
  $("em-btn").className = EM.open ? "on" : "";
  $("em-panel").className = EM.open ? "open" : "";
  emPalette();
  const org = $("em-origins"), marks = $("em-marks");
  org.replaceChildren(); marks.replaceChildren();
  if (EM.why) { org.append(el("div", { className: EM.why.startsWith("loading") ? "soft" : "warn", textContent: EM.why })); return; }
  if (!S.map) { org.append(el("div", { className: "soft", textContent: "pick a map" })); return; }
  const count = o => EM.rows.filter(r => emOrigin(r) === o).length;
  for (const o of emOrigins()) emCheck(org, emColour(o), o, count(o), !EM.off.has(o), on => { if (on) EM.off.delete(o); else EM.off.add(o); });
  emCheck(marks, EM_GUARD, "guards (ringed)", EM.rows.filter(emGuard).length, EM.guards, on => { EM.guards = on; }, true);
  org.append(el("div", { className: "soft", textContent: `${EM.rows.length} placements, ${EM.rows.filter(emShown).length} drawn` }));
}

function drawEnemyDots(F, g) {
  if (!EM.open || !S.map) return;
  if (S.map.name !== EM.name) { emLoad(); return; }
  const k = devicePixelRatio;
  for (const r of EM.rows) {
    if (!emShown(r)) continue;
    const p = project(F, r.pos);
    if (!p || p[0] < -20 || p[0] > F.w + 20 || p[1] < -20 || p[1] > F.h + 20) continue;
    g.fillStyle = emColour(emOrigin(r)); g.strokeStyle = "#000"; g.lineWidth = 1 * k;
    g.beginPath(); g.arc(p[0], p[1], 4.5 * k, 0, 7); g.fill(); g.stroke();
    if (emGuard(r)) { g.strokeStyle = EM_GUARD; g.lineWidth = 2 * k; g.beginPath(); g.arc(p[0], p[1], 8 * k, 0, 7); g.stroke(); }
  }
  if (EM.hover) {
    const p = project(F, EM.hover.pos);
    if (p) { g.strokeStyle = "#fff"; g.lineWidth = 2 * k; g.beginPath(); g.arc(p[0], p[1], 11 * k, 0, 7); g.stroke(); }
  }
}

function emPick(x, y) {
  if (!EM.open || !S.map || S.map.name !== EM.name) return null;
  const F = frame();
  let best = null, bd = (10 * devicePixelRatio) ** 2;
  for (const r of EM.rows) {
    if (!emShown(r)) continue;
    const p = project(F, r.pos); if (!p) continue;
    const d = (p[0] - x) ** 2 + (p[1] - y) ** 2;
    if (d < bd) { bd = d; best = r; }
  }
  return best;
}

function emInfo() {
  const r = EM.hover;
  $("em-info").textContent = r ? `${r.kind} (${emOrigin(r)}${r.gate ? ", guard of " + r.gate : ""}) age ${r.age}, room ${r.room}, at ${r.pos.map(v => v.toFixed(1)).join(", ")}` : "";
}

$("em-btn").addEventListener("click", () => { EM.open = !EM.open; EM.hover = null; emInfo(); emShow(); emLoad(); if (EM.open) emLoadKinds(); touch(); });
$("gl").addEventListener("pointermove", e => {
  if (!EM.open) return;
  const b = $("gl").getBoundingClientRect(), r = emPick((e.clientX - b.left) * $("gl").width / b.width, (e.clientY - b.top) * $("gl").height / b.height);
  if (r !== EM.hover) { EM.hover = r; emInfo(); touch(); }
});
