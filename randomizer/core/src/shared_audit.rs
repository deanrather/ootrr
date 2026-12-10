use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::Duration;

use crate::byml::{Byml, Node};
use crate::difficulty::tests::{built, split_paths, Split};
use crate::modpack::Host;
use crate::romfs::Romfs;
use crate::settings::{self, Kind, Setting, Settings, Value};
use crate::slice::data::Data;
use crate::slice::generate::{generate_data, GenOpts, Generated};

fn pick(s: &Setting, v: usize) -> Option<Value> {
    match s.kind {
        Kind::Toggle => Some(Value::Bool(true)),
        Kind::Choice => {
            let other: Vec<&str> = s.choices.iter().map(|c| c.id.as_str()).filter(|c| Value::s(c) != s.default).collect();
            if other.is_empty() {
                return None;
            }
            let at: usize = match v {
                1 => other.len() - 1,
                2 => 0,
                _ => 1 % other.len(),
            };
            Some(Value::s(other[at]))
        }
        Kind::Number => {
            let mid: i64 = s.min + (s.max - s.min) / 2 / s.step.max(1) * s.step.max(1);
            Some(Value::Int(match v {
                1 => s.max,
                2 => mid,
                _ => if Value::Int(s.min) == s.default { s.max } else { s.min },
            }))
        }
        Kind::Multi => {
            let all: Vec<String> = s.choices.iter().enumerate().filter(|(i, _)| v != 3 || i % 2 == 0).map(|(_, c)| c.id.clone()).collect();
            Some(Value::Set(all))
        }
        Kind::List => None,
    }
}

fn roll(d: &Data, s: &Settings, seed: &str) -> Result<Generated, String> {
    let f: Settings = s.clone().finish().map_err(|e| e.to_string())?;
    let o: GenOpts = GenOpts { extras: true, limit: Some(Duration::from_secs(20)), tries: 20, ..GenOpts::default() };
    generate_data(d, &f, seed, &o).map_err(|e| e.to_string())
}

fn wanted(v: usize) -> Vec<(String, Value)> {
    let off: String = std::env::var("OOTRR_AUDIT_OFF").unwrap_or_default();
    let off: BTreeSet<&str> = off.split(',').filter(|x| !x.is_empty()).collect();
    let stable: bool = std::env::var_os("OOTRR_AUDIT_STABLE").is_some();
    settings::schema().settings.iter().filter(|s| !s.legacy && !off.contains(s.id.as_str()) && !(stable && shaky(s))).filter_map(|s| pick(s, v).map(|x| (s.id.clone(), x))).collect()
}

fn shaky(s: &Setting) -> bool {
    let text: String = format!("{} {}", s.label, s.tip).to_lowercase();
    ["experimental", "not working", "wip", "debug", "for checking", "testing"].iter().any(|w| text.contains(w)) || s.group == "debug"
}

fn tries(s: &Setting) -> Vec<Value> {
    match s.kind {
        Kind::Toggle => vec![Value::Bool(true)],
        Kind::Choice => s.choices.iter().rev().map(|c| Value::s(&c.id)).filter(|x| *x != s.default).collect(),
        Kind::Number => vec![Value::Int(s.max), Value::Int(s.min + (s.max - s.min) / 2), Value::Int(s.min)],
        Kind::Multi => {
            let all: Vec<String> = s.choices.iter().map(|c| c.id.clone()).filter(|c| c != "zeldas_letter").collect();
            vec![Value::Set(all.clone()), Value::Set(all.into_iter().step_by(2).collect())]
        }
        Kind::List => Vec::new(),
    }
}

fn gaps(d: &Data, only: &str, seed: &str, log: &mut Vec<String>) -> (Settings, Generated) {
    let mut s: Settings = Settings::default();
    let mut g: Generated = roll(d, &s, seed).expect("the default settings generate");
    let mut held: Vec<(String, Value)> = Vec::new();
    for id in only.split(',').filter(|x| !x.is_empty()) {
        let Some(def) = settings::schema().get(id) else {
            log.push(format!("gap {id}: no such setting"));
            continue;
        };
        let mut why: String = "already the default or no value to try".to_string();
        for x in tries(def) {
            let mut c: Settings = s.clone();
            if c.set(id, x.clone()).is_err() {
                continue;
            }
            let f: Settings = match c.clone().finish() {
                Ok(f) => f,
                Err(e) => {
                    why = e.to_string();
                    continue;
                }
            };
            if f.get(id) != Some(&x) || held.iter().any(|(k, v)| f.get(k) != Some(v)) {
                why = "switched off by another setting".to_string();
                continue;
            }
            match roll(d, &c, seed) {
                Ok(next) => {
                    eprintln!("step: gap {id} on as {x:?}");
                    s = c;
                    g = next;
                    held.push((id.to_string(), x));
                    why = String::new();
                    break;
                }
                Err(e) => why = e,
            }
        }
        if !why.is_empty() {
            eprintln!("step: gap {id} left off");
            log.push(format!("gap {id} left off: {}", why.replace('\n', " ")));
        }
    }
    log.push(format!("gap settings on: {}", held.iter().map(|(k, v)| format!("{k}={v:?}")).collect::<Vec<String>>().join(", ")));
    (s, g)
}

fn configure(d: &Data, v: usize, seed: &str, log: &mut Vec<String>) -> (Settings, Generated) {
    let want: Vec<(String, Value)> = if v == 0 { Vec::new() } else { wanted(v) };
    let mut all: Settings = Settings::default();
    for (id, x) in &want {
        if let Err(e) = all.set(id, x.clone()) {
            log.push(format!("refused value {id}: {e}"));
        }
    }
    eprintln!("step: generate with all {} values at once", want.len());
    match roll(d, &all, seed) {
        Ok(g) => return (all, g),
        Err(e) => log.push(format!("all at once did not generate: {e}")),
    }
    let mut s: Settings = Settings::default();
    let mut g: Generated = roll(d, &s, seed).expect("the default settings generate");
    let mut todo: Vec<&[(String, Value)]> = want.chunks(36).rev().collect();
    while let Some(part) = todo.pop() {
        let mut c: Settings = s.clone();
        for (id, x) in part {
            let _ = c.set(id, x.clone());
        }
        let at: std::time::Instant = std::time::Instant::now();
        let r: Result<Generated, String> = roll(d, &c, seed);
        eprintln!("step: {} from {}: {} in {} s, {} groups left", part.len(), part[0].0, if r.is_ok() { "in" } else { "out" }, at.elapsed().as_secs(), todo.len());
        match r {
            Ok(next) => {
                s = c;
                g = next;
            }
            Err(e) if part.len() == 1 => log.push(format!("left off {}={:?}: {e}", part[0].0, part[0].1)),
            Err(_) => {
                let (a, b) = part.split_at(part.len() / 2);
                todo.push(b);
                todo.push(a);
            }
        }
    }
    (s, g)
}

fn actor(pack: &str) -> &str {
    pack.trim_start_matches("Pack/Actor/").trim_end_matches(".pack.zs")
}

fn together(rf: &mut Romfs, top: &std::path::Path, found: &[Split]) -> Vec<Vec<String>> {
    let mut hits: Vec<Vec<String>> = found.iter().map(|_| Vec::new()).collect();
    let files: Vec<String> = rf.list("Banc").unwrap().into_iter().filter(|f| f.ends_with(".bcett.byml.zs")).collect();
    eprintln!("step: read {} map files", files.len());
    for f in &files {
        let z: Vec<u8> = match std::fs::read(f.split('/').fold(top.to_path_buf(), |a, s| a.join(s))) {
            Ok(z) => z,
            Err(_) => rf.read(f).unwrap(),
        };
        let y: Byml = Byml::parse(&rf.zs.decompress(&z).unwrap()).unwrap();
        let Some(list) = y.root.get("Actors").and_then(|x| x.as_arr()) else { continue };
        let names: BTreeSet<String> = list.iter().filter_map(|a: &Node| a.get("Gyaml").and_then(|x| x.as_str()).map(|x| x.to_string())).collect();
        for (i, x) in found.iter().enumerate() {
            let mut seen: BTreeMap<usize, Vec<String>> = BTreeMap::new();
            for (g, packs) in x.copies.iter().enumerate() {
                for p in packs.iter().filter(|p| names.contains(actor(p))) {
                    seen.entry(g).or_default().push(actor(p).to_string());
                }
            }
            if seen.len() > 1 {
                let line: Vec<String> = seen.iter().map(|(g, a)| format!("copy {g}: {}", a.join(" "))).collect();
                hits[i].push(format!("{f} | {}", line.join(" | ")));
            }
        }
    }
    hits
}

#[test]
#[ignore]
fn a_shared_pack_audit() {
    let root: PathBuf = PathBuf::from(std::env::var_os("OOTRR_ROMFS").expect("set OOTRR_ROMFS"));
    let v: usize = std::env::var("OOTRR_AUDIT_VARIANT").expect("set OOTRR_AUDIT_VARIANT 0 to 3").parse().unwrap();
    let target: PathBuf = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target");
    let report: PathBuf = target.join(format!("shared_audit_{v}.txt"));
    let load: PathBuf = target.join(format!("shared_audit_mods_{v}"));
    let seed: String = format!("shared audit {v}");
    let d: Data = Data::load().unwrap();
    let mut log: Vec<String> = Vec::new();
    let (s, g): (Settings, Generated) = match std::env::var("OOTRR_AUDIT_ONLY") {
        Ok(only) => gaps(&d, &only, &seed, &mut log),
        Err(_) => configure(&d, v, &seed, &mut log),
    };
    let on: Settings = s.finish().unwrap();
    let base: Settings = Settings::default();
    let changed: Vec<String> = settings::schema().settings.iter().filter(|x| on.get(&x.id) != base.get(&x.id)).map(|x| format!("{}={:?}", x.id, on.get(&x.id).unwrap())).collect();
    let unmet: Vec<String> = if v == 0 { Vec::new() } else { wanted(v).into_iter().filter(|(id, x)| on.get(id) != Some(x)).map(|(id, _)| id).collect() };
    log.push(format!("{} settings differ from default: {}", changed.len(), changed.join(", ")));
    log.push(format!("{} wanted values not in force: {}", unmet.len(), unmet.join(", ")));
    std::fs::write(&report, log.join("\n")).unwrap();
    eprintln!("step: build the mod");
    let _ = std::fs::remove_dir_all(&load);
    let b: crate::slice::edit::Built = match crate::slice::edit::build_for(&g.seed_file, &root, &load, "ootrr-audit", Host::Longshot) {
        Ok(b) => b,
        Err(e) => {
            log.push(format!("BUILD FAILED: {e}"));
            std::fs::write(&report, log.join("\n")).unwrap();
            panic!("build failed: {e}");
        }
    };
    eprintln!("step: compare every pack");
    let mut rf: Romfs = Romfs::open(&root).unwrap();
    let (have, new) = built(&b.root);
    let found: Vec<Split> = split_paths(&mut rf, &*have, &new);
    let hits: Vec<Vec<String>> = together(&mut rf, &b.root.join("romfs"), &found);
    log.push(format!("SPLITS {}", found.len()));
    for (x, h) in found.iter().zip(&hits) {
        log.push(format!("split {} | holders {} | changed {} | maps with two copies {}", x.path, x.packs.len(), x.changed.len(), h.len()));
        for (i, c) in x.copies.iter().enumerate() {
            log.push(format!("    copy {i} ({}): {}", c.len(), c.iter().map(|p| actor(p)).collect::<Vec<&str>>().join(" ")));
        }
        for line in h.iter().take(8) {
            log.push(format!("    map {line}"));
        }
    }
    std::fs::write(&report, log.join("\n")).unwrap();
    eprintln!("step: done, {} splits", found.len());
}
