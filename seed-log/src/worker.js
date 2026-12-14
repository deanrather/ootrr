// The seed log on Cloudflare: a Worker for the HTTP API and one Durable Object
// that holds every seed in its own SQLite database. The object prunes itself
// once a day.

import { DurableObject } from "cloudflare:workers";
import { SeedStore } from "./store.js";
import { route, json } from "./routes.js";

const DAY_MS = 86_400_000;

export default {
  async fetch(request, env) {
    const log = env.LOG.get(env.LOG.idFromName("global"));
    const store = {
      allow: (address) => log.allow(address),
      put: (r) => log.put(r),
      list: (q, limit) => log.list(q, limit),
      get: (id) => log.get(id),
      file: (id, kind) => log.file(id, kind),
    };
    const res = await route(request, store, env.READ_KEY ?? "", request.headers.get("CF-Connecting-IP") ?? "");
    return res ?? json({ error: "This is the OOTRR seed log. It takes seeds from the OOTRR web page." }, 404);
  },
};

export class SeedLog extends DurableObject {
  constructor(ctx, env) {
    super(ctx, env);
    const blob = (v) => (v instanceof Uint8Array ? v.buffer.slice(v.byteOffset, v.byteOffset + v.byteLength) : v);
    const sql = (q, ...args) => ctx.storage.sql.exec(q, ...args.map(blob)).toArray();
    this.store = new SeedStore(sql);
    ctx.blockConcurrencyWhile(async () => {
      if ((await ctx.storage.getAlarm()) == null) await ctx.storage.setAlarm(Date.now() + DAY_MS);
    });
  }
  allow(address) {
    return this.store.allow(address);
  }
  put(r) {
    return this.store.put(r);
  }
  list(q, limit) {
    return this.store.list(q, limit);
  }
  get(id) {
    return this.store.get(id);
  }
  file(id, kind) {
    return this.store.file(id, kind);
  }
  async alarm() {
    this.store.prune();
    await this.ctx.storage.setAlarm(Date.now() + DAY_MS);
  }
}
