"use strict";
const FT = { enemy: "Enemy_C_MoblinClub", view: null, error: "", level: "", card: "", zoom: 1, fit: true, loaded: false, loading: null, ui: null };
const FT_SVG = "http://www.w3.org/2000/svg";
const FT_BOX = { w: 210, gap: 80, row: 26, left: 30, top: 30, line: 18, chars: 26, head: 22, exit: 24, open: 32, pad: 10, band: 70 };

function ftEl(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined && text !== null) e.textContent = String(text);
  return e;
}

function ftNum(v) {
  if (typeof v === "boolean") return v ? "yes" : "no";
  if (typeof v === "number") return Number.isInteger(v) ? String(v) : String(Math.round(v * 100) / 100);
  if (v === null || v === undefined) return "";
  return String(v);
}

function ftFill(text, fields) {
  const fs = fields || [];
  return String(text || "").replace(/\{([^{}]+)\}/g, (m, k) => {
    const f = fs.find(x => x.name === k);
    return f ? ftNum(f.value) : m;
  });
}

function ftLines(text, n) {
  return text ? Math.max(1, Math.ceil(String(text).length / n)) : 0;
}

function ftTags(c) {
  const t = [];
  if (c.no_name) t.push("no name yet");
  if (c.card) t.push("added");
  if (c.fixed) t.push("locked");
  if (c.linked === false) t.push("does not run");
  return t;
}

function ftHeadH(c) {
  const tags = ftTags(c).join("  ");
  return 8 + FT_BOX.head * (ftLines(c.title, 22) + (tags ? 1 : 0));
}

function ftSaysH(c) {
  return FT_BOX.line * ftLines(ftFill(c.says, c.fields), FT_BOX.chars) + (c.says ? 10 : 0);
}

function ftHeight(c) {
  return ftHeadH(c) + ftSaysH(c) + (c.exits || []).length * FT_BOX.exit + (c.open ? FT_BOX.open : 0) + FT_BOX.pad;
}

function ftExitY(c, i) {
  return ftHeadH(c) + ftSaysH(c) + i * FT_BOX.exit + FT_BOX.exit / 2;
}

function ftLevels() {
  return (FT.view && FT.view.levels) || [];
}

function ftLevel() {
  const ls = ftLevels();
  return ls.find(l => l.id === FT.level) || ls[0] || null;
}

function ftNodes(lv) {
  const s = lv.start || {};
  const out = [{ id: "start", kind: "start", title: s.label || "Start", says: "", fields: [], linked: true, start: s, exits: [{ name: "", label: "", to: s.to, open: !!s.open, locked: s.locked, edge: s.edge }] }];
  for (const c of lv.cards || []) out.push(c);
  out.push({ id: "end", kind: "end", title: "End", says: "", fields: [], exits: [], linked: true });
  return out;
}

function ftLayout(lv) {
  const nodes = ftNodes(lv), B = FT_BOX;
  const main = nodes.filter(n => n.linked !== false), loose = nodes.filter(n => n.linked === false);
  const inMain = new Set(main.map(n => n.id)), layer = new Map([["start", 0]]);
  for (let i = 0; i < main.length; i++) {
    for (const n of main) {
      if (!layer.has(n.id) || n.id === "end") continue;
      for (const e of n.exits || []) {
        if (!inMain.has(e.to) || e.to === "end" || e.to === "start") continue;
        layer.set(e.to, Math.max(layer.get(e.to) || 0, Math.min(layer.get(n.id) + 1, main.length)));
      }
    }
  }
  let last = 0;
  for (const n of main) {
    if (n.id === "end") continue;
    if (!layer.has(n.id)) layer.set(n.id, 1);
    last = Math.max(last, layer.get(n.id));
  }
  layer.set("end", last + 1);
  const cols = [];
  main.forEach((n, i) => { const k = layer.get(n.id); (cols[k] = cols[k] || []).push({ n, i }); });
  const box = new Map(), want = new Map();
  let bottom = B.top;
  cols.forEach((col, k) => {
    const x = B.left + k * (B.w + B.gap);
    const at = it => { const w = want.get(it.n.id); return w && w.length ? w.reduce((a, b) => a + b, 0) / w.length : null; };
    const items = col.map(it => ({ ...it, y: at(it) }));
    items.sort((a, b) => (a.y === null ? Infinity : a.y) - (b.y === null ? Infinity : b.y) || a.i - b.i);
    let y = B.top;
    for (const it of items) {
      const h = ftHeight(it.n), y0 = Math.max(y, it.y === null ? y : it.y - 15);
      box.set(it.n.id, { x, y: y0, w: B.w, h, node: it.n });
      (it.n.exits || []).forEach((e, j) => { if (e.to) (want.get(e.to) || want.set(e.to, []).get(e.to)).push(y0 + ftExitY(it.n, j)); });
      y = y0 + h + B.row;
      bottom = Math.max(bottom, y0 + h);
    }
  });
  const band = loose.length ? bottom + B.band : null;
  loose.forEach((n, i) => box.set(n.id, { x: B.left + i * (B.w + B.gap), y: band, w: B.w, h: ftHeight(n), node: n }));
  const edges = [];
  for (const n of nodes) {
    const a = box.get(n.id);
    (n.exits || []).forEach((e, j) => {
      const b = e.to && e.to !== "start" ? box.get(e.to) : null;
      if (a && b) edges.push({ from: n.id, exit: e.name, to: e.to, a: [a.x + a.w, a.y + ftExitY(n, j)], b: [b.x, b.y + 15] });
    });
  }
  let w = 0, h = 0;
  for (const r of box.values()) { w = Math.max(w, r.x + r.w); h = Math.max(h, r.y + r.h); }
  return { box, edges, loose: loose.map(n => n.id), band, w: w + B.left, h: h + B.top };
}

function ftCurve(a, b) {
  const d = Math.max(40, Math.abs(b[0] - a[0]) / 2);
  return "M" + a[0] + "," + a[1] + " C" + (a[0] + d) + "," + a[1] + " " + (b[0] - d) + "," + b[1] + " " + b[0] + "," + b[1];
}

function ftHashParams() {
  const p = new URLSearchParams();
  const lv = ftLevel();
  if (FT.level || lv) p.set("level", FT.level || lv.id);
  if (FT.card) p.set("card", FT.card);
  return p.toString();
}

function ftSync(push) {
  if (typeof window === "undefined" || !window.DevTools || !window.DevTools.syncHash) return;
  if (window.DevTools.currentTab() === "actor_mod" && window.DevTools.currentSub() === "fight") window.DevTools.syncHash(!!push);
}

function ftGo(level, card, push) {
  if (level !== FT.level) FT.fit = true;
  FT.level = level || "";
  FT.card = card || "";
  ftRender();
  ftSync(push);
}

function ftBuild() {
  if (FT.ui) return FT.ui;
  const root = document.getElementById("ft-root");
  if (!root) return null;
  const ui = { root, bar: ftEl("div", "ft-bar"), notes: ftEl("div", "ft-notes"), stage: ftEl("div", "ft-stage"), sizer: ftEl("div", "ft-sizer"), canvas: ftEl("div", "ft-canvas"), side: ftEl("aside", "ft-side") };
  const mid = ftEl("div", "ft-mid");
  ui.sizer.append(ui.canvas);
  ui.stage.append(ui.sizer);
  mid.append(ui.stage, ui.side);
  root.replaceChildren(ui.bar, ui.notes, mid);
  root.tabIndex = -1;
  root.addEventListener("keydown", e => { if (e.key === "Escape" && FT.card) ftGo(FT.level, "", true); });
  ui.stage.addEventListener("wheel", e => {
    if (!e.ctrlKey) return;
    e.preventDefault();
    ftZoom(FT.zoom * (e.deltaY < 0 ? 1.1 : 1 / 1.1));
  }, { passive: false });
  ui.stage.addEventListener("pointerdown", e => ftPan(e));
  if (typeof ResizeObserver !== "undefined") new ResizeObserver(() => {
    const lv = FT.fit && ftLevel();
    if (lv && ui.stage.clientWidth && ftFitZoom(ftLayout(lv)) !== FT.zoom) { ftDrawCanvas(); ftDrawBar(); }
  }).observe(ui.stage);
  FT.ui = ui;
  return ui;
}

function ftPan(e) {
  const ui = FT.ui, t = e.target;
  if (!ui || (t !== ui.stage && t !== ui.sizer && t !== ui.canvas && !(t && t.namespaceURI === FT_SVG))) return;
  const x0 = e.clientX, y0 = e.clientY, l0 = ui.stage.scrollLeft, t0 = ui.stage.scrollTop;
  let moved = false;
  const mv = m => {
    if (Math.abs(m.clientX - x0) + Math.abs(m.clientY - y0) > 4) moved = true;
    ui.stage.scrollLeft = l0 - (m.clientX - x0);
    ui.stage.scrollTop = t0 - (m.clientY - y0);
  };
  const up = () => {
    removeEventListener("pointermove", mv);
    removeEventListener("pointerup", up);
    removeEventListener("pointercancel", up);
    if (!moved && FT.card) ftGo(FT.level, "", true);
  };
  addEventListener("pointermove", mv);
  addEventListener("pointerup", up);
  addEventListener("pointercancel", up);
}

function ftZoom(z) {
  FT.zoom = Math.min(2, Math.max(0.3, z));
  FT.fit = false;
  ftDrawCanvas();
  ftDrawBar();
}

function ftFitZoom(lay) {
  const s = FT.ui && FT.ui.stage;
  const w = s && s.clientWidth, h = s && s.clientHeight;
  if (!w || !h) return 1;
  return Math.min(1, Math.max(0.5, Math.min((w - 20) / lay.w, (h - 20) / lay.h)));
}

function ftDrawBar() {
  const ui = FT.ui, lv = ftLevel(), ls = ftLevels();
  ui.bar.replaceChildren();
  ui.bar.append(ftEl("b", "ft-who", (FT.view && FT.view.enemy_name) || ""));
  const crumb = ftEl("nav", "ft-crumb");
  const first = ls[0];
  if (first) {
    const b = ftEl("button", lv === first ? "on" : "", first.title);
    b.addEventListener("click", () => ftGo(first.id, "", true));
    crumb.append(b);
  }
  if (lv && lv !== first) crumb.append(ftEl("span", "soft", " › "), ftEl("button", "on", lv.title));
  ui.bar.append(crumb, ftEl("span", "ft-sp"));
  if (!lv) return;
  const out = ftEl("button", "", "−"), inn = ftEl("button", "", "+"), fit = ftEl("button", FT.fit ? "on" : "", "Fit");
  out.title = "Zoom out (or Ctrl + mouse wheel)";
  inn.title = "Zoom in (or Ctrl + mouse wheel)";
  fit.title = "Fit the whole level in view";
  out.addEventListener("click", () => ftZoom(FT.zoom / 1.2));
  inn.addEventListener("click", () => ftZoom(FT.zoom * 1.2));
  fit.addEventListener("click", () => { FT.fit = true; ftDrawCanvas(); ftDrawBar(); });
  ui.bar.append(ftEl("span", "soft", "Zoom " + Math.round(FT.zoom * 100) + "%"), out, inn, fit);
}

function ftDrawNotes() {
  const ui = FT.ui, v = FT.view || {};
  ui.notes.replaceChildren(ftEl("div", "ft-ro", "Read only for now: this shows his fight as it will be built. Editing comes next."));
  if (FT.error) ui.notes.append(ftEl("div", "ft-bad", "The fight could not be read: " + FT.error));
  const r = v.refusal;
  if (r) {
    const at = typeof r.change === "number" ? " (change " + (r.change + 1) + ")" : "";
    ui.notes.append(ftEl("div", "ft-bad", "Refused" + at + ": " + (r.text || r.kind || "")));
  }
  if (v.swing_error) ui.notes.append(ftEl("div", "ft-bad", "The inside of his swing could not be shown: " + v.swing_error));
  for (const n of v.notes || []) {
    const at = typeof n.change === "number" ? "Note on change " + (n.change + 1) + ": " : "Note: ";
    ui.notes.append(ftEl("div", "ft-note", at + (n.text || "")));
  }
}

function ftKind(k) {
  return "ft-k-" + String(k || "other").replace(/[^a-z_]/g, "");
}

function ftCardEl(c, r) {
  const d = ftEl("div", "ft-card " + ftKind(c.kind) + (FT.card === c.id ? " ft-on" : "") + (c.linked === false ? " ft-loose" : ""));
  d.dataset.id = c.id;
  Object.assign(d.style, { left: r.x + "px", top: r.y + "px", width: r.w + "px", height: r.h + "px" });
  const head = ftEl("div", "ft-head");
  head.style.height = ftHeadH(c) + "px";
  head.append(ftEl("div", "ft-title", c.title));
  const tags = ftTags(c);
  if (tags.length) {
    const t = ftEl("div", "ft-tags");
    for (const x of tags) t.append(ftEl("span", "ft-tag", x));
    head.append(t);
  }
  d.append(head);
  if (c.says) {
    const p = ftEl("div", "ft-says", ftFill(c.says, c.fields));
    p.style.height = ftSaysH(c) + "px";
    d.append(p);
  }
  if (c.id !== "start") d.append(ftEl("span", "ft-pin ft-in"));
  for (const e of c.exits || []) {
    const row = ftEl("div", "ft-exit", e.label);
    row.style.height = FT_BOX.exit + "px";
    row.append(ftEl("span", "ft-pin ft-out" + (e.open || !e.to ? " ft-open" : "") + (e.locked ? " ft-fixed" : "")));
    if (e.locked) row.title = e.locked;
    d.append(row);
  }
  if (c.open) {
    const lv = ftLevels().find(l => l.id === c.open);
    const b = ftEl("button", "ft-openbtn", "Inside: " + (lv ? lv.title : c.open) + " ›");
    b.disabled = !lv;
    b.addEventListener("click", e => { e.stopPropagation(); ftGo(c.open, "", true); });
    d.append(b);
  }
  if (c.id !== "end") {
    d.tabIndex = 0;
    d.addEventListener("click", () => ftGo(FT.level, c.id, true));
    d.addEventListener("keydown", e => { if (e.key === "Enter") ftGo(FT.level, c.id, true); });
    if (c.open) d.addEventListener("dblclick", () => ftGo(c.open, "", true));
  }
  return d;
}

function ftDrawCanvas() {
  const ui = FT.ui, lv = ftLevel();
  ui.canvas.replaceChildren();
  if (!lv) {
    ui.sizer.style.width = ui.sizer.style.height = "0px";
    return;
  }
  const lay = ftLayout(lv);
  if (FT.fit) FT.zoom = ftFitZoom(lay);
  Object.assign(ui.canvas.style, { width: lay.w + "px", height: lay.h + "px", transform: "scale(" + FT.zoom + ")" });
  Object.assign(ui.sizer.style, { width: Math.ceil(lay.w * FT.zoom) + "px", height: Math.ceil(lay.h * FT.zoom) + "px" });
  const svg = document.createElementNS(FT_SVG, "svg");
  svg.setAttribute("class", "ft-wires");
  svg.setAttribute("width", String(lay.w));
  svg.setAttribute("height", String(lay.h));
  for (const e of lay.edges) {
    const p = document.createElementNS(FT_SVG, "path");
    p.setAttribute("d", ftCurve(e.a, e.b));
    p.setAttribute("class", "ft-wire" + (FT.card && (e.from === FT.card || e.to === FT.card) ? " ft-on" : ""));
    svg.append(p);
  }
  ui.canvas.append(svg);
  if (lay.band !== null) {
    const t = ftEl("div", "ft-band", "Nothing leads to these cards, so they do not run:");
    Object.assign(t.style, { left: FT_BOX.left + "px", top: (lay.band - 30) + "px" });
    ui.canvas.append(t);
  }
  for (const r of lay.box.values()) ui.canvas.append(ftCardEl(r.node, r));
}

function ftRow(name, value, tags) {
  const r = ftEl("div", "ft-row");
  r.append(ftEl("span", "ft-k", name));
  for (const t of tags || []) r.append(t);
  r.append(ftEl("span", "ft-v", value));
  return r;
}

function ftUntried() {
  const t = ftEl("span", "ft-untried", "not tried");
  t.title = "Nobody has seen this value change anything in the game yet";
  return t;
}

function ftFold(title, rows) {
  const d = ftEl("details", "ft-fold");
  d.append(ftEl("summary", "", title));
  for (const [k, v] of rows) d.append(ftRow(k, v));
  return d;
}

function ftNode(n) {
  if (!n) return "";
  if (typeof n === "string") return n;
  return [n.class, n.guid].filter(Boolean).join(" ");
}

function ftField(f) {
  const s = ftEl("div", "ft-field");
  s.append(ftRow(f.name + (f.unit ? " (" + f.unit + ")" : ""), ftNum(f.value), f.not_tried ? [ftUntried()] : []));
  if (f.read_only) s.append(ftEl("div", "ft-why", "Read only: " + f.read_only));
  if (f.fixed) s.append(ftEl("div", "ft-why", "Fixed: " + f.fixed));
  if (f.choices && f.choices.length) s.append(ftEl("div", "ft-why", "One of: " + f.choices.map(ftNum).join(", ")));
  if (f.note) s.append(ftEl("div", "ft-why", f.note));
  return s;
}

function ftSideCard(s, c, lv) {
  const head = ftEl("h2", "", c.title);
  for (const t of ftTags(c)) head.append(ftEl("span", "ft-tag", t));
  s.append(head);
  if (c.says) s.append(ftEl("div", "soft", ftFill(c.says, c.fields)));
  if (c.linked === false) s.append(ftEl("div", "ft-why", "Nothing leads to this card, so it does not run."));
  if (c.open) {
    const to = ftLevels().find(l => l.id === c.open);
    if (to) {
      const b = ftEl("button", "ft-go", "Open: " + to.title);
      b.addEventListener("click", () => ftGo(c.open, "", true));
      s.append(b);
    }
  }
  if (c.fields && c.fields.length) {
    s.append(ftEl("h4", "", "Values"));
    for (const f of c.fields) s.append(ftField(f));
  }
  if (c.exits && c.exits.length) {
    s.append(ftEl("h4", "", "Exits"));
    const by = new Map(ftNodes(lv).map(n => [n.id, n]));
    for (const e of c.exits) {
      const to = e.to ? by.get(e.to) : null;
      s.append(ftRow(e.label || "next", to ? "→ " + to.title : "not linked"));
      if (e.locked) s.append(ftEl("div", "ft-why", e.locked));
    }
  }
  const locked = c.fixed || (c.start && c.start.locked);
  if (locked) s.append(ftEl("h4", "", "Locked"), ftEl("div", "ft-why", locked));
  if (c.remove) s.append(ftEl("h4", "", "Can it be taken out?"), ftEl("div", "ft-why", c.remove.ok ? "Yes." : "No. " + (c.remove.reason || "")));
  const rows = [];
  if (c.game_name) rows.push(["Game's name", c.game_name]);
  if (c.node) rows.push(["Node", ftNode(c.node)]);
  if (c.nodes && c.nodes.length) rows.push(["Node numbers", c.nodes.join(", ")]);
  if (c.card) rows.push(["Made from", c.card]);
  for (const e of c.exits || []) if (e.edge) rows.push(["Exit " + (e.label || "next"), e.edge.from ? e.edge.from : ftNode(e.edge.node) + " " + (e.edge.exit || "")]);
  for (const f of c.fields || []) if (f.set) rows.push([f.name + " is", ftNode(f.set.node) + " " + (f.set.value || "")]);
  if (rows.length) s.append(ftFold("What the game runs here", rows));
}

function ftSideEnemy(s, lv) {
  const v = FT.view || {}, ev = v.enemy_values || {};
  s.append(ftEl("h2", "", v.enemy_name || ""));
  s.append(ftEl("div", "soft", "His own values. Click a card to see its values."));
  const groups = new Map();
  for (const x of ev.values || []) (groups.get(x.group) || groups.set(x.group, []).get(x.group)).push(["v", x]);
  for (const x of ev.later || []) (groups.get(x.group) || groups.set(x.group, []).get(x.group)).push(["l", x]);
  for (const [g, xs] of groups) {
    s.append(ftEl("h4", "", g));
    for (const [k, x] of xs) {
      if (k === "l") {
        s.append(ftRow(x.name, "", []), ftEl("div", "ft-why", "Read only: " + x.read_only));
        continue;
      }
      const unit = !x.unit ? "" : x.unit.startsWith("°") ? x.unit : " " + x.unit;
      s.append(ftRow(x.name, ftNum(x.value) + unit, x.not_tried ? [ftUntried()] : []));
      if (x.changed) s.append(ftEl("div", "ft-why", "The game's own: " + ftNum(x.base) + unit));
    }
  }
  const rows = (ev.values || []).filter(x => x.set).map(x => [x.name, x.set.file + " " + x.set.path]);
  if (lv && lv.graph) rows.unshift(["This level's graph", lv.graph]);
  if (rows.length) s.append(ftFold("Where these live in the game's files", rows));
  const fold = (lv && lv.folded) || [];
  if (fold.length) {
    const d = ftEl("details", "ft-fold");
    d.append(ftEl("summary", "", "Parts of this level not drawn as cards (" + fold.length + ")"));
    for (const f of fold) {
      const r = ftRow(f.name, f.count > 1 ? f.count + " nodes" : "1 node", f.no_name ? [ftEl("span", "ft-tag", "no name yet")] : []);
      d.append(r);
      if (f.says) d.append(ftEl("div", "ft-why", f.says));
      d.append(ftEl("div", "ft-why", f.class + ": " + (f.nodes || []).join(", ")));
    }
    s.append(d);
  }
}

function ftDrawSide() {
  const ui = FT.ui, lv = ftLevel(), s = ui.side, v = FT.view || {};
  s.replaceChildren();
  const c = lv && FT.card ? ftNodes(lv).find(n => n.id === FT.card && n.id !== "end") : null;
  if (c) ftSideCard(s, c, lv);
  else if (FT.view) ftSideEnemy(s, lv);
  const ch = v.changes || [];
  s.append(ftEl("h4", "", "Changes from the game's own (" + ch.length + ")"));
  const ol = ftEl("ol", "ft-changes");
  for (const t of ch) ol.append(ftEl("li", "", t));
  s.append(ol);
}

function ftRender() {
  const ui = ftBuild();
  if (!ui) return;
  const lv = ftLevel();
  if (lv && FT.card && !ftNodes(lv).some(n => n.id === FT.card && n.id !== "end")) FT.card = "";
  ftDrawNotes();
  ftDrawCanvas();
  ftDrawBar();
  ftDrawSide();
}

async function ftLoad() {
  FT.error = "";
  try {
    const r = await fetch("/api/fight/view?enemy=" + encodeURIComponent(FT.enemy));
    let j = null;
    try { j = await r.json(); } catch { j = null; }
    if (j && j.view) FT.view = j.view;
    else if (j && j.refusal) FT.view = { levels: [], refusal: j.refusal, notes: [], changes: [] };
    else FT.error = (j && j.error) || "the viewer answered " + r.status;
  } catch (e) {
    FT.error = String((e && e.message) || e);
  }
  FT.loaded = true;
  ftRender();
}

function ftOpen() {
  ftBuild();
  if (!FT.loaded) {
    if (!FT.loading) FT.loading = ftLoad().finally(() => { FT.loading = null; });
    ftRender();
    return FT.loading;
  }
  ftRender();
  return Promise.resolve();
}

function ftApplyHash(params) {
  const p = params instanceof URLSearchParams ? params : new URLSearchParams(String(params || ""));
  const level = p.get("level") || "";
  if (level !== FT.level) FT.fit = true;
  FT.level = level;
  FT.card = p.get("card") || "";
  return ftOpen();
}

if (typeof window !== "undefined") {
  window.FightStudio = { open: ftOpen, applyHash: ftApplyHash, getHashParams: ftHashParams };
}
