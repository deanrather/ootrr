use std::collections::BTreeSet as BS;

use super::routes::{ends, spins, Ends};
use super::rows::{rows, Row, NPCS, ROWS, SILENT, TWINS};
use super::{files, id, patch, plain, sources, stage, stage_text, talks, FILE, LABEL, TAG};
use crate::bfevfl::{Bf, Flow, Kind, Val};
use crate::cutscene_skips::facts::{every, reach};
use crate::flow_extra::{cut_ops, edit_flow, ops_of, Op};
use crate::flow_ops::{action_of, next_of, NONE};
use crate::romfs::Romfs;
use crate::staging::Out;
use crate::story_skip::{Village, NOCTURNE, NOCTURNE_LINE};

const DIN: &str = "Dm_FairyFountain_Din";
const MET: &str = "FirstTimeAnother";
const AGAIN: [&str; 8] = ["VisitedNoAbility", "GreatFairy_RestCheck", "GreatFairy_Disappear", "DontPay1", "DontPay2", "Pay", "RecoverSequence", "C10-1"];
const SKULL: &str = "GatheringTokenGold";
const ENOUGH: [&str; 6] = ["Event40", "Event183", "Event184", "Event185", "Event186", "Event269"];
const GIVES: [(&str, &[&str]); 2] = [("MiniGame_FrogTenors", &["Event381", "Event384", "Event388", "Event389", "Event390", "Event391"]), ("Npc_Goron_Biggoron_Adult", &["Event123"])];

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
    let names: BS<String> = match GIVES.iter().find(|(n, _)| *n == flow) {
        Some((_, own)) => own.iter().map(|n| n.to_string()).collect(),
        None => d.locs.into_iter().flat_map(|l| l.edits).filter(|e| e.file == file).map(|e| e.event).collect(),
    };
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
    for row in rows() {
        for name in files(row) {
            let mut b: Bf = read(rf, &name);
            assert_eq!(b.flows.len(), 1, "{name}");
            let was: Flow = b.flows[0].clone();
            let n: usize = patch(&mut b, row).unwrap();
            b.write_checked().unwrap();
            let mut gone: BS<u16> = talks(&was, row).unwrap();
            gone.retain(|i| !row.lines().any(|n| was.events[usize::from(*i)].name == n));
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
    let mut npc: (usize, usize, usize) = (0, 0, 0);
    for p in pairs(&mut rf) {
        let n: u16 = u16::try_from(p.was.events.len()).unwrap();
        let before = |t: u16| -> u16 { skim(&p.was, |i| p.gone.contains(&i), t) };
        let copy: Option<u16> = said(&p.now).into_iter().find(|i| *i >= n);
        assert_eq!(copy.is_some(), p.row.after.is_some(), "{}", p.name);
        let first: u16 = u16::try_from(p.was.events.iter().position(|e| e.name == p.row.line).unwrap()).unwrap();
        let after = |t: u16| -> u16 {
            let to: u16 = skim(&p.now, |i| i >= n && copy != Some(i), t);
            if to != NONE && copy == Some(to) { first } else { to }
        };
        if let Some(c) = copy {
            let (a, b): (&Kind, &Kind) = (&p.was.events[usize::from(first)].kind, &p.now.events[usize::from(c)].kind);
            assert_eq!((action_of(&p.was, a), before(next_of(a).unwrap())), (action_of(&p.now, b), after(next_of(b).unwrap())), "{}", p.name);
        }
        for i in (0..n).filter(|i| !p.gone.contains(i)) {
            let (a, b): (&crate::bfevfl::Event, &crate::bfevfl::Event) = (&p.was.events[usize::from(i)], &p.now.events[usize::from(i)]);
            if copy.is_none() && p.row.lines().any(|l| a.name == l) {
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
        for e in p.now.events.iter().enumerate().skip(usize::from(n)).filter(|(i, _)| copy.map(usize::from) != Some(*i)).map(|(_, e)| e) {
            assert_eq!(action_of(&p.now, &e.kind).as_deref(), Some("EventSystemActor.EventWait"), "{}", p.name);
            assert_eq!((e.kind.params().unwrap().get("Frames"), next_of(&e.kind)), (Some(&Val::Int(0)), Some(NONE)), "{}", p.name);
        }
        let all: BS<u16> = reach(&p.now, &p.now.entries.iter().map(|e| e.main).collect::<Vec<u16>>(), NONE, every);
        assert!(all.is_disjoint(&p.gone), "{}", p.name);
        let added: usize = p.now.events.len() - p.was.events.len() - usize::from(copy.is_some());
        println!("{}: {} talks cut, {added} waits", p.name, p.gone.len());
        if p.row.cut.is_some() {
            npc = (npc.0 + p.gone.len(), npc.1 + added, npc.2 + 1);
        } else if !p.name.ends_with(".110") {
            (cut, waits, flows) = (cut + p.gone.len(), waits + added, flows + 1);
        }
    }
    println!("{cut} talks cut and {waits} waits added in {flows} flows, {npc:?} at characters");
    assert_eq!((flows, npc.0, npc.2), (35, 94, 16));
}

#[test]
fn feat_every_route_through_a_give_says_the_line_once() {
    let Some(mut rf) = game() else {
        return;
    };
    for p in pairs(&mut rf) {
        let line: BS<u16> = said(&p.now);
        assert_eq!(line.len(), p.row.lines().count(), "{}", p.name);
        let e: Ends = ends(&p.now, &line, &gives(&p.name, &p.now));
        let given: BS<u8> = e.iter().filter(|(_, g)| *g).map(|(n, _)| *n).collect();
        assert_eq!(given, BS::from([1]), "{}: {e:?}", p.name);
    }
}

fn paid(f: &Flow) -> Flow {
    let mut f: Flow = f.clone();
    for e in f.events.iter_mut().filter(|e| ENOUGH.contains(&e.name.as_str())) {
        let Kind::Switch { cases, .. } = &mut e.kind else { panic!("{}", e.name) };
        assert_eq!((cases.iter().map(|c| c.val).collect::<BS<u32>>(), cases[0].ev), (BS::from([1, 2]), cases[1].ev), "{}", e.name);
        let mut less: crate::bfevfl::Case = cases[0].clone();
        less.val = 0;
        cases.push(less);
    }
    f
}

#[test]
fn feat_at_characters_talk_goes_only_when_every_route_through_it_gives() {
    let Some(mut rf) = game() else {
        return;
    };
    for p in pairs(&mut rf).into_iter().filter(|p| p.row.cut.is_some()) {
        let g: BS<u16> = gives(&p.name, &p.was);
        let was: Flow = if p.name == SKULL { paid(&p.was) } else { p.was.clone() };
        for i in (0..u16::try_from(was.events.len()).unwrap()).filter(|i| plain(&was, &was.events[usize::from(*i)])) {
            let n: &str = &was.events[usize::from(i)].name;
            let e: Ends = ends(&was, &BS::from([i]), &g).into_iter().filter(|(n, _)| *n > 0).collect();
            let tied: bool = !e.is_empty() && e.iter().all(|(_, given)| *given);
            let cut: bool = p.gone.contains(&i) || (p.row.after.is_none() && p.row.lines().any(|l| l == n));
            assert_eq!(cut, tied, "{} {n}", p.name);
        }
    }
}

#[test]
fn feat_the_character_lines_compose_with_the_item_edits_and_speech_cuts() {
    let Some(mut rf) = game() else {
        return;
    };
    let d: crate::flow_locations::Data = crate::flow_locations::Data::load().unwrap();
    let cuts: std::collections::BTreeMap<String, Vec<Op>> = cut_ops().unwrap();
    let (mut edited, mut shortened): (usize, usize) = (0, 0);
    for r in &NPCS {
        let file: String = format!("{}.bfevfl", r.flow);
        let raw: Vec<u8> = rf.read_zs(&format!("Event/EventFlow/{file}.zs")).unwrap();
        for l in d.locs.iter().filter(|l| l.edits.iter().any(|e| e.file == file)) {
            for with in [false, true] {
                let mut ops: Vec<Op> = if with { cuts.get(&file).cloned().unwrap_or_default() } else { Vec::new() };
                shortened += usize::from(!ops.is_empty());
                let own: Vec<Op> = ops_of(&l.name, "Item_Medal_Light").unwrap().into_iter().filter(|o| o.file == file).collect();
                edited += usize::from(!own.is_empty());
                ops.extend(own);
                let mut b: Bf = edit_flow(&raw, &[], &ops).unwrap();
                patch(&mut b, r).unwrap();
                b.write_checked().unwrap();
                let f: &Flow = &b.flows[0];
                let given: BS<u8> = ends(f, &said(f), &gives(r.flow, f)).into_iter().filter(|(_, g)| *g).map(|(n, _)| n).collect();
                assert_eq!(given, BS::from([1]), "{} {with}", l.name);
            }
        }
    }
    println!("{edited} item edits and {shortened} speech cuts composed");
    assert!(edited > 0 && shortened == 3);
}

#[test]
fn feat_a_progressive_item_still_gets_the_line_once() {
    let Some(mut rf) = game() else {
        return;
    };
    let d: crate::flow_locations::Data = crate::flow_locations::Data::load().unwrap();
    let mut wrapped: BS<&str> = BS::new();
    for r in &NPCS {
        let file: String = format!("{}.bfevfl", r.flow);
        for e in d.locs.iter().flat_map(|l| &l.edits).filter(|e| e.file == file) {
            let mut b: Bf = read(&mut rf, r.flow);
            if crate::progressive::wrap_grant(&mut b.flows[0], e.index, &e.event, &e.param, "Strength").is_err() {
                continue;
            }
            patch(&mut b, r).unwrap();
            b.write_checked().unwrap();
            let f: &Flow = &b.flows[0];
            let given: BS<u8> = ends(f, &said(f), &gives(r.flow, f)).into_iter().filter(|(_, g)| *g).map(|(n, _)| n).collect();
            assert_eq!(given, BS::from([1]), "{} {}", r.flow, e.event);
            wrapped.insert(r.flow);
        }
    }
    println!("progressive gives in {wrapped:?}");
    assert_eq!(wrapped.len(), NPCS.len());
}

#[test]
fn feat_every_flow_with_a_twin_file_shortens_both() {
    let Some(rf) = game() else {
        return;
    };
    for r in rows() {
        let twin: bool = rf.has(&format!("Event/EventFlow/{}.110.bfevfl.zs", r.flow)).unwrap();
        assert_eq!(twin, TWINS.contains(&r.flow), "{}", r.flow);
    }
}

#[test]
fn feat_only_talk_tied_to_a_give_goes_and_later_visits_keep_theirs() {
    let Some(mut rf) = game() else {
        return;
    };
    for p in pairs(&mut rf).into_iter().filter(|p| p.row.cut.is_none()) {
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
        for (r, path) in rows().flat_map(|r| files(r).into_iter().map(move |_| r)).zip(sources()) {
            let played: bool = village == Village::Played && path.contains(NOCTURNE);
            let o: &Out = outs.iter().find(|o| o.path == path).unwrap();
            let want: usize = if played { 0 } else { r.lines().count() };
            assert_eq!(said(&unpack(&mut rf, o)).len(), want, "{cuts} {village:?} {path}");
        }
        crate::cutscene_skips::stage(&mut rf, &mut outs, &empty).unwrap();
        crate::staging::once("late", outs.iter().map(|o| o.path.as_str())).unwrap();
        for o in outs.iter().filter(|o| o.path.ends_with(".bfevfl.zs")) {
            let f: Flow = unpack(&mut rf, o);
            assert_eq!(marks(&f, ".EventTriggerSkipAcceptStart"), marks(&f, ".EventTriggerSkipEnd"), "{village:?} {}", o.path);
        }
        for r in rows().filter(|r| !cuts && r.flow != NOCTURNE) {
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
