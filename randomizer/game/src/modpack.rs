use std::fs;
use std::path::{Component, Path as P, PathBuf as PB};

use crate::error::{Error, Res};
use crate::long_paths;

pub struct Pack {
    pub root: PB,
    pub work: PB,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Host {
    Eden,
    Hookshot,
    Longshot,
    Nx2navi,
}

impl Host {
    pub fn parse(s: &str) -> Option<Host> {
        match s {
            "eden" | "lichii" => Some(Host::Eden),
            "hookshot" => Some(Host::Hookshot),
            "longshot" => Some(Host::Longshot),
            "nx2navi" => Some(Host::Nx2navi),
            _ => None,
        }
    }

    pub fn flat(self) -> bool {
        matches!(self, Host::Hookshot | Host::Longshot | Host::Nx2navi)
    }

    pub fn no_title(self) -> bool {
        matches!(self, Host::Hookshot | Host::Longshot | Host::Nx2navi)
    }

    pub fn one_table(self) -> bool {
        matches!(self, Host::Hookshot | Host::Longshot)
    }

    pub fn id(self) -> &'static str {
        match self {
            Host::Eden => "eden",
            Host::Hookshot => "hookshot",
            Host::Longshot => "longshot",
            Host::Nx2navi => "nx2navi",
        }
    }
}

fn root_of(load: &P, title: &str, name: &str, host: Host) -> PB {
    if host.no_title() {
        load.join(name)
    } else {
        load.join(title.to_ascii_uppercase()).join(name)
    }
}

pub const WORK: &str = ".new";

fn is_title(s: &str) -> bool {
    s.len() == 16 && s.chars().all(|c| c.is_ascii_hexdigit())
}

fn is_name(s: &str) -> bool {
    let ok_chars: bool = s
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '_' | '-' | '!' | '.'));
    !s.is_empty() && s.len() <= 64 && ok_chars && !s.contains("..") && s.trim() == s
}

pub fn rel(r: &str) -> Res<PB> {
    let mut out: PB = PB::new();
    for c in P::new(r).components() {
        match c {
            Component::Normal(n) if !n.to_string_lossy().contains(':') => out.push(n),
            _ => return Err(Error::BadPath(r.to_string())),
        }
    }
    if out.as_os_str().is_empty() {
        return Err(Error::BadPath(r.to_string()));
    }
    Ok(out)
}

impl Pack {
    pub fn create(load: &P, title: &str, name: &str) -> Res<Pack> {
        Self::create_for(load, title, name, Host::Eden)
    }

    pub fn create_for(load: &P, title: &str, name: &str, host: Host) -> Res<Pack> {
        if !is_title(title) {
            return Err(Error::BadPath(title.to_string()));
        }
        if !is_name(name) {
            return Err(Error::BadPath(name.to_string()));
        }
        let root: PB = root_of(load, title, name, host);
        fs::create_dir_all(root.join("romfs"))?;
        fs::create_dir_all(root.join("exefs"))?;
        Ok(Pack { work: root.clone(), root })
    }

    pub fn begin(load: &P, title: &str, name: &str) -> Res<Pack> {
        Self::begin_for(load, title, name, Host::Eden)
    }

    pub fn begin_for(load: &P, title: &str, name: &str, host: Host) -> Res<Pack> {
        if !is_title(title) {
            return Err(Error::BadPath(title.to_string()));
        }
        if !is_name(name) {
            return Err(Error::BadPath(name.to_string()));
        }
        let root: PB = root_of(load, title, name, host);
        let work: PB = root.join(WORK);
        if work.is_dir() {
            fs::remove_dir_all(&work)?;
        }
        fs::create_dir_all(work.join("romfs"))?;
        fs::create_dir_all(work.join("exefs"))?;
        Ok(Pack { root, work })
    }

    pub fn commit(&self) -> Res<()> {
        if self.work == self.root {
            return Ok(());
        }
        let refused: Option<String> = match long_paths::zip_top(&self.root) {
            Some(top) => long_paths::zip_paths(&self.work, &top, long_paths::ZIP_PREFIX, long_paths::LIMIT).map(|l: long_paths::Long| long_paths::in_zip_message(&l)),
            None => long_paths::find(&self.work, &self.root).map(|l: long_paths::Long| long_paths::message(&l)),
        };
        if let Some(m) = refused {
            fs::remove_dir_all(&self.work)?;
            return Err(Error::Msg(m));
        }
        for d in ["romfs", "exefs"] {
            let old: PB = self.root.join(d);
            if old.is_dir() {
                fs::remove_dir_all(&old)?;
            }
            fs::rename(self.work.join(d), &old)?;
        }
        fs::remove_dir_all(&self.work)?;
        Ok(())
    }

    pub fn clean(load: &P, title: &str, name: &str) -> Res<()> {
        if !is_title(title) {
            return Err(Error::BadPath(title.to_string()));
        }
        if !is_name(name) {
            return Err(Error::BadPath(name.to_string()));
        }
        let root: PB = load.join(title.to_ascii_uppercase()).join(name);
        for d in ["romfs", "exefs"] {
            let p: PB = root.join(d);
            if p.is_dir() {
                fs::remove_dir_all(&p)?;
            }
        }
        Ok(())
    }

    pub fn write_exefs(&self, r: &str, data: &[u8]) -> Res<PB> {
        self.put("exefs", r, data)
    }

    pub fn write_romfs(&self, r: &str, data: &[u8]) -> Res<PB> {
        self.put("romfs", r, data)
    }

    fn put(&self, top: &str, r: &str, data: &[u8]) -> Res<PB> {
        let p: PB = self.work.join(top).join(rel(r)?);
        if let Some(d) = p.parent() {
            fs::create_dir_all(d)?;
        }
        fs::write(&p, data)?;
        Ok(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_staged_build_replaces_the_old_mod_only_on_commit() {
        let d: PB = std::env::temp_dir().join(format!("ootrr_pack_stage_{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let old: Pack = Pack::create(&d, "0400486024DEC000", "Test Mod").unwrap();
        old.write_romfs("Old/File.bin", b"old").unwrap();
        let new: Pack = Pack::begin(&d, "0400486024DEC000", "Test Mod").unwrap();
        new.write_romfs("New/File.bin", b"new").unwrap();
        assert!(old.root.join("romfs").join("Old").join("File.bin").is_file());
        assert!(!old.root.join("romfs").join("New").exists());
        new.commit().unwrap();
        assert!(!old.root.join("romfs").join("Old").exists());
        assert_eq!(fs::read(old.root.join("romfs").join("New").join("File.bin")).unwrap(), b"new");
        assert!(old.root.join("exefs").is_dir());
        assert!(!old.root.join(WORK).exists());
        let again: Pack = Pack::begin(&d, "0400486024DEC000", "Test Mod").unwrap();
        drop(again);
        assert_eq!(fs::read(old.root.join("romfs").join("New").join("File.bin")).unwrap(), b"new");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_build_with_a_too_long_path_leaves_the_old_mod() {
        let d: PB = std::path::absolute(tmp("long_commit")).unwrap();
        let old: Pack = Pack::create(&d, "0400486024DEC000", "Long").unwrap();
        old.write_romfs("Old/File.bin", b"old").unwrap();
        let base: usize = old.root.join("romfs").join("x").as_os_str().to_string_lossy().encode_utf16().count();
        let ok: Pack = Pack::begin(&d, "0400486024DEC000", "Long").unwrap();
        ok.write_romfs(&"a".repeat(long_paths::LIMIT - 1 - base + 1), b"ok").unwrap();
        ok.commit().unwrap();
        let bad: Pack = Pack::begin(&d, "0400486024DEC000", "Long").unwrap();
        bad.write_romfs(&"b".repeat(long_paths::LIMIT - base + 1), b"new").unwrap();
        let e: String = bad.commit().unwrap_err().to_string();
        assert!(e.starts_with("The mod was not written: 1 of its files"), "{e}");
        assert!(e.contains(&format!("Longest ({} characters)", long_paths::LIMIT)), "{e}");
        assert!(!old.root.join(WORK).exists());
        assert!(old.root.join("romfs").join("a".repeat(long_paths::LIMIT - base)).is_file());
        let _ = fs::remove_dir_all(&d);
    }

    fn units_of(p: &P) -> usize {
        p.as_os_str().to_string_lossy().encode_utf16().count()
    }

    fn staged(tag: &str, host: Host, marker: bool, pad: usize, in_zip: usize) -> (Result<(), String>, bool, bool) {
        let mut d: PB = std::path::absolute(tmp(tag)).unwrap();
        if pad > 0 {
            d = d.join("p".repeat(pad));
        }
        fs::create_dir_all(&d).unwrap();
        if marker {
            long_paths::mark_zip_only(&d).unwrap();
        }
        let old: Pack = Pack::create_for(&d, "0400486024DEC000", "Zip Mod", host).unwrap();
        old.write_romfs("Old/File.bin", b"old").unwrap();
        let top: PB = if host.no_title() { PB::from("Zip Mod") } else { PB::from("0400486024DEC000").join("Zip Mod") };
        let base: usize = long_paths::ZIP_PREFIX + units_of(&top.join("romfs").join("x"));
        let new: Pack = Pack::begin_for(&d, "0400486024DEC000", "Zip Mod", host).unwrap();
        new.write_romfs(&"n".repeat(in_zip - base + 1), b"new").unwrap();
        let real: bool = long_paths::find(&new.work, &new.root).is_some();
        let r: Result<(), String> = new.commit().map_err(|e: Error| e.to_string());
        let kept: bool = old.root.join("romfs").join("Old").join("File.bin").is_file() && !new.work.exists();
        let _ = fs::remove_dir_all(&d);
        (r, kept, real)
    }

    #[test]
    fn a_zip_only_build_is_judged_inside_the_zip_and_not_at_its_staging_folder() {
        for host in [Host::Eden, Host::Longshot] {
            let (r, kept, real): (Result<(), String>, bool, bool) = staged("zip_ok", host, true, 120, long_paths::LIMIT - 1);
            assert!(real, "{host:?}: the staging path must be over the limit for this test to mean anything");
            assert_eq!(r, Ok(()), "{host:?}");
            assert!(!kept, "{host:?}: the new build replaced the old one");
        }
    }

    #[test]
    fn the_same_files_without_the_zip_only_marker_are_refused_and_the_old_mod_stays() {
        for host in [Host::Eden, Host::Longshot] {
            let (r, kept, real): (Result<(), String>, bool, bool) = staged("zip_no_marker", host, false, 120, long_paths::LIMIT - 1);
            assert!(real, "{host:?}");
            let e: String = r.unwrap_err();
            assert!(e.starts_with("The mod was not written: 1 of its files"), "{e}");
            assert!(e.contains("nearer the drive root"), "{e}");
            assert!(kept, "{host:?}");
        }
    }

    #[test]
    fn a_zip_only_path_with_the_player_prefix_at_the_limit_is_refused_with_the_shorten_the_name_message() {
        for host in [Host::Eden, Host::Longshot] {
            let (r, kept, _): (Result<(), String>, bool, bool) = staged("zip_limit", host, true, 0, long_paths::LIMIT);
            let e: String = r.unwrap_err();
            assert!(e.starts_with("The mod was not written: 1 of its files"), "{e}");
            assert!(e.contains(&format!("Longest ({} characters)", long_paths::LIMIT)), "{e}");
            assert!(e.contains("Shorten it and build again."), "{e}");
            assert!(kept, "{host:?}");
            let (r, kept, _): (Result<(), String>, bool, bool) = staged("zip_below", host, true, 0, long_paths::LIMIT - 1);
            assert_eq!(r, Ok(()), "{host:?}");
            assert!(!kept, "{host:?}");
        }
    }

    fn tmp(tag: &str) -> PB {
        let pb: PB = std::env::temp_dir().join(format!("ootrr_{}_{}", tag, std::process::id()));
        let _ = fs::remove_dir_all(&pb);
        pb
    }

    #[test]
    fn clean_empties_the_two_mod_folders_and_nothing_else() {
        let load: PB = tmp("clean");
        let pk: Pack = Pack::create(&load, "0400486024dec000", "Test Mod").unwrap();
        pk.write_romfs("A/b.bin", b"x").unwrap();
        fs::write(pk.root.join("notes.txt"), b"keep").unwrap();
        Pack::clean(&load, "0400486024dec000", "Test Mod").unwrap();
        assert!(!pk.root.join("romfs").exists());
        assert!(pk.root.join("notes.txt").is_file());
        assert!(Pack::clean(&load, "0400486024dec000", "..").is_err());
        let _ = fs::remove_dir_all(&load);
    }

    #[test]
    fn creates_layout() {
        let load: PB = tmp("layout");
        let pk: Pack = Pack::create(&load, "0400486024dec000", "Test Mod").unwrap();
        assert!(pk.root.join("romfs").is_dir());
        assert!(pk.root.join("exefs").is_dir());
        assert!(pk.root.ends_with(P::new("0400486024DEC000").join("Test Mod")));
        let flat: Pack = Pack::create_for(&load, "0400486024dec000", "randomizer-seed", Host::Hookshot).unwrap();
        assert!(flat.root.join("romfs").is_dir());
        assert!(flat.root.ends_with("randomizer-seed"));
        assert!(!flat.root.to_string_lossy().contains("0400486024DEC000"));
        let same: Pack = Pack::create_for(&load, "0400486024dec000", "Navi Mod", Host::Nx2navi).unwrap();
        assert!(same.root.ends_with("Navi Mod"));
        let long: Pack = Pack::create_for(&load, "0400486024dec000", "zz-ootrr-seed", Host::Longshot).unwrap();
        assert!(long.root.join("romfs").is_dir());
        assert_eq!(long.root, load.join("zz-ootrr-seed"));
        for h in [Host::Eden, Host::Hookshot, Host::Longshot, Host::Nx2navi] {
            assert_eq!(Host::parse(h.id()), Some(h));
        }
        assert!(Host::Longshot.one_table() && Host::Hookshot.one_table());
        assert!(!Host::Nx2navi.one_table() && !Host::Eden.one_table());
        let _ = fs::remove_dir_all(&load);
    }

    #[test]
    fn writes_nested_files() {
        let load: PB = tmp("nested");
        let pk: Pack = Pack::create(&load, "0400486024DEC000", "Nested").unwrap();
        let p: PB = pk.write_romfs("a/b/c.bin", &[1, 2, 3]).unwrap();
        assert_eq!(fs::read(&p).unwrap(), vec![1, 2, 3]);
        let _ = fs::remove_dir_all(&load);
    }

    #[test]
    fn rejects_bad_names_and_paths() {
        let load: PB = tmp("bad");
        assert!(Pack::create(&load, "xyz", "ok").is_err());
        assert!(Pack::create(&load, "0400486024DEC000", "..").is_err());
        assert!(Pack::create(&load, "0400486024DEC000", "a/b").is_err());
        assert!(Pack::create(&load, "0400486024DEC000", "a:b").is_err());
        let pk: Pack = Pack::create(&load, "0400486024DEC000", "Safe").unwrap();
        assert!(pk.write_exefs("../escape.bin", &[0]).is_err());
        assert!(pk.write_exefs("/abs.bin", &[0]).is_err());
        assert!(pk.write_exefs("C:\\abs.bin", &[0]).is_err());
        assert!(pk.write_exefs("f:stream", &[0]).is_err());
        assert!(pk.write_exefs("", &[0]).is_err());
        let _ = fs::remove_dir_all(&load);
    }
}
