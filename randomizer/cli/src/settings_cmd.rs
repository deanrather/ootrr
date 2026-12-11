use std::path::Path as P;

use ootrr_core::entropy::{score, EntropyScore};
use ootrr_core::error::{Error, Res};
use ootrr_core::json::Json;
use ootrr_core::settings::export::schema_json;
use ootrr_core::settings::presets::{self, Preset};
use ootrr_core::settings::{Loaded, Settings, schema};

struct Opts {
    compact: bool,
    entropy: bool,
    presets: Option<String>,
    decode: Option<String>,
}

fn opts(a: &[String]) -> Res<Opts> {
    let mut o: Opts = Opts { compact: false, entropy: false, presets: None, decode: None };
    let mut i: usize = 0;
    while i < a.len() {
        match a[i].as_str() {
            "--compact" => o.compact = true,
            "--entropy" => o.entropy = true,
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
