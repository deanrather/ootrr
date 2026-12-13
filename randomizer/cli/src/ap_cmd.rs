use std::path::Path as P;

use ootrr_core::ap::{self, mailbox::Record, markers, saved};
use ootrr_core::error::{Error, Res};
use ootrr_core::json::Json;
use ootrr_core::romfs::Romfs;
use ootrr_core::settings::presets;
use ootrr_core::settings::Settings;
use ootrr_core::slice::data::Data;
use ootrr_core::staging::{commit, Committed, Out};
use ootrr_mem::game::Game;
use ootrr_mem::gdm;

pub const TEST_SEED: &str = "aptest";

pub fn test_mod(a: &[String]) -> Res<()> {
    let root: &str = a.first().map(|s| s.as_str()).ok_or(Error::Format("missing romfs_root"))?;
    let load: &str = a.get(1).map(|s| s.as_str()).ok_or(Error::Format("missing load_dir"))?;
    let name: &str = a.get(2).map(|s| s.as_str()).ok_or(Error::Format("missing mod_name"))?;
    let actors: &[String] = a.get(3..).unwrap_or(&[]);
    if actors.is_empty() {
        return Err(Error::Format("give at least one item actor, for example Item_Arrow_Fire"));
    }
    let recs: Vec<Record> = actors.iter().enumerate().map(|(i, x)| Record::new(&format!("{:012x}", i + 1), x)).collect::<Res<_>>()?;
    let mut rf: Romfs = Romfs::open(P::new(root))?;
    let mut outs: Vec<Out> = Vec::new();
    ap::stage(&mut rf, &mut outs, P::new(root), TEST_SEED, &recs, &[], &[], ootrr_core::bombchu_bag::Bag::One, &[])?;
    let c: Committed = commit(&mut rf, P::new(load), name, &outs, None)?;
    print!("{}", c.report);
    println!("seed flag {} (set when a new game reaches Kokiri Forest)", markers::seed_flag(TEST_SEED));
    println!("goal flag {} (set after Ganon, before the ending)", markers::goal_flag(TEST_SEED));
    for r in &recs {
        println!("{}: ootrr ap-flag {} on   gives it, then {} turns true", r.item, r.recv(), r.got());
    }
    Ok(())
}

pub fn flag(a: &[String]) -> Res<()> {
    let name: &str = a.first().map(|s| s.as_str()).ok_or(Error::Format("missing flag name"))?;
    let g: Game = Game::attach()?;
    let h: u32 = saved::hash(name);
    match a.get(1).map(|s| s.as_str()) {
        None => println!("{name} = {}", gdm::get_bool(&g, h)?),
        Some(v @ ("on" | "off")) => {
            let was: bool = gdm::set_bool(&g, h, v == "on")?;
            println!("{name}: {was} -> {}", v == "on");
        }
        Some(x) => return Err(Error::Msg(format!("the value must be on or off, not {x}"))),
    }
    Ok(())
}

fn after<'a>(a: &'a [String], flag: &str) -> Option<&'a str> {
    a.iter().position(|x| x == flag).and_then(|i| a.get(i + 1)).map(|s| s.as_str())
}

fn write_new(path: &P, text: &str) -> Res<()> {
    let tmp = path.with_extension("part");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

fn export_one(a: &[String]) -> Res<()> {
    let usage = Error::Format("ap-export --settings <settings string or @file> --out <file> [--seed <seed>] [--probes <file>] [--world]");
    let text: &str = a.first().map(|s| s.as_str()).ok_or(usage)?;
    // A long settings string does not fit on a Windows command line: "@file" reads it from a file.
    let held: String = match text.strip_prefix('@') {
        Some(file) => std::fs::read_to_string(file)?,
        None => text.to_string(),
    };
    let text: &str = held.trim();
    let out: &P = P::new(after(a, "--out").ok_or(Error::Format("ap-export --settings needs --out <file>"))?);
    let seed: &str = after(a, "--seed").unwrap_or(ap::export::SEED);
    let probes: Option<&P> = after(a, "--probes").map(P::new);
    let s: Settings = Settings::decode(text)?.settings;
    let d: Data = Data::load()?;
    let (b, c) = ap::export::export_with(&d, &s, "custom", seed, if probes.is_some() { 40 } else { 0 })?;
    if let Some(p) = probes {
        write_new(p, &c.to_string())?;
    }
    if a.iter().any(|x| x == "--world") {
        write_new(out, &format!("  ootrr_world: \"{}\"
", ap::pack::world_text(&b)))?;
    } else {
        write_new(out, &b.to_string())?;
    }
    println!("custom: {} shuffled", b.get("free").and_then(|v| v.as_arr()).map(|v| v.len()).unwrap_or(0));
    Ok(())
}

fn export_rolls(a: &[String]) -> Res<()> {
    let usage = || Error::Format("ap-export --roll <count> <folder>");
    let n: usize = a.first().and_then(|s| s.parse().ok()).ok_or_else(usage)?;
    let out: &P = P::new(a.get(1).ok_or_else(usage)?);
    std::fs::create_dir_all(out)?;
    let d: Data = Data::load()?;
    let ps = presets::builtin()?;
    let mut rng = ootrr_core::rng::Rng::from_text("ootrr archipelago rolls");
    let mut index: Vec<Json> = Vec::new();
    let mut k: usize = 0;
    while index.len() < n && k < n * 8 {
        let base: Settings = ps[k % ps.len()].apply(&Settings::default())?;
        k += 1;
        let Some(s) = ap::export::roll(&mut rng, &base, 12) else { continue };
        let id: String = format!("roll_{}", index.len());
        let seed: String = format!("roll{k}");
        match ap::export::export_with(&d, &s, &id, &seed, 40) {
            Ok((b, c)) => {
                std::fs::write(out.join(format!("{id}.json")), b.to_string())?;
                std::fs::write(out.join(format!("{id}.probes.json")), c.to_string())?;
                println!("{id} (from {}): {} shuffled", ps[(k - 1) % ps.len()].id, b.get("free").and_then(|v| v.as_arr()).map(|v| v.len()).unwrap_or(0));
                index.push(Json::obj().with("id", Json::Str(id)).with("settings", Json::Str(s.encode()?)).with("seed", Json::Str(seed)));
            }
            Err(e) => println!("roll {k}: skipped, {e}"),
        }
    }
    std::fs::write(out.join("rolls.json"), Json::Arr(index).to_string())?;
    Ok(())
}

pub fn export(a: &[String]) -> Res<()> {
    match a.first().map(|s| s.as_str()) {
        Some("--settings") => return export_one(&a[1..]),
        Some("--roll") => return export_rolls(&a[1..]),
        _ => {}
    }
    let out: &P = P::new(a.first().map(|s| s.as_str()).ok_or(Error::Format("missing out folder"))?);
    let probes: Option<&P> = match (a.get(1).map(|s| s.as_str()), a.get(2)) {
        (Some("--probes"), Some(dir)) => Some(P::new(dir)),
        (None, _) => None,
        _ => return Err(Error::Format("ap-export <out> [--probes <folder>]")),
    };
    std::fs::create_dir_all(out)?;
    if let Some(p) = probes {
        std::fs::create_dir_all(p)?;
    }
    let d: Data = Data::load()?;
    let mut index: Vec<Json> = Vec::new();
    for p in presets::builtin()? {
        let s: Settings = p.apply(&Settings::default())?;
        match ap::export::export_with(&d, &s, &p.id, ap::export::SEED, if probes.is_some() { 40 } else { 0 }) {
            Ok((b, c)) => {
                if let Some(dir) = probes {
                    std::fs::write(dir.join(format!("{}.probes.json", p.id)), c.to_string())?;
                }
                let text: String = b.to_string();
                std::fs::write(out.join(format!("{}.json", p.id)), &text)?;
                println!("{}: {} bytes, {} shuffled", p.id, text.len(), b.get("free").and_then(|v| v.as_arr()).map(|v| v.len()).unwrap_or(0));
                index.push(Json::obj().with("id", Json::Str(p.id.clone())).with("name", Json::Str(p.name.clone())).with("tip", Json::Str(p.tip.clone())));
            }
            Err(e) => println!("{}: skipped, {e}", p.id),
        }
    }
    std::fs::write(out.join("presets.json"), Json::Arr(index).to_string())?;
    std::fs::write(out.join("names.json"), ap::export::names(&d)?.to_string())?;
    Ok(())
}

pub fn build(a: &[String]) -> Res<()> {
    let mut rest: Vec<String> = Vec::new();
    let mut host: ootrr_core::modpack::Host = ootrr_core::modpack::Host::Longshot;
    let mut i: usize = 0;
    while i < a.len() {
        if a[i] == "--host" {
            let v: &str = a.get(i + 1).map(|s| s.as_str()).ok_or(Error::Format("missing host after --host"))?;
            host = ootrr_core::modpack::Host::parse(v).ok_or(Error::Format("--host is eden, hookshot, longshot or nx2navi"))?;
            i += 2;
            continue;
        }
        rest.push(a[i].clone());
        i += 1;
    }
    let path: &str = rest.first().map(|s| s.as_str()).ok_or(Error::Format("ap-build <patch.apootrr> <romfs_root> <load_dir> [mod_name] [--host longshot]"))?;
    let romfs: &P = P::new(rest.get(1).map(|s| s.as_str()).ok_or(Error::Format("missing romfs_root"))?);
    let load: &P = P::new(rest.get(2).map(|s| s.as_str()).ok_or(Error::Format("missing load_dir"))?);
    let p: ap::patch::Patch = ap::build::read_file(&std::fs::read(path)?)?;
    let name: String = rest.get(3).cloned().unwrap_or_else(|| ap::build::default_name(&p.slot));
    let (b, _) = ap::build::build(&p, romfs, load, &name, host)?;
    ootrr_core::heat::hud::apply_bntx_for_patch(&b.root, romfs, &p.settings, &p.seed)?;
    print!("{}", b.report);
    println!("mod written to {}", b.root.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf as PB;

    fn write_patch_file(d: &Data, dir: &P, name: &str, s: &Settings, seed: &str) -> PB {
        let g: ootrr_core::slice::generate::Generated = ootrr_core::slice::generate::generate_data(d, s, seed, &ootrr_core::slice::GenOpts::default()).unwrap();
        let places: Vec<(String, Json)> = g.seed_file.placements.into_iter().map(|(k, v)| (k, Json::Str(v))).collect();
        let raw: String = Json::obj()
            .with("format", Json::Str("ootrr-ap-patch".to_string()))
            .with("version", Json::Int(1))
            .with("game", Json::Str("OOTRR".to_string()))
            .with("preset", Json::Str("custom".to_string()))
            .with("settings", Json::Str(s.encode().unwrap()))
            .with("seed", Json::Str(seed.to_string()))
            .with("seed_name", Json::Str("1".to_string()))
            .with("player", Json::Int(1))
            .with("slot", Json::Str("Link".to_string()))
            .with("seed_key", Json::Str("0123456789ab".to_string()))
            .with("placements", Json::Obj(places))
            .with("foreign", Json::obj())
            .with("remote", Json::Arr(Vec::new()))
            .with("start", Json::Arr(Vec::new()))
            .with("location_ids", Json::obj())
            .to_string();
        let p: PB = dir.join(name);
        std::fs::write(&p, raw).unwrap();
        p
    }

    #[test]
    fn ap_build_refuses_invalid_patch_without_writing_mod() {
        let root: PB = std::env::temp_dir().join(format!("ootrr_ap_cmd_heat_unit_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let load: PB = root.join("load");
        std::fs::create_dir_all(&load).unwrap();
        let bad: PB = root.join("bad.apootrr");
        std::fs::write(
            &bad,
            r#"{"format":"ootrr-ap-patch","version":1,"game":"OOTRR","preset":"default","settings":"x","seed":"archipelago","seed_name":"1","player":1,"slot":"Link","seed_key":"0123456789ab","placements":{},"foreign":{},"remote":[],"start":[],"location_ids":{}}"#,
        )
        .unwrap();
        let args: Vec<String> = vec![bad.display().to_string(), "nonexistent_romfs".to_string(), load.display().to_string(), "bad_mod".to_string()];
        assert!(build(&args).is_err());
        assert_eq!(std::fs::read_dir(&load).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn ap_build_heat_hud_real_romfs_writes_bntx_only_when_hud() {
        use ootrr_core::heat::hud as heat_hud;
        use ootrr_core::settings::Value;
        use ootrr_core::start_age;

        let romfs: PB = match std::env::var_os("OOTRR_ROMFS") {
            Some(v) => PB::from(v),
            None => {
                eprintln!("skipped: no RomFS dump (set OOTRR_ROMFS)");
                return;
            }
        };
        if !romfs.join("Pack/ZsDic.pack.zs").is_file() {
            eprintln!("skipped: no RomFS dump at {} (set OOTRR_ROMFS)", romfs.display());
            return;
        }
        let root: PB = std::env::temp_dir().join(format!("ootrr_ap_cmd_heat_real_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let load: PB = root.join("load");
        let direct_dir: PB = root.join("direct");
        std::fs::create_dir_all(&load).unwrap();
        std::fs::create_dir_all(&direct_dir).unwrap();

        let d: Data = Data::load().unwrap();
        let romfs_s: String = romfs.display().to_string();
        let load_s: String = load.display().to_string();

        let off_patch: PB = write_patch_file(&d, &root, "off.apootrr", &Settings::default(), "cli_real_off");
        build(&[off_patch.display().to_string(), romfs_s.clone(), load_s.clone(), "off_mod".to_string()]).unwrap();
        assert!(!load.join("off_mod").join("romfs").join(heat_hud::BNTX_PATH).exists());

        let mut hud_s: Settings = Settings::default();
        hud_s.set(ootrr_core::heat::SETTING, Value::s("hud")).unwrap();
        hud_s.set("damage_taken", Value::s("one_hit")).unwrap();
        hud_s.set(start_age::SETTING, Value::s("random")).unwrap();
        let hud_enc: String = hud_s.encode().unwrap();
        let hud_patch: PB = write_patch_file(&d, &root, "hud.apootrr", &hud_s, "cli_real_hud");
        build(&[hud_patch.display().to_string(), romfs_s, load_s, "hud_mod".to_string()]).unwrap();

        let hud_out: PB = load.join("hud_mod").join("romfs").join(heat_hud::BNTX_PATH);
        assert!(hud_out.is_file());
        heat_hud::apply_bntx_for_patch(&direct_dir, &romfs, &hud_enc, "cli_real_hud").unwrap();
        let ref_out: PB = direct_dir.join("romfs").join(heat_hud::BNTX_PATH);
        assert_eq!(std::fs::read(&hud_out).unwrap(), std::fs::read(&ref_out).unwrap());
        let _ = std::fs::remove_dir_all(&root);
    }
}
