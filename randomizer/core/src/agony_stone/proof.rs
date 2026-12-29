use std::collections::{BTreeMap as BM, BTreeSet as BS};
use std::path::{Path as P, PathBuf as PB};

use super::*;
use crate::ainb::Ainb as Ai;
use crate::bfevfl::{Bf, Kind as Kd, Val as Vl};
use crate::byml::{Byml as By, Node as Nd};
use crate::pickup_pack::pack_of;
use crate::sarc::{self, Entry as En};
use crate::settings::menu::{control, IN_DEV};
use crate::settings::{schema, Setting as Se, Value as V};
use crate::slice::edit::Built as Bu;
use crate::slice::fill::vanilla_place as vp;
use crate::slice::generate::{generate_data as gd, GenOpts as GO, Generated as Gn};
use crate::slice::logic::world_with as ww;
use crate::slice::support::plan as pl;

fn yes() -> St {
    let mut s: St = St::default();
    s.set(SETTING, V::Bool(true)).unwrap();
    s
}

fn romfs() -> Option<PB> {
    let r: PB = ootrr_game::test_romfs::path();
    if r.join("Pack").join("ZsDic.pack.zs").is_file() {
        return Some(r);
    }
    eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", r.display());
    None
}

fn homes(g: &Gn) -> Vec<String> {
    g.seed_file.placements.iter().filter(|(_, i)| i.as_str() == ITEM).map(|(l, _)| l.clone()).collect()
}

fn text_of<'a>(n: &'a Nd, k: &str) -> &'a str {
    n.get(k).and_then(Nd::as_str).unwrap_or("")
}

#[test]
fn agony_stone_is_off_by_default_and_the_default_string_is_unchanged() {
    let s: St = St::default();
    let mut bad: Vec<String> = Vec::new();
    assert!(!read(&s, &mut bad) && bad.is_empty() && !on(&s).unwrap());
    assert_eq!(s.encode().unwrap(), "OOTRR1-EYAQCJYBAEZQCAKOAEBGSAIAQ4AQCAH2AEAQB35B");
    let mut off: St = St::default();
    off.set(SETTING, V::Bool(false)).unwrap();
    assert_eq!(off.encode().unwrap(), s.encode().unwrap());
    let t: String = yes().encode().unwrap();
    assert_ne!(t, s.encode().unwrap());
    assert!(on(&St::decode(&t).unwrap().settings).unwrap());
    assert!(notes(false).is_empty() && notes(true).len() == 1);
}

#[test]
fn agony_stone_number_is_unique_and_not_retired_and_its_text_is_short() {
    let x: &Se = schema().get(SETTING).unwrap();
    assert_eq!((x.num, NUM), (773, 773));
    assert_eq!(schema().settings.iter().filter(|y| y.num == NUM).count(), 1);
    assert!(crate::settings::list::retired_num(NUM).is_none() && !crate::settings::list::retired_id(SETTING));
    assert_eq!(x.tip, TIP);
    assert!(TIP.split_whitespace().count() < 50);
    let said: Vec<&str> = gem::TEXTS.iter().map(|t| t.1).chain([TIP, LABEL, NOTE]).collect();
    assert!(said.iter().all(|t| !t.contains(';')));
    assert_eq!(control(SETTING).map(|c| (c.page.id, c.page.heading)), Some(("agony_stone", IN_DEV)));
}

#[test]
fn agony_stone_kept_at_its_own_reward_still_checks_which_gem_is_owned() {
    let off: D = D::load().unwrap();
    let on: D = with(D::load().unwrap(), true);
    let wrapped = |d: &D| -> Vec<(u32, &'static str)> {
        let empty: Sf = Sf::new("t", &St::default(), &d.scan.game, BM::new()).unwrap();
        let gs: Vec<crate::progressive::Grant> = crate::slice::flow_wrap::grants(d, &empty, &BS::new(), &BM::new());
        gs.iter().filter(|g| g.family == FAMILY).map(|g| (u32::try_from(g.index).unwrap(), g.family)).collect()
    };
    let index: u32 = u32::try_from(off.flow.by_name(HOME).unwrap().edits[0].index).unwrap();
    assert!(wrapped(&off).is_empty());
    assert_eq!(wrapped(&on), vec![(index, FAMILY)]);
    assert!(off.flow_ok(HOME) && on.flow_ok(HOME));
}

#[test]
fn agony_stone_off_places_the_same_items_as_the_default_and_on_adds_one_copy() {
    let d: D = D::load().unwrap();
    for n in 0..3 {
        let seed: String = format!("agony stone {n}");
        let a: Gn = gd(&d, &St::default(), &seed, &GO::default()).unwrap();
        let mut s: St = St::default();
        s.set(SETTING, V::Bool(false)).unwrap();
        let b: Gn = gd(&d, &s, &seed, &GO::default()).unwrap();
        assert_eq!(a.seed_file.placements, b.seed_file.placements);
        assert_eq!(a.report, b.report);
        assert_eq!(homes(&a).len(), 1);
        let c: Gn = gd(&d, &yes(), &seed, &GO::default()).unwrap();
        assert_eq!(homes(&c).len(), 2);
        assert_eq!(c.seed_file.placements.len(), a.seed_file.placements.len());
        assert!(c.report.contains(LABEL));
    }
}

#[test]
fn agony_stone_takes_the_place_of_one_junk_item_or_refuses() {
    let d: D = with(D::load().unwrap(), true);
    let p: Pl = pl(&yes()).unwrap();
    let w: WO = ww(&d, &p.logic()).unwrap();
    let v: PM = vp(&w, &d).unwrap();
    let mut b: PM = v.clone();
    assert_eq!(pool(&d, &w, &p, &w.real, &mut b).unwrap().len(), 1);
    let moved: Vec<LI> = (0..w.locs.len()).filter(|l| b.get(*l) != v.get(*l)).collect();
    assert_eq!(moved.len(), 1);
    assert_eq!(b.get(moved[0]), w.item(ITEM));
    let mut none: PM = v.clone();
    let e: String = pool(&d, &w, &p, &[], &mut none).unwrap_err().to_string();
    assert!(e.contains("no junk item"), "{e}");
    assert!((0..w.locs.len()).all(|l| none.get(l) == v.get(l)));
    let mut off: PM = v.clone();
    assert!(pool(&d, &w, &pl(&St::default()).unwrap(), &[], &mut off).unwrap().is_empty());
}

#[test]
fn agony_stone_starting_with_the_first_leaves_one_copy_to_find() {
    let d: D = D::load().unwrap();
    let mut s: St = yes();
    s.set("starting_items", V::Set(vec!["stone_of_agony".to_string()])).unwrap();
    let g: Gn = gd(&d, &s, "agony stone at the start", &GO::default()).unwrap();
    assert_eq!(homes(&g).len(), 1);
}

#[test]
fn agony_stone_is_two_tiers_only_when_on_and_then_never_fits_a_double_spot() {
    let off: D = D::load().unwrap();
    let on: D = with(D::load().unwrap(), true);
    assert_eq!(off.family(ITEM), None);
    assert_eq!(on.family(ITEM), Some(FAMILY));
    let twin: &str = off.cat.locs.iter().map(|l| l.name.as_str()).find(|n| crate::slice::copies::copies(&off, n) > 1).unwrap();
    assert!(crate::slice::copies::fits(&off, twin, ITEM));
    assert!(!crate::slice::copies::fits(&on, twin, ITEM));
    assert!(crate::slice::copies::fits(&on, twin, "Boomerang"));
    assert_eq!(crate::tier_chain::of(FAMILY, 2).iter().filter(|s| matches!(s, crate::tier_chain::Step::Ask { .. })).count(), 1);
    assert_eq!(crate::tier_chain::resolve(&crate::tier_chain::of(FAMILY, 2), &[false, false]), Some(0));
    assert_eq!(crate::tier_chain::resolve(&crate::tier_chain::of(FAMILY, 2), &[true, false]), Some(1));
    assert!(!crate::pickup_tiers::replays(FIRST));
}

fn build(g: &Gn, r: &P, name: &str) -> (Bu, PB) {
    let load: PB = PB::from(env!("CARGO_MANIFEST_DIR")).join("../../target").join(name);
    let _ = std::fs::remove_dir_all(&load);
    let b: Bu = crate::slice::edit::build_for(&g.seed_file, r, &load, "ootrr-agony", crate::modpack::Host::Longshot).unwrap();
    (b, load)
}

fn read_zs(rf: &mut Rf, p: &P) -> Vec<u8> {
    rf.zs.decompress(&std::fs::read(p).unwrap()).unwrap()
}

fn uncredited(rf: &mut Rf, root: &P) -> (usize, Vec<String>) {
    let mut seen: usize = 0;
    let mut lost: Vec<String> = Vec::new();
    for e in std::fs::read_dir(root.join("Event/EventFlow")).unwrap() {
        let p: PB = e.unwrap().path();
        let raw: Vec<u8> = read_zs(rf, &p);
        if !raw.windows(SECOND.len()).any(|w| w == SECOND.as_bytes()) {
            continue;
        }
        let b: Bf = Bf::parse(&raw).unwrap();
        for f in &b.flows {
            for ev in f.events.iter().filter(|ev| gem::gives(f, &ev.kind)) {
                seen += 1;
                let next: u16 = match &ev.kind {
                    Kd::Action { next, .. } | Kd::Sub { next, .. } => *next,
                    _ => crate::bfevfl::flow::NONE,
                };
                let ok: bool = f.events.get(usize::from(next)).is_some_and(|x| matches!(&x.kind, Kd::Action { params: Some(c), .. } if c.items.iter().any(|(_, v)| matches!(v, Vl::Str(s) if s == FLAG))));
                if !ok {
                    lost.push(format!("{} {}", p.display(), ev.name));
                }
            }
            for ev in f.events.iter().filter(|ev| gem::sets(&ev.kind, FLAG)) {
                let Kd::Action { next, .. } = &ev.kind else {
                    continue;
                };
                let ok: bool = f.events.get(usize::from(*next)).is_some_and(|x| gem::sets(&x.kind, MODE));
                assert!(ok, "{} {} does not start Treasure mode", p.display(), ev.name);
            }
        }
    }
    (seen, lost)
}

fn hooked(rf: &mut Rf, root: &P) {
    for path in gem::shared() {
        let raw: Vec<u8> = read_zs(rf, &root.join(&path));
        let b: Bf = Bf::parse(&raw).unwrap();
        let asks: usize = b.flows.iter().flat_map(|f| &f.events).filter(|e| matches!(&e.kind, Kd::Switch { params: Some(c), .. } if c.items.iter().any(|(_, v)| matches!(v, Vl::Str(s) if s == SECOND)))).count();
        assert!(asks > 0, "{path} never asks for the second gem");
        for f in [FLAG, MODE] {
            assert!(raw.windows(f.len()).any(|w| w == f.as_bytes()), "{path} never sets {f}");
        }
    }
}

fn rows_of(y: &By, k: &str) -> Vec<Nd> {
    y.root.get("Data").and_then(|x| x.get(k)).and_then(Nd::as_arr).unwrap().to_vec()
}

fn maps_of(y: &By) -> BM<String, Nd> {
    let Nd::Map(m) = &y.root else {
        panic!("the map table is not a map");
    };
    m.iter().cloned().collect()
}

fn id_of(n: &Nd) -> u64 {
    let Some(Nd::U64(h)) = n.get("InstanceID") else {
        panic!("an instance id is not a u64: {n:?}");
    };
    *h
}

fn bits(n: &Nd, k: &str) -> Vec<u32> {
    let v: &[Nd] = n.get(k).and_then(Nd::as_arr).unwrap();
    v.iter().map(|x| if let Nd::F32(f) = x { f.to_bits() } else { panic!("{k} is not made of floats") }).collect()
}

type Golds = BM<(String, u64), (Vec<u32>, Vec<Nd>)>;

fn golds(rf: &mut Rf, root: &P, exps: &BM<u64, Nd>) -> Golds {
    let mut out: Golds = BM::new();
    for f in crate::difficulty::extras::files(rf).unwrap() {
        let p: PB = root.join(&f);
        if !p.is_file() {
            continue;
        }
        let raw: Vec<u8> = read_zs(rf, &p);
        if !raw.windows(mark::GOLD_EXP.len()).any(|w| w == mark::GOLD_EXP.as_bytes()) {
            continue;
        }
        let y: By = By::parse(&raw).unwrap();
        for a in y.root.get("Actors").and_then(Nd::as_arr).unwrap().iter().filter(|a| text_of(a, "Gyaml") == mark::ACTOR) {
            let q: &Nd = a.get("Presence").unwrap();
            let name: &str = text_of(q, "FlagName");
            if !name.starts_with(mark::GOLD_EXP) {
                continue;
            }
            assert_eq!((q.get("IsCheckLazy"), q.get("IsNegation")), (Some(&Nd::Bool(true)), Some(&Nd::Bool(false))));
            let terms: Vec<Nd> = exps[&u64::from(crate::flags::hash_name(name))].get("Values").and_then(Nd::as_arr).unwrap().to_vec();
            let id: u64 = u64::from_str_radix(&name[mark::GOLD_EXP.len() + 1..], 16).unwrap();
            let skull: &Nd = y.root.get("Actors").and_then(Nd::as_arr).unwrap().iter().find(|a| crate::placement::hash_of(a) == Some(id)).unwrap();
            assert!(text_of(skull, "Gyaml").starts_with(mark::SKULL), "{f} {name}");
            let (x, z): ([f32; 3], [f32; 3]) = (crate::difficulty::ambush::vec3(skull, "Translate").unwrap(), crate::difficulty::ambush::vec3(a, "Translate").unwrap());
            let far: f32 = x.iter().zip(&z).map(|(a, b)| (a - b).powi(2)).sum::<f32>().sqrt();
            if far > 1.0 {
                println!("AGONY OFFSET {f} {name}: the game lists it {far} from its Skulltula");
            }
            let key: (String, u64) = (crate::enemy_rando::gate_lock::map_of(&f).to_string(), crate::placement::hash_of(a).unwrap());
            assert!(out.insert(key, (bits(a, "Translate"), terms)).is_none(), "{f}");
        }
    }
    out
}

fn unsigned(n: &Nd) -> Nd {
    let mut out: Nd = n.clone();
    out.remove(mark::SIGNS);
    for f in out.get_mut("Floor").and_then(Nd::as_arr_mut).into_iter().flatten() {
        f.remove(mark::SIGNS);
    }
    out
}

fn signed(rf: &mut Rf, root: &P, table: &crate::rsizetable::Rst, ids: &BS<(String, u64)>, list: &By, gold: &Golds) {
    let raw: Vec<u8> = read_zs(rf, &root.join(mark::MAPS));
    let old: BM<String, Nd> = maps_of(&rf.read_byml(mark::MAPS).unwrap());
    let new: BM<String, Nd> = maps_of(&By::parse(&raw).unwrap());
    let before: u32 = crate::rsizetable::load(rf).unwrap().get(mark::MAPS).unwrap();
    assert!(table.get(mark::MAPS).unwrap() > before);
    assert!(old.keys().eq(new.keys()));
    let mut hung: BM<(String, u64), Vec<u32>> = BM::new();
    for (f, h) in ids {
        let y: By = By::parse(&read_zs(rf, &root.join(f))).unwrap();
        let a: &Nd = y.root.get("Actors").and_then(Nd::as_arr).unwrap().iter().find(|a| crate::placement::hash_of(a) == Some(*h)).unwrap();
        assert!(hung.insert((crate::enemy_rando::gate_lock::map_of(f).to_string(), *h), bits(a, "Translate")).is_none());
    }
    let mut seen: usize = 0;
    let mut met: BS<(String, u64)> = BS::new();
    let (mut kept, mut boxed): (usize, usize) = (0, 0);
    for (name, was) in &old {
        let now: &Nd = &new[name];
        let (a, b): (Vec<&Nd>, Vec<&Nd>) = (mark::signs(was), mark::signs(now));
        assert!(b.len() <= mark::CAP.max(a.len()), "{name} follows {} spots", b.len());
        for (s, t) in a.iter().zip(&b) {
            let dead: String = crate::debug_names::skull_flag(id_of(s));
            if s == t {
                println!("AGONY KEPT {name}: {:016x}, flag known: {}", id_of(s), spots::is_bool(list, &dead));
                kept += 1;
                continue;
            }
            let own: (String, u64) = (name.clone(), id_of(t));
            let field: (String, u64) = (format!("{}_{}", mark::FIELD, name.rsplit('_').next().unwrap()), own.1);
            let key: (String, u64) = if gold.contains_key(&own) { own } else { field };
            let (at, terms): &(Vec<u32>, Vec<Nd>) = &gold[&key];
            assert!(spots::is_bool(list, &dead));
            assert_eq!(terms, &mark::gold_formula(&dead), "{name}");
            assert_eq!(at, &bits(s, "Trans"), "{name}");
            let mut want: Nd = (*s).clone();
            boxed += usize::from(s.get(mark::IN_BOX) == Some(&Nd::Bool(true)));
            want.set(mark::ID, Nd::U64(key.1));
            want.set(mark::IN_BOX, Nd::Bool(true));
            assert_eq!(*t, &want, "{name} changed more than the target of a spot");
            met.insert(key);
        }
        for s in &b[a.len()..] {
            assert_eq!((s.get("IsInBox"), s.get("IsUseOriginTrans")), (Some(&Nd::Bool(true)), Some(&Nd::Bool(false))));
            assert_eq!(bits(s, "OriginTrans"), vec![0; 3]);
            assert_eq!(hung.get(&(name.clone(), id_of(s))), Some(&bits(s, "Trans")), "{name} follows a spot with no marker");
            seen += 1;
        }
        if b.len() > a.len() {
            println!("AGONY SPOTS {name}: {} vanilla, {} added, {} of 16", a.len(), b.len() - a.len(), b.len());
        }
        assert_eq!(unsigned(now), unsigned(was), "{name} changed outside its followed spots");
    }
    assert_eq!(seen, ids.len(), "a marker has no followed spot");
    assert_eq!(met, gold.keys().cloned().collect::<BS<(String, u64)>>(), "a Skulltula marker has no followed spot");
    assert_eq!((met.len(), kept), (114, 0), "a Skulltula of the game still reacts in both modes");
    println!("AGONY SPOTS: {seen} added in all");
    println!("AGONY GOLDS: {} followed through a marker ({boxed} of them in a box before), {kept} left as they were", met.len());
}

fn moded(rf: &mut Rf, root: &P, table: &crate::rsizetable::Rst) {
    let vanilla: crate::rsizetable::Rst = crate::rsizetable::load(rf).unwrap();
    let grew = |p: &str| -> bool { table.get(p).is_some() && table.get(p) > vanilla.get(p) };
    let counter_bytes: Vec<u8> = std::fs::read(root.join(crate::qol::gear_cycle::COUNTER_FILE)).unwrap_or_default();
    assert!(!counter_bytes.windows(11).any(|w| w == b"Ootrr_Agony"), "the item menu graph still holds an agony flag");
    crate::flow_extra::entries::check(rf, root).unwrap();
    for flow in [dad::CURSED, dad::CURED] {
        let path: String = format!("Event/EventFlow/{flow}.bfevfl.zs");
        let b: Bf = Bf::parse(&read_zs(rf, &root.join(&path))).unwrap();
        let said: usize = b.flows[0].events.iter().filter(|e| dad::LABELS.iter().any(|l| e.kind.params().and_then(|c| c.get("MessageId")) == Some(&Vl::Str(dad::id(l))))).count();
        assert_eq!(said, dad::LABELS.len(), "{path}");
        assert!(grew(&path), "{path} has no room in the size table");
    }
    for l in crate::hints::languages(rf).unwrap() {
        let es: Vec<En> = sarc::parse(&read_zs(rf, &root.join(&l))).unwrap();
        let m: crate::msbt::Msbt = crate::msbt::parse(&sarc::get(&es, crate::npc_hints::SKULL_FILE).unwrap().data).unwrap();
        for k in dad::LABELS.iter().map(|k| k.to_string()).chain([dad::YES.0, dad::NO.0].map(|n| n.to_string())) {
            assert!(m.find(&k).is_some(), "{l} has no {k}");
        }
    }
    for g in mode::GEMS {
        let path: String = pack_of(g);
        let es: Vec<En> = sarc::parse(&read_zs(rf, &root.join(&path))).unwrap();
        let a: Ai = Ai::parse(&sarc::get(&es, mode::GEM_AI).unwrap().data).unwrap();
        assert!(crate::ainb::audit(&a).is_empty(), "{g}");
        assert!(a.find_els(crate::difficulty::saved_flags::PUT).is_empty(), "{g} writes a flag");
        assert!(grew(&path) && grew(mode::GEM_AI), "{g} has no room in the size table");
    }
}

fn source(a: &Ai, i: usize, k: usize, name: &str) -> usize {
    usize::try_from(a.input(k, a.find_in(i, k, name).unwrap()).unwrap().src).unwrap()
}

fn kids(a: &Ai, i: usize) -> Vec<(String, usize)> {
    a.params[i].group(2).iter().map(|p| (a.s(p.b).to_string(), p.a as usize)).collect()
}

#[test]
fn both_worn_agony_stones_turn_green_in_treasure_mode_and_keep_the_games_color_otherwise() {
    let Some(r) = romfs() else {
        return;
    };
    let mut rf: Rf = Rf::open(&r).unwrap();
    for g in mode::GEMS {
        let raw: Vec<u8> = rf.read_zs(&pack_of(g)).unwrap();
        let old: Vec<En> = sarc::parse(&raw).unwrap();
        let new: Vec<En> = sarc::parse(&mode::gem(&raw).unwrap()).unwrap();
        assert_eq!(old.len(), new.len());
        for e in old.iter().filter(|e| e.name != mode::GEM_AI) {
            assert_eq!(e.data, sarc::get(&new, &e.name).unwrap().data, "{g}: {}", e.name);
        }
        let a: Ai = Ai::parse(&sarc::get(&new, mode::GEM_AI).unwrap().data).unwrap();
        assert!(crate::ainb::audit(&a).is_empty(), "{g}: {:?}", crate::ainb::audit(&a));
        let before: Ai = Ai::parse(&sarc::get(&old, mode::GEM_AI).unwrap().data).unwrap();
        assert_eq!(crate::ainb::graft::root(&a), crate::ainb::graft::root(&before), "{g}: the game's own graph still runs");
        let paints: Vec<usize> = a.find_els(mode::PAINT);
        assert_eq!(paints.len(), 2);
        let (sel, _): (usize, usize) = a.parent_of(paints[1]).unwrap();
        assert_eq!(kids(&a, sel), vec![("True".to_string(), paints[1]), ("False".to_string(), paints[0])]);
        assert_eq!(a.in_str(source(&a, sel, 1, "Input"), "GameDataFullName"), Some(MODE));
        assert_eq!(a.el_name(source(&a, paints[0], 0, "S32")), "SelectorAgonyStone");
        let v: Vec<u8> = a.input(0, a.find_in(paints[1], 0, "S32").unwrap()).unwrap().val;
        assert_eq!(v, mode::GREEN.to_le_bytes());
        let shown: String = crate::ainb::show::show(&a);
        assert_eq!(shown.matches(&format!("prop str BlackboardKey = \"{}\"", mode::PAINT_KEY)).count(), 2);
    }
}

#[test]
fn agony_stone_markers_answer_to_one_mode_each() {
    let on = |f: &str| -> Nd { crate::bool_exp::tok(crate::bool_exp::OP_BOOL, Some(u64::from(crate::flags::hash_name(f)))) };
    let op = |o: u64| -> Nd { crate::bool_exp::tok(o, None) };
    let (and, not): (u64, u64) = (crate::bool_exp::OP_AND, crate::bool_exp::OP_NOT);
    assert_eq!(mark::formula("Got", None), vec![on(FLAG), on(MODE), op(and), on("Got"), op(not), op(and)]);
    assert_eq!(mark::formula("Got", Some(vec![on("Old")])), vec![on(FLAG), on(MODE), op(and), on("Got"), op(not), op(and), on("Old"), op(and)]);
    assert_eq!(mark::gold_formula("Dead"), vec![on(MODE), op(not), on("Dead"), op(not), op(and)]);
}

fn near(a: &[f32; 3], b: &[f32; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.001)
}

fn icons(rf: &mut Rf, root: &P, table: &crate::rsizetable::Rst) {
    let vanilla: crate::rsizetable::Rst = crate::rsizetable::load(rf).unwrap();
    for (o, (from, _)) in icon::stage(rf).unwrap().iter().zip(icon::files(FIRST)) {
        assert_eq!(std::fs::read(root.join(&o.path)).unwrap(), o.z, "{}", o.path);
        assert!(table.get(&o.path).is_some() && table.get(&o.path) == vanilla.get(&from), "{}", o.path);
    }
}

#[test]
fn the_treasure_gem_icon_is_amber_and_keeps_its_outline_and_its_shadow() {
    let Some(r) = romfs() else {
        return;
    };
    let mut rf: Rf = Rf::open(&r).unwrap();
    let outs: Vec<Ot> = icon::stage(&mut rf).unwrap();
    assert_eq!(outs.len(), 2);
    for ((x, (path, name)), (from, _)) in outs.iter().zip(icon::files(SECOND)).zip(icon::files(FIRST)) {
        assert_eq!(x.path, path);
        let raw: Vec<u8> = rf.zs.decompress(&x.z).unwrap();
        let was: Vec<u8> = rf.read_zs(&from).unwrap();
        assert_eq!(raw.len(), was.len());
        let t: crate::tex::bntx::Tex = crate::tex::bntx::parse(&raw).unwrap().remove(0);
        let o: crate::tex::bntx::Tex = crate::tex::bntx::parse(&was).unwrap().remove(0);
        assert_eq!((t.name.as_str(), t.w, t.h, t.fmt), (name.as_str(), o.w, o.h, o.fmt));
        let (now, old): (crate::tex::image::Img, crate::tex::image::Img) = (crate::tex::surface::decode(&raw, &t).unwrap(), crate::tex::surface::decode(&was, &o).unwrap());
        let sum = |i: &crate::tex::image::Img, k: usize| -> u64 { i.px.chunks_exact(4).filter(|c| c[3] > 128).map(|c| u64::from(c[k])).sum() };
        println!("AGONY ICON {path}: {:?} from {:?}", [0, 1, 2].map(|k| sum(&now, k)), [0, 1, 2].map(|k| sum(&old, k)));
        if name == SECOND {
            assert!(sum(&now, 0) > sum(&now, 1) && sum(&now, 1) > sum(&now, 2) && now.px != old.px, "{path} is not amber");
        } else {
            assert_eq!(now.px, old.px, "{path} is a shadow and keeps its look");
        }
        let off: Vec<u8> = now.px.chunks_exact(4).zip(old.px.chunks_exact(4)).map(|(a, b)| a[3].abs_diff(b[3])).collect();
        let far: usize = off.iter().filter(|v| **v >= 24).count();
        println!("AGONY OUTLINE {path}: {far} of {} pixels moved by 24 or more, at most {:?}", off.len(), off.iter().max());
        assert!(far * 1000 < off.len(), "{path} changed its outline");
        if let Some(dir) = std::env::var_os("OOTRR_AGONY_ICONS").map(PB::from) {
            for (tag, i) in [("new", &now), ("old", &old)] {
                std::fs::write(dir.join(format!("{name}_{tag}_{}x{}.rgba", i.w, i.h)), &i.px).unwrap();
            }
        }
    }
}

fn watched(rf: &mut Rf, root: &P) -> BS<String> {
    let mut out: BS<String> = BS::new();
    for e in std::fs::read_dir(root.join("Logic")).unwrap() {
        let p: PB = e.unwrap().path();
        let a: Ai = Ai::parse(&std::fs::read(&p).unwrap()).unwrap();
        for i in a.find_els(crate::pot_slice::twin::logic::SET) {
            if let Some(f) = a.in_str(i, crate::pot_slice::twin::logic::FLAG).filter(|f| f.starts_with(spots::GOT)) {
                assert!(crate::ainb::audit(&a).is_empty(), "{}", p.display());
                out.insert(f.to_string());
            }
        }
    }
    let table: crate::rsizetable::Rst = crate::rsizetable::Rst::parse(&read_zs(rf, &root.join(crate::rsizetable::TABLE_PATH))).unwrap();
    for e in std::fs::read_dir(root.join("Logic")).unwrap() {
        let n: String = e.unwrap().file_name().into_string().unwrap();
        assert!(table.get(&format!("Logic/{n}")).is_some(), "{n} has no size");
    }
    out
}

#[test]
fn an_agony_stone_mod_marks_key_items_of_every_kind_and_never_junk() {
    let Some(r) = romfs() else {
        return;
    };
    let d: D = D::load().unwrap();
    let mut s: St = yes();
    s.set("shuffle_skulltulas", V::s("all")).unwrap();
    s.set("shuffle_pots", V::s("all")).unwrap();
    s.set("shuffle_freestanding_items", V::s("all")).unwrap();
    let g: Gn = gd(&d, &s, "agony stone build", &GO::default()).unwrap();
    let (b, load): (Bu, PB) = build(&g, &r, "agony_stone_build");
    let root: PB = b.root.join("romfs");
    let mut rf: Rf = Rf::open(&r).unwrap();
    assert!(crate::flow_extra::analyzed::worked(&mut rf, &root).unwrap().is_none(), "an edited event calls a flow its row does not load");
    let raw: Vec<u8> = read_zs(&mut rf, &root.join(crate::chest_slot::LIST));
    let list: By = By::parse(&raw).unwrap();
    assert_eq!(FLAGS, ["Ootrr_AgonyStone_2", "Ootrr_AgonyMode_Treasure"]);
    for f in ["Ootrr_AgonyWasOn", "Ootrr_AgonyAlive", "Ootrr_AgonyMiss"] {
        assert!(!crate::difficulty::saved_flags::has(&list, f), "{f} is still saved");
    }
    for f in FLAGS {
        assert!(crate::difficulty::saved_flags::has(&list, f), "{f} is not saved");
        let h: u64 = u64::from(crate::flags::hash_name(f));
        let r: Nd = rows_of(&list, "Bool").into_iter().find(|r| crate::bool_exp::row_hash(r) == Some(h)).unwrap();
        assert_eq!(r.get("DefaultValue"), Some(&Nd::Bool(false)), "{f}");
    }
    let known: BS<u64> = rows_of(&list, "Bool").iter().filter_map(crate::bool_exp::row_hash).collect();
    let exps: BM<u64, Nd> = rows_of(&list, "BoolExp").into_iter().filter_map(|x| crate::bool_exp::row_hash(&x).map(|h| (h, x))).collect();
    let table: crate::rsizetable::Rst = crate::rsizetable::Rst::parse(&read_zs(&mut rf, &root.join(crate::rsizetable::TABLE_PATH))).unwrap();
    for a in [mark::ACTOR, SECOND] {
        let path: String = pack_of(a);
        assert!(table.get(&path).is_some(), "{path} has no size");
        for e in sarc::parse(&read_zs(&mut rf, &root.join(&path))).unwrap() {
            assert!(table.get(&e.name).is_some(), "{a}: {} has no size", e.name);
        }
        for t in [crate::pickup_pack::rows::ACTOR_INFO, crate::pickup_pack::rows::GAME_ACTOR_INFO] {
            let y: By = By::parse(&read_zs(&mut rf, &root.join(t))).unwrap();
            assert!(crate::pickup_pack::rows::find(&y, a).is_some(), "{a} has no row in {t}");
        }
    }
    let dt: D = with(D::load().unwrap(), true);
    let vanilla: By = rf.read_byml(crate::chest_slot::LIST).unwrap();
    let p: Pl = pl(&s).unwrap();
    let det: crate::ap::export::Detect = crate::ap::export::Detect::load().unwrap();
    let key: BM<String, Vec<spots::Check>> = spots::checks(&dt, &g.seed_file, &vanilla, &p.places, &[]).unwrap();
    let mut junk: BM<String, Vec<spots::Check>> = BM::new();
    for (l, i) in &g.seed_file.placements {
        assert_eq!(key.contains_key(l), crate::progression_places::progression(&dt, &p.places, i), "{l}");
        if !key.contains_key(l) {
            junk.insert(l.clone(), spots::of(&dt, &det, &vanilla, &[], l).unwrap());
        }
    }
    let files: BS<String> = key.values().chain(junk.values()).flatten().flat_map(|c| c.files.clone()).collect();
    let (mut marks, mut ids): (usize, BS<(String, u64)>) = (0, BS::new());
    let mut met: BM<spots::Kind, BS<&str>> = BM::new();
    let mut quiet: BM<spots::Kind, usize> = BM::new();
    let mut used: BS<String> = BS::new();
    for f in &files {
        let y: By = By::parse(&read_zs(&mut rf, &root.join(f))).unwrap();
        let acts: Vec<Nd> = y.root.get("Actors").and_then(Nd::as_arr).unwrap().to_vec();
        let hashes: Vec<u64> = acts.iter().filter_map(crate::placement::hash_of).collect();
        assert_eq!(hashes.len(), hashes.iter().collect::<BS<&u64>>().len(), "{f} has two actors with one hash");
        let mut here: Vec<[f32; 3]> = Vec::new();
        for m in acts.iter().filter(|a| text_of(a, "Gyaml") == mark::ACTOR) {
            let q: &Nd = m.get("Presence").unwrap();
            if text_of(q, "FlagName").starts_with(mark::GOLD_EXP) {
                continue;
            }
            assert_eq!((q.get("IsCheckLazy"), q.get("IsNegation")), (Some(&Nd::Bool(true)), Some(&Nd::Bool(false))));
            let e: &Nd = exps.get(&u64::from(crate::flags::hash_name(text_of(q, "FlagName")))).unwrap();
            let terms: &[Nd] = e.get("Values").and_then(Nd::as_arr).unwrap();
            let want: Vec<Nd> = mark::formula("x", None);
            assert_eq!((&terms[..3], &terms[4..6]), (&want[..3], &want[4..6]));
            for t in [&terms[0], &terms[1], &terms[3]] {
                let Some(Nd::U64(h)) = t.as_arr().and_then(|v| v.get(1)) else {
                    panic!("a formula term is not a flag");
                };
                assert!(known.contains(h));
            }
            assert!(ids.insert((f.clone(), crate::placement::hash_of(m).unwrap())));
            here.push(crate::difficulty::ambush::vec3(m, "Translate").unwrap());
            marks += 1;
        }
        let mut owned: usize = 0;
        for c in key.values().flatten().filter(|c| c.files.contains(f)) {
            let Some((a, c)) = spots::seat(&y, c) else {
                continue;
            };
            let at: [f32; 3] = crate::difficulty::ambush::vec3(&a, "Translate").unwrap();
            if here.iter().any(|h| near(h, &at)) {
                owned += 1;
                met.entry(c.kind).or_default().insert(key.get_key_value(&c.name).unwrap().0);
                if c.how == spots::How::Got {
                    used.insert(c.flag.clone());
                }
            }
        }
        assert_eq!(owned, here.len(), "{f} has a marker that no key item owns");
        for c in junk.values().flatten().filter(|c| c.files.contains(f)) {
            if let Some((a, c)) = spots::seat(&y, c) {
                let at: [f32; 3] = crate::difficulty::ambush::vec3(&a, "Translate").unwrap();
                assert!(!here.iter().any(|h| near(h, &at)), "{} holds junk but has a marker", c.name);
                *quiet.entry(c.kind).or_default() += 1;
            }
        }
    }
    let gold: Golds = golds(&mut rf, &root, &exps);
    signed(&mut rf, &root, &table, &ids, &list, &gold);
    moded(&mut rf, &root, &table);
    icons(&mut rf, &root, &table);
    let line: &str = b.report.lines().find(|l| l.contains("markers in")).unwrap();
    println!("AGONY BUILD: {marks} markers, junk without one: {quiet:?}, {line}");
    println!("AGONY KEY ITEMS: {} in all, marked: {:?}", key.len(), met.iter().map(|(k, v)| (*k, v.len())).collect::<Vec<(spots::Kind, usize)>>());
    assert!(line.contains(&format!("({marks} markers in")) && !line.contains(';'), "{line}");
    for k in [spots::Kind::Chest, spots::Kind::Breakable, spots::Kind::Skulltula, spots::Kind::Loose] {
        let name: &str = spots::KINDS.iter().find(|x| x.0 == k).unwrap().1;
        assert!(met.contains_key(&k) && quiet.contains_key(&k), "{name}");
        assert!(line.contains(&format!("{} {name}", met[&k].len())), "{name}: {line}");
    }
    assert!(key.keys().all(|l| !line.contains(l.as_str())), "the report names where a key item is");
    assert!(!used.is_empty());
    assert_eq!(watched(&mut rf, &root), used);
    for f in &used {
        assert!(crate::difficulty::saved_flags::has(&list, f), "{f} is not saved");
    }
    hooked(&mut rf, &root);
    let (_, lost): (usize, Vec<String>) = uncredited(&mut rf, &root);
    assert!(lost.is_empty(), "{lost:?}");
    let _ = std::fs::remove_dir_all(&load);
}

#[test]
fn the_treasure_gem_pickup_is_built_under_the_name_a_player_spawns() {
    let w: crate::slice::seed_packs::Want = gem::want().unwrap();
    let (s, _): (crate::pickup_pack::Spec, crate::pickup_pack::Layers) = w.spec().unwrap();
    assert_eq!((s.name.as_str(), s.item.as_str(), s.style), (gem::GROUND, SECOND, crate::pickup_pack::Style::Touch));
    assert_eq!(gem::names_shown().unwrap().iter().filter(|n| [SECOND, gem::GROUND].contains(&n.as_str())).count(), 2);
}

fn files_of(root: &P) -> BS<String> {
    let mut out: BS<String> = BS::new();
    let mut todo: Vec<PB> = vec![root.to_path_buf()];
    while let Some(x) = todo.pop() {
        for e in std::fs::read_dir(&x).unwrap() {
            let p: PB = e.unwrap().path();
            if p.is_dir() {
                todo.push(p);
            } else {
                out.insert(p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"));
            }
        }
    }
    out
}

fn spawnable(rf: &mut Rf, root: &P, table: &crate::rsizetable::Rst) {
    let path: String = pack_of(gem::GROUND);
    let raw: Vec<u8> = read_zs(rf, &root.join(&path));
    assert_eq!(table.get(&path), Some(crate::pickup_pack::sizes::pack_size(raw.len()).unwrap()));
    for t in gem::TABLES {
        let y: By = By::parse(&read_zs(rf, &root.join(t))).unwrap();
        let n: usize = y.root.as_arr().unwrap().iter().filter(|r| crate::pickup_pack::rows::id(r) == Some(gem::GROUND)).count();
        assert_eq!(n, 1, "{} has {n} rows in {t}", gem::GROUND);
    }
    let es: Vec<En> = sarc::parse(&raw).unwrap();
    let pouch: By = By::parse(&sarc::get(&es, &crate::pickup_pack::actor::pouch_file(gem::GROUND)).unwrap().data).unwrap();
    assert_eq!(pouch.root.get(crate::pickup_pack::actor::AUTO_GET), Some(&Nd::Bool(true)), "a spawned gem must be collected by touch");
    assert!(text_of(&pouch.root, crate::pickup_pack::actor::POUCH_ACTOR).contains(&format!("{SECOND}.")), "a spawned gem gives another item");
    for k in [crate::pickup_pack::kit::MANY, crate::pickup_pack::kit::AT_MAX] {
        assert_eq!(pouch.root.get(k), Some(&Nd::Bool(true)), "{k}");
    }
    for flow in crate::frost::trigger::PICKUPS {
        let b: Bf = Bf::parse(&read_zs(rf, &root.join(format!("Event/EventFlow/{flow}.bfevfl.zs")))).unwrap();
        for n in [SECOND, gem::GROUND] {
            let asked: Vec<u16> = b
                .flows
                .iter()
                .flat_map(|f| &f.events)
                .filter_map(|e| match &e.kind {
                    Kd::Switch { params: Some(c), cases, .. } if c.items.iter().any(|(_, v)| matches!(v, Vl::Str(s) if s == n)) => cases.iter().find(|c| c.val == 0).map(|c| c.ev),
                    _ => None,
                })
                .collect();
            let f: &crate::bfevfl::Flow = b.flows.iter().find(|f| f.name == flow).unwrap();
            let credited: bool = asked.iter().any(|at| match &f.events[usize::from(*at)].kind {
                k @ Kd::Action { next, .. } if gem::sets(k, FLAG) => gem::sets(&f.events[usize::from(*next)].kind, MODE),
                _ => false,
            });
            assert!(credited, "{flow} does not set {FLAG} and {MODE} for {n}");
        }
    }
}

#[test]
fn a_default_seed_holds_the_treasure_gem_only_when_the_build_asks_for_it() {
    let Some(r) = romfs() else {
        return;
    };
    let d: D = D::load().unwrap();
    let g: Gn = gd(&d, &St::default(), "agony stone spawned", &GO::default()).unwrap();
    let before: String = g.seed_file.to_text();
    let mut rf: Rf = Rf::open(&r).unwrap();
    let (off, off_load): (Bu, PB) = build(&g, &r, "agony_stone_plain");
    let off_root: PB = off.root.join("romfs");
    let plain: BS<String> = files_of(&off_root);
    for a in [SECOND, gem::GROUND, mark::ACTOR] {
        assert!(!plain.contains(&pack_of(a)), "a default build holds {a}");
    }
    for g in mode::GEMS {
        assert!(!plain.contains(&pack_of(g)), "a default build holds {g}");
    }
    let words: [&str; 5] = [SECOND, gem::GROUND, mark::ACTOR, FLAG, MODE];
    for f in plain.iter().filter(|f| f.ends_with(".zs")) {
        let raw: Vec<u8> = read_zs(&mut rf, &off_root.join(f));
        for w in words {
            assert!(!raw.windows(w.len()).any(|x| x == w.as_bytes()), "a default build names {w} in {f}");
        }
    }
    let list: By = if plain.contains(crate::chest_slot::LIST) { By::parse(&read_zs(&mut rf, &off_root.join(crate::chest_slot::LIST))).unwrap() } else { rf.read_byml(crate::chest_slot::LIST).unwrap() };
    assert!(FLAGS.iter().all(|f| !crate::difficulty::saved_flags::has(&list, f)));
    assert!(!off.report.contains("Echo Gem"));
    let _ = std::fs::remove_dir_all(&off_load);

    let load: PB = PB::from(env!("CARGO_MANIFEST_DIR")).join("../../target").join("agony_stone_spawned");
    let _ = std::fs::remove_dir_all(&load);
    let opts: crate::fight::extra::BehaviorOpts = crate::fight::extra::BehaviorOpts { treasure_gem: true, ..Default::default() };
    let on: Bu = crate::slice::edit::build_for_behaviors(&g.seed_file, &r, &load, "ootrr-agony", crate::modpack::Host::Longshot, None, &opts).unwrap();
    let root: PB = on.root.join("romfs");
    assert_eq!(g.seed_file.to_text(), before);
    assert!(on.report.contains(SPAWN_NOTE) && !on.report.contains(NOTE));
    let all: BS<String> = files_of(&root);
    assert!(plain.is_subset(&all), "the gem build lost a file of the default build");
    let table: crate::rsizetable::Rst = crate::rsizetable::Rst::parse(&read_zs(&mut rf, &root.join(crate::rsizetable::TABLE_PATH))).unwrap();
    spawnable(&mut rf, &root, &table);
    for a in [SECOND, mark::ACTOR] {
        assert!(all.contains(&pack_of(a)) && table.get(&pack_of(a)).is_some(), "{a}");
    }
    let list: By = By::parse(&read_zs(&mut rf, &root.join(crate::chest_slot::LIST))).unwrap();
    for f in FLAGS {
        let h: u64 = u64::from(crate::flags::hash_name(f));
        let row: Nd = rows_of(&list, "Bool").into_iter().find(|x| crate::bool_exp::row_hash(x) == Some(h)).unwrap();
        assert_eq!(row.get("DefaultValue"), Some(&Nd::Bool(false)), "{f}");
    }
    let exps: BM<u64, Nd> = rows_of(&list, "BoolExp").into_iter().filter_map(|x| crate::bool_exp::row_hash(&x).map(|h| (h, x))).collect();
    let mut ids: BS<(String, u64)> = BS::new();
    for f in all.iter().filter(|f| f.starts_with("Banc/") && f.ends_with(".zs")) {
        let y: By = By::parse(&read_zs(&mut rf, &root.join(f))).unwrap();
        for m in y.root.get("Actors").and_then(Nd::as_arr).into_iter().flatten().filter(|a| text_of(a, "Gyaml") == mark::ACTOR) {
            if !text_of(m.get("Presence").unwrap(), "FlagName").starts_with(mark::GOLD_EXP) {
                ids.insert((f.clone(), crate::placement::hash_of(m).unwrap()));
            }
        }
    }
    assert!(!ids.is_empty(), "no key item of the seed has a marker");
    let gold: Golds = golds(&mut rf, &root, &exps);
    signed(&mut rf, &root, &table, &ids, &list, &gold);
    moded(&mut rf, &root, &table);
    icons(&mut rf, &root, &table);
    hooked(&mut rf, &root);
    let (_, lost): (usize, Vec<String>) = uncredited(&mut rf, &root);
    assert!(lost.is_empty(), "{lost:?}");
    assert!(crate::flow_extra::analyzed::worked(&mut rf, &root).unwrap().is_none());
    println!("AGONY SPAWNED: {} key item markers, {} Skulltula markers, {} files more than the default build", ids.len(), gold.len(), all.len() - plain.len());
    let _ = std::fs::remove_dir_all(&load);
}

const PAIRS: [(&str, &str); 5] = [("chest", "gift"), ("ground", "pot"), ("scrub", "shop"), ("skulltula", "chest"), ("home", "ground")];

parts!(
    credits_at,
    the_second_gem_is_credited_at_a_chest_and_a_gift = 0,
    the_second_gem_is_credited_on_the_ground_and_in_a_pot = 1,
    the_second_gem_is_credited_at_a_scrub_and_a_shop = 2,
    the_second_gem_is_credited_at_a_skulltula_and_a_chest = 3,
    the_second_gem_is_credited_at_its_own_reward_and_on_the_ground = 4,
);

fn credits_at(part: usize) {
    let Some(r) = romfs() else {
        return;
    };
    let base: D = D::load().unwrap();
    let mut s: St = yes();
    s.set("shuffle_shops", V::s("deals_2")).unwrap();
    s.set("shuffle_skulltulas", V::s("all")).unwrap();
    s.set("shuffle_scrubs_b", V::Bool(true)).unwrap();
    s.set("shuffle_pots", V::s("all")).unwrap();
    s.set("shuffle_freestanding_items", V::s("all")).unwrap();
    let g: Gn = gd(&base, &s, "agony stone kinds", &GO::default()).unwrap();
    let dt: D = with(D::load().unwrap(), true);
    let p: Pl = pl(&s).unwrap();
    let w: WO = ww(&dt, &p.logic()).unwrap();
    let it: II = w.item(ITEM).unwrap();
    let kind = |n: &str| -> &'static str {
        if crate::shops::is_loc(n) {
            "shop"
        } else if crate::slice::skulls::is_skull(&dt, n) {
            "skulltula"
        } else if dt.pots.has(n) {
            "pot"
        } else if let Some(l) = dt.flow.by_name(n) {
            if crate::scrubs_b::is_b(l) { "scrub" } else { "gift" }
        } else if dt.cat.by_name(n).is_some_and(crate::slice::pickups::is_world) {
            "ground"
        } else {
            "chest"
        }
    };
    let mut spots: BM<&'static str, Vec<String>> = BM::new();
    for (l, i) in &g.seed_file.placements {
        let junk: bool = i.starts_with("Rupees");
        let fits: bool = w.loc(l).is_some_and(|x| crate::slice::generate::allowed(&dt, &w, &p, it, x));
        if junk && fits {
            spots.entry(kind(l)).or_default().push(l.clone());
        }
    }
    println!("AGONY KINDS: {:?}", spots.iter().map(|(k, v)| (*k, v.len())).collect::<Vec<(&str, usize)>>());
    for k in ["chest", "gift", "ground", "pot", "scrub", "shop", "skulltula"] {
        assert!(spots.contains_key(k), "no {k} can hold the stone");
    }
    assert!(g.seed_file.placements.contains_key(HOME));
    spots.insert("home", vec![HOME.to_string()]);
    let mut rf: Rf = Rf::open(&r).unwrap();
    let (one, two): (&str, &str) = PAIRS[part];
    let mut x: Gn = g.clone();
    let to: [String; 2] = [spots[one][0].clone(), spots[two].iter().rev().find(|l| **l != spots[one][0]).unwrap().clone()];
    for (from, l) in homes(&g).into_iter().zip(&to) {
        let had: String = x.seed_file.placements[l].clone();
        if let Some(e) = x.seed_file.shops.get_mut(&from) {
            e.item = had.clone();
        }
        if let Some(e) = x.seed_file.shops.get_mut(l) {
            e.item = ITEM.to_string();
        }
        x.seed_file.placements.insert(from, had);
        x.seed_file.placements.insert(l.clone(), ITEM.to_string());
    }
    let (b, load): (Bu, PB) = build(&x, &r, &format!("agony_stone_{one}_{two}"));
    let root: PB = b.root.join("romfs");
    assert!(crate::flow_extra::analyzed::worked(&mut rf, &root).unwrap().is_none(), "{to:?}");
    hooked(&mut rf, &root);
    let (seen, lost): (usize, Vec<String>) = uncredited(&mut rf, &root);
    println!("AGONY {one} {two}: {to:?}, {seen} gives of the second gem, {} without the flag", lost.len());
    assert!(lost.is_empty() && seen > 0, "{to:?} {lost:?}");
    let table: crate::rsizetable::Rst = crate::rsizetable::Rst::parse(&read_zs(&mut rf, &root.join(crate::rsizetable::TABLE_PATH))).unwrap();
    spawnable(&mut rf, &root, &table);
    let _ = std::fs::remove_dir_all(&load);
}

#[test]
fn a_map_over_the_agony_cap_is_refused_and_one_at_the_cap_keeps_its_own_spots_first() {
    let spot = |h: u64| -> Nd { mark::sign(&crate::difficulty::ambush::actor(mark::ACTOR, h, [1.0, 2.0, 3.0], [0.0; 3]), h, "x").unwrap() };
    let floor: Nd = Nd::Map(vec![(mark::SIGNS.to_string(), Nd::Arr(vec![spot(1), spot(2)]))]);
    let map: Nd = Nd::Map(vec![("Floor".to_string(), Nd::Arr(vec![floor]))]);
    let mut y: By = By { root: Nd::Map(vec![("M".to_string(), map)]), version: 7, big: false };
    let was: By = y.clone();
    let of = |n: u64| -> BM<String, Vec<Nd>> { BM::from([("M".to_string(), (10..10 + n).map(spot).collect::<Vec<Nd>>())]) };
    assert!(mark::add_signs(&mut y, &of(15)).is_err());
    assert_eq!(y, was);
    mark::add_signs(&mut y, &of(14)).unwrap();
    let ids: Vec<u64> = mark::signs(y.root.get("M").unwrap()).into_iter().map(id_of).collect();
    assert_eq!(ids, [1, 2].into_iter().chain(10..24).collect::<Vec<u64>>());
    let t: mark::Tally = mark::Tally { capped: 18, ..mark::Tally::default() };
    assert!(t.note().contains("18 more stay silent") && !t.note().contains(';'));
    assert!(!mark::Tally::default().note().contains("silent"));
}

fn waits(a: &Ai) {
    let idle: &str = "ExecuteGenericDummyAction";
    let named = |i: usize| -> Vec<(String, String)> { kids(a, i).into_iter().map(|(k, n)| (k, a.el_name(n).to_string())).collect() };
    let pair = |k: &str, n: &str| -> (String, String) { (k.to_string(), n.to_string()) };
    let top: usize = crate::ainb::graft::root(a).unwrap();
    assert_eq!(a.el_type(top), crate::difficulty::hook::SWITCH);
    let ask: usize = source(a, top, 1, "Input");
    assert_eq!((a.el_name(ask), a.in_str(ask, "GameDataFullName")), (crate::difficulty::saved_flags::GET, Some("Sequence_IsSceneTransitionPause")));
    assert_eq!(named(top), vec![pair("True", idle), pair("False", "SelectorGenericFrameCounter")]);
    let timer: usize = kids(a, top)[1].1;
    assert_eq!((a.prop_f32(timer, "CountFrames"), a.prop_bool(timer, "IsLoop")), (Some(30.0), Some(false)));
    assert_eq!(named(timer), vec![pair("NotFinish", idle), pair("Finish", mark::NODE)]);
    assert_ne!(kids(a, top)[0].1, kids(a, timer)[0].1);
    let target: usize = kids(a, timer)[1].1;
    let on = |k: &str| -> bool { a.input(1, a.find_in(target, 1, k).unwrap()).unwrap().val[0] == 1 };
    assert_eq!((on(mark::GOLD), on("IsBox")), (true, false));
}

#[test]
fn the_agony_marker_has_no_look_and_no_body_and_only_registers_itself() {
    let Some(r) = romfs() else {
        return;
    };
    let mut rf: Rf = Rf::open(&r).unwrap();
    let base: Vec<En> = sarc::parse(&rf.read_zs(&pack_of(mark::BASE)).unwrap()).unwrap();
    let donor: Vec<En> = sarc::parse(&rf.read_zs(&pack_of(mark::BOARD_PACK)).unwrap()).unwrap();
    let es: Vec<En> = mark::pack(&base, &donor).unwrap();
    assert!(sarc::get(&es, mark::BASE_AI).is_none() && sarc::get(&es, mark::BASE_AI_INFO).is_none());
    let was: String = crate::ainb::show::show(&Ai::parse(&sarc::get(&base, mark::BASE_AI).unwrap().data).unwrap());
    let a: Ai = Ai::parse(&sarc::get(&es, mark::AI).unwrap().data).unwrap();
    let now: String = crate::ainb::show::show(&a);
    println!("AGONY GRAPH\n{was}{now}");
    assert_eq!((a.els.len(), crate::ainb::title(&a)), (6, Some(mark::TITLE)));
    assert!(crate::ainb::audit(&a).is_empty());
    waits(&a);
    let info: By = By::parse(&sarc::get(&es, mark::AI_INFO).unwrap().data).unwrap();
    let root: String = crate::pickup_pack::closure::norm(text_of(&info.root, "RootAIRef")).unwrap();
    assert_eq!(root, mark::AI);
    let y: By = By::parse(&sarc::get(&es, &crate::pickup_pack::closure::actor_file(mark::ACTOR)).unwrap().data).unwrap();
    let Some(Nd::Map(m)) = y.root.get(crate::pickup_pack::closure::COMPONENTS) else {
        panic!("no components");
    };
    let mut keys: Vec<&str> = m.iter().map(|e| e.0.as_str()).collect();
    keys.sort_unstable();
    let mut want: Vec<&str> = mark::KEEP.iter().copied().chain([mark::BOARD]).collect();
    want.sort_unstable();
    assert_eq!(keys, want);
    let parts: &Nd = y.root.get(crate::pickup_pack::closure::COMPONENTS).unwrap();
    let file = |k: &str| -> String { crate::pickup_pack::closure::norm(text_of(parts, k)).unwrap() };
    assert_eq!(file("AIInfoRef"), mark::AI_INFO);
    let table: crate::rsizetable::Rst = crate::rsizetable::load(&mut rf).unwrap();
    let path: String = file(mark::BOARD);
    let sheet: By = By::parse(&sarc::get(&es, &path).unwrap().data).unwrap();
    let mut boards: Vec<String> = vec![path];
    boards.extend(sheet.root.get(mark::BOARD_TABLES).and_then(Nd::as_arr).unwrap().iter().map(|t| crate::pickup_pack::closure::norm(t.as_str().unwrap()).unwrap()));
    assert!(boards.len() > 1);
    assert_eq!(es.len(), 3 + boards.len());
    for p in &boards {
        assert_eq!(sarc::get(&es, p).unwrap().data, sarc::get(&donor, p).unwrap().data, "{p}");
        assert!(table.get(p).is_some(), "{p} has no size in the game");
    }
    let need: Vec<String> = crate::required::list(&D::load().unwrap());
    for f in sources() {
        assert!(need.contains(&f), "{f}");
    }
}
