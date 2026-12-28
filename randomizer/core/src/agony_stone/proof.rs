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
        assert!(raw.windows(FLAG.len()).any(|w| w == FLAG.as_bytes()), "{path} never sets {FLAG}");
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

fn signed(rf: &mut Rf, root: &P, table: &crate::rsizetable::Rst, ids: &BS<(String, u64)>, wanted: &BM<String, usize>, silent: &[(String, String)]) {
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
    for (name, was) in &old {
        let now: &Nd = &new[name];
        let (a, b): (Vec<&Nd>, Vec<&Nd>) = (mark::signs(was), mark::signs(now));
        assert_eq!(&b[..a.len()], &a[..], "{name} lost or moved a vanilla spot");
        assert!(b.len() <= mark::CAP, "{name} follows {} spots", b.len());
        for s in &a {
            id_of(s);
        }
        for s in &b[a.len()..] {
            assert_eq!((s.get("IsInBox"), s.get("IsUseOriginTrans")), (Some(&Nd::Bool(true)), Some(&Nd::Bool(false))));
            assert_eq!(bits(s, "OriginTrans"), vec![0; 3]);
            assert_eq!(hung.get(&(name.clone(), id_of(s))), Some(&bits(s, "Trans")), "{name} follows a spot with no marker");
            seen += 1;
        }
        let want: usize = wanted.get(name).copied().unwrap_or(0);
        assert_eq!(b.len(), (a.len() + want).min(mark::CAP), "{name}");
        assert_eq!(silent.iter().filter(|x| &x.0 == name).count(), (a.len() + want).saturating_sub(mark::CAP), "{name}");
        if want > 0 {
            println!("AGONY SPOTS {name}: {} vanilla, {} added, {} of 16, {} silent", a.len(), b.len() - a.len(), b.len(), a.len() + want - b.len());
        }
        let mut bare: Nd = now.clone();
        match was.get(mark::SIGNS) {
            Some(v) => bare.set(mark::SIGNS, v.clone()),
            None => {
                bare.remove(mark::SIGNS);
                true
            }
        };
        assert_eq!(&bare, was, "{name} changed outside its followed spots");
    }
    assert_eq!(seen, ids.len(), "a marker has no followed spot");
    println!("AGONY SPOTS: {seen} added in all, silent: {silent:?}");
}

#[test]
fn an_agony_stone_mod_builds_loads_cleanly_and_marks_every_check_up_to_the_cap() {
    let Some(r) = romfs() else {
        return;
    };
    let d: D = D::load().unwrap();
    let g: Gn = gd(&d, &yes(), "agony stone build", &GO::default()).unwrap();
    let (b, load): (Bu, PB) = build(&g, &r, "agony_stone_build");
    let root: PB = b.root.join("romfs");
    let mut rf: Rf = Rf::open(&r).unwrap();
    assert!(crate::flow_extra::analyzed::worked(&mut rf, &root).unwrap().is_none(), "an edited event calls a flow its row does not load");
    let raw: Vec<u8> = read_zs(&mut rf, &root.join(crate::chest_slot::LIST));
    let list: By = By::parse(&raw).unwrap();
    assert!(crate::difficulty::saved_flags::has(&list, FLAG));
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
    let all: Vec<mark::Check> = mark::checks(&dt, &g.seed_file, &vanilla).unwrap();
    let files: BS<String> = all.iter().flat_map(|c| c.files.clone()).collect();
    let (mut marks, mut ids): (usize, BS<(String, u64)>) = (0, BS::new());
    let mut places: BM<String, Vec<Vec<u32>>> = BM::new();
    let mut wanted: BM<String, usize> = BM::new();
    let mut silent: Vec<(String, String)> = Vec::new();
    for f in &files {
        let y: By = By::parse(&read_zs(&mut rf, &root.join(f))).unwrap();
        let acts: Vec<Nd> = y.root.get("Actors").and_then(Nd::as_arr).unwrap().to_vec();
        let hashes: Vec<u64> = acts.iter().filter_map(crate::placement::hash_of).collect();
        assert_eq!(hashes.len(), hashes.iter().collect::<BS<&u64>>().len(), "{f} has two actors with one hash");
        let at = |n: &Nd| -> Vec<u32> { crate::difficulty::ambush::vec3(n, "Translate").unwrap().iter().map(|x| x.to_bits()).collect() };
        for m in acts.iter().filter(|a| text_of(a, "Gyaml") == mark::ACTOR) {
            let q: &Nd = m.get("Presence").unwrap();
            assert_eq!((q.get("IsCheckLazy"), q.get("IsNegation")), (Some(&Nd::Bool(true)), Some(&Nd::Bool(false))));
            let e: &Nd = exps.get(&u64::from(crate::flags::hash_name(text_of(q, "FlagName")))).unwrap();
            let terms: &[Nd] = e.get("Values").and_then(Nd::as_arr).unwrap();
            assert_eq!(&terms[2..4], &mark::formula("x", None)[2..4]);
            for t in &terms[..2] {
                let Some(Nd::U64(h)) = t.as_arr().and_then(|v| v.get(1)) else {
                    panic!("a formula term is not a flag");
                };
                assert!(known.contains(h));
            }
            assert!(ids.insert((f.clone(), crate::placement::hash_of(m).unwrap())));
            places.entry(f.clone()).or_default().push(at(m));
            marks += 1;
        }
        for c in all.iter().filter(|c| c.files.contains(f)) {
            let own: Option<&Nd> = acts.iter().find(|a| crate::placement::hash_of(a) == Some(c.hash));
            if let Some(a) = own {
                *wanted.entry(crate::enemy_rando::gate_lock::map_of(f).to_string()).or_default() += 1;
                if !places.get(f).is_some_and(|v| v.contains(&at(a))) {
                    silent.push((crate::enemy_rando::gate_lock::map_of(f).to_string(), c.name.clone()));
                }
            }
        }
    }
    signed(&mut rf, &root, &table, &ids, &wanted, &silent);
    let line: &str = b.report.lines().find(|l| l.contains("markers in")).unwrap();
    println!("AGONY BUILD: {marks} markers, {} checks, {line}", all.iter().map(|c| &c.name).collect::<BS<&String>>().len());
    assert!(marks > 150 && line.contains(&format!("({marks} markers in")), "{line}");
    assert!(!line.contains("without a marker") && !line.contains(';'), "{line}");
    assert_eq!(line.contains(&format!(" {} more stay silent", silent.len())), !silent.is_empty(), "{line}");
    hooked(&mut rf, &root);
    let (_, lost): (usize, Vec<String>) = uncredited(&mut rf, &root);
    assert!(lost.is_empty(), "{lost:?}");
    let _ = std::fs::remove_dir_all(&load);
}

#[test]
fn an_agony_stone_mod_credits_the_second_gem_at_every_kind_of_spot() {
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
    for (one, two) in [("chest", "gift"), ("ground", "pot"), ("scrub", "shop"), ("skulltula", "chest"), ("home", "ground")] {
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
        let _ = std::fs::remove_dir_all(&load);
    }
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
    assert_eq!((a.els.len(), a.el_name(0), crate::ainb::title(&a)), (1, mark::NODE, Some(mark::TITLE)));
    assert!(now.contains("in bool IsGoldSkull = true") && now.contains("in bool IsBox = false"), "{now}");
    assert!(crate::ainb::audit(&a).is_empty());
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
