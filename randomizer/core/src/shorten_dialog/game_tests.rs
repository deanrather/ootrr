use std::collections::BTreeSet as BS;

use super::routes::{ends, spins, Ends};
use super::rows::{Row, ROWS, SILENT};
use super::{files, id, patch, plain, sources, stage, stage_text, talks, FILE, LABEL, TAG};
use crate::bfevfl::{Bf, Flow, Kind, Val};
use crate::cutscene_skips::facts::{every, reach};
use crate::flow_ops::{action_of, next_of, NONE};
use crate::romfs::Romfs;
use crate::staging::Out;
use crate::story_skip::{Village, NOCTURNE, NOCTURNE_LINE};

const DIN: &str = "Dm_FairyFountain_Din";
const MET: &str = "FirstTimeAnother";
const AGAIN: [&str; 8] = ["VisitedNoAbility", "GreatFairy_RestCheck", "GreatFairy_Disappear", "DontPay1", "DontPay2", "Pay", "RecoverSequence", "C10-1"];

fn game() -> Option<Romfs> {
    let p: std::path::PathBuf = ootrr_game::test_romfs::path();
    if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
        eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
        return None;
    }
    Some(Romfs::open(&p).unwrap())
}

fn read(rf: &mut Romfs, flow: &str) -> Bf {
    Bf::parse(&rf.read_zs(&format!("Event/EventFlow/{flow}.bfevfl.zs")).unwrap()).unwrap()
}

fn gives(flow: &str, f: &Flow) -> BS<u16> {
    let d: crate::flow_locations::Data = crate::flow_locations::Data::load().unwrap();
    let file: String = format!("{}.bfevfl", flow.trim_end_matches(".110"));
    let names: BS<String> = d.locs.into_iter().flat_map(|l| l.edits).filter(|e| e.file == file).map(|e| e.event).collect();
    let out: BS<u16> = (0..f.events.len()).filter(|i| names.contains(&f.events[*i].name)).map(|i| u16::try_from(i).unwrap()).collect();
    assert_eq!(out.len(), names.len(), "{flow}");
    out
}

fn said(f: &Flow) -> BS<u16> {
    let v: Val = Val::Str(id());
    (0..f.events.len()).filter(|i| f.events[*i].kind.params().and_then(|c| c.get("MessageId")) == Some(&v)).map(|i| u16::try_from(i).unwrap()).collect()
}

struct Pair {
    name: String,
    row: &'static Row,
    was: Flow,
    now: Flow,
    gone: BS<u16>,
}

fn pairs(rf: &mut Romfs) -> Vec<Pair> {
    let mut out: Vec<Pair> = Vec::new();
    for row in &ROWS {
        for name in files(row) {
            let mut b: Bf = read(rf, &name);
            assert_eq!(b.flows.len(), 1, "{name}");
            let was: Flow = b.flows[0].clone();
            let n: usize = patch(&mut b, row).unwrap();
            b.write_checked().unwrap();
            let mut gone: BS<u16> = talks(&was, row).unwrap();
            gone.retain(|i| was.events[usize::from(*i)].name != row.line);
            assert_eq!(gone.len(), n, "{name}");
            out.push(Pair { name, row, was, now: b.flows.remove(0), gone });
        }
    }
    out
}

fn skim(f: &Flow, over: impl Fn(u16) -> bool, from: u16) -> u16 {
    let mut at: u16 = from;
    while at != NONE && over(at) {
        at = next_of(&f.events[usize::from(at)].kind).unwrap();
    }
    at
}

fn shape(k: &Kind, to: impl Fn(u16) -> u16) -> Kind {
    let mut k: Kind = k.clone();
    match &mut k {
        Kind::Action { next, .. } | Kind::Sub { next, .. } | Kind::Join { next } => *next = to(*next),
        Kind::Fork { join, forks } => {
            *join = to(*join);
            forks.iter_mut().for_each(|x| *x = to(*x));
        }
        Kind::Switch { cases, .. } | Kind::SubSwitch { cases, .. } => cases.iter_mut().for_each(|c| c.ev = to(c.ev)),
        Kind::Label { .. } => {}
    }
    k
}

#[test]
fn feat_every_event_that_stays_leads_to_the_same_next_event() {
    let Some(mut rf) = game() else {
        return;
    };
    let (mut cut, mut waits, mut flows): (usize, usize, usize) = (0, 0, 0);
    for p in pairs(&mut rf) {
        let n: u16 = u16::try_from(p.was.events.len()).unwrap();
        let before = |t: u16| -> u16 { skim(&p.was, |i| p.gone.contains(&i), t) };
        let after = |t: u16| -> u16 { skim(&p.now, |i| i >= n, t) };
        for i in (0..n).filter(|i| !p.gone.contains(i)) {
            let (a, b): (&crate::bfevfl::Event, &crate::bfevfl::Event) = (&p.was.events[usize::from(i)], &p.now.events[usize::from(i)]);
            if a.name == p.row.line {
                assert!(b.name.starts_with(TAG), "{}", p.name);
                assert_eq!(before(next_of(&a.kind).unwrap()), after(next_of(&b.kind).unwrap()), "{} {}", p.name, a.name);
                assert_eq!(action_of(&p.was, &a.kind), action_of(&p.now, &b.kind), "{}", p.name);
                continue;
            }
            assert_eq!(a.name, b.name, "{}", p.name);
            assert_eq!(shape(&a.kind, before), shape(&b.kind, after), "{} {}", p.name, a.name);
        }
        for (a, b) in p.was.entries.iter().zip(&p.now.entries) {
            assert_eq!((&a.name, &a.subs, before(a.main)), (&b.name, &b.subs, after(b.main)), "{}", p.name);
        }
        for e in &p.now.events[usize::from(n)..] {
            assert_eq!(action_of(&p.now, &e.kind).as_deref(), Some("EventSystemActor.EventWait"), "{}", p.name);
            assert_eq!((e.kind.params().unwrap().get("Frames"), next_of(&e.kind)), (Some(&Val::Int(0)), Some(NONE)), "{}", p.name);
        }
        let all: BS<u16> = reach(&p.now, &p.now.entries.iter().map(|e| e.main).collect::<Vec<u16>>(), NONE, every);
        assert!(all.is_disjoint(&p.gone), "{}", p.name);
        println!("{}: {} talks cut, {} waits", p.name, p.gone.len(), p.now.events.len() - p.was.events.len());
        if !p.name.ends_with(".110") {
            (cut, waits, flows) = (cut + p.gone.len(), waits + p.now.events.len() - p.was.events.len(), flows + 1);
        }
    }
    println!("{cut} talks cut and {waits} waits added in {flows} flows");
    assert_eq!(flows, 35);
}

#[test]
fn feat_every_route_through_a_give_says_the_line_once() {
    let Some(mut rf) = game() else {
        return;
    };
    for p in pairs(&mut rf) {
        let line: BS<u16> = said(&p.now);
        assert_eq!(line.len(), 1, "{}", p.name);
        let e: Ends = ends(&p.now, &line, &gives(&p.name, &p.now));
        let given: BS<u8> = e.iter().filter(|(_, g)| *g).map(|(n, _)| *n).collect();
        assert_eq!(given, BS::from([1]), "{}: {e:?}", p.name);
    }
}

#[test]
fn feat_only_talk_tied_to_a_give_goes_and_later_visits_keep_theirs() {
    let Some(mut rf) = game() else {
        return;
    };
    for p in pairs(&mut rf) {
        let g: BS<u16> = gives(&p.name, &p.was);
        let main = |n: &str| -> u16 { p.was.entries.iter().find(|e| e.name == n).unwrap().main };
        let met: BS<u16> = if p.row.flow == DIN { reach(&p.was, &[main(MET)], NONE, every) } else { BS::new() };
        let again: BS<u16> = if p.row.flow == DIN { reach(&p.was, &AGAIN.map(main), NONE, every) } else { BS::new() };
        assert!(p.gone.is_disjoint(&again), "{}", p.name);
        for i in (0..u16::try_from(p.was.events.len()).unwrap()).filter(|i| plain(&p.was, &p.was.events[usize::from(*i)])) {
            let tied: bool = ends(&p.was, &BS::from([i]), &g).iter().any(|(n, given)| *n > 0 && *given);
            let cut: bool = p.gone.contains(&i) || p.was.events[usize::from(i)].name == p.row.line;
            assert!(cut == tied || met.contains(&i) || again.contains(&i), "{} {}: cut {cut}, tied {tied}", p.name, p.was.events[usize::from(i)].name);
        }
    }
    for flow in SILENT {
        let f: Flow = read(&mut rf, flow).flows.remove(0);
        assert!(!f.events.iter().any(|e| plain(&f, e)), "{flow}");
    }
}

#[test]
fn feat_the_shared_fairy_greeting_is_only_called_on_a_first_visit() {
    let Some(mut rf) = game() else {
        return;
    };
    for r in ROWS.iter().filter(|r| r.flow.starts_with("Dm_FairyFountain_") && r.flow != DIN) {
        let f: Flow = read(&mut rf, r.flow).flows.remove(0);
        let calls: Vec<u16> = (0..f.events.len()).filter(|i| matches!(&f.events[*i].kind, Kind::Sub { flow, entry, .. } if flow == DIN && entry == MET)).map(|i| u16::try_from(i).unwrap()).collect();
        assert_eq!(calls.len(), 1, "{}", r.flow);
        let from: Vec<&Kind> = f.events.iter().map(|e| &e.kind).filter(|k| every(k).contains(&calls[0])).collect();
        let played: Val = Val::Str(format!("HavePlayedEvent.{}", r.flow));
        let [k @ Kind::Switch { cases, .. }] = from.as_slice() else { panic!("{}", r.flow) };
        assert_eq!(k.params().and_then(|c| c.get("GameDataName")), Some(&played), "{}", r.flow);
        assert_eq!(cases.iter().filter(|c| c.ev == calls[0]).map(|c| c.val).collect::<Vec<u32>>(), [1], "{}", r.flow);
    }
}

#[test]
fn feat_no_loop_loses_its_last_wait_or_talk() {
    let Some(mut rf) = game() else {
        return;
    };
    for p in pairs(&mut rf) {
        let (a, b): (BS<u16>, BS<u16>) = (spins(&p.was), spins(&p.now));
        assert!(b.is_subset(&a), "{}: {:?}", p.name, b.difference(&a).collect::<Vec<_>>());
    }
}

fn unpack(rf: &mut Romfs, o: &Out) -> Flow {
    Bf::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap().flows.remove(0)
}

fn marks(f: &Flow, what: &str) -> usize {
    f.events.iter().filter(|e| action_of(f, &e.kind).is_some_and(|a| a.ends_with(what))).count()
}

#[test]
fn feat_the_line_and_the_skips_are_staged_together_on_the_story_cuts() {
    let Some(mut rf) = game() else {
        return;
    };
    let none: &dyn Fn(&str) -> Option<Vec<u8>> = &|_| None;
    let empty: std::path::PathBuf = std::env::temp_dir().join(format!("ootrr_shorten_dialog_{}", std::process::id()));
    for (cuts, village) in [(false, Village::Bypassed), (true, Village::Bypassed), (true, Village::Played)] {
        let mut outs: Vec<Out> = if cuts { crate::story_skip::stage(&mut rf, none, village).unwrap() } else { Vec::new() };
        stage(&mut rf, &mut outs, &empty, village).unwrap();
        for path in sources() {
            let played: bool = village == Village::Played && path.contains(NOCTURNE);
            let o: &Out = outs.iter().find(|o| o.path == path).unwrap();
            assert_eq!(said(&unpack(&mut rf, o)).len(), usize::from(!played), "{cuts} {village:?} {path}");
        }
        crate::cutscene_skips::stage(&mut rf, &mut outs, &empty).unwrap();
        crate::staging::once("late", outs.iter().map(|o| o.path.as_str())).unwrap();
        for o in outs.iter().filter(|o| o.path.ends_with(".bfevfl.zs")) {
            let f: Flow = unpack(&mut rf, o);
            assert_eq!(marks(&f, ".EventTriggerSkipAcceptStart"), marks(&f, ".EventTriggerSkipEnd"), "{village:?} {}", o.path);
        }
        for r in ROWS.iter().filter(|r| !cuts && r.flow != NOCTURNE) {
            let f: Flow = unpack(&mut rf, outs.iter().find(|o| o.path == format!("Event/EventFlow/{}.bfevfl.zs", r.flow)).unwrap());
            let e: Ends = ends(&f, &said(&f), &gives(r.flow, &f));
            assert!(e.iter().all(|(n, given)| !given || *n == 1), "{}: {e:?}", r.flow);
        }
    }
}

#[test]
fn feat_every_language_gets_the_shared_line_and_keeps_its_other_lines() {
    let Some(mut rf) = game() else {
        return;
    };
    let mut outs: Vec<Out> = Vec::new();
    stage_text(&mut rf, &mut outs).unwrap();
    assert_eq!(outs.iter().map(|o| o.path.clone()).collect::<Vec<String>>(), crate::hints::languages(&rf).unwrap());
    for o in &outs {
        let (was, now): (Vec<u8>, Vec<u8>) = (rf.read_zs(&o.path).unwrap(), rf.zs.decompress(&o.z).unwrap());
        let (was, now): (Vec<crate::sarc::Entry>, Vec<crate::sarc::Entry>) = (crate::sarc::parse(&was).unwrap(), crate::sarc::parse(&now).unwrap());
        let file: String = format!("{FILE}.msbt");
        let m: crate::msbt::Msbt = crate::msbt::parse(&crate::sarc::get(&now, &file).unwrap().data).unwrap();
        assert_eq!(crate::msbt::to_markup(&m.text(LABEL).unwrap()), NOCTURNE_LINE, "{}", o.path);
        assert_eq!(was.len(), now.len(), "{}", o.path);
        let changed: Vec<&str> = was.iter().filter(|e| crate::sarc::get(&now, &e.name).unwrap().data != e.data).map(|e| e.name.as_str()).collect();
        assert_eq!(changed, [file.as_str()], "{}", o.path);
    }
}
