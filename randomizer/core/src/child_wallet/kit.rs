use std::path::PathBuf as PB;

pub(crate) fn root() -> Option<PB> {
    let p: PB = ootrr_game::test_romfs::path();
    if p.join("Pack").join("ZsDic.pack.zs").is_file() {
        Some(p)
    } else {
        eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", p.display());
        None
    }
}

pub(crate) fn scratch(tag: &str) -> PB {
    let p: PB = std::env::temp_dir().join(format!("ocw-{tag}"));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

pub(crate) fn heavy() -> bool {
    let want: Option<String> = std::env::var(ootrr_game::test_romfs::TESTS).ok();
    let on: bool = want.is_some_and(|v| v.split(',').any(|g| matches!(g.trim(), "all" | "child_wallet")));
    if !on {
        eprintln!("skipped: heavy child wallet build, set OOTRR_TESTS=all");
    }
    on
}
