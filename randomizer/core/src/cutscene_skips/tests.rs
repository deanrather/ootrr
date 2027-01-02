use super::check::{asks_after, check};
use super::emit::patch;
use super::facts::{action, query, END, MOST_TALKS, SKIPPED, START};
use super::plan::{windows, Edge, Window};
use super::scenes::{How, Row, Why, ROWS, TWINS};
use crate::bfevfl::{Actor, Bf, Case, Entry, Event, Flow, Kind, Val};
use crate::flow_ops::{act, flag, item, next_of, NONE};
use crate::start_state::query_slot;

const WHO: &str = "EventSystemActor";

enum E {
    Talk(u16),
    Ask(u16),
    Wait(u16),
    Plain(&'static str, u16),
    Play(&'static str, &'static str, &'static str, u16),
    Switch(&'static str, &'static [(u32, u16)]),
    Fork(u16, &'static [u16]),
    Join(u16),
    Call(&'static str, &'static str, u16),
}

fn flow(entries: &[(&str, u16)], events: &[E]) -> Bf {
    let first: Actor = Actor { name: "First".to_string(), sub: String::new(), arg: String::new(), actions: Vec::new(), queries: Vec::new(), params: None, ep: NONE, cut: 1 };
    let mut f: Flow = Flow { name: "Scene".to_string(), actors: vec![first], events: Vec::new(), entries: Vec::new() };
    for (i, e) in events.iter().enumerate() {
        let mut talk = |choices: i32| -> Kind { act(&mut f, WHO, "EventTalk", vec![item("IsWaitEnd", flag(true)), item("ChoiceNumber", Val::Int(choices))]).unwrap() };
        let (mut kind, next): (Kind, u16) = match e {
            E::Talk(n) => (talk(0), *n),
            E::Ask(n) => (talk(2), *n),
            E::Wait(n) => (act(&mut f, WHO, "EventWait", vec![item("IsWaitEnd", flag(true)), item("Frames", Val::Int(60))]).unwrap(), *n),
            E::Plain(a, n) => (act(&mut f, WHO, a, Vec::new()).unwrap(), *n),
            E::Play(who, a, pose, n) => (act(&mut f, who, a, vec![item("IsWaitEnd", flag(true)), item("ASName", Val::Str(pose.to_string()))]).unwrap(), *n),
            E::Switch(q, c) => {
                let (actor, query): (u16, u16) = query_slot(&mut f, WHO, q).unwrap();
                (Kind::Switch { actor, query, cases: c.iter().map(|(val, ev)| Case { val: *val, ev: *ev }).collect(), params: None }, NONE)
            }
            E::Fork(join, forks) => (Kind::Fork { join: *join, forks: forks.to_vec() }, NONE),
            E::Join(n) => (Kind::Join { next: *n }, *n),
            E::Call(flow, entry, n) => (Kind::Sub { next: *n, params: None, flow: flow.to_string(), entry: entry.to_string() }, *n),
        };
        if let Kind::Action { next: n, .. } = &mut kind {
            *n = next;
        }
        f.events.push(Event { name: format!("E{i}"), kind });
    }
    f.entries = entries.iter().map(|(n, m)| Entry { name: n.to_string(), subs: Vec::new(), vars: Vec::new(), main: *m, pad: 0 }).collect();
    Bf { ver: [0, 4, 0, 0], bom: 0xFEFF, shift: 3, pad: 0, name: "Scene".to_string(), flows: vec![f], tls: Vec::new() }
}

fn line(events: Vec<E>) -> Bf {
    flow(&[("EntryPoint0", 0)], &events)
}

fn talks(n: u16) -> Vec<E> {
    (0..n).map(|i| E::Talk(if i + 1 < n { i + 1 } else { NONE })).collect()
}

fn plan(b: &Bf) -> Vec<Window> {
    windows(&b.flows[0])
}

fn patched(mut b: Bf) -> Bf {
    let n: usize = plan(&b).len();
    assert_eq!(patch(&mut b, How::Windows).unwrap(), n);
    b
}

fn refusal(b: &Bf) -> String {
    check(&b.flows[0]).unwrap_err().to_string()
}

fn inside(b: &mut Bf, e: Kind) {
    let f: &mut Flow = &mut b.flows[0];
    let at: usize = f.events.iter().position(|e| action(f, &e.kind) == START).unwrap();
    let then: u16 = next_of(&f.events[at].kind).unwrap();
    let new: u16 = f.push("New".to_string(), e).unwrap();
    crate::flow_ops::set_next(&mut f.events[at].kind, new).unwrap();
    if next_of(&f.events[usize::from(new)].kind).is_some() {
        crate::flow_ops::set_next(&mut f.events[usize::from(new)].kind, then).unwrap();
    }
}

#[test]
fn feat_six_messages_fit_in_one_skip() {
    let b: Bf = line(talks(6));
    assert_eq!(plan(&b), [Window { open: Edge::Entry(0), close: Edge::Next(5), talks: 6, dark: false, rest: Vec::new() }]);
    patched(b);
}

#[test]
fn feat_a_seventh_message_gets_its_own_skip() {
    let b: Bf = line(talks(7));
    let w: Vec<Window> = plan(&b);
    assert_eq!(w.iter().map(|w| w.talks).collect::<Vec<_>>(), [6, 1]);
    assert_eq!((w[0].close, w[1].open), (Edge::Next(5), Edge::Next(5)));
    patched(b);
}

#[test]
fn feat_seven_messages_that_cannot_be_split_get_no_skip() {
    const SIDES: [u16; 7] = [2, 3, 4, 5, 6, 7, 8];
    let mut e: Vec<E> = vec![E::Fork(1, &SIDES), E::Join(NONE)];
    e.extend((0..7).map(|_| E::Talk(NONE)));
    let mut b: Bf = line(e);
    let was: Bf = b.clone();
    assert!(plan(&b).is_empty());
    assert_eq!(patch(&mut b, How::Windows).unwrap(), 0);
    assert_eq!(b, was);
}

#[test]
fn feat_a_skip_with_a_seventh_message_is_refused() {
    let mut b: Bf = patched(line(talks(6)));
    let k: Kind = act(&mut b.flows[0], WHO, "EventTalk", vec![item("ChoiceNumber", Val::Int(0))]).unwrap();
    inside(&mut b, k);
    assert!(refusal(&b).contains(&format!("more than {MOST_TALKS} messages")), "{}", refusal(&b));
}

#[test]
fn feat_messages_are_counted_on_the_longest_route() {
    const CASES: [(u32, u16); 2] = [(0, 2), (1, 5)];
    let b: Bf = line(vec![E::Talk(1), E::Switch("EventQueryIsGameDataBool", &CASES), E::Talk(3), E::Talk(4), E::Talk(6), E::Talk(6), E::Talk(7), E::Talk(NONE)]);
    let w: Vec<Window> = plan(&b);
    assert_eq!(w.iter().map(|w| (w.open, w.close, w.talks)).collect::<Vec<_>>(), [(Edge::Entry(0), Edge::Next(7), 6)]);
    patched(b);
}

#[test]
fn feat_a_long_branch_is_split_inside_the_branch() {
    const CASES: [(u32, u16); 2] = [(0, 2), (1, 9)];
    let mut e: Vec<E> = vec![E::Talk(1), E::Switch("EventQueryIsGameDataBool", &CASES)];
    e.extend((2..9).map(|i| E::Talk(if i < 8 { i + 1 } else { 10 })));
    e.extend([E::Talk(10), E::Talk(NONE)]);
    let b: Bf = line(e);
    let w: Vec<Window> = plan(&b);
    assert_eq!(w.iter().map(|w| w.talks).collect::<Vec<_>>(), [1, 6, 1, 1]);
    assert_eq!(w[1].open, Edge::Case(1, 0));
    assert_eq!(w[3].open, Edge::Case(1, 1));
    patched(b);
}

#[test]
fn feat_branches_that_share_an_ending_are_skipped_up_to_it() {
    const CASES: [(u32, u16); 3] = [(0, 1), (1, 2), (2, 4)];
    let b: Bf = flow(&[("EntryPoint0", 0), ("C01", 5)], &[E::Switch("EventQueryIsGameDataBool", &CASES), E::Wait(3), E::Wait(3), E::Call("", "C01", NONE), E::Wait(NONE), E::Wait(NONE)]);
    assert_eq!(plan(&b).iter().map(|w| (w.open, w.close)).collect::<Vec<_>>(), [(Edge::Case(0, 0), Edge::Next(1)), (Edge::Case(0, 1), Edge::Next(2)), (Edge::Case(0, 2), Edge::Next(4))]);
    patched(b);
}

#[test]
fn feat_a_choice_stays_outside_every_skip() {
    const CASES: [(u32, u16); 2] = [(0, 3), (1, 4)];
    let b: Bf = line(vec![E::Talk(1), E::Ask(2), E::Switch("EventQueryTalkChoice2", &CASES), E::Talk(5), E::Talk(5), E::Talk(NONE)]);
    let w: Vec<Window> = plan(&b);
    assert_eq!(w.iter().map(|w| (w.open, w.close)).collect::<Vec<_>>(), [(Edge::Entry(0), Edge::Next(0)), (Edge::Case(2, 0), Edge::Next(3)), (Edge::Case(2, 1), Edge::Next(4))]);
    let mut b: Bf = patched(b);
    let k: Kind = act(&mut b.flows[0], WHO, "EventTalk", vec![item("ChoiceNumber", Val::Int(2))]).unwrap();
    inside(&mut b, k);
    assert!(refusal(&b).contains("a choice inside a skip"), "{}", refusal(&b));
}

#[test]
fn feat_items_and_loading_stay_outside_every_skip() {
    for (a, why) in [
        ("EventTriggerAddOrRemovePouchContent", "an item"),
        ("EventTriggerIncreaseRupee", "an item"),
        ("EventGoronLargePotDropPrize", "an item"),
        ("EventTransition", "loading"),
        ("EventWaitCloseLoadingFade", "loading"),
        ("EventWaitForActorPresence", "loading"),
        ("EventOpenPerformanceImportantMenu", "a wait for a button"),
        ("EventTriggerSetEventBool", "a signal to the scenery"),
        ("EventTriggerSetEventBoolEX1", "a signal to the scenery"),
        ("EventTriggerRequestDeath", "a step that must play"),
        ("EventScrubForestStageMove", "a step that must play"),
    ] {
        let b: Bf = line(vec![E::Wait(1), E::Plain(a, 2), E::Wait(NONE)]);
        let w: Vec<Window> = plan(&b);
        assert_eq!(w.iter().map(|w| (w.open, w.close)).collect::<Vec<_>>(), [(Edge::Entry(0), Edge::Next(0)), (Edge::Next(1), Edge::Next(2))], "{a}");
        let mut b: Bf = patched(b);
        let k: Kind = act(&mut b.flows[0], WHO, a, Vec::new()).unwrap();
        inside(&mut b, k);
        assert!(refusal(&b).contains(&format!("{why} inside a skip")), "{a}: {}", refusal(&b));
    }
}

#[test]
fn feat_another_flow_is_skipped_only_when_it_is_known_to_be_clean() {
    let known: Bf = line(vec![E::Wait(1), E::Call("Common_Camera_Pln", "CameraDoF_Default", 2), E::Wait(NONE)]);
    assert_eq!(plan(&known).len(), 1);
    let other: Bf = line(vec![E::Wait(1), E::Call("GetPouchContent", "GetPouchContentByActorName", 2), E::Wait(NONE)]);
    assert_eq!(plan(&other).len(), 2);
}

#[test]
fn feat_skip_markers_stay_outside_parallel_sections() {
    const SIDES: [u16; 2] = [2, 3];
    let b: Bf = line(vec![E::Fork(1, &SIDES), E::Join(4), E::Talk(NONE), E::Talk(NONE), E::Talk(NONE)]);
    let w: Vec<Window> = plan(&b);
    assert_eq!(w, [Window { open: Edge::Entry(0), close: Edge::Next(4), talks: 3, dark: false, rest: Vec::new() }]);
    let mut b: Bf = patched(b);
    let f: &mut Flow = &mut b.flows[0];
    let k: Kind = act(f, WHO, END, Vec::new()).unwrap();
    let at: u16 = f.push("Stray".to_string(), k).unwrap();
    crate::flow_ops::set_next(&mut f.events[2].kind, at).unwrap();
    assert!(refusal(&b).contains("inside a parallel section"), "{}", refusal(&b));
}

#[test]
fn feat_a_loop_stays_outside_every_skip() {
    const CASES: [(u32, u16); 2] = [(0, 1), (1, 3)];
    let b: Bf = line(vec![E::Wait(1), E::Talk(2), E::Switch("EventQueryIsGameDataBool", &CASES), E::Wait(NONE)]);
    let w: Vec<Window> = plan(&b);
    assert_eq!(w.iter().map(|w| (w.open, w.close)).collect::<Vec<_>>(), [(Edge::Entry(0), Edge::Next(0))]);
    let mut b: Bf = patched(b);
    let f: &mut Flow = &mut b.flows[0];
    let end: u16 = next_of(&f.events[0].kind).unwrap();
    crate::flow_ops::set_next(&mut f.events[0].kind, 1).unwrap();
    crate::flow_ops::set_next(&mut f.events[3].kind, end).unwrap();
    assert!(refusal(&b).contains("a loop inside a skip"), "{}", refusal(&b));
}

#[test]
fn feat_every_skip_that_starts_also_ends() {
    const ONE: [(u32, u16); 1] = [(0, 2)];
    let b: Bf = line(vec![E::Wait(1), E::Switch("EventQueryIsGameDataBool", &ONE), E::Wait(NONE)]);
    assert_eq!(plan(&b).iter().map(|w| (w.open, w.close)).collect::<Vec<_>>(), [(Edge::Entry(0), Edge::Next(0)), (Edge::Case(1, 0), Edge::Next(2))]);
    let mut open: Bf = patched(line(talks(2)));
    let (actor, query): (u16, u16) = query_slot(&mut open.flows[0], WHO, "EventQueryIsGameDataBool").unwrap();
    inside(&mut open, Kind::Switch { actor, query, cases: Vec::new(), params: None });
    assert!(refusal(&open).contains("never ends"), "{}", refusal(&open));
}

#[test]
fn feat_a_skip_never_starts_and_ends_on_the_same_frame() {
    let mut b: Bf = line(vec![E::Plain("EventTriggerSetGameDataBool", 1), E::Plain("EventDoNothing", NONE)]);
    assert!(plan(&b).is_empty());
    let f: &mut Flow = &mut b.flows[0];
    let end: Kind = act(f, WHO, END, Vec::new()).unwrap();
    let at: u16 = f.push("End".to_string(), end).unwrap();
    crate::flow_ops::set_next(&mut f.events[1].kind, at).unwrap();
    let start: Kind = act(f, WHO, START, Vec::new()).unwrap();
    let at: u16 = f.push("Start".to_string(), start).unwrap();
    crate::flow_ops::set_next(&mut f.events[usize::from(at)].kind, 0).unwrap();
    f.entries[0].main = at;
    assert!(refusal(&b).contains("on the same frame"), "{}", refusal(&b));
}

#[test]
fn feat_long_calls_are_opened_and_shared_calls_are_not() {
    let once: Bf = flow(&[("EntryPoint0", 0), ("C01", 1)], &[E::Call("", "C01", NONE), E::Talk(2), E::Talk(3), E::Talk(4), E::Talk(5), E::Talk(6), E::Talk(7), E::Talk(NONE)]);
    assert_eq!(plan(&once).iter().map(|w| w.talks).collect::<Vec<_>>(), [6, 1]);
    assert_eq!(plan(&once)[0].open, Edge::Entry(1));
    patched(once);
    let twice: Bf = flow(&[("EntryPoint0", 0), ("C01", 2)], &[E::Call("", "C01", 1), E::Call("", "C01", NONE), E::Talk(3), E::Talk(4), E::Talk(5), E::Talk(NONE)]);
    assert_eq!(plan(&twice).iter().map(|w| (w.open, w.close)).collect::<Vec<_>>(), [(Edge::Entry(0), Edge::Next(0)), (Edge::Next(0), Edge::Next(1))]);
    patched(twice);
}

#[test]
fn feat_a_scene_that_ends_dark_stays_dark() {
    let b: Bf = patched(line(vec![E::Wait(1), E::Plain("EventEventFadeOut", NONE)]));
    let f: &Flow = &b.flows[0];
    assert!(!f.events.iter().any(|e| action(f, &e.kind) == "EventEventFadeIn"));
    let b: Bf = patched(line(vec![E::Wait(NONE)]));
    let f: &Flow = &b.flows[0];
    assert_eq!(f.events.iter().filter(|e| action(f, &e.kind) == "EventEventFadeIn").count(), 1);
}

#[test]
fn feat_a_skipped_scene_closes_its_message_then_fades_in() {
    let b: Bf = patched(line(talks(1)));
    let f: &Flow = &b.flows[0];
    let end: &Event = f.events.iter().find(|e| action(f, &e.kind) == END).unwrap();
    let asked: &Event = &f.events[usize::from(next_of(&end.kind).unwrap())];
    assert_eq!(query(f, &asked.kind), SKIPPED);
    let Kind::Switch { cases, .. } = &asked.kind else {
        panic!("no question after the end");
    };
    assert_eq!(cases.len(), 1);
    assert_eq!(cases[0].val, 0);
    let mut at: u16 = cases[0].ev;
    let mut steps: Vec<&str> = Vec::new();
    while at != NONE {
        steps.push(action(f, &f.events[usize::from(at)].kind));
        at = next_of(&f.events[usize::from(at)].kind).unwrap();
    }
    assert_eq!(steps, ["EventWait", "EventCloseMessageDialog", "EventEventFadeIn"]);
}

fn landing(b: &Bf) -> Vec<(String, Val)> {
    let f: &Flow = &b.flows[0];
    let end: &Event = f.events.iter().find(|e| action(f, &e.kind) == END).unwrap();
    let Kind::Switch { cases, .. } = &f.events[usize::from(next_of(&end.kind).unwrap())].kind else {
        panic!("no question after the end");
    };
    let mut at: u16 = cases[0].ev;
    let mut out: Vec<(String, Val)> = Vec::new();
    while let Some(e) = f.events.get(usize::from(at)).filter(|e| e.name.starts_with("OOTRRSkip")) {
        if action(f, &e.kind) == "EventPlayAS" {
            let c: &crate::bfevfl::Cont = e.kind.params().unwrap();
            out.extend(["ASName", "IsWaitEnd"].iter().map(|k| (k.to_string(), c.get(k).unwrap().clone())));
        }
        at = next_of(&e.kind).unwrap();
    }
    out
}

#[test]
fn feat_a_skipped_door_still_ends_open() {
    let b: Bf = patched(line(vec![E::Play("Obj_Door", "EventPlayAS", "Shake", 1), E::Play("Obj_Door", "EventPlayAS", "Open", 2), E::Wait(NONE)]));
    assert_eq!(landing(&b), [item("ASName", Val::Str("Open".to_string())), item("IsWaitEnd", flag(false))]);
    let f: &Flow = &b.flows[0];
    let played: usize = f.events.iter().position(|e| e.name.starts_with("OOTRRSkip") && action(f, &e.kind) == "EventPlayAS").unwrap();
    let mut lost: Bf = b.clone();
    let wait: Kind = act(&mut lost.flows[0], WHO, "EventWait", Vec::new()).unwrap();
    let on: u16 = next_of(&b.flows[0].events[played].kind).unwrap();
    lost.flows[0].events[played].kind = wait;
    crate::flow_ops::set_next(&mut lost.flows[0].events[played].kind, on).unwrap();
    assert!(refusal(&lost).contains("a skip leaves Obj_Door where it was"), "{}", refusal(&lost));
}

#[test]
fn feat_people_and_scene_only_props_need_no_landing() {
    for who in ["Npc_Hylia_Malon_Child", "Dm_Obj_FallingRock"] {
        assert!(landing(&patched(line(vec![E::Play(who, "EventPlayAS", "Wave", 1), E::Wait(NONE)]))).is_empty(), "{who}");
    }
}

#[test]
fn feat_a_door_that_opens_on_one_route_only_is_never_skipped_past_the_choice_of_route() {
    const CASES: [(u32, u16); 2] = [(0, 2), (1, 3)];
    let b: Bf = line(vec![E::Wait(1), E::Switch("EventQueryIsGameDataBool", &CASES), E::Play("Obj_Door", "EventPlayAS", "Open", 3), E::Wait(NONE)]);
    assert_eq!(plan(&b).iter().map(|w| (w.open, w.close, w.rest.len())).collect::<Vec<_>>(), [(Edge::Entry(0), Edge::Next(0), 0), (Edge::Case(1, 0), Edge::Next(2), 1)]);
    patched(b);
}

#[test]
fn feat_a_skipped_walk_is_walked_after_the_skip_unless_the_scene_places_the_walker() {
    let walk = |then: E| -> Vec<u16> { plan(&line(vec![E::Play("Npc_Guard", "EventAIScheduleMoveToAnchor", "", 1), then, E::Wait(NONE)]))[0].rest.clone() };
    assert_eq!(walk(E::Wait(2)), [0]);
    assert!(walk(E::Play("Npc_Guard", "EventWarpToTargetPosAndRot", "", 2)).is_empty());
}

#[test]
fn feat_a_scene_that_asks_about_a_skip_never_hears_about_ours() {
    const CASES: [(u32, u16); 2] = [(0, 2), (1, 2)];
    let mut b: Bf = patched(line(vec![E::Wait(1), E::Wait(NONE), E::Wait(NONE)]));
    let f: &mut Flow = &mut b.flows[0];
    let (actor, query): (u16, u16) = query_slot(f, WHO, SKIPPED).unwrap();
    let ask: u16 = f.push("Ask".to_string(), Kind::Switch { actor, query, cases: CASES.iter().map(|(val, ev)| Case { val: *val, ev: *ev }).collect(), params: None }).unwrap();
    let last: usize = f.events.iter().position(|e| action(f, &e.kind) == "EventEventFadeIn").unwrap();
    crate::flow_ops::set_next(&mut f.events[last].kind, ask).unwrap();
    assert!(refusal(&b).contains("a skip that is ours"), "{}", refusal(&b));

    let mut caller: Bf = line(vec![E::Plain("EventTransition", 1), E::Switch(SKIPPED, &CASES), E::Wait(NONE)]);
    if let Kind::Action { params: Some(c), .. } = &mut caller.flows[0].events[0].kind {
        c.items.push(item("EventName", Val::Str("Dm_Test_0010".to_string())));
    }
    assert!(asks_after(&caller.flows[0], "Dm_Test_0010"));
    assert!(!asks_after(&caller.flows[0], "Dm_Test_0020"));
}

#[test]
fn feat_a_scene_gets_its_skips_once() {
    let mut b: Bf = patched(line(talks(2)));
    assert!(patch(&mut b, How::Windows).unwrap_err().to_string().contains("already has its skips"));
}

#[test]
fn feat_scenes_that_stay_out_are_refused() {
    let mut b: Bf = line(talks(2));
    let was: Bf = b.clone();
    assert!(patch(&mut b, How::Off(Why::Kept)).is_err());
    assert_eq!(b, was);
}

#[test]
fn feat_a_scene_whose_shape_changed_is_refused() {
    let king: &Row = ROWS.iter().find(|r| r.scene == "Dm_Zora_0010").unwrap();
    let e: String = patch(&mut line(talks(2)), king.how).unwrap_err().to_string();
    assert!(e.contains("the game files differ"), "{e}");
}

#[test]
fn the_table_is_sorted_and_adds_up() {
    assert!(ROWS.windows(2).all(|w| w[0].scene < w[1].scene));
    assert!(TWINS.iter().all(|t| ROWS.iter().any(|r| r.scene == *t)));
    let count = |f: fn(&How) -> bool| -> usize { ROWS.iter().filter(|r| f(&r.how)).count() };
    assert_eq!(count(|h| matches!(h, How::Script(_))), 2);
    assert_eq!(count(|h| matches!(h, How::Off(Why::NoPlace))), 8);
    assert_eq!(count(|h| !matches!(h, How::Off(_))), 171);
    assert_eq!(count(|h| matches!(h, How::Off(Why::Marked))), 9);
    assert_eq!(count(|h| matches!(h, How::Off(Why::Kept | Why::Uncalled))), 17);
}

#[test]
fn feat_the_skips_are_staged_last_and_only_when_all_scenes_skip() {
    let src: &str = include_str!("../slice/edit.rs");
    let at: usize = src.find("crate::cutscene_skips::stage(").unwrap();
    assert!(src[..at].rfind("if p.qol.skip_all {").is_some_and(|i| at - i < 80));
    let short: usize = src.find("crate::shorten_dialog::stage(").unwrap();
    assert!(short < at && at - short < 150);
    assert!(src[..short].rfind("if p.qol.shorten {").is_some_and(|i| short - i < 50));
    assert!(src[..short].rfind("crate::qol::item_button::stage(").is_some_and(|i| short - i < 200));
    assert!(src[at..].find("crate::staging::once(\"late\"").is_some());
    assert_eq!(src.matches("cutscene_skips::").count(), 1);
}
