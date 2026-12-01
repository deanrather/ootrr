import { h, fill, notice, copy, save_text, toast } from "./dom.js";
import { get, post, q, get_blob, post_blob } from "./api.js";
import { state, touch, color_request } from "./store.js";
import { effective } from "./rules.js";
import { button as report_button } from "./report.js";
import { panel as spoiler_panel, full_text } from "./spoiler.js";
import { gen_missing, mod_target, name_ok, update_used } from "./config.js";
import { mod_name, save_zip, zip_button } from "./download.js";
import { icon } from "./icons.js";
import { play } from "./sfx.js";
import { resolve_rolls, random_seed_code } from "./meta.js";

export const run = { phase: "idle", line: "", job: null, error: "", target: "", ticket: "", zip_name: "", downloaded: false };
const subs = new Set();
let pages = [];

export function set_pages(p) {
  pages = p;
}

export function on_run(fn) {
  subs.add(fn);
}

function changed() {
  for (const f of subs) f();
}

export const busy = () => run.phase === "generating" || run.phase === "building";

export function progress_text(p) {
  const base = `${p.seconds}s elapsed · attempt #${p.attempts}`;
  return p.fallback ? `${base} — invoking the Careful Weaver for these demanding rules…` : base;
}

function spoiler_for(res, used_vals) {
  if (!state.spoiler_log || res.race) return "";
  return full_text(res, { schema: state.schema, vals: used_vals || state.vals, pages, plando: state.plando, cosmetic: state.cosmetic, version: state.info && state.info.version });
}

async function build(res, used_vals) {
  const p = state.paths;
  if (!name_ok(p.name)) throw new Error("Mod name must be 1–64 letters, digits, spaces, or _ - ! . with no spaces at the ends.");
  run.phase = "building";
  run.line = "Forging Hyrule's mod archive…";
  run.target = mod_target();
  run.downloaded = false;
  changed();
  const r = await post("/api/build", {
    seed_text: res.seed_text,
    game_dir: p.game.trim(),
    update_dir: p.update.trim(),
    include_update: update_used() && state.include_update,
    mod_dir: p.mod.trim(),
    merge_dir: (p.merge || "").trim(),
    mod_name: p.name,
    host: p.host || "eden",
    music: state.cosmetic.music,
    sfx: state.cosmetic.sfx,
    ...color_request(state.cosmetic),
    cosmetic_seed: state.cosmetic.seed,
    title_logo: state.cosmetic.title !== false,
    delete_others: !!state.delete_others,
    spoiler_text: spoiler_for(res, used_vals),
  });
  run.target = r.target || run.target;
  for (let i = 0; i < 900; i++) {
    const job = await get(`/api/jobs/${r.job_id}`);
    run.job = job;
    changed();
    if (job.finished) {
      state.build_note = job.message || job.state;
      if (job.state !== "done") throw new Error(job.message || "The Forge faltered while crafting the mod.");
      const zname = mod_name(p.name, res.seed);
      run.zip_name = `${zname}.zip`;
      try {
        await save_zip(zname);
        run.downloaded = true;
      } catch (e) {
        run.error = `Your mod was forged, yet the automatic download stumbled: ${e.message}. Use the Download button below!`;
      }
      return;
    }
    await new Promise((ok) => setTimeout(ok, 400));
  }
  throw new Error("The build is taking too long. Check the server window.");
}

export async function generate() {
  if (busy()) return;
  const miss = gen_missing();
  if (miss) {
    run.phase = "failed";
    run.error = `Point the Slate to ${miss} on Quest Setup first!`;
    return changed();
  }
  const ticket = `g${Date.now().toString(36)}${Math.random().toString(36).slice(2, 10)}`;
  const t0 = Date.now();
  const seed_str = state.seed.trim() || random_seed_code();
  const { settings, rolled } = resolve_rolls(state.schema, effective(state.schema, state.vals), state.rolls, seed_str);
  state.rolled_summary = state.race_seed ? [] : rolled;
  Object.assign(run, { phase: "generating", line: "Consulting the Sages & weaving item placements…", job: null, error: "", target: "", ticket, zip_name: "", downloaded: false });
  changed();
  const timer = setInterval(async () => {
    try {
      const p = await get(`/api/generate/progress?ticket=${q(ticket)}`);
      if (p && p.running && run.phase === "generating") {
        run.line = progress_text(p);
        changed();
      }
    } catch {
      run.line = `${Math.round((Date.now() - t0) / 1000)}s elapsed…`;
    }
  }, 1000);
  try {
    const res = await post("/api/generate", {
      seed: seed_str,
      settings,
      spoiler: state.spoiler_log && !state.race_seed,
      race: !!state.race_seed,
      plando: state.plando,
      ticket,
    });
    clearInterval(timer);
    state.result = res;
    state.last_error = "";
    touch();
    await build(res, settings);
    run.phase = "done";
    play("enter");
    toast(`Mod forged! ${run.zip_name || "Ready to play"}`);
  } catch (e) {
    run.phase = "failed";
    run.error = e.message;
    state.last_error = e.message;
  }
  clearInterval(timer);
  changed();
}

export function cancel() {
  if (run.phase !== "generating") return;
  run.line = "Recalling the Sages…";
  changed();
  post("/api/generate/cancel", { ticket: run.ticket }).catch(() => {});
}

async function rebuild() {
  if (busy() || !state.result) return;
  Object.assign(run, { error: "", job: null, downloaded: false });
  try {
    await build(state.result, state.result.settings || state.vals);
    run.phase = "done";
    play("enter");
    toast(`Mod rebuilt! ${run.zip_name || "Download started"}`);
  } catch (e) {
    run.phase = "failed";
    run.error = e.message;
  }
  changed();
}

const SYMS = { done: ["ok", "✓"], failed: ["bad", "✗"], unavailable: ["wait", "–"], running: ["wait", "…"] };

function steps_view(job) {
  const allDone = Boolean(job.finished && job.state === "done");
  return h(
    "ul",
    { class: "steps-list" },
    job.steps.map((s) => {
      const effState = allDone && s.state !== "failed" && s.state !== "unavailable" ? "done" : s.state;
      const [k, c] = SYMS[effState] || SYMS.running;
      return h("li", null, h("span", { class: `mark ${k}`, "aria-hidden": "true" }, c), h("span", null, s.label));
    }),
  );
}

function forge_stepper() {
  const jobDone = Boolean(run.job && run.job.finished && run.job.state === "done");
  const isDone = run.phase === "done" || jobDone;
  const s1 = run.phase === "generating" ? "active" : (run.phase === "building" || isDone) ? "done" : run.phase === "failed" && !run.job ? "err" : "idle";
  const s2 = isDone ? "done" : run.phase === "building" ? "active" : run.phase === "failed" && run.job ? "err" : "idle";
  const s3 = isDone ? "done" : "idle";
  const node = (num, label, st) =>
    h("div", { class: `zn-step ${st}` },
      h("span", { class: "zn-step-dot" }, st === "done" ? "✓" : st === "err" ? "!" : num),
      h("span", { class: "zn-step-lbl" }, label));
  return h("div", { class: "zn-stepper" },
    node("1", "Weave Destiny", s1),
    h("span", { class: `zn-step-line ${s1 === "done" ? "done" : ""}` }),
    node("2", "Forge Mod Zip", s2),
    h("span", { class: `zn-step-line ${s2 === "done" ? "done" : ""}` }),
    node("3", "Quest Ready", s3));
}

function instructions() {
  const host = state.paths.host;
  const flat = host === "hookshot" || host === "longshot" || host === "nx2navi";
  return h(
    "div",
    { class: "msec zn-card" },
    h("div", { class: "zn-sec-head" }, h("h4", null, icon("scroll", "zi sm"), host === "longshot" ? "Entering Hyrule via Longshot" : "Entering Hyrule")),
    h(
      "ol",
      { class: "zn-guide-list" },
      host === "longshot"
        ? h("li", null, "Import the downloaded zip in the Longshot launcher, or unpack it into Longshot's mods folder. Its folder (0_OOTRR-<seed>) sorts first so it takes priority — keep one seed enabled at a time.")
        : flat
        ? h("li", null, "Unpack the downloaded zip into your mods folder so the archive lands at mods/0_OOTRR-<seed>/romfs.")
        : h("li", null, `Unpack the downloaded zip into your emulator's mod directory — it contains a folder named ${state.info.title_id} holding your randomized realm.`),
      h("li", null, "If you linked a Mod Merger folder, keep those mods enabled (and forge anew whenever you swap them)."),
      host === "longshot" ? null : h("li", null, "Enable the mod in your emulator's add-ons list if it has one."),
      h("li", null, "Begin a fresh save file — may the Goddesses smile upon your quest!"),
    ),
  );
}

export async function load_seed_file(f) {
  if (!f) return "Select a .ootrr seed scroll first.";
  if (f.size > 8 * 1024 * 1024) return "That scroll is far too heavy to be a seed file.";
  const text = await f.text();
  try {
    const res = await post("/api/seed/read", { seed_text: text });
    res.seed_text = text;
    res.file_name = f.name.replace(/[^A-Za-z0-9._-]/g, "-");
    state.vals = res.settings;
    state.vals.navi_return = "everywhere";
    state.result = res;
    state.rolled_summary = [];
    Object.assign(run, { phase: "idle", job: null, error: "", target: "", zip_name: "", downloaded: false });
    touch();
    return "";
  } catch (e) {
    return e.message;
  }
}

async function open_file(pick, out, redraw) {
  const f = pick.files && pick.files[0];
  pick.value = "";
  if (!f) return;
  const err = await load_seed_file(f);
  if (err) return fill(out, notice("error", err));
  redraw();
}

function files_note() {
  const res = state.result;
  if (res && res.race) return " (Race Seed — Seed.ootrr sealed inside, no spoiler)";
  return state.spoiler_log ? " (includes Spoiler.txt & Seed.ootrr)" : "";
}

const hash_icons = new Map();

async function icon_blob(id) {
  const game = state.paths.game.trim();
  if (game) {
    try {
      return await post_blob("/api/hash-icon", { id, game_dir: game, update_dir: state.paths.update.trim() });
    } catch {
      // Fall back to the tracker's game folder.
    }
  }
  return get_blob(`/api/tracker/icon?id=${q(id)}`);
}

function icon_of(id) {
  const key = `${state.paths.game.trim()}\n${id}`;
  if (!hash_icons.has(key)) {
    const p = icon_blob(id).then((b) => createImageBitmap(b)).catch(() => null);
    hash_icons.set(key, p);
    p.then((bmp) => {
      if (!bmp) hash_icons.delete(key);
    });
  }
  return hash_icons.get(key);
}

export function hash_row(res) {
  const names = Array.isArray(res.hash) ? res.hash : [];
  const ids = Array.isArray(res.hash_ids) ? res.hash_ids : [];
  return h(
    "span",
    { class: "hashrow" },
    names.map((n, i) => {
      const cv = ids[i] ? h("canvas", { width: "56", height: "56", "aria-hidden": "true", class: "hashicon" }) : null;
      if (cv) {
        icon_of(ids[i]).then((bmp) => {
          if (!bmp) return cv.remove();
          cv.getContext("2d").drawImage(bmp, 0, 0, 56, 56);
        });
      }
      return h("span", { class: "hashitem" }, cv, n);
    }),
  );
}

function summary(res) {
  return h(
    "dl",
    { class: "kv" },
    h("dt", null, "Seed"),
    h("dd", { class: "mono" }, res.seed),
    h("dt", null, "Settings String"),
    h("dd", { class: "mono" }, res.settings_string),
    h("dt", null, "Checksum"),
    h("dd", { class: "mono" }, res.checksum),
    res.race ? [h("dt", null, "Title Relics"), h("dd", null, hash_row(res))] : null,
    h("dt", null, "Randomized Checks"),
    h("dd", null, res.race ? "Sealed (Race Seed)" : String(res.placement_count)),
  );
}

export function render_seed(redraw) {
  const res = state.result;
  const out = h("div", { "aria-live": "polite" });
  const pick = h("input", { type: "file", accept: ".ootrr,.json,application/json", class: "hide" });
  pick.onchange = () => open_file(pick, out, redraw);
  const open_btn = h("button", { type: "button", class: "btn", onclick: () => pick.click() }, "Open Seed Scroll (.ootrr)");
  const kids = [];

  if (run.phase !== "idle") kids.push(forge_stepper());

  if (run.phase === "generating") {
    kids.push(h("div", { class: "msec zn-card zn-hero-status working" },
      h("div", { class: "zn-sec-head" }, h("h4", null, icon("spark", "zi sm"), "Weaving Destiny")),
      h("progress", { "aria-label": "Generating seed" }),
      h("p", { class: "muted" }, run.line),
      h("div", { class: "row" }, h("button", { type: "button", class: "btn", onclick: cancel }, "Cancel"))));
  }

  if (run.phase === "building" || (run.job && run.phase !== "generating")) {
    const job = run.job;
    const done = job && job.finished && job.state === "done";
    kids.push(h("div", { class: `msec zn-card ${done ? "zn-hero-status success" : "zn-hero-status working"}` },
      h("div", { class: "zn-sec-head" }, h("h4", null, icon(done ? "check" : "triforce", "zi sm"), done ? "Hyrule Awaits — Mod Forged!" : "Forging Your Mod Archive")),
      done ? h("p", { class: "zn-victory-lead" }, `Success! ${run.zip_name || "Your mod zip"}${files_note()} ${run.downloaded ? "has been sent to your browser's Downloads." : "is forged and ready to download below."}`) : null,
      done ? h("div", { class: "row zn-victory-acts" },
        zip_button(mod_name(state.paths.name, res && res.seed), (e) => { run.error = e.message; changed(); }),
        res ? h("button", { type: "button", class: "btn", onclick: () => save_text(res.file_name || "seed.ootrr", res.seed_text) }, res.race ? "Download Race Scroll" : "Download Seed Scroll") : null,
        res ? h("button", { type: "button", class: "btn", onclick: () => copy(res.settings_string) }, "Copy Settings String") : null) : null,
      job && !job.finished ? h("progress", { max: "100", value: String(job.percent), "aria-label": "Build progress" }) : null,
      job ? steps_view(job) : h("p", { class: "muted" }, run.line),
      job && job.message && !done && job.finished ? notice("error", job.message) : null,
      done && job.message ? h("details", { class: "fold" }, h("summary", null, "Inspect Forge Report"), h("pre", { class: "report" }, job.message)) : null));
  }

  if (run.phase === "failed" && run.error) {
    kids.push(h("div", { class: "msec zn-card zn-hero-status fail" },
      h("div", { class: "zn-sec-head" }, h("h4", null, icon("warn", "zi sm"), "The Forge Encountered a Shadow")),
      notice("error", run.error),
      h("div", { class: "row" }, h("button", { type: "button", class: "btn primary", onclick: generate }, "Try Forging Again"))));
  }

  if (!res) {
    if (run.phase === "idle") {
      kids.push(h("div", { class: "msec zn-card" },
        h("div", { class: "zn-sec-head" }, h("h4", null, icon("scroll", "zi sm"), "No Quest Forged Yet")),
        h("p", { class: "muted" }, "Set your v1.1.1 Hyrule game folder on Quest Setup, tailor your rules, and press Forge Seed at the top right — or open an existing .ootrr scroll below."),
        h("div", { class: "row" }, open_btn, pick),
        out));
    } else {
      kids.push(h("div", { class: "row" }, open_btn, pick), out);
    }
    return kids;
  }

  const rebuild_btn = h("button", { type: "button", class: "btn", disabled: busy() || Boolean(gen_missing()), onclick: rebuild }, "Rebuild This Seed");
  const open_mod = zip_button(mod_name(state.paths.name, res.seed), (e) => fill(out, notice("error", e.message)));

  if (!res.race && Array.isArray(state.rolled_summary) && state.rolled_summary.length) {
    kids.push(h("div", { class: "msec zn-card zn-rolled-card" },
      h("div", { class: "zn-sec-head" }, h("h4", null, icon("dice", "zi sm"), "Rolled by Fate")),
      h("dl", { class: "kv" }, state.rolled_summary.flatMap((x) => [h("dt", null, x.label), h("dd", null, x.value)]))));
  }

  kids.push(
    res.placements_ready === false ? notice("warn", "No treasures were shuffled in this seed. Turn on a shuffle option if you wish items to roam.") : null,
    res.warnings && res.warnings.length ? notice("warn", res.warnings.join(" ")) : null,
    Array.isArray(res.notes) && res.notes.length
      ? h("details", { class: "msec zn-card fold" }, h("summary", null, `Chronicle of Active Rules (${res.notes.length})`), h("pre", { class: "report" }, res.notes.join("\n")))
      : null,
    state.plando.length && res.report && res.report.includes("Plandomizer:")
      ? notice("info", `Plandomizer woven: ${state.plando.length} hand-placed ${state.plando.length === 1 ? "treasure" : "treasures"}. Share the .ootrr scroll to recreate this exact world.`)
      : null,
    h(
      "details",
      { class: "msec zn-card fold", open: run.phase !== "done" },
      h("summary", null, `Quest Ledger · ${res.seed}`),
      summary(res),
      h(
        "div",
        { class: "row" },
        h("button", { type: "button", class: "btn", onclick: () => save_text(res.file_name || "seed.ootrr", res.seed_text) }, res.race ? "Download Race Scroll" : "Download Seed Scroll"),
        h("button", { type: "button", class: "btn", onclick: () => copy(res.settings_string) }, "Copy Settings String"),
        report_button(res),
        open_mod,
        rebuild_btn,
        open_btn,
        pick,
      ),
      out,
    ),
    res.race
      ? h("div", { class: "msec zn-card" },
        h("div", { class: "zn-sec-head" }, h("h4", null, icon("shield", "zi sm"), "Sealed Race Seed")),
        notice("info", "No spoiler log exists for this race. Share Seed.ootrr so every runner builds the exact same Hyrule and sees these five relics beneath the title logo:"),
        h("p", null, hash_row(res)))
      : h("div", { class: "msec zn-card" },
        h("div", { class: "zn-sec-head" }, h("h4", null, icon("eye", "zi sm"), "Spoiler Log")),
        spoiler_panel(res, true)),
    instructions(),
  );
  return kids;
}
