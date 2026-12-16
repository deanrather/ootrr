import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const src = fs.readFileSync(path.resolve(here, "..", "fight.js"), "utf8");

function makeDom() {
  const ids = new Map();
  const mk = (tag, ns) => {
    const node = {
      tagName: String(tag).toUpperCase(), namespaceURI: ns || "", children: [], style: {}, dataset: {}, attributes: {},
      className: "", textContent: "", title: "", disabled: false, tabIndex: 0, listeners: {},
      setAttribute(k, v) { node.attributes[k] = String(v); },
      addEventListener(t, fn) { (node.listeners[t] = node.listeners[t] || []).push(fn); },
      fire(t, ev) { for (const fn of node.listeners[t] || []) fn(Object.assign({ target: node, key: "", stopPropagation() {}, preventDefault() {} }, ev || {})); },
      append(...kids) { for (const k of kids) if (k !== null && k !== undefined) node.children.push(k); },
      replaceChildren(...kids) { node.children = []; node.append(...kids); }
    };
    let html = "";
    Object.defineProperty(node, "innerHTML", { get: () => html, set: v => { html = v; node.parsedHtml = true; } });
    return node;
  };
  const root = mk("div");
  ids.set("ft-root", root);
  const doc = {
    createElement: t => mk(t),
    createElementNS: (ns, t) => mk(t, ns),
    getElementById: id => ids.get(id) || null
  };
  return { doc, root };
}

function walk(n, out = []) {
  for (const c of (n && n.children) || []) { out.push(c); walk(c, out); }
  return out;
}

function textOf(n) {
  if (!n || typeof n !== "object") return String(n || "");
  return String(n.textContent || "") + (n.children || []).map(textOf).join(" ");
}

function load(answer) {
  const { doc, root } = makeDom();
  const hashes = [];
  const win = {};
  const ctx = {
    console, Math, Number, String, Array, Object, Promise, Error, JSON, Set, Map, URLSearchParams,
    document: doc, window: win,
    addEventListener() {}, removeEventListener() {},
    fetch: async () => ({ ok: answer.status === 200, status: answer.status, json: async () => answer.body })
  };
  win.DevTools = { currentTab: () => "actor_mod", currentSub: () => "fight", syncHash: p => hashes.push(win.FightStudio.getHashParams() + (p ? " push" : "")) };
  vm.createContext(ctx);
  vm.runInContext(src, ctx, { filename: "fight.js" });
  ctx.FT = vm.runInContext("FT", ctx);
  return { ctx, root, win, hashes };
}

const field = (over) => ({ key: "k", name: "Frames", unit: "frames", value: 40, choices: [], read_only: null, fixed: null, not_tried: true, tried: "no", note: null, set: null, ...(over || {}) });
const exit = (name, label, to, over) => ({ name, label, to, open: false, edge: null, locked: null, ...(over || {}) });
const card = (id, kind, title, exits, over) => ({ id, kind, title, says: "Does " + title, no_name: false, game_name: "G_" + id, card: null, node: { class: "C_" + id, guid: "g" + id }, nodes: [1], exits, fields: [], linked: true, fixed: null, open: null, remove: { ok: true, reason: null }, ...(over || {}) });

function view(over) {
  return {
    format: 1, enemy: "Enemy_X", base: "Enemy_Y", enemy_name: "Test Foe",
    levels: [
      {
        id: "fight", title: "Fight", graph: "fight:F",
        start: { name: "", label: "Start", to: "q", open: false, edge: { from: "start" }, locked: null },
        cards: [
          card("q", "question", "Is it near?", [exit("a", "yes", "hit"), exit("b", "no", "idle")]),
          card("hit", "action", "Hit", [exit("done", "done", "end")], { open: "inner" }),
          card("idle", "action", "Idle", [exit("done", "done", "rest")]),
          card("rest", "wait", "Rest", [exit("done", "done", "end")], { fields: [field()] }),
          card("lost", "action", "Lonely", [exit("done", "done", "end")], { linked: false }),
          card("lost2", "action", "Lonely too", [exit("done", "done", "rest")], { linked: false })
        ],
        folded: [{ name: "QueryThing", says: "", class: "QueryThing", no_name: true, count: 1, nodes: [9] }]
      },
      {
        id: "inner", title: "Inside the hit", graph: "action:Hit",
        start: { name: "", label: "The hit begins", to: "all", open: false, edge: null, locked: "Kept as is." },
        cards: [
          card("all", "all", "Together", [exit("#0", "a", "x1"), exit("#1", "b", "x2"), exit("#2", "c", "x3"), exit("done", "done", "end", { locked: "Goes on by itself." })]),
          card("x1", "action", "One", []),
          card("x2", "action", "Two", []),
          card("x3", "modifier", "ExecuteSomethingRaw", [], { no_name: true, says: "from frame {From} on", fields: [field({ name: "From", value: 21 })] })
        ],
        folded: []
      }
    ],
    swing_error: null,
    enemy_values: { values: [{ group: "What he notices", name: "Sees Link from", unit: "m", value: 30, base: 28, changed: true, not_tried: true, tried: "no", set: { file: "P", path: "S/R" } }], later: [{ group: "Body", name: "Life", read_only: "Not written yet." }] },
    addable: { checked_animations: true, cards: [] },
    changes: ["In the fight: one thing changed."],
    notes: [],
    refusal: null,
    ...(over || {})
  };
}

const ok = v => ({ status: 200, body: { view: v, recipe: {} } });

function overlap(a, b) {
  return a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
}

test("feat: the layout puts no two cards on one another and every link joins two cards", () => {
  const { ctx } = load(ok(view()));
  for (const lv of view().levels) {
    const lay = ctx.ftLayout(lv);
    const boxes = [...lay.box.entries()];
    assert.equal(boxes.length, lv.cards.length + 2, lv.id);
    for (let i = 0; i < boxes.length; i++) for (let j = i + 1; j < boxes.length; j++) assert.ok(!overlap(boxes[i][1], boxes[j][1]), `${lv.id}: ${boxes[i][0]} covers ${boxes[j][0]}`);
    const want = ctx.ftNodes(lv).flatMap(n => (n.exits || []).filter(e => e.to).map(e => n.id + ">" + e.to)).sort();
    assert.deepEqual(lay.edges.map(e => e.from + ">" + e.to).sort(), want, lv.id);
    for (const e of lay.edges) {
      const a = lay.box.get(e.from), b = lay.box.get(e.to);
      assert.ok(a && b, e.from + ">" + e.to);
      assert.equal(e.a[0], a.x + a.w);
      assert.ok(e.a[1] > a.y && e.a[1] < a.y + a.h, "exit inside its card " + e.from);
      assert.equal(e.b[0], b.x);
      assert.ok(e.b[1] > b.y && e.b[1] < b.y + b.h, "entry inside its card " + e.to);
    }
  }
});

test("feat: cards run left to right from Start, and a card nothing leads to sits apart and says so", async () => {
  const { ctx, root } = load(ok(view()));
  const lay = ctx.ftLayout(view().levels[0]);
  for (const e of lay.edges) if (!["lost", "lost2"].includes(e.from)) assert.ok(lay.box.get(e.to).x > lay.box.get(e.from).x, e.from + ">" + e.to);
  const main = ["start", "q", "hit", "idle", "rest", "end"].map(id => lay.box.get(id));
  const bottom = Math.max(...main.map(b => b.y + b.h));
  for (const id of lay.loose) assert.ok(lay.box.get(id).y > bottom, id);
  assert.equal(lay.loose.join(), "lost,lost2");
  await ctx.ftOpen();
  const cardEl = walk(root).find(n => n.dataset && n.dataset.id === "lost");
  assert.match(textOf(cardEl), /does not run/);
  assert.match(textOf(root), /Nothing leads to these cards, so they do not run/);
});

test("feat: the address keeps the level and the selected card, and reading it back gives the same view", async () => {
  const a = load(ok(view()));
  await a.ctx.ftOpen();
  const hit = walk(a.root).find(n => n.dataset && n.dataset.id === "hit");
  const open = walk(hit).find(n => n.tagName === "BUTTON");
  open.fire("click");
  assert.equal(a.ctx.FT.level, "inner");
  const x3 = walk(a.root).find(n => n.dataset && n.dataset.id === "x3");
  x3.fire("click");
  const p = a.win.FightStudio.getHashParams();
  assert.equal(p, "level=inner&card=x3");
  assert.equal(a.hashes.at(-1), "level=inner&card=x3 push");
  const b = load(ok(view()));
  await b.win.FightStudio.applyHash(new URLSearchParams(p));
  assert.equal(b.ctx.FT.level, "inner");
  assert.equal(b.ctx.FT.card, "x3");
  assert.equal(b.win.FightStudio.getHashParams(), p);
  assert.match(textOf(b.ctx.FT.ui.side), /ExecuteSomethingRaw/);
  const back = walk(b.ctx.FT.ui.bar).find(n => n.tagName === "BUTTON" && n.textContent === "Fight");
  back.fire("click");
  assert.equal(b.win.FightStudio.getHashParams(), "level=fight");
});

test("feat: a selected card shows its values with units, not tried, its notes and its game nodes folded away", async () => {
  const { ctx, win } = load(ok(view()));
  await win.FightStudio.applyHash(new URLSearchParams("level=fight&card=rest"));
  const side = textOf(ctx.FT.ui.side);
  assert.match(side, /Frames \(frames\)/);
  assert.match(side, /not tried/);
  const fold = walk(ctx.FT.ui.side).find(n => n.tagName === "DETAILS");
  assert.match(textOf(fold), /C_rest grest/);
  const outside = walk(ctx.FT.ui.side).filter(n => !walk(fold).includes(n) && n !== fold).map(n => n.textContent).join(" ");
  assert.doesNotMatch(outside, /C_rest|G_rest/);
  await win.FightStudio.applyHash(new URLSearchParams("level=inner&card=all"));
  assert.match(textOf(ctx.FT.ui.side), /Goes on by itself\./);
});

test("feat: with no card selected the panel shows the enemy's own values and what is read only", async () => {
  const { ctx } = load(ok(view()));
  await ctx.ftOpen();
  const side = textOf(ctx.FT.ui.side);
  assert.match(side, /Test Foe/);
  assert.match(side, /Sees Link from/);
  assert.match(side, /30 m/);
  assert.match(side, /The game's own: 28 m/);
  assert.match(side, /Read only: Not written yet\./);
  assert.match(side, /In the fight: one thing changed\./);
});

test("feat: a refusal, a note and a swing error from the server are shown", async () => {
  const { ctx } = load(ok(view({ refusal: { kind: "no_match", change: 2, card: null, exit: null, count: 0, text: "No node matches." }, notes: [{ change: 0, text: "Kept the old value." }], swing_error: "The swing file is odd." })));
  await ctx.ftOpen();
  const notes = textOf(ctx.FT.ui.notes);
  assert.match(notes, /Refused \(change 3\): No node matches\./);
  assert.match(notes, /Note on change 1: Kept the old value\./);
  assert.match(notes, /could not be shown: The swing file is odd\./);
  assert.match(notes, /Editing comes next/);
});

test("feat: a recipe the server refuses before any view is shown as its refusal", async () => {
  const { ctx } = load({ status: 422, body: { refusal: { kind: "format", change: null, text: "Format 2 is not known." } } });
  await ctx.ftOpen();
  assert.match(textOf(ctx.FT.ui.notes), /Refused: Format 2 is not known\./);
});

test("feat: a name missing from the names file shows the game's name tagged no name yet", async () => {
  const { ctx, root } = load(ok(view()));
  await ctx.ftApplyHash(new URLSearchParams("level=inner"));
  const el = walk(root).find(n => n.dataset && n.dataset.id === "x3");
  assert.match(textOf(el), /ExecuteSomethingRaw/);
  assert.match(textOf(el), /no name yet/);
  assert.match(textOf(el), /from frame 21 on/);
  await ctx.ftApplyHash(new URLSearchParams("level=fight"));
  assert.match(textOf(ctx.FT.ui.side), /QueryThing/);
  assert.match(textOf(walk(ctx.FT.ui.side).find(n => n.tagName === "DETAILS" && /not drawn/.test(textOf(n)))), /no name yet/);
});

test("feat: text from the server is never read as HTML", async () => {
  const v = view({ changes: ["<img src=x onerror=alert(1)>"], enemy_name: "<b>Foe</b>" });
  v.levels[0].cards[1].title = "<script>bad()</script>";
  const { ctx, root } = load(ok(v));
  await ctx.ftOpen();
  const all = walk(root);
  assert.ok(all.every(n => !n.parsedHtml));
  assert.ok(all.some(n => n.textContent === "<script>bad()</script>"));
  assert.ok(all.some(n => n.textContent === "<img src=x onerror=alert(1)>"));
  assert.doesNotMatch(src, /innerHTML|outerHTML|insertAdjacentHTML|document\.write|\beval\(|new Function/);
});

test("feat: read only: the page offers no control that edits", async () => {
  const { ctx, root } = load(ok(view()));
  await ctx.ftApplyHash(new URLSearchParams("level=fight&card=rest"));
  const kinds = walk(root).map(n => n.tagName);
  assert.ok(!kinds.includes("INPUT") && !kinds.includes("SELECT") && !kinds.includes("TEXTAREA"));
  const words = walk(root).filter(n => n.tagName === "BUTTON").map(n => n.textContent);
  for (const w of words) assert.doesNotMatch(w, /Save|Try|Remove|Undo|Add/);
});
