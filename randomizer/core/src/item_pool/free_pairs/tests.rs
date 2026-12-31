use std::collections::HashMap as HM;
use std::fs;
use std::path::PathBuf as PB;

use super::*;
use crate::ainb::audit;
use crate::chest_slot::LIST;
use crate::difficulty::ambush::GROUPS as SHARED;
use crate::gerudo_card::multi_of;
use crate::item_pool::need::for_check;
use crate::item_pool::pair_logic::paired;
use crate::item_pool::pair_logic::tests::{Sim, World};
use crate::modpack::Host;
use crate::pickup_pack::pack_of;
use crate::pot_slice::scan::resets;
use crate::pot_slice::twin::logic::NAME;
use crate::pot_slice::twin::place::tests::{check_streams, Streams};
use crate::rsizetable::{Rst, TABLE_PATH};
use crate::settings::{Settings, Value};
use crate::slice::generate::{generate_data, GenOpts, Generated};
use crate::slice::support::plan;

const DAY: &str = "Logic/Gimmick_AllDay_Skulltula_115c.logic.module.ainb";
const NIGHT: &str = "Logic/Gimmick_Nighttime_Skulltula_Gold_Appear_05a9.logic.module.ainb";
const TOP: &str = "Test.Top";

#[derive(Default)]
pub(crate) struct Added {
    pub(crate) homes: BS<u64>,
    pub(crate) picks: BS<u64>,
    pub(crate) flags: BS<u32>,
}

pub(crate) fn added<'a>(d: &Data, locs: impl IntoIterator<Item = &'a str>) -> Added {
    let mut out: Added = Added::default();
    for loc in locs {
        for r in d.cat.by_name(loc).filter(|l| pu::is_world(l)).iter().flat_map(|l| &l.refs) {
            out.homes.insert(r.hash);
            out.picks.insert(alt_hash(r.hash));
            out.flags.insert(crate::ap::saved::hash(&format!("{FREE_HEAD}{:016x}", r.hash)));
        }
        if crate::slice::skulls::is_skull(d, loc) {
            for h in crate::slice::skull_names::hashes(d, loc) {
                out.homes.insert(h);
                out.picks.extend([alt_hash(h), alt_hash(h) ^ 2]);
                out.flags.extend(skull_flags(&format!("{SKULL_HEAD}{h:016x}")).iter().map(|f| crate::ap::saved::hash(f)));
            }
        }
    }
    out
}

pub(crate) fn added_by(d: &Data, seed: &crate::settings::seed::SeedFile) -> Added {
    let p: crate::slice::support::Plan = plan(&seed.settings().unwrap().settings).unwrap();
    added(d, seed.placements.iter().filter(|(l, i)| for_check(d, &p, seed, l, i).is_some()).map(|(l, _)| l.as_str()))
}

fn real() -> Option<PB> {
    let p: PB = ootrr_game::test_romfs::path();
    if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
        eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
        return None;
    }
    Some(p)
}

fn node(a: &Ainb, id: &str) -> usize {
    (0..a.els.len()).find(|&i| a.prop_str(i, NAME) == Some(id)).unwrap()
}

#[test]
fn feat_one_of_two_gold_skulltulas_appears_and_only_it_returns() {
    let Some(root) = real() else { return };
    let rf: Romfs = Romfs::open(&root).unwrap();
    for (path, of) in [(DAY, "Enemy_Skulltula_Gold_e916"), (NIGHT, "Enemy_Skulltula_Gold_9a42")] {
        let raw: Vec<u8> = rf.read(path).unwrap();
        let was: Ainb = Ainb::parse(&raw).unwrap();
        assert!(splits(&was, of), "{path}");
        let s: Skull = Skull { of: of.to_string(), id: "Second".to_string(), rule: NeedRule::UpgradeNotMaxed { top: TOP.to_string() }, first: "K.First".to_string(), second: "K.Second".to_string() };
        let a: Ainb = Ainb::parse(&build(&raw, "Logic/Gimmick_FreePair_0001.logic.module.ainb", std::slice::from_ref(&s)).unwrap()).unwrap();
        assert_eq!(audit(&a), Vec::<String>::new());
        assert_eq!(crate::ainb::title(&a), Some("Gimmick_FreePair_0001.logic.module"));
        assert!(build(&a.write().unwrap(), "Logic/x.ainb", &[s]).is_err(), "a skulltula splits once");
        for (full, first, second, want) in [(false, false, false, of), (true, false, false, "Second"), (true, true, false, of), (false, false, true, "Second"), (true, false, true, "Second"), (false, true, false, of)] {
            let mut w: World = World::default().bool(TOP, full).bool("K.First", first).bool("K.Second", second);
            let mut sim: Sim = Sim::new(&a, was.els.len());
            sim.spiders = true;
            for _ in 0..12 {
                sim.frame(&mut w);
                assert!(sim.made.len() < 2, "both appeared");
            }
            if path == NIGHT {
                let seen: Vec<bool> = multi_of(&a, 3).into_iter().filter(|m| m.0 as usize >= was.els.len()).map(|m| sim.bools[&(m.0 as usize, m.1 as usize)]).collect();
                assert_eq!(seen, [true, false], "the one that never appeared does not take the other away");
            }
            assert_eq!(sim.made.iter().map(String::as_str).collect::<Vec<&str>>(), [want], "{path} {full} {first} {second}");
            w.dead.insert(want.to_string());
            for _ in 0..4 {
                sim.frame(&mut w);
            }
            assert_eq!(sim.made.len(), 1);
            let key: &str = if want == of { "K.First" } else { "K.Second" };
            assert_eq!(w.bools.get(key), Some(&true), "{path}");
        }
        let web: usize = (0..a.els.len()).find(|&i| a.prop_str(i, NAME).is_some_and(|n| n.contains("SpiderWeb"))).unwrap();
        let x: Input = a.input(BOOL, a.find_in(web, BOOL, "Logic_Delete").unwrap()).unwrap();
        let from: Vec<(u16, u16)> = multi_of(&a, x.src as usize);
        assert_eq!(from, [(node(&a, of) as u16, 0), (node(&a, "Second") as u16, 0)], "the web falls with either");
    }
}

struct Mod {
    rf: Romfs,
    base: PB,
    load: PB,
}

impl Mod {
    fn read(&mut self, p: &str) -> Vec<u8> {
        let f: PB = self.base.join(p);
        if f.is_file() { self.rf.zs.decompress(&fs::read(f).unwrap()).unwrap() } else { self.rf.read_zs(p).unwrap() }
    }
}

impl std::ops::Drop for Mod {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.load);
    }
}

fn module_of(y: &Byml, h: u64) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for g in y.root.get("AiGroups").and_then(|a| a.as_arr()).unwrap_or(&[]) {
        for r in g.get("References").and_then(|r| r.as_arr()).unwrap() {
            if r.get("Reference") == Some(&Node::U64(h)) {
                out.push((g.get("Logic").and_then(|v| v.as_str()).unwrap().to_string(), r.get("Id").and_then(|v| v.as_str()).unwrap().to_string()));
            }
        }
    }
    out
}

fn shares(y: &Byml, h: u64) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (k, name) in SHARED.iter().enumerate() {
        for (i, g) in y.root.get(name).and_then(|a| a.as_arr()).unwrap_or(&[]).iter().enumerate() {
            if g.as_arr().unwrap().contains(&Node::U64(h)) {
                out.push((k, i));
            }
        }
    }
    out
}

#[test]
fn feat_ground_items_and_gold_skulltulas_of_a_built_seed_turn_into_rupees_when_not_needed() {
    let Some(root) = real() else { return };
    let d: Data = Data::load().unwrap();
    let mut s: Settings = Settings::default();
    s.set(pu::SETTING, Value::s("all")).unwrap();
    s.set("shuffle_skulltulas", Value::s(crate::slice::skulls::ALL)).unwrap();
    s.set(crate::item_pool::SETTING, Value::s("plentiful")).unwrap();
    let g: Generated = generate_data(&d, &s, "free pairs whole", &GenOpts::default()).unwrap();
    let load: PB = std::env::temp_dir().join(format!("ootrr_free_pairs_{}", std::process::id()));
    let _ = fs::remove_dir_all(&load);
    let b: crate::slice::edit::Built = crate::slice::edit::build_for(&g.seed_file, &root, &load, "free_pairs", Host::Hookshot).unwrap();
    let mut m: Mod = Mod { rf: Romfs::open(&root).unwrap(), base: b.root.join("romfs"), load };
    let p: crate::slice::support::Plan = plan(&s).unwrap();
    let list: Byml = Byml::parse(&m.read(LIST)).unwrap();
    let rows: HM<u64, i64> = resets(&list);
    let rst: Rst = Rst::parse(&m.read(TABLE_PATH)).unwrap();
    let mut maps: Vec<(String, Byml)> = Vec::new();
    for f in crate::placement::banc_files(&m.rf).unwrap() {
        if m.base.join(&f).is_file() {
            let y: Byml = Byml::parse(&m.read(&f)).unwrap();
            let mut hs: BS<u64> = BS::new();
            assert!(actors(&y).iter().filter_map(hash_of).all(|h| hs.insert(h)), "{f} holds a hash twice");
            maps.push((f, y));
        }
    }
    let graph = |m: &Mod, module: &str| -> Ainb {
        let path: String = file_of(module).unwrap();
        assert!(rst.get(&path).is_some(), "{path} has no size");
        let a: Ainb = Ainb::parse(&fs::read(m.base.join(path)).unwrap()).unwrap();
        assert_eq!(audit(&a), Vec::<String>::new());
        a
    };
    let (mut frees, mut plains, mut spiders, mut guarded): (usize, usize, usize, usize) = (0, 0, 0, 0);
    for (loc, item) in &g.seed_file.placements {
        let need: bool = for_check(&d, &p, &g.seed_file, loc, item).is_some();
        if let Some(l) = d.cat.by_name(loc).filter(|l| pu::is_world(l)) {
            for r in &l.refs {
                let hits: Vec<&(String, Byml)> = maps.iter().filter(|(_, y)| find(y, alt_hash(r.hash)).is_some()).collect();
                if !need {
                    assert!(hits.is_empty(), "{loc} ({item}) is not split");
                    plains += 1;
                    continue;
                }
                for (f, y) in hits {
                    let (one, two): (&Node, &Node) = (find(y, r.hash).unwrap(), find(y, alt_hash(r.hash)).unwrap());
                    assert!(f.ends_with("_Static.bcett.byml.zs"), "{f}");
                    assert!(gyaml(two).starts_with("Obj_Rupee_"), "{loc}");
                    assert_ne!(gyaml(one), gyaml(two), "{loc}");
                    assert!(one.get(PRESENCE).is_some() && one.get(PRESENCE) == two.get(PRESENCE), "{loc}");
                    let (a, b): (Vec<(String, String)>, Vec<(String, String)>) = (module_of(y, r.hash), module_of(y, alt_hash(r.hash)));
                    assert_eq!((a.len(), b.len()), (1, 1), "{loc}");
                    assert_eq!(a[0].0, b[0].0, "{loc}");
                    let flag: String = one.get(PRESENCE).and_then(|x| x.get("FlagName")).and_then(|v| v.as_str()).unwrap().to_string();
                    assert!(paired(&graph(&m, &a[0].0)).contains(&(a[0].1.clone(), b[0].1.clone(), flag)), "{loc}");
                    assert_eq!(shares(y, r.hash), shares(y, alt_hash(r.hash)), "{loc}");
                    assert_eq!(rows.get(&alt_hash(r.hash)), Some(&24), "{loc}");
                    frees += 1;
                }
            }
        }
        if !crate::slice::skulls::is_skull(&d, loc) {
            continue;
        }
        for h in crate::slice::skull_names::hashes(&d, loc) {
            let hits: Vec<&(String, Byml)> = maps.iter().filter(|(_, y)| find(y, alt_hash(h)).is_some()).collect();
            assert!(need || hits.is_empty(), "{loc} ({item}) is not split");
            guarded += usize::from(need && hits.is_empty());
            for (_, y) in hits {
                let two: &Node = find(y, alt_hash(h)).unwrap();
                assert_eq!((gyaml(find(y, h).unwrap()), gyaml(two)), (SKULL, SKULL));
                let kit: String = two.get("Dynamic").and_then(|x| x.get(DROP)).and_then(|v| v.as_str()).unwrap().to_string();
                assert!(kit.starts_with("Obj_Rupee_") && m.base.join(pack_of(&kit)).is_file(), "{loc} {kit}");
                let (a, b): (Vec<(String, String)>, Vec<(String, String)>) = (module_of(y, h), module_of(y, alt_hash(h)));
                assert_eq!((a.len(), b.len()), (1, 1), "{loc}");
                assert_eq!(a[0].0, b[0].0, "{loc}");
                let ai: Ainb = graph(&m, &a[0].0);
                assert!(splits(&ai, &a[0].1) && splits(&ai, &b[0].1), "{loc}");
                assert!(!shares(y, h).is_empty() && shares(y, h) == shares(y, alt_hash(h)), "{loc} leaves the map with its twin");
                for k in [alt_hash(h), alt_hash(h) ^ 2] {
                    assert_eq!(rows.get(&k), Some(&24), "{loc}");
                }
                spiders += 1;
            }
        }
    }
    let mut st: Streams = Streams::default();
    for (f, y) in &maps {
        let was: Byml = m.rf.read_byml(f).unwrap();
        check_streams(f, y, &was, crate::item_pool::pair_logic::BASE, &|id| id.starts_with("Obj_Rupee_"), &mut st);
    }
    eprintln!("free pairs whole: {st:?}");
    assert!(st.apart > 0 && st.rows > 0 && st.lone < 2.0, "{st:?}");
    let asks: usize =g.seed_file.placements.iter().filter(|(l, i)| (d.cat.by_name(l).is_some_and(pu::is_world) || crate::slice::skulls::is_skull(&d, l)) && for_check(&d, &p, &g.seed_file, l, i).is_some_and(|s| matches!(s.rule, NeedRule::HasEmptyBottle { .. }))).count();
    let formula: u32 = crate::ap::saved::hash(crate::item_pool::need::EMPTY_BOTTLE);
    let formulas: &[Node] = list.root.get("Data").and_then(|x| x.get("BoolExp")).and_then(|x| x.as_arr()).unwrap();
    assert!(asks > 0 && formulas.iter().any(|r| r.get("Hash") == Some(&Node::U32(formula))), "{asks} spots ask for an empty bottle");
    eprintln!("free pairs whole: {asks} spots ask for an empty bottle");
    eprintln!("free pairs whole: {frees} ground pairs, {plains} plain ground items, {spiders} skulltula pairs, {guarded} skulltulas with the get guard");
    assert!(frees > 5 && plains > 0 && spiders > 5 && guarded > 0, "{frees} {plains} {spiders} {guarded}");
}
