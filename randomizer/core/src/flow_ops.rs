use crate::bfevfl::{idx, Actor, Case, Cont, Event, Flow, Kind, Val};
use crate::error::{Error, Res};

pub(crate) const NONE: u16 = 0xFFFF;
pub(crate) const TRUE: u32 = 0x8000_0001;
pub(crate) const FALSE: u32 = 0;

pub(crate) fn flag(v: bool) -> Val {
    Val::Bool(if v { TRUE } else { FALSE })
}

pub(crate) fn item(k: &str, v: Val) -> (String, Val) {
    (k.to_string(), v)
}

pub(crate) fn text<'a>(e: &'a Event, k: &str) -> Option<&'a str> {
    match e.kind.params()?.get(k)? {
        Val::Str(s) => Some(s.as_str()),
        _ => None,
    }
}

pub(crate) fn action_of(f: &Flow, k: &Kind) -> Option<String> {
    let Kind::Action { actor, act, .. } = k else {
        return None;
    };
    let a: &Actor = f.actors.get(*actor as usize)?;
    Some(format!("{}.{}", a.name, a.actions.get(*act as usize)?))
}

pub(crate) fn next_of(k: &Kind) -> Option<u16> {
    match k {
        Kind::Action { next, .. } | Kind::Sub { next, .. } | Kind::Join { next } => Some(*next),
        _ => None,
    }
}

pub(crate) fn set_next(k: &mut Kind, to: u16) -> Res<()> {
    match k {
        Kind::Action { next, .. } | Kind::Sub { next, .. } | Kind::Join { next } => {
            *next = to;
            Ok(())
        }
        _ => Err(Error::Format("event flow: the event has no single next")),
    }
}

pub(crate) fn chain(f: &mut Flow, prefix: &str, kinds: Vec<Kind>, then: u16) -> Res<u16> {
    let base: usize = f.events.len();
    idx(base + kinds.len())?;
    let n: usize = kinds.len();
    for (i, mut k) in kinds.into_iter().enumerate() {
        set_next(&mut k, if i + 1 < n { idx(base + i + 1)? } else { then })?;
        f.events.push(Event { name: format!("{prefix}{}", base + i), kind: k });
    }
    idx(base)
}

pub(crate) fn act(f: &mut Flow, actor: &str, action: &str, items: Vec<(String, Val)>) -> Res<Kind> {
    let (a, x): (u16, u16) = crate::start_state::slot(f, actor, action)?;
    Ok(Kind::Action { next: NONE, actor: a, act: x, params: Some(Cont { items }) })
}

pub(crate) fn set_bool(f: &mut Flow, name: &str, v: bool) -> Res<Kind> {
    act(f, "GameDataActor", "EventTriggerSetGameDataBool", vec![item("Index", Val::Int(-1)), item("GameDataName", Val::Str(name.to_string())), item("Value", flag(v))])
}

pub(crate) fn ask(f: &mut Flow, prefix: &str, name: &str, yes: u16, no: u16) -> Res<u16> {
    let exp: bool = name.ends_with("_Exp");
    let (actor, query): (u16, u16) = crate::start_state::query_slot(f, "GameDataActor", if exp { "EventQueryIsGameDataBoolExp" } else { "EventQueryIsGameDataBool" })?;
    let mut items: Vec<(String, Val)> = vec![item("GameDataName", Val::Str(name.to_string()))];
    if !exp {
        items.push(item("Index", Val::Int(-1)));
    }
    let cases: Vec<Case> = [(0, yes), (1, no)].into_iter().filter(|c| c.1 != NONE).map(|(val, ev)| Case { val, ev }).collect();
    let at: u16 = idx(f.events.len())?;
    f.events.push(Event { name: format!("{prefix}{at}"), kind: Kind::Switch { actor, query, cases, params: Some(Cont { items }) } });
    Ok(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flow() -> Flow {
        let a: Actor = Actor { name: "First".to_string(), sub: String::new(), arg: String::new(), actions: vec!["Go".to_string()], queries: Vec::new(), params: None, ep: NONE, cut: 1 };
        Flow { name: "F".to_string(), actors: vec![a], events: Vec::new(), entries: Vec::new() }
    }

    #[test]
    fn a_flag_write_names_its_flag_and_ends_the_chain() {
        let mut f: Flow = flow();
        let k: Kind = set_bool(&mut f, "Some_Flag", true).unwrap();
        assert_eq!(action_of(&f, &k).as_deref(), Some("GameDataActor.EventTriggerSetGameDataBool"));
        assert_eq!(next_of(&k), Some(NONE));
        let want: Vec<(String, Val)> = vec![item("Index", Val::Int(-1)), item("GameDataName", Val::Str("Some_Flag".to_string())), item("Value", Val::Bool(TRUE))];
        assert_eq!(k.params().unwrap().items, want);
        let e: Event = Event { name: "E".to_string(), kind: k };
        assert_eq!(text(&e, "GameDataName"), Some("Some_Flag"));
        assert_eq!(text(&e, "Index"), None);
    }

    #[test]
    fn only_events_with_one_next_can_be_moved() {
        for mut k in [Kind::Action { next: 1, actor: 0, act: 0, params: None }, Kind::Sub { next: 1, params: None, flow: String::new(), entry: "E".to_string() }, Kind::Join { next: 1 }] {
            set_next(&mut k, 7).unwrap();
            assert_eq!(next_of(&k), Some(7));
        }
        let mut k: Kind = Kind::Fork { join: 1, forks: vec![2] };
        assert!(set_next(&mut k, 7).is_err());
        assert_eq!(next_of(&k), None);
        assert_eq!(action_of(&flow(), &k), None);
    }

    #[test]
    fn a_question_leads_true_to_the_first_target_and_leaves_out_a_case_that_ends() {
        let mut f: Flow = flow();
        let a: u16 = ask(&mut f, "Mine", "Some_Flag", 7, 8).unwrap();
        let b: u16 = ask(&mut f, "Mine", "Some_Exp", 7, NONE).unwrap();
        assert_eq!((a, b, f.actors.len()), (0, 1, 2));
        assert_eq!(f.actors[1].queries, ["EventQueryIsGameDataBool", "EventQueryIsGameDataBoolExp"]);
        let Kind::Switch { cases, .. } = &f.events[0].kind else { panic!() };
        assert_eq!(*cases, [Case { val: 0, ev: 7 }, Case { val: 1, ev: 8 }]);
        let Kind::Switch { cases, .. } = &f.events[1].kind else { panic!() };
        assert_eq!(*cases, [Case { val: 0, ev: 7 }]);
        assert_eq!(text(&f.events[1], "GameDataName"), Some("Some_Exp"));
    }

    #[test]
    fn a_chain_runs_in_order_and_ends_where_it_is_told() {
        let mut f: Flow = flow();
        let kinds: Vec<Kind> = vec![set_bool(&mut f, "A", true).unwrap(), set_bool(&mut f, "B", false).unwrap()];
        assert_eq!(chain(&mut f, "Mine", kinds, 9).unwrap(), 0);
        let got: Vec<(&str, Option<u16>)> = f.events.iter().map(|e| (e.name.as_str(), next_of(&e.kind))).collect();
        assert_eq!(got, [("Mine0", Some(1)), ("Mine1", Some(9))]);
    }
}
