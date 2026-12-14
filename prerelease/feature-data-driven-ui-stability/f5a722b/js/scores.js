import { h } from "./dom.js";

const SVG_NS = "http://www.w3.org/2000/svg";
let svg_uid = 0;

function svg_el(tag, attrs, ...kids) {
  const el = document.createElementNS(SVG_NS, tag);
  if (attrs) {
    for (const [k, v] of Object.entries(attrs)) {
      if (v === null || v === undefined || v === false) continue;
      el.setAttribute(k, String(v));
    }
  }
  for (const k of kids.flat(Infinity)) {
    if (k === null || k === undefined || k === false) continue;
    el.append(k);
  }
  return el;
}

export function dice_svg(size = 16) {
  const uid = ++svg_uid;
  const g_top = `d1-top-${uid}`;
  const g_left = `d1-left-${uid}`;
  const g_right = `d1-right-${uid}`;
  const g_red = `d1-red-${uid}`;
  return svg_el(
    "svg",
    {
      viewBox: "0 0 64 64",
      width: size,
      height: size,
      class: "score-icon score-icon-dice",
      "aria-hidden": "true",
    },
    svg_el(
      "defs",
      null,
      svg_el(
        "linearGradient",
        { id: g_top, x1: "0.2", y1: "0.1", x2: "0.85", y2: "0.9" },
        svg_el("stop", { offset: "0%", "stop-color": "#ffffff" }),
        svg_el("stop", { offset: "55%", "stop-color": "#f2eff9" }),
        svg_el("stop", { offset: "100%", "stop-color": "#dfd9ec" }),
      ),
      svg_el(
        "linearGradient",
        { id: g_left, x1: "0", y1: "0", x2: "1", y2: "1" },
        svg_el("stop", { offset: "0%", "stop-color": "#cdc5dc" }),
        svg_el("stop", { offset: "100%", "stop-color": "#a59bb9" }),
      ),
      svg_el(
        "linearGradient",
        { id: g_right, x1: "0", y1: "0", x2: "1", y2: "1" },
        svg_el("stop", { offset: "0%", "stop-color": "#f6f3fb" }),
        svg_el("stop", { offset: "100%", "stop-color": "#d2cae2" }),
      ),
      svg_el(
        "radialGradient",
        { id: g_red, cx: "0.38", cy: "0.32", r: "0.7" },
        svg_el("stop", { offset: "0%", "stop-color": "#ff6b81" }),
        svg_el("stop", { offset: "55%", "stop-color": "#e83b56" }),
        svg_el("stop", { offset: "100%", "stop-color": "#b81d38" }),
      ),
    ),
    svg_el("path", {
      d: "M32 6 C34.4 6 36.2 6.7 37.8 7.7 L53.4 16.6 C55.6 17.9 56.8 19.8 56.8 22.3 L56.8 41.7 C56.8 44.2 55.6 46.1 53.4 47.4 L37.8 56.3 C35.6 57.6 34.4 58 32 58 C29.6 58 28.4 57.6 26.2 56.3 L10.6 47.4 C8.4 46.1 7.2 44.2 7.2 41.7 L7.2 22.3 C7.2 19.8 8.4 17.9 10.6 16.6 L26.2 7.7 C27.8 6.7 29.6 6 32 6 Z",
      fill: "#b4aac8",
    }),
    svg_el("path", {
      d: "M32 7.2 C33.8 7.2 35.3 7.7 36.8 8.6 L52.6 17.7 C54.1 18.6 54.4 19.9 53.1 20.8 L35.2 31.1 C33.3 32.2 30.7 32.2 28.8 31.1 L10.9 20.8 C9.6 19.9 9.9 18.6 11.4 17.7 L27.2 8.6 C28.7 7.7 30.2 7.2 32 7.2 Z",
      fill: `url(#${g_top})`,
    }),
    svg_el("path", {
      d: "M9.6 21.6 C10.4 21.1 11.5 21.3 12.6 22.0 L29.4 31.7 C30.8 32.5 31.4 33.7 31.4 35.4 L31.4 54.4 C31.4 56.0 30.3 56.7 28.8 55.8 L11.4 45.8 C9.5 44.7 8.6 43.1 8.6 40.9 L8.6 23.6 C8.6 22.5 9.0 21.9 9.6 21.6 Z",
      fill: `url(#${g_left})`,
    }),
    svg_el("path", {
      d: "M54.4 21.6 C53.6 21.1 52.5 21.3 51.4 22.0 L34.6 31.7 C33.2 32.5 32.6 33.7 32.6 35.4 L32.6 54.4 C32.6 56.0 33.7 56.7 35.2 55.8 L52.6 45.8 C54.5 44.7 55.4 43.1 55.4 40.9 L55.4 23.6 C55.4 22.5 55.0 21.9 54.4 21.6 Z",
      fill: `url(#${g_right})`,
    }),
    svg_el("ellipse", { cx: "32", cy: "18.8", rx: "5.3", ry: "3.3", fill: `url(#${g_red})` }),
    svg_el("ellipse", { cx: "15.2", cy: "31.5", rx: "2.7", ry: "4.1", transform: "rotate(-12 15.2 31.5)", fill: "#4c3d6e" }),
    svg_el("ellipse", { cx: "24.6", cy: "46.2", rx: "2.7", ry: "4.1", transform: "rotate(-12 24.6 46.2)", fill: "#4c3d6e" }),
    svg_el("ellipse", { cx: "49.5", cy: "31.2", rx: "2.6", ry: "4.0", transform: "rotate(12 49.5 31.2)", fill: "#4c3d6e" }),
    svg_el("ellipse", { cx: "44.0", cy: "38.8", rx: "2.6", ry: "4.0", transform: "rotate(12 44.0 38.8)", fill: "#4c3d6e" }),
    svg_el("ellipse", { cx: "38.5", cy: "46.4", rx: "2.6", ry: "4.0", transform: "rotate(12 38.5 46.4)", fill: "#4c3d6e" }),
  );
}

export function flame_svg(size = 16) {
  const uid = ++svg_uid;
  const g_out = `f10-out-${uid}`;
  const g_core = `f10-core-${uid}`;
  return svg_el(
    "svg",
    {
      viewBox: "0 0 64 64",
      width: size,
      height: size,
      class: "score-icon score-icon-flame",
      "aria-hidden": "true",
    },
    svg_el(
      "defs",
      null,
      svg_el(
        "linearGradient",
        { id: g_out, x1: "0.5", y1: "0", x2: "0.5", y2: "1" },
        svg_el("stop", { offset: "0%", "stop-color": "#ff511f" }),
        svg_el("stop", { offset: "100%", "stop-color": "#c9250e" }),
      ),
      svg_el(
        "radialGradient",
        { id: g_core, cx: "0.5", cy: "0.68", r: "0.52" },
        svg_el("stop", { offset: "0%", "stop-color": "#fff475" }),
        svg_el("stop", { offset: "55%", "stop-color": "#ffbb24" }),
        svg_el("stop", { offset: "100%", "stop-color": "#ff6e14" }),
      ),
    ),
    svg_el("path", {
      d: "M32 5 C36.5 14.5 43.5 22.0 45.2 30.0 C47.6 27.6 49.2 24.4 50.0 21.5 C53.4 28.4 54.0 37.8 50.2 46.2 C46.4 54.4 39.8 58.4 32 58.4 C24.2 58.4 17.6 54.4 13.8 46.2 C10.0 37.8 10.6 28.4 14.0 21.5 C14.8 24.4 16.4 27.6 18.8 30.0 C20.5 22.0 27.5 14.5 32 5 Z",
      fill: `url(#${g_out})`,
    }),
    svg_el("path", {
      d: "M32 19.5 C36.2 27.2 42.8 34.2 42.4 43.4 C42.0 51.0 37.6 55.8 32 55.8 C26.4 55.8 22.0 51.0 21.6 43.4 C21.2 34.2 27.8 27.2 32 19.5 Z",
      fill: `url(#${g_core})`,
    }),
  );
}

export const diceIcon = dice_svg;
export const flameIcon = flame_svg;

function clamp_score(v) {
  const n = Number(v);
  if (!Number.isFinite(n)) return 0;
  return Math.max(0, Math.min(100, Math.round(n)));
}

function entropy_total(entropy) {
  return entropy && typeof entropy.total === "number" ? clamp_score(entropy.total) : 0;
}

function heat_total(heat) {
  return heat && typeof heat.total === "number" ? clamp_score(heat.total) : 0;
}

function entropy_tier(entropy) {
  if (entropy && entropy.tier) return String(entropy.tier);
  const v = entropy_total(entropy);
  if (v <= 0) return "Default";
  if (v <= 15) return "Mild";
  if (v <= 35) return "Standard";
  if (v <= 55) return "Spicy";
  if (v <= 79) return "Chaos";
  return "Maximum";
}

function heat_tier(heat) {
  if (heat && heat.tier) return String(heat.tier);
  const v = heat_total(heat);
  if (v <= 0) return "Vanilla";
  if (v <= 15) return "Mild";
  if (v <= 35) return "Spicy";
  if (v <= 55) return "Brutal";
  if (v <= 79) return "Nightmare";
  return "Inferno";
}

function badge_upper(badge, kind) {
  if (!badge) return 0;
  const raw = badge.is_toggle
    ? kind === "entropy"
      ? badge.active_entropy
      : badge.active_heat
    : kind === "entropy"
      ? badge.entropy_max
      : badge.heat_max;
  const v = Number(raw) || 0;
  return v > 0 ? v : 0;
}

export function score_tip_badges(badge) {
  const ent = badge_upper(badge, "entropy");
  const heat = badge_upper(badge, "heat");
  if (!ent && !heat) return null;
  const pills = [];
  if (ent > 0) {
    pills.push(
      h(
        "span",
        { class: "tip-score-pill tip-score-entropy", title: `Entropy: +${ent}` },
        dice_svg(13),
        h("span", null, `+${ent}`),
      ),
    );
  }
  if (heat > 0) {
    pills.push(
      h(
        "span",
        { class: "tip-score-pill tip-score-heat", title: `Heat: +${heat}` },
        flame_svg(13),
        h("span", null, `+${heat}`),
      ),
    );
  }
  return h("div", { class: "tip-scores" }, pills);
}

export function create_score_button(on_open) {
  const ent_num = h("span", { class: "sb-num" }, "0");
  const heat_num = h("span", { class: "sb-num" }, "0");
  const ent_pair = h("span", { class: "sb-pair sb-ent" }, dice_svg(15), ent_num);
  const heat_pair = h("span", { class: "sb-pair sb-heat" }, flame_svg(15), heat_num);
  const btn = h(
    "button",
    {
      type: "button",
      id: "score-top-btn",
      class: "btn score-btn",
      title: "Heat / Entropy",
      "aria-label": "Heat / Entropy",
      onclick: () => {
        if (typeof on_open === "function") on_open();
      },
    },
    ent_pair,
    heat_pair,
  );

  let prev_ent = null;
  let prev_heat = null;
  const bubble_state = {
    ent: { acc: 0, timer: null, host: ent_pair },
    heat: { acc: 0, timer: null, host: heat_pair },
  };

  function spawn_bubble(kind, delta) {
    if (!delta) return;
    const host = bubble_state[kind].host;
    const dir = delta > 0 ? "up" : "down";
    const el = h(
      "span",
      { class: `delta-bubble ${kind}-${dir}`, "aria-hidden": "true" },
      delta > 0 ? `+${delta}` : String(delta),
    );
    host.append(el);
    let gone = false;
    const cleanup = () => {
      if (gone) return;
      gone = true;
      if (typeof el.remove === "function") el.remove();
    };
    el.addEventListener("animationend", cleanup);
    setTimeout(cleanup, 1100);
  }

  function queue_bubble(kind, delta, immediate) {
    if (!delta) return;
    const st = bubble_state[kind];
    if (immediate) {
      if (st.timer) {
        clearTimeout(st.timer);
        st.timer = null;
      }
      const total = st.acc + delta;
      st.acc = 0;
      spawn_bubble(kind, total);
      return;
    }
    st.acc += delta;
    if (st.timer) clearTimeout(st.timer);
    st.timer = setTimeout(() => {
      const total = st.acc;
      st.acc = 0;
      st.timer = null;
      spawn_bubble(kind, total);
    }, 500);
  }

  return {
    el: btn,
    update(heat, entropy, opts = {}) {
      const has_data = Boolean(heat || entropy);
      const ent = entropy_total(entropy);
      const ht = heat_total(heat);
      const immediate = opts.immediate !== false;
      const silent = Boolean(opts.silent);
      if (!silent && has_data) {
        if (prev_ent !== null && ent !== prev_ent) queue_bubble("ent", ent - prev_ent, immediate);
        if (prev_heat !== null && ht !== prev_heat) queue_bubble("heat", ht - prev_heat, immediate);
      }
      if (has_data) {
        prev_ent = ent;
        prev_heat = ht;
      }
      ent_num.textContent = String(ent);
      heat_num.textContent = String(ht);
    },
    set_open(open) {
      btn.classList.toggle("active-open", Boolean(open));
    },
  };
}

export function score_badges(heat, entropy, on_open) {
  const ent = entropy_total(entropy);
  const ht = heat_total(heat);
  return h(
    "button",
    {
      type: "button",
      class: "btn score-btn",
      title: "Heat / Entropy",
      "aria-label": "Heat / Entropy",
      onclick: () => {
        if (typeof on_open === "function") on_open();
      },
    },
    h("span", { class: "sb-pair sb-ent" }, dice_svg(15), h("span", { class: "sb-num" }, String(ent))),
    h("span", { class: "sb-pair sb-heat" }, flame_svg(15), h("span", { class: "sb-num" }, String(ht))),
  );
}

let active_modal = null;

export function open_score_modal(heat, entropy) {
  if (active_modal) active_modal.open(heat, entropy);
}

export function create_score_modal(opts = {}) {
  const show_check = h("input", { type: "checkbox", id: "iw-show-in-game" });
  show_check.addEventListener("change", () => {
    if (typeof opts.set_show_in_game === "function") opts.set_show_in_game(Boolean(show_check.checked));
  });

  const ent_tier_el = h("span", { class: "tier-badge ent" }, "Default");
  const ent_num_el = h("span", { class: "thermo-num" }, "0");
  const ent_fill_el = h("div", { class: "thermo-fill ent" });

  const heat_tier_el = h("span", { class: "tier-badge heat" }, "Vanilla");
  const heat_num_el = h("span", { class: "thermo-num" }, "0");
  const heat_fill_el = h("div", { class: "thermo-fill heat" });

  const close_btn = h(
    "button",
    { type: "button", class: "iw-close", "aria-label": "Close" },
    "\u00d7",
  );

  const toggle_box = h(
    "div",
    { class: "iw-toggle-box" },
    h(
      "label",
      { class: "iw-check-row", for: "iw-show-in-game" },
      show_check,
      h("span", null, "Show my score in-game"),
    ),
    h("p", { class: "iw-sub" }, "You can adjust in-game visibility with the game's view mode settings."),
  );

  const ent_card = h(
    "div",
    { class: "thermo-card" },
    h(
      "div",
      { class: "thermo-top" },
      h("span", { class: "thermo-name" }, dice_svg(18), h("span", null, "Entropy")),
      h("span", { class: "thermo-tier" }, ent_tier_el, ent_num_el),
    ),
    h(
      "div",
      { class: "thermo-wrap" },
      h("div", { class: "thermo-bulb ent" }),
      h("div", { class: "thermo-tube" }, ent_fill_el, h("div", { class: "thermo-ticks" })),
    ),
    h("div", { class: "thermo-ends" }, h("span", null, "0"), h("span", null, "100")),
  );

  const heat_card = h(
    "div",
    { class: "thermo-card" },
    h(
      "div",
      { class: "thermo-top" },
      h("span", { class: "thermo-name" }, flame_svg(18), h("span", null, "Heat")),
      h("span", { class: "thermo-tier" }, heat_tier_el, heat_num_el),
    ),
    h(
      "div",
      { class: "thermo-wrap" },
      h("div", { class: "thermo-bulb heat" }),
      h("div", { class: "thermo-tube" }, heat_fill_el, h("div", { class: "thermo-ticks" })),
    ),
    h("div", { class: "thermo-ends" }, h("span", null, "0"), h("span", null, "100")),
  );

  const dialog = h(
    "div",
    { class: "info-win", role: "dialog", "aria-modal": "true", "aria-labelledby": "iw-title" },
    h(
      "div",
      { class: "iw-head" },
      h(
        "div",
        null,
        h("h2", { id: "iw-title" }, "Entropy and Heat"),
        h(
          "p",
          { class: "iw-tagline" },
          "Entropy increases the more you randomise. Make things harder to turn up the heat. Try beat your previous best!",
        ),
      ),
      close_btn,
    ),
    h(
      "div",
      { class: "iw-body" },
      h("p", { class: "iw-how" }, "Change settings to increase (or decrease) your Heat and Entropy scores."),
      toggle_box,
      h("div", { class: "thermo-list" }, ent_card, heat_card),
    ),
    h("div", { class: "iw-foot" }, "Also shows death-count on death, and after final credits roll."),
  );

  const backdrop = h("div", { class: "modal-backdrop", id: "score-modal", hidden: true }, dialog);

  function sync_checkbox() {
    if (typeof opts.get_show_in_game === "function") {
      show_check.checked = Boolean(opts.get_show_in_game());
    }
  }

  function update(heat, entropy) {
    const ent = entropy_total(entropy);
    const ht = heat_total(heat);
    ent_num_el.textContent = String(ent);
    heat_num_el.textContent = String(ht);
    ent_tier_el.textContent = entropy_tier(entropy);
    heat_tier_el.textContent = heat_tier(heat);
    ent_fill_el.style.width = `${ent}%`;
    heat_fill_el.style.width = `${ht}%`;
    sync_checkbox();
  }

  function close() {
    if (backdrop.hidden) return;
    backdrop.hidden = true;
    if (typeof opts.on_toggle === "function") opts.on_toggle(false);
  }

  function open(heat, entropy) {
    update(heat, entropy);
    backdrop.hidden = false;
    if (typeof opts.on_toggle === "function") opts.on_toggle(true);
  }

  close_btn.addEventListener("click", close);
  backdrop.addEventListener("click", (e) => {
    if (e.target === backdrop) close();
  });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && !backdrop.hidden) close();
  });

  const api = {
    el: backdrop,
    checkbox: show_check,
    open,
    close,
    update,
    sync_checkbox,
    is_open: () => !backdrop.hidden,
  };
  active_modal = api;
  return api;
}
