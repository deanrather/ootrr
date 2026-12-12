use crate::bfevfl::flow::NONE;
use crate::bfevfl::{Actor, Bf, Case, Cont, Event, Flow, Kind, Val};
use crate::difficulty::flows::{
    AUTOSAVE, BOOT_FLOW, BOOT_KEY, DATA, HEART_MARK, IS_BOOL, IS_ENUM, OVER_FLOW, RETRY_KEY, RETRY_RESULT, RETRY_VALUE,
    SET_BOOL, SET_STR, SYSTEM, TRUE, FALSE,
};
use crate::error::{Error as E, Res};
use crate::heat::state::{GAME_OVER_COUNT, GAME_OVER_PENDING};
use crate::romfs::Romfs;
use crate::staging::Out;
use std::path::Path as P;

const ADD_INT: &str = "EventTriggerAddOrSubGameDataInt";
const OPEN_OVER: &str = "EventOpenGameOverScreen";
const SET_RESULT: &str = "EventSetEventResult";
const INC_NAME: &str = "Ootrr_HeatIncDeath";
const PEND_NAME: &str = "Ootrr_HeatPendingRetry";
const RES_NAME: &str = "Ootrr_HeatReserveBoot";
const SAVE_NAME: &str = "Ootrr_HeatDeathSave";
const APPLY_NAME: &str = "Ootrr_HeatDeathApply";
const CLR_NAME: &str = "Ootrr_HeatDeathClear";
const CHK_NAME: &str = "Ootrr_HeatCheckPending";
const WAIT_NAME: &str = "Ootrr_HeatWaitBoot";
const GATE_NAME: &str = "Ootrr_HeatRetryGate";

fn flow_mut<'a>(b: &'a mut Bf, name: &str) -> Res<&'a mut Flow> {
    b.flows.iter_mut().find(|f| f.name == name).ok_or_else(|| E::Msg(format!("heat gameover: missing flow {name}")))
}

fn actor_at(f: &mut Flow, name: &str) -> Res<usize> {
    if let Some(i) = f.actors.iter().position(|a| a.name == name && a.sub.is_empty()) {
        return Ok(i);
    }
    if f.actors.len() >= NONE as usize {
        return Err(E::Format("heat gameover: too many actors in flow"));
    }
    let like: &Actor = f.actors.iter().find(|a| a.name.ends_with("SystemActor")).or(f.actors.first()).ok_or(E::Format("heat gameover: flow has no actors"))?;
    let a: Actor = Actor {
        name: name.to_string(),
        sub: String::new(),
        arg: String::new(),
        actions: Vec::new(),
        queries: Vec::new(),
        params: like.params.clone(),
        ep: like.ep,
        cut: like.cut,
    };
    f.actors.push(a);
    Ok(f.actors.len() - 1)
}

fn slot(list: &mut Vec<String>, name: &str) -> u16 {
    if let Some(i) = list.iter().position(|s| s == name) {
        return i as u16;
    }
    list.push(name.to_string());
    (list.len() - 1) as u16
}

fn act_slot(f: &mut Flow, actor: &str, name: &str) -> Res<(u16, u16)> {
    let a: usize = actor_at(f, actor)?;
    Ok((a as u16, slot(&mut f.actors[a].actions, name)))
}

fn qry_slot(f: &mut Flow, actor: &str, name: &str) -> Res<(u16, u16)> {
    let a: usize = actor_at(f, actor)?;
    Ok((a as u16, slot(&mut f.actors[a].queries, name)))
}

fn push(f: &mut Flow, name: &str, kind: Kind) -> Res<u16> {
    if f.events.len() >= NONE as usize {
        return Err(E::Format("heat gameover: too many events in flow"));
    }
    f.events.push(Event { name: name.to_string(), kind });
    Ok((f.events.len() - 1) as u16)
}

fn cont(items: Vec<(&str, Val)>) -> Option<Cont> {
    Some(Cont { items: items.into_iter().map(|(k, v)| (k.to_string(), v)).collect() })
}

fn swap_links(kind: &mut Kind, from: u16, to: u16) -> usize {
    let mut n: usize = 0;
    let mut swap = |ev: &mut u16| {
        if *ev == from {
            *ev = to;
            n += 1;
        }
    };
    match kind {
        Kind::Action { next, .. } | Kind::Join { next } | Kind::Sub { next, .. } => swap(next),
        Kind::Switch { cases, .. } | Kind::SubSwitch { cases, .. } => cases.iter_mut().for_each(|c| swap(&mut c.ev)),
        Kind::Fork { forks, .. } => forks.iter_mut().for_each(swap),
        Kind::Label { .. } => {}
    }
    n
}

fn redirect(f: &mut Flow, upto: usize, from: u16, to: u16) {
    for e in f.events.iter_mut().take(upto) {
        swap_links(&mut e.kind, from, to);
    }
    for e in f.entries.iter_mut() {
        if e.main == from {
            e.main = to;
        }
    }
}

pub fn patch_game_over_flow(b: &mut Bf) -> Res<()> {
    let fl: &mut Flow = flow_mut(b, OVER_FLOW)?;
    if fl.events.iter().any(|e| e.name == INC_NAME) {
        return Err(E::Format("heat gameover: game over flow already patched"));
    }
    let old_len: usize = fl.events.len();
    let open_pos: usize = fl
        .events
        .iter()
        .position(|e| matches!(
            &e.kind,
            Kind::Action { actor, act, .. }
                if fl.actors.get(*actor as usize).is_some_and(|a| a.name == SYSTEM && a.actions.get(*act as usize).map(String::as_str) == Some(OPEN_OVER))
        ))
        .ok_or(E::Format("heat gameover: EventOpenGameOverScreen not found"))?;
    let retry_pos: usize = fl
        .events
        .iter()
        .position(|e| matches!(
            &e.kind,
            Kind::Action { actor, act, params: Some(c), .. }
                if fl.actors.get(*actor as usize).is_some_and(|a| a.name == SYSTEM && a.actions.get(*act as usize).map(String::as_str) == Some(SET_RESULT))
                    && c.get("EventResult") == Some(&Val::Str(RETRY_RESULT.to_string()))
        ))
        .ok_or(E::Format("heat gameover: Retry EventSetEventResult not found"))?;

    let open_idx: u16 = u16::try_from(open_pos).map_err(|_| E::Format("heat gameover: open index overflow"))?;
    let retry_idx: u16 = u16::try_from(retry_pos).map_err(|_| E::Format("heat gameover: retry index overflow"))?;

    let (da, add_i): (u16, u16) = act_slot(fl, DATA, ADD_INT)?;
    let inc_idx: u16 = push(
        fl,
        INC_NAME,
        Kind::Action {
            next: open_idx,
            actor: da,
            act: add_i,
            params: cont(vec![
                ("Index", Val::Int(-1)),
                ("GameDataName", Val::Str(GAME_OVER_COUNT.to_string())),
                ("Value", Val::Int(1)),
            ]),
        },
    )?;
    redirect(fl, old_len, open_idx, inc_idx);

    let (da2, set_b): (u16, u16) = act_slot(fl, DATA, SET_BOOL)?;
    let (da3, set_s): (u16, u16) = act_slot(fl, DATA, SET_STR)?;
    let res_idx: u16 = push(
        fl,
        RES_NAME,
        Kind::Action {
            next: retry_idx,
            actor: da3,
            act: set_s,
            params: cont(vec![
                ("Index", Val::Int(-1)),
                ("GameDataName", Val::Str(BOOT_KEY.to_string())),
                ("Value", Val::Str(BOOT_FLOW.to_string())),
            ]),
        },
    )?;
    let pend_idx: u16 = push(
        fl,
        PEND_NAME,
        Kind::Action {
            next: res_idx,
            actor: da2,
            act: set_b,
            params: cont(vec![
                ("Index", Val::Int(-1)),
                ("GameDataName", Val::Str(GAME_OVER_PENDING.to_string())),
                ("Value", Val::Bool(TRUE)),
            ]),
        },
    )?;
    redirect(fl, old_len, retry_idx, pend_idx);
    Ok(())
}

enum BootEntry {
    Action { actor: u16, act: u16, params: Option<Cont> },
    LoseHeart,
}

fn push_boot_check(fl: &mut Flow) -> Res<u16> {
    let (sa, save_act): (u16, u16) = act_slot(fl, SYSTEM, AUTOSAVE)?;
    let (da, add_i): (u16, u16) = act_slot(fl, DATA, ADD_INT)?;
    let (da2, set_b): (u16, u16) = act_slot(fl, DATA, SET_BOOL)?;
    let (qa, is_b): (u16, u16) = qry_slot(fl, DATA, IS_BOOL)?;

    let save_idx: u16 = push(fl, SAVE_NAME, Kind::Action { next: NONE, actor: sa, act: save_act, params: None })?;
    let apply_idx: u16 = push(
        fl,
        APPLY_NAME,
        Kind::Action {
            next: save_idx,
            actor: da,
            act: add_i,
            params: cont(vec![
                ("Index", Val::Int(-1)),
                ("GameDataName", Val::Str(GAME_OVER_COUNT.to_string())),
                ("Value", Val::Int(1)),
            ]),
        },
    )?;
    let clr_idx: u16 = push(
        fl,
        CLR_NAME,
        Kind::Action {
            next: apply_idx,
            actor: da2,
            act: set_b,
            params: cont(vec![
                ("Index", Val::Int(-1)),
                ("GameDataName", Val::Str(GAME_OVER_PENDING.to_string())),
                ("Value", Val::Bool(FALSE)),
            ]),
        },
    )?;
    push(
        fl,
        CHK_NAME,
        Kind::Switch {
            actor: qa,
            query: is_b,
            cases: vec![Case { val: 0, ev: clr_idx }, Case { val: 1, ev: NONE }],
            params: cont(vec![("Index", Val::Int(-1)), ("GameDataName", Val::Str(GAME_OVER_PENDING.to_string()))]),
        },
    )
}

pub fn patch_boot_flow(b: &mut Bf) -> Res<()> {
    let fl: &mut Flow = flow_mut(b, BOOT_FLOW)?;
    if fl.events.iter().any(|e| e.name == GATE_NAME || e.name == CHK_NAME || e.name == SAVE_NAME) {
        return Err(E::Format("heat gameover: boot flow already patched"));
    }
    let orig_main: u16 = fl.entries.first().map(|e| e.main).filter(|m| *m != NONE).ok_or(E::Format("heat gameover: boot flow has no entry"))?;
    let gate_name: String = format!("{HEART_MARK}Gate");
    let wait_name: String = format!("{HEART_MARK}Wait");
    let entry: BootEntry = match fl.events.get(orig_main as usize) {
        Some(Event { kind: Kind::Action { actor, act, params, .. }, .. }) => BootEntry::Action {
            actor: *actor,
            act: *act,
            params: params.clone(),
        },
        Some(Event { name, kind: Kind::Switch { cases, .. } })
            if *name == gate_name
                && cases.iter().any(|c| c.val == 0 && fl.events.get(c.ev as usize).is_some_and(|e| e.name == wait_name && matches!(e.kind, Kind::Action { .. })))
                && cases.iter().any(|c| c.val == 1 && c.ev != NONE) =>
        {
            BootEntry::LoseHeart
        }
        _ => return Err(E::Format("heat gameover: boot flow does not start with a transition")),
    };

    let old_len: usize = fl.events.len();
    let chk_idx: u16 = push_boot_check(fl)?;
    match entry {
        BootEntry::Action { actor: ta, act: tn, params: tp } => {
            let (qa2, is_e): (u16, u16) = qry_slot(fl, DATA, IS_ENUM)?;
            let wait_idx: u16 = push(fl, WAIT_NAME, Kind::Action { next: chk_idx, actor: ta, act: tn, params: tp })?;
            let gate_idx: u16 = push(
                fl,
                GATE_NAME,
                Kind::Switch {
                    actor: qa2,
                    query: is_e,
                    cases: vec![Case { val: 0, ev: wait_idx }, Case { val: 1, ev: orig_main }],
                    params: cont(vec![
                        ("Index", Val::Int(-1)),
                        ("GameDataName", Val::Str(RETRY_KEY.to_string())),
                        ("Value", Val::Str(RETRY_VALUE.to_string())),
                    ]),
                },
            )?;
            fl.entries[0].main = gate_idx;
        }
        BootEntry::LoseHeart => {
            let mut n: usize = 0;
            for e in fl.events.iter_mut().take(old_len) {
                if e.name.starts_with(HEART_MARK) && e.name != gate_name {
                    n += swap_links(&mut e.kind, NONE, chk_idx);
                }
            }
            if n == 0 {
                return Err(E::Format("heat gameover: lose heart boot events have no NONE exit"));
            }
        }
    }
    Ok(())
}

pub fn stage(rf: &mut Romfs, late: &mut Vec<Out>, work: &P) -> Res<()> {
    crate::story_skip::stage_late(rf, late, work, OVER_FLOW, patch_game_over_flow)?;
    crate::story_skip::stage_late(rf, late, work, BOOT_FLOW, patch_boot_flow)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::flows::{BOOT_FILE, OVER_FILE};
    use std::path::PathBuf as PB;

    #[test]
    fn real_romfs_game_over_and_boot_flows_patch_and_round_trip() {
        let p: PB = ootrr_game::test_romfs::path();
        if !p.join("Pack/ZsDic.pack.zs").is_file() {
            eprintln!("skipped: no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return;
        }
        let mut rf: Romfs = Romfs::open(&p).unwrap();

        let oraw: Vec<u8> = rf.read_zs(OVER_FILE).unwrap();
        let mut obf: Bf = Bf::parse(&oraw).unwrap();
        patch_game_over_flow(&mut obf).unwrap();
        let oout: Vec<u8> = obf.write().unwrap();
        assert_eq!(Bf::parse(&oout).unwrap(), obf);
        assert!(patch_game_over_flow(&mut obf).is_err());

        let braw: Vec<u8> = rf.read_zs(BOOT_FILE).unwrap();
        let mut bbf: Bf = Bf::parse(&braw).unwrap();
        let orig_main: u16 = bbf.flows.iter().find(|f| f.name == BOOT_FLOW).unwrap().entries[0].main;
        let orig_kind: Kind = bbf.flows.iter().find(|f| f.name == BOOT_FLOW).unwrap().events[orig_main as usize].kind.clone();
        patch_boot_flow(&mut bbf).unwrap();
        let fl: &Flow = bbf.flows.iter().find(|f| f.name == BOOT_FLOW).unwrap();
        let save_ev: &Event = fl.events.iter().find(|e| e.name == SAVE_NAME).unwrap();
        assert!(matches!(save_ev.kind, Kind::Action { next: NONE, .. }));
        let chk_pos: u16 = fl.events.iter().position(|e| e.name == CHK_NAME).unwrap() as u16;
        let clr_pos: u16 = fl.events.iter().position(|e| e.name == CLR_NAME).unwrap() as u16;
        let chk_ev: &Event = &fl.events[chk_pos as usize];
        assert!(matches!(
            &chk_ev.kind,
            Kind::Switch { cases, .. } if cases == &vec![Case { val: 0, ev: clr_pos }, Case { val: 1, ev: NONE }]
        ));
        let wait_pos: u16 = fl.events.iter().position(|e| e.name == WAIT_NAME).unwrap() as u16;
        let wait_ev: &Event = &fl.events[wait_pos as usize];
        match (&wait_ev.kind, &orig_kind) {
            (
                Kind::Action { next, actor, act, params },
                Kind::Action { actor: oa, act: oact, params: op, .. },
            ) => {
                assert_eq!(*next, chk_pos);
                assert_eq!(*actor, *oa);
                assert_eq!(*act, *oact);
                assert_eq!(params, op);
            }
            _ => panic!("wait event must clone the boot transition action"),
        }
        let gate_ev: &Event = fl.events.iter().find(|e| e.name == GATE_NAME).unwrap();
        assert!(matches!(
            &gate_ev.kind,
            Kind::Switch { cases, .. } if cases == &vec![Case { val: 0, ev: wait_pos }, Case { val: 1, ev: orig_main }]
        ));
        let bout: Vec<u8> = bbf.write().unwrap();
        assert_eq!(Bf::parse(&bout).unwrap(), bbf);
        assert!(patch_boot_flow(&mut bbf).is_err());
    }

    fn links_of(kind: &Kind) -> Vec<u16> {
        match kind {
            Kind::Action { next, .. } | Kind::Join { next } | Kind::Sub { next, .. } => vec![*next],
            Kind::Switch { cases, .. } | Kind::SubSwitch { cases, .. } => cases.iter().map(|c| c.ev).collect(),
            Kind::Fork { forks, .. } => forks.clone(),
            Kind::Label { .. } => Vec::new(),
        }
    }

    fn count_heart_links(fl: &Flow, target: u16) -> usize {
        let gate_name: String = format!("{HEART_MARK}Gate");
        fl.events
            .iter()
            .filter(|e| e.name.starts_with(HEART_MARK) && e.name != gate_name)
            .flat_map(|e| links_of(&e.kind))
            .filter(|&ev| ev == target)
            .count()
    }

    fn check_boot_reachability(fl: &Flow, wait_pos: u16, chk_pos: u16) {
        let mut seen: Vec<bool> = vec![false; fl.events.len()];
        let mut stack: Vec<u16> = vec![wait_pos];
        let mut reached_chk: bool = false;
        while let Some(idx) = stack.pop() {
            if idx == chk_pos {
                reached_chk = true;
                continue;
            }
            assert_ne!(idx, NONE, "lose_heart path terminated at NONE before HeatCheckPending");
            let ev: &Event = &fl.events[idx as usize];
            assert!(ev.name.starts_with(HEART_MARK), "unexpected non-HEART_MARK event {}", ev.name);
            if seen[idx as usize] {
                continue;
            }
            seen[idx as usize] = true;
            stack.extend(links_of(&ev.kind));
        }
        assert!(reached_chk);
    }

    #[test]
    fn real_romfs_lose_heart_and_heat_flows_compose_and_round_trip() {
        use crate::difficulty::flows::{Keep as K, KEEP, lose_heart_boot_with as lh_boot, lose_heart_with as lh_over};

        let p: PB = ootrr_game::test_romfs::path();
        if !p.join("Pack/ZsDic.pack.zs").is_file() {
            eprintln!("skipped: no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return;
        }
        let mut rf: Romfs = Romfs::open(&p).unwrap();

        let oraw: Vec<u8> = rf.read_zs(OVER_FILE).unwrap();
        let lraw: Vec<u8> = lh_over(&oraw).unwrap();
        let mut obf: Bf = Bf::parse(&lraw).unwrap();
        patch_game_over_flow(&mut obf).unwrap();
        let ofl: &Flow = obf.flows.iter().find(|f| f.name == OVER_FLOW).unwrap();
        let open_pos: u16 = ofl
            .events
            .iter()
            .position(|e| matches!(&e.kind, Kind::Action { actor, act, .. } if ofl.actors[*actor as usize].actions[*act as usize] == OPEN_OVER))
            .unwrap() as u16;
        let retry_pos: u16 = ofl
            .events
            .iter()
            .position(|e| matches!(&e.kind, Kind::Action { actor, act, params: Some(c), .. } if ofl.actors[*actor as usize].actions[*act as usize] == SET_RESULT && c.get("EventResult") == Some(&Val::Str(RETRY_RESULT.to_string()))))
            .unwrap() as u16;
        let inc_pos: u16 = ofl.events.iter().position(|e| e.name == INC_NAME).unwrap() as u16;
        let pend_pos: u16 = ofl.events.iter().position(|e| e.name == PEND_NAME).unwrap() as u16;
        let res_pos: u16 = ofl.events.iter().position(|e| e.name == RES_NAME).unwrap() as u16;
        let lh_res: &Event = ofl.events.iter().find(|e| e.name == format!("{HEART_MARK}Reserve")).unwrap();
        assert!(matches!(lh_res.kind, Kind::Action { next, .. } if next == pend_pos));
        assert!(matches!(ofl.events[pend_pos as usize].kind, Kind::Action { next, .. } if next == res_pos));
        assert!(matches!(ofl.events[res_pos as usize].kind, Kind::Action { next, .. } if next == retry_pos));
        assert!(matches!(ofl.events[inc_pos as usize].kind, Kind::Action { next, .. } if next == open_pos));
        let oout: Vec<u8> = obf.write().unwrap();
        assert_eq!(Bf::parse(&oout).unwrap(), obf);
        assert!(patch_game_over_flow(&mut obf).is_err());

        let braw: Vec<u8> = rf.read_zs(BOOT_FILE).unwrap();
        let vbf: Bf = Bf::parse(&braw).unwrap();
        let vfl: &Flow = vbf.flows.iter().find(|f| f.name == BOOT_FLOW).unwrap();
        let vanilla_main: u16 = vfl.entries[0].main;
        let vanilla_kind: Kind = vfl.events[vanilla_main as usize].kind.clone();
        assert!(matches!(vanilla_kind, Kind::Action { .. }));

        for keep in [KEEP, K::CountSave] {
            let lbraw: Vec<u8> = lh_boot(&braw, keep).unwrap();
            let mut bbf: Bf = Bf::parse(&lbraw).unwrap();
            let pre_none: usize = count_heart_links(bbf.flows.iter().find(|f| f.name == BOOT_FLOW).unwrap(), NONE);
            assert!(pre_none > 0);

            patch_boot_flow(&mut bbf).unwrap();
            let fl: &Flow = bbf.flows.iter().find(|f| f.name == BOOT_FLOW).unwrap();
            assert!(!fl.events.iter().any(|e| e.name == GATE_NAME || e.name == WAIT_NAME));

            let gate_pos: u16 = fl.events.iter().position(|e| e.name == format!("{HEART_MARK}Gate")).unwrap() as u16;
            let wait_pos: u16 = fl.events.iter().position(|e| e.name == format!("{HEART_MARK}Wait")).unwrap() as u16;
            assert_eq!(fl.entries[0].main, gate_pos);
            assert!(matches!(
                &fl.events[gate_pos as usize].kind,
                Kind::Switch { cases, .. } if cases == &vec![Case { val: 0, ev: wait_pos }, Case { val: 1, ev: vanilla_main }]
            ));
            assert_eq!(fl.events[vanilla_main as usize].kind, vanilla_kind);

            let chk_pos: u16 = fl.events.iter().position(|e| e.name == CHK_NAME).unwrap() as u16;
            let clr_pos: u16 = fl.events.iter().position(|e| e.name == CLR_NAME).unwrap() as u16;
            let apply_pos: u16 = fl.events.iter().position(|e| e.name == APPLY_NAME).unwrap() as u16;
            let save_pos: u16 = fl.events.iter().position(|e| e.name == SAVE_NAME).unwrap() as u16;
            assert!(matches!(
                &fl.events[chk_pos as usize].kind,
                Kind::Switch { cases, .. } if cases == &vec![Case { val: 0, ev: clr_pos }, Case { val: 1, ev: NONE }]
            ));
            assert!(matches!(fl.events[clr_pos as usize].kind, Kind::Action { next, .. } if next == apply_pos));
            assert!(matches!(fl.events[apply_pos as usize].kind, Kind::Action { next, .. } if next == save_pos));
            assert!(matches!(fl.events[save_pos as usize].kind, Kind::Action { next: NONE, .. }));

            assert_eq!(count_heart_links(fl, NONE), 0);
            assert_eq!(count_heart_links(fl, chk_pos), pre_none);
            check_boot_reachability(fl, wait_pos, chk_pos);

            let bout: Vec<u8> = bbf.write().unwrap();
            assert_eq!(Bf::parse(&bout).unwrap(), bbf);
            assert!(patch_boot_flow(&mut bbf).is_err());
        }
    }

    #[test]
    fn boot_flow_rejects_unrelated_switch_and_missing_none_exits() {
        use crate::bfevfl::Entry as E;

        let mk = |events: Vec<Event>, main: u16| -> Bf {
            let actors: Vec<Actor> = vec![Actor {
                name: SYSTEM.to_string(),
                sub: String::new(),
                arg: String::new(),
                actions: vec!["Wait".to_string()],
                queries: vec!["Check".to_string()],
                params: None,
                ep: 0xFFFF,
                cut: 1,
            }];
            let entries: Vec<E> = vec![E { name: BOOT_FLOW.to_string(), subs: Vec::new(), vars: Vec::new(), main, pad: 0 }];
            Bf { ver: [0, 4, 0, 0], bom: 0xFEFF, shift: 3, pad: 0, name: BOOT_FLOW.to_string(), flows: vec![Flow { name: BOOT_FLOW.to_string(), actors, events, entries }], tls: Vec::new() }
        };

        let mut bad_switch: Bf = mk(
            vec![
                Event { name: "Orig".to_string(), kind: Kind::Action { next: NONE, actor: 0, act: 0, params: None } },
                Event { name: "OtherSwitch".to_string(), kind: Kind::Switch { actor: 0, query: 0, cases: vec![Case { val: 0, ev: 0 }], params: None } },
            ],
            1,
        );
        assert!(patch_boot_flow(&mut bad_switch).is_err());

        let mut no_none: Bf = mk(
            vec![
                Event { name: "Orig".to_string(), kind: Kind::Action { next: NONE, actor: 0, act: 0, params: None } },
                Event { name: format!("{HEART_MARK}Wait"), kind: Kind::Action { next: 0, actor: 0, act: 0, params: None } },
                Event { name: format!("{HEART_MARK}Gate"), kind: Kind::Switch { actor: 0, query: 0, cases: vec![Case { val: 0, ev: 1 }, Case { val: 1, ev: 0 }], params: None } },
            ],
            2,
        );
        assert!(patch_boot_flow(&mut no_none).is_err());

        for name in [CHK_NAME, SAVE_NAME] {
            let mut dup: Bf = mk(
                vec![Event { name: name.to_string(), kind: Kind::Action { next: NONE, actor: 0, act: 0, params: None } }],
                0,
            );
            assert!(patch_boot_flow(&mut dup).is_err());
        }
    }
}
