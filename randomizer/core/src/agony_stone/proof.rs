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
    assert!(TIP.split_whitespace().count() <= 50);
    let said: Vec<&str> = gem::MADE.iter().flat_map(|m| m.2).map(|t| t.1).chain([TIP, LABEL, NOTE]).collect();
    assert!(said.iter().all(|t| !t.contains(';')));
    assert!(["Echo Gem, which senses Gold", "Silver Echo Gem", "Golden Echo Gem"].iter().all(|t| NOTE.contains(t)) && !NOTE.contains("cursed"));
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
fn agony_stone_off_places_the_same_items_as_the_default_and_on_turns_two_junk_items_into_copies() {
    let count = |g: &Gn| -> BM<String, usize> {
        let mut out: BM<String, usize> = BM::new();
        for i in g.seed_file.placements.values() {
            *out.entry(i.clone()).or_default() += 1;
        }
        out
    };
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
        assert_eq!(homes(&c).len(), 3);
        assert_eq!(c.seed_file.placements.len(), a.seed_file.placements.len());
        let (was, now): (BM<String, usize>, BM<String, usize>) = (count(&a), count(&c));
        let lost: BM<&String, usize> = was.iter().map(|(i, k)| (i, k.saturating_sub(now.get(i).copied().unwrap_or(0)))).filter(|x| x.1 > 0).collect();
        assert_eq!(lost.values().sum::<usize>(), 2, "{lost:?}");
        assert!(lost.keys().all(|i| i.starts_with("Rupee") || crate::slice::place_rules::junk(&d, i)), "{lost:?}");
        assert!(now.iter().all(|(i, k)| i == ITEM || *k <= was.get(i).copied().unwrap_or(0)));
        assert!(c.report.contains(LABEL));
    }
}

#[test]
fn agony_stone_takes_the_place_of_two_junk_items_or_refuses() {
    let d: D = with(D::load().unwrap(), true);
    let p: Pl = pl(&yes()).unwrap();
    let w: WO = ww(&d, &p.logic()).unwrap();
    let v: PM = vp(&w, &d).unwrap();
    let mut b: PM = v.clone();
    assert_eq!(pool(&d, &w, &p, &w.real, &mut b).unwrap().len(), 1);
    let moved: Vec<LI> = (0..w.locs.len()).filter(|l| b.get(*l) != v.get(*l)).collect();
    assert_eq!(moved.len(), 2);
    assert!(moved.iter().all(|l| b.get(*l) == w.item(ITEM)));
    let mut two: PM = v.clone();
    assert_eq!(pool(&d, &w, &p, &moved, &mut two).unwrap().len(), 1);
    for few in [&[][..], &moved[..1]] {
        let mut none: PM = v.clone();
        let e: String = pool(&d, &w, &p, few, &mut none).unwrap_err().to_string();
        assert!(e.contains("no junk item"), "{e}");
        assert!((0..w.locs.len()).all(|l| none.get(l) == v.get(l)));
    }
    let mut off: PM = v.clone();
    assert!(pool(&d, &w, &pl(&St::default()).unwrap(), &[], &mut off).unwrap().is_empty());
}

#[test]
fn agony_stone_starting_with_the_first_leaves_two_copies_to_find() {
    let d: D = D::load().unwrap();
    let mut s: St = yes();
    s.set("starting_items", V::Set(vec!["stone_of_agony".to_string()])).unwrap();
    let g: Gn = gd(&d, &s, "agony stone at the start", &GO::default()).unwrap();
    assert_eq!(homes(&g).len(), 2);
}

#[test]
fn agony_stone_is_three_tiers_only_when_on_and_then_never_fits_a_double_spot() {
    let off: D = D::load().unwrap();
    let on: D = with(D::load().unwrap(), true);
    assert_eq!(off.family(ITEM), None);
    assert_eq!(on.family(ITEM), Some(FAMILY));
    let twin: &str = off.cat.locs.iter().map(|l| l.name.as_str()).find(|n| crate::slice::copies::copies(&off, n) > 1).unwrap();
    assert!(crate::slice::copies::fits(&off, twin, ITEM));
    assert!(!crate::slice::copies::fits(&on, twin, ITEM));
    assert!(crate::slice::copies::fits(&on, twin, "Boomerang"));
    let steps: Vec<crate::tier_chain::Step> = crate::tier_chain::of(FAMILY, TIERS.len());
    for (owned, next) in [([false, false, false], 0), ([true, false, false], 1), ([true, true, false], 2), ([true, true, true], 2)] {
        assert_eq!(crate::tier_chain::resolve(&steps, &owned), Some(next), "{owned:?}");
    }
    assert!(!crate::pickup_tiers::replays(FIRST));
}

#[test]
fn an_agony_stone_tier_credits_its_own_flag_and_every_lower_one() {
    assert_eq!(FLAGS, ["Ootrr_AgonyStone_2", "Ootrr_AgonyStone_3"]);
    let none: &[&str] = &[];
    assert_eq!((credits(FIRST), credits("Item_Hookshot")), (none, none));
    assert_eq!(credits(SECOND), ["Ootrr_AgonyStone_2"]);
    assert_eq!(credits(THIRD), FLAGS);
}

fn word<'a>(c: &'a crate::bfevfl::Cont, k: &str) -> &'a str {
    match c.get(k) {
        Some(Vl::Str(s)) => s,
        _ => "",
    }
}

fn collect(f: &crate::bfevfl::Flow, from: u16, name: &str, own: &mut BS<String>) -> BS<String> {
    let mut got: BS<String> = BS::new();
    let mut seen: BS<u16> = BS::new();
    let mut todo: Vec<u16> = vec![from];
    while let Some(i) = todo.pop() {
        let Some(e) = f.events.get(usize::from(i)).filter(|_| seen.insert(i)) else {
            continue;
        };
        for flag in FLAGS {
            if sets(&e.kind, flag) {
                own.insert(flag.to_string());
            }
        }
        match &e.kind {
            Kd::Switch { actor, query, cases, params } => {
                let what: &str = &f.actors[usize::from(*actor)].queries[usize::from(*query)];
                let yes: bool = params.as_ref().is_none_or(|c| match what {
                    "EventQueryCheckIsGet" => own.contains(word(c, "ActorName")),
                    "EventQueryIsGameDataBool" if word(c, "GameDataName").starts_with("Ootrr_Agony") => own.contains(word(c, "GameDataName")),
                    "EventQueryIsGameDataString64" => word(c, "Value") == name,
                    _ => true,
                });
                todo.extend(cases.iter().find(|c| (c.val == 0) == yes).map(|c| c.ev));
            }
            Kd::Fork { join, forks } => {
                todo.push(*join);
                todo.extend(forks.iter().rev());
            }
            Kd::Join { next } => todo.push(*next),
            Kd::Action { next, params, .. } | Kd::Sub { next, params, .. } => {
                let tier: Option<&&str> = TIERS.iter().find(|t| params.as_ref().is_some_and(|c| c.items.iter().any(|(_, v)| matches!(v, Vl::Str(s) if s == *t))));
                if let Some(t) = tier {
                    got.insert(t.to_string());
                    own.insert(FIRST.to_string());
                }
                todo.push(*next);
            }
            _ => {}
        }
    }
    got
}

fn in_order(f: &crate::bfevfl::Flow, from: u16, what: &str) {
    let mut own: BS<String> = BS::new();
    for (n, tier) in TIERS.iter().chain([&THIRD]).enumerate() {
        let got: BS<String> = collect(f, from, FIRST, &mut own);
        assert_eq!(got, BS::from([tier.to_string()]), "{what}: copy {} with {own:?}", n + 1);
        for (k, flag) in FLAGS.iter().enumerate() {
            assert_eq!(own.contains(*flag), n > k, "{what}: {flag} after copy {}", n + 1);
        }
    }
}

fn copies_climb(rf: &mut Rf, root: &P) -> (usize, usize) {
    let (mut chests, mut grounds): (usize, usize) = (0, 0);
    let entry: String = crate::progressive::entry_name(FAMILY);
    for path in [crate::progressive::SMALL_FLOW, crate::progressive::BIG_FLOW] {
        if !root.join(path).is_file() {
            continue;
        }
        let b: Bf = Bf::parse(&read_zs(rf, &root.join(path))).unwrap();
        for f in &b.flows {
            for e in f.entries.iter().filter(|e| e.name == entry) {
                in_order(f, e.main, path);
                chests += 1;
            }
        }
    }
    for flow in crate::frost::trigger::PICKUPS {
        let b: Bf = Bf::parse(&read_zs(rf, &root.join(format!("Event/EventFlow/{flow}.bfevfl.zs")))).unwrap();
        for f in b.flows.iter().filter(|f| f.name == flow && gem::tiered(f)) {
            let named: usize = f.events.iter().position(|e| !e.name.starts_with(crate::pickup_tiers::PREFIX) && matches!(&e.kind, Kd::Action { actor, act, .. } if f.actors[usize::from(*actor)].actions[usize::from(*act)] == "EventTriggerSetOwnNameToMessage")).unwrap();
            let from: u16 = u16::try_from(named).unwrap();
            in_order(f, from, flow);
            let mut own: BS<String> = BS::from([FIRST.to_string()]);
            assert_eq!(collect(f, from, gem::GROUND, &mut own), BS::from([SECOND.to_string()]), "{flow}: a second gem on the ground skips a tier");
            grounds += 1;
        }
    }
    (chests, grounds)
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
        if ![SECOND, THIRD].iter().any(|t| raw.windows(t.len()).any(|w| w == t.as_bytes())) {
            continue;
        }
        let b: Bf = Bf::parse(&raw).unwrap();
        for f in &b.flows {
            for ev in &f.events {
                let owed: BS<&str> = gem::gives(f, &ev.kind).iter().copied().collect();
                if let Kd::Switch { actor, query, params: Some(c), .. } = &ev.kind {
                    let what: &str = &f.actors[usize::from(*actor)].queries[usize::from(*query)];
                    if what == "EventQueryCheckIsGet" && !credits(word(c, "ActorName")).is_empty() {
                        lost.push(format!("{} {} asks for an item the game has no flag for", p.display(), ev.name));
                    }
                }
                if owed.is_empty() {
                    continue;
                }
                seen += 1;
                let mut paid: BS<&str> = BS::new();
                let mut next: Option<u16> = crate::pickup_tiers::next_of(&ev.kind);
                for _ in &owed {
                    let Some(x) = next.and_then(|n| f.events.get(usize::from(n))) else {
                        break;
                    };
                    paid.extend(FLAGS.iter().filter(|g| sets(&x.kind, g)));
                    next = crate::pickup_tiers::next_of(&x.kind);
                }
                if paid != owed {
                    lost.push(format!("{} {}", p.display(), ev.name));
                }
            }
        }
    }
    (seen, lost)
}

fn sets(k: &Kd, flag: &str) -> bool {
    matches!(k, Kd::Action { params: Some(c), .. } if *c == crate::dungeon_credit::set_bool(flag.to_string()))
}

fn hooked(rf: &mut Rf, root: &P) {
    for path in gem::shared() {
        let raw: Vec<u8> = read_zs(rf, &root.join(&path));
        let b: Bf = Bf::parse(&raw).unwrap();
        for tier in [SECOND, THIRD] {
            let asks: usize = b.flows.iter().flat_map(|f| &f.events).filter(|e| matches!(&e.kind, Kd::Switch { params: Some(c), .. } if c.items.iter().any(|(_, v)| matches!(v, Vl::Str(s) if s == tier)))).count();
            assert!(asks > 0, "{path} never asks for {tier}");
        }
        for flag in FLAGS {
            assert!(b.flows.iter().flat_map(|f| &f.events).any(|e| sets(&e.kind, flag)), "{path} never sets {flag}");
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

fn signed(rf: &mut Rf, root: &P, table: &crate::rsizetable::Rst, list: &By, gold: &Golds) {
    let raw: Vec<u8> = read_zs(rf, &root.join(mark::MAPS));
    let old: BM<String, Nd> = maps_of(&rf.read_byml(mark::MAPS).unwrap());
    let new: BM<String, Nd> = maps_of(&By::parse(&raw).unwrap());
    let before: u32 = crate::rsizetable::load(rf).unwrap().get(mark::MAPS).unwrap();
    assert!(table.get(mark::MAPS).unwrap() >= before);
    assert!(old.keys().eq(new.keys()));
    let mut met: BS<(String, u64)> = BS::new();
    let (mut kept, mut boxed): (usize, usize) = (0, 0);
    for (name, was) in &old {
        let now: &Nd = &new[name];
        let (a, b): (Vec<&Nd>, Vec<&Nd>) = (mark::signs(was), mark::signs(now));
        assert_eq!(b.len(), a.len(), "{name} follows more or fewer spots than the game");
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
        assert_eq!(unsigned(now), unsigned(was), "{name} changed outside its followed spots");
    }
    assert_eq!(met, gold.keys().cloned().collect::<BS<(String, u64)>>(), "a Skulltula marker has no followed spot");
    assert_eq!((met.len(), kept), (114, 0), "a Skulltula of the game still reacts at tier 2");
    println!("AGONY GOLDS: {} followed through a marker ({boxed} of them in a box before), {kept} left as they were", met.len());
}

fn no_toggle(rf: &mut Rf, root: &P, list: &By) {
    let gone: &str = "Ootrr_AgonyMode_Treasure";
    assert!(!crate::difficulty::saved_flags::has(list, gone), "{gone} is still saved");
    crate::flow_extra::entries::check(rf, root).unwrap();
    for f in files_of(root) {
        let raw: Vec<u8> = if f.ends_with(".zs") { read_zs(rf, &root.join(&f)) } else { std::fs::read(root.join(&f)).unwrap() };
        assert!(!raw.windows(gone.len()).any(|w| w == gone.as_bytes()), "{f} names {gone}");
    }
    for flow in ["Npc_SkullDad", "Npc_Hylia_024"] {
        let path: String = format!("Event/EventFlow/{flow}.bfevfl.zs");
        if root.join(&path).is_file() {
            assert_eq!(read_zs(rf, &root.join(&path)), rf.read_zs(&path).unwrap(), "{path} differs from the game's");
        }
    }
    for l in crate::hints::languages(rf).unwrap() {
        let now: Vec<En> = sarc::parse(&read_zs(rf, &root.join(&l))).unwrap();
        let was: Vec<En> = sarc::parse(&rf.read_zs(&l).unwrap()).unwrap();
        let file: &str = crate::npc_hints::SKULL_FILE;
        let m: crate::msbt::Msbt = crate::msbt::parse(&sarc::get(&now, file).unwrap().data).unwrap();
        assert!(["8811", "8812"].iter().all(|k| m.find(k).is_none()), "{l} still has an answer of the toggle");
        assert_eq!(sarc::get(&now, file).unwrap().data, sarc::get(&was, file).unwrap().data, "{l}");
    }
}

fn worn_gems(rf: &mut Rf, root: &P, table: &crate::rsizetable::Rst, music: bool) {
    let vanilla: crate::rsizetable::Rst = crate::rsizetable::load(rf).unwrap();
    let (was, now): (By, By) = (By::parse(&rf.read_zs(crate::pickup_pack::rows::ACTOR_INFO).unwrap()).unwrap(), By::parse(&read_zs(rf, &root.join(crate::pickup_pack::rows::ACTOR_INFO))).unwrap());
    let heap = |y: &By, g: &str| -> i32 {
        let Some(Nd::I32(n)) = crate::pickup_pack::rows::find(y, g).unwrap().get(crate::pickup_pack::rows::HEAP) else {
            panic!("{g} has no heap size");
        };
        *n
    };
    for g in worn::GEMS {
        let path: String = pack_of(g);
        let raw: Vec<u8> = rf.read_zs(&path).unwrap();
        assert_eq!(read_zs(rf, &root.join(&path)), worn::gem_pack(&raw, music).unwrap(), "{g}");
        assert_eq!(heap(&now, g), heap(&was, g) + worn::HEAP_MORE, "{g}");
        assert!(table.get(&path) > vanilla.get(&path), "{g} has too little room");
    }
    assert!(vanilla.get(worn::GEM_AI).is_some() && table.get(worn::GEM_AI) > vanilla.get(worn::GEM_AI));
    for a in ["Enemy_Leever", "Enemy_Leever_Big", "Enemy_Leever_Fixed", "Enemy_Moblin", "Enemy_Moblin_Club"] {
        let path: String = pack_of(a);
        let raw: Vec<u8> = if root.join(&path).exists() { read_zs(rf, &root.join(&path)) } else { rf.read_zs(&path).unwrap() };
        let es: Vec<En> = sarc::parse(&raw).unwrap();
        let link: String = crate::difficulty::battle_bgm::linked(&es).unwrap()[0].clone();
        assert_eq!(crate::difficulty::battle_bgm::silent(&es, &link, 0).unwrap(), !music, "{a}");
        assert!(table.get(&link).is_some(), "{link} has no size");
    }
}

fn source(a: &Ai, i: usize, k: usize, name: &str) -> usize {
    usize::try_from(a.input(k, a.find_in(i, k, name).unwrap()).unwrap().src).unwrap()
}

fn kids(a: &Ai, i: usize) -> Vec<(String, usize)> {
    a.params[i].group(2).iter().map(|p| (a.s(p.b).to_string(), p.a as usize)).collect()
}

#[test]
fn an_agony_stone_proxy_is_present_only_before_tier_two_and_while_its_skulltula_lives() {
    let terms: Vec<Nd> = mark::gold_formula("Dead");
    let [tier, dead]: [u64; 2] = [FLAG, "Dead"].map(|f| u64::from(crate::flags::hash_name(f)));
    let shown = |two: bool, gone: bool| -> bool {
        let mut st: Vec<bool> = Vec::new();
        for t in &terms {
            let v: &[Nd] = t.as_arr().unwrap();
            match (&v[0], v.get(1)) {
                (Nd::U64(crate::bool_exp::OP_BOOL), Some(Nd::U64(h))) => {
                    assert!([tier, dead].contains(h), "a proxy asks for another flag");
                    st.push(if *h == tier { two } else { gone });
                }
                (Nd::U64(crate::bool_exp::OP_NOT), _) => {
                    let x: bool = st.pop().unwrap();
                    st.push(!x);
                }
                (Nd::U64(crate::bool_exp::OP_AND), _) => {
                    let (y, x): (bool, bool) = (st.pop().unwrap(), st.pop().unwrap());
                    st.push(x && y);
                }
                _ => panic!("a proxy formula holds {t:?}"),
            }
        }
        assert_eq!(st.len(), 1);
        st[0]
    };
    let got: [bool; 4] = [(false, false), (false, true), (true, false), (true, true)].map(|(two, gone)| shown(two, gone));
    assert_eq!(got, [true, false, false, false]);
}

fn icons(rf: &mut Rf, root: &P, table: &crate::rsizetable::Rst) {
    let vanilla: crate::rsizetable::Rst = crate::rsizetable::load(rf).unwrap();
    let outs: Vec<Ot> = icon::stage(rf).unwrap();
    assert_eq!(outs.len(), 4);
    for (o, (from, _)) in outs.iter().zip(icon::files(FIRST).into_iter().cycle()) {
        assert_eq!(std::fs::read(root.join(&o.path)).unwrap(), o.z, "{}", o.path);
        assert!(table.get(&o.path).is_some() && table.get(&o.path) == vanilla.get(&from), "{}", o.path);
    }
}

fn glows(rf: &mut Rf, root: &P, table: &crate::rsizetable::Rst) {
    let vanilla: crate::rsizetable::Rst = crate::rsizetable::load(rf).unwrap();
    let mut outs: Vec<Ot> = Vec::new();
    glow::stage(rf, &mut outs, &root.join("none")).unwrap();
    assert_eq!(outs.len(), 5 + glow::BUNDLES.len());
    for o in &outs {
        let raw: Vec<u8> = read_zs(rf, &root.join(&o.path));
        let (was, now): (Option<u32>, Option<u32>) = (vanilla.get(&o.path), table.get(&o.path));
        println!("AGONY GLOW {}: {} -> {} bytes, size table {was:?} -> {now:?}", o.path, o.old, raw.len());
        if o.old == 0 {
            let peer: Option<u32> = vanilla.get(&glow::bundle_file(glow::USER));
            assert!(peer.is_some() && now == peer, "{}", o.path);
            assert_eq!(raw, rf.zs.decompress(&o.z).unwrap(), "{}", o.path);
            continue;
        }
        assert!(raw.len() >= o.new && o.new > o.old, "{} lost our rows", o.path);
        assert!(now.unwrap() as usize >= was.unwrap() as usize + raw.len() - o.old, "{} has too little room", o.path);
    }
    assert!(!root.join(glow::bundle_file(glow::USER)).exists());
}

#[test]
fn agony_stone_icons_are_silver_and_gold_and_keep_their_outline_and_shadow() {
    let Some(r) = romfs() else {
        return;
    };
    let mut rf: Rf = Rf::open(&r).unwrap();
    let outs: Vec<Ot> = icon::stage(&mut rf).unwrap();
    assert_eq!(outs.len(), 4);
    for ((x, (path, name)), (from, _)) in outs.iter().zip([SECOND, THIRD].into_iter().flat_map(icon::files)).zip(icon::files(FIRST).into_iter().cycle()) {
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
        let (red, green, blue): (u64, u64, u64) = (sum(&now, 0), sum(&now, 1), sum(&now, 2));
        if name == SECOND {
            assert!(blue >= red && blue * 10 < red * 13 && now.px != old.px, "{path} is not silver");
        } else if name == THIRD {
            assert!(red > green && green > blue && red > blue * 2 && now.px != old.px, "{path} is not gold");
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

fn proxies(rf: &mut Rf, root: &P) -> usize {
    let mut n: usize = 0;
    for f in files_of(root).iter().filter(|f| f.starts_with("Banc/") && f.ends_with(".zs")) {
        let y: By = By::parse(&read_zs(rf, &root.join(f))).unwrap();
        let acts: &[Nd] = y.root.get("Actors").and_then(Nd::as_arr).unwrap_or(&[]);
        for m in acts.iter().filter(|a| text_of(a, "Gyaml") == mark::ACTOR) {
            let h: Option<u64> = crate::placement::hash_of(m);
            assert_eq!(acts.iter().filter(|a| crate::placement::hash_of(a) == h).count(), 1, "{f} has two actors with one hash");
            assert!(text_of(m.get("Presence").unwrap(), "FlagName").starts_with(mark::GOLD_EXP), "{f} has a marker that is not a Skulltula's");
            n += 1;
        }
    }
    n
}

#[test]
fn an_agony_stone_mod_marks_the_games_gold_skulltulas_and_no_key_item() {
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
    for f in ["Ootrr_AgonyWasOn", "Ootrr_AgonyAlive", "Ootrr_AgonyMiss"] {
        assert!(!crate::difficulty::saved_flags::has(&list, f), "{f} is still saved");
    }
    for f in FLAGS {
        assert!(crate::difficulty::saved_flags::has(&list, f), "{f} is not saved");
        let h: u64 = u64::from(crate::flags::hash_name(f));
        let r: Nd = rows_of(&list, "Bool").into_iter().find(|r| crate::bool_exp::row_hash(r) == Some(h)).unwrap();
        assert_eq!(r.get("DefaultValue"), Some(&Nd::Bool(false)), "{f}");
    }
    let exps: BM<u64, Nd> = rows_of(&list, "BoolExp").into_iter().filter_map(|x| crate::bool_exp::row_hash(&x).map(|h| (h, x))).collect();
    let table: crate::rsizetable::Rst = crate::rsizetable::Rst::parse(&read_zs(&mut rf, &root.join(crate::rsizetable::TABLE_PATH))).unwrap();
    for a in [mark::ACTOR, SECOND, THIRD] {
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
    let gold: Golds = golds(&mut rf, &root, &exps);
    assert_eq!((gold.len(), proxies(&mut rf, &root)), (114, 114));
    signed(&mut rf, &root, &table, &list, &gold);
    no_toggle(&mut rf, &root, &list);
    icons(&mut rf, &root, &table);
    glows(&mut rf, &root, &table);
    worn_gems(&mut rf, &root, &table, true);
    let line: &str = b.report.lines().find(|l| l.contains("until the second one is found")).unwrap();
    println!("AGONY BUILD: {line}");
    assert!(line.contains("114 Gold Skulltulas") && !line.contains(';'), "{line}");
    hooked(&mut rf, &root);
    let (_, lost): (usize, Vec<String>) = uncredited(&mut rf, &root);
    assert!(lost.is_empty(), "{lost:?}");
    let _ = std::fs::remove_dir_all(&load);
}

#[test]
fn agony_stone_density_counts_the_other_checks_within_ten_meters() {
    use spots::Density as De;
    let got: Vec<De> = [0, 1, 3, 4, 50].map(spots::density).to_vec();
    assert_eq!(got, [De::Isolated, De::Medium, De::Medium, De::Dense, De::Dense]);
}

fn tracked_in(rf: &mut Rf, root: Option<&P>, s: &St, sf: &Sf) -> spots::Tracked {
    let d: D = with(D::load().unwrap(), true);
    let p: Pl = pl(s).unwrap();
    let own = |f: &str| -> Option<PB> { root.map(|r| r.join(f)).filter(|x| x.is_file()) };
    let staged: Vec<String> = crate::difficulty::extras::files(rf).unwrap().into_iter().filter(|f| own(f).is_some()).collect();
    let mut maps: BM<String, By> = BM::new();
    let list: By = rf.read_byml(crate::chest_slot::LIST).unwrap();
    let t: spots::Tracked = spots::tracked(&d, sf, &list, &p.places, &staged, |f| {
        let y: By = match own(f) {
            Some(x) => By::parse(&read_zs(rf, &x))?,
            None => rf.read_byml(f)?,
        };
        maps.insert(f.to_string(), y.clone());
        Ok(y)
    })
    .unwrap();
    let met: BS<&str> = t.checks.iter().map(|c| c.name.as_str()).collect();
    let mut keys: usize = 0;
    let mut lost: BM<spots::Kind, BS<&str>> = BM::new();
    for (l, i) in &sf.placements {
        let key: bool = crate::progression_places::progression(&d, &p.places, i);
        for c in t.checks.iter().filter(|c| c.name == *l) {
            assert_eq!(c.key, key, "{l} holds {i}");
            keys += usize::from(key);
        }
    }
    assert!(keys > 0);
    let mut seen: BS<(&str, u64)> = BS::new();
    for c in &t.checks {
        let [f] = &c.files[..] else {
            panic!("{} is one check in {} map files", c.name, c.files.len());
        };
        assert!(seen.insert((f, c.hash)), "{} is tracked twice in {f}", c.name);
        let (a, same): (Nd, spots::Check) = spots::seat(&maps[f], c).unwrap();
        assert_eq!(&same, c);
        let at: [f32; 3] = crate::difficulty::ambush::vec3(&a, "Translate").unwrap();
        let near: BS<&str> = t
            .checks
            .iter()
            .filter(|o| o.name != c.name && crate::enemy_rando::gate_lock::map_of(&o.files[0]) == crate::enemy_rando::gate_lock::map_of(f))
            .filter(|o| {
                let b: [f32; 3] = crate::difficulty::ambush::vec3(&spots::seat(&maps[&o.files[0]], o).unwrap().0, "Translate").unwrap();
                (b[0] - at[0]).hypot(b[1] - at[1]).hypot(b[2] - at[2]) <= 10.0
            })
            .map(|o| o.name.as_str())
            .collect();
        assert_eq!(c.density, spots::density(near.len()), "{} in {f}", c.name);
        assert!(sf.placements.contains_key(&c.name) || (c.kind == spots::Kind::Skulltula && !c.key), "{} is not random", c.name);
    }
    for l in sf.placements.keys().filter(|l| !met.contains(l.as_str())) {
        let kind: spots::Kind = spots::kind_of(&d, l);
        lost.entry(kind).or_default().insert(l);
    }
    let lost: BM<spots::Kind, usize> = lost.into_iter().map(|(k, v)| (k, v.len())).collect();
    let mut told: BM<spots::Kind, usize> = t.skipped.clone();
    for (kind, name) in &t.unseen {
        assert!(!met.contains(name.as_str()), "{name} is tracked and left out");
        *told.entry(*kind).or_default() += 1;
    }
    println!("AGONY UNSEEN: {} locations", t.unseen.len());
    assert_eq!(told, lost, "the tally is not the placements that are left out");
    t
}

fn every_gold(rf: &mut Rf, t: &spots::Tracked) {
    let ours: BS<(&str, u64)> = t.checks.iter().filter(|c| c.kind == spots::Kind::Skulltula).map(|c| (c.files[0].as_str(), c.hash)).collect();
    let mut game: BS<(String, u64)> = BS::new();
    for f in crate::difficulty::extras::files(rf).unwrap() {
        let y: By = rf.read_byml(&f).unwrap();
        for a in y.root.get("Actors").and_then(Nd::as_arr).unwrap_or(&[]).iter().filter(|a| a.get("Gyaml").and_then(Nd::as_str).is_some_and(|g| g.starts_with(mark::SKULL))) {
            game.insert((f.clone(), crate::placement::hash_of(a).unwrap()));
        }
    }
    let game: BS<(&str, u64)> = game.iter().map(|(f, h)| (f.as_str(), *h)).collect();
    let missed: Vec<&str> = game.difference(&ours).map(|x| x.0).collect();
    assert_eq!(missed, ["Banc/DreamWorld/EnemyMuseum_Static.bcett.byml.zs"; 2], "a Gold Skulltula is not tracked");
    assert!(ours.is_subset(&game));
    assert_eq!(ours.iter().map(|x| x.1).collect::<BS<u64>>().len(), crate::gold_souls::COUNT);
}

fn per_map(what: &str, t: &spots::Tracked) {
    let mut n: BM<&str, usize> = BM::new();
    for c in &t.checks {
        *n.entry(crate::enemy_rando::gate_lock::map_of(&c.files[0])).or_default() += 1;
    }
    let mut kinds: BM<spots::Kind, usize> = BM::new();
    let mut dense: BM<spots::Density, usize> = BM::new();
    for c in &t.checks {
        *kinds.entry(c.kind).or_default() += 1;
        *dense.entry(c.density).or_default() += 1;
    }
    let (map, most): (&&str, &usize) = n.iter().max_by_key(|x| x.1).unwrap();
    println!("AGONY TRACKED {what}: {} checks, {kinds:?}, {dense:?}, skipped {:?}, largest map {map} with {most}", t.checks.len(), t.skipped);
    for (m, k) in &n {
        println!("AGONY TRACKED {what}: {m} {k}");
    }
}

#[test]
fn an_agony_stone_tracks_every_random_check_with_a_flag_and_every_gold_skulltula() {
    let Some(r) = romfs() else {
        return;
    };
    let d: D = D::load().unwrap();
    let g: Gn = gd(&d, &yes(), "agony stone tracked", &GO::default()).unwrap();
    let mut rf: Rf = Rf::open(&r).unwrap();
    let t: spots::Tracked = tracked_in(&mut rf, None, &yes(), &g.seed_file);
    per_map("DEFAULT", &t);
    for key in [false, true] {
        assert!(t.checks.iter().any(|c| c.kind == spots::Kind::Chest && c.key == key), "no chest with key {key}");
    }
    assert!(d.pots.locs.iter().any(|l| !g.seed_file.placements.contains_key(&l.name)));
    assert!(!t.checks.iter().any(|c| c.kind == spots::Kind::Breakable));
    assert!(t.checks.iter().any(|c| c.kind == spots::Kind::Skulltula && !g.seed_file.placements.contains_key(&c.name) && !c.key));
    assert!(t.skipped.get(&spots::Kind::Other).is_some_and(|n| *n > 0));
    every_gold(&mut rf, &t);
}

fn areas(rf: &mut Rf, root: &P, t: &spots::Tracked, report: &str) {
    let list: By = By::parse(&read_zs(rf, &root.join(crate::chest_slot::LIST))).unwrap();
    let exps: BM<u64, Nd> = rows_of(&list, "BoolExp").into_iter().filter_map(|x| crate::bool_exp::row_hash(&x).map(|h| (h, x))).collect();
    let bool_of = |f: &str| -> Nd { crate::bool_exp::tok(crate::bool_exp::OP_BOOL, Some(u64::from(crate::flags::hash_name(f)))) };
    let mut by: BM<&str, Vec<&spots::Check>> = BM::new();
    for c in &t.checks {
        by.entry(c.files[0].as_str()).or_default().push(c);
    }
    let (mut placed, mut bound, mut souls, mut nights): (usize, usize, usize, usize) = (0, 0, 0, 0);
    let mut lost: BM<spots::Kind, Vec<String>> = BM::new();
    for (f, cs) in &by {
        let y: By = By::parse(&read_zs(rf, &root.join(f))).unwrap();
        let acts: &[Nd] = y.root.get("Actors").and_then(Nd::as_arr).unwrap();
        let hashes: Vec<u64> = acts.iter().filter_map(crate::placement::hash_of).collect();
        let ours: Vec<&Nd> = acts.iter().filter(|a| text_of(a, "Gyaml").starts_with(area::HEAD)).collect();
        placed += ours.len();
        for a in &ours {
            let h: u64 = crate::placement::hash_of(a).unwrap();
            assert_eq!(hashes.iter().filter(|x| **x == h).count(), 1, "{f} has two actors with one hash");
        }
        for c in cs {
            let head: String = format!("{}_{:016x}", area::EXP, c.hash);
            let mine: Vec<&&Nd> = ours.iter().filter(|a| text_of(a.get("Presence").unwrap(), "FlagName").starts_with(&head)).collect();
            let [a] = mine[..] else {
                assert!(mine.is_empty(), "{} has {} areas in {f}", c.name, mine.len());
                lost.entry(c.kind).or_default().push(format!("{} in {f}", c.name));
                continue;
            };
            let from: Nd = spots::source(&y, c).unwrap();
            let night: bool = c.kind == spots::Kind::Skulltula && from.get("Dynamic").is_some_and(|d| d.get("Enemy_Skulltula_Gold_Nocturnal").is_some());
            nights += usize::from(night);
            assert_eq!(text_of(a, "Gyaml"), area::size_of(c.key, c.density, night).unwrap().name, "{}", c.name);
            assert_eq!(crate::difficulty::ambush::vec3(a, "Translate"), crate::difficulty::ambush::vec3(&from, "Translate"), "{}", c.name);
            let name: &str = text_of(a.get("Presence").unwrap(), "FlagName");
            let terms: &[Nd] = exps[&u64::from(crate::flags::hash_name(name))].get("Values").and_then(Nd::as_arr).unwrap();
            let own: Option<Vec<Nd>> = from.get("Presence").map(|p| crate::difficulty::enemy_presence::terms(&list, p).unwrap().1);
            bound += usize::from(own.is_some());
            souls += usize::from(c.kind == spots::Kind::Enemy && from.get("Presence").is_some_and(|p| text_of(p, "FlagName").starts_with(crate::enemy_souls::souls::FLAG_PREFIX)));
            assert_eq!(terms[..2], [bool_of(FLAG), bool_of(&c.flag)], "{}", c.name);
            assert_eq!(terms, area::formula(&c.flag, own), "{}", c.name);
            assert!(spots::is_bool(&list, &c.flag), "{} has no flag {}", c.name, c.flag);
        }
    }
    let gone: BM<spots::Kind, usize> = lost.iter().map(|(k, v)| (*k, v.len())).collect();
    println!("AGONY AREAS: {placed} placed for {} checks, {bound} with a condition of their source, {souls} enemies that wait for a soul, left out {gone:?}", t.checks.len());
    let foes: usize = t.checks.iter().filter(|c| c.kind == spots::Kind::Enemy).count();
    assert!(souls * 10 > foes * 9, "only {souls} of {foes} enemy areas wait for a soul");
    for (k, v) in &lost {
        println!("AGONY LEFT OUT {k:?}: {:?}", &v[..v.len().min(12)]);
    }
    for l in report.lines().filter(|l| l.contains("areas sense") || l.contains("do not sense")) {
        println!("AGONY NOTE: {l}");
    }
    assert!(report.contains(&format!("{placed} areas sense the random checks")));
    assert_eq!(placed, t.checks.len(), "a tracked check has no area");
    assert_eq!(nights, 30, "the game has 30 night-only Gold Skulltulas");
}

#[test]
fn an_agony_stone_mod_with_everything_shuffled_seats_every_kind_of_check() {
    let Some(r) = romfs() else {
        return;
    };
    let mut s: St = yes();
    for k in ["shuffle_skulltulas", "shuffle_pots", "shuffle_crates", "shuffle_rocks", "shuffle_grass", "shuffle_freestanding_items", crate::enemy_insanity::plan::SETTING] {
        s.set(k, V::s("all")).unwrap();
    }
    s.set("shuffle_beehives", V::Bool(true)).unwrap();
    s.set(crate::enemy_souls::SETTING, V::Bool(true)).unwrap();
    let g: Gn = gd(&D::load().unwrap(), &s, "agony stone tracked", &GO::default()).unwrap();
    let (b, load): (Bu, PB) = build(&g, &r, "agony_stone_tracked");
    let mut rf: Rf = Rf::open(&r).unwrap();
    let t: spots::Tracked = tracked_in(&mut rf, Some(&b.root.join("romfs")), &s, &g.seed_file);
    per_map("FULL", &t);
    for k in [spots::Kind::Chest, spots::Kind::Breakable, spots::Kind::Skulltula, spots::Kind::Loose, spots::Kind::Enemy] {
        assert!(t.checks.iter().any(|c| c.kind == k), "no {k:?} is tracked");
    }
    areas(&mut rf, &b.root.join("romfs"), &t, &b.report);
    let _ = std::fs::remove_dir_all(&load);
}

#[test]
fn agony_stone_pickups_are_built_under_the_names_a_player_spawns() {
    let ws: Vec<crate::slice::seed_packs::Want> = gem::wants().unwrap();
    assert_eq!(ws.len(), 2);
    for (w, (item, name)) in ws.iter().zip([(SECOND, "Obj_AgonyStone_Silver"), (THIRD, "Obj_AgonyStone_Golden")]) {
        let (s, _): (crate::pickup_pack::Spec, crate::pickup_pack::Layers) = w.spec().unwrap();
        assert_eq!((s.name.as_str(), s.item.as_str(), s.style), (name, item, crate::pickup_pack::Style::Touch));
        assert!(SPAWN_NOTE.contains(name), "{name}");
    }
    assert!(SPAWN_NOTE.contains("actor spawn --type Obj_AgonyStone_Silver --ahead 2"));
    let shown = |flag: &str, want: [&str; 4]| -> [bool; 4] {
        let ns: Vec<String> = gem::names_shown(flag).unwrap();
        want.map(|w| ns.iter().any(|n| n == w))
    };
    let all: [&str; 4] = [SECOND, gem::GROUND, THIRD, gem::GROUND_3];
    assert_eq!(shown(FLAG, all), [true; 4]);
    assert_eq!(shown(FLAG_3, all), [false, false, true, true]);
    for (item, pack, _) in gem::MADE {
        assert_eq!(gem::pick_of(item).map(|p| p.pack), Some(pack.to_string()));
        assert_eq!(gem::by_pack(pack).map(|p| p.content), Some(item.to_string()));
    }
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
    for (item, ground, _) in gem::MADE {
        let path: String = pack_of(ground);
        let raw: Vec<u8> = read_zs(rf, &root.join(&path));
        assert_eq!(table.get(&path), Some(crate::pickup_pack::sizes::pack_size(raw.len()).unwrap()));
        for t in gem::TABLES {
            let y: By = By::parse(&read_zs(rf, &root.join(t))).unwrap();
            let n: usize = y.root.as_arr().unwrap().iter().filter(|r| crate::pickup_pack::rows::id(r) == Some(ground)).count();
            assert_eq!(n, 1, "{ground} has {n} rows in {t}");
        }
        let es: Vec<En> = sarc::parse(&raw).unwrap();
        let pouch: By = By::parse(&sarc::get(&es, &crate::pickup_pack::actor::pouch_file(ground)).unwrap().data).unwrap();
        assert_eq!(pouch.root.get(crate::pickup_pack::actor::AUTO_GET), Some(&Nd::Bool(true)), "{ground} must be collected by touch");
        assert!(text_of(&pouch.root, crate::pickup_pack::actor::POUCH_ACTOR).contains(&format!("{item}.")), "{ground} gives another item");
        for k in [crate::pickup_pack::kit::MANY, crate::pickup_pack::kit::AT_MAX] {
            assert_eq!(pouch.root.get(k), Some(&Nd::Bool(true)), "{ground} {k}");
        }
        let gives: Vec<En> = sarc::parse(&read_zs(rf, &root.join(pack_of(item)))).unwrap();
        let held: By = By::parse(&sarc::get(&gives, &crate::pickup_pack::actor::pouch_file(item)).unwrap().data).unwrap();
        assert!(text_of(&held.root, "BundleActor").contains(&format!("{FIRST}.")), "{item} does not bring the first gem");
    }
    for flow in crate::frost::trigger::PICKUPS {
        let b: Bf = Bf::parse(&read_zs(rf, &root.join(format!("Event/EventFlow/{flow}.bfevfl.zs")))).unwrap();
        if b.flows.iter().any(|f| f.name == flow && gem::tiered(f)) {
            continue;
        }
        for (n, flag) in [(SECOND, FLAG), (gem::GROUND, FLAG), (THIRD, FLAG), (THIRD, FLAG_3), (gem::GROUND_3, FLAG), (gem::GROUND_3, FLAG_3)] {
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
                k => sets(k, flag),
            });
            assert!(credited, "{flow} does not set {flag} for {n}");
        }
    }
}

#[test]
fn a_default_seed_holds_the_agony_stone_pickups_only_when_the_build_asks_for_them() {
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
    for a in [SECOND, THIRD, gem::GROUND, gem::GROUND_3, mark::ACTOR] {
        assert!(!plain.contains(&pack_of(a)), "a default build holds {a}");
    }
    for g in worn::GEMS {
        assert!(!plain.contains(&pack_of(g)), "a default build holds {g}");
    }
    let words: [&str; 13] = [SECOND, THIRD, gem::GROUND, gem::GROUND_3, mark::ACTOR, FLAG, FLAG_3, area::HEAD, area::EXP, glow::WEAK_CALL, glow::BUNDLES[0].user, glow::BUNDLES[1].user, glow::BUNDLES[2].user];
    assert!(!plain.iter().any(|f| f.contains(area::HEAD)));
    for f in glow::sources().into_iter().chain(glow::BUNDLES.iter().map(|b| glow::bundle_file(b.user))) {
        assert!(!plain.contains(&f), "a default build holds {f}");
    }
    let said: [Vec<u8>; 2] = ["Silver Echo Gem", "Golden Echo Gem"].map(|t| t.encode_utf16().flat_map(u16::to_le_bytes).collect());
    for f in plain.iter().filter(|f| f.ends_with(".zs")) {
        let raw: Vec<u8> = read_zs(&mut rf, &off_root.join(f));
        assert!(!said.iter().any(|t| raw.windows(t.len()).any(|x| x == t.as_slice())), "a default build holds gem text in {f}");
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
    let opts: crate::fight::extra::BehaviorOpts = crate::fight::extra::BehaviorOpts { progressive_echo_gem: true, no_battle_music: true, ..Default::default() };
    let on: Bu = crate::slice::edit::build_for_behaviors(&g.seed_file, &r, &load, "ootrr-agony", crate::modpack::Host::Longshot, None, &opts).unwrap();
    let root: PB = on.root.join("romfs");
    assert_eq!(g.seed_file.to_text(), before);
    assert!(on.report.contains(SPAWN_NOTE) && !on.report.contains(NOTE));
    let all: BS<String> = files_of(&root);
    assert!(plain.is_subset(&all), "the gem build lost a file of the default build");
    let table: crate::rsizetable::Rst = crate::rsizetable::Rst::parse(&read_zs(&mut rf, &root.join(crate::rsizetable::TABLE_PATH))).unwrap();
    spawnable(&mut rf, &root, &table);
    let mut spoken: usize = 0;
    for f in crate::hints::languages(&mut rf).unwrap() {
        let es: Vec<En> = sarc::parse(&read_zs(&mut rf, &root.join(&f))).unwrap();
        let m: crate::msbt::Msbt = crate::msbt::parse(&sarc::get(&es, crate::bombchu_bag::text::MESSAGES).unwrap().data).unwrap();
        let line = |item: &str, k: &str| -> String { crate::msbt::to_markup(&m.text(&format!("{item}_{k}")).unwrap()) };
        assert_eq!((line(SECOND, "Name"), line(THIRD, "Name")), ("Silver Echo Gem".to_string(), "Golden Echo Gem".to_string()), "{f}");
        assert_eq!(line(SECOND, "GetMessage"), "You got the Silver Echo Gem!\nGlows dimly near checks, pulses up close.", "{f}");
        assert_eq!(line(THIRD, "GetMessage"), "You got the Golden Echo Gem!\nPulses bright gold near key items.", "{f}");
        spoken += 1;
    }
    assert!(spoken > 1);
    for a in [SECOND, THIRD, mark::ACTOR] {
        assert!(all.contains(&pack_of(a)) && table.get(&pack_of(a)).is_some(), "{a}");
    }
    let list: By = By::parse(&read_zs(&mut rf, &root.join(crate::chest_slot::LIST))).unwrap();
    for f in FLAGS {
        let h: u64 = u64::from(crate::flags::hash_name(f));
        let row: Nd = rows_of(&list, "Bool").into_iter().find(|x| crate::bool_exp::row_hash(x) == Some(h)).unwrap();
        assert_eq!(row.get("DefaultValue"), Some(&Nd::Bool(false)), "{f}");
    }
    let exps: BM<u64, Nd> = rows_of(&list, "BoolExp").into_iter().filter_map(|x| crate::bool_exp::row_hash(&x).map(|h| (h, x))).collect();
    let gold: Golds = golds(&mut rf, &root, &exps);
    assert_eq!((gold.len(), proxies(&mut rf, &root)), (114, 114));
    signed(&mut rf, &root, &table, &list, &gold);
    no_toggle(&mut rf, &root, &list);
    icons(&mut rf, &root, &table);
    glows(&mut rf, &root, &table);
    worn_gems(&mut rf, &root, &table, false);
    hooked(&mut rf, &root);
    let (_, lost): (usize, Vec<String>) = uncredited(&mut rf, &root);
    assert!(lost.is_empty(), "{lost:?}");
    assert!(crate::flow_extra::analyzed::worked(&mut rf, &root).unwrap().is_none());
    println!("AGONY SPAWNED: {} Skulltula markers, {} files more than the default build", gold.len(), all.len() - plain.len());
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
    let (chests, grounds): (usize, usize) = copies_climb(&mut rf, &root);
    println!("AGONY {one} {two}: {to:?}, {seen} gives of an upper gem, {} without its flags, {chests} chest and {grounds} ground flows climb three tiers", lost.len());
    assert!(lost.is_empty() && seen > 0, "{to:?} {lost:?}");
    assert!([one, two].iter().all(|k| *k != "chest") || chests > 0, "no chest flow asks which gem is owned");
    assert!([one, two].iter().all(|k| *k != "ground") || grounds > 0, "no pickup flow asks which gem is owned");
    let table: crate::rsizetable::Rst = crate::rsizetable::Rst::parse(&read_zs(&mut rf, &root.join(crate::rsizetable::TABLE_PATH))).unwrap();
    spawnable(&mut rf, &root, &table);
    let _ = std::fs::remove_dir_all(&load);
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
