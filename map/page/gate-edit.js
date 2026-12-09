"use strict";
const GED = { ver: "", revs: {}, recs: {}, off: "", drag: null, add: null, down: null, mouse: null, raf: 0, msg: "", busy: false, chk: {}, asking: false };
const GED_BAD = "#ff4d4d";
const gedR = v => Math.round(v * 100) / 100;
const gedR4 = v => Math.round(v * 10000) / 10000;
const gedCopy = w => JSON.parse(JSON.stringify(w));
const gedAt = e => { const C = $("gl"), b = C.getBoundingClientRect(); return [(e.clientX - b.left) * C.width / b.width, (e.clientY - b.top) * C.height / b.height]; };
function gedSel() {
  if (!EM.open || !EM.gshow || !S.map || S.map.name !== EM.name) return null;
  return EM.gates.find(g => g.id === EM.gsel) || null;
}
function gedPlaneY(gt) {
  const ys = (gt.walls || []).flatMap(w => [w[0][1], w[1][1]]);
  return ys.length ? ys.reduce((a, b) => a + b, 0) / ys.length : 0;
}
function gedPlane(x, y, py) {
  const F = frame(), dx = (x / F.w * 2 - 1) / F.ax, dy = (1 - y / F.h * 2) / F.k, D = add(add(F.f, F.r, dx), F.u, dy);
  if (Math.abs(D[1]) < 1e-9) return null;
  const t = (py - F.e[1]) / D[1];
  return t > 0 ? add(F.e, D, t) : null;
}
function gedGround(x, y, py) {
  return pickGround(x, y) || gedPlane(x, y, py);
}
const gedPoint = g => [gedR(g[0]), gedR(g[1]), gedR(g[2])];

const gedAxes = z => { const y = z.yaw || 0; return [[Math.cos(y), -Math.sin(y)], [Math.sin(y), Math.cos(y)]]; };
const GED_SIGNS = [[-1, -1], [1, -1], [1, 1], [-1, 1]];
function gedTurnAt(z) {
  const [, v] = gedAxes(z), r = z.half[1] + 3;
  return [z.center[0] + v[0] * r, z.center[1], z.center[2] + v[1] * r];
}
function gedInside(q, x, y) {
  let in_ = false;
  for (let i = 0, j = q.length - 1; i < q.length; j = i++) {
    if ((q[i][1] > y) !== (q[j][1] > y) && x < (q[j][0] - q[i][0]) * (y - q[i][1]) / (q[j][1] - q[i][1]) + q[i][0]) in_ = !in_;
  }
  return in_;
}

async function gedLoad(base) {
  try {
    const j = await get("/api/gates?map=" + encodeURIComponent(base));
    GED.ver = j.version; GED.revs = j.revs; GED.recs = j.gates; GED.off = "";
  } catch (e) {
    GED.ver = ""; GED.revs = {}; GED.recs = {}; GED.off = `Wall edits are off: ${e.message}`;
  }
  GED.drag = null; GED.add = null; GED.msg = ""; GED.chk = {};
}
async function gedReload() {
  const gj = await get("/api/enemies/gates?map=" + encodeURIComponent(EM.name));
  EM.gates = gj.rows;
  await gedLoad(EM.name.replace(/_(Adult|Child).*$/, ""));
}

async function gedCommit(id, patch, what) {
  const rec = GED.recs[id];
  if (!rec || !GED.ver) throw new Error(GED.off || "this gate's file entry was not read: reload the map");
  if (patch.walls && !patch.walls.length) throw new Error("a gate keeps at least one wall");
  const before = gedCopy(rec.barrier);
  const j = await post("/api/gates/edit", { op: "update", id, version: GED.ver, rev: GED.revs[id], record: { barrier: { ...rec.barrier, ...patch } } });
  GED.ver = j.version; GED.revs[id] = j.rev; GED.recs[id] = j.record;
  if (what && j.changed) undoPush(what, [{ kind: "gate", map: undoBase(EM.name), id, before: { barrier: before }, after: { barrier: j.record.barrier }, rev: j.rev }]);
  return j.record.barrier;
}
async function gedRun(id, patch, what) {
  GED.busy = true;
  try {
    const saved = await gedCommit(id, patch, what);
    const gt = EM.gates.find(g => g.id === id);
    if (gt) { gt.walls = gedCopy(saved.walls); gt.zone = saved.zone ? gedCopy(saved.zone) : null; }
    GED.msg = `Saved: ${what}.`;
  } catch (e) {
    GED.msg = `Not saved: ${e.message}`;
    try { await gedReload(); } catch (e2) { GED.msg += ` (and the gates can't be re-read: ${e2.message})`; }
  }
  GED.busy = false; emInfo(); touch();
}

const gedKey = z => [GED.ver, z.center[0], z.center[2], z.half[0], z.half[1], z.yaw || 0].join(",");
async function gedAsk(gt, key) {
  GED.asking = true;
  const z = gt.zone, q = `id=${encodeURIComponent(gt.id)}&center=${z.center[0]},${z.center[2]}&half=${z.half[0]},${z.half[1]}&yaw=${z.yaw || 0}`;
  try { GED.chk[gt.id] = { key, ...(await get("/api/gates/zone-check?" + q)) }; }
  catch (e) { GED.chk[gt.id] = { key, level: "error", text: `The zone was not checked: ${e.message}` }; }
  GED.asking = false; gedNote(); touch();
}
function gedWarn(gt) {
  if (!gt.zone || !GED.ver || !GED.recs[gt.id]) return null;
  const c = GED.chk[gt.id], key = gedKey(gt.zone);
  if ((!c || c.key !== key) && !GED.asking && !(GED.drag && !GED.drag.zone && GED.drag.id === gt.id)) gedAsk(gt, key);
  return c || null;
}
function gedNote() {
  const box = $("ged-zone-note"), gt = gedSel();
  if (!box || !gt || box.dataset.id !== gt.id) return;
  const c = GED.chk[gt.id], bad = c && c.level !== "ok";
  box.textContent = c ? (c.level === "ok" ? "Zone: " + c.text : "Warning: " + c.text) : "Zone: checking...";
  box.style.color = bad ? GED_BAD : "";
  box.className = bad ? "" : "soft";
}

function gedHandle(x, y) {
  const gt = gedSel();
  if (!gt || !GED.recs[gt.id]) return null;
  const F = frame(), lim = 10 * devicePixelRatio;
  let best = null, bd = lim;
  (gt.walls || []).forEach((w, wi) => [0, 1].forEach(end => {
    const p = project(F, w[end]); if (!p) return;
    const d = Math.hypot(p[0] - x, p[1] - y);
    if (d < bd) { bd = d; best = { id: gt.id, wi, end, from: gedCopy(gt.walls), moved: false }; }
  }));
  if (best || !gt.zone) return best;
  const z = gt.zone, from = gedCopy(z), base = { id: gt.id, zone: true, from, moved: false };
  emZone(z).forEach((c, i) => {
    const p = project(F, c); if (!p) return;
    const d = Math.hypot(p[0] - x, p[1] - y);
    if (d < bd) { bd = d; best = { ...base, mode: "corner", corner: i }; }
  });
  const t = project(F, gedTurnAt(z));
  if (t && Math.hypot(t[0] - x, t[1] - y) < bd) best = { ...base, mode: "turn" };
  if (best || emPlacing() || emPick(x, y)) return best;
  const floor = emZone(z).map(c => project(F, c)), top = emZone(z).map(c => project(F, emUp(c, z.height)));
  if ((floor.every(Boolean) && gedInside(floor, x, y)) || (top.every(Boolean) && gedInside(top, x, y))) {
    const g = gedPlane(x, y, z.center[1]);
    if (g) return { ...base, mode: "move", start: g };
  }
  return null;
}
function gedZoneDrag(dr, g, snap) {
  const gt = EM.gates.find(x => x.id === dr.id); if (!gt) return;
  const f = dr.from, z = gedCopy(f), [u, v] = gedAxes(f);
  if (dr.mode === "move") {
    z.center = [gedR(f.center[0] + g[0] - dr.start[0]), f.center[1], gedR(f.center[2] + g[2] - dr.start[2])];
  } else if (dr.mode === "turn") {
    let y = Math.atan2(g[0] - f.center[0], g[2] - f.center[2]);
    if (snap) y = Math.round(y / (Math.PI / 12)) * (Math.PI / 12);
    z.yaw = gedR4(y);
  } else {
    const s = GED_SIGNS[(dr.corner + 2) % 4], o = [f.center[0] + s[0] * f.half[0] * u[0] + s[1] * f.half[1] * v[0], f.center[2] + s[0] * f.half[0] * u[1] + s[1] * f.half[1] * v[1]];
    const d = [g[0] - o[0], g[2] - o[1]], own = GED_SIGNS[dr.corner];
    let a = d[0] * u[0] + d[1] * u[1], b = d[0] * v[0] + d[1] * v[1];
    a = (Math.sign(a) || own[0]) * Math.max(Math.abs(a), 1); b = (Math.sign(b) || own[1]) * Math.max(Math.abs(b), 1);
    z.half = [gedR(Math.abs(a) / 2), gedR(Math.abs(b) / 2)];
    z.center = [gedR(o[0] + (a * u[0] + b * v[0]) / 2), f.center[1], gedR(o[1] + (a * u[1] + b * v[1]) / 2)];
  }
  gt.zone = z; dr.moved = true;
}
function gedAddOff() { if (GED.add) { GED.add = null; GED.mouse = null; } }
function gedMove() {
  GED.raf = 0;
  const m = GED.mouse; if (!m) return;
  const dr = GED.drag;
  if (dr && dr.zone) {
    const g = gedPlane(m[0], m[1], dr.from.center[1]);
    if (g) gedZoneDrag(dr, g, GED.shift);
  } else if (dr) {
    const gt = EM.gates.find(g => g.id === dr.id); if (!gt) return;
    const old = gt.walls[dr.wi][dr.end], g = gedGround(m[0], m[1], old[1]);
    if (!g) return;
    gt.walls[dr.wi][dr.end] = gedPoint(g); dr.moved = true;
  }
  touch();
}
function gedQueue(e) { GED.mouse = gedAt(e); GED.shift = e.shiftKey; if (!GED.raf) GED.raf = requestAnimationFrame(gedMove); }
const GED_WHAT = { move: "moved the trigger zone", corner: "resized the trigger zone", turn: "turned the trigger zone" };

$("gl").addEventListener("pointerdown", e => {
  GED.down = [e.clientX, e.clientY, e.button];
  if (e.button !== 0 || GED.busy || GED.add) return;
  const h = gedHandle(...gedAt(e));
  if (!h) return;
  GED.drag = h; emDown = null; GED.mouse = gedAt(e);
  try { $("gl").setPointerCapture(e.pointerId); } catch {}
  e.stopImmediatePropagation(); e.preventDefault(); $("gl").focus();
}, true);
$("gl").addEventListener("pointermove", e => {
  if (GED.drag || GED.add) gedQueue(e);
  if (GED.drag) e.stopImmediatePropagation();
}, true);
$("gl").addEventListener("pointerup", e => {
  const d = GED.down; GED.down = null;
  if (GED.drag) {
    const dr = GED.drag; GED.drag = null; emDown = null;
    e.stopImmediatePropagation();
    const gt = EM.gates.find(g => g.id === dr.id);
    if (gt && dr.moved && dr.zone) gedRun(dr.id, { zone: gedCopy(gt.zone) }, GED_WHAT[dr.mode]);
    else if (gt && dr.moved) gedRun(dr.id, { walls: gedCopy(gt.walls) }, `moved the ${dr.end ? "far" : "near"} end of wall ${dr.wi + 1}`);
    else touch();
    return;
  }
  const gt = GED.add && gedSel();
  if (GED.add && (!gt || gt.id !== GED.add.id)) { gedAddOff(); return; }
  if (!gt || !d || d[2] !== 0 || e.button !== 0 || Math.abs(e.clientX - d[0]) + Math.abs(e.clientY - d[1]) >= 4) return;
  e.stopImmediatePropagation(); emDown = null; drag = null;
  const [x, y] = gedAt(e), g = gedGround(x, y, GED.add.p1 ? GED.add.p1[1] : gedPlaneY(gt));
  if (!g) { GED.msg = "No floor there: click on the floor."; emInfo(); touch(); return; }
  if (!GED.add.p1) { GED.add.p1 = gedPoint(g); GED.msg = "Click the second end of the new wall."; emInfo(); touch(); return; }
  const p2 = gedPoint(g), p1 = GED.add.p1;
  if (Math.hypot(p2[0] - p1[0], p2[2] - p1[2]) < 0.1) { GED.msg = "That is the same spot: click somewhere else for the second end."; emInfo(); touch(); return; }
  gedAddOff();
  gedRun(gt.id, { walls: [...gedCopy(gt.walls), [p1, p2]] }, `added wall ${gt.walls.length + 1}`);
}, true);
window.addEventListener("keydown", e => {
  if (e.key === "Escape" && GED.add) { gedAddOff(); GED.msg = "Add wall cancelled."; emInfo(); touch(); }
  if (e.key === "Escape" && GED.drag && GED.drag.zone) {
    const gt = EM.gates.find(g => g.id === GED.drag.id);
    if (gt) gt.zone = gedCopy(GED.drag.from);
    GED.drag = null; GED.msg = "Zone change cancelled."; emInfo(); touch();
  }
});

function gedDot(g, p, r, fill, square) {
  const k = devicePixelRatio;
  g.fillStyle = fill; g.strokeStyle = "#000"; g.lineWidth = 1.5 * k; g.beginPath();
  if (square) g.rect(p[0] - r * k, p[1] - r * k, 2 * r * k, 2 * r * k); else g.arc(p[0], p[1], r * k, 0, 7);
  g.fill(); g.stroke();
}
function gedDrawWarn(F, g) {
  const k = devicePixelRatio;
  for (const gt of EM.gates) {
    const c = gedWarn(gt);
    if (!c || c.level === "ok" || !emGateOn(gt)) continue;
    const z = emZone(gt.zone), h = gt.zone.height, pb = z.map(v => project(F, v)), pt = z.map(v => project(F, emUp(v, h)));
    g.strokeStyle = GED_BAD; g.fillStyle = GED_BAD + "40"; g.lineWidth = 2.5 * k; g.setLineDash([]);
    for (const q of [pb, pt]) {
      if (!q.every(Boolean)) continue;
      g.beginPath(); q.forEach((p, i) => i ? g.lineTo(p[0], p[1]) : g.moveTo(p[0], p[1])); g.closePath(); g.fill(); g.stroke();
    }
    for (let i = 0; i < 4; i++) emLine(F, g, z[i], emUp(z[i], h));
  }
}
function gedDraw(F, g) {
  gedDrawWarn(F, g);
  const gt = gedSel(); if (!gt) return;
  const k = devicePixelRatio, dr = GED.drag;
  if (gt.zone && GED.recs[gt.id]) {
    const z = gt.zone, cs = emZone(z), t = gedTurnAt(z), mid = [(cs[2][0] + cs[3][0]) / 2, z.center[1], (cs[2][2] + cs[3][2]) / 2];
    g.strokeStyle = "#fff"; g.lineWidth = 1.5 * k; emLine(F, g, mid, t);
    cs.forEach((c, i) => { const p = project(F, c); if (p) gedDot(g, p, dr && dr.zone && dr.mode === "corner" && dr.corner === i ? 6 : 4.5, dr && dr.zone && dr.mode === "corner" && dr.corner === i ? "#ffe066" : "#fff", true); });
    const tp = project(F, t); if (tp) gedDot(g, tp, 5.5, dr && dr.zone && dr.mode === "turn" ? "#ffe066" : "#7fd7ff", false);
  }
  (gt.walls || []).forEach((w, wi) => [0, 1].forEach(end => {
    const p = project(F, w[end]); if (!p) return;
    const on = dr && !dr.zone && dr.wi === wi && dr.end === end;
    gedDot(g, p, on ? 7 : 5.5, on ? "#ffe066" : "#fff", false);
  }));
  if (GED.add && GED.add.p1) {
    const p = project(F, GED.add.p1);
    if (p) gedDot(g, p, 6, "#ffe066", false);
  }
}

function gedNum(label, id, value, step, title, set) {
  const i = el("input", { type: "number", id, value: String(value), step: String(step), title, disabled: GED.busy, style: "width:6em" });
  i.addEventListener("change", () => {
    const v = Number(i.value);
    if (!Number.isFinite(v)) { GED.msg = `${label} must be a number.`; emInfo(); return; }
    set(v);
  });
  return el("label", { style: "margin-right:8px" }, el("span", { textContent: label + " " }), i);
}
function gedZoneControls(gt, box) {
  box.append(el("div", { textContent: "Trigger zone", style: "font-weight:600;margin-top:6px" }));
  const z = gt.zone;
  if (!z) { box.append(el("div", { className: "warn", textContent: "This gate has no trigger zone in the gate file." })); return; }
  const deg = Math.round((z.yaw || 0) * 180 / Math.PI);
  box.append(el("div", { className: "soft", textContent: `${(2 * z.half[0]).toFixed(1)} x ${(2 * z.half[1]).toFixed(1)}, turned ${deg} deg, at ${z.center[0].toFixed(1)}, ${z.center[2].toFixed(1)}` }));
  box.append(el("div", {},
    gedNum("Height", "ged-zone-h", z.height, 0.5, "How tall the zone is, from its floor up", v => {
      if (v < 0.5) { GED.msg = "The zone is at least 0.5 tall."; emInfo(); return; }
      gedRun(gt.id, { zone: { ...gedCopy(GED.recs[gt.id].barrier.zone), height: gedR(v) } }, `set the zone height to ${gedR(v)}`);
    }),
    gedNum("Floor y", "ged-zone-y", z.center[1], 0.1, "The height of the zone's floor", v => {
      const c = gedCopy(GED.recs[gt.id].barrier.zone);
      c.center = [c.center[0], gedR(v), c.center[2]];
      gedRun(gt.id, { zone: c }, `set the zone floor to ${gedR(v)}`);
    })));
  const note = el("div", { id: "ged-zone-note", className: "soft" });
  note.dataset.id = gt.id;
  box.append(note);
  gedNote();
}

function gedControls(gt, box) {
  box.append(el("div", { textContent: "Walls", style: "font-weight:600;margin-top:6px" }));
  if (GED.off || !GED.recs[gt.id]) {
    box.append(el("div", { className: "warn", textContent: GED.off || "This gate is not in the gate file: its walls can't be edited." }));
    return;
  }
  const walls = gt.walls || [];
  walls.forEach((w, i) => {
    const len = Math.hypot(w[1][0] - w[0][0], w[1][2] - w[0][2]);
    const b = el("button", { className: "ged-rm", textContent: "Remove", disabled: walls.length <= 1 || GED.busy, title: walls.length <= 1 ? "A gate keeps at least one wall" : "Remove this wall" });
    b.addEventListener("click", () => {
      if (walls.length <= 1) { GED.msg = "A gate keeps at least one wall."; emInfo(); return; }
      gedAddOff();
      gedRun(gt.id, { walls: walls.filter((_, j) => j !== i).map(gedCopy) }, `removed wall ${i + 1}`);
    });
    box.append(el("div", {}, el("span", { textContent: `Wall ${i + 1}: ${len.toFixed(1)} long  ` }), b));
  });
  const a = el("button", { id: "ged-add", textContent: GED.add ? "Cancel add wall" : "Add wall", disabled: GED.busy, title: "Click the floor twice: the two ends of the new wall" });
  a.addEventListener("click", () => {
    if (GED.add) { gedAddOff(); GED.msg = "Add wall cancelled."; } else { GED.add = { id: gt.id, p1: null }; GED.msg = "Click the first end of the new wall on the floor."; }
    emInfo(); touch();
  });
  box.append(el("div", { style: "margin-top:4px" }, a));
  gedZoneControls(gt, box);
  box.append(el("div", { id: "ged-msg", className: "soft", textContent: GED.msg || "Drag a white end to move a wall end. Drag inside the zone to move it, a square corner to resize it, the blue dot to turn it (Shift: 15 deg steps). Each change is saved when you let go." }));
}
