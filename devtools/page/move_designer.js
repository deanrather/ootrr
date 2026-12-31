"use strict";
const MD_FIRST = "Enemy_Wolfos_White";
const MD_STORE = "md_donor_bundles";
const MD_MAX_BUNDLES = 16;
const MD_CAP = 200;
const MD_MISSES = 3;
const MD_LIVE = "/api/move_designer/live";
const MD_SOURCES = [["native", "Native"], ["static", "Static"], ["donor", "Donor Bundles"]];
const MD_CATS = [["fire", "Fire"], ["ice", "Ice"], ["electric", "Electric"], ["dark", "Dark"], ["holy", "Holy"], ["shockwave", "Shockwave"]];
const MD_SOURCE_TIPS = {
  native: "Effects this enemy already uses.",
  static: "Effects the game always keeps loaded.",
  donor: "Effects borrowed from the donor bundles above."
};
const MD_NUMS = {
  charge: { lo: 12, hi: 120, int: true },
  charge_fx_pulse: { lo: 0, hi: 120, int: true },
  recovery: { lo: 12, hi: 120, int: true },
  muzzle_y: { lo: -5, hi: 5 },
  muzzle_z: { lo: -5, hi: 5 },
  beat: { lo: 1, hi: 120, int: true },
  stagger: { lo: 0, hi: 30, int: true },
  step: { lo: 1, hi: 60, int: true },
  rate: { lo: 0.15, hi: 2 }
};
const MD_TEXTS = ["charge_as", "charge_fx", "bone", "recover_as"];
const MD_HTTP = {
  0: "DevTools did not answer.",
  404: "This copy of DevTools has no Move Designer tools.",
  409: "No game is being watched, or it is busy.",
  501: "The running game is too old for this. Update Longshot and start it again.",
  502: "The game tool failed.",
  504: "The game did not answer in time."
};
const MD = {
  enemy: MD_FIRST, cat: null, catError: "", loaded: false, loadN: 0, recipe: null, bundles: null, drawer: null, picker: false, pickerQuery: "",
  watching: false, pid: 0, why: "", gone: false, timer: null, polling: false, actors: [], others: [], key: "", misses: 0, frozen: false, held: "", rate: 1, frames: 1, sig: "",
  animQuery: "", beat: 22, filter: { sources: [], cats: [], query: "", oneShot: true }, from: "", swap: null, badges: {},
  move: {}, seq: null, weapon: null, base: "", id: "designed_move", sending: false, out: null, msg: null, try: null, tryTimer: null, ui: null
};

function mdNum(text, name) {
  const d = MD_NUMS[name], t = String(text === null || text === undefined ? "" : text).trim();
  if (!t) return undefined;
  const n = Number(t);
  if (!Number.isFinite(n)) return null;
  const c = Math.min(d.hi, Math.max(d.lo, n));
  return d.int ? Math.round(c) : c;
}

function mdEffects(cat) {
  if (!cat) return [];
  const row = (x, source, more) => ({ name: x.name || x.effect || "", key: x.key || "", bone: x.bone || "", loop: !!x.is_loop, category: x.category || "misc", source, bundle: "", ...more });
  const out = (cat.native_fx || []).map(x => row(x, "native"));
  for (const x of cat.static_fx || []) out.push(row(x, "static"));
  for (const b of cat.donor_bundles || []) for (const x of b.effects || []) out.push(row(x, "donor", { bundle: b.bundle }));
  return out;
}

function mdFilterEffects(rows, f) {
  const words = String(f.query || "").trim().toLowerCase().split(/\s+/).filter(Boolean);
  return rows.filter(x => {
    if (f.oneShot && x.loop) return false;
    if (f.sources.length && !f.sources.includes(x.source)) return false;
    if (f.cats.length && !f.cats.includes(x.category)) return false;
    if (!words.length) return true;
    const hay = (x.name + " " + x.key + " " + x.bundle).toLowerCase();
    return words.every(w => hay.includes(w));
  });
}

function mdFilterNames(list, query) {
  const q = String(query || "").trim().toLowerCase();
  return q ? (list || []).filter(n => n.toLowerCase().includes(q)) : list || [];
}

function mdFirstFrom(cat) {
  const fx = (cat && cat.native_fx) || [];
  const hit = fx.find(x => /omen|charge/i.test(x.key + " " + x.effect)) || fx[0];
  return hit ? hit.effect : "";
}

function mdSeqParse(list) {
  return (Array.isArray(list) ? list : []).map(s => {
    const at = String(s).lastIndexOf(":");
    return at < 0 ? { name: String(s), frames: 22 } : { name: String(s).slice(0, at), frames: mdNum(String(s).slice(at + 1), "beat") || 22 };
  });
}

function mdSeqText(seq) {
  return seq.map(b => b.name + ":" + b.frames);
}

function mdSeqMove(seq, i, by) {
  const to = i + by;
  if (i < 0 || to < 0 || i >= seq.length || to >= seq.length) return seq;
  const out = seq.slice();
  out.splice(to, 0, out.splice(i, 1)[0]);
  return out;
}

function mdSeqNote(seq, charge) {
  const total = seq.reduce((n, b) => n + b.frames, 0);
  const text = "Total " + total + " frames";
  if (typeof charge !== "number") return { total, over: false, text: text + "." };
  if (total > charge) return { total, over: true, text: text + " of " + charge + ". The last " + (total - charge) + " are cut." };
  if (total < charge) return { total, over: false, text: text + " of " + charge + ". The last step holds for " + (charge - total) + " more." };
  return { total, over: false, text: text + " of " + charge + "." };
}

function mdBaseCards(recipe) {
  const all = recipe ? (recipe.changes || []).concat(recipe.enhanced || []) : [];
  return all.filter(c => c.op === "behavior" && c.card === "projectile_attack");
}

function mdFromCard(card) {
  const v = (card && card.values) || {}, move = {};
  for (const k of Object.keys(MD_NUMS).concat(MD_TEXTS)) if (v[k] !== undefined && v[k] !== null) move[k] = v[k];
  return { move, seq: Array.isArray(v.charge_as_seq) ? mdSeqParse(v.charge_as_seq) : null };
}

function mdBaseCard(st, recipe) {
  return st.base ? mdBaseCards(recipe).find(c => c.id === st.base) || null : null;
}

function mdWeaponBody(w) {
  const out = { effect: w.effect };
  if (w.light_effect) out.light_effect = w.light_effect;
  if (w.bone) out.bone = w.bone;
  if (w.offsets_z) out.offsets_z = w.offsets_z;
  if (w.stagger !== undefined) out.stagger = w.stagger;
  out.commands = w.commands.slice();
  return out;
}

function mdExportBody(st, base) {
  const move = {}, had = (base && base.values) || {};
  for (const k of ["charge", "charge_fx_pulse", "recovery", "muzzle_y", "muzzle_z"]) if (typeof st.move[k] === "number") move[k] = st.move[k];
  for (const k of MD_TEXTS) if (st.move[k]) move[k] = st.move[k];
  if (!st.move.charge_fx && had.charge_fx) move.charge_fx = "";
  if (st.seq && (st.seq.length || (had.charge_as_seq || []).length)) move.charge_as_seq = mdSeqText(st.seq);
  if (st.weapon) move.weapon_vfx = mdWeaponBody(st.weapon);
  const body = { enemy: st.enemy, id: st.id, move };
  if (base) body.base_card = base;
  const bundles = mdBundles(st);
  if (bundles.length) body.donor_bundles = bundles;
  return body;
}

function mdBundles(st) {
  return st.bundles || (st.cat && st.cat.default_donor_bundles) || [];
}

function mdCatalogUrl(enemy, bundles) {
  const p = new URLSearchParams({ kind: enemy });
  return "/api/move_designer/catalog?" + p.toString() + (bundles && bundles.length ? "&bundles=" + bundles.map(encodeURIComponent).join(",") : "");
}

function mdToggle(list, v) {
  return list.includes(v) ? list.filter(x => x !== v) : list.concat(v);
}

function mdBadge(unplayed) {
  if (typeof unplayed !== "number") return null;
  return unplayed > 0
    ? { ok: false, text: "not loaded here (" + unplayed + ")", tip: "The running game does not have this effect loaded, so it could not be shown " + unplayed + (unplayed === 1 ? " time." : " times.") }
    : { ok: true, text: "playing", tip: "The running game can show this effect. Watch the enemy's next attack." };
}

function mdLiveError(status, error) {
  return error || MD_HTTP[status] || "DevTools answered " + status + ".";
}

function mdSaysLine(x) {
  return typeof x === "string" ? x : (x && (x.text || x.error || x.kind)) || JSON.stringify(x);
}

function mdSwapNote(st) {
  if (!st.swap || ((st.cat && st.cat.native_fx) || []).some(x => x.effect === st.swap.to)) return "";
  return "The card keeps the enemy's own charge effect" + (st.move.charge_fx ? " " + st.move.charge_fx : "") + ". " + st.swap.to + " is only swapped in the running game. To keep it, add it under Weapon Effect or swap it again after each start.";
}

function mdReadBundles(store) {
  try {
    const v = JSON.parse(store.getItem(MD_STORE));
    return Array.isArray(v) && v.length && v.every(x => typeof x === "string") ? v.slice(0, MD_MAX_BUNDLES) : null;
  } catch {
    return null;
  }
}

function mdKeepBundles(store, bundles) {
  try {
    if (bundles) store.setItem(MD_STORE, JSON.stringify(bundles));
    else store.removeItem(MD_STORE);
  } catch {
  }
}

function mdHashParams() {
  const p = new URLSearchParams(), f = MD.filter;
  if (MD.enemy !== MD_FIRST) p.set("enemy", MD.enemy);
  if (MD.animQuery) p.set("anim", MD.animQuery);
  if (f.query) p.set("q", f.query);
  if (f.sources.length) p.set("src", f.sources.join(","));
  if (f.cats.length) p.set("cat", f.cats.join(","));
  if (!f.oneShot) p.set("loops", "1");
  return p.toString();
}

function mdReadFilter(p) {
  const known = (key, all) => (p.get(key) || "").split(",").filter(x => all.some(a => a[0] === x));
  return { sources: known("src", MD_SOURCES), cats: known("cat", MD_CATS), query: p.get("q") || "", oneShot: p.get("loops") !== "1" };
}

function mdShown() {
  const d = typeof window !== "undefined" && window.DevTools;
  return !!MD.ui && !!d && d.currentTab() === "actor_mod" && d.currentSub() === "move_designer";
}

function mdSync(push) {
  if (mdShown()) window.DevTools.syncHash(!!push);
}

function mdSay(text, ok) {
  MD.msg = text ? { text, ok: !!ok } : null;
  mdDrawNotes();
}

function mdBuild() {
  if (MD.ui) return MD.ui;
  const root = document.getElementById("md-root");
  if (!root) return null;
  const ui = { root, bar: ftEl("div", "ft-bar"), donors: ftEl("div", "ft-bar md-donors"), notes: ftEl("div", "md-notes"), anim: ftEl("section", "md-pane"), vfx: ftEl("section", "md-pane"), comp: ftEl("section", "md-pane"), modal: ftEl("div", "ft-modal-host"), rows: null };
  const mid = ftEl("div", "md-mid");
  mid.append(ui.anim, ui.vfx, ui.comp);
  root.replaceChildren(ui.bar, ui.donors, ui.notes, mid, ui.modal);
  addEventListener("keydown", e => {
    if (e.key !== "Escape" || !mdShown() || (!MD.drawer && !MD.picker)) return;
    MD.drawer = null;
    MD.picker = false;
    mdDrawBar();
    mdDrawDrawer();
  });
  MD.bundles = typeof localStorage === "undefined" ? null : mdReadBundles(localStorage);
  MD.ui = ui;
  return ui;
}

function mdRender() {
  if (!mdBuild()) return;
  mdDrawBar();
  mdDrawDonors();
  mdDrawNotes();
  mdDrawAnim();
  mdDrawVfx();
  mdDrawComposer();
  mdDrawDrawer();
}

function mdNoGame() {
  return MD.watching ? "" : MD.why || "No game is being watched.";
}

function mdNoTarget() {
  return mdNoGame() || (MD.key ? "" : "No " + mdEnemyName() + " near Link. Spawn one or walk up to it.");
}

function mdEnemyName(id = MD.enemy) {
  const x = FT.enemies.find(e => e.enemy === id);
  return (x && x.name) || id;
}

function mdSearch(value, placeholder, done) {
  const q = ftEl("input", "md-search");
  q.type = "search";
  q.placeholder = placeholder;
  q.setAttribute("aria-label", placeholder);
  q.value = value;
  q.addEventListener("input", () => done(q.value));
  return q;
}

function mdNumber(value, name, label, tip, done) {
  const d = MD_NUMS[name], el = ftEl("input", "ft-input md-num");
  el.type = "number";
  el.min = String(d.lo);
  el.max = String(d.hi);
  el.step = d.int ? "1" : "0.05";
  el.title = tip;
  el.setAttribute("aria-label", label);
  el.value = value === undefined ? "" : String(value);
  el.addEventListener("change", () => {
    const n = mdNum(el.value, name);
    if (n === null) { el.value = value === undefined ? "" : String(value); return; }
    el.value = n === undefined ? "" : String(n);
    done(n);
  });
  return el;
}

function mdDrawBar() {
  const ui = MD.ui;
  if (!ui) return;
  ui.bar.replaceChildren();
  const wrap = ftEl("div", "ft-picker-wrap"), btn = ftEl("button", "ft-who-btn");
  btn.type = "button";
  btn.title = MD.enemy;
  btn.append(ftEl("span", "", mdEnemyName()), ftEl("span", "", "▾"));
  btn.addEventListener("click", () => { MD.picker = !MD.picker; mdDrawBar(); });
  wrap.append(btn);
  if (MD.picker) {
    const pop = ftEl("div", "ft-picker"), list = ftEl("div", "ft-picker-list");
    const fill = () => ftFillPickerList(list, ftFilteredEnemies(MD.pickerQuery, "all"), MD.enemy, mdSelectEnemy);
    pop.append(mdSearch(MD.pickerQuery, "Search enemies by name", v => { MD.pickerQuery = v; fill(); }), list);
    fill();
    wrap.append(pop);
  }
  ui.bar.append(wrap);
  const none = mdNoGame(), off = mdNoTarget();
  const pill = ftEl("span", MD.key && !none ? "ft-live-here" : "soft", none || (MD.key ? "● Live: " + MD.key : "Watching the game. " + off));
  pill.title = none || off || "The buttons here act on this " + mdEnemyName() + " in the running game.";
  ui.bar.append(pill);
  if (!none && MD.actors.length > 1) {
    const sel = ftEl("select", "ft-mode");
    sel.setAttribute("aria-label", "Bench Enemy");
    sel.title = "Which of the enemies near Link the buttons act on.";
    MD.actors.forEach((k, i) => { const o = ftEl("option", "", k + (i ? "" : " (nearest)")); o.value = k; sel.append(o); });
    sel.value = MD.key;
    sel.addEventListener("change", () => { mdAdopt(sel.value); mdDrawBar(); mdDrawAnim(); });
    ui.bar.append(sel);
  }
  if (!none) for (const x of MD.others) {
    const b = ftButton("↗ Live: " + (x.name || x.enemy), "Switch to this enemy, which stands near Link.", false, () => mdSelectEnemy(x.enemy));
    b.className = "ft-live-jump";
    ui.bar.append(b);
  }
  ui.bar.append(
    ftEl("span", "ft-sp"),
    ftButton("Respawn Enemy", off || "Remove this enemy and bring a fresh one to the same spot.", !!off, mdRespawn),
    ftButton("Reload Area", none || "Load the area again. This stops effects that burn without end.", !!none, mdReload),
    ftButton(MD.frozen ? "Unfreeze" : "Freeze", off || "Stop or restart this enemy's movement.", !!off, mdFreeze),
    ftButton("Step", off || "Move this enemy forward by the frames on the right, then keep it frozen.", !!off, mdStep),
    mdNumber(MD.frames, "step", "Step Frames", "How many frames one Step plays, from 1 to 60.", n => { MD.frames = n || 1; }),
    ftButton("Clear Hold", off || "Let this enemy act on its own again.", !!off, mdClearHold)
  );
}

function mdDrawDonors() {
  const ui = MD.ui;
  ui.donors.replaceChildren();
  const label = ftEl("b", "", "Donor Bundles");
  label.title = "Which enemies lend their effects. Pick them before the game starts, as it only loads them at launch.";
  ui.donors.append(label);
  for (const b of mdBundles(MD)) ui.donors.append(ftEl("span", "md-chip", b.replace(/^Enemy_/, "")));
  ui.donors.append(ftButton("Swap Donors", "Choose up to 16 enemies that lend their effects.", !MD.cat, () => { MD.drawer = { picks: mdBundles(MD).slice(), query: "" }; mdDrawDrawer(); }));
  if (MD.bundles) ui.donors.append(ftButton("Reset to Defaults", "Go back to the usual donor bundles.", false, () => mdSetBundles(null)));
}

function mdDrawDrawer() {
  const ui = MD.ui, d = MD.drawer;
  ui.modal.replaceChildren();
  if (!d) return;
  const bg = ftEl("div", "ft-modal-bg"), box = ftEl("div", "ft-modal"), list = ftEl("div", "ft-picker-list"), count = ftEl("div", "ft-why");
  const close = () => { MD.drawer = null; mdDrawDrawer(); };
  const use = ftButton("Use These Donors", "Read these enemies' effects into the list.", false, () => { MD.drawer = null; mdSetBundles(d.picks); });
  use.className = "ft-save";
  const fill = () => {
    count.textContent = d.picks.length + " of " + MD_MAX_BUNDLES + " picked. The game loads them the next time it starts.";
    use.disabled = !d.picks.length;
    list.replaceChildren();
    const names = mdFilterNames((MD.cat && MD.cat.all_enemy_bundles) || [], d.query);
    for (const n of names) {
      const row = ftEl("label", "md-pick"), c = ftEl("input");
      c.type = "checkbox";
      c.checked = d.picks.includes(n);
      c.disabled = !c.checked && d.picks.length >= MD_MAX_BUNDLES;
      c.addEventListener("change", () => { d.picks = mdToggle(d.picks, n); fill(); });
      row.append(c, ftEl("span", "", n));
      list.append(row);
    }
    if (!names.length) list.append(ftEl("div", "ft-why", "No enemy matches this search."));
  };
  fill();
  const acts = ftEl("div", "ft-modal-actions");
  acts.append(
    ftButton("Reset to Defaults", "Go back to the usual donor bundles.", false, () => { MD.drawer = null; mdSetBundles(null); }),
    ftButton("Cancel", "", false, close),
    use
  );
  box.append(ftEl("b", "", "Donor Bundles"), mdSearch(d.query, "Search enemies", v => { d.query = v; fill(); }), count, list, acts);
  bg.append(box);
  ui.modal.append(bg);
}

function mdDrawNotes() {
  const ui = MD.ui;
  if (!ui) return;
  ui.notes.replaceChildren();
  if (MD.catError) ui.notes.append(ftEl("div", "ft-bad", "The animations and effects could not be read: " + MD.catError));
  if (MD.msg) ui.notes.append(ftEl("div", MD.msg.ok ? "ft-ok" : "ft-bad", MD.msg.text));
  const t = MD.try, cls = t && FT_TRY_LINE[t.state];
  if (typeof cls === "string" && t.text) {
    const d = ftEl("div", cls, t.text);
    if (t.restart) d.append(mdRestartButton());
    ui.notes.append(d);
  }
}

function mdRestartButton() {
  return ftButton("Restart Game", "Save the card and start the game again with it.", MD.sending, () => mdRunTry(true));
}

function mdDrawAnim() {
  const ui = MD.ui, s = ui.anim, c = MD.cat;
  s.replaceChildren(ftEl("h2", "", "Animations"));
  const lists = ftEl("div", "md-lists");
  const rate = ftEl("input", "md-rate"), rateText = ftEl("span", "ft-v", MD.rate.toFixed(2) + "×");
  rate.type = "range";
  rate.min = "0.15";
  rate.max = "2";
  rate.step = "0.05";
  rate.value = String(MD.rate);
  rate.title = "How fast the next animation plays, from 0.15 to 2 times.";
  rate.setAttribute("aria-label", "Playback Rate");
  rate.addEventListener("input", () => { MD.rate = mdNum(rate.value, "rate") || 1; rateText.textContent = MD.rate.toFixed(2) + "×"; });
  const rateRow = ftRow("Playback Rate", rateText);
  rateRow.append(rate);
  const fill = () => {
    lists.replaceChildren();
    const states = mdFilterNames(c && c.playable_states, MD.animQuery), cmds = mdFilterNames(c && c.as_commands, MD.animQuery);
    const h1 = ftEl("h4", "", "Live Preview (" + states.length + ")");
    h1.title = "Animations the running enemy can play and hold. A card cannot use these names unless they are also listed under Card Commands.";
    lists.append(h1, ftEl("div", "ft-why", "Click one to play and hold it on the enemy in the game."));
    for (const n of states) {
      const b = ftButton(n + (MD.held === n ? " (held)" : ""), "Play and hold this animation in the running game.", false, () => mdPlay(n));
      b.className = "md-item" + (MD.held === n ? " on" : "");
      lists.append(b);
    }
    const h2 = ftEl("h4", "", "Card Commands (" + cmds.length + ")");
    h2.title = "Animation commands a card can use. Not all of them can be previewed.";
    const beat = ftRow("Step Length (frames)", mdNumber(MD.beat, "beat", "Step Length", "How many frames a new step in the Charge Sequence lasts.", n => { MD.beat = n || 22; }));
    lists.append(h2, ftEl("div", "ft-why", "Click one to add it to the Charge Sequence."), beat);
    for (const n of cmds) {
      const b = ftButton("+ " + n, "Add this command to the end of the Charge Sequence.", false, () => { mdSetSeq((MD.seq || []).concat({ name: n, frames: MD.beat })); });
      b.className = "md-item";
      lists.append(b);
    }
  };
  s.append(rateRow, mdSearch(MD.animQuery, "Search animations", v => { MD.animQuery = v; fill(); mdSync(false); }), lists);
  if (!c) lists.append(ftEl("div", "ft-why", MD.catError ? "Nothing to show." : "Loading…"));
  else fill();
}

function mdDrawVfx() {
  const ui = MD.ui, s = ui.vfx, f = MD.filter;
  s.replaceChildren(ftEl("h2", "", "Effects"));
  const native = (MD.cat && MD.cat.native_fx) || [];
  const from = ftEl("input", "ft-input md-from");
  from.type = "text";
  from.value = MD.from;
  from.title = "Which effect the game replaces. Use * for any letters, as in Enm_WolfosWhite_Omen_*.";
  from.setAttribute("aria-label", "Swap From");
  from.addEventListener("change", () => { MD.from = String(from.value).trim(); mdDrawVfx(); });
  s.append(ftRow("Swap From", from));
  if (native.length) {
    const pick = ftEl("select", "ft-input md-from"), none = ftEl("option", "", "Pick one of its own effects");
    none.value = "";
    pick.append(none);
    native.forEach((x, i) => { const o = ftEl("option", "", x.key); o.value = String(i); pick.append(o); });
    const cur = native.findIndex(x => x.effect === MD.from);
    pick.value = cur < 0 ? "" : String(cur);
    pick.title = "Fill Swap From with one of this enemy's own effects.";
    pick.setAttribute("aria-label", "Own Effect");
    pick.addEventListener("change", () => { const x = native[Number(pick.value)]; if (pick.value !== "" && x) { MD.from = x.effect; mdDrawVfx(); } });
    s.append(ftRow("Own Effect", pick));
  }
  const acts = ftEl("div", "md-acts");
  acts.append(
    ftButton("Refresh", "Ask the game again whether the swapped effect could be shown.", !MD.swap, mdStats),
    ftButton("Clear Swaps", "Give the enemy its own effects back.", false, mdClearSwaps)
  );
  s.append(acts);
  const note = mdSwapNote(MD);
  if (note) s.append(ftEl("div", "ft-note md-swap-note", note));
  const chips = ftEl("div", "md-acts");
  const chip = (list, name, key, label, tip) => {
    const b = ftButton(label, tip, false, () => { f[name] = mdToggle(f[name], key); mdDrawVfx(); mdSync(false); });
    b.className = "ft-picker-tab" + (list.includes(key) ? " on" : "");
    return b;
  };
  for (const [k, label] of MD_SOURCES) chips.append(chip(f.sources, "sources", k, label, MD_SOURCE_TIPS[k]));
  const cats = ftEl("div", "md-acts");
  for (const [k, label] of MD_CATS) cats.append(chip(f.cats, "cats", k, label, "Show " + label + " effects. With none picked, every kind is shown."));
  const once = ftEl("label", "ft-picker-chk"), box = ftEl("input");
  box.type = "checkbox";
  box.checked = f.oneShot;
  once.title = "Hide effects that never end by themselves.";
  box.addEventListener("change", () => { f.oneShot = !!box.checked; mdDrawEffects(); mdSync(false); });
  once.append(box, ftEl("span", "", "One-Shot Only"));
  cats.append(once);
  ui.rows = ftEl("div", "md-lists");
  s.append(chips, cats, mdSearch(f.query, "Search effects", v => { f.query = v; mdDrawEffects(); mdSync(false); }), ui.rows);
  mdDrawEffects();
}

function mdDrawEffects() {
  const host = MD.ui.rows;
  if (!host) return;
  host.replaceChildren();
  if (!MD.cat) {
    host.append(ftEl("div", "ft-why", MD.catError ? "Nothing to show." : "Loading…"));
    return;
  }
  const rows = mdFilterEffects(mdEffects(MD.cat), MD.filter);
  host.append(ftEl("div", "ft-why", !rows.length ? "No effect matches these filters." : rows.length > MD_CAP ? "Showing " + MD_CAP + " of " + rows.length + " effects. Search to narrow the list." : rows.length + (rows.length === 1 ? " effect." : " effects.")));
  for (const x of rows.slice(0, MD_CAP)) host.append(mdEffectRow(x));
}

function mdEffectRow(x) {
  const row = ftEl("div", "md-fx" + (MD.swap && MD.swap.to === x.name ? " on" : ""));
  const b = ftButton(x.key || x.name, "Show " + x.name + " in place of " + (MD.from || "the effect in Swap From") + " in the running game.", false, () => mdSwapTo(x));
  b.className = "md-fx-name";
  row.append(b);
  if (x.loop) {
    const l = ftEl("span", "ft-tag ft-tag-warn", "LOOP");
    l.title = "This effect never ends by itself. It keeps burning until you press Reload Area.";
    row.append(l);
  }
  const g = MD.badges[x.name], bd = g === undefined ? null : mdBadge(g);
  if (bd) {
    const e = ftEl("span", bd.ok ? "ft-live-here" : "ft-tag ft-tag-warn", bd.text);
    e.title = bd.tip;
    row.append(e);
  }
  row.append(ftEl("div", "ft-picker-meta", [x.key ? x.name : "", x.bone, x.bundle, x.category].filter(Boolean).join(" · ")));
  if (x.source === "native") {
    const acts = ftEl("div", "md-acts");
    acts.append(
      ftButton("Swap From This", "Replace this effect with the next one you click.", false, () => { MD.from = x.name; mdDrawVfx(); }),
      ftButton("Use as Charge Effect", "Put this effect on the card, so it shows while the enemy charges.", false, () => { MD.move.charge_fx = x.key; mdDrawVfx(); mdDrawComposer(); })
    );
    row.append(acts);
  }
  return row;
}

function mdSetSeq(seq) {
  MD.seq = seq;
  mdDrawComposer();
}

function mdSet(key, v) {
  if (v === undefined || v === "") delete MD.move[key];
  else MD.move[key] = v;
  mdDrawComposer();
}

function mdPick(key, choices, label, tip, blank = MD.base ? "As on the Base Card" : "Default") {
  const el = ftEl("select", "ft-input"), cur = MD.move[key] || "";
  const all = cur && !choices.includes(cur) ? [cur].concat(choices) : choices;
  for (const c of [""].concat(all)) { const o = ftEl("option", "", c || blank); o.value = c; el.append(o); }
  el.value = cur;
  el.title = tip;
  el.setAttribute("aria-label", label);
  el.addEventListener("change", () => mdSet(key, el.value));
  return ftRow(label, el);
}

function mdText(value, label, tip, done, list) {
  const el = ftEl("input", "ft-input");
  el.type = "text";
  el.value = value || "";
  el.title = tip;
  el.setAttribute("aria-label", label);
  if (list) el.setAttribute("list", list);
  el.addEventListener("change", () => done(String(el.value).trim()));
  return ftRow(label, el);
}

function mdNumRow(key, label, tip) {
  const el = mdNumber(MD.move[key], key, label, tip, n => mdSet(key, n));
  el.placeholder = MD.base ? "as on card" : "default";
  return ftRow(label, el);
}

function mdRecipe() {
  return FT.enemy === MD.enemy && FT.recipe ? FT.recipe : MD.recipe;
}

function mdSetBase(id) {
  const card = mdBaseCards(mdRecipe()).find(c => c.id === id), got = mdFromCard(card);
  MD.base = card ? id : "";
  MD.id = card ? id : "designed_move";
  MD.move = got.move;
  MD.seq = got.seq;
  mdDrawVfx();
  mdDrawComposer();
}

function mdDrawComposer() {
  const s = MD.ui.comp, c = MD.cat || {}, cmds = c.as_commands || [];
  s.replaceChildren(ftEl("h2", "", "Card"));
  const bones = ftEl("datalist");
  bones.setAttribute("id", "md-bones");
  for (const b of c.bones || []) { const o = ftEl("option"); o.value = b; bones.append(o); }
  s.append(bones);
  const base = ftEl("select", "ft-input"), fresh = ftEl("option", "", "New Card");
  fresh.value = "";
  base.append(fresh);
  for (const x of mdBaseCards(mdRecipe())) { const o = ftEl("option", "", x.id); o.value = x.id; base.append(o); }
  base.value = MD.base;
  base.title = "Which projectile card to start from. Fields left empty stay as they are on it.";
  base.setAttribute("aria-label", "Base Card");
  base.addEventListener("change", () => mdSetBase(base.value));
  s.append(
    ftRow("Base Card", base),
    mdText(MD.id, "Card Name", "What the card is called. A name the enemy already has replaces that card.", v => { MD.id = v || MD.base || "designed_move"; mdDrawComposer(); }),
    ftEl("h4", "", "Charge"),
    mdNumRow("charge", "Charge (frames)", "How long the enemy charges before the attack, from 12 to 120 frames."),
    mdPick("charge_as", cmds, "Charge Animation", "Which animation plays while the enemy charges. A Charge Sequence replaces it."),
    ftRow("Charge Sequence", ftEl("span", "ft-v", MD.seq && MD.seq.length ? String(MD.seq.length) : "empty"))
  );
  mdDrawSeq(s);
  const keys = (c.native_fx || []).map(x => x.key).filter((k, i, a) => k && a.indexOf(k) === i);
  s.append(mdPick("charge_fx", keys, "Charge Effect", "Which of this enemy's own effects shows while it charges.", "None"));
  const note = mdSwapNote(MD);
  if (note) s.append(ftEl("div", "ft-note", note));
  s.append(
    mdNumRow("charge_fx_pulse", "Charge Effect Pulse (frames)", "How many frames pass before the Charge Effect shows again. 0 shows it once."),
    mdText(MD.move.bone, "Bone", "Which part of the body holds the projectile until the shot.", v => mdSet("bone", v), "md-bones"),
    mdNumRow("muzzle_y", "Muzzle Height (m)", "How far above the bone the projectile starts, from -5 to 5 metres."),
    mdNumRow("muzzle_z", "Muzzle Forward (m)", "How far in front of the bone the projectile starts, from -5 to 5 metres."),
    ftEl("h4", "", "Recovery"),
    mdNumRow("recovery", "Recovery (frames)", "How long the enemy stays open after the attack, from 12 to 120 frames."),
    mdPick("recover_as", cmds, "Recovery Animation", "Which animation plays while the enemy recovers.")
  );
  mdDrawWeapon(s);
  mdDrawExport(s);
}

function mdDrawSeq(s) {
  const seq = MD.seq || [];
  if (!seq.length) {
    s.append(ftEl("div", "ft-why", "Click a name under Card Commands to add a step."));
    return;
  }
  seq.forEach((b, i) => {
    const row = ftEl("div", "md-beat");
    const len = mdNumber(b.frames, "beat", b.name + " Frames", "How many frames this step lasts, from 1 to 120.", n => mdSetSeq(seq.map((x, j) => (j === i && n ? { name: x.name, frames: n } : x))));
    row.append(
      ftEl("span", "ft-k", i + 1 + ". " + b.name), len,
      ftButton("↑", "Move this step earlier.", i === 0, () => mdSetSeq(mdSeqMove(seq, i, -1))),
      ftButton("↓", "Move this step later.", i === seq.length - 1, () => mdSetSeq(mdSeqMove(seq, i, 1))),
      ftButton("×", "Remove this step.", false, () => mdSetSeq(seq.filter((x, j) => j !== i)))
    );
    s.append(row);
  });
  const n = mdSeqNote(seq, MD.move.charge);
  s.append(ftEl("div", n.over ? "ft-why ft-warn" : "ft-why", n.text));
}

function mdDrawWeapon(s) {
  const w = MD.weapon, lab = ftEl("label", "md-weapon"), on = ftEl("input");
  on.type = "checkbox";
  on.checked = !!w;
  lab.title = "Light the enemy's weapon with an effect during the attacks you list.";
  on.addEventListener("change", () => {
    MD.weapon = on.checked ? { effect: "", light_effect: "", bone: "Weapon_R", offsets_z: "0.3,0.6", stagger: 0, commands: [] } : null;
    mdDrawComposer();
  });
  lab.append(on, ftEl("b", "", "Weapon Effect"));
  s.append(lab);
  if (!w) return;
  const put = k => v => { w[k] = v; mdDrawComposer(); };
  const box = ftEl("div", "ft-bh");
  box.append(
    mdText(w.effect, "Effect", "Which effect burns along the weapon.", put("effect")),
    ftButton("Use Swapped Effect", "Fill Effect with the one you last swapped in.", !MD.swap, () => put("effect")(MD.swap.to)),
    mdText(w.light_effect, "Light Effect", "Which light shines from the middle of the weapon. Leave empty for none.", put("light_effect")),
    mdText(w.bone, "Weapon Bone", "Which part of the body holds the weapon.", put("bone"), "md-bones"),
    mdText(w.offsets_z, "Offsets (m)", "How far along the weapon each effect sits. Up to 8 distances with commas between them.", put("offsets_z")),
    ftRow("Stagger (frames)", mdNumber(w.stagger, "stagger", "Stagger", "How many frames pass before the next effect along the weapon lights up. 0 lights them all at once.", n => put("stagger")(n || 0))),
    mdText(w.commands.join(", "), "Attacks", "Which attacks light the weapon, with commas between them, as in BasicAttack.", v => put("commands")(v.split(",").map(x => x.trim()).filter(Boolean)))
  );
  s.append(box);
}

function mdDrawExport(s) {
  const acts = ftEl("div", "md-acts md-send"), busy = MD.sending ? "Sending the card." : MD.cat ? "" : "The enemy is not loaded yet.";
  const go = ftButton("Send to Fight Card / Try in Game", busy || "Put the card in Enemy Behavior, save it and load it in the running game.", !!busy, () => mdSend(true));
  go.className = "ft-try";
  acts.append(go, ftButton("Send to Fight Card Only", busy || "Put the card in Enemy Behavior as an unsaved change.", !!busy, () => mdSend(false)));
  s.append(acts);
  const o = MD.out;
  if (!o) return;
  for (const p of o.problems || []) s.append(ftEl("div", "ft-bad", mdSaysLine(p)));
  for (const p of o.warnings || []) s.append(ftEl("div", "ft-note", mdSaysLine(p)));
  const d = o.donor_bundles, donors = !!(d && d.needs_relaunch), lit = (o.cards || []).some(c => c.card === "weapon_vfx");
  if (donors || (lit && o.sent)) {
    const n = ftEl("div", "ft-note", donors ? "Start the game again to load the donor effects." + (d.note ? " " + d.note : "") : "");
    if (o.sent) n.append(mdRestartButton());
    s.append(n);
  }
}

async function mdJson(url, body) {
  try {
    const r = await (body === undefined ? fetch(url) : fetch(url, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) }));
    return await mdReply(r);
  } catch (e) {
    return { ok: false, status: 0, error: mdLiveError(0, String((e && e.message) || "")) };
  }
}

async function mdReply(r) {
  let j = null;
  try { j = await r.json(); } catch { j = null; }
  if (r.ok && j && j.ok !== false) return { ok: true, status: r.status, j };
  return { ok: false, status: r.status, j, error: mdLiveError(r.ok ? 502 : r.status, j && typeof j.error === "string" ? j.error : "") };
}

async function mdLive(body) {
  try {
    return await mdReply(await ftLiveCall(MD_LIVE, body, false));
  } catch (e) {
    return { ok: false, status: 0, error: mdLiveError(0, String((e && e.message) || "")) };
  }
}

async function mdDo(body, why, done) {
  if (why) { mdSay(why); return false; }
  const enemy = MD.enemy, key = MD.key;
  const a = await mdLive(body);
  if (enemy !== MD.enemy || (body.key && key !== MD.key)) return false;
  if (!a.ok) { mdSay(a.error); return false; }
  mdSay("");
  done(a.j);
  mdDrawBar();
  return true;
}

function mdPlay(name) {
  return mdDo({ op: "actor_play", key: MD.key, name, rate: MD.rate, hold: true }, mdNoTarget(), () => { MD.held = name; mdDrawAnim(); });
}

function mdClearHold() {
  return mdDo({ op: "actor_clear_hold", key: MD.key }, mdNoTarget(), () => { MD.held = ""; mdDrawAnim(); });
}

function mdFreeze() {
  const on = !MD.frozen;
  return mdDo({ op: "freeze", key: MD.key, on }, mdNoTarget(), () => { MD.frozen = on; });
}

function mdStep() {
  return mdDo({ op: "step", key: MD.key, frames: MD.frames }, mdNoTarget(), () => { MD.frozen = true; });
}

function mdRespawn() {
  return mdDo({ op: "actor_respawn", key: MD.key, file: MD.enemy }, mdNoTarget(), j => {
    mdAdopt(j.key ? String(j.key) : "");
    mdDrawAnim();
  });
}

function mdReload() {
  return mdDo({ op: "reload_map" }, mdNoGame(), () => { mdAdopt(""); mdDrawAnim(); });
}

function mdSwapTo(x) {
  const from = MD.from, why = mdNoGame() || (!from ? "Fill in Swap From first." : from === x.name ? "That is the effect in Swap From. Pick another one." : "");
  return mdDo({ op: "particle_replace", from, to: x.name }, why, j => {
    if (MD.swap && MD.swap.from === from) delete MD.badges[MD.swap.to];
    MD.swap = { from, to: x.name };
    MD.badges[x.name] = j.unplayed;
    if (x.loop) mdSay("This effect never ends by itself. Press Reload Area to stop it.", true);
    mdDrawVfx();
    mdDrawComposer();
  });
}

function mdStats() {
  return mdDo({ op: "particle_stats" }, mdNoGame(), j => {
    if (MD.swap) MD.badges[MD.swap.to] = j.unplayed;
    mdDrawEffects();
  });
}

function mdClearSwaps() {
  return mdDo({ op: "particle_clear" }, mdNoGame(), mdForgetSwaps);
}

function mdAdopt(key) {
  if (key === MD.key) return;
  MD.key = key;
  MD.misses = 0;
  MD.frozen = false;
  MD.held = "";
}

function mdTakeActors(actors, enemy) {
  const hits = actors.filter(a => a && [a.name, a.file, a.type].includes(enemy)).map(a => String(a.id || a.key || "")).filter(Boolean);
  if (hits.includes(MD.key)) MD.misses = 0;
  else if (!MD.key || ++MD.misses >= MD_MISSES) mdAdopt(hits[0] || "");
  MD.actors = hits;
  MD.others = ftExtractNearbyEnemies(actors).filter(e => e.enemy !== enemy);
}

function mdBarSig() {
  return JSON.stringify([MD.watching, MD.why, MD.key, MD.frozen, MD.held, MD.actors, MD.others.map(e => e.enemy)]);
}

function mdNext(ms) {
  if (MD.timer) clearTimeout(MD.timer);
  MD.timer = setTimeout(mdPoll, ms);
}

async function mdPoll() {
  if (MD.timer) clearTimeout(MD.timer);
  MD.timer = null;
  if (MD.polling || MD.gone || !MD.watching || !mdShown()) return;
  if (MD.try && ["starting", "changing"].includes(MD.try.state)) return mdNext(1000);
  MD.polling = true;
  const was = mdBarSig(), held = MD.held;
  try {
    const r = await ftLiveCall("/api/recolor/game", { op: "nearby" }, true);
    if (r && r.status === 404) MD.gone = true;
    if (r && r.ok) {
      const j = await r.json();
      mdTakeActors(Array.isArray(j && j.actors) ? j.actors : [], MD.enemy);
    }
  } catch {
  } finally {
    MD.polling = false;
  }
  if (was !== mdBarSig() && !MD.picker) mdDrawBar();
  if (held !== MD.held) mdDrawAnim();
  if (!MD.gone) mdNext(1000);
}

function mdForgetSwaps() {
  if (!MD.swap && !Object.keys(MD.badges).length) return;
  MD.swap = null;
  MD.badges = {};
  if (!MD.ui) return;
  mdDrawVfx();
  mdDrawComposer();
}

function mdSetLive(info) {
  const was = mdBarSig(), held = MD.held, pid = (info && info.live && info.pid) || 0;
  MD.watching =!!(info && info.live && (!info.warp || info.warp.ok !== false));
  MD.why = MD.watching || !info ? "" : String((info.warp && info.warp.ok === false && info.warp.why) || info.why || "");
  if (!MD.watching || pid !== MD.pid) {
    MD.pid = pid;
    MD.actors = [];
    MD.others = [];
    mdAdopt("");
    mdForgetSwaps();
  }
  if (MD.ui && was !== mdBarSig()) mdDrawBar();
  if (MD.ui && held !== MD.held) mdDrawAnim();
  if (MD.watching && !MD.timer) mdPoll();
}

function mdGateChanged() {
  MD.gone = false;
  if (window.LONGSHOT_MOD === false) mdSetLive({ live: false, why: "Game tools are off in this copy of DevTools." });
}

function mdSetBundles(list) {
  MD.bundles = list;
  if (typeof localStorage !== "undefined") mdKeepBundles(localStorage, list);
  return mdLoad();
}

function mdSelectEnemy(enemy) {
  MD.picker = false;
  if (!enemy || enemy === MD.enemy) {
    mdDrawBar();
    return Promise.resolve();
  }
  mdUseEnemy(enemy);
  mdSync(true);
  return mdLoad();
}

function mdUseEnemy(enemy) {
  mdAdopt("");
  Object.assign(MD, { enemy, actors: [], others: [], recipe: null, from: "", swap: null, badges: {}, move: {}, seq: null, weapon: null, base: "", id: "designed_move", out: null, msg: null, try: null, loaded: false });
}

async function mdLoad() {
  const n = ++MD.loadN, enemy = MD.enemy;
  MD.loaded = true;
  MD.cat = null;
  MD.catError = "";
  mdRender();
  const [c, v] = await Promise.all([mdJson(mdCatalogUrl(enemy, MD.bundles)), mdJson("/api/behavior/view?enemy=" + encodeURIComponent(enemy))]);
  if (n !== MD.loadN) return;
  MD.cat = c.ok ? c.j : null;
  MD.catError = c.ok ? "" : c.error;
  MD.recipe = v.ok && v.j.recipe ? v.j.recipe : null;
  if (!MD.from) MD.from = mdFirstFrom(MD.cat);
  mdRender();
}

async function mdSend(tryIt) {
  if (MD.sending) return;
  const enemy = MD.enemy;
  MD.sending = true;
  MD.out = null;
  mdSay("");
  mdDrawComposer();
  try {
    const a = await mdJson("/api/move_designer/export_card", mdExportBody(MD, mdBaseCard(MD, mdRecipe())));
    if (enemy !== MD.enemy) return;
    if (!a.ok) return mdSay(a.error);
    MD.out = a.j;
    if (!a.j.valid) return mdSay("The card was not sent. The problems are listed under it.");
    const l = await window.FightStudio.loadRecipe(enemy, a.j.recipe, a.j.cards);
    if (enemy !== MD.enemy) return;
    if (!l.ok) return mdSay(l.error);
    MD.out.sent = true;
    if (!tryIt) return mdSay("The card is in Enemy Behavior as an unsaved change.", true);
    await mdTry(false);
  } finally {
    MD.sending = false;
    mdDrawNotes();
    mdDrawComposer();
  }
}

async function mdTry(restart) {
  const enemy = MD.enemy;
  if (FT.enemy !== enemy) return mdSay("Enemy Behavior shows another enemy now. Send the card again.");
  const t = await window.FightStudio.tryInGame(restart);
  if (enemy !== MD.enemy) return;
  if (!t.ok) return mdSay(t.error);
  MD.try = t.try;
  mdSay("The card is saved and on its way to the game.", true);
  mdAdopt("");
  mdDrawBar();
  mdDrawAnim();
  mdTryNext();
}

async function mdRunTry(restart) {
  if (MD.sending) return;
  MD.sending = true;
  mdDrawNotes();
  mdDrawComposer();
  try {
    await mdTry(restart);
  } finally {
    MD.sending = false;
    mdDrawNotes();
    mdDrawComposer();
  }
}

function mdTryNext() {
  if (MD.tryTimer || !MD.try || !["starting", "changing"].includes(MD.try.state)) return;
  MD.tryTimer = setTimeout(mdTryPoll, 1000);
}

async function mdTryPoll() {
  MD.tryTimer = null;
  if (!mdShown() || !MD.try) return;
  const t = await window.FightStudio.tryState();
  if (!MD.try) return;
  MD.try = t;
  if (t && !["starting", "changing"].includes(t.state)) MD.msg = null;
  mdDrawNotes();
  mdTryNext();
}

function mdOpen() {
  if (!mdBuild()) return Promise.resolve();
  if (!FT.enemies.length) ftLoadEnemies().then(() => mdDrawBar());
  if (window.RecolorStudio && window.RecolorStudio.pollLive) window.RecolorStudio.pollLive();
  if (!MD.timer) mdPoll();
  mdTryNext();
  if (!MD.loaded) return mdLoad();
  mdRender();
  return Promise.resolve();
}

function mdApplyHash(params) {
  const p = params instanceof URLSearchParams ? params : new URLSearchParams(String(params || ""));
  const enemy = p.get("enemy") || MD_FIRST;
  if (enemy !== MD.enemy) mdUseEnemy(enemy);
  MD.animQuery = p.get("anim") || "";
  MD.filter = mdReadFilter(p);
  return mdOpen();
}

if (typeof window !== "undefined") {
  window.MoveDesigner = { open: mdOpen, applyHash: mdApplyHash, getHashParams: mdHashParams, setLive: mdSetLive, gateChanged: mdGateChanged };
}
