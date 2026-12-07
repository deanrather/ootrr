// The relay's HTTP API, shared by the Cloudflare worker and the local dev server.
// A `backend` does the storage: Durable Objects on Cloudflare, maps in dev.mjs.
//
//   GET  /api/lobbies                 public lobbies
//   POST /api/lobbies                 host a lobby -> {code, hostKey}; raceFile: a race Seed.ootrr's text
//   GET  /api/lobbies/CODE            what anyone may know before joining
//   GET  /api/lobbies/CODE/ws         the lobby's websocket
//   POST /api/lobbies/CODE/progress   a tracker's progress report (Authorization: Bearer <feed key>)

import { normalizeCode } from "./lobby.js";
import { readRaceFile } from "../../page/racefile.js";

const CORS = {
  "Access-Control-Allow-Origin": "*",
  "Access-Control-Allow-Methods": "GET, POST, OPTIONS",
  "Access-Control-Allow-Headers": "Authorization, Content-Type",
  "Access-Control-Max-Age": "86400",
};
const MAX_BODY = 40000; // room for a race file (16 KB at most) and its JSON escaping

export function json(body, status = 200) {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store", ...CORS },
  });
}

const fail = (status, error) => json({ error }, status);

async function readJson(request) {
  const text = await request.text();
  if (text.length > MAX_BODY) throw new Error("too big");
  return text ? JSON.parse(text) : {};
}

/** Returns a Response, or null when the path is not part of the API. */
export async function route(request, backend) {
  const url = new URL(request.url);
  const parts = url.pathname.split("/").filter(Boolean);
  if (parts[0] !== "api") return null;
  if (request.method === "OPTIONS") return new Response(null, { status: 204, headers: CORS });
  if (parts[1] !== "lobbies") return fail(404, "Not found.");

  try {
    if (parts.length === 2) {
      if (request.method === "GET") return json({ lobbies: await backend.list() });
      if (request.method === "POST") {
        const opts = await readJson(request);
        // A seed file that is not a race file is refused before a lobby code is taken.
        if (opts.raceFile) {
          const r = await readRaceFile(opts.raceFile);
          if (r.error) return fail(400, r.error);
        }
        return json(await backend.create(opts), 201);
      }
      return fail(405, "Use GET or POST.");
    }

    const code = normalizeCode(parts[2]);
    if (!code) return fail(404, "That is not a lobby code.");

    if (parts.length === 3 && request.method === "GET") {
      const info = await backend.info(code);
      return info ? json(info) : fail(404, `No lobby ${code}.`);
    }
    if (parts[3] === "ws" && parts.length === 4) {
      if (request.headers.get("Upgrade")?.toLowerCase() !== "websocket") return fail(426, "Open this as a websocket.");
      return await backend.websocket(code, request);
    }
    if (parts[3] === "progress" && parts.length === 4 && request.method === "POST") {
      const key = (request.headers.get("Authorization") ?? "").replace(/^Bearer\s+/i, "");
      const body = await readJson(request);
      const r = await backend.feed(code, key || body.key, body);
      if (!r) return fail(404, `No lobby ${code}.`);
      return r.status === 204 ? new Response(null, { status: 204, headers: CORS }) : fail(r.status, r.error);
    }
    return fail(404, "Not found.");
  } catch (e) {
    if (e instanceof SyntaxError || e?.message === "too big") return fail(400, "Send a small JSON body.");
    console.error(e);
    return fail(500, "The relay hit an error.");
  }
}
