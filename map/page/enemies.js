"use strict";
const EM_COLOUR = { vanilla: "#ff9db0", special: "#ffd800", hand: "#3cff9a", generated: "#3fd0ff" };
const EM_SPARE = ["#d17bff", "#ff7b72", "#ffffff"];
const EM_GUARD = "#ff9f1a";
const EM = { open: false, name: "", rows: [], seq: 0, off: new Set(), guards: true, why: "", hover: null };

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

$("em-btn").addEventListener("click", () => { EM.open = !EM.open; EM.hover = null; emInfo(); emShow(); emLoad(); touch(); });
$("gl").addEventListener("pointermove", e => {
  if (!EM.open) return;
  const b = $("gl").getBoundingClientRect(), r = emPick((e.clientX - b.left) * $("gl").width / b.width, (e.clientY - b.top) * $("gl").height / b.height);
  if (r !== EM.hover) { EM.hover = r; emInfo(); touch(); }
});
