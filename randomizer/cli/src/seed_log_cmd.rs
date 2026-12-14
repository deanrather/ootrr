use std::path::PathBuf as PB;

use ootrr_core::error::{Error, Res};
use ootrr_core::json::Json;
use ootrr_web::seed_log;

const SHOWN: usize = 20;

fn line(dir: &PB, e: &Json) -> String {
    let s = |k: &str| e.get(k).and_then(|x| x.as_str()).unwrap_or("");
    let what: String = match e.get("ok").and_then(|x| x.as_bool()) {
        Some(true) if e.get("race").and_then(|x| x.as_bool()) == Some(true) => "race".to_string(),
        Some(true) => "made".to_string(),
        _ => format!("failed: {}", s("error")),
    };
    let mut out: String = format!("{}  {}  seed {:?}  {}\n  settings {}\n", s("time"), s("app_version"), s("seed"), what, s("settings_string"));
    for k in ["seed_file", "spoiler_file"] {
        if let Some(f) = e.get(k).and_then(|x| x.as_str()) {
            out.push_str(&format!("  {} {}\n", if k == "seed_file" { "seed file" } else { "spoiler  " }, dir.join(f).display()));
        }
    }
    out.push_str(&format!("  record    {}\n", dir.join(format!("{}.json", s("id"))).display()));
    out
}

pub fn run(a: &[String]) -> Res<()> {
    let mut q: Option<&str> = None;
    let mut all: bool = false;
    for x in a {
        match x.as_str() {
            "--all" => all = true,
            o if o.starts_with("--") => return Err(Error::Msg(format!("unknown option {o}"))),
            t if q.is_none() => q = Some(t),
            _ => return Err(Error::Format("seed-log takes one search text")),
        }
    }
    let dir: PB = seed_log::default_dir().ok_or(Error::Format("there is no app data folder, set OOTRR_DATA_DIR"))?;
    println!("Seed log: {}", dir.display());
    let found: Vec<Json> = seed_log::list(&dir).into_iter().filter(|e| q.is_none_or(|t| seed_log::matches(e, t))).collect();
    if found.is_empty() {
        println!("No logged seeds{}.", q.map_or(String::new(), |t| format!(" match {t:?}")));
        return Ok(());
    }
    let n: usize = if all { found.len() } else { found.len().min(SHOWN) };
    for e in &found[..n] {
        print!("\n{}", line(&dir, e));
    }
    if n < found.len() {
        println!("\n{} older runs not shown, add --all to list them.", found.len() - n);
    }
    Ok(())
}
