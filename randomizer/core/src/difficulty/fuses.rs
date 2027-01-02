use std::collections::{BTreeMap as Map, BTreeSet as Set};

use crate::ainb::build::Spec;
use crate::ainb::{audit, root, Ainb, Plug};
use crate::difficulty::hook::{self, flag, PARALLEL};
use crate::difficulty::regen::{IDLE, TIMER};
use crate::error::{Error, Res};
use crate::qol::{edit_zs, Have};
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::staging::Out;

pub const BOMB_GRAPH: &str = "AI/Item_Bomb.root.ainb";
pub const FLOWER_GRAPH: &str = "AI/Obj_BombFlower_Fruit.root.ainb";
pub const CHU_GRAPH: &str = "AI/Item_Bombchu_Remake.root.ainb";
pub const STICK_GRAPH: &str = "AI/Weapon_DekuStick.root.ainb";
pub const DEATH: &str = "OneShotDeathRequestDeath";
pub const SET_FRAME: &str = "ExecuteASSetAndSetFrame";
pub const AS_PLAY: &str = "ExecuteASPlay";
pub const BLINK_CMD: &str = "Bomb_Blink";
pub const CHU_PARTIAL: &str = "Material";
pub const STICK_TERROR: &str = "ExecutePerceptionAdvancedEmitTerror";
pub const CHU_ROOT: &str = "ExecuteBombchuScheduler";
pub const HIT: &str = "QueryDamageCalculatorGetDamage";
pub const HELD: &str = "QueryLiftableIsBindState";
pub const PUT: &str = "QueryLiftableIsPutState";
pub const IS_HIT: i16 = 3;
pub const DEATH_REASON: i32 = 10;
pub const FPS: f32 = 60.0;
pub const FLOOR: f32 = 60.0;
pub const WARN_FRAMES: f32 = 60.0;
pub const BOMB_FRAMES: f32 = 240.0;
pub const BOMB_WARN_FRAME: f32 = BOMB_FRAMES - WARN_FRAMES;
pub const CHU_FLOOR: f32 = 210.0;
pub const CHU_FRAMES: f32 = 315.0;
pub const CHU_PLAY_RATE: f32 = CHU_FLOOR / CHU_FRAMES;
pub const CHU_WARN_FRAME: f32 = CHU_FLOOR - WARN_FRAMES * CHU_PLAY_RATE;
pub const STICK_FLOOR: f32 = 600.0;
pub const STICK_FRAMES: f32 = 1440.0;
pub const HEAP_EXTRA: i32 = 0x2000;
pub const LABEL: &str = "hair-trigger fuses";
pub const NOTE: &str = "Active bombs, Bombchus and lit bomb flowers detonate immediately when hit by any weapon, and explode with less consistent timing: bombs and bomb flowers after 1 to 4 seconds instead of 4, Bombchus after 3.5 to 5.25 seconds (never shorter than normal, so the Bombchu Bowling alley stays playable), and lit Deku Sticks burn for 10 to 24 seconds before going out. Bombs, bomb flowers and Bombchus jump to their rapid-pulse warning about a second before exploding. Unpicked bomb flowers are unchanged.";

pub const PACKS: &[(&str, &[&str])] = &[
    ("Pack/Actor/Item_Bomb.pack.zs", &[BOMB_GRAPH]),
    ("Pack/Actor/Item_Bombchu.pack.zs", &[CHU_GRAPH]),
    ("Pack/Actor/Npc_Hylia_ImperialSoldier_Bomb.pack.zs", &[BOMB_GRAPH]),
    ("Pack/Actor/Obj_BombFlower_A_01.pack.zs", &[BOMB_GRAPH, FLOWER_GRAPH]),
    ("Pack/Actor/Obj_BombFlower_A_04.pack.zs", &[BOMB_GRAPH, FLOWER_GRAPH]),
    ("Pack/Actor/Obj_BombFlower_Fruit_For_Break_Obj_DeathMtTrail_BrokenRock_A_01.pack.zs", &[BOMB_GRAPH, FLOWER_GRAPH]),
    ("Pack/Actor/Weapon_DekuStick.pack.zs", &[STICK_GRAPH]),
];

pub fn sources() -> Vec<String> {
    PACKS.iter().map(|(p, _)| *p).chain([hook::ACTOR_INFO]).map(str::to_string).collect()
}

fn timer(a: &mut Ainb, seed: &str, floor: f32, top: f32, wait: usize, finish: usize) -> Res<usize> {
    a.add_node(
        &Spec::node(TIMER, seed)
            .prop(1, "IsCountUpdateOnReset", flag(false))
            .prop(1, "IsLoop", flag(false))
            .prop(1, "NoChangeWhenChildIsBusy", flag(false))
            .prop(1, "SelectChildOnEnterOnly", flag(false))
            .prop(2, "CountFrames", floor.to_le_bytes().to_vec())
            .prop(2, "RandomAddCountFrames", (top - floor).to_le_bytes().to_vec())
            .spare(2, "CurrentFrame")
            .spare(2, "FinishFrame")
            .kid(wait, "NotFinish")
            .kid(finish, "Finish"),
    )
}

fn death(a: &mut Ainb, tag: &str) -> Res<usize> {
    a.add_node(&Spec::node(DEATH, &format!("{tag} death")).prop(1, "ExecuteEveryFrame", flag(false)).constant(0, "DeathReson", DEATH_REASON.to_le_bytes().to_vec()))
}

fn blink_jump(a: &mut Ainb, tag: &str, floor: f32, top: f32, warn_frame: f32, partial: &str) -> Res<usize> {
    let cmd_off: u32 = a.pool.add(BLINK_CMD);
    let part_off: u32 = a.pool.add(partial);
    let set: usize = a.add_node(
        &Spec::node(SET_FRAME, &format!("{tag} blink"))
            .constant(2, "SetFrame", warn_frame.to_le_bytes().to_vec())
            .constant(3, "ASCommand", cmd_off.to_le_bytes().to_vec())
            .constant(3, "Partial", part_off.to_le_bytes().to_vec()),
    )?;
    let done: usize = a.add_node(&Spec::node(IDLE, &format!("{tag} done")))?;
    let pulse: usize = timer(a, &format!("{tag} pulse"), 1.0, 1.0, set, done)?;
    let wait: usize = a.add_node(&Spec::node(IDLE, &format!("{tag} idle")))?;
    timer(a, &format!("{tag} fuse"), floor - WARN_FRAMES, top - WARN_FRAMES, wait, pulse)
}

fn sensitive_branch(a: &mut Ainb, tag: &str) -> Res<usize> {
    let hit: usize = a.add_node(
        &Spec::query(HIT, &format!("{tag} hit"))
            .spare(0, "Damage")
            .spare(0, "DamageGuardType")
            .spare(0, "DamageIntensity")
            .spare(1, "IsDamaged")
            .spare(1, "IsFrozenDamage")
            .spare(1, "IsHeadshotDamage")
            .out(1, "IsHit"),
    )?;
    let held: usize = a.add_node(&Spec::query(HELD, &format!("{tag} held")).out(1, "IsBindState"))?;
    let put: usize = a.add_node(&Spec::query(PUT, &format!("{tag} put")).out(1, "Bool"))?;
    let idle: usize = a.add_node(&Spec::node(IDLE, &format!("{tag} no hit")))?;
    let boom: usize = death(a, tag)?;
    let on_hit: usize = a.add_node(&hook::switch_at(&format!("{tag} on hit"), hit, IS_HIT, boom, idle))?;
    let on_put: usize = a.add_node(&hook::switch(&format!("{tag} on put"), put, idle, on_hit))?;
    a.add_node(&hook::switch(&format!("{tag} on held"), held, idle, on_put))
}

fn parallel_above(a: &Ainb, at: &str, nodes: &[usize], up: usize) -> Res<usize> {
    let [site] = nodes else {
        return Err(Error::Msg(format!("{at} has {} countdown nodes, not one", nodes.len())));
    };
    let mut top: usize = *site;
    for _ in 0..up {
        top = a.parent_of(top).map_err(|_| Error::Msg(format!("{at} has a countdown node with no single parent")))?.0;
    }
    if a.el_type(top) != PARALLEL {
        return Err(Error::Msg(format!("{at} no longer has the expected parallel")));
    }
    Ok(top)
}

fn blinks(a: &Ainb) -> Vec<usize> {
    a.find_els(AS_PLAY).into_iter().filter(|&i| a.prop_str(i, "ASCommand") == Some(BLINK_CMD)).collect()
}

fn patch(raw: &[u8], what: &str, edit: impl FnOnce(&mut Ainb, &str) -> Res<(usize, Vec<usize>)>) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let at: String = format!("{LABEL}: the {what} graph");
    if !a.find_els(TIMER).is_empty() {
        return Err(Error::Msg(format!("{at} is already patched")));
    }
    let (parent, tops): (usize, Vec<usize>) = edit(&mut a, &at)?;
    let name: u32 = a.pool.add("");
    for top in tops {
        let end: usize = a.params[parent].pl[2][0] as usize;
        a.params[parent].add_plug(2, end, Plug { a: top as u32, b: name, extra: Vec::new() })?;
    }
    let bad: Vec<String> = audit(&a);
    if !bad.is_empty() {
        return Err(Error::Msg(format!("{at}: {}", bad.join(", "))));
    }
    let out: Vec<u8> = a.write()?;
    let back: Ainb = Ainb::parse(&out)?;
    if back.write()? != out || back.params != a.params || back.ins != a.ins || back.outs != a.outs || back.qids != a.qids {
        return Err(Error::Msg(format!("{at} does not read back")));
    }
    Ok(out)
}

fn lit(raw: &[u8], what: &str) -> Res<Vec<u8>> {
    patch(raw, what, |a, at| {
        let parent: usize = parallel_above(a, at, &blinks(a), 2)?;
        let tag: String = format!("ootrr {what}");
        Ok((parent, vec![blink_jump(a, &tag, FLOOR, BOMB_FRAMES, BOMB_WARN_FRAME, "")?, sensitive_branch(a, &tag)?]))
    })
}

pub fn bomb(raw: &[u8]) -> Res<Vec<u8>> {
    lit(raw, "bomb")
}

pub fn flower(raw: &[u8]) -> Res<Vec<u8>> {
    lit(raw, "bomb flower")
}

pub fn chu(raw: &[u8]) -> Res<Vec<u8>> {
    patch(raw, "Bombchu", |a, at| {
        let parent: usize = root(a)
            .filter(|&top| a.el_type(top) == PARALLEL && a.find_els(CHU_ROOT).iter().all(|i| a.parent_of(*i).is_ok_and(|p| p.0 == top)))
            .ok_or_else(|| Error::Msg(format!("{at} no longer starts with a parallel that holds its scheduler")))?;
        let plays: Vec<usize> = blinks(a);
        if plays.is_empty() {
            return Err(Error::Msg(format!("{at} has no {BLINK_CMD} play nodes")));
        }
        for i in plays {
            a.set_prop_f32(i, "PlayRate", CHU_PLAY_RATE)?;
        }
        Ok((parent, vec![blink_jump(a, "ootrr chu", CHU_FLOOR, CHU_FRAMES, CHU_WARN_FRAME, CHU_PARTIAL)?, sensitive_branch(a, "ootrr chu")?]))
    })
}

pub fn stick(raw: &[u8]) -> Res<Vec<u8>> {
    patch(raw, "Deku Stick", |a, at| {
        let parent: usize = parallel_above(a, at, &a.find_els(STICK_TERROR), 1)?;
        let out: usize = death(a, "ootrr stick")?;
        let wait: usize = a.add_node(&Spec::node(IDLE, "ootrr stick idle"))?;
        Ok((parent, vec![timer(a, "ootrr stick fuse", STICK_FLOOR, STICK_FRAMES, wait, out)?]))
    })
}

fn edit_graph(name: &str, raw: &[u8]) -> Res<Vec<u8>> {
    match name {
        BOMB_GRAPH => bomb(raw),
        FLOWER_GRAPH => flower(raw),
        CHU_GRAPH => chu(raw),
        _ => stick(raw),
    }
}

pub fn stage(rf: &mut Romfs, have: Have) -> Res<Vec<Out>> {
    let mut outs: Vec<Out> = Vec::new();
    let mut done: Map<&str, Vec<u8>> = Map::new();
    for &(pack, graphs) in PACKS {
        outs.push(edit_zs(rf, have, pack, |raw| {
            let mut es: Vec<Entry> = sarc::parse(raw)?;
            for &name in graphs {
                let e: &mut Entry = es.iter_mut().find(|e| e.name == name).ok_or_else(|| Error::Msg(format!("{LABEL}: {pack} has no {name}, the game files may have changed")))?;
                e.data = match done.get(name) {
                    Some(d) => d.clone(),
                    None => edit_graph(name, &e.data)?,
                };
                done.insert(name, e.data.clone());
            }
            sarc::write(&es)
        })?);
    }
    let who: Set<String> = PACKS.iter().filter_map(|(p, _)| hook::actor_of(p)).map(str::to_string).collect();
    outs.push(edit_zs(rf, have, hook::ACTOR_INFO, |raw| hook::grow_heap(raw, &who, HEAP_EXTRA, LABEL))?);
    Ok(outs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::build::LINKED;
    use crate::ainb::show::show;
    use crate::byml::{Byml, Node};
    use crate::difficulty::{FUSES, FUSES_NUM};
    use crate::pickup_pack::rows;
    use crate::settings::{schema, Setting, Settings};

    const VANILLA_CHU_FRAMES: f32 = 210.0;
    const BLINK_ADDED: usize = 5;
    const SENSITIVE_ADDED: usize = 8;
    const IDLE_PHASE: usize = 82;
    const COUNTDOWNS: [(&str, usize); 3] = [(BOMB_GRAPH, 18), (FLOWER_GRAPH, 112), (CHU_GRAPH, 15)];

    fn game() -> Option<Romfs> {
        let Some(p) = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from).filter(|p| p.is_dir()) else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return None;
        };
        Some(Romfs::open(&p).unwrap())
    }

    fn vanilla(rf: &mut Romfs, name: &str) -> Vec<u8> {
        let pack: &str = PACKS.iter().find(|(_, g)| g.contains(&name)).unwrap().0;
        sarc::get(&sarc::parse(&rf.read_zs(pack).unwrap()).unwrap(), name).unwrap().data.clone()
    }

    fn was_now(rf: &mut Romfs, name: &str) -> (Ainb, Ainb) {
        let raw: Vec<u8> = vanilla(rf, name);
        (Ainb::parse(&raw).unwrap(), Ainb::parse(&edit_graph(name, &raw).unwrap()).unwrap())
    }

    fn unzipped(rf: &mut Romfs, outs: &[Out], path: &str) -> Vec<u8> {
        rf.zs.decompress(&outs.iter().find(|o| o.path == path).unwrap().z).unwrap()
    }

    fn kids(a: &Ainb, i: usize) -> Vec<usize> {
        a.params[i].group(2).iter().map(|p| p.a as usize).collect()
    }

    fn source(a: &Ainb, i: usize) -> (String, Vec<String>) {
        let [_, ins, _] = a.slots(i);
        let from: usize = ins.iter().find(|s| s.name == "Input").unwrap().src as usize;
        let [_, _, outs] = a.slots(from);
        (a.el_name(from).to_string(), outs.iter().filter(|s| s.flags & LINKED != 0).map(|s| s.name.to_string()).collect())
    }

    fn limit(a: &Ainb) -> i16 {
        i16::from_le_bytes([a.repl[4], a.repl[5]])
    }

    fn same_node(now: &Ainb, was: &Ainb, i: usize) {
        assert_eq!((&now.els[i][..20], &now.els[i][24..], &now.params[i]), (&was.els[i][..20], &was.els[i][24..], &was.params[i]), "node {i}");
    }

    fn check_added(was: &Ainb, now: &Ainb, parent: usize, tops: &[usize]) {
        assert_eq!(now.els.len(), tops[tops.len() - 1] + 1);
        assert!(audit(now).is_empty());
        assert_eq!(root(now), root(was));
        assert_eq!(kids(now, parent), [kids(was, parent).as_slice(), tops].concat());
        (0..was.els.len()).filter(|i| *i != parent).for_each(|i| same_node(now, was, i));
    }

    fn check_sensitive_branch(now: &Ainb, top: usize) {
        let held: Vec<usize> = kids(now, top);
        let put: Vec<usize> = kids(now, held[1]);
        let hit: Vec<usize> = kids(now, put[1]);
        for (i, query, out) in [(top, HELD, "IsBindState"), (held[1], PUT, "Bool"), (put[1], HIT, "IsHit")] {
            assert_eq!(source(now, i), (query.to_string(), vec![out.to_string()]));
        }
        assert!(held[0] == put[0] && put[0] == hit[1]);
        assert_eq!((now.el_name(held[0]), now.el_name(hit[0])), (IDLE, DEATH));
        let [_, ins, _] = now.slots(hit[0]);
        assert_eq!(ins.iter().map(|s| (s.name, s.val.clone())).collect::<Vec<(&str, Vec<u8>)>>(), vec![("DeathReson", DEATH_REASON.to_le_bytes().to_vec())]);
    }

    fn under(a: &Ainb, top: usize) -> Set<usize> {
        let mut seen: Set<usize> = Set::new();
        let mut todo: Vec<usize> = vec![top];
        while let Some(i) = todo.pop() {
            if seen.insert(i) {
                todo.extend(kids(a, i));
            }
        }
        seen
    }

    #[test]
    fn bombs_run_from_one_second_chus_never_shorter_than_vanilla_and_sticks_keep_ten_seconds() {
        assert_eq!(FLOOR, FPS);
        assert!(BOMB_FRAMES > FLOOR && CHU_FRAMES > CHU_FLOOR && STICK_FRAMES > STICK_FLOOR);
        assert!(STICK_FLOOR >= 10.0 * FPS);
        assert_eq!(CHU_FLOOR / FPS, 3.5);
        assert_eq!(CHU_FLOOR, VANILLA_CHU_FRAMES);
        assert!(CHU_FRAMES <= VANILLA_CHU_FRAMES * 1.5);
        assert_eq!(BOMB_FRAMES / FPS, 4.0);
        assert_eq!(CHU_FRAMES / FPS, 5.25);
        assert_eq!(STICK_FRAMES / FPS, 24.0);
    }

    #[test]
    fn garbage_is_refused() {
        assert!(PACKS.iter().flat_map(|(_, g)| *g).all(|g| edit_graph(g, b"nope").is_err()));
    }

    #[test]
    fn feat_hair_trigger_fuses_keep_the_old_setting_id_and_number_and_are_off_by_default() {
        let s: &Setting = schema().get(FUSES).unwrap();
        assert_eq!((FUSES, FUSES_NUM, s.num, s.label.as_str()), ("random_fuses", 151, 151, "Hair-trigger fuses"));
        assert!(!Settings::default().flag(FUSES).unwrap());
        assert!(!s.tip.contains(';') && !NOTE.contains(';'));
    }

    #[test]
    fn feat_bombs_flowers_and_bombchus_take_a_random_fuse_and_a_hit_detonation() {
        let Some(mut rf) = game() else { return };
        for (name, parent) in COUNTDOWNS {
            let (was, now): (Ainb, Ainb) = was_now(&mut rf, name);
            let fuse: usize = was.els.len() + BLINK_ADDED - 1;
            let hit: usize = fuse + SENSITIVE_ADDED;
            check_added(&was, &now, parent, &[fuse, hit]);
            check_sensitive_branch(&now, hit);
            let (floor, top, warn): (f32, f32, f32) = if name == CHU_GRAPH { (CHU_FLOOR, CHU_FRAMES, CHU_WARN_FRAME) } else { (FLOOR, BOMB_FRAMES, BOMB_WARN_FRAME) };
            assert_eq!((now.prop_f32(fuse, "CountFrames"), now.prop_f32(fuse, "RandomAddCountFrames")), (Some(floor - WARN_FRAMES), Some(top - floor)), "{name}");
            let pulse: usize = kids(&now, fuse)[1];
            assert_eq!((now.find_els(TIMER), now.el_name(kids(&now, pulse)[0])), (vec![pulse, fuse], SET_FRAME), "{name}");
            assert!(show(&now).contains(&format!("in f32 SetFrame = {warn}")), "{name}");
            if name == CHU_GRAPH {
                assert!(blinks(&now).into_iter().all(|i| (now.prop_f32(i, "PlayRate").unwrap() - CHU_PLAY_RATE).abs() < 1e-5));
            }
        }
    }

    #[test]
    fn a_lit_stick_takes_only_a_random_burn_time() {
        let Some(mut rf) = game() else { return };
        let (was, now): (Ainb, Ainb) = was_now(&mut rf, STICK_GRAPH);
        let fuse: usize = was.els.len() + 2;
        check_added(&was, &now, now.parent_of(fuse).unwrap().0, &[fuse]);
        assert_eq!((now.prop_f32(fuse, "CountFrames"), now.prop_f32(fuse, "RandomAddCountFrames")), (Some(STICK_FLOOR), Some(STICK_FRAMES - STICK_FLOOR)));
        assert_eq!(now.el_name(kids(&now, fuse)[1]), DEATH);
        assert!(show(&now).contains("DeathReson = 10"));
    }

    #[test]
    fn bug_a_lit_bomb_flower_ignores_hits_because_the_game_never_makes_the_added_nodes() {
        let Some(mut rf) = game() else { return };
        for (name, old, new) in [(BOMB_GRAPH, -1, -1), (CHU_GRAPH, -1, -1), (FLOWER_GRAPH, 186, 201)] {
            let (was, now): (Ainb, Ainb) = was_now(&mut rf, name);
            assert_eq!((limit(&was), limit(&now)), (old, new), "{name}");
        }
    }

    #[test]
    fn a_second_patch_is_refused_for_every_graph() {
        let Some(mut rf) = game() else { return };
        for name in [BOMB_GRAPH, FLOWER_GRAPH, CHU_GRAPH, STICK_GRAPH] {
            let once: Vec<u8> = edit_graph(name, &vanilla(&mut rf, name)).unwrap();
            let e: String = edit_graph(name, &once).unwrap_err().to_string();
            assert!(e.contains(LABEL) && e.contains("already patched"), "{e}");
        }
    }

    #[test]
    fn feat_an_unpicked_bomb_flower_keeps_its_idle_phase() {
        let Some(mut rf) = game() else { return };
        let (was, now): (Ainb, Ainb) = was_now(&mut rf, FLOWER_GRAPH);
        let idle: Set<usize> = under(&was, IDLE_PHASE);
        assert!(idle.len() > 1 && !idle.contains(&COUNTDOWNS[1].1));
        assert_eq!(under(&now, IDLE_PHASE), idle);
        idle.into_iter().for_each(|i| same_node(&now, &was, i));
    }

    #[test]
    fn every_copy_of_a_fuse_graph_is_edited_the_same_and_no_flower_or_soldier_actor_runs_the_bombs() {
        let Some(mut rf) = game() else { return };
        let want: Set<(String, String)> = PACKS.iter().flat_map(|(p, gs)| gs.iter().map(|g| (p.to_string(), g.to_string()))).collect();
        let mut holders: Set<(String, String)> = Set::new();
        for p in rf.list("Pack").unwrap().into_iter().filter(|p| p.ends_with(".pack.zs")) {
            let es: Vec<Entry> = sarc::parse(&rf.read_zs(&p).unwrap()).unwrap();
            holders.extend(es.iter().map(|e| (p.clone(), e.name.clone())).filter(|(_, g)| want.iter().any(|w| w.1 == *g)));
        }
        assert_eq!(holders, want, "the packs that hold a fuse graph");
        let root_of = |es: &[Entry], info: &str| -> Option<String> {
            let y: Byml = Byml::parse(&sarc::get(es, info)?.data).ok()?;
            y.root.get("RootAIRef").and_then(|v| v.as_str()).map(|s| s.to_string())
        };
        let outs: Vec<Out> = stage(&mut rf, &|_| None).unwrap();
        assert_eq!(outs.len(), PACKS.len() + 1);
        let mut seen: Map<&str, Vec<u8>> = Map::new();
        for &(pack, graphs) in PACKS {
            let was: Vec<Entry> = sarc::parse(&rf.read_zs(pack).unwrap()).unwrap();
            let now: Vec<Entry> = sarc::parse(&unzipped(&mut rf, &outs, pack)).unwrap();
            assert_eq!(now.len(), was.len());
            let changed: Set<&str> = now.iter().filter(|e| sarc::get(&was, &e.name).is_none_or(|w| w.data != e.data)).map(|e| e.name.as_str()).collect();
            assert_eq!(changed, graphs.iter().copied().collect::<Set<&str>>(), "{pack}");
            for &g in graphs {
                let d: &Vec<u8> = &sarc::get(&now, g).unwrap().data;
                assert_eq!(seen.entry(g).or_insert_with(|| d.clone()), d, "{g} in {pack}");
            }
            for a in now.iter().filter(|e| graphs.contains(&BOMB_GRAPH) && e.name.starts_with("Actor/") && !e.name.starts_with("Actor/Item_Bomb.")) {
                let y: Byml = Byml::parse(&a.data).unwrap();
                let Some(info) = y.root.get("Components").and_then(|c| c.get("AIInfoRef")).and_then(|v| v.as_str()) else { continue };
                let r: Option<String> = root_of(&now, info.trim_start_matches('?'));
                assert!(r.as_deref().is_some_and(|r| !r.contains("/Item_Bomb.root")), "{} in {pack} runs {r:?}", a.name);
            }
        }
        let heap = |raw: &[u8], a: &str| -> i32 {
            match rows::find(&Byml::parse(raw).unwrap(), a).unwrap().get(rows::HEAP).unwrap() {
                Node::I32(v) => *v,
                Node::U32(v) => i32::try_from(*v).unwrap(),
                _ => panic!("{a} has no heap size"),
            }
        };
        let before: Vec<u8> = rf.read_zs(hook::ACTOR_INFO).unwrap();
        let after: Vec<u8> = unzipped(&mut rf, &outs, hook::ACTOR_INFO);
        for a in PACKS.iter().filter_map(|(p, _)| hook::actor_of(p)) {
            assert_eq!(heap(&after, a), heap(&before, a) + HEAP_EXTRA, "{a}");
        }
    }

    #[test]
    fn a_package_build_lists_every_file_the_fuses_read() {
        let Some(mut rf) = game() else { return };
        let l: Vec<String> = crate::required::list(&crate::slice::data::Data::load().unwrap());
        let asked: std::cell::RefCell<Set<String>> = std::cell::RefCell::new(Set::new());
        stage(&mut rf, &|p| {
            asked.borrow_mut().insert(p.to_string());
            None
        })
        .unwrap();
        let asked: Set<String> = asked.into_inner();
        assert_eq!(asked, sources().into_iter().collect::<Set<String>>());
        assert!(asked.iter().all(|p| l.contains(p)));
    }
}
