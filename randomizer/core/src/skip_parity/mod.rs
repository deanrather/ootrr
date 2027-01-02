use std::collections::{BTreeSet as BS, HashMap as HM};
use std::path::PathBuf as PB;
use std::sync::OnceLock;
use std::time::Instant;

use self::allowed::{hits, judge, Row, Verdict, ALLOWED_DROPS, KNOWN_BUGS};
use self::cases::{Case, ARRIVALS, ARRIVAL_FLOWS, CASES, PRESETS, RIVER_FLAG, STARTS};
use self::paths::{Found, Job, Loss, Set, World};
use self::writes::{touched, Root};
use crate::bfevfl::{Bf, Flow};
use crate::entrances;
use crate::error::{Error as E, Res};
use crate::start_state::Ops;

mod allowed;
mod cases;
mod paths;
mod writes;

const PLAYED: &str = "HavePlayedEvent.";

fn real() -> Option<PB> {
    let p: PB = ootrr_game::test_romfs::path();
    if p.join("Pack").join("ZsDic.pack.zs").is_file() {
        return Some(p);
    }
    eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
    None
}

fn load(w: &mut World, flow: &str) -> Res<Bf> {
    Bf::parse(&w.rf.read_zs(&format!("Event/EventFlow/{flow}.bfevfl.zs"))?)
}

fn taken(mut b: Bf, flow: &str) -> Res<Flow> {
    let at: usize = b.flows.iter().position(|f| f.name == flow).unwrap_or(0);
    if at >= b.flows.len() {
        return Err(E::Msg(format!("{flow} holds no flow")));
    }
    Ok(b.flows.swap_remove(at))
}

fn with_blank(sets: &[&'static Set]) -> Vec<&'static Set> {
    std::iter::once(&[] as &Set).chain(sets.iter().copied()).collect()
}

fn one(w: &mut World, c: &Case, out: &mut Found) -> Res<usize> {
    let mut b: Bf = load(w, c.flow)?;
    let old: Flow = taken(b.clone(), c.flow)?;
    (c.patch)(c, &mut w.rf, &mut b)?;
    let new: Flow = taken(Bf::parse(&b.write()?)?, c.flow)?;
    let names: Vec<String> = touched(&old, &new);
    w.put(HM::from([(c.flow.to_string(), new)]));
    let ops: Ops = (c.ops)();
    for n in &names {
        let root: Vec<Root> = vec![(c.flow.to_string(), n.clone())];
        let sets: Vec<&Set> = match STARTS.iter().find(|s| s.0 == c.flow && s.1 == n) {
            Some(s) => vec![s.2],
            None => with_blank(c.sets),
        };
        w.compare(&Job { case: c.name, old: root.clone(), new: root, sets: &sets, ops: &ops }, out)?;
    }
    Ok(names.len())
}

fn arrivals(w: &mut World, out: &mut Found) -> Res<usize> {
    let mut flows: HM<String, Flow> = HM::new();
    for f in ARRIVAL_FLOWS {
        let mut b: Bf = load(w, f)?;
        cases::cut_arrivals(f, &mut b)?;
        flows.insert(f.to_string(), taken(b, f)?);
    }
    w.put(flows);
    let ops: Ops = cases::arrivals();
    let scan: entrances::Scan = entrances::scan(&mut w.rf)?;
    let gates: BS<(String, String, String)> = scan.ents.into_iter().map(|e| (e.init_ev, e.init_flag, e.next)).collect();
    let mut n: usize = 0;
    for (init, flag, next) in gates {
        let first: bool = !init.is_empty();
        let old: Option<Root> = w.event(if first { &init } else { &next })?;
        let later: bool = !first || w.holds(&ops, &flag)?;
        let new: Option<Root> = w.event(if later { &next } else { &init })?;
        let Some(old) = old else {
            continue;
        };
        n += 1;
        let case: String = format!("Arrival {}", if first { &init } else { &next });
        w.compare(&Job { case: &case, old: vec![old], new: new.into_iter().collect(), sets: &with_blank(&ARRIVALS), ops: &ops }, out)?;
    }
    Ok(n)
}

fn gone(w: &mut World, out: &mut Found) -> Res<usize> {
    w.put(HM::new());
    for (case, ops) in PRESETS {
        let ops: Ops = ops();
        for (flag, _) in ops.flags.iter().filter(|f| f.1) {
            let Some(scene) = flag.strip_prefix(PLAYED) else {
                continue;
            };
            if let Some(root) = w.event(scene)? {
                w.compare(&Job { case, old: vec![root], new: Vec::new(), sets: &[&[]], ops: &ops }, out)?;
            }
        }
    }
    Ok(PRESETS.len())
}

fn settle(what: &str, n: Res<usize>, out: &mut Found) -> usize {
    match n {
        Ok(0) => {
            out.unproven.insert(format!("{what}: nothing to compare"));
            0
        }
        Ok(n) => n,
        Err(e) => {
            out.unproven.insert(format!("{what}: {e}"));
            0
        }
    }
}

fn sweep() -> Option<&'static Found> {
    static ALL: OnceLock<Option<Found>> = OnceLock::new();
    ALL.get_or_init(|| {
        let root: PB = real()?;
        let t: Instant = Instant::now();
        let mut w: World = World::open(&root).unwrap();
        let mut out: Found = Found::default();
        for c in &CASES {
            let n: Res<usize> = one(&mut w, c, &mut out);
            settle(c.name, n, &mut out);
        }
        let n: Res<usize> = arrivals(&mut w, &mut out);
        let a: usize = settle("arrivals", n, &mut out);
        let n: Res<usize> = gone(&mut w, &mut out);
        let g: usize = settle("scenes that never start", n, &mut out);
        eprintln!("{} patches, {a} arrivals, {g} groups of scenes that never start, {} simulated states in {:.1?}", CASES.len(), out.runs, t.elapsed());
        Some(out)
    })
    .as_ref()
}

fn lost(f: &Found) -> BS<Loss> {
    f.losses.keys().cloned().collect()
}

fn rows() -> impl Iterator<Item = &'static Row> + Clone {
    ALLOWED_DROPS.iter().chain(KNOWN_BUGS)
}

fn without(f: &Found, r: &Row) -> Verdict {
    judge(&lost(f), rows().filter(|x| !std::ptr::eq(*x, r)))
}

#[test]
fn feat_every_known_bug_fails_the_check_once_its_row_is_gone() {
    let bug: Row = Row { case: "Case", name: "Flag", value: "true", why: "known" };
    let loss: Loss = Loss { case: "Case".to_string(), name: "Flag".to_string(), value: "true".to_string() };
    let found: BS<Loss> = BS::from([loss.clone()]);
    assert_eq!(judge(&found, std::iter::once(&bug)), Verdict::default());
    assert_eq!(judge(&found, std::iter::empty()), Verdict { new: vec![loss], stale: Vec::new() });
    let Some(f) = sweep() else { return };
    for r in KNOWN_BUGS {
        let v: Verdict = without(f, r);
        assert!(!v.new.is_empty() && v.new.iter().all(|l| hits(r, l)), "{}: {} gives {:?}", r.case, r.why, v.new);
    }
}

#[test]
fn feat_every_row_gives_a_reason_and_is_listed_once() {
    let keys: BS<(&str, &str, &str)> = rows().map(|r| (r.case, r.name, r.value)).collect();
    assert_eq!(keys.len(), rows().count());
    assert!(rows().all(|r| !r.why.is_empty()));
}

#[test]
fn feat_a_row_for_a_write_that_is_no_longer_lost_is_reported() {
    let found: BS<Loss> = BS::new();
    let row: Row = Row { case: "Case", name: "Flag", value: "true", why: "fixed" };
    assert_eq!(judge(&found, std::iter::once(&row)), Verdict { new: Vec::new(), stale: vec!["Case: Flag = true".to_string()] });
}

#[test]
fn feat_a_newly_dropped_flag_is_caught() {
    let Some(root) = real() else { return };
    let mut w: World = World::open(&root).unwrap();
    let mut out: Found = Found::default();
    let c: Case = Case { patch: cases::broken_river_owl, ..cases::river_owl() };
    assert!(one(&mut w, &c, &mut out).unwrap() > 0);
    let want: Loss = Loss { case: c.name.to_string(), name: RIVER_FLAG.to_string(), value: "true".to_string() };
    assert!(judge(&lost(&out), rows()).new.contains(&want), "{:#?}", out.losses);
}

#[test]
fn feat_burning_kakariko_also_writes_the_flag_only_the_village_logic_sets() {
    let Some(root) = real() else { return };
    let mut w: World = World::open(&root).unwrap();
    let c: &Case = CASES.iter().find(|c| c.name == "Burning Kakariko").unwrap();
    assert!(one(&mut w, c, &mut Found::default()).unwrap() > 0);
    let at: Root = (c.flow.to_string(), "KakarikoVillage_Arrive".to_string());
    let want: writes::Write = (crate::story_skip::BURN_QUIET.to_string(), "true".to_string());
    assert!(!writes::reach(&mut w.old, std::slice::from_ref(&at)).unwrap().contains(&want));
    assert!(writes::reach(&mut w.new, &[at]).unwrap().contains(&want));
}

#[test]
fn feat_every_cutscene_skip_keeps_every_saved_write_of_the_game() {
    let Some(f) = sweep() else { return };
    let v: Verdict = judge(&lost(f), rows());
    for l in &v.new {
        eprintln!("LOST {} | {} | {} | {}", l.case, l.name, l.value, f.losses[l].iter().next().unwrap());
    }
    assert!(f.unproven.is_empty(), "not proven: {:#?}", f.unproven);
    assert!(v.new.is_empty(), "{} saved writes are lost and not listed", v.new.len());
    assert!(v.stale.is_empty(), "listed but no longer lost, delete the rows: {:#?}", v.stale);
}
