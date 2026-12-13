use ootrr_core::TITLE_ID;
use ootrr_core::colors;
use ootrr_core::json::Json;
use ootrr_core::settings::export::schema_json;
use ootrr_core::settings::presets::{self, Preset};
use ootrr_core::settings::stability as stab;
use ootrr_core::settings::{Setting, Settings, Value};
use ootrr_core::slice::support::plan;
use ootrr_core::settings::schema;

use crate::error::Hr;
use crate::state::Shared;

pub fn info(sh: &Shared) -> Json {
    let os: &str = if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    };
    Json::obj()
        .with("name", "ootrr".into())
        .with("version", env!("CARGO_PKG_VERSION").into())
        .with("channel", stab::channel().as_str().into())
        .with("os", os.into())
        .with("sep", std::path::MAIN_SEPARATOR.to_string().into())
        .with("lan", sh.guard.lan.into())
        // False in the browser build: no folders of this computer, no programs to start.
        .with("desktop", (!cfg!(target_os = "wasi")).into())
        .with("update_check", sh.updates.into())
        .with("dev", crate::dev::on().into())
        .with("title_id", TITLE_ID.into())
        .with("color_parts", color_parts())
}

/// The parts the Cosmetics page offers a colour for, in page order.
pub fn color_parts() -> Json {
    Json::Arr(
        colors::ITEMS
            .iter()
            .map(|i| {
                let j: Json = Json::obj().with("id", i.id.into()).with("label", i.label.into()).with("group", i.group.into());
                match i.parent {
                    Some(p) => j.with("parent", p.into()),
                    None => j,
                }
            })
            .collect(),
    )
}

fn gaps(p: &Preset) -> Vec<String> {
    let s: Settings = match p.apply(&Settings::default()) {
        Ok(s) => s,
        Err(e) => return vec![e.to_string()],
    };
    match plan(&s) {
        Ok(_) => Vec::new(),
        Err(e) => e.to_string().lines().skip(1).map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect(),
    }
}

fn unstable(st: &Setting, v: Option<&Value>) -> bool {
    if st.stability.as_ref().is_some_and(|m| !m.is_stable()) {
        return true;
    }
    let picked = |id: &str| -> bool { st.choices.iter().any(|c| c.id == id && c.stability.as_ref().is_some_and(|m| !m.is_stable())) };
    match v {
        Some(Value::Str(id)) => picked(id),
        Some(Value::Set(ids)) => ids.iter().any(|id| picked(id)),
        _ => false,
    }
}

fn experimental(p: &Preset) -> Vec<String> {
    let base: Settings = Settings::default();
    let s: Settings = match p.apply(&base) {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };
    schema().settings.iter().filter(|st| s.get(&st.id) != base.get(&st.id) && unstable(st, s.get(&st.id))).map(|st| st.id.clone()).collect()
}

fn with_support(p: &Preset) -> Json {
    let g: Vec<String> = gaps(p);
    let x: Vec<String> = experimental(p);
    p.to_json()
        .with("supported", g.is_empty().into())
        .with("unsupported", Json::Arr(g.iter().map(|x| x.as_str().into()).collect()))
        .with("experimental", Json::Arr(x.iter().map(|id| id.as_str().into()).collect()))
}

pub fn schema_reply() -> Hr<Json> {
    let ps: Vec<Preset> = presets::builtin()?;
    let mut j: Json = schema_json(schema(), &ps);
    j.put("presets", Json::Arr(ps.iter().map(with_support).collect()));
    Ok(j)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guard::Guard;

    #[test]
    fn info_has_the_basics_and_no_token() {
        let sh: Shared = Shared::new(Guard { port: 1, token: "tok123".into(), lan: false }, true);
        let j: Json = info(&sh);
        assert_eq!(j.get("lan").and_then(|x| x.as_bool()), Some(false));
        assert!(j.get("version").is_some());
        assert!(!j.to_string().contains("tok123"));
        let parts: &[Json] = j.get("color_parts").and_then(|x| x.as_arr()).unwrap();
        assert_eq!(parts.len(), colors::ITEMS.len());
        assert!(parts.iter().any(|p| p.get("id").and_then(|x| x.as_str()) == Some("kokiri_belt") && p.get("group").and_then(|x| x.as_str()) == Some("Kokiri tunic")));
        let ch: Option<&str> = j.get("channel").and_then(|x| x.as_str());
        assert_eq!(ch, Some(stab::channel().as_str()));
        assert!(ch == Some("nightly") || ch == Some("stable"));
    }

    #[test]
    fn every_preset_lists_its_experimental_settings() {
        let j: Json = schema_reply().unwrap();
        let ps: &[Json] = j.get("presets").and_then(|x| x.as_arr()).unwrap();
        for p in ps {
            let xs: &[Json] = p.get("experimental").and_then(|x| x.as_arr()).unwrap();
            for x in xs {
                let id: &str = x.as_str().unwrap();
                assert!(schema().get(id).is_some(), "{id}");
            }
        }
        let d: &Json = ps.iter().find(|p| p.get("id").and_then(|x| x.as_str()) == Some("default")).unwrap();
        assert_eq!(d.get("experimental").and_then(|x| x.as_arr()).map(|a| a.len()), Some(0));
    }

    #[test]
    fn a_setting_is_experimental_when_it_or_its_picked_choice_is_unstable() {
        let v10: stab::Minor = stab::Minor::new(1, 0);
        let shaky: stab::StabilityMeta = stab::StabilityMeta { created: v10, updated: v10, certified: None, note: String::new() };
        let sound: stab::StabilityMeta = stab::StabilityMeta { created: v10, updated: v10, certified: Some(v10), note: String::new() };
        let mut s: Setting = Setting::choice(9999, "stamp_test", "g", "Stamp", "a").opt("a", "A", "").opt("b", "B", "").opt("c", "C", "");
        assert!(!unstable(&s, Some(&Value::s("b"))));
        s.choices[1].stability = Some(shaky.clone());
        s.choices[2].stability = Some(sound.clone());
        assert!(unstable(&s, Some(&Value::s("b"))));
        assert!(!unstable(&s, Some(&Value::s("c"))));
        assert!(!unstable(&s, Some(&Value::s("a"))));
        assert!(unstable(&s, Some(&Value::set(&["a", "b"]))));
        assert!(!unstable(&s, Some(&Value::set(&["a", "c"]))));
        assert!(!unstable(&s, None));
        s.stability = Some(sound);
        assert!(!unstable(&s, Some(&Value::s("c"))));
        s.stability = Some(shaky);
        assert!(unstable(&s, Some(&Value::s("a"))));
        assert!(unstable(&s, Some(&Value::Bool(true))));
    }

    #[test]
    fn schema_reply_matches_the_core_dump() {
        let j: Json = schema_reply().unwrap();
        assert_eq!(j.get("string_prefix").and_then(|x| x.as_str()), Some("OOTRR1-"));
        assert!(j.get("settings").and_then(|x| x.as_arr()).map(|a| a.len()).unwrap_or(0) >= 30);
        assert!(j.get("groups").is_some() && j.get("presets").is_some());
    }

    #[test]
    fn every_preset_says_whether_the_build_supports_it() {
        let j: Json = schema_reply().unwrap();
        let ps: &[Json] = j.get("presets").and_then(|x| x.as_arr()).unwrap();
        for p in ps {
            let ok: bool = p.get("supported").and_then(|x| x.as_bool()).unwrap();
            let n: usize = p.get("unsupported").and_then(|x| x.as_arr()).map(|a| a.len()).unwrap();
            assert_eq!(ok, n == 0);
        }
        let d: &Json = ps.iter().find(|p| p.get("id").and_then(|x| x.as_str()) == Some("default")).unwrap();
        assert_eq!(d.get("supported").and_then(|x| x.as_bool()), Some(true));
    }
}
