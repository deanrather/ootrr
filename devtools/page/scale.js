"use strict";

const SZ_TIERS = ["XS", "S", "L", "XL"];
const SZ_LINEUP = ["XS", "S", "M", "L", "XL"];
const SZ_EXPONENTS = [
  ["hp_mult", 1.0],
  ["damage_mult", 0.60],
  ["speed_mult", -0.45],
  ["turn_speed_mult", -0.45],
  ["attack_interval_mult", 0.45],
  ["sight_mult", 0.30]
];
const SZ_STAT_LABELS = {
  hp_mult: "HP",
  damage_mult: "Damage",
  speed_mult: "Speed",
  turn_speed_mult: "Turn speed",
  attack_interval_mult: "Attack interval",
  sight_mult: "Sight"
};
const SZ_SMALL = [0.05, 0.999];
const SZ_LARGE = [1.001, 20];
const SZ_REC_LARGE = [1.001, 5];
const SZ_TRACK = [0.05, 5];
const SZ_PHYS = [0.35, 8];
const SZ_BLIND_LIFT = 1.5;
const SZ_FLOOR_LIFT = 0.5;
const SZ_DEFAULTS = { XS: 0.5, S: 0.75, L: 1.414, XL: 2 };
const SZ_SORTS = [
  { key: "size_asc", label: "Vanilla Size (small first)", compare: (a, b) => szBySize(a, b, 1) },
  { key: "size_desc", label: "Vanilla Size (large first)", compare: (a, b) => szBySize(a, b, -1) },
  { key: "name", label: "Name" },
  { key: "tuned", label: "Hand-tuned first", compare: (a, b) => Number(!!b.hand_tuned) - Number(!!a.hand_tuned) }
];
const SZ_FILE = "enemy_sizes.json";
const SZ_MOD_TEXT = "The loaded game or mod does not have this cloned actor. Build a mod with feature-random-enemy-sizes from the saved enemy_sizes.json, load it in the game, then try again.";

const SZ = {
  loaded: false,
  loading: false,
  doc: null,
  error: "",
  metas: [],
  picker: null,
  kind: "",
  wantKind: "",
  edit: {},
  editGen: 0,
  drafts: {},
  saving: false,
  spawned: {},
  target: "",
  targetTier: "M",
  scales: {},
  nearby: [],
  lastPid: null,
  pending: {},
  flushRun: null,
  sent: 0,
  pose: null,
  busy: false,
  freeze: true,
  file: null,
  live: null,
  notice: "",
  noticeKind: "",
  helpOpen: false,
  statsOpen: false,
  pollMs: 500,
  pollMax: 120,
  retryMs: 80,
  ui: null,
  ed: null
};

const szById = id => (typeof document !== "undefined" ? document.getElementById(id) : null);

function szMk(tag, props, ...kids) {
  const e = document.createElement(tag);
  if (props) {
    for (const [k, v] of Object.entries(props)) {
      if (k === "className") e.className = v;
      else if (k === "textContent") e.textContent = v;
      else if (k === "value") e.value = v;
      else if (k === "title") e.title = v;
      else if (k === "checked") e.checked = !!v;
      else if (k === "disabled") e.disabled = !!v;
      else if (v !== null && v !== undefined) e.setAttribute(k, String(v));
    }
  }
  for (const c of kids) {
    if (c !== null && c !== undefined) {
      e.append(typeof c === "string" ? document.createTextNode(c) : c);
    }
  }
  return e;
}

function szR3(x) {
  const n = Number(x);
  if (!Number.isFinite(n)) return 0;
  const t = n * 16;
  if (Number.isInteger(t) && Math.abs(t % 2) === 1) {
    const lo = Math.floor(n * 1000);
    return (lo % 2 === 0 ? lo : lo + 1) / 1000 + 0;
  }
  return Number(n.toFixed(3)) + 0;
}

function szIsSmall(tier) {
  return tier === "XS" || tier === "S";
}

function szLimits(tier) {
  return szIsSmall(tier) ? SZ_SMALL : SZ_LARGE;
}

function szRecLimits(tier) {
  return szIsSmall(tier) ? SZ_SMALL : SZ_REC_LARGE;
}

function szBounds(row, tier) {
  const [lo, hi] = szRecLimits(tier);
  const l = row && row.limits && row.limits[tier];
  const num = v => (v !== null && v !== undefined && v !== "" && Number.isFinite(Number(v)) ? Number(v) : null);
  const a = l && num(l.min) !== null ? Math.max(lo, Math.min(hi, num(l.min))) : lo;
  const b = l && num(l.max) !== null ? Math.max(lo, Math.min(hi, num(l.max))) : hi;
  return [Math.min(a, b), b];
}

function szClampScale(tier, raw) {
  if (raw === null || raw === undefined || raw === "") return null;
  const n = Number(raw);
  if (!Number.isFinite(n)) return null;
  const [lo, hi] = szLimits(tier);
  return Math.max(lo, Math.min(hi, szR3(n)));
}

function szPos(value) {
  const n = Number(value);
  if (!Number.isFinite(n)) return 50;
  const v = Math.max(SZ_TRACK[0], Math.min(SZ_TRACK[1], n));
  if (v <= 1) return Math.log(v / SZ_TRACK[0]) / Math.log(1 / SZ_TRACK[0]) * 50;
  return 50 + Math.log(v) / Math.log(SZ_TRACK[1]) * 50;
}

function szScaleAt(pos) {
  const n = Number(pos);
  if (!Number.isFinite(n)) return 1;
  const p = Math.max(0, Math.min(100, n));
  const v = p <= 50 ? SZ_TRACK[0] * Math.pow(1 / SZ_TRACK[0], p / 50) : Math.pow(SZ_TRACK[1], (p - 50) / 50);
  return szR3(v);
}

function szPct(value) {
  return Number(szPos(value).toFixed(2)) + 0;
}

function szZones(bounds) {
  const [lo, hi] = bounds;
  const a = szPct(lo);
  const b = szPct(hi);
  return { low: [0, a], high: [b, Number((100 - b).toFixed(2)) + 0] };
}

function szOutside(bounds, value) {
  const n = Number(value);
  return Number.isFinite(n) && (n < bounds[0] || n > bounds[1]);
}

function szPreviewActor(row) {
  const base = row && typeof row.base === "string" ? row.base : "";
  return /^[A-Za-z0-9_]{1,80}$/.test(base) ? base : String((row && row.kind) || "");
}

function szStatMults(scale) {
  const out = {};
  for (const [key, exp] of SZ_EXPONENTS) out[key] = szR3(Math.pow(Number(scale), exp));
  return out;
}

function szAutoMid(xs, xl) {
  const mid = (tier, v) => (v === null || v === undefined || !Number.isFinite(Number(v)) ? null : szClampScale(tier, szR3(Math.sqrt(Number(v)))));
  return { S: mid("S", xs), L: mid("L", xl) };
}

function szBodySize(row) {
  return row && typeof row.body_size === "number" && Number.isFinite(row.body_size) ? row.body_size : null;
}

function szLabel(row) {
  return String((row && (row.name || row.kind)) || "");
}

function szBySize(a, b, dir) {
  const x = szBodySize(a), y = szBodySize(b);
  if (x === null || y === null) return Number(x === null) - Number(y === null);
  return (x - y) * dir;
}

function szTierActors(row) {
  return SZ_TIERS.map(t => row && row.tiers && row.tiers[t] && row.tiers[t].actor).filter(Boolean).join(" ");
}

function szTierSummary(row) {
  const parts = [];
  for (const t of SZ_TIERS) {
    const e = row && row.tiers && row.tiers[t];
    if (e && Number.isFinite(Number(e.scale))) parts.push(t + " " + szR3(e.scale));
  }
  return parts.length ? parts.join(" · ") : "no size tiers";
}

function szSizeText(row) {
  const d = szBodySize(row);
  return d === null ? "no body size" : d.toFixed(2) + " m";
}

function szSavedScale(saved) {
  const n = saved ? Number(saved.scale) : NaN;
  return saved && saved.scale !== null && Number.isFinite(n) && n > 0 ? szR3(n) : null;
}

function szEditFromRow(row) {
  const edit = {};
  for (const t of SZ_TIERS) {
    const scale = szSavedScale(row && row.tiers && row.tiers[t]);
    edit[t] = { on: scale !== null, scale: scale !== null ? scale : SZ_DEFAULTS[t] };
  }
  return edit;
}

function szSavePayload(row, edit) {
  if (!row || !row.kind) return null;
  const tiers = {};
  for (const t of SZ_TIERS) {
    const e = edit && edit[t];
    if (!e || !e.on) continue;
    const saved = szSavedScale(row.tiers && row.tiers[t]);
    if (saved !== null && saved === szR3(e.scale)) continue;
    const scale = szClampScale(t, e.scale);
    if (scale === null || saved === scale) continue;
    tiers[t] = { scale };
  }
  return Object.keys(tiers).length ? { kind: row.kind, tiers } : null;
}

function szLineupSpots(pos, yaw, widths) {
  if (!Array.isArray(pos) || pos.length !== 3 || pos.some(v => !Number.isFinite(Number(v)))) return null;
  const list = (Array.isArray(widths) ? widths : []).map(w => (Number.isFinite(Number(w)) && Number(w) > 0 ? Number(w) : 1));
  if (!list.length) return [];
  const deg = Number.isFinite(Number(yaw)) && yaw !== null ? Number(yaw) : 0;
  const rad = deg * Math.PI / 180;
  const fwd = [Math.sin(rad), Math.cos(rad)];
  const right = [Math.cos(rad), -Math.sin(rad)];
  const gap = 1;
  const total = list.reduce((a, w) => a + w, 0) + gap * (list.length - 1);
  const dist = Math.max(4, Math.max(...list) / 2 + 3);
  const out = [];
  let at = -total / 2;
  for (const w of list) {
    const side = at + w / 2;
    at += w + gap;
    out.push([
      szR3(Number(pos[0]) + fwd[0] * dist + right[0] * side),
      szR3(Number(pos[1])),
      szR3(Number(pos[2]) + fwd[1] * dist + right[1] * side)
    ]);
  }
  return out;
}

function szActorKey(a) {
  return String((a && (a.id || a.key)) || "");
}

function szActorName(a) {
  return String((a && (a.name || a.file || a.type)) || "");
}

function szPickSpawned(actors, name, seen, spot) {
  const fresh = (Array.isArray(actors) ? actors : []).filter(a => szActorName(a) === name && szActorKey(a) && !(seen && seen.has(szActorKey(a))));
  if (!fresh.length) return "";
  if (!spot) return szActorKey(fresh[0]);
  const far = a => {
    const p = a.pos;
    if (!Array.isArray(p) || p.length < 3) return Infinity;
    return Math.hypot(Number(p[0]) - spot[0], Number(p[1]) - spot[1], Number(p[2]) - spot[2]);
  };
  let best = fresh[0];
  for (const a of fresh) {
    if (far(a) < far(best)) best = a;
  }
  return szActorKey(best);
}

function szSleep(ms) {
  return new Promise(r => setTimeout(r, ms));
}

async function szGame(body) {
  const res = await window.StudioLive.gameCall(body, { waitMs: SZ.retryMs });
  if (res.ok === false) throw new Error(window.StudioLive.errText(res, body.op + " failed"));
  return res;
}

function szEditOf(row) {
  const edit = szEditFromRow(row);
  for (const [t, scale] of Object.entries((row && SZ.drafts[row.kind]) || {})) edit[t] = { on: true, scale };
  return edit;
}

function szStash(row, edit) {
  if (!row) return;
  const payload = szSavePayload(row, edit);
  const was = JSON.stringify(SZ.drafts[row.kind]);
  if (payload) SZ.drafts[row.kind] = Object.fromEntries(Object.entries(payload.tiers).map(([t, v]) => [t, v.scale]));
  else delete SZ.drafts[row.kind];
  if (JSON.stringify(SZ.drafts[row.kind]) === was) return;
  szRenderPicker();
  szRenderLive();
}

function szRow() {
  const kinds = SZ.doc && Array.isArray(SZ.doc.kinds) ? SZ.doc.kinds : [];
  return kinds.find(r => r && r.kind === SZ.kind) || null;
}

function szSayFile(text, cls) {
  if (SZ.file) SZ.file.set(text, cls);
}

function szSayLive(text, cls) {
  if (SZ.live) SZ.live.set(text, cls);
}

function szSetNotice(text, cls) {
  SZ.notice = String(text || "");
  SZ.noticeKind = cls || "";
  const el = SZ.ed && SZ.ed.notice;
  if (!el) return;
  el.textContent = SZ.notice;
  el.className = "sz-notice" + (cls ? " " + cls : "");
  el.hidden = !SZ.notice;
}

function szLiveWhy() {
  const st = window.StudioLive.state();
  if (!st) return "Checking for a running game...";
  if (st.connected) return "";
  return st.state === "warn" ? st.why + ". Use the Connect / Authorize button above." : st.why;
}

async function szNeedGame() {
  SZ.pose = await window.StudioLive.poll();
  const why = szLiveWhy();
  if (why) throw new Error(why);
}

function szForgetLive() {
  SZ.spawned = {};
  SZ.pending = {};
  SZ.scales = {};
  SZ.target = "";
}

function szOnLive(st) {
  if (st.pid && SZ.lastPid && st.pid !== SZ.lastPid) {
    szForgetLive();
    SZ.nearby = [];
    if (SZ.picker) SZ.picker.setNearby([]);
  }
  if (st.pid) SZ.lastPid = st.pid;
  szRenderLive();
}

function szRows() {
  return window.EnemyPicker.joinRows(SZ.doc && SZ.doc.kinds, SZ.metas);
}

async function szNearby() {
  const res = await szGame({ op: "nearby" });
  const actors = Array.isArray(res.actors) ? res.actors : [];
  SZ.nearby = window.EnemyPicker.extractNearby(actors, new Map(szRows().map(r => [r.enemy, r])), { includeNonCombat: true });
  if (SZ.picker) SZ.picker.setNearby(SZ.nearby);
  return actors;
}

function szLiveKeys() {
  const out = SZ_LINEUP.flatMap(tier => (SZ.spawned[tier] || []).map(key => ({ key, tier })));
  if (SZ.target && !out.some(k => k.key === SZ.target)) out.push({ key: SZ.target, tier: SZ.targetTier });
  return out;
}

async function szAttach(key) {
  SZ.target = key;
  szRenderLive();
  try {
    await SZ.live.run("Read live [" + key + "]", async () => {
      const doc = await szGame({ op: "get", key });
      const one = v => (Array.isArray(v) ? Number(v[0]) : null);
      if (SZ.target === key) SZ.scales[key] = { vanilla: one(doc.vanilla_scale), live: one(doc.scale) };
    });
  } catch {
    if (SZ.target === key) SZ.target = "";
  }
  szRenderLive();
}

function szSendAll(scaleOf, none) {
  const keys = szLiveKeys().filter(k => scaleOf(k.tier) !== null);
  if (!keys.length) {
    szSayLive(none, "bad");
    return Promise.resolve();
  }
  for (const k of keys) SZ.pending[k.key] = scaleOf(k.tier);
  return szFlush();
}

function szApplyLive() {
  return szSendAll(szTierScale, "No live actor to resize. Spawn one, or pick one under Live in game.");
}

function szResetLive() {
  return szSendAll(() => 1, "No live actor to reset.");
}

async function szWatchJob(id) {
  for (let i = 0; i < SZ.pollMax; i++) {
    await szSleep(SZ.pollMs);
    const j = await window.StudioLive.api("/api/warp?id=" + encodeURIComponent(String(id)));
    if (j.state !== "running") return j;
  }
  return { ok: false, meaning: "the spawn is still running; stopped waiting for it" };
}

function szLandedAt(job, spot) {
  const at = job && job.at;
  return Array.isArray(at) && at.length === 3 && at.every(v => Number.isFinite(Number(v))) ? at.map(Number) : spot;
}

async function szSpawnOne(name, spot, seen) {
  const job = await window.StudioLive.api("/api/game/spawn", spot ? { kind: name, at: spot, ground: true } : { kind: name });
  const ground = job && typeof job.ground === "string" ? job.ground : "";
  const done = await szWatchJob(job.id);
  const line = done.line ? " (" + done.line + ")" : "";
  if (!done.ok) {
    return { key: "", ground, why: String(done.meaning || "the spawn failed") + line };
  }
  const key = szPickSpawned(await szNearby(), name, seen, szLandedAt(job, spot));
  return { key, ground, why: key ? "" : name + " did not appear in this scene" + line };
}

function szQueueScale(tier, value) {
  const keys = szLiveKeys().filter(k => k.tier === tier);
  if (!keys.length) return Promise.resolve();
  for (const k of keys) SZ.pending[k.key] = value;
  return szFlush();
}

function szFlush() {
  if (!SZ.flushRun) {
    const run = szFlushLoop().finally(() => {
      if (SZ.flushRun === run) SZ.flushRun = null;
      if (!SZ.flushRun && Object.keys(SZ.pending).length) szFlush();
    });
    SZ.flushRun = run;
  }
  return SZ.flushRun;
}

async function szFlushLoop() {
  for (let key = Object.keys(SZ.pending)[0]; key; key = Object.keys(SZ.pending)[0]) {
    const value = SZ.pending[key];
    delete SZ.pending[key];
    try {
      await SZ.live.run("Scale " + value + "x on [" + key + "]", () => szGame({ op: "set", key, param: "scale", value }));
    } catch {
      continue;
    }
    SZ.sent += 1;
    SZ.scales[key] = { vanilla: 1, ...SZ.scales[key], live: value };
    szRenderLive();
  }
}

function szTierScale(tier) {
  if (tier === "M") return 1;
  const e = SZ.edit[tier];
  return e && e.on ? e.scale : null;
}

async function szSpawnVisual(tiers, lineup) {
  const row = szRow();
  if (!row || SZ.busy) return false;
  const list = tiers.filter(t => szTierScale(t) !== null);
  if (!list.length) {
    szSayLive("That tier is omitted for this enemy. Drag its slider to add it first.", "bad");
    return false;
  }
  const actor = szPreviewActor(row);
  const shown = actor === row.kind ? row.kind : actor + " (the vanilla actor " + row.kind + " is cloned from)";
  const still = () => {
    if (SZ.kind !== row.kind) throw new Error("stopped spawning " + row.kind + " because another enemy was picked");
  };
  let blind = false;
  const spawnAll = async () => {
    await szNeedGame();
    const base = szBodySize(row) || 1;
    const spots = szLineupSpots(SZ.pose.pos, SZ.pose.yaw, list.map(t => base * szTierScale(t)));
    if (lineup && !spots) throw new Error("Link's position is not known yet, so the lineup cannot be placed. Move in the game and try again.");
    const seen = new Set((await szNearby()).map(szActorKey));
    still();
    if (lineup) szForgetLive();
    for (let i = 0; i < list.length; i++) {
      const tier = list[i];
      const got = await szSpawnOne(actor, spots ? spots[i] : null, seen);
      still();
      if (!got.key) throw new Error(tier + ": " + got.why);
      blind = blind || got.ground === "link";
      seen.add(got.key);
      if (!SZ.spawned[tier]) SZ.spawned[tier] = [];
      SZ.spawned[tier].push(got.key);
      SZ.scales[got.key] = { vanilla: 1, live: 1 };
      if (SZ.freeze) await szGame({ op: "freeze", key: got.key, on: true });
      still();
      if (tier !== "M") {
        SZ.pending[got.key] = szTierScale(tier);
        await szFlush();
      }
      szRenderLive();
    }
  };
  SZ.busy = true;
  szRenderLive();
  try {
    await SZ.live.run("Spawn " + list.join(", ") + " " + shown, spawnAll);
    const note = blind ? " No map floor was found under some spots, so those were placed " + SZ_BLIND_LIFT + " m above Link's height." : "";
    szSayLive((lineup ? "lineup spawned: " + list.join(", ") + ". Drag a slider to resize its actor live." : "spawned " + list[0] + " " + shown + " as a visual preview.") + note, "ok");
    return true;
  } catch {
    return false;
  } finally {
    SZ.busy = false;
    szRenderLive();
  }
}

function szSpawnLineup() {
  return szSpawnVisual(SZ_LINEUP, true);
}

async function szSpawnPlaytest(tier) {
  const row = szRow();
  if (!row || SZ.busy) return false;
  const saved = row.tiers && row.tiers[tier];
  if (!saved || !saved.actor) {
    szSetNotice(tier + " is not saved for " + szLabel(row) + " yet. Save it, rebuild the mod with feature-random-enemy-sizes, and load that mod in the game.", "bad");
    return false;
  }
  const actor = String(saved.actor);
  SZ.busy = true;
  szRenderLive();
  try {
    await szNeedGame();
    const spots = szLineupSpots(SZ.pose.pos, SZ.pose.yaw,[(szBodySize(row) || 1) * Number(saved.scale || 1)]);
    const seen = new Set((await szNearby()).map(szActorKey));
    szSetNotice("spawning " + actor + "...", "");
    const got = await szSpawnOne(actor, spots ? spots[0] : null, seen);
    if (!got.key) {
      szSetNotice(actor + " did not spawn: " + got.why + ". " + SZ_MOD_TEXT, "bad");
      return false;
    }
    const cur = szTierScale(tier);
    const stale = cur !== null && cur !== szR3(saved.scale) ? " The slider is at " + cur + ", which is not in the mod until you Save and rebuild." : "";
    szSetNotice("Spawned " + actor + " [" + got.key + "] with its real hitbox and stats at the saved scale " + szR3(saved.scale) + "." + stale, "ok");
    return true;
  } catch (e) {
    szSetNotice(e.message || "spawn failed", "bad");
    return false;
  } finally {
    SZ.busy = false;
    szRenderLive();
  }
}

function szSetTier(tier, raw, src) {
  const e = SZ.edit[tier];
  if (!e || !szRow()) return null;
  const v = szClampScale(tier, raw);
  if (v === null) return null;
  const was = e.on;
  e.on = true;
  e.scale = v;
  szSyncTier(tier, src);
  szSyncReadout();
  if (!was) szRenderLive();
  szQueueScale(tier, v);
  return v;
}

function szWakeTier(tier) {
  const e = SZ.edit[tier];
  if (!e || e.on || !szRow()) return;
  e.on = true;
  szSyncTier(tier, "slider");
  szSyncReadout();
  szRenderLive();
}

function szToggleTier(tier, on) {
  const e = SZ.edit[tier];
  const row = szRow();
  if (!e || !row) return;
  if (row.tiers && row.tiers[tier]) {
    e.on = true;
  } else {
    e.on = !!on;
    if (e.on && tier === "S" && SZ.edit.XS.on) e.scale = szAutoMid(SZ.edit.XS.scale, null).S;
    if (e.on && tier === "L" && SZ.edit.XL.on) e.scale = szAutoMid(null, SZ.edit.XL.scale).L;
  }
  szSyncTier(tier);
  szSyncReadout();
  szRenderLive();
}

function szApplyAuto() {
  const mid = szAutoMid(SZ.edit.XS && SZ.edit.XS.on ? SZ.edit.XS.scale : null, SZ.edit.XL && SZ.edit.XL.on ? SZ.edit.XL.scale : null);
  const done = [];
  if (mid.S !== null && SZ.edit.S && SZ.edit.S.on) {
    szSetTier("S", mid.S);
    done.push("S " + mid.S);
  }
  if (mid.L !== null && SZ.edit.L && SZ.edit.L.on) {
    szSetTier("L", mid.L);
    done.push("L " + mid.L);
  }
  szSayFile(done.length ? "auto: " + done.join(", ") + " (not saved yet)" : "nothing to compute: XS and XL are both omitted", done.length ? "" : "bad");
  return mid;
}

function szRevert() {
  const row = szRow();
  if (!row) return;
  SZ.edit = szEditFromRow(row);
  SZ.editGen += 1;
  for (const t of SZ_TIERS) {
    szSyncTier(t);
    if (SZ.edit[t].on) szQueueScale(t, SZ.edit[t].scale);
  }
  szSyncReadout();
  szRenderLive();
  szSayFile("reverted to the saved scales", "ok");
}

function szAdoptSaved(oldRow, newRow, before, gen) {
  if (SZ.editGen === gen) {
    if (JSON.stringify(SZ.edit) === before) SZ.edit = szEditFromRow(newRow);
    return;
  }
  const stale = szEditFromRow(oldRow);
  const fresh = szEditFromRow(newRow);
  for (const t of SZ_TIERS) {
    if (JSON.stringify(SZ.edit[t]) === JSON.stringify(stale[t])) SZ.edit[t] = fresh[t];
  }
}

async function szSave() {
  const row = szRow();
  if (!row || SZ.saving) return false;
  const payload = szSavePayload(row, SZ.edit);
  if (!payload) {
    szSayFile("no scale changes to save", "");
    return false;
  }
  const before = JSON.stringify(SZ.edit);
  const gen = SZ.editGen;
  const tiers = Object.keys(payload.tiers).join(", ");
  SZ.saving = true;
  szSyncReadout();
  try {
    const res = await SZ.file.run("Save " + tiers + " to " + SZ_FILE, async () => {
      const got = await window.StudioLive.api("/api/enemies/sizes", payload);
      if (got.ok === false) throw new Error(window.StudioLive.errText(got, "save failed"));
      return got;
    }, SZ.ed && SZ.ed.saveBtn);
    if (res.kind && res.kind.kind && SZ.doc && Array.isArray(SZ.doc.kinds)) {
      const i = SZ.doc.kinds.findIndex(r => r && r.kind === res.kind.kind);
      if (i >= 0) SZ.doc.kinds[i] = res.kind;
    }
    if (res.kind && res.kind.kind === SZ.kind) szAdoptSaved(row, res.kind, before, gen);
    else if (res.kind) szStash(res.kind, szEditOf(res.kind));
    SZ.saving = false;
    szRenderPicker();
    szRenderEditor();
    szSayFile("saved " + tiers + " for " + szLabel(row) + " as hand-tuned in " + (res.path || SZ_FILE) + ". Rebuild the mod to playtest the hitbox.", "ok");
    return true;
  } catch {
    return false;
  } finally {
    SZ.saving = false;
    szSyncReadout();
  }
}

function szOpenSettings() {
  if (typeof window !== "undefined" && window.DevTools && window.DevTools.switchTab) {
    window.DevTools.switchTab("settings", { push: true });
  }
}

function szSyncHash(push) {
  if (typeof window !== "undefined" && window.DevTools && window.DevTools.currentTab && window.DevTools.currentTab() === "actor_mod" && window.DevTools.currentSub && window.DevTools.currentSub() === "scale") {
    window.DevTools.syncHash(!!push);
  }
}

function szSelect(kind, near) {
  if (SZ.kind !== kind) {
    szForgetLive();
    SZ.notice = "";
    SZ.noticeKind = "";
  }
  SZ.kind = kind || "";
  SZ.edit = szEditOf(szRow());
  SZ.editGen += 1;
  szRenderPicker();
  szRenderEditor();
  szSyncHash(false);
  const hit = near || (szLiveKeys().length ? null : SZ.nearby.find(n => n.entry.enemy === kind));
  return hit && hit.key ? szAttach(hit.key) : Promise.resolve();
}

function szRenderBanner() {
  const box = SZ.ui && SZ.ui.banner;
  if (!box) return;
  const missing = !!SZ.doc && SZ.doc.found === false;
  if (!missing && !SZ.error) {
    box.hidden = true;
    box.replaceChildren();
    return;
  }
  box.hidden = false;
  if (missing) {
    const where = SZ.doc.path ? "enemy_sizes.json was not found at " + SZ.doc.path + "." : "No Data path is set, so enemy_sizes.json cannot be found.";
    const btn = szMk("button", { id: "sc-open-settings", type: "button", textContent: "Open Settings (Data path)" });
    btn.addEventListener("click", szOpenSettings);
    box.replaceChildren(
      szMk("b", { textContent: "No enemy sizes to edit. " }),
      szMk("span", { textContent: where + " Point the Data path at an ootrr worktree or data folder that has enemy_sizes.json. " }),
      btn
    );
    return;
  }
  const retry = szMk("button", { id: "sc-retry", type: "button", textContent: "Retry" });
  retry.addEventListener("click", () => szLoad(true));
  box.replaceChildren(szMk("b", { textContent: "Could not load enemy sizes. " }), szMk("span", { textContent: SZ.error + " " }), retry);
}

function szBadges(row) {
  const draft = SZ.drafts[row.kind];
  return [
    draft ? { text: "unsaved " + Object.keys(draft).join(", "), cls: "dirty", title: "Edited here and not in " + SZ_FILE + " yet" } : null,
    row.hand_tuned ? { text: "hand-tuned", cls: "saved" } : null,
    { text: szSizeText(row), title: "Vanilla body size" },
    { text: szTierSummary(row), title: "Saved size tiers" }
  ];
}

function szRenderPicker() {
  const ui = SZ.ui;
  if (!ui) return;
  const rows = szRows();
  SZ.picker.setRows(rows);
  if (SZ.picker.selected() !== SZ.kind) SZ.picker.setSelected(SZ.kind);
  const dirty = rows.filter(r => SZ.drafts[r.kind]).map(szLabel).sort();
  ui.count.textContent = SZ.loading ? "loading..." : rows.length + " enemies";
  ui.drafts.hidden = !dirty.length;
  ui.drafts.textContent = "Unsaved: " + dirty.join(", ");
}

function szRangeText(bounds) {
  const [lo, hi] = bounds;
  return lo === hi ? "only " + lo : lo + " to " + hi;
}

function szBoundsWhy(row, tier, bounds) {
  const base = szBodySize(row);
  const side = szIsSmall(tier) ? tier + " stays below 1." : tier + " stays above 1.";
  const track = " The track is logarithmic from " + SZ_TRACK[0] + " to " + SZ_TRACK[1] + " with 1 on the center line. Grey parts are outside the recommended range; you can still drag and save there.";
  if (base === null) return side + " This enemy has no vanilla body size, so no size range is recommended." + track;
  const small = szIsSmall(tier);
  const meters = " keeps this " + base.toFixed(2) + " m enemy from " + SZ_PHYS[0] + " m to " + SZ_PHYS[1] + " m.";
  if (small && base <= SZ_PHYS[0]) return side + " This " + base.toFixed(2) + " m enemy is already " + SZ_PHYS[0] + " m or smaller, so any " + tier + " is smaller than recommended." + track;
  return side + " Recommended: " + szRangeText(bounds) + meters + track;
}

function szWarnText(row, tier, scale) {
  const bounds = szBounds(row, tier);
  if (!szOutside(bounds, scale)) return "";
  const v = Number(scale);
  const base = szBodySize(row);
  const end = " Save still takes it.";
  if (base !== null && v < bounds[0] && base * v < SZ_PHYS[0]) {
    return tier + " " + v + "x makes this " + base.toFixed(2) + " m enemy " + (base * v).toFixed(2) + " m, under the recommended " + SZ_PHYS[0] + " m smallest." + end;
  }
  if (base !== null && v > bounds[1] && base * v > SZ_PHYS[1]) {
    return tier + " " + v + "x makes this " + base.toFixed(2) + " m enemy " + (base * v).toFixed(2) + " m, over the recommended " + SZ_PHYS[1] + " m largest." + end;
  }
  return tier + " " + v + "x is outside the recommended " + szRangeText(bounds) + " for this enemy." + end;
}

function szTagTip(tier, saved, on) {
  if (saved) return tier + " is saved in enemy_sizes.json. It cannot be removed here.";
  if (on) return tier + " is added but not saved. Click to drop it again.";
  return tier + " is not in this enemy yet. Drag its slider or click here to add it. Save writes it with the default cloned actor name.";
}

function szSyncTier(tier, src) {
  const c = SZ.ed && SZ.ed.tiers[tier];
  const e = SZ.edit[tier];
  const row = szRow();
  if (!c || !e) return;
  const saved = !!(row && row.tiers && row.tiers[tier]);
  const bounds = szBounds(row, tier);
  const zones = szZones(bounds);
  c.wrap.classList.toggle("off", !e.on);
  c.tag.classList.toggle("on", e.on);
  c.tag.title = szTagTip(tier, saved, e.on);
  c.low.style.left = zones.low[0] + "%";
  c.low.style.width = zones.low[1] + "%";
  c.high.style.left = zones.high[0] + "%";
  c.high.style.width = zones.high[1] + "%";
  const why = szBoundsWhy(row, tier, bounds);
  c.slider.title = why;
  c.num.title = why;
  if (src !== "slider" || szScaleAt(c.slider.value) !== e.scale) c.slider.value = String(szPct(e.scale));
  if (src !== "typing") c.num.value = String(e.scale);
  const warn = e.on ? szWarnText(row, tier, e.scale) : "";
  c.warn.hidden = !warn;
  c.warn.title = warn;
  c.note.textContent = warn;
  c.note.hidden = !warn;
}

function szSyncReadout() {
  const ed = SZ.ed;
  const row = szRow();
  if (!ed || !row) return;
  const base = szBodySize(row);
  for (const t of SZ_LINEUP) {
    const scale = szTierScale(t);
    const mults = scale === null ? null : szStatMults(scale);
    for (const [key] of SZ_EXPONENTS) {
      const cell = ed.cells[key][t];
      if (cell) cell.textContent = mults ? String(mults[key]) : "—";
    }
    const sc = ed.scaleCells[t];
    if (sc) sc.textContent = scale === null ? "omitted" : String(scale);
    const sz = ed.sizeCells[t];
    if (sz) sz.textContent = scale === null || base === null ? "—" : (base * scale).toFixed(2) + " m";
  }
  const payload = szSavePayload(row, SZ.edit);
  ed.dirty.textContent = payload ? "unsaved: " + Object.keys(payload.tiers).join(", ") : "no unsaved changes";
  ed.dirty.className = "sl-badge " + (payload ? "dirty" : "saved");
  ed.saveBtn.disabled = !payload || SZ.saving;
  ed.revertBtn.disabled = !payload;
  szStash(row, SZ.edit);
}

function szRenderOffer(why) {
  const box = SZ.ed.offer;
  const row = szRow();
  box.hidden = SZ.busy || !!szLiveKeys().length;
  if (box.hidden) {
    box.replaceChildren();
    return;
  }
  const btn = szMk("button", { type: "button", id: "sc-offer-spawn", className: "warpbtn", textContent: "Spawn " + szLabel(row), disabled: !!why, title: why });
  btn.addEventListener("click", () => szSpawnVisual(["M"], false));
  const from = SZ.drafts[row.kind] ? "your unsaved draft" : "the sizes saved in " + SZ_FILE;
  box.replaceChildren(szMk("span", { textContent: "No live " + szLabel(row) + " is picked. Showing " + from + "." }), btn);
}

function szRenderScales() {
  const ed = SZ.ed;
  const show = v => (Number.isFinite(v) && v !== null ? Number(v).toFixed(3).replace(/\.?0+$/, "") + "x" : "unknown");
  const keys = szLiveKeys();
  ed.spawnedInfo.replaceChildren(...(keys.length ? keys.map(({ key, tier }) => {
    const s = SZ.scales[key] || {};
    const changed = Number.isFinite(s.live) && Math.abs(s.live - (Number.isFinite(s.vanilla) ? s.vanilla : 1)) > 0.0005;
    const mark = szMk("span", { className: "sl-badge dirty", textContent: "Modified" });
    mark.hidden = !changed;
    const row = szMk("div", { className: "rc-row" },
      szMk("span", { className: "rc-pname", textContent: tier + " [" + key + "]" }),
      szMk("span", { className: "sl-badge vanilla", textContent: "Vanilla" }), szMk("span", { className: "sl-value", textContent: show(s.vanilla) }),
      szMk("span", { className: "sl-badge live", textContent: "Live" }), szMk("span", { className: "sl-value", textContent: show(s.live) }),
      mark
    );
    row.dataset.key = key;
    return row;
  }) : [szMk("span", { textContent: "No preview spawned yet." })]));
}

function szRenderLive() {
  const ed = SZ.ed;
  if (!ed) return;
  const why = szLiveWhy();
  const row = szRow();
  for (const b of ed.visualBtns) {
    const t = b.dataset.tier;
    const off = !!why || SZ.busy || (t !== "lineup" && szTierScale(t) === null);
    b.disabled = off;
    b.title = why || (SZ.busy ? "A spawn is running." : b.dataset.tip);
  }
  for (const b of ed.playBtns) {
    const t = b.dataset.tier;
    const saved = row && row.tiers && row.tiers[t];
    b.disabled = !!why || SZ.busy;
    b.title = why || (SZ.busy ? "A spawn is running." : saved && saved.actor ? "Spawns " + saved.actor + " from the loaded mod." : t + " is not saved for this enemy yet.");
  }
  for (const n of ed.liveNotes) {
    n.textContent = why;
    n.hidden = !why;
  }
  const none = szLiveKeys().length ? "" : "Spawn or pick a live actor first.";
  for (const b of [ed.applyBtn, ed.resetBtn]) {
    b.disabled = !!(why || none);
    b.title = why || none || b.dataset.tip;
  }
  ed.targetRow.hidden = !SZ.target;
  ed.targetTier.value = SZ.targetTier;
  szRenderOffer(why);
  szRenderScales();
}

function szTierRow(tier) {
  const [lo, hi] = szLimits(tier);
  const tag = szMk("button", { type: "button", id: "sc-tag-" + tier, className: "sz-tag", textContent: tier });
  const slider = szMk("input", { type: "range", id: "sc-sl-" + tier, min: 0, max: 100, step: 0.01 });
  const num = szMk("input", { type: "number", id: "sc-num-" + tier, min: lo, max: hi, step: 0.001, className: "sz-num" });
  const low = szMk("div", { className: "sz-block", id: "sc-low-" + tier });
  const high = szMk("div", { className: "sz-block", id: "sc-high-" + tier });
  const one = szMk("div", { className: "sz-one", id: "sc-one-" + tier, title: "1x, the vanilla size" });
  one.style.left = szPct(1) + "%";
  const oneTag = szMk("span", { className: "sz-one-tag", textContent: "1x" });
  oneTag.style.left = szPct(1) + "%";
  const warn = szMk("span", { className: "sz-warn", id: "sc-warn-" + tier, textContent: "⚠" });
  warn.hidden = true;
  const note = szMk("div", { className: "sz-notice bad sz-tier-note", id: "sc-note-" + tier });
  note.hidden = true;
  const wrap = szMk("div", { className: "sz-tier-wrap", id: "sc-tier-" + tier },
    szMk("div", { className: "sz-tier" },
      tag,
      szMk("div", { className: "sz-track" }, slider, low, high, one, oneTag),
      num,
      szMk("span", { className: "sz-x", textContent: "x" }),
      warn
    ),
    note
  );
  tag.addEventListener("click", () => {
    const e = SZ.edit[tier];
    if (e) szToggleTier(tier, !e.on);
  });
  slider.addEventListener("pointerdown", () => szWakeTier(tier));
  slider.addEventListener("input", () => szSetTier(tier, szScaleAt(slider.value), "slider"));
  num.addEventListener("input", () => szSetTier(tier, num.value, "typing"));
  num.addEventListener("change", () => { if (szSetTier(tier, num.value) === null) szSyncTier(tier); });
  SZ.ed.tiers[tier] = { wrap, tag, slider, num, low, high, one, warn, note };
  return wrap;
}

function szStatsBox() {
  const box = szMk("details", { id: "sc-stats", className: "sz-stats" },
    szMk("summary", { textContent: "Stat multipliers" }),
    szReadoutTable(),
    szMk("div", { className: "rc-sub", textContent: "M is the vanilla enemy at scale 1. The six multipliers are computed from each scale, as Save writes them." })
  );
  if (SZ.statsOpen) box.open = true;
  box.addEventListener("toggle", () => { SZ.statsOpen = !!box.open; });
  return box;
}

function szReadoutTable() {
  const ed = SZ.ed;
  const head = szMk("tr", {}, szMk("th", { textContent: "Multiplier" }), ...SZ_LINEUP.map(t => szMk("th", { textContent: t })));
  const line = (label, store) => szMk("tr", {}, szMk("td", { textContent: label }), ...SZ_LINEUP.map(t => {
    const td = szMk("td", { textContent: "" });
    store[t] = td;
    return td;
  }));
  const rows = [line("Scale", ed.scaleCells), line("Body size", ed.sizeCells)];
  for (const [key] of SZ_EXPONENTS) {
    ed.cells[key] = {};
    rows.push(line(SZ_STAT_LABELS[key] + " (" + key + ")", ed.cells[key]));
  }
  return szMk("table", { id: "sc-readout", className: "sz-table" }, szMk("thead", {}, head), szMk("tbody", {}, ...rows));
}

function szSpawnButton(list, tier, text, tip, run) {
  const b = szMk("button", { type: "button", className: "rc-mini", textContent: text });
  b.dataset.tier = tier;
  b.dataset.tip = tip;
  b.addEventListener("click", run);
  list.push(b);
  return b;
}

function szRenderEditor() {
  const box = SZ.ui && SZ.ui.editor;
  if (!box) return;
  const row = szRow();
  if (!row) {
    SZ.ed = null;
    box.replaceChildren(szMk("div", { className: "soft", textContent: SZ.doc && SZ.doc.found === false ? "" : "Pick an enemy above to edit its size tiers." }));
    return;
  }
  const ed = { tiers: {}, cells: {}, scaleCells: {}, sizeCells: {}, visualBtns: [], playBtns: [], liveNotes: [] };
  SZ.ed = ed;
  const title = szMk("div", { className: "rc-row" },
    szMk("strong", { textContent: szLabel(row) }),
    szMk("span", { className: "rc-pname", textContent: row.kind }),
    szMk("span", { className: "rc-msg", textContent: "vanilla size " + szSizeText(row) }),
    row.hand_tuned ? szMk("span", { className: "sz-pill", textContent: "hand-tuned" }) : null
  );
  const autoBtn = szMk("button", { type: "button", id: "sc-auto", textContent: "Auto S/L from XS/XL", title: "Sets S to the square root of XS and L to the square root of XL, rounded to 3 decimals." });
  autoBtn.addEventListener("click", szApplyAuto);
  ed.revertBtn = szMk("button", { type: "button", id: "sc-revert", textContent: "Revert to Saved", title: "Puts the sliders back to the scales in enemy_sizes.json." });
  ed.revertBtn.addEventListener("click", szRevert);
  ed.saveBtn = szMk("button", { type: "button", id: "sc-save", className: "warpbtn", textContent: "Save to File", title: "Writes the changed tier scales to enemy_sizes.json and marks them hand-tuned." });
  ed.saveBtn.addEventListener("click", szSave);
  ed.dirty = szMk("span", { id: "sc-dirty", className: "sl-badge" });
  const tierCard = szMk("div", { className: "rc-card", id: "sc-saved-card" },
    szMk("div", { className: "rc-row" }, szMk("strong", { textContent: "Saved Config" }), szMk("code", { className: "rc-msg", textContent: SZ.doc.path || SZ_FILE }), ed.dirty),
    title,
    ...SZ_TIERS.map(szTierRow),
    szMk("div", { className: "rc-row" }, autoBtn, ed.revertBtn, ed.saveBtn),
    szStatsBox()
  );

  const freeze = szMk("input", { type: "checkbox", id: "sc-freeze", checked: SZ.freeze });
  freeze.addEventListener("change", () => { SZ.freeze = !!freeze.checked; });
  const visualNote = szMk("div", { className: "sz-notice bad" });
  ed.liveNotes.push(visualNote);
  ed.spawnedInfo = szMk("div", { id: "sc-spawned", className: "rc-sub" });
  const visualRow = szMk("div", { className: "rc-row" },
    ...SZ_LINEUP.map(t => szSpawnButton(ed.visualBtns, t, "Spawn " + t, "Spawns the vanilla " + szPreviewActor(row) + " on the floor in front of Link and scales its model to the " + t + " value.", () => szSpawnVisual([t], false))),
    szSpawnButton(ed.visualBtns, "lineup", "Spawn Lineup (XS–XL)", "Spawns all five sizes side by side in front of Link.", szSpawnLineup),
    szMk("label", { className: "rc-kind sz-check", title: "Freezes each preview so it stands still." }, freeze, " Freeze previews")
  );
  const previewActor = szPreviewActor(row);
  ed.offer = szMk("div", { id: "sc-offer", className: "sl-offer" });
  ed.applyBtn = szMk("button", { type: "button", id: "sc-apply", textContent: "Apply to Game" });
  ed.applyBtn.dataset.tip = "Sends the slider values to every live actor listed below. Nothing is saved.";
  ed.applyBtn.addEventListener("click", szApplyLive);
  ed.resetBtn = szMk("button", { type: "button", id: "sc-live-reset", textContent: "Reset Live to 1.0x Vanilla" });
  ed.resetBtn.dataset.tip = "Sets every live actor listed below to 1x. The sliders and the saved file stay as they are.";
  ed.resetBtn.addEventListener("click", szResetLive);
  ed.targetTier = szMk("select", { id: "sc-target-tier", "aria-label": "Tier for the picked live actor" }, ...SZ_LINEUP.map(t => szMk("option", { value: t, textContent: t })));
  ed.targetTier.addEventListener("change", () => {
    SZ.targetTier = ed.targetTier.value;
    szRenderLive();
  });
  ed.targetRow = szMk("label", { className: "rc-kind sz-check" }, "Size the picked actor as", ed.targetTier);
  const visualCard = szMk("div", { className: "rc-card", id: "sc-live-card" },
    szMk("div", { className: "rc-row" }, szMk("strong", { textContent: "Live Game Preview" }), szMk("span", { className: "rc-msg", textContent: "Goes to the running game only, no mod rebuild. Model scale only: hitbox and stats stay vanilla." })),
    ed.offer,
    previewActor !== row.kind ? szMk("div", { id: "sc-preview-actor", className: "rc-sub", textContent: row.kind + " is a custom enemy that only a mod adds, so previews spawn " + previewActor + ", the vanilla actor it is cloned from." }) : null,
    visualRow,
    szMk("div", { className: "rc-row" }, ed.applyBtn, ed.resetBtn, ed.targetRow),
    visualNote,
    ed.spawnedInfo
  );

  const playNote = szMk("div", { className: "sz-notice bad" });
  ed.liveNotes.push(playNote);
  ed.notice = szMk("div", { id: "sc-notice", className: "sz-notice" });
  const playCard = szMk("div", { className: "rc-card" },
    szMk("div", { className: "rc-row" }, szMk("strong", { textContent: "Playtest hitbox" }), szMk("span", { className: "rc-msg", textContent: "Real scaled hitbox and stats. Needs a loaded mod built with feature-random-enemy-sizes from the saved file." })),
    szMk("div", { className: "rc-row" }, ...SZ_TIERS.map(t => szSpawnButton(ed.playBtns, t, "Spawn " + t + " clone", "", () => szSpawnPlaytest(t)))),
    playNote,
    ed.notice
  );

  box.replaceChildren(tierCard, visualCard, playCard);
  for (const t of SZ_TIERS) szSyncTier(t);
  szSyncReadout();
  szRenderLive();
  szSetNotice(SZ.notice, SZ.noticeKind);
}

function szRenderHelp() {
  const ui = SZ.ui;
  if (!ui) return;
  ui.helpBtn.classList.toggle("on", SZ.helpOpen);
  ui.helpPop.hidden = !SZ.helpOpen;
  if (!SZ.helpOpen) {
    ui.helpPop.replaceChildren();
    return;
  }
  const code = text => szMk("code", { textContent: text });
  ui.helpPop.replaceChildren(
    szMk("h4", { textContent: "Sources" }),
    szMk("ul", {},
      szMk("li", {}, szMk("b", { textContent: "Reads from: " }), code("<Data path>/enemy_sizes.json"), " through ", code("GET /api/enemies/sizes"), ". Names and vanilla sizes come from ", code("enemy_kinds.json"), " beside it."),
      szMk("li", {}, szMk("b", { textContent: "Writes to: " }), code("<Data path>/enemy_sizes.json"), " through ", code("POST /api/enemies/sizes"), ". Save marks the changed tiers hand-tuned, recomputes their six multipliers and keeps overrides and weights.")
    ),
    szMk("h4", { textContent: "Spawn modes" }),
    szMk("ul", {},
      szMk("li", {}, szMk("b", { textContent: "Visual preview: " }), "spawns the vanilla enemy through ", code("/api/game/spawn"), " and sets its model scale through ", code("/api/recolor/game"), ". A custom ", code("Enemy_C_*"), " kind spawns its vanilla ", code("base"), " actor instead. Instant, uses unsaved slider values, and needs no mod rebuild. The hitbox and stats stay vanilla."),
      szMk("li", {}, szMk("b", { textContent: "Where they land: " }), "each spot in front of Link is moved onto the map's floor there, ", String(SZ_FLOOR_LIFT), " m above it, from the map's collision. With no floor found, it goes ", String(SZ_BLIND_LIFT), " m above Link's height."),
      szMk("li", {}, szMk("b", { textContent: "Playtest hitbox: " }), "spawns the cloned ", code("Enemy_C_<Tier>_<Stem>"), " actor from the loaded mod, with its real scaled hitbox and stats. It shows the scale the mod was built with, so Save and rebuild first.")
    ),
    szMk("div", { className: "soft", textContent: "Both modes use the game picked in the PID selector above." })
  );
}

function szInside(node, root) {
  for (let n = node; n; n = n.parentNode) {
    if (n === root) return true;
  }
  return false;
}

function szBuild() {
  const panel = szById("sc-panel");
  if (!panel || SZ.ui) return;
  const ui = {};
  const fileEl = szMk("span", { id: "sc-status" });
  const liveEl = szMk("span", { id: "sc-live-status" });
  SZ.file = window.StudioLive.makeStatus(fileEl, { idle: "File: no changes" });
  SZ.live = window.StudioLive.makeStatus(liveEl, { idle: "Live: nothing sent yet" });
  ui.helpBtn = szMk("button", { id: "sc-help-btn", className: "src-help-btn", type: "button", title: "Sources: enemy_sizes.json, GET and POST /api/enemies/sizes, and the two spawn modes", textContent: "?" });
  ui.helpPop = szMk("div", { id: "sc-help", className: "src-help-pop" });
  ui.helpPop.hidden = true;
  ui.banner = szMk("div", { id: "sc-banner", className: "sz-banner" });
  ui.banner.hidden = true;
  ui.count = szMk("span", { id: "sc-count", className: "rc-msg" });
  ui.drafts = szMk("span", { id: "sc-drafts", className: "sl-badge dirty" });
  ui.drafts.hidden = true;
  ui.editor = szMk("div", { id: "sc-editor", className: "sz-editor" });
  SZ.picker = window.EnemyPicker.create({
    placeholder: "Search enemies (name, family, kind, sized actor)...",
    filters: [
      { key: "tuned", label: "Tuned only", test: r => !!r.hand_tuned },
      { key: "dirty", label: "Unsaved only", test: r => !!SZ.drafts[r.kind] }
    ],
    sorts: SZ_SORTS,
    words: szTierActors,
    badge: szBadges,
    onSelect: (row, near) => szSelect(row.kind, near),
    onOpen: () => { if (!szLiveWhy()) szNearby().catch(e => szSayLive(e.message, "bad")); }
  });
  ui.helpBtn.addEventListener("click", e => {
    if (e && e.stopPropagation) e.stopPropagation();
    SZ.helpOpen = !SZ.helpOpen;
    szRenderHelp();
  });
  const closeHelp = () => {
    if (!SZ.helpOpen) return;
    SZ.helpOpen = false;
    szRenderHelp();
  };
  document.addEventListener("click", e => {
    const t = e && e.target;
    if (szInside(t, ui.helpBtn) || szInside(t, ui.helpPop)) return;
    closeHelp();
  });
  document.addEventListener("keydown", e => { if (e && e.key === "Escape") closeHelp(); });
  panel.replaceChildren(szMk("div", { className: "sz-wrap" },
    szMk("div", { className: "rc-bar" },
      szMk("div", { className: "rc-row" }, szMk("strong", { textContent: "Enemy Scale" }), szMk("span", { className: "rc-msg", textContent: "Size tiers for Random Enemy Sizes" })),
      szMk("div", { className: "rc-row" }, fileEl, liveEl, szMk("div", { className: "src-help-wrap" }, ui.helpBtn, ui.helpPop))
    ),
    ui.banner,
    szMk("div", { className: "rc-row" }, SZ.picker.el, ui.count, ui.drafts),
    ui.editor
  ));
  SZ.ui = ui;
  window.StudioLive.subscribe(szOnLive);
}

function szRenderAll() {
  szRenderBanner();
  szRenderPicker();
  szRenderEditor();
}

async function szLoad(force) {
  if (SZ.loading) return;
  if (SZ.loaded && !force) return;
  SZ.loading = true;
  SZ.error = "";
  szRenderPicker();
  try {
    const [doc, metas] = await Promise.all([window.StudioLive.api("/api/enemies/sizes"), window.EnemyPicker.loadMeta()]);
    SZ.metas = metas;
    SZ.doc = doc && typeof doc === "object" ? doc : { found: false, path: null, kinds: [] };
    if (!Array.isArray(SZ.doc.kinds)) SZ.doc.kinds = [];
    SZ.loaded = true;
    szSayFile(SZ.doc.found === false ? "enemy_sizes.json not found" : "loaded " + SZ.doc.kinds.length + " enemies from " + (SZ.doc.path || "enemy_sizes.json"), SZ.doc.found === false ? "bad" : "");
  } catch (e) {
    SZ.doc = null;
    SZ.loaded = false;
    SZ.error = e.message || String(e);
    szSayFile("could not load enemy sizes", "bad");
  } finally {
    SZ.loading = false;
  }
  const want = SZ.wantKind || SZ.kind;
  SZ.wantKind = "";
  const kinds = SZ.doc ? SZ.doc.kinds : [];
  const keep = kinds.some(r => r && r.kind === want) ? want : "";
  const byName = (a, b) => szLabel(a).localeCompare(szLabel(b));
  const first = keep || (kinds.filter(r => r && r.kind).sort((a, b) => szBySize(a, b, 1) || byName(a, b))[0] || {}).kind || "";
  if (first !== SZ.kind) szForgetLive();
  SZ.kind = first;
  for (const r of kinds) if (r && SZ.drafts[r.kind]) szStash(r, szEditOf(r));
  SZ.edit = szEditOf(szRow());
  SZ.editGen += 1;
  szRenderAll();
}

function szParseHash(params) {
  const p = params instanceof URLSearchParams ? params : new URLSearchParams(String(params || ""));
  const raw = (p.get("kind") || "").trim();
  return { kind: /^[A-Za-z0-9_]{1,80}$/.test(raw) ? raw : "" };
}

function szGetHashParams() {
  const p = new URLSearchParams();
  if (SZ.kind) p.set("kind", SZ.kind);
  return p.toString();
}

async function szOpen(opts) {
  const o = opts || {};
  szBuild();
  if (o.kind) SZ.wantKind = String(o.kind);
  if (!SZ.loaded) {
    await szLoad(false);
  } else if (SZ.wantKind) {
    const want = SZ.wantKind;
    SZ.wantKind = "";
    if (SZ.doc && SZ.doc.kinds.some(r => r && r.kind === want)) szSelect(want);
  }
  window.StudioLive.sync();
}

function szApplyHash(params) {
  return szOpen({ kind: szParseHash(params).kind || undefined });
}

function szReload() {
  if (!SZ.ui) {
    SZ.loaded = false;
    return Promise.resolve();
  }
  return szLoad(true);
}

if (typeof document !== "undefined" && typeof window !== "undefined") {
  window.ScaleStudio = {
    open: szOpen,
    applyHash: szApplyHash,
    getHashParams: szGetHashParams,
    reload: szReload,
    gateChanged: szRenderLive
  };
}
