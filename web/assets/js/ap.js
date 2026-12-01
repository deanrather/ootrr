import { h, fill, notice, save_text, debounce } from "./dom.js";
import { get, get_blob, post, q } from "./api.js";
import { state, color_request } from "./store.js";
import { effective, match_preset } from "./rules.js";
import { gen_missing, update_used } from "./config.js";
import { pick_folder } from "./picker.js";
import { save_zip, zip_button } from "./download.js";
import { go } from "./nav.js";

const KEY = "ootrr.ap";
const NAME_MAX = 16;

const ap = { folder: "", name: "", address: "", loaded: false, setup: null, checking: false, setup_error: "", installing: false, data: "", file: "", sum: null, phase: "idle", job: null, error: "", target: "" };
let subs = [];

function changed() {
  for (const f of subs) f();
}

const desktop = () => !(state.info && state.info.desktop === false);

function load() {
  if (ap.loaded) return;
  ap.loaded = true;
  try {
    const s = JSON.parse(localStorage.getItem(KEY) || "null");
    if (s && typeof s === "object") {
      for (const k of ["folder", "name", "address"]) if (typeof s[k] === "string") ap[k] = s[k].slice(0, 1000);
    }
  } catch {
    ap.folder = "";
  }
  if (desktop()) check();
}

function save() {
  try {
    localStorage.setItem(KEY, JSON.stringify({ folder: ap.folder, name: ap.name, address: ap.address }));
  } catch {
    return;
  }
}

export const ap_busy = () => ap.phase === "building";

async function check() {
  const asked = ap.folder.trim();
  ap.checking = true;
  ap.setup_error = "";
  changed();
  try {
    const r = await get(`/api/ap/setup${asked ? `?path=${q(asked)}` : ""}`);
    if (asked !== ap.folder.trim()) return;
    if (!asked && r.guess) {
      ap.folder = r.guess;
      save();
      ap.checking = false;
      return check();
    }
    ap.setup = r;
  } catch (e) {
    if (asked !== ap.folder.trim()) return;
    ap.setup = null;
    ap.setup_error = e.message;
  }
  ap.checking = false;
  changed();
}

async function install() {
  if (ap.installing) return;
  ap.installing = true;
  ap.setup_error = "";
  changed();
  try {
    ap.setup = await post("/api/ap/setup", { path: ap.folder.trim() });
  } catch (e) {
    ap.setup_error = e.message;
  }
  ap.installing = false;
  changed();
}

function mark(ok, label, detail) {
  const [k, c] = ok === null ? ["wait", "–"] : ok ? ["ok", "✓"] : ["bad", "✗"];
  return h("li", null, h("span", { class: `mark ${k}`, "aria-hidden": "true" }, c), h("span", null, label, detail ? h("span", { class: "muted" }, `  ${detail}`) : null));
}

function setup_status() {
  const s = ap.setup;
  if (ap.checking && !s) return h("p", { class: "muted" }, "Scouting Archipelago sanctuary…");
  if (ap.setup_error && !s) return notice("error", ap.setup_error);
  if (!s || !ap.folder.trim()) return notice("info", "Point the Slate to your Archipelago folder (containing ArchipelagoLauncher, v0.6.7 or newer).");
  if (!s.found) return [h("ul", { class: "steps-list" }, mark(false, "Archipelago not found", `in ${s.path}`)), notice("warn", "Choose the folder holding ArchipelagoLauncher.")];
  const w = s.world || {};
  const world_detail = !w.installed ? "" : w.current ? `v${w.version}` : w.built_by ? `v${w.version || "unknown"} from OOTRR ${w.built_by} (this Slate is ${s.app_version})` : "placed by hand — versions may differ";
  const btn = h("button", { type: "button", class: "btn primary", disabled: ap.installing, onclick: install }, ap.installing ? "Binding…" : "Bind Archipelago to OOTRR");
  return [
    h(
      "ul",
      { class: "steps-list" },
      mark(true, "Archipelago found", `in ${s.path}`),
      mark(w.installed ? (w.current ? true : null) : false, w.installed ? (w.current ? "OOTRR world installed" : "OOTRR world from another version") : "OOTRR world not installed", world_detail),
      mark(s.knows_app, s.knows_app ? "Archipelago knows this OOTRR Slate" : s.host_exe ? "Archipelago points to another OOTRR app" : "Archipelago does not know this OOTRR Slate yet", s.knows_app ? "" : s.host_exe),
    ),
    ap.setup_error ? notice("error", ap.setup_error) : null,
    s.ready
      ? notice("ok", "Archipelago is bound and ready! Re-bind here whenever you update OOTRR.")
      : [h("p", { class: "muted" }, `Places the OOTRR world (v${s.world_version}) into custom_worlds and records this Slate in host.yaml. Close Archipelago before binding.`), h("div", { class: "row" }, btn)],
  ];
}

function setup_section() {
  if (!desktop()) {
    return h(
      "div",
      { class: "msec zn-card" },
      h("div", { class: "zn-sec-head" }, h("h4", null, "1. Bind Archipelago")),
      notice("info", "The browser cannot reach your Archipelago folder directly. Save ootrr.apworld in step 2 and drop it into Archipelago's custom_worlds folder (v0.6.7+), or use the desktop OOTRR app for automatic binding."),
    );
  }
  const inp = h("input", { type: "text", id: "ap_folder", value: ap.folder, spellcheck: "false", autocomplete: "off", placeholder: "Folder where Archipelago is installed" });
  const later = debounce(check, 400);
  inp.addEventListener("input", () => {
    ap.folder = inp.value;
    save();
    later();
  });
  const browse = h("button", { type: "button", class: "btn", onclick: async () => {
    browse.disabled = true;
    let v = null;
    try {
      v = await pick_folder(inp.value.trim(), "Select the Archipelago folder");
    } finally {
      browse.disabled = false;
    }
    if (!v) return;
    inp.value = v;
    ap.folder = v;
    save();
    check();
  } }, "Browse");
  const again = h("button", { type: "button", class: "btn", onclick: check }, "Re-check");
  const out = h("div", { "aria-live": "polite" });
  subs.push(() => {
    if (document.activeElement !== inp && inp.value !== ap.folder) inp.value = ap.folder;
    fill(out, setup_status());
  });
  return h("div", { class: "msec zn-card" }, h("div", { class: "zn-sec-head" }, h("h4", null, "1. Bind Archipelago")), h("div", { class: "w" }, h("div", { class: "wl" }, h("label", { for: "ap_folder" }, "Archipelago Sanctuary Folder")), inp, h("div", { class: "row" }, browse, again)), out);
}

function name_input(id) {
  const inp = h("input", { type: "text", id, value: ap.name, maxlength: String(NAME_MAX), spellcheck: "false", autocomplete: "off", placeholder: "Your Hero name in the room" });
  inp.addEventListener("input", () => {
    ap.name = inp.value;
    save();
    for (const other of document.querySelectorAll("input.ap-name")) if (other !== inp) other.value = ap.name;
  });
  inp.classList.add("ap-name");
  return inp;
}

function world_line() {
  const id = match_preset(state.schema, state.vals);
  const p = id && state.schema.presets.find((x) => x.id === id);
  return p
    ? `Your realm carries the “${p.name}” preset. Tweak your settings on the other tablets first if you wish to alter it.`
    : "Your realm carries your custom settings from the other tablets. Tweak them first if you wish to change your YAML.";
}

function player_section() {
  const out = h("div", { "aria-live": "polite" });
  const save_btn = h("button", { type: "button", class: "btn primary", onclick: async () => {
    if (!ap.name.trim()) return fill(out, notice("warn", "Inscribe your Hero name first."));
    save_btn.disabled = true;
    try {
      const r = await post("/api/ap/player", { name: ap.name.trim(), settings: effective(state.schema, state.vals), plando: state.plando });
      save_text(r.file_name, r.text, "text/yaml");
      fill(
        out,
        r.preset
          ? notice("ok", `Saved ${r.file_name} (${r.preset_name} preset). Send it to your Multiworld host!`)
          : notice("ok", `Saved ${r.file_name} with your custom rules. Send it to your host — custom rules require the OOTRR app bound on the host's PC too (step 1).`),
      );
    } catch (e) {
      fill(out, notice("error", e.message));
    }
    save_btn.disabled = false;
  } }, "Save Hero YAML");
  const world_btn = h("button", { type: "button", class: "btn", onclick: async () => {
    world_btn.disabled = true;
    try {
      save_text("ootrr.apworld", await get_blob("/api/ap/world"), "application/octet-stream");
      fill(out, notice("ok", "Saved ootrr.apworld — your host places this in Archipelago's custom_worlds folder."));
    } catch (e) {
      fill(out, notice("error", e.message));
    }
    world_btn.disabled = false;
  } }, "Download ootrr.apworld for Host");
  return h(
    "div",
    { class: "msec zn-card" },
    h("div", { class: "zn-sec-head" }, h("h4", null, "2. Inscribe Your Hero YAML")),
    h("p", null, world_line()),
    h("div", { class: "w" }, h("div", { class: "wl" }, h("label", { for: "ap_name" }, "Hero Name")), name_input("ap_name")),
    h("div", { class: "row" }, save_btn, world_btn),
    h("p", { class: "muted" }, "Send your Hero YAML to the room host. If the host doesn't play OOTRR, include ootrr.apworld as well."),
    out,
  );
}

const SYMS = { done: ["ok", "✓"], failed: ["bad", "✗"], unavailable: ["wait", "–"], running: ["wait", "…"] };

function steps_view(job) {
  return h(
    "ul",
    { class: "steps-list" },
    job.steps.map((s) => {
      const [k, c] = SYMS[s.state] || SYMS.running;
      return h("li", null, h("span", { class: `mark ${k}`, "aria-hidden": "true" }, c), h("span", null, s.label));
    }),
  );
}

async function build() {
  if (ap_busy() || !ap.sum) return;
  const p = state.paths;
  Object.assign(ap, { phase: "building", job: null, error: "", target: "" });
  changed();
  try {
    const r = await post("/api/ap/build", {
      patch_b64: ap.data,
      game_dir: p.game.trim(),
      update_dir: p.update.trim(),
      include_update: update_used() && state.include_update,
      mod_dir: p.mod.trim(),
      mod_name: ap.sum.mod_name,
      host: p.host || "eden",
      title_logo: state.cosmetic.title !== false,
      music: state.cosmetic.music,
      sfx: state.cosmetic.sfx,
      ...color_request(state.cosmetic),
      cosmetic_seed: state.cosmetic.seed,
      delete_others: !!state.delete_others,
    });
    ap.target = r.target || "";
    for (let i = 0; i < 9000; i++) {
      const job = await get(`/api/jobs/${r.job_id}`);
      ap.job = job;
      changed();
      if (job.finished) {
        if (job.state !== "done") throw new Error(job.message || "The Forge stumbled while building your Multiworld mod.");
        ap.phase = "done";
        try {
          await save_zip(ap.sum.mod_name);
        } catch (e) {
          ap.error = `Your mod is forged, yet automatic download stumbled: ${e.message}`;
        }
        return changed();
      }
      await new Promise((ok) => setTimeout(ok, 400));
    }
    throw new Error("The build is taking too long. Check the server window.");
  } catch (e) {
    Object.assign(ap, { phase: "failed", error: e.message });
    changed();
  }
}

function base64(raw) {
  let s = "";
  for (let i = 0; i < raw.length; i += 0x8000) s += String.fromCharCode(...raw.subarray(i, i + 0x8000));
  return btoa(s);
}

async function open_patch(pick) {
  const f = pick.files && pick.files[0];
  pick.value = "";
  if (!f || ap_busy()) return;
  if (f.size > 64 * 1024 * 1024) {
    Object.assign(ap, { phase: "failed", error: "That scroll is far too large to be an Archipelago patch.", job: null });
    return changed();
  }
  try {
    const data = base64(new Uint8Array(await f.arrayBuffer()));
    const sum = await post("/api/ap/read", { patch_b64: data });
    Object.assign(ap, { data, file: f.name, sum, phase: "idle", job: null, error: "", target: "" });
  } catch (e) {
    Object.assign(ap, { phase: "failed", error: `${f.name}: ${e.message}`, job: null, data: "", file: "", sum: null });
    return changed();
  }
  if (!ap.name.trim()) {
    ap.name = ap.sum.slot.slice(0, NAME_MAX);
    save();
    for (const el of document.querySelectorAll("input.ap-name")) el.value = ap.name;
  }
  build();
}

function build_status() {
  const s = ap.sum;
  const job = ap.job;
  const done = ap.phase === "done";
  return [
    s
      ? h(
          "dl",
          { class: "kv" },
          h("dt", null, "Patch Scroll"),
          h("dd", { class: "mono" }, ap.file),
          h("dt", null, "Hero"),
          h("dd", null, s.slot),
          h("dt", null, "Realm"),
          h("dd", null, `${s.preset} · ${s.locations} shuffled locations`),
          h("dt", null, "Cross-Realm Treasures"),
          h("dd", null, `${s.foreign} bound for allies · ${s.receive} arriving to you`),
        )
      : null,
    job && !job.finished ? h("progress", { max: "100", value: String(job.percent), "aria-label": "Build progress" }) : null,
    ap.phase === "building" && !job ? h("progress", { "aria-label": "Build progress" }) : null,
    job ? steps_view(job) : null,
    done ? h("div", { class: "row" }, h("p", { class: "genline ready" }, "Your Multiworld mod is forged! Unpack the zip into your mods folder and begin a fresh save."), zip_button(ap.sum ? ap.sum.mod_name : "ootrr", (e) => { ap.error = e.message; changed(); })) : null,
    ap.phase === "failed" && ap.error ? notice("error", ap.error) : null,
    done && job && job.message ? h("details", { class: "fold" }, h("summary", null, "Inspect Forge Report"), h("pre", { class: "report" }, job.message)) : null,
  ];
}

function build_section() {
  const miss = gen_missing();
  const pick = h("input", { type: "file", accept: ".apootrr,application/json", class: "hide" });
  pick.onchange = () => open_patch(pick);
  const btn = h("button", { type: "button", class: "btn primary", disabled: Boolean(miss), onclick: () => pick.click() }, "Open .apootrr Patch & Forge");
  const out = h("div", { "aria-live": "polite" });
  subs.push(() => {
    btn.disabled = Boolean(miss) || ap_busy();
    fill(out, build_status());
  });
  return h(
    "div",
    { class: "msec zn-card" },
    h("div", { class: "zn-sec-head" }, h("h4", null, "3. Forge Your Multiworld Mod")),
    h("p", null, "Once the host weaves the room, open your .apootrr scroll here to forge and download your Hyrule mod zip."),
    miss ? notice("warn", `Point the Slate to ${miss} on `, h("a", { href: "#/config", onclick: (e) => (e.preventDefault(), go("config")) }, "Quest Setup"), " first.") : null,
    state.paths.host === "longshot" ? null : notice("warn", "Archipelago's OOTRR Client links exclusively to Longshot. Select Longshot on Quest Setup so checks and gifts flow across realms."),
    h("div", { class: "row" }, btn, pick),
    out,
  );
}

function play_section() {
  if (!desktop()) {
    return h(
      "div",
      { class: "msec zn-card" },
      h("div", { class: "zn-sec-head" }, h("h4", null, "4. Connect & Play")),
      notice("info", "Multiworld play requires the desktop OOTRR app. Launch OOTRR Client inside Archipelago Launcher and connect using your room address and Hero name."),
    );
  }
  const addr = h("input", { type: "text", id: "ap_address", value: ap.address, spellcheck: "false", autocomplete: "off", maxlength: "255", placeholder: "e.g. archipelago.gg:38281" });
  addr.addEventListener("input", () => {
    ap.address = addr.value;
    save();
  });
  const out = h("div", { "aria-live": "polite" });
  const btn = h("button", { type: "button", class: "btn primary", onclick: async () => {
    btn.disabled = true;
    try {
      await post("/api/ap/client", { path: ap.folder.trim(), address: ap.address.trim(), name: ap.name.trim() });
      fill(out, notice("ok", "Summoning the OOTRR Client via Archipelago Launcher…"));
    } catch (e) {
      fill(out, notice("error", e.message));
    }
    sync();
  } }, "Launch OOTRR Client");
  const sync = () => {
    const s = ap.setup;
    btn.disabled = !(s && s.found && s.can_launch);
    btn.title = btn.disabled ? "Bind your Archipelago folder in step 1 first." : "";
  };
  subs.push(sync);
  return h(
    "div",
    { class: "msec zn-card" },
    h("div", { class: "zn-sec-head" }, h("h4", null, "4. Connect & Play")),
    h("div", { class: "w" }, h("div", { class: "wl" }, h("label", { for: "ap_address" }, "Room Address")), addr),
    h("div", { class: "w" }, h("div", { class: "wl" }, h("label", { for: "ap_name2" }, "Hero Name")), name_input("ap_name2")),
    h("div", { class: "row" }, btn),
    h("p", { class: "muted" }, "Launch Hyrule with your mod, then connect. Gifts from other worlds arrive with an item fanfare! Use /ootrr queue, pause, or skip inside the client to manage incoming treasures."),
    out,
  );
}

function hosting() {
  return h(
    "details",
    { class: "msec zn-card fold" },
    h("summary", null, "Host's Chronicle (Running a Room)"),
    h(
      "ol",
      { class: "zn-guide-list" },
      h("li", null, "Complete step 1 on your PC, or place ootrr.apworld into Archipelago's custom_worlds folder."),
      h("li", null, "Gather every adventurer's YAML file into Archipelago's Players folder."),
      h("li", null, "Run Generate in Archipelago Launcher. The output zip holds one .apootrr scroll per Hyrule hero."),
      h("li", null, "Host the room on archipelago.gg or via Archipelago Host and share the address."),
    ),
    h("p", { class: "muted" }, "Custom settings strings require OOTRR bound on the host's PC. Dungeon items remain in their own realm unless set to Anywhere. Archipelago support is experimental."),
  );
}

export function ap_page() {
  subs = [];
  load();
  const kids = [setup_section(), player_section(), build_section(), play_section(), hosting()];
  changed();
  return kids;
}
