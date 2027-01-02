use std::path::Path as P;

use crate::agony_stone::area::{at_plug, bad, more_heap, ANY_FAR, ANY_MAP, ANY_NEAR, EVERY, KEY_FAR, KEY_NEAR, LIT};
use crate::agony_stone::glow::{DIM, FAR_GOLD, FAR_SILVER, NEAR_GOLD, NEAR_SILVER, WEAK_CALL};
use crate::agony_stone::{FLAG, FLAG_3};
use crate::ainb::build::Spec as Sp;
use crate::ainb::{audit, root, Ainb as Ai};
use crate::byml::{Byml as By, Node as Nd};
use crate::custom_enemies::kit::Graph as Gr;
use crate::difficulty::flows::{BATTLE_BGM, BOSS_FLAG, MINIBOSS_BGM};
use crate::difficulty::saved_flags as sf;
use crate::enhanced_camera::EVENT as SCENE;
use crate::error::Res;
use crate::pickup_pack::pack_of;
use crate::pickup_pack::rows::{self, ACTOR_INFO};
use crate::romfs::Romfs as Rf;
use crate::sarc::{self, Entry as En};
use crate::staging::Out as Ot;
use crate::story_skip::stage_late_file as late;

pub const GEMS: [&str; 2] = ["Armor_Child_AgonyStone", "Armor_Adult_AgonyStone"];
pub const GEM_AI: &str = "AI/Armor_Child_AgonyStone.root.ainb";
pub const BATTLE: [&str; 2] = [BATTLE_BGM, MINIBOSS_BGM];
pub const ACTIVE: &str = "QuerySoundIsActiveBgm";
pub const VANILLA: &str = "SelectorAgonyStone";
pub const HEAP_MORE: i32 = 0x7000;
const PLAY: &str = "OneShotASPlay";
const RUMBLE: &str = "OneShotControllerRumble";
const RESPONSE: &str = "OneShotSetNonStructGameDataEnum";
const EVENT: &str = "QueryASGetTriggerEvent";
const NOTHING: &str = "OneshotDoNothing";
const TAG: &str = "OOTRRAgonyGem";
const SELECTOR: u16 = 7;
const S32: usize = 0;
const BOOL: usize = 1;
const F32: usize = 2;
const STR: usize = 3;
const ENUM: usize = 5;

fn no() -> Vec<u8> {
    vec![0; 4]
}

pub fn pick(a: &mut Ai, tag: &str, from: usize, on: usize, off: usize) -> Res<usize> {
    let s: String = format!("{TAG}#{tag}");
    let mut n: Sp = Sp::composite(SELECTOR, &s)
        .prop(S32, "CalculateTiming", no())
        .prop(BOOL, "ChildFrameSync", no())
        .prop(BOOL, "InputValue", no())
        .prop(BOOL, "IsNoSelectWhenChildBusy", no())
        .linked(BOOL, "Input", from, 0)
        .kid(on, "True")
        .kid(off, "False");
    n.link_extra = 8;
    a.add_node(&n)
}

fn play(a: &mut Ai, name: &str) -> Res<usize> {
    let (key, none): (Vec<u8>, Vec<u8>) = (a.pool.add(name).to_le_bytes().to_vec(), a.pool.add("").to_le_bytes().to_vec());
    let s: String = format!("{TAG}#play {name}");
    a.add_node(
        &Sp::node(PLAY, &s)
            .prop(BOOL, EVERY, no())
            .prop(BOOL, "IsIgnoreSameCommand", no())
            .prop(F32, "PlayRate", 1f32.to_le_bytes().to_vec())
            .prop(STR, "ASCommand", key)
            .prop(STR, "Partial", none),
    )
}

fn weak(a: &mut Ai) -> Res<usize> {
    let key: Vec<u8> = a.pool.add(WEAK_CALL).to_le_bytes().to_vec();
    let s: String = format!("{TAG}#weak");
    a.add_node(
        &Sp::node(RUMBLE, &s)
            .prop(BOOL, EVERY, no())
            .constant(BOOL, "IsDisAttenuation", no())
            .constant(BOOL, "IsEvent", no())
            .constant(F32, "Gain", (-1f32).to_le_bytes().to_vec())
            .constant(F32, "ImpactRange", no())
            .constant(F32, "Length", no())
            .constant(STR, "RumbleCall", key),
    )
}

fn light(a: &mut Ai, on: bool) -> Res<usize> {
    let n: usize = sf::write(a, LIT, &format!("{TAG}#lit {on}"), on)?;
    a.set_prop_bool(n, EVERY, true)?;
    Ok(n)
}

fn one(a: &Ai, name: &str) -> Res<usize> {
    let [i] = a.find_els(name)[..] else {
        return Err(bad(format!("{GEM_AI} does not have one {name}")));
    };
    Ok(i)
}

fn answer(a: &Ai, i: usize) -> Option<&str> {
    let g: usize = a.find_in(i, ENUM, "Value")?;
    let q: usize = usize::try_from(a.input(ENUM, g)?.src).ok()?;
    a.in_str(q, "String")
}

fn response(a: &Ai, want: &str) -> Res<usize> {
    a.find_els(RESPONSE).into_iter().find(|i| answer(a, *i) == Some(want)).ok_or_else(|| bad(format!("{GEM_AI} never answers {want}")))
}

fn when(a: &mut Ai, flag: &str, yes: usize, other: usize) -> Res<usize> {
    let f: usize = sf::read(a, flag, &format!("{TAG}#read {flag}"))?;
    pick(a, flag, f, yes, other)
}

pub fn gem_graph(raw: &[u8], music: bool) -> Res<Vec<u8>> {
    let mut a: Ai = Ai::parse(raw)?;
    let old: usize = one(&a, VANILLA)?;
    let (up, plug): (usize, usize) = a.parent_of(old)?;
    let (quiet, soft, loud): (usize, usize, usize) = (response(&a, "None")?, response(&a, "Weak")?, response(&a, "Strong")?);
    let dark = |n: &usize| -> bool { a.params[*n].group(2).iter().any(|p| a.prop_str(p.a as usize, "ASCommand") == Some("Off")) };
    let off: usize = a.parents_of(quiet).into_iter().map(|p| p.0).find(dark).ok_or_else(|| bad(format!("{GEM_AI} has no state that is off")))?;
    let event: usize = one(&a, EVENT)?;
    let (strong, _): (usize, usize) = a.parent_of(one(&a, RUMBLE)?)?;
    let nothing: usize = one(&a, NOTHING)?;
    let buzz: usize = weak(&mut a)?;
    let soft_buzz: usize = pick(&mut a, "weak rumble", event, buzz, nothing)?;
    let rings: [(&str, usize, usize); 4] = [(FAR_SILVER, soft, soft_buzz), (NEAR_SILVER, loud, strong), (FAR_GOLD, soft, soft_buzz), (NEAR_GOLD, loud, strong)];
    let lit: usize = light(&mut a, true)?;
    let unlit: usize = light(&mut a, false)?;
    let steady: usize = play(&mut a, DIM)?;
    let plays: Vec<usize> = rings.iter().map(|r| play(&mut a, r.0)).collect::<Res<Vec<usize>>>()?;
    let top: usize = root(&a).ok_or_else(|| bad(format!("{GEM_AI} has no root")))?;
    let mut g: Gr = Gr::from_ainb(a);
    let dark: usize = g.parallel(&format!("{TAG}#dark"), 0, 0, &[off, unlit])?;
    let dim: usize = g.parallel(&format!("{TAG}#dim"), 0, 0, &[quiet, steady, lit])?;
    let mut states: [usize; 4] = [0; 4];
    for ((s, p), (name, reply, shake)) in states.iter_mut().zip(plays).zip(rings) {
        *s = g.parallel(&format!("{TAG}#{name}"), 0, 0, &[reply, p, shake, lit])?;
    }
    let [far_silver, near_silver, far_gold, near_gold]: [usize; 4] = states;
    let mut a: Ai = g.set_root(top)?;
    let room: usize = when(&mut a, ANY_MAP, dim, dark)?;
    let far: usize = when(&mut a, ANY_FAR, far_silver, room)?;
    let near: usize = when(&mut a, ANY_NEAR, near_silver, far)?;
    let key_far: usize = when(&mut a, KEY_FAR, far_gold, near)?;
    let key: usize = when(&mut a, KEY_NEAR, near_gold, key_far)?;
    let third: usize = when(&mut a, FLAG_3, key, near)?;
    let mut calm: usize = when(&mut a, BOSS_FLAG, room, third)?;
    for b in BATTLE.into_iter().filter(|_| music) {
        let name: Vec<u8> = a.pool.add(b).to_le_bytes().to_vec();
        let s: String = format!("{TAG}#playing {b}");
        let q: usize = a.add_node(&Sp::query(ACTIVE, &s).constant(STR, "BgmName", name).out(BOOL, "IsPlaying"))?;
        calm = pick(&mut a, b, q, room, calm)?;
    }
    let all: usize = when(&mut a, FLAG, calm, old)?;
    let scene: usize = a.add_node(&Sp::query(SCENE, &format!("{TAG}#scene")).out(BOOL, "IsPlayingMainEvent").spare(STR, "PlayingMainEventName"))?;
    let top: usize = pick(&mut a, "in a scene", scene, dark, all)?;
    a.params[up].plugs[plug].a = at_plug(top)?;
    let faults: Vec<String> = audit(&a);
    if !faults.is_empty() {
        return Err(bad(format!("{GEM_AI} does not check out: {}", faults.join(", "))));
    }
    a.write()
}

pub fn gem_pack(raw: &[u8], music: bool) -> Res<Vec<u8>> {
    let mut es: Vec<En> = sarc::parse(raw)?;
    let b: Vec<u8> = gem_graph(&sarc::get(&es, GEM_AI).ok_or_else(|| bad(format!("a worn gem has no {GEM_AI}")))?.data, music)?;
    sarc::set(&mut es, GEM_AI, b);
    sarc::write(&es)
}

pub fn heaps(y: &mut By) -> Res<()> {
    for g in GEMS {
        let r: Option<&mut Nd> = y.root.as_arr_mut().and_then(|v| v.iter_mut().find(|r| rows::id(r) == Some(g)));
        more_heap(r.ok_or_else(|| bad(format!("{ACTOR_INFO} has no {g}")))?, HEAP_MORE, g)?;
    }
    Ok(())
}

pub fn sources() -> Vec<String> {
    GEMS.iter().map(|g| pack_of(g)).collect()
}

pub fn stage(rf: &mut Rf, outs: &mut Vec<Ot>, work: &P, music: bool) -> Res<()> {
    for g in GEMS {
        late(rf, outs, work, &pack_of(g), |raw| gem_pack(raw, music))?;
    }
    late(rf, outs, work, ACTOR_INFO, |raw| {
        let mut y: By = By::parse(raw)?;
        heaps(&mut y)?;
        y.write()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agony_stone::glow::STRONG_CALL;
    use std::collections::BTreeSet as BS;
    use std::path::PathBuf as PB;

    fn game() -> Option<Rf> {
        let r: PB = ootrr_game::test_romfs::path();
        if r.join("Pack").join("ZsDic.pack.zs").is_file() {
            return Some(Rf::open(&r).unwrap());
        }
        eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", r.display());
        None
    }

    fn vanilla(rf: &mut Rf, gem: &str) -> Vec<u8> {
        let es: Vec<En> = sarc::parse(&rf.read_zs(&pack_of(gem)).unwrap()).unwrap();
        sarc::get(&es, GEM_AI).unwrap().data.clone()
    }

    fn kids(a: &Ai, n: usize) -> Vec<usize> {
        a.params[n].group(2).iter().map(|p| p.a as usize).collect()
    }

    fn below(a: &Ai, from: usize) -> BS<usize> {
        let mut seen: BS<usize> = BS::new();
        let mut todo: Vec<usize> = vec![from];
        while let Some(n) = todo.pop() {
            if seen.insert(n) {
                todo.extend(kids(a, n));
            }
        }
        seen
    }

    fn asked(a: &Ai, n: usize) -> usize {
        usize::try_from(a.input(BOOL, a.find_in(n, BOOL, "Input").unwrap()).unwrap().src).unwrap()
    }

    fn reached(a: &Ai, yes: &[&str]) -> usize {
        let flagged: usize = a.parent_of(one(a, VANILLA).unwrap()).unwrap().0;
        let mut n: usize = a.parent_of(flagged).unwrap().0;
        assert_eq!(a.el_name(asked(a, n)), SCENE);
        while a.el_name(n) != VANILLA && a.find_in(n, BOOL, "Input").is_some() {
            let q: usize = asked(a, n);
            let name: &str = a.in_str(q, "GameDataFullName").or_else(|| a.in_str(q, "BgmName")).unwrap_or(a.el_name(q));
            n = kids(a, n)[usize::from(!yes.contains(&name))];
        }
        n
    }

    fn shown(a: &Ai, n: usize) -> (Vec<String>, Vec<String>, Vec<String>) {
        let all: BS<usize> = below(a, n);
        let named = |what: &str| -> Vec<usize> { all.iter().copied().filter(|i| a.el_name(*i) == what).collect() };
        let commands: Vec<String> = named(PLAY).into_iter().map(|i| a.prop_str(i, "ASCommand").unwrap().to_string()).collect();
        let answers: Vec<String> = named(RESPONSE).into_iter().map(|i| answer(a, i).unwrap().to_string()).collect();
        let mut calls: Vec<String> = Vec::new();
        for i in named(RUMBLE) {
            let gate: usize = a.parent_of(i).unwrap().0;
            assert!(all.contains(&gate));
            assert_eq!(a.el_name(asked(a, gate)), EVENT, "a rumble does not wait for the pulse");
            assert_eq!(kids(a, gate)[0], i);
            calls.push(a.in_str(i, "RumbleCall").unwrap().to_string());
        }
        (commands, answers, calls)
    }

    fn lights(a: &Ai, n: usize) -> Vec<bool> {
        let puts: Vec<usize> = below(a, n).into_iter().filter(|i| a.in_str(*i, "GameDataFullName") == Some(LIT)).collect();
        assert!(puts.iter().all(|i| a.el_name(*i) == sf::PUT && a.prop_bool(*i, EVERY) == Some(true)));
        puts.into_iter().map(|i| a.input(BOOL, a.find_in(i, BOOL, "Value").unwrap()).unwrap().val[0] == 1).collect()
    }

    fn want(yes: &[&str], combat: bool) -> (&'static str, &'static str, Option<&'static str>) {
        let on = |f: &str| -> bool { yes.contains(&f) };
        let (key, calm): (bool, bool) = (on(FLAG_3), !combat);
        let order: [(bool, (&str, &str, Option<&str>)); 5] = [
            (calm && key && on(KEY_NEAR), (NEAR_GOLD, "Strong", Some(STRONG_CALL))),
            (calm && key && on(KEY_FAR), (FAR_GOLD, "Weak", Some(WEAK_CALL))),
            (calm && on(ANY_NEAR), (NEAR_SILVER, "Strong", Some(STRONG_CALL))),
            (calm && on(ANY_FAR), (FAR_SILVER, "Weak", Some(WEAK_CALL))),
            (on(ANY_MAP), (DIM, "None", None)),
        ];
        order.into_iter().find(|x| x.0).map_or(("Off", "None", None), |x| x.1)
    }

    fn table(a: &Ai, fights: &[&str]) -> usize {
        let mut states: usize = 0;
        for bits in 0..512u32 {
            let on = |k: u32| -> bool { bits >> k & 1 == 1 };
            let scene: bool = on(8);
            let mut yes: Vec<&str> = [FLAG, FLAG_3, ANY_MAP, ANY_FAR, ANY_NEAR, KEY_FAR, KEY_NEAR].into_iter().enumerate().filter(|(k, _)| on(*k as u32)).map(|x| x.1).collect();
            let sources: Vec<Option<&str>> = if on(7) { fights.iter().map(|f| Some(*f)).collect() } else { vec![None] };
            yes.extend(scene.then_some(SCENE));
            for fight in sources {
                yes.extend(fight);
                let n: usize = reached(a, &yes);
                if !on(0) && !scene {
                    assert_eq!(a.el_name(n), VANILLA, "{yes:?}");
                    assert!(lights(a, n).is_empty(), "the first gem writes {LIT}");
                } else {
                    let (command, reply, call): (&str, &str, Option<&str>) = if scene { ("Off", "None", None) } else { want(&yes, on(7)) };
                    assert_eq!(lights(a, n), [command != "Off"], "{yes:?}");
                    let got: (Vec<String>, Vec<String>, Vec<String>) = shown(a, n);
                    assert_eq!(got, (vec![command.to_string()], vec![reply.to_string()], call.iter().map(|c| c.to_string()).collect()), "{yes:?}");
                }
                if fight.is_some() {
                    yes.pop();
                }
            }
            states += 1;
        }
        states
    }

    #[test]
    fn agony_stone_worn_gem_follows_the_priority_order_in_every_state() {
        let Some(mut rf) = game() else {
            return;
        };
        for g in GEMS {
            let a: Ai = Ai::parse(&gem_graph(&vanilla(&mut rf, g), true).unwrap()).unwrap();
            assert!(audit(&a).is_empty());
            assert_eq!(a.find_els(ACTIVE).len(), 2);
            assert_eq!(table(&a, &[BATTLE[0], BATTLE[1], BOSS_FLAG]), 512);
        }
    }

    #[test]
    fn agony_stone_worn_gem_without_battle_music_asks_only_for_boss_fights() {
        let Some(mut rf) = game() else {
            return;
        };
        for g in GEMS {
            let a: Ai = Ai::parse(&gem_graph(&vanilla(&mut rf, g), false).unwrap()).unwrap();
            assert!(audit(&a).is_empty());
            assert!(a.find_els(ACTIVE).is_empty());
            assert_eq!(a.find_els(sf::GET).into_iter().filter(|i| a.in_str(*i, "GameDataFullName") == Some(BOSS_FLAG)).count(), 1);
            assert_eq!(table(&a, &[BOSS_FLAG]), 512);
        }
    }

    #[test]
    fn agony_stone_worn_gem_is_the_same_for_both_ages_and_is_patched_once() {
        let Some(mut rf) = game() else {
            return;
        };
        let raws: [Vec<u8>; 2] = GEMS.map(|g| vanilla(&mut rf, g));
        for music in [true, false] {
            let [child, adult]: [Vec<u8>; 2] = [0, 1].map(|i| gem_graph(&raws[i], music).unwrap());
            assert!(child == adult, "the two worn gems differ");
            assert_ne!(child, raws[0]);
            assert!(gem_graph(&child, music).is_err());
        }
    }

    #[test]
    fn agony_stone_worn_gem_keeps_every_vanilla_node() {
        let Some(mut rf) = game() else {
            return;
        };
        let raw: Vec<u8> = vanilla(&mut rf, GEMS[0]);
        let was: Ai = Ai::parse(&raw).unwrap();
        let now: Ai = Ai::parse(&gem_graph(&raw, true).unwrap()).unwrap();
        let old: usize = one(&was, VANILLA).unwrap();
        assert_eq!(one(&now, VANILLA).unwrap(), old);
        assert_eq!(below(&now, old), below(&was, old));
        for i in below(&was, old) {
            assert_eq!((now.el_type(i), now.el_name(i), kids(&now, i)), (was.el_type(i), was.el_name(i), kids(&was, i)));
            assert_eq!(now.prop_str(i, "ASCommand"), was.prop_str(i, "ASCommand"));
            for k in 0..6 {
                let (a, b): (Vec<usize>, Vec<usize>) = (now.input_ids(i, k), was.input_ids(i, k));
                let read = |x: &Ai, ids: &[usize]| -> Vec<(i64, Vec<u8>)> { ids.iter().map(|g| x.input(k, *g).unwrap()).map(|v| (i64::from(v.src), if k == STR || k == ENUM { Vec::new() } else { v.val.to_vec() })).collect() };
                assert_eq!(read(&now, &a), read(&was, &b), "node {i} input {k}");
            }
        }
    }

    #[test]
    fn agony_stone_worn_gems_get_more_heap_and_no_other_row_changes() {
        let Some(mut rf) = game() else {
            return;
        };
        let was: By = By::parse(&rf.read_zs(ACTOR_INFO).unwrap()).unwrap();
        let mut now: By = By::parse(&rf.read_zs(ACTOR_INFO).unwrap()).unwrap();
        heaps(&mut now).unwrap();
        let size = |r: &Nd| -> i32 {
            let Some(Nd::I32(n)) = r.get(rows::HEAP) else {
                panic!("a worn gem has no heap size");
            };
            *n
        };
        let mut hit: Vec<&str> = Vec::new();
        for (a, b) in was.root.as_arr().unwrap().iter().zip(now.root.as_arr().unwrap()) {
            if a != b {
                assert_eq!(size(b), size(a) + HEAP_MORE);
                hit.extend(rows::id(a));
            }
        }
        hit.sort_unstable();
        assert_eq!(hit, [GEMS[1], GEMS[0]]);
    }
}
