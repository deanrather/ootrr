import { h } from "./dom.js";
import { max_of, dep_text, effective, same, clone } from "./rules.js";
import { post } from "./api.js";
import { state, touch } from "./store.js";
import { tip_button } from "./tooltip.js";
import { icon } from "./icons.js";
import { experimental_reason, setting_flairs, RANDOM_GATES, pick_random_items, pick_random_songs } from "./meta.js";

const NS = "http://www.w3.org/2000/svg";
export const RANDOM_VAL = "__random__";

export function reset_icon() {
  const svg = document.createElementNS(NS, "svg");
  svg.setAttribute("viewBox", "0 0 16 16");
  svg.setAttribute("fill", "none");
  svg.setAttribute("stroke", "currentColor");
  svg.setAttribute("stroke-width", "1.8");
  svg.setAttribute("stroke-linecap", "round");
  svg.setAttribute("stroke-linejoin", "round");
  svg.setAttribute("aria-hidden", "true");
  for (const d of ["M3 8a5 5 0 1 0 1.6-3.7", "M2.6 2v3.3h3.3"]) {
    const p = document.createElementNS(NS, "path");
    p.setAttribute("d", d);
    svg.append(p);
  }
  return svg;
}

export function marked(text, terms) {
  const t = (terms || []).filter(Boolean);
  if (!t.length) return [text];
  const esc = t.map((x) => x.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
  const re = new RegExp(`(${esc.join("|")})`, "gi");
  return String(text).split(re).map((part, i) => (i % 2 ? h("mark", null, part) : part));
}

function shown(s, v) {
  if (s.id === "trials" && Number(v) === 0) return "0 (Dispelled)";
  return s.times ? `${Number(v) / s.times}x` : String(v);
}

function tip_content(s, vals) {
  return () => {
    const kids = [h("div", { class: "tiptext" }, s.tip)];
    const exp = experimental_reason(s, vals()[s.id]);
    if (exp) kids.push(h("div", { class: "tip-exp" }, `Experimental · ${exp}`));
    const cs = (s.choices || []).filter((c) => c.tip);
    if (s.kind === "choice" && cs.length) kids.push(h("dl", null, cs.map((c) => [h("dt", null, c.label), h("dd", null, c.tip)])));
    if (s.kind === "number") kids.push(h("dl", null, h("dd", null, `Range: ${shown(s, s.min)} to ${shown(s, max_of(s, vals()))}. Default: ${shown(s, s.default)}.`)));
    return kids;
  };
}

function set_gate_random(id, on) {
  state.rolls = state.rolls || { gates: {} };
  state.rolls.gates = state.rolls.gates || {};
  if (on) state.rolls.gates[id] = true;
  else delete state.rolls.gates[id];
  touch();
}

function is_gate_random(id) {
  return Boolean(state.rolls && state.rolls.gates && state.rolls.gates[id]);
}

function toggle_random(s, ctx, terms) {
  const labels = s.id === "gerudo_bridge_open"
    ? [["false", "Vanilla"], ["true", "Repaired"], [RANDOM_VAL, "Random"]]
    : s.id === "jabu_open"
    ? [["false", "Closed"], ["true", "Open"], [RANDOM_VAL, "Random"]]
    : [["false", "Off"], ["true", "On"], [RANDOM_VAL, "Random"]];
  const sel = h(
    "select",
    {
      id: `c_${s.id}`,
      onchange: () => {
        if (sel.value === RANDOM_VAL) {
          set_gate_random(s.id, true);
          ctx.sync_only ? ctx.sync_only() : ctx.set(s.id, s.default);
        } else {
          set_gate_random(s.id, false);
          ctx.set(s.id, sel.value === "true");
        }
      },
    },
    labels.map(([id, lab]) => h("option", { value: id }, lab)),
  );
  return {
    label: h("label", { for: `c_${s.id}` }, marked(s.label, terms)),
    body: sel,
    sync(v, on) {
      sel.value = is_gate_random(s.id) ? RANDOM_VAL : v ? "true" : "false";
      sel.disabled = !on;
    },
  };
}

function toggle(s, ctx, terms) {
  if (RANDOM_GATES[s.id]) return toggle_random(s, ctx, terms);
  const box = h("input", { type: "checkbox", id: `c_${s.id}`, class: "zn-chk-inp", onchange: () => ctx.set(s.id, box.checked) });
  return {
    label: h("label", { class: "chk zn-switch", for: `c_${s.id}` }, box, h("span", { class: "zn-track", "aria-hidden": "true" }), h("span", { class: "zn-lbl" }, marked(s.label, terms))),
    body: null,
    sync(v, on) {
      box.checked = v === true;
      box.disabled = !on;
    },
  };
}

function choice(s, ctx, terms) {
  const canRandom = Boolean(RANDOM_GATES[s.id]);
  const opts = s.choices.map((c) => h("option", { value: c.id }, c.label));
  if (canRandom) opts.push(h("option", { value: RANDOM_VAL }, "Random (Fate Decides)"));
  const sel = h(
    "select",
    {
      id: `c_${s.id}`,
      onchange: () => {
        if (canRandom && sel.value === RANDOM_VAL) {
          set_gate_random(s.id, true);
          if (ctx.sync_only) ctx.sync_only();
          return;
        }
        if (canRandom) set_gate_random(s.id, false);
        ctx.set(s.id, sel.value);
      },
    },
    opts,
  );
  return {
    label: h("label", { for: `c_${s.id}` }, marked(s.label, terms)),
    body: sel,
    sync(v, on) {
      sel.value = canRandom && is_gate_random(s.id) ? RANDOM_VAL : v;
      sel.disabled = !on;
    },
  };
}

function number(s, ctx, terms) {
  const canRandom = Boolean(RANDOM_GATES[s.id]);
  const val = h("span", { class: "val" });
  const step = s.step || 1;
  const range = h("input", { type: "range", id: `c_${s.id}`, min: s.min, max: s.max, step: String(step) });
  range.addEventListener("input", () => (val.textContent = shown(s, range.value)));
  range.addEventListener("change", () => {
    if (canRandom) set_gate_random(s.id, false);
    const n = Number.parseInt(range.value, 10);
    if (s.id === "trials") {
      state.vals.skip_ganon_trials = false;
    }
    ctx.set(s.id, n);
  });
  const less = h("button", { type: "button", class: "btn zn-step-btn", "aria-label": `Decrease ${s.label}` }, "\u2212");
  const more = h("button", { type: "button", class: "btn zn-step-btn", "aria-label": `Increase ${s.label}` }, "+");
  let now = s.default;
  let top = s.max;
  less.onclick = () => {
    if (canRandom) set_gate_random(s.id, false);
    if (s.id === "trials") state.vals.skip_ganon_trials = false;
    ctx.set(s.id, Math.max(s.min, now - step));
  };
  more.onclick = () => {
    if (canRandom) set_gate_random(s.id, false);
    if (s.id === "trials") state.vals.skip_ganon_trials = false;
    ctx.set(s.id, Math.min(top, now + step));
  };
  let rndBtn = null;
  if (canRandom) {
    rndBtn = h("button", {
      type: "button",
      class: "btn small zn-rnd-btn",
      title: "Roll a random count for each seed",
      onclick: () => {
        const next = !is_gate_random(s.id);
        set_gate_random(s.id, next);
        if (s.id === "trials") state.vals.skip_ganon_trials = false;
        if (ctx.sync_only) ctx.sync_only();
      },
    }, icon("dice", "zi sm"), "Random");
  }
  return {
    label: h("label", { for: `c_${s.id}` }, marked(s.label, terms), ": ", val),
    body: h("div", { class: "sl" }, less, range, more, rndBtn),
    sync(v, on, vals) {
      const m = max_of(s, vals);
      const isR = canRandom && is_gate_random(s.id);
      const effV = s.id === "trials" && vals.skip_ganon_trials ? 0 : v;
      now = effV;
      top = m;
      range.max = m;
      range.value = effV;
      val.textContent = isR ? "Random (0–6)" : shown(s, effV);
      range.disabled = !on || isR;
      less.disabled = !on || isR || effV <= s.min;
      more.disabled = !on || isR || effV >= m;
      if (rndBtn) {
        rndBtn.disabled = !on;
        rndBtn.setAttribute("aria-pressed", String(isR));
        rndBtn.classList.toggle("active", isR);
      }
    },
  };
}

function multi(s, ctx, terms) {
  const boxes = new Map();
  const count = h("span", { class: "zn-mcount" });
  const grid = h(
    "div",
    { class: "cgrid" },
    s.choices.map((c) => {
      const b = h("input", { type: "checkbox", value: c.id });
      boxes.set(c.id, b);
      b.addEventListener("change", () => ctx.set(s.id, [...boxes].filter(([, x]) => x.checked).map(([k]) => k)));
      return h("label", { class: "chk zn-pill-chk", title: c.tip || null }, b, h("span", null, marked(c.label, terms)));
    }),
  );
  const allBtn = h("button", { type: "button", class: "btn small quiet", onclick: () => ctx.set(s.id, s.choices.map((c) => c.id)) }, "All");
  const clear = h("button", { type: "button", class: "btn small quiet", onclick: () => ctx.set(s.id, []) }, "Clear");
  let rollBtn = null;
  if (s.id === "starting_items" || s.id === "starting_songs") {
    rollBtn = h("button", {
      type: "button",
      class: "btn small",
      title: `Roll a random handful of ${s.id === "starting_songs" ? "songs" : "items"} right now`,
      onclick: () => {
        const rng = () => Math.random();
        const forbid = new Set(state.vals.skip_child_zelda ? ["zeldas_letter", "zeldas_lullaby"] : []);
        const picked = s.id === "starting_songs"
          ? pick_random_songs(state.schema, 3, [], forbid, rng)
          : pick_random_items(state.schema, 4, [], forbid, rng);
        ctx.set(s.id, picked);
      },
    }, icon("dice", "zi sm"), "Roll");
  }
  return {
    label: h("span", null, marked(s.label, terms)),
    after: h("span", { class: "zn-macts" }, count, rollBtn, allBtn, clear),
    body: grid,
    sync(v, on) {
      for (const [k, b] of boxes) {
        b.checked = v.includes(k);
        b.disabled = !on;
        b.parentElement.classList.toggle("on", b.checked);
      }
      allBtn.disabled = !on || v.length === s.choices.length;
      clear.disabled = !on || v.length === 0;
      if (rollBtn) rollBtn.disabled = !on;
      count.textContent = `${v.length} / ${s.choices.length}`;
    },
  };
}

function exclusions(s, ctx, ta, hint) {
  const find = h("input", { type: "text", placeholder: "Search Hyrule's chests & checks — click or drag to seal…", autocomplete: "off", spellcheck: "false" });
  const pool = h("ul", { class: "excl-pool" });
  const chosen = h("ul", { class: "excl-chosen" });
  const msg = h("div", { class: "hint" });
  let all = [];
  let have = [];
  const commit = (v) => {
    have = v;
    ctx.set(s.id, v);
  };
  const add = (n) => {
    if (have.some((x) => x.toLowerCase() === n.toLowerCase())) return;
    if (have.length >= s.max_items) return void (msg.textContent = `The seal holds at most ${s.max_items} locations.`);
    msg.textContent = "";
    commit([...have, n]);
  };
  const AREA_PREFIX = [
    ["kf ", "kokiri forest "], ["lw ", "lost woods "], ["sfm ", "sacred forest meadow "],
    ["hf ", "hyrule field "], ["lh ", "lake hylia "], ["gv ", "gerudo valley "],
    ["gf ", "gerudo fortress "], ["hc ", "hyrule castle "], ["kak ", "kakariko village "],
    ["dmt ", "death mountain trail "], ["dmc ", "death mountain crater "], ["gc ", "goron city "],
    ["zr ", "zoras river "], ["zd ", "zoras domain "], ["zf ", "zoras fountain "],
    ["llr ", "lon lon ranch "], ["tot ", "temple of time "], ["gtg ", "gerudo training ground "],
  ];
  const hay_of = (n) => {
    const low = n.toLowerCase();
    for (const [p, full] of AREA_PREFIX) if (low.startsWith(p)) return `${low} ${full}`;
    return low;
  };
  const draw = () => {
    const q = find.value.trim().toLowerCase();
    const rows = all.filter((n) => !have.includes(n) && (!q || hay_of(n).includes(q))).slice(0, 60);
    pool.replaceChildren(
      ...rows.map((n) => {
        const li = h("li", { draggable: "true", title: "Click or drag to exclude this check" }, n);
        li.ondragstart = (e) => e.dataTransfer.setData("text/plain", n);
        li.onclick = () => add(n);
        return li;
      }),
    );
    chosen.replaceChildren(
      ...have.map((n) => {
        const b = h("button", { type: "button", class: "btn quiet small", "aria-label": `Unseal ${n}` }, "Remove");
        b.onclick = () => commit(have.filter((x) => x !== n));
        return h("li", null, h("span", null, n), b);
      }),
    );
  };
  const zone = h("div", { class: "excl-zone" }, chosen);
  zone.ondragover = (e) => {
    e.preventDefault();
    zone.classList.add("over");
  };
  zone.ondragleave = () => zone.classList.remove("over");
  zone.ondrop = (e) => {
    e.preventDefault();
    zone.classList.remove("over");
    const n = e.dataTransfer.getData("text/plain").trim();
    if (n) add(n);
  };
  find.oninput = draw;
  find.onfocus = async () => {
    if (all.length) return;
    try {
      const r = await post("/api/plando/options", { settings: effective(state.schema, state.vals) });
      all = r.locations;
      draw();
    } catch (e) {
      msg.textContent = `Could not consult the world map: ${e.message}`;
    }
  };
  const det = h("details", { class: "fold" }, h("summary", null, "Edit list as plain text"), ta, hint);
  return {
    el: h("div", { class: "excl" }, find, pool, h("div", { class: "hint" }, "Excluded checks will never hold vital quest items — only rupees, ammo, or trinkets."), zone, msg, det),
    sync(v) {
      have = v.slice();
      draw();
    },
  };
}

function list(s, ctx, terms) {
  const ta = h("textarea", {
    id: `c_${s.id}`,
    "aria-label": s.label,
    spellcheck: "false",
    rows: "4",
    placeholder: "One Hyrule location per line",
    onchange: () => {
      const items = ta.value.split("\n").map((x) => x.trim()).filter((x) => x.length > 0);
      ctx.set(s.id, items);
    },
  });
  const hint = h("div", { class: "hint" });
  const x = s.id === "disabled_locations" ? exclusions(s, ctx, ta, hint) : null;
  return {
    label: h("span", null, marked(s.label, terms)),
    body: x ? x.el : h("div", null, ta, hint),
    sync(v, on) {
      if (document.activeElement !== ta) ta.value = v.join("\n");
      ta.disabled = !on;
      hint.textContent = `Up to ${s.max_items} locations. Use letters, digits, spaces, and _ . : ' ( ) / - only.`;
      if (x) x.sync(v);
    },
  };
}

const KINDS = { toggle, choice, number, multi, list };

export const is_wide = (s) => s.kind === "multi" || s.kind === "list";

export function exp_badge(reason) {
  if (!reason) return null;
  return h("span", { class: "zn-badge exp", title: reason }, icon("flask", "zi xs"), "Experimental");
}

export function flair_badges(s, val) {
  return setting_flairs(s, val).map((f) =>
    h("span", { class: `zn-badge ${f.kind}`, title: f.tip },
      f.kind === "exp" ? icon("flask", "zi xs") : f.kind === "new" ? icon("spark", "zi xs") : null,
      f.label),
  );
}

export function make_row(schema, s, ctx, opts = {}) {
  let vals = {};
  const c = KINDS[s.kind](s, ctx, opts.terms);
  const rst = h("button", { type: "button", class: "dot", title: "Changed from default — click to restore", "aria-label": `Restore ${s.label} to default`, hidden: true }, reset_icon());
  rst.onclick = () => {
    if (RANDOM_GATES[s.id]) set_gate_random(s.id, false);
    if (s.id === "trials") state.vals.skip_ganon_trials = false;
    ctx.set(s.id, clone(s.default));
  };
  const expSlot = h("span", { class: "zn-exp-slot" });
  const why = h("div", { class: "why" });
  const head = h("div", { class: "wl" }, c.label, tip_button(s.label, tip_content(s, () => vals)), expSlot, rst);
  const top = c.after ? h("div", { class: "cbar" }, head, c.after) : head;
  const el = h("div", { class: `w${is_wide(s) ? " wide" : ""}`, "data-id": s.id, "data-kind": s.kind }, top, c.body, why, opts.note ? h("div", { class: "hitnote" }, opts.note) : null);
  return {
    s,
    el,
    sync(eff, on, extraLock = false) {
      vals = eff;
      const isR = Boolean(RANDOM_GATES[s.id] && is_gate_random(s.id));
      const locked = Boolean(s.unsupported) && same(eff[s.id], s.default);
      const can = on && !locked && !extraLock;
      c.sync(eff[s.id], can, eff);
      el.classList.toggle("off", !on || locked);
      el.classList.toggle("preset-locked", Boolean(extraLock));
      el.classList.toggle("is-random", isR);
      const hideTrial = s.id === "trials" ? false : !on && s.kind === "number" && !opts.keep;
      el.hidden = hideTrial;
      const effChanged = isR || !same(eff[s.id], s.default);
      rst.hidden = !can || !effChanged;
      expSlot.replaceChildren(...flair_badges(s, eff[s.id]));
      if (!on) why.textContent = `Requires ${dep_text(schema, s)}`;
      else if (locked) why.textContent = "Sealed in this version — only the default is woven.";
      else if (s.unsupported) why.textContent = "Sealed in this version — restore its default before forging.";
      else why.textContent = "";
    },
  };
}
