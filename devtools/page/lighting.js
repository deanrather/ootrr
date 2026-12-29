(function () {
  "use strict";

  const LT_DEBOUNCE_MS = 150;
  const LT_POLL_MS = 2000;
  const LT_MAX_FACTOR = 16.0;
  const LT_MAX_LIGHT_FACTOR = 64.0;
  const LT_MAX_COLOR = 16.0;
  const LT_MAX_INTENSITY = 10000.0;
  const LT_MIN_RADIUS = 0.001;
  const LT_MAX_RADIUS = 1000.0;

  const LT_TABS = ["env", "navi", "actor"];

  const LT_GROUPS = [
    {
      name: "all",
      label: "All lighting & fog",
      desc: "Scales all 18 environment rows together.",
      max: 3.0,
      members: [
        "bgdif", "skysun", "hemi", "ambient", "skybounce", "skyadhoc",
        "fogcolor", "vfogmainlight", "vfog1emission", "vfog2emission",
        "vfog1emissioncolor", "vfog2emissioncolor", "vfog1mie", "vfog2mie",
        "vfog1near", "vfog2near", "vfog1far", "vfog2far"
      ]
    },
    {
      name: "sky",
      label: "Sky baked light",
      desc: "Scales skybounce + skyadhoc together.",
      max: 4.0,
      members: ["skybounce", "skyadhoc"]
    },
    {
      name: "vfogemission",
      label: "Volumetric fog emission",
      desc: "Scales vfog1emission + vfog2emission together.",
      max: 4.0,
      members: ["vfog1emission", "vfog2emission"]
    }
  ];

  const LT_ROW_META = {
    bgdif:              { section: "core", kind: "float", label: "Background Diffuse (Sun/Moon)", desc: "Main directional diffuse light on world geometry." },
    skysun:             { section: "core", kind: "alpha", label: "Sky Sun Intensity", desc: "Sun intensity (alpha channel); swatch shows live sun RGB." },
    hemi:               { section: "core", kind: "float", label: "Hemisphere Ambient", desc: "Top/bottom sky-ground fill light on world & actors." },
    ambient:            { section: "core", kind: "float", label: "Global Ambient", desc: "Overall ambient multiplier." },
    skybounce:          { section: "core", kind: "float", group: "sky", label: "Sky Bounce Scale", desc: "Baked sky bounce light contribution." },
    skyadhoc:           { section: "core", kind: "float", group: "sky", label: "Sky Adhoc Scale", desc: "Baked adhoc sky fill contribution." },
    fogcolor:           { section: "fog",  kind: "rgb",   label: "Distance Fog Color", desc: "Horizon / distance fog RGB (brightness scaled)." },
    vfogmainlight:      { section: "fog",  kind: "float", label: "Vol Fog Main Light", desc: "Directional sunlight/moonlight scattering inside volume fog." },
    vfog1emission:      { section: "fog",  kind: "float", group: "vfogemission", label: "Vol Fog 1 Emission", desc: "Near volumetric fog self-glow intensity." },
    vfog2emission:      { section: "fog",  kind: "float", group: "vfogemission", label: "Vol Fog 2 Emission", desc: "Far volumetric fog self-glow intensity." },
    vfog1emissioncolor: { section: "fog",  kind: "rgb",   label: "Vol Fog 1 Emission Color", desc: "Near volume fog emission RGB (brightness scaled)." },
    vfog2emissioncolor: { section: "fog",  kind: "rgb",   label: "Vol Fog 2 Emission Color", desc: "Far volume fog emission RGB (brightness scaled)." },
    vfog1mie:           { section: "fog",  kind: "float", label: "Vol Fog 1 Mie", desc: "Near volume fog forward scattering." },
    vfog2mie:           { section: "fog",  kind: "float", label: "Vol Fog 2 Mie", desc: "Far volume fog forward scattering." },
    vfog1near:          { section: "fog",  kind: "float", label: "Vol Fog 1 Near Density", desc: "Near layer density close to camera." },
    vfog2near:          { section: "fog",  kind: "float", label: "Vol Fog 2 Near Density", desc: "Far layer near density." },
    vfog1far:           { section: "fog",  kind: "float", label: "Vol Fog 1 Far Density", desc: "Near layer far density." },
    vfog2far:           { section: "fog",  kind: "float", label: "Vol Fog 2 Far Density", desc: "Far layer far density." }
  };

  const LT_CORE_ORDER = ["bgdif", "skysun", "hemi", "ambient", "skybounce", "skyadhoc"];
  const LT_FOG_ORDER = [
    "fogcolor", "vfogmainlight", "vfog1emission", "vfog2emission",
    "vfog1emissioncolor", "vfog2emissioncolor", "vfog1mie", "vfog2mie",
    "vfog1near", "vfog2near", "vfog1far", "vfog2far"
  ];
  const LT_ALL_KEYS = LT_CORE_ORDER.concat(LT_FOG_ORDER);

  const LT_PRESETS = {
    reset: {},
    nosun: { bgdif: 0, skysun: 0 },
    moody: { bgdif: 0, skysun: 0, hemi: 0.15, skybounce: 0.15, skyadhoc: 0.15, vfogmainlight: 0.25, fogcolor: 0.2 },
    pitch: Object.fromEntries(LT_ALL_KEYS.map(k => [k, 0]))
  };

  const LT_DEAD_HAND_OPTIONS = [
    { value: "0", label: "0 - Linked Safe (no Dead Hands)" },
    { value: "1", label: "1 - Small (1 Dead Hand)" },
    { value: "2", label: "2 - Medium (2 Dead Hands)" },
    { value: "3", label: "3 - Large (3 Dead Hands)" }
  ];

  const LT_TIERS = [
    { key: "super", label: "Super" },
    { key: "medium", label: "Medium" },
    { key: "little", label: "Little" },
    { key: "normal", label: "Normal" }
  ];

  const LT_NAVI_COLOR_PRESETS = [
    { key: "dynamic", label: "Dynamic (Navi)", color: null },
    { key: "warm", label: "Warm White", color: [1.0, 0.92, 0.80] },
    { key: "neutral", label: "Neutral White", color: [1.0, 1.0, 1.0] },
    { key: "cool", label: "Cool Fairy", color: [0.75, 0.92, 1.0] }
  ];

  const LT = {
    isOpen: false,
    built: false,
    configLoaded: false,
    savedConfig: null,
    draftConfig: null,
    configPath: "",
    editable: false,
    selectedArea: "default",
    selectedPalette: "",
    selectedPid: "",
    previewTier: "super",
    liveSync: true,
    activeTab: "env",
    live: {
      connected: false,
      reason: "checking game...",
      games: [],
      targetPid: null,
      pid: null,
      map: "",
      have: false,
      frame: 0,
      palettes: [],
      values: []
    },
    naviLive: {
      loaded: false,
      notSupported: false,
      connected: false,
      reason: "",
      have: false,
      frame: 0,
      env_mult: null,
      raw: null,
      drawn: null,
      override: null
    },
    actorLive: {
      key: "target",
      loaded: false,
      notSupported: false,
      connected: false,
      reason: "",
      lights: []
    },
    actorNearby: {
      loading: null,
      loaded: false,
      found: [],
      rows: [],
      error: ""
    },
    actorSel: { via: "target", kind: "", doc: null },
    actorPicker: null,
    actorMetas: [],
    mats: { pending: new Map(), sending: null, filter: "*", held: false, stale: false },
    status: null,
    studioTarget: null,
    saving: false,
    inFlightCount: 0,
    activeEdit: 0,
    timers: {},
    naviTimers: {},
    actorTimers: {},
    pollHandle: null,
    polling: false,
    naviPolling: false,
    actorPolling: false
  };

  const byId = id => (typeof document !== "undefined" ? document.getElementById(id) : null);

  const mk = (...a) => window.StudioLive.mk(...a);
  const errText = (...a) => window.StudioLive.errText(...a);
  const apiJson = (...a) => window.StudioLive.api(...a);

  function cloneJson(v) {
    return JSON.parse(JSON.stringify(v));
  }

  function extractConfig(res) {
    const out = { version: res.version || 2 };
    if (Array.isArray(res.bgm_candidates)) out.bgm_candidates = res.bgm_candidates;
    if (res.navi && typeof res.navi === "object" && !Array.isArray(res.navi)) out.navi = res.navi;
    if (res.actor && typeof res.actor === "object" && !Array.isArray(res.actor)) out.actor = res.actor;
    out.default = res.default || { storm: false, hands: { max_active: 3, interval_frames: 300 }, factors: {} };
    out.areas = res.areas || {};
    return cloneJson(out);
  }

  function clamp(v, lo, hi) {
    const n = Number(v);
    if (!Number.isFinite(n)) return lo;
    return Math.min(hi, Math.max(lo, n));
  }

  function round4(v) {
    const n = Number(v);
    if (!Number.isFinite(n)) return 0;
    const r = Math.round(n * 10000) / 10000;
    return r === 0 ? 0 : r;
  }

  function fmtNum(v) {
    if (v === null || v === undefined || !Number.isFinite(Number(v))) return "-";
    const n = Number(v);
    const a = Math.abs(n);
    if (a >= 100) return String(Math.round(n * 10) / 10);
    if (a >= 10) return n.toFixed(2);
    return n.toFixed(3);
  }

  function smartStep(base) {
    const a = Math.abs(base || 0);
    if (a >= 1000) return 10;
    if (a >= 100) return 1;
    if (a >= 10) return 0.1;
    if (a >= 1) return 0.05;
    return 0.01;
  }

  function linToSrgbByte(c) {
    const x = clamp(c, 0, 1);
    const s = x <= 0.0031308 ? 12.92 * x : 1.055 * Math.pow(x, 1 / 2.4) - 0.055;
    return Math.round(clamp(s, 0, 1) * 255);
  }

  function srgbByteToLin(b) {
    const s = clamp(b / 255, 0, 1);
    return s <= 0.04045 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  }

  function rgbToHex(arr) {
    if (!Array.isArray(arr) || arr.length < 3) return "#000000";
    const r = Number(arr[0]) || 0;
    const g = Number(arr[1]) || 0;
    const b = Number(arr[2]) || 0;
    const peak = Math.max(r, g, b, 1.0);
    return "#" + [r / peak, g / peak, b / peak]
      .map(c => linToSrgbByte(c).toString(16).padStart(2, "0"))
      .join("");
  }

  function hexToLinLum(hex) {
    const m = /^#?([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(hex || "");
    if (!m) return 0;
    const r = srgbByteToLin(parseInt(m[1], 16));
    const g = srgbByteToLin(parseInt(m[2], 16));
    const b = srgbByteToLin(parseInt(m[3], 16));
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  }

  function hexToLinRgb(hex) {
    const m = /^#?([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(hex || "");
    if (!m) return [1, 1, 1];
    return [
      round4(srgbByteToLin(parseInt(m[1], 16))),
      round4(srgbByteToLin(parseInt(m[2], 16))),
      round4(srgbByteToLin(parseInt(m[3], 16)))
    ];
  }

  function rgbLum(arr) {
    if (!Array.isArray(arr) || arr.length < 3) return 0;
    return 0.2126 * (Number(arr[0]) || 0) + 0.7152 * (Number(arr[1]) || 0) + 0.0722 * (Number(arr[2]) || 0);
  }

  function fmtRgb(arr) {
    if (!Array.isArray(arr) || arr.length < 3) return "-";
    return "[" + arr.slice(0, 3).map(x => Number(x).toFixed(2)).join(", ") + "]";
  }

  async function gameOp(body) {
    const res = await window.StudioLive.gameCall(body, { pid: currentPidNum() });
    if (res.ok === false) throw new Error(errText(res, body.op + " failed"));
    return res;
  }

  function updateBusyChrome() {
    const root = byId("panel-lighting");
    if (!root) return;
    const topbar = root.querySelector(".lt-topbar");
    if (topbar) topbar.classList.toggle("lt-topbar-busy", LT.inFlightCount > 0);
  }

  function setStatus(text, cls) {
    if (LT.status) LT.status.set(text, cls);
  }

  async function runLiveMutation(label, fn, busyEl) {
    const end = LT.status.begin(String(label || "").replace(/^Applying\s+/i, ""), busyEl);
    LT.inFlightCount++;
    updateBusyChrome();
    try {
      return await fn();
    } finally {
      LT.inFlightCount = Math.max(0, LT.inFlightCount - 1);
      end();
      updateBusyChrome();
    }
  }

  function currentPidNum() {
    if (!LT.selectedPid) return null;
    const n = Number(LT.selectedPid);
    return Number.isInteger(n) && n > 0 ? n : null;
  }

  function usePid(pid) {
    const next = pid ? String(pid) : "";
    const was = LT.selectedPid || String(LT.live.pid || "");
    LT.selectedPid = next;
    if (was && was !== next) forgetLiveActor();
  }

  function withPid(obj) {
    const p = currentPidNum();
    return p ? Object.assign({}, obj, { pid: p }) : Object.assign({}, obj);
  }

  function getEntry(cfg, areaKey) {
    if (!cfg) return null;
    if (areaKey === "default") return cfg.default;
    return (cfg.areas && cfg.areas[areaKey]) || null;
  }

  function defaultHandsOf(cfg) {
    const h = cfg && cfg.default && cfg.default.hands;
    return {
      max_active: h && Number.isInteger(h.max_active) ? h.max_active : 3,
      interval_frames: h && Number.isInteger(h.interval_frames) ? h.interval_frames : 300
    };
  }

  function getActiveFactorMap(cfg, areaKey, palKey) {
    const entry = getEntry(cfg, areaKey);
    if (!entry) return {};
    if (areaKey !== "default" && palKey) {
      if (!entry.palette_overrides) entry.palette_overrides = {};
      if (!entry.palette_overrides[palKey]) entry.palette_overrides[palKey] = {};
      return entry.palette_overrides[palKey];
    }
    if (!entry.factors) entry.factors = {};
    return entry.factors;
  }

  function readSavedFactor(areaKey, palKey, name) {
    if (!LT.savedConfig) return 1.0;
    const entry = getEntry(LT.savedConfig, areaKey);
    if (!entry) return 1.0;
    const map = areaKey !== "default" && palKey
      ? (entry.palette_overrides && entry.palette_overrides[palKey])
      : entry.factors;
    if (map && name in map) return Number(map[name]);
    return 1.0;
  }

  function effectiveFactorsForApply(cfg, areaKey, palKey) {
    const out = {};
    const defFactors = (cfg && cfg.default && cfg.default.factors) || {};
    if (areaKey === "default") {
      return Object.assign(out, defFactors);
    }
    const area = (cfg && cfg.areas && cfg.areas[areaKey]) || null;
    if (!area) return Object.assign(out, defFactors);
    const base = area.factors && Object.keys(area.factors).length ? area.factors : defFactors;
    Object.assign(out, base);
    if (palKey && area.palette_overrides && area.palette_overrides[palKey]) {
      Object.assign(out, area.palette_overrides[palKey]);
    }
    return out;
  }

  function computeTierFactors(cfg, areaKey, palKey, tier) {
    if (tier === "normal") return {};
    const base = effectiveFactorsForApply(cfg, areaKey, palKey);
    const out = {};
    for (const [k, raw] of Object.entries(base)) {
      const s = Number(raw);
      const directSun = k === "bgdif" || k === "skysun";
      const step = tier === "super"
        ? 0.0
        : tier === "medium"
          ? (directSun ? 0.04 : 0.35)
          : tier === "little"
            ? (directSun ? 0.20 : 0.65)
            : 1.0;
      out[k] = step === 0.0 ? round4(s) : round4(s + step * (1.0 - s));
    }
    if (areaKey !== "default" && (tier === "medium" || tier === "little")) {
      const area = (cfg && cfg.areas && cfg.areas[areaKey]) || null;
      const ov = area && area.tier_overrides && area.tier_overrides[tier];
      if (ov && typeof ov === "object") {
        for (const [k, v] of Object.entries(ov)) {
          out[k] = round4(Number(v));
        }
      }
    }
    return out;
  }

  function liveOnlyFactors(factors) {
    const out = {};
    for (const [k, v] of Object.entries(factors || {})) {
      if (LT_ALL_KEYS.includes(k)) out[k] = v;
    }
    return out;
  }

  function effectiveDeadHands(cfg, areaKey) {
    if (!cfg || areaKey === "default") return 3;
    const area = cfg.areas && cfg.areas[areaKey];
    if (!area) return 1;
    const dh = Number(area.dead_hands ?? 1);
    if (dh >= 1) return dh;
    const host = area.cursed_by && cfg.areas && cfg.areas[area.cursed_by];
    return host ? Number(host.dead_hands ?? 1) : 1;
  }

  function hostAreasList(cfg, excludeKey) {
    const out = [];
    if (!cfg || !cfg.areas) return out;
    for (const [k, a] of Object.entries(cfg.areas)) {
      if (k === excludeKey) continue;
      if (Number(a.dead_hands ?? 1) >= 1) out.push([k, a]);
    }
    return out;
  }

  function areasLinkedTo(cfg, hostKey) {
    const out = [];
    if (!cfg || !cfg.areas) return out;
    for (const [k, a] of Object.entries(cfg.areas)) {
      if (a && a.cursed_by === hostKey) out.push(k);
    }
    return out;
  }

  function handsEqual(a, b) {
    if (!a && !b) return true;
    if (!a || !b) return false;
    return Number(a.max_active) === Number(b.max_active) && Number(a.interval_frames) === Number(b.interval_frames);
  }

  function countFactorDiffs(a, b) {
    const keys = new Set(Object.keys(a || {}).concat(Object.keys(b || {})));
    let n = 0;
    for (const k of keys) {
      const av = (a && k in a) ? Number(a[k]) : 1.0;
      const bv = (b && k in b) ? Number(b[k]) : 1.0;
      if (Math.abs(av - bv) > 0.0005) n++;
    }
    return n;
  }

  function countNaviDiffs(a, b) {
    const na = (a && typeof a === "object") ? a : {};
    const nb = (b && typeof b === "object") ? b : {};
    let n = 0;
    for (const k of ["intensity", "intensity_factor", "radius", "radius_factor"]) {
      const hasA = k in na && na[k] !== null && na[k] !== undefined;
      const hasB = k in nb && nb[k] !== null && nb[k] !== undefined;
      if (hasA !== hasB) { n++; continue; }
      if (hasA && Math.abs(Number(na[k]) - Number(nb[k])) > 0.0005) n++;
    }
    for (const k of ["color", "color_factor"]) {
      const hasA = Array.isArray(na[k]) && na[k].length === 3;
      const hasB = Array.isArray(nb[k]) && nb[k].length === 3;
      if (hasA !== hasB) { n++; continue; }
      if (hasA) {
        const diff = [0, 1, 2].some(i => Math.abs(Number(na[k][i]) - Number(nb[k][i])) > 0.0005);
        if (diff) n++;
      }
    }
    return n;
  }

  function actorRigs(cfg, kind) {
    const all = (cfg && cfg.actor) || {};
    return kind && Object.hasOwn(all, kind) ? all[kind] : null;
  }

  function countActorDiffs(kind) {
    const a = actorRigs(LT.savedConfig, kind);
    const b = actorRigs(LT.draftConfig, kind);
    if (!a && !b) return 0;
    if (!a || !b) return 1;
    let n = 0;
    for (const rig of new Set(Object.keys(a).concat(Object.keys(b)))) {
      n += a[rig] && b[rig] ? countNaviDiffs(a[rig], b[rig]) : 1;
    }
    return n;
  }

  function presetActorNames() {
    const names = cfg => Object.keys((cfg && cfg.actor) || {});
    return Array.from(new Set(names(LT.savedConfig).concat(names(LT.draftConfig))));
  }

  function countConfigDiffs() {
    if (!LT.savedConfig || !LT.draftConfig) return 0;
    let diffs = 0;
    diffs += countNaviDiffs(LT.savedConfig.navi, LT.draftConfig.navi);
    for (const kind of presetActorNames()) diffs += countActorDiffs(kind);
    if (!!LT.savedConfig.default.storm !== !!LT.draftConfig.default.storm) diffs++;
    if (!handsEqual(LT.savedConfig.default.hands, LT.draftConfig.default.hands)) diffs++;
    diffs += countFactorDiffs(LT.savedConfig.default.factors, LT.draftConfig.default.factors);
    const areaKeys = new Set(
      Object.keys(LT.savedConfig.areas || {}).concat(Object.keys(LT.draftConfig.areas || {}))
    );
    for (const ak of areaKeys) {
      const sa = LT.savedConfig.areas && LT.savedConfig.areas[ak];
      const da = LT.draftConfig.areas && LT.draftConfig.areas[ak];
      if (!sa || !da) { diffs++; continue; }
      if (!!sa.storm !== !!da.storm) diffs++;
      if (Number(sa.dead_hands ?? 1) !== Number(da.dead_hands ?? 1)) diffs++;
      if ((sa.cursed_by || "") !== (da.cursed_by || "")) diffs++;
      if ((sa.bgm || "auto") !== (da.bgm || "auto")) diffs++;
      if (!handsEqual(sa.hands, da.hands)) diffs++;
      diffs += countFactorDiffs(sa.factors, da.factors);
      const tierKeys = new Set(
        Object.keys(sa.tier_overrides || {}).concat(Object.keys(da.tier_overrides || {}))
      );
      for (const tk of tierKeys) {
        const st = sa.tier_overrides && sa.tier_overrides[tk];
        const dt = da.tier_overrides && da.tier_overrides[tk];
        if (!st || !dt) { diffs++; continue; }
        diffs += countFactorDiffs(st, dt);
      }
      const palKeys = new Set(
        Object.keys(sa.palette_overrides || {}).concat(Object.keys(da.palette_overrides || {}))
      );
      for (const pk of palKeys) {
        const sp = sa.palette_overrides && sa.palette_overrides[pk];
        const dp = da.palette_overrides && da.palette_overrides[pk];
        if (!sp || !dp) { diffs++; continue; }
        diffs += countFactorDiffs(sp, dp);
      }
    }
    return diffs;
  }

  function stripPalettePrefix(s) {
    const p = "WorldMgr/ResEnvPalette/";
    const str = String(s || "");
    return str.startsWith(p) ? str.slice(p.length) : str;
  }

  function isDarkModPalette(p) {
    if (!p) return false;
    const n = String(p.name || "");
    const r = stripPalettePrefix(p.res || "");
    return n.startsWith("OotrrDark_") || r.startsWith("OotrrDark_");
  }

  function stripDarkModName(s) {
    let out = stripPalettePrefix(s);
    if (out.startsWith("OotrrDark_")) out = out.slice("OotrrDark_".length);
    return out.replace(/_(Super|Med|Little)$/i, "");
  }

  function findAreaForLive(cfg, mapName, palettes) {
    if (!cfg || !cfg.areas) return null;
    const m = String(mapName || "").trim();
    if (m) {
      for (const [key, area] of Object.entries(cfg.areas)) {
        if (Array.isArray(area.maps) && area.maps.includes(m)) return key;
      }
    }
    const palNames = (palettes || [])
      .map(p => stripPalettePrefix(p && (p.res || p.name)))
      .filter(Boolean);
    for (const pn of palNames) {
      const stripped = stripDarkModName(pn);
      for (const [key, area] of Object.entries(cfg.areas)) {
        for (const pref of (area.palettes || [])) {
          if (pref && (pn.startsWith(pref) || stripped.startsWith(pref))) return key;
        }
      }
    }
    return null;
  }

  function detectLoadedModPalette() {
    if (!LT.live.connected) {
      return { modded: false, paletteName: "", areaKey: "", tier: "", loadedFactors: {} };
    }
    const darkPal = (LT.live.palettes || []).find(isDarkModPalette);
    if (!darkPal) {
      return { modded: false, paletteName: "", areaKey: "", tier: "", loadedFactors: {} };
    }
    const rawName = String(darkPal.name || "");
    const rawRes = stripPalettePrefix(darkPal.res || "");
    const paletteName = rawName.startsWith("OotrrDark_") ? rawName : rawRes;
    let tier = "super";
    if (/_Super$/i.test(paletteName)) tier = "super";
    else if (/_Med$/i.test(paletteName)) tier = "medium";
    else if (/_Little$/i.test(paletteName)) tier = "little";
    const cfg = LT.savedConfig || LT.draftConfig;
    const areaKey = findAreaForLive(cfg, LT.live.map, LT.live.palettes) || LT.selectedArea || "default";
    const loadedFactors = cfg ? computeTierFactors(cfg, areaKey, "", tier) : {};
    return { modded: true, paletteName, areaKey, tier, loadedFactors };
  }

  function computeCompensatedLiveFactor(key, desiredVanillaFactor, loadedInfo) {
    const info = loadedInfo || detectLoadedModPalette();
    const desired = clamp(desiredVanillaFactor, 0, LT_MAX_FACTOR);
    const loadedFactor = (info.modded && info.loadedFactors && key in info.loadedFactors)
      ? Number(info.loadedFactors[key])
      : 1.0;
    if (info.modded && loadedFactor <= 1e-6) {
      if (desired <= 1e-6) {
        return { liveFactor: 0, loadedFactor: 0, bakedZero: false, capped: false };
      }
      return { liveFactor: 0, loadedFactor: 0, bakedZero: true, capped: false };
    }
    const rawMult = desired / loadedFactor;
    const capped = rawMult > LT_MAX_FACTOR + 1e-9;
    const liveFactor = clamp(rawMult, 0, LT_MAX_FACTOR);
    return {
      liveFactor: round4(liveFactor),
      loadedFactor: round4(loadedFactor),
      bakedZero: false,
      capped
    };
  }

  function buildCompensatedBatch(targetVanillaMap, loadedInfo, omitUnit) {
    const factors = {};
    const bakedZeroKeys = [];
    const cappedKeys = [];
    for (const [k, rawDesired] of Object.entries(targetVanillaMap || {})) {
      if (!LT_ALL_KEYS.includes(k)) continue;
      const c = computeCompensatedLiveFactor(k, Number(rawDesired), loadedInfo);
      if (c.bakedZero) {
        bakedZeroKeys.push(k);
        continue;
      }
      if (c.capped) cappedKeys.push(k);
      if (omitUnit && Math.abs(c.liveFactor - 1.0) <= 0.0005) continue;
      factors[k] = c.liveFactor;
    }
    return { factors, bakedZeroKeys, cappedKeys };
  }

  function fmtCompNotes(bakedZeroKeys, cappedKeys) {
    const parts = [];
    if (bakedZeroKeys.length) parts.push(bakedZeroKeys.length + " baked-0");
    if (cappedKeys.length) parts.push(cappedKeys.length + " capped at " + LT_MAX_FACTOR + "x");
    return parts.length ? (", " + parts.join(", ")) : "";
  }

  function guardEdit(el) {
    el.addEventListener("pointerdown", () => { LT.activeEdit++; });
    const dec = () => { LT.activeEdit = Math.max(0, LT.activeEdit - 1); };
    el.addEventListener("pointerup", dec);
    el.addEventListener("pointercancel", dec);
    el.addEventListener("focus", () => { LT.activeEdit++; });
    el.addEventListener("blur", dec);
  }

  function scheduleLiveSet(name, factor) {
    if (!LT.liveSync || !LT.live.connected) return;
    const desired = round4(clamp(factor, 0, LT_MAX_FACTOR));
    clearTimeout(LT.timers[name]);
    LT.timers[name] = setTimeout(async () => {
      const loadedInfo = detectLoadedModPalette();
      const groupObj = LT_GROUPS.find(g => g.name === name);
      if (groupObj && loadedInfo.modded) {
        const target = {};
        for (const m of groupObj.members) target[m] = desired;
        const batch = buildCompensatedBatch(target, loadedInfo, false);
        const batchCount = Object.keys(batch.factors).length;
        if (!batchCount) {
          setStatus(name + ": baked 0 in loaded mod (edit config + rebuild to raise)", "bad");
          return;
        }
        await runLiveMutation("Applying " + batchCount + " factors (" + name + ")…", async () => {
          try {
            const res = await apiJson("/api/lighting/live/batch", withPid({ factors: batch.factors, reset_first: false }));
            if (res && res.ok === false) {
              setStatus("Error: " + errText(res, "live group set failed"), "bad");
            } else {
              const notes = fmtCompNotes(batch.bakedZeroKeys, batch.cappedKeys);
              setStatus("Live: " + name + " -> " + desired.toFixed(2) + "x vanilla (" + (res.applied || []).length + " rows" + notes + ")", "ok");
              setTimeout(pollLive, 140);
            }
          } catch (e) {
            setStatus("Error: " + (e.message || String(e)), "bad");
          }
        });
        return;
      }
      if (!groupObj) {
        const comp = computeCompensatedLiveFactor(name, desired, loadedInfo);
        if (comp.bakedZero) {
          setStatus(name + ": baked 0 in loaded mod (edit config + rebuild to raise)", "bad");
          return;
        }
        await runLiveMutation(name + " = " + desired.toFixed(2) + "x", async () => {
          try {
            const res = await apiJson("/api/lighting/live/set", withPid({ name, factor: comp.liveFactor }));
            if (res && res.ok === false) {
              setStatus("Error: " + (res.error || "live set failed"), "bad");
            } else {
              if (loadedInfo.modded && Math.abs(comp.loadedFactor - 1.0) > 0.0005) {
                const capNote = comp.capped ? ", capped at " + LT_MAX_FACTOR + "x" : "";
                setStatus("Live: " + name + " -> " + desired.toFixed(2) + "x vanilla (sent " + comp.liveFactor.toFixed(2) + "x to mod" + capNote + ")", "ok");
              } else {
                setStatus("Live: " + name + " = " + comp.liveFactor.toFixed(2) + "x", "ok");
              }
              setTimeout(pollLive, 140);
            }
          } catch (e) {
            setStatus("Error: " + (e.message || String(e)), "bad");
          }
        });
        return;
      }
      await runLiveMutation(name + " = " + desired.toFixed(2) + "x", async () => {
        try {
          const res = await apiJson("/api/lighting/live/set", withPid({ name, factor: desired }));
          if (res && res.ok === false) {
            setStatus("Error: " + (res.error || "live set failed"), "bad");
          } else {
            setStatus("Live: " + name + " = " + desired.toFixed(2) + "x", "ok");
            setTimeout(pollLive, 140);
          }
        } catch (e) {
          setStatus("Error: " + (e.message || String(e)), "bad");
        }
      });
    }, LT_DEBOUNCE_MS);
  }

  function setDraftFactor(name, factor) {
    if (!LT.draftConfig) return;
    const f = round4(clamp(factor, 0, LT_MAX_FACTOR));
    const map = getActiveFactorMap(LT.draftConfig, LT.selectedArea, LT.selectedPalette);
    if (Math.abs(f - 1.0) <= 0.0005) {
      delete map[name];
    } else {
      map[name] = f;
    }
    updateSaveBar();
    renderTierBar();
    renderAllRows();
    if (LT.liveSync && LT.live.connected) {
      scheduleLiveSet(name, f);
    } else {
      setStatus("Draft: " + name + " = " + f.toFixed(2) + "x", "");
    }
  }

  function setDraftGroup(groupObj, factor) {
    if (!LT.draftConfig) return;
    const f = round4(clamp(factor, 0, LT_MAX_FACTOR));
    const map = getActiveFactorMap(LT.draftConfig, LT.selectedArea, LT.selectedPalette);
    for (const m of groupObj.members) {
      if (Math.abs(f - 1.0) <= 0.0005) {
        delete map[m];
      } else {
        map[m] = f;
      }
    }
    updateSaveBar();
    renderTierBar();
    renderAllRows();
    if (LT.liveSync && LT.live.connected) {
      scheduleLiveSet(groupObj.name, f);
    } else {
      setStatus("Draft: " + groupObj.name + " = " + f.toFixed(2) + "x", "");
    }
  }

  async function connectLiveGame() {
    const pid = currentPidNum()
      || (LT.live.targetPid ? Number(LT.live.targetPid) : null)
      || (LT.live.games[0] && LT.live.games[0].pid ? Number(LT.live.games[0].pid) : null);
    if (!pid) {
      setStatus("Error: no running game PID found", "bad");
      return;
    }
    usePid(pid);
    setStatus("Authorizing PID " + pid + "...", "");
    try {
      await window.StudioLive.authorize(pid);
      setStatus("Connected PID " + pid, "ok");
      await pollLive();
    } catch (e) {
      setStatus("Error: " + (e.message || String(e)), "bad");
      await pollLive();
    }
  }

  function fullVanillaTargetMap(partialFactors) {
    const out = {};
    for (const k of LT_ALL_KEYS) {
      out[k] = (partialFactors && k in partialFactors) ? Number(partialFactors[k]) : 1.0;
    }
    return out;
  }

  async function applyTierPreview(tier) {
    if (!LT.draftConfig) return;
    LT.previewTier = tier;
    renderTierBar();
    const rawTier = tier === "normal"
      ? {}
      : liveOnlyFactors(computeTierFactors(LT.draftConfig, LT.selectedArea, LT.selectedPalette, tier));
    const keys = Object.keys(rawTier);
    const tierInfo = LT_TIERS.find(t => t.key === tier);
    const label = tierInfo ? tierInfo.label : tier;
    if (!LT.live.connected) {
      setStatus("Tier: " + label + " (offline, " + keys.length + " factors)", "");
      return;
    }
    const loadedInfo = detectLoadedModPalette();
    const modBatch = loadedInfo.modded ? buildCompensatedBatch(fullVanillaTargetMap(rawTier), loadedInfo, true) : null;
    const sendCount = loadedInfo.modded ? Object.keys(modBatch.factors).length : (tier === "normal" ? 0 : keys.length);
    const opLabel = sendCount > 0
      ? ("Applying " + sendCount + " factors to game (tier " + label + ")…")
      : ("tier " + label + " reset");
    const root = byId("panel-lighting");
    const tierBtn = root ? root.querySelector('[data-lt-tier="' + tier + '"]') : null;
    await runLiveMutation(opLabel, async () => {
      try {
        if (loadedInfo.modded) {
          const notes = fmtCompNotes(modBatch.bakedZeroKeys, modBatch.cappedKeys);
          if (!Object.keys(modBatch.factors).length) {
            await apiJson("/api/lighting/live/reset", withPid({}));
            setStatus("Live tier: " + label + " (matches loaded mod" + notes + ")", "ok");
          } else {
            const res = await apiJson("/api/lighting/live/batch", withPid({ factors: modBatch.factors, reset_first: true }));
            if (res && res.ok === false) setStatus("Error: " + errText(res, "tier preview failed"), "bad");
            else setStatus("Live tier: " + label + " (" + (res.applied || []).length + " compensated" + notes + ")", "ok");
          }
        } else if (tier === "normal" || !keys.length) {
          await apiJson("/api/lighting/live/reset", withPid({}));
          setStatus("Live tier: " + label + " (1.0x)", "ok");
        } else {
          const res = await apiJson("/api/lighting/live/batch", withPid({ factors: rawTier, reset_first: true }));
          if (res && res.ok === false) setStatus("Error: " + errText(res, "tier preview failed"), "bad");
          else setStatus("Live tier: " + label + " (" + (res.applied || []).length + " rows)", "ok");
        }
      } catch (e) {
        setStatus("Error: " + (e.message || String(e)), "bad");
      } finally {
        setTimeout(pollLive, 160);
      }
    }, tierBtn);
  }

  async function applyPreset(key) {
    if (!LT.draftConfig) return;
    const preset = LT_PRESETS[key];
    if (!preset) return;
    const map = getActiveFactorMap(LT.draftConfig, LT.selectedArea, LT.selectedPalette);
    for (const k of Object.keys(map)) delete map[k];
    for (const [k, v] of Object.entries(preset)) {
      if (Math.abs(v - 1.0) > 0.0005) map[k] = round4(v);
    }
    updateSaveBar();
    renderTierBar();
    renderAllRows();
    if (!LT.live.connected || !LT.liveSync) {
      setStatus("Draft preset: " + key + (LT.live.connected ? " (live sync off)" : " (offline)"), "ok");
      return;
    }
    const loadedInfo = detectLoadedModPalette();
    const modBatch = (key !== "pitch" && loadedInfo.modded)
      ? buildCompensatedBatch(fullVanillaTargetMap(preset), loadedInfo, true)
      : null;
    const sendCount = key === "pitch"
      ? LT_ALL_KEYS.length
      : modBatch
        ? Object.keys(modBatch.factors).length
        : Object.keys(preset).length;
    const opLabel = sendCount > 0
      ? ("Applying " + sendCount + " factors to game (preset " + key + ")…")
      : ("preset " + key + " reset");
    const root = byId("panel-lighting");
    const presetBtn = root ? root.querySelector('[data-lt-preset="' + key + '"]') : null;
    await runLiveMutation(opLabel, async () => {
      try {
        if (key === "pitch") {
          await apiJson("/api/lighting/live/batch", withPid({ factors: { all: 0 }, reset_first: false }));
          setStatus("Live + Draft: Pitch Black", "ok");
        } else if (loadedInfo.modded) {
          const notes = fmtCompNotes(modBatch.bakedZeroKeys, modBatch.cappedKeys);
          if (!Object.keys(modBatch.factors).length) {
            await apiJson("/api/lighting/live/reset", withPid({}));
            setStatus("Live + Draft: " + key + " (matches loaded mod" + notes + ")", "ok");
          } else {
            const res = await apiJson("/api/lighting/live/batch", withPid({ factors: modBatch.factors, reset_first: true }));
            if (res && res.ok === false) setStatus("Error: " + errText(res, "preset failed"), "bad");
            else setStatus("Live + Draft: " + key + " (" + (res.applied || []).length + " compensated" + notes + ")", "ok");
          }
        } else if (key === "reset") {
          await apiJson("/api/lighting/live/reset", withPid({}));
          setStatus("Live + Draft: reset 1.0x", "ok");
        } else {
          const res = await apiJson("/api/lighting/live/batch", withPid({ factors: preset, reset_first: true }));
          if (res && res.ok === false) setStatus("Error: " + errText(res, "preset failed"), "bad");
          else setStatus("Live + Draft: " + key + " (" + (res.applied || []).length + " rows)", "ok");
        }
      } catch (e) {
        setStatus("Error: " + (e.message || String(e)), "bad");
      } finally {
        setTimeout(pollLive, 160);
      }
    }, presetBtn);
  }

  async function applyAreaToGame() {
    const cfg = LT.draftConfig || LT.savedConfig;
    if (!LT.live.connected || !cfg) return;
    const eff = LT.previewTier === "normal"
      ? {}
      : liveOnlyFactors(computeTierFactors(cfg, LT.selectedArea, LT.selectedPalette, LT.previewTier));
    const keys = Object.keys(eff);
    const loadedInfo = detectLoadedModPalette();
    const modBatch = loadedInfo.modded ? buildCompensatedBatch(fullVanillaTargetMap(eff), loadedInfo, true) : null;
    const sendCount = loadedInfo.modded ? Object.keys(modBatch.factors).length : (LT.previewTier === "normal" ? 0 : keys.length);
    const opLabel = sendCount > 0
      ? ("Applying " + sendCount + " factors to game…")
      : "area reset to game";
    await runLiveMutation(opLabel, async () => {
      try {
        if (loadedInfo.modded) {
          const notes = fmtCompNotes(modBatch.bakedZeroKeys, modBatch.cappedKeys);
          if (!Object.keys(modBatch.factors).length) {
            await apiJson("/api/lighting/live/reset", withPid({}));
            setStatus("Live: applied area (matches loaded mod" + notes + ")", "ok");
          } else {
            const res = await apiJson("/api/lighting/live/batch", withPid({ factors: modBatch.factors, reset_first: true }));
            if (res && res.ok === false) setStatus("Error: " + errText(res, "apply failed"), "bad");
            else setStatus("Live: applied area (" + (res.applied || []).length + " compensated" + notes + ")", "ok");
          }
        } else if (LT.previewTier === "normal" || !keys.length) {
          await apiJson("/api/lighting/live/reset", withPid({}));
          setStatus("Live: applied area (1.0x vanilla)", "ok");
        } else {
          const res = await apiJson("/api/lighting/live/batch", withPid({ factors: eff, reset_first: true }));
          if (res && res.ok === false) setStatus("Error: " + errText(res, "apply failed"), "bad");
          else setStatus("Live: applied area (" + (res.applied || []).length + " rows)", "ok");
        }
      } catch (e) {
        setStatus("Error: " + (e.message || String(e)), "bad");
      } finally {
        setTimeout(pollLive, 160);
      }
    }, byId("lt-apply-saved-btn"));
  }

  async function resetGameOnly() {
    if (!LT.live.connected) return;
    await runLiveMutation("clearing live overrides", async () => {
      try {
        await apiJson("/api/lighting/live/reset", withPid({}));
        setStatus("Live: cleared live overrides", "ok");
      } catch (e) {
        setStatus("Error: " + (e.message || String(e)), "bad");
      } finally {
        setTimeout(pollLive, 160);
      }
    }, byId("lt-reset-game-btn"));
  }

  async function setGameTime(hour) {
    if (!LT.live.connected) return;
    const root = byId("panel-lighting");
    const hourBtn = root ? root.querySelector('[data-lt-hour="' + hour + '"]') : null;
    await runLiveMutation("time " + hour + ":00", async () => {
      try {
        const res = await apiJson("/api/lighting/live/time", withPid({ hour }));
        if (res && res.ok === false) setStatus("Error: " + errText(res, "time set failed"), "bad");
        else setStatus("Live: time " + hour + ":00", "ok");
      } catch (e) {
        setStatus("Error: " + (e.message || String(e)), "bad");
      } finally {
        setTimeout(pollLive, 250);
      }
    }, hourBtn);
  }

  async function saveConfig() {
    if (!LT.draftConfig || !LT.editable || LT.saving) return;
    LT.saving = true;
    setStatus("Saving darkness_config.json...", "");
    try {
      const res = await apiJson("/api/lighting/config", LT.draftConfig);
      LT.savedConfig = extractConfig(res);
      LT.draftConfig = cloneJson(LT.savedConfig);
      LT.configPath = res.path || LT.configPath;
      LT.editable = !!res.editable;
      updateSaveBar();
      renderAreaSelectors();
      renderTierBar();
      renderAllRows();
      renderNaviTab();
      setStatus("Saved darkness_config.json", "ok");
    } catch (e) {
      setStatus("Error: save failed (" + (e.message || e) + ")", "bad");
    } finally {
      LT.saving = false;
      renderActorTab();
    }
  }

  function revertConfig() {
    if (!LT.savedConfig) return;
    LT.draftConfig = cloneJson(LT.savedConfig);
    if (LT.selectedArea !== "default" && !(LT.draftConfig.areas && LT.draftConfig.areas[LT.selectedArea])) {
      LT.selectedArea = "default";
      LT.selectedPalette = "";
    }
    if (LT.selectedPalette) {
      const area = getEntry(LT.draftConfig, LT.selectedArea);
      if (!area || !area.palette_overrides || !area.palette_overrides[LT.selectedPalette]) {
        LT.selectedPalette = "";
      }
    }
    updateSaveBar();
    renderAreaSelectors();
    renderTierBar();
    renderAllRows();
    renderNaviTab();
    renderActorTab();
    setStatus("Reverted unsaved draft edits", "");
  }

  function updateSyncUi() {
    const syncBtn = byId("lt-sync-toggle");
    const presetMode = byId("lt-preset-mode");
    if (syncBtn) {
      syncBtn.textContent = LT.liveSync ? "Live Preview: ON" : "Live Preview: OFF";
      syncBtn.classList.toggle("on", LT.liveSync);
      syncBtn.title = LT.liveSync
        ? "Sliders and presets update both Draft JSON and the connected Live Game"
        : "Sliders and presets edit Draft JSON only without sending live updates";
    }
    if (presetMode) {
      if (LT.live.connected && LT.liveSync) {
        presetMode.textContent = "Edits Draft + Live";
      } else if (LT.live.connected) {
        presetMode.textContent = "Edits Draft only (Sync OFF)";
      } else {
        presetMode.textContent = "Edits Draft only (Offline)";
      }
    }
  }

  function updateSaveBar() {
    const diffs = countConfigDiffs();
    const badge = byId("lt-dirty-badge");
    const saveBtn = byId("lt-save-btn");
    const revBtn = byId("lt-revert-btn");
    const applyBtn = byId("lt-apply-saved-btn");
    const rstGameBtn = byId("lt-reset-game-btn");
    const pathEl = byId("lt-config-path");

    if (badge) {
      if (diffs > 0) {
        badge.textContent = diffs + (diffs === 1 ? " unsaved change" : " unsaved changes");
        badge.className = "lt-badge warn";
      } else {
        badge.textContent = "Saved";
        badge.className = "lt-badge ok";
      }
    }
    if (saveBtn) {
      saveBtn.disabled = !LT.editable || diffs === 0;
      saveBtn.title = LT.editable ? "Write draft changes to darkness_config.json" : "Read-only (no editable --data directory)";
    }
    if (revBtn) revBtn.disabled = diffs === 0;
    if (applyBtn) applyBtn.disabled = !LT.live.connected || (!LT.draftConfig && !LT.savedConfig);
    if (rstGameBtn) rstGameBtn.disabled = !LT.live.connected;
    if (pathEl) {
      pathEl.textContent = LT.configPath ? LT.configPath : "(embedded read-only config)";
    }
  }

  function renderTierBar() {
    const root = byId("panel-lighting");
    if (!root || !LT.draftConfig) return;
    const effDh = effectiveDeadHands(LT.draftConfig, LT.selectedArea);
    for (const btn of root.querySelectorAll("[data-lt-tier]")) {
      const tk = btn.dataset.ltTier;
      btn.classList.toggle("on", tk === LT.previewTier);
      const used = tk === "super" || tk === "normal" || (tk === "medium" && effDh >= 2) || (tk === "little" && effDh >= 3);
      btn.title = used
        ? "Preview " + btn.textContent + " tier factors live"
        : "Not used by a " + effDh + "-Dead-Hand area; click to preview anyway";
    }
    const summary = byId("lt-tier-summary");
    if (summary) {
      const factors = computeTierFactors(LT.draftConfig, LT.selectedArea, LT.selectedPalette, LT.previewTier);
      const entries = Object.entries(factors);
      const area = LT.selectedArea !== "default" ? getEntry(LT.draftConfig, LT.selectedArea) : null;
      const hasCustom = !!(area && area.tier_overrides && area.tier_overrides[LT.previewTier] && Object.keys(area.tier_overrides[LT.previewTier]).length);
      if (LT.previewTier === "normal") {
        summary.textContent = "Normal (1.00x vanilla, curse cleared)";
      } else if (!entries.length) {
        summary.textContent = LT.previewTier + " (no overrides, 1.00x vanilla)";
      } else {
        const preview = entries.slice(0, 4).map(([k, v]) => k + " " + Number(v).toFixed(2) + "x").join(", ");
        const more = entries.length > 4 ? " +" + (entries.length - 4) + " more" : "";
        const srcTag = LT.previewTier === "super"
          ? "base"
          : hasCustom
            ? "custom"
            : LT.previewTier === "medium" ? "auto med" : "auto lit";
        summary.textContent = srcTag + ": " + preview + more;
      }
    }
  }

  function renderLiveHeader() {
    const connPill = byId("lt-conn-pill");
    const dot = byId("lt-dot");
    const conn = byId("lt-conn");
    const connectBtn = byId("lt-connect-btn");
    const banner = byId("lt-offline-banner");
    const darkCallout = byId("lt-dark-mod-callout");
    const pidSel = byId("lt-pid-select");
    const palsBox = byId("lt-pals");
    const jumpBtn = byId("lt-jump-live");
    const live = LT.live;
    const hasGames = live.games.length > 0;
    const connState = live.connected ? "ok" : hasGames ? "warn" : "bad";

    if (!LT.selectedPid && live.games.length === 1 && live.games[0] && live.games[0].pid) {
      LT.selectedPid = String(live.games[0].pid);
    }

    if (connPill) connPill.className = "lt-conn-pill " + connState;
    if (dot) dot.className = "lt-dot " + connState;
    if (conn) {
      if (live.connected) {
        const parts = [];
        if (live.pid) parts.push("PID " + live.pid);
        if (live.map) parts.push(live.map);
        parts.push(live.have ? ("frame " + (live.frame || 0)) : "hooks armed");
        conn.textContent = parts.join(" · ");
      } else if (hasGames) {
        const p = currentPidNum() || live.games[0].pid;
        conn.textContent = "Game detected (PID " + p + ") · not authorized";
      } else {
        conn.textContent = live.reason || "No running game";
      }
    }

    if (connectBtn) {
      const showConnect = hasGames && !live.connected;
      connectBtn.hidden = !showConnect;
      if (showConnect) {
        const target = currentPidNum() || (live.games[0] && live.games[0].pid);
        connectBtn.textContent = target ? ("Connect / Authorize PID " + target) : "Connect / Authorize Game";
      }
    }

    if (banner) {
      if (live.connected) {
        banner.hidden = true;
      } else if (hasGames) {
        banner.hidden = false;
        banner.textContent = "Game detected but not authorized for live control (" + (live.reason || "click Connect / Authorize above") + "). You can still edit and save darkness_config.json.";
      } else {
        banner.hidden = false;
        banner.textContent = "Offline mode (" + (live.reason || "no Longshot game connected") + "). You can edit and save darkness_config.json; live preview actions are disabled.";
      }
    }

    if (darkCallout) {
      const loadedInfo = detectLoadedModPalette();
      darkCallout.hidden = !loadedInfo.modded;
      if (loadedInfo.modded) {
        darkCallout.textContent = "Mod-aware mode active (" + loadedInfo.paletteName + "): sliders & Tier Preview target values relative to vanilla and automatically compensate for the loaded mod (up to Longshot's 16x cap). Channels baked to 0 in the mod cannot be raised live.";
      }
    }

    if (pidSel) {
      const prev = LT.selectedPid;
      pidSel.replaceChildren();
      pidSel.appendChild(mk("option", { value: "", text: "Auto" + (live.targetPid ? " (PID " + live.targetPid + ")" : "") }));
      const seen = new Set();
      for (const g of (live.games || [])) {
        if (!g || !g.pid || seen.has(g.pid)) continue;
        seen.add(g.pid);
        const tag = g.user ? " (" + g.user + ")" : g.takeover ? " (takeover)" : g.pipe ? " (pipe)" : "";
        pidSel.appendChild(mk("option", { value: String(g.pid), text: "PID " + g.pid + tag + (live.pid === g.pid ? " *" : "") }));
      }
      if (prev && !seen.has(Number(prev))) {
        pidSel.appendChild(mk("option", { value: prev, text: "PID " + prev }));
      }
      pidSel.value = prev;
    }

    if (palsBox) {
      palsBox.replaceChildren();
      const list = live.connected ? (live.palettes || []) : [];
      if (!live.connected) {
        palsBox.appendChild(mk("span", { className: "lt-meta-line", text: "Connect a game to inspect active blended palettes." }));
      } else if (!list.length) {
        palsBox.appendChild(mk("span", { className: "lt-meta-line", text: "No blended palettes captured yet." }));
      } else {
        for (const p of list) {
          const dark = isDarkModPalette(p);
          const el = mk("span", {
            className: "lt-pal" + (p.demo ? " demo" : "") + (dark ? " darkmod" : ""),
            title: p.res || ""
          },
            mk("span", { text: (p.name || "(unnamed)") + (p.demo ? " [demo]" : "") })
          );
          if (p.res) {
            el.appendChild(mk("small", { text: stripPalettePrefix(p.res) }));
          }
          palsBox.appendChild(el);
        }
      }
    }

    if (jumpBtn) {
      const matched = live.connected ? findAreaForLive(LT.draftConfig, live.map, live.palettes) : null;
      jumpBtn.disabled = !matched;
      if (matched) {
        const area = LT.draftConfig && LT.draftConfig.areas && LT.draftConfig.areas[matched];
        jumpBtn.textContent = "Jump to Live Area (" + ((area && area.label) || matched) + ")";
        jumpBtn.dataset.area = matched;
      } else {
        jumpBtn.textContent = "Jump to Live Area";
        jumpBtn.dataset.area = "";
      }
    }

    for (const btn of document.querySelectorAll("#panel-lighting [data-lt-hour]")) {
      btn.disabled = !live.connected;
    }
    updateSyncUi();
    updateSaveBar();
  }

  function renderAreaSelectors() {
    const areaSel = byId("lt-area-select");
    const palSel = byId("lt-pal-select");
    const addPalBtn = byId("lt-add-pal-btn");
    const rmPalBtn = byId("lt-rm-pal-btn");
    const stormChk = byId("lt-storm-chk");
    const dhSel = byId("lt-dead-hands-select");
    const cbSel = byId("lt-cursed-by-select");
    const bgmSel = byId("lt-bgm-select");
    const handsMax = byId("lt-hands-max");
    const handsInt = byId("lt-hands-interval");
    const handsClr = byId("lt-hands-clear");
    const areaMeta = byId("lt-area-meta");
    const detailsSum = byId("lt-details-summary");
    if (!areaSel || !LT.draftConfig) return;

    areaSel.replaceChildren();
    areaSel.appendChild(mk("option", { value: "default", text: "default - Default Fallback" }));

    const areas = LT.draftConfig.areas || {};
    for (const [key, area] of Object.entries(areas)) {
      const dh = Number(area.dead_hands ?? 1);
      const dhTag = dh === 0 ? "linked" : dh + "DH";
      const customCnt = Object.keys(area.factors || {}).length;
      const ovCnt = Object.keys(area.palette_overrides || {}).length;
      const fTag = customCnt || ovCnt ? customCnt + "f" + (ovCnt ? ", " + ovCnt + "ov" : "") : "default";
      areaSel.appendChild(mk("option", {
        value: key,
        text: (area.label || key) + " [" + key + "] (" + dhTag + ", " + fTag + ")"
      }));
    }
    if (LT.selectedArea !== "default" && !areas[LT.selectedArea]) {
      LT.selectedArea = "default";
      LT.selectedPalette = "";
    }
    areaSel.value = LT.selectedArea;

    const entry = getEntry(LT.draftConfig, LT.selectedArea);
    if (stormChk && entry) {
      stormChk.checked = !!entry.storm;
    }

    const isArea = LT.selectedArea !== "default" && !!entry;
    if (palSel) {
      palSel.replaceChildren();
      palSel.appendChild(mk("option", { value: "", text: isArea ? "(Area base factors)" : "(N/A for default)" }));
      palSel.disabled = !isArea;
      if (isArea) {
        const ovs = entry.palette_overrides || {};
        for (const pk of Object.keys(ovs)) {
          palSel.appendChild(mk("option", {
            value: pk,
            text: "Palette: " + pk + " (" + Object.keys(ovs[pk] || {}).length + "f)"
          }));
        }
        if (LT.selectedPalette && !ovs[LT.selectedPalette]) LT.selectedPalette = "";
        palSel.value = LT.selectedPalette;
      } else {
        LT.selectedPalette = "";
      }
    }
    if (addPalBtn) addPalBtn.disabled = !isArea;
    if (rmPalBtn) rmPalBtn.disabled = !isArea || !LT.selectedPalette;

    if (dhSel) {
      dhSel.disabled = !isArea;
      dhSel.value = isArea ? String(Number(entry.dead_hands ?? 1)) : "1";
    }

    if (cbSel) {
      cbSel.replaceChildren();
      const isLinked = isArea && Number(entry.dead_hands ?? 1) === 0;
      cbSel.disabled = !isLinked;
      if (!isLinked) {
        cbSel.appendChild(mk("option", { value: "", text: isArea ? "(Host area)" : "(N/A for default)" }));
        cbSel.value = "";
      } else {
        const hosts = hostAreasList(LT.draftConfig, LT.selectedArea);
        for (const [hk, ha] of hosts) {
          cbSel.appendChild(mk("option", {
            value: hk,
            text: (ha.label || hk) + " (" + Number(ha.dead_hands ?? 1) + "DH)"
          }));
        }
        cbSel.value = entry.cursed_by || (hosts[0] ? hosts[0][0] : "");
      }
    }

    if (bgmSel) {
      bgmSel.replaceChildren();
      bgmSel.appendChild(mk("option", { value: "auto", text: "Auto (seed-selected)" }));
      for (const track of (LT.draftConfig.bgm_candidates || [])) {
        bgmSel.appendChild(mk("option", { value: track, text: track }));
      }
      bgmSel.disabled = !isArea;
      bgmSel.value = isArea ? (entry.bgm || "auto") : "auto";
    }

    const defH = defaultHandsOf(LT.draftConfig);
    if (handsMax && handsInt) {
      if (!isArea) {
        handsMax.value = String(defH.max_active);
        handsMax.placeholder = String(defH.max_active);
        handsInt.value = String(defH.interval_frames);
        handsInt.placeholder = String(defH.interval_frames);
        if (handsClr) handsClr.disabled = true;
      } else if (entry.hands) {
        handsMax.value = String(entry.hands.max_active);
        handsMax.placeholder = String(defH.max_active);
        handsInt.value = String(entry.hands.interval_frames);
        handsInt.placeholder = String(defH.interval_frames);
        if (handsClr) handsClr.disabled = false;
      } else {
        handsMax.value = "";
        handsMax.placeholder = String(defH.max_active) + " (default)";
        handsInt.value = "";
        handsInt.placeholder = String(defH.interval_frames) + " (default)";
        if (handsClr) handsClr.disabled = true;
      }
    }

    if (detailsSum && entry) {
      if (!isArea) {
        detailsSum.textContent = "Storm " + (entry.storm ? "ON" : "OFF") + " · Hands " + defH.max_active + " / " + defH.interval_frames + "f";
      } else {
        const dh = Number(entry.dead_hands ?? 1);
        const dhStr = dh === 0 ? ("Linked -> " + (entry.cursed_by || "?")) : (dh + "DH");
        const bgmStr = entry.bgm || "auto";
        detailsSum.textContent = dhStr + " · Storm " + (entry.storm ? "ON" : "OFF") + " · BGM: " + bgmStr;
      }
    }

    if (areaMeta && entry) {
      if (LT.selectedArea === "default") {
        areaMeta.textContent = "Fallback multipliers and roaming hand defaults for areas without overrides.";
      } else {
        const maps = (entry.maps || []).join(", ") || "none";
        const pals = (entry.palettes || []).join(", ") || "none";
        const emptyNote = !Object.keys(entry.factors || {}).length && !LT.selectedPalette
          ? " · Inherits default factors"
          : "";
        areaMeta.textContent = "Maps: " + maps + " · Palettes: " + pals + emptyNote;
      }
    }
  }

  function liveRowMap() {
    const out = {};
    if (LT.live.connected) {
      for (const r of (LT.live.values || [])) {
        if (r && r.name) out[r.name] = r;
      }
    }
    return out;
  }

  function renderGroups() {
    const box = byId("lt-groups");
    if (!box) return;
    const factors = getActiveFactorMap(LT.draftConfig, LT.selectedArea, LT.selectedPalette);
    for (const g of LT_GROUPS) {
      let row = box.querySelector('[data-lt-group="' + g.name + '"]');
      if (!row) {
        const rng = mk("input", { type: "range", min: "0", max: String(g.max), step: "0.05", value: "1" });
        const num = mk("input", { type: "number", className: "lt-num", min: "0", max: "16", step: "0.05", value: "1" });
        const zeroBtn = mk("button", { type: "button", className: "lt-mini zero", title: "Zero (0x)", text: "0" });
        const rstBtn = mk("button", { type: "button", className: "lt-mini rst", title: "Reset (1x)", text: "↺" });
        row = mk("div", { className: "lt-srow", dataset: { ltGroup: g.name } },
          mk("div", { className: "lt-shead" },
            mk("span", { className: "lt-sname" },
              mk("b", { text: g.label }),
              mk("span", { className: "lt-skey", text: g.name })
            ),
            mk("span", { className: "lt-badge", text: g.members.length + " rows" })
          ),
          mk("div", { className: "lt-sdesc", text: g.desc }),
          mk("div", { className: "lt-sctrl" }, rng, num, zeroBtn, rstBtn)
        );
        guardEdit(rng);
        guardEdit(num);
        rng.addEventListener("input", () => {
          num.value = Number(rng.value).toFixed(2);
          setDraftGroup(g, Number(rng.value));
        });
        num.addEventListener("keydown", e => { if (e.key === "Enter") num.blur(); });
        num.addEventListener("change", () => {
          const f = clamp(parseFloat(num.value) || 0, 0, LT_MAX_FACTOR);
          num.value = f.toFixed(2);
          rng.value = String(clamp(f, 0, g.max));
          setDraftGroup(g, f);
        });
        zeroBtn.addEventListener("click", () => {
          rng.value = "0"; num.value = "0.00"; setDraftGroup(g, 0);
        });
        rstBtn.addEventListener("click", () => {
          rng.value = "1"; num.value = "1.00"; setDraftGroup(g, 1);
        });
        box.appendChild(row);
      }
      if (LT.activeEdit === 0) {
        const vals = g.members.map(m => (m in factors ? Number(factors[m]) : 1.0));
        const allSame = vals.every(v => Math.abs(v - vals[0]) < 0.001);
        const show = allSame ? vals[0] : 1.0;
        const rng = row.querySelector('input[type="range"]');
        const num = row.querySelector(".lt-num");
        rng.value = String(clamp(show, 0, g.max));
        num.value = show.toFixed(2);
      }
    }
  }

  function renderValueRow(container, name, liveItem, draftFactor, loadedInfo) {
    const meta = LT_ROW_META[name] || { kind: "float", label: name, desc: "" };
    const isRgb = meta.kind === "rgb";
    const isAlpha = meta.kind === "alpha";
    const isLive = LT.live.connected && !!liveItem;
    const hasRaw = isLive && liveItem.raw !== null && liveItem.raw !== undefined;
    const rawScalar = isAlpha
      ? (hasRaw && Array.isArray(liveItem.raw) ? Number(liveItem.raw[3]) : null)
      : (!isRgb && hasRaw ? Number(liveItem.raw) : null);
    const drawnScalar = isAlpha
      ? (isLive && Array.isArray(liveItem.drawn) ? Number(liveItem.drawn[3]) : null)
      : (!isRgb && isLive && liveItem.drawn !== null && liveItem.drawn !== undefined ? Number(liveItem.drawn) : null);
    const rawPeak = isRgb && hasRaw && Array.isArray(liveItem.raw)
      ? Math.max(Number(liveItem.raw[0]) || 0, Number(liveItem.raw[1]) || 0, Number(liveItem.raw[2]) || 0)
      : 0;
    const rawIsZero = hasRaw && (isRgb ? rawPeak <= 1e-6 : Math.abs(rawScalar || 0) <= 1e-6);
    const factor = Number(draftFactor);
    const savedFactor = readSavedFactor(LT.selectedArea, LT.selectedPalette, name);
    const dirty = Math.abs(factor - savedFactor) > 0.0005;
    const modified = Math.abs(factor - 1.0) > 0.0005;
    const modInfo = loadedInfo || detectLoadedModPalette();
    const comp = modInfo.modded ? computeCompensatedLiveFactor(name, factor, modInfo) : null;

    let row = container.querySelector('[data-lt-name="' + name + '"]');
    if (!row) {
      const picker = isRgb ? mk("input", { type: "color", className: "lt-picker", title: "Adjust brightness via RGB picker" }) : null;
      const rng = mk("input", { type: "range", min: "0", max: "4", step: "0.05", value: "1" });
      const num = mk("input", { type: "number", className: "lt-num", min: "0", max: "16", step: "0.05", value: "1" });
      const zeroBtn = mk("button", { type: "button", className: "lt-mini zero", title: "Zero (0x)", text: "0" });
      const rstBtn = mk("button", { type: "button", className: "lt-mini rst", title: "Reset to 1.0x", text: "↺" });
      row = mk("div", { className: "lt-srow", dataset: { ltName: name } },
        mk("div", { className: "lt-shead" },
          mk("span", { className: "lt-sname" },
            mk("span", { className: "sun-swatch" }),
            mk("b", { text: meta.label }),
            mk("span", { className: "lt-skey", text: name })
          ),
          mk("span", { className: "rbadges" })
        ),
        mk("div", { className: "lt-sdesc", text: meta.desc }),
        mk("div", { className: "lt-readouts" },
          mk("span", { className: "lt-rd-cfg" }),
          mk("span", { className: "lt-rd-live" }),
          mk("span", { className: "lt-rd-mod", hidden: true })
        ),
        mk("div", { className: "lt-sctrl" + (isRgb ? " rgb" : "") }, picker, rng, num, zeroBtn, rstBtn)
      );

      guardEdit(rng);
      guardEdit(num);
      if (picker) guardEdit(picker);

      rng.addEventListener("input", () => {
        const ctx = row._ctx;
        if (!ctx) return;
        if (!ctx.useLiveScalar) {
          const f = clamp(Number(rng.value), 0, LT_MAX_FACTOR);
          num.value = f.toFixed(2);
          setDraftFactor(name, f);
        } else {
          const target = Number(rng.value);
          num.value = fmtNum(target);
          setDraftFactor(name, target / ctx.rawScalar);
        }
      });

      num.addEventListener("keydown", e => { if (e.key === "Enter") num.blur(); });
      num.addEventListener("change", () => {
        const ctx = row._ctx;
        if (!ctx) return;
        const typed = Math.max(0, parseFloat(num.value) || 0);
        if (!ctx.useLiveScalar) {
          const f = clamp(typed, 0, LT_MAX_FACTOR);
          num.value = f.toFixed(2);
          if (f > Number(rng.max)) rng.max = String(Math.min(LT_MAX_FACTOR, Math.ceil(f)));
          rng.value = String(clamp(f, 0, Number(rng.max)));
          setDraftFactor(name, f);
        } else {
          const f = clamp(typed / ctx.rawScalar, 0, LT_MAX_FACTOR);
          const actual = ctx.rawScalar * f;
          num.value = fmtNum(actual);
          if (actual > Number(rng.max)) rng.max = String(actual);
          rng.value = String(actual);
          setDraftFactor(name, f);
        }
      });

      if (picker) {
        picker.addEventListener("input", () => {
          const ctx = row._ctx;
          if (!ctx || !ctx.liveItem || !Array.isArray(ctx.liveItem.raw)) return;
          const raw = ctx.liveItem.raw;
          const peak = Math.max(Number(raw[0]) || 0, Number(raw[1]) || 0, Number(raw[2]) || 0, 1.0);
          const normRaw = [raw[0] / peak, raw[1] / peak, raw[2] / peak];
          const baseLum = rgbLum(normRaw);
          if (baseLum <= 1e-6) return;
          const pickedLum = hexToLinLum(picker.value);
          const f = clamp(pickedLum / baseLum, 0, LT_MAX_FACTOR);
          num.value = f.toFixed(2);
          rng.value = String(clamp(f, 0, Number(rng.max)));
          setDraftFactor(name, f);
        });
      }

      zeroBtn.addEventListener("click", () => setDraftFactor(name, 0));
      rstBtn.addEventListener("click", () => setDraftFactor(name, 1.0));
      container.appendChild(row);
    }

    const useLiveScalar = isLive && LT.liveSync && !modInfo.modded && !isRgb && hasRaw && !rawIsZero;
    row._ctx = { liveItem, rawScalar, useLiveScalar };
    row.className = "lt-srow" + (dirty ? " dirty" : modified ? " mod" : "") + (isLive && !hasRaw ? " dim" : "");

    const sunSw = row.querySelector(".sun-swatch");
    sunSw.replaceChildren();
    if (isAlpha && hasRaw) {
      sunSw.appendChild(mk("span", {
        className: "lt-swatch",
        style: { background: rgbToHex(liveItem.drawn || liveItem.raw) },
        title: "Sun RGB " + fmtRgb(liveItem.raw)
      }));
    }

    const badges = row.querySelector(".rbadges");
    badges.replaceChildren();
    const addBadge = (txt, cls) => {
      badges.appendChild(mk("span", { className: "lt-badge" + (cls ? " " + cls : ""), text: txt }));
    };
    if (isRgb && hasRaw && rawPeak > 1.001) addBadge("HDR " + rawPeak.toFixed(2) + "x", "info");
    if (dirty) addBadge("unsaved", "warn");
    if (meta.group) addBadge(meta.group);

    const rdCfg = row.querySelector(".lt-rd-cfg");
    rdCfg.className = "lt-rd-cfg" + (dirty ? " dirty" : modified ? " mod" : "");
    rdCfg.textContent = "Config: " + factor.toFixed(2) + "x" + (dirty ? (" (was " + savedFactor.toFixed(2) + "x)") : "");

    const rdLive = row.querySelector(".lt-rd-live");
    rdLive.replaceChildren();
    const liveFac = isLive && liveItem.factor !== undefined ? Number(liveItem.factor) : null;
    const liveFacTag = liveFac !== null ? (" (" + liveFac.toFixed(2) + "x)") : "";
    if (!isLive) {
      rdLive.className = "lt-rd-live";
      rdLive.textContent = "Game: offline";
    } else if (!hasRaw) {
      rdLive.className = "lt-rd-live warn";
      rdLive.textContent = "Game: inactive in this area";
    } else if (rawIsZero) {
      rdLive.className = "lt-rd-live warn";
      rdLive.textContent = "Game: 0 (locked at 0 live)";
    } else if (isRgb) {
      const rawHex = rgbToHex(liveItem.raw);
      const drawnHex = rgbToHex(liveItem.drawn || liveItem.raw);
      rdLive.className = "lt-rd-live ok";
      rdLive.append(
        document.createTextNode("Game: "),
        mk("span", { className: "lt-swatch sm", style: { background: rawHex } }),
        document.createTextNode(" " + fmtRgb(liveItem.raw) + " → "),
        mk("span", { className: "lt-swatch sm", style: { background: drawnHex } }),
        document.createTextNode(" " + fmtRgb(liveItem.drawn) + liveFacTag)
      );
    } else if (isAlpha) {
      rdLive.className = "lt-rd-live ok";
      rdLive.textContent = "Game: " + fmtNum(rawScalar) + " → " + fmtNum(drawnScalar) + liveFacTag;
    } else {
      rdLive.className = "lt-rd-live ok";
      rdLive.textContent = "Game: " + fmtNum(rawScalar) + " → " + fmtNum(drawnScalar) + liveFacTag;
    }

    const rdMod = row.querySelector(".lt-rd-mod");
    if (rdMod) {
      if (modInfo.modded && comp) {
        rdMod.hidden = false;
        if (comp.bakedZero) {
          rdMod.className = "lt-rd-mod warn";
          rdMod.textContent = "Mod: 0.00x · Baked 0 in mod";
        } else if (comp.capped) {
          rdMod.className = "lt-rd-mod warn";
          rdMod.textContent = "Mod: " + comp.loadedFactor.toFixed(2) + "x · Live mult: " + comp.liveFactor.toFixed(2) + "x (Capped 16x)";
        } else {
          rdMod.className = "lt-rd-mod";
          rdMod.textContent = "Mod: " + comp.loadedFactor.toFixed(2) + "x · Live mult: " + comp.liveFactor.toFixed(2) + "x";
        }
      } else {
        rdMod.hidden = true;
      }
    }

    const rng = row.querySelector('input[type="range"]');
    const num = row.querySelector(".lt-num");
    const picker = row.querySelector(".lt-picker");
    const zeroBtn = row.querySelector(".zero");
    const rstBtn = row.querySelector(".rst");

    rng.disabled = false;
    num.disabled = false;
    if (picker) picker.disabled = !isLive || !hasRaw || rawIsZero;
    zeroBtn.disabled = false;
    rstBtn.disabled = !modified;

    if (LT.activeEdit === 0) {
      if (useLiveScalar) {
        const curDrawn = drawnScalar !== null ? drawnScalar : rawScalar * factor;
        const maxSlider = Math.max(rawScalar * 4, curDrawn || 0);
        const step = smartStep(rawScalar);
        rng.min = "0";
        rng.max = String(maxSlider);
        rng.step = String(step);
        rng.value = String(curDrawn);
        num.min = "0";
        num.max = String(rawScalar * LT_MAX_FACTOR);
        num.step = String(step);
        num.value = fmtNum(curDrawn);
      } else {
        rng.min = "0";
        rng.max = String(Math.max(4, Math.ceil(factor)));
        rng.step = "0.05";
        rng.value = String(factor);
        num.min = "0";
        num.max = String(LT_MAX_FACTOR);
        num.step = "0.05";
        num.value = factor.toFixed(2);
        if (picker && isLive && hasRaw) {
          picker.value = rgbToHex(liveItem.drawn || liveItem.raw);
        }
      }
    }
  }

  function renderAllRows() {
    if (!LT.draftConfig) return;
    renderGroups();
    const factors = getActiveFactorMap(LT.draftConfig, LT.selectedArea, LT.selectedPalette);
    const liveMap = liveRowMap();
    const loadedInfo = detectLoadedModPalette();
    const coreBox = byId("lt-core-rows");
    const fogBox = byId("lt-fog-rows");
    if (coreBox) {
      for (const name of LT_CORE_ORDER) {
        const f = name in factors ? Number(factors[name]) : 1.0;
        renderValueRow(coreBox, name, liveMap[name] || null, f, loadedInfo);
      }
    }
    if (fogBox) {
      for (const name of LT_FOG_ORDER) {
        const f = name in factors ? Number(factors[name]) : 1.0;
        renderValueRow(fogBox, name, liveMap[name] || null, f, loadedInfo);
      }
    }
  }

  function getNaviDraft() {
    if (!LT.draftConfig) return {};
    return (LT.draftConfig.navi && typeof LT.draftConfig.navi === "object") ? LT.draftConfig.navi : {};
  }

  function cleanNaviDraft() {
    if (!LT.draftConfig || !LT.draftConfig.navi) return;
    if (!Object.keys(LT.draftConfig.navi).length) delete LT.draftConfig.navi;
  }

  function setNaviDraftField(field, value) {
    if (!LT.draftConfig) return;
    if (!LT.draftConfig.navi || typeof LT.draftConfig.navi !== "object") LT.draftConfig.navi = {};
    const navi = LT.draftConfig.navi;
    let livePatch = null;
    let cleared = false;
    if (field === "intensity_factor" || field === "radius_factor") {
      if (value === null || value === undefined) {
        delete navi[field];
        livePatch = { [field]: 1.0 };
      } else {
        const f = round4(clamp(value, 0, LT_MAX_LIGHT_FACTOR));
        if (Math.abs(f - 1.0) <= 0.0005) delete navi[field];
        else navi[field] = f;
        livePatch = { [field]: f };
      }
    } else if (field === "color_factor") {
      if (!Array.isArray(value) || value.length !== 3) {
        delete navi.color_factor;
        livePatch = { color_factor: [1, 1, 1] };
      } else {
        const rgb = value.map(v => round4(clamp(v, 0, LT_MAX_COLOR)));
        if (rgb.every(c => Math.abs(c - 1.0) <= 0.0005)) delete navi.color_factor;
        else navi.color_factor = rgb;
        livePatch = { color_factor: rgb };
      }
    } else if (field === "intensity") {
      if (value === null || value === undefined || value === "") {
        delete navi.intensity;
        cleared = true;
      } else {
        const v = round4(clamp(value, 0, LT_MAX_INTENSITY));
        navi.intensity = v;
        livePatch = { intensity: v };
      }
    } else if (field === "radius") {
      if (value === null || value === undefined || value === "") {
        delete navi.radius;
        cleared = true;
      } else {
        const v = round4(clamp(value, LT_MIN_RADIUS, LT_MAX_RADIUS));
        navi.radius = v;
        livePatch = { radius: v };
      }
    } else if (field === "color") {
      if (!Array.isArray(value) || value.length !== 3) {
        delete navi.color;
        cleared = true;
      } else {
        const rgb = value.map(v => round4(clamp(v, 0, LT_MAX_COLOR)));
        navi.color = rgb;
        livePatch = { color: rgb };
      }
    }
    cleanNaviDraft();
    updateSaveBar();
    renderNaviTab();
    if (!livePatch && !cleared) return;
    if (LT.liveSync && LT.live.connected && !LT.naviLive.notSupported) {
      if (cleared) scheduleNaviLiveResync(field);
      else scheduleNaviLiveSet(field, livePatch);
    } else {
      setStatus("Navi draft: " + field + (cleared ? " cleared" : " updated"), "");
    }
  }

  async function pushNaviDraftLive() {
    const reset = await apiJson("/api/lighting/live/navi/reset", withPid({}));
    if (reset && reset.ok === false) throw new Error(errText(reset, "navi reset failed"));
    const navi = getNaviDraft();
    const count = Object.keys(navi).length;
    if (count > 0) {
      const res = await apiJson("/api/lighting/live/navi/set", withPid(navi));
      if (res && res.ok === false) throw new Error(errText(res, "navi set failed"));
    }
    return count;
  }

  function scheduleNaviLiveResync(timerKey) {
    if (!LT.liveSync || !LT.live.connected || LT.naviLive.notSupported) return;
    clearTimeout(LT.naviTimers[timerKey]);
    LT.naviTimers[timerKey] = setTimeout(async () => {
      await runLiveMutation("Navi " + timerKey, async () => {
        try {
          await pushNaviDraftLive();
          setStatus("Live Navi: " + timerKey + " cleared", "ok");
        } catch (e) {
          if (e && e.status === 404) {
            LT.naviLive.notSupported = true;
            renderNaviTab();
            setStatus("Live Navi routes require DevTools rebuild/restart", "");
          } else {
            setStatus("Error: " + (e.message || String(e)), "bad");
          }
        } finally {
          setTimeout(pollNaviLive, 140);
        }
      });
    }, LT_DEBOUNCE_MS);
  }

  function scheduleNaviLiveSet(timerKey, patch) {
    if (!LT.liveSync || !LT.live.connected || LT.naviLive.notSupported) return;
    clearTimeout(LT.naviTimers[timerKey]);
    LT.naviTimers[timerKey] = setTimeout(async () => {
      await runLiveMutation("Navi " + timerKey, async () => {
        try {
          const res = await apiJson("/api/lighting/live/navi/set", withPid(patch));
          if (res && res.ok === false) {
            setStatus("Error: " + errText(res, "navi set failed"), "bad");
          } else {
            setStatus("Live Navi: " + timerKey + " updated", "ok");
            setTimeout(pollNaviLive, 140);
          }
        } catch (e) {
          if (e && e.status === 404) {
            LT.naviLive.notSupported = true;
            renderNaviTab();
            setStatus("Live Navi routes require DevTools rebuild/restart", "");
          } else {
            setStatus("Error: " + (e.message || String(e)), "bad");
          }
        }
      });
    }, LT_DEBOUNCE_MS);
  }

  async function pollNaviLive(forceRetry) {
    if (LT.naviPolling) return;
    if (LT.naviLive.notSupported && !forceRetry) return;
    LT.naviPolling = true;
    try {
      const p = currentPidNum();
      const url = p ? ("/api/lighting/live/navi?pid=" + p) : "/api/lighting/live/navi";
      const res = await apiJson(url);
      LT.naviLive = {
        loaded: true,
        notSupported: false,
        connected: !!res.connected,
        reason: res.reason || "",
        have: !!res.have,
        frame: res.frame || 0,
        env_mult: res.env_mult !== undefined ? res.env_mult : null,
        raw: res.raw || null,
        drawn: res.drawn || null,
        override: res.override || null
      };
    } catch (e) {
      if (e && e.status === 404) {
        LT.naviLive.loaded = true;
        LT.naviLive.notSupported = true;
        LT.naviLive.connected = false;
        LT.naviLive.reason = "HTTP 404";
      } else {
        LT.naviLive.loaded = true;
        LT.naviLive.connected = false;
        LT.naviLive.reason = e.message || String(e);
      }
    } finally {
      LT.naviPolling = false;
      renderNaviTab();
    }
  }

  async function resetNaviLive() {
    if (!LT.live.connected || LT.naviLive.notSupported) return;
    await runLiveMutation("resetting Navi light", async () => {
      try {
        const res = await apiJson("/api/lighting/live/navi/reset", withPid({}));
        if (res && res.ok === false) setStatus("Error: " + errText(res, "navi reset failed"), "bad");
        else setStatus("Live Navi: reset to default", "ok");
      } catch (e) {
        if (e && e.status === 404) {
          LT.naviLive.notSupported = true;
          renderNaviTab();
        } else {
          setStatus("Error: " + (e.message || String(e)), "bad");
        }
      } finally {
        setTimeout(pollNaviLive, 160);
      }
    }, byId("lt-navi-reset"));
  }

  async function applyNaviConfigToGame() {
    if (!LT.live.connected || LT.naviLive.notSupported) return;
    const planned = Object.keys(getNaviDraft()).length;
    if (!planned) {
      await resetNaviLive();
      return;
    }
    await runLiveMutation("Applying " + planned + " Navi fields to game…", async () => {
      try {
        const count = await pushNaviDraftLive();
        setStatus("Live Navi: applied config (" + count + " fields)", "ok");
      } catch (e) {
        if (e && e.status === 404) {
          LT.naviLive.notSupported = true;
          renderNaviTab();
        } else {
          setStatus("Error: " + (e.message || String(e)), "bad");
        }
      } finally {
        setTimeout(pollNaviLive, 160);
      }
    }, byId("lt-navi-apply"));
  }

  function setTabCount(id, n) {
    const el = byId(id);
    if (!el) return;
    el.textContent = String(n);
    el.hidden = n === 0;
  }

  function renderNaviTab() {
    const pane = byId("lt-tab-navi");
    if (!pane) return;
    const nl = LT.naviLive;
    const navi = getNaviDraft();
    setTabCount("lt-tab-navi-cnt", Object.keys(navi).length);
    const savedNavi = (LT.savedConfig && LT.savedConfig.navi) || {};

    const banner404 = byId("lt-navi-404-banner");
    if (banner404) banner404.hidden = !nl.notSupported;

    const badge = byId("lt-navi-status-badge");
    if (badge) {
      if (nl.notSupported) {
        badge.className = "lt-badge warn";
        badge.textContent = "Live routes unavailable (404)";
      } else if (!nl.connected) {
        badge.className = "lt-badge";
        badge.textContent = nl.reason ? ("Offline: " + nl.reason) : "Offline";
      } else {
        const parts = [nl.have ? "have" : "waiting"];
        if (nl.frame) parts.push("frame " + nl.frame);
        if (nl.env_mult !== null && nl.env_mult !== undefined) parts.push("env_mult " + fmtNum(nl.env_mult));
        badge.className = "lt-badge " + (nl.have ? "ok" : "info");
        badge.textContent = parts.join(" · ");
      }
    }

    const resetBtn = byId("lt-navi-reset");
    const applyBtn = byId("lt-navi-apply");
    if (resetBtn) resetBtn.disabled = !LT.live.connected || nl.notSupported;
    if (applyBtn) applyBtn.disabled = !LT.live.connected || nl.notSupported;

    const absCol = Array.isArray(navi.color) && navi.color.length === 3 ? navi.color.map(Number) : null;
    let activePreset = null;
    if (!absCol) {
      activePreset = LT_NAVI_COLOR_PRESETS[0];
    } else {
      activePreset = LT_NAVI_COLOR_PRESETS.find(p =>
        Array.isArray(p.color) && [0, 1, 2].every(i => Math.abs(p.color[i] - absCol[i]) <= 0.005)
      ) || null;
    }
    for (const btn of pane.querySelectorAll("[data-lt-navi-color]")) {
      btn.classList.toggle("on", !!(activePreset && btn.dataset.ltNaviColor === activePreset.key));
    }
    const colModeEl = byId("lt-navi-color-mode");
    if (colModeEl) {
      colModeEl.textContent = !absCol
        ? "Dynamic (Navi)"
        : (activePreset ? (activePreset.label + " " + fmtRgb(absCol)) : ("Custom " + fmtRgb(absCol)));
    }

    const intFac = "intensity_factor" in navi ? Number(navi.intensity_factor) : 1.0;
    const radFac = "radius_factor" in navi ? Number(navi.radius_factor) : 1.0;
    const colFac = Array.isArray(navi.color_factor) && navi.color_factor.length === 3
      ? navi.color_factor.map(Number)
      : [1, 1, 1];

    const savedIntFac = "intensity_factor" in savedNavi ? Number(savedNavi.intensity_factor) : 1.0;
    const savedRadFac = "radius_factor" in savedNavi ? Number(savedNavi.radius_factor) : 1.0;
    const savedColFac = Array.isArray(savedNavi.color_factor) && savedNavi.color_factor.length === 3
      ? savedNavi.color_factor.map(Number)
      : [1, 1, 1];

    const intCfg = byId("lt-navi-int-cfg");
    const intLive = byId("lt-navi-int-live");
    const intDirty = Math.abs(intFac - savedIntFac) > 0.0005;
    if (intCfg) {
      intCfg.className = "lt-rd-cfg" + (intDirty ? " dirty" : Math.abs(intFac - 1) > 0.0005 ? " mod" : "");
      intCfg.textContent = "Config: " + intFac.toFixed(2) + "x";
    }
    if (intLive) {
      if (nl.connected && nl.raw && nl.drawn) {
        intLive.className = "lt-rd-live ok";
        intLive.textContent = "Live: " + fmtNum(nl.raw.intensity) + " → " + fmtNum(nl.drawn.intensity);
      } else {
        intLive.className = "lt-rd-live";
        intLive.textContent = nl.notSupported ? "Live: 404" : "Live: offline";
      }
    }

    const radCfg = byId("lt-navi-rad-cfg");
    const radLive = byId("lt-navi-rad-live");
    const radDirty = Math.abs(radFac - savedRadFac) > 0.0005;
    if (radCfg) {
      radCfg.className = "lt-rd-cfg" + (radDirty ? " dirty" : Math.abs(radFac - 1) > 0.0005 ? " mod" : "");
      radCfg.textContent = "Config: " + radFac.toFixed(2) + "x";
    }
    if (radLive) {
      if (nl.connected && nl.raw && nl.drawn) {
        radLive.className = "lt-rd-live ok";
        radLive.textContent = "Live: " + fmtNum(nl.raw.radius) + " → " + fmtNum(nl.drawn.radius);
      } else {
        radLive.className = "lt-rd-live";
        radLive.textContent = nl.notSupported ? "Live: 404" : "Live: offline";
      }
    }

    const colCfg = byId("lt-navi-col-cfg");
    const colLive = byId("lt-navi-col-live");
    const colDirty = [0, 1, 2].some(i => Math.abs(colFac[i] - savedColFac[i]) > 0.0005);
    const colMod = [0, 1, 2].some(i => Math.abs(colFac[i] - 1) > 0.0005);
    if (colCfg) {
      colCfg.className = "lt-rd-cfg" + (colDirty ? " dirty" : colMod ? " mod" : "");
      colCfg.textContent = "Config: " + fmtRgb(colFac);
    }
    if (colLive) {
      colLive.replaceChildren();
      if (nl.connected && nl.raw && Array.isArray(nl.raw.color) && nl.drawn && Array.isArray(nl.drawn.color)) {
        colLive.className = "lt-rd-live ok";
        colLive.append(
          document.createTextNode("Live: "),
          mk("span", { className: "lt-swatch sm", style: { background: rgbToHex(nl.raw.color) } }),
          document.createTextNode(" " + fmtRgb(nl.raw.color) + " → "),
          mk("span", { className: "lt-swatch sm", style: { background: rgbToHex(nl.drawn.color) } }),
          document.createTextNode(" " + fmtRgb(nl.drawn.color))
        );
      } else {
        colLive.className = "lt-rd-live";
        colLive.textContent = nl.notSupported ? "Live: 404" : "Live: offline";
      }
    }

    if (LT.activeEdit === 0) {
      const intRng = byId("lt-navi-int-rng");
      const intNum = byId("lt-navi-int-num");
      if (intRng) intRng.value = String(clamp(intFac, 0, 8));
      if (intNum) intNum.value = intFac.toFixed(2);

      const radRng = byId("lt-navi-rad-rng");
      const radNum = byId("lt-navi-rad-num");
      if (radRng) radRng.value = String(clamp(radFac, 0, 8));
      if (radNum) radNum.value = radFac.toFixed(2);

      const colPick = byId("lt-navi-col-picker");
      const colR = byId("lt-navi-col-r");
      const colG = byId("lt-navi-col-g");
      const colB = byId("lt-navi-col-b");
      if (colPick) colPick.value = rgbToHex(colFac);
      if (colR) colR.value = colFac[0].toFixed(2);
      if (colG) colG.value = colFac[1].toFixed(2);
      if (colB) colB.value = colFac[2].toFixed(2);

      const absInt = byId("lt-navi-abs-int");
      const absRad = byId("lt-navi-abs-rad");
      if (absInt) absInt.value = ("intensity" in navi && navi.intensity !== null && navi.intensity !== undefined) ? String(navi.intensity) : "";
      if (absRad) absRad.value = ("radius" in navi && navi.radius !== null && navi.radius !== undefined) ? String(navi.radius) : "";
    }
  }

  async function pollActorLive(keyOpt, forceRetry) {
    if (keyOpt !== undefined && keyOpt !== null) {
      const cleaned = String(keyOpt).trim();
      if (cleaned) LT.actorLive.key = cleaned;
    }
    if (LT.actorPolling || LT.actorSel.browse) return;
    if (LT.actorLive.notSupported && !forceRetry) {
      renderActorTab();
      return;
    }
    LT.actorPolling = true;
    const key = LT.actorLive.key || "target";
    const keyChanged = () => LT.actorSel.browse || (LT.actorLive.key || "target") !== key;
    let stale = false;
    try {
      const params = new URLSearchParams();
      params.set("key", key);
      const p = currentPidNum();
      if (p) params.set("pid", String(p));
      const res = await apiJson("/api/lighting/live/actor?" + params.toString());
      stale = keyChanged();
      if (!stale) LT.actorLive = {
        key: res.key || key,
        loaded: true,
        notSupported: false,
        connected: !!res.connected,
        reason: res.reason || "",
        lights: Array.isArray(res.lights) ? res.lights : []
      };
    } catch (e) {
      stale = keyChanged();
      if (e && e.status === 404) {
        LT.actorLive.loaded = true;
        LT.actorLive.notSupported = true;
        LT.actorLive.connected = false;
        LT.actorLive.reason = "HTTP 404";
        LT.actorLive.lights = [];
      } else if (!stale) {
        LT.actorLive.loaded = true;
        LT.actorLive.connected = false;
        LT.actorLive.reason = e.message || String(e);
        LT.actorLive.lights = [];
      }
    } finally {
      LT.actorPolling = false;
      if (!stale) renderActorTab();
    }
    if (stale) await pollActorLive(null, forceRetry);
  }

  const actorFileOf = a => String((a && (a.file || a.name || a.type)) || "").trim();

  function syncActorPicker() {
    if (!LT.actorPicker) return;
    const nb = LT.actorNearby;
    const states = presetActorNames().map(k => [k, !!actorRigs(LT.savedConfig, k), countActorDiffs(k) > 0]);
    const seen = JSON.stringify([LT.actorMetas.length, states, nb.rows]);
    if (seen === LT.actorPickerSeen) return;
    LT.actorPickerSeen = seen;
    const known = new Set(LT.actorMetas.map(m => m.enemy || m.kind));
    const extra = new Set(states.map(s => s[0]).concat(nb.rows.map(actorFileOf)).filter(k => k && !known.has(k)));
    const rows = window.EnemyPicker.joinRows(LT.actorMetas.concat(Array.from(extra, enemy => ({ enemy }))), LT.actorMetas);
    nb.found = window.EnemyPicker.extractNearby(nb.rows, new Map(rows.map(r => [r.enemy, r])), { includeNonCombat: true })
      .filter(n => n.key)
      .sort((a, b) => (a.dist ?? Infinity) - (b.dist ?? Infinity));
    LT.actorPicker.setRows(rows);
    LT.actorPicker.setNearby(nb.found);
  }

  function actorBadges(row) {
    return [
      actorRigs(LT.savedConfig, row.enemy) ? mk("span", { className: "sl-badge saved", text: "Preset" }) : null,
      countActorDiffs(row.enemy) ? mk("span", { className: "sl-badge dirty", text: "Unsaved" }) : null
    ];
  }

  async function loadActorMetas() {
    LT.actorMetas = await window.EnemyPicker.loadMeta();
    syncActorPicker();
  }

  async function readNearby(nb, silent) {
    try {
      const res = await gameOp({ op: "nearby" });
      if (nb !== LT.actorNearby) return;
      nb.rows = Array.isArray(res.actors) ? res.actors : [];
      nb.loaded = true;
      nb.error = "";
      if (!silent) setStatus("Found " + nb.rows.length + " nearby actors", "ok");
    } catch (e) {
      nb.error = e.message || String(e);
      if (!silent) setStatus("Error: nearby scan failed (" + nb.error + ")", "bad");
    }
  }

  function scanNearbyActors(silent) {
    const nb = LT.actorNearby;
    if (!LT.live.connected) return Promise.resolve();
    if (!nb.loading) {
      nb.loading = readNearby(nb, silent).finally(() => {
        nb.loading = null;
        renderActorTab();
      });
      renderActorTab();
    }
    return nb.loading;
  }

  function dropActorEdits(key) {
    for (const id of Object.keys(LT.actorTimers)) {
      if (key && !id.startsWith(key + "::")) continue;
      clearTimeout(LT.actorTimers[id]);
      delete LT.actorTimers[id];
    }
  }

  function setActorSel(sel, key) {
    LT.actorSel = sel;
    LT.actorLive = Object.assign({}, LT.actorLive, { key, loaded: false, reason: "", lights: [] });
    Object.assign(LT.mats, { filter: "*", held: false, stale: false });
    if (LT.actorPicker) LT.actorPicker.setSelected(sel.kind || sel.guess, key);
    renderActorTab();
    renderActorMaterials();
  }

  function startActor(key, guess) {
    const via = key === "target" || key === "player" ? key : "key";
    const isPlayer = key === "player";
    setActorSel({ via, kind: isPlayer ? "player" : "", named: isPlayer, guess: guess || "", doc: null, why: "" }, key);
  }

  function browseActor(kind) {
    setActorSel({ via: "kind", kind, named: true, browse: true, doc: null, why: "" }, "");
  }

  function forgetLiveActor() {
    dropActorEdits();
    LT.mats.pending.clear();
    LT.actorNearby = { loading: null, loaded: false, found: [], rows: [], error: "" };
    if (LT.actorSel.browse) renderActorTab();
    else startActor("target");
  }

  function selectActor(key, guess) {
    startActor(String(key || "").trim() || "target", guess);
    return identifyActor(true);
  }

  async function identifyActor(forceRetry) {
    const sel = LT.actorSel;
    if (sel.browse) return;
    if (!sel.named && !sel.busy && LT.live.connected) {
      sel.busy = true;
      try {
        const doc = await gameOp({ op: "get", key: LT.actorLive.key });
        if (LT.actorSel === sel) takeActorDoc(sel, doc);
      } catch (e) {
        sel.why = e.message || String(e);
        if (LT.actorSel === sel && sel.guess) {
          browseActor(sel.guess);
          LT.actorNearby.loaded = false;
          setStatus("Error: could not read that live actor (" + sel.why + ")", "bad");
        }
      } finally {
        sel.busy = false;
      }
    }
    if (LT.actorSel === sel) await pollActorLive(null, forceRetry);
  }

  function takeActorDoc(sel, doc) {
    sel.kind = doc.file || sel.guess;
    sel.named = !!sel.kind;
    sel.doc = Array.isArray(doc.materials) ? doc : null;
    if (doc.key) LT.actorLive.key = String(doc.key);
    if (LT.actorPicker) LT.actorPicker.setSelected(sel.kind, LT.actorLive.key);
    renderActorTab();
    renderActorMaterials();
  }

  const nearbyOf = kind => LT.actorNearby.found.find(n => n.entry.enemy === kind);

  async function pickActorKind(row, near) {
    const kind = row.enemy;
    if (kind === "player") return selectActor("player");
    const hit = near || nearbyOf(kind);
    if (hit && hit.key) return selectActor(hit.key, kind);
    browseActor(kind);
    const sel = LT.actorSel;
    await scanNearbyActors(true);
    const now = nearbyOf(kind);
    if (now && LT.actorSel === sel) await selectActor(now.key, kind);
  }

  async function spawnActorKind() {
    const sel = LT.actorSel;
    if (!sel.browse || !LT.live.connected) return;
    await runLiveMutation("spawning " + sel.kind, async () => {
      try {
        const res = await gameOp({ op: "spawn", kind: sel.kind });
        if (res.appeared === false) throw new Error(sel.kind + " did not appear in this scene");
        setStatus("Live: spawned " + sel.kind, "ok");
        await LT.actorNearby.loading;
        await scanNearbyActors(true);
        const key = res.key || (nearbyOf(sel.kind) || {}).key;
        if (key && LT.actorSel === sel) await selectActor(key, sel.kind);
      } catch (e) {
        setStatus("Error: " + (e.message || String(e)), "bad");
      }
    }, byId("lt-actor-spawn"));
  }

  function setActorDraft(kind, rig, field, value) {
    const cfg = LT.draftConfig;
    if (!cfg || !kind) return false;
    if (!cfg.actor) cfg.actor = {};
    if (!Object.hasOwn(cfg.actor, kind)) cfg.actor[kind] = {};
    const rigs = cfg.actor[kind];
    if (!rigs[rig]) rigs[rig] = {};
    const plain = [].concat(value).every(n => Math.abs(n - 1) <= 0.0005);
    const underAll = rig !== "*" && rigs["*"] && field in rigs["*"];
    if (plain && !underAll) delete rigs[rig][field];
    else rigs[rig][field] = value;
    if (!Object.keys(rigs[rig]).length) delete rigs[rig];
    if (!Object.keys(rigs).length) delete cfg.actor[kind];
    if (!Object.keys(cfg.actor).length) delete cfg.actor;
    return true;
  }

  function editActorLight(kind, key, rig, field, patch) {
    const drafted = setActorDraft(kind, rig, field, patch[field]);
    updateSaveBar();
    syncActorPicker();
    renderActorPreset();
    if (key && LT.liveSync && LT.live.connected && !LT.actorLive.notSupported) scheduleActorLiveSet(key, rig, field, patch);
    else if (drafted) setStatus("Preset draft (" + kind + "): " + field + " updated", "");
    else setStatus("Nothing changed: Live Preview is off and this actor has no name to save under", "bad");
  }

  function revertActorPreset() {
    const kind = LT.actorSel.kind;
    if (!kind || !LT.savedConfig || !LT.draftConfig) return;
    putActorRigs(LT.draftConfig, kind, actorRigs(LT.savedConfig, kind));
    afterPresetEdit("Preset draft for " + kind + " is back to the saved file. The live game is unchanged.");
  }

  function removeActorPreset() {
    const kind = LT.actorSel.kind;
    if (!kind || !LT.draftConfig) return;
    putActorRigs(LT.draftConfig, kind, null);
    afterPresetEdit("Preset for " + kind + " removed from the draft. Save Preset writes the removal.");
  }

  function putActorRigs(cfg, kind, rigs) {
    const all = Object.assign({}, cfg.actor);
    if (rigs) all[kind] = cloneJson(rigs);
    else delete all[kind];
    if (Object.keys(all).length) cfg.actor = all;
    else delete cfg.actor;
  }

  function afterPresetEdit(text) {
    updateSaveBar();
    renderActorTab();
    setStatus(text, "");
  }

  async function saveActorPreset() {
    const kind = LT.actorSel.kind;
    if (!kind || !LT.editable || !LT.savedConfig || LT.saving) return;
    const next = cloneJson(LT.savedConfig);
    putActorRigs(next, kind, actorRigs(LT.draftConfig, kind));
    LT.saving = true;
    renderActorPreset();
    try {
      const res = await apiJson("/api/lighting/config", next);
      if (res.ok === false) throw new Error(errText(res, "save refused"));
      LT.savedConfig = extractConfig(res);
      LT.configPath = res.path || LT.configPath;
      LT.editable = !!res.editable;
      setStatus("Saved the " + kind + " preset to darkness_config.json", "ok");
    } catch (e) {
      setStatus("Error: preset save failed (" + (e.message || e) + ")", "bad");
    } finally {
      LT.saving = false;
      updateSaveBar();
      renderActorTab();
    }
  }

  async function postActor(path, body) {
    const res = await apiJson("/api/lighting/live/actor/" + path, withPid(body));
    if (res && res.ok === false) throw new Error(errText(res, "actor " + path + " failed"));
  }

  async function applyActorPreset() {
    const { kind, browse } = LT.actorSel;
    const key = LT.actorLive.key;
    const rigs = actorRigs(LT.savedConfig, kind);
    if (!rigs || browse || !key || !LT.live.connected || LT.actorLive.notSupported) return;
    dropActorEdits(key);
    const names = Object.keys(rigs)
      .filter(r => Object.keys(rigs[r]).length)
      .sort((a, b) => Number(b === "*") - Number(a === "*"));
    await runLiveMutation("saved preset for " + kind, async () => {
      let at = "";
      try {
        await postActor("reset", { key });
        for (const rig of names) {
          at = rig;
          await postActor("set", Object.assign({ key, rig }, rigs[rig]));
        }
        setStatus("Live Actor (" + key + "): applied the saved " + kind + " preset", "ok");
      } catch (e) {
        if (e && e.status === 404) LT.actorLive.notSupported = true;
        setStatus("Error: " + (at ? "the actor was reset, then rig " + at + " failed: " : "") + (e.message || String(e)), "bad");
      } finally {
        setTimeout(() => pollActorLive(), 160);
      }
    }, byId("lt-actor-preset-apply"));
  }

  function describeLight(patch) {
    if (!patch || !Object.keys(patch).length) return "vanilla";
    return Object.entries(patch).map(([field, v]) => {
      const shown = Array.isArray(v) ? "[" + v.map(n => Number(n).toFixed(2)).join(", ") + "]" : Number(v).toFixed(2);
      return field.endsWith("_factor") ? field.replace("_factor", "") + " ×" + shown : field + " = " + shown;
    }).join(" · ");
  }

  function renderActorPreset() {
    const rowsEl = byId("lt-actor-preset-rows");
    if (!rowsEl) return;
    const { kind, browse, why } = LT.actorSel;
    const saved = actorRigs(LT.savedConfig, kind);
    const draft = actorRigs(LT.draftConfig, kind);
    const dirty = countActorDiffs(kind) > 0;
    const live = !!kind && !browse && LT.live.connected && !LT.actorLive.notSupported;
    const badge = byId("lt-actor-preset-badge");
    badge.textContent = dirty ? "Unsaved preset changes" : saved ? "Saved" : "No preset";
    badge.className = "sl-badge" + (dirty ? " dirty" : saved ? " saved" : "");
    byId("lt-actor-preset-name").textContent = kind || (why ? "This actor could not be named (" + why + "), so sliders only change the live game." : "No actor picked yet.");
    const names = Array.from(new Set(Object.keys(saved || {}).concat(Object.keys(draft || {}))));
    rowsEl.replaceChildren(...names.map(rig => mk("div", { className: "sl-compare", dataset: { ltPresetRig: rig } },
      mk("span", { className: "lt-skey", text: rig === "*" ? "* (all rigs)" : rig }),
      mk("span", { className: "sl-side" }, mk("span", { className: "sl-badge saved", text: "Saved" }), mk("span", { className: "sl-value", text: describeLight(saved && saved[rig]) })),
      dirty ? mk("span", { className: "sl-side" }, mk("span", { className: "sl-badge dirty", text: "Draft" }), mk("span", { className: "sl-value", text: describeLight(draft && draft[rig]) })) : null
    )));
    byId("lt-actor-preset-save").disabled = !dirty || !LT.editable || LT.saving;
    byId("lt-actor-preset-revert").disabled = !dirty;
    byId("lt-actor-preset-remove").disabled = !draft;
    byId("lt-actor-preset-apply").disabled = !live || !saved;
    byId("lt-actor-offer").hidden = !browse;
    byId("lt-actor-offer-text").textContent = browse
      ? kind + " is not in the live scene. " + (saved ? "Its saved preset is shown here." : "It has no saved preset.")
      : "";
    byId("lt-actor-spawn").textContent = browse ? "Spawn " + kind : "Spawn";
    byId("lt-actor-spawn").disabled = !browse || !LT.live.connected;
  }

  function glowParams(doc) {
    const glow = window.MaterialParams.isEmissiveOrRim;
    return ((doc && doc.materials) || []).flatMap(m => (m.params || [])
      .filter(p => p && p.changed && glow(p.name) && p.value !== null && p.value !== undefined)
      .map(p => ({ material: m.name, param: p.name, value: p.value })));
  }

  function renderActorMaterials() {
    const card = byId("lt-actor-mat-card");
    if (!card) return;
    const { doc, browse } = LT.actorSel;
    const isPlayer = LT.actorSel.via === "player";
    card.hidden = isPlayer;
    byId("lt-actor-mat-note").hidden = !isPlayer;
    if (LT.mats.held) {
      LT.mats.stale = true;
      return;
    }
    LT.mats.stale = false;
    const pick = byId("lt-actor-mat-filter");
    const names = ((doc && doc.materials) || [])
      .filter(m => (m.params || []).some(p => p && window.MaterialParams.isEmissiveOrRim(p.name)))
      .map(m => m.name);
    if (!names.includes(LT.mats.filter)) LT.mats.filter = "*";
    pick.replaceChildren(mk("option", { value: "*", text: "All materials" }), ...names.map(n => mk("option", { value: n, text: n })));
    pick.value = LT.mats.filter;
    pick.disabled = !names.length;
    byId("lt-actor-mat-save").disabled = !glowParams(doc).length;

    const box = byId("lt-actor-mat-tiles");
    const active = document.activeElement;
    const tile = active && box.contains(active) ? active.closest(".rc-tile") : null;
    const at = tile ? Array.from(tile.querySelectorAll("input")).indexOf(active) : -1;
    window.MaterialParams.renderTiles(box, {
      doc,
      matFilter: LT.mats.filter,
      showAll: true,
      extraMatch: window.MaterialParams.isEmissiveOrRim,
      emptyText: doc
        ? "This actor has no emissive or rim parameters."
        : browse ? "Spawn this enemy to read its materials." : "Pick a live actor to read its materials.",
      onChange: LT.liveSync ? queueGlow : null,
      onUndo: LT.liveSync ? undoGlow : null
    });
    const again = at < 0 ? null : Array.from(box.children).find(t => t.dataset.param === tile.dataset.param);
    if (again && again.querySelectorAll("input")[at]) again.querySelectorAll("input")[at].focus();
    byId("lt-actor-mat-off").hidden = LT.liveSync || !doc;
  }

  function holdGlow(on) {
    LT.mats.held = on;
    if (!on && LT.mats.stale) renderActorMaterials();
  }

  function queueGlow(call) {
    const body = Object.assign({ op: "set", key: LT.actorLive.key }, call);
    LT.mats.pending.set(JSON.stringify([body.key, body.material, body.param]), body);
    return flushGlow();
  }

  function undoGlow(calls) {
    const key = LT.actorLive.key;
    for (const [id, body] of LT.mats.pending) {
      if (body.key === key && body.param === calls[0].param) LT.mats.pending.delete(id);
    }
    return Promise.all(calls.map(queueGlow));
  }

  async function sendGlow() {
    while (LT.mats.pending.size) {
      const [id, body] = LT.mats.pending.entries().next().value;
      LT.mats.pending.delete(id);
      await runLiveMutation("material " + body.param, async () => {
        try {
          await gameOp(body);
          setStatus("Live Material (" + body.key + "): " + body.param + " updated", "ok");
        } catch (e) {
          setStatus("Error: " + body.param + ": " + (e.message || String(e)), "bad");
        }
      });
    }
  }

  function flushGlow() {
    clearTimeout(LT.mats.timer);
    if (!LT.mats.sending) {
      LT.mats.sending = sendGlow().finally(() => {
        LT.mats.sending = null;
        LT.mats.timer = setTimeout(rereadGlow, 180);
      });
    }
    return LT.mats.sending;
  }

  async function rereadGlow() {
    const sel = LT.actorSel;
    if (!sel.doc) return;
    try {
      const doc = await gameOp({ op: "get", key: LT.actorLive.key });
      if (LT.actorSel !== sel || LT.mats.sending) return;
      sel.doc = doc;
      renderActorMaterials();
    } catch (e) {
      setStatus("Error: could not re-read materials (" + (e.message || String(e)) + ")", "bad");
    }
  }

  async function saveGlowPreset() {
    const sel = LT.actorSel;
    const key = LT.actorLive.key;
    if (!sel.doc || !sel.kind) return;
    await runLiveMutation("saving recolor_presets.json", async () => {
      try {
        await LT.mats.sending;
        const glow = glowParams(await gameOp({ op: "get", key }));
        if (!glow.length) throw new Error("no emissive or rim value differs from vanilla");
        const now = await apiJson("/api/recolor/presets");
        if (!now.editable) throw new Error("no Data path is set, so recolor_presets.json cannot be written");
        const presets = Object.assign({}, now.presets);
        const had = Object.hasOwn(presets, sel.kind) ? presets[sel.kind] : {};
        if (had.file && had.file !== sel.kind) throw new Error("the preset named " + sel.kind + " belongs to " + had.file);
        const materials = Object.assign({}, had.materials);
        for (const g of glow) materials[g.material] = Object.assign({}, materials[g.material], { [g.param]: g.value });
        presets[sel.kind] = Object.assign({}, had, { file: sel.kind, materials });
        const res = await apiJson("/api/recolor/presets", { presets });
        if (res.ok === false) throw new Error(errText(res, "save refused"));
        setStatus("Saved " + glow.length + " material values to recolor_presets.json as " + sel.kind, "ok");
      } catch (e) {
        setStatus("Error: " + (e.message || String(e)), "bad");
      }
    }, byId("lt-actor-mat-save"));
  }

  function openRecolor() {
    if (window.DevTools && window.DevTools.switchTab) window.DevTools.switchTab("recolor", { push: true });
    else if (typeof location !== "undefined") location.hash = "#tab=recolor";
  }

  function scheduleActorLiveSet(key, rig, field, patch) {
    if (!LT.live.connected || LT.actorLive.notSupported) return;
    const tKey = key + "::" + (rig || "*") + "::" + field;
    clearTimeout(LT.actorTimers[tKey]);
    LT.actorTimers[tKey] = setTimeout(async () => {
      await runLiveMutation("actor " + key + " " + field, async () => {
        try {
          const body = withPid(Object.assign({ key, rig: rig || "*" }, patch));
          const res = await apiJson("/api/lighting/live/actor/set", body);
          if (res && res.ok === false) {
            setStatus("Error: " + errText(res, "actor light set failed"), "bad");
          } else {
            setStatus("Live Actor (" + key + "): " + field + " updated", "ok");
            setTimeout(() => pollActorLive(), 140);
          }
        } catch (e) {
          if (e && e.status === 404) {
            LT.actorLive.notSupported = true;
            renderActorTab();
          } else {
            setStatus("Error: " + (e.message || String(e)), "bad");
          }
        }
      });
    }, LT_DEBOUNCE_MS);
  }

  async function resetActorLive(key) {
    if (!LT.live.connected || LT.actorLive.notSupported) return;
    const targetKey = key || LT.actorLive.key || "target";
    dropActorEdits(targetKey === "all" ? "" : targetKey);
    const opLabel = targetKey === "all" ? "resetting all actors" : ("resetting actor " + targetKey);
    const busyBtn = targetKey === "all" ? byId("lt-actor-reset-all") : byId("lt-actor-reset");
    await runLiveMutation(opLabel, async () => {
      try {
        const res = await apiJson("/api/lighting/live/actor/reset", withPid({ key: targetKey }));
        if (res && res.ok === false) setStatus("Error: " + errText(res, "actor reset failed"), "bad");
        else setStatus("Live Actor: reset " + targetKey, "ok");
      } catch (e) {
        if (e && e.status === 404) {
          LT.actorLive.notSupported = true;
          renderActorTab();
        } else {
          setStatus("Error: " + (e.message || String(e)), "bad");
        }
      } finally {
        setTimeout(() => pollActorLive(LT.actorLive.key), 160);
      }
    }, busyBtn);
  }

  function renderActorTab() {
    const pane = byId("lt-tab-actor");
    if (!pane) return;
    const al = LT.actorLive;
    const { kind, via, browse } = LT.actorSel;
    const key = browse ? "" : al.key || "target";
    setTabCount("lt-tab-actor-cnt", al.connected && !al.notSupported ? al.lights.length : 0);

    const btnTarget = byId("lt-actor-btn-target");
    const btnPlayer = byId("lt-actor-btn-player");
    const keyInp = byId("lt-actor-key-input");
    const resetBtn = byId("lt-actor-reset");
    const resetAllBtn = byId("lt-actor-reset-all");
    const banner404 = byId("lt-actor-404-banner");
    const emptyEl = byId("lt-actor-empty");
    const grid = byId("lt-actor-lights");

    if (btnTarget) btnTarget.classList.toggle("on", via === "target");
    if (btnPlayer) btnPlayer.classList.toggle("on", via === "player");
    if (keyInp && LT.activeEdit === 0) keyInp.value = key;
    if (resetBtn) resetBtn.disabled = browse || !LT.live.connected || al.notSupported;
    if (resetAllBtn) resetAllBtn.disabled = !LT.live.connected || al.notSupported;
    if (banner404) banner404.hidden = !al.notSupported;
    const nearbyBtn = byId("lt-actor-nearby-btn");
    if (nearbyBtn) {
      nearbyBtn.disabled = !LT.live.connected || !!LT.actorNearby.loading;
      nearbyBtn.textContent = LT.actorNearby.loading ? "Scanning…" : "Refresh Nearby";
      nearbyBtn.title = LT.actorNearby.error ? "Last scan failed: " + LT.actorNearby.error : "Read the actors near Link";
    }
    syncActorPicker();
    renderActorPreset();

    if (!grid || !emptyEl) return;
    const rigs = actorRigs(LT.draftConfig, kind) || {};
    const lights = !browse && al.connected && !al.notSupported ? al.lights.slice() : [];
    const onActor = new Set(lights.map(l => l.rig || "*"));
    for (const rig of Object.keys(rigs)) {
      if (!onActor.has(rig)) lights.push({ index: "preset", rig, kind: rig === "*" ? "All rigs" : "Light", preset: true });
    }
    emptyEl.hidden = lights.length > 0 || al.notSupported;
    emptyEl.textContent = browse
      ? "No preset lights for " + kind + ". Spawn it to see and edit its lights."
      : LT.live.connected && !al.loaded
        ? "Reading actor lights…"
        : !al.connected
          ? "Connect a game to inspect actor lights" + (al.reason ? (" (" + al.reason + ")") : "") + "."
          : "No rig/point lights attached to this actor (" + key + ").";

    const seenIds = new Set();
    for (const entry of lights) {
      const idx = entry.index !== undefined ? entry.index : 0;
      const rigName = entry.rig || "*";
      const cardId = [kind, key, idx, rigName].join("::");
      const editLight = (field, patch) => editActorLight(kind, key, rigName, field, patch);
      seenIds.add(cardId);
      const ov = entry.preset || (!LT.liveSync && kind) ? rigs[rigName] || {} : entry.override || {};
      const intFac = ov.intensity_factor !== undefined ? Number(ov.intensity_factor) : 1.0;
      const radFac = ov.radius_factor !== undefined ? Number(ov.radius_factor) : 1.0;
      const colFac = Array.isArray(ov.color_factor) && ov.color_factor.length === 3
        ? ov.color_factor.map(Number)
        : [1, 1, 1];

      let card = null;
      for (const ch of grid.children) {
        if (ch.dataset && ch.dataset.ltActorCard === cardId) { card = ch; break; }
      }
      if (!card) {
        const intRng = mk("input", { type: "range", min: "0", max: "8", step: "0.05", value: String(clamp(intFac, 0, 8)) });
        const intNum = mk("input", { type: "number", className: "lt-num", min: "0", max: "64", step: "0.05", value: intFac.toFixed(2) });
        const intZero = mk("button", { type: "button", className: "lt-mini zero", title: "Zero (0x)", text: "0" });
        const intRst = mk("button", { type: "button", className: "lt-mini rst", title: "Reset (1x)", text: "↺" });

        const radRng = mk("input", { type: "range", min: "0", max: "8", step: "0.05", value: String(clamp(radFac, 0, 8)) });
        const radNum = mk("input", { type: "number", className: "lt-num", min: "0", max: "64", step: "0.05", value: radFac.toFixed(2) });
        const radZero = mk("button", { type: "button", className: "lt-mini zero", title: "Zero (0x)", text: "0" });
        const radRst = mk("button", { type: "button", className: "lt-mini rst", title: "Reset (1x)", text: "↺" });

        const colPick = mk("input", { type: "color", className: "lt-picker", value: rgbToHex(colFac), title: "Color tint" });
        const colR = mk("input", { type: "number", className: "lt-num", min: "0", max: "16", step: "0.05", value: colFac[0].toFixed(2) });
        const colG = mk("input", { type: "number", className: "lt-num", min: "0", max: "16", step: "0.05", value: colFac[1].toFixed(2) });
        const colB = mk("input", { type: "number", className: "lt-num", min: "0", max: "16", step: "0.05", value: colFac[2].toFixed(2) });
        const colRst = mk("button", { type: "button", className: "lt-mini rst", title: "Reset color [1,1,1]", text: "↺" });

        card = mk("div", { className: "lt-srow", dataset: { ltActorCard: cardId } },
          mk("div", { className: "lt-shead" },
            mk("span", { className: "lt-sname" },
              mk("b", { text: entry.kind || "Light" }),
              mk("span", { className: "lt-skey", text: rigName }),
              entry.bone ? mk("span", { className: "lt-badge info", text: entry.bone }) : null
            ),
            mk("span", { className: "lt-badge", text: entry.preset ? "Preset only" : "#" + idx })
          ),
          mk("div", { className: "lt-readouts" },
            mk("span", { className: "lt-rd-live ok act-rd-int" }),
            mk("span", { className: "lt-rd-live ok act-rd-rad" }),
            mk("span", { className: "lt-rd-live ok act-rd-col" })
          ),
          mk("div", { className: "lt-actor-ctrl-lbl", text: "Intensity Multiplier" }),
          mk("div", { className: "lt-sctrl" }, intRng, intNum, intZero, intRst),
          mk("div", { className: "lt-actor-ctrl-lbl", text: "Radius Multiplier" }),
          mk("div", { className: "lt-sctrl" }, radRng, radNum, radZero, radRst),
          mk("div", { className: "lt-actor-ctrl-lbl", text: "Color Tint (RGB)" }),
          mk("div", { className: "lt-rgb-row" },
            colPick,
            mk("label", { className: "lt-rgb-ch" }, "R", colR),
            mk("label", { className: "lt-rgb-ch" }, "G", colG),
            mk("label", { className: "lt-rgb-ch" }, "B", colB),
            colRst
          )
        );

        for (const el of [intRng, intNum, radRng, radNum, colPick, colR, colG, colB]) guardEdit(el);

        intRng.addEventListener("input", () => {
          const v = round4(clamp(Number(intRng.value), 0, LT_MAX_LIGHT_FACTOR));
          intNum.value = v.toFixed(2);
          editLight("intensity_factor", { intensity_factor: v });
        });
        intNum.addEventListener("change", () => {
          const v = round4(clamp(parseFloat(intNum.value) || 0, 0, LT_MAX_LIGHT_FACTOR));
          intNum.value = v.toFixed(2);
          intRng.value = String(clamp(v, 0, 8));
          editLight("intensity_factor", { intensity_factor: v });
        });
        intZero.addEventListener("click", () => {
          intRng.value = "0"; intNum.value = "0.00";
          editLight("intensity_factor", { intensity_factor: 0 });
        });
        intRst.addEventListener("click", () => {
          intRng.value = "1"; intNum.value = "1.00";
          editLight("intensity_factor", { intensity_factor: 1 });
        });

        radRng.addEventListener("input", () => {
          const v = round4(clamp(Number(radRng.value), 0, LT_MAX_LIGHT_FACTOR));
          radNum.value = v.toFixed(2);
          editLight("radius_factor", { radius_factor: v });
        });
        radNum.addEventListener("change", () => {
          const v = round4(clamp(parseFloat(radNum.value) || 0, 0, LT_MAX_LIGHT_FACTOR));
          radNum.value = v.toFixed(2);
          radRng.value = String(clamp(v, 0, 8));
          editLight("radius_factor", { radius_factor: v });
        });
        radZero.addEventListener("click", () => {
          radRng.value = "0"; radNum.value = "0.00";
          editLight("radius_factor", { radius_factor: 0 });
        });
        radRst.addEventListener("click", () => {
          radRng.value = "1"; radNum.value = "1.00";
          editLight("radius_factor", { radius_factor: 1 });
        });

        const sendRgb = () => {
          const rgb = [
            round4(clamp(parseFloat(colR.value) || 0, 0, LT_MAX_COLOR)),
            round4(clamp(parseFloat(colG.value) || 0, 0, LT_MAX_COLOR)),
            round4(clamp(parseFloat(colB.value) || 0, 0, LT_MAX_COLOR))
          ];
          colR.value = rgb[0].toFixed(2);
          colG.value = rgb[1].toFixed(2);
          colB.value = rgb[2].toFixed(2);
          colPick.value = rgbToHex(rgb);
          editLight("color_factor", { color_factor: rgb });
        };
        colPick.addEventListener("input", () => {
          const rgb = hexToLinRgb(colPick.value);
          colR.value = rgb[0].toFixed(2);
          colG.value = rgb[1].toFixed(2);
          colB.value = rgb[2].toFixed(2);
          editLight("color_factor", { color_factor: rgb });
        });
        colR.addEventListener("change", sendRgb);
        colG.addEventListener("change", sendRgb);
        colB.addEventListener("change", sendRgb);
        colRst.addEventListener("click", () => {
          colR.value = "1.00"; colG.value = "1.00"; colB.value = "1.00"; colPick.value = "#ffffff";
          editLight("color_factor", { color_factor: [1, 1, 1] });
        });

        card._refs = { intRng, intNum, radRng, radNum, colPick, colR, colG, colB };
        grid.appendChild(card);
      }

      const raw = entry.raw || {};
      const drawn = entry.drawn || {};
      const rdInt = card.querySelector(".act-rd-int");
      const rdRad = card.querySelector(".act-rd-rad");
      const rdCol = card.querySelector(".act-rd-col");
      card.querySelector(".lt-readouts").hidden = !!entry.preset;
      if (rdInt) rdInt.textContent = "Int: " + fmtNum(raw.intensity) + " → " + fmtNum(drawn.intensity);
      if (rdRad) rdRad.textContent = "Rad: " + fmtNum(raw.radius) + " → " + fmtNum(drawn.radius);
      if (rdCol) {
        rdCol.replaceChildren();
        if (Array.isArray(raw.color) && Array.isArray(drawn.color)) {
          rdCol.append(
            document.createTextNode("Col: "),
            mk("span", { className: "lt-swatch sm", style: { background: rgbToHex(raw.color) } }),
            document.createTextNode(" " + fmtRgb(raw.color) + " → "),
            mk("span", { className: "lt-swatch sm", style: { background: rgbToHex(drawn.color) } }),
            document.createTextNode(" " + fmtRgb(drawn.color))
          );
        } else {
          rdCol.textContent = "Col: -";
        }
      }

      if (LT.activeEdit === 0 && card._refs) {
        card._refs.intRng.value = String(clamp(intFac, 0, 8));
        card._refs.intNum.value = intFac.toFixed(2);
        card._refs.radRng.value = String(clamp(radFac, 0, 8));
        card._refs.radNum.value = radFac.toFixed(2);
        card._refs.colPick.value = rgbToHex(colFac);
        card._refs.colR.value = colFac[0].toFixed(2);
        card._refs.colG.value = colFac[1].toFixed(2);
        card._refs.colB.value = colFac[2].toFixed(2);
      }
    }

    for (const ch of Array.from(grid.children)) {
      if (!ch.dataset || !seenIds.has(ch.dataset.ltActorCard)) ch.remove();
    }
  }

  function setActiveTab(tabKey, keepHash) {
    LT.activeTab = LT_TABS.includes(tabKey) ? tabKey : "env";
    const root = byId("panel-lighting");
    if (!root) return;
    for (const btn of root.querySelectorAll("[data-lt-tab]")) {
      const on = btn.dataset.ltTab === LT.activeTab;
      btn.classList.toggle("on", on);
      btn.setAttribute("aria-selected", on ? "true" : "false");
    }
    for (const k of LT_TABS) {
      const pane = byId("lt-tab-" + k);
      if (pane) pane.hidden = k !== LT.activeTab;
    }
    if (!keepHash) syncHash();
    if (LT.activeTab === "navi") {
      renderNaviTab();
      if (!LT.naviLive.notSupported) pollNaviLive();
    } else if (LT.activeTab === "actor") {
      renderActorTab();
      loadActorMetas();
      identifyActor();
      if (LT.live.connected) scanNearbyActors(true);
    }
  }

  async function loadConfig() {
    try {
      const res = await apiJson("/api/lighting/config");
      LT.savedConfig = extractConfig(res);
      LT.draftConfig = cloneJson(LT.savedConfig);
      LT.configPath = res.path || "";
      LT.editable = !!res.editable;
      LT.configLoaded = true;
      renderAreaSelectors();
      renderTierBar();
      renderAllRows();
      renderNaviTab();
      renderActorTab();
      updateSaveBar();
      setStatus("Loaded darkness_config.json", "ok");
    } catch (e) {
      setStatus("Error: load failed (" + (e.message || e) + ")", "bad");
    }
  }

  async function pollLive() {
    if (LT.polling) return;
    LT.polling = true;
    try {
      const p = currentPidNum();
      const url = p ? ("/api/lighting/live?pid=" + p) : "/api/lighting/live";
      const res = await apiJson(url);
      if (LT.live.pid && res.pid && LT.live.pid !== res.pid) forgetLiveActor();
      const prevModded = LT.live.connected && (LT.live.palettes || []).some(isDarkModPalette);
      LT.live = {
        connected: !!res.connected,
        reason: res.reason || "",
        games: Array.isArray(res.games) ? res.games : [],
        targetPid: res.targetPid ?? null,
        pid: res.pid ?? null,
        map: res.map || "",
        have: !!res.have,
        frame: res.frame || 0,
        palettes: Array.isArray(res.palettes) ? res.palettes : [],
        values: Array.isArray(res.values) ? res.values : []
      };
      const nowModded = LT.live.connected && (LT.live.palettes || []).some(isDarkModPalette);
      const hasLiveOverrides = (LT.live.values || []).some(v => typeof v.factor === "number" && Math.abs(v.factor - 1.0) > 0.01);
      if (prevModded && !nowModded && LT.live.connected && hasLiveOverrides) {
        if (LT.liveSync) {
          apiJson("/api/lighting/live/reset", withPid({})).then(() => {
            setStatus("Curse cleared (vanilla palette) — auto-reset live overrides to 1.0x vanilla", "ok");
          }).catch(() => {
            setStatus("Curse cleared (vanilla palette) — click Reset Live to clear >1x overrides", "bad");
          });
        } else {
          setStatus("Curse cleared (vanilla palette) — live overrides still active; click Reset Live for vanilla brightness", "bad");
        }
      }
      renderLiveHeader();
      if (LT.draftConfig && LT.activeEdit === 0) renderAllRows();
      if (LT.activeTab === "navi" && !LT.naviLive.notSupported) pollNaviLive();
      if (LT.activeTab === "actor") {
        identifyActor();
        if (LT.live.connected && !LT.actorNearby.loaded) scanNearbyActors(true);
      }
    } catch (e) {
      LT.live.connected = false;
      LT.live.reason = e.message || String(e);
      renderLiveHeader();
    } finally {
      LT.polling = false;
    }
  }

  function updateHandsField() {
    if (!LT.draftConfig) return;
    const maxEl = byId("lt-hands-max");
    const intEl = byId("lt-hands-interval");
    if (!maxEl || !intEl) return;
    const defH = defaultHandsOf(LT.draftConfig);
    const maxRaw = String(maxEl.value || "").trim();
    const intRaw = String(intEl.value || "").trim();
    if (LT.selectedArea === "default") {
      const m = Math.max(0, Math.round(parseFloat(maxRaw) || 0));
      const iv = Math.max(1, Math.round(parseFloat(intRaw) || 1));
      LT.draftConfig.default.hands = { max_active: m, interval_frames: iv };
      maxEl.value = String(m);
      intEl.value = String(iv);
    } else {
      const entry = getEntry(LT.draftConfig, LT.selectedArea);
      if (!entry) return;
      if (!maxRaw && !intRaw) {
        delete entry.hands;
      } else {
        const m = maxRaw ? Math.max(0, Math.round(parseFloat(maxRaw) || 0)) : (entry.hands ? entry.hands.max_active : defH.max_active);
        const iv = intRaw ? Math.max(1, Math.round(parseFloat(intRaw) || 1)) : (entry.hands ? entry.hands.interval_frames : defH.interval_frames);
        entry.hands = { max_active: m, interval_frames: iv };
        maxEl.value = String(m);
        intEl.value = String(iv);
      }
      const clr = byId("lt-hands-clear");
      if (clr) clr.disabled = !entry.hands;
    }
    renderAreaSelectors();
    updateSaveBar();
  }

  function makeSection(title, count, subtitle, gridId) {
    return mk("div", { className: "lt-section" },
      mk("div", { className: "lt-sec-head" },
        mk("span", { className: "lt-sec-title", text: title }),
        mk("span", { className: "lt-sec-cnt", text: String(count) }),
        mk("span", { className: "lt-sec-sub", text: subtitle })
      ),
      mk("div", { id: gridId, className: "lt-grid" })
    );
  }

  function buildDom() {
    if (LT.built) return;
    const root = byId("panel-lighting");
    if (!root) return;
    LT.built = true;

    const dhSel = mk("select", { id: "lt-dead-hands-select", title: "Dead Hand count or Linked Safe" },
      ...LT_DEAD_HAND_OPTIONS.map(o => mk("option", { value: o.value, text: o.label }))
    );

    const tierBtns = LT_TIERS.map(t => mk("button", {
      type: "button",
      className: t.key === LT.previewTier ? "on" : "",
      dataset: { ltTier: t.key },
      text: t.label
    }));

    const topbar = mk("div", { className: "lt-topbar" },
      mk("div", { className: "lt-topbar-left" },
        mk("span", { className: "lt-title", text: "Lighting & Extra Darkness" }),
        mk("span", { id: "lt-conn-pill", className: "lt-conn-pill" },
          mk("span", { id: "lt-dot", className: "lt-dot" }),
          mk("span", { id: "lt-conn", text: "checking game..." })
        )
      ),
      mk("div", { className: "lt-topbar-right" },
        mk("select", { id: "lt-pid-select", title: "Select Longshot game PID" },
          mk("option", { value: "", text: "Auto" })
        ),
        mk("button", { id: "lt-connect-btn", type: "button", className: "lt-connect-btn", hidden: true, text: "Connect / Authorize Game" }),
        mk("button", { id: "lt-refresh-live", type: "button", text: "Refresh" }),
        mk("button", { id: "lt-sync-toggle", type: "button", className: "lt-sync-btn on", text: "Live Preview: ON" }),
        mk("span", { id: "lt-status" })
      )
    );

    const leftCard = mk("div", { className: "lt-card" },
      mk("div", { className: "lt-card-head" },
        mk("div", { className: "lt-card-title" },
          mk("h2", { text: "Area Config" }),
          mk("span", { className: "lt-card-sub", text: "darkness_config.json" })
        ),
        mk("span", { id: "lt-dirty-badge", className: "lt-badge ok", text: "Saved" })
      ),
      mk("div", { className: "lt-row" },
        mk("label", { className: "lt-lbl" }, "Area", mk("select", { id: "lt-area-select" })),
        mk("label", { className: "lt-lbl" }, "Palette Override", mk("select", { id: "lt-pal-select" })),
        mk("button", { id: "lt-add-pal-btn", type: "button", text: "+ Add" }),
        mk("button", { id: "lt-rm-pal-btn", type: "button", disabled: true, text: "Remove" })
      ),
      mk("div", { id: "lt-add-pal-row", className: "lt-row", hidden: true },
        mk("input", { id: "lt-add-pal-input", type: "text", placeholder: "Palette name (e.g. KokiriForest_Night)...", style: { width: "240px" } }),
        mk("button", { id: "lt-add-pal-ok", type: "button", className: "on", text: "Add" }),
        mk("button", { id: "lt-add-pal-cancel", type: "button", text: "Cancel" })
      ),
      mk("div", { id: "lt-area-meta", className: "lt-meta-line" }),
      mk("div", { className: "lt-row" },
        mk("button", { id: "lt-save-btn", type: "button", className: "warpbtn", disabled: true, text: "Save JSON" }),
        mk("button", { id: "lt-revert-btn", type: "button", disabled: true, text: "Revert" }),
        mk("span", { id: "lt-config-path", className: "lt-path" })
      ),
      mk("details", { className: "lt-details" },
        mk("summary", null,
          mk("span", { text: "Extra Darkness Area Settings" }),
          mk("span", { id: "lt-details-summary", className: "lt-details-sum" })
        ),
        mk("div", { className: "lt-details-body" },
          mk("div", { className: "lt-row" },
            mk("label", { className: "lt-chk" }, mk("input", { id: "lt-storm-chk", type: "checkbox" }), " Storm"),
            mk("label", { className: "lt-lbl" }, "Size Tier", dhSel),
            mk("label", { className: "lt-lbl" }, "Cursed By", mk("select", { id: "lt-cursed-by-select", disabled: true }))
          ),
          mk("div", { className: "lt-row" },
            mk("label", { className: "lt-lbl" }, "Spooky BGM", mk("select", { id: "lt-bgm-select", disabled: true })),
            mk("label", { className: "lt-lbl" }, "Hands Max", mk("input", { id: "lt-hands-max", type: "number", className: "lt-num", min: "0", max: "20", step: "1", style: { width: "64px" } })),
            mk("label", { className: "lt-lbl" }, "Interval (f)", mk("input", { id: "lt-hands-interval", type: "number", className: "lt-num", min: "1", max: "3600", step: "30", style: { width: "76px" } })),
            mk("button", { id: "lt-hands-clear", type: "button", disabled: true, text: "Use Default" })
          )
        )
      )
    );

    const rightCard = mk("div", { className: "lt-card" },
      mk("div", { className: "lt-card-head" },
        mk("div", { className: "lt-card-title" },
          mk("h2", { text: "Live Game Preview" })
        ),
        mk("button", { id: "lt-jump-live", type: "button", className: "dt-linkbtn", disabled: true, text: "Jump to Live Area" })
      ),
      mk("div", { className: "lt-subblock" },
        mk("div", { className: "lt-sublabel" }, "Active Blended Palettes"),
        mk("div", { id: "lt-pals", className: "lt-pals" })
      ),
      mk("div", { className: "lt-subblock" },
        mk("div", { className: "lt-sublabel" },
          mk("span", { text: "Tier Preview" }),
          mk("small", { id: "lt-tier-summary" })
        ),
        mk("div", { id: "lt-tier-bar", className: "lt-seg" }, ...tierBtns)
      ),
      mk("div", { className: "lt-subblock" },
        mk("div", { className: "lt-sublabel" },
          mk("span", { text: "Quick Presets" }),
          mk("small", { id: "lt-preset-mode", text: "Edits Draft + Live" })
        ),
        mk("div", { className: "lt-seg" },
          mk("button", { type: "button", dataset: { ltPreset: "reset" }, text: "Reset 1x" }),
          mk("button", { type: "button", dataset: { ltPreset: "nosun" }, text: "No Sun" }),
          mk("button", { type: "button", dataset: { ltPreset: "moody" }, text: "Moody Dark" }),
          mk("button", { type: "button", dataset: { ltPreset: "pitch" }, text: "Pitch Black" })
        )
      ),
      mk("div", { className: "lt-subblock" },
        mk("div", { className: "lt-sublabel" }, "Time of Day"),
        mk("div", { className: "lt-seg" },
          mk("button", { type: "button", dataset: { ltHour: "6" }, disabled: true, text: "Dawn 6h" }),
          mk("button", { type: "button", dataset: { ltHour: "12" }, disabled: true, text: "Noon 12h" }),
          mk("button", { type: "button", dataset: { ltHour: "18" }, disabled: true, text: "Dusk 18h" }),
          mk("button", { type: "button", dataset: { ltHour: "0" }, disabled: true, text: "Night 0h" })
        )
      ),
      mk("div", { className: "lt-row", style: { marginTop: "2px", paddingTop: "8px", borderTop: "1px solid #2b313d" } },
        mk("button", { id: "lt-apply-saved-btn", type: "button", className: "dt-linkbtn", disabled: true, title: "Push this area's active tier factors to the live game", text: "Apply Area to Game" }),
        mk("button", { id: "lt-reset-game-btn", type: "button", disabled: true, title: "Send light reset to clear live overrides and restore unmodified loaded mod/vanilla values", text: "Clear Live Overrides" })
      )
    );

    const naviPane = mk("div", { id: "lt-tab-navi", className: "lt-pane", role: "tabpanel", hidden: true },
      mk("div", { className: "lt-card" },
        mk("div", { className: "lt-card-head" },
          mk("div", { className: "lt-card-title" },
            mk("h2", { text: "Navi Point Light" }),
            mk("span", { className: "lt-card-sub", text: "live + darkness_config.json" })
          ),
          mk("span", { id: "lt-navi-status-badge", className: "lt-badge", text: "Offline" })
        ),
        mk("div", { className: "lt-row" },
          mk("button", { id: "lt-navi-refresh", type: "button", text: "Refresh Navi" }),
          mk("button", { id: "lt-navi-apply", type: "button", className: "dt-linkbtn", disabled: true, text: "Apply Config to Live" }),
          mk("button", { id: "lt-navi-reset", type: "button", disabled: true, text: "Reset Navi Live" })
        ),
        mk("div", { className: "lt-subblock" },
          mk("div", { className: "lt-sublabel" },
            mk("span", { text: "Navi Light Color Override" }),
            mk("small", { id: "lt-navi-color-mode", text: "Dynamic (Navi)" })
          ),
          mk("div", { id: "lt-navi-color-presets", className: "lt-seg" },
            ...LT_NAVI_COLOR_PRESETS.map(p => mk("button", {
              type: "button",
              className: p.key === "dynamic" ? "on" : "",
              dataset: { ltNaviColor: p.key },
              title: p.color ? ("Override Navi color to " + fmtRgb(p.color)) : "Use Navi's dynamic game color (color: null)",
              text: p.label
            }))
          )
        ),
        mk("div", { id: "lt-navi-404-banner", className: "lt-callout info", hidden: true, text: "Live Navi routes require rebuilding/restarting DevTools — you can still edit & save Navi config below." })
      ),
      mk("div", { className: "lt-grid" },
        mk("div", { className: "lt-srow" },
          mk("div", { className: "lt-shead" },
            mk("span", { className: "lt-sname" },
              mk("b", { text: "Intensity Multiplier" }),
              mk("span", { className: "lt-skey", text: "intensity_factor" })
            )
          ),
          mk("div", { className: "lt-sdesc", text: "Scales Navi's point-light brightness (0..64)." }),
          mk("div", { className: "lt-readouts" },
            mk("span", { id: "lt-navi-int-cfg", className: "lt-rd-cfg", text: "Config: 1.00x" }),
            mk("span", { id: "lt-navi-int-live", className: "lt-rd-live", text: "Live: offline" })
          ),
          mk("div", { className: "lt-sctrl" },
            mk("input", { id: "lt-navi-int-rng", type: "range", min: "0", max: "8", step: "0.05", value: "1" }),
            mk("input", { id: "lt-navi-int-num", type: "number", className: "lt-num", min: "0", max: "64", step: "0.05", value: "1.00" }),
            mk("button", { id: "lt-navi-int-zero", type: "button", className: "lt-mini zero", title: "Zero (0x)", text: "0" }),
            mk("button", { id: "lt-navi-int-rst", type: "button", className: "lt-mini rst", title: "Reset (1x)", text: "↺" })
          )
        ),
        mk("div", { className: "lt-srow" },
          mk("div", { className: "lt-shead" },
            mk("span", { className: "lt-sname" },
              mk("b", { text: "Radius Multiplier" }),
              mk("span", { className: "lt-skey", text: "radius_factor" })
            )
          ),
          mk("div", { className: "lt-sdesc", text: "Scales Navi's light reach / falloff radius (0..64)." }),
          mk("div", { className: "lt-readouts" },
            mk("span", { id: "lt-navi-rad-cfg", className: "lt-rd-cfg", text: "Config: 1.00x" }),
            mk("span", { id: "lt-navi-rad-live", className: "lt-rd-live", text: "Live: offline" })
          ),
          mk("div", { className: "lt-sctrl" },
            mk("input", { id: "lt-navi-rad-rng", type: "range", min: "0", max: "8", step: "0.05", value: "1" }),
            mk("input", { id: "lt-navi-rad-num", type: "number", className: "lt-num", min: "0", max: "64", step: "0.05", value: "1.00" }),
            mk("button", { id: "lt-navi-rad-zero", type: "button", className: "lt-mini zero", title: "Zero (0x)", text: "0" }),
            mk("button", { id: "lt-navi-rad-rst", type: "button", className: "lt-mini rst", title: "Reset (1x)", text: "↺" })
          )
        ),
        mk("div", { className: "lt-srow" },
          mk("div", { className: "lt-shead" },
            mk("span", { className: "lt-sname" },
              mk("b", { text: "Color Tint" }),
              mk("span", { className: "lt-skey", text: "color_factor" })
            )
          ),
          mk("div", { className: "lt-sdesc", text: "RGB color multiplier for Navi's glow (0..16 per channel)." }),
          mk("div", { className: "lt-readouts" },
            mk("span", { id: "lt-navi-col-cfg", className: "lt-rd-cfg", text: "Config: [1.00, 1.00, 1.00]" }),
            mk("span", { id: "lt-navi-col-live", className: "lt-rd-live", text: "Live: offline" })
          ),
          mk("div", { className: "lt-rgb-row" },
            mk("input", { id: "lt-navi-col-picker", type: "color", className: "lt-picker", value: "#ffffff", title: "Pick color tint" }),
            mk("label", { className: "lt-rgb-ch" }, "R", mk("input", { id: "lt-navi-col-r", type: "number", className: "lt-num", min: "0", max: "16", step: "0.05", value: "1.00" })),
            mk("label", { className: "lt-rgb-ch" }, "G", mk("input", { id: "lt-navi-col-g", type: "number", className: "lt-num", min: "0", max: "16", step: "0.05", value: "1.00" })),
            mk("label", { className: "lt-rgb-ch" }, "B", mk("input", { id: "lt-navi-col-b", type: "number", className: "lt-num", min: "0", max: "16", step: "0.05", value: "1.00" })),
            mk("button", { id: "lt-navi-col-rst", type: "button", className: "lt-mini rst", title: "Reset color [1,1,1]", text: "↺" })
          )
        )
      ),
      mk("details", { className: "lt-details" },
        mk("summary", null,
          mk("span", { text: "Absolute Overrides (Advanced)" }),
          mk("span", { className: "lt-details-sum", text: "Direct intensity (0..10000) & radius (0.001..1000)" })
        ),
        mk("div", { className: "lt-details-body" },
          mk("div", { className: "lt-row" },
            mk("label", { className: "lt-lbl" }, "Intensity",
              mk("input", { id: "lt-navi-abs-int", type: "number", className: "lt-num", min: "0", max: "10000", step: "1", placeholder: "unset", style: { width: "100px" } })
            ),
            mk("button", { id: "lt-navi-abs-int-clr", type: "button", className: "lt-mini", text: "Clear" }),
            mk("label", { className: "lt-lbl" }, "Radius",
              mk("input", { id: "lt-navi-abs-rad", type: "number", className: "lt-num", min: "0.001", max: "1000", step: "0.5", placeholder: "unset", style: { width: "100px" } })
            ),
            mk("button", { id: "lt-navi-abs-rad-clr", type: "button", className: "lt-mini", text: "Clear" })
          )
        )
      )
    );

    const actorPane = mk("div", { id: "lt-tab-actor", className: "lt-pane", role: "tabpanel", hidden: true },
      mk("div", { className: "lt-card" },
        mk("div", { className: "lt-card-head" },
          mk("div", { className: "lt-card-title" },
            mk("h2", { text: "Selected Actor Lights" }),
            mk("span", { className: "lt-card-sub", text: "live rig & point lights" })
          ),
        ),
        mk("div", { className: "lt-row" },
          mk("div", { className: "lt-seg" },
            mk("button", { id: "lt-actor-btn-target", type: "button", className: "on", text: "Z-Target (target)" }),
            mk("button", { id: "lt-actor-btn-player", type: "button", text: "Player (player)" })
          ),
          mk("span", { id: "lt-actor-picker" }),
          mk("button", { id: "lt-actor-nearby-btn", type: "button", disabled: true, text: "Refresh Nearby" }),
          mk("input", { id: "lt-actor-key-input", type: "text", placeholder: "Actor key (e.g. 12.3)", value: "target", style: { width: "150px" } }),
          mk("button", { id: "lt-actor-inspect", type: "button", className: "on", text: "Inspect" })
        ),
        mk("div", { id: "lt-actor-offer", className: "lt-row", hidden: true },
          mk("span", { id: "lt-actor-offer-text", className: "lt-meta-line" }),
          mk("button", { id: "lt-actor-spawn", type: "button", disabled: true, title: "Put one in the running game", text: "Spawn" })
        ),
        mk("div", { id: "lt-actor-404-banner", className: "lt-callout info", hidden: true, text: "Live Selected Actor light routes require rebuilding/restarting DevTools." })
      ),
      mk("div", { id: "lt-actor-preset-card", className: "lt-card" },
        mk("div", { className: "lt-card-head" },
          mk("div", { className: "lt-card-title" },
            mk("h2", { text: "Rig Light Preset" }),
            mk("span", { className: "lt-card-sub", text: "darkness_config.json (Extra Darkness — DevTools preset, not yet baked into built mod)" })
          ),
          mk("span", { id: "lt-actor-preset-badge", className: "sl-badge", text: "No preset" })
        ),
        mk("div", { id: "lt-actor-preset-name", className: "lt-meta-line" }),
        mk("div", { id: "lt-actor-preset-rows", className: "lt-tiles" }),
        mk("div", { className: "lt-row" },
          mk("span", { className: "lt-sublabel", text: "Saved Preset (darkness_config.json)" }),
          mk("button", { id: "lt-actor-preset-save", type: "button", className: "warpbtn", disabled: true, title: "Write only this actor's preset. Unsaved area and Navi edits stay in the draft.", text: "Save Preset" }),
          mk("button", { id: "lt-actor-preset-revert", type: "button", disabled: true, title: "Drop this actor's unsaved preset changes. The live game is not touched.", text: "Revert to Saved" }),
          mk("button", { id: "lt-actor-preset-remove", type: "button", disabled: true, title: "Remove this actor from the draft. Save Preset writes the removal.", text: "Remove Preset" })
        ),
        mk("div", { className: "lt-row" },
          mk("span", { className: "lt-sublabel", text: "Live Game Rig Lights" }),
          mk("button", { id: "lt-actor-preset-apply", type: "button", className: "dt-linkbtn", disabled: true, title: "Reset this live actor, then send the saved preset. Unsaved changes are not sent.", text: "Apply Saved Preset" }),
          mk("button", { id: "lt-actor-reset", type: "button", disabled: true, title: "Reset this live actor to vanilla. The preset is not touched.", text: "Reset Actor" }),
          mk("button", { id: "lt-actor-reset-all", type: "button", disabled: true, title: "Reset every live actor to vanilla. Presets are not touched.", text: "Reset All Actors" })
        )
      ),
      mk("div", { id: "lt-actor-empty", className: "lt-meta-line", text: "Connect a game to inspect actor lights." }),
      mk("div", { id: "lt-actor-lights", className: "lt-grid" }),
      mk("div", { id: "lt-actor-mat-note", className: "lt-meta-line", hidden: true, text: "Material sliders do not work on the player. Pick another actor to edit emissive and rim glow." }),
      mk("div", { id: "lt-actor-mat-card", className: "lt-card" },
        mk("div", { className: "lt-card-head" },
          mk("div", { className: "lt-card-title" },
            mk("h2", { text: "Material Emissive & Rim Glow" }),
            mk("span", { className: "lt-card-sub", text: "live materials, saved to recolor_presets.json" })
          ),
          mk("div", { className: "lt-row" },
            mk("select", { id: "lt-actor-mat-filter", disabled: true, "aria-label": "Material", title: "Choose which material the sliders change" }),
            mk("button", { id: "lt-actor-mat-save", type: "button", className: "warpbtn", disabled: true, title: "Add this actor's changed emissive and rim values to its Recolor preset", text: "Save to Recolor Presets" }),
            mk("button", { id: "lt-open-recolor-btn", type: "button", className: "dt-linkbtn", text: "Open Actor Modifier / Recolor" })
          )
        ),
        mk("div", { id: "lt-actor-mat-off", className: "lt-meta-line", hidden: true, text: "Turn Live Preview on to edit materials." }),
        mk("div", { id: "lt-actor-mat-tiles", className: "lt-tiles" })
      )
    );

    const workspace = mk("div", { className: "lt-workspace" },
      mk("div", { className: "lt-tabs", role: "tablist" },
        mk("button", { type: "button", className: "lt-tab on", role: "tab", "aria-selected": "true", dataset: { ltTab: "env" } },
          "Environment",
          mk("span", { className: "lt-tab-cnt", text: "18" })
        ),
        mk("button", { type: "button", className: "lt-tab", role: "tab", "aria-selected": "false", dataset: { ltTab: "navi" } },
          "Navi",
          mk("span", { id: "lt-tab-navi-cnt", className: "lt-tab-cnt", hidden: true, text: "0" })
        ),
        mk("button", { type: "button", className: "lt-tab", role: "tab", "aria-selected": "false", dataset: { ltTab: "actor" } },
          "Selected Actor",
          mk("span", { id: "lt-tab-actor-cnt", className: "lt-tab-cnt", hidden: true, text: "0" })
        )
      ),
      mk("div", { id: "lt-tab-env", className: "lt-pane", role: "tabpanel" },
        makeSection("Quick Groups", LT_GROUPS.length, "Scale multiple environment lighting and fog channels together.", "lt-groups"),
        makeSection("Core Lighting & Sky", LT_CORE_ORDER.length, "Directional sun/moon, hemisphere fill, global ambient, and baked sky lighting.", "lt-core-rows"),
        makeSection("Distance & Volumetric Fog", LT_FOG_ORDER.length, "Horizon fog color, volumetric scattering, self-emission, and layer density.", "lt-fog-rows")
      ),
      naviPane,
      actorPane
    );

    const wrap = mk("div", { className: "lt-wrap" },
      topbar,
      mk("div", { id: "lt-offline-banner", className: "lt-callout warn", hidden: true }),
      mk("div", { id: "lt-dark-mod-callout", className: "lt-callout info", hidden: true, text: "Extra Darkness mod palette (OotrrDark_*) is active in the running game. Live sliders multiply on top of already-darkened values, and rows where Game raw = 0 cannot be brightened live — edit Config Draft here, save darkness_config.json, and rebuild." }),
      mk("div", { className: "lt-deck" }, leftCard, rightCard),
      workspace
    );

    root.replaceChildren(wrap);

    LT.status = window.StudioLive.makeStatus(byId("lt-status"));
    window.StudioLive.subscribe(st => {
      if (st.targetPid === LT.studioTarget) return;
      LT.studioTarget = st.targetPid;
      usePid(st.targetPid);
      renderLiveHeader();
    });
    byId("lt-pid-select").addEventListener("change", async e => {
      usePid(e.target.value);
      try {
        await window.StudioLive.select(currentPidNum());
      } catch (err) {
        setStatus("Error: " + (err.message || String(err)), "bad");
      }
      pollLive();
    });
    byId("lt-connect-btn").addEventListener("click", connectLiveGame);
    byId("lt-refresh-live").addEventListener("click", pollLive);
    byId("lt-sync-toggle").addEventListener("click", () => {
      LT.liveSync = !LT.liveSync;
      updateSyncUi();
      renderAllRows();
      renderActorTab();
      renderActorMaterials();
      setStatus(LT.liveSync ? "Live Preview ON (Draft + Game)" : "Live Preview OFF (Draft only)", "");
    });

    byId("lt-jump-live").addEventListener("click", e => {
      const area = e.currentTarget.dataset.area;
      if (!area) return;
      LT.selectedArea = area;
      LT.selectedPalette = "";
      renderAreaSelectors();
      renderTierBar();
      renderAllRows();
      syncHash();
      setStatus("Jumped to area " + area, "ok");
    });

    byId("lt-area-select").addEventListener("change", e => {
      LT.selectedArea = e.target.value || "default";
      LT.selectedPalette = "";
      renderAreaSelectors();
      renderTierBar();
      renderAllRows();
      syncHash();
    });

    byId("lt-pal-select").addEventListener("change", e => {
      LT.selectedPalette = e.target.value || "";
      renderAreaSelectors();
      renderTierBar();
      renderAllRows();
    });

    byId("lt-dead-hands-select").addEventListener("change", e => {
      if (LT.selectedArea === "default") return;
      const entry = getEntry(LT.draftConfig, LT.selectedArea);
      if (!entry) return;
      const nextDh = Math.max(0, Math.min(3, Number(e.target.value) || 0));
      if (nextDh === 0) {
        const dependents = areasLinkedTo(LT.draftConfig, LT.selectedArea);
        if (dependents.length) {
          setStatus("Error: cursed_by points here (" + dependents.join(", ") + ")", "bad");
          e.target.value = String(Number(entry.dead_hands ?? 1));
          return;
        }
        const hosts = hostAreasList(LT.draftConfig, LT.selectedArea);
        if (!hosts.length) {
          setStatus("Error: no host area available for cursed_by", "bad");
          e.target.value = String(Number(entry.dead_hands ?? 1));
          return;
        }
        entry.dead_hands = 0;
        if (!entry.cursed_by || !hosts.some(([hk]) => hk === entry.cursed_by)) {
          entry.cursed_by = hosts[0][0];
        }
      } else {
        entry.dead_hands = nextDh;
        delete entry.cursed_by;
      }
      renderAreaSelectors();
      renderTierBar();
      updateSaveBar();
    });

    byId("lt-cursed-by-select").addEventListener("change", e => {
      if (LT.selectedArea === "default") return;
      const entry = getEntry(LT.draftConfig, LT.selectedArea);
      if (!entry || Number(entry.dead_hands ?? 1) !== 0) return;
      const val = String(e.target.value || "").trim();
      if (val) entry.cursed_by = val;
      renderAreaSelectors();
      renderTierBar();
      updateSaveBar();
    });

    byId("lt-bgm-select").addEventListener("change", e => {
      if (LT.selectedArea === "default") return;
      const entry = getEntry(LT.draftConfig, LT.selectedArea);
      if (!entry) return;
      entry.bgm = e.target.value || "auto";
      renderAreaSelectors();
      updateSaveBar();
    });

    const handsMaxEl = byId("lt-hands-max");
    const handsIntEl = byId("lt-hands-interval");
    guardEdit(handsMaxEl);
    guardEdit(handsIntEl);
    handsMaxEl.addEventListener("change", updateHandsField);
    handsIntEl.addEventListener("change", updateHandsField);
    byId("lt-hands-clear").addEventListener("click", () => {
      if (LT.selectedArea === "default") return;
      const entry = getEntry(LT.draftConfig, LT.selectedArea);
      if (!entry) return;
      delete entry.hands;
      renderAreaSelectors();
      updateSaveBar();
    });

    byId("lt-add-pal-btn").addEventListener("click", () => {
      const row = byId("lt-add-pal-row");
      const inp = byId("lt-add-pal-input");
      if (!row || !inp) return;
      const firstLive = LT.live.connected && LT.live.palettes && LT.live.palettes[0];
      if (firstLive && (firstLive.res || firstLive.name)) {
        inp.value = stripPalettePrefix(firstLive.res || firstLive.name);
      } else {
        inp.value = "";
      }
      row.hidden = false;
      inp.focus();
    });

    byId("lt-add-pal-cancel").addEventListener("click", () => {
      const row = byId("lt-add-pal-row");
      if (row) row.hidden = true;
    });

    byId("lt-add-pal-ok").addEventListener("click", () => {
      const inp = byId("lt-add-pal-input");
      const row = byId("lt-add-pal-row");
      const name = String((inp && inp.value) || "").trim();
      if (!name || LT.selectedArea === "default") return;
      const area = getEntry(LT.draftConfig, LT.selectedArea);
      if (!area) return;
      if (!area.palette_overrides) area.palette_overrides = {};
      if (!area.palette_overrides[name]) area.palette_overrides[name] = {};
      LT.selectedPalette = name;
      if (row) row.hidden = true;
      renderAreaSelectors();
      renderTierBar();
      renderAllRows();
      updateSaveBar();
    });

    byId("lt-rm-pal-btn").addEventListener("click", () => {
      if (LT.selectedArea === "default" || !LT.selectedPalette) return;
      const area = getEntry(LT.draftConfig, LT.selectedArea);
      if (area && area.palette_overrides) {
        delete area.palette_overrides[LT.selectedPalette];
      }
      LT.selectedPalette = "";
      renderAreaSelectors();
      renderTierBar();
      renderAllRows();
      updateSaveBar();
    });

    byId("lt-storm-chk").addEventListener("change", e => {
      const entry = getEntry(LT.draftConfig, LT.selectedArea);
      if (!entry) return;
      entry.storm = !!e.target.checked;
      renderAreaSelectors();
      updateSaveBar();
    });

    byId("lt-save-btn").addEventListener("click", saveConfig);
    byId("lt-revert-btn").addEventListener("click", revertConfig);
    byId("lt-apply-saved-btn").addEventListener("click", applyAreaToGame);
    byId("lt-reset-game-btn").addEventListener("click", resetGameOnly);

    for (const btn of root.querySelectorAll("[data-lt-tier]")) {
      btn.addEventListener("click", () => applyTierPreview(btn.dataset.ltTier));
    }
    for (const btn of root.querySelectorAll("[data-lt-preset]")) {
      btn.addEventListener("click", () => applyPreset(btn.dataset.ltPreset));
    }
    for (const btn of root.querySelectorAll("[data-lt-hour]")) {
      btn.addEventListener("click", () => setGameTime(Number(btn.dataset.ltHour)));
    }
    for (const btn of root.querySelectorAll("[data-lt-tab]")) {
      btn.addEventListener("click", () => setActiveTab(btn.dataset.ltTab));
    }
    byId("lt-open-recolor-btn").addEventListener("click", openRecolor);

    byId("lt-navi-refresh").addEventListener("click", () => pollNaviLive(true));
    byId("lt-navi-apply").addEventListener("click", applyNaviConfigToGame);
    byId("lt-navi-reset").addEventListener("click", resetNaviLive);
    for (const btn of root.querySelectorAll("[data-lt-navi-color]")) {
      btn.addEventListener("click", () => {
        const preset = LT_NAVI_COLOR_PRESETS.find(p => p.key === btn.dataset.ltNaviColor);
        if (!preset) return;
        setNaviDraftField("color", preset.color ? preset.color.slice() : null);
      });
    }

    const naviIntRng = byId("lt-navi-int-rng");
    const naviIntNum = byId("lt-navi-int-num");
    const naviRadRng = byId("lt-navi-rad-rng");
    const naviRadNum = byId("lt-navi-rad-num");
    const naviColPick = byId("lt-navi-col-picker");
    const naviColR = byId("lt-navi-col-r");
    const naviColG = byId("lt-navi-col-g");
    const naviColB = byId("lt-navi-col-b");
    const naviAbsInt = byId("lt-navi-abs-int");
    const naviAbsRad = byId("lt-navi-abs-rad");

    for (const el of [naviIntRng, naviIntNum, naviRadRng, naviRadNum, naviColPick, naviColR, naviColG, naviColB, naviAbsInt, naviAbsRad]) {
      guardEdit(el);
    }

    naviIntRng.addEventListener("input", () => {
      const v = round4(clamp(Number(naviIntRng.value), 0, LT_MAX_LIGHT_FACTOR));
      naviIntNum.value = v.toFixed(2);
      setNaviDraftField("intensity_factor", v);
    });
    naviIntNum.addEventListener("change", () => {
      const v = round4(clamp(parseFloat(naviIntNum.value) || 0, 0, LT_MAX_LIGHT_FACTOR));
      naviIntNum.value = v.toFixed(2);
      naviIntRng.value = String(clamp(v, 0, 8));
      setNaviDraftField("intensity_factor", v);
    });
    byId("lt-navi-int-zero").addEventListener("click", () => {
      naviIntRng.value = "0"; naviIntNum.value = "0.00";
      setNaviDraftField("intensity_factor", 0);
    });
    byId("lt-navi-int-rst").addEventListener("click", () => {
      naviIntRng.value = "1"; naviIntNum.value = "1.00";
      setNaviDraftField("intensity_factor", 1.0);
    });

    naviRadRng.addEventListener("input", () => {
      const v = round4(clamp(Number(naviRadRng.value), 0, LT_MAX_LIGHT_FACTOR));
      naviRadNum.value = v.toFixed(2);
      setNaviDraftField("radius_factor", v);
    });
    naviRadNum.addEventListener("change", () => {
      const v = round4(clamp(parseFloat(naviRadNum.value) || 0, 0, LT_MAX_LIGHT_FACTOR));
      naviRadNum.value = v.toFixed(2);
      naviRadRng.value = String(clamp(v, 0, 8));
      setNaviDraftField("radius_factor", v);
    });
    byId("lt-navi-rad-zero").addEventListener("click", () => {
      naviRadRng.value = "0"; naviRadNum.value = "0.00";
      setNaviDraftField("radius_factor", 0);
    });
    byId("lt-navi-rad-rst").addEventListener("click", () => {
      naviRadRng.value = "1"; naviRadNum.value = "1.00";
      setNaviDraftField("radius_factor", 1.0);
    });

    const commitNaviColor = () => {
      const rgb = [
        round4(clamp(parseFloat(naviColR.value) || 0, 0, LT_MAX_COLOR)),
        round4(clamp(parseFloat(naviColG.value) || 0, 0, LT_MAX_COLOR)),
        round4(clamp(parseFloat(naviColB.value) || 0, 0, LT_MAX_COLOR))
      ];
      naviColR.value = rgb[0].toFixed(2);
      naviColG.value = rgb[1].toFixed(2);
      naviColB.value = rgb[2].toFixed(2);
      naviColPick.value = rgbToHex(rgb);
      setNaviDraftField("color_factor", rgb);
    };
    naviColPick.addEventListener("input", () => {
      const rgb = hexToLinRgb(naviColPick.value);
      naviColR.value = rgb[0].toFixed(2);
      naviColG.value = rgb[1].toFixed(2);
      naviColB.value = rgb[2].toFixed(2);
      setNaviDraftField("color_factor", rgb);
    });
    naviColR.addEventListener("change", commitNaviColor);
    naviColG.addEventListener("change", commitNaviColor);
    naviColB.addEventListener("change", commitNaviColor);
    byId("lt-navi-col-rst").addEventListener("click", () => {
      naviColR.value = "1.00"; naviColG.value = "1.00"; naviColB.value = "1.00"; naviColPick.value = "#ffffff";
      setNaviDraftField("color_factor", [1, 1, 1]);
    });

    naviAbsInt.addEventListener("change", () => {
      const raw = String(naviAbsInt.value || "").trim();
      setNaviDraftField("intensity", raw === "" ? null : parseFloat(raw));
    });
    byId("lt-navi-abs-int-clr").addEventListener("click", () => {
      naviAbsInt.value = "";
      setNaviDraftField("intensity", null);
    });
    naviAbsRad.addEventListener("change", () => {
      const raw = String(naviAbsRad.value || "").trim();
      setNaviDraftField("radius", raw === "" ? null : parseFloat(raw));
    });
    byId("lt-navi-abs-rad-clr").addEventListener("click", () => {
      naviAbsRad.value = "";
      setNaviDraftField("radius", null);
    });

    const actorKeyInp = byId("lt-actor-key-input");
    guardEdit(actorKeyInp);
    byId("lt-actor-btn-target").addEventListener("click", () => {
      actorKeyInp.value = "target";
      selectActor("target");
    });
    byId("lt-actor-btn-player").addEventListener("click", () => {
      actorKeyInp.value = "player";
      selectActor("player");
    });
    byId("lt-actor-nearby-btn").addEventListener("click", () => scanNearbyActors(false));
    byId("lt-actor-inspect").addEventListener("click", () => selectActor(actorKeyInp.value));
    actorKeyInp.addEventListener("keydown", e => {
      if (e.key !== "Enter") return;
      const typed = actorKeyInp.value;
      actorKeyInp.blur();
      selectActor(typed);
    });
    LT.actorPicker = window.EnemyPicker.create({
      mount: byId("lt-actor-picker"),
      badge: actorBadges,
      onOpen: () => scanNearbyActors(true),
      onSelect: pickActorKind
    });
    byId("lt-actor-spawn").addEventListener("click", spawnActorKind);
    byId("lt-actor-preset-save").addEventListener("click", saveActorPreset);
    byId("lt-actor-preset-apply").addEventListener("click", applyActorPreset);
    byId("lt-actor-preset-revert").addEventListener("click", revertActorPreset);
    byId("lt-actor-preset-remove").addEventListener("click", removeActorPreset);
    byId("lt-actor-mat-save").addEventListener("click", saveGlowPreset);
    byId("lt-actor-mat-filter").addEventListener("change", e => {
      LT.mats.filter = e.target.value || "*";
      renderActorMaterials();
    });
    const tiles = byId("lt-actor-mat-tiles");
    tiles.addEventListener("pointerdown", () => holdGlow(true));
    tiles.addEventListener("input", e => { if (e.target.type === "color") holdGlow(true); });
    for (const type of ["pointerup", "pointercancel", "change"]) tiles.addEventListener(type, () => holdGlow(false));
    renderActorMaterials();
    byId("lt-actor-reset").addEventListener("click", () => resetActorLive(LT.actorLive.key));
    byId("lt-actor-reset-all").addEventListener("click", () => resetActorLive("all"));
  }

  function syncHash() {
    if (typeof window !== "undefined" && window.DevTools && window.DevTools.currentTab() === "lighting") {
      window.DevTools.syncHash(false);
    }
  }

  function getHashParams() {
    const p = new URLSearchParams();
    if (LT.selectedArea && LT.selectedArea !== "default") p.set("area", LT.selectedArea);
    if (LT.activeTab && LT.activeTab !== "env") p.set("sub", LT.activeTab);
    return p.toString();
  }

  function applyHash(params) {
    const p = params instanceof URLSearchParams ? params : new URLSearchParams(String(params || ""));
    const area = (p.get("area") || "").trim();
    if (area) LT.selectedArea = area;
    const sub = (p.get("sub") || "env").trim().toLowerCase();
    if (LT_TABS.includes(sub)) LT.activeTab = sub;
    open();
  }

  function open() {
    buildDom();
    LT.isOpen = true;
    setActiveTab(LT.activeTab, true);
    updateSyncUi();
    if (!LT.configLoaded) loadConfig();
    else {
      renderAreaSelectors();
      renderTierBar();
      renderAllRows();
      updateSaveBar();
    }
    pollLive();
    if (!LT.pollHandle) {
      LT.pollHandle = setInterval(() => {
        if (LT.isOpen && LT.activeEdit === 0) pollLive();
      }, LT_POLL_MS);
    }
  }

  function close() {
    LT.isOpen = false;
    if (LT.pollHandle) {
      clearInterval(LT.pollHandle);
      LT.pollHandle = null;
    }
  }

  if (typeof window !== "undefined") {
    window.LightingStudio = {
      open,
      close,
      applyHash,
      getHashParams,
      computeTierFactors,
      detectLoadedModPalette,
      computeCompensatedLiveFactor,
      _state: LT
    };
  }
})();
