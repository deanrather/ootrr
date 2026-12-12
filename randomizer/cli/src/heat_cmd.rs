use crate::entropy_cmd::resolve_settings;
use ootrr_core::error::{Error as E, Res};
use ootrr_core::heat::calc::{score, HeatScore};
use ootrr_core::heat::score::ScoreLine;
use ootrr_core::json::Json;
use ootrr_core::settings::Settings;

struct Opts {
    target: String,
    json: bool,
    compact: bool,
}

fn parse_opts(a: &[String]) -> Res<Opts> {
    let mut target: Option<String> = None;
    let mut json: bool = false;
    let mut compact: bool = false;
    for arg in a {
        match arg.as_str() {
            "--json" => json = true,
            "--compact" => {
                json = true;
                compact = true;
            }
            s if s.starts_with('-') => return Err(E::Msg(format!("unknown option {s}"))),
            s => {
                if target.is_some() {
                    return Err(E::Format("expected a single preset or settings string"));
                }
                target = Some(s.to_string());
            }
        }
    }
    Ok(Opts {
        target: target.ok_or(E::Format("missing preset, vanilla, or settings string"))?,
        json,
        compact,
    })
}

fn format_text(hs: &HeatScore) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push(format!("Heat Score: {} ({})", hs.total, hs.tier));
    for l in &hs.lines {
        let line: &ScoreLine = l;
        lines.push(format!("  {:28} {:>3}  ({})", line.label, line.points, line.id));
    }
    lines.join("\n")
}

fn render_json(hs: &HeatScore, compact: bool) -> String {
    let j: Json = hs.summary_json();
    if compact { j.to_string() } else { j.pretty() }
}

pub fn run(a: &[String]) -> Res<()> {
    let o: Opts = parse_opts(a)?;
    let s: Settings = resolve_settings(&o.target)?;
    let hs: HeatScore = score(&s)?;
    if o.json {
        println!("{}", render_json(&hs, o.compact));
    } else {
        println!("{}", format_text(&hs));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ootrr_core::settings::Value;

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s: &&str| s.to_string()).collect()
    }

    #[test]
    fn resolves_presets_vanilla_and_encoded_strings() {
        let van: HeatScore = score(&resolve_settings("vanilla").unwrap()).unwrap();
        let def: HeatScore = score(&resolve_settings("default").unwrap()).unwrap();
        assert_eq!(van.total, 0);
        assert_eq!(van.tier, "Vanilla");
        assert_eq!(def.total, 0);
        assert_eq!(def.tier, "Vanilla");

        let mut hot: Settings = Settings::default();
        hot.set("damage_taken", Value::s("one_hit")).unwrap();
        hot.set("no_heart_drops", Value::Bool(true)).unwrap();
        let enc: String = hot.encode().unwrap();
        let dec: HeatScore = score(&resolve_settings(&enc).unwrap()).unwrap();
        assert_eq!(dec.total, 15);
        assert_eq!(dec.tier, "Brutal");
        assert_eq!(dec.lines.len(), 2);

        let text: String = format_text(&dec);
        assert!(text.contains("Heat Score: 15 (Brutal)"));
        assert!(text.contains("Damage Link takes"));
        assert!(text.contains("No heart drops"));

        let compact: String = render_json(&dec, true);
        let parsed: Json = ootrr_core::json::parse(&compact).unwrap();
        assert_eq!(parsed.get("total").and_then(Json::as_i64), Some(15));
        assert_eq!(parsed.get("tier").and_then(Json::as_str), Some("Brutal"));
        assert_eq!(parsed.get("lines").and_then(Json::as_arr).map(|a| a.len()), Some(2));

        assert!(run(&v(&["keysanity", "--compact"])).is_ok());
        assert!(run(&v(&["default", "--json"])).is_ok());
        assert!(run(&v(&[&enc])).is_ok());
        assert!(run(&v(&[])).is_err());
        assert!(run(&v(&["default", "--bogus"])).is_err());
        assert!(run(&v(&["default", "vanilla"])).is_err());
        assert!(run(&v(&["unknown_preset_or_garbage"])).is_err());
    }
}
