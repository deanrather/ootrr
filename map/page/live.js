"use strict";
const LOCAL = "http://127.0.0.1:47822";
const L = { on: !HOSTED, follow: true, now: null, why: "", seed: null, save: null, map: "", refused: false, seedWhy: "", busy: false };
const FLOOR = 4;

async function liveGet(path) {
  const r = await fetch(LIVE_BASE + path, HOSTED ? { targetAddressSpace: "loopback" } : {});
  if (!r.ok) throw await said(r);
  return r.json();
}
function showLive() {
  const out = [];
  if (HOSTED && !L.on) {
    out.push(para("Start ootrr-map on this computer, then press Connect. The browser may ask for permission.", "soft"), el("div", { className: "row" }, button("Connect", () => { L.on = true; L.refused = false; poll(true); })));
    if (L.refused) out.push(para("The browser didn't let this page reach the program, or it isn't running. Its own page needs no permission:", "warn"), el("a", { href: LOCAL + "/", target: "_blank", rel: "noopener", textContent: LOCAL }));
  } else {
    out.push(para(L.now ? `${L.now.map}${L.now.child === null ? "" : L.now.child ? ", child" : ", adult"}${L.now.pos ? " at " + two(L.now.pos) : ""}` : L.why || "looking for the game...", L.now ? "" : "soft"));
    out.push(check("follow", "Follow Link", L.follow, v => { L.follow = v; L.map = ""; }));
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
  if (j.seed_text) await useSeed({ seed_text: j.seed_text });
  else if (j.settings_string) await useSeed({ settings_string: j.settings_string });
  L.seedWhy = j.why || (j.race ? "A race seed: its items aren't shown" : "");
}
async function newSave(sig) {
  L.save = sig ? await liveGet("/api/live/save") : null;
  L.saveSig = sig;
}
function follow() {
  const n = L.now;
  if (!L.follow || !n) return;
  if (n.map !== L.map) {
    L.map = n.map;
    if (S.maps.some(m => m.name === n.map) && !(S.map && S.map.name === n.map) && S.wait !== n.map) openMap(n.map).then(follow);
  }
  if (!n.pos || !S.map || S.map.name !== n.map) return;
  S.t = n.pos.slice();
  S.cutOn = true; S.cut = n.pos[1] + FLOOR; cutShow(); rebuild(); touch();
}
async function poll(first = false) {
  if (!L.on || L.busy) return;
  L.busy = true;
  try {
    const j = await liveGet("/api/live");
    L.now = j.live ? j : null; L.why = j.why || "";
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
    if (HOSTED && (first || e instanceof TypeError)) { L.on = false; L.refused = true; }
  } finally { L.busy = false; }
  showLive(); touch();
}
function drawLink(F) {
  const n = L.now;
  if (!n || !n.pos || !S.map || n.map !== S.map.name) return;
  const p = project(F, n.pos), k = devicePixelRatio;
  if (!p) return;
  l2.strokeStyle = l2.fillStyle = "#39ff88"; l2.lineWidth = 2 * k;
  l2.beginPath(); l2.arc(p[0], p[1], 7 * k, 0, 7); l2.fill();
  if (n.rot) {
    const q = project(F, [n.pos[0] + Math.sin(n.rot[1]) * 2, n.pos[1], n.pos[2] + Math.cos(n.rot[1]) * 2]);
    if (q) { const d = Math.hypot(q[0] - p[0], q[1] - p[1]) || 1; l2.beginPath(); l2.moveTo(p[0], p[1]); l2.lineTo(p[0] + (q[0] - p[0]) / d * 22 * k, p[1] + (q[1] - p[1]) / d * 22 * k); l2.stroke(); }
  }
  l2.font = `${13 * k}px system-ui, sans-serif`; l2.fillText("Link", p[0] + 10 * k, p[1] - 8 * k);
}
setInterval(poll, 1000);
