import { h, fill, toast } from "./dom.js";
import { post } from "./api.js";
import { state, touch } from "./store.js";
import { ib } from "./cosmetics.js";

// The music editor: every place music plays at, the track it gets, and the tracks it may get
// (game tracks of its kind and the songs of the custom music folder). A place with no pick is
// left to the Music shuffle; with the shuffle off it keeps its own track. Tracks can be left
// out of the shuffle, and one search box filters the places, the song pickers and that list.

let info = null; // { groups, places, songs, notes } from /api/music/places
let asked = null; // the folder and ROM info was read for
let open = null;
let redraw = null;
let query = "";
let live = null; // the editor on the page, for the focus reader

const SHUFFLES = ["grouped", "anywhere"];
// The most rows the list of tracks to leave out shows at once; a search narrows it.
const SHOW_MOST = 120;

function folder_of() {
  const c = state.cosmetic;
  return { folder: (c.custom_music || "").trim(), rom: (c.n64_rom || "").trim() };
}

async function load(want) {
  info = await post("/api/music/places", want);
  asked = JSON.stringify(want);
}

const song_of = (track) => info.songs.find((s) => s.key === track);
const usable = (s) => !s.why;

// Mirrors music_places::fits: a place may play its own track, a song that can play (not at a
// fanfare), or a game track another place gives of the same fanfare-ness.
function fits(place, track) {
  if (track === place.key) return true;
  const song = song_of(track);
  if (song) return usable(song) && !!song.fanfare === (place.kind === "fanfare");
  const t = info.places.find((p) => p.key === track);
  return !!t && t.gives && (t.kind === "fanfare") === (place.kind === "fanfare");
}

function song_label(s) {
  return s.file.replace(/\.(wav|ogg)$/i, "").replace(/\.(otr|o2r): /i, ": ");
}

function label_of(track) {
  const p = info.places.find((x) => x.key === track);
  if (p) return p.label;
  const s = song_of(track);
  if (s) return song_label(s);
  return `${track} (not in the folder)`;
}

const norm = (t) => t.toLowerCase().normalize("NFKD").replace(/[̀-ͯ]/g, "");
// Every word of the search is somewhere in the text.
function matches(text) {
  const words = norm(query).split(/\s+/).filter(Boolean);
  if (!words.length) return true;
  const t = norm(text);
  return words.every((w) => t.includes(w));
}

// Called by the custom music folder and ROM rows and the Music shuffle choice. The folder is
// read again each time: the server answers from its last reading while no file changed.
export function music_changed() {
  if (redraw) redraw(true);
}

export function music_editor() {
  const cos = state.cosmetic;
  cos.music_picks = cos.music_picks || {};
  cos.music_locks = cos.music_locks || {};
  cos.music_blocked = cos.music_blocked || {};
  const box = h("div", { class: "ced med", id: "f_music_places" });
  const body = h("div", { class: "ced" });
  const lists = h("div", { hidden: true });
  const search = h("input", { type: "search", class: "music-find", placeholder: "Search places and songs", "aria-label": "Search places and songs", value: query, spellcheck: "false", autocomplete: "off" });
  let busy = false;

  const changed = () => {
    touch();
    draw();
  };
  const blocked = (key) => !!cos.music_blocked[key];
  const groups = () => info.groups.map((g) => [g, info.places.filter((p) => p.group === g)]).filter(([, ps]) => ps.length);
  const unlocked = (ps) => ps.filter((p) => !cos.music_locks[p.key]);
  const roll_into = async (ps) => {
    if (busy) return;
    busy = true;
    try {
      const r = await post("/api/music/roll", {
        music: SHUFFLES.includes(cos.music) ? cos.music : "grouped",
        ...folder_of(),
        blocked: Object.keys(cos.music_blocked),
      });
      for (const p of ps) if (r.music && r.music[p.key]) cos.music_picks[p.key] = r.music[p.key];
      changed();
    } catch (e) {
      toast(e.message);
    } finally {
      busy = false;
    }
  };
  const said = (p) => {
    const v = cos.music_picks[p.key];
    if (!v) return SHUFFLES.includes(cos.music) ? "shuffled at each build" : "original";
    if (v === p.key) return "original, kept";
    const s = song_of(v);
    if (s && s.why) return `cannot play: ${s.why}`;
    return fits(p, v) ? (blocked(v) ? "picked (left out of the shuffle)" : "picked") : "not available";
  };

  // The song pickers share two lists (songs, fanfare songs): typing in a picker searches them.
  const fill_lists = () => {
    const opt = (s) => h("option", { value: song_label(s) });
    const ok = info.songs.filter(usable);
    fill(lists,
      h("datalist", { id: "msongs" }, ok.filter((s) => !s.fanfare).map(opt)),
      h("datalist", { id: "mfanfares" }, ok.filter((s) => s.fanfare).map(opt)));
  };

  const picker = (p) => {
    const fanfare = p.kind === "fanfare";
    const pool = info.songs.filter((s) => usable(s) && !!s.fanfare === fanfare);
    if (!pool.length) return null;
    const inp = h("input", { type: "search", class: "mpick", list: fanfare ? "mfanfares" : "msongs", placeholder: `Search ${pool.length} song${pool.length === 1 ? "" : "s"}`, "aria-label": `Pick a song for ${p.label}`, spellcheck: "false", autocomplete: "off" });
    const take = () => {
      const v = inp.value.trim();
      if (!v) return;
      const s = pool.find((x) => song_label(x) === v) || pool.find((x) => norm(song_label(x)) === norm(v));
      if (!s) return toast("Pick a song from the list.");
      cos.music_picks[p.key] = s.key;
      changed();
    };
    inp.addEventListener("change", take);
    inp.addEventListener("keydown", (e) => {
      if (e.key === "Enter") take();
    });
    return inp;
  };

  const row = (p) => {
    const lk = !!cos.music_locks[p.key];
    const v = cos.music_picks[p.key] || "";
    const sel = h("select", { "aria-label": `Track for ${p.label}` });
    sel.append(h("option", { value: "" }, SHUFFLES.includes(cos.music) ? "Shuffle decides" : "Original (not picked)"));
    sel.append(h("option", { value: p.key }, `Original: ${p.label}`));
    const game = info.places.filter((t) => t.key !== p.key && fits(p, t.key));
    if (game.length) sel.append(h("optgroup", { label: "Game tracks" }, game.map((t) => h("option", { value: t.key }, blocked(t.key) ? `${t.label} (left out)` : t.label))));
    if (v && ![...sel.options].some((o) => o.value === v)) sel.append(h("optgroup", { label: song_of(v) ? "Your song" : "Picked" }, h("option", { value: v }, label_of(v))));
    sel.value = v;
    sel.addEventListener("change", () => {
      if (sel.value) cos.music_picks[p.key] = sel.value;
      else delete cos.music_picks[p.key];
      changed();
    });
    const bad = v && !fits(p, v);
    return h("div", { class: `crow mrow${lk ? " lk" : ""}` },
      h("div", { class: "cname" }, h("span", null, p.label), h("span", { class: `chex${v ? " on" : ""}${bad ? " err" : ""}` }, said(p))),
      h("div", { class: "mpicks" }, sel, picker(p)),
      h("div", { class: "cacts" },
        p.kind === "fanfare" && !SHUFFLES.includes(cos.music) && !game.length ? null : ib("die", `Shuffle ${p.label}`, () => roll_into([p])),
        ib("reset", `Reset ${p.label}`, () => {
          delete cos.music_picks[p.key];
          changed();
        }),
        ib(lk ? "lock" : "open", lk ? `Unlock ${p.label}` : `Lock ${p.label}`, () => {
          if (lk) delete cos.music_locks[p.key];
          else cos.music_locks[p.key] = true;
          changed();
        }, lk)));
  };

  // A place shows when the search finds its name, its group, or the track picked for it.
  const place_shown = (g, p) => matches(`${p.label} ${g} ${cos.music_picks[p.key] ? label_of(cos.music_picks[p.key]) : ""}`);

  const fold = ([g, ps]) => {
    const n = ps.filter((p) => cos.music_locks[p.key]).length;
    const picked = ps.filter((p) => cos.music_picks[p.key]).length;
    const all = n === ps.length;
    const shown = ps.filter((p) => place_shown(g, p));
    const d = h("details", { class: "cfold" },
      h("summary", null,
        h("span", { class: "cgname" }, g),
        h("small", null, [query ? `${shown.length} of ${ps.length} places` : `${ps.length} places`, picked ? `${picked} picked` : "", n ? `${n} locked` : ""].filter(Boolean).join(" · ")),
        h("span", { class: "csp" }),
        ib(all ? "lock" : "open", all ? `Unlock ${g}` : `Lock ${g}`, (e) => {
          e.preventDefault();
          for (const p of ps) {
            if (all) delete cos.music_locks[p.key];
            else cos.music_locks[p.key] = true;
          }
          changed();
        }, all)),
      h("div", { class: "crows" }, shown.map(row)));
    d.open = query ? shown.length > 0 : open.has(g);
    d.addEventListener("toggle", () => {
      if (query) return;
      if (d.open) open.add(g);
      else open.delete(g);
    });
    return shown.length || !query ? d : null;
  };

  // Every track the shuffle may deal, to leave out of it: the game tracks places give, and the
  // songs of the folder (with why one cannot play).
  const dealable = () => [
    ...info.places.filter((p) => p.gives).map((p) => ({ key: p.key, label: p.label, kind: p.kind === "fanfare" ? "Game fanfare" : "Game track" })),
    ...info.songs.map((s) => ({ key: s.key, label: song_label(s), kind: s.fanfare ? "Your fanfare" : "Your song", why: s.why })),
  ];

  const leave_out = () => {
    const all = dealable();
    const found = all.filter((t) => matches(`${t.label} ${t.kind}`));
    const out = all.filter((t) => blocked(t.key)).length;
    const shown = found.slice(0, SHOW_MOST);
    const set = (ts, v) => {
      for (const t of ts) {
        if (v) cos.music_blocked[t.key] = true;
        else delete cos.music_blocked[t.key];
      }
      changed();
    };
    const d = h("details", { class: "cfold mout" },
      h("summary", null,
        h("span", { class: "cgname" }, "Leave out of the shuffle"),
        h("small", null, [query ? `${found.length} of ${all.length} tracks` : `${all.length} tracks`, out ? `${out} left out` : ""].filter(Boolean).join(" · "))),
      h("div", { class: "cedbar" },
        h("button", { type: "button", class: "btn", onclick: () => set(found, true) }, query ? `Leave out the ${found.length} found` : "Leave out all"),
        h("button", { type: "button", class: "btn", onclick: () => set(found, false) }, query ? `Allow the ${found.length} found` : "Allow all"),
        h("span", { class: "hint" }, "The shuffle never deals a track left out. A place you pick it for still plays it.")),
      h("div", { class: "crows" },
        shown.map((t) => {
          const off = blocked(t.key);
          return h("div", { class: `crow mout-row${off ? " lk" : ""}` },
            h("div", { class: "cname" }, h("span", null, t.label), h("span", { class: `chex${off ? "" : " on"}${t.why ? " err" : ""}` }, t.why ? `${t.kind} · cannot play: ${t.why}` : `${t.kind}${off ? " · left out" : ""}`)),
            h("label", { class: "mout-toggle" },
              h("input", { type: "checkbox", checked: !off, "aria-label": `Let the shuffle deal ${t.label}`, onchange: (e) => set([t], !e.target.checked) }),
              "Shuffle"));
        }),
        found.length > shown.length ? h("p", { class: "hint" }, `${found.length - shown.length} more. Search to find them.`) : null));
    d.open = open.has("__out") || (!!query && found.length > 0 && found.length <= SHOW_MOST);
    d.addEventListener("toggle", () => {
      if (d.open) open.add("__out");
      else open.delete("__out");
    });
    return d;
  };

  const draw = () => {
    if (!info) return;
    const gs = groups();
    if (!open) open = new Set();
    const ps = info.places;
    const n = ps.filter((p) => cos.music_locks[p.key]).length;
    const picked = ps.filter((p) => cos.music_picks[p.key]).length;
    const on = SHUFFLES.includes(cos.music);
    const hint = cos.music === "none"
      ? "No Music is on, so nothing here is used."
      : on
        ? "Places with a pick play it in every build. The Music shuffle deals the rest at each build. Shuffle unlocked shows a whole shuffle you can then change."
        : "Music shuffle is off: places with a pick play it, the rest keep their own music. Shuffle unlocked picks a whole shuffle you can then change.";
    const songs = info.songs.length;
    const ok = info.songs.filter(usable).length;
    const why = [...new Set(info.songs.filter((s) => s.why).map((s) => s.why))];
    const folds = gs.map(fold).filter(Boolean);
    fill(body,
      h("div", { class: "cedbar" },
        h("button", { type: "button", class: "btn", onclick: () => roll_into(unlocked(ps)) }, "Shuffle unlocked"),
        h("button", { type: "button", class: "btn", onclick: () => {
          for (const p of unlocked(ps)) cos.music_picks[p.key] = p.key;
          changed();
        } }, "Original for unlocked"),
        h("button", { type: "button", class: "btn", onclick: () => {
          for (const p of unlocked(ps)) delete cos.music_picks[p.key];
          changed();
        } }, "Reset unlocked"),
        h("span", { class: "csp" }),
        h("span", { class: "hint" }, `${picked} picked · ${n} locked`),
        h("button", { type: "button", class: "btn", onclick: () => {
          if (n === ps.length) cos.music_locks = {};
          else for (const p of ps) cos.music_locks[p.key] = true;
          changed();
        } }, n === ps.length ? "Unlock all" : "Lock all")),
      h("div", { class: "cfolds" }, folds.length ? folds : h("p", { class: "hint" }, "No place matches the search.")),
      leave_out(),
      h("p", { class: "hint" }, hint,
        songs
          ? ` ${ok} of ${songs} song${songs === 1 ? "" : "s"} from your custom music folder can play.${why.length ? ` The others cannot: ${why.join("; ")}.` : ""}`
          : " Set a custom music folder to pick your own songs too."),
      (info.notes || []).map((t) => h("p", { class: "why err" }, t)));
  };

  search.addEventListener("input", () => {
    query = search.value;
    draw();
  });

  // Reads the folder again when it, the ROM, or anything in them may have changed.
  redraw = async (again) => {
    const want = folder_of();
    const key = JSON.stringify(want);
    if (!info || again || key !== asked) {
      try {
        await load(want);
      } catch (e) {
        if (!info) return fill(body, h("p", { class: "why err" }, e.message));
        info.songs = [];
        info.notes = [e.message];
        asked = key;
      }
      if (key !== JSON.stringify(folder_of())) return;
      fill_lists();
    }
    draw();
  };
  live = box;
  fill(box,
    h("div", { class: "cedbar" }, search,
      h("button", { type: "button", class: "btn", title: "Read the custom music folder again", onclick: () => redraw(true) }, "Reload songs")),
    body,
    lists);
  fill(body, h("p", { class: "hint" }, "Reading the music places…"));
  redraw();
  return box;
}

// Songs added to the folder while the app was in the background show when it comes back.
window.addEventListener("focus", () => {
  if (live && live.isConnected && redraw && folder_of().folder) redraw(true);
});
