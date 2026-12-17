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
    seq: 0
  };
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
    if (!tree) return;
    const out = [];
    F.picked = null;
    addRows(out, "", 0);
    tree.replaceChildren(...out);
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
