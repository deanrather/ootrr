"use strict";
const MD_FIRST = "Enemy_Wolfos_White";
const MD_SUB = "move_designer";
const MD_STORE = "md_donor_bundles";
const MD_MAX_BUNDLES = 16;
const MD_CAP = 200;
const MD_MISSES = 3;
const MD_LIVE = "/api/move_designer/live";
const MD_NEW = "designed_move";
const MD_SOURCES = [
  ["native", "Own", "Effects this enemy already uses."],
  ["static", "Always Loaded", "Effects the game always keeps loaded."],
  ["donor", "Donors", "Effects borrowed from the donor enemies above."]
];
const MD_CATS = [["fire", "Fire"], ["ice", "Ice"], ["electric", "Electric"], ["dark", "Dark"], ["holy", "Holy"], ["shockwave", "Shockwave"]];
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
const MD = {
  enemy: MD_FIRST, cat: null, catError: "", loadN: 0, bundles: null, drawer: null, picker: false, pickerQuery: "",
  watching: false, pid: 0, why: "", gone: false, timer: null, polling: false, key: "", misses: 0, frozen: false, held: "", rate: 1, frames: 1,
  animQuery: "", beat: 22, filter: { sources: [], cats: [], query: "", oneShot: true }, sending: false, run: { state: "idle", text: "", busy: false }, tryTimer: null, ui: null, ...mdFresh()
};

function mdFresh() {
  return { actors: [], others: [], recipe: null, from: "", swap: null, badges: {}, move: {}, seq: null, weapon: null, base: "", id: MD_NEW, out: null, msg: null, try: null, loaded: false };
}

function mdNum(text, name) {
  const d = MD_NUMS[name], t = String(text === null || text === undefined ? "" : text).trim();
  if (!t) return undefined;
  const n = Number(t);
  if (!Number.isFinite(n)) return null;
  const c = Math.min(d.hi, Math.max(d.lo, n));
  return d.int ? Math.round(c) : c;
}

function mdLabel(list, name) {
  const x = (list || []).find(e => e.name === name);
  return (x && x.label) || name;
}

function mdTip(tip, raw) {
  return raw ? tip + " Game name: " + raw : tip;
}

function mdEffects(cat) {
  if (!cat) return [];
  const row = (x, source, b) => ({
    name: x.name || x.effect || "", key: x.key || "", label: x.label || x.key || x.name || x.effect || "", effectLabel: x.effect_label || "",
    bone: x.bone || "", boneLabel: x.bone_label || x.bone || "", loop: !!x.is_loop, category: x.category || "misc", source, bundle: b ? b.bundle : "", bundleLabel: b ? b.label || b.bundle : ""
  });
  const out = (cat.native_fx || []).map(x => row(x, "native"));
  for (const x of cat.static_fx || []) out.push(row(x, "static"));
  for (const b of cat.donor_bundles || []) for (const x of b.effects || []) out.push(row(x, "donor", b));
  return out;
}

function mdFxLabel(cat, name) {
  const x = mdEffects(cat).find(e => e.key === name || e.name === name);
  return x ? (x.key === name ? x.label : x.effectLabel || x.label) : name;
}

function mdFilterEffects(rows, f) {
  const words = String(f.query || "").trim().toLowerCase().split(/\s+/).filter(Boolean);
  return rows.filter(x => {
    if (f.oneShot && x.loop) return false;
    if (f.sources.length && !f.sources.includes(x.source)) return false;
    if (f.cats.length && !f.cats.includes(x.category)) return false;
    if (!words.length) return true;
    const hay = [x.label, x.effectLabel, x.bundleLabel, x.name, x.key, x.bundle].join(" ").toLowerCase();
    return words.every(w => hay.includes(w));
  });
}

function mdFilterNames(list, query) {
  const q = String(query || "").trim().toLowerCase();
  return (list || []).filter(e => !q || (e.label + " " + e.name).toLowerCase().includes(q));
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
  if (typeof charge !== "number") return { over: false, text: text + "." };
  if (total > charge) return { over: true, text: text + " of " + charge + ". The last " + (total - charge) + " are cut." };
  if (total < charge) return { over: false, text: text + " of " + charge + ". The last step holds for " + (charge - total) + " more." };
  return { over: false, text: text + " of " + charge + "." };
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

function mdBadge(missed) {
  if (typeof missed !== "number") return null;
  return missed > 0
    ? { ok: false, text: "not loaded here (" + missed + ")", tip: "The running game does not have this effect loaded, so it could not be shown " + missed + (missed === 1 ? " time." : " times.") }
    : { ok: true, text: "playing", tip: "The running game can show this effect. Watch the enemy's next attack." };
}

function mdSwapNote(st) {
  if (!st.swap || ((st.cat && st.cat.native_fx) || []).some(x => x.effect === st.swap.to)) return "";
  const own = st.move.charge_fx ? " " + mdFxLabel(st.cat, st.move.charge_fx) : "";
  return "The card keeps the enemy's own charge effect" + own + ". " + mdFxLabel(st.cat, st.swap.to) + " is only swapped in the running game. To keep it, add it under Weapon Effect or swap it again after each start.";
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
  return ftShown(MD.ui, MD_SUB);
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
  mdDrawCard();
  mdDrawDrawer();
}

function mdDrawCard() {
  mdDrawVfx();
  mdDrawComposer();
}

function mdNoGame() {
  return MD.watching ? "" : MD.why || "No game is being watched.";
}

function mdNoTarget() {
  return mdNoGame() || (MD.key ? "" : "No " + ftEnemyDisplayName(MD.enemy) + " near Link. Spawn one or walk up to it.");
}

function mdWaitText() {
  return MD.catError ? "Nothing to show." : "Loading…";
}

function mdDonorName(bundle) {
  const x = ((MD.cat && MD.cat.all_enemy_bundles) || []).find(e => e.name === bundle);
  return x ? x.label : window.HumanNames.actorFallback(bundle);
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

function mdNamed(el, label, tip) {
  el.title = tip;
  el.setAttribute("aria-label", label);
  return el;
}

function mdNumber(value, name, label, tip, done) {
  const d = MD_NUMS[name], el = mdNamed(ftEl("input", "ft-input md-num"), label, tip);
  el.type = "number";
  el.min = String(d.lo);
  el.max = String(d.hi);
  el.step = d.int ? "1" : "0.05";
  el.value = value === undefined ? "" : String(value);
  el.addEventListener("change", () => {
    const n = mdNum(el.value, name);
    if (n === null) { el.value = value === undefined ? "" : String(value); return; }
    el.value = n === undefined ? "" : String(n);
    done(n);
  });
  return el;
}

function mdSelect(entries, cur, blank, label, tip, done) {
  const el = mdNamed(ftEl("select", "ft-input"), label, tip);
  const all = !cur || entries.some(e => e.name === cur) ? entries : [{ name: cur, label: cur }].concat(entries);
  for (const e of (blank === null ? [] : [{ name: "", label: blank }]).concat(all)) {
    const o = ftEl("option", "", e.label);
    o.value = e.name;
    if (e.name !== e.label) o.title = e.name;
    el.append(o);
  }
  el.value = cur;
  el.addEventListener("change", () => done(el.value));
  return el;
}

function mdText(value, label, tip, done, type) {
  return ftRow(label, mdNamed(ftInput(value, null, v => done(Array.isArray(v) ? v : v.trim()), type), label, tip));
}

function mdCheck(cls, text, tip, on, off, done) {
  const lab = ftEl("label", cls), box = ftEl("input");
  box.type = "checkbox";
  box.checked = on;
  box.disabled = off;
  lab.title = tip;
  box.addEventListener("change", () => done(!!box.checked));
  lab.append(box, ftEl("span", "", text));
  return lab;
}

function mdDrawBar() {
  const ui = MD.ui;
  if (!ui) return;
  ui.bar.replaceChildren();
  const name = ftEnemyDisplayName(MD.enemy), wrap = ftEl("div", "ft-picker-wrap"), btn = ftEl("button", "ft-who-btn");
  btn.type = "button";
  btn.title = MD.enemy;
  btn.append(ftEl("span", "", name), ftEl("span", "", "▾"));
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
  const pill = ftEl("span", MD.key && !none ? "ft-live-here" : "soft", none || (MD.key ? "● Live" : "Watching the game. " + off));
  pill.title = none || off || mdTip("The buttons here act on this " + name + " in the running game.", MD.key);
  ui.bar.append(pill);
  if (!none && MD.actors.length > 1) {
    const near = MD.actors.map((k, i) => ({ name: k, label: name + " " + (i + 1) + (i ? "" : " (nearest)") }));
    const sel = mdSelect(near, MD.key, null, "Bench Enemy", "Which of the enemies near Link the buttons act on.", k => { mdAdopt(k); mdDrawBar(); mdDrawAnim(); });
    sel.className = "ft-mode";
    ui.bar.append(sel);
  }
  if (!none) for (const x of MD.others) {
    const b = ftButton("↗ Live: " + (x.name || x.enemy), mdTip("Switch to this enemy, which stands near Link.", x.enemy), false, () => mdSelectEnemy(x.enemy));
    b.className = "ft-live-jump";
    ui.bar.append(b);
  }
  ui.bar.append(
    ftEl("span", "ft-sp"),
    ftButton(MD.run.busy ? "Launching..." : "Try in game", "Start the game on open ground with this enemy in front of Link and the donor effects loaded.", MD.run.busy || !MD.enemy, mdRunGame),
    ftButton("Respawn Enemy", off || "Remove this enemy and bring a fresh one to the same spot.", !!off, mdRespawn),
    ftButton("Reload Area", none || "Load the area again. This stops effects that burn without end.", !!none, mdReload),
    ftButton(MD.frozen ? "Unfreeze" : "Freeze", off || "Stop or restart this enemy's movement.", !!off, mdFreeze),
    ftButton("Step", off || "Move this enemy forward by the frames on the right, then keep it frozen.", !!off, mdStep),
    mdNumber(MD.frames, "step", "Step Frames", "How many frames one Step plays, from 1 to 60.", n => { MD.frames = n || 1; }),
    ftButton("Clear Hold", off || "Let this enemy act on its own again.", !!off, mdClearHold)
  );
}

const MD_RUN = createTryInGame("/api/move_designer/try", t => {
  MD.run = t;
  mdDrawBar();
  mdDrawNotes();
});

function mdRunGame() {
  return MD_RUN.start("Building a test mod for this enemy...", () => ({ kind: MD.enemy, bundles: mdBundles(MD) }));
}

function mdResetButton() {
  return ftButton("Reset to Defaults", "Go back to the usual donor enemies.", false, () => { MD.drawer = null; mdSetBundles(null); });
}

function mdDrawDonors() {
  const ui = MD.ui;
  ui.donors.replaceChildren();
  const label = ftEl("b", "", "Donor Enemies");
  label.title = "Which enemies lend their effects. Pick them before the game starts, as it only loads them at launch.";
  ui.donors.append(label);
  for (const b of mdBundles(MD)) {
    const chip = ftEl("span", "md-chip", mdDonorName(b));
    chip.title = b;
    ui.donors.append(chip);
  }
  ui.donors.append(ftButton("Swap Donors", "Choose up to " + MD_MAX_BUNDLES + " enemies that lend their effects.", !MD.cat, () => { MD.drawer = { picks: mdBundles(MD).slice(), query: "" }; mdDrawDrawer(); }));
  if (MD.bundles) ui.donors.append(mdResetButton());
}

function mdDrawDrawer() {
  const ui = MD.ui, d = MD.drawer;
  ui.modal.replaceChildren();
  if (!d) return;
  const bg = ftEl("div", "ft-modal-bg"), box = ftEl("div", "ft-modal"), list = ftEl("div", "ft-picker-list"), count = ftEl("div", "ft-why");
  const use = ftButton("Use These Donors", "Read these enemies' effects into the list.", false, () => { MD.drawer = null; mdSetBundles(d.picks); });
  use.className = "ft-save";
  const fill = () => {
    count.textContent = d.picks.length + " of " + MD_MAX_BUNDLES + " picked. The game loads them the next time it starts.";
    use.disabled = !d.picks.length;
    list.replaceChildren();
    const names = mdFilterNames(MD.cat && MD.cat.all_enemy_bundles, d.query);
    for (const e of names) {
      const on = d.picks.includes(e.name);
      list.append(mdCheck("md-pick", e.label, e.name, on, !on && d.picks.length >= MD_MAX_BUNDLES, () => { d.picks = mdToggle(d.picks, e.name); fill(); }));
    }
    if (!names.length) list.append(ftEl("div", "ft-why", "No enemy matches this search."));
  };
  fill();
  const acts = ftEl("div", "ft-modal-actions");
  acts.append(mdResetButton(), ftButton("Cancel", "", false, () => { MD.drawer = null; mdDrawDrawer(); }), use);
  box.append(ftEl("b", "", "Donor Enemies"), mdSearch(d.query, "Search enemies", v => { d.query = v; fill(); }), count, list, acts);
  bg.append(box);
  ui.modal.append(bg);
}

function mdDrawNotes() {
  const ui = MD.ui;
  if (!ui) return;
  ui.notes.replaceChildren();
  if (MD.catError) ui.notes.append(ftEl("div", "ft-bad", "The animations and effects could not be read: " + MD.catError));
  if (MD.msg) ui.notes.append(ftEl("div", MD.msg.ok ? "ft-ok" : "ft-bad", MD.msg.text));
  if (MD.run.text) ui.notes.append(ftEl("div", MD.run.state === "failed" ? "ft-bad" : MD.run.busy ? "ft-why" : "ft-ok", MD.run.text));
  const t = MD.try, cls = t && FT_TRY_LINE[t.state];
  if (typeof cls === "string" && t.text) {
    const d = ftEl("div", cls, t.text);
    if (t.restart) d.append(mdRestartButton());
    ui.notes.append(d);
  }
}

function mdRestartButton() {
  return ftButton("Restart Game", "Save the card and start the game again with it.", MD.sending, () => mdBusy(() => mdTry(true)));
}

function mdDrawAnim() {
  const ui = MD.ui, s = ui.anim, c = MD.cat;
  s.replaceChildren(ftEl("h2", "", "Animations"));
  const lists = ftEl("div", "md-lists"), lim = MD_NUMS.rate;
  const rate = mdNamed(ftEl("input", "md-rate"), "Playback Rate", "How fast the next animation plays, from " + lim.lo + " to " + lim.hi + " times.");
  const rateText = ftEl("span", "ft-v", MD.rate.toFixed(2) + "×");
  rate.type = "range";
  rate.min = String(lim.lo);
  rate.max = String(lim.hi);
  rate.step = "0.05";
  rate.value = String(MD.rate);
  rate.addEventListener("input", () => { MD.rate = mdNum(rate.value, "rate") || 1; rateText.textContent = MD.rate.toFixed(2) + "×"; });
  const rateRow = ftRow("Playback Rate", rateText);
  rateRow.append(rate);
  const item = (text, tip, e, on, run) => {
    const b = ftButton(text, mdTip(tip, e.name), false, run);
    b.className = "md-item" + (on ? " on" : "");
    return b;
  };
  const fill = () => {
    lists.replaceChildren();
    const states = mdFilterNames(c && c.playable_states, MD.animQuery), cmds = mdFilterNames(c && c.as_commands, MD.animQuery);
    const h1 = ftEl("h4", "", "Live Preview (" + states.length + ")");
    h1.title = "Animations the running enemy can play and hold. A card cannot use these unless they are also listed under Card Animations.";
    lists.append(h1, ftEl("div", "ft-why", "Click one to play and hold it on the enemy in the game."));
    for (const e of states) lists.append(item(e.label + (MD.held === e.name ? " (held)" : ""), "Play and hold this animation in the running game.", e, MD.held === e.name, () => mdPlay(e.name)));
    const h2 = ftEl("h4", "", "Card Animations (" + cmds.length + ")");
    h2.title = "Animations a card can use. Not all of them can be previewed.";
    const beat = ftRow("Step Length (frames)", mdNumber(MD.beat, "beat", "Step Length", "How many frames a new step in the Charge Sequence lasts.", n => { MD.beat = n || 22; }));
    lists.append(h2, ftEl("div", "ft-why", "Click one to add it to the Charge Sequence."), beat);
    for (const e of cmds) lists.append(item("+ " + e.label, "Add this animation to the end of the Charge Sequence.", e, false, () => mdSetSeq((MD.seq || []).concat({ name: e.name, frames: MD.beat }))));
  };
  s.append(rateRow, mdSearch(MD.animQuery, "Search animations", v => { MD.animQuery = v; fill(); ftSync(false, MD_SUB); }), lists);
  if (!c) lists.append(ftEl("div", "ft-why", mdWaitText()));
  else fill();
}

function mdSetFrom(v) {
  MD.from = String(v).trim();
  mdDrawVfx();
}

function mdDrawVfx() {
  const ui = MD.ui, s = ui.vfx, f = MD.filter;
  s.replaceChildren(ftEl("h2", "", "Effects"));
  const own = ((MD.cat && MD.cat.native_fx) || []).filter((x, i, a) => a.findIndex(y => y.effect === x.effect) === i).map(x => ({ name: x.effect, label: x.effect_label || x.effect }));
  const acts = ftEl("div", "ft-wrow");
  acts.append(
    ftButton("Refresh", "Ask the game again whether the swapped effect could be shown.", !MD.swap, mdStats),
    ftButton("Clear Swaps", "Give the enemy its own effects back.", false, mdClearSwaps)
  );
  const chips = ftEl("div", "ft-wrow");
  const chip = (list, name, key, label, tip) => {
    const b = ftButton(label, tip, false, () => { f[name] = mdToggle(f[name], key); mdDrawVfx(); ftSync(false, MD_SUB); });
    b.className = "ft-picker-tab" + (list.includes(key) ? " on" : "");
    return b;
  };
  for (const [k, label, tip] of MD_SOURCES) chips.append(chip(f.sources, "sources", k, label, tip));
  const cats = ftEl("div", "ft-wrow");
  for (const [k, label] of MD_CATS) cats.append(chip(f.cats, "cats", k, label, "Show " + label + " effects. With none picked, every kind is shown."));
  cats.append(mdCheck("ft-picker-chk", "One-Shot Only", "Hide effects that never end by themselves.", f.oneShot, false, on => { f.oneShot = on; mdDrawEffects(); ftSync(false, MD_SUB); }));
  ui.rows = ftEl("div", "md-lists");
  s.append(
    ftRow("Swap From", mdSelect(own, MD.from, "Pick one of its own effects", "Swap From", "Which of this enemy's own effects the game replaces.", mdSetFrom)),
    ftFold("Engine details", [["Effect name or pattern", mdNamed(ftInput(MD.from, null, mdSetFrom), "Swap From Pattern", "The game name of the effect to replace. Use * for any letters, as in Enm_WolfosWhite_Omen_*.")]]),
    acts, chips, cats,
    mdSearch(f.query, "Search effects", v => { f.query = v; mdDrawEffects(); ftSync(false, MD_SUB); }),
    ui.rows
  );
  mdDrawEffects();
}

function mdDrawEffects() {
  const host = MD.ui.rows;
  if (!host) return;
  host.replaceChildren();
  if (!MD.cat) {
    host.append(ftEl("div", "ft-why", mdWaitText()));
    return;
  }
  const rows = mdFilterEffects(mdEffects(MD.cat), MD.filter), from = MD.from ? mdFxLabel(MD.cat, MD.from) : "the effect in Swap From";
  host.append(ftEl("div", "ft-why", !rows.length ? "No effect matches these filters." : rows.length > MD_CAP ? "Showing " + MD_CAP + " of " + rows.length + " effects. Search to narrow the list." : rows.length + (rows.length === 1 ? " effect." : " effects.")));
  for (const x of rows.slice(0, MD_CAP)) host.append(mdEffectRow(x, from));
}

function mdEffectRow(x, from) {
  const row = ftEl("div", "md-fx" + (MD.swap && MD.swap.to === x.name ? " on" : ""));
  const b = ftButton(x.label, mdTip("Show this effect in place of " + from + " in the running game.", x.name), false, () => mdSwapTo(x));
  b.className = "md-fx-name";
  row.append(b);
  if (x.loop) {
    const l = ftEl("span", "ft-tag ft-tag-warn", "LOOP");
    l.title = "This effect never ends by itself. It keeps burning until you press Reload Area.";
    row.append(l);
  }
  const bd = mdBadge(MD.badges[x.name]);
  if (bd) {
    const e = ftEl("span", bd.ok ? "ft-live-here" : "ft-tag ft-tag-warn", bd.text);
    e.title = bd.tip;
    row.append(e);
  }
  const cat = MD_CATS.find(c => c[0] === x.category);
  const meta = ftEl("div", "ft-picker-meta", [x.effectLabel !== x.label ? x.effectLabel : "", x.boneLabel ? "on " + x.boneLabel : "", x.bundleLabel, cat ? cat[1] : ""].filter(Boolean).join(" · "));
  meta.title = [x.key, x.name, x.bone, x.bundle].filter(Boolean).join(" · ");
  row.append(meta);
  if (x.source === "native") {
    const acts = ftEl("div", "ft-wrow");
    acts.append(
      ftButton("Swap From This", "Replace this effect with the next one you click.", false, () => mdSetFrom(x.name)),
      ftButton("Use as Charge Effect", "Put this effect on the card, so it shows while the enemy charges.", false, () => { MD.move.charge_fx = x.key; mdDrawCard(); })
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

function mdPick(key, entries, label, tip, blank = MD.base ? "As on the Base Card" : "Default") {
  return ftRow(label, mdSelect(entries, MD.move[key] || "", blank, label, tip, v => mdSet(key, v)));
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
  MD.id = card ? id : MD_NEW;
  MD.move = got.move;
  MD.seq = got.seq;
  mdDrawCard();
}

function mdDrawComposer() {
  const s = MD.ui.comp, c = MD.cat || {}, cmds = c.as_commands || [], bones = c.bones || [];
  const cards = mdBaseCards(mdRecipe()).map(x => ({ name: x.id, label: window.HumanNames.field(x.id) }));
  const own = (c.native_fx || []).filter((x, i, a) => x.key && a.findIndex(y => y.key === x.key) === i).map(x => ({ name: x.key, label: x.label || x.key }));
  s.replaceChildren(
    ftEl("h2", "", "Card"),
    ftRow("Base Card", mdSelect(cards, MD.base, "New Card", "Base Card", "Which projectile card to start from. Fields left empty stay as they are on it.", mdSetBase)),
    mdText(MD.id, "Card Name", "What the card is called, in letters, digits and _. A name the enemy already has replaces that card.", v => { MD.id = v || MD.base || MD_NEW; mdDrawComposer(); }),
    ftEl("h4", "", "Charge"),
    mdNumRow("charge", "Charge Length (frames)", "How long the enemy charges before the attack, from 12 to 120 frames."),
    mdPick("charge_as", cmds, "Charge Animation", "Which animation plays while the enemy charges. A Charge Sequence replaces it."),
    ftRow("Charge Sequence", ftEl("span", "ft-v", MD.seq && MD.seq.length ? String(MD.seq.length) : "empty"))
  );
  mdDrawSeq(s, cmds);
  s.append(mdPick("charge_fx", own, "Charge Effect", "Which of this enemy's own effects shows while it charges.", "None"));
  const note = mdSwapNote(MD);
  if (note) s.append(ftEl("div", "ft-note", note));
  s.append(
    mdNumRow("charge_fx_pulse", "Charge Effect Pulse (frames)", "How many frames pass before the Charge Effect shows again. 0 shows it once."),
    mdPick("bone", bones, "Muzzle Bone", "Which part of the body holds the projectile until the shot."),
    mdNumRow("muzzle_y", "Muzzle Height (m)", "How far above the bone the projectile starts, from -5 to 5 metres."),
    mdNumRow("muzzle_z", "Muzzle Forward (m)", "How far in front of the bone the projectile starts, from -5 to 5 metres."),
    ftEl("h4", "", "Opening"),
    mdNumRow("recovery", "Opening (frames)", "How long the enemy stays open after the attack, from 12 to 120 frames."),
    mdPick("recover_as", cmds, "Opening Animation", "Which animation plays while the enemy stays open.")
  );
  mdDrawWeapon(s, bones);
  mdDrawExport(s);
}

function mdDrawSeq(s, cmds) {
  const seq = MD.seq || [];
  if (!seq.length) {
    s.append(ftEl("div", "ft-why", "Click a name under Card Animations to add a step."));
    return;
  }
  seq.forEach((b, i) => {
    const row = ftEl("div", "md-beat"), label = mdLabel(cmds, b.name), name = ftEl("span", "ft-k", i + 1 + ". " + label);
    name.title = b.name;
    row.append(
      name,
      mdNumber(b.frames, "beat", label + " Frames", "How many frames this step lasts, from 1 to 120.", n => mdSetSeq(seq.map((x, j) => (j === i && n ? { name: x.name, frames: n } : x)))),
      ftButton("↑", "Move this step earlier.", i === 0, () => mdSetSeq(mdSeqMove(seq, i, -1))),
      ftButton("↓", "Move this step later.", i === seq.length - 1, () => mdSetSeq(mdSeqMove(seq, i, 1))),
      ftButton("×", "Remove this step.", false, () => mdSetSeq(seq.filter((x, j) => j !== i)))
    );
    s.append(row);
  });
  const n = mdSeqNote(seq, MD.move.charge);
  s.append(ftEl("div", n.over ? "ft-why ft-warn" : "ft-why", n.text));
}

function mdDrawWeapon(s, bones) {
  const w = MD.weapon;
  s.append(mdCheck("md-weapon", "Weapon Effect", "Light the enemy's weapon with an effect during the attacks you list.", !!w, false, on => {
    MD.weapon = on ? { effect: "", light_effect: "", bone: "Weapon_R", offsets_z: "0.3,0.6", stagger: 0, commands: [] } : null;
    mdDrawComposer();
  }));
  if (!w) return;
  const put = k => v => { w[k] = v; mdDrawComposer(); };
  const known = k => {
    const label = w[k] ? mdFxLabel(MD.cat, w[k]) : "";
    return label && label !== w[k] ? [ftEl("div", "ft-why", label)] : [];
  };
  const box = ftEl("div", "ft-bh");
  box.append(
    mdText(w.effect, "Effect", "The game name of the effect that burns along the weapon.", put("effect")),
    ...known("effect"),
    ftButton("Use Swapped Effect", "Fill Effect with the one you last swapped in.", !MD.swap, () => put("effect")(MD.swap.to)),
    mdText(w.light_effect, "Light Effect", "The game name of the light that shines from the middle of the weapon. Leave empty for none.", put("light_effect")),
    ...known("light_effect"),
    ftRow("Weapon Bone", mdSelect(bones, w.bone, "Default", "Weapon Bone", "Which part of the body holds the weapon.", put("bone"))),
    mdText(w.offsets_z, "Offsets (m)", "How far along the weapon each effect sits. Up to 8 distances with commas between them.", put("offsets_z")),
    ftRow("Stagger (frames)", mdNumber(w.stagger, "stagger", "Stagger", "How many frames pass before the next effect along the weapon lights up. 0 lights them all at once.", n => put("stagger")(n || 0))),
    mdText(w.commands, "Attacks", "Which attacks light the weapon, with commas between them, as in BasicAttack.", put("commands"), "str_list")
  );
  s.append(box);
}

function mdDrawExport(s) {
  const acts = ftEl("div", "ft-wrow md-send"), busy = MD.sending ? "Sending the card." : MD.cat ? "" : "The enemy is not loaded yet.";
  const go = ftButton("Send to Fight Card / Try in Game", busy || "Put the card in Enemy Behavior, save it and load it in the running game.", !!busy, () => mdSend(true));
  go.className = "ft-try";
  acts.append(go, ftButton("Send to Fight Card Only", busy || "Put the card in Enemy Behavior as an unsaved change.", !!busy, () => mdSend(false)));
  s.append(acts);
  const o = MD.out;
  if (!o) return;
  for (const p of o.problems || []) s.append(ftEl("div", "ft-bad", p));
  for (const p of o.warnings || []) s.append(ftEl("div", "ft-note", p));
  const d = o.donor_bundles, donors = !!(d && d.needs_relaunch), lit = (o.cards || []).some(c => c.card === "weapon_vfx");
  if (donors || (lit && o.sent)) {
    const n = ftEl("div", "ft-note", donors ? "Start the game again to load the donor effects." + (d.note ? " " + d.note : "") : "");
    if (o.sent) n.append(mdRestartButton());
    s.append(n);
  }
}

function mdTold(answer) {
  return answer.then(j => ({ j }), e => ({ error: String((e && e.message) || e) }));
}

async function mdLive(body) {
  const r = await ftLiveCall(MD_LIVE, body, false);
  if (!r.ok) throw await said(r);
  return r.json();
}

async function mdDo(body, why, done) {
  if (why) { mdSay(why); return false; }
  const enemy = MD.enemy, key = MD.key;
  const a = await mdTold(mdLive(body));
  if (enemy !== MD.enemy || (body.key && key !== MD.key)) return false;
  if (a.error) { mdSay(a.error); return false; }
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
    mdDrawCard();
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
  if (ftTryMoving(MD.try)) return mdNext(1000);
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
  if (MD.ui) mdDrawCard();
}

function mdSetLive(info) {
  const was = mdBarSig(), held = MD.held, pid = (info && info.live && info.pid) || 0;
  MD.watching = !!(info && info.live && (!info.warp || info.warp.ok !== false));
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
  ftSync(true, MD_SUB);
  return mdLoad();
}

function mdUseEnemy(enemy) {
  mdAdopt("");
  Object.assign(MD, { enemy }, mdFresh());
}

async function mdLoad() {
  const n = ++MD.loadN, enemy = MD.enemy;
  MD.loaded = true;
  MD.cat = null;
  MD.catError = "";
  mdRender();
  const [c, v] = await Promise.all([mdTold(get(mdCatalogUrl(enemy, MD.bundles))), mdTold(get("/api/behavior/view?enemy=" + encodeURIComponent(enemy)))]);
  if (n !== MD.loadN) return;
  MD.cat = c.j || null;
  MD.catError = c.error || "";
  MD.recipe = (v.j && v.j.recipe) || null;
  if (!MD.from) MD.from = mdFirstFrom(MD.cat);
  mdRender();
}

async function mdBusy(work) {
  if (MD.sending) return;
  MD.sending = true;
  mdDrawNotes();
  mdDrawComposer();
  try {
    await work();
  } finally {
    MD.sending = false;
    mdDrawNotes();
    mdDrawComposer();
  }
}

function mdSend(tryIt) {
  return mdBusy(async () => {
    const enemy = MD.enemy;
    MD.out = null;
    mdSay("");
    const a = await mdTold(post("/api/move_designer/export_card", mdExportBody(MD, mdBaseCard(MD, mdRecipe()))));
    if (enemy !== MD.enemy) return;
    if (a.error) return mdSay(a.error);
    MD.out = a.j;
    if (!a.j.valid) return mdSay("The card was not sent. The problems are listed under it.");
    const l = await window.FightStudio.loadRecipe(enemy, a.j.recipe, a.j.cards);
    if (enemy !== MD.enemy) return;
    if (!l.ok) return mdSay(l.error);
    MD.out.sent = true;
    if (!tryIt) return mdSay("The card is in Enemy Behavior as an unsaved change.", true);
    await mdTry(false);
  });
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

function mdTryNext() {
  if (MD.tryTimer || !ftTryMoving(MD.try)) return;
  MD.tryTimer = setTimeout(mdTryPoll, 1000);
}

async function mdTryPoll() {
  MD.tryTimer = null;
  if (!mdShown() || !MD.try) return;
  const t = await window.FightStudio.tryState();
  if (!MD.try) return;
  MD.try = t;
  if (t && !ftTryMoving(t)) MD.msg = null;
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
