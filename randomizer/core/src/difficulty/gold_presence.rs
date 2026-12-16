use std::collections::{BTreeMap as Tree, HashMap as Map};

use crate::difficulty::enemy_presence::{commit, put, Tally, Want};
use crate::error::{Error as E, Res};
use crate::qol::Have as Hv;
use crate::slice::data::Data as D;
use crate::staging::Out as Ot;

pub fn spots(d: &D) -> Res<Tree<u64, Vec<String>>> {
    let mut all: Tree<u64, Vec<String>> = Tree::new();
    let refs = d
        .cat
        .locs
        .iter()
        .filter(|l| l.kind == crate::slice::skulls::KIND)
        .flat_map(|l| l.refs.iter())
        .chain(d.cat.gap_rem.iter().filter(|g| g.kind == crate::slice::skulls::KIND).flat_map(|g| g.refs.iter()));
    for r in refs {
        let files: &mut Vec<String> = all.entry(r.hash).or_default();
        for f in &r.files {
            if !files.contains(f) {
                files.push(f.clone());
            }
        }
    }
    if all.len() != crate::gold_souls::COUNT {
        return Err(E::Msg(format!("gold skulltula souls: the data holds {} Gold Skulltula actors instead of {}", all.len(), crate::gold_souls::COUNT)));
    }
    if let Some((h, _)) = all.iter().find(|(_, f)| f.is_empty()) {
        return Err(E::Msg(format!("gold skulltula souls: the Gold Skulltula actor {h:016x} is in no map file")));
    }
    Ok(all)
}

pub fn stage(rf: &mut crate::romfs::Romfs, have: Hv, d: &D) -> Res<(Vec<Ot>, Tally)> {
    let flag: String = crate::enemy_souls::souls::GOLD[0].flag.to_string();
    let mut want: Want = Tree::new();
    let mut need: Map<String, Option<usize>> = Map::new();
    for (h, files) in spots(d)? {
        let id: String = format!("gs/{h:016x}");
        for file in &files {
            put(&mut want, file, h, &id, &flag)?;
        }
        need.insert(id, Some(files.len()));
    }
    commit(rf, have, want, need, Tally::default())
}

pub fn worked(rf: &mut crate::romfs::Romfs, pk: &crate::modpack::Pack, on: bool, late: &mut Vec<Ot>) -> Res<Vec<String>> {
    if !on {
        return Ok(Vec::new());
    }
    let d: D = D::load()?;
    let root: std::path::PathBuf = pk.work.join("romfs");
    let (outs, t): (Vec<Ot>, Tally) = crate::staging::with_staged(&root, |disk| {
        let have = |p: &str| -> Option<Vec<u8>> { late.iter().rev().find(|x| x.path == p).map(|x| x.z.clone()).or_else(|| disk(p)) };
        stage(rf, &have, &d)
    })?;
    crate::difficulty::merge(late, outs);
    Ok(vec![format!("Gold Skulltula Soul: {} Gold Skulltulas wait for the soul in {} maps ({} as their own presence, {} under {} formulas that keep their old condition).", t.plain + t.exp, t.maps, t.plain, t.exp, t.formulas)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hundred_gold_skulltula_actors_are_all_named_and_have_map_files() {
        let d: D = D::load().unwrap();
        let s: Tree<u64, Vec<String>> = spots(&d).unwrap();
        assert_eq!(s.len(), crate::gold_souls::COUNT);
        let n: usize = s.values().map(|f| f.len()).sum();
        println!("GOLD lock: {} actors in {} (map file, actor) pairs", s.len(), n);
        assert!(n >= s.len());
        for x in ["LW GS Above Theater", "ZR GS Tree", "Colossus GS Tree", "Colossus GS Hill"] {
            for h in crate::slice::skull_names::hashes(&d, x) {
                assert!(s.contains_key(&h), "{x} {h}");
            }
        }
        for loc in d.cat.locs.iter().filter(|l| l.kind == crate::slice::skulls::KIND) {
            for r in &loc.refs {
                assert!(s.contains_key(&r.hash), "{}", loc.name);
            }
        }
    }
}
