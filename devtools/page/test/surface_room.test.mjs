import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const pageDir = path.resolve(here, "..");
const read = name => fs.readFileSync(path.join(pageDir, name), "utf8");

function makeDom() {
  const ids = new Map();
  const mkEl = (tag, id) => {
    const node = {
      tagName: String(tag).toUpperCase(),
      children: [],
      style: {},
      className: "",
      textContent: "",
      addEventListener() {},
      append(...kids) {
        for (const k of kids) {
          if (k === null || k === undefined) continue;
          node.children.push(k);
          if (k && k.id) ids.set(k.id, k);
        }
      },
      replaceChildren(...kids) {
        node.children = [];
        node.append(...kids);
      },
      get lastChild() {
        return node.children.length ? {
          remove() { node.children.pop(); }
        } : null;
      }
    };
    if (id) { node.id = id; ids.set(id, node); }
    return node;
  };
  const doc = {
    createElement: tag => mkEl(tag),
    getElementById: id => ids.get(id) || null
  };
  mkEl("div", "card");
  return { doc, ids };
}

function loadSurfaceSandbox(rows, mapName, postImpl) {
  const appSrc = read("app.js");
  const start = appSrc.indexOf("function wallKind(");
  const end = appSrc.indexOf("const BIG = 160;");
  assert.ok(start > 0 && end > start, "surfaceCard slice must exist in app.js");
  const cardStart = appSrc.indexOf("function card(");
  const cardEnd = appSrc.indexOf("const GROUP_WORDS =");
  assert.ok(cardStart > 0 && cardEnd > cardStart, "card() slice must exist in app.js");
  const dom = makeDom();
  const S = { map: mapName ? { name: mapName } : null, rows, mode: "orbit", t: [0, 0, 0], d: 10, sel: -1, ground: null, check: "", stack: { list: [] } };
  const sandbox = {
    S,
    HOSTED: false,
    WALLS: { floor: ["Floor"], steep: ["Steep"], ceiling: ["Ceiling"], wall: ["Wall"], soft: ["Soft"], hidden: ["Hidden"], climb: ["Climb"], unknown: ["Unknown"], moves: ["Moving"] },
    window: { LONGSHOT_MOD: false },
    $: id => dom.doc.getElementById(id),
    el: (tag, props = {}, ...kids) => {
      const n = dom.doc.createElement(tag);
      Object.assign(n, props);
      if (props.id) dom.ids.set(props.id, n);
      n.append(...kids);
      return n;
    },
    copy: () => {},
    add: a => a,
    fwd: () => [0, 0, 1],
    changed: () => {},
    hideStackPop: () => {},
    post: postImpl,
    Math,
    Array,
    String
  };
  vm.createContext(sandbox);
  vm.runInContext(appSrc.slice(start, end) + "\n" + appSrc.slice(cardStart, cardEnd), sandbox, { filename: "app.js" });
  return { sandbox, dom, S };
}

test("bug: surfaceCard shows room 7 on Spirit Temple east ledge and ignores closer door seam actors", async () => {
  const rows = [
    { n: "Obj_SpiritTemple_SwitchShutter_A_01", p: [18.0, 129.15, -39.37], room: 20, tags: ["base"] },
    { n: "AirWallEnemy", p: [18.0, 131.15, -39.37], room: 20, tags: ["base"] },
    { n: "Obj_SpiritTemple_TorchStand", p: [18.1, 126.82, -50.38], room: 7, tags: ["base"] },
    { n: "Enemy_C_KnuckleWhite", p: [17.51, 129.22, -44.82], room: 20, tags: ["ootrr", "enemy"] }
  ];
  let asked = null;
  const { sandbox, dom, S } = loadSurfaceSandbox(rows, "SpiritTemple", async (url, body) => {
    asked = { url, body };
    return { rooms: [7] };
  });
  const at = [17.508, 129.216, -44.823];
  S.ground = at;
  sandbox.surfaceCard({ at, up: 1, fl: 1, surf: ["Stone:Heavy", "Land_SpiritTemple_ModuleFloor_B_01"] });
  const roomBox = dom.ids.get("surf-room");
  assert.ok(roomBox, "surf-room dd element rendered");
  assert.equal(roomBox.textContent, "7");
  await new Promise(r => setTimeout(r, 0));
  assert.deepEqual(JSON.parse(JSON.stringify(asked)), { url: "/api/enemies/room", body: { map: "SpiritTemple", points: [at] } });
  assert.equal(roomBox.textContent, "7");
});

test("feat: surfaceCard shows none when the map has no dungeon rooms", () => {
  const { sandbox, dom, S } = loadSurfaceSandbox([{ n: "Obj_Tree_A_01", p: [1, 2, 3], tags: ["base"] }], "KokiriForest_Child", async () => ({ rooms: [null] }));
  const at = [2, 2, 4];
  S.ground = at;
  sandbox.surfaceCard({ at, up: 1, fl: 1, surf: ["Grass", "Ground"] });
  assert.equal(dom.ids.get("surf-room").textContent, "none");
});
