(function () {
  "use strict";

  const SL_TRIES = 30;
  const SL_WAIT_MS = 100;
  const SL_GAME = "/api/recolor/game";
  const SL_OFF_TEXT = "Longshot is not connected to this program, so live actions are off. Saved files can still be edited.";
  const SL_HOSTED_TEXT = "Live actions work from the program's own page, not the hosted one.";
  const SL_PROPS = ["disabled", "hidden", "checked", "open"];

  const SL = {
    state: null,
    raw: null,
    subs: new Set(),
    chain: Promise.resolve(),
    pid: null
  };

  const isHosted = () => typeof HOSTED !== "undefined" && !!HOSTED;
  const isLongshotOff = () => typeof window !== "undefined" && window.LONGSHOT_MOD === false;

  function mk(tag, attrs, ...kids) {
    const node = document.createElement(tag);
    for (const [k, v] of Object.entries(attrs || {})) {
      if (v === undefined || v === null || v === false) continue;
      if (k === "className") node.className = v;
      else if (k === "text") node.textContent = String(v);
      else if (k === "style" && typeof v === "object") Object.assign(node.style, v);
      else if (k === "dataset" && typeof v === "object") Object.assign(node.dataset, v);
      else if (SL_PROPS.includes(k)) node[k] = !!v;
      else if (k === "value") node.value = String(v);
      else node.setAttribute(k, String(v));
    }
    for (const c of kids) {
      if (c === undefined || c === null || c === false) continue;
      const plain = typeof c === "string" || typeof c === "number";
      node.appendChild(plain ? document.createTextNode(String(c)) : c);
    }
    return node;
  }

  function errText(doc, fallback) {
    const other = fallback || "request failed";
    if (!doc) return other;
    if (typeof doc.error === "string" && doc.error) return doc.error;
    if (doc.error && typeof doc.error === "object") {
      return doc.error.text || doc.error.message || doc.error.code || JSON.stringify(doc.error);
    }
    const said = doc.detail || doc.why || doc.reason;
    return said ? String(said) : other;
  }

  async function api(url, body) {
    const opts = body === undefined
      ? { method: "GET", cache: "no-store" }
      : { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body), cache: "no-store" };
    const r = await fetch(url, opts);
    let doc = null;
    try { doc = await r.json(); } catch { doc = null; }
    if (!r.ok) {
      const err = new Error(errText(doc, "HTTP " + r.status));
      err.status = r.status;
      err.doc = doc;
      throw err;
    }
    return doc || {};
  }

  function pidOf(v) {
    const n = Number(v);
    return Number.isInteger(n) && n > 0 ? n : null;
  }

  async function sendGame(body, tries, waitMs) {
    for (let n = 1; ; n++) {
      try {
        return await api(SL_GAME, body);
      } catch (e) {
        if (e.status !== 409 || n >= tries || !/already running/i.test(e.message)) throw e;
        await new Promise(done => setTimeout(done, waitMs));
      }
    }
  }

  function gameCall(body, opts) {
    const o = opts || {};
    const pid = pidOf(o.pid) || pidOf(body && body.pid) || SL.pid;
    const sent = Object.assign({}, body);
    delete sent.pid;
    if (pid) sent.pid = pid;
    const run = SL.chain.then(() => sendGame(sent, o.tries || SL_TRIES, o.waitMs === undefined ? SL_WAIT_MS : o.waitMs));
    SL.chain = run.catch(() => {});
    return run;
  }

  function normalize(info) {
    const i = info || {};
    const fromLighting = "connected" in i;
    const hosted = isHosted();
    const longshotOff = isLongshotOff();
    const pid = pidOf(i.pid);
    const targetPid = pidOf("targetPid" in i ? i.targetPid : i.target_pid);
    const games = (Array.isArray(i.games) ? i.games : []).filter(g => g && pidOf(g.pid));
    const refused = !fromLighting && !!i.live && !!i.warp && i.warp.ok === false;
    let connected = fromLighting ? !!i.connected : !!i.live && !refused;
    let why = String((refused && i.warp.why) || i.why || i.reason || "");
    if (longshotOff || hosted) {
      connected = false;
      why = longshotOff ? SL_OFF_TEXT : SL_HOSTED_TEXT;
    }
    const seen = !longshotOff && !hosted && (refused || games.length > 0);
    const state = connected ? "ok" : seen ? "warn" : "bad";
    if (!connected && !why) why = seen ? "this game is not authorized for live control" : "no running game connected";
    return { state, connected, pid, targetPid, map: String(i.map || ""), why: connected ? "" : why, games, hosted, longshotOff };
  }

  function publish(info) {
    const before = SL.state;
    const last = SL.raw;
    const raw = Object.assign({}, info);
    if (!Array.isArray(raw.games)) raw.games = before ? before.games : [];
    if (!("targetPid" in raw || "target_pid" in raw)) raw.target_pid = before ? before.targetPid : null;
    if (raw.live && !raw.warp && last && last.live && last.pid === raw.pid) raw.warp = last.warp;
    const next = normalize(raw);
    if (next.targetPid !== (before ? before.targetPid : null)) SL.pid = next.targetPid;
    SL.raw = raw;
    SL.state = next;
    for (const fn of Array.from(SL.subs)) {
      try { fn(next); } catch (e) { console.error(e); }
    }
    return next;
  }

  function subscribe(fn) {
    SL.subs.add(fn);
    if (SL.state) fn(SL.state);
    return () => SL.subs.delete(fn);
  }

  async function poll() {
    if (isHosted() || isLongshotOff()) {
      publish(null);
      return null;
    }
    let info;
    try {
      info = await api("/api/live?probe=1");
    } catch (e) {
      info = { live: false, why: e.message || "live probe failed" };
    }
    publish(info);
    return info;
  }

  async function refreshGames() {
    if (isHosted() || isLongshotOff()) return;
    try {
      const res = await api("/api/live/games");
      const info = Object.assign({}, SL.raw, { games: res.games });
      if ("target_pid" in res) {
        delete info.targetPid;
        info.target_pid = res.target_pid;
      }
      publish(info);
    } catch (e) {
      console.error(e);
    }
  }

  async function sync() {
    const info = await poll();
    await refreshGames();
    return info;
  }

  async function select(pid) {
    const want = pidOf(pid);
    const res = await api("/api/live/select", { pid: want });
    SL.pid = want;
    return res;
  }

  async function authorize(pid) {
    const want = pidOf(pid);
    if (!want) throw new Error("no running game PID found");
    await select(want);
    return api("/api/live/control", { pid: want });
  }

  function gameLabel(g, livePid) {
    const tag = g.user ? " (" + g.user + ")" : g.takeover ? " (takeover)" : g.pipe ? " (pipe)" : "";
    return "PID " + g.pid + tag + (livePid === g.pid ? " *" : "");
  }

  function drawPids(sel, info, chosen) {
    const rows = new Map(info.games.map(g => [g.pid, g]));
    for (const pid of [info.pid, info.targetPid, chosen]) {
      if (pid && !rows.has(pid)) rows.set(pid, { pid });
    }
    const items = [["", "Auto" + (info.targetPid ? " (PID " + info.targetPid + ")" : "")]];
    for (const pid of Array.from(rows.keys()).sort((a, b) => a - b)) {
      items.push([String(pid), gameLabel(rows.get(pid), info.pid)]);
    }
    const key = JSON.stringify(items);
    if (sel.dataset.key !== key) {
      sel.dataset.key = key;
      sel.replaceChildren(...items.map(([value, text]) => mk("option", { value, text })));
    }
    sel.value = chosen ? String(chosen) : "";
  }

  function mountBar(el, opts) {
    const o = opts || {};
    const dot = mk("span", { className: "sl-dot" });
    const text = mk("span", { className: "sl-text" });
    const sel = mk("select", { className: "sl-pid", title: "Choose which running game to use", "aria-label": "Game PID" });
    const connect = mk("button", { className: "sl-connect", type: "button", hidden: true });
    const refresh = o.onRefresh ? mk("button", { className: "sl-refresh", type: "button", text: "Refresh" }) : null;
    const banner = mk("div", { className: "sl-banner", role: "status", hidden: true });
    const pill = mk("span", { className: "sl-pill" }, dot, text);
    let info = SL.state || normalize(null);
    let fault = "";
    if (pidOf(o.pid)) SL.pid = pidOf(o.pid);

    const target = () => SL.pid || info.targetPid || info.pid || (info.games[0] && info.games[0].pid) || null;

    function draw() {
      const locked = info.hosted || info.longshotOff;
      const ask = !locked && info.state === "warn" && !!target();
      dot.className = "sl-dot " + info.state;
      pill.className = "sl-pill " + info.state;
      text.textContent = info.connected
        ? ["PID " + (info.pid || "?"), info.map].filter(Boolean).join(" · ")
        : info.state === "warn" ? "Game detected · not authorized" : "Offline";
      pill.title = info.why;
      sel.hidden = locked;
      if (!locked) drawPids(sel, info, SL.pid);
      connect.hidden = !ask;
      connect.textContent = ask ? "Connect / Authorize PID " + target() : "";
      if (refresh) refresh.hidden = locked;
      banner.hidden = info.connected && !fault;
      banner.className = "sl-banner " + (fault ? "bad" : info.state);
      banner.textContent = banner.hidden ? "" : [fault || info.why, o.offlineText].filter(Boolean).join(" ");
    }

    async function act(btn, fn) {
      fault = "";
      btn.disabled = true;
      try {
        await fn();
      } catch (e) {
        fault = e.message || String(e);
      } finally {
        btn.disabled = false;
        draw();
      }
    }

    sel.addEventListener("change", () => act(sel, async () => {
      const want = pidOf(sel.value);
      await select(want);
      if (o.onSelect) await o.onSelect(want);
    }));
    connect.addEventListener("click", () => act(connect, async () => {
      const pid = target();
      await authorize(pid);
      if (o.onConnect) await o.onConnect(pid);
    }));
    if (refresh) refresh.addEventListener("click", () => act(refresh, () => o.onRefresh()));

    el.replaceChildren(mk("div", { className: "sl-bar" }, pill, sel, connect, refresh), banner);
    draw();

    return {
      update(next) {
        const before = info.state;
        info = next && "longshotOff" in next && "state" in next ? next : normalize(next);
        if (info.state !== before) fault = "";
        draw();
      },
      selectedPid: () => SL.pid,
      setPid(pid) {
        SL.pid = pidOf(pid);
        draw();
      }
    };
  }

  function clock() {
    const d = new Date();
    return [d.getHours(), d.getMinutes(), d.getSeconds()].map(n => String(n).padStart(2, "0")).join(":");
  }

  function makeStatus(el, opts) {
    const idle = (opts && opts.idle) || "Ready";
    let flying = [];
    let last = idle;
    let lastCls = "";

    function draw() {
      if (flying.length) {
        const label = flying[flying.length - 1].label;
        const msg = flying.length > 1 ? "Applying " + flying.length + " changes…" : label ? "Applying… " + label : "Applying…";
        el.className = "sl-status busy";
        el.title = msg;
        el.replaceChildren(mk("span", { className: "sl-spin", "aria-hidden": "true", text: "⟳" }), document.createTextNode(" " + msg));
        return;
      }
      el.className = "sl-status" + (lastCls ? " " + lastCls : "");
      el.title = last;
      el.textContent = last;
    }

    function set(text, cls) {
      const raw = String(text || "").trim();
      const mark = cls === "ok" ? "✓ " : cls === "bad" ? "✗ " : "";
      last = raw ? mark + raw + (mark ? " · " + clock() : "") : idle;
      lastCls = raw && cls ? cls : "";
      draw();
    }

    function begin(label, busyBtn) {
      const job = { label: String(label || "").trim(), btn: busyBtn };
      flying.push(job);
      if (busyBtn) busyBtn.classList.add("sl-btn-busy");
      draw();
      return () => {
        flying = flying.filter(j => j !== job);
        if (busyBtn && !flying.some(j => j.btn === busyBtn)) busyBtn.classList.remove("sl-btn-busy");
        draw();
      };
    }

    async function run(label, fn, busyBtn) {
      const said = String(label || "").trim();
      const end = begin(said, busyBtn);
      try {
        const out = await fn();
        set(said || "Done", "ok");
        return out;
      } catch (e) {
        set((said ? said + ": " : "") + (e.message || String(e)), "bad");
        throw e;
      } finally {
        end();
      }
    }

    draw();
    return { set, begin, run };
  }

  window.StudioLive = {
    mk,
    errText,
    api,
    gameCall,
    normalize,
    publish,
    subscribe,
    state: () => SL.state,
    poll,
    refreshGames,
    sync,
    select,
    authorize,
    mountBar,
    makeStatus
  };
})();
