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
      viewBox: "0 0 16 16",
      width: size,
      height: size,
      fill: "none",
      stroke: "currentColor",
      "stroke-width": "1.5",
      "stroke-linecap": "round",
      "stroke-linejoin": "round",
      "aria-hidden": "true",
    },
    svg_el("path", { d: "M8 1.8c-3.1 0-5.4 2.1-5.4 4.8 0 1.7.8 3 2 3.8v2.4c0 .7.6 1.2 1.3 1.2h4.2c.7 0 1.3-.5 1.3-1.2v-2.4c1.2-.8 2-2.1 2-3.8 0-2.7-2.3-4.8-5.4-4.8z" }),
    svg_el("circle", { cx: "6", cy: "6.8", r: "1", fill: "currentColor", stroke: "none" }),
    svg_el("circle", { cx: "10", cy: "6.8", r: "1", fill: "currentColor", stroke: "none" }),
    svg_el("path", { d: "M6.5 11.4v2.4M9.5 11.4v2.4" }),
  );
}

export function dice_svg(size = 16) {
  return svg_el(
    "svg",
    {
      viewBox: "0 0 16 16",
      width: size,
      height: size,
      fill: "none",
      stroke: "currentColor",
      "stroke-width": "1.5",
      "stroke-linecap": "round",
      "stroke-linejoin": "round",
      "aria-hidden": "true",
    },
    svg_el("rect", { x: "2", y: "2", width: "12", height: "12", rx: "2.4" }),
    svg_el("circle", { cx: "5.2", cy: "5.2", r: "0.9", fill: "currentColor", stroke: "none" }),
    svg_el("circle", { cx: "10.8", cy: "5.2", r: "0.9", fill: "currentColor", stroke: "none" }),
    svg_el("circle", { cx: "8", cy: "8", r: "0.9", fill: "currentColor", stroke: "none" }),
    svg_el("circle", { cx: "5.2", cy: "10.8", r: "0.9", fill: "currentColor", stroke: "none" }),
    svg_el("circle", { cx: "10.8", cy: "10.8", r: "0.9", fill: "currentColor", stroke: "none" }),
  );
}

function format_tenths(tenths) {
  const n = Number(tenths) || 0;
  const sign = n > 0 ? "+" : n < 0 ? "-" : "";
  const abs = Math.abs(n);
  const whole = Math.floor(abs / 10);
  const frac = abs % 10;
  return frac === 0 ? `${sign}${whole}` : `${sign}${whole}.${frac}`;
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
  const tier = (entropy && entropy.tier) || "Vanilla";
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
                h("td", { class: "mono" }, format_tenths(f.tenths)),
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
    total === 0 || !lines.length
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
                  h("td", { class: "mono" }, `+${l.points}`),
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

function explainer_card() {
  return h(
    "section",
    { class: "card stack score-explainer" },
    h("h3", null, "How Entropy and Heat work"),
    h(
      "p",
      null,
      "OOTRR tracks two independent numbers so you can tell a tangled puzzle seed apart from a punishing combat run.",
    ),
    h(
      "dl",
      { class: "kv" },
      h("dt", null, "Entropy"),
      h(
        "dd",
        null,
        "Calculated from five progression areas: Pool & Checks (chests, pots, grass, skulltulas, shops), Keys & Routing (small keys, boss keys, map/compass placement), Topology & Logic (entrance, grotto, boss, or start shuffles and logic mode), Gating & Loadout (requirements on forest, Door of Time, starting gear), and Goals & Scouting (bridge, Ganon's boss key, Triforce Hunt, hints). Factors are tallied in tenths, summed per category, and rounded to the category points shown above.",
      ),
      h("dt", null, "Heat"),
      h(
        "dd",
        null,
        "Calculated from combat and survival modifiers such as enemy health, damage, speed, extra spawns, incoming Link damage, ice traps, heart/ammo/bottle limits, and hazard toggles. When Heat is 0, the Heat badge stays hidden in-game.",
      ),
      h("dt", null, "Kept separate"),
      h(
        "dd",
        null,
        "World and item shuffle settings never change Heat, and combat difficulty settings never change Entropy. A heavily shuffled seed with normal combat has high Entropy and 0 Heat, while a vanilla-progression run with lethal enemies has low Entropy and high Heat.",
      ),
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
