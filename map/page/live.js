"use strict";
const LOCAL = "http://127.0.0.1:47822";
const L = { on: false, off: false, drawn: "", follow: true, now: null, why: "", seed: null, save: null, map: "", refused: false, seedWhy: "", busy: false, cut: null, turn: null };
const FLOOR = 4;
const heading = n => n.yaw === null ? null : (((n.yaw + 180) % 360) + 360) % 360;

function turned(n) {
  const k = n && n.yaw !== null ? n.pid + " " + n.map : null;
  if (k === null) L.turn = null;
  else if (!L.turn || L.turn.k !== k) L.turn = { k, yaw: n.yaw, ok: false };
  else if (n.yaw !== L.turn.yaw) L.turn.ok = true;
}

async function liveGet(path) {
  const r = await fetch(LIVE_BASE + path, HOSTED ? { targetAddressSpace: "loopback" } : {});
  if (!r.ok) throw await said(r);
  return r.json();
}
const liveKey = () => JSON.stringify([L.on, L.off, L.refused, L.now, L.why, L.seedWhy, L.save, S.foundChecks ? S.foundChecks.size : -1]);
function showLive() {
  L.drawn = liveKey();
  const out = [];
  if (HOSTED && !L.on) {
    out.push(para("Start ootrr-map on this computer, then press Connect. The browser may ask for permission.", "soft"), el("div", { className: "row" }, button("Connect", () => { L.on = true; L.refused = false; poll(true); })));
    if (L.refused) out.push(para("The browser didn't let this page reach the program, or it isn't running. Its own page needs no permission:", "warn"), el("a", { href: LOCAL + "/", target: "_blank", rel: "noopener", textContent: LOCAL }));
  } else if (L.off) {
    out.push(para("This program was started with --no-live, so it doesn't look for a running game.", "soft"));
  } else {
    out.push(para(L.now ? `${L.now.map}${L.now.child === null ? "" : L.now.child ? ", child" : ", adult"}${L.now.moving ? " at " + two(L.now.pos) : ""}` : L.why || "looking for the game...", L.now ? "" : "soft"));
    out.push(check("follow", "Follow Link", L.follow, v => { L.follow = v; L.map = ""; }));
    if (L.now && L.now.moving && L.turn && L.turn.ok) out.push(para(`Facing ${Math.round(heading(L.now)) % 360} degrees (0 is +z, 90 is +x)`, "soft"));
    if (L.now && !L.now.moving) out.push(para("Link's position hasn't been seen to move on this map, so it may be old. Until it does, he isn't marked and the height isn't cut at his floor.", "warn"));
    if (S.foundChecks) out.push(para(`${S.foundChecks.size} checks collected`, "soft"));
    if (L.save) out.push(para(`Save ${L.save.slot}`, "soft"));
    if (L.seedWhy) out.push(para(L.seedWhy, "soft"));
  }
  $("live").replaceChildren(...out);
}
async function newSeed(sig) {
  L.seed = sig;
  if (!sig) { L.seedWhy = ""; return; }
  const j = await liveGet("/api/live/seed");
  if (j.settings_string) await useSeed({ settings_string: j.settings_string, seed: j.seed || "", items: j.items || {}, race: !!j.race });
  L.seedWhy = j.why || (j.race ? "A race seed: its items aren't shown" : "");
}
async function newSave(sig) {
  L.save = sig ? await liveGet("/api/live/save") : null;
  L.saveSig = sig;
}
function follow() {
  const n = L.now;
  if (!L.follow) { L.cut = null; return; }
  if (!n || !n.moving || !S.map || S.map.name !== n.map) {
    if (L.cut !== null && S.cutOn && S.cut === L.cut) { S.cutOn = false; cutShow(); rebuild(); }
    L.cut = null;
  }
  if (!n) return;
  if (n.map !== L.map) {
    L.map = n.map;
    if (S.maps.some(m => m.name === n.map) && !(S.map && S.map.name === n.map) && S.wait !== n.map) openMap(n.map).then(follow);
  }
  if (!S.map || S.map.name !== n.map || !n.moving) return;
  if (S.t.some((x, i) => x !== n.pos[i])) { S.t = n.pos.slice(); touch(); }
  L.cut = n.pos[1] + FLOOR;
  if (!S.cutOn || S.cut !== L.cut) { S.cutOn = true; S.cut = L.cut; cutShow(); rebuild(); }
}
async function poll(first = false) {
  if (!L.on || L.busy) return;
  L.busy = true;
  try {
    const j = await liveGet("/api/live");
    L.now = j.live ? j : null; L.why = j.why || "";
    turned(L.now);
    if (j.live) {
      const before = S.foundChecks ? S.foundChecks.size : -1;
      if (j.found) S.foundChecks = new Set(j.found);
      if (j.seed !== L.seed) await newSeed(j.seed);
      if (j.save !== L.saveSig) await newSave(j.save);
      if (S.foundChecks && S.foundChecks.size !== before) { rebuild(); if (P.seed) showSeed(); }
    }
    follow();
  } catch (e) {
    L.now = null; L.why = e.message;
    turned(null);
    follow();
    if (HOSTED && (first || e instanceof TypeError)) { L.on = false; L.refused = true; }
  } finally { L.busy = false; }
  if (liveKey() !== L.drawn) { showLive(); touch(); }
}
function drawLink(F) {
  const n = L.now;
  if (!n || !n.moving || !S.map || n.map !== S.map.name) return;
  const p = project(F, n.pos), k = devicePixelRatio;
  if (!p) return;
  l2.strokeStyle = l2.fillStyle = "#39ff88"; l2.lineWidth = 2 * k;
  l2.beginPath(); l2.arc(p[0], p[1], 7 * k, 0, 7); l2.fill();
  if (L.turn && L.turn.ok) {
    const a = heading(n) * Math.PI / 180, q = project(F, [n.pos[0] + Math.sin(a) * 2, n.pos[1], n.pos[2] + Math.cos(a) * 2]);
    const d = q ? Math.hypot(q[0] - p[0], q[1] - p[1]) : 0;
    if (d > 1) { l2.beginPath(); l2.moveTo(p[0], p[1]); l2.lineTo(p[0] + (q[0] - p[0]) / d * 22 * k, p[1] + (q[1] - p[1]) / d * 22 * k); l2.stroke(); }
  }
  l2.font = `${13 * k}px system-ui, sans-serif`; l2.fillText("Link", p[0] + 10 * k, p[1] - 8 * k);
}
setInterval(poll, 1000);
