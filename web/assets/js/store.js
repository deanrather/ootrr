import { defaults, sanitize } from "./rules.js";
import { default_rolls, RANDOM_GATES } from "./meta.js";

const KEY = "ootrr.v1";
const RKEY = "ootrr.result";

export const state = {
  schema: null,
  info: null,
  vals: {},
  rolls: default_rolls(),
  rolled_summary: [],
  seed: "",
  plando: [],
  paths: { game: "", update: "", mod: "", merge: "", name: "0_OOTRR-<seed>", host: "eden" },
  include_update: false,
  cosmetic: { music: "off", sfx: "off", seed: "", title: true, parts: {}, locks: {}, reroll: false, style: "random" },
  game_check: null,
  mod_check: null,
  result: null,
  hide_spoiler: false,
  spoiler_log: true,
  race_seed: false,
  delete_others: false,
};

const subs = new Set();

export function on_change(fn) {
  subs.add(fn);
  return () => subs.delete(fn);
}

function put(store, key, v) {
  try {
    store.setItem(key, JSON.stringify(v));
  } catch {
    return;
  }
}

function take(store, key) {
  try {
    return JSON.parse(store.getItem(key) || "null");
  } catch {
    return null;
  }
}

export function save() {
  put(localStorage, KEY, { vals: state.vals, rolls: state.rolls, seed: state.seed, plando: state.plando, paths: state.paths, cosmetic: state.cosmetic, hide_spoiler: state.hide_spoiler, spoiler_log: state.spoiler_log, race_seed: state.race_seed, delete_others: state.delete_others, include_update: state.include_update });
  put(sessionStorage, RKEY, state.result);
}

export function touch() {
  for (const f of subs) f();
  save();
}

function restore_rolls(raw) {
  const out = default_rolls();
  if (!raw || typeof raw !== "object") return out;
  if (raw.gates && typeof raw.gates === "object") {
    for (const k of Object.keys(RANDOM_GATES)) {
      if (raw.gates[k] === true) out.gates[k] = true;
    }
  }
  if (["none", "random", "all", "custom"].includes(raw.hints_mode)) out.hints_mode = raw.hints_mode;
  if (["pick", "random"].includes(raw.start_songs_mode)) out.start_songs_mode = raw.start_songs_mode;
  if (Number.isInteger(raw.start_songs_count)) out.start_songs_count = Math.max(-1, Math.min(12, raw.start_songs_count));
  if (["pick", "random"].includes(raw.start_items_mode)) out.start_items_mode = raw.start_items_mode;
  if (Number.isInteger(raw.start_items_count)) out.start_items_count = Math.max(-1, Math.min(20, raw.start_items_count));
  if (Number.isInteger(raw.start_random_things)) out.start_random_things = Math.max(0, Math.min(20, raw.start_random_things));
  if (raw.unlocked && typeof raw.unlocked === "object") {
    for (const [k, v] of Object.entries(raw.unlocked).slice(0, 64)) {
      if (v === true) out.unlocked[k] = true;
    }
  }
  return out;
}

export function restore(schema) {
  state.schema = schema;
  const s = take(localStorage, KEY);
  state.vals = sanitize(schema, s && s.vals);
  state.vals.navi_return = "everywhere";
  state.rolls = restore_rolls(s && s.rolls);
  if (s && typeof s.seed === "string") state.seed = s.seed.slice(0, 100);
  if (s && typeof s.hide_spoiler === "boolean") state.hide_spoiler = s.hide_spoiler;
  if (s && typeof s.spoiler_log === "boolean") state.spoiler_log = s.spoiler_log;
  if (s && typeof s.race_seed === "boolean") state.race_seed = s.race_seed;
  if (s && typeof s.delete_others === "boolean") state.delete_others = s.delete_others;
  if (s && typeof s.include_update === "boolean") state.include_update = s.include_update;
  if (s && Array.isArray(s.plando)) {
    state.plando = s.plando
      .filter((p) => p && typeof p.location === "string" && typeof p.item === "string")
      .slice(0, 200)
      .map((p) => ({ location: p.location.slice(0, 120), item: p.item.slice(0, 120) }));
  }
  if (s && s.paths && typeof s.paths === "object") {
    for (const k of ["game", "update", "mod", "merge", "name", "host"]) {
      if (typeof s.paths[k] === "string") state.paths[k] = s.paths[k].slice(0, 1000);
    }
    state.paths.name = "0_OOTRR-<seed>";
    state.paths.mod = "";
    if (!["eden", "hookshot", "longshot", "nx2navi"].includes(state.paths.host)) state.paths.host = "eden";
  }
  if (s && s.cosmetic && typeof s.cosmetic === "object") {
    if (["off", "grouped", "anywhere", "none"].includes(s.cosmetic.music)) state.cosmetic.music = s.cosmetic.music;
    if (["off", "grouped", "anywhere"].includes(s.cosmetic.sfx)) state.cosmetic.sfx = s.cosmetic.sfx;
    if (typeof s.cosmetic.seed === "string") state.cosmetic.seed = s.cosmetic.seed.slice(0, 64);
    if (typeof s.cosmetic.title === "boolean") state.cosmetic.title = s.cosmetic.title;
    restore_colors(s.cosmetic);
  }
  const r = take(sessionStorage, RKEY);
  if (r && typeof r.seed_text === "string") state.result = r;
  if (!state.vals) state.vals = defaults(schema);
}

export function color_groups() {
  const groups = new Map();
  for (const p of (state.info && state.info.color_parts) || []) {
    if (!groups.has(p.group)) groups.set(p.group, []);
    groups.get(p.group).push(p);
  }
  return groups;
}

const PICK = /^(random|#[0-9a-f]{6})$/;

function old_picks(o) {
  const out = {};
  const own = o.parts && typeof o.parts === "object" ? o.parts : {};
  const gs = o.groups && typeof o.groups === "object" ? o.groups : {};
  for (const [g, ps] of color_groups()) {
    const mode = g === "Other" ? "custom" : gs[g] || "original";
    for (const p of ps) {
      if (mode === "random") out[p.id] = "random";
      else if (mode === "custom" && typeof own[p.id] === "string" && PICK.test(own[p.id])) out[p.id] = own[p.id];
    }
  }
  return out;
}

function restore_colors(o) {
  const cos = state.cosmetic;
  const known = new Set(((state.info && state.info.color_parts) || []).map((p) => p.id));
  if (typeof o.reroll !== "boolean") {
    if (o.colors === "random" || o.colors === "shared") {
      cos.reroll = true;
      cos.style = o.colors;
    } else if (o.colors === "custom") cos.parts = old_picks(o);
    return;
  }
  cos.reroll = o.reroll;
  cos.style = o.style === "shared" ? "shared" : "random";
  if (o.parts && typeof o.parts === "object") {
    for (const [k, v] of Object.entries(o.parts).slice(0, 64)) if (known.has(k) && typeof v === "string" && PICK.test(v)) cos.parts[k] = v;
  }
  if (o.locks && typeof o.locks === "object") {
    for (const [k, v] of Object.entries(o.locks).slice(0, 64)) if (known.has(k) && v === true) cos.locks[k] = true;
  }
}

export function color_request(cos) {
  const parts = cos.parts || {};
  const out = {};
  if (cos.reroll) {
    for (const [k, v] of Object.entries(cos.locks || {})) if (v) out[k] = parts[k] || "original";
    return { colors: cos.style === "shared" ? "shared" : "random", color_parts: out };
  }
  for (const [k, v] of Object.entries(parts)) if (PICK.test(v)) out[k] = v;
  return { colors: Object.keys(out).length ? "custom" : "off", color_parts: out };
}
