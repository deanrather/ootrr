(function () {
  "use strict";
  const byId = id => document.getElementById(id);
  const mk = (tag, props, ...kids) => {
    const e = document.createElement(tag);
    if (props) {
      for (const [k, v] of Object.entries(props)) {
        if (k === "className") e.className = v;
        else if (k === "textContent") e.textContent = v;
        else if (k === "value") e.value = v;
        else if (k === "checked") e.checked = !!v;
        else if (v !== null && v !== undefined) e.setAttribute(k, String(v));
      }
    }
    for (const c of kids) {
      if (c === null || c === undefined) continue;
      e.append(typeof c === "string" ? document.createTextNode(c) : c);
    }
    return e;
  };

  function btn(text, cls, fn, title) {
    const b = mk("button", { className: cls || "", textContent: text, title: title || "" });
    b.addEventListener("click", e => { e.stopPropagation(); fn(); });
    return b;
  }

  function cmp(a, b) {
    if (typeof a === "number" && typeof b === "number") return a - b;
    return String(a || "").localeCompare(String(b || ""));
  }

  function shortHex(h) {
    const hx = window.MapQuery && window.MapQuery.hashToHex ? window.MapQuery.hashToHex(h) : "";
    return hx ? hx.slice(0, 10) + ".." + hx.slice(-4) : "";
  }

  function fmtPos(p) {
    if (!Array.isArray(p) || p.length < 3) return "";
    return p.map(v => Number(v).toFixed(1)).join(", ");
  }

  const R = {
    loaded: false,
    pending: null,
    maps: [],
    variants: {},
    gyamls: [],
    loc: {},
    mals: "",
    unread: [],
    rows: [],
    q: "",
    map: "",
    kind: "",
    scope: "all",
    sort: "map",
    asc: true,
    page: 0,
    pageSize: 200,
    opHelpOpen: false,
    srcHelpOpen: false
  };

  function isRomfsActorsActive() {
    const dt = typeof window !== "undefined" ? window.DevTools : null;
    return !!(dt && dt.currentTab && dt.currentTab() === "romfs" && dt.currentSub && dt.currentSub() === "actors");
  }

  function syncRomfsHash(push) {
    if (isRomfsActorsActive() && window.DevTools && window.DevTools.syncHash) {
      window.DevTools.syncHash(!!push);
    }
  }

  function romfsRowCtx(r) {
    if (r._ctx) return r._ctx;
    const gyaml = R.gyamls[r.gi] || "";
    const map = R.maps[r.mi] || "";
    const loc = R.loc[gyaml] || "";
    const kindId = typeof kindOf === "function" ? kindOf(gyaml) : "";
    const kLabel = typeof kindLabel === "function" ? kindLabel(kindId) : kindId;
    r._gyaml = gyaml;
    r._map = map;
    r._loc = loc;
    r._kind = kindId;
    r._primary = r.chk || loc || gyaml;
    r._ctx = window.MapQuery ? window.MapQuery.makeContext({
      gyaml,
      loc,
      ootrr: r.chk ? [r.chk] : [],
      banc: r.bn || "",
      inst: r.in || "",
      hash: r.h || "",
      map,
      kinds: [kindId, kLabel, r.k || ""],
      drops: [r.dr || "", r.v || ""],
      tags: [r.chk ? "named" : "", gyaml.startsWith("Enemy_") ? "enemy" : "", r.f === "S" ? "Static" : "Dynamic"],
      files: [r.f === "S" ? "Static" : "Dynamic"]
    }) : null;
    return r._ctx;
  }

  function passRomfsScope(r) {
    if (R.scope === "named") return !!r.chk;
    if (R.scope === "localized") return !!R.loc[R.gyamls[r.gi] || ""];
    if (R.scope === "drops") return !!(r.dr || r.v);
    if (R.scope === "enemies") return (R.gyamls[r.gi] || "").startsWith("Enemy_");
    return true;
  }

  function filteredRomfsRows() {
    const ast = window.MapQuery && R.q.trim() ? window.MapQuery.parseQuery(R.q) : null;
    const qLow = R.q.trim().toLowerCase();
    const out = [];
    for (let i = 0; i < R.rows.length; i++) {
      const r = R.rows[i];
      if (R.map && R.maps[r.mi] !== R.map) continue;
      if (!passRomfsScope(r)) continue;
      const gyaml = R.gyamls[r.gi] || "";
      if (R.kind) {
        const k = r._kind || (typeof kindOf === "function" ? kindOf(gyaml) : "");
        if (k !== R.kind && r.k !== R.kind) continue;
      }
      if (ast) {
        if (!window.MapQuery.evalQuery(ast, romfsRowCtx(r))) continue;
      } else if (qLow) {
        const ctx = romfsRowCtx(r);
        if (ctx && !ctx.all.includes(qLow)) continue;
      } else {
        romfsRowCtx(r);
      }
      out.push(r);
    }
    return out;
  }

  function renderRomfsHelp() {
    const opBtn = byId("ra-op-btn");
    const opPop = byId("ra-op-pop");
    if (opBtn && opPop) {
      opBtn.classList.toggle("on", R.opHelpOpen);
      opPop.hidden = !R.opHelpOpen;
      if (R.opHelpOpen && window.MapQuery) window.MapQuery.renderOperatorHelp(opPop);
      else opPop.replaceChildren();
    }
    const srcBtn = byId("ra-help-btn");
    const srcPop = byId("ra-help");
    if (srcBtn && srcPop) {
      srcBtn.classList.toggle("on", R.srcHelpOpen);
      srcPop.hidden = !R.srcHelpOpen;
      if (R.srcHelpOpen) {
        const vCount = Object.keys(R.variants).length;
        const items = [
          mk("li", {}, mk("b", { textContent: "Reads from: " }), mk("code", { textContent: "RomFS" }), " (Banc Static & Dynamic actors, ", mk("code", { textContent: R.mals || "Mals" }), ", ", mk("code", { textContent: "RSDB/ActorInfo" }), ", OOTRR data catalogs)"),
          mk("li", {}, mk("b", { textContent: "Writes to: " }), "Read-only")
        ];
        if (vCount > 0) {
          items.push(mk("li", {}, mk("b", { textContent: "Variant maps: " }), vCount + " flag-switched variant " + (vCount === 1 ? "map shares" : "maps share") + " base map Banc files and " + (vCount === 1 ? "is" : "are") + " omitted to avoid duplicate rows."));
        }
        srcPop.replaceChildren(
          mk("h4", { textContent: "Sources" }),
          mk("ul", {}, ...items)
        );
      } else {
        srcPop.replaceChildren();
      }
    }
  }

  function renderRomfsChips() {
    const box = byId("ra-chips");
    if (!box) return;
    const namedCount = R.rows.filter(r => r.chk).length;
    const locCount = R.rows.filter(r => R.loc[R.gyamls[r.gi] || ""]).length;
    const dropCount = R.rows.filter(r => r.dr || r.v).length;
    const enemyCount = R.rows.filter(r => (R.gyamls[r.gi] || "").startsWith("Enemy_")).length;
    const chips = [
      ["all", "All (" + R.rows.length.toLocaleString("en") + ")"],
      ["named", "Named Checks (" + namedCount.toLocaleString("en") + ")"],
      ["localized", "Localized (" + locCount.toLocaleString("en") + ")"],
      ["drops", "Has Drops (" + dropCount.toLocaleString("en") + ")"],
      ["enemies", "Enemies (" + enemyCount.toLocaleString("en") + ")"],
      ["summary", "Unique Gyaml Summary (" + R.gyamls.length.toLocaleString("en") + ")"]
    ];
    box.replaceChildren(
      mk("span", { className: "dt-lbl", textContent: "Scope" }),
      ...chips.map(([k, label]) => {
        const b = mk("button", { className: "dt-chip" + (R.scope === k ? " on" : ""), textContent: label });
        b.addEventListener("click", () => { R.scope = k; R.page = 0; renderRomfs(); syncRomfsHash(true); });
        return b;
      })
    );
  }

  function romfsNotices() {
    const out = [];
    if (R.unread.length > 0) {
      out.push(mk("details", { className: "ra-unread" },
        mk("summary", { textContent: "Warning: " + R.unread.length + " file" + (R.unread.length === 1 ? "" : "s") + " could not be read" }),
        mk("ul", {}, ...R.unread.map(msg => mk("li", { textContent: msg })))
      ));
    }
    const vEntries = Object.entries(R.variants);
    if (vEntries.length > 0) {
      const tip = vEntries.map(([v, b]) => v + " -> " + b).join(", ");
      out.push(mk("div", {
        className: "ra-variant-note soft",
        title: tip,
        textContent: "Base maps only: " + vEntries.length + " flag-switched variant " + (vEntries.length === 1 ? "map shares its" : "maps share their") + " base map's Banc files and " + (vEntries.length === 1 ? "is" : "are") + " not duplicated here."
      }));
    }
    return out;
  }

  function renderRomfsSummary(wrap, status, rows) {
    const counts = new Map();
    for (const r of rows) {
      const g = R.gyamls[r.gi] || "";
      let rec = counts.get(g);
      if (!rec) {
        rec = { gyaml: g, loc: R.loc[g] || "", kind: r._kind || (typeof kindOf === "function" ? kindOf(g) : ""), count: 0, maps: new Set(), checks: 0 };
        counts.set(g, rec);
      }
      rec.count++;
      rec.maps.add(r.mi);
      if (r.chk) rec.checks++;
    }
    const list = [...counts.values()];
    const dir = R.asc ? 1 : -1;
    list.sort((a, b) => {
      if (R.sort === "loc") return dir * cmp(a.loc, b.loc);
      if (R.sort === "kind") return dir * cmp(a.kind, b.kind);
      if (R.sort === "maps") return dir * cmp(a.maps.size, b.maps.size);
      if (R.sort === "checks") return dir * cmp(a.checks, b.checks);
      if (R.sort === "count") return dir * cmp(a.count, b.count);
      return dir * cmp(a.gyaml, b.gyaml);
    });
    if (status) status.textContent = list.length.toLocaleString("en") + " unique actor types (" + rows.length.toLocaleString("en") + " placements)";
    const cols = [
      { k: "gyaml", l: "Remake Gyaml" },
      { k: "loc", l: "RomFS Localized" },
      { k: "kind", l: "Category" },
      { k: "count", l: "Placements" },
      { k: "maps", l: "Maps" },
      { k: "checks", l: "Checks" },
      { k: "_act", l: "Actions", nosort: true }
    ];
    const thead = mk("thead", {}, mk("tr", {}, ...cols.map(c => {
      const th = mk("th", { textContent: c.l + (R.sort === c.k ? (R.asc ? " ▲" : " ▼") : "") });
      if (!c.nosort) {
        th.className = "sortable";
        th.addEventListener("click", () => {
          if (R.sort === c.k) R.asc = !R.asc;
          else { R.sort = c.k; R.asc = true; }
          renderRomfs();
        });
      }
      return th;
    })));
    const tbody = mk("tbody", {}, ...list.slice(0, 500).map(rec => mk("tr", {},
      mk("td", {}, mk("code", { textContent: rec.gyaml })),
      mk("td", { textContent: rec.loc || "-" }),
      mk("td", { textContent: typeof kindLabel === "function" ? kindLabel(rec.kind) : rec.kind }),
      mk("td", { textContent: String(rec.count) }),
      mk("td", { textContent: String(rec.maps.size) }),
      mk("td", { textContent: String(rec.checks) }),
      mk("td", {}, mk("div", { className: "dt-acts" },
        btn("List", "dt-btn hot", () => {
          R.scope = "all";
          R.q = "name:" + rec.gyaml;
          R.page = 0;
          const qEl = byId("ra-q");
          if (qEl) qEl.value = R.q;
          renderRomfs();
          syncRomfsHash(true);
        }, "Show all placements of " + rec.gyaml),
        btn("Graph", "dt-btn", () => window.DevTools && window.DevTools.openGraphKind && window.DevTools.openGraphKind(rec.gyaml), "Open Actor Pack in Graph")
      ))
    )));
    wrap.replaceChildren(...romfsNotices(), mk("table", { className: "dt-grid" }, thead, tbody));
  }

  function renderRomfs() {
    const wrap = byId("ra-table");
    const status = byId("ra-status");
    if (!wrap) return;
    renderRomfsHelp();
    if (!R.loaded) return;
    renderRomfsChips();
    const rows = filteredRomfsRows();
    if (R.scope === "summary") {
      renderRomfsSummary(wrap, status, rows);
      return;
    }
    const cols = [
      { k: "primary", l: "Display / Check Name", val: r => r._primary || "" },
      { k: "loc", l: "RomFS Localized", val: r => r._loc || "", fmt: r => r._loc ? r._loc : mk("span", { className: "soft", textContent: "-" }) },
      { k: "gyaml", l: "Remake Gyaml", val: r => r._gyaml || "", fmt: r => mk("code", { textContent: r._gyaml || "" }) },
      { k: "banc", l: "Banc / Instance", val: r => [r.bn, r.in].filter(Boolean).join(" / "), fmt: r => {
        const s = [r.bn ? "Name: " + r.bn : "", r.in ? "Inst: " + r.in : ""].filter(Boolean).join(" | ");
        return s ? s : mk("span", { className: "soft", textContent: "-" });
      } },
      { k: "map", l: "Map", val: r => r._map || "" },
      { k: "f", l: "File", val: r => r.f === "S" ? "Static" : "Dynamic" },
      { k: "drop", l: "Drop / Vanilla", val: r => [r.dr, r.v].filter(Boolean).join(" / "), fmt: r => {
        const parts = [];
        if (r.v) parts.push(mk("span", { className: "dt-pill ok", textContent: r.v }));
        if (r.dr) parts.push(mk("span", { className: "dt-pill mk", textContent: r.dr }));
        return parts.length ? mk("div", { className: "dt-acts" }, ...parts) : mk("span", { className: "soft", textContent: "-" });
      } },
      { k: "pos", l: "Pos", nosort: true, fmt: r => mk("span", { className: "soft", textContent: fmtPos(r.p) }) },
      { k: "h", l: "Hash", val: r => r.h || "", fmt: r => mk("span", { className: "cross-code", title: r.h + (shortHex(r.h) ? " (" + shortHex(r.h) + ")" : ""), textContent: r.h || "-" }) },
      { k: "_act", l: "Open in", nosort: true, fmt: r => mk("div", { className: "dt-acts" },
        btn("Map", "dt-btn hot", () => window.DevTools && window.DevTools.openMapActor && window.DevTools.openMapActor(r._map, r.h, { pos: r.p }), "Open this actor on the Map"),
        btn("Graph", "dt-btn", () => window.DevTools && window.DevTools.openGraphKind && window.DevTools.openGraphKind(r._gyaml), "Open Actor Pack in Graph")
      ) }
    ];

    const col = cols.find(c => c.k === R.sort && !c.nosort);
    if (col) {
      const dir = R.asc ? 1 : -1;
      rows.sort((a, b) => dir * cmp(col.val(a), col.val(b)));
    }

    const totalPages = Math.max(1, Math.ceil(rows.length / R.pageSize));
    if (R.page >= totalPages) R.page = totalPages - 1;
    if (R.page < 0) R.page = 0;
    const start = R.page * R.pageSize;
    const shown = rows.slice(start, start + R.pageSize);
    if (status) {
      status.textContent = rows.length
        ? (start + 1).toLocaleString("en") + "-" + (start + shown.length).toLocaleString("en") + " of " + rows.length.toLocaleString("en") + " actors"
        : "0 actors";
    }

    const thead = mk("thead", {}, mk("tr", {}, ...cols.map(c => {
      const th = mk("th", { textContent: c.l + (R.sort === c.k ? (R.asc ? " ▲" : " ▼") : "") });
      if (!c.nosort) {
        th.className = "sortable";
        th.addEventListener("click", () => {
          if (R.sort === c.k) R.asc = !R.asc;
          else { R.sort = c.k; R.asc = true; }
          renderRomfs();
          syncRomfsHash(false);
        });
      }
      return th;
    })));
    const tbody = mk("tbody", {}, ...shown.map(r => mk("tr", {}, ...cols.map(c => mk("td", {}, c.fmt ? c.fmt(r) : String(c.val(r)))))));

    const pager = totalPages > 1 ? mk("div", { className: "ra-pager row" },
      (() => { const b = btn("Prev", "dt-btn", () => { R.page = Math.max(0, R.page - 1); renderRomfs(); }); b.disabled = R.page === 0; return b; })(),
      mk("span", { className: "soft", textContent: "Page " + (R.page + 1) + " of " + totalPages }),
      (() => { const b = btn("Next", "dt-btn", () => { R.page = Math.min(totalPages - 1, R.page + 1); renderRomfs(); }); b.disabled = R.page >= totalPages - 1; return b; })()
    ) : null;

    wrap.replaceChildren(...romfsNotices(), mk("table", { className: "dt-grid" }, thead, tbody), pager);
  }

  function fillRomfsFilters() {
    const mapSel = byId("ra-map");
    if (mapSel) {
      const vCount = Object.keys(R.variants).length;
      const allLabel = vCount > 0 ? "All base maps (" + R.maps.length + ")" : "All maps (" + R.maps.length + ")";
      mapSel.title = vCount > 0 ? vCount + " flag-switched variant maps share their base map's actors and are omitted" : "";
      mapSel.replaceChildren(
        mk("option", { value: "", textContent: allLabel }),
        ...R.maps.slice().sort().map(m => mk("option", { value: m, textContent: m }))
      );
      mapSel.value = R.map;
    }
    const kindSel = byId("ra-kind");
    if (kindSel && typeof KINDS !== "undefined") {
      kindSel.replaceChildren(
        mk("option", { value: "", textContent: "All categories" }),
        ...KINDS.map(k => mk("option", { value: k.id, textContent: k.label }))
      );
      kindSel.value = R.kind;
    }
    const presetSel = byId("ra-presets");
    if (presetSel && window.MapQuery) {
      window.MapQuery.fillPresetSelect(presetSel, "Presets & Saved Queries...");
    }
  }

  async function fetchRomfsActors() {
    const status = byId("ra-status");
    if (status) status.textContent = "Indexing all actors across RomFS...";
    try {
      const res = await fetch("/api/romfs/actors", { cache: "no-store" });
      if (!res.ok) throw new Error("HTTP " + res.status);
      const doc = await res.json();
      R.maps = doc.maps || [];
      R.variants = doc.variants && typeof doc.variants === "object" ? doc.variants : {};
      R.gyamls = doc.gyamls || [];
      R.loc = doc.loc || {};
      R.mals = doc.mals || "";
      R.unread = Array.isArray(doc.unread) ? doc.unread : [];
      R.rows = doc.rows || [];
      R.loaded = true;
      fillRomfsFilters();
    } catch (e) {
      if (status) status.textContent = "Could not load actors: " + (e.message || e);
    }
  }

  function ensureRomfsLoaded() {
    if (R.loaded) return Promise.resolve();
    if (!R.pending) {
      R.pending = fetchRomfsActors().finally(() => { R.pending = null; });
    }
    return R.pending;
  }

  function fillRomfsInputs() {
    const q = byId("ra-q");
    const mp = byId("ra-map");
    const kd = byId("ra-kind");
    if (q) q.value = R.q;
    if (mp) mp.value = R.map;
    if (kd) kd.value = R.kind;
  }

  function getHashParams() {
    const p = new URLSearchParams();
    if (R.scope !== "all") p.set("scope", R.scope);
    if (R.q) p.set("q", R.q);
    if (R.map) p.set("map", R.map);
    if (R.kind) p.set("kind", R.kind);
    if (R.sort && R.sort !== "map") p.set("sort", R.sort);
    if (!R.asc) p.set("asc", "0");
    return p.toString();
  }

  async function applyHash(p) {
    const s = String(p.get("scope") || "all").toLowerCase();
    R.scope = ["all", "named", "localized", "drops", "enemies", "summary"].includes(s) ? s : "all";
    R.q = p.get("q") || "";
    R.map = p.get("map") || "";
    R.kind = p.get("kind") || "";
    R.sort = p.get("sort") || "map";
    R.asc = p.get("asc") !== "0";
    R.page = 0;
    fillRomfsInputs();
    await ensureRomfsLoaded();
    fillRomfsInputs();
    renderRomfs();
  }

  async function open(filter) {
    if (typeof filter === "string" && filter) {
      R.q = filter;
      R.page = 0;
      fillRomfsInputs();
    }
    await ensureRomfsLoaded();
    fillRomfsInputs();
    renderRomfs();
  }

  function reload() {
    R.loaded = false;
    R.rows = [];
    R.unread = [];
    R.variants = {};
    if (isRomfsActorsActive()) return open();
    return Promise.resolve();
  }

  function wire() {
    const qEl = byId("ra-q");
    if (qEl) {
      qEl.addEventListener("input", () => {
        R.q = qEl.value;
        R.page = 0;
        renderRomfs();
        syncRomfsHash(false);
      });
    }
    const mapEl = byId("ra-map");
    if (mapEl) {
      mapEl.addEventListener("change", () => {
        R.map = mapEl.value;
        R.page = 0;
        renderRomfs();
        syncRomfsHash(true);
      });
    }
    const kindEl = byId("ra-kind");
    if (kindEl) {
      kindEl.addEventListener("change", () => {
        R.kind = kindEl.value;
        R.page = 0;
        renderRomfs();
        syncRomfsHash(true);
      });
    }
    const preEl = byId("ra-presets");
    if (preEl) {
      preEl.addEventListener("change", () => {
        if (!window.MapQuery || !preEl.value) return;
        const item = window.MapQuery.resolveSelectValue(preEl.value);
        if (!item) return;
        R.q = item.query;
        R.page = 0;
        if (qEl) qEl.value = R.q;
        renderRomfs();
        syncRomfsHash(true);
      });
    }
    const clrEl = byId("ra-clear");
    if (clrEl) {
      clrEl.addEventListener("click", () => {
        R.q = "";
        R.map = "";
        R.kind = "";
        R.scope = "all";
        R.page = 0;
        fillRomfsInputs();
        if (preEl) preEl.value = "";
        renderRomfs();
        syncRomfsHash(true);
      });
    }
    const opBtn = byId("ra-op-btn");
    if (opBtn) {
      opBtn.addEventListener("click", e => {
        e.stopPropagation();
        R.opHelpOpen = !R.opHelpOpen;
        renderRomfsHelp();
      });
    }
    const srcBtn = byId("ra-help-btn");
    if (srcBtn) {
      srcBtn.addEventListener("click", e => {
        e.stopPropagation();
        R.srcHelpOpen = !R.srcHelpOpen;
        renderRomfsHelp();
      });
    }
    document.addEventListener("click", e => {
      if (R.opHelpOpen) {
        const pop = byId("ra-op-pop");
        if (pop && !pop.contains(e.target) && e.target !== opBtn) {
          R.opHelpOpen = false;
          renderRomfsHelp();
        }
      }
      if (R.srcHelpOpen) {
        const pop = byId("ra-help");
        if (pop && !pop.contains(e.target) && e.target !== srcBtn) {
          R.srcHelpOpen = false;
          renderRomfsHelp();
        }
      }
    });
    document.addEventListener("keydown", e => {
      if (e.key === "Escape" && (R.opHelpOpen || R.srcHelpOpen)) {
        R.opHelpOpen = false;
        R.srcHelpOpen = false;
        renderRomfsHelp();
      }
    });
    if (window.MapQuery && window.MapQuery.onChange) {
      window.MapQuery.onChange(() => {
        if (preEl) window.MapQuery.fillPresetSelect(preEl, "Presets & Saved Queries...");
      });
    }
  }

  document.addEventListener("DOMContentLoaded", wire);
  window.ActorsStudio = { open, applyHash, getHashParams, reload };
})();
