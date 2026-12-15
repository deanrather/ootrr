use std::env;
use std::error::Error;
use std::fs;
use std::path::PathBuf as PB;

const FILES: [(&str, &str); 2] = [("../../data/enemy_placements.json", "enemy_placements.min.json"), ("../../data/enemy_points.json", "enemy_points.min.json")];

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
    println!("cargo:rerun-if-changed=build.rs");
    for (from, to) in FILES {
        let src: PB = root.join(from);
        println!("cargo:rerun-if-changed={}", src.display());
        let text: String = fs::read_to_string(&src)?;
        let out: PB = PB::from(env::var("OUT_DIR")?).join(to);
        fs::write(out, minify(&text))?;
    }
    Ok(())
}
