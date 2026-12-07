// Run the race relay and the lobby page on this computer, with no Cloudflare
// account and no npm packages: `node race/relay/dev.mjs [--port 8787]`, then
// open http://localhost:8787/race/. Lobbies live in memory and go when it stops.
// It runs the same lobby code as the worker, so it is also how to test changes.

import http from "node:http";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { join, normalize, extname, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { LobbyCore, normalizeCode } from "./src/lobby.js";
import { DirectoryCore, MapStorage } from "./src/directory.js";
import { route, json } from "./src/routes.js";

const here = dirname(fileURLToPath(import.meta.url));
const PAGE = join(here, "..", "page");
const args = process.argv.slice(2);
const PORT = Number(args[args.indexOf("--port") + 1]) || Number(process.env.PORT) || 8787;
const HOST = args.includes("--lan") ? "0.0.0.0" : "127.0.0.1";

const directory = new DirectoryCore(new MapStorage());
const lobbies = new Map(); // code -> {core, conns: Set}

function lobbyIo(entry) {
  return {
    send: (c, msg) => c.send(JSON.stringify(msg)),
    conns: () => [...entry.conns],
    pidOf: (c) => c.pid,
    setPid: (c, pid) => (c.pid = pid),
    close: (c, code, reason) => c.close(code, reason),
    save: () => {},
    listed: (listing) => directory.update(entry.core.code, listing),
    now: () => Date.now(),
  };
}

const backend = {
  list: () => directory.list(),
  async create(opts) {
    const code = await directory.reserve();
    const data = await LobbyCore.create({ ...opts, code }, Date.now());
    const entry = { conns: new Set() };
    entry.core = new LobbyCore(data, lobbyIo(entry));
    lobbies.set(code, entry);
    await directory.update(code, entry.core.listing());
    return { code, hostKey: data.hostKey };
  },
  info: (code) => lobbies.get(code)?.core.info() ?? null,
  feed: (code, key, body) => lobbies.get(code)?.core.feed(key, body) ?? null,
  websocket: () => json({ error: "Open this as a websocket." }, 426),
};

const TYPES = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".json": "application/json",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".md": "text/markdown; charset=utf-8",
  ".woff2": "font/woff2",
};

// The site's fonts, under the names the published site gives them (site/make.mjs).
const FONTS = join(here, "..", "..", "web", "assets", "fonts");
const FONT_FILES = {
  "inter.woff2": "inter-latin-wght-normal.woff2",
  "space-grotesk.woff2": "space-grotesk-latin-wght-normal.woff2",
  "jetbrains-mono.woff2": "jetbrains-mono-latin-wght-normal.woff2",
  "cinzel.woff2": "cinzel-latin-wght-normal.woff2",
  "garamond.woff2": "eb-garamond-latin-wght-normal.woff2",
};

// Laid out like the published site: the page at /race/, the fonts at /fonts/.
async function servePage(pathname, res) {
  if (pathname === "/" || pathname === "/race") return res.writeHead(302, { Location: "/race/" }).end();
  let file;
  if (pathname.startsWith("/fonts/")) {
    const name = FONT_FILES[pathname.slice(7)];
    if (!name) return res.writeHead(404).end("Not found");
    file = join(FONTS, name);
  } else if (pathname.startsWith("/race/")) {
    let rel = normalize(decodeURIComponent(pathname.slice(6))).replace(/^([/\\])+/, "");
    if (!rel || rel === "." || rel.endsWith("/") || rel.endsWith("\\")) rel = rel === "." ? "index.html" : rel + "index.html";
    file = join(PAGE, rel);
    if (!file.startsWith(PAGE)) return res.writeHead(403).end();
  } else return res.writeHead(404).end("Not found");
  try {
    const body = await readFile(file);
    res.writeHead(200, { "Content-Type": TYPES[extname(file)] ?? "application/octet-stream", "Cache-Control": "no-store" });
    res.end(body);
  } catch {
    res.writeHead(404).end("Not found");
  }
}

const server = http.createServer(async (req, res) => {
  const url = new URL(req.url, `http://${req.headers.host}`);
  const chunks = [];
  for await (const c of req) chunks.push(c);
  const body = chunks.length ? Buffer.concat(chunks) : undefined;
  const request = new Request(url, {
    method: req.method,
    headers: req.headers,
    body: req.method === "GET" || req.method === "HEAD" ? undefined : body,
  });
  const response = await route(request, backend);
  if (!response) return servePage(url.pathname, res);
  res.writeHead(response.status, Object.fromEntries(response.headers));
  res.end(Buffer.from(await response.arrayBuffer()));
});

// ---- a small websocket server (text frames only, which is all the page sends) ----

server.on("upgrade", (req, socket) => {
  const url = new URL(req.url, `http://${req.headers.host}`);
  const parts = url.pathname.split("/").filter(Boolean);
  const code = parts[0] === "api" && parts[1] === "lobbies" && parts[3] === "ws" ? normalizeCode(parts[2]) : null;
  const entry = code && lobbies.get(code);
  const key = req.headers["sec-websocket-key"];
  if (!entry || !key) {
    socket.end("HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n");
    return;
  }
  const accept = createHash("sha1").update(key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").digest("base64");
  socket.write(`HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`);
  socket.setNoDelay(true);

  let open = true;
  const frame = (opcode, payload) => {
    const len = payload.length;
    const head = len < 126 ? Buffer.from([0x80 | opcode, len]) : len < 65536 ? Buffer.alloc(4) : Buffer.alloc(10);
    if (len >= 126 && len < 65536) {
      head[0] = 0x80 | opcode;
      head[1] = 126;
      head.writeUInt16BE(len, 2);
    } else if (len >= 65536) {
      head[0] = 0x80 | opcode;
      head[1] = 127;
      head.writeBigUInt64BE(BigInt(len), 2);
    }
    socket.write(Buffer.concat([head, payload]));
  };
  const conn = {
    pid: null,
    send: (text) => open && frame(1, Buffer.from(text)),
    close: (code = 1000, reason = "") => {
      if (!open) return;
      const p = Buffer.alloc(2 + Buffer.byteLength(reason));
      p.writeUInt16BE(code, 0);
      p.write(reason, 2);
      frame(8, p);
      finish();
      socket.end();
    },
  };
  const address = req.socket.remoteAddress ?? "";
  entry.conns.add(conn);

  function finish() {
    if (!open) return;
    open = false;
    entry.conns.delete(conn);
    entry.core.closed(conn);
  }

  let buf = Buffer.alloc(0);
  let queue = Promise.resolve();
  socket.on("data", (data) => {
    buf = Buffer.concat([buf, data]);
    while (buf.length >= 2) {
      const opcode = buf[0] & 0x0f;
      const masked = buf[1] & 0x80;
      let len = buf[1] & 0x7f;
      let at = 2;
      if (len === 126) {
        if (buf.length < 4) return;
        len = buf.readUInt16BE(2);
        at = 4;
      } else if (len === 127) {
        if (buf.length < 10) return;
        len = Number(buf.readBigUInt64BE(2));
        at = 10;
      }
      const mask = masked ? buf.subarray(at, at + 4) : null;
      if (masked) at += 4;
      if (buf.length < at + len) return;
      const payload = Buffer.from(buf.subarray(at, at + len));
      buf = buf.subarray(at + len);
      if (mask) for (let i = 0; i < payload.length; i++) payload[i] ^= mask[i & 3];
      if (opcode === 1) {
        const text = payload.toString("utf8");
        if (text === "ping") {
          conn.send("pong");
          continue;
        }
        queue = queue.then(() =>
          text.length > 40000 ? entry.core.error(conn, "bad", "Message too big.") : entry.core.message(conn, text, address),
        );
      } else if (opcode === 8) {
        conn.close();
      } else if (opcode === 9) {
        frame(10, payload);
      }
    }
  });
  socket.on("close", finish);
  socket.on("error", finish);
});

server.listen(PORT, HOST, () => {
  console.log(`OOTRR race lobby: http://localhost:${PORT}/race/${HOST === "0.0.0.0" ? " (open to your network)" : ""}`);
});
