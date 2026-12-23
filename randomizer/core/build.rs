use std::env;
use std::error::Error;
use std::fs;
use std::path::PathBuf as PB;
use std::process::Command;

const SRC: &str = "../../data/enemy_placements.json";
const OUT: &str = "enemy_placements.min.json";

fn git_sha(root: &PB) -> String {
    let out = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .current_dir(root)
        .output();
    match out {
        Ok(o) if o.status.success() => {
            let s: String = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if s.is_empty() { "unknown".to_string() } else { s }
        }
        _ => "unknown".to_string(),
    }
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
    println!("cargo:rustc-env=OOTRR_GIT_SHA={}", git_sha(&root));
    let text: String = fs::read_to_string(&src)?;
    let out: PB = PB::from(env::var("OUT_DIR")?).join(OUT);
    fs::write(out, minify(&text))?;
    Ok(())
}
