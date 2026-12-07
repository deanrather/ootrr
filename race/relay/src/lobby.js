// The race lobby itself: players, ready checks, the race clock and progress.
// It knows nothing about Cloudflare or Node. A host (worker.js on Cloudflare,
// dev.mjs on a computer) gives it an `io` that sends messages to connections,
// lists them and saves the lobby, and calls in when something happens.
//
// What a lobby lets others see (the host's `share` setting) is enforced here:
// a hidden field is never sent, so it cannot be read from the browser either.

import { readRaceFile } from "../../page/racefile.js";

/** An error to show the person who caused it, as it is. */
export class UserError extends Error {}

export const CODE_ALPHABET = "ABCDEFGHJKMNPQRSTUVWXYZ23456789"; // no 0/O, 1/I/L
export const CODE_LENGTH = 5;
export const CATEGORIES = ["checks", "items", "rewards"];

const LIMITS = {
  name: 24,
  lobbyName: 40,
  password: 64,
  racers: 64,
  people: 200,
  url: 200,
  hash: 160, // five icon names fit ("Gold Skulltula Token, Megaton Hammer, ...")
  count: 9999,
};
const COUNTDOWNS = [5, 10, 15, 30, 60];
const PASSWORD_TRIES = 5; // per address, then a lockout
const PASSWORD_LOCK_MS = 60_000;

export function newCode() {
  const bytes = crypto.getRandomValues(new Uint8Array(CODE_LENGTH));
  let code = "";
  for (const b of bytes) code += CODE_ALPHABET[b % CODE_ALPHABET.length];
  return code;
}

export function normalizeCode(code) {
  const c = String(code ?? "").trim().toUpperCase();
  if (c.length !== CODE_LENGTH) return null;
  for (const ch of c) if (!CODE_ALPHABET.includes(ch)) return null;
  return c;
}

export function newToken(bytes = 18) {
  const b = crypto.getRandomValues(new Uint8Array(bytes));
  return btoa(String.fromCharCode(...b)).replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "");
}

async function hashPassword(password, salt) {
  const data = new TextEncoder().encode(`${salt}:${password}`);
  const digest = await crypto.subtle.digest("SHA-256", data);
  return [...new Uint8Array(digest)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

function cleanText(value, max) {
  return String(value ?? "")
    .replace(/[\u0000-\u001f\u007f]/g, "")
    .trim()
    .slice(0, max);
}

function cleanUrl(value) {
  const s = cleanText(value, LIMITS.url);
  if (!s) return "";
  try {
    const u = new URL(s);
    return u.protocol === "https:" || u.protocol === "http:" ? u.href : "";
  } catch {
    return "";
  }
}

function cleanShare(share, fallback) {
  const out = { ...fallback };
  if (share && typeof share === "object") {
    for (const k of CATEGORIES) if (typeof share[k] === "boolean") out[k] = share[k];
  }
  return out;
}

function cleanCount(n) {
  const v = Math.floor(Number(n));
  return Number.isFinite(v) ? Math.max(0, Math.min(LIMITS.count, v)) : null;
}

/** A progress report from a tracker or the page, kept to what the lobby understands. */
export function cleanProgress(body) {
  const out = {};
  if (!body || typeof body !== "object") return out;
  for (const k of CATEGORIES) {
    const p = body[k];
    if (p == null) continue;
    const done = cleanCount(typeof p === "object" ? p.done : p);
    if (done == null) continue;
    const total = typeof p === "object" ? cleanCount(p.total) : null;
    out[k] = total ? { done: Math.min(done, total), total } : { done };
  }
  // The 64-character hash or the icon names, as text or a list of names.
  const hash = Array.isArray(body.hash) ? body.hash.filter((x) => typeof x === "string").join(", ") : body.hash;
  if (typeof hash === "string") out.hash = cleanText(hash, LIMITS.hash);
  return out;
}

const sameName = (a, b) => a.toLocaleLowerCase() === b.toLocaleLowerCase();

/** A race file the host uploaded, checked like the app checks it. Throws a UserError when it is not one. */
async function checkRace(text) {
  const r = await readRaceFile(text);
  if (r.error) throw new UserError(r.error);
  const f = r.file;
  return { text: f.text, summary: { hash: f.hash, icons: f.icons, generator: f.generator, game: f.game } };
}

export class LobbyCore {
  /**
   * @param data the saved lobby (from LobbyCore.create)
   * @param io {send(conn, msg), conns(): conn[], pidOf(conn), setPid(conn, pid),
   *            close(conn, code, reason), save(data, {soon}), listed(entry|null), now()}
   */
  constructor(data, io) {
    this.data = data;
    this.io = io;
    this.failures = new Map(); // address -> {count, until}
    this.progressTimes = new Map(); // pid -> last report time
  }

  static async create(opts, now) {
    const name = cleanText(opts?.name, LIMITS.lobbyName) || "Race";
    const password = cleanText(opts?.password, LIMITS.password);
    const salt = newToken(12);
    const race = opts?.raceFile ? await checkRace(opts.raceFile) : null;
    const data = {
      v: 1,
      code: opts.code,
      name,
      public: !password && opts?.public !== false,
      salt,
      pwHash: password ? await hashPassword(password, salt) : null,
      hostKey: newToken(),
      createdAt: now,
      updatedAt: now,
      settings: {
        share: cleanShare(opts?.share, { checks: true, items: true, rewards: true }),
        racetime: cleanUrl(opts?.racetime),
        race: race?.summary ?? null,
        countdown: COUNTDOWNS.includes(opts?.countdown) ? opts.countdown : 10,
      },
      // The race file's text, sent to each person once (on joining, or when the host changes it),
      // not in every update like the summary in settings.race.
      raceText: race?.text ?? null,
      state: "open", // open | running | finished (running with startAt in the future is the countdown)
      startAt: null,
      endedAt: null,
      players: {},
    };
    return data;
  }

  // ---- what the outside sees -------------------------------------------

  get code() {
    return this.data.code;
  }

  online(pid) {
    return this.io.conns().some((c) => this.io.pidOf(c) === pid);
  }

  racers() {
    return Object.values(this.data.players).filter((p) => p.role === "racer" && !p.left);
  }

  /** The entry for the public lobby list, or null when the lobby is not listed. */
  listing() {
    const d = this.data;
    if (!d.public) return null;
    return {
      code: d.code,
      name: d.name,
      state: d.state,
      startAt: d.startAt,
      racers: this.racers().length,
      people: this.io.conns().length,
      racetime: d.settings.racetime,
      createdAt: d.createdAt,
      updatedAt: d.updatedAt,
    };
  }

  /** What anyone may know before joining. */
  info() {
    const d = this.data;
    return {
      code: d.code,
      name: d.name,
      public: d.public,
      password: !!d.pwHash,
      state: d.state,
      racers: this.racers().length,
    };
  }

  snapshotFor(pid) {
    const d = this.data;
    const share = d.settings.share;
    const now = this.io.now();
    const players = Object.values(d.players)
      .filter((p) => !p.left || p.role === "racer")
      .map((p) => {
        const mine = p.pid === pid;
        const progress = {};
        for (const k of CATEGORIES) if ((share[k] || mine) && p.progress[k]) progress[k] = p.progress[k];
        if (p.progress.hash) progress.hash = p.progress.hash;
        return {
          pid: p.pid,
          name: p.name,
          role: p.role,
          host: p.host,
          ready: p.ready,
          online: this.online(p.pid),
          left: !!p.left,
          tracker: p.trackerAt != null && now - p.trackerAt < 120_000,
          progress,
          finishedAt: p.finishedAt,
          forfeit: !!p.forfeit,
        };
      });
    return {
      code: d.code,
      name: d.name,
      public: d.public,
      password: !!d.pwHash,
      settings: d.settings,
      state: d.state,
      startAt: d.startAt,
      endedAt: d.endedAt,
      now,
      players,
    };
  }

  broadcast() {
    for (const c of this.io.conns()) {
      const pid = this.io.pidOf(c);
      if (pid) this.io.send(c, { type: "state", lobby: this.snapshotFor(pid) });
    }
  }

  changed({ soon = false, listing = true } = {}) {
    this.data.updatedAt = this.io.now();
    this.io.save(this.data, { soon });
    if (listing) this.io.listed(this.listing());
    this.broadcast();
  }

  error(conn, code, message) {
    this.io.send(conn, { type: "error", code, message });
  }

  // ---- connections --------------------------------------------------------

  async join(conn, msg, address = "") {
    const d = this.data;
    const now = this.io.now();
    let player = msg.token ? Object.values(d.players).find((p) => p.token === msg.token) : null;

    if (!player) {
      if (d.pwHash) {
        const f = this.failures.get(address);
        if (f && f.until > now) return this.error(conn, "locked", "Too many wrong passwords. Wait a minute and try again.");
        const ok = (await hashPassword(cleanText(msg.password, LIMITS.password), d.salt)) === d.pwHash;
        if (!ok) {
          const count = (f && f.until > now ? 0 : f?.count ?? 0) + 1;
          this.failures.set(address, { count: count >= PASSWORD_TRIES ? 0 : count, until: count >= PASSWORD_TRIES ? now + PASSWORD_LOCK_MS : 0 });
          return this.error(conn, "password", "Wrong password.");
        }
        this.failures.delete(address);
      }
      const name = cleanText(msg.name, LIMITS.name);
      if (!name) return this.error(conn, "name", "Pick a name first.");
      if (Object.values(d.players).some((p) => !p.left && sameName(p.name, name)))
        return this.error(conn, "name", `Someone in this lobby is already called ${name}.`);
      if (Object.keys(d.players).length >= LIMITS.people) return this.error(conn, "full", "This lobby is full.");
      let role = msg.role === "spectator" ? "spectator" : "racer";
      if (role === "racer" && (d.state !== "open" || this.racers().length >= LIMITS.racers)) role = "spectator";
      player = {
        pid: newToken(6),
        token: newToken(),
        feedKey: newToken(),
        name,
        role,
        host: false,
        ready: false,
        progress: {},
        trackerAt: null,
        finishedAt: null,
        forfeit: false,
        joinedAt: now,
      };
      d.players[player.pid] = player;
    } else if (player.left) {
      // Coming back after leaving: a racer keeps their result, everyone gets their name back.
      if (Object.values(d.players).some((p) => p !== player && !p.left && sameName(p.name, player.name)))
        return this.error(conn, "name", `Someone in this lobby is already called ${player.name}.`);
      player.left = false;
    }

    if (msg.hostKey && msg.hostKey === d.hostKey) {
      for (const p of Object.values(d.players)) p.host = false;
      player.host = true;
    }
    this.io.setPid(conn, player.pid);
    this.io.send(conn, {
      type: "welcome",
      you: { pid: player.pid, token: player.token, feedKey: player.feedKey },
      lobby: this.snapshotFor(player.pid),
      raceFile: d.raceText,
    });
    this.changed();
  }

  closed(conn) {
    // The player keeps their place: a reload or a dropped connection comes back with its token.
    this.broadcast();
    this.io.listed(this.listing());
  }

  // ---- messages -----------------------------------------------------------

  async message(conn, raw, address = "") {
    let msg;
    try {
      msg = typeof raw === "string" ? JSON.parse(raw) : raw;
    } catch {
      return this.error(conn, "bad", "Not JSON.");
    }
    if (!msg || typeof msg.type !== "string") return this.error(conn, "bad", "No message type.");
    if (msg.type === "ping") return this.io.send(conn, { type: "pong", now: this.io.now(), id: msg.id });
    if (msg.type === "join") return this.join(conn, msg, address);

    const pid = this.io.pidOf(conn);
    const me = pid && this.data.players[pid];
    if (!me || me.left) return this.error(conn, "join", "Join the lobby first.");

    const host = me.host;
    const handler = PLAYER[msg.type] ?? (host ? HOST[msg.type] : null);
    if (!handler) {
      if (HOST[msg.type]) return this.error(conn, "host", "Only the host can do that.");
      return this.error(conn, "bad", `Unknown message ${msg.type}.`);
    }
    const err = await handler.call(this, me, msg, conn);
    if (typeof err === "string") this.error(conn, "refused", err);
  }

  /** A progress report sent over HTTP by a tracker with the player's feed key. */
  feed(feedKey, body) {
    const me = feedKey && Object.values(this.data.players).find((p) => p.feedKey === feedKey);
    if (!me) return { status: 403, error: "Unknown tracker key." };
    const err = this.setProgress(me, body, true);
    if (err) return { status: 429, error: err };
    return { status: 204 };
  }

  setProgress(me, body, tracker) {
    const now = this.io.now();
    const last = this.progressTimes.get(me.pid) ?? 0;
    if (now - last < 200) return "Too many progress reports. Send at most a few a second.";
    this.progressTimes.set(me.pid, now);
    const p = cleanProgress(body);
    me.progress = { ...me.progress, ...p };
    if (tracker) me.trackerAt = now;
    this.changed({ soon: true, listing: false });
    return null;
  }

  checkFinished() {
    const d = this.data;
    if (d.state !== "running") return;
    const racers = this.racers();
    if (racers.length && racers.every((p) => p.finishedAt != null || p.forfeit)) {
      d.state = "finished";
      d.endedAt = this.io.now();
    }
  }
}

const PLAYER = {
  ready(me, msg) {
    if (this.data.state !== "open") return "The race has already started.";
    if (me.role !== "racer") return "Spectators do not ready up.";
    me.ready = !!msg.ready;
    this.changed({ listing: false });
  },
  role(me, msg) {
    if (this.data.state !== "open") return "Roles are fixed once the race starts.";
    const role = msg.role === "spectator" ? "spectator" : "racer";
    if (role === "racer" && me.role !== "racer" && this.racers().length >= LIMITS.racers) return "There are already enough racers.";
    me.role = role;
    me.ready = false;
    this.changed();
  },
  rename(me, msg) {
    const name = cleanText(msg.name, LIMITS.name);
    if (!name) return "Pick a name.";
    if (Object.values(this.data.players).some((p) => p !== me && !p.left && sameName(p.name, name)))
      return `Someone in this lobby is already called ${name}.`;
    me.name = name;
    this.changed({ listing: false });
  },
  progress(me, msg) {
    if (me.role !== "racer") return "Only racers report progress.";
    return this.setProgress(me, msg.progress, false) ?? undefined;
  },
  done(me) {
    const d = this.data;
    const now = this.io.now();
    if (me.role !== "racer") return "Only racers finish.";
    if (d.state !== "running" || now < d.startAt) return "The race is not running.";
    if (me.finishedAt != null || me.forfeit) return "You are already done.";
    me.finishedAt = now - d.startAt;
    this.checkFinished();
    this.changed();
  },
  forfeit(me) {
    const d = this.data;
    if (me.role !== "racer") return "Only racers forfeit.";
    if (d.state !== "running") return "The race is not running.";
    if (me.finishedAt != null || me.forfeit) return "You are already done.";
    me.forfeit = true;
    this.checkFinished();
    this.changed();
  },
  undo(me) {
    const d = this.data;
    if (me.finishedAt == null && !me.forfeit) return "Nothing to undo.";
    if (d.state === "finished" && d.endedAt != null && this.io.now() - d.endedAt > 5 * 60_000)
      return "The race ended over five minutes ago.";
    me.finishedAt = null;
    me.forfeit = false;
    if (d.state === "finished") {
      d.state = "running";
      d.endedAt = null;
    }
    this.changed();
  },
  leave(me, msg, conn) {
    const d = this.data;
    if (d.state === "open" || me.role === "spectator") delete d.players[me.pid];
    else me.left = true;
    if (me.host) {
      // Hand the lobby to whoever has been here longest and is still connected.
      const next = Object.values(d.players)
        .filter((p) => !p.left && this.online(p.pid) && p !== me)
        .sort((a, b) => a.joinedAt - b.joinedAt)[0];
      me.host = false;
      if (next) next.host = true;
    }
    this.io.setPid(conn, null);
    this.io.send(conn, { type: "left" });
    this.checkFinished();
    this.changed();
  },
};

const HOST = {
  async settings(me, msg) {
    const d = this.data;
    const s = msg.settings ?? {};
    // The seed first: a file that is refused leaves every setting as it was.
    // raceFile: the text of a race file, or null to take the seed away.
    let race;
    if (s.raceFile !== undefined) {
      if (d.state !== "open") return "The seed can only change before the race starts.";
      try {
        race = s.raceFile ? await checkRace(s.raceFile) : null;
      } catch (e) {
        if (e instanceof UserError) return e.message;
        throw e;
      }
    }
    if (s.name != null) d.name = cleanText(s.name, LIMITS.lobbyName) || d.name;
    if (s.share != null) d.settings.share = cleanShare(s.share, d.settings.share);
    if (s.racetime != null) d.settings.racetime = cleanUrl(s.racetime);
    if (COUNTDOWNS.includes(s.countdown)) d.settings.countdown = s.countdown;
    if (race !== undefined && (race?.text ?? null) !== d.raceText) {
      d.raceText = race?.text ?? null;
      d.settings.race = race?.summary ?? null;
      for (const c of this.io.conns()) if (this.io.pidOf(c)) this.io.send(c, { type: "seed", raceFile: d.raceText });
    }
    if (typeof s.password === "string") {
      const password = cleanText(s.password, LIMITS.password);
      d.pwHash = password ? await hashPassword(password, d.salt) : null;
      if (password) d.public = false;
    }
    if (typeof s.public === "boolean") d.public = s.public && !d.pwHash;
    this.changed();
  },
  start() {
    const d = this.data;
    if (d.state !== "open") return "The race has already started.";
    if (!this.racers().length) return "There are no racers.";
    d.state = "running";
    d.startAt = this.io.now() + d.settings.countdown * 1000;
    d.endedAt = null;
    this.changed();
  },
  end() {
    const d = this.data;
    if (d.state !== "running") return "The race is not running.";
    d.state = "finished";
    d.endedAt = this.io.now();
    this.changed();
  },
  reset() {
    const d = this.data;
    d.state = "open";
    d.startAt = null;
    d.endedAt = null;
    for (const [pid, p] of Object.entries(d.players)) {
      if (p.left) {
        delete d.players[pid];
        continue;
      }
      p.ready = false;
      p.progress = {};
      p.trackerAt = null;
      p.finishedAt = null;
      p.forfeit = false;
    }
    this.changed();
  },
  kick(me, msg) {
    const d = this.data;
    const target = d.players[msg.pid];
    if (!target || target === me) return "Nobody to remove.";
    delete d.players[target.pid];
    for (const c of this.io.conns()) {
      if (this.io.pidOf(c) === target.pid) {
        this.io.setPid(c, null);
        this.io.send(c, { type: "kicked" });
        this.io.close(c, 4000, "Removed by the host");
      }
    }
    this.checkFinished();
    this.changed();
  },
  promote(me, msg) {
    const target = this.data.players[msg.pid];
    if (!target || target.left || target === me) return "Nobody to make host.";
    me.host = false;
    target.host = true;
    this.changed({ listing: false });
  },
};
