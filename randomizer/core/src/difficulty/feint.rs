pub mod graph;

use std::collections::BTreeSet as Set;

use crate::difficulty::hook;
use crate::error::{Error, Res};
use crate::qol::{edit_zs, Have};
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::staging::Out;
use crate::zs;

pub use graph::{patch, taken, Gap, Hold, React, Shape};

pub const SETTING: &str = "enemy_feints";
pub const NUM: u16 = 166;
pub const HEAP_EXTRA: i32 = 0x10000;
pub const HEAP_PER_BYTE: usize = 2;
pub const LABEL: &str = "enemy feints";
pub const REACT_PCT: i64 = 30;
pub const STALFOS_GUARD: React = React { command: "GuardShock", frames: 45.0 };
pub const DINOLFOS_STEP: React = React { command: "BackStep", frames: 32.0 };
pub const WOLFOS_GUARD: React = React { command: "GuardShock", frames: 50.0 };
pub const MIN_TELL: f32 = 22.0;
pub const SINGLE_HIT: f32 = 35.0;
pub const TRIPLE_HITS: [f32; 3] = [35.0, 77.0, 186.0];
pub const JUMP_HIT: f32 = 0.0;
pub const JUMP_CROUCH: f32 = 25.0;
pub const LIZALFOS_HIT: f32 = 32.0;
pub const LIZALFOS_JUMP_HIT: f32 = 9.0;
pub const LIZALFOS_SWITCH: usize = 19;
pub const LIZALFOS_SWING: usize = 1;
pub const DINOLFOS_HIT: f32 = 32.0;
pub const KNUCKLE_HIT: f32 = 50.0;
pub const KNUCKLE_DOUBLE_HIT: f32 = 39.0;
pub const KNUCKLE_GAP_HIT: f32 = 23.0;
pub const BABA_HIT: f32 = 40.0;
pub const WOLFOS_HIT: f32 = 38.0;
pub const CLUB_HIT: f32 = 51.0;
pub const STALCHILD_HIT: f32 = 27.0;
pub const SINGLE_HOLD: [f32; 1] = [12.0];
pub const TRIPLE_HOLDS: [f32; 2] = [13.0, 55.0];
pub const JUMP_GLINT: f32 = 0.0;
pub const JUMP_HOLD: [f32; 1] = [1.0];
pub const JUMP_LEAD: bool = false;
pub const LIZALFOS_HOLD: [f32; 1] = [10.0];
pub const DINOLFOS_HOLD: [f32; 1] = [10.0];
pub const KNUCKLE_HOLD: [f32; 1] = [20.0];
pub const KNUCKLE_DOUBLE_HOLD: [f32; 1] = [17.0];
pub const KNUCKLE_GAP_HOLD: f32 = 1.0;
pub const KNUCKLE_SEQUENCE: usize = 10;
pub const KNUCKLE_SECOND: usize = 1;
pub const BABA_HOLD: [f32; 1] = [10.0];
pub const WOLFOS_HOLD: [f32; 1] = [12.0];
pub const CLUB_HOLD: [f32; 1] = [20.0];
pub const CLUB_SEQUENCE: usize = 4;
pub const CLUB_SLAM: usize = 2;
pub const STALCHILD_HOLD: [f32; 1] = [5.0];

#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub kind: &'static str,
    pub graph: &'static str,
    pub shape: Shape,
}

pub const TARGETS: [Target; 11] = [
    Target { kind: "Stalfos swing", graph: "AI/Stalfos.action.BasicAttack.module.ainb", shape: Shape { els: 27, state: 9, body: 0, holds: &SINGLE_HOLD, gap: None, still: false, gap_still: false, react: Some(STALFOS_GUARD), lead: false } },
    Target { kind: "Stalfos combo", graph: "AI/Stalfos.action.ConsecutiveAttack.module.ainb", shape: Shape { els: 48, state: 11, body: 1, holds: &TRIPLE_HOLDS, gap: None, still: false, gap_still: false, react: Some(STALFOS_GUARD), lead: false } },
    Target { kind: "Stalfos jump", graph: "AI/Stalfos.action.JumpAttack.module.ainb", shape: Shape { els: 145, state: 16, body: 69, holds: &JUMP_HOLD, gap: None, still: true, gap_still: false, react: None, lead: JUMP_LEAD } },
    Target { kind: "Lizalfos swing", graph: "AI/Lizalfos.action.BasicAttack.module.ainb", shape: Shape { els: 26, state: 12, body: 1, holds: &[], gap: Some(Gap { seq: LIZALFOS_SWITCH, pos: LIZALFOS_SWING, at: LIZALFOS_HOLD[0] }), still: false, gap_still: false, react: None, lead: false } },
    Target { kind: "Dinolfos swing", graph: "AI/Dinolfos.action.BasicAttack.module.ainb", shape: Shape { els: 28, state: 15, body: 4, holds: &DINOLFOS_HOLD, gap: None, still: false, gap_still: false, react: Some(DINOLFOS_STEP), lead: false } },
    Target { kind: "Iron Knuckle overhead", graph: "AI/Enemy_IronKnuckle.action.LargeAttack.module.ainb", shape: Shape { els: 40, state: 17, body: 0, holds: &KNUCKLE_HOLD, gap: None, still: true, gap_still: false, react: None, lead: false } },
    Target { kind: "Iron Knuckle double", graph: "AI/Enemy_IronKnuckle.action.BasicAttack.module.ainb", shape: Shape { els: 26, state: 9, body: 0, holds: &KNUCKLE_DOUBLE_HOLD, gap: Some(Gap { seq: KNUCKLE_SEQUENCE, pos: KNUCKLE_SECOND, at: KNUCKLE_GAP_HOLD }), still: false, gap_still: true, react: None, lead: false } },
    Target { kind: "Deku Baba bite", graph: "AI/Dekubaba.action.basicattack.module.ainb", shape: Shape { els: 78, state: 28, body: 0, holds: &BABA_HOLD, gap: None, still: false, gap_still: false, react: None, lead: false } },
    Target { kind: "Wolfos lunge", graph: "AI/Wolfos.action.BasicAttack.module.ainb", shape: Shape { els: 80, state: 3, body: 1, holds: &WOLFOS_HOLD, gap: None, still: false, gap_still: false, react: Some(WOLFOS_GUARD), lead: false } },
    Target { kind: "Club Moblin slam", graph: "AI/MoblinClub.action.basicattack.module.ainb", shape: Shape { els: 90, state: 22, body: 76, holds: &[], gap: Some(Gap { seq: CLUB_SEQUENCE, pos: CLUB_SLAM, at: CLUB_HOLD[0] }), still: false, gap_still: false, react: None, lead: false } },
    Target { kind: "Stalchild swipe", graph: "AI/Stalchild.action.BasicAttack.module.ainb", shape: Shape { els: 101, state: 8, body: 0, holds: &STALCHILD_HOLD, gap: None, still: false, gap_still: false, react: None, lead: false } },
];

pub fn percent(choice: &str) -> Option<i64> {
    match choice {
        "thirty" => Some(30),
        "half" => Some(50),
        "three_quarters" => Some(75),
        _ => None,
    }
}

pub fn note(pct: i64) -> Option<String> {
    (pct > 0).then(|| format!("About {pct} in 100 attacks by Stalfos, Lizalfos, Dinolfos, Iron Knuckles, Deku Babas, Wolfos, Club Moblins and Stalchildren are feints: the enemy winds up, then sways back and forth around its ready pose for about 0.4 to 0.9 seconds, then strikes. Stalfos combos can hold before the second swing instead, and the Iron Knuckle can also hold before its second swing. The whole body sways, legs included (the Iron Knuckle's overhead, the pause before its second swing and the Stalfos's pause before its jump attack hold still instead). If Link swings during a hold, Stalfos and Wolfos sometimes raise their guard and Dinolfos sometimes step back instead of striking. Experimental."))
}

pub fn react_chance() -> f32 {
    REACT_PCT as f32 / 100.0
}

pub fn module_of(graph: &str) -> &str {
    graph.strip_prefix("AI/").and_then(|g| g.strip_suffix(".ainb")).unwrap_or(graph)
}

pub fn target_of(name: &str) -> Option<&'static Target> {
    TARGETS.iter().find(|t| t.graph == name)
}

pub fn callers(es: &[Entry]) -> Set<String> {
    es.iter().filter(|e| e.name.ends_with(".ainb") && target_of(&e.name).is_none() && TARGETS.iter().any(|t| hook::has(&e.data, module_of(t.graph)))).map(|e| e.name.clone()).collect()
}

pub fn runs(es: &[Entry], shared: &Set<String>) -> bool {
    es.iter().any(|e| target_of(&e.name).is_some()) || !callers(es).is_empty() || !hook::shared_of(es, shared).is_empty()
}

fn repack(path: &str, z: &[u8], old: usize, es: &[Entry]) -> Res<Out> {
    let out: Vec<u8> = sarc::write(es)?;
    Ok(Out { path: path.to_string(), old, new: out.len(), z: zs::compress_raw(&out, zs::dict_of(z))? })
}

fn patch_pack(es: &mut [Entry], p: f32, c: f32, how: Hold, hit: &mut Set<&'static str>) -> Res<bool> {
    let mut any: bool = false;
    for e in es.iter_mut() {
        let Some(t) = target_of(&e.name) else {
            continue;
        };
        e.data = patch(&e.data, &t.shape, p, c, how, t.kind)?;
        hit.insert(t.graph);
        any = true;
    }
    Ok(any)
}

pub fn stage(rf: &mut Romfs, have: Have, dir: &str, pct: i64) -> Res<(Set<String>, Vec<Out>)> {
    let p: f32 = pct as f32 / 100.0;
    let how: Hold = Hold::Sway;
    let c: f32 = react_chance();
    let mut hit: Set<&'static str> = Set::new();
    let (z, old, mut es): (Vec<u8>, usize, Vec<Entry>) = hook::opened(rf, have, hook::GLOBAL)?;
    let shared: Set<String> = callers(&es);
    let mut outs: Vec<Out> = Vec::new();
    if patch_pack(&mut es, p, c, how, &mut hit)? {
        outs.push(repack(hook::GLOBAL, &z, old, &es)?);
    }
    let mut who: Set<String> = Set::new();
    for f in rf.list(dir)? {
        let Some(name) = hook::actor_of(&f).map(str::to_string) else {
            continue;
        };
        let (z, old, mut es): (Vec<u8>, usize, Vec<Entry>) = hook::opened(rf, have, &f)?;
        if !runs(&es, &shared) {
            continue;
        }
        who.insert(name);
        if patch_pack(&mut es, p, c, how, &mut hit)? {
            outs.push(repack(&f, &z, old, &es)?);
        }
    }
    if let Some(t) = TARGETS.iter().find(|t| !hit.contains(t.graph)) {
        return Err(Error::Msg(format!("{LABEL}: no pack holds {}", t.graph)));
    }
    if who.is_empty() {
        return Err(Error::Msg(format!("{LABEL}: no actor runs an attack module")));
    }
    outs.push(edit_zs(rf, have, hook::ACTOR_INFO, |raw| hook::grow_heap(raw, &who, HEAP_EXTRA, LABEL))?);
    Ok((who, outs))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::{audit, Ainb};
    use crate::byml::{Byml, Node};
    use crate::custom_enemies::{knuckles as kn, middle_boss_lizalfos as mbl, moblin_club as mc, pack as pk, stalchild as sc, tektites as tk};
    use crate::pickup_pack::rows;
    use crate::rsizetable::{self as rs, Rst};

    fn dump() -> Option<std::path::PathBuf> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from)?;
        if p.is_dir() { Some(p) } else { None }
    }

    fn none(_p: &str) -> Option<Vec<u8>> {
        None
    }

    #[test]
    fn every_hold_leaves_the_player_a_full_tell_before_the_hit() {
        let held: [(&str, f32, f32); 13] = [
            ("Stalfos swing", SINGLE_HOLD[0], SINGLE_HIT),
            ("Stalfos combo first", TRIPLE_HOLDS[0], TRIPLE_HITS[0]),
            ("Stalfos combo second", TRIPLE_HOLDS[1], TRIPLE_HITS[1]),
            ("Stalfos jump", JUMP_HOLD[0], JUMP_CROUCH + JUMP_HIT),
            ("Lizalfos", LIZALFOS_HOLD[0], LIZALFOS_HIT),
            ("Dinolfos", DINOLFOS_HOLD[0], DINOLFOS_HIT),
            ("Iron Knuckle overhead", KNUCKLE_HOLD[0], KNUCKLE_HIT),
            ("Iron Knuckle double", KNUCKLE_DOUBLE_HOLD[0], KNUCKLE_DOUBLE_HIT),
            ("Iron Knuckle second swing", KNUCKLE_GAP_HOLD, KNUCKLE_GAP_HIT),
            ("Deku Baba", BABA_HOLD[0], BABA_HIT),
            ("Wolfos", WOLFOS_HOLD[0], WOLFOS_HIT),
            ("Club Moblin", CLUB_HOLD[0], CLUB_HIT),
            ("Stalchild", STALCHILD_HOLD[0], STALCHILD_HIT),
        ];
        for (k, h, hit) in held {
            assert!(hit - h >= MIN_TELL, "{k}: hold {h} is only {} frames before the hit at {hit}", hit - h);
        }
        assert!(TRIPLE_HOLDS[1] > 47.0);
        assert!(graph::PAUSE_FRAMES == 24.0 && graph::PAUSE_EXTRA == 30.0);
        assert!(LIZALFOS_JUMP_HIT < MIN_TELL && TARGETS[3].shape.holds.is_empty(), "the Lizalfos jump slash hits 9 frames in, too soon for a fair hold, so only its plain swing is held");
        assert!(TARGETS[9].shape.holds.is_empty() && TARGETS[9].shape.gap == Some(Gap { seq: CLUB_SEQUENCE, pos: CLUB_SLAM, at: CLUB_HOLD[0] }));
        assert!(TARGETS[2].shape.still && JUMP_HOLD[0] <= JUMP_GLINT + 1.0, "the Stalfos holds before the glint that starts its jump crouch, and holds still so the glint is never replayed");
    }

    #[test]
    fn the_reaction_is_thirty_percent_and_finite() {
        assert_eq!(REACT_PCT, 30);
        assert_eq!(react_chance(), 0.3);
        let react: Vec<(&str, &str, f32)> = TARGETS.iter().filter_map(|t| t.shape.react.map(|r| (t.kind, r.command, r.frames))).collect();
        assert_eq!(react, vec![("Stalfos swing", "GuardShock", 45.0), ("Stalfos combo", "GuardShock", 45.0), ("Dinolfos swing", "BackStep", 32.0), ("Wolfos lunge", "GuardShock", 50.0)], "each reaction is a finite clip of the enemy's own, timed to its length");
        assert!(!JUMP_LEAD, "the shipped jump attack holds at the crouch's first frame, the hold before the crouch is a test variant");
    }

    #[test]
    fn only_the_iron_knuckle_overhead_and_the_jump_crouch_hold_still() {
        let still: Vec<&str> = TARGETS.iter().filter(|t| t.shape.still).map(|t| t.kind).collect();
        assert_eq!(still, vec!["Stalfos jump", "Iron Knuckle overhead"], "the overhead's clip is driven by root motion, which a backward sway replays as a jump, the crouch starts with the glint");
        let gap: Vec<&str> = TARGETS.iter().filter(|t| t.shape.gap_still).map(|t| t.kind).collect();
        assert_eq!(gap, vec!["Iron Knuckle double"], "its second swing starts with a lunge");
        assert_eq!(TARGETS[6].shape.how(Hold::Sway), Hold::Sway);
        assert_eq!(TARGETS[6].shape.gap_how(Hold::Sway), Hold::Freeze);
        assert_eq!(TARGETS[5].shape.how(Hold::Sway), Hold::Freeze);
        assert_eq!(TARGETS[0].shape.how(Hold::Sway), Hold::Sway);
    }

    #[test]
    fn module_names_come_from_the_graph_path() {
        assert_eq!(module_of("AI/Stalfos.action.BasicAttack.module.ainb"), "Stalfos.action.BasicAttack.module");
        assert!(target_of("AI/Nothing.ainb").is_none());
        let mut seen: Set<&str> = Set::new();
        assert!(TARGETS.iter().all(|t| seen.insert(t.graph)), "each graph is listed once");
    }

    #[test]
    fn every_enemy_actor_gets_room_and_only_the_attack_modules_change() {
        let Some(dir) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let (who, outs): (Set<String>, Vec<Out>) = stage(&mut rf, &none, "Pack/Actor", 25).unwrap();
        for x in ["Enemy_Stalfos", "Enemy_Stalfos_AlwaysRespawn", "Enemy_Stalfos_ForChild", "Enemy_Stalfos_Weak", "Enemy_Lizalfos", "Enemy_MiddleBoss_Lizalfos", "Enemy_Dinolfos", "Enemy_IronKnuckle_Black", "Enemy_IronKnuckle_Silver", "Enemy_IronKnuckle_White", "Enemy_MiddleBoss_IronKnuckle_Nabooru", "Enemy_Dekubaba", "Enemy_Dekubaba_Withered", "Enemy_Wolfos", "Enemy_Wolfos_White", "Enemy_Moblin_Club", "Enemy_Stalchild"] {
            assert!(who.contains(x), "{x} runs an attack module: {who:?}");
        }
        for x in ["Player_Child", "Enemy_Keese", "Enemy_Octorok"] {
            assert!(!who.contains(x), "{x} runs no edited module");
        }
        let paths: Vec<&str> = outs.iter().map(|x| x.path.as_str()).collect();
        assert_eq!((paths[0], paths[paths.len() - 1]), (hook::GLOBAL, hook::ACTOR_INFO), "{paths:?}");
        let mut t: crate::rsizetable::Rst = crate::rsizetable::load(&mut rf).unwrap();
        let before: Vec<(&str, Option<u32>)> = TARGETS.iter().map(|x| (x.graph, t.get(x.graph))).collect();
        let mut graphs: Set<String> = Set::new();
        for o in &outs[..outs.len() - 1] {
            assert_eq!(zs::dict_of(&o.z), zs::dict_of(&rf.read(&o.path).unwrap()), "{}", o.path);
            assert!(o.new > o.old, "{}", o.path);
            let now: Vec<Entry> = sarc::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            let was: Vec<Entry> = sarc::parse(&rf.read_zs(&o.path).unwrap()).unwrap();
            assert_eq!(now.len(), was.len());
            for (x, y) in now.iter().zip(was.iter()) {
                assert_eq!(x.name, y.name);
                if x.data != y.data {
                    assert!(target_of(&x.name).is_some(), "{}: only attack modules change, not {}", o.path, x.name);
                    assert!(taken(&Ainb::parse(&x.data).unwrap()));
                    graphs.insert(x.name.clone());
                }
            }
        }
        assert_eq!(graphs.len(), TARGETS.len(), "every attack module is edited: {graphs:?}");
        assert_eq!(outs.len(), 1 + 4 + 1 + 4 + 2 + 1 + 1 + 2, "{paths:?}");
        let table: Byml = Byml::parse(&rf.zs.decompress(&outs[outs.len() - 1].z).unwrap()).unwrap();
        let old: Byml = rf.read_byml(hook::ACTOR_INFO).unwrap();
        let heap = |y: &Byml, n: &str| -> Option<Node> { rows::find(y, n)?.get(rows::HEAP).cloned() };
        for n in ["Enemy_Stalfos", "Enemy_Dinolfos", "Enemy_IronKnuckle_Black", "Enemy_Dekubaba"] {
            let Some(Node::I32(h)) = heap(&old, n) else { panic!("{n}") };
            assert_eq!(heap(&table, n), Some(Node::I32(h + HEAP_EXTRA)), "{n}");
        }
        for o in &outs {
            crate::staging::grow_out(&mut rf, &mut t, o).unwrap();
        }
        for (g, was) in before {
            assert!(was.is_some() && t.get(g) > was, "{g}: its own size table entry grew");
        }
    }

    #[test]
    fn the_heap_room_covers_the_measured_growth_of_every_edited_graph() {
        let Some(dir) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let found: Vec<(String, String, Vec<u8>)> = graph::tests::copies(&mut rf);
        let mut per: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
        for t in &TARGETS {
            let raw: &[u8] = &found.iter().find(|c| c.1 == t.graph).unwrap().2;
            let grown: usize = patch(raw, &t.shape, 1.0, 1.0, Hold::Sway, t.kind).unwrap().len() - raw.len();
            println!("{}: {} new nodes, {} bytes larger ({} to {})", t.kind, t.shape.added(Hold::Sway), grown, raw.len(), raw.len() + grown);
            *per.entry(t.kind.split(' ').next().unwrap()).or_insert(0) += grown;
        }
        let most: (&str, usize) = per.iter().map(|(k, v)| (*k, *v)).max_by_key(|x| x.1).unwrap();
        println!("growth per enemy kind {per:?}, largest {} bytes ({}), heap room {HEAP_EXTRA}", most.1, most.0);
        assert_eq!(per.len(), 8, "one group per enemy kind: {per:?}");
        assert!(most.1 > 0 && HEAP_EXTRA as usize >= HEAP_PER_BYTE * most.1, "the heap room is at least {HEAP_PER_BYTE} times the growth of all the edited graphs one enemy kind loads ({} bytes, {})", most.1, most.0);
        assert!((HEAP_EXTRA as usize) < 2 * HEAP_PER_BYTE * most.1, "the heap room is not far above what the largest kind needs");
    }

    #[test]
    fn club_moblin_holds_each_slam() {
        let Some(dir) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let es: Vec<Entry> = sarc::parse(&rf.read_zs("Pack/Actor/Enemy_Moblin_Club.pack.zs").unwrap()).unwrap();
        let t: &Target = &TARGETS[9];
        let raw: &[u8] = &sarc::get(&es, t.graph).unwrap().data;
        let old: Ainb = Ainb::parse(raw).unwrap();
        assert_eq!(old.el_type(CLUB_SEQUENCE), graph::SEQUENCE);
        assert_eq!(old.params[CLUB_SEQUENCE].group(2)[CLUB_SLAM].a, 6);
        assert_eq!(old.prop_bool(56, "IsLoop"), Some(true));
        let patched: Vec<u8> = patch(raw, &t.shape, 0.5, react_chance(), Hold::Sway, t.kind).unwrap();
        let a: Ainb = Ainb::parse(&patched).unwrap();
        assert_eq!(a.params[t.shape.state], old.params[t.shape.state]);
        assert_eq!(a.prop_bool(56, "IsLoop"), Some(true));
        assert_eq!(a.params[56], old.params[56]);
        let ks: Vec<usize> = a.params[CLUB_SEQUENCE].group(2).iter().map(|g| g.a as usize).collect();
        let was: Vec<usize> = old.params[CLUB_SEQUENCE].group(2).iter().map(|g| g.a as usize).collect();
        assert_eq!(ks.len(), was.len());
        assert_eq!(ks[0], was[0]);
        assert_eq!(ks[1], was[1]);
        let sw: usize = ks[CLUB_SLAM];
        assert_eq!(a.el_type(sw), hook::SWITCH);
        let branch = |name: &str| -> usize { a.params[sw].group(2).iter().find(|g| a.s(g.b) == name).unwrap().a as usize };
        assert_eq!(branch("False"), 6);
        let wrap: usize = branch("True");
        assert_eq!(a.el_type(wrap), hook::PARALLEL);
        let wk: Vec<usize> = a.params[wrap].group(2).iter().map(|g| g.a as usize).collect();
        assert_eq!(wk[0], 6);
        let side: Vec<usize> = a.params[wk[1]].group(2).iter().map(|g| g.a as usize).collect();
        assert_eq!(a.el_name(side[0]), graph::COUNTER);
        assert_eq!(a.prop_f32(side[0], "BaseFrameTime"), Some(CLUB_HOLD[0]));
        let hold: Vec<usize> = a.params[side[1]].group(2).iter().map(|g| g.a as usize).collect();
        assert_eq!(a.prop_bool(hold[1], "IsLoop"), Some(true));
    }

    fn check_clone_pack(rf: &mut Romfs, outs: &[Out], vanilla_info: &Byml, shared: &Set<String>, m: &pk::Made, base: &str, clone: &str, graph: Option<(&str, bool)>) {
        let co: &Out = m.outs.iter().find(|o| o.path == pk::pack_of(clone)).unwrap();
        let ces: Vec<Entry> = sarc::parse(&rf.zs.decompress(&co.z).unwrap()).unwrap();
        for e in ces.iter().filter(|e| e.name.ends_with(".ainb")) {
            let a: Ainb = Ainb::parse(&e.data).unwrap();
            assert!(audit(&a).is_empty(), "{clone} {}: {:?}", e.name, audit(&a));
            assert_eq!(a.write().unwrap(), e.data, "{clone} {}", e.name);
        }
        assert!(runs(&ces, shared), "{clone} still runs feint-edited modules");
        if let Some((g, exact)) = graph {
            let ce: &Entry = sarc::get(&ces, g).unwrap();
            if exact {
                let bo: &Out = outs.iter().find(|o| o.path == pk::pack_of(base)).unwrap();
                let bes: Vec<Entry> = sarc::parse(&rf.zs.decompress(&bo.z).unwrap()).unwrap();
                let be: &Entry = sarc::get(&bes, g).unwrap();
                assert_eq!(ce.data, be.data, "{clone}: {g} differs from feint-edited {base}");
            }
            assert!(taken(&Ainb::parse(&ce.data).unwrap()), "{clone}: {g} lost feint draw");
        }
        let io: &Out = m.outs.iter().find(|o| o.path == hook::ACTOR_INFO).unwrap();
        let info: Byml = Byml::parse(&rf.zs.decompress(&io.z).unwrap()).unwrap();
        let vh: i32 = rows::own_heap(vanilla_info, base).unwrap();
        let ch: i32 = rows::own_heap(&info, clone).unwrap();
        assert!(ch >= vh + HEAP_EXTRA, "{clone} heap {ch} < vanilla {vh} + {HEAP_EXTRA}");
    }

    #[test]
    fn custom_enemy_clones_keep_feint_edits_and_heap_room() {
        let Some(dir) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let (_who, outs): (Set<String>, Vec<Out>) = stage(&mut rf, &none, "Pack/Actor", 50).unwrap();
        let rst: Rst = rs::load(&mut rf).unwrap();
        let have = |p: &str| -> Option<Vec<u8>> { outs.iter().find(|o| o.path == p).map(|o| o.z.clone()) };
        let vanilla_info: Byml = rf.read_byml(hook::ACTOR_INFO).unwrap();
        let global: Vec<Entry> = sarc::parse(&rf.zs.decompress(&outs.iter().find(|o| o.path == hook::GLOBAL).unwrap().z).unwrap()).unwrap();
        let shared: Set<String> = callers(&global);

        let km: pk::Made = tk::stage_with(&mut rf, &have, &rst, &kn::copies(), kn::base_of, kn::build).unwrap();
        for (base, clone) in kn::PAIRS {
            check_clone_pack(&mut rf, &outs, &vanilla_info, &shared, &km, base, clone, Some((TARGETS[6].graph, true)));
        }
        let sm: pk::Made = sc::stage(&mut rf, &have, &rst, &[sc::SMALL_CLONE, sc::BIG_CLONE]).unwrap();
        for (base, clone) in sc::PAIRS {
            check_clone_pack(&mut rf, &outs, &vanilla_info, &shared, &sm, base, clone, Some((TARGETS[10].graph, true)));
        }
        let lm: pk::Made = mbl::stage(&mut rf, &have, &rst).unwrap();
        check_clone_pack(&mut rf, &outs, &vanilla_info, &shared, &lm, mbl::BASE, mbl::CLASS, None);
        let mc_made: pk::Made = mc::stage(&mut rf, &have, &rst).unwrap();
        check_clone_pack(&mut rf, &outs, &vanilla_info, &shared, &mc_made, mc::BASE, mc::CLASS, Some((TARGETS[9].graph, false)));
    }

    #[test]
    fn levels_and_notes_follow_percent() {
        assert_eq!(
            (percent("off"), percent("thirty"), percent("half"), percent("three_quarters"), percent("x")),
            (None, Some(30), Some(50), Some(75), None),
        );
        assert!(note(0).is_none());
        let seventy_five: String = note(75).unwrap();
        assert!(seventy_five.contains("75 in 100"), "{seventy_five}");
        assert!(seventy_five.ends_with("Experimental."));
    }
}
