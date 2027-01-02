use std::collections::BTreeSet as BS;

use super::rows::{Row, ROWS, SILENT, TWINS};
use super::routes::{ends, spins};
use super::{id, patch, TAG};
use crate::bfevfl::{Actor, Bf, Case, Cont, Entry, Event, Flow, Kind, Val};
use crate::flow_ops::{flag, item, next_of, NONE};

const LINE: Row = Row { flow: "F", line: "Line", within: &[] };

fn talk(name: &str, next: u16, choice: i32) -> Event {
    let items: Vec<(String, Val)> = vec![item("MessageId", Val::Str(format!("Old:{name}"))), item("ChoiceNumber", Val::Int(choice)), item("IsCloseDialog", flag(false)), item("EndDialogOption", Val::Int(3)), item("IsWaitEnd", flag(true))];
    Event { name: name.to_string(), kind: Kind::Action { next, actor: 0, act: 0, params: Some(Cont { items }) } }
}

fn other(name: &str, kind: Kind) -> Event {
    Event { name: name.to_string(), kind }
}

fn file(events: Vec<Event>, entries: &[(&str, u16)]) -> Bf {
    let who: Actor = Actor { name: "Npc".to_string(), sub: String::new(), arg: String::new(), actions: vec!["EventTalk".to_string(), "Give".to_string()], queries: vec!["Ask".to_string()], params: None, ep: NONE, cut: 1 };
    let entries: Vec<Entry> = entries.iter().map(|(n, main)| Entry { name: n.to_string(), subs: Vec::new(), vars: Vec::new(), main: *main, pad: 0 }).collect();
    Bf { ver: [0, 4, 0, 0], bom: 0xFEFF, shift: 3, pad: 0, name: "F".to_string(), flows: vec![Flow { name: "F".to_string(), actors: vec![who], events, entries }], tls: Vec::new() }
}

#[test]
fn feat_talk_is_stepped_over_and_the_line_says_the_shared_text() {
    let mut b: Bf = file(vec![talk("A", 1, 0), talk("B", 2, 0), talk("Ask", 3, 2), talk("Line", 4, 0), talk("C", NONE, 0)], &[("Start", 0)]);
    assert_eq!(patch(&mut b, &LINE).unwrap(), 3);
    let f: &Flow = &b.flows[0];
    assert_eq!((f.entries[0].main, next_of(&f.events[2].kind), next_of(&f.events[3].kind), f.events.len()), (2, Some(3), Some(NONE), 5));
    let c: &Cont = f.events[3].kind.params().unwrap();
    assert_eq!((c.get("MessageId"), c.get("IsCloseDialog"), c.get("EndDialogOption")), (Some(&Val::Str(id())), Some(&flag(true)), Some(&Val::Int(0))));
    assert_eq!(f.events[2].kind.params().unwrap().get("MessageId"), Some(&Val::Str("Old:Ask".to_string())));
    assert!(f.events[3].name.starts_with(TAG));
    assert!(patch(&mut b, &LINE).unwrap_err().to_string().contains("already shortened"));
}

#[test]
fn feat_an_emptied_branch_case_or_entry_gets_a_zero_frame_wait() {
    let fork: Kind = Kind::Fork { join: 1, forks: vec![3, 5] };
    let ask: Kind = Kind::Switch { actor: 0, query: 0, cases: vec![Case { val: 0, ev: 4 }, Case { val: 1, ev: 5 }], params: None };
    let events: Vec<Event> = vec![other("Fork", fork), other("Join", Kind::Join { next: 2 }), other("Switch", ask), talk("A", NONE, 0), talk("B", NONE, 0), talk("Line", NONE, 0)];
    let mut b: Bf = file(events, &[("Start", 0), ("Cut", 3)]);
    assert_eq!(patch(&mut b, &LINE).unwrap(), 2);
    let f: &Flow = &b.flows[0];
    let Kind::Fork { join, forks } = &f.events[0].kind else { panic!() };
    let Kind::Switch { cases, .. } = &f.events[2].kind else { panic!() };
    assert_eq!((*join, forks[1], cases[1].ev), (1, 5, 5));
    for i in [forks[0], cases[0].ev, f.entries[1].main] {
        let e: &Event = &f.events[usize::from(i)];
        assert_eq!(crate::flow_ops::action_of(f, &e.kind).as_deref(), Some("EventSystemActor.EventWait"));
        assert_eq!((e.kind.params().unwrap().get("Frames"), next_of(&e.kind)), (Some(&Val::Int(0)), Some(NONE)));
    }
}

#[test]
fn feat_only_talk_in_the_named_entries_goes() {
    let row: Row = Row { within: &["First"], ..LINE };
    let mut b: Bf = file(vec![talk("A", 1, 0), talk("Line", NONE, 0), talk("Later", NONE, 0)], &[("First", 0), ("Again", 2)]);
    assert_eq!(patch(&mut b, &row).unwrap(), 1);
    assert_eq!(b.flows[0].entries.iter().map(|e| e.main).collect::<Vec<u16>>(), [1, 2]);
}

#[test]
fn feat_a_flow_that_differs_is_refused() {
    let gone: Row = Row { line: "Nope", ..LINE };
    let part: Row = Row { within: &["Nope"], ..LINE };
    for (events, r, why) in [
        (vec![talk("Line", NONE, 0)], &gone, "has no Nope"),
        (vec![talk("Line", NONE, 0)], &part, "has no Nope"),
        (vec![talk("Line", NONE, 2)], &LINE, "no plain talk"),
        (vec![talk("Line", 1, 0), talk("A", 2, 0), talk("B", 1, 0)], &LINE, "nothing but talk"),
    ] {
        let e: String = patch(&mut file(events, &[("Start", 0)]), r).unwrap_err().to_string();
        assert!(e.contains(why), "{e}");
    }
}

#[test]
fn feat_the_route_count_and_the_loop_check_see_what_they_should() {
    let give = |next: u16| -> Event { other("Give", Kind::Action { next, actor: 0, act: 1, params: None }) };
    let ask: Kind = Kind::Switch { actor: 0, query: 0, cases: vec![Case { val: 0, ev: 1 }, Case { val: 1, ev: 2 }], params: None };
    let b: Bf = file(vec![other("Ask", ask), talk("Line", 2, 0), give(NONE)], &[("Start", 0)]);
    assert_eq!(ends(&b.flows[0], &BS::from([1]), &BS::from([2])), BS::from([(0, true), (1, true)]));
    assert!(spins(&b.flows[0]).is_empty());
    let b: Bf = file(vec![talk("Line", 1, 0), give(0)], &[("Start", 0)]);
    assert!(spins(&b.flows[0]).is_empty());
    let b: Bf = file(vec![give(1), give(0)], &[("Start", 0)]);
    assert_eq!(spins(&b.flows[0]), BS::from([0, 1]));
}

#[test]
fn feat_the_table_names_every_cutscene_check_once() {
    let d: crate::flow_locations::Data = crate::flow_locations::Data::load().unwrap();
    let theater: [&str; 2] = ["Deku Theater Skull Mask", "Deku Theater Mask of Truth"];
    let want: BS<String> = d
        .locs
        .iter()
        .flat_map(|l| l.edits.iter().map(move |e| (l, e.file.trim_end_matches(".bfevfl"))))
        .filter(|(l, f)| theater.contains(&l.name.as_str()) || (f.starts_with("Dm_") && !f.starts_with("Dm_SY")))
        .map(|(_, f)| f.to_string())
        .collect();
    let mut got: Vec<&str> = ROWS.iter().map(|r| r.flow).collect();
    assert!(got.windows(2).all(|w| w[0] < w[1]));
    assert!(TWINS.iter().all(|t| got.contains(t)));
    got.extend(SILENT);
    assert_eq!(got.len(), 37);
    assert_eq!(got.into_iter().map(str::to_string).collect::<BS<String>>(), want);
}
