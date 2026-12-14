use std::fs;
use std::io;
use std::path::{Path as P, PathBuf as PB};
use std::time::{SystemTime, UNIX_EPOCH};

use ootrr_core::json::{self, Json};

use crate::datadir;

pub const DIR: &str = "seed-log";
pub const KEEP: usize = 100;
const MAX_INDEX: usize = 1024 * 1024;

pub struct Run {
    pub at: SystemTime,
    pub seed: String,
    pub settings_string: String,
    pub settings: Json,
    pub plando: Json,
    pub race: bool,
    pub spoiler: bool,
}

pub struct Made<'a> {
    pub seed_text: &'a str,
    pub checksum: &'a str,
    pub generator: &'a str,
    pub spoiler: Option<&'a str>,
}

pub fn dir_in(base: &P) -> PB {
    base.join("ootrr").join(DIR)
}

pub fn default_dir() -> Option<PB> {
    datadir::base().map(|b| dir_in(&b))
}

fn civil(days: i64) -> (i64, u32, u32) {
    let z: i64 = days + 719_468;
    let era: i64 = z.div_euclid(146_097);
    let doe: i64 = z - era * 146_097;
    let yoe: i64 = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy: i64 = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp: i64 = (5 * doy + 2) / 153;
    let d: u32 = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m: u32 = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

fn parts(t: SystemTime) -> (i64, u32, u32, u64, u64, u64, u32) {
    let d: std::time::Duration = t.duration_since(UNIX_EPOCH).unwrap_or_default();
    let s: u64 = d.as_secs();
    let (y, mo, day): (i64, u32, u32) = civil((s / 86_400) as i64);
    (y, mo, day, s % 86_400 / 3600, s % 3600 / 60, s % 60, d.subsec_millis())
}

pub fn time_text(t: SystemTime) -> String {
    let (y, mo, d, h, mi, s, _) = parts(t);
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}Z")
}

fn stamp(t: SystemTime) -> String {
    let (y, mo, d, h, mi, s, ms) = parts(t);
    format!("{y:04}{mo:02}{d:02}-{h:02}{mi:02}{s:02}-{ms:03}")
}

fn free_id(dir: &P, base: &str) -> String {
    let mut id: String = base.to_string();
    let mut n: usize = 2;
    while dir.join(format!("{id}.json")).exists() {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

pub fn keep(dir: &P, r: &Run, got: Result<&Made, &str>) -> io::Result<String> {
    fs::create_dir_all(dir)?;
    let id: String = free_id(dir, &format!("{}-{}", stamp(r.at), crate::api_generate::slug(&r.seed)));
    let mut out: Json = Json::obj()
        .with("id", id.as_str().into())
        .with("time", time_text(r.at).into())
        .with("ok", got.is_ok().into())
        .with("seed", r.seed.as_str().into())
        .with("settings_string", r.settings_string.as_str().into())
        .with("plando", r.plando.clone())
        .with("race", r.race.into())
        .with("spoiler_requested", r.spoiler.into())
        .with("app_version", env!("CARGO_PKG_VERSION").into());
    match got {
        Ok(m) => {
            let sf: String = format!("{id}.ootrr");
            fs::write(dir.join(&sf), m.seed_text)?;
            out.put("generator", m.generator.into());
            out.put("checksum", m.checksum.into());
            out.put("seed_file", sf.into());
            match m.spoiler {
                Some(t) => {
                    let sp: String = format!("{id}.spoiler.txt");
                    fs::write(dir.join(&sp), t)?;
                    out.put("spoiler_file", sp.into());
                }
                None => out.put("spoiler_file", Json::Null),
            }
        }
        Err(e) => out.put("error", e.into()),
    }
    out.put("settings", r.settings.clone());
    fs::write(dir.join(format!("{id}.json")), out.pretty())?;
    prune(dir, KEEP)?;
    Ok(id)
}

fn ids(dir: &P) -> io::Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for e in fs::read_dir(dir)?.flatten() {
        let n: String = e.file_name().to_string_lossy().into_owned();
        if let Some(id) = n.strip_suffix(".json") {
            out.push(id.to_string());
        }
    }
    out.sort();
    Ok(out)
}

pub fn prune(dir: &P, keep: usize) -> io::Result<()> {
    let all: Vec<String> = ids(dir)?;
    let n: usize = all.len().saturating_sub(keep);
    for id in &all[..n] {
        for ext in ["json", "ootrr", "spoiler.txt"] {
            let p: PB = dir.join(format!("{id}.{ext}"));
            if p.is_file() {
                fs::remove_file(&p)?;
            }
        }
    }
    Ok(())
}

pub fn list(dir: &P) -> Vec<Json> {
    let mut all: Vec<String> = ids(dir).unwrap_or_default();
    all.reverse();
    all.iter()
        .filter_map(|id| {
            let p: PB = dir.join(format!("{id}.json"));
            let small: bool = fs::metadata(&p).is_ok_and(|m| (m.len() as usize) <= MAX_INDEX);
            if !small {
                return None;
            }
            fs::read_to_string(&p).ok().and_then(|t| json::parse(&t).ok())
        })
        .collect()
}

pub fn matches(e: &Json, q: &str) -> bool {
    let q: String = q.to_lowercase();
    ["id", "seed", "checksum", "settings_string"].iter().any(|k| e.get(k).and_then(|x| x.as_str()).is_some_and(|v| v.to_lowercase().contains(&q)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn tmp(name: &str) -> PB {
        let d: PB = std::env::temp_dir().join(format!("ootrr-seed-log-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    fn run(seed: &str, secs: u64) -> Run {
        Run {
            at: UNIX_EPOCH + Duration::from_millis(secs * 1000 + 42),
            seed: seed.to_string(),
            settings_string: "OOTRR1-abc".to_string(),
            settings: Json::obj().with("bridge", "open".into()),
            plando: Json::Arr(Vec::new()),
            race: false,
            spoiler: true,
        }
    }

    #[test]
    fn times_read_as_utc() {
        assert_eq!(time_text(UNIX_EPOCH), "1970-01-01T00:00:00Z");
        assert_eq!(time_text(UNIX_EPOCH + Duration::from_secs(1_797_276_601)), "2026-12-14T19:30:01Z");
        assert_eq!(time_text(UNIX_EPOCH + Duration::from_secs(951_782_400)), "2000-02-29T00:00:00Z");
        assert_eq!(stamp(UNIX_EPOCH + Duration::from_millis(1_797_276_601_007)), "20261214-193001-007");
    }

    #[test]
    fn a_made_seed_keeps_its_file_spoiler_and_record() {
        let d: PB = tmp("made");
        let m: Made = Made { seed_text: "{\"seed\":\"x\"}\n", checksum: "c0ffee", generator: "ootrr-core 9.9.9", spoiler: Some("spoiler body") };
        let id: String = keep(&d, &run("Lizalfos run", 1_797_276_601), Ok(&m)).unwrap();
        assert_eq!(id, "20261214-193001-042-Lizalfos-run");
        assert_eq!(fs::read_to_string(d.join(format!("{id}.ootrr"))).unwrap(), m.seed_text);
        assert_eq!(fs::read_to_string(d.join(format!("{id}.spoiler.txt"))).unwrap(), "spoiler body");
        let e: Vec<Json> = list(&d);
        assert_eq!(e.len(), 1);
        let r: &Json = &e[0];
        assert_eq!(r.get("ok").and_then(|x| x.as_bool()), Some(true));
        assert_eq!(r.get("seed").and_then(|x| x.as_str()), Some("Lizalfos run"));
        assert_eq!(r.get("time").and_then(|x| x.as_str()), Some("2026-12-14T19:30:01Z"));
        assert_eq!(r.get("checksum").and_then(|x| x.as_str()), Some("c0ffee"));
        assert_eq!(r.get("generator").and_then(|x| x.as_str()), Some("ootrr-core 9.9.9"));
        assert_eq!(r.get("app_version").and_then(|x| x.as_str()), Some(env!("CARGO_PKG_VERSION")));
        assert_eq!(r.get("settings_string").and_then(|x| x.as_str()), Some("OOTRR1-abc"));
        assert_eq!(r.get("settings").and_then(|x| x.get("bridge")).and_then(|x| x.as_str()), Some("open"));
        assert!(matches(r, "lizalfos") && matches(r, "C0FF") && !matches(r, "dodongo"));
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_failed_run_keeps_its_inputs_and_the_reason() {
        let d: PB = tmp("failed");
        let id: String = keep(&d, &run("x", 5), Err("no room for the items")).unwrap();
        let again: String = keep(&d, &run("x", 5), Err("again")).unwrap();
        assert_eq!(again, format!("{id}-2"));
        assert!(!d.join(format!("{id}.ootrr")).exists());
        let r: &Json = &list(&d)[1];
        assert_eq!(r.get("ok").and_then(|x| x.as_bool()), Some(false));
        assert_eq!(r.get("error").and_then(|x| x.as_str()), Some("no room for the items"));
        assert_eq!(r.get("settings_string").and_then(|x| x.as_str()), Some("OOTRR1-abc"));
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn only_the_newest_runs_are_kept_and_listed_first() {
        let d: PB = tmp("prune");
        let m: Made = Made { seed_text: "t", checksum: "c", generator: "g", spoiler: Some("s") };
        for i in 0..(KEEP as u64 + 3) {
            keep(&d, &run(&format!("s{i}"), 1000 + i), Ok(&m)).unwrap();
        }
        let e: Vec<Json> = list(&d);
        assert_eq!(e.len(), KEEP);
        assert_eq!(e[0].get("seed").and_then(|x| x.as_str()), Some(format!("s{}", KEEP + 2).as_str()));
        assert_eq!(e[KEEP - 1].get("seed").and_then(|x| x.as_str()), Some("s3"));
        assert_eq!(fs::read_dir(&d).unwrap().count(), KEEP * 3);
        fs::remove_dir_all(&d).unwrap();
    }
}
