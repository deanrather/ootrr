var LiveGraph = (function () {
  'use strict';
  var FLASH_MS = 1500;

  function pinKey(id, side, pin) { return id + '\u0000' + side + '\u0000' + pin; }
  function hasPin(list, name) { return (list || []).some(function (p) { return p.name === name; }); }
  function asBool(v) { return v === true || v === 1 ? true : v === false || v === 0 ? false : null; }

  function flagOf(n) {
    var ps = n.params || {}, k = Object.keys(ps).filter(function (p) { return p.indexOf('GameDataName') === 0; })[0];
    return k ? { name: ps[k], type: k.slice('GameDataName'.length) } : null;
  }

  function flagValue(n, live) {
    var f = flagOf(n);
    if (!f || !live || live.value === null || live.value === undefined) return null;
    return f.type === 'Bool' ? asBool(live.value) : live.value;
  }

  function wiresInto(rec) {
    var into = {};
    (rec.wires || []).forEach(function (w) {
      var k = pinKey(w.to[0], 'in', w.to[1]);
      (into[k] = into[k] || []).push(pinKey(w.from[0], 'out', w.from[1]));
    });
    return into;
  }

  function operate(n, vals, into) {
    if ((n.params || {}).UpdateOnce === true) return null;
    var ins = (into[pinKey(n.id, 'in', n.cls === 'OperateInvertBool' ? 'Bool' : 'BoolMulti')] || []).map(function (k) { return vals[k] ? asBool(vals[k].v) : null; });
    if (n.cls === 'OperateInvertBool') return ins.length === 1 && ins[0] !== null ? { Bool: !ins[0] } : null;
    var all = n.cls === 'OperateAND';
    if ((!all && n.cls !== 'OperateOR') || !ins.length) return null;
    var r = ins.indexOf(!all) >= 0 ? !all : ins.indexOf(null) < 0 ? all : null;
    return r === null ? null : { True: r, False: !r };
  }

  function infer(rec, nodes) {
    var vals = {}, into = wiresInto(rec), flags = {};
    nodes = nodes || {};
    function put(k, v, how) {
      if (v === null || v === undefined || vals[k]) return false;
      vals[k] = { v: v, how: how };
      return true;
    }
    (rec.nodes || []).forEach(function (n) {
      var live = nodes[n.id];
      if (!live) return;
      Object.keys(live.pins || {}).forEach(function (p) {
        var side = hasPin(n.outs, p) ? 'out' : hasPin(n.ins, p) ? 'in' : null, k = pinKey(n.id, side, p);
        if (!side || (side === 'in' && !into[k] && typeof (n.params || {})[p] === 'boolean')) return;
        put(k, live.pins[p], 'read');
      });
      var fv = flagValue(n, live);
      if (fv === null) return;
      flags[n.id] = fv;
      if (/^HoldGameDataGet\w*Simple$/.test(n.cls) && (n.outs || []).length === 1) put(pinKey(n.id, 'out', n.outs[0].name), fv, 'inferred');
    });
    Object.keys(into).forEach(function (k) {
      if (into[k].length === 1 && vals[k] && vals[k].how === 'read') put(into[k][0], vals[k].v, 'inferred');
    });
    for (var changed = true; changed;) {
      changed = false;
      Object.keys(into).forEach(function (k) {
        if (into[k].length === 1 && vals[into[k][0]]) changed = put(k, vals[into[k][0]].v, 'inferred') || changed;
      });
      (rec.nodes || []).forEach(function (n) {
        var r = operate(n, vals, into);
        if (r) Object.keys(r).forEach(function (p) { changed = put(pinKey(n.id, 'out', p), r[p], 'inferred') || changed; });
      });
    }
    return { vals: vals, flags: flags };
  }

  function fresh(run) { return { run: run, seq: 0, seen: {}, present: {}, last: {}, ran: {}, prev: {}, vals: null }; }

  function step(mem, rec, ans, now) {
    var m = mem && ans && mem.run === ans.run ? mem : fresh(ans ? ans.run : null);
    if (!ans || ans.state !== 'on' || !ans.on_map) { m.vals = null; return m; }
    var inf = infer(rec, ans.nodes), byId = {}, prev = m.prev, done = {};
    (rec.nodes || []).forEach(function (n) { byId[n.id] = n; });
    m.present = {};
    Object.keys(ans.nodes || {}).forEach(function (id) { m.present[id] = true; m.seen[id] = true; });
    (ans.changes || []).forEach(function (c) {
      if (c.seq <= m.seq) return;
      var n = byId[c.node], drive = inf.vals[pinKey(c.node, 'in', 'IsDrive')], flag = c.pin === 'value' && n && flagOf(n);
      m.last[c.node] = { t: c.t, pin: c.pin, old: flag ? flagValue(n, { value: c.old }) : c.old, now: flag ? flagValue(n, { value: c.new }) : c.new, how: 'read' };
      done[c.node] = true;
      if (n && /^TriggerGameData/.test(n.cls) && drive && drive.v === true) m.ran[c.node] = c.t;
    });
    m.seq = Math.max(m.seq, ans.seq || 0);
    m.prev = {};
    Object.keys(inf.vals).sort(function (a, b) { return (a.indexOf('\u0000in\u0000') >= 0) - (b.indexOf('\u0000in\u0000') >= 0); }).forEach(function (k) {
      if (inf.vals[k].how !== 'inferred') return;
      var v = inf.vals[k].v, p = k.split('\u0000');
      m.prev[k] = v;
      if (prev[k] === undefined || prev[k] === v || done[p[0]]) return;
      m.last[p[0]] = { t: now, pin: p[2], old: prev[k], now: v, how: 'inferred' };
      done[p[0]] = true;
    });
    m.vals = inf;
    return m;
  }

  function text(v) {
    if (typeof v === 'number' && Math.round(v) !== v) return String(Math.round(v * 1000) / 1000);
    return typeof v === 'string' ? v : JSON.stringify(v);
  }

  function agoText(ms) {
    var s = Math.max(0, Math.floor(ms / 1000));
    return s < 1 ? 'just now' : s < 60 ? s + ' s ago' : s < 3600 ? Math.floor(s / 60) + ' min ago' : Math.floor(s / 3600) + ' h ago';
  }

  function statusText(ans, on) {
    if (!on) return 'Live: off';
    if (!ans) return 'Live: connecting';
    if (ans.state === 'restarting') return 'Live: game restarting';
    if (ans.state !== 'on') return 'Live: ' + (ans.why || ans.state || 'connecting');
    if (!ans.on_map) return 'Not in use' + (ans.map ? ': Link is in ' + ans.map : '');
    return 'Live: game ' + ans.pid + ' in ' + ans.map;
  }

  function view(rec, mem, now) {
    if (!mem || !mem.vals) return null;
    var out = { nodes: {}, pins: {}, lit: {} }, vals = mem.vals.vals;
    Object.keys(vals).forEach(function (k) {
      out.pins[k] = { text: text(vals[k].v), how: vals[k].how };
      if (k.split('\u0000')[1] === 'out' && vals[k].v === true) out.lit[k] = vals[k].how;
    });
    (rec.nodes || []).forEach(function (n) {
      var id = n.id, how = 'unknown', parts = [], last = mem.last[id], all = [];
      Object.keys(vals).forEach(function (k) {
        var p = k.split('\u0000');
        if (p[0] !== id) return;
        if (vals[k].how === 'read') how = 'read';
        else if (how === 'unknown') how = 'inferred';
        all.push(p[2] + ' ' + text(vals[k].v) + (vals[k].how === 'read' ? '' : ' (inferred)'));
      });
      if (mem.vals.flags[id] !== undefined) {
        how = 'read';
        parts.push('flag ' + text(mem.vals.flags[id]));
      }
      var gone = !!mem.seen[id] && !mem.present[id];
      if (gone) { how = 'gone'; parts.push('not in the game now'); }
      if (mem.ran[id] !== undefined) parts.push('ran ' + agoText(now - mem.ran[id]) + ' (inferred)');
      if (last) parts.push(last.pin + ' ' + text(last.old) + ' → ' + text(last.now) + (last.how === 'inferred' ? ' (inferred)' : '') + ', ' + agoText(now - last.t));
      if (how === 'read' && !parts.length) parts.push(all.length + (all.length === 1 ? ' value' : ' values'));
      if (how === 'unknown' && !parts.length) return;
      out.nodes[id] = { how: how, line: parts.join(' · '), tip: all.join('\n'), flash: last && now - last.t < FLASH_MS ? Math.max(0, now - last.t) : null };
    });
    return out;
  }

  var RECENT_MS = 30000, SHOWN = 8;

  function recent(g, now) { return g.changed !== null && g.changed !== undefined && now - g.changed < RECENT_MS; }

  function activeOrder(groups, now) {
    var fresh = [], rest = [];
    (groups || []).forEach(function (g) { (recent(g, now) ? fresh : rest).push(g); });
    fresh.sort(function (a, b) { return b.changed - a.changed; });
    return fresh.concat(rest);
  }

  function activeHead(ans) {
    if (!ans) return 'Active graphs: connecting';
    if (ans.state === 'restarting') return 'Active graphs: game restarting';
    if (ans.state !== 'on' && ans.state !== 'starting') return 'Active graphs: ' + (ans.why || 'no game connected');
    var where = ans.map ? 'Active graphs in ' + ans.map : 'Active graphs';
    if (!ans.listed || !ans.map) return where + ': loading';
    if (!(ans.groups || []).length) return where + ': none in use';
    return where + ':';
  }

  function activeView(ans, now, opt) {
    if (opt.held && opt.last) return opt.last;
    var r = activeItems(ans, now, opt.all);
    r.head = activeHead(ans);
    return r;
  }

  function activeName(logic, map, actor) {
    var all = String(logic || '').replace(/\.logic\.module$/, '').replace(/_[0-9a-f]{4}$/, '');
    var parts = all.split('_').filter(function (p) { return p && p !== map && ['Gimmick', 'Level', 'Prefab'].indexOf(p) < 0; });
    var says = parts.some(function (p) { return !/^(Room|Child|Adult|Common|\d+)$/.test(p); });
    var short = parts.join('_');
    if (says || !actor) return short || all;
    return (short ? short + ' · ' : '') + actor;
  }

  function activeItems(ans, now, all) {
    var list = ans && ans.state === 'on' && ans.listed ? activeOrder(ans.groups, now) : [];
    var shown = all ? list : list.slice(0, SHOWN);
    return {
      more: list.length - shown.length,
      items: shown.map(function (g) {
        var tip = [g.key, g.loaded + ' of ' + g.of + ' actors loaded'];
        if (g.distance !== null && g.distance !== undefined) tip.push(Math.round(g.distance * 10) / 10 + ' m from Link');
        tip.push(g.changed === null || g.changed === undefined ? 'no flag change seen' : 'a flag changed ' + agoText(now - g.changed));
        return { key: g.key, actor: g.actor, far: g.distance === null || g.distance === undefined ? '' : Math.round(g.distance) + ' m', tip: tip.join('\n'), note: recent(g, now) ? 'changed ' + agoText(now - g.changed) : '', flash: recent(g, now) && now - g.changed < FLASH_MS };
      })
    };
  }

  return { infer: infer, step: step, view: view, statusText: statusText, agoText: agoText, pinKey: pinKey, activeName: activeName, activeOrder: activeOrder, activeHead: activeHead, activeItems: activeItems, activeView: activeView };
})();
