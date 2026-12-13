use std::env;
use std::error::Error;
use std::fs;
use std::path::PathBuf as PB;

const SRC: &str = "../../data/enemy_placements.json";
const OUT: &str = "enemy_placements.min.json";
const WORKSPACE: &str = "../../Cargo.toml";

fn field(text: &str, section: &str, key: &str) -> Option<String> {
    let mut current: &str = "";
    for raw in text.lines() {
        let line: &str = raw.trim();
        if line.starts_with('[') {
            current = line;
            continue;
        }
        if current != section {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        if k.trim() != key {
            continue;
        }
        let rest: &str = v.trim().strip_prefix('"')?;
        let end: usize = rest.find('"')?;
        return Some(rest[..end].to_string());
    }
    None
}

fn minor_of(version: &str) -> Option<(u16, u16)> {
    let core: &str = version.split(['-', '+']).next()?;
    let parts: Vec<&str> = core.split('.').collect();
    let major: u16 = parts.first()?.parse().ok()?;
    let minor: u16 = parts.get(1)?.parse().ok()?;
    Some((major, minor))
}

fn target_minor(root: &PB) -> Result<(u16, u16), Box<dyn Error>> {
    let path: PB = root.join(WORKSPACE);
    println!("cargo:rerun-if-changed={}", path.display());
    let text: String = fs::read_to_string(&path)?;
    let version: String = field(&text, "[workspace.package]", "version").ok_or("workspace Cargo.toml has no [workspace.package] version")?;
    let base: (u16, u16) = minor_of(&version).ok_or("workspace version is not M.m.p")?;
    let next: Option<(u16, u16)> = field(&text, "[workspace.metadata.nightly]", "next").and_then(|n| minor_of(&n));
    Ok(next.map_or(base, |n| n.max(base)))
}

fn minify(text: &str) -> String {
    let mut out: String = String::with_capacity(text.len() / 2);
    let mut quoted: bool = false;
    let mut escaped: bool = false;
    for c in text.chars() {
        if quoted {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                quoted = false;
            }
        } else if c == '"' {
            quoted = true;
            out.push(c);
        } else if !c.is_whitespace() {
            out.push(c);
        }
    }
    out
}

fn main() -> Result<(), Box<dyn Error>> {
    let root: PB = PB::from(env::var("CARGO_MANIFEST_DIR")?);
    let src: PB = root.join(SRC);
    println!("cargo:rerun-if-changed={}", src.display());
    println!("cargo:rerun-if-changed=build.rs");
    let (major, minor): (u16, u16) = target_minor(&root)?;
    println!("cargo:rustc-env=OOTRR_TARGET_MINOR={major}.{minor}");
    let text: String = fs::read_to_string(&src)?;
    let out: PB = PB::from(env::var("OUT_DIR")?).join(OUT);
    fs::write(out, minify(&text))?;
    Ok(())
}
