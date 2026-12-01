import { h, fill, debounce } from "./dom.js";
import { get, q } from "./api.js";
import { state, touch } from "./store.js";
import { colour_editor } from "./cosmetics.js";
import { pick_folder, pick_package } from "./picker.js";
import { tip_button } from "./tooltip.js";
import { marked, flair_badges } from "./controls.js";
import { icon } from "./icons.js";

const NAME_RE = /^[A-Za-z0-9 _\-!.]{1,64}$/;

export function name_ok(s) {
  const t = s.replaceAll("<seed>", "seed");
  return NAME_RE.test(t) && !t.includes("..") && t.trim() === t;
}

export function gen_missing() {
  const miss = [];
  if (!state.paths.game.trim()) miss.push("your v1.1.1 Hyrule game folder");
  else if (update_needed() && !state.paths.update.trim()) miss.push("the v1.1.1 update folder");
  return miss.join(" and ");
}

export function update_needed() {
  const r = state.game_check;
  return !!(r && r.needs_update && !r.update_auto);
}

export function update_used() {
  const r = state.game_check;
  return !!(r && r.ok && r.update);
}

export function mod_target() {
  const base = state.paths.mod.trim();
  if (!base || !state.info) return "";
  const sep = state.info.sep;
  const flat = ["hookshot", "nx2navi"].includes(state.paths.host);
  const mid = flat ? "" : `${state.info.title_id}${sep}`;
  return `${base}${base.endsWith(sep) ? "" : sep}${mid}${state.paths.name}`;
}

const HOSTS = [
  { id: "eden", label: "Lichii / Eden" },
  { id: "hookshot", label: "Hookshot" },
  { id: "longshot", label: "Longshot" },
  { id: "nx2navi", label: "NX2navi" },
];
const SHUFFLE = (what) => [
  { id: "off", label: `Original ${what}` },
  { id: "grouped", label: `Shuffle by mood (${what === "music" ? "similar tracks" : "similar sounds"})` },
  { id: "anywhere", label: `Wild shuffle across all ${what === "music" ? "melodies" : "sounds"}` },
];

const CONFIG = { id: "config", label: "Quest Setup", heading: "Sanctuary" };
const COSMETICS = { id: "cosmetics", label: "Cosmetics", heading: "Quest Setup" };
const MODS = { id: "mods", label: "Mod Merger", heading: "Mods" };

export const FIELDS = [
  { id: "game", page: CONFIG, section: "Realm Files", label: "Game Folder or Package (v1.1.1)",
    tip: "Point the Slate at your extracted v1.1.1 game files, or a .nup / .nx package. Your original files are only read — never altered." },
  { id: "host", page: CONFIG, section: "Realm Files", label: "Target Launcher / Emulator",
    tip: "Choose where you launch Hyrule so the forged zip lands in the right folder layout. Archipelago requires Longshot." },
  { id: "merge", page: MODS, section: "Mods", label: "Mod Merger Folder (Optional)",
    tip: "Point to the folder holding your other mods so OOTRR weaves them together — custom models, voices, and text mods keep working. Rebuild whenever your other mods change." },
  { id: "seed", page: CONFIG, section: "Destiny & Seed", label: "Seed Name",
    tip: "Inscribe a word or phrase to forge the exact same Hyrule again, or leave it blank to let fate choose." },
  { id: "spoiler_log", page: CONFIG, section: "Destiny & Seed", label: "Include Spoiler Log",
    tip: "Tuck Spoiler.txt and Seed.ootrr inside the mod zip so you can consult where every treasure hides." },
  { id: "race_seed", page: CONFIG, section: "Destiny & Seed", label: "Forge a Race Seed",
    tip: "Seals away the spoiler log for all players. Share Seed.ootrr so every runner builds the exact same world and sees the same five relics on the title screen." },
  { id: "music", page: COSMETICS, section: "Music & Sound", label: "Music Shuffle", choices: [...SHUFFLE("music"), { id: "none", label: "Silent Hyrule (No Music)" }],
    tip: "Rearrange Hyrule's soundtrack. Fanfares only trade with fanfares. Silent Hyrule mutes all music, including Saria's tune in the Lost Woods." },
  { id: "sfx", page: COSMETICS, section: "Music & Sound", label: "Sound Effect Shuffle", choices: SHUFFLE("sounds"), tip: "Scramble swords, rupees, Cuccos, and chimes across the land." },
  { id: "title_logo", page: COSMETICS, section: "Title Screen", label: "Show Randomizer Crest Under Logo",
    tip: "Adds the Randomizer banner beneath the title logo. Switch off if another mod customizes the title screen." },
  { id: "colors", page: COSMETICS, section: "Hero's Attire", label: "Equipment & Tunic Colours",
    tip: "Dye Link's tunics, blades, shields, Navi's glow, and more. Lock your favorites and roll the rest!" },
  { id: "cosseed", page: COSMETICS, section: "Hero's Attire", label: "Cosmetic Seed", tip: "Leave blank for fresh hues and melodies each build, or paste a cosmetic seed to keep your favorite look." },
].map((f) => ({ ...f, page_label: f.page.label, heading: f.page.heading, page: f.page.id }));

function set_status(el, kind, title) {
  el.className = `stat ${kind}`;
  el.textContent = kind === "ok" ? "✓" : kind === "bad" ? "✗" : "";
  el.title = title;
  el.setAttribute("aria-label", title);
  el.hidden = kind === "none";
}

function row(f, terms, control, extra, badge) {
  const tip = tip_button(f.label, () => f.tip);
  const flairs = flair_badges({ id: f.id, tip: f.tip });
  const check = f.id === "spoiler_log" || f.id === "race_seed" || f.id === "delete_others" || f.id === "title_logo";
  const head = check
    ? h("div", { class: "wl" }, h("label", { class: "chk zn-switch", for: `f_${f.id}` }, control, h("span", { class: "zn-track", "aria-hidden": "true" }), h("span", { class: "zn-lbl" }, marked(f.label, terms))), tip, ...flairs)
    : h("div", { class: "wl" }, h("label", { for: `f_${f.id}` }, marked(f.label, terms)), tip, ...flairs, badge || null);
  return h("div", { class: "w", "data-id": f.id }, head, check ? null : control, extra);
}

function select(id, choices, value, onchange) {
  const sel = h("select", { id: `f_${id}` }, choices.map((c) => h("option", { value: c.id }, c.label)));
  sel.value = value;
  sel.addEventListener("change", () => onchange(sel.value));
  return sel;
}

const PACKAGE = /\.(nup|nx)$/i;

function start_of(v) {
  const t = v.trim();
  if (!PACKAGE.test(t)) return t;
  const i = Math.max(t.lastIndexOf("/"), t.lastIndexOf("\\"));
  return i > 0 ? t.slice(0, i) : "";
}

function pick_button(label, aria, pick, start, title, done) {
  const b = h("button", { type: "button", class: "btn", "aria-label": aria, onclick: async () => {
    b.disabled = true;
    let v = null;
    try {
      v = await pick(start_of(start()), title);
    } finally {
      b.disabled = false;
    }
    if (v) done(v);
  } }, label);
  return b;
}

function update_box(recheck) {
  const p = state.paths;
  const out = h("div", { class: "why err", "aria-live": "polite" });
  const stat = h("span", { class: "stat", role: "img", hidden: true });
  const inp = h("input", { type: "text", id: "f_update", value: p.update, spellcheck: "false", autocomplete: "off", placeholder: "Folder, .nup, or .nx holding the v1.1.1 update" });
  const later = debounce(recheck, 350);
  inp.addEventListener("input", () => {
    p.update = inp.value;
    touch();
    later();
  });
  const set = (v) => {
    inp.value = v;
    p.update = v;
    touch();
    recheck();
  };
  const from = () => inp.value.trim() || p.game.trim();
  const browse = pick_button("Browse", "Browse for the v1.1.1 update folder", pick_folder, from, "Choose the v1.1.1 update folder", set);
  const pack = pick_button("Package…", "Pick the v1.1.1 update as a .nup or .nx file", pick_package, from, "Choose the v1.1.1 update .nup or .nx", set);
  const use = h("button", { type: "button", class: "btn small", onclick: () => use.dataset.path && set(use.dataset.path) });
  const hint = h("div", { class: "pathrow", hidden: true }, use);
  const tip = tip_button("v1.1.1 update folder", () => "Required because the base dump above is v1.0.0. Point to your v1.1.1 update folder or .nup / .nx package; it is only read, never altered.");
  const folder = h("div", { class: "w sub", hidden: true },
    h("div", { class: "wl" }, h("label", { for: "f_update" }, "v1.1.1 Update Folder or Package (Required)"), tip, stat),
    h("div", { class: "pathrow" }, inp, browse, pack), hint, out);
  const box = h("input", { type: "checkbox", id: "f_include_update", class: "zn-chk-inp", checked: state.include_update });
  box.addEventListener("change", () => {
    state.include_update = box.checked;
    touch();
  });
  const btip = tip_button("Bundle v1.1.1 update inside mod", () => "Copies the v1.1.1 update files beneath the randomizer mod so it runs on a v1.0.0 install. Leave off if your emulator already has v1.1.1 installed. Never share a mod bundled with game files.");
  const include = h("div", { class: "w sub", hidden: true },
    h("div", { class: "wl" }, h("label", { class: "chk zn-switch", for: "f_include_update" }, box, h("span", { class: "zn-track", "aria-hidden": "true" }), h("span", { class: "zn-lbl" }, "Bundle v1.1.1 update inside the mod")), btip));
  const show = (r) => {
    const need = !!(r && r.needs_update);
    folder.hidden = !need || !!(r && r.update_auto);
    include.hidden = !(r && r.ok && r.update);
    out.textContent = "";
    const sug = !folder.hidden && !p.update.trim() && r && r.update_hint;
    hint.hidden = !sug;
    if (sug) {
      const parts = r.update_hint.split(/[\\/]/).filter(Boolean);
      use.textContent = `Use ${parts.slice(-2).join("/")}`;
      use.title = r.update_hint;
      use.setAttribute("aria-label", `Use v1.1.1 update at ${r.update_hint}`);
      use.dataset.path = r.update_hint;
    }
    if (!need || folder.hidden || !p.update.trim()) return set_status(stat, "none", "");
    if (r.update_problems && r.update_problems.length) {
      set_status(stat, "bad", "Not a usable v1.1.1 update");
      out.textContent = r.update_problems.join(" ");
    } else if (r.update) set_status(stat, "ok", `v1.1.1 update ready at ${r.update}`);
    else set_status(stat, "none", "");
  };
  return { el: h("div", null, folder, include), show };
}

function found_text(r) {
  const what = r.pack ? `${r.pack} package` : "Hyrule dump";
  if (!r.update) return `${what} verified at ${r.romfs}`;
  if (r.update === r.romfs) return `${what} verified at ${r.romfs} (v1.1.1 included)`;
  return `v1.0.0 base at ${r.romfs} + v1.1.1 update at ${r.update}`;
}

export function field_el(f, terms = []) {
  const p = state.paths;
  const cos = state.cosmetic;
  if (f.id === "host") {
    return row(f, terms, select("host", HOSTS, p.host || "eden", (v) => {
      p.host = v;
      touch();
    }));
  }
  if (f.id === "game" || f.id === "mod") {
    const out = h("div", { class: "why err", "aria-live": "polite" });
    const upd = f.id === "game" ? update_box(() => check()) : null;
    const stat = h("span", { class: "stat", role: "img", hidden: true });
    const inp = h("input", { type: "text", id: `f_${f.id}`, value: p[f.id], spellcheck: "false", autocomplete: "off",
      placeholder: f.id === "game" ? "Path to extracted v1.1.1 RomFS, or a .nup / .nx file" : "Folder your emulator loads mods from" });
    const check = async () => {
      const v = p[f.id].trim();
      out.textContent = "";
      if (!v) {
        if (upd) {
          state.game_check = null;
          upd.show(null);
        }
        return set_status(stat, "none", "");
      }
      set_status(stat, "wait", "Inspecting realm files…");
      try {
        if (f.id === "game") {
          const u = p.update.trim();
          const r = await get(`/api/validate?path=${q(v)}${u ? `&update=${q(u)}` : ""}`);
          if (v !== p.game.trim() || u !== p.update.trim()) return;
          state.game_check = r;
          if (r.ok) set_status(stat, "ok", found_text(r));
          else {
            set_status(stat, "bad", "Not a usable Hyrule game folder");
            out.textContent = r.problems.join(" ");
          }
          upd.show(r);
          touch();
        } else {
          await get(`/api/fs?path=${q(v)}`);
          if (v !== p.mod.trim()) return;
          state.mod_check = { ok: true };
          set_status(stat, "ok", "Folder verified");
        }
      } catch (e) {
        if (f.id === "mod") state.mod_check = { ok: false };
        if (upd) upd.show(null);
        set_status(stat, "bad", e.message);
        out.textContent = e.message;
      }
    };
    const later = debounce(check, 350);
    inp.addEventListener("input", () => {
      p[f.id] = inp.value;
      touch();
      later();
    });
    const set = (v) => {
      inp.value = v;
      p[f.id] = v;
      touch();
      check();
    };
    const from = () => inp.value.trim();
    const browse = pick_button(f.id === "game" ? "Folder" : "Browse", f.id === "game" ? "Browse for extracted game folder" : "Browse for mod folder", pick_folder, from, f.id === "game" ? "Select extracted game folder" : "Select mod folder", set);
    const pack = f.id === "game" ? pick_button(".nup", "Pick game .nup or .nx file", pick_package, from, "Select game .nup or .nx", set) : null;
    check();
    return row(f, terms, h("div", { class: "pathrow" }, inp, browse, pack), [out, upd && upd.el], stat);
  }
  if (f.id === "merge") {
    const out = h("div", { class: "why err", "aria-live": "polite" });
    const stat = h("span", { class: "stat", role: "img", hidden: true });
    const inp = h("input", { type: "text", id: "f_merge", value: p.merge || "", spellcheck: "false", autocomplete: "off", placeholder: "Optional path to mods folder for Mod Merger" });
    const check = async () => {
      const v = (p.merge || "").trim();
      out.textContent = "";
      if (!v) return set_status(stat, "none", "");
      set_status(stat, "wait", "Inspecting folder…");
      try {
        await get(`/api/fs?path=${q(v)}`);
        if (v !== (p.merge || "").trim()) return;
        set_status(stat, "ok", "Folder verified");
      } catch (e) {
        set_status(stat, "bad", e.message);
        out.textContent = e.message;
      }
    };
    const later = debounce(check, 350);
    inp.addEventListener("input", () => {
      p.merge = inp.value;
      touch();
      later();
    });
    const set = (v) => {
      inp.value = v;
      p.merge = v;
      touch();
      check();
    };
    const browse = pick_button("Browse", "Browse for Mod Merger folder", pick_folder, () => inp.value.trim(), "Select Mod Merger folder", set);
    check();
    return row(f, terms, h("div", { class: "pathrow" }, inp, browse), [out], stat);
  }
  if (f.id === "name") {
    const out = h("div", { class: "hint", "aria-live": "polite" });
    const inp = h("input", { type: "text", id: "f_name", value: p.name, spellcheck: "false", autocomplete: "off", maxlength: "64" });
    const show = () => {
      if (!name_ok(p.name)) return fill(out, h("span", { class: "mark bad" }, "Name must be 1–64 letters, digits, spaces, or _ - ! . with no spaces at the ends."));
      const t = mod_target();
      fill(out, t ? `Output path: ${t}` : "");
    };
    inp.addEventListener("input", () => {
      p.name = inp.value;
      touch();
      show();
    });
    show();
    return row(f, terms, inp, out);
  }
  if (f.id === "seed") {
    const inp = h("input", { type: "text", id: "f_seed", value: state.seed, maxlength: "100", spellcheck: "false", autocomplete: "off", placeholder: "Leave blank to let destiny choose…" });
    inp.addEventListener("input", () => {
      state.seed = inp.value;
      touch();
    });
    return row(f, terms, inp);
  }
  if (f.id === "delete_others") {
    const box = h("input", { type: "checkbox", id: "f_delete_others", class: "zn-chk-inp", checked: !!state.delete_others });
    box.addEventListener("change", () => {
      state.delete_others = box.checked;
      touch();
    });
    return row(f, terms, box);
  }
  if (f.id === "spoiler_log") {
    const box = h("input", { type: "checkbox", id: "f_spoiler_log", class: "zn-chk-inp", checked: state.spoiler_log });
    box.addEventListener("change", () => {
      state.spoiler_log = box.checked;
      touch();
    });
    return row(f, terms, box);
  }
  if (f.id === "race_seed") {
    const box = h("input", { type: "checkbox", id: "f_race_seed", class: "zn-chk-inp", checked: !!state.race_seed });
    box.addEventListener("change", () => {
      state.race_seed = box.checked;
      touch();
    });
    return row(f, terms, box);
  }
  if (f.id === "title_logo") {
    const box = h("input", { type: "checkbox", id: "f_title_logo", class: "zn-chk-inp", checked: cos.title !== false });
    box.addEventListener("change", () => {
      cos.title = box.checked;
      touch();
    });
    return row(f, terms, box);
  }
  if (f.id === "colors") return row(f, terms, colour_editor());
  if (f.id === "music" || f.id === "sfx") {
    return row(f, terms, select(f.id, f.choices, cos[f.id], (v) => {
      cos[f.id] = v;
      touch();
    }));
  }
  const inp = h("input", { type: "text", id: "f_cosseed", value: cos.seed, spellcheck: "false", autocomplete: "off", maxlength: "64", placeholder: "Leave blank for fresh random hues & music each build" });
  inp.addEventListener("input", () => {
    cos.seed = inp.value;
    touch();
  });
  return row(f, terms, inp);
}

export function gen_line(on_forge) {
  const wrap = h("div", { class: "zn-ready-bar", "aria-live": "polite" });
  const draw = () => {
    const miss = gen_missing();
    wrap.classList.toggle("ready", !miss);
    wrap.classList.toggle("needs", Boolean(miss));
    const msg = miss
      ? `Provide ${miss} to awaken the Forge.`
      : `All seals aligned! Forging crafts your mod zip${state.race_seed ? " as a Race Seed (no spoiler log, Seed.ootrr inside)" : state.spoiler_log ? " with Spoiler.txt & Seed.ootrr inside" : ""}.`;
    fill(
      wrap,
      h("div", { class: "zn-ready-msg" }, icon(miss ? "warn" : "check", "zi sm"), h("span", null, msg)),
      on_forge
        ? h("button", { type: "button", class: "btn primary zn-hero-forge", disabled: Boolean(miss), onclick: on_forge }, icon("triforce", "zi sm"), "Forge Seed & Mod")
        : null,
    );
  };
  draw();
  return { el: wrap, draw };
}

export function page_fields(page) {
  const secs = new Map();
  for (const f of FIELDS.filter((x) => x.page === page)) {
    if (!secs.has(f.section)) secs.set(f.section, []);
    secs.get(f.section).push(f);
  }
  return secs;
}
