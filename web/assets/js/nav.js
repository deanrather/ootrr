import { $, fill, h } from "./dom.js";
import { state } from "./store.js";
import { hide as hide_tip } from "./tooltip.js";

const OLD = { setup: "config", settings: "world", generate: "seed", result: "seed", tweaks: "timesavers", experimental: "locations" };

const screens = new Map();
let first = "config";
let current = "";
let after = () => {};
let url_handler = null;
let last_url_sig = "";

export function register(id, render) {
  screens.set(id, render);
}

export function set_first(id) {
  first = id;
}

export function on_show(fn) {
  after = fn;
}

export function on_url_settings(fn) {
  url_handler = fn;
}

export function get_url_params() {
  const qIdx = location.hash.indexOf("?");
  const hp = new URLSearchParams(qIdx >= 0 ? location.hash.slice(qIdx + 1) : "");
  const sp = new URLSearchParams(location.search);
  const s = (hp.get("s") || sp.get("s") || "").trim();
  const r = (hp.get("r") || sp.get("r") || "").trim();
  return { s, r };
}

function hash_query() {
  const qIdx = location.hash.indexOf("?");
  return qIdx >= 0 ? location.hash.slice(qIdx) : "";
}

export function set_url_params(s, r) {
  const id = here();
  const p = new URLSearchParams();
  if (s) p.set("s", s);
  if (r) p.set("r", r);
  const qs = p.toString();
  const nextHash = `#/${id}${qs ? `?${qs}` : ""}`;
  last_url_sig = `${s || ""}|${r || ""}`;
  if (location.hash !== nextHash) {
    try {
      history.replaceState(null, "", location.pathname + nextHash);
    } catch {
      // Ignore history restrictions in sandboxed frames
    }
  }
}

export function here() {
  const m = /^#\/([a-z_]+)/.exec(location.hash);
  if (!m) return first;
  const id = OLD[m[1]] && !screens.has(m[1]) ? OLD[m[1]] : m[1];
  return screens.has(id) ? id : first;
}

export function current_page() {
  return current;
}

export function go(id) {
  if (here() === id && current === id) return show();
  location.hash = `#/${id}${hash_query()}`;
}

export function show() {
  const id = here();
  const again = id === current;
  current = id;
  hide_tip();
  const main = $("#main");
  try {
    fill(main, screens.get(id)());
  } catch (e) {
    fill(
      main,
      h("p", { class: "notice error", role: "alert" }, `A shadow fell over this scroll: ${e.message}`),
      h("button", { type: "button", class: "btn", onclick: () => {
        state.result = null;
        try {
          sessionStorage.removeItem("ootrr.result");
        } catch {
          state.result = null;
        }
        show();
      } }, "Clear saved seed & awaken anew"),
    );
  }
  after(id);
  if (!again) window.scrollTo(0, 0);
}

export function start() {
  window.addEventListener("hashchange", async () => {
    const { s, r } = get_url_params();
    const sig = `${s}|${r}`;
    if (url_handler && s && sig !== last_url_sig) {
      last_url_sig = sig;
      await url_handler(s, r);
    }
    show();
  });
  show();
}
