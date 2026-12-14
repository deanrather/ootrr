// Tests for the seed log: starts dev.mjs on a spare port and uses the HTTP API
// the way the hosted page and the investigator script do, then checks pruning
// and the read key on the store directly. Needs Node 22.13+ (node:sqlite).
//   node seed-log/test.mjs

import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import { SeedStore, KEEP_DAYS, PER_MINUTE, normalizeId } from "./src/store.js";
import { route } from "./src/routes.js";

const PORT = 20000 + Math.floor(Math.random() * 20000);
const BASE = `http://127.0.0.1:${PORT}`;
const KEY = "test-key-123";
const server = spawn(process.execPath, [fileURLToPath(new URL("./dev.mjs", import.meta.url)), "--port", String(PORT), "--key", KEY], {
  stdio: ["ignore", "pipe", "inherit"],
});
await new Promise((resolve, reject) => {
  server.stdout.on("data", (d) => String(d).includes("http://") && resolve());
  server.on("exit", (c) => reject(new Error(`dev server exited ${c}`)));
});

const auth = { Authorization: `Bearer ${KEY}` };
async function api(path, opts = {}) {
  const r = await fetch(BASE + path, { ...opts, headers: { "Content-Type": "application/json", ...(opts.headers ?? {}) } });
  const t = await r.text();
  let body = t;
  try {
    body = JSON.parse(t);
  } catch {}
  return { status: r.status, body, type: r.headers.get("content-type") };
}
const post = (b) => api("/api/seeds", { method: "POST", body: JSON.stringify(b) });

const seedFile = (seed, format = "ootrr-seed") => JSON.stringify({ format, version: 1, generator: "ootrr-core 0.9.0", seed, settings: "OOTRR1-AAAA", placements: { "KF Midos Top Left Chest": "Boomerang" } }, null, 2) + "\n";
const upload = (over = {}) => ({
  seed: "Lizalfos repro",
  settings_string: "OOTRR1-AAAA",
  checksum: "c005cd536515ffd9",
  version: "0.9.0-nightly.20261215.3",
  generator: "ootrr-core 0.9.0",
  built_from: "67f2b458b446590110ff1231bde47100700a6aff",
  race: false,
  spoiler_requested: true,
  seed_file: seedFile("Lizalfos repro"),
  spoiler: "Spoiler log\n  Dodongo's Cavern Lizalfos: Lizalfos Soul\n",
  page_spoiler: "OOTRR spoiler log\n",
  plando: [{ location: "KF Midos Top Left Chest", item: "Boomerang" }],
  warnings: ["a warning"],
  ...over,
});

let failed = 0;
async function test(name, fn) {
  try {
    await fn();
    console.log(`ok   ${name}`);
  } catch (e) {
    failed++;
    console.log(`FAIL ${name}\n${e.stack}`);
  }
}

let code = "";

await test("a seed is taken and handed back whole with its report code", async () => {
  const r = await post(upload());
  assert.equal(r.status, 201, JSON.stringify(r.body));
  assert.match(r.body.code, /^[0-9A-Z]{4}-[0-9A-Z]{4}$/);
  code = r.body.code;
  const rec = await api(`/api/seeds/${code.toLowerCase()}`, { headers: auth });
  assert.equal(rec.status, 200);
  assert.equal(rec.body.seed, "Lizalfos repro");
  assert.equal(rec.body.code, code);
  assert.equal(rec.body.built_from, "67f2b458b446590110ff1231bde47100700a6aff");
  assert.deepEqual(rec.body.plando, [{ location: "KF Midos Top Left Chest", item: "Boomerang" }]);
  assert.deepEqual(rec.body.warnings, ["a warning"]);
  assert.equal(rec.body.spoiler, true);
  assert.equal(rec.body.page_spoiler, true);
  const sf = await api(`/api/seeds/${code}/seed.ootrr`, { headers: auth });
  assert.equal(sf.body && JSON.stringify(sf.body, null, 2) + "\n", upload().seed_file);
  const sp = await api(`/api/seeds/${code.replace("-", "")}/spoiler.txt`, { headers: auth });
  assert.equal(sp.body, upload().spoiler);
  assert.match(sp.type, /^text\/plain/);
  const pg = await api(`/api/seeds/${code}/page-spoiler.txt`, { headers: auth });
  assert.equal(pg.body, upload().page_spoiler);
});

await test("reading needs the read key", async () => {
  assert.equal((await api("/api/seeds")).status, 401);
  assert.equal((await api("/api/seeds", { headers: { Authorization: "Bearer nope" } })).status, 401);
  assert.equal((await api(`/api/seeds/${code}/seed.ootrr`)).status, 401);
  const r = await route(new Request("http://x/api/seeds"), {}, "", "a");
  assert.equal(r.status, 403);
});

await test("a big spoiler survives the trip", async () => {
  const lines = [];
  for (let i = 0, n = 0; n < 3_000_000; i++) n += lines[lines.push(`  Location ${i} ${(i * 2654435761) >>> 0}: Item ${(i * 40503) % 977}`) - 1].length + 1;
  const big = lines.join("\n");
  const r = await post(upload({ seed: "big one", seed_file: seedFile("big one"), spoiler: big }));
  assert.equal(r.status, 201);
  const sp = await api(`/api/seeds/${r.body.code}/spoiler.txt`, { headers: auth });
  assert.equal(sp.body.length, big.length);
  assert.equal(sp.body, big);
});

await test("a race seed keeps only its race file", async () => {
  const race = upload({ seed: "race day", race: true, seed_file: seedFile("race day", "ootrr-race"), spoiler: "", page_spoiler: null });
  const r = await post(race);
  assert.equal(r.status, 201, JSON.stringify(r.body));
  const rec = await api(`/api/seeds/${r.body.code}`, { headers: auth });
  assert.equal(rec.body.race, true);
  assert.equal(rec.body.spoiler, false);
  assert.equal((await api(`/api/seeds/${r.body.code}/spoiler.txt`, { headers: auth })).status, 404);
  assert.equal((await post({ ...race, spoiler: "items" })).status, 400);
  assert.equal((await post({ ...race, seed_file: seedFile("race day") })).status, 400);
});

await test("the list finds a seed by code, seed text, checksum and settings string", async () => {
  const all = await api("/api/seeds", { headers: auth });
  assert.deepEqual(all.body.seeds.map((s) => s.seed), ["race day", "big one", "Lizalfos repro"]);
  for (const q of [code, code.toLowerCase().replace("-", ""), "lizalfos", "C005CD", "OOTRR1-AAAA"]) {
    const r = await api(`/api/seeds?q=${encodeURIComponent(q)}`, { headers: auth });
    assert.ok(r.body.seeds.some((s) => s.code === code), q);
  }
  assert.deepEqual((await api("/api/seeds?q=dodongo", { headers: auth })).body.seeds, []);
  assert.equal((await api("/api/seeds?limit=1", { headers: auth })).body.seeds.length, 1);
  assert.equal((await api("/api/seeds/NOT-ACODE", { headers: auth })).status, 404);
  assert.equal((await api("/api/seeds/ZZZZ-ZZZZ", { headers: auth })).status, 404);
});

await test("bad uploads are refused and say why", async () => {
  const bad = [
    upload({ seed: "" }),
    upload({ seed: 5 }),
    upload({ settings_string: "x" }),
    upload({ race: "no" }),
    upload({ seed_file: "not json" }),
    upload({ seed_file: seedFile("another seed") }),
    upload({ plando: "x" }),
    upload({ warnings: [1] }),
    upload({ seed: "a\u0001b" }),
  ];
  for (const b of bad) {
    const r = await post(b);
    assert.equal(r.status, 400, JSON.stringify(b).slice(0, 80));
    assert.equal(typeof r.body.error, "string");
  }
  assert.equal((await api("/api/seeds", { method: "POST", body: "{" })).status, 400);
  assert.equal((await api("/api/seeds", { method: "DELETE" })).status, 405);
  assert.equal((await api("/api/other")).status, 404);
  assert.equal((await api("/api/seeds", { method: "OPTIONS" })).status, 204);
});

await test("one address may send only so many seeds a minute", async () => {
  let last = 0;
  for (let i = 0; i < PER_MINUTE + 2; i++) last = (await post(upload({ seed: `s${i}`, seed_file: seedFile(`s${i}`) }))).status;
  assert.equal(last, 429);
});

server.kill();

await test("seeds older than the keep time are pruned", async () => {
  const db = new DatabaseSync(":memory:");
  const sql = (q, ...a) => (/^\s*SELECT/i.test(q) ? db.prepare(q).all(...a) : (db.prepare(q).run(...a), []));
  let now = Date.UTC(2026, 0, 1);
  const s = new SeedStore(sql, () => now);
  const old = await s.put({ ...upload(), plando: [], warnings: [] });
  now += (KEEP_DAYS - 1) * 86_400_000;
  const kept = await s.put({ ...upload(), plando: [], warnings: [] });
  now += 2 * 86_400_000;
  assert.equal(s.prune(), 1);
  assert.equal(s.get(old), null);
  assert.equal(s.get(kept).seed, "Lizalfos repro");
  assert.equal(await s.file(kept, "seed_file"), upload().seed_file);
});

await test("report codes forgive case, dashes and look-alike letters", () => {
  assert.equal(normalizeId("abcd-efgh"), "ABCDEFGH");
  assert.equal(normalizeId("0Oil-1234"), "0011" + "1234");
  assert.equal(normalizeId("ABCD-EFGU"), null);
  assert.equal(normalizeId("short"), null);
});

if (failed) {
  console.log(`${failed} failed`);
  process.exit(1);
}
console.log("all passed");
