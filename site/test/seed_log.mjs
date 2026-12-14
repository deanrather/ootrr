// The hosted page's seed log, end to end: the web build makes seeds the way the
// page does, sends them to a local seed log (seed-log/dev.mjs), and the
// investigator script reads them back and makes the same files with the
// native build.
//
//   node site/test/seed_log.mjs --exe <native ootrr> --wasm <ootrr.wasm>

import { spawn, spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { Host } from "../host.js";
import { effective } from "../../web/assets/js/rules.js";

const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, "..", "..");
const args = process.argv.slice(2);
const flag = (k) => {
  const i = args.indexOf(k);
  if (i < 0) throw new Error("usage: seed_log.mjs --exe <native ootrr> --wasm <ootrr.wasm>");
  return args[i + 1];
};
const exe = flag("--exe");
const wasm = flag("--wasm");
const PORT = 18000 + Math.floor(Math.random() * 2000);
const URL_ = `http://127.0.0.1:${PORT}`;
const KEY = "test-key";

function ok(cond, what) {
  if (!cond) throw new Error(what);
  console.log(`ok  ${what}`);
}

const app_src = readFileSync(join(repo, "web", "assets", "js", "seed_report.js"), "utf8");
ok(app_src.includes('export const SEED_LOG = "";'), "the app's copy of the page has no seed log address, so the app never sends");

const out = mkdtempSync(join(tmpdir(), "ootrr-seed-log-site-"));
const log = spawn(process.execPath, [join(repo, "seed-log", "dev.mjs"), "--port", String(PORT), "--key", KEY], { stdio: ["ignore", "pipe", "inherit"] });
try {
  await new Promise((res, rej) => {
    log.stdout.once("data", res);
    log.once("exit", () => rej(new Error("the seed log did not start")));
  });
  const made = spawnSync(process.execPath, [join(repo, "site", "make.mjs"), "--wasm", wasm, "--out", out, "--seed-log", URL_], { encoding: "utf8" });
  ok(made.status === 0, `the site builds with a seed log address${made.status ? `: ${made.stderr}` : ""}`);
  ok(readFileSync(join(out, "js", "seed_report.js"), "utf8").includes(`export const SEED_LOG = ${JSON.stringify(URL_)};`), "the built page sends to that address");

  globalThis.location = { pathname: "/test/" };
  const report = await import(pathToFileURL(join(out, "js", "seed_report.js")).href);
  const { state } = await import(pathToFileURL(join(out, "js", "store.js")).href);
  ok(report.sharing(), "the built page shares by default");
  state.share_seeds = false;
  ok(!report.sharing(), "and stops when the box is unticked");
  state.share_seeds = true;

  const h = new Host(new WebAssembly.Module(readFileSync(wasm)), {});
  const call = async (method, path, body) => {
    const r = await h.request(method, path, body === undefined ? null : JSON.stringify(body));
    return JSON.parse(new TextDecoder().decode(r.body));
  };
  const schema = await call("GET", "/api/schema");
  state.schema = schema;
  state.info = await call("GET", "/api/info");
  const settings = effective(schema, schema.presets[0].settings);

  const check = (code, what) => {
    const r = spawnSync(process.execPath, [join(repo, "seed-log", "fetch.mjs"), "check", code, "--exe", exe, "--url", URL_, "--key", KEY], { encoding: "utf8" });
    ok(r.status === 0, `${what}${r.status ? `:\n${r.stdout}${r.stderr}` : ""}`);
  };

  state.spoiler_log = false;
  const res = await call("POST", "/api/generate", { seed: "seed log test", settings, spoiler: false, spoiler_text: true, race: false, plando: [] });
  ok(res.ok && typeof res.spoiler_text === "string" && res.spoiler.available === false, "a player with the spoiler off still gets no spoiler, while the log gets its text");
  const code = await report.upload(res, res.spoiler_text, "");
  ok(/^[0-9A-Z]{4}-[0-9A-Z]{4}$/.test(code), `the seed log answers with a report code (${code})`);
  check(code, "the native build makes the same seed file and spoiler as the logged web seed");

  const race = await call("POST", "/api/generate", { seed: "seed log race", settings, spoiler: false, spoiler_text: true, race: true, plando: [] });
  ok(race.ok && race.race && race.spoiler_text === undefined, "a race seed gives no spoiler text");
  const rcode = await report.upload(race, undefined, "");
  check(rcode, "the native build makes the same race file as the logged race seed");

  const r = await fetch(`${URL_}/api/seeds/${code}`);
  ok(r.status === 401, "nobody reads the log without the key");
} finally {
  log.kill();
  rmSync(out, { recursive: true, force: true });
}
console.log("the hosted page's seed log works end to end");
process.exit(0);
