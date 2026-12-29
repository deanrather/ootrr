use std::path::Path as P;

use crate::agony_stone::{FLAG, MODE};
use crate::bfevfl::flow::NONE;
use crate::bfevfl::{Actor as Ar, Bf, Case as Ca, Cont as Ct, Flow as Fl, Kind as Kd, Val as Vl};
use crate::dungeon_credit::{set_bool, HOLDER, SET};
use crate::error::{Error as E, Res};
use crate::msbt::{self, Msbt as Ms};
use crate::npc_hints::{HI, LO, SKULL_FILE};
use crate::romfs::Romfs as Rf;
use crate::sarc::{self, Entry as En};
use crate::skull_dad::{at_least, has, unless_due};
use crate::staging::Out as Ot;
use crate::start_state::{query_slot, slot};

pub const CURSED: &str = crate::skull_dad::FLOW;
pub const CURED: &str = "Npc_Hylia_024";
pub const REWARDS: &str = crate::skull_repeat::FLOW;
pub const CAST: [&str; 3] = ["Npc_EventStarter", HOLDER, "GameSystemActor"];
pub const MET: &str = "GatheringTokenGold_FirstTalk";
pub const DONE: &str = "GatheringTokenGold_IsCompleted_Exp";
pub const CHOICE: &str = "EventQueryTalkChoice2";
pub const YES: (i32, &str) = (8811, "Yes, please.");
pub const NO: (i32, &str) = (8812, "No, thanks.");
pub const LABELS: [&str; 4] = ["OOTRR_EchoGem_AskSkulls", "OOTRR_EchoGem_AskTreasure", "OOTRR_EchoGem_Skulls", "OOTRR_EchoGem_Treasure"];
pub const LINES: [&str; 4] = [
    "I can change your Echo Gem back to\nSkulltula-seeking, if you like.",
    "I can change your Echo Gem back to\nTreasure-seeking, if you like.",
    "Done! Your Echo Gem seeks\n<Gold Skulltulas> once more.",
    "Done! Your Echo Gem seeks\n<Treasure> once more.",
];
const MSG: &str = "EventFlowMsg/Npc_SkullDad";
const FACE: &str = "{3.0:0f0100}";
const PREFIX: &str = "OOTRREchoGem";

fn bad(m: String) -> E {
    E::Msg(format!("progressive stone of agony: {m}"))
}

pub fn entries(flow: &str) -> &'static [&'static str] {
    if flow == CURED { &["Talk", "Completed_Talk"] } else { &["Talk"] }
}

pub fn id(label: &str) -> String {
    format!("{MSG}:{label}")
}

fn put(c: &mut Ct, k: &str, v: Vl) -> Res<()> {
    let at: &mut (String, Vl) = c.items.iter_mut().find(|(n, _)| n == k).ok_or_else(|| bad(format!("an event has no {k}")))?;
    at.1 = v;
    Ok(())
}

fn say(f: &mut Fl, label: &str, asks: bool, next: u16) -> Res<u16> {
    let (actor, act): (u16, u16) = slot(f, "Npc_EventStarter", "EventTalk")?;
    let mut c: Ct = crate::dungeon_credit::talk(id(label));
    put(&mut c, "IsOverrideStyle", Vl::Bool(0))?;
    put(&mut c, "OverrideStyle", Vl::Int(0))?;
    if asks {
        for (k, v) in [("ChoiceNumber", 2), ("ChoiceLabel1", YES.0), ("ChoiceLabel2", NO.0), ("ChoiceCancelNo", 1)] {
            put(&mut c, k, Vl::Int(v))?;
        }
    }
    f.push_as(PREFIX, Kd::Action { next, actor, act, params: Some(c) })
}

pub fn mode_to(on: bool) -> Res<Ct> {
    let mut c: Ct = set_bool(MODE.to_string());
    put(&mut c, "Value", Vl::Bool(u32::from(on)))?;
    Ok(c)
}

fn offer(f: &mut Fl, treasure: bool, game: u16) -> Res<u16> {
    let k: usize = usize::from(treasure);
    let done: u16 = say(f, LABELS[2 + k], false, NONE)?;
    let (actor, act): (u16, u16) = slot(f, HOLDER, SET)?;
    let flip: u16 = f.push_as(PREFIX, Kd::Action { next: done, actor, act, params: Some(mode_to(treasure)?) })?;
    let (actor, query): (u16, u16) = query_slot(f, "GameSystemActor", CHOICE)?;
    let pick: u16 = f.push_as(PREFIX, Kd::Switch { actor, query, cases: vec![Ca { val: 0, ev: flip }, Ca { val: 1, ev: game }], params: None })?;
    say(f, LABELS[k], true, pick)
}

fn after(f: &mut Fl, exp: &str, yes: u16, no: u16) -> Res<u16> {
    let (actor, query): (u16, u16) = query_slot(f, HOLDER, "EventQueryIsGameDataBoolExp")?;
    let c: Ct = Ct { items: vec![("GameDataName".to_string(), Vl::Str(exp.to_string()))] };
    f.push_as(PREFIX, Kd::Switch { actor, query, cases: vec![Ca { val: 0, ev: yes }, Ca { val: 1, ev: no }], params: Some(c) })
}

fn path(flow: &str) -> String {
    format!("Event/EventFlow/{flow}.bfevfl.zs")
}

pub fn cast(rf: &mut Rf) -> Res<Vec<Ar>> {
    let b: Bf = Bf::parse(&rf.read_zs(&path(REWARDS))?)?;
    let f: &Fl = b.flows.first().ok_or_else(|| bad(format!("{REWARDS} holds no flow")))?;
    let mut out: Vec<Ar> = Vec::new();
    for name in CAST {
        let a: &Ar = f.actors.iter().find(|a| a.name == name && a.sub.is_empty()).ok_or_else(|| bad(format!("{REWARDS} has no {name}")))?;
        out.push(Ar { actions: Vec::new(), queries: Vec::new(), ..a.clone() });
    }
    Ok(out)
}

pub fn patch(b: &mut Bf, flow: &str, cure: i32, cast: &[Ar]) -> Res<()> {
    let f: &mut Fl = b.flows.iter_mut().find(|f| f.name == flow).ok_or_else(|| bad(format!("{flow} is missing")))?;
    if f.events.iter().any(|e| e.name.starts_with(PREFIX)) {
        return Err(bad(format!("{flow} already offers the switch")));
    }
    for a in cast {
        match f.actors.iter_mut().find(|x| x.name == a.name && x.sub.is_empty()) {
            Some(x) => x.params = a.params.clone(),
            None => f.actors.push(a.clone()),
        }
    }
    let names: &[&str] = entries(flow);
    let at: Vec<usize> = (0..f.entries.len()).filter(|i| names.contains(&f.entries[*i].name.as_str())).collect();
    let game: u16 = at.first().map(|i| f.entries[*i].main).ok_or_else(|| bad(format!("{flow} has no {}", names[0])))?;
    if at.len() != names.len() || at.iter().any(|i| f.entries[*i].main != game) {
        return Err(bad(format!("the talks of {flow} differ from the game's")));
    }
    let to_skulls: u16 = offer(f, false, game)?;
    let to_treasure: u16 = offer(f, true, game)?;
    let ask: u16 = has(f, MODE, to_skulls, to_treasure)?;
    let mut top: u16 = unless_due(f, ask, game)?;
    if flow == CURSED {
        top = at_least(f, cure, game, top)?;
    }
    top = if flow == CURSED { has(f, MET, top, game)? } else { after(f, DONE, top, game)? };
    top = has(f, FLAG, top, game)?;
    for i in at {
        f.entries[i].main = top;
    }
    Ok(())
}

pub fn texts(es: &mut Vec<En>) -> Res<()> {
    let b: Vec<u8> = sarc::get(es, SKULL_FILE).ok_or_else(|| bad(format!("a message archive has no {SKULL_FILE}")))?.data.clone();
    let mut m: Ms = msbt::parse(&b)?;
    for (n, t) in [YES, NO] {
        let k: String = format!("{n:04}");
        if m.find(&k).is_some() {
            return Err(bad(format!("{SKULL_FILE} already has the answer {k}")));
        }
        m.put_markup(&k, t)?;
    }
    for (k, t) in LABELS.iter().zip(LINES) {
        m.put_markup(k, &format!("{FACE}{}", t.replace('<', HI).replace('>', LO)))?;
    }
    sarc::set(es, SKULL_FILE, m.write()?);
    Ok(())
}

pub fn sources() -> Vec<String> {
    [CURSED, CURED, REWARDS].iter().map(|f| path(f)).collect()
}

pub fn stage(rf: &mut Rf, late: &mut Vec<Ot>, work: &P, on: bool, cure: i32) -> Res<()> {
    if !on {
        return Ok(());
    }
    let who: Vec<Ar> = cast(rf)?;
    for flow in [CURSED, CURED] {
        crate::story_skip::stage_late(rf, late, work, flow, |b| patch(b, flow, cure, &who))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeSet as BS, HashMap as HM};
    use std::path::PathBuf as PB;

    use super::*;
    use crate::flow_extra::sim::{broken, run, sim, Scene as Sc};
    use crate::flow_sim::db::{Def as Df, Ty};
    use crate::flow_sim::run::{lines, End, Fin, Sim, RK};
    use crate::flow_sim::state::V;
    use crate::skull_dad::{REWARDS, TOKENS};

    const FLOWS: &str = crate::skull_repeat::FLOW;

    const STEP: &str = "Step_GatheringTokenGold";

    fn romfs() -> Option<PB> {
        let r: PB = ootrr_game::test_romfs::path();
        if r.join("Pack").join("ZsDic.pack.zs").is_file() {
            return Some(r);
        }
        eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", r.display());
        None
    }

    fn flow(rf: &mut Rf, name: &str) -> Bf {
        Bf::parse(&rf.read_zs(&format!("Event/EventFlow/{name}.bfevfl.zs")).unwrap()).unwrap()
    }

    fn world(r: &P, on: bool, hints: bool, cure: i32) -> Sim {
        let mut rf: Rf = Rf::open(r).unwrap();
        let mut fl: HM<String, Fl> = HM::new();
        for name in [CURSED, CURED] {
            let mut b: Bf = flow(&mut rf, name);
            if hints && name == CURSED {
                crate::skull_dad::patch_at(&mut b, cure).unwrap();
            }
            if on {
                let who: Vec<Ar> = cast(&mut rf).unwrap();
                patch(&mut b, name, cure, &who).unwrap();
                assert!(patch(&mut b, name, cure, &who).is_err(), "{name}: a second patch is refused");
                let game: Fl = flow(&mut rf, FLOWS).flows.remove(0);
                for a in &b.flows[0].actors {
                    let own: &Ar = game.actors.iter().find(|x| x.name == a.name).unwrap();
                    assert_eq!((&a.params, a.ep, a.cut, &a.arg), (&own.params, own.ep, own.cut, &own.arg), "{name} {}", a.name);
                    assert_eq!(a.ep, NONE, "{name} {} belongs to an entry", a.name);
                }
                let speaker: &Ar = b.flows[0].actors.iter().find(|a| a.name == CAST[0]).unwrap();
                assert_eq!(speaker.params.as_ref().unwrap().get("ExceptionalBindType"), Some(&Vl::Int(1)), "{name}: the man in front of you speaks");
            }
            let mut back: Bf = Bf::parse(&b.write_checked().unwrap()).unwrap();
            fl.insert(name.to_string(), back.flows.remove(0));
        }
        let mut s: Sim = sim(r, fl).unwrap();
        for f in [FLAG, MODE] {
            let h: u32 = s.db.reg(f);
            s.db.defs.insert(h, Df { ty: Ty::Bool, dv: V::B(false), vals: Vec::new(), exp: Vec::new() });
        }
        s
    }

    #[derive(Clone, Copy, Debug)]
    struct Case {
        man: &'static str,
        entry: &'static str,
        step: &'static str,
        met: bool,
        tokens: i32,
        taken: usize,
        child: bool,
        owned: bool,
        treasure: bool,
    }

    fn scene(c: &Case) -> Sc {
        let mut set: Vec<(String, String)> = vec![
            (STEP.to_string(), c.step.to_string()),
            (MET.to_string(), c.met.to_string()),
            (TOKENS.to_string(), c.tokens.to_string()),
            ("Sequence_IsChildhood".to_string(), c.child.to_string()),
            (FLAG.to_string(), c.owned.to_string()),
            (MODE.to_string(), c.treasure.to_string()),
        ];
        set.extend(REWARDS.iter().take(c.taken).map(|(_, f)| (f.to_string(), "true".to_string())));
        Sc { flow: c.man.to_string(), entry: c.entry.to_string(), set, own: Vec::new() }
    }

    fn said(f: &Fin) -> Vec<String> {
        lines(&f.m.log).into_iter().filter(|l| l.0 == RK::Msg).map(|l| l.1).collect()
    }

    fn told(fins: &[Fin], skip: usize) -> BS<(Vec<String>, String, String, String)> {
        fins.iter().map(|f| (said(f).split_off(skip), format!("{:?}", f.end), format!("{:?}", f.m.writes), format!("{:?} {:?}", f.m.gr, f.m.reqs))).collect()
    }

    fn cases() -> (Vec<Case>, Vec<Case>) {
        let (mut quiet, mut idle): (Vec<Case>, Vec<Case>) = (Vec::new(), Vec::new());
        for (child, treasure) in [(true, true), (true, false), (false, true), (false, false)] {
            let c: Case = Case { man: CURSED, entry: "Talk", step: "CollectToken", met: true, tokens: 0, taken: 0, child, owned: true, treasure };
            for (i, (n, _)) in REWARDS.iter().enumerate() {
                quiet.push(Case { tokens: *n, taken: i, ..c });
                quiet.push(Case { tokens: 99, taken: i, ..c });
                idle.push(Case { tokens: *n - 1, taken: i, ..c });
                idle.push(Case { tokens: *n, taken: i + 1, ..c });
            }
            idle.push(Case { tokens: 99, taken: 5, ..c });
            idle.push(Case { step: "Ready", ..c });
            quiet.push(Case { tokens: 100, taken: 5, ..c });
            quiet.push(Case { step: "Ready", met: false, ..c });
            for entry in entries(CURED) {
                let d: Case = Case { man: CURED, entry, tokens: 100, taken: 5, ..c };
                quiet.push(d);
                quiet.push(Case { step: "Complete", taken: 4, ..d });
                idle.push(Case { step: "Complete", ..d });
            }
        }
        let first: Vec<Case> = idle.iter().map(|c| Case { owned: false, ..*c }).collect();
        quiet.extend(first);
        (quiet, idle)
    }

    fn check(r: &P, hints: bool) {
        let mut old: Sim = world(r, false, hints, 100);
        let mut new: Sim = world(r, true, hints, 100);
        let (quiet, idle): (Vec<Case>, Vec<Case>) = cases();
        let mut paid: BS<&str> = BS::new();
        for c in &quiet {
            let a: Vec<Fin> = run(&mut old, &scene(c)).unwrap();
            let b: Vec<Fin> = run(&mut new, &scene(c)).unwrap();
            assert!(!b.is_empty() && broken(&b) == broken(&a), "{c:?}");
            assert_eq!(told(&a, 0), told(&b, 0), "{c:?}");
            assert!(b.iter().flat_map(said).all(|l| !l.contains("OOTRR_EchoGem")), "{c:?}");
            if c.owned && c.man == CURSED && c.taken < 5 && c.tokens >= REWARDS[c.taken].0 {
                let flag: &str = REWARDS[c.taken].1;
                assert!(b.iter().any(|f| f.m.writes.get(flag).map(String::as_str) == Some("true")), "{c:?} never pays {flag}");
                paid.insert(flag);
            }
            if c.owned && c.man == CURSED && c.tokens == 100 {
                assert!(b.iter().any(|f| f.m.writes.contains_key("GatheringTokenGold_Father_BacktoHuman")), "{c:?} never cures him");
                paid.insert("100");
            }
        }
        assert_eq!(paid.len(), 6);
        for c in &idle {
            let a: Vec<Fin> = run(&mut old, &scene(c)).unwrap();
            let k: usize = usize::from(!c.treasure);
            let ask: String = format!("message {} (2 choices)", id(LABELS[k]));
            let b: Vec<Fin> = run(&mut new, &scene(c)).unwrap();
            assert!(b.iter().all(|f| said(f)[0] == ask), "{c:?}");
            let done: String = format!("message {}", id(LABELS[2 + k]));
            let (yes, no): (Vec<Fin>, Vec<Fin>) = b.into_iter().partition(|f| f.m.writes.contains_key(MODE));
            assert_eq!(yes.len(), 1, "{c:?}");
            assert_eq!((said(&yes[0]), &yes[0].end), (vec![ask, done], &End::Done), "{c:?}");
            let wrote: Vec<(&str, &str)> = yes[0].m.writes.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
            assert_eq!(wrote, vec![(MODE, if c.treasure { "false" } else { "true" })], "{c:?}");
            assert_eq!(told(&a, 0), told(&no, 1), "{c:?}: no is his usual talk");
        }
        println!("ECHO GEM TALKS: hints {hints}, {} without the offer, {} with it", quiet.len(), idle.len());
    }

    #[test]
    fn the_cursed_man_pays_every_reward_first_and_then_offers_the_other_gem_mode() {
        let Some(r) = romfs() else { return };
        check(&r, false);
    }

    #[test]
    fn the_cursed_man_offers_the_other_gem_mode_beside_his_hundred_token_hint() {
        let Some(r) = romfs() else { return };
        check(&r, true);
    }

    #[test]
    fn the_cursed_man_is_cured_instead_of_offering_at_a_lower_token_count() {
        let Some(r) = romfs() else { return };
        let mut s: Sim = world(&r, true, false, 30);
        let c: Case = Case { man: CURSED, entry: "Talk", step: "CollectToken", met: true, tokens: 30, taken: 3, child: true, owned: true, treasure: true };
        let offers = |f: &Fin| -> bool { said(f).iter().any(|l| l.contains("OOTRR_EchoGem")) };
        assert!(run(&mut s, &scene(&c)).unwrap().iter().all(|f| !offers(f)));
        assert!(run(&mut s, &scene(&Case { tokens: 29, taken: 2, ..c })).unwrap().iter().all(offers));
    }

    #[test]
    fn the_cursed_man_stands_in_both_ages_and_only_talks_through_the_patched_entries() {
        let Some(r) = romfs() else { return };
        let mut rf: Rf = Rf::open(&r).unwrap();
        let mut met: BS<(String, &str)> = BS::new();
        for f in rf.list("Banc/KakarikoVillage").unwrap() {
            let raw: Vec<u8> = rf.read_zs(&f).unwrap();
            for man in [CURSED, CURED] {
                if raw.windows(man.len()).any(|w| w == man.as_bytes()) {
                    met.insert((f.clone(), man));
                }
            }
        }
        println!("ECHO GEM MAPS: {met:?}");
        for age in ["_Child_", "_Adult_"] {
            assert!([CURSED, CURED].iter().all(|m| met.iter().any(|(f, x)| f.contains(age) && x == m)), "{age}");
        }
        for man in [CURSED, CURED] {
            let b: Bf = flow(&mut rf, man);
            let talks: Vec<&str> = b.flows[0].entries.iter().map(|e| e.name.as_str()).filter(|n| !n.ends_with("Near")).collect();
            assert_eq!(talks, entries(man), "{man}");
        }
    }

    #[test]
    fn the_cursed_mans_echo_gem_lines_fit_his_box_in_every_language() {
        let width: usize = crate::npc_hints::WIDTH;
        for t in LINES {
            assert!(!t.contains(';') && t.lines().count() == 2, "{t}");
            assert!(t.replace(['<', '>'], "").lines().all(|l| l.len() <= width), "{t}");
        }
        let Some(r) = romfs() else { return };
        let mut rf: Rf = Rf::open(&r).unwrap();
        for l in crate::hints::languages(&rf).unwrap() {
            let raw: Vec<u8> = rf.read_zs(&l).unwrap();
            let mut es: Vec<En> = sarc::parse(&raw).unwrap();
            texts(&mut es).unwrap();
            assert!(texts(&mut es).is_err(), "{l}: a second patch is refused");
            let m: Ms = msbt::parse(&sarc::get(&es, SKULL_FILE).unwrap().data).unwrap();
            for (n, t) in [YES, NO] {
                assert_eq!(m.text(&n.to_string()).unwrap(), msbt::from_markup(t).unwrap(), "{l}");
            }
            assert!(LABELS.iter().all(|k| m.find(k).is_some()), "{l}");
        }
    }
}
