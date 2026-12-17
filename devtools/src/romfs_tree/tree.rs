use std::collections::BTreeMap as BM;

use ootrr_core::error::{Error, Res};
use ootrr_core::json::Json;
use ootrr_core::sarc;

use crate::files::Files;
use crate::romfs_tree::layout::{Layout, Row};
use crate::romfs_tree::names::readable;

pub const PAGE: usize = 500;
const ARCHIVES: [&str; 3] = [".pack.zs", ".sarc.zs", ".blarc.zs"];
const UNCHECKED: &str = "Not checked:";

pub struct Index {
    paths: Vec<String>,
    names: Vec<String>,
    members: BM<String, Vec<(String, String)>>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Folder,
    File,
    Archive,
    Member,
}

#[derive(Debug)]
pub struct Node {
    pub path: String,
    pub real_name: String,
    pub readable: String,
    pub kind: Kind,
    pub size: Option<u64>,
    pub count: Option<usize>,
    pub description: Option<String>,
    pub unchecked: bool,
}

#[derive(Debug)]
pub struct Page {
    pub nodes: Vec<Node>,
    pub total: usize,
    pub from: usize,
}

pub struct Look<'a> {
    pub layout: Option<&'a Layout>,
    pub kinds: &'a BM<String, String>,
}

impl Index {
    pub fn build(fs: &Files, look: &Look) -> Res<Index> {
        let paths: Vec<String> = fs.all()?;
        let names: Vec<String> = paths.iter().map(|p| look.name(p, parent(p))).collect();
        Ok(Index { paths, names, members: BM::new() })
    }

    pub fn kept<'a>(slot: &'a mut Option<Index>, fs: &Files, look: &Look) -> Res<&'a mut Index> {
        match slot {
            Some(i) => Ok(i),
            None => Ok(slot.insert(Index::build(fs, look)?)),
        }
    }

    pub fn entries(&self) -> impl Iterator<Item = (&str, &str)> {
        self.paths.iter().zip(&self.names).flat_map(move |(p, n)| std::iter::once((p.as_str(), n.as_str())).chain(self.members.get(p).into_iter().flatten().map(|(m, r)| (m.as_str(), r.as_str()))))
    }

    pub(super) fn under(&self, pre: &str) -> &[String] {
        let start: usize = self.paths.partition_point(|p| p.as_str() < pre);
        let n: usize = self.paths[start..].partition_point(|p| p.starts_with(pre));
        &self.paths[start..start + n]
    }

    pub(super) fn has(&self, p: &str) -> bool {
        self.paths.binary_search_by(|x| x.as_str().cmp(p)).is_ok()
    }
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Folder => "folder",
            Kind::File => "file",
            Kind::Archive => "archive",
            Kind::Member => "member",
        }
    }
}

impl Node {
    fn json(&self) -> Json {
        let num = |n: Option<u64>| n.map_or(Json::Null, |v| Json::Int(v as i64));
        Json::obj()
            .with("path", self.path.as_str().into())
            .with("real_name", self.real_name.as_str().into())
            .with("readable", self.readable.as_str().into())
            .with("kind", self.kind.name().into())
            .with("size", num(self.size))
            .with("count", num(self.count.map(|c| c as u64)))
            .with("description", self.description.as_deref().map_or(Json::Null, Json::from))
            .with("unchecked", self.unchecked.into())
            .with("change", "none".into())
    }
}

impl Page {
    pub fn json(&self) -> Json {
        Json::obj().with("nodes", Json::Arr(self.nodes.iter().map(Node::json).collect())).with("total", Json::Int(self.total as i64)).with("from", Json::Int(self.from as i64))
    }
}

impl Look<'_> {
    pub(super) fn row(&self, folder: &str) -> Option<&Row> {
        self.layout.and_then(|l| l.row_for(folder))
    }

    fn folder(&self, path: &str, inner: &str, count: usize) -> Node {
        let d: Option<String> = self.row(inner).and_then(|r| r.description.lines().next()).map(str::to_string);
        Node {
            path: path.to_string(),
            real_name: last(path).to_string(),
            readable: readable(path, "default", self.kinds),
            kind: Kind::Folder,
            size: None,
            count: Some(count),
            unchecked: d.as_deref().is_some_and(|t| t.starts_with(UNCHECKED)),
            description: d,
        }
    }

    pub(super) fn name(&self, path: &str, inner_parent: &str) -> String {
        readable(path, self.row(inner_parent).map_or("default", |r| r.name.as_str()), self.kinds)
    }

    fn file(&self, path: &str, inner_parent: &str, kind: Kind, size: Option<u64>) -> Node {
        Node { path: path.to_string(), real_name: last(path).to_string(), readable: self.name(path, inner_parent), kind, size, count: None, description: None, unchecked: false }
    }
}

pub(super) fn last(p: &str) -> &str {
    p.rsplit('/').next().unwrap_or(p)
}

pub(super) fn parent(p: &str) -> &str {
    p.rsplit_once('/').map_or("", |x| x.0)
}

pub(super) fn checked(path: &str) -> Res<()> {
    if !path.is_empty() && path.split('/').any(|s| s.is_empty() || s == "." || s == "..") {
        return Err(Error::BadPath(path.to_string()));
    }
    Ok(())
}

fn join(a: &str, b: &str) -> String {
    if a.is_empty() { b.to_string() } else { format!("{a}/{b}") }
}

pub(super) fn is_archive(p: &str) -> bool {
    ARCHIVES.iter().any(|s| p.ends_with(s))
}

fn group<'a>(rest: impl Iterator<Item = &'a str>) -> Vec<(String, Option<usize>)> {
    let mut dirs: BM<String, usize> = BM::new();
    let mut files: Vec<String> = Vec::new();
    for r in rest {
        match r.split_once('/') {
            Some((d, _)) => *dirs.entry(d.to_string()).or_default() += 1,
            None => files.push(r.to_string()),
        }
    }
    files.sort();
    dirs.into_iter().map(|(d, n)| (d, Some(n))).chain(files.into_iter().map(|f| (f, None))).collect()
}

fn window(all: Vec<(String, Option<usize>)>, from: usize) -> (usize, Vec<(String, Option<usize>)>) {
    let total: usize = all.len();
    (total, all.into_iter().skip(from).take(PAGE).collect())
}

pub(super) fn archive_of<'p>(ix: &Index, path: &'p str) -> Option<(&'p str, &'p str)> {
    let ends = path.match_indices('/').map(|m| m.0).chain(std::iter::once(path.len()));
    ends.map(|i| (&path[..i], path.get(i + 1..).unwrap_or(""))).find(|(a, _)| is_archive(a) && ix.has(a))
}

pub fn children(fs: &mut Files, ix: &mut Index, look: &Look, path: &str, from: usize) -> Res<Option<Page>> {
    checked(path)?;
    if let Some((arc, inner)) = archive_of(ix, path) {
        return members(fs, ix, look, arc, inner, from);
    }
    let pre: String = if path.is_empty() { String::new() } else { format!("{path}/") };
    let under: &[String] = ix.under(&pre);
    if under.is_empty() {
        return Ok(None);
    }
    let (total, shown): (usize, Vec<(String, Option<usize>)>) = window(group(under.iter().map(|p| &p[pre.len()..])), from);
    let mut nodes: Vec<Node> = Vec::new();
    for (name, count) in shown {
        let p: String = join(path, &name);
        nodes.push(match count {
            Some(n) => look.folder(&p, &p, n),
            None => look.file(&p, path, if is_archive(&p) { Kind::Archive } else { Kind::File }, fs.size(&p)?),
        });
    }
    Ok(Some(Page { nodes, total, from }))
}

fn members(fs: &mut Files, ix: &mut Index, look: &Look, arc: &str, inner: &str, from: usize) -> Res<Option<Page>> {
    let b: Vec<u8> = fs.read_zs(arc)?;
    let sizes: BM<String, u64> = sarc::parse(&b)?.into_iter().map(|e| (e.name, e.data.len() as u64)).collect();
    if !ix.members.contains_key(arc) {
        let all: Vec<(String, String)> = sizes
            .keys()
            .map(|k| {
                let p: String = format!("{arc}/{k}");
                let n: String = look.name(&p, parent(k));
                (p, n)
            })
            .collect();
        ix.members.insert(arc.to_string(), all);
    }
    let pre: String = if inner.is_empty() { String::new() } else { format!("{inner}/") };
    let under: Vec<&str> = sizes.keys().filter_map(|k| k.strip_prefix(pre.as_str())).collect();
    if under.is_empty() && !inner.is_empty() {
        return Ok(None);
    }
    let (total, shown): (usize, Vec<(String, Option<usize>)>) = window(group(under.into_iter()), from);
    let mut nodes: Vec<Node> = Vec::new();
    for (name, count) in shown {
        let i: String = join(inner, &name);
        let p: String = format!("{arc}/{i}");
        nodes.push(match count {
            Some(n) => look.folder(&p, &i, n),
            None => look.file(&p, inner, Kind::Member, sizes.get(&i).copied()),
        });
    }
    Ok(Some(Page { nodes, total, from }))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::path::{Path as P, PathBuf as PB};
    use std::time::Instant;

    fn none() -> BM<String, String> {
        BM::new()
    }

    fn names(p: &Page) -> Vec<(&str, Kind, Option<usize>)> {
        p.nodes.iter().map(|n| (n.real_name.as_str(), n.kind, n.count)).collect()
    }

    #[test]
    fn feat_a_folder_lists_its_folders_then_its_files_500_at_a_time() {
        let d: PB = std::env::temp_dir().join(format!("ootrr-devtools-tree-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for f in ["Banc/Graveyard/a.bcett.byml.zs", "Banc/Graveyard/b.bcett.byml.zs", "Banc/x.bin", "Pack/Actor/A.pack.zs"] {
            std::fs::create_dir_all(d.join(f).parent().unwrap()).unwrap();
            std::fs::write(d.join(f), "12345").unwrap();
        }
        std::fs::create_dir_all(d.join("Tex")).unwrap();
        for i in 0..1200 {
            std::fs::write(d.join(format!("Tex/t{i:04}.bntx.zs")), "").unwrap();
        }
        let mut fs: Files = crate::files::tests::folder(&d);
        let k: BM<String, String> = none();
        let look: Look = Look { layout: None, kinds: &k };
        let mut ix: Index = Index::build(&fs, &look).unwrap();
        let root: Page = children(&mut fs, &mut ix, &look, "", 0).unwrap().unwrap();
        assert_eq!(names(&root), [("Banc", Kind::Folder, Some(3)), ("Pack", Kind::Folder, Some(1)), ("Tex", Kind::Folder, Some(1200))]);
        let banc: Page = children(&mut fs, &mut ix, &look, "Banc", 0).unwrap().unwrap();
        assert_eq!(names(&banc), [("Graveyard", Kind::Folder, Some(2)), ("x.bin", Kind::File, None)]);
        assert_eq!(banc.nodes[1].size, Some(5));
        assert_eq!(banc.nodes[1].path, "Banc/x.bin");
        let pack: Page = children(&mut fs, &mut ix, &look, "Pack/Actor", 0).unwrap().unwrap();
        assert_eq!(pack.nodes[0].kind, Kind::Archive);
        let pages: Vec<(usize, usize, String)> = [0, 500, 1000]
            .iter()
            .map(|&f| {
                let p: Page = children(&mut fs, &mut ix, &look, "Tex", f).unwrap().unwrap();
                (p.total, p.nodes.len(), p.nodes[0].real_name.clone())
            })
            .collect();
        assert_eq!(pages, [(1200, 500, "t0000.bntx.zs".to_string()), (1200, 500, "t0500.bntx.zs".to_string()), (1200, 200, "t1000.bntx.zs".to_string())]);
        assert_eq!(children(&mut fs, &mut ix, &look, "Tex", 1200).unwrap().unwrap().nodes.len(), 0);
        for bad in ["../x", "Banc/../Pack", "Banc//Graveyard", "/Banc", "Banc/"] {
            assert!(matches!(children(&mut fs, &mut ix, &look, bad, 0), Err(Error::BadPath(_))), "{bad}");
        }
        for gone in ["Nope", "Banc/x.bin", "Ban"] {
            assert!(children(&mut fs, &mut ix, &look, gone, 0).unwrap().is_none(), "{gone}");
        }
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn feat_a_folder_shows_the_first_line_of_its_row_and_marks_unchecked_ones() {
        let f: PB = std::env::temp_dir().join(format!("ootrr-devtools-tree-layout-{}.json", std::process::id()));
        std::fs::write(
            &f,
            r##"{"name_rules":{"default":"d","banc_map":"m"},"viewer_keys":{},"rows":[
            {"path":"","description":"root","name":"default","count":0},
            {"path":"Banc","description":"Maps.\nMore.","name":"default","count":0},
            {"path":"Banc/*","description":"Not checked: one map","name":"banc_map","count":0}]}"##,
        )
        .unwrap();
        let l: Layout = Layout::load(&f).unwrap();
        std::fs::remove_file(&f).unwrap();
        let k: BM<String, String> = none();
        let look: Look = Look { layout: Some(&l), kinds: &k };
        let b: Node = look.folder("Banc", "Banc", 3);
        assert_eq!((b.description.as_deref(), b.unchecked), (Some("Maps."), false));
        let g: Node = look.folder("Banc/Graveyard", "Banc/Graveyard", 3);
        assert_eq!((g.description.as_deref(), g.unchecked, g.readable.as_str()), (Some("Not checked: one map"), true, "Graveyard"));
        let m: Node = look.file("Banc/Graveyard/Graveyard_Child_Static.bcett.byml.zs", "Banc/Graveyard", Kind::File, None);
        assert_eq!(m.readable, "Graveyard (child, static)");
        let j: Json = m.json();
        assert_eq!(j.get("change").and_then(Json::as_str), Some("none"));
        assert_eq!(j.get("size"), Some(&Json::Null));
    }

    pub(in crate::romfs_tree) fn game() -> Option<PB> {
        let r: PB = PB::from(std::env::var("OOTRR_ROMFS").ok().filter(|r| !r.is_empty())?);
        Some(r)
    }

    pub(in crate::romfs_tree) fn modkit_layout() -> Option<Layout> {
        P::new(env!("CARGO_MANIFEST_DIR")).ancestors().map(|a| a.join("modkit/data/romfs-layout.json")).find(|f| f.exists()).map(|f| Layout::load(&f).unwrap())
    }

    #[test]
    fn feat_the_real_game_lists_its_folders_and_opens_actor_packs() {
        let Some(root): Option<PB> = game() else {
            println!("SKIPPED: OOTRR_ROMFS is not set");
            return;
        };
        let layout: Option<Layout> = modkit_layout();
        let k: BM<String, String> = none();
        let look: Look = Look { layout: layout.as_ref(), kinds: &k };
        let t: Instant = Instant::now();
        let mut fs: Files = Files::folder(&root).unwrap();
        let mut ix: Index = Index::build(&fs, &look).unwrap();
        println!("index of {} paths in {:?}", ix.paths.len(), t.elapsed());
        let t: Instant = Instant::now();
        let root: Page = children(&mut fs, &mut ix, &look, "", 0).unwrap().unwrap();
        println!("root in {:?}", t.elapsed());
        assert_eq!(root.total, 50);
        assert!(root.nodes.iter().all(|n| n.kind == Kind::Folder));
        if let Some(l) = layout.as_ref() {
            let mut tops: Vec<&str> = l.rows.iter().map(|r| r.path.as_str()).filter(|p| !p.is_empty() && !p.contains('/')).collect();
            tops.sort();
            assert_eq!(root.nodes.iter().map(|n| n.path.as_str()).collect::<Vec<&str>>(), tops);
        }
        let t: Instant = Instant::now();
        let tex: Page = children(&mut fs, &mut ix, &look, "Tex", 0).unwrap().unwrap();
        println!("Tex ({} children) in {:?}", tex.total, t.elapsed());
        assert_eq!(children(&mut fs, &mut ix, &look, "Pack/Actor", 0).unwrap().unwrap().total, 8373);
        let tek: Page = children(&mut fs, &mut ix, &look, "Pack/Actor/Enemy_Tektite_Red.pack.zs", 0).unwrap().unwrap();
        let below: usize = tek.nodes.iter().map(|n| n.count.unwrap_or(1)).sum();
        println!("Tektite: {:?}", names(&tek));
        assert_eq!(below, 171);
        let count = |n: &str| tek.nodes.iter().find(|x| x.real_name == n && x.kind == Kind::Folder).and_then(|x| x.count);
        assert_eq!((count("AI"), count("Component")), (Some(28), Some(54)));
        let ai: Page = children(&mut fs, &mut ix, &look, "Pack/Actor/Enemy_Tektite_Red.pack.zs/AI", 0).unwrap().unwrap();
        assert!(ai.nodes.iter().all(|n| n.path.starts_with("Pack/Actor/Enemy_Tektite_Red.pack.zs/AI/")));
        let banc: Page = children(&mut fs, &mut ix, &look, "Banc/Graveyard", 0).unwrap().unwrap();
        let first: &Node = banc.nodes.iter().find(|n| n.kind == Kind::File).unwrap();
        assert_eq!(first.readable, "Graveyard (adult, dynamic)");
    }
}
