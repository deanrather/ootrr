use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8(out.stdout).ok()?.trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../.git/HEAD");
    if let Some(head) = git(&["symbolic-ref", "-q", "HEAD"]) {
        println!("cargo:rerun-if-changed=../.git/{head}");
    }
    let commit = git(&["rev-parse", "--short=7", "HEAD"]).unwrap_or_else(|| "dev".to_string());
    let build = git(&["rev-list", "--count", "HEAD"]).unwrap_or_else(|| "0".to_string());
    let date = git(&["log", "-1", "--format=%cs"]).unwrap_or_else(|| "unknown".to_string());
    println!("cargo:rustc-env=OOTRR_GIT_COMMIT={commit}");
    println!("cargo:rustc-env=OOTRR_BUILD_NUM={build}");
    println!("cargo:rustc-env=OOTRR_BUILD_DATE={date}");
}
