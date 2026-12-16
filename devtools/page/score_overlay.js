const TOKEN = "{{TOKEN}}";
const KINDS = [
  { id: "randomness", label: "Randomness" },
  { id: "difficulty", label: "Difficulty" },
];
const REACH = 10;
const UNDO = 300;
const ROWS = 20;
const CONTROLS = "button, input, select, textarea, label, [role=button], [contenteditable]";
const FREE = "#sc-pop, #sc-bar, nav, a[href], [type=search], #theme-pick, [for=theme-pick]";

const copy = (x) => (x === undefined || x === null ? null : JSON.parse(JSON.stringify(x)));
const same = (a, b) => JSON.stringify(a || null) === JSON.stringify(b || null);
const signed = (n) => (n > 0 ? `+${n}` : String(n));
const of = (scores, id, key) => (scores[id] && scores[id][key]) || {};
const near = (top, span) => Math.sign(top) * Math.floor((Math.abs(top) + Math.floor(span / 2)) / span);

export function shown(row) {
  let step = 1;
  for (let ten = 1; (row.max - row.min) / step > ROWS; ten *= 10) step = [2, 5, 10].map((n) => n * ten).find((n) => (row.max - row.min) / n <= ROWS) || step;
  const all = new Set([row.min, row.default, row.max]);
  for (let at = Math.ceil(row.min / step) * step; at <= row.max; at += step) all.add(at);
  return [...all].sort((a, b) => a - b);
}

export const spaced = (row) => shown(row).length <= row.max - row.min;

function point_at(ps, at) {
  const point = { at };
  const i = ps.findIndex((p) => p.at >= at);
  const b = ps[i < 0 ? ps.length - 1 : i];
  const a = i > 0 ? ps[i - 1] : b;
  for (const { id: k } of KINDS) {
    const from = (a && a[k]) || 0;
    const n = a === b ? from : from + near((at - a.at) * ((b[k] || 0) - from), b.at - a.at);
    if (n) point[k] = n;
  }
  return point;
}

function points(row, scores) {
  const held = scores[row.id] || [];
  const all = new Set([...shown(row), ...held.map((p) => p.at)]);
  return [...all].sort((a, b) => a - b).map((at) => copy(held.find((p) => p.at === at)) || point_at(held, at));
}

function kept(row, ps) {
  const usual = shown(row);
  return ps.every((p) => usual.includes(p.at) && KINDS.every((k) => !p[k.id])) ? null : ps;
}

const number_name = (row, n) => (row.min_label && n === row.min ? row.min_label : row.times ? `${n / row.times}x` : String(n));
export const one_line = (row) => ["multi", "list"].includes(row.kind) || (row.kind === "toggle" && !row.picks.some((p) => p.also.length));

function pick_line(row, scores, p) {
  const own = p.value === row.default ? {} : of(scores, row.id, p.value);
  const uid = [p.value, ...p.also.map((a) => a.id + a.value)].join("|");
  if (!p.also.length) return { uid, sid: row.id, key: p.value, name: p.name, tip: p.tip, v: own, base: {}, fixed: p.value === row.default };
  const [last, ...rest] = [...p.also].reverse();
  const base = {};
  for (const k of KINDS) base[k.id] = (own[k.id] || 0) + rest.reduce((n, a) => n + (of(scores, a.id, a.value)[k.id] || 0), 0);
  const top = of(scores, last.id, last.value);
  const v = top.skip ? { skip: true } : Object.fromEntries(KINDS.map((k) => [k.id, base[k.id] + (top[k.id] || 0)]));
  return { uid, sid: last.id, key: last.value, name: p.name, tip: p.tip, v, base, fixed: false };
}

export function lines(row, scores) {
  const held = scores[row.id];
  if (row.kind === "number") return points(row, scores).map((p) => ({ uid: `at${p.at}`, sid: row.id, key: p.at, name: number_name(row, p.at), tip: "", v: p, base: {}, fixed: p.at === row.default }));
  if (row.kind === "multi" || row.kind === "list") {
    const key = held ? Object.keys(held)[0] : row.default ? "unticked" : "each";
    return [{ uid: key, sid: row.id, key, name: key === "each" ? "each one ticked" : "each one un-ticked", tip: "", v: of(scores, row.id, key), base: {}, fixed: false }];
  }
  const all = row.picks.map((p) => pick_line(row, scores, p));
  return one_line(row) ? all.filter((l) => !l.fixed) : all;
}

function slot(row, scores, line) {
  if (row.kind === "number") {
    const next = points(row, scores);
    return { next, spot: next.find((p) => p.at === line.key) };
  }
  const next = copy(scores[line.sid]) || {};
  next[line.key] = next[line.key] || {};
  return { next, spot: next[line.key] };
}

export function set_score(row, scores, line, kind, n) {
  const { next, spot } = slot(row, scores, line);
  const left = n - (line.base[kind] || 0);
  if (left) spot[kind] = left;
  else delete spot[kind];
  return { id: line.sid, now: row.kind === "number" ? kept(row, next) : next };
}

export function take_out(row, scores, line) {
  const { next } = slot(row, scores, line);
  if (row.kind === "number") return { id: line.sid, now: kept(row, next.filter((p) => p.at !== line.key)) };
  next[line.key] = { skip: true };
  return { id: line.sid, now: next };
}

export function put_back(row, scores, line, before) {
  const { next } = slot(row, scores, line);
  next[line.key] = copy(before) || {};
  return { id: line.sid, now: next };
}

export function add_point(row, scores, at) {
  const ps = points(row, scores);
  if (!Number.isInteger(at) || at < row.min || at > row.max || ps.some((p) => p.at === at)) return null;
  return { id: row.id, now: [...ps, point_at(ps, at)].sort((x, y) => x.at - y.at) };
}

export function spreads(row, scores) {
  const all = points(row, scores).map((p) => p.at);
  const below = all.filter((at) => at < row.default);
  const above = all.filter((at) => at > row.default);
  const top = below.length > 1 ? { zero: row.default, end: row.min } : null;
  if (above.length > 1) return { top, bottom: { zero: row.default, end: row.max } };
  return { top, bottom: below.length > 1 ? { zero: row.min, end: below.at(-1) } : null };
}

export function spread(row, scores, { zero, end }, kind) {
  const ps = points(row, scores);
  const top = ps.find((p) => p.at === end)[kind] || 0;
  for (const p of ps) {
    if (p.at === row.default || (p.at - zero) * (end - zero) < 0 || Math.abs(p.at - zero) > Math.abs(end - zero)) continue;
    const n = near(top * Math.abs(p.at - zero), Math.abs(end - zero));
    if (n) p[kind] = n;
    else delete p[kind];
  }
  return { id: row.id, now: kept(row, ps) };
}

export function badge(row, scores, kind) {
  const ns = lines(row, scores).map((l) => (l.v.skip ? 0 : l.v[kind] || 0));
  const lo = Math.min(0, ...ns);
  const hi = Math.max(0, ...ns);
  return lo && hi ? `${lo}..${signed(hi)}` : lo || hi ? signed(lo || hi) : "";
}

export function together(most, rows) {
  const b = most.both;
  if (!b) return null;
  const names = most.clash.map((id) => rows.get(id)?.label || id);
  return { text: KINDS.map((k) => `${b[k.id]} ${k.label}`).join(" / "), why: names.length ? `Held back by: ${names.join(", ")}` : "" };
}

export function make_store(send) {
  const st = { rows: new Map(), scores: {}, done: new Set(), most: {}, top: 0, far: 0, message: "" };
  const listeners = [];
  const taken = new Map();
  let held = {};
  let ticked = new Set();
  let undo = [];
  let queue = [];
  let busy = null;
  let edits = 0;
  const tell = (why) => listeners.forEach((f) => f(why));

  function fill(j) {
    undo = undo.filter((u) => !u.id || same(held[u.id], j.scores[u.id]));
    st.rows = new Map(j.rows.map((r) => [r.id, r]));
    held = j.scores;
    st.scores = copy(j.scores);
    ticked = new Set(j.done);
    st.done = new Set(j.done);
    Object.assign(st, { most: j.most, top: j.top, far: j.far });
  }

  async function load() {
    const before = edits;
    const j = await send("GET", "/api/score");
    if (edits !== before) return;
    fill(j);
    tell("all");
  }

  function forget() {
    queue = [];
    undo = [];
    taken.clear();
  }

  async function refused(e) {
    forget();
    st.message = e.status === 409 || e.message === "" ? e.message : `Your last change was not saved. ${e.message}`;
    try {
      const j = await send("GET", "/api/score");
      forget();
      fill(j);
    } catch {
      forget();
      st.scores = copy(held);
      st.done = new Set(ticked);
    }
    tell("all");
  }

  async function run() {
    while (queue.length) {
      const job = queue.shift();
      try {
        await job();
      } catch (e) {
        await refused(e);
      }
    }
    busy = null;
  }
  const push = (job) => {
    edits += 1;
    queue.push(job);
    busy = busy || run();
  };

  function write({ id, now }) {
    const was = st.scores[id] || null;
    if (now) st.scores[id] = now;
    else delete st.scores[id];
    push(async () => {
      const j = await send("POST", "/api/score", { id, was, now });
      if (j.row) held[id] = j.row;
      else delete held[id];
      st.most = j.most;
      st.message = "";
      tell("totals");
    });
  }

  function tick(id, done) {
    if (done) st.done.add(id);
    else st.done.delete(id);
    push(async () => {
      ticked = new Set((await send("POST", "/api/score/done", { id, done })).done);
    });
  }

  function remember(step) {
    undo.push(step);
    if (undo.length > UNDO) undo.shift();
  }

  function change(row, next, why = "value") {
    if (!next || same(next.now, st.scores[next.id])) return;
    const ticks = !st.done.has(row.id);
    remember({ row: row.id, id: next.id, now: copy(st.scores[next.id]), ticks });
    write(next);
    if (ticks) tick(row.id, true);
    tell(why);
  }

  return Object.assign(st, {
    load,
    on: (f) => listeners.push(f),
    settled: async () => {
      while (busy) await busy;
    },
    idle: () => !busy,
    say(text) {
      st.message = text;
      tell("totals");
    },
    set: (row, line, kind, n) => change(row, set_score(row, st.scores, line, kind, n)),
    spread: (row, span, kind) => change(row, spread(row, st.scores, span, kind)),
    add: (row, at) => change(row, add_point(row, st.scores, at), "all"),
    remove(row, line) {
      taken.set(`${line.sid}|${line.key}`, copy(of(st.scores, line.sid, line.key)));
      change(row, take_out(row, st.scores, line), "all");
    },
    back: (row, line) => change(row, put_back(row, st.scores, line, taken.get(`${line.sid}|${line.key}`)), "all"),
    mark(id, done) {
      if (st.done.has(id) === done) return;
      remember({ row: id, mark: !done });
      tick(id, done);
      tell("value");
    },
    undo() {
      const step = undo.pop();
      if (!step) return;
      if (step.mark === undefined) write(step);
      if (step.ticks) tick(step.row, false);
      if (step.mark !== undefined) tick(step.row, step.mark);
      tell("all");
    },
  });
}

function el(tag, attrs, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs || {})) {
    if (v === null || v === undefined || v === false) continue;
    if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
    else e.setAttribute(k, v === true ? "" : v);
  }
  e.append(...kids.flat(9).filter((x) => x !== null && x !== undefined && x !== false));
  return e;
}

async function send(method, path, body) {
  const headers = { "X-OOTRR-Token": TOKEN };
  if (body) headers["Content-Type"] = "application/json";
  let res;
  try {
    res = await fetch(path, { method, headers, cache: "no-store", body: body && JSON.stringify(body) });
  } catch {
    throw new Error("DevTools does not answer. Is it still running?");
  }
  if (res.status === 401) throw new Error("DevTools was started again. Reload this page.");
  const j = await res.json().catch(() => ({}));
  if (!res.ok) throw Object.assign(new Error(j.error || `DevTools answered ${res.status}.`), { status: res.status });
  return j;
}

function slider(store, row, uid, kind, syncs) {
  const line = () => lines(row, store.scores).find((l) => l.uid === uid);
  const name = `${row.label}, ${line().name}, ${kind.label}`;
  const range = el("input", { type: "range", min: -REACH, max: REACH, step: 1, "aria-label": name, class: "sc-range" });
  const box = el("input", { type: "text", inputmode: "numeric", "aria-label": `${name}, exact number`, class: "sc-box" });
  const now = () => (line() && line().v[kind.id]) || 0;
  const quick = (text, what, next) => el("button", { type: "button", tabindex: -1, title: what, "aria-label": `${name}, ${what}`, class: "sc-quick", onclick: () => commit(next()) }, text);
  const steps = el("div", { class: "sc-steps" }, quick("▲", "up 1", () => Math.min(store.far, now() + 1)), quick("0", "set to 0", () => 0), quick("▼", "down 1", () => Math.max(-store.far, now() - 1)));
  const wrap = el("div", { class: `sc-val sc-${kind.id}` }, range, box, steps);
  const show = (n) => {
    const c = Math.max(-REACH, Math.min(REACH, n));
    range.value = String(c);
    wrap.style.setProperty("--a", `${Math.min(50, 50 + (c * 50) / REACH)}%`);
    wrap.style.setProperty("--b", `${Math.max(50, 50 + (c * 50) / REACH)}%`);
    wrap.classList.toggle("zero", n === 0);
    wrap.classList.toggle("beyond", Math.abs(n) > REACH);
    box.value = signed(n);
  };
  const commit = (n) => {
    if (n !== now()) store.set(row, line(), kind.id, n);
    show(now());
  };
  const read = () => Number(box.value.trim().replace("−", "-") || 0);
  const fits = (n) => Number.isInteger(n) && Math.abs(n) <= store.far;
  const draft = (n) => {
    syncs.draft = n === null ? null : { uid, kind: kind.id, n };
    syncs.forEach((f) => f());
  };
  const typed = () => {
    if (syncs.over) return;
    const n = read();
    draft(null);
    if (fits(n)) commit(n);
    else {
      show(now());
      store.say(`A score is a whole number from -${store.far} to ${store.far}.`);
    }
  };
  range.addEventListener("input", () => show(Number(range.value)));
  range.addEventListener("change", () => commit(Number(range.value)));
  range.addEventListener("dblclick", () => commit(0));
  box.addEventListener("focus", () => box.select());
  box.addEventListener("input", () => draft(fits(read()) ? read() : null));
  box.addEventListener("blur", typed);
  box.addEventListener("keydown", (e) => {
    if (e.key === "ArrowUp" || e.key === "ArrowDown") {
      e.preventDefault();
      typed();
      const n = now() + (e.key === "ArrowUp" ? 1 : -1);
      if (Math.abs(n) <= store.far) commit(n);
      box.select();
    }
    if (e.key === "Enter") {
      e.preventDefault();
      typed();
      store.mark(row.id, true);
      const all = [...document.querySelectorAll("#sc-pop .sc-box")];
      const next = all[all.indexOf(box) + 1];
      if (next) next.focus();
    }
  });
  syncs.push(() => {
    if (document.activeElement !== box) show(now());
  });
  show(now());
  return wrap;
}

function editor(store, row, syncs) {
  const all = lines(row, store.scores);
  const single = one_line(row);
  const block = el("section", { class: "sc-set" });
  const tick = el("button", { type: "button", class: "sc-tick", onclick: () => store.mark(row.id, !store.done.has(row.id)) }, "✓");
  const sync = () => {
    const yes = store.done.has(row.id);
    block.classList.toggle("done", yes);
    tick.classList.toggle("on", yes);
    tick.setAttribute("aria-pressed", String(yes));
    tick.title = yes ? "Done. Click to undo." : "Looks right: mark as done";
  };
  syncs.push(sync);
  sync();
  const x = (l) => el("button", { type: "button", class: "sc-x", title: "Take off this list", "aria-label": `Take off ${l.name}`, onclick: () => store.remove(row, l) }, "×");
  const sliders = (l) => KINDS.map((k) => slider(store, row, l.uid, k, syncs));
  const back = (l, text) => el("button", { type: "button", class: "sc-link", onclick: () => store.back(row, l) }, text);
  const head = (note) => el("div", { class: "sc-name" }, tick, el("b", null, row.label), note && el("i", null, note));
  const tip = row.tip && el("div", { class: "sc-desc" }, row.tip);
  if (single) {
    const l = all[0];
    const may = row.kind === "toggle";
    const note = may && l.name === "On" ? "" : l.name.toLowerCase();
    block.append(el("div", { class: "sc-row" }, head(note), l.v.skip ? el("div", { class: "sc-fixed" }, back(l, "Taken off. Put back")) : [sliders(l), may && x(l)]), tip || "");
    return block;
  }
  const spreader = (span, way) => {
    if (!span) return "";
    const { zero, end } = span;
    const far = zero !== row.default;
    const button = (k) => {
      const b = el("button", { type: "button", class: `sc-link sc-spread sc-${k.id}`, onclick: () => store.spread(row, span, k.id) });
      const show = () => {
        const l = all_now().find((l) => l.key === end);
        const d = syncs.draft;
        const n = d && d.uid === l.uid && d.kind === k.id ? d.n : l.v[k.id] || 0;
        b.textContent = !n ? `${way} Set all to 0` : far ? `${way} Spread 0 at ${number_name(row, zero)} to ${signed(n)} at ${number_name(row, end)}` : `${way} Spread 0 to ${signed(n)}`;
        b.title = `Fills every value from ${number_name(row, zero)} to ${number_name(row, end)}`;
        b.setAttribute("aria-label", `${row.label}, ${k.label}, spread from ${number_name(row, zero)} to ${number_name(row, end)}`);
      };
      syncs.push(show);
      show();
      return b;
    };
    return el("div", { class: "sc-row spread" }, el("span"), KINDS.map(button));
  };
  const all_now = () => lines(row, store.scores);
  const sides = row.kind === "number" ? spreads(row, store.scores) : {};
  block.append(el("div", { class: "sc-row head" }, head("")), tip || "", spreader(sides.top, "▼"));
  for (const l of all.filter((l) => !l.v.skip)) {
    block.append(el("div", { class: `sc-row opt${l.fixed ? " fixed" : ""}`, title: l.tip || null }, el("div", { class: "sc-name" }, el("span", null, l.name)), l.fixed ? el("div", { class: "sc-fixed" }, "default, always 0") : [sliders(l), (row.kind !== "number" || !shown(row).includes(l.key)) && x(l)]));
  }
  block.append(spreader(sides.bottom, "▲"));
  if (row.kind === "number" && spaced(row)) {
    const at = el("input", { type: "number", min: row.min, max: row.max, placeholder: `${row.min} to ${row.max}`, "aria-label": `New point for ${row.label}`, class: "sc-at" });
    const add = () => at.value !== "" && store.add(row, Number(at.value));
    at.addEventListener("keydown", (e) => e.key === "Enter" && add());
    block.append(el("div", { class: "sc-foot" }, at, el("button", { type: "button", class: "sc-link", onclick: add }, "+ point"), "Values that are not listed lie on a line between those that are."));
  }
  const gone = all.filter((l) => l.v.skip);
  if (gone.length) block.append(el("div", { class: "sc-foot" }, "Put back: ", gone.map((l) => back(l, l.name))));
  return block;
}

function overlay(store) {
  const root = document.documentElement;
  const main = document.querySelector("#main");
  const pop = el("div", { id: "sc-pop", role: "dialog", "aria-label": "Edit scores", hidden: true });
  const totals = el("div", { class: "sc-totals", role: "status" });
  const message = el("div", { class: "sc-message", role: "alert" });
  let open = "";
  let anchor = null;
  let syncs = [];
  const scoring = () => root.classList.contains("scoring");
  const shut = (t) => t instanceof Element && t.closest(CONTROLS) && !t.closest(FREE);
  const row_at = (t) => t instanceof Element && t.closest("#main .w[data-id]");

  function close() {
    pop.hidden = true;
    open = "";
    syncs = [];
    if (anchor) anchor.classList.remove("sc-open");
    anchor = null;
  }

  function place() {
    const r = anchor.getBoundingClientRect();
    const w = pop.offsetWidth;
    const right = r.right + 12;
    const left = r.left - w - 12;
    const x = right + w < innerWidth - 8 ? right : left > 8 ? left : Math.max(8, Math.min(r.left, innerWidth - w - 8));
    const beside = x >= r.right || x + w <= r.left;
    pop.style.left = `${x}px`;
    pop.style.top = `${Math.max(8, Math.min(beside ? r.top - 10 : r.bottom + 8, innerHeight - pop.offsetHeight - 70))}px`;
  }

  function draw() {
    const label = pop.contains(document.activeElement) ? document.activeElement.getAttribute("aria-label") : "";
    syncs.over = true;
    syncs = [];
    pop.replaceChildren(
      el("div", { class: "sc-keys" }, el("span"), KINDS.map((k) => el("span", { class: `sc-${k.id}` }, k.label)), el("button", { type: "button", class: "sc-x", "aria-label": "Close", onclick: close }, "×")),
      editor(store, store.rows.get(open), syncs),
    );
    const again = label && [...pop.querySelectorAll("[aria-label]")].find((e) => e.getAttribute("aria-label") === label);
    if (again) again.focus({ preventScroll: true });
    place();
  }

  function show(w) {
    if (!store.rows.has(w.dataset.id)) return;
    if (pop.contains(document.activeElement)) document.activeElement.blur();
    close();
    anchor = w;
    open = w.dataset.id;
    w.classList.add("sc-open");
    pop.hidden = false;
    draw();
    const first = pop.querySelector(".sc-box");
    if (first) first.focus({ preventScroll: true });
  }

  function badges() {
    const seen = new Set();
    for (const w of main.querySelectorAll(".w[data-id]")) {
      const row = store.rows.get(w.dataset.id);
      const line = w.querySelector(".wl");
      if (!row || !line || seen.has(row.id)) continue;
      seen.add(row.id);
      const done = store.done.has(row.id);
      w.classList.toggle("sc-done", done);
      const parts = KINDS.map((k) => ({ k, t: badge(row, store.scores, k.id) })).filter((x) => x.t);
      const want = `${parts.map((x) => x.k.id + x.t).join()}|${done}`;
      let b = line.querySelector(".sc-badge");
      if (b && b.dataset.want === want) continue;
      if (!b) line.append((b = el("span", { class: "sc-badge" })));
      b.dataset.want = want;
      b.replaceChildren(...(parts.length ? parts.map((x) => el("span", { class: `score-${x.k.id}` }, x.t)) : [el("span", { class: "none" }, "0")]), ...(done ? [el("span", { class: "ok" }, "✓")] : []));
    }
  }

  function bar() {
    const done = [...store.rows.keys()].filter((id) => store.done.has(id)).length;
    const both = together(store.most, store.rows);
    totals.replaceChildren(
      ...KINDS.map((k) => el("span", { class: `sc-${k.id}` }, `${k.label} `, el("b", null, String(store.most[k.id])), ` → ${store.top}`)),
      el("span", null, el("b", null, String(done)), ` of ${store.rows.size} done`),
      ...(both ? [el("span", { class: "sc-both" }, "Best of both in one seed: ", el("b", null, both.text), both.why && `. ${both.why}`)] : []),
    );
    message.textContent = store.message;
  }

  function update(why) {
    bar();
    badges();
    if (!open) return;
    if (!store.rows.has(open)) close();
    else if (why === "all") draw();
    else syncs.forEach((f) => f());
  }

  const toggle = (name, text, on, then) => {
    const box = el("input", { type: "checkbox" });
    box.checked = on;
    root.classList.toggle(name, on);
    box.addEventListener("change", () => {
      root.classList.toggle(name, box.checked);
      if (then) then();
    });
    return el("label", null, box, text);
  };

  function guard(e) {
    if (!scoring() || pop.contains(e.target)) return;
    const w = row_at(e.target);
    if (!w) {
      if (shut(e.target)) {
        e.preventDefault();
        e.stopPropagation();
      }
      if (e.type === "click" && !e.target.closest("#sc-bar") && document.contains(e.target)) close();
      return;
    }
    e.preventDefault();
    e.stopPropagation();
    if (e.type === "click") show(w);
  }

  function keys(e) {
    if ((e.ctrlKey || e.metaKey) && !e.shiftKey && e.key.toLowerCase() === "z") {
      if (!scoring()) return;
      e.preventDefault();
      if (pop.contains(document.activeElement)) document.activeElement.blur();
      store.undo();
      return;
    }
    if (!scoring()) return;
    if (e.key === "Escape") return close();
    const w = !pop.contains(e.target) && row_at(e.target);
    if (!(w || shut(e.target)) || e.ctrlKey || e.metaKey || ["Tab", "Shift", "Control", "Alt", "Meta"].includes(e.key)) return;
    e.preventDefault();
    e.stopPropagation();
    if (w && (e.key === "Enter" || e.key === " ")) show(w);
  }

  for (const type of ["pointerdown", "mousedown", "click"]) document.addEventListener(type, guard, true);
  document.addEventListener("keydown", keys, true);
  document.body.append(pop, el("div", { id: "sc-bar" }, toggle("scoring", "Edit scores", true, close), toggle("sc-dim", "Not done only", false), totals, message));
  store.on(update);
  update("all");
  new MutationObserver(() => {
    if (anchor && !document.contains(anchor)) close();
    badges();
  }).observe(main, { childList: true, subtree: true });
  window.addEventListener("resize", () => {
    if (anchor) place();
  });
  window.addEventListener("focus", () => {
    if (store.idle() && !pop.contains(document.activeElement)) store.load().catch(() => {});
  });
}

if (typeof document !== "undefined") {
  sessionStorage.setItem("ootrr.token", TOKEN);
  const store = make_store(send);
  store.load().then(
    () => overlay(store),
    (e) => document.body.append(el("div", { id: "sc-bar" }, `The scores did not load. ${e.message}`)),
  );
}
