use std::sync::OnceLock;

use super::model::{Schema, Value};
use super::stability::{Minor, StabilityMeta};
use crate::json::{self, Json};

pub const RAW_JSON: &str = include_str!("../../../../data/ui_settings.json");

static UI: OnceLock<UiData> = OnceLock::new();

type R<T> = Result<T, String>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    pub id: String,
    pub label: String,
    pub is_entropy: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub id: String,
    pub heading: String,
    pub label: String,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub id: String,
    pub label: String,
    pub heading: String,
    pub note: Option<String>,
    pub sections: Vec<Section>,
}

impl Page {
    pub fn section(&self, id: &str) -> Option<&Section> {
        self.sections.iter().find(|s| s.id == id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Plain,
    Each,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Knot {
    pub value: i64,
    pub entropy: i64,
    pub heat: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Delta {
    pub entropy: i64,
    pub heat: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewKind {
    Pick,
    Check,
    Steps,
    Number,
}

impl ViewKind {
    pub fn name(self) -> &'static str {
        match self {
            ViewKind::Pick => "pick",
            ViewKind::Check => "check",
            ViewKind::Steps => "steps",
            ViewKind::Number => "number",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewOpt {
    pub label: String,
    pub ours: String,
    pub live: bool,
    pub needs: String,
    pub also: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    pub kind: ViewKind,
    pub label: String,
    pub tip: String,
    pub note: Option<String>,
    pub min: Option<i64>,
    pub max: Option<i64>,
    pub live: Option<bool>,
    pub needs: Option<String>,
    pub opts: Vec<ViewOpt>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiOption {
    pub id: String,
    pub label: String,
    pub tip: String,
    pub hidden: bool,
    pub stability: Option<StabilityMeta>,
    pub entropy: i64,
    pub heat: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiSetting {
    pub id: String,
    pub page: String,
    pub section: String,
    pub order: i64,
    pub entry_kind: EntryKind,
    pub label: String,
    pub tip: String,
    pub needs_text: Option<String>,
    pub tag: Option<String>,
    pub group: Option<String>,
    pub hidden: bool,
    pub stability: StabilityMeta,
    pub category: String,
    pub knots: Option<Vec<Knot>>,
    pub per_item: Option<Delta>,
    pub view: Option<View>,
    pub options: Vec<UiOption>,
}

impl UiSetting {
    pub fn option(&self, id: &str) -> Option<&UiOption> {
        self.options.iter().find(|o| o.id == id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Widget {
    Check,
    Pick { choices: Vec<String>, value: i64 },
    Slider { min: i64, max: i64, value: i64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stub {
    pub page: String,
    pub section: String,
    pub order: i64,
    pub label: String,
    pub widget: Widget,
    pub tip: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresetValue {
    Str(String),
    Int(i64),
    Bool(bool),
}

impl PresetValue {
    pub fn value(&self) -> Value {
        match self {
            PresetValue::Str(s) => Value::Str(s.clone()),
            PresetValue::Int(n) => Value::Int(*n),
            PresetValue::Bool(b) => Value::Bool(*b),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScorePresets {
    pub max_heat: Vec<(String, PresetValue)>,
    pub max_entropy: Vec<(String, PresetValue)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UiData {
    pub version: i64,
    pub categories: Vec<Category>,
    pub pages: Vec<Page>,
    pub settings: Vec<UiSetting>,
    pub stubs: Vec<Stub>,
    pub score_presets: ScorePresets,
}

impl UiData {
    pub fn setting(&self, id: &str) -> Option<&UiSetting> {
        self.settings.iter().find(|s| s.id == id)
    }

    pub fn page(&self, id: &str) -> Option<&Page> {
        self.pages.iter().find(|p| p.id == id)
    }

    pub fn category(&self, id: &str) -> Option<&Category> {
        self.categories.iter().find(|c| c.id == id)
    }
}

pub fn ui_data() -> &'static UiData {
    UI.get_or_init(|| parse_ui_data(RAW_JSON).unwrap_or_default())
}

pub fn hydrate(sch: &mut Schema, ui: &UiData) {
    for s in sch.settings.iter_mut() {
        if let Some(u) = ui.setting(&s.id) {
            s.label = u.label.clone();
            s.tip = u.tip.clone();
            s.needs_text = u.needs_text.clone().unwrap_or_default();
            s.stability = Some(u.stability.clone());
            for c in s.choices.iter_mut() {
                if let Some(o) = u.option(&c.id) {
                    c.label = o.label.clone();
                    c.tip = o.tip.clone();
                    c.hidden = o.hidden;
                    c.stability = o.stability.clone();
                }
            }
        }
    }
}

fn field<'a>(j: &'a Json, k: &str, at: &str) -> R<&'a Json> {
    j.get(k).ok_or_else(|| format!("{at}: missing {k}"))
}

fn text(j: &Json, k: &str, at: &str) -> R<String> {
    field(j, k, at)?.as_str().map(str::to_string).ok_or_else(|| format!("{at}: {k} must be a string"))
}

fn maybe_text(j: &Json, k: &str, at: &str) -> R<Option<String>> {
    match j.get(k) {
        None | Some(Json::Null) => Ok(None),
        Some(Json::Str(s)) => Ok(Some(s.clone())),
        Some(_) => Err(format!("{at}: {k} must be a string or null")),
    }
}

fn int(j: &Json, k: &str, at: &str) -> R<i64> {
    field(j, k, at)?.as_i64().ok_or_else(|| format!("{at}: {k} must be an integer"))
}

fn maybe_int(j: &Json, k: &str, at: &str) -> R<Option<i64>> {
    match j.get(k) {
        None | Some(Json::Null) => Ok(None),
        Some(Json::Int(n)) => Ok(Some(*n)),
        Some(_) => Err(format!("{at}: {k} must be an integer")),
    }
}

fn flag(j: &Json, k: &str, at: &str) -> R<bool> {
    field(j, k, at)?.as_bool().ok_or_else(|| format!("{at}: {k} must be true or false"))
}

fn maybe_flag(j: &Json, k: &str, at: &str) -> R<Option<bool>> {
    match j.get(k) {
        None | Some(Json::Null) => Ok(None),
        Some(Json::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(format!("{at}: {k} must be true or false")),
    }
}

fn arr<'a>(j: &'a Json, k: &str, at: &str) -> R<&'a [Json]> {
    field(j, k, at)?.as_arr().ok_or_else(|| format!("{at}: {k} must be a list"))
}

fn obj<'a>(j: &'a Json, k: &str, at: &str) -> R<&'a [(String, Json)]> {
    field(j, k, at)?.as_obj().ok_or_else(|| format!("{at}: {k} must be an object"))
}

fn minor_of(s: &str, k: &str, at: &str) -> R<Minor> {
    Minor::parse(s).ok_or_else(|| format!("{at}: {k} {s:?} is not a major.minor version"))
}

fn read_stability(j: &Json, at: &str) -> R<StabilityMeta> {
    let created: Minor = minor_of(&text(j, "created", at)?, "created", at)?;
    let updated: Minor = minor_of(&text(j, "updated", at)?, "updated", at)?;
    let certified: Option<Minor> = match maybe_text(j, "certified", at)? {
        Some(s) => Some(minor_of(&s, "certified", at)?),
        None => None,
    };
    Ok(StabilityMeta { created, updated, certified, note: text(j, "note", at)? })
}

fn maybe_stability(j: &Json, k: &str, at: &str) -> R<Option<StabilityMeta>> {
    match j.get(k) {
        None | Some(Json::Null) => Ok(None),
        Some(v) => read_stability(v, &format!("{at}.{k}")).map(Some),
    }
}

fn read_category(j: &Json, at: &str) -> R<Category> {
    Ok(Category { id: text(j, "id", at)?, label: text(j, "label", at)?, is_entropy: flag(j, "is_entropy", at)? })
}

fn read_section(j: &Json, at: &str) -> R<Section> {
    Ok(Section { id: text(j, "id", at)?, heading: text(j, "heading", at)?, label: text(j, "label", at)?, note: maybe_text(j, "note", at)? })
}

fn read_page(j: &Json, at: &str) -> R<Page> {
    let mut sections: Vec<Section> = Vec::new();
    for (i, s) in arr(j, "sections", at)?.iter().enumerate() {
        sections.push(read_section(s, &format!("{at}.sections[{i}]"))?);
    }
    Ok(Page { id: text(j, "id", at)?, label: text(j, "label", at)?, heading: text(j, "heading", at)?, note: maybe_text(j, "note", at)?, sections })
}

fn read_view(j: &Json, at: &str) -> R<View> {
    let kind: ViewKind = match text(j, "kind", at)?.as_str() {
        "pick" => ViewKind::Pick,
        "check" => ViewKind::Check,
        "steps" => ViewKind::Steps,
        "number" => ViewKind::Number,
        other => return Err(format!("{at}: unknown view kind {other}")),
    };
    let mut opts: Vec<ViewOpt> = Vec::new();
    for (i, o) in arr(j, "opts", at)?.iter().enumerate() {
        let oat: String = format!("{at}.opts[{i}]");
        opts.push(ViewOpt { label: text(o, "label", &oat)?, ours: text(o, "ours", &oat)?, live: flag(o, "live", &oat)?, needs: text(o, "needs", &oat)?, also: text(o, "also", &oat)? });
    }
    let v: View = View {
        kind,
        label: text(j, "label", at)?,
        tip: text(j, "tip", at)?,
        note: maybe_text(j, "note", at)?,
        min: maybe_int(j, "min", at)?,
        max: maybe_int(j, "max", at)?,
        live: maybe_flag(j, "live", at)?,
        needs: maybe_text(j, "needs", at)?,
        opts,
    };
    let ranged: bool = matches!(kind, ViewKind::Steps | ViewKind::Number);
    if ranged && (v.min.is_none() || v.max.is_none()) {
        return Err(format!("{at}: a {} view needs min and max", kind.name()));
    }
    if kind == ViewKind::Number && (v.live.is_none() || v.needs.is_none()) {
        return Err(format!("{at}: a number view needs live and needs"));
    }
    Ok(v)
}

fn read_knots(j: &Json, at: &str) -> R<Option<Vec<Knot>>> {
    match j.get("knots") {
        None | Some(Json::Null) => Ok(None),
        Some(Json::Arr(a)) => {
            let mut out: Vec<Knot> = Vec::with_capacity(a.len());
            for (i, k) in a.iter().enumerate() {
                let kat: String = format!("{at}.knots[{i}]");
                out.push(Knot { value: int(k, "value", &kat)?, entropy: int(k, "entropy", &kat)?, heat: int(k, "heat", &kat)? });
            }
            Ok(Some(out))
        }
        Some(_) => Err(format!("{at}: knots must be a list or null")),
    }
}

fn read_delta(j: &Json, k: &str, at: &str) -> R<Option<Delta>> {
    match j.get(k) {
        None | Some(Json::Null) => Ok(None),
        Some(v) => {
            let dat: String = format!("{at}.{k}");
            Ok(Some(Delta { entropy: int(v, "entropy", &dat)?, heat: int(v, "heat", &dat)? }))
        }
    }
}

fn read_setting(id: &str, j: &Json) -> R<UiSetting> {
    let at: String = format!("settings.{id}");
    let entry_kind: EntryKind = match text(j, "entry_kind", &at)?.as_str() {
        "plain" => EntryKind::Plain,
        "each" => EntryKind::Each,
        other => return Err(format!("{at}: unknown entry_kind {other}")),
    };
    let view: Option<View> = match j.get("view") {
        None | Some(Json::Null) => None,
        Some(v) => Some(read_view(v, &format!("{at}.view"))?),
    };
    let mut options: Vec<UiOption> = Vec::new();
    for (k, o) in obj(j, "options", &at)? {
        let oat: String = format!("{at}.options.{k}");
        options.push(UiOption {
            id: k.clone(),
            label: text(o, "label", &oat)?,
            tip: text(o, "tip", &oat)?,
            hidden: flag(o, "hidden", &oat)?,
            stability: maybe_stability(o, "stability", &oat)?,
            entropy: int(o, "entropy", &oat)?,
            heat: int(o, "heat", &oat)?,
        });
    }
    Ok(UiSetting {
        id: id.to_string(),
        page: text(j, "page", &at)?,
        section: text(j, "section", &at)?,
        order: int(j, "order", &at)?,
        entry_kind,
        label: text(j, "label", &at)?,
        tip: text(j, "tip", &at)?,
        needs_text: maybe_text(j, "needs_text", &at)?,
        tag: maybe_text(j, "tag", &at)?,
        group: maybe_text(j, "group", &at)?,
        hidden: flag(j, "hidden", &at)?,
        stability: read_stability(field(j, "stability", &at)?, &format!("{at}.stability"))?,
        category: text(j, "category", &at)?,
        knots: read_knots(j, &at)?,
        per_item: read_delta(j, "per_item", &at)?,
        view,
        options,
    })
}

fn read_widget(j: &Json, at: &str) -> R<Widget> {
    match text(j, "type", at)?.as_str() {
        "check" => Ok(Widget::Check),
        "pick" => {
            let mut choices: Vec<String> = Vec::new();
            for (i, c) in arr(j, "choices", at)?.iter().enumerate() {
                choices.push(c.as_str().map(str::to_string).ok_or_else(|| format!("{at}.choices[{i}] must be a string"))?);
            }
            Ok(Widget::Pick { choices, value: int(j, "value", at)? })
        }
        "slider" => Ok(Widget::Slider { min: int(j, "min", at)?, max: int(j, "max", at)?, value: int(j, "value", at)? }),
        other => Err(format!("{at}: unknown widget type {other}")),
    }
}

fn read_stub(j: &Json, at: &str) -> R<Stub> {
    Ok(Stub {
        page: text(j, "page", at)?,
        section: text(j, "section", at)?,
        order: int(j, "order", at)?,
        label: text(j, "label", at)?,
        widget: read_widget(field(j, "widget", at)?, &format!("{at}.widget"))?,
        tip: text(j, "tip", at)?,
    })
}

fn read_presets(j: &Json, k: &str, at: &str) -> R<Vec<(String, PresetValue)>> {
    let mut out: Vec<(String, PresetValue)> = Vec::new();
    for (id, v) in obj(j, k, at)? {
        let pv: PresetValue = match v {
            Json::Str(s) => PresetValue::Str(s.clone()),
            Json::Int(n) => PresetValue::Int(*n),
            Json::Bool(b) => PresetValue::Bool(*b),
            other => return Err(format!("{at}.{k}.{id}: a preset value cannot be a json {}", other.kind())),
        };
        out.push((id.clone(), pv));
    }
    Ok(out)
}

pub fn parse_ui_data(raw: &str) -> Result<UiData, String> {
    let at: &str = "ui_settings";
    let root: Json = json::parse(raw).map_err(|e| format!("{at}: {e}"))?;
    let mut categories: Vec<Category> = Vec::new();
    for (i, c) in arr(&root, "categories", at)?.iter().enumerate() {
        categories.push(read_category(c, &format!("categories[{i}]"))?);
    }
    let mut pages: Vec<Page> = Vec::new();
    for (i, p) in arr(&root, "pages", at)?.iter().enumerate() {
        pages.push(read_page(p, &format!("pages[{i}]"))?);
    }
    let mut settings: Vec<UiSetting> = Vec::new();
    for (id, s) in obj(&root, "settings", at)? {
        settings.push(read_setting(id, s)?);
    }
    let mut stubs: Vec<Stub> = Vec::new();
    for (i, s) in arr(&root, "stubs", at)?.iter().enumerate() {
        stubs.push(read_stub(s, &format!("stubs[{i}]"))?);
    }
    let presets: &Json = field(&root, "score_presets", at)?;
    let score_presets: ScorePresets = ScorePresets { max_heat: read_presets(presets, "max_heat", "score_presets")?, max_entropy: read_presets(presets, "max_entropy", "score_presets")? };
    Ok(UiData { version: int(&root, "version", at)?, categories, pages, settings, stubs, score_presets })
}

#[cfg(test)]
mod tests {
    use super::super::{list, schema};
    use super::*;

    #[test]
    fn the_embedded_ui_settings_parse_cleanly() {
        let ui: UiData = parse_ui_data(RAW_JSON).unwrap();
        assert_eq!(ui.version, 1);
        assert!(!ui.categories.is_empty());
        assert!(!ui.pages.is_empty());
        assert!(ui.settings.len() > 100, "{}", ui.settings.len());
        assert!(!ui.score_presets.max_heat.is_empty());
        assert!(!ui.score_presets.max_entropy.is_empty());
        assert_eq!(&ui, ui_data());
    }

    #[test]
    fn every_schema_setting_has_a_ui_entry_on_a_known_page_and_section() {
        let ui: &UiData = ui_data();
        for s in &list::build().settings {
            let u: &UiSetting = ui.setting(&s.id).unwrap_or_else(|| panic!("{} has no ui_settings entry", s.id));
            let p: &Page = ui.page(&u.page).unwrap_or_else(|| panic!("{}: unknown page {}", s.id, u.page));
            assert!(p.section(&u.section).is_some(), "{}: unknown section {} on {}", s.id, u.section, u.page);
            assert!(ui.category(&u.category).is_some(), "{}: unknown category {}", s.id, u.category);
        }
        for st in &ui.stubs {
            let p: &Page = ui.page(&st.page).unwrap_or_else(|| panic!("{}: unknown page {}", st.label, st.page));
            assert!(p.section(&st.section).is_some(), "{}: unknown section {}", st.label, st.section);
        }
    }

    #[test]
    fn hydration_overlays_text_and_stability_from_the_ui_data() {
        let ui: &UiData = ui_data();
        for s in &schema().settings {
            let u: &UiSetting = ui.setting(&s.id).unwrap();
            assert_eq!(s.label, u.label, "{}", s.id);
            assert_eq!(s.tip, u.tip, "{}", s.id);
            assert_eq!(s.needs_text, u.needs_text.clone().unwrap_or_default(), "{}", s.id);
            assert_eq!(s.stability.as_ref(), Some(&u.stability), "{}", s.id);
            for c in &s.choices {
                if let Some(o) = u.option(&c.id) {
                    assert_eq!((c.label.as_str(), c.tip.as_str(), c.hidden), (o.label.as_str(), o.tip.as_str(), o.hidden), "{} {}", s.id, c.id);
                    assert_eq!(c.stability, o.stability, "{} {}", s.id, c.id);
                }
            }
        }
    }

    #[test]
    fn hydration_replaces_label_tip_and_choice_stability() {
        let mut sch: Schema = list::build();
        let mut ui: UiData = ui_data().clone();
        let meta: StabilityMeta = StabilityMeta { created: Minor::new(1, 0), updated: Minor::new(1, 0), certified: None, note: "n".to_string() };
        let target: &mut UiSetting = ui.settings.iter_mut().find(|u| u.id == "heart_pool").unwrap();
        target.label = "L".to_string();
        target.tip = "T".to_string();
        target.needs_text = Some("N".to_string());
        let opt: &mut UiOption = target.options.iter_mut().find(|o| o.id == "pieces").unwrap();
        opt.label = "P".to_string();
        opt.hidden = true;
        opt.stability = Some(meta.clone());
        hydrate(&mut sch, &ui);
        let s: &super::super::Setting = sch.get("heart_pool").unwrap();
        assert_eq!((s.label.as_str(), s.tip.as_str(), s.needs_text.as_str()), ("L", "T", "N"));
        let c: &super::super::model::Choice = s.choices.iter().find(|c| c.id == "pieces").unwrap();
        assert_eq!((c.label.as_str(), c.hidden, c.stability.as_ref()), ("P", true, Some(&meta)));
    }

    #[test]
    fn bad_ui_data_is_an_error_not_a_panic() {
        assert!(parse_ui_data("").is_err());
        assert!(parse_ui_data("{}").is_err());
        assert!(parse_ui_data("[]").is_err());
        let broken: String = RAW_JSON.replacen("\"created\": \"0.9\"", "\"created\": \"x\"", 1);
        assert!(parse_ui_data(&broken).unwrap_err().contains("created"));
    }
}
