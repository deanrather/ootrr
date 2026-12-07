// The race relay on Cloudflare: a Worker for the HTTP API, one Durable Object
// per lobby (named by its code) and one Directory object for the lobby list.
// Lobby sockets use the hibernation API, so an idle lobby costs nothing.

import { DurableObject } from "cloudflare:workers";
import { LobbyCore } from "./lobby.js";
import { DirectoryCore } from "./directory.js";
import { route, json } from "./routes.js";

const IDLE_MS = 2 * 3600_000; // a lobby nobody is connected to is deleted after this long
const CHECK_MS = 3600_000;
const SAVE_SOON_MS = 3000;
const MAX_MESSAGE = 40000; // room for a race file in a settings message

const directory = (env) => env.DIRECTORY.get(env.DIRECTORY.idFromName("global"));
const lobby = (env, code) => env.LOBBY.get(env.LOBBY.idFromName(code));

export default {
  async fetch(request, env) {
    const backend = {
      list: () => directory(env).list(),
      async create(opts) {
        const code = await directory(env).reserve();
        return lobby(env, code).init(code, opts ?? {});
      },
      info: (code) => lobby(env, code).info(),
      feed: (code, key, body) => lobby(env, code).feed(key, body),
      websocket: (code, req) => lobby(env, code).fetch(req),
    };
    const res = await route(request, backend);
    return res ?? json({ error: "This is the OOTRR race relay. The lobby page is served elsewhere." }, 404);
  },
};

export class Directory extends DurableObject {
  constructor(ctx, env) {
    super(ctx, env);
    this.core = new DirectoryCore(ctx.storage);
  }
  reserve() {
    return this.core.reserve();
  }
  update(code, entry) {
    return this.core.update(code, entry);
  }
  remove(code) {
    return this.core.remove(code);
  }
  list() {
    return this.core.list();
  }
}

export class Lobby extends DurableObject {
  constructor(ctx, env) {
    super(ctx, env);
    this.core = null;
    this.saveTimer = null;
    this.lastListing = undefined;
    // The page's keep-alive, answered without waking the lobby.
    ctx.setWebSocketAutoResponse(new WebSocketRequestResponsePair("ping", "pong"));
    ctx.blockConcurrencyWhile(async () => {
      const data = await ctx.storage.get("lobby");
      if (data) this.core = new LobbyCore(data, this.io());
    });
  }

  io() {
    return {
      send: (ws, msg) => {
        try {
          ws.send(JSON.stringify(msg));
        } catch {}
      },
      conns: () => this.ctx.getWebSockets().filter((ws) => ws.readyState === 1),
      pidOf: (ws) => ws.deserializeAttachment()?.pid ?? null,
      setPid: (ws, pid) => ws.serializeAttachment({ ...(ws.deserializeAttachment() ?? {}), pid }),
      close: (ws, code, reason) => {
        try {
          ws.close(code, reason);
        } catch {}
      },
      save: (data, { soon }) => this.save(data, soon),
      listed: (entry) => this.list(entry),
      now: () => Date.now(),
    };
  }

  save(data, soon) {
    if (soon) {
      this.saveTimer ??= setTimeout(() => {
        this.saveTimer = null;
        this.ctx.storage.put("lobby", this.core.data);
      }, SAVE_SOON_MS);
      return;
    }
    if (this.saveTimer) clearTimeout(this.saveTimer);
    this.saveTimer = null;
    this.ctx.storage.put("lobby", data);
  }

  list(entry) {
    // Only tell the directory when what it shows changes.
    const key = entry ? JSON.stringify({ ...entry, updatedAt: 0 }) : null;
    if (key === this.lastListing) return;
    this.lastListing = key;
    this.ctx.waitUntil(directory(this.env).update(this.core.code, entry));
  }

  async init(code, opts) {
    if (this.core) throw new Error("lobby exists");
    const data = await LobbyCore.create({ ...opts, code }, Date.now());
    this.core = new LobbyCore(data, this.io());
    await this.ctx.storage.put("lobby", data);
    await directory(this.env).update(code, this.core.listing());
    await this.ctx.storage.setAlarm(Date.now() + CHECK_MS);
    return { code, hostKey: data.hostKey };
  }

  info() {
    return this.core ? this.core.info() : null;
  }

  feed(key, body) {
    return this.core ? this.core.feed(key, body) : null;
  }

  async fetch(request) {
    if (!this.core) return json({ error: "No such lobby." }, 404);
    const pair = new WebSocketPair();
    const [client, server] = Object.values(pair);
    this.ctx.acceptWebSocket(server);
    server.serializeAttachment({ pid: null, address: request.headers.get("CF-Connecting-IP") ?? "" });
    return new Response(null, { status: 101, webSocket: client });
  }

  async webSocketMessage(ws, message) {
    if (!this.core) return ws.close(4004, "No such lobby");
    if (typeof message !== "string" || message.length > MAX_MESSAGE) return this.core.error(ws, "bad", "Message too big.");
    await this.core.message(ws, message, ws.deserializeAttachment()?.address ?? "");
  }

  async webSocketClose(ws) {
    try {
      ws.close();
    } catch {}
    this.core?.closed(ws);
  }

  async webSocketError(ws) {
    this.core?.closed(ws);
  }

  async alarm() {
    if (!this.core) return;
    const now = Date.now();
    if (this.ctx.getWebSockets().length === 0 && now - this.core.data.updatedAt > IDLE_MS) {
      await directory(this.env).remove(this.core.code);
      await this.ctx.storage.deleteAll();
      this.core = null;
      return;
    }
    // Still in use: keep the directory entry fresh and look again later.
    this.lastListing = undefined;
    this.list(this.core.listing());
    await this.ctx.storage.setAlarm(now + CHECK_MS);
  }
}
