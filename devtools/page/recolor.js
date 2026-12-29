"use strict";

const RC_LEGACY_KEY = "ootrr.recolor.presets";
const RC_PRESETS_URL = "/api/recolor/presets";
const RC_PRESETS_FILE = "recolor_presets.json";
const RC_NAME_MAX = 128;
const RC_DEBOUNCE_MS = 150;
const RC_SETTLE_MS = 500;
const RC_LIVE_BTNS = ["rc-spawn-btn", "rc-nearby-btn", "rc-target-btn", "rc-noon-btn"];
const RC_ACTOR_BTNS = ["rc-freeze-btn", "rc-refresh-btn", "rc-reset-btn"];

const RC = {
  loaded: false,
  bar: null,
  picker: null,
  live: null,
  file: null,
  kindsLoading: false,
  kinds: [],
  kindNames: {},
  selectedKind: "",
  nearby: [],
  scanned: false,
  key: "",
  doc: null,
  diffDoc: null,
  selectedMat: "*",
  showAll: false,
  search: "",
  uniformScale: true,
  timers: {},
  pendingSets: {},
  setSending: false,
  editGen: 0,
  loadGen: 0,
  lastPid: null,
  barPid: undefined,
  presets: {},
  presetsPath: "",
  presetsEditable: false,
  presetsLoaded: false,
  presetsLoading: null,
  presetName: ""
};

const rcById = id => (typeof document !== "undefined" ? document.getElementById(id) : null);
const rcMk = (...a) => window.StudioLive.mk(...a);
const rcHas = (map, name) => Object.prototype.hasOwnProperty.call(map || {}, name);

function rcShow(id, on) {
  const el = rcById(id);
  if (el) el.style.display = on ? "" : "none";
}

function rcText(id, text) {
  const el = rcById(id);
  if (el) el.textContent = text;
}

function rcRound4(x) {
  const n = Number(x);
  if (!Number.isFinite(n)) return 0;
  const r = Math.round(n * 10000) / 10000;
  return r === 0 ? 0 : r;
}

function rcNiceName(file, namesMap) {
  if (!file) return "";
  const m = namesMap || RC.kindNames || {};
  const n = m[file];
  return n && n !== file ? `${n} (${file})` : file;
}

function rcParseHash(params) {
  const p = params instanceof URLSearchParams ? params : new URLSearchParams(String(params || ""));
  const rawKind = (p.get("kind") || "").trim();
  const kind = /^[A-Za-z0-9_]{1,80}$/.test(rawKind) ? rawKind : "";
  return { kind };
}

function rcGetHashParams() {
  const p = new URLSearchParams();
  if (RC.selectedKind) p.set("kind", RC.selectedKind);
  return p.toString();
}

function rcSyncHash(push) {
  if (typeof window !== "undefined" && window.DevTools && window.DevTools.currentTab() === "actor_mod" && window.DevTools.currentSub && window.DevTools.currentSub() === "color") {
    window.DevTools.syncHash(!!push);
  }
}

function rcRustLiteral(v) {
  if (Array.isArray(v)) return "[" + v.map(x => `${Number(x).toFixed(4)}f32`).join(", ") + "]";
  return `${Number(v).toFixed(4)}f32`;
}

function rcRustSnippet(diffDoc) {
  const d = diffDoc || {};
  const lines = [];
  if (Array.isArray(d.scale) && d.scale.length === 3) {
    lines.push(`const SCALE: [f32; 3] = ${rcRustLiteral(d.scale)};`);
  }
  if (Array.isArray(d.extra_color) && d.extra_color.length === 4) {
    lines.push(`const EXTRA_COLOR: [f32; 4] = ${rcRustLiteral(d.extra_color)};`);
  }
  const entries = [];
  for (const [mat, params] of Object.entries(d.materials || {})) {
    for (const [param, val] of Object.entries(params || {})) {
      const slice = Array.isArray(val) ? val : [val];
      entries.push(`    ("${mat}", "${param}", &${rcRustLiteral(slice)})`);
    }
  }
  if (entries.length) {
    lines.push("const SHADER_PARAMS: &[(&str, &str, &[f32])] = &[");
    lines.push(entries.join(",\n"));
    lines.push("];");
  }
  return lines.join("\n");
}

function rcPresetCalls(key, diffDoc) {
  const d = diffDoc || {};
  const calls = [{ op: "reset", key }];
  if (Array.isArray(d.scale) && d.scale.length) {
    calls.push({ op: "set", key, param: "scale", value: d.scale.slice() });
  }
  if (Array.isArray(d.extra_color) && d.extra_color.length) {
    calls.push({ op: "set", key, param: "extra_color", value: d.extra_color.slice() });
  }
  for (const [mat, params] of Object.entries(d.materials || {})) {
    for (const [param, val] of Object.entries(params || {})) {
      calls.push({ op: "set", key, material: mat, param, value: Array.isArray(val) ? val.slice() : val });
    }
  }
  return calls;
}

function rcNums(v, min, max) {
  return Array.isArray(v) && v.length >= min && v.length <= max && v.every(n => typeof n === "number" && Number.isFinite(n));
}

function rcTrimPreset(raw) {
  const d = raw && typeof raw === "object" ? raw : {};
  const out = {};
  if (typeof d.file === "string") out.file = d.file;
  if (rcNums(d.scale, 3, 3)) out.scale = d.scale.slice();
  if (rcNums([d.scale], 1, 1)) out.scale = [d.scale, d.scale, d.scale];
  if (rcNums(d.extra_color, 4, 4)) out.extra_color = d.extra_color.slice();
  const mats = {};
  for (const [mat, params] of Object.entries(d.materials && typeof d.materials === "object" ? d.materials : {})) {
    const kept = Object.entries(params && typeof params === "object" ? params : {}).filter(([, v]) => rcNums(v, 1, 4) || rcNums([v], 1, 1));
    if (kept.length) mats[mat] = Object.fromEntries(kept);
  }
  if (Object.keys(mats).length) out.materials = mats;
  return out;
}

function rcLookKey(preset) {
  const p = rcTrimPreset(preset);
  const round = v => (Array.isArray(v) ? v.map(rcRound4) : rcRound4(v));
  const mats = Object.entries(p.materials || {}).flatMap(([m, ps]) => Object.entries(ps).map(([n, v]) => [m, n, round(v)]));
  mats.sort((a, b) => a[0].localeCompare(b[0]) || a[1].localeCompare(b[1]));
  return JSON.stringify([p.scale ? round(p.scale) : null, p.extra_color ? round(p.extra_color) : null, mats]);
}

function rcCleanName(name) {
  return Array.from(String(name || "")).filter(c => c >= " " && !(c >= "\u007f" && c <= "\u009f")).slice(0, RC_NAME_MAX).join("").trim();
}

function rcMergeLegacy(saved, legacy) {
  const presets = { ...saved };
  const added = [];
  for (const [raw, preset] of Object.entries(legacy)) {
    if (!preset || typeof preset !== "object" || Array.isArray(preset)) continue;
    const base = rcCleanName(raw) || "Imported";
    const trimmed = rcTrimPreset(preset);
    const same = p => (p.file || "") === (trimmed.file || "") && rcLookKey(p) === rcLookKey(trimmed);
    let name = base;
    for (let n = 1; rcHas(presets, name) && !same(presets[name]); n++) {
      const tail = n === 1 ? " (browser)" : ` (browser ${n})`;
      name = Array.from(base).slice(0, RC_NAME_MAX - tail.length).join("") + tail;
    }
    if (rcHas(presets, name)) continue;
    presets[name] = trimmed;
    added.push(name);
  }
  return { presets, added };
}

function rcReadLegacy(storage) {
  try {
    const doc = JSON.parse(storage.getItem(RC_LEGACY_KEY) || "null");
    return doc && typeof doc === "object" && !Array.isArray(doc) ? doc : null;
  } catch {
    return null;
  }
}

async function rcTry(status, label, fn, btn) {
  try {
    return status ? await status.run(label, fn, btn) : await fn();
  } catch {
    return null;
  }
}

function rcSay(status, text, cls) {
  if (status) status.set(text, cls);
}

async function rcGame(body) {
  const res = await window.StudioLive.gameCall(body);
  if (res.ok === false) throw new Error(window.StudioLive.errText(res, `${body.op} failed`));
  return res;
}

function rcTakePresets(res) {
  RC.presets = res.presets && typeof res.presets === "object" ? res.presets : {};
  RC.presetsPath = String(res.path || "");
  RC.presetsEditable = !!res.editable;
  RC.presetsLoaded = true;
  if (!rcHas(RC.presets, RC.presetName)) RC.presetName = "";
  if (!RC.presetName) rcChoosePreset(RC.selectedKind);
  if (RC.picker) RC.picker.refresh();
  rcRenderPresets();
  rcRenderOffer();
}

async function rcImportLegacy() {
  const storage = typeof localStorage !== "undefined" ? localStorage : null;
  const legacy = storage && RC.presetsEditable ? rcReadLegacy(storage) : null;
  if (!legacy) return;
  const { presets, added } = rcMergeLegacy(RC.presets, legacy);
  if (added.length) {
    const res = await rcTry(RC.file, `Import ${added.length} browser preset${added.length === 1 ? "" : "s"} into ${RC_PRESETS_FILE}`, () => window.StudioLive.api(RC_PRESETS_URL, { presets }));
    if (!res) return;
    rcTakePresets(res);
  }
  storage.removeItem(RC_LEGACY_KEY);
}

function rcLoadPresets() {
  if (!RC.presetsLoading) {
    RC.presetsLoading = (async () => {
      try {
        rcTakePresets(await window.StudioLive.api(RC_PRESETS_URL));
        await rcImportLegacy();
      } catch (e) {
        rcSay(RC.file, `could not read ${RC_PRESETS_FILE}: ${e.message || e}`, "bad");
      } finally {
        RC.presetsLoading = null;
      }
    })();
  }
  return RC.presetsLoading;
}

async function rcWritePresets(label, change, btn) {
  await RC.presetsLoading;
  return rcTry(RC.file, label, async () => {
    const now = await window.StudioLive.api(RC_PRESETS_URL);
    const presets = { ...now.presets };
    change(presets);
    rcTakePresets(await window.StudioLive.api(RC_PRESETS_URL, { presets }));
    return true;
  }, btn);
}

function rcPresetsFor(kind) {
  return Object.keys(RC.presets).filter(n => RC.presets[n].file === kind).sort();
}

function rcChoosePreset(kind) {
  const cur = RC.presets[RC.presetName];
  if (cur && cur.file === kind) return;
  RC.presetName = (kind && rcPresetsFor(kind)[0]) || "";
}

function rcPresetState() {
  const saved = rcHas(RC.presets, RC.presetName) ? RC.presets[RC.presetName] : null;
  if (!RC.diffDoc) return saved ? "saved" : "";
  const live = rcLookKey(RC.diffDoc);
  if (saved) return live === rcLookKey(saved) ? "saved" : "dirty";
  return live === rcLookKey({}) ? "" : "dirty";
}

function rcRenderDirty() {
  const state = rcPresetState();
  const badge = rcById("rc-preset-dirty");
  if (badge) {
    badge.hidden = !state;
    badge.className = "sl-badge " + state;
    badge.textContent = state === "dirty" ? "Unsaved" : "Saved";
    badge.title = state === "dirty" ? `The live look is not in ${RC_PRESETS_FILE} yet.` : `This preset is in ${RC_PRESETS_FILE}.`;
  }
  const mark = rcById("rc-live-mark");
  if (mark) {
    const changed = !!RC.diffDoc && rcLookKey(RC.diffDoc) !== rcLookKey({});
    mark.hidden = !RC.diffDoc;
    mark.className = "sl-badge " + (changed ? "dirty" : "vanilla");
    mark.textContent = changed ? "Live look is modified" : "Live look is vanilla";
  }
  rcText("rc-diff-pre", RC.diffDoc ? JSON.stringify(rcTrimPreset(RC.diffDoc), null, 2) : "No live actor loaded.");
}

function rcRenderPresets() {
  const sel = rcById("rc-preset-sel");
  if (sel) {
    const own = rcPresetsFor(RC.selectedKind);
    const rest = Object.keys(RC.presets).filter(n => !own.includes(n)).sort();
    const options = names => names.map(n => rcMk("option", { value: n, text: n }));
    sel.replaceChildren(
      rcMk("option", { value: "", text: "Saved presets..." }),
      ...(own.length ? [rcMk("optgroup", { label: "This enemy" }, ...options(own))] : []),
      ...(rest.length ? [rcMk("optgroup", { label: "Other enemies" }, ...options(rest))] : [])
    );
    sel.value = RC.presetName;
  }
  rcText("rc-preset-path", RC.presetsPath || RC_PRESETS_FILE);
  rcText("rc-preset-pre", RC.presetName ? JSON.stringify(RC.presets[RC.presetName], null, 2) : "No saved preset picked.");
  rcRenderDirty();
  rcApplyGate();
}

function rcApplyGate() {
  const st = window.StudioLive.state();
  const why = st && !st.connected ? st.why : "";
  const gate = (id, reason) => {
    const b = rcById(id);
    if (!b) return;
    b.disabled = !!reason;
    b.title = reason;
  };
  const noActor = RC.key ? "" : "Load a live actor first.";
  const noFile = RC.presetsEditable ? "" : `No Data path is set, so ${RC_PRESETS_FILE} cannot be written.`;
  const noPreset = RC.presetName ? "" : "Pick a saved preset first.";
  for (const id of RC_LIVE_BTNS) gate(id, why);
  for (const id of RC_ACTOR_BTNS) gate(id, why || noActor);
  gate("rc-preset-load", why || noActor || noPreset);
  gate("rc-preset-save", noFile || noActor);
  gate("rc-preset-del", noFile || noPreset);
  gate("rc-offer-spawn", why);
}

function rcRenderOffer() {
  const box = rcById("rc-offer");
  if (!box) return;
  const kind = RC.selectedKind;
  box.hidden = !kind || !!(RC.doc && RC.doc.file === kind);
  if (box.hidden) {
    box.replaceChildren();
    return;
  }
  const own = rcPresetsFor(kind);
  const name = RC.kindNames[kind] || kind;
  const where = RC.scanned ? " is not loaded from the live scene. " : " has not been looked for in the live scene. ";
  const saved = own.length ? `Showing its saved preset${own.length === 1 ? "" : "s"}: ${own.join(", ")}. ` : "It has no saved preset. ";
  const btn = rcMk("button", { id: "rc-offer-spawn", type: "button", className: "warpbtn", text: "Spawn " + name });
  btn.addEventListener("click", () => rcSpawnAndFreeze(btn));
  box.replaceChildren(rcMk("span", { text: name + where + saved }), btn);
  rcApplyGate();
}

function rcOnLive(st) {
  if (RC.bar) RC.bar.update(st);
  if (st.pid && RC.lastPid && st.pid !== RC.lastPid) {
    RC.nearby = [];
    RC.scanned = false;
    if (RC.picker) RC.picker.setNearby([]);
    rcDropActor();
  }
  if (st.pid) RC.lastPid = st.pid;
  const moved = RC.barPid !== undefined && RC.barPid !== st.pid;
  RC.barPid = st.pid;
  rcApplyGate();
  if (moved) window.StudioLive.refreshGames();
}

async function rcLoadKinds() {
  if (RC.kindsLoading || RC.kinds.length) return;
  RC.kindsLoading = true;
  try {
    const [res, metas] = await Promise.all([window.StudioLive.api("/api/enemies/kinds"), window.EnemyPicker.loadMeta()]);
    RC.kinds = window.EnemyPicker.joinRows(res.kinds, metas);
    RC.kindNames = Object.fromEntries(RC.kinds.map(k => [k.enemy, String(k.name)]));
    if (RC.picker) RC.picker.setRows(RC.kinds);
    rcRenderOffer();
    rcRenderBadge();
    if (!RC.kinds.length) rcSay(RC.live, "the enemy file lists no enemies, so type an actor name to spawn one", "bad");
  } catch (e) {
    rcSay(RC.live, "could not load enemy kinds: " + (e.message || e), "bad");
  } finally {
    RC.kindsLoading = false;
  }
}

function rcRenderBadge() {
  rcText("rc-actor-badge", RC.doc ? `${rcNiceName(RC.doc.file)} [${RC.doc.key}]` : "no live actor loaded");
}

function rcSchedule(id, fn, ms = RC_DEBOUNCE_MS) {
  clearTimeout(RC.timers[id]);
  RC.timers[id] = setTimeout(fn, ms);
}

function rcEdit(slot, material, param, value) {
  const key = RC.key;
  if (!key) return;
  RC.editGen += 1;
  rcSchedule(slot, () => rcQueueSet(key, material, param, value));
}

function rcDropEdits(param) {
  for (const slot of Object.keys(RC.timers)) {
    if (!param || slot === "p:" + param) clearTimeout(RC.timers[slot]);
  }
  for (const slot of Object.keys(RC.pendingSets)) {
    if (!param || RC.pendingSets[slot].param === param) delete RC.pendingSets[slot];
  }
}

function rcQueueSet(key, material, param, value) {
  if (!key) return;
  clearTimeout(RC.timers.diff);
  RC.pendingSets[`${key}::${material || ""}::${param}`] = { key, material: material || "", param, value };
  rcFlushSets();
}

async function rcFlushSets() {
  if (RC.setSending) return;
  RC.setSending = true;
  try {
    for (let slot = Object.keys(RC.pendingSets)[0]; slot; slot = Object.keys(RC.pendingSets)[0]) {
      const { key, material, param, value } = RC.pendingSets[slot];
      delete RC.pendingSets[slot];
      const body = { op: "set", key, param, value };
      if (material) body.material = material;
      const res = await rcTry(RC.live, "Set " + param, () => rcGame(body));
      if (res) rcSchedule("diff", () => rcTry(null, "", rcRefreshDiff), 180);
    }
  } finally {
    RC.setSending = false;
  }
}

async function rcRefreshDiff() {
  const key = RC.key;
  if (!key) return;
  const d = await rcGame({ op: "diff", key });
  if (key !== RC.key) return;
  RC.diffDoc = d;
  rcRenderDirty();
}

async function rcReadActor(key) {
  const gen = ++RC.loadGen;
  const doc = await rcGame({ op: "get", key });
  if (gen !== RC.loadGen) return;
  rcApplyActorDoc(doc);
  await rcRefreshDiff();
}

function rcLoadActor(key) {
  if (!key) return Promise.resolve(null);
  return rcTry(RC.live, `Load ${key}`, () => rcReadActor(key));
}

async function rcSettle() {
  const key = RC.key;
  const gen = RC.editGen;
  const doc = key && await rcTry(null, "", () => rcGame({ op: "get", key }));
  if (!doc || key !== RC.key || gen !== RC.editGen) return;
  const at = document.activeElement;
  const tile = at && at.closest ? at.closest(".rc-tile") : null;
  const param = tile && tile.dataset.param;
  const nth = param ? Array.from(tile.querySelectorAll("input")).indexOf(at) : -1;
  RC.doc = doc;
  rcRenderActor();
  if (nth < 0) return;
  const next = Array.from(rcById("rc-params-grid").children).find(t => t.dataset.param === param);
  const input = next && next.querySelectorAll("input")[nth];
  if (input) input.focus();
}

function rcSelectKind(kind) {
  RC.selectedKind = kind || "";
  const typed = rcById("rc-custom-kind");
  if (typed) typed.value = "";
  if (RC.picker) RC.picker.setSelected(RC.selectedKind, RC.doc && RC.doc.file === kind ? RC.key : "");
  rcChoosePreset(RC.selectedKind);
  rcRenderPresets();
  rcRenderOffer();
}

function rcDropActor() {
  RC.loadGen += 1;
  RC.key = "";
  RC.doc = null;
  RC.diffDoc = null;
  for (const id of ["rc-actor-card", "rc-mat-card"]) rcShow(id, false);
  rcRenderBadge();
  rcRenderDirty();
  rcRenderOffer();
  rcApplyGate();
}

function rcPickEnemy(row, near) {
  rcDropActor();
  rcSelectKind(row.enemy);
  rcSyncHash(false);
  const hit = near || RC.nearby.find(n => n.entry.enemy === row.enemy);
  return hit && hit.key ? rcLoadActor(hit.key) : Promise.resolve(null);
}

function rcApplyActorDoc(doc) {
  const other = !!doc.key && doc.key !== RC.key;
  RC.key = doc.key || RC.key;
  RC.doc = doc;
  if (other) {
    RC.diffDoc = null;
    if (doc.file) rcSelectKind(doc.file);
  }
  rcRenderBadge();
  for (const id of ["rc-actor-card", "rc-mat-card"]) rcShow(id, true);
  rcRenderActor();
  rcRenderOffer();
  rcApplyGate();
  if (other) window.SkinCard?.follow?.(doc.file);
}

function rcVecText(v) {
  return Array.isArray(v) ? "[" + v.map(x => (Number(x) || 0).toFixed(2)).join(", ") + "]" : "unknown";
}

function rcRenderSides(prefix, vanilla, live, changed) {
  rcText(prefix + "-vanilla", rcVecText(vanilla || (changed ? null : live)));
  rcText(prefix + "-sub", rcVecText(live));
  const mark = rcById(prefix + "-mark");
  if (mark) mark.hidden = !changed;
}

function rcRenderActor() {
  const d = RC.doc;
  if (!d) return;
  const fb = rcById("rc-freeze-btn");
  if (fb) {
    fb.textContent = d.frozen ? "Frozen (click to Live)" : "Live (click to Freeze)";
    fb.className = d.frozen ? "on" : "";
  }

  const ec = Array.isArray(d.extra_color) ? d.extra_color.map(v => Number(v) || 0) : [0, 0, 0, 0];
  const ecMax = Math.max(1, ec[0], ec[1], ec[2]);
  const ecPick = rcById("rc-ec-pick");
  const ecAlpha = rcById("rc-ec-alpha");
  const ecBoost = rcById("rc-ec-boost");
  const ecBox = rcById("rc-ec-box");
  if (ecPick) ecPick.value = window.MaterialParams.vecToHex(ec);
  if (ecAlpha) ecAlpha.value = ec[3];
  rcText("rc-ec-alpha-val", ec[3].toFixed(2));
  if (ecBoost) ecBoost.value = ecMax;
  rcText("rc-ec-boost-val", ecMax.toFixed(2) + "x");
  rcRenderSides("rc-ec", d.vanilla_extra_color, ec, d.extra_color_changed);
  if (ecBox) ecBox.className = "rc-tile" + (d.extra_color_changed ? " changed" : "");

  rcRenderScaleBox();

  const mats = Array.isArray(d.materials) ? d.materials : [];
  const matNames = ["*", ...Array.from(new Set(mats.map(m => m.name).filter(Boolean)))];
  if (!matNames.includes(RC.selectedMat)) RC.selectedMat = "*";
  const pills = rcById("rc-mat-pills");
  if (pills) {
    pills.replaceChildren(...matNames.map(name => {
      const label = name === "*" ? `All Materials (${mats.length})` : ((window.HumanNames && window.HumanNames.material(name)) || name);
      const btn = rcMk("button", { className: "rc-pill" + (name === RC.selectedMat ? " on" : ""), text: label, title: name === "*" ? "" : name });
      btn.addEventListener("click", () => {
        RC.selectedMat = name;
        rcRenderActor();
      });
      return btn;
    }));
  }
  rcRenderParams();
}

function rcRenderScaleBox() {
  const d = RC.doc;
  if (!d) return;
  const sc = Array.isArray(d.scale) && d.scale.length === 3 ? d.scale.map(Number) : [1, 1, 1];
  const box = rcById("rc-scale-box");
  const uniChk = rcById("rc-scale-uniform");
  const uniRow = rcById("rc-scale-uni-row");
  const xyzRows = rcById("rc-scale-xyz-rows");
  if (box) box.className = "rc-tile" + (d.scale_changed ? " changed" : "");
  if (uniChk) uniChk.checked = RC.uniformScale;
  if (uniRow) uniRow.style.display = RC.uniformScale ? "flex" : "none";
  if (xyzRows) xyzRows.style.display = RC.uniformScale ? "none" : "block";
  const uSl = rcById("rc-scale-sl");
  if (uSl) uSl.value = sc[0];
  rcText("rc-scale-val", sc[0].toFixed(2) + "x");
  for (let i = 0; i < 3; i++) {
    const sl = rcById("rc-scale-" + i);
    if (sl) sl.value = sc[i];
    rcText("rc-scale-val-" + i, sc[i].toFixed(2) + "x");
  }
  rcRenderSides("rc-scale", d.vanilla_scale, sc, d.scale_changed);
}

function rcRenderParams() {
  const grid = rcById("rc-params-grid");
  if (!RC.doc || !grid) return;
  const got = window.MaterialParams.renderTiles(grid, {
    doc: RC.doc,
    matFilter: RC.selectedMat,
    showAll: RC.showAll,
    query: RC.search,
    onChange: c => rcEdit("p:" + c.param, c.material, c.param, c.value),
    onUndo: rcUndo
  });
  rcText("rc-param-count", `${got.shown} shown (${got.total} total)`);
}

function rcUndo(calls, btn) {
  const key = RC.key;
  if (!key || !calls.length) return Promise.resolve(null);
  const param = calls[0].param;
  rcDropEdits(param);
  return rcTry(RC.live, `Undo ${param} on ${calls.length} material${calls.length === 1 ? "" : "s"}`, async () => {
    try {
      for (const c of calls) await rcGame({ op: "set", key, material: c.material, param: c.param, value: c.value });
    } finally {
      await rcReadActor(key);
    }
  }, btn);
}

async function rcReadNearby() {
  const res = await rcGame({ op: "nearby" });
  const actors = Array.isArray(res.actors) ? res.actors : [];
  RC.nearby = window.EnemyPicker.extractNearby(actors, new Map(RC.kinds.map(k => [k.enemy, k])), { includeNonCombat: true });
  RC.scanned = true;
  if (RC.picker) RC.picker.setNearby(RC.nearby);
  const sel = rcById("rc-nearby-sel");
  if (sel) {
    sel.replaceChildren(rcMk("option", { value: "", text: `Pick nearby actor (${actors.length})...` }), ...actors.map(a => {
      const key = a.id || a.key || "";
      const file = a.name || a.file || a.type || "";
      const dist = a.dist !== undefined && a.dist !== null ? ` (${Number(a.dist).toFixed(1)}m)` : "";
      return rcMk("option", { value: key, text: `${rcNiceName(file)} [${key}]${dist}` });
    }));
  }
  rcRenderOffer();
}

function rcScanNearby(btn) {
  return rcTry(RC.live, "Scan nearby", rcReadNearby, btn);
}

async function rcSpawnAndFreeze(btn) {
  const kind = (rcById("rc-custom-kind")?.value || "").trim() || RC.selectedKind;
  if (!kind) {
    rcSay(RC.live, "pick an enemy or enter an actor name", "bad");
    return;
  }
  const distRaw = Number(rcById("rc-spawn-dist")?.value || 4);
  const dist = Number.isFinite(distRaw) ? Math.max(1, Math.min(20, distRaw)) : 4;
  await rcTry(RC.live, `Spawn and freeze ${rcNiceName(kind)}`, async () => {
    const res = await rcGame({ op: "spawn", kind, dist });
    if (res.appeared === false) throw new Error(`${kind} did not appear in this scene`);
    RC.loadGen += 1;
    rcApplyActorDoc(res);
    await rcRefreshDiff();
    await rcReadNearby();
  }, btn);
}

function rcApplyPreset(name, btn) {
  const key = RC.key;
  if (!key || !rcHas(RC.presets, name)) return Promise.resolve(null);
  rcDropEdits();
  return rcTry(RC.live, `Revert live to preset '${name}'`, async () => {
    let done = 0;
    const calls = rcPresetCalls(key, RC.presets[name]);
    try {
      for (const c of calls) {
        await rcGame(c);
        done += 1;
      }
    } catch (e) {
      throw new Error(done ? `the actor was reset to vanilla, then '${calls[done].param}' failed: ${e.message}` : e.message);
    } finally {
      if (done) await rcReadActor(key);
    }
  }, btn);
}

function rcResetLive(btn) {
  const key = RC.key;
  if (!key) return Promise.resolve(null);
  rcDropEdits();
  return rcTry(RC.live, "Reset live to vanilla", async () => {
    await rcGame({ op: "reset", key });
    await rcReadActor(key);
  }, btn);
}

async function rcSavePreset(btn) {
  const typed = rcById("rc-preset-name");
  const name = rcCleanName(typed && typed.value) || RC.presetName;
  if (!name) return rcSay(RC.file, "enter a preset name", "bad");
  if (!RC.key) return rcSay(RC.file, "load a live actor first", "bad");
  const key = RC.key;
  await rcTry(null, "", rcRefreshDiff);
  if (key !== RC.key || !RC.diffDoc) return rcSay(RC.file, "the live look could not be read, so nothing was saved", "bad");
  const look = { ...rcTrimPreset(RC.diffDoc), file: RC.doc.file };
  const saved = await rcWritePresets(`Save preset '${name}' to ${RC_PRESETS_FILE}`, presets => {
    presets[name] = look;
    RC.presetName = name;
  }, btn);
  if (saved && typed) typed.value = "";
}

function rcDeletePreset(btn) {
  const name = RC.presetName;
  if (!name) return Promise.resolve(null);
  return rcWritePresets(`Delete preset '${name}' from ${RC_PRESETS_FILE}`, presets => { delete presets[name]; }, btn);
}

function rcSendExtraColor() {
  const a = Number(rcById("rc-ec-alpha")?.value || 0);
  const b = Number(rcById("rc-ec-boost")?.value || 1);
  const rgba = window.MaterialParams.colorToVec4(rcById("rc-ec-pick")?.value || "#ff0000", b, a, true);
  rcText("rc-ec-alpha-val", a.toFixed(2));
  rcText("rc-ec-boost-val", b.toFixed(2) + "x");
  rcText("rc-ec-sub", rcVecText(rgba));
  rcEdit("ec", "", "extra_color", rgba);
}

function rcSendScale(xyz) {
  const arr = xyz.map(v => rcRound4(Math.max(0.05, Math.min(20, Number(v) || 1))));
  if (RC.doc) RC.doc.scale = arr;
  rcText("rc-scale-sub", rcVecText(arr));
  rcEdit("sc", "", "scale", arr[0] === arr[1] && arr[1] === arr[2] ? arr[0] : arr);
}

function rcSetNow(param, value, label, btn) {
  const key = RC.key;
  if (!key) return Promise.resolve(null);
  return rcTry(RC.live, label, async () => {
    await rcGame({ op: "set", key, param, value });
    await rcReadActor(key);
  }, btn);
}

async function rcCopy(text, label) {
  if (!text) return rcSay(RC.live, "no changes from vanilla to copy", "");
  await rcTry(RC.live, label, async () => {
    if (!navigator.clipboard) throw new Error("the clipboard is not available");
    await navigator.clipboard.writeText(text);
  });
}

function rcOpen(opts) {
  const kind = opts && opts.kind ? String(opts.kind) : "";
  if (kind && kind !== RC.selectedKind) {
    if (RC.doc && RC.doc.file !== kind) rcDropActor();
    rcSelectKind(kind);
  }
  if (kind) window.SkinCard?.follow?.(kind);
  RC.loaded = true;
  rcLoadPresets();
  rcLoadKinds();
  window.StudioLive.sync();
}

function rcGateChanged() {
  if (window.LONGSHOT_MOD === false) window.StudioLive.publish(null);
  else if (RC.loaded) window.StudioLive.sync();
}

function rcApplyHash(params) {
  const r = rcParseHash(params);
  rcOpen({ kind: r.kind || undefined });
}

function rcInit() {
  const live = window.StudioLive;
  const on = (id, type, fn) => rcById(id)?.addEventListener(type, fn);
  const press = (id, fn) => on(id, "click", e => fn(e && e.currentTarget));
  const barEl = rcById("actor-mod-live");
  if (barEl) {
    RC.bar = live.mountBar(barEl, {
      offlineText: "Saved presets and enemy sizes can still be edited offline.",
      onSelect: live.sync,
      onConnect: live.sync,
      onRefresh: live.sync
    });
  }
  const liveEl = rcById("rc-status");
  const fileEl = rcById("rc-file-status");
  if (liveEl) RC.live = live.makeStatus(liveEl, { idle: "Live: nothing sent yet" });
  if (fileEl) RC.file = live.makeStatus(fileEl, { idle: "File: no changes" });
  const mount = rcById("rc-enemy-pick");
  if (mount) {
    RC.picker = window.EnemyPicker.create({
      mount,
      filters: [{ key: "saved", label: "Has saved preset", test: r => rcPresetsFor(r.enemy).length > 0 }],
      badge: r => {
        const n = rcPresetsFor(r.enemy).length;
        return n ? { text: n + " saved", cls: "saved", title: `In ${RC_PRESETS_FILE}` } : null;
      },
      onSelect: rcPickEnemy,
      onOpen: () => {
        const st = live.state();
        if (st && st.connected) rcTry(null, "", rcReadNearby);
      }
    });
  }
  live.subscribe(rcOnLive);

  press("rc-spawn-btn", rcSpawnAndFreeze);
  press("rc-nearby-btn", rcScanNearby);
  on("rc-nearby-sel", "change", e => rcLoadActor(e.target.value));
  press("rc-target-btn", () => rcLoadActor("target"));
  press("rc-refresh-btn", () => rcLoadActor(RC.key));
  press("rc-freeze-btn", btn => {
    const key = RC.key;
    if (!key || !RC.doc) return null;
    const next = !RC.doc.frozen;
    return rcTry(RC.live, next ? "Freeze" : "Unfreeze", async () => {
      await rcGame({ op: "freeze", key, on: next });
      await rcReadActor(key);
    }, btn);
  });
  press("rc-reset-btn", rcResetLive);
  press("rc-noon-btn", btn => rcTry(RC.live, "Set time to 12:00", () => rcGame({ op: "noon" }), btn));

  on("rc-ec-pick", "input", () => {
    const a = rcById("rc-ec-alpha");
    if (a && Number(a.value) === 0) a.value = 0.65;
    rcSendExtraColor();
  });
  on("rc-ec-alpha", "input", rcSendExtraColor);
  on("rc-ec-boost", "input", rcSendExtraColor);
  press("rc-ec-clear", btn => rcSetNow("extra_color", [0, 0, 0, 0], "Turn extra color off", btn));

  on("rc-scale-uniform", "change", e => {
    RC.uniformScale = !!e.target.checked;
    rcRenderScaleBox();
  });
  on("rc-scale-sl", "input", e => {
    const s = Number(e.target.value);
    rcText("rc-scale-val", s.toFixed(2) + "x");
    rcSendScale([s, s, s]);
  });
  for (let i = 0; i < 3; i++) {
    on("rc-scale-" + i, "input", () => {
      const xyz = [0, 1, 2].map(j => Number(rcById("rc-scale-" + j)?.value || 1));
      rcText("rc-scale-val-" + i, xyz[i].toFixed(2) + "x");
      rcSendScale(xyz);
    });
  }
  press("rc-scale-reset", btn => rcSetNow("scale", 1, "Set scale to 1x", btn));

  on("rc-show-all", "change", e => {
    RC.showAll = !!e.target.checked;
    rcRenderParams();
  });
  on("rc-search", "input", e => {
    RC.search = e.target.value || "";
    rcRenderParams();
  });
  for (const id of ["rc-params-grid", "rc-ec-box", "rc-scale-box"]) {
    on(id, "change", () => rcSchedule("settle", rcSettle, RC_SETTLE_MS));
  }

  press("rc-copy-json", () => rcCopy(JSON.stringify(RC.diffDoc || {}, null, 2), "Copy JSON recipe"));
  press("rc-copy-rust", () => rcCopy(rcRustSnippet(RC.diffDoc), "Copy Rust snippet"));

  on("rc-preset-sel", "change", e => {
    RC.presetName = e.target.value || "";
    rcRenderPresets();
  });
  press("rc-preset-save", rcSavePreset);
  press("rc-preset-load", btn => rcApplyPreset(RC.presetName, btn));
  press("rc-preset-del", rcDeletePreset);
  rcRenderBadge();
  rcRenderPresets();
}

if (typeof document !== "undefined" && typeof window !== "undefined") {
  window.RecolorStudio = { open: rcOpen, applyHash: rcApplyHash, getHashParams: rcGetHashParams, gateChanged: rcGateChanged, pickKind: rcSelectKind };
  rcInit();
}
