// Sends each seed the hosted page makes to the seed log (seed-log/), so a bug
// report can name it by its report code. SEED_LOG is empty in the app, so the
// app never sends anything: site/make.mjs fills it in from SEED_LOG_URL.
import { state } from "./store.js";

export const SEED_LOG = "";

export const can_share = () => SEED_LOG !== "";
export const sharing = () => can_share() && state.share_seeds !== false;

let built = null;

function built_from() {
  if (built === null) {
    built = fetch("built-from.txt", { cache: "no-store" })
      .then((r) => (r.ok ? r.text() : ""))
      .then((t) => (/^[0-9a-f]{7,64}$/.test(t.trim()) ? t.trim() : ""))
      .catch(() => "");
  }
  return built;
}

export function upload(res, spoiler, page_spoiler) {
  return built_from().then(async (from) => {
    const body = {
      seed: res.seed,
      settings_string: res.settings_string || "",
      checksum: res.checksum || "",
      version: (state.info && state.info.version) || "",
      generator: res.generator || "",
      built_from: from,
      race: !!res.race,
      seed_file: res.seed_text,
      spoiler: res.race ? null : spoiler || null,
      page_spoiler: res.race ? null : page_spoiler || null,
      plando: res.race ? [] : state.plando,
      warnings: Array.isArray(res.warnings) ? res.warnings : [],
      spoiler_requested: !!state.spoiler_log && !res.race,
      page: location.pathname,
    };
    const r = await fetch(`${SEED_LOG}/api/seeds`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
    const j = await r.json().catch(() => ({}));
    if (!r.ok || !j.code) throw new Error(j.error || `The seed log answered ${r.status}.`);
    return j.code;
  });
}
