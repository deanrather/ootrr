use std::collections::BTreeSet as BS;

use super::check::{asks_after, check};
use super::emit::patch;
use super::facts::{self, action, CLEAN, END, LENT, START};
use super::plan::{windows, Window};
use super::scenes::{How, Row, Why, ROWS, TWINS};
use super::{files, live, sources, stage};
use crate::bfevfl::{Bf, Flow, Kind};
use crate::qol::{self, Skip};
use crate::romfs::Romfs;
use crate::staging::Out;
use crate::story_skip::Village;

const DIR: &str = "Event/EventFlow";
const EXT: &str = ".bfevfl.zs";
const SHADOW: &str = "Dm_MelodyGet_Shadow";

pub(super) fn game() -> Option<Romfs> {
    let p: std::path::PathBuf = ootrr_game::test_romfs::path();
    if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
        eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
        return None;
    }
    Some(Romfs::open(&p).unwrap())
}

fn names(rf: &Romfs) -> Vec<String> {
    rf.list(DIR).unwrap().iter().filter_map(|n| n.rsplit('/').next()?.strip_suffix(EXT).map(str::to_string)).collect()
}

pub(super) fn read(rf: &mut Romfs, flow: &str) -> Bf {
    Bf::parse(&rf.read_zs(&format!("{DIR}/{flow}{EXT}")).unwrap()).unwrap()
}

fn scripted(n: &str) -> bool {
    !n.contains('.') && (n.starts_with("Goto_") || n.starts_with("DmF_") || (n.starts_with("Dm_") && !n.starts_with("Dm_SY")))
}

fn marks(b: &Bf, what: &str) -> usize {
    b.flows.iter().map(|f| f.events.iter().filter(|e| action(f, &e.kind) == what).count()).sum()
}

fn has(b: &Bf, what: &str) -> bool {
    let f: &Flow = &b.flows[0];
    (0..f.events.len()).any(|i| facts::of(f, u16::try_from(i).unwrap()).hard == Some(what))
}

#[test]
fn the_table_names_every_script_in_the_game() {
    let Some(mut rf) = game() else {
        return;
    };
    let all: BS<String> = names(&rf).into_iter().collect();
    let mut found: Vec<String> = Vec::new();
    for n in all.iter().filter(|n| scripted(n)) {
        let b: Bf = read(&mut rf, n);
        if b.tls.is_empty() {
            let row: Option<&Row> = ROWS.iter().find(|r| r.scene == n);
            assert!(row.is_some(), "{n} is not in the table");
            assert_eq!(marks(&b, START) > 0, row.is_some_and(|r| matches!(r.how, How::Off(Why::Marked))), "{n}");
            found.push(n.clone());
        }
    }
    assert_eq!(found, ROWS.iter().map(|r| r.scene).collect::<Vec<_>>());
    let twins: Vec<&str> = ROWS.iter().map(|r| r.scene).filter(|s| all.contains(&format!("{s}.110"))).collect();
    assert_eq!(twins, TWINS);
}

#[test]
fn feat_every_live_scene_gets_its_skips_and_passes_the_check() {
    let Some(mut rf) = game() else {
        return;
    };
    let mut wrong: Vec<String> = Vec::new();
    let mut skips: usize = 0;
    for r in live() {
        for name in files(r) {
            let mut b: Bf = read(&mut rf, &name);
            let was: Bf = b.clone();
            let w: Vec<Window> = windows(&b.flows[0]);
            let again: Vec<String> = w.iter().flat_map(|w| &w.rest).map(|i| facts::told(&was.flows[0], *i)).collect();
            let f: &Flow = &was.flows[0];
            let talks: u32 = (0..f.events.len()).map(|i| facts::of(f, u16::try_from(i).unwrap()).talks).sum();
            let want: &str = match (again.is_empty(), talks) {
                _ if matches!(r.how, How::Script(_)) => "Script",
                _ if w.is_empty() => "none",
                (false, _) => "Land",
                (true, 0) => "Auto",
                (true, _) => "Windows",
            };
            let n: usize = patch(&mut b, r.how).unwrap_or_else(|e| panic!("{name}: {e}"));
            println!("{name} {want} {n} skips, {} of {talks} messages, again {again:?}", w.iter().map(|w| w.talks).sum::<u32>());
            if !format!("{:?}", r.how).starts_with(want) {
                wrong.push(format!("{name} is {want}"));
            }
            assert_eq!(check(&b.flows[0]).unwrap(), n, "{name}");
            assert_eq!((marks(&b, START), marks(&b, END)), (n, n), "{name}");
            b.write_checked().unwrap();
            skips += n;
        }
    }
    println!("{skips} skips in {} scenes", live().count());
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn feat_choices_items_and_signals_are_found_in_the_scenes_known_for_them() {
    let Some(mut rf) = game() else {
        return;
    };
    let mut with = |what: &str| -> Vec<&str> { live().map(|r| r.scene).filter(|s| has(&read(&mut rf, s), what)).collect() };
    assert_eq!(
        with("a choice"),
        [
            "Dm_DeathMtTrail_0050",
            "Dm_DesertColossus_0025",
            "Dm_Gerudo_0025",
            "Dm_HrlCastle_0035",
            "Dm_HrlCastle_0050",
            "Dm_InsideJabu_Jabu_0050",
            "Dm_MelodyGet_Saria",
            "Dm_Zora_0010"
        ]
    );
    assert_eq!(
        with("a signal to the scenery"),
        [
            "Dm_DeathMtTrail_0005",
            "Dm_DodongoCave_0020",
            "Dm_FireTemple_0026",
            "Dm_ForestTemple_0005",
            "Dm_ForestTemple_0007",
            "Dm_InsideGanonCastle_0035",
            "Dm_InsideGanonCastle_0060",
            "Dm_WaterTemple_0000",
        ]
    );
    for r in ROWS.iter().filter(|r| matches!(r.how, How::Off(Why::NoPlace))) {
        assert!(windows(&read(&mut rf, r.scene).flows[0]).is_empty(), "{} has a place for a skip now", r.scene);
    }
}

#[test]
fn feat_a_scene_part_that_another_scene_plays_holds_no_skip_of_its_own() {
    let Some(mut rf) = game() else {
        return;
    };
    let ours: Vec<&str> = live().map(|r| r.scene).collect();
    let mut lent: BS<(String, String)> = BS::new();
    for n in names(&rf).iter().filter(|n| !n.contains('.')) {
        for f in &read(&mut rf, n).flows {
            for e in &f.events {
                if let Kind::Sub { flow, entry, .. } = &e.kind {
                    if ours.contains(&flow.as_str()) && flow != n {
                        lent.insert((flow.clone(), entry.clone()));
                    }
                }
            }
        }
    }
    assert!(lent.remove(&("Dm_LostWood_0030".to_string(), "EntryPoint0".to_string())));
    assert_eq!(lent, LENT.iter().map(|(f, e)| (f.to_string(), e.to_string())).collect());
    for (flow, entry) in LENT {
        let mut b: Bf = read(&mut rf, flow);
        patch(&mut b, How::Auto).unwrap();
        let f: &Flow = &b.flows[0];
        let main: u16 = f.entries.iter().find(|e| e.name == entry).unwrap().main;
        let held: BS<u16> = facts::reach(f, &[main], crate::flow_ops::NONE, facts::every);
        assert!(!held.iter().any(|i| [START, END].contains(&action(f, &f.events[usize::from(*i)].kind))), "{flow}:{entry}");
    }
}

#[test]
fn feat_the_waterfall_and_king_zora_get_their_proven_skips() {
    let Some(mut rf) = game() else {
        return;
    };
    for (scene, n, added) in [("Dm_ZoraRiver_0010", 1, 8), ("Dm_Zora_0010", 4, 26)] {
        let r: &Row = ROWS.iter().find(|r| r.scene == scene).unwrap();
        let was: Bf = read(&mut rf, scene);
        let mut b: Bf = was.clone();
        assert_eq!(patch(&mut b, r.how).unwrap(), n, "{scene}");
        assert_eq!((marks(&b, START), marks(&b, END)), (n, n), "{scene}");
        assert_eq!(b.flows[0].events.len() - was.flows[0].events.len(), added, "{scene}");
        b.write_checked().unwrap();
        assert!(patch(&mut b, r.how).is_err(), "{scene}");
    }
}

fn clean(rf: &mut Romfs, flow: &str, entry: &str, seen: &mut BS<(String, String)>) {
    if !seen.insert((flow.to_string(), entry.to_string())) {
        return;
    }
    let b: Bf = read(rf, flow);
    let f: &Flow = &b.flows[0];
    let main: u16 = f.entries.iter().find(|e| e.name == entry).unwrap_or_else(|| panic!("{flow} has no {entry}")).main;
    for i in facts::reach(f, &[main], crate::flow_ops::NONE, facts::every) {
        let x: facts::Facts = facts::of(f, i);
        assert_eq!((x.talks, x.hard, x.settled()), (0, None, Some(Vec::new())), "{flow}:{entry} {}", f.events[usize::from(i)].name);
        if let Kind::Sub { flow: to, entry, .. } = &f.events[usize::from(i)].kind {
            let to: String = if to.is_empty() { flow.to_string() } else { to.clone() };
            clean(rf, &to, entry, seen);
        }
    }
}

#[test]
fn feat_the_flows_a_skip_may_call_hold_nothing_a_skip_would_break() {
    let Some(mut rf) = game() else {
        return;
    };
    let mut seen: BS<(String, String)> = BS::new();
    for (flow, entry) in CLEAN {
        clean(&mut rf, flow, entry, &mut seen);
    }
}

#[test]
fn feat_no_flow_in_the_game_asks_about_a_skip_right_after_a_scene_we_change() {
    let Some(mut rf) = game() else {
        return;
    };
    let ours: Vec<&str> = live().map(|r| r.scene).collect();
    for n in names(&rf) {
        let b: Bf = read(&mut rf, &n);
        for f in b.flows.iter().filter(|f| f.events.iter().any(|e| facts::query(f, &e.kind) == facts::SKIPPED)) {
            for s in &ours {
                assert!(!asks_after(f, s), "{n} asks after {s}");
            }
        }
    }
}

#[test]
fn feat_only_the_live_scenes_and_the_movie_lock_are_written() {
    let Some(mut rf) = game() else {
        return;
    };
    let empty: std::path::PathBuf = std::env::temp_dir().join(format!("ootrr_cutscene_skips_{}", std::process::id()));
    let mut outs: Vec<Out> = Vec::new();
    stage(&mut rf, &mut outs, &empty).unwrap();
    let scenes: BS<String> = outs.iter().map(|o| o.path.clone()).collect();
    let want: BS<String> = sources().into_iter().collect();
    assert_eq!(scenes.symmetric_difference(&want).collect::<Vec<_>>(), Vec::<&String>::new());
    for (skip, skip_all) in [(Skip::All, false), (Skip::Off, true), (Skip::Story, true), (Skip::All, true)] {
        let o: qol::Opts = qol::Opts { skip, skip_all, ..qol::Opts::default() };
        assert!(o.any(), "{skip:?} {skip_all}");
        let lock: Vec<Out> = qol::stage(&mut rf, &o, &|_| None).unwrap();
        assert_eq!(lock.iter().map(|o| o.path.as_str()).collect::<Vec<_>>(), [qol::skip::FILE], "{skip:?} {skip_all}");
    }
}

#[test]
fn feat_the_skips_fit_on_the_story_cuts_with_the_village_bypassed_or_played() {
    let Some(mut rf) = game() else {
        return;
    };
    let empty: std::path::PathBuf = std::env::temp_dir().join(format!("ootrr_cutscene_skips_on_cuts_{}", std::process::id()));
    for village in [Village::Bypassed, Village::Played] {
        let mut outs: Vec<Out> = crate::story_skip::stage(&mut rf, &|_| None, village).unwrap();
        let before: usize = outs.len();
        stage(&mut rf, &mut outs, &empty).unwrap();
        assert!(outs.len() > before, "{village:?}");
        for o in outs.iter().filter(|o| o.path.ends_with(EXT)) {
            let b: Bf = Bf::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            assert!(marks(&b, START) == marks(&b, END), "{village:?} {}", o.path);
        }
    }
}

#[test]
fn feat_the_nocturne_scene_says_one_line_and_gives_the_check_outside_the_skips() {
    let Some(mut rf) = game() else {
        return;
    };
    let none: &dyn Fn(&str) -> Option<Vec<u8>> = &|_| None;
    let path: String = format!("{DIR}/{SHADOW}{EXT}");
    let staged: Vec<Out> = crate::story_skip::stage_sheik(&mut rf, none, Village::Played).unwrap();
    let out: &Out = staged.iter().find(|o| o.path == path).unwrap();
    let mut b: Bf = Bf::parse(&rf.zs.decompress(&out.z).unwrap()).unwrap();
    let before: Vec<Window> = windows(&b.flows[0]);
    assert_eq!(before.iter().map(|w| w.talks).collect::<Vec<u32>>(), [1, 0]);
    assert_eq!(patch(&mut b, How::Windows).unwrap(), 2);
    assert_eq!(check(&b.flows[0]).unwrap(), 2);
    let f: &Flow = &b.flows[0];
    for skip in [false, true] {
        let seen: Vec<String> = played(f, "EntryPoint0", skip);
        let at = |what: &str| -> Vec<usize> { seen.iter().enumerate().filter(|(_, s)| s.contains(what)).map(|(i, _)| i).collect() };
        let (talks, gives): (Vec<usize>, Vec<usize>) = (at("EventTalk "), at("GetPouchContentByActorName"));
        assert_eq!(gives.len(), 1, "{skip}: {seen:#?}");
        assert!(talks.len() == 1 && seen[talks[0]].contains("Dm_MelodyGet_Shadow_0018") && talks[0] < gives[0], "{skip}: {seen:#?}");
        assert!(at("Dm_SY_Ocarina").is_empty(), "{skip}: {seen:#?}");
        let (starts, ends): (Vec<usize>, Vec<usize>) = (at(START), at(END));
        assert_eq!((starts.len(), ends.len()), (2, 2), "{skip}: {seen:#?}");
        assert!(ends[0] < gives[0] && gives[0] < starts[1], "{skip}: {seen:#?}");
    }
    let (subs, main): (&Vec<u16>, u16) = f.entries.iter().find(|e| e.name == "C13").map(|e| (&e.subs, e.main)).unwrap();
    assert!(subs.contains(&main));
}

fn played(f: &Flow, entry: &str, skip: bool) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut todo: Vec<u16> = vec![f.entries.iter().find(|e| e.name == entry).unwrap().main];
    while let Some(i) = todo.pop() {
        assert!(out.len() < 2000, "{} runs for ever", f.name);
        let Some(e) = f.events.get(usize::from(i)) else {
            continue;
        };
        match &e.kind {
            Kind::Action { next, params, .. } => {
                out.push(format!("{} {params:?}", action(f, &e.kind)));
                todo.push(*next);
            }
            Kind::Switch { cases, .. } => {
                let want: u32 = u32::from(!skip);
                let other: Option<&crate::bfevfl::Case> = cases.first().filter(|_| facts::query(f, &e.kind) != facts::SKIPPED);
                todo.extend(cases.iter().find(|c| c.val == want).or(other).map(|c| c.ev));
            }
            Kind::Fork { join, forks } => {
                todo.push(*join);
                todo.extend(forks.iter().rev());
            }
            Kind::Join { next } => todo.push(*next),
            Kind::Sub { next, flow, entry, .. } => {
                todo.push(*next);
                if flow.is_empty() || *flow == f.name {
                    todo.push(f.entries.iter().find(|x| x.name == *entry).unwrap().main);
                } else {
                    out.push(format!("sub {flow}:{entry}"));
                }
            }
            _ => panic!("{} holds an unknown event", f.name),
        }
    }
    out
}
