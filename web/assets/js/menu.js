import { $, h, fill, notice, copy, debounce, toast } from "./dom.js";
import { post } from "./api.js";
import { state, touch, on_change } from "./store.js";
import { defaults, effective, enabled, from_preset, match_preset, changed, with_value, clone, same, dep_text, value_label } from "./rules.js";
import { make_row, is_wide, exp_badge, flair_badges, RANDOM_VAL } from "./controls.js";
import { FIELDS, field_el, gen_line, gen_missing, page_fields } from "./config.js";
import { build_index, search, grouped } from "./search.js";
import { generate, busy, on_run, render_seed, set_pages, load_seed_file, run } from "./run.js";
import { panel as plando_panel } from "./plando.js";
import { live, refresh_string } from "./strings.js";
import { register, set_first, on_show, go, show, current_page, set_url_params } from "./nav.js";
import { tip_button } from "./tooltip.js";
import { ap_page } from "./ap.js";
import { icon, PAGE_ICONS } from "./icons.js";
import {
  MANDATORY_LAWS,
  SECTION_PRESETS,
  SECTION_GATES,
  RANDOM_GATES,
  match_section_preset,
  detect_conflicts,
  default_rolls,
  experimental_reason,
  encode_rolls_param,
} from "./meta.js";

let pages = [];
let index = [];
let rows = [];
let section_syncs = [];
const adv_open = new Map();
let query = "";
let gen_draw = () => {};

const PAGE_COPY = {
  config: { title: "Quest Setup", sub: "Point the Slate at Hyrule, pick your launcher, and name your destiny" },
  laws: { title: "Sacred Laws", sub: "Permanent blessings woven into every OOTRR adventure" },
  seed: { title: "Forged Quest", sub: "Live Forge status, seed file, and Spoiler Log" },
  archipelago: { title: "Archipelago Multiworld", sub: "Weave your Hyrule into a shared multi-realm adventure" },
  win: { title: "Logic & Victory", sub: "Logic rules, Rainbow Bridge, Ganon's Trials, and Ganon's Boss Key" },
  world: { title: "Hyrule World", sub: "Overworld gates, regional access, and dungeon entrances" },
  dungeon: { title: "Temples & Relics", sub: "Maps, small keys, boss keys, dungeon rewards, and Silver Rupees" },
  locations: { title: "Treasure Shuffle", sub: "Chests, songs, shops, rewards, and experimental sanities" },
  starting: { title: "Hero's Starting Pouch", sub: "Pick your starting hearts, songs, gear, or let fate pack your bag" },
  excluded: { title: "Sealed Locations", sub: "Banish checks you would rather skip — they will hold only minor trinkets" },
  plando: { title: "Plandomizer", sub: "Hand-place treasures across Hyrule with precision" },
  timesavers: { title: "Quality of Life", sub: "Cutscenes, side quests, dungeon shortcuts, travel, and movement tweaks" },
  hints: { title: "Sheikah Hints", sub: "Dial prophecy from complete silence to full Gossip Stone & Sage guidance" },
  difficulty: { title: "Master Trials (Difficulty)", sub: "Combat scaling, boss chaos, scarcity, storms, and minigame hazards" },
  cosmetics: { title: "Hero's Attire & Sound", sub: "Dye tunics, blades, and shields or shuffle melodies without altering your seed" },
  mods: { title: "Mod Merger", sub: "Weave your randomized seed alongside other Hyrule mods" },
  debug: { title: "Sages' Debug Tools", sub: "Diagnostic overlays and enemy spawner for realm testing" },
};

const ctx = {
  set(id, v) {
    state.vals = with_value(state.schema, state.vals, id, v);
    state.vals.navi_return = "everywhere";
    if (id === "trials") state.vals.skip_ganon_trials = false;
    touch();
    sync_all();
  },
  sync_only() {
    touch();
    sync_all();
  },
};

function current_conflicts(eff) {
  return detect_conflicts(eff, state.rolls, {
    race_seed: state.race_seed,
    plando_count: state.plando.length,
    music: state.cosmetic.music,
  });
}

function sync_all() {
  const eff = effective(state.schema, state.vals);
  for (const fn of section_syncs) fn(eff);
  for (const r of rows) {
    const locked = r.lock_check ? r.lock_check() : false;
    r.sync(eff, enabled(r.s, eff), locked);
  }
}

export function head(id, fallback_title, fallback_sub) {
  const copy_info = PAGE_COPY[id] || {};
  const title = copy_info.title || fallback_title || id;
  const sub = copy_info.sub || fallback_sub || "";
  const ic = PAGE_ICONS[id] || "spark";
  return h(
    "div",
    { class: "mhead zn-page-head" },
    h("div", { class: "zn-page-title" }, h("span", { class: "zn-page-ic" }, icon(ic, "zi md")), h("h2", null, title)),
    sub ? h("p", { class: "zn-page-sub" }, sub) : null,
  );
}

function conflict_banner(conflicts, page_id) {
  const mine = page_id ? conflicts.filter((c) => c.pages.includes(page_id)) : conflicts;
  if (!mine.length) return null;
  return h(
    "div",
    { class: "zn-conflicts", role: "alert" },
    mine.map((c) =>
      h(
        "div",
        { class: `zn-conflict ${c.severity}` },
        h("div", { class: "zn-conflict-ic" }, icon("warn", "zi sm")),
        h(
          "div",
          { class: "zn-conflict-body" },
          h("strong", null, c.title),
          h("p", null, c.detail),
        ),
        c.fix || c.fix_state
          ? h("button", {
              type: "button",
              class: "btn small primary",
              onclick: () => {
                if (c.fix) state.vals = c.fix(state.vals);
                if (c.fix_state) c.fix_state(state);
                touch();
                show();
                toast("Conflict resolved!");
              },
            }, c.fix_label || "Resolve")
          : null,
      ),
    ),
  );
}

export function section(label, kids, full, opts = {}) {
  const headKids = [h("h4", null, opts.icon ? icon(opts.icon, "zi sm") : null, label)];
  if (opts.badge) headKids.push(opts.badge);
  if (opts.reset_btn) headKids.push(opts.reset_btn);
  return h(
    "div",
    { class: `msec ${opts.card ? "zn-card" : "zn-sec"}${full ? " full" : ""}${opts.many ? " zn-many" : ""}` },
    h("div", { class: "zn-sec-head" }, headKids),
    kids,
  );
}

function reset_section_values(sec_key, ids) {
  const defs = defaults(state.schema);
  for (const id of ids) {
    if (id in defs) state.vals = with_value(state.schema, state.vals, id, clone(defs[id]));
    if (state.rolls && state.rolls.gates && id in state.rolls.gates) delete state.rolls.gates[id];
  }
  const secGates = SECTION_GATES[sec_key];
  if (secGates && state.rolls && state.rolls.gates) {
    for (const k of secGates) delete state.rolls.gates[k];
  }
  if (sec_key === "win:Ganon's Castle & Goal") {
    state.vals.skip_ganon_trials = false;
    state.vals.trials = 6;
  }
  if (sec_key === "hints:Hints") {
    state.rolls.hints_mode = "none";
  }
  if (sec_key === "starting:Songs") {
    state.rolls.start_songs_mode = "pick";
    state.rolls.start_songs_count = 0;
  }
  if (sec_key === "starting:Items") {
    state.rolls.start_items_mode = "pick";
    state.rolls.start_items_count = 0;
  }
  if (state.rolls && state.rolls.unlocked) delete state.rolls.unlocked[sec_key];
  state.vals.navi_return = "everywhere";
  touch();
  if (sec_key === "starting:Songs" || sec_key === "starting:Items") show();
  else sync_all();
  toast(`${sec_key.split(":")[1]} restored to defaults`);
}

function apply_section_tier(sec_key, tier) {
  const prevSongsMode = state.rolls.start_songs_mode;
  const prevItemsMode = state.rolls.start_items_mode;
  for (const [k, v] of Object.entries(tier.vals || {})) {
    state.vals = with_value(state.schema, state.vals, k, clone(v));
  }
  state.vals.navi_return = "everywhere";
  const secGates = SECTION_GATES[sec_key];
  if (secGates) {
    state.rolls.gates = state.rolls.gates || {};
    for (const k of secGates) delete state.rolls.gates[k];
    if (tier.rolls && tier.rolls.gates) {
      for (const [k, v] of Object.entries(tier.rolls.gates)) {
        if (v) state.rolls.gates[k] = true;
      }
    }
  }
  if (tier.rolls) {
    if ("hints_mode" in tier.rolls) state.rolls.hints_mode = tier.rolls.hints_mode;
    if ("start_songs_mode" in tier.rolls) state.rolls.start_songs_mode = tier.rolls.start_songs_mode;
    if ("start_songs_count" in tier.rolls) state.rolls.start_songs_count = tier.rolls.start_songs_count;
    if ("start_items_mode" in tier.rolls) state.rolls.start_items_mode = tier.rolls.start_items_mode;
    if ("start_items_count" in tier.rolls) state.rolls.start_items_count = tier.rolls.start_items_count;
  }
  state.rolls.unlocked = state.rolls.unlocked || {};
  delete state.rolls.unlocked[sec_key];
  touch();
  const poolChanged = prevSongsMode !== state.rolls.start_songs_mode || prevItemsMode !== state.rolls.start_items_mode;
  if (poolChanged) show();
  else sync_all();
}

function section_changed_count(sec_key, ids, eff) {
  const defs = effective(state.schema, defaults(state.schema));
  let n = 0;
  const g = (state.rolls && state.rolls.gates) || {};
  for (const id of ids) {
    if (g[id] || !same(eff[id], defs[id])) n++;
  }
  if (sec_key === "hints:Hints" && state.rolls.hints_mode === "random") n = Math.max(n, 1);
  if (sec_key === "starting:Songs" && state.rolls.start_songs_mode === "random") n = Math.max(n, 1);
  if (sec_key === "starting:Items" && state.rolls.start_items_mode === "random") n = Math.max(n, 1);
  return n;
}

function fmt_change_val(s, v, view) {
  if (s.id === "trials" && Number(v) === 0) return "0 (Dispelled)";
  if (view && view.opts && view.opts.length) {
    const raw = s.kind === "toggle" ? (v ? "true" : "false") : String(v);
    const opt = view.opts.find((o) => o.ours === raw);
    if (opt) return opt.label;
  }
  if (s.kind === "multi" && Array.isArray(v)) {
    if (!v.length) return "None";
    if (v.length <= 2) return v.map((id) => (s.choices.find((c) => c.id === id) || { label: id }).label).join(", ");
    return `${v.length} selected`;
  }
  if (s.kind === "list" && Array.isArray(v)) return `${v.length} sealed`;
  if (s.kind === "number" && s.times) return `${Number(v) / s.times}x`;
  return value_label(s, v);
}

function page_changed_entries(p, eff) {
  const by_id = new Map(state.schema.settings.map((s) => [s.id, s]));
  const defs = effective(state.schema, defaults(state.schema));
  const g = (state.rolls && state.rolls.gates) || {};
  const out = [];
  if (p.id === "starting" && state.rolls.start_random_things > 0) {
    out.push({ id: "zn_start_random_things", label: "Bonus Mystery Bundle", value: `${state.rolls.start_random_things} Random` });
  }
  for (const sec of p.sections) {
    const sec_key = `${p.id}:${sec.label}`;
    if (sec_key === "hints:Hints" && state.rolls.hints_mode === "random") {
      out.push({ id: "gossip_hints", label: "Hints", value: "Random (Fate Decides)" });
      continue;
    }
    if (sec_key === "starting:Songs" && state.rolls.start_songs_mode === "random") {
      const c = state.rolls.start_songs_count;
      out.push({ id: "starting_songs", label: "Starting Songs", value: c === -1 ? "Random (Surprise)" : `Random (${c})` });
      continue;
    }
    if (sec_key === "starting:Items" && state.rolls.start_items_mode === "random") {
      const c = state.rolls.start_items_count;
      out.push({ id: "starting_items", label: "Starting Items", value: c === -1 ? "Random (Surprise)" : `Random (${c})` });
      continue;
    }
    const items = sec.items || sec.ids.map((id) => ({ id }));
    for (const it of items) {
      const s = by_id.get(it.id);
      if (!s) continue;
      const lab = (it.view && it.view.label) || s.label;
      if (g[it.id]) {
        out.push({ id: it.id, label: lab, value: "Random" });
      } else if (!same(eff[it.id], defs[it.id])) {
        out.push({ id: it.id, label: lab, value: fmt_change_val(s, eff[it.id], it.view) });
      }
    }
  }
  return out;
}

function focus_setting(id) {
  const el = document.querySelector(`[data-id="${CSS.escape(id)}"]`) || document.getElementById(id);
  if (!el) return;
  const det = el.closest("details");
  if (det) {
    det.open = true;
    const sk = det.dataset.seckey;
    if (sk) adv_open.set(sk, true);
  }
  el.scrollIntoView({ block: "nearest", behavior: "smooth" });
  el.classList.add("flash");
  setTimeout(() => el.classList.remove("flash"), 900);
}

function changes_summary_slot(p) {
  const box = h("div", { class: "zn-changes-slot" });
  const draw = (eff) => {
    const entries = page_changed_entries(p, eff);
    box.classList.toggle("has-changes", entries.length > 0);
    if (!entries.length) {
      fill(box, h("span", { class: "zn-changes-empty" }, "All settings on this page are at their defaults."));
      return;
    }
    fill(
      box,
      h(
        "ul",
        { class: "zn-changes-list", "aria-label": "Modified settings on this page" },
        entries.map((e) =>
          h(
            "li",
            null,
            h("button", { type: "button", class: "zn-change-link", onclick: () => focus_setting(e.id) },
              h("span", { class: "zn-change-k" }, e.label),
              ": ",
              h("strong", { class: "zn-change-v" }, e.value)),
          ),
        ),
      ),
    );
  };
  section_syncs.push(draw);
  return box;
}

function start_random_pool_panel(kind) {
  const isSongs = kind === "songs";
  const max = isSongs ? 12 : 15;
  const modeKey = isSongs ? "start_songs_mode" : "start_items_mode";
  const cntKey = isSongs ? "start_songs_count" : "start_items_count";
  const curMode = state.rolls[modeKey] || "pick";
  const curCnt = state.rolls[cntKey] ?? (isSongs ? 2 : 3);

  const modePick = h("button", {
    type: "button",
    class: `btn small zn-seg${curMode === "pick" ? " active" : ""}`,
    onclick: () => {
      state.rolls[modeKey] = "pick";
      state.rolls.unlocked[isSongs ? "starting:Songs" : "starting:Items"] = true;
      touch();
      show();
    },
  }, "Hand-Pick");
  const modeRnd = h("button", {
    type: "button",
    class: `btn small zn-seg${curMode === "random" ? " active" : ""}`,
    onclick: () => {
      state.rolls[modeKey] = "random";
      if (state.rolls[cntKey] === 0) state.rolls[cntKey] = isSongs ? 2 : 3;
      state.rolls.unlocked[isSongs ? "starting:Songs" : "starting:Items"] = true;
      touch();
      show();
    },
  }, icon("dice", "zi xs"), isSongs ? "Random Songs" : "Random Items");

  if (curMode !== "random") {
    return h("div", { class: "zn-rand-bar" }, h("span", { class: "zn-rand-lbl" }, "Selection Mode:"), h("div", { class: "zn-seg-group" }, modePick, modeRnd));
  }

  const surprise = curCnt === -1;
  const valSpan = h("span", { class: "val" }, surprise ? "Surprise Count" : `${curCnt} ${isSongs ? (curCnt === 1 ? "song" : "songs") : (curCnt === 1 ? "item" : "items")}`);
  const slider = h("input", {
    type: "range",
    min: "1",
    max: String(max),
    value: String(surprise ? (isSongs ? 3 : 4) : Math.max(1, curCnt)),
    disabled: surprise,
    oninput: () => (valSpan.textContent = `${slider.value} ${isSongs ? (Number(slider.value) === 1 ? "song" : "songs") : (Number(slider.value) === 1 ? "item" : "items")}`),
    onchange: () => {
      state.rolls[cntKey] = Number(slider.value);
      touch();
      show();
    },
  });
  const surpBtn = h("button", {
    type: "button",
    class: `btn small zn-rnd-btn${surprise ? " active" : ""}`,
    onclick: () => {
      state.rolls[cntKey] = surprise ? (isSongs ? 3 : 4) : -1;
      touch();
      show();
    },
  }, icon("spark", "zi xs"), "Surprise Count");

  return h(
    "div",
    { class: "zn-rand-box" },
    h("div", { class: "zn-rand-bar" }, h("span", { class: "zn-rand-lbl" }, "Selection Mode:"), h("div", { class: "zn-seg-group" }, modePick, modeRnd)),
    h("div", { class: "zn-rand-ctrl" }, h("span", null, isSongs ? "Songs rolled at forge: " : "Items rolled at forge: ", valSpan), h("div", { class: "sl" }, slider, surpBtn)),
    h("p", { class: "hint" }, isSongs
      ? "Fresh ocarina melodies are chosen deterministically from your seed when forging (no conflicts with Skip Zelda Meeting)."
      : "Fresh gear is chosen deterministically from your seed when forging (upgrade families won't duplicate)."),
  );
}

function random_things_hero_card() {
  const n = state.rolls.start_random_things || 0;
  const valSpan = h("span", { class: "val" }, n === 0 ? "Off (0)" : `${n} Random`);
  const range = h("input", {
    type: "range",
    id: "zn_start_random_things",
    min: "0",
    max: "20",
    value: String(n),
  });
  const less = h("button", { type: "button", class: "btn zn-step-btn", "aria-label": "Fewer random starting things" }, "\u2212");
  const more = h("button", { type: "button", class: "btn zn-step-btn", "aria-label": "More random starting things" }, "+");
  const rst = h("button", { type: "button", class: "btn small quiet zn-sec-reset" }, icon("reset", "zi xs"), "Default");

  const applyN = (k) => {
    const clamped = Math.max(0, Math.min(20, k));
    state.rolls.start_random_things = clamped;
    touch();
    sync_all();
  };
  range.addEventListener("input", () => applyN(Number(range.value)));
  less.onclick = () => applyN((state.rolls.start_random_things || 0) - 1);
  more.onclick = () => applyN((state.rolls.start_random_things || 0) + 1);
  rst.onclick = () => applyN(0);

  section_syncs.push(() => {
    const cur = state.rolls.start_random_things || 0;
    range.value = String(cur);
    valSpan.textContent = cur === 0 ? "Off (0)" : `${cur} Random`;
    less.disabled = cur <= 0;
    more.disabled = cur >= 20;
    rst.disabled = cur === 0;
  });

  return h(
    "div",
    { class: "zn-inline-bar", "data-id": "zn_start_random_things" },
    h("div", { class: "zn-inline-meta" },
      h("strong", null, icon("dice", "zi sm"), "Start with N Random Things: ", valSpan),
      ...flair_badges({ id: "start_random_things" }, n),
      h("span", { class: "zn-inline-hint" }, "Adds mystery items & songs at forge, stacking with picks below.")),
    h("div", { class: "sl zn-inline-sl" }, less, range, more, rst),
  );
}

function section_card_with_slider(page_id, sec, by_id) {
  const sec_key = `${page_id}:${sec.label}`;
  const tiers = SECTION_PRESETS[sec_key] || null;
  const items = sec.items || sec.ids.map((id) => ({ id }));
  if (!items.length) return null;
  const ss = sec.ids.map((id) => by_id.get(id)).filter(Boolean);
  const eff = effective(state.schema, state.vals);
  let curMatched = tiers ? match_section_preset(sec_key, eff, state.rolls) : -1;
  let curUnlocked = !tiers || Boolean(state.rolls.unlocked && state.rolls.unlocked[sec_key]) || curMatched < 0;
  let curLocked = Boolean(tiers && !curUnlocked && curMatched >= 0);

  const subKids = [];

  if (sec_key === "starting:Songs") subKids.push(start_random_pool_panel("songs"));
  if (sec_key === "starting:Items") subKids.push(start_random_pool_panel("items"));

  for (const it of items) {
    const s = by_id.get(it.id);
    if (!s) continue;
    let r;
    if (it.view) {
      r = view_row(s, it.view);
    } else {
      r = make_row(state.schema, s, ctx);
      if (it.only) for (const o of r.el.querySelectorAll("select option")) o.disabled = !it.only.includes(o.value);
    }
    r.lock_check = () => curLocked;
    rows.push(r);
    subKids.push(r.el);
  }

  const resetBtn = h("button", {
    type: "button",
    class: "btn small quiet zn-sec-reset",
    title: `Restore ${sec.label} to defaults`,
    onclick: () => reset_section_values(sec_key, sec.ids),
  }, icon("reset", "zi xs"), "Default");

  if (!tiers) {
    section_syncs.push((curEff) => {
      const n = section_changed_count(sec_key, sec.ids, curEff);
      resetBtn.disabled = n === 0;
    });
    return section(sec.label, subKids, ss.some(is_wide), { reset_btn: resetBtn });
  }

  // Single clickable lock/preset badge in the section header (no redundant pills!)
  const tierBtn = h("button", {
    type: "button",
    class: "zn-tier-pill",
    title: "Click to unlock or re-lock Advanced Settings",
  });

  const tierDesc = h("p", { class: "zn-tier-desc" });
  const range = h("input", {
    type: "range",
    class: "zn-tier-range",
    min: "0",
    max: String(tiers.length - 1),
    step: "1",
    value: String(curMatched >= 0 ? curMatched : 0),
    "aria-label": `${sec.label} preset level`,
  });

  const onSlide = () => {
    const idx = Number.parseInt(range.value, 10);
    if (tiers[idx]) apply_section_tier(sec_key, tiers[idx]);
  };
  range.addEventListener("input", onSlide);
  range.addEventListener("change", onSlide);

  // Clean plain-text tick labels under the slider (no redundant pill boxes!)
  const tickEls = tiers.map((t, i) =>
    h("button", {
      type: "button",
      class: "zn-tick-lbl",
      onclick: () => apply_section_tier(sec_key, t),
    }, t.name),
  );
  const ticks = h("div", { class: "zn-ticks" }, tickEls);

  const unlockLink = h("button", {
    type: "button",
    class: "zn-inline-unlock",
    onclick: () => {
      state.rolls.unlocked = state.rolls.unlocked || {};
      state.rolls.unlocked[sec_key] = true;
      touch();
      sync_all();
    },
  }, "Unlock");
  const lockNote = h("div", { class: "zn-lock-inline" }, icon("lock", "zi xs"), "Locked to preset · ", unlockLink, " to edit individual settings");

  const initialOpen = adv_open.has(sec_key) ? adv_open.get(sec_key) : !curLocked;
  const adv = h(
    "details",
    { class: "zn-adv", open: initialOpen, "data-seckey": sec_key },
    h("summary", null, h("span", { class: "zn-adv-left" }, `Advanced (${sec.ids.length})`)),
    h("div", { class: "zn-adv-body" }, lockNote, subKids),
  );
  adv.addEventListener("toggle", () => adv_open.set(sec_key, adv.open));

  tierBtn.onclick = () => {
    state.rolls.unlocked = state.rolls.unlocked || {};
    if (curLocked) {
      state.rolls.unlocked[sec_key] = true;
      adv.open = true;
      adv_open.set(sec_key, true);
    } else if (curMatched >= 0) {
      delete state.rolls.unlocked[sec_key];
    } else {
      adv.open = !adv.open;
      adv_open.set(sec_key, adv.open);
      return;
    }
    touch();
    sync_all();
  };

  section_syncs.push((curEff) => {
    curMatched = match_section_preset(sec_key, curEff, state.rolls);
    curUnlocked = Boolean(state.rolls.unlocked && state.rolls.unlocked[sec_key]) || curMatched < 0;
    curLocked = !curUnlocked && curMatched >= 0;
    const activeTier = curMatched >= 0 ? tiers[curMatched] : null;
    const n = section_changed_count(sec_key, sec.ids, curEff);
    resetBtn.disabled = n === 0 && !curUnlocked;

    tierBtn.className = `zn-tier-pill${curLocked ? " locked" : " custom"}`;
    tierBtn.title = curLocked ? "Locked to preset — click to unlock Advanced Settings" : curMatched >= 0 ? "Unlocked — click to re-lock to preset" : "Custom settings — click to toggle Advanced";
    fill(tierBtn, icon(curLocked ? "lock" : "unlock", "zi xs"), activeTier ? activeTier.name : "Custom");

    if (curMatched >= 0 && document.activeElement !== range) range.value = String(curMatched);
    range.classList.toggle("is-custom", curMatched < 0);
    tickEls.forEach((el, i) => el.classList.toggle("active", curMatched === i));
    tierDesc.textContent = activeTier ? activeTier.desc : "Custom configuration — slide above to snap to a preset.";
    lockNote.hidden = !curLocked;
  });

  const presetBlock = h("div", { class: "zn-preset-slider" }, range, ticks, tierDesc);

  return section(sec.label, [presetBlock, adv], ss.some(is_wide), { badge: tierBtn, reset_btn: resetBtn, many: sec.ids.length >= 4 });
}

function settings_secs(p) {
  const by_id = new Map(state.schema.settings.map((s) => [s.id, s]));
  const secs = p.sections.map((sec) => section_card_with_slider(p.id, sec, by_id)).filter(Boolean);
  return { secs };
}

function settings_page(p) {
  const conflictSlot = h("div", { class: "zn-conflicts-slot" });
  section_syncs.push((curEff) => {
    const b = conflict_banner(current_conflicts(curEff), p.id);
    conflictSlot.hidden = !b;
    fill(conflictSlot, b);
  });
  const changesSlot = changes_summary_slot(p);
  const { secs } = settings_secs(p);
  const warn = p.warning ? h("p", { class: "notice warn mwarn" }, p.warning) : null;
  const extra = p.id === "starting" ? random_things_hero_card() : null;
  if (!secs.length && !extra) return [head(p.id, p.label), changesSlot, warn, h("p", { class: "mempty" }, "Nothing inscribed on this tablet yet.")];
  return [head(p.id, p.label), changesSlot, conflictSlot, warn, extra, h("div", { class: "mgrid" }, secs)];
}

function needs_met(n, eff) {
  if (n.startsWith("!")) return eff[n.slice(1)] !== true;
  const ne = n.indexOf("!=");
  if (ne >= 0) return eff[n.slice(0, ne)] !== n.slice(ne + 2);
  const eq = n.indexOf("=");
  if (eq >= 0) return eff[n.slice(0, eq)] === n.slice(eq + 1);
  return eff[n] === true;
}

function view_row(s, v) {
  const val = (x) => (s.kind === "toggle" ? x === "true" : x);
  if (v.kind === "check") return check_row(s, v, val);
  if (v.kind === "steps") return steps_row(s, v, val);
  if (v.kind === "number") return number_row(s, v);
  const shown = { ...s, label: v.label, tip: v.tip, kind: "choice", choices: v.opts.map((o, i) => ({ id: o.ours || `soh_${i}`, label: o.label })) };
  const vctx = {
    set: (id, x) => ctx.set(id, typeof x === "string" ? val(x) : x),
    sync_only: () => ctx.sync_only(),
  };
  const r = make_row(state.schema, shown, vctx);
  const opts = r.el.querySelectorAll("select option");
  opts.forEach((o, i) => {
    if (o.value === RANDOM_VAL) return;
    if (v.opts[i]) o.disabled = !v.opts[i].live;
  });
  if (!v.opts.some((o) => o.needs)) return r;
  const sync = r.sync;
  r.sync = (eff, ok, extraLock) => {
    sync(eff, ok, extraLock);
    opts.forEach((o, i) => {
      if (o.value === RANDOM_VAL || !v.opts[i]) return;
      const n = v.opts[i].needs;
      o.disabled = !v.opts[i].live || (n !== "" && !needs_met(n, eff));
    });
  };
  return r;
}

function check_row(s, v, val) {
  const [off, on] = [v.opts[0], v.opts[1]];
  const box = h("input", { type: "checkbox", id: `c_${s.id}`, class: "zn-chk-inp" });
  box.onchange = () => ctx.set(s.id, val(box.checked ? on.ours : off.ours));
  const why = h("div", { class: "why" });
  const expSlot = h("span", { class: "zn-exp-slot" });
  const el = h("div", { class: "w", "data-id": s.id },
    h("div", { class: "wl" },
      h("label", { class: "chk zn-switch", for: `c_${s.id}` }, box, h("span", { class: "zn-track", "aria-hidden": "true" }), h("span", { class: "zn-lbl" }, v.label)),
      tip_of(v.label, v.tip),
      expSlot),
    why);
  return {
    s,
    el,
    sync(eff, ok, extraLock = false) {
      box.checked = same(eff[s.id], val(on.ours));
      const can = ok && !extraLock && (box.checked ? off.live : on.live);
      box.disabled = !can;
      el.classList.toggle("off", !ok);
      el.classList.toggle("preset-locked", Boolean(extraLock));
      expSlot.replaceChildren(...flair_badges(s, eff[s.id]));
      why.textContent = ok ? "" : `Requires ${dep_text(state.schema, s)}`;
    },
  };
}

function steps_row(s, v, val) {
  const pts = v.opts.map((o) => ({ n: Number(o.label), v: val(o.ours), live: o.live }));
  const shown = h("span", { class: "val" });
  const range = h("input", { type: "range", id: `c_${s.id}`, min: v.min, max: v.max, step: "1" });
  const nearest = (n) => pts.filter((p) => p.live).reduce((a, p) => (Math.abs(p.n - n) < Math.abs(a.n - n) ? p : a));
  range.addEventListener("input", () => (shown.textContent = String(nearest(Number(range.value)).n)));
  range.addEventListener("change", () => ctx.set(s.id, nearest(Number(range.value)).v));
  let now = pts[0];
  const livePts = pts.filter((p) => p.live).sort((a, b) => a.n - b.n);
  const less = h("button", { type: "button", class: "btn zn-step-btn", "aria-label": `Less ${v.label}` }, "\u2212");
  const more = h("button", { type: "button", class: "btn zn-step-btn", "aria-label": `More ${v.label}` }, "+");
  less.onclick = () => {
    const p = [...livePts].reverse().find((x) => x.n < now.n);
    if (p) ctx.set(s.id, p.v);
  };
  more.onclick = () => {
    const p = livePts.find((x) => x.n > now.n);
    if (p) ctx.set(s.id, p.v);
  };
  const why = h("div", { class: "why" });
  const el = h("div", { class: "w", "data-id": s.id }, h("div", { class: "wl" }, h("label", { for: `c_${s.id}` }, v.label, ": ", shown), tip_of(v.label, v.tip)), h("div", { class: "sl" }, less, range, more), why);
  return {
    s,
    el,
    sync(eff, ok, extraLock = false) {
      const p = pts.find((x) => same(x.v, eff[s.id])) || pts[0];
      now = p;
      range.value = String(p.n);
      shown.textContent = String(p.n);
      const can = ok && !extraLock;
      range.disabled = !can;
      less.disabled = !can || !livePts.some((x) => x.n < p.n);
      more.disabled = !can || !livePts.some((x) => x.n > p.n);
      el.classList.toggle("off", !ok);
      el.classList.toggle("preset-locked", Boolean(extraLock));
      why.textContent = ok ? "" : `Requires ${dep_text(state.schema, s)}`;
    },
  };
}

function number_row(s, v) {
  const r = make_row(state.schema, { ...s, label: v.label, tip: v.tip, min: v.min, max: v.max }, ctx, { keep: true });
  if (v.live) return r;
  const sync = r.sync;
  r.sync = (eff, ok, extraLock) => {
    sync(eff, ok, extraLock);
    r.el.querySelectorAll("input, button").forEach((x) => (x.disabled = true));
    r.el.classList.add("off");
  };
  return r;
}

function tip_of(label, tip) {
  return tip ? tip_button(label, () => [h("div", { class: "tiptext" }, tip)]) : null;
}

function trigger_forge() {
  const miss = gen_missing();
  if (miss) {
    go("config");
    requestAnimationFrame(() => {
      const el = $("#f_game");
      if (el) {
        el.scrollIntoView({ block: "center" });
        el.focus();
        const wrap = el.closest(".w");
        if (wrap) {
          wrap.classList.add("flash");
          setTimeout(() => wrap.classList.remove("flash"), 1200);
        }
      }
    });
    toast(`Point the Slate at ${miss} first!`);
    return;
  }
  const eff = effective(state.schema, state.vals);
  const errs = current_conflicts(eff).filter((c) => c.severity === "error");
  if (errs.length) {
    toast(`Resolve ${errs.length} setting conflict${errs.length === 1 ? "" : "s"} before forging!`);
    go(errs[0].pages[0] || "config");
    return;
  }
  go("seed");
  generate();
}

function laws_summary_card() {
  return h(
    "div",
    { class: "zn-laws-bar msec full" },
    h("div", { class: "zn-laws-bar-head" },
      h("strong", null, icon("shield", "zi sm"), "Sacred Laws (Always Active)"),
      h("button", { type: "button", class: "btn small quiet", onclick: () => go("laws") }, "Read All →")),
    h("div", { class: "zn-law-pills" }, MANDATORY_LAWS.map((l) => h("span", { class: "zn-law-pill", title: l.body }, icon(l.icon, "zi xs"), l.title))),
  );
}

function laws_page() {
  return [
    head("laws"),
    h("div", { class: "mgrid" },
      MANDATORY_LAWS.map((l) =>
        h("div", { class: "msec zn-sec zn-law-card" },
          h("div", { class: "zn-sec-head" },
            h("h4", null, icon(l.icon, "zi sm"), l.title),
            h("span", { class: "zn-badge law" }, l.tag)),
          h("p", { class: "zn-law-body" }, l.body)),
      ),
    ),
  ];
}

function config_page(id, title, sub) {
  const eff = effective(state.schema, state.vals);
  const conflicts = current_conflicts(eff);
  const secs = [];
  for (const [label, fs] of page_fields(id)) {
    const kids = fs.map((f) => field_el(f));
    if (label === "Destiny & Seed") {
      const g = gen_line(trigger_forge);
      gen_draw = g.draw;
      kids.push(g.el);
    }
    const rst = label === "Music & Sound" || label === "Title Screen"
      ? h("button", {
          type: "button",
          class: "btn small quiet zn-sec-reset",
          onclick: () => {
            if (label === "Music & Sound") {
              state.cosmetic.music = "off";
              state.cosmetic.sfx = "off";
            } else {
              state.cosmetic.title = true;
            }
            touch();
            show();
          },
        }, icon("reset", "zi xs"), "Default")
      : null;
    const isFull = label === "Hero's Attire" || label === "Mods";
    secs.push(section(label, kids, isFull, { reset_btn: rst, card: id === "config" }));
  }
  if (id === "config") secs.push(laws_summary_card());
  const own = id === "cosmetics" ? pages.find((p) => p.id === "cosmetics") : null;
  if (own) secs.push(...settings_secs(own).secs.filter(Boolean));
  return [head(id, title, sub), conflict_banner(conflicts, id), h("div", { class: "mgrid" }, secs)];
}

function plando_page() {
  const eff = effective(state.schema, state.vals);
  const conflicts = current_conflicts(eff);
  const p = plando_panel();
  p.open = true;
  return [head("plando"), conflict_banner(conflicts, "plando"), p];
}

function results() {
  const hits = search(index, query);
  if (!hits.length) return [head("search", "No Relics Found", ""), h("p", { class: "mempty" }, `The Sheikah Slate found nothing matching “${query}”. Try fewer words or a setting's name.`)];
  const groups = grouped(hits);
  const secs = groups.map((xs) => {
    const p = xs[0].page;
    const crumb = h("button", { type: "button", class: "crumb", onclick: () => jump(p.id, xs[0].id) }, p.label);
    const kids = xs.map((x) => {
      const note = [x.section, x.note].filter(Boolean).join(" · ");
      if (x.kind === "field") {
        const el = field_el(x.f, x.terms);
        el.append(h("div", { class: "hitnote" }, note));
        return el;
      }
      if (x.view) {
        const r = view_row(x.s, x.view);
        r.el.append(h("div", { class: "hitnote" }, note));
        rows.push(r);
        return r.el;
      }
      const r = make_row(state.schema, x.s, ctx, { keep: true, terms: x.terms, note });
      rows.push(r);
      return r.el;
    });
    return h("div", { class: `msec zn-card${xs.some((x) => x.s && is_wide(x.s)) ? " full" : ""}` }, h("div", { class: "zn-sec-head" }, h("h4", null, `${p.heading} › `, crumb)), kids);
  });
  return [head("search", `${hits.length} Match${hits.length === 1 ? "" : "es"}`, `Found for “${query}” across ${groups.length} tablet${groups.length === 1 ? "" : "s"}`), h("div", { class: "mgrid" }, secs)];
}

function jump(page, id) {
  set_query("");
  go(page);
  requestAnimationFrame(() => {
    const el = document.querySelector(`[data-id="${CSS.escape(id)}"]`);
    if (!el) return;
    const det = el.closest("details");
    if (det) det.open = true;
    el.scrollIntoView({ block: "center" });
    el.classList.add("flash");
    setTimeout(() => el.classList.remove("flash"), 1000);
  });
}

function screen(fn) {
  return () => {
    rows = [];
    section_syncs = [];
    gen_draw = () => {};
    const kids = query.trim() ? results() : fn();
    sync_all();
    return kids;
  };
}

function set_query(v) {
  query = v;
  const f = $("#find");
  if (f && f.value !== v) f.value = v;
}

function nav_items() {
  const out = [{ heading: "Sanctuary", id: "config", label: "Quest Setup" }];
  if (state.result || busy() || run.phase !== "idle") out.push({ heading: "Sanctuary", id: "seed", label: "Forged Quest" });
  out.push({ heading: "Sanctuary", id: "laws", label: "Sacred Laws" });
  out.push({ heading: "Sanctuary", id: "archipelago", label: "Archipelago" });
  for (const p of pages) {
    if (p.id === "cosmetics") continue;
    out.push({ heading: p.heading, id: p.id, label: p.label });
    if (p.id === "excluded") out.push({ heading: p.heading, id: "plando", label: "Plandomizer" });
    if (p.id === "hints") out.push({ heading: p.heading, id: "cosmetics", label: "Cosmetics" });
  }
  if (!out.some((x) => x.id === "cosmetics")) out.push({ heading: "Gameplay", id: "cosmetics", label: "Cosmetics" });
  if (!out.some((x) => x.id === "plando")) out.push({ heading: "Randomizer", id: "plando", label: "Plandomizer" });
  out.push({ heading: "Mods", id: "mods", label: "Mod Merger" });
  return out;
}

function page_mod_count(page_id, eff) {
  const p = pages.find((x) => x.id === page_id);
  if (!p) {
    if (page_id === "plando") return state.plando.length;
    return 0;
  }
  let n = 0;
  for (const sec of p.sections) n += section_changed_count(`${page_id}:${sec.label}`, sec.ids, eff);
  if (page_id === "starting" && state.rolls.start_random_things > 0) n++;
  return n;
}

function draw_nav() {
  const box = $("#side .mnav");
  const counts = query.trim() ? search(index, query).reduce((m, x) => m.set(x.page.id, (m.get(x.page.id) || 0) + 1), new Map()) : null;
  const eff = effective(state.schema, state.vals);
  const conflicts = current_conflicts(eff);
  const now = current_page();
  const kids = [];
  let last = "";
  for (const it of nav_items()) {
    if (it.heading !== last) {
      kids.push(h("div", { class: "mcat" }, it.heading));
      last = it.heading;
    }
    const n = counts ? counts.get(it.id) || 0 : null;
    const mod = !counts ? page_mod_count(it.id, eff) : 0;
    const hasConflict = conflicts.some((c) => c.pages.includes(it.id));
    kids.push(
      h(
        "button",
        { type: "button", class: `mpage${counts && !n ? " dim" : ""}`, "aria-current": !counts && it.id === now ? "page" : null, onclick: () => {
          set_query("");
          go(it.id);
        } },
        h("span", { class: "mpage-lbl" }, icon(PAGE_ICONS[it.id] || "spark", "zi sm"), h("span", null, it.label)),
        h("span", { class: "mpage-badges" },
          hasConflict ? h("span", { class: "n warn", title: "Conflict on this page" }, "!") : null,
          counts ? (n ? h("span", { class: "n hit" }, String(n)) : null) : mod ? h("span", { class: "n mod" }, String(mod)) : null),
      ),
    );
  }
  fill(box, kids);
}

function sidebar() {
  const find = h("input", { type: "search", id: "find", placeholder: "Search runes…   /", "aria-label": "Search settings", autocomplete: "off", spellcheck: "false" });
  const later = debounce(() => show(), 120);
  find.addEventListener("input", () => {
    query = find.value;
    later();
  });
  find.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && find.value) {
      set_query("");
      show();
    }
  });
  const reset = h("button", { type: "button", class: "btn small", id: "reset-all", title: "Restore every setting, Plandomizer, seed name, and cosmetics back to Hyrule's defaults" }, icon("reset", "zi xs"), "Reset All");
  reset.onclick = () => {
    state.vals = clone(defaults(state.schema));
    state.vals.navi_return = "everywhere";
    state.rolls = default_rolls();
    state.plando = [];
    state.seed = "";
    state.race_seed = false;
    state.spoiler_log = true;
    state.cosmetic = { music: "off", sfx: "off", seed: "", title: true, parts: {}, locks: {}, reroll: false, style: "random" };
    touch();
    show();
    toast("All runes restored to defaults.");
  };
  fill(
    $("#side"),
    h("div", { class: "msearch" }, h("div", { class: "mfind" }, icon("search", "zi sm"), find)),
    h("nav", { class: "mnav", "aria-label": "Quest pages" }),
    h("div", { class: "mfoot" }, reset, h("span", { id: "sfx-slot" }), h("a", { class: "btn small", href: "/tracker" }, "Tracker")),
  );
  document.addEventListener("keydown", (e) => {
    const t = document.activeElement && document.activeElement.tagName;
    if (e.key === "/" && !/^(INPUT|TEXTAREA|SELECT)$/.test(t)) {
      e.preventDefault();
      find.focus();
    }
  });
}

let top = {};

function render_build_meta() {
  const slot = $("#build-meta");
  const info = state.info || {};
  if (!slot) return;
  const ver = info.version ? `v${info.version}` : "v?";
  const bnum = info.build && info.build !== "0" ? `Build #${info.build}` : "";
  const bdate = info.build_date && info.build_date !== "unknown" ? info.build_date : "";
  const parts = [ver, bnum, bdate].filter(Boolean);
  slot.textContent = parts.join(" · ");
  slot.title = `OOTRR ${ver}${bnum ? ` · ${bnum}` : ""}${info.commit ? ` (${info.commit})` : ""}${bdate ? ` · ${bdate}` : ""}`;
}

function topbar() {
  render_build_meta();
  const schema = state.schema;
  const preset = h("select", { id: "m_preset" });
  preset.addEventListener("change", () => {
    const p = schema.presets.find((x) => x.id === preset.value);
    if (!p) return;
    state.vals = from_preset(schema, p);
    state.vals.navi_return = "everywhere";
    state.rolls = default_rolls();
    touch();
    show();
    toast(`Loaded preset: ${p.name}`);
  });
  const changed_n = h("span", { class: "mchanged" });
  const conflict_pill = h("button", { type: "button", class: "zn-conflict-pill hide", onclick: () => {
    const c = current_conflicts(effective(state.schema, state.vals));
    if (c.length) go(c[0].pages[0] || "config");
  } });
  const str = h("input", { type: "text", id: "m_string", readonly: true, "aria-label": "Settings string", spellcheck: "false" });
  const copy_btn = h("button", { type: "button", class: "btn", title: "Copy settings string", onclick: () => live.text && copy(live.text) }, "Copy");
  const share_btn = h("button", { type: "button", class: "btn", title: "Copy shareable URL with your current settings", onclick: () => { copy(location.href); toast("Shareable link copied!"); } }, "Share");
  const imp_btn = h("button", { type: "button", class: "btn", "aria-expanded": "false" }, "Import");
  const gen = h("button", { type: "button", class: "btn primary zn-forge-btn", id: "m_generate" }, icon("triforce", "zi sm"), h("span", { class: "zn-forge-txt" }, "Forge Seed"));
  gen.onclick = trigger_forge;

  const ta = h("textarea", { rows: "2", placeholder: "Paste an OOTRR1- settings string here…", "aria-label": "Settings string to import", spellcheck: "false" });
  const imp_out = h("div", { "aria-live": "polite" });
  const load = h("button", { type: "button", class: "btn primary" }, "Inscribe Settings");
  const seed_pick = h("input", { type: "file", accept: ".ootrr,.json,application/json", class: "hide" });
  const seed_btn = h("button", { type: "button", class: "btn", onclick: () => seed_pick.click() }, "Open Seed Scroll (.ootrr)");
  seed_pick.onchange = async () => {
    const f = seed_pick.files && seed_pick.files[0];
    seed_pick.value = "";
    if (!f) return;
    const err = await load_seed_file(f);
    if (err) return fill(imp_out, notice("error", err));
    fill(imp_out);
    toggle_import(false);
    go("seed");
    show();
  };
  const bar = h("div", { class: "importbar", hidden: true }, ta, h("div", { class: "row" }, load, seed_btn, seed_pick, h("button", { type: "button", class: "btn quiet", onclick: () => toggle_import(false) }, "Close")), imp_out);
  function toggle_import(open) {
    bar.hidden = !open;
    imp_btn.setAttribute("aria-expanded", String(open));
    if (open) ta.focus();
  }
  imp_btn.onclick = () => toggle_import(bar.hidden);
  load.onclick = async () => {
    const t = ta.value.trim();
    if (!t) return fill(imp_out, notice("warn", "Paste an OOTRR settings string first."));
    try {
      const r = await post("/api/settings/decode", { settings_string: t });
      state.vals = r.settings;
      state.vals.navi_return = "everywhere";
      state.rolls = default_rolls();
      touch();
      ta.value = "";
      fill(imp_out, notice("ok", "Settings inscribed onto the Slate!"), r.warnings.length ? notice("warn", r.warnings.join(" ")) : null);
      show();
    } catch (e) {
      fill(imp_out, notice("error", e.message));
    }
  };

  const box = $("#topbar");
  box.append(
    h("label", { class: "mfield", for: "m_preset" }, "Preset", preset),
    h("span", { id: "theme-slot" }),
    changed_n,
    conflict_pill,
    h("div", { class: "mstring" }, str, copy_btn, share_btn, imp_btn, gen),
  );
  box.after(bar);
  top = { preset, changed_n, conflict_pill, str, copy_btn, share_btn, gen };
}

const refresh_str = debounce(async () => {
  await refresh_string();
  top.str.value = live.text || live.error;
  top.copy_btn.disabled = !live.text;
  if (live.text) set_url_params(live.text, encode_rolls_param(state.rolls));
}, 180);

function draw_top() {
  const schema = state.schema;
  const eff = effective(schema, state.vals);
  const now = match_preset(schema, state.vals);
  fill(
    top.preset,
    h("option", { value: "" }, "Custom Quest"),
    schema.presets.map((p) => {
      const ok = p.supported !== false;
      return h("option", { value: p.id, disabled: !ok, title: ok ? p.tip : `Not woven in this build yet: ${(p.unsupported || []).join(", ")}` }, p.name);
    }),
  );
  top.preset.value = now || "";
  const rollCount = Object.keys((state.rolls && state.rolls.gates) || {}).length
    + (state.rolls.hints_mode === "random" ? 1 : 0)
    + (state.rolls.start_songs_mode === "random" ? 1 : 0)
    + (state.rolls.start_items_mode === "random" ? 1 : 0)
    + (state.rolls.start_random_things > 0 ? 1 : 0);
  const n = changed(schema, state.vals).length + rollCount;
  top.changed_n.textContent = n ? `${n} customized` : "Default rules";
  const extraCustom = state.plando.length > 0
    || Boolean(state.seed.trim())
    || state.race_seed
    || state.cosmetic.music !== "off"
    || state.cosmetic.sfx !== "off"
    || Object.keys(state.cosmetic.parts || {}).length > 0;
  const reset = $("#reset-all");
  if (reset) reset.disabled = n === 0 && !extraCustom;

  const conflicts = current_conflicts(eff);
  const errCount = conflicts.filter((c) => c.severity === "error").length;
  top.conflict_pill.classList.toggle("hide", conflicts.length === 0);
  top.conflict_pill.classList.toggle("err", errCount > 0);
  if (conflicts.length) {
    fill(top.conflict_pill, icon("warn", "zi xs"), `${conflicts.length} ${conflicts.length === 1 ? "Conflict" : "Conflicts"}`);
    top.conflict_pill.title = conflicts.map((c) => c.title).join("\n");
  }

  const miss = gen_missing();
  const isBusy = busy();
  top.gen.disabled = isBusy;
  top.gen.classList.toggle("busy", isBusy);
  top.gen.classList.toggle("needs-setup", Boolean(miss) && !isBusy);
  top.gen.classList.toggle("has-conflict", errCount > 0 && !isBusy);
  const txt = top.gen.querySelector(".zn-forge-txt");
  if (txt) {
    txt.textContent = run.phase === "generating" ? "Weaving…" : run.phase === "building" ? "Forging…" : miss ? "Setup & Forge" : "Forge Seed";
  }
  top.gen.title = isBusy
    ? "Forging in progress…"
    : miss
    ? `Click to point the Slate at ${miss}`
    : errCount > 0
    ? `Resolve ${errCount} conflict${errCount === 1 ? "" : "s"} before forging`
    : "Weave your randomized seed and download the mod archive (.zip)";
  refresh_str();
  gen_draw();
}

export function start_menu() {
  pages = state.schema.menu || [];
  index = build_index(state.schema, pages, FIELDS);
  set_pages(pages);
  topbar();
  sidebar();
  register("config", screen(() => config_page("config", "Quest Setup", "Realm files, launcher, and destiny")));
  register("laws", screen(laws_page));
  register("cosmetics", screen(() => config_page("cosmetics", "Hero's Attire & Sound", "Changes how Hyrule looks and sounds — never alters your seed")));
  register("mods", screen(() => {
    const [topHead, conf, grid] = config_page("mods", "Mod Merger", "Weave your randomized seed alongside other Hyrule mods");
    return [topHead, conf, h("p", { class: "notice warn mwarn" }, "Experimental Magic — Mod Merger is lightly tested. If anything behaves strangely in Hyrule, forge again without a Mod Merger folder."), grid];
  }));
  register("seed", screen(() => [head("seed", "Forged Quest", state.result ? `Seed · ${state.result.seed}` : ""), ...render_seed(show)]));
  register("plando", screen(plando_page));
  register("archipelago", screen(() => [head("archipelago"), ...ap_page()]));
  for (const p of pages) if (p.id !== "cosmetics") register(p.id, screen(() => settings_page(p)));
  set_first("config");
  on_show(() => {
    draw_nav();
    draw_top();
  });
  on_change(() => {
    draw_top();
    draw_nav();
  });
  on_run(() => {
    draw_top();
    draw_nav();
    if (current_page() === "seed" && !query.trim()) show();
  });
}
