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
  const docListeners = {};
  const mkEl = (tag, id) => {
    const listeners = {};
    const node = {
      tagName: String(tag).toUpperCase(),
      children: [],
      parent: null,
      style: {},
      dataset: {},
      attributes: {},
      className: "",
      textContent: "",
      value: "",
      title: "",
      hidden: false,
      listeners,
      setAttribute(k, v) {
        node.attributes[k] = String(v);
        if (k === "id") { node.id = String(v); ids.set(node.id, node); }
      },
      addEventListener(type, fn) {
        (listeners[type] = listeners[type] || []).push(fn);
      },
      dispatch(type, ev) {
        const e = Object.assign({ target: node, stopPropagation() {}, preventDefault() {} }, ev || {});
        return (listeners[type] || []).map(fn => fn(e));
      },
      click() {
        return node.dispatch("click");
      },
      append(...kids) {
        for (const k of kids) {
          if (k === null || k === undefined) continue;
          if (typeof k === "object") k.parent = node;
          node.children.push(k);
        }
      },
      replaceChildren(...kids) {
        node.children = [];
        node.append(...kids);
      }
    };
    node.classList = {
      toggle(cls, on) {
        const set = new Set(node.className.split(/\s+/).filter(Boolean));
        if (on) set.add(cls); else set.delete(cls);
        node.className = [...set].join(" ");
      },
      add(cls) { node.classList.toggle(cls, true); },
      remove(cls) { node.classList.toggle(cls, false); },
      contains(cls) { return node.className.split(/\s+/).includes(cls); }
    };
    if (id) { node.id = id; ids.set(id, node); }
    return node;
  };
  const descendants = (root, tag, out) => {
    for (const c of root.children) {
      if (!c || typeof c !== "object" || !c.tagName) continue;
      if (c.tagName === tag) out.push(c);
      descendants(c, tag, out);
    }
    return out;
  };
  const doc = {
    body: { dataset: { tab: "map" } },
    createElement: tag => mkEl(tag),
    createTextNode: text => ({ nodeType: 3, textContent: String(text) }),
    getElementById: id => ids.get(id) || null,
    querySelectorAll(sel) {
      const m = /^#([\w-]+) (\w+)$/.exec(sel);
      const root = m ? ids.get(m[1]) : null;
      return root ? descendants(root, m[2].toUpperCase(), []) : [];
    },
    addEventListener(type, fn) {
      (docListeners[type] = docListeners[type] || []).push(fn);
    },
    dispatch(type, ev) {
      for (const fn of docListeners[type] || []) fn(ev || {});
    }
  };
  return { doc, mkEl, byId: id => doc.getElementById(id) };
}

function textOf(node) {
  if (typeof node === "string") return node;
  if (!node || typeof node !== "object") return "";
  if (node.nodeType === 3) return node.textContent;
  if (node.children && node.children.length) return node.children.map(textOf).join("");
  return node.textContent || "";
}

function subBar(dom, id, subs) {
  const bar = dom.mkEl("div", id);
  for (const s of subs) {
    const b = dom.mkEl("button");
    b.dataset.sub = s;
    bar.append(b);
  }
  return bar;
}

function loadShell(startHash, winExtra) {
  const dom = makeDom();
  for (const t of ["map", "data", "logic", "actor-mod", "romfs", "settings"]) {
    dom.mkEl("button", "tab-" + t);
    dom.mkEl("div", "panel-" + t);
  }
  for (const id of ["panel-files", "panel-graph", "panel-groups", "panel-flags", "panel-recolor", "sc-panel", "panel-scores", "dt-table", "dt-goalbar"]) dom.mkEl("div", id);
  const romfsBar = subBar(dom, "romfs-subtabs", ["files", "graph", "groups", "flags"]);
  const actorBar = subBar(dom, "actor-mod-subtabs", ["color", "scale"]);
  const bridge = { groups: [], kinds: [], openGroup(k) { bridge.groups.push(k); }, openKind(k) { bridge.kinds.push(k); } };
  const frame = dom.mkEl("iframe", "graph-frame");
  frame.contentWindow = { GraphBridge: bridge, location: { pathname: "/graph/logic-graphs.html" }, postMessage() {} };
  const calls = [];
  const studio = (name, params) => ({
    open(arg) { calls.push([name, "open", arg === undefined ? null : arg]); },
    applyHash(p) { calls.push([name, "applyHash", p.toString()]); },
    getHashParams: () => params.value
  });
  const params = { files: { value: "" }, groups: { value: "" }, flags: { value: "" }, color: { value: "" }, data: { value: "" } };
  const winListeners = {};
  const loc = { hash: startHash || "", pathname: "/", search: "" };
  const pushes = [];
  const history = {
    pushState(_s, _t, url) { loc.hash = url.startsWith("#") ? url : ""; pushes.push(url); },
    replaceState(_s, _t, url) { loc.hash = url.startsWith("#") ? url : ""; }
  };
  const win = Object.assign({
    innerWidth: 1280,
    location: loc,
    history,
    LONGSHOT_MOD: true,
    FilesStudio: studio("files", params.files),
    GroupsStudio: studio("groups", params.groups),
    FlagsStudio: studio("flags", params.flags),
    RecolorStudio: studio("color", params.color),
    DataStudio: studio("data", params.data),
    addEventListener(type, fn) { (winListeners[type] = winListeners[type] || []).push(fn); },
    dispatchEvent() {},
    dispatch(type, ev) { for (const fn of winListeners[type] || []) fn(ev || {}); }
  }, winExtra || {});
  const sandbox = { document: dom.doc, window: win, location: loc, history, URLSearchParams, setTimeout, Event: function Event(type) { this.type = type; } };
  vm.createContext(sandbox);
  vm.runInContext(read("shell.js"), sandbox, { filename: "shell.js" });
  dom.doc.dispatch("DOMContentLoaded");
  const go = hash => { loc.hash = hash; win.dispatch("hashchange"); };
  const shown = id => dom.byId(id).style.display === "flex";
  const subOn = (bar, sub) => bar.children.find(b => b.dataset.sub === sub).classList.contains("on");
  return { dom, win, loc, calls, params, pushes, frame, bridge, go, shown, romfsBar, actorBar, subOn, dt: win.DevTools };
}

test("index.html lays out Map, Data, Logic, Actor Modifier, RomFS, Settings with their sub-tabs", () => {
  const html = read("index.html");
  const tabs = html.slice(html.indexOf('<div id="tabs">'), html.indexOf('<div id="panel-map">'));
  const tabIds = [...tabs.matchAll(/<button id="tab-([a-z-]+)"[^>]*>([^<]+)</g)].map(m => [m[1], m[2]]);
  assert.deepEqual(tabIds, [["map", "Map"], ["data", "Data"], ["logic", "Logic"], ["actor-mod", "Actor Modifier"], ["romfs", "RomFS"], ["settings", "Settings"]]);
  const subs = id => {
    const m = new RegExp('<div id="' + id + '"[^>]*>(.*?)</div>').exec(html);
    assert.ok(m, id + " exists");
    return [...m[1].matchAll(/data-sub="([a-z_]+)">([^<]+)</g)].map(x => [x[1], x[2]]);
  };
  assert.deepEqual(subs("dt-subtabs"), [["kinds", "Enemy Kinds"], ["placements", "Enemy Placements"], ["gates", "Gates"], ["enemy_rando_difficulty", "Enemy Rando Difficulty"], ["score_manager", "Score Manager"]]);
  assert.deepEqual(subs("romfs-subtabs"), [["files", "Files"], ["graph", "Graph"], ["groups", "AiGroups"], ["flags", "Flags"]]);
  assert.match(html, /<button class="on" data-sub="files">Files</);
  assert.deepEqual(subs("actor-mod-subtabs"), [["color", "Color"], ["scale", "Scale"]]);
  const order = ['id="panel-romfs"', 'id="panel-files"', 'id="files-notice"', 'id="files-tree"', 'id="files-details"', 'id="panel-graph"', 'id="graph-frame"', 'id="panel-groups"', 'id="rg-table"', 'id="panel-flags"', 'id="fl-table"', 'id="panel-actor-mod"', 'id="sc-panel"', 'id="panel-recolor"', 'id="rc-params-grid"', 'id="panel-settings"'];
  const at = order.map(s => html.indexOf(s));
  assert.equal(at.includes(-1), false, "every RomFS and Actor Modifier container exists");
  assert.deepEqual(at, [...at].sort((a, b) => a - b), "containers nest in the expected order");
  for (const gone of ['id="tab-graph"', 'id="tab-flags"', 'id="tab-recolor"', "UI Manager", 'data-sub="ui_manager"']) {
    assert.equal(html.includes(gone), false, gone + " is gone");
  }
  assert.ok(html.includes('<script src="groups.js"></script>'));
  assert.ok(html.includes('<script src="files.js"></script>'));
});

test("shell.js, files.js, groups.js and index.html stay pure DOM with zero comments", () => {
  for (const name of ["shell.js", "files.js", "groups.js", "index.html"]) {
    const src = read(name);
    for (const bad of ["innerHTML", "outerHTML", "insertAdjacentHTML", "document.write", "<!--"]) {
      assert.equal(src.includes(bad), false, name + " must not contain " + bad);
    }
    assert.equal(/\beval\s*\(/.test(src), false, name + " must not call eval");
  }
  for (const name of ["shell.js", "files.js", "groups.js"]) {
    assert.equal(read(name).includes("//"), false, name + " must not contain line comments");
    assert.equal(read(name).includes("/*"), false, name + " must not contain block comments");
  }
  const style = /<style>([\s\S]*?)<\/style>/.exec(read("index.html"));
  assert.ok(style, "index.html has a style block");
  assert.equal(style[1].includes("/*"), false, "index.html CSS must not contain block comments");
});

test("parseHashTab maps new and legacy hashes onto the six top-level tabs", () => {
  const { dt } = loadShell("");
  const cases = {
    "#tab=romfs": "romfs", "#tab=romfs&sub=flags": "romfs", "#tab=graph&g=x": "romfs", "#tab=flags&q=x": "romfs",
    "#tab=data&sub=groups": "romfs", "#g=x": "romfs", "#logic-graphs?g=x": "romfs", "#enemy-tables?sub=groups": "romfs",
    "#tab=data": "data", "#tab=scores": "data", "#tab=data&sub=ui_manager": "data", "#tab=data&sub=score_manager": "data",
    "#tab=actor_mod": "actor_mod", "#tab=actor_mod&sub=scale": "actor_mod", "#tab=recolor&kind=Enemy_Beamos": "actor_mod",
    "#tab=logic": "logic", "#tab=settings": "settings", "#tab=map": "map", "": "map"
  };
  for (const [hash, tab] of Object.entries(cases)) assert.equal(dt.parseHashTab(hash), tab, hash);
});

test("feat: the RomFS tab opens on Files, and a files hash opens the tree at its path", () => {
  const s = loadShell("#tab=romfs");
  assert.equal(s.dt.currentTab() + "/" + s.dt.currentSub(), "romfs/files");
  assert.equal(s.shown("panel-romfs") && s.shown("panel-files"), true);
  assert.equal(s.shown("panel-graph") || s.shown("panel-groups") || s.shown("panel-flags"), false);
  assert.equal(s.subOn(s.romfsBar, "files") && !s.subOn(s.romfsBar, "graph"), true);
  assert.equal(s.frame.src, undefined, "the graph frame waits until Graph is opened");

  s.go("#tab=romfs&sub=files&path=Banc/Graveyard");
  assert.equal(s.dt.currentTab() + "/" + s.dt.currentSub(), "romfs/files");
  assert.deepEqual(s.calls.at(-1), ["files", "applyHash", "tab=romfs&sub=files&path=Banc%2FGraveyard"]);
  assert.equal(s.loc.hash, "#tab=romfs&sub=files&path=Banc/Graveyard");

  s.go("#tab=romfs&g=abc");
  assert.equal(s.dt.currentSub(), "graph", "an old graph link with no sub still opens Graph");

  s.go("#tab=romfs&sub=bogus");
  assert.equal(s.dt.currentSub(), "files");

  s.dt.openRomfs("files", "Banc");
  assert.equal(s.dt.currentSub(), "files");
  assert.deepEqual(s.calls.at(-1), ["files", "open", "Banc"]);
});

test("RomFS routes graph, groups and flags sub-tabs", () => {
  const s = loadShell("#tab=romfs&sub=graph");
  assert.equal(s.dt.currentTab(), "romfs");
  assert.equal(s.dt.currentSub(), "graph");
  assert.equal(s.dom.doc.body.dataset.tab, "romfs");
  assert.equal(s.dom.byId("tab-romfs").classList.contains("on"), true);
  assert.equal(s.shown("panel-romfs") && s.shown("panel-graph"), true);
  assert.equal(s.shown("panel-files") || s.shown("panel-groups") || s.shown("panel-flags") || s.shown("panel-map"), false);
  assert.equal(s.subOn(s.romfsBar, "graph"), true);
  assert.equal(s.frame.src, "/graph/logic-graphs.html");

  s.go("#tab=romfs&sub=groups&scope=enemies&q=Deku");
  assert.equal(s.dt.currentSub(), "groups");
  assert.equal(s.shown("panel-groups"), true);
  assert.equal(s.shown("panel-graph") || s.shown("panel-flags") || s.shown("panel-files"), false);
  assert.equal(s.subOn(s.romfsBar, "groups") && !s.subOn(s.romfsBar, "graph"), true);
  assert.deepEqual(s.calls.at(-1), ["groups", "applyHash", "tab=romfs&sub=groups&scope=enemies&q=Deku"]);
  assert.equal(s.loc.hash, "#tab=romfs&sub=groups&scope=enemies&q=Deku");

  s.go("#tab=romfs&sub=flags&q=Boss");
  assert.equal(s.dt.currentSub(), "flags");
  assert.equal(s.shown("panel-flags"), true);
  assert.equal(s.shown("panel-graph") || s.shown("panel-groups"), false);
  assert.deepEqual(s.calls.at(-1), ["flags", "applyHash", "tab=romfs&sub=flags&q=Boss"]);

  s.go("#tab=romfs&sub=graph&g=abc");
  assert.equal(s.dt.currentSub(), "graph");
  assert.equal(s.shown("panel-graph"), true);

  s.win.dispatch("message", { source: s.frame.contentWindow, data: { t: "ootrr-table", v: 1, op: "state", s: "g=abc&n=2", push: false } });
  assert.equal(s.loc.hash, "#tab=romfs&sub=graph&g=abc&n=2");
});

test("RomFS and Actor Modifier tab and sub-tab clicks push explicit sub hashes", () => {
  const s = loadShell("");
  s.params.files.value = "path=Banc";
  s.dom.byId("tab-romfs").click();
  assert.deepEqual(s.calls.at(-1), ["files", "open", null]);
  assert.equal(s.loc.hash, "#tab=romfs&sub=files&path=Banc");
  s.romfsBar.children[1].click();
  assert.equal(s.loc.hash, "#tab=romfs&sub=graph");
  s.params.groups.value = "scope=gates";
  s.romfsBar.children[2].click();
  assert.deepEqual(s.calls.at(-1), ["groups", "open", null]);
  assert.equal(s.loc.hash, "#tab=romfs&sub=groups&scope=gates");
  s.params.flags.value = "q=Boss";
  s.romfsBar.children[3].click();
  assert.deepEqual(s.calls.at(-1), ["flags", "open", null]);
  assert.equal(s.loc.hash, "#tab=romfs&sub=flags&q=Boss");
  s.dom.byId("tab-data").click();
  s.dom.byId("tab-romfs").click();
  assert.equal(s.dt.currentSub(), "flags", "RomFS remembers its last sub-tab");

  s.dom.byId("tab-actor-mod").click();
  assert.equal(s.dt.currentTab(), "actor_mod");
  assert.equal(s.loc.hash, "#tab=actor_mod&sub=color");
  assert.deepEqual(s.calls.at(-1), ["color", "open", null]);
  assert.equal(s.shown("panel-actor-mod") && s.shown("panel-recolor"), true);
  assert.equal(s.shown("sc-panel") || s.shown("panel-romfs"), false);
  s.actorBar.children[1].click();
  assert.equal(s.loc.hash, "#tab=actor_mod&sub=scale");
  assert.equal(s.shown("sc-panel"), true);
  assert.equal(s.shown("panel-recolor"), false);
  assert.equal(s.subOn(s.actorBar, "scale") && !s.subOn(s.actorBar, "color"), true);
  assert.deepEqual(s.pushes.slice(-2), ["#tab=actor_mod&sub=color", "#tab=actor_mod&sub=scale"]);
});

test("Actor Modifier routes color and scale, defaults to color, and stays open without LONGSHOT_MOD", () => {
  const scaleCalls = [];
  const s = loadShell("#tab=actor_mod");
  assert.equal(s.dt.currentTab(), "actor_mod");
  assert.equal(s.dt.currentSub(), "color");
  assert.equal(s.dom.byId("tab-actor-mod").classList.contains("on"), true);
  assert.deepEqual(s.calls.at(-1), ["color", "applyHash", "tab=actor_mod"]);

  s.go("#tab=actor_mod&sub=scale");
  assert.equal(s.dt.currentSub(), "scale");
  assert.equal(s.shown("sc-panel"), true);
  assert.equal(s.shown("panel-recolor"), false);

  s.go("#tab=actor_mod&sub=color&kind=Enemy_Beamos");
  assert.equal(s.dt.currentSub(), "color");
  assert.deepEqual(s.calls.at(-1), ["color", "applyHash", "tab=actor_mod&sub=color&kind=Enemy_Beamos"]);

  s.dt.switchTab("map");
  s.params.color.value = "kind=Enemy_Keese";
  s.dt.openRecolor("Enemy_Keese");
  assert.deepEqual(JSON.parse(JSON.stringify(s.calls.at(-1))), ["color", "open", { kind: "Enemy_Keese" }]);
  s.dt.syncHash(false);
  assert.equal(s.loc.hash, "#tab=actor_mod&sub=color&kind=Enemy_Keese");
  s.dt.openActorMod("scale");
  assert.equal(s.loc.hash, "#tab=actor_mod&sub=scale");

  const off = loadShell("", { LONGSHOT_MOD: false, ScaleStudio: { open(arg) { scaleCalls.push(arg === undefined ? null : arg); }, getHashParams: () => "kind=Enemy_Keese" } });
  off.dt.switchTab("actor_mod");
  assert.equal(off.dt.currentTab(), "actor_mod");
  assert.equal(off.shown("panel-actor-mod"), true);
  off.dt.openActorMod("scale");
  assert.equal(off.dt.currentTab() + "/" + off.dt.currentSub(), "actor_mod/scale");
  assert.equal(off.shown("sc-panel"), true);
  assert.equal(off.loc.hash, "#tab=actor_mod&sub=scale&kind=Enemy_Keese");
  off.dt.openScale("Enemy_Keese");
  assert.deepEqual(JSON.parse(JSON.stringify(scaleCalls)), [null, { kind: "Enemy_Keese" }]);
  off.dt.openRecolor("Enemy_Keese");
  assert.equal(off.dt.currentTab() + "/" + off.dt.currentSub(), "actor_mod/color");
});

test("every legacy hash redirects to its new tab and sub-tab", () => {
  const s = loadShell("#tab=graph&g=abc&n=2");
  assert.equal(s.loc.hash, "#tab=romfs&sub=graph&g=abc&n=2");
  assert.equal(s.dt.currentTab() + "/" + s.dt.currentSub(), "romfs/graph");

  s.go("#tab=graph");
  assert.equal(s.loc.hash, "#tab=romfs&sub=graph");

  s.go("#tab=flags&q=Boss&flag=IsDead");
  assert.equal(s.loc.hash, "#tab=romfs&sub=flags&q=Boss&flag=IsDead");
  assert.equal(s.dt.currentTab() + "/" + s.dt.currentSub(), "romfs/flags");
  assert.equal(s.shown("panel-flags"), true);
  assert.deepEqual(s.calls.at(-1), ["flags", "applyHash", "tab=flags&q=Boss&flag=IsDead"]);

  s.go("#tab=flags");
  assert.equal(s.loc.hash, "#tab=romfs&sub=flags");

  s.go("#tab=data&sub=groups&scope=gates&q=Deku");
  assert.equal(s.loc.hash, "#tab=romfs&sub=groups&scope=gates&q=Deku");
  assert.equal(s.dt.currentTab() + "/" + s.dt.currentSub(), "romfs/groups");
  assert.equal(s.shown("panel-groups"), true);
  assert.equal(s.shown("panel-data"), false);
  assert.deepEqual(s.calls.at(-1), ["groups", "applyHash", "tab=data&sub=groups&scope=gates&q=Deku"]);

  s.go("#tab=data&sub=groups");
  assert.equal(s.loc.hash, "#tab=romfs&sub=groups");

  s.go("#tab=scores");
  assert.equal(s.loc.hash, "#tab=data&sub=score_manager");
  assert.equal(s.dt.currentTab(), "data");
  assert.equal(s.dt.currentSub(), "");
  assert.equal(s.shown("panel-data"), true);
  assert.equal(s.shown("panel-romfs"), false);
  assert.deepEqual(s.calls.at(-1), ["data", "applyHash", "sub=score_manager"]);

  s.go("#tab=map");
  s.go("#tab=data&sub=ui_manager");
  assert.equal(s.loc.hash, "#tab=data&sub=score_manager");
  assert.equal(s.dt.currentTab(), "data");
  assert.deepEqual(s.calls.at(-1), ["data", "applyHash", "sub=score_manager"]);

  s.go("#tab=recolor&kind=Enemy_Beamos");
  assert.equal(s.loc.hash, "#tab=actor_mod&sub=color&kind=Enemy_Beamos");
  assert.equal(s.dt.currentTab() + "/" + s.dt.currentSub(), "actor_mod/color");
  assert.equal(s.shown("panel-recolor"), true);
  assert.deepEqual(s.calls.at(-1), ["color", "applyHash", "tab=recolor&kind=Enemy_Beamos"]);

  s.go("#tab=recolor");
  assert.equal(s.loc.hash, "#tab=actor_mod&sub=color");

  for (const [legacy, want] of [["graph", "romfs/graph"], ["flags", "romfs/flags"], ["recolor", "actor_mod/color"]]) {
    s.dt.switchTab("map");
    s.dt.switchTab(legacy);
    assert.equal(s.dt.currentTab() + "/" + s.dt.currentSub(), want, "switchTab(" + legacy + ")");
  }
});

test("DevTools.openGraph, openGraphKind, openFlag, openRomfs, openData and openScores land on the new tabs", () => {
  const s = loadShell("");
  s.dt.openGraph("map:Deku:1", {});
  assert.equal(s.dt.currentTab() + "/" + s.dt.currentSub(), "romfs/graph");
  assert.equal(s.loc.hash, "#tab=romfs&sub=graph");
  assert.equal(s.shown("panel-romfs") && s.shown("panel-graph"), true);
  assert.equal(s.frame.src, "/graph/logic-graphs.html");
  s.frame.dispatch("load");
  assert.deepEqual(s.bridge.groups, ["map:Deku:1"]);

  s.dt.switchTab("map");
  s.dt.openGraphKind("Enemy_Keese");
  assert.equal(s.dt.currentTab() + "/" + s.dt.currentSub(), "romfs/graph");
  assert.deepEqual(s.bridge.kinds, ["Enemy_Keese"]);

  s.dt.openFlag("IsDead");
  assert.equal(s.dt.currentTab() + "/" + s.dt.currentSub(), "romfs/flags");
  assert.deepEqual(s.calls.at(-1), ["flags", "open", "IsDead"]);

  s.dt.openGraph("map:Forest:2", {});
  assert.equal(s.dt.currentSub(), "graph", "openGraph leaves the Flags sub-tab");
  assert.deepEqual(s.bridge.groups, ["map:Deku:1", "map:Forest:2"]);

  s.dt.openData("groups", "Deku");
  assert.equal(s.dt.currentTab() + "/" + s.dt.currentSub(), "romfs/groups");
  assert.deepEqual(s.calls.at(-1), ["groups", "open", "Deku"]);
  s.dt.openRomfs("groups", "Forest");
  assert.deepEqual(s.calls.at(-1), ["groups", "open", "Forest"]);
  s.dt.openRomfs("flags", "Boss");
  assert.deepEqual(s.calls.at(-1), ["flags", "open", "Boss"]);

  s.dt.openData("ui_manager");
  assert.equal(s.dt.currentTab(), "data");
  assert.equal(s.loc.hash, "#tab=data&sub=score_manager");
  assert.deepEqual(s.calls.at(-1), ["data", "open", "score_manager"]);
  s.dt.switchTab("map");
  s.dt.openScores();
  assert.equal(s.loc.hash, "#tab=data&sub=score_manager");
  assert.deepEqual(s.calls.at(-1), ["data", "open", "score_manager"]);
  s.dt.switchTab("map");
  s.dt.switchTab("scores");
  assert.equal(s.loc.hash, "#tab=data&sub=score_manager");
});

function loadGroups() {
  const dom = makeDom();
  const ui = {};
  for (const [key, tag] of [["q", "input"], ["map", "select"], ["clear", "button"], ["status", "span"], ["sources", "span"], ["help-btn", "button"], ["help", "div"], ["chips", "div"], ["table", "div"]]) {
    ui[key] = dom.mkEl(tag, "rg-" + key);
  }
  const state = { tab: "romfs", sub: "groups", syncs: [], graphs: [], fetches: 0 };
  const win = {
    DevTools: {
      currentTab: () => state.tab,
      currentSub: () => state.sub,
      syncHash: push => state.syncs.push(!!push),
      openGraph: key => state.graphs.push(key)
    }
  };
  const payload = {
    sources: { mod: "testmod" },
    groups: [
      { map: "Deku", stem: "Room1Logic", enemies: "Deku Baba", actors: 4, in_gates: true, has_enemies: true, graph_key: "map:Deku:1" },
      { map: "Forest", stem: "EmptyGroup", enemies: "", actors: 2, in_gates: false, has_enemies: false, graph_key: "map:Forest:2" }
    ]
  };
  const sandbox = {
    document: dom.doc,
    window: win,
    URLSearchParams,
    fetch: async url => {
      assert.equal(url, "/api/tables/summary");
      state.fetches++;
      return { ok: true, status: 200, json: async () => payload };
    }
  };
  vm.createContext(sandbox);
  vm.runInContext(read("groups.js"), sandbox, { filename: "groups.js" });
  dom.doc.dispatch("DOMContentLoaded");
  return { dom, ui, state, studio: win.GroupsStudio };
}

test("groups.js renders the AiGroups table in the RomFS pane with scope, search, sort and hash state", async () => {
  const g = loadGroups();
  await Promise.all([g.studio.open(), g.studio.open()]);
  assert.equal(g.state.fetches, 1, "concurrent opens share one fetch");
  assert.equal(g.ui.status.textContent, "2 AiGroups");
  assert.match(textOf(g.ui.chips), /All \(2\).*Has Enemies \(1\).*In Gates \(1\)/);
  assert.match(textOf(g.ui.table), /Map.*Logic Module.*Enemies.*Actors.*In Gates.*Open in.*Room1Logic.*EmptyGroup/);
  assert.match(textOf(g.ui.sources), /romfs live.*mod: testmod/);
  assert.equal(g.studio.getHashParams(), "");

  await g.studio.applyHash(new URLSearchParams("tab=romfs&sub=groups&scope=enemies"));
  assert.equal(g.ui.status.textContent, "1 AiGroup");
  assert.equal(g.studio.getHashParams(), "scope=enemies");
  await g.studio.applyHash(new URLSearchParams("scope=in_gates&sort=actors&asc=0"));
  assert.equal(g.studio.getHashParams(), "scope=gates&sort=actors&asc=0");
  await g.studio.applyHash(new URLSearchParams("goal=bogus"));
  assert.equal(g.ui.status.textContent, "2 AiGroups");

  await g.studio.open("forest");
  assert.equal(g.ui.q.value, "forest");
  assert.equal(g.ui.status.textContent, "1 AiGroup");
  assert.equal(g.studio.getHashParams(), "q=forest");
  assert.doesNotMatch(textOf(g.ui.table), /Room1Logic/);

  g.ui.clear.click();
  assert.equal(g.ui.status.textContent, "2 AiGroups");
  const chips = g.ui.chips.children.filter(c => c.tagName === "BUTTON");
  chips[2].click();
  assert.equal(g.ui.status.textContent, "1 AiGroup");
  assert.equal(g.studio.getHashParams(), "scope=gates");
  assert.equal(g.state.syncs.at(-1), true);

  const firstRow = g.ui.table.children[0].children[1].children[0];
  const acts = firstRow.children.at(-1).children[0];
  assert.equal(acts.children[0].textContent, "Graph");
  acts.children[0].click();
  assert.deepEqual(g.state.graphs, ["map:Deku:1"]);

  g.ui["help-btn"].click();
  assert.equal(g.ui.help.hidden, false);
  assert.match(textOf(g.ui.help), /Reads from:.*AiGroups.*gates\.json.*Writes to: Read-only/);
  g.dom.doc.dispatch("keydown", { key: "Escape" });
  assert.equal(g.ui.help.hidden, true);

  await g.studio.reload();
  assert.equal(g.state.fetches, 2);
  g.state.sub = "flags";
  const syncsBefore = g.state.syncs.length;
  await g.studio.reload();
  await g.studio.open();
  assert.equal(g.state.fetches, 3, "an inactive reload defers the fetch to the next open");
  assert.equal(g.state.syncs.length, syncsBefore, "hash sync stays off while another sub-tab is active");
});

function loadFiles(api) {
  const dom = makeDom();
  const ui = {};
  for (const [key, tag] of [["q", "input"], ["status", "span"], ["notice", "div"], ["hits", "div"], ["tree", "div"], ["details", "div"]]) {
    ui[key] = dom.mkEl(tag, "files-" + key);
  }
  ui.notice.hidden = true;
  ui.hits.hidden = true;
  const state = { syncs: [], urls: [], typed: null, scrolled: [] };
  const mkEl = dom.doc.createElement;
  dom.doc.createElement = tag => {
    const e = mkEl(tag);
    e.scrollIntoView = () => state.scrolled.push(e.attributes["data-path"]);
    return e;
  };
  const win = { DevTools: { currentTab: () => "romfs", currentSub: () => "files", syncHash: push => state.syncs.push(!!push) } };
  const sandbox = {
    document: dom.doc,
    window: win,
    location: state.loc = { hash: "" },
    URLSearchParams,
    encodeURIComponent,
    setTimeout: fn => { state.typed = fn(); return 1; },
    clearTimeout() {},
    fetch: async url => {
      state.urls.push(url);
      const u = new URL(url, "http://x");
      const [status, body] = api(u.pathname, u.searchParams);
      return { ok: status === 200, status, json: async () => body };
    }
  };
  vm.createContext(sandbox);
  vm.runInContext(read("files.js"), sandbox, { filename: "files.js" });
  dom.doc.dispatch("DOMContentLoaded");
  const rows = () => dom.byId("files-tree").children;
  const row = p => rows().find(r => r.attributes["data-path"] === p);
  const click = node => Promise.all(node.click());
  return { dom, ui, state, studio: win.FilesStudio, rows, row, click };
}

function fakeRomfs(path, q) {
  const folder = (p, count, description, unchecked) => ({ path: p, real_name: p.split("/").pop(), readable: p.split("/").pop(), kind: "folder", size: null, count, description, unchecked });
  const file = p => ({ path: p, real_name: p.split("/").pop(), readable: "Readable " + p.split("/").pop(), kind: "file", size: 5, count: null, description: null, unchecked: false });
  if (path === "/api/romfs/layout") return [200, { error: "romfs-layout.json: json: expected a value" }];
  if (path === "/api/romfs/search") {
    return [200, { hits: q.get("q") === "grave" ? [{ path: "Banc/Graveyard/G_Child_Static.bcett.byml.zs", readable: "Graveyard (child, static)" }] : [], more: false }];
  }
  const p = q.get("path"), from = Number(q.get("from") || 0);
  if (p === "") return [200, { nodes: [folder("Banc", 502, "Maps and their actors.", false), folder("Pack", 9, "Not checked: actor packs.", true)], total: 2, from: 0 }];
  if (p === "Banc" && from === 0) return [200, { nodes: Array.from({ length: 500 }, (_, i) => file("Banc/a" + String(i).padStart(3, "0") + ".bin")), total: 501, from: 0 }];
  if (p === "Banc" && from === 500) return [200, { nodes: [folder("Banc/Graveyard", 1, null, false)], total: 501, from: 500 }];
  if (p === "Banc/Graveyard") return [200, { nodes: [file("Banc/Graveyard/G_Child_Static.bcett.byml.zs")], total: 1, from: 0 }];
  return [404, { error: "the game has no folder or archive " + p }];
}

test("feat: Files shows each folder with its count and description, greys unchecked ones, and names a bad layout file", async () => {
  const f = loadFiles(fakeRomfs);
  await f.studio.open();
  assert.deepEqual(f.rows().map(r => r.attributes["data-path"]), ["Banc", "Pack"]);
  assert.match(textOf(f.row("Banc")), /Banc.*502.*Maps and their actors\./);
  assert.equal(f.row("Banc").attributes.title, "Banc");
  assert.equal(f.row("Pack").classList.contains("fx-unchecked"), true);
  assert.equal(f.row("Banc").classList.contains("fx-unchecked"), false);
  assert.equal(f.ui.notice.hidden, false);
  assert.match(f.ui.notice.textContent, /romfs-layout\.json: json: expected a value/);
});

test("feat: a folder opens on click, 500 at a time, with its real path on hover", async () => {
  const f = loadFiles(fakeRomfs);
  await f.studio.open();
  await f.click(f.row("Banc"));
  assert.equal(f.rows().length, 2 + 500 + 1);
  assert.equal(f.row("Banc/a000.bin").attributes.title, "Banc/a000.bin");
  assert.equal(textOf(f.row("Banc/a000.bin")).includes("Readable a000.bin"), true);
  const more = f.rows().find(r => r.classList.contains("fx-more"));
  assert.match(more.textContent, /^Show 1 more/);
  assert.equal(f.studio.getHashParams(), "path=Banc");
  assert.equal(f.state.syncs.at(-1), true);
  await f.click(more);
  assert.ok(f.row("Banc/Graveyard"));
  assert.equal(f.rows().some(r => r.classList.contains("fx-more")), false);
  assert.ok(f.state.urls.includes("/api/romfs/list?path=Banc&from=500"));
  await f.click(f.row("Banc"));
  assert.deepEqual(f.rows().map(r => r.attributes["data-path"]), ["Banc", "Pack"], "a second click closes it");
});

test("feat: a search hit opens the tree down to the file and the hash keeps path and q", async () => {
  const f = loadFiles(fakeRomfs);
  await f.studio.open();
  f.ui.q.value = "grave";
  f.ui.q.dispatch("input");
  await f.state.typed;
  assert.equal(f.ui.hits.hidden, false);
  assert.match(textOf(f.ui.hits), /1 file.*Graveyard \(child, static\).*Banc\/Graveyard\/G_Child_Static\.bcett\.byml\.zs/);
  const hit = f.ui.hits.children.find(c => c.classList.contains("fx-hit"));
  await f.click(hit);
  const target = "Banc/Graveyard/G_Child_Static.bcett.byml.zs";
  assert.ok(f.row(target), "every parent folder was opened");
  assert.equal(f.row(target).classList.contains("on"), true);
  assert.deepEqual(f.state.scrolled, [target], "the opened file is scrolled into view");
  assert.equal(f.studio.getHashParams(), "path=" + target + "&q=grave");
  f.ui.q.value = "g";
  f.ui.q.dispatch("input");
  await f.state.typed;
  assert.equal(f.ui.hits.hidden, true);
});

test("feat: a files hash opens the tree at its path, and a refused list shows its reason", async () => {
  const f = loadFiles(fakeRomfs);
  await f.studio.applyHash(new URLSearchParams("tab=romfs&sub=files&path=Banc/Graveyard&q=grave"));
  assert.ok(f.row("Banc/Graveyard/G_Child_Static.bcett.byml.zs"), "the folder in the hash is open");
  assert.equal(f.row("Banc/Graveyard").classList.contains("on"), true);
  assert.equal(f.ui.q.value, "grave");
  assert.equal(f.ui.hits.hidden, false);

  const gone = loadFiles((p, q) => (p === "/api/romfs/list" ? [409, { error: "no game folder is open" }] : fakeRomfs(p, q)));
  await gone.studio.open();
  assert.match(textOf(gone.dom.byId("files-tree")), /no game folder is open/);
});

const settle = async () => { for (let i = 0; i < 6; i++) await new Promise(r => setImmediate(r)); };
const kids = (node, tag) => node.children.filter(c => c && c.tagName === tag);
const findAll = (node, pred, out = []) => {
  for (const c of (node && node.children) || []) {
    if (!c || typeof c !== "object" || !c.tagName) continue;
    if (pred(c)) out.push(c);
    findAll(c, pred, out);
  }
  return out;
};
const MAP = "Banc/Graveyard/G_Child_Static.bcett.byml.zs";
const PACK = "Tek.pack.zs";

function fakeDetails(path, q) {
  if (path !== "/api/romfs/file") {
    if (path === "/api/romfs/list" && q.get("path") === "") return [200, { nodes: [{ path: "Banc", readable: "Banc", kind: "folder", count: 1 }, { path: PACK, readable: "Red Tektite", kind: "archive", count: 2 }], total: 2, from: 0 }];
    if (path === "/api/romfs/list" && q.get("path") === PACK) return [200, { nodes: [{ path: PACK + "/AI", readable: "AI", kind: "folder", count: 1 }], total: 1, from: 0 }];
    if (path === "/api/romfs/list" && q.get("path") === PACK + "/AI") return [200, { nodes: [{ path: PACK + "/AI/x.ainb", readable: "x.ainb", kind: "member" }], total: 1, from: 0 }];
    return fakeRomfs(path, q);
  }
  const p = q.get("path");
  const base = { path: p, real_name: p.split("/").pop(), readable: "Readable " + p.split("/").pop(), description: null, source: null, edited_by: null, format: null, size: 8, unpacked: 8, dict: null, rst: null, viewers: [] };
  if (p === MAP) return [200, Object.assign(base, { kind: "file", readable: "Graveyard (child, static)", description: "Not checked: one map.", source: "slice/banc.rs", edited_by: "gates.rs", format: "BYML", size: 40, unpacked: 1234, dict: 3, rst: 4096,
    viewers: ["#map=G_Child", "#tab=romfs&sub=groups&map=G_Child", "#tab=data&sub=kinds&q=G"],
    preview: { kind: "byml", truncated: false, root: { Actors: [{ Gyaml: "Enemy_Tektite", Hash: 12, Phive: { Placement: { ID: 7 } } }], Version: 1 } } })];
  if (p === PACK) return [200, Object.assign(base, { kind: "archive", preview: { kind: "sarc", members: [{ name: "AI/x.ainb", size: 12 }, { name: "Component/y.bgyml", size: 3 }] } })];
  if (p === PACK + "/AI/x.ainb") return [200, Object.assign(base, { kind: "member", viewers: ["#tab=romfs&sub=graph&g=ai:Tek:AI/x.ainb"], preview: { kind: "graph", nodes: 9 } })];
  if (p === "Mals/USen.Product.110.sarc.zs/Npc.msbt") return [200, Object.assign(base, { kind: "member", preview: { kind: "msbt", labels: [{ label: "Hello", text: "Hi {0.3:ff}you" }, { label: "Bye", text: "See you" }] } })];
  if (p === "UI/Tex/Icon/Fish.bntx.zs") return [200, Object.assign(base, { kind: "file", preview: { kind: "image", name: "Fish", w: 8, h: 4, png: "iVBORw0KGgo" } })];
  if (p === "Phive/Shape/x.phsh.zs") return [200, Object.assign(base, { kind: "file", preview: { kind: "hex", bytes: Array.from({ length: 20 }, (_, i) => i.toString(16).padStart(2, "0")).join(""), note: "format: not an ainb 0x408" } })];
  if (p === "Banc") return [200, { kind: "folder", path: "Banc", real_name: "Banc", readable: "Banc", description: "Maps and their actors.", folders: ["Graveyard", "Kakariko"], examples: ["Banc/Graveyard/G_Child_Static.bcett.byml.zs"], count: 2 }];
  return [404, { error: "the game has no file or folder " + p }];
}

async function filesAt(path) {
  const f = loadFiles(fakeDetails);
  await f.studio.open(path);
  await settle();
  return f;
}

test("feat: a file's details panel shows its name, path, row facts, sizes, dictionary and size-table entry", async () => {
  const f = await filesAt(MAP);
  const d = f.ui.details;
  assert.equal(kids(d, "H3")[0].textContent, "Graveyard (child, static)");
  assert.equal(findAll(d, n => n.className === "fx-path")[0].textContent, MAP);
  const facts = Object.fromEntries(findAll(d, n => n.tagName === "TR").filter(r => r.children[0].tagName === "TH").map(r => [r.children[0].textContent, r.children[1].textContent]));
  assert.deepEqual(facts, { Description: "Not checked: one map.", Source: "slice/banc.rs", "Edited by": "gates.rs", Format: "BYML", Size: "40 bytes packed, 1,234 bytes unpacked", Dictionary: "3", "Size table": "4,096 bytes" });
  assert.equal(findAll(d, n => n.className === "fx-unchecked-text")[0].textContent, "Not checked: one map.");
  assert.equal(f.studio.getHashParams(), "path=" + MAP);
});

test("feat: a BYML preview renders as a tree folded below level 2", async () => {
  const f = await filesAt(MAP);
  const boxes = findAll(f.ui.details, n => n.tagName === "DETAILS");
  const opened = boxes.map(b => [textOf(b.children[0]), b.attributes.open === ""]);
  assert.deepEqual(opened, [["root {2}", true], ["Actors [1]", true], ["0 {3}", false], ["Phive {1}", false], ["Placement {1}", false]]);
  const leaves = findAll(f.ui.details, n => n.className === "fx-byml-leaf").map(textOf);
  assert.deepEqual(leaves, ['Gyaml: "Enemy_Tektite"', "Hash: 12", "ID: 7", "Version: 1"]);
});

test("feat: each viewer route is a button that sets the page hash", async () => {
  const f = await filesAt(MAP);
  const bs = findAll(f.ui.details, n => n.tagName === "BUTTON");
  assert.deepEqual(bs.map(b => [b.textContent, b.attributes.title]), [["Map: G_Child", "#map=G_Child"], ["AiGroups: G_Child", "#tab=romfs&sub=groups&map=G_Child"], ["Data: kinds", "#tab=data&sub=kinds&q=G"]]);
  bs[1].click();
  assert.equal(f.state.loc.hash, "#tab=romfs&sub=groups&map=G_Child");
});

test("feat: an archive lists its members, and a member row selects that member in the tree with its graph button", async () => {
  const f = await filesAt(PACK);
  const rows = findAll(f.ui.details, n => n.className === "fx-member");
  assert.deepEqual(rows.map(textOf), ["AI/x.ainb12 bytes", "Component/y.bgyml3 bytes"]);
  await f.click(rows[0]);
  await settle();
  const m = PACK + "/AI/x.ainb";
  assert.equal(f.row(m).classList.contains("on"), true);
  assert.equal(f.studio.getHashParams(), "path=" + m);
  assert.match(textOf(f.ui.details), /Nodes9/);
  const b = findAll(f.ui.details, n => n.tagName === "BUTTON");
  assert.deepEqual(b.map(x => x.textContent), ["Graph: AI graph"]);
  b[0].click();
  assert.equal(f.state.loc.hash, "#tab=romfs&sub=graph&g=ai:Tek:AI/x.ainb");
});

test("feat: a text file lists labels and text with a filter box", async () => {
  const f = await filesAt("Mals/USen.Product.110.sarc.zs/Npc.msbt");
  const body = findAll(f.ui.details, n => n.tagName === "TBODY")[0];
  assert.deepEqual(body.children.map(textOf), ["HelloHi {0.3:ff}you", "ByeSee you"]);
  const box = findAll(f.ui.details, n => n.className === "fx-filter")[0];
  box.value = "see";
  box.dispatch("input");
  assert.deepEqual(body.children.map(textOf), ["ByeSee you"]);
});

test("feat: a texture shows as a picture, and other files as 16-byte hex lines with the codec note", async () => {
  const i = await filesAt("UI/Tex/Icon/Fish.bntx.zs");
  const img = findAll(i.ui.details, n => n.tagName === "IMG")[0];
  assert.equal(img.attributes.src, "data:image/png;base64,iVBORw0KGgo");
  assert.match(textOf(i.ui.details), /Fish, 8 x 4/);
  const h = await filesAt("Phive/Shape/x.phsh.zs");
  const pre = findAll(h.ui.details, n => n.tagName === "PRE")[0];
  assert.equal(pre.textContent, "0000  00 01 02 03 04 05 06 07 08 09 0a 0b 0c 0d 0e 0f\n0010  10 11 12 13");
  assert.match(textOf(h.ui.details), /format: not an ainb 0x408/);
});

test("feat: a folder's panel shows its description, folder names and examples, and a missing path its reason", async () => {
  const f = await filesAt("Banc");
  assert.match(textOf(f.ui.details), /Maps and their actors\..*Files below2.*FoldersGraveyard, Kakariko.*ExamplesBanc\/Graveyard\/G_Child_Static/);
  const g = await filesAt("Nope/x.bin");
  assert.match(textOf(g.ui.details), /the game has no file or folder Nope\/x\.bin/);
});
