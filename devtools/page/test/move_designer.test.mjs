import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const read = f => fs.readFileSync(path.resolve(here, "..", f), "utf8");
const src = read("move_designer.js");
const WOLF = "Enemy_Wolfos_White";

function mk(tag, ns) {
  const node = {
    tagName: String(tag).toUpperCase(), namespaceURI: ns || "", children: [], style: {}, dataset: {}, attributes: {}, className: "", textContent: "", title: "", value: "", disabled: false, listeners: {},
    setAttribute(k, v) { node.attributes[k] = String(v); },
    addEventListener(t, fn) { (node.listeners[t] = node.listeners[t] || []).push(fn); },
    fire(t) { return Promise.all((node.listeners[t] || []).map(fn => fn({ target: node, key: "", stopPropagation() {}, preventDefault() {} }))); },
    append(...kids) { for (const k of kids) node.children.push(k); },
    replaceChildren(...kids) { node.children = []; node.append(...kids); },
    getBoundingClientRect() { return { left: 0, top: 0 }; }
  };
  return node;
}

const walk = (n, out = []) => { for (const c of n.children) { out.push(c); walk(c, out); } return out; };
const textOf = n => String(n.textContent || "") + n.children.map(textOf).join(" ");
const plain = v => JSON.parse(JSON.stringify(v));
const flush = async () => { for (let i = 0; i < 12; i++) await new Promise(r => setImmediate(r)); };

const N = (name, label = name) => ({ name, label });
const catalog = () => ({
  kind: WOLF,
  as_commands: [N("AfterAttack", "After Attack"), N("Appear"), N("Intimidation")],
  playable_states: [N("AfterAttack", "After Attack"), N("Appear"), N("Guard"), N("Wait")],
  native_fx: [
    { key: "Dust", label: "Dust", effect: "Enm_WolfosWhite_Dust_00", effect_label: "Dust", bone: "Root", bone_label: "Root", is_loop: false, category: "misc" },
    { key: "OmenAttackIce_1st", label: "Omen Attack Ice 1st", effect: "Enm_WolfosWhite_Omen_Ice_00", effect_label: "Omen Ice", bone: "Weapon_R", bone_label: "Right Weapon", is_loop: false, category: "ice" }
  ],
  bones: [N("Root"), N("Weapon_R", "Right Weapon")],
  static_fx: [{ name: "Wpn_Fire_Loop_00", label: "Fire Loop", is_loop: true, category: "fire" }, { name: "Wpn_Fire_Hit_00", label: "Fire Hit", is_loop: false, category: "fire" }],
  donor_bundles: [{ bundle: "Enemy_Biri", label: "Biri", effects: [{ name: "Enm_Biri_Attack_00", label: "Biri: Attack", is_loop: false, category: "electric" }] }],
  default_donor_bundles: ["Enemy_Biri"],
  all_enemy_bundles: Array.from({ length: 20 }, (_, i) => N("Enemy_B" + i, "B " + i)).concat(N("Enemy_Biri", "Biri"))
});
const frost = () => ({ op: "behavior", id: "frost_field", card: "projectile_attack", values: { charge: 110, charge_as_seq: ["Appear:22", "AfterAttack:30"], charge_fx: "OmenAttackIce_1st", bone: "Root", speed: 9 } });
const recipe = (enhanced = [frost()]) => ({ format: 2, enemy: WOLF, base: WOLF, changes: [], enhanced });
const view = () => ({ enemy: WOLF, enemy_name: "White Wolfos", levels: [], changes: [] });

function load(over = {}) {
  const calls = [], timers = [], hashes = [], store = new Map(over.store || []), globals = {};
  const roots = { "md-root": mk("div"), "ft-root": mk("div") };
  const answer = (status, body) => ({ ok: status === 200, status, json: async () => body });
  const st = { sub: "move_designer", actors: [{ id: "103.1", name: WOLF }], live: {}, try: { state: "ready", text: "", restart: false }, export: null, catalog: null, check: null };
  const win = { DevTools: { currentTab: () => "actor_mod", currentSub: () => st.sub, syncHash: p => hashes.push(win.MoveDesigner.getHashParams() + (p ? " push" : "")) } };
  const ctx = {
    console, Math, Number, String, Array, Object, Promise, Error, JSON, Set, Map, URLSearchParams, window: win,
    document: { createElement: t => mk(t), createElementNS: (ns, t) => mk(t, ns), getElementById: id => roots[id] || null, activeElement: { tagName: "BODY" } },
    localStorage: { getItem: k => (store.has(k) ? store.get(k) : null), setItem: (k, v) => store.set(k, v), removeItem: k => store.delete(k) },
    addEventListener(t, fn) { (globals[t] = globals[t] || []).push(fn); },
    setTimeout(fn, ms) { const t = { fn, ms, on: true }; timers.push(t); return t; },
    clearTimeout(t) { if (t) t.on = false; },
    fetch: async (url, opts) => {
      const body = opts && JSON.parse(opts.body);
      calls.push({ url, body });
      if (url.startsWith("/api/move_designer/catalog")) {
        const a = st.catalog || [200, catalog()];
        await st.hold;
        return answer(...a);
      }
      if (url === "/api/move_designer/live") return answer(...(st.live[body.op] || [200, { ok: true }]));
      if (url === "/api/move_designer/try") return answer(...st.run.shift());
      if (url === "/api/move_designer/export_card") return answer(...st.export(body));
      if (url.startsWith("/api/behavior/view")) return answer(200, { view: view(), recipe: recipe() });
      if (url === "/api/behavior/enemies") return answer(200, { enemies: [{ enemy: WOLF, base: WOLF, name: "White Wolfos", family: "Wolfos" }, { enemy: "Enemy_Biri", base: "Enemy_Biri", name: "Biri", family: "Biri" }] });
      if (url === "/api/behavior/check") return st.check ? answer(...st.check) : answer(200, { view: view() });
      if (url === "/api/behavior/try") return body ? answer(200, { view: view(), try: { state: "changing", text: "Changing.", restart: false } }) : answer(200, st.try);
      if (url === "/api/recolor/game") return answer(200, { ok: true, actors: st.actors });
      return answer(404, { error: "not found" });
    }
  };
  vm.createContext(ctx);
  for (const f of ["api.js", "human.js", "fight.js", "move_designer.js"]) vm.runInContext(read(f), ctx, { filename: f });
  ctx.MD = vm.runInContext("MD", ctx);
  ctx.FT = vm.runInContext("FT", ctx);
  const root = roots["md-root"];
  const button = (t, from = root) => walk(from).find(n => n.tagName === "BUTTON" && textOf(n).trim() === t);
  const field = label => walk(root).find(n => n.attributes["aria-label"] === label);
  const lives = () => calls.filter(c => c.url === "/api/move_designer/live").map(c => plain(c.body));
  return { ctx, win, root, st, calls, timers, hashes, store, globals, button, field, lives };
}

async function bench(over) {
  const s = load(over);
  s.win.MoveDesigner.setLive({ live: true, pid: 7, map: "M", warp: { ok: true } });
  await s.win.MoveDesigner.open();
  await flush();
  return s;
}

const exported = (more = {}) => body => {
  const card = { op: "behavior", id: body.id, card: "projectile_attack", values: body.move };
  return [200, { cards: [card], recipe: recipe([frost(), card]), valid: true, problems: [], warnings: [], donor_bundles: { merged: [], staged: false, needs_relaunch: false }, ...more }];
};

test("feat: effects are filtered by source, category, words and one-shot, and an unpicked filter keeps every kind", () => {
  const { ctx } = load();
  const rows = ctx.mdEffects(catalog());
  const names = f => plain(ctx.mdFilterEffects(rows, { sources: [], cats: [], query: "", oneShot: true, ...f })).map(x => x.key || x.name);
  assert.deepEqual(names({}), ["Dust", "OmenAttackIce_1st", "Wpn_Fire_Hit_00", "Enm_Biri_Attack_00"]);
  assert.deepEqual(names({ oneShot: false, cats: ["fire"] }), ["Wpn_Fire_Loop_00", "Wpn_Fire_Hit_00"]);
  assert.deepEqual(names({ sources: ["native", "donor"], cats: ["ice", "electric"] }), ["OmenAttackIce_1st", "Enm_Biri_Attack_00"]);
  assert.deepEqual(names({ query: "BIRI attack" }), ["Enm_Biri_Attack_00"]);
  assert.equal(ctx.mdFirstFrom(catalog()), "Enm_WolfosWhite_Omen_Ice_00");
  assert.equal(ctx.mdFirstFrom({}), "");
});

test("feat: Try in game on the bench bar starts the enemy with its donors, needs no card and no running game, and waits for the launch", async () => {
  const s = load(), tries = () => s.calls.filter(c => c.url === "/api/move_designer/try");
  await s.win.MoveDesigner.open();
  await flush();
  const bar = s.ctx.MD.ui.bar, btn = t => s.button(t, bar);
  assert.equal(btn("Respawn Enemy").disabled, true);
  assert.equal(btn("Try in game").disabled, false);
  s.st.run = [[200, { state: "starting", text: "Building.", busy: true }], [200, { state: "starting", text: "Baking.", busy: true }], [200, { state: "ready", text: "Launched Longshot.", busy: false }]];
  const before = s.timers.length, sent = btn("Try in game").fire("click");
  assert.equal(btn("Launching...").disabled, true);
  await sent;
  assert.deepEqual(plain(tries()), [{ url: "/api/move_designer/try", body: { kind: WOLF, bundles: ["Enemy_Biri"] } }]);
  assert.match(textOf(s.ctx.MD.ui.notes), /Building\./);
  for (const [n, text, busy] of [[2, "Baking.", true], [3, "Launched Longshot.", false]]) {
    const next = s.timers.slice(before).filter(t => t.on).pop();
    next.on = false;
    await next.fn();
    assert.equal(tries().length, n);
    assert.equal(tries()[n - 1].body, undefined);
    assert.match(textOf(s.ctx.MD.ui.notes), new RegExp(text));
    assert.equal(!!btn("Launching..."), busy);
  }
  assert.equal(s.timers.slice(before).filter(t => t.on).length, 0);
  assert.doesNotMatch(textOf(s.ctx.MD.ui.notes), /the move is empty/);
  s.st.run = [[409, { error: "A Longshot game is already running." }]];
  await btn("Try in game").fire("click");
  assert.match(textOf(s.ctx.MD.ui.notes), /already running/);
  assert.equal(btn("Try in game").disabled, false);
});

test("feat: a search finds an animation, an effect or a donor by its plain name and by the game's own name", async () => {
  const s = await bench();
  const anims = q => plain(s.ctx.mdFilterNames(catalog().as_commands, q)).map(e => e.name);
  assert.deepEqual([anims("after att"), anims("afterattack"), anims("zap")], [["AfterAttack"], ["AfterAttack"], []]);
  const fx = q => plain(s.ctx.mdFilterEffects(s.ctx.mdEffects(catalog()), { sources: [], cats: [], query: q, oneShot: true })).map(x => x.name);
  assert.deepEqual([fx("omen ice"), fx("wolfoswhite_omen"), fx("biri:")], [["Enm_WolfosWhite_Omen_Ice_00"], ["Enm_WolfosWhite_Omen_Ice_00"], ["Enm_Biri_Attack_00"]]);
  s.button("Swap Donors").fire("click");
  const modal = s.ctx.MD.ui.modal, find = walk(modal).find(n => n.type === "search");
  const shown = q => { find.value = q; find.fire("input"); return walk(modal).filter(n => n.type === "checkbox").length; };
  assert.deepEqual([shown("enemy_b1"), shown("b 1"), shown("biri")], [11, 11, 1]);
  assert.doesNotMatch(textOf(modal), /Enemy_/);
});

test("feat: enemies, animations, effects and bones read as plain names, and the game's own name is one hover away", async () => {
  const s = await bench();
  const { ui } = s.ctx.MD;
  assert.match(s.button("After Attack").title, /Game name: AfterAttack$/);
  assert.doesNotMatch(textOf(ui.anim), /AfterAttack/);
  const chip = walk(ui.donors).find(n => n.className === "md-chip");
  assert.deepEqual([chip.textContent, chip.title], ["Biri", "Enemy_Biri"]);
  const row = walk(ui.rows).filter(n => n.className === "md-fx").find(n => textOf(n).includes("Omen Attack Ice 1st"));
  const meta = walk(row).find(n => n.className === "ft-picker-meta");
  assert.deepEqual([meta.textContent, meta.title], ["Omen Ice · on Right Weapon · Ice", "OmenAttackIce_1st · Enm_WolfosWhite_Omen_Ice_00 · Weapon_R"]);
  assert.match(s.button("Biri: Attack").title, /in place of Omen Ice in the running game\. Game name: Enm_Biri_Attack_00$/);
  assert.doesNotMatch(textOf(ui.rows), /Enm_|Wpn_|_00|Weapon_R/);
  const options = label => s.field(label).children.map(o => [o.textContent, o.value]);
  assert.deepEqual(options("Swap From"), [["Pick one of its own effects", ""], ["Dust", "Enm_WolfosWhite_Dust_00"], ["Omen Ice", "Enm_WolfosWhite_Omen_Ice_00"]]);
  assert.deepEqual(options("Muzzle Bone"), [["Default", ""], ["Root", "Root"], ["Right Weapon", "Weapon_R"]]);
  assert.deepEqual(options("Charge Animation")[1], ["After Attack", "AfterAttack"]);
  assert.deepEqual(options("Charge Effect")[2], ["Omen Attack Ice 1st", "OmenAttackIce_1st"]);
  assert.deepEqual(options("Base Card"), [["New Card", ""], ["Frost field", "frost_field"]]);
  s.button("+ After Attack").fire("click");
  assert.deepEqual(plain(s.ctx.MD.seq), [{ name: "AfterAttack", frames: 22 }]);
  assert.match(textOf(ui.comp), /1\. After Attack/);
  assert.match(textOf(ui.bar), /White Wolfos[\s\S]*● Live/);
  assert.doesNotMatch(textOf(s.root), /Enemy_|103\.1|Static|unplayed|charge_as|charge_fx|weapon_vfx|clear_hold/);
});

test("feat: the charge sequence reads, writes, reorders and says what is held or cut against the charge", () => {
  const { ctx } = load();
  const seq = ctx.mdSeqParse(["Appear:22", "AfterAttack:30", "Wait"]);
  assert.deepEqual(plain(ctx.mdSeqText(seq)), ["Appear:22", "AfterAttack:30", "Wait:22"]);
  assert.deepEqual(plain(ctx.mdSeqText(ctx.mdSeqMove(seq, 2, -1))), ["Appear:22", "Wait:22", "AfterAttack:30"]);
  assert.equal(ctx.mdSeqMove(seq, 0, -1), seq);
  assert.equal(ctx.mdSeqMove(seq, 2, 1), seq);
  assert.deepEqual(plain(ctx.mdSeqNote(seq, 60)), { over: true, text: "Total 74 frames of 60. The last 14 are cut." });
  assert.match(ctx.mdSeqNote(seq, 110).text, /holds for 36 more\./);
  assert.equal(ctx.mdSeqNote(seq, 74).text, "Total 74 frames of 74.");
  assert.equal(ctx.mdSeqNote(seq).text, "Total 74 frames.");
});

test("feat: numbers are kept in their range, whole where the game counts frames, and empty stays empty", () => {
  const { ctx } = load();
  assert.equal(ctx.mdNum("5", "charge"), 12);
  assert.equal(ctx.mdNum("500", "recovery"), 120);
  assert.equal(ctx.mdNum("20.6", "charge_fx_pulse"), 21);
  assert.equal(ctx.mdNum("0.1", "rate"), 0.15);
  assert.equal(ctx.mdNum("-0.25", "muzzle_y"), -0.25);
  assert.equal(ctx.mdNum("99", "step"), 60);
  assert.equal(ctx.mdNum(" ", "charge"), undefined);
  assert.equal(ctx.mdNum("x", "charge"), null);
});

test("feat: the export request holds only the filled fields, and clears what the base card had when it is emptied", () => {
  const { ctx } = load();
  const st = { enemy: WOLF, id: "designed_move", move: {}, seq: null, weapon: null, bundles: null, cat: catalog() };
  assert.deepEqual(plain(ctx.mdExportBody(st, null)), { enemy: WOLF, id: "designed_move", move: {}, donor_bundles: ["Enemy_Biri"] });
  const got = ctx.mdFromCard(frost());
  assert.deepEqual(plain(got.move), { charge: 110, charge_fx: "OmenAttackIce_1st", bone: "Root" });
  const full = ctx.mdExportBody({ ...st, id: "frost_field", move: got.move, seq: got.seq, bundles: ["Enemy_B1"], weapon: { effect: "E", light_effect: "", bone: "Weapon_R", offsets_z: "0.3", stagger: 4, commands: ["BasicAttack"] } }, frost());
  assert.deepEqual(plain(full), {
    enemy: WOLF, id: "frost_field", base_card: frost(), donor_bundles: ["Enemy_B1"],
    move: { charge: 110, charge_fx: "OmenAttackIce_1st", bone: "Root", charge_as_seq: ["Appear:22", "AfterAttack:30"], weapon_vfx: { effect: "E", bone: "Weapon_R", offsets_z: "0.3", stagger: 4, commands: ["BasicAttack"] } }
  });
  assert.deepEqual(plain(ctx.mdExportBody({ ...st, seq: [] }, frost()).move), { charge_fx: "", charge_as_seq: [] });
});

test("feat: the badge tells a loaded effect from one the game lacks", () => {
  const { ctx } = load();
  assert.equal(ctx.mdBadge(0).text, "playing");
  assert.equal(ctx.mdBadge(3).text, "not loaded here (3)");
  assert.equal(ctx.mdBadge(undefined), null);
});

test("feat: the page lists both animation kinds apart, and playing one sends the rate and marks it held until Clear Hold", async () => {
  const s = await bench();
  assert.match(textOf(s.ctx.MD.ui.anim), /Live Preview \(4\)[\s\S]*Guard[\s\S]*Card Animations \(3\)[\s\S]*Intimidation/);
  const rate = s.field("Playback Rate");
  rate.value = "0.5";
  rate.fire("input");
  await s.button("Guard").fire("click");
  await flush();
  assert.deepEqual(s.lives(), [{ op: "actor_play", key: "103.1", name: "Guard", rate: 0.5, hold: true }]);
  assert.ok(s.button("Guard (held)"));
  await s.button("Clear Hold").fire("click");
  assert.deepEqual(s.lives().at(-1), { op: "actor_clear_hold", key: "103.1" });
  assert.ok(s.button("Guard"));
  s.button("+ Appear").fire("click");
  assert.deepEqual(plain(s.ctx.MD.seq), [{ name: "Appear", frames: 22 }]);
});

test("feat: a refused command shows the server's sentence, or one plain line when it sent none, and marks nothing", async () => {
  const s = await bench();
  s.st.live.actor_play = [409, { error: "The game is busy." }];
  await s.button("Guard").fire("click");
  assert.equal(textOf(s.ctx.MD.ui.notes), "The game is busy.");
  s.st.live.actor_play = [504, {}];
  await s.button("Guard").fire("click");
  assert.equal(textOf(s.ctx.MD.ui.notes), "the viewer answered 504");
  assert.equal(s.ctx.MD.held, "");
});

test("feat: freeze, step, respawn and reload send their request, and respawn takes over the new enemy", async () => {
  const s = await bench();
  s.st.live.actor_respawn = [200, { ok: true, old_key: "103.1", key: "200.4", file: WOLF }];
  await s.button("Freeze").fire("click");
  assert.ok(s.button("Unfreeze"));
  const n = s.field("Step Frames");
  n.value = "99";
  n.fire("change");
  await s.button("Step").fire("click");
  await s.button("Respawn Enemy").fire("click");
  assert.equal(s.ctx.MD.key, "200.4");
  assert.ok(s.button("Freeze"));
  await s.button("Reload Area").fire("click");
  assert.deepEqual(s.lives(), [{ op: "freeze", key: "103.1", on: true }, { op: "step", key: "103.1", frames: 60 }, { op: "actor_respawn", key: "103.1", file: WOLF }, { op: "reload_map" }]);
  assert.equal(s.ctx.MD.key, "");
});

test("feat: the bench keeps its enemy while it is near, waits a moment when it is missing, then takes the next", () => {
  const { ctx } = load();
  const A = k => ({ id: k, name: WOLF });
  ctx.mdTakeActors([A("1.1"), A("2.2")], WOLF);
  assert.equal(ctx.MD.key, "1.1");
  ctx.mdAdopt("2.2");
  ctx.mdTakeActors([A("1.1"), A("2.2")], WOLF);
  assert.equal(ctx.MD.key, "2.2");
  for (let i = 0; i < 2; i++) ctx.mdTakeActors([A("1.1")], WOLF);
  assert.equal(ctx.MD.key, "2.2");
  ctx.mdTakeActors([A("1.1")], WOLF);
  assert.equal(ctx.MD.key, "1.1");
});

test("feat: with no game watched the live buttons say why and send nothing", async () => {
  const s = load();
  s.win.MoveDesigner.setLive({ live: false, why: "no Longshot is running" });
  await s.win.MoveDesigner.open();
  await flush();
  assert.match(textOf(s.ctx.MD.ui.bar), /no Longshot is running/);
  assert.equal(s.button("Respawn Enemy").disabled, true);
  await s.button("Guard").fire("click");
  assert.equal(textOf(s.ctx.MD.ui.notes), "no Longshot is running");
  assert.equal(s.lives().length, 0);
});

test("feat: clicking an effect swaps it in, shows whether the game has it, and never writes it to the card", async () => {
  const s = await bench();
  s.st.live.particle_replace = [200, { ok: true, active: 1, unplayed: 2 }];
  await s.button("Biri: Attack").fire("click");
  assert.deepEqual(s.lives(), [{ op: "particle_replace", from: "Enm_WolfosWhite_Omen_Ice_00", to: "Enm_Biri_Attack_00" }]);
  assert.match(textOf(s.ctx.MD.ui.vfx), /not loaded here \(2\)/);
  assert.match(textOf(s.ctx.MD.ui.comp), /only swapped in the running game/);
  assert.equal(s.ctx.mdExportBody(s.ctx.MD, null).move.charge_fx, undefined);
  s.st.live.particle_stats = [200, { ok: true, active: 1, unplayed: 0 }];
  await s.button("Refresh").fire("click");
  assert.match(textOf(s.ctx.MD.ui.vfx), /playing/);
  const row = walk(s.ctx.MD.ui.rows).filter(n => n.className === "md-fx").find(n => textOf(n).includes("Omen Attack Ice 1st"));
  s.button("Use as Charge Effect", row).fire("click");
  assert.equal(s.ctx.mdExportBody(s.ctx.MD, null).move.charge_fx, "OmenAttackIce_1st");
  await s.button("Clear Swaps").fire("click");
  assert.deepEqual(s.lives().at(-1), { op: "particle_clear" });
  assert.doesNotMatch(textOf(s.root), /playing|only swapped/);
});

test("feat: endless effects are hidden at first and marked LOOP when shown, and a long list is cut short", async () => {
  const s = await bench();
  assert.doesNotMatch(textOf(s.ctx.MD.ui.rows), /LOOP/);
  const box = walk(s.ctx.MD.ui.vfx).find(n => n.type === "checkbox");
  box.checked = false;
  box.fire("change");
  assert.match(textOf(s.ctx.MD.ui.rows), /LOOP/);
  assert.equal(s.win.MoveDesigner.getHashParams(), "loops=1");
  s.ctx.MD.cat.static_fx = Array.from({ length: 900 }, (_, i) => ({ name: "E" + i, is_loop: false, category: "misc" }));
  s.ctx.mdDrawEffects();
  assert.equal(walk(s.ctx.MD.ui.rows).filter(n => n.className === "md-fx").length, 200);
  assert.match(textOf(s.ctx.MD.ui.rows), /Showing 200 of 903 effects/);
});

test("feat: the address keeps the enemy and the filters, and reading it back gives the same view", async () => {
  const a = await bench();
  const p = "enemy=Enemy_Biri&anim=gua&q=fire&src=static%2Cdonor&cat=ice&loops=1";
  await a.win.MoveDesigner.applyHash(new URLSearchParams(p));
  assert.equal(a.win.MoveDesigner.getHashParams(), p);
  assert.ok(a.calls.some(c => c.url === "/api/move_designer/catalog?kind=Enemy_Biri"));
  await a.win.MoveDesigner.applyHash(new URLSearchParams("src=bogus"));
  assert.equal(a.win.MoveDesigner.getHashParams(), "");
  a.ctx.mdSelectEnemy("Enemy_Biri");
  assert.equal(a.hashes.at(-1), "enemy=Enemy_Biri push");
});

test("feat: other donors are read again, remembered, sent with the card, kept to 16 and reset", async () => {
  const s = await bench();
  s.button("Swap Donors").fire("click");
  const boxes = () => walk(s.ctx.MD.ui.modal).filter(n => n.type === "checkbox");
  for (let i = 0; i < 15; i++) { const b = boxes()[i]; b.checked = true; b.fire("change"); }
  assert.match(textOf(s.ctx.MD.ui.modal), /16 of 16 picked/);
  assert.equal(boxes()[16].disabled, true);
  assert.equal(boxes()[0].disabled, false);
  s.button("Use These Donors").fire("click");
  await flush();
  assert.match(s.calls.filter(c => c.url.includes("catalog")).at(-1).url, /&bundles=Enemy_Biri,Enemy_B0,/);
  assert.equal(JSON.parse(s.store.get("md_donor_bundles")).length, 16);
  assert.equal(s.ctx.mdExportBody(s.ctx.MD, null).donor_bundles.length, 16);
  const again = await bench({ store: [...s.store] });
  assert.equal(again.ctx.MD.bundles.length, 16);
  again.button("Reset to Defaults").fire("click");
  await flush();
  assert.equal(again.store.size, 0);
  assert.equal(again.calls.filter(c => c.url.includes("catalog")).at(-1).url, "/api/move_designer/catalog?kind=" + WOLF);
});

test("feat: a late answer for the enemy left behind is dropped, and a catalog refusal is shown", async () => {
  const s = await bench();
  s.st.catalog = [404, { error: "Unknown enemy." }];
  await s.ctx.mdSelectEnemy("Enemy_Biri");
  assert.match(textOf(s.ctx.MD.ui.notes), /could not be read: Unknown enemy\./);
  s.st.catalog = null;
  let release;
  s.st.hold = new Promise(r => { release = r; });
  const late = s.ctx.mdSelectEnemy(WOLF);
  s.st.hold = null;
  s.st.catalog = [200, { ...catalog(), playable_states: [N("Zap")] }];
  await s.ctx.mdSelectEnemy("Enemy_Biri");
  release();
  await late;
  assert.deepEqual(plain(s.ctx.MD.cat.playable_states), [N("Zap")]);
});

test("feat: Send to Fight Card Only puts the card in Enemy Behavior as an unsaved change that Undo takes back", async () => {
  const s = await bench();
  s.st.export = exported();
  const base = s.field("Base Card");
  base.value = "frost_field";
  base.fire("change");
  assert.equal(s.field("Charge Length (frames)").value, "110");
  const name = s.field("Card Name");
  name.value = "designed_move";
  name.fire("change");
  await s.button("Send to Fight Card Only").fire("click");
  await flush();
  const { FT } = s.ctx;
  assert.deepEqual(plain(FT.recipe.enhanced).map(c => c.id), ["frost_field", "designed_move"]);
  assert.deepEqual(plain(FT.paused), []);
  assert.deepEqual(s.calls.filter(c => c.url === "/api/behavior/check").at(-1).body.paused, []);
  assert.equal(s.ctx.ftDirty(), true);
  assert.equal(s.calls.some(c => c.url === "/api/behavior/try" && c.body), false);
  assert.match(textOf(s.ctx.MD.ui.notes), /unsaved change/);
  s.ctx.ftUndo();
  assert.deepEqual(plain(FT.recipe.enhanced).map(c => c.id), ["frost_field"]);
  assert.equal(FT.paused, undefined);
  assert.equal(s.ctx.ftDirty(), false);
});

test("feat: Try in Game sends the card, says when a restart is needed, and follows the game's answer", async () => {
  const s = await bench();
  s.st.export = exported({ warnings: ["Weapon effect skipped."], donor_bundles: { merged: ["Enemy_Biri"], staged: true, needs_relaunch: true, note: "" } });
  await s.button("Send to Fight Card / Try in Game").fire("click");
  await flush();
  const tries = () => s.calls.filter(c => c.url === "/api/behavior/try" && c.body);
  assert.equal(tries().length, 1);
  assert.deepEqual(plain(tries()[0].body.recipe.enhanced).map(c => c.id), ["frost_field", "designed_move"]);
  assert.deepEqual(tries()[0].body.paused, []);
  assert.match(textOf(s.ctx.MD.ui.notes), /Changing\./);
  assert.ok(s.timers.some(t => t.on && t.fn === s.ctx.mdTryPoll), "the page asks again while the game is changing");
  assert.match(textOf(s.ctx.MD.ui.comp), /Weapon effect skipped\.[\s\S]*Start the game again/);
  s.st.try = { state: "restart", text: "Press Restart.", restart: true };
  await s.ctx.mdTryPoll();
  assert.match(textOf(s.ctx.MD.ui.notes), /Press Restart\./);
  await s.button("Restart Game").fire("click");
  await flush();
  assert.equal(tries()[1].body.restart, true);
});

test("feat: a sent weapon effect offers Restart Game without new donor effects, and other cards do not", async () => {
  const s = await bench();
  const inCard = () => s.button("Restart Game", s.ctx.MD.ui.comp);
  s.st.export = exported();
  await s.button("Send to Fight Card / Try in Game").fire("click");
  await flush();
  assert.equal(inCard(), undefined);
  s.st.export = exported({ cards: [{ op: "behavior", id: "designed_move_vfx", card: "weapon_vfx", values: {} }] });
  await s.button("Send to Fight Card / Try in Game").fire("click");
  await flush();
  assert.ok(inCard());
  assert.doesNotMatch(textOf(s.ctx.MD.ui.comp), /donor effects/);
  await inCard().fire("click");
  await flush();
  assert.equal(s.calls.filter(c => c.url === "/api/behavior/try" && c.body).at(-1).body.restart, true);
});

test("feat: a card with problems, a refused check and unsaved work on another enemy all stop before the game", async () => {
  const s = await bench();
  const send = async () => { await s.button("Send to Fight Card / Try in Game").fire("click"); await flush(); return textOf(s.ctx.MD.ui.notes); };
  s.st.export = exported({ valid: false, problems: ["No Zap command."] });
  assert.match(await send(), /was not sent/);
  assert.match(textOf(s.ctx.MD.ui.comp), /No Zap command\./);
  assert.equal(s.ctx.FT.recipe, null);
  s.st.export = exported();
  s.st.check = [422, { refusal: { kind: "bad_value", text: "Bad charge." } }];
  assert.match(await send(), /Refused: Bad charge\./);
  s.st.check = null;
  s.ctx.FT.enemy = "Enemy_Biri";
  s.ctx.FT.recipe.changes.push({ op: "data", file: "F", path: "P", to: 1 });
  assert.match(await send(), /unsaved changes/);
  assert.equal(s.ctx.FT.enemy, "Enemy_Biri");
  assert.equal(s.calls.some(c => c.url === "/api/behavior/try" && c.body), false);
});

test("feat: sending a card keeps the unsaved work already in Enemy Behavior", async () => {
  const s = await bench();
  s.st.export = exported();
  await s.win.FightStudio.loadRecipe(WOLF, recipe());
  const mine = { op: "behavior", id: "mine", card: "feint" };
  await s.ctx.ftEdit(x => { x.recipe.enhanced.push(mine); return { ...x, paused: [] }; });
  await s.button("Send to Fight Card Only").fire("click");
  await flush();
  assert.deepEqual(plain(s.ctx.FT.recipe.enhanced).map(c => c.id), ["frost_field", "mine", "designed_move"]);
});

test("feat: move_designer.js reads no text as HTML, holds no comments, and joins no sentences with a semicolon", () => {
  assert.doesNotMatch(src, /innerHTML|outerHTML|insertAdjacentHTML|document\.write|\beval\(|new Function|alert\(/);
  assert.equal(src.includes("//") || src.includes("/*"), false);
  assert.equal([...src.matchAll(/"([^"\n]*)"/g)].some(m => /[a-z]; [a-z]/.test(m[1])), false);
});
