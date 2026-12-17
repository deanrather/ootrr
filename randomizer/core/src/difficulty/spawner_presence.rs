use std::collections::{BTreeMap as Tree, HashMap as Map};

use crate::byml::{Byml as By, Node as Nd};
use crate::difficulty::enemy_presence::{commit, put, Tally, Want};
use crate::difficulty::extras::{files, raw, EXT};
use crate::enemy_rando::write::BANC;
use crate::enemy_souls::{souls, Mode};
use crate::error::{Error as E, Res};
use crate::placement::hash_of as hof;
use crate::qol::Have as Hv;
use crate::romfs::Romfs as Rf;
use crate::staging::Out as Ot;

pub const AREA: &str = "StalchildAutoPlacementArea";
pub const KIND: &str = "Stalchild";

pub fn spots(rf: &mut Rf, have: Hv) -> Res<Tree<u64, Vec<String>>> {
    let mut all: Tree<u64, Vec<String>> = Tree::new();
    let key: &[u8] = AREA.as_bytes();
    for file in files(rf)?.into_iter().filter(|f| f.ends_with(EXT)) {
        let (b, _): (Vec<u8>, Option<u32>) = raw(rf, have, &file)?;
        if !b.windows(key.len()).any(|w| w == key) {
            continue;
        }
        let y: By = By::parse(&b)?;
        let Some(acts) = y.root.get("Actors").and_then(Nd::as_arr) else {
            continue;
        };
        for a in acts.iter().filter(|a| a.get("Gyaml").and_then(Nd::as_str) == Some(AREA)) {
            let h: u64 = hof(a).ok_or_else(|| E::Msg(format!("enemy souls: a {AREA} in {file} has no hash")))?;
            all.entry(h).or_default().push(file.clone());
        }
    }
    Ok(all)
}

pub fn soul(mode: Mode, file: &str) -> Res<String> {
    let b: Option<&crate::boss_souls::Boss> = if mode.regional() { souls::region_for_map(file.strip_prefix(BANC).unwrap_or(file)) } else { souls::of_suffix(KIND) };
    b.map(|b| b.flag.to_string()).ok_or_else(|| E::Msg(format!("enemy souls: no soul for the {AREA} in {file}")))
}

pub fn stage(rf: &mut Rf, have: Hv, mode: Mode) -> Res<(Vec<Ot>, Tally)> {
    if !mode.on() {
        return Ok((Vec::new(), Tally::default()));
    }
    let mut want: Want = Tree::new();
    let mut need: Map<String, Option<usize>> = Map::new();
    for (h, fs) in spots(rf, have)? {
        let id: String = format!("{AREA}/{h:016x}");
        for f in &fs {
            put(&mut want, f, h, &id, &soul(mode, f)?)?;
        }
        need.insert(id, Some(fs.len()));
    }
    commit(rf, have, want, need, Tally::default())
}

pub fn note(t: &Tally) -> String {
    format!("Enemy souls: {} Stalchild night areas wait for their soul in {} map files.", t.plain + t.exp, t.files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::enemy_presence::{exp_name, old_terms, presence, KEY, KEYS};
    use crate::difficulty::{self as dm, Opts};
    use crate::enemy_souls::souls::FLAG_PREFIX as FP;

    fn game() -> Option<Rf> {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            eprintln!("OOTRR_ROMFS is not set: this game-file test is skipped");
            return None;
        };
        Some(Rf::open(std::path::Path::new(&root)).unwrap())
    }

    fn none(_: &str) -> Option<Vec<u8>> {
        None
    }

    fn acts(rf: &mut Rf, outs: &[Ot], file: &str) -> Vec<Nd> {
        let o: &Ot = outs.iter().find(|o| o.path == file).unwrap_or_else(|| panic!("{file} not written"));
        let y: By = By::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
        y.root.get("Actors").and_then(Nd::as_arr).unwrap().to_vec()
    }

    fn wanted(list: &By, was: &Nd, f: &str) -> Nd {
        match was.get(KEY) {
            None => presence(f),
            Some(p) => presence(&exp_name(f, &old_terms(list, p).unwrap().0)),
        }
    }

    fn areas_carry(rf: &mut Rf, outs: &[Ot], mode: Mode) -> usize {
        let list: By = rf.read_byml(crate::chest_slot::LIST).unwrap();
        let mut n: usize = 0;
        for (h, fs) in spots(rf, &none).unwrap() {
            for f in &fs {
                let was: Vec<Nd> = rf.read_byml(f).unwrap().root.get("Actors").and_then(Nd::as_arr).unwrap().to_vec();
                let a: Nd = acts(rf, outs, f).into_iter().find(|a| hof(a) == Some(h)).unwrap();
                let w: &Nd = was.iter().find(|a| hof(a) == Some(h)).unwrap();
                let fl: String = soul(mode, f).unwrap();
                assert_eq!(a.get(KEY), Some(&wanted(&list, w, &fl)), "{f} {h:016x} {mode:?}");
                let mut back: Nd = a.clone();
                match w.get(KEY) {
                    Some(p) => back.set(KEY, p.clone()),
                    None => back.remove(KEY),
                };
                assert_eq!(&back, w, "{f} {h:016x}: more than the presence changed");
                n += 1;
            }
        }
        n
    }

    #[test]
    fn feat_with_enemy_souls_off_no_stalchild_night_area_changes() {
        let Some(mut rf) = game() else {
            return;
        };
        let (outs, t): (Vec<Ot>, Tally) = stage(&mut rf, &none, Mode::Off).unwrap();
        assert!(outs.is_empty());
        assert_eq!(t, Tally::default());
        let mut notes: Vec<String> = Vec::new();
        dm::stage_planned(&mut rf, &Opts::default(), &none, "s", &[], &mut notes, &mut false, false).unwrap();
        assert!(!notes.iter().any(|n| n.contains("Stalchild night areas")), "{notes:?}");
    }

    #[test]
    fn feat_every_stalchild_night_area_waits_for_the_stalchild_soul_or_its_region_soul() {
        let Some(mut rf) = game() else {
            return;
        };
        let s: Tree<u64, Vec<String>> = spots(&mut rf, &none).unwrap();
        let pairs: usize = s.values().map(|f| f.len()).sum();
        let files: std::collections::BTreeSet<&String> = s.values().flatten().collect();
        println!("AREAS {} actors, {} (file, actor) pairs, files {:?}", s.len(), pairs, files);
        assert_eq!(pairs, 44);
        for mode in [Mode::Enemies, Mode::Regional] {
            let (outs, t): (Vec<Ot>, Tally) = stage(&mut rf, &none, mode).unwrap();
            assert_eq!(t.plain + t.exp, pairs);
            assert_eq!(areas_carry(&mut rf, &outs, mode), pairs);
            for f in &files {
                let fl: String = soul(mode, f).unwrap();
                assert_eq!(fl, if mode.regional() { souls::region_for_map("HyruleField").unwrap().flag } else { "Ootrr_EnemySoul_Stalchild" }, "{f}");
            }
            println!("AREAS {mode:?}: {}", note(&t));
            let have2 = |p: &str| -> Option<Vec<u8>> { outs.iter().find(|o| o.path == p).map(|o| o.z.clone()) };
            assert!(stage(&mut rf, &have2, mode).is_err(), "a second patch is refused");
        }
    }

    #[test]
    fn feat_a_built_map_keeps_its_enemy_souls_and_gains_the_night_area_souls() {
        let Some(mut rf) = game() else {
            return;
        };
        for mode in [Mode::Enemies, Mode::Regional] {
            let mut notes: Vec<String> = Vec::new();
            let outs: Vec<Ot> = dm::stage_planned_mode(&mut rf, &Opts::default(), &none, "s", &[], &mut notes, &mut false, mode).unwrap();
            let pairs: usize = spots(&mut rf, &none).unwrap().values().map(|f| f.len()).sum();
            assert_eq!(areas_carry(&mut rf, &outs, mode), pairs);
            assert_eq!(notes.iter().filter(|n| n.contains("Stalchild night areas")).count(), 1, "{notes:?}");
            let s: Tree<u64, Vec<String>> = spots(&mut rf, &none).unwrap();
            let mut both: usize = 0;
            for f in s.values().flatten().collect::<std::collections::BTreeSet<&String>>() {
                let enemies: usize = acts(&mut rf, &outs, f)
                    .iter()
                    .filter(|a| a.get("Gyaml").and_then(Nd::as_str) != Some(AREA))
                    .filter(|a| a.get(KEY).and_then(|p| p.get(KEYS[0])).and_then(Nd::as_str).is_some_and(|n| n.starts_with(FP)))
                    .count();
                println!("BOTH {mode:?} {f}: {enemies} enemies with a soul beside its night areas");
                both += usize::from(enemies > 0);
            }
            assert!(both > 0, "{mode:?}: no map holds both an enemy soul and a night area soul");
        }
    }
}
