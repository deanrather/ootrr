(function () {
  "use strict";

  const MP_GLOW = ["emission", "emissive", "rim", "glow", "bloom"];
  const MP_VEC = { vec2: 2, vec3: 3, vec4: 4 };

  const mk = (...a) => window.StudioLive.mk(...a);
  const isColor = kind => kind === "vec3" || kind === "vec4";
  const hasValue = v => v !== null && v !== undefined;
  const copyValue = v => (Array.isArray(v) ? v.slice() : v);
  const numOr = (v, other) => (Number.isFinite(Number(v)) ? Number(v) : other);

  function round4(v) {
    const r = Math.round(numOr(v, 0) * 10000) / 10000;
    return r === 0 ? 0 : r;
  }

  function hexToRgb(hex) {
    const m = /^#?([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(String(hex || ""));
    return m ? m.slice(1).map(h => parseInt(h, 16) / 255) : [1, 1, 1];
  }

  function colorToVec4(hex, boost, alpha, withAlpha) {
    const rgb = hexToRgb(hex).map(v => round4(v * numOr(boost, 1)));
    return withAlpha ? rgb.concat(round4(numOr(alpha, 1))) : rgb;
  }

  function peakOf(arr) {
    return Math.max(1, ...arr.slice(0, 3).map(v => numOr(v, 0)));
  }

  function vecToHex(arr) {
    const rgb = [0, 1, 2].map(i => numOr((arr || [])[i], 0));
    const peak = peakOf(rgb);
    return "#" + rgb.map(v => Math.round(Math.max(0, v / peak) * 255).toString(16).padStart(2, "0")).join("");
  }

  function isEmissiveOrRim(name) {
    const words = String(name || "").replace(/([a-z0-9])([A-Z])/g, "$1_$2").toLowerCase().split(/[^a-z]+/).filter(Boolean);
    return words.some((w, i) => MP_GLOW.includes(w) || w === "selfillum" || (w === "self" && words[i + 1] === "illum"));
  }

  function chosenMaterials(materials, matFilter) {
    const mats = (Array.isArray(materials) ? materials : []).filter(Boolean);
    return !matFilter || matFilter === "*" ? mats : mats.filter(m => m.name === matFilter);
  }

  function filterParams(materials, matFilter, showAll, query, extraMatch) {
    const byName = new Map();
    for (const m of chosenMaterials(materials, matFilter)) {
      for (const p of m.params || []) {
        if (!p || !p.name) continue;
        const had = byName.get(p.name);
        if (!had || (p.changed && !had.changed)) byName.set(p.name, p);
      }
    }
    const q = String(query || "").trim().toLowerCase();
    const list = Array.from(byName.values())
      .filter(p => showAll || q || p.curated || p.changed)
      .filter(p => p.name.toLowerCase().includes(q))
      .filter(p => !extraMatch || extraMatch(p.name, p));
    list.sort((a, b) => Number(!!b.changed) - Number(!!a.changed)
      || Number(!!b.curated) - Number(!!a.curated)
      || a.name.localeCompare(b.name));
    return { list, total: byName.size };
  }

  function collectUndoCalls(doc, matFilter, paramName) {
    const out = [];
    for (const m of chosenMaterials(doc && doc.materials, matFilter)) {
      for (const p of m.params || []) {
        if (!p || p.name !== paramName || !p.changed || !hasValue(p.vanilla)) continue;
        out.push({ material: m.name, param: p.name, value: copyValue(p.vanilla) });
      }
    }
    return out;
  }

  function showValue(v) {
    if (!hasValue(v)) return "unknown";
    return Array.isArray(v) ? "[" + v.map(x => numOr(x, 0).toFixed(2)).join(", ") + "]" : numOr(v, 0).toFixed(2);
  }

  function valueRow(title, cls, kind, value, note) {
    const swatch = isColor(kind) && Array.isArray(value) ? mk("span", { className: "sl-swatch", style: { background: vecToHex(value) } }) : null;
    const text = mk("span", { className: "sl-value", text: showValue(value) + (note || "") });
    return {
      row: mk("span", { className: "sl-side " + cls }, mk("span", { className: "sl-badge " + cls, text: title }), swatch, text),
      show(next) {
        text.textContent = showValue(next);
        if (swatch) swatch.style.background = vecToHex(next);
      }
    };
  }

  function slider(title, value, min, max, step, onInput) {
    const input = mk("input", { type: "range", min, max, step, value, "aria-label": title });
    const read = mk("span", { className: "rc-pval", text: numOr(value, 0).toFixed(2) });
    input.addEventListener("input", () => {
      const v = Number(input.value);
      read.textContent = v.toFixed(2);
      onInput(v);
    });
    return mk("div", { className: "rc-ctrl" }, title ? mk("span", { className: "rc-kind", text: title }) : null, input, read);
  }

  function colorControls(p, change) {
    const arr = p.value;
    const withAlpha = p.kind === "vec4";
    const pick = mk("input", { type: "color", value: vecToHex(arr), "aria-label": p.name + " color" });
    let boost = peakOf(arr);
    let alpha = numOr(arr[3], 1);
    const emit = () => change(colorToVec4(pick.value, boost, alpha, withAlpha));
    pick.addEventListener("input", emit);
    const hdr = slider("HDR", boost, 0, Math.max(4, Math.ceil(boost * 2)), 0.05, v => { boost = v; emit(); });
    hdr.prepend(pick);
    return withAlpha ? [hdr, slider("Alpha", alpha, 0, Math.max(2, Math.ceil(alpha)), 0.02, v => { alpha = v; emit(); })] : [hdr];
  }

  function controls(p, change) {
    if (p.kind === "float") {
      const v = numOr(p.value, 0);
      const max = Math.max(p.name.includes("intensity") ? 10 : 2, Math.ceil(Math.abs(v) * 2));
      const min = v < 0 || p.name.includes("dir") ? Math.min(-2, Math.floor(v * 2)) : 0;
      return [slider("", v, min, max, 0.02, change)];
    }
    if (!MP_VEC[p.kind] || !Array.isArray(p.value)) return [];
    if (isColor(p.kind)) return colorControls(p, change);
    const arr = p.value.slice(0, 2).map(v => numOr(v, 0));
    return arr.map((v, i) => slider(["X", "Y"][i], v, Math.min(-2, Math.floor(v * 2)), Math.max(2, Math.ceil(v * 2)), 0.05, next => {
      arr[i] = next;
      change(arr.slice());
    }));
  }

  function tile(p, o) {
    const matFilter = o.matFilter || "*";
    const undoCalls = collectUndoCalls(o.doc, matFilter, p.name);
    const sources = chosenMaterials(o.doc && o.doc.materials, matFilter)
      .flatMap(m => (m.params || []).filter(x => x && x.name === p.name));
    const differs = key => sources.some(x => JSON.stringify(x[key]) !== JSON.stringify(p[key]));
    const vanilla = valueRow("Vanilla", "vanilla", p.kind, p.vanilla, differs("vanilla") ? " (varies by material)" : "");
    const live = valueRow("Live", "live", p.kind, p.value, differs("value") ? " (varies by material)" : "");
    const mark = mk("span", { className: "sl-badge dirty", text: "Modified", hidden: !p.changed });
    const label = (window.HumanNames && window.HumanNames.field && window.HumanNames.field(p.name)) || p.name;
    const undo = undoCalls.length && o.onUndo ? mk("button", { className: "rc-mini", type: "button", text: "Undo", title: "Put back each material's own vanilla value" }) : null;
    if (undo) undo.addEventListener("click", () => o.onUndo(undoCalls, undo));
    const box = mk("div", { className: "rc-tile" + (p.changed ? " changed" : ""), dataset: { param: p.name } },
      mk("div", { className: "rc-phead" },
        mk("span", { className: "rc-pname", text: label, title: p.name }),
        mk("span", { className: "rc-row" }, mark, mk("span", { className: "rc-kind", text: p.kind || "" }), undo)),
      mk("div", { className: "sl-compare" }, vanilla.row, live.row));
    if (!o.onChange) return box;
    const change = value => {
      live.show(value);
      mark.hidden = false;
      box.classList.add("changed");
      o.onChange({ material: matFilter, param: p.name, value });
    };
    box.append(...controls(p, change));
    return box;
  }

  function renderTiles(el, opts) {
    const o = opts || {};
    const got = filterParams(o.doc && o.doc.materials, o.matFilter, o.showAll, o.query, o.extraMatch);
    const kids = got.list.map(p => tile(p, o));
    el.replaceChildren(...(kids.length ? kids : [mk("div", { className: "sl-empty", text: o.emptyText || "No parameters match." })]));
    return { shown: got.list.length, total: got.total };
  }

  window.MaterialParams = { colorToVec4, vecToHex, filterParams, isEmissiveOrRim, collectUndoCalls, renderTiles };
})();
