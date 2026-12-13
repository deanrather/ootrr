use std::collections::{BTreeMap as BM, BTreeSet as BS};
use std::fs;
use std::path::PathBuf as PB;

use super::menu::{self as mn, Entry, Kind as VK, PortSection, View, Widget};
use super::model::{Choice, Kind, Schema, Setting, Value};
use super::schema;
use crate::json::{self, Json};

const MARKS: [&str; 4] = ["Untested in the game.", "Untested in game.", "Not tested in the game yet.", "Experimental."];
const SHIPPED: &str = "0.9";
const NEXT: &str = "1.0";
const NEW: [&str; 6] = [
    crate::heat::SETTING,
    crate::enemy_souls::SETTING,
    crate::enemy_souls::MODE_SETTING,
    crate::enemy_souls::START_SETTING,
    crate::difficulty::GROUPS,
    crate::difficulty::MINIBOSSES_ANYWHERE,
];
const CERTIFIED: [&str; 8] = [
    "open_forest",
    "skip_ganon_trials",
    "shuffle_shops",
    "shuffle_dungeon_rewards",
    "scrub_prices",
    "merchant_prices",
    "fairy_prices",
    "door_of_time_condition",
];
const UNSTABLE_CHOICES: [(&str, &str); 1] = [("door_of_time_condition", "open")];

enum Slot {
    Set { id: &'static str, hidden: bool, each: bool, view: Option<&'static View> },
    Stub { label: &'static str, widget: &'static Widget, tip: &'static str },
}

struct Sec {
    label: String,
    note: Option<String>,
    slots: Vec<Slot>,
}

struct Pg {
    id: &'static str,
    label: &'static str,
    heading: &'static str,
    secs: Vec<Sec>,
}

struct Place {
    page: String,
    section: String,
    order: i64,
    hidden: bool,
    each: bool,
    view: Option<&'static View>,
}

type OptRow<'a> = (String, String, String, bool, Option<&'a Choice>);

fn root() -> PB {
    PB::from(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn marked(s: &str) -> bool {
    MARKS.iter().any(|m| s.contains(m))
}

fn strip(s: &str) -> String {
    let mut out: String = s.to_string();
    for m in MARKS {
        for pat in [format!("\n\n{m}"), format!(" {m}"), format!("{m} "), m.to_string()] {
            out = out.replace(&pat, "");
        }
    }
    out.trim().to_string()
}

fn text(s: &str) -> Json {
    Json::from(strip(s))
}

fn nullable(s: &str) -> Json {
    if s.is_empty() { Json::Null } else { text(s) }
}

fn slug(s: &str) -> String {
    let raw: String = s.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    raw.split('_').filter(|x| !x.is_empty()).collect::<Vec<&str>>().join("_")
}

fn port_sec(s: &'static PortSection) -> Sec {
    let slots: Vec<Slot> = s
        .entries
        .iter()
        .map(|e| match e {
            Entry::View(v) => Slot::Set { id: v.id, hidden: false, each: false, view: Some(*v) },
            Entry::Plain(id) => Slot::Set { id: *id, hidden: mn::HIDDEN.contains(id), each: false, view: None },
            Entry::Hidden(id) => Slot::Set { id: *id, hidden: true, each: false, view: None },
            Entry::Each(id) => Slot::Set { id: *id, hidden: false, each: true, view: None },
            Entry::Stub(label, widget, tip) => Slot::Stub { label: *label, widget, tip: *tip },
        })
        .collect();
    let note: Option<String> = if s.sub.is_empty() { None } else { Some(s.sub.to_string()) };
    Sec { label: s.label.to_string(), note, slots }
}

fn take(pages: &mut Vec<Pg>, page: &str) -> Vec<Sec> {
    let at: usize = pages.iter().position(|p| p.id == page).unwrap();
    pages.remove(at).secs
}

fn page_mut<'a>(pages: &'a mut [Pg], page: &str) -> &'a mut Pg {
    pages.iter_mut().find(|p| p.id == page).unwrap()
}

fn ids_on(pages: &[Pg], page: &str) -> Vec<&'static str> {
    pages
        .iter()
        .filter(|p| p.id == page)
        .flat_map(|p| p.secs.iter())
        .flat_map(|s| s.slots.iter())
        .filter_map(|s| match s {
            Slot::Set { id, .. } => Some(*id),
            Slot::Stub { .. } => None,
        })
        .collect()
}

fn layout() -> (Vec<Pg>, BS<&'static str>) {
    assert!(mn::PORT.is_empty());
    let mut pages: Vec<Pg> = Vec::new();
    for p in mn::MENU {
        let mut secs: Vec<Sec> = Vec::new();
        for (_, tab) in mn::MOVED.iter().filter(|(id, _)| *id == p.id) {
            let t: &'static [PortSection] = *tab;
            secs.extend(t.iter().map(port_sec));
        }
        for s in p.sections {
            let slots: Vec<Slot> = s.ids.iter().map(|id| Slot::Set { id: *id, hidden: mn::HIDDEN.contains(id), each: false, view: None }).collect();
            secs.push(Sec { label: s.label.to_string(), note: None, slots });
        }
        pages.push(Pg { id: p.id, label: p.label, heading: p.heading, secs });
    }
    let mut exp: BS<&'static str> = BS::new();
    for page in ["experimental", "grottos", "difficulty"] {
        exp.extend(ids_on(&pages, page));
    }
    let sanities: Vec<Sec> = take(&mut pages, "experimental");
    page_mut(&mut pages, "locations").secs.extend(sanities);
    let grottos: Vec<Sec> = take(&mut pages, "grottos");
    let moved: Vec<Slot> = grottos.into_iter().flat_map(|s| s.slots).collect();
    let doors: &mut Sec = page_mut(&mut pages, "world").secs.iter_mut().find(|s| s.label == "Entrances and doors").unwrap();
    let at: usize = doors.slots.iter().position(|s| matches!(s, Slot::Set { id, .. } if *id == "shuffle_entrances")).unwrap() + 1;
    for (k, s) in moved.into_iter().enumerate() {
        doors.slots.insert(at + k, s);
    }
    let heat: Vec<Sec> = take(&mut pages, "heat");
    page_mut(&mut pages, "tweaks").secs.extend(heat);
    assert!(!pages.iter().any(|p| p.heading == mn::IN_DEV));
    (pages, exp)
}

fn widget_json(w: &Widget) -> Json {
    match w {
        Widget::Check => Json::obj().with("type", "check".into()),
        Widget::Pick(opts, at) => Json::obj().with("type", "pick".into()).with("choices", Json::strs(opts.iter().copied())).with("value", (*at as i64).into()),
        Widget::Slider(min, max, at) => Json::obj().with("type", "slider".into()).with("min", (*min).into()).with("max", (*max).into()).with("value", (*at).into()),
    }
}

fn placements(pages: &[Pg], sch: &Schema) -> (Json, BM<&'static str, Place>, Vec<Json>) {
    let have: BS<&str> = sch.settings.iter().map(|s| s.id.as_str()).collect();
    let mut places: BM<&'static str, Place> = BM::new();
    let mut stubs: Vec<Json> = Vec::new();
    let mut out: Vec<Json> = Vec::new();
    for p in pages {
        let mut used: BS<String> = BS::new();
        let mut secs: Vec<Json> = Vec::new();
        for s in &p.secs {
            let live: Vec<&Slot> = s
                .slots
                .iter()
                .filter(|x| match x {
                    Slot::Set { id, .. } => have.contains(id),
                    Slot::Stub { .. } => true,
                })
                .collect();
            if live.is_empty() {
                continue;
            }
            let base: String = slug(&s.label);
            let mut sid: String = base.clone();
            let mut k: usize = 2;
            while !used.insert(sid.clone()) {
                sid = format!("{base}_{k}");
                k += 1;
            }
            for (i, slot) in live.iter().enumerate() {
                let order: i64 = (i as i64 + 1) * 10;
                match slot {
                    Slot::Set { id, hidden, each, view } => {
                        let at: Place = Place { page: p.id.to_string(), section: sid.clone(), order, hidden: *hidden, each: *each, view: *view };
                        let prev: Option<Place> = places.insert(*id, at);
                        assert!(prev.is_none(), "{id} is placed in the menu twice");
                    }
                    Slot::Stub { label, widget, tip } => stubs.push(
                        Json::obj()
                            .with("page", p.id.into())
                            .with("section", sid.as_str().into())
                            .with("order", order.into())
                            .with("label", text(label))
                            .with("widget", widget_json(widget))
                            .with("tip", text(tip)),
                    ),
                }
            }
            let note: Json = s.note.as_deref().map_or(Json::Null, text);
            secs.push(Json::obj().with("id", sid.as_str().into()).with("heading", s.label.as_str().into()).with("label", s.label.as_str().into()).with("note", note));
        }
        if !secs.is_empty() {
            out.push(Json::obj().with("id", p.id.into()).with("label", p.label.into()).with("heading", p.heading.into()).with("note", Json::Null).with("sections", Json::Arr(secs)));
        }
    }
    (Json::Arr(out), places, stubs)
}

fn pure(st: &Setting, v: &View) -> bool {
    if mn::NOTES.iter().any(|(id, _)| *id == v.id) {
        return false;
    }
    if v.opts.iter().any(|o| !o.live || !o.needs.is_empty() || !o.also.is_empty()) {
        return false;
    }
    let ours: Vec<&str> = v.opts.iter().map(|o| o.ours).collect();
    match (st.kind, &v.kind) {
        (Kind::Toggle, VK::Check) => ours == ["false", "true"],
        (Kind::Choice, VK::Pick) => {
            let want: Vec<&str> = st.choices.iter().filter(|c| !c.hidden).map(|c| c.id.as_str()).collect();
            ours == want && st.choices.iter().all(|c| c.needs.is_empty())
        }
        _ => false,
    }
}

fn view_json(v: &View) -> Json {
    let opts: Vec<Json> = v
        .opts
        .iter()
        .map(|o| Json::obj().with("label", text(o.label)).with("ours", o.ours.into()).with("live", o.live.into()).with("needs", o.needs.into()).with("also", o.also.into()))
        .collect();
    let note: Json = mn::NOTES.iter().find(|(id, _)| *id == v.id).map_or(Json::Null, |(_, n)| text(n));
    let j: Json = Json::obj();
    let j: Json = match v.kind {
        VK::Pick => j.with("kind", "pick".into()).with("label", text(v.label)).with("tip", text(v.tip)).with("note", note),
        VK::Check => j.with("kind", "check".into()).with("label", text(v.label)).with("tip", text(v.tip)).with("note", note),
        VK::Steps(min, max) => j.with("kind", "steps".into()).with("label", text(v.label)).with("tip", text(v.tip)).with("note", note).with("min", min.into()).with("max", max.into()),
        VK::Number(min, max, live, needs) => j
            .with("kind", "number".into())
            .with("label", text(v.label))
            .with("tip", text(v.tip))
            .with("note", note)
            .with("min", min.into())
            .with("max", max.into())
            .with("live", live.into())
            .with("needs", needs.into()),
    };
    j.with("opts", Json::Arr(opts))
}

fn option_rows(st: &Setting) -> Vec<OptRow<'_>> {
    match st.kind {
        Kind::Toggle => vec![("false".to_string(), "Off".to_string(), String::new(), false, None), ("true".to_string(), "On".to_string(), String::new(), false, None)],
        Kind::Choice | Kind::Multi => st.choices.iter().map(|c| (c.id.clone(), c.label.clone(), c.tip.clone(), c.hidden, Some(c))).collect(),
        Kind::Number | Kind::List => Vec::new(),
    }
}

fn is_default(st: &Setting, key: &str) -> bool {
    match &st.default {
        Value::Str(d) => d == key,
        Value::Set(xs) => xs.iter().any(|x| x == key),
        Value::Bool(b) => (key == "true") == *b,
        Value::Int(_) => false,
    }
}

fn stamp(created: &str, updated: &str, certified: Option<&str>) -> Json {
    Json::obj().with("created", created.into()).with("updated", updated.into()).with("certified", certified.map_or(Json::Null, Json::from)).with("note", "".into())
}

fn weight(w: Option<&Json>, k: &str) -> Json {
    Json::Int(w.and_then(|x| x.get(k)).and_then(Json::as_i64).unwrap_or(0))
}

fn setting_entry(st: &Setting, at: &Place, exp: &BS<&str>, heat: Option<&Json>) -> Json {
    let id: &str = st.id.as_str();
    let flat: bool = at.view.is_some_and(|v| pure(st, v));
    let view_marked: bool = at.view.is_some_and(|v| marked(v.tip) || marked(v.label));
    let (created, updated, certified): (&str, &str, Option<&str>) = if NEW.contains(&id) {
        (NEXT, NEXT, None)
    } else if CERTIFIED.contains(&id) {
        (SHIPPED, SHIPPED, Some(SHIPPED))
    } else if exp.contains(id) || marked(&st.tip) || marked(&st.label) || view_marked {
        (SHIPPED, NEXT, None)
    } else {
        (SHIPPED, SHIPPED, Some(SHIPPED))
    };
    let (label, tip): (&str, &str) = match at.view {
        Some(v) if flat => (v.label, v.tip),
        _ => (st.label.as_str(), st.tip.as_str()),
    };
    let relabel: BM<&str, &str> = match at.view {
        Some(v) if flat => v.opts.iter().map(|o| (o.ours, o.label)).collect(),
        _ => BM::new(),
    };
    let mut opts: Json = Json::obj();
    for (key, olabel, otip, hidden, ch) in option_rows(st) {
        let w: Option<&Json> = heat.and_then(|h| h.get("options")).and_then(|o| o.get(&key));
        let risky: bool = ch.is_some_and(|c| marked(&c.tip) || marked(&c.label)) || UNSTABLE_CHOICES.contains(&(id, key.as_str()));
        if risky && is_default(st, &key) {
            eprintln!("{id}: default choice {key} is marked untested; left without a stamp");
        }
        let stab: Json = if risky && !is_default(st, &key) { stamp(created, NEXT, None) } else { Json::Null };
        let shown: &str = relabel.get(key.as_str()).copied().unwrap_or(olabel.as_str());
        let row: Json = Json::obj()
            .with("label", text(shown))
            .with("tip", text(&otip))
            .with("hidden", hidden.into())
            .with("stability", stab)
            .with("entropy", weight(w, "entropy"))
            .with("heat", weight(w, "heat"));
        opts.put(&key, row);
    }
    if let Some(known) = heat.and_then(|h| h.get("options")).and_then(Json::as_obj) {
        for (k, _) in known {
            if opts.get(k).is_none() {
                eprintln!("{id}: weight option {k} is not a choice; dropped");
            }
        }
    }
    let category: &str = heat.and_then(|h| h.get("category")).and_then(Json::as_str).unwrap_or("none");
    let knots: Json = heat.and_then(|h| h.get("knots")).cloned().unwrap_or(Json::Null);
    let per_item: Json = heat.and_then(|h| h.get("per_item")).cloned().unwrap_or(Json::Null);
    let view: Json = match at.view {
        Some(v) if !flat => view_json(v),
        _ => Json::Null,
    };
    let entry_kind: &str = if at.each { "each" } else { "plain" };
    Json::obj()
        .with("page", at.page.as_str().into())
        .with("section", at.section.as_str().into())
        .with("order", at.order.into())
        .with("entry_kind", entry_kind.into())
        .with("label", text(label))
        .with("tip", text(tip))
        .with("needs_text", nullable(&st.needs_text))
        .with("tag", st.tag.name().into())
        .with("group", nullable(&st.group))
        .with("hidden", at.hidden.into())
        .with("stability", stamp(created, updated, certified))
        .with("category", category.into())
        .with("knots", knots)
        .with("per_item", per_item)
        .with("view", view)
        .with("options", opts)
}

fn block<'a>(src: &'a str, name: &str) -> Vec<&'a str> {
    let start: usize = src.find(&format!("const {name}")).unwrap();
    let body: &str = &src[start..];
    let end: usize = body.find("];").unwrap();
    body[..end].lines().map(str::trim).filter(|l| l.starts_with("(\"")).collect()
}

fn quoted(line: &str) -> Vec<&str> {
    line.split('"').skip(1).step_by(2).collect()
}

fn categories(src: &str) -> Json {
    let rows: Vec<Json> = block(src, "CATEGORIES")
        .into_iter()
        .map(|l| {
            let q: Vec<&str> = quoted(l);
            let entropy: bool = l.trim_end_matches([')', ',']).ends_with("true");
            Json::obj().with("id", q[0].into()).with("label", q[1].into()).with("is_entropy", entropy.into())
        })
        .collect();
    assert!(!rows.is_empty());
    Json::Arr(rows)
}

fn pairs(src: &str, name: &str, sch: &Schema) -> Json {
    let mut out: BM<String, Json> = BM::new();
    for l in block(src, name) {
        let id: &str = quoted(l)[0];
        let rest: &str = l.split("PresetVal::").nth(1).unwrap();
        let v: Json = if let Some(n) = rest.strip_prefix("Int(") {
            Json::Int(n.split(')').next().unwrap().parse().unwrap())
        } else if let Some(b) = rest.strip_prefix("Bool(") {
            Json::Bool(b.starts_with("true"))
        } else {
            Json::from(quoted(rest)[0])
        };
        if sch.get(id).is_none() {
            eprintln!("{name}: {id} is not a setting");
        }
        out.insert(id.to_string(), v);
    }
    assert!(!out.is_empty());
    let mut j: Json = Json::obj();
    for (k, v) in out {
        j.put(&k, v);
    }
    j
}

fn generate() -> String {
    let sch: &Schema = schema();
    let base: PB = root();
    let heat_text: String = fs::read_to_string(base.join("data").join("setting_heat_entropy.json")).unwrap();
    let heat: Json = json::parse(&heat_text).unwrap();
    let scores: String = fs::read_to_string(base.join("devtools").join("src").join("scores.rs")).unwrap();
    let (pages, exp): (Vec<Pg>, BS<&'static str>) = layout();
    let (pages_json, places, stubs): (Json, BM<&'static str, Place>, Vec<Json>) = placements(&pages, sch);
    let missing: Vec<&str> = sch.settings.iter().map(|s| s.id.as_str()).filter(|id| !places.contains_key(id)).collect();
    assert!(missing.is_empty(), "settings with no place in the menu: {missing:?}");
    let rows: Option<&Json> = heat.get("settings");
    if let Some(all) = rows.and_then(Json::as_obj) {
        for (k, _) in all {
            if sch.get(k).is_none() {
                eprintln!("weights for {k} have no setting; dropped");
            }
        }
    }
    let mut sorted: BM<&str, Json> = BM::new();
    for st in &sch.settings {
        let at: &Place = places.get(st.id.as_str()).unwrap();
        let w: Option<&Json> = rows.and_then(|r| r.get(&st.id));
        if w.is_none() {
            eprintln!("{}: no Heat/Entropy weights; category none", st.id);
        }
        sorted.insert(st.id.as_str(), setting_entry(st, at, &exp, w));
    }
    let mut settings: Json = Json::obj();
    for (id, j) in sorted {
        settings.put(id, j);
    }
    let presets: Json = Json::obj().with("max_heat", pairs(&scores, "MAX_HEAT_PAIRS", sch)).with("max_entropy", pairs(&scores, "MAX_ENTROPY_PAIRS", sch));
    let doc: Json = Json::obj()
        .with("version", Json::Int(1))
        .with("categories", categories(&scores))
        .with("pages", pages_json)
        .with("settings", settings)
        .with("stubs", Json::Arr(stubs))
        .with("score_presets", presets);
    let mut out: String = doc.pretty();
    out.push('\n');
    out
}

#[test]
#[ignore]
fn generate_ui_settings_json() {
    let out: String = generate();
    assert_eq!(out, generate());
    for m in MARKS {
        assert!(!out.contains(m), "{m} is still in the output");
    }
    let back: Json = json::parse(&out).unwrap();
    let n: usize = back.get("settings").and_then(Json::as_obj).map(|x| x.len()).unwrap();
    assert_eq!(n, schema().settings.len());
    let path: PB = root().join("data").join("ui_settings.json");
    fs::write(&path, out.as_bytes()).unwrap();
    println!("wrote {} ({} settings, {} bytes)", path.display(), n, out.len());
}
