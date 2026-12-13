const HTML: &str = "text/html; charset=utf-8";
const JS: &str = "text/javascript; charset=utf-8";
const CSS: &str = "text/css; charset=utf-8";
const FONT: &str = "font/woff2";

#[cfg(test)]
pub const JS_FILES: [&str; 43] = [
    "/js/ap.js",
    "/app.js",
    "/js/dom.js",
    "/js/api.js",
    "/js/download.js",
    "/js/store.js",
    "/js/rules.js",
    "/js/nav.js",
    "/js/picker.js",
    "/js/controls.js",
    "/js/places.js",
    "/js/tooltip.js",
    "/js/search.js",
    "/js/config.js",
    "/js/cosmetics.js",
    "/js/music.js",
    "/js/color_pop.js",
    "/js/run.js",
    "/js/menu.js",
    "/js/scores.js",
    "/js/strings.js",
    "/js/colors_string.js",
    "/js/viewer.js",
    "/js/spoiler.js",
    "/js/theme.js",
    "/js/update.js",
    "/js/report.js",
    "/js/plando.js",
    "/js/tracker_api.js",
    "/js/tracker_store.js",
    "/js/tracker_news.js",
    "/js/tracker_list.js",
    "/js/tracker_filters.js",
    "/js/tracker_source.js",
    "/js/tracker_kinds.js",
    "/js/tracker_places.js",
    "/js/tracker_art.js",
    "/js/tracker_map.js",
    "/js/tracker_card.js",
    "/js/tracker_rail.js",
    "/js/tracker_fold.js",
    "/js/tracker_items.js",
    "/js/tracker_app.js",
];

pub fn get_bin(p: &str) -> Option<(&'static str, &'static [u8])> {
    let r: (&'static str, &'static [u8]) = match p {
        "/fonts/cinzel.woff2" => (FONT, include_bytes!("../assets/fonts/cinzel-latin-wght-normal.woff2")),
        "/fonts/garamond.woff2" => (FONT, include_bytes!("../assets/fonts/eb-garamond-latin-wght-normal.woff2")),
        "/fonts/garamond-italic.woff2" => (FONT, include_bytes!("../assets/fonts/eb-garamond-latin-wght-italic.woff2")),
        "/fonts/inter.woff2" => (FONT, include_bytes!("../assets/fonts/inter-latin-wght-normal.woff2")),
        "/fonts/space-grotesk.woff2" => (FONT, include_bytes!("../assets/fonts/space-grotesk-latin-wght-normal.woff2")),
        "/fonts/jetbrains-mono.woff2" => (FONT, include_bytes!("../assets/fonts/jetbrains-mono-latin-wght-normal.woff2")),
        _ => return None,
    };
    Some(r)
}

pub fn get(p: &str) -> Option<(&'static str, &'static str)> {
    let r: (&'static str, &'static str) = match p {
        "/" | "/index.html" => (HTML, include_str!("../assets/index.html")),
        "/style.css" => (CSS, include_str!("../assets/style.css")),
        "/themes.css" => (CSS, include_str!("../assets/themes.css")),
        "/hyrule.css" => (CSS, include_str!("../assets/hyrule.css")),
        "/menu.css" => (CSS, include_str!("../assets/menu.css")),
        "/tracker" => (HTML, include_str!("../assets/tracker.html")),
        "/tracker.css" => (CSS, include_str!("../assets/tracker.css")),
        "/tracker_items.css" => (CSS, include_str!("../assets/tracker_items.css")),
        "/app.js" => (JS, include_str!("../assets/app.js")),
        "/js/dom.js" => (JS, include_str!("../assets/js/dom.js")),
        "/js/api.js" => (JS, include_str!("../assets/js/api.js")),
        "/js/download.js" => (JS, include_str!("../assets/js/download.js")),
        "/js/store.js" => (JS, include_str!("../assets/js/store.js")),
        "/js/rules.js" => (JS, include_str!("../assets/js/rules.js")),
        "/js/nav.js" => (JS, include_str!("../assets/js/nav.js")),
        "/js/picker.js" => (JS, include_str!("../assets/js/picker.js")),
        "/js/controls.js" => (JS, include_str!("../assets/js/controls.js")),
        "/js/places.js" => (JS, include_str!("../assets/js/places.js")),
        "/js/tooltip.js" => (JS, include_str!("../assets/js/tooltip.js")),
        "/js/search.js" => (JS, include_str!("../assets/js/search.js")),
        "/js/config.js" => (JS, include_str!("../assets/js/config.js")),
        "/js/cosmetics.js" => (JS, include_str!("../assets/js/cosmetics.js")),
        "/js/music.js" => (JS, include_str!("../assets/js/music.js")),
        "/js/color_pop.js" => (JS, include_str!("../assets/js/color_pop.js")),
        "/js/run.js" => (JS, include_str!("../assets/js/run.js")),
        "/js/menu.js" => (JS, include_str!("../assets/js/menu.js")),
        "/js/scores.js" => (JS, include_str!("../assets/js/scores.js")),
        "/js/strings.js" => (JS, include_str!("../assets/js/strings.js")),
        "/js/colors_string.js" => (JS, include_str!("../assets/js/colors_string.js")),
        "/js/viewer.js" => (JS, include_str!("../assets/js/viewer.js")),
        "/js/spoiler.js" => (JS, include_str!("../assets/js/spoiler.js")),
        "/js/theme.js" => (JS, include_str!("../assets/js/theme.js")),
        "/js/update.js" => (JS, include_str!("../assets/js/update.js")),
        "/js/report.js" => (JS, include_str!("../assets/js/report.js")),
        "/js/plando.js" => (JS, include_str!("../assets/js/plando.js")),
        "/js/ap.js" => (JS, include_str!("../assets/js/ap.js")),
        "/js/tracker_api.js" => (JS, include_str!("../assets/js/tracker_api.js")),
        "/js/tracker_store.js" => (JS, include_str!("../assets/js/tracker_store.js")),
        "/js/tracker_news.js" => (JS, include_str!("../assets/js/tracker_news.js")),
        "/js/tracker_list.js" => (JS, include_str!("../assets/js/tracker_list.js")),
        "/js/tracker_filters.js" => (JS, include_str!("../assets/js/tracker_filters.js")),
        "/js/tracker_source.js" => (JS, include_str!("../assets/js/tracker_source.js")),
        "/js/tracker_kinds.js" => (JS, include_str!("../assets/js/tracker_kinds.js")),
        "/js/tracker_places.js" => (JS, include_str!("../assets/js/tracker_places.js")),
        "/js/tracker_art.js" => (JS, include_str!("../assets/js/tracker_art.js")),
        "/js/tracker_map.js" => (JS, include_str!("../assets/js/tracker_map.js")),
        "/js/tracker_card.js" => (JS, include_str!("../assets/js/tracker_card.js")),
        "/js/tracker_rail.js" => (JS, include_str!("../assets/js/tracker_rail.js")),
        "/js/tracker_fold.js" => (JS, include_str!("../assets/js/tracker_fold.js")),
        "/js/tracker_items.js" => (JS, include_str!("../assets/js/tracker_items.js")),
        "/js/tracker_app.js" => (JS, include_str!("../assets/js/tracker_app.js")),
        _ => return None,
    };
    Some(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_assets_resolve_and_unknown_do_not() {
        for p in ["/", "/index.html", "/style.css", "/app.js", "/js/dom.js"] {
            let (t, b): (&str, &str) = get(p).unwrap();
            assert!(!t.is_empty() && !b.is_empty(), "{p}");
        }
        for p in ["/js/../Cargo.toml", "/etc/passwd", "/js/", "/app.js/", "/APP.JS", "/api/schema", ""] {
            assert!(get(p).is_none(), "{p}");
        }
    }

    #[test]
    fn the_page_loads_nothing_from_outside() {
        let all: [&str; 5] = [get("/").unwrap().1, get("/style.css").unwrap().1, get("/themes.css").unwrap().1, get("/hyrule.css").unwrap().1, get("/app.js").unwrap().1];
        for t in all {
            assert!(!t.contains("http://") && !t.contains("https://"), "external url");
            assert!(!t.contains("@import"));
        }
        let h: &str = get("/").unwrap().1;
        assert!(!h.contains("style=") && !h.contains("onclick") && !h.contains("<style"));
        assert_eq!(h.matches("<script").count(), 1);
        assert!(h.contains("<script type=\"module\" src=\"/app.js\">"));
    }

    #[test]
    fn the_tracker_page_is_self_contained() {
        let h: &str = get("/tracker").unwrap().1;
        assert!(!h.contains("style=") && !h.contains("onclick") && !h.contains("<style"));
        assert_eq!(h.matches("<script").count(), 1);
        assert!(h.contains("<script type=\"module\" src=\"/js/tracker_app.js\">"));
        let mut n: usize = 0;
        for p in JS_FILES.iter().filter(|p| p.starts_with("/js/tracker_")) {
            let t: String = get(p).unwrap().1.replace("http://www.w3.org/2000/svg", "");
            assert!(!t.contains("http://") && !t.contains("https://"), "{p}");
            assert!(!t.contains("\"style\"") && !t.contains("sfx.js") && !t.contains("//"), "{p}");
            for part in t.split(" from \"./").skip(1) {
                let name: &str = part.split('"').next().unwrap();
                assert!(get(&format!("/js/{name}")).is_some(), "{p} imports {name}");
            }
            n += 1;
        }
        assert_eq!(n, 15);
        let items: &str = get("/tracker_items.css").unwrap().1;
        assert!(!items.contains("@import") && !items.contains("url(") && !items.contains("http"));
        assert!(h.contains("<link rel=\"stylesheet\" href=\"/tracker_items.css\">"));
        let css: &str = get("/tracker.css").unwrap().1;
        assert!(!css.contains("@import") && !css.contains("http"));
        let mut fonts: usize = 0;
        for part in css.split("url(").skip(1) {
            let p: &str = part.split(')').next().unwrap().trim_matches('"');
            assert!(get_bin(p).is_some(), "{p}");
            fonts += 1;
        }
        assert_eq!(fonts, 3);
    }

    #[test]
    fn fonts_are_woff2_files_and_unknown_fonts_do_not_resolve() {
        for p in ["/fonts/cinzel.woff2", "/fonts/garamond.woff2", "/fonts/garamond-italic.woff2", "/fonts/inter.woff2", "/fonts/space-grotesk.woff2", "/fonts/jetbrains-mono.woff2"] {
            let (t, b): (&str, &[u8]) = get_bin(p).unwrap();
            assert_eq!(t, "font/woff2", "{p}");
            assert_eq!(&b[..4], b"wOF2", "{p}");
            assert!(b.len() > 10_000, "{p}");
        }
        for p in ["/fonts/", "/fonts/../app.js", "/fonts/cinzel.ttf", "/fonts/CINZEL.woff2", "/fonts/cinzel.woff2/", ""] {
            assert!(get_bin(p).is_none(), "{p}");
        }
        assert!(get("/fonts/cinzel.woff2").is_none());
    }

    #[test]
    fn the_stylesheet_names_only_served_fonts() {
        let css: &str = get("/hyrule.css").unwrap().1;
        let mut n: usize = 0;
        for part in css.split("url(\"").skip(1) {
            let p: &str = part.split('"').next().unwrap();
            assert!(get_bin(p).is_some(), "{p}");
            n += 1;
        }
        assert_eq!(n, 3);
    }

    #[test]
    fn every_script_parses_as_a_module_when_node_is_installed() {
        let probe = std::process::Command::new("node").arg("--version").output();
        if probe.map(|o| !o.status.success()).unwrap_or(true) {
            return;
        }
        let dir = std::env::temp_dir().join(format!("ootrr_js_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut all: Vec<&str> = JS_FILES.to_vec();
        all.push("/app.js");
        for (i, p) in all.iter().enumerate() {
            let f = dir.join(format!("m{i}.mjs"));
            std::fs::write(&f, get(p).unwrap().1).unwrap();
            let o = std::process::Command::new("node").arg("--check").arg(&f).output().unwrap();
            assert!(o.status.success(), "{p}: {}", String::from_utf8_lossy(&o.stderr));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_fold_rules_hold_when_node_is_installed() {
        let probe = std::process::Command::new("node").arg("--version").output();
        if probe.map(|o| !o.status.success()).unwrap_or(true) {
            return;
        }
        let dir = std::env::temp_dir().join(format!("ootrr_fold_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("fold.mjs"), get("/js/tracker_fold.js").unwrap().1).unwrap();
        let script: &str = r#"
import assert from "node:assert";
import { SIDE_KEY, fold_default, fold_parse, fold_text, clean_shut, clean_marks, next_level, owned } from "./fold.mjs";
assert.equal(SIDE_KEY, "ootrr.tracker.side");
assert.equal(fold_default(1100), true);
assert.equal(fold_default(761), true);
assert.equal(fold_default(760), false);
assert.equal(fold_default(375), false);
assert.equal(fold_default(undefined), true);
assert.equal(fold_parse("open", 375), true);
assert.equal(fold_parse("closed", 1500), false);
assert.equal(fold_parse(null, 375), false);
assert.equal(fold_parse("junk", 1500), true);
assert.equal(fold_parse(fold_text(false), 1500), false);
assert.equal(fold_parse(fold_text(true), 375), true);
assert.deepEqual(clean_shut({ tools: true, gear: 1, nope: true }, ["tools", "gear"]), { tools: true });
assert.deepEqual(clean_shut("x", ["tools"]), {});
assert.deepEqual(clean_marks({ bow: 2, lens: 0, bad: "3", big: 12 }, 10), { bow: 2 });
assert.deepEqual(clean_marks(null, 10), {});
assert.equal(next_level(undefined, 1), 1);
assert.equal(next_level(1, 1), 0);
assert.equal(next_level(1, 2), 2);
assert.equal(next_level(2, 2), 0);
assert.equal(owned([{ id: "a" }, { id: "b" }, { id: "c" }], (c) => ({ lv: c.id === "b" ? 0 : 1 })), 2);
"#;
        std::fs::write(dir.join("run.mjs"), script).unwrap();
        let o: std::process::Output = std::process::Command::new("node").arg(dir.join("run.mjs")).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_spoiler_table_sort_and_text_export_hold_when_node_is_installed() {
        let probe = std::process::Command::new("node").arg("--version").output();
        if probe.map(|o| !o.status.success()).unwrap_or(true) {
            return;
        }
        let dir = std::env::temp_dir().join(format!("ootrr_sort_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for p in JS_FILES {
            let name: &str = p.rsplit('/').next().unwrap();
            std::fs::write(dir.join(name), get(p).unwrap().1).unwrap();
        }
        let script: &str = r#"
import assert from "node:assert";
import { sort_rows, next_sort, sort_state, COLUMNS, aligned } from "./viewer.js";
import { text, full_text } from "./spoiler.js";
const rows = [["b", "x1"], ["A", "x2"], ["c", "x3"], ["a", "x4"], ["B", "x5"]];
assert.deepEqual(sort_rows(rows, -1, 1), rows);
assert.deepEqual(sort_rows(rows, 0, 1).map((r) => r[1]), ["x2", "x4", "x1", "x5", "x3"]);
assert.deepEqual(sort_rows(rows, 0, -1).map((r) => r[1]), ["x3", "x1", "x5", "x2", "x4"]);
assert.deepEqual(sort_rows([["Rupees (20)"], ["Rupees (5)"]], 0, 1), [["Rupees (5)"], ["Rupees (20)"]]);
assert.deepEqual(rows.map((r) => r[0]), ["b", "A", "c", "a", "B"]);
const st = sort_state();
const other = sort_state();
assert.notEqual(st.id, other.id);
next_sort(st, 2);
assert.deepEqual([st.col, st.dir], [2, 1]);
next_sort(st, 2);
assert.deepEqual([st.col, st.dir], [2, -1]);
next_sort(st, 1);
assert.deepEqual([st.col, st.dir], [1, 1]);
assert.deepEqual([other.col, other.dir], [-1, 1]);
assert.deepEqual(COLUMNS, ["Location Type", "Location Name", "Item Type", "Item Name"]);
const locs = [["Chest A", "Bomb Bag", "Chests", "Key"], ["Pot B", "Rupees (5)", "Pots", "Junk"]];
const res = { seed: "s", checksum: "c", settings_string: "OOTRR1-x", spoiler: { available: true, locations: locs, playthrough: [[locs[0]]] }, placements: [] };
const t = text(res);
assert.ok(t.includes("Location Type | Location Name | Item Type | Item Name"), t);
assert.ok(t.includes("Chests        | Chest A       | Key       | Bomb Bag"), t);
assert.ok(t.includes("Pots          | Pot B         | Junk      | Rupees (5)"), t);
assert.ok(!/\b(key|junk)\b/.test(t.replace(/Key Item/g, "")), t);
const ctx = { schema: { settings: [], presets: [] }, vals: {}, pages: [], cosmetic: {}, version: "t", plando: [] };
const f = full_text(res, ctx);
assert.ok(f.includes("Chests        | Chest A       | Key       | Bomb Bag"), f);
assert.ok(f.includes("Pots          | Pot B         | Junk      | Rupees (5)"), f);
assert.ok(!/\b(key|junk)\b/.test(f), f);
"#;
        std::fs::write(dir.join("run.mjs"), script).unwrap();
        let o: std::process::Output = std::process::Command::new("node").arg(dir.join("run.mjs")).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_shut_box_lists_its_possible_counts_when_node_is_installed() {
        let probe = std::process::Command::new("node").arg("--version").output();
        if probe.map(|o| !o.status.success()).unwrap_or(true) {
            return;
        }
        let dir = std::env::temp_dir().join(format!("ootrr_counts_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for p in JS_FILES {
            let name: &str = p.rsplit('/').next().unwrap();
            std::fs::write(dir.join(name), get(p).unwrap().1).unwrap();
        }
        let script: &str = r#"
import assert from "node:assert";
import { count_text } from "./places.js";
assert.equal(count_text([]), "");
assert.equal(count_text(undefined), "");
assert.equal(count_text([8]), " (8)");
assert.equal(count_text([3, 36]), " (3 or 36)");
assert.equal(count_text([3, 33, 36]), " (3, 33, or 36)");
assert.equal(count_text([0, 1, 2, 3]), " (0, 1, 2, or 3)");
"#;
        std::fs::write(dir.join("run.mjs"), script).unwrap();
        let o: std::process::Output = std::process::Command::new("node").arg(dir.join("run.mjs")).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_spoiler_tables_share_one_set_of_column_widths_and_sort_by_header_buttons() {
        let css: &str = get("/style.css").unwrap().1;
        for c in ["table.kinds { table-layout: fixed; }", "table.kinds .c1", "table.kinds .c2", "table.kinds .c3", ".sortb {"] {
            assert!(css.contains(c), "{c}");
        }
        let js: &str = get("/js/viewer.js").unwrap().1;
        assert!(js.contains("aria-sort") && js.contains("class: \"sortb\"") && js.contains("type: \"button\""));
        assert!(js.contains("<colgroup") || js.contains("\"colgroup\""));
    }

    #[test]
    fn no_asset_uses_inline_html_injection() {
        for p in JS_FILES {
            let t: &str = get(p).unwrap().1;
            assert!(!t.contains("innerHTML") && !t.contains("outerHTML") && !t.contains("insertAdjacentHTML"), "{p}");
            assert!(!t.contains("eval(") && !t.contains("new Function") && !t.contains("document.write"), "{p}");
        }
    }

    #[test]
    fn scores_badges_and_page_render_when_node_is_installed() {
        let probe: std::io::Result<std::process::Output> = std::process::Command::new("node").arg("--version").output();
        if probe.map(|o| !o.status.success()).unwrap_or(true) {
            return;
        }
        let dir: std::path::PathBuf = std::env::temp_dir().join(format!("ootrr_scores_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for p in ["/js/dom.js", "/js/rules.js", "/js/scores.js", "/js/tooltip.js"] {
            let name: &str = p.rsplit('/').next().unwrap();
            std::fs::write(dir.join(name), get(p).unwrap().1).unwrap();
        }
        let script: &str = r##"
import assert from "node:assert";
class MockClassList {
  constructor(node) { this.node = node; this.set = new Set(); }
  toggle(name, on) { if (on) this.set.add(name); else this.set.delete(name); }
  contains(name) { return this.set.has(name); }
}
class MockNode {
  constructor(tag, ns) {
    this.tag = tag;
    this.ns = ns || null;
    this.attrs = {};
    this.children = [];
    this.listeners = {};
    this.hidden = false;
    this.checked = false;
    this.className = "";
    this.style = {};
    this.offsetWidth = 200;
    this.offsetHeight = 80;
    this.classList = new MockClassList(this);
  }
  get textContent() { return this.text(); }
  set textContent(v) { this.children = [new TextNode(String(v))]; }
  setAttribute(k, v) { this.attrs[k] = String(v); }
  removeAttribute(k) { delete this.attrs[k]; }
  addEventListener(ev, fn) { (this.listeners[ev] ||= []).push(fn); }
  dispatch(ev, arg) { for (const fn of this.listeners[ev] || []) fn(arg); }
  append(...kids) { this.children.push(...kids); }
  replaceChildren(...kids) { this.children = [...kids]; }
  remove() {}
  querySelector() { return null; }
  getBoundingClientRect() { return { left: 20, top: 20, bottom: 40, right: 40 }; }
  click() { this.dispatch("click", { target: this }); }
  findAll(pred, out = []) {
    if (pred(this)) out.push(this);
    for (const c of this.children) if (c instanceof MockNode) c.findAll(pred, out);
    return out;
  }
  text() {
    return this.children.map((c) => (c instanceof MockNode ? c.text() : c.data)).join("");
  }
}
class TextNode { constructor(d) { this.data = d; } }
const tip_box = new MockNode("div");
tip_box.attrs.id = "tip";
tip_box.hidden = true;
const doc_listeners = {};
globalThis.Node = MockNode;
globalThis.window = { innerWidth: 1200, innerHeight: 800, addEventListener() {} };
globalThis.document = {
  createElement: (tag) => new MockNode(tag),
  createElementNS: (ns, tag) => new MockNode(tag, ns),
  createTextNode: (d) => new TextNode(String(d)),
  querySelector: (sel) => (sel === "#tip" ? tip_box : null),
  querySelectorAll: () => [],
  addEventListener: (ev, fn) => { (doc_listeners[ev] ||= []).push(fn); },
};
const { create_score_button, create_score_modal, score_badges, flame_svg, dice_svg, diceIcon, flameIcon } = await import("./scores.js");
const { tip_button, hide } = await import("./tooltip.js");

const flame_a = flame_svg(16);
const flame_b = flame_svg(16);
const dice_a = dice_svg(16);
const dice_b = dice_svg(16);
assert.equal(flame_a.ns, "http://www.w3.org/2000/svg");
assert.equal(dice_a.ns, "http://www.w3.org/2000/svg");
assert.equal(flame_a.attrs.viewBox, "0 0 64 64");
assert.equal(dice_a.attrs.viewBox, "0 0 64 64");
assert.equal(diceIcon, dice_svg);
assert.equal(flameIcon, flame_svg);
const grad_ids = (svg) => svg.findAll((n) => n.tag === "linearGradient" || n.tag === "radialGradient").map((n) => n.attrs.id);
assert.equal(grad_ids(dice_a).length, 4);
assert.equal(grad_ids(flame_a).length, 2);
assert.notDeepEqual(grad_ids(dice_a), grad_ids(dice_b));
assert.notDeepEqual(grad_ids(flame_a), grad_ids(flame_b));

function cls_of(n) {
  return `${n.className || ""} ${n.attrs.class || ""}`;
}

var opened = 0;
const top_btn = create_score_button(() => opened++);
assert.equal(top_btn.el.attrs.title, "Heat / Entropy");
assert.ok(cls_of(top_btn.el).includes("score-btn"));
assert.ok(!top_btn.el.text().includes("|"));
top_btn.update({ total: 0, tier: "Vanilla" }, { total: 0, tier: "Default" }, { silent: true });
assert.equal(top_btn.el.text(), "00");
top_btn.update({ total: 17, tier: "Spicy" }, { total: 3, tier: "Mild" }, { immediate: true });
const bubbles_up = top_btn.el.findAll((n) => cls_of(n).includes("delta-bubble"));
assert.equal(bubbles_up.length, 2);
assert.equal(bubbles_up[0].text(), "+3");
assert.ok(cls_of(bubbles_up[0]).includes("ent-up"));
assert.equal(bubbles_up[1].text(), "+17");
assert.ok(cls_of(bubbles_up[1]).includes("heat-up"));
top_btn.update({ total: 12, tier: "Mild" }, { total: 3, tier: "Mild" }, { immediate: true });
const bubbles_down = top_btn.el.findAll((n) => cls_of(n).includes("heat-down"));
assert.equal(bubbles_down.length, 1);
assert.equal(bubbles_down[0].text(), "-5");
top_btn.el.click();
assert.equal(opened, 1);

const seed_btn = score_badges({ total: 0, tier: "Vanilla" }, { total: 49, tier: "Spicy" }, () => opened++);
assert.equal(seed_btn.attrs.title, "Heat / Entropy");
assert.equal(seed_btn.text(), "490");
seed_btn.click();
assert.equal(opened, 2);

var show_hud = false;
var modal_open_state = false;
const modal = create_score_modal({
  get_show_in_game: () => show_hud,
  set_show_in_game: (v) => { show_hud = v; },
  on_toggle: (on) => { modal_open_state = on; },
});
assert.equal(modal.el.hidden, true);
modal.open({ total: 17, tier: "Spicy" }, { total: 3, tier: "Mild" });
assert.equal(modal.el.hidden, false);
assert.equal(modal_open_state, true);
const modal_text = modal.el.text();
assert.ok(modal_text.includes("Entropy and Heat"));
assert.ok(modal_text.includes("Entropy increases the more you randomise. Make things harder to turn up the heat. Try beat your previous best!"));
assert.ok(modal_text.includes("Change settings to increase (or decrease) your Heat and Entropy scores."));
assert.ok(modal_text.includes("Show my score in-game"));
assert.ok(modal_text.includes("You can adjust in-game visibility with the game's view mode settings."));
assert.ok(modal_text.includes("Also shows death-count on death, and after final credits roll."));
assert.ok(modal_text.includes("Mild"));
assert.ok(modal_text.includes("Spicy"));
assert.ok(!modal_text.includes("Inferno"));
const fills = modal.el.findAll((n) => cls_of(n).includes("thermo-fill"));
assert.equal(fills.length, 2);
assert.equal(fills[0].style.width, "3%");
assert.equal(fills[1].style.width, "17%");
assert.equal(modal.checkbox.checked, false);
modal.checkbox.checked = true;
modal.checkbox.dispatch("change");
assert.equal(show_hud, true);
modal.el.dispatch("click", { target: modal.el });
assert.equal(modal.el.hidden, true);
assert.equal(modal_open_state, false);
modal.open({ total: 17, tier: "Spicy" }, { total: 3, tier: "Mild" });
for (const fn of doc_listeners.keydown || []) fn({ key: "Escape" });
assert.equal(modal.el.hidden, true);

function open_tip(label, badge) {
  hide();
  const btn = tip_button(label, () => [document.createElement("div")], badge);
  btn.click();
  return tip_box.findAll((n) => cls_of(n).includes("tip-score-pill"));
}

const toggle_pills = open_tip("No heart drops", {
  entropy_min: 0, entropy_max: 0, heat_min: 0, heat_max: 5,
  is_slider: false, is_toggle: true, active_entropy: 0, active_heat: 5,
});
assert.equal(toggle_pills.length, 1);
assert.ok(cls_of(toggle_pills[0]).includes("tip-score-heat"));
assert.equal(toggle_pills[0].text(), "+5");

const neg_toggle_pills = open_tip("Easier toggle", {
  entropy_min: -2, entropy_max: 0, heat_min: 0, heat_max: 0,
  is_slider: false, is_toggle: true, active_entropy: -2, active_heat: 0,
});
assert.equal(neg_toggle_pills.length, 0);

const slider_pills = open_tip("Enemy health", {
  entropy_min: 0, entropy_max: 0, heat_min: -10, heat_max: 10,
  is_slider: true, is_toggle: false, active_entropy: 0, active_heat: 0,
});
assert.equal(slider_pills.length, 1);
assert.ok(cls_of(slider_pills[0]).includes("tip-score-heat"));
assert.equal(slider_pills[0].text(), "+10");

const choice_pills = open_tip("Bridge", {
  entropy_min: -2, entropy_max: 6, heat_min: 0, heat_max: 0,
  is_slider: false, is_toggle: false, active_entropy: 0, active_heat: 0,
});
assert.equal(choice_pills.length, 1);
assert.ok(cls_of(choice_pills[0]).includes("tip-score-entropy"));
assert.equal(choice_pills[0].text(), "+6");

const dual_pills = open_tip("Ice traps", {
  entropy_min: 0, entropy_max: 4, heat_min: -1, heat_max: 8,
  is_slider: false, is_toggle: false, active_entropy: 0, active_heat: 0,
});
assert.equal(dual_pills.length, 2);
assert.ok(cls_of(dual_pills[0]).includes("tip-score-entropy"));
assert.equal(dual_pills[0].text(), "+4");
assert.ok(cls_of(dual_pills[1]).includes("tip-score-heat"));
assert.equal(dual_pills[1].text(), "+8");

const zero_pills = open_tip("Cosmetic", {
  entropy_min: 0, entropy_max: 0, heat_min: 0, heat_max: 0,
  is_slider: false, is_toggle: false, active_entropy: 0, active_heat: 0,
});
assert.equal(zero_pills.length, 0);
assert.equal(tip_box.findAll((n) => cls_of(n).includes("tip-scores")).length, 0);

const none_pills = open_tip("No badge", null);
assert.equal(none_pills.length, 0);
assert.equal(tip_box.findAll((n) => cls_of(n).includes("tip-scores")).length, 0);
"##;
        std::fs::write(dir.join("run.mjs"), script).unwrap();
        let o: std::process::Output = std::process::Command::new("node").arg(dir.join("run.mjs")).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
