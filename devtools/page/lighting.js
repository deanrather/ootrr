(function () {
  "use strict";

  const LT_DEBOUNCE_MS = 150;
  const LT_POLL_MS = 2000;
  const LT_MAX_FACTOR = 16.0;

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
    activeEdit: 0,
    timers: {},
    pollHandle: null,
    polling: false
  };

  const byId = id => (typeof document !== "undefined" ? document.getElementById(id) : null);

  function cloneJson(v) {
    return JSON.parse(JSON.stringify(v));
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
    if (v === null || v === undefined || !Number.isFinite(Number(v))) return "—";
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

  function rgbLum(arr) {
    if (!Array.isArray(arr) || arr.length < 3) return 0;
    return 0.2126 * (Number(arr[0]) || 0) + 0.7152 * (Number(arr[1]) || 0) + 0.0722 * (Number(arr[2]) || 0);
  }

  function fmtRgb(arr) {
    if (!Array.isArray(arr) || arr.length < 3) return "—";
    return "[" + arr.slice(0, 3).map(x => Number(x).toFixed(2)).join(", ") + "]";
  }

  function errText(doc, fallback) {
    if (!doc) return fallback || "request failed";
    if (typeof doc.error === "string") return doc.error;
    if (doc.error && typeof doc.error === "object") return doc.error.message || doc.error.text || JSON.stringify(doc.error);
    if (doc.reason) return String(doc.reason);
    return fallback || "request failed";
  }

  async function apiJson(url, body) {
    const opts = body !== undefined
      ? { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body), cache: "no-store" }
      : { method: "GET", cache: "no-store" };
    const r = await fetch(url, opts);
    let j = null;
    try { j = await r.json(); } catch { j = null; }
    if (!r.ok) {
      const err = new Error(errText(j, "HTTP " + r.status));
      err.status = r.status;
      err.doc = j;
      throw err;
    }
    return j || {};
  }

  function setStatus(text, cls) {
    const el = byId("lt-status");
    if (!el) return;
    el.textContent = String(text || "");
    el.className = "rc-msg" + (cls ? " " + cls : "");
  }

  function currentPidNum() {
    if (!LT.selectedPid) return null;
    const n = Number(LT.selectedPid);
    return Number.isInteger(n) && n > 0 ? n : null;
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

  function countConfigDiffs() {
    if (!LT.savedConfig || !LT.draftConfig) return 0;
    let diffs = 0;
    if (!!LT.savedConfig.default.storm !== !!LT.draftConfig.default.storm) diffs++;
    diffs += countFactorDiffs(LT.savedConfig.default.factors, LT.draftConfig.default.factors);
    const areaKeys = new Set(
      Object.keys(LT.savedConfig.areas || {}).concat(Object.keys(LT.draftConfig.areas || {}))
    );
    for (const ak of areaKeys) {
      const sa = LT.savedConfig.areas && LT.savedConfig.areas[ak];
      const da = LT.draftConfig.areas && LT.draftConfig.areas[ak];
      if (!sa || !da) { diffs++; continue; }
      if (!!sa.storm !== !!da.storm) diffs++;
      diffs += countFactorDiffs(sa.factors, da.factors);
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

  function findAreaForLive(cfg, mapName, palettes) {
    if (!cfg || !cfg.areas) return null;
    const m = String(mapName || "").trim();
    if (m) {
      for (const [key, area] of Object.entries(cfg.areas)) {
        if (Array.isArray(area.maps) && area.maps.includes(m)) return key;
      }
    }
    const palNames = (palettes || [])
      .map(p => String((p && (p.res || p.name)) || "").replace(/^WorldMgr\/ResEnvPalette\//, ""))
      .filter(Boolean);
    for (const pn of palNames) {
      for (const [key, area] of Object.entries(cfg.areas)) {
        for (const pref of (area.palettes || [])) {
          if (pref && (pn.startsWith(pref) || pn.includes(pref))) return key;
        }
      }
    }
    return null;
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
    if (!LT.live.connected) return;
    const f = clamp(factor, 0, LT_MAX_FACTOR);
    clearTimeout(LT.timers[name]);
    LT.timers[name] = setTimeout(async () => {
      try {
        const res = await apiJson("/api/lighting/live/set", withPid({ name, factor: round4(f) }));
        if (res && res.ok === false) {
          setStatus(res.error || "live set failed", "bad");
        } else {
          setStatus("live: " + name + " = " + round4(f) + "x", "ok");
          setTimeout(pollLive, 140);
        }
      } catch (e) {
        setStatus(e.message || String(e), "bad");
      }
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
    renderAllRows();
    scheduleLiveSet(name, f);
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
    renderAllRows();
    scheduleLiveSet(groupObj.name, f);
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
    renderAllRows();
    if (!LT.live.connected) {
      setStatus("applied preset '" + key + "' to draft (offline)", "ok");
      return;
    }
    setStatus("applying preset '" + key + "'...", "");
    try {
      if (key === "reset") {
        await apiJson("/api/lighting/live/reset", withPid({}));
        setStatus("reset to 1.0x", "ok");
      } else if (key === "pitch") {
        await apiJson("/api/lighting/live/batch", withPid({ factors: { all: 0 }, reset_first: false }));
        setStatus("applied Pitch Black", "ok");
      } else {
        const res = await apiJson("/api/lighting/live/batch", withPid({ factors: preset, reset_first: true }));
        if (res && res.ok === false) setStatus(errText(res, "preset failed"), "bad");
        else setStatus("applied preset '" + key + "' (" + (res.applied || []).length + " rows)", "ok");
      }
    } catch (e) {
      setStatus(e.message || String(e), "bad");
    } finally {
      setTimeout(pollLive, 160);
    }
  }

  async function applySavedAreaToGame() {
    if (!LT.live.connected || !LT.savedConfig) return;
    const eff = effectiveFactorsForApply(LT.savedConfig, LT.selectedArea, LT.selectedPalette);
    const keys = Object.keys(eff);
    setStatus("applying saved area to game...", "");
    try {
      if (!keys.length) {
        await apiJson("/api/lighting/live/reset", withPid({}));
        setStatus("applied saved area (1.0x vanilla)", "ok");
      } else {
        const res = await apiJson("/api/lighting/live/batch", withPid({ factors: eff, reset_first: true }));
        if (res && res.ok === false) setStatus(errText(res, "apply failed"), "bad");
        else setStatus("applied saved area (" + (res.applied || []).length + " factors)", "ok");
      }
    } catch (e) {
      setStatus(e.message || String(e), "bad");
    } finally {
      setTimeout(pollLive, 160);
    }
  }

  async function resetGameOnly() {
    if (!LT.live.connected) return;
    setStatus("resetting game lighting...", "");
    try {
      await apiJson("/api/lighting/live/reset", withPid({}));
      setStatus("game lighting reset to 1.0x", "ok");
    } catch (e) {
      setStatus(e.message || String(e), "bad");
    } finally {
      setTimeout(pollLive, 160);
    }
  }

  async function setGameTime(hour) {
    if (!LT.live.connected) return;
    setStatus("setting time " + hour + "h...", "");
    try {
      const res = await apiJson("/api/lighting/live/time", withPid({ hour }));
      if (res && res.ok === false) setStatus(errText(res, "time set failed"), "bad");
      else setStatus("time -> " + hour + ":00", "ok");
    } catch (e) {
      setStatus(e.message || String(e), "bad");
    } finally {
      setTimeout(pollLive, 250);
    }
  }

  async function saveConfig() {
    if (!LT.draftConfig || !LT.editable) return;
    setStatus("saving darkness_config.json...", "");
    try {
      const res = await apiJson("/api/lighting/config", LT.draftConfig);
      LT.savedConfig = cloneJson({ version: res.version, default: res.default, areas: res.areas });
      LT.draftConfig = cloneJson(LT.savedConfig);
      LT.configPath = res.path || LT.configPath;
      LT.editable = !!res.editable;
      updateSaveBar();
      renderAreaSelectors();
      renderAllRows();
      setStatus("saved to " + (LT.configPath || "darkness_config.json"), "ok");
    } catch (e) {
      setStatus("save failed: " + (e.message || e), "bad");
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
    renderAllRows();
    setStatus("reverted unsaved edits", "");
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
      saveBtn.title = LT.editable ? "Write changes to darkness_config.json" : "Read-only (no editable --data directory)";
    }
    if (revBtn) revBtn.disabled = diffs === 0;
    if (applyBtn) applyBtn.disabled = !LT.live.connected || !LT.savedConfig;
    if (rstGameBtn) rstGameBtn.disabled = !LT.live.connected;
    if (pathEl) {
      pathEl.textContent = LT.configPath ? LT.configPath : "(embedded read-only config)";
    }
  }

  function renderLiveHeader() {
    const dot = byId("lt-dot");
    const conn = byId("lt-conn");
    const banner = byId("lt-offline-banner");
    const pidSel = byId("lt-pid-select");
    const palsBox = byId("lt-pals");
    const jumpBtn = byId("lt-jump-live");
    const live = LT.live;

    if (dot) dot.className = "rc-dot " + (live.connected ? "ok" : "bad");
    if (conn) {
      if (live.connected) {
        const parts = [];
        if (live.pid) parts.push("PID " + live.pid);
        if (live.map) parts.push(live.map);
        parts.push(live.have ? ("frame " + (live.frame || 0)) : "hooks armed");
        conn.textContent = parts.join(" · ");
      } else {
        conn.textContent = live.reason || "no running game connected";
      }
    }
    if (banner) {
      if (live.connected) {
        banner.hidden = true;
      } else {
        banner.hidden = false;
        banner.textContent = "Offline mode (" + (live.reason || "no Longshot game connected") + ") — you can still edit and save data/darkness_config.json. Live game actions are disabled.";
      }
    }

    if (pidSel) {
      const prev = LT.selectedPid;
      pidSel.innerHTML = "";
      const optAuto = document.createElement("option");
      optAuto.value = "";
      optAuto.textContent = "Auto" + (live.targetPid ? " (PID " + live.targetPid + ")" : "");
      pidSel.appendChild(optAuto);
      const seen = new Set();
      for (const g of (live.games || [])) {
        if (!g || !g.pid || seen.has(g.pid)) continue;
        seen.add(g.pid);
        const o = document.createElement("option");
        o.value = String(g.pid);
        const tag = g.user ? " (" + g.user + ")" : g.takeover ? " (takeover)" : g.pipe ? " (pipe)" : "";
        o.textContent = "PID " + g.pid + tag + (live.pid === g.pid ? " *" : "");
        pidSel.appendChild(o);
      }
      if (prev && !seen.has(Number(prev))) {
        const o = document.createElement("option");
        o.value = prev;
        o.textContent = "PID " + prev;
        pidSel.appendChild(o);
      }
      pidSel.value = prev;
    }

    if (palsBox) {
      palsBox.innerHTML = "";
      const list = live.connected ? (live.palettes || []) : [];
      if (!live.connected) {
        const sp = document.createElement("span");
        sp.className = "rc-msg";
        sp.textContent = "Connect a Longshot game to see live blended palettes and drawn values.";
        palsBox.appendChild(sp);
      } else if (!list.length) {
        const sp = document.createElement("span");
        sp.className = "rc-msg";
        sp.textContent = "No blended palettes captured yet.";
        palsBox.appendChild(sp);
      } else {
        for (const p of list) {
          const el = document.createElement("span");
          el.className = "lt-pal" + (p.demo ? " demo" : "");
          const title = document.createElement("span");
          title.textContent = (p.name || "(unnamed)") + (p.demo ? " [demo]" : "");
          el.appendChild(title);
          if (p.res) {
            const sm = document.createElement("small");
            sm.textContent = String(p.res).replace(/^WorldMgr\/ResEnvPalette\//, "");
            el.appendChild(sm);
          }
          el.title = p.res || "";
          palsBox.appendChild(el);
        }
      }
    }

    if (jumpBtn) {
      const matched = live.connected ? findAreaForLive(LT.draftConfig, live.map, live.palettes) : null;
      jumpBtn.disabled = !matched;
      if (matched) {
        const area = LT.draftConfig && LT.draftConfig.areas && LT.draftConfig.areas[matched];
        jumpBtn.textContent = "Jump to live area (" + ((area && area.label) || matched) + ")";
        jumpBtn.dataset.area = matched;
      } else {
        jumpBtn.textContent = "Jump to live area";
        jumpBtn.dataset.area = "";
      }
    }

    for (const btn of document.querySelectorAll("#panel-lighting [data-lt-hour]")) {
      btn.disabled = !live.connected;
    }
    updateSaveBar();
  }

  function renderAreaSelectors() {
    const areaSel = byId("lt-area-select");
    const palSel = byId("lt-pal-select");
    const addPalBtn = byId("lt-add-pal-btn");
    const rmPalBtn = byId("lt-rm-pal-btn");
    const stormChk = byId("lt-storm-chk");
    const areaMeta = byId("lt-area-meta");
    if (!areaSel || !LT.draftConfig) return;

    areaSel.innerHTML = "";
    const defOpt = document.createElement("option");
    defOpt.value = "default";
    defOpt.textContent = "default — Default Fallback";
    areaSel.appendChild(defOpt);

    const areas = LT.draftConfig.areas || {};
    for (const [key, area] of Object.entries(areas)) {
      const o = document.createElement("option");
      o.value = key;
      const customCnt = Object.keys(area.factors || {}).length;
      const ovCnt = Object.keys(area.palette_overrides || {}).length;
      const tag = customCnt || ovCnt ? " (" + customCnt + "f" + (ovCnt ? ", " + ovCnt + "ov" : "") + ")" : " (uses default)";
      o.textContent = (area.label || key) + " [" + key + "]" + tag;
      areaSel.appendChild(o);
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
      palSel.innerHTML = "";
      const baseOpt = document.createElement("option");
      baseOpt.value = "";
      baseOpt.textContent = isArea ? "(Area base factors)" : "(N/A for default)";
      palSel.appendChild(baseOpt);
      palSel.disabled = !isArea;
      if (isArea) {
        const ovs = entry.palette_overrides || {};
        for (const pk of Object.keys(ovs)) {
          const o = document.createElement("option");
          o.value = pk;
          o.textContent = "Palette: " + pk + " (" + Object.keys(ovs[pk] || {}).length + "f)";
          palSel.appendChild(o);
        }
        if (LT.selectedPalette && !ovs[LT.selectedPalette]) LT.selectedPalette = "";
        palSel.value = LT.selectedPalette;
      } else {
        LT.selectedPalette = "";
      }
    }
    if (addPalBtn) addPalBtn.disabled = !isArea;
    if (rmPalBtn) rmPalBtn.disabled = !isArea || !LT.selectedPalette;

    if (areaMeta && entry) {
      if (LT.selectedArea === "default") {
        areaMeta.textContent = "Fallback multipliers applied to any darkened area whose own factors object is empty.";
      } else {
        const maps = (entry.maps || []).join(", ") || "none";
        const pals = (entry.palettes || []).join(", ") || "none";
        const emptyNote = !Object.keys(entry.factors || {}).length && !LT.selectedPalette
          ? " · Currently empty (inherits default fallback on build)"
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
        row = document.createElement("div");
        row.className = "lt-srow";
        row.dataset.ltGroup = g.name;
        row.innerHTML =
          '<div class="lt-shead"><span class="lt-sname"><b></b><span class="lt-skey"></span></span><span class="lt-badge">group</span></div>' +
          '<div class="lt-sdesc"></div>' +
          '<div class="lt-sctrl">' +
            '<input type="range" min="0" max="' + g.max + '" step="0.05" value="1">' +
            '<input type="number" class="lt-num" min="0" max="16" step="0.05" value="1">' +
            '<button type="button" class="lt-mini zero" title="Zero (0x)">0</button>' +
            '<button type="button" class="lt-mini rst" title="Reset (1x)">↺</button>' +
          '</div>';
        row.querySelector("b").textContent = g.label;
        row.querySelector(".lt-skey").textContent = g.name;
        row.querySelector(".lt-sdesc").textContent = g.desc;
        const rng = row.querySelector('input[type="range"]');
        const num = row.querySelector(".lt-num");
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
        row.querySelector(".zero").addEventListener("click", () => {
          rng.value = "0"; num.value = "0.00"; setDraftGroup(g, 0);
        });
        row.querySelector(".rst").addEventListener("click", () => {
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

  function renderValueRow(container, name, liveItem, draftFactor) {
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
    const modified = Math.abs(factor - 1.0) > 0.0005;

    let row = container.querySelector('[data-lt-name="' + name + '"]');
    if (!row) {
      row = document.createElement("div");
      row.className = "lt-srow";
      row.dataset.ltName = name;
      row.innerHTML =
        '<div class="lt-shead">' +
          '<span class="lt-sname"><span class="sun-swatch"></span><b></b><span class="lt-skey"></span></span>' +
          '<span class="rbadges"></span>' +
        '</div>' +
        '<div class="lt-sdesc"></div>' +
        '<div class="lt-smeta"><span class="mleft"></span><span class="mright"></span></div>' +
        '<div class="lt-sctrl' + (isRgb ? " rgb" : "") + '">' +
          (isRgb ? '<input type="color" class="lt-picker" title="Adjust brightness via RGB picker">' : "") +
          '<input type="range" min="0" max="4" step="0.05" value="1">' +
          '<input type="number" class="lt-num" min="0" max="16" step="0.05" value="1">' +
          '<button type="button" class="lt-mini zero" title="Zero (0x)">0</button>' +
          '<button type="button" class="lt-mini rst" title="Reset to 1.0x">↺</button>' +
        '</div>';
      row.querySelector("b").textContent = meta.label;
      row.querySelector(".lt-skey").textContent = name;
      row.querySelector(".lt-sdesc").textContent = meta.desc;

      const rng = row.querySelector('input[type="range"]');
      const num = row.querySelector(".lt-num");
      const picker = row.querySelector(".lt-picker");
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

      row.querySelector(".zero").addEventListener("click", () => setDraftFactor(name, 0));
      row.querySelector(".rst").addEventListener("click", () => setDraftFactor(name, 1.0));
      container.appendChild(row);
    }

    const liveDisabled = isLive && (!hasRaw || rawIsZero);
    const useLiveScalar = isLive && !isRgb && hasRaw && !rawIsZero;
    row._ctx = { liveItem, rawScalar, useLiveScalar };
    row.className = "lt-srow" + (modified ? " mod" : "") + (liveDisabled ? " dim" : "");

    const sunSw = row.querySelector(".sun-swatch");
    sunSw.innerHTML = "";
    if (isAlpha && hasRaw) {
      const sw = document.createElement("span");
      sw.className = "lt-swatch";
      sw.style.background = rgbToHex(liveItem.drawn || liveItem.raw);
      sw.title = "Sun RGB " + fmtRgb(liveItem.raw);
      sunSw.appendChild(sw);
    }

    const badges = row.querySelector(".rbadges");
    badges.innerHTML = "";
    const addBadge = (txt, cls) => {
      const b = document.createElement("span");
      b.className = "lt-badge" + (cls ? " " + cls : "");
      b.textContent = txt;
      badges.appendChild(b);
    };
    if (isLive && !hasRaw) {
      addBadge("inactive here", "warn");
    } else if (isLive && rawIsZero) {
      addBadge("base = 0 (cannot scale)", "warn");
    } else {
      if (isRgb && hasRaw && rawPeak > 1.001) addBadge("HDR " + rawPeak.toFixed(2) + "x");
      addBadge(factor.toFixed(2) + "x", modified ? "mod" : "");
    }
    if (isLive && liveItem.factor !== undefined && Math.abs(Number(liveItem.factor) - factor) > 0.01) {
      addBadge("game " + Number(liveItem.factor).toFixed(2) + "x");
    }

    const mleft = row.querySelector(".mleft");
    const mright = row.querySelector(".mright");
    if (!isLive) {
      mleft.textContent = "config factor: " + factor.toFixed(2) + "x (offline)";
      mright.textContent = isRgb ? "scales brightness · hue needs Longshot RGB" : (meta.group ? "group: " + meta.group : "");
    } else if (!hasRaw) {
      mleft.textContent = "not queried in this area";
      mright.textContent = "";
    } else if (isRgb) {
      const rawHex = rgbToHex(liveItem.raw);
      const drawnHex = rgbToHex(liveItem.drawn || liveItem.raw);
      mleft.innerHTML = "";
      const sw1 = document.createElement("span");
      sw1.className = "lt-swatch sm";
      sw1.style.background = rawHex;
      const sw2 = document.createElement("span");
      sw2.className = "lt-swatch sm";
      sw2.style.background = drawnHex;
      mleft.append("base ", sw1, " " + fmtRgb(liveItem.raw) + " → ", sw2, " " + fmtRgb(liveItem.drawn));
      mright.textContent = "scales brightness · hue needs Longshot RGB";
    } else if (isAlpha) {
      mleft.textContent = "base " + fmtNum(rawScalar) + " → drawn " + fmtNum(drawnScalar);
      mright.textContent = "sun rgb " + fmtRgb(liveItem.raw);
    } else {
      mleft.textContent = "base " + fmtNum(rawScalar) + " → drawn " + fmtNum(drawnScalar);
      mright.textContent = meta.group ? "group: " + meta.group : "";
    }

    const rng = row.querySelector('input[type="range"]');
    const num = row.querySelector(".lt-num");
    const picker = row.querySelector(".lt-picker");
    const zeroBtn = row.querySelector(".zero");
    const rstBtn = row.querySelector(".rst");

    rng.disabled = liveDisabled;
    num.disabled = liveDisabled;
    if (picker) picker.disabled = !isLive || liveDisabled;
    zeroBtn.disabled = liveDisabled;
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
    const coreBox = byId("lt-core-rows");
    const fogBox = byId("lt-fog-rows");
    if (coreBox) {
      for (const name of LT_CORE_ORDER) {
        const f = name in factors ? Number(factors[name]) : 1.0;
        renderValueRow(coreBox, name, liveMap[name] || null, f);
      }
    }
    if (fogBox) {
      for (const name of LT_FOG_ORDER) {
        const f = name in factors ? Number(factors[name]) : 1.0;
        renderValueRow(fogBox, name, liveMap[name] || null, f);
      }
    }
  }

  async function loadConfig() {
    try {
      const res = await apiJson("/api/lighting/config");
      LT.savedConfig = cloneJson({ version: res.version, default: res.default, areas: res.areas });
      LT.draftConfig = cloneJson(LT.savedConfig);
      LT.configPath = res.path || "";
      LT.editable = !!res.editable;
      LT.configLoaded = true;
      renderAreaSelectors();
      renderAllRows();
      updateSaveBar();
      setStatus("loaded " + (LT.configPath || "darkness_config.json"), "");
    } catch (e) {
      setStatus("could not load darkness_config.json: " + (e.message || e), "bad");
    }
  }

  async function pollLive() {
    if (LT.polling) return;
    LT.polling = true;
    try {
      const p = currentPidNum();
      const url = p ? ("/api/lighting/live?pid=" + p) : "/api/lighting/live";
      const res = await apiJson(url);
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
      renderLiveHeader();
      if (LT.draftConfig && LT.activeEdit === 0) renderAllRows();
    } catch (e) {
      LT.live.connected = false;
      LT.live.reason = e.message || String(e);
      renderLiveHeader();
    } finally {
      LT.polling = false;
    }
  }

  function buildDom() {
    if (LT.built) return;
    const root = byId("panel-lighting");
    if (!root) return;
    LT.built = true;
    root.innerHTML =
      '<div class="lt-wrap">' +
        '<div class="rc-bar">' +
          '<div class="rc-row">' +
            '<strong>Lighting &amp; Extra Darkness</strong>' +
            '<span id="lt-dot" class="rc-dot"></span>' +
            '<span id="lt-conn" class="rc-msg">checking game...</span>' +
            '<select id="lt-pid-select" title="Select Longshot PID"><option value="">Auto</option></select>' +
            '<button id="lt-refresh-live" type="button">Refresh Live</button>' +
          '</div>' +
          '<span id="lt-status" class="rc-msg">idle</span>' +
        '</div>' +
        '<div id="lt-offline-banner" class="lt-banner" hidden></div>' +
        '<div class="rc-card">' +
          '<div class="rc-row" style="justify-content:space-between;">' +
            '<strong>Blended Palettes</strong>' +
            '<button id="lt-jump-live" type="button" class="dt-linkbtn" disabled>Jump to live area</button>' +
          '</div>' +
          '<div id="lt-pals" class="lt-pals"></div>' +
        '</div>' +
        '<div class="rc-card">' +
          '<div class="rc-row" style="justify-content:space-between;">' +
            '<div class="rc-row">' +
              '<label class="lt-lbl">Area <select id="lt-area-select"></select></label>' +
              '<label class="lt-lbl">Override <select id="lt-pal-select"></select></label>' +
              '<button id="lt-add-pal-btn" type="button">+ Add Override</button>' +
              '<button id="lt-rm-pal-btn" type="button" disabled>Remove Override</button>' +
              '<label class="lt-chk"><input id="lt-storm-chk" type="checkbox"> Thunderstorm outdoors (storm)</label>' +
            '</div>' +
            '<span id="lt-dirty-badge" class="lt-badge ok">Saved</span>' +
          '</div>' +
          '<div id="lt-add-pal-row" class="rc-row" hidden>' +
            '<input id="lt-add-pal-input" type="text" placeholder="Palette name (e.g. KokiriForest_Night)..." style="width:260px;">' +
            '<button id="lt-add-pal-ok" type="button" class="on">Add</button>' +
            '<button id="lt-add-pal-cancel" type="button">Cancel</button>' +
          '</div>' +
          '<div id="lt-area-meta" class="rc-msg"></div>' +
          '<div class="rc-row">' +
            '<button id="lt-save-btn" type="button" class="warpbtn" disabled>Save to darkness_config.json</button>' +
            '<button id="lt-revert-btn" type="button" disabled>Revert</button>' +
            '<button id="lt-apply-saved-btn" type="button" class="dt-linkbtn" disabled>Apply saved area to game</button>' +
            '<button id="lt-reset-game-btn" type="button" disabled>Reset game (1x)</button>' +
            '<span id="lt-config-path" class="rc-msg" style="margin-left:auto;"></span>' +
          '</div>' +
        '</div>' +
        '<div class="rc-card">' +
          '<div class="rc-row">' +
            '<strong>Quick Presets</strong>' +
            '<button type="button" data-lt-preset="reset">Reset (1x)</button>' +
            '<button type="button" data-lt-preset="nosun">No Sun</button>' +
            '<button type="button" data-lt-preset="moody" class="on">Moody Dark</button>' +
            '<button type="button" data-lt-preset="pitch">Pitch Black</button>' +
            '<span style="flex:1;"></span>' +
            '<strong>Time</strong>' +
            '<button type="button" data-lt-hour="6" disabled>Dawn 6h</button>' +
            '<button type="button" data-lt-hour="12" disabled>Noon 12h</button>' +
            '<button type="button" data-lt-hour="18" disabled>Dusk 18h</button>' +
            '<button type="button" data-lt-hour="0" disabled>Night 0h</button>' +
          '</div>' +
        '</div>' +
        '<div class="lt-sec">Quick Groups (Multiplier)</div>' +
        '<div id="lt-groups" class="lt-grid"></div>' +
        '<div class="lt-sec">Core Lighting &amp; Sky</div>' +
        '<div id="lt-core-rows" class="lt-grid"></div>' +
        '<div class="lt-sec">Distance &amp; Volumetric Fog</div>' +
        '<div id="lt-fog-rows" class="lt-grid"></div>' +
      '</div>';

    byId("lt-pid-select").addEventListener("change", e => {
      LT.selectedPid = e.target.value || "";
      pollLive();
    });
    byId("lt-refresh-live").addEventListener("click", pollLive);

    byId("lt-jump-live").addEventListener("click", e => {
      const area = e.currentTarget.dataset.area;
      if (!area) return;
      LT.selectedArea = area;
      LT.selectedPalette = "";
      renderAreaSelectors();
      renderAllRows();
      syncHash();
    });

    byId("lt-area-select").addEventListener("change", e => {
      LT.selectedArea = e.target.value || "default";
      LT.selectedPalette = "";
      renderAreaSelectors();
      renderAllRows();
      syncHash();
    });

    byId("lt-pal-select").addEventListener("change", e => {
      LT.selectedPalette = e.target.value || "";
      renderAreaSelectors();
      renderAllRows();
    });

    byId("lt-add-pal-btn").addEventListener("click", () => {
      const row = byId("lt-add-pal-row");
      const inp = byId("lt-add-pal-input");
      if (!row || !inp) return;
      const firstLive = LT.live.connected && LT.live.palettes && LT.live.palettes[0];
      if (firstLive && (firstLive.res || firstLive.name)) {
        inp.value = String(firstLive.res || firstLive.name).replace(/^WorldMgr\/ResEnvPalette\//, "");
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
      renderAllRows();
      updateSaveBar();
    });

    byId("lt-storm-chk").addEventListener("change", e => {
      const entry = getEntry(LT.draftConfig, LT.selectedArea);
      if (!entry) return;
      entry.storm = !!e.target.checked;
      updateSaveBar();
    });

    byId("lt-save-btn").addEventListener("click", saveConfig);
    byId("lt-revert-btn").addEventListener("click", revertConfig);
    byId("lt-apply-saved-btn").addEventListener("click", applySavedAreaToGame);
    byId("lt-reset-game-btn").addEventListener("click", resetGameOnly);

    for (const btn of root.querySelectorAll("[data-lt-preset]")) {
      btn.addEventListener("click", () => applyPreset(btn.dataset.ltPreset));
    }
    for (const btn of root.querySelectorAll("[data-lt-hour]")) {
      btn.addEventListener("click", () => setGameTime(Number(btn.dataset.ltHour)));
    }
  }

  function syncHash() {
    if (typeof window !== "undefined" && window.DevTools && window.DevTools.currentTab() === "lighting") {
      window.DevTools.syncHash(false);
    }
  }

  function getHashParams() {
    const p = new URLSearchParams();
    if (LT.selectedArea && LT.selectedArea !== "default") p.set("area", LT.selectedArea);
    return p.toString();
  }

  function applyHash(params) {
    const p = params instanceof URLSearchParams ? params : new URLSearchParams(String(params || ""));
    const area = (p.get("area") || "").trim();
    if (area) LT.selectedArea = area;
    open();
  }

  function open() {
    buildDom();
    LT.isOpen = true;
    if (!LT.configLoaded) loadConfig();
    else {
      renderAreaSelectors();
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
      _state: LT
    };
  }
})();
