"use strict";

const NSZ_AGES = ["adult", "child", "both"];
const NSZ_HALF = [12, 15, 12];
const NSZ_EDGE_STEPS = 8;
const NSZ_FACES = [[0, 1, 2, 3], [4, 5, 6, 7], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7]];
const NSZ_RINGS = [[0, 2], [0, 1], [1, 2]].map(([i, j]) => Array.from({ length: 21 }, (_, n) => {
  const v = [0, 0, 0];
  v[i] = Math.cos(n * Math.PI / 10);
  v[j] = Math.sin(n * Math.PI / 10);
  return v;
}));

const NSZ = {
  open: false,
  map: "",
  rev: "",
  rows: [],
  paths: [],
  showPaths: true,
  sel: "",
  placing: false,
  drag: null,
  down: null,
  msg: "",
  msgBad: false,
  loadSeq: 0,
  waiting: 0,
  chain: Promise.resolve(),
};

function nszBase(name) {
  return String(name || "").replace(/_(Adult|Child).*$/, "");
}

function nszAgeOf(name) {
  const m = /_(Adult|Child)/.exec(String(name || ""));
  return m ? m[1].toLowerCase() : "both";
}

function nszCorners(z) {
  const [hx, hy, hz] = z.half_extents;
  const c = Math.cos(z.yaw), s = Math.sin(z.yaw);
  const at = (x, y, w) => [z.center[0] + x * c + w * s, z.center[1] + y, z.center[2] - x * s + w * c];
  return [-hy, hy].flatMap(y => [at(-hx, y, -hz), at(hx, y, -hz), at(hx, y, hz), at(-hx, y, hz)]);
}

function nszContains(z, p) {
  const dx = p[0] - z.center[0], dz = p[2] - z.center[2];
  const c = Math.cos(z.yaw), s = Math.sin(z.yaw);
  const local = [dx * c - dz * s, p[1] - z.center[1], dx * s + dz * c];
  return local.every((v, i) => Math.abs(v) <= z.half_extents[i]);
}

function nszSelected() {
  return NSZ.rows.find(z => z.id === NSZ.sel) || null;
}

function nszLive() {
  return NSZ.open && !!S.map && S.map.name === NSZ.map;
}

function nszTouch() {
  if (typeof touch === "function") touch();
}

function nszSay(text, bad) {
  NSZ.msg = text || "";
  NSZ.msgBad = !!bad;
  const m = $("nsz-msg");
  if (!m) return;
  m.textContent = NSZ.msg;
  m.className = "hz-banner" + (bad ? " bad" : " ok");
  m.style.display = NSZ.msg ? "" : "none";
}

function nszBadge() {
  const b = $("nsz-badge");
  if (b) b.textContent = NSZ.rows.length ? String(NSZ.rows.length) : "";
}

function nszTake(j) {
  NSZ.rev = j.rev || "";
  NSZ.rows = (j.zones || []).filter(z => nszBase(z.map) === nszBase(NSZ.map));
  if (!nszSelected()) NSZ.sel = "";
  nszBadge();
  nszTouch();
}

function nszLoad(mapName) {
  NSZ.map = mapName;
  nszLoadPaths(mapName);
  NSZ.chain = NSZ.chain.then(() => nszFetch(mapName));
  return NSZ.chain;
}

async function nszLoadPaths(mapName) {
  let paths = [], why = "";
  try {
    paths = (await get("/api/boulder-paths?map=" + encodeURIComponent(mapName))).paths || [];
  } catch (e) {
    why = e.message;
  }
  if (mapName !== NSZ.map) return;
  NSZ.paths = paths.map(p => ({ ...p, balls: nszAlong(p.points, p.radius) }));
  if (why && NSZ.open) nszSay(`Could not load boulder paths: ${why}`, true);
  nszRender();
  nszTouch();
}

function nszAlong(pts, step) {
  if (!pts.length || !(step > 0)) return [];
  const out = [pts[0].slice()];
  let left = step;
  for (let i = 1; i < pts.length; i++) {
    const a = pts[i - 1], b = pts[i];
    const len = Math.hypot(b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    let at = left;
    for (; at <= len; at += step) out.push(a.map((v, x) => v + (b[x] - v) * at / len));
    left = at - len;
  }
  const end = pts[pts.length - 1], last = out[out.length - 1];
  if (Math.hypot(end[0] - last[0], end[1] - last[1], end[2] - last[2]) > 1e-6) out.push(end.slice());
  return out;
}

function nszDrawBall(F, g, c, r) {
  const p = project(F, c);
  if (!p || (!F.ortho && p[2] <= r)) return;
  const px = r * F.k * F.h / 2 / (F.ortho ? 1 : Math.sqrt(p[2] * p[2] - r * r));
  if (p[0] + px < 0 || p[0] - px > F.w || p[1] + px < 0 || p[1] - px > F.h) return;
  g.beginPath();
  g.arc(p[0], p[1], px, 0, Math.PI * 2);
  g.fill();
  g.stroke();
  for (const ring of NSZ_RINGS) hzDrawPolyline(F, g, ring.map(v => v.map((n, i) => c[i] + n * r)), false);
}

function nszDrawPaths(F, g) {
  const k = typeof devicePixelRatio === "number" ? devicePixelRatio : 1;
  g.save();
  g.fillStyle = "#ffb02014";
  for (const p of NSZ.paths) {
    g.strokeStyle = "#ffc24066";
    g.lineWidth = k;
    for (const c of p.balls) nszDrawBall(F, g, c, p.radius);
    g.strokeStyle = "#ffc400";
    g.lineWidth = 3 * k;
    hzDrawPolyline(F, g, p.points, false);
  }
  g.restore();
}

function nszPathsRow() {
  if (!NSZ.paths.length) return [];
  const sizes = [...new Set(NSZ.paths.map(p => `${p.radius.toFixed(2)} m`))].join(", ");
  const box = el("input", { type: "checkbox", id: "nsz-paths", checked: NSZ.showPaths });
  box.addEventListener("change", () => { NSZ.showPaths = box.checked; box.blur(); nszTouch(); });
  const n = NSZ.paths.length;
  return [el("div", { className: "row", style: "margin-top:6px" },
    el("label", {}, box, el("span", { textContent: "Boulder paths" })),
    el("span", { id: "nsz-paths-count", className: "soft", textContent: `${n} boulder path${n === 1 ? "" : "s"} (r = ${sizes})` }))];
}

async function nszFetch(mapName) {
  if (mapName !== NSZ.map) return;
  const seq = ++NSZ.loadSeq;
  try {
    const j = await get("/api/no-spawn?map=" + encodeURIComponent(mapName));
    if (seq !== NSZ.loadSeq) return;
    nszTake(j);
  } catch (e) {
    if (seq !== NSZ.loadSeq) return;
    NSZ.rows = [];
    nszBadge();
    if (NSZ.open) nszSay(`Could not load no-spawn zones: ${e.message}`, true);
  }
  nszRender();
}

function nszSave(body, label) {
  NSZ.waiting++;
  nszSay("Saving...", false);
  const map = NSZ.map;
  const run = async () => {
    try {
      const j = await post("/api/no-spawn/edit", { ...body, rev: NSZ.rev });
      NSZ.rev = j.rev;
      if (NSZ.waiting === 1 && !NSZ.drag && map === NSZ.map) nszTake(j);
      nszSay(`Saved: ${label} ${j.id || body.id}.`, false);
      return j;
    } catch (e) {
      if (NSZ.map) await nszFetch(NSZ.map);
      nszSay(`Not saved: ${e.message}`, true);
      return null;
    } finally {
      NSZ.waiting--;
    }
  };
  const done = NSZ.chain.then(run);
  NSZ.chain = done;
  return done;
}

async function nszAddAt(p) {
  const map = NSZ.map;
  const center = [hzRound(p[0]), hzRound(p[1]), hzRound(p[2])];
  const zone = { map: nszBase(map), age: nszAgeOf(map), center, half_extents: NSZ_HALF.slice(), yaw: 0, reason: "" };
  const j = await nszSave({ op: "add", zone }, "added");
  if (!j || map !== NSZ.map) return j;
  NSZ.sel = j.id;
  nszRender();
  nszTouch();
  return j;
}

function nszCommit(z) {
  const { center, half_extents, yaw, age, reason } = z;
  return nszSave({ op: "update", id: z.id, zone: { center: center.slice(), half_extents: half_extents.slice(), yaw, age, reason } }, "updated");
}

async function nszDelete(id) {
  const j = await nszSave({ op: "delete", id }, "deleted");
  nszRender();
  return j;
}

function nszDrawOne(F, g, z, on) {
  const k = typeof devicePixelRatio === "number" ? devicePixelRatio : 1;
  const here = z.age === "both" || nszAgeOf(NSZ.map) === "both" || z.age === nszAgeOf(NSZ.map);
  const pts = nszCorners(z);
  g.save();
  g.fillStyle = on ? "#ffb02038" : here ? "#ff502026" : "#ff50200d";
  for (const face of NSZ_FACES) {
    const ps = face.map(i => project(F, pts[i]));
    if (ps.some(p => !p)) continue;
    g.beginPath();
    ps.forEach((p, i) => (i ? g.lineTo(p[0], p[1]) : g.moveTo(p[0], p[1])));
    g.closePath();
    g.fill();
  }
  g.strokeStyle = on ? "#ffd23f" : here ? "#ff6a33" : "#ff6a3366";
  g.lineWidth = (on ? 2.8 : 1.6) * k;
  for (let i = 0; i < 4; i++) {
    for (const [a, b] of [[i, (i + 1) % 4], [i + 4, (i + 1) % 4 + 4], [i, i + 4]]) {
      const line = [];
      for (let n = 0; n <= NSZ_EDGE_STEPS; n++) line.push(pts[a].map((v, x) => v + (pts[b][x] - v) * n / NSZ_EDGE_STEPS));
      hzDrawPolyline(F, g, line, false);
    }
  }
  hzDrawDot(F, g, z.center, on ? 7 : 5, on ? "#ffd23f" : "#ff6a33", "#000");
  g.restore();
}

function nszHandles(z) {
  return [
    { mode: "hx", pt: hzOrbitHandlePos(z.center, z.half_extents[0], z.yaw, "x") },
    { mode: "hz", pt: hzOrbitHandlePos(z.center, z.half_extents[2], z.yaw, "z") },
  ];
}

function drawNoSpawn(F, g) {
  if (!S.map || S.map.name !== NSZ.map) return;
  if (NSZ.open && NSZ.showPaths) nszDrawPaths(F, g);
  for (const z of NSZ.rows) nszDrawOne(F, g, z, NSZ.open && z.id === NSZ.sel);
  const z = NSZ.open ? nszSelected() : null;
  if (!z) return;
  for (const h of nszHandles(z)) hzDrawDot(F, g, h.pt, 6, h.mode === "hx" ? "#ff8080" : "#80b8ff", "#000");
  if (typeof gizmoDraw === "function") gizmoDraw(F, g, z.center, { rot: true, yaw: z.yaw, active: NSZ.drag ? NSZ.drag.mode : "", hover: "" });
}

function nszNear(F, pt, x, y, px) {
  const p = project(F, pt);
  const k = typeof devicePixelRatio === "number" ? devicePixelRatio : 1;
  return !!p && Math.hypot(p[0] - x, p[1] - y) < px * k;
}

function nszPickZone(x, y) {
  const F = frame();
  const dot = NSZ.rows.find(z => nszNear(F, z.center, x, y, 14));
  if (dot) return dot;
  const p = typeof pickGround === "function" ? pickGround(x, y) : null;
  const size = z => z.half_extents[0] * z.half_extents[1] * z.half_extents[2];
  return p ? NSZ.rows.filter(z => nszContains(z, p)).sort((a, b) => size(a) - size(b))[0] || null : null;
}

function nszPickHandle(x, y) {
  const z = nszSelected();
  if (!z) return null;
  const F = frame();
  const from = hzCopy(z);
  const flat = { id: z.id, mode: "xz", from, start: hzPlane(x, y, z.center[1]) };
  const side = nszHandles(z).find(h => nszNear(F, h.pt, x, y, 11));
  if (side) return { id: z.id, mode: side.mode, from };
  const hit = typeof gizmoHit === "function" ? gizmoHit(F, z.center, x, y, { rot: true }) : null;
  if (hit && hit.part === "yaw") return { id: z.id, mode: "yaw", from, a0: gizmoRingAngle(F, z.center, x, y) };
  if (hit && hit.part === "ground") return { id: z.id, mode: "ground", from };
  if (hit && hit.part !== "xz") return { id: z.id, mode: hit.part, axis: hit.vec, from, t0: gizmoAxisT(F, z.center, hit.vec, x, y) };
  return (hit || nszNear(F, z.center, x, y, 14)) && flat.start ? flat : null;
}

function nszApplyDrag(x, y) {
  const d = NSZ.drag;
  const z = d && NSZ.rows.find(r => r.id === d.id);
  if (!z) return;
  const c = d.from.center;
  if (d.mode === "hx" || d.mode === "hz") {
    const p = hzPlane(x, y, c[1]);
    if (!p) return;
    z.half_extents[d.mode === "hx" ? 0 : 2] = hzOrbitScaleFromPoint(c, d.from.yaw, p, d.mode === "hx" ? "x" : "z");
  } else if (d.mode === "yaw") {
    const a = gizmoRingAngle(frame(), c, x, y);
    if (a === null || typeof d.a0 !== "number") return;
    const turn = d.from.yaw + a - d.a0;
    z.yaw = hzRound(Math.atan2(Math.sin(turn), Math.cos(turn)), 1000);
  } else if (d.mode === "xz") {
    const p = hzPlane(x, y, c[1]);
    if (!p) return;
    z.center = [hzRound(c[0] + p[0] - d.start[0]), c[1], hzRound(c[2] + p[2] - d.start[2])];
  } else {
    const t = gizmoAxisT(frame(), c, d.axis, x, y);
    if (t === null || d.t0 === null) return;
    z.center = c.map((v, i) => hzRound(v + d.axis[i] * (t - d.t0)));
  }
  d.moved = true;
  nszTouch();
}

function nszCancelDrag() {
  const d = NSZ.drag;
  NSZ.drag = null;
  const z = d && NSZ.rows.find(r => r.id === d.id);
  if (z) Object.assign(z, d.from);
  nszRender();
  nszTouch();
}

function nszSnap(z) {
  const hit = typeof gedSnapGround === "function" ? gedSnapGround(z.center[0], z.center[2], z.center[1], true) : null;
  if (!hit) { nszSay("No ground found beneath the zone.", true); return; }
  z.center[1] = hzRound(hit[1]);
  nszRender();
  nszTouch();
  nszCommit(z);
}

function nszSelect(id) {
  NSZ.sel = id;
  nszRender();
  nszTouch();
}

function nszNumber(label, value, opts, put) {
  const num = hzNumInput(value, opts.step);
  const range = opts.max ? el("input", { type: "range", min: String(opts.min), max: String(opts.max), step: String(opts.step), value: String(value), style: "flex:1;min-width:80px" }) : null;
  const ok = v => v.trim() !== "" && Number.isFinite(Number(v)) && (opts.low === undefined || Number(v) >= opts.low);
  for (const inp of [num, range].filter(Boolean)) {
    inp.setAttribute("aria-label", label);
    inp.addEventListener("input", () => {
      if (!ok(inp.value)) return;
      if (range) (inp === num ? range : num).value = inp.value;
      put(Number(inp.value), false);
      nszTouch();
    });
    inp.addEventListener("change", () => {
      if (!ok(inp.value)) { nszSay(`${label} needs a number${opts.low === undefined ? "" : ` of ${opts.low} or more`}.`, true); return; }
      put(Number(inp.value), true);
    });
  }
  return el("div", { className: "row hz-field" }, el("span", { className: "soft", style: "width:62px", textContent: label }), num, ...(range ? [range] : []));
}

function nszInspector(z) {
  const edit = change => (v, save) => {
    const cur = NSZ.rows.find(r => r.id === z.id);
    if (!cur) return;
    change(cur, v);
    if (save) nszCommit(cur);
  };
  const card = el("div", { className: "hz-card", id: "nsz-inspector" }, el("strong", { textContent: z.id }));
  ["X", "Y", "Z"].forEach((n, i) => card.append(nszNumber(n, z.center[i], { step: 0.5 }, edit((r, v) => { r.center[i] = v; }))));
  ["Half-X", "Half-Y", "Half-Z"].forEach((n, i) => card.append(nszNumber(n, z.half_extents[i], { step: 0.5, low: 0.5, min: 0.5, max: 150 }, edit((r, v) => { r.half_extents[i] = v; }))));
  card.append(nszNumber("Yaw (deg)", hzRound(z.yaw * 180 / Math.PI, 10), { step: 1, min: -180, max: 180 }, edit((r, v) => { r.yaw = hzRound(v * Math.PI / 180, 10000); })));
  const age = el("select", { id: "nsz-age" }, ...NSZ_AGES.map(a => el("option", { value: a, textContent: a })));
  age.value = z.age;
  age.addEventListener("change", () => { edit((r, v) => { r.age = v; })(age.value, true); nszRender(); nszTouch(); });
  card.append(el("div", { className: "row hz-field" }, el("span", { className: "soft", style: "width:62px", textContent: "Age" }), age));
  const reason = el("input", { type: "text", id: "nsz-reason", value: z.reason, placeholder: "Why nothing may spawn here", style: "flex:1" });
  reason.addEventListener("change", () => edit((r, v) => { r.reason = v; })(reason.value.trim(), true));
  card.append(el("div", { className: "row hz-field" }, el("span", { className: "soft", style: "width:62px", textContent: "Reason" }), reason));
  const focus = el("button", { textContent: "Focus" });
  focus.addEventListener("click", () => { S.t = nszSelected().center.slice(); if (typeof changed === "function") changed(); });
  const del = el("button", { id: "nsz-del-btn", style: "color:#ff8787;border-color:#ff6b6b88", textContent: "Delete" });
  del.addEventListener("click", () => nszDelete(z.id));
  card.append(el("div", { className: "row", style: "margin-top:8px" }, focus, del));
  return card;
}

function nszRender() {
  const btn = $("nsz-btn"), panel = $("nsz-panel");
  if (btn) btn.classList.toggle("on", NSZ.open);
  if (!panel) return;
  panel.classList.toggle("open", NSZ.open);
  if (!NSZ.open) { panel.replaceChildren(); return; }
  const add = el("button", { id: "nsz-add-btn", className: NSZ.placing ? "on" : "dt-linkbtn", disabled: !NSZ.map, textContent: NSZ.placing ? "Cancel" : "Add No-Spawn" });
  add.addEventListener("click", () => { NSZ.placing = !NSZ.placing; nszRender(); });
  const list = el("div", { id: "nsz-list" });
  if (!NSZ.rows.length) list.append(el("div", { className: "soft", style: "padding:6px 8px", textContent: NSZ.map ? "No no-spawn zones on this map." : "Open a map first." }));
  for (const z of NSZ.rows) {
    const item = el("div", { className: "hz-item" + (z.id === NSZ.sel ? " on" : "") },
      el("span", { style: "flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap", textContent: z.id }),
      el("span", { className: "hz-pill", textContent: z.age }));
    item.addEventListener("click", () => nszSelect(z.id));
    list.append(item);
  }
  const z = nszSelected();
  const hint = NSZ.placing ? "Click a spot on the map to place the box. Esc cancels."
    : z ? "Drag the centre or arrows to move, the ring to turn, the red and blue dots to resize."
    : "Click a box on the map or in the list to select it.";
  panel.replaceChildren(
    el("div", { className: "em-head" }, el("h3", { textContent: `No-Spawn Zones (${NSZ.rows.length})` }), add),
    el("div", { className: "soft", style: "margin-top:6px", textContent: hint }),
    ...nszPathsRow(),
    list,
    el("div", { id: "nsz-msg" }),
    ...(z ? [nszInspector(z)] : []));
  nszSay(NSZ.msg, NSZ.msgBad);
}

function nszClose() {
  if (!NSZ.open) return;
  if (NSZ.drag) nszCancelDrag();
  NSZ.open = NSZ.placing = false;
  nszRender();
  nszTouch();
}

function nszToggle() {
  if (NSZ.open) { nszClose(); return; }
  if (typeof EM !== "undefined" && EM.open && $("em-btn")) $("em-btn").click();
  for (const shut of [typeof gsClose === "function" && gsClose, typeof svClose === "function" && svClose, typeof hzClose === "function" && hzClose]) if (shut) shut();
  NSZ.open = true;
  nszRender();
  if (S.map) nszLoad(S.map.name);
}

function nszOnMapChange(name) {
  NSZ.loadSeq++;
  NSZ.placing = false;
  NSZ.drag = NSZ.down = null;
  NSZ.map = name || "";
  NSZ.rows = [];
  NSZ.paths = [];
  NSZ.sel = "";
  nszSay("", false);
  nszBadge();
  nszRender();
  if (name) nszLoad(name);
}

function nszBindEvents() {
  const btn = $("nsz-btn"), C = $("gl");
  if (btn) btn.addEventListener("click", nszToggle);
  if (!C) return;
  const eat = e => { e.stopImmediatePropagation(); e.preventDefault(); };
  C.addEventListener("pointerdown", e => {
    if (!nszLive() || e.button !== 0) return;
    const [x, y] = hzAt(e);
    if (NSZ.placing) {
      eat(e);
      const p = hzGround(x, y, 0);
      if (!p) { nszSay("No floor under the click.", true); return; }
      NSZ.placing = false;
      nszRender();
      nszAddAt(p);
      return;
    }
    const h = nszPickHandle(x, y);
    if (!h) { NSZ.down = [e.clientX, e.clientY]; return; }
    eat(e);
    if (h.mode === "ground") { nszSnap(nszSelected()); return; }
    NSZ.drag = h;
    try { C.setPointerCapture(e.pointerId); } catch {}
  }, true);
  C.addEventListener("pointermove", e => {
    if (!NSZ.drag) return;
    e.stopImmediatePropagation();
    nszApplyDrag(...hzAt(e));
  }, true);
  C.addEventListener("pointercancel", () => { NSZ.down = null; if (NSZ.drag) nszCancelDrag(); }, true);
  C.addEventListener("pointerup", e => {
    const d = NSZ.drag, down = NSZ.down;
    NSZ.drag = NSZ.down = null;
    if (d) {
      e.stopImmediatePropagation();
      const z = NSZ.rows.find(r => r.id === d.id);
      if (z && d.moved) { nszRender(); nszCommit(z); }
      return;
    }
    if (!nszLive() || !down || Math.abs(e.clientX - down[0]) + Math.abs(e.clientY - down[1]) >= 4) return;
    const z = nszPickZone(...hzAt(e));
    if (z) nszSelect(z.id);
  }, true);
  window.addEventListener("keydown", e => {
    if (!NSZ.open || e.key !== "Escape" || hzTyping(e)) return;
    if (NSZ.drag) nszCancelDrag();
    else if (NSZ.placing) { NSZ.placing = false; nszRender(); }
  });
}

nszBindEvents();
