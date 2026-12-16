import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const skinPath = path.resolve(here, "..", "skin.js");

function loadSkin(extra) {
  const sandbox = {
    console,
    Math,
    Number,
    String,
    Array,
    Object,
    Promise,
    Error,
    JSON,
    Float64Array,
    Uint8ClampedArray,
    ...(extra || {})
  };
  vm.createContext(sandbox);
  vm.runInContext(fs.readFileSync(skinPath, "utf8"), sandbox, { filename: "skin.js" });
  sandbox.SK = vm.runInContext("SK", sandbox);
  return sandbox;
}

const RUST = [
  [305, 1.2, 0.04, [
    [[0, 0, 0], [0, 0, 0]],
    [[255, 255, 255], [255, 249, 255]],
    [[128, 128, 128], [131, 125, 140]],
    [[180, 150, 90], [173, 132, 219]],
    [[170, 40, 40], [126, 39, 192]],
    [[40, 90, 200], [132, 33, 203]],
    [[20, 160, 70], [167, 83, 241]],
    [[255, 200, 0], [246, 158, 255]],
    [[90, 60, 40], [78, 56, 101]]
  ]],
  [0, 2, 0.1, [
    [[0, 0, 0], [0, 0, 0]],
    [[255, 255, 255], [255, 227, 252]],
    [[128, 128, 128], [159, 113, 127]],
    [[180, 150, 90], [255, 61, 148]],
    [[170, 40, 40], [230, 0, 87]],
    [[40, 90, 200], [243, 0, 90]],
    [[20, 160, 70], [255, 0, 124]],
    [[255, 200, 0], [255, 0, 197]],
    [[90, 60, 40], [123, 15, 65]]
  ]],
  [120, 0.5, 0, [
    [[0, 0, 0], [0, 0, 0]],
    [[255, 255, 255], [255, 255, 255]],
    [[128, 128, 128], [128, 128, 128]],
    [[180, 150, 90], [151, 159, 129]],
    [[170, 40, 40], [90, 103, 45]],
    [[40, 90, 200], [93, 107, 43]],
    [[20, 160, 70], [127, 141, 81]],
    [[255, 200, 0], [200, 217, 152]],
    [[90, 60, 40], [66, 70, 54]]
  ]]
];

test("skTint gives the numbers the Rust shift functions give, within one step of rounding", () => {
  const ctx = loadSkin();
  let rows = 0;
  for (const [hue, gain, lift, cols] of RUST) {
    for (const [from, want] of cols) {
      const got = Array.from(ctx.skTint(from[0], from[1], from[2], hue, gain, lift));
      for (let i = 0; i < 3; i++) {
        assert.ok(Math.abs(got[i] - want[i]) <= 1, `${hue} ${gain} ${lift} ${from}: got ${got}, Rust ${want}`);
      }
      rows++;
    }
  }
  assert.equal(rows, 27);
});

test("black stays black, white and grey keep their lightness, and with no strength or lift a colour turns grey", () => {
  const ctx = loadSkin();
  assert.deepEqual(Array.from(ctx.skTint(0, 0, 0, 305, 3, 0.3)), [0, 0, 0]);
  const flat = Array.from(ctx.skTint(40, 90, 200, 10, 0, 0));
  assert.ok(Math.max(...flat) - Math.min(...flat) <= 1, String(flat));
  const grey = Array.from(ctx.skTint(128, 128, 128, 120, 0.5, 0));
  assert.deepEqual(grey, [128, 128, 128]);
});

test("skRepaint keeps alpha and paints every pixel the way skTint does", () => {
  const ctx = loadSkin();
  const data = new Uint8ClampedArray([180, 150, 90, 17, 0, 0, 0, 255, 255, 255, 255, 0]);
  const out = ctx.skRepaint({ w: 3, h: 1, data }, 305, 1.2, 0.04);
  assert.equal(out.length, 12);
  assert.deepEqual([out[3], out[7], out[11]], [17, 255, 0]);
  assert.deepEqual(Array.from(out.slice(0, 3)), Array.from(ctx.skTint(180, 150, 90, 305, 1.2, 0.04)));
});

test("the drag copy is at most 512 pixels on its longer side and keeps the shape", () => {
  const ctx = loadSkin();
  assert.equal(ctx.SK.limit, 512);
  for (const [w, h] of [[1024, 1024], [1152, 1152], [1536, 768], [768, 1536], [300, 200], [512, 512], [4000, 2000]]) {
    const f = ctx.skFit(w, h, ctx.SK.limit);
    assert.ok(Math.max(f.w, f.h) <= 512, `${w}x${h} -> ${f.w}x${f.h}`);
    assert.ok(f.w >= 1 && f.h >= 1);
    if (Math.max(w, h) <= 512) assert.deepEqual([f.w, f.h], [w, h]);
    else assert.ok(Math.abs(f.w / f.h - w / h) < 0.05 + 1 / Math.min(f.w, f.h), `${w}x${h} -> ${f.w}x${f.h}`);
  }
  assert.deepEqual(JSON.parse(JSON.stringify(ctx.skFit(1152, 1152, 512))), { w: 512, h: 512, scale: 512 / 1152 });
});

test("dragging repaints once per animation frame on the small copy, and release paints full size", () => {
  const frames = [];
  const cancelled = [];
  const ctx = loadSkin({
    requestAnimationFrame: fn => { frames.push(fn); return frames.length; },
    cancelAnimationFrame: id => cancelled.push(id)
  });
  const shown = [];
  ctx.skShow = (id, w, h) => shown.push([id, w, h]);
  const px = (w, h) => ({ w, h, data: new Uint8ClampedArray(w * h * 4) });
  ctx.SK.src = px(8, 8);
  ctx.SK.small = px(4, 4);
  ctx.skSetValue("hue", 10, false, null);
  ctx.skSetValue("hue", 20, false, null);
  ctx.skSetValue("gain", 2, false, null);
  assert.equal(frames.length, 1);
  assert.equal(shown.length, 0);
  frames[0]();
  assert.deepEqual(shown, [["sk-after", 4, 4]]);
  ctx.skSetValue("lift", 0.1, false, null);
  assert.equal(frames.length, 2);
  ctx.skSetValue("lift", 0.2, true, null);
  assert.deepEqual(cancelled, [2]);
  assert.deepEqual(shown[shown.length - 1], ["sk-after", 8, 8]);
  assert.equal(ctx.SK.hue, 20);
  assert.equal(ctx.SK.gain, 2);
  assert.equal(ctx.SK.lift, 0.2);
});

test("slider values stay inside their ranges and start where the card says", () => {
  const ctx = loadSkin();
  assert.deepEqual([ctx.SK.hue, ctx.SK.gain, ctx.SK.lift], [305, 1.2, 0.04]);
  assert.equal(ctx.skClamp("hue", 400), 360);
  assert.equal(ctx.skClamp("hue", -3), 0);
  assert.equal(ctx.skClamp("gain", 9), 3);
  assert.equal(ctx.skClamp("lift", 0.5), 0.3);
  assert.equal(ctx.skClamp("lift", "abc"), 0);
});

test("Copy numbers gives three Rust constants, one a line", () => {
  const ctx = loadSkin();
  assert.equal(
    ctx.skCopyText(305, 1.2, 0.04),
    "pub const TINT_HUE: f32 = 305.0;\npub const TINT_GAIN: f32 = 1.2;\npub const TINT_LIFT: f32 = 0.04;"
  );
  assert.equal(
    ctx.skCopyText(0, 3, 0.3),
    "pub const TINT_HUE: f32 = 0.0;\npub const TINT_GAIN: f32 = 3.0;\npub const TINT_LIFT: f32 = 0.3;"
  );
  assert.equal(ctx.skCopyText(12.5, 0.05, 0.01).split("\n")[1], "pub const TINT_GAIN: f32 = 0.05;");
});

function later() {
  let go = null;
  const p = new Promise(r => { go = r; });
  return { p, go };
}

test("a late list answer for an enemy that is no longer picked is dropped", async () => {
  const slow = later();
  const fast = later();
  const asked = [];
  const ctx = loadSkin({
    fetch: url => {
      asked.push(url);
      return url.includes("Enemy_A") ? slow.p : fast.p;
    }
  });
  const loaded = [];
  ctx.skLoadImage = name => { loaded.push(name); return Promise.reject(new Error("no picture in this test")); };
  const first = ctx.skPickKind("Enemy_A");
  const second = ctx.skPickKind("Enemy_B");
  fast.go({ ok: true, status: 200, json: async () => ({ skins: [{ name: "B_Alb", w: 4, h: 4 }] }) });
  await second;
  slow.go({ ok: true, status: 200, json: async () => ({ skins: [{ name: "A_Alb", w: 4, h: 4 }, { name: "A2_Alb", w: 4, h: 4 }] }) });
  assert.equal(await first, false);
  assert.equal(ctx.SK.kind, "Enemy_B");
  assert.deepEqual(ctx.SK.skins.map(s => s.name), ["B_Alb"]);
  assert.deepEqual(loaded, ["B_Alb"]);
  assert.equal(asked.length, 2);
});

test("a late picture for a skin that is no longer picked is dropped", async () => {
  const slow = later();
  const ctx = loadSkin();
  const shown = [];
  ctx.skShow = (id) => shown.push(id);
  ctx.skGrab = (im, w, h) => ({ w, h, data: new Uint8ClampedArray(w * h * 4) });
  ctx.skLoadImage = name => (name === "One_Alb" ? slow.p : Promise.resolve({ naturalWidth: 4, naturalHeight: 4 }));
  const first = ctx.skPick("One_Alb");
  const second = ctx.skPick("Two_Alb");
  assert.equal(await second, true);
  slow.go({ naturalWidth: 2, naturalHeight: 2 });
  assert.equal(await first, false);
  assert.equal(ctx.SK.skin, "Two_Alb");
  assert.equal(ctx.SK.src.w, 4);
  assert.deepEqual(shown, ["sk-before", "sk-after"]);
});

test("an enemy with no skin says so, and an error answer is shown as its sentence", async () => {
  const ctx = loadSkin({
    fetch: async url => (url.includes("Enemy_None")
      ? { ok: true, status: 200, json: async () => ({ skins: [] }) }
      : { ok: false, status: 404, json: async () => ({ error: "the game has no model file Model/X.bfres.zs" }) })
  });
  assert.equal(await ctx.skPickKind("Enemy_None"), true);
  assert.match(ctx.SK.note, /no skin/);
  assert.equal(await ctx.skPickKind("Enemy_Gone"), false);
  assert.equal(ctx.SK.note, "the game has no model file Model/X.bfres.zs");
});

test("skin.js is plain DOM: no innerHTML, no eval, no comments, and it is wired into the page", () => {
  const src = fs.readFileSync(skinPath, "utf8");
  for (const bad of ["innerHTML", "outerHTML", "insertAdjacentHTML", "document.write", "<!--", "/*"]) {
    assert.equal(src.includes(bad), false, bad);
  }
  assert.equal(/\beval\s*\(/.test(src), false);
  assert.equal(src.includes("//"), false);
  const html = fs.readFileSync(path.resolve(here, "..", "index.html"), "utf8");
  assert.ok(html.includes('<script src="skin.js"></script>'));
  for (const id of ["sk-card", "sk-filter", "sk-enemy", "sk-skin", "sk-before", "sk-after", "sk-hue", "sk-hue-n", "sk-gain", "sk-gain-n", "sk-lift", "sk-lift-n", "sk-original", "sk-copy", "sk-status"]) {
    assert.ok(html.includes(`id="${id}"`), id);
  }
  const card = html.indexOf('id="sk-card"');
  assert.ok(card > html.indexOf('id="panel-recolor"') && card < html.indexOf('id="rc-enemy-sel"'));
  const rs = fs.readFileSync(path.resolve(here, "..", "..", "src", "page.rs"), "utf8");
  assert.ok(rs.includes('("/skin.js"'));
});
