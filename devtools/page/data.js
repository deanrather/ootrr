(function () {
  "use strict";
  const DIFF_SUB = "enemy_rando_difficulty";
  const UI_SUB = "score_manager";
  const LEGACY_UI_SUB = "ui_manager";
  const VALID_SUBS = new Set(["kinds", "placements", "gates", "hazards", DIFF_SUB, UI_SUB]);
  const HZ_KIND_ORDER = [
    "giant_fireball",
    "sliding_spike",
    "orbit_spike",
    "flame_wall",
    "spinning_blade",
    "fireball_storm",
    "roaming_volvagia",
    "floor_spikes"
  ];
  const HZ_KIND_LABELS = {
    giant_fireball: "Giant Fireball",
    sliding_spike: "Sliding Spike",
    orbit_spike: "Orbit Spike",
    flame_wall: "Flame Wall",
    spinning_blade: "Spinning Blade",
    fireball_storm: "Fireball Storm",
    roaming_volvagia: "Roaming Volvagia",
    floor_spikes: "Floor Spikes"
  };
  const D = {
    loaded: false,
    loading: false,
    sub: "kinds",
    q: "",
    map: "",
    goal: "all",
    pool: "all",
    status: "all",
    gateScope: "all",
    hzKind: "all",
    hzReady: "all",
    hzRev: "",
    hzErr: "",
    selGate: (typeof sessionStorage !== "undefined" && sessionStorage.getItem("dt.selGate")) || "",
    kills: false,
    invisOnly: false,
    selectedKind: null,
    edits: {},
    saving: false,
    saveMsg: "",
    saveErr: false,
    sort: "",
    asc: true,
    data: null,
    helpOpen: false
  };
  const byId = id => document.getElementById(id);
  const TABLES_FROM = " at the git ref named by \"goals\" in <longshot_mod>/data/enemy-tables-source.json (a Data path you set wins), ";
  const HELP_SOURCES = {
    kinds: {
      reads: [
        { code: "RomFS" }, " (active ", { code: "--mod" }, "), ",
        { code: "{enemy_kinds,enemy_placements}.json" }, TABLES_FROM, { code: "<longshot_mod>/data/goal-rules.json" },
        " · API: ", { code: "GET /api/tables/summary" }, " (", { code: "kinds_goal" }, ") · CLI: ",
        { code: "python -I modkit/tools/data/goal_status.py summary" }
      ],
      writes: [{ code: "<data>/enemy_kinds.json" }, " (inline edits + Save)"]
    },
    placements: {
      reads: [
        { code: "RomFS" }, " (active ", { code: "--mod" }, "), ",
        { code: "enemy_placements.json" }, TABLES_FROM, { code: "<longshot_mod>/data/goal-rules.json" }, " · API: ",
        { code: "GET /api/tables/summary" }, " (", { code: "placements_goal" }, ") · CLI: ",
        { code: "python -I modkit/tools/data/check_enemy_data.py --goals" }
      ],
      writes: ["Read-only (edit spots in Map -> Enemies)"]
    },
    gates: {
      reads: [
        { code: "{gates,enemy_placements}.json" }, TABLES_FROM, { code: "RomFS" }, " (AiGroups) · API: ",
        { code: "GET /api/tables/summary" }, " (", { code: "gates_goal" }, ") · CLI: ",
        { code: "python -I modkit/tools/data/goal_status.py summary" }
      ],
      writes: ["Read-only (edit barriers & guards in Map -> Enemies)"]
    },
    hazards: {
      reads: [
        { code: "<data>/extra_hazards.json" }, " · API: ",
        { code: "GET /api/tables/summary" }, " (", { code: "hazards" }, "), ",
        { code: "GET /api/hazards" }
      ],
      writes: [
        { code: "<data>/extra_hazards.json" }, " via ", { code: "POST /api/hazards/edit" }
      ]
    },
    enemy_rando_difficulty: {
      reads: [
        { code: "<data>/{enemy_mode_weights,enemy_kinds,enemy_placements,goal-rules}.json" }
      ],
      writes: [
        { code: "<data>/enemy_mode_weights.json" }, ", ",
        { code: "<data>/enemy_kinds.json" }, " (ranks)"
      ]
    },
    score_manager: {
      reads: [
        "Compiled ", { code: "ootrr_core" }, " settings schema & menu, ",
        { code: "<data>/setting_scores.json" }
      ],
      writes: [{ code: "<data>/setting_scores.json" }]
    }
  };

  function setFilterBarHidden(hidden) {
    for (const id of ["dt-q", "dt-map", "dt-clear"]) {
      const el = byId(id);
      if (el) {
        el.hidden = !!hidden;
        if (el.style) el.style.display = hidden ? "none" : "";
      }
    }
    const gb = byId("dt-goalbar");
    if (gb && hidden && gb.style) gb.style.display = "none";
    const gp = byId("dt-goal-progress");
    if (gp && hidden) {
      gp.hidden = true;
      if (gp.style) gp.style.display = "none";
    }
  }

  const mk = (tag, props, ...kids) => {
    const e = document.createElement(tag);
    if (props) for (const [k, v] of Object.entries(props)) {
      if (k === "className") e.className = v;
      else if (k === "textContent") e.textContent = v;
      else if (v !== null && v !== undefined) e.setAttribute(k, v);
    }
    for (const c of kids) if (c !== null && c !== undefined) e.append(typeof c === "string" ? document.createTextNode(c) : c);
    return e;
  };

  function btn(text, cls, fn, title) {
    const b = mk("button", { className: cls || "dt-btn", textContent: text, title: title || "" });
    b.addEventListener("click", e => { e.stopPropagation(); fn(); });
    return b;
  }

  function isInside(node, root) {
    let cur = node;
    while (cur) {
      if (cur === root) return true;
      cur = cur.parentNode || cur.parent || null;
    }
    return false;
  }

  function helpPartsText(parts) {
    return parts.map(p => (typeof p === "string" ? p : p.code)).join("");
  }

  function renderHelpParts(parts) {
    return parts.map(p => (typeof p === "string" ? p : mk("code", { textContent: p.code })));
  }

  function renderHelp() {
    const helpBtn = byId("dt-help-btn"), pop = byId("dt-help");
    if (!helpBtn || !pop) return;
    const spec = HELP_SOURCES[D.sub] || HELP_SOURCES.kinds;
    helpBtn.title = "Sources — Reads from: " + helpPartsText(spec.reads) + "; Writes to: " + helpPartsText(spec.writes);
    if (helpBtn.classList && typeof helpBtn.classList.toggle === "function") helpBtn.classList.toggle("on", D.helpOpen);
    pop.hidden = !D.helpOpen;
    if (!D.helpOpen) {
      pop.replaceChildren();
      return;
    }
    pop.replaceChildren(
      mk("h4", { textContent: "Sources" }),
      mk("ul", {},
        mk("li", {}, mk("b", { textContent: "Reads from: " }), ...renderHelpParts(spec.reads)),
        mk("li", {}, mk("b", { textContent: "Writes to: " }), ...renderHelpParts(spec.writes))
      )
    );
  }

  async function ensureLoaded() {
    if (D.loaded || D.loading) return;
    D.loading = true;
    const status = byId("dt-status");
    if (status) status.textContent = "Loading live tables from romfs...";
    try {
      const r = await fetch("/api/tables/summary", { cache: "no-store" });
      if (!r.ok) throw new Error("HTTP " + r.status);
      D.data = await r.json();
      D.loaded = true;
      fillMaps();
      renderSources();
      render();
    } catch (e) {
      if (status) status.textContent = "Could not load tables: " + (e.message || e);
    } finally {
      D.loading = false;
    }
  }

  function renderSources() {
    const box = byId("dt-sources");
    if (!box || !D.data) return;
    const s = D.data.sources || {};
    box.replaceChildren(
      mk("span", { className: "dt-pill ok", textContent: "romfs live" }),
      ...(s.mod ? [mk("span", { className: "dt-pill mod", textContent: "mod: " + s.mod })] : []),
      s.modkit ? mk("span", { className: "dt-pill mk", textContent: "modkit goal & notes" }) : mk("span", { className: "dt-pill dim", textContent: "standalone" })
    );
  }

  function fillMaps() {
    const sel = byId("dt-map");
    if (!sel || !D.data) return;
    const maps = new Set();
    (D.data.placements || []).forEach(p => { if (p.map) maps.add(p.map); });
    (D.data.gates || []).forEach(g => { if (g.map) maps.add(g.map); });
    ((D.data.hazards && D.data.hazards.rows) || []).forEach(h => {
      if (Array.isArray(h.maps) && h.maps.length) h.maps.forEach(m => { if (m) maps.add(m); });
      else if (h.map) maps.add(h.map);
    });
    sel.replaceChildren(mk("option", { value: "", textContent: "All maps" }), ...[...maps].sort().map(m => mk("option", { value: m, textContent: m })));
    sel.value = D.map;
  }

  function cmp(a, b) {
    if (typeof a === "number" && typeof b === "number") return a - b;
    if (typeof a === "boolean" && typeof b === "boolean") return (a ? 1 : 0) - (b ? 1 : 0);
    return String(a || "").localeCompare(String(b || ""));
  }

  const WEAPONS = [
    ["sword", "Sword"], ["bomb", "Bomb"], ["boomerang", "Boomerang"], ["stick", "Stick"], ["slingshot", "Slingshot"],
    ["hammer", "Hammer"], ["dins_fire", "Din's Fire"], ["hookshot", "Hookshot"], ["shield", "Shield"], ["bow", "Bow"], ["fire_arrow", "Fire Arrow"]
  ];

  function killCell(r, w) {
    const v = r.kills && r.kills[w];
    if (v === true) return mk("span", { className: "dt-pill ok", textContent: "yes" });
    if (v === false) return mk("span", { className: "dt-pill dim", textContent: "no" });
    return mk("span", { className: "soft", textContent: "—" });
  }

  function passPool(r) {
    if (D.pool === "all") return true;
    if (D.pool === "goal") return !!r.in_goal;
    if (D.pool === "remaining") return !!r.in_goal && r.status !== "ready";
    if (D.pool === "random") return !!r.can_be_randomly_placed;
    if (D.pool === "hand") return !!r.can_be_hand_placed;
    if (D.pool === "custom") return !!r.custom;
    return true;
  }

  function passKindStatus(r) {
    if (D.status === "all") return true;
    return r.status === D.status;
  }

  function passGoal(r) {
    if (D.goal === "all") return true;
    if (D.goal === "goal" || D.goal === "kills") return !!r.in_goal;
    if (D.goal === "remaining") return !!r.in_goal && !r.can_be_swapped;
    if (D.goal === "rl_untested") return !!r.in_goal && r.room_logic_status === "untested";
    if (D.goal === "rl_blocked") return !!r.in_goal && r.room_logic_status === "blocked";
    if (D.goal === "sg_auto") return !!r.in_goal && r.spot_geometry_status === "auto_captured";
    if (D.goal === "sg_fix") return !!r.in_goal && r.spot_geometry_status === "needs_fix";
    if (D.goal === "has_alt") return Array.isArray(r.alt_pos);
    if (D.goal === "out") return !r.in_goal;
    if (D.goal === "done") return r.status === "placed" || r.status === "swapped";
    if (D.goal === "fix") return r.status === "needs fixing";
    if (D.goal === "todo") return r.status === "in scope, not yet";
    if (D.goal === "custom") return !!r.custom;
    return true;
  }

  function roomLogicPill(st) {
    if (st === "ok") return mk("span", { className: "dt-pill ok", textContent: "ok" });
    if (st === "blocked") return mk("span", { className: "dt-pill bad", textContent: "blocked" });
    if (st === "untested") return mk("span", { className: "dt-pill warn", textContent: "untested" });
    return mk("span", { className: "dt-pill dim", textContent: st || "out_of_scope" });
  }

  function spotGeometryPill(st) {
    if (st === "verified") return mk("span", { className: "dt-pill ok", textContent: "verified" });
    if (st === "needs_fix") return mk("span", { className: "dt-pill bad", textContent: "needs_fix" });
    return mk("span", { className: "dt-pill dim", textContent: st || "auto_captured" });
  }

  const GOALS = {
    placements: {
      title: "Swappable Placements Goal", key: "placements_goal", cli: "check_enemy_data.py --goals",
      stats: (g, total) => [
        "Room Logic: " + g.room_logic.ok + "/" + total + " (untested " + g.room_logic.untested + ", blocked " + g.room_logic.blocked + ")",
        "Spot Geometry: " + g.spot_geometry.verified + "/" + total + " (auto " + g.spot_geometry.auto_captured + ", needs_fix " + g.spot_geometry.needs_fix + ")",
        "Both: " + g.both_ok_and_verified + "/" + total
      ]
    },
    kinds: {
      title: "Placeable Kinds Goal", key: "kinds_goal", cli: "goal_status.py kinds --todo",
      stats: g => [...todoStats(g), "Randomly: " + g.can_be_randomly_placed, "By hand: " + g.can_be_hand_placed]
    },
    gates: { title: "Swappable Gates Goal", key: "gates_goal", cli: "goal_status.py gates --todo", stats: todoStats }
  };

  function todoStats(g) {
    return ["To do: " + g.remaining + " (needs fixing " + g.needs_fixing + ", untested " + g.untested + ")"];
  }

  function isAdded(r) {
    return r.source === "extra";
  }

  function goalSourceText() {
    const from = (D.data.sources || {}).tables || "";
    const editors = D.data.editors || "";
    const parts = [];
    if (from) parts.push("From " + from);
    if (editors && editors !== from) parts.push("Map editors read and save " + editors);
    return parts.join(" · ");
  }

  function renderGoalProgress() {
    const box = byId("dt-goal-progress");
    if (!box) return;
    if (D.sub === "hazards") {
      const hz = D.data && D.data.hazards;
      if (!hz) {
        box.hidden = true;
        if (box.style) box.style.display = "none";
        box.replaceChildren();
        return;
      }
      const total = Number(hz.total || 0);
      const ready = Number(hz.can_be_used || 0);
      const notReady = Number(hz.cannot_be_used || 0);
      const pct = total > 0 ? (ready * 100 / total) : 0;
      const fill = mk("div", { className: "dt-gp-fill" });
      if (fill.style) fill.style.width = Math.max(0, Math.min(100, pct)) + "%";
      const byKind = hz.by_kind || {};
      const kindStats = HZ_KIND_ORDER.map(k => {
        const st = byKind[k] || { total: 0, can_be_used: 0, cannot_be_used: 0 };
        return mk("span", { className: "dt-gp-stat", textContent: (HZ_KIND_LABELS[k] || k) + ": " + st.can_be_used + "/" + st.total });
      });
      box.hidden = false;
      if (box.style) box.style.display = "flex";
      box.replaceChildren(
        mk("span", { className: "dt-gp-title", textContent: "Extra Hazards Readiness: " + ready + " / " + total + " usable (" + notReady + " cannot be used)" }),
        mk("div", { className: "dt-gp-track" }, fill),
        mk("div", { className: "dt-gp-meta dt-hz-ready-bar" }, ...kindStats)
      );
      return;
    }
    const spec = GOALS[D.sub];
    const g = spec && D.data && D.data[spec.key];
    if (!g) {
      box.hidden = true;
      if (box.style) box.style.display = "none";
      box.replaceChildren();
      return;
    }
    const counted = typeof g.goal_total === "number";
    const head = [];
    if (counted) {
      const pct = Number(g.pct || 0);
      const fill = mk("div", { className: "dt-gp-fill" });
      if (fill.style) fill.style.width = Math.max(0, Math.min(100, pct)) + "%";
      head.push(
        mk("span", { className: "dt-gp-title", textContent: spec.title + ": " + g.done + " / " + g.goal_total + " (" + pct.toFixed(1) + "%)" }),
        mk("div", { className: "dt-gp-track" }, fill),
        mk("div", { className: "dt-gp-meta" }, ...spec.stats(g, g.goal_total).map(s => mk("span", { className: "dt-gp-stat", textContent: s })))
      );
    } else {
      head.push(mk("span", { className: "dt-gp-title", textContent: spec.title + ": " + (g.no_data || "no goal data") }));
    }
    box.hidden = false;
    if (box.style) box.style.display = "flex";
    box.replaceChildren(
      ...head,
      mk("span", { className: "dt-gp-cli" },
        "CLI: ", mk("code", { textContent: spec.cli }),
        " · API: ", mk("code", { textContent: "/api/tables/summary" })
      ),
      mk("div", { className: "dt-gp-src", textContent: goalSourceText() })
    );
  }

  function passGateScope(r) {
    if (D.gateScope === "all") return true;
    if (D.gateScope === "custom") return !!r.custom;
    if (D.gateScope === "vanilla") return !r.custom;
    if (D.gateScope === "held" || D.gateScope === "unused") return !gateCanUse(r);
    if (D.gateScope === "goal" || D.gateScope === "in_goal") return !!r.in_goal;
    if (D.gateScope === "out" || D.gateScope === "out_of_scope") return !r.in_goal;
    return true;
  }

  const STATUS_LABELS = { ready: "ready", needs_work: "needs work", broken: "broken", out_of_scope: "out of scope" };

  function statusPill(st) {
    const cls = st === "ready" || st === "placed" || st === "swapped" ? "ok"
      : st === "broken" ? "warn"
      : st === "needs_work" || st === "needs fixing" ? "mod"
      : st === "in scope, not yet" ? "mk" : "dim";
    return mk("span", { className: "dt-pill " + cls, textContent: STATUS_LABELS[st] || st || "-" });
  }

  function placedText(r) {
    const ways = [r.can_be_randomly_placed ? "random" : "", r.can_be_hand_placed ? "hand" : ""].filter(Boolean);
    return ways.join(" + ") || "no";
  }

  function placedPill(r) {
    const t = placedText(r);
    return mk("span", { className: "dt-pill " + (t === "no" ? "dim" : "ok"), textContent: t });
  }

  function poolOf(raw) {
    return { rando: "goal", spawnable: "goal" }[raw] || raw || "all";
  }

  function goalPill(v) {
    return mk("span", { className: "dt-pill " + (v ? "ok" : "dim"), textContent: v ? "in goal" : "out" });
  }

  function gateCanUse(r) {
    return r && (r.can_be_used !== undefined ? !!r.can_be_used : !r.held);
  }

  function gateOpensInfo(r) {
    const o = r && r.opens && typeof r.opens === "object" ? r.opens : null;
    const exits = o && Array.isArray(o.exits) ? o.exits : [];
    const locations = o && Array.isArray(o.locations) ? o.locations : [];
    const entries = o && Array.isArray(o.entries) ? o.entries : [];
    const all = [...exits, ...locations, ...entries];
    return { exits, locations, entries, all, wired: all.length > 0 };
  }

  function setSelGate(id) {
    D.selGate = id || "";
    try {
      if (typeof sessionStorage !== "undefined") {
        if (D.selGate) sessionStorage.setItem("dt.selGate", D.selGate);
        else sessionStorage.removeItem("dt.selGate");
      }
    } catch (_) {}
  }

  function openGateMap(r) {
    if (r && r.id) setSelGate(r.id);
    if (typeof window !== "undefined" && typeof window.openMapGate === "function") {
      window.openMapGate(r.map, r.id);
    } else if (typeof window !== "undefined" && window.DevTools && typeof window.DevTools.openMapActor === "function") {
      window.DevTools.openMapActor(r.map, null, "gate");
    } else if (typeof openMapActor === "function") {
      openMapActor(r.map, null, "gate");
    }
  }

  function openHazardMap(r) {
    const targetMap = (Array.isArray(r.maps) && r.maps[0]) || r.map || "";
    if (typeof window !== "undefined" && typeof window.openMapHazard === "function") {
      window.openMapHazard(targetMap, r.id);
    } else if (typeof window !== "undefined" && window.DevTools && typeof window.DevTools.openMapActor === "function") {
      window.DevTools.openMapActor(targetMap, null, { pos: r.pos });
    }
  }

  function recomputeHazardSummary() {
    if (!D.data || !D.data.hazards) return;
    const rows = D.data.hazards.rows || [];
    const byKind = {};
    for (const k of HZ_KIND_ORDER) byKind[k] = { total: 0, can_be_used: 0, cannot_be_used: 0 };
    let total = 0, usable = 0, unusable = 0;
    for (const r of rows) {
      total++;
      if (r.can_be_used) usable++;
      else unusable++;
      if (byKind[r.kind]) {
        byKind[r.kind].total++;
        if (r.can_be_used) byKind[r.kind].can_be_used++;
        else byKind[r.kind].cannot_be_used++;
      }
    }
    D.data.hazards.total = total;
    D.data.hazards.can_be_used = usable;
    D.data.hazards.cannot_be_used = unusable;
    D.data.hazards.by_kind = byKind;
  }

  async function ensureHazardRev() {
    if (D.hzRev) return D.hzRev;
    const r = await fetch("/api/hazards", { cache: "no-store" });
    if (!r.ok) throw new Error("HTTP " + r.status);
    const j = await r.json();
    D.hzRev = j.rev || "";
    return D.hzRev;
  }

  async function saveHazardReadiness(row, canBeUsed, reasonText) {
    const usable = !!canBeUsed;
    const trimmed = typeof reasonText === "string" ? reasonText.trim() : "";
    if (!usable && !trimmed) {
      D.hzErr = row.id + ": cannot_be_used_reason is required when can_be_used is false.";
      render();
      return false;
    }
    const payload = usable
      ? { can_be_used: true, cannot_be_used_reason: null }
      : { can_be_used: false, cannot_be_used_reason: trimmed };
    D.hzErr = "";
    try {
      let rev = await ensureHazardRev();
      let res = await fetch("/api/hazards/edit", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ op: "update", id: row.id, rev, record: payload })
      });
      if (res.status === 409) {
        D.hzRev = "";
        rev = await ensureHazardRev();
        res = await fetch("/api/hazards/edit", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ op: "update", id: row.id, rev, record: payload })
        });
      }
      const data = await res.json();
      if (!res.ok) throw new Error((data && data.error) || ("HTTP " + res.status));
      if (data && data.rev) D.hzRev = data.rev;
      row.can_be_used = usable;
      row.cannot_be_used_reason = usable ? null : trimmed;
      if (data && data.record) row.record = data.record;
      recomputeHazardSummary();
      render();
      return true;
    } catch (e) {
      D.hzErr = "Not saved (" + row.id + "): " + (e.message || e);
      render();
      return false;
    }
  }

  function gateDetailRow(r, colCount) {
    const o = gateOpensInfo(r);
    const canUse = gateCanUse(r);
    const kv = (label, node) => mk("div", { style: "display:flex;gap:8px;align-items:flex-start;padding:3px 0;border-bottom:1px solid rgba(255,255,255,0.06);" },
      mk("div", { style: "min-width:130px;color:#9aa4b2;font-weight:600;flex-shrink:0;", textContent: label }),
      mk("div", { style: "flex:1;min-width:0;word-break:break-word;" }, node)
    );
    const opensNode = o.wired
      ? mk("div", {},
          o.exits.length ? mk("div", {}, mk("span", { className: "dt-pill mod", textContent: "Exits" }), " ", mk("span", { textContent: o.exits.join(" · ") })) : null,
          o.locations.length ? mk("div", { style: "margin-top:3px;" }, mk("span", { className: "dt-pill ok", textContent: "Locations" }), " ", mk("span", { textContent: o.locations.join(" · ") })) : null,
          o.entries.length ? mk("div", { style: "margin-top:3px;" }, mk("span", { className: "dt-pill dim", textContent: "Entries" }), " ", mk("span", { textContent: o.entries.join(" · ") })) : null
        )
      : mk("span", { className: "dt-pill warn", textContent: "Unwired (opens is null/empty — kept out of builds)" });
    const useNode = canUse
      ? mk("span", { className: "dt-pill ok", textContent: "Yes (can_be_used: true)" })
      : mk("span", {}, mk("span", { className: "dt-pill warn", textContent: "No (can_be_used: false)" }), r.cannot_be_used_reason ? " " + r.cannot_be_used_reason : "");
    const swapNode = r.can_be_swapped
      ? mk("span", { className: "dt-pill ok", textContent: "Yes" })
      : mk("span", {}, mk("span", { className: "dt-pill dim", textContent: "No" }), r.cannot_be_swapped_reason ? " " + r.cannot_be_swapped_reason : "");
    const gIds = Array.isArray(r.guard_ids) ? r.guard_ids : [];
    const guardsNode = mk("div", {},
      mk("span", { textContent: `${r.guards || 0}` + (r.guard_kind ? ` (${r.guard_kind})` : "") }),
      gIds.length ? mk("div", { className: "soft", style: "margin-top:2px;font-family:monospace;font-size:11px;", textContent: gIds.join(", ") }) : null
    );
    const cam = r.cameras && typeof r.cameras === "object" ? r.cameras : null;
    const camParts = [];
    if (cam && cam.trigger) camParts.push("trigger");
    if (cam && cam.unlock) camParts.push("unlock");
    const pt = r.playtest && Array.isArray(r.playtest.pos) ? `[${r.playtest.pos.map(v => Number(v).toFixed(1)).join(", ")}] yaw ${Number(r.playtest.yaw || 0).toFixed(0)}°` : "default";
    const metaParts = [
      r.setting ? `setting: ${r.setting}` : "",
      r.room !== undefined && r.room !== null ? `room: ${r.room}` : "",
      r.timed ? "timed" : "",
      r.special ? `special: ${r.special}` : "",
      r.graph_key ? `graph: ${r.graph_key}` : "",
      Array.isArray(r.sources) && r.sources.length ? `sources: ${r.sources.join(", ")}` : ""
    ].filter(Boolean);
    const box = mk("div", { className: "dt-gate-detail", style: "padding:10px 14px;background:rgba(197,139,255,0.08);border-left:3px solid #c58bff;font-size:12px;" },
      kv("Opens (Logic)", opensNode),
      kv("Can be used", useNode),
      kv("Can be swapped", swapNode),
      kv("Guards", guardsNode),
      kv("Cameras / Playtest", mk("span", { textContent: `Cameras: ${camParts.length ? camParts.join(" + ") : "auto"} · Playtest spawn: ${pt}` })),
      metaParts.length ? kv("Metadata", mk("span", { className: "soft", textContent: metaParts.join(" · ") })) : null
    );
    return mk("tr", { className: "dt-detail-row" }, mk("td", { colSpan: colCount, style: "padding:0;" }, box));
  }

  function canSaveKinds() {
    return !!(D.data && D.data.sources && D.data.sources.can_save_kinds);
  }

  function curVal(r, field) {
    const e = D.edits[r.kind];
    if (e && Object.prototype.hasOwnProperty.call(e, field)) return e[field];
    if (field === "cannot_be_placed_reason") return r.reason || "";
    return r[field];
  }

  function stageEdit(kind, field, val, orig) {
    const cur = D.edits[kind] || {};
    if (val === orig) {
      delete cur[field];
      if (Object.keys(cur).length === 0) delete D.edits[kind];
      else D.edits[kind] = cur;
    } else {
      cur[field] = val;
      D.edits[kind] = cur;
    }
    D.saveMsg = "";
    D.saveErr = false;
  }

  function dirtyCount() {
    return Object.keys(D.edits).length;
  }

  async function saveKindEdits() {
    const n = dirtyCount();
    if (!n || D.saving) return;
    D.saving = true;
    D.saveMsg = "Saving...";
    D.saveErr = false;
    renderGoalStrip(D.data && D.data.kinds);
    const sent = {};
    for (const [id, fields] of Object.entries(D.edits)) {
      sent[id] = Object.assign({}, fields);
    }
    try {
      const resp = await fetch("/api/tables/kinds", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ edits: sent })
      });
      const body = await resp.json().catch(() => ({}));
      if (!resp.ok) throw new Error(body.error || body.message || ("HTTP " + resp.status));
      for (const [id, fields] of Object.entries(sent)) {
        const cur = D.edits[id];
        if (!cur) continue;
        for (const [k, v] of Object.entries(fields)) {
          if (cur[k] === v) delete cur[k];
        }
        if (Object.keys(cur).length === 0) delete D.edits[id];
      }
      D.saveMsg = "Saved " + (body.saved || 0) + " kind(s) to enemy_kinds.json";
      D.saveErr = false;
      const r2 = await fetch("/api/tables/summary", { cache: "no-store" });
      if (r2.ok) D.data = await r2.json();
    } catch (e) {
      D.saveMsg = "Save failed: " + (e.message || e);
      D.saveErr = true;
    } finally {
      D.saving = false;
      render();
    }
  }

  function editInvisCell(r) {
    const val = curVal(r, "can_be_invisible");
    if (!canSaveKinds() || !r.in_json) {
      if (val === true) return mk("span", { className: "dt-pill ok", textContent: "yes" });
      if (val === false) return mk("span", { className: "dt-pill dim", textContent: "no" });
      return mk("span", { className: "soft", textContent: "—" });
    }
    const cb = mk("input", { type: "checkbox" });
    cb.checked = val === true;
    cb.addEventListener("click", e => { e.stopPropagation(); });
    cb.addEventListener("change", e => {
      e.stopPropagation();
      const next = !!cb.checked;
      stageEdit(r.kind, "can_be_invisible", next, r.can_be_invisible);
      if (next) {
        stageEdit(r.kind, "cannot_be_invisible_reason", "", r.cannot_be_invisible_reason || "");
      } else if (!String(curVal(r, "cannot_be_invisible_reason") || "").trim()) {
        stageEdit(r.kind, "cannot_be_invisible_reason", "playability", r.cannot_be_invisible_reason || "");
      }
      render();
    });
    return cb;
  }

  function editTextCell(r, field, orig, placeholder, widthPx) {
    const val = String(curVal(r, field) || "");
    if (!canSaveKinds() || !r.in_json) return val;
    const inp = mk("input", { type: "text", value: val, placeholder: placeholder || "" });
    inp.style.width = (widthPx || 180) + "px";
    inp.style.fontSize = "12px";
    inp.style.padding = "2px 5px";
    inp.style.background = "var(--bg, #151820)";
    inp.style.color = "inherit";
    inp.style.border = "1px solid var(--line, #2a3140)";
    inp.style.borderRadius = "4px";
    inp.addEventListener("click", e => { e.stopPropagation(); });
    inp.addEventListener("input", () => {
      stageEdit(r.kind, field, inp.value, orig);
      renderGoalStrip(D.data && D.data.kinds);
    });
    return inp;
  }

  function editRankCell(r) {
    const val = curVal(r, "rank");
    const s = val ? String(val) : "";
    if (!canSaveKinds() || !r.in_json) return s;
    const inp = mk("input", { type: "number", min: "1", max: "10", value: s });
    inp.style.width = "48px";
    inp.style.fontSize = "12px";
    inp.style.padding = "2px 4px";
    inp.style.background = "var(--bg, #151820)";
    inp.style.color = "inherit";
    inp.style.border = "1px solid var(--line, #2a3140)";
    inp.style.borderRadius = "4px";
    inp.addEventListener("click", e => { e.stopPropagation(); });
    inp.addEventListener("change", () => {
      const raw = inp.value.trim();
      const next = raw === "" ? null : Math.max(1, Math.min(10, parseInt(raw, 10) || 1));
      inp.value = next === null ? "" : String(next);
      stageEdit(r.kind, "rank", next, r.rank || null);
      renderGoalStrip(D.data && D.data.kinds);
    });
    return inp;
  }

  function noteCell(r) {
    const placedWhy = String(curVal(r, "cannot_be_placed_reason") || "").trim();
    const invis = curVal(r, "can_be_invisible");
    const invisWhy = String(curVal(r, "cannot_be_invisible_reason") || "").trim();
    const lines = [];
    if (placedWhy) lines.push("cannot be placed because: " + placedWhy);
    if (invis === false && invisWhy) lines.push("cannot be invisible because: " + invisWhy);
    if (!lines.length) return mk("span", { className: "soft", textContent: "—" });
    return mk("div", {}, ...lines.map(t => mk("div", { textContent: t })));
  }

  function fmtDetailVal(v) {
    if (v === null || v === undefined) return "null";
    if (typeof v === "boolean" || typeof v === "number" || typeof v === "string") return String(v);
    if (Array.isArray(v)) return v.length ? v.map(x => typeof x === "object" ? JSON.stringify(x) : String(x)).join(", ") : "[]";
    return JSON.stringify(v);
  }

  function renderKindDetail(base) {
    if (D.sub !== "kinds" || !D.selectedKind || !base) return null;
    const r = base.find(x => x.kind === D.selectedKind);
    if (!r) return null;
    const panel = mk("div", { className: "dt-kind-detail" });
    panel.style.margin = "8px 0 12px 0";
    panel.style.padding = "12px 14px";
    panel.style.background = "var(--panel, #1b202b)";
    panel.style.border = "1px solid var(--line, #2f384a)";
    panel.style.borderRadius = "8px";
    const hdr = mk("div", { className: "dt-acts" },
      mk("strong", { textContent: r.name + " (" + r.kind + ")" }),
      poolPill(r),
      statusPill(r.status),
      btn("Pack / AI", "dt-btn hot", () => window.DevTools.openGraphKind(r.kind), "Open actor pack & Blueprint AI graphs"),
      btn("Placements (" + (r.placements || 0) + ")", "dt-btn", () => window.DevTools.openData("placements", r.kind), "Filter Enemy Placements"),
      btn("Close", "dt-btn", () => { D.selectedKind = null; render(); }, "Close details")
    );
    hdr.style.marginBottom = "10px";
    hdr.style.display = "flex";
    hdr.style.flexWrap = "wrap";
    hdr.style.alignItems = "center";
    hdr.style.gap = "8px";

    const editRow = mk("div", {});
    editRow.style.display = "flex";
    editRow.style.flexWrap = "wrap";
    editRow.style.alignItems = "center";
    editRow.style.gap = "12px";
    editRow.style.marginBottom = "10px";
    editRow.style.padding = "8px 10px";
    editRow.style.background = "var(--bg, #131720)";
    editRow.style.borderRadius = "6px";
    editRow.append(
      mk("label", {}, "Can be invisible: ", editInvisCell(r)),
      mk("label", {}, "Cannot be invisible reason: ", editTextCell(r, "cannot_be_invisible_reason", r.cannot_be_invisible_reason || "", "reason if unchecked", 240)),
      mk("label", {}, "Rank: ", editRankCell(r)),
      mk("label", {}, "Cannot be placed reason: ", editTextCell(r, "cannot_be_placed_reason", r.reason || "", "placement note", 240))
    );

    const rec = (r.record && typeof r.record === "object") ? r.record : {};
    const grid = mk("div", {});
    grid.style.display = "grid";
    grid.style.gridTemplateColumns = "repeat(auto-fill, minmax(260px, 1fr))";
    grid.style.gap = "4px 16px";
    grid.style.fontSize = "12px";
    const keys = Object.keys(rec);
    const items = keys.map(k => {
      const val = (D.edits[r.kind] && Object.prototype.hasOwnProperty.call(D.edits[r.kind], k)) ? D.edits[r.kind][k] : rec[k];
      return mk("div", {}, mk("span", { className: "soft", textContent: k + ": " }), mk("span", { textContent: fmtDetailVal(val) }));
    });
    items.push(mk("div", {}, mk("span", { className: "soft", textContent: "placements (romfs): " }), mk("span", { textContent: String(r.placements || 0) })));
    items.push(mk("div", {}, mk("span", { className: "soft", textContent: "maps (romfs): " }), mk("span", { textContent: String(r.maps || 0) })));
    grid.append(...items);
    panel.append(hdr, editRow, grid);
    return panel;
  }

  function tableSpec() {
    const q = D.q.trim().toLowerCase(), mp = D.map;
    if (D.sub === "kinds") {
      const base = D.data.kinds || [];
      let rows = base.filter(r => passPool(r) && passKindStatus(r) && (!D.invisOnly || curVal(r, "can_be_invisible") === true) && (!q || (r.kind + " " + r.name + " " + r.family + " " + r.base + " " + r.status + " " + (STATUS_LABELS[r.status] || "") + " " + (placedText(r) === "no" ? "" : placedText(r)) + " " + (r.can_guard === false ? "no guard " + (r.cannot_guard_reason || "") : "can guard") + " " + r.reason + " " + (r.cannot_be_invisible_reason || "") + " " + (r.can_kill || "") + " " + (r.pairs || "")).toLowerCase().includes(q)));
      if (D.kills) {
        return {
          base,
          cols: [
            { k: "name", l: "Name" },
            { k: "kind", l: "Actor Kind" },
            ...WEAPONS.map(([w, lbl]) => ({ k: "k_" + w, l: lbl, sortVal: r => { const v = r.kills && r.kills[w]; return v === true ? 2 : v === false ? 1 : 0; }, fmt: r => killCell(r, w) })),
            { k: "pairs", l: "Pairs" },
            { k: "can_kill", l: "can_kill", fmt: r => r.can_kill ? mk("span", { textContent: r.can_kill }) : mk("span", { className: "dt-pill warn", textContent: "no can_kill" }) },
            { k: "_act", l: "Open in", nosort: true, fmt: r => mk("div", { className: "dt-acts" },
              btn("Pack / AI", "dt-btn hot", () => window.DevTools.openGraphKind(r.kind), "Open actor pack & Blueprint AI graphs"),
              btn("Placements", "dt-btn", () => window.DevTools.openData("placements", r.kind), "Filter Enemy Placements to this enemy kind")
            ) }
          ],
          rows
        };
      }
      return {
        base,
        cols: [
          { k: "name", l: "Name" },
          { k: "kind", l: "Actor Kind" },
          { k: "in_goal", l: "Goal", fmt: r => goalPill(r.in_goal) },
          { k: "placed", l: "Placeable", sortVal: placedText, fmt: placedPill },
          { k: "can_guard", l: "Guard", sortVal: r => r.can_guard === false ? "no: " + (r.cannot_guard_reason || "") : "yes", fmt: r => r.can_guard === false
            ? mk("span", { className: "dt-pill warn", textContent: "no" + (r.cannot_guard_reason ? " (" + r.cannot_guard_reason + ")" : ""), title: r.cannot_guard_reason || "Cannot guard gates" })
            : mk("span", { className: "dt-pill ok", textContent: "yes" }) },
          { k: "status", l: "Status", fmt: r => statusPill(r.status) },
          { k: "custom", l: "Source", fmt: r => mk("span", { className: "dt-pill " + (r.custom ? "mod" : "dim"), textContent: r.custom ? "custom" : "vanilla" }) },
          { k: "family", l: "Family" },
          { k: "rank", l: "Rank", fmt: editRankCell },
          { k: "can_be_invisible", l: "Invisible", sortVal: r => curVal(r, "can_be_invisible") === true ? 2 : curVal(r, "can_be_invisible") === false ? 1 : 0, fmt: editInvisCell },
          { k: "cannot_be_invisible_reason", l: "Cannot Be Invisible Reason", fmt: r => editTextCell(r, "cannot_be_invisible_reason", r.cannot_be_invisible_reason || "", "reason if unchecked", 210) },
          { k: "placements", l: "Count" },
          { k: "reason", l: "Note", fmt: noteCell },
          { k: "_act", l: "Open in", nosort: true, fmt: r => mk("div", { className: "dt-acts" },
            btn("Pack / AI", "dt-btn hot", () => window.DevTools.openGraphKind(r.kind), "Open actor pack & Blueprint AI graphs"),
            btn("Placements", "dt-btn", () => window.DevTools.openData("placements", r.kind), "Filter Enemy Placements to this enemy kind")
          ) }
        ],
        rows
      };
    }
    if (D.sub === "placements") {
      const base = D.data.placements || [];
      let rows = base.filter(r => passGoal(r) && (!mp || r.map === mp) && (!q || (r.kind + " " + r.map + " " + r.hash + " " + (r.id || "") + " " + r.scope + " " + (isAdded(r) ? "added" : "") + " " + r.status + " " + (r.room_logic_status || "") + " " + (r.spot_geometry_status || "") + " " + r.reason + " " + (r.groups || []).join(" ")).toLowerCase().includes(q)));
      return {
        base,
        cols: [
          { k: "kind", l: "Enemy Kind" },
          { k: "map", l: "Map" },
          { k: "in_goal", l: "Goal", fmt: r => goalPill(r.in_goal) },
          { k: "room_logic_status", l: "Room Logic", fmt: r => roomLogicPill(r.room_logic_status) },
          { k: "spot_geometry_status", l: "Spot Geometry", fmt: r => spotGeometryPill(r.spot_geometry_status) },
          { k: "scope", l: "Scope", fmt: r => mk("div", {},
            mk("span", { className: "dt-pill dim", textContent: r.scope || "enemy" }),
            ...(isAdded(r) ? [" ", mk("span", { className: "dt-pill mod", textContent: "added", title: "OOTRR adds this enemy: it is not in the game files. " + (r.id || "") })] : [])
          ) },
          { k: "pos", l: "Position", fmt: r => (r.pos || []).map(v => Number(v).toFixed(1)).join(", ") },
          { k: "alt_pos", l: "Alt Placement", sortVal: r => Array.isArray(r.alt_pos) ? 1 : 0, fmt: r => Array.isArray(r.alt_pos)
            ? btn(r.alt_pos.map(v => Number(v).toFixed(1)).join(", "), "dt-btn", () => window.DevTools.openMapActor(r.map, r.hash, { pos: r.alt_pos }), "Focus alt_spot on the 3D Map")
            : mk("span", { className: "soft", textContent: "—" }) },
          { k: "can_fit", l: "Can Fit", sortVal: r => typeof r.can_fit === "number" ? r.can_fit : -1, fmt: r => typeof r.can_fit === "number"
            ? mk("span", { textContent: String(r.can_fit), title: (r.can_fit_kinds || []).length ? r.can_fit_kinds.join("\n") : "None" })
            : mk("span", { className: "soft", textContent: "—" }) },
          { k: "reason", l: "Note" },
          { k: "_act", l: "Open in", nosort: true, fmt: r => {
            const g0 = (r.groups || [])[0];
            return mk("div", { className: "dt-acts" },
              btn("Map", "dt-btn hot", () => window.DevTools.openMapActor(r.map, r.hash, { pos: r.pos }), "Focus this enemy on the 3D Map"),
              g0 ? btn("Graph", "dt-btn", () => window.DevTools.openGraph(g0, { actorHash: r.hash }), "Open its AiGroup in Graph") : null,
              btn("Pack", "dt-btn", () => window.DevTools.openGraphKind(r.kind), "Open enemy Pack & AI graphs")
            );
          } }
        ],
        rows
      };
    }
    if (D.sub === "gates") {
      const base = D.data.gates || [];
      let rows = base.filter(r => passGateScope(r) && (!mp || r.map === mp) && (!q || (
        (r.id || "") + " " + (r.name || "") + " " + (r.map || "") + " "
        + (r.custom ? "custom" : "vanilla") + " " + (!gateCanUse(r) ? "not used unused held " + (r.cannot_be_used_reason || "") : "can be used") + " "
        + gateOpensInfo(r).all.join(" ") + " " + (gateOpensInfo(r).wired ? "" : "unwired") + " "
        + (r.status || "") + " " + (r.reason || "") + " "
        + (r.sources || []).join(" ") + " " + (r.graph_key || "")
      ).toLowerCase().includes(q)));
      return {
        base,
        cols: [
          { k: "id", l: "Gate (ID / Name)", sortVal: r => String(r.id || r.name || ""), fmt: r => r.name
            ? mk("div", {}, mk("div", { textContent: r.id || "" }), mk("div", { className: "soft", textContent: r.name }))
            : mk("span", { textContent: r.id || "" }) },
          { k: "map", l: "Map" },
          { k: "type", l: "Type", sortVal: r => (r.custom ? 2 : 0) + (!gateCanUse(r) ? 1 : 0), fmt: r => mk("div", { className: "dt-acts" },
            mk("span", { className: "dt-pill " + (r.custom ? "mod" : "dim"), textContent: r.custom ? "Custom" : "Vanilla" }),
            !gateCanUse(r) ? mk("span", { className: "dt-pill warn", textContent: "Not used", title: r.cannot_be_used_reason || "can_be_used: false" }) : null
          ) },
          { k: "opens", l: "Opens", sortVal: r => gateOpensInfo(r).all.join(", "), fmt: r => {
            const o = gateOpensInfo(r);
            if (!o.wired) return mk("span", { className: "dt-pill warn", textContent: "Unwired", title: "opens is null/empty — kept out of builds until wired" });
            const shown = o.all.slice(0, 2).join(" · ") + (o.all.length > 2 ? ` (+${o.all.length - 2})` : "");
            return mk("span", { textContent: shown, title: o.all.join("\n") });
          } },
          { k: "guards", l: "Guards", sortVal: r => Number(r.guards) || 0, fmt: r => String(r.guards !== undefined && r.guards !== null ? r.guards : 0) },
          { k: "walls", l: "Walls / Zone", sortVal: r => (Number(r.walls) || 0) * 2 + (r.has_zone ? 1 : 0), fmt: r => {
            const w = Number(r.walls) || 0;
            if (!w && !r.has_zone) return mk("span", { className: "soft", textContent: "—" });
            const parts = [];
            if (w) parts.push(w + (w === 1 ? " wall" : " walls"));
            if (r.has_zone) parts.push("zone");
            return mk("span", { textContent: parts.join(" · ") });
          } },
          { k: "status", l: "Status", fmt: r => r.reason
            ? mk("div", {}, statusPill(r.status), " ", mk("span", { className: "soft", textContent: r.reason }))
            : statusPill(r.status) },
          { k: "_act", l: "Open in", nosort: true, fmt: r => mk("div", { className: "dt-acts" },
            btn("Map", "dt-btn hot", () => openGateMap(r), "Focus this gate on the 3D Map"),
            (!r.custom && r.graph_key) ? btn("Graph", "dt-btn", () => window.DevTools && window.DevTools.openGraph && window.DevTools.openGraph(r.graph_key, {}), "Open AiGroup in Graph") : null
          ) }
        ],
        rows
      };
    }
    if (D.sub === "hazards") {
      const hz = D.data.hazards || {};
      const base = hz.rows || [];
      const rows = (typeof window !== "undefined" && window.HazardEditor && typeof window.HazardEditor.hzFilterRows === "function")
        ? window.HazardEditor.hzFilterRows(base, { kind: D.hzKind, map: mp, ready: D.hzReady, q: D.q })
        : base.filter(r => {
            if (D.hzKind !== "all" && r.kind !== D.hzKind) return false;
            if (mp) {
              const maps = Array.isArray(r.maps) && r.maps.length ? r.maps : (r.map ? [r.map] : []);
              if (!maps.includes(mp) && r.map !== mp) return false;
            }
            if (D.hzReady === "usable" && !r.can_be_used) return false;
            if (D.hzReady === "unusable" && r.can_be_used) return false;
            if (q) {
              const hay = ((r.id || "") + " " + (r.kind || "") + " " + (HZ_KIND_LABELS[r.kind] || "") + " " + (r.map || "") + " " + (r.note || "") + " " + (r.cannot_be_used_reason || "") + " " + (r.summary || "")).toLowerCase();
              if (!hay.includes(q)) return false;
            }
            return true;
          });
      return {
        base,
        cols: [
          { k: "id", l: "ID", sortVal: r => String(r.id || ""), fmt: r => r.note
            ? mk("div", {}, mk("div", { textContent: r.id || "" }), mk("div", { className: "soft", textContent: r.note }))
            : mk("span", { textContent: r.id || "" }) },
          { k: "kind", l: "Kind", fmt: r => mk("span", { className: "dt-pill mod", textContent: HZ_KIND_LABELS[r.kind] || r.kind || "" }) },
          { k: "map", l: "Map / Room", sortVal: r => String(r.map || ""), fmt: r => {
            const kids = [mk("span", { textContent: r.map || "" })];
            if (r.room !== null && r.room !== undefined) kids.push(" ", mk("span", { className: "dt-pill dim", textContent: "Room " + r.room }));
            return mk("div", {}, ...kids);
          } },
          { k: "summary", l: "Geometry / Tuning" },
          { k: "can_be_used", l: "Usable", sortVal: r => r.can_be_used ? 1 : 0, fmt: r => {
            const cb = mk("input", { type: "checkbox", className: "dt-hz-can" });
            cb.checked = !!r.can_be_used;
            cb.addEventListener("change", () => {
              if (cb.checked) {
                saveHazardReadiness(r, true, null);
              } else {
                const reason = (r.cannot_be_used_reason || "").trim() || "needs work";
                saveHazardReadiness(r, false, reason).then(ok => {
                  if (!ok) return;
                  const host = byId("dt-table");
                  const inputs = host ? host.querySelectorAll(".dt-hz-reason") : [];
                  for (const el of inputs) {
                    if ((el.dataset && el.dataset.hzId === r.id) || (typeof el.getAttribute === "function" && el.getAttribute("data-hz-id") === r.id)) {
                      if (typeof el.focus === "function") el.focus();
                      if (typeof el.select === "function") el.select();
                      break;
                    }
                  }
                });
              }
            });
            return cb;
          } },
          { k: "cannot_be_used_reason", l: "Cannot Be Used Reason", sortVal: r => String(r.cannot_be_used_reason || ""), fmt: r => {
            const inp = mk("input", { type: "text", className: "dt-hz-reason", "data-hz-id": r.id, placeholder: r.can_be_used ? "(cleared when usable)" : "Required reason..." });
            inp.value = r.cannot_be_used_reason || "";
            let saving = false;
            const commit = () => {
              if (saving) return;
              const txt = inp.value.trim();
              const prev = (r.cannot_be_used_reason || "").trim();
              if (!txt) {
                if (!r.can_be_used) {
                  inp.value = prev || "needs work";
                  D.hzErr = r.id + ": cannot_be_used_reason cannot be empty when unusable.";
                  render();
                }
                return;
              }
              if (!r.can_be_used && txt === prev) return;
              saving = true;
              saveHazardReadiness(r, false, txt).finally(() => { saving = false; });
            };
            inp.addEventListener("change", commit);
            inp.addEventListener("blur", commit);
            inp.addEventListener("keydown", e => { if (e && e.key === "Enter") commit(); });
            return inp;
          } },
          { k: "_act", l: "Open in", nosort: true, fmt: r => mk("div", { className: "dt-acts" },
            btn("Open in Map", "dt-btn hot", () => openHazardMap(r), "Open in Map -> Hazards mode centered on this hazard")
          ) }
        ],
        rows
      };
    }
    return { base: null, cols: [], rows: [] };
  }

  function renderGoalStrip(base) {
    const box = byId("dt-goalbar");
    if (!box) return;
    if (!base) { box.style.display = "none"; return; }
    box.style.display = "flex";
    if (D.sub === "kinds") {
      const byStatus = base.filter(passKindStatus);
      const byPool = base.filter(passPool);
      const cGoal = byStatus.filter(r => r.in_goal).length;
      const cLeft = byStatus.filter(r => r.in_goal && r.status !== "ready").length;
      const cRandom = byStatus.filter(r => r.can_be_randomly_placed).length;
      const cHand = byStatus.filter(r => r.can_be_hand_placed).length;
      const cCust = byStatus.filter(r => r.custom).length;
      const poolChips = [
        ["all", "All (" + byStatus.length + ")"],
        ["goal", "In Goal (" + cGoal + ")"],
        ["remaining", "Remaining (" + cLeft + ")"],
        ["random", "Randomly Placed (" + cRandom + ")"],
        ["hand", "Hand Placed (" + cHand + ")"]
      ];
      if (base.some(r => r.custom) || D.pool === "custom") poolChips.push(["custom", "Custom (" + cCust + ")"]);
      const cReady = byPool.filter(r => r.status === "ready").length;
      const cWork = byPool.filter(r => r.status === "needs_work").length;
      const cBroken = byPool.filter(r => r.status === "broken").length;
      const cOut = byPool.filter(r => r.status === "out_of_scope").length;
      const statusChips = [
        ["all", "All (" + byPool.length + ")"],
        ["ready", "Ready (" + cReady + ")"],
        ["needs_work", "Needs Work (" + cWork + ")"],
        ["broken", "Broken (" + cBroken + ")"],
        ["out_of_scope", "Out of Scope (" + cOut + ")"]
      ];
      const nodes = [
        mk("span", { className: "dt-lbl", textContent: "Show" }),
        ...poolChips.map(([k, label]) => {
          const b = mk("button", { className: "dt-chip" + (D.pool === k ? " on" : ""), textContent: label });
          b.addEventListener("click", () => { D.pool = k; render(); syncHash(true); });
          return b;
        }),
        mk("span", { className: "dt-sep" }),
        mk("span", { className: "dt-lbl", textContent: "Status" }),
        ...statusChips.map(([k, label]) => {
          const b = mk("button", { className: "dt-chip" + (D.status === k ? " on" : ""), textContent: label });
          b.addEventListener("click", () => { D.status = k; render(); syncHash(true); });
          return b;
        }),
        mk("span", { className: "dt-sep" })
      ];
      const kb = mk("button", { className: "dt-chip" + (D.kills ? " on" : ""), textContent: "Kill Tracker" });
      kb.addEventListener("click", () => {
        D.kills = !D.kills;
        if (D.kills && D.pool === "all") D.pool = "goal";
        render();
        syncHash(true);
      });
      nodes.push(kb);
      const cInvis = base.filter(r => curVal(r, "can_be_invisible") === true).length;
      const ib = mk("button", { className: "dt-chip" + (D.invisOnly ? " on" : ""), textContent: "Can Be Invisible (" + cInvis + ")" });
      ib.addEventListener("click", () => { D.invisOnly = !D.invisOnly; render(); });
      nodes.push(ib);
      if (canSaveKinds()) {
        const dc = dirtyCount();
        nodes.push(mk("span", { className: "dt-sep" }));
        const sb = mk("button", { className: "dt-btn" + (dc > 0 ? " hot" : ""), textContent: D.saving ? "Saving..." : ("Save JSON" + (dc > 0 ? " (" + dc + ")" : "")) });
        sb.disabled = dc === 0 || D.saving;
        sb.addEventListener("click", saveKindEdits);
        nodes.push(sb);
        if (dc > 0 && !D.saving) {
          const db = mk("button", { className: "dt-btn", textContent: "Discard" });
          db.addEventListener("click", () => { D.edits = {}; D.saveMsg = ""; D.saveErr = false; render(); });
          nodes.push(db);
        }
        if (D.saveMsg) {
          nodes.push(mk("span", { className: "dt-pill " + (D.saveErr ? "warn" : "ok"), textContent: D.saveMsg }));
        }
      }
      box.replaceChildren(...nodes);
      return;
    }
    if (D.sub === "gates") {
      const cCustom = base.filter(r => r.custom).length;
      const cVanilla = base.length - cCustom;
      const cHeld = base.filter(r => !gateCanUse(r)).length;
      const cGoal = base.filter(r => r.in_goal).length;
      const cOut = base.length - cGoal;
      const chips = [
        ["all", "All (" + base.length + ")"],
        ["custom", "Custom (" + cCustom + ")"],
        ["vanilla", "Vanilla (" + cVanilla + ")"],
        ["unused", "Not used (" + cHeld + ")"],
        ["goal", "In Goal (" + cGoal + ")"],
        ["out", "Out of Scope (" + cOut + ")"]
      ];
      box.replaceChildren(
        mk("span", { className: "dt-lbl", textContent: "Scope" }),
        ...chips.map(([k, label]) => {
          const b = mk("button", { className: "dt-chip" + (D.gateScope === k ? " on" : ""), textContent: label });
          b.addEventListener("click", () => { D.gateScope = k; render(); syncHash(true); });
          return b;
        })
      );
      return;
    }
    if (D.sub === "hazards") {
      const cUsable = base.filter(r => r.can_be_used).length;
      const cUnusable = base.length - cUsable;
      const kindSel = mk("select", { id: "dt-hz-kind", "aria-label": "Filter by hazard kind" },
        mk("option", { value: "all", textContent: "All kinds" }),
        ...HZ_KIND_ORDER.map(k => mk("option", { value: k, textContent: HZ_KIND_LABELS[k] || k }))
      );
      kindSel.value = D.hzKind;
      kindSel.addEventListener("change", () => { D.hzKind = kindSel.value; render(); syncHash(true); });
      const readyChips = [
        ["all", "All (" + base.length + ")"],
        ["usable", "Usable (" + cUsable + ")"],
        ["unusable", "Cannot be used (" + cUnusable + ")"]
      ];
      const nodes = [
        mk("span", { className: "dt-lbl", textContent: "Kind" }),
        kindSel,
        mk("span", { className: "dt-sep" }),
        mk("span", { className: "dt-lbl", textContent: "Readiness" }),
        ...readyChips.map(([k, label]) => {
          const b = mk("button", { className: "dt-chip" + (D.hzReady === k ? " on" : ""), textContent: label });
          b.addEventListener("click", () => { D.hzReady = k; render(); syncHash(true); });
          return b;
        })
      ];
      if (D.hzErr) nodes.push(mk("span", { className: "dt-hz-err", textContent: D.hzErr }));
      box.replaceChildren(...nodes);
      return;
    }
    const inGoalRows = base.filter(r => r.in_goal);
    const cGoal = inGoalRows.length;
    const cRem = inGoalRows.filter(r => !r.can_be_swapped).length;
    const cRlUntested = inGoalRows.filter(r => r.room_logic_status === "untested").length;
    const cRlBlocked = inGoalRows.filter(r => r.room_logic_status === "blocked").length;
    const cSgAuto = inGoalRows.filter(r => r.spot_geometry_status === "auto_captured").length;
    const cSgFix = inGoalRows.filter(r => r.spot_geometry_status === "needs_fix").length;
    const cHasAlt = base.filter(r => Array.isArray(r.alt_pos)).length;
    const cOut = base.length - cGoal;
    const chipBtn = ([k, label]) => {
      const b = mk("button", { className: "dt-chip" + (D.goal === k ? " on" : ""), textContent: label });
      b.addEventListener("click", () => { D.goal = k; render(); syncHash(true); });
      return b;
    };
    box.replaceChildren(
      mk("span", { className: "dt-lbl", textContent: "Goal" }),
      chipBtn(["goal", "In Goal (" + cGoal + ")"]),
      chipBtn(["remaining", "Remaining (" + cRem + ")"]),
      mk("span", { className: "dt-sep" }),
      mk("span", { className: "dt-lbl", textContent: "Room Logic" }),
      chipBtn(["rl_untested", "Untested (" + cRlUntested + ")"]),
      chipBtn(["rl_blocked", "Blocked (" + cRlBlocked + ")"]),
      mk("span", { className: "dt-sep" }),
      mk("span", { className: "dt-lbl", textContent: "Spot Geometry" }),
      chipBtn(["sg_auto", "Auto (" + cSgAuto + ")"]),
      chipBtn(["sg_fix", "Needs Fix (" + cSgFix + ")"]),
      mk("span", { className: "dt-sep" }),
      chipBtn(["has_alt", "Has Alt (" + cHasAlt + ")"]),
      chipBtn(["out", "Out of Scope (" + cOut + ")"]),
      chipBtn(["all", "All (" + base.length + ")"])
    );
  }

  function render() {
    const wrap = byId("dt-table"), status = byId("dt-status"), scoresPanel = byId("panel-scores");
    if (!wrap) return;
    document.querySelectorAll("#dt-subtabs button").forEach(b => b.classList.toggle("on", b.dataset.sub === D.sub));
    const isDiff = D.sub === DIFF_SUB;
    const isUi = D.sub === UI_SUB;
    setFilterBarHidden(isDiff || isUi);
    renderHelp();
    if (isUi) {
      if (status) status.textContent = "";
      if (wrap.style) wrap.style.display = "none";
      if (scoresPanel && scoresPanel.style) scoresPanel.style.display = "flex";
      if (typeof window !== "undefined" && window.ScoreFrame && typeof window.ScoreFrame.open === "function") {
        return window.ScoreFrame.open();
      }
      return null;
    }
    if (scoresPanel && scoresPanel.style) scoresPanel.style.display = "none";
    if (wrap.style) wrap.style.display = "";
    if (isDiff) {
      if (status) status.textContent = "";
      if (typeof window !== "undefined" && window.DifficultyTab && window.DifficultyTab.render) {
        return window.DifficultyTab.render(wrap);
      }
      return null;
    }
    if (!D.data) return;
    const spec = tableSpec();
    renderGoalProgress();
    renderGoalStrip(spec.base);
    let rows = spec.rows.slice();
    if (D.sort) {
      const col = spec.cols.find(c => c.k === D.sort);
      const val = col && col.sortVal ? col.sortVal : r => r[D.sort];
      rows.sort((a, b) => (D.asc ? 1 : -1) * cmp(val(a), val(b)));
    }
    const shown = rows.slice(0, 400);
    const units = { kinds: ["kind", "kinds"], placements: ["placement", "placements"], gates: ["gate", "gates"], hazards: ["hazard", "hazards"] };
    const pair = units[D.sub] || ["row", "rows"];
    const unit = shown.length === 1 && rows.length === 1 ? pair[0] : pair[1];
    if (status) status.textContent = shown.length + (rows.length > shown.length ? " of " + rows.length : "") + " " + unit;
    const thead = mk("thead", {}, mk("tr", {}, ...spec.cols.map(c => {
      const th = mk("th", { textContent: c.l + (D.sort === c.k ? (D.asc ? " ▲" : " ▼") : "") });
      if (!c.nosort) { th.className = "sortable"; th.addEventListener("click", () => { if (D.sort === c.k) D.asc = !D.asc; else { D.sort = c.k; D.asc = true; } render(); syncHash(false); }); }
      return th;
    })));
    const bodyRows = [];
    let selTr = null;
    for (const r of shown) {
      const isGate = D.sub === "gates";
      const isSel = isGate && !!D.selGate && r.id === D.selGate;
      const tr = mk("tr", {
        className: isSel ? "dt-row-sel" : "",
        style: isGate ? ("cursor:pointer;" + (isSel ? "background:rgba(197,139,255,0.22);outline:1px solid #c58bff;" : "")) : ""
      }, ...spec.cols.map(c => {
        const val = c.fmt ? c.fmt(r) : (r[c.k] === undefined || r[c.k] === null ? "" : String(r[c.k]));
        return mk("td", {}, val);
      }));
      if (isGate) {
        tr.dataset.gateId = r.id || "";
        tr.addEventListener("click", ev => {
          if (ev.target && ev.target.closest && ev.target.closest("button,a,input,select")) return;
          setSelGate(D.selGate === r.id ? "" : r.id);
          render();
          syncHash(false);
        });
      } else if (D.sub === "kinds") {
        tr.style.cursor = "pointer";
        if (D.selectedKind === r.kind) tr.style.background = "rgba(90, 150, 255, 0.14)";
        tr.addEventListener("click", () => {
          D.selectedKind = D.selectedKind === r.kind ? null : r.kind;
          render();
        });
      }
      bodyRows.push(tr);
      if (isSel) {
        selTr = tr;
        bodyRows.push(gateDetailRow(r, spec.cols.length));
      }
    }
    const tbody = mk("tbody", {}, ...bodyRows);
    const detail = renderKindDetail(spec.base);
    if (detail) wrap.replaceChildren(detail, mk("table", { className: "dt-grid" }, thead, tbody));
    else wrap.replaceChildren(mk("table", { className: "dt-grid" }, thead, tbody));
    if (selTr && typeof selTr.scrollIntoView === "function") {
      try { selTr.scrollIntoView({ block: "nearest" }); } catch (_) {}
    }
  }

  function syncHash(push) {
    if (window.DevTools && window.DevTools.currentTab() === "data") window.DevTools.syncHash(!!push);
  }

  function getHashParams() {
    const p = new URLSearchParams();
    if (D.sub && D.sub !== "kinds") p.set("sub", D.sub);
    if (D.sub === DIFF_SUB || D.sub === UI_SUB) return p.toString();
    if (D.sub === "kinds") {
      if (D.pool && D.pool !== "all") p.set("pool", D.pool);
      if (D.status && D.status !== "all") p.set("status", D.status);
      if (D.kills) p.set("kills", "1");
    } else if (D.sub === "gates") {
      if (D.gateScope && D.gateScope !== "all") p.set("scope", D.gateScope);
      if (D.selGate) p.set("sel", D.selGate);
    } else if (D.sub === "hazards") {
      if (D.hzKind && D.hzKind !== "all") p.set("kind", D.hzKind);
      if (D.hzReady && D.hzReady !== "all") p.set("ready", D.hzReady);
    } else if (D.sub === "placements") {
      if (D.goal && D.goal !== "goal") p.set("goal", D.goal);
    } else if (D.goal && D.goal !== "all") {
      p.set("goal", D.goal);
    }
    if (D.q) p.set("q", D.q);
    if (D.map) p.set("map", D.map);
    if (D.sort) { p.set("sort", D.sort); if (!D.asc) p.set("asc", "0"); }
    return p.toString();
  }

  function normSub(raw) {
    const s = String(raw || "").toLowerCase();
    return s === LEGACY_UI_SUB ? UI_SUB : s;
  }

  function openGroups(filter) {
    if (typeof window !== "undefined" && window.DevTools && typeof window.DevTools.openRomfs === "function") {
      window.DevTools.openRomfs("groups", filter);
      return true;
    }
    return false;
  }

  async function applyHash(p) {
    const rawSub = normSub(p.get("sub") || "kinds");
    if (rawSub === "checks") {
      const qVal = p.get("q") || "";
      if (typeof window !== "undefined" && window.DevTools && typeof window.DevTools.openLogic === "function") {
        window.DevTools.openLogic("data_checks", qVal);
        return;
      }
    }
    if (rawSub === "groups" && openGroups(p.get("q") || undefined)) return;
    D.sub = VALID_SUBS.has(rawSub) ? rawSub : "kinds";
    D.goal = p.get("goal") || (D.sub === "placements" ? "goal" : "all");
    D.pool = poolOf(p.get("pool"));
    D.status = p.get("status") || "all";
    D.gateScope = p.get("scope") || p.get("goal") || "all";
    D.hzKind = p.get("kind") || "all";
    D.hzReady = p.get("ready") || "all";
    if (p.has("sel")) setSelGate(p.get("sel") || "");
    D.kills = p.get("kills") === "1";
    if (D.sub === "kinds" && !p.get("pool") && !p.get("status") && D.goal !== "all") {
      if (D.goal === "goal") D.pool = "goal";
      else if (D.goal === "kills") { D.pool = "goal"; D.kills = true; }
      else if (D.goal === "custom") D.pool = "custom";
      else if (D.goal === "done") D.status = "ready";
      else if (D.goal === "fix") D.status = "needs_work";
      else if (D.goal === "todo") D.status = "needs_work";
      else if (D.goal === "out") D.status = "out_of_scope";
    }
    D.q = p.get("q") || "";
    D.map = p.get("map") || "";
    D.sort = p.get("sort") || "";
    D.asc = p.get("asc") !== "0";
    const q = byId("dt-q"), mp = byId("dt-map");
    if (q) q.value = D.q;
    if (mp) mp.value = D.map;
    if (rawSub === "checks") syncHash(false);
    if (D.sub === DIFF_SUB || D.sub === UI_SUB) {
      return await render();
    }
    await ensureLoaded();
    if (mp) mp.value = D.map;
    return render();
  }

  function initDataTab() {
    document.querySelectorAll("#dt-subtabs button").forEach(b => {
      if (b.dataset.sub === DIFF_SUB) b.hidden = false;
      b.addEventListener("click", async () => {
        D.sub = b.dataset.sub;
        D.goal = D.sub === "placements" ? "goal" : "all";
        D.pool = "all";
        D.status = "all";
        D.gateScope = "all";
        D.hzKind = "all";
        D.hzReady = "all";
        D.hzErr = "";
        D.kills = false;
        D.sort = "";
        D.asc = true;
        if (D.sub !== DIFF_SUB && D.sub !== UI_SUB && !D.loaded) await ensureLoaded();
        render();
        syncHash(true);
      });
    });
    const q = byId("dt-q"), mp = byId("dt-map"), clr = byId("dt-clear");
    if (q) q.addEventListener("input", () => { D.q = q.value; render(); syncHash(false); });
    if (mp) mp.addEventListener("change", () => { D.map = mp.value; render(); syncHash(false); });
    if (clr) clr.addEventListener("click", () => {
      D.q = ""; D.map = ""; D.goal = D.sub === "placements" ? "goal" : "all"; D.pool = "all"; D.status = "all"; D.gateScope = "all"; D.hzKind = "all"; D.hzReady = "all"; D.hzErr = ""; D.kills = false;
      if (q) q.value = "";
      if (mp) mp.value = "";
      render();
      syncHash(false);
    });
    const helpBtn = byId("dt-help-btn"), helpPop = byId("dt-help");
    if (helpBtn && helpPop) {
      renderHelp();
      helpBtn.addEventListener("click", e => {
        if (e && e.stopPropagation) e.stopPropagation();
        D.helpOpen = !D.helpOpen;
        renderHelp();
      });
      if (typeof document !== "undefined" && typeof document.addEventListener === "function") {
        document.addEventListener("click", e => {
          if (!D.helpOpen) return;
          const t = e && e.target;
          if (isInside(t, helpBtn) || isInside(t, helpPop)) return;
          D.helpOpen = false;
          renderHelp();
        });
        document.addEventListener("keydown", e => {
          if (e && e.key === "Escape" && D.helpOpen) {
            D.helpOpen = false;
            renderHelp();
          }
        });
      }
      if (typeof window !== "undefined" && typeof window.addEventListener === "function") {
        window.addEventListener("keydown", e => {
          if (e && e.key === "Escape" && D.helpOpen) {
            D.helpOpen = false;
            renderHelp();
          }
        });
      }
    }
  }

  window.DataStudio = {
    open: async function (sub, filter) {
      const want = sub ? normSub(sub) : "";
      if (want === "checks") {
        if (typeof window !== "undefined" && window.DevTools && typeof window.DevTools.openLogic === "function") {
          window.DevTools.openLogic("data_checks", filter !== undefined ? String(filter || "") : "");
          return;
        }
        sub = "kinds";
      }
      if (want === "groups" && openGroups(filter)) return;
      const nextSub = sub ? (VALID_SUBS.has(want) ? want : "kinds") : D.sub;
      if (nextSub !== D.sub) {
        D.sub = nextSub;
        D.goal = D.sub === "placements" ? "goal" : "all";
        D.pool = "all";
        D.status = "all";
        D.gateScope = "all";
        D.hzKind = "all";
        D.hzReady = "all";
        D.hzErr = "";
        D.kills = false;
        D.sort = "";
        D.asc = true;
      }
      if (filter !== undefined) { D.q = String(filter || ""); const q = byId("dt-q"); if (q) q.value = D.q; }
      if (D.sub === DIFF_SUB || D.sub === UI_SUB) {
        await render();
        syncHash(false);
        return;
      }
      await ensureLoaded();
      render();
      syncHash(false);
    },
    openSearch: function (q) {
      if (typeof window !== "undefined" && window.DevTools && typeof window.DevTools.openLogic === "function") {
        window.DevTools.openLogic("data_checks", q === undefined || q === null ? "" : String(q));
        return null;
      }
      return window.DataStudio.open("kinds", q);
    },
    getHashParams,
    applyHash,
    reload: function () {
      D.loaded = false;
      const diffPromise = (typeof window !== "undefined" && window.DifficultyTab && window.DifficultyTab.reload)
        ? Promise.resolve(window.DifficultyTab.reload())
        : Promise.resolve(null);
      if (D.sub === UI_SUB) {
        const scoresPromise = (typeof window !== "undefined" && window.ScoreFrame && window.ScoreFrame.reload)
          ? Promise.resolve(window.ScoreFrame.reload())
          : Promise.resolve(null);
        return Promise.all([diffPromise, scoresPromise]);
      }
      return diffPromise.then(() => {
        if (D.sub === DIFF_SUB) {
          return render();
        }
        return ensureLoaded();
      });
    }
  };
  document.addEventListener("DOMContentLoaded", initDataTab);
})();
