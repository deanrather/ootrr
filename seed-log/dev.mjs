// Run the seed log on this computer, with no Cloudflare account and no npm
// packages: `node seed-log/dev.mjs [--port 8788] [--db seeds.sqlite] [--key KEY]`.
// It runs the same API and storage code as the worker, over node:sqlite, so it
// is also how to test changes. Without --db the seeds live in memory.

import http from "node:http";
import { DatabaseSync } from "node:sqlite";
import { SeedStore } from "./src/store.js";
import { route, json } from "./src/routes.js";

const args = process.argv.slice(2);
const opt = (k, d) => (args.includes(k) ? args[args.indexOf(k) + 1] : d);
const PORT = Number(opt("--port")) || Number(process.env.PORT) || 8788;
const KEY = opt("--key", process.env.READ_KEY ?? "dev");
const db = new DatabaseSync(opt("--db", ":memory:"));

function sql(q, ...a) {
  const st = db.prepare(q);
  return /^\s*(SELECT|WITH)/i.test(q) ? st.all(...a) : (st.run(...a), []);
}

const store = new SeedStore(sql);

const server = http.createServer(async (req, res) => {
  const chunks = [];
  for await (const c of req) chunks.push(c);
  const body = Buffer.concat(chunks);
  const request = new Request(`http://${req.headers.host}${req.url}`, {
    method: req.method,
    headers: req.headers,
    body: ["GET", "HEAD", "OPTIONS"].includes(req.method) ? undefined : body,
  });
  const r = (await route(request, store, KEY, req.socket.remoteAddress)) ?? json({ error: "This is the OOTRR seed log." }, 404);
  res.writeHead(r.status, Object.fromEntries(r.headers));
  res.end(Buffer.from(await r.arrayBuffer()));
});

server.listen(PORT, "127.0.0.1", () => console.log(`seed log on http://127.0.0.1:${PORT} (read key ${KEY})`));
