use std::collections::{BTreeMap as BM, BTreeSet as BS};
use std::fs;
use std::path::{Path as P, PathBuf as PB};

use ootrr_core::byml::{Byml, Node};
use ootrr_core::container::{Archive, FileRef};
use ootrr_core::error::{Error, Res};
use ootrr_core::sarc;
use ootrr_core::zs::Zs;
use ootrr_web::game_input::{Found, Side, Source, check};

const DICTS: &str = "Pack/ZsDic.pack.zs";
const DEPTH: usize = 8;

enum Layer {
    Dir(PB),
    Pack(Archive, BM<String, FileRef>),
}

pub struct Files {
    layers: Vec<Layer>,
    zs: Zs,
}

fn join(root: &P, rel: &str) -> Res<PB> {
    if rel.split('/').any(|s| s.is_empty() || s == "." || s == ".." || s.contains([':', '\\', '\0'])) {
        return Err(Error::BadPath(rel.to_string()));
    }
    Ok(rel.split('/').fold(root.to_path_buf(), |a, s| a.join(s)))
}

fn walk(d: &P, rel: &str, depth: usize, out: &mut BS<String>) -> Res<()> {
    if depth > DEPTH {
        return Err(Error::BadPath(d.display().to_string()));
    }
    for e in fs::read_dir(d)? {
        let e: fs::DirEntry = e?;
        let r: String = format!("{rel}/{}", e.file_name().to_string_lossy());
        if e.path().is_dir() {
            walk(&e.path(), &r, depth + 1, out)?;
        } else {
            out.insert(r);
        }
    }
    Ok(())
}

impl Layer {
    fn of(s: &Side) -> Res<Layer> {
        match s {
            Side::Folder(p) => Ok(Layer::Dir(p.clone())),
            Side::Pack(p) => {
                let a: Archive = Archive::open(p)?;
                let t: BM<String, FileRef> = a.game()?.newest.files;
                let files: BM<String, FileRef> = t.into_iter().filter_map(|(k, f)| Some((k.strip_prefix("romfs/")?.to_string(), f))).collect();
                Ok(Layer::Pack(a, files))
            }
        }
    }

    fn read(&self, rel: &str) -> Res<Option<Vec<u8>>> {
        match self {
            Layer::Dir(root) => match fs::read(join(root, rel)?) {
                Ok(b) => Ok(Some(b)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(e.into()),
            },
            Layer::Pack(a, files) => files.get(rel).map(|f| a.read(f)).transpose(),
        }
    }

    fn list(&self, sub: &str, out: &mut BS<String>) -> Res<()> {
        match self {
            Layer::Dir(root) => {
                let d: PB = join(root, sub)?;
                if d.is_dir() { walk(&d, sub, 0, out) } else { Ok(()) }
            }
            Layer::Pack(_, files) => {
                let start: String = format!("{sub}/");
                out.extend(files.range(start.clone()..).map(|f| f.0).take_while(|k| k.starts_with(&start)).cloned());
                Ok(())
            }
        }
    }
}

impl Files {
    fn new(layers: Vec<Layer>) -> Res<Files> {
        let mut f: Files = Files { layers, zs: Zs::new() };
        let pack: Vec<u8> = f.read_zs(DICTS)?;
        for e in sarc::parse(&pack)? {
            if e.name.ends_with(".zsdic") {
                f.zs.add_dict(&e.data)?;
            }
        }
        Ok(f)
    }

    pub fn folder(root: &P) -> Res<Files> {
        Files::new(vec![Layer::Dir(root.to_path_buf())])
    }

    pub fn open(game: &P, update: Option<&P>) -> Res<Files> {
        match check(game, update) {
            Found::Ok(s) => Files::of(&s),
            Found::Unknown(_) if update.is_none() && game.join(DICTS).is_file() => Files::folder(game),
            Found::Unknown(why) | Found::Refused(why) => Err(Error::Msg(why)),
        }
    }

    fn of(s: &Source) -> Res<Files> {
        Files::new(std::iter::once(&s.base).chain(&s.update).rev().map(Layer::of).collect::<Res<Vec<Layer>>>()?)
    }

    pub fn read(&self, rel: &str) -> Res<Vec<u8>> {
        for l in &self.layers {
            if let Some(b) = l.read(rel)? {
                return Ok(b);
            }
        }
        Err(Error::Msg(format!("the game has no {rel}")))
    }

    pub fn unpack(&mut self, b: &[u8]) -> Res<Vec<u8>> {
        self.zs.decompress(b)
    }

    pub fn read_zs(&mut self, rel: &str) -> Res<Vec<u8>> {
        let b: Vec<u8> = self.read(rel)?;
        self.zs.decompress(&b)
    }

    pub fn view(&mut self, rel: &str) -> Res<Node> {
        let b: Vec<u8> = if rel.ends_with(".zs") { self.read_zs(rel)? } else { self.read(rel)? };
        Byml::view(&b)
    }

    pub fn list(&self, sub: &str) -> Res<Vec<String>> {
        let mut out: BS<String> = BS::new();
        for l in &self.layers {
            l.list(sub, &mut out)?;
        }
        if out.is_empty() {
            return Err(Error::Msg(format!("the game has no {sub}")));
        }
        Ok(out.into_iter().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bare(layers: Vec<Layer>) -> Files {
        Files { layers, zs: Zs::new() }
    }

    #[test]
    fn the_update_s_files_come_before_the_game_s() {
        let d: PB = std::env::temp_dir().join(format!("ootrr-map-files-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        for (f, t) in [("game/Banc/A/one", "1"), ("game/Banc/two", "2"), ("update/Banc/two", "new"), ("update/Banc/three", "3")] {
            fs::create_dir_all(d.join(f).parent().unwrap()).unwrap();
            fs::write(d.join(f), t).unwrap();
        }
        let f: Files = bare(vec![Layer::Dir(d.join("update")), Layer::Dir(d.join("game"))]);
        assert_eq!(f.read("Banc/two").unwrap(), b"new");
        assert_eq!(f.read("Banc/A/one").unwrap(), b"1");
        assert_eq!(f.list("Banc").unwrap(), ["Banc/A/one", "Banc/three", "Banc/two"]);
        assert!(f.read("Banc/none").is_err());
        assert!(f.list("Nothing").is_err());
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_path_never_leaves_the_game() {
        let f: Files = bare(vec![Layer::Dir(PB::from("."))]);
        for p in ["../x", "a/../../x", "c:/x", "a\\..\\x", "/x", ""] {
            assert!(f.read(p).is_err(), "{p}");
        }
    }
}
