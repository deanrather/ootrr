use std::path::Path as P;

use ootrr_core::entropy::{score, EntropyScore};
use ootrr_core::error::{Error, Res};
use ootrr_core::json::Json;
use ootrr_core::settings::export::schema_json;
use ootrr_core::settings::presets::{self, Preset};
use ootrr_core::settings::stability::{self as stab, Freshness, Minor, StabilityMeta as Meta};
use ootrr_core::settings::{Loaded, Schema, Settings, schema};

struct Opts {
    compact: bool,
    entropy: bool,
    stability: bool,
    strict: bool,
    presets: Option<String>,
    decode: Option<String>,
}

struct Report {
    text: String,
    recert: usize,
    preset_hits: usize,
}

fn stamps(sch: &Schema) -> Vec<(String, &Meta)> {
    let mut out: Vec<(String, &Meta)> = Vec::new();
    for s in &sch.settings {
        if let Some(m) = &s.stability {
            out.push((s.id.clone(), m));
        }
        for c in &s.choices {
            if let Some(m) = &c.stability {
                out.push((format!("{}={}", s.id, c.id), m));
            }
        }
    }
    out
}

fn summary(m: &Meta) -> String {
    let cert: String = m.certified.map_or_else(|| "never".to_string(), |c| c.to_string());
    let mut t: String = format!("created {}, updated {}, certified {cert}", m.created, m.updated);
    if !m.note.is_empty() {
        t.push_str(&format!(" ({})", m.note));
    }
    t
}

fn section(text: &mut String, title: &str, lines: &[String]) {
    text.push_str(&format!("{title} ({})\n", lines.len()));
    if lines.is_empty() {
        text.push_str("  none\n");
    }
    for l in lines {
        text.push_str(&format!("  {l}\n"));
    }
    text.push('\n');
}

fn pick(all: &[(String, &Meta)], keep: impl Fn(&Meta) -> bool) -> Vec<String> {
    all.iter().filter(|(_, m)| keep(*m)).map(|(id, m)| format!("{id}: {}", summary(m))).collect()
}

fn stability_report(sch: &Schema, ps: &[Preset], current: Minor) -> Report {
    let all: Vec<(String, &Meta)> = stamps(sch);
    let recert: Vec<String> = pick(&all, |m: &Meta| m.needs_recert());
    let never: Vec<String> = pick(&all, |m: &Meta| m.certified.is_none());
    let fresh: Vec<String> = pick(&all, |m: &Meta| m.freshness(current) == Freshness::New);
    let updated: Vec<String> = pick(&all, |m: &Meta| m.freshness(current) == Freshness::Updated);
    let mut hits: Vec<String> = Vec::new();
    for p in ps {
        for id in presets::experimental_ids(p, sch) {
            hits.push(format!("{}: {id}", p.id));
        }
    }
    let mut text: String = format!("Stability report for {current}\n\n");
    section(&mut text, "Re-certification queue", &recert);
    section(&mut text, "Never certified", &never);
    section(&mut text, "New in current minor", &fresh);
    section(&mut text, "Updated in current minor", &updated);
    section(&mut text, "Presets turning on an experimental setting or choice", &hits);
    Report { text, recert: recert.len(), preset_hits: hits.len() }
}

fn opts(a: &[String]) -> Res<Opts> {
    let mut o: Opts = Opts { compact: false, entropy: false, stability: false, strict: false, presets: None, decode: None };
    let mut i: usize = 0;
    while i < a.len() {
        match a[i].as_str() {
            "--compact" => o.compact = true,
            "--entropy" => o.entropy = true,
            "--stability" => o.stability = true,
            "--strict" => o.strict = true,
            "--presets" => {
                i += 1;
                o.presets = Some(a.get(i).ok_or(Error::Format("--presets needs a folder"))?.clone());
            }
            "--decode" => {
                i += 1;
                o.decode = Some(a.get(i).ok_or(Error::Format("--decode needs a settings string"))?.clone());
            }
            other => return Err(Error::Msg(format!("unknown option {other}"))),
        }
        i += 1;
    }
    if o.strict && !o.stability {
        return Err(Error::Format("--strict needs --stability"));
    }
    if o.stability && o.decode.is_some() {
        return Err(Error::Format("--stability cannot be used with --decode"));
    }
    Ok(o)
}

fn render(j: &Json, compact: bool) -> String {
    if compact { j.to_string() } else { j.pretty() }
}

pub fn run(a: &[String]) -> Res<()> {
    let o: Opts = opts(a)?;
    if let Some(t) = &o.decode {
        let l: Loaded = Settings::decode(t)?;
        let mut j: Json = Json::obj()
            .with("settings", l.settings.to_json())
            .with("warnings", Json::strs(l.warnings.iter().map(|s| s.as_str())));
        if o.entropy {
            j.put("entropy", score(&l.settings).to_json());
        }
        println!("{}", render(&j, o.compact));
        return Ok(());
    }
    let ps: Vec<Preset> = match &o.presets {
        Some(d) => presets::load_dir(P::new(d))?,
        None => presets::builtin()?,
    };
    if o.stability {
        let r: Report = stability_report(schema(), &ps, stab::target_minor());
        print!("{}", r.text);
        if o.strict && (r.recert > 0 || r.preset_hits > 0) {
            return Err(Error::Msg(format!(
                "stability check failed: {} stamps need re-certification and {} preset values turn on an experimental setting or choice",
                r.recert, r.preset_hits
            )));
        }
        return Ok(());
    }
    let mut out: Json = schema_json(schema(), &ps);
    if o.entropy {
        let base: Settings = Settings::default();
        let mut pe: Vec<(String, Json)> = Vec::with_capacity(ps.len());
        for p in &ps {
            let applied: Settings = p.apply(&base)?;
            let es: EntropyScore = score(&applied);
            pe.push((p.id.clone(), es.summary_json()));
        }
        out.put("preset_entropy", Json::Obj(pe));
    }
    println!("{}", render(&out, o.compact));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ootrr_core::settings::Setting;
    use ootrr_core::settings::model::Group;

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn options_parse() {
        let o: Opts = opts(&v(&["--compact", "--entropy", "--presets", "x"])).unwrap();
        assert!(o.compact);
        assert!(o.entropy);
        assert_eq!(o.presets.as_deref(), Some("x"));
        assert!(opts(&v(&["--presets"])).is_err());
        assert!(opts(&v(&["--decode"])).is_err());
        assert!(opts(&v(&["--wat"])).is_err());
        let s: Opts = opts(&v(&["--stability", "--strict"])).unwrap();
        assert!(s.stability && s.strict);
        assert!(opts(&v(&["--strict"])).is_err());
        assert!(opts(&v(&["--stability", "--decode", "x"])).is_err());
    }

    fn stamp(created: Minor, updated: Minor, certified: Option<Minor>) -> Option<Meta> {
        Some(Meta { created, updated, certified, note: String::new() })
    }

    fn report_schema() -> Schema {
        let (v09, v10): (Minor, Minor) = (Minor::new(0, 9), Minor::new(1, 0));
        let mut recert: Setting = Setting::toggle(1, "recert", "g", "R", false);
        recert.stability = stamp(v09, v10, Some(v09));
        let mut never: Setting = Setting::toggle(2, "never", "g", "N", false);
        never.stability = stamp(v09, v09, None);
        let mut fresh: Setting = Setting::toggle(3, "fresh", "g", "F", false);
        fresh.stability = stamp(v10, v10, Some(v10));
        let mut plain: Setting = Setting::choice(4, "plain", "g", "P", "a").opt("a", "A", "").opt("b", "B", "");
        plain.stability = stamp(v09, v09, Some(v09));
        plain.choices[1].stability = stamp(v09, v10, Some(v10));
        Schema { version: 1, groups: vec![Group { id: "g".to_string(), label: "G".to_string(), tip: String::new() }], settings: vec![recert, never, fresh, plain] }
    }

    fn lines_under<'a>(text: &'a str, title: &str) -> Vec<&'a str> {
        text.lines().skip_while(|l| !l.starts_with(title)).skip(1).take_while(|l| !l.is_empty()).map(str::trim).collect()
    }

    #[test]
    fn the_stability_report_sorts_stamps_into_its_four_lists() {
        let r: Report = stability_report(&report_schema(), &[], Minor::new(1, 0));
        assert_eq!(r.recert, 1);
        assert_eq!(r.preset_hits, 0);
        assert!(r.text.starts_with("Stability report for 1.0\n"), "{}", r.text);
        assert_eq!(lines_under(&r.text, "Re-certification queue (1)"), vec!["recert: created 0.9, updated 1.0, certified 0.9"]);
        assert_eq!(lines_under(&r.text, "Never certified (1)"), vec!["never: created 0.9, updated 0.9, certified never"]);
        assert_eq!(lines_under(&r.text, "New in current minor (1)"), vec!["fresh: created 1.0, updated 1.0, certified 1.0"]);
        assert_eq!(
            lines_under(&r.text, "Updated in current minor (2)"),
            vec!["recert: created 0.9, updated 1.0, certified 0.9", "plain=b: created 0.9, updated 1.0, certified 1.0"]
        );
        assert_eq!(lines_under(&r.text, "Presets turning on an experimental setting or choice (0)"), vec!["none"]);
        let later: Report = stability_report(&report_schema(), &[], Minor::new(1, 1));
        assert_eq!(lines_under(&later.text, "New in current minor (0)"), vec!["none"]);
        assert_eq!(lines_under(&later.text, "Updated in current minor (0)"), vec!["none"]);
    }

    #[test]
    fn the_stability_report_lists_presets_that_turn_on_experimental_settings() {
        let ps: Vec<Preset> = presets::builtin().unwrap();
        let r: Report = stability_report(schema(), &ps, stab::target_minor());
        let want: usize = ps.iter().map(|p| presets::experimental_ids(p, schema()).len()).sum();
        assert_eq!(r.preset_hits, want);
        assert_eq!(lines_under(&r.text, "Presets turning on an experimental setting or choice").len(), want.max(1));
        assert!(run(&v(&["--stability"])).is_ok());
    }

    #[test]
    fn decode_and_dump_run() {
        let t: String = Settings::default().encode().unwrap();
        assert!(run(&v(&["--decode", &t, "--compact", "--entropy"])).is_ok());
        assert!(run(&v(&["--decode", "garbage"])).is_err());
        assert!(run(&v(&["--compact", "--entropy"])).is_ok());
    }

    #[test]
    fn a_presets_folder_with_an_old_checkbox_value_dumps() {
        let d: std::path::PathBuf = std::env::temp_dir().join(format!("ootrr_dump_old_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let text: &str = r#"{"id":"old","name":"Old","tip":"t","settings":{"enemy_randomizer":true}}"#;
        std::fs::write(d.join("old.json"), text).unwrap();
        let dir: String = d.to_string_lossy().into_owned();
        let r: Res<()> = run(&v(&["--compact", "--presets", &dir]));
        let _ = std::fs::remove_dir_all(&d);
        assert!(r.is_ok(), "{r:?}");
    }
}
