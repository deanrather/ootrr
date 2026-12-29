(function () {
  "use strict";

  const EP_JUNK_ENDS = ["_Haribote", "_Dummy", "_EffectLocater", "_ClimaxOnly", "_Leaf"];
  let meta = [];

  const mk = (...a) => window.StudioLive.mk(...a);
  const idOf = row => String((row && (row.enemy || row.kind)) || "");
  const nameOf = row => String((row && row.name) || idOf(row));

  function isVanilla(row) {
    if (row.in_place || (row.enemy && row.enemy === row.base)) return true;
    return !row.base && !idOf(row).startsWith("Enemy_C_");
  }

  function isNonCombat(row) {
    if (!row) return false;
    if (typeof row.non_combat === "boolean") return row.non_combat;
    const id = idOf(row);
    return !id.startsWith("Enemy_C_") && (id.includes("_Dictionary") || EP_JUNK_ENDS.some(s => id.endsWith(s)));
  }

  function variantLabel(row, baseName) {
    const name = nameOf(row);
    if (!isVanilla(row)) return "Custom: " + (idOf(row).replace(/^Enemy_C_/, "") || name);
    const base = String(baseName || "").trim();
    if (!base || !name.toLowerCase().startsWith(base.toLowerCase())) return name;
    if (name.length === base.length) return "Base";
    return name.slice(base.length).replace(/^[\s\-:(]+/, "").replace(/\)$/, "").trim() || name;
  }

  function compareRows(a, b) {
    return Number(!isVanilla(a)) - Number(!isVanilla(b))
      || nameOf(a).localeCompare(nameOf(b))
      || idOf(a).localeCompare(idOf(b));
  }

  function groupEnemies(rows) {
    const groups = new Map();
    for (const row of rows || []) {
      const family = String(row.family || nameOf(row));
      const key = family.toLowerCase();
      if (!groups.has(key)) groups.set(key, { family, items: [] });
      groups.get(key).items.push(row);
    }
    const out = Array.from(groups.values()).sort((a, b) => a.family.localeCompare(b.family));
    for (const g of out) g.items.sort(compareRows);
    return out;
  }

  function entryOf(kindMap, id) {
    if (!kindMap || typeof id !== "string") return undefined;
    if (typeof kindMap.get === "function") return kindMap.get(id);
    return Object.hasOwn(kindMap, id) ? kindMap[id] : undefined;
  }

  function extractNearby(actors, kindMap, opts) {
    const o = opts || {};
    const seen = new Set();
    const out = [];
    for (const a of Array.isArray(actors) ? actors : []) {
      if (!a) continue;
      const entry = [a.name, a.file, a.type].map(id => entryOf(kindMap, id)).find(Boolean);
      if (!entry || (!o.includeNonCombat && isNonCombat(entry))) continue;
      const key = String(a.key || a.id || "").trim();
      const slot = o.dedupeByKind ? idOf(entry) : key;
      if (slot && seen.has(slot)) continue;
      if (slot) seen.add(slot);
      const far = a.dist === undefined || a.dist === null || a.dist === "" ? NaN : Number(a.dist);
      out.push({ key, dist: Number.isFinite(far) ? far : null, entry });
    }
    return out;
  }

  function joinRows(rows, metas) {
    const byId = new Map((metas || []).map(m => [idOf(m), m]));
    return (rows || []).filter(r => idOf(r)).map(r => {
      const m = byId.get(idOf(r)) || {};
      return { ...m, ...r, enemy: idOf(r), name: r.name || nameOf(m) || idOf(r), base: r.base || m.base || "", family: m.family || r.family };
    });
  }

  async function loadMeta() {
    if (!meta.length) {
      try {
        const res = await window.StudioLive.api("/api/behavior/enemies");
        meta = Array.isArray(res.enemies) ? res.enemies : [];
      } catch {
        meta = [];
      }
    }
    return meta;
  }

  function matchesWords(row, query, extra) {
    const hay = [row.name, row.family, row.enemy, row.kind, row.base, row.kind_type, extra].filter(Boolean).join(" ").toLowerCase();
    return String(query || "").toLowerCase().split(/\s+/).every(w => hay.includes(w));
  }

  function create(opts) {
    const o = opts || {};
    const filters = o.filters || [];
    const sorts = o.sorts || [];
    const st = {
      rows: o.rows || [],
      selected: o.selected || "",
      nearby: o.nearby || [],
      nearbyKey: "",
      query: "",
      nonCombat: !!o.showNonCombat,
      on: new Set(),
      sort: sorts.length ? sorts[0].key : "",
      open: false
    };

    const label = mk("span", { className: "ep-label" });
    const tag = mk("span", { className: "ep-tag" });
    const btn = mk("button", { className: "ep-btn", type: "button", "aria-haspopup": "true", "aria-expanded": "false" },
      label, tag, mk("span", { "aria-hidden": "true", text: "▾" }));
    const search = mk("input", { className: "ep-search", type: "search", placeholder: o.placeholder || "Search enemies by name, family, or ID…", "aria-label": "Search enemies" });
    const tools = mk("div", { className: "ep-tools" });
    const live = mk("div", { className: "ep-live", hidden: true });
    const list = mk("div", { className: "ep-list" });
    const panel = mk("div", { className: "ep-panel", hidden: true }, search, tools, live, list);
    const root = mk("div", { className: "ep-wrap" }, btn, panel);

    const rowOf = id => st.rows.find(r => idOf(r) === id) || null;

    function addToggle(text, checked, fn) {
      const box = mk("input", { type: "checkbox", checked });
      box.addEventListener("change", () => {
        fn(!!box.checked);
        drawList();
      });
      tools.append(mk("label", { className: "ep-chk" }, box, mk("span", { text })));
    }

    if (o.tabs) {
      const tabs = [{ key: "", label: "All" }, ...filters].map(f => {
        const b = mk("button", { className: "ep-tab" + (f.key ? "" : " on"), type: "button", text: f.label, dataset: { filter: f.key || "all" } });
        b.addEventListener("click", () => {
          st.on.clear();
          if (f.key) st.on.add(f.key);
          for (const t of tabs) t.className = "ep-tab" + (t === b ? " on" : "");
          drawList();
        });
        return b;
      });
      tools.append(...tabs);
    } else for (const f of filters) {
      addToggle(f.label, false, on => { if (on) st.on.add(f.key); else st.on.delete(f.key); });
    }
    addToggle("Non-combat", st.nonCombat, on => { st.nonCombat = on; });
    if (sorts.length) {
      const pick = mk("select", { className: "ep-sort", "aria-label": "Sort enemies" },
        ...sorts.map(s => mk("option", { value: s.key, text: s.label })));
      pick.value = st.sort;
      pick.addEventListener("change", () => {
        st.sort = pick.value;
        drawList();
      });
      tools.append(pick);
    }

    function shown() {
      return st.rows.filter(row => (st.nonCombat || !isNonCombat(row))
        && filters.every(f => !st.on.has(f.key) || f.test(row))
        && matchesWords(row, st.query, o.words && o.words(row)));
    }

    function grouped() {
      const groups = groupEnemies(shown());
      const by = sorts.find(s => s.key === st.sort);
      if (by && by.compare) {
        for (const g of groups) g.items.sort((a, b) => by.compare(a, b) || compareRows(a, b));
        groups.sort((a, b) => by.compare(a.items[0], b.items[0]) || a.family.localeCompare(b.family));
      }
      return groups;
    }

    function pills(row) {
      const got = o.badge ? o.badge(row) : null;
      return (Array.isArray(got) ? got : [got]).filter(Boolean).map(b => {
        if (typeof b === "string") return mk("span", { className: "ep-badge", text: b });
        if (b.nodeType || b.tagName) return b;
        return mk("span", { className: "ep-badge" + (b.cls ? " " + b.cls : ""), text: b.text, title: b.title });
      });
    }

    function choose(row, near) {
      st.selected = idOf(row);
      st.nearbyKey = near ? near.key : "";
      setOpen(false);
      drawButton();
      if (o.onSelect) o.onSelect(row, near || null);
    }

    function pickButton(row, cls, text) {
      const on = idOf(row) === st.selected;
      const b = mk("button", {
        className: cls + (on ? " on" : ""),
        type: "button",
        title: nameOf(row) + " (" + idOf(row) + ")",
        dataset: { enemy: idOf(row) }
      }, mk("span", { text }), ...pills(row));
      b.addEventListener("click", () => choose(row));
      return b;
    }

    function drawList() {
      const groups = grouped();
      if (!groups.length) {
        list.replaceChildren(mk("div", { className: "ep-empty", text: st.rows.length ? "No enemies match this filter." : "Loading enemies…" }));
        return;
      }
      list.replaceChildren(...groups.map(g => {
        if (g.items.length === 1) {
          const one = pickButton(g.items[0], "ep-single", nameOf(g.items[0]));
          one.append(mk("span", { className: "ep-meta", text: isVanilla(g.items[0]) ? "Vanilla" : "Custom" }));
          return one;
        }
        return mk("div", { className: "ep-group" },
          mk("div", { className: "ep-head" }, mk("span", { text: g.family }), mk("span", { className: "ep-meta", text: g.items.length + " variants" })),
          mk("div", { className: "ep-vars" }, ...g.items.map(row => pickButton(row, "ep-var", variantLabel(row, g.family)))));
      }));
    }

    function drawNearby() {
      live.hidden = !st.nearby.length;
      if (live.hidden) {
        live.replaceChildren();
        return;
      }
      live.replaceChildren(mk("span", { className: "ep-live-label", text: "Live in game:" }), ...st.nearby.map(n => {
        const on = st.nearbyKey ? n.key === st.nearbyKey : false;
        const far = n.dist === null || n.dist === undefined ? "" : " (" + n.dist.toFixed(1) + "m)";
        const b = mk("button", {
          className: "ep-var" + (on ? " on" : ""),
          type: "button",
          title: idOf(n.entry) + (n.key ? " [" + n.key + "]" : ""),
          dataset: { enemy: idOf(n.entry), key: n.key }
        }, nameOf(n.entry) + far + (n.key ? " [" + n.key + "]" : ""));
        b.addEventListener("click", () => choose(n.entry, n));
        return b;
      }));
    }

    function drawButton() {
      const row = rowOf(st.selected);
      const other = st.selected && o.labelFor ? o.labelFor(st.selected) : st.selected;
      label.textContent = row ? nameOf(row) : other || o.emptyLabel || "Pick an enemy";
      tag.hidden = !row;
      tag.textContent = row ? (isVanilla(row) ? "Vanilla" : "Custom") : "";
      btn.title = st.selected;
    }

    function outside(ev) {
      if (!root.contains(ev.target)) setOpen(false);
    }

    function escape(ev) {
      if (ev.key !== "Escape") return;
      ev.stopPropagation();
      setOpen(false);
      btn.focus();
    }

    function setOpen(on) {
      if (st.open === !!on) return;
      st.open = !!on;
      panel.hidden = !st.open;
      btn.setAttribute("aria-expanded", String(st.open));
      if (st.open) {
        document.addEventListener("click", outside);
        drawNearby();
        drawList();
        search.focus();
        if (o.onOpen) o.onOpen();
      } else {
        document.removeEventListener("click", outside);
      }
    }

    function redraw() {
      drawButton();
      if (!st.open) return;
      drawNearby();
      drawList();
    }

    btn.addEventListener("click", () => setOpen(!st.open));
    root.addEventListener("keydown", escape);
    search.addEventListener("input", () => {
      st.query = search.value;
      drawList();
    });
    drawButton();
    if (o.mount) o.mount.append(root);

    return {
      el: root,
      refresh: redraw,
      open: () => setOpen(true),
      close: () => setOpen(false),
      isOpen: () => st.open,
      selected: () => st.selected,
      setRows(rows) {
        st.rows = rows || [];
        redraw();
      },
      setSelected(id, key) {
        st.selected = id || "";
        st.nearbyKey = key || "";
        redraw();
      },
      setNearby(nearby) {
        st.nearby = nearby || [];
        redraw();
      },
      setDisabled(off) {
        btn.disabled = !!off;
        if (off) setOpen(false);
      },
      destroy() {
        setOpen(false);
        root.remove();
      }
    };
  }

  window.EnemyPicker = { isNonCombat, variantLabel, groupEnemies, extractNearby, joinRows, loadMeta, create };
})();
