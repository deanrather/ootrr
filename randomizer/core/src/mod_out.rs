
use std::fs;
use std::io::{BufWriter, Write};
use std::path::{Path as P, PathBuf as PB};

use crate::entropy;
use crate::error::{Error as E, Res};
use crate::heat::{self, longshot_hud as hud};
use crate::mod_merge::Merged;
use crate::modpack::Host;
use crate::rsizetable::crc32;
use crate::settings::seed::SeedFile;
use crate::settings::Settings;

pub const SEED_TOKEN: &str = "<seed>";
pub const DEFAULT_NAME: &str = "OOTRR-<seed>";
pub const MOD_TOML: &str = "mod.toml";
pub const OLD_MOD_JSON: &str = "mod.json";
pub const SEED_MARKS: [&str; 2] = ["Spoiler.txt", "Seed.ootrr"];
pub const SEED_DETAILS: &str = "OOTRR randomizer seed";
const NAME_MAX: usize = 64;

fn name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, ' ' | '_' | '-' | '!' | '.')
}

pub fn fill_name(name: &str, seed: &str) -> String {
    if !name.contains(SEED_TOKEN) {
        return name.to_string();
    }
    let s: String = seed.chars().map(|c| if name_char(c) { c } else { '-' }).collect();
    let s: String = if s.is_empty() { "seed".to_string() } else { s };
    let mut out: String = name.replace(SEED_TOKEN, &s);
    while out.contains("..") {
        out = out.replace("..", ".");
    }
    let out: String = out.chars().take(NAME_MAX).collect();
    out.trim().to_string()
}

pub fn mod_id(name: &str) -> String {
    let mut s: String = String::new();
    for c in name.chars() {
        let c: char = if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') { c.to_ascii_lowercase() } else { '-' };
        let sep = |x: char| matches!(x, '.' | '_' | '-');
        if sep(c) && s.ends_with(sep) {
            continue;
        }
        s.push(c);
    }
    let s: String = s.trim_matches(|c: char| !c.is_ascii_alphanumeric()).chars().take(64).collect();
    let s: &str = s.trim_end_matches(|c: char| !c.is_ascii_alphanumeric());
    format!("local/{}", if s.is_empty() { "seed" } else { s })
}

fn plain_version(v: &str) -> String {
    let core: &str = v.split(['-', '+']).next().unwrap_or(v);
    let parts: Vec<u32> = core.split('.').map(|n| n.parse::<u32>().unwrap_or(0).min(65535)).collect();
    format!("{}.{}.{}", parts.first().unwrap_or(&0), parts.get(1).unwrap_or(&0), parts.get(2).unwrap_or(&0))
}

fn fit(v: &str, max: usize) -> String {
    let mut o: String = String::new();
    for c in v.chars().filter(|c| !c.is_control()) {
        if o.len() + c.len_utf8() > max {
            break;
        }
        o.push(c);
    }
    if o.trim().is_empty() { "OOTRR seed".to_string() } else { o }
}

fn toml_str(v: &str) -> String {
    let mut o: String = String::from("\"");
    for c in v.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if c.is_control() => o.push_str(&format!("\\u{:04X}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

pub fn read_mod_id(root: &P) -> Option<String> {
    let t: String = fs::read_to_string(root.join(MOD_TOML)).ok()?;
    let v: &str = t.lines().find_map(|l| l.trim().strip_prefix("id").map(str::trim_start)?.strip_prefix('='))?.trim();
    Some(v.strip_prefix('"')?.strip_suffix('"')?.to_string())
}

pub fn is_seed_dir(dir: &P) -> bool {
    SEED_MARKS.iter().any(|m| dir.join(m).is_file()) || [MOD_TOML, OLD_MOD_JSON].iter().any(|m| fs::read_to_string(dir.join(m)).is_ok_and(|t| t.contains(SEED_DETAILS)))
}

pub fn write_mod_toml(root: &P, name: &str, seed: &SeedFile, merged: &Merged) -> Res<PB> {
    write_mod_toml_for(root, name, seed, merged, Host::Longshot)
}

pub fn write_mod_toml_for(root: &P, name: &str, seed: &SeedFile, merged: &Merged, host: Host) -> Res<PB> {
    let version: &str = env!("CARGO_PKG_VERSION");
    let mut details: String = format!(
        "{SEED_DETAILS} {}, built with OOTRR {version}. It loads last on Longshot 4.0 and newer, so its files win over your other mods. On an older Longshot, keep it at the bottom of the Mods list.",
        seed.seed
    );
    if !merged.mods.is_empty() {
        details.push_str(&format!(
            " Merged with {}: keep them on, and build the seed again if you add, remove, update or turn off any of them.",
            merged.mods.iter().map(|m| m.leaf()).collect::<Vec<_>>().join(", ")
        ));
    }
    let mut text: String = format!(
        "id = {}\nname = {}\nversion = {}\ndescription = {}\norder = \"last\"\n",
        toml_str(&mod_id(name)),
        toml_str(&fit(name, 128)),
        toml_str(&plain_version(version)),
        toml_str(&fit(&details, 1024))
    );
    let mut emit_hud: bool = false;
    if host == Host::Longshot {
        let settings: Settings = seed.settings()?.settings;
        let opts: heat::Opts = heat::Opts::read(&settings)?;
        if opts.is_on() {
            let h: u32 = heat::calc::score(&settings)?.total;
            let e: u32 = entropy::score(&settings).total;
            hud::emit(root, opts.mode, h, e)?;
            text.push_str(&format!(
                "api = {}\nruntime = {}\nentry = {}\n",
                toml_str(hud::API_VERSION),
                toml_str(hud::RUNTIME),
                toml_str(hud::ENTRY)
            ));
            emit_hud = true;
        }
    }
    let mut perms: Vec<&str> = Vec::new();
    let exefs: PB = root.join("exefs");
    if fs::read_dir(&exefs).is_ok_and(|mut d| d.next().is_none()) {
        fs::remove_dir(&exefs)?;
    } else if exefs.is_dir() {
        perms.push("exefs");
    }
    if emit_hud {
        for p in hud::PERMISSIONS {
            if !perms.contains(&p) {
                perms.push(p);
            }
        }
    }
    if !perms.is_empty() {
        let joined: String = perms.iter().map(|p| toml_str(p)).collect::<Vec<_>>().join(", ");
        text.push_str(&format!("permissions = [{joined}]\n"));
    }
    let at: PB = root.join(MOD_TOML);
    fs::write(&at, text)?;
    let old: PB = root.join(OLD_MOD_JSON);
    if old.is_file() {
        fs::remove_file(&old)?;
    }
    Ok(at)
}

fn walk(dir: &P, rel: &str, out: &mut Vec<(String, PB)>) -> Res<()> {
    let mut items: Vec<(String, PB)> = Vec::new();
    for e in fs::read_dir(dir)? {
        let e = e?;
        items.push((e.file_name().to_string_lossy().into_owned(), e.path()));
    }
    items.sort();
    for (n, p) in items {
        let r: String = if rel.is_empty() { n } else { format!("{rel}/{n}") };
        if p.is_dir() {
            walk(&p, &r, out)?;
        } else if p.is_file() {
            out.push((r, p));
        }
    }
    Ok(())
}

pub fn zip_dir(root: &P, top: &str, out: &P) -> Res<u64> {
    let mut files: Vec<(String, PB)> = Vec::new();
    walk(root, "", &mut files)?;
    let part: PB = out.with_extension("zip.part");
    let mut w: BufWriter<fs::File> = BufWriter::new(fs::File::create(&part)?);
    let mut central: Vec<u8> = Vec::new();
    let mut at: u64 = 0;
    let big = || E::Msg("zip: the mod is over 4 GB, too large for a zip without Zip64".to_string());
    for (rel, path) in &files {
        let name: String = format!("{top}/{rel}");
        let nb: &[u8] = name.as_bytes();
        let data: Vec<u8> = fs::read(path)?;
        let crc: u32 = crc32(&data);
        let size: u32 = u32::try_from(data.len()).map_err(|_| big())?;
        let off: u32 = u32::try_from(at).map_err(|_| big())?;
        let nl: u16 = u16::try_from(nb.len()).map_err(|_| E::Msg(format!("zip: the path {name} is too long")))?;
        let mut l: Vec<u8> = Vec::with_capacity(30);
        l.extend(0x0403_4b50u32.to_le_bytes());
        l.extend(20u16.to_le_bytes());
        l.extend(0x0800u16.to_le_bytes());
        l.extend(0u16.to_le_bytes());
        l.extend([0, 0]);
        l.extend(0x21u16.to_le_bytes());
        l.extend(crc.to_le_bytes());
        l.extend(size.to_le_bytes());
        l.extend(size.to_le_bytes());
        l.extend(nl.to_le_bytes());
        l.extend(0u16.to_le_bytes());
        w.write_all(&l)?;
        w.write_all(nb)?;
        w.write_all(&data)?;
        central.extend(0x0201_4b50u32.to_le_bytes());
        central.extend(20u16.to_le_bytes());
        central.extend(20u16.to_le_bytes());
        central.extend(0x0800u16.to_le_bytes());
        central.extend(0u16.to_le_bytes());
        central.extend([0, 0]);
        central.extend(0x21u16.to_le_bytes());
        central.extend(crc.to_le_bytes());
        central.extend(size.to_le_bytes());
        central.extend(size.to_le_bytes());
        central.extend(nl.to_le_bytes());
        central.extend([0u8; 12]);
        central.extend(off.to_le_bytes());
        central.extend(nb);
        at += 30 + nb.len() as u64 + data.len() as u64;
    }
    let n: u16 = u16::try_from(files.len()).map_err(|_| E::Msg("zip: more than 65535 files".to_string()))?;
    let cs: u32 = u32::try_from(central.len()).map_err(|_| big())?;
    let co: u32 = u32::try_from(at).map_err(|_| big())?;
    w.write_all(&central)?;
    let mut e: Vec<u8> = Vec::with_capacity(22);
    e.extend(0x0605_4b50u32.to_le_bytes());
    e.extend([0u8; 4]);
    e.extend(n.to_le_bytes());
    e.extend(n.to_le_bytes());
    e.extend(cs.to_le_bytes());
    e.extend(co.to_le_bytes());
    e.extend(0u16.to_le_bytes());
    w.write_all(&e)?;
    w.flush()?;
    drop(w);
    fs::rename(&part, out)?;
    Ok(at + central.len() as u64 + 22)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::{self, Json};
    use crate::settings::{Settings, Value};
    use std::collections::BTreeMap as Map;
    use std::time::{SystemTime as ST, UNIX_EPOCH};

    const PNG_SIG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

    fn temp_dir(tag: &str) -> PB {
        let nanos: u128 = ST::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir: PB = std::env::temp_dir().join(format!("ootrr-mod-out-{tag}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn seed_with(settings: Settings) -> SeedFile {
        SeedFile {
            seed: "TESTSEED".to_string(),
            settings_string: settings.encode().unwrap(),
            game: "ootr".to_string(),
            generator: "ootrr".to_string(),
            placements: Map::new(),
            shops: Map::new(),
            entrances: Map::new(),
            spawns: Map::new(),
            copies: Map::new(),
            named: Map::new(),
            tiers: Map::new(),
            drops: Map::new(),
            kits: Map::new(),
            giver_test: None,
            enemies: Vec::new(),
            cold: Map::new(),
        }
    }

    fn no_merged() -> Merged {
        Merged { notes: Vec::new(), mods: Vec::new() }
    }

    #[test]
    fn write_mod_toml_off_emits_no_hud_or_js_fields() {
        let dir: PB = temp_dir("off");
        let seed: SeedFile = seed_with(Settings::default());
        let at: PB = write_mod_toml(&dir, "OOTRR-TEST", &seed, &no_merged()).unwrap();
        let text: String = fs::read_to_string(&at).unwrap();
        assert!(!text.contains("runtime ="));
        assert!(!text.contains("api ="));
        assert!(!text.contains("entry ="));
        assert!(!text.contains("ui.hud"));
        assert!(!text.contains("permissions ="));
        assert!(!dir.join(hud::ENTRY).exists());
        assert!(!dir.join(hud::SCORES_FILE).exists());
        assert!(!dir.join(hud::DICE_ICON_PATH).exists());
        assert!(!dir.join(hud::FLAME_ICON_PATH).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn write_mod_toml_non_longshot_skips_hud_even_when_enabled() {
        let dir: PB = temp_dir("eden");
        let mut s: Settings = Settings::default();
        s.set(heat::SETTING, Value::s("hud")).unwrap();
        let seed: SeedFile = seed_with(s);
        let at: PB = write_mod_toml_for(&dir, "OOTRR-TEST", &seed, &no_merged(), Host::Eden).unwrap();
        let text: String = fs::read_to_string(&at).unwrap();
        assert!(!text.contains("runtime ="));
        assert!(!text.contains("ui.hud"));
        assert!(!dir.join(hud::ENTRY).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn write_mod_toml_hud_and_always_emit_script_icons_and_merged_permissions() {
        for (choice, with_exefs) in [("hud", false), ("always", true)] {
            let dir: PB = temp_dir(choice);
            if with_exefs {
                fs::create_dir_all(dir.join("exefs")).unwrap();
                fs::write(dir.join("exefs/patch.pchtxt"), b"ok").unwrap();
            }
            let mut s: Settings = Settings::default();
            s.set(heat::SETTING, Value::s(choice)).unwrap();
            s.set("damage_taken", Value::s("one_hit")).unwrap();
            let exp_heat: u32 = heat::calc::score(&s).unwrap().total;
            let exp_entropy: u32 = entropy::score(&s).total;
            let seed: SeedFile = seed_with(s);

            let at: PB = write_mod_toml(&dir, "OOTRR-TEST", &seed, &no_merged()).unwrap();
            let text: String = fs::read_to_string(&at).unwrap();
            assert!(text.contains("api = \"0.1\"\n"));
            assert!(text.contains("runtime = \"js\"\n"));
            assert!(text.contains("entry = \"src/heat_hud.tsx\"\n"));
            assert!(!text.contains("[[settings]]"));

            let perm_lines: Vec<&str> = text.lines().filter(|l| l.starts_with("permissions =")).collect();
            assert_eq!(perm_lines.len(), 1);
            if with_exefs {
                assert_eq!(perm_lines[0], "permissions = [\"exefs\", \"state.read\", \"ui.hud\"]");
            } else {
                assert_eq!(perm_lines[0], "permissions = [\"state.read\", \"ui.hud\"]");
            }

            assert!(dir.join(hud::ENTRY).is_file());
            let dice: Vec<u8> = fs::read(dir.join(hud::DICE_ICON_PATH)).unwrap();
            let flame: Vec<u8> = fs::read(dir.join(hud::FLAME_ICON_PATH)).unwrap();
            assert_eq!(&dice[..8], &PNG_SIG);
            assert_eq!(&flame[..8], &PNG_SIG);

            let raw_scores: String = fs::read_to_string(dir.join(hud::SCORES_FILE)).unwrap();
            let parsed: Json = json::parse(&raw_scores).unwrap();
            assert_eq!(parsed.get("mode").and_then(Json::as_str), Some(choice));
            assert_eq!(parsed.get("entropy").and_then(Json::as_i64), Some(i64::from(exp_entropy)));
            assert_eq!(parsed.get("heat").and_then(Json::as_i64), Some(i64::from(exp_heat)));

            let _ = fs::remove_dir_all(&dir);
        }
    }
}
