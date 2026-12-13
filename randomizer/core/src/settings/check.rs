use std::collections::BTreeSet as Set;

use super::model::{Kind, Schema, Setting, Value};
use super::stability::{Minor, StabilityMeta as Meta};
use super::ui_data::{PresetValue, UiData, UiSetting, View};
use crate::error::{Error, Res};

pub const ITEM_MAX_BYTES: usize = 96;
pub const LIST_MAX_ITEMS: usize = 4096;
pub const NOTE_MAX_CHARS: usize = 120;
pub const RETIRED_TEXT: [&str; 2] = ["Untested in game.", "Experimental."];

pub fn id_ok(s: &str) -> bool {
    let mut c: std::str::Chars = s.chars();
    match c.next() {
        Some(f) if f.is_ascii_lowercase() => {}
        _ => return false,
    }
    s.len() <= 48 && c.all(|x| x.is_ascii_lowercase() || x.is_ascii_digit() || x == '_')
}

pub fn list_item_ok(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= ITEM_MAX_BYTES
        && s.trim() == s
        && s.chars().all(|c| c.is_ascii_alphanumeric() || " _.:'()/-".contains(c))
}

fn bad(s: &Setting, m: &str) -> Error {
    Error::Msg(format!("setting {}: {m}", s.id))
}

impl Setting {
    pub fn check(&self, v: &Value) -> Res<()> {
        match (self.kind, v) {
            (Kind::Toggle, Value::Bool(_)) => Ok(()),
            (Kind::Choice, Value::Str(x)) => {
                if self.choice_index(x).is_some() {
                    Ok(())
                } else {
                    Err(bad(self, &format!("{x:?} is not one of its choices")))
                }
            }
            (Kind::Number, Value::Int(n)) => {
                if *n < self.min || *n > self.max {
                    Err(bad(self, &format!("{n} is outside {}..={}", self.min, self.max)))
                } else {
                    Ok(())
                }
            }
            (Kind::Multi, Value::Set(xs)) => {
                for x in xs {
                    if self.choice_index(x).is_none() {
                        return Err(bad(self, &format!("{x:?} is not one of its choices")));
                    }
                }
                Ok(())
            }
            (Kind::List, Value::Set(xs)) => {
                if xs.len() > self.max_items {
                    return Err(bad(self, &format!("more than {} entries", self.max_items)));
                }
                for x in xs {
                    if !list_item_ok(x) {
                        return Err(bad(self, &format!("entry {x:?} has characters or a length that is not allowed")));
                    }
                }
                Ok(())
            }
            _ => Err(bad(self, &format!("expected a {} value", self.kind.name()))),
        }
    }
}

impl Schema {
    pub fn problems(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut gids: Set<&str> = Set::new();
        for g in &self.groups {
            if !id_ok(&g.id) {
                out.push(format!("group id {:?} is malformed", g.id));
            }
            if !gids.insert(&g.id) {
                out.push(format!("group id {} is duplicated", g.id));
            }
            if g.label.is_empty() {
                out.push(format!("group {} has no label", g.id));
            }
        }
        let mut ids: Set<&str> = Set::new();
        let mut nums: Set<u16> = Set::new();
        let mut seen: Vec<&Setting> = Vec::new();
        for s in &self.settings {
            let n: &str = &s.id;
            if !id_ok(n) {
                out.push(format!("setting id {n:?} is malformed"));
            }
            if !ids.insert(n) {
                out.push(format!("setting id {n} is duplicated"));
            }
            if s.num == 0 || !nums.insert(s.num) {
                out.push(format!("setting {n} has a zero or duplicated num {}", s.num));
            }
            if super::list::retired_num(s.num).is_some() || super::list::retired_id(n) {
                out.push(format!("setting {n} reuses the retired num {} or id", s.num));
            }
            if s.label.is_empty() {
                out.push(format!("setting {n} has no label"));
            }
            if s.tip.is_empty() {
                out.push(format!("setting {n} has no tooltip"));
            }
            if !gids.contains(s.group.as_str()) {
                out.push(format!("setting {n} names the missing group {}", s.group));
            }
            self.problems_kind(s, &mut out);
            if let Err(e) = s.check(&s.default) {
                out.push(format!("default is invalid: {e}"));
            }
            if let Some(d) = &s.disabled
                && let Err(e) = s.check(d)
            {
                out.push(format!("disabled value is invalid: {e}"));
            }
            if let Some(x) = &s.wire
                && let Err(e) = s.check(x)
            {
                out.push(format!("string baseline is invalid: {e}"));
            }
            if let Some(b) = &s.max_by {
                match seen.iter().find(|x| &x.id == b) {
                    Some(t) if t.kind == Kind::Number && s.kind == Kind::Number => {
                        if let (Value::Int(d), Value::Int(m)) = (&s.default, &t.default)
                            && d > m
                        {
                            out.push(format!("setting {n} default exceeds the default of {b}"));
                        }
                    }
                    _ => out.push(format!("setting {n} max_by {b} must be an earlier number setting")),
                }
            }
            for d in &s.deps {
                match seen.iter().find(|x| x.id == d.on) {
                    None => out.push(format!("setting {n} depends on {} which is missing or listed later", d.on)),
                    Some(t) => {
                        for v in d.cond.values() {
                            if t.check(v).is_err() {
                                out.push(format!("setting {n} compares {} with the invalid value {v:?}", d.on));
                            }
                        }
                    }
                }
            }
            seen.push(s);
        }
        out
    }

    fn problems_kind(&self, s: &Setting, out: &mut Vec<String>) {
        let n: &str = &s.id;
        let has_choices: bool = matches!(s.kind, Kind::Choice | Kind::Multi);
        if has_choices && s.choices.is_empty() {
            out.push(format!("setting {n} has no choices"));
        }
        if !has_choices && !s.choices.is_empty() {
            out.push(format!("setting {n} has choices but is a {}", s.kind.name()));
        }
        let mut cids: Set<&str> = Set::new();
        let mut wires: Set<usize> = Set::new();
        for (i, c) in s.choices.iter().enumerate() {
            if !id_ok(&c.id) {
                out.push(format!("setting {n} choice id {:?} is malformed", c.id));
            }
            if !cids.insert(&c.id) {
                out.push(format!("setting {n} choice {} is duplicated", c.id));
            }
            if c.label.is_empty() {
                out.push(format!("setting {n} choice {} has no label", c.id));
            }
            let w: usize = c.wire.unwrap_or(i);
            if u32::try_from(w).is_err() {
                out.push(format!("setting {n} choice {} wire code {w} is invalid", c.id));
            }
            if !wires.insert(w) {
                out.push(format!("setting {n} choice {} wire code {w} is duplicated", c.id));
            }
        }
        if s.kind == Kind::Number && s.min > s.max {
            out.push(format!("setting {n} has min above max"));
        }
        if s.kind == Kind::List && (s.max_items == 0 || s.max_items > LIST_MAX_ITEMS) {
            out.push(format!("setting {n} needs max_items in 1..={LIST_MAX_ITEMS}"));
        }
        if s.kind == Kind::Multi && !matches!(s.default, Value::Set(_)) {
            out.push(format!("setting {n} default must be a set"));
        }
    }
}

pub fn option_keys(s: &Setting) -> Vec<String> {
    match s.kind {
        Kind::Toggle => vec!["false".to_string(), "true".to_string()],
        Kind::Choice | Kind::Multi => s.choices.iter().map(|c| c.id.clone()).collect(),
        Kind::Number | Kind::List => Vec::new(),
    }
}

fn default_keys(s: &Setting) -> Vec<String> {
    match (&s.default, s.kind) {
        (Value::Bool(b), Kind::Toggle) => vec![b.to_string()],
        (Value::Str(x), Kind::Choice) => vec![x.clone()],
        (Value::Set(xs), Kind::Multi) => xs.clone(),
        _ => Vec::new(),
    }
}

fn stamp_problems(at: &str, m: &Meta, current: Minor, out: &mut Vec<String>) {
    if m.updated < m.created {
        out.push(format!("{at}: updated {} is before created {}", m.updated, m.created));
    }
    if let Some(c) = m.certified
        && c > current
    {
        out.push(format!("{at}: certified {c} is after the current minor {current}"));
    }
    let n: usize = m.note.chars().count();
    if n > NOTE_MAX_CHARS {
        out.push(format!("{at}: note is {n} characters, longer than {NOTE_MAX_CHARS}"));
    }
    retired_text(&format!("{at} note"), &m.note, out);
}

fn retired_text(at: &str, t: &str, out: &mut Vec<String>) {
    for r in RETIRED_TEXT {
        if t.contains(r) {
            out.push(format!("{at} still says {r:?}"));
        }
    }
}

fn view_problems(at: &str, v: &View, out: &mut Vec<String>) {
    retired_text(&format!("{at} view label"), &v.label, out);
    retired_text(&format!("{at} view tip"), &v.tip, out);
    if let Some(n) = &v.note {
        retired_text(&format!("{at} view note"), n, out);
    }
    for o in &v.opts {
        retired_text(&format!("{at} view choice label"), &o.label, out);
    }
}

fn placement_problems(at: &str, data: &UiData, page: &str, section: &str, out: &mut Vec<String>) {
    match data.page(page) {
        None => out.push(format!("{at} names the missing page {page}")),
        Some(p) if p.section(section).is_none() => out.push(format!("{at} names the missing section {section} on page {page}")),
        Some(_) => {}
    }
}

fn ui_setting_problems(s: Option<&Setting>, u: &UiSetting, data: &UiData, cats: &Set<&str>, current: Minor, out: &mut Vec<String>) {
    let at: String = format!("ui setting {}", u.id);
    placement_problems(&at, data, &u.page, &u.section, out);
    if !cats.contains(u.category.as_str()) {
        out.push(format!("{at} names the unknown category {}", u.category));
    }
    stamp_problems(&format!("{at} stability"), &u.stability, current, out);
    retired_text(&format!("{at} label"), &u.label, out);
    retired_text(&format!("{at} tip"), &u.tip, out);
    if let Some(t) = &u.needs_text {
        retired_text(&format!("{at} needs_text"), t, out);
    }
    if let Some(v) = &u.view {
        view_problems(&at, v, out);
    }
    let mut have: Set<&str> = Set::new();
    for o in &u.options {
        let oat: String = format!("{at} option {}", o.id);
        if !have.insert(o.id.as_str()) {
            out.push(format!("{oat} is listed more than once"));
        }
        retired_text(&format!("{oat} label"), &o.label, out);
        retired_text(&format!("{oat} tip"), &o.tip, out);
        if let Some(m) = &o.stability {
            stamp_problems(&format!("{oat} stability"), m, current, out);
            if m.created < u.stability.created {
                out.push(format!("{oat} stability: created {} is older than its setting's created {}", m.created, u.stability.created));
            }
        }
    }
    let Some(s) = s else {
        return;
    };
    let want: Vec<String> = option_keys(s);
    for k in &want {
        if !have.contains(k.as_str()) {
            out.push(format!("{at} is missing the option {k}"));
        }
    }
    for k in &have {
        if !want.iter().any(|w| w == k) {
            out.push(format!("{at} has the unknown option {k}"));
        }
    }
    for k in default_keys(s) {
        if u.option(&k).and_then(|o| o.stability.as_ref()).is_some_and(|m| !m.is_stable()) {
            out.push(format!("{at}: default choice {k} is unstable"));
        }
    }
}

pub fn ui_problems(sch: &Schema, data: &UiData, current: Minor) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let wire: Set<&str> = sch.settings.iter().map(|s| s.id.as_str()).filter(|id| !super::list::retired_id(id)).collect();
    let mut keys: Set<&str> = Set::new();
    for u in &data.settings {
        if !keys.insert(u.id.as_str()) {
            out.push(format!("ui setting {} is listed more than once", u.id));
        }
        if !wire.contains(u.id.as_str()) {
            out.push(format!("ui setting {} is not a setting in the schema", u.id));
        }
    }
    for id in &wire {
        if !keys.contains(id) {
            out.push(format!("setting {id} has no ui_settings entry"));
        }
    }
    let mut cats: Set<&str> = Set::new();
    for c in &data.categories {
        if !cats.insert(c.id.as_str()) {
            out.push(format!("category {} is listed more than once", c.id));
        }
    }
    for p in &data.pages {
        if let Some(n) = &p.note {
            retired_text(&format!("page {} note", p.id), n, &mut out);
        }
        for sec in &p.sections {
            if let Some(n) = &sec.note {
                retired_text(&format!("page {} section {} note", p.id, sec.id), n, &mut out);
            }
        }
    }
    for u in &data.settings {
        ui_setting_problems(sch.get(&u.id), u, data, &cats, current, &mut out);
    }
    for st in &data.stubs {
        let at: String = format!("stub {:?}", st.label);
        placement_problems(&at, data, &st.page, &st.section, &mut out);
        retired_text(&format!("{at} label"), &st.label, &mut out);
        retired_text(&format!("{at} tip"), &st.tip, &mut out);
    }
    let lists: [(&str, &[(String, PresetValue)]); 2] = [("max_heat", &data.score_presets.max_heat), ("max_entropy", &data.score_presets.max_entropy)];
    for (name, list) in lists {
        for (id, pv) in list {
            match sch.get(id) {
                None => out.push(format!("score preset {name} names the unknown setting {id}")),
                Some(s) => {
                    if let Err(e) = s.check(&pv.value()) {
                        out.push(format!("score preset {name}: {e}"));
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::model::{Cond, Group};
    use super::super::schema;
    use super::super::stability::target_minor;
    use super::super::ui_data::{Category, EntryKind, Page, ScorePresets, Section, Stub, UiOption, ViewKind, ViewOpt, Widget, ui_data};
    use super::*;

    const V09: Minor = Minor::new(0, 9);
    const V10: Minor = Minor::new(1, 0);
    const V11: Minor = Minor::new(1, 1);

    fn meta(created: Minor, updated: Minor, certified: Option<Minor>) -> Meta {
        Meta { created, updated, certified, note: String::new() }
    }

    fn ui_opt(id: &str) -> UiOption {
        UiOption { id: id.to_string(), label: id.to_uppercase(), tip: String::new(), hidden: false, stability: None, entropy: 0, heat: 0 }
    }

    fn row(id: &str, opts: &[&str]) -> UiSetting {
        UiSetting {
            id: id.to_string(),
            page: "p".to_string(),
            section: "s".to_string(),
            order: 10,
            entry_kind: EntryKind::Plain,
            label: "L".to_string(),
            tip: "T".to_string(),
            needs_text: None,
            tag: None,
            group: None,
            hidden: false,
            stability: meta(V09, V09, Some(V09)),
            category: "none".to_string(),
            knots: None,
            per_item: None,
            view: None,
            options: opts.iter().map(|o| ui_opt(o)).collect(),
        }
    }

    fn view(tip: &str) -> View {
        View {
            kind: ViewKind::Pick,
            label: "V".to_string(),
            tip: tip.to_string(),
            note: None,
            min: None,
            max: None,
            live: None,
            needs: None,
            opts: vec![ViewOpt { label: "X".to_string(), ours: "x".to_string(), live: true, needs: String::new(), also: String::new() }],
        }
    }

    fn fixture_schema() -> Schema {
        one(vec![ok_choice(), Setting::toggle(2, "t", "g", "T", false).tip("t")])
    }

    fn fixture_data() -> UiData {
        UiData {
            version: 1,
            categories: vec![Category { id: "none".to_string(), label: "None".to_string(), is_entropy: false }],
            pages: vec![Page {
                id: "p".to_string(),
                label: "P".to_string(),
                heading: "H".to_string(),
                note: None,
                sections: vec![Section { id: "s".to_string(), heading: "S".to_string(), label: "S".to_string(), note: None }],
            }],
            settings: vec![row("a", &["x", "y"]), row("t", &["false", "true"])],
            stubs: vec![Stub { page: "p".to_string(), section: "s".to_string(), order: 99, label: "Soon".to_string(), widget: Widget::Check, tip: "Not yet.".to_string() }],
            score_presets: ScorePresets { max_heat: vec![("t".to_string(), PresetValue::Bool(true))], max_entropy: vec![("a".to_string(), PresetValue::Str("y".to_string()))] },
        }
    }

    fn broken(f: fn(&mut UiData), want: &str) {
        let mut d: UiData = fixture_data();
        f(&mut d);
        let p: Vec<String> = ui_problems(&fixture_schema(), &d, V10);
        assert!(p.iter().any(|m| m.contains(want)), "wanted {want:?} in {p:?}");
    }

    #[test]
    fn the_clean_ui_fixture_has_no_problems() {
        assert_eq!(ui_problems(&fixture_schema(), &fixture_data(), V10), Vec::<String>::new());
    }

    #[test]
    fn the_shipped_ui_settings_have_no_problems() {
        let p: Vec<String> = ui_problems(schema(), ui_data(), target_minor());
        assert!(p.is_empty(), "{p:#?}");
    }

    #[test]
    fn a_setting_stamp_must_be_ordered_short_and_not_from_the_future() {
        broken(|d| d.settings[0].stability.created = V11, "updated 0.9 is before created 1.1");
        broken(|d| d.settings[0].stability.note = "n".repeat(121), "note is 121 characters");
        broken(|d| d.settings[0].stability.certified = Some(V11), "certified 1.1 is after the current minor 1.0");
        broken(|d| d.settings[0].stability.note = "Untested in game.".to_string(), "stability note still says");
        let mut ok: UiData = fixture_data();
        ok.settings[0].stability.note = "n".repeat(120);
        ok.settings[0].stability.certified = Some(V10);
        ok.settings[0].stability.updated = V10;
        assert_eq!(ui_problems(&fixture_schema(), &ok, V10), Vec::<String>::new());
    }

    #[test]
    fn a_choice_stamp_must_be_ordered_short_not_from_the_future_and_no_older_than_its_setting() {
        broken(|d| d.settings[0].options[1].stability = Some(meta(V10, V09, None)), "option y stability: updated 0.9 is before created 1.0");
        broken(
            |d| {
                d.settings[0].options[1].stability = Some(Meta { created: V09, updated: V10, certified: None, note: "n".repeat(121) });
            },
            "option y stability: note is 121 characters",
        );
        broken(|d| d.settings[0].options[1].stability = Some(meta(V10, V11, Some(V11))), "option y stability: certified 1.1 is after");
        broken(
            |d| {
                d.settings[0].stability = meta(V10, V10, Some(V10));
                d.settings[0].options[1].stability = Some(meta(V09, V10, None));
            },
            "option y stability: created 0.9 is older than its setting's created 1.0",
        );
    }

    #[test]
    fn the_default_choice_is_never_unstable() {
        broken(|d| d.settings[0].options[0].stability = Some(meta(V09, V10, None)), "default choice x is unstable");
        broken(|d| d.settings[1].options[0].stability = Some(meta(V09, V10, Some(V09))), "default choice false is unstable");
        let mut ok: UiData = fixture_data();
        ok.settings[0].options[1].stability = Some(meta(V09, V10, None));
        ok.settings[0].options[0].stability = Some(meta(V09, V10, Some(V10)));
        ok.settings[0].stability = meta(V09, V10, None);
        assert_eq!(ui_problems(&fixture_schema(), &ok, V10), Vec::<String>::new());
    }

    #[test]
    fn every_setting_and_option_key_matches_the_schema_one_to_one() {
        broken(|d| drop(d.settings.remove(1)), "setting t has no ui_settings entry");
        broken(|d| d.settings.push(row("zz", &[])), "ui setting zz is not a setting in the schema");
        broken(|d| d.settings.push(row("a", &["x", "y"])), "ui setting a is listed more than once");
        broken(|d| drop(d.settings[0].options.remove(1)), "ui setting a is missing the option y");
        broken(|d| d.settings[0].options.push(ui_opt("q")), "ui setting a has the unknown option q");
        broken(|d| d.settings[0].options.push(ui_opt("x")), "option x is listed more than once");
        broken(|d| drop(d.settings[1].options.remove(0)), "ui setting t is missing the option false");
        broken(|d| d.settings[1].options.push(ui_opt("maybe")), "ui setting t has the unknown option maybe");
    }

    #[test]
    fn a_retired_setting_id_needs_no_ui_entry_and_may_not_have_one() {
        let mut sch: Schema = fixture_schema();
        sch.settings.push(Setting::toggle(3, "shop_deal_gear", "g", "Old", false).tip("t"));
        assert_eq!(ui_problems(&sch, &fixture_data(), V10), Vec::<String>::new());
        let mut d: UiData = fixture_data();
        d.settings.push(row("shop_deal_gear", &["false", "true"]));
        let p: Vec<String> = ui_problems(&sch, &d, V10);
        assert!(p.iter().any(|m| m.contains("ui setting shop_deal_gear is not a setting in the schema")), "{p:?}");
    }

    #[test]
    fn untested_and_experimental_text_is_rejected_everywhere() {
        broken(|d| d.settings[0].tip = "Fun. Untested in game.".to_string(), "ui setting a tip still says \"Untested in game.\"");
        broken(|d| d.settings[0].label = "Fun. Experimental.".to_string(), "ui setting a label still says \"Experimental.\"");
        broken(|d| d.settings[0].needs_text = Some("Experimental.".to_string()), "needs_text still says");
        broken(|d| d.settings[0].options[1].tip = "Experimental.".to_string(), "option y tip still says \"Experimental.\"");
        broken(|d| d.settings[0].options[1].label = "Y. Untested in game.".to_string(), "option y label still says");
        broken(|d| d.settings[0].view = Some(view("Pick one. Untested in game.")), "view tip still says \"Untested in game.\"");
        broken(
            |d| {
                let mut v: View = view("t");
                v.label = "Experimental.".to_string();
                d.settings[0].view = Some(v);
            },
            "view label still says",
        );
        broken(|d| d.stubs[0].tip = "Experimental.".to_string(), "stub \"Soon\" tip still says");
        broken(|d| d.pages[0].note = Some("Untested in game.".to_string()), "page p note still says");
        let mut ok: UiData = fixture_data();
        ok.settings[0].tip = "This is experimental and untested in game".to_string();
        ok.settings[0].view = Some(view("Pick one."));
        assert_eq!(ui_problems(&fixture_schema(), &ok, V10), Vec::<String>::new());
    }

    #[test]
    fn every_page_and_section_reference_resolves_so_nothing_is_unsorted() {
        broken(|d| d.settings[0].page = "nowhere".to_string(), "ui setting a names the missing page nowhere");
        broken(|d| d.settings[0].section = "nowhere".to_string(), "ui setting a names the missing section nowhere on page p");
        broken(|d| d.stubs[0].page = "nowhere".to_string(), "stub \"Soon\" names the missing page nowhere");
    }

    #[test]
    fn categories_and_score_presets_must_be_valid() {
        broken(|d| d.settings[0].category = "nope".to_string(), "ui setting a names the unknown category nope");
        broken(|d| d.categories.push(Category { id: "none".to_string(), label: "Again".to_string(), is_entropy: false }), "category none is listed more than once");
        broken(|d| d.score_presets.max_heat.push(("nope".to_string(), PresetValue::Bool(true))), "score preset max_heat names the unknown setting nope");
        broken(|d| d.score_presets.max_entropy.push(("a".to_string(), PresetValue::Str("z".to_string()))), "score preset max_entropy: setting a: \"z\" is not one of its choices");
        broken(|d| d.score_presets.max_heat.push(("t".to_string(), PresetValue::Int(3))), "score preset max_heat: setting t: expected a toggle value");
    }

    fn one(s: Vec<Setting>) -> Schema {
        Schema {
            version: 1,
            groups: vec![Group { id: "g".into(), label: "G".into(), tip: String::new() }],
            settings: s,
        }
    }

    fn ok_choice() -> Setting {
        Setting::choice(1, "a", "g", "A", "x").tip("t").opts(&[("x", "X"), ("y", "Y")])
    }

    #[test]
    fn clean_schema_has_no_problems() {
        let sch: Schema = one(vec![
            ok_choice(),
            Setting::number(2, "n", "g", "N", 3, 1, 5).tip("t").when("a", "y"),
            Setting::number(3, "m", "g", "M", 2, 1, 5).tip("t").max_by("n"),
        ]);
        assert_eq!(sch.problems(), Vec::<String>::new());
    }

    #[test]
    fn broken_schemas_are_reported() {
        let cases: Vec<(Vec<Setting>, &str)> = vec![
            (vec![ok_choice(), ok_choice()], "duplicated"),
            (vec![Setting::choice(1, "Bad", "g", "A", "x").tip("t").opts(&[("x", "X")])], "malformed"),
            (vec![Setting::choice(1, "a", "g", "A", "z").tip("t").opts(&[("x", "X")])], "default is invalid"),
            (vec![Setting::choice(1, "a", "nope", "A", "x").tip("t").opts(&[("x", "X")])], "missing group"),
            (vec![Setting::choice(1, "a", "g", "A", "x").opts(&[("x", "X")])], "no tooltip"),
            (vec![Setting::choice(1, "a", "g", "A", "x").tip("t")], "no choices"),
            (vec![ok_choice().when("later", "x"), Setting::toggle(2, "later", "g", "L", false).tip("t")], "missing or listed later"),
            (vec![ok_choice(), Setting::toggle(2, "t", "g", "T", false).tip("t").when("a", "nope")], "invalid value"),
            (vec![ok_choice(), Setting::number(2, "n", "g", "N", 9, 1, 5).tip("t")], "default is invalid"),
            (vec![Setting::number(1, "n", "g", "N", 1, 5, 1).tip("t")], "min above max"),
            (vec![ok_choice(), Setting::number(2, "n", "g", "N", 1, 0, 5).tip("t").max_by("zzz")], "max_by"),
            (vec![Setting::number(1, "n", "g", "N", 5, 0, 9).tip("t"), Setting::number(2, "m", "g", "M", 7, 0, 9).tip("t").max_by("n")], "exceeds"),
            (vec![Setting::list(1, "l", "g", "L", 0).tip("t")], "max_items"),
            (vec![Setting::choice(0, "a", "g", "A", "x").tip("t").opts(&[("x", "X")])], "num"),
            (vec![ok_choice().dep("a", Cond::Is(Value::s("x")))], "missing or listed later"),
        ];
        for (s, want) in cases {
            let p: Vec<String> = one(s).problems();
            assert!(p.iter().any(|m| m.contains(want)), "wanted {want:?} in {p:?}");
        }
    }

    #[test]
    fn value_checks() {
        let c: Setting = ok_choice();
        assert!(c.check(&Value::s("y")).is_ok());
        assert!(c.check(&Value::s("q")).is_err());
        assert!(c.check(&Value::Int(1)).is_err());
        let n: Setting = Setting::number(1, "n", "g", "N", 3, 1, 5);
        assert!(n.check(&Value::Int(5)).is_ok());
        assert!(n.check(&Value::Int(6)).is_err());
        assert!(n.check(&Value::Int(0)).is_err());
        let m: Setting = Setting::multi(1, "m", "g", "M").opts(&[("a", "A"), ("b", "B")]);
        assert!(m.check(&Value::set(&["a", "b"])).is_ok());
        assert!(m.check(&Value::set(&["c"])).is_err());
        let l: Setting = Setting::list(1, "l", "g", "L", 2);
        assert!(l.check(&Value::set(&["Deku Tree Compass Chest", "a_b"])).is_ok());
        assert!(l.check(&Value::set(&["a", "b", "c"])).is_err());
        assert!(l.check(&Value::set(&[""])).is_err());
        assert!(l.check(&Value::set(&["bad\"quote"])).is_err());
        assert!(l.check(&Value::set(&[" pad"])).is_err());
        assert!(l.check(&Value::Set(vec!["x".repeat(97)])).is_err());
        assert!(Setting::toggle(1, "t", "g", "T", false).check(&Value::s("true")).is_err());
    }

    #[test]
    fn id_rules() {
        assert!(id_ok("shuffle_chests"));
        assert!(!id_ok(""));
        assert!(!id_ok("9a"));
        assert!(!id_ok("a-b"));
        assert!(!id_ok("A"));
    }

    #[test]
    fn duplicate_choice_wire_codes_are_reported() {
        let collision: Setting = Setting::choice(1, "a", "g", "A", "x")
            .tip("t")
            .opt("x", "X", "")
            .wire_code(1)
            .opt("y", "Y", "");
        let p: Vec<String> = one(vec![collision]).problems();
        assert!(p.iter().any(|m| m.contains("wire code 1 is duplicated")), "{p:?}");
        let explicit_dup: Setting = Setting::choice(1, "a", "g", "A", "x")
            .tip("t")
            .opt("x", "X", "")
            .wire_code(2)
            .opt("y", "Y", "")
            .wire_code(2);
        let p2: Vec<String> = one(vec![explicit_dup]).problems();
        assert!(p2.iter().any(|m| m.contains("wire code 2 is duplicated")), "{p2:?}");
        let ok: Setting = Setting::choice(1, "a", "g", "A", "x")
            .tip("t")
            .opt("x", "X", "")
            .wire_code(1)
            .opt("y", "Y", "")
            .wire_code(0);
        assert_eq!(one(vec![ok]).problems(), Vec::<String>::new());
    }
}
