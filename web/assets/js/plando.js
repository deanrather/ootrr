import { h, fill, notice } from "/js/dom.js";
import { post } from "/js/api.js";
import { state, touch } from "/js/store.js";
import { effective } from "/js/rules.js";

const MAX = 200;

export function panel() {
  const list = h("ul", { class: "plando-list" });
  const msg = h("div");
  const loc = h("input", { type: "text", id: "plando-loc", list: "plando-locs", placeholder: "Hyrule location…", autocomplete: "off", spellcheck: "false", maxlength: "120" });
  const item = h("input", { type: "text", id: "plando-item", list: "plando-items", placeholder: "Treasure to place…", autocomplete: "off", spellcheck: "false", maxlength: "120" });
  const locs = h("datalist", { id: "plando-locs" });
  const items = h("datalist", { id: "plando-items" });
  const add = h("button", { type: "button", class: "btn primary" }, "Place Treasure");
  const summary = h("summary", null);
  const title = () => fill(summary, state.plando.length ? `Hand-Placed Treasures · ${state.plando.length} inscribed` : "Hand-Placed Treasures");
  let loaded = false;

  function draw() {
    title();
    fill(
      list,
      state.plando.map((p, i) =>
        h(
          "li",
          null,
          h("span", null, `${p.location} → ${p.item}`),
          h("button", { type: "button", class: "btn quiet small", "aria-label": `Remove ${p.location}`, onclick: () => {
            state.plando.splice(i, 1);
            touch();
            draw();
          } }, "Remove"),
        ),
      ),
    );
  }

  async function load() {
    if (loaded) return;
    try {
      const r = await post("/api/plando/options", { settings: effective(state.schema, state.vals) });
      fill(locs, r.locations.map((x) => h("option", { value: x })));
      fill(items, r.items.map((x) => h("option", { value: x })));
      loaded = true;
      fill(msg, null);
    } catch (e) {
      fill(msg, notice("warn", `Could not summon the realm catalog: ${e.message}`));
    }
  }

  add.onclick = () => {
    const l = loc.value.trim();
    const i = item.value.trim();
    if (!l || !i) return fill(msg, notice("warn", "Choose both a Hyrule location and a treasure."));
    if (state.plando.length >= MAX) return fill(msg, notice("warn", `At most ${MAX} treasures may be hand-placed.`));
    if (state.plando.some((p) => p.location.toLowerCase() === l.toLowerCase())) return fill(msg, notice("warn", "That chest already holds a hand-placed treasure — remove it first."));
    state.plando.push({ location: l, item: i });
    touch();
    loc.value = "";
    item.value = "";
    fill(msg, null);
    draw();
  };

  const clear = h("button", { type: "button", class: "btn quiet", onclick: () => {
    state.plando = [];
    touch();
    draw();
  } }, "Clear All");

  draw();
  const box = h(
    "details",
    { class: "msec zn-card fold", open: state.plando.length > 0 },
    summary,
    h("p", { class: "hint" }, "Pin any treasure to a chosen chest or reward. The Sages will still verify that Hyrule remains beatable before forging."),
    h("div", { class: "row" }, loc, item, add),
    locs,
    items,
    msg,
    list,
    h("div", { class: "row" }, clear),
  );
  box.addEventListener("toggle", () => {
    if (box.open) load();
  });
  if (box.open) load();
  return box;
}
