(function () {
  "use strict";
  const PAGE = 500;
  const F = {
    kids: new Map(),
    open: new Set(),
    path: "",
    q: "",
    hits: [],
    more: false,
    searchErr: "",
    notice: "",
    picked: null,
    noticeAsked: null,
    timer: null,
    seq: 0,
    shownFor: null,
    detailSeq: 0
  };
  const BYML_OPEN = 2;
  const byId = id => document.getElementById(id);
  const mk = (tag, props, ...kids) => {
    const e = document.createElement(tag);
    if (props) for (const [k, v] of Object.entries(props)) {
      if (k === "className") e.className = v;
      else if (k === "textContent") e.textContent = v;
      else if (v !== null && v !== undefined) e.setAttribute(k, v);
    }
    for (const c of kids) if (c !== null && c !== undefined) e.append(typeof c === "string" ? document.createTextNode(c) : c);
    return e;
  };

  function isActive() {
    const dt = typeof window !== "undefined" ? window.DevTools : null;
    return !!(dt && dt.currentTab() === "romfs" && dt.currentSub && dt.currentSub() === "files");
  }

  function syncHash(push) {
    if (isActive()) window.DevTools.syncHash(!!push);
  }

  async function getJson(url) {
    const r = await fetch(url, { cache: "no-store" });
    let body = null;
    try { body = await r.json(); } catch {}
    if (!r.ok) throw new Error((body && body.error) || "HTTP " + r.status);
    return body;
  }

  function isFolder(n) {
    return n.kind === "folder" || n.kind === "archive";
  }

  async function loadPage(path, more) {
    const have = F.kids.get(path);
    if (have && !have.err && !more) return have;
    const keep = have && !have.err ? have.nodes : [];
    try {
      const page = await getJson("/api/romfs/list?path=" + encodeURIComponent(path) + (keep.length ? "&from=" + keep.length : ""));
      const next = { nodes: keep.concat(page.nodes || []), total: page.total || 0, err: "" };
      F.kids.set(path, next);
      return next;
    } catch (e) {
      const next = { nodes: keep, total: have ? have.total : 0, err: e.message || String(e) };
      F.kids.set(path, next);
      return next;
    }
  }

  async function loadNotice() {
    try {
      const j = await getJson("/api/romfs/layout");
      F.notice = j && j.error ? String(j.error) : "";
    } catch (e) {
      F.notice = "romfs-layout.json: " + (e.message || e);
    }
  }

  function pad(depth) {
    return "padding-left:" + (8 + depth * 16) + "px";
  }

  async function toggleNode(n) {
    F.path = n.path;
    if (F.open.has(n.path)) F.open.delete(n.path);
    else {
      F.open.add(n.path);
      render();
      await loadPage(n.path, false);
    }
    render();
    syncHash(true);
  }

  function pickNode(n) {
    F.path = n.path;
    render();
    syncHash(true);
  }

  function rowOf(n, depth) {
    const fold = isFolder(n);
    const row = mk("div", { className: "fx-row" + (n.path === F.path ? " on" : "") + (n.unchecked ? " fx-unchecked" : ""), title: n.path, style: pad(depth), "data-path": n.path },
      mk("span", { className: "fx-arrow", textContent: fold ? (F.open.has(n.path) ? "▾" : "▸") : "" }),
      mk("span", { className: "fx-name", textContent: n.readable || n.real_name }),
      n.count !== null && n.count !== undefined ? mk("span", { className: "fx-count", textContent: String(n.count) }) : null,
      n.description ? mk("span", { className: "fx-desc", textContent: n.description }) : null
    );
    row.addEventListener("click", () => (fold ? toggleNode(n) : pickNode(n)));
    if (n.path === F.path) F.picked = row;
    return row;
  }

  function addRows(out, path, depth) {
    const k = F.kids.get(path);
    if (!k) {
      out.push(mk("div", { className: "fx-row fx-wait", style: pad(depth), textContent: "Loading..." }));
      return;
    }
    for (const n of k.nodes) {
      out.push(rowOf(n, depth));
      if (isFolder(n) && F.open.has(n.path)) addRows(out, n.path, depth + 1);
    }
    if (k.err) out.push(mk("div", { className: "fx-row fx-err", style: pad(depth), textContent: k.err }));
    const left = k.total - k.nodes.length;
    if (left > 0 && !k.err) {
      const more = mk("div", { className: "fx-row fx-more", style: pad(depth), textContent: "Show " + Math.min(PAGE, left) + " more (" + left + " not shown)" });
      more.addEventListener("click", async () => { await loadPage(path, true); render(); });
      out.push(more);
    }
  }

  function renderHits() {
    const box = byId("files-hits"), status = byId("files-status");
    if (!box) return;
    const q = F.q.trim();
    box.hidden = q.length < 2;
    if (status) status.textContent = q.length === 1 ? "Type 2 letters or more to search" : "";
    if (box.hidden) { box.replaceChildren(); return; }
    let head = F.hits.length + (F.hits.length === 1 ? " file" : " files") + (F.more ? " (the first " + F.hits.length + ")" : "");
    if (F.searchErr) head = "Search failed: " + F.searchErr;
    else if (!F.hits.length) head = "No file matches";
    box.replaceChildren(mk("div", { className: "fx-hits-head", textContent: head }), ...F.hits.map(h => {
      const row = mk("div", { className: "fx-row fx-hit" + (h.path === F.path ? " on" : ""), title: h.path },
        mk("span", { className: "fx-name", textContent: h.readable || h.path }),
        mk("span", { className: "fx-hit-path", textContent: h.path })
      );
      row.addEventListener("click", async () => { await reveal(h.path); syncHash(true); });
      return row;
    }));
  }

  function render() {
    const tree = byId("files-tree"), note = byId("files-notice");
    if (note) {
      note.hidden = !F.notice;
      note.textContent = F.notice ? "No folder descriptions: " + F.notice : "";
    }
    renderHits();
    if (F.path !== F.shownFor) loadDetails(F.path);
    if (!tree) return;
    const out = [];
    F.picked = null;
    addRows(out, "", 0);
    tree.replaceChildren(...out);
  }

  function fmtBytes(n) {
    return Number(n).toLocaleString("en-US") + " bytes";
  }

  function routeLabel(r) {
    const p = new URLSearchParams(String(r).replace(/^#/, ""));
    const g = { ai: "AI graph", seq: "Logic graph", kind: "Actor graphs", evflow: "Event flow" };
    if (p.get("g")) return "Graph: " + (g[p.get("g").split(":")[0]] || p.get("g"));
    if (p.get("sub") === "groups") return "AiGroups: " + p.get("map");
    if (p.get("map")) return "Map: " + p.get("map");
    const tab = p.get("tab") || "";
    if (p.get("sub")) return tab.charAt(0).toUpperCase() + tab.slice(1) + ": " + p.get("sub");
    return r;
  }

  function factRows(d) {
    const rows = [];
    const add = (label, value, cls) => {
      if (value !== null && value !== undefined && value !== "") rows.push(mk("tr", null, mk("th", { textContent: label }), mk("td", { className: cls || null, textContent: String(value) })));
    };
    const desc = d.description || "";
    add("Description", desc, desc.startsWith("Not checked:") ? "fx-unchecked-text" : null);
    add("Source", d.source);
    add("Edited by", d.edited_by);
    add("Format", d.format);
    if (d.kind !== "folder") {
      add("Size", d.size === d.unpacked ? fmtBytes(d.size) : fmtBytes(d.size) + " packed, " + fmtBytes(d.unpacked) + " unpacked");
      add("Dictionary", d.dict === null || d.dict === undefined ? "none" : d.dict);
      add("Size table", d.rst === null || d.rst === undefined ? "no entry" : fmtBytes(d.rst));
    } else {
      add("Files below", d.count);
      if (d.folders && d.folders.length) add("Folders", d.folders.join(", "));
      if (d.examples && d.examples.length) add("Examples", d.examples.join(", "));
    }
    return mk("table", { className: "fx-facts" }, ...rows);
  }

  function bymlNode(key, v, depth) {
    if (v !== null && typeof v === "object") {
      const arr = Array.isArray(v);
      const entries = arr ? v.map((x, i) => [String(i), x]) : Object.entries(v);
      const box = mk("details", { className: "fx-byml", open: depth < BYML_OPEN ? "" : null },
        mk("summary", null, mk("span", { className: "fx-key", textContent: key }), mk("span", { className: "fx-count", textContent: (arr ? " [" : " {") + entries.length + (arr ? "]" : "}") })));
      for (const [k, x] of entries) box.append(bymlNode(k, x, depth + 1));
      return box;
    }
    return mk("div", { className: "fx-byml-leaf" }, mk("span", { className: "fx-key", textContent: key + ": " }), mk("span", { textContent: JSON.stringify(v) }));
  }

  function hexLines(bytes) {
    const s = String(bytes || ""), out = [];
    for (let at = 0; at < s.length; at += 32) {
      const line = s.slice(at, at + 32).match(/../g).join(" ");
      out.push((at / 2).toString(16).padStart(4, "0") + "  " + line);
    }
    return out.join("\n");
  }

  function msbtTable(labels) {
    const filter = mk("input", { type: "search", placeholder: "Filter labels and text", className: "fx-filter" });
    const body = mk("tbody");
    const fill = () => {
      const f = filter.value.trim().toLowerCase();
      const hit = labels.filter(r => !f || r.label.toLowerCase().includes(f) || r.text.toLowerCase().includes(f));
      body.replaceChildren(...hit.map(r => mk("tr", null, mk("td", { className: "fx-key", textContent: r.label }), mk("td", { className: "fx-msg", textContent: r.text }))));
    };
    filter.addEventListener("input", fill);
    fill();
    return [filter, mk("table", { className: "fx-list" }, mk("thead", null, mk("tr", null, mk("th", { textContent: "Label" }), mk("th", { textContent: "Text" }))), body)];
  }

  function previewOf(d) {
    const p = d.preview;
    if (!p) return [];
    const head = mk("h4", { textContent: "Preview" });
    if (p.kind === "byml") {
      const out = [head];
      if (p.truncated) out.push(mk("div", { className: "fx-note", textContent: "Too big to show whole: the top " + BYML_OPEN + " levels only." }));
      out.push(bymlNode("root", p.root, 0));
      return out;
    }
    if (p.kind === "sarc") {
      const rows = (p.members || []).map(m => {
        const tr = mk("tr", { className: "fx-member", title: d.path + "/" + m.name }, mk("td", { textContent: m.name }), mk("td", { className: "fx-num", textContent: fmtBytes(m.size) }));
        tr.addEventListener("click", async () => { await reveal(d.path + "/" + m.name); syncHash(true); });
        return tr;
      });
      return [head, mk("table", { className: "fx-list" }, mk("thead", null, mk("tr", null, mk("th", { textContent: (p.members || []).length + " members" }), mk("th", { textContent: "Size" }))), mk("tbody", null, ...rows))];
    }
    if (p.kind === "msbt") return [head, ...msbtTable(p.labels || [])];
    if (p.kind === "image") return [head, mk("div", { className: "fx-note", textContent: p.name + ", " + p.w + " x " + p.h }), mk("img", { className: "fx-img", src: "data:image/png;base64," + p.png, alt: p.name })];
    if (p.kind === "graph") {
      const parts = [["flows", "Flows"], ["entries", "Entry points"], ["nodes", "Nodes"]].filter(([k]) => p[k] !== undefined && p[k] !== null);
      return [head, mk("table", { className: "fx-facts" }, ...parts.map(([k, l]) => mk("tr", null, mk("th", { textContent: l }), mk("td", { textContent: String(p[k]) }))))];
    }
    if (p.kind === "hex") {
      const out = [mk("h4", { textContent: "First 256 bytes" })];
      if (p.note) out.push(mk("div", { className: "fx-note", textContent: "Could not read as its format: " + p.note }));
      out.push(mk("pre", { className: "fx-hex", textContent: hexLines(p.bytes) }));
      return out;
    }
    return [];
  }

  function detailsView(d) {
    const out = [
      mk("h3", { className: "fx-title", textContent: d.readable || d.real_name }),
      mk("div", { className: "fx-path", textContent: d.path }),
      factRows(d)
    ];
    if (d.viewers && d.viewers.length) {
      out.push(mk("div", { className: "fx-viewers" }, ...d.viewers.map(r => {
        const b = mk("button", { className: "dt-linkbtn", title: r, textContent: routeLabel(r) });
        b.addEventListener("click", () => { location.hash = r; });
        return b;
      })));
    }
    return out.concat(previewOf(d));
  }

  async function loadDetails(path) {
    F.shownFor = path;
    const box = byId("files-details");
    const mine = ++F.detailSeq;
    if (!box) return;
    if (!path) { box.replaceChildren(); return; }
    box.replaceChildren(mk("div", { className: "fx-wait", textContent: "Loading..." }));
    let view;
    try {
      view = detailsView(await getJson("/api/romfs/file?path=" + encodeURIComponent(path)));
    } catch (e) {
      view = [mk("div", { className: "fx-err", textContent: e.message || String(e) })];
    }
    if (mine === F.detailSeq) box.replaceChildren(...view);
  }

  async function reveal(path) {
    const parts = path.split("/").filter(Boolean);
    let at = "", last = null;
    for (const part of parts) {
      const p = at ? at + "/" + part : part;
      let k = await loadPage(at, false);
      let n = k.nodes.find(x => x.path === p);
      while (!n && !k.err && k.nodes.length < k.total) {
        k = await loadPage(at, true);
        n = k.nodes.find(x => x.path === p);
      }
      if (!n) break;
      if (at) F.open.add(at);
      at = p;
      last = n;
    }
    if (last && isFolder(last)) {
      F.open.add(last.path);
      await loadPage(last.path, false);
    }
    F.path = path;
    render();
    if (F.picked && F.picked.scrollIntoView) F.picked.scrollIntoView({ block: "center" });
  }

  async function runSearch() {
    const q = F.q.trim();
    const mine = ++F.seq;
    if (q.length < 2) {
      F.hits = [];
      F.more = false;
      F.searchErr = "";
      renderHits();
      return;
    }
    try {
      const j = await getJson("/api/romfs/search?q=" + encodeURIComponent(q));
      if (mine !== F.seq) return;
      F.hits = (j && j.hits) || [];
      F.more = !!(j && j.more);
      F.searchErr = "";
    } catch (e) {
      if (mine !== F.seq) return;
      F.hits = [];
      F.more = false;
      F.searchErr = e.message || String(e);
    }
    renderHits();
  }

  async function startFiles() {
    if (!F.noticeAsked) F.noticeAsked = loadNotice();
    await Promise.all([F.noticeAsked, loadPage("", false)]);
  }

  function getHashParams() {
    const out = [];
    if (F.path) out.push("path=" + encodeURIComponent(F.path).split("%2F").join("/"));
    if (F.q) out.push("q=" + encodeURIComponent(F.q));
    return out.join("&");
  }

  async function applyHash(p) {
    F.q = p.get("q") || "";
    const q = byId("files-q");
    if (q) q.value = F.q;
    await startFiles();
    await runSearch();
    const path = p.get("path") || "";
    if (path) await reveal(path);
    else render();
  }

  async function open(path) {
    await startFiles();
    if (path) await reveal(String(path));
    else render();
    syncHash(false);
  }

  function initFiles() {
    const q = byId("files-q");
    if (!q) return;
    q.addEventListener("input", () => {
      F.q = q.value;
      clearTimeout(F.timer);
      F.timer = setTimeout(runSearch, 250);
      syncHash(false);
    });
  }

  window.FilesStudio = { open, applyHash, getHashParams };
  document.addEventListener("DOMContentLoaded", initFiles);
})();
