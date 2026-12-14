// Reads the seed log, for whoever is looking into a bug report.
//
//   node seed-log/fetch.mjs list [search text]          newest seeds, or those matching a report code, seed, checksum start or settings string
//   node seed-log/fetch.mjs get CODE [--out DIR]        saves record.json, seed.ootrr, spoiler.txt and page-spoiler.txt
//   node seed-log/fetch.mjs check CODE --exe OOTRR      makes the seed again with that ootrr and compares the files byte for byte
//
// The address and read key come from --url and --key, or SEED_LOG_URL and SEED_LOG_KEY.

import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const args = process.argv.slice(2);
const opt = (k, d) => {
  const i = args.indexOf(k);
  if (i < 0) return d;
  const v = args[i + 1];
  args.splice(i, 2);
  return v;
};
const base = (opt("--url", process.env.SEED_LOG_URL) || "").replace(/\/+$/, "");
const key = opt("--key", process.env.SEED_LOG_KEY) || "";
const out_dir = opt("--out", "");
const exe = opt("--exe", "");
const [cmd, ...rest] = args;

function quit(msg) {
  console.error(msg);
  process.exit(2);
}

if (!["list", "get", "check"].includes(cmd)) quit("usage: fetch.mjs list [text] | get CODE [--out DIR] | check CODE --exe OOTRR   (with --url and --key, or SEED_LOG_URL and SEED_LOG_KEY)");
if (!base) quit("Give the seed log's address with --url or SEED_LOG_URL.");
if (!key) quit("Give the read key with --key or SEED_LOG_KEY.");

async function ask(path, as_text = false) {
  const r = await fetch(`${base}${path}`, { headers: { Authorization: `Bearer ${key}` } });
  if (r.status === 404 && path.split("/").length > 4) return null;
  if (!r.ok) {
    const j = await r.json().catch(() => ({}));
    quit(`${r.status}: ${j.error || "the seed log refused"}`);
  }
  return as_text ? r.text() : r.json();
}

async function fetch_all(code) {
  const c = encodeURIComponent(code);
  const record = await ask(`/api/seeds/${c}`);
  if (!record) quit(`No seed ${code}.`);
  const files = { "seed.ootrr": await ask(`/api/seeds/${c}/seed.ootrr`, true) };
  if (record.spoiler) files["spoiler.txt"] = await ask(`/api/seeds/${c}/spoiler.txt`, true);
  if (record.page_spoiler) files["page-spoiler.txt"] = await ask(`/api/seeds/${c}/page-spoiler.txt`, true);
  return { record, files };
}

function save(dir, record, files) {
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, "record.json"), `${JSON.stringify(record, null, 2)}\n`);
  for (const [n, t] of Object.entries(files)) writeFileSync(join(dir, n), t);
}

function line(s) {
  const tags = [s.race ? "race" : "", s.spoiler ? "" : "no spoiler"].filter(Boolean).join(", ");
  return `${s.code}  ${s.time.slice(0, 16).replace("T", " ")}  ${s.version || "?"}  ${s.checksum}  ${JSON.stringify(s.seed)}${tags ? `  (${tags})` : ""}`;
}

if (cmd === "list") {
  const q = rest.join(" ");
  const got = await ask(`/api/seeds?limit=50${q ? `&q=${encodeURIComponent(q)}` : ""}`);
  if (!got.seeds.length) console.log(q ? `No seeds match ${JSON.stringify(q)}.` : "No seeds yet.");
  for (const s of got.seeds) console.log(line(s));
} else if (cmd === "get") {
  if (!rest[0]) quit("Give a report code.");
  const { record, files } = await fetch_all(rest[0]);
  const dir = out_dir || `seed-${record.code}`;
  save(dir, record, files);
  console.log(line(record));
  console.log(`Settings string: ${record.settings_string}`);
  if (record.built_from) console.log(`Built from commit ${record.built_from}`);
  console.log(`Saved ${["record.json", ...Object.keys(files)].join(", ")} in ${dir}`);
} else {
  if (!rest[0]) quit("Give a report code.");
  if (!exe) quit("Give the ootrr to check with --exe.");
  const { record, files } = await fetch_all(rest[0]);
  const dir = mkdtempSync(join(tmpdir(), "ootrr-seed-check-"));
  try {
    const seed_p = join(dir, "seed.ootrr");
    const sp_p = join(dir, "spoiler.txt");
    const a = ["generate", record.settings_string, record.seed, seed_p];
    if (record.race) a.push("--race");
    else a.push("--spoiler", sp_p);
    for (const p of record.plando || []) a.push("--plando", `${p.location}=${p.item}`);
    const run = spawnSync(exe, a, { encoding: "utf8" });
    console.log(line(record));
    if (record.built_from) console.log(`The page was built from commit ${record.built_from}. Check out that commit for an exact match.`);
    if (run.status !== 0) quit(`ootrr could not make the seed:\n${run.stderr.trim()}`);
    let bad = 0;
    const cmp = (name, path) => {
      if (files[name] == null) return console.log(`${name}: not in the log`);
      const same = readFileSync(path, "utf8") === files[name];
      if (!same) bad++;
      console.log(`${name}: ${same ? "same" : "DIFFERENT"}`);
    };
    cmp("seed.ootrr", seed_p);
    if (!record.race) cmp("spoiler.txt", sp_p);
    if (bad) {
      console.error("This ootrr does not make the same seed as the page did.");
      process.exit(1);
    }
    console.log("This ootrr makes the same seed as the page did.");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
