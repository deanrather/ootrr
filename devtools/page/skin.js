const SK = {
  kinds: [],
  kind: "",
  skins: [],
  skin: "",
  note: "",
  src: null,
  small: null,
  raf: 0,
  hue: 305,
  gain: 1.2,
  lift: 0.04,
  original: false,
  limit: 512
};

const SK_DEFAULT_KIND = "Enemy_LikeLike";
const SK_LIMITS = {
  hue: { min: 0, max: 360, step: 1 },
  gain: { min: 0, max: 3, step: 0.05 },
  lift: { min: 0, max: 0.3, step: 0.01 }
};

function skById(id) {
  return typeof document === "undefined" ? null : document.getElementById(id);
}

function skClear(el) {
  if (!el) return;
  while (el.firstChild) el.removeChild(el.firstChild);
}

function skClamp(key, v) {
  const r = SK_LIMITS[key];
  const n = Number(v);
  if (!Number.isFinite(n)) return r.min;
  return Math.min(r.max, Math.max(r.min, n));
}

function skNum(n) {
  const v = Math.round(Number(n) * 100) / 100;
  return Number.isInteger(v) ? v.toFixed(1) : String(v);
}

function skCopyText(hue, gain, lift) {
  return [
    "pub const TINT_HUE: f32 = " + skNum(hue) + ";",
    "pub const TINT_GAIN: f32 = " + skNum(gain) + ";",
    "pub const TINT_LIFT: f32 = " + skNum(lift) + ";"
  ].join("\n");
}

function skFit(w, h, max) {
  const longer = Math.max(w, h);
  if (longer <= max) return { w, h, scale: 1 };
  const s = max / longer;
  return { w: Math.max(1, Math.round(w * s)), h: Math.max(1, Math.round(h * s)), scale: s };
}

const SK_LIN = (() => {
  const t = new Float64Array(256);
  for (let i = 0; i < 256; i++) {
    const v = i / 255;
    t[i] = v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4);
  }
  return t;
})();

function skCurve(v) {
  const c = v < 0 ? 0 : v > 1 ? 1 : v;
  const s = c <= 0.0031308 ? c * 12.92 : 1.055 * Math.pow(c, 1 / 2.4) - 0.055;
  return Math.round(s * 255);
}

function skTint(r, g, b, hue, gain, lift) {
  const lr = SK_LIN[r];
  const lg = SK_LIN[g];
  const lb = SK_LIN[b];
  const l1 = Math.cbrt(Math.max(0, 0.41222147 * lr + 0.53633255 * lg + 0.051445995 * lb));
  const m1 = Math.cbrt(Math.max(0, 0.2119035 * lr + 0.6806995 * lg + 0.10739696 * lb));
  const s1 = Math.cbrt(Math.max(0, 0.08830246 * lr + 0.28171885 * lg + 0.6299787 * lb));
  const l = 0.21045426 * l1 + 0.7936178 * m1 - 0.004072047 * s1;
  const a = 1.9779985 * l1 - 2.4285922 * m1 + 0.4505937 * s1;
  const bb = 0.025904037 * l1 + 0.78277177 * m1 - 0.80867577 * s1;
  const c = Math.hypot(a, bb) * gain + lift * l;
  const rad = hue * Math.PI / 180;
  const na = c * Math.cos(rad);
  const nb = c * Math.sin(rad);
  const l2 = Math.pow(l + 0.39633778 * na + 0.21580376 * nb, 3);
  const m2 = Math.pow(l - 0.105561346 * na - 0.06385417 * nb, 3);
  const s2 = Math.pow(l - 0.08948418 * na - 1.2914855 * nb, 3);
  return [
    skCurve(4.0767417 * l2 - 3.3077116 * m2 + 0.23096994 * s2),
    skCurve(-1.268438 * l2 + 2.6097574 * m2 - 0.34131938 * s2),
    skCurve(-0.0041960863 * l2 - 0.7034186 * m2 + 1.7076147 * s2)
  ];
}

function skRepaint(img, hue, gain, lift) {
  const n = img.data.length;
  const out = new Uint8ClampedArray(n);
  const src = img.data;
  for (let i = 0; i < n; i += 4) {
    const c = skTint(src[i], src[i + 1], src[i + 2], hue, gain, lift);
    out[i] = c[0];
    out[i + 1] = c[1];
    out[i + 2] = c[2];
    out[i + 3] = src[i + 3];
  }
  return out;
}

function skShow(canvasId, w, h, data) {
  const cv = skById(canvasId);
  if (!cv) return;
  cv.width = w;
  cv.height = h;
  cv.getContext("2d").putImageData(new ImageData(data, w, h), 0, 0);
}

function skDraw(img) {
  if (!img) return;
  const data = SK.original ? img.data : skRepaint(img, SK.hue, SK.gain, SK.lift);
  skShow("sk-after", img.w, img.h, data);
}

function skQueue() {
  if (SK.raf || !SK.small) return;
  SK.raf = requestAnimationFrame(() => {
    SK.raf = 0;
    skDraw(SK.small);
  });
}

function skRelease() {
  if (SK.raf) {
    cancelAnimationFrame(SK.raf);
    SK.raf = 0;
  }
  skDraw(SK.src);
}

function skSetValue(key, v, final, from) {
  SK[key] = skClamp(key, v);
  const sl = skById("sk-" + key);
  const nb = skById("sk-" + key + "-n");
  if (sl && sl !== from) sl.value = String(SK[key]);
  if (nb && nb !== from) nb.value = String(SK[key]);
  if (final) skRelease();
  else skQueue();
}

function skStatus(text, cls) {
  const el = skById("sk-status");
  if (!el) return;
  el.textContent = text;
  el.className = "rc-msg" + (cls ? " " + cls : "");
}

function skRenderSkins() {
  const sel = skById("sk-skin");
  const row = skById("sk-skin-row");
  if (row) row.hidden = SK.skins.length < 2;
  if (!sel) return;
  skClear(sel);
  for (const s of SK.skins) {
    const o = document.createElement("option");
    o.value = s.name;
    o.textContent = s.name + " (" + s.w + " x " + s.h + ")";
    sel.appendChild(o);
  }
  sel.value = SK.skin;
}

function skRender() {
  skRenderSkins();
  if (SK.note) skStatus(SK.note, "bad");
}

function skMatches() {
  const q = String((skById("sk-filter") || { value: "" }).value || "").trim().toLowerCase();
  return SK.kinds.filter(k => !q || String(k.kind).toLowerCase().includes(q) || String(k.name || "").toLowerCase().includes(q));
}

function skRenderKinds() {
  const sel = skById("sk-enemy");
  if (!sel) return [];
  const rows = skMatches();
  skClear(sel);
  for (const k of rows) {
    const o = document.createElement("option");
    o.value = k.kind;
    o.textContent = k.name && k.name !== k.kind ? k.name + " (" + k.kind + ")" : k.kind;
    sel.appendChild(o);
  }
  if (!rows.length) {
    skStatus("No enemy matches that filter.", "bad");
    return rows;
  }
  sel.value = rows.some(k => k.kind === SK.kind) ? SK.kind : rows[0].kind;
  return rows;
}

async function skJson(url) {
  const r = await fetch(url, { method: "GET", cache: "no-store" });
  let j = null;
  try { j = await r.json(); } catch { j = null; }
  if (!r.ok) {
    const e = new Error(j && j.error ? String(j.error) : "the server answered " + r.status);
    e.status = r.status;
    throw e;
  }
  return j || {};
}

function skLoadImage(name) {
  return new Promise((resolve, reject) => {
    const im = new Image();
    im.onload = () => resolve(im);
    im.onerror = () => reject(new Error("the skin picture could not be loaded"));
    im.src = "/api/skin.png?name=" + encodeURIComponent(name);
  });
}

function skGrab(im, w, h) {
  const cv = document.createElement("canvas");
  cv.width = w;
  cv.height = h;
  const cx = cv.getContext("2d", { willReadFrequently: true });
  cx.drawImage(im, 0, 0, w, h);
  const d = cx.getImageData(0, 0, w, h);
  return { w, h, data: d.data };
}

async function skPick(name) {
  SK.skin = name;
  SK.src = null;
  SK.small = null;
  skStatus("Loading " + name + "...", "");
  let im = null;
  try {
    im = await skLoadImage(name);
  } catch (e) {
    if (SK.skin !== name) return false;
    SK.note = String(e.message || e);
    skRender();
    return false;
  }
  if (SK.skin !== name) return false;
  const w = im.naturalWidth || im.width;
  const h = im.naturalHeight || im.height;
  const src = skGrab(im, w, h);
  const fit = skFit(w, h, SK.limit);
  const small = fit.scale < 1 ? skGrab(im, fit.w, fit.h) : src;
  if (SK.skin !== name) return false;
  SK.src = src;
  SK.small = small;
  SK.note = "";
  skShow("sk-before", w, h, src.data);
  skStatus(name + ": " + w + " x " + h, "ok");
  skDraw(src);
  return true;
}

async function skPickKind(kind) {
  SK.kind = kind;
  SK.skins = [];
  SK.skin = "";
  SK.src = null;
  SK.small = null;
  SK.note = "";
  skRender();
  if (!kind) return false;
  let res = null;
  try {
    res = await skJson("/api/skins?kind=" + encodeURIComponent(kind));
  } catch (e) {
    if (SK.kind !== kind) return false;
    SK.note = String(e.message || e);
    skRender();
    return false;
  }
  if (SK.kind !== kind) return false;
  SK.skins = Array.isArray(res.skins) ? res.skins : [];
  SK.note = SK.skins.length ? "" : "This enemy has no skin the page can show.";
  skRender();
  if (!SK.skins.length) return true;
  return skPick(SK.skins[0].name);
}

async function skLoadKinds() {
  try {
    const res = await skJson("/api/enemies/kinds");
    SK.kinds = Array.isArray(res.kinds) ? res.kinds.filter(k => k && k.kind) : [];
  } catch (e) {
    SK.note = "The enemy list could not be loaded: " + String(e.message || e);
    skRender();
    return false;
  }
  const rows = skRenderKinds();
  if (!rows.length) return false;
  const first = rows.some(k => k.kind === SK_DEFAULT_KIND) ? SK_DEFAULT_KIND : rows[0].kind;
  const sel = skById("sk-enemy");
  if (sel) sel.value = first;
  return skPickKind(first);
}

async function skCopy() {
  const text = skCopyText(SK.hue, SK.gain, SK.lift);
  try {
    await navigator.clipboard.writeText(text);
    skStatus("Copied the three numbers.", "ok");
  } catch {
    skStatus("Copying did not work. Allow the page to use the clipboard and try again.", "bad");
  }
}

function skInit() {
  for (const key of Object.keys(SK_LIMITS)) {
    const sl = skById("sk-" + key);
    const nb = skById("sk-" + key + "-n");
    for (const el of [sl, nb]) {
      if (!el) continue;
      el.addEventListener("input", () => skSetValue(key, el.value, false, el));
      el.addEventListener("change", () => skSetValue(key, el.value, true, null));
    }
  }
  skById("sk-original")?.addEventListener("change", e => {
    SK.original = !!e.target.checked;
    skRelease();
  });
  skById("sk-reset")?.addEventListener("click", () => {
    skSetValue("hue", 305, false);
    skSetValue("gain", 1.2, false);
    skSetValue("lift", 0.04, true);
  });
  skById("sk-copy")?.addEventListener("click", skCopy);
  skById("sk-filter")?.addEventListener("input", () => {
    const rows = skRenderKinds();
    if (rows.length && !rows.some(k => k.kind === SK.kind)) skPickKind(rows[0].kind);
  });
  skById("sk-enemy")?.addEventListener("change", e => skPickKind(e.target.value));
  skById("sk-skin")?.addEventListener("change", e => skPick(e.target.value));
  skLoadKinds();
}

if (typeof document !== "undefined" && typeof window !== "undefined") {
  window.SkinCard = { init: skInit };
  skInit();
}
