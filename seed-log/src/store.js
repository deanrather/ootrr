// The seed log's storage, over one SQLite database: a Durable Object's own
// database on Cloudflare (worker.js), node:sqlite in dev.mjs. `sql(query, ...args)`
// runs one statement and returns its rows as plain objects.
//
// Each row is one Generate on the hosted page: what the seed was made from, its
// seed file and both spoilers, gzipped. Nothing about the player is kept.

export const KEEP_DAYS = 90;
export const PER_MINUTE = 20; // uploads one address may make in a minute
const DAY_MS = 86_400_000;
const ALPHABET = "0123456789ABCDEFGHJKMNPQRSTVWXYZ"; // Crockford base 32

export const SCHEMA = `CREATE TABLE IF NOT EXISTS seeds (
  id TEXT PRIMARY KEY,
  created INTEGER NOT NULL,
  seed TEXT NOT NULL,
  settings_string TEXT NOT NULL,
  checksum TEXT NOT NULL,
  version TEXT NOT NULL,
  generator TEXT NOT NULL,
  built_from TEXT NOT NULL,
  race INTEGER NOT NULL,
  record TEXT NOT NULL,
  seed_file BLOB NOT NULL,
  spoiler BLOB,
  page_spoiler BLOB
);
CREATE INDEX IF NOT EXISTS seeds_created ON seeds (created);`;

export function newId() {
  const b = crypto.getRandomValues(new Uint8Array(8));
  return [...b].map((x) => ALPHABET[x & 31]).join("");
}

/** A report code as a player may type it: any case, with or without the dash, O for 0, I or L for 1. */
export function normalizeId(text) {
  const t = String(text ?? "").toUpperCase().replace(/[\s-]/g, "").replace(/O/g, "0").replace(/[IL]/g, "1");
  return /^[0-9A-HJKMNP-TV-Z]{8}$/.test(t) ? t : null;
}

export const showId = (id) => `${id.slice(0, 4)}-${id.slice(4)}`;

export async function gzip(text) {
  const s = new Blob([text]).stream().pipeThrough(new CompressionStream("gzip"));
  return new Uint8Array(await new Response(s).arrayBuffer());
}

export async function gunzip(bytes) {
  const s = new Blob([bytes]).stream().pipeThrough(new DecompressionStream("gzip"));
  return new Response(s).text();
}

const bytesOf = (v) => (v == null ? null : v instanceof Uint8Array ? v : new Uint8Array(v));

export class SeedStore {
  constructor(sql, now = () => Date.now()) {
    this.sql = sql;
    this.now = now;
    this.recent = new Map(); // address -> [minute, count], in memory only
    for (const q of SCHEMA.split(";").map((x) => x.trim()).filter(Boolean)) sql(q);
  }

  /** False when this address has sent too many seeds this minute. The address is never stored. */
  allow(address) {
    const minute = Math.floor(this.now() / 60_000);
    const [m, n] = this.recent.get(address) ?? [minute, 0];
    const count = m === minute ? n + 1 : 1;
    if (this.recent.size > 10_000) this.recent.clear();
    this.recent.set(address, [minute, count]);
    return count <= PER_MINUTE;
  }

  async put(r) {
    let id = newId();
    while (this.sql("SELECT id FROM seeds WHERE id = ?", id).length) id = newId();
    const record = {
      plando: r.plando,
      warnings: r.warnings,
      spoiler_requested: r.spoiler_requested,
      page: r.page,
    };
    this.sql(
      "INSERT INTO seeds (id, created, seed, settings_string, checksum, version, generator, built_from, race, record, seed_file, spoiler, page_spoiler) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
      id,
      this.now(),
      r.seed,
      r.settings_string,
      r.checksum,
      r.version,
      r.generator,
      r.built_from,
      r.race ? 1 : 0,
      JSON.stringify(record),
      await gzip(r.seed_file),
      r.spoiler ? await gzip(r.spoiler) : null,
      r.page_spoiler ? await gzip(r.page_spoiler) : null,
    );
    return id;
  }

  row(r) {
    return {
      id: r.id,
      code: showId(r.id),
      time: new Date(r.created).toISOString(),
      seed: r.seed,
      settings_string: r.settings_string,
      checksum: r.checksum,
      version: r.version,
      generator: r.generator,
      built_from: r.built_from,
      race: !!r.race,
      spoiler: !!r.has_spoiler,
      page_spoiler: !!r.has_page_spoiler,
    };
  }

  list(query, limit) {
    const cols = "id, created, seed, settings_string, checksum, version, generator, built_from, race, spoiler IS NOT NULL AS has_spoiler, page_spoiler IS NOT NULL AS has_page_spoiler";
    const n = Math.max(1, Math.min(200, Number(limit) || 50));
    const q = String(query ?? "").trim();
    const rows = q
      ? this.sql(
          `SELECT ${cols} FROM seeds WHERE id = ? OR instr(lower(seed), lower(?)) > 0 OR checksum LIKE ? OR settings_string = ? ORDER BY created DESC LIMIT ?`,
          normalizeId(q) ?? "",
          q,
          `${q.toLowerCase()}%`,
          q,
          n,
        )
      : this.sql(`SELECT ${cols} FROM seeds ORDER BY created DESC LIMIT ?`, n);
    return rows.map((r) => this.row(r));
  }

  get(id) {
    const r = this.sql(
      "SELECT id, created, seed, settings_string, checksum, version, generator, built_from, race, record, spoiler IS NOT NULL AS has_spoiler, page_spoiler IS NOT NULL AS has_page_spoiler FROM seeds WHERE id = ?",
      id,
    )[0];
    return r ? { ...this.row(r), ...JSON.parse(r.record) } : null;
  }

  /** One stored text: "seed_file", "spoiler" or "page_spoiler". */
  async file(id, kind) {
    if (!["seed_file", "spoiler", "page_spoiler"].includes(kind)) return null;
    const r = this.sql(`SELECT ${kind} AS b FROM seeds WHERE id = ?`, id)[0];
    const b = r && bytesOf(r.b);
    return b ? gunzip(b) : null;
  }

  /** Deletes what is older than KEEP_DAYS; returns how many rows went. */
  prune() {
    const cut = this.now() - KEEP_DAYS * DAY_MS;
    const n = this.sql("SELECT count(*) AS n FROM seeds WHERE created < ?", cut)[0].n;
    if (n) this.sql("DELETE FROM seeds WHERE created < ?", cut);
    return Number(n);
  }
}
