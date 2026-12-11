// Which lobby codes are taken, and the list of public lobbies.
// `storage` is a Durable Object's storage on Cloudflare or a MapStorage in dev.

import { newCode } from "./lobby.js";

const STALE_MS = 26 * 3600_000; // a lobby that has not reported in this long is not listed
const FORGET_MS = 72 * 3600_000; // and its code is freed after this long

export class MapStorage {
  constructor() {
    this.map = new Map();
  }
  async get(key) {
    return structuredClone(this.map.get(key));
  }
  async put(key, value) {
    this.map.set(key, structuredClone(value));
  }
  async delete(key) {
    return this.map.delete(key);
  }
  async list({ prefix = "" } = {}) {
    return new Map([...this.map].filter(([k]) => k.startsWith(prefix)).map(([k, v]) => [k, structuredClone(v)]));
  }
}

export class DirectoryCore {
  constructor(storage, now = () => Date.now()) {
    this.storage = storage;
    this.now = now;
  }

  async reserve() {
    for (let i = 0; i < 50; i++) {
      const code = newCode();
      if (!(await this.storage.get(`l:${code}`))) {
        await this.storage.put(`l:${code}`, { code, public: false, updatedAt: this.now() });
        return code;
      }
    }
    throw new Error("no free lobby code");
  }

  /** entry: the lobby's listing, or null for an unlisted (private) lobby that is still alive. */
  async update(code, entry) {
    const now = this.now();
    await this.storage.put(`l:${code}`, entry ? { ...entry, code, public: true, updatedAt: now } : { code, public: false, updatedAt: now });
  }

  async remove(code) {
    await this.storage.delete(`l:${code}`);
  }

  async list() {
    const now = this.now();
    const out = [];
    for (const [key, e] of await this.storage.list({ prefix: "l:" })) {
      if (now - e.updatedAt > FORGET_MS) {
        await this.storage.delete(key);
        continue;
      }
      if (e.public && now - e.updatedAt < STALE_MS) out.push(e);
    }
    const order = { open: 0, running: 1, finished: 2 };
    out.sort((a, b) => (order[a.state] ?? 3) - (order[b.state] ?? 3) || b.createdAt - a.createdAt);
    return out.slice(0, 100);
  }
}
