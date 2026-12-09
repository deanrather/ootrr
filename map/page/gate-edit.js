"use strict";
const GED = { ver: "", revs: {}, recs: {}, off: "", drag: null, add: null, down: null, mouse: null, raf: 0, msg: "", busy: false, edits: [] };
const gedR = v => Math.round(v * 100) / 100;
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
function gedGround(x, y, py) {
  const g = pickGround(x, y);
  if (g) return g;
  const F = frame(), dx = (x / F.w * 2 - 1) / F.ax, dy = (1 - y / F.h * 2) / F.k, D = add(add(F.f, F.r, dx), F.u, dy);
  if (Math.abs(D[1]) < 1e-9) return null;
  const t = (py - F.e[1]) / D[1];
  return t > 0 ? add(F.e, D, t) : null;
}
const gedPoint = g => [gedR(g[0]), gedR(g[1]), gedR(g[2])];

async function gedLoad(base) {
  try {
    const j = await get("/api/gates?map=" + encodeURIComponent(base));
    GED.ver = j.version; GED.revs = j.revs; GED.recs = j.gates; GED.off = "";
  } catch (e) {
    GED.ver = ""; GED.revs = {}; GED.recs = {}; GED.off = `Wall edits are off: ${e.message}`;
  }
  GED.drag = null; GED.add = null; GED.msg = "";
}
async function gedReload() {
  const gj = await get("/api/enemies/gates?map=" + encodeURIComponent(EM.name));
  EM.gates = gj.rows;
  await gedLoad(EM.name.replace(/_(Adult|Child).*$/, ""));
}

async function gedCommit(id, walls, log) {
  const rec = GED.recs[id];
  if (!rec || !GED.ver) throw new Error(GED.off || "this gate's file entry was not read: reload the map");
  if (!walls.length) throw new Error("a gate keeps at least one wall");
  const before = gedCopy(rec.barrier.walls);
  const j = await post("/api/gates/edit", { op: "update", id, version: GED.ver, rev: GED.revs[id], record: { barrier: { ...rec.barrier, walls } } });
  GED.ver = j.version; GED.revs[id] = j.rev; GED.recs[id] = j.record;
  if (log && j.changed) GED.edits.push({ id, before, after: gedCopy(j.record.barrier.walls), rev: j.rev });
  return j.record.barrier.walls;
}
async function gedRun(id, walls, what, log = true) {
  GED.busy = true;
  try {
    const saved = await gedCommit(id, walls, log);
    const gt = EM.gates.find(g => g.id === id);
    if (gt) gt.walls = gedCopy(saved);
    GED.msg = `Saved: ${what}.`;
  } catch (e) {
    GED.msg = `Not saved: ${e.message}`;
    try { await gedReload(); } catch (e2) { GED.msg += ` (and the gates can't be re-read: ${e2.message})`; }
  }
  GED.busy = false; emInfo(); touch();
}
const gedReplay = (rec, side) => gedRun(rec.id, gedCopy(rec[side]), "replayed an edit", false);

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
  return best;
}
function gedAddOff() { if (GED.add) { GED.add = null; GED.mouse = null; } }
function gedMove() {
  GED.raf = 0;
  const m = GED.mouse; if (!m) return;
  if (GED.drag) {
    const gt = EM.gates.find(g => g.id === GED.drag.id); if (!gt) return;
    const old = gt.walls[GED.drag.wi][GED.drag.end], g = gedGround(m[0], m[1], old[1]);
    if (!g) return;
    gt.walls[GED.drag.wi][GED.drag.end] = gedPoint(g); GED.drag.moved = true;
  }
  touch();
}
function gedQueue(e) { GED.mouse = gedAt(e); if (!GED.raf) GED.raf = requestAnimationFrame(gedMove); }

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
    if (gt && dr.moved) gedRun(dr.id, gedCopy(gt.walls), `moved the ${dr.end ? "far" : "near"} end of wall ${dr.wi + 1}`);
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
  gedRun(gt.id, [...gedCopy(gt.walls), [p1, p2]], `added wall ${gt.walls.length + 1}`);
}, true);
window.addEventListener("keydown", e => {
  if (e.key === "Escape" && GED.add) { gedAddOff(); GED.msg = "Add wall cancelled."; emInfo(); touch(); }
});

function gedDraw(F, g) {
  const gt = gedSel(); if (!gt) return;
  const k = devicePixelRatio;
  (gt.walls || []).forEach((w, wi) => [0, 1].forEach(end => {
    const p = project(F, w[end]); if (!p) return;
    const on = GED.drag && GED.drag.wi === wi && GED.drag.end === end;
    g.fillStyle = on ? "#ffe066" : "#fff"; g.strokeStyle = "#000"; g.lineWidth = 1.5 * k;
    g.beginPath(); g.arc(p[0], p[1], (on ? 7 : 5.5) * k, 0, 7); g.fill(); g.stroke();
  }));
  if (GED.add && GED.add.p1) {
    const p = project(F, GED.add.p1);
    if (p) { g.fillStyle = "#ffe066"; g.strokeStyle = "#000"; g.lineWidth = 1.5 * k; g.beginPath(); g.arc(p[0], p[1], 6 * k, 0, 7); g.fill(); g.stroke(); }
  }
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
      gedRun(gt.id, walls.filter((_, j) => j !== i).map(gedCopy), `removed wall ${i + 1}`);
    });
    box.append(el("div", {}, el("span", { textContent: `Wall ${i + 1}: ${len.toFixed(1)} long  ` }), b));
  });
  const a = el("button", { id: "ged-add", textContent: GED.add ? "Cancel add wall" : "Add wall", disabled: GED.busy, title: "Click the floor twice: the two ends of the new wall" });
  a.addEventListener("click", () => {
    if (GED.add) { gedAddOff(); GED.msg = "Add wall cancelled."; } else { GED.add = { id: gt.id, p1: null }; GED.msg = "Click the first end of the new wall on the floor."; }
    emInfo(); touch();
  });
  box.append(el("div", { style: "margin-top:4px" }, a));
  box.append(el("div", { id: "ged-msg", className: "soft", textContent: GED.msg || "Drag a white end to move it; it is saved when you let go." }));
}
