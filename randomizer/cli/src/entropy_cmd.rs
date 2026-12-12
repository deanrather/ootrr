use ootrr_core::entropy::{score, CategoryScore, EntropyScore, Factor};
use ootrr_core::error::{Error, Res};
use ootrr_core::settings::presets::{builtin, Preset};
use ootrr_core::settings::{Settings, Value};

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
            s if s.starts_with('-') => return Err(Error::Msg(format!("unknown option {s}"))),
            s => {
                if target.is_some() {
                    return Err(Error::Format("expected a single preset or settings string"));
                }
                target = Some(s.to_string());
            }
        }
    }
    Ok(Opts {
        target: target.ok_or(Error::Format("missing preset, vanilla, or settings string"))?,
        json,
        compact,
    })
}

fn vanilla_settings() -> Res<Settings> {
    let mut s: Settings = Settings::default();
    s.set("shuffle_chests", Value::s("off"))?;
    s.set("shuffle_rewards", Value::s("off"))?;
    s.set("shuffle_boss_hearts", Value::Bool(false))?;
    s.set("shuffle_smallkeys", Value::s("vanilla"))?;
    s.set("shuffle_bosskeys", Value::s("vanilla"))?;
    s.set("shuffle_ganon_bosskey", Value::s("vanilla"))?;
    s.set("shuffle_mapcompass", Value::s("vanilla"))?;
    s.finish()
}

pub(crate) fn resolve_settings(spec: &str) -> Res<Settings> {
    if spec == "vanilla" {
        return vanilla_settings();
    }
    let presets: Vec<Preset> = builtin()?;
    if let Some(p) = presets.iter().find(|p: &&Preset| p.id == spec) {
        return p.apply(&Settings::default());
    }
    Ok(Settings::decode(spec)?.settings)
}

fn format_text(es: &EntropyScore) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push(format!("Entropy Score: {} ({})", es.total, es.tier));
    for c in &es.categories {
        let cat: &CategoryScore = c;
        lines.push(format!("  {:18} {:>3}", cat.label, cat.points));
    }
    if !es.factors.is_empty() {
        lines.push("Factors:".to_string());
        for f in &es.factors {
            let fac: &Factor = f;
            lines.push(format!("  [{:<10}] {:34} {:+4}", fac.category.id(), fac.label, fac.points));
        }
    }
    if !es.unsupported.is_empty() {
        lines.push(format!("Unsupported: {}", es.unsupported.join(", ")));
    }
    lines.join("\n")
}

pub fn run(a: &[String]) -> Res<()> {
    let o: Opts = parse_opts(a)?;
    let s: Settings = resolve_settings(&o.target)?;
    let es: EntropyScore = score(&s);
    if o.json {
        let rendered: String = if o.compact {
            es.to_json().to_string()
        } else {
            es.to_json().pretty()
        };
        println!("{rendered}");
    } else {
        println!("{}", format_text(&es));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s: &&str| s.to_string()).collect()
    }

    #[test]
    fn resolves_presets_vanilla_and_encoded_strings() {
        let van: EntropyScore = score(&resolve_settings("vanilla").unwrap());
        let def: EntropyScore = score(&resolve_settings("default").unwrap());
        assert_eq!(van.total, 0);
        assert_eq!(def.total, 0);
        assert_eq!(def.tier, "Default");
        let enc: String = Settings::default().encode().unwrap();
        let dec: EntropyScore = score(&resolve_settings(&enc).unwrap());
        assert_eq!(dec, def);
        assert!(run(&v(&["keysanity", "--compact"])).is_ok());
        assert!(run(&v(&["default"])).is_ok());
        assert!(run(&v(&[])).is_err());
        assert!(run(&v(&["unknown_preset_or_garbage"])).is_err());
    }
}
