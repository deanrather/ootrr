import { h } from "./dom.js";

const SVG_NS = "http://www.w3.org/2000/svg";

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

export function skull_svg(size = 16) {
  return svg_el(
    "svg",
    {
      viewBox: "0 0 24 24",
      width: size,
      height: size,
      class: "score-icon score-icon-skull",
      "aria-hidden": "true",
    },
    svg_el("path", {
      d: "M12 2.4C6.7 2.4 3.2 6 3.2 10.6c0 2.8 1.4 5 3.6 6.2v2.8c0 1.2.9 2 2.1 2h6.2c1.2 0 2.1-.8 2.1-2v-2.8c2.2-1.2 3.6-3.4 3.6-6.2C20.8 6 17.3 2.4 12 2.4z",
      fill: "#f7f4fb",
    }),
    svg_el("path", {
      d: "M4.1 12.2c.7 2.4 2.2 3.7 3.4 4.3v3.1c0 .7.5 1.2 1.3 1.2h6.4c.8 0 1.3-.5 1.3-1.2v-3.1c1.6-.9 2.9-2.3 3.4-4.5-.8 2.8-3 4-4.4 4.2v2.4c0 .6-.5 1-1.2 1H9.7c-.7 0-1.2-.4-1.2-1v-2.4c-1.5-.3-3.5-1.6-4.4-4z",
      fill: "#d7d0e8",
    }),
    svg_el("path", {
      d: "M12 2.4C6.7 2.4 3.2 6 3.2 10.6c0 2.8 1.4 5 3.6 6.2v2.8c0 1.2.9 2 2.1 2h6.2c1.2 0 2.1-.8 2.1-2v-2.8c2.2-1.2 3.6-3.4 3.6-6.2C20.8 6 17.3 2.4 12 2.4z",
      fill: "none",
      stroke: "#4d4660",
      "stroke-width": "1.25",
      "stroke-linejoin": "round",
    }),
    svg_el("ellipse", { cx: "8.4", cy: "11.3", rx: "2.35", ry: "2.45", fill: "#261f36" }),
    svg_el("ellipse", { cx: "15.6", cy: "11.3", rx: "2.35", ry: "2.45", fill: "#261f36" }),
    svg_el("path", { d: "M12 13.7l-1.45 2.55q1.45.55 2.9 0z", fill: "#261f36" }),
    svg_el("path", {
      d: "M10 18.4v3M14 18.4v3",
      fill: "none",
      stroke: "#4d4660",
      "stroke-width": "1.25",
      "stroke-linecap": "round",
    }),
  );
}

export function dice_svg(size = 16) {
  return svg_el(
    "svg",
    {
      viewBox: "0 0 24 24",
      width: size,
      height: size,
      class: "score-icon score-icon-dice",
      "aria-hidden": "true",
    },
    svg_el("path", { d: "M12 2.4L20.4 7L12 11.6L3.6 7Z", fill: "#f7f5fc" }),
    svg_el("path", { d: "M3.6 7L12 11.6V21.4L3.6 16.6Z", fill: "#c8c2dc" }),
    svg_el("path", { d: "M20.4 7L12 11.6V21.4L20.4 16.6Z", fill: "#e4dff1" }),
    svg_el("path", {
      d: "M3.6 7L12 11.6L20.4 7M12 11.6V21.4",
      fill: "none",
      stroke: "#9e96b8",
      "stroke-width": "0.85",
      "stroke-linejoin": "round",
    }),
    svg_el("path", {
      d: "M12 2.4L20.4 7V16.6L12 21.4L3.6 16.6V7Z",
      fill: "none",
      stroke: "#4d4660",
      "stroke-width": "1.2",
      "stroke-linejoin": "round",
    }),
    svg_el("ellipse", { cx: "12", cy: "7", rx: "1.65", ry: "1.05", fill: "#3b2d52" }),
    svg_el("ellipse", { cx: "6.3", cy: "11.5", rx: "1.0", ry: "1.35", transform: "rotate(-24 6.3 11.5)", fill: "#2c253b" }),
    svg_el("ellipse", { cx: "9.4", cy: "16.5", rx: "1.0", ry: "1.35", transform: "rotate(-24 9.4 16.5)", fill: "#2c253b" }),
    svg_el("ellipse", { cx: "18.0", cy: "11.3", rx: "1.0", ry: "1.35", transform: "rotate(24 18.0 11.3)", fill: "#2c253b" }),
    svg_el("ellipse", { cx: "16.1", cy: "14.2", rx: "1.0", ry: "1.35", transform: "rotate(24 16.1 14.2)", fill: "#2c253b" }),
    svg_el("ellipse", { cx: "14.2", cy: "17.1", rx: "1.0", ry: "1.35", transform: "rotate(24 14.2 17.1)", fill: "#2c253b" }),
  );
}

export const diceIcon = dice_svg;
export const skullIcon = skull_svg;

function format_signed(n) {
  const v = Number(n) || 0;
  return v > 0 ? `+${v}` : String(v);
}

function format_tenths(tenths) {
  const n = Number(tenths) || 0;
  const sign = n > 0 ? "+" : n < 0 ? "-" : "";
  const abs = Math.abs(n);
  const whole = Math.floor(abs / 10);
  const frac = abs % 10;
  return frac === 0 ? `${sign}${whole}` : `${sign}${whole}.${frac}`;
}

function badge_text(badge, kind) {
  if (!badge) return "";
  if (badge.is_toggle) {
    const v = Number(kind === "entropy" ? badge.active_entropy : badge.active_heat) || 0;
    return v === 0 ? "" : format_signed(v);
  }
  const lo = Number(kind === "entropy" ? badge.entropy_min : badge.heat_min) || 0;
  const hi = Number(kind === "entropy" ? badge.entropy_max : badge.heat_max) || 0;
  if (lo === 0 && hi === 0) return "";
  if (badge.is_list) {
    const v = lo !== 0 ? lo : hi;
    return `${format_signed(v)} / item`;
  }
  if (lo === hi) return format_signed(lo);
  return `${format_signed(lo)} \u2013 ${format_signed(hi)}`;
}

export function score_tip_badges(badge) {
  const ent = badge_text(badge, "entropy");
  const heat = badge_text(badge, "heat");
  if (!ent && !heat) return null;
  const pills = [];
  if (ent) {
    pills.push(
      h(
        "span",
        { class: "tip-score-pill tip-score-entropy", title: `Entropy impact: ${ent}` },
        dice_svg(12),
        h("span", null, ent),
      ),
    );
  }
  if (heat) {
    pills.push(
      h(
        "span",
        { class: "tip-score-pill tip-score-heat", title: `Heat impact: ${heat}` },
        skull_svg(12),
        h("span", null, heat),
      ),
    );
  }
  return h("div", { class: "tip-scores" }, pills);
}

export function score_badges(heat, entropy, on_open) {
  const ent_total = entropy && typeof entropy.total === "number" ? entropy.total : 0;
  const ent_tier = entropy && entropy.tier ? ` (${entropy.tier})` : "";
  const heat_total = heat && typeof heat.total === "number" ? heat.total : 0;
  const heat_tier = heat && heat.tier ? ` (${heat.tier})` : "";
  const heat_hidden = !heat || heat.total === 0;
  const open = () => {
    if (typeof on_open === "function") on_open();
  };

  const ent_btn = h(
    "button",
    {
      type: "button",
      class: "btn small score-badge score-entropy",
      title: `Entropy ${ent_total}${ent_tier}. View score breakdown.`,
      onclick: open,
    },
    dice_svg(14),
    h("span", null, `Entropy ${ent_total}`),
  );

  const heat_btn = h(
    "button",
    {
      type: "button",
      class: "btn small score-badge score-heat",
      hidden: heat_hidden,
      title: `Heat ${heat_total}${heat_tier}. View score breakdown.`,
      onclick: open,
    },
    skull_svg(14),
    h("span", null, `Heat ${heat_total}`),
  );

  return h("div", { class: "score-badges row gap-s" }, ent_btn, heat_btn);
}

function entropy_card(entropy) {
  const total = entropy && typeof entropy.total === "number" ? entropy.total : 0;
  const tier = (entropy && entropy.tier) || "Default";
  const categories = Array.isArray(entropy && entropy.categories) ? entropy.categories : [];
  const factors = Array.isArray(entropy && entropy.factors) ? entropy.factors : [];
  const cat_labels = new Map(categories.map((c) => [c.id, c.label]));

  const cat_list = categories.length
    ? h(
        "dl",
        { class: "kv score-cats" },
        categories.map((c) => [
          h("dt", null, c.label),
          h("dd", { class: "mono" }, String(c.points)),
        ]),
      )
    : h("p", { class: "muted small" }, "No category summary available yet.");

  const factor_block = factors.length
    ? h(
        "div",
        { class: "table-wrap" },
        h(
          "table",
          { class: "score-table" },
          h(
            "thead",
            null,
            h(
              "tr",
              null,
              h("th", null, "Setting"),
              h("th", null, "Area"),
              h("th", null, "Entropy"),
            ),
          ),
          h(
            "tbody",
            null,
            factors.map((f) =>
              h(
                "tr",
                { "data-factor": f.id },
                h("td", null, f.label),
                h("td", { class: "muted" }, cat_labels.get(f.category) || f.category),
                h("td", { class: "mono" }, typeof f.points === "number" ? format_signed(f.points) : format_tenths(f.tenths)),
              ),
            ),
          ),
        ),
      )
    : h("p", { class: "muted small" }, "No active shuffle factors are raising or lowering Entropy right now.");

  return h(
    "section",
    { class: "card stack score-card score-card-entropy" },
    h(
      "div",
      { class: "row between" },
      h("h3", { class: "row gap-s" }, dice_svg(18), h("span", null, "Entropy")),
      h("span", { class: "badge mono" }, `${total} · ${tier}`),
    ),
    h("p", { class: "muted small" }, "Measures how scrambled the world, item pool, routing, logic, and goals are."),
    cat_list,
    h("h4", null, "Active factors"),
    factor_block,
  );
}

function heat_card(heat) {
  const total = heat && typeof heat.total === "number" ? heat.total : 0;
  const tier = (heat && heat.tier) || "Vanilla";
  const lines = Array.isArray(heat && heat.lines) ? heat.lines : [];

  const body =
    !lines.length
      ? h(
          "p",
          { class: "notice info" },
          "Heat is 0 (Vanilla). No combat or survival modifiers are active, and the Heat badge stays hidden in-game when Heat is 0.",
        )
      : h(
          "div",
          { class: "table-wrap" },
          h(
            "table",
            { class: "score-table" },
            h(
              "thead",
              null,
              h("tr", null, h("th", null, "Modifier"), h("th", null, "Heat")),
            ),
            h(
              "tbody",
              null,
              lines.map((l) =>
                h(
                  "tr",
                  { "data-modifier": l.id },
                  h("td", null, l.label),
                  h("td", { class: "mono" }, format_signed(l.points)),
                ),
              ),
            ),
          ),
        );

  return h(
    "section",
    { class: "card stack score-card score-card-heat" },
    h(
      "div",
      { class: "row between" },
      h("h3", { class: "row gap-s" }, skull_svg(18), h("span", null, "Heat")),
      h("span", { class: "badge mono" }, `${total} · ${tier}`),
    ),
    h("p", { class: "muted small" }, "Measures combat and survival pressure from enemy buffs, incoming damage, traps, and restrictions."),
    body,
  );
}

const ENTROPY_TIERS = [
  ["0", "Default"],
  ["1\u201315", "Mild"],
  ["16\u201335", "Standard"],
  ["36\u201355", "Spicy"],
  ["56\u201379", "Chaos"],
  ["80\u2013100", "Maximum"],
];

const HEAT_TIERS = [
  ["0", "Vanilla"],
  ["1\u201315", "Mild"],
  ["16\u201335", "Spicy"],
  ["36\u201355", "Brutal"],
  ["56\u201379", "Nightmare"],
  ["80\u2013100", "Inferno"],
];

function tier_table(title, icon, rows) {
  return h(
    "div",
    { class: "score-tier-box stack" },
    h("h4", { class: "row gap-s" }, icon, h("span", null, title)),
    h(
      "div",
      { class: "table-wrap" },
      h(
        "table",
        { class: "score-table" },
        h("thead", null, h("tr", null, h("th", null, "Score"), h("th", null, "Tier"))),
        h(
          "tbody",
          null,
          rows.map(([range, name]) => h("tr", null, h("td", { class: "mono" }, range), h("td", null, name))),
        ),
      ),
    ),
  );
}

function explainer_card() {
  return h(
    "section",
    { class: "card stack score-explainer" },
    h("h3", null, "How Entropy and Heat work"),
    h(
      "p",
      null,
      "OOTRR tracks two independent 0\u2013100 numbers so you can tell a tangled puzzle seed apart from a punishing combat run. The Default preset scores 0 Entropy and 0 Heat; Max Random / Max Difficult reaches 100 Entropy and 100 Heat.",
    ),
    h(
      "dl",
      { class: "kv" },
      h("dt", null, "0\u2013100 scale"),
      h(
        "dd",
        null,
        "Each setting carries signed deltas relative to the Default preset. Easier or less-random choices carry negative deltas that offset positive ones, and final totals clamp to 0\u2013100.",
      ),
      h("dt", null, "Entropy"),
      h(
        "dd",
        null,
        "Measures how scrambled the world, item pool, routing, logic, and goals are across five areas: Pool & Checks, Keys & Routing, Topology & Logic, Gating & Loadout, and Goals & Scouting.",
      ),
      h("dt", null, "Heat"),
      h(
        "dd",
        null,
        "Measures combat and survival pressure from enemy health, damage, speed, extra spawns, incoming Link damage, ice traps, heart/ammo/bottle limits, and hazard toggles. When Heat is 0, the Heat badge stays hidden in-game.",
      ),
      h("dt", null, "Kept separate"),
      h(
        "dd",
        null,
        "World and item shuffle settings and combat difficulty settings are tallied separately. A heavily shuffled seed with normal combat has high Entropy and 0 Heat, while a vanilla-progression run with lethal enemies has low Entropy and high Heat.",
      ),
    ),
    h(
      "div",
      { class: "score-tiers" },
      tier_table("Entropy tiers", dice_svg(14), ENTROPY_TIERS),
      tier_table("Heat tiers", skull_svg(14), HEAT_TIERS),
    ),
  );
}

export function scores_page(heat, entropy, on_back) {
  return h(
    "div",
    { class: "scores-page stack" },
    h(
      "div",
      { class: "row between" },
      h("h2", null, "Entropy and Heat"),
      h(
        "button",
        {
          type: "button",
          class: "btn",
          onclick: () => {
            if (typeof on_back === "function") on_back();
          },
        },
        "Back to settings",
      ),
    ),
    entropy_card(entropy),
    heat_card(heat),
    explainer_card(),
  );
}
