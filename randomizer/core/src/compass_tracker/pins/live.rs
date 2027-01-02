use std::collections::BTreeMap as BM;

use crate::ainb::build::Spec;
use crate::ainb::graft::{root, set_root, SEQUENTIAL};
use crate::ainb::start::SET_FLAG;
use crate::ainb::Ainb;
use crate::compass_tracker::menu::{Net, Sig};
use crate::compass_tracker::pins::{Job, WHO};
use crate::error::{Error as E, Res};
use crate::flair::gameover::check_and_write;
use crate::map_tracker::menu::add_gate;

pub const IDLE: &str = "SeqExecuteGenericDummyAction";
pub const WAIT: &str = "SeqExecuteGenericWaitFrame";
const S32: usize = 0;
const BOOL: usize = 1;
const HOLD: i32 = 60;

fn s32(v: i32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

fn on(v: bool) -> Vec<u8> {
    u32::from(v).to_le_bytes().to_vec()
}

pub(in crate::compass_tracker) fn idle(n: &mut Net) -> Res<usize> {
    let seed: String = n.seed();
    n.add(&Spec::node(IDLE, &seed))
}

pub(in crate::compass_tracker) fn stay(n: &mut Net) -> Res<usize> {
    let seed: String = n.seed();
    let pause: usize = n.add(&Spec::node(WAIT, &seed).prop(S32, "Frame", s32(HOLD)))?;
    let seed: String = n.seed();
    n.add(
        &Spec::composite(SEQUENTIAL, &seed)
            .prop(S32, "BusyPolicy", s32(0))
            .prop(S32, "NumLoop", s32(0))
            .prop(S32, "PlayPolicy", s32(1))
            .prop(S32, "ResultPolicy", s32(1))
            .prop(BOOL, "IsDelayJudge", on(false))
            .prop(BOOL, "IsLoop", on(true))
            .prop(BOOL, "IsUpdateNextInFrame", on(true))
            .kid(pause, ""),
    )
}

pub fn patch(raw: &[u8], rooms: &BM<String, Vec<Job>>) -> Res<Vec<u8>> {
    let a: Ainb = Ainb::parse(raw)?;
    let own = |name: &str| rooms.values().flatten().any(|j| j.name() == name);
    if rooms.is_empty() || a.find_els(SET_FLAG).into_iter().filter_map(|i| a.in_str(i, "GameDataFullName")).any(own) {
        return Ok(raw.to_vec());
    }
    let old: usize = root(&a).ok_or_else(|| E::Msg(format!("{WHO}: the play graph has no root")))?;
    let mut n: Net = Net::new(a);
    let banc: usize = n.banc()?;
    let mut all: Vec<usize> = vec![old];
    for (map, jobs) in rooms {
        let Sig::At(here) = n.inside(banc, map)? else {
            return Err(E::Msg(format!("{WHO}: {map} cannot be told from other maps")));
        };
        let mut kids: Vec<usize> = jobs.iter().map(|j| n.job(*j)).collect::<Res<Vec<usize>>>()?;
        kids.push(stay(&mut n)?);
        let (yes, no): (usize, usize) = (n.together(&kids)?, idle(&mut n)?);
        let seed: String = n.seed();
        all.push(add_gate(&mut n.a, &seed, here, yes, no)?);
    }
    let top: usize = n.together(&all)?;
    set_root(&mut n.a, top)?;
    check_and_write(&n.a, "live compass pins")
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet as BS;

    use super::*;
    use crate::ainb::audit;
    use crate::ainb::graft::SIMULTANEOUS;
    use crate::ap::watch::{add_dispatch, MAIN};
    use crate::compass_tracker::logic::tests::{real, Real};
    use crate::compass_tracker::menu::tests::{roll, romfs, slot, src, value, State};
    use crate::compass_tracker::pins::places::folder;
    use crate::compass_tracker::pins::tests::{full, opens};
    use crate::compass_tracker::pins::{hide_flag, Pin, Plan};
    use crate::compass_tracker::plan::CheckFlag as Cf;
    use crate::flair::gameover::patch_main_update_ainb;
    use crate::map_tracker::menu::BOOL_SELECTOR;
    use crate::rng::Rng;

    fn kids(a: &Ainb, i: usize) -> Vec<usize> {
        a.params[i].group(2).iter().map(|k| k.a as usize).collect()
    }

    fn branch(a: &Ainb, i: usize, st: &State, memo: &mut BM<usize, bool>) -> usize {
        let names: Vec<&str> = a.params[i].group(2).iter().map(|k| a.s(k.b)).collect();
        assert_eq!((a.el_type(i), names), (BOOL_SELECTOR, vec!["True", "False"]));
        for p in ["ChildFrameSync", "InputValue", "IsNoSelectWhenChildBusy"] {
            assert_eq!(a.prop_bool(i, p), Some(false));
        }
        kids(a, i)[usize::from(!value(a, src(a, i, "Input"), st, memo))]
    }

    fn written(a: &Ainb, gates: &[usize], st: &State) -> BM<String, bool> {
        let mut memo: BM<usize, bool> = BM::new();
        let mut out: BM<String, bool> = BM::new();
        for g in gates {
            let on: usize = branch(a, *g, st, &mut memo);
            if a.el_name(on) == IDLE {
                continue;
            }
            assert_eq!(a.el_type(on), SIMULTANEOUS);
            let mut all: Vec<usize> = kids(a, on);
            let hold: usize = all.pop().unwrap();
            assert_eq!((a.el_type(hold), a.prop_bool(hold, "IsLoop")), (SEQUENTIAL, Some(true)), "the group ends once its flags are set");
            assert_eq!(kids(a, hold).into_iter().map(|k| a.el_name(k)).collect::<Vec<&str>>(), [WAIT]);
            for k in all {
                let set: usize = branch(a, k, st, &mut memo);
                assert_eq!((a.el_name(set), a.prop_bool(set, "ExecuteEveryFrame")), (SET_FLAG, Some(false)));
                let name: &str = a.in_str(set, "GameDataFullName").unwrap();
                assert!(out.insert(name.to_string(), slot(a, set, "Value").val[0] == 1).is_none(), "{name} is set twice");
            }
        }
        out
    }

    fn finish(f: &Cf, st: &mut State) {
        match f {
            Cf::Bool(n) => {
                st.save.on.insert(n.clone());
            }
            Cf::IntPositive(n) => {
                st.save.num.insert(n.clone(), 1);
            }
            Cf::Any(v) => finish(&v[0], st),
        }
    }

    #[test]
    fn bug_real_romfs_dungeon_pins_hide_while_playing_and_only_on_the_map_link_is_on() {
        let Some(mut rf) = romfs() else { return };
        let r: Real = real(&full(), "PINSFULL");
        let plan: Plan = Plan::new(&mut rf, &r.d, &r.seed, &r.pr.p, &r.areas).unwrap();
        let rooms: BM<String, Vec<Job>> = plan.live();
        let raw: Vec<u8> = rf.read(MAIN).unwrap();
        let out: Vec<u8> = patch(&raw, &rooms).unwrap();
        let (was, a): (Ainb, Ainb) = (Ainb::parse(&raw).unwrap(), Ainb::parse(&out).unwrap());
        assert!(audit(&a).is_empty(), "{:?}", audit(&a));
        assert!(patch(&out, &rooms).unwrap() == out, "a second patch changed the graph");
        assert!(patch(&raw, &BM::new()).unwrap() == raw, "no pins, yet the graph changed");
        let pins: usize = rooms.values().map(Vec::len).sum();
        println!("PINS play graph {} -> {} bytes, {} -> {} nodes for {pins} pins on {} maps", raw.len(), out.len(), was.els.len(), a.els.len(), rooms.len());
        let top: Vec<usize> = kids(&a, root(&a).unwrap());
        assert_eq!((top[0], top.len()), (root(&was).unwrap(), rooms.len() + 1));
        assert!(kids(&a, top[0]) == kids(&was, top[0]));
        assert!(rooms.len() > 8 && rooms.keys().all(|m| rf.has_dir(&format!("Banc/{}", folder(m))).unwrap()),"{:?}", rooms.keys());
        let floors: BS<String> = plan.spots.iter().filter(|s| s.floor.is_some()).map(|s| hide_flag(s.pin)).collect();
        let outside: BS<usize> = plan.spots.iter().filter(|s| s.floor.is_none()).map(|s| s.pin).collect();
        let (hides, counts): (Vec<Job>, Vec<Job>) = rooms.values().flatten().copied().partition(|j| !j.when_open());
        assert_eq!(hides.iter().map(|j| j.name()).collect::<BS<String>>(), floors);
        assert_eq!(counts.iter().map(|j| j.name()).collect::<BS<String>>(), plan.counts().filter(|p| outside.contains(&p.id)).map(|p| Job::Count(p).name()).collect::<BS<String>>());
        let maps: BS<&str> = hides.iter().map(|j| j.pin().map_flag.as_str()).collect();
        let mut rng: Rng = Rng::from_text("live pins");
        let mut gone: usize = 0;
        for _ in 0..6 {
            let mut st: State = roll(&r.out, &mut rng);
            st.save.on.extend(maps.iter().filter(|_| rng.below(4) > 0).map(|m| m.to_string()));
            for (map, own) in &rooms {
                st.scene = map.to_string();
                let want: BM<String, bool> = own.iter().map(|j| (j.name(), opens(*j, &st.save) == j.when_open())).collect();
                let have: BM<String, bool> = written(&a, &top[1..], &st);
                assert_eq!(have, want, "{map}");
                if let Some(j) = own.iter().find(|j| opens(**j, &st.save)) {
                    finish(&j.pin().flag, &mut st);
                    assert_eq!(written(&a, &top[1..], &st)[&j.name()], !j.when_open(), "{} keeps its pin", j.pin().loc);
                    gone += 1;
                }
            }
            st.scene = "HyruleField".to_string();
            assert!(written(&a, &top[1..], &st).is_empty());
        }
        assert!(gone > 5, "{gone}");
    }

    #[test]
    fn feat_real_romfs_live_pins_share_the_play_graph_with_archipelago_and_flair() {
        let Some(rf) = romfs() else { return };
        let pin: Pin = Pin { id: 7, loc: "x".to_string(), compass: "C".to_string(), map_flag: "M".to_string(), flag: Cf::Bool("A".to_string()), souls: Vec::new(), key: false, chest: false };
        let rooms: BM<String, Vec<Job>> = BM::from([("FireTemple".to_string(), vec![Job::Hide(&pin)])]);
        let pins = |raw: Vec<u8>| patch(&raw, &rooms).unwrap();
        let ap = |raw: Vec<u8>| {
            let mut a: Ainb = Ainb::parse(&raw).unwrap();
            add_dispatch(&mut a).unwrap();
            a.write().unwrap()
        };
        let flair = |raw: Vec<u8>| patch_main_update_ainb(&raw).unwrap();
        let raw: Vec<u8> = rf.read(MAIN).unwrap();
        for out in [ap(pins(flair(raw.clone()))), pins(ap(flair(raw.clone()))), flair(ap(pins(raw)))] {
            let a: Ainb = Ainb::parse(&out).unwrap();
            assert!(audit(&a).is_empty(), "{:?}", audit(&a));
            let mut at: Vec<usize> = vec![root(&a).unwrap()];
            let mut seen: BS<usize> = BS::new();
            while let Some(i) = at.pop() {
                if seen.insert(i) {
                    at.extend(kids(&a, i));
                }
            }
            assert!(seen.contains(&0));
            let sets: Vec<&str> = a.find_els(SET_FLAG).into_iter().filter(|i| seen.contains(i)).filter_map(|i| a.in_str(i, "GameDataFullName")).collect();
            assert_eq!(sets.iter().filter(|n| **n == hide_flag(7)).count(), 2, "{sets:?}");
            assert!(a.find_els("SeqOneShotRequestEvent").iter().any(|i| seen.contains(i)));
            assert!(a.find_els("SeqExecuteAddNonStructGameDataInt").iter().any(|i| seen.contains(i)));
        }
    }
}
