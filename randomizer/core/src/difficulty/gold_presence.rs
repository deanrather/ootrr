use std::collections::{BTreeMap as Tree, HashMap as Map};

use crate::difficulty::enemy_presence::{commit, put, Tally, Want};
use crate::difficulty::gs_move::{plan_pool, Swap};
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

pub fn stage(rf: &mut crate::romfs::Romfs, have: Hv, d: &D, moved: &[Swap]) -> Res<(Vec<Ot>, Tally)> {
    let flag: String = crate::enemy_souls::souls::GOLD[0].flag.to_string();
    let mut want: Want = Tree::new();
    let mut need: Map<String, Option<usize>> = Map::new();
    let mut all: Tree<u64, Vec<String>> = spots(d)?;
    for s in moved {
        all.insert(s.vanilla.hash, vec![s.custom.file.clone()]);
    }
    for (h, files) in all {
        let id: String = format!("gs/{h:016x}");
        for file in &files {
            put(&mut want, file, h, &id, &flag)?;
        }
        need.insert(id, Some(files.len()));
    }
    commit(rf, have, want, need, Tally::default())
}

pub fn worked(rf: &mut crate::romfs::Romfs, pk: &crate::modpack::Pack, p: &crate::slice::support::Plan, seed: &str, late: &mut Vec<Ot>) -> Res<Vec<String>> {
    if !p.gold_souls {
        return Ok(Vec::new());
    }
    let d: D = D::load()?;
    let moved: Vec<Swap> = if p.difficulty.gs_move { plan_pool(seed)?.swaps } else { Vec::new() };
    let root: std::path::PathBuf = pk.work.join("romfs");
    let (outs, t): (Vec<Ot>, Tally) = crate::staging::with_staged(&root, |disk| {
        let have = |p: &str| -> Option<Vec<u8>> { late.iter().rev().find(|x| x.path == p).map(|x| x.z.clone()).or_else(|| disk(p)) };
        stage(rf, &have, &d, &moved)
    })?;
    crate::difficulty::merge(late, outs);
    Ok(vec![format!("Gold Skulltula Soul: all {} Gold Skulltulas wait for the soul ({} map entries in {} maps).", crate::gold_souls::COUNT, t.plain + t.exp, t.maps)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::byml::{Byml as By, Node as Nd};
    use crate::difficulty::enemy_presence::{in_soil, KEY, KEYS, SOIL};
    use crate::difficulty::extras::gyaml;
    use crate::difficulty::gs_move::{self, Plan};
    use crate::placement::hash_of;
    use crate::romfs::Romfs;

    const FOREST: &str = "Banc/KokiriForest/KokiriForest_Child_Static.bcett.byml.zs";

    #[test]
    fn feat_a_moved_gold_skulltula_waits_for_the_soul_in_the_map_and_its_stand_in_does_not() {
        let Some(mut rf) = ootrr_game::test_romfs::env_os().and_then(|p| Romfs::open(std::path::Path::new(&p)).ok()) else {
            return;
        };
        let d: D = D::load().unwrap();
        let gold: &str = crate::enemy_souls::souls::GOLD[0].flag;
        let bean = |p: &Plan| -> Option<u64> { p.swaps.iter().find(|s| s.vanilla.gimmick.as_deref() == Some(gs_move::SOIL)).map(|s| s.vanilla.hash) };
        let far = |p: &Plan| -> bool { p.swaps.iter().any(|s| s.custom.file.contains("_Dynamic")) };
        let seed: String = (0..500).map(|k| format!("gold-{k}")).find(|s| plan_pool(s).is_ok_and(|p| bean(&p).is_some() && far(&p) && p.swaps.iter().any(|x| x.custom.file.contains("Dodongo")))).unwrap();
        let plan: Plan = plan_pool(&seed).unwrap();
        let raw: Vec<u8> = rf.read_zs(crate::chest_slot::LIST).unwrap();
        let list: Vec<u8> = crate::zs::compress_raw(&crate::enemy_souls::flags::add_flags_gold(&raw, crate::enemy_souls::Mode::Off, true, &[]).unwrap(), None).unwrap();
        let flagged = |p: &str| -> Option<Vec<u8>> { if p == crate::chest_slot::LIST { Some(list.clone()) } else { None } };
        let outs: Vec<Ot> = gs_move::stage(&mut rf, &flagged, &seed).unwrap();
        let staged: Vec<Ot> = outs.clone();
        let after = |p: &str| -> Option<Vec<u8>> { staged.iter().find(|o| o.path == p).map(|o| o.z.clone()).or_else(|| flagged(p)) };
        let mut st: crate::settings::Settings = crate::settings::Settings::default();
        st.set(gs_move::SETTING, crate::settings::Value::Bool(true)).unwrap();
        st.set(crate::gold_souls::SETTING, crate::settings::Value::s(crate::gold_souls::ONE)).unwrap();
        let none: std::path::PathBuf = std::env::temp_dir().join("ootrr-gold-moved-no-such-folder");
        let pk: crate::modpack::Pack = crate::modpack::Pack { root: none.clone(), work: none };
        let mut late: Vec<Ot> = outs.clone();
        late.push(Ot { path: crate::chest_slot::LIST.to_string(), z: list.clone(), ..outs[0].clone() });
        let notes: Vec<String> = worked(&mut rf, &pk, &crate::slice::support::plan(&st).unwrap(), &seed, &mut late).unwrap();
        let away: std::collections::BTreeSet<u64> = plan.swaps.iter().map(|s| s.vanilla.hash).collect();
        let mut held: std::collections::BTreeSet<u64> = std::collections::BTreeSet::new();
        let (mut n, mut soil, mut fresh): (usize, usize, usize) = (0, 0, 0);
        for o in late.iter().filter(|o| o.path.ends_with(crate::difficulty::extras::EXT)) {
            let y: By = By::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            let was: By = rf.read_byml(&o.path).unwrap();
            let acts = |y: &By| -> Vec<Nd> { y.root.get("Actors").and_then(Nd::as_arr).unwrap().to_vec() };
            let old: std::collections::BTreeSet<u64> = acts(&was).iter().filter_map(hash_of).collect();
            for a in acts(&y) {
                let flag: String = a.get(KEY).and_then(|p| p.get(KEYS[0])).and_then(Nd::as_str).unwrap_or("").to_string();
                if gyaml(&a) == gs_move::SKULL {
                    assert!(flag.starts_with(gold), "{}: {flag}", o.path);
                    assert!(!away.contains(&hash_of(&a).unwrap()) || (flag == gold && a.get("Rails").is_none()), "{}: a moved one still waits for its old spot: {flag}", o.path);
                    held.insert(hash_of(&a).unwrap());
                    n += 1;
                    let lazy: bool = a.get(KEY).and_then(|p| p.get(KEYS[1])) == Some(&Nd::Bool(true));
                    assert_eq!(lazy, !in_soil(&a), "{}: only a Gold Skulltula in soft soil is not lazy", o.path);
                    soil += usize::from(in_soil(&a));
                    if hash_of(&a) == bean(&plan) {
                        assert!(a.get("Dynamic").and_then(|x| x.get(SOIL)).is_none(), "it left the soil");
                    }
                } else {
                    assert!(!flag.contains(gold), "{}: {} waits for the Gold Skulltula Soul", o.path, gyaml(&a));
                    fresh += usize::from(o.path == FOREST && gyaml(&a) == gs_move::DECOY && !old.contains(&hash_of(&a).unwrap()));
                }
            }
        }
        println!("GOLD MOVED {seed}: {} moved, {} held in {n} map entries, {soil} in soft soil, {fresh} stand-in in the Kokiri Forest soil", plan.swaps.len(), held.len());
        assert_eq!((held.len(), soil, fresh), (crate::gold_souls::COUNT, 9, 1));
        assert!(notes[0].contains(&format!("({n} map entries")), "{notes:?}");
        assert!(stage(&mut rf, &after, &d, &[]).is_err(), "a moved Gold Skulltula that is not followed fails the build");
    }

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
