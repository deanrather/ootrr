use std::collections::{BTreeMap as BM, BTreeSet as BS};
use std::fs;
use std::path::{Path as P, PathBuf as PB};

use crate::ainb::build::LINKED;
use crate::ainb::{audit, Ainb};
use crate::ap::saved;
use crate::byml::{Byml, Node};
use crate::chest_slot::LIST;
use crate::difficulty::respawn::gold::{feeds, twin_hash, upstream, FAMILY};
use crate::difficulty::respawn::killer::{FAMILY_PREFIX, GEN_PREFIX};
use crate::difficulty::respawn::logic::{CREATE, DEAD, INST, SET_INT_SUM};
use crate::difficulty::respawn::stage::{family_map, logic_path};
use crate::difficulty::respawn::{ON_DEFEAT, SETTING};
use crate::dungeon_fixes::{patch_bow_room, BOW_ROOM};
use crate::enemy_insanity::check::is_check;
use crate::enemy_insanity::give::{members, pick_hash};
use crate::enemy_rando::data::data;
use crate::gerudo_card::{multi_of, BOOL, OR};
use crate::modpack::Host;
use crate::placement::hash_of;
use crate::pots::DROP;
use crate::romfs::Romfs;
use crate::settings::{Settings, Value};
use crate::slice::data::Data;
use crate::slice::generate::{generate_data, GenOpts, Generated};
use crate::slice::skull_edit::SKULL;

const HEAD: &str = "Ootrr_Respawn";

struct Built {
    g: Generated,
    files: BM<String, Vec<u8>>,
}

fn real() -> Option<PB> {
    let p: PB = ootrr_game::test_romfs::path();
    if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
        eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
        return None;
    }
    Some(p)
}

fn every(dir: &P, out: &mut BM<String, Vec<u8>>, base: &P) {
    for e in fs::read_dir(dir).unwrap() {
        let p: PB = e.unwrap().path();
        if p.is_dir() {
            every(&p, out, base);
        } else {
            let k: String = p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/");
            out.insert(k, fs::read(&p).unwrap());
        }
    }
}

fn build(root: &P, respawn: Option<&str>, tag: &str) -> Built {
    let mut s: Settings = Settings::default();
    s.set(crate::enemy_insanity::plan::SETTING, Value::s("all")).unwrap();
    s.set(crate::slice::skulls::SETTING, Value::s(crate::slice::skulls::ALL)).unwrap();
    s.set(crate::gold_souls::SETTING, Value::s(crate::gold_souls::ONE)).unwrap();
    s.set("adult_trade_shuffle", Value::Bool(true)).unwrap();
    s.set("shuffle_pots", Value::s("all")).unwrap();
    s.set(crate::difficulty::MORE, Value::Int(1000)).unwrap();
    if let Some(v) = respawn {
        s.set(SETTING, Value::s(v)).unwrap();
    }
    let d: Data = Data::load().unwrap();
    let g: Generated = generate_data(&d, &s, "respawn whole", &GenOpts::default()).unwrap();
    let load: PB = std::env::temp_dir().join(format!("ootrr_respawn_{tag}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&load);
    let b: crate::slice::edit::Built = crate::slice::edit::build_for(&g.seed_file, root, &load, "respawn", Host::Hookshot).unwrap();
    let mut files: BM<String, Vec<u8>> = BM::new();
    let at: PB = b.root.join("romfs");
    every(&at, &mut files, &at);
    let _ = fs::remove_dir_all(&load);
    Built { g, files }
}

fn owners(y: &Byml, h: u64) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for g in y.root.get("AiGroups").and_then(Node::as_arr).unwrap_or(&[]) {
        for r in g.get("References").and_then(Node::as_arr).unwrap_or(&[]) {
            if r.get("Reference") == Some(&Node::U64(h)) {
                let module: &str = g.get("Logic").and_then(Node::as_str).unwrap();
                out.push((logic_path(module).unwrap(), r.get("Id").and_then(Node::as_str).unwrap().to_string()));
            }
        }
    }
    out
}

fn named(a: &Ainb, id: &str) -> Option<usize> {
    (0..a.els.len()).find(|&i| a.prop_str(i, INST) == Some(id))
}

fn dead_readers(a: &Ainb, el: usize) -> Vec<usize> {
    let plug: usize = (0..a.params[el].ioe[BOOL][3] as usize).find(|&p| a.out_word(el, BOOL, p).and_then(|w| a.pool.get(w & !LINKED)) == Some(DEAD)).unwrap();
    let mut out: Vec<usize> = Vec::new();
    for i in 0..a.els.len() {
        for g in a.input_ids(i, BOOL) {
            let x: crate::ainb::Input = a.input(BOOL, g).unwrap();
            let direct: bool = x.src == el as i16 && x.plug == plug as i16;
            if direct || (x.src <= -100 && multi_of(a, i).contains(&(el as u16, plug as u16))) {
                out.push(i);
            }
        }
    }
    out
}

fn unlisted(a: &Ainb) -> BS<String> {
    let spots: BM<u16, usize> = (0..a.els.len()).filter_map(|i| a.query_pos(i).map(|p| (p as u16, i))).collect();
    let mut out: BS<String> = BS::new();
    for i in 0..a.els.len() {
        let listed: Vec<u16> = a.queries_listed(i);
        for q in a.queries_read(i).into_iter().filter(|q| !listed.contains(q)) {
            out.insert(format!("{i} {} {:?} reads {} {}", a.el_name(i), a.prop_str(i, INST), spots[&q], a.el_name(spots[&q])));
        }
    }
    out
}

fn rows(list: &Byml, kind: &str) -> BS<u32> {
    list.root.get("Data").and_then(|x| x.get(kind)).and_then(Node::as_arr).unwrap().iter().filter_map(|r| match r.get("Hash") {
        Some(Node::U32(h)) => Some(*h),
        _ => None,
    }).collect()
}

#[test]
fn on_defeat_reads_the_enemy_item_graphs_and_gives_gold_skulltulas_a_twin_with_no_drop() {
    let Some(root) = real() else { return };
    let b: Built = build(&root, Some(ON_DEFEAT), "on");
    let mut rf: Romfs = Romfs::open(&root).unwrap();
    assert!(!b.files.keys().any(|k| k.starts_with(crate::difficulty::respawn::DIR) && b.files[k].is_empty()));
    let maps: BM<&String, Byml> = b.files.iter().filter(|(k, _)| k.starts_with("Banc/") && k.ends_with(".bcett.byml.zs")).map(|(k, z)| (k, Byml::parse(&rf.zs.decompress(z).unwrap()).unwrap())).collect();
    let fams: BM<String, String> = family_map().unwrap();

    let mut missing: BS<String> = BS::new();
    let mut wrong: Vec<String> = Vec::new();
    let mut graphs: usize = 0;
    for (k, z) in b.files.iter().filter(|(k, _)| k.starts_with("Logic/") && k.contains(HEAD)) {
        let a: Ainb = Ainb::parse(z).unwrap();
        assert!(audit(&a).is_empty(), "{k}: {:?}", audit(&a));
        for w in unlisted(&a) {
            missing.insert(format!("{k}: {w}"));
        }
        graphs += 1;
    }

    let checks: Vec<&String> = b.g.seed_file.placements.keys().filter(|l| is_check(l)).collect();
    let (mut spots, mut wired, mut twice): (usize, usize, Vec<String>) = (0, 0, Vec::new());
    for loc in &checks {
        for p in members(data().unwrap(), loc) {
            let h: u64 = p.hash.unwrap();
            for (f, y) in &maps {
                let actors: &[Node] = y.root.get("Actors").and_then(Node::as_arr).unwrap_or(&[]);
                let Some(enemy) = actors.iter().find(|a| hash_of(a) == Some(h)) else {
                    continue;
                };
                let homes: Vec<(String, String)> = owners(y, h);
                if homes.len() > 1 {
                    twice.push(format!("{loc} {h:016x} in {f}: {homes:?}"));
                }
                let picks: Vec<(String, String)> = owners(y, pick_hash(h));
                if picks.is_empty() {
                    continue;
                }
                spots += 1;
                let (path, pick_id): &(String, String) = &picks[0];
                let enemy_id: &String = &homes.iter().find(|o| &o.0 == path).unwrap_or_else(|| panic!("{loc}: the pickup's group lost the enemy")).1;
                let a: Ainb = Ainb::parse(&b.files[path]).unwrap();
                let Some(el) = named(&a, enemy_id) else {
                    panic!("{loc}: {path} has no node for {enemy_id}");
                };
                let readers: Vec<usize> = dead_readers(&a, el);
                let sets: usize = readers.iter().filter(|&&i| a.el_name(i) == SET_INT_SUM).count();
                if sets == 0 {
                    let kind: &str = enemy.get("Gyaml").and_then(Node::as_str).unwrap();
                    assert!(!fams.contains_key(kind), "{loc}: {kind} has no respawn wiring in {path}");
                    continue;
                }
                let others: Vec<usize> = readers.iter().copied().filter(|&i| a.el_name(i) != SET_INT_SUM).collect();
                if (sets, others.len()) != (1, 1) || a.el_name(others[0]) != OR {
                    wrong.push(format!("{loc}: {sets} set nodes and {:?} read raw Dead in {path}", others.iter().map(|&i| a.el_name(i)).collect::<Vec<_>>()));
                    continue;
                }
                let pick: usize = named(&a, pick_id).unwrap();
                let create: usize = a.find_in(pick, BOOL, CREATE).unwrap();
                if !upstream(&a, feeds(&a, BOOL, create)).contains(&others[0]) {
                    wrong.push(format!("{loc}: the pickup does not read the saved defeat in {path}"));
                }
                let vanilla: Option<Vec<u8>> = rf.read_opt(path).unwrap().map(|v| if path == BOW_ROOM { patch_bow_room(&v).unwrap() } else { v });
                let before: BS<String> = vanilla.map(|v| unlisted(&Ainb::parse(&v).unwrap())).unwrap_or_default();
                for w in unlisted(&a).difference(&before) {
                    missing.insert(format!("{path}: {w}"));
                }
                wired += 1;
            }
        }
    }
    eprintln!("respawn whole: {} enemy checks, {spots} pickups, {wired} read the saved defeat, {graphs} respawn graphs, {} enemies in two groups", checks.len(), twice.len());
    eprintln!("wrong {}: {wrong:#?}\nunlisted {}: {missing:#?}\ntwice: {twice:#?}", wrong.len(), missing.len());
    assert!(wrong.is_empty());
    assert!(missing.is_empty(), "{} nodes read a query they do not list: {missing:#?}", missing.len());
    assert!(twice.is_empty(), "{twice:?}");
    assert!(checks.is_empty() || wired > 0);

    let mut twins: BS<u64> = BS::new();
    for (f, y) in &maps {
        let actors: &[Node] = y.root.get("Actors").and_then(Node::as_arr).unwrap_or(&[]);
        for from in actors.iter().filter(|a| a.get("Gyaml").and_then(Node::as_str) == Some(SKULL)) {
            let t: u64 = twin_hash(hash_of(from).unwrap());
            let Some(twin) = actors.iter().find(|a| hash_of(a) == Some(t)) else {
                continue;
            };
            let d: &Node = twin.get("Dynamic").unwrap();
            assert!(d.get(DROP).is_none(), "{f}");
            assert_eq!(d.get("Drop__DropTable").and_then(Node::as_str), Some("None"), "{f}");
            assert!(twin.get("Presence").is_some(), "{f}: the twin ignores the soul");
            assert_eq!(twin.get("Presence"), from.get("Presence"), "{f}");
            assert_eq!(owners(y, t).len(), 1, "{f}");
            twins.insert(t);
        }
    }
    assert_eq!(twins.len(), 76);
    let list: Byml = Byml::parse(&rf.zs.decompress(&b.files[LIST]).unwrap()).unwrap();
    assert!(rows(&list, "Int").contains(&saved::hash(&format!("{GEN_PREFIX}{FAMILY}"))));
    assert!(rows(&list, "String64").contains(&saved::hash(&format!("{FAMILY_PREFIX}{SKULL}"))));
}

#[test]
fn the_default_choice_writes_no_respawn_graph_and_no_respawn_flag() {
    let Some(root) = real() else { return };
    let b: Built = build(&root, None, "off");
    assert!(!b.files.keys().any(|k| k.contains(HEAD)));
    let mut rf: Romfs = Romfs::open(&root).unwrap();
    let list: Byml = Byml::parse(&rf.zs.decompress(&b.files[LIST]).unwrap()).unwrap();
    let ints: BS<u32> = rows(&list, "Int");
    assert!(!family_map().unwrap().values().any(|f| ints.contains(&saved::hash(&format!("{GEN_PREFIX}{f}")))));
}
