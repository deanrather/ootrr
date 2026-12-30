use crate::ainb::scene::OR;
use crate::ainb::{audit, Ainb, Input};
use crate::difficulty::fireballs::NODE as ROCKS;
use crate::difficulty::gates::{AREA_NODE, BOOL, DELETE, HIT_NODE};
use crate::door_open::multi_entry;
use crate::error::{Error as E, Res};
use crate::qol::Have;
use crate::romfs::Romfs;
use crate::staging::Out;

const FAN: &str = "ActorLogicFallingRockManager_05";
const RAIL: &str = "Gimmick_DeathMountainTrail_FallingRock_2ee1.logic.module";
const SHAKE: &str = "ActorLogicCameraShakeManager";
const WEATHER: &str = "DeathMountainTrail_FallingRockArea_SetWeather_3ff9.logic.module";
const ACTIVE: &str = "IsActive";
const ALL_DELETE: &str = "PrefabAllDelete";
const AREA_DELETE: &str = "AreaDelete";

struct Feed {
    node: &'static str,
    from: &'static str,
    out: &'static str,
}

struct Edit {
    tag: &'static str,
    cuts: &'static [(&'static str, &'static str)],
    feed: Option<Feed>,
}

const AREA_CUT: &[(&str, &str)] = &[(AREA_NODE, DELETE)];

const EDITS: &[Edit] = &[
    Edit { tag: "7fa0", cuts: AREA_CUT, feed: None },
    Edit { tag: "0656", cuts: AREA_CUT, feed: None },
    Edit { tag: "2eb6", cuts: AREA_CUT, feed: None },
    Edit { tag: "90f5", cuts: AREA_CUT, feed: None },
    Edit { tag: "128e", cuts: AREA_CUT, feed: Some(Feed { node: ROCKS, from: HIT_NODE, out: "IsHit" }) },
    Edit { tag: "4399", cuts: &[], feed: Some(Feed { node: FAN, from: OR, out: "True" }) },
    Edit { tag: "83df", cuts: &[(RAIL, ALL_DELETE), (SHAKE, DELETE)], feed: None },
    Edit { tag: "4d18", cuts: &[(WEATHER, AREA_DELETE)], feed: None },
];

fn file(tag: &str) -> String {
    format!("Logic/DeathMountainTrail_Child_Prefab_{tag}.logic.module.ainb")
}

pub fn sources() -> Vec<String> {
    EDITS.iter().map(|e| file(e.tag)).collect()
}

fn only(a: &Ainb, node: &str, tag: &str) -> Res<usize> {
    let v: Vec<usize> = a.find_els(node);
    match v[..] {
        [i] => Ok(i),
        _ => Err(E::Msg(format!("child trail hazards: {tag} holds {} {node} nodes, not 1", v.len()))),
    }
}

fn feeders(a: &Ainb, i: usize, k: usize, name: &str) -> Vec<usize> {
    let Some(x): Option<Input> = a.find_in(i, k, name).and_then(|g| a.input(k, g)) else {
        return Vec::new();
    };
    if x.src <= -100 {
        let at: usize = (-100 - i32::from(x.src)) as usize;
        return (at..at + x.plug.max(0) as usize).filter_map(|j| multi_entry(a, j)).map(|(n, _)| usize::from(n)).collect();
    }
    usize::try_from(x.src).into_iter().collect()
}

fn ungate(a: &mut Ainb, f: &Feed, tag: &str) -> Res<()> {
    let i: usize = only(a, f.node, tag)?;
    let near: Vec<usize> = feeders(a, i, BOOL, ACTIVE).into_iter().flat_map(|g| feeders(a, g, BOOL, "BoolMulti")).filter(|&s| a.el_name(s) == f.from).collect();
    let [src]: [usize; 1] = near[..].try_into().map_err(|_| E::Msg(format!("child trail hazards: the gate in {tag} reads {} {} nodes, not 1", near.len(), f.from)))?;
    a.feed(i, BOOL, ACTIVE, src, f.out)
}

fn patch(raw: &[u8], e: &Edit) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    for (node, input) in e.cuts {
        let i: usize = only(&a, node, e.tag)?;
        if !a.force_bool(i, input, false)? {
            return Err(E::Msg(format!("child trail hazards: {input} in {} is not linked", e.tag)));
        }
    }
    if let Some(f) = &e.feed {
        ungate(&mut a, f, e.tag)?;
    }
    let bad: Vec<String> = audit(&a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("child trail hazards: {} no longer checks out: {}", e.tag, bad.join(", "))));
    }
    a.write()
}

pub fn stage(rf: &mut Romfs, have: Have) -> Res<Vec<Out>> {
    let mut outs: Vec<Out> = Vec::new();
    for e in EDITS {
        let path: String = file(e.tag);
        let raw: Vec<u8> = match have(&path) {
            Some(b) => b,
            None => rf.read(&path)?,
        };
        let z: Vec<u8> = patch(&raw, e)?;
        outs.push(Out { path, old: raw.len(), new: z.len(), z });
    }
    Ok(outs)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet as BS;
    use std::path::PathBuf as PB;

    use super::*;
    use crate::difficulty::Opts;

    const PEAK: &str = "MountainTrail_HasReachedPeak_Child";
    const FAIRY: &str = "Meet_GreatFairy_IsAfter_GetFairyBreath_Exp";
    const DEMO: &str = "MountainTrail_ChildFallingRockDemoActivated";
    const DROP: &str = "MountainTrail_Child_DropFirstFallingRock";

    fn dump() -> Option<PB> {
        ootrr_game::test_romfs::env_var().ok().map(PB::from).filter(|p| p.join("Logic").is_dir())
    }

    fn none(_: &str) -> Option<Vec<u8>> {
        None
    }

    fn behind(a: &Ainb, i: usize, name: &str) -> BS<usize> {
        let mut seen: BS<usize> = BS::new();
        let mut todo: Vec<usize> = feeders(a, i, BOOL, name);
        while let Some(n) = todo.pop() {
            if !seen.insert(n) {
                continue;
            }
            for k in 0..6 {
                for g in a.input_ids(n, k) {
                    let x: Input = a.input(k, g).unwrap();
                    todo.extend(feeders(a, n, k, a.s(x.name)));
                }
            }
        }
        seen
    }

    fn flags(a: &Ainb, i: usize, name: &str) -> BS<String> {
        behind(a, i, name).into_iter().filter_map(|n| a.in_str(n, "GameDataNameBool").or_else(|| a.in_str(n, "GameDataNameBoolExp"))).map(str::to_string).collect()
    }

    fn areas(a: &Ainb, i: usize, name: &str) -> usize {
        behind(a, i, name).into_iter().filter(|&n| a.el_name(n) == AREA_NODE).count()
    }

    fn stops(a: &Ainb) -> BS<String> {
        let mut v: BS<String> = BS::new();
        for i in 0..a.els.len() {
            for name in [DELETE, ALL_DELETE, AREA_DELETE, ACTIVE] {
                v.extend(flags(a, i, name));
            }
        }
        v
    }

    fn names(v: &[&str]) -> BS<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn feat_every_child_trail_module_fires_whatever_the_story_state() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let outs: Vec<Out> = stage(&mut rf, &none).unwrap();
        assert_eq!(outs.iter().map(|o| o.path.clone()).collect::<Vec<String>>(), sources());
        assert_eq!(outs.len(), 8);
        for (o, e) in outs.iter().zip(EDITS) {
            let was: Ainb = Ainb::parse(&rf.read(&o.path).unwrap()).unwrap();
            let now: Ainb = Ainb::parse(&o.z).unwrap();
            assert!(audit(&now).is_empty(), "{}", o.path);
            assert_eq!(now.write().unwrap(), o.z, "{}", o.path);
            assert_eq!(now.els.len(), was.els.len(), "{}", o.path);
            let gated: BS<String> = match e.tag {
                "128e" => names(&[PEAK, FAIRY, DEMO, DROP]),
                "4399" => names(&[FAIRY, DEMO]),
                "83df" | "4d18" => names(&[FAIRY]),
                _ => names(&[PEAK, FAIRY]),
            };
            assert_eq!(stops(&was), gated, "{}", o.path);
            assert!(stops(&now).is_empty(), "{}: {:?}", o.path, stops(&now));
        }
    }

    #[test]
    fn the_rocks_still_wait_for_link_to_stand_in_their_own_areas() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        for o in stage(&mut rf, &none).unwrap() {
            let was: Ainb = Ainb::parse(&rf.read(&o.path).unwrap()).unwrap();
            let now: Ainb = Ainb::parse(&o.z).unwrap();
            for node in [ROCKS, FAN] {
                for i in now.find_els(node) {
                    let want: usize = if node == FAN { 3 } else { 1 };
                    assert_eq!(areas(&was, i, ACTIVE), want, "{}", o.path);
                    assert_eq!(areas(&now, i, ACTIVE), want, "{}", o.path);
                    assert_eq!(flags(&now, i, "isOtherMode"), flags(&was, i, "isOtherMode"), "{}", o.path);
                    let g: usize = now.find_in(i, BOOL, ACTIVE).unwrap();
                    let x: Input = now.input(BOOL, g).unwrap();
                    let w: u32 = now.out_word(x.src as usize, BOOL, x.plug as usize).unwrap();
                    assert_ne!(w & crate::ainb::build::LINKED, 0, "{}", o.path);
                    let plugs: Vec<u32> = now.params[i].group(0).iter().filter(|p| now.s(p.b) == ACTIVE).map(|p| p.a).collect();
                    assert_eq!(plugs, vec![x.src as u32], "{}", o.path);
                    let mut listed: Vec<u16> = now.queries_listed(i);
                    let mut read: Vec<u16> = now.queries_read(i);
                    listed.sort();
                    read.sort();
                    assert_eq!(listed, read, "{}", o.path);
                }
            }
        }
    }

    #[test]
    fn an_earlier_edit_is_kept_and_a_second_patch_is_refused() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let first: String = file("7fa0");
        let mut a: Ainb = Ainb::parse(&rf.read(&first).unwrap()).unwrap();
        let i: usize = a.find_els(ROCKS)[0];
        a.force_bool(i, "IsDisableRare", true).unwrap();
        let raw: Vec<u8> = a.write().unwrap();
        let outs: Vec<Out> = stage(&mut rf, &|p: &str| (p == first).then(|| raw.clone())).unwrap();
        let now: Ainb = Ainb::parse(&outs[0].z).unwrap();
        let x: Input = now.input(BOOL, now.find_in(i, BOOL, "IsDisableRare").unwrap()).unwrap();
        assert_eq!(x.val, vec![1, 0, 0, 0]);
        for (o, e) in outs.iter().zip(EDITS) {
            assert!(patch(&o.z, e).is_err(), "{}", o.path);
        }
    }

    #[test]
    fn feat_any_extra_hazards_percentage_brings_the_whole_child_trail() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        for (pct, want) in [(0, 0), (10, sources().len()), (100, sources().len())] {
            for seed in ["seed", "other", "third"] {
                let outs: Vec<Out> = crate::difficulty::stage(&mut rf, &Opts { extra_hazards: pct, ..Opts::default() }, &none, seed).unwrap();
                let n: usize = sources().iter().filter(|p| outs.iter().any(|o| o.path == **p)).count();
                assert_eq!(n, want, "{pct}% {seed}");
                assert!(outs.iter().all(|o| !o.path.starts_with("Banc/DeathMountainTrail/DeathMountainTrail_Child")), "{pct}% {seed}");
            }
        }
    }
}
