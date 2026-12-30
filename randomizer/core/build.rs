use std::env;
use std::error::Error;
use std::fs;
use std::path::{Path as P, PathBuf as PB};
use std::process::{Command, Output};

const SRC: &str = "../../data/enemy_placements.json";
const OUT: &str = "enemy_placements.min.json";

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

fn git_dir(top: &P) -> Option<PB> {
    let dot: PB = top.join(".git");
    if dot.is_dir() {
        return Some(dot);
    }
    let text: String = fs::read_to_string(&dot).ok()?;
    Some(top.join(text.trim().strip_prefix("gitdir:")?.trim()))
}

fn watch_git_head(root: &P) {
    let Some(dir) = git_dir(&root.join("../..")) else {
        return;
    };
    let common: PB = fs::read_to_string(dir.join("commondir")).map_or_else(|_| dir.clone(), |t| dir.join(t.trim()));
    let mut files: Vec<PB> = vec![dir.join("HEAD"), dir.join("logs/HEAD"), common.join("packed-refs")];
    if let Some(r) = fs::read_to_string(dir.join("HEAD")).ok().as_deref().and_then(|t| t.trim().strip_prefix("ref:")) {
        files.push(common.join(r.trim()));
    }
    for p in files.iter().filter(|p| p.is_file()) {
        println!("cargo:rerun-if-changed={}", p.display());
    }
}

fn git_sha(root: &P) -> String {
    let out: Option<Output> = Command::new("git").args(["rev-parse", "--short", "HEAD"]).current_dir(root).output().ok();
    let sha: String = out.filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    if sha.is_empty() { "unknown".to_string() } else { sha }
}

fn main() -> Result<(), Box<dyn Error>> {
    let root: PB = PB::from(env::var("CARGO_MANIFEST_DIR")?);
    let src: PB = root.join(SRC);
    println!("cargo:rerun-if-changed={}", src.display());
    println!("cargo:rerun-if-changed=build.rs");
    watch_git_head(&root);
    println!("cargo:rustc-env=OOTRR_GIT_SHA={}", git_sha(&root));
    let text: String = fs::read_to_string(&src)?;
    let out: PB = PB::from(env::var("OUT_DIR")?).join(OUT);
    fs::write(out, minify(&text))?;
    Ok(())
}
