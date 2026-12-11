// End-to-end tests for the race relay: starts dev.mjs on a spare port and plays
// a race through the HTTP API and websockets. Needs Node 22+ (global WebSocket).
//   node race/relay/test.mjs

import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { seedKey } from "../page/racefile.js";

// A real race file from `ootrr generate races lobbytest Seed.ootrr --race` (OOTRR 0.9.0), and the
// icons the app printed for it.
const RACE = readFileSync(new URL("./fixtures/race-seed.ootrr", import.meta.url), "utf8");
const RACE_ICONS = ["Zora Tunic", "Bomb", "Small Key", "Golden Scale", "Bombchu"];

const PORT = 20000 + Math.floor(Math.random() * 20000);
const BASE = `http://127.0.0.1:${PORT}`;
const server = spawn(process.execPath, [fileURLToPath(new URL("./dev.mjs", import.meta.url)), "--port", String(PORT)], {
  stdio: ["ignore", "pipe", "inherit"],
  env: { ...process.env, ELECTRON_RUN_AS_NODE: "1" },
});
await new Promise((resolve, reject) => {
  server.stdout.on("data", (d) => String(d).includes("http://") && resolve());
  server.on("exit", (c) => reject(new Error(`dev server exited ${c}`)));
});

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function api(path, opts = {}) {
  const r = await fetch(BASE + path, { ...opts, headers: { "Content-Type": "application/json", ...(opts.headers ?? {}) } });
  return { status: r.status, body: r.status === 204 ? null : await r.json() };
}

class Client {
  constructor(code) {
    this.msgs = [];
    this.waiters = [];
    this.ws = new WebSocket(`${BASE.replace("http", "ws")}/api/lobbies/${code}/ws`);
    this.opened = new Promise((r) => (this.ws.onopen = r));
    this.ws.onmessage = (e) => {
      const msg = e.data === "pong" ? { type: "pong-raw" } : JSON.parse(e.data);
      if (msg.lobby) this.lobby = msg.lobby;
      if (msg.you) this.you = msg.you;
      // A message a waiter takes is used up, like one next() finds in msgs. Left in
      // msgs too, a later next() would get it again (seen in CI as a stale "seed").
      const w = this.waiters.find((w) => w.test(msg));
      if (w) (this.waiters.splice(this.waiters.indexOf(w), 1), w.resolve(msg));
      else this.msgs.push(msg);
    };
  }
  async send(msg) {
    await this.opened;
    this.ws.send(typeof msg === "string" ? msg : JSON.stringify(msg));
  }
  next(test, label = "message") {
    const found = this.msgs.find(test);
    if (found) {
      this.msgs.splice(this.msgs.indexOf(found), 1);
      return Promise.resolve(found);
    }
    return new Promise((resolve, reject) => {
      const w = { test, resolve };
      this.waiters.push(w);
      setTimeout(() => {
        if (!this.waiters.includes(w)) return;
        this.waiters.splice(this.waiters.indexOf(w), 1);
        reject(new Error(`timed out waiting for ${label}`));
      }, 3000);
    });
  }
  async join(fields) {
    this.msgs = [];
    await this.send({ type: "join", ...fields });
    return this.next((m) => m.type === "welcome" || m.type === "error", "welcome");
  }
  async request(msg, until) {
    this.msgs = [];
    await this.send(msg);
    return this.next((m) => m.type === "error" || (m.type === "state" && (!until || until(m.lobby))), msg.type);
  }
  player(name) {
    return this.lobby.players.find((p) => p.name === name);
  }
  refused(msg) {
    return this.request(msg, () => false);
  }
  close() {
    this.ws.close();
  }
}

let failed = 0;
async function test(name, fn) {
  try {
    await fn();
    console.log(`ok   ${name}`);
  } catch (e) {
    failed++;
    console.log(`FAIL ${name}\n     ${e.stack ?? e}`);
  }
}

let pub; // the public lobby
let host, ana, bo;

await test("hosting a public lobby", async () => {
  const r = await api("/api/lobbies", { method: "POST", body: JSON.stringify({ name: "Sunday race", share: { checks: true, items: false, rewards: true }, countdown: 5 }) });
  assert.equal(r.status, 201);
  assert.match(r.body.code, /^[A-HJ-KM-NP-Z2-9]{5}$/);
  pub = r.body;
  const info = await api(`/api/lobbies/${pub.code}`);
  assert.deepEqual(info.body, { code: pub.code, name: "Sunday race", public: true, password: false, state: "open", racers: 0 });
  const lower = await api(`/api/lobbies/${pub.code.toLowerCase()}`);
  assert.equal(lower.status, 200, "codes are case-insensitive");
});

await test("unknown and malformed codes", async () => {
  assert.equal((await api("/api/lobbies/ZZZZZ")).status, 404);
  assert.equal((await api("/api/lobbies/AB0O1")).status, 404);
  assert.equal((await api("/api/lobbies", { method: "POST", body: "{nope" })).status, 400);
});

await test("joining: host key, names, roles", async () => {
  host = new Client(pub.code);
  const w = await host.join({ name: "Hosty", hostKey: pub.hostKey });
  assert.equal(w.type, "welcome");
  assert.equal(host.player("Hosty").host, true);
  ana = new Client(pub.code);
  assert.equal((await ana.join({ name: "Ana" })).type, "welcome");
  assert.equal(ana.player("Ana").host, false);
  const dup = new Client(pub.code);
  const e = await dup.join({ name: "  ana " });
  assert.equal(e.type, "error");
  assert.equal(e.code, "name");
  dup.close();
  bo = new Client(pub.code);
  await bo.join({ name: "Bo" });
  const spec = new Client(pub.code);
  await spec.join({ name: "Watcher", role: "spectator" });
  assert.equal(spec.player("Watcher").role, "spectator");
  spec.close();
  // No secrets in what others receive.
  const raw = JSON.stringify(ana.lobby);
  assert.ok(!raw.includes(host.you.token) && !raw.includes(host.you.feedKey) && !raw.includes(pub.hostKey));
});

await test("a reload with the token gets the same place back", async () => {
  const token = bo.you.token;
  bo.close();
  await sleep(100);
  bo = new Client(pub.code);
  const w = await bo.join({ name: "Someone else", token });
  assert.equal(w.you.pid, w.lobby.players.find((p) => p.name === "Bo").pid);
});

await test("only the host can start, and ready works", async () => {
  const e = await ana.refused({ type: "start" });
  assert.equal(e.type, "error");
  assert.equal(e.code, "host");
  const s = await ana.request({ type: "ready", ready: true }, (l) => l.players.find((p) => p.name === "Ana").ready);
  assert.equal(s.type, "state");
  const raw = await ana.send("ping").then(() => ana.next((m) => m.type === "pong-raw", "pong"));
  assert.ok(raw);
});

await test("progress before the start, and what is shared", async () => {
  const r = await api(`/api/lobbies/${pub.code}/progress`, {
    method: "POST",
    headers: { Authorization: `Bearer ${ana.you.feedKey}` },
    body: JSON.stringify({ checks: { done: 5, total: 400 }, items: { done: 3 }, rewards: 1, hash: "Bow, Nut", junk: 1 }),
  });
  assert.equal(r.status, 204);
  await sleep(100);
  const seenByHost = host.player("Ana");
  assert.deepEqual(seenByHost.progress, { checks: { done: 5, total: 400 }, rewards: { done: 1 }, hash: "Bow, Nut" }, "items are not shared");
  assert.equal(seenByHost.tracker, true);
  const own = ana.player("Ana");
  assert.deepEqual(own.progress.items, { done: 3 }, "you always see your own");
  assert.ok(!JSON.stringify(host.lobby).includes('"items":{'), "hidden category never sent");
  const bad = await api(`/api/lobbies/${pub.code}/progress`, { method: "POST", headers: { Authorization: "Bearer nope" }, body: "{}" });
  assert.equal(bad.status, 403);
  const fast = await api(`/api/lobbies/${pub.code}/progress`, { method: "POST", headers: { Authorization: `Bearer ${ana.you.feedKey}` }, body: "{}" });
  assert.equal(fast.status, 429);
});

await test("countdown, finishing and placing", async () => {
  const s = await host.request({ type: "start" }, (l) => l.state === "running");
  assert.equal(s.lobby.state, "running");
  assert.ok(s.lobby.startAt - s.lobby.now > 4000);
  const early = await ana.refused({ type: "done" });
  assert.equal(early.type, "error", "no finishing during the countdown");
  const lateJoin = new Client(pub.code);
  const w = await lateJoin.join({ name: "Late", role: "racer" });
  assert.equal(w.lobby.players.find((p) => p.name === "Late").role, "spectator", "joining mid-race means watching");
  lateJoin.close();
  await sleep(s.lobby.startAt - s.lobby.now + 100);
  await bo.request({ type: "done" }, (l) => l.players.find((p) => p.name === "Bo").finishedAt != null);
  await ana.request({ type: "forfeit" }, (l) => l.players.find((p) => p.name === "Ana").forfeit);
  assert.equal(host.lobby.state, "running", "the host is a racer and still running");
  const f = await host.request({ type: "done" }, (l) => l.state === "finished");
  assert.equal(f.lobby.state, "finished");
  const undo = await ana.request({ type: "undo" }, (l) => l.state === "running");
  assert.equal(undo.lobby.state, "running", "undoing a forfeit reopens the race");
  await host.request({ type: "end" }, (l) => l.state === "finished");
});

await test("reset, kick and host handover", async () => {
  const r = await host.request({ type: "reset" }, (l) => l.state === "open");
  assert.ok(r.lobby.players.every((p) => !p.finishedAt && !p.forfeit && !p.ready && !p.progress.checks));
  bo.msgs = [];
  await host.send({ type: "kick", pid: bo.you.pid });
  await bo.next((m) => m.type === "kicked", "kicked");
  await sleep(100);
  assert.equal(host.player("Bo"), undefined);
  const p = await host.request({ type: "promote", pid: ana.you.pid }, (l) => l.players.find((x) => x.name === "Ana").host);
  assert.equal(p.lobby.players.find((x) => x.name === "Hosty").host, false);
  assert.equal((await host.refused({ type: "start" })).code, "host");
});

await test("private lobbies: password, lockout, not listed", async () => {
  const r = await api("/api/lobbies", { method: "POST", body: JSON.stringify({ name: "Secret", password: "hunter2", public: true }) });
  const code = r.body.code;
  assert.equal((await api(`/api/lobbies/${code}`)).body.password, true);
  const c = new Client(code);
  const bad = await c.join({ name: "Eve", password: "nope" });
  assert.equal(bad.code, "password");
  const good = await c.join({ name: "Eve", password: "hunter2" });
  assert.equal(good.type, "welcome");
  assert.equal(good.lobby.public, false, "a password makes a lobby unlisted");
  const d = new Client(code);
  for (let i = 0; i < 5; i++) await d.join({ name: "Mallory", password: `guess${i}` });
  const locked = await d.join({ name: "Mallory", password: "hunter2" });
  assert.equal(locked.code, "locked");
  const list = (await api("/api/lobbies")).body.lobbies.map((l) => l.code);
  assert.ok(list.includes(pub.code) && !list.includes(code));
  c.close();
  d.close();
});

await test("a race file: checked, summed up for all, sent to each person once", async () => {
  const ordinary = JSON.stringify({ format: "ootrr-seed", seed: "x", placements: {} });
  const r1 = await api("/api/lobbies", { method: "POST", body: JSON.stringify({ name: "Seeded", raceFile: ordinary }) });
  assert.equal(r1.status, 400);
  assert.match(r1.body.error, /ordinary seed file/);
  const edited = RACE.replace('"lobbytest"', '"lobbytesT"');
  const r2 = await api("/api/lobbies", { method: "POST", body: JSON.stringify({ name: "Seeded", raceFile: edited }) });
  assert.equal(r2.status, 400);
  assert.match(r2.body.error, /checksum/);

  const r = await api("/api/lobbies", { method: "POST", body: JSON.stringify({ name: "Seeded", raceFile: RACE }) });
  assert.equal(r.status, 201);
  const c = new Client(r.body.code);
  const w = await c.join({ name: "Seeder", hostKey: r.body.hostKey });
  assert.equal(w.raceFile, RACE, "the file arrives as it was uploaded");
  const race = w.lobby.settings.race;
  assert.deepEqual(race.icons, RACE_ICONS, "the same icons as the app's title screen");
  assert.equal(race.hash, JSON.parse(RACE).hash);
  assert.equal(race.generator, "ootrr-core 0.9.0");
  assert.ok(!JSON.stringify(w.lobby).includes(JSON.parse(RACE).settings), "updates carry the summary, not the file");

  const d = new Client(r.body.code);
  await d.join({ name: "Other" });
  d.msgs = [];
  const refused = await c.refused({ type: "settings", settings: { name: "Renamed", raceFile: ordinary } });
  assert.match(refused.message, /ordinary seed file/);
  await sleep(100);
  assert.equal(c.lobby.name, "Seeded", "a refused seed changes no other setting");
  await c.request({ type: "settings", settings: { raceFile: null } }, (l) => l.settings.race === null);
  assert.equal((await d.next((m) => m.type === "seed", "seed message")).raceFile, null);
  await c.request({ type: "settings", settings: { raceFile: RACE } }, (l) => l.settings.race !== null);
  assert.equal((await d.next((m) => m.type === "seed", "seed message")).raceFile, RACE);

  await c.request({ type: "ready", ready: true }, (l) => l.players.find((p) => p.name === "Seeder").ready);
  await c.request({ type: "start" }, (l) => l.state === "running");
  const locked = await c.refused({ type: "settings", settings: { raceFile: null } });
  assert.match(locked.message, /before the race starts/);
  c.close();
  d.close();
});

await test("a tracker's seed hash: the 64 characters or the icon names", async () => {
  const hash = JSON.parse(RACE).hash;
  const race = seedKey(RACE_ICONS); // what the page compares a lobby's race file by
  assert.equal(seedKey(hash), race, "the race file's hash");
  assert.equal(seedKey(hash.toUpperCase()), race);
  assert.equal(seedKey(RACE_ICONS.join(", ")), race, "the icon names, as the first tracker doc said");
  assert.equal(seedKey(" zora tunic;BOMB , Small-Key|golden scale,bombchu "), race, "loosely spelled");
  assert.notEqual(seedKey("Bomb, Zora Tunic, Small Key, Golden Scale, Bombchu"), race, "the order counts");
  assert.notEqual(seedKey("0".repeat(64)), race);

  const r = await api("/api/lobbies", { method: "POST", body: JSON.stringify({ name: "Icons", raceFile: RACE }) });
  const c = new Client(r.body.code);
  await c.join({ name: "Tracked", hostKey: r.body.hostKey });
  const long = ["Gold Skulltula Token", "Megaton Hammer", "Goron's Bracelet", "Farore's Wind", "Fairy Ocarina"];
  const sent = await api(`/api/lobbies/${r.body.code}/progress`, {
    method: "POST",
    headers: { Authorization: `Bearer ${c.you.feedKey}` },
    body: JSON.stringify({ hash: long }),
  });
  assert.equal(sent.status, 204);
  await sleep(100);
  assert.equal(c.player("Tracked").progress.hash, long.join(", "), "a list of names arrives whole");
  c.close();
});

await test("settings are host-only and cleaned", async () => {
  await ana.request(
    { type: "settings", settings: { name: "Renamed", racetime: "javascript:alert(1)", countdown: 15, share: { items: true } } },
    (l) => l.name === "Renamed",
  );
  assert.equal(ana.lobby.settings.racetime, "");
  assert.equal(ana.lobby.settings.countdown, 15);
  assert.deepEqual(ana.lobby.settings.share, { checks: true, items: true, rewards: true });
  const listed = (await api("/api/lobbies")).body.lobbies.find((l) => l.code === pub.code);
  assert.equal(listed.name, "Renamed");
});

await test("leaving while gathering frees the name", async () => {
  await host.request({ type: "leave" }).catch(() => {});
  await sleep(100);
  assert.equal(ana.player("Hosty"), undefined);
  const again = new Client(pub.code);
  assert.equal((await again.join({ name: "Hosty" })).type, "welcome");
  again.close();
});

for (const c of [host, ana, bo]) c?.close();
server.kill();
console.log(failed ? `\n${failed} failed` : "\nall passed");
process.exit(failed ? 1 : 0);
