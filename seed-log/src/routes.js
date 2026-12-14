// The seed log's HTTP API, shared by the Cloudflare worker and the local dev server.
//
//   POST /api/seeds                       the hosted page sends one generated seed -> {id, code}
//   GET  /api/seeds?q=TEXT&limit=N        newest first, q matches a report code, seed text, checksum start or settings string
//   GET  /api/seeds/CODE                  one seed's record
//   GET  /api/seeds/CODE/seed.ootrr       its seed file (or race file)
//   GET  /api/seeds/CODE/spoiler.txt      the app's spoiler log, the same text `ootrr generate --spoiler` writes
//   GET  /api/seeds/CODE/page-spoiler.txt the Spoiler.txt the player got in their zip
//
// Anyone may send. Reading needs `Authorization: Bearer <READ_KEY>`, the secret
// set with `wrangler secret put READ_KEY`; without it set, nothing can be read.

import { normalizeId, showId } from "./store.js";

const CORS = {
  "Access-Control-Allow-Origin": "*",
  "Access-Control-Allow-Methods": "GET, POST, OPTIONS",
  "Access-Control-Allow-Headers": "Authorization, Content-Type",
  "Access-Control-Max-Age": "86400",
};
export const MAX_BODY = 24 * 1024 * 1024;
export const MAX_FILE = 8 * 1024 * 1024; // each of the seed file and the two spoilers
const MAX_SMALL = 256;
const FILES = { "seed.ootrr": "seed_file", "spoiler.txt": "spoiler", "page-spoiler.txt": "page_spoiler" };

export function json(body, status = 200) {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store", ...CORS },
  });
}

const fail = (status, error) => json({ error }, status);

function text(body, type = "text/plain; charset=utf-8") {
  return new Response(body, { headers: { "Content-Type": type, "Cache-Control": "no-store", ...CORS } });
}

const str = (v, max, min = 0) => typeof v === "string" && v.length >= min && v.length <= max && !/[\u0000-\u0008\u000b\u000c\u000e-\u001f]/.test(v);

/** The upload, checked, or a string saying what is wrong with it. */
export function check(b) {
  if (!b || typeof b !== "object" || Array.isArray(b)) return "Send a JSON object.";
  if (!str(b.seed, 128, 1)) return "seed must be 1 to 128 characters.";
  if (!str(b.settings_string, 8192, 1) || !b.settings_string.startsWith("OOTRR")) return "settings_string must be an OOTRR settings string.";
  for (const k of ["checksum", "version", "generator", "built_from"]) if (!str(b[k] ?? "", MAX_SMALL)) return `${k} must be a short string.`;
  if (typeof b.race !== "boolean") return "race must be true or false.";
  if (!str(b.seed_file, MAX_FILE, 1)) return "seed_file is missing or too big.";
  let sf;
  try {
    sf = JSON.parse(b.seed_file);
  } catch {
    return "seed_file is not a seed file.";
  }
  if (!sf || sf.format !== (b.race ? "ootrr-race" : "ootrr-seed") || sf.seed !== b.seed) return "seed_file is not the seed file of this seed.";
  for (const k of ["spoiler", "page_spoiler"]) {
    if (b[k] == null || b[k] === "") continue;
    if (b.race) return "A race seed is sent without spoilers.";
    if (!str(b[k], MAX_FILE)) return `${k} is too big.`;
  }
  const plando = b.plando ?? [];
  if (!Array.isArray(plando) || plando.length > 5000 || !plando.every((p) => p && str(p.location, MAX_SMALL) && str(p.item, MAX_SMALL))) return "plando must be a list of {location, item}.";
  const warnings = b.warnings ?? [];
  if (!Array.isArray(warnings) || warnings.length > 200 || !warnings.every((w) => str(w, 4096))) return "warnings must be a list of strings.";
  return {
    seed: b.seed,
    settings_string: b.settings_string,
    checksum: b.checksum ?? "",
    version: b.version ?? "",
    generator: b.generator ?? "",
    built_from: b.built_from ?? "",
    race: b.race,
    seed_file: b.seed_file,
    spoiler: b.spoiler || null,
    page_spoiler: b.page_spoiler || null,
    plando: plando.map((p) => ({ location: p.location, item: p.item })),
    warnings,
    spoiler_requested: b.spoiler_requested === true,
    page: str(b.page ?? "", 512) ? b.page ?? "" : "",
  };
}

function same(a, b) {
  const x = new TextEncoder().encode(a);
  const y = new TextEncoder().encode(b);
  let d = x.length ^ y.length;
  for (let i = 0; i < Math.max(x.length, y.length); i++) d |= (x[i] ?? 0) ^ (y[i] ?? 0);
  return d === 0;
}

function reader(request, key) {
  if (!key) return "Reading is off: set the READ_KEY secret on the worker.";
  const got = (request.headers.get("Authorization") ?? "").replace(/^Bearer\s+/i, "");
  return got && same(got, key) ? null : "Send Authorization: Bearer <READ_KEY>.";
}

async function readJson(request) {
  const n = Number(request.headers.get("Content-Length") ?? 0);
  if (n > MAX_BODY) throw new Error("too big");
  const t = await request.text();
  if (t.length > MAX_BODY) throw new Error("too big");
  return JSON.parse(t);
}

/**
 * Returns a Response, or null when the path is not part of the API.
 * `store` is a SeedStore (or anything with its methods), `key` the READ_KEY, `address` the caller's IP.
 */
export async function route(request, store, key, address) {
  const url = new URL(request.url);
  const parts = url.pathname.split("/").filter(Boolean);
  if (parts[0] !== "api") return null;
  if (request.method === "OPTIONS") return new Response(null, { status: 204, headers: CORS });
  if (parts[1] !== "seeds") return fail(404, "Not found.");
  try {
    if (parts.length === 2 && request.method === "POST") {
      if (!(await store.allow(address ?? ""))) return fail(429, "Too many seeds at once, try again in a minute.");
      const r = check(await readJson(request));
      if (typeof r === "string") return fail(400, r);
      const id = await store.put(r);
      return json({ id, code: showId(id) }, 201);
    }
    if (request.method !== "GET") return fail(405, parts.length === 2 ? "Use GET or POST." : "Use GET.");
    const no = reader(request, key);
    if (no) return fail(key ? 401 : 403, no);
    if (parts.length === 2) return json({ seeds: await store.list(url.searchParams.get("q"), url.searchParams.get("limit")) });
    const id = normalizeId(parts[2]);
    if (!id) return fail(404, "That is not a report code.");
    if (parts.length === 3) {
      const r = await store.get(id);
      return r ? json(r) : fail(404, `No seed ${showId(id)}.`);
    }
    if (parts.length === 4 && FILES[parts[3]]) {
      const t = await store.file(id, FILES[parts[3]]);
      return t == null ? fail(404, `Seed ${showId(id)} has no ${parts[3]}.`) : text(t, parts[3].endsWith(".ootrr") ? "application/json; charset=utf-8" : undefined);
    }
    return fail(404, "Not found.");
  } catch (e) {
    if (e instanceof SyntaxError || e?.message === "too big") return fail(400, "Send a JSON body under 24 MB.");
    console.error(e);
    return fail(500, "The seed log hit an error.");
  }
}
