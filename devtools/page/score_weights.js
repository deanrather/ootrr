"use strict";

const SW_SVG_NS = "http://www.w3.org/2000/svg";
const SW_ENTROPY_CATS = ["pool", "keys", "topology", "gating", "goals_info"];
const SW_DEFAULT_CATEGORIES = [
  { id: "pool", label: "Pool & Checks", is_entropy: true },
  { id: "keys", label: "Keys & Routing", is_entropy: true },
  { id: "topology", label: "Topology & Logic", is_entropy: true },
  { id: "gating", label: "Gating & Loadout", is_entropy: true },
  { id: "goals_info", label: "Goals & Scouting", is_entropy: true },
  { id: "heat", label: "Heat", is_entropy: false },
  { id: "none", label: "None", is_entropy: false }
];
const SW_QUICK_FILTERS = [
  ["all", "All"],
  ["heat", "Heat"],
  ["entropy", "Entropy"],
  ["sliders", "Sliders"],
  ["per_item", "Per-item"],
  ["edited", "Edited"],
  ["hidden", "Hidden"],
  ["unsupported", "Unsupported"],
  ["unmapped", "Unmapped"]
];
const SW_COLUMNS = [
  { col: "setting", label: "Setting" },
  { col: "section", label: "Section" },
  { col: "kind", label: "Kind" },
  { col: "default", label: "Default" },
  { col: "category", label: "Category" },
  { col: "entropy", label: "Entropy" },
  { col: "heat", label: "Heat" },
  { col: "flags", label: "Flags" }
];
const SW_FILE = "ui_settings.json";
const SW_WIRE_KEYS = ["num", "id", "kind", "default", "deps", "unsupported"];
const SW_LOCKED_KEYS = ["num", "id", "kind", "default", "deps", "unsupported", "is_default"];
const SW_WEIGHT_KEYS = ["category", "knots", "per_item"];
const SW_DOC_LEVEL_KEYS = ["version", "categories", "pages", "stubs", "score_presets"];
const SW_STAMP_FIELDS = ["created", "updated", "certified", "note"];
const SW_STAMP_LABELS = { created: "Created", updated: "Updated", certified: "Certified", note: "Note" };
const SW_PRESET_KEYS = ["max_heat", "max_entropy"];
const SW_PRESET_LABELS = { max_heat: "Max Heat preset", max_entropy: "Max Entropy preset" };
const SW_NOTE_MAX = 120;
const SW_BADGE_LABELS = {
  none: "Plain · Stable",
  new: "New",
  updated: "Updated",
  new_experimental: "New · Experimental",
  updated_experimental: "Updated · Experimental",
  experimental: "Experimental",
  invalid: "Invalid stamp"
};

const SW = {
  loaded: false,
  loading: false,
  saving: false,
  loadFailed: false,
  loadSeq: 0,
  reloadQueued: false,
  saveEpoch: 0,
  found: true,
  weightsPath: "",
  loadError: null,
  version: 1,
  catalog: [],
  catalogById: new Map(),
  categories: SW_DEFAULT_CATEGORIES.slice(),
  presets: { default: {}, max_heat: {}, max_entropy: {} },
  serverSummary: null,
  baselineSettings: {},
  settings: {},
  dirtyIds: new Set(),
  invalidInputs: new Map(),
  doc: null,
  baseDoc: null,
  presetsFromDoc: null,
  targetMinor: "",
  readOnlyWire: SW_WIRE_KEYS.slice(),
  catalogOrig: new Map(),
  docDirty: new Set(),
  saveErrors: [],
  docOpen: false,
  filters: {
    search: "",
    major: "all",
    category: "all",
    quick: "all"
  },
  sort: {
    col: "",
    dir: "asc"
  },
  selectedId: "",
  srcOpen: false,
  statusText: "",
  statusKind: "",
  tipSettingId: "",
  tipPinned: false,
  tipAnchor: null,
  cardRefs: new Map(),
  rowRefs: new Map(),
  dom: null,
  globalListenersAttached: false
};

function swById(id) {
  return typeof document !== "undefined" ? document.getElementById(id) : null;
}

function swInt(v) {
  const n = Math.trunc(Number(v) || 0);
  return n === 0 ? 0 : n;
}

function swClamp(v, lo, hi) {
  const n = swInt(v);
  return Math.max(lo, Math.min(hi, n));
}

function swClone(obj) {
  if (obj === undefined || obj === null) return obj;
  return JSON.parse(JSON.stringify(obj));
}

function swEl(tag, attrs, ...kids) {
  const flat = [];
  for (const k of kids) {
    if (Array.isArray(k)) {
      for (const item of k) {
        if (item !== null && item !== undefined && item !== false) {
          flat.push(typeof item === "string" && typeof document.createTextNode === "function" ? document.createTextNode(item) : item);
        }
      }
    } else if (k !== null && k !== undefined && k !== false) {
      flat.push(typeof k === "string" && typeof document.createTextNode === "function" ? document.createTextNode(k) : k);
    }
  }
  const props = {};
  const extra = [];
  let pendingValue;
  if (attrs) {
    for (const [k, v] of Object.entries(attrs)) {
      if (v === null || v === undefined || v === false) continue;
      if (k === "class") props.className = String(v);
      else if (k === "className" || k === "textContent" || k === "id" || k === "type" || k === "title" || k === "placeholder" || k === "htmlFor") {
        props[k] = v;
      } else if (k === "disabled" || k === "hidden" || k === "checked" || k === "selected" || k === "readOnly") {
        props[k] = !!v;
      } else if (k === "value") {
        pendingValue = String(v);
      } else if (k === "min" || k === "max" || k === "step") {
        props[k] = String(v);
      } else {
        extra.push([k, v]);
      }
    }
  }
  let node;
  if (typeof el === "function") {
    node = el(tag, props, ...flat);
  } else {
    node = document.createElement(tag);
    Object.assign(node, props);
    for (const c of flat) node.append(c);
  }
  if (pendingValue !== undefined) node.value = pendingValue;
  for (const [k, v] of extra) {
    if (k === "style" && typeof v === "object") Object.assign(node.style, v);
    else if (k.startsWith("on") && typeof v === "function") node.addEventListener(k.slice(2).toLowerCase(), v);
    else node.setAttribute(k, String(v));
  }
  return node;
}

function swSvgEl(tag, attrs, ...kids) {
  if (typeof document === "undefined" || typeof document.createElementNS !== "function") return null;
  const node = document.createElementNS(SW_SVG_NS, tag);
  if (attrs) {
    for (const [k, v] of Object.entries(attrs)) {
      if (v === null || v === undefined || v === false) continue;
      node.setAttribute(k, String(v));
    }
  }
  for (const k of kids) {
    if (k !== null && k !== undefined && k !== false) node.append(k);
  }
  return node;
}

function swSvgIcon(kind, size) {
  const s = Number(size) > 0 ? Number(size) : 14;
  if (kind === "flame" || kind === "heat") {
    return swSvgEl(
      "svg",
      { viewBox: "0 0 24 24", width: s, height: s, class: "sw-icon sw-icon-flame", "aria-hidden": "true" },
      swSvgEl("path", {
        d: "M11.6 21.4C5.6 21.4 3.4 16.4 4.4 11.8C5 9 6.8 7.4 8.8 6.7C7.6 9 7.7 11.4 8.9 13.4C9.6 9.4 12 6.8 13.6 4.5C14.3 3.5 14.5 2.7 14.4 2.3C17.4 5.2 17.2 9.2 15.1 12C14.2 13.1 13.8 13.8 13.5 14.5C15.9 13.3 18 11.4 19.1 8.9C20.6 13.8 18.3 21.4 11.6 21.4Z",
        fill: "#f5efe2"
      }),
      swSvgEl("path", {
        d: "M11.6 20.6C7 20.6 5.2 17.2 5.4 13.8C6.3 17 9 18.4 12.2 18.2C15.4 18 17.6 15.5 18.6 11.2C19.6 15.2 17.4 20.6 11.6 20.6Z",
        fill: "#d7ccb4"
      }),
      swSvgEl("path", {
        d: "M11.6 21.4C5.6 21.4 3.4 16.4 4.4 11.8C5 9 6.8 7.4 8.8 6.7C7.6 9 7.7 11.4 8.9 13.4C9.6 9.4 12 6.8 13.6 4.5C14.3 3.5 14.5 2.7 14.4 2.3C17.4 5.2 17.2 9.2 15.1 12C14.2 13.1 13.8 13.8 13.5 14.5C15.9 13.3 18 11.4 19.1 8.9C20.6 13.8 18.3 21.4 11.6 21.4Z",
        fill: "none",
        stroke: "#4d4236",
        "stroke-width": "1.25",
        "stroke-linejoin": "round"
      })
    );
  }
  if (kind === "dice" || kind === "entropy") {
    return swSvgEl(
      "svg",
      { viewBox: "0 0 24 24", width: s, height: s, class: "sw-icon sw-icon-dice", "aria-hidden": "true" },
      swSvgEl("path", { d: "M12 2.4L20.4 7L12 11.6L3.6 7Z", fill: "#f7f5fc" }),
      swSvgEl("path", { d: "M3.6 7L12 11.6V21.4L3.6 16.6Z", fill: "#c8c2dc" }),
      swSvgEl("path", { d: "M20.4 7L12 11.6V21.4L20.4 16.6Z", fill: "#e4dff1" }),
      swSvgEl("path", {
        d: "M3.6 7L12 11.6L20.4 7M12 11.6V21.4",
        fill: "none",
        stroke: "#9e96b8",
        "stroke-width": "0.85",
        "stroke-linejoin": "round"
      }),
      swSvgEl("path", {
        d: "M12 2.4L20.4 7V16.6L12 21.4L3.6 16.6V7Z",
        fill: "none",
        stroke: "#4d4660",
        "stroke-width": "1.2",
        "stroke-linejoin": "round"
      }),
      swSvgEl("ellipse", { cx: "12", cy: "7", rx: "1.65", ry: "1.05", fill: "#3b2d52" }),
      swSvgEl("ellipse", { cx: "6.3", cy: "11.5", rx: "1.0", ry: "1.35", transform: "rotate(-24 6.3 11.5)", fill: "#2c253b" }),
      swSvgEl("ellipse", { cx: "9.4", cy: "16.5", rx: "1.0", ry: "1.35", transform: "rotate(-24 9.4 16.5)", fill: "#2c253b" }),
      swSvgEl("ellipse", { cx: "18.0", cy: "11.3", rx: "1.0", ry: "1.35", transform: "rotate(24 18.0 11.3)", fill: "#2c253b" }),
      swSvgEl("ellipse", { cx: "16.1", cy: "14.2", rx: "1.0", ry: "1.35", transform: "rotate(24 16.1 14.2)", fill: "#2c253b" }),
      swSvgEl("ellipse", { cx: "14.2", cy: "17.1", rx: "1.0", ry: "1.35", transform: "rotate(24 14.2 17.1)", fill: "#2c253b" })
    );
  }
  return null;
}

async function swGetJson(url) {
  if (typeof get === "function") return await get(url);
  const r = await fetch(url);
  if (!r.ok) {
    let msg = "HTTP " + r.status;
    try {
      const j = await r.json();
      if (j && j.error) msg = j.error;
    } catch {}
    throw new Error(msg);
  }
  return await r.json();
}

async function swPostJson(url, body) {
  if (typeof post === "function") return await post(url, body);
  const r = await fetch(url, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body)
  });
  if (!r.ok) {
    let msg = "HTTP " + r.status;
    try {
      const j = await r.json();
      if (j && j.error) msg = j.error;
    } catch {}
    const err = new Error(msg);
    err.status = r.status;
    throw err;
  }
  return await r.json();
}

function swLerp(x, x0, y0, x1, y1) {
  const xi = BigInt(swInt(x));
  const a = BigInt(swInt(x0));
  const ya = BigInt(swInt(y0));
  const b = BigInt(swInt(x1));
  const yb = BigInt(swInt(y1));
  if (a === b) return swInt(Number(ya));
  const num = (xi - a) * (yb - ya);
  const den = b - a;
  const half = den / 2n;
  const step = num >= 0n ? (num + half) / den : (num - half) / den;
  return swInt(Number(ya + step));
}

function swSortedKnots(knots) {
  return [...knots].sort((a, b) => swInt(a.value) - swInt(b.value));
}

function swEvalKnots(knots, val) {
  if (!Array.isArray(knots) || knots.length === 0) return { entropy: 0, heat: 0 };
  const sorted = swSortedKnots(knots);
  const v = swInt(val);
  const first = sorted[0];
  if (v <= swInt(first.value)) {
    return { entropy: swInt(first.entropy), heat: swInt(first.heat) };
  }
  const last = sorted[sorted.length - 1];
  if (v >= swInt(last.value)) {
    return { entropy: swInt(last.entropy), heat: swInt(last.heat) };
  }
  for (let i = 0; i < sorted.length - 1; i++) {
    const a = sorted[i];
    const b = sorted[i + 1];
    const av = swInt(a.value);
    const bv = swInt(b.value);
    if (v >= av && v <= bv) {
      return {
        entropy: swLerp(v, av, a.entropy, bv, b.entropy),
        heat: swLerp(v, av, a.heat, bv, b.heat)
      };
    }
  }
  return { entropy: 0, heat: 0 };
}

function swEvalEntry(entry, val) {
  if (!entry || val === undefined || val === null) return { entropy: 0, heat: 0 };
  if (typeof val === "boolean") {
    const k = val ? "true" : "false";
    const d = entry.options && entry.options[k];
    return d ? { entropy: swInt(d.entropy), heat: swInt(d.heat) } : { entropy: 0, heat: 0 };
  }
  if (typeof val === "string") {
    const d = entry.options && entry.options[val];
    return d ? { entropy: swInt(d.entropy), heat: swInt(d.heat) } : { entropy: 0, heat: 0 };
  }
  if (typeof val === "number") {
    return swEvalKnots(entry.knots, val);
  }
  if (Array.isArray(val)) {
    if (!entry.per_item) return { entropy: 0, heat: 0 };
    return {
      entropy: swInt(swInt(entry.per_item.entropy) * val.length),
      heat: swInt(swInt(entry.per_item.heat) * val.length)
    };
  }
  return { entropy: 0, heat: 0 };
}

function swKnownIdSet(weightsTableMeta) {
  if (weightsTableMeta === undefined || weightsTableMeta === null) return null;
  if (weightsTableMeta instanceof Set) return weightsTableMeta;
  if (weightsTableMeta instanceof Map) return new Set(weightsTableMeta.keys());
  if (Array.isArray(weightsTableMeta)) {
    return new Set(weightsTableMeta.map(item => (typeof item === "string" ? item : item && item.id)).filter(Boolean));
  }
  if (typeof weightsTableMeta === "object") {
    if (Array.isArray(weightsTableMeta.catalog)) {
      return new Set(weightsTableMeta.catalog.map(item => item && item.id).filter(Boolean));
    }
    if (weightsTableMeta.knownIds instanceof Set) return weightsTableMeta.knownIds;
  }
  return null;
}

function swEvalPreset(weightsSettings, presetMap, weightsTableMeta) {
  const categories = { pool: 0, keys: 0, topology: 0, gating: 0, goals_info: 0 };
  const table = weightsSettings || {};
  const values = presetMap || {};
  const known = swKnownIdSet(weightsTableMeta);
  let rawEntropy = 0;
  let rawHeat = 0;
  for (const [id, val] of Object.entries(values)) {
    if (known && !known.has(id)) continue;
    const entry = table[id];
    if (!entry) continue;
    const d = swEvalEntry(entry, val);
    rawHeat += d.heat;
    if (d.entropy !== 0) {
      const cat = Object.prototype.hasOwnProperty.call(categories, entry.category) ? entry.category : "pool";
      categories[cat] += d.entropy;
      rawEntropy += d.entropy;
    }
  }
  return {
    entropy: swClamp(rawEntropy, 0, 100),
    heat: swClamp(rawHeat, 0, 100),
    entropyRaw: swInt(rawEntropy),
    heatRaw: swInt(rawHeat),
    categories
  };
}

function swComputeSummary(catalog, weightsSettings, presets) {
  const p = presets || {};
  const defScore = swEvalPreset(weightsSettings, p.default || {}, catalog);
  const maxHeatScore = swEvalPreset(weightsSettings, p.max_heat || {}, catalog);
  const maxEntropyScore = swEvalPreset(weightsSettings, p.max_entropy || {}, catalog);
  return {
    default: defScore,
    max: {
      heat: maxHeatScore.heat,
      entropy: maxEntropyScore.entropy,
      heatRaw: maxHeatScore.heatRaw,
      entropyRaw: maxEntropyScore.entropyRaw
    },
    maxHeat: maxHeatScore,
    maxEntropy: maxEntropyScore
  };
}

function swBadgeMeta(setting, entry) {
  if (!setting || !entry) return null;
  const isSlider = setting.kind === "number" || !!setting.is_slider;
  const isToggle = setting.kind === "toggle";
  const isList = setting.kind === "multi" || setting.kind === "list" || !!setting.per_item || !!entry.per_item;
  let eMin = 0;
  let eMax = 0;
  let hMin = 0;
  let hMax = 0;
  if (isSlider) {
    for (const k of entry.knots || []) {
      const ke = swInt(k.entropy);
      const kh = swInt(k.heat);
      if (ke < eMin) eMin = ke;
      if (ke > eMax) eMax = ke;
      if (kh < hMin) hMin = kh;
      if (kh > hMax) hMax = kh;
    }
  } else if (isList && entry.per_item) {
    eMin = swInt(entry.per_item.entropy);
    eMax = eMin;
    hMin = swInt(entry.per_item.heat);
    hMax = hMin;
  } else if (entry.options && Object.keys(entry.options).length > 0) {
    for (const d of Object.values(entry.options)) {
      const de = swInt(d.entropy);
      const dh = swInt(d.heat);
      if (de < eMin) eMin = de;
      if (de > eMax) eMax = de;
      if (dh < hMin) hMin = dh;
      if (dh > hMax) hMax = dh;
    }
  } else if (entry.per_item) {
    eMin = swInt(entry.per_item.entropy);
    eMax = eMin;
    hMin = swInt(entry.per_item.heat);
    hMax = hMin;
  }
  if (eMin === 0 && eMax === 0 && hMin === 0 && hMax === 0) return null;
  let activeEntropy = 0;
  let activeHeat = 0;
  if (isToggle) {
    const activeSide = setting.default === true ? "false" : "true";
    const d = entry.options && entry.options[activeSide];
    if (d) {
      activeEntropy = swInt(d.entropy);
      activeHeat = swInt(d.heat);
    }
  }
  return {
    entropy_min: eMin,
    entropy_max: eMax,
    heat_min: hMin,
    heat_max: hMax,
    is_slider: isSlider,
    is_toggle: isToggle,
    is_list: isList,
    active_entropy: activeEntropy,
    active_heat: activeHeat
  };
}

function swFormatSigned(n) {
  const v = swInt(n);
  return v > 0 ? "+" + v : String(v);
}

function swBadgeText(badge, kind) {
  if (!badge) return "";
  if (badge.is_toggle) {
    const v = swInt(kind === "entropy" ? badge.active_entropy : badge.active_heat);
    return v === 0 ? "" : swFormatSigned(v);
  }
  const lo = swInt(kind === "entropy" ? badge.entropy_min : badge.heat_min);
  const hi = swInt(kind === "entropy" ? badge.entropy_max : badge.heat_max);
  if (lo === 0 && hi === 0) return "";
  if (badge.is_list) {
    const v = lo !== 0 ? lo : hi;
    return swFormatSigned(v) + " / item";
  }
  if (lo === hi) return swFormatSigned(lo);
  return swFormatSigned(lo) + " \u2013 " + swFormatSigned(hi);
}

function swFormatBadges(setting, entry) {
  const meta = entry === undefined && setting && typeof setting.is_toggle === "boolean"
    ? setting
    : swBadgeMeta(setting, entry);
  return {
    entropy: swBadgeText(meta, "entropy"),
    heat: swBadgeText(meta, "heat")
  };
}

function swHasNonZeroField(entry, field) {
  if (!entry) return false;
  if (entry.per_item && swInt(entry.per_item[field]) !== 0) return true;
  if (Array.isArray(entry.knots)) {
    for (const k of entry.knots) {
      if (swInt(k[field]) !== 0) return true;
    }
  }
  if (entry.options && typeof entry.options === "object") {
    for (const d of Object.values(entry.options)) {
      if (swInt(d[field]) !== 0) return true;
    }
  }
  return false;
}

function swIsDirtyInSet(dirtySet, id) {
  if (!dirtySet) return false;
  if (typeof dirtySet.has === "function") return dirtySet.has(id);
  if (Array.isArray(dirtySet)) return dirtySet.includes(id);
  return !!dirtySet[id];
}

function swSectionText(setting) {
  if (!setting) return "";
  return [setting.heading, setting.major, setting.minor].filter(Boolean).join(" > ");
}

function swFormatDefault(setting) {
  if (!setting) return "";
  const def = setting.default;
  if (def === true) return "On";
  if (def === false) return "Off";
  if (typeof def === "string") {
    const opt = (setting.options || []).find(o => o.value === def);
    return opt ? opt.label : def;
  }
  if (typeof def === "number") return String(def);
  if (Array.isArray(def)) {
    if (def.length === 0) return "None";
    const labels = def.map(v => {
      const opt = (setting.options || []).find(o => o.value === v);
      return opt ? opt.label : String(v);
    });
    return labels.length <= 2 ? labels.join(", ") : `${labels.length} items`;
  }
  return def === undefined || def === null ? "" : String(def);
}

function swFormatRustDefault(setting) {
  if (!setting) return "";
  const def = setting.default;
  if (def === true) return "On (true)";
  if (def === false) return "Off (false)";
  if (typeof def === "string") {
    const lbl = swFormatDefault(setting);
    return lbl && lbl !== def ? `${lbl} (${def})` : def;
  }
  if (typeof def === "number") return String(def);
  if (Array.isArray(def)) return def.length === 0 ? "[]" : def.join(", ");
  return def === undefined || def === null ? "" : String(def);
}

function swMetricSortVal(setting, entry, kind) {
  const meta = swBadgeMeta(setting, entry);
  if (!meta) return null;
  if (meta.is_toggle) {
    const v = swInt(kind === "entropy" ? meta.active_entropy : meta.active_heat);
    return v === 0 ? null : v;
  }
  const lo = swInt(kind === "entropy" ? meta.entropy_min : meta.heat_min);
  const hi = swInt(kind === "entropy" ? meta.entropy_max : meta.heat_max);
  if (lo === 0 && hi === 0) return null;
  return Math.abs(hi) >= Math.abs(lo) ? hi : lo;
}

function swFilterCatalog(catalog, weightsSettings, filters, dirtySet) {
  const list = Array.isArray(catalog) ? catalog : [];
  const table = weightsSettings || {};
  const f = filters || {};
  const search = String(f.search !== undefined ? f.search : (f.q || "")).trim().toLowerCase();
  const major = String(f.major || "all");
  const category = String(f.category !== undefined ? f.category : (f.cat || "all"));
  const quick = String(f.quick || "all");
  return list.filter(st => {
    if (!st) return false;
    if (major !== "all" && major !== "" && st.major_id !== major && st.major !== major) return false;
    const entry = table[st.id];
    const entryCat = (entry && entry.category) || "none";
    if (category !== "all" && category !== "" && entryCat !== category) return false;
    if (quick === "heat" && !swHasNonZeroField(entry, "heat")) return false;
    if (quick === "entropy" && !swHasNonZeroField(entry, "entropy")) return false;
    if (quick === "sliders" && st.kind !== "number" && !st.is_slider) return false;
    if (quick === "per_item" && st.kind !== "multi" && st.kind !== "list" && !st.per_item && !(entry && entry.per_item)) return false;
    if (quick === "edited" && !swIsDirtyInSet(dirtySet, st.id)) return false;
    if (quick === "hidden" && !st.hidden) return false;
    if (quick === "unsupported" && !st.unsupported) return false;
    if (quick === "unmapped" && !!entry) return false;
    if (search) {
      const hay = [st.label, st.id, st.heading, st.major, st.minor, swSectionText(st), st.tip]
        .filter(Boolean)
        .map(s => String(s).toLowerCase());
      if (!hay.some(h => h.includes(search))) return false;
    }
    return true;
  });
}

function swRowFlagsList(setting, isDirty, isInvalid) {
  const out = [];
  if (setting.hidden) out.push("Hidden");
  if (setting.unsupported) out.push("Unsupported");
  if (!SW.settings[setting.id]) out.push("Unmapped");
  if (isDirty) out.push("Edited");
  if (isInvalid) out.push("Invalid");
  return out;
}

function swSortRows(rows) {
  const list = Array.isArray(rows) ? rows.slice() : [];
  if (!SW.sort || !SW.sort.col) return list;
  const col = SW.sort.col;
  const dirMul = SW.sort.dir === "desc" ? -1 : 1;
  const badIds = (col === "flags") ? new Set(swValidationErrors()) : null;
  const orderIndex = new Map(list.map((st, idx) => [st.id, idx]));

  const cmpVal = (a, b) => {
    if (col === "setting") {
      const al = String(a.label || a.id || "").toLowerCase();
      const bl = String(b.label || b.id || "").toLowerCase();
      const d = al.localeCompare(bl);
      return dirMul * (d !== 0 ? d : String(a.id || "").localeCompare(String(b.id || "")));
    }
    if (col === "section") {
      return dirMul * swSectionText(a).toLowerCase().localeCompare(swSectionText(b).toLowerCase());
    }
    if (col === "kind") {
      return dirMul * String(a.kind || "").localeCompare(String(b.kind || ""));
    }
    if (col === "default") {
      if (typeof a.default === "number" && typeof b.default === "number") {
        return dirMul * (a.default - b.default);
      }
      return dirMul * swFormatDefault(a).toLowerCase().localeCompare(swFormatDefault(b).toLowerCase());
    }
    if (col === "category") {
      const ca = swCategoryLabel((SW.settings[a.id] && SW.settings[a.id].category) || "none").toLowerCase();
      const cb = swCategoryLabel((SW.settings[b.id] && SW.settings[b.id].category) || "none").toLowerCase();
      return dirMul * ca.localeCompare(cb);
    }
    if (col === "entropy" || col === "heat") {
      const va = swMetricSortVal(a, swDisplayEntry(a, SW.settings), col);
      const vb = swMetricSortVal(b, swDisplayEntry(b, SW.settings), col);
      if (va === null && vb === null) return 0;
      if (va === null) return 1;
      if (vb === null) return -1;
      return dirMul * (va - vb);
    }
    if (col === "flags") {
      const fa = swRowFlagsList(a, SW.dirtyIds.has(a.id), badIds.has(a.id)).join(" ").toLowerCase();
      const fb = swRowFlagsList(b, SW.dirtyIds.has(b.id), badIds.has(b.id)).join(" ").toLowerCase();
      if (!fa && !fb) return 0;
      if (!fa) return 1;
      if (!fb) return -1;
      return dirMul * fa.localeCompare(fb);
    }
    return 0;
  };

  list.sort((a, b) => {
    const d = cmpVal(a, b);
    return d !== 0 ? d : (orderIndex.get(a.id) - orderIndex.get(b.id));
  });
  return list;
}

function swVisibleRows() {
  return swSortRows(swFilterCatalog(SW.catalog, SW.settings, SW.filters, SW.dirtyIds));
}

function swSeedKnotValues(setting) {
  const raw = [];
  if (setting && setting.min !== undefined && setting.min !== null) raw.push(swInt(setting.min));
  if (setting && typeof setting.default === "number") raw.push(swInt(setting.default));
  if (setting && setting.max !== undefined && setting.max !== null) raw.push(swInt(setting.max));
  if (raw.length === 0) raw.push(0);
  const uniq = Array.from(new Set(raw)).sort((a, b) => a - b);
  return uniq.map(v => ({ value: v, entropy: 0, heat: 0 }));
}

function swTemplateEntry(setting) {
  if (!setting) return { category: "none", options: {} };
  if (setting.kind === "number" || setting.is_slider) {
    return { category: "none", knots: swSeedKnotValues(setting) };
  }
  if (setting.kind === "multi" || setting.kind === "list" || setting.per_item) {
    return { category: "none", options: {}, per_item: { entropy: 0, heat: 0 } };
  }
  const opts = {};
  for (const o of setting.options || []) {
    opts[o.value] = { entropy: 0, heat: 0 };
  }
  return { category: "none", options: opts };
}

function swDisplayEntry(setting, table) {
  const src = table || SW.settings;
  if (src && src[setting.id]) return src[setting.id];
  return swTemplateEntry(setting);
}

function swEnsureWorkingEntry(setting) {
  if (SW.settings[setting.id]) return SW.settings[setting.id];
  const created = swTemplateEntry(setting);
  SW.settings[setting.id] = created;
  return created;
}

function swNormalizeEntryForCompare(entry) {
  if (!entry) return null;
  const out = { category: entry.category || "none" };
  if (Array.isArray(entry.knots) && entry.knots.length > 0) {
    out.knots = entry.knots.map(k => ({
      value: swInt(k.value),
      entropy: swInt(k.entropy),
      heat: swInt(k.heat)
    }));
  } else {
    const opts = {};
    const keys = Object.keys(entry.options || {}).sort();
    for (const k of keys) {
      const d = entry.options[k];
      opts[k] = { entropy: swInt(d && d.entropy), heat: swInt(d && d.heat) };
    }
    out.options = opts;
    if (entry.per_item) {
      out.per_item = {
        entropy: swInt(entry.per_item.entropy),
        heat: swInt(entry.per_item.heat)
      };
    }
  }
  return out;
}

function swEntriesEqual(a, b) {
  if (!a && !b) return true;
  if (!a || !b) return false;
  return JSON.stringify(swNormalizeEntryForCompare(a)) === JSON.stringify(swNormalizeEntryForCompare(b));
}

function swStableJson(v) {
  if (Array.isArray(v)) return "[" + v.map(swStableJson).join(",") + "]";
  if (v && typeof v === "object") {
    return "{" + Object.keys(v).sort().map(k => JSON.stringify(k) + ":" + swStableJson(v[k])).join(",") + "}";
  }
  return JSON.stringify(v === undefined ? null : v);
}

function swIsPlainObject(v) {
  return !!v && typeof v === "object" && !Array.isArray(v);
}

function swParseMinor(raw) {
  const m = /^(\d{1,4})\.(\d{1,4})$/.exec(String(raw === undefined || raw === null ? "" : raw).trim());
  return m ? [Number(m[1]), Number(m[2])] : null;
}

function swCmpMinor(a, b) {
  return a[0] !== b[0] ? a[0] - b[0] : a[1] - b[1];
}

function swStampProblems(stamp) {
  const bad = [];
  if (!swIsPlainObject(stamp)) return bad;
  if (!swParseMinor(stamp.created)) bad.push("created");
  if (!swParseMinor(stamp.updated)) bad.push("updated");
  if (stamp.certified !== null && stamp.certified !== undefined && !swParseMinor(stamp.certified)) bad.push("certified");
  if (stamp.note !== null && stamp.note !== undefined && (typeof stamp.note !== "string" || stamp.note.length > SW_NOTE_MAX)) bad.push("note");
  return bad;
}

function swStabilityState(stamp, targetMinor) {
  if (!swIsPlainObject(stamp)) return null;
  if (swStampProblems(stamp).length > 0) return { stable: false, freshness: "plain", badge: "invalid" };
  const created = swParseMinor(stamp.created);
  const updated = swParseMinor(stamp.updated);
  const certified = stamp.certified === null || stamp.certified === undefined ? null : swParseMinor(stamp.certified);
  const target = swParseMinor(targetMinor) || [65535, 65535];
  const stable = certified !== null && swCmpMinor(certified, updated) >= 0;
  let freshness = "plain";
  if (swCmpMinor(created, target) >= 0) freshness = "new";
  else if (swCmpMinor(updated, target) >= 0) freshness = "updated";
  let badge;
  if (freshness === "plain") badge = stable ? "none" : "experimental";
  else badge = stable ? freshness : freshness + "_experimental";
  return { stable, freshness, badge };
}

function swBadgeLabel(badge) {
  return SW_BADGE_LABELS[badge] || String(badge || "");
}

function swDerivedStamp(stamp) {
  if (!swIsPlainObject(stamp)) return null;
  const state = swStabilityState(stamp, SW.targetMinor);
  return Object.assign({
    created: stamp.created,
    updated: stamp.updated,
    certified: stamp.certified === undefined ? null : stamp.certified,
    note: typeof stamp.note === "string" ? stamp.note : ""
  }, state);
}

function swBuildBadgePreview(stamp) {
  const state = swStabilityState(stamp, SW.targetMinor);
  if (!state) return swEl("span", { className: "sw-tag sw-stab", "data-badge": "", textContent: "No stamp" });
  let cls = state.stable ? "fresh" : "exp";
  if (state.badge === "invalid") cls = "bad";
  else if (state.badge === "none") cls = "ok";
  return swEl("span", { className: "sw-tag sw-stab " + cls, "data-badge": state.badge, textContent: swBadgeLabel(state.badge) });
}

function swDocRow(id) {
  const rows = SW.doc && SW.doc.settings;
  return swIsPlainObject(rows) && Object.prototype.hasOwnProperty.call(rows, id) ? rows[id] : null;
}

function swBaseDocRow(id) {
  const rows = SW.baseDoc && SW.baseDoc.settings;
  return swIsPlainObject(rows) && Object.prototype.hasOwnProperty.call(rows, id) ? rows[id] : null;
}

function swPresentationOf(row) {
  if (!swIsPlainObject(row)) return null;
  const out = {};
  for (const [k, v] of Object.entries(row)) {
    if (SW_WEIGHT_KEYS.includes(k)) continue;
    if (k === "options" && swIsPlainObject(v)) {
      const opts = {};
      for (const [ok, ov] of Object.entries(v)) {
        const o = {};
        for (const [fk, fv] of Object.entries(ov || {})) {
          if (fk !== "entropy" && fk !== "heat") o[fk] = fv;
        }
        opts[ok] = o;
      }
      out.options = opts;
    } else {
      out[k] = v;
    }
  }
  return out;
}

function swRowPresentationEqual(a, b) {
  return swStableJson(swPresentationOf(a)) === swStableJson(swPresentationOf(b));
}

function swIdIsDirty(id) {
  if (!swEntriesEqual(SW.baselineSettings[id], SW.settings[id])) return true;
  return !swRowPresentationEqual(swBaseDocRow(id), swDocRow(id));
}

function swRecomputeDocDirty() {
  SW.docDirty.clear();
  if (!SW.doc || !SW.baseDoc) return;
  for (const k of SW_DOC_LEVEL_KEYS) {
    if (swStableJson(SW.doc[k]) !== swStableJson(SW.baseDoc[k])) SW.docDirty.add(k);
  }
}

function swDirtyCount() {
  return SW.dirtyIds.size + SW.docDirty.size;
}

function swRecomputeDirtyId(id) {
  if (swIdIsDirty(id)) SW.dirtyIds.add(id);
  else SW.dirtyIds.delete(id);
}

function swRecomputeAllDirty() {
  SW.dirtyIds.clear();
  const ids = new Set([
    ...Object.keys(SW.baselineSettings || {}),
    ...Object.keys(SW.settings || {}),
    ...Object.keys((SW.doc && SW.doc.settings) || {}),
    ...Object.keys((SW.baseDoc && SW.baseDoc.settings) || {})
  ]);
  for (const id of ids) {
    if (swIdIsDirty(id)) SW.dirtyIds.add(id);
  }
  swRecomputeDocDirty();
}

function swBindCategories() {
  if (SW.doc && Array.isArray(SW.doc.categories) && SW.doc.categories.length > 0) {
    SW.categories = SW.doc.categories;
  }
}

function swOverlayPresets(scorePresets) {
  const def = (SW.presets && SW.presets.default) || {};
  const sp = scorePresets || {};
  return {
    default: def,
    max_heat: Object.assign({}, def, sp.max_heat || {}),
    max_entropy: Object.assign({}, def, sp.max_entropy || {})
  };
}

function swEffectivePresets() {
  if (!SW.doc || !swIsPlainObject(SW.doc.score_presets) || SW.presetsFromDoc === null) return SW.presets;
  if (swStableJson(SW.doc.score_presets) === swStableJson(SW.presetsFromDoc)) return SW.presets;
  return swOverlayPresets(SW.doc.score_presets);
}

function swFindPage(pageId) {
  const pages = (SW.doc && Array.isArray(SW.doc.pages)) ? SW.doc.pages : [];
  return pages.find(p => p && p.id === pageId) || null;
}

function swFindSection(pageId, sectionId) {
  const page = swFindPage(pageId);
  const secs = page && Array.isArray(page.sections) ? page.sections : [];
  return secs.find(s => s && s.id === sectionId) || null;
}

function swApplyRowToCatalog(st, row, base) {
  if (!st || !swIsPlainObject(row)) return;
  const changed = k => !base || swStableJson(row[k]) !== swStableJson(base[k]);
  if (changed("label") && row.label !== undefined) st.label = String(row.label === null ? "" : row.label);
  if (changed("tip") && row.tip !== undefined) st.tip = String(row.tip === null ? "" : row.tip);
  if (changed("hidden") && row.hidden !== undefined) st.hidden = !!row.hidden;
  if (changed("needs_text") && row.needs_text !== undefined) st.needs_text = row.needs_text;
  if (changed("page") || changed("section") || changed("order")) {
    if (row.page !== undefined) st.page = row.page;
    if (row.section !== undefined) st.section = row.section;
    if (row.order !== undefined) st.order = row.order;
    if (base && (changed("page") || changed("section"))) {
      const page = swFindPage(row.page);
      const sec = swFindSection(row.page, row.section);
      if (page) st.major = page.label || page.id;
      if (sec) st.minor = sec.label || sec.heading || sec.id;
    }
  }
  if (changed("stability") && swIsPlainObject(row.stability)) st.stability = swDerivedStamp(row.stability);
  if (Array.isArray(st.options) && swIsPlainObject(row.options) && (st.kind === "choice" || st.kind === "multi")) {
    const baseOpts = base && swIsPlainObject(base.options) ? base.options : {};
    for (const o of st.options) {
      const r = row.options[o.value];
      if (!swIsPlainObject(r)) continue;
      const b = base ? (baseOpts[o.value] || {}) : null;
      const optChanged = k => !b || swStableJson(r[k]) !== swStableJson(b[k]);
      if (optChanged("label") && r.label !== undefined) o.label = String(r.label === null ? "" : r.label);
      if (optChanged("tip") && r.tip !== undefined) o.tip = String(r.tip === null ? "" : r.tip);
      if (optChanged("hidden") && r.hidden !== undefined) o.hidden = !!r.hidden;
      if (optChanged("stability") && swIsPlainObject(r.stability)) o.stability = swDerivedStamp(r.stability);
    }
  }
}

function swSyncCatalogFromDoc(id) {
  const st = SW.catalogById.get(id);
  const orig = SW.catalogOrig.get(id);
  if (!st || !orig) return;
  for (const k of ["label", "tip", "hidden", "page", "section", "order", "needs_text", "major", "minor", "stability", "options"]) {
    if (orig[k] === undefined) delete st[k];
    else st[k] = swClone(orig[k]);
  }
  const row = swDocRow(id);
  if (row) swApplyRowToCatalog(st, row, swBaseDocRow(id) || {});
}

function swStripLocked(obj) {
  if (!swIsPlainObject(obj)) return;
  for (const k of SW_LOCKED_KEYS) delete obj[k];
}

function swBuildSaveDoc() {
  const draft = swClone(SW.doc) || {};
  const rows = swIsPlainObject(draft.settings) ? draft.settings : {};
  for (const row of Object.values(rows)) {
    swStripLocked(row);
    if (row && swIsPlainObject(row.options)) {
      for (const opt of Object.values(row.options)) swStripLocked(opt);
    }
  }
  for (const [id, entry] of Object.entries(SW.settings || {})) {
    const row = rows[id];
    if (!swIsPlainObject(row) || !entry) continue;
    row.category = entry.category || "none";
    row.knots = Array.isArray(entry.knots) && entry.knots.length > 0
      ? swSortedKnots(entry.knots).map(k => ({ value: swInt(k.value), entropy: swInt(k.entropy), heat: swInt(k.heat) }))
      : null;
    row.per_item = entry.per_item
      ? { entropy: swInt(entry.per_item.entropy), heat: swInt(entry.per_item.heat) }
      : null;
    if (swIsPlainObject(row.options)) {
      for (const [k, opt] of Object.entries(row.options)) {
        if (!swIsPlainObject(opt)) continue;
        const d = entry.options && entry.options[k];
        opt.entropy = swInt(d && d.entropy);
        opt.heat = swInt(d && d.heat);
      }
    }
  }
  return draft;
}

function swErrorSettingId(line) {
  const s = String(line || "");
  const m = /settings\.([A-Za-z0-9_]+)/.exec(s) || /^\s*([A-Za-z0-9_]+)[:.]/.exec(s);
  const id = m ? m[1] : "";
  return id && SW.catalogById.has(id) ? id : "";
}

function swRenderSaveErrors() {
  const box = SW.dom && SW.dom.errorBox;
  if (!box) return;
  const lines = Array.isArray(SW.saveErrors) ? SW.saveErrors : [];
  box.hidden = lines.length === 0;
  if (lines.length === 0) {
    box.replaceChildren();
    return;
  }
  const items = lines.map(line => {
    const sid = swErrorSettingId(line);
    if (!sid) return swEl("li", { textContent: line });
    return swEl("li", null, swEl("button", {
      type: "button",
      className: "sw-err-link",
      "data-setting": sid,
      textContent: line,
      onclick: () => swSelectSetting(sid)
    }));
  });
  box.replaceChildren(
    swEl("div", { className: "sw-err-head", textContent: `Not saved. ${SW_FILE} was left unchanged and your edits are kept.` }),
    swEl("ul", null, ...items)
  );
}

function swSetStatus(text, kind) {
  SW.statusText = text || "";
  SW.statusKind = kind || "";
  if (SW.dom && SW.dom.status) {
    SW.dom.status.textContent = SW.statusText;
    SW.dom.status.className = "sw-status" + (SW.statusKind ? " " + SW.statusKind : "");
  }
}

function swKnotDuplicateValues(knots) {
  const counts = new Map();
  for (const k of knots || []) {
    const v = swInt(k.value);
    counts.set(v, (counts.get(v) || 0) + 1);
  }
  const dups = new Set();
  for (const [v, c] of counts.entries()) {
    if (c > 1) dups.add(v);
  }
  return dups;
}

function swValidationErrors() {
  const badIds = new Set();
  for (const key of SW.invalidInputs.keys()) {
    const sid = key.split(":")[0];
    if (sid) badIds.add(sid);
  }
  for (const st of SW.catalog) {
    if (st.kind !== "number" && !st.is_slider) continue;
    const entry = SW.settings[st.id];
    if (!entry) continue;
    if (!Array.isArray(entry.knots) || entry.knots.length === 0) {
      badIds.add(st.id);
      continue;
    }
    if (swKnotDuplicateValues(entry.knots).size > 0) badIds.add(st.id);
  }
  return Array.from(badIds);
}

function swBuildPillChildren(setting, entry) {
  const formatted = swFormatBadges(setting, entry);
  const out = [];
  if (formatted.entropy) {
    out.push(
      swEl(
        "span",
        { className: "sw-pill entropy", title: "Entropy: " + formatted.entropy },
        swSvgIcon("dice", 12),
        swEl("span", { textContent: formatted.entropy })
      )
    );
  }
  if (formatted.heat) {
    out.push(
      swEl(
        "span",
        { className: "sw-pill heat", title: "Heat: " + formatted.heat },
        swSvgIcon("flame", 12),
        swEl("span", { textContent: formatted.heat })
      )
    );
  }
  return out;
}

function swBuildDeltaPreviewChildren(delta, perItem) {
  const e = swInt(delta && delta.entropy);
  const h = swInt(delta && delta.heat);
  const suffix = perItem ? " / item" : "";
  const out = [];
  if (e !== 0) {
    out.push(
      swEl(
        "span",
        { className: "sw-pill entropy" },
        swSvgIcon("dice", 11),
        swEl("span", { textContent: swFormatSigned(e) + suffix })
      )
    );
  }
  if (h !== 0) {
    out.push(
      swEl(
        "span",
        { className: "sw-pill heat" },
        swSvgIcon("flame", 11),
        swEl("span", { textContent: swFormatSigned(h) + suffix })
      )
    );
  }
  if (out.length === 0) {
    out.push(swEl("span", { className: "soft", textContent: "0 / 0" }));
  }
  return out;
}

function swCategoryLabel(catId) {
  const found = (SW.categories || []).find(c => c.id === catId);
  return found ? found.label : catId;
}

function swRefreshScoreboard() {
  if (!SW.dom) return;
  const summary = swComputeSummary(SW.catalog, SW.settings, swEffectivePresets());
  const def = summary.default;
  const max = summary.max;
  const defOk = def.entropy === 0 && def.heat === 0 && def.entropyRaw === 0 && def.heatRaw === 0;
  const maxExact = max.entropy === 100 && max.heat === 100 && max.entropyRaw === 100 && max.heatRaw === 100;
  const maxClampedOnly = max.entropy === 100 && max.heat === 100 && !maxExact;

  const defRawNote = (def.entropyRaw !== def.entropy || def.heatRaw !== def.heat)
    ? ` (raw ${def.entropyRaw}/${def.heatRaw})`
    : "";
  const defText = `Default: ${def.entropy} / ${def.heat}${defRawNote}`;
  if (SW.dom.defaultPill) {
    SW.dom.defaultPill.className = "sw-pill " + (defOk ? "ok" : "bad");
    SW.dom.defaultPill.replaceChildren(
      swSvgIcon("dice", 12),
      swSvgIcon("flame", 12),
      swEl("span", { textContent: defText })
    );
  }

  const maxRawNote = (max.entropyRaw !== max.entropy || max.heatRaw !== max.heat)
    ? ` (raw ${max.entropyRaw}/${max.heatRaw})`
    : "";
  const maxText = `Max: ${max.entropy} / ${max.heat}${maxRawNote}`;
  if (SW.dom.maxPill) {
    SW.dom.maxPill.className = "sw-pill " + (maxExact ? "ok" : (maxClampedOnly ? "warn" : "bad"));
    SW.dom.maxPill.replaceChildren(
      swSvgIcon("dice", 12),
      swSvgIcon("flame", 12),
      swEl("span", { textContent: maxText })
    );
  }

  if (SW.dom.catBreakdown) {
    const meCats = summary.maxEntropy ? summary.maxEntropy.categories : {};
    const chips = SW_ENTROPY_CATS.map(cid => {
      const val = swInt(meCats[cid]);
      const defVal = swInt(def.categories[cid]);
      const title = `${swCategoryLabel(cid)}: Max Entropy ${val}, Default ${defVal}`;
      return swEl("span", {
        className: "sw-pill" + (val === 0 ? " dim" : " entropy"),
        title,
        textContent: `${swCategoryLabel(cid)}: ${val}`
      });
    });
    SW.dom.catBreakdown.replaceChildren(
      swEl("span", { className: "soft", textContent: "Max Entropy categories:" }),
      ...chips
    );
  }

  const dirtyCount = swDirtyCount();
  if (SW.dom.unsavedPill) {
    SW.dom.unsavedPill.className = "sw-pill " + (dirtyCount > 0 ? "warn" : "dim");
    SW.dom.unsavedPill.textContent = dirtyCount + " unsaved";
  }

  const mapped = SW.catalog.filter(st => !!SW.settings[st.id]).length;
  if (SW.dom.countsPill) {
    SW.dom.countsPill.className = "sw-pill dim";
    SW.dom.countsPill.textContent = `${mapped}/${SW.catalog.length} mapped`;
  }

  if (SW.dom.pathEl) {
    SW.dom.pathEl.textContent = SW.weightsPath || "(no weights_path)";
    SW.dom.pathEl.title = SW.weightsPath || "";
  }

  const badIds = swValidationErrors();
  if (SW.dom.resetBtn) SW.dom.resetBtn.disabled = SW.saving || dirtyCount === 0;
  if (SW.dom.saveBtn) {
    const blocked = !SW.loaded || SW.loadFailed || SW.loading || SW.saving || SW.reloadQueued || badIds.length > 0;
    SW.dom.saveBtn.disabled = blocked;
    SW.dom.saveBtn.classList.toggle("on", !blocked && (dirtyCount > 0 || !SW.found));
    SW.dom.saveBtn.textContent = SW.saving ? "Saving..." : "Save";
  }

  const editedChip = SW.dom.quickChips && SW.dom.quickChips.get("edited");
  if (editedChip) {
    editedChip.textContent = dirtyCount > 0 ? `Edited (${dirtyCount})` : "Edited";
  }
}

function swPositionTooltip(anchor) {
  const tip = SW.dom && SW.dom.tooltip;
  if (!tip || !anchor) return;
  const vw = (typeof window !== "undefined" && window.innerWidth) || 1024;
  const vh = (typeof window !== "undefined" && window.innerHeight) || 768;
  const rect = typeof anchor.getBoundingClientRect === "function"
    ? anchor.getBoundingClientRect()
    : { left: 20, right: 42, top: 20, bottom: 42 };
  const w = tip.offsetWidth || 340;
  const h = tip.offsetHeight || 120;
  const left = Math.max(8, Math.min(rect.right - w, vw - w - 8));
  let top = rect.bottom + 6;
  if (top + h > vh - 8) top = Math.max(8, rect.top - h - 6);
  tip.style.left = Math.round(left) + "px";
  tip.style.top = Math.round(top) + "px";
}

function swRenderTooltipContent(setting) {
  const tip = SW.dom && SW.dom.tooltip;
  if (!tip || !setting) return;
  const entry = swDisplayEntry(setting, SW.settings);
  const pills = swBuildPillChildren(setting, entry);
  const scoreStrip = pills.length > 0
    ? swEl("div", { className: "sw-tip-scores" }, ...pills)
    : swEl("div", { className: "sw-tip-scores" }, swEl("span", { className: "sw-pill dim", textContent: "No score delta" }));
  tip.replaceChildren(
    swEl("div", { className: "sw-tip-head" },
      swEl("span", { className: "sw-tip-title", textContent: setting.label }),
      swEl("code", { className: "sw-card-id", textContent: setting.id })
    ),
    scoreStrip,
    swEl("div", { className: "sw-tip-body", textContent: setting.tip || "No description." })
  );
}

function swShowTooltip(setting, anchor, pinned) {
  const tip = SW.dom && SW.dom.tooltip;
  if (!tip || !setting) return;
  if (SW.tipAnchor && SW.tipAnchor !== anchor) SW.tipAnchor.classList.remove("on");
  SW.tipSettingId = setting.id;
  SW.tipAnchor = anchor;
  if (pinned !== undefined) SW.tipPinned = !!pinned;
  if (anchor) anchor.classList.toggle("on", SW.tipPinned);
  swRenderTooltipContent(setting);
  tip.hidden = false;
  swPositionTooltip(anchor);
}

function swHideTooltip() {
  const tip = SW.dom && SW.dom.tooltip;
  if (SW.tipAnchor) SW.tipAnchor.classList.remove("on");
  SW.tipSettingId = "";
  SW.tipPinned = false;
  SW.tipAnchor = null;
  if (tip) tip.hidden = true;
}

function swBuildMetricPill(setting, entry, kind) {
  const formatted = swFormatBadges(setting, entry);
  if (kind === "entropy" && formatted.entropy) {
    return swEl(
      "span",
      { className: "sw-pill entropy", title: "Entropy: " + formatted.entropy },
      swSvgIcon("dice", 12),
      swEl("span", { textContent: formatted.entropy })
    );
  }
  if (kind === "heat" && formatted.heat) {
    return swEl(
      "span",
      { className: "sw-pill heat", title: "Heat: " + formatted.heat },
      swSvgIcon("flame", 12),
      swEl("span", { textContent: formatted.heat })
    );
  }
  return swEl("span", { className: "soft", textContent: "—" });
}

function swSyncRowDom(settingId, badIds) {
  const st = SW.catalogById.get(settingId);
  const refs = SW.rowRefs.get(settingId);
  if (!st || !refs || !refs.row) return;
  const entry = swDisplayEntry(st, SW.settings);
  const isDirty = SW.dirtyIds.has(settingId);
  const isMapped = !!SW.settings[settingId];
  const badSet = badIds || new Set(swValidationErrors());
  const isInvalid = badSet.has(settingId);
  refs.row.classList.toggle("sel", SW.selectedId === settingId);
  refs.row.classList.toggle("dirty", isDirty);
  refs.row.classList.toggle("invalid", isInvalid);
  if (refs.catCell) {
    const catId = entry.category || "none";
    refs.catCell.textContent = swCategoryLabel(catId);
    refs.catCell.className = "sw-row-cat" + (catId === "none" ? " soft" : "");
  }
  if (refs.entropyCell) refs.entropyCell.replaceChildren(swBuildMetricPill(st, entry, "entropy"));
  if (refs.heatCell) refs.heatCell.replaceChildren(swBuildMetricPill(st, entry, "heat"));
  if (refs.labelEl) refs.labelEl.textContent = st.label || st.id;
  if (refs.sectionCell) refs.sectionCell.textContent = swSectionText(st) || "—";
  if (refs.hiddenTag) {
    refs.hiddenTag.hidden = !st.hidden;
    refs.hiddenTag.textContent = st.hidden ? "Hidden" : "";
  }
  if (refs.stabCell) refs.stabCell.replaceChildren(...swBuildRowStabTags(st));
  if (refs.unmappedTag) {
    refs.unmappedTag.hidden = isMapped;
    refs.unmappedTag.textContent = isMapped ? "" : "Unmapped";
  }
  if (refs.dirtyTag) {
    refs.dirtyTag.hidden = !isDirty;
    refs.dirtyTag.textContent = isDirty ? "Edited" : "";
  }
  if (refs.invalidTag) {
    refs.invalidTag.hidden = !isInvalid;
    refs.invalidTag.textContent = isInvalid ? "Invalid" : "";
  }
}

function swSyncValidityDom(settingId, badIds) {
  const badSet = badIds || new Set(swValidationErrors());
  const isInvalid = badSet.has(settingId);
  const refs = SW.cardRefs.get(settingId);
  if (refs) {
    if (refs.card && refs.card.classList) refs.card.classList.toggle("invalid", isInvalid);
    if (refs.invalidTag) {
      refs.invalidTag.hidden = !isInvalid;
      refs.invalidTag.textContent = isInvalid ? "Invalid" : "";
    }
  }
  const rRefs = SW.rowRefs.get(settingId);
  if (rRefs) {
    if (rRefs.row && rRefs.row.classList) rRefs.row.classList.toggle("invalid", isInvalid);
    if (rRefs.invalidTag) {
      rRefs.invalidTag.hidden = !isInvalid;
      rRefs.invalidTag.textContent = isInvalid ? "Invalid" : "";
    }
  }
}

function swUpdateCardInPlace(settingId, rowKey, delta, isPerItem) {
  const st = SW.catalogById.get(settingId);
  if (!st) return;
  swRecomputeDirtyId(settingId);
  const badIds = new Set(swValidationErrors());
  const entry = swDisplayEntry(st, SW.settings);
  const isDirty = SW.dirtyIds.has(settingId);
  const isMapped = !!SW.settings[settingId];
  const isInvalid = badIds.has(settingId);
  const refs = SW.cardRefs.get(settingId);
  if (refs) {
    refs.card.classList.toggle("dirty", isDirty);
    refs.card.classList.toggle("invalid", isInvalid);
    if (refs.dirtyTag) {
      refs.dirtyTag.hidden = !isDirty;
      refs.dirtyTag.textContent = isDirty ? "Edited" : "";
    }
    if (refs.unmappedTag) {
      refs.unmappedTag.hidden = isMapped;
      refs.unmappedTag.textContent = isMapped ? "" : "Unmapped";
    }
    if (refs.invalidTag) {
      refs.invalidTag.hidden = !isInvalid;
      refs.invalidTag.textContent = isInvalid ? "Invalid" : "";
    }
    if (refs.headBadges) {
      refs.headBadges.replaceChildren(...swBuildPillChildren(st, entry));
    }
    if (refs.titleEl) refs.titleEl.textContent = st.label || st.id;
    if (refs.headStab) {
      const row = swDocRow(settingId);
      refs.headStab.replaceChildren(swBuildBadgePreview(row ? row.stability : null));
    }
    if (rowKey && refs.rowPreviews.has(rowKey)) {
      const box = refs.rowPreviews.get(rowKey);
      box.replaceChildren(...swBuildDeltaPreviewChildren(delta, !!isPerItem));
    }
    if (st.kind === "number" || st.is_slider) {
      const dups = swKnotDuplicateValues(entry.knots);
      if (refs.knotRows) {
        for (const kr of refs.knotRows) {
          const val = swInt(kr.knot.value);
          const isDup = dups.has(val);
          if (kr.valInput) kr.valInput.classList.toggle("bad", isDup || SW.invalidInputs.has(`${settingId}:kval:${kr.idx}`));
          if (kr.roleCell) kr.roleCell.replaceChildren(...swBuildKnotRoleTags(st, val, isDup));
        }
      }
    }
  }
  swSyncRowDom(settingId, badIds);
  if (SW.tipSettingId === settingId) {
    swRenderTooltipContent(st);
  }
  swRefreshScoreboard();
}

function swBuildKnotRoleTags(setting, val, isDup) {
  const tags = [];
  if (setting.min !== undefined && val === swInt(setting.min)) tags.push(swEl("span", { className: "sw-tag", textContent: "min" }));
  if (typeof setting.default === "number" && val === swInt(setting.default)) tags.push(swEl("span", { className: "sw-tag def", textContent: "default" }));
  if (setting.max !== undefined && val === swInt(setting.max)) tags.push(swEl("span", { className: "sw-tag", textContent: "max" }));
  if (tags.length === 0) tags.push(swEl("span", { className: "sw-tag", textContent: "custom" }));
  if (isDup) tags.push(swEl("span", { className: "sw-tag bad", textContent: "duplicate" }));
  return tags;
}

function swParseStrictInt(raw) {
  const s = String(raw === undefined || raw === null ? "" : raw).trim();
  if (!/^-?\d+$/.test(s)) return null;
  const n = Number(s);
  if (!Number.isSafeInteger(n)) return null;
  return n === 0 ? 0 : n;
}

function swBindIntInput(input, invalidKey, onCommit) {
  const settingId = String(invalidKey || "").split(":")[0];
  input.addEventListener("input", () => {
    const s = String(input.value || "").trim();
    if (s === "" || s === "-") {
      SW.invalidInputs.delete(invalidKey);
      input.classList.remove("bad");
      input.classList.remove("nonzero");
      onCommit(0, true);
      return;
    }
    const parsed = swParseStrictInt(s);
    if (parsed === null) {
      SW.invalidInputs.set(invalidKey, true);
      input.classList.add("bad");
      if (settingId) swSyncValidityDom(settingId);
      swRefreshScoreboard();
      return;
    }
    SW.invalidInputs.delete(invalidKey);
    input.classList.remove("bad");
    input.classList.toggle("nonzero", parsed !== 0);
    onCommit(parsed, true);
  });
  input.addEventListener("change", () => {
    const s = String(input.value || "").trim();
    const parsed = s === "" ? 0 : swParseStrictInt(s);
    if (parsed === null) {
      SW.invalidInputs.set(invalidKey, true);
      input.classList.add("bad");
      if (settingId) swSyncValidityDom(settingId);
      swRefreshScoreboard();
      return;
    }
    SW.invalidInputs.delete(invalidKey);
    input.classList.remove("bad");
    input.classList.toggle("nonzero", parsed !== 0);
    input.value = String(parsed);
    onCommit(parsed, false);
  });
}

function swPickNewKnotValue(setting, knots) {
  const existing = new Set((knots || []).map(k => swInt(k.value)));
  const min = setting.min !== undefined ? swInt(setting.min) : 0;
  const max = setting.max !== undefined ? swInt(setting.max) : 100;
  const step = Math.max(1, swInt(setting.step) || 1);
  if (typeof setting.default === "number") {
    const d = swClamp(setting.default, min, max);
    if (!existing.has(d)) return d;
  }
  const sorted = swSortedKnots(knots || []);
  let bestVal = null;
  let bestGap = -1;
  for (let i = 0; i < sorted.length - 1; i++) {
    const a = swInt(sorted[i].value);
    const b = swInt(sorted[i + 1].value);
    const gap = b - a;
    if (gap > bestGap && gap >= 2) {
      const mid = Math.trunc((a + b) / 2);
      if (!existing.has(mid)) {
        bestGap = gap;
        bestVal = mid;
      }
    }
  }
  if (bestVal !== null) return bestVal;
  for (let v = min; v <= max; v += step) {
    if (!existing.has(v)) return v;
  }
  for (let v = min; v <= max; v++) {
    if (!existing.has(v)) return v;
  }
  return (sorted.length > 0 ? swInt(sorted[sorted.length - 1].value) : min) + 1;
}

function swBuildEditor(setting, refs) {
  const entry = swDisplayEntry(setting, SW.settings);
  if (setting.kind === "number" || setting.is_slider) {
    const knots = Array.isArray(entry.knots) ? entry.knots : [];
    const dups = swKnotDuplicateValues(knots);
    const minStr = setting.min !== undefined ? String(setting.min) : "0";
    const maxStr = setting.max !== undefined ? String(setting.max) : "100";
    const stepStr = setting.step !== undefined ? String(setting.step) : "1";
    const metaParts = [
      swEl("span", { textContent: `Range: ${minStr}..${maxStr}${setting.min_label ? " (" + setting.min_label + ")" : ""}` }),
      swEl("span", { textContent: `Step: ${stepStr}` }),
      swEl("span", { textContent: `Default: ${setting.default}` }),
      swEl("span", { textContent: `Knots: ${knots.length}` })
    ];
    const addBtn = swEl("button", {
      type: "button",
      className: "sw-add-knot",
      textContent: knots.length === 0 ? "+ Seed knots" : "+ Add knot",
      onclick: () => {
        const w = swEnsureWorkingEntry(setting);
        if (!Array.isArray(w.knots) || w.knots.length === 0) {
          w.knots = swSeedKnotValues(setting);
        } else {
          const val = swPickNewKnotValue(setting, w.knots);
          const d = swEvalKnots(w.knots, val);
          w.knots.push({ value: val, entropy: d.entropy, heat: d.heat });
          w.knots = swSortedKnots(w.knots);
        }
        swRecomputeDirtyId(setting.id);
        swRefreshCardDom(setting.id);
        swRefreshScoreboard();
      }
    });
    const metaBar = swEl("div", { className: "sw-slider-meta" }, ...metaParts, addBtn);
    if (knots.length === 0) {
      return swEl("div", { className: "sw-slider-wrap" },
        metaBar,
        swEl("div", { className: "soft", textContent: "No knots defined. Click + Seed knots to initialize [min, default, max]." })
      );
    }
    const knotRows = [];
    const bodyRows = knots.map((k, idx) => {
      const rowKey = "knot:" + idx;
      const valInput = swEl("input", {
        type: "number",
        step: stepStr,
        min: setting.min !== undefined ? setting.min : undefined,
        max: setting.max !== undefined ? setting.max : undefined,
        className: "sw-num-input sw-inp-kval" + (dups.has(swInt(k.value)) ? " bad" : ""),
        value: String(swInt(k.value)),
        "data-setting": setting.id,
        "data-knot-idx": String(idx),
        "data-field": "value"
      });
      const entInput = swEl("input", {
        type: "number",
        step: "1",
        className: "sw-num-input sw-inp-entropy" + (swInt(k.entropy) !== 0 ? " nonzero" : ""),
        value: String(swInt(k.entropy)),
        "data-setting": setting.id,
        "data-knot-idx": String(idx),
        "data-field": "entropy"
      });
      const heatInput = swEl("input", {
        type: "number",
        step: "1",
        className: "sw-num-input sw-inp-heat" + (swInt(k.heat) !== 0 ? " nonzero" : ""),
        value: String(swInt(k.heat)),
        "data-setting": setting.id,
        "data-knot-idx": String(idx),
        "data-field": "heat"
      });
      const preview = swEl("div", { className: "sw-row-preview" }, ...swBuildDeltaPreviewChildren(k, false));
      const roleCell = swEl("td", null, ...swBuildKnotRoleTags(setting, swInt(k.value), dups.has(swInt(k.value))));
      refs.rowPreviews.set(rowKey, preview);
      knotRows.push({ idx, knot: k, valInput, roleCell });

      valInput.addEventListener("input", () => {
        const s = String(valInput.value || "").trim();
        const parsed = swParseStrictInt(s);
        if (parsed === null) {
          SW.invalidInputs.set(`${setting.id}:kval:${idx}`, true);
          valInput.classList.add("bad");
          swSyncValidityDom(setting.id);
          swRefreshScoreboard();
          return;
        }
        SW.invalidInputs.delete(`${setting.id}:kval:${idx}`);
        const w = swEnsureWorkingEntry(setting);
        const target = w.knots[idx];
        if (target) target.value = parsed;
        swUpdateCardInPlace(setting.id, rowKey, target, false);
      });
      valInput.addEventListener("change", () => {
        const parsed = swParseStrictInt(valInput.value);
        if (parsed === null) {
          SW.invalidInputs.set(`${setting.id}:kval:${idx}`, true);
          valInput.classList.add("bad");
          swSyncValidityDom(setting.id);
          swRefreshScoreboard();
          return;
        }
        SW.invalidInputs.delete(`${setting.id}:kval:${idx}`);
        const clamped = setting.min !== undefined && setting.max !== undefined
          ? swClamp(parsed, swInt(setting.min), swInt(setting.max))
          : parsed;
        valInput.value = String(clamped);
        const w = swEnsureWorkingEntry(setting);
        const target = w.knots[idx];
        if (target) target.value = clamped;
        const orderChanged = w.knots.some((item, j) => j > 0 && swInt(w.knots[j - 1].value) > swInt(item.value));
        if (orderChanged && swKnotDuplicateValues(w.knots).size === 0) {
          w.knots = swSortedKnots(w.knots);
          swRecomputeDirtyId(setting.id);
          swRefreshCardDom(setting.id);
          swRefreshScoreboard();
          return;
        }
        swUpdateCardInPlace(setting.id, rowKey, target, false);
      });

      swBindIntInput(entInput, `${setting.id}:kent:${idx}`, n => {
        const w = swEnsureWorkingEntry(setting);
        if (w.knots[idx]) w.knots[idx].entropy = n;
        swUpdateCardInPlace(setting.id, rowKey, w.knots[idx], false);
      });
      swBindIntInput(heatInput, `${setting.id}:kheat:${idx}`, n => {
        const w = swEnsureWorkingEntry(setting);
        if (w.knots[idx]) w.knots[idx].heat = n;
        swUpdateCardInPlace(setting.id, rowKey, w.knots[idx], false);
      });

      const rmBtn = swEl("button", {
        type: "button",
        className: "sw-rm-knot",
        textContent: "- Remove",
        disabled: knots.length <= 1,
        onclick: () => {
          const w = swEnsureWorkingEntry(setting);
          if (!Array.isArray(w.knots) || w.knots.length <= 1) return;
          w.knots.splice(idx, 1);
          swRecomputeDirtyId(setting.id);
          swRefreshCardDom(setting.id);
          swRefreshScoreboard();
        }
      });
      return swEl("tr", null,
        swEl("td", null, valInput),
        roleCell,
        swEl("td", null, entInput),
        swEl("td", null, heatInput),
        swEl("td", null, preview),
        swEl("td", null, rmBtn)
      );
    });
    refs.knotRows = knotRows;
    return swEl("div", { className: "sw-slider-wrap" },
      metaBar,
      swEl("table", { className: "sw-table" },
        swEl("thead", null,
          swEl("tr", null,
            swEl("th", { textContent: "Value" }),
            swEl("th", { textContent: "Role" }),
            swEl("th", { textContent: "Entropy" }),
            swEl("th", { textContent: "Heat" }),
            swEl("th", { textContent: "Preview" }),
            swEl("th", { textContent: "" })
          )
        ),
        swEl("tbody", null, ...bodyRows)
      )
    );
  }

  if (setting.kind === "multi" || setting.kind === "list" || setting.per_item) {
    const pi = entry.per_item || { entropy: 0, heat: 0 };
    const rowKey = "per_item";
    const entInput = swEl("input", {
      type: "number",
      step: "1",
      className: "sw-num-input sw-inp-entropy" + (swInt(pi.entropy) !== 0 ? " nonzero" : ""),
      value: String(swInt(pi.entropy)),
      "data-setting": setting.id,
      "data-field": "per_item_entropy"
    });
    const heatInput = swEl("input", {
      type: "number",
      step: "1",
      className: "sw-num-input sw-inp-heat" + (swInt(pi.heat) !== 0 ? " nonzero" : ""),
      value: String(swInt(pi.heat)),
      "data-setting": setting.id,
      "data-field": "per_item_heat"
    });
    const preview = swEl("div", { className: "sw-row-preview" }, ...swBuildDeltaPreviewChildren(pi, true));
    refs.rowPreviews.set(rowKey, preview);

    swBindIntInput(entInput, `${setting.id}:pi:e`, n => {
      const w = swEnsureWorkingEntry(setting);
      if (!w.per_item) w.per_item = { entropy: 0, heat: 0 };
      if (!w.options) w.options = {};
      w.per_item.entropy = n;
      swUpdateCardInPlace(setting.id, rowKey, w.per_item, true);
    });
    swBindIntInput(heatInput, `${setting.id}:pi:h`, n => {
      const w = swEnsureWorkingEntry(setting);
      if (!w.per_item) w.per_item = { entropy: 0, heat: 0 };
      if (!w.options) w.options = {};
      w.per_item.heat = n;
      swUpdateCardInPlace(setting.id, rowKey, w.per_item, true);
    });

    const noteParts = [`Default count: ${setting.default_count !== undefined ? setting.default_count : 0}`];
    if (setting.max_items !== undefined) noteParts.push(`Max items: ${setting.max_items}`);
    const kids = [
      swEl("div", { className: "sw-peritem-row" },
        swEl("span", { className: "soft", textContent: noteParts.join(" · ") }),
        swEl("label", { className: "sw-peritem-field" }, swEl("span", { textContent: "Entropy / item" }), entInput),
        swEl("label", { className: "sw-peritem-field" }, swEl("span", { textContent: "Heat / item" }), heatInput),
        preview
      )
    ];
    if (Array.isArray(setting.options) && setting.options.length > 0) {
      kids.push(
        swEl("details", { className: "sw-choices-ref" },
          swEl("summary", { textContent: `Choices (${setting.options.length})` }),
          swEl("div", { className: "sw-choices-grid" },
            ...setting.options.map(o =>
              swEl("span", {
                className: "sw-tag" + (o.is_default ? " def" : ""),
                title: o.tip || o.value,
                textContent: `${o.label} (${o.value})`
              })
            )
          )
        )
      );
    }
    return swEl("div", { className: "sw-peritem-wrap" }, ...kids);
  }

  const schemaOpts = Array.isArray(setting.options) ? setting.options.slice() : [];
  const seenKeys = new Set(schemaOpts.map(o => o.value));
  const extraOpts = Object.keys(entry.options || {})
    .filter(k => !seenKeys.has(k))
    .map(k => ({ value: k, label: k, tip: "", hidden: false, is_default: false, extra: true }));
  const allOpts = [...schemaOpts, ...extraOpts];
  const trs = allOpts.map(opt => {
    const d = (entry.options && entry.options[opt.value]) || { entropy: 0, heat: 0 };
    const rowKey = "opt:" + opt.value;
    const entInput = swEl("input", {
      type: "number",
      step: "1",
      className: "sw-num-input sw-inp-entropy" + (swInt(d.entropy) !== 0 ? " nonzero" : ""),
      value: String(swInt(d.entropy)),
      "data-setting": setting.id,
      "data-opt": opt.value,
      "data-field": "entropy"
    });
    const heatInput = swEl("input", {
      type: "number",
      step: "1",
      className: "sw-num-input sw-inp-heat" + (swInt(d.heat) !== 0 ? " nonzero" : ""),
      value: String(swInt(d.heat)),
      "data-setting": setting.id,
      "data-opt": opt.value,
      "data-field": "heat"
    });
    const preview = swEl("div", { className: "sw-row-preview" }, ...swBuildDeltaPreviewChildren(d, false));
    refs.rowPreviews.set(rowKey, preview);

    swBindIntInput(entInput, `${setting.id}:opt:${opt.value}:e`, n => {
      const w = swEnsureWorkingEntry(setting);
      if (!w.options) w.options = {};
      if (!w.options[opt.value]) w.options[opt.value] = { entropy: 0, heat: 0 };
      w.options[opt.value].entropy = n;
      swUpdateCardInPlace(setting.id, rowKey, w.options[opt.value], false);
    });
    swBindIntInput(heatInput, `${setting.id}:opt:${opt.value}:h`, n => {
      const w = swEnsureWorkingEntry(setting);
      if (!w.options) w.options = {};
      if (!w.options[opt.value]) w.options[opt.value] = { entropy: 0, heat: 0 };
      w.options[opt.value].heat = n;
      swUpdateCardInPlace(setting.id, rowKey, w.options[opt.value], false);
    });

    const tags = [];
    if (opt.is_default) tags.push(swEl("span", { className: "sw-tag def", textContent: "default" }));
    if (opt.hidden) tags.push(swEl("span", { className: "sw-tag hid", textContent: "hidden" }));
    if (opt.extra) tags.push(swEl("span", { className: "sw-tag bad", textContent: "extra" }));

    return swEl("tr", null,
      swEl("td", { title: opt.tip || "" }, opt.label || opt.value),
      swEl("td", null, swEl("code", { className: "sw-card-id", textContent: opt.value })),
      swEl("td", null, ...tags),
      swEl("td", null, entInput),
      swEl("td", null, heatInput),
      swEl("td", null, preview)
    );
  });

  return swEl("table", { className: "sw-table" },
    swEl("thead", null,
      swEl("tr", null,
        swEl("th", { textContent: "Option" }),
        swEl("th", { textContent: "Key" }),
        swEl("th", { textContent: "Tags" }),
        swEl("th", { textContent: "Entropy" }),
        swEl("th", { textContent: "Heat" }),
        swEl("th", { textContent: "Preview" })
      )
    ),
    swEl("tbody", null, ...trs)
  );
}

function swBuildRustSection(setting) {
  const rows = [];
  const addField = (label, fieldKey, valNode) => {
    rows.push(swEl("dt", { textContent: label }));
    rows.push(swEl("dd", { "data-rust-field": fieldKey }, valNode));
  };
  const wire = Array.isArray(SW.readOnlyWire) && SW.readOnlyWire.length > 0 ? SW.readOnlyWire : SW_WIRE_KEYS;
  for (const key of wire) {
    if (key === "id") {
      addField("id", "id", swEl("code", { className: "sw-card-id", textContent: setting.id || "" }));
    } else if (key === "default") {
      addField("default", "default", swFormatRustDefault(setting));
    } else if (key === "deps") {
      const depsList = Array.isArray(setting.deps) ? setting.deps : [];
      addField("deps", "deps", depsList.length > 0 ? depsList.join("\n") : "(none)");
    } else if (key === "unsupported") {
      addField("unsupported", "unsupported", String(!!setting.unsupported));
    } else {
      const v = setting[key];
      addField(key, key, v === undefined || v === null ? "" : String(v));
    }
  }
  addField("legacy", "legacy", String(!!setting.legacy));

  const kids = [
    swEl("div", { className: "sw-sec-head" },
      swEl("h4", { textContent: "From Rust (read-only)" }),
      swEl("span", { className: "sw-tag", textContent: "ootrr_core::settings" })
    ),
    swEl("div", { className: "soft", textContent: "Wire fields come from the Rust settings schema. Save never sends them." }),
    swEl("dl", { className: "sw-rust-dl" }, ...rows)
  ];

  if (Array.isArray(setting.options) && setting.options.length > 0) {
    const optNodes = setting.options.map(opt => {
      const headKids = [swEl("code", { className: "sw-card-id", textContent: opt.value })];
      if (opt.is_default) headKids.push(swEl("span", { className: "sw-tag def", textContent: "default" }));
      return swEl("div", { className: "sw-rust-opt", "data-rust-opt": opt.value },
        swEl("div", { className: "sw-rust-opt-head" }, ...headKids)
      );
    });
    kids.push(
      swEl("div", { className: "sw-rust-opts" },
        swEl("div", { className: "soft", textContent: `Option keys (${setting.options.length})` }),
        ...optNodes
      )
    );
  }
  return swEl("section", { className: "sw-rust-box" }, ...kids);
}

function swBuildRowStabTags(setting) {
  const stamp = setting && setting.stability;
  if (!swIsPlainObject(stamp)) return [];
  const badge = stamp.badge || (swStabilityState(stamp, SW.targetMinor) || {}).badge;
  if (!badge || badge === "none") return [];
  return [swEl("span", {
    className: "sw-tag sw-stab" + (badge === "invalid" ? " bad" : ""),
    "data-badge": badge,
    textContent: swBadgeLabel(badge)
  })];
}

function swAfterDocEdit(settingId) {
  swSyncCatalogFromDoc(settingId);
  swUpdateCardInPlace(settingId, null, null, false);
}

function swEditDocRow(settingId, fn) {
  const row = swDocRow(settingId);
  if (!row) return;
  fn(row);
  swAfterDocEdit(settingId);
}

function swSetInvalid(key, input, bad) {
  if (bad) SW.invalidInputs.set(key, true);
  else SW.invalidInputs.delete(key);
  if (input && input.classList) input.classList.toggle("bad", !!bad);
}

function swClearInvalidPrefix(prefix) {
  for (const key of Array.from(SW.invalidInputs.keys())) {
    if (key.startsWith(prefix)) SW.invalidInputs.delete(key);
  }
}

function swDocField(labelText, control, extraClass) {
  return swEl("label", { className: "sw-doc-field" + (extraClass ? " " + extraClass : "") },
    swEl("span", { className: "sw-doc-lbl", textContent: labelText }),
    control
  );
}

function swPageOptions(curPage) {
  const pages = (SW.doc && Array.isArray(SW.doc.pages)) ? SW.doc.pages : [];
  const opts = pages.map(p => swEl("option", { value: p.id, textContent: `${p.label || p.id} (${p.id})`, selected: p.id === curPage }));
  if (!pages.some(p => p.id === curPage)) {
    opts.unshift(swEl("option", { value: curPage || "", textContent: `${curPage || "(none)"} (not a page)`, selected: true }));
  }
  return opts;
}

function swSectionOptions(pageId, curSection) {
  const page = swFindPage(pageId);
  const secs = page && Array.isArray(page.sections) ? page.sections : [];
  const opts = secs.map(s => swEl("option", {
    value: s.id,
    textContent: `${s.label || s.heading || s.id} (${s.id})`,
    selected: s.id === curSection
  }));
  if (!secs.some(s => s.id === curSection)) {
    opts.unshift(swEl("option", { value: curSection || "", textContent: `${curSection || "(none)"} (not in this page)`, selected: true }));
  }
  return opts;
}

function swBuildPresentationEditor(setting) {
  const id = setting.id;
  const row = swDocRow(id);
  if (!row) {
    return swEl("div", { className: "soft sw-doc-missing", textContent: `${SW_FILE} has no row for this setting, so its text and layout cannot be edited here.` });
  }
  const labelInp = swEl("input", {
    type: "text",
    className: "sw-doc-input",
    value: row.label === null || row.label === undefined ? "" : String(row.label),
    "data-setting": id,
    "data-doc": "label",
    "aria-label": "Label"
  });
  labelInp.addEventListener("input", () => {
    const v = String(labelInp.value || "");
    swSetInvalid(`${id}:doc:label`, labelInp, v.trim() === "");
    swEditDocRow(id, r => { r.label = v; });
  });

  const tipInp = swEl("textarea", {
    className: "sw-doc-input sw-doc-tip",
    value: row.tip === null || row.tip === undefined ? "" : String(row.tip),
    rows: "3",
    "data-setting": id,
    "data-doc": "tip",
    "aria-label": "Tip"
  });
  tipInp.addEventListener("input", () => {
    const v = String(tipInp.value || "");
    swEditDocRow(id, r => { r.tip = v; });
  });

  const needsInp = swEl("input", {
    type: "text",
    className: "sw-doc-input",
    value: typeof row.needs_text === "string" ? row.needs_text : "",
    placeholder: "(none)",
    "data-setting": id,
    "data-doc": "needs_text",
    "aria-label": "Needs text"
  });
  needsInp.addEventListener("input", () => {
    const v = String(needsInp.value || "");
    swEditDocRow(id, r => { r.needs_text = v.trim() === "" ? null : v; });
  });

  const sectionSel = swEl("select", {
    className: "sw-doc-input",
    value: row.section || "",
    "data-setting": id,
    "data-doc": "section",
    "aria-label": "Section"
  }, ...swSectionOptions(row.page, row.section));
  sectionSel.value = row.section || "";
  const pageSel = swEl("select", {
    className: "sw-doc-input",
    value: row.page || "",
    "data-setting": id,
    "data-doc": "page",
    "aria-label": "Page"
  }, ...swPageOptions(row.page));
  pageSel.value = row.page || "";
  pageSel.addEventListener("change", () => {
    const pageId = String(pageSel.value || "");
    swEditDocRow(id, r => {
      r.page = pageId;
      const page = swFindPage(pageId);
      const secs = page && Array.isArray(page.sections) ? page.sections : [];
      if (!secs.some(s => s.id === r.section)) r.section = secs.length > 0 ? secs[0].id : "";
      sectionSel.replaceChildren(...swSectionOptions(r.page, r.section));
      sectionSel.value = r.section;
    });
  });
  sectionSel.addEventListener("change", () => {
    const sectionId = String(sectionSel.value || "");
    swEditDocRow(id, r => { r.section = sectionId; });
  });

  const orderInp = swEl("input", {
    type: "number",
    step: "1",
    className: "sw-num-input",
    value: String(swInt(row.order)),
    "data-setting": id,
    "data-doc": "order",
    "aria-label": "Order"
  });
  orderInp.addEventListener("input", () => {
    const parsed = swParseStrictInt(orderInp.value);
    swSetInvalid(`${id}:doc:order`, orderInp, parsed === null);
    if (parsed === null) {
      swSyncValidityDom(id);
      swRefreshScoreboard();
      return;
    }
    swEditDocRow(id, r => { r.order = parsed; });
  });

  const hiddenChk = swEl("input", {
    type: "checkbox",
    checked: !!row.hidden,
    "data-setting": id,
    "data-doc": "hidden",
    "aria-label": "Hidden"
  });
  hiddenChk.addEventListener("change", () => {
    const on = !!hiddenChk.checked;
    swEditDocRow(id, r => { r.hidden = on; });
  });

  const roItems = [];
  for (const k of ["entry_kind", "tag", "group"]) {
    const v = row[k];
    roItems.push(swEl("dt", { textContent: k }));
    roItems.push(swEl("dd", { "data-ro-field": k, textContent: v === null || v === undefined ? "—" : String(v) }));
  }

  return swEl("div", { className: "sw-doc-grid" },
    swDocField("Label", labelInp),
    swDocField("Tip", tipInp, "wide"),
    swDocField("Needs text", needsInp),
    swDocField("Page", pageSel),
    swDocField("Section", sectionSel),
    swDocField("Order", orderInp),
    swDocField("Hidden", hiddenChk),
    swEl("dl", { className: "sw-rust-dl sw-doc-ro" }, ...roItems)
  );
}

function swDefaultStamp() {
  const t = swParseMinor(SW.targetMinor) ? String(SW.targetMinor) : "1.0";
  return { created: t, updated: t, certified: null, note: "" };
}

function swBuildStampEditor(settingId, keyBase, getStamp, onChange, extraAttrs) {
  const stamp = getStamp() || {};
  const preview = swEl("span", { className: "sw-stab-preview", "data-stab-preview": keyBase }, swBuildBadgePreview(stamp));
  const noteCount = swEl("span", {
    className: "soft sw-note-count",
    textContent: `${String(stamp.note || "").length}/${SW_NOTE_MAX}`
  });
  const fields = SW_STAMP_FIELDS.map(f => {
    const raw = stamp[f];
    let placeholder = "M.m";
    if (f === "certified") placeholder = "not certified";
    else if (f === "note") placeholder = `optional, ${SW_NOTE_MAX} characters max`;
    const inp = swEl("input", Object.assign({
      type: "text",
      className: "sw-doc-input sw-stamp-" + f,
      value: raw === null || raw === undefined ? "" : String(raw),
      placeholder,
      maxlength: f === "note" ? String(SW_NOTE_MAX) : undefined,
      "data-setting": settingId,
      "data-stamp": f,
      "data-stamp-of": keyBase
    }, extraAttrs || {}));
    inp.addEventListener("input", () => {
      const s = getStamp();
      if (!s) return;
      const v = String(inp.value || "");
      const t = v.trim();
      let ok = true;
      if (f === "note") {
        s.note = v;
        ok = v.length <= SW_NOTE_MAX;
        noteCount.textContent = `${v.length}/${SW_NOTE_MAX}`;
      } else if (f === "certified") {
        s.certified = t === "" ? null : t;
        ok = t === "" || !!swParseMinor(t);
      } else {
        s[f] = t;
        ok = !!swParseMinor(t);
      }
      swSetInvalid(`${settingId}:${keyBase}:${f}`, inp, !ok);
      preview.replaceChildren(swBuildBadgePreview(s));
      onChange();
    });
    const kids = [swEl("span", { className: "sw-doc-lbl", textContent: SW_STAMP_LABELS[f] }), inp];
    if (f === "note") kids.push(noteCount);
    return swEl("label", { className: "sw-doc-field" + (f === "note" ? " wide" : "") }, ...kids);
  });
  return swEl("div", { className: "sw-stamp", "data-stamp-box": keyBase },
    swEl("div", { className: "sw-stamp-head" }, swEl("span", { className: "soft", textContent: "Badge preview:" }), preview),
    swEl("div", { className: "sw-doc-grid" }, ...fields)
  );
}

function swBuildSettingStampSection(setting) {
  const id = setting.id;
  const row = swDocRow(id);
  if (!row) return swEl("div", { className: "soft", textContent: "No stability stamp." });
  if (!swIsPlainObject(row.stability)) {
    return swEl("div", { className: "sw-stamp-empty" },
      swEl("span", { className: "soft", textContent: "No stability stamp yet." }),
      swEl("button", {
        type: "button",
        className: "sw-stamp-add",
        "data-setting": id,
        textContent: "+ Add stamp",
        onclick: () => {
          swEditDocRow(id, r => { r.stability = swDefaultStamp(); });
          swRenderDrawer();
        }
      })
    );
  }
  return swBuildStampEditor(id, "stab", () => {
    const r = swDocRow(id);
    return r && swIsPlainObject(r.stability) ? r.stability : null;
  }, () => swAfterDocEdit(id));
}

function swBuildOptionDocEditor(setting) {
  const id = setting.id;
  const row = swDocRow(id);
  if (!row || !swIsPlainObject(row.options)) return null;
  if (setting.kind !== "choice" && setting.kind !== "multi") return null;
  const keys = Object.keys(row.options);
  if (keys.length === 0) return null;
  const getOpt = k => {
    const r = swDocRow(id);
    return r && swIsPlainObject(r.options) && swIsPlainObject(r.options[k]) ? r.options[k] : null;
  };
  const blocks = keys.map(k => {
    const o = row.options[k] || {};
    const labelInp = swEl("input", {
      type: "text",
      className: "sw-doc-input",
      value: o.label === null || o.label === undefined ? "" : String(o.label),
      "data-setting": id,
      "data-opt": k,
      "data-doc": "opt-label",
      "aria-label": `Label for option ${k}`
    });
    labelInp.addEventListener("input", () => {
      const v = String(labelInp.value || "");
      swSetInvalid(`${id}:opt:${k}:label`, labelInp, v.trim() === "");
      const cur = getOpt(k);
      if (!cur) return;
      cur.label = v;
      swAfterDocEdit(id);
    });
    const tipInp = swEl("input", {
      type: "text",
      className: "sw-doc-input",
      value: o.tip === null || o.tip === undefined ? "" : String(o.tip),
      "data-setting": id,
      "data-opt": k,
      "data-doc": "opt-tip",
      "aria-label": `Tip for option ${k}`
    });
    tipInp.addEventListener("input", () => {
      const cur = getOpt(k);
      if (!cur) return;
      cur.tip = String(tipInp.value || "");
      swAfterDocEdit(id);
    });
    const hiddenChk = swEl("input", {
      type: "checkbox",
      checked: !!o.hidden,
      "data-setting": id,
      "data-opt": k,
      "data-doc": "opt-hidden",
      "aria-label": `Hide option ${k}`
    });
    hiddenChk.addEventListener("change", () => {
      const cur = getOpt(k);
      if (!cur) return;
      cur.hidden = !!hiddenChk.checked;
      swAfterDocEdit(id);
    });
    const stampHost = swEl("div", { className: "sw-opt-stamp" });
    const keyBase = "opt:" + k + ":stab";
    const buildStamp = () => {
      const cur = getOpt(k);
      if (!cur || !swIsPlainObject(cur.stability)) {
        stampHost.replaceChildren(swEl("span", { className: "soft", textContent: "Uses the setting's stamp." }));
        return;
      }
      stampHost.replaceChildren(swBuildStampEditor(id, keyBase, () => {
        const c = getOpt(k);
        return c && swIsPlainObject(c.stability) ? c.stability : null;
      }, () => swAfterDocEdit(id), { "data-opt": k }));
    };
    const ownChk = swEl("input", {
      type: "checkbox",
      checked: swIsPlainObject(o.stability),
      "data-setting": id,
      "data-opt": k,
      "data-doc": "opt-stamp",
      "aria-label": `Own stability stamp for option ${k}`
    });
    ownChk.addEventListener("change", () => {
      const cur = getOpt(k);
      if (!cur) return;
      if (ownChk.checked) {
        const parent = swDocRow(id);
        cur.stability = parent && swIsPlainObject(parent.stability) ? swClone(parent.stability) : swDefaultStamp();
      } else {
        cur.stability = null;
        swClearInvalidPrefix(`${id}:${keyBase}:`);
      }
      buildStamp();
      swAfterDocEdit(id);
    });
    buildStamp();
    return swEl("div", { className: "sw-opt-doc", "data-opt-doc": k },
      swEl("div", { className: "sw-opt-doc-head" }, swEl("code", { className: "sw-card-id", textContent: k })),
      swEl("div", { className: "sw-doc-grid" },
        swDocField("Label", labelInp),
        swDocField("Tip", tipInp, "wide"),
        swDocField("Hidden", hiddenChk),
        swDocField("Own stamp", ownChk)
      ),
      stampHost
    );
  });
  return swEl("section", { className: "sw-doc-sec sw-opt-docs" },
    swEl("h5", { textContent: `Options (${keys.length})` }),
    ...blocks
  );
}

function swRenderDrawer() {
  const drawer = SW.dom && SW.dom.drawer;
  if (!drawer) return;
  SW.cardRefs.clear();
  const setting = SW.selectedId ? SW.catalogById.get(SW.selectedId) : null;
  if (!setting) {
    drawer.hidden = true;
    drawer.className = "";
    if (typeof drawer.removeAttribute === "function") drawer.removeAttribute("data-setting-id");
    else if (drawer.attributes) delete drawer.attributes["data-setting-id"];
    drawer.replaceChildren();
    return;
  }

  const entry = swDisplayEntry(setting, SW.settings);
  const isDirty = SW.dirtyIds.has(setting.id);
  const isMapped = !!SW.settings[setting.id];
  const badIds = new Set(swValidationErrors());
  const isInvalid = badIds.has(setting.id);
  const refs = {
    card: drawer,
    dirtyTag: null,
    unmappedTag: null,
    invalidTag: null,
    headBadges: null,
    catSelect: null,
    tipBtn: null,
    bodyWrap: null,
    rowPreviews: new Map(),
    knotRows: []
  };

  const dirtyTag = swEl("span", { className: "sw-tag dirty", textContent: isDirty ? "Edited" : "", hidden: !isDirty });
  const unmappedTag = swEl("span", { className: "sw-tag unmap", textContent: isMapped ? "" : "Unmapped", hidden: isMapped });
  const invalidTag = swEl("span", { className: "sw-tag bad", textContent: isInvalid ? "Invalid" : "", hidden: !isInvalid });
  const headBadges = swEl("span", { className: "sw-head-badges" }, ...swBuildPillChildren(setting, entry));

  const curCat = entry.category || "none";
  const catOpts = (SW.categories.length ? SW.categories : SW_DEFAULT_CATEGORIES).map(c =>
    swEl("option", { value: c.id, textContent: c.label, selected: c.id === curCat })
  );
  const catSelect = swEl("select", {
    id: "sw-drawer-cat",
    className: "sw-cat-select",
    value: curCat,
    "aria-label": "Score category for " + setting.label,
    "data-setting": setting.id
  }, ...catOpts);
  catSelect.value = curCat;
  catSelect.addEventListener("change", () => {
    const w = swEnsureWorkingEntry(setting);
    w.category = catSelect.value || "none";
    swUpdateCardInPlace(setting.id, null, null, false);
  });

  const tipBtn = swEl("button", {
    type: "button",
    className: "sw-tip-btn",
    textContent: "?",
    "aria-label": "About " + setting.label,
    "data-setting": setting.id
  });
  tipBtn.addEventListener("mouseenter", () => {
    if (!SW.tipPinned) swShowTooltip(setting, tipBtn, false);
  });
  tipBtn.addEventListener("mouseleave", () => {
    if (!SW.tipPinned && SW.tipSettingId === setting.id) swHideTooltip();
  });
  tipBtn.addEventListener("focus", () => {
    if (!SW.tipPinned) swShowTooltip(setting, tipBtn, false);
  });
  tipBtn.addEventListener("blur", () => {
    if (!SW.tipPinned && SW.tipSettingId === setting.id) swHideTooltip();
  });
  tipBtn.addEventListener("click", e => {
    if (e && typeof e.stopPropagation === "function") e.stopPropagation();
    if (SW.tipPinned && SW.tipSettingId === setting.id) swHideTooltip();
    else swShowTooltip(setting, tipBtn, true);
  });

  const closeBtn = swEl("button", {
    type: "button",
    id: "sw-drawer-close",
    className: "sw-drawer-close",
    textContent: "Close",
    "aria-label": "Close drawer",
    onclick: () => swSelectSetting("")
  });

  const docRow = swDocRow(setting.id);
  const titleEl = swEl("span", { className: "sw-card-title", textContent: setting.label });
  const headStab = swEl("span", { className: "sw-head-stab" }, swBuildBadgePreview(docRow ? docRow.stability : null));
  const metaTags = [
    titleEl,
    swEl("code", { className: "sw-card-id", textContent: setting.id }),
    swEl("span", { className: "sw-tag", textContent: setting.kind }),
    headStab
  ];
  if (setting.unsupported) metaTags.push(swEl("span", { className: "sw-tag unsup", textContent: "Unsupported" }));
  if (setting.legacy) metaTags.push(swEl("span", { className: "sw-tag leg", textContent: "Legacy" }));
  metaTags.push(unmappedTag, dirtyTag, invalidTag);

  const head = swEl("div", { className: "sw-dhead" },
    swEl("div", { className: "sw-dhead-top" },
      swEl("div", { className: "sw-dhead-meta" }, ...metaTags),
      swEl("div", { className: "sw-dhead-acts" }, tipBtn, closeBtn)
    ),
    headBadges
  );

  const bodyWrap = swEl("div", { className: "sw-card-body" }, swBuildEditor(setting, refs));
  const optDocs = swBuildOptionDocEditor(setting);
  const editBox = swEl("section", { className: "sw-edit-box" },
    swEl("div", { className: "sw-sec-head" },
      swEl("h4", { textContent: "Editable (JSON)" }),
      swEl("code", { className: "sw-card-id", textContent: SW_FILE })
    ),
    swEl("section", { className: "sw-doc-sec sw-doc-text" },
      swEl("h5", { textContent: "Text & layout" }),
      swBuildPresentationEditor(setting)
    ),
    swEl("section", { className: "sw-doc-sec sw-doc-stab" },
      swEl("h5", { textContent: "Stability" }),
      swBuildSettingStampSection(setting)
    ),
    optDocs,
    swEl("section", { className: "sw-doc-sec sw-doc-weights" },
      swEl("h5", { textContent: "Heat & Entropy" }),
      swEl("div", { className: "sw-edit-cat" },
        swEl("label", { htmlFor: "sw-drawer-cat", textContent: "Category" }),
        catSelect
      ),
      bodyWrap
    )
  );
  const rustBox = swBuildRustSection(setting);
  const dbody = swEl("div", { className: "sw-dbody" }, editBox, rustBox);

  refs.dirtyTag = dirtyTag;
  refs.unmappedTag = unmappedTag;
  refs.invalidTag = invalidTag;
  refs.headBadges = headBadges;
  refs.titleEl = titleEl;
  refs.headStab = headStab;
  refs.catSelect = catSelect;
  refs.tipBtn = tipBtn;
  refs.bodyWrap = bodyWrap;
  SW.cardRefs.set(setting.id, refs);

  drawer.className = (isDirty ? "dirty" : "") + (isInvalid ? " invalid" : "");
  drawer.setAttribute("data-setting-id", setting.id);
  drawer.hidden = false;
  drawer.replaceChildren(head, dbody);
}

function swSelectSetting(settingId) {
  const next = settingId && SW.catalogById.has(settingId) ? settingId : "";
  if (SW.tipSettingId && SW.tipSettingId !== next) {
    swHideTooltip();
  }
  if (SW.selectedId === next && SW.dom && SW.dom.drawer && SW.dom.drawer.hidden === (next === "")) {
    return;
  }
  SW.selectedId = next;
  for (const [id, r] of SW.rowRefs.entries()) {
    if (r && r.row && r.row.classList) {
      r.row.classList.toggle("sel", id === SW.selectedId);
    }
  }
  swRenderDrawer();
}

function swRefreshCardDom(settingId) {
  const st = SW.catalogById.get(settingId);
  const badIds = new Set(swValidationErrors());
  swSyncRowDom(settingId, badIds);
  const refs = SW.cardRefs.get(settingId);
  if (!st || !refs || !refs.bodyWrap) return;
  refs.rowPreviews.clear();
  refs.knotRows = [];
  refs.bodyWrap.replaceChildren(swBuildEditor(st, refs));
  const entry = swDisplayEntry(st, SW.settings);
  const isDirty = SW.dirtyIds.has(settingId);
  const isMapped = !!SW.settings[settingId];
  const isInvalid = badIds.has(settingId);
  refs.card.classList.toggle("dirty", isDirty);
  refs.card.classList.toggle("invalid", isInvalid);
  if (refs.dirtyTag) {
    refs.dirtyTag.hidden = !isDirty;
    refs.dirtyTag.textContent = isDirty ? "Edited" : "";
  }
  if (refs.unmappedTag) {
    refs.unmappedTag.hidden = isMapped;
    refs.unmappedTag.textContent = isMapped ? "" : "Unmapped";
  }
  if (refs.invalidTag) {
    refs.invalidTag.hidden = !isInvalid;
    refs.invalidTag.textContent = isInvalid ? "Invalid" : "";
  }
  if (refs.headBadges) refs.headBadges.replaceChildren(...swBuildPillChildren(st, entry));
  if (refs.catSelect) refs.catSelect.value = entry.category || "none";
}

function swBuildTableRow(setting, badIds) {
  const entry = swDisplayEntry(setting, SW.settings);
  const isDirty = SW.dirtyIds.has(setting.id);
  const isMapped = !!SW.settings[setting.id];
  const isInvalid = badIds.has(setting.id);
  const isSelected = SW.selectedId === setting.id;
  const catId = entry.category || "none";

  const catCell = swEl("td", {
    className: "sw-row-cat" + (catId === "none" ? " soft" : ""),
    textContent: swCategoryLabel(catId)
  });
  const entropyCell = swEl("td", { className: "sw-row-entropy" }, swBuildMetricPill(setting, entry, "entropy"));
  const heatCell = swEl("td", { className: "sw-row-heat" }, swBuildMetricPill(setting, entry, "heat"));

  const unmappedTag = swEl("span", { className: "sw-tag unmap", textContent: isMapped ? "" : "Unmapped", hidden: isMapped });
  const dirtyTag = swEl("span", { className: "sw-tag dirty", textContent: isDirty ? "Edited" : "", hidden: !isDirty });
  const invalidTag = swEl("span", { className: "sw-tag bad", textContent: isInvalid ? "Invalid" : "", hidden: !isInvalid });
  const hiddenTag = swEl("span", { className: "sw-tag hid", textContent: setting.hidden ? "Hidden" : "", hidden: !setting.hidden });
  const stabCell = swEl("span", { className: "sw-row-stab" }, ...swBuildRowStabTags(setting));
  const flagKids = [hiddenTag];
  if (setting.unsupported) flagKids.push(swEl("span", { className: "sw-tag unsup", textContent: "Unsupported" }));
  flagKids.push(stabCell, unmappedTag, dirtyTag, invalidTag);
  const flagsCell = swEl("td", { className: "sw-row-flags" }, ...flagKids);
  const labelEl = swEl("span", { className: "sw-row-label", textContent: setting.label || setting.id });
  const sectionCell = swEl("td", { className: "sw-row-section", textContent: swSectionText(setting) || "—" });

  const row = swEl("tr", {
    className: "sw-row" + (isSelected ? " sel" : "") + (isDirty ? " dirty" : "") + (isInvalid ? " invalid" : ""),
    "data-setting-id": setting.id,
    tabindex: "0"
  },
    swEl("td", null,
      swEl("div", { className: "sw-row-setting" },
        labelEl,
        swEl("code", { className: "sw-card-id", textContent: setting.id })
      )
    ),
    sectionCell,
    swEl("td", null, swEl("span", { className: "sw-tag", textContent: setting.kind || "" })),
    swEl("td", { className: "sw-row-default", textContent: swFormatDefault(setting) }),
    catCell,
    entropyCell,
    heatCell,
    flagsCell
  );
  row.addEventListener("click", () => swSelectSetting(setting.id));
  SW.rowRefs.set(setting.id, {
    row,
    labelEl,
    sectionCell,
    hiddenTag,
    stabCell,
    catCell,
    entropyCell,
    heatCell,
    flagsCell,
    unmappedTag,
    dirtyTag,
    invalidTag
  });
  return row;
}

function swRenderCards() {
  if (!SW.dom || !SW.dom.cardsHost) return;
  SW.rowRefs.clear();
  const rows = swVisibleRows();
  if (SW.dom.filterCount) {
    SW.dom.filterCount.textContent = `Showing ${rows.length} of ${SW.catalog.length} settings`;
  }
  if (rows.length === 0) {
    SW.dom.cardsHost.replaceChildren(
      swEl("div", {
        className: "sw-empty",
        textContent: SW.catalog.length === 0
          ? "No setting catalog loaded."
          : "No settings match the current filters."
      })
    );
    return;
  }

  const badIds = new Set(swValidationErrors());
  const headCells = SW_COLUMNS.map(col => {
    const isSorted = SW.sort.col === col.col;
    const arrow = isSorted ? (SW.sort.dir === "asc" ? " ▲" : " ▼") : "";
    const th = swEl("th", {
      className: "sortable" + (isSorted ? " sort-on sort-" + SW.sort.dir : ""),
      "data-sort-col": col.col,
      "aria-sort": isSorted ? (SW.sort.dir === "asc" ? "ascending" : "descending") : "none",
      textContent: col.label + arrow
    });
    th.addEventListener("click", () => {
      if (SW.sort.col === col.col) {
        SW.sort.dir = SW.sort.dir === "asc" ? "desc" : "asc";
      } else {
        SW.sort.col = col.col;
        SW.sort.dir = "asc";
      }
      swRenderCards();
    });
    return th;
  });

  const thead = swEl("thead", null, swEl("tr", null, ...headCells));
  const tbody = swEl("tbody", null, ...rows.map(st => swBuildTableRow(st, badIds)));
  SW.dom.cardsHost.replaceChildren(swEl("table", { id: "sw-table", className: "dt-grid" }, thead, tbody));
}

function swRenderBanner() {
  if (!SW.dom || !SW.dom.banner) return;
  if (SW.found && !SW.loadError) {
    SW.dom.banner.hidden = true;
    SW.dom.banner.replaceChildren();
    return;
  }
  const msg = SW.loadError || (SW.weightsPath
    ? `${SW.weightsPath} not found; switch Data Folder in Settings or save to create it.`
    : `${SW_FILE} not found; switch Data Folder in Settings or save to create it.`);
  const openBtn = swEl("button", {
    type: "button",
    id: "sw-open-settings-btn",
    textContent: "Open Settings",
    onclick: () => {
      if (typeof window !== "undefined" && window.DevTools && typeof window.DevTools.switchTab === "function") {
        window.DevTools.switchTab("settings");
      }
    }
  });
  SW.dom.banner.className = "sw-banner" + (SW.found ? " err" : "");
  SW.dom.banner.hidden = false;
  SW.dom.banner.replaceChildren(
    swEl("span", { className: "sw-banner-msg", textContent: msg }),
    openBtn
  );
}

function swPopulateFilterSelects() {
  if (!SW.dom) return;
  if (SW.dom.majorSel) {
    const seen = new Set();
    const majors = [];
    for (const st of SW.catalog) {
      const id = st.major_id || st.major || "other";
      if (!seen.has(id)) {
        seen.add(id);
        majors.push({ id, label: st.major || id });
      }
    }
    const opts = [
      swEl("option", { value: "all", textContent: "All Majors", selected: SW.filters.major === "all" }),
      ...majors.map(m => swEl("option", { value: m.id, textContent: m.label, selected: SW.filters.major === m.id }))
    ];
    SW.dom.majorSel.replaceChildren(...opts);
    SW.dom.majorSel.value = seen.has(SW.filters.major) ? SW.filters.major : "all";
  }
  if (SW.dom.catSel) {
    const cats = SW.categories.length ? SW.categories : SW_DEFAULT_CATEGORIES;
    const opts = [
      swEl("option", { value: "all", textContent: "All Categories", selected: SW.filters.category === "all" }),
      ...cats.map(c => swEl("option", { value: c.id, textContent: c.label, selected: SW.filters.category === c.id }))
    ];
    SW.dom.catSel.replaceChildren(...opts);
    SW.dom.catSel.value = cats.some(c => c.id === SW.filters.category) ? SW.filters.category : "all";
  }
}

function swIsFormControl(node) {
  if (!node || !node.tagName) return false;
  const tag = String(node.tagName).toUpperCase();
  return tag === "INPUT" || tag === "SELECT" || tag === "TEXTAREA" || !!node.isContentEditable;
}

function swIsInside(node, root) {
  let cur = node;
  while (cur) {
    if (cur === root) return true;
    cur = cur.parentNode || cur.parent || null;
  }
  return false;
}

function swSetSrcOpen(open) {
  SW.srcOpen = !!open;
  if (SW.dom && SW.dom.srcBtn && SW.dom.srcBtn.classList) {
    SW.dom.srcBtn.classList.toggle("on", SW.srcOpen);
  }
  if (SW.dom && SW.dom.srcPop) {
    SW.dom.srcPop.hidden = !SW.srcOpen;
  }
}

function swEnsureShell() {
  const panel = swById("panel-scores");
  if (!panel) return null;
  if (SW.dom && SW.dom.panel === panel) return SW.dom;

  const srcBtn = swEl("button", {
    type: "button",
    id: "sw-src-btn",
    className: "sw-src-btn",
    textContent: "?",
    title: `Sources — Reads from: Rust ootrr_core::settings, ${SW_FILE}; Writes to: ${SW_FILE}`,
    onclick: e => {
      if (e && typeof e.stopPropagation === "function") e.stopPropagation();
      swSetSrcOpen(!SW.srcOpen);
    }
  });
  const srcPop = swEl("div", { id: "sw-src-pop", className: "sw-src-pop", hidden: true },
    swEl("h4", { textContent: "Sources" }),
    swEl("ul", null,
      swEl("li", null,
        swEl("b", { textContent: "Reads from: " }),
        "Rust ",
        swEl("code", { textContent: "ootrr_core::settings" }),
        " (wire fields, read-only), ",
        swEl("code", { textContent: SW_FILE })
      ),
      swEl("li", null,
        swEl("b", { textContent: "Writes to: " }),
        swEl("code", { textContent: SW_FILE })
      )
    )
  );
  const srcWrap = swEl("div", { id: "sw-src-wrap", className: "sw-src-wrap" }, srcBtn, srcPop);

  const pathEl = swEl("code", { id: "sw-path", className: "sw-path", textContent: "..." });
  const countsPill = swEl("span", { id: "sw-counts", className: "sw-pill dim", textContent: "0/0 mapped" });
  const defaultPill = swEl("span", { id: "sw-default-pill", className: "sw-pill dim", textContent: "Default: 0 / 0" });
  const maxPill = swEl("span", { id: "sw-max-pill", className: "sw-pill dim", textContent: "Max: 0 / 0" });
  const unsavedPill = swEl("span", { id: "sw-unsaved-pill", className: "sw-pill dim", textContent: "0 unsaved" });
  const statusEl = swEl("span", { id: "sw-status", className: "sw-status", textContent: "" });

  const reloadBtn = swEl("button", {
    type: "button",
    id: "sw-reload-btn",
    textContent: "Reload",
    onclick: () => swReload()
  });
  const resetBtn = swEl("button", {
    type: "button",
    id: "sw-reset-btn",
    textContent: "Reset Unsaved",
    disabled: true,
    onclick: () => swResetUnsaved()
  });
  const saveBtn = swEl("button", {
    type: "button",
    id: "sw-save-btn",
    textContent: "Save",
    onclick: () => swSave()
  });
  const docBtn = swEl("button", {
    type: "button",
    id: "sw-doc-btn",
    textContent: "Categories & Presets",
    onclick: () => {
      SW.docOpen = !SW.docOpen;
      swRenderDocPanel();
    }
  });

  const searchInp = swEl("input", {
    type: "search",
    id: "sw-search",
    className: "sw-search",
    placeholder: "Search label, id, section, or tip...",
    value: SW.filters.search
  });
  searchInp.addEventListener("input", () => {
    SW.filters.search = searchInp.value || "";
    swRenderCards();
  });

  const majorSel = swEl("select", { id: "sw-major", "aria-label": "Filter by major section" });
  majorSel.addEventListener("change", () => {
    SW.filters.major = majorSel.value || "all";
    swRenderCards();
  });

  const catSel = swEl("select", { id: "sw-category", "aria-label": "Filter by score category" });
  catSel.addEventListener("change", () => {
    SW.filters.category = catSel.value || "all";
    swRenderCards();
  });

  const quickChips = new Map();
  const quickBar = swEl("div", { id: "sw-quick-chips", className: "sw-quick" },
    ...SW_QUICK_FILTERS.map(([key, label]) => {
      const btn = swEl("button", {
        type: "button",
        className: "sw-chip" + (SW.filters.quick === key ? " on" : ""),
        textContent: label,
        "data-quick": key,
        onclick: () => {
          SW.filters.quick = key;
          for (const [k, b] of quickChips.entries()) {
            b.classList.toggle("on", k === key);
          }
          swRenderCards();
        }
      });
      quickChips.set(key, btn);
      return btn;
    })
  );

  const filterCount = swEl("span", { id: "sw-filter-count", className: "sw-filter-count", textContent: "" });
  const errorBox = swEl("div", { id: "sw-save-errors", className: "sw-save-errors", role: "alert", hidden: true });
  const catBreakdown = swEl("div", { id: "sw-cat-breakdown", className: "sw-catbar" });
  const topbar = swEl("div", { id: "sw-topbar", className: "sw-topbar" },
    swEl("div", { className: "sw-toprow" },
      swEl("span", { className: "sw-title", textContent: "UI Manager" }),
      srcWrap,
      pathEl,
      countsPill,
      swEl("div", { className: "sw-metrics" }, defaultPill, maxPill, unsavedPill),
      swEl("div", { className: "sw-actions" }, docBtn, reloadBtn, resetBtn, saveBtn)
    ),
    catBreakdown,
    swEl("div", { className: "sw-toprow" }, statusEl),
    errorBox,
    swEl("div", { id: "sw-filters", className: "sw-filters" }, searchInp, majorSel, catSel, quickBar, filterCount)
  );

  const banner = swEl("div", { id: "sw-banner", className: "sw-banner", hidden: true });
  const cardsHost = swEl("div", { id: "sw-cards", className: "sw-cards" });
  const docPanel = swEl("div", { id: "sw-doc-panel", className: "sw-doc-panel", hidden: true });
  const tableWrap = swEl("div", { className: "sw-table-wrap" }, banner, docPanel, cardsHost);
  const drawer = swEl("div", { id: "sw-drawer", hidden: true });
  const body = swEl("div", { className: "sw-body" }, tableWrap, drawer);
  const tooltip = swEl("div", { id: "sw-tooltip", className: "sw-tooltip", hidden: true });
  panel.replaceChildren(topbar, body, tooltip);

  if (!SW.globalListenersAttached && typeof document !== "undefined" && typeof document.addEventListener === "function") {
    SW.globalListenersAttached = true;
    document.addEventListener("click", e => {
      const target = e && e.target;
      if (SW.tipSettingId) {
        if (!target || typeof target.closest !== "function" || (!target.closest("#sw-tooltip") && !target.closest(".sw-tip-btn"))) {
          swHideTooltip();
        }
      }
      if (SW.srcOpen && SW.dom && SW.dom.srcWrap && !swIsInside(target, SW.dom.srcWrap)) {
        swSetSrcOpen(false);
      }
    });
    document.addEventListener("keydown", e => {
      if (!e) return;
      if (SW.dom && SW.dom.panel && SW.dom.panel.style && SW.dom.panel.style.display === "none") return;
      if (e.key === "Escape") {
        if (SW.tipSettingId) {
          swHideTooltip();
          return;
        }
        if (SW.srcOpen) {
          swSetSrcOpen(false);
          return;
        }
        if (SW.selectedId) {
          swSelectSetting("");
        }
        return;
      }
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        const active = typeof document !== "undefined" ? document.activeElement : null;
        if (swIsFormControl(e.target) || swIsFormControl(active)) return;
        const rows = swVisibleRows();
        if (rows.length === 0) return;
        const idx = SW.selectedId ? rows.findIndex(r => r.id === SW.selectedId) : -1;
        const nextIdx = e.key === "ArrowDown"
          ? (idx < 0 ? 0 : Math.min(rows.length - 1, idx + 1))
          : (idx < 0 ? rows.length - 1 : Math.max(0, idx - 1));
        const next = rows[nextIdx];
        if (!next) return;
        if (typeof e.preventDefault === "function") e.preventDefault();
        swSelectSetting(next.id);
        const rRef = SW.rowRefs.get(next.id);
        if (rRef && rRef.row && typeof rRef.row.scrollIntoView === "function") {
          rRef.row.scrollIntoView({ block: "nearest" });
        }
      }
    });
  }

  SW.dom = {
    panel,
    srcWrap,
    srcBtn,
    srcPop,
    pathEl,
    countsPill,
    defaultPill,
    maxPill,
    unsavedPill,
    status: statusEl,
    reloadBtn,
    resetBtn,
    saveBtn,
    docBtn,
    docPanel,
    errorBox,
    searchInp,
    majorSel,
    catSel,
    quickChips,
    filterCount,
    catBreakdown,
    body,
    tableWrap,
    banner,
    cardsHost,
    drawer,
    tooltip
  };
  return SW.dom;
}

function swAfterCategoryEdit() {
  swBindCategories();
  swRecomputeDocDirty();
  swPopulateFilterSelects();
  const badIds = new Set(swValidationErrors());
  for (const id of SW.rowRefs.keys()) swSyncRowDom(id, badIds);
  if (SW.selectedId) swRenderDrawer();
  swRefreshScoreboard();
}

function swAfterPresetEdit() {
  swRecomputeDocDirty();
  swRefreshScoreboard();
}

function swBuildCategoriesEditor() {
  const cats = Array.isArray(SW.doc.categories) ? SW.doc.categories : [];
  const trs = cats.map((c, idx) => {
    const inp = swEl("input", {
      type: "text",
      className: "sw-doc-input",
      value: c && c.label !== undefined && c.label !== null ? String(c.label) : "",
      "data-cat": c && c.id,
      "data-doc": "cat-label",
      "aria-label": `Label for category ${c && c.id}`
    });
    inp.addEventListener("input", () => {
      const cur = SW.doc && Array.isArray(SW.doc.categories) ? SW.doc.categories[idx] : null;
      if (!cur) return;
      const v = String(inp.value || "");
      swSetInvalid(`@cat:${cur.id}`, inp, v.trim() === "");
      cur.label = v;
      swAfterCategoryEdit();
    });
    return swEl("tr", { "data-cat-row": c && c.id },
      swEl("td", null, swEl("code", { className: "sw-card-id", textContent: String(c && c.id) })),
      swEl("td", null, inp),
      swEl("td", { className: "soft", textContent: c && c.is_entropy ? "Entropy" : "Not entropy" })
    );
  });
  return swEl("section", { className: "sw-doc-sec sw-doc-cats", id: "sw-doc-cats" },
    swEl("h4", { textContent: "Categories" }),
    swEl("div", { className: "soft", textContent: "Category ids are fixed by the scorer; their labels are editable." }),
    swEl("table", { className: "sw-table" },
      swEl("thead", null, swEl("tr", null,
        swEl("th", { textContent: "Id" }),
        swEl("th", { textContent: "Label" }),
        swEl("th", { textContent: "Kind" })
      )),
      swEl("tbody", null, ...trs)
    )
  );
}

function swParsePresetValue(raw) {
  const s = String(raw === undefined || raw === null ? "" : raw).trim();
  if (s === "") return { ok: false };
  let v;
  try {
    v = JSON.parse(s);
  } catch {
    return { ok: false };
  }
  if (typeof v === "boolean" || typeof v === "string") return { ok: true, value: v };
  if (typeof v === "number" && Number.isSafeInteger(v)) return { ok: true, value: v };
  if (Array.isArray(v) && v.every(x => typeof x === "string")) return { ok: true, value: v };
  return { ok: false };
}

function swBuildPresetBlock(pk) {
  const sp = SW.doc.score_presets;
  const map = swIsPlainObject(sp[pk]) ? sp[pk] : {};
  const curMap = () => (SW.doc && swIsPlainObject(SW.doc.score_presets) && swIsPlainObject(SW.doc.score_presets[pk]) ? SW.doc.score_presets[pk] : null);
  const trs = Object.keys(map).map(sid => {
    const st = SW.catalogById.get(sid);
    const key = `@preset:${pk}:${sid}`;
    const inp = swEl("input", {
      type: "text",
      className: "sw-doc-input sw-preset-val" + (SW.invalidInputs.has(key) ? " bad" : ""),
      value: JSON.stringify(map[sid]),
      "data-preset": pk,
      "data-preset-id": sid,
      "aria-label": `${SW_PRESET_LABELS[pk]} value for ${sid}`
    });
    inp.addEventListener("input", () => {
      const parsed = swParsePresetValue(inp.value);
      swSetInvalid(key, inp, !parsed.ok);
      const cur = curMap();
      if (parsed.ok && cur) cur[sid] = parsed.value;
      swAfterPresetEdit();
    });
    const rm = swEl("button", {
      type: "button",
      className: "sw-preset-rm",
      textContent: "Remove",
      "data-preset-rm": pk,
      "data-preset-id": sid,
      onclick: () => {
        const cur = curMap();
        if (cur) delete cur[sid];
        SW.invalidInputs.delete(key);
        swAfterPresetEdit();
        swRenderDocPanel();
      }
    });
    return swEl("tr", { "data-preset-row": sid },
      swEl("td", null,
        swEl("span", { textContent: st ? st.label : sid }),
        " ",
        swEl("code", { className: "sw-card-id", textContent: sid })
      ),
      swEl("td", null, inp),
      swEl("td", null, rm)
    );
  });
  const free = SW.catalog.filter(st => !Object.prototype.hasOwnProperty.call(map, st.id));
  const addSel = swEl("select", { className: "sw-doc-input", "data-preset-add-id": pk, "aria-label": `Setting to add to ${SW_PRESET_LABELS[pk]}` },
    swEl("option", { value: "", textContent: "Add a setting..." }),
    ...free.map(st => swEl("option", { value: st.id, textContent: `${st.label || st.id} (${st.id})` }))
  );
  const addVal = swEl("input", {
    type: "text",
    className: "sw-doc-input",
    placeholder: "JSON value: true, \"all\", 500, [\"bow\"]",
    "data-preset-add-val": pk,
    "aria-label": `Value to add to ${SW_PRESET_LABELS[pk]}`
  });
  const addBtn = swEl("button", {
    type: "button",
    className: "sw-preset-add",
    textContent: "+ Add",
    "data-preset-add": pk,
    onclick: () => {
      const sid = String(addSel.value || "");
      const cur = curMap();
      if (!sid || !cur) return;
      let parsed = swParsePresetValue(addVal.value);
      if (!parsed.ok && String(addVal.value || "").trim() === "") {
        const st = SW.catalogById.get(sid);
        parsed = st && st.default !== undefined && st.default !== null ? { ok: true, value: swClone(st.default) } : { ok: false };
      }
      if (!parsed.ok) {
        addVal.classList.add("bad");
        return;
      }
      cur[sid] = parsed.value;
      swAfterPresetEdit();
      swRenderDocPanel();
    }
  });
  return swEl("div", { className: "sw-preset-block", "data-preset-block": pk },
    swEl("h5", { textContent: `${SW_PRESET_LABELS[pk]} (${pk})` }),
    swEl("table", { className: "sw-table" },
      swEl("thead", null, swEl("tr", null,
        swEl("th", { textContent: "Setting" }),
        swEl("th", { textContent: "Value (JSON)" }),
        swEl("th", { textContent: "" })
      )),
      swEl("tbody", null, ...trs)
    ),
    swEl("div", { className: "sw-preset-addrow" }, addSel, addVal, addBtn)
  );
}

function swBuildPresetsEditor() {
  if (!swIsPlainObject(SW.doc.score_presets)) {
    return swEl("section", { className: "sw-doc-sec" }, swEl("h4", { textContent: "Score presets" }), swEl("div", { className: "soft", textContent: "No score_presets block." }));
  }
  return swEl("section", { className: "sw-doc-sec sw-doc-presets", id: "sw-doc-presets" },
    swEl("h4", { textContent: "Score presets" }),
    swEl("div", { className: "soft", textContent: "Values set on top of the defaults to score Max Heat and Max Entropy. Scores here are a preview until you save." }),
    ...SW_PRESET_KEYS.map(pk => swBuildPresetBlock(pk))
  );
}

function swRenderDocPanel() {
  const host = SW.dom && SW.dom.docPanel;
  if (!host) return;
  host.hidden = !SW.docOpen;
  if (SW.dom.docBtn && SW.dom.docBtn.classList) SW.dom.docBtn.classList.toggle("on", SW.docOpen);
  if (!SW.docOpen) {
    host.replaceChildren();
    return;
  }
  if (!SW.doc) {
    host.replaceChildren(swEl("div", { className: "soft", textContent: `No ${SW_FILE} document loaded.` }));
    return;
  }
  host.replaceChildren(swBuildCategoriesEditor(), swBuildPresetsEditor());
}

function swApplyPayload(payload) {
  SW.found = payload.found !== false;
  SW.weightsPath = payload.weights_path || "";
  SW.loadError = payload.error || null;
  SW.loadFailed = !!(SW.found && SW.loadError);
  SW.version = payload.version || 1;
  SW.catalog = Array.isArray(payload.catalog) ? payload.catalog : [];
  SW.catalogById = new Map(SW.catalog.map(st => [st.id, st]));
  SW.catalogOrig = new Map(SW.catalog.map(st => [st.id, swClone(st)]));
  SW.categories = Array.isArray(payload.categories) && payload.categories.length
    ? payload.categories
    : SW_DEFAULT_CATEGORIES.slice();
  SW.presets = payload.presets || { default: {}, max_heat: {}, max_entropy: {} };
  SW.serverSummary = payload.summary || null;
  SW.targetMinor = typeof payload.target_minor === "string" ? payload.target_minor : "";
  SW.readOnlyWire = Array.isArray(payload.read_only_wire) && payload.read_only_wire.length > 0
    ? payload.read_only_wire.slice()
    : SW_WIRE_KEYS.slice();
  const doc = swIsPlainObject(payload.ui_settings) ? payload.ui_settings : null;
  SW.baseDoc = swClone(doc);
  SW.doc = swClone(doc);
  SW.presetsFromDoc = doc && swIsPlainObject(doc.score_presets) ? swClone(doc.score_presets) : null;
  swBindCategories();

  const rawSettings = (payload.weights && payload.weights.settings) || {};
  SW.baselineSettings = swClone(rawSettings);
  SW.settings = swClone(rawSettings);
  SW.dirtyIds.clear();
  SW.docDirty.clear();
  SW.invalidInputs.clear();
  SW.saveErrors = [];
  SW.loaded = !SW.loadFailed;
}

function swAdoptSavedDoc(savedDoc, sentDoc) {
  const prevBase = SW.baseDoc;
  SW.baseDoc = swClone(savedDoc);
  const savedRows = swIsPlainObject(savedDoc.settings) ? savedDoc.settings : {};
  const prevRows = prevBase && swIsPlainObject(prevBase.settings) ? prevBase.settings : {};
  for (const [id, orig] of SW.catalogOrig.entries()) {
    if (savedRows[id]) swApplyRowToCatalog(orig, savedRows[id], prevRows[id] || {});
  }
  if (!SW.doc) {
    SW.doc = swClone(savedDoc);
  } else {
    const sentRows = sentDoc && swIsPlainObject(sentDoc.settings) ? sentDoc.settings : {};
    if (!swIsPlainObject(SW.doc.settings)) SW.doc.settings = {};
    const curRows = SW.doc.settings;
    for (const id of Object.keys(curRows)) {
      if (savedRows[id] && swRowPresentationEqual(curRows[id], sentRows[id])) curRows[id] = swClone(savedRows[id]);
    }
    for (const id of Object.keys(savedRows)) {
      if (!curRows[id] && !sentRows[id]) curRows[id] = swClone(savedRows[id]);
    }
    for (const k of SW_DOC_LEVEL_KEYS) {
      if (swStableJson(SW.doc[k]) === swStableJson(sentDoc ? sentDoc[k] : undefined)) SW.doc[k] = swClone(savedDoc[k]);
    }
  }
  if (swIsPlainObject(savedDoc.score_presets) && swStableJson(savedDoc.score_presets) !== swStableJson(SW.presetsFromDoc)) {
    SW.presets = swOverlayPresets(savedDoc.score_presets);
    SW.presetsFromDoc = swClone(savedDoc.score_presets);
  }
  swBindCategories();
  for (const id of SW.catalogById.keys()) swSyncCatalogFromDoc(id);
}

function swRenderAll() {
  swEnsureShell();
  if (SW.selectedId && !SW.catalogById.has(SW.selectedId)) {
    SW.selectedId = "";
  }
  swPopulateFilterSelects();
  swRenderBanner();
  swRenderSaveErrors();
  swRefreshScoreboard();
  swRenderDocPanel();
  swRenderCards();
  swRenderDrawer();
  if (SW.tipSettingId) {
    const st = SW.catalogById.get(SW.tipSettingId);
    if (st) swRenderTooltipContent(st);
    else swHideTooltip();
  }
}

async function swLoad() {
  if (SW.loading) return null;
  const seq = ++SW.loadSeq;
  SW.loading = true;
  swEnsureShell();
  swRefreshScoreboard();
  swSetStatus("Loading score weights...", "");
  try {
    const payload = await swGetJson("/api/score-weights");
    if (seq !== SW.loadSeq || SW.reloadQueued) return null;
    swApplyPayload(payload);
    swRenderAll();
    if (!SW.found) {
      swSetStatus("Weights file not found yet; edit values and Save to create it.", "warn");
    } else if (SW.loadFailed) {
      swSetStatus(SW.loadError, "bad");
    } else {
      const missingCount = SW.serverSummary && Array.isArray(SW.serverSummary.missing_ids)
        ? SW.serverSummary.missing_ids.length
        : 0;
      const note = missingCount > 0 ? ` (${missingCount} unmapped in catalog)` : "";
      swSetStatus(`Loaded ${SW.catalog.length} settings${note}.`, "ok");
    }
    return payload;
  } catch (e) {
    if (seq !== SW.loadSeq || SW.reloadQueued) return null;
    SW.loaded = false;
    SW.loadFailed = true;
    SW.found = true;
    SW.selectedId = "";
    SW.loadError = (e && e.message) || String(e);
    swRenderBanner();
    swRenderDrawer();
    swRefreshScoreboard();
    swSetStatus("Failed to load score weights: " + SW.loadError, "bad");
    return null;
  } finally {
    SW.loading = false;
    if (SW.reloadQueued) {
      SW.reloadQueued = false;
      return await swLoad();
    }
    swRefreshScoreboard();
  }
}

function swResetUnsaved() {
  SW.settings = swClone(SW.baselineSettings);
  SW.doc = swClone(SW.baseDoc);
  swBindCategories();
  for (const id of SW.catalogById.keys()) swSyncCatalogFromDoc(id);
  SW.dirtyIds.clear();
  SW.docDirty.clear();
  SW.invalidInputs.clear();
  SW.saveErrors = [];
  swHideTooltip();
  swPopulateFilterSelects();
  swRenderSaveErrors();
  swRefreshScoreboard();
  swRenderDocPanel();
  swRenderCards();
  swRenderDrawer();
  swSetStatus("Reverted unsaved changes.", "");
}

function swBuildSaveSettings() {
  const out = {};
  for (const [id, entry] of Object.entries(SW.settings || {})) {
    if (!entry) continue;
    const item = { category: entry.category || "none" };
    if (Array.isArray(entry.knots) && entry.knots.length > 0) {
      item.knots = swSortedKnots(entry.knots).map(k => ({
        value: swInt(k.value),
        entropy: swInt(k.entropy),
        heat: swInt(k.heat)
      }));
    } else {
      const opts = {};
      for (const [k, d] of Object.entries(entry.options || {})) {
        opts[k] = { entropy: swInt(d && d.entropy), heat: swInt(d && d.heat) };
      }
      item.options = opts;
      if (entry.per_item) {
        item.per_item = {
          entropy: swInt(entry.per_item.entropy),
          heat: swInt(entry.per_item.heat)
        };
      }
    }
    out[id] = item;
  }
  return out;
}

function swServerSummaryNote(serverSummary, clientSummary) {
  if (!serverSummary || !serverSummary.default || !serverSummary.max_heat || !serverSummary.max_entropy) return "";
  const sd = serverSummary.default;
  const sh = serverSummary.max_heat;
  const se = serverSummary.max_entropy;
  const cd = clientSummary.default;
  const cm = clientSummary.max;
  const differs = sd.entropy !== cd.entropy || sd.heat !== cd.heat || sh.heat !== cm.heat || se.entropy !== cm.entropy;
  const prefix = differs ? "Server summary (presets updated): " : "Server summary: ";
  return `${prefix}Default ${sd.entropy}/${sd.heat}, Max ${se.entropy}/${sh.heat} (${serverSummary.mapped_count}/${serverSummary.schema_count} mapped)`;
}

async function swSave() {
  if (SW.saving || SW.loading || SW.reloadQueued || !SW.loaded || SW.loadFailed) return null;
  const badIds = swValidationErrors();
  if (badIds.length > 0) {
    swSetStatus("Fix invalid values before saving: " + badIds.join(", "), "bad");
    swRefreshScoreboard();
    return null;
  }
  const epoch = SW.saveEpoch;
  SW.saving = true;
  swRefreshScoreboard();
  swSetStatus(`Saving ${SW_FILE}...`, "");

  const settingsToPost = swBuildSaveSettings();
  const sentJsonById = new Map(Object.entries(settingsToPost).map(([k, v]) => [k, JSON.stringify(v)]));
  const sentDoc = SW.doc ? swClone(SW.doc) : null;
  const draft = SW.doc ? swBuildSaveDoc() : null;
  const body = draft ? { ui_settings: draft } : { version: SW.version || 1, settings: settingsToPost };
  try {
    const res = await swPostJson("/api/score-weights", body);
    if (epoch !== SW.saveEpoch || SW.reloadQueued) return null;
    const savedSettings = (res && res.weights && res.weights.settings) || settingsToPost;
    SW.found = true;
    SW.loadFailed = false;
    SW.loadError = null;
    SW.saveErrors = [];
    SW.weightsPath = (res && res.weights_path) || SW.weightsPath;
    SW.version = (res && res.version) || SW.version;
    SW.serverSummary = (res && res.summary) || null;
    const savedDoc = res && swIsPlainObject(res.ui_settings) ? res.ui_settings : draft;
    if (savedDoc) swAdoptSavedDoc(savedDoc, sentDoc);
    SW.baselineSettings = swClone(savedSettings);

    for (const id of Object.keys(SW.settings)) {
      const curNormalized = swNormalizeEntryForCompare(SW.settings[id]);
      const sentBaseline = sentJsonById.has(id) ? swNormalizeEntryForCompare(JSON.parse(sentJsonById.get(id))) : null;
      const sameAsSent = JSON.stringify(curNormalized) === JSON.stringify(sentBaseline);
      if (sameAsSent && savedSettings[id]) {
        SW.settings[id] = swClone(savedSettings[id]);
      }
    }
    for (const [id, entry] of Object.entries(savedSettings)) {
      if (!SW.settings[id] && !sentJsonById.has(id)) {
        SW.settings[id] = swClone(entry);
      }
    }

    swRecomputeAllDirty();
    swRenderBanner();
    swRenderSaveErrors();
    swRefreshScoreboard();
    const badIds = new Set(swValidationErrors());
    for (const id of SW.rowRefs.keys()) {
      swSyncRowDom(id, badIds);
    }
    for (const [id, refs] of SW.cardRefs.entries()) {
      const dirty = SW.dirtyIds.has(id);
      const isMapped = !!SW.settings[id];
      const isInvalid = badIds.has(id);
      refs.card.classList.toggle("dirty", dirty);
      refs.card.classList.toggle("invalid", isInvalid);
      if (refs.dirtyTag) {
        refs.dirtyTag.hidden = !dirty;
        refs.dirtyTag.textContent = dirty ? "Edited" : "";
      }
      if (refs.unmappedTag) {
        refs.unmappedTag.hidden = isMapped;
        refs.unmappedTag.textContent = isMapped ? "" : "Unmapped";
      }
      if (refs.invalidTag) {
        refs.invalidTag.hidden = !isInvalid;
        refs.invalidTag.textContent = isInvalid ? "Invalid" : "";
      }
    }

    const clientSummary = swComputeSummary(SW.catalog, SW.settings, swEffectivePresets());
    const serverNote = swServerSummaryNote(SW.serverSummary, clientSummary);
    const count = (res && res.settings_count !== undefined) ? res.settings_count : Object.keys(savedSettings).length;
    const pending = swDirtyCount();
    const inflightNote = pending > 0 ? ` (${pending} in-flight edits kept unsaved)` : "";
    const msg = `Saved ${count} settings` + (serverNote ? " · " + serverNote : "") + inflightNote;
    swSetStatus(msg, pending > 0 ? "warn" : "ok");
    if (SW.selectedId) swRenderDrawer();
    if (SW.docOpen) swRenderDocPanel();
    return res;
  } catch (e) {
    if (epoch !== SW.saveEpoch || SW.reloadQueued) return null;
    const raw = (e && e.message) || String(e);
    const lines = String(raw).split(/\r?\n/).map(s => s.trim()).filter(Boolean);
    SW.saveErrors = lines.length > 0 ? lines : [String(raw)];
    swRenderSaveErrors();
    const statusCode = e && e.status ? ` (HTTP ${e.status})` : "";
    const more = SW.saveErrors.length > 1 ? ` (+${SW.saveErrors.length - 1} more below)` : "";
    swSetStatus("Save failed" + statusCode + ": " + SW.saveErrors[0] + more, "bad");
    return null;
  } finally {
    SW.saving = false;
    if (SW.reloadQueued && !SW.loading) {
      SW.reloadQueued = false;
      await swLoad();
    } else {
      swRefreshScoreboard();
    }
  }
}

async function swOpen() {
  swEnsureShell();
  if (!SW.loaded || SW.loadFailed || (!SW.found && swDirtyCount() === 0)) {
    return await swLoad();
  }
  swRenderAll();
  return null;
}

async function swReload() {
  SW.loadSeq += 1;
  SW.saveEpoch += 1;
  SW.loaded = false;
  SW.loadFailed = false;
  SW.loadError = null;
  SW.dirtyIds.clear();
  SW.docDirty.clear();
  SW.invalidInputs.clear();
  SW.saveErrors = [];
  swRenderSaveErrors();
  if (SW.loading || SW.saving) {
    SW.reloadQueued = true;
    swRefreshScoreboard();
    return null;
  }
  SW.reloadQueued = false;
  return await swLoad();
}

function swIsDirty() {
  return swDirtyCount() > 0;
}

if (typeof window !== "undefined") {
  window.ScoreWeights = {
    open: swOpen,
    reload: swReload,
    isDirty: swIsDirty,
    state: SW
  };
}
