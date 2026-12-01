import { $, h, fill, notice, toast } from "/js/dom.js";
import { init_token, get, post } from "/js/api.js";
import { state, restore, touch } from "/js/store.js";
import { start, get_url_params, on_url_settings } from "/js/nav.js";
import { start_menu } from "/js/menu.js";
import { start as start_theme, mount as mount_theme } from "/js/theme.js";
import { start as start_tips } from "/js/tooltip.js";
import { start as start_sfx } from "/js/sfx.js";
import { start as start_update } from "/js/update.js";
import { decode_rolls_param } from "/js/meta.js";

function fail(msg) {
  fill($("#main"), h("h1", null, "OOTRR · Sheikah Slate"), notice("error", msg));
}

async function apply_url_settings(s, r, announce = false) {
  if (!s) return false;
  try {
    const dec = await post("/api/settings/decode", { settings_string: s });
    state.vals = dec.settings;
    state.vals.navi_return = "everywhere";
    state.rolls = decode_rolls_param(r);
    touch();
    if (announce) toast("Settings loaded from link!");
    return true;
  } catch {
    return false;
  }
}

async function boot() {
  start_theme();
  start_tips();
  if (!init_token()) {
    return fail("The Seal of Passage is missing! Open the full link printed by ootrr serve in your terminal.");
  }
  try {
    const [info, schema] = await Promise.all([get("/api/info"), get("/api/schema")]);
    state.info = info;
    restore(schema);
    const { s, r } = get_url_params();
    if (s) await apply_url_settings(s, r, false);
  } catch (e) {
    return fail(`Could not reach the Sanctuary: ${e.message}`);
  }
  try {
    start_menu();
    mount_theme();
    start_sfx();
    on_url_settings((s, r) => apply_url_settings(s, r, true));
    start();
  } catch (e) {
    return fail(`The Slate faltered while awakening: ${e.message}`);
  }
  start_update();
}

boot();
